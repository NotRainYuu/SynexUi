//! Two panes with a divider between them that can be dragged.

use super::list::{row_scale, rubber};
use super::{focus_ring, styled};
use crate::anim::Spring;
use crate::color::Fill;
use crate::geom::{Edges, Rect, Vec2, lerp, vec2};
use crate::icons;
use crate::id::Id;
use crate::input::{CursorIcon, Key, Modifiers};
use crate::paint::GlassState;
use crate::style::{Align, Len, Style};
use crate::ui::{Node, Response, Role, Semantics, Sense, Ui};
use std::f32::consts::FRAC_PI_2;
use std::sync::Arc;

/// Two panes side by side or on top of each other, with a divider the user can drag.
///
/// The value you pass is the share of the first pane, 0..=1, or its size in pixels with
/// [`pixels`](Split::pixels). Double-clicking the divider goes back to the default. Panes
/// marked as [`collapsible`](Split::collapsible) close when the divider is dragged well
/// past their least size; the value is then 0, or everything for the second pane. The
/// box needs a height, for example `.grow(1.0)` in a column or `.height(300.0)`.
///
/// ```no_run
/// # use synex_ui::prelude::*;
/// # fn demo(ui: &mut Ui, share: &mut f32) {
/// Split::horizontal().min_sizes(160.0, 240.0).collapsible(true, false).show(
///     ui,
///     share,
///     |ui| ui.label("Files"),
///     |ui| ui.label("Text"),
/// );
/// # }
/// ```
pub struct Split {
    horizontal: bool,
    pixels: bool,
    /// What the program has not set follows the scale of the theme.
    min: Option<(f32, f32)>,
    collapsible: (bool, bool),
    default: Option<f32>,
    bar: Option<f32>,
    line: bool,
    label: Arc<str>,
    id: Option<Id>,
    style: Style,
}
styled!(Split);

#[derive(Clone, Copy, Default)]
struct SplitState {
    ready: bool,
    /// The value of the last frame.
    value: f32,
    /// From the edge of the first pane to the pointer.
    grab: f32,
    want: f32,
    /// The last value that was not collapsed.
    restore: Option<f32>,
}

impl Split {
    fn new(horizontal: bool) -> Self {
        Split {
            horizontal,
            pixels: false,
            min: None,
            collapsible: (false, false),
            default: None,
            bar: None,
            line: true,
            label: "Divider".into(),
            id: None,
            style: (if horizontal { Style::row().align(Align::Stretch) } else { Style::column() }).grow(1.0),
        }
    }
    /// Panes next to each other.
    pub fn horizontal() -> Self {
        Split::new(true)
    }
    /// Panes below each other.
    pub fn vertical() -> Self {
        Split::new(false)
    }
    /// The value is the size of the first pane in pixels, which it keeps when the window is
    /// resized.
    pub fn pixels(mut self) -> Self {
        self.pixels = true;
        self
    }
    /// Least sizes of the first and the second pane, 80 each unless set.
    pub fn min_sizes(mut self, first: f32, second: f32) -> Self {
        let ok = |v: f32| if v.is_finite() { v.max(0.0) } else { 0.0 };
        self.min = Some((ok(first), ok(second)));
        self
    }
    /// Which panes close when dragged past their least size.
    pub fn collapsible(mut self, first: bool, second: bool) -> Self {
        self.collapsible = (first, second);
        self
    }
    /// The value a double click on the divider goes back to; otherwise it is the one of
    /// the first frame.
    pub fn default_value(mut self, v: f32) -> Self {
        self.default = Some(v);
        self
    }
    /// Space between the panes, which is also the area that can be grabbed.
    pub fn divider(mut self, width: f32) -> Self {
        self.bar = width.is_finite().then(|| width.clamp(4.0, 80.0));
        self
    }
    /// Leave out the thin line, for panes that have edges of their own.
    pub fn no_line(mut self) -> Self {
        self.line = false;
        self
    }
    /// What screen readers call the divider.
    pub fn label(mut self, text: impl Into<Arc<str>>) -> Self {
        self.label = text.into();
        self
    }
    pub fn id(mut self, id: Id) -> Self {
        self.id = Some(id);
        self
    }

