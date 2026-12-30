//! What floats above the content inside the window: panels that can be carried around, a button
//! that keeps to a side, and a pill that says what is going on right now.

use super::button::{PressMotion, focus_ring, icon_node};
use super::dialog::is_inside;
use super::dock::{DROP, DROP_GAP, drop, drop_input, drop_labels, drop_motion, drop_pull};
use super::list::{given, row_scale};
use super::nav::{smooth, text_width};
use super::sheet::{DragSpeed, rubber_band};
use super::{Badge, BadgeCorner, ControlSize, ScrollArea, Waveform};
use crate::anim::{Easing, Spring};
use crate::color::{Color, Fill};
use crate::desktop::{DesktopLayer, DesktopScreen};
use crate::geom::{Edges, Radii, Rect, Vec2, lerp, rect, vec2};
use crate::icons::{self, Icon};
use crate::id::Id;
use crate::input::{CursorIcon, Key, Modifiers};
use crate::material::Material;
use crate::paint::{Blob, GlassState, Painter};
use crate::style::{Align, Justify, Len, Style, finite};
use crate::text::TextSpec;
use crate::theme::Glass;
use crate::ui::{Node, Placement, Response, Role, Semantics, Sense, Side, Ui};
use std::f32::consts::{FRAC_PI_2, FRAC_PI_4, PI, TAU};
use std::sync::Arc;

// --- Places and motion ---------------------------------------------------------

/// Nine places in the window for something that floats.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FloatPlace {
    TopLeft,
    Top,
    TopRight,
    Left,
    Center,
    Right,
    BottomLeft,
    Bottom,
    #[default]
    BottomRight,
}

impl FloatPlace {
    /// 0 at the left or the top, 0.5 in the middle, 1 at the right or the bottom.
    fn side(self) -> Vec2 {
        use FloatPlace::*;
        let x = match self {
            TopLeft | Left | BottomLeft => 0.0,
            Top | Center | Bottom => 0.5,
            TopRight | Right | BottomRight => 1.0,
        };
        let y = match self {
            TopLeft | Top | TopRight => 0.0,
            Left | Center | Right => 0.5,
            BottomLeft | Bottom | BottomRight => 1.0,
        };
        vec2(x, y)
    }
}

/// The window without margins and title bar.
fn free_area(ui: &Ui, m: Edges) -> Rect {
    let win = ui.window_size();
    let bar = ui.title_bar_height();
    // A small window needs the room more than the margins do.
    let px = |v: f32, all: f32| finite(v).max(0.0).min(all * 0.3);
    let top = px(m.top, win.y).max(if bar > 0.0 { bar + 6.0 } else { 0.0 }).min(win.y * 0.8);
    let (l, r, b) = (px(m.left, win.x), px(m.right, win.x), px(m.bottom, win.y));
    rect(l, top, (win.x - l - r).max(1.0), (win.y - top - b).max(1.0))
}

/// A place that stays right when the window changes its size: which side it keeps to, as in
/// [`FloatPlace::side`], and the way from there.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Spot {
    side: Vec2,
    way: Vec2,
}

impl Spot {
    fn corner(side: Vec2, size: Vec2, area: Rect) -> Vec2 {
        area.min() + (area.size() - size) * side
    }
    /// The sides that are closest.
    fn of(r: Rect, area: Rect) -> Spot {
        let d = r.center() - area.center();
        let side = vec2(if d.x < 0.0 { 0.0 } else { 1.0 }, if d.y < 0.0 { 0.0 } else { 1.0 });
        Spot { side, way: r.min() - Spot::corner(side, r.size(), area) }
    }
    fn at(self, size: Vec2, area: Rect) -> Rect {
        Rect::from_min_size(Spot::corner(self.side, size, area) + self.way, size)
    }
}

/// Moved into `room`; at its start when it is larger.
fn put_into(r: Rect, room: Rect) -> Rect {
    let x = r.x.min(room.right() - r.w).max(room.x);
    let y = r.y.min(room.bottom() - r.h).max(room.y);
    rect(x, y, r.w, r.h)
}

fn whole(v: Vec2, sf: f32) -> Vec2 {
    vec2((v.x * sf).round() / sf, (v.y * sf).round() / sf)
}

/// Whole pixels while the size changes, without a trembling edge on the side it keeps to.
fn steady(r: Rect, side: Vec2, sf: f32) -> Rect {
    let size = whole(r.size(), sf).max(Vec2::splat(1.0 / sf));
    Rect::from_min_size(r.min() + (r.size() - size) * side, size)
}

/// Pixels something gives way when it is pulled out of the window.
const GIVE: f32 = 48.0;
/// How it comes to rest after it was thrown.
const GLIDE: Spring = Spring::new(0.46, 0.78);

/// Something that is carried around by hand.
#[derive(Clone, Default)]
struct Carry {
    spot: Spot,
    /// Where the hand would have it.
    held: Option<Vec2>,
    speed: [DragSpeed; 2],
}

impl Carry {
    /// Where it lies, or where it is on its way to.
    fn rest(&self, size: Vec2, area: Rect, room: Rect, sf: f32) -> Rect {
        let r = self.spot.at(size, area);
        let r = if self.held.is_some() { r } else { put_into(r, room) };
        Rect::from_min_size(whole(r.min(), sf), size)
    }
    /// How far it still is from there.
    fn off(ui: &mut Ui, id: Id) -> Vec2 {
        vec2(ui.animate_px(id.with("x"), 0.0, GLIDE, 1.0), ui.animate_px(id.with("y"), 0.0, GLIDE, 1.0))
    }
    /// Let it glide from where it is drawn to a new place.
    fn send(&mut self, ui: &mut Ui, id: Id, from: Vec2, to: Rect, area: Rect, speed: Vec2) {
        self.spot = Spot::of(to, area);
        for (axis, off, v) in [("x", from.x - to.x, speed.x), ("y", from.y - to.y, speed.y)] {
            ui.set_animation(id.with(axis), off);
            if v != 0.0 {
                ui.impulse(id.with(axis), v);
            }
        }
    }
    /// Follow the hand. `now` is where it is drawn; `land` turns the place it would come to rest
    /// at by itself into the one it goes to. Returns whether the user moved it.
    fn drag(&mut self, ui: &mut Ui, id: Id, r: &Response, now: Rect, area: Rect, room: Rect, land: impl FnOnce(Rect) -> Rect) -> bool {
        if r.drag_started {
            *self = Carry { held: Some(now.min()), spot: self.spot, speed: Default::default() };
        }
        let Some(held) = self.held else { return false };
        let held = held + r.drag_delta;
        let time = ui.time();
        self.speed[0].push(time, held.x);
        self.speed[1].push(time, held.y);
        let give = |v: f32, lo: f32, hi: f32| {
            if v < lo {
                lo - rubber_band(lo - v, GIVE)
            } else if v > hi {
                hi + rubber_band(v - hi, GIVE)
            } else {
                v
            }
        };
        let hand = vec2(give(held.x, room.x, (room.right() - now.w).max(room.x)), give(held.y, room.y, (room.bottom() - now.h).max(room.y)));
        let sf = ui.scale_factor();
        let hand = whole(hand, sf);
        let at = Rect::from_min_size(hand, now.size());
        if r.dragged {
            self.held = Some(held);
            self.send(ui, id, hand, at, area, Vec2::ZERO);
            return true;
        }
        // Let go, or taken away by the system.
        let v = if r.drag_stopped { vec2(self.speed[0].end(time), self.speed[1].end(time)) } else { Vec2::ZERO };
        let v = vec2(v.x.clamp(-6000.0, 6000.0), v.y.clamp(-6000.0, 6000.0));
        self.held = None;
        let to = put_into(land(Rect::from_min_size(held + v * 0.16, now.size())), room);
        // Outside of the window it was already held back.
        let free = whole(held, sf);
        let v = vec2(if hand.x == free.x { v.x } else { v.x * 0.2 }, if hand.y == free.y { v.y } else { v.y * 0.2 });
        self.send(ui, id, hand, Rect::from_min_size(whole(to.min(), sf), to.size()), area, v);
        true
    }
}

/// The nearest side for `r`, left or right.
fn to_side(r: Rect, area: Rect) -> Rect {
    let x = if r.center().x < area.center().x { area.x } else { area.right() - r.w };
    rect(x, r.y, r.w, r.h)
}

/// The way of an arrow key.
const NUDGE: f32 = 12.0;
const ARROWS: [(Key, Vec2); 4] = [(Key::Left, Vec2 { x: -NUDGE, y: 0.0 }), (Key::Right, Vec2 { x: NUDGE, y: 0.0 }), (Key::Up, Vec2 { x: 0.0, y: -NUDGE }), (Key::Down, Vec2 { x: 0.0, y: NUDGE })];

/// Where an arrow key takes something: a step, or right to the other side if it keeps to them.
fn nudged(r: Rect, d: Vec2, sides: bool, area: Rect) -> Rect {
    match d.x {
        x if sides && x < 0.0 => rect(area.x, r.y, r.w, r.h),
        x if sides && x > 0.0 => rect(area.right() - r.w, r.y, r.w, r.h),
        _ => r.translate(d),
    }
}

/// Panels in the order in which they came to the front, and since when they are there.
#[derive(Clone, Default)]
struct Front(Vec<(Id, f64)>);

/// Place in the order of all panels, from the back to the front.
fn rank(ui: &mut Ui, id: Id, raise: bool) -> i32 {
    let (key, now) = (Id::new("synex-floating-panels"), ui.time());
    let mut all: Front = ui.state(key);
    all.0.retain(|p| p.1 == now || ui.rect_of(p.0).is_some());
    if raise {
        all.0.retain(|p| p.0 != id);
    }
    let at = all.0.iter().position(|p| p.0 == id).unwrap_or_else(|| {
        all.0.push((id, now));
        all.0.len() - 1
    });
    ui.set_state(key, all);
    at as i32
}

// --- Panel ---------------------------------------------------------------------

/// What is left of a [`FloatingPanel`] that was collapsed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FloatCollapse {
    /// Its header.
    #[default]
    Header,
    /// A round bubble with its icon, at the side of the window where the panel lies.
    Bubble,
}

type Slot<'a> = Box<dyn FnOnce(&mut Ui) + 'a>;

/// Height of the header, and of the strip that is left when there is nothing to put into it. These
/// and all others follow the scale of the theme.
const HEADER: f32 = 44.0;
const STRIP: f32 = 22.0;
const BUBBLE: f32 = 54.0;
/// The middle of the icon in the header.
const ICON_AT: Vec2 = Vec2 { x: 25.0, y: HEADER * 0.5 };
/// Corners first, so that they win over the edges they lie on.
const EDGES: [(f32, f32); 8] = [(0.0, -1.0), (0.0, 1.0), (-1.0, 0.0), (1.0, 0.0), (-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)];

