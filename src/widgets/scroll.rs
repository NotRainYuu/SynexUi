//! Scrolling.

use super::{focus_ring, list::row_scale, styled};
use crate::anim::Spring;
use crate::color::Color;
use crate::geom::{Edges, Radii, Vec2, rect, vec2};
use crate::id::Id;
use crate::input::{Key, Modifiers};
use crate::paint::ClipSpec;
use crate::style::{Len, Style};
use crate::ui::{Node, Response, Role, Semantics, Sense, Ui};
use std::sync::Arc;

#[derive(Clone, Copy, Debug, Default)]
struct ScrollState {
    /// Where the content is heading; the drawn position springs after it.
    target: Vec2,
    /// Where it was drawn last.
    at: Vec2,
    /// The furthest it could go in the last frame.
    max: Vec2,
    /// Time of the last movement, for hiding the bars.
    moved: f64,
    /// How much higher the content gets in this frame, which `max` does not know yet.
    grown: f32,
    /// A bar is held by the pointer or a finger is on the content, so it follows more closely.
    held: bool,
}

impl ScrollState {
    fn spring(&self) -> Spring {
        if self.held { Spring::new(0.05, 1.0) } else { Spring::new(0.22, 1.0) }
    }
}

/// An area whose content can be larger than itself. Scrolls smoothly, with bars
/// that float over the content and fade away.
///
/// Page Up, Page Down, Home and End scroll the area around the keyboard focus or under the
/// pointer, unless a widget uses them. An area with nothing inside that could have the focus,
/// a long text for example, takes it itself.
///
/// It takes the room that is left in a column. With a [height](crate::style::Styled::height) in pixels it is
/// exactly that high; use [`min_height`](crate::style::Styled::min_height) for one that may grow.
///
/// Everything in it is built and laid out in every frame, also what cannot be seen. For
/// thousands of rows use [`VirtualList`](super::VirtualList), which builds only those in view.
pub struct ScrollArea {
    style: Style,
    inner: Style,
    horizontal: bool,
    vertical: bool,
    radius: f32,
    id: Option<Id>,
    stick_to_end: bool,
    show_bars: bool,
    sticky: f32,
    /// The same at the left.
    side: f32,
    label: Arc<str>,
    stop: bool,
    /// The wheel alone does not move it.
    sideways_only: bool,
}
styled!(ScrollArea);

impl Default for ScrollArea {
    fn default() -> Self {
        ScrollArea::vertical()
    }
}

impl ScrollArea {
    pub fn vertical() -> Self {
        ScrollArea {
            style: Style::column().grow(1.0),
            inner: Style::column().gap(10.0).designed(),
            horizontal: false,
            vertical: true,
            radius: 0.0,
            id: None,
            stick_to_end: false,
            show_bars: true,
            sticky: 0.0,
            side: 0.0,
            label: "Scroll area".into(),
            stop: true,
            sideways_only: false,
        }
    }
    pub fn horizontal() -> Self {
        ScrollArea {
            style: Style::row(),
            inner: Style::row().gap(10.0).designed(),
            horizontal: true,
            vertical: false,
            ..ScrollArea::vertical()
        }
    }
    pub fn both() -> Self {
        ScrollArea { horizontal: true, ..ScrollArea::vertical() }
    }
    /// Arrange the content; padding belongs here so it scrolls along.
    pub fn content(mut self, f: impl FnOnce(Style) -> Style) -> Self {
        self.inner = f(self.inner);
        self
    }
    /// Round the corners that cut off the content.
    pub fn radius(mut self, r: f32) -> Self {
        self.radius = r;
        self
    }
    pub fn id(mut self, id: Id) -> Self {
        self.id = Some(id);
        self
    }
    /// Keep showing the end when content is added there, as in a chat or a log.
    pub fn stick_to_end(mut self) -> Self {
        self.stick_to_end = true;
        self
    }
    pub fn hide_bars(mut self) -> Self {
        self.show_bars = false;
        self
    }
    /// The content keeps something `height` tall at the top of the view, such as a table
    /// header: nothing fades out there, the bar starts below it, and what gets the
    /// focus is scrolled clear of it.
    pub fn sticky_top(mut self, height: f32) -> Self {
        self.sticky = if height.is_finite() { height.max(0.0) } else { 0.0 };
        self
    }

    /// The same for something `width` wide at the left, such as the first column of a table.
    pub(crate) fn sticky_left(mut self, width: f32) -> Self {
        self.side = width;
        self
    }

