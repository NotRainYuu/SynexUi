//! Axes: round numbers, the mapping from values to pixels, grid lines and labels.

use super::text_width;
use super::track::{Glide, Step};
use crate::color::{Color, Fill};
use crate::geom::{Rect, Vec2, rect, vec2};
use crate::paint::Painter;
use crate::text::{TextSpec, TextStyle};
use crate::ui::Ui;
use crate::widgets::list::row_scale;
use std::sync::Arc;

/// A number the way people write it: `1,234.5`. At most two decimals from 1 up and
/// three significant digits below.
pub fn chart_number(v: f64) -> String {
    if !v.is_finite() {
        return "–".into();
    }
    let a = v.abs();
    if a >= 1.0e15 || (a > 0.0 && a < 1.0e-6) {
        return format!("{v:.2e}");
    }
    let decimals = if a >= 1.0 || a == 0.0 { 2 } else { 3 + (-a.log10()).floor() as usize };
    let s = format!("{v:.decimals$}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    let (sign, s) = s.strip_prefix('-').map_or(("", s), |s| ("−", s));
    let (int, frac) = s.split_once('.').map_or((s, ""), |(i, f)| (i, f));
    let mut out = String::from(if int == "0" && frac.is_empty() { "" } else { sign });
    for (i, c) in int.chars().enumerate() {
        if i > 0 && (int.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    if !frac.is_empty() {
        out.push('.');
        out.push_str(frac);
    }
    out
}

/// A short number for axes: `12K`, `3.4M`. Below ten thousand it is written in full.
pub fn chart_number_compact(v: f64) -> String {
    let a = v.abs();
    for (unit, name) in [(1.0e12, "T"), (1.0e9, "B"), (1.0e6, "M"), (1.0e3, "K")] {
        if a >= unit && a >= 1.0e4 {
            return chart_number((v / unit * 100.0).round() / 100.0) + name;
        }
    }
    chart_number(v)
}

/// The closest round step: 1, 2, 2.5 or 5 times a power of ten.
fn round_step(v: f64) -> f64 {
    let p = 10f64.powf(v.log10().floor());
    let m = v / p;
    p * if m <= 1.0 { 1.0 } else if m <= 2.0 { 2.0 } else if m <= 2.5 { 2.5 } else if m <= 5.0 { 5.0 } else { 10.0 }
}

/// About `count` round steps that cover `lo..=hi`: the step, and the range widened to
/// whole steps.
pub(super) fn nice(lo: f64, hi: f64, count: usize) -> (f64, f64, f64) {
    let (lo, hi) = if lo <= hi { (lo, hi) } else { (hi, lo) };
    let (lo, hi) = match (lo.is_finite() && hi.is_finite(), hi - lo > hi.abs().max(lo.abs()) * 1.0e-9) {
        (false, _) => (0.0, 1.0),
        (true, true) => (lo, hi),
        // One value only: show it together with zero.
        (true, false) if lo > 0.0 => (0.0, hi),
        (true, false) if lo < 0.0 => (lo, 0.0),
        _ => (0.0, 1.0),
    };
    let step = round_step((hi - lo) / count.max(1) as f64);
    if !(step > 0.0 && step.is_finite()) {
        return (0.0, 1.0, 1.0);
    }
    // A little tolerance, so that 0.3 / 0.1 does not become another step.
    (times((lo / step + 1.0e-6).floor(), step), times((hi / step - 1.0e-6).ceil(), step), step)
}

/// `n * step` without the noise in the last digits that fractions such as 0.1 bring.
fn times(n: f64, step: f64) -> f64 {
    if step < 1.0 && step > 1.0e-9 { n / (1.0 / step).round() } else { n * step }
}

/// Multiples of `step` within a range, at most a hundred.
pub(super) fn ticks(lo: f64, hi: f64, step: f64) -> Vec<f64> {
    if !(step > 0.0 && lo.is_finite() && hi.is_finite()) {
        return Vec::new();
    }
    let first = (lo / step - 1.0e-6).ceil();
    let n = ((hi / step + 1.0e-6).floor() - first).clamp(-1.0, 100.0) as i64;
    (0..=n).map(|i| times(first + i as f64, step)).map(|v| if v.abs() < step * 1.0e-6 { 0.0 } else { v }).collect()
}

/// A tick with its label, fading in or out.
#[derive(Clone, Debug)]
pub(super) struct Tick {
    pub at: f64,
    pub label: Arc<str>,
    pub alpha: f32,
}

/// The range an axis shows. It glides to new limits; ticks come and go softly.
#[derive(Clone, Debug, Default)]
pub(super) struct Axis {
    lo: Glide,
    hi: Glide,
    pub ticks: Vec<Tick>,
    ready: bool,
}

impl Axis {
    /// Head for a new range. Returns whether anything still moves.
    pub fn go(&mut self, step: &Step, dt: f32, lo: f64, hi: f64, at: &[f64], label: &dyn Fn(f64) -> String) -> bool {
        let k = if self.ready && !step.is_jump() { 1.0 - (-dt / 0.07).exp() } else { 1.0 };
        if !self.ready {
            (self.lo, self.hi) = (Glide::at(lo), Glide::at(hi));
            self.ready = true;
        }
        let eps = (hi - lo).abs() * 2.0e-4;
        let mut moving = self.lo.go(step, lo, eps) | self.hi.go(step, hi, eps);
        let tiny = (hi - lo).abs() * 1.0e-6;
        for t in &mut self.ticks {
            let on = at.iter().any(|a| (a - t.at).abs() <= tiny);
            let to = if on { 1.0 } else { 0.0 };
            t.alpha += (to - t.alpha) * k;
            if (to - t.alpha).abs() < 0.02 {
                t.alpha = to;
            } else {
                moving = true;
            }
            if on {
                // The format may have changed.
                let s = label(t.at);
                if *t.label != *s {
                    t.label = s.into();
                }
            }
        }
        self.ticks.retain(|t| t.alpha > 0.0);
        for a in at {
            if !self.ticks.iter().any(|t| (a - t.at).abs() <= tiny) {
                self.ticks.push(Tick { at: *a, label: label(*a).into(), alpha: k.max(0.01) });
                moving |= k < 1.0;
            }
        }
        moving
    }
    pub fn range(&self) -> (f64, f64) {
        (self.lo.at, self.hi.at)
    }
}

/// Where values are inside a rectangle. "Along" is the axis of the categories, points
/// in time and so on; "value" is the one of the numbers.
#[derive(Clone, Copy, Debug)]
pub(super) struct Frame {
    /// Area of the data.
    pub plot: Rect,
    pub along: (f64, f64),
    pub value: (f64, f64),
    /// Bars that run to the right.
    pub sideways: bool,
}

impl Frame {
    pub fn along(&self, v: f64) -> f32 {
        let t = share(v, self.along);
        if self.sideways { self.plot.y + self.plot.h * t } else { self.plot.x + self.plot.w * t }
    }
    pub fn value(&self, v: f64) -> f32 {
        let t = share(v, self.value);
        if self.sideways { self.plot.x + self.plot.w * t } else { self.plot.bottom() - self.plot.h * t }
    }
    pub fn point(&self, along: f64, value: f64) -> Vec2 {
        let (a, v) = (self.along(along), self.value(value));
        if self.sideways { vec2(v, a) } else { vec2(a, v) }
    }
    /// The position along the axis below a pixel.
    pub fn along_at(&self, p: Vec2) -> f64 {
        let t = if self.sideways { (p.y - self.plot.y) / self.plot.h.max(1.0) } else { (p.x - self.plot.x) / self.plot.w.max(1.0) };
        self.along.0 + (self.along.1 - self.along.0) * t as f64
    }
    /// Pixels per unit along the axis.
    pub fn unit(&self) -> f32 {
        let len = if self.sideways { self.plot.h } else { self.plot.w };
        (len as f64 / (self.along.1 - self.along.0).max(1.0e-12)) as f32
    }
    /// The line where values are zero, or the end of the axis closest to it.
    pub fn zero(&self) -> f64 {
        0f64.clamp(self.value.0.min(self.value.1), self.value.1.max(self.value.0))
    }
}

/// Where a value lies in a range. What is far outside stays close enough to draw lines
/// to it without trouble.
fn share(v: f64, (lo, hi): (f64, f64)) -> f32 {
    // Halves, because the whole distance may be too large for a number.
    let d = hi * 0.5 - lo * 0.5;
    if d.abs() > 0.0 { ((v * 0.5 - lo * 0.5) / d).clamp(-40.0, 41.0) as f32 } else { 0.5 }
}

/// Colours, text style and scale shared by everything around the data.
#[derive(Clone)]
pub(super) struct Ink {
    pub text: Color,
    pub quiet: Color,
    pub line: Color,
    pub font: TextStyle,
    /// How large everything is compared to the design. Only hairlines stay as they are.
    pub k: f32,
}

impl Ink {
    pub fn new(ui: &Ui) -> Self {
        let (t, k) = (ui.theme(), row_scale(ui));
        Ink { text: t.text, quiet: t.text_secondary, line: t.separator, font: TextStyle { size: 11.0 * k, ..t.caption.clone() }, k }
    }
}

/// Lines across the plot at the ticks of the value axis, and their labels.
pub(super) fn draw_values(p: &mut Painter, f: &Frame, ticks: &[Tick], ink: &Ink, grid: bool, labels: bool) {
    let (px, k) = (1.0 / p.scale_factor(), ink.k);
    let snap = |v: f32| (v / px).round() * px;
    let len = if f.sideways { f.plot.w } else { f.plot.h };
    // Numbers side by side may touch. Then zero stays, and those far from it are left out.
    let mut order: Vec<&Tick> = ticks.iter().collect();
    if f.sideways {
        order.sort_by(|a, b| b.alpha.total_cmp(&a.alpha).then(a.at.abs().total_cmp(&b.at.abs())));
    }
    let mut taken: Vec<(f32, f32)> = Vec::new();
    for t in order {
        let at = f.value(t.at);
        let from_start = if f.sideways { at - f.plot.x } else { f.plot.bottom() - at };
        if from_start < -1.0 || from_start > len + 1.0 {
            continue;
        }
        // The zero line carries the data, so it is a little stronger.
        let c = ink.line.fade(t.alpha * if t.at == 0.0 { 1.9 } else { 0.85 });
        if grid {
            let at = snap(at);
            let r = if f.sideways { rect(at, f.plot.y, px, f.plot.h) } else { rect(f.plot.x, at, f.plot.w, px) };
            p.rect(r, 0.0, c);
        }
        if labels {
            let l = p.layout_text(&TextSpec::new(t.label.clone(), ink.font.clone()), None);
            let pos = if f.sideways {
                vec2(at - l.size.x * 0.5, f.plot.bottom() + 6.0 * k)
            } else {
                vec2(f.plot.x - 8.0 * k - l.size.x, at - l.size.y * 0.5)
            };
            if f.sideways {
                if taken.iter().any(|(a, b)| pos.x < b + 6.0 * k && pos.x + l.size.x > a - 6.0 * k) {
                    continue;
                }
                taken.push((pos.x, pos.x + l.size.x));
            }
            p.text(&l, pos, ink.quiet.fade(t.alpha));
        }
    }
}

/// Labels below the plot, each at its x. Those that would touch are left out.
pub(super) fn draw_below(p: &mut Painter, f: &Frame, labels: impl Iterator<Item = (f32, Arc<str>, f32)>, ink: &Ink, bounds: Rect) {
    // How far outside of the plot a label fades.
    let out = 4.0 * ink.k;
    for (x, text, alpha) in labels {
        if x < f.plot.x - out || x > f.plot.right() + out {
            continue;
        }
        let l = p.layout_text(&TextSpec::new(text, ink.font.clone()).ellipsis(), Some(bounds.w));
        let left = (x - l.size.x * 0.5).min(bounds.right() - l.size.x).max(bounds.x);
        // Fade where sliding data enters and leaves.
        let edge = ((x - f.plot.x + out).min(f.plot.right() + out - x) / out).clamp(0.0, 1.0);
        p.text(&l, vec2(left, f.plot.bottom() + 6.0 * ink.k), ink.quiet.fade(alpha * edge));
    }
}

/// A small label centred below a point, moved inside of `bounds` if necessary.
pub(super) fn draw_label(p: &mut Painter, text: &Arc<str>, top: Vec2, ink: &Ink, bounds: Rect) {
    let l = p.layout_text(&TextSpec::new(text.clone(), ink.font.clone()), None);
    let x = (top.x - l.size.x * 0.5).min(bounds.right() - l.size.x).max(bounds.x);
    p.text(&l, vec2(x, top.y), ink.quiet);
}

/// Show every how many-th label so that they keep their distance. Both lengths as at scale 1.
pub(super) fn label_stride(width: f32, slot: f32) -> usize {
    let need = ((width + 14.0) / slot.max(0.001)).ceil().clamp(1.0, 1.0e9) as usize;
    [1, 2, 3, 4, 5, 6, 7, 10, 12, 14, 20, 24, 28, 30, 50, 60].into_iter().find(|s| *s >= need).unwrap_or_else(|| round_step(need as f64).ceil() as usize)
}

/// Width of the widest of many labels. Only those that look widest are measured.
pub(super) fn widest(ui: &mut Ui, labels: &[Arc<str>], ink: &Ink) -> Option<f32> {
    let guess = |s: &str| {
        let each = |c: char| match c {
            'i' | 'j' | 'l' | 't' | 'f' | 'r' | 'I' | ' ' | '.' | ',' | ':' | ';' | '\'' | '|' | '-' => 3,
            '1' => 4,
            'm' | 'w' | 'M' | 'W' | '@' | '%' => 9,
            c if c as u32 > 0x2E7F => 12,
            c if c.is_uppercase() => 7,
            _ => 6,
        };
        s.chars().take(64).map(each).sum::<u32>()
    };
    let mut best: Vec<(u32, &Arc<str>)> = Vec::new();
    for l in labels {
        let g = guess(l);
        if best.len() < 8 || g > best[7].0 {
            let at = best.partition_point(|b| b.0 >= g);
            best.insert(at, (g, l));
            best.truncate(8);
        }
    }
    best.into_iter().map(|(_, l)| text_width(ui, l.clone(), ink)).reduce(f32::max)
}

/// A dashed line across the plot at a value, if that lies inside.
pub(super) fn draw_rule(p: &mut Painter, f: &Frame, value: f64, ink: &Ink, alpha: f32) {
    let at = f.value(value);
    let (lo, hi) = if f.sideways { (f.plot.x, f.plot.right()) } else { (f.plot.y, f.plot.bottom()) };
    if at < lo - 0.5 || at > hi + 0.5 {
        return;
    }
    let (c, half) = (ink.quiet.fade(alpha), 0.75 * ink.k);
    let (from, len) = if f.sideways { (f.plot.y, f.plot.h) } else { (f.plot.x, f.plot.w) };
    let mut s = 0.0;
    while s < len {
        let d = (len - s).min(6.0 * ink.k);
        let r = if f.sideways { rect(at - half, from + s, half * 2.0, d) } else { rect(from + s, at - half, d, half * 2.0) };
        p.rect(r, half, c);
        s += 10.0 * ink.k;
    }
}

/// A line at a fixed value with its name.
#[derive(Clone)]
pub(super) struct Rule {
    pub value: f64,
    pub name: Arc<str>,
    /// From 0 to 1, for names that come and go.
    pub shown: f32,
}

/// Between the end of a line and its name.
const RULE_GAP: f32 = 4.0;
/// What the pill adds to the size of a name.
const RULE_PAD: Vec2 = vec2(12.0, 3.0);
/// Between two names.
const NAME_GAP: f32 = 2.0;
/// Names are not shortened to less than this; there would be nothing left to read.
const SHORT_NAME: f32 = 36.0;

/// The most that names beside the plot take from a chart of this width.
fn beside(width: f32) -> f32 {
    (width * 0.3).ceil()
}

/// Room between the plot and the edge of the chart for one name: beside the plot, or above it
/// when the bars run sideways.
pub(super) fn name_room(ui: &mut Ui, name: &Arc<str>, ink: &Ink, sideways: bool, width: f32) -> f32 {
    let size = ui.layout_text(&TextSpec::new(name.clone(), ink.font.clone()), None).size + RULE_PAD * ink.k;
    let most = if sideways { width } else { beside(width) };
    if name.is_empty() || size.x.min(SHORT_NAME * ink.k) > most {
        return 0.0;
    }
    RULE_GAP * ink.k + if sideways { size.y } else { size.x.min(most) }.ceil()
}

/// The names of [`draw_rule`] lines, at their ends and beside the plot, where they hide no data.
/// `r` is the whole chart. Names of lines that lie close together make room for each other. If
/// there are more than fit, the first ones stay.
pub(super) fn draw_rule_names(p: &mut Painter, f: &Frame, r: Rect, rules: &[Rule], ink: &Ink, alpha: f32) {
    let (before, pad, apart, short) = (RULE_GAP * ink.k, RULE_PAD * ink.k, NAME_GAP * ink.k, SHORT_NAME * ink.k);
    // Names above the plot share the width; those beside it lie below each other, and stay clear
    // of the labels below the plot.
    let (lo, hi) = if f.sideways { (r.x, r.right()) } else { (r.y, r.bottom().min(f.plot.bottom() + 9.0 * ink.k)) };
    let mut names = Vec::new();
    let mut free = hi - lo + apart;
    for rule in rules.iter().filter(|r| r.shown > 0.0 && !r.name.is_empty()) {
        let l = p.layout_text(&TextSpec::new(rule.name.clone(), ink.font.clone()), None);
        let size = l.size + pad;
        let need = apart + if f.sideways { size.x.min(short) } else { size.y };
        if need > free || (!f.sideways && size.x.min(short) > beside(r.w)) {
            continue;
        }
        free -= need;
        names.push((rule, l));
    }
    let most = if f.sideways { fair_share(names.iter().map(|n| n.1.size.x + pad.x + apart), hi - lo + apart) - apart } else { beside(r.w) };
    for (rule, l) in &mut names {
        if l.size.x + pad.x > most {
            *l = p.layout_text(&TextSpec::new(rule.name.clone(), ink.font.clone()).ellipsis(), Some(most - pad.x));
        }
    }
    names.sort_by(|a, b| f.value(a.0.value).total_cmp(&f.value(b.0.value)));
    let wants: Vec<Want> = names
        .iter()
        .map(|(rule, l)| {
            let size = l.size + pad;
            let (at, size) = (f.value(rule.value), if f.sideways { size.x } else { size.y });
            let at = if f.sideways { at.clamp(f.plot.x, f.plot.right()) } else { at.clamp(f.plot.y, f.plot.bottom()) };
            Want { at, size: size + apart, weight: rule.shown }
        })
        .collect();
    for ((rule, l), at) in names.iter().zip(spread(&wants, lo - apart * 0.5, hi + apart * 0.5)) {
        let size = l.size + pad;
        let min = if f.sideways {
            vec2(at - size.x * 0.5, (f.plot.y - before - size.y).max(r.y))
        } else {
            vec2((f.plot.right() + before).min(r.right() - size.x).max(r.x), at - size.y * 0.5)
        };
        let b = Rect::from_min_size(min, size);
        let alpha = alpha * rule.shown;
        // A pill in the colour of the text keeps the name readable on top of the data.
        p.rect(b, size.y * 0.5, ink.text.fade(0.92 * alpha));
        p.text(l, b.center() - l.size * 0.5, if ink.text.luminance() > 0.5 { Color::black(0.82 * alpha) } else { Color::white(0.96 * alpha) });
    }
}

/// The most that each may take so that all of them fit into `room`. Small ones leave the rest to the others.
fn fair_share(sizes: impl Iterator<Item = f32>, mut room: f32) -> f32 {
    let mut sizes: Vec<f32> = sizes.collect();
    sizes.sort_by(f32::total_cmp);
    for (i, s) in sizes.iter().enumerate() {
        let share = room / (sizes.len() - i) as f32;
        if *s > share {
            return share;
        }
        room -= s;
    }
    f32::INFINITY
}

/// Something that wants its middle at a place.
struct Want {
    at: f32,
    size: f32,
    /// Something without weight neither takes room nor moves the others.
    weight: f32,
}

/// Place things in a row between `lo` and `hi`, in this order and without touching: each as
/// close as it gets to where it wants to be. Returns their middles.
fn spread(wants: &[Want], lo: f32, hi: f32) -> Vec<f32> {
    // Those that would touch form a group around the middle of what they want. A group is where
    // it begins if nothing was before it, times its weight, the weight, and how many they are.
    let mut groups: Vec<(f32, f32, usize)> = Vec::new();
    let mut before = 0.0;
    for w in wants {
        let (size, weight) = (w.size * w.weight, w.weight.max(1.0e-3));
        let mut g = ((w.at - size * 0.5 - before) * weight, weight, 1);
        before += size;
        while let Some(last) = groups.pop_if(|last| last.0 / last.1 > g.0 / g.1) {
            g = (g.0 + last.0, g.1 + last.1, g.2 + last.2);
        }
        groups.push(g);
    }
    let end = (hi - before).max(lo);
    let starts = groups.iter().flat_map(|g| std::iter::repeat_n((g.0 / g.1).min(end).max(lo), g.2));
    let mut before = 0.0;
    wants
        .iter()
        .zip(starts)
        .map(|(w, start)| {
            let size = w.size * w.weight;
            before += size;
            start + before - size * 0.5
        })
        .collect()
}

/// A hairline that fades out at both ends.
pub(super) fn draw_crosshair(p: &mut Painter, f: &Frame, x: f32, color: Color) {
    let r = rect(x - 0.5, f.plot.y, 1.0, f.plot.h);
    let clear = color.with_alpha(0.0);
    p.rect(rect(r.x, r.y, r.w, r.h * 0.5), 0.0, Fill::vertical(clear, color));
    p.rect(rect(r.x, r.y + r.h * 0.5, r.w, r.h * 0.5), 0.0, Fill::vertical(color, color.fade(0.55)));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_read_well() {
        for (v, s) in [
            (0.0, "0"),
            (-0.0, "0"),
            (1234567.0, "1,234,567"),
            (-1234.5, "−1,234.5"),
            (0.1 + 0.2, "0.3"),
            (0.001234, "0.00123"),
            (99.999, "100"),
            (100.0, "100"),
            (f64::NAN, "–"),
            (f64::INFINITY, "–"),
        ] {
            assert_eq!(chart_number(v), s, "{v}");
        }
        for (v, s) in [(9999.0, "9,999"), (12_000.0, "12K"), (3_400_000.0, "3.4M"), (-2.5e9, "−2.5B"), (0.5, "0.5")] {
            assert_eq!(chart_number_compact(v), s, "{v}");
        }
        assert!(!chart_number(f64::MAX).is_empty() && !chart_number(f64::MIN_POSITIVE).is_empty());
    }

    #[test]
    fn ticks_are_round_and_cover_the_data() {
        assert_eq!(nice(0.0, 97.0, 5), (0.0, 100.0, 20.0));
        assert_eq!(nice(-13.0, 42.0, 5), (-20.0, 60.0, 20.0));
        assert_eq!(nice(0.0, 0.3, 3), (0.0, 0.3, 0.1));
        assert_eq!(ticks(0.0, 100.0, 25.0), [0.0, 25.0, 50.0, 75.0, 100.0]);
        for (lo, hi) in [(5.0, 5.0), (0.0, 0.0), (-3.0, -3.0), (9.0, 2.0), (f64::NAN, 1.0), (f64::MIN, f64::MAX), (1e-300, 2e-300), (1e15, 1e15 + 1.0)] {
            let (a, b, s) = nice(lo, hi, 5);
            assert!(a < b && s > 0.0, "{lo} {hi}: {a} {b} {s}");
            assert!(ticks(a, b, s).len() <= 101);
        }
        assert!(ticks(0.0, f64::INFINITY, 1.0).is_empty());
    }

    #[test]
    fn things_in_a_row_make_room_for_each_other() {
        let row = |at: &[f32]| spread(&at.iter().map(|at| Want { at: *at, size: 10.0, weight: 1.0 }).collect::<Vec<_>>(), 0.0, 100.0);
        assert_eq!(row(&[20.0, 60.0]), [20.0, 60.0]);
        assert_eq!(row(&[50.0, 54.0]), [47.0, 57.0]);
        assert_eq!(row(&[50.0, 50.0, 50.0]), [40.0, 50.0, 60.0]);
        assert_eq!(row(&[50.0, 54.0, 63.0]), [45.666668, 55.666668, 65.66667]);
        assert_eq!(row(&[-3.0, 0.0, 99.0]), [5.0, 15.0, 95.0]);
        assert!(row(&[]).is_empty());
        // One that is hardly there does not push the others away.
        let wants = [(50.0, 1.0), (52.0, 0.0), (80.0, 1.0)].map(|(at, weight)| Want { at, size: 10.0, weight });
        assert!((spread(&wants, 0.0, 100.0)[0] - 50.0).abs() < 0.01);
        // Small ones keep their size.
        assert_eq!(fair_share([10.0, 50.0, 70.0].into_iter(), 90.0), 40.0);
        assert_eq!(fair_share([10.0, 50.0].into_iter(), 60.0), f32::INFINITY);
    }

    #[test]
    fn labels_keep_their_distance() {
        assert_eq!(label_stride(20.0, 50.0), 1);
        assert_eq!(label_stride(40.0, 20.0), 3);
        assert_eq!(label_stride(40.0, 0.05), 2000);
        assert!(label_stride(40.0, 0.0) > 1000);
    }
}