#[derive(Clone, Default)]
struct PanelState {
    placed: bool,
    folded: bool,
    carry: Carry,
    /// The place of the other shape: of the open panel while it is collapsed, and of what it was
    /// while it opens again.
    open_at: Spot,
    small_at: Spot,
    /// What the user made of the size.
    width: Option<f32>,
    height: Option<f32>,
    /// Height with all of the content in view.
    natural: Option<f32>,
    /// The scale of the theme for which these sizes are.
    scale: f32,
    /// While an edge is pulled: where the panel was, and the way since then.
    grab: Option<(Rect, Vec2)>,
    /// Size of the area in the last frame.
    area: Vec2,
    focused: bool,
    /// What had the keyboard focus before something in here got it.
    before: Option<Id>,
}

/// A small window inside the window: tools, a player, notes, anything that should stay at hand
/// while the user goes on working beside it.
///
/// It is carried around by its header, can be thrown, snaps to edges and corners and stays in its
/// place when the window changes its size. A press brings it to the front of other panels. Clicks
/// beside it go to what is there. Content that is higher than the panel scrolls.
///
/// With the keyboard: once Tab has reached the panel itself, the arrow keys move it, together with
/// Shift they change its size, and Escape closes it.
///
/// ```no_run
/// # use synex_ui::prelude::*;
/// # fn demo(ui: &mut Ui, open: &mut bool, size: &mut f32) {
/// FloatingPanel::new("Brush")
///     .icon(icons::PALETTE)
///     .place(FloatPlace::TopRight)
///     .collapsible(FloatCollapse::Bubble)
///     .show(ui, open, |ui| {
///         Slider::new(1.0..=80.0).label("Size").show(ui, size);
///     });
/// # }
/// ```
pub struct FloatingPanel<'a> {
    title: Arc<str>,
    icon: Option<Icon>,
    at: Option<Vec2>,
    place: FloatPlace,
    margin: Edges,
    /// What the program has not set follows the scale of the theme.
    width: Option<f32>,
    height: Len,
    min: Option<Vec2>,
    max: Vec2,
    resizable: bool,
    draggable: bool,
    anywhere: bool,
    snap: f32,
    inside: bool,
    collapse: Option<FloatCollapse>,
    collapsed: bool,
    closable: bool,
    header: Option<Slot<'a>>,
    footer: Option<Slot<'a>>,
    content: Style,
    padding: Option<Edges>,
    radius: Option<f32>,
    glass: Option<Glass>,
    material: Option<Material>,
    desktop: bool,
    priority: i32,
    id: Option<Id>,
}

/// What happened to a [`FloatingPanel`].
#[derive(Clone, Copy, Debug)]
pub struct FloatingPanelResponse<R> {
    /// Where it lies, or comes to rest. Keep it to open the panel at the same place the next time.
    /// Empty while nothing is drawn.
    pub rect: Rect,
    /// It is only a header or a bubble now.
    pub collapsed: bool,
    /// The user moved it in this frame.
    pub moved: bool,
    /// The user changed its size in this frame.
    pub resized: bool,
    /// The user closed it in this frame.
    pub closed: bool,
    /// What the content returned; `None` while it is not shown.
    pub inner: Option<R>,
}

impl<'a> FloatingPanel<'a> {
    /// A panel in the top right corner, as high as its content. Panels are told apart by their
    /// titles; give them ids when those change.
    pub fn new(title: impl Into<Arc<str>>) -> Self {
        FloatingPanel {
            title: title.into(),
            icon: None,
            at: None,
            place: FloatPlace::TopRight,
            margin: Edges::all(14.0),
            width: None,
            height: Len::Auto,
            min: None,
            max: Vec2::splat(f32::INFINITY),
            resizable: true,
            draggable: true,
            anywhere: false,
            snap: 24.0,
            inside: true,
            collapse: None,
            collapsed: false,
            closable: true,
            header: None,
            footer: None,
            content: Style::column().gap(10.0).designed(),
            padding: None,
            radius: None,
            glass: None,
            material: None,
            desktop: false,
            priority: 6,
            id: None,
        }
    }
    /// Before the title, and on the bubble.
    pub fn icon(mut self, i: Icon) -> Self {
        self.icon = Some(i);
        self
    }
    pub fn id(mut self, id: Id) -> Self {
        self.id = Some(id);
        self
    }
    /// Where its top left corner is when it is shown for the first time. After that the user
    /// decides.
    pub fn at(mut self, p: impl Into<Vec2>) -> Self {
        let p = p.into();
        self.at = Some(vec2(finite(p.x), finite(p.y)));
        self
    }
    /// The corner or side it begins at, top right unless set.
    pub fn place(mut self, p: FloatPlace) -> Self {
        (self.place, self.at) = (p, None);
        self
    }
    /// Distance it keeps from the edges of the window, 14 unless set. Give an edge more when
    /// there is a bar that must not be covered.
    pub fn margin(mut self, m: impl Into<Edges>) -> Self {
        self.margin = m.into();
        self
    }
    /// Size it begins with. A height of [`Len::Auto`], which is the default, follows the content.
    pub fn size(mut self, w: f32, h: impl Into<Len>) -> Self {
        self.width = given(w).map(|w| w.max(1.0));
        self.height = match h.into() {
            Len::Px(v) if !v.is_finite() => Len::Auto,
            h => h,
        };
        self
    }
    /// The user cannot make it smaller than this.
    pub fn min_size(mut self, w: f32, h: f32) -> Self {
        self.min = Some(vec2(finite(w), finite(h)).max(Vec2::ZERO));
        self
    }
    /// It never gets larger than this, whatever is in it.
    pub fn max_size(mut self, w: f32, h: f32) -> Self {
        let px = |v: f32| if v.is_nan() { f32::INFINITY } else { v.max(1.0) };
        self.max = vec2(px(w), px(h));
        self
    }
    /// Whether its edges and corners can be pulled. On unless set.
    pub fn resizable(mut self, on: bool) -> Self {
        self.resizable = on;
        self
    }
    /// Whether it can be carried around by its header. On unless set.
    pub fn draggable(mut self, on: bool) -> Self {
        self.draggable = on;
        self
    }
    /// Also carry it by everything in it that has no use for a drag itself.
    pub fn drag_anywhere(mut self) -> Self {
        (self.draggable, self.anywhere) = (true, true);
        self
    }
    /// Let go this close to an edge or a corner, it moves right there. 24 unless set; 0 turns it
    /// off.
    pub fn snap(mut self, distance: f32) -> Self {
        self.snap = finite(distance).max(0.0);
        self
    }
    /// `false`: it may be pushed out of the window as far as something is left to grab it by.
    pub fn keep_inside(mut self, on: bool) -> Self {
        self.inside = on;
        self
    }
    /// A double click on the header, or the button in it, makes it small. The same brings a
    /// header back; a bubble opens with one click.
    pub fn collapsible(mut self, to: FloatCollapse) -> Self {
        self.collapse = Some(to);
        self
    }
    /// Begin small. Needs [`collapsible`](Self::collapsible).
    pub fn start_collapsed(mut self, on: bool) -> Self {
        self.collapsed = on;
        self
    }
    /// The round button in the corner, and Escape while the panel has the focus. On unless set.
    pub fn closable(mut self, on: bool) -> Self {
        self.closable = on;
        self
    }
    /// Something of your own in the header, after the title: a switch, a menu, tabs.
    pub fn header(mut self, f: impl FnOnce(&mut Ui) + 'a) -> Self {
        self.header = Some(Box::new(f));
        self
    }
    /// A row at the bottom that stays while the content scrolls.
    pub fn footer(mut self, f: impl FnOnce(&mut Ui) + 'a) -> Self {
        self.footer = Some(Box::new(f));
        self
    }
    /// Arrange the content, for example `.content(|s| s.gap(20.0))`.
    pub fn content(mut self, f: impl FnOnce(Style) -> Style) -> Self {
        self.content = f(self.content);
        self
    }
    /// Space around the content, 16 unless set. The header has its own.
    pub fn padding(mut self, e: impl Into<Edges>) -> Self {
        self.padding = Some(e.into());
        self
    }
    pub fn radius(mut self, r: f32) -> Self {
        self.radius = Some(finite(r).max(0.0));
        self
    }
    /// Your own material instead of the one of everything that floats.
    pub fn glass(mut self, g: Glass) -> Self {
        self.glass = Some(g);
        self
    }
    /// Make it, and everything in it, of another material than the rest, for example
    /// [`Material::CLEAN`]. See [`Styled::material`](crate::style::Styled::material).
    pub fn material(mut self, m: impl Into<Material>) -> Self {
        self.material = Some(m.into());
        self
    }
    /// Put it on the desktop, above the windows of all programs, instead of into this window. It
    /// stays there while the window is hidden. For more choices, like glass that bends what is
    /// behind it, show it in a [`DesktopLayer`] of your own.
    pub fn on_desktop(mut self, on: bool) -> Self {
        self.desktop = on;
        self
    }
    /// Draw above overlays of lower priority: 6 unless set. Dialogs begin at 10.
    pub fn priority(mut self, p: i32) -> Self {
        self.priority = p;
        self
    }

