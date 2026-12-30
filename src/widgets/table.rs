//! Tables with any number of rows: sorting, columns that can be resized, moved and frozen, cells
//! that can be edited, rows that unfold.

use super::list::{ListSelection, OffRows, PatchLook, Press, RowPlace, afloat, clean, empty_state, given, passing, patch_node, pick, row_patches, row_scale};
use super::menu::{MenuUi, RowMenu};
use super::text_field::{Edit, EditLook, EditOptions, FieldSkin, forget_edit, is_composing};
use super::{Label, ScrollArea, focus_ring};
use crate::anim::Spring;
use crate::color::{Color, Fill};
use crate::geom::{Radii, Vec2, rect, vec2};
use crate::icons::{self, Icon};
use crate::id::Id;
use crate::input::{CursorIcon, Key, Modifiers};
use crate::paint::GlassState;
use crate::style::{Justify, Style, Styled};
use crate::text::{TextAlign, TextSpec, TextStyle};
use crate::ui::{Node, Response, Role, Semantics, Sense, Ui};
use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};
use std::hash::Hash;
use std::sync::Arc;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Width {
    Px(f32),
    Share(f32),
    Fit,
}

/// One column of a [`Table`]. Without a width it takes one share of the free space.
#[derive(Clone, Debug)]
pub struct TableColumn {
    title: Arc<str>,
    width: Width,
    min: f32,
    /// The least width was set by the program.
    own_min: bool,
    align: TextAlign,
    sortable: bool,
    resizable: bool,
    editable: bool,
}

impl TableColumn {
    pub fn new(title: impl Into<Arc<str>>) -> Self {
        TableColumn { title: title.into(), width: Width::Share(1.0), min: 56.0, own_min: false, align: TextAlign::Start, sortable: false, resizable: true, editable: false }
    }
    /// A fixed number of pixels, until the user drags the edge.
    pub fn width(mut self, px: f32) -> Self {
        self.width = Width::Px(clean(px, 100.0));
        self
    }
    /// Shares of the space the other columns leave.
    pub fn share(mut self, n: f32) -> Self {
        self.width = Width::Share(clean(n, 1.0).max(0.001));
        self
    }
    /// As wide as the widest cell seen so far.
    pub fn fit(mut self) -> Self {
        self.width = Width::Fit;
        self
    }
    /// It never gets narrower; when that does not fit, the table scrolls sideways.
    pub fn min_width(mut self, px: f32) -> Self {
        if let Some(px) = given(px) {
            (self.min, self.own_min) = (px.max(16.0), true);
        }
        self
    }
    /// Line up at the right, for numbers.
    pub fn align_end(mut self) -> Self {
        self.align = TextAlign::End;
        self
    }
    pub fn centered(mut self) -> Self {
        self.align = TextAlign::Center;
        self
    }
    /// A click on the heading sorts by this column.
    pub fn sortable(mut self) -> Self {
        self.sortable = true;
        self
    }
    /// The user can change the cells: with a double click, or with F2 in the row the keyboard is
    /// at. Enter, Tab or a click elsewhere finishes and Escape gives up; Tab goes on to the next
    /// cell that can be edited. [`TableResponse::edited`] tells the new text.
    ///
    /// What is edited is the text the cell shows with [`Ui::table_text`]. When that is not what
    /// the user should type, give the cell a [`Ui::table_value`].
    pub fn editable(mut self) -> Self {
        self.editable = true;
        self
    }
    /// The user cannot change the width.
    pub fn fixed(mut self) -> Self {
        self.resizable = false;
        self
    }
}

/// The column a table is sorted by.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TableSort {
    pub column: usize,
    pub descending: bool,
}

impl TableSort {
    pub fn ascending(column: usize) -> Self {
        TableSort { column, descending: false }
    }
    /// Turn a comparison around if the order is descending. Use it in `sort_by`.
    pub fn order(self, o: Ordering) -> Ordering {
        if self.descending { o.reverse() } else { o }
    }
}

/// A cell the user changed. Put the text into your item, or leave it if it makes no sense: the
/// table goes on to show what your items say.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TableEdit<K = usize> {
    /// Index of the item, or its key in a table with rows that unfold.
    pub row: K,
    pub column: usize,
    pub text: String,
}

/// What happened in a table. The numbers are indices of your items.
#[derive(Clone, Debug)]
pub struct TableResponse {
    /// `changed` is set when the user changed the selection.
    pub response: Response,
    /// The user chose another order. Sort your items by it.
    pub sorted: Option<TableSort>,
    pub clicked: Option<usize>,
    /// Double-clicked, or Enter was pressed.
    pub activated: Option<usize>,
    /// Clicked with the right button.
    pub secondary_clicked: Option<usize>,
    /// The user changed the text of a cell, see [`TableColumn::editable`].
    pub edited: Option<TableEdit>,
    /// The user moved a column: all of them from left to right. The table remembers it by
    /// itself; keep it only to give it to [`Table::column_order`] the next time.
    pub reordered: Option<Vec<usize>>,
    menu: RowMenu,
}

impl TableResponse {
    /// A menu for a row, opened with a right click on it, or with the menu key or Shift+F10
    /// for the row the keyboard is at. The closure gets the index of the item.
    ///
    /// ```no_run
    /// # use synex_ui::prelude::*;
    /// # fn demo(ui: &mut Ui, songs: &mut Vec<String>, selected: &mut Option<String>) {
    /// let table = Table::new().column(TableColumn::new("Song"));
    /// let out = table.show(ui, selected, songs, |s| s.clone(), |ui, s, _| ui.label(s.as_str()));
    /// let mut remove = None;
    /// out.context_menu(ui, |m, i| {
    ///     if m.item("Remove").clicked() {
    ///         remove = Some(i);
    ///     }
    /// });
    /// if let Some(i) = remove {
    ///     songs.remove(i);
    /// }
    /// # }
    /// ```
    pub fn context_menu<R>(self, ui: &mut Ui, f: impl FnOnce(&mut MenuUi, usize) -> R) -> Self {
        self.menu.show(ui, &self.response, f);
        self
    }
}

/// What happened in a table whose rows unfold, see [`Table::show_tree`].
#[derive(Clone, Debug)]
pub struct TableTreeResponse<K> {
    /// `changed` is set when the user changed the selection.
    pub response: Response,
    /// The user chose another order. Sort your items by it, on every level.
    pub sorted: Option<TableSort>,
    pub clicked: Option<K>,
    /// Double-clicked, or Enter was pressed, on a row without children.
    pub activated: Option<K>,
    /// Clicked with the right button.
    pub secondary_clicked: Option<K>,
    /// Folded (`false`) or unfolded (`true`) by the user. The set of open rows is up to date.
    pub toggled: Option<(K, bool)>,
    /// The user changed the text of a cell.
    pub edited: Option<TableEdit<K>>,
    /// The user moved a column, see [`TableResponse::reordered`].
    pub reordered: Option<Vec<usize>>,
    menu: (RowMenu, Option<K>),
}

impl<K> TableTreeResponse<K> {
    /// A menu for a row, see [`TableResponse::context_menu`]. The closure gets the key of the row.
    pub fn context_menu<R>(self, ui: &mut Ui, f: impl FnOnce(&mut MenuUi, &K) -> R) -> Self {
        if let Some(k) = &self.menu.1 {
            self.menu.0.show(ui, &self.response, |m, _| f(m, k));
        }
        self
    }
}

