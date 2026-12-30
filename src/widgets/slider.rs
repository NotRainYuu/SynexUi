//! Values: sliders, range sliders, steppers, ratings and knobs.

use super::button::{ControlSize, focus_ring};
use super::list::row_scale;
use super::toggle::{control, drop_glass, drop_rect, lift_spring, rubber};
use crate::anim::Spring;
use crate::color::{Color, Fill};
use crate::geom::{Radii, Rect, Vec2, lerp, rect, vec2};
use crate::icons::{self, Icon};
use crate::id::Id;
use crate::input::{CursorIcon, Key, Modifiers};
use crate::paint::{Blob, GlassState, Painter, Shadow};
use crate::style::{Align, Justify, Len, Style};
use crate::text::{TextSpec, TextStyle};
use crate::theme::{Glass, Theme};
use crate::ui::{Node, Placement, Response, Role, Semantics, Sense, Side, Ui};
use std::ops::RangeInclusive;
use std::sync::Arc;

control!(Slider, ThickSlider, RangeSlider, Stepper, Rating, Knob);

// --- Numbers -----------------------------------------------------------------

/// A range of values made safe: finite, in order, with optional steps.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Scale {
    lo: f32,
    hi: f32,
    /// 0 for none.
    step: f32,
}

impl Scale {
    fn new(range: &RangeInclusive<f32>, step: f32) -> Self {
        let ok = |v: f32, or: f32| if v.is_nan() { or } else { v.clamp(-1.0e30, 1.0e30) };
        let (a, b) = (ok(*range.start(), 0.0), ok(*range.end(), 1.0));
        Scale { lo: a.min(b), hi: a.max(b), step: if step.is_finite() && step > 0.0 { step } else { 0.0 } }
    }
    fn span(&self) -> f32 {
        self.hi - self.lo
    }
    fn clean(&self, v: f32) -> f32 {
        if v.is_nan() { self.lo } else { v.clamp(self.lo, self.hi) }
    }
    /// The closest allowed value. The upper end is always allowed.
    fn snap(&self, v: f32) -> f32 {
        let v = self.clean(v);
        if self.step == 0.0 {
            return v;
        }
        let s = self.clean(self.lo + ((v - self.lo) / self.step).round() * self.step);
        if self.hi - v < (s - v).abs() { self.hi } else { s }
    }
    /// Position of a value, 0 to 1.
    fn fraction(&self, v: f32) -> f32 {
        if self.span() > 0.0 { (self.clean(v) - self.lo) / self.span() } else { 0.0 }
    }
    fn value(&self, f: f32) -> f32 {
        self.snap(self.lo + self.span() * f.clamp(0.0, 1.0))
    }
    /// What an arrow key adds, and what Page Up adds.
    fn strides(&self) -> (f32, f32) {
        let small = if self.step > 0.0 { self.step } else { self.span() / 100.0 };
        (small, small.max(self.span() / 10.0))
    }
    /// Enough decimals to tell neighbouring values apart.
    fn text(&self, v: f32) -> String {
        let decimals = if self.step > 0.0 {
            (0..5).find(|d| {
                let x = self.step as f64 * 10f64.powi(*d);
                (x - x.round()).abs() < 1.0e-4 * x.abs().max(1.0)
            })
        } else {
            Some(if self.span() <= 2.0 { 2 } else if self.span() <= 20.0 { 1 } else { 0 })
        };
        let s = format!("{:.*}", decimals.unwrap_or(5) as usize, v);
        // No "-0".
        if s.starts_with('-') && s.bytes().all(|b| matches!(b, b'-' | b'0' | b'.')) { s[1..].to_string() } else { s }
    }
    /// Handle the keys of a slider that has focus. Shift moves ten times as far.
    fn keys(&self, ui: &mut Ui, v: f32) -> f32 {
        let (small, page) = self.strides();
        let mut to = self.clean(v);
        let mut go = |mods, key, d: f32| {
            while ui.consume_key(mods, key) {
                let next = self.snap(to + d);
                // A step that does not fit exactly must still lead somewhere.
                to = if next == to && d.is_finite() { self.snap(to + d * 1.5) } else { next };
            }
        };
        for (m, d) in [(Modifiers::NONE, small), (Modifiers::SHIFT, page)] {
            go(m, Key::Left, -d);
            go(m, Key::Down, -d);
            go(m, Key::Right, d);
            go(m, Key::Up, d);
        }
        go(Modifiers::NONE, Key::PageUp, page);
        go(Modifiers::NONE, Key::PageDown, -page);
        go(Modifiers::NONE, Key::Home, -f32::MAX);
        go(Modifiers::NONE, Key::End, f32::MAX);
        to
    }
}

type Format = Box<dyn Fn(f32) -> String>;

fn formatted(format: &Option<Format>, scale: &Scale, v: f32) -> String {
    let v = scale.clean(v);
    format.as_ref().map_or_else(|| scale.text(v), |f| f(v))
}

/// Set `value` and return whether that changed it.
fn assign(value: &mut f32, v: f32) -> bool {
    let changed = *value != v;
    *value = v;
    changed
}

// --- Geometry ----------------------------------------------------------------

/// The way a knob can go inside the rectangle of a slider, left to right or bottom to top.
#[derive(Clone, Copy, Debug)]
struct Rail {
    r: Rect,
    vertical: bool,
    /// Distance from the ends of the rectangle to the first and last position.
    pad: f32,
    /// How large everything on it is, see [`Theme::scale`].
    k: f32,
}

impl Rail {
    fn length(&self) -> f32 {
        if self.vertical { self.r.h } else { self.r.w }
    }
    fn travel(&self) -> f32 {
        (self.length() - self.pad * 2.0).max(1.0)
    }
    /// Distance from the start of the rectangle, in pixels.
    fn px(&self, fraction: f32) -> f32 {
        self.pad + self.travel() * fraction
    }
    fn fraction(&self, p: Vec2) -> f32 {
        let d = if self.vertical { self.r.bottom() - p.y } else { p.x - self.r.x };
        (d - self.pad) / self.travel()
    }
    fn center(&self, fraction: f32) -> Vec2 {
        let (c, d) = (self.r.center(), self.px(fraction));
        if self.vertical { vec2(c.x, self.r.bottom() - d) } else { vec2(self.r.x + d, c.y) }
    }
    /// A bar from pixel `a` to pixel `b`.
    fn bar(&self, a: f32, b: f32, thick: f32) -> Rect {
        let c = self.r.center();
        let len = (b - a).max(0.0);
        if self.vertical { rect(c.x - thick * 0.5, self.r.bottom() - b, thick, len) } else { rect(self.r.x + a, c.y - thick * 0.5, len, thick) }
    }
    fn size(&self, along: f32, across: f32) -> Vec2 {
        if self.vertical { vec2(across, along) } else { vec2(along, across) }
    }
    /// Whether a press this far from the middle of a knob, as a fraction, is on the knob.
    fn grabs(&self, d: f32) -> bool {
        d.abs() * self.travel() <= (KNOB.x * 0.5 + 2.0) * self.k
    }
    /// The side of a drag that means "more".
    fn forward(&self, d: Vec2) -> f32 {
        if self.vertical { -d.y } else { d.x }
    }
}

// --- Motion ------------------------------------------------------------------

/// What the pointer does to a slider.
#[derive(Clone, Copy, Debug, Default)]
struct Hold {
    /// Distance between knob and pointer when it was grabbed, as a fraction.
    offset: f32,
    /// Time and place of the last press, to recognise a double click.
    last: Option<(f64, Vec2)>,
    /// The press was used up by a double click.
    done: bool,
    /// Which knob is held.
    knob: usize,
}

impl Hold {
    /// Note a press; returns whether it completes a double click.
    fn press(&mut self, now: f64, at: Vec2) -> bool {
        let double = self.last.is_some_and(|(t, p)| now - t < 0.4 && p.distance(at) < 6.0);
        self.last = (!double).then_some((now, at));
        double
    }
}

/// How a glass knob looks in this frame.
#[derive(Clone, Copy, Debug)]
struct KnobView {
    /// Position along the rail as a fraction; can be a little outside of 0 to 1.
    at: f32,
    /// Pixels per second.
    speed: f32,
    lift: f32,
    hover: f32,
    focus: bool,
}

/// What decides how a knob moves and looks.
#[derive(Clone, Copy, Debug)]
struct Touch {
    held: bool,
    /// The pointer moves it directly.
    follow: bool,
    hovered: bool,
    focus: bool,
}

const KNOB: Vec2 = vec2(28.0, 20.0);
/// How much a held knob grows.
const SWELL: Vec2 = vec2(18.0, 13.0);

impl KnobView {
    /// `target` as a fraction.
    fn new(ui: &mut Ui, id: Id, target: f32, rail: &Rail, Touch { held, follow, hovered, focus }: Touch) -> Self {
        let travel = rail.travel();
        // Percent, so that the spring comes to rest well below one pixel.
        let key = id.with("at");
        let (at, speed) = super::toggle::follow(ui, key, target * 100.0, follow, Spring::new(0.34, 0.74), travel / 100.0);
        let (at, speed) = (at / 100.0, speed / 100.0 * travel);
        let up = held || (at - target).abs() * travel > 12.0 * rail.k;
        KnobView {
            at,
            speed,
            lift: ui.animate_bool(id.with("lift"), up, lift_spring(up)),
            hover: ui.animate_bool(id.with("hover"), hovered, Spring::SMOOTH),
            focus,
        }
    }
    fn drop(&self, rail: &Rail) -> Rect {
        let k = 1.0 + 0.04 * self.hover;
        let size = rail.size(KNOB.x * k + SWELL.x * self.lift, KNOB.y * k + SWELL.y * self.lift) * rail.k;
        drop_rect(rail.center(self.at), size, self.speed, rail.vertical)
    }
}