    /// Call it in every frame, also while it is closed, so that it can fade out. The user closes
    /// it by setting `open` to `false`.
    pub fn show<R>(mut self, ui: &mut Ui, open: &mut bool, f: impl FnOnce(&mut Ui) -> R) -> FloatingPanelResponse<R> {
        if let Some(m) = self.material.take() {
            return ui.with_material(m, |ui| self.show(ui, open, f));
        }
        let id = self.id.unwrap_or_else(|| ui.make_id(("floating-panel", &self.title)));
        if std::mem::take(&mut self.desktop) {
            return DesktopLayer::new(id).show(ui, |ui| self.id(id).show(ui, open, f));
        }
        let (panel, head, body, foot) = (id.with("panel"), id.with("header"), id.with("body"), id.with("footer"));
        let mut s: PanelState = ui.state(id);
        let mut out = FloatingPanelResponse { rect: Rect::ZERO, collapsed: s.folded, moved: false, resized: false, closed: false, inner: None };

        // --- Focus ---
        let focus = ui.focused();
        let focused = focus.is_some_and(|f| is_inside(ui, f, id));
        if !focused {
            s.before = focus;
        }
        if *open && focused && self.closable && ui.escape_pressed(id) {
            (*open, out.closed) = (false, true);
        }
        if !*open && focused && s.focused {
            // Nothing in here keeps the keyboard.
            match s.before.filter(|b| ui.can_focus(*b)) {
                Some(b) => ui.focus(b),
                None => ui.clear_focus(),
            }
        }
        let raise = ui.pressed_inside(id) || (focused && !s.focused);
        s.focused = focused && *open;

        // --- In and out ---
        if ui.rect_of(id).is_none() {
            // Opened just now, or not shown for a while.
            (s.carry.held, s.grab) = (None, None);
            if *open {
                ui.set_animation(id.with("presence"), 0.0);
            }
        }
        let Some(v) = ui.presence(id, *open, Spring::new(0.40, 0.74)) else {
            ui.set_state(id, s);
            return out;
        };

        // --- Sizes ---
        let sf = ui.scale_factor();
        let area = free_area(ui, self.margin);
        let bubble = self.collapse == Some(FloatCollapse::Bubble);
        let bare = self.title.is_empty() && self.icon.is_none() && self.header.is_none() && !self.closable && self.collapse.is_none();
        let scale = row_scale(ui);
        let top = if bare { STRIP } else { HEADER } * scale;
        // A width that was given does not have to give way to a larger theme.
        let lowest = (140.0 * scale).min(self.width.map_or(f32::INFINITY, |w| w.max(140.0)));
        let min = self.min.unwrap_or(vec2(lowest, 0.0));
        let least = vec2(min.x.max(if bare { 40.0 } else { 96.0 } * scale), min.y.max(top));
        let most = self.max.min(area.size());
        let fit = |v: f32, lo: f32, hi: f32| v.min(hi).max(lo.min(hi)).max(1.0);
        let mut content = ui.rect_of(body).map(|_| top + ui.content_size_of(body).y + ui.rect_of(foot).map_or(0.0, |r| r.h));
        let resized = s.scale > 0.0 && s.scale != scale;
        if resized {
            // What the user pulled it to gets larger or smaller with what is in it, unless the
            // program has chosen the size it began with.
            let by = scale / s.scale;
            if self.width.is_none() {
                s.width = s.width.map(|v| v * by);
            }
            if self.height == Len::Auto {
                s.height = s.height.map(|v| v * by);
            }
            (content, s.natural) = (content.map(|v| v * by), s.natural.map(|v| v * by));
        }
        s.scale = scale;
        // Every edge is rounded to whole pixels, so on the way the sum is now one and now another.
        let rounding = 2.1 / sf;
        s.natural = content.map(|n| s.natural.filter(|old| *old > n && old - n < rounding).unwrap_or(n)).or(s.natural);
        let height = s.height.or(match self.height {
            Len::Px(h) => Some(h),
            Len::Pct(k) => Some(finite(k) * area.h),
            Len::Auto => None,
        });
        let known = height.is_some() || s.natural.is_some();
        let goal = |s: &PanelState| {
            let h = s.height.or(height).or(s.natural).unwrap_or(top + 120.0 * scale);
            whole(vec2(fit(s.width.or(self.width).unwrap_or(280.0 * scale), least.x, most.x), fit(h, least.y, most.y)), sf)
        };
        let mut size = goal(&s);
        let small = if bubble { Vec2::splat(BUBBLE * scale) } else { whole(vec2(size.x, top), sf) };
        // The box it has to stay in. Of a panel that may leave the window, enough stays to grab it.
        let room = |size: Vec2| {
            let (x, y) = if self.inside { (0.0, 0.0) } else { ((size.x - 72.0 * scale).max(0.0), (size.y - top).max(0.0)) };
            rect(area.x - x, area.y, area.w + x * 2.0, area.h + y)
        };
        // What is left of an open panel at `o`.
        let on_floor = |r: Rect| r.bottom() > area.bottom() - 0.6 && r.y > area.y + 0.6;
        let shrunk = |o: Rect| {
            let r = Rect::from_min_size(o.min(), small);
            if bubble {
                to_side(rect(o.center().x - small.x * 0.5, o.y, small.x, small.y), area)
            } else if on_floor(o) {
                // It lies on the bottom edge and stays there.
                rect(o.x, o.bottom() - small.y, r.w, r.h)
            } else {
                r
            }
        };
        let first = !s.placed;
        if first {
            let spot = match self.at {
                Some(p) => Spot::of(put_into(Rect::from_min_size(p, size), room(size)), area),
                None => Spot { side: self.place.side(), way: Vec2::ZERO },
            };
            // Where it belongs is only known together with its height.
            s.placed = known;
            s.folded = self.collapsed && self.collapse.is_some();
            (s.open_at, s.carry.spot) = (spot, spot);
            if s.folded {
                s.carry.spot = Spot::of(put_into(shrunk(spot.at(size, area)), area), area);
            }
        }
        if self.collapse.is_none() && s.folded {
            (s.folded, s.carry.spot) = (false, s.open_at);
        }

        // --- What the user does ---
        let ball = s.folded && bubble;
        let on = *open;
        // A finger that scrolls the content must not carry the panel along.
        let drag = if ui.hidden_in(body).y > 0.0 { Sense::DRAG_HELD } else { Sense::DRAG };
        let r = ui.interact(panel, match (ball, self.draggable) {
            (true, true) => Sense::CLICK | Sense::DRAG,
            (true, false) => Sense::CLICK,
            (false, _) if self.anywhere => Sense::FOCUS | drag,
            _ => Sense::FOCUS,
        });
        let h = ui.interact(head, if self.draggable { Sense::TAP | Sense::DRAG } else { Sense::TAP });
        let mut fold = self.collapse.is_some() && on && (if ball { r.clicked } else { h.double_clicked });
        let fold_k = ui.animate_px(id.with("fold"), if s.folded { 1.0 } else { 0.0 }, Spring::new(0.42, 0.78), 300.0).clamp(-0.05, 1.05);
        let off = Carry::off(ui, id);

        let shape = |s: &PanelState, size: Vec2| if s.folded { (small, room(small)) } else { (size, room(size)) };
        let (now_size, now_room) = shape(&s, size);
        let now = s.carry.rest(now_size, area, now_room, sf).translate(off);
        let hand = Response { drag_started: r.drag_started || h.drag_started, dragged: r.dragged || h.dragged, drag_stopped: r.drag_stopped || h.drag_stopped, drag_delta: r.drag_delta + h.drag_delta, ..h };
        let near = self.snap;
        let land = |g: Rect| {
            let g = put_into(g, now_room);
            if ball {
                return to_side(g, area);
            }
            let edge = |p: f32, lo: f32, hi: f32| {
                let (a, b) = ((p - lo).abs(), (p - hi).abs());
                if a.min(b) > near { p } else if a <= b { lo } else { hi }
            };
            rect(edge(g.x, area.x, area.right() - g.w), edge(g.y, area.y, area.bottom() - g.h), g.w, g.h)
        };
        out.moved = on && s.carry.drag(ui, id, &hand, now, area, now_room, land);
        if hand.dragged {
            ui.set_cursor(CursorIcon::Grabbing);
        }

        // --- Edges ---
        let edge_id = |i: usize| id.with(("edge", i));
        let (mut hot, mut pulled) = (0.0f32, false);
        if self.resizable && on && !s.folded {
            for (i, (dx, dy)) in EDGES.into_iter().enumerate() {
                let e = ui.interact(edge_id(i), Sense::DRAG);
                if e.hovered || e.pressed {
                    ui.set_cursor(match (dx, dy) {
                        (_, 0.0) => CursorIcon::ResizeH,
                        (0.0, _) => CursorIcon::ResizeV,
                        _ => CursorIcon::Move,
                    });
                    if (dx, dy) == (1.0, 1.0) {
                        hot = 1.0;
                    }
                }
                if e.drag_started {
                    // It may still have been on its way.
                    s.carry.send(ui, id, now.min(), now, area, Vec2::ZERO);
                    s.grab = Some((now, Vec2::ZERO));
                }
                let Some((from, way)) = s.grab.filter(|_| e.dragged || e.drag_stopped) else { continue };
                let way = way + e.drag_delta;
                (s.grab, pulled) = (Some((from, way)), e.dragged);
                let free = |d: f32, lo: f32, hi: f32, a: f32, b: f32| if d > 0.0 { hi - a } else { b - lo };
                let w = if dx == 0.0 { from.w } else { fit(from.w + way.x * dx, least.x, most.x.min(free(dx, area.x, area.right(), from.x, from.right()))) };
                let hgt = if dy == 0.0 { from.h } else { fit(from.h + way.y * dy, least.y, most.y.min(free(dy, area.y, area.bottom(), from.y, from.bottom()))) };
                let new = whole(vec2(w, hgt), sf);
                let r = rect(if dx < 0.0 { from.right() - new.x } else { from.x }, if dy < 0.0 { from.bottom() - new.y } else { from.y }, new.x, new.y);
                s.width = if dx == 0.0 { s.width } else { Some(new.x) };
                s.height = if dy == 0.0 { s.height } else { Some(new.y) };
                s.carry.spot = Spot::of(r, area);
                out.resized = true;
            }
        }
        if !pulled {
            s.grab = None;
        }
        if on && r.focused && s.carry.held.is_none() {
            for (key, d) in ARROWS {
                if self.draggable && ui.consume_key(Modifiers::NONE, key) {
                    let to = nudged(s.carry.rest(now_size, area, now_room, sf), d, ball, area);
                    s.carry.send(ui, id, now.min(), put_into(to, now_room), area, Vec2::ZERO);
                    out.moved = true;
                }
                if self.resizable && !s.folded && ui.consume_key(Modifiers::SHIFT, key) {
                    if d.x != 0.0 {
                        s.width = Some(fit(size.x + d.x, least.x, most.x));
                    } else {
                        s.height = Some(fit(size.y + d.y, least.y, most.y));
                    }
                    out.resized = true;
                }
            }
        }
        size = goal(&s);

        // --- What it looks like now ---
        // Its content may grow with a spring, but an edge that is pulled follows the hand.
        let (wide, high) = (id.with("w"), id.with("h"));
        if first || !known || s.grab.is_some() || resized || s.area != area.size() || ui.rect_of(id).is_none() {
            ui.set_animation(wide, size.x);
            ui.set_animation(high, size.y);
        }
        s.area = area.size();
        let soft = Spring::new(0.30, 0.95);
        let grown = vec2(ui.animate_px(wide, size.x, soft, 1.0), ui.animate_px(high, size.y, soft, 1.0)).max(Vec2::ONE);
        let open_rect = |s: &PanelState, size: Vec2| {
            let c = if s.folded { Carry { spot: s.open_at, ..Default::default() } } else { s.carry.clone() };
            c.rest(size, area, room(size), sf)
        };
        let small_rect = |s: &PanelState| match s.folded {
            true => s.carry.rest(small, area, area, sf),
            false if fold_k != 0.0 => Carry { spot: s.small_at, ..Default::default() }.rest(small, area, area, sf),
            false => put_into(shrunk(open_rect(s, size)), area),
        };
        if s.folded && out.moved {
            // Opened again it is where the small one was carried to.
            let c = small_rect(&s);
            let docked = !bubble && on_floor(c);
            let x = if bubble && s.carry.spot.side.x > 0.5 { c.right() - size.x } else { c.x };
            s.open_at = Spot::of(put_into(rect(x, if docked { c.bottom() - size.y } else { c.y }, size.x, size.y), area), area);
        }
        let (a, b) = (open_rect(&s, grown), small_rect(&s));
        let shape = if fold_k == 1.0 { b } else { a.lerp(&b, fold_k) }.translate(Carry::off(ui, id));
        let side = s.carry.spot.side;
        let shape = steady(shape, side, sf);
        let rest = if s.folded { b } else { open_rect(&s, size) };
        (out.rect, out.collapsed) = (rest, s.folded);
        let docked = on_floor(rest);

        // --- Drawing ---
        let t = ui.theme();
        let k = fold_k.clamp(0.0, 1.0);
        let lift = ui.animate_bool(id.with("lift"), s.carry.held.is_some(), Spring::new(0.3, 0.9)).clamp(0.0, 1.0);
        let m = if ball { PressMotion::new(ui, &r) } else { PressMotion { hover: 0.0, press: 0.0, scale: 1.0 } };
        let mut glass = m.light(self.glass.unwrap_or(Glass { shadow_blur: 44.0, shadow_y: 16.0, ..t.glass_overlay }));
        glass.shadow_blur += lift * 18.0;
        glass.shadow_y += lift * 9.0;
        let radius = self.radius.unwrap_or(t.radius_lg);
        let round = if bubble { lerp(radius, BUBBLE * scale * 0.5, k) } else { radius };
        let state = GlassState { amount: v, touch: ball.then(|| (r.pointer.unwrap_or_default(), 0.25 * m.hover + 0.5 * m.press)) };
        let origin = side.lerp(Vec2::splat(0.5), k);
        let mut n = Node::new(panel, Style::row().size(shape.w, shape.h).absolute(Some(rest.x), Some(rest.y), None, None))
            .glass(glass, round, state)
            .opacity(if known { (v * 1.7).min(1.0) } else { 0.0 })
            .scale((0.88 + 0.12 * v) * m.scale)
            .origin(origin.x, origin.y)
            .offset(shape.min() - rest.min());
        if !known {
            ui.request_repaint();
        }
        let grip = if self.resizable { smooth(0.4, 0.0, k) * v.min(1.0) } else { 0.0 };
        let hot = ui.animate(id.with("grip"), hot, Spring::SMOOTH).clamp(0.0, 1.0);
        let (ink, ring) = (t.text.fade(0.20 + 0.50 * hot), r.focus_visible.then_some(t.focus));
        n = n.paint_over(move |p, r| {
            if grip > 0.0 {
                corner_mark(p, r, round, scale, hot, ink.fade(grip));
            }
            if let Some(c) = ring {
                focus_ring(p, r, round, c);
            }
        });
        // On the way to a bubble everything shrinks together, and the icon of the header flies into
        // its middle.
        let fit = if bubble && k > 0.0 { (shape.w / size.x).max(shape.h / size.y).min(1.0) } else { 1.0 };
        let flies = bubble && k > 0.0 && self.icon.is_some() && !bare;
        let icon_at = ICON_AT * scale;
        let lead = if side.x > 0.5 { shape.w - (size.x - icon_at.x) * fit } else { icon_at.x * fit };
        let sign = match k {
            _ if !bubble || k <= 0.0 => None,
            _ if flies => {
                // Not before the title beside it has begun to fade.
                let go = smooth(0.2, 1.0, k);
                Some((vec2(lerp(lead, shape.w * 0.5, go), lerp(icon_at.y * fit, shape.h * 0.5, go)), lerp(18.0 * scale * fit, 24.0 * scale, go), t.focus.lerp(t.text, go), 1.0))
            }
            _ => {
                let seen = smooth(0.35, 0.9, k);
                Some((shape.size() * 0.5, 24.0 * scale * (0.6 + 0.4 * seen), t.text, seen))
            }
        };
        let label = if self.title.is_empty() { ui.tr("Panel") } else { self.title.clone() };
        if ball {
            if r.hovered {
                ui.set_cursor(CursorIcon::Pointer);
            }
            ui.describe(panel, Semantics::new(Role::Button, &*label).expanded(false));
        } else {
            ui.describe(panel, Semantics::new(Role::Dialog, &*label));
        }

        let mut layer = Node::new(id, Style::row()).overlay(Placement::Fill).priority(self.priority).rank(rank(ui, id, raise)).inert(!*open);
        if focused && self.closable && *open && ui.has_keyboard() {
            layer = layer.dismissable();
        }
        let icon = self.icon;
        let mut close = false;
        out.inner = ui.add(layer, |ui| {
            ui.add(n, |ui| {
                let fill = || Style::row().absolute(Some(0.0), Some(0.0), Some(0.0), Some(0.0));
                let inner = ui.add(Node::new(id.with("clip"), fill()).clip(round), |ui| {
                    if bubble && k >= 0.97 && known {
                        return None;
                    }
                    // Words stay where they are while the glass gets smaller around them.
                    let (left, right) = if side.x > 0.5 { (None, Some(0.0)) } else { (Some(0.0), None) };
                    let frame = Style::column().size(size.x, size.y).absolute(left, Some(0.0), right, None);
                    let seen = if bubble { smooth(0.62, 0.05, k) } else { 1.0 };
                    ui.add(Node::new(id.with("frame"), frame).opacity(seen).scale(fit).origin(if side.x > 0.5 { 1.0 } else { 0.0 }, 0.0).inert(ball), |ui| {
                        if bare {
                            let bar = t.text_tertiary.fade(0.8 + 0.4 * lift);
                            ui.leaf(Node::new(head, Style::row().height(top).shrink(0.0)).paint(move |p, r| p.rect(Rect::from_center_size(r.center(), vec2(36.0, 4.5) * scale), Radii::PILL, bar)));
                        } else {
                            let buttons = self.closable as u32 + self.collapse.is_some() as u32;
                            let style = Style::row().gap(9.0 * scale).padding((16.0 * scale, 0.0, if buttons > 0 { 10.0 } else { 16.0 } * scale, 0.0)).height(top).shrink(0.0);
                            ui.add(Node::new(head, style), |ui| {
                                if let Some(i) = icon {
                                    ui.with_scope(id.with("sign"), |ui| icon_node(ui, i, 18.0 * scale, if flies { Color::TRANSPARENT } else { t.focus }));
                                }
                                let title = id.with("title");
                                if !self.title.is_empty() {
                                    ui.describe(title, Semantics::new(Role::Heading, &*self.title));
                                }
                                let grow = if self.header.is_some() { Style::row().min_width(0.0) } else { Style::row().grow(1.0) };
                                ui.text_node(title, grow, TextSpec::new(self.title.clone(), t.body_strong.clone()).ellipsis(), t.text);
                                if let Some(f) = self.header {
                                    let own = Style::row().grow(1.0).gap(8.0 * scale).justify(Justify::End);
                                    ui.add(Node::new(id.with("own"), own), |ui| ui.with_scope(head, f));
                                }
                                if buttons > 0 {
                                    ui.add(Node::new(id.with("buttons"), Style::row().gap(4.0 * scale).shrink(0.0)), |ui| {
                                        if self.collapse.is_some() {
                                            let (i, turn) = if bubble { (icons::MINUS, 0.0) } else { (icons::CHEVRON_UP, PI * if docked { 1.0 - k } else { k }) };
                                            fold |= round_button(ui, id.with("fold-button"), i, if s.folded { "Expand" } else { "Collapse" }, turn);
                                        }
                                        close = self.closable && round_button(ui, id.with("close"), icons::CLOSE, "Close", 0.0);
                                    });
                                }
                            });
                        }
                        if k >= 0.97 && !bubble && known {
                            return None;
                        }
                        let below = Style::column().grow(1.0);
                        ui.add(Node::new(id.with("below"), below).opacity(smooth(0.9, 0.0, k)).inert(s.folded), |ui| {
                            let below = if self.footer.is_some() { 12.0 } else { 16.0 };
                            let pad = self.padding.unwrap_or(Edges::new(16.0 * scale, if bare { 0.0 } else { 4.0 * scale }, 16.0 * scale, below * scale));
                            let area = ScrollArea::vertical().id(body).content(|_| self.content.padding(pad));
                            let inner = ui.with_scope(id, |ui| area.show(ui, f));
                            if let Some(f) = self.footer {
                                let line = t.separator;
                                let style = Style::row().gap(8.0 * scale).justify(Justify::End).padding((12.0 * scale, 10.0 * scale, 12.0 * scale, 12.0 * scale)).shrink(0.0);
                                let n = Node::new(foot, style).paint(move |p, r| p.rect(rect(r.x, r.y, r.w, 1.0 / p.scale_factor()), 0.0, line));
                                ui.add(n, |ui| ui.with_scope(foot, f));
                            }
                            Some(inner)
                        })
                    })
                });
                if let Some((at, px, c, seen)) = sign {
                    let i = icon.unwrap_or(icons::WINDOW);
                    ui.leaf(Node::new(id.with("sign"), fill()).opacity(seen).paint(move |p, r| p.icon(i, Rect::from_center_size(r.min() + at, Vec2::splat(px)), c)));
                }
                if self.resizable && !s.folded {
                    for (i, (dx, dy)) in EDGES.into_iter().enumerate() {
                        ui.leaf(Node::new(edge_id(i), edge_style(dx, dy, shape.size(), scale)));
                    }
                }
                inner
            })
        });
        if close {
            (*open, out.closed) = (false, true);
        }

        // --- Small and large again ---
        if fold && on {
            if s.folded {
                (s.small_at, s.carry.spot) = (s.carry.spot, s.open_at);
            } else {
                s.open_at = s.carry.spot;
                s.carry.spot = Spot::of(b, area);
            }
            s.folded = !s.folded;
            if s.folded && bubble && focused {
                // What had it goes away with the rest.
                ui.focus(panel);
            }
            ui.request_repaint();
        }
        if out.closed {
            ui.request_repaint();
        }
        ui.set_state(id, s);
        out
    }
}

