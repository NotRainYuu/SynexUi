//! A tree of folders and files, or of anything else that nests.

use super::list::{PatchLook, RowPatches, RowPlace, RowSlot, ViewWindow, cover, given, land, patch_node_late, row_patches, row_scale, spacer, title_room};
use super::menu::{ContextMenu, MenuUi, keeps_menu_row, menu_place, show_row_menu};
use super::{Label, Tone, styled};
use crate::anim::Spring;
use crate::color::Color;
use crate::geom::{Rect, rect};
use crate::icons::{self, Icon};
use crate::id::Id;
use crate::input::{Event, Key, Modifiers};
use crate::style::{Style, Styled};
use crate::ui::{Node, Response, Role, Semantics, Sense, Ui};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::f32::consts::FRAC_PI_2;
use std::hash::Hash;
use std::rc::Rc;
use std::sync::Arc;

/// One row of a [`Tree`]: a key that is unique among its siblings and in the selection,
/// and a label.
pub struct TreeItem<'a, K> {
    key: K,
    label: &'a str,
    detail: Option<&'a str>,
    icons: Option<(Icon, Icon)>,
    color: Option<Color>,
    open: bool,
    enabled: bool,
    trailing: Option<RowSlot<'a>>,
}

impl<'a, K> TreeItem<'a, K> {
    pub fn new(key: K, label: &'a str) -> Self {
        TreeItem { key, label, detail: None, icons: None, color: None, open: false, enabled: true, trailing: None }
    }
    /// Quiet text at the end, for example a size.
    pub fn detail(mut self, s: &'a str) -> Self {
        self.detail = Some(s);
        self
    }
    /// Instead of the folder or the sheet of paper.
    pub fn icon(self, i: Icon) -> Self {
        self.icon_pair(i, i)
    }
    /// One icon while closed and one while open.
    pub fn icon_pair(mut self, closed: Icon, open: Icon) -> Self {
        self.icons = Some((closed, open));
        self
    }
    /// Colour of the icon.
    pub fn tint(mut self, c: Color) -> Self {
        self.color = Some(c);
        self
    }
    /// Unfolded when it appears for the first time.
    pub fn start_open(mut self) -> Self {
        self.open = true;
        self
    }
    /// `false` fades the row, and it cannot be chosen or opened; the keyboard passes over it. Its
    /// arrow still works, and what is in it can be chosen.
    pub fn enabled(mut self, on: bool) -> Self {
        self.enabled = on;
        self
    }
    /// Any widgets at the end of the row. Only called while the row can be seen.
    pub fn trailing(mut self, f: impl FnOnce(&mut Ui) + 'a) -> Self {
        self.trailing = Some(Box::new(f));
        self
    }
}

/// What happened in a tree.
#[derive(Clone, Debug)]
pub struct TreeResponse<K> {
    /// `changed` is set when the user changed the selection.
    pub response: Response,
    /// Double-clicked, or Enter was pressed on a row without children: open it.
    pub activated: Option<K>,
    /// Folded (`false`) or unfolded (`true`) by the user.
    pub toggled: Option<(K, bool)>,
    /// Clicked with the right button.
    pub secondary_clicked: Option<K>,
    /// What a menu is about, where the row is and whether it is gone.
    menu: (Option<K>, Rect, bool),
}

impl<K: Clone> TreeResponse<K> {
    /// A menu for a row, opened with a right click on it, or with the menu key or Shift+F10
    /// for the selected one. The closure gets the key of the row.
    ///
    /// ```no_run
    /// # use synex_ui::prelude::*;
    /// # fn demo(ui: &mut Ui, selected: &mut Option<&'static str>, copied: &mut String) {
    /// let out = Tree::new().show(ui, selected, |t| {
    ///     t.leaf(TreeItem::new("main", "main.rs"));
    /// });
    /// out.context_menu(ui, |m, key| {
    ///     if m.item("Copy name").clicked() {
    ///         *copied = key.to_string();
    ///     }
    /// });
    /// # }
    /// ```
    pub fn context_menu<R>(self, ui: &mut Ui, f: impl FnOnce(&mut MenuUi, &K) -> R) -> Self {
        ui.has_row_menu(&self.response);
        if let (Some(key), place, gone) = &self.menu {
            show_row_menu(ui, &self.response, self.secondary_clicked.is_some(), *gone, *place, |m| f(m, key));
        }
        self
    }
}