/// The groove a knob runs in, from pixel `start` to `end`. The part `from..to` is coloured.
fn paint_track(p: &mut Painter, rail: &Rail, t: &Theme, (start, end): (f32, f32), (from, to): (f32, f32), hover: f32, accent: Color) {
    let thick = (5.0 + hover) * rail.k;
    let all = rail.bar(start, end, thick);
    p.rect(all, Radii::PILL, t.fill_pressed);
    p.inset_shadow(all, Radii::PILL, Shadow::new(Color::black(0.18), 3.0, 1.0));
    let lit = rail.bar(from.min(to).max(start), from.max(to).min(end), thick);
    let (a, b) = (accent.darken(0.03), accent.lighten(0.12));
    p.rect(lit, Radii::PILL, if rail.vertical { Fill::vertical(b, a) } else { Fill::horizontal(a, b) });
}

/// Marks at the steps, small enough to be seen best through the knob.
fn paint_ticks(p: &mut Painter, rail: &Rail, t: &Theme, marks: &[f32], from: f32, to: f32) {
    for m in marks {
        let lit = (from.min(to)..=from.max(to)).contains(&rail.px(*m));
        p.circle(rail.center(*m), 1.5 * rail.k, if lit { t.on_accent.fade(0.75) } else { t.text_secondary });
    }
}

/// Fractions of the steps, or none when they would be too close to tell apart.
fn tick_marks(scale: &Scale, rail: &Rail) -> Vec<f32> {
    let n = if scale.step > 0.0 { scale.span() / scale.step } else { 0.0 };
    if n < 1.0 || rail.travel() / n < 6.0 * rail.k {
        return Vec::new();
    }
    let mut v: Vec<f32> = (0..=(n + 1.0e-3) as usize).map(|i| i as f32 / n).collect();
    if v.last().is_some_and(|l| *l < 1.0 - 1.0e-3) {
        v.push(1.0);
    }
    v
}

/// The value in a drop of glass that rises out of a held knob. `anchor` is a node around
/// the knob, `speed` lets the drop trail behind.
fn value_bubble(ui: &mut Ui, anchor: Id, text: &str, widest: f32, open: bool, speed: f32, side: Side) {
    let id = anchor.with("bubble");
    let Some(v) = ui.presence(id, open, if open { Spring::new(0.34, 0.66) } else { Spring::new(0.18, 1.0) }) else { return };
    let (t, k) = (ui.theme(), row_scale(ui));
    let lag = ui.animate(id.with("lag"), (-speed * 0.018).clamp(-9.0 * k, 9.0 * k), Spring::new(0.4, 0.5));
    let side = ui.overlay_side(id).unwrap_or(side);
    // Out of the knob, on whichever side there was room.
    let (origin, from) = match side {
        Side::Top => (vec2(0.5, 1.3), vec2(0.0, 14.0)),
        Side::Bottom => (vec2(0.5, -0.3), vec2(0.0, -14.0)),
        Side::Left => (vec2(1.2, 0.5), vec2(14.0, 0.0)),
        Side::Right => (vec2(-0.2, 0.5), vec2(-14.0, 0.0)),
    };
    let along = matches!(side, Side::Top | Side::Bottom);
    let slide = if along { vec2(lag, 0.0) } else { vec2(0.0, lag) };
    let spec = TextSpec::new(text, t.body_strong.clone());
    let glass = Glass { shadow_blur: 24.0, shadow_y: 8.0, bezel: 13.0, refraction: 24.0, blur: 9.0, ..t.glass_overlay };
    let color = t.text;
    let place = Placement::Anchor { to: anchor, side, align: 0.5, gap: 11.0 * k, match_width: false };
    let style = Style::row().height(32.0 * k).min_width(widest + 26.0 * k);
    let node = Node::new(id, style)
        .overlay(place)
        .priority(90)
        .inert(true)
        .opacity((v * 1.5).clamp(0.0, 1.0))
        .scale(0.5 + 0.5 * v)
        .origin(origin.x, origin.y)
        .offset(from * (k * (1.0 - v)) + slide);
    ui.leaf(node.measure_text(spec.clone()).paint(move |p, r| {
        // A small drop between knob and bubble that stays with the knob.
        let tail = match side {
            Side::Top => r.at(0.5, 1.0) + vec2(-lag, 3.0 * k),
            Side::Bottom => r.at(0.5, 0.0) + vec2(-lag, -3.0 * k),
            Side::Left => r.at(1.0, 0.5) + vec2(3.0 * k, -lag),
            Side::Right => r.at(0.0, 0.5) + vec2(-3.0 * k, -lag),
        };
        p.raised(|p| {
            let drops = [Blob::new(r, Radii::PILL), Blob::new(Rect::from_center_size(tail, Vec2::splat(7.0 * k)), Radii::PILL)];
            p.glass_group(&drops, 9.0 * k, &glass, GlassState { amount: v, touch: None });
            p.text_centered(&spec, r, color);
        });
    }));
}

/// Width of the widest text a value can have, so that nothing jumps while it changes.
fn widest(ui: &mut Ui, texts: &[String], font: &TextStyle) -> f32 {
    texts.iter().map(|s| ui.layout_text(&TextSpec::new(&**s, font.clone()), None).size.x).fold(0.0, f32::max)
}

fn shown_label(label: &Arc<str>, hidden: bool) -> Arc<str> {
    if hidden { "".into() } else { label.clone() }
}

/// Label on the left, value on the right, above a control. `covered` hides the value while
/// a bubble with the same number is in front of it.
fn header(ui: &mut Ui, id: Id, label: &Arc<str>, value: Option<String>, covered: bool) {
    if label.is_empty() {
        return;
    }
    let t = ui.theme();
    ui.add(Node::new(id.with("header"), Style::row().gap(12.0 * row_scale(ui)).justify(Justify::SpaceBetween)), |ui| {
        ui.text_node(id.with("label"), Style::row(), TextSpec::new(label.clone(), t.body.clone()).ellipsis(), t.text);
        if let Some(v) = value {
            let color = t.text_secondary.fade(1.0 - ui.animate_bool(id.with("covered"), covered, Spring::new(0.2, 1.0)).clamp(0.0, 1.0));
            ui.text_node(id.with("value"), Style::row().shrink(0.0), TextSpec::new(v, t.body.clone()), color);
        }
    });
}

// --- Slider ------------------------------------------------------------------

/// Picks a value from a range. The knob is a drop of glass that swells and turns into a
/// clear magnifying lens while it is dragged.
///
/// Click the track to move the knob there, double-click to go back to
/// [`default_value`](Slider::default_value). With the keyboard: arrow keys (with Shift in
/// larger steps), Page Up and Page Down, Home and End.
///
/// ```no_run
/// # use synex_ui::prelude::*;
/// # fn demo(ui: &mut Ui, volume: &mut f32, size: &mut f32) {
/// ui.slider("Volume", volume, 0.0..=1.0);
/// Slider::new(8.0..=48.0)
///     .label("Text size")
///     .step(1.0)
///     .format(|v| format!("{v:.0} px"))
///     .default_value(14.0)
///     .show(ui, size);
/// # }
/// ```
pub struct Slider {
    range: RangeInclusive<f32>,
    step: f32,
    ticks: bool,
    label: Arc<str>,
    label_hidden: bool,
    show_value: bool,
    bubble: bool,
    icons: Option<(Icon, Icon)>,
    format: Option<Format>,
    default: Option<f32>,
    origin: Option<f32>,
    vertical: bool,
    tint: Option<Color>,
    enabled: bool,
    id: Option<Id>,
    style: Style,
}

impl Slider {
    /// A slider over this range.
    pub fn new(range: RangeInclusive<f32>) -> Self {
        Slider {
            range,
            step: 0.0,
            ticks: false,
            label: "".into(),
            label_hidden: false,
            show_value: true,
            bubble: true,
            icons: None,
            format: None,
            default: None,
            origin: None,
            vertical: false,
            tint: None,
            enabled: true,
            id: None,
            style: Slider::flat(),
        }
    }
    fn flat() -> Style {
        Style::column().gap(2.0).designed()
    }
    /// Shown above the slider, with the current value at the other end of the line. A vertical
    /// one has it below, without the value.
    pub fn label(mut self, text: impl Into<Arc<str>>) -> Self {
        self.label = text.into();
        self
    }
    /// Name the control for screen readers without showing the label.
    pub fn hidden_label(mut self, text: impl Into<Arc<str>>) -> Self {
        self.label = text.into();
        self.label_hidden = true;
        self
    }
    /// Do not show the value next to the label.
    pub fn hide_value(mut self) -> Self {
        self.show_value = false;
        self
    }
    /// Do not show the value above the knob while dragging.
    pub fn hide_bubble(mut self) -> Self {
        self.bubble = false;
        self
    }
    /// Only allow multiples of `v`, counted from the start of the range.
    pub fn step(mut self, v: f32) -> Self {
        self.step = v;
        self
    }
    /// Mark the steps on the track.
    pub fn ticks(mut self) -> Self {
        self.ticks = true;
        self
    }
    /// Pictures for the low and the high end.
    pub fn icons(mut self, low: Icon, high: Icon) -> Self {
        self.icons = Some((low, high));
        self
    }
    /// How the value is written.
    pub fn format(mut self, f: impl Fn(f32) -> String + 'static) -> Self {
        self.format = Some(Box::new(f));
        self
    }
    /// A double click goes back to this value.
    pub fn default_value(mut self, v: f32) -> Self {
        self.default = Some(v);
        self
    }
    /// Colour the track from this value to the knob instead of from the start, for values
    /// that go both ways from a neutral middle.
    pub fn fill_from(mut self, v: f32) -> Self {
        self.origin = Some(v);
        self
    }
    /// Bottom to top. Give it a [height](crate::style::Styled::height) if 160 px is not right.
    pub fn vertical(mut self) -> Self {
        self.vertical = true;
        self.style = self.style.turned(&Slider::flat(), Style::column().gap(6.0).align(Align::Center).height(160.0));
        self
    }
    /// Colour of the track; the accent colour by default.
    pub fn tint(mut self, c: Color) -> Self {
        self.tint = Some(c);
        self
    }