/// A round button in the header of a panel.
fn round_button(ui: &mut Ui, id: Id, icon: Icon, label: &str, turn: f32) -> bool {
    let t = ui.theme();
    let k = row_scale(ui);
    let r = ui.interact(id, Sense::CLICK);
    ui.describe(id, Semantics::new(Role::Button, label));
    if r.hovered {
        ui.set_cursor(CursorIcon::Pointer);
    }
    let m = PressMotion::new(ui, &r);
    let fill = t.fill.lerp(t.fill_hover, m.hover).lerp(t.fill_pressed, m.press);
    let (ink, ring) = (t.text_secondary.lerp(t.text, m.hover), r.focus_visible.then_some(t.focus));
    ui.leaf(Node::new(id, Style::row().size(28.0 * k, 28.0 * k).shrink(0.0)).scale(m.scale).paint(move |p, r| {
        let c = r.centered_square(24.0 * k);
        p.rect(c, Radii::PILL, fill);
        p.icon_rotated(icon, r.centered_square(14.0 * k), ink, turn);
        if let Some(f) = ring {
            focus_ring(p, c, Radii::PILL, f);
        }
    }));
    r.clicked
}

/// The part of an edge or a corner that can be grabbed, half inside and half outside. In a corner
/// it reaches as far in as the mark does at the scale `k`, and leaves the buttons beside it free.
fn edge_style(dx: f32, dy: f32, size: Vec2, k: f32) -> Style {
    let (out, thick, corner) = (5.0, 10.0, 5.0 + 13.0 * k);
    let along = |d: f32, len: f32| match d {
        d if d < 0.0 => (-out, thick),
        d if d > 0.0 => (len + out - thick, thick),
        _ => (corner - out, (len - (corner - out) * 2.0).max(0.0)),
    };
    let ((mut x, mut w), (mut y, mut h)) = (along(dx, size.x), along(dy, size.y));
    if dx != 0.0 && dy != 0.0 {
        (w, h) = (corner, corner);
        x = if dx < 0.0 { -out } else { size.x + out - corner };
        y = if dy < 0.0 { -out } else { size.y + out - corner };
    }
    Style::row().size(w, h).absolute(Some(x), Some(y), None, None)
}

