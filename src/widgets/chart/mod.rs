//! Charts.
//!
//! All of them share one look and one behaviour: they draw themselves in when they
//! are first seen, values glide to new data, a glass tooltip follows the pointer or
//! the arrow keys, and the legend shows and hides series.
//!
//! ```no_run
//! # use synex_ui::prelude::*;
//! # fn demo(ui: &mut Ui) {
//! LineChart::new()
//!     .labels(["Mon", "Tue", "Wed", "Thu"])
//!     .series(ChartSeries::new("Visits", [820.0, 932.0, 901.0, 1290.0]))
//!     .series(ChartSeries::new("Orders", [120.0, 182.0, 191.0, 234.0]))
//!     .show(ui);
//! # }
//! ```

mod axis;
mod bar;
mod candle;
pub(super) mod draw;
mod gauge;
mod heatmap;
mod hud;
mod line;
mod palette;
mod pie;
mod radar;
mod sparkline;
mod track;

pub use axis::{chart_number, chart_number_compact};
pub use bar::BarChart;
pub use candle::{CandleChart, ChartCandle};
pub use gauge::Gauge;
pub use heatmap::Heatmap;
pub use line::{AreaChart, LineChart};
pub use palette::ChartPalette;
pub use pie::DonutChart;
pub use radar::RadarChart;
pub use sparkline::Sparkline;

use crate::anim::Spring;
use crate::color::Color;
use crate::geom::{Edges, Rect, Vec2, rect};
use crate::id::Id;
use crate::input::{Key, Modifiers};
use crate::paint::Painter;
use crate::style::{Align, Style};
use crate::text::{TextLayout, TextSpec};
use crate::ui::{Node, Response, Role, Semantics, Trim, Ui};
use crate::widgets::list::row_scale;
use axis::{Axis, Frame, Ink, Rule};
use hud::{LegendItem, Tip};
use std::collections::HashSet;
use std::rc::Rc;
use std::sync::Arc;
use track::{Glide, Step, Track};

/// One line, area or set of bars: a name and its values.
///
/// `NaN` stands for a missing value: it leaves a gap in a line or bar chart, and counts as 0 in
/// an [`AreaChart`] or a [`RadarChart`].
#[derive(Clone, Debug)]
pub struct ChartSeries {
    name: Arc<str>,
    xs: Option<Vec<f64>>,
    ys: Vec<f64>,
    color: Option<Color>,
    dashed: bool,
}

impl ChartSeries {
    /// Values at equal distances, one per label of the chart.
    pub fn new<V: Into<f64>>(name: impl Into<Arc<str>>, values: impl IntoIterator<Item = V>) -> Self {
        let ys = values.into_iter().map(|v| clean(v.into())).collect();
        ChartSeries { name: name.into(), xs: None, ys, color: None, dashed: false }
    }
    /// Points anywhere along a numeric axis. They are sorted by x; points without a
    /// finite x are dropped. For [`LineChart`].
    pub fn xy(name: impl Into<Arc<str>>, points: impl IntoIterator<Item = (f64, f64)>) -> Self {
        let mut p: Vec<(f64, f64)> = points.into_iter().filter(|p| p.0.is_finite()).collect();
        if !p.windows(2).all(|w| w[0].0 <= w[1].0) {
            p.sort_by(|a, b| a.0.total_cmp(&b.0));
        }
        let (xs, ys) = p.into_iter().map(|(x, y)| (x, clean(y))).unzip();
        ChartSeries { name: name.into(), xs: Some(xs), ys, color: None, dashed: false }
    }
    /// Use this colour instead of the next one of the palette.
    pub fn color(mut self, c: Color) -> Self {
        self.color = Some(c);
        self
    }
    /// Draw a dashed line, for forecasts and comparisons.
    pub fn dashed(mut self) -> Self {
        self.dashed = true;
        self
    }
    /// What the legend and the tooltip call it.
    pub fn name(&self) -> &str {
        &self.name
    }
    /// The numbers; `NaN` where there is a gap.
    pub fn values(&self) -> &[f64] {
        &self.ys
    }
    /// The value at a position along the axis, and its index.
    fn at(&self, x: f64) -> Option<(usize, f64)> {
        let i = match &self.xs {
            None => (x >= 0.0).then_some(x as usize)?,
            Some(xs) => {
                let i = xs.partition_point(|v| *v < x);
                (xs.get(i) == Some(&x)).then_some(i)?
            }
        };
        self.ys.get(i).map(|y| (i, *y))
    }
}

