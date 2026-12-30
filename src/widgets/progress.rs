//! Progress bars, rings, spinners, skeletons and liquid gauges.

use super::chart::draw::band;
use super::list::row_scale;
use super::styled;
use crate::anim::Spring;
use crate::color::{Color, Fill};
use crate::geom::{Radii, Rect, Vec2, rect, vec2};
use crate::icons;
use crate::id::Id;
use crate::paint::{Blob, GlassState, Painter, Shadow};
use crate::style::{Align, Justify, Len, Style, Styled};
use crate::text::{TextSpec, TextStyle};
use crate::theme::{Body, Glass, Theme};
use crate::ui::{Node, Response, Role, Semantics, Sense, Ui};
use std::f32::consts::{FRAC_PI_2, PI, TAU};
use std::sync::Arc;

/// Seconds for a motion that repeats, asking for the next frame only while the node
/// can be seen. With reduced motion the time stands still.
fn looping(ui: &mut Ui, id: Id) -> f64 {
    if ui.reduced_motion() {
        return 0.45;
    }
    if ui.screen_rect(id).is_none_or(|r| !r.is_empty()) {
        ui.request_repaint_endless();
    }
    ui.time()
}

/// Position in a cycle of `period` seconds, 0..1.
fn cycle(time: f64, period: f64) -> f32 {
    (time / period).rem_euclid(1.0) as f32
}

fn share(v: f32) -> f32 {
    if v.is_finite() { v.clamp(0.0, 1.0) } else { 0.0 }
}

/// Like `clamp`, but not-a-number becomes the lower end.
fn within(v: f32, lo: f32, hi: f32) -> f32 {
    v.max(lo).min(hi)
}

/// Whole percents that only say 100 when everything is done.
fn percent(v: f32) -> String {
    let v = share(v);
    format!("{}%", if v >= 1.0 { 100 } else { (v * 100.0).round().min(99.0) as i32 })
}

/// The number to show for `v`: it counts, but never beyond the value.
fn counting(ui: &mut Ui, id: Id, v: f32) -> f32 {
    ui.animate_from(id.with("count"), 0.0, v, Spring::new(0.5, 1.0))
}

