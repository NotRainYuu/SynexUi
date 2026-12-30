//! The dock, the speed dial and a toolbar whose buttons split off like drops.

use super::button::{PressMotion, focus_ring};
use super::list::row_scale;
use super::nav::{badge_width, paint_badge, smooth, text_width};
use super::overlay::Tooltip;
use super::styled;
use crate::anim::{Easing, Spring};
use crate::color::{Color, Fill};
use crate::geom::{Radii, Rect, Vec2, lerp, rect, vec2};
use crate::icons::{self, Icon};
use crate::id::Id;
use crate::image_data::{Fit, Image};
use crate::input::{CursorIcon, Key, Modifiers};
use crate::paint::{Blob, GlassState, Painter, Shadow};
use crate::style::{Align, Justify, Len, Style};
use crate::text::TextSpec;
use crate::theme::Glass;
use crate::ui::{Node, Placement, Response, Role, Semantics, Sense, Side, Ui};
use std::f32::consts::{FRAC_PI_4, PI};
use std::hash::Hash;
use std::sync::Arc;

// --- Dock --------------------------------------------------------------------

#[derive(Clone, Debug)]
enum Tile {
    Icon(Icon, Color),
    Picture(Image),
}

/// One app in a [`Dock`].
#[derive(Clone, Debug)]
pub struct DockItem {
    label: Arc<str>,
    tile: Tile,
    running: bool,
    launching: bool,
    badge: Option<Arc<str>>,
    key: Option<Id>,
}

impl DockItem {
    /// An icon on a tile of this colour: white, or dark on a light colour.
    pub fn new(icon: Icon, label: impl Into<Arc<str>>, color: Color) -> Self {
        DockItem { label: label.into(), tile: Tile::Icon(icon, color), running: false, launching: false, badge: None, key: None }
    }
    /// A picture cut to the shape of a tile.
    pub fn picture(image: Image, label: impl Into<Arc<str>>) -> Self {
        DockItem { tile: Tile::Picture(image), ..DockItem::new(icons::IMAGE, label, Color::BLACK) }
    }
    /// Show a dot below it.
    pub fn running(mut self, on: bool) -> Self {
        self.running = on;
        self
    }
    /// Keep jumping until this is off again. Without it an item that is not running
    /// jumps twice when it is clicked.
    pub fn launching(mut self, on: bool) -> Self {
        self.launching = on;
        self
    }
    /// A small red mark on the corner; an empty text is just a dot.
    pub fn badge(mut self, b: impl Into<Arc<str>>) -> Self {
        self.badge = Some(b.into());
        self
    }
    /// What identifies the item when the dock changes; its label by default.
    pub fn key(mut self, k: impl Hash) -> Self {
        self.key = Some(Id::new(k));
        self
    }
}

/// A glass shelf with tiles that swell under the pointer and push each other aside.
///
/// ```no_run
/// # use synex_ui::prelude::*;
/// # fn demo(ui: &mut Ui, mail_open: bool) {
/// Dock::new().floating().show(ui, |d| {
///     if d.item(icons::HOME, "Home", Color::hex(0x2F80ED)).clicked() {
///         // open it
///     }
///     d.add(DockItem::new(icons::MAIL, "Mail", Color::hex(0x34C759)).running(mail_open).badge("2"));
///     d.separator();
///     d.item(icons::TRASH, "Trash", Color::hex(0x8E8E93));
/// });
/// # }
/// ```
pub struct Dock {
    side: Side,
    /// Otherwise it follows the scale of the theme.
    size: Option<f32>,
    magnify: f32,
    floating: bool,
    id: Option<Id>,
    style: Style,
}
styled!(Dock);

enum DockEntry {
    Item(DockItem, Response),
    Separator,
}

/// Collects the content of a [`Dock`].
pub struct DockList<'u> {
    ui: &'u mut Ui,
    entries: Vec<DockEntry>,
}

impl DockList<'_> {
    /// An icon on a tile of this colour: white, or dark on a light colour.
    pub fn item(&mut self, icon: Icon, label: impl Into<Arc<str>>, color: Color) -> Response {
        self.add(DockItem::new(icon, label, color))
    }
    /// Add a tile. The response tells whether it was clicked.
    pub fn add(&mut self, item: DockItem) -> Response {
        let id = self.ui.make_id(("dock-item", item.key.unwrap_or_else(|| Id::new(&*item.label))));
        let r = self.ui.interact(id, Sense::CLICK);
        self.entries.push(DockEntry::Item(item, r));
        r
    }
    /// A thin line between groups.
    pub fn separator(&mut self) {
        self.entries.push(DockEntry::Separator);
    }
}

/// An item that is jumping.
#[derive(Clone, Copy, Default)]
struct Jump {
    /// Seconds since it took off.
    at: Option<f32>,
}