fn clean(v: f64) -> f64 {
    if v.is_finite() { v } else { f64::NAN }
}

/// Where a chart puts its legend.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ChartLegend {
    /// Above the chart if there is more than one series; beside a donut, or below it where that
    /// leaves more room for the ring.
    #[default]
    Auto,
    /// No legend.
    Hidden,
    /// In a row above the chart.
    Top,
    /// In a row below the chart.
    Bottom,
    /// In a column to the right.
    Right,
}

/// One value of a chart.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChartHit {
    /// Position in the list of series.
    pub series: usize,
    /// Position in the values of that series.
    pub index: usize,
}

/// What happened to a chart.
#[derive(Clone, Copy, Debug)]
pub struct ChartResponse {
    /// Pointer and keyboard state of the chart as a whole.
    pub response: Response,
    /// The value under the pointer or selected with the arrow keys.
    pub hovered: Option<ChartHit>,
    /// The value that was clicked, or confirmed with Enter.
    pub clicked: Option<ChartHit>,
}

type Format = Rc<dyn Fn(f64) -> String>;

/// The options all charts have in common.
pub(crate) struct ChartBase {
    name: Arc<str>,
    series: Vec<ChartSeries>,
    labels: Vec<Arc<str>>,
    rules: Vec<(f64, Arc<str>)>,
    format: Option<Format>,
    format_axis: Option<Format>,
    format_x: Option<Format>,
    min: Option<f64>,
    max: Option<f64>,
    ticks: Option<usize>,
    legend: ChartLegend,
    tooltip: bool,
    grid: bool,
    axes: bool,
    total: Option<Arc<str>>,
    palette: Option<ChartPalette>,
    empty: Arc<str>,
    id: Option<Id>,
    pub(crate) style: Style,
}

impl ChartBase {
    fn new(name: &str, height: f32) -> Self {
        ChartBase {
            name: name.into(),
            series: Vec::new(),
            labels: Vec::new(),
            rules: Vec::new(),
            format: None,
            format_axis: None,
            format_x: None,
            min: None,
            max: None,
            ticks: None,
            legend: ChartLegend::Auto,
            tooltip: true,
            grid: true,
            axes: true,
            total: None,
            palette: None,
            empty: "No data".into(),
            id: None,
            style: Style::column().gap(8.0).height(height).min_width(0.0).shrink(0.0).designed(),
        }
    }
    fn make_id(&self, ui: &mut Ui, kind: &str) -> Id {
        self.id.unwrap_or_else(|| ui.make_id((kind, &self.name)))
    }
    fn text(&self, v: f64) -> String {
        self.format.as_ref().map_or_else(|| chart_number(v), |f| f(v))
    }
    fn axis_text(&self, v: f64) -> String {
        self.format_axis.as_ref().or(self.format.as_ref()).map_or_else(|| chart_number_compact(v), |f| f(v))
    }
    fn x_text(&self, x: f64) -> Arc<str> {
        match &self.format_x {
            Some(f) => f(x).into(),
            None if self.numeric() => chart_number(x).into(),
            None => self.labels.get(x as usize).cloned().unwrap_or_else(|| "".into()),
        }
    }
    /// Points have their own x instead of a label.
    fn numeric(&self) -> bool {
        self.series.iter().any(|s| s.xs.is_some())
    }
    fn palette(&self, ui: &Ui) -> ChartPalette {
        self.palette.unwrap_or_else(|| ChartPalette::from_theme(&ui.theme()))
    }
    /// Number of categories.
    fn count(&self) -> usize {
        self.series.iter().map(|s| s.ys.len()).max().unwrap_or(0).max(self.labels.len())
    }
}

