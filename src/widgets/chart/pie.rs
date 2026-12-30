//! Donut and pie charts.

use super::axis::Ink;
use super::draw::{band, ring_segment};
use super::hud::{self, Aim, LegendItem, Mark, Tip, TipRow};
use super::track::{Glide, MORPH, Step, appear};
use super::*;
use crate::anim::{Easing, Spring};
use crate::geom::vec2;
use crate::input::CursorIcon;
use crate::text::TextStyle;
use crate::ui::Sense;
use crate::widgets::focus_ring;
use std::f32::consts::{FRAC_PI_2, TAU};

/// Shares of a whole, as a ring with text in the middle or as a pie.
///
/// The slice under the pointer swells, and the middle shows its value. Values must
/// not be negative; those that are count as nothing.
///
/// ```no_run
/// # use synex_ui::prelude::*;
/// # fn demo(ui: &mut Ui) {
/// DonutChart::new()
///     .slice("Photos", 128.0)
///     .slice("Apps", 86.0)
///     .slice("System", 24.0)
///     .center("Used")
///     .format(|v| format!("{v:.0} GB"))
///     .show(ui);
/// # }
/// ```
pub struct DonutChart {
    base: ChartBase,
    slices: Vec<(Arc<str>, f64, Option<Color>)>,
    center: Option<Arc<str>>,
    /// Inner radius as a share of the outer one.
    hole: f32,
    fold: Option<(usize, Arc<str>)>,
    percent: bool,
}
chart_builder!(DonutChart);

impl Default for DonutChart {
    fn default() -> Self {
        DonutChart::new()
    }
}

/// How far a slice reaches out under the pointer.
const SWELL: f32 = 6.0;

impl DonutChart {
    /// A ring without slices.
    pub fn new() -> Self {
        DonutChart { base: ChartBase::new("Donut chart", 200.0), slices: Vec::new(), center: None, hole: 0.68, fold: None, percent: true }
    }
    /// A full circle without a hole.
    pub fn pie() -> Self {
        DonutChart { hole: 0.0, base: ChartBase::new("Pie chart", 200.0), ..DonutChart::new() }
    }
    /// Add a slice.
    pub fn slice(mut self, name: impl Into<Arc<str>>, value: impl Into<f64>) -> Self {
        self.slices.push((name.into(), value.into(), None));
        self
    }
    /// Add a slice with its own colour.
    pub fn colored_slice(mut self, name: impl Into<Arc<str>>, value: impl Into<f64>, color: Color) -> Self {
        self.slices.push((name.into(), value.into(), Some(color)));
        self
    }
    /// Add several slices.
    pub fn slices<N: Into<Arc<str>>, V: Into<f64>>(mut self, items: impl IntoIterator<Item = (N, V)>) -> Self {
        self.slices.extend(items.into_iter().map(|(n, v)| (n.into(), v.into(), None)));
        self
    }
    /// Caption in the middle, below the sum of all values.
    pub fn center(mut self, caption: impl Into<Arc<str>>) -> Self {
        self.center = Some(caption.into());
        self
    }
    /// Size of the hole as a share of the radius: 0 is a pie, 0.68 the default.
    pub fn hole(mut self, share: f32) -> Self {
        self.hole = share.clamp(0.0, 0.95);
        self
    }
    /// Show at most `n` slices and sum up the smallest ones under this name. More than
    /// about eight colours cannot be told apart. Without this, it happens at 24 slices.
    pub fn fold(mut self, n: usize, name: impl Into<Arc<str>>) -> Self {
        self.fold = Some((n.max(2), name.into()));
        self
    }
    /// Show percentages in the legend and in the tooltip (on by default).
    pub fn percent(mut self, on: bool) -> Self {
        self.percent = on;
        self
    }
    /// Where the legend goes.
    pub fn legend(mut self, l: ChartLegend) -> Self {
        self.base.legend = l;
        self
    }