impl Jump {
    const HOP: f32 = 0.60;
    /// Height at this moment in tiles.
    fn step(&mut self, dt: f32, start: bool, keep_on: bool) -> f32 {
        if self.at.is_none() && (start || keep_on) {
            self.at = Some(0.0);
            return 0.0;
        }
        let Some(t) = self.at else { return 0.0 };
        let next = t + dt;
        let (hop, was) = ((next / Jump::HOP) as u32, (t / Jump::HOP) as u32);
        if keep_on {
            // Always the first, high kind of jump.
            self.at = Some(next % Jump::HOP);
        } else if hop >= 2 || (hop > was && was >= 1) {
            self.at = None;
            return 0.0;
        } else {
            self.at = Some(next);
        }
        let u = (next / Jump::HOP).fract();
        let height = if hop % 2 == 1 && !keep_on { 0.20 } else { 0.52 };
        4.0 * u * (1.0 - u) * height
    }
}

const SEPARATOR: f32 = 15.0;

impl Default for Dock {
    fn default() -> Self {
        Dock::new()
    }
}

impl Dock {
    /// A dock along the bottom with tiles of 48 px, in a [scaled](crate::theme::Theme::scaled)
    /// theme larger or smaller ones.
    pub fn new() -> Self {
        Dock { side: Side::Bottom, size: None, magnify: 1.7, floating: false, id: None, style: Style::row() }
    }
    /// The edge of the window it belongs to; tiles swell away from it.
    pub fn side(mut self, s: Side) -> Self {
        self.side = s;
        self
    }
    /// Size of a tile at rest. Tiles get smaller when there is not enough room.
    pub fn tile_size(mut self, px: f32) -> Self {
        self.size = px.is_finite().then(|| px.clamp(12.0, 256.0));
        self
    }
    /// How many times as large the tile under the pointer gets: 1.7 unless set, and 4 at most.
    /// 1 turns this off.
    pub fn magnification(mut self, k: f32) -> Self {
        self.magnify = if k.is_finite() { k.clamp(1.0, 4.0) } else { 1.0 };
        self
    }
    /// Float at its edge of the window, above the page and below all other overlays.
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

    /// Draw the dock; `f` adds the tiles in order.
    pub fn show(mut self, ui: &mut Ui, f: impl FnOnce(&mut DockList)) -> Response {
        crate::widgets::dressed!(self, ui, show(f));
        let id = self.id.unwrap_or_else(|| ui.make_id("dock"));
        if !self.floating {
            return self.build(ui, id, f);
        }
        let edge = 10.0;
        let layer = match self.side {
            Side::Bottom => Style::column().align(Align::Center).justify(Justify::End),
            Side::Top => Style::column().align(Align::Center),
            Side::Left => Style::row().align(Align::Center),
            Side::Right => Style::row().align(Align::Center).justify(Justify::End),
        };
        ui.add(Node::new(id.with("layer"), layer.padding(edge)).overlay(Placement::Fill).priority(-10), |ui| self.build(ui, id, f))
    }