    /// The response is that of the divider; `changed` is set when the user moved it.
    pub fn show<A, B>(mut self, ui: &mut Ui, value: &mut f32, first: impl FnOnce(&mut Ui) -> A, second: impl FnOnce(&mut Ui) -> B) -> Response {
        crate::widgets::dressed!(self, ui, show(value, first, second));
        let id = self.id.unwrap_or_else(|| ui.make_id("split"));
        let bar_id = id.with("divider");
        let along = |v: Vec2| if self.horizontal { v.x } else { v.y };
        let mut s: SplitState = ui.state(id);
        let scale = row_scale(ui);
        let (min, bar) = (self.min.unwrap_or((80.0 * scale, 80.0 * scale)), self.bar.unwrap_or(14.0 * scale));
        if !value.is_finite() {
            *value = if self.pixels { min.0 } else { 0.5 };
        }
        let initial = self.default.unwrap_or_else(|| {
            let v: Option<f32> = ui.state(id.with("initial"));
            ui.set_state(id.with("initial"), Some(v.unwrap_or(*value)));
            v.unwrap_or(*value)
        });

        let rect = ui.rect_of(id);
        let room = rect.map_or(0.0, |r| (along(r.size()) - bar).max(1.0));
        // In a box too small for both, the least sizes shrink together.
        let k = (room / (min.0 + min.1).max(1.0)).min(1.0);
        let (lo, hi) = (min.0 * k, room - min.1 * k);
        let to_px = |v: f32| if self.pixels { v } else { v * room };
        let to_value = |px: f32| if self.pixels { px } else { px / room.max(1.0) };
        let fit = |px: f32| {
            if self.collapsible.0 && px < lo * 0.5 {
                0.0
            } else if self.collapsible.1 && px > hi + min.1 * k * 0.5 {
                room
            } else {
                px.clamp(lo, hi.max(lo))
            }
        };

        // --- Input
        let mut resp = ui.interact(bar_id, Sense::CLICK | Sense::DRAG);
        let off_id = id.with("off");
        let mut jump = 0.0;
        if s.ready && rect.is_some() && *value != s.value {
            // Set by the app: glide there.
            jump += fit(to_px(s.value)) - fit(to_px(*value));
        }
        let mut size = fit(to_px(*value));
        let mut elastic = 0.0;
        let mut go = |to: f32, size: &mut f32, value: &mut f32| {
            let to = fit(to);
            if (to - *size).abs() > 0.01 {
                *value = to_value(to);
                resp.changed = true;
            }
            let by = *size - to;
            *size = to;
            by
        };
        let origin = rect.map_or(0.0, |r| along(r.min()));
        if let (Some(p), true) = (resp.pointer.map(along), rect.is_some()) {
            if resp.press_started {
                s.grab = p - origin - size;
                s.want = size;
            }
            if resp.dragged {
                let want = p - origin - s.grab;
                let by = go(want, &mut size, value);
                // It normally sticks to the pointer; only the snap at the end is animated.
                if by.abs() > (want - s.want).abs() + 1.0 {
                    jump += by;
                }
                s.want = want;
                if size > 0.0 && size < room {
                    elastic = rubber(want - size, 26.0 * scale);
                }
            }
        }
        let collapsed = |size: f32| size <= 0.0 || size >= room;
        if resp.double_clicked {
            jump += go(to_px(initial), &mut size, value);
        } else if resp.clicked && resp.focus_visible {
            // Enter or Space.
            if collapsed(size) {
                jump += go(to_px(s.restore.unwrap_or(initial)), &mut size, value);
            } else if self.collapsible.0 {
                jump += go(0.0, &mut size, value);
            } else if self.collapsible.1 {
                jump += go(room, &mut size, value);
            }
        }
        if resp.focused {
            let (less, more) = if self.horizontal { (Key::Left, Key::Right) } else { (Key::Up, Key::Down) };
            for (m, step) in [(Modifiers::NONE, 16.0), (Modifiers::SHIFT, 64.0)] {
                for (key, dir) in [(less, -1.0), (more, 1.0)] {
                    while ui.consume_key(m, key) {
                        // Out of the collapsed state, or into it at the limit.
                        let to = match size {
                            v if v <= 0.0 && dir > 0.0 => lo,
                            v if v >= room && dir < 0.0 => hi,
                            v if v <= lo + 0.5 && dir < 0.0 => 0.0,
                            v if v >= hi - 0.5 && dir > 0.0 => room,
                            v => (v + dir * step).clamp(lo, hi.max(lo)),
                        };
                        jump += go(to, &mut size, value);
                    }
                }
            }
            for (key, to) in [(Key::Home, lo), (Key::End, hi)] {
                if ui.consume_key(Modifiers::NONE, key) {
                    jump += go(to, &mut size, value);
                }
            }
        }
        if !collapsed(size) && rect.is_some() {
            s.restore = Some(*value);
        }
        if jump != 0.0 {
            let (now, v) = (ui.animate(off_id, elastic, Spring::SNAPPY), ui.velocity(off_id));
            ui.set_animation(off_id, now + jump);
            ui.impulse(off_id, v);
        }
        let off = ui.animate(off_id, elastic, if elastic != 0.0 { Spring::TIGHT } else { Spring::new(0.34, 0.84) });
        let shown = (size + off).clamp(0.0, room.max(0.0));
        (s.value, s.ready) = (*value, true);
        ui.set_state(id, s);

        // --- Look
        let t = ui.theme();
        if resp.hovered || resp.pressed {
            ui.set_cursor(if self.horizontal { CursorIcon::ResizeH } else { CursorIcon::ResizeV });
        }
        let share = if room > 0.0 { size / room } else { value.clamp(0.0, 1.0) };
        ui.describe(bar_id, Semantics::new(Role::Slider, &*self.label).value(format!("{:.0}%", share * 100.0)));
        let hot = ui.animate_bool(bar_id.with("hover"), resp.hovered || resp.pressed || resp.focus_visible, Spring::SNAPPY).max(0.0);
        let held = ui.animate_bool(bar_id.with("press"), resp.pressed, Spring::SNAPPY).max(0.0);
        let shut = ui.animate_bool(bar_id.with("shut"), collapsed(size) && rect.is_some(), Spring::SNAPPY).max(0.0);
        // The handle comes to the pointer along the divider.
        let across = |r: Rect| if self.horizontal { (r.y, r.h) } else { (r.x, r.w) };
        let (a0, a1) = across(resp.rect);
        let middle = a0 + a1 * 0.5;
        let reach = (a1 * 0.5 - 40.0 * scale).max(0.0);
        let near = match resp.pointer {
            Some(p) if resp.hovered || resp.pressed => (if self.horizontal { p.y } else { p.x }).clamp(middle - reach, middle + reach) - middle,
            _ => 0.0,
        };
        let slide = ui.animate(bar_id.with("slide"), near, Spring::new(0.3, 0.8));

        let (horizontal, line, ring) = (self.horizontal, self.line, resp.focus_visible);
        let at_start = size < room * 0.5;
        ui.add(Node::new(id, self.style.clone()), |ui| {
            let known = rect.is_some();
            let least = (lo, min.1 * k);
            pane(ui, id.with("first"), horizontal, known.then_some(shown), if self.pixels { None } else { Some(value.clamp(0.0, 1.0)) }, least.0, true, *value, first);

            let style = if horizontal { Style::column().width(bar) } else { Style::row().height(bar) };
            let node = Node::new(bar_id, style.shrink(0.0)).raised().paint(move |p, r| {
                // Closed, it keeps clear of the edge it stands at.
                let clear = shut * if at_start { 3.0 } else { -3.0 } * scale;
                let c = r.center() + if horizontal { vec2(clear, slide) } else { vec2(slide, clear) };
                let px = 1.0 / p.scale_factor();
                let size = |thick: f32, long: f32| if horizontal { vec2(thick, long) } else { vec2(long, thick) };
                if line {
                    let c = t.separator;
                    let edge = Rect::from_center_size(r.center(), if horizontal { vec2(px, r.h) } else { vec2(r.w, px) });
                    let clear = c.with_alpha(0.0);
                    // Fades out at both ends.
                    let half = |r: Rect, first: bool| if horizontal {
                        Rect { h: r.h * 0.5, y: if first { r.y } else { r.y + r.h * 0.5 }, ..r }
                    } else {
                        Rect { w: r.w * 0.5, x: if first { r.x } else { r.x + r.w * 0.5 }, ..r }
                    };
                    let fill = |a, b| if horizontal { Fill::vertical(a, b) } else { Fill::horizontal(a, b) };
                    let strong = c.fade(1.0 + 0.8 * hot);
                    p.rect(half(edge, true), 0.0, fill(clear, strong));
                    p.rect(half(edge, false), 0.0, fill(strong, clear));
                }
                let long = ((28.0 + 18.0 * hot + 10.0 * held) * scale).min((if horizontal { r.h } else { r.w }) * 0.8);
                let thick = (3.5 + 5.5 * hot + 1.5 * held) * scale;
                let body = Rect::from_center_size(c, size(lerp(thick, 14.0 * scale, shut), lerp(long, 44.0 * scale, shut)));
                let solid = hot.max(shut).min(1.0);
                p.rect(body, 1.0e4, t.text_tertiary.lerp(t.accent, held.min(1.0)).fade(0.75 * (1.0 - 0.75 * solid) + 0.35 * held.min(1.0)));
                if solid > 0.0 {
                    let mut g = t.glass_control;
                    g.glow += 0.3;
                    p.glass(body, 1.0e4, &g, GlassState { amount: solid, touch: None });
                }
                if shut > 0.02 {
                    let icon = icons::CHEVRON_RIGHT;
                    let turn = match (horizontal, at_start) {
                        (true, true) => 0.0,
                        (true, false) => FRAC_PI_2 * 2.0,
                        (false, true) => FRAC_PI_2,
                        (false, false) => -FRAC_PI_2,
                    };
                    p.icon_rotated(icon, body.centered_square(13.0 * scale), t.text.fade(shut.min(1.0) * 0.85), turn);
                }
                if ring {
                    focus_ring(p, body.expand(-1.0), 1.0e4, t.focus);
                }
            });
            ui.leaf(node);

            let rest = room - shown;
            pane(ui, id.with("second"), horizontal, known.then_some(rest), if self.pixels { None } else { Some(1.0 - value.clamp(0.0, 1.0)) }, least.1, false, 0.0, second);
        });
        resp
    }
}