fn smooth(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

// --- Bar -----------------------------------------------------------------------

/// A glass tube that fills with glowing liquid.
///
/// ```no_run
/// # use synex_ui::prelude::*;
/// # fn demo(ui: &mut Ui, done: f32) {
/// ProgressBar::new(done).label("Uploading").percent().show(ui);
/// ProgressBar::indeterminate().show(ui);
/// # }
/// ```
pub struct ProgressBar {
    /// `None` while nobody knows how long it takes.
    value: Option<f32>,
    label: Arc<str>,
    text: Option<Arc<str>>,
    percent: bool,
    color: Option<Color>,
    thickness: Option<f32>,
    id: Option<Id>,
    style: Style,
}
styled!(ProgressBar);

impl ProgressBar {
    /// `value` runs from 0 to 1.
    pub fn new(value: f32) -> Self {
        ProgressBar {
            value: Some(share(value)),
            label: "".into(),
            text: None,
            percent: false,
            color: None,
            thickness: None,
            id: None,
            style: Style::column().gap(8.0).min_width(0.0).shrink(1.0).designed(),
        }
    }
    /// A drop that runs back and forth. When the length becomes known, switch to
    /// [`ProgressBar::new`] with the same label or id; the drop turns into the bar.
    pub fn indeterminate() -> Self {
        ProgressBar { value: None, ..ProgressBar::new(0.0) }
    }
    /// Text above the bar.
    pub fn label(mut self, s: impl Into<Arc<str>>) -> Self {
        self.label = s.into();
        self
    }
    /// Show the percentage above the end of the bar.
    pub fn percent(mut self) -> Self {
        self.percent = true;
        self
    }
    /// Show this text there instead, such as `3.2 of 8 MB`.
    pub fn value_text(mut self, s: impl Into<Arc<str>>) -> Self {
        self.text = Some(s.into());
        self
    }
    /// Colour to use instead of the one from the theme.
    pub fn color(mut self, c: Color) -> Self {
        self.color = Some(c);
        self
    }
    /// Height of the tube, 14 by default.
    pub fn thickness(mut self, px: f32) -> Self {
        self.thickness = Some(within(px, 2.0, 200.0));
        self
    }
    /// A fixed id, for widgets that change their place or share their name.
    pub fn id(mut self, id: Id) -> Self {
        self.id = Some(id);
        self
    }

    /// Draw the bar.
    pub fn show(mut self, ui: &mut Ui) -> Response {
        crate::widgets::dressed!(self, ui, show());
        let id = self.id.unwrap_or_else(|| ui.make_id(("progress-bar", &self.label)));
        let tube = id.with("tube");
        let resp = ui.interact(tube, Sense::HOVER);
        let t = ui.theme();
        let color = self.color.unwrap_or(t.accent);
        let color = ui.animate_color(id.with("color"), color, Spring::SMOOTH);

        // Both ends of the liquid, as shares of the tube.
        let (start, end) = (id.with("start"), id.with("end"));
        let (from, to) = match self.value {
            Some(v) => (ui.animate(start, 0.0, Spring::new(0.4, 0.9)), ui.animate_from(end, 0.0, v, Spring::new(0.55, 0.82))),
            None => {
                let (a, b) = running_drop(looping(ui, tube));
                ui.set_animation(start, a);
                ui.set_animation(end, b);
                (a, b)
            }
        };
        // The front ripples while it moves and calms down afterwards.
        let speed = if self.value.is_some() { ui.velocity(end).abs() } else { 0.7 };
        let stir = id.with("stir");
        let calm = if speed > 0.05 { (speed * 2.0).min(1.0) } else { 0.0 };
        let ripple = ui.animate(stir, calm, Spring::new(if calm > 0.0 { 0.2 } else { 0.7 }, 1.0)).clamp(0.0, 1.0);
        let phase = (ui.time() * 11.0).rem_euclid(std::f64::consts::TAU) as f32;

        let shown = match (&self.text, self.value) {
            (Some(s), _) => Some(s.clone()),
            (None, Some(v)) if self.percent => Some(percent(counting(ui, id, v)).into()),
            _ => None,
        };
        let name = if self.label.is_empty() { "Progress" } else { &*self.label };
        let mut about = Semantics::new(Role::Progress, name);
        about.value = self.text.as_deref().map(str::to_string).or(self.value.map(percent));
        ui.describe(id, about);

        let k = row_scale(ui);
        let (h, u) = self.thickness.map_or((14.0 * k, k), |h| (h, 1.0));
        let glass = tube_glass(&t, h);
        ui.add(Node::new(id, self.style.scaled(k)), |ui| {
            if !self.label.is_empty() || shown.is_some() {
                let row = ui.make_id("row");
                ui.add(Node::new(row, Style::row().gap(12.0 * k)), |ui| {
                    let a = ui.make_id("label");
                    ui.text_node(a, Style::row().grow(1.0), TextSpec::new(self.label.clone(), t.body.clone()).ellipsis(), t.text);
                    if let Some(s) = shown {
                        let b = ui.make_id("value");
                        ui.text_node(b, Style::row().shrink(0.0), TextSpec::new(s, TextStyle { size: 13.0 * k, weight: 600, ..t.body.clone() }), t.text_secondary);
                    }
                });
            }
            let dark = t.dark;
            let n = Node::new(tube, Style::row().height(h).shrink(0.0)).glass(glass, Radii::PILL, GlassState::default()).paint(move |p, r| {
                let inside = r.expand(-(h * 0.18).clamp(0.5 * u, 4.0 * u));
                draw_liquid(p, r, inside, (from, to), color, ripple, phase, dark);
            });
            ui.leaf(n);
        });
        resp
    }
}

/// Where the drop of an indeterminate bar is. It stretches when it is fast and gathers
/// at the ends.
fn running_drop(time: f64) -> (f32, f32) {
    let t = cycle(time, 2.8) * 2.0;
    let (forward, t) = (t < 1.0, t.fract());
    let (tail, head) = (smooth((t - 0.22) / 0.72), smooth(t / 0.72));
    let small = 0.14;
    let (a, b) = (tail * (1.0 - small), small + head * (1.0 - small));
    if forward { (a, b) } else { (1.0 - b, 1.0 - a) }
}

/// Clear, slightly recessed glass for tubes and vessels.
fn tube_glass(t: &Theme, h: f32) -> Glass {
    Glass {
        blur: 3.0,
        refraction: (h * 0.8).min(24.0),
        bezel: h * 0.5,
        tint: t.well.lerp(t.fill, 0.35),
        rim: 0.75,
        glow: 0.35,
        shadow: t.glass_control.shadow * 0.6,
        shadow_blur: 8.0,
        shadow_y: 2.0,
        ..t.glass_control
    }
}

/// A run of liquid inside a tube, with round ends and a rippling front.
#[allow(clippy::too_many_arguments)]
fn draw_liquid(p: &mut Painter, tube: Rect, r: Rect, (from, to): (f32, f32), color: Color, ripple: f32, phase: f32, dark: f32) {
    let radius = r.h * 0.5;
    let (x0, x1) = (r.x + r.w * from.clamp(0.0, 1.0), r.x + r.w * to.clamp(0.0, 1.0));
    let len = x1 - x0;
    if len < 0.3 || radius < 0.5 {
        return;
    }
    // Light that the liquid throws around itself.
    let around = rect(x0, r.y, len, r.h);
    p.shadow(around, Radii::PILL, Shadow::new(color.with_alpha((0.30 + 0.25 * dark) * (len / radius).min(1.0)), r.h * 1.2, 0.0));
    const ROWS: usize = 14;
    let waves = ripple * radius * 0.42 * (len / (radius * 4.0)).min(1.0);
    let (mut back, mut front) = (Vec::with_capacity(ROWS + 1), Vec::with_capacity(ROWS + 1));
    for i in 0..=ROWS {
        // Denser towards the edges, where the round ends turn quickly.
        let a = PI * (i as f32 / ROWS as f32 - 0.5);
        let (y, bulge) = (a.sin(), radius * (1.0 - a.cos()));
        // Leans forward at the top and at the bottom in turn.
        let wave = waves * a.cos().max(0.0).sqrt() * ((y * 1.7 - phase).sin() * 0.7 + (y * 0.9 + phase * 0.6).sin() * 0.3);
        let (l, f) = (x0 + bulge, x1 - bulge + wave.min(r.right() - x1));
        let mid = (l + f) * 0.5;
        back.push(vec2(l.min(mid), r.center().y + y * radius));
        front.push(vec2(f.max(mid), r.center().y + y * radius));
    }
    let (deep, bright) = (color.lerp(Color::BLACK, 0.10), color.lighten(0.22));
    band(p, &back, &front, |q| {
        let along = ((q.x - x0) / len.max(1.0)).clamp(0.0, 1.0);
        let c = deep.lerp(bright, along);
        // Lighter at the top, where light falls in.
        c.lighten(0.16 * (1.0 - (q.y - r.y) / r.h).clamp(0.0, 1.0))
    });
    if len > r.h {
        // The front is the brightest part.
        p.spotlight(rect(x0, r.y, len, r.h), Radii::PILL, vec2(x1 - radius, r.center().y), r.h * 2.4, Color::white(0.14 + 0.20 * dark));
        let gloss = rect(x0 + radius * 0.8, r.y + r.h * 0.12, len - radius * 1.6, r.h * 0.26);
        p.rect(gloss, Radii::PILL, Fill::vertical(Color::white(0.50), Color::white(0.10)));
    }
    // The tube reflects a little light over the liquid as well.
    p.stroke(tube, Radii::PILL, 1.0 / p.scale_factor(), Fill::vertical(Color::white(0.06), Color::white(0.24)));
}

// --- Ring ----------------------------------------------------------------------

/// Progress as an arc, with the percentage in the middle.
///
/// ```no_run
/// # use synex_ui::prelude::*;
/// # fn demo(ui: &mut Ui) {
/// ProgressRing::new(0.72).size(88.0).check_when_done().show(ui);
/// # }
/// ```
pub struct ProgressRing {
    value: Option<f32>,
    label: Arc<str>,
    text: Option<Arc<str>>,
    show_value: bool,
    check: bool,
    colors: Option<(Color, Color)>,
    size: Option<f32>,
    /// Diameter at the usual scale while no size is given.
    usual: f32,
    thickness: Option<f32>,
    id: Option<Id>,
    style: Style,
}
styled!(ProgressRing);

impl ProgressRing {
    /// `value` runs from 0 to 1.
    pub fn new(value: f32) -> Self {
        ProgressRing { value: Some(share(value)), label: "".into(), text: None, show_value: true, check: false, colors: None, size: None, usual: 64.0, thickness: None, id: None, style: Style::row() }
    }
    /// An arc that runs in circles while nobody knows how long it takes.
    pub fn indeterminate() -> Self {
        ProgressRing { value: None, ..ProgressRing::new(0.0) }
    }
    /// Small text below the value, also read by screen readers.
    pub fn label(mut self, s: impl Into<Arc<str>>) -> Self {
        self.label = s.into();
        self
    }
    /// Text in the middle instead of the percentage.
    pub fn value_text(mut self, s: impl Into<Arc<str>>) -> Self {
        self.text = Some(s.into());
        self
    }
    /// Leave the middle empty.
    pub fn hide_value(mut self) -> Self {
        self.show_value = false;
        self
    }
    /// Replace the value with a tick once it reaches 1.
    pub fn check_when_done(mut self) -> Self {
        self.check = true;
        self
    }
    /// Colour of the arc; it gets lighter towards its end.
    pub fn color(self, c: Color) -> Self {
        self.gradient(c, c.lighten(0.3))
    }
    /// Colours at the start and at the end of the arc.
    pub fn gradient(mut self, from: Color, to: Color) -> Self {
        self.colors = Some((from, to));
        self
    }
    /// Diameter, 64 by default.
    pub fn size(mut self, px: f32) -> Self {
        self.size = Some(within(px, 8.0, 2000.0));
        self
    }
    /// Width of the arc; by default it follows from the size.
    pub fn thickness(mut self, px: f32) -> Self {
        self.thickness = Some(px.max(1.0));
        self
    }
    /// A fixed id, for widgets that change their place or share their name.
    pub fn id(mut self, id: Id) -> Self {
        self.id = Some(id);
        self
    }

    /// Draw the ring.
    pub fn show(mut self, ui: &mut Ui) -> Response {
        crate::widgets::dressed!(self, ui, show());
        let id = self.id.unwrap_or_else(|| ui.make_id(("progress-ring", &self.label)));
        let resp = ui.interact(id, Sense::HOVER);
        let t = ui.theme();
        // One of a given size looks as it does at the usual scale.
        let (size, k) = self.size.map_or((self.usual * row_scale(ui), row_scale(ui)), |s| (s, 1.0));
        let (c0, c1) = self.colors.unwrap_or((t.accent, t.accent.lighten(0.35)));
        // The arc: where it starts and how long it is, in turns.
        let (turn, length) = (id.with("turn"), id.with("length"));
        let (start, sweep) = match self.value {
            Some(v) => (ui.animate(turn, 0.0, Spring::new(0.5, 0.95)), ui.animate_from(length, 0.0, v, Spring::new(0.6, 0.85))),
            None => {
                let (a, b) = chasing_arc(looping(ui, id));
                // Unwinding must take the short way.
                ui.set_animation(turn, a - a.round());
                ui.set_animation(length, b);
                (a, b)
            }
        };
        let done = self.check && self.value.is_some_and(|v| v >= 1.0);
        let tick = ui.animate_bool(id.with("tick"), done, Spring::BOUNCY);
        let text: Option<Arc<str>> = match (&self.text, self.value) {
            _ if !self.show_value || size < 30.0 * k => None,
            (Some(s), _) => Some(s.clone()),
            (None, Some(v)) => Some(percent(counting(ui, id, v)).into()),
            _ => None,
        };
        let mut about = Semantics::new(Role::Progress, if self.label.is_empty() { "Progress" } else { &*self.label });
        about.value = self.text.as_deref().map(str::to_string).or(self.value.map(percent));
        ui.describe(id, about);

        let width = self.thickness.unwrap_or((size * 0.115).clamp(2.0 * k, 16.0 * k)).min(size * 0.45);
        let (track, title, caption, fg, quiet, dark) = (t.well.lerp(t.fill_hover, 0.5), t.title3.clone(), t.caption.clone(), t.text, t.text_secondary, t.dark);
        let label = if self.show_value { self.label } else { "".into() };
        ui.leaf(Node::new(id, self.style.size(size, size).shrink(0.0)).paint(move |p, r| {
            let c = r.center();
            let radius = (r.w.min(r.h) - width) * 0.5;
            p.arc(c, radius, width, 0.0, TAU, track);
            let sweep = sweep.clamp(0.0, 1.0) * TAU;
            let from = start * TAU - FRAC_PI_2;
            if sweep > 0.01 {
                p.arc(c, radius, width * 1.9, from, sweep, Fill::horizontal(c0.fade(0.0), c1.fade(0.10 + 0.10 * dark)));
                p.arc(c, radius, width, from, sweep, Fill::horizontal(c0, c1));
                // The head lies above the start when the ring closes, and casts a shadow.
                let head = c + Vec2::from_angle(from + sweep) * radius;
                let near = smooth((sweep / TAU - 0.86) / 0.1);
                if near > 0.0 {
                    let ahead = Vec2::from_angle(from + sweep + FRAC_PI_2) * (width * 0.22);
                    p.shadow(Rect::from_center_size(head + ahead, Vec2::splat(width)), width * 0.5, Shadow::new(Color::black(0.34 * near), width * 0.7, 0.0));
                    p.arc(c, radius, width, from + sweep - 0.5, 0.5, Fill::horizontal(c0.lerp(c1, 1.0 - 0.5 / sweep), c1));
                }
                p.circle(head, width * 0.22, Color::white(0.85));
            }
            let v = tick.clamp(0.0, 1.0);
            if v > 0.0 {
                p.with_scale(c, 0.5 + 0.5 * tick, |p| p.icon(icons::CHECK, r.centered_square(size * 0.42), fg.fade(v)));
            }
            if let Some(s) = &text {
                let room = (radius - width * 0.5) * 1.7;
                let mut font = TextStyle { size: size * if label.is_empty() { 0.25 } else { 0.23 }, line_height: 1.15, ..title.clone() };
                let mut l = p.layout_text(&TextSpec::new(s.clone(), font.clone()), None);
                if l.size.x > room {
                    font.size = (font.size * room / l.size.x).max(7.0 * k);
                    l = p.layout_text(&TextSpec::new(s.clone(), font).ellipsis(), Some(room));
                }
                let small = TextStyle { size: (size * 0.115).clamp(9.0 * k, 14.0 * k), line_height: 1.3, ..caption.clone() };
                let n = p.layout_text(&TextSpec::new(label.clone(), small).ellipsis(), Some(room));
                let below = if label.is_empty() { 0.0 } else { n.size.y };
                let y = c.y - (l.size.y + below) * 0.5;
                p.text(&l, vec2(c.x - l.size.x * 0.5, y), fg.fade(1.0 - v));
                p.text(&n, vec2(c.x - n.size.x * 0.5, y + l.size.y), quiet.fade(1.0 - v));
            }
        }));
        resp
    }
}

/// An arc whose head runs ahead while the tail catches up: start and length in turns.
fn chasing_arc(time: f64) -> (f32, f32) {
    let t = cycle(time, 1.5);
    let (head, tail) = (smooth(t / 0.62), smooth((t - 0.38) / 0.62));
    let base = cycle(time, 1.5 * 1.35);
    // Every round starts where the last one ended.
    let round = ((time / 1.5).rem_euclid(1.0e6).floor() * 0.72).rem_euclid(1.0) as f32;
    (base + round + tail * 0.72, 0.06 + (head - tail) * 0.72)
}

// --- Spinner -------------------------------------------------------------------

/// How a [`Spinner`] moves.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SpinnerStyle {
    /// An arc that chases its own tail.
    #[default]
    Arc,
    /// Drops of tinted glass that circle, merge and part.
    Dots,
    /// Bars that rise and fall in a wave.
    Bars,
}