    fn build(self, ui: &mut Ui, id: Id, f: impl FnOnce(&mut DockList)) -> Response {
        let t = ui.theme();
        let scale = row_scale(ui);
        let wanted = self.size.unwrap_or(48.0 * scale);
        let resp = ui.interact(id, Sense::HOVER);
        let entries = ui.with_scope(id, |ui| {
            let mut list = DockList { ui, entries: Vec::new() };
            f(&mut list);
            list.entries
        });
        let vertical = matches!(self.side, Side::Left | Side::Right);
        // Work along the shelf (`x`) and across it (`y`, away from the edge).
        let along = |v: Vec2| if vertical { v.y } else { v.x };

        // --- Shelf at rest ---
        let tiles = entries.iter().filter(|e| matches!(e, DockEntry::Item(..))).count() as f32;
        let lines = entries.len() as f32 - tiles;
        // Per pixel of tile: gap between tiles and room around them.
        let (gap_k, pad_k) = (0.15, 0.17);
        let separator = SEPARATOR * scale;
        let length = |s: f32| tiles * s * (1.0 + gap_k) + lines * (separator + s * gap_k) + s * (2.0 * pad_k - gap_k);
        let natural = length(wanted).max(wanted);
        let room = resp.rect.size();
        let room = if along(room) > 0.0 { along(room) } else { natural };
        let fixed = lines * separator;
        let size = if natural > room + 0.5 { ((room - fixed) / ((natural - fixed) / wanted)).max(6.0) } else { wanted };
        let (gap, pad, foot) = (size * gap_k, size * pad_k, size * pad_k + 4.0 * scale);
        let thick = size + pad + foot;
        let total = length(size);
        let widths: Vec<f32> = entries.iter().map(|e| if matches!(e, DockEntry::Separator) { separator } else { size }).collect();
        // Each cell includes half a gap on both sides, so cells touch.
        let start = pad - gap * 0.5;
        let mut cells = Vec::with_capacity(entries.len());
        let mut x = start;
        for w in &widths {
            cells.push(x);
            x += w + gap;
        }

        // --- Magnification ---
        let mut focus_at = None;
        let mut pressed = false;
        let order: Vec<(usize, Id)> =
            entries.iter().enumerate().filter_map(|(i, e)| if let DockEntry::Item(_, r) = e { Some((i, r.id)) } else { None }).collect();
        let mut move_focus = None;
        for (i, e) in entries.iter().enumerate() {
            let DockEntry::Item(_, r) = e else { continue };
            pressed |= r.pressed;
            if r.focus_visible {
                focus_at = Some(cells[i] + (widths[i] + gap) * 0.5);
            }
            if r.focused {
                move_focus = Some(i);
            }
        }
        if let Some(at) = move_focus.and_then(|i| order.iter().position(|o| o.0 == i)) {
            let (back, forth) = if vertical { (Key::Up, Key::Down) } else { (Key::Left, Key::Right) };
            if ui.consume_key(Modifiers::NONE, back) && at > 0 {
                ui.focus(order[at - 1].1);
            } else if ui.consume_key(Modifiers::NONE, forth) && at + 1 < order.len() {
                ui.focus(order[at + 1].1);
            }
        }
        let over = resp.hovered || pressed;
        let aim = if over { resp.pointer.map(|p| along(p - resp.rect.min())) } else { focus_at };
        let pointed = aim.filter(|_| over);
        let engaged = ui.animate_bool(id.with("engaged"), aim.is_some() && self.magnify > 1.0, Spring::new(0.26, 0.90)).clamp(0.0, 1.1);
        let last: f32 = ui.state(id);
        let aim = aim.unwrap_or(last).clamp(start, (total - start).max(start));
        ui.set_state(id, aim);
        if engaged < 0.02 {
            ui.set_animation(id.with("aim"), aim);
        }
        let aim = ui.animate(id.with("aim"), aim, Spring::new(0.07, 1.0));

        let reach = (size + gap) * 2.8;
        let swell = |i: usize| {
            let d = ((cells[i] + (widths[i] + gap) * 0.5 - aim) / reach).abs().min(1.0);
            let bell = 0.5 + 0.5 * (PI * d).cos();
            if matches!(entries[i], DockEntry::Separator) || engaged <= 0.0 { 1.0 } else { 1.0 + (self.magnify - 1.0) * engaged * bell }
        };
        // Swollen cells, moved so that what is under the pointer stays there.
        let mut grown = Vec::with_capacity(entries.len());
        let (mut x, mut anchor) = (start, aim);
        for i in 0..entries.len() {
            let k = swell(i);
            let w = widths[i] * k + gap;
            let (a, b) = (cells[i], cells[i] + widths[i] + gap);
            if aim >= a && aim <= b {
                anchor = x + (aim - a) / (b - a).max(0.01) * w;
            }
            grown.push((x, k));
            x += w;
        }
        let shift = if entries.is_empty() { 0.0 } else { aim - anchor };
        let long = x + start;

        // --- Draw ---
        let place = move |r: Rect, x: f32, y: f32, w: f32, h: f32| {
            // `y` is the distance of the near side from the edge of the shelf.
            match self.side {
                Side::Bottom => rect(r.x + x, r.bottom() - y - h, w, h),
                Side::Top => rect(r.x + x, r.y + y, w, h),
                Side::Left => rect(r.x + y, r.y + x, h, w),
                Side::Right => rect(r.right() - y - h, r.y + x, h, w),
            }
        };
        let mut style = self.style.clone();
        style = if vertical { style.size(thick, natural).min_width(thick).max_height(Len::FULL).min_height(0.0) } else { style.size(natural, thick).min_height(thick).max_width(Len::FULL).min_width(0.0) };
        let mut dots = Vec::new();
        let mut rules = Vec::new();
        for (i, e) in entries.iter().enumerate() {
            let (x, k) = grown[i];
            let middle = x + shift + (widths[i] * k + gap) * 0.5;
            match e {
                DockEntry::Separator => rules.push(middle),
                DockEntry::Item(item, r) => {
                    let v = ui.animate_bool(r.id.with("running"), item.running, Spring::BOUNCY);
                    if v > 0.01 {
                        dots.push((middle, v));
                    }
                }
            }
        }
        let glass = t.glass_panel;
        let (dot, rule) = (t.text.fade(0.85), t.text.fade(0.22));
        // The radius follows the tiles inside.
        let radius = size * 0.235 + pad;
        let shelf = Node::new(id, style).raised().paint(move |p, r| {
            let shape = place(r, shift, 0.0, long, thick);
            p.glass(shape, radius, &glass, GlassState::default());
            for x in rules {
                p.rect(place(r, x - 0.75 * scale, foot + size * 0.06, 1.5 * scale, size * 0.88), 0.75 * scale, rule);
            }
            for (x, v) in dots {
                let c = place(r, x - 2.0 * scale, (foot - 4.0 * scale) * 0.5 - 0.5 * scale, 4.0 * scale, 4.0 * scale).center();
                p.circle(c, 2.0 * scale * v, dot);
            }
        });
        let window = ui.window_size();
        let across = if vertical { vec2(thick, natural.min(room)) } else { vec2(natural.min(room), thick) };
        let inside = Rect::from_min_size(Vec2::ZERO, across);
        ui.add(shelf, |ui| {
            for (i, e) in entries.iter().enumerate() {
                let DockEntry::Item(item, r) = e else { continue };
                let (x, k) = grown[i];
                let rest = cells[i] + gap * 0.5;
                // Leave out what cannot be seen.
                let far = along(resp.rect.min()) + x + shift;
                if far > along(window) + 100.0 || far + size * k < -100.0 {
                    continue;
                }
                let middle = x + shift + (size * k + gap) * 0.5;
                let calm = ui.reduced_motion();
                let dt = ui.motion_dt();
                let up = ui.with_state(r.id.with("jump"), |j: &mut Jump| {
                    let h = j.step(dt, r.clicked && !item.running && !calm, item.launching && !calm);
                    (h, j.at.is_some())
                });
                if up.1 {
                    ui.request_repaint();
                }
                let spot = TileSpot { at: place(inside, rest, foot, size, size), k, slide: middle - rest - size * 0.5, up: up.0 * size };
                tile(ui, item, r, spot, self.side);

                // An invisible box where the tile appears, to hang the label on.
                let anchor = r.id.with("spot");
                let b = place(inside, middle - size * k * 0.5, foot + up.0 * size, size * k, size * k);
                ui.leaf(Node::new(anchor, Style::row().size(b.w, b.h).absolute(Some(b.x), Some(b.y), None, None)));
                let label = match self.side {
                    Side::Bottom => Side::Top,
                    Side::Top => Side::Bottom,
                    Side::Left => Side::Right,
                    Side::Right => Side::Left,
                };
                // By its place on the shelf, for a jumping tile leaves the pointer.
                let hovered = pointed.is_some_and(|x| x >= cells[i] && x < cells[i] + size + gap);
                Tooltip::new(&Response { id: anchor, hovered, clicked: false, press_started: false, pressed: false, ..*r }).side(label).delay(0.0).text(ui, item.label.clone());
            }
        });
        resp
    }
}