/// One side. Below its least size the content keeps that size and slides out of view,
/// instead of being squeezed.
#[allow(clippy::too_many_arguments)]
fn pane<R>(ui: &mut Ui, id: Id, horizontal: bool, size: Option<f32>, share: Option<f32>, least: f32, first: bool, px: f32, f: impl FnOnce(&mut Ui) -> R) {
    let main = |s: Style, v: Len| if horizontal { s.width(v) } else { s.height(v) };
    let base = Style::column();
    let style = match (size, share) {
        (Some(v), _) if first => main(base, Len::Px(v)).shrink(0.0),
        // The second pane takes the rest, also while the first frame is being laid out.
        (Some(_), _) => base.grow(1.0),
        (None, Some(k)) => base.grow(k.max(0.001)),
        (None, None) if first => main(base, Len::Px(px.max(0.0))).shrink(0.0),
        (None, None) => base.grow(1.0),
    };
    let short = size.is_some_and(|v| v < least - 0.5);
    let gone = size.is_some_and(|v| v < 0.5);
    let mut node = Node::new(id, style);
    let mut inner = Node::new(id.with("content"), Style::column().grow(1.0));
    if short {
        let v = size.unwrap_or(0.0);
        node = node.clip(0.0).clip_bleed(if horizontal { 0.0 } else { 24.0 }, if horizontal { 24.0 } else { 0.0 });
        let fade = 14.0 * row_scale(ui);
        node = node.clip_fade(match (horizontal, first) {
            (true, true) => Edges::new(fade, 0.0, 0.0, 0.0),
            (true, false) => Edges::new(0.0, 0.0, fade, 0.0),
            (false, true) => Edges::new(0.0, fade, 0.0, 0.0),
            (false, false) => Edges::new(0.0, 0.0, 0.0, fade),
        });
        let keep = main(Style::column(), Len::Px(least)).shrink(0.0);
        let keep = if horizontal { keep.grow(1.0) } else { keep };
        let slide = if first { v - least } else { 0.0 };
        let k = (v / least.max(1.0)).clamp(0.0, 1.0);
        inner = Node::new(id.with("content"), keep)
            .offset(if horizontal { vec2(slide, 0.0) } else { vec2(0.0, slide) })
            .opacity(((k - 0.1) / 0.6).clamp(0.0, 1.0))
            .inert(k < 0.4);
    }
    ui.add(node, |ui| {
        if !gone {
            ui.add(inner, |ui| ui.with_scope(id, f));
        }
    });
}