    /// Show it. The value only changes when the user changes it.
    pub fn show(mut self, ui: &mut Ui, value: &mut f32) -> Response {
        crate::widgets::dressed!(self, ui, show(value));
        let enabled = self.enabled;
        ui.disabled(!enabled, |ui| self.build(ui, value))
    }

    fn build(self, ui: &mut Ui, value: &mut f32) -> Response {
        let id = self.id.unwrap_or_else(|| ui.make_id(("slider", &self.label)));
        let scale = Scale::new(&self.range, self.step);
        let drag = if self.vertical { Sense::DRAG } else { Sense::DRAG_SIDEWAYS };
        let mut resp = ui.interact(id, drag | Sense::FOCUS);
        let size = row_scale(ui);
        let rail = Rail { r: resp.rect, vertical: self.vertical, pad: KNOB.x * 0.5 * size, k: size };
        let mut hold: Hold = ui.state(id);

        let mut target = scale.fraction(*value);
        let pointer = resp.pointer.unwrap_or(resp.rect.center());
        // Next to the knob, the press calls it to the pointer.
        let mut call = false;
        if resp.press_started {
            let d = rail.fraction(pointer) - target;
            call = !rail.grabs(d);
            hold.offset = if call { 0.0 } else { d };
            // Without a default there is nothing to reset, and the press may start a drag.
            hold.done = hold.press(ui.time(), pointer) && self.default.is_some();
            if let (true, Some(v)) = (hold.done, self.default) {
                resp.changed |= assign(value, scale.snap(v));
                target = scale.fraction(*value);
            }
        }
        // The last bit of a quick drag comes together with letting go.
        let let_go = resp.drag_stopped && resp.pointer.is_some();
        if (resp.pressed || resp.press_started || let_go) && !hold.done {
            let pull = rail.fraction(pointer) - hold.offset;
            // Do not round a value just because the knob was touched.
            if resp.dragged || let_go || call {
                resp.changed |= assign(value, scale.value(pull));
            }
            target = scale.fraction(*value);
            if resp.dragged {
                let inside = pull.clamp(0.0, 1.0);
                // Steps hold the knob like magnets; past the ends it is on a rubber band.
                target += (inside - target) * 0.18 + rubber((pull - inside) * rail.travel(), 12.0 * size) / rail.travel();
            }
        }
        if resp.focused {
            let v = scale.keys(ui, *value);
            if v != scale.clean(*value) {
                resp.changed |= assign(value, v);
                target = scale.fraction(v);
            }
        }
        ui.set_state(id, hold);
        if resp.hovered {
            ui.set_cursor(if resp.pressed { CursorIcon::Grabbing } else { CursorIcon::Pointer });
        }

        let text = formatted(&self.format, &scale, *value);
        ui.describe(id, Semantics::new(Role::Slider, &*self.label).value(&*text));
        let follow = resp.dragged && scale.step == 0.0;
        let touch = Touch { held: resp.pressed, follow, hovered: resp.hovered, focus: resp.focus_visible };
        let k = KnobView::new(ui, id, target, &rail, touch);

        let t = ui.theme();
        let accent = self.tint.unwrap_or(t.accent);
        let origin = self.origin.map(|v| scale.fraction(v));
        let marks = if self.ticks { tick_marks(&scale, &rail) } else { Vec::new() };
        let lane = 28.0 * size;
        let natural = if self.vertical { vec2(lane, 80.0 * size) } else { vec2(180.0 * size, lane) };
        let mut style = Style::row().grow(1.0);
        style = if self.vertical { style.width(lane) } else { style.height(lane) };
        let node = Node::new(id, style).paint({
            let t = t.clone();
            move |p, r| {
                let rail = Rail { r, ..rail };
                let at = rail.px(k.at);
                // Pulled past an end, the track stretches along.
                let past = |v: f32| (v - v.clamp(rail.px(0.0), rail.px(1.0))) * 0.8;
                let (start, end) = (past(at).min(0.0), rail.length() + past(at).max(0.0));
                let from = origin.map_or(start, |f| rail.px(f));
                paint_track(p, &rail, &t, (start, end), (from, at), k.hover, accent);
                paint_ticks(p, &rail, &t, &marks, from, at);
                paint_knobs(p, &rail, &t, &[k]);
            }
        });
        let bubble = self.bubble.then(|| {
            let font = t.body_strong.clone();
            let ends = [formatted(&self.format, &scale, scale.lo), formatted(&self.format, &scale, scale.hi), text.clone()];
            widest(ui, &ends, &font)
        });

        let open = bubble.is_some() && (resp.dragged || (resp.pressed && k.lift > 0.8));
        ui.add(Node::new(id.with("root"), self.style.scaled(size)), |ui| {
            let value = self.show_value.then(|| text.clone());
            if !self.vertical {
                header(ui, id, &shown_label(&self.label, self.label_hidden), value, open && rail.travel() * (1.0 - k.at) < 64.0 * size);
            }
            let lane = if self.vertical { Style::column().align(Align::Center).grow(1.0) } else { Style::row() };
            ui.add(Node::new(id.with("lane"), lane.gap(8.0 * size)), |ui| {
                let (mut first, mut last) = (self.icons.map(|i| i.0), self.icons.map(|i| i.1));
                if self.vertical {
                    std::mem::swap(&mut first, &mut last);
                }
                end_icon(ui, id.with("first"), first, t.text_secondary);
                ui.add(node, |ui| {
                    ui.leaf(Node::new(id.with("natural"), Style::row().min_width(0.0).min_height(0.0)).content_size(natural));
                    // Only for the bubble: the knob of a player that creeps along moves no boxes.
                    if resp.pressed || k.lift != 0.0 {
                        knob_anchor(ui, id.with("knob"), &rail, k.at);
                    }
                });
                end_icon(ui, id.with("last"), last, t.text_secondary);
            });
            if self.vertical && !self.label_hidden && !self.label.is_empty() {
                let spec = TextSpec::new(self.label, t.caption.clone()).ellipsis();
                ui.text_node(id.with("label"), Style::row(), spec, t.text_secondary);
            }
        });
        if let Some(w) = bubble {
            let side = if self.vertical { Side::Right } else { Side::Top };
            value_bubble(ui, id.with("knob"), &text, w, open, k.speed, side);
        }
        resp
    }
}

/// An icon at the end of a track.
fn end_icon(ui: &mut Ui, id: Id, icon: Option<Icon>, color: Color) {
    if let Some(i) = icon {
        let side = 18.0 * row_scale(ui);
        ui.leaf(Node::new(id, Style::row().size(side, side).shrink(0.0)).paint(move |p, r| p.icon(i, r, color)));
    }
}

/// An empty node where the knob is, for the bubble to hold on to.
fn knob_anchor(ui: &mut Ui, id: Id, rail: &Rail, at: f32) {
    let c = rail.center(at.clamp(-0.2, 1.2)) - rail.r.min();
    let size = rail.size(KNOB.x, KNOB.y + SWELL.y) * rail.k;
    let (x, y) = (c.x - size.x * 0.5, c.y - size.y * 0.5);
    ui.leaf(Node::new(id, Style::row().size(size.x, size.y).absolute(Some(x), Some(y), None, None)));
}

/// Draw the knobs of one track. Those that meet flow together.
fn paint_knobs(p: &mut Painter, rail: &Rail, t: &Theme, knobs: &[KnobView]) {
    let lift = knobs.iter().map(|k| k.lift).fold(0.0, f32::max);
    let drops: Vec<Blob> = knobs.iter().map(|k| Blob::new(k.drop(rail), Radii::PILL)).collect();
    for k in knobs.iter().filter(|k| k.focus) {
        focus_ring(p, k.drop(rail), Radii::PILL, t.focus);
    }
    let near = knobs.iter().max_by(|a, b| a.lift.total_cmp(&b.lift)).map(|k| (rail.center(k.at), 0.6 * k.lift.clamp(0.0, 1.0)));
    p.raised(|p| p.glass_group(&drops, 10.0 * rail.k, &drop_glass(t, lift), GlassState { amount: 1.0, touch: near }));
}

// --- Thick slider ------------------------------------------------------------

/// The tall bar of a control centre, for volume or brightness. Drag anywhere on it;
/// pulled past its end it stretches a little.
///
/// ```no_run
/// # use synex_ui::prelude::*;
/// # fn demo(ui: &mut Ui, brightness: &mut f32) {
/// ThickSlider::new(0.0..=1.0).label("Brightness").icon(icons::SUN).show(ui, brightness);
/// # }
/// ```
pub struct ThickSlider {
    range: RangeInclusive<f32>,
    step: f32,
    label: Arc<str>,
    label_hidden: bool,
    icon: Option<Icon>,
    vertical: bool,
    thickness: Option<f32>,
    tint: Option<Color>,
    format: Option<Format>,
    enabled: bool,
    id: Option<Id>,
    style: Style,
}

