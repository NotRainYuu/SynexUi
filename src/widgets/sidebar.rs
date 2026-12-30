//! A floating column of glass with the places of an app.

use super::button::{PressMotion, focus_ring, tinted_glass};
use super::list::row_scale;
use super::nav::{badge_width, coverage, liquid_span, nav_font, paint_badge, paint_line, smooth, squash};
use super::overlay::Tooltip;
use super::scroll::ScrollArea;
use super::styled;
use crate::anim::Spring;
use crate::color::Color;
use crate::geom::{Radii, Rect, Vec2, lerp, rect, vec2};
use crate::icons::{self, Icon};
use crate::id::Id;
use crate::input::{CursorIcon, Key, Modifiers};
use crate::paint::GlassState;
use crate::style::{Align, Justify, Len, Style};
use crate::text::{TextSpec, TextStyle};
use crate::theme::Glass;
use crate::ui::{Node, Response, Role, Semantics, Sense, Side, Ui};
use std::borrow::Cow;
use std::hash::Hash;
use std::sync::Arc;

type Slot<'a> = Box<dyn FnOnce(&mut Ui, f32) + 'a>;

enum Fold<'a> {
    Fixed(bool),
    Toggle(&'a mut bool),
}

/// A floating glass column with the places of an app, in groups, with badges and
/// nested items. A tinted drop glides to the current one. It can collapse to a narrow
/// rail of icons and be resized by its edge.
///
/// ```no_run
/// # use synex_ui::prelude::*;
/// # fn demo(ui: &mut Ui, place: &mut usize, collapsed: &mut bool) {
/// Sidebar::new().collapsible(collapsed).resizable(200.0, 340.0).show(ui, place, |s| {
///     s.item(icons::HOME, "Home");
///     s.item(icons::MAIL, "Inbox").badge("3");
///     s.group("Library");
///     s.item(icons::FOLDER, "Projects");
///     s.nested(|s| {
///         s.item(icons::FILE, "SynexUI");
///     });
/// });
///
/// // Any key that can be compared works as well:
/// # let mut open = "inbox";
/// Sidebar::new().show(ui, &mut open, |s| {
///     s.entry("inbox", icons::MAIL, "Inbox");
///     s.entry("sent", icons::SEND, "Sent");
/// });
/// # }
/// ```
pub struct Sidebar<'a> {
    width: Option<f32>,
    range: Option<(f32, f32)>,
    fold: Fold<'a>,
    header: Option<Slot<'a>>,
    footer: Option<Slot<'a>>,
    glass: Option<Glass>,
    id: Option<Id>,
    style: Style,
}
styled!(Sidebar<'_>);

/// One place in a [`Sidebar`], or the title of a group. You get it from
/// [`SidebarList::item`] to add details.
pub struct SidebarItem<'l, K> {
    /// Titles have none.
    key: Option<K>,
    label: Cow<'l, str>,
    icon: Option<Icon>,
    badge: Option<Cow<'l, str>>,
    color: Option<Color>,
    enabled: bool,
    open: bool,
    has_children: bool,
    depth: u8,
    parent: Option<usize>,
}

impl<'l, K> SidebarItem<'l, K> {
    /// A small counter at the end; an empty text shows a dot.
    pub fn badge(&mut self, b: impl Into<Cow<'l, str>>) -> &mut Self {
        self.badge = Some(b.into());
        self
    }
    /// Colour of the icon.
    pub fn color(&mut self, c: Color) -> &mut Self {
        self.color = Some(c);
        self
    }
    /// A disabled item is faint and cannot be chosen.
    pub fn enabled(&mut self, on: bool) -> &mut Self {
        self.enabled = on;
        self
    }
    /// Whether nested items are visible before the user folds or unfolds them. They
    /// are by default.
    pub fn expanded(&mut self, on: bool) -> &mut Self {
        self.open = on;
        self
    }
}

/// Collects the content of a [`Sidebar`].
pub struct SidebarList<'l, K> {
    entries: Vec<SidebarItem<'l, K>>,
    depth: u8,
    parent: Option<usize>,
    next: usize,
}