/// Shows that something is going on.
///
/// ```no_run
/// # use synex_ui::prelude::*;
/// # fn demo(ui: &mut Ui) {
/// ui.spinner();
/// Spinner::new().look(SpinnerStyle::Dots).size(36.0).show(ui);
/// # }
/// ```
pub struct Spinner {
    look: SpinnerStyle,
    size: Option<f32>,
    color: Option<Color>,
    label: Arc<str>,
    id: Option<Id>,
    style: Style,
}
styled!(Spinner);

impl Default for Spinner {
    fn default() -> Self {
        Spinner::new()
    }
}

impl Spinner {
    /// A small arc in the accent colour.
    pub fn new() -> Self {
        Spinner { look: SpinnerStyle::Arc, size: None, color: None, label: "Loading".into(), id: None, style: Style::row() }
    }
    /// Choose how it moves.
    pub fn look(mut self, s: SpinnerStyle) -> Self {
        self.look = s;
        self
    }
    /// Width and height, 22 by default.
    pub fn size(mut self, px: f32) -> Self {
        self.size = Some(within(px, 4.0, 1000.0));
        self
    }
    /// Colour to use instead of the one from the theme.
    pub fn color(mut self, c: Color) -> Self {
        self.color = Some(c);
        self
    }
    /// For screen readers.
    pub fn label(mut self, s: impl Into<Arc<str>>) -> Self {
        self.label = s.into();
        self
    }
    /// A fixed id, for widgets that change their place or share their name.
    pub fn id(mut self, id: Id) -> Self {
        self.id = Some(id);
        self
    }

