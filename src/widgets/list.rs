//! Lists: selectable, reorderable rows, and virtual lists for very many of them.
//!
//! The helpers at the end (cursor, gliding patches, visible window) are shared with
//! [`Tree`](super::Tree) and [`Table`](super::Table).

use super::accordion::icon_tile;
use super::menu::{ContextMenu, MenuUi, RowMenu};
use super::{Label, ScrollArea, Tone, icon_node, styled};
use crate::anim::Spring;
use crate::color::{Color, Fill};
use crate::geom::{Edges, Radii, Rect, rect, vec2};
use crate::icons::{self, Icon};
use crate::id::Id;
use crate::input::{CursorIcon, Key, Modifiers};
use crate::paint::{GlassState, Painter};
use crate::style::{Align, Justify, Style, Styled};
use crate::text::{TextSpec, TextStyle};
use crate::ui::{Node, Response, Role, Semantics, Sense, Ui};
use std::cell::RefCell;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::hash::{BuildHasher, Hash};
use std::rc::Rc;
use std::sync::Arc;

// --- Selection ---------------------------------------------------------------

/// Where a list, virtual list or table keeps the keys of the selected rows.
///
/// The type you pass decides what the user can do: `Option<K>` holds one row,
/// `HashSet<K>`, `BTreeSet<K>` and `Vec<K>` hold many (with Ctrl, Shift and Ctrl+A), and
/// `()` none at all.
pub trait ListSelection<K> {
    const MULTIPLE: bool;
    fn is_selected(&self, key: &K) -> bool;
    fn selected_count(&self) -> usize;
    fn select(&mut self, key: K, on: bool);
    fn select_none(&mut self);
}

impl<K> ListSelection<K> for () {
    const MULTIPLE: bool = false;
    fn is_selected(&self, _: &K) -> bool {
        false
    }
    fn selected_count(&self) -> usize {
        0
    }
    fn select(&mut self, _: K, _: bool) {}
    fn select_none(&mut self) {}
}

impl<K: PartialEq> ListSelection<K> for Option<K> {
    const MULTIPLE: bool = false;
    fn is_selected(&self, key: &K) -> bool {
        self.as_ref() == Some(key)
    }
    fn selected_count(&self) -> usize {
        self.is_some() as usize
    }
    fn select(&mut self, key: K, on: bool) {
        if on {
            *self = Some(key);
        } else if self.as_ref() == Some(&key) {
            *self = None;
        }
    }
    fn select_none(&mut self) {
        *self = None;
    }
}

impl<K: PartialEq> ListSelection<K> for Vec<K> {
    const MULTIPLE: bool = true;
    fn is_selected(&self, key: &K) -> bool {
        self.contains(key)
    }
    fn selected_count(&self) -> usize {
        self.len()
    }
    fn select(&mut self, key: K, on: bool) {
        match self.iter().position(|k| *k == key) {
            Some(i) if !on => {
                self.remove(i);
            }
            None if on => self.push(key),
            _ => {}
        }
    }
    fn select_none(&mut self) {
        self.clear();
    }
}

impl<K: Eq + Hash, H: BuildHasher> ListSelection<K> for HashSet<K, H> {
    const MULTIPLE: bool = true;
    fn is_selected(&self, key: &K) -> bool {
        self.contains(key)
    }
    fn selected_count(&self) -> usize {
        self.len()
    }
    fn select(&mut self, key: K, on: bool) {
        if on {
            self.insert(key);
        } else {
            self.remove(&key);
        }
    }
    fn select_none(&mut self) {
        self.clear();
    }
}

impl<K: Ord> ListSelection<K> for BTreeSet<K> {
    const MULTIPLE: bool = true;
    fn is_selected(&self, key: &K) -> bool {
        self.contains(key)
    }
    fn selected_count(&self) -> usize {
        self.len()
    }
    fn select(&mut self, key: K, on: bool) {
        if on {
            self.insert(key);
        } else {
            self.remove(&key);
        }
    }
    fn select_none(&mut self) {
        self.clear();
    }
}

// --- List --------------------------------------------------------------------

/// A row that was dragged, or moved with Alt and the arrow keys, to another place.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ListMove {
    pub from: usize,
    /// Index of the row once it has moved.
    pub to: usize,
}

impl ListMove {
    /// Do to your items what the user did to the rows.
    pub fn apply<T>(self, items: &mut Vec<T>) {
        if self.from < items.len() {
            let it = items.remove(self.from);
            items.insert(self.to.min(items.len()), it);
        }
    }
}

/// What happened in a list. The numbers are indices of your items.
#[derive(Clone, Copy, Debug)]
pub struct ListResponse {
    /// `changed` is set when the user changed the selection.
    pub response: Response,
    pub clicked: Option<usize>,
    /// Double-clicked, or Enter was pressed: open it.
    pub activated: Option<usize>,
    /// Clicked with the right button, for a context menu.
    pub secondary_clicked: Option<usize>,
    /// Apply it to your items with [`ListMove::apply`].
    pub moved: Option<ListMove>,
    menu: RowMenu,
}

impl ListResponse {
    /// A menu for a row, opened with a right click on it, or with the menu key or Shift+F10
    /// for the row the keyboard is at. The closure gets the index of the item.
    ///
    /// ```no_run
    /// # use synex_ui::prelude::*;
    /// # fn demo(ui: &mut Ui, songs: &mut Vec<String>, selected: &mut Option<String>) {
    /// let out = List::new().show(ui, selected, songs, |s| s.clone(), |ui, s, _| ui.label(s.as_str()));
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

/// What a row should know about itself while it is built.
#[derive(Clone, Copy, Debug)]
pub struct ListRowInfo {
    /// Id of the row, for [`Ui::rect_of`] or as the anchor of a popover.
    pub id: Id,
    /// Index of the item. For a row that is just sliding out it is where it used to be.
    pub index: usize,
    pub selected: bool,
    pub hovered: bool,
    pub dragged: bool,
}

/// Rows of any content that can be selected, reordered, added and removed, all with
/// motion.
///
/// Every item needs a key that stays with it. The selection holds such keys, so it
/// follows the items when they move. See [`ListSelection`] for one or many.
///
/// ```no_run
/// # use synex_ui::prelude::*;
/// # #[derive(Clone)] struct Mail { id: u32, from: String, subject: String }
/// # fn demo(ui: &mut Ui, mails: &mut Vec<Mail>, selected: &mut Option<u32>) {
/// let out = List::new().reorderable().show(ui, selected, mails, |m| m.id, |ui, m, _| {
///     ListRow::new(&*m.from).detail(&*m.subject).icon(icons::MAIL).show(ui);
/// });
/// if let Some(m) = out.moved {
///     m.apply(mails);
/// }
/// # }
/// ```
///
/// Only rows that can be seen are built, so ten thousand items in a
/// [`ScrollArea`] are fine. For even more use [`VirtualList`].
pub struct List {
    style: Style,
    enabled: bool,
    id: Option<Id>,
    gap: f32,
    radius: Option<f32>,
    row_height: Option<f32>,
    separators: Option<f32>,
    reorderable: bool,
    passive: bool,
    off: OffRows,
    empty: Option<(Icon, Arc<str>, Arc<str>)>,
    label: Arc<str>,
}
styled!(List);

impl Default for List {
    fn default() -> Self {
        List::new()
    }
}

/// How a row of a [`List`] is coming or going.
enum Phase<T> {
    Steady,
    /// Growing since this moment, which may lie ahead.
    Entering(f64),
    /// Shrinking. The item is gone from the list, so a copy is drawn.
    Leaving(Box<T>),
}

struct Slot<T> {
    id: Id,
    /// Index of the item, or where it was.
    item: usize,
    height: f32,
    phase: Phase<T>,
    /// 0 is not there, 1 is fully there.
    presence: f32,
    /// Top in the frame before the order changed.
    old_top: Option<f32>,
    /// It cannot be chosen, or could not while it was there.
    off: bool,
}

impl<T> Slot<T> {
    fn live(&self) -> bool {
        !matches!(self.phase, Phase::Leaving(_))
    }
}

/// A row that was built, for comparing with the next frame.
struct Built<T> {
    id: Id,
    slot: usize,
    /// Where it was drawn, motion included.
    top: f32,
    item: Option<T>,
}

#[derive(Clone, Copy)]
struct Drag {
    id: Id,
    /// From the top of the row to the pointer.
    grab: f32,
}

struct ListState<T> {
    ready: bool,
    keys: Vec<Id>,
    slots: Vec<Slot<T>>,
    /// Top of every slot, and the end of the last one.
    tops: Vec<f32>,
    built: Vec<Built<T>>,
    drag: Option<Drag>,
    /// The row that is or just was dragged.
    lifted: Option<Id>,
    /// Rows on their way to a place outside of the view.
    movers: Vec<Id>,
    view: ViewWindow,
    /// Least height of a row, and how large everything was.
    row: (f32, f32),
}

impl<T> Default for ListState<T> {
    fn default() -> Self {
        ListState {
            ready: false,
            keys: Vec::new(),
            slots: Vec::new(),
            tops: Vec::new(),
            built: Vec::new(),
            drag: None,
            lifted: None,
            movers: Vec::new(),
            view: ViewWindow::default(),
            row: (0.0, 1.0),
        }
    }
}

/// Neighbours making room.
const SHIFT: Spring = Spring::new(0.36, 0.80);
const ENTER: Spring = Spring::new(0.38, 0.80);
const LEAVE: Spring = Spring::new(0.26, 1.0);

impl<T: Clone> ListState<T> {
    /// Take over the new order of the items: rows that are new grow, rows that are gone
    /// shrink, the rest keeps its state.
    fn sync(&mut self, ui: &mut Ui, now: f64, row_height: f32) {
        // Equal keys get distinct ids, so nothing is drawn twice.
        let mut used = HashSet::with_capacity(self.keys.len());
        let mut same: HashMap<Id, u32> = HashMap::new();
        let ids: Vec<Id> = self
            .keys
            .iter()
            .map(|k| {
                let mut id = *k;
                while !used.insert(id) {
                    let n = same.entry(*k).or_insert(1);
                    id = k.with(*n);
                    *n += 1;
                }
                id
            })
            .collect();
        let mut old: Vec<Option<Slot<T>>> = std::mem::take(&mut self.slots).into_iter().map(Some).collect();
        let old_ids: Vec<Id> = old.iter().flatten().map(|o| o.id).collect();
        let index: HashMap<Id, usize> = old.iter().enumerate().filter_map(|(i, o)| o.as_ref().map(|o| (o.id, i))).collect();
        let mut fresh = 0;
        let mut slots: Vec<Slot<T>> = Vec::with_capacity(ids.len());
        for (item, id) in ids.into_iter().enumerate() {
            match index.get(&id).and_then(|i| old[*i].take().map(|o| (o, self.tops.get(*i).copied()))) {
                Some((o, old_top)) => {
                    let phase = match o.phase {
                        // Back before it was gone: grow again from where it is.
                        Phase::Leaving(_) => Phase::Entering(now),
                        p => p,
                    };
                    slots.push(Slot { item, phase, old_top, ..o });
                }
                None => {
                    let phase = if self.ready {
                        ui.set_animation(id.with("in"), 0.0);
                        fresh += 1;
                        Phase::Entering(now + (fresh - 1).min(8) as f64 * 0.03)
                    } else {
                        Phase::Steady
                    };
                    slots.push(Slot { id, item, height: row_height, phase, presence: 0.0, old_top: None, off: false });
                }
            }
        }
        // Rows without an item stay behind the one they followed until they are gone.
        let mut ghosts: HashMap<Option<Id>, Vec<Slot<T>>> = HashMap::new();
        let mut after = None;
        for (i, o) in old.into_iter().enumerate() {
            match o {
                None => after = old_ids.get(i).copied(),
                Some(o) => {
                    let copy = self.built.iter_mut().find(|b| b.id == o.id).and_then(|b| b.item.take());
                    let phase = match (o.phase, copy) {
                        (p @ Phase::Leaving(_), _) => p,
                        (_, Some(t)) => Phase::Leaving(Box::new(t)),
                        // Nobody saw it.
                        _ => continue,
                    };
                    ghosts.entry(after).or_default().push(Slot { phase, ..o });
                }
            }
        }
        if ghosts.is_empty() {
            self.slots = slots;
            return;
        }
        self.slots = ghosts.remove(&None).unwrap_or_default();
        for s in slots {
            let id = s.id;
            self.slots.push(s);
            self.slots.extend(ghosts.remove(&Some(id)).unwrap_or_default());
        }
    }