/// The builder methods every chart has.
macro_rules! chart_builder {
    ($t:ty) => {
        impl crate::style::Styled for $t {
            fn style_mut(&mut self) -> &mut crate::style::Style {
                &mut self.base.style
            }
        }
        impl $t {
            /// What the chart shows, for screen readers.
            pub fn name(mut self, name: impl Into<std::sync::Arc<str>>) -> Self {
                self.base.name = name.into();
                self
            }
            /// How to write values, on the axis and in the tooltip.
            pub fn format(mut self, f: impl Fn(f64) -> String + 'static) -> Self {
                self.base.format = Some(std::rc::Rc::new(f));
                self
            }
            /// Use your own colours.
            pub fn palette(mut self, p: super::ChartPalette) -> Self {
                self.base.palette = Some(p);
                self
            }
            /// Shown in place of the data when there is none.
            pub fn empty_text(mut self, s: impl Into<std::sync::Arc<str>>) -> Self {
                self.base.empty = s.into();
                self
            }
            /// Show a tooltip at the value under the pointer (on by default).
            pub fn tooltip(mut self, on: bool) -> Self {
                self.base.tooltip = on;
                self
            }
            /// A fixed id, for widgets that change their place or share their name.
            pub fn id(mut self, id: crate::id::Id) -> Self {
                self.base.id = Some(id);
                self
            }
        }
    };
    // Charts made of series along labelled positions.
    ($t:ty, series) => {
        chart_builder!($t);
        impl Default for $t {
            fn default() -> Self {
                <$t>::new()
            }
        }
        impl $t {
            /// Add a series.
            pub fn series(mut self, s: super::ChartSeries) -> Self {
                self.base.series.push(s);
                self
            }
            /// Add several series.
            pub fn all_series(mut self, s: impl IntoIterator<Item = super::ChartSeries>) -> Self {
                self.base.series.extend(s);
                self
            }
            /// Names of the positions along the axis. State and motion follow them: when
            /// "Mon" moves one place to the left, its value slides along.
            pub fn labels<L: Into<std::sync::Arc<str>>>(mut self, labels: impl IntoIterator<Item = L>) -> Self {
                self.base.labels = labels.into_iter().map(Into::into).collect();
                self
            }
            /// Where the legend goes.
            pub fn legend(mut self, l: super::ChartLegend) -> Self {
                self.base.legend = l;
                self
            }
        }
    };
    // Charts with a value axis.
    ($t:ty, axes) => {
        chart_builder!($t, series);
        chart_builder!($t, value_axis);
    };
    ($t:ty, value_axis) => {
        impl $t {
            /// How to write values on the axis, if different from [`Self::format`].
            pub fn format_axis(mut self, f: impl Fn(f64) -> String + 'static) -> Self {
                self.base.format_axis = Some(std::rc::Rc::new(f));
                self
            }
            /// Lowest value of the axis. Without it the axis follows the data.
            pub fn min(mut self, v: f64) -> Self {
                self.base.min = Some(v).filter(|v| v.is_finite());
                self
            }
            /// Highest value of the axis.
            pub fn max(mut self, v: f64) -> Self {
                self.base.max = Some(v).filter(|v| v.is_finite());
                self
            }
            /// About how many steps the value axis has.
            pub fn ticks(mut self, n: usize) -> Self {
                self.base.ticks = Some(n.clamp(1, 50));
                self
            }
            /// Show the grid lines (on by default).
            pub fn grid(mut self, on: bool) -> Self {
                self.base.grid = on;
                self
            }
            /// Labels along both axes.
            pub fn axes(mut self, on: bool) -> Self {
                self.base.axes = on;
                self
            }
            /// A dashed line at a value, for a target, a limit or an average. Its name stands at
            /// the end. Where there are more names than fit, the first ones are shown.
            pub fn rule(mut self, value: f64, label: impl Into<std::sync::Arc<str>>) -> Self {
                if value.is_finite() {
                    self.base.rules.push((value, label.into()));
                }
                self
            }
        }
    };
}
use chart_builder;