/// Nested rows that fold and unfold, with one of them selected.
///
/// Children are described in closures that only run while their parent is open, so
/// expensive ones, such as reading a folder, cost nothing before. Only visible rows are
/// built; put a large tree into a [`ScrollArea`](super::ScrollArea).
///
/// Keyboard: up, down, Home and End move, right unfolds or goes to the first child, left
/// folds or goes to the parent, typing jumps to a name.
///
/// ```no_run
/// # use synex_ui::prelude::*;
/// # fn demo(ui: &mut Ui, selected: &mut Option<&'static str>) {
/// Tree::new().show(ui, selected, |t| {
///     t.branch(TreeItem::new("src", "src").start_open(), |t| {
///         t.leaf(TreeItem::new("main", "main.rs"));
///         t.leaf(TreeItem::new("lib", "lib.rs").detail("4 KB"));
///     });
/// });
/// # }
/// ```
pub struct Tree {
    row: Option<f32>,
    indent: Option<f32>,
    guides: bool,
    click_toggles: bool,
    radius: Option<f32>,
    label: Arc<str>,
    enabled: bool,
    id: Option<Id>,
    style: Style,
}
styled!(Tree);

impl Default for Tree {
    fn default() -> Self {
        Tree::new()
    }
}

/// A row as it was in the last frame, for the keyboard.
#[derive(Clone, Copy)]
struct Flat {
    id: Id,
    parent: Option<u32>,
    branch: bool,
    open: bool,
    enabled: bool,
}

#[derive(Clone, Copy)]
struct Fold {
    open: bool,
    /// Still folding or unfolding.
    moving: bool,
}

#[derive(Default)]
struct TreeState {
    flat: Vec<Flat>,
    folds: HashMap<Id, Fold>,
    cursor: Option<Id>,
    typed: String,
    typed_at: f64,
    view: ViewWindow,
    keyed: bool,
    focused: bool,
    /// The row whose context menu is open, and its place in `flat`.
    menu: Option<(Id, usize)>,
}

/// The vertical line that shows what belongs to an open row.
struct Guide {
    x: f32,
    top: f32,
    bottom: f32,
    color: Color,
}

/// Looking for a name that was typed.
struct Search {
    text: String,
    /// Skip the row the cursor is on.
    next: bool,
    passed: bool,
}

/// Adds rows to a [`Tree`].
pub struct TreeUi<'a, K> {
    ui: &'a mut Ui,
    tree: Id,
    selected: &'a mut Option<K>,
    row: f32,
    indent: f32,
    /// How large everything is compared to the design.
    scale: f32,
    show_guides: bool,
    click_toggles: bool,
    window: (f32, f32),
    folds: HashMap<Id, Fold>,
    flat: Vec<Flat>,
    places: Vec<RowPlace>,
    guides: Vec<Guide>,

    y: f32,
    depth: usize,
    scope: Id,
    parent: Option<u32>,
    /// How far the rows around are unfolded: spacing and visibility.
    stretch: f32,
    fade: f32,

    /// Row to select, found by the keyboard.
    goto: Option<Id>,
    /// Row to fold or unfold.
    flip: Option<Id>,
    enter: bool,
    before: Option<Id>,
    /// Rows around the selected one in the last frame, innermost first.
    ancestors: Vec<Id>,
    width: f32,
    search: Option<Search>,
    found: [Option<(K, Id, f32)>; 2],
    cursor: Option<(Id, f32)>,
    changed: bool,
    activated: Option<K>,
    toggled: Option<(K, bool)>,
    secondary: Option<K>,
    /// The row a context menu is about, and its key once it was found.
    menu: (Option<Id>, Option<K>),
    /// Its place in the last frame, and the key of the row that is there now.
    menu_at: (usize, Option<K>),
    pressed: bool,
}