struct TileSpot {
    /// Place at rest, inside the shelf.
    at: Rect,
    /// Magnification.
    k: f32,
    /// Way along the shelf to where it is pushed.
    slide: f32,
    /// Height of a jump.
    up: f32,
}

fn tile(ui: &mut Ui, item: &DockItem, r: &Response, spot: TileSpot, side: Side) {
    let t = ui.theme();
    let mut s = Semantics::new(Role::Button, &*item.label);
    if let Some(b) = item.badge.as_ref().filter(|b| !b.is_empty()) {
        s = s.value(&**b);
    } else if item.running {
        s = s.value(&*ui.tr("running"));
    }
    ui.describe(r.id, s);
    if r.hovered {
        ui.set_cursor(CursorIcon::Pointer);
    }
    let press = ui.animate_bool(r.id.with("press"), r.pressed, Spring::TIGHT).clamp(0.0, 1.0);
    let v = ui.animate(r.id.with("in"), 1.0, Spring::BOUNCY);
    let (origin, offset) = match side {
        Side::Bottom => (vec2(0.5, 1.0), vec2(spot.slide, -spot.up)),
        Side::Top => (vec2(0.5, 0.0), vec2(spot.slide, spot.up)),
        Side::Left => (vec2(0.0, 0.5), vec2(spot.up, spot.slide)),
        Side::Right => (vec2(1.0, 0.5), vec2(-spot.up, spot.slide)),
    };
    let badge = item.badge.clone();
    let k = row_scale(ui);
    let badge_w = badge.as_ref().map_or(0.0, |b| badge_width(ui, b));
    let (look, focus, ring, red) = (item.tile.clone(), t.focus, r.focus_visible, t.danger);
    let style = Style::row().size(spot.at.w, spot.at.h).absolute(Some(spot.at.x), Some(spot.at.y), None, None);
    ui.leaf(Node::new(r.id, style).origin(origin.x, origin.y).scale(spot.k * v).offset(offset).paint(move |p, r| {
        let radius = r.w * 0.235;
        p.shadow(r, radius, Shadow::new(Color::black(0.30), r.w * 0.20, r.w * 0.06));
        match look {
            Tile::Icon(icon, c) => {
                p.rect(r, radius, Fill::vertical(c.lighten(0.20), c.darken(0.14)));
                let ink = if c.luminance() > 0.72 { Color::black(0.72) } else { Color::WHITE };
                p.icon(icon, r.centered_square(r.w * 0.54), ink);
            }
            Tile::Picture(img) => p.image(&img, r, radius, Fit::Cover),
        }
        p.stroke(r, radius, 1.0, Fill::vertical(Color::white(0.42), Color::white(0.06)));
        p.rect(r, radius, Color::black(0.32 * press));
        if let Some(b) = badge {
            let c = vec2(r.right() - 3.0 * k, r.y + 3.0 * k);
            p.with_scale(c, k, |p| paint_badge(p, Rect::from_center_size(c, vec2(badge_w, 18.0)), &b, red, red.on_color()));
        }
        if ring {
            focus_ring(p, r, radius, focus);
        }
    }));
}

// --- Speed dial --------------------------------------------------------------

/// A round button from which further actions bud off like drops of liquid.
///
/// ```no_run
/// # use synex_ui::prelude::*;
/// # fn demo(ui: &mut Ui, open: &mut bool) {
/// let dial = SpeedDial::new(icons::PLUS, "New")
///     .action(icons::EDIT, "Note")
///     .action(icons::CAMERA, "Photo")
///     .show(ui, open);
/// if dial.picked == Some(0) {
///     // write a note
/// }
/// # }
/// ```
pub struct SpeedDial {
    icon: Icon,
    label: Arc<str>,
    actions: Vec<(Icon, Arc<str>)>,
    side: Side,
    /// Otherwise it follows the scale of the theme.
    size: Option<f32>,
    tint: Option<Color>,
    id: Option<Id>,
    style: Style,
}
styled!(SpeedDial);