/// A short arc inside the bottom right corner: here the panel can be made larger.
fn corner_mark(p: &mut Painter, r: Rect, radius: f32, k: f32, hot: f32, color: Color) {
    let radius = radius.min(r.w * 0.5).min(r.h * 0.5).max(10.0 * k);
    let c = r.max() - Vec2::splat(radius);
    let sweep = 0.72 + 0.34 * hot;
    p.arc(c, radius - 5.0 * k, (2.0 + 0.5 * hot) * k, FRAC_PI_4 - sweep * 0.5, sweep, color);
}

// --- Button --------------------------------------------------------------------

#[derive(Clone, Copy, Debug)]
enum ButtonLook {
    Glass(Option<Glass>),
    Tinted(Option<Color>),
}

#[derive(Clone, Default)]
struct ButtonState {
    placed: bool,
    carry: Carry,
    open: bool,
    /// The actions come out at the top.
    up: bool,
    /// Some of them are still on their way back.
    out: bool,
    /// Somebody has to do with it, and when that was so the last time.
    used: bool,
    busy: f64,
}

/// Seconds until a button that nobody uses gets out of the way.
const IDLE: f64 = 1.6;

/// A round button that floats above the content, for the one thing people do most.
///
/// It can be carried around, also with the arrow keys, and comes to rest at the nearest side.
/// With [`action`](FloatingButton::action)s in it, a click lets them bud off like drops of liquid.
/// Call it in every frame, anywhere: it does not take part in the layout.
///
/// ```no_run
/// # use synex_ui::prelude::*;
/// # fn demo(ui: &mut Ui) {
/// let new = FloatingButton::new(icons::PLUS, "New")
///     .prominent()
///     .action(icons::EDIT, "Note")
///     .action(icons::CAMERA, "Photo")
///     .show(ui);
/// if new.picked == Some(0) {
///     // write a note
/// }
/// if FloatingButton::new(icons::CHAT, "Help").place(FloatPlace::BottomLeft).half_hidden(true).show(ui).clicked() {
///     // open the chat
/// }
/// # }
/// ```
pub struct FloatingButton {
    icon: Icon,
    label: Arc<str>,
    extended: bool,
    place: FloatPlace,
    margin: Edges,
    size: ControlSize,
    draggable: bool,
    snap: bool,
    half_hidden: bool,
    idle: f32,
    visible: bool,
    badge: Option<Badge>,
    progress: Option<f32>,
    look: ButtonLook,
    material: Option<Material>,
    desktop: bool,
    actions: Vec<(Icon, Arc<str>)>,
    priority: i32,
    id: Option<Id>,
}

/// What happened to a [`FloatingButton`].
#[derive(Clone, Copy, Debug)]
pub struct FloatingButtonResponse {
    /// The button itself.
    pub response: Response,
    /// The action the user chose.
    pub picked: Option<usize>,
    /// Its actions are out.
    pub open: bool,
    /// Where it lies, or comes to rest.
    pub rect: Rect,
}

impl FloatingButtonResponse {
    /// It was clicked. Moving it does not count.
    pub fn clicked(&self) -> bool {
        self.response.clicked
    }
}

impl FloatingButton {
    /// Only the icon is shown, unless the button is [`extended`](Self::extended).
    pub fn new(icon: Icon, label: impl Into<Arc<str>>) -> Self {
        FloatingButton {
            icon,
            label: label.into(),
            extended: false,
            place: FloatPlace::BottomRight,
            margin: Edges::all(20.0),
            size: ControlSize::Medium,
            draggable: false,
            snap: true,
            half_hidden: false,
            idle: 1.0,
            visible: true,
            badge: None,
            progress: None,
            look: ButtonLook::Glass(None),
            material: None,
            desktop: false,
            actions: Vec::new(),
            priority: 7,
            id: None,
        }
    }
    /// Show the label beside the icon. It flows open and closed, for example while scrolling.
    pub fn extended(mut self, on: bool) -> Self {
        self.extended = on;
        self
    }
    /// Where it lies, or where it begins when it can be dragged. Bottom right unless set.
    pub fn place(mut self, p: FloatPlace) -> Self {
        self.place = p;
        self
    }
    /// Distance from the edges of the window, 20 unless set.
    pub fn margin(mut self, m: impl Into<Edges>) -> Self {
        self.margin = m.into();
        self
    }
    /// 40, 56 or 72 pixels.
    pub fn control_size(mut self, s: ControlSize) -> Self {
        self.size = s;
        self
    }
    pub fn small(self) -> Self {
        self.control_size(ControlSize::Small)
    }
    pub fn large(self) -> Self {
        self.control_size(ControlSize::Large)
    }
    /// Let the user carry it to another place. Off unless set.
    pub fn draggable(mut self, on: bool) -> Self {
        self.draggable = on;
        self
    }
    /// Whether it goes to the nearest side when it is let go. On unless set.
    pub fn snap(mut self, on: bool) -> Self {
        self.snap = on;
        self
    }
    /// Slip halfway out of the window when nobody uses it, and come back when the pointer is near.
    pub fn half_hidden(mut self, on: bool) -> Self {
        self.half_hidden = on;
        self
    }
    /// How much of it can be seen while nobody uses it: 1 unless set.
    pub fn idle_opacity(mut self, o: f32) -> Self {
        self.idle = if o.is_finite() { o.clamp(0.1, 1.0) } else { 1.0 };
        self
    }
    /// Shrinks away and pops up again.
    pub fn visible(mut self, on: bool) -> Self {
        self.visible = on;
        self
    }
    /// A number or a dot on its corner: `Badge::count(3)`, `Badge::dot()`.
    pub fn badge(mut self, b: Badge) -> Self {
        self.badge = Some(b);
        self
    }
    /// A ring around it that closes as the work goes on, 0 to 1. `None` takes it away.
    pub fn progress(mut self, p: impl Into<Option<f32>>) -> Self {
        self.progress = p.into().map(|p| finite(p).clamp(0.0, 1.0));
        self
    }
    /// Glass tinted with the accent colour.
    pub fn prominent(mut self) -> Self {
        self.look = ButtonLook::Tinted(None);
        self
    }
    /// Glass in your own colour.
    pub fn tinted(mut self, c: Color) -> Self {
        self.look = ButtonLook::Tinted(Some(c));
        self
    }
    /// Your own material.
    pub fn glass(mut self, g: Glass) -> Self {
        self.look = ButtonLook::Glass(Some(g));
        self
    }
    /// Make it, and everything in it, of another material than the rest, for example
    /// [`Material::CLEAN`]. See [`Styled::material`](crate::style::Styled::material).
    pub fn material(mut self, m: impl Into<Material>) -> Self {
        self.material = Some(m.into());
        self
    }
    /// Put it on the desktop, above the windows of all programs, instead of into this window. It
    /// stays there while the window is hidden, so that a click can bring the window back. For
    /// more choices show it in a [`DesktopLayer`] of your own.
    pub fn on_desktop(mut self, on: bool) -> Self {
        self.desktop = on;
        self
    }
    /// Add an action. The first one ends up closest to the button; at most twelve are shown, fewer
    /// in a small window.
    pub fn action(mut self, icon: Icon, label: impl Into<Arc<str>>) -> Self {
        self.actions.push((icon, label.into()));
        self
    }
    /// Draw above overlays of lower priority: 7 unless set. Dialogs begin at 10.
    pub fn priority(mut self, p: i32) -> Self {
        self.priority = p;
        self
    }
    /// Buttons are told apart by their labels. Give them ids when those change.
    pub fn id(mut self, id: Id) -> Self {
        self.id = Some(id);
        self
    }

