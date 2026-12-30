//! Candlestick charts for prices.

use super::axis::{self, Ink};
use super::hud::{self, Aim, Tip, TipRow};
use super::line::LabelRow;
use super::track::{Enter, MORPH, Step, appear, grow};
use super::*;
use crate::anim::Spring;
use crate::color::Fill;
use crate::ui::Sense;
use crate::widgets::focus_ring;

/// Prices of one period.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ChartCandle {
    /// First price.
    pub open: f64,
    /// Highest price.
    pub high: f64,
    /// Lowest price.
    pub low: f64,
    /// Last price.
    pub close: f64,
}

impl ChartCandle {
    /// Prices in the usual order.
    pub const fn new(open: f64, high: f64, low: f64, close: f64) -> Self {
        ChartCandle { open, high, low, close }
    }
}

/// Opening, highest, lowest and closing price per period.
///
/// ```no_run
/// # use synex_ui::prelude::*;
/// # fn demo(ui: &mut Ui) {
/// CandleChart::new([ChartCandle::new(10.0, 14.0, 9.0, 13.0), ChartCandle::new(13.0, 13.5, 11.0, 11.5)])
///     .labels(["Mon", "Tue"])
///     .show(ui);
/// # }
/// ```
pub struct CandleChart {
    base: ChartBase,
    colors: Option<(Color, Color)>,
    names: Option<[Arc<str>; 4]>,
}
chart_builder!(CandleChart);
chart_builder!(CandleChart, value_axis);

impl CandleChart {
    /// A chart of these candles, from old to new.
    pub fn new(candles: impl IntoIterator<Item = ChartCandle>) -> Self {
        let mut base = ChartBase::new("Price chart", 240.0);
        let mut v: [Vec<f64>; 4] = Default::default();
        for c in candles {
            // A candle with a missing part is a gap.
            let all = [c.open, c.high, c.low, c.close];
            let fine = all.iter().all(|v| v.is_finite());
            for (list, x) in v.iter_mut().zip(all) {
                list.push(if fine { x } else { f64::NAN });
            }
        }
        base.series = v.into_iter().enumerate().map(|(i, v)| ChartSeries::new(["open", "high", "low", "close"][i], v)).collect();
        CandleChart { base, colors: None, names: None }
    }
    /// One label per candle.
    pub fn labels<L: Into<Arc<str>>>(mut self, labels: impl IntoIterator<Item = L>) -> Self {
        self.base.labels = labels.into_iter().map(Into::into).collect();
        self
    }
    /// Colours of rising and falling candles, green and red by default.
    pub fn colors(mut self, up: Color, down: Color) -> Self {
        self.colors = Some((up, down));
        self
    }
    /// Words for open, high, low and close in the tooltip.
    pub fn names(mut self, names: [&str; 4]) -> Self {
        self.names = Some(names.map(Into::into));
        self
    }