/// What happened to a [`SpeedDial`].
#[derive(Clone, Copy, Debug)]
pub struct SpeedDialResponse {
    /// The round button itself.
    pub response: Response,
    /// The action the user chose.
    pub picked: Option<usize>,
}

/// Seconds between one drop and the next.
const STAGGER: f32 = 0.035;
/// Diameter of an action, and the space between two, before the theme makes them larger or smaller.
pub(crate) const DROP: f32 = 44.0;
pub(crate) const DROP_GAP: f32 = 12.0;

impl SpeedDial {
    /// The label is for screen readers.
    pub fn new(icon: Icon, label: impl Into<Arc<str>>) -> Self {
        SpeedDial {
            icon,
            label: label.into(),
            actions: Vec::new(),
            side: Side::Top,
            size: None,
            tint: None,
            id: None,
            style: Style::row().shrink(0.0),
        }
    }
    /// Add an action. The first one ends up closest to the button; at most twelve are
    /// shown, fewer in a small window.
    pub fn action(mut self, icon: Icon, label: impl Into<Arc<str>>) -> Self {
        self.actions.push((icon, label.into()));
        self
    }
    /// Where the actions go; up by default.
    pub fn side(mut self, s: Side) -> Self {
        self.side = s;
        self
    }
    /// Diameter of the button.
    pub fn diameter(mut self, px: f32) -> Self {
        self.size = px.is_finite().then(|| px.clamp(24.0, 160.0));
        self
    }
    /// Colour of the button; the accent colour by default.
    pub fn tinted(mut self, c: Color) -> Self {
        self.tint = Some(c);
        self
    }
    /// Use this id instead of one made from the place in the code, for example to keep the
    /// state when the widget moves.
    pub fn id(mut self, id: Id) -> Self {
        self.id = Some(id);
        self
    }

    /// Draw the button, and its actions while `open`. Escape, a click elsewhere and
    /// choosing an action set `open` back to `false`.
    pub fn show(mut self, ui: &mut Ui, open: &mut bool) -> SpeedDialResponse {
        crate::widgets::dressed!(self, ui, show(open));
        let id = self.id.unwrap_or_else(|| ui.make_id(("speed-dial", &self.label)));
        let (main, layer) = (id.with("main"), id.with("layer"));
        let k = row_scale(ui);
        let size = self.size.unwrap_or(56.0 * k);
        let window = ui.window_size();
        let home = ui.rect_of(id).unwrap_or_default();
        let step = (DROP + DROP_GAP) * k;
        let room = match self.side {
            Side::Top => home.y,
            Side::Bottom => window.y - home.bottom(),
            Side::Left => home.x,
            Side::Right => window.x - home.right(),
        };
        self.actions.truncate(((room / step).max(1.0) as usize).min(12));
        let n = self.actions.len();

        // --- Input ---
        let r = ui.interact(main, Sense::CLICK);
        let (actions, picked) = drop_input(ui, id, &r, self.side, n, open);

        // --- Motion ---
        let v = drop_motion(ui, id, n, *open);
        let active = *open || v.iter().any(|v| *v > 0.004);

        // The button keeps its place in the layout. While drops are out everything is
        // drawn above the rest of the interface.
        ui.add(Node::new(id, self.style.clone().size(size, size)), |ui| {
            if !active {
                return self.draw(ui, id, &r, &actions, &v, *open);
            }
            let exactly_there = Placement::Anchor { to: id, side: Side::Bottom, align: 0.5, gap: -size, match_width: false };
            let mut n = Node::new(layer, Style::row().size(size, size)).overlay(exactly_there);
            if *open {
                n = n.dismissable();
            }
            ui.add(n, |ui| self.draw(ui, id, &r, &actions, &v, *open));
        });
        SpeedDialResponse { response: Response { changed: r.clicked || picked.is_some(), ..r }, picked }
    }

