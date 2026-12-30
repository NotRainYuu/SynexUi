//! Word-sized charts without axes.

use super::draw::{band, curve, thin_out};
use super::track::{Dot, Enter, MORPH, Step, Track, appear, grow};
use super::{ChartPalette, chart_number, clean, draw_dot, extent};
use crate::anim::{Easing, Spring};
use crate::color::{Color, Fill};
use crate::geom::{Radii, Rect, rect, vec2};
use crate::id::Id;
use crate::paint::Painter;
use crate::style::Style;
use crate::ui::{Node, Response, Role, Semantics, Sense, Ui};
use crate::widgets::list::row_scale;
use crate::widgets::styled;
use std::sync::Arc;

/// A small line that shows a trend beside a number.
///
/// ```no_run
/// # use synex_ui::prelude::*;
/// # fn demo(ui: &mut Ui) {
/// Sparkline::new([3.0, 4.0, 3.5, 6.0, 8.0]).area().show(ui);
/// # }
/// ```
pub struct Sparkline {
    values: Vec<f64>,
    name: Arc<str>,
    color: Option<Color>,
    area: bool,
    bars: bool,
    dot: bool,
    id: Option<Id>,
    style: Style,
}
styled!(Sparkline);

impl Sparkline {
    /// `NaN` leaves a gap.
    pub fn new<V: Into<f64>>(values: impl IntoIterator<Item = V>) -> Self {
        Sparkline {
            values: values.into_iter().map(|v| clean(v.into())).collect(),
            name: "Trend".into(),
            color: None,
            area: false,
            bars: false,
            dot: true,
            id: None,
            style: Style::row().size(96.0, 28.0).shrink(1.0).min_width(24.0).designed(),
        }
    }
    /// What it shows, for screen readers.
    pub fn name(mut self, s: impl Into<Arc<str>>) -> Self {
        self.name = s.into();
        self
    }
    /// Colour to use instead of the one from the theme.
    pub fn color(mut self, c: Color) -> Self {
        self.color = Some(c);
        self
    }
    /// Fill the space below the line with a gradient.
    pub fn area(mut self) -> Self {
        self.area = true;
        self
    }
    /// Small bars instead of a line; the last one is the strongest.
    pub fn bars(mut self) -> Self {
        self.bars = true;
        self
    }
    /// Mark the latest value (on by default).
    pub fn dot(mut self, on: bool) -> Self {
        self.dot = on;
        self
    }
    /// A fixed id, for widgets that change their place or share their name.
    pub fn id(mut self, id: Id) -> Self {
        self.id = Some(id);
        self
    }

