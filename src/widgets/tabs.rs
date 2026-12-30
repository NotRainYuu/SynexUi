//! Tabs, page transitions and the floating bar at the bottom of an app.

use super::button::{PressMotion, focus_ring};
use super::list::row_scale;
use super::nav::{badge_width, coverage, item_from, liquid_span, nav_font, paint_badge, paint_line, smooth, squash, text_width};
use super::scroll::ScrollArea;
use super::styled;
use crate::anim::Spring;
use crate::geom::{Edges, Radii, Rect, Vec2, lerp, rect, vec2};
use crate::icons::{self, Icon};
use crate::id::Id;
use crate::input::{CursorIcon, Key, Modifiers};
use crate::paint::GlassState;
use crate::style::{Align, Justify, Len, Style, Styled};
use crate::text::TextStyle;
use crate::theme::Glass;
use crate::ui::{Node, Placement, Response, Role, Semantics, Sense, Ui};
use std::collections::{HashMap, HashSet};
use std::hash::Hash;
use std::sync::Arc;

/// One tab of [`Tabs`] or [`BottomBar`]. Plain strings and `(icon, text)` pairs convert
/// to it.
#[derive(Clone, Debug, PartialEq)]
pub struct TabItem {
    key: Option<Id>,
    label: Arc<str>,
    icon: Option<Icon>,
    badge: Option<Arc<str>>,
    closable: Option<bool>,
    enabled: bool,
}
item_from!(TabItem);

impl TabItem {
    /// A tab with this label.
    pub fn new(label: impl Into<Arc<str>>) -> Self {
        TabItem { key: None, label: label.into(), icon: None, badge: None, closable: None, enabled: true }
    }
    /// An icon before the label.
    pub fn icon(mut self, i: Icon) -> Self {
        self.icon = Some(i);
        self
    }
    /// A small counter; an empty text shows a dot.
    pub fn badge(mut self, b: impl Into<Arc<str>>) -> Self {
        self.badge = Some(b.into());
        self
    }
    /// What identifies the tab when the list changes; its label by default. Needed
    /// when labels change or repeat.
    pub fn key(mut self, k: impl Hash) -> Self {
        self.key = Some(Id::new(k));
        self
    }
    /// Overrides [`Tabs::closable`] for this tab.
    pub fn closable(mut self, on: bool) -> Self {
        self.closable = Some(on);
        self
    }
    /// A disabled tab is faint and cannot be chosen.
    pub fn enabled(mut self, on: bool) -> Self {
        self.enabled = on;
        self
    }
}

/// A row of tabs. A drop of glass marks the current one and flows over to the next.
///
/// ```no_run
/// # use synex_ui::prelude::*;
/// # fn demo(ui: &mut Ui, tab: &mut usize, files: &mut Vec<String>) {
/// Tabs::new(&["General", "Network", "About"]).show(ui, tab);
///
/// // Tabs the user can close and drag around:
/// Tabs::new(&*files).closable().reorderable().show(ui, tab).apply(files);
/// # }
/// ```
pub struct Tabs {
    items: Vec<TabItem>,
    underline: bool,
    closable: bool,
    reorder: bool,
    enabled: bool,
    id: Option<Id>,
    style: Style,
}
styled!(Tabs);

/// What happened to [`Tabs`]. The selection is already adjusted to the new order;
/// repeat the change on your list with [`TabsResponse::apply`].
#[derive(Clone, Copy, Debug)]
pub struct TabsResponse {
    /// `changed` is set when another tab was selected.
    pub response: Response,
    /// The user closed this tab.
    pub closed: Option<usize>,
    /// The user moved a tab from one place to another.
    pub moved: Option<(usize, usize)>,
}

impl TabsResponse {
    /// Another tab was selected.
    pub fn changed(&self) -> bool {
        self.response.changed
    }
    /// Remove the closed tab from `list` and move the dragged one. Returns the removed
    /// entry.
    pub fn apply<T>(&self, list: &mut Vec<T>) -> Option<T> {
        if let Some((from, to)) = self.moved.filter(|(a, b)| *a < list.len() && *b < list.len()) {
            let x = list.remove(from);
            list.insert(to, x);
        }
        self.closed.filter(|i| *i < list.len()).map(|i| list.remove(i))
    }
}

/// A tab that was removed and is fading out.
#[derive(Clone)]
struct Ghost {
    id: Id,
    item: TabItem,
    x: f32,
    w: f32,
}

#[derive(Clone, Copy)]
struct TabDrag {
    key: Id,
    /// Pointer position inside the tab.
    grab: f32,
}

/// What is kept between frames, so that a long list is only measured when it changes.
#[derive(Default)]
struct TabsState {
    items: Vec<TabItem>,
    font: Option<TextStyle>,
    /// The scale of the theme it was measured for.
    k: f32,
    closable: bool,
    keys: Vec<Id>,
    widths: Vec<f32>,
    starts: Vec<f32>,
    total: f32,
    visible: Vec<Ghost>,
    ghosts: Vec<Ghost>,
    drag: Option<TabDrag>,
    /// The tab that was last scrolled into view.
    revealed: Option<Id>,
}

const TAB_GAP: f32 = 2.0;
const CLOSE_SIZE: f32 = 18.0;

impl Tabs {
    /// One tab for each item: a label, an `(icon, label)` pair or a [`TabItem`].
    pub fn new<T: Into<TabItem>>(items: impl IntoIterator<Item = T>) -> Self {
        Tabs {
            items: items.into_iter().map(Into::into).collect(),
            underline: false,
            closable: false,
            reorder: false,
            enabled: true,
            id: None,
            style: Style::row().align_self(Align::Start),
        }
    }
    /// Mark the current tab with a line instead of a drop, for the top of a page.
    pub fn underline(mut self) -> Self {
        self.underline = true;
        self.style = self.style.align_self(Align::Stretch);
        self
    }
    /// Give every tab a button that closes it. The Delete key and a click with the middle button
    /// do the same.
    pub fn closable(mut self) -> Self {
        self.closable = true;
        self
    }
    /// Let the user drag tabs to another place, or move them with Ctrl+Shift+arrow.
    pub fn reorderable(mut self) -> Self {
        self.reorder = true;
        self
    }
    /// Use this id instead of one made from the place in the code, for example to keep the
    /// state when the widget moves.
    pub fn id(mut self, id: Id) -> Self {
        self.id = Some(id);
        self
    }

