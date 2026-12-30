//! Line charts and stacked areas.

use super::axis::{self, Frame, Ink};
use super::draw::{band, curve, dashes, envelope, height_at, thin_out};
use super::hud::{self, Aim, LegendItem, Mark, Tip, TipRow};
use super::track::{Enter, MORPH, Step, appear};
use super::*;
use crate::anim::{Easing, Spring};
use crate::geom::vec2;
use crate::ui::Sense;
use crate::widgets::focus_ring;
use std::cell::RefCell;

/// One or more lines over time or over categories.
///
/// The value axis starts at zero only when the data comes near it; use `min(0.0)` to
/// force it.
///
/// ```no_run
/// # use synex_ui::prelude::*;
/// # fn demo(ui: &mut Ui, history: &[(f64, f64)]) {
/// LineChart::new()
///     .name("CPU load")
///     .series(ChartSeries::xy("CPU", history.iter().copied()))
///     .area()
///     .format(|v| format!("{v:.0} %"))
///     .format_x(|t| format!("{t:.0} s"))
///     .show(ui);
/// # }
/// ```
pub struct LineChart {
    base: ChartBase,
    look: Look,
}
chart_builder!(LineChart, axes);

/// Areas on top of each other, showing how parts add up. All series share the labels.
pub struct AreaChart {
    base: ChartBase,
    look: Look,
}
chart_builder!(AreaChart, axes);

#[derive(Clone, Copy)]
struct Look {
    smooth: bool,
    area: bool,
    points: bool,
    stacked: bool,
    /// How large everything is compared to the design.
    k: f32,
}

impl LineChart {
    /// An empty chart; add at least one series.
    pub fn new() -> Self {
        LineChart { base: ChartBase::new("Line chart", 240.0), look: Look { smooth: true, area: false, points: false, stacked: false, k: 1.0 } }
    }
    /// Straight lines from point to point instead of smooth ones.
    pub fn straight(mut self) -> Self {
        self.look.smooth = false;
        self
    }
    /// Fill the space below the lines with a gradient.
    pub fn area(mut self) -> Self {
        self.look.area = true;
        self
    }
    /// Mark every point, not only the ones that are pointed at.
    pub fn points(mut self) -> Self {
        self.look.points = true;
        self
    }
    /// How to write positions of [`ChartSeries::xy`], on the axis and in the tooltip.
    pub fn format_x(mut self, f: impl Fn(f64) -> String + 'static) -> Self {
        self.base.format_x = Some(Rc::new(f));
        self
    }
    /// Draw the chart. The response tells which value is pointed at.
    pub fn show(mut self, ui: &mut Ui) -> ChartResponse {
        crate::widgets::dressed!(self.base.style.material, self, ui, show());
        show(self.base, self.look, "line-chart", ui)
    }
}

impl AreaChart {
    /// An empty chart; add at least one series.
    pub fn new() -> Self {
        AreaChart { base: ChartBase::new("Area chart", 240.0), look: Look { smooth: true, area: true, points: false, stacked: true, k: 1.0 } }
    }
    /// Connect the values with straight lines instead of smooth curves.
    pub fn straight(mut self) -> Self {
        self.look.smooth = false;
        self
    }
    /// Add the sum to the tooltip, under this name.
    pub fn total(mut self, name: impl Into<Arc<str>>) -> Self {
        self.base.total = Some(name.into());
        self
    }
    /// Draw the chart. The response tells which value is pointed at.
    pub fn show(mut self, ui: &mut Ui) -> ChartResponse {
        crate::widgets::dressed!(self.base.style.material, self, ui, show());
        show(self.base, self.look, "area-chart", ui)
    }
}

/// How long the lines take to draw themselves.
const REVEAL: f32 = 0.85;

