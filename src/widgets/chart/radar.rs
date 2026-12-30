//! Radar charts.

use super::axis::{self, Ink};
use super::draw::star_shape;
use super::hud::{self, Aim, LegendItem, Mark, Tip, TipRow};
use super::track::{Enter, MORPH, Step, appear, grow};
use super::*;
use crate::anim::Spring;
use crate::geom::vec2;
use crate::ui::Sense;
use crate::widgets::focus_ring;
use std::f32::consts::{FRAC_PI_2, TAU};

/// Compares several properties of a few things, one axis per label.
///
/// ```no_run
/// # use synex_ui::prelude::*;
/// # fn demo(ui: &mut Ui) {
/// RadarChart::new()
///     .labels(["Speed", "Range", "Comfort", "Price", "Safety"])
///     .series(ChartSeries::new("A", [80, 90, 70, 40, 95]))
///     .series(ChartSeries::new("B", [60, 50, 90, 85, 80]))
///     .max(100.0)
///     .show(ui);
/// # }
/// ```
pub struct RadarChart {
    base: ChartBase,
}
chart_builder!(RadarChart, series);

impl RadarChart {
    /// An empty chart; add labels and at least one series.
    pub fn new() -> Self {
        RadarChart { base: ChartBase::new("Radar chart", 260.0) }
    }
    /// Value at the outer ring. Without it the rings follow the data. Values below zero
    /// are drawn in the centre.
    pub fn max(mut self, v: f64) -> Self {
        self.base.max = Some(v).filter(|v| *v > 0.0 && v.is_finite());
        self
    }