/// A series as it is drawn right now, which may lag behind the data.
#[derive(Clone)]
struct Live {
    key: u64,
    /// Position in the caller's list; stale once the series is gone.
    index: usize,
    name: Arc<str>,
    color: Color,
    dashed: bool,
    track: Track,
    /// 1 while shown, on its way to 0 when hidden or removed.
    vis: Glide,
    /// 1 normally, less while another series is pointed at in the legend.
    focus: Glide,
    present: bool,
}

impl Live {
    fn alpha(&self) -> f32 {
        (self.vis.at.clamp(0.0, 1.0) * self.focus.at.clamp(0.0, 1.0)) as f32
    }
}

/// What a chart remembers.
#[derive(Clone, Default)]
struct ChartState {
    live: Vec<Live>,
    hidden: HashSet<u64>,
    /// Which colour each series got. They keep it when others come and go.
    slots: Vec<(u64, usize)>,
    value: Axis,
    along: Axis,
    /// Position chosen with the arrow keys.
    cursor: Option<f64>,
    drawn: line::Drawn,
}

impl Trim for ChartState {
    fn trim(&mut self) {
        self.live.clear();
        self.drawn = Default::default();
    }
}

/// Keys that stay with names even if some are used twice.
fn keys<'a>(names: impl Iterator<Item = &'a Arc<str>>) -> Vec<u64> {
    let mut seen: std::collections::HashMap<u64, u32> = Default::default();
    names
        .map(|n| {
            let k = Id::new(n).0;
            let c = seen.entry(k).or_default();
            *c += 1;
            if *c == 1 { k } else { Id::new((n, *c)).0 }
        })
        .collect()
}

impl ChartState {
    /// Take over the caller's series.
    fn sync(&mut self, base: &ChartBase, keys: &[u64], palette: &ChartPalette) {
        let first = self.live.is_empty();
        let mut old = std::mem::take(&mut self.live);
        for (index, (s, key)) in base.series.iter().zip(keys).enumerate() {
            let slot = self.slot(*key, index, keys);
            let mut l = match old.iter().position(|l| l.key == *key) {
                Some(i) => old.remove(i),
                None => {
                    let shown = if first && !self.hidden.contains(key) { 1.0 } else { 0.0 };
                    Live {
                        key: *key,
                        index,
                        name: s.name.clone(),
                        color: Color::WHITE,
                        dashed: false,
                        track: Track::default(),
                        vis: Glide::at(shown),
                        focus: Glide::at(1.0),
                        present: true,
                    }
                }
            };
            (l.index, l.dashed, l.present) = (index, s.dashed, true);
            l.color = s.color.unwrap_or_else(|| palette.color(slot));
            self.live.push(l);
        }
        // Those that were removed fade out.
        self.live.extend(old.into_iter().filter(|l| l.vis.at > 0.0).map(|l| Live { present: false, ..l }));
    }
    fn slot(&mut self, key: u64, index: usize, keys: &[u64]) -> usize {
        let taken = |s: &Self, slot: usize| s.slots.iter().any(|(k, v)| *v == slot && *k != key && keys.contains(k));
        if let Some((_, v)) = self.slots.iter().find(|(k, _)| *k == key).copied() {
            if !taken(self, v) {
                return v;
            }
            self.slots.retain(|(k, _)| *k != key);
        }
        let slot = if taken(self, index) { (0..).find(|i| !taken(self, *i)).unwrap_or(index) } else { index };
        self.slots.push((key, slot));
        slot
    }
    /// Advance fading. Returns whether anything moves.
    fn step_visibility(&mut self, step: &Step, pointed: Option<u64>) -> bool {
        let mut moving = false;
        for l in &mut self.live {
            let shown = l.present && !self.hidden.contains(&l.key);
            moving |= l.vis.go(step, if shown { 1.0 } else { 0.0 }, 2.0e-3);
            moving |= l.focus.go(step, if pointed.is_none_or(|p| p == l.key) { 1.0 } else { 0.22 }, 2.0e-3);
        }
        moving
    }
    fn shown(&self, key: u64) -> bool {
        !self.hidden.contains(&key)
    }
}