fn show(base: ChartBase, mut look: Look, kind: &str, ui: &mut Ui) -> ChartResponse {
    let id = base.make_id(ui, kind);
    let plot = id.with("plot");
    let resp = ui.interact(plot, Sense::CLICK);
    let mut s = take_state(ui, id);
    let palette = base.palette(ui);
    let ink = Ink::new(ui);
    look.k = ink.k;
    let keys = keys(base.series.iter().map(|s| &s.name));
    s.sync(&base, &keys, &palette);

    let mark = |dashed: bool| if look.stacked { Mark::Box } else if dashed { Mark::Dashed } else { Mark::Line };
    let items: Vec<LegendItem> = s
        .live
        .iter()
        .filter(|l| l.present)
        .map(|l| LegendItem { key: l.key, name: l.name.clone(), color: l.color, mark: mark(l.dashed), value: None })
        .collect();
    let pointed = hud::legend_input(ui, id, &items, &mut s.hidden);

    // --- Ranges ---
    let numeric = base.numeric() && !look.stacked;
    let count = base.count();
    let shown: Vec<usize> = (0..base.series.len()).filter(|i| s.shown(keys[*i])).collect();
    let along = if numeric {
        let (a, b) = extent(shown.iter().filter_map(|i| base.series[*i].xs.as_ref()).flat_map(|x| x.first().into_iter().chain(x.last())).copied());
        if a < b { (a, b) } else if a == b { (a - 0.5, a + 0.5) } else { (0.0, 1.0) }
    } else if count > 1 {
        (0.0, count as f64 - 1.0)
    } else {
        (-0.5, 0.5)
    };
    let values = if look.stacked {
        let sum = |i: usize| shown.iter().filter_map(|k| base.series[*k].ys.get(i).copied()).filter(|v| v.is_finite()).reduce(|a, b| a + b).unwrap_or(f64::NAN);
        extent((0..count).map(sum))
    } else {
        extent(shown.iter().flat_map(|i| base.series[*i].ys.iter().copied()))
    };
    let empty = !values.0.is_finite();
    let height = if resp.rect.h > 0.0 { resp.rect.h / look.k } else { 200.0 };
    let (lo, hi, at) = value_range(&base, values, look.stacked, height);

    // --- Motion ---
    let step = Step::of(ui, MORPH);
    let dt = ui.motion_dt();
    let mut moving = s.step_visibility(&Step::of(ui, Spring::new(0.38, 1.0)), pointed);
    let axis_text = |v: f64| base.axis_text(v);
    moving |= s.value.go(&step, dt, lo, hi, &at, &axis_text);
    let gutter = if base.axes { at.iter().map(|v| text_width(ui, axis_text(*v), &ink)).fold(0.0, f32::max) + 8.0 * look.k } else { 2.0 * look.k };
    let gutter = ui.animate(id.with("gutter"), gutter, Spring::SMOOTH);
    let (rules, names) = super::rules(ui, id, &base, &ink, (lo, hi), false, resp.rect);
    let width = (resp.rect.w - gutter - names).max(1.0);
    if numeric {
        let mut n = (width / (90.0 * look.k)).clamp(1.0, 8.0) as usize;
        let mut marks = axis::ticks(along.0, along.1, axis::nice(along.0, along.1, n).2);
        // Long labels need more room than the guess left for them.
        while n > 1 && marks.iter().map(|x| text_width(ui, base.x_text(*x), &ink) + 16.0 * look.k).sum::<f32>() > width {
            n /= 2;
            marks = axis::ticks(along.0, along.1, axis::nice(along.0, along.1, n).2);
        }
        moving |= s.along.go(&step, dt, along.0, along.1, &marks, &|x| base.x_text(x).to_string());
    } else {
        moving |= s.along.go(&step, dt, along.0, along.1, &[], &|_| String::new());
    }
    let label_keys = super::keys(base.labels.iter());
    let key = |i: usize| label_keys.get(i).copied().unwrap_or(i as u64);
    let eps = ((along.1 - along.0) * 2.0e-4, (hi - lo) * 2.0e-4);
    for l in &mut s.live {
        if let Some(d) = base.series.get(l.index).filter(|_| l.present) {
            let xs = d.xs.as_deref().filter(|_| numeric);
            let n = if look.stacked { count } else { xs.map_or(d.ys.len(), |x| x.len().min(d.ys.len())) };
            let data = (0..n).map(|i| {
                let (key, x) = xs.map_or_else(|| (key(i), i as f64), |x| (x[i].to_bits(), x[i]));
                (key, x, d.ys.get(i).copied().unwrap_or(f64::NAN))
            });
            if !l.track.holds(data.clone()) {
                l.track.set(&data.collect::<Vec<_>>(), Enter::Neighbour);
            }
        }
        moving |= l.track.step(&step, eps);
    }
    let clock = appear(ui, plot, !empty, REVEAL);

    let labelled = base.axes && (numeric || !base.labels.is_empty());
    let room = Edges::new(gutter, 8.0 * look.k, if labelled { 6.0 } else { 2.0 } * look.k + names, if labelled { 24.0 } else { 7.0 } * look.k);
    let layout = Layout { room, along: s.along.range(), value: s.value.range(), sideways: false };

    // --- What is pointed at ---
    let f = layout.frame(resp.rect);
    let under = |p: Vec2| {
        let x = f.along_at(p);
        let near = |xs: &[f64]| {
            let i = xs.partition_point(|v| *v < x);
            [i.checked_sub(1), Some(i)].into_iter().flatten().filter_map(|i| xs.get(i).copied()).min_by(|a, b| (a - x).abs().total_cmp(&(b - x).abs()))
        };
        if numeric {
            shown.iter().filter_map(|i| base.series[*i].xs.as_deref().and_then(near)).min_by(|a, b| (a - x).abs().total_cmp(&(b - x).abs()))
        } else {
            (count > 0).then(|| x.round().clamp(0.0, count as f64 - 1.0))
        }
    };
    let mut hot = None;
    if !empty && !shown.is_empty() {
        if resp.focused {
            let mut xs: Vec<f64> = if numeric {
                shown.iter().filter_map(|i| base.series[*i].xs.as_ref()).flatten().copied().collect()
            } else {
                (0..count).map(|i| i as f64).collect()
            };
            xs.sort_by(f64::total_cmp);
            xs.dedup();
            hot = pick_with_keys(ui, &resp, &mut s.cursor, &xs, false);
        }
        if resp.hovered && let Some(p) = resp.pointer {
            hot = under(p);
        }
    }
    let tip = hot.map(|x| {
        let row = |i: &usize| {
            let l = s.live.iter().find(|l| l.present && l.index == *i)?;
            let (_, v) = base.series[*i].at(x)?;
            Some(TipRow { mark: Some((mark(l.dashed), l.color)), name: l.name.clone(), value: base.text(v).into() })
        };
        // Stacked areas are listed the way they lie on top of each other.
        let mut rows: Vec<TipRow> = if look.stacked { shown.iter().rev().filter_map(row).collect() } else { shown.iter().filter_map(row).collect() };
        if let Some(name) = &base.total {
            let sum = shown.iter().filter_map(|i| base.series[*i].at(x)).map(|v| v.1).filter(|v| v.is_finite()).sum();
            rows.push(TipRow { mark: None, name: name.clone(), value: base.text(sum).into() });
        }
        Tip { title: base.x_text(x), rows }
    });
    let hit = hot.and_then(|x| {
        let y = resp.pointer.filter(|_| resp.hovered).map_or(f.plot.y, |p| p.y);
        let mut sum = 0.0;
        shown
            .iter()
            .filter_map(|i| base.series[*i].at(x).map(|(k, v)| (*i, k, v)))
            .filter(|h| h.2.is_finite())
            .map(|(series, index, v)| {
                sum += v;
                (ChartHit { series, index }, (f.value(if look.stacked { sum } else { v }) - y).abs())
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|h| h.0)
    });
    describe_chart(ui, plot, &base, &shown, tip.as_ref());

    // The crosshair glides between the points and the dots ride on the lines.
    let on = ui.animate_bool(id.with("hot"), hot.is_some(), Spring::SMOOTH).clamp(0.0, 1.0);
    let cross = id.with("cross");
    if let Some(x) = hot {
        if on < 0.05 {
            ui.set_animation(cross, f.along(x));
        }
        ui.set_state(cross, x);
    }
    let last_x: f64 = ui.state(cross);
    let cross_x = ui.animate(cross, f.along(last_x), Spring::new(0.16, 0.9));
    let aim = hot.filter(|_| base.tooltip).map(|x| {
        let (a, b) = extent(shown.iter().filter_map(|i| base.series[*i].at(x)).map(|v| v.1));
        let (a, b) = if look.stacked { (0.0, values.1) } else { (a, b) };
        let (y0, y1) = if a.is_finite() { (f.value(b), f.value(a)) } else { (f.plot.y, f.plot.bottom()) };
        Aim::Beside(rect(f.along(x), y0, 0.0, y1 - y0))
    });

    // --- Drawing ---
    if moving {
        ui.request_repaint();
    }
    let t = ui.theme();
    let x_labels = LabelRow::new(ui, &base, &ink, labelled && !numeric, false, f.unit());
    let x_ticks = if labelled && numeric { s.along.ticks.clone() } else { Vec::new() };
    let empty_alpha = ui.animate_bool(id.with("empty"), empty, Spring::SMOOTH).clamp(0.0, 1.0);
    let data_alpha = if shown.is_empty() || empty { 1.0 - empty_alpha } else { 1.0 };
    let (live, ticks, drawn) = (s.live.clone(), s.value.ticks.clone(), s.drawn.clone());
    let (dark, focus, ring) = (t.dark, t.focus, resp.focus_visible);
    let (grid, axes, message) = (base.grid, base.axes, ui.tr(&base.empty));
    let paint = move |p: &mut Painter, r: Rect| {
        let f = layout.frame(r);
        if f.plot.is_empty() {
            return;
        }
        axis::draw_values(p, &f, &ticks, &ink, grid, axes);
        let marks = x_ticks.iter().map(|t| (f.along(t.at), t.label.clone(), t.alpha));
        axis::draw_below(p, &f, marks.chain(x_labels.place(&f, &live)), &ink, r);
        draw_empty(p, f.plot, &message, &ink, empty_alpha);

        let lines = drawn.lines(p, &f, &live, look);
        let reveal = Easing::InOutCubic.apply(clock / REVEAL);
        // A clip with room for the width of the lines; new data slides in under it.
        let window = rect(f.plot.x - 1.5 * look.k, r.y - 4.0 * look.k, f.plot.w * reveal + 3.0 * look.k, f.plot.bottom() - r.y + 8.0 * look.k);
        p.with_clip(window, 0.0, |p| {
            for l in lines.iter() {
                l.draw_area(p, &f, look, dark, data_alpha);
            }
            for rule in &rules {
                axis::draw_rule(p, &f, rule.value, &ink, reveal);
            }
            for l in lines.iter() {
                l.draw_line(p, look, dark, data_alpha);
            }
        });
        for l in lines.iter() {
            l.draw_points(p, window, look, data_alpha);
        }
        axis::draw_rule_names(p, &f, r, &rules, &ink, reveal);
        if on > 0.0 {
            axis::draw_crosshair(p, &f, cross_x, ink.quiet.fade(0.8 * on));
        }
        for l in lines.iter() {
            // A drop of light at the tip of the line while it is drawn.
            if reveal > 0.0 && reveal < 1.0 && let Some(y) = l.height(f.plot.x + f.plot.w * reveal) {
                let fade = ((1.0 - reveal) * 6.0).min(1.0) * l.alpha;
                draw_dot(p, vec2(f.plot.x + f.plot.w * reveal, y), 4.0, look.k, l.color, fade);
            }
            if on > 0.0 && let Some(y) = l.height(cross_x) {
                draw_dot(p, vec2(cross_x, y), 5.0 * (0.4 + 0.6 * on), look.k, l.color, on * l.alpha);
            }
        }
        if ring {
            focus_ring(p, r, 8.0 * look.k, focus);
        }
    };
    arrange(ui, id, base.style, base.legend, &items, &s.hidden, |ui, style| {
        ui.add(Node::new(plot, style).paint(paint), |ui| {
            hud::tip_show(ui, id, resp.rect, aim, || tip.unwrap_or_default());
        });
    });
    put_state(ui, id, s);
    ChartResponse { response: resp, hovered: hit, clicked: hit.filter(|_| resp.clicked) }
}

/// The names of the categories along the bottom.
#[derive(Clone)]
pub(super) struct LabelRow {
    labels: Vec<(usize, Arc<str>)>,
}

impl LabelRow {
    /// `slot` is the distance between two categories, which lie below each other if
    /// `stacked`.
    pub fn new(ui: &mut Ui, base: &ChartBase, ink: &Ink, on: bool, stacked: bool, slot: f32) -> Self {
        let Some(widest) = (if on { axis::widest(ui, &base.labels, ink) } else { None }) else { return LabelRow { labels: Vec::new() } };
        let stride = if stacked { (15.0 * ink.k / slot.max(0.001)).ceil().clamp(1.0, 1.0e9) as usize } else { axis::label_stride(widest / ink.k, slot / ink.k) };
        LabelRow { labels: base.labels.iter().enumerate().step_by(stride).map(|(i, l)| (i, l.clone())).collect() }
    }
    /// Where each label is at the moment; they travel with their values.
    pub fn place<'a>(&'a self, f: &'a Frame, live: &'a [Live]) -> impl Iterator<Item = (f32, Arc<str>, f32)> + 'a {
        let dots: Vec<f64> = live.iter().filter(|l| l.present && !self.labels.is_empty()).max_by_key(|l| l.track.dots.len()).map_or(Vec::new(), |l| l.track.live().map(|d| d.px).collect());
        self.labels.iter().map(move |(i, l)| (f.along(dots.get(*i).copied().unwrap_or(*i as f64)), l.clone(), 1.0))
    }
}