    /// What screen readers call the area when it has the focus itself.
    pub fn label(mut self, text: impl Into<Arc<str>>) -> Self {
        self.label = text.into();
        self
    }
    /// Leave the wheel to the page around it, unless it moves sideways or Shift is held.
    pub(crate) fn sideways_only(mut self) -> Self {
        self.sideways_only = true;
        self
    }
    /// Never take the focus, for a list that is moved through from somewhere else.
    pub(crate) fn no_focus(mut self) -> Self {
        self.stop = false;
        self
    }

    pub fn show<R>(mut self, ui: &mut Ui, f: impl FnOnce(&mut Ui) -> R) -> R {
        crate::widgets::dressed!(self, ui, show(f));
        let id = self.id.unwrap_or_else(|| ui.make_id("scroll"));
        let view = ui.rect_of(id).unwrap_or_default().size();
        let content = ui.content_size_of(id);
        let max = (content - view).max(Vec2::ZERO);
        let max = vec2(if self.horizontal { max.x } else { 0.0 }, if self.vertical { max.y } else { 0.0 });
        // With nothing inside that takes the focus, the keyboard could not get here.
        let stop = self.stop && !ui.takes_focus(id) && max.x.max(max.y) > 0.5 && ui.focusable_in(id).is_empty();
        let resp = ui.interact(id, if stop { Sense::SCROLL | Sense::FOCUS } else { Sense::SCROLL });
        if stop {
            ui.describe(id, Semantics::new(Role::Group, &*self.label));
        }

        let mut style = self.style.clone().overflow_scroll(self.horizontal, self.vertical);
        if !ui.parent_is_row() && style.has_fixed_height() {
            style = style.grow(0.0);
        }
        // Give way to neighbours when space is short, unless a size was asked for.
        let fixed = if self.vertical { !style.t.size.height.is_auto() } else { !style.t.size.width.is_auto() };
        if !fixed && style.t.flex_shrink == 1.0 {
            style = style.shrink(1.0e4);
        }
        let mut inner = self.inner.clone().scaled(row_scale(ui)).shrink(0.0);
        if self.vertical && !self.horizontal {
            inner = inner.width(Len::FULL);
        }
        let mut node = Node::new(id, style);
        if stop && resp.focus_visible {
            let (c, radius) = (ui.theme().focus, self.radius);
            node = node.paint_over(move |p, r| focus_ring(p, r.expand(-4.0), (radius - 4.0).max(10.0), c));
        }
        ui.add(node, |ui| {
            // The content comes first, so that scroll areas inside it get the wheel first.
            let out = ui.add(Node::new(id.with("content"), inner), |ui| ui.with_scope(id, f));
            let (at, bars) = self.update(ui, id, &resp, view, max, stop && resp.focused);

            // Fade only where there is more to see.
            let soft = 16.0 * row_scale(ui);
            let fade = |hidden: f32| hidden.clamp(0.0, soft);
            // At an end nothing is cut off, and neither is the shadow of what stands there.
            let end = |hidden: f32| 64.0 * (1.0 - hidden / soft).clamp(0.0, 1.0);
            let (x, y) = (if self.horizontal { [end(at.x), end(max.x - at.x)] } else { [end(0.0); 2] }, if self.vertical { [end(at.y), end(max.y - at.y)] } else { [end(0.0); 2] });
            let node = ui.current_node();
            node.scroll = at;
            node.clip = Some(ClipSpec {
                radii: Radii::all(self.radius),
                fade: Edges::new(if self.side > 0.0 { 0.0 } else { fade(at.x) }, if self.sticky > 0.0 { 0.0 } else { fade(at.y) }, fade(max.x - at.x), fade(max.y - at.y)),
                bleed: Edges::new(x[0], y[0], x[1], y[1]),
            });

            let color = if ui.theme().is_dark() { Color::white(0.42) } else { Color::black(0.38) };
            for (vertical, visible, grow) in bars {
                let (m, v, pos) = if vertical { (max.y, view.y, at.y) } else { (max.x, view.x, at.x) };
                let (start, len) = self.track(v, vertical);
                let size = thumb(len, v, m);
                let start = start + (len - size) * (pos / m).clamp(0.0, 1.0);
                let (x, y, w, h) = if vertical { (view.x - 11.0, start, 9.0, size) } else { (start, view.y - 11.0, size, 9.0) };
                let c = color.fade((visible + grow).min(1.0));
                let style = Style::row().size(w, h).absolute(Some(x), Some(y), None, None);
                // They scroll along, so add the offset back. Only when drawing: the layout would
                // count them as content, and that could then not get shorter at once.
                ui.leaf(Node::new(id.with(("bar", vertical)), style).offset(at).raised().paint(move |p, r| {
                    let thin = 5.0 + 3.0 * grow;
                    let b = if vertical { rect(r.right() - thin, r.y, thin, r.h) } else { rect(r.x, r.bottom() - thin, r.w, thin) };
                    p.rect(b, thin * 0.5, c);
                }));
            }
            out
        })
    }