    /// Draw the chart. The series in the response is the position of the slice.
    pub fn show(mut self, ui: &mut Ui) -> ChartResponse {
        crate::widgets::dressed!(self.base.style.material, self, ui, show());
        // Every slice is a series with one value, so names keep colour and motion.
        let mut order: Vec<usize> = (0..self.slices.len()).collect();
        let size = |v: f64| if v.is_finite() { v.max(0.0) } else { 0.0 };
        let mut rest = None;
        let (n, name) = self.fold.take().unwrap_or_else(|| (24, ui.tr("Other")));
        if n < order.len() {
            let mut by_size = order.clone();
            by_size.sort_by(|a, b| size(self.slices[*b].1).total_cmp(&size(self.slices[*a].1)));
            let small = by_size.split_off(n - 1);
            rest = Some((name, small.iter().map(|i| size(self.slices[*i].1)).sum::<f64>()));
            order.retain(|i| by_size.contains(i));
        }
        for i in &order {
            let (name, v, color) = &self.slices[*i];
            self.base.series.push(ChartSeries { color: *color, ..ChartSeries::new(name.clone(), [size(*v)]) });
        }
        if let Some((name, v)) = rest {
            self.base.series.push(ChartSeries::new(name, [v]));
        }

        let mut base = self.base;
        let ink = Ink::new(ui);
        let k = ink.k;
        base.style = base.style.scaled(k);
        let id = base.make_id(ui, "donut-chart");
        let plot = id.with("plot");
        let resp = ui.interact(plot, Sense::CLICK);
        let mut s = take_state(ui, id);
        let palette = base.palette(ui);
        let keys = keys(base.series.iter().map(|s| &s.name));
        s.sync(&base, &keys, &palette);
        let value = |i: usize| base.series.get(i).and_then(|s| s.ys.first()).copied().unwrap_or(0.0);
        let sum: f64 = (0..base.series.len()).filter(|i| s.shown(keys[*i])).map(value).sum();
        let share = |v: f64| if sum > 0.0 { format!("{:.0}%", v / sum * 100.0) } else { "–".into() };
        let items: Vec<LegendItem> = s
            .live
            .iter()
            .filter(|l| l.present)
            .map(|l| {
                let v = value(l.index);
                let text = if !s.shown(l.key) { "–".into() } else if self.percent { share(v) } else { base.text(v) };
                LegendItem { key: l.key, name: l.name.clone(), color: l.color, mark: Mark::Box, value: Some(text.into()) }
            })
            .collect();
        let pointed = hud::legend_input(ui, id, &items, &mut s.hidden);

        // --- Motion ---
        let empty = sum <= 0.0;
        let step = Step::of(ui, MORPH);
        // Slices that leave shrink in relation to what was there.
        let scale = ui.with_state(id.with("scale"), |s: &mut f64| {
            if sum > 0.0 {
                *s = sum;
            }
            *s
        });
        let mut moving = s.step_visibility(&Step::of(ui, Spring::new(0.42, 0.9)), None);
        for l in &mut s.live {
            if l.present {
                l.track.set(&[(0, 0.0, value(l.index))], track::Enter::Zero);
            }
            moving |= l.track.step(&step, (1.0, scale.max(1.0e-300) * 1.0e-4));
        }
        let clock = appear(ui, plot, !empty, 0.9);
        let open = Easing::OutCubic.apply(clock / 0.9);

        // --- What is pointed at ---
        let slices = Slices::new(&s.live, open);
        let g = Circle::new(resp.rect, self.hole, k);
        let shown: Vec<usize> = (0..base.series.len()).filter(|i| s.shown(keys[*i]) && value(*i) > 0.0).collect();
        let mut hot = None;
        if resp.focused {
            let xs: Vec<f64> = shown.iter().map(|i| *i as f64).collect();
            hot = pick_with_keys(ui, &resp, &mut s.cursor, &xs, false).map(|x| x as usize);
        }
        if resp.hovered && let Some(p) = resp.pointer {
            let d = p - g.center;
            hot = None;
            // The hole belongs to nobody, but the rim is easy to hit.
            if d.length() < g.outer + SWELL * g.k && d.length() > g.inner - 4.0 * g.k {
                hot = slices.at(d.angle()).and_then(|i| s.live.get(i)).filter(|l| l.present).map(|l| l.index);
                ui.set_cursor(CursorIcon::Pointer);
            }
        }
        let hot = hot.or_else(|| pointed.and_then(|k| keys.iter().position(|q| *q == k)));
        let tip = hot.and_then(|i| {
            let l = s.live.iter().find(|l| l.present && l.index == i)?;
            let text = base.text(value(i));
            let text = if self.percent { format!("{text}  ·  {}", share(value(i))) } else { text };
            Some((l.key, Tip { title: "".into(), rows: vec![TipRow { mark: Some((Mark::Box, l.color)), name: l.name.clone(), value: text.into() }] }))
        });
        describe_chart(ui, plot, &base, &shown, tip.as_ref().map(|t| &t.1));

        // Slices swell and the others step back.
        let mut focus: Swell = ui.state(id.with("swell"));
        focus.retain(|(k, _)| s.live.iter().any(|l| l.key == *k));
        for l in &s.live {
            if !focus.iter().any(|f| f.0 == l.key) {
                focus.push((l.key, Glide::default()));
            }
        }
        let soft = Step::of(ui, Spring::new(0.3, 0.68));
        for (k, v) in &mut focus {
            let on = tip.as_ref().is_some_and(|t| t.0 == *k);
            moving |= v.go(&soft, if on { 1.0 } else { 0.0 }, 2.0e-3);
        }
        if moving {
            ui.request_repaint();
        }

        // --- Drawing ---
        let t = ui.theme();
        let drawn: Vec<(f32, f32, Color, f32)> = slices
            .arcs
            .iter()
            .zip(&s.live)
            .map(|((a, b), l)| (*a, *b, l.color, focus.iter().find(|f| f.0 == l.key).map_or(0.0, |f| f.1.at as f32)))
            .collect();
        let any = ui.animate_bool(id.with("any"), hot.is_some(), Spring::SMOOTH).clamp(0.0, 1.0);
        let ring = if self.hole > 0.0 { t.well } else { t.fill };
        // The middle: the sum, or the slice that is pointed at.
        let middle = (self.hole >= 0.45).then(|| {
            let (big, small) = match hot {
                Some(i) => (value(i), base.series[i].name.clone()),
                None if empty => (f64::NAN, ui.tr(&base.empty)),
                None => (sum, self.center.clone().unwrap_or_else(|| "".into())),
            };
            if big.is_nan() {
                return ("–".into(), None, small);
            }
            // Half a number would be read as another one.
            let short = base.format.is_none().then(|| chart_number_compact(big));
            (base.text(big), short, small)
        });
        let (hole, focus_c, focused) = (self.hole, t.focus, resp.focus_visible && hot.is_none());
        let (title, caption, text, quiet) = (t.title2.clone(), t.caption.clone(), t.text, t.text_secondary);
        let message = ui.tr(&base.empty);
        let paint = move |p: &mut Painter, r: Rect| {
            let g = Circle::new(r, hole, k);
            if g.outer < 4.0 * k.min(1.0) {
                return;
            }
            // An empty ring waits for the slices.
            let idle = if drawn.iter().all(|d| d.1 - d.0 < 1.0e-3) { 1.0 } else { 1.0 - open };
            let thick = g.outer - g.inner;
            p.arc(g.center, g.inner + thick * 0.5, thick, 0.0, TAU, ring.fade(idle));
            for (a, b, color, h) in &drawn {
                if b - a < 1.0e-4 {
                    continue;
                }
                let alone = b - a > TAU - 1.0e-3;
                let gap = if alone { 0.0 } else { (3.0 + 3.0 * h.max(0.0)) * g.k };
                let corner = if hole > 0.0 { ((g.outer - g.inner) * 0.3).min(7.0 * g.k) } else { 5.0 * g.k };
                let (inner, outer) = (g.inner - SWELL * g.k * 0.3 * h * hole, g.outer + SWELL * g.k * h);
                let (lower, upper) = ring_segment(g.center, inner, outer, a - FRAC_PI_2, b - FRAC_PI_2, gap, corner);
                let c = color.fade(1.0 - 0.45 * any * (1.0 - h.clamp(0.0, 1.0)));
                let light = c.lighten(0.24);
                // Lit from above, like everything made of glass here.
                band(p, &lower, &upper, |q| c.lerp(light, (0.5 - (q.y - g.center.y) / (2.0 * g.outer)).clamp(0.0, 1.0)));
            }
            if let Some((big, short, small)) = &middle {
                let room = g.inner * 2.0 * 0.8;
                let least = 9.0 * k.min(1.0);
                let mut font = TextStyle { size: (g.inner * 0.42).clamp(12.0 * k, 34.0 * k), ..title.clone() };
                let mut big: &String = big;
                let mut l = p.layout_text(&TextSpec::new(big.as_str(), font.clone()), None);
                if let Some(s) = short.as_ref().filter(|_| l.size.x > room * font.size / least) {
                    big = s;
                    l = p.layout_text(&TextSpec::new(big.as_str(), font.clone()), None);
                }
                if l.size.x > room {
                    font.size = (font.size * room / l.size.x).max(least);
                    l = p.layout_text(&TextSpec::new(big.as_str(), font).ellipsis(), Some(room));
                }
                let s = p.layout_text(&TextSpec::new(small.clone(), caption.clone()).ellipsis(), Some(room));
                let h = if small.is_empty() { l.size.y } else { l.size.y + s.size.y - 1.0 * k };
                let top = g.center.y - h * 0.5;
                p.text(&l, vec2(g.center.x - l.size.x * 0.5, top), text);
                p.text(&s, vec2(g.center.x - s.size.x * 0.5, top + l.size.y - 1.0 * k), quiet);
            } else if empty {
                draw_empty(p, r, &message, &ink, 1.0);
            }
            if focused {
                focus_ring(p, r, 8.0 * k, focus_c);
            }
        };
        // Without a hole there is no room for the value, so a tooltip shows it.
        let aim = tip.as_ref().filter(|_| base.tooltip && self.hole < 0.45).and_then(|t| {
            let i = s.live.iter().position(|l| l.key == t.0)?;
            let (a, b) = slices.arcs[i];
            let (dir, radius) = (Vec2::from_angle((a + b) * 0.5 - FRAC_PI_2), g.outer + SWELL * g.k);
            let rim = g.center + dir * radius;
            Some(Aim::Around { center: g.center, radius, dir, keep: rect(rim.x, rim.y, 0.0, 0.0) })
        });
        let r = ui.rect_of(id).filter(|r| r.w > 0.0).unwrap_or(rect(0.0, 0.0, 480.0 * k, 240.0 * k));
        // Not the height it has grown to for its legend, or the two places would take turns.
        let height = base.style.t.size.height.into_option().unwrap_or(r.h);
        let names = hud::legend_widths(ui, &items);
        // Lines of a legend below the ring.
        let (mut lines, mut x) = (1.0, 0.0);
        for w in names.iter().map(|w| w.min(r.w)) {
            if x > 0.0 && x + w > r.w {
                (lines, x) = (lines + 1.0, 0.0);
            }
            x += w + 2.0 * k;
        }
        let legend = match base.legend {
            // Beside the ring, unless the ring gets larger with the legend below.
            ChartLegend::Auto => {
                let beside = (r.w - 16.0 * k - names.iter().copied().fold(r.w * 0.3, f32::max)).min(height);
                let below = r.w.min(height - 12.0 * k - 26.0 * k * lines);
                if below > beside * 1.1 { ChartLegend::Bottom } else { ChartLegend::Right }
            }
            l => l,
        };
        // Rather a higher chart than a legend that covers what is around it.
        let style = match legend {
            ChartLegend::Right => base.style.min_height(28.0 * k * items.len() as f32),
            ChartLegend::Top | ChartLegend::Bottom => base.style.min_height((26.0 * lines + 52.0) * k),
            _ => base.style,
        };
        ui.set_state(id.with("swell"), focus);
        arrange(ui, id, style, legend, &items, &s.hidden, |ui, style| {
            ui.add(Node::new(plot, style).paint(paint), |ui| {
                hud::tip_show(ui, id, resp.rect, aim, || tip.map(|t| t.1).unwrap_or_default());
            });
        });
        put_state(ui, id, s);
        // Positions refer to the caller's list; the folded rest has none.
        let hit = hot.and_then(|i| order.get(i)).map(|i| ChartHit { series: *i, index: 0 });
        ChartResponse { response: resp, hovered: hit, clicked: hit.filter(|_| resp.clicked) }
    }
}