/// A series in pixels.
struct Shape {
    /// Unbroken pieces: the line and the line below it.
    runs: Vec<(Vec<Vec2>, Vec<Vec2>)>,
    /// Pieces with many values per pixel: their outline, and all values.
    clouds: Vec<Cloud>,
    /// The values themselves, unless there are too many.
    points: Vec<Vec2>,
    color: Color,
    dashed: bool,
    alpha: f32,
}

struct Cloud {
    /// Which of the runs it replaces.
    run: usize,
    upper: Vec<Vec2>,
    lower: Vec<Vec2>,
    all: Vec<Vec2>,
}

/// The lines as they were drawn last. At rest, nobody goes through all values again.
#[derive(Clone, Default)]
pub(super) struct Drawn(Rc<RefCell<(Vec<u64>, Rc<Vec<Shape>>)>>);

impl Drawn {
    fn lines(&self, p: &Painter, f: &Frame, live: &[Live], look: Look) -> Rc<Vec<Shape>> {
        let looks = [look.smooth, look.area, look.points, look.stacked].map(u64::from);
        let place = [f.plot.x, f.plot.y, f.plot.w, f.plot.h, p.scale_factor(), look.k].map(|v| v.to_bits() as u64);
        let mut key: Vec<u64> = looks.into_iter().chain(place).chain([f.along.0, f.along.1, f.value.0, f.value.1].map(f64::to_bits)).collect();
        for l in live {
            key.extend([l.track.version, l.vis.at.to_bits(), l.focus.at.to_bits(), l.dashed as u64]);
            key.extend(l.color.to_array().map(|c| c.to_bits() as u64));
        }
        let mut last = self.0.borrow_mut();
        if last.0 != key {
            *last = (key, Rc::new(shape(p, f, live, look)));
        }
        last.1.clone()
    }
}