    /// Where the way of a scroll bar begins and how long it is. It keeps clear of rounded
    /// corners, which would cut the bar off, and of what stays at the top.
    fn track(&self, view: f32, vertical: bool) -> (f32, f32) {
        let end = (self.radius * 0.6).max(4.0);
        let stays = if vertical { self.sticky } else { self.side };
        let start = if stays > 0.0 { (stays.min(view * 0.5) + 4.0).max(end) } else { end };
        (start, (view - start - end).max(0.0))
    }

    /// Handle input. Returns the offset to draw at and, for each bar, whether it is the
    /// vertical one, how visible it is and how much it is widened. `arrows`: the area itself
    /// has the keyboard focus.
    fn update(&self, ui: &mut Ui, id: Id, resp: &Response, view: Vec2, max: Vec2, arrows: bool) -> (Vec2, Vec<(bool, f32, f32)>) {
        let mut s: ScrollState = ui.state(id);
        let max = max + vec2(0.0, std::mem::take(&mut s.grown));
        let known = view != Vec2::ZERO;
        if self.stick_to_end && s.target.y >= s.max.y - 2.0 {
            s.target.y = max.y;
        }
        let before = s.target;

        let mut wheel = ui.wheel_over(id);
        let finger = ui.finger_on(id);
        // Shift turns the wheel sideways; so does an area that only goes sideways.
        if finger.is_none() && self.horizontal && wheel.x == 0.0 && (!(self.vertical || self.sideways_only) || ui.modifiers().shift) {
            wheel = vec2(wheel.y, 0.0);
        }
        // Take only what this area can use, so an outer one scrolls at the end.
        let can = |d: f32, at: f32, max: f32| (d > 0.0 && at > 0.0) || (d < 0.0 && at < max);
        let (ux, uy) = (can(wheel.x, s.target.x, max.x), can(wheel.y, s.target.y, max.y));
        if ux {
            s.target.x -= wheel.x;
        }
        if uy {
            s.target.y -= wheel.y;
        }
        if ux || uy {
            ui.take_wheel(true, true);
        }
        if self.vertical && max.y > 0.0 {
            let page = (view.y * 0.9).max(40.0);
            let mut go = |d: f32| s.target.y = (s.target.y + d).clamp(0.0, max.y);
            for key in ui.scroll_keys(id) {
                go(match key {
                    Key::PageDown => page,
                    Key::PageUp => -page,
                    Key::Home => -f32::MAX,
                    _ => f32::MAX,
                });
            }
            let keys = [(Modifiers::NONE, Key::Down, 48.0), (Modifiers::NONE, Key::Up, -48.0), (Modifiers::NONE, Key::Space, page), (Modifiers::SHIFT, Key::Space, -page)];
            for (mods, key, d) in keys {
                if arrows && ui.consume_key(mods, key) {
                    go(d);
                }
            }
        }
        for (key, d) in [(Key::Right, 48.0), (Key::Left, -48.0)] {
            if arrows && max.x > 0.0 && ui.consume_key(Modifiers::NONE, key) {
                s.target.x = (s.target.x + d).clamp(0.0, max.x);
            }
        }
        if let Some(to) = ui.state::<Option<Vec2>>(id.with("goto")) {
            s.target = to;
            ui.set_state(id.with("goto"), None::<Vec2>);
        }
        if let Some(r) = ui.reveal_in(id) {
            // Move as little as possible, with some room around it.
            let nudge = |lo: f32, hi: f32, view_lo: f32, view_hi: f32| {
                if lo < view_lo { lo - view_lo } else if hi > view_hi { (hi - view_hi).min(lo - view_lo) } else { 0.0 }
            };
            let v = resp.rect;
            let room = 12.0;
            let top = v.y + self.sticky.min(v.h * 0.5);
            // Something in the part that stays is always in view.
            let stays = r.y >= v.y - 0.5 && r.bottom() <= top + 0.5;
            let down = if stays { 0.0 } else { nudge(r.y - room, r.bottom() + room, top, v.bottom()) };
            let left = v.x + self.side;
            // Under it nothing can be seen; what can be seen is part of it.
            let stays = self.side > 0.0 && r.right() <= left + 0.5 && ui.reveals_seen();
            let across = if stays { 0.0 } else { nudge(r.x - room, r.right() + room, left, v.right()) };
            s.target = s.at + vec2(across, down);
        }

        let mut bars = Vec::new();
        let mut held = finger == Some(true);
        for (vertical, on) in [(true, self.vertical), (false, self.horizontal)] {
            let (m, v) = if vertical { (max.y, view.y) } else { (max.x, view.x) };
            if !on || m <= 0.5 || !self.show_bars {
                continue;
            }
            let bid = id.with(("bar", vertical));
            let bar = ui.interact(bid, Sense::DRAG);
            if bar.dragged {
                let (_, len) = self.track(v, vertical);
                let k = m / (len - thumb(len, v, m)).max(1.0);
                if vertical {
                    s.target.y += bar.drag_delta.y * k;
                } else {
                    s.target.x += bar.drag_delta.x * k;
                }
            }
            held |= bar.pressed;
            if bar.pressed || bar.hovered {
                s.moved = ui.time();
            }
            bars.push((vertical, 0.0, ui.animate_bool(bid.with("wide"), bar.hovered || bar.pressed, Spring::SMOOTH)));
        }

        if known {
            s.target = s.target.max(Vec2::ZERO).min(max);
            s.max = max;
        }
        if s.target != before || !known {
            s.moved = ui.time();
        }
        let idle = (ui.time() - s.moved) as f32;
        s.held = held;
        let spring = s.spring();
        let at = vec2(ui.animate(id.with("x"), s.target.x, spring), ui.animate(id.with("y"), s.target.y, spring));
        // Content that just shrank must not leave a hole while the spring catches up.
        s.at = if known { at.max(Vec2::ZERO).min(max) } else { at };
        const SHOWN: f32 = 1.0;
        let visible = ui.animate_bool(id.with("bars"), idle < SHOWN, Spring::SMOOTH);
        // Without room, as in a window that starts hidden, the time to show them has not begun.
        if known && idle < SHOWN && !bars.is_empty() {
            ui.request_repaint_after(SHOWN - idle + 0.01);
        }
        bars.iter_mut().for_each(|b| b.1 = visible);
        ui.set_state(id, s);
        (s.at, bars)
    }
}