    /// Advance coming and going rows and add up all positions.
    fn place(&mut self, ui: &mut Ui, now: f64, gap: f32) {
        self.slots.retain_mut(|s| {
            if matches!(s.phase, Phase::Steady) {
                s.presence = 1.0;
                return true;
            }
            let id = s.id.with("in");
            match s.phase {
                Phase::Steady => {}
                Phase::Entering(at) if now < at => {
                    s.presence = ui.animate(id, 0.0, ENTER);
                    ui.request_repaint_after((at - now) as f32);
                }
                Phase::Entering(_) => {
                    s.presence = ui.animate_from(id, 0.0, 1.0, ENTER);
                    if s.presence == 1.0 {
                        s.phase = Phase::Steady;
                    }
                }
                Phase::Leaving(_) => s.presence = ui.animate_from(id, 1.0, 0.0, LEAVE),
            }
            s.live() || s.presence > 0.01
        });
        self.tops.clear();
        let mut y = 0.0;
        for s in &self.slots {
            self.tops.push(y);
            y += (s.height + gap) * s.presence.max(0.0);
        }
        self.tops.push(y);
    }

    /// Let every row start from where it was drawn last, after the order changed.
    fn rebase(&mut self, ui: &mut Ui, view: (f32, f32)) {
        let drawn: HashMap<Id, f32> = self.built.iter().map(|b| (b.id, b.top)).collect();
        self.movers.clear();
        for (s, top) in self.slots.iter().zip(&self.tops) {
            let near = top + s.height > view.0 - 60.0 && *top < view.1 + 60.0;
            let from = match (drawn.get(&s.id), s.old_top) {
                (Some(y), _) => *y,
                // Not seen before: come in from the edge it was behind.
                (None, Some(y)) if near => y.max(view.0 - s.height - 30.0).min(view.1 + 30.0),
                _ => continue,
            };
            let dy = s.id.with("dy");
            let v = ui.velocity(dy);
            ui.set_animation(dy, from - top);
            ui.impulse(dy, v);
            if !near && (from - top).abs() > 0.5 {
                self.movers.push(s.id);
            }
        }
    }

    /// The index an item gets when its row is dropped with its top at `top`.
    fn drop_index(&self, dragged: usize, top: f32, gap: f32) -> usize {
        let (mut y, mut best, mut at) = (0.0f32, (f32::MAX, 0), 0);
        for (i, s) in self.slots.iter().enumerate() {
            if i == dragged || !s.live() {
                continue;
            }
            if (top - y).abs() < best.0 {
                best = ((top - y).abs(), at);
            }
            y += s.height + gap;
            at += 1;
        }
        if (top - y).abs() < best.0 { at } else { best.1 }
    }
}

impl List {
    pub fn new() -> Self {
        List {
            style: Style::column(),
            enabled: true,
            id: None,
            gap: 0.0,
            radius: None,
            row_height: None,
            separators: None,
            reorderable: false,
            passive: false,
            off: OffRows::default(),
            empty: None,
            label: "List".into(),
        }
    }
    /// What the list shows, for screen readers.
    pub fn label(mut self, text: impl Into<Arc<str>>) -> Self {
        self.label = text.into();
        self
    }
    pub fn id(mut self, id: Id) -> Self {
        self.id = Some(id);
        self
    }
    /// Space between the rows.
    pub fn row_gap(mut self, v: f32) -> Self {
        self.gap = clean(v, 0.0);
        self
    }
    /// Least height of a row; content can make it higher. 44 unless set, and more or less in a
    /// [scaled](crate::theme::Theme::scaled) theme.
    pub fn row_height(mut self, v: f32) -> Self {
        self.row_height = given(v).map(|v| v.max(1.0));
        self
    }
    /// Corner radius of the highlight. Make it the radius of the surrounding box minus
    /// the distance to it.
    pub fn radius(mut self, r: f32) -> Self {
        self.radius = Some(r);
        self
    }
    /// Thin lines between the rows, starting `inset` pixels from the left.
    pub fn separators(mut self, inset: f32) -> Self {
        self.separators = Some(clean(inset, 0.0));
        self
    }
    /// Let the user drag rows, or move them with Alt and the arrow keys.
    pub fn reorderable(mut self) -> Self {
        self.reorderable = true;
        self
    }
    /// Rows that only show something: no highlight and no keyboard focus. Widgets inside
    /// them work as usual.
    pub fn passive(mut self) -> Self {
        self.passive = true;
        self
    }
    /// These rows, by the index of the item, are shown faintly and cannot be chosen, opened or
    /// dragged. The keyboard passes over them. One that is selected already stays selected until
    /// the user selects something else.
    pub fn disabled_rows(mut self, rows: impl IntoIterator<Item = usize>) -> Self {
        self.off = OffRows::new(rows);
        self
    }
    /// Shown when there are no items.
    pub fn empty(mut self, icon: Icon, title: impl Into<Arc<str>>, hint: impl Into<Arc<str>>) -> Self {
        self.empty = Some((icon, title.into(), hint.into()));
        self
    }