fn take_state(ui: &mut Ui, id: Id) -> ChartState {
    ui.uses_heavy::<ChartState>(id);
    ui.with_state(id, std::mem::take)
}
fn put_state(ui: &mut Ui, id: Id, s: ChartState) {
    ui.with_state(id, |old| *old = s);
}

/// Arrange legend and plot. `plot` gets the style of its box.
fn arrange(ui: &mut Ui, id: Id, style: Style, legend: ChartLegend, items: &[LegendItem], hidden: &HashSet<u64>, plot: impl FnOnce(&mut Ui, Style)) {
    let place = match legend {
        ChartLegend::Auto if items.len() > 1 => ChartLegend::Top,
        ChartLegend::Auto => ChartLegend::Hidden,
        l => l,
    };
    let k = row_scale(ui);
    let style = style.scaled(k);
    // The data keeps some height beside a long legend. In a chart that the program has made low it
    // is no more than at scale 1, or it would reach out of it.
    let height = style.t.size.height.into_option().unwrap_or(f32::MAX);
    let body = Style::column().grow(1.0).min_height((40.0 * k).min((height * 0.2).max(40.0)));
    let node = |s: Style| Node::new(id, s);
    ui.add(node(style), |ui| match place {
        ChartLegend::Right => {
            // Room for the whole names, up to half of the chart.
            let names = hud::legend_widths(ui, items).into_iter().fold(0.0, f32::max);
            let half = ui.rect_of(id).map_or(f32::MAX, |r| r.w * 0.5);
            ui.add(Node::new(id.with("sides"), Style::row().grow(1.0).gap(16.0 * k).align(Align::Stretch)), |ui| {
                ui.add(Node::new(id.with("left"), Style::column().grow(1.0)), |ui| plot(ui, body));
                ui.add(Node::new(id.with("right"), Style::column().width(crate::style::Len::Pct(0.3)).min_width(names.min(half)).justify(crate::style::Justify::Center)), |ui| {
                    hud::legend_show(ui, id, items, hidden, true)
                });
            });
        }
        ChartLegend::Bottom => {
            plot(ui, body);
            hud::legend_show(ui, id, items, hidden, false);
        }
        ChartLegend::Top => {
            hud::legend_show(ui, id, items, hidden, false);
            plot(ui, body);
        }
        _ => plot(ui, body),
    });
}

/// Space around the data for labels, and the ranges of both axes.
#[derive(Clone, Copy)]
struct Layout {
    room: Edges,
    along: (f64, f64),
    value: (f64, f64),
    sideways: bool,
}

impl Layout {
    fn frame(&self, r: Rect) -> Frame {
        Frame { plot: r.inset(self.room), along: self.along, value: self.value, sideways: self.sideways }
    }
}

fn text_width(ui: &mut Ui, s: impl Into<Arc<str>>, ink: &Ink) -> f32 {
    ui.layout_text(&TextSpec::new(s, ink.font.clone()), None).size.x
}

/// Follows a value like [`Ui::animate`], with all of its digits.
fn glide(ui: &mut Ui, id: Id, to: f64) -> f64 {
    let left = ui.animate(id, 0.0, Spring::SMOOTH) as f64;
    // Where the way began, and where it goes to.
    let way: Option<(f64, f64)> = ui.state(id);
    let (from, goal) = way.unwrap_or((to, to));
    let now = goal + (from - goal) * left;
    if goal != to || way.is_none() {
        ui.set_state(id, Some((now, to)));
        ui.set_animation(id, if now != to { 1.0 } else { 0.0 });
        ui.request_repaint();
    }
    if goal != to { now } else if left == 0.0 { to } else { now }
}

