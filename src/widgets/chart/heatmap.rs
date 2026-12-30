//! Heatmaps, such as the activity calendar of a year.

use super::axis::Ink;
use super::hud::{self, Aim, Tip, TipRow};
use super::track::{Enter, MORPH, Step, Track, appear, grow};
use super::*;
use crate::anim::Spring;
use crate::geom::{Edges, vec2};
use crate::ui::Sense;
use crate::widgets::focus_ring;

/// Small cells whose strength shows a value. They are filled column by column, so
/// with seven rows every column is a week.
///
/// The cells shrink a little in a narrow place; if that is not enough, the oldest
/// columns are left out.
///
/// ```no_run
/// # use synex_ui::prelude::*;
/// # fn demo(ui: &mut Ui, commits: &[f64]) {
/// Heatmap::new(commits.iter().copied())
///     .offset(3)
///     .row_labels(["Mon", "", "Wed", "", "Fri", "", ""])
///     .cell_name(|i| format!("Day {i}"))
///     .scale("Less", "More")
///     .show(ui);
/// # }
/// ```
pub struct Heatmap {
    base: ChartBase,
    rows: usize,
    offset: usize,
    cell: Option<f32>,
    levels: usize,
    max: Option<f64>,
    color: Option<Color>,
    row_labels: Vec<Arc<str>>,
    column_labels: Vec<(usize, Arc<str>)>,
    cell_name: Option<Rc<dyn Fn(usize) -> String>>,
    scale: Option<(Arc<str>, Arc<str>)>,
}
chart_builder!(Heatmap);

/// Between two cells.
const GAP: f32 = 3.0;

impl Heatmap {
    /// `NaN` marks a cell without data.
    pub fn new<V: Into<f64>>(values: impl IntoIterator<Item = V>) -> Self {
        let mut base = ChartBase::new("Heatmap", 0.0);
        base.style = base.style.height(crate::style::Len::Auto);
        base.series.push(ChartSeries::new("", values));
        Heatmap {
            base,
            rows: 7,
            offset: 0,
            cell: None,
            levels: 5,
            max: None,
            color: None,
            row_labels: Vec::new(),
            column_labels: Vec::new(),
            cell_name: None,
            scale: None,
        }
    }
    /// Cells in one column, 7 by default.
    pub fn rows(mut self, n: usize) -> Self {
        self.rows = n.clamp(1, 1000);
        self
    }
    /// Empty cells before the first value, such as the days before the first of the year.
    pub fn offset(mut self, cells: usize) -> Self {
        self.offset = cells.min(100_000);
        self
    }
    /// Side of a cell, 14 by default.
    pub fn cell_size(mut self, px: f32) -> Self {
        self.cell = Some(px.clamp(4.0, 200.0));
        self
    }
    /// Number of shades, 5 by default; 0 for a smooth scale.
    pub fn levels(mut self, n: usize) -> Self {
        self.levels = n;
        self
    }
    /// Value of the strongest shade. Without it the largest value counts.
    pub fn max(mut self, v: f64) -> Self {
        self.max = Some(v).filter(|v| *v > 0.0 && v.is_finite());
        self
    }
    /// Colour of the strongest shade.
    pub fn color(mut self, c: Color) -> Self {
        self.color = Some(c);
        self
    }
    /// Labels to the left of the rows; leave some empty to save space.
    pub fn row_labels<L: Into<Arc<str>>>(mut self, l: impl IntoIterator<Item = L>) -> Self {
        self.row_labels = l.into_iter().map(Into::into).collect();
        self
    }
    /// Labels above some of the columns, such as the months.
    pub fn column_labels<L: Into<Arc<str>>>(mut self, l: impl IntoIterator<Item = (usize, L)>) -> Self {
        self.column_labels = l.into_iter().map(|(i, l)| (i, l.into())).collect();
        self
    }
    /// Title of the tooltip for the value at an index.
    pub fn cell_name(mut self, f: impl Fn(usize) -> String + 'static) -> Self {
        self.cell_name = Some(Rc::new(f));
        self
    }
    /// Explain the shades below the cells, with these words at both ends.
    pub fn scale(mut self, less: impl Into<Arc<str>>, more: impl Into<Arc<str>>) -> Self {
        self.scale = Some((less.into(), more.into()));
        self
    }