    /// Draw the chart. The index in the response is the one of the candle.
    pub fn show(mut self, ui: &mut Ui) -> ChartResponse {
        crate::widgets::dressed!(self.base.style.material, self, ui, show());
        let mut base = self.base;
        let id = base.make_id(ui, "candle-chart");
        let plot = id.with("plot");
        let resp = ui.interact(plot, Sense::CLICK);
        let t = ui.theme();
        let mut s = take_state(ui, id);
        let ink = Ink::new(ui);
        let scale = ink.k;
        let keys = keys(base.series.iter().map(|s| &s.name));
        s.sync(&base, &keys, &base.palette(ui));
        let (up, down) = self.colors.unwrap_or((t.success, t.danger));

        let count = base.series[0].ys.len();
        let data = extent(base.series[1..3].iter().flat_map(|s| s.ys.iter().copied()));
        let empty = !data.0.is_finite();
        let height = if resp.rect.h > 0.0 { resp.rect.h / scale } else { 200.0 };
        let (lo, hi, at) = value_range(&base, data, false, height);
        let step = Step::of(ui, MORPH);
        let dt = ui.motion_dt();
        let mut moving = s.value.go(&step, dt, lo, hi, &at, &|v| base.axis_text(v));
        moving |= s.along.go(&step, dt, -0.5, count.max(1) as f64 - 0.5, &[], &|_| String::new());
        let label_keys = super::keys(base.labels.iter());
        for (l, d) in s.live.iter_mut().zip(&base.series) {
            let all: Vec<(u64, f64, f64)> = d.ys.iter().enumerate().map(|(i, v)| (label_keys.get(i).copied().unwrap_or(i as u64), i as f64, *v)).collect();
            l.track.set(&all, Enter::Neighbour);
            moving |= l.track.step(&step, (2.0e-4 * count.max(1) as f64, (hi - lo) * 2.0e-4));
        }
        if moving {
            ui.request_repaint();
        }
        let clock = appear(ui, plot, !empty, 1.1);
        let gutter = if base.axes { at.iter().map(|v| text_width(ui, base.axis_text(*v), &ink)).fold(0.0, f32::max) + 8.0 * scale } else { 2.0 * scale };
        let labelled = base.axes && !base.labels.is_empty();
        let (rules, names) = super::rules(ui, id, &base, &ink, (lo, hi), false, resp.rect);
        let room = Edges::new(ui.animate(id.with("gutter"), gutter, Spring::SMOOTH), 8.0 * scale, 2.0 * scale + names, if labelled { 24.0 } else { 7.0 } * scale);
        let layout = Layout { room, along: s.along.range(), value: s.value.range(), sideways: false };

        let f = layout.frame(resp.rect);
        let mut hot = None;
        if !empty {
            if resp.focused {
                let xs: Vec<f64> = (0..count).map(|i| i as f64).collect();
                hot = pick_with_keys(ui, &resp, &mut s.cursor, &xs, false);
            }
            if resp.hovered && let Some(p) = resp.pointer {
                hot = Some(f.along_at(p).round().clamp(0.0, count as f64 - 1.0));
            }
        }
        let hot = hot.map(|x| x as usize).filter(|i| base.series[0].ys.get(*i).is_some_and(|v| v.is_finite()));
        // In the words of the interface from here on, for the tooltip and for screen readers.
        let names = self.names.unwrap_or_else(|| ui.locale().prices.map(Into::into));
        base.series.iter_mut().zip(names).for_each(|(s, n)| s.name = n);
        let tip = hot.map(|i| {
            let rows = base.series.iter().map(|s| TipRow { mark: None, name: s.name.clone(), value: base.text(s.ys[i]).into() }).collect();
            Tip { title: base.x_text(i as f64), rows }
        });
        describe_chart(ui, plot, &base, &[0, 1, 2, 3], tip.as_ref());
        let on = ui.animate_bool(id.with("hot"), hot.is_some(), Spring::SMOOTH).clamp(0.0, 1.0);
        let glow = id.with("glow");
        if let Some(i) = hot {
            if on < 0.05 {
                ui.set_animation(glow, i as f32);
            }
            ui.set_state(glow, i as f32);
        }
        let to: f32 = ui.state(glow);
        let glow_at = ui.animate(glow, to, Spring::new(0.2, 0.9)) as f64;
        let aim = hot.filter(|_| base.tooltip).map(|i| {
            let (a, b) = (f.value(base.series[1].ys[i]), f.value(base.series[2].ys[i]));
            Aim::Beside(rect(f.along(i as f64 - 0.5), a, f.unit(), b - a))
        });

        let row = LabelRow::new(ui, &base, &ink, labelled, false, f.unit());
        let (live, ticks) = (s.live.clone(), s.value.ticks.clone());
        let (grid, axes, message) = (base.grid, base.axes, ui.tr(&base.empty));
        let (focus, ring) = (t.focus, resp.focus_visible);
        let paint = move |p: &mut Painter, r: Rect| {
            let f = layout.frame(r);
            if f.plot.is_empty() {
                return;
            }
            axis::draw_values(p, &f, &ticks, &ink, grid, axes);
            axis::draw_below(p, &f, row.place(&f, &live), &ink, r);
            if empty {
                return draw_empty(p, f.plot, &message, &ink, 1.0);
            }
            if on > 0.0 {
                axis::draw_crosshair(p, &f, f.along(glow_at), ink.quiet.fade(0.7 * on));
            }
            let [o, h, l, c] = [0, 1, 2, 3].map(|i| live.get(i).map_or(&[][..], |l| l.track.dots.as_slice()));
            let n = o.len().min(h.len()).min(l.len()).min(c.len());
            let w = (f.unit() * 0.62).clamp(0.6, 16.0 * scale);
            let every = (1.2 * scale / f.unit().max(1.0e-6)).ceil().max(1.0) as usize;
            let stagger = 0.5 / n.max(1) as f32;
            p.with_clip(rect(f.plot.x - 1.0 * scale, r.y - 4.0 * scale, f.plot.w + 2.0 * scale, f.plot.bottom() - r.y + 8.0 * scale), 0.0, |p| {
                for i in (0..n).step_by(every) {
                    // Several periods per pixel become one.
                    let part = i..(i + every).min(n);
                    let (_, top) = extent(h[part.clone()].iter().map(|d| d.py));
                    let (bottom, _) = extent(l[part.clone()].iter().map(|d| d.py));
                    let (from, to) = (o[i].py, c[part.end - 1].py);
                    if !(top.is_finite() && bottom.is_finite() && from.is_finite() && to.is_finite()) {
                        continue;
                    }
                    let k = if clock >= 1.1 { 1.0 } else { grow(clock, i as f32 * stagger, Spring::new(0.42, 0.75)) };
                    let mid = f.value((from + to) * 0.5);
                    let y = |v: f64| mid + (f.value(v) - mid) * k;
                    let x = f.along(o[i].px);
                    let near = (1.0 - (glow_at - o[i].px).abs()).clamp(0.0, 1.0) as f32;
                    let color = if to >= from { up } else { down }.fade((1.0 - 0.45 * on * (1.0 - near)) * k.clamp(0.0, 1.0));
                    p.rect(rect(x - 0.75 * scale, y(top), 1.5 * scale, y(bottom) - y(top)), 0.75 * scale, color.fade(0.85));
                    let (a, b) = (y(from.max(to)), y(from.min(to)));
                    let b = b.max(a + 1.5 * scale);
                    p.rect(rect(x - w * 0.5, a, w, b - a), (w * 0.3).min(3.0 * scale), Fill::vertical(color.lighten(0.18), color));
                }
            });
            for rule in &rules {
                axis::draw_rule(p, &f, rule.value, &ink, 1.0);
            }
            axis::draw_rule_names(p, &f, r, &rules, &ink, 1.0);
            if ring {
                focus_ring(p, r, 8.0 * scale, focus);
            }
        };
        arrange(ui, id, base.style, ChartLegend::Hidden, &[], &s.hidden, |ui, style| {
            ui.add(Node::new(plot, style).paint(paint), |ui| {
                hud::tip_show(ui, id, resp.rect, aim, || tip.unwrap_or_default());
            });
        });
        put_state(ui, id, s);
        let hit = hot.map(|index| ChartHit { series: 0, index });
        ChartResponse { response: resp, hovered: hit, clicked: hit.filter(|_| resp.clicked) }
    }
}