    /// `false` fades it and makes it ignore the user.
    pub fn enabled(mut self, on: bool) -> Self {
        self.enabled = on;
        self
    }
    /// `row` fills one row, from left to right: `ui.spacer()` pushes what follows to the end.
    pub fn show<T, K, S>(
        mut self,
        ui: &mut Ui,
        selection: &mut S,
        items: &[T],
        key: impl Fn(&T) -> K,
        mut row: impl FnMut(&mut Ui, &T, ListRowInfo),
    ) -> ListResponse
    where
        T: Clone + 'static,
        K: Hash + PartialEq + Clone + 'static,
        S: ListSelection<K>,
    {
        crate::widgets::dressed!(self, ui, show(selection, items, key, row));
        if !self.enabled {
            return ui.disabled(true, |ui| self.enabled(true).show(ui, selection, items, key, row));
        }
        let id = self.id.unwrap_or_else(|| ui.make_id("list"));
        let (rows_id, reveal_id) = (id.with("rows"), id.with("reveal"));
        let k = row_scale(ui);
        let row_height = self.row_height.unwrap_or(44.0 * k);
        let now = ui.time();
        let mut s = ui.with_state(id, |s: &mut ListState<T>| std::mem::take(s));

        let base = ui.interact(id, if self.passive || items.is_empty() { Sense::HOVER } else { Sense::FOCUS });
        let origin = ui.rect_of(rows_id).unwrap_or_default().min();
        let window = s.view.update(ui, rows_id);
        let view = s.view.exact;

        // How high the rows turned out to be.
        for b in &s.built {
            if let (Some(r), Some(slot)) = (ui.rect_of(b.id.with("in")), s.slots.get_mut(b.slot)) {
                slot.height = r.h;
            }
        }
        if s.row != (row_height, k) {
            // Rows that are out of sight are not measured again.
            let (least, by) = (s.row.0 + 0.5, k / s.row.1);
            for o in &mut s.slots {
                o.height = if o.height <= least { row_height } else { (o.height * by).max(row_height) };
            }
            s.row = (row_height, k);
        }
        let same = ui.with_state(id, |old: &mut Vec<K>| {
            let same = old.len() == items.len() && items.iter().zip(&*old).all(|(t, k)| key(t) == *k);
            if !same {
                *old = items.iter().map(&key).collect();
            }
            same
        });
        if !same {
            s.keys = items.iter().map(|t| rows_id.with(key(t))).collect();
            s.sync(ui, now, row_height);
        }
        s.ready = true;
        s.place(ui, now, self.gap);
        if !same {
            // What nobody can see needs no motion.
            let mut skipped = false;
            for (slot, top) in s.slots.iter_mut().zip(&s.tops) {
                if matches!(slot.phase, Phase::Entering(_)) && (*top > view.1 + 60.0 || *top + 1.0 < view.0) {
                    slot.phase = Phase::Steady;
                    skipped = true;
                }
            }
            if skipped {
                s.place(ui, now, self.gap);
            }
            s.rebase(ui, view);
        }

        // Rows to build: those in view, the one being dragged, and those leaving the view.
        let (first, last) = range_in(&s.tops, window.0, window.1);
        let mut vis: Vec<usize> = (first..last).collect();
        let extra: Vec<Id> = s.movers.iter().copied().chain(s.drag.map(|d| d.id)).chain(s.lifted).collect();
        if !extra.iter().all(|e| s.slots[first..last].iter().any(|r| r.id == *e)) {
            vis.extend((0..s.slots.len()).filter(|i| !(first..last).contains(i) && extra.contains(&s.slots[*i].id)));
            vis.sort_unstable();
        }

        // What happened to them.
        let sense = match (self.passive, self.reorderable) {
            // A quick finger scrolls the list instead.
            (false, true) => Sense::TAP | Sense::DRAG_HELD,
            (false, false) => Sense::TAP,
            (true, true) => Sense::DRAG_HELD,
            (true, false) => Sense::NONE,
        };
        for i in &vis {
            let slot = &mut s.slots[*i];
            if slot.live() {
                slot.off = !self.off.can(slot.item);
            }
        }
        let ask = |ui: &mut Ui, slot: &Slot<T>| ui.disabled(slot.off, |ui| ui.interact(slot.id, sense));
        let resps: Vec<Option<Response>> =
            vis.iter().map(|i| (s.slots[*i].live() && sense != Sense::NONE).then(|| ask(ui, &s.slots[*i]))).collect();
        let pointer = base.pointer.map(|p| p - origin);
        let mut press = Press::default();
        for (i, r) in vis.iter().zip(&resps) {
            let Some(r) = r else { continue };
            let slot = &s.slots[*i];
            press.read(ui, id, r, slot.item);
            if self.reorderable && r.drag_started && !slot.off && let Some(p) = pointer {
                let top = s.built.iter().find(|b| b.id == slot.id).map_or(s.tops[*i], |b| b.top);
                s.drag = Some(Drag { id: slot.id, grab: p.y - r.drag_delta.y - top });
                s.lifted = Some(slot.id);
            }
        }
        let mut moved = None;

        // The dragged row follows the pointer, the others make room.
        struct Held {
            slot: usize,
            top: f32,
            from: usize,
            to: usize,
            space: f32,
        }
        let mut held: Option<Held> = None;
        if let Some(d) = s.drag {
            let v = vis.iter().position(|i| s.slots[*i].id == d.id && s.slots[*i].live() && !s.slots[*i].off);
            let r = v.and_then(|v| resps[v]).filter(|r| r.dragged || r.drag_stopped);
            match (v, r, pointer) {
                (Some(v), Some(r), Some(p)) if !ui.consume_key(Modifiers::NONE, Key::Escape) => {
                    let slot = vis[v];
                    let h = s.slots[slot].height;
                    let end = (s.tops.last().copied().unwrap_or(0.0) - self.gap - h).max(0.0);
                    let want = p.y - d.grab;
                    let inside = want.clamp(0.0, end);
                    let top = inside + rubber(want - inside, h);
                    let (from, to) = (s.slots[slot].item, s.drop_index(slot, top, self.gap));
                    held = Some(Held { slot, top, from, to, space: h + self.gap });
                    if r.drag_stopped {
                        moved = (to != from).then_some(ListMove { from, to });
                        s.drag = None;
                    } else {
                        ui.set_cursor(CursorIcon::Grabbing);
                    }
                }
                _ => s.drag = None,
            }
        }
        if s.drag.is_some() {
            ui.keep_escape(id);
        }

        // Keyboard and selection.
        let page = ((view.1 - view.0) / (row_height + self.gap)) as usize;
        let can = |i: usize| self.off.can(i);
        let picked = pick(ui, id, &base, press, items.len(), page, &|i| key(&items[i]), &can, selection);
        let usable = picked.cursor.filter(|c| can(*c));
        if self.reorderable && base.focused && let Some(c) = usable {
            for (k, to) in [(Key::Up, c.checked_sub(1)), (Key::Down, (c + 1 < items.len()).then_some(c + 1))] {
                if ui.consume_key(Modifiers::ALT, k) && let Some(to) = to {
                    moved = Some(ListMove { from: c, to });
                    ui.scroll_into_view(reveal_id);
                }
            }
        }

        // Where everything is drawn in this frame.
        let mut places: Vec<RowPlace> = Vec::with_capacity(vis.len());
        let mut active = None;
        for (&i, r) in vis.iter().zip(&resps) {
            let slot = &s.slots[i];
            let dy = slot.id.with("dy");
            let by = match &held {
                Some(h) if h.slot == i => {
                    let by = h.top - s.tops[i];
                    ui.set_animation(dy, by);
                    by
                }
                Some(h) if slot.live() => {
                    let j = slot.item;
                    let by = if h.from < j && j <= h.to { -h.space } else if h.to <= j && j < h.from { h.space } else { 0.0 };
                    ui.animate(dy, by, SHIFT)
                }
                _ => ui.animate(dy, 0.0, SHIFT),
            };
            let top = s.tops[i] + by;
            if slot.live() && picked.cursor == Some(slot.item) {
                active = Some(slot.id);
            }
            places.push(RowPlace {
                id: slot.id,
                top,
                bottom: top + (s.tops[i + 1] - s.tops[i] - self.gap * slot.presence).max(0.0),
                hovered: r.is_some_and(|r| r.hovered && !self.passive) && held.is_none(),
                pressed: r.is_some_and(|r| r.pressed),
                selected: slot.live() && selection.is_selected(&key(&items[slot.item])),
                cursor: slot.live() && picked.cursor == Some(slot.item),
                line: i > 0,
                fade: slot.presence.clamp(0.0, 1.0),
                off: slot.off,
            });
        }
        if !self.passive {
            ui.describe(id, Semantics::new(Role::List, &*self.label).active(active));
        }
        s.movers.retain(|m| {
            vis.iter().position(|i| s.slots[*i].id == *m).is_some_and(|v| {
                let p = &places[v];
                (p.top - s.tops[vis[v]]).abs() > 0.5 && p.bottom > view.0 - 20.0 && p.top < view.1 + 20.0
            })
        });
        let lift = s.lifted.map_or(0.0, |l| {
            let (on, spring) = if s.drag.is_some() { (1.0, Spring::SNAPPY) } else { (0.0, Spring::new(0.34, 1.0)) };
            ui.animate_from(l.with("lift"), 0.0, on, spring).max(0.0)
        });

        let look = PatchLook {
            radius: self.radius.unwrap_or(12.0 * k),
            joined: self.gap < 0.5,
            multiple: S::MULTIPLE,
            count: selection.selected_count(),
            ring: base.focus_visible || (base.focused && picked.keyed),
            lines: self.separators,
        };
        let patches = row_patches(ui, id, &places, &look);
        // This spot is scrolled into view: the row at the keyboard cursor or in the hand.
        let spot = match &held {
            Some(h) if s.drag.is_some() => {
                if h.top < view.0 + 4.0 || h.top + h.space > view.1 - 4.0 {
                    ui.scroll_into_view(reveal_id);
                }
                Some((h.top, h.space))
            }
            _ => picked.cursor.and_then(|c| (c..s.slots.len()).find(|i| s.slots[*i].live() && s.slots[*i].item == c)).map(|i| (s.tops[i], s.slots[i].height)),
        };
        if picked.reveal {
            ui.scroll_into_view(reveal_id);
        }

        let t = ui.theme();
        let end = s.tops.last().copied().unwrap_or(0.0);
        let mut built = Vec::with_capacity(vis.len());
        ui.add(Node::new(id, self.style.clone()), |ui| {
            ui.add(Node::new(rows_id, Style::column().shrink(0.0)), |ui| {
                patch_node(ui, rows_id.with("patches"), patches, 0.0);
                if let Some((top, h)) = spot {
                    let style = Style::row().height(h).absolute(Some(0.0), Some(top), Some(0.0), None);
                    ui.leaf(Node::new(reveal_id, style).inert(true));
                }
                let mut y = 0.0;
                for ((&i, place), v) in vis.iter().zip(&places).zip(0..) {
                    let slot = &s.slots[i];
                    spacer(ui, rows_id.with(("space", v)), s.tops[i] - y);
                    y = s.tops[i + 1];
                    let lift = if s.lifted == Some(slot.id) { lift } else { 0.0 };
                    let info = ListRowInfo {
                        id: slot.id,
                        index: slot.item,
                        selected: place.selected,
                        hovered: place.hovered,
                        dragged: held.as_ref().is_some_and(|h| h.slot == i),
                    };
                    let p = slot.presence;
                    let mut style = Style::column().shrink(0.0);
                    if i + 1 < s.slots.len() {
                        style = style.margin(Edges::new(0.0, 0.0, 0.0, self.gap * p));
                    }
                    let mut inner = Node::new(
                        slot.id.with("in"),
                        Style::row().min_height(row_height).padding((12.0 * k, 6.0 * k)).gap(12.0 * k).shrink(0.0),
                    );
                    if p != 1.0 {
                        style = style.height((slot.height * p).max(0.0));
                        let v = p.clamp(0.0, 1.0);
                        // It slides in from the side while the others make room.
                        inner = inner
                            .opacity((v - 0.25) / 0.65)
                            .offset(vec2(-36.0 * k * (1.0 - p), -slot.height * 0.5 * (1.0 - v)))
                            .scale(0.94 + 0.06 * v)
                            .origin(0.0, 0.5);
                    }
                    let away = place.top - s.tops[i];
                    let mut node = Node::new(slot.id, style).offset(vec2(0.0, away)).inert(!slot.live());
                    if s.lifted != Some(slot.id) {
                        node = node.opacity(passing(away, slot.height));
                    }
                    if p != 1.0 {
                        node = node.clip(0.0).clip_bleed(28.0, 8.0);
                    }
                    let item = match &slot.phase {
                        Phase::Leaving(t) => &**t,
                        _ => &items[slot.item],
                    };
                    let content = |ui: &mut Ui| ui.add(inner, |ui| row_scope(ui, info, slot.live(), |ui| row(ui, item, info)));
                    ui.disabled(slot.off, |ui| ui.add(node, |ui| {
                        if lift <= 0.0 {
                            return content(ui);
                        }
                        // The glass swells around the content, which stays sharp because it
                        // is not scaled.
                        let mut g = t.glass_lifted();
                        g.shadow += 0.14 * lift;
                        g.shadow_y += 11.0 * lift;
                        g.shadow_blur += 24.0 * lift;
                        let (x, y) = (5.0 * lift, 2.0 * lift);
                        let style = Style::column().margin((-x, -y)).padding((x, y)).shrink(0.0);
                        let drop = Node::new(slot.id.with("drop"), style);
                        ui.add(drop.glass(g, look.radius + 2.0 * lift, GlassState { amount: lift, touch: None }), content)
                    }));
                    built.push(Built { id: slot.id, slot: i, top: place.top, item: slot.live().then(|| item.clone()) });
                }
                // The last row has no gap after it, so neither does the end.
                spacer(ui, rows_id.with("end"), end - y - if vis.last().is_none_or(|i| i + 1 < s.slots.len()) { self.gap } else { 0.0 });
                if items.is_empty() && let Some((icon, title, hint)) = self.empty {
                    empty_state(ui, id.with("empty"), icon, title, hint);
                }
            });
        });
        let menu = RowMenu::find(ui, &base, press.secondary, usable, items.len(), &|i| s.keys[i]);
        s.built = built;
        if lift < 0.004 && s.drag.is_none() {
            s.lifted = None;
        }
        ui.set_state(id, s);
        ListResponse {
            response: Response { changed: picked.changed, ..base },
            clicked: press.clicked,
            activated: picked.activated,
            secondary_clicked: press.secondary,
            moved,
            menu,
        }
    }
}

/// The usual content of a row: icon, title, second line, and something at the end. Place
/// your own widgets at either side with [`leading`](ListRow::leading) and
/// [`trailing`](ListRow::trailing).
///
/// ```no_run
/// # use synex_ui::prelude::*;
/// # fn demo(ui: &mut Ui, on: &mut bool) {
/// ListRow::new("Bluetooth")
///     .detail("2 devices")
///     .icon_tile(icons::BLUETOOTH, Color::hex(0x0A84FF))
///     .trailing(|ui| ui.caption("On"))
///     .show(ui);
/// # }
/// ```
pub struct ListRow<'a> {
    title: Arc<str>,
    detail: Option<Arc<str>>,
    icon: Option<(Icon, Option<Color>)>,
    value: Option<Arc<str>>,
    leading: Option<RowSlot<'a>>,
    trailing: Option<RowSlot<'a>>,
    chevron: bool,
    grip: bool,
    tone: Tone,
}