    /// Make it, and what is in it, of another material than the rest. See
    /// [`Styled::material`](crate::style::Styled::material).
    pub fn material(self, m: impl Into<crate::material::Material>) -> Self {
        Styled::material(self, m)
    }
    /// Draw the spinner.
    pub fn show(mut self, ui: &mut Ui) -> Response {
        crate::widgets::dressed!(self, ui, show());
        let id = self.id.unwrap_or_else(|| ui.make_id("spinner"));
        let resp = ui.interact(id, Sense::HOVER);
        ui.describe(id, Semantics::new(Role::Progress, &*self.label));
        let time = looping(ui, id);
        let t = ui.theme();
        let color = self.color.unwrap_or(if t.is_dark() { t.focus } else { t.accent });
        let (size, k) = self.size.map_or((22.0 * row_scale(ui), row_scale(ui)), |s| (s, 1.0));
        let mut n = Node::new(id, self.style.size(size, size).shrink(0.0));
        n = match self.look {
            SpinnerStyle::Arc => {
                let width = (size * 0.12).max(1.5 * k);
                let (start, sweep) = chasing_arc(time);
                let track = t.fill_hover;
                n.paint(move |p, r| {
                    let radius = (size - width) * 0.5;
                    p.arc(r.center(), radius, width, 0.0, TAU, track);
                    p.arc(r.center(), radius, width, start * TAU, sweep * TAU, Fill::horizontal(color.fade(0.55), color));
                })
            }
            SpinnerStyle::Dots => {
                let glass = Glass {
                    tint: color.with_alpha(0.88),
                    blur: 1.0,
                    refraction: size * 0.12,
                    bezel: size * 0.16,
                    shadow: t.glass_control.shadow * 0.8,
                    shadow_blur: size * 0.18,
                    shadow_y: size * 0.05,
                    ..t.glass_control
                };
                n.raised().paint(move |p, r| {
                    let c = r.center();
                    let turn = cycle(time, 2.4);
                    let blobs = [0, 1, 2].map(|i| {
                        let i = i as f32;
                        // Every drop follows its own rhythm, so they meet and part.
                        let own = (cycle(time, 1.6) * TAU + i * 2.1).sin();
                        let a = (turn + i / 3.0) * TAU + own * 0.6;
                        let away = size * (0.26 + 0.07 * (cycle(time, 1.6) * TAU + i * 1.3).cos());
                        let side = size * (0.30 + 0.05 * own);
                        Blob::new(Rect::from_center_size(c + Vec2::from_angle(a) * away, Vec2::splat(side)), side * 0.5)
                    });
                    p.glass_group(&blobs, size * 0.2, &glass, GlassState::default());
                })
            }
            SpinnerStyle::Bars => n.paint(move |p, r| {
                const N: usize = 5;
                let slot = r.w / N as f32;
                let w = slot * 0.56;
                for i in 0..N {
                    let s = (cycle(time, 1.05) * TAU - i as f32 * 0.75).sin() * 0.5 + 0.5;
                    let h = r.h * (0.24 + 0.76 * s);
                    let b = Rect::from_center_size(vec2(r.x + slot * (i as f32 + 0.5), r.center().y), vec2(w, h));
                    let c = color.fade(0.45 + 0.55 * s);
                    p.rect(b, w * 0.5, Fill::vertical(c.lighten(0.25), c));
                }
            }),
        };
        ui.leaf(n);
        resp
    }
}