fn shape(p: &Painter, f: &Frame, live: &[Live], look: Look) -> Vec<Shape> {
    let zero = f.value(f.zero());
    let mut out = Vec::new();
    // Running total for stacked areas.
    let mut total: Vec<f64> = Vec::new();
    for l in live {
        let vis = l.vis.at.clamp(0.0, 1.0);
        if vis <= 0.0 {
            continue;
        }
        let mut runs: Vec<(Vec<Vec2>, Vec<Vec2>)> = Vec::new();
        let (mut points, mut clouds) = (Vec::new(), Vec::new());
        let px = 1.0 / p.scale_factor().max(1.0);
        if look.stacked {
            total.resize(l.track.dots.len().max(total.len()), 0.0);
            let below: Vec<Vec2> = l.track.dots.iter().zip(&total).map(|(d, t)| f.point(d.px, *t)).collect();
            for (d, t) in l.track.dots.iter().zip(&mut total) {
                *t += if d.py.is_finite() { d.py * vis } else { 0.0 };
            }
            let above: Vec<Vec2> = l.track.dots.iter().zip(&total).map(|(d, t)| f.point(d.px, *t)).collect();
            if above.len() == 1 && l.track.dots[0].py.is_finite() {
                points.push(above[0]);
            }
            // Both lines keep the same number of points if they are thinned by position.
            let every = (above.len() as f32 / f.plot.w.max(1.0)).ceil().max(1.0) as usize;
            let thin = |v: Vec<Vec2>| curve(&v.into_iter().step_by(every).collect::<Vec<_>>(), look.smooth && every == 1);
            runs.push((thin(above), thin(below)));
        } else {
            let mut run: Vec<Vec2> = Vec::new();
            let mut finish = |run: &mut Vec<Vec2>| {
                let run = std::mem::take(run);
                if run.is_empty() {
                    return;
                }
                let all = run.len();
                let dense = all as f32 * look.k > f.plot.w * 0.5;
                if look.points && !dense {
                    points.extend(run.iter().copied());
                } else if all == 1 {
                    points.push(run[0]);
                }
                let outline = if l.dashed { None } else { envelope(&run, px) };
                let top = if let Some((upper, lower)) = outline {
                    let middle = upper.iter().zip(&lower).map(|(a, b)| a.lerp(*b, 0.5)).collect();
                    clouds.push(Cloud { run: runs.len(), upper, lower, all: run });
                    middle
                } else {
                    curve(&thin_out(run, px), look.smooth && !dense)
                };
                // A dashed line is a guess or a comparison and stays light.
                let area = look.area && !l.dashed;
                let top = if area { split_at(top, zero) } else { top };
                let base = if area { top.iter().map(|q| vec2(q.x, zero)).collect() } else { Vec::new() };
                runs.push((top, base));
            };
            for d in l.track.dots.iter() {
                if d.py.is_finite() {
                    run.push(f.point(d.px, d.py));
                } else {
                    finish(&mut run);
                }
            }
            finish(&mut run);
        }
        out.push(Shape { runs, clouds, points, color: l.color, dashed: l.dashed, alpha: l.alpha() });
    }
    out
}