impl Tree {
    pub fn new() -> Self {
        Tree { row: None, indent: None, guides: true, click_toggles: false, radius: None, label: "Tree".into(), enabled: true, id: None, style: Style::column() }
    }
    /// 30 unless set, and more or less in a [scaled](crate::theme::Theme::scaled) theme.
    pub fn row_height(mut self, v: f32) -> Self {
        self.row = given(v).map(|v| v.max(8.0));
        self
    }
    /// How much further right children start.
    pub fn indent(mut self, v: f32) -> Self {
        self.indent = given(v);
        self
    }
    /// Leave out the lines that connect children.
    pub fn no_guides(mut self) -> Self {
        self.guides = false;
        self
    }
    /// A single click anywhere on a row with children folds it, not only the arrow.
    pub fn click_toggles(mut self) -> Self {
        self.click_toggles = true;
        self
    }
    /// Corner radius of the highlight.
    pub fn radius(mut self, r: f32) -> Self {
        self.radius = Some(r);
        self
    }
    /// What the tree shows, for screen readers.
    pub fn label(mut self, text: impl Into<Arc<str>>) -> Self {
        self.label = text.into();
        self
    }
    pub fn id(mut self, id: Id) -> Self {
        self.id = Some(id);
        self
    }

    /// `false` fades it and makes it ignore the user.
    pub fn enabled(mut self, on: bool) -> Self {
        self.enabled = on;
        self
    }
    pub fn show<K: Clone + PartialEq + Hash>(mut self, ui: &mut Ui, selected: &mut Option<K>, f: impl FnOnce(&mut TreeUi<K>)) -> TreeResponse<K> {
        crate::widgets::dressed!(self, ui, show(selected, f));
        if !self.enabled {
            return ui.disabled(true, |ui| self.enabled(true).show(ui, selected, f));
        }
        let id = self.id.unwrap_or_else(|| ui.make_id("tree"));
        let k = row_scale(ui);
        let row = self.row.unwrap_or(30.0 * k);
        let (rows_id, reveal_id) = (id.with("rows"), id.with("reveal"));
        let mut s = ui.with_state(id, |s: &mut TreeState| std::mem::take(s));
        let base = ui.interact(id, Sense::FOCUS);
        let window = s.view.update(ui, rows_id);
        let (mut goto, mut flip, mut enter, mut search, mut reveal) = (None, None, false, None, false);
        let at = |s: &TreeState| s.cursor.and_then(|c| s.flat.iter().position(|r| r.id == c));

        if base.focused && !s.flat.is_empty() {
            let last = s.flat.len() as i64 - 1;
            let page = (((s.view.exact.1 - s.view.exact.0) / row) as i64 - 2).max(1);
            let far = i64::MAX / 2;
            for (key, by) in [(Key::Down, 1), (Key::Up, -1), (Key::PageDown, page), (Key::PageUp, -page), (Key::Home, -far), (Key::End, far)] {
                while ui.consume_key(Modifiers::NONE, key) {
                    // Without a selection the first press goes to the end one comes from.
                    let from = goto.and_then(|g| s.flat.iter().position(|r| r.id == g)).or_else(|| at(&s));
                    let to = from.map_or(if key == Key::Up { last } else if by == far { far } else { 0 }, |c| c as i64 + by);
                    let down = matches!(key, Key::Down | Key::PageDown | Key::Home);
                    let to = land(to.clamp(0, last) as usize, from, s.flat.len(), down, &|i| s.flat[i].enabled);
                    goto = to.map(|i| s.flat[i].id).or(goto);
                }
            }
            for (key, unfold) in [(Key::Right, true), (Key::Left, false)] {
                if !ui.consume_key(Modifiers::NONE, key) {
                    continue;
                }
                s.keyed = true;
                let Some(c) = at(&s) else { continue };
                let r = s.flat[c];
                if r.branch && r.open != unfold {
                    flip = Some(r.id);
                } else if unfold {
                    // The first one in it that can be chosen, however deep.
                    goto = s.flat[c + 1..].iter().take_while(|n| n.parent >= Some(c as u32)).find(|n| n.enabled).map(|n| n.id);
                } else {
                    let above = |p: &Flat| s.flat.get(p.parent? as usize);
                    goto = std::iter::successors(above(&r), |p| above(p)).find(|p| p.enabled).map(|p| p.id);
                }
            }
            enter = ui.consume_key(Modifiers::NONE, Key::Enter);
            if ui.menu_key_waits() {
                // The menu is about a selected row that can be seen.
                goto = goto.or(s.cursor.filter(|_| at(&s).is_some_and(|c| s.flat[c].enabled)));
            }
            // Typing finds a name. Space is part of names once something was typed.
            let now = ui.time();
            let mut text = String::new();
            let started = now - s.typed_at < 0.9 && !s.typed.is_empty();
            ui.consume_events(|e, m| match e {
                Event::Text(t) | Event::ImeCommit(t) if !m.command() && !m.alt && (started || !t.trim().is_empty()) => {
                    text.push_str(t);
                    true
                }
                _ => false,
            });
            if !text.is_empty() {
                if !started {
                    s.typed.clear();
                }
                s.typed_at = now;
                s.typed.push_str(&text.to_lowercase());
                // The same letter again goes to the next name that starts with it.
                let first = s.typed.chars().next();
                let same = s.typed.chars().all(|c| Some(c) == first);
                let text = if same { first.map(String::from).unwrap_or_default() } else { s.typed.clone() };
                search = Some(Search { next: same, text, passed: s.cursor.is_none() });
            }
            if base.focus_visible && s.cursor.is_none() && !s.focused {
                goto = s.flat.iter().find(|r| r.enabled).map(|r| r.id);
            }
            reveal = goto.is_some() || (base.focus_visible && !s.focused);
        }
        s.keyed |= goto.is_some() || search.is_some();
        s.focused = base.focused;

        let patches: Rc<RefCell<RowPatches>> = Rc::default();
        let mut ancestors = Vec::new();
        let here = at(&s);
        let usable = here.is_none_or(|c| s.flat[c].enabled);
        let mut up = here.and_then(|c| s.flat[c].parent);
        while let Some(r) = up.and_then(|p| s.flat.get(p as usize)) {
            ancestors.push(r.id);
            up = r.parent;
        }
        let width = ui.rect_of(rows_id).map_or(f32::MAX, |r| r.w);
        let (radius, ring) = (self.radius.unwrap_or(9.0 * k), base.focus_visible || (base.focused && s.keyed));
        let about = if keeps_menu_row(ui, &base) { s.menu } else { goto.or(s.cursor.filter(|_| usable)).map(|c| (c, 0)) };
        let out = ui.add(Node::new(id, self.style.clone()), |ui| {
            ui.add(Node::new(rows_id, Style::column().shrink(0.0)), |ui| {
                // Filled in once all rows are known, but drawn below them.
                patch_node_late(ui, rows_id.with("patches"), patches.clone());
                let guide_node = Rc::new(RefCell::new(Vec::<Guide>::new()));
                let late = guide_node.clone();
                ui.leaf(Node::new(rows_id.with("guides"), cover()).paint(move |p, r| {
                    let w = (1.0 / p.scale_factor()).max(1.0);
                    for g in late.borrow().iter() {
                        p.rect(rect(r.x + g.x - w * 0.5, r.y + g.top, w, g.bottom - g.top), w * 0.5, g.color);
                    }
                }));
                let mut t = TreeUi {
                    ui,
                    tree: id,
                    selected,
                    row,
                    indent: self.indent.unwrap_or(18.0 * k),
                    scale: k,
                    show_guides: self.guides,
                    click_toggles: self.click_toggles,
                    window,
                    folds: std::mem::take(&mut s.folds),
                    flat: Vec::with_capacity(s.flat.len() + 8),
                    places: Vec::new(),
                    guides: Vec::new(),
                    y: 0.0,
                    depth: 0,
                    scope: rows_id,
                    parent: None,
                    stretch: 1.0,
                    fade: 1.0,
                    goto,
                    flip,
                    enter,
                    before: s.cursor,
                    ancestors,
                    width,
                    search,
                    found: [None, None],
                    cursor: None,
                    changed: false,
                    activated: None,
                    toggled: None,
                    secondary: None,
                    menu: (about.map(|a| a.0), None),
                    menu_at: (about.map_or(0, |a| a.1), None),
                    pressed: false,
                };
                f(&mut t);
                let [after, any] = std::mem::take(&mut t.found);
                if let Some((key, row, y)) = after.or(any) {
                    t.changed |= t.selected.as_ref() != Some(&key);
                    *t.selected = Some(key);
                    t.cursor = Some((row, y));
                    for p in &mut t.places {
                        p.selected = p.id == row;
                        p.cursor = p.selected;
                    }
                    reveal = true;
                }
                spacer(t.ui, rows_id.with("end"), t.y);
                if let Some((_, y)) = t.cursor {
                    let style = Style::row().height(row).absolute(Some(0.0), Some(y), Some(0.0), None);
                    t.ui.leaf(Node::new(reveal_id, style).inert(true));
                }
                // The keyboard goes on where a removed row was.
                let old = std::mem::replace(&mut s.flat, std::mem::take(&mut t.flat));
                s.cursor = t.cursor.map(|c| c.0).or_else(|| stand_in(&old, &s.flat, s.cursor?));
                for p in &mut t.places {
                    p.cursor = Some(p.id) == s.cursor;
                }
                let look = PatchLook { radius, joined: false, multiple: false, count: t.selected.is_some() as usize, ring, lines: None };
                *patches.borrow_mut() = row_patches(t.ui, id, &t.places, &look);
                *guide_node.borrow_mut() = std::mem::take(&mut t.guides);
                s.folds = std::mem::take(&mut t.folds);
                s.keyed &= !t.pressed;
                let (row, key) = t.menu;
                let gone = key.is_none();
                s.menu = row.map(|r| (r, s.flat.iter().position(|f| f.id == r).unwrap_or(t.menu_at.0)));
                let place = menu_place(t.ui, &base, row);
                TreeResponse {
                    response: Response { changed: t.changed, ..base },
                    activated: t.activated.take(),
                    toggled: t.toggled.take(),
                    secondary_clicked: t.secondary.take(),
                    menu: (key.or(t.menu_at.1), place, gone),
                }
            })
        });
        if reveal {
            ui.scroll_into_view(reveal_id);
        }
        ui.describe(id, Semantics::new(Role::List, &*self.label).active(s.cursor));
        ui.set_state(id, s);
        out
    }
}