/// How a row stands in a tree.
#[derive(Clone, Copy)]
struct Branch {
    depth: usize,
    /// It has children.
    parent: bool,
    open: bool,
    /// Index of the row it belongs to.
    above: Option<usize>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Stripes {
    #[default]
    None,
    Zebra,
    Lines,
}

/// Rows and columns with headings that stay in view.
///
/// The table never touches your data: when the user clicks a heading it reports the new
/// order, you sort, and the rows glide to their new places. Every row needs a key that
/// stays with it. Only visible cells are built, so 100 000 rows are fine. See
/// [`ListSelection`] for selecting one row or many.
///
/// ```no_run
/// # use synex_ui::prelude::*;
/// # struct File { id: u32, name: String, size: u64 }
/// # fn demo(ui: &mut Ui, files: &mut Vec<File>, sort: &mut Option<TableSort>, selected: &mut Option<u32>) {
/// let out = Table::new()
///     .column(TableColumn::new("Name").share(2.0).sortable())
///     .column(TableColumn::new("Size").width(90.0).align_end().sortable())
///     .sort(*sort)
///     .height(320.0)
///     .show(ui, selected, files, |f| f.id, |ui, f, column| match column {
///         0 => ui.table_text(&*f.name),
///         _ => ui.table_text(format!("{} KB", f.size / 1024)),
///     });
/// if let Some(s) = out.sorted {
///     *sort = Some(s);
///     files.sort_by(|a, b| s.order(if s.column == 0 { a.name.cmp(&b.name) } else { a.size.cmp(&b.size) }));
/// }
/// # }
/// ```
pub struct Table {
    columns: Vec<TableColumn>,
    sort: Option<TableSort>,
    row_height: Option<f32>,
    stripes: Stripes,
    radius: Option<f32>,
    /// How large everything is compared to the design.
    scale: f32,
    off: OffRows,
    label: Arc<str>,
    empty: (Icon, Arc<str>, Arc<str>),
    frozen: usize,
    reorderable: bool,
    order: Option<Vec<usize>>,
    enabled: bool,
    id: Option<Id>,
    style: Style,
}

impl Styled for Table {
    fn style_mut(&mut self) -> &mut Style {
        &mut self.style
    }
}

impl Default for Table {
    fn default() -> Self {
        Table::new()
    }
}

#[derive(Default)]
struct TableState {
    /// Widths the user chose.
    chosen: Vec<Option<f32>>,
    /// Widest content seen in columns that fit theirs.
    natural: Vec<f32>,
    /// Widths of the last frame.
    shown: Vec<f32>,
    /// Column whose cells are being measured for a double click on its edge.
    measure: Option<usize>,
    /// Cells built without being squeezed: column and id.
    probes: Vec<(usize, Id)>,
    /// How large everything was.
    scale: f32,
    /// Width and pointer when a drag began.
    grab: (f32, f32),
    /// Where rows belonged and where they were drawn.
    seen: HashMap<Id, (f32, f32)>,
    count: usize,
    /// Columns from left to right, and the order the app asked for last.
    order: Vec<usize>,
    given: Option<Vec<usize>>,
    /// Where columns were drawn, from the left edge of the view.
    drawn: Vec<f32>,
    drag: Option<ColumnDrag>,
    /// The column on the floating glass, which stays there until it has arrived.
    lifted: Option<usize>,
    edit: Option<CellEdit>,
    /// Edited last, for F2.
    edited: usize,
    /// The row the keyboard was at.
    cursor: Option<usize>,
}

struct ColumnDrag {
    column: usize,
    /// Where the pointer holds it.
    grab: f32,
    /// To go back to.
    before: Vec<usize>,
}

/// A cell that is being edited.
struct CellEdit {
    row: Id,
    index: usize,
    column: usize,
    /// What it said before, once the cell was asked.
    before: Option<Arc<str>>,
    text: String,
}

impl CellEdit {
    fn new(row: Id, index: usize, column: usize) -> Self {
        CellEdit { row, index, column, before: None, text: String::new() }
    }
    fn field(&self) -> Id {
        self.row.with(self.column).with("edit")
    }
    /// The new text, if it is one.
    fn finish(self) -> Option<TableEdit> {
        let changed = self.before.is_some_and(|b| *b != *self.text);
        changed.then_some(TableEdit { row: self.index, column: self.column, text: self.text })
    }
}

/// Where the columns are in this frame.
struct Columns {
    /// From left to right.
    order: Vec<usize>,
    /// How many of them stay at the left, and up to where.
    frozen: usize,
    edge: f32,
    /// By column: from the left edge of the view, and width.
    x: Vec<f32>,
    w: Vec<f32>,
    /// By column: whether it stays.
    stays: Vec<bool>,
}

impl Columns {
    /// The column at a distance from the left edge of the view.
    fn at(&self, x: f32) -> Option<usize> {
        let on = |c: &&usize| x >= self.x[**c] && x < self.x[**c] + self.w[**c];
        self.order.iter().filter(|c| x < self.edge || !self.stays[**c]).find(on).copied()
    }
}

/// Complete and without anything that is not a column.
fn whole_order(order: &[usize], n: usize) -> Vec<usize> {
    let mut out: Vec<usize> = Vec::with_capacity(n);
    for c in order.iter().copied().chain(0..n) {
        if c < n && !out.contains(&c) {
            out.push(c);
        }
    }
    out
}

const HEADER: f32 = 36.0;
const PAD: f32 = 12.0;

impl Table {
    pub fn new() -> Self {
        Table {
            columns: Vec::new(),
            sort: None,
            row_height: None,
            stripes: Stripes::None,
            radius: None,
            scale: 1.0,
            off: OffRows::default(),
            label: "Table".into(),
            empty: (icons::LIST, "Nothing here".into(), "".into()),
            frozen: 0,
            reorderable: false,
            order: None,
            enabled: true,
            id: None,
            style: Style::column().grow(1.0),
        }
    }
    pub fn column(mut self, c: TableColumn) -> Self {
        self.columns.push(c);
        self
    }
    pub fn columns(mut self, c: impl IntoIterator<Item = TableColumn>) -> Self {
        self.columns.extend(c);
        self
    }
    /// The current order, for the arrow in the heading.
    pub fn sort(mut self, s: Option<TableSort>) -> Self {
        self.sort = s;
        self
    }
    /// 40 unless set, and more or less in a [scaled](crate::theme::Theme::scaled) theme.
    pub fn row_height(mut self, v: f32) -> Self {
        self.row_height = given(v).map(|v| v.max(12.0));
        self
    }
    /// These rows are shown faintly and cannot be chosen, opened or edited; the keyboard passes
    /// over them. The numbers are indices of your items as you give them, so after sorting they
    /// are other ones. In [`show_tree`](Table::show_tree) they count the rows that are unfolded,
    /// from the top, and the arrow of such a row still works.
    ///
    /// ```no_run
    /// # use synex_ui::prelude::*;
    /// # struct File { name: String, locked: bool }
    /// # fn demo(ui: &mut Ui, files: &[File], selected: &mut Option<String>) {
    /// Table::new()
    ///     .column(TableColumn::new("Name"))
    ///     .disabled_rows((0..files.len()).filter(|i| files[*i].locked))
    ///     .show(ui, selected, files, |f| f.name.clone(), |ui, f, _| ui.table_text(&*f.name));
    /// # }
    /// ```
    pub fn disabled_rows(mut self, rows: impl IntoIterator<Item = usize>) -> Self {
        self.off = OffRows::new(rows);
        self
    }
    /// Shade every other row.
    pub fn zebra(mut self) -> Self {
        self.stripes = Stripes::Zebra;
        self
    }
    /// Thin lines between the rows.
    pub fn lines(mut self) -> Self {
        self.stripes = Stripes::Lines;
        self
    }
    /// Corner radius of highlights.
    pub fn radius(mut self, r: f32) -> Self {
        self.radius = Some(r);
        self
    }
    /// The first `n` columns stay in view when the table scrolls sideways.
    pub fn freeze(mut self, n: usize) -> Self {
        self.frozen = n;
        self
    }
    /// The user can move columns by dragging their headings, or with Alt+Left and Alt+Right.
    /// Your columns keep their numbers wherever they are.
    pub fn reorderable(mut self) -> Self {
        self.reorderable = true;
        self
    }
    /// Columns from left to right, by their numbers, such as an order the user left last time.
    /// The user can change it again; giving the same one in every frame does not undo that.
    pub fn column_order(mut self, order: &[usize]) -> Self {
        self.order = Some(order.to_vec());
        self
    }
    /// What the table shows, for screen readers.
    pub fn label(mut self, s: impl Into<Arc<str>>) -> Self {
        self.label = s.into();
        self
    }
    /// Shown when there are no rows.
    pub fn empty(mut self, icon: Icon, title: impl Into<Arc<str>>, hint: impl Into<Arc<str>>) -> Self {
        self.empty = (icon, title.into(), hint.into());
        self
    }
    pub fn id(mut self, id: Id) -> Self {
        self.id = Some(id);
        self
    }