    /// Bring the kept measurements up to date.
    fn refresh(&self, ui: &mut Ui, id: Id, s: &mut TabsState, pad: f32) {
        let (font, k) = (nav_font(ui), row_scale(ui));
        if s.items == self.items && s.font.as_ref() == Some(&font) && s.k == k && s.closable == self.closable {
            return;
        }
        let first_time = s.font.is_none();
        let mut seen: HashMap<Id, u32> = HashMap::with_capacity(self.items.len());
        let keys: Vec<Id> = self
            .items
            .iter()
            .map(|i| {
                let k = id.with(i.key.unwrap_or_else(|| Id::new(&*i.label)));
                let n = seen.entry(k).or_default();
                *n += 1;
                if *n == 1 { k } else { k.with(*n) }
            })
            .collect();
        if !first_time {
            let old: HashSet<Id> = s.keys.iter().copied().collect();
            let fresh: Vec<Id> = keys.iter().copied().filter(|k| !old.contains(k)).take(9).collect();
            // A few new tabs grow into place; a whole new list is just there.
            if fresh.len() <= 8 && !old.is_empty() {
                fresh.iter().for_each(|k| ui.set_animation(k.with("in"), 0.0));
            }
            let new: HashSet<Id> = keys.iter().copied().collect();
            let gone: Vec<Ghost> = s.visible.iter().filter(|g| !new.contains(&g.id)).cloned().collect();
            if gone.len() <= 8 && !keys.is_empty() {
                gone.iter().for_each(|g| ui.set_animation(g.id.with("out"), 1.0));
                s.ghosts.extend(gone);
            }
        }
        s.widths.clear();
        s.starts.clear();
        let mut x = pad;
        for i in &self.items {
            let mut w = 28.0 * k + text_width(ui, &i.label, &font).min(200.0 * k);
            w += if i.icon.is_some() { 23.0 * k } else { 0.0 };
            w += i.badge.as_ref().map_or(0.0, |b| badge_width(ui, b) * k + 7.0 * k);
            w += if i.closable.unwrap_or(self.closable) { (CLOSE_SIZE - 2.0) * k } else { 0.0 };
            s.starts.push(x);
            s.widths.push(w);
            x += w + TAB_GAP * k;
        }
        s.total = (x - TAB_GAP * k).max(pad) + pad;
        if !first_time && s.k != k {
            // Another scale is not a motion: the tabs are at their new places at once.
            keys.iter().zip(&s.starts).for_each(|(key, x)| ui.set_animation(key.with("x"), *x));
            ui.set_animation(id.with("total"), s.total);
            s.revealed = None;
            ui.request_repaint();
        }
        (s.items, s.font, s.k, s.closable, s.keys) = (self.items.clone(), Some(font), k, self.closable, keys);
    }