impl ThickSlider {
    /// A vertical bar over this range.
    pub fn new(range: RangeInclusive<f32>) -> Self {
        ThickSlider {
            range,
            step: 0.0,
            label: "".into(),
            label_hidden: false,
            icon: None,
            vertical: true,
            thickness: None,
            tint: None,
            format: None,
            enabled: true,
            id: None,
            style: ThickSlider::upright(),
        }
    }
    fn upright() -> Style {
        Style::column().height(168.0).designed()
    }
    /// Left to right instead of bottom to top.
    pub fn horizontal(mut self) -> Self {
        self.vertical = false;
        self.style = self.style.turned(&ThickSlider::upright(), Style::row());
        self
    }
    /// Width of a vertical bar, height of a horizontal one.
    pub fn thickness(mut self, v: f32) -> Self {
        self.thickness = Some(v.max(8.0));
        self
    }
    /// Name for assistive technology; it is not drawn.
    pub fn label(mut self, text: impl Into<Arc<str>>) -> Self {
        self.label = text.into();
        self
    }
    /// Name the control for screen readers without showing the label.
    pub fn hidden_label(mut self, text: impl Into<Arc<str>>) -> Self {
        self.label = text.into();
        self.label_hidden = true;
        self
    }
    /// Shown at the low end.
    pub fn icon(mut self, i: Icon) -> Self {
        self.icon = Some(i);
        self
    }
    /// Only allow multiples of `v`, counted from the start of the range.
    pub fn step(mut self, v: f32) -> Self {
        self.step = v;
        self
    }
    /// Colour of the filled part; white by default.
    pub fn tint(mut self, c: Color) -> Self {
        self.tint = Some(c);
        self
    }
    /// How the value is written for assistive technology.
    pub fn format(mut self, f: impl Fn(f32) -> String + 'static) -> Self {
        self.format = Some(Box::new(f));
        self
    }
    /// Show it. The value only changes when the user changes it.
    pub fn show(mut self, ui: &mut Ui, value: &mut f32) -> Response {
        crate::widgets::dressed!(self, ui, show(value));
        let enabled = self.enabled;
        ui.disabled(!enabled, |ui| self.build(ui, value))
    }

    fn build(self, ui: &mut Ui, value: &mut f32) -> Response {
        let id = self.id.unwrap_or_else(|| ui.make_id(("thick-slider", &self.label)));
        let scale = Scale::new(&self.range, self.step);
        let drag = if self.vertical { Sense::DRAG } else { Sense::DRAG_SIDEWAYS };
        let mut resp = ui.interact(id, Sense::TAP | drag | Sense::FOCUS);
        let rail = Rail { r: resp.rect, vertical: self.vertical, pad: 0.0, k: row_scale(ui) };

        // Dragging is relative, so the value never jumps to the finger. The flag tells a
        // click from one with the keyboard, which has no place.
        let (mut pull, mut down): (f32, bool) = ui.state(id);
        let mut target = scale.fraction(*value);
        down |= resp.press_started;
        if resp.drag_started {
            pull = target;
        }
        if resp.dragged || resp.drag_stopped {
            pull += rail.forward(resp.drag_delta) / rail.travel();
            resp.changed |= assign(value, scale.value(pull));
            target = scale.fraction(*value);
        }
        if resp.clicked
            && down
            && let Some(p) = resp.pointer
        {
            resp.changed |= assign(value, scale.value(rail.fraction(p)));
            target = scale.fraction(*value);
        }
        ui.set_state(id, (pull, down && resp.pressed));
        if resp.focused {
            let v = scale.keys(ui, *value);
            if v != scale.clean(*value) {
                resp.changed |= assign(value, v);
                target = scale.fraction(v);
            }
        }
        let past = if resp.dragged { rubber((pull - pull.clamp(0.0, 1.0)) * rail.travel(), 20.0 * rail.k) } else { 0.0 };
        let text = formatted(&self.format, &scale, *value);
        ui.describe(id, Semantics::new(Role::Slider, &*self.label).value(text));
        if resp.hovered {
            ui.set_cursor(if resp.dragged { CursorIcon::Grabbing } else { CursorIcon::Pointer });
        }

        let follow = resp.dragged && scale.step == 0.0;
        let (at, _) = super::toggle::follow(ui, id.with("at"), target * 100.0, follow, Spring::new(0.36, 0.86), 600.0);
        let at = at / 100.0;
        let past = ui.animate(id.with("past"), past, if resp.dragged { Spring::TIGHT } else { Spring::BOUNCY });
        let hover = ui.animate_bool(id.with("hover"), resp.hovered, Spring::SMOOTH).clamp(0.0, 1.0);
        let press = ui.animate_bool(id.with("press"), resp.pressed, if resp.pressed { Spring::TIGHT } else { Spring::BOUNCY });

        let t = ui.theme();
        let k = rail.k;
        // A bar of a given thickness looks as it does at the usual scale.
        let (thick, u) = self.thickness.map_or((if self.vertical { 64.0 } else { 48.0 } * k, k), |v| (v, 1.0));
        let (tint, icon, focus) = (self.tint, self.icon, resp.focus_visible);
        let mut style = self.style.scaled(k).shrink(if self.vertical { 0.0 } else { 1.0 });
        style = if self.vertical { style.width(thick) } else { style.height(thick).min_width(0.0) };
        let node = Node::new(id, style).content_size(if self.vertical { vec2(thick, 120.0 * k) } else { vec2(200.0 * k, thick) });
        let control = ui.control_glass();
        ui.leaf(node.paint(move |p, r| {
            // The bar gets longer at the end it is pulled out of, and slimmer.
            let slim = past.abs() * 0.12 - 1.5 * u * press;
            let body = if rail.vertical {
                rect(r.x + slim, r.y - past.max(0.0), r.w - slim * 2.0, r.h + past.abs())
            } else {
                rect(r.x + past.min(0.0), r.y + slim, r.w + past.abs(), r.h - slim * 2.0)
            };
            let radius = (body.w.min(body.h) * 0.36).min(26.0 * u);
            let mut g = Glass { bezel: 16.0, refraction: 26.0, tint: Color::BLACK.with_alpha(lerp(0.10, 0.20, t.dark)), brightness: 0.0, ..control };
            g.glow += 0.25 * hover;
            if focus {
                focus_ring(p, body, radius, t.focus);
            }
            p.raised(|p| {
                p.glass(body, radius, &g, GlassState::default());
                let rail = Rail { r: body, ..rail };
                let full = rail.length() * at.clamp(0.0, 1.0);
                let color = tint.unwrap_or(Color::white(0.94));
                let lit = rail.bar(0.0, full, thick * 1.2);
                p.with_clip(body, radius, |p| {
                    p.shadow(lit, 0.0, Shadow::new(Color::black(0.22), 10.0, 0.0));
                    p.with_clip(lit, 0.0, |p| {
                        p.rect(body, radius, if rail.vertical { Fill::vertical(color.lighten(0.1), color) } else { Fill::horizontal(color, color.lighten(0.1)) });
                    });
                });
                // Both halves lie under the same curved surface.
                p.inset_shadow(body, radius, Shadow::new(Color::black(0.06), 12.0, -3.0));
                p.stroke(body, radius, 1.0, Fill::vertical(Color::white(0.7), Color::white(0.15)));
                if let Some(i) = icon {
                    // Two colours, so that it can be seen on both halves.
                    let side = (thick * 0.42).min(26.0 * u);
                    let near = body.w.min(body.h) * 0.5;
                    let c = if rail.vertical { vec2(body.center().x, body.bottom() - near) } else { vec2(body.x + near, body.center().y) };
                    let spot = Rect::from_center_size(c, Vec2::splat(side));
                    let dark = tint.map_or(Color::black(0.62), |c| c.on_color());
                    p.with_clip(rail.bar(full, rail.length(), thick * 1.2), 0.0, |p| p.icon(i, spot, Color::white(0.95)));
                    p.with_clip(lit, 0.0, |p| p.icon(i, spot, dark));
                }
            });
        }));
        resp
    }
}

// --- Range slider ------------------------------------------------------------

/// Picks a lower and an upper value with two knobs, which cannot pass each other.
///
/// ```no_run
/// # use synex_ui::prelude::*;
/// # fn demo(ui: &mut Ui, price: &mut (f32, f32)) {
/// RangeSlider::new(0.0..=500.0).label("Price").format(|v| format!("${v:.0}")).show(ui, price);
/// # }
/// ```
pub struct RangeSlider {
    range: RangeInclusive<f32>,
    step: f32,
    min_gap: f32,
    ticks: bool,
    label: Arc<str>,
    label_hidden: bool,
    show_value: bool,
    format: Option<Format>,
    tint: Option<Color>,
    enabled: bool,
    id: Option<Id>,
    style: Style,
}

impl RangeSlider {
    /// A slider over this range.
    pub fn new(range: RangeInclusive<f32>) -> Self {
        RangeSlider {
            range,
            step: 0.0,
            min_gap: 0.0,
            ticks: false,
            label: "".into(),
            label_hidden: false,
            show_value: true,
            format: None,
            tint: None,
            enabled: true,
            id: None,
            style: Style::column().gap(2.0).designed(),
        }
    }
    /// Shown above the slider, with both values at the other end of the line.
    pub fn label(mut self, text: impl Into<Arc<str>>) -> Self {
        self.label = text.into();
        self
    }
    /// Name the control for screen readers without showing the label.
    pub fn hidden_label(mut self, text: impl Into<Arc<str>>) -> Self {
        self.label = text.into();
        self.label_hidden = true;
        self
    }
    /// Do not show the values next to the label.
    pub fn hide_value(mut self) -> Self {
        self.show_value = false;
        self
    }
    /// Only allow multiples of `v`, counted from the start of the range.
    pub fn step(mut self, v: f32) -> Self {
        self.step = v;
        self
    }
    /// Mark the steps on the track.
    pub fn ticks(mut self) -> Self {
        self.ticks = true;
        self
    }
    /// Smallest distance between the two values.
    pub fn min_gap(mut self, v: f32) -> Self {
        self.min_gap = v;
        self
    }
    /// How a value is written.
    pub fn format(mut self, f: impl Fn(f32) -> String + 'static) -> Self {
        self.format = Some(Box::new(f));
        self
    }
    /// Colour of the track; the accent colour by default.
    pub fn tint(mut self, c: Color) -> Self {
        self.tint = Some(c);
        self
    }
    /// Show it with its lower and upper value.
    pub fn show(mut self, ui: &mut Ui, value: &mut (f32, f32)) -> Response {
        crate::widgets::dressed!(self, ui, show(value));
        let enabled = self.enabled;
        ui.disabled(!enabled, |ui| self.build(ui, value))
    }