// --- Skeleton ------------------------------------------------------------------

#[derive(Clone, Copy, Debug)]
enum Bone {
    Text(usize),
    Circle,
    Block,
    Card,
}

/// Stands in for content that is still loading. One wave of light runs through all
/// skeletons of the window at the same time.
///
/// ```no_run
/// # use synex_ui::prelude::*;
/// # fn demo(ui: &mut Ui) {
/// ui.row(|ui| {
///     Skeleton::circle(40.0).show(ui);
///     Skeleton::text(2).grow(1.0).show(ui);
/// });
/// # }
/// ```
pub struct Skeleton {
    bone: Bone,
    radius: Option<f32>,
    style: Style,
}
styled!(Skeleton);

impl Skeleton {
    fn with(bone: Bone, style: Style) -> Self {
        Skeleton { bone, radius: None, style }
    }
    /// Lines of body text; the last one is shorter.
    pub fn text(lines: usize) -> Self {
        Skeleton::with(Bone::Text(lines.clamp(1, 200)), Style::column().min_width(0.0))
    }
    /// A picture of a person or an icon.
    pub fn circle(diameter: f32) -> Self {
        let d = diameter.max(0.0);
        Skeleton::with(Bone::Circle, Style::row().size(d, d).shrink(0.0))
    }
    /// A box as wide as there is room, for pictures and buttons.
    pub fn block(height: f32) -> Self {
        Skeleton::with(Bone::Block, Style::row().height(height.max(0.0)).min_width(0.0))
    }
    /// A picture with a title and two lines of text below it.
    pub fn card() -> Self {
        Skeleton::with(Bone::Card, Style::column().gap(14.0).min_width(0.0).designed())
    }
    /// Corner radius of a [`Skeleton::block`].
    pub fn radius(mut self, r: f32) -> Self {
        self.radius = Some(r);
        self
    }

    /// Draw the placeholder.
    pub fn show(mut self, ui: &mut Ui) {
        crate::widgets::dressed!(self, ui, show());
        let id = ui.make_id("skeleton");
        ui.describe(id, Semantics::new(Role::Progress, "Loading"));
        let t = ui.theme();
        let wave = shimmer(ui, id);
        let fade = ui.animate_from(id.with("in"), 0.0, 1.0, Spring::SMOOTH).clamp(0.0, 1.0);
        let (base, light) = (t.fill_hover, if t.is_dark() { Color::white(0.17) } else { Color::white(0.62) });
        let bone = move |p: &mut Painter, r: Rect, radius: f32| {
            p.rect(r, radius, base.fade(fade));
            if let Some(x) = wave {
                draw_shimmer(p, r, radius, x, light.fade(fade));
            }
        };
        let text = |lines: usize, size: f32| {
            let line = size * 1.4;
            let node = Node::new(id.with("text"), Style::column().height(line * lines as f32).min_width(0.0).shrink(0.0));
            node.paint(move |p, r| {
                for i in 0..lines {
                    // Uneven, like real text.
                    let share = if i + 1 == lines && lines > 1 { 0.58 } else { [1.0, 0.94, 0.98, 0.90][i % 4] };
                    let h = size * 0.72;
                    let b = rect(r.x, r.y + line * i as f32 + (line - h) * 0.5, r.w * share, h);
                    if p.is_visible(b) {
                        bone(p, b, h * 0.5);
                    }
                }
            })
        };
        let (radius, k) = (self.radius, row_scale(ui));
        match self.bone {
            Bone::Text(n) => ui.add(Node::new(id, self.style), |ui| ui.leaf(text(n, t.body.size))),
            Bone::Circle => ui.leaf(Node::new(id, self.style).paint(move |p, r| bone(p, r, r.w.min(r.h) * 0.5))),
            Bone::Block => {
                let radius = radius.unwrap_or(t.radius_md);
                ui.leaf(Node::new(id, self.style).paint(move |p, r| bone(p, r, radius)))
            }
            Bone::Card => ui.add(Node::new(id, self.style.scaled(k)), |ui| {
                let radius = radius.unwrap_or(t.radius_md);
                ui.leaf(Node::new(id.with("picture"), Style::row().height(110.0 * k).shrink(0.0)).paint(move |p, r| bone(p, r, radius)));
                ui.leaf(Node::new(id.with("title"), Style::row().height(16.0 * k).width(Len::Pct(0.45)).shrink(0.0)).paint(move |p, r| bone(p, r, 8.0 * k)));
                ui.leaf(text(2, t.body.size));
            }),
        }
    }
}