/// Widgets for one end of a row.
pub(crate) type RowSlot<'a> = Box<dyn FnOnce(&mut Ui) + 'a>;

/// Where the row being built waits for its [`ListRow`].
fn row_stash() -> Id {
    Id::new("synex-list-row")
}

impl<'a> ListRow<'a> {
    pub fn new(title: impl Into<Arc<str>>) -> Self {
        ListRow { title: title.into(), detail: None, icon: None, value: None, leading: None, trailing: None, chevron: false, grip: false, tone: Tone::Primary }
    }
    /// A quieter second line.
    pub fn detail(mut self, s: impl Into<Arc<str>>) -> Self {
        self.detail = Some(s.into());
        self
    }
    pub fn icon(mut self, i: Icon) -> Self {
        self.icon = Some((i, None));
        self
    }
    /// A white icon on a small coloured tile.
    pub fn icon_tile(mut self, i: Icon, c: Color) -> Self {
        self.icon = Some((i, Some(c)));
        self
    }
    /// Quiet text at the end.
    pub fn value(mut self, s: impl Into<Arc<str>>) -> Self {
        self.value = Some(s.into());
        self
    }
    /// Any widgets before the title.
    pub fn leading(mut self, f: impl FnOnce(&mut Ui) + 'a) -> Self {
        self.leading = Some(Box::new(f));
        self
    }
    /// Any widgets at the end.
    pub fn trailing(mut self, f: impl FnOnce(&mut Ui) + 'a) -> Self {
        self.trailing = Some(Box::new(f));
        self
    }
    /// Colour of the title and of a plain icon, for example [`Tone::Danger`] for "Delete".
    pub fn tone(mut self, t: Tone) -> Self {
        self.tone = t;
        self
    }
    /// A small arrow that says there is more behind it.
    pub fn chevron(mut self) -> Self {
        self.chevron = true;
        self
    }
    /// A handle that shows the row can be dragged.
    pub fn grip(mut self) -> Self {
        self.grip = true;
        self
    }

    /// Fill the row of a [`List`] or [`VirtualList`]. It works in any other row as well.
    pub fn show(self, ui: &mut Ui) {
        if let Some(i) = ui.with_state(row_stash(), |s: &mut Option<ListRowInfo>| s.take()) {
            let mut sem = Semantics::new(Role::ListItem, &*self.title).toggled(i.selected);
            sem.value = self.value.as_deref().or(self.detail.as_deref()).map(Into::into);
            ui.describe(i.id, sem);
        }
        let (t, k) = (ui.theme(), row_scale(ui));
        if let Some(f) = self.leading {
            f(ui);
        }
        match self.icon {
            Some((i, Some(c))) => icon_tile(ui, i, c, 28.0 * k),
            Some((i, None)) => {
                let c = if self.tone == Tone::Primary { t.text_secondary.lerp(t.text, 0.4) } else { self.tone.color(ui) };
                icon_node(ui, i, 18.0 * k, c);
            }
            None => {}
        }
        let id = ui.make_id("titles");
        let room = title_room(ui, &self.title, &t.body);
        ui.add(Node::new(id, Style::column().grow(1.0).min_width(room)), |ui| {
            Label::new(self.title).tone(self.tone).ellipsis().show(ui);
            if let Some(d) = self.detail {
                Label::new(d).font(t.caption.clone()).tone(Tone::Secondary).ellipsis().show(ui);
            }
        });
        if let Some(v) = self.value {
            Label::new(v).font(t.caption.clone()).tone(Tone::Secondary).ellipsis().show(ui);
        }
        if let Some(f) = self.trailing {
            f(ui);
        }
        if self.chevron {
            icon_node(ui, icons::CHEVRON_RIGHT, 14.0 * k, t.text_tertiary);
        }
        if self.grip {
            icon_node(ui, icons::GRIP, 16.0 * k, t.text_tertiary);
        }
    }
}

// --- Virtual list ------------------------------------------------------------

/// A group of rows in a [`VirtualList`] with a heading that stays at the top while any of
/// its rows is in view.
#[derive(Clone, Debug, PartialEq)]
pub struct VirtualSection {
    /// Index of the first row that belongs to it.
    pub start: usize,
    pub title: Arc<str>,
}

impl VirtualSection {
    pub fn new(start: usize, title: impl Into<Arc<str>>) -> Self {
        VirtualSection { start, title: title.into() }
    }
}

/// What happened in a [`VirtualList`].
#[derive(Clone, Copy, Debug)]
pub struct VirtualListResponse {
    /// `changed` is set when the user changed the selection.
    pub response: Response,
    pub clicked: Option<usize>,
    /// Double-clicked, or Enter was pressed.
    pub activated: Option<usize>,
    pub secondary_clicked: Option<usize>,
    /// First row in view, and the one after the last.
    pub first: usize,
    pub last: usize,
    menu: RowMenu,
}

impl VirtualListResponse {
    /// A menu for a row, see [`ListResponse::context_menu`].
    pub fn context_menu<R>(self, ui: &mut Ui, f: impl FnOnce(&mut MenuUi, usize) -> R) -> Self {
        self.menu.show(ui, &self.response, f);
        self
    }
}

/// A scrolling list for any number of rows. Only the visible ones are built, so 100 000
/// cost as much as 20.
///
/// Rows are known by their index. Pass an `Option<usize>` or a set of them as the
/// selection, or `&mut ()` if there is nothing to select. Give the list a height, or put
/// it in a box that has one.
///
/// ```no_run
/// # use synex_ui::prelude::*;
/// # fn demo(ui: &mut Ui, log: &[String], line: &mut Option<usize>) {
/// VirtualList::new(log.len()).row_height(28.0).height(300.0).show(ui, line, |ui, i| {
///     Label::new(&*log[i]).ellipsis().show(ui);
/// });
/// # }
/// ```
pub struct VirtualList<'a> {
    count: usize,
    row_height: Option<f32>,
    measured: bool,
    sections: &'a [VirtualSection],
    gap: f32,
    radius: Option<f32>,
    inset: f32,
    separators: Option<f32>,
    passive: bool,
    off: OffRows,
    label: Arc<str>,
    enabled: bool,
    id: Option<Id>,
    style: Style,
}

impl Styled for VirtualList<'_> {
    fn style_mut(&mut self) -> &mut Style {
        &mut self.style
    }
}

/// Heights of very many rows. Changing one and finding positions stays cheap because
/// the sums of blocks of rows are kept.
#[derive(Clone, Default)]
struct RowHeights {
    /// Not a number while unknown.
    rows: Vec<f32>,
    blocks: Vec<f64>,
    guess: f32,
    /// How large the rows were when they were measured.
    scale: f32,
}

impl RowHeights {
    const BLOCK: usize = 128;

    fn fit(&mut self, count: usize, guess: f32, scale: f32) {
        if self.rows.len() == count && self.guess == guess && self.scale == scale {
            return;
        }
        if self.scale != scale {
            let by = scale / self.scale;
            self.rows.iter_mut().for_each(|h| *h *= by);
            self.scale = scale;
        }
        self.rows.resize(count, f32::NAN);
        self.guess = guess;
        self.blocks = self.rows.chunks(Self::BLOCK).map(|c| c.iter().map(|h| Self::or(*h, guess) as f64).sum()).collect();
    }
    fn or(h: f32, guess: f32) -> f32 {
        if h.is_nan() { guess } else { h }
    }
    fn get(&self, i: usize) -> f32 {
        self.rows.get(i).map_or(self.guess, |h| Self::or(*h, self.guess))
    }
    fn set(&mut self, i: usize, h: f32) {
        let old = self.get(i);
        if let (Some(r), Some(b)) = (self.rows.get_mut(i), self.blocks.get_mut(i / Self::BLOCK)) {
            *r = h;
            *b += (h - old) as f64;
        }
    }
    /// Height of all rows before `i`.
    fn before(&self, i: usize) -> f64 {
        let i = i.min(self.rows.len());
        let b = i / Self::BLOCK;
        self.blocks[..b].iter().sum::<f64>() + self.rows[b * Self::BLOCK..i].iter().map(|h| Self::or(*h, self.guess) as f64).sum::<f64>()
    }
}

