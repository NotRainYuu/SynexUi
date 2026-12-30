//! What floats around the data: the legend and the tooltip.

use crate::anim::Spring;
use crate::color::Color;
use crate::geom::{Rect, Vec2, rect, vec2};
use crate::id::Id;
use crate::input::CursorIcon;
use crate::paint::Painter;
use crate::style::{Align, Len, Style, Styled};
use crate::text::{TextAlign, TextSpec, TextStyle};
use crate::ui::{Node, Placement, Role, Semantics, Sense, Side, Ui};
use crate::widgets::list::row_scale;
use crate::widgets::{Floating, focus_ring};
use std::collections::HashSet;
use std::sync::Arc;

/// How a series is marked beside its name.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Mark {
    Line,
    Dashed,
    Box,
}

impl Mark {
    /// `on` runs from hollow (0) to filled (1), `k` is the scale of the theme.
    fn draw(self, p: &mut Painter, r: Rect, color: Color, on: f32, k: f32) {
        let c = r.center();
        match self {
            Mark::Box => {
                let b = r.centered_square(10.0 * k);
                p.stroke(b, 3.0 * k, 1.5 * k, color.fade(0.75 * (1.0 - on)));
                p.rect(b.expand(-1.5 * k * (1.0 - on)), 3.0 * k, color.fade(on));
            }
            _ => {
                let c0 = color.fade(0.35 + 0.65 * on);
                let bits: &[(f32, f32)] = if self == Mark::Line { &[(-7.0, 14.0)] } else { &[(-7.0, 6.0), (1.0, 6.0)] };
                for (x, w) in bits {
                    p.rect(rect(c.x + x * k, c.y - 1.5 * k, *w * k, 3.0 * k), 1.5 * k, c0);
                }
            }
        }
    }
    /// The box it is drawn in.
    fn style(self, k: f32) -> Style {
        Style::row().size(self.width() * k, 12.0 * k).shrink(0.0)
    }
    fn width(self) -> f32 {
        if self == Mark::Box { 10.0 } else { 14.0 }
    }
}

/// One entry of a legend.
#[derive(Clone)]
pub(super) struct LegendItem {
    pub key: u64,
    pub name: Arc<str>,
    pub color: Color,
    pub mark: Mark,
    /// Shown at the end of a vertical legend.
    pub value: Option<Arc<str>>,
}

/// React to clicks on the legend. Returns the entry under the pointer or the keyboard.
/// A click shows or hides a series, a double click shows it alone.
pub(super) fn legend_input(ui: &mut Ui, id: Id, items: &[LegendItem], hidden: &mut HashSet<u64>) -> Option<u64> {
    let mut pointed = None;
    for i in items {
        let r = ui.interact(id.with(("legend", i.key)), Sense::CLICK);
        if r.double_clicked {
            // The first of the two clicks has already changed something; go by what was before.
            let before = ui.with_state(id.with("before"), |b: &mut HashSet<u64>| std::mem::take(b));
            let alone = items.iter().all(|o| before.contains(&o.key) != (o.key == i.key));
            hidden.clear();
            if !alone {
                hidden.extend(items.iter().map(|o| o.key).filter(|k| *k != i.key));
            }
        } else if r.clicked {
            ui.set_state(id.with("before"), hidden.clone());
            if !hidden.remove(&i.key) {
                hidden.insert(i.key);
            }
        }
        if r.hovered || r.focus_visible {
            pointed = Some(i.key);
        }
        if r.hovered {
            ui.set_cursor(CursorIcon::Pointer);
        }
    }
    pointed.filter(|k| !hidden.contains(k))
}

/// How wide each entry of the legend wants to be, so that nothing is cut.
pub(super) fn legend_widths(ui: &mut Ui, items: &[LegendItem]) -> Vec<f32> {
    let k = row_scale(ui);
    let font = TextStyle { size: 12.5 * k, ..ui.theme().caption.clone() };
    let mut text = |s: &Arc<str>, weight: u16| ui.layout_text(&TextSpec::new(s.clone(), TextStyle { weight, ..font.clone() }), None).size.x.ceil();
    // Padding, mark, name and value with the gaps between them, as below.
    let row = |i: &LegendItem| (16.0 + i.mark.width() + 8.0) * k + text(&i.name, font.weight) + i.value.as_ref().map_or(0.0, |v| 15.0 * k + text(v, 600));
    items.iter().map(row).collect()
}