    /// `false` fades it and makes it ignore the user.
    pub fn enabled(mut self, on: bool) -> Self {
        self.enabled = on;
        self
    }
    /// Draw the row. An index past the end means that no tab is selected.
    pub fn show(mut self, ui: &mut Ui, selected: &mut usize) -> TabsResponse {
        crate::widgets::dressed!(self, ui, show(selected));
        if !self.enabled {
            return ui.disabled(true, |ui| self.enabled(true).show(ui, selected));
        }
        let id = self.id.unwrap_or_else(|| ui.make_id("tabs"));
        let (area, strip) = (id.with("area"), id.with("strip"));
        let mut resp = ui.interact(id, Sense::NONE);
        let (t, k) = (ui.theme(), row_scale(ui));
        let (h, pad) = if self.underline { (t.control_height + 6.0 * k, 0.0) } else { (t.control_height + 4.0 * k, 4.0 * k) };
        let mut s: TabsState = ui.with_state(id, std::mem::take);
        // How much can be seen is only known for the scale of the last frame.
        let same = s.k == k || s.font.is_none();
        self.refresh(ui, id, &mut s, pad);
        let n = self.items.len();
        let mut closed = None;
        let mut moved = None;
        let mut sel = (*selected < n).then_some(*selected);

        // --- Keyboard ---
        let at = sel.unwrap_or(0);
        if n > 0 && ui.has_focus(s.keys[at]) {
            let enabled = |i: &usize| self.items[*i].enabled;
            let to = if ui.consume_key(Modifiers::NONE, Key::Left) {
                (0..n).map(|d| (at + n - 1 - d) % n).find(enabled)
            } else if ui.consume_key(Modifiers::NONE, Key::Right) {
                (0..n).map(|d| (at + 1 + d) % n).find(enabled)
            } else if ui.consume_key(Modifiers::NONE, Key::Home) {
                (0..n).find(enabled)
            } else if ui.consume_key(Modifiers::NONE, Key::End) {
                (0..n).rev().find(enabled)
            } else {
                None
            };
            if let Some(to) = to {
                sel = Some(to);
                ui.focus(s.keys[to]);
            } else if self.items[at].closable.unwrap_or(self.closable) && ui.consume_key(Modifiers::NONE, Key::Delete) {
                closed = Some(at);
            } else if self.reorder {
                let m = Modifiers::COMMAND.with_shift();
                if at > 0 && ui.consume_key(m, Key::Left) {
                    moved = Some((at, at - 1));
                } else if at + 1 < n && ui.consume_key(m, Key::Right) {
                    moved = Some((at, at + 1));
                }
            }
        }

        // --- What is visible ---
        let view = ui.rect_of(area).map_or(0.0, |r| r.w);
        let offset = ui.scroll_offset(area).x;
        let (from, to) = if view > 0.0 { (offset - 60.0, offset + view + 60.0) } else { (0.0, 2000.0) };
        let first = s.starts.partition_point(|x| *x < from).saturating_sub(1);
        let mut shown: Vec<usize> = (first..n).take_while(|i| s.starts[*i] < to).collect();
        let held = s.drag.and_then(|d| s.keys.iter().position(|k| *k == d.key));
        for i in [sel, held].into_iter().flatten() {
            if !shown.contains(&i) {
                shown.push(i);
            }
        }

        // --- Pointer ---
        let pointer = ui.interact(strip, Sense::HOVER);
        let pointer_x = pointer.pointer.map(|p| p.x - pointer.rect.x);
        let mut tabs: Vec<(usize, Response)> = Vec::with_capacity(shown.len());
        for &i in &shown {
            let key = s.keys[i];
            let mut sense = if sel.unwrap_or(0) == i { Sense::CLICK } else { Sense::TAP };
            if self.reorder && n > 1 {
                sense = sense | Sense::DRAG_HELD;
            }
            let r = ui.disabled(!self.items[i].enabled, |ui| ui.interact(key, sense));
            if r.clicked {
                sel = Some(i);
                ui.focus(key);
            }
            if r.enabled && ui.middle_clicked(key) && self.items[i].closable.unwrap_or(self.closable) {
                closed = Some(i);
            }
            if r.drag_started && r.enabled {
                sel = Some(i);
                ui.focus(key);
                // The pointer already moved a little before this counted as dragging.
                let x = pointer_x.unwrap_or(0.0) - r.drag_delta.x;
                s.drag = Some(TabDrag { key, grab: x - s.starts[i] });
            }
            tabs.push((i, r));
        }

        // The place where the held tab would land, and where it is now.
        let mut lift = None;
        if let Some(d) = s.drag {
            let i = s.keys.iter().position(|k| *k == d.key);
            let r = i.and_then(|i| tabs.iter().find(|t| t.0 == i)).map(|t| t.1);
            match (i, r) {
                (Some(i), Some(r)) if r.dragged || r.drag_started || r.drag_stopped => {
                    let w = s.widths[i];
                    let x = (pointer_x.unwrap_or(s.starts[i] + d.grab) - d.grab).clamp(pad, (s.total - pad - w).max(pad));
                    let middle = |j: usize| s.starts[j] + s.widths[j] * 0.5;
                    let mut j = i;
                    while j + 1 < n && x + w > middle(j + 1) {
                        j += 1;
                    }
                    while j > 0 && j <= i && x < middle(j - 1) {
                        j -= 1;
                    }
                    ui.set_cursor(CursorIcon::Grabbing);
                    if r.drag_stopped {
                        s.drag = None;
                        moved = (i != j).then_some((i, j));
                    } else if let Some(p) = pointer_x.filter(|_| s.total > view) {
                        // Scroll on when the tab is held near an end.
                        let p = p - offset;
                        let push = smooth(view - 40.0 * k, view, p) - smooth(40.0 * k, 0.0, p);
                        if push != 0.0 {
                            ui.scroll_to(area, vec2(offset + push * 45.0 * k, 0.0));
                        }
                    }
                    lift = Some((i, j, x));
                }
                _ => s.drag = None,
            }
        }
        let landing = lift.map(|(i, j, _)| (i, j)).or(moved);
        let gap = TAB_GAP * k;
        let place = |i: usize| match landing {
            Some((a, b)) if i == a => if b > a { s.starts[b] + s.widths[b] - s.widths[a] } else { s.starts[b] },
            Some((a, b)) if a < i && i <= b => s.starts[i] - s.widths[a] - gap,
            Some((a, b)) if b <= i && i < a => s.starts[i] + s.widths[a] + gap,
            _ => s.starts[i],
        };

        // --- Draw ---
        let mut style = self.style.clone().height(h).min_height(h).max_width(Len::FULL).min_width(0.0);
        if style.t.flex_shrink == 1.0 {
            // Give way before the neighbours do.
            style = style.shrink(1.0e3);
        }
        let (well, line, underline, bare, radii) = (t.well, t.separator, self.underline, ui.bare_fill(), t.control_corners());
        let outer = Node::new(id, style).paint(move |p, r| {
            let hair = 1.0 / p.scale_factor();
            if underline {
                p.rect(rect(r.x, r.bottom() - hair, r.w, hair), 0.0, line);
            } else {
                if let Some(f) = bare {
                    p.rect(r, radii, f);
                }
                p.rect(r, radii, well);
                p.stroke(r, radii, hair, crate::color::Fill::vertical(line.fade(0.4), line.fade(1.3)));
            }
        });
        // The row grows and shrinks along with its tabs.
        let total = ui.animate(id.with("total"), s.total, Spring::new(0.28, 1.0));
        let radius = if underline { 0.0 } else { radii.max().min(h * 0.5) };
        let mut now_visible = Vec::with_capacity(shown.len());
        ui.add(outer, |ui| {
            let scroll = ScrollArea::horizontal().id(area).hide_bars().height(h).radius(radius);
            scroll.content(|c| c.gap(0.0)).show(ui, |ui| {
                ui.add(Node::new(strip, Style::row().size(total, h).shrink(0.0)), |ui| {
                    // The drop belongs to the selected tab, wherever that is drawn.
                    let on = ui.presence(id.with("drop-in"), sel.is_some(), Spring::SMOOTH);
                    let mut span = None;
                    if let Some(i) = sel {
                        let key = s.keys[i];
                        let x = match lift {
                            Some((a, _, x)) if a == i => {
                                ui.set_animation(key.with("x"), x);
                                x
                            }
                            _ => ui.animate(key.with("x"), place(i), Spring::SNAPPY),
                        };
                        span = Some(liquid_span(ui, id.with("drop"), key, x, x + s.widths[i]));
                        ui.set_state(id.with("span"), span);
                    } else if on.is_some() {
                        span = ui.state(id.with("span"));
                    }
                    let raised = ui.animate_bool(id.with("raised"), lift.is_some(), Spring::SNAPPY).clamp(0.0, 1.2);
                    if let (Some((lo, hi)), Some(on)) = (span, on) {
                        let w = sel.map_or(hi - lo, |i| s.widths[i]);
                        if underline {
                            let accent = t.focus.fade(on.min(1.0));
                            let thin = squash(hi - lo, w);
                            let style = Style::row().size((hi - lo - 24.0 * k).max(8.0 * k), 3.0 * k).absolute(Some(lo + 12.0 * k), Some(h - 3.0 * k), None, None);
                            ui.leaf(Node::new(id.with("line"), style).paint(move |p, r| {
                                let k = r.h * thin.min(1.0);
                                p.rect(rect(r.x, r.bottom() - k, r.w, k), Radii::PILL, accent);
                            }));
                        } else {
                            let thin = squash(hi - lo, w);
                            let mut g = t.glass_control;
                            g.blur = 1.5;
                            g.shadow_blur += 8.0 * raised;
                            g.shadow_y += 3.0 * raised;
                            let style = Style::row().size(hi - lo, h - pad * 2.0).absolute(Some(lo), Some(pad), None, None);
                            ui.leaf(Node::new(id.with("drop"), style).raised().paint(move |p, r| {
                                let r = Rect::from_center_size(r.center(), vec2(r.w + 2.0 * k * raised, r.h * thin + 2.0 * k * raised));
                                p.glass(r, radii.inset(pad), &g, GlassState { amount: on, touch: None });
                            }));
                        }
                    }

                    for g in std::mem::take(&mut s.ghosts) {
                        let v = ui.animate(g.id.with("out"), 0.0, Spring::new(0.22, 1.0)).clamp(0.0, 1.0);
                        if v < 0.01 || s.keys.contains(&g.id) {
                            continue;
                        }
                        let (item, font, c) = (g.item.clone(), nav_font(ui), t.text_secondary);
                        let style = Style::row().size(g.w, h - pad * 2.0).absolute(Some(g.x), Some(pad), None, None);
                        let node = Node::new(g.id.with("ghost"), style).inert(true).opacity(v).scale(0.8 + 0.2 * v);
                        ui.leaf(node.paint(move |p, r| paint_line(p, &item.label, font, r.inset(Edges::xy(14.0 * k, 0.0)), c)));
                        s.ghosts.push(g);
                    }

                    // The held tab comes last, above its neighbours.
                    tabs.sort_by_key(|(i, _)| lift.is_some_and(|l| l.0 == *i));
                    for (i, r) in &tabs {
                        let (i, key, w) = (*i, s.keys[*i], s.widths[*i]);
                        let target = place(i);
                        let x = match lift {
                            Some((a, _, x)) if a == i => {
                                ui.set_animation(key.with("x"), x);
                                x
                            }
                            _ => ui.animate(key.with("x"), target, Spring::SNAPPY),
                        };
                        let cover = span.map_or(0.0, |(lo, hi)| coverage(lo, hi, x, x + w));
                        let spot = TabSpot {
                            key,
                            at: rect(target, pad, w, h - pad * 2.0),
                            dx: x - target,
                            cover: cover * on.unwrap_or(0.0).min(1.0),
                            selected: sel == Some(i),
                            // Labels stay sharp above a gliding drop. Only a tab in the
                            // hand passes over its neighbours.
                            raised: !underline && (sel == Some(i) || raised < 0.05),
                            closable: self.items[i].closable.unwrap_or(self.closable),
                            underline,
                        };
                        if tab(ui, &self.items[i], r, spot) {
                            closed = Some(i);
                        }
                        now_visible.push(Ghost { id: key, item: self.items[i].clone(), x, w });
                    }
                });
            });
        });
        s.visible = now_visible;

        // --- Follow the selection ---
        if let Some(i) = sel.filter(|_| view > 0.0 && lift.is_none() && same)
            && s.revealed != Some(s.keys[i])
        {
            s.revealed = Some(s.keys[i]);
            // Show a bit of the neighbour too, so it is clear that there is more.
            let (a, b) = (s.starts[i] - 48.0 * k, s.starts[i] + s.widths[i] + 48.0 * k);
            if a < offset || b > offset + view {
                let to = if a < offset { a } else { b - view };
                ui.scroll_to(area, vec2(to.min(a).max(0.0), 0.0));
            }
        }

        // --- Tell the caller ---
        if let Some(i) = sel {
            resp.changed = i != *selected;
            *selected = i;
            if let Some((a, b)) = moved {
                *selected = match i {
                    _ if i == a => b,
                    _ if a < i && i <= b => i - 1,
                    _ if b <= i && i < a => i + 1,
                    _ => i,
                };
                s.revealed = None;
            }
            if let Some(c) = closed {
                let i = *selected;
                if i > c || (i == c && i + 1 == n && i > 0) {
                    *selected = i - 1;
                }
                resp.changed |= i == c;
                // Keep the keyboard in the row when its tab goes away.
                if ui.has_focus(s.keys[c]) && n > 1 {
                    ui.focus(s.keys[if c + 1 < n { c + 1 } else { c - 1 }]);
                }
            }
        }
        if resp.changed || moved.is_some() || closed.is_some() {
            ui.request_repaint();
        }
        ui.set_state(id, s);
        TabsResponse { response: resp, closed, moved }
    }
}