/// Positions of rows and headings, from the top of the content.
struct VirtualPlaces<'a> {
    count: usize,
    fixed: f32,
    heights: Option<&'a RowHeights>,
    gap: f32,
    inset: f32,
    sections: &'a [VirtualSection],
    /// Height of a heading.
    section: f32,
}

const SECTION: f32 = 34.0;
const SECTION_RADIUS: f32 = 11.0;

impl VirtualPlaces<'_> {
    /// Headings at or before row `i`.
    fn headings(&self, i: usize) -> usize {
        self.sections.partition_point(|s| s.start <= i)
    }
    fn height(&self, i: usize) -> f32 {
        self.heights.map_or(self.fixed, |h| h.get(i))
    }
    fn top(&self, i: usize) -> f64 {
        let rows = self.heights.map_or(self.fixed as f64 * i as f64, |h| h.before(i));
        let headings = if i >= self.count { self.sections.len() } else { self.headings(i) };
        self.inset as f64 + rows + self.gap as f64 * i as f64 + self.section as f64 * headings as f64
    }
    fn total(&self) -> f64 {
        self.top(self.count) - if self.count > 0 { self.gap as f64 } else { 0.0 } + self.inset as f64
    }
    fn heading_top(&self, section: usize) -> f64 {
        self.top(self.sections[section].start.min(self.count.saturating_sub(1))) - self.section as f64
    }
    /// The first row that ends after `y`.
    fn at(&self, y: f64) -> usize {
        let (mut lo, mut hi) = (0, self.count);
        while lo < hi {
            let mid = (lo + hi) / 2;
            if self.top(mid) + (self.height(mid) as f64) <= y { lo = mid + 1 } else { hi = mid }
        }
        lo
    }
}

/// Where [`Ui::scroll_to_row`] is heading.
#[derive(Clone, Copy)]
struct GoTo {
    row: usize,
    /// Put it in the middle instead of moving as little as possible.
    centre: bool,
}

#[derive(Default)]
struct VirtualState {
    heights: RowHeights,
    built: Vec<usize>,
}

impl<'a> VirtualList<'a> {
    pub fn new(count: usize) -> Self {
        VirtualList {
            count,
            row_height: None,
            measured: false,
            sections: &[],
            gap: 0.0,
            radius: None,
            inset: 0.0,
            separators: None,
            passive: false,
            off: OffRows::default(),
            label: "List".into(),
            enabled: true,
            id: None,
            style: Style::column().grow(1.0),
        }
    }
    /// What the list shows, for screen readers.
    pub fn label(mut self, text: impl Into<Arc<str>>) -> Self {
        self.label = text.into();
        self
    }
    /// All rows have this height. 36 unless set, and more or less in a
    /// [scaled](crate::theme::Theme::scaled) theme.
    pub fn row_height(mut self, v: f32) -> Self {
        self.row_height = given(v).map(|v| v.max(1.0));
        self
    }
    /// Rows are as high as their content. `guess` is used for those that were never seen,
    /// so it should be about the average.
    pub fn measured(mut self, guess: f32) -> Self {
        self.measured = true;
        self.row_height(guess)
    }
    /// Headings that stick to the top.
    pub fn sections(mut self, s: &'a [VirtualSection]) -> Self {
        self.sections = s;
        self
    }
    /// Space between the rows.
    pub fn row_gap(mut self, v: f32) -> Self {
        self.gap = clean(v, 0.0);
        self
    }
    /// Corner radius of the highlight.
    pub fn radius(mut self, r: f32) -> Self {
        self.radius = Some(r);
        self
    }
    /// Space around all rows, inside of the scrolling area.
    pub fn inset(mut self, v: f32) -> Self {
        self.inset = clean(v, 0.0);
        self
    }
    /// Thin lines between the rows, starting `inset` pixels from the left.
    pub fn separators(mut self, inset: f32) -> Self {
        self.separators = Some(clean(inset, 0.0));
        self
    }
    /// Rows that only show something: no highlight and no keyboard focus.
    pub fn passive(mut self) -> Self {
        self.passive = true;
        self
    }
    /// These rows are shown faintly and cannot be chosen or opened, see [`List::disabled_rows`].
    pub fn disabled_rows(mut self, rows: impl IntoIterator<Item = usize>) -> Self {
        self.off = OffRows::new(rows);
        self
    }
    /// Needed for [`Ui::scroll_to_row`].
    pub fn id(mut self, id: Id) -> Self {
        self.id = Some(id);
        self
    }

    /// `false` fades it and makes it ignore the user.
    pub fn enabled(mut self, on: bool) -> Self {
        self.enabled = on;
        self
    }
    pub fn show<S: ListSelection<usize>>(mut self, ui: &mut Ui, selection: &mut S, row: impl FnMut(&mut Ui, usize)) -> VirtualListResponse {
        crate::widgets::dressed!(self, ui, show(selection, row));
        if !self.enabled {
            return ui.disabled(true, |ui| self.enabled(true).show(ui, selection, row));
        }
        if self.sections.is_sorted_by_key(|s| s.start) {
            return self.show_sorted(ui, selection, row);
        }
        let mut sections = self.sections.to_vec();
        sections.sort_by_key(|s| s.start);
        VirtualList { sections: &sections, ..self }.show_sorted(ui, selection, row)
    }