    fn build(self, ui: &mut Ui, value: &mut (f32, f32)) -> Response {
        let id = self.id.unwrap_or_else(|| ui.make_id(("range-slider", &self.label)));
        let ends = [id.with("low"), id.with("high")];
        let scale = Scale::new(&self.range, self.step);
        let gap = if self.min_gap.is_finite() { self.min_gap.clamp(0.0, scale.span()) } else { 0.0 };
        let mut resp = ui.interact(id, Sense::DRAG_SIDEWAYS);
        let knobs = ends.map(|k| ui.interact(k, Sense::FOCUS));
        let size = row_scale(ui);
        let rail = Rail { r: resp.rect, vertical: false, pad: KNOB.x * 0.5 * size, k: size };
        let mut hold: Hold = ui.state(id);

        // Values in the wrong order are shown in the right one.
        let (a, b) = (scale.clean(value.0), scale.clean(value.1));
        let mut v = [a.min(b), a.max(b)];
        let before = v;
        // Each knob may go as far as the other one lets it.
        let limit = |v: &[f32; 2], i: usize, x: f32| {
            if i == 0 { x.min(v[1] - gap).max(scale.lo) } else { x.max(v[0] + gap).min(scale.hi) }
        };

        let pointer = resp.pointer.unwrap_or(resp.rect.center());
        let f = rail.fraction(pointer);
        let mut call = false;
        if resp.press_started {
            let d = v.map(|v| f - scale.fraction(v));
            // The nearer one, or the one on that side if they lie on each other.
            hold.knob = if v[0] == v[1] { (d[0] > 0.0) as usize } else { (d[1].abs() < d[0].abs()) as usize };
            let d = d[hold.knob];
            call = !rail.grabs(d);
            hold.offset = if call { 0.0 } else { d };
            ui.focus(ends[hold.knob]);
        }
        if resp.drag_started && v[0] == v[1] {
            // Now it is clear which one can go there.
            hold.knob = (resp.drag_delta.x > 0.0) as usize;
            ui.focus(ends[hold.knob]);
        }
        let i = hold.knob.min(1);
        let mut extra = 0.0;
        // The last bit of a quick drag comes together with letting go.
        if resp.dragged || call || (resp.drag_stopped && resp.pointer.is_some()) {
            let pull = f - hold.offset;
            v[i] = limit(&v, i, scale.value(pull));
            if resp.dragged {
                let free = scale.fraction(limit(&v, i, scale.lo + scale.span() * pull));
                extra = (free - scale.fraction(v[i])) * 0.18 + rubber((pull - free) * rail.travel(), 12.0 * size) / rail.travel();
            }
        }
        for k in 0..2 {
            if knobs[k].focused {
                v[k] = limit(&v, k, scale.keys(ui, v[k]));
            }
        }
        ui.set_state(id, hold);
        if v != before {
            *value = (v[0], v[1]);
            resp.changed = true;
        }
        if resp.hovered {
            ui.set_cursor(if resp.pressed { CursorIcon::Grabbing } else { CursorIcon::Pointer });
        }

        let text = v.map(|v| formatted(&self.format, &scale, v));
        for (k, text) in text.iter().enumerate() {
            let end = ["min", "max"][k];
            let label = if self.label.is_empty() { end.to_string() } else { format!("{} {end}", self.label) };
            ui.describe(ends[k], Semantics::new(Role::Slider, label).value(&**text));
        }
        ui.describe(id, Semantics::new(Role::Group, &*self.label).value(format!("{} – {}", text[0], text[1])));

        let near = (f - scale.fraction(v[0])).abs() > (f - scale.fraction(v[1])).abs();
        let views = [0, 1].map(|k| {
            let held = resp.pressed && i == k;
            let target = scale.fraction(v[k]) + if held { extra } else { 0.0 };
            let hovered = held || (resp.hovered && !resp.pressed && near as usize == k);
            let touch = Touch { held, follow: held && resp.dragged && scale.step == 0.0, hovered, focus: knobs[k].focus_visible };
            KnobView::new(ui, ends[k], target, &rail, touch)
        });

        let t = ui.theme();
        let accent = self.tint.unwrap_or(t.accent);
        let marks = if self.ticks { tick_marks(&scale, &rail) } else { Vec::new() };
        let node = Node::new(id, Style::row().height(28.0 * size)).paint({
            let t = t.clone();
            move |p, r| {
                let rail = Rail { r, ..rail };
                let (a, b) = (rail.px(views[0].at), rail.px(views[1].at));
                let past = |v: f32| (v - v.clamp(rail.px(0.0), rail.px(1.0))) * 0.8;
                let ends = (past(a).min(0.0), rail.length() + past(b).max(0.0));
                paint_track(p, &rail, &t, ends, (a, b), views[0].hover.max(views[1].hover), accent);
                paint_ticks(p, &rail, &t, &marks, a, b);
                paint_knobs(p, &rail, &t, &views);
            }
        });
        ui.add(Node::new(id.with("root"), self.style.scaled(size)), |ui| {
            let covered = resp.dragged && rail.travel() * (1.0 - views[i].at) < 110.0 * size;
            header(ui, id, &shown_label(&self.label, self.label_hidden), self.show_value.then(|| format!("{} – {}", text[0], text[1])), covered);
            ui.add(node, |ui| {
                ui.leaf(Node::new(id.with("natural"), Style::row().min_width(0.0)).content_size(vec2(180.0 * size, 28.0 * size)));
                for k in 0..2 {
                    knob_anchor(ui, ends[k], &rail, views[k].at);
                }
            });
        });
        let font = t.body_strong.clone();
        let samples = [formatted(&self.format, &scale, scale.lo), formatted(&self.format, &scale, scale.hi)];
        let w = widest(ui, &samples, &font);
        for k in 0..2 {
            value_bubble(ui, ends[k], &text[k], w, resp.dragged && i == k, views[k].speed, Side::Top);
        }
        resp
    }
}

// --- Stepper -----------------------------------------------------------------

/// A whole number between a minus and a plus button, in one pill of glass. Holding a
/// button repeats faster and faster; the digits roll like those of an odometer.
///
/// ```no_run
/// # use synex_ui::prelude::*;
/// # fn demo(ui: &mut Ui, guests: &mut i32) {
/// ui.stepper("Guests", guests, 1..=12);
/// Stepper::new(0..=500).step(10).format(|v| format!("{v} ms")).show(ui, guests);
/// # }
/// ```
pub struct Stepper {
    range: RangeInclusive<i32>,
    step: i32,
    label: Arc<str>,
    label_hidden: bool,
    description: Option<Arc<str>>,
    format: Option<Box<dyn Fn(i32) -> String>>,
    size: ControlSize,
    enabled: bool,
    id: Option<Id>,
    style: Style,
}

/// A button that is being held down.
#[derive(Clone, Copy, Debug, Default)]
struct Repeat {
    next: f64,
    count: u32,
}

impl Stepper {
    /// A stepper over this range.
    pub fn new(range: RangeInclusive<i32>) -> Self {
        Stepper {
            range,
            step: 1,
            label: "".into(),
            label_hidden: false,
            description: None,
            format: None,
            size: ControlSize::Medium,
            enabled: true,
            id: None,
            style: Style::row().gap(12.0).justify(Justify::SpaceBetween).designed(),
        }
    }
    /// Shown in front of the stepper.
    pub fn label(mut self, text: impl Into<Arc<str>>) -> Self {
        self.label = text.into();
        self
    }
    /// Name the control for screen readers without showing the label.
    pub fn hidden_label(mut self, text: impl Into<Arc<str>>) -> Self {
        self.label = text.into();
        self.label_hidden = true;
        self
    }
    /// A quieter line below the label.
    pub fn description(mut self, text: impl Into<Arc<str>>) -> Self {
        self.description = Some(text.into());
        self
    }
    /// How much one click adds.
    pub fn step(mut self, v: i32) -> Self {
        self.step = v.saturating_abs().max(1);
        self
    }
    /// How the value is written. Digits roll wherever they are in the text.
    pub fn format(mut self, f: impl Fn(i32) -> String + 'static) -> Self {
        self.format = Some(Box::new(f));
        self
    }
    /// Height and text size.
    pub fn control_size(mut self, s: ControlSize) -> Self {
        self.size = s;
        self
    }
    /// For tight places.
    pub fn small(self) -> Self {
        self.control_size(ControlSize::Small)
    }
    /// Show it. The value only changes when the user changes it.
    pub fn show(mut self, ui: &mut Ui, value: &mut i32) -> Response {
        crate::widgets::dressed!(self, ui, show(value));
        let enabled = self.enabled;
        ui.disabled(!enabled, |ui| self.build(ui, value))
    }