impl<'l, K> SidebarList<'l, K> {
    fn push(&mut self, key: Option<K>, icon: Option<Icon>, label: Cow<'l, str>) -> &mut SidebarItem<'l, K> {
        let i = self.entries.len();
        let title = key.is_none();
        self.entries.push(SidebarItem {
            key,
            label,
            icon,
            badge: None,
            color: None,
            enabled: true,
            open: true,
            has_children: false,
            depth: if title { 0 } else { self.depth },
            parent: if title { None } else { self.parent },
        });
        &mut self.entries[i]
    }
    /// The title of the items that follow. An empty one only leaves a gap.
    pub fn group(&mut self, title: impl Into<Cow<'l, str>>) {
        self.push(None, None, title.into());
    }
    /// A place that is known by `key`.
    pub fn entry(&mut self, key: K, icon: impl Into<Option<Icon>>, label: impl Into<Cow<'l, str>>) -> &mut SidebarItem<'l, K> {
        self.push(Some(key), icon.into(), label.into())
    }
    /// Items that belong to the one before and can be folded away.
    pub fn nested(&mut self, f: impl FnOnce(&mut Self)) {
        let before = (self.depth, self.parent);
        let owner = self.entries.iter().rposition(|e| e.key.is_some() && e.depth <= self.depth);
        if let Some(i) = owner {
            (self.depth, self.parent) = (self.depth.saturating_add(1), Some(i));
        }
        let count = self.entries.len();
        f(self);
        if let Some(i) = owner {
            self.entries[i].has_children |= self.entries.len() > count;
        }
        (self.depth, self.parent) = before;
    }
}

impl<'l> SidebarList<'l, usize> {
    /// A place known by its number: the first item is 0, the next one 1 and so on,
    /// nested items included.
    pub fn item(&mut self, icon: Icon, label: impl Into<Cow<'l, str>>) -> &mut SidebarItem<'l, usize> {
        let key = self.next;
        self.next += 1;
        self.push(Some(key), Some(icon), label.into())
    }
}

const ROW: f32 = 36.0;
const ROW_GAP: f32 = 2.0;
/// Distance of the rows from the edge.
const PAD: f32 = 10.0;
/// Width when only icons are left. Icons stay where they are while it collapses.
const RAIL: f32 = 64.0;

impl Default for Sidebar<'_> {
    fn default() -> Self {
        Sidebar::new()
    }
}

impl<'a> Sidebar<'a> {
    /// A column of 240 px that cannot be resized or collapsed. In a
    /// [scaled](crate::theme::Theme::scaled) theme it is wider or narrower, with all in it.
    pub fn new() -> Self {
        Sidebar {
            width: None,
            range: None,
            fold: Fold::Fixed(false),
            header: None,
            footer: None,
            glass: None,
            id: None,
            style: Style::column().align_self(Align::Stretch),
        }
    }
    /// Width when it is not collapsed.
    pub fn width(mut self, w: f32) -> Self {
        self.width = w.is_finite().then_some(w);
        self
    }
    /// Let the user drag its edge. A double click on the edge restores the width.
    pub fn resizable(mut self, min: f32, max: f32) -> Self {
        self.range = Some((min, max));
        self
    }
    /// Show only the icons.
    pub fn collapsed(mut self, on: bool) -> Self {
        self.fold = Fold::Fixed(on);
        self
    }
    /// Add a button that collapses it to a rail. Dragging the edge far enough does the
    /// same.
    pub fn collapsible(mut self, collapsed: &'a mut bool) -> Self {
        self.fold = Fold::Toggle(collapsed);
        self
    }
    /// Something above the list, such as the name of the app. The number goes from 1
    /// (wide) to 0 (collapsed); use it to fade what does not fit the rail.
    pub fn header(mut self, f: impl FnOnce(&mut Ui, f32) + 'a) -> Self {
        self.header = Some(Box::new(f));
        self
    }
    /// Something below the list, such as the account. See [`Sidebar::header`].
    pub fn footer(mut self, f: impl FnOnce(&mut Ui, f32) + 'a) -> Self {
        self.footer = Some(Box::new(f));
        self
    }
    /// Another kind of glass than that of panels.
    pub fn glass(mut self, g: Glass) -> Self {
        self.glass = Some(g);
        self
    }
    /// Use this id instead of one made from the place in the code, for example to keep the
    /// state when the widget moves.
    pub fn id(mut self, id: Id) -> Self {
        self.id = Some(id);
        self
    }

    /// Returns `changed` when the user went to another place.
    pub fn show<'l, K>(mut self, ui: &mut Ui, selected: &mut K, f: impl FnOnce(&mut SidebarList<'l, K>)) -> Response
    where
        K: PartialEq + Clone + Hash,
    {
        crate::widgets::dressed!(self, ui, show(selected, f));
        let id = self.id.unwrap_or_else(|| ui.make_id("sidebar"));
        let t = ui.theme();
        let mut resp = ui.interact(id, Sense::HOVER);
        let mut list = SidebarList { entries: Vec::new(), depth: 0, parent: None, next: 0 };
        f(&mut list);

        // --- Width ---
        let scale = row_scale(ui);
        let (row, pad, rail) = (ROW * scale, PAD * scale, RAIL * scale);
        let own = self.width.map_or(240.0 * scale, |w| w.max(rail));
        self.range = self.range.map(|(min, max)| {
            let min = if min.is_finite() { min.max(rail) } else { rail };
            (min, if max.is_finite() { max.max(min) } else { min })
        });
        let kept = id.with("width");
        let mut wide = ui.state::<Option<f32>>(kept).unwrap_or(own);
        if let Some((min, max)) = self.range {
            wide = wide.clamp(min, max);
        }
        let edge = id.with("edge");
        let (mut edge_on, mut ring) = (0.0, false);
        if let Some((min, max)) = self.range {
            let e = ui.interact(edge, Sense::CLICK | Sense::DRAG);
            ui.describe(edge, Semantics::new(Role::Slider, "Sidebar width").value(format!("{wide:.0}")));
            if e.hovered || e.pressed {
                ui.set_cursor(CursorIcon::ResizeH);
            }
            let mut to = None;
            if e.dragged
                && let Some(p) = e.pointer
            {
                to = Some(p.x - resp.rect.x + 4.0 * scale);
            }
            if e.focused {
                for (key, d) in [(Key::Left, -16.0), (Key::Right, 16.0)] {
                    if ui.consume_key(Modifiers::NONE, key) {
                        to = Some((wide + d).clamp(min, max));
                    }
                }
            }
            if e.double_clicked {
                to = Some(own.clamp(min, max));
            }
            if let Some(w) = to {
                if let Fold::Toggle(c) = &mut self.fold {
                    **c = w < min.min((min + rail) * 0.5 + 20.0 * scale);
                }
                wide = w.clamp(min, max);
                ui.set_state(kept, Some(wide));
            }
            edge_on = ui.animate_bool(edge.with("on"), e.hovered || e.pressed, Spring::SMOOTH).clamp(0.0, 1.0);
            ring = e.focus_visible;
        }
        if let Fold::Toggle(c) = &mut self.fold {
            let b = id.with("toggle");
            if ui.interact(b, Sense::CLICK).clicked {
                **c = !**c;
            }
        }
        let collapsed = match &self.fold {
            Fold::Fixed(c) => *c,
            Fold::Toggle(c) => **c,
        };
        // 1 is wide, 0 is the rail, with a little overshoot.
        let k = ui.animate_bool(id.with("open"), !collapsed, Spring::new(0.40, 0.80));
        let open = k.clamp(0.0, 1.0);
        let width = lerp(rail, wide, k).max(rail - 6.0 * scale);

        // --- Draw ---
        let radius = t.radius_xl;
        let glass = self.glass.unwrap_or(t.glass_panel);
        let style = self.style.clone().width(width).shrink(0.0).padding((0.0, pad));
        let node = Node::new(id, style).glass(glass, radius, GlassState::default()).clip(radius);
        let inner = wide - pad * 2.0;
        let toggle = matches!(self.fold, Fold::Toggle(_));
        let (header, footer) = (self.header.take(), self.footer.take());
        ui.add(node, |ui| {
            if header.is_some() || toggle {
                let style = Style::row().min_height(row).margin((0.0, 0.0, 0.0, 8.0 * scale)).shrink(0.0);
                ui.add(Node::new(id.with("header"), style), |ui| {
                    // In the rail there is only room for the button.
                    let seen = if toggle { smooth(0.2, 0.9, open) } else { 1.0 };
                    slot(ui, id.with("header-slot"), inner - if toggle { row } else { 0.0 }, seen, open, header);
                    if toggle {
                        let x = pad + lerp((rail - pad * 2.0 - row) * 0.5, width - pad * 2.0 - row, k);
                        fold_button(ui, id.with("toggle"), x, collapsed);
                    }
                });
            }
            resp.changed = rows(ui, id, &list.entries, selected, Shape { collapsed, open, width, wide, radius, scale });
            if footer.is_some() {
                ui.add(Node::new(id.with("footer"), Style::row().margin((0.0, 8.0 * scale, 0.0, 0.0)).shrink(0.0)), |ui| {
                    slot(ui, id.with("footer-slot"), inner, 1.0, open, footer);
                });
            }
            if self.range.is_some() {
                let c = t.text.fade(0.5 * edge_on);
                let focus = t.focus;
                let style = Style::row().width(8.0 * scale).absolute(None, Some(0.0), Some(0.0), Some(0.0));
                ui.leaf(Node::new(edge, style).raised().paint(move |p, r| {
                    let h = (34.0 + 10.0 * edge_on) * scale;
                    let bar = Rect::from_center_size(vec2(r.right() - 4.5 * scale, r.center().y), vec2(3.0 * scale, h));
                    p.rect(bar, Radii::PILL, c);
                    if ring {
                        p.rect(bar, Radii::PILL, focus);
                    }
                }));
            }
        });
        resp
    }
}