    fn show_sorted<S: ListSelection<usize>>(self, ui: &mut Ui, selection: &mut S, mut row: impl FnMut(&mut Ui, usize)) -> VirtualListResponse {
        // The scroll area itself takes the focus, so that tabbing to it moves only what is
        // around it.
        let id = self.id.unwrap_or_else(|| ui.make_id("virtual-list"));
        let content = id.with("rows");
        let base = ui.interact(id, if self.passive || self.count == 0 { Sense::HOVER } else { Sense::FOCUS });
        let mut s = ui.with_state(id, |s: &mut VirtualState| std::mem::take(s));
        let mut scroll = ui.scroll_now(id).y;
        let k = row_scale(ui);
        let (fixed, section) = (self.row_height.unwrap_or(36.0 * k), SECTION * k);
        let (count, gap, inset, sections) = (self.count, self.gap, self.inset, self.sections);
        fn places<'a>(heights: Option<&'a RowHeights>, (count, fixed, gap, inset, sections, section): (usize, f32, f32, f32, &'a [VirtualSection], f32)) -> VirtualPlaces<'a> {
            VirtualPlaces { count, fixed, heights, gap, inset, sections, section }
        }
        let shape = (count, fixed, gap, inset, sections, section);
        if self.measured {
            s.heights.fit(self.count, fixed, k);
            // Rows above the view that turn out higher than guessed must not push it down.
            let mut shift = 0.0;
            let first = places(Some(&s.heights), shape).at(scroll as f64);
            for i in s.built.iter().copied().filter(|i| *i < self.count) {
                let Some(r) = ui.rect_of(content.with(i).with("in")) else { continue };
                let by = r.h - s.heights.get(i);
                if by.abs() > 0.01 {
                    shift += if i < first { by } else { 0.0 };
                    s.heights.set(i, r.h);
                }
            }
            if shift != 0.0 {
                ui.scroll_shift(id, shift);
                scroll += shift;
            }
        }
        let at = places(self.measured.then_some(&s.heights), shape);

        // The part that can be seen, also when this list sticks out of an outer scroll area.
        let (view, seen) = match (ui.rect_of(id), ui.visible_rect(id)) {
            (Some(r), Some(v)) => (r.h, (v.y - r.y, v.bottom() - r.y)),
            _ => {
                let h = ui.window_size().y;
                (h, (0.0, h))
            }
        };
        let total = at.total() as f32;
        let goto_id = id.with("go-to");
        let goto: Option<GoTo> = ui.state(goto_id);
        let sticky = if self.sections.is_empty() { 0.0 } else { section };
        if let Some(g) = goto.filter(|_| self.count > 0) {
            let i = g.row.min(self.count - 1);
            let (top, h) = (at.top(i) as f32, at.height(i));
            let max = (total - view).max(0.0);
            let room = self.inset.max(4.0);
            let want = if g.centre {
                top - (view - h) * 0.5
            } else if top - sticky - room < scroll {
                top - sticky - room
            } else if top + h + room > scroll + view {
                top + h + room - view
            } else {
                scroll
            };
            let want = if i == 0 { 0.0 } else if i + 1 == self.count { max } else { want.clamp(0.0, max) };
            // Heights on the way are only known once they were seen, so keep aiming.
            if (want - scroll).abs() < 0.5 || ui.wheel_over(id).y != 0.0 {
                ui.set_state(goto_id, None::<GoTo>);
            } else {
                ui.scroll_to(id, vec2(0.0, want));
            }
        }

        let (lo, hi) = (scroll + seen.0, scroll + seen.1);
        let (first, last) = (at.at(lo as f64), at.at(hi as f64));
        let last = (last + 1).min(self.count);
        let (from, to) = (first.saturating_sub(4), (last + 4).min(self.count));
        let block = at.top(from) as f32;

        let sense = if self.passive { Sense::NONE } else { Sense::TAP };
        let mut press = Press::default();
        let mut y = block;
        let mut rows: Vec<RowPlace> = Vec::with_capacity(to.saturating_sub(from));
        for i in from..to {
            let (rid, off) = (content.with(i), !self.off.can(i));
            let r = (!self.passive).then(|| ui.disabled(off, |ui| ui.interact(rid, sense)));
            if let Some(r) = &r {
                press.read(ui, id, r, i);
            }
            let heading = i > from && self.sections.binary_search_by_key(&i, |s| s.start).is_ok();
            if heading {
                y += section;
            }
            let h = at.height(i);
            rows.push(RowPlace {
                id: rid,
                top: y,
                bottom: y + h,
                hovered: r.is_some_and(|r| r.hovered),
                pressed: r.is_some_and(|r| r.pressed),
                selected: selection.is_selected(&i),
                cursor: false,
                line: i > 0 && !heading && self.sections.binary_search_by_key(&i, |s| s.start).is_err(),
                fade: 1.0,
                off,
            });
            y += h + self.gap;
        }
        let page = (view / (fixed + self.gap)) as usize;
        let can = |i: usize| self.off.can(i);
        let picked = pick(ui, id, &base, press, self.count, page, &|i| i, &can, selection);
        if let Some(row) = picked.cursor.filter(|_| picked.reveal) {
            ui.set_state(goto_id, Some(GoTo { row, centre: false }));
            ui.request_repaint();
        }
        for (r, i) in rows.iter_mut().zip(from..) {
            r.selected = selection.is_selected(&i);
            r.cursor = picked.cursor == Some(i);
        }
        if !self.passive {
            ui.describe(id, Semantics::new(Role::List, &*self.label).active(rows.iter().find(|r| r.cursor).map(|r| r.id)));
        }
        let look = PatchLook {
            radius: self.radius.unwrap_or(10.0 * k),
            joined: self.gap < 0.5,
            multiple: S::MULTIPLE,
            count: selection.selected_count(),
            ring: base.focus_visible || (base.focused && picked.keyed),
            lines: self.separators,
        };
        let patches = row_patches(ui, id, &rows, &look);

        let measured = self.measured;
        // Rows must not show beside the round corners of a heading.
        let area = ScrollArea::vertical().id(id).styled(|_| self.style.clone()).sticky_top(sticky).radius(if sticky > 0.0 { SECTION_RADIUS * k } else { 0.0 });
        area.content(|_| Style::column().height(total)).show(ui, |ui| {
            // One box for all rows keeps them aligned to each other however far down they are.
            let style = Style::column().absolute(Some(inset), Some(block), Some(inset), None);
            ui.add(Node::new(content, style), |ui| {
                patch_node(ui, content.with("patches"), patches, block);
                let mut y = block;
                for (r, i) in rows.iter().zip(from..) {
                    spacer(ui, r.id.with("space"), r.top - y);
                    y = r.bottom;
                    let info = ListRowInfo { id: r.id, index: i, selected: r.selected, hovered: r.hovered, dragged: false };
                    let style = Style::row().padding((12.0 * k, if measured { 6.0 * k } else { 0.0 })).gap(10.0 * k).shrink(0.0);
                    let build = |ui: &mut Ui| row_scope(ui, info, true, |ui| row(ui, i));
                    ui.disabled(r.off, |ui| {
                        if measured {
                            ui.add(Node::new(r.id, Style::column().shrink(0.0)), |ui| ui.add(Node::new(r.id.with("in"), style), build));
                        } else {
                            ui.add(Node::new(r.id, style.height(r.bottom - r.top)), build);
                        }
                    });
                }
            });
            // The heading of the rows at the top stays there until the next one pushes it away.
            let current = sections.partition_point(|x| x.start <= first).saturating_sub(1);
            ui.add(Node::new(id.with("sticky"), afloat()), |ui| {
                for (k, sec) in sections.iter().enumerate().skip(current) {
                    let own = at.heading_top(k) as f32;
                    if own > hi + 40.0 || sec.start >= self.count {
                        break;
                    }
                    let next = if k + 1 < sections.len() { at.heading_top(k + 1) as f32 } else { f32::MAX };
                    let sf = ui.scale_factor();
                    let stuck = (scroll * sf).round() / sf;
                    let y = own.max(stuck.min(next - section));
                    let floating = ((y - own) / 14.0).clamp(0.0, 1.0);
                    section_heading(ui, id.with(("section", k)), &sec.title, y, floating);
                }
            });
        });
        s.built = (from..to).collect();
        ui.set_state(id, s);
        VirtualListResponse {
            response: Response { changed: picked.changed, ..base },
            clicked: press.clicked,
            activated: picked.activated,
            secondary_clicked: press.secondary,
            first,
            last,
            menu: RowMenu::find(ui, &base, press.secondary, picked.cursor.filter(|c| can(*c)), self.count, &|i| content.with(i)),
        }
    }
}

/// A heading that turns into glass while rows pass below it.
fn section_heading(ui: &mut Ui, id: Id, title: &Arc<str>, y: f32, floating: f32) {
    let (t, k) = (ui.theme(), row_scale(ui));
    ui.describe(id, Semantics::new(Role::Heading, &**title));
    let y = y + 2.0 * k * (1.0 - floating);
    let style = Style::row().height((SECTION - 4.0) * k).padding((12.0 * k, 0.0)).absolute(Some(0.0), Some(y), Some(0.0), None);
    let node = Node::new(id, style).glass(t.glass_heading(), SECTION_RADIUS * k, GlassState { amount: floating, touch: None });
    ui.add(node, |ui| {
        let font = t.caption.clone().weight(650);
        let id = ui.make_id("title");
        ui.text_node(id, Style::row(), TextSpec::new(title.clone(), font).ellipsis(), t.text_secondary.lerp(t.text, 0.35));
    });
}

impl Ui {
    /// Bring a row of a [`VirtualList`] with this id into the middle of the view.
    pub fn scroll_to_row(&mut self, list: Id, row: usize) {
        self.set_state(list.with("go-to"), Some(GoTo { row, centre: true }));
        self.request_repaint();
    }
    /// A plain scrolling list of `count` rows, of which only the visible ones are built.
    pub fn virtual_list(&mut self, count: usize, row_height: f32, row: impl FnMut(&mut Ui, usize)) -> VirtualListResponse {
        VirtualList::new(count).row_height(row_height).show(self, &mut (), row)
    }
}

// --- Shared by lists, trees and tables ---------------------------------------

/// Replace what is not a usable length.
pub(crate) fn clean(v: f32, or: f32) -> f32 {
    if v.is_finite() { v.max(0.0) } else { or }
}

/// A length set by the program, or `None` for the one of the design.
pub(crate) fn given(v: f32) -> Option<f32> {
    v.is_finite().then(|| v.max(0.0))
}

/// How large rows and what is in them are compared to the design, see
/// [`Theme::scaled`](crate::theme::Theme::scaled).
pub(crate) fn row_scale(ui: &Ui) -> f32 {
    let k = ui.theme().scale;
    if k.is_finite() { k.clamp(0.1, 20.0) } else { 1.0 }
}

/// Rows that cannot be chosen, by index and in order.
#[derive(Default)]
pub(crate) struct OffRows(Vec<usize>);

impl OffRows {
    pub fn new(rows: impl IntoIterator<Item = usize>) -> Self {
        let mut all: Vec<usize> = rows.into_iter().collect();
        all.sort_unstable();
        OffRows(all)
    }
    /// Whether this one can be chosen.
    pub fn can(&self, i: usize) -> bool {
        // Where all rows up to this one are off, no search is needed: a long list that is off as a
        // whole is walked in search of a row for the cursor.
        self.0.get(i) != Some(&i) && self.0.binary_search(&i).is_err()
    }
}

/// Where a key ends up that aims at row `to`: beyond rows that cannot be chosen, or else as far as
/// it gets on the way from `from`.
pub(crate) fn land(to: usize, from: Option<usize>, count: usize, down: bool, can: &dyn Fn(usize) -> bool) -> Option<usize> {
    if down {
        (to..count).chain((from.unwrap_or(0)..to).rev()).find(|i| can(*i))
    } else {
        (0..=to).rev().chain(to + 1..from.map_or(count, |f| f + 1)).find(|i| can(*i))
    }
}

/// Resistance beyond a limit: follows less and less, and never further than `reach`.
pub(crate) fn rubber(over: f32, reach: f32) -> f32 {
    let reach = reach.max(1.0);
    over.signum() * reach * (1.0 - 1.0 / (over.abs() * 0.5 / reach + 1.0))
}

/// Opacity of a row on its way to a place further off: rows that pass each other would
/// otherwise be a tangle of text.
pub(crate) fn passing(away: f32, height: f32) -> f32 {
    let k = ((away.abs() / height.max(1.0) - 0.7) / 1.3).clamp(0.0, 1.0);
    1.0 - 0.8 * k * k * (3.0 - 2.0 * k)
}

pub(crate) fn spacer(ui: &mut Ui, id: Id, h: f32) {
    if h > 0.01 {
        ui.leaf(Node::new(id, Style::row().height(h).shrink(0.0)));
    }
}

/// Slots that overlap `lo..hi`, given all tops and the end.
fn range_in(tops: &[f32], lo: f32, hi: f32) -> (usize, usize) {
    let n = tops.len().saturating_sub(1);
    let first = tops[1.min(tops.len())..].partition_point(|b| *b < lo).min(n);
    let last = tops[..n].partition_point(|t| *t < hi).max(first);
    (first, last)
}

/// The visible part of a tall node, measured from its top.
#[derive(Clone, Copy, Default)]
pub(crate) struct ViewWindow {
    known: bool,
    pub exact: (f32, f32),
}

impl ViewWindow {
    /// What to build: the visible part of last frame, with room for how far it may have
    /// moved since.
    pub fn update(&mut self, ui: &Ui, id: Id) -> (f32, f32) {
        let before = self.exact;
        let moved = match (ui.rect_of(id), ui.visible_rect(id)) {
            (Some(r), Some(v)) => {
                self.exact = (v.y - r.y, v.bottom() - r.y);
                if self.known { self.exact.0 - before.0 } else { 0.0 }
            }
            _ => {
                self.exact = (0.0, ui.window_size().y);
                0.0
            }
        };
        self.known = true;
        let more = ((self.exact.1 - self.exact.0) * 0.4).clamp(120.0, 800.0);
        (self.exact.0 - more + 1.5 * moved.min(0.0), self.exact.1 + more + 1.5 * moved.max(0.0))
    }
}

/// What the pointer did to the rows in this frame, by index.
#[derive(Clone, Copy, Default)]
pub(crate) struct Press {
    pub started: Option<usize>,
    pub clicked: Option<usize>,
    pub double: Option<usize>,
    pub secondary: Option<usize>,
    /// Go there, as with the arrow keys.
    pub go: Option<usize>,
}

impl Press {
    pub fn read(&mut self, ui: &mut Ui, list: Id, r: &Response, i: usize) {
        ui.is_menu_row(r.id, list);
        let menu = ContextMenu::asked(ui, r);
        for (on, slot) in [
            (r.press_started, &mut self.started),
            (r.clicked, &mut self.clicked),
            (r.double_clicked, &mut self.double),
            (menu, &mut self.secondary),
        ] {
            if on {
                *slot = Some(i);
            }
        }
    }
}

/// Keyboard cursor and start of a range, with the index they had last.
struct PickState<K> {
    cursor: Option<(usize, K)>,
    anchor: Option<(usize, K)>,
    /// The rows after and before the cursor, and the first and last one.
    around: Vec<K>,
    keyed: bool,
    focused: bool,
}

impl<K> Default for PickState<K> {
    fn default() -> Self {
        PickState { cursor: None, anchor: None, around: Vec::new(), keyed: false, focused: false }
    }
}

pub(crate) struct Picked {
    pub cursor: Option<usize>,
    /// The cursor moved with the keyboard, so show the row it is on.
    pub reveal: bool,
    pub changed: bool,
    pub activated: Option<usize>,
    /// The keyboard was used last, so show where the cursor is.
    pub keyed: bool,
}

/// Selecting rows with the pointer and the keyboard, one or many. Those that `can` denies are
/// passed over: they can be selected by the program and the keyboard can start from there.
#[allow(clippy::too_many_arguments)]
pub(crate) fn pick<K: PartialEq + Clone + 'static, S: ListSelection<K>>(
    ui: &mut Ui,
    id: Id,
    focus: &Response,
    press: Press,
    count: usize,
    page: usize,
    key: &dyn Fn(usize) -> K,
    can: &dyn Fn(usize) -> bool,
    sel: &mut S,
) -> Picked {
    let sid = id.with("pick");
    let mut s = ui.with_state(sid, |s: &mut PickState<K>| std::mem::take(s));
    let find = |e: &Option<(usize, K)>| {
        let (i, k) = e.as_ref()?;
        if *i < count && key(*i) == *k { Some(*i) } else { (0..count).find(|i| key(*i) == *k) }
    };
    let mut cursor = find(&s.cursor);
    let mut anchor = find(&s.anchor);
    if let (None, Some((old, _)), true) = (cursor, &s.cursor, count > 0) {
        // The row was removed. If this is still the same list, go on where it was.
        let at = |k: &K| (0..count).find(|i| key(*i) == *k);
        let old = (*old).min(count - 1);
        cursor = match s.around.first().and_then(at) {
            Some(next) => Some(next),
            None => s.around.iter().skip(1).any(|k| at(k).is_some()).then_some(old),
        };
        anchor = anchor.or(cursor);
    }
    let (mut reveal, mut changed) = (false, false);
    let mods = ui.modifiers();

    let only = |sel: &mut S, i: usize| {
        let k = key(i);
        let was = sel.selected_count() == 1 && sel.is_selected(&k);
        if !was {
            sel.select_none();
            sel.select(k, true);
        }
        // A list without selection never changes.
        !was && sel.selected_count() > 0
    };
    let range = |sel: &mut S, a: usize, b: usize, keep: bool| {
        if !keep {
            sel.select_none();
        }
        for i in (a.min(b)..=a.max(b)).filter(|i| can(*i)) {
            sel.select(key(i), true);
        }
        true
    };
    let usable = |i: &usize| *i < count && can(*i);

    if let Some(i) = press.started.filter(usable) {
        s.keyed = false;
        if S::MULTIPLE && mods.shift {
            changed |= range(sel, anchor.or(cursor).unwrap_or(i), i, mods.command());
            anchor = anchor.or(cursor).or(Some(i));
        } else if mods.command() && S::MULTIPLE {
            let k = key(i);
            let on = !sel.is_selected(&k);
            sel.select(k, on);
            (changed, anchor) = (true, Some(i));
        } else {
            // One of several selected rows may be about to be dragged; wait for the click.
            if sel.selected_count() < 2 || !sel.is_selected(&key(i)) {
                changed |= only(sel, i);
            }
            anchor = Some(i);
        }
        cursor = Some(i);
    }
    if let Some(i) = press.clicked.filter(usable) && S::MULTIPLE && !mods.shift && !mods.command() && sel.selected_count() > 1 {
        changed |= only(sel, i);
    }
    if let Some(i) = press.secondary.filter(usable) {
        if !sel.is_selected(&key(i)) {
            changed |= only(sel, i);
        }
        (cursor, anchor) = (Some(i), Some(i));
        // The keys are for this list from now on, also after its menu has closed.
        ui.focus(id);
    }

    if let Some(i) = press.go.filter(usable) {
        changed |= only(sel, i);
        (cursor, anchor) = (Some(i), Some(i));
        (reveal, s.keyed) = (true, true);
    }

    let mut activated = press.double.filter(usable);
    if focus.focused && count > 0 {
        let last = count - 1;
        let start = |sel: &S| if sel.selected_count() > 0 { (0..count).find(|i| sel.is_selected(&key(*i))) } else { None };
        if !s.focused && cursor.is_none_or(|c| sel.selected_count() > 0 && !sel.is_selected(&key(c))) {
            cursor = start(sel).or(cursor);
        }
        if focus.focus_visible {
            cursor = cursor.or_else(|| land(0, None, count, true, can));
            // Tabbing in shows the whole list; show the row instead.
            reveal |= !s.focused;
        }
        if ui.menu_key_waits() {
            cursor = cursor.or_else(|| start(sel));
            // Like after a right click, the menu is about a selected row that can be seen.
            if let Some(c) = cursor.filter(usable) {
                if !sel.is_selected(&key(c)) {
                    changed |= only(sel, c);
                    anchor = Some(c);
                }
                (reveal, s.keyed) = (true, true);
            }
        }
        let page = page.saturating_sub(1).max(1);
        type Step = fn(usize, usize, usize) -> usize;
        // The second one is the way it looks for a row that can be chosen.
        let steps: [(Key, bool, Step); 6] = [
            (Key::Down, true, |c, _, last| (c + 1).min(last)),
            (Key::Up, false, |c, _, _| c.saturating_sub(1)),
            (Key::PageDown, true, |c, page, last| (c + page).min(last)),
            (Key::PageUp, false, |c, page, _| c.saturating_sub(page)),
            (Key::Home, true, |_, _, _| 0),
            (Key::End, false, |_, _, last| last),
        ];
        for (k, down, step) in steps {
            for (m, extend, select) in [
                (Modifiers::NONE, false, true),
                (Modifiers::SHIFT, S::MULTIPLE, true),
                (Modifiers::COMMAND, false, !S::MULTIPLE),
            ] {
                while ui.consume_key(m, k) {
                    let to = match cursor {
                        Some(c) => step(c, page, last),
                        // The first press goes to the end one comes from.
                        None => if matches!(k, Key::Up | Key::End) { last } else { 0 },
                    };
                    let Some(to) = land(to, cursor, count, down, can) else { continue };
                    if extend {
                        let a = anchor.or(cursor).unwrap_or(to);
                        changed |= range(sel, a, to, false);
                        anchor = Some(a);
                    } else if select {
                        changed |= only(sel, to);
                        anchor = Some(to);
                    }
                    cursor = Some(to);
                    (reveal, s.keyed) = (true, true);
                }
            }
        }
        if let Some(c) = cursor {
            for m in [Modifiers::NONE, Modifiers::COMMAND] {
                if ui.consume_key(m, Key::Space) && can(c) {
                    if S::MULTIPLE {
                        let k = key(c);
                        let on = !sel.is_selected(&k);
                        sel.select(k, on);
                        changed = true;
                    } else {
                        changed |= only(sel, c);
                    }
                    (anchor, s.keyed) = (Some(c), true);
                }
            }
            if ui.consume_key(Modifiers::NONE, Key::Enter) && can(c) {
                activated = Some(c);
            }
        }
        if S::MULTIPLE && ui.consume_key(Modifiers::COMMAND, Key::Char('a')) {
            changed |= range(sel, 0, last, true);
        }
    }
    s.focused = focus.focused;
    s.keyed &= focus.focused;
    let keep = |i: Option<usize>| i.map(|i| (i, key(i)));
    (s.cursor, s.anchor) = (keep(cursor), keep(anchor));
    s.around.clear();
    if let Some(c) = cursor {
        s.around.extend([c + 1, c.wrapping_sub(1), 0, count - 1].into_iter().filter(|i| *i < count && *i != c).map(key));
    }
    let keyed = s.keyed;
    ui.set_state(sid, s);
    Picked { cursor, reveal, changed, activated, keyed }
}