    fn build(self, ui: &mut Ui, value: &mut i32) -> Response {
        let id = self.id.unwrap_or_else(|| ui.make_id(("stepper", &self.label)));
        let (a, b) = (*self.range.start(), *self.range.end());
        let (lo, hi) = (a.min(b), a.max(b));
        let mut resp = ui.interact(id, Sense::FOCUS);
        let buttons = [(id.with("less"), -1i64), (id.with("more"), 1)];

        let before = *value;
        let mut now = (*value).clamp(lo, hi) as i64;
        let mut refused = 0.0;
        let step = self.step as i64;
        let mut go = |now: &mut i64, by: i64| {
            let to = (*now + by).clamp(lo as i64, hi as i64);
            if to == *now {
                refused = by.signum() as f32;
            }
            *now = to;
        };
        let hits = buttons.map(|(bid, dir)| {
            // A finger has to rest for a moment before it counts as holding the button.
            let r = ui.interact(bid, Sense::TAP | Sense::DRAG_HELD);
            for _ in 0..repeats(ui, &r) {
                go(&mut now, dir * step);
            }
            r
        });
        if resp.focused {
            for (key, by) in [
                (Key::Left, -step),
                (Key::Down, -step),
                (Key::Right, step),
                (Key::Up, step),
                (Key::PageDown, -step * 10),
                (Key::PageUp, step * 10),
                (Key::Home, i32::MIN as i64 * 2),
                (Key::End, i32::MAX as i64 * 2),
            ] {
                while ui.consume_key(Modifiers::NONE, key) {
                    go(&mut now, by);
                }
            }
        }
        // Only what the user did is written back; a value out of range is left alone.
        if now != before.clamp(lo, hi) as i64 {
            *value = now as i32;
            resp.changed = true;
        }
        for r in &hits {
            resp = resp.union(r);
        }

        let write = |v: i32| self.format.as_ref().map_or_else(|| v.to_string(), |f| f(v));
        let text = write(now as i32);
        ui.describe(id, Semantics::new(Role::Slider, &*self.label).value(&*text));

        let k = row_scale(ui);
        // At the end of the range the number bumps against the wall.
        let bump_id = id.with("bump");
        let bump = ui.animate(bump_id, 0.0, Spring::new(0.3, 0.45));
        if refused != 0.0 && hits.iter().any(|r| r.press_started) {
            ui.impulse(bump_id, refused * 160.0 * k);
        }

        let t = ui.theme();
        let (h, _, text_size, icon_size) = self.size.metrics(&t);
        let font = TextStyle { size: text_size, ..t.body_strong.clone() };
        // Room for the longest value, unless the range is practically endless.
        let ends = [write(lo), write(hi)].map(|s| if s.chars().count() <= 9 { s } else { String::new() });
        let room = widest(ui, &ends, &font).max(h * 0.7);

        let label_id = id.with("text");
        ui.add(Node::new(id.with("root"), self.style.scaled(k)), |ui| {
            let label = shown_label(&self.label, self.label_hidden);
            if !label.is_empty() || self.description.is_some() {
                ui.add(Node::new(label_id, Style::column().gap(2.0 * k).min_width(0.0)), |ui| {
                    if !label.is_empty() {
                        ui.text_node(id.with("label"), Style::row(), TextSpec::new(label.clone(), t.body.clone()).wrap(), t.text);
                    }
                    if let Some(d) = self.description.clone() {
                        ui.text_node(id.with("description"), Style::row(), TextSpec::new(d, t.caption.clone()).wrap(), t.text_secondary);
                    }
                });
            }
            let radii = t.control_corners();
            let mut pill = Node::new(id, Style::row().height(h).shrink(0.0).gap(2.0 * k)).glass(t.glass_control, radii, GlassState::default());
            if resp.focus_visible {
                let c = t.focus;
                pill = pill.paint_over(move |p, r| focus_ring(p, r, radii, c));
            }
            ui.add(pill, |ui| {
                for (i, (bid, dir)) in buttons.into_iter().enumerate() {
                    if i == 1 {
                        ui.add(Node::new(id.with("window"), Style::row().height(h)).offset(vec2(bump, 0.0)), |ui| rolling_text(ui, id.with("digits"), &text, now, &font, room));
                    }
                    let r = hits[i];
                    let name = if dir < 0 { "Decrease" } else { "Increase" };
                    let name = if self.label.is_empty() { name.to_string() } else { ui.tr_with(if dir < 0 { "Decrease {}" } else { "Increase {}" }, &self.label) };
                    ui.describe(bid, Semantics::new(Role::Button, name));
                    let free = if dir < 0 { now > lo as i64 } else { now < hi as i64 };
                    if r.hovered && free {
                        ui.set_cursor(CursorIcon::Pointer);
                    }
                    let hover = ui.animate_bool(bid.with("hover"), r.hovered && free, Spring::SMOOTH);
                    let press = ui.animate_bool(bid.with("press"), r.pressed, if r.pressed { Spring::TIGHT } else { Spring::BOUNCY });
                    let alive = ui.animate_bool(bid.with("alive"), free, Spring::SMOOTH);
                    let (light, fg) = (t.fill_hover.fade(hover + 0.7 * press.max(0.0) * alive), t.text.lerp(t.text_tertiary.fade(0.7), 1.0 - alive));
                    let icon = if dir < 0 { icons::MINUS } else { icons::PLUS };
                    ui.leaf(Node::new(bid, Style::row().size(h, h).shrink(0.0)).paint(move |p, r| {
                        p.rect(r.expand(-3.0 * k), radii.inset(3.0 * k), light);
                        p.icon(icon, r.centered_square(icon_size * (1.0 - 0.14 * press)), fg);
                    }));
                }
            });
        });
        resp
    }
}

/// How often a held button acts in this frame: at once, then after a pause again and
/// again in ever shorter intervals.
fn repeats(ui: &mut Ui, r: &Response) -> u32 {
    let now = ui.time();
    let mut s: Repeat = ui.state(r.id);
    let mut n = 0;
    if r.press_started {
        s = Repeat { next: now + 0.36, count: 0 };
        n = 1;
    } else if r.pressed && r.hovered {
        while s.next <= now && n < 32 {
            n += 1;
            s.count += 1;
            s.next += (0.15 * 0.9f64.powi(s.count.min(100) as i32)).max(0.018);
        }
    }
    if r.pressed {
        ui.request_repaint_after((s.next - now).max(0.0) as f32);
    }
    ui.set_state(r.id, s);
    n
}

/// One character of a [`rolling_text`], counted from the right so that units stay units.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Column {
    ch: char,
    /// Left edge relative to the middle of the text.
    x: f32,
    w: f32,
    leaving: bool,
}

#[derive(Clone, Debug, Default)]
struct Rolling {
    columns: Vec<Column>,
    order: i64,
    shown: bool,
}

/// Text whose digits roll up or down when it changes. `order` decides the direction. At
/// least `min_width` wide; the width follows longer texts smoothly.
fn rolling_text(ui: &mut Ui, id: Id, text: &str, order: i64, font: &TextStyle, min_width: f32) {
    let mut s: Rolling = ui.state(id);
    let mut advance = |c: char| {
        let c = if c.is_ascii_digit() { '0' } else { c };
        ui.layout_text(&TextSpec::new(c.to_string(), font.clone()), None).size.x
    };
    let chars: Vec<char> = text.chars().rev().take(24).collect();
    let widths: Vec<f32> = chars.iter().map(|c| if *c == ' ' { font.size * 0.28 } else { advance(*c) }).collect();
    let total: f32 = widths.iter().sum();
    let up = order >= s.order;
    let digit = |c: char| c.to_digit(10).map(|d| d as f32);

    let mut views = Vec::with_capacity(chars.len());
    let mut right = total * 0.5;
    for i in 0..chars.len().max(s.columns.len()) {
        let key = id.with(i);
        let old = s.columns.get(i).copied();
        let col = match chars.get(i) {
            Some(ch) => {
                right -= widths[i];
                Column { ch: *ch, x: right, w: widths[i], leaving: false }
            }
            None => Column { leaving: true, ..old.unwrap_or(Column { ch: ' ', x: 0.0, w: 0.0, leaving: true }) },
        };
        let roll_id = key.with("roll");
        let mut roll = ui.animate(roll_id, 0.0, Spring::new(0.38, 0.82));
        let fresh = old.is_none_or(|o| o.leaving);
        let from = if fresh { (!col.leaving).then_some(0.0) } else { old.and_then(|o| digit(o.ch)) };
        if s.shown
            && !col.leaving
            && let (Some(a), Some(b)) = (from, digit(col.ch))
            && a != b
        {
            // The short way round in the direction of the change: from 9 up to 0 is one step.
            let mut d = b - a;
            if up && d < 0.0 {
                d += 10.0;
            } else if !up && d > 0.0 {
                d -= 10.0;
            }
            let speed = ui.velocity(roll_id);
            roll = (roll - d) % 10.0;
            ui.set_animation(roll_id, roll);
            ui.impulse(roll_id, speed);
            ui.animate(roll_id, 0.0, Spring::new(0.38, 0.82));
        }
        let alpha = ui.animate_from(key.with("alpha"), if s.shown { 0.0 } else { 1.0 }, if col.leaving { 0.0 } else { 1.0 }, Spring::new(0.24, 1.0));
        if fresh && !col.leaving {
            ui.set_animation(key.with("x"), col.x);
        }
        let x = ui.animate(key.with("x"), col.x, Spring::new(0.3, 0.9));
        if i < s.columns.len() {
            s.columns[i] = col;
        } else {
            s.columns.push(col);
        }
        if alpha > 0.01 {
            views.push((col, x, roll, alpha.clamp(0.0, 1.0)));
        }
    }
    s.order = order;
    s.shown = true;
    // Forget what has faded away at the left.
    while s.columns.len() > chars.len() && ui.animate(id.with(s.columns.len() - 1).with("alpha"), 0.0, Spring::new(0.24, 1.0)) < 0.01 {
        s.columns.pop();
    }
    ui.set_state(id, s);

    let w = ui.animate(id.with("width"), total.max(min_width), Spring::new(0.3, 0.9));
    let color = ui.theme().text;
    let font = font.clone();
    ui.leaf(Node::new(id, Style::row().size(w, Len::FULL).shrink(0.0)).paint(move |p, r| {
        let line = font.size * 1.45;
        let first = views.iter().filter(|v| !v.0.leaving).count();
        p.with_clip(r.expand2(4.0, 0.0), 0.0, |p| for (i, (col, x, roll, alpha)) in views.into_iter().enumerate() {
            let mut glyph = |ch: char, dy: f32| {
                let l = p.layout_text(&TextSpec::new(ch.to_string(), font.clone()), None);
                let at = vec2(r.center().x + x + (col.w - l.size.x) * 0.5, r.center().y + dy - l.size.y * 0.5);
                let fade = 1.0 - (dy.abs() / (line * 0.85)).min(1.0);
                p.text(&l, at, color.fade(alpha * fade));
            };
            match digit(col.ch) {
                Some(d) => {
                    // `roll` is how many steps the wheel still has to go.
                    let base = roll.floor();
                    for k in [base, base + 1.0] {
                        let shown = (d + k).rem_euclid(10.0) as u32;
                        // A new digit in front comes out of nothing, not out of a zero.
                        if shown == 0 && d != 0.0 && i + 1 >= first {
                            continue;
                        }
                        glyph(char::from_digit(shown, 10).unwrap_or('0'), (k - roll) * line);
                    }
                }
                None => glyph(col.ch, 0.0),
            }
        });
    }));
}