type Swell = Vec<(u64, Glide)>;

#[derive(Clone, Copy)]
struct Circle {
    center: Vec2,
    inner: f32,
    outer: f32,
    /// The scale of what is around the slices and between them.
    k: f32,
}

impl Circle {
    /// `k` is the scale of the theme.
    fn new(r: Rect, hole: f32, k: f32) -> Self {
        let half = r.w.min(r.h) * 0.5;
        // A large scale must not use up a small chart: the program has given its size.
        let k = k.min((half * 0.45 / (SWELL + 1.0)).max(1.0));
        let outer = (half - SWELL * k - 1.0 * k).max(0.0);
        Circle { center: r.center(), inner: outer * hole, outer, k }
    }
}

/// Start and end of every slice, clockwise from the top.
struct Slices {
    arcs: Vec<(f32, f32)>,
}

impl Slices {
    fn new(live: &[Live], open: f32) -> Self {
        let size = |l: &Live| l.track.dots.first().map_or(0.0, |d| d.py.max(0.0) * l.vis.at.clamp(0.0, 1.0));
        let sum: f64 = live.iter().map(size).filter(|v| v.is_finite()).sum();
        let mut at = 0.0;
        let arcs = live
            .iter()
            .map(|l| {
                let from = at;
                at += if sum > 0.0 { (size(l) / sum) as f32 * TAU * open } else { 0.0 };
                (from, at)
            })
            .collect();
        Slices { arcs }
    }
    /// The slice at an angle measured from the right, as [`Vec2::angle`] returns it.
    fn at(&self, angle: f32) -> Option<usize> {
        let a = (angle + FRAC_PI_2).rem_euclid(TAU);
        self.arcs.iter().position(|(from, to)| a >= *from && a < *to)
    }
}