/// Where a row is drawn, for the patches behind it.
#[derive(Clone, Copy)]
pub(crate) struct RowPlace {
    pub id: Id,
    pub top: f32,
    pub bottom: f32,
    pub hovered: bool,
    pub pressed: bool,
    pub selected: bool,
    pub cursor: bool,
    /// There may be a line above it.
    pub line: bool,
    /// How much of the row is there.
    pub fade: f32,
    /// It cannot be chosen.
    pub off: bool,
}

pub(crate) struct PatchLook {
    pub radius: f32,
    /// Selected neighbours melt into one shape.
    pub joined: bool,
    pub multiple: bool,
    /// How many rows are selected, visible or not.
    pub count: usize,
    /// Show the keyboard cursor.
    pub ring: bool,
    pub lines: Option<f32>,
}

/// Coloured shapes behind rows.
#[derive(Clone, Debug, Default)]
pub(crate) struct RowPatches {
    /// Top, bottom, radii, colour and strength of the lit edge.
    fills: Vec<(f32, f32, Radii, Color, f32)>,
    ring: Option<(f32, f32, f32, Color)>,
    lines: Vec<(f32, f32, Color)>,
    /// Where they end, from the right.
    line_end: f32,
    radius: f32,
}

#[derive(Clone, Copy, Default)]
struct GlideState {
    key: Option<Id>,
    top: f32,
    bottom: f32,
    down: bool,
}

/// Where a gliding patch belongs.
#[derive(Clone, Copy)]
pub(crate) enum PatchAt {
    Nowhere,
    /// At a row that is not being built, so out of sight.
    Hidden,
    Row(Id, f32, f32),
}