    fn draw(&self, ui: &mut Ui, id: Id, r: &Response, actions: &[Response], v: &[f32], open: bool) {
        let t = ui.theme();
        let k = row_scale(ui);
        let size = self.size.unwrap_or(56.0 * k);
        let (ball, gap) = (DROP * k, DROP_GAP * k);
        let dir = match self.side {
            Side::Top => vec2(0.0, -1.0),
            Side::Bottom => vec2(0.0, 1.0),
            Side::Left => vec2(-1.0, 0.0),
            Side::Right => vec2(1.0, 0.0),
        };
        let mid = Vec2::splat(size * 0.5);
        let center = |i: usize| mid + dir * ((size * 0.5 + gap + 2.0 * k + ball * 0.5 + i as f32 * (ball + gap)) * v[i]);
        let color = self.tint.unwrap_or(t.accent);
        let m = PressMotion::new(ui, r);
        ui.describe(r.id, Semantics::new(Role::Button, &*self.label).expanded(open));
        if r.hovered {
            ui.set_cursor(CursorIcon::Pointer);
        }
        let turn = ui.animate_bool(id.with("turn"), open, Spring::new(0.42, 0.66));

        // --- One body of liquid ---
        let mut blobs = Vec::with_capacity(actions.len() + 1);
        let mut inks = Vec::with_capacity(actions.len());
        // While drops travel they pull a neck behind them; at rest they are round.
        let mut pull: f32 = 0.0;
        for (i, a) in actions.iter().enumerate() {
            let v = v[i];
            if v <= 0.02 {
                continue;
            }
            pull = pull.max(drop_pull(v));
            let (blob, ink) = drop(ui, a, v, center(i), self.actions[i].0, color.with_alpha(0.82), color);
            blobs.push(blob);
            inks.push(ink);
        }
        let swell = size * m.scale;
        blobs.push(Blob::new(Rect::from_center_size(mid, Vec2::splat(swell)), Radii::PILL).tint(color.with_alpha(0.82)));
        let glass = Glass { blur: 7.0, refraction: 26.0, bezel: 15.0, shadow: t.glass_overlay.shadow * 0.8, shadow_blur: 22.0, shadow_y: 8.0, legibility: 0.8, ..m.light(t.glass_lifted()) };
        let merge = lerp(8.0 * k, 34.0 * k, pull);
        let touch = r.pointer.map(|p| (p, 0.3 * m.hover));
        let (main_icon, on, plus) = (self.icon, color.on_color(), self.icon == icons::PLUS);
        let body = Style::row().size(size, size).absolute(Some(0.0), Some(0.0), None, None);
        ui.leaf(Node::new(id.with("body"), body).raised().paint(move |p, r| {
            let o = r.min();
            let blobs: Vec<Blob> = blobs.into_iter().map(|b| Blob { rect: b.rect.translate(o), ..b }).collect();
            p.glass_group(&blobs, merge, &glass, GlassState { amount: 1.0, touch });
            inks.iter().for_each(|i| i.paint(p, o));
            let c = Rect::from_center_size(o + mid, Vec2::splat(size * 0.43 * swell / size));
            if plus {
                p.icon_rotated(main_icon, c, on, FRAC_PI_4 * turn);
            } else {
                let k = turn.clamp(0.0, 1.0);
                p.icon_rotated(main_icon, c, on.fade(1.0 - k), FRAC_PI_4 * turn);
                p.icon_rotated(icons::CLOSE, c, on.fade(k), FRAC_PI_4 * (turn - 1.0));
            }
        }));

        // --- Labels ---
        let vertical = matches!(self.side, Side::Top | Side::Bottom);
        let home = ui.rect_of(id).unwrap_or_default();
        // On the side with more room.
        let left = home.center().x > ui.window_size().x * 0.5;
        if vertical {
            let labels = self.actions.iter().enumerate().map(|(i, a)| (center(i), v[i], a.1.clone())).collect();
            drop_labels(ui, id, Vec2::splat(size), labels, left);
        }

        // --- What can be clicked ---
        let ring = |ui: &mut Ui, id: Id, c: Vec2, d: f32, on: bool, inert: bool| {
            let focus = ui.theme().focus;
            let style = Style::row().size(d, d).absolute(Some(c.x - d * 0.5), Some(c.y - d * 0.5), None, None);
            ui.leaf(Node::new(id, style).inert(inert).raised().paint(move |p, r| {
                if on {
                    focus_ring(p, r, Radii::PILL, focus);
                }
            }));
        };
        ring(ui, r.id, mid, size, r.focus_visible, false);
        for (i, a) in actions.iter().enumerate() {
            if v[i] <= 0.02 {
                continue;
            }
            if a.hovered {
                ui.set_cursor(CursorIcon::Pointer);
            }
            if open {
                ui.describe(a.id, Semantics::new(Role::MenuItem, &*self.actions[i].1));
            }
            ring(ui, a.id, center(i), ball, a.focus_visible, !open);
            if !vertical {
                Tooltip::new(a).delay(0.1).text(ui, self.actions[i].1.clone());
            }
        }
    }
}

// What a speed dial shares with other buttons that have actions in them. The button is
// `id.with("main")`, the overlay around it `id.with("layer")`.

/// Clicks and keys of the button and its actions. Returns the actions and the one that was picked.
pub(crate) fn drop_input(ui: &mut Ui, id: Id, r: &Response, side: Side, n: usize, open: &mut bool) -> (Vec<Response>, Option<usize>) {
    let (main, action_id) = (id.with("main"), |i: usize| id.with(("action", i)));
    if r.clicked {
        *open = !*open;
    } else if *open && ui.dismissed(id.with("layer"), None) {
        *open = false;
    }
    let actions: Vec<Response> = (0..n).map(|i| ui.interact(action_id(i), Sense::CLICK)).collect();
    let mut picked = None;
    if *open {
        picked = actions.iter().position(|a| a.clicked);
        let (ahead, back) = match side {
            Side::Top => (Key::Up, Key::Down),
            Side::Bottom => (Key::Down, Key::Up),
            Side::Left => (Key::Left, Key::Right),
            Side::Right => (Key::Right, Key::Left),
        };
        let at = if r.focused { Some(0) } else { actions.iter().position(|a| a.focused).map(|i| i + 1) };
        if let Some(at) = at {
            let to = if ui.consume_key(Modifiers::NONE, ahead) {
                (at + 1).min(n)
            } else if ui.consume_key(Modifiers::NONE, back) {
                at.saturating_sub(1)
            } else {
                at
            };
            if to != at {
                ui.focus(if to == 0 { main } else { action_id(to - 1) });
            }
        }
        if picked.is_some() {
            *open = false;
            ui.focus(main);
        }
    }
    (actions, picked)
}