/// Half the width of the band of light, and how much it leans.
const SHINE: f32 = 150.0;
const LEAN: f32 = 0.4;

/// Where the wave is right now at the top of the window, if it is on its way.
fn shimmer(ui: &mut Ui, id: Id) -> Option<f32> {
    if ui.reduced_motion() || ui.screen_rect(id).is_some_and(|r| r.is_empty()) {
        return None;
    }
    let window = ui.window_size();
    let way = window.x + window.y * LEAN + SHINE * 2.0;
    let (run, pause) = ((way / 1000.0).clamp(0.9, 1.7), 0.55);
    let t = ui.time().rem_euclid((run + pause) as f64) as f32;
    if t >= run {
        ui.request_repaint_after(run + pause - t + 0.001);
        return None;
    }
    ui.request_repaint_endless();
    Some(-SHINE + way * t / run)
}

fn draw_shimmer(p: &mut Painter, r: Rect, radius: f32, x: f32, light: Color) {
    let at = |y: f32| x - y * LEAN;
    if at(r.y) + SHINE < r.x || at(r.bottom()) - SHINE > r.right() {
        return;
    }
    let mut v = Vec::with_capacity(18);
    let mut idx = Vec::with_capacity(48);
    for i in 0..9u32 {
        let k = i as f32 / 4.0 - 1.0;
        let c = light.fade((k * FRAC_PI_2).cos().powi(2));
        v.extend([(vec2(at(r.y) + k * SHINE, r.y), c), (vec2(at(r.bottom()) + k * SHINE, r.bottom()), c)]);
        if i > 0 {
            let b = i * 2;
            idx.extend([b - 2, b, b + 1, b - 2, b + 1, b - 1]);
        }
    }
    p.with_clip(r, radius, |p| p.mesh(&v, &idx));
}

// --- Overlay -------------------------------------------------------------------

/// Covers a part of the interface with frosted glass and a spinner while it loads.
/// What is below cannot be used until then, but stays recognisable.
///
/// ```no_run
/// # use synex_ui::prelude::*;
/// # fn demo(ui: &mut Ui, busy: bool) {
/// LoadingOverlay::new(busy).label("Syncing").show(ui, |ui| {
///     ui.button("Sync now")
/// });
/// # }
/// ```
pub struct LoadingOverlay {
    loading: bool,
    label: Arc<str>,
    look: SpinnerStyle,
    radius: Option<f32>,
    value: Option<f32>,
    style: Style,
}
styled!(LoadingOverlay);

impl LoadingOverlay {
    /// Cover the content while `loading` is true.
    pub fn new(loading: bool) -> Self {
        LoadingOverlay { loading, label: "".into(), look: SpinnerStyle::Dots, radius: None, value: None, style: Style::stack() }
    }
    /// Text below the spinner.
    pub fn label(mut self, s: impl Into<Arc<str>>) -> Self {
        self.label = s.into();
        self
    }
    /// Choose how the spinner moves.
    pub fn look(mut self, s: SpinnerStyle) -> Self {
        self.look = s;
        self
    }
    /// Show how far it is (0..1) instead of a spinner.
    pub fn progress(mut self, v: f32) -> Self {
        self.value = Some(share(v));
        self
    }
    /// Corner radius of the glass. Use the one of the content.
    pub fn radius(mut self, r: f32) -> Self {
        self.radius = Some(r);
        self
    }

    /// Draw the content, and the glass above it while it loads.
    pub fn show<R>(mut self, ui: &mut Ui, f: impl FnOnce(&mut Ui) -> R) -> R {
        crate::widgets::dressed!(self, ui, show(f));
        let id = ui.make_id("loading");
        let v = ui.presence(id, self.loading, Spring::new(0.45, 0.8));
        let (t, k) = (ui.theme(), row_scale(ui));
        ui.add(Node::new(id, self.style), |ui| {
            // A single widget inside fills the space, as it would without the overlay.
            let content = Node::new(id.with("content"), Style::grid(1).gap(12.0 * k)).inert(self.loading);
            let r = ui.add(content, |ui| ui.with_scope(id, f));
            let Some(v) = v else { return r };
            // Above all glass of the content, or its buttons would shine through.
            ui.with_scope(id.with("cover"), |ui| {
                let g = Glass { blur: 9.0, refraction: 26.0, bezel: 16.0, shadow: 0.0, legibility: 0.8, ..t.glass_overlay };
                let mut g = g.tint(t.glass_overlay.tint.fade(0.7));
                if let Body::Fill(f) = g.body {
                    // What is loading has to be visible.
                    g.body = Body::Fill(f.fade(0.8));
                }
                let pane = ui.make_id("pane");
                let style = Style::column().grow(1.0).align(Align::Center).justify(Justify::Center).gap(12.0 * k).padding(8.0 * k);
                let radius = self.radius.unwrap_or(t.radius_lg);
                let n = Node::new(pane, style).glass(g, radius, GlassState { amount: v, touch: None }).above_all().opacity((v * 1.5).min(1.0));
                ui.describe(pane, Semantics::new(Role::Progress, if self.label.is_empty() { "Loading" } else { &*self.label }));
                ui.add(n, |ui| {
                    let inner = ui.make_id("inner");
                    let pop = Node::new(inner, Style::column().align(Align::Center).gap(12.0 * k)).scale(0.7 + 0.3 * v);
                    ui.add(pop, |ui| {
                        match self.value {
                            Some(v) => ProgressRing { usual: 56.0, ..ProgressRing::new(v) }.show(ui),
                            None => Spinner::new().look(self.look).size(34.0 * k).show(ui),
                        };
                        if !self.label.is_empty() {
                            let text = ui.make_id("text");
                            ui.text_node(text, Style::row(), TextSpec::new(self.label.clone(), t.body_strong.clone()).ellipsis(), t.text);
                        }
                    });
                });
            });
            r
        })
    }
}