struct TabSpot {
    key: Id,
    /// Place inside the strip.
    at: Rect,
    /// Distance still to glide.
    dx: f32,
    /// How much of it lies under the highlight.
    cover: f32,
    selected: bool,
    raised: bool,
    closable: bool,
    underline: bool,
}

/// Draw one tab. Returns whether it was closed.
fn tab(ui: &mut Ui, item: &TabItem, r: &Response, spot: TabSpot) -> bool {
    let (t, k) = (ui.theme(), row_scale(ui));
    let key = spot.key;
    let mut s = Semantics::new(Role::Tab, &*item.label).toggled(spot.selected);
    if let Some(b) = item.badge.as_ref().filter(|b| !b.is_empty()) {
        s = s.value(&**b);
    }
    s.enabled = item.enabled;
    ui.describe(key, s);
    let close = key.with("close");
    let cr = ui.interact(close, if spot.closable && item.enabled { Sense::TAP } else { Sense::NONE });
    let over = r.hovered || cr.hovered;
    if (r.hovered && !spot.selected || cr.hovered) && !r.dragged {
        ui.set_cursor(CursorIcon::Pointer);
    }
    let m = PressMotion::new(ui, &Response { hovered: over && item.enabled, pressed: r.pressed && !cr.pressed, ..*r });
    let v = ui.animate(key.with("in"), 1.0, Spring::SNAPPY);
    let seen = v.clamp(0.0, 1.0) * if item.enabled { 1.0 } else { 0.4 };
    let color = t.text_secondary.lerp(t.text, spot.cover.max(m.hover * 0.7));
    let icon_color = if spot.underline { color.lerp(t.ink(t.focus), spot.cover) } else { color };
    let (icon, label, badge, font) = (item.icon, item.label.clone(), item.badge.clone(), nav_font(ui));
    let badge_w = badge.as_ref().map(|b| badge_width(ui, b) * k);
    let (bg, fg) = (t.fill_pressed.lerp(t.accent, spot.cover), t.text.lerp(t.accent.on_color(), spot.cover));
    let hover = t.fill_hover.fade(m.hover * (1.0 - spot.cover));
    let (underline, closable, focus, ring) = (spot.underline, spot.closable, t.focus, r.focus_visible);
    let radii = t.control_corners();

    let style = Style::row().size(spot.at.w, spot.at.h).absolute(Some(spot.at.x), Some(spot.at.y), None, None);
    let mut node = Node::new(key, style).offset(vec2(spot.dx, 0.0)).scale(m.scale * (0.8 + 0.2 * v)).opacity(seen);
    if spot.raised {
        node = node.raised();
    }
    let node = node.paint(move |p, r| {
        let shape = if underline { rect(r.x + 1.0 * k, r.y + 3.0 * k, r.w - 2.0 * k, r.h - 9.0 * k) } else { r };
        let radius = if underline { Radii::all((9.0 * k).min(radii.max())) } else { radii.inset(4.0 * k) };
        p.rect(shape, radius, hover);
        let line = rect(r.x, r.y, r.w, if underline { r.h - 3.0 * k } else { r.h });
        let mut x = r.x + 14.0 * k;
        if let Some(i) = icon {
            p.icon(i, rect(x - 1.0 * k, line.y, 17.0 * k, line.h), icon_color);
            x += 23.0 * k;
        }
        let mut right = r.right() - 14.0 * k;
        if closable {
            right -= (CLOSE_SIZE - 2.0) * k;
        }
        if let (Some(b), Some(w)) = (&badge, badge_w) {
            right -= w + 7.0 * k;
            let at = vec2(right + 7.0 * k + w * 0.5, line.center().y);
            p.with_scale(at, k, |p| paint_badge(p, Rect::from_center_size(at, vec2(w / k, line.h)), b, bg, fg));
        }
        paint_line(p, &label, font, rect(x, line.y, right - x, line.h), color);
        if ring {
            focus_ring(p, shape.expand(-3.0), radius, focus);
        }
    });
    let selected = spot.selected;
    ui.add(node, |ui| {
        if !spot.closable {
            return false;
        }
        ui.describe(close, Semantics::new(Role::Button, ui.tr_with("Close {}", &item.label)));
        let m = PressMotion::new(ui, &cr);
        // Quiet until it is useful.
        let show = ui.animate_bool(close.with("show"), over || selected, Spring::SMOOTH).clamp(0.0, 1.0);
        let (fill, c) = (t.fill_hover.fade(m.hover), t.text_secondary.lerp(t.text, m.hover).fade(lerp(0.45, 1.0, show)));
        let size = CLOSE_SIZE * k;
        let y = (spot.at.h - if spot.underline { 3.0 * k } else { 0.0 } - size) * 0.5;
        let style = Style::row().size(size, size).absolute(None, Some(y), Some(9.0 * k), None);
        ui.leaf(Node::new(close, style).scale(m.scale).paint(move |p, r| {
            p.circle(r.center(), r.w * 0.5, fill);
            p.icon(icons::CLOSE, r.centered_square(12.0 * k), c);
        }));
        cr.clicked
    })
}