/// The caller's part above or below the list. It keeps its full width while the column
/// narrows, so that nothing wraps on the way.
fn slot(ui: &mut Ui, id: Id, width: f32, seen: f32, open: f32, f: Option<Slot<'_>>) {
    let k = row_scale(ui);
    let style = Style::row().width(width.max(1.0)).margin((PAD * k, 0.0)).padding((8.0 * k, 0.0)).shrink(0.0).gap(10.0 * k).min_height(ROW * k);
    ui.add(Node::new(id, style).opacity(seen).inert(seen < 0.05), |ui| {
        if let Some(f) = f {
            ui.with_scope(id, |ui| f(ui, open));
        }
    });
}

fn fold_button(ui: &mut Ui, id: Id, x: f32, collapsed: bool) {
    let (t, k) = (ui.theme(), row_scale(ui));
    // Clicks were handled before the width was decided.
    let r = ui.interact(id, Sense::HOVER);
    let label = if collapsed { "Expand sidebar" } else { "Collapse sidebar" };
    ui.describe(id, Semantics::new(Role::Button, label).expanded(!collapsed));
    if r.hovered {
        ui.set_cursor(CursorIcon::Pointer);
    }
    let m = PressMotion::new(ui, &r);
    let (fill, c, focus, ring) = (t.fill_hover.fade(m.hover), t.text_secondary.lerp(t.text, m.hover), t.focus, r.focus_visible);
    let style = Style::row().size(ROW * k, ROW * k).absolute(Some(x), Some(0.0), None, None);
    ui.leaf(Node::new(id, style).scale(m.scale).paint(move |p, r| {
        p.rect(r, Radii::PILL, fill);
        p.icon(icons::SIDEBAR, r.centered_square(18.0 * k), c);
        if ring {
            focus_ring(p, r.expand(-3.0), Radii::PILL, focus);
        }
    }));
}