    /// Draw the button above everything around it.
    pub fn show(mut self, ui: &mut Ui) -> FloatingButtonResponse {
        if let Some(m) = self.material.take() {
            return ui.with_material(m, |ui| self.show(ui));
        }
        let id = self.id.unwrap_or_else(|| ui.make_id(("floating-button", &self.label)));
        if std::mem::take(&mut self.desktop) {
            return DesktopLayer::new(id).show(ui, |ui| self.id(id).show(ui));
        }
        let main = id.with("main");
        let (sf, now, win) = (ui.scale_factor(), ui.time(), ui.window_size());
        let t = ui.theme();
        let mut s: ButtonState = ui.state(id);
        let area = free_area(ui, self.margin);
        let (d, sign, font, pad) = match self.size {
            ControlSize::Small => (40.0, 18.0, 13.0, 13.0),
            ControlSize::Medium => (56.0, 24.0, 15.0, 18.0),
            ControlSize::Large => (72.0, 30.0, 17.0, 23.0),
        };
        let k = row_scale(ui);
        let (d, sign, font, pad) = (d * k, sign * k, font * k, pad * k);
        let (ball, gap) = (DROP * k, DROP_GAP * k);

        // --- Place ---
        let wanted = Spot { side: self.place.side(), way: Vec2::ZERO };
        if !s.placed {
            (s.placed, s.carry.spot) = (true, wanted);
        }
        if ui.rect_of(id).is_none() {
            // Not shown for a while, it begins like a new one.
            (s.busy, s.open, s.carry.held) = (now, false, None);
        }
        let r = ui.interact(main, if self.draggable { Sense::CLICK | Sense::DRAG } else { Sense::CLICK });
        let resting = ui.state::<bool>(id.with("idle"));
        let font = t.body_strong.clone().size(font);
        let full = (pad + sign + 10.0 * k + text_width(ui, &self.label, &font) + pad + 4.0 * k).min(area.w).max(d);
        let longer = self.extended && !s.open && !resting && !self.label.is_empty();
        let e = ui.animate_bool(id.with("extended"), longer, Spring::new(0.40, 0.80)).clamp(0.0, 1.08);
        let size = vec2(lerp(d, full, e), d);
        let goal = whole(vec2(if longer { full } else { d }, d), sf);
        let off = Carry::off(ui, id);
        let at = s.carry.rest(size, area, area, sf).translate(off);
        let mut moved = false;
        if self.draggable {
            let snap = self.snap;
            moved = s.carry.drag(ui, id, &r, at, area, area, |g| if snap { to_side(g, area) } else { g });
            if r.focus_visible && !s.open && !moved {
                for (key, d) in ARROWS {
                    if ui.consume_key(Modifiers::NONE, key) {
                        let to = nudged(s.carry.rest(size, area, area, sf), d, snap, area);
                        s.carry.send(ui, id, at.min(), put_into(to, area), area, Vec2::ZERO);
                        moved = true;
                    }
                }
            }
        } else if s.carry.spot != wanted {
            s.carry = Carry { spot: wanted, ..Default::default() };
            let to = s.carry.rest(size, area, area, sf);
            for (axis, off) in [("x", at.x - to.x), ("y", at.y - to.y)] {
                ui.set_animation(id.with(axis), off);
            }
        }
        let off = Carry::off(ui, id);
        let now_at = s.carry.rest(size, area, area, sf).translate(off);
        let held = s.carry.held.is_some();
        let side = s.carry.spot.side;

        // --- Actions ---
        if held || self.actions.is_empty() || !self.visible {
            s.open = false;
        }
        if !s.open && !s.out {
            s.up = now_at.center().y > win.y * 0.5;
        }
        let reach = if s.up { now_at.y } else { win.y - now_at.bottom() };
        self.actions.truncate(((reach / (ball + gap)).max(1.0) as usize).min(12));
        let n = self.actions.len();
        let (actions, picked) = if n > 0 { drop_input(ui, id, &r, if s.up { Side::Top } else { Side::Bottom }, n, &mut s.open) } else { (Vec::new(), None) };
        let v = drop_motion(ui, id, n, s.open);
        s.out = v.iter().any(|v| *v > 0.02);

        // --- Out of the way ---
        let free = vec2(if side.x > 0.5 { win.x - now_at.right() } else { now_at.x }, if side.y > 0.5 { win.y - now_at.bottom() } else { now_at.y });
        let close_to = |gap: f32, m: f32| gap < m.max(0.0) + 30.0;
        // The way out, if it is at a side at all.
        let out = if side.x != 0.5 && close_to(free.x, if side.x > 0.5 { self.margin.right } else { self.margin.left }) {
            vec2((free.x + d * 0.5) * (side.x * 2.0 - 1.0), 0.0)
        } else if side.y != 0.5 && close_to(free.y, if side.y > 0.5 { self.margin.bottom } else { self.margin.top }) {
            vec2(0.0, (free.y + d * 0.5) * (side.y * 2.0 - 1.0))
        } else {
            Vec2::ZERO
        };
        // All the way to the edge, or it would slip away again from under a pointer that rests there.
        let near = now_at.union(&now_at.translate(out)).expand(10.0);
        let near = !ui.is_modal_open() && ui.pointer().is_some_and(|p| near.contains(p));
        let hides = self.half_hidden || self.idle < 1.0;
        let used = r.hovered || r.pressed || r.focus_visible || near || held || s.open;
        if used || s.used || moved {
            s.busy = now;
        }
        s.used = used;
        let quiet = hides && now - s.busy >= IDLE;
        // The end of its use shows by itself, and until then there is nothing to wait for.
        if hides && !quiet && !used && self.visible {
            ui.request_repaint_after((IDLE - (now - s.busy)) as f32 + 0.01);
        }
        ui.set_state(id.with("idle"), quiet && self.half_hidden);
        let gone = ui.animate_bool(id.with("gone"), quiet, Spring::new(0.52, 0.82));
        let away = if self.half_hidden { out * gone } else { Vec2::ZERO };
        let seen = lerp(1.0, self.idle, gone.clamp(0.0, 1.0));

        // --- Drawing ---
        let on = ui.animate_bool(id.with("visible"), self.visible, if self.visible { Spring::new(0.42, 0.62) } else { Spring::new(0.24, 1.0) });
        let rest = s.carry.rest(goal, area, area, sf);
        let (open, up, out_now) = (s.open, s.up, s.out);
        ui.set_state(id, s);
        let out_r = FloatingButtonResponse { response: Response { changed: r.clicked || picked.is_some(), ..r }, picked, open, rect: rest };
        if on < 0.01 {
            return out_r;
        }
        let shape = steady(now_at, side, sf);
        let m = PressMotion::new(ui, &r);
        if r.hovered || held {
            ui.set_cursor(if held { CursorIcon::Grabbing } else { CursorIcon::Pointer });
        }
        let mut about = Semantics::new(Role::Button, &*self.label);
        if n > 0 {
            about = about.expanded(open);
        }
        if let Some(p) = self.progress {
            about = about.value(format!("{:.0}%", p * 100.0));
        }
        ui.describe(main, about);

        let accent = match self.look {
            ButtonLook::Tinted(c) => c.unwrap_or(t.accent),
            ButtonLook::Glass(_) => t.accent,
        };
        let (base, tint, ink) = match self.look {
            ButtonLook::Tinted(_) => (Glass { blur: 7.0, legibility: 0.8, shadow: t.glass_overlay.shadow, ..t.glass_control }, accent.with_alpha(0.82), accent.on_color()),
            ButtonLook::Glass(g) => {
                let g = g.unwrap_or(Glass { blur: t.glass_overlay.blur * 0.6, ..t.glass_overlay });
                (g, g.tint, t.text)
            }
        };
        let lift = ui.animate_bool(id.with("lift"), held, Spring::new(0.3, 0.9)).clamp(0.0, 1.0);
        let glass = m.light(Glass {
            refraction: base.refraction.min(26.0),
            bezel: base.bezel.min(15.0),
            shadow: base.shadow * 0.8,
            shadow_blur: base.shadow_blur.min(22.0) + 12.0 * lift,
            shadow_y: base.shadow_y.min(8.0) + 6.0 * lift,
            ..base
        });
        // It gets longer in the direction it flies, like a drop.
        let speed = if held { r.drag_delta / ui.dt().max(0.004) } else { vec2(ui.velocity(id.with("x")), ui.velocity(id.with("y"))) };
        let pulled = |v: f32| (v.abs() / 9000.0).min(0.12);
        let soft = Spring::new(0.30, 0.55);
        let long = vec2(ui.animate_px(id.with("long-x"), pulled(speed.x), soft, d), ui.animate_px(id.with("long-y"), pulled(speed.y), soft, d));
        let body = vec2(shape.w, d) * (m.scale * on.max(0.0)) * vec2(1.0 + long.x - long.y * 0.5, 1.0 + long.y - long.x * 0.5);

        // Where the drops come from: the round end at the side it keeps to.
        let mid = vec2(d * 0.5 + (shape.w - d) * side.x, d * 0.5);
        let dir = if up { -1.0 } else { 1.0 };
        let center = |i: usize| mid + vec2(0.0, dir * (d * 0.5 + gap + 2.0 * k + ball * 0.5 + i as f32 * (ball + gap)) * v[i]);
        let (mut blobs, mut inks, mut pull) = (Vec::with_capacity(n + 1), Vec::with_capacity(n), 0.0f32);
        for (i, a) in actions.iter().enumerate().filter(|(i, _)| v[*i] > 0.02) {
            pull = pull.max(drop_pull(v[i]));
            let (blob, ink) = drop(ui, a, v[i], center(i), self.actions[i].0, tint, accent);
            blobs.push(blob);
            inks.push(ink);
        }
        let whole_button = Rect::from_center_size(vec2(shape.w * 0.5, d * 0.5), body);
        blobs.push(Blob::new(whole_button, Radii::PILL).tint(tint));
        let turn = if n > 0 { ui.animate_bool(id.with("turn"), open, Spring::new(0.42, 0.66)) } else { 0.0 };
        let shown = ui.animate_bool(id.with("ring"), self.progress.is_some(), Spring::new(0.4, 0.7)).clamp(0.0, 1.2);
        let part = match self.progress {
            Some(p) => ui.animate_from(id.with("part"), 0.0, p, Spring::new(0.6, 0.9)),
            None => ui.animate(id.with("part"), 0.0, Spring::new(0.6, 0.9)),
        };
        let (merge, touch) = (lerp(8.0 * k, 34.0 * k, pull), r.pointer.map(|p| (p, 0.3 * m.hover)));
        let (icon, label) = (self.icon, self.label.clone());
        let line = ui.animate_color(id.with("ring-color"), if accent == t.accent { t.focus } else { accent }, Spring::SMOOTH);
        let track = t.text.fade(0.16);
        let aside = if out == Vec2::ZERO || !self.half_hidden { Vec2::ZERO } else { out.normalized() * (-0.23 * d * gone) };
        let small = if self.half_hidden { 1.0 - 0.14 * gone } else { 1.0 };
        let hold = Style::row().size(shape.w, d).absolute(Some(rest.x), Some(rest.y), None, None);
        let holder = Node::new(id, hold).offset(shape.min() - rest.min() + away).opacity(seen * (on * 1.6).clamp(0.0, 1.0));
        let fill = || Style::row().absolute(Some(0.0), Some(0.0), Some(0.0), Some(0.0));
        let ring = r.focus_visible.then_some(t.focus);

        let mut layer = Node::new(id.with("layer"), Style::row()).overlay(Placement::Fill).priority(self.priority).inert(!self.visible);
        if open {
            layer = layer.dismissable();
        }
        ui.add(layer, |ui| {
            ui.add(holder, |ui| {
                ui.leaf(Node::new(id.with("body"), fill()).raised().paint(move |p, r| {
                    let o = r.min();
                    let b = whole_button.translate(o);
                    if shown > 0.01 {
                        progress_ring(p, b, k, shown, part, (track, line));
                    }
                    let blobs: Vec<Blob> = blobs.into_iter().map(|b| Blob { rect: b.rect.translate(o), ..b }).collect();
                    p.glass_group(&blobs, merge, &glass, GlassState { amount: 1.0, touch });
                    inks.iter().for_each(|i| i.paint(p, o));
                    let near = b.h / d;
                    let x = lerp(d * 0.5, pad + sign * 0.5, e.min(1.0));
                    let c = Rect::from_center_size(vec2(b.x + x * b.w / r.w, b.center().y) + aside, Vec2::splat(sign * near * small));
                    if icon == icons::PLUS || turn == 0.0 {
                        p.icon_rotated(icon, c, ink, FRAC_PI_4 * turn);
                    } else {
                        let k = turn.clamp(0.0, 1.0);
                        p.icon_rotated(icon, c, ink.fade(1.0 - k), FRAC_PI_4 * turn);
                        p.icon_rotated(icons::CLOSE, c, ink.fade(k), FRAC_PI_4 * (turn - 1.0));
                    }
                    let words = smooth(0.3, 0.95, e);
                    if words > 0.0 {
                        p.with_clip(b, Radii::PILL, |p| {
                            let l = p.layout_text(&TextSpec::new(label, font).ellipsis(), Some((full - pad * 2.0 - sign - 13.0 * k).max(1.0)));
                            p.text(&l, vec2(r.x + pad + sign + 10.0 * k, b.center().y - l.size.y * 0.5), ink.fade(words));
                        });
                    }
                }));
                if out_now {
                    let labels = self.actions.iter().enumerate().map(|(i, a)| (center(i), v[i], a.1.clone())).collect();
                    drop_labels(ui, id, shape.size(), labels, now_at.center().x > win.x * 0.5);
                }
                // What can be clicked.
                let ring_of = |on: Option<Color>| move |p: &mut Painter, r: Rect| {
                    if let Some(c) = on {
                        focus_ring(p, r, Radii::PILL, c);
                    }
                };
                ui.leaf(Node::new(main, fill()).raised().paint(ring_of(ring)));
                for (i, a) in actions.iter().enumerate().filter(|(i, _)| v[*i] > 0.02) {
                    if a.hovered {
                        ui.set_cursor(CursorIcon::Pointer);
                    }
                    if open {
                        ui.describe(a.id, Semantics::new(Role::MenuItem, &*self.actions[i].1));
                    }
                    let c = center(i) - Vec2::splat(ball * 0.5);
                    let style = Style::row().size(ball, ball).absolute(Some(c.x), Some(c.y), None, None);
                    ui.leaf(Node::new(a.id, style).inert(!open).raised().paint(ring_of(a.focus_visible.then_some(t.focus))));
                }
                if let Some(b) = self.badge {
                    // On the side that stays in the window.
                    let b = if self.half_hidden && side.x > 0.5 { b.corner(BadgeCorner::TopLeft) } else { b };
                    b.id(id.with("badge")).on(ui, &r);
                }
            });
        });
        out_r
    }
}