// --- Page transition ---------------------------------------------------------

/// Slides its content in the direction of travel whenever the page changes: forward
/// when the key gets larger, back when it gets smaller. The height follows smoothly.
///
/// ```no_run
/// # use synex_ui::prelude::*;
/// # fn demo(ui: &mut Ui, tab: &mut usize) {
/// Tabs::new(&["Day", "Week"]).show(ui, tab);
/// TabView::new().show_pages(ui, *tab, |ui, page| match page {
///     0 => ui.label("One day"),
///     _ => ui.label("Seven days"),
/// });
/// # }
/// ```
///
/// The view is as high as its page. For pages that fill the rest of a window, and above all
/// for pages that scroll, let it grow: a [`ScrollArea`](crate::widgets::ScrollArea) in a view
/// that follows its content has nothing to scroll.
///
/// ```no_run
/// # use synex_ui::prelude::*;
/// # fn demo(ui: &mut Ui, tab: &mut usize) {
/// TabView::new().grow(1.0).show_pages(ui, *tab, |ui, page| ui.scroll(|ui| ui.label(format!("Page {page}"))));
/// # }
/// ```
pub struct TabView {
    distance: Option<f32>,
    vertical: bool,
    id: Option<Id>,
    style: Style,
}
styled!(TabView);

struct PageState<K> {
    key: Option<K>,
    /// The page on its way out, and where it was when it had to go.
    leaving: Option<(K, f32)>,
    /// 1 when the pages move towards the start, -1 for the other way.
    direction: f32,
}
impl<K> Default for PageState<K> {
    fn default() -> Self {
        PageState { key: None, leaving: None, direction: 1.0 }
    }
}

/// How far a change of pages has come.
struct PageMotion<K> {
    /// 0 is just started, 1 is done, with some overshoot.
    v: f32,
    /// Offset of the page that arrives.
    offset: f32,
    direction: f32,
    leaving: Option<(K, f32)>,
}

impl Default for TabView {
    fn default() -> Self {
        TabView::new()
    }
}

impl TabView {
    /// Pages that move sideways.
    pub fn new() -> Self {
        TabView { distance: None, vertical: false, id: None, style: Style::column() }
    }
    /// How far pages travel, in pixels; 36 unless set.
    pub fn distance(mut self, px: f32) -> Self {
        self.distance = Some(if px.is_finite() { px } else { 0.0 });
        self
    }
    fn far(&self, ui: &Ui) -> f32 {
        self.distance.unwrap_or(36.0 * row_scale(ui))
    }
    /// Pages move up and down, as fits a sidebar.
    pub fn vertical(mut self) -> Self {
        self.vertical = true;
        self
    }
    /// Use this id instead of one made from the place in the code, for example to keep the
    /// state when the widget moves.
    pub fn id(mut self, id: Id) -> Self {
        self.id = Some(id);
        self
    }

    /// Show the content of page `key`. The page before it disappears at once.
    pub fn show<K, R>(mut self, ui: &mut Ui, key: K, f: impl FnOnce(&mut Ui) -> R) -> R
    where
        K: PartialOrd + Hash + Clone + 'static,
    {
        crate::widgets::dressed!(self, ui, show(key, f));
        let id = self.id.unwrap_or_else(|| ui.make_id("tab-view"));
        let m = self.advance(ui, id, &key);
        let page = page_id(id, &key);
        self.frame(ui, id, page, m.v, |ui, view| view.page(ui, page, m.offset, smooth(0.0, 0.8, m.v), false, f))
    }