/// Which state belongs to each line: that of the line with this name in the last frame, or else
/// that of the one in the same place whose name is gone. The flag marks new ones.
fn rule_slots(ui: &mut Ui, id: Id, keys: &[u64]) -> Vec<(usize, bool)> {
    let old: Vec<(u64, usize)> = ui.state(id);
    let kept = |(i, k): (usize, &u64)| old.iter().find(|o| o.0 == *k).or_else(|| old.get(i).filter(|o| !keys.contains(&o.0))).map(|o| o.1);
    let kept: Vec<Option<usize>> = keys.iter().enumerate().map(kept).collect();
    let mut free = (0..).filter(|s| !kept.contains(&Some(*s)));
    let slots: Vec<(usize, bool)> = kept.iter().map(|k| k.map_or_else(|| (free.next().unwrap_or(0), true), |s| (s, false))).collect();
    let now: Vec<(u64, usize)> = keys.iter().copied().zip(slots.iter().map(|s| s.0)).collect();
    if now != old {
        ui.set_state(id, now);
    }
    slots
}

/// The lines at fixed values, and the room for their names beside the plot, or above it when the
/// bars run sideways. `range` is where the axis is heading: what is outside of it needs no room.
/// `r` is the chart in the last frame.
fn rules(ui: &mut Ui, id: Id, base: &ChartBase, ink: &Ink, range: (f64, f64), sideways: bool, r: Rect) -> (Vec<Rule>, f32) {
    let width = if r.w > 0.0 { r.w } else { 300.0 * ink.k };
    let edge = (range.1 - range.0) * 2.0e-3;
    let mut room = 0.0f32;
    let slots = rule_slots(ui, id.with("rules"), &keys(base.rules.iter().map(|r| &r.1)));
    let list = base.rules.iter().zip(slots).map(|((value, name), (slot, new))| {
        let line = id.with(("rule", slot));
        let inside = *value >= range.0 - edge && *value <= range.1 + edge;
        if inside {
            room = room.max(axis::name_room(ui, name, ink, sideways, width));
        }
        // Those of a new chart come with it, others fade in while the plot makes room.
        let from = if r.is_empty() && inside { 1.0 } else { 0.0 };
        if new {
            // Its place may have belonged to another one before.
            ui.set_animation(line, from);
            ui.set_state(line.with("value"), None::<(f64, f64)>);
        }
        let shown = ui.animate_from(line, from, if inside { 1.0 } else { 0.0 }, Spring::SMOOTH).clamp(0.0, 1.0);
        Rule { value: glide(ui, line.with("value"), *value), name: name.clone(), shown }
    });
    let list = list.collect();
    (list, ui.animate(id.with("rule-room"), room, Spring::SMOOTH).max(0.0))
}

/// The range of a value axis and its ticks, from the lowest and highest value. `height` as at scale 1.
fn value_range(base: &ChartBase, (lo, hi): (f64, f64), zero: bool, height: f32) -> (f64, f64, Vec<f64>) {
    let (mut lo, mut hi) = base.rules.iter().fold((lo, hi), |(a, b), r| (a.min(r.0), b.max(r.0)));
    if !(lo.is_finite() && hi.is_finite()) {
        if base.min.is_none() && base.max.is_none() {
            // Made-up numbers beside an empty chart would mislead.
            return (0.0, 1.0, Vec::new());
        }
        (lo, hi) = (0.0, 1.0);
    }
    // Start at zero when the data comes near it anyway.
    if zero || (lo > 0.0 && lo < hi * 0.4) {
        lo = lo.min(0.0);
    }
    if zero || (hi < 0.0 && hi > lo * 0.4) {
        hi = hi.max(0.0);
    }
    let count = base.ticks.unwrap_or(((height / 46.0) as usize).clamp(2, 5));
    let (mut a, mut b, step) = axis::nice(base.min.unwrap_or(lo), base.max.unwrap_or(hi), count);
    if let Some(m) = base.min.filter(|m| *m < b) {
        a = m;
    }
    if let Some(m) = base.max.filter(|m| *m > a) {
        b = m;
    }
    (a, b, axis::ticks(a, b, step))
}