/// Add a point wherever the line crosses `y`, so areas can turn over there.
fn split_at(line: Vec<Vec2>, y: f32) -> Vec<Vec2> {
    let mut out = Vec::with_capacity(line.len() + 4);
    for (i, q) in line.iter().enumerate() {
        if let Some(b) = i.checked_sub(1).map(|i| line[i])
            && (b.y - y) * (q.y - y) < 0.0
        {
            out.push(b.lerp(*q, (y - b.y) / (q.y - b.y)));
        }
        out.push(*q);
    }
    out
}

impl Shape {
    fn height(&self, x: f32) -> Option<f32> {
        let clouds = self.clouds.iter().find_map(|c| height_at(&c.all, x));
        clouds.or_else(|| self.runs.iter().find_map(|r| height_at(&r.0, x)))
    }
    fn draw_area(&self, p: &mut Painter, f: &Frame, look: Look, dark: f32, alpha: f32) {
        if !look.area {
            return;
        }
        let c = self.color;
        let a = self.alpha * alpha;
        for (top, below) in &self.runs {
            if look.stacked {
                let (hi, lo) = ((0.76 + 0.04 * dark) * a, (0.54 + 0.08 * dark) * a);
                band(p, top, below, |q| {
                    let t = ((q.y - f.plot.y) / f.plot.h).clamp(0.0, 1.0);
                    c.with_alpha(hi + (lo - hi) * t)
                });
                continue;
            }
            // Strongest where the line is furthest from zero.
            let zero = below.first().map_or(0.0, |q| q.y);
            let far = top.iter().map(|q| (q.y - zero).abs()).fold(1.0, f32::max);
            let strength = (0.40 - 0.02 * dark) * a;
            band(p, top, below, |q| c.with_alpha(strength * (q.y - zero).abs() / far));
        }
    }
    fn draw_line(&self, p: &mut Painter, look: Look, dark: f32, alpha: f32) {
        let a = self.alpha * alpha;
        let (c, width) = (self.color.with_alpha(a), if look.stacked { 1.75 } else { 2.25 } * look.k);
        for cloud in &self.clouds {
            let grow = |v: &[Vec2], d: f32| v.iter().map(|q| *q + vec2(0.0, d)).collect::<Vec<_>>();
            band(p, &grow(&cloud.upper, -0.8 * look.k), &grow(&cloud.lower, 0.8 * look.k), |_| c);
        }
        let is_line = |i: &usize| self.clouds.iter().all(|c| c.run != *i);
        for (_, (top, _)) in self.runs.iter().enumerate().filter(|(i, _)| is_line(i)) {
            if self.dashed {
                for d in dashes(top, 6.0 * look.k, 5.0 * look.k) {
                    p.polyline(&d, width, c);
                }
                continue;
            }
            if !look.stacked {
                // Lift the line off whatever shows through the glass; on dark glass it glows.
                let low: Vec<Vec2> = top.iter().map(|q| *q + vec2(0.0, 1.5 * look.k)).collect();
                p.polyline(&low, 5.0 * look.k, self.color.lerp(Color::BLACK, 0.55).fade(0.09 * a));
                p.polyline(top, 8.0 * look.k, self.color.fade(0.14 * dark * a));
            }
            p.polyline(top, width, c);
        }
    }
    /// Points in `window`; those that slide out of it fade.
    fn draw_points(&self, p: &mut Painter, window: Rect, look: Look, alpha: f32) {
        for q in &self.points {
            let a = self.alpha * alpha * (1.0 - (window.x - q.x).max(q.x - window.right()).max(0.0) / (6.0 * look.k)).max(0.0);
            if a > 0.0 && look.points {
                draw_dot(p, *q, 3.6, look.k, self.color, a);
            } else if a > 0.0 {
                p.circle(*q, 3.0 * look.k, self.color.with_alpha(a));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::Harness;

    #[test]
    fn a_chart_at_rest_keeps_its_outline() {
        let mut t = Harness::new(500.0, 300.0);
        let last = std::cell::Cell::new(1.0);
        let mut ui = |ui: &mut Ui| {
            let values = (0..5000).map(|i| if i == 4999 { last.get() } else { (i as f64 * 0.01).sin() });
            LineChart::new().id(Id::new("chart")).series(ChartSeries::new("A", values)).show(ui);
        };
        let drawn = |t: &mut Harness| t.ui.with_state(Id::new("chart"), |s: &mut ChartState| s.drawn.0.borrow().1.clone());
        t.settle(&mut ui);
        let a = drawn(&mut t);
        assert_eq!(a.len(), 1);
        t.step(0.1, &mut ui);
        assert!(Rc::ptr_eq(&a, &drawn(&mut t)));
        // One value out of many, another size, another look of the series.
        last.set(0.9);
        t.settle(&mut ui);
        let b = drawn(&mut t);
        assert!(!Rc::ptr_eq(&a, &b));
        t.resize(480.0, 300.0);
        t.settle(&mut ui);
        assert!(!Rc::ptr_eq(&b, &drawn(&mut t)));
    }

    #[test]
    fn a_closed_chart_gives_its_values_back() {
        let mut t = Harness::new(500.0, 300.0);
        let mut ui = |ui: &mut Ui| {
            let names = ["A", "B"].map(|n| ChartSeries::new(n, (0..1000).map(|i| i as f64)));
            _ = names.into_iter().fold(LineChart::new().id(Id::new("chart")), |c, s| c.series(s)).show(ui);
        };
        t.settle(&mut ui);
        t.click("B", &mut ui);
        let state = |t: &mut Harness| t.ui.with_state(Id::new("chart"), |s: &mut ChartState| (s.live.len(), s.hidden.len()));
        assert_eq!(state(&mut t), (2, 1));
        t.run(5.0, &mut |ui| ui.label("something else"));
        assert_eq!(state(&mut t), (2, 1));
        t.run(20.0, &mut |ui| ui.label("something else"));
        assert_eq!(state(&mut t), (0, 1), "what the user chose stays");
        t.settle(&mut ui);
        assert_eq!(state(&mut t), (2, 1));
    }
}