// --- Liquid gauge --------------------------------------------------------------

/// A round glass vessel. The liquid in it shows the value, and it sloshes when the
/// value changes or the pointer stirs it.
///
/// ```no_run
/// # use synex_ui::prelude::*;
/// # fn demo(ui: &mut Ui) {
/// LiquidGauge::new(0.64).label("Battery").size(140.0).show(ui);
/// # }
/// ```
pub struct LiquidGauge {
    value: f32,
    label: Arc<str>,
    text: Option<Arc<str>>,
    color: Option<Color>,
    size: Option<f32>,
    flowing: bool,
    id: Option<Id>,
    style: Style,
}
styled!(LiquidGauge);

#[derive(Clone, Copy, Default)]
struct Slosh {
    target: Option<f32>,
    pointer: Option<f32>,
    /// Height of the waves, 0..1.
    waves: f32,
    phase: f32,
}

impl LiquidGauge {
    /// `value` runs from 0 to 1.
    pub fn new(value: f32) -> Self {
        LiquidGauge { value: share(value), label: "".into(), text: None, color: None, size: None, flowing: false, id: None, style: Style::row() }
    }
    /// Small text below the value.
    pub fn label(mut self, s: impl Into<Arc<str>>) -> Self {
        self.label = s.into();
        self
    }
    /// Text in the middle instead of the percentage.
    pub fn value_text(mut self, s: impl Into<Arc<str>>) -> Self {
        self.text = Some(s.into());
        self
    }
    /// Colour of the liquid.
    pub fn color(mut self, c: Color) -> Self {
        self.color = Some(c);
        self
    }
    /// Diameter, 120 by default.
    pub fn size(mut self, px: f32) -> Self {
        self.size = Some(within(px, 16.0, 2000.0));
        self
    }
    /// Never let the waves rest. This keeps the window drawing as long as the gauge
    /// can be seen.
    pub fn flowing(mut self) -> Self {
        self.flowing = true;
        self
    }
    /// A fixed id, for widgets that change their place or share their name.
    pub fn id(mut self, id: Id) -> Self {
        self.id = Some(id);
        self
    }