    /// Radius of the heading row, which also cuts off what passes below it.
    fn corner(&self) -> f32 {
        clean(self.round() + 1.0, 11.0 * self.scale).min(self.head() * 0.5)
    }
    fn round(&self) -> f32 {
        self.radius.unwrap_or(10.0 * self.scale)
    }
    /// Height of the headings.
    fn head(&self) -> f32 {
        HEADER * self.scale
    }
    /// Space at both sides of a cell.
    fn pad(&self) -> f32 {
        PAD * self.scale
    }
    /// Widths of all columns for a view this wide.
    fn widths(&self, s: &TableState, view: f32) -> Vec<f32> {
        let fixed = |i: usize, c: &TableColumn| match (s.chosen.get(i).copied().flatten(), c.width) {
            (Some(w), _) => Some(w.max(c.min)),
            (None, Width::Px(w)) => Some(w.max(c.min)),
            (None, Width::Fit) => Some(s.natural.get(i).copied().unwrap_or(0.0).max(c.min)),
            (None, Width::Share(_)) => None,
        };
        let mut w: Vec<Option<f32>> = self.columns.iter().enumerate().map(|(i, c)| fixed(i, c)).collect();
        // Shares that would fall below their least width take that instead, which leaves
        // less for the others, so repeat.
        loop {
            let free = view - w.iter().flatten().sum::<f32>();
            let shares: f32 = self.columns.iter().zip(&w).filter(|(_, w)| w.is_none()).map(|(c, _)| share(c)).sum();
            let one = free.max(0.0) / shares.max(0.001);
            let short = self.columns.iter().zip(&w).position(|(c, w)| w.is_none() && share(c) * one < c.min);
            match short {
                Some(i) => w[i] = Some(self.columns[i].min),
                None => return self.columns.iter().zip(&w).map(|(c, w)| w.unwrap_or(share(c) * one)).collect(),
            }
        }
    }

    /// `false` fades it and makes it ignore the user.
    pub fn enabled(mut self, on: bool) -> Self {
        self.enabled = on;
        self
    }
    pub fn show<T, K, S>(mut self, ui: &mut Ui, selection: &mut S, items: &[T], key: impl Fn(&T) -> K, cell: impl FnMut(&mut Ui, &T, usize)) -> TableResponse
    where
        K: Hash + PartialEq + Clone + 'static,
        S: ListSelection<K>,
    {
        crate::widgets::dressed!(self, ui, show(selection, items, key, cell));
        self.run(ui, selection, items, &key, cell, None).0
    }