/// A patch that moves from row to row like a drop: the edge in front hurries ahead and the
/// other one follows. It keeps the distance to its row, so it stays with it when the row
/// itself moves. Returns top, bottom and visibility.
pub(crate) fn glide_patch(ui: &mut Ui, id: Id, at: PatchAt, lead: Spring, follow: Spring) -> Option<(f32, f32, f32)> {
    let mut s: GlideState = ui.state(id);
    let (alpha, top_id, bottom_id) = (id.with("alpha"), id.with("top"), id.with("bottom"));
    let out = match at {
        PatchAt::Hidden => None,
        PatchAt::Nowhere => {
            let v = ui.animate(alpha, 0.0, Spring::new(0.22, 1.0)).clamp(0.0, 1.0);
            if v < 0.01 {
                s.key = None;
            }
            s.key.map(|_| (s.top, s.bottom, v))
        }
        PatchAt::Row(key, top, bottom) => {
            if s.key != Some(key) {
                let (mut a, mut b) = if s.key.is_some() { (s.top - top, s.bottom - bottom) } else { (0.0, 0.0) };
                // A long way is cut short, or it would be a flash across the screen.
                let far = if a.abs() > b.abs() { a } else { b };
                let most = 420.0 * row_scale(ui);
                let cut = far - far.clamp(-most, most);
                (a, b) = (a - cut, b - cut);
                for (i, v) in [(top_id, a), (bottom_id, b)] {
                    let speed = if s.key.is_some() { ui.velocity(i) } else { 0.0 };
                    ui.set_animation(i, v);
                    ui.impulse(i, speed);
                }
                s.down = a < 0.0;
                s.key = Some(key);
            }
            let v = ui.animate(alpha, 1.0, Spring::new(0.18, 1.0)).clamp(0.0, 1.0);
            let (up, down) = if s.down { (follow, lead) } else { (lead, follow) };
            s.top = top + ui.animate(top_id, 0.0, up);
            s.bottom = (bottom + ui.animate(bottom_id, 0.0, down)).max(s.top + 4.0);
            Some((s.top, s.bottom, v))
        }
    };
    ui.set_state(id, s);
    out
}

/// Hover, selection, separators and focus ring for the rows that are built.
pub(crate) fn row_patches(ui: &mut Ui, id: Id, rows: &[RowPlace], look: &PatchLook) -> RowPatches {
    let t = ui.theme();
    let mut out = RowPatches { radius: look.radius, line_end: 12.0 * row_scale(ui), ..Default::default() };
    let all = Radii::all(look.radius);
    let row = |r: &RowPlace| PatchAt::Row(r.id, r.top, r.bottom);
    let faint = if ui.is_enabled() { t.disabled_opacity.clamp(0.0, 1.0) } else { 1.0 };
    let seen = |r: &RowPlace| if r.off { r.fade * faint } else { r.fade };

    let hot = rows.iter().find(|r| r.hovered);
    let press = ui.animate_bool(id.with("press"), hot.is_some_and(|r| r.pressed), Spring::TIGHT).clamp(0.0, 1.0);
    let hover = glide_patch(ui, id.with("hover"), hot.map_or(PatchAt::Nowhere, row), Spring::new(0.15, 0.95), Spring::new(0.21, 0.95));
    if let Some((a, b, v)) = hover {
        let squeeze = press * 0.8;
        out.fills.push((a + squeeze, b - squeeze, all, t.fill.lerp(t.fill_hover, 0.35 + 0.65 * press).fade(v), 0.0));
    }

    let edge = if t.is_dark() { 0.20 } else { 0.45 };
    if look.multiple {
        let several = look.count > 1;
        let on: Vec<f32> = rows.iter().map(|r| ui.animate_bool(r.id.with("sel"), r.selected && several, Spring::new(0.2, 1.0)).clamp(0.0, 1.0)).collect();
        for (i, r) in rows.iter().enumerate().filter(|(i, _)| on[*i] > 0.004) {
            // Round only where the neighbour is not selected as well.
            let near = |j: Option<usize>| if look.joined { j.and_then(|j| on.get(j)).copied().unwrap_or(0.0) } else { 0.0 };
            let (up, down) = (look.radius * (1.0 - near(i.checked_sub(1))), look.radius * (1.0 - near(Some(i + 1))));
            out.fills.push((r.top, r.bottom, Radii::new(up, up, down, down), t.selection.fade(on[i] * seen(r)), 0.0));
        }
    }
    let sel_id = id.with("selected");
    let at = match rows.iter().find(|r| r.selected) {
        Some(r) if look.count == 1 => row(r),
        _ if look.count == 1 => {
            // Gone, or only scrolled out of sight?
            let key = ui.state::<GlideState>(sel_id).key;
            if rows.iter().any(|r| Some(r.id) == key) { PatchAt::Nowhere } else { PatchAt::Hidden }
        }
        _ => PatchAt::Nowhere,
    };
    let drop = (Spring::new(0.26, 0.86), Spring::new(0.40, 0.80));
    if let Some((a, b, v)) = glide_patch(ui, sel_id, at, drop.0, drop.1) {
        let lit = rows.iter().find(|r| r.selected);
        // As faint as the row, but not brighter at once when it leaves for another one or fades.
        let dim = if rows.iter().any(|r| r.off) {
            let key = sel_id.with("dim");
            let off = lit.map_or_else(|| ui.state(key), |r| r.off);
            ui.set_state(key, off);
            ui.animate(key, if off { faint } else { 1.0 }, drop.0).clamp(0.0, 1.0)
        } else {
            1.0
        };
        // It goes away together with its row.
        let v = v * dim * lit.map_or(1.0, |r| r.fade);
        out.fills.push((a, b, all, t.selection.fade(v), edge * v));
    }
    let at = rows.iter().find(|r| r.cursor && look.ring).map_or(PatchAt::Nowhere, row);
    out.ring = glide_patch(ui, id.with("ring"), at, drop.0, drop.1).map(|(a, b, v)| (a, b, v, t.focus));

    if let Some(inset) = look.lines {
        for r in rows.iter().filter(|r| r.line) {
            // Lines give way to the patches.
            let covered = out.fills.iter().map(|(a, b, _, c, _)| {
                let inside = ((r.top - a).min(b - r.top) + 3.0) / 3.0;
                inside.clamp(0.0, 1.0) * (c.a / t.fill.a.max(0.01)).min(1.0)
            });
            let free = 1.0 - covered.fold(0.0, f32::max);
            out.lines.push((r.top, inset, t.separator.fade(free * r.fade)));
        }
    }
    out
}

/// Draw patches behind the rows added after it. `origin` is where the parent starts in the
/// coordinates of the patches.
pub(crate) fn patch_node(ui: &mut Ui, id: Id, p: RowPatches, origin: f32) {
    ui.leaf(Node::new(id, cover()).paint(move |painter, r| p.draw(painter, r, origin)));
}

/// Like [`patch_node`], for patches that are only known after the rows were added.
pub(crate) fn patch_node_late(ui: &mut Ui, id: Id, p: Rc<RefCell<RowPatches>>) {
    ui.leaf(Node::new(id, cover()).paint(move |painter, r| p.borrow().draw(painter, r, 0.0)));
}

/// All of the parent, without taking part in its layout.
pub(crate) fn cover() -> Style {
    Style::row().absolute(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
}

/// Like [`cover`], for things that stay in view while the rest scrolls. They do not count as
/// content of the scroll area, which could otherwise not get shorter than where they are.
pub(crate) fn afloat() -> Style {
    let mut s = cover();
    s.t.overflow = taffy::Point { x: taffy::Overflow::Hidden, y: taffy::Overflow::Hidden };
    s
}

impl RowPatches {
    fn draw(&self, painter: &mut Painter, r: Rect, origin: f32) {
        let at = |a: f32, b: f32| -> Rect { rect(r.x, r.y + a - origin, r.w, b - a) };
        for (a, b, radii, c, edge) in &self.fills {
            painter.rect(at(*a, *b), *radii, *c);
            if *edge > 0.0 {
                painter.stroke(at(*a, *b), *radii, 1.0, Fill::vertical(Color::white(*edge), Color::white(*edge * 0.2)));
            }
        }
        let w = 1.0 / painter.scale_factor();
        for (y, inset, c) in &self.lines {
            painter.rect(rect(r.x + inset, r.y + y - origin - w * 0.5, (r.w - inset - self.line_end).max(0.0), w), 0.0, *c);
        }
        if let Some((a, b, v, c)) = self.ring {
            painter.stroke(at(a, b), self.radius, 2.0, c.fade(v));
        }
    }
}

/// Least width of a title, so that what stands beside it does not take everything when
/// space is short.
pub(crate) fn title_room(ui: &mut Ui, title: &Arc<str>, font: &TextStyle) -> f32 {
    ui.layout_text(&TextSpec::new(title.clone(), font.clone()).ellipsis(), None).size.x.min(64.0 * row_scale(ui))
}

/// Build the content of a row. A [`ListRow`] inside finds out which row it is in and
/// describes it; anything else is described by its number.
pub(crate) fn row_scope(ui: &mut Ui, info: ListRowInfo, live: bool, f: impl FnOnce(&mut Ui)) {
    let before = ui.with_state(row_stash(), |s: &mut Option<ListRowInfo>| s.replace(info));
    ui.with_scope(info.id, f);
    let left = ui.with_state(row_stash(), |s: &mut Option<ListRowInfo>| std::mem::replace(s, before));
    if live && left.is_some() {
        ui.describe(info.id, Semantics::new(Role::ListItem, ui.tr_with("Row {}", info.index + 1)).toggled(info.selected));
    }
}

/// Icon and text for a place that has nothing to show.
pub(crate) fn empty_state(ui: &mut Ui, id: Id, icon: Icon, title: Arc<str>, hint: Arc<str>) {
    let (t, k) = (ui.theme(), row_scale(ui));
    let v = ui.animate_from(id.with("in"), 0.0, 1.0, Spring::new(0.45, 0.85));
    let style = Style::column().padding((20.0 * k, 30.0 * k)).gap(4.0 * k).align(Align::Center).justify(Justify::Center);
    ui.add(Node::new(id, style).opacity(v).offset(vec2(0.0, 10.0 * k * (1.0 - v))), |ui| {
        icon_node(ui, icon, 30.0 * k, t.text_tertiary);
        ui.space(4.0 * k);
        Label::new(title).font(t.body_strong.clone()).text_align(crate::text::TextAlign::Center).show(ui);
        if !hint.is_empty() {
            Label::new(hint).font(t.caption.clone()).tone(Tone::Secondary).text_align(crate::text::TextAlign::Center).show(ui);
        }
    });
}