/// How far each action has come out of the button.
pub(crate) fn drop_motion(ui: &mut Ui, id: Id, n: usize, open: bool) -> Vec<f32> {
    // Drops leave one after another and return in the opposite order.
    let all = n as f32 * STAGGER;
    let clock = ui.tween(id.with("clock"), if open { all } else { 0.0 }, all, Easing::Linear);
    (0..n)
        .map(|i| {
            let out = clock > i as f32 * STAGGER;
            ui.animate_from(id.with(("action", i)).with("out"), 0.0, if out { 1.0 } else { 0.0 }, if open { Spring::new(0.44, 0.60) } else { Spring::new(0.30, 0.95) })
        })
        .collect()
}

/// How much of a neck a travelling drop pulls behind it.
pub(crate) fn drop_pull(v: f32) -> f32 {
    smooth(1.0, 0.55, v) * smooth(0.0, 0.45, v)
}

/// The icon on a drop.
pub(crate) struct DropInk {
    center: Vec2,
    size: f32,
    seen: f32,
    icon: Icon,
    color: Color,
}

impl DropInk {
    pub(crate) fn paint(&self, p: &mut Painter, at: Vec2) {
        let side = 20.0 * self.size / DROP;
        p.icon(self.icon, Rect::from_center_size(at + self.center, Vec2::splat(side)), self.color.fade(self.seen));
    }
}

/// One action that has come out as far as `v`. It takes the colour `from` of the button along and
/// loses it on the way; under the pointer it gets the colour `hot`.
pub(crate) fn drop(ui: &mut Ui, a: &Response, v: f32, c: Vec2, icon: Icon, from: Color, hot: Color) -> (Blob, DropInk) {
    let t = ui.theme();
    let k = row_scale(ui);
    let am = PressMotion::new(ui, a);
    let d = DROP * k * lerp(0.3, 1.0, smooth(0.0, 0.6, v)) * am.scale + 3.0 * k * am.hover;
    let own = t.glass_overlay.tint.lerp(hot.with_alpha(0.80), 0.85 * am.hover);
    let tint = from.lerp(own, smooth(0.1, 0.8, v));
    let ink = DropInk { center: c, size: d, seen: smooth(0.55, 1.0, v), icon, color: t.text.lerp(hot.on_color(), 0.85 * am.hover) };
    (Blob::new(Rect::from_center_size(c, Vec2::splat(d)), Radii::PILL).tint(tint), ink)
}

/// The names of the actions beside their drops: where each drop is, how far it has come out, and
/// its name. `left`: on the left side of them.
pub(crate) fn drop_labels(ui: &mut Ui, id: Id, size: Vec2, labels: Vec<(Vec2, f32, Arc<str>)>, left: bool) {
    let t = ui.theme();
    let k = row_scale(ui);
    let font = t.body.clone().size(13.0 * k);
    let mut chips = Vec::new();
    for (c, v, text) in labels {
        let seen = smooth(0.7, 1.0, v);
        if seen <= 0.0 {
            continue;
        }
        let w = (text_width(ui, &text, &font) + 22.0 * k).min(240.0 * k);
        let near = DROP * k * 0.5 + 10.0 * k - 8.0 * k * (1.0 - seen);
        let x = if left { c.x - near - w } else { c.x + near };
        chips.push((rect(x, c.y - 14.0 * k, w, 28.0 * k), seen, text));
    }
    let (g, ink) = (Glass { shadow_blur: 16.0, shadow_y: 5.0, bezel: 10.0, refraction: 18.0, ..t.glass_overlay }, t.text);
    ui.leaf(Node::new(id.with("labels"), Style::row().size(size.x, size.y).absolute(Some(0.0), Some(0.0), None, None)).raised().paint(move |p, r| {
        for (b, seen, text) in chips {
            let b = b.translate(r.min());
            p.glass(b, Radii::PILL, &g, GlassState { amount: seen, touch: None });
            p.text_centered(&TextSpec::new(text, font.clone()), b.inset((10.0 * k, 0.0).into()), ink.fade(seen));
        }
    }));
}

// --- Liquid toolbar ----------------------------------------------------------

/// Buttons in one bar of glass. A detached button splits off into a drop of its own,
/// pulling a neck behind it, and flows back when it is attached again.
///
/// ```no_run
/// # use synex_ui::prelude::*;
/// # fn demo(ui: &mut Ui, selecting: bool) {
/// let bar = LiquidToolbar::new()
///     .item(icons::SHARE, "Share")
///     .item(icons::HEART, "Like")
///     .item(icons::CHECK, "Done")
///     .detached(selecting)
///     .show(ui);
/// if bar.picked == Some(2) {
///     // done
/// }
/// # }
/// ```
pub struct LiquidToolbar {
    items: Vec<(Icon, Arc<str>, bool)>,
    id: Option<Id>,
    style: Style,
}
styled!(LiquidToolbar);