/// Length of the handle of a scroll bar.
fn thumb(track: f32, view: f32, hidden: f32) -> f32 {
    (track * view / (view + hidden)).max(28.0).min(track)
}

impl Ui {
    /// A vertical scroll area that fills the free space.
    pub fn scroll<R>(&mut self, f: impl FnOnce(&mut Ui) -> R) -> R {
        ScrollArea::vertical().show(self, f)
    }
    /// How far an area is scrolled right now.
    pub fn scroll_offset(&mut self, area: Id) -> Vec2 {
        self.state::<ScrollState>(area).at
    }
    /// Where an area will be drawn in this frame. Content that builds only what can be seen
    /// asks for it, because the area itself moves only after its content was built.
    pub(crate) fn scroll_now(&mut self, area: Id) -> Vec2 {
        let s: ScrollState = self.state(area);
        let at = vec2(self.animate(area.with("x"), s.target.x, s.spring()), self.animate(area.with("y"), s.target.y, s.spring()));
        at.max(Vec2::ZERO).min(s.max)
    }
    /// Move an area along with its content at once, after something above the view changed
    /// its height. What is on screen stays where it is, also in the middle of a motion.
    pub(crate) fn scroll_shift(&mut self, area: Id, by: f32) {
        let mut s: ScrollState = self.state(area);
        let y = area.with("y");
        let (now, v) = (self.animate(y, s.target.y, s.spring()), self.velocity(y));
        s.target.y += by;
        s.at.y += by;
        s.max.y += by;
        s.grown += by;
        self.set_state(area, s);
        self.set_animation(y, now + by);
        self.impulse(y, v);
    }
    /// Move an area on by some way, smoothly and not past its ends.
    pub(crate) fn scroll_by(&mut self, area: Id, by: Vec2) {
        let s: ScrollState = self.state(area);
        self.scroll_to(area, (s.target + by).max(Vec2::ZERO).min(s.max));
    }
    /// Heights in or below the view were only guessed and turned out different, by `seen` in the
    /// last frame already and by `new` from now on. Somebody who went to the end stays there.
    pub(crate) fn scroll_grow(&mut self, area: Id, seen: f32, new: f32) {
        let mut s: ScrollState = self.state(area);
        if s.max.y > 0.0 && s.target.y >= s.max.y - 1.0 {
            s.target.y += seen + new;
        }
        s.max.y += seen + new;
        s.grown += new;
        self.set_state(area, s);
    }
    /// Scroll an area to an offset, smoothly.
    pub fn scroll_to(&mut self, area: Id, offset: Vec2) {
        self.set_state(area.with("goto"), Some(offset));
        self.request_repaint();
    }
}