    /// Draw the cells. The index in the response is the position in the values.
    pub fn show(mut self, ui: &mut Ui) -> ChartResponse {
        crate::widgets::dressed!(self.base.style.material, self, ui, show());
        let base = &self.base;
        let id = base.make_id(ui, "heatmap");
        let resp = ui.interact(id, Sense::CLICK);
        let t = ui.theme();
        let ink = Ink::new(ui);
        let (k, gap) = (ink.k, GAP * ink.k);
        let values = &base.series[0].ys;
        let (rows, n) = (self.rows, values.len());

        // --- Size ---
        let left = self.row_labels.iter().map(|l| text_width(ui, l.clone(), &ink)).fold(0.0, f32::max);
        let room = Edges::new(
            if left > 0.0 { left + 8.0 * k } else { 0.0 },
            if self.column_labels.is_empty() { 0.0 } else { 20.0 * k },
            0.0,
            if self.scale.is_some() { 26.0 * k } else { 0.0 },
        );
        let all = (self.offset + n).div_ceil(rows).max(1);
        let width = if resp.rect.w > 0.0 { resp.rect.w - room.left } else { f32::MAX };
        let largest = self.cell.unwrap_or(14.0 * k);
        let cell = ((width + gap) / all as f32 - gap).clamp(largest.min(9.0 * k), largest);
        let fit = (((width + gap + 0.5) / (cell + gap)).max(1.0) as usize).min(all);
        let g = Cells { room, cell, gap, rows, first: all - fit, columns: fit, offset: self.offset };
        let height = room.top + rows as f32 * (cell + gap) - gap + room.bottom;

        // --- Motion ---
        let top = self.max.unwrap_or_else(|| extent(values.iter().copied()).1).max(1.0e-300);
        let levels = self.levels;
        let shade = |v: f64| {
            let s = (v / top).clamp(0.0, 1.0);
            // Any activity at all gets the first shade.
            if levels > 1 && s > 0.0 { ((s * (levels - 1) as f64).ceil() / (levels - 1) as f64).min(1.0) } else { s }
        };
        ui.uses_heavy::<Track>(id);
        let mut track: Track = ui.with_state(id, std::mem::take);
        let from = g.index(g.first, 0).unwrap_or(0);
        let data: Vec<(u64, f64, f64)> = values.iter().enumerate().skip(from).map(|(i, v)| (i as u64, i as f64, shade(*v))).collect();
        track.set(&data, Enter::Zero);
        if track.step(&Step::of(ui, MORPH), (1.0, 2.0e-3)) {
            ui.request_repaint();
        }
        let clock = appear(ui, id, n > 0, 1.0);

        // --- What is pointed at ---
        let mut hot: Option<usize> = None;
        if resp.focused && n > 0 {
            let old: Option<usize> = ui.state(id.with("cursor"));
            let mut at = old;
            let start = old.unwrap_or(n - 1).min(n - 1);
            for (key, to) in [
                (Key::Left, start.checked_sub(rows)),
                (Key::Right, Some(start + rows)),
                (Key::Up, start.checked_sub(1)),
                (Key::Down, Some(start + 1)),
                (Key::Home, Some(from)),
                (Key::End, Some(n - 1)),
            ] {
                if ui.consume_key(Modifiers::NONE, key) {
                    at = to.filter(|i| (from..n).contains(i)).or(Some(start));
                }
            }
            if ui.consume_key(Modifiers::NONE, Key::Escape) {
                at = None;
                ui.clear_focus();
            } else if at.is_none() && resp.focus_visible {
                at = Some(n - 1);
            }
            ui.set_state(id.with("cursor"), at);
            hot = at.filter(|i| *i < n);
        }
        if resp.hovered && let Some(p) = resp.pointer {
            hot = g.under(resp.rect, p).filter(|i| *i < n);
        }
        let hot = hot.filter(|i| values[*i].is_finite());
        let tip = hot.map(|i| {
            let title = self.cell_name.as_ref().map_or(String::new(), |f| f(i));
            Tip { title: title.into(), rows: vec![TipRow { mark: None, name: "".into(), value: base.text(values[i]).into() }] }
        });
        let spoken = match &tip {
            Some(t) => format!("{} {}", t.title, t.rows[0].value).trim().to_string(),
            None => base.text(values.iter().filter(|v| v.is_finite()).sum()),
        };
        ui.describe(id, Semantics::new(Role::Image, &*base.name).value(spoken));

        // The bulge under the pointer travels from cell to cell.
        let on = ui.animate_bool(id.with("hot"), hot.is_some(), Spring::SMOOTH).clamp(0.0, 1.0);
        let bulge = id.with("bulge");
        if let Some(i) = hot {
            let r = g.rect(Rect::ZERO, i);
            if on < 0.05 {
                ui.set_animation(bulge.with("x"), r.center().x);
                ui.set_animation(bulge.with("y"), r.center().y);
            }
            ui.set_state(bulge, r.center());
        }
        let to: Vec2 = ui.state(bulge);
        let quick = Spring::new(0.18, 0.85);
        let bulge_at = vec2(ui.animate(bulge.with("x"), to.x, quick), ui.animate(bulge.with("y"), to.y, quick));

        // --- Drawing ---
        let color = self.color.unwrap_or_else(|| base.palette(ui).color(0));
        let (none, dark) = (t.fill, t.dark);
        let strength = move |s: f32| {
            // From a hint to the full colour; the strongest ones glow a little.
            let c = color.lerp(color.lighten(0.25), ((s - 0.6) * 2.5 * dark).clamp(0.0, 1.0));
            c.with_alpha((0.26 + 0.74 * s).min(1.0))
        };
        let cells: Vec<(usize, f32)> = track.live().map(|d| d.py as f32).enumerate().map(|(k, v)| (from + k, v)).collect();
        ui.with_state(id, |s| *s = track);
        let (focus, ring) = (t.focus, resp.focus_visible);
        let empty = (n == 0).then(|| ui.tr(&base.empty));
        let (row_labels, column_labels, scale) = (self.row_labels, self.column_labels, self.scale);
        let aim = hot.filter(|_| base.tooltip).map(|i| Aim::Above(g.rect(resp.rect, i)));
        let paint = move |p: &mut Painter, r: Rect| {
            for (i, l) in row_labels.iter().enumerate().take(rows).filter(|l| !l.1.is_empty()) {
                let l = p.layout_text(&TextSpec::new(l.clone(), ink.font.clone()), None);
                let y = r.y + g.room.top + i as f32 * (g.cell + gap) + (g.cell - l.size.y) * 0.5;
                p.text(&l, vec2(r.x + g.room.left - 8.0 * k - l.size.x, y), ink.quiet);
            }
            let mut free = f32::MIN;
            for (c, l) in column_labels.iter().filter(|c| c.0 >= g.first && c.0 < g.first + g.columns) {
                let l = p.layout_text(&TextSpec::new(l.clone(), ink.font.clone()), None);
                let x = r.x + g.room.left + (c - g.first) as f32 * (g.cell + gap);
                if x >= free && x + l.size.x <= r.right() + 1.0 {
                    p.text(&l, vec2(x, r.y), ink.quiet);
                    free = x + l.size.x + 8.0 * k;
                }
            }
            let round = (g.cell * 0.26).min(5.0 * k);
            let draw = |p: &mut Painter, b: Rect, v: f32| {
                if v.is_finite() {
                    p.rect(b, round, none.fade(1.0 - v.clamp(0.0, 1.0)));
                    if v > 0.0 {
                        p.rect(b, round, strength(v));
                    }
                } else {
                    p.stroke(b, round, 1.0, none);
                }
            };
            let center = r.min() + bulge_at;
            let near = |b: Rect| (1.0 - b.center().distance(center) / ((g.cell + gap) * 1.7)).clamp(0.0, 1.0) * on;
            let mut lifted = Vec::new();
            for (i, v) in &cells {
                let b = g.rect(r, *i);
                if !p.is_visible(b) {
                    continue;
                }
                // The entrance runs through the calendar like a wave.
                let (col, row) = g.place(*i);
                let size = if clock >= 1.0 { 1.0 } else { grow(clock, 0.5 * (col as f32 + row as f32 * 0.6) / (g.columns + rows) as f32, Spring::new(0.4, 0.68)) };
                let b = b.scale_about(b.center(), size.max(0.0));
                let h = near(b);
                if h > 0.0 { lifted.push((b, *v, h)) } else { draw(p, b, *v) }
            }
            lifted.sort_by(|a, b| a.2.total_cmp(&b.2));
            for (b, v, h) in lifted {
                let b = b.scale_about(b.center(), 1.0 + 0.36 * h);
                draw(p, b, v);
                p.stroke(b, round * (1.0 + 0.3 * h), 1.5 * k, ink.text.fade(((h - 0.45) * 2.2).clamp(0.0, 1.0)));
            }
            if let Some((less, more)) = &scale {
                let steps = if levels > 1 { levels } else { 5 };
                let (a, b) = (p.layout_text(&TextSpec::new(less.clone(), ink.font.clone()), None), p.layout_text(&TextSpec::new(more.clone(), ink.font.clone()), None));
                let side = 10.0 * k;
                let used = (r.x + g.room.left + g.columns as f32 * (g.cell + gap) - gap).min(r.right());
                // With little data the legend is wider than the cells.
                let mut x = (used - (a.size.x + b.size.x + 12.0 * k + steps as f32 * (side + gap))).max(r.x);
                let y = r.bottom() - side;
                p.text(&a, vec2(x, y + (side - a.size.y) * 0.5), ink.quiet);
                x += a.size.x + 6.0 * k;
                for i in 0..steps {
                    draw(p, rect(x, y, side, side), i as f32 / (steps - 1) as f32);
                    x += side + gap;
                }
                p.text(&b, vec2(x + 6.0 * k - gap, y + (side - b.size.y) * 0.5), ink.quiet);
            }
            if let Some(text) = &empty {
                draw_empty(p, r, text, &ink, 1.0);
            }
            if ring {
                focus_ring(p, r, 6.0 * k, focus);
            }
        };
        // Height follows from the width that was available last time.
        let style = if base.style.t.size.height.is_auto() { self.base.style.height(height) } else { self.base.style };
        ui.add(Node::new(id, style).paint(paint), |ui| {
            hud::tip_show(ui, id, resp.rect, aim, || tip.unwrap_or_default());
        });
        let hit = hot.map(|index| ChartHit { series: 0, index });
        ChartResponse { response: resp, hovered: hit, clicked: hit.filter(|_| resp.clicked) }
    }
}