    /// Draw the line.
    pub fn show(mut self, ui: &mut Ui) -> Response {
        crate::widgets::dressed!(self, ui, show());
        let id = self.id.unwrap_or_else(|| ui.make_id(("sparkline", &self.name)));
        let resp = ui.interact(id, Sense::HOVER);
        let last = self.values.iter().rev().find(|v| v.is_finite());
        ui.describe(id, Semantics::new(Role::Image, &*self.name).value(last.map_or(String::new(), |v| chart_number(*v))));

        let (lo, hi) = extent(self.values.iter().copied());
        let empty = !lo.is_finite();
        // Bars start at zero, lines use the whole height; a flat line runs in the middle.
        let (lo, hi) = if empty { (0.0, 1.0) } else if self.bars { (lo.min(0.0), hi.max(0.0)) } else { (lo, hi) };
        let (lo, hi) = if hi > lo { (lo, hi) } else { (lo - 1.0, hi + 1.0) };
        let scale = move |v: f64| (v - lo) / (hi - lo);
        let n = self.values.len();
        // Values are kept as shares of the height, so a new range morphs as well.
        let data = self.values.iter().enumerate().map(|(i, v)| (i as u64, i as f64 / (n.max(2) - 1) as f64, scale(*v)));
        let step = Step::of(ui, MORPH);
        let mut track: Track = ui.with_state(id, std::mem::take);
        ui.uses_heavy::<Track>(id);
        if !track.holds(data.clone()) {
            track.set(&data.collect::<Vec<_>>(), if self.bars { Enter::Zero } else { Enter::Neighbour });
        }
        if track.step(&step, (1.0e-3, 1.0e-3)) {
            ui.request_repaint();
        }
        let clock = appear(ui, id, !empty, 0.8);
        let color = self.color.unwrap_or_else(|| ChartPalette::from_theme(&ui.theme()).color(0));
        let (area, bars, dot, k) = (self.area, self.bars, self.dot, row_scale(ui));
        let dots = track.dots.clone();
        ui.with_state(id, |s| *s = track);

        let paint = move |p: &mut Painter, r: Rect| {
            if bars {
                return draw_bars(p, r, &dots, scale(0.0) as f32, color, clock, k);
            }
            let inside = r.expand2(if dot { -4.0 } else { -1.0 } * k, -4.0 * k);
            let reveal = Easing::InOutCubic.apply(clock / 0.8);
            let window = rect(r.x, r.y, inside.x - r.x + inside.w * reveal + 1.5 * k, r.h);
            let place = |d: &Dot| inside.at(d.px as f32, 1.0 - d.py as f32);
            p.with_clip(window, 0.0, |p| {
                for run in dots.split(|d| !d.py.is_finite()).filter(|r| !r.is_empty()) {
                    let dense = run.len() as f32 * k > inside.w * 0.5;
                    let line = curve(&thin_out(run.iter().map(place).collect(), 1.0), !dense);
                    if area {
                        let base: Vec<_> = line.iter().map(|q| vec2(q.x, r.bottom())).collect();
                        band(p, &line, &base, |q| color.fade(0.36 * ((r.bottom() - q.y) / r.h).clamp(0.0, 1.0)));
                    }
                    match line.as_slice() {
                        [q] => p.circle(*q, 1.5 * k, color),
                        l => p.polyline(l, 1.75 * k, color),
                    }
                }
            });
            if dot && let Some(d) = dots.iter().rev().find(|d| d.py.is_finite()) {
                let grown = ((clock - 0.6) / 0.2).clamp(0.0, 1.0);
                draw_dot(p, place(d), 3.4 * grown, k, color, 1.0);
            }
        };
        ui.leaf(Node::new(id, self.style.scaled(k)).paint(paint));
        resp
    }
}

fn draw_bars(p: &mut Painter, r: Rect, dots: &[Dot], zero: f32, color: Color, clock: f32, k: f32) {
    let n = dots.len().max(1);
    let slot = r.w / n as f32;
    let w = (slot * 0.66).clamp(0.5, 10.0 * k);
    let every = (k / slot.max(1.0e-6)).ceil().max(1.0) as usize;
    for (i, d) in dots.iter().enumerate().step_by(every).filter(|(_, d)| d.py.is_finite()) {
        let rise = grow(clock, 0.3 * i as f32 / n as f32, Spring::new(0.4, 0.75));
        let v = zero + (d.py as f32 - zero) * rise;
        let (a, b) = (r.bottom() - r.h * v.max(zero), r.bottom() - r.h * v.min(zero));
        // Even nothing leaves a trace.
        let h = (b - a).max(1.5 * k);
        let c = if i + every >= n { color } else { color.fade(0.5) };
        let round = (w * 0.5).min(3.0 * k);
        let radii = if v >= zero { Radii::new(round, round, 0.5 * k, 0.5 * k) } else { Radii::new(0.5 * k, 0.5 * k, round, round) };
        p.rect(rect(r.x + slot * (i as f32 + 0.5) - w * 0.5, if v >= zero { b - h } else { a }, w, h), radii, Fill::vertical(c.lighten(0.15), c));
    }
}

impl Ui {
    /// A small trend line.
    pub fn sparkline<V: Into<f64>>(&mut self, values: impl IntoIterator<Item = V>) -> Response {
        Sparkline::new(values).show(self)
    }
}