/// Lowest and highest of many values, without gaps.
fn extent(values: impl Iterator<Item = f64>) -> (f64, f64) {
    values.filter(|v| v.is_finite()).fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), v| (a.min(v), b.max(v)))
}

/// Move through positions with the keyboard. `xs` are the positions in order.
fn pick_with_keys(ui: &mut Ui, r: &Response, cursor: &mut Option<f64>, xs: &[f64], sideways: bool) -> Option<f64> {
    if !r.focused || xs.is_empty() {
        *cursor = None;
        return None;
    }
    let last = xs.len() - 1;
    let at = cursor.map(|c| xs.partition_point(|x| *x < c).min(last));
    let (back, on) = if sideways { (Key::Up, Key::Down) } else { (Key::Left, Key::Right) };
    let mut to = at;
    for (key, i) in [
        (back, at.map_or(last, |i| i.saturating_sub(1))),
        (on, at.map_or(0, |i| (i + 1).min(last))),
        (Key::PageUp, at.map_or(0, |i| i.saturating_sub(xs.len() / 10 + 1))),
        (Key::PageDown, at.map_or(last, |i| (i + xs.len() / 10 + 1).min(last))),
        (Key::Home, 0),
        (Key::End, last),
    ] {
        if ui.consume_key(Modifiers::NONE, key) {
            to = Some(i);
        }
    }
    if ui.consume_key(Modifiers::NONE, Key::Escape) {
        to = None;
        ui.clear_focus();
    }
    // Arriving with Tab selects the first value.
    if to.is_none() && r.focus_visible {
        to = Some(0);
    }
    *cursor = to.map(|i| xs[i]);
    *cursor
}

/// Message in the middle of a chart without data.
fn draw_empty(p: &mut Painter, r: Rect, text: &Arc<str>, ink: &Ink, alpha: f32) {
    let l: Rc<TextLayout> = p.layout_text(&TextSpec::new(text.clone(), ink.font.clone().size(13.0 * ink.k)).ellipsis(), Some(r.w));
    p.text(&l, r.center() - l.size * 0.5, ink.quiet.fade(alpha));
}

/// A point on a line: the colour inside a white ring, so it stands out on anything. `radius` is the
/// one at scale 1.
fn draw_dot(p: &mut Painter, c: Vec2, radius: f32, k: f32, color: Color, alpha: f32) {
    if radius <= 0.2 {
        return;
    }
    let radius = radius * k;
    p.circle(c, radius * 2.2, color.fade(0.22 * alpha));
    p.shadow(rect(c.x - radius, c.y - radius, radius * 2.0, radius * 2.0), radius, crate::paint::Shadow::new(Color::black(0.28 * alpha), 4.0 * k, 1.0 * k));
    p.circle(c, radius, Color::white(alpha));
    p.circle(c, radius - 1.8 * k, color.fade(alpha));
}

/// Describe a chart: the latest values of what is `shown`, or the ones that are pointed at.
fn describe_chart(ui: &mut Ui, id: Id, base: &ChartBase, shown: &[usize], tip: Option<&Tip>) {
    let value = match tip {
        Some(t) => {
            let rows = t.rows.iter().map(|r| format!("{} {}", r.name, r.value).trim().to_string()).collect::<Vec<_>>().join(", ");
            if t.title.is_empty() { rows } else { format!("{}: {rows}", t.title) }
        }
        None => shown
            .iter()
            .filter_map(|i| base.series.get(*i))
            .take(8)
            .filter_map(|s| s.ys.iter().rev().find(|v| v.is_finite()).map(|v| format!("{} {}", s.name, base.text(*v))))
            .collect::<Vec<_>>()
            .join(", "),
    };
    ui.describe(id, Semantics::new(Role::Image, &*base.name).value(value));
}