// --- Rating ------------------------------------------------------------------

/// Stars to give a mark with. They light up under the pointer, and a small bounce runs
/// through them when one is clicked. Clicking the current mark again takes it back.
///
/// ```no_run
/// # use synex_ui::prelude::*;
/// # fn demo(ui: &mut Ui, stars: &mut f32) {
/// Rating::new(5).label("Your rating").show(ui, stars);
/// Rating::new(5).read_only().show(ui, &mut 4.3);
/// # }
/// ```
pub struct Rating {
    max: usize,
    label: Arc<str>,
    label_hidden: bool,
    half: bool,
    read_only: bool,
    star: Option<f32>,
    icons: (Icon, Icon),
    tint: Option<Color>,
    enabled: bool,
    id: Option<Id>,
    style: Style,
}

/// The bounce that runs through the stars.
#[derive(Clone, Copy, Debug, Default)]
struct Wave {
    start: f64,
    next: usize,
    end: usize,
}

impl Rating {
    /// Up to `max` stars, at most 50.
    pub fn new(max: usize) -> Self {
        Rating {
            max: max.min(50),
            label: "".into(),
            label_hidden: false,
            half: false,
            read_only: false,
            star: None,
            icons: (icons::STAR, icons::STAR_FILLED),
            tint: None,
            enabled: true,
            id: None,
            style: Style::row().shrink(0.0),
        }
    }
    /// Name for assistive technology; it is not drawn.
    pub fn label(mut self, text: impl Into<Arc<str>>) -> Self {
        self.label = text.into();
        self
    }
    /// Name the control for screen readers without showing the label.
    pub fn hidden_label(mut self, text: impl Into<Arc<str>>) -> Self {
        self.label = text.into();
        self.label_hidden = true;
        self
    }
    /// Allow half stars.
    pub fn half_steps(mut self) -> Self {
        self.half = true;
        self
    }
    /// Only show the value, which may be any fraction.
    pub fn read_only(mut self) -> Self {
        self.read_only = true;
        self
    }
    /// Size of a star.
    pub fn star_size(mut self, v: f32) -> Self {
        self.star = Some(v.clamp(6.0, 200.0));
        self
    }
    /// Other pictures, such as hearts.
    pub fn icons(mut self, empty: Icon, full: Icon) -> Self {
        self.icons = (empty, full);
        self
    }
    /// Colour of the lit stars.
    pub fn tint(mut self, c: Color) -> Self {
        self.tint = Some(c);
        self
    }
    /// Show it. The value goes from 0 to the number of stars.
    pub fn show(mut self, ui: &mut Ui, value: &mut f32) -> Response {
        crate::widgets::dressed!(self, ui, show(value));
        let enabled = self.enabled;
        ui.disabled(!enabled, |ui| self.build(ui, value))
    }

    fn build(self, ui: &mut Ui, value: &mut f32) -> Response {
        let id = self.id.unwrap_or_else(|| ui.make_id(("rating", &self.label)));
        let mut resp = ui.interact(id, if self.read_only { Sense::HOVER } else { Sense::TAP | Sense::FOCUS });
        let max = self.max as f32;
        let unit = if self.half { 0.5 } else { 1.0 };
        let (star, k) = self.star.map_or((24.0 * row_scale(ui), row_scale(ui)), |v| (v, 1.0));
        let cell = star * 1.18;
        let clean = |v: f32| if v.is_nan() { 0.0 } else { v.clamp(0.0, max) };
        let mut now = clean(*value);
        let before = now;

        // The mark under the pointer.
        let x = resp.pointer.map_or(0.0, |p| p.x - resp.rect.x);
        let aim = clean(((x / cell).max(0.01) / unit).ceil() * unit);
        let preview = (resp.hovered && !self.read_only).then_some(aim);
        let mut wave: Wave = ui.state(id);
        let down: bool = ui.state(id);
        if resp.clicked && (down || resp.press_started) {
            now = if aim == now { 0.0 } else { aim };
        }
        ui.set_state(id, (down || resp.press_started) && resp.pressed);
        if resp.focused {
            for (key, to) in [
                (Key::Left, now - unit),
                (Key::Down, now - unit),
                (Key::Right, now + unit),
                (Key::Up, now + unit),
                (Key::Home, 0.0),
                (Key::End, max),
            ] {
                if ui.consume_key(Modifiers::NONE, key) {
                    now = clean((to / unit).round() * unit);
                }
            }
        }
        if now != before {
            *value = now;
            resp.changed = true;
            wave = Wave { start: ui.time(), next: 0, end: now.ceil() as usize };
        }
        let mut s = Semantics::new(Role::Slider, &*self.label);
        s = s.value(format!("{} / {}", Scale { lo: 0.0, hi: max, step: if self.read_only { 0.1 } else { unit } }.text(now), self.max));
        ui.describe(id, s);
        if preview.is_some() {
            ui.set_cursor(CursorIcon::Pointer);
        }

        // One star after the other gets a push.
        const DELAY: f64 = 0.035;
        while wave.next < wave.end && ui.time() - wave.start >= wave.next as f64 * DELAY {
            ui.impulse(id.with(("jump", wave.next)), 5.5);
            wave.next += 1;
        }
        if wave.next < wave.end {
            ui.request_repaint();
        }
        ui.set_state(id, wave);

        let t = ui.theme();
        let gold = self.tint.unwrap_or(t.warning.lerp(Color::hex(0xFFC21A), lerp(0.45, 0.7, t.dark)));
        let quiet = t.text_tertiary;
        let shown = preview.unwrap_or(now);
        let ghost = ui.animate_bool(id.with("ghost"), preview.is_some_and(|v| v != now), Spring::SMOOTH).clamp(0.0, 1.0);
        let stars: Vec<(f32, f32)> = (0..self.max)
            .map(|i| {
                let lit = ui.animate(id.with(("lit", i)), (shown - i as f32).clamp(0.0, 1.0), Spring::new(0.2, 1.0));
                let jump = ui.animate(id.with(("jump", i)), 0.0, Spring::new(0.4, 0.42));
                // Stars near the pointer lean towards it.
                let near = if preview.is_some() { (1.0 - ((x / cell - i as f32 - 0.5).abs() / 1.6)).max(0.0) } else { 0.0 };
                let near = ui.animate(id.with(("near", i)), near, Spring::new(0.25, 0.8));
                (lit, 1.0 + jump + 0.16 * near - if resp.pressed { 0.08 * near } else { 0.0 })
            })
            .collect();
        let (icons, focus) = (self.icons, resp.focus_visible);
        let style = self.style.size(cell * max, (star * 1.35).max(24.0 * k));
        ui.leaf(Node::new(id, style).paint(move |p, r| {
            if focus {
                focus_ring(p, r, 8.0 * k, t.focus);
            }
            for (i, (lit, scale)) in stars.into_iter().enumerate() {
                let c = vec2(r.x + cell * (i as f32 + 0.5), r.center().y - (scale - 1.0).max(0.0) * star * 0.18);
                let spot = Rect::from_center_size(c, Vec2::splat(star * scale.max(0.1)));
                if !p.is_visible(spot) {
                    continue;
                }
                if lit < 0.999 {
                    p.icon(icons.0, spot, quiet);
                }
                if lit > 0.001 {
                    let part = rect(spot.x, spot.y - 2.0, spot.w * lit, spot.h + 4.0);
                    p.with_clip(part, 0.0, |p| p.icon(icons.1, spot, gold.fade(1.0 - 0.25 * ghost)));
                }
            }
        }));
        resp
    }
}

// --- Knob --------------------------------------------------------------------