/// Which cell is where.
#[derive(Clone, Copy)]
struct Cells {
    room: Edges,
    cell: f32,
    gap: f32,
    rows: usize,
    /// First column that is shown.
    first: usize,
    columns: usize,
    offset: usize,
}

impl Cells {
    fn index(&self, column: usize, row: usize) -> Option<usize> {
        (column * self.rows + row).checked_sub(self.offset)
    }
    /// Column (counted from the first visible one) and row.
    fn place(&self, i: usize) -> (usize, usize) {
        let at = i + self.offset;
        ((at / self.rows).saturating_sub(self.first), at % self.rows)
    }
    fn rect(&self, r: Rect, i: usize) -> Rect {
        let (c, row) = self.place(i);
        let d = self.cell + self.gap;
        rect(r.x + self.room.left + c as f32 * d, r.y + self.room.top + row as f32 * d, self.cell, self.cell)
    }
    fn under(&self, r: Rect, p: Vec2) -> Option<usize> {
        let d = self.cell + self.gap;
        // The gap around a cell belongs to it.
        let q = (p - r.min() - vec2(self.room.left, self.room.top) + Vec2::splat(self.gap * 0.5)) / d;
        if q.x < 0.0 || q.y < 0.0 || q.y >= self.rows as f32 || q.x >= self.columns as f32 {
            return None;
        }
        self.index(self.first + q.x as usize, q.y as usize)
    }
}