#[derive(Clone, Copy)]
struct Shape {
    collapsed: bool,
    /// 1 wide, 0 rail.
    open: f32,
    width: f32,
    wide: f32,
    radius: f32,
    /// How large everything is compared to the design.
    scale: f32,
}

fn rows<K: PartialEq + Clone + Hash>(ui: &mut Ui, id: Id, items: &[SidebarItem<'_, K>], selected: &mut K, shape: Shape) -> bool {
    let t = ui.theme();
    let n = items.len();
    let row_id = |i: usize| match &items[i].key {
        Some(k) => id.with(("item", Id::new(k))),
        None => id.with(("title", i)),
    };
    let area = id.with("area");
    let Shape { collapsed, open, scale, .. } = shape;
    let (row_h, pad, gap) = (ROW * scale, PAD * scale, ROW_GAP * scale);

    // --- Folding ---
    let is_open = |ui: &mut Ui, i: usize| ui.state::<Option<bool>>(row_id(i).with("expanded")).unwrap_or(items[i].open);
    let set_open = |ui: &mut Ui, i: usize, on: bool| ui.set_state(row_id(i).with("expanded"), Some(on));
    for i in (0..n).filter(|i| items[*i].has_children) {
        let chevron = row_id(i).with("chevron");
        if ui.interact(chevron, Sense::TAP).clicked {
            let on = is_open(ui, i);
            set_open(ui, i, !on);
        }
    }
    // Where everything goes, and which items the user can reach.
    let mut chosen = items.iter().position(|e| e.key.as_ref() == Some(&*selected));
    let mut reach = vec![true; n];
    let mut shown = vec![1.0f32; n];
    let mut unfold = vec![1.0f32; n];
    let mut top = vec![0.0f32; n];
    let mut y = 0.0;
    for (i, e) in items.iter().enumerate() {
        if let Some(p) = e.parent {
            reach[i] = reach[p] && !collapsed && is_open(ui, p);
            shown[i] = shown[p] * unfold[p] * open;
        }
        if e.has_children {
            let on = is_open(ui, i);
            unfold[i] = ui.animate_bool(row_id(i).with("unfold"), on, Spring::new(0.32, 0.92)).clamp(0.0, 1.0);
        }
        top[i] = y;
        y += if e.key.is_some() {
            (row_h + gap) * shown[i]
        } else if i == 0 {
            lerp(0.0, if e.label.is_empty() { 0.0 } else { 24.0 }, open) * scale
        } else {
            lerp(13.0, if e.label.is_empty() { 14.0 } else { 34.0 }, open) * scale
        };
    }
    let height = (y - gap).max(0.0);
    // A hidden item is represented by the closest visible one around it.
    let stand_in = |mut i: usize| {
        while !reach[i]
            && let Some(p) = items[i].parent
        {
            i = p;
        }
        i
    };

    // --- Keyboard ---
    let first_item = (0..n).find(|i| items[*i].key.is_some());
    let anchor = chosen.map(stand_in).or(first_item);
    let mut changed = false;
    if let Some(a) = anchor.filter(|a| ui.has_focus(row_id(*a))) {
        let ok = |i: &usize| items[*i].key.is_some() && items[*i].enabled && reach[*i];
        let mut to = None;
        for (key, next) in [
            (Key::Up, (0..a).rev().find(ok)),
            (Key::Down, (a + 1..n).find(ok)),
            (Key::Home, (0..n).find(ok)),
            (Key::End, (0..n).rev().find(ok)),
        ] {
            if ui.consume_key(Modifiers::NONE, key) {
                to = next;
            }
        }
        if !collapsed && items[a].has_children && unfold[a] < 0.5 && ui.consume_key(Modifiers::NONE, Key::Right) {
            set_open(ui, a, true);
        } else if ui.consume_key(Modifiers::NONE, Key::Left) {
            if items[a].has_children && unfold[a] > 0.5 && !collapsed {
                set_open(ui, a, false);
            } else {
                to = items[a].parent;
            }
        }
        if let Some(i) = to {
            ui.focus(row_id(i));
            chosen = Some(i);
        }
    }

    // --- What is visible ---
    let view = ui.rect_of(area).map_or(0.0, |r| r.h);
    let offset = ui.scroll_offset(area).y;
    let (from, to) = if view > 0.0 { (offset - 40.0, offset + view + 40.0) } else { (0.0, 1600.0) };
    let begin = top.partition_point(|y| *y < from).saturating_sub(1);
    let mut visible: Vec<usize> = (begin..n).take_while(|i| top[*i] < to).filter(|i| shown[*i] > 0.01).collect();
    if let Some(i) = chosen.map(stand_in).filter(|i| !visible.contains(i)) {
        visible.push(i);
    }

    let mut responses = Vec::with_capacity(visible.len());
    for &i in &visible {
        let e = &items[i];
        if e.key.is_none() {
            continue;
        }
        let rid = row_id(i);
        let current = chosen.map(stand_in).or(first_item) == Some(i);
        let r = ui.disabled(!e.enabled, |ui| ui.interact(rid, if current { Sense::CLICK } else { Sense::TAP }));
        if r.clicked {
            chosen = Some(i);
            ui.focus(rid);
        }
        if r.double_clicked && e.has_children {
            let on = is_open(ui, i);
            set_open(ui, i, !on);
        }
        responses.push((i, r));
    }
    if let Some(key) = chosen.and_then(|i| items[i].key.as_ref())
        && *key != *selected
    {
        *selected = key.clone();
        changed = true;
        ui.request_repaint();
    }

    // Follow a selection that is out of sight, whoever changed it.
    let lead = chosen.map(stand_in);
    if let Some(i) = lead.filter(|_| view > 0.0) {
        let seen = id.with("revealed");
        if ui.state::<Option<Id>>(seen) != Some(row_id(i)) {
            ui.set_state(seen, Some(row_id(i)));
            let (a, b) = (top[i] - 8.0, top[i] + row_h + 8.0);
            if a < offset || b > offset + view {
                ui.scroll_to(area, vec2(0.0, if a < offset { a } else { b - view }));
            }
        }
    }

    // --- Draw ---
    let radius = (shape.radius - pad).clamp(0.0, row_h * 0.5);
    let row_w = shape.width - pad * 2.0;
    let scroll = ScrollArea::vertical().id(area).content(|c| c.gap(0.0));
    scroll.show(ui, |ui| {
        ui.add(Node::new(id.with("rows"), Style::column().height(height).shrink(0.0)), |ui| {
            let mut span = None;
            if let Some(i) = lead {
                let (lo, hi) = liquid_span(ui, id.with("drop"), row_id(i), top[i], top[i] + row_h);
                span = Some((lo, hi));
                let g = tinted_glass(t.glass_control, t.accent);
                let thin = squash(hi - lo, row_h);
                let style = Style::row().size(row_w, hi - lo).absolute(Some(pad), Some(lo), None, None);
                let faint = if items[i].enabled { 1.0 } else { 0.5 };
                ui.leaf(Node::new(id.with("drop"), style).raised().paint(move |p, r| {
                    let r = Rect::from_center_size(r.center(), vec2(r.w * lerp(1.0, thin, 0.5), r.h));
                    p.glass(r, radius, &g, GlassState { amount: faint, touch: None });
                }));
            }
            for &i in visible.iter().filter(|i| items[**i].key.is_none()) {
                title(ui, row_id(i), &items[i].label, i == 0, top[i], row_w, open);
            }
            for (i, r) in &responses {
                let (i, e) = (*i, &items[*i]);
                let cover = span.map_or(0.0, |(lo, hi)| coverage(lo, hi, top[i], top[i] + row_h));
                let place = RowPlace {
                    y: top[i],
                    width: row_w,
                    wide: shape.wide - pad * 2.0,
                    shown: shown[i],
                    unfold: unfold[i],
                    open,
                    collapsed,
                    cover,
                    selected: chosen == Some(i),
                    radius,
                };
                row(ui, e, r, place);
            }
        });
    });
    changed
}

fn title(ui: &mut Ui, id: Id, label: &str, first: bool, y: f32, w: f32, open: f32) {
    let (t, k) = (ui.theme(), row_scale(ui));
    let h = if first { 24.0 } else { 34.0 } * k;
    if !label.is_empty() {
        ui.describe(id, Semantics::new(Role::Heading, label));
    }
    let text: Arc<str> = label.into();
    let (c, line, seen) = (t.text_secondary.fade(0.85), t.separator, smooth(0.35, 0.95, open));
    let style = Style::row().size(w, h).absolute(Some(PAD * k), Some(y), None, None);
    ui.leaf(Node::new(id, style).raised().paint(move |p, r| {
        paint_line(p, &text, TextStyle::new(11.5 * k, 600), rect(r.x + 12.0 * k, r.bottom() - 22.0 * k, r.w - 20.0 * k, 18.0 * k), c.fade(seen));
        // In the rail a line takes the place of the title.
        if !first || text.is_empty() {
            let y = r.y + lerp(5.5 * k, r.h * 0.5, open);
            p.rect(Rect::from_center_size(vec2(r.center().x, y), vec2(20.0 * k, 1.5)), Radii::PILL, line.fade(1.6 * (1.0 - open)));
        }
    }));
}

struct RowPlace {
    y: f32,
    width: f32,
    /// Width when the column is open, for laying out the text.
    wide: f32,
    shown: f32,
    unfold: f32,
    open: f32,
    collapsed: bool,
    cover: f32,
    selected: bool,
    radius: f32,
}

fn row<K>(ui: &mut Ui, e: &SidebarItem<'_, K>, r: &Response, at: RowPlace) {
    let (t, k) = (ui.theme(), row_scale(ui));
    let id = r.id;
    let label: Arc<str> = (&*e.label).into();
    let mut s = Semantics::new(if e.has_children || e.depth > 0 { Role::TreeItem } else { Role::ListItem }, &*label).toggled(at.selected);
    if e.has_children {
        s = s.expanded(at.unfold > 0.5 && !at.collapsed);
    }
    if let Some(b) = e.badge.as_ref().filter(|b| !b.is_empty()) {
        s = s.value(&**b);
    }
    s.enabled = e.enabled;
    ui.describe(id, s);
    let chevron = ui.interact(id.with("chevron"), Sense::NONE);
    if (r.hovered && !at.selected) || (e.has_children && chevron.hovered) {
        ui.set_cursor(CursorIcon::Pointer);
    }
    let m = PressMotion::new(ui, &Response { pressed: r.pressed && !chevron.pressed, ..*r });
    let on = t.accent.on_color();
    let ink = t.text.fade(0.90).lerp(t.text, m.hover).lerp(on, at.cover);
    let icon_c = e.color.unwrap_or(t.text_secondary.lerp(t.text, m.hover)).lerp(on, at.cover);
    let (fill, focus, ring) = (t.fill_hover.fade(m.hover * (1.0 - at.cover)), t.focus.lerp(on.fade(0.9), at.cover), r.focus_visible);
    let (icon, font, radius, open) = (e.icon, nav_font(ui), at.radius, at.open);
    let badge: Option<Arc<str>> = e.badge.as_ref().map(|b| (&**b).into());
    let badge_w = badge.as_ref().map_or(0.0, |b| badge_width(ui, b) * k);
    let (badge_bg, badge_fg) = (t.fill_pressed.lerp(on.fade(0.24), at.cover), t.text.lerp(on, at.cover));
    let dot = t.accent.lerp(on, at.cover);
    let x0 = (12.0 + e.depth.min(6) as f32 * 18.0 * open) * k;
    let fold = if e.has_children { 24.0 * k } else { 0.0 };
    // The text keeps the width it has in the open column and only fades.
    let text_w = at.wide - x0 - if icon.is_some() { 30.0 * k } else { 0.0 } - 12.0 * k - fold - if badge.is_some() { badge_w + 8.0 * k } else { 0.0 };
    let seen = smooth(0.25, 0.9, open);

    let style = Style::row().size(at.width, ROW * k).absolute(Some(PAD * k), Some(at.y), None, None);
    // Above the drop, which glides past below the text.
    let mut node = Node::new(id, style).raised().scale(m.scale).opacity(at.shown * at.shown * if e.enabled { 1.0 } else { 0.4 });
    if at.shown < 0.999 {
        // Items unfold from below the one they belong to.
        node = node.offset(vec2(0.0, -8.0 * k * (1.0 - at.shown))).inert(at.shown < 0.5);
    }
    let text = label.clone();
    let node = node.paint(move |p, r| {
        p.rect(r, radius, fill);
        let mut x = r.x + x0;
        let slot = rect(x, r.y, 20.0 * k, r.h);
        match icon {
            Some(i) => {
                p.icon(i, slot.centered_square(18.0 * k), icon_c);
                x += 30.0 * k;
            }
            None => {
                // The rail shows the first letter instead.
                let letter: String = text.chars().take(1).collect();
                p.text_centered(&TextSpec::new(letter, TextStyle::new(14.0 * k, 650)), slot, icon_c.fade(1.0 - seen));
            }
        }
        paint_line(p, &text, font, rect(x, r.y, text_w, r.h), ink.fade(seen));
        if let Some(b) = badge {
            let at = vec2(r.right() - 10.0 * k - fold - badge_w * 0.5, r.center().y);
            let badge = Rect::from_center_size(at, vec2(badge_w / k, r.h));
            p.with_opacity(seen, |p| p.with_scale(at, k, |p| paint_badge(p, badge, &b, badge_bg, badge_fg)));
            p.circle(slot.center() + vec2(9.0, -8.0) * k, 3.5 * k, dot.fade(1.0 - seen));
        }
        if ring {
            focus_ring(p, r.expand(-5.0), (radius - 5.0).max(0.0), focus);
        }
    });
    ui.add(node, |ui| {
        if e.has_children {
            let (turn, c) = (at.unfold, t.text_secondary.lerp(t.text, m.hover).lerp(on, at.cover).fade(seen));
            let style = Style::row().size(28.0 * k, ROW * k).absolute(None, Some(0.0), Some(2.0 * k), None);
            ui.leaf(Node::new(id.with("chevron"), style).inert(at.collapsed).paint(move |p, r| {
                p.icon_rotated(icons::CHEVRON_RIGHT, Rect::from_center_size(r.center(), Vec2::splat(14.0 * k)), c, turn * std::f32::consts::FRAC_PI_2);
            }));
        }
    });
    if at.collapsed || open < 0.5 {
        let calm = Response { hovered: r.hovered && at.collapsed, focus_visible: r.focus_visible && at.collapsed, ..*r };
        Tooltip::new(&calm).side(Side::Right).delay(0.2).text(ui, label);
    }
}

impl Ui {
    /// A row for the header or footer of a [`Sidebar`]: a mark of 28 px that stays in
    /// the rail, and two lines of text that fade away. `open` is what the slot was given. In a
    /// [scaled](crate::theme::Theme::scaled) theme the mark is larger or smaller.
    pub fn sidebar_card(&mut self, open: f32, title: impl Into<Arc<str>>, detail: impl Into<Arc<str>>, mark: impl FnOnce(&mut Ui)) {
        let (t, k) = (self.theme(), row_scale(self));
        let id = self.make_id("sidebar-card");
        let (title, detail) = (title.into(), detail.into());
        self.add(Node::new(id.with("mark"), Style::row().size(28.0 * k, 28.0 * k).justify(Justify::Center).shrink(0.0)), |ui| ui.with_scope(id, mark));
        let text = Node::new(id.with("text"), Style::column().grow(1.0)).opacity(smooth(0.2, 0.9, open));
        self.add(text, |ui| {
            ui.describe(id.with("title"), Semantics::new(Role::Label, &*title));
            let font = t.body_strong.clone().line_height(1.25);
            ui.text_node(id.with("title"), Style::row().width(Len::FULL), TextSpec::new(title, font).ellipsis(), t.text);
            if !detail.is_empty() {
                let font = t.caption.clone().size(11.5 * k).line_height(1.3);
                ui.text_node(id.with("detail"), Style::row().width(Len::FULL), TextSpec::new(detail, font).ellipsis(), t.text_secondary);
            }
        });
    }
}