/// A ring at some distance around a round shape, at the scale `s`. `shown` is how far it has come out.
fn progress_ring(p: &mut Painter, b: Rect, s: f32, shown: f32, part: f32, (track, line): (Color, Color)) {
    let width = 3.5 * s;
    let r = b.expand((1.5 + 4.5 * shown) * s);
    let k = shown.min(1.0);
    let part = part.clamp(0.0, 1.0);
    if (r.w - r.h).abs() < 1.0 {
        let radius = r.h * 0.5;
        p.arc(r.center(), radius, width, 0.0, TAU, track.fade(k));
        p.arc(r.center(), radius, width, -FRAC_PI_2, part * TAU, Fill::horizontal(line.fade(k), line.lighten(0.25).fade(k)));
        return;
    }
    // Once around a pill, from the middle of its top.
    let radius = r.h * 0.5;
    let flat = r.w - r.h;
    let all = flat * 2.0 + TAU * radius;
    let point = |d: f32| {
        let (half, bow) = (flat * 0.5, PI * radius);
        let (l, r_, c) = (r.x + radius, r.right() - radius, r.center());
        if d < half {
            vec2(c.x + d, r.y)
        } else if d < half + bow {
            vec2(r_, c.y) + Vec2::from_angle((d - half) / radius - FRAC_PI_2) * radius
        } else if d < half + bow + flat {
            vec2(r_ - (d - half - bow), r.bottom())
        } else if d < half + bow * 2.0 + flat {
            vec2(l, c.y) + Vec2::from_angle((d - half - bow - flat) / radius + FRAC_PI_2) * radius
        } else {
            vec2(l + (d - half - bow * 2.0 - flat), r.y)
        }
    };
    p.stroke(r.expand(width * 0.5), Radii::PILL, width, track.fade(k));
    let steps = (all * part / 3.0).ceil() as usize;
    if steps > 0 && part > 0.002 {
        let points: Vec<Vec2> = (0..=steps).map(|i| point(all * part * i as f32 / steps as f32)).collect();
        p.polyline(&points, width, line.fade(k));
        for e in [points[0], points[steps]] {
            p.circle(e, width * 0.5, line.fade(k));
        }
    }
}

// --- Capsule -------------------------------------------------------------------

/// The way in: force = (1 - x) * 420 - speed * 30.
const APPEAR: Spring = Spring::new(0.3066, 0.732);
/// Seconds of the way out.
const LEAVE: f32 = 0.13;
/// Between two of them at the same place.
const CAPSULE_GAP: f32 = 10.0;

/// The capsules on the screen in the order in which they came: place, top, height, and since when.
#[derive(Clone, Default)]
struct Shown(Vec<(Id, FloatPlace, f32, f32, f64)>);

/// The top of a capsule that would lie at `y`, so that it does not cover those that came to the
/// same place before it.
fn beside_others(ui: &mut Ui, id: Id, place: FloatPlace, mut y: f32, h: f32) -> f32 {
    let (key, now) = (Id::new("synex-capsules"), ui.time());
    let mut all: Shown = ui.state(key);
    all.0.retain(|c| c.0 == id || c.4 == now || ui.rect_of(c.0).is_some());
    let at = all.0.iter().position(|c| c.0 == id).unwrap_or(all.0.len());
    let gap = CAPSULE_GAP * row_scale(ui);
    for (_, _, top, high, _) in all.0[..at].iter().filter(|c| c.1 == place) {
        if y < top + high + gap && *top < y + h + gap {
            y = if place.side().y == 0.0 { top + high + gap } else { top - gap - h };
        }
    }
    let own = (id, place, y, h, now);
    if at < all.0.len() { all.0[at] = own } else { all.0.push(own) }
    ui.set_state(key, all);
    y
}

/// What a capsule said, for the way from one message to the next.
#[derive(Clone, Default)]
struct Said {
    now: (Arc<str>, Option<Icon>),
    before: (Arc<str>, Option<Icon>),
    /// Goes up with every change.
    run: u32,
    since: f64,
}

/// A small pill that says what is going on right now: recording, thinking, copied.
///
/// It springs up at the bottom of the window and is as wide as its content, also when that
/// changes. Show it for as long as something goes on, or for a moment with
/// [`Ui::show_capsule`]. One that comes to a place where there is one already lines up beside it.
///
/// ```no_run
/// # use synex_ui::prelude::*;
/// # fn demo(ui: &mut Ui, recording: bool, level: f32, busy: bool) {
/// // While something goes on; call it in every frame.
/// Capsule::new().wave(Waveform::new(level).thinking(busy)).show(ui, recording);
///
/// // Any content.
/// Capsule::new().id(Id::new("timer")).padding((16.0, 0.0, 4.0, 0.0)).show_with(ui, recording, |ui| {
///     ui.label("0:07");
///     ui.icon_button(icons::STOP, "Stop").clicked()
/// });
///
/// // For two seconds; call it once.
/// if ui.button("Copy").clicked() {
///     ui.show_capsule(Capsule::text("Copied").icon(icons::CHECK));
/// }
/// # }
/// ```
#[derive(Clone)]
pub struct Capsule {
    text: Arc<str>,
    icon: Option<Icon>,
    wave: Option<Waveform>,
    place: FloatPlace,
    margin: Edges,
    /// Otherwise it follows the scale of the theme.
    height: Option<f32>,
    content: Style,
    padding: Option<Edges>,
    glass: Option<Glass>,
    material: Option<Material>,
    desktop: bool,
    duration: f32,
    priority: i32,
    id: Option<Id>,
}

impl Default for Capsule {
    fn default() -> Self {
        Capsule::new()
    }
}

impl Capsule {
    /// An empty one, at the bottom centre of the window.
    pub fn new() -> Self {
        Capsule {
            text: "".into(),
            icon: None,
            wave: None,
            place: FloatPlace::Bottom,
            margin: Edges::all(26.0),
            height: None,
            content: Style::row().gap(9.0).designed(),
            padding: None,
            glass: None,
            material: None,
            desktop: false,
            duration: 2.0,
            priority: 8,
            id: None,
        }
    }
    /// With a few words in it. When they change, the new ones take over from the old ones.
    pub fn text(s: impl Into<Arc<str>>) -> Self {
        Capsule { text: s.into(), ..Capsule::new() }
    }
    /// Before the words.
    pub fn icon(mut self, i: Icon) -> Self {
        self.icon = Some(i);
        self
    }
    /// The bars of a voice, before the words.
    pub fn wave(mut self, w: Waveform) -> Self {
        self.wave = Some(w);
        self
    }
    /// One of nine places in the window, the middle of the bottom unless set.
    pub fn place(mut self, p: FloatPlace) -> Self {
        self.place = p;
        self
    }
    /// Distance from the edges of the window, 26 unless set.
    pub fn margin(mut self, m: impl Into<Edges>) -> Self {
        self.margin = m.into();
        self
    }
    /// 38 unless set. It can be round at any height.
    pub fn height(mut self, px: f32) -> Self {
        self.height = px.is_finite().then(|| px.clamp(12.0, 400.0));
        self
    }
    /// Arrange the content, for example `.content(|s| s.gap(16.0))`.
    pub fn content(mut self, f: impl FnOnce(Style) -> Style) -> Self {
        self.content = f(self.content);
        self
    }
    /// Space around the content. Give a round button at an end as much as it has above and below.
    pub fn padding(mut self, e: impl Into<Edges>) -> Self {
        self.padding = Some(e.into());
        self
    }
    /// Your own material instead of the one of everything that floats.
    pub fn glass(mut self, g: Glass) -> Self {
        self.glass = Some(g);
        self
    }
    /// Make it, and everything in it, of another material than the rest, for example
    /// [`Material::CLEAN`]. See [`Styled::material`](crate::style::Styled::material).
    pub fn material(mut self, m: impl Into<Material>) -> Self {
        self.material = Some(m.into());
        self
    }
    /// Put it on the desktop, above the windows of all programs and on the screen where the user is
    /// working, instead of into this window. The window may be hidden meanwhile. Clicks on one
    /// that is shown with [`show`](Self::show) reach what is below it. For more choices show it
    /// in a [`DesktopLayer`] of your own.
    pub fn on_desktop(mut self, on: bool) -> Self {
        self.desktop = on;
        self
    }
    /// Seconds that [`Ui::show_capsule`] shows it for: 2 unless set.
    pub fn duration(mut self, secs: f32) -> Self {
        self.duration = if secs.is_nan() { 2.0 } else { secs.max(0.0) };
        self
    }
    /// Draw above overlays of lower priority: 8 unless set. Dialogs begin at 10.
    pub fn priority(mut self, p: i32) -> Self {
        self.priority = p;
        self
    }
    /// Capsules are told apart by the order they are shown in. Give them ids when some of them are
    /// only shown now and then.
    pub fn id(mut self, id: Id) -> Self {
        self.id = Some(id);
        self
    }