/// What happened to a [`LiquidToolbar`].
#[derive(Clone, Copy, Debug)]
pub struct LiquidToolbarResponse {
    /// The whole bar.
    pub response: Response,
    /// The button that was clicked.
    pub picked: Option<usize>,
}

impl Default for LiquidToolbar {
    fn default() -> Self {
        LiquidToolbar::new()
    }
}

impl LiquidToolbar {
    /// An empty bar.
    pub fn new() -> Self {
        LiquidToolbar { items: Vec::new(), id: None, style: Style::row() }
    }
    /// Add a button. At most sixteen are shown.
    pub fn item(mut self, icon: Icon, label: impl Into<Arc<str>>) -> Self {
        self.items.push((icon, label.into(), false));
        self
    }
    /// Whether the button added last floats on its own.
    pub fn detached(mut self, on: bool) -> Self {
        if let Some(i) = self.items.last_mut() {
            i.2 = on;
        }
        self
    }
    /// Use this id instead of one made from the place in the code, for example to keep the
    /// state when the widget moves.
    pub fn id(mut self, id: Id) -> Self {
        self.id = Some(id);
        self
    }

    /// Draw the bar and report which button was clicked.
    pub fn show(mut self, ui: &mut Ui) -> LiquidToolbarResponse {
        crate::widgets::dressed!(self, ui, show());
        let id = self.id.unwrap_or_else(|| ui.make_id("liquid-toolbar"));
        let t = ui.theme();
        let mut response = ui.interact(id, Sense::NONE);
        self.items.truncate(16);
        let n = self.items.len();
        let k = row_scale(ui);
        let (h, gap) = (44.0 * k, 10.0 * k);
        let natural = n as f32 * h + gap * n.saturating_sub(1) as f32;
        let room = if response.rect.w > 0.0 { response.rect.w } else { natural };
        let cell = ((room - gap * n.saturating_sub(1) as f32) / n.max(1) as f32).clamp(20.0 * k, h);

        // How far each button is from the next: 0 is one bar, 1 is two drops.
        let apart: Vec<f32> = (0..n.saturating_sub(1))
            .map(|i| {
                let on = self.items[i].2 || self.items[i + 1].2;
                ui.animate_bool(id.with(("apart", i)), on, if on { Spring::new(0.46, 0.62) } else { Spring::new(0.34, 0.85) })
            })
            .collect();
        let mut starts = Vec::with_capacity(n);
        let mut x = 0.0;
        for i in 0..n {
            starts.push(x);
            x += cell + apart.get(i).map_or(0.0, |a| a.max(0.0) * gap);
        }
        let mut blobs = Vec::new();
        let (mut from, mut pull): (f32, f32) = (0.0, 0.0);
        for i in 0..n {
            let end = starts[i] + cell;
            let a = apart.get(i).copied().unwrap_or(1.0);
            if a <= 0.002 {
                continue;
            }
            // Just after the split both halves still reach into each other.
            let reach = if i + 1 < n { h * 0.5 * smooth(0.5, 0.0, a) } else { 0.0 };
            blobs.push(Blob::new(rect(from, 0.0, end + reach - from, h), Radii::PILL));
            if i + 1 < n {
                pull = pull.max(smooth(1.0, 0.5, a) * smooth(0.15, 0.6, a));
                from = starts[i + 1] - reach;
            }
        }
        let merge = 30.0 * k * pull;
        let mut picked = None;
        let style = self.style.clone().size(natural.max(1.0), h).min_height(h).max_width(Len::FULL).min_width(0.0);
        let glass = Glass { blur: 9.0, refraction: 34.0, bezel: 18.0, shadow_blur: 24.0, shadow_y: 9.0, ..t.glass_panel };
        let node = Node::new(id, style).raised().paint(move |p, r| {
            let blobs: Vec<Blob> = blobs.into_iter().map(|b| Blob { rect: b.rect.translate(r.min()), ..b }).collect();
            p.glass_group(&blobs, merge, &glass, GlassState::default());
        });
        ui.add(node, |ui| {
            for (i, (icon, label, _)) in self.items.iter().enumerate() {
                let bid = id.with(("button", i));
                let r = ui.interact(bid, Sense::CLICK);
                ui.describe(bid, Semantics::new(Role::Button, &**label));
                if r.hovered {
                    ui.set_cursor(CursorIcon::Pointer);
                }
                if r.clicked {
                    picked = Some(i);
                }
                let m = PressMotion::new(ui, &r);
                let (icon, fill, focus, ring) = (*icon, t.fill_hover.fade(m.hover), t.focus, r.focus_visible);
                let c = t.text.fade(0.88).lerp(t.text, m.hover);
                let style = Style::row().size(cell, h).absolute(Some(starts[i]), Some(0.0), None, None);
                ui.leaf(Node::new(bid, style).scale(m.scale).paint(move |p, r| {
                    let disc = r.centered_square(r.w.min(r.h) - 8.0 * k);
                    p.rect(disc, Radii::PILL, fill);
                    p.icon(icon, r.centered_square(19.0 * k), c);
                    if ring {
                        focus_ring(p, disc, Radii::PILL, focus);
                    }
                }));
                r.tooltip(ui, label.clone());
            }
        });
        response.changed = picked.is_some();
        LiquidToolbarResponse { response, picked }
    }
}