    /// Show the content of page `key` while the page before it slides out. For that
    /// `f` is called for both; the page on its way out does not react to anything.
    pub fn show_pages<K, R>(mut self, ui: &mut Ui, key: K, mut f: impl FnMut(&mut Ui, &K) -> R) -> R
    where
        K: PartialOrd + Hash + Clone + 'static,
    {
        crate::widgets::dressed!(self, ui, show_pages(key, f));
        let id = self.id.unwrap_or_else(|| ui.make_id("tab-view"));
        let m = self.advance(ui, id, &key);
        let page = page_id(id, &key);
        self.frame(ui, id, page, m.v, |ui, view| {
            if let Some((old, from)) = m.leaving {
                let to = -m.direction * view.far(ui);
                let pid = page_id(id, &old);
                view.page(ui, pid, lerp(from, to, m.v.min(1.0)), smooth(0.45, 0.9, 1.0 - m.v), true, |ui| f(ui, &old));
            }
            view.page(ui, page, m.offset, smooth(0.0, 0.45, m.v), false, |ui| f(ui, &key))
        })
    }

    fn advance<K: PartialOrd + Hash + Clone + 'static>(&self, ui: &mut Ui, id: Id, key: &K) -> PageMotion<K> {
        let (progress, far) = (id.with("progress"), self.far(ui));
        let mut s: PageState<K> = ui.with_state(id, std::mem::take);
        let changed = s.key.as_ref().is_some_and(|k| k != key);
        if changed {
            let v = ui.animate(progress, 1.0, Spring::SNAPPY);
            let old = s.key.take().zip(Some(s.direction * far * (1.0 - v)));
            let back = s.leaving.as_ref().is_some_and(|(k, _)| k == key);
            s.direction = match old.as_ref().and_then(|(k, _)| k.partial_cmp(key)) {
                Some(std::cmp::Ordering::Greater) => -1.0,
                _ => 1.0,
            };
            // Turning round half way continues from where the page is.
            let speed = ui.velocity(progress);
            ui.set_animation(progress, if back { (1.0 - v).clamp(0.0, 1.0) } else { 0.0 });
            if back {
                ui.impulse(progress, -speed);
            }
            let height = ui.rect_of(id).map_or(0.0, |r| r.h);
            ui.set_animation(id.with("height"), height);
            s.leaving = old;
        }
        s.key = Some(key.clone());
        let v = ui.animate(progress, 1.0, Spring::new(0.42, 0.86));
        if v > 0.97 && !changed {
            s.leaving = None;
        }
        let m = PageMotion { v, offset: s.direction * far * (1.0 - v), direction: s.direction, leaving: s.leaving.clone() };
        ui.set_state(id, s);
        m
    }

    /// The box around the pages, which changes its height along with them.
    fn frame<R>(self, ui: &mut Ui, id: Id, page: Id, v: f32, f: impl FnOnce(&mut Ui, &TabView) -> R) -> R {
        let mut style = self.style.clone();
        let now = ui.rect_of(id).map_or(0.0, |r| r.h);
        // The height of a new page is known once it was laid out.
        let natural = ui.rect_of(page).map_or(now, |r| r.h);
        let height = ui.animate(id.with("height"), natural, Spring::new(0.34, 1.0));
        let moving = (v - 1.0).abs() > 0.002;
        if !self.fills() && (moving || (height - natural).abs() > 0.5) && now > 0.0 {
            style = style.height(height.max(0.0));
        }
        let mut node = Node::new(id, style);
        if moving {
            // Pages come and go softly at the edges.
            let k = (1.0 - v).clamp(0.0, 1.0) * 14.0 * row_scale(ui);
            node = node.clip_fade(if self.vertical { Edges::xy(0.0, k) } else { Edges::xy(k, 0.0) }).clip_bleed(96.0, 96.0);
        }
        ui.add(node, |ui| f(ui, &self))
    }

    /// The caller decides the height, so pages fill it.
    fn fills(&self) -> bool {
        self.style.t.flex_grow > 0.0 || !self.style.t.size.height.is_auto()
    }

    fn page<R>(&self, ui: &mut Ui, id: Id, offset: f32, opacity: f32, leaving: bool, f: impl FnOnce(&mut Ui) -> R) -> R {
        let mut style = Style::column().gap(10.0 * row_scale(ui));
        style = if self.fills() { style.grow(1.0) } else { style.shrink(0.0) };
        if leaving {
            let bottom = self.fills().then_some(0.0);
            style = style.absolute(Some(0.0), Some(0.0), Some(0.0), bottom);
        }
        let offset = if self.vertical { vec2(0.0, offset) } else { vec2(offset, 0.0) };
        ui.add(Node::new(id, style).offset(offset).opacity(opacity).inert(leaving), |ui| ui.with_scope(id, f))
    }
}

fn page_id<K: Hash>(id: Id, key: &K) -> Id {
    id.with(("page", Id::new(key)))
}

// --- Bottom bar --------------------------------------------------------------

/// A floating bar of glass with the main places of an app. The highlight is a drop of
/// clear glass: press the bar to lift it, drag it across the icons, which it magnifies,
/// and let go to choose.
///
/// ```no_run
/// # use synex_ui::prelude::*;
/// # fn demo(ui: &mut Ui, place: &mut usize) {
/// BottomBar::new([(icons::HOME, "Home"), (icons::SEARCH, "Search"), (icons::USER, "Me")])
///     .floating()
///     .show(ui, place);
/// # }
/// ```
pub struct BottomBar {
    items: Vec<TabItem>,
    compact: bool,
    floating: bool,
    label: Arc<str>,
    id: Option<Id>,
    style: Style,
}
styled!(BottomBar);

const BAR_HEIGHT: f32 = 62.0;
const BAR_PAD: f32 = 5.0;
const BAR_COMPACT: f32 = 54.0;

#[derive(Clone, Copy, Default)]
struct BarState {
    held: bool,
    /// Middle of the drop in the last frame, for its speed.
    center: f32,
    key: Option<Id>,
    /// Width asked for in the last frame, and the width there is if that was too much.
    asked: f32,
    room: Option<f32>,
    /// The width there was, if the program has asked for a part of the room.
    whole: f32,
}

impl BottomBar {
    /// One place for each item; give them short labels and an icon.
    pub fn new<T: Into<TabItem>>(items: impl IntoIterator<Item = T>) -> Self {
        BottomBar { items: items.into_iter().map(Into::into).collect(), compact: false, floating: false, label: "Navigation".into(), id: None, style: Style::row() }
    }
    /// What screen readers call the bar.
    pub fn label(mut self, text: impl Into<Arc<str>>) -> Self {
        self.label = text.into();
        self
    }
    /// Shrink to the current item, for example while the page is being scrolled. A
    /// click on the small bar is reported as `clicked`, so you can open it again.
    pub fn compact(mut self, on: bool) -> Self {
        self.compact = on;
        self
    }
    /// Float at the bottom of the window, above the page and below all other overlays.
    pub fn floating(mut self) -> Self {
        self.floating = true;
        self
    }
    /// Use this id instead of one made from the place in the code, for example to keep the
    /// state when the widget moves.
    pub fn id(mut self, id: Id) -> Self {
        self.id = Some(id);
        self
    }