/// Draw the legend: chips in a row, or a list with values.
pub(super) fn legend_show(ui: &mut Ui, id: Id, items: &[LegendItem], hidden: &HashSet<u64>, vertical: bool) {
    let (t, k) = (ui.theme(), row_scale(ui));
    let style = if vertical {
        Style::column().gap(2.0 * k).align_self(Align::Center).shrink(0.0).width(Len::FULL)
    } else {
        // The chips have their own padding; line their content up with the chart.
        Style::row().wrap().gap_xy(2.0 * k, 0.0).margin((-8.0 * k, 0.0, 0.0, 0.0)).shrink(0.0)
    };
    ui.add(Node::new(id.with("legend"), style), |ui| {
        for i in items {
            let cid = id.with(("legend", i.key));
            let on = !hidden.contains(&i.key);
            ui.describe(cid, Semantics { value: i.value.as_deref().map(str::to_string), ..Semantics::new(Role::Checkbox, &*i.name).toggled(on) });
            let r = ui.interact(cid, Sense::CLICK);
            let v = ui.animate_bool(cid.with("on"), on, Spring::SNAPPY).clamp(0.0, 1.0);
            let h = ui.animate_bool(cid.with("hover"), r.hovered, Spring::SMOOTH).clamp(0.0, 1.0);
            let press = ui.animate_bool(cid.with("press"), r.pressed, Spring::TIGHT).clamp(0.0, 1.0);
            let (fill, focus) = (t.fill_hover.fade(h + 0.5 * press), t.focus);
            let ring = r.focus_visible;
            let n = Node::new(cid, Style::row().height(26.0 * k).padding((8.0 * k, 0.0)).gap(7.0 * k).max_width(Len::FULL)).scale(1.0 - 0.03 * press).paint(move |p, r| {
                p.rect(r, 13.0 * k, fill);
                if ring {
                    focus_ring(p, r.expand(-3.0), (13.0 * k - 3.0).max(0.0), focus);
                }
            });
            ui.add(n, |ui| {
                let (mark, color) = (i.mark, i.color);
                let dot = ui.make_id("mark");
                ui.leaf(Node::new(dot, mark.style(k)).paint(move |p, r| mark.draw(p, r, color, v, k)));
                let font = TextStyle { size: 12.5 * k, ..t.caption.clone() };
                let c = t.text_tertiary.lerp(if vertical { t.text } else { t.text_secondary.lerp(t.text, h) }, v);
                let id = ui.make_id("name");
                ui.text_node(id, Style::row().shrink(1.0).min_width(0.0), TextSpec::new(i.name.clone(), font.clone()).ellipsis(), c);
                if let Some(s) = &i.value {
                    ui.spacer();
                    let id = ui.make_id("value");
                    ui.text_node(id, Style::row().shrink(0.0), TextSpec::new(s.clone(), TextStyle { weight: 600, ..font }), c);
                }
            });
        }
    });
}

/// One line of a tooltip.
#[derive(Clone)]
pub(super) struct TipRow {
    pub mark: Option<(Mark, Color)>,
    pub name: Arc<str>,
    pub value: Arc<str>,
}

#[derive(Clone, Default)]
pub(super) struct Tip {
    pub title: Arc<str>,
    pub rows: Vec<TipRow>,
}

/// What the tooltip points at, in the coordinates of [`crate::ui::Response::rect`].
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Aim {
    /// Left or right of a place that has to stay visible.
    Beside(Rect),
    /// Centred above it, or below when there is no room.
    Above(Rect),
    /// Outside of a round chart, on the side `dir` points to, and clear of `keep` out there.
    Around { center: Vec2, radius: f32, dir: Vec2, keep: Rect },
}