    /// Rows that unfold: every item can have children, which are items of the same kind. The
    /// arrow is in column 0. `open` holds the keys of the rows that are unfolded.
    ///
    /// A double click or Enter unfolds a row with children. Right unfolds as well or goes to the
    /// first child, Left folds or goes to the row around.
    ///
    /// ```no_run
    /// # use synex_ui::prelude::*;
    /// # use std::collections::HashSet;
    /// # struct Part { name: String, price: u32, parts: Vec<Part> }
    /// # fn demo(ui: &mut Ui, parts: &[Part], open: &mut HashSet<String>, selected: &mut Option<String>) {
    /// Table::new()
    ///     .column(TableColumn::new("Part").share(2.0))
    ///     .column(TableColumn::new("Price").width(90.0).align_end())
    ///     .show_tree(ui, selected, open, parts, |p| p.name.clone(), |p| &p.parts, |ui, p, column| match column {
    ///         0 => ui.table_text(&*p.name),
    ///         _ => ui.table_text(p.price.to_string()),
    ///     });
    /// # }
    /// ```
    #[allow(clippy::too_many_arguments)]
    pub fn show_tree<'t, T, K, S>(
        mut self,
        ui: &mut Ui,
        selection: &mut S,
        open: &mut HashSet<K>,
        roots: &'t [T],
        key: impl Fn(&T) -> K,
        children: impl Fn(&'t T) -> &'t [T],
        mut cell: impl FnMut(&mut Ui, &T, usize),
    ) -> TableTreeResponse<K>
    where
        K: Hash + Eq + Clone + 'static,
        S: ListSelection<K>,
    {
        crate::widgets::dressed!(self, ui, show_tree(selection, open, roots, key, children, cell));
        // The rows that are unfolded, one after the other.
        let mut rows: Vec<(&'t T, Branch)> = Vec::with_capacity(roots.len());
        let mut todo: Vec<(std::slice::Iter<'t, T>, Option<usize>)> = vec![(roots.iter(), None)];
        while let Some((rest, above)) = todo.last_mut() {
            let above = *above;
            let Some(item) = rest.next() else {
                todo.pop();
                continue;
            };
            let inside = children(item);
            let unfolded = !inside.is_empty() && open.contains(&key(item));
            rows.push((item, Branch { depth: todo.len() - 1, parent: !inside.is_empty(), open: unfolded, above }));
            if unfolded {
                let at = rows.len() - 1;
                todo.push((inside.iter(), Some(at)));
            }
        }
        let of = |i: usize| key(rows[i].0);
        let (r, flip) = self.run(ui, selection, &rows, &|r| key(r.0), |ui, r, c| cell(ui, r.0, c), Some(&|i| rows[i].1));
        let toggled = flip.map(|i| (of(i), !rows[i].1.open));
        if let Some((k, on)) = &toggled {
            if *on {
                open.insert(k.clone());
            } else {
                open.remove(k);
            }
            ui.request_repaint();
        }
        TableTreeResponse {
            response: r.response,
            sorted: r.sorted,
            clicked: r.clicked.map(of),
            activated: r.activated.map(of),
            secondary_clicked: r.secondary_clicked.map(of),
            toggled,
            edited: r.edited.map(|e| TableEdit { row: of(e.row), column: e.column, text: e.text }),
            reordered: r.reordered,
            menu: (r.menu, r.menu.row().filter(|i| *i < rows.len()).map(of)),
        }
    }

    /// Also returns the row to fold or unfold.
    fn run<T, K, S>(
        mut self,
        ui: &mut Ui,
        selection: &mut S,
        items: &[T],
        key: &dyn Fn(&T) -> K,
        mut cell: impl FnMut(&mut Ui, &T, usize),
        tree: Option<&dyn Fn(usize) -> Branch>,
    ) -> (TableResponse, Option<usize>)
    where
        K: Hash + PartialEq + Clone + 'static,
        S: ListSelection<K>,
    {
        if !self.enabled {
            return ui.disabled(true, |ui| self.enabled(true).run(ui, selection, items, key, cell, tree));
        }
        // As in a virtual list, the scroll area itself takes the focus.
        let id = self.id.unwrap_or_else(|| ui.make_id("table"));
        self.scale = row_scale(ui);
        let (k, head, pad) = (self.scale, self.head(), self.pad());
        for c in self.columns.iter_mut().filter(|c| !c.own_min) {
            c.min = match c.width {
                // A width that was given is kept, however large the rest is.
                Width::Px(w) => (c.min * k).min(w.max(c.min)),
                _ => c.min * k,
            };
        }
        let (body_id, reveal_id) = (id.with("body"), id.with("reveal"));
        let t = ui.theme();
        let mut s = ui.with_state(id, |s: &mut TableState| std::mem::take(s));
        let base = ui.interact(id, if items.is_empty() { Sense::HOVER } else { Sense::FOCUS });
        let scroll = ui.scroll_now(id);
        let (view, seen) = match (ui.rect_of(id), ui.visible_rect(id)) {
            (Some(r), Some(v)) => (r.size(), (v.y - r.y, v.bottom() - r.y)),
            _ => (ui.window_size(), (0.0, ui.window_size().y)),
        };

        // --- Columns
        let n = self.columns.len();
        let font = TextStyle { weight: 600, ..t.caption.clone() };
        if s.chosen.len() != n {
            (s.chosen, s.natural, s.shown) = (vec![None; n], vec![0.0; n], Vec::new());
            (s.order, s.drawn, s.drag, s.lifted, s.given) = ((0..n).collect(), Vec::new(), None, None, None);
        }
        if s.scale != k {
            if s.scale > 0.0 {
                let by = k / s.scale;
                s.natural.iter_mut().chain(s.chosen.iter_mut().flatten()).for_each(|w| *w *= by);
                s.probes.clear();
                // All of it changes at once, so nothing glides from where it was.
                s.shown.clear();
                s.seen.clear();
            }
            s.scale = k;
        }
        let pointer = base.pointer.map(|p| p.x - base.rect.x);
        let heads: Vec<(Response, Option<TableSort>)> = (0..n)
            .map(|i| {
                let mut sense = if self.columns[i].sortable { Sense::CLICK } else { Sense::HOVER };
                if self.reorderable {
                    sense = sense | Sense::DRAG_SIDEWAYS | Sense::FOCUS;
                }
                (ui.interact(id.with(("head", i)), sense), self.sort.filter(|s| s.column == i))
            })
            .collect();
        let reordered = self.reorder(ui, id, &mut s, &heads, pointer, scroll.x, view.x);
        let heading: Vec<f32> = self
            .columns
            .iter()
            .map(|c| {
                let text = ui.layout_text(&TextSpec::new(c.title.clone(), font.clone()), None).size.x;
                text + 2.0 * pad + if c.sortable { 18.0 * k } else { 0.0 }
            })
            .collect();
        let mut wanted = vec![0.0f32; n];
        for (c, probe) in std::mem::take(&mut s.probes) {
            if let (Some(r), Some(w)) = (ui.rect_of(probe), wanted.get_mut(c)) {
                *w = w.max(r.w + 2.0 * pad);
            }
        }
        for i in 0..n {
            let w = wanted[i].max(heading[i]).ceil();
            if self.columns[i].width == Width::Fit {
                s.natural[i] = s.natural[i].max(w);
            }
            if s.measure == Some(i) && wanted[i] > 0.0 {
                s.chosen[i] = Some(w.min(600.0 * k));
                s.measure = None;
            }
        }
        for (i, c) in self.columns.iter_mut().enumerate() {
            // The heading decides when there is nothing else.
            if c.width == Width::Fit {
                c.min = c.min.min(heading[i]);
            }
        }
        let mut grabbed = None;
        for i in 0..n {
            if !self.columns[i].resizable {
                continue;
            }
            let r = ui.interact(id.with(("edge", i)), Sense::DRAG | Sense::TAP);
            if r.hovered || r.pressed {
                ui.set_cursor(CursorIcon::ResizeH);
            }
            let Some(p) = base.pointer.map(|p| p.x) else { continue };
            if r.press_started {
                s.grab = (s.shown.get(i).copied().unwrap_or(0.0), p);
            }
            if r.dragged {
                // Columns before it must stay, or the edge would not follow the pointer.
                for k in s.order.iter().copied().take_while(|k| *k != i) {
                    if s.chosen[k].is_none() && matches!(self.columns[k].width, Width::Share(_)) {
                        s.chosen[k] = s.shown.get(k).copied();
                    }
                }
                s.chosen[i] = Some((s.grab.0 + p - s.grab.1).clamp(self.columns[i].min, 4000.0));
            }
            if r.double_clicked {
                s.measure = Some(i);
                ui.request_repaint();
            }
            if r.pressed {
                grabbed = Some(i);
            }
        }
        let fitted = self.widths(&s, view.x);
        // Sudden changes glide, following the pointer or the window does not.
        let mut widths = Vec::with_capacity(n);
        for (i, w) in fitted.iter().enumerate() {
            let off = id.with(("width", i));
            let jumped = s.count > 0 && grabbed.is_none() && s.shown.get(i).is_some_and(|b| (b - w).abs() > 0.5);
            let own = s.chosen[i].is_some() || self.columns[i].width == Width::Fit;
            if jumped && own && !ui.state::<bool>(off) {
                let now = s.shown[i];
                ui.set_animation(off, now - w);
                ui.set_state(off, true);
            }
            let by = ui.animate(off, 0.0, Spring::SNAPPY);
            if by == 0.0 {
                ui.set_state(off, false);
            }
            widths.push((w + by).max(8.0));
        }
        let total = widths.iter().sum::<f32>();
        let width = total.max(view.x);
        let sf = ui.scale_factor();
        let snapped = vec2((scroll.x * sf).round() / sf, (scroll.y * sf).round() / sf);
        let cols = self.place_columns(ui, id, &mut s, widths, snapped.x, view.x, pointer);

        let mut sorted = None;
        for (i, (r, active)) in heads.iter().enumerate() {
            if self.columns[i].sortable && r.clicked {
                sorted = Some(TableSort { column: i, descending: active.is_some_and(|s| !s.descending) });
            }
        }

        // --- Rows
        let (row, count) = (self.row_height.unwrap_or(40.0 * k), items.len());
        let height = head + row * count as f32 + 4.0;
        let (lo, hi) = (scroll.y + seen.0 - head, scroll.y + seen.1 - head);
        let first = ((lo / row).floor().max(0.0) as usize).saturating_sub(3).min(count);
        let last = ((hi / row).ceil().max(0.0) as usize + 3).clamp(first, count);
        let top_of = |i: usize| row * i as f32;
        let mut press = Press::default();
        let mut places = Vec::with_capacity(last - first);
        let mut ids: Vec<Id> = Vec::with_capacity(last - first);
        for item in &items[first..last] {
            let mut rid = body_id.with(key(item));
            while ids.contains(&rid) {
                rid = rid.with("again");
            }
            ids.push(rid);
        }
        let mut flip = None;
        let can = |i: usize| self.off.can(i);
        // After sorting, rows that were in view go on from where they were.
        let moved = ids.iter().zip(first..).any(|(rid, i)| s.seen.get(rid).is_some_and(|p| (p.0 - top_of(i)).abs() > 0.5));
        let glide = (moved || tree.is_some() && !s.seen.is_empty()) && ids.len() <= 80;
        for (rid, i) in ids.iter().zip(first..) {
            let r = ui.disabled(!can(i), |ui| ui.interact(*rid, Sense::TAP));
            press.read(ui, id, &r, i);
            if tree.is_some_and(|t| t(i).parent) && ui.interact(rid.with("fold"), Sense::TAP).clicked {
                flip = Some(i);
            }
            let (top, dy, fade) = (top_of(i), rid.with("dy"), rid.with("fade"));
            match s.seen.get(rid) {
                Some((home, drawn)) if (home - top).abs() > 0.5 && glide => {
                    let v = ui.velocity(dy);
                    ui.set_animation(dy, drawn - top);
                    ui.impulse(dy, v);
                }
                None if moved && tree.is_some() => {
                    // Unfolded: it comes out from under the row around it.
                    ui.set_animation(dy, -row * 0.7);
                    ui.set_animation(fade, 0.0);
                }
                None if moved && glide => {
                    // It comes from somewhere outside.
                    ui.set_animation(dy, if i * 2 < first + last { -row } else { row });
                    ui.set_animation(fade, 0.0);
                }
                _ => {}
            }
            let drawn = top + ui.animate(dy, 0.0, Spring::new(0.40, 0.84));
            places.push(RowPlace {
                id: *rid,
                top: drawn,
                bottom: drawn + row,
                hovered: r.hovered,
                pressed: r.pressed,
                selected: false,
                cursor: false,
                line: false,
                fade: ui.animate(fade, 1.0, Spring::SMOOTH).clamp(0.0, 1.0),
                off: !can(i),
            });
        }
        s.seen = places.iter().zip(first..).map(|(p, i)| (p.id, (top_of(i), p.top))).collect();

        // --- Editing
        let under = pointer.and_then(|x| cols.at(x));
        let can_edit = |c: usize| self.columns[c].editable;
        let mut edited = None;
        let mut start = None;
        if let Some(mut e) = s.edit.take() {
            let id_of = |i: usize| ids.get(i.wrapping_sub(first)).copied().unwrap_or_else(|| body_id.with(key(&items[i])));
            // The items may have been sorted meanwhile.
            let found = if e.index < count && id_of(e.index) == e.row { Some(e.index) } else { (0..count).find(|i| id_of(*i) == e.row) };
            let field = e.field();
            let on = ui.focused() == Some(field) && !is_composing(ui, field);
            let tab = [(Modifiers::NONE, true), (Modifiers::SHIFT, false)].into_iter().find(|(m, _)| on && ui.consume_key(*m, Key::Tab));
            let escape = on && ui.consume_key(Modifiers::NONE, Key::Escape);
            if let Some(i) = found.filter(|i| e.column < n && can_edit(e.column) && can(*i)) {
                e.index = i;
                if escape {
                    ui.focus(id);
                } else if let Some((_, forward)) = tab {
                    let all: Vec<usize> = cols.order.iter().copied().filter(|c| can_edit(*c)).collect();
                    let at = i * all.len() + all.iter().position(|c| *c == e.column).unwrap_or(0);
                    let next = if forward { at + 1 } else { at.wrapping_sub(1) };
                    if next < count * all.len() {
                        let (to, c) = (next / all.len(), next % all.len());
                        // Rows that cannot be chosen are passed over.
                        let past = if can(to) { Some(to) } else if forward { (to..count).find(|i| can(*i)) } else { (0..to).rev().find(|i| can(*i)) };
                        start = past.map(|to| (to, all[c]));
                    }
                    if start.is_none_or(|(k, _)| k != i) {
                        press.go = start.map(|s| s.0);
                    }
                    ui.focus(id);
                    edited = e.finish();
                } else if !(first..last).contains(&i) {
                    // Scrolled out of view, which is a kind of leaving it.
                    edited = e.finish();
                } else {
                    s.edit = Some(e);
                }
            } else if on {
                ui.focus(id);
            }
        }
        if let (Some(i), Some(c)) = (press.double, under)
            && can_edit(c)
        {
            press.double = None;
            start = Some((i, c));
        }
        if base.focused
            && let (Some(i), Some(any)) = (s.cursor.filter(|i| *i < count && can(*i)), cols.order.iter().copied().find(|c| can_edit(*c)))
            && ui.consume_key(Modifiers::NONE, Key::F(2))
        {
            press.go = Some(i);
            start = Some((i, if s.edited < n && can_edit(s.edited) { s.edited } else { any }));
        }
        if let Some((i, c)) = start {
            let row = ids.get(i.wrapping_sub(first)).copied().unwrap_or_else(|| body_id.with(key(&items[i])));
            if let Some(e) = s.edit.replace(CellEdit::new(row, i, c)) {
                edited = edited.or(e.finish());
            }
            s.edited = c;
        }

        // --- Keyboard
        if let (Some(tree), true, Some(c)) = (tree, base.focused, s.cursor.filter(|c| *c < count)) {
            let b = tree(c);
            // The first row in it, and the closest one around it, that can be chosen.
            let inside = |c: usize| (c + 1..count).take_while(|i| tree(*i).depth > b.depth).find(|i| can(*i));
            let around = |above: Option<usize>| std::iter::successors(above, |i| tree(*i).above).find(|i| can(*i));
            if ui.consume_key(Modifiers::NONE, Key::Right) {
                if b.parent && !b.open { flip = Some(c) } else if b.open { press.go = inside(c) }
            }
            if ui.consume_key(Modifiers::NONE, Key::Left) {
                if b.open { flip = Some(c) } else { press.go = press.go.or(around(b.above)) }
            }
        } else if base.focused && total > view.x + 0.5 {
            for (k, by) in [(Key::Right, 60.0), (Key::Left, -60.0)] {
                if ui.consume_key(Modifiers::NONE, k) {
                    ui.scroll_by(id, vec2(by, 0.0));
                }
            }
        }
        let page = ((view.y - head) / row).max(1.0) as usize;
        let mut picked = pick(ui, id, &base, press, count, page, &|i| key(&items[i]), &can, selection);
        if let Some(i) = picked.activated.filter(|i| tree.is_some_and(|t| t(*i).parent)) {
            (flip, picked.activated) = (Some(i), None);
        }
        s.cursor = picked.cursor;
        for (p, i) in places.iter_mut().zip(first..) {
            p.selected = selection.is_selected(&key(&items[i]));
            p.cursor = picked.cursor == Some(i);
        }
        let about = Semantics::new(Role::Table, &*self.label).value(ui.tr_with("{} rows", items.len()));
        ui.describe(id, about.active(places.iter().find(|p| p.cursor).map(|p| p.id)));
        if picked.reveal {
            ui.scroll_into_view(reveal_id);
        }
        let look = PatchLook {
            radius: self.round(),
            joined: true,
            multiple: S::MULTIPLE,
            count: selection.selected_count(),
            ring: base.focus_visible || (base.focused && picked.keyed),
            lines: None,
        };
        let patches = row_patches(ui, id, &places, &look);

        // --- Build
        let measure = s.measure;
        let mut probes = Vec::new();
        let mut done = None;
        let mut editing = s.edit.take();
        let any_edit = self.columns.iter().any(|c| c.editable);
        // The content of one cell, `x` from the left edge of its parent.
        let mut build = |ui: &mut Ui, i: usize, p: &RowPlace, c: usize, x: f32, y: f32| {
            let (col, w) = (&self.columns[c], cols.w[c]);
            let probe = col.width == Width::Fit || measure == Some(c);
            let mine = editing.as_mut().filter(|e| e.row == p.id && e.column == c);
            // Outside of the view, unless it still has to be measured or is about to be edited.
            if !probe && mine.is_none() && !cols.stays[c] && (cols.x[c] + w < -40.0 || cols.x[c] > view.x + 40.0) {
                return;
            }
            let (item, cid) = (&items[i], p.id.with(c));
            let justify = match col.align {
                TextAlign::Start => Justify::Start,
                TextAlign::Center => Justify::Center,
                TextAlign::End => Justify::End,
            };
            let inside = Style::row().gap(8.0 * k).justify(justify);
            let mut style = inside.clone().size(w, row).padding((pad, 0.0)).absolute(Some(x), Some(y), None, None);
            if let Some(e) = &mine
                && e.before.is_some()
            {
                style = style.padding((3.0, (row * 0.5 - 16.0 * k).clamp(1.0, 4.0)));
            }
            let mut node = Node::new(cid, style).clip(0.0);
            if any_edit && col.editable {
                // A thin frame says that there is something to change.
                let hot = ui.animate_bool(cid.with("hot"), p.hovered && under == Some(c) && mine.is_none(), Spring::SMOOTH).clamp(0.0, 1.0);
                if hot > 0.0 {
                    let line = t.outline.fade(0.8 * hot);
                    node = node.paint(move |p, r| p.stroke(r.expand2(-4.0, -4.0), 7.0 * k, 1.0 / p.scale_factor(), line));
                }
            }
            let fold = tree.filter(|_| c == 0).map(|t| t(i));
            ui.add(node, |ui| {
                ui.with_scope(cid, |ui| {
                    if let Some(e) = mine {
                        if e.before.is_some() {
                            let title = col.title.clone();
                            done = done.or(cell_editor(ui, e, &title, row, k));
                            return;
                        }
                        // Ask the cell first what there is to edit.
                        ui.cell_value = Some(None);
                        cell(ui, item, c);
                        let value = ui.cell_value.take().flatten();
                        done = done.or(value.is_none().then_some(Done::Drop));
                        e.text = value.as_deref().unwrap_or("").to_string();
                        e.before = value;
                        forget_edit(ui, e.field());
                        ui.focus(e.field());
                        ui.scroll_into_view(cid);
                        ui.request_repaint();
                        return;
                    }
                    let mut all = |ui: &mut Ui| {
                        if let Some(b) = fold {
                            fold_arrow(ui, p.id.with("fold"), b, row, k);
                        }
                        cell(ui, item, c);
                    };
                    if probe {
                        let pid = cid.with("probe");
                        probes.push((c, pid));
                        ui.add(Node::new(pid, inside.shrink(0.0)), all);
                    } else {
                        all(ui);
                    }
                });
            });
        };
        let lifted = s.lifted;
        let block = top_of(first);
        let area = ScrollArea::both().id(id).styled(|_| self.style.clone()).sticky_top(head).sticky_left(cols.edge).radius(self.corner());
        // Without rows there is nothing to scroll to.
        let height = if count == 0 { view.y.clamp(head + 60.0 * k, head + 150.0 * k) } else { height };
        area.content(|_| Style::column().size(width, height)).show(ui, |ui| {
            let style = Style::column().width(width).absolute(Some(0.0), Some(head + block), None, None);
            let (stripes, radius) = (self.stripes, self.round());
            let (stripe, line) = (t.fill.fade(0.55), t.separator);
            let shape = Node::new(body_id, style.height(top_of(last) - block)).paint(move |p, r| {
                let px = 1.0 / p.scale_factor();
                for i in first..last {
                    let y = r.y + row * i as f32 - block;
                    match stripes {
                        Stripes::Zebra if i % 2 == 1 => p.rect(rect(r.x, y, r.w, row), radius, stripe),
                        Stripes::Lines if i > 0 => p.rect(rect(r.x + pad, y - px * 0.5, r.w - 2.0 * pad, px), 0.0, line),
                        _ => {}
                    }
                }
            });
            ui.add(shape, |ui| {
                patch_node(ui, body_id.with("patches"), patches, block);
                for (p, i) in places.iter().zip(first..) {
                    let mut sem = Semantics::new(if tree.is_some() { Role::TreeItem } else { Role::ListItem }, ui.tr_with("Row {}", i + 1)).toggled(p.selected);
                    if let Some(b) = tree.map(|t| t(i)).filter(|b| b.parent) {
                        sem = sem.expanded(b.open);
                    }
                    ui.disabled(p.off, |ui| ui.describe(p.id, sem));
                    let style = Style::row().size(width, row).shrink(0.0);
                    ui.disabled(p.off, |ui| ui.add(Node::new(p.id, style).offset(vec2(0.0, p.top - top_of(i))).opacity(p.fade * passing(p.top - top_of(i), row)), |ui| {
                        let mut some = |ui: &mut Ui, stays: bool, from: f32| {
                            for c in cols.order.iter().copied().filter(|c| cols.stays[*c] == stays && lifted != Some(*c)) {
                                build(ui, i, p, c, cols.x[c] + from, 0.0);
                            }
                        };
                        if cols.frozen == 0 {
                            return some(ui, false, snapped.x);
                        }
                        // What scrolls disappears below what stays.
                        let style = Style::row().size((view.x - cols.edge).max(0.0), row).absolute(Some(snapped.x + cols.edge), Some(0.0), None, None);
                        ui.add(Node::new(p.id.with("rest"), style).clip(0.0), |ui| some(ui, false, -cols.edge));
                        some(ui, true, snapped.x);
                    }));
                }
            });
            ui.add(Node::new(id.with("sticky"), afloat()), |ui| {
                if let Some(c) = picked.cursor {
                    // Narrow, so that it does not scroll sideways.
                    let style = Style::row().size(8.0, row).absolute(Some(snapped.x + 24.0 + cols.edge), Some(head + top_of(c)), None, None);
                    ui.leaf(Node::new(reveal_id, style).inert(true));
                }
                if count == 0 {
                    let style = Style::column().width(view.x).absolute(Some(snapped.x), Some(head), None, None);
                    let (icon, title, hint) = self.empty.clone();
                    let title = ui.tr(&title);
                    ui.add(Node::new(id.with("empty-box"), style), |ui| empty_state(ui, id.with("empty"), icon, title, hint));
                }
                self.header(ui, id, &heads, &font, &cols, lifted, view, snapped);
                let bottom = (head + row * count as f32 - snapped.y).min(view.y);
                if cols.frozen > 0 {
                    // Where it goes on below them.
                    let v = (scroll.x / 14.0).clamp(0.0, 1.0);
                    let (line, dark) = (t.separator.fade(1.4), if t.is_dark() { 0.34 } else { 0.13 });
                    let style = Style::row().size(14.0, bottom).absolute(Some(snapped.x + cols.edge), Some(snapped.y), None, None);
                    ui.leaf(Node::new(id.with("frozen"), style).paint(move |p, r| {
                        p.rect(r, 0.0, Fill::horizontal(Color::black(dark * v), Color::black(0.0)));
                        p.rect(rect(r.x, r.y + 6.0, 1.0 / p.scale_factor(), r.h - 12.0), 0.0, line);
                    }));
                }
                if let Some(c) = lifted {
                    // On glass above everything else, on its way to another place.
                    let v = ui.animate_bool(id.with("lift"), s.drag.is_some(), Spring::SNAPPY).clamp(0.0, 1.0);
                    let mut g = t.glass_overlay;
                    (g.shadow_y, g.shadow_blur) = (6.0, 22.0);
                    let style = Style::row().size(cols.w[c], bottom.max(head)).absolute(Some(snapped.x + cols.x[c]), Some(snapped.y), None, None);
                    let node = Node::new(id.with("lifted"), style).glass(g, self.corner(), GlassState { amount: v, touch: None }).inert(true);
                    ui.add(node, |ui| {
                        self.heading(ui, &heads[c], &font, c, 0.0, cols.w[c]);
                        let style = Style::column().size(cols.w[c], (bottom - head).max(0.0)).absolute(Some(0.0), Some(head), None, None);
                        ui.add(Node::new(id.with("lifted-rows"), style).clip(0.0), |ui| {
                            for (p, i) in places.iter().zip(first..) {
                                ui.disabled(p.off, |ui| build(ui, i, p, c, 0.0, p.top - snapped.y));
                            }
                        });
                    });
                    if v < 0.01 && s.drag.is_none() && (s.drawn[c] - cols.x[c]).abs() < 0.5 {
                        s.lifted = None;
                        ui.request_repaint();
                    }
                }
            });
        });
        s.edit = editing;
        if let Some(d) = done {
            let e = s.edit.take();
            match d {
                Done::Enter => {
                    edited = e.and_then(CellEdit::finish);
                    ui.focus(id);
                }
                Done::Leave => edited = e.and_then(CellEdit::finish),
                Done::Drop => ui.focus(id),
            }
            ui.request_repaint();
        }
        s.probes = probes;
        s.shown = cols.w;
        s.count = count;
        ui.set_state(id, s);
        let out = TableResponse {
            response: Response { changed: picked.changed, ..base },
            sorted,
            clicked: press.clicked,
            activated: picked.activated,
            secondary_clicked: press.secondary,
            edited,
            reordered,
            menu: RowMenu::find(ui, &base, press.secondary, picked.cursor.filter(|c| can(*c)), count, &|i| body_id.with(key(&items[i]))),
        };
        (out, flip)
    }

    /// Moving columns with the pointer and the keyboard. Returns the new order.
    #[allow(clippy::too_many_arguments)]
    fn reorder(&self, ui: &mut Ui, id: Id, s: &mut TableState, heads: &[(Response, Option<TableSort>)], pointer: Option<f32>, scroll: f32, view: f32) -> Option<Vec<usize>> {
        let n = self.columns.len();
        if self.order != s.given {
            s.given = self.order.clone();
            if let (Some(o), None) = (&s.given, &s.drag) {
                s.order = whole_order(o, n);
            }
        }
        if !self.reorderable {
            s.drag = None;
            return None;
        }
        let mut out = None;
        for (c, (r, _)) in heads.iter().enumerate() {
            if r.drag_started && s.drawn.len() == n && let Some(p) = pointer {
                s.drag = Some(ColumnDrag { column: c, grab: p - r.drag_delta.x - s.drawn[c], before: s.order.clone() });
                s.lifted = Some(c);
            }
            if r.focused {
                let at = s.order.iter().position(|o| *o == c).unwrap_or(0);
                for (k, to) in [(Key::Left, at.checked_sub(1)), (Key::Right, (at + 1 < n).then_some(at + 1))] {
                    if ui.consume_key(Modifiers::ALT, k) && let Some(to) = to {
                        s.order.swap(at, to);
                        out = Some(s.order.clone());
                        ui.scroll_into_view(r.id);
                    }
                }
            }
        }
        let Some(d) = &s.drag else { return out };
        ui.keep_escape(id);
        ui.set_cursor(CursorIcon::Grabbing);
        let (c, r) = (d.column, heads[d.column].0);
        if ui.consume_key(Modifiers::NONE, Key::Escape) {
            s.order.clone_from(&d.before);
            s.drag = None;
            return out;
        }
        if let Some(p) = pointer.filter(|_| s.shown.len() == n) {
            // Where its left edge would be at each place; the closest one wins.
            let x = p - d.grab;
            let rest: Vec<usize> = s.order.iter().copied().filter(|o| *o != c).collect();
            let edge: f32 = rest.iter().take(self.frozen).map(|o| s.shown[*o]).sum();
            let (mut sum, mut best) = (0.0, (f32::INFINITY, 0));
            for j in 0..=rest.len() {
                let at = if j < self.frozen { sum } else { sum - scroll };
                if (j < self.frozen || at >= edge - 1.0) && (at - x).abs() < best.0 {
                    best = ((at - x).abs(), j);
                }
                sum += rest.get(j).map_or(0.0, |o| s.shown[*o]);
            }
            if best.0.is_finite() {
                s.order = rest;
                s.order.insert(best.1, c);
            }
            // Near an edge there is more to come.
            let (near, w) = (28.0, s.shown[c]);
            let by = if x + w > view + near * 0.5 || p > view - near { 1.0 } else if p < edge + near && scroll > 0.0 && x < edge { -1.0 } else { 0.0 };
            if by != 0.0 && r.dragged {
                ui.scroll_by(id, vec2(by * 40.0, 0.0));
            }
        }
        if !r.dragged && !r.drag_started {
            let moved = s.order != d.before;
            s.drag = None;
            if moved {
                out = Some(s.order.clone());
            }
        }
        out
    }

    /// Where every column goes in this frame. Those that lost their place glide.
    #[allow(clippy::too_many_arguments)]
    fn place_columns(&self, ui: &mut Ui, id: Id, s: &mut TableState, w: Vec<f32>, scroll: f32, view: f32, pointer: Option<f32>) -> Columns {
        let n = w.len();
        // What scrolls needs some room, so in a small window less stays.
        let mut frozen = self.frozen.min(n);
        let sum = |k: usize| s.order[..k].iter().map(|c| w[*c]).sum::<f32>();
        while frozen > 0 && sum(frozen) > view - 90.0 * self.scale {
            frozen -= 1;
        }
        let edge = sum(frozen);
        let (mut x, mut stays, mut left) = (vec![0.0; n], vec![false; n], 0.0);
        for (k, c) in s.order.iter().copied().enumerate() {
            stays[c] = k < frozen;
            x[c] = if stays[c] { left } else { left - scroll };
            left += w[c];
        }
        let before: Vec<usize> = ui.state(id.with("order"));
        if before != s.order {
            if before.len() == n && s.drawn.len() == n {
                for c in 0..n {
                    ui.set_animation(id.with(("x", c)), s.drawn[c] - x[c]);
                }
                ui.set_state(id.with("moving"), true);
            }
            ui.set_state(id.with("order"), s.order.clone());
        }
        // Only asked for after something has moved.
        if ui.state::<bool>(id.with("moving")) || s.drag.is_some() {
            let mut rest = true;
            for (c, x) in x.iter_mut().enumerate() {
                let off = id.with(("x", c));
                if let (Some(d), Some(p)) = (s.drag.as_ref().filter(|d| d.column == c), pointer) {
                    let at = (p - d.grab).clamp(-w[c] * 0.4, (view - w[c] * 0.6).max(0.0));
                    ui.set_animation(off, at - *x);
                    *x = at;
                    rest = false;
                } else {
                    let by = ui.animate(off, 0.0, Spring::SNAPPY);
                    rest &= by == 0.0;
                    *x += by;
                }
            }
            ui.set_state(id.with("moving"), !rest);
        }
        s.drawn.clone_from(&x);
        Columns { order: s.order.clone(), frozen, edge, x, w, stays }
    }

    /// The row of headings. It turns into glass while rows pass below it.
    #[allow(clippy::too_many_arguments)]
    fn header(&self, ui: &mut Ui, id: Id, heads: &[(Response, Option<TableSort>)], font: &TextStyle, cols: &Columns, lifted: Option<usize>, view: Vec2, scroll: Vec2) {
        let t = ui.theme();
        let (k, head, pad) = (self.scale, self.head(), self.pad());
        let floating = (scroll.y / 14.0).clamp(0.0, 1.0);
        let style = Style::row().size(view.x, head).absolute(Some(scroll.x), Some(scroll.y), None, None);
        let line = t.separator.fade(1.2 * (1.0 - floating));
        let bar = Node::new(id.with("header"), style).glass(t.glass_heading(), self.corner(), GlassState { amount: floating, touch: None });
        let bar = bar.paint(move |p, r| {
            let px = 1.0 / p.scale_factor();
            p.rect(rect(r.x + pad, r.bottom() - px, r.w - 2.0 * pad, px), 0.0, line);
        });
        let some = |ui: &mut Ui, stays: bool, from: f32| {
            let all = || cols.order.iter().copied().filter(|c| cols.stays[*c] == stays && lifted != Some(*c));
            for c in all() {
                self.heading(ui, &heads[c], font, c, cols.x[c] + from, cols.w[c]);
            }
            for c in all().filter(|c| self.columns[*c].resizable) {
                let eid = id.with(("edge", c));
                // Already asked in this frame, so this only reads.
                let r = ui.interact(eid, Sense::HOVER);
                let hot = ui.animate_bool(eid.with("hot"), r.hovered || r.pressed, Spring::SNAPPY).max(0.0);
                let held = ui.animate_bool(eid.with("held"), r.pressed, Spring::SMOOTH).clamp(0.0, 1.0);
                let last = cols.order.last() == Some(&c);
                let x = cols.x[c] + from + cols.w[c] - if last { 10.0 } else { 5.0 };
                let style = Style::row().size(10.0, head).absolute(Some(x), Some(0.0), None, None);
                let color = t.separator.fade(1.4).lerp(t.text_secondary, hot.min(1.0)).lerp(t.accent, held);
                let tall = view.y;
                ui.leaf(Node::new(eid, style).paint(move |p, b| {
                    let size = vec2(1.0 + 2.0 * hot, (14.0 + 6.0 * hot) * k);
                    p.rect(crate::geom::Rect::from_center_size(b.center(), size), 1.5, if last { color.fade(hot.min(1.0)) } else { color });
                    // While it moves, show where the edge goes through the rows.
                    p.rect(rect(b.center().x - 0.5, b.bottom(), 1.0, (tall - head).max(0.0)), 0.0, color.fade(0.5 * held));
                }));
            }
        };
        ui.add(bar, |ui| {
            if cols.frozen == 0 {
                return some(ui, false, 0.0);
            }
            let style = Style::row().size((view.x - cols.edge).max(0.0), head).absolute(Some(cols.edge), Some(0.0), None, None);
            ui.add(Node::new(id.with("header-rest"), style).clip(0.0).clip_bleed(0.0, 1.0e4), |ui| some(ui, false, -cols.edge));
            some(ui, true, 0.0);
        });
    }

    /// One heading.
    fn heading(&self, ui: &mut Ui, (r, active): &(Response, Option<TableSort>), font: &TextStyle, column: usize, x: f32, w: f32) {
        let (t, c) = (ui.theme(), &self.columns[column]);
        let hover = ui.animate_bool(r.id.with("hover"), r.hovered && c.sortable, Spring::SMOOTH).clamp(0.0, 1.0);
        let press = ui.animate_bool(r.id.with("press"), r.pressed && c.sortable, Spring::TIGHT).clamp(0.0, 1.0);
        let on = ui.animate_bool(r.id.with("on"), active.is_some(), Spring::SMOOTH).clamp(0.0, 1.0);
        // Down for descending. A column that was not sorted starts pointing up.
        let down = ui.animate_bool(r.id.with("down"), active.is_some_and(|s| s.descending), Spring::new(0.40, 0.66));
        if c.sortable && r.hovered {
            ui.set_cursor(CursorIcon::Pointer);
        }
        let mut sem = Semantics::new(if c.sortable { Role::Button } else { Role::Label }, &*c.title);
        sem.value = active.map(|s| ui.tr(if s.descending { "descending" } else { "ascending" }).to_string());
        ui.describe(r.id, sem);
        let color = t.text_secondary.lerp(t.text, on.max(hover * 0.8));
        let (fill, focus) = (t.fill_hover.fade(0.8 * hover + 0.5 * press), t.focus);
        let ring = r.focus_visible;
        let (k, radius) = (self.scale, self.round() - 3.0);
        let justify = match c.align {
            TextAlign::Start => Justify::Start,
            TextAlign::Center => Justify::Center,
            TextAlign::End => Justify::End,
        };
        let style = Style::row().size(w, self.head()).padding((self.pad(), 0.0)).gap(4.0 * k).justify(justify).absolute(Some(x), Some(0.0), None, None);
        let node = Node::new(r.id, style).clip(0.0).paint(move |p, b| {
            let b = b.expand2(-3.0, -4.0);
            p.rect(b, radius, fill);
            if ring {
                focus_ring(p, b.expand(-2.0), Radii::all(radius - 2.0), focus);
            }
        });
        let arrow = |ui: &mut Ui| {
            if !c.sortable {
                return;
            }
            let color = color.fade(on.max(hover * 0.45));
            let turn = down * std::f32::consts::PI;
            ui.leaf(Node::new(r.id.with("arrow"), Style::row().size(12.0 * k, 12.0 * k).shrink(0.0)).paint(move |p, b| {
                p.icon_rotated(icons::ARROW_UP, b, color, turn);
            }));
        };
        ui.add(node, |ui| {
            // Beside the text, on the side where there is room.
            if c.align == TextAlign::End {
                arrow(ui);
            }
            let spec = TextSpec::new(c.title.clone(), font.clone()).ellipsis();
            ui.text_node(r.id.with("text"), Style::row(), spec, color);
            if c.align != TextAlign::End {
                arrow(ui);
            }
        });
    }
}

/// How the editing of a cell ends.
#[derive(Clone, Copy)]
enum Done {
    Enter,
    Leave,
    Drop,
}

/// The field in a cell that is being edited.
fn cell_editor(ui: &mut Ui, e: &mut CellEdit, title: &str, row: f32, k: f32) -> Option<Done> {
    let t = ui.theme();
    let id = e.field();
    let size = if row < 28.0 * k { t.caption.clone() } else { t.body.clone() };
    let mut edit = Edit::begin(ui, id, &mut e.text, size, EditOptions { select_all: true, ..Default::default() });
    if edit.resp.focused {
        ui.keep_escape(id);
    }
    let skin = FieldSkin::new(ui, &edit, false, 7.0 * k, super::text_field::Face::Well);
    // The text stays where the cell had it.
    let style = Style::row().grow(1.0).align_self(crate::style::Align::Stretch).padding((PAD * k - 4.5, 0.0)).min_width(0.0);
    let look = EditLook::new(&t, None);
    let node = skin.node(ui, id, style);
    ui.add(node, |ui| edit.line(ui, &e.text, &look));
    ui.describe(id, Semantics::new(Role::TextField, title).value(&*e.text));
    let r = edit.end(ui);
    if r.submitted {
        Some(Done::Enter)
    } else {
        r.lost_focus.then_some(Done::Leave)
    }
}

/// The arrow of a row that unfolds, moved to the right by its depth.
fn fold_arrow(ui: &mut Ui, id: Id, b: Branch, row: f32, k: f32) {
    let t = ui.theme();
    let shift = b.depth.min(40) as f32 * 18.0 * k;
    let v = ui.animate_bool(id.with("open"), b.open, Spring::SNAPPY);
    let hover = b.parent && ui.is_under_pointer(id);
    let color = t.text_secondary.lerp(t.text, if hover { 0.8 } else { 0.0 });
    ui.leaf(Node::new(id.with("indent"), Style::row().width(shift).margin(crate::geom::Edges::new(-4.0 * k, 0.0, -8.0 * k, 0.0)).shrink(0.0)));
    let style = Style::row().size(16.0 * k, row.min(26.0 * k)).margin(crate::geom::Edges::new(0.0, 0.0, -2.0 * k, 0.0)).shrink(0.0);
    ui.leaf(Node::new(id, style).paint(move |p, r| {
        if b.parent {
            p.icon_rotated(icons::CHEVRON_RIGHT, r.centered_square(13.0 * k), color, v * std::f32::consts::FRAC_PI_2);
        }
    }));
}

fn share(c: &TableColumn) -> f32 {
    match c.width {
        Width::Share(n) => n,
        _ => 0.0,
    }
}

impl Ui {
    /// One line of text in a table cell, shortened when the column is too narrow.
    pub fn table_text(&mut self, text: impl Into<Arc<str>>) {
        let text = text.into();
        if let Some(v) = &mut self.cell_value {
            v.get_or_insert_with(|| text.clone());
        }
        Label::new(text).ellipsis().show(self);
    }
    /// What the user edits in a table cell, when it is not the text the cell shows: the cell
    /// says `¥1,200.00` and its value is `1200`. See [`TableColumn::editable`].
    pub fn table_value(&mut self, value: impl Into<Arc<str>>) {
        if let Some(v) = &mut self.cell_value {
            *v = Some(value.into());
        }
    }
}