/// The row itself while it is there, or else the next one that still is.
fn stand_in(old: &[Flat], new: &[Flat], row: Id) -> Option<Id> {
    if new.iter().any(|r| r.id == row) {
        return Some(row);
    }
    let there: HashSet<Id> = new.iter().map(|r| r.id).collect();
    let i = old.iter().position(|r| r.id == row)?;
    old[i + 1..].iter().chain(old[..i].iter().rev()).map(|r| r.id).find(|id| there.contains(id))
}

const FOLD: Spring = Spring::new(0.34, 0.80);

/// Start folding or unfolding a row.
fn fold(ui: &mut Ui, folds: &mut HashMap<Id, Fold>, row: Id, was: bool, open: bool) {
    if !folds.get(&row).is_some_and(|f| f.moving) {
        ui.set_animation(row.with("fold"), if was { 1.0 } else { 0.0 });
    }
    folds.insert(row, Fold { open, moving: true });
}

impl<K: Clone + PartialEq + Hash> TreeUi<'_, K> {
    /// A row without children.
    pub fn leaf(&mut self, item: TreeItem<K>) {
        self.add(item, None::<fn(&mut Self)>);
    }
    /// A row with children. The closure adds them; it only runs while they can be seen.
    pub fn branch(&mut self, item: TreeItem<K>, children: impl FnOnce(&mut Self)) {
        self.add(item, Some(children));
    }

    fn add(&mut self, item: TreeItem<K>, children: Option<impl FnOnce(&mut Self)>) {
        let TreeItem { key, label, detail, icons, color, open: start_open, enabled, trailing } = item;
        let own = self.scope.with(&key);
        let mut id = own;
        let branch = children.is_some();
        let (y, h) = (self.y, self.row * self.stretch);
        self.y += h;
        let mut open = branch && self.folds.get(&id).map_or(start_open, |f| f.open);
        let me = self.flat.len();
        self.flat.push(Flat { id, parent: self.parent, branch, open, enabled });
        if self.menu.0 == Some(own) && self.menu.1.is_none() {
            self.menu.1 = Some(key.clone());
        }
        if self.menu.0.is_some() && (me == 0 || me == self.menu_at.0) {
            self.menu_at.1 = Some(key.clone());
        }

        // The keyboard may be about this row.
        if self.goto == Some(id) {
            self.goto = None;
            if enabled {
                self.select(&key);
            }
        }
        if let Some(q) = &mut self.search {
            let hit = enabled && label.to_lowercase().starts_with(&q.text);
            let here = self.before == Some(id);
            if hit && self.found[0].is_none() && (q.passed || (here && !q.next)) {
                self.found[0] = Some((key.clone(), id, y));
            } else if hit && self.found[1].is_none() {
                self.found[1] = Some((key.clone(), id, y));
            }
            q.passed |= here;
        }
        let was = open;
        if branch && self.flip == Some(own) {
            self.flip = None;
            open = !open;
        }
        let mut chosen = self.selected.as_ref() == Some(&key);
        if chosen && std::mem::take(&mut self.enter) && enabled {
            if branch {
                open = !open;
            } else {
                self.activated = Some(key.clone());
            }
        }

        let visible = y + h > self.window.0 && y < self.window.1 && self.fade > 0.01;
        let mut hover = (false, false);
        if visible {
            // Siblings with the same key would be one and the same widget.
            while self.places.iter().any(|p| p.id == id) {
                id = id.with("again");
            }
        }
        let arrow = id.with("arrow");
        if visible {
            let r = self.ui.disabled(!enabled, |ui| ui.interact(id, Sense::TAP));
            self.ui.is_menu_row(id, self.tree);
            let a = if branch { self.ui.interact(arrow, Sense::TAP) } else { Response { clicked: false, hovered: false, ..r } };
            let menu = ContextMenu::asked(self.ui, &r);
            if r.press_started || menu {
                self.select(&key);
                (chosen, self.pressed) = (true, true);
            }
            if menu {
                self.menu = (Some(own), Some(key.clone()));
                self.secondary = Some(key.clone());
                self.ui.focus(self.tree);
            }
            if a.clicked || (branch && (r.double_clicked || (r.clicked && self.click_toggles))) {
                open = !open;
            } else if r.double_clicked {
                self.activated = Some(key.clone());
            }
            hover = (r.hovered, r.pressed);
        }
        if open != was {
            fold(self.ui, &mut self.folds, id, was, open);
            self.toggled = Some((key.clone(), open));
            self.flat[me].open = open;
            // The selected row would disappear, so its place is taken by this one.
            if !open && enabled && self.ancestors.contains(&id) {
                self.select(&key);
                chosen = true;
            }
        }
        if chosen {
            self.cursor = Some((own, y));
        }
        let v = if branch { self.unfolded(id, open) } else { 0.0 };
        let k = self.scale;
        // Deep rows must keep some room for their label.
        let shift = (self.depth as f32 * self.indent).min((self.width - 130.0 * k).max(0.0));
        // What the arrow, the icon and the padding leave.
        let free = (self.width - shift - 64.0 * k).max(0.0);

        if visible {
            self.places.push(RowPlace {
                id,
                top: y,
                bottom: y + h,
                hovered: hover.0,
                pressed: hover.1,
                selected: chosen,
                cursor: chosen,
                line: false,
                fade: self.fade,
                off: !enabled,
            });
            let ui = &mut *self.ui;
            let t = ui.theme();
            let mut sem = Semantics::new(Role::TreeItem, label).toggled(chosen);
            if branch {
                sem = sem.expanded(open);
            }
            sem.value = detail.map(Into::into);
            ui.disabled(!enabled, |ui| ui.describe(id, sem));
            let style = Style::row().height(h).absolute(Some(0.0), Some(y), Some(0.0), None).padding((8.0 * k + shift, 0.0, 10.0 * k, 0.0)).gap(6.0 * k);
            ui.disabled(!enabled, |ui| ui.add(Node::new(id, style).opacity(self.fade), |ui| {
                ui.with_scope(id, |ui| {
                    let color_of_arrow = t.text_secondary.lerp(t.text, if hover.0 { 0.6 } else { 0.0 });
                    let arrow_style = Style::row().size(16.0 * k, self.row.min(24.0 * k)).shrink(0.0);
                    ui.leaf(Node::new(arrow, arrow_style).paint(move |p, r| {
                        if branch {
                            p.icon_rotated(icons::CHEVRON_RIGHT, r.centered_square(13.0 * k), color_of_arrow, v * FRAC_PI_2);
                        }
                    }));
                    let (closed, opened) = icons.unwrap_or(if branch { (icons::FOLDER, icons::FOLDER_OPEN) } else { (icons::FILE, icons::FILE) });
                    let color = color.unwrap_or(if branch { t.focus } else { t.text_secondary });
                    ui.leaf(Node::new(id.with("icon"), Style::row().size(17.0 * k, 17.0 * k).shrink(0.0)).paint(move |p, r| {
                        let v = v.clamp(0.0, 1.0);
                        if closed == opened {
                            return p.icon(closed, r, color);
                        }
                        p.icon(closed, r, color.fade(1.0 - v));
                        p.icon(opened, r, color.fade(v));
                    }));
                    let label: Arc<str> = label.into();
                    let room = title_room(ui, &label, &t.body).min(free);
                    Label::new(label).ellipsis().grow(1.0).min_width(room).show(ui);
                    // The end of a size or a date says nothing; without room it is left out.
                    let fits = |ui: &mut Ui, d: &str| room + 6.0 * k + title_room(ui, &d.into(), &t.caption) <= free;
                    if let Some(d) = detail.filter(|d| fits(ui, d)) {
                        Label::new(d).font(t.caption.clone()).tone(Tone::Secondary).ellipsis().show(ui);
                    }
                    if let Some(f) = trailing {
                        f(ui);
                    }
                });
            }));
        }

        let Some(children) = children.filter(|_| open || v > 0.004) else { return };
        let around = (self.depth, self.scope, self.parent, self.stretch, self.fade);
        self.depth += 1;
        self.scope = id;
        self.parent = Some(me as u32);
        self.stretch *= v.max(0.0);
        let shown = ((v - 0.25) / 0.6).clamp(0.0, 1.0);
        self.fade *= shown * shown * (3.0 - 2.0 * shown);
        let top = self.y;
        children(self);
        let bottom = self.y;
        if self.show_guides && bottom - top > 6.0 && bottom > self.window.0 && top < self.window.1 {
            let t = self.ui.theme();
            let lit = self.ui.animate_bool(id.with("guide"), self.ancestors.first() == Some(&id), Spring::SMOOTH).clamp(0.0, 1.0);
            let color = t.separator.lerp(t.text_tertiary, lit).fade(self.fade);
            self.guides.push(Guide { x: 16.0 * k + shift, top: top + 1.0, bottom: bottom - 4.0, color });
        }
        (self.depth, self.scope, self.parent, self.stretch, self.fade) = around;
    }

    fn select(&mut self, key: &K) {
        self.changed |= self.selected.as_ref() != Some(key);
        *self.selected = Some(key.clone());
    }

    /// How far a row is unfolded, 0 to 1 and a little more. Only rows that were touched
    /// have an animation.
    fn unfolded(&mut self, id: Id, open: bool) -> f32 {
        let target = if open { 1.0 } else { 0.0 };
        match self.folds.get_mut(&id) {
            Some(f) if f.moving => {
                let v = self.ui.animate(id.with("fold"), target, if open { FOLD } else { Spring::new(0.24, 1.0) });
                f.moving = v != target;
                v
            }
            _ => target,
        }
    }
}