    /// Draw the chart. The response tells which value is pointed at.
    pub fn show(mut self, ui: &mut Ui) -> ChartResponse {
        crate::widgets::dressed!(self.base.style.material, self, ui, show());
        let base = self.base;
        let id = base.make_id(ui, "radar-chart");
        let plot = id.with("plot");
        let resp = ui.interact(plot, Sense::CLICK);
        let mut s = take_state(ui, id);
        let palette = base.palette(ui);
        let ink = Ink::new(ui);
        let scale = ink.k;
        let keys = keys(base.series.iter().map(|s| &s.name));
        s.sync(&base, &keys, &palette);
        let items: Vec<LegendItem> = s
            .live
            .iter()
            .filter(|l| l.present)
            .map(|l| LegendItem { key: l.key, name: l.name.clone(), color: l.color, mark: Mark::Line, value: None })
            .collect();
        let pointed = hud::legend_input(ui, id, &items, &mut s.hidden);

        let count = base.count();
        let shown: Vec<usize> = (0..base.series.len()).filter(|i| s.shown(keys[*i])).collect();
        let (_, hi) = extent(shown.iter().flat_map(|i| base.series[*i].ys.iter().copied()));
        let empty = !hi.is_finite() || count == 0;
        let (_, top, ring) = axis::nice(0.0, base.max.unwrap_or(if hi > 0.0 { hi } else { 1.0 }), 4);
        let top = base.max.unwrap_or(top);

        // --- Motion ---
        let step = Step::of(ui, MORPH);
        let mut moving = s.step_visibility(&Step::of(ui, Spring::new(0.38, 1.0)), pointed);
        moving |= s.value.go(&step, ui.motion_dt(), 0.0, top, &axis::ticks(ring, top, ring), &|v| base.axis_text(v));
        let label_keys = super::keys(base.labels.iter());
        for l in &mut s.live {
            if let Some(d) = base.series.get(l.index).filter(|_| l.present) {
                let all: Vec<(u64, f64, f64)> =
                    (0..count).map(|i| (label_keys.get(i).copied().unwrap_or(i as u64), i as f64, d.ys.get(i).copied().filter(|v| v.is_finite()).unwrap_or(0.0).max(0.0))).collect();
                l.track.set(&all, Enter::Zero);
            }
            moving |= l.track.step(&step, (1.0e-3, top * 1.0e-3));
        }
        let clock = appear(ui, plot, !empty, 1.1);
        if moving {
            ui.request_repaint();
        }

        // --- What is pointed at ---
        let turn = move |i: f32| i / count.max(1) as f32 * TAU - FRAC_PI_2;
        let margin = axis::widest(ui, &base.labels, &ink).map_or(8.0 * scale, |w| w + 14.0 * scale);
        let wheel = Wheel::new(resp.rect, margin, scale);
        let mut hot = None;
        if !empty && !shown.is_empty() {
            if resp.focused {
                let xs: Vec<f64> = (0..count).map(|i| i as f64).collect();
                hot = pick_with_keys(ui, &resp, &mut s.cursor, &xs, false).map(|x| x as usize);
            }
            if resp.hovered && let Some(p) = resp.pointer {
                let d = p - wheel.center;
                let a = (d.angle() + FRAC_PI_2).rem_euclid(TAU) / TAU * count as f32;
                hot = (d.length() < wheel.radius + 24.0 * scale).then(|| a.round() as usize % count);
            }
        }
        let value = |k: usize, i: usize| base.series[k].ys.get(i).copied().unwrap_or(f64::NAN);
        let tip = hot.map(|i| {
            let rows = shown
                .iter()
                .filter_map(|k| {
                    let l = s.live.iter().find(|l| l.present && l.index == *k)?;
                    Some(TipRow { mark: Some((Mark::Line, l.color)), name: l.name.clone(), value: base.text(value(*k, i)).into() })
                })
                .collect();
            Tip { title: base.x_text(i as f64), rows }
        });
        describe_chart(ui, plot, &base, &shown, tip.as_ref());
        let on = ui.animate_bool(id.with("hot"), hot.is_some(), Spring::SMOOTH).clamp(0.0, 1.0);
        let hand = id.with("hand");
        if let Some(i) = hot {
            // Take the short way around.
            let old = ui.state::<f32>(hand);
            let n = count as f32;
            let to = i as f32 + ((old - i as f32) / n).round() * n;
            if on < 0.05 {
                ui.set_animation(hand, to);
            }
            ui.set_state(hand, to);
        }
        let to: f32 = ui.state(hand);
        let hand_at = ui.animate(hand, to, Spring::new(0.24, 0.85));
        let aim = hot.filter(|_| base.tooltip).map(|i| {
            // Outside of the wheel and clear of the name, so that everything it explains stays in sight.
            let dir = Vec2::from_angle(turn(i as f32));
            let size = base.labels.get(i).map_or(Vec2::ZERO, |l| ui.layout_text(&TextSpec::new(l.clone(), ink.font.clone()), None).size);
            Aim::Around { center: wheel.center, radius: wheel.radius, dir, keep: Rect::from_min_size(wheel.name(dir, size), size) }
        });

        // --- Drawing ---
        let t = ui.theme();
        let (live, ticks, range) = (s.live.clone(), s.value.ticks.clone(), s.value.range());
        let (focus, focused, dark, rim) = (t.focus, resp.focus_visible, t.dark, t.outline);
        let (labels, message) = (base.labels.clone(), ui.tr(&base.empty));
        let paint = move |p: &mut Painter, r: Rect| {
            let w = Wheel::new(r, margin, scale);
            if w.radius < 8.0 * scale.min(1.0) {
                return;
            }
            if empty {
                return draw_empty(p, r, &message, &ink, 1.0);
            }
            let at = |i: f32, v: f64| w.center + Vec2::from_angle(turn(i)) * (w.radius * (v / range.1.max(1.0e-300)).clamp(0.0, 1.2) as f32);
            // Rings and spokes; with very many axes only a circle makes sense.
            let corners = if count >= 3 { count.min(180) } else { 90 };
            let px = 1.0 / p.scale_factor();
            for k in &ticks {
                let outer = (k.at - top).abs() < top * 1.0e-6;
                let mut line: Vec<Vec2> = (0..=corners).map(|i| at(i as f32 / corners as f32 * count as f32, k.at)).collect();
                line.push(line[1]);
                p.polyline(&line, px.max(1.0), if outer { rim } else { ink.line }.fade(k.alpha));
            }
            if count <= 60 {
                for i in 0..count {
                    p.line(w.center, at(i as f32, top), px.max(1.0), ink.line);
                }
            }
            if on > 0.0 {
                p.line(w.center, at(hand_at, top), 2.0 * scale, ink.quiet.fade(on * 0.9));
            }
            for l in live.iter().filter(|l| l.vis.at > 0.0) {
                let a = l.alpha();
                let k = 0.6 + 0.4 * l.vis.at.clamp(0.0, 1.0);
                let corner = |i: usize| {
                    let v = l.track.dots.get(i).map_or(0.0, |d| d.py);
                    let rise = if clock >= 1.1 { 1.0 } else { grow(clock, 0.03 * i.min(12) as f32, Spring::new(0.55, 0.7)) };
                    at(i as f32, v * k * rise as f64)
                };
                let mut line: Vec<Vec2> = (0..count).map(corner).collect();
                star_shape(p, w.center, &line, |_| l.color.fade((0.26 - 0.04 * dark) * a));
                if line.len() > 1 {
                    // One more piece than needed, so that the joint at the start is clean.
                    line.extend([line[0], line[1]]);
                    p.polyline(&line, 2.0 * scale, l.color.fade(a));
                }
                if count <= 24 {
                    for (i, q) in line.iter().take(count).enumerate() {
                        let away = (i as f32 - hand_at).rem_euclid(count as f32);
                        let h = (1.0 - away.min(count as f32 - away)).clamp(0.0, 1.0) * on;
                        if h > 0.0 {
                            draw_dot(p, *q, 2.5 + 2.5 * h, scale, l.color, a);
                        } else {
                            p.circle(*q, 2.5 * scale, l.color.fade(a));
                        }
                    }
                }
            }
            let stride = count.div_ceil(24).max(1);
            // The one that is pointed at comes first; those that would touch another are left out.
            let mut names: Vec<(usize, &Arc<str>)> = labels.iter().enumerate().take(count).step_by(stride).collect();
            names.sort_by_key(|(i, _)| on > 0.5 && (*i as f32 - hand_at).abs() >= 0.5);
            let mut taken: Vec<Rect> = Vec::new();
            for (i, text) in names {
                let d = Vec2::from_angle(turn(i as f32));
                let q = w.edge(d);
                let room = if d.x.abs() < 0.2 { r.w } else if d.x > 0.0 { r.right() - q.x } else { q.x - r.x };
                let l = p.layout_text(&TextSpec::new(text.clone(), ink.font.clone()).ellipsis(), Some(room.max(8.0 * scale)));
                let pos = w.name(d, l.size);
                let place = Rect::from_min_size(pos, l.size).expand2(1.5 * scale, -2.0 * scale);
                if taken.iter().any(|t| t.intersects(&place)) {
                    continue;
                }
                taken.push(place);
                let away = (i as f32 - hand_at).rem_euclid(count as f32);
                let h = (1.0 - away.min(count as f32 - away)).clamp(0.0, 1.0) * on;
                p.text(&l, pos, ink.quiet.lerp(ink.text, h));
            }
            if focused {
                focus_ring(p, r, 8.0 * scale, focus);
            }
        };
        let hit = hot.and_then(|index| {
            let far = resp.pointer.filter(|_| resp.hovered).map_or(wheel.radius, |p| p.distance(wheel.center));
            let radius = |k: usize| (value(k, index) / top) as f32 * wheel.radius;
            let series = shown.iter().copied().filter(|k| value(*k, index).is_finite()).min_by(|a, b| (radius(*a) - far).abs().total_cmp(&(radius(*b) - far).abs()))?;
            Some(ChartHit { series, index })
        });
        arrange(ui, id, base.style, base.legend, &items, &s.hidden, |ui, style| {
            ui.add(Node::new(plot, style).paint(paint), |ui| {
                hud::tip_show(ui, id, resp.rect, aim, || tip.unwrap_or_default());
            });
        });
        put_state(ui, id, s);
        ChartResponse { response: resp, hovered: hit, clicked: hit.filter(|_| resp.clicked) }
    }
}

struct Wheel {
    center: Vec2,
    radius: f32,
    /// Between the wheel and the names.
    gap: f32,
}

impl Wheel {
    /// `margin` is the room for labels on both sides, `k` the scale of the theme.
    fn new(r: Rect, margin: f32, k: f32) -> Self {
        Wheel { center: r.center(), radius: (r.h * 0.5 - 24.0 * k).min(r.w * 0.5 - margin.min(r.w * 0.24)).max(0.0), gap: 9.0 * k }
    }
    /// Where the name of an axis touches the wheel.
    fn edge(&self, d: Vec2) -> Vec2 {
        self.center + d * (self.radius + self.gap)
    }
    /// Top left corner of a name of this size. Its side that faces the wheel touches the edge.
    fn name(&self, d: Vec2, size: Vec2) -> Vec2 {
        let q = self.edge(d);
        vec2(q.x - size.x * (0.5 - 0.5 * (d.x * 2.5).clamp(-1.0, 1.0)), q.y - size.y * (0.5 - 0.5 * d.y))
    }
}