    /// Draw the bar. `changed` is set when the user went to another place.
    pub fn show(mut self, ui: &mut Ui, selected: &mut usize) -> Response {
        crate::widgets::dressed!(self, ui, show(selected));
        let id = self.id.unwrap_or_else(|| ui.make_id("bottom-bar"));
        if !self.floating {
            return self.build(ui, id, selected);
        }
        let layer = Style::column().align(Align::Center).justify(Justify::End).padding((16.0, 16.0, 16.0, 18.0));
        ui.add(Node::new(id.with("layer"), layer).overlay(Placement::Fill).priority(-10), |ui| self.build(ui, id, selected))
    }

    fn build(self, ui: &mut Ui, id: Id, selected: &mut usize) -> Response {
        let (t, k) = (ui.theme(), row_scale(ui));
        let (bar_height, bar_compact, pad) = (BAR_HEIGHT * k, BAR_COMPACT * k, BAR_PAD * k);
        let n = self.items.len();
        let bar = id.with("bar");
        let mut r = ui.interact(bar, if n > 0 { Sense::CLICK | Sense::DRAG_SIDEWAYS } else { Sense::NONE });
        let font = TextStyle::new(10.5 * k, 550);
        let widest = self.items.iter().take(24).map(|i| text_width(ui, &i.label, &font)).fold(0.0, f32::max);
        let natural = (widest + 26.0 * k).clamp(66.0 * k, 104.0 * k) * n as f32 + pad * 2.0;

        // 1 while shrunk to the current item.
        let q = if n > 0 { ui.animate_bool(id.with("compact"), self.compact, Spring::new(0.42, 0.80)) } else { 0.0 };
        let mut s: BarState = ui.state(id);
        let got = ui.rect_of(id).map_or(0.0, |r| r.w);
        // The places share a width that the program has given. If it is a part of the room, the last
        // frame tells how much that is.
        let given = self.style.t.size.width;
        let part = !given.is_auto() && given.into_option().is_none();
        let words = natural;
        let natural = given.into_option().or((part && got > 0.0).then_some(got)).map_or(natural, |w| w.max(bar_compact));
        if part && (got - s.whole).abs() > 0.5 {
            s.whole = got;
            ui.request_repaint();
        }
        if got > 0.0 && got + 0.5 < s.asked {
            s.room = Some(got);
        } else if q <= 0.0 {
            s.room = None;
        }
        s.asked = lerp(natural, bar_compact, q).max(1.0);
        let full = natural.min(s.room.unwrap_or(natural).max(bar_compact));
        let cell = (full - pad * 2.0) / n.max(1) as f32;
        let small = bar_compact - pad * 2.0;
        let sel = (*selected < n).then_some(*selected);
        let keep = sel.unwrap_or(0);
        let side = (cell * (1.0 - q)).max(0.0);
        let own = lerp(cell, small, q).max(20.0 * k);
        let (w, h) = (side * n.saturating_sub(1) as f32 + if n > 0 { own } else { 0.0 } + pad * 2.0, lerp(bar_height, bar_compact, q));
        let at = |i: usize| match i {
            _ if i <= keep => (pad + i as f32 * side, if i == keep { own } else { side }),
            _ => (pad + (i - 1) as f32 * side + own, side),
        };

        // --- Input ---
        let over = r.pointer.map(|p| p.x - r.rect.x);
        let by_pointer = r.press_started || s.held;
        s.held = r.pressed && by_pointer && !self.compact && n > 0;
        let mut go = None;
        if by_pointer && (r.clicked || r.drag_stopped) && !self.compact && n > 0 {
            go = over.map(|x| (((x - pad) / cell).floor().max(0.0) as usize).min(n - 1));
        }
        if r.focused && n > 0 && !self.compact {
            for (key, to) in [(Key::Left, keep.saturating_sub(1)), (Key::Right, (keep + 1).min(n - 1)), (Key::Home, 0), (Key::End, n - 1)] {
                if ui.consume_key(Modifiers::NONE, key) {
                    go = Some(to);
                }
            }
        }
        let go = go.filter(|i| self.items[*i].enabled);
        if let Some(i) = go.filter(|i| *i != *selected) {
            *selected = i;
            r.changed = true;
            ui.request_repaint();
        }
        if r.hovered {
            ui.set_cursor(CursorIcon::Pointer);
        }
        let sel = go.or(sel);
        ui.describe(bar, Semantics::new(Role::Group, &*self.label).active(sel.map(|i| id.with(("item", i)))));

        // --- The drop ---
        let lift = ui.animate_bool(id.with("lift"), s.held, Spring::new(0.30, 0.66));
        let (key, x0, x1) = match (over, sel) {
            (Some(x), _) if s.held => {
                let half = cell * 0.5;
                let c = x.clamp(pad + half, (w - pad - half).max(pad + half));
                (Some(id.with("pointer")), c - half, c + half)
            }
            (_, Some(i)) => {
                let (x, w) = at(i);
                (Some(id.with(("item", i))), x, x + w)
            }
            _ => (None, 0.0, 0.0),
        };
        let shown = ui.animate_bool(id.with("shown"), key.is_some(), Spring::SMOOTH).clamp(0.0, 1.0);
        let (lo, hi) = match key {
            Some(k) => liquid_span(ui, id.with("drop"), k, x0, x1),
            None => (s.center - cell * 0.5, s.center + cell * 0.5),
        };
        let center = (lo + hi) * 0.5;
        // It gets longer and thinner the faster it is dragged, and wobbles when it stops.
        let speed = if s.key == key && key.is_some() && ui.dt() > 0.0 { (center - s.center).abs() / ui.dt() } else { 0.0 };
        let stretch = ui.animate(id.with("stretch"), if s.held { (speed / (3200.0 * k)).min(0.26) } else { 0.0 }, Spring::new(0.28, 0.55));
        (s.center, s.key) = (center, key);
        ui.set_state(id, s);

        let lift01 = lift.clamp(0.0, 1.0);
        // Lifted it reaches over the bar, whose edge has to stay hidden in the bent rim.
        let clear = Glass { blur: 0.0, refraction: 18.0 * k, bezel: 15.0 * k, dispersion: 0.7, brightness: 0.03, ..Glass::CLEAR };
        let rest = Glass { blur: 0.0, refraction: 8.0 * k, bezel: 10.0 * k, dispersion: 0.2, tint: t.fill_hover, brightness: 0.0, legibility: 0.0, shadow: 0.10, shadow_blur: 8.0, shadow_y: 2.0, ..t.glass_control };
        let drop = if rest.is_fill() { rest.see_through() } else { rest.lerp(&clear, lift01) };
        let hover = ui.animate_bool(id.with("hover"), r.hovered, Spring::SMOOTH).clamp(0.0, 1.0);
        let touch = r.pointer.map(|p| (p, 0.22 * hover));

        let mut style = self.style.clone().height(h).min_height(h).min_width(0.0);
        if !part {
            style = style.width(s.asked);
        }
        if style.t.max_size.width.is_auto() {
            style = style.max_width(Len::FULL);
        }
        let glass = Node::new(bar, Style::row().size(w, h).shrink(0.0)).glass(t.glass_panel, Radii::PILL, GlassState { amount: 1.0, touch });
        ui.add(Node::new(id, style.justify(Justify::Center)), |ui| {
            let put = |ui: &mut Ui| {
                ui.add(glass, |ui| {
                    for (i, item) in self.items.iter().enumerate() {
                        let (x, w) = at(i);
                        let alone = if i == keep { 1.0 } else { smooth(0.55, 0.0, q) };
                        if alone <= 0.0 || w < 1.0 {
                            continue;
                        }
                        let iid = id.with(("item", i));
                        let mut sem = Semantics::new(Role::Tab, &*item.label).toggled(sel == Some(i));
                        if let Some(b) = item.badge.as_ref().filter(|b| !b.is_empty()) {
                            sem = sem.value(&**b);
                        }
                        sem.enabled = item.enabled;
                        ui.describe(iid, sem);
                        let cover = coverage(lo, hi, x, x + w) * shown;
                        let near = (1.0 - ((x + w * 0.5 - center).abs() / cell.max(1.0))).clamp(0.0, 1.0);
                        let scale = 1.0 + 0.24 * lift.max(0.0) * smooth(0.0, 1.0, near);
                        // On dark glass a small label is hard to read in the accent, so there only the icon has it.
                        let (near_it, accent) = (smooth(0.3, 0.9, cover), t.ink(t.focus));
                        let color = t.text.fade(0.82).lerp(accent, near_it);
                        let label_color = t.text.fade(0.82).lerp(accent.lerp(t.text, 0.2 + 0.8 * t.dark), near_it);
                        let (icon, label, font, badge) = (item.icon, item.label.clone(), font.clone(), item.badge.clone());
                        let badge_w = badge.as_ref().map_or(0.0, |b| badge_width(ui, b));
                        let red = t.danger;
                        let text = smooth(0.6, 0.0, q);
                        let style = Style::row().size(w, h - pad * 2.0).absolute(Some(x), Some(pad), None, None);
                        let node = Node::new(iid, style).scale(scale).opacity(alone * if item.enabled { 1.0 } else { 0.4 });
                        ui.leaf(node.paint(move |p, r| {
                            let c = r.center();
                            let up = if icon.is_some() { 8.0 * k * text } else { 0.0 };
                            if let Some(i) = icon {
                                p.icon(i, Rect::from_center_size(c - vec2(0.0, up), Vec2::splat(22.0 * k)), color);
                            }
                            if text > 0.0 {
                                let y = if icon.is_some() { 14.0 * k } else { 0.0 };
                                let line = rect(r.x + 3.0 * k, c.y + y - 8.0 * k, r.w - 6.0 * k, 16.0 * k);
                                p.text_centered(&crate::text::TextSpec::new(label, font), line, label_color.fade(text));
                            }
                            if let Some(b) = badge {
                                // Inside the drop, whose rim would bend it.
                                let y = c.y - up - 6.5 * k;
                                let x = if b.is_empty() { c.x + 9.0 * k } else { c.x + 5.0 * k };
                                let at = Rect::from_center_size(rect(x, y - 9.0 * k, badge_w * k, 18.0 * k).center(), vec2(badge_w, 18.0));
                                p.with_scale(at.center(), 0.86 * k, |p| paint_badge(p, at, &b, red, red.on_color()));
                            }
                        }));
                    }
                    if shown > 0.0 {
                        let (ring, focus) = (r.focus_visible, t.focus);
                        let thin = squash(hi - lo, if s.held { cell } else { own });
                        let size = vec2((hi - lo) * (1.0 + 0.7 * stretch) + 12.0 * k * lift, (h - pad * 2.0) * thin * (1.0 - 0.5 * stretch) + 18.0 * k * lift);
                        let c = vec2(center, h * 0.5);
                        let style = Style::row().size(size.x, size.y).absolute(Some(c.x - size.x * 0.5), Some(c.y - size.y * 0.5), None, None);
                        ui.leaf(Node::new(id.with("drop"), style).raised().paint(move |p, r| {
                            // The small bar is a drop itself.
                            p.glass(r, Radii::PILL, &drop, GlassState { amount: shown * smooth(1.0, 0.4, q), touch: None });
                            if ring {
                                focus_ring(p, r, Radii::PILL, focus);
                            }
                        }));
                    }
                })
            };
            if part {
                // A parent that is as wide as what is in it has to learn how wide the bar wants to be,
                // and not how wide it was in the last frame.
                ui.leaf(Node::new(id.with("words"), Style::row().size(words, 0.0).min_width(0.0)));
                let all = Style::row().absolute(Some(0.0), Some(0.0), Some(0.0), Some(0.0)).justify(Justify::Center);
                ui.add(Node::new(id.with("place"), all), put);
            } else {
                put(ui);
            }
        });
        r
    }
}

impl Ui {
    /// A row of tabs with a glass drop on the current one.
    pub fn tabs<T: Into<TabItem>>(&mut self, items: impl IntoIterator<Item = T>, selected: &mut usize) -> Response {
        Tabs::new(items).show(self, selected).response
    }
    /// Slide the content in when `key` changes, in the direction of travel. See
    /// [`TabView`].
    pub fn page_transition<K, R>(&mut self, key: K, f: impl FnOnce(&mut Ui) -> R) -> R
    where
        K: PartialOrd + Hash + Clone + 'static,
    {
        TabView::new().show(self, key, f)
    }
}
