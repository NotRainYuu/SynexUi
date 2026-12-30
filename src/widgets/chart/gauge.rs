//! Half-round gauges.

use super::axis::{self, Ink};
use super::draw::band;
use super::{ChartBase, ChartPalette, chart_builder};
use crate::anim::Spring;
use crate::color::{Color, Fill};
use crate::geom::{Rect, Vec2, vec2};
use crate::paint::{Painter, Shadow};
use crate::text::{TextSpec, TextStyle};
use crate::ui::{Node, Response, Role, Semantics, Sense, Ui};
use std::f32::consts::PI;
use std::ops::RangeInclusive;
use std::sync::Arc;

/// One value on a half circle, like a speedometer.
///
/// ```no_run
/// # use synex_ui::prelude::*;
/// # fn demo(ui: &mut Ui, load: f64) {
/// let t = ui.theme();
/// Gauge::new(load, 0.0..=100.0)
///     .label("CPU")
///     .zones([(60.0, t.success), (85.0, t.warning), (100.0, t.danger)])
///     .needle()
///     .format(|v| format!("{v:.0}%"))
///     .show(ui);
/// # }
/// ```
pub struct Gauge {
    base: ChartBase,
    value: f64,
    range: (f64, f64),
    label: Arc<str>,
    zones: Vec<(f64, Color)>,
    needle: bool,
    color: Option<Color>,
    steps: usize,
}
chart_builder!(Gauge);

impl Gauge {
    /// Values outside of the range stop at its ends.
    pub fn new(value: f64, range: RangeInclusive<f64>) -> Self {
        let (a, b) = (*range.start(), *range.end());
        let range = if a.is_finite() && b.is_finite() && a != b { (a.min(b), a.max(b)) } else { (0.0, 1.0) };
        let mut base = ChartBase::new("Gauge", 150.0);
        base.style = base.style.width(210.0).max_width(crate::style::Len::FULL).shrink(1.0).designed();
        Gauge { base, value, range, label: "".into(), zones: Vec::new(), needle: false, color: None, steps: 10 }
    }
    /// Text below the value.
    pub fn label(mut self, s: impl Into<Arc<str>>) -> Self {
        self.label = s.into();
        self
    }
    /// Colours for parts of the range. Each zone ends at its value.
    pub fn zones(mut self, zones: impl IntoIterator<Item = (f64, Color)>) -> Self {
        self.zones = zones.into_iter().filter(|z| z.0.is_finite()).collect();
        self.zones.sort_by(|a, b| a.0.total_cmp(&b.0));
        self
    }
    /// Point at the value with a needle instead of filling the arc.
    pub fn needle(mut self) -> Self {
        self.needle = true;
        self
    }
    /// Colour of the arc or the needle where there are no zones.
    pub fn color(mut self, c: Color) -> Self {
        self.color = Some(c);
        self
    }
    /// How many steps the ticks mark, 10 by default; 0 for none.
    pub fn steps(mut self, n: usize) -> Self {
        self.steps = n.min(100);
        self
    }