/// Where a box of this size goes for [`Aim::Around`], this far away.
fn around(center: Vec2, radius: f32, dir: Vec2, keep: Rect, size: Vec2, window: Rect, gap: f32) -> Vec2 {
    let k = keep.center();
    // The side of the box that faces the chart is the one that touches.
    let part = |d: f32| 0.5 - 0.5 * (d * 2.5).clamp(-1.0, 1.0);
    let over = vec2(k.x - size.x * part(dir.x), if dir.y <= 0.0 { keep.y - gap - size.y } else { keep.bottom() + gap });
    let beside = vec2(if dir.x >= 0.0 { keep.right() + gap } else { keep.x - gap - size.x }, k.y - size.y * part(dir.y));
    let (first, second) = if dir.x.abs() > dir.y.abs() { (beside, over) } else { (over, beside) };
    // Without room there, the nearest free side of the whole chart.
    let mut sides = [vec2(0.0, -1.0), vec2(1.0, 0.0), vec2(0.0, 1.0), vec2(-1.0, 0.0)];
    sides.sort_by(|a, b| b.dot(dir).total_cmp(&a.dot(dir)));
    let sides = sides.map(|d| center + d * (radius + gap) + vec2((d.x - 1.0) * 0.5 * size.x, (d.y - 1.0) * 0.5 * size.y));
    let free = |p: &Vec2| {
        let b = Rect::from_min_size(*p, size);
        let near = center.max(b.min()).min(b.max());
        window.x <= b.x && window.y <= b.y && b.right() <= window.right() && b.bottom() <= window.bottom() && near.distance(center) >= radius && !b.intersects(&keep)
    };
    [first, second].into_iter().chain(sides).find(free).unwrap_or(first)
}

const ROWS: usize = 10;

/// Where a tooltip heads for: what it points at, its place and the one before, and how restless
/// that has been since.
type Place = (Option<Aim>, [Vec2; 2], u32);