    /// Show words, icon and bars while `open`. Call it in every frame, also while it is closed, so
    /// that it can leave.
    pub fn show(self, ui: &mut Ui, open: bool) {
        self.show_words(ui, open);
    }

    /// Returns whether there is anything left of it.
    fn show_words(mut self, ui: &mut Ui, open: bool) -> bool {
        if let Some(m) = self.material.take() {
            return ui.with_material(m, |ui| self.show_words(ui, open));
        }
        let id = self.id.unwrap_or_else(|| ui.make_id("capsule"));
        self.id = Some(id);
        if std::mem::take(&mut self.desktop) {
            return self.layer(id).click_through(true).show(ui, |ui| self.show_words(ui, open));
        }
        let now = ui.time();
        let fresh = ui.rect_of(id).is_none();
        let wave = self.wave.take();
        let words = (std::mem::take(&mut self.text), self.icon);
        let said = ui.with_state(id, |s: &mut Said| {
            // While it leaves it goes on saying the same.
            if fresh {
                *s = Said { now: words.clone(), before: words.clone(), run: 0, since: now - 9.0 };
            } else if open && s.now != words {
                // Words that go on, and a clock that runs, change in their place.
                let same = words.0.starts_with(&*s.now.0) || s.now.0.starts_with(&*words.0);
                if now - s.since > 1.4 && !same {
                    (s.before, s.run) = (s.now.clone(), s.run.wrapping_add(1));
                }
                (s.now, s.since) = (words.clone(), now);
            }
            s.clone()
        });
        let swap = ui.animate_from(id.with(("swap", said.run)), if said.run == 0 { 1.0 } else { 0.0 }, 1.0, Spring::new(0.40, 0.80));
        let t = ui.theme();
        let font = t.body.clone().weight(550);
        let k = row_scale(ui);
        let draw = move |ui: &mut Ui, words: &(Arc<str>, Option<Icon>)| {
            if let Some(i) = words.1 {
                icon_node(ui, i, 17.0 * k, t.text);
            }
            if !words.0.is_empty() {
                let id = ui.make_id("words");
                ui.text_node(id, Style::row().min_width(0.0), TextSpec::new(words.0.clone(), font.clone()).ellipsis(), t.text);
            }
        };
        let words = move || Style::row().gap(9.0 * k).min_width(0.0);
        let label = said.now.0.clone();
        self.build(ui, id, open, &label, |ui| {
            if let Some(w) = wave {
                w.show(ui);
            }
            let some = |w: &(Arc<str>, Option<Icon>)| w.1.is_some() || !w.0.is_empty();
            let leaving = swap < 0.7 && some(&said.before);
            if !leaving && !some(&said.now) {
                return;
            }
            ui.add(Node::new(id.with("words"), words()), |ui| {
                if leaving {
                    let n = Node::new(id.with("before"), words().absolute(Some(0.0), Some(0.0), None, Some(0.0)));
                    let n = n.opacity(1.0 - smooth(0.0, 0.6, swap)).offset(vec2(0.0, -7.0 * k * swap)).inert(true);
                    ui.add(n, |ui| ui.with_scope(id.with("before"), |ui| draw(ui, &said.before)));
                }
                let n = Node::new(id.with(("now", said.run)), words()).opacity(smooth(0.15, 0.9, swap)).offset(vec2(0.0, 9.0 * k * (1.0 - swap)));
                ui.add(n, |ui| ui.with_scope(id.with("now"), |ui| draw(ui, &said.now)));
            });
        })
        .is_some()
    }

    /// Show anything while `open`: buttons, a clock, a picture. Returns `None` when nothing is
    /// drawn.
    pub fn show_with<R>(mut self, ui: &mut Ui, open: bool, f: impl FnOnce(&mut Ui) -> R) -> Option<R> {
        if let Some(m) = self.material.take() {
            return ui.with_material(m, |ui| self.show_with(ui, open, f));
        }
        let id = self.id.take().unwrap_or_else(|| ui.make_id("capsule"));
        if std::mem::take(&mut self.desktop) {
            return self.layer(id).show(ui, |ui| self.id(id).show_with(ui, open, f));
        }
        let (wave, icon) = (self.wave.take(), self.icon);
        let text = std::mem::take(&mut self.text);
        self.build(ui, id, open, "", |ui| {
            if let Some(w) = wave {
                w.show(ui);
            }
            if let Some(i) = icon {
                ui.icon(i, 17.0 * row_scale(ui));
            }
            if !text.is_empty() {
                ui.label(text);
            }
            f(ui)
        })
    }

    fn layer(&self, id: Id) -> DesktopLayer {
        DesktopLayer::new(id).screen(DesktopScreen::Pointer)
    }

    fn build<R>(self, ui: &mut Ui, id: Id, open: bool, label: &str, f: impl FnOnce(&mut Ui) -> R) -> Option<R> {
        let (inner, x, wide) = (id.with("inner"), id.with("x"), id.with("wide"));
        let fresh = ui.rect_of(id).is_none();
        if fresh {
            if !open {
                return None;
            }
            ui.set_animation(x, 0.0);
        }
        let v = if open { ui.animate_from(x, 0.0, 1.0, APPEAR) } else { ui.tween_from(x, 0.0, 0.0, LEAVE, Easing::Linear) };
        if !open && v <= 0.0 {
            return None;
        }

        let sf = ui.scale_factor();
        let area = free_area(ui, self.margin);
        let k = row_scale(ui);
        let height = self.height.unwrap_or(38.0 * k);
        // As wide as what is in it, which is known from the second frame on.
        let natural = ui.rect_of(inner).map(|r| r.w.max(height)).filter(|_| !fresh);
        // Its edges are rounded to whole pixels, so in the middle of the window the same words are
        // now a pixel wider and now not.
        let before = ui.state::<Option<f32>>(wide);
        let natural = natural.map(|n| before.filter(|b| *b > n && b - n < 1.1 / sf).unwrap_or(n));
        let goal = natural.unwrap_or(height);
        ui.set_state(wide, natural);
        if before.is_none() || natural.is_none() {
            ui.set_animation(wide, goal);
        }
        let w = ui.animate_px(wide, goal, Spring::new(0.34, 0.80), 1.0).max(height);
        // Two pixels at a time, so that the middle does not tremble.
        let w = goal + ((w - goal) * 0.5 * sf).round() * 2.0 / sf;
        if natural.is_none() {
            ui.request_repaint();
        }

        let side = self.place.side();
        let along = if side.x == 0.0 { Align::Start } else if side.x == 1.0 { Align::End } else { Align::Center };
        let alone = area.y + (area.h - height) * side.y;
        let shift = beside_others(ui, id, self.place, alone, height) - alone;
        if fresh {
            ui.set_animation(id.with("shift"), shift);
        }
        let shift = ui.animate_px(id.with("shift"), shift, Spring::SNAPPY, 1.0);
        let y = (((alone + shift) * sf).round() / sf).max(0.0);
        let root = Style::column().align(along).padding(Edges::new(area.x, y, ui.window_size().x - area.right(), 0.0));
        let t = ui.theme();
        let glass = self.glass.unwrap_or(t.glass_overlay.shadow(0.34, 16.0, 4.0));
        if !label.is_empty() {
            ui.describe(id.with("pill"), Semantics::new(Role::Alert, label));
        }
        let layer = Node::new(id, root).overlay(Placement::Fill).priority(self.priority).inert(!open);
        let pill = Node::new(id.with("pill"), Style::row().size(w, height).shrink(0.0))
            .glass(glass, Radii::PILL, GlassState { amount: v.min(1.0), touch: None })
            .scale(0.72 + 0.28 * v)
            .opacity(if natural.is_some() { v.min(1.0) } else { 0.0 })
            .clip(Radii::PILL);
        let pad = self.padding.unwrap_or(Edges::new(height * 0.42, 0.0, height * 0.42, 0.0));
        let content = self.content.scaled(k).padding(pad).height(Len::FULL).max_width(area.w).shrink(0.0);
        Some(ui.add(layer, |ui| {
            ui.add(pill, |ui| {
                // In the middle while there is room. What is too wide as yet begins at the start.
                let side = |key| Node::new(id.with(key), Style::row().grow(1.0));
                ui.leaf(side("before-it"));
                let r = ui.add(Node::new(inner, content), |ui| ui.with_scope(id, f));
                ui.leaf(side("after-it"));
                r
            })
        }))
    }
}

/// The capsule of [`Ui::show_capsule`].
#[derive(Default)]
struct Message {
    capsule: Option<Capsule>,
    until: f64,
}

fn message_key() -> Id {
    Id::new("synex-capsule")
}

impl Ui {
    /// Show a [`Capsule`] for a moment: `ui.show_capsule(Capsule::text("Copied").icon(icons::CHECK))`.
    /// Call it once; it leaves by itself. Another one takes over from it. For messages that need
    /// more words, or an answer, there are [toasts](Ui::show_toast).
    pub fn show_capsule(&mut self, c: Capsule) {
        let until = self.time() + c.duration as f64;
        self.with_state(message_key(), |m: &mut Message| *m = Message { capsule: Some(c), until });
        self.request_repaint();
    }
    /// Let it leave early.
    pub fn hide_capsule(&mut self) {
        self.with_state(message_key(), |m: &mut Message| m.until = 0.0);
        self.request_repaint();
    }
}

/// Called at the end of every frame, like the toasts.
pub(crate) fn draw_message(ui: &mut Ui) {
    let (now, key) = (ui.time(), message_key());
    let (capsule, until) = ui.with_state(key, |m: &mut Message| (m.capsule.clone(), m.until));
    let Some(c) = capsule else { return };
    let open = now < until;
    if open && until.is_finite() {
        ui.request_repaint_after((until - now) as f32 + 0.001);
    }
    if !c.id(key).show_words(ui, open) && !open {
        ui.set_state(key, Message::default());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::Harness;
    use crate::ui::{FrameInput, WindowState};

    /// A button that hides needs one frame when its time is over, and none while the pointer
    /// rests on it.
    #[test]
    fn a_button_that_hides_waits_without_waking_the_window() {
        let mut t = Harness::new(500.0, 400.0);
        let mut ui = |ui: &mut Ui| {
            FloatingButton::new(icons::CHAT, "Help").half_hidden(true).show(ui);
        };
        t.settle(&mut ui);
        let mut next = |t: &mut Harness| {
            let window = WindowState { focused: true, ..Default::default() };
            t.ui.frame(FrameInput { size: vec2(500.0, 400.0), sf: 1.0, dt: 0.01, elapsed: 0.01, events: Vec::new(), window, away: false }, &mut ui).repaint
        };
        assert!(next(&mut t).is_some_and(|s| s > 0.5 && s < 1.7), "it hides after a while");
        t.move_to(vec2(472.0, 352.0));
        t.run(1.0, &mut |ui| _ = FloatingButton::new(icons::CHAT, "Help").half_hidden(true).show(ui));
        assert_eq!(next(&mut t), None);
    }
}
