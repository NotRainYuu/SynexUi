//! Bar charts.

use super::axis::{self, Frame, Ink};
use super::hud::{self, Aim, LegendItem, Mark, Tip, TipRow};
use super::line::LabelRow;
use super::track::{Enter, MORPH, Step, appear, grow, restart};
use super::*;
use crate::anim::Spring;
use crate::color::Fill;
use crate::geom::{Radii, Vec2, vec2};
use crate::ui::Sense;
use crate::widgets::focus_ring;

/// Bars for comparing categories: side by side, stacked, upright or lying down.
///
/// ```no_run
/// # use synex_ui::prelude::*;
/// # fn demo(ui: &mut Ui) {
/// BarChart::new()
///     .labels(["Q1", "Q2", "Q3", "Q4"])
///     .series(ChartSeries::new("2024", [42, 51, 63, 58]))
///     .series(ChartSeries::new("2025", [55, 61, 70, 84]))
///     .stacked()
///     .show(ui);
/// # }
/// ```
pub struct BarChart {
    base: ChartBase,
    look: Look,
    /// What the program wants instead of the design.
    thick: Option<f32>,
    radius: Option<f32>,
}
chart_builder!(BarChart, axes);

#[derive(Clone, Copy)]
struct Look {
    stacked: bool,
    sideways: bool,
    values: bool,
    /// Thickest a bar may get, and the radius of its outer end.
    thick: f32,
    radius: f32,
    /// How large everything is compared to the design.
    k: f32,
}

impl BarChart {
    /// An empty chart; add at least one series.
    pub fn new() -> Self {
        BarChart { base: ChartBase::new("Bar chart", 240.0), look: Look { stacked: false, sideways: false, values: false, thick: 28.0, radius: 6.0, k: 1.0 }, thick: None, radius: None }
    }
    /// Put the series on top of each other instead of side by side.
    pub fn stacked(mut self) -> Self {
        self.look.stacked = true;
        self
    }
    /// Bars that run to the right, with room for long labels.
    pub fn horizontal(mut self) -> Self {
        self.look.sideways = true;
        self
    }
    /// Write each value at the end of its bar, or the sum if they are stacked. Leaves
    /// out those that do not fit.
    pub fn values(mut self) -> Self {
        self.look.values = true;
        self
    }
    /// Greatest thickness of a bar, 28 by default.
    pub fn thickness(mut self, px: f32) -> Self {
        self.thick = Some(px.max(1.0));
        self
    }
    /// Radius of the outer end, 6 by default.
    pub fn radius(mut self, r: f32) -> Self {
        self.radius = Some(r.max(0.0));
        self
    }
    /// Add the sum to the tooltip, under this name.
    pub fn total(mut self, name: impl Into<Arc<str>>) -> Self {
        self.base.total = Some(name.into());
        self
    }