/// Show the tooltip of a chart; call it inside the plot's node, whose rectangle was
/// `plot`. It glides from one place to the next and keeps its content while it fades.
pub(super) fn tip_show(ui: &mut Ui, owner: Id, plot: Rect, aim: Option<Aim>, tip: impl FnOnce() -> Tip) {
    let (id, k) = (owner.with("tip"), row_scale(ui));
    let visible = ui.rect_of(id).map(|r| r.size());
    if aim.is_some() {
        let content = tip();
        ui.set_state(id, content);
    }
    // Never closer to the edge than what floats may get, which does not follow the scale.
    let window = Rect::from_min_size(vec2(0.0, 0.0), ui.window_size()).expand(-10.0 * k.max(1.0));
    let anchor = id.with("anchor");
    let (kx, ky, kf) = (anchor.with("x"), anchor.with("y"), anchor.with("flip"));
    let glide = Spring::new(0.26, 0.82);
    let size = visible.unwrap_or(vec2(132.0, 64.0) * k);
    // Where the target is, and on which side of it the tooltip goes (0 or 1).
    let place = |aim: Aim, flip: f32| match aim {
        Aim::Beside(a) => {
            let (right, left) = (a.right() + 14.0 * k, a.x - 14.0 * k - size.x);
            let y = (a.center().y - size.y * 0.5).min(plot.bottom() - size.y).max(plot.y - 6.0 * k);
            vec2(right + (left - right) * flip, y)
        }
        Aim::Above(a) => {
            let (above, below) = (a.y - 10.0 * k - size.y, a.bottom() + 10.0 * k);
            vec2(a.center().x - size.x * 0.5, above + (below - above) * flip)
        }
        Aim::Around { center, radius, dir, keep } => around(center, radius, dir, keep, size, window, 10.0 * k),
    };
    let wants_flip = |aim: Aim| match aim {
        Aim::Beside(a) => a.right() + 14.0 * k + size.x > window.right() && a.x - 14.0 * k - size.x > window.x,
        Aim::Above(a) => a.y - 10.0 * k - size.y < window.y,
        Aim::Around { .. } => false,
    };
    let pos = match aim {
        Some(aim) => {
            let side = if wants_flip(aim) { 1.0 } else { 0.0 };
            if visible.is_none() {
                // Start at the target instead of flying in from the last one.
                ui.set_animation(kf, side);
                let p = place(aim, side);
                ui.set_animation(kx, p.x);
                ui.set_animation(ky, p.y);
            }
            let flip = ui.animate(kf, side, Spring::SNAPPY);
            let mut p = place(aim, flip);
            // The place follows from the size, and between whole pixels the size from the place, by
            // its last digit or by a pixel. Where neither gives way the box stays where it is, soon
            // if it goes back and forth for everybody to see.
            let (last, [now, before], turns): Place = ui.state(anchor);
            let back = p.distance(now) > 0.1 && p.distance(before) < 0.1;
            let turn = if back { 8 } else { (p != now) as u32 };
            let turns = if last != Some(aim) || flip != side { 0 } else { turns.saturating_add(turn) };
            if turns > 30 && p.distance(now) < 1.5 / ui.scale_factor() {
                p = now;
            }
            let before = if p.distance(now) > 0.1 { now } else { before };
            ui.set_state(anchor, (Some(aim), [p, before], turns));
            vec2(ui.animate(kx, p.x, glide), ui.animate(ky, p.y, glide))
        }
        None if visible.is_some() => {
            let (_, [p, _], _): Place = ui.state(anchor);
            vec2(ui.animate(kx, p.x, glide), ui.animate(ky, p.y, glide))
        }
        None => return,
    };
    let pos = pos.min(window.max() - size).max(window.min());
    ui.leaf(Node::new(anchor, Style::row().size(0.0, 0.0).absolute(Some(pos.x - plot.x), Some(pos.y - plot.y), None, None)));

    let t = ui.theme();
    let content: Tip = ui.state(id);
    // Numbers that change width must not make the box tremble. In another scale it starts over.
    let (floor, of): (f32, f32) = ui.state(id);
    let width = visible.filter(|_| of == k).map_or(0.0, |s| s.x.max(floor));
    ui.set_state(id, (width, k));
    let place = Placement::Anchor { to: anchor, side: Side::Right, align: 0.0, gap: 0.0, match_width: false };
    Floating::new(id, place)
        .passive()
        .priority(90)
        .radius(12.0 * k)
        .styled(|_| Style::column().padding((12.0 * k, 9.0 * k)).gap(5.0 * k).min_width(width).max_width(320.0 * k))
        .show(ui, aim.is_some(), |ui| {
            let mut spoken = String::new();
            let font = TextStyle { size: 12.0 * k, ..t.caption.clone() };
            if !content.title.is_empty() {
                spoken.push_str(&content.title);
                let id = ui.make_id("title");
                ui.text_node(id, Style::row(), TextSpec::new(content.title.clone(), font.clone()).ellipsis(), t.text_secondary);
            }
            let extra = content.rows.len().saturating_sub(ROWS);
            for r in content.rows.iter().take(ROWS) {
                spoken.push_str(&format!("{}{} {}", if spoken.is_empty() { "" } else { ", " }, r.name, r.value));
                let row = ui.make_id("row");
                ui.add(Node::new(row, Style::row().gap(7.0 * k)), |ui| {
                    if let Some((mark, color)) = r.mark {
                        let id = ui.make_id("mark");
                        ui.leaf(Node::new(id, mark.style(k)).paint(move |p, r| mark.draw(p, r, color, 1.0, k)));
                    }
                    if !r.name.is_empty() {
                        let id = ui.make_id("name");
                        ui.text_node(id, Style::row().shrink(1.0).min_width(0.0), TextSpec::new(r.name.clone(), font.clone()).ellipsis(), t.text_secondary);
                        ui.spacer();
                        ui.space(8.0 * k);
                    }
                    let id = ui.make_id("value");
                    let strong = TextStyle { size: 13.0 * k, weight: 650, ..font.clone() };
                    ui.text_node(id, Style::row().shrink(0.0), TextSpec::new(r.value.clone(), strong).align(TextAlign::End), t.text);
                });
            }
            if extra > 0 {
                let id = ui.make_id("more");
                ui.text_node(id, Style::row(), TextSpec::new(format!("+{extra}"), font), t.text_tertiary);
            }
            ui.describe(owner.with("tip"), Semantics::new(Role::Tooltip, spoken));
        });
}