/// A rotary control. Drag up or down (with Shift for fine steps), turn the wheel over it,
/// or use the arrow keys. A double click goes back to [`default_value`](Knob::default_value).
///
/// ```no_run
/// # use synex_ui::prelude::*;
/// # fn demo(ui: &mut Ui, gain: &mut f32) {
/// Knob::new(-12.0..=12.0).label("Gain").fill_from(0.0).default_value(0.0).show(ui, gain);
/// # }
/// ```
pub struct Knob {
    range: RangeInclusive<f32>,
    step: f32,
    label: Arc<str>,
    label_hidden: bool,
    diameter: Option<f32>,
    format: Option<Format>,
    default: Option<f32>,
    origin: Option<f32>,
    tint: Option<Color>,
    enabled: bool,
    id: Option<Id>,
    style: Style,
}

#[derive(Clone, Copy, Debug, Default)]
struct KnobState {
    hold: Hold,
    /// Value before rounding to steps, while it is dragged or turned.
    raw: f32,
    /// When the wheel may be used: not while the page is scrolled under the pointer.
    armed: f64,
}

impl Knob {
    /// A knob over this range.
    pub fn new(range: RangeInclusive<f32>) -> Self {
        Knob {
            range,
            step: 0.0,
            label: "".into(),
            label_hidden: false,
            diameter: None,
            format: None,
            default: None,
            origin: None,
            tint: None,
            enabled: true,
            id: None,
            style: Style::column().gap(4.0).align(Align::Center).shrink(0.0).designed(),
        }
    }
    /// Shown below the knob.
    pub fn label(mut self, text: impl Into<Arc<str>>) -> Self {
        self.label = text.into();
        self
    }
    /// Name the control for screen readers without showing the label.
    pub fn hidden_label(mut self, text: impl Into<Arc<str>>) -> Self {
        self.label = text.into();
        self.label_hidden = true;
        self
    }
    /// Diameter including the arc.
    pub fn diameter(mut self, v: f32) -> Self {
        self.diameter = Some(v.clamp(32.0, 400.0));
        self
    }
    /// Only allow multiples of `v`, counted from the start of the range.
    pub fn step(mut self, v: f32) -> Self {
        self.step = v;
        self
    }
    /// How the value in the middle is written.
    pub fn format(mut self, f: impl Fn(f32) -> String + 'static) -> Self {
        self.format = Some(Box::new(f));
        self
    }
    /// A double click goes back to this value.
    pub fn default_value(mut self, v: f32) -> Self {
        self.default = Some(v);
        self
    }
    /// Light the arc from this value instead of from the start.
    pub fn fill_from(mut self, v: f32) -> Self {
        self.origin = Some(v);
        self
    }
    /// Colour of the arc; the accent colour by default.
    pub fn tint(mut self, c: Color) -> Self {
        self.tint = Some(c);
        self
    }
    /// Show it. The value only changes when the user changes it.
    pub fn show(mut self, ui: &mut Ui, value: &mut f32) -> Response {
        crate::widgets::dressed!(self, ui, show(value));
        let enabled = self.enabled;
        ui.disabled(!enabled, |ui| self.build(ui, value))
    }

    fn build(self, ui: &mut Ui, value: &mut f32) -> Response {
        let id = self.id.unwrap_or_else(|| ui.make_id(("knob", &self.label)));
        let scale = Scale::new(&self.range, self.step);
        let mut resp = ui.interact(id, Sense::DRAG | Sense::FOCUS | Sense::SCROLL);
        let mut s: KnobState = ui.state(id);
        let pointer = resp.pointer.unwrap_or_default();
        let fine = if ui.modifiers().shift { 0.1 } else { 1.0 };

        if resp.press_started {
            s.raw = scale.clean(*value);
            s.hold.done = s.hold.press(ui.time(), pointer) && self.default.is_some();
            if let (true, Some(v)) = (s.hold.done, self.default) {
                resp.changed |= assign(value, scale.snap(v));
            }
        }
        if (resp.dragged || resp.drag_stopped) && !s.hold.done {
            // 160 px for the whole range, up and to the right is more.
            let d = resp.drag_delta.x * 0.6 - resp.drag_delta.y;
            s.raw = scale.clean(s.raw + d * fine * scale.span() / 160.0);
            resp.changed |= assign(value, scale.snap(s.raw));
        }
        // A wheel that was already turning when the pointer got here belongs to the page.
        let wheel = ui.wheel(id).y;
        if !resp.hovered || (wheel != 0.0 && ui.time() < s.armed) {
            s.armed = ui.time() + 0.25;
            s.raw = scale.clean(*value);
        } else if wheel != 0.0 && resp.enabled {
            let per_notch = if scale.step > 0.0 { scale.step } else { scale.span() / 50.0 };
            if scale.snap(s.raw) != scale.clean(*value) {
                s.raw = scale.clean(*value);
            }
            s.raw = scale.clean(s.raw + wheel / 60.0 * per_notch * if scale.step > 0.0 { 1.0 } else { fine });
            resp.changed |= assign(value, scale.snap(s.raw));
            ui.take_wheel(false, true);
        }
        if resp.focused {
            let v = scale.keys(ui, *value);
            if v != scale.clean(*value) {
                resp.changed |= assign(value, v);
            }
        }
        ui.set_state(id, s);
        let text = formatted(&self.format, &scale, *value);
        ui.describe(id, Semantics::new(Role::Slider, &*self.label).value(&*text));
        if resp.hovered {
            ui.set_cursor(CursorIcon::ResizeV);
        }

        let f = ui.animate(id.with("at"), scale.fraction(*value) * 100.0, if resp.dragged { Spring::TIGHT } else { Spring::new(0.4, 0.7) }) / 100.0;
        let hover = ui.animate_bool(id.with("hover"), resp.hovered, Spring::SMOOTH);
        let held = ui.animate_bool(id.with("held"), resp.pressed, lift_spring(resp.pressed));
        let t = ui.theme();
        let accent = self.tint.unwrap_or(t.accent);
        let from = self.origin.map_or(0.0, |v| scale.fraction(v));
        let k = row_scale(ui);
        // One of a given size looks as it does at the usual scale.
        let (d, u) = self.diameter.map_or((76.0 * k, k), |d| (d, 1.0));
        let focus = resp.focus_visible;
        let font = TextStyle { size: (d * 0.175).clamp(10.0 * u, 40.0 * u), ..t.body_strong.clone() };
        let quiet = t.text_secondary;
        let control = ui.control_glass();
        let dial = Node::new(id, Style::row().size(d, d).shrink(0.0)).paint({
            let t = t.clone();
            move |p, r| {
                use std::f32::consts::PI;
                const START: f32 = PI * 0.75;
                const SWEEP: f32 = PI * 1.5;
                let c = r.center();
                let width = (d * 0.055).max(3.0 * u) + 0.8 * u * held;
                let ring = d * 0.5 - 2.5 * u;
                if focus {
                    focus_ring(p, r, Radii::PILL, t.focus);
                }
                p.arc(c, ring, width, START, SWEEP, t.fill_pressed);
                p.arc(c, ring, width, START + SWEEP * from, SWEEP * (f.clamp(-0.02, 1.02) - from), Fill::horizontal(accent.darken(0.05), accent.lighten(0.2)));
                let radius = (ring - width * 0.5) * (0.83 + 0.03 * held);
                let mut g = Glass { bezel: 14.0, refraction: 22.0, shadow_blur: 12.0, shadow_y: 4.0, ..control };
                g.glow += 0.3 * hover + 0.2 * held;
                g.brightness += 0.03 * hover;
                p.raised(|p| {
                    // The light turns with the knob.
                    let dir = Vec2::from_angle(START + SWEEP * f);
                    let state = GlassState { amount: 1.0, touch: Some((c + dir * radius * 0.8, 0.25 + 0.45 * held)) };
                    p.glass(Rect::from_center_size(c, Vec2::splat(radius * 2.0)), Radii::PILL, &g, state);
                    p.line(c + dir * (radius * 0.72), c + dir * (radius * 0.88), (d * 0.045).max(2.5 * u), t.text);
                    p.text_centered(&TextSpec::new(text, font), Rect::from_center_size(c, vec2(radius * 1.36, radius)), t.text);
                });
            }
        });
        ui.add(Node::new(id.with("root"), self.style.scaled(k)), |ui| {
            ui.leaf(dial);
            if !self.label_hidden && !self.label.is_empty() {
                ui.text_node(id.with("label"), Style::row(), TextSpec::new(self.label, t.caption.clone()).ellipsis(), quiet);
            }
        });
        resp
    }
}

impl Ui {
    /// Picks a value from a range. See [`Slider`].
    pub fn slider(&mut self, label: impl Into<Arc<str>>, value: &mut f32, range: RangeInclusive<f32>) -> Response {
        Slider::new(range).label(label).show(self, value)
    }
    /// Picks a lower and an upper value. See [`RangeSlider`].
    pub fn range_slider(&mut self, label: impl Into<Arc<str>>, value: &mut (f32, f32), range: RangeInclusive<f32>) -> Response {
        RangeSlider::new(range).label(label).show(self, value)
    }
    /// A whole number with minus and plus buttons. See [`Stepper`].
    pub fn stepper(&mut self, label: impl Into<Arc<str>>, value: &mut i32, range: RangeInclusive<i32>) -> Response {
        Stepper::new(range).label(label).show(self, value)
    }
    /// One to five stars. See [`Rating`].
    pub fn rating(&mut self, label: impl Into<Arc<str>>, stars: &mut f32) -> Response {
        Rating::new(5).label(label).show(self, stars)
    }
    /// A rotary control. See [`Knob`].
    pub fn knob(&mut self, label: impl Into<Arc<str>>, value: &mut f32, range: RangeInclusive<f32>) -> Response {
        Knob::new(range).label(label).show(self, value)
    }
}