    /// Draw the chart. The response tells which bar is pointed at.
    pub fn show(mut self, ui: &mut Ui) -> ChartResponse {
        crate::widgets::dressed!(self.base.style.material, self, ui, show());
        let BarChart { base, mut look, thick, radius } = self;
        let id = base.make_id(ui, "bar-chart");
        let plot = id.with("plot");
        let resp = ui.interact(plot, Sense::CLICK);
        let mut s = take_state(ui, id);
        let palette = base.palette(ui);
        let ink = Ink::new(ui);
        look = Look { thick: thick.unwrap_or(28.0 * ink.k), radius: radius.unwrap_or(6.0 * ink.k), k: ink.k, ..look };
        let keys = keys(base.series.iter().map(|s| &s.name));
        s.sync(&base, &keys, &palette);
        let items: Vec<LegendItem> = s
            .live
            .iter()
            .filter(|l| l.present)
            .map(|l| LegendItem { key: l.key, name: l.name.clone(), color: l.color, mark: Mark::Box, value: None })
            .collect();
        let pointed = hud::legend_input(ui, id, &items, &mut s.hidden);

        // --- Ranges ---
        let count = base.count();
        let shown: Vec<usize> = (0..base.series.len()).filter(|i| s.shown(keys[*i])).collect();
        let value = |k: usize, i: usize| base.series[k].ys.get(i).copied().unwrap_or(f64::NAN);
        let sums = |i: usize| {
            shown.iter().map(|k| value(*k, i)).filter(|v| v.is_finite()).fold((0.0, 0.0), |(up, down), v| if v > 0.0 { (up + v, down) } else { (up, down + v) })
        };
        let data = extent(shown.iter().flat_map(|i| base.series[*i].ys.iter().copied()));
        let empty = !data.0.is_finite();
        let data = if look.stacked && !empty { extent((0..count).map(sums).flat_map(|(a, b)| [a, b])) } else { data };
        let size = if resp.rect.is_empty() { vec2(300.0, 200.0) * look.k } else { resp.rect.size() };
        let (lo, hi, at) = value_range(&base, data, true, if look.sideways { size.x * 0.65 } else { size.y } / look.k);
        let along = (-0.5, count.max(1) as f64 - 0.5);

        // --- Motion ---
        let step = Step::of(ui, MORPH);
        let dt = ui.motion_dt();
        let mut moving = s.step_visibility(&Step::of(ui, Spring::new(0.38, 0.9)), pointed);
        let axis_text = |v: f64| base.axis_text(v);
        moving |= s.value.go(&step, dt, lo, hi, &at, &axis_text);
        moving |= s.along.go(&step, dt, along.0, along.1, &[], &|_| String::new());
        let label_keys = super::keys(base.labels.iter());
        let eps = (2.0e-4 * count.max(1) as f64, (hi - lo) * 2.0e-4);
        for l in &mut s.live {
            if let Some(d) = base.series.get(l.index).filter(|_| l.present) {
                let all = (0..count).map(|i| (label_keys.get(i).copied().unwrap_or(i as u64), i as f64, d.ys.get(i).copied().unwrap_or(f64::NAN)));
                if !l.track.holds(all.clone()) {
                    l.track.set(&all.collect::<Vec<_>>(), Enter::Zero);
                }
            }
            moving |= l.track.step(&step, eps);
        }
        // Bars rise one after another, but the last one does not keep people waiting.
        let stagger = 0.35 / count.max(1) as f32;
        let clock = appear(ui, plot, !empty, 1.2);
        // Stacking is a motion; turning around starts over, as nothing stays in its place.
        let before: Option<bool> = ui.state(id.with("sideways"));
        let turned = before.is_some_and(|b| b != look.sideways);
        if before != Some(look.sideways) {
            ui.set_state(id.with("sideways"), Some(look.sideways));
        }
        let clock = if turned && !ui.reduced_motion() { restart(ui, plot) } else { clock };
        let piled = if look.stacked { 1.0 } else { 0.0 };
        if turned {
            ui.set_animation(id.with("pile"), piled);
        }
        let pile = ui.animate(id.with("pile"), piled, Spring::SMOOTH);

        let mut texts: Vec<Vec<Arc<str>>> = if look.values && count <= 200 {
            let write = |v: f64| if v.is_finite() { base.text(v).into() } else { "".into() };
            if look.stacked {
                vec![(0..count).map(|i| { let (a, b) = sums(i); write(a + b) }).collect()]
            } else {
                (0..base.series.len()).map(|k| (0..count).map(|i| write(value(k, i))).collect()).collect()
            }
        } else {
            Vec::new()
        };
        let labelled = base.axes && !base.labels.is_empty();
        let mut room = if look.sideways {
            let widest = if labelled { axis::widest(ui, &base.labels, &ink) } else { None };
            let w = widest.map_or(0.0, |w| w + 10.0 * look.k).min(size.x * 0.38);
            let written: Vec<Arc<str>> = if look.stacked { texts.concat() } else { shown.iter().filter_map(|k| texts.get(*k)).flatten().cloned().collect() };
            let end = if look.values { axis::widest(ui, &written, &strong(&ink)).unwrap_or(0.0) + 8.0 * look.k } else { 10.0 * look.k };
            Edges::new(w.max(2.0 * look.k), 2.0 * look.k, end, if base.axes { 24.0 } else { 2.0 } * look.k)
        } else {
            let w = if base.axes { at.iter().map(|v| text_width(ui, axis_text(*v), &ink)).fold(0.0, f32::max) + 8.0 * look.k } else { 2.0 * look.k };
            Edges::new(w, if look.values { 18.0 } else { 8.0 } * look.k, 2.0 * look.k, if labelled { 24.0 } else { 7.0 } * look.k)
        };
        // Numbers at bars that go down to the end of the axis keep clear of the labels there.
        let mut under = 0.0f32;
        if look.values && !look.stacked {
            let bold = strong(&ink);
            let inner = size - vec2(room.left + room.right, room.top + room.bottom);
            let (len, slot) = if look.sideways { (inner.x, inner.y) } else { (inner.y, inner.x) };
            let (len, free) = (len.max(1.0), Bars::text_room(slot / count.max(1) as f32, shown.len() as f32, look));
            for (k, i) in shown.iter().flat_map(|k| (0..count.min(200)).map(move |i| (*k, i))) {
                let v = value(k, i);
                if let Some(t) = texts.get(k).and_then(|t| t.get(i)).filter(|_| v < 0.0) {
                    let text = ui.layout_text(&TextSpec::new(t.clone(), bold.font.clone()), None).size;
                    if !Bars::text_fits(text, look, free) {
                        continue;
                    }
                    let text = if look.sideways { text.x + 8.0 * look.k } else { 17.0 * look.k };
                    under = under.max(text - ((v - lo) / (hi - lo).max(f64::MIN_POSITIVE)) as f32 * len * 0.8);
                }
            }
        }
        // In a narrow chart the bars matter more than their numbers.
        if look.sideways && look.values && size.x - room.left - room.right - under < size.x * 0.25 {
            texts.clear();
            (room.right, under) = (10.0 * look.k, 0.0);
        }
        if turned {
            ui.set_animation(id.with("gutter"), room.left);
            ui.set_animation(id.with("end"), room.right);
            ui.set_animation(id.with("under"), under);
        }
        let under = ui.animate(id.with("under"), under, Spring::SMOOTH).max(0.0);
        let mut room = Edges { left: ui.animate(id.with("gutter"), room.left, Spring::SMOOTH), right: ui.animate(id.with("end"), room.right, Spring::SMOOTH), ..room };
        let (rules, names) = super::rules(ui, id, &base, &ink, (lo, hi), look.sideways, resp.rect);
        if look.sideways {
            room.top += names;
            room.left += under;
        } else {
            room.right += names;
            room.bottom += under;
        }
        let layout = Layout { room, along: s.along.range(), value: s.value.range(), sideways: look.sideways };

        // --- What is pointed at ---
        let f = layout.frame(resp.rect);
        let mut hot = None;
        if !empty && !shown.is_empty() {
            if resp.focused {
                let xs: Vec<f64> = (0..count).map(|i| i as f64).collect();
                hot = pick_with_keys(ui, &resp, &mut s.cursor, &xs, look.sideways);
            }
            if resp.hovered && let Some(p) = resp.pointer {
                hot = Some(f.along_at(p).round().clamp(0.0, count as f64 - 1.0));
            }
        }
        let tip = hot.map(|x| {
            let i = x as usize;
            let mut rows: Vec<TipRow> = shown
                .iter()
                .filter_map(|k| {
                    let l = s.live.iter().find(|l| l.present && l.index == *k)?;
                    Some(TipRow { mark: Some((Mark::Box, l.color)), name: l.name.clone(), value: base.text(value(*k, i)).into() })
                })
                .collect();
            if look.stacked && !look.sideways {
                rows.reverse();
            }
            if let Some(name) = &base.total {
                let (up, down) = sums(i);
                rows.push(TipRow { mark: None, name: name.clone(), value: base.text(up + down).into() });
            }
            Tip { title: base.x_text(x), rows }
        });
        describe_chart(ui, plot, &base, &shown, tip.as_ref());
        let hit = hot.and_then(|x| {
            let i = x as usize;
            let bars = Bars::new(&f, &s.live, look, pile);
            let p = resp.pointer.filter(|_| resp.hovered).unwrap_or(f.point(x, f.zero()));
            let mut best: Option<(ChartHit, f32)> = None;
            bars.each(&f, &s.live, i, 1.0, |l, r, _, _| {
                let d = r.clamp_point(p).distance(p);
                if l.present && best.is_none_or(|b| d < b.1) {
                    best = Some((ChartHit { series: l.index, index: i }, d));
                }
            });
            best.map(|b| b.0)
        });

        // A soft highlight behind the category slides along and stretches on the way.
        let on = ui.animate_bool(id.with("hot"), hot.is_some(), Spring::SMOOTH).clamp(0.0, 1.0);
        let glow = id.with("glow");
        if let Some(x) = hot {
            if on < 0.05 {
                ui.set_animation(glow, x as f32);
            }
            ui.set_state(glow, x);
        }
        let last: f64 = ui.state(glow);
        let glow_at = ui.animate(glow, last as f32, Spring::new(0.26, 0.82));
        let stretch = (ui.velocity(glow) * 0.05).clamp(-0.8, 0.8);
        let aim = hot.filter(|_| base.tooltip).map(|x| {
            let (up, down) = if look.stacked { sums(x as usize) } else { extent(shown.iter().map(|k| value(*k, x as usize)).chain([0.0])) };
            let (a, b) = (f.point(x, up.max(down)), f.point(x, up.min(down)));
            if look.sideways {
                // Keep clear of the value that may stand behind the bar.
                Aim::Beside(rect(a.x, a.y - f.unit() * 0.4, (room.right - 10.0 * look.k).max(0.0), f.unit() * 0.8))
            } else {
                Aim::Beside(rect(a.x - f.unit() * 0.5, a.y, f.unit(), b.y - a.y))
            }
        });

        // --- Drawing ---
        if moving {
            ui.request_repaint();
        }
        let t = ui.theme();
        let row = LabelRow::new(ui, &base, &ink, labelled, look.sideways, f.unit());
        let empty_alpha = ui.animate_bool(id.with("empty"), empty, Spring::SMOOTH).clamp(0.0, 1.0);
        let (live, ticks) = (s.live.clone(), s.value.ticks.clone());
        let (hover, focus, ring) = (t.fill, t.focus, resp.focus_visible);
        let (grid, axes, message) = (base.grid, base.axes, ui.tr(&base.empty));
        let paint = move |p: &mut Painter, r: Rect| {
            let f = layout.frame(r);
            if f.plot.is_empty() {
                return;
            }
            if on > 0.0 {
                let c = f.along(glow_at as f64 + stretch as f64 * 0.5);
                let w = f.unit() * (1.0 + stretch.abs());
                let b = if look.sideways { rect(r.x, c - w * 0.5, r.w, w) } else { rect(c - w * 0.5, f.plot.y - 4.0 * look.k, w, f.plot.h + 8.0 * look.k) };
                p.rect(b, 8.0 * look.k, hover.fade(on));
            }
            axis::draw_values(p, &f, &ticks, &ink, grid, axes);
            if look.sideways {
                let end = f.plot.x - under - 10.0 * look.k;
                for (y, text, _) in row.place(&f, &live) {
                    let l = p.layout_text(&TextSpec::new(text, ink.font.clone()).ellipsis(), Some((end - r.x).max(1.0)));
                    p.text(&l, vec2(end - l.size.x, y - l.size.y * 0.5), ink.quiet);
                }
            } else {
                let mut below = f.clone();
                below.plot.h += under;
                axis::draw_below(p, &below, row.place(&f, &live), &ink, r);
            }
            draw_empty(p, f.plot, &message, &ink, empty_alpha);

            let bars = Bars::new(&f, &live, look, pile);
            // With several categories per pixel, draw only as many as can be seen.
            let every = (1.5 * look.k / f.unit().max(1.0e-6)).ceil().max(1.0) as usize;
            let total = live.iter().map(|l| l.track.dots.len()).max().unwrap_or(0);
            for i in (0..total).step_by(every) {
                let i = if every == 1 { i } else { bars.tallest(&live, i, (i + every).min(total)) };
                let rise = if clock >= 1.2 { 1.0 } else { grow(clock, i as f32 * stagger, Spring::new(0.45, 0.72)) };
                bars.each(&f, &live, i, rise, |l, r, end, px| {
                    let near = (1.0 - (glow_at as f64 - px).abs()).clamp(0.0, 1.0) as f32;
                    let a = l.alpha().max(0.0) * (1.0 - 0.45 * on * (1.0 - near));
                    let (c, tip) = (l.color.fade(a), l.color.lighten(0.22).fade(a));
                    let fill = match (look.sideways, end.positive) {
                        (false, true) => Fill::vertical(tip, c),
                        (false, false) => Fill::vertical(c, tip),
                        (true, true) => Fill::horizontal(c, tip),
                        (true, false) => Fill::horizontal(tip, c),
                    };
                    p.rect(r, end.radii(look.sideways), fill);
                });
            }
            let late = ((clock - 0.35) / 0.3).clamp(0.0, 1.0);
            for rule in &rules {
                axis::draw_rule(p, &f, rule.value, &ink, late);
            }
            axis::draw_rule_names(p, &f, r, &rules, &ink, late);
            bars.draw_texts(p, &f, &live, &texts, &ink, late);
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
}

/// How the values at the bars are written.
fn strong(ink: &Ink) -> Ink {
    Ink { font: ink.font.clone().weight(600), ..ink.clone() }
}

/// The outer end of a bar.
struct End {
    positive: bool,
    radius: f32,
    /// Rounding of the end at the zero line.
    foot: f32,
}

impl End {
    fn radii(&self, sideways: bool) -> Radii {
        let (r, b) = (self.radius, self.foot);
        match (sideways, self.positive) {
            (false, true) => Radii::new(r, r, b, b),
            (false, false) => Radii::new(b, b, r, r),
            (true, true) => Radii::new(b, r, r, b),
            (true, false) => Radii::new(r, b, b, r),
        }
    }
}

/// How the bars of one category share its space. While `pile` is between 0 and 1, the
/// bars are on their way from side by side to on top of each other.
struct Bars {
    /// Thickness side by side with full visibility, and the gap between two.
    thick: f32,
    gap: f32,
    /// Thickness on top of each other.
    broad: f32,
    pile: f32,
    look: Look,
}

/// One bar: which series, where, its end, and its position along the axis.
type Bar = (usize, Rect, End, f64);

impl Bars {
    fn new(f: &Frame, live: &[Live], look: Look, pile: f32) -> Self {
        let slot = f.unit();
        let n = live.iter().map(|l| l.vis.at.clamp(0.0, 1.0) as f32).sum::<f32>().max(1.0);
        let (thick, gap) = Self::beside_sizes(slot, n, look);
        Bars { thick, gap, broad: Self::share(slot, look.k).clamp(0.6, look.thick), pile: pile.clamp(0.0, 1.0), look }
    }

    /// What the bars of a category take of its space.
    fn share(slot: f32, k: f32) -> f32 {
        slot * if slot > 6.0 * k { 0.68 } else { 0.86 }
    }
    /// Thickness of `n` bars side by side, and the gap between two.
    fn beside_sizes(slot: f32, n: f32, look: Look) -> (f32, f32) {
        let gap = if slot / n > 8.0 * look.k { 3.0 * look.k } else { 0.0 };
        (((Self::share(slot, look.k) - gap * (n - 1.0)) / n).clamp(0.6, look.thick), gap)
    }
    /// Room across the bars for the value of each, if `n` stand side by side.
    fn text_room(slot: f32, n: f32, look: Look) -> f32 {
        if n < 2.0 {
            return slot - 4.0 * look.k;
        }
        let (thick, gap) = Self::beside_sizes(slot, n, look);
        thick + gap
    }
    fn text_fits(text: Vec2, look: Look, room: f32) -> bool {
        if look.sideways { text.y <= room + 4.0 * look.k } else { text.x <= room }
    }

    /// Visit the bars of category `i`: series, rectangle, end, and position on the axis.
    fn each(&self, f: &Frame, live: &[Live], i: usize, rise: f32, mut draw: impl FnMut(&Live, Rect, End, f64)) {
        if self.pile <= 0.0 {
            return self.beside(f, live, i, rise, |(k, r, end, x)| draw(&live[k], r, end, x));
        }
        if self.pile >= 1.0 {
            return self.stacked(f, live, i, rise, |(k, r, end, x)| draw(&live[k], r, end, x));
        }
        let mut from: Vec<Bar> = Vec::new();
        self.beside(f, live, i, rise, |b| from.push(b));
        self.stacked(f, live, i, rise, |(k, r, end, x)| {
            let Some((_, old, was, _)) = from.iter().find(|b| b.0 == k) else { return };
            let radius = was.radius + (end.radius - was.radius) * self.pile;
            draw(&live[k], old.lerp(&r, self.pile), End { radius, ..end }, x);
        });
    }

    fn bar(f: &Frame, across: f32, thick: f32, from: f32, to: f32) -> Rect {
        let (a, b) = (from.min(to), from.max(to));
        if f.sideways { rect(a, across, b - a, thick) } else { rect(across, a, thick, b - a) }
    }

    fn stacked(&self, f: &Frame, live: &[Live], i: usize, rise: f32, mut visit: impl FnMut(Bar)) {
        let small = 2.0 * self.look.k;
        let sizes = live.iter().filter_map(|l| l.track.dots.get(i).map(|d| d.py * l.vis.at)).filter(|v| v.is_finite());
        // What lies outside of a piece decides whether its end is round.
        let mut left = sizes.fold((0.0, 0.0), |(u, d), v| if v > 0.0 { (u + v, d) } else { (u, d + v) });
        let (mut up, mut down) = (0.0, 0.0);
        for (k, l) in live.iter().enumerate() {
            let Some(d) = l.track.dots.get(i).filter(|d| d.py.is_finite()) else { continue };
            let v = d.py * l.vis.at * rise as f64;
            let positive = v >= 0.0;
            let (sum, rest) = if positive { (&mut up, &mut left.0) } else { (&mut down, &mut left.1) };
            let (from, to) = (f.value(*sum), f.value(*sum + v));
            *rest -= d.py * l.vis.at;
            *sum += v;
            let outside = (f.value(*rest) - f.value(0.0)).abs();
            let first = (from - f.value(0.0)).abs() < 0.5;
            // Pieces are separated by a gap, taken off the inner end.
            let gap = if first { 0.0 } else { small.min((to - from).abs() * 0.5) };
            let from = from + (to - from).signum() * gap;
            let round = self.look.radius.min(self.broad * 0.5);
            let end = End { positive, radius: (round * (1.0 - outside / (4.0 * self.look.k))).max(small), foot: small };
            if (to - from).abs() > 0.05 {
                visit((k, Self::bar(f, f.along(d.px) - self.broad * 0.5, self.broad, from, to), end, d.px));
            }
        }
    }

    fn beside(&self, f: &Frame, live: &[Live], i: usize, rise: f32, mut visit: impl FnMut(Bar)) {
        let zero = f.zero();
        let share = |l: &Live| l.vis.at.clamp(0.0, 1.0) as f32;
        let total: f32 = live.iter().map(|l| (self.thick + self.gap) * share(l)).sum::<f32>() - self.gap;
        let mut at = -total * 0.5;
        for (k, l) in live.iter().enumerate() {
            let w = self.thick * share(l);
            if let Some(d) = l.track.dots.get(i).filter(|d| d.py.is_finite() && w > 0.05) {
                let to = f.value(zero + (d.py - zero) * rise as f64);
                let from = f.value(zero);
                if (to - from).abs() > 0.05 {
                    let end = End { positive: d.py >= zero, radius: self.look.radius.min(w * 0.5), foot: 1.5 * self.look.k };
                    visit((k, Self::bar(f, f.along(d.px) + at, w, from, to), end, d.px));
                }
            }
            at += (self.thick + self.gap) * share(l);
        }
    }

    /// Of a range of categories, the one with the largest value.
    fn tallest(&self, live: &[Live], from: usize, to: usize) -> usize {
        let size = |i: &usize| live.iter().filter_map(|l| l.track.dots.get(*i)).map(|d| d.py.abs()).filter(|v| v.is_finite()).fold(0.0, f64::max);
        (from..to).max_by(|a, b| size(a).total_cmp(&size(b))).unwrap_or(from)
    }

    fn draw_texts(&self, p: &mut Painter, f: &Frame, live: &[Live], texts: &[Vec<Arc<str>>], ink: &Ink, alpha: f32) {
        if texts.is_empty() || alpha <= 0.0 {
            return;
        }
        let (ink, k) = (strong(ink), self.look.k);
        let mut put = |text: &Arc<str>, r: Rect, positive: bool, room: f32, a: f32| {
            let l = p.layout_text(&TextSpec::new(text.clone(), ink.font.clone()), None);
            let c = r.center();
            let pos = match (f.sideways, positive) {
                (false, true) => vec2(c.x - l.size.x * 0.5, r.y - l.size.y - 3.0 * k),
                (false, false) => vec2(c.x - l.size.x * 0.5, r.bottom() + 3.0 * k),
                (true, true) => vec2(r.right() + 6.0 * k, c.y - l.size.y * 0.5),
                (true, false) => vec2(r.x - 6.0 * k - l.size.x, c.y - l.size.y * 0.5),
            };
            if Self::text_fits(l.size, self.look, room) {
                p.text(&l, pos, ink.text.fade(alpha * a));
            }
        };
        for i in 0..texts.iter().map(Vec::len).max().unwrap_or(0) {
            if self.look.stacked {
                let mut all: Option<Rect> = None;
                self.each(f, live, i, 1.0, |_, r, _, _| all = Some(all.map_or(r, |a| a.union(&r))));
                if let (Some(r), Some(t)) = (all, texts.first().and_then(|t| t.get(i))) {
                    put(t, r, true, f.unit() - 4.0 * k, 1.0);
                }
            } else {
                self.each(f, live, i, 1.0, |l, r, end, _| {
                    if let Some(t) = texts.get(l.index).and_then(|t| t.get(i)).filter(|_| l.present) {
                        let alone = live.iter().filter(|l| l.vis.at > 0.5).count() < 2;
                        let room = if alone { f.unit() - 4.0 * k } else { self.thick + self.gap };
                        put(t, r, end.positive, room, l.alpha());
                    }
                });
            }
        }
    }
}