    /// Draw the gauge.
    pub fn show(mut self, ui: &mut Ui) -> Response {
        crate::widgets::dressed!(self.base.style.material, self, ui, show());
        let base = &self.base;
        let id = base.make_id(ui, "gauge");
        let resp = ui.interact(id, Sense::HOVER);
        let t = ui.theme();
        let ink = Ink::new(ui);
        let scale = ink.k;
        let (lo, hi) = self.range;
        let share = |v: f64| if v.is_finite() { ((v - lo) / (hi - lo)).clamp(0.0, 1.0) as f32 } else { 0.0 };
        let text: Arc<str> = base.text(self.value).into();
        let name = if self.label.is_empty() { base.name.clone() } else { self.label.clone() };
        ui.describe(id, Semantics::new(Role::Progress, &*name).value(&*text));

        let own = self.color.unwrap_or_else(|| ChartPalette::from_theme(&t).color(0));
        let color = self.zones.iter().find(|z| self.value <= z.0).or(self.zones.last()).map_or(own, |z| z.1);
        let color = ui.animate_color(id.with("color"), color, Spring::SMOOTH);
        // Springy, like a needle with some mass.
        let seen = ui.screen_rect(id).is_some_and(|r| !r.is_empty());
        let target = if seen || ui.reduced_motion() { share(self.value) } else { ui.state(id) };
        ui.set_state(id, target);
        let at = ui.animate_from(id.with("value"), 0.0, target, if self.needle { Spring::new(0.7, 0.55) } else { Spring::new(0.6, 0.78) });

        let mut from = 0.0;
        let mut zones = Vec::new();
        for (end, c) in &self.zones {
            let to = share(*end);
            if to > from {
                zones.push((from, to, *c));
                from = to;
            }
        }
        let (needle, steps, label) = (self.needle, self.steps, self.label);
        let ends: [Arc<str>; 2] = [base.axis_text(lo).into(), base.axis_text(hi).into()];
        let (well, title, caption, quiet) = (t.well.lerp(t.fill, 0.5), t.title2.clone(), t.caption.clone(), t.text_secondary);
        let (fg, dark) = (t.text, t.dark);
        let paint = move |p: &mut Painter, r: Rect| {
            let foot = if needle { 44.0 } else { 20.0 };
            // A large scale must not use up a low gauge: the program has given its height. Then the
            // text is smaller too.
            let fit = scale.min((r.h / (foot * 2.0)).max(1.0));
            let (foot, less, scale) = (foot * fit, fit / scale, fit);
            let caption = TextStyle { size: caption.size * less, ..caption.clone() };
            let ink = Ink { font: ink.font.clone().size(ink.font.size * less), k: fit, ..ink.clone() };
            let radius = (r.w * 0.5).min(r.h - foot) - 1.0 * scale;
            if radius < 12.0 * scale.min(1.0) {
                return;
            }
            let width = (radius * 0.16).clamp(5.0 * scale, 18.0 * scale);
            let mid = radius - width * 0.5;
            // From the top, so that gauges with and without a needle line up.
            let c = vec2(r.center().x, r.y + radius + 1.0 * scale);
            let angle = |v: f32| PI + PI * v;

            // --- The scale ---
            if zones.is_empty() {
                p.arc(c, mid, width, PI, PI, well);
            } else {
                // Butt joints between zones, round ends outside: the outer ones go last.
                let space = 0.5 * width / mid + 0.02;
                for (i, (a, b, z)) in zones.iter().enumerate() {
                    let (first, last) = (i == 0, i + 1 == zones.len());
                    let (from, to) = (angle(*a) + if first { 0.0 } else { space }, angle(*b) - if last { 0.0 } else { space });
                    p.arc(c, mid, width, from.min(to), (to - from).max(0.01), z.fade(if needle { 0.92 } else { 0.24 }));
                }
            }
            // Too small for ticks, they would run into the text.
            let ticks = if steps == 0 || radius < 54.0 * scale { 0 } else { steps + 1 };
            for i in 0..ticks {
                let v = i as f32 / steps.max(1) as f32;
                let big = steps < 2 || i % 5 == 0;
                let d = Vec2::from_angle(angle(v));
                let r0 = radius - width - 5.0 * scale;
                p.line(c + d * r0, c + d * (r0 - if big { 5.0 } else { 2.5 } * scale), 1.5 * scale, quiet.fade(if big { 0.8 } else { 0.4 }));
            }

            // --- The value ---
            if needle {
                let v = at.clamp(-0.03, 1.03);
                let d = Vec2::from_angle(angle(v));
                let n = vec2(-d.y, d.x);
                let (tip, tail) = (c + d * (radius - width - 1.0 * scale), c - d * (radius * 0.13));
                let hub = (radius * 0.075).max(4.0 * scale);
                let low = vec2(0.0, 2.0 * scale);
                let shape = |o: Vec2, k: f32| ([tail + n * (hub * 0.62 * k) + o, tip + n * (0.9 * scale * k) + o], [tail - n * (hub * 0.62 * k) + o, tip - n * (0.9 * scale * k) + o]);
                let (a, b) = shape(low, 1.5);
                band(p, &a, &b, |_| Color::black(0.16));
                let (a, b) = shape(Vec2::ZERO, 1.0);
                band(p, &a, &b, |_| fg);
                p.shadow(Rect::from_center_size(c, Vec2::splat(hub * 2.0)), hub, Shadow::new(Color::black(0.35), 6.0 * scale, 2.0 * scale));
                p.circle(c, hub, Fill::vertical(color.lighten(0.3), color));
                p.circle(c, hub * 0.4, Color::white(0.9));
            } else if at > 0.001 {
                let sweep = PI * at.clamp(0.0, 1.02);
                p.arc(c, mid, width + 7.0 * scale, PI, sweep, color.fade(0.10 + 0.08 * dark));
                p.arc(c, mid, width, PI, sweep, Fill::horizontal(color.lerp(Color::BLACK, 0.12), color.lighten(0.2)));
                // A thin light along the ridge makes the arc round.
                p.arc(c, mid + width * 0.22, width * 0.16, PI, sweep, Fill::horizontal(Color::white(0.10), Color::white(0.45)));
            }

            // --- Text ---
            let mut font = TextStyle { size: (radius * if needle { 0.26 } else { 0.36 }).clamp(12.0 * scale, 36.0 * scale), ..title.clone() };
            let room = if needle { r.w * 0.6 } else { (radius - width) * 1.5 };
            let mut l = p.layout_text(&TextSpec::new(text.clone(), font.clone()), None);
            if l.size.x > room {
                font.size = (font.size * room / l.size.x).max(9.0 * scale.min(1.0));
                l = p.layout_text(&TextSpec::new(text.clone(), font).ellipsis(), Some(room));
            }
            let s = p.layout_text(&TextSpec::new(label.clone(), caption.clone()).ellipsis(), Some(room));
            let has_label = !label.is_empty();
            let y = if needle { c.y + radius * 0.10 + 2.0 * scale } else { c.y - l.size.y - if has_label { s.size.y - 6.0 * scale } else { -4.0 * scale } };
            p.text(&l, vec2(c.x - l.size.x * 0.5, y), fg);
            if has_label {
                p.text(&s, vec2(c.x - s.size.x * 0.5, y + l.size.y - 2.0 * scale), quiet);
            }
            for (i, e) in ends.iter().enumerate() {
                let x = c.x + mid * if i == 0 { -1.0 } else { 1.0 };
                axis::draw_label(p, e, vec2(x, c.y + width * 0.5 + 4.0 * scale), &ink, r);
            }
        };
        ui.leaf(Node::new(id, self.base.style.scaled(scale)).paint(paint));
        resp
    }
}