    /// Make it, and what is in it, of another material than the rest. See
    /// [`Styled::material`](crate::style::Styled::material).
    pub fn material(self, m: impl Into<crate::material::Material>) -> Self {
        Styled::material(self, m)
    }
    /// Draw the vessel.
    pub fn show(mut self, ui: &mut Ui) -> Response {
        crate::widgets::dressed!(self, ui, show());
        let id = self.id.unwrap_or_else(|| ui.make_id(("liquid-gauge", &self.label)));
        let resp = ui.interact(id, Sense::HOVER);
        let t = ui.theme();
        let color = ui.animate_color(id.with("color"), self.color.unwrap_or(t.accent), Spring::SMOOTH);
        let spoken = self.text.as_deref().map_or_else(|| percent(self.value), str::to_string);
        ui.describe(id, Semantics::new(Role::Progress, if self.label.is_empty() { "Level" } else { &*self.label }).value(spoken));
        let count = counting(ui, id, self.value);
        let text: Arc<str> = self.text.clone().unwrap_or_else(|| percent(count).into());

        let level = id.with("level");
        let tilt = id.with("tilt");
        let (size, k) = self.size.map_or((120.0 * row_scale(ui), row_scale(ui)), |s| (s, 1.0));
        let at = ui.animate_from(level, 0.0, self.value, Spring::new(0.95, 0.55));
        let lean = ui.animate(tilt, 0.0, Spring::new(0.85, 0.16)).clamp(-1.0, 1.0);
        let mut s: Slosh = ui.state(id);
        // A new value pushes the liquid to one side.
        if let Some(old) = s.target.filter(|o| *o != self.value) {
            let d = (self.value - old).clamp(-0.6, 0.6);
            // One that creeps along frame by frame hardly disturbs it.
            ui.impulse(tilt, if d.abs() > 0.02 { d * 5.0 + 0.6 * d.signum() } else { d * 2.0 });
        }
        s.target = Some(self.value);
        let x = resp.pointer.filter(|_| resp.hovered).map(|p| p.x);
        if let (Some(a), Some(b)) = (s.pointer, x) {
            let push = ((b - a) / size).clamp(-0.4, 0.4);
            ui.impulse(tilt, push * 4.0);
            s.waves = (s.waves + push.abs() * 2.0).min(1.0);
        }
        s.pointer = x;
        let dt = ui.dt();
        let speed = ui.velocity(level).abs();
        s.waves = (s.waves * (-dt / 0.65).exp()).max((speed * 0.8).min(1.0));
        let seen = ui.screen_rect(id).is_none_or(|r| !r.is_empty());
        if self.flowing && seen {
            s.waves = s.waves.max(0.3);
        }
        if ui.reduced_motion() || s.waves < 0.012 {
            s.waves = 0.0;
        } else {
            ui.request_repaint_endless();
        }
        s.phase = (s.phase + dt * 5.2).rem_euclid(TAU * 10.0);
        ui.set_state(id, s);

        let hover = ui.animate_bool(id.with("hover"), resp.hovered, Spring::SMOOTH).clamp(0.0, 1.0);
        let glass = Glass {
            blur: 2.0,
            refraction: size * 0.28,
            bezel: size * 0.2,
            tint: t.well.lerp(t.fill, 0.5),
            brightness: 0.02 + 0.02 * hover,
            shadow: t.glass_control.shadow,
            shadow_blur: size * 0.14,
            shadow_y: size * 0.05,
            ..t.glass_card
        };
        let touch = resp.pointer.map(|p| (p, 0.3 * hover));
        let (title, caption, fg, quiet, dark) = (t.title2.clone(), t.caption.clone(), t.text, t.text_secondary, t.dark);
        let label = self.label;
        let n = Node::new(id, self.style.size(size, size).shrink(0.0)).glass(glass, Radii::PILL, GlassState { amount: 1.0, touch });
        ui.leaf(n.paint(move |p, r| {
            let c = r.center();
            let radius = size * 0.5 - (size * 0.035).clamp(2.0 * k, 5.0 * k);
            // The level counts by height; the last bit of glass above stays free of waves.
            let y = c.y + radius - at.clamp(-0.02, 1.05) * radius * 2.0;
            let calm = (at * 8.0).min((1.0 - at) * 8.0).clamp(0.0, 1.0);
            let surface = |x: f32, phase: f32, k: f32| {
                let u = (x - c.x) / radius;
                let wave = (u * 3.4 + phase).sin() * 0.075 + (u * 5.3 - phase * 1.3).sin() * 0.03;
                // Liquid climbs a little where it touches the glass.
                let climb = -0.03 * u.abs().powi(6);
                y + radius * calm * (wave * s.waves * k + lean * 0.42 * u + climb)
            };
            let fill = |p: &mut Painter, phase: f32, k: f32, paint: &dyn Fn(Vec2) -> Color| {
                const N: usize = 48;
                let (mut top, mut bottom) = (Vec::with_capacity(N + 1), Vec::with_capacity(N + 1));
                for i in 0..=N {
                    let a = PI * i as f32 / N as f32;
                    let x = c.x - radius * a.cos();
                    let h = (radius * a.sin()).max(0.0);
                    let low = c.y + h;
                    top.push(vec2(x, surface(x, phase, k).clamp(c.y - h, low)));
                    bottom.push(vec2(x, low));
                }
                band(p, &top, &bottom, paint);
                top
            };
            if at > 0.002 {
                let glow = Rect::from_center_size(c, Vec2::splat(radius * 2.0));
                p.spotlight(glow, Radii::PILL, vec2(c.x, y), radius, color.with_alpha(0.16 * dark));
                let back = color.lighten(0.30).with_alpha(0.42);
                fill(p, s.phase * 0.8 + 2.4, 1.25, &|_| back);
                let (hi, lo) = (color.lighten(0.24), color.lerp(Color::BLACK, 0.16));
                let depth = (c.y + radius - y).max(1.0);
                let top = fill(p, s.phase, 1.0, &|q| hi.lerp(lo, ((q.y - y) / depth).clamp(0.0, 1.0)));
                // Light on the surface, fading towards the glass.
                let wet: Vec<Vec2> = top.iter().filter(|q| (q.x - c.x).abs() < radius * 0.98).map(|q| *q + vec2(0.0, 0.75 * k)).collect();
                let bright = calm * smooth(at * 6.0);
                p.polyline_colored(&wet, 1.5 * k, |i| Color::white(0.62 * bright * (1.0 - ((wet[i.min(wet.len() - 1)].x - c.x) / radius).abs().powi(2))));
                p.spotlight(glow, Radii::PILL, vec2(c.x, c.y + radius * 1.05), radius * 0.9, Color::white(0.20));
            }

            // Dry text above the surface, text that suits the liquid below.
            let mut font = TextStyle { size: size * 0.24, line_height: 1.15, ..title.clone() };
            let room = radius * 1.6;
            let mut l = p.layout_text(&TextSpec::new(text.clone(), font.clone()), None);
            if l.size.x > room {
                font.size = (font.size * room / l.size.x).max(7.0 * k);
                l = p.layout_text(&TextSpec::new(text.clone(), font).ellipsis(), Some(room));
            }
            let small = TextStyle { size: (size * 0.1).clamp(9.0 * k, 15.0 * k), line_height: 1.3, ..caption.clone() };
            let n = p.layout_text(&TextSpec::new(label.clone(), small).ellipsis(), Some(room));
            let below = if label.is_empty() { 0.0 } else { n.size.y };
            let at_text = c.y - (l.size.y + below) * 0.5;
            let wet = color.lerp(Color::BLACK, 0.05).on_color();
            // The border between the two follows the waves in narrow strips.
            let (wide, end) = (l.size.x.max(n.size.x) + 4.0, at_text + l.size.y + below);
            let crossed = (y - c.y).abs() < radius * 0.5 + (end - at_text) && (s.waves > 0.0 || lean.abs() > 0.002);
            let strips = if crossed { 16 } else { 1 };
            let strip = wide / strips as f32;
            for i in 0..strips {
                let x = c.x - wide * 0.5 + strip * i as f32;
                let split = within(surface(x + strip * 0.5, s.phase, 1.0), at_text, end);
                for (from, to, a, b) in [(at_text, split, fg, quiet), (split, end, wet, wet.fade(0.85))] {
                    if to - from > 0.01 {
                        p.with_clip(rect(x, from, strip, to - from), 0.0, |p| {
                            p.text(&l, vec2(c.x - l.size.x * 0.5, at_text), a);
                            p.text(&n, vec2(c.x - n.size.x * 0.5, at_text + l.size.y), b);
                        });
                    }
                }
            }
            // Reflections on the glass, in front of everything.
            let rim = radius - size * 0.045;
            p.arc(c, rim, size * 0.022, PI * 1.12, PI * 0.26, Fill::horizontal(Color::white(0.05), Color::white(0.50)));
            p.arc(c, rim, size * 0.022, PI * 1.45, 0.05, Color::white(0.45));
        }));
        resp
    }
}

impl Ui {
    /// A progress bar; `value` runs from 0 to 1.
    pub fn progress(&mut self, value: f32) -> Response {
        ProgressBar::new(value).show(self)
    }
    /// A small round progress indicator with the percentage.
    pub fn progress_ring(&mut self, value: f32) -> Response {
        ProgressRing::new(value).show(self)
    }
    /// Shows that something is going on.
    pub fn spinner(&mut self) -> Response {
        Spinner::new().show(self)
    }
    /// Placeholder for some lines of text.
    pub fn skeleton(&mut self, lines: usize) {
        Skeleton::text(lines).show(self);
    }
}
