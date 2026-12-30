//! Sheets: panels that slide in from an edge of the window and follow the hand.

use super::dialog::{DialogText, FocusTrail, Modal, close_button, dialog_header, is_inside, smoothstep, with_footer};
use super::list::row_scale;
use super::ScrollArea;
use crate::anim::Spring;
use crate::geom::{Radii, Rect, Vec2, vec2};
use crate::icons::Icon;
use crate::id::Id;
use crate::input::{CursorIcon, Key, Modifiers};
use crate::paint::GlassState;
use crate::style::{Align, Justify, Len, Style};
use crate::ui::{Node, Placement, Role, Semantics, Sense, Ui};
use std::sync::Arc;

/// A side of the window.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Edge {
    Left,
    Right,
    Top,
    #[default]
    Bottom,
}

impl Edge {
    fn is_side(self) -> bool {
        matches!(self, Edge::Left | Edge::Right)
    }
    /// Unit vector from the edge into the window.
    fn inwards(self) -> Vec2 {
        match self {
            Edge::Left => vec2(1.0, 0.0),
            Edge::Right => vec2(-1.0, 0.0),
            Edge::Top => vec2(0.0, 1.0),
            Edge::Bottom => vec2(0.0, -1.0),
        }
    }
}

/// How fast something was dragged at the end.
#[derive(Clone, Debug, Default)]
pub(crate) struct DragSpeed(Vec<(f64, f32)>);

impl DragSpeed {
    pub fn push(&mut self, now: f64, at: f32) {
        self.0.retain(|(t, _)| now - t < 0.1);
        self.0.push((now, at));
    }
    /// Pixels per second; 0 after resting for a moment.
    pub fn end(&mut self, now: f64) -> f32 {
        let samples = std::mem::take(&mut self.0);
        let recent = || samples.iter().filter(|(t, _)| now - t < 0.1);
        match (recent().next(), recent().next_back()) {
            (Some((t0, a)), Some((t1, b))) if t1 - t0 > 0.004 => (b - a) / (t1 - t0) as f32,
            _ => 0.0,
        }
    }
}

/// Gives way less and less, never more than `limit`.
pub(crate) fn rubber_band(over: f32, limit: f32) -> f32 {
    let x = over.max(0.0);
    limit * x / (x + limit * 1.8).max(1e-3)
}

#[derive(Clone, Default)]
struct SheetState {
    /// Drawn while closing, too.
    shown: bool,
    open: bool,
    /// What had the focus inside when a modeless sheet closed in the last frame.
    inner: Option<Id>,
    detent: usize,
    /// Size with all of the content in view.
    natural: Option<f32>,
    /// How far it reached into the window in the last frame.
    reach: f32,
    /// How far it wants to reach.
    rest: f32,
    /// The scale of the theme, and in how many frames the sizes still take on a new one.
    scale: (f32, u8),
    /// Where the hand would have it.
    held: f32,
    speed: DragSpeed,
}

/// A floating panel that slides in from an edge.
///
/// Drag it by its handle or header: it follows the pointer, closes when it is thrown or
/// pulled back far enough, gives way like rubber in the other direction and snaps to
/// the nearest of its [`detents`](Sheet::detents). Call `show` in every frame, also while
/// it is closed, so that it can slide out. [`Ui::dialog_footer`] works inside.
///
/// ```no_run
/// # use synex_ui::prelude::*;
/// # fn demo(ui: &mut Ui, open: &mut bool) {
/// Sheet::new(Edge::Bottom)
///     .title("Queue")
///     .detents([Len::Pct(0.4), Len::Pct(0.9)])
///     .show(ui, open, |ui| ui.label("Next up"));
/// # }
/// ```
pub struct Sheet {
    edge: Edge,
    text: DialogText,
    icon: Option<Icon>,
    detents: Vec<Len>,
    breadth: Option<f32>,
    margin: f32,
    modal: bool,
    dismissable: bool,
    close: Option<bool>,
    handle: bool,
    content: Style,
    id: Option<Id>,
    material: Option<std::rc::Rc<crate::material::Material>>,
}

impl Sheet {
    /// A sheet that comes in from this side of the window.
    pub fn new(edge: Edge) -> Self {
        Sheet {
            edge,
            text: DialogText::default(),
            icon: None,
            detents: Vec::new(),
            breadth: None,
            margin: 12.0,
            modal: true,
            dismissable: true,
            close: None,
            handle: true,
            content: Style::column().gap(12.0).designed(),
            id: None,
            material: None,
        }
    }
    /// Shown at the top, next to the close button.
    pub fn title(mut self, t: impl Into<Arc<str>>) -> Self {
        self.text.title = t.into();
        self
    }
    /// A quieter line below the title.
    pub fn subtitle(mut self, t: impl Into<Arc<str>>) -> Self {
        self.text.subtitle = Some(t.into());
        self
    }
    /// Shown before the title.
    pub fn icon(mut self, i: Icon) -> Self {
        self.icon = Some(i);
        self
    }
    /// How far it reaches into the window. Sheets at the sides are 340 pixels wide, those at
    /// the top and bottom as high as their content unless set.
    pub fn size(self, s: impl Into<Len>) -> Self {
        self.detents([s])
    }
    /// Several sizes to snap to, smallest first: pixels, a fraction of the window
    /// ([`Len::Pct`]) or the size of the content ([`Len::Auto`]).
    pub fn detents<T: Into<Len>>(mut self, sizes: impl IntoIterator<Item = T>) -> Self {
        self.detents = sizes.into_iter().map(Into::into).collect();
        self
    }
    /// Sheets at the top and bottom are never wider than this. 640 unless set.
    pub fn max_breadth(mut self, w: f32) -> Self {
        self.breadth = w.is_finite().then(|| w.max(120.0));
        self
    }
    /// Distance from the edges of the window. 12 unless set.
    pub fn margin(mut self, m: f32) -> Self {
        self.margin = if m.is_finite() { m.max(0.0) } else { 12.0 };
        self
    }
    /// Leave the rest of the window usable instead of dimming it.
    pub fn modeless(mut self) -> Self {
        self.modal = false;
        self
    }
    /// Whether dragging it out, Escape and clicks outside close it. Clicks outside never close a
    /// `modeless` one.
    pub fn dismissable(mut self, on: bool) -> Self {
        self.dismissable = on;
        self
    }
    /// The round button in the corner. Unless set it is shown when there is a title or an icon
    /// and the sheet can be dismissed.
    pub fn close_button(mut self, on: bool) -> Self {
        self.close = Some(on);
        self
    }
    /// The small bar to drag it by. A click on it, or the arrow keys, goes to the next of the
    /// `detents`. On unless set.
    pub fn handle(mut self, on: bool) -> Self {
        self.handle = on;
        self
    }
    /// Arrange the content, for example `.content(|s| s.gap(20.0))`.
    pub fn content(mut self, f: impl FnOnce(Style) -> Style) -> Self {
        self.content = f(self.content);
        self
    }
    /// See [`Dialog::id`](super::Dialog::id).
    pub fn id(mut self, id: Id) -> Self {
        self.id = Some(id);
        self
    }

    /// Make it, and what is in it, of another material than the rest. See
    /// [`Styled::material`](crate::style::Styled::material).
    pub fn material(mut self, m: impl Into<crate::material::Material>) -> Self {
        self.material = Some(std::rc::Rc::new(m.into()));
        self
    }
    /// Returns `None` while nothing is drawn.
    pub fn show<R>(mut self, ui: &mut Ui, open: &mut bool, f: impl FnOnce(&mut Ui) -> R) -> Option<R> {
        crate::widgets::dressed!(self.material, self, ui, show(open, f));
        self.build(ui, open, None, f)
    }
    /// Like [`Sheet::show`], with the index of the current detent in your hands: read it, or
    /// change it to move the sheet.
    pub fn show_at<R>(mut self, ui: &mut Ui, open: &mut bool, detent: &mut usize, f: impl FnOnce(&mut Ui) -> R) -> Option<R> {
        crate::widgets::dressed!(self.material, self, ui, show_at(open, detent, f));
        self.build(ui, open, Some(detent), f)
    }

    fn build<R>(self, ui: &mut Ui, open: &mut bool, detent: Option<&mut usize>, f: impl FnOnce(&mut Ui) -> R) -> Option<R> {
        let id = self.id.unwrap_or_else(|| ui.make_id("sheet"));
        let (reach_id, slot) = (id.with("reach"), id.with("footer"));
        let k = row_scale(ui);
        let mut s: SheetState = ui.state(id);

        if self.modal && Modal::wants_out(ui, id, *open) {
            if self.dismissable {
                *open = false;
            } else {
                ui.impulse(reach_id, 900.0 * k);
            }
        }
        if !self.modal && self.dismissable && *open {
            // Escape belongs to a text field that is being edited beside the sheet.
            let busy = ui.focused().is_some_and(|f| {
                let field = ui.semantics().iter().any(|(i, s)| *i == f && s.role == Role::TextField);
                field && !is_inside(ui, f, id)
            });
            if !busy && !ui.escape_kept_beside(id) && ui.escape_pressed(id) {
                *open = false;
            }
        }
        let modal = self.modal.then(|| {
            let main = ui.focusable_in(slot).last().copied();
            Modal::begin(ui, id, *open, main)
        });
        // It leaves together with what it was opened in.
        let on = *open && !FocusTrail::is_leaving(ui, id);
        if ui.rect_of(id).is_none() {
            // The app may have stopped showing it without closing it.
            (s.shown, s.open) = (false, false);
        }
        if !self.modal {
            Modal::forget(ui, id);
            let inner = s.inner.take();
            if on {
                FocusTrail::here(ui, id);
            }
            if on && !s.open {
                match inner {
                    // The app does not let it close.
                    Some(f) => FocusTrail::resume(ui, id, f),
                    None => FocusTrail::begin(ui, id),
                }
            } else if !on && s.open {
                FocusTrail::close(ui, id);
                s.inner = ui.focused().filter(|f| is_inside(ui, *f, id));
                if s.inner.is_some() {
                    FocusTrail::end(ui, id);
                }
            }
        }
        if on && !s.shown {
            s = SheetState { shown: true, detent: s.detent, ..Default::default() };
            ui.set_animation(reach_id, 0.0);
        }
        if !s.shown {
            return None;
        }
        // The app may open it again at once, so it is still drawn in the frame in which it closes.
        let closing = std::mem::replace(&mut s.open, on) && !on;

        // --- Sizes ---
        let win = ui.window_size();
        let side = self.edge.is_side();
        let inwards = self.edge.inwards();
        let along = |v: Vec2| if side { v.x } else { v.y };
        let margin = self.margin.min(win.x.min(win.y) * 0.1);
        // The title bar of a frameless window stays free.
        let top = margin.max(ui.title_bar_height());
        let room = (along(win) - margin - if side { margin } else { top + 20.0 }).max(60.0);
        let (sheet, body) = (id.with("sheet"), id.with("body"));
        // The part around the scrolling content, and the content itself.
        let natural = match (ui.rect_of(sheet), ui.rect_of(body)) {
            (Some(a), Some(b)) if !side => Some(a.h - b.h + ui.content_size_of(body).y),
            _ => None,
        };
        // Every edge is rounded to whole pixels, so on the way the sum is now one and now another.
        // Following that, the sheet would never rest.
        let rounding = 3.1 / ui.scale_factor();
        s.natural = natural.map(|n| s.natural.filter(|old| *old > n && old - n < rounding).unwrap_or(n));
        let natural = s.natural;
        let resolve = |l: &Len| match *l {
            Len::Px(v) => Some(v),
            Len::Pct(v) => Some(v * along(win) - margin),
            Len::Auto if side => Some(340.0 * k),
            Len::Auto => natural,
        };
        let fallback = [if side { Len::Px(340.0 * k) } else { Len::Auto }];
        let detents = if self.detents.is_empty() { &fallback[..] } else { &self.detents[..] };
        let known = detents.iter().all(|d| resolve(d).is_some());
        let sizes: Vec<f32> = detents
            .iter()
            .map(|d| resolve(d).filter(|v| v.is_finite()).unwrap_or(0.0).clamp(60.0, room))
            .collect();
        let least = sizes.iter().copied().fold(f32::MAX, f32::min);
        let most = sizes.iter().copied().fold(0.0, f32::max);
        if let Some(d) = &detent {
            s.detent = **d;
        }
        s.detent = s.detent.min(sizes.len() - 1);

        // --- Dragging ---
        let (grip, header) = (id.with("handle"), id.with("header"));
        let several = sizes.len() > 1;
        let g = ui.interact(grip, if several { Sense::CLICK | Sense::DRAG } else { Sense::DRAG });
        let h = ui.interact(header, Sense::DRAG);
        let now = ui.time();
        let (started, dragged, stopped) = (g.drag_started || h.drag_started, g.dragged || h.dragged, g.drag_stopped || h.drag_stopped);
        if *open && (started || dragged || stopped) {
            if started {
                s.held = s.reach;
                s.speed = DragSpeed::default();
            }
            let d = g.drag_delta + h.drag_delta;
            s.held += d.x * inwards.x + d.y * inwards.y;
            s.speed.push(now, s.held);
            let at = if s.held > most {
                most + rubber_band(s.held - most, 56.0 * k)
            } else if s.held < least && !self.dismissable {
                least - rubber_band(least - s.held, 56.0 * k)
            } else {
                s.held.max(0.0)
            };
            ui.set_animation(reach_id, at);
            s.reach = at;
            if stopped {
                let v = s.speed.end(now).clamp(-6000.0, 6000.0);
                // Where it would come to rest by itself.
                let goal = s.held + v * 0.16;
                if self.dismissable && goal < least * 0.55 {
                    *open = false;
                } else {
                    let near = |i: &usize| (sizes[*i] - goal).abs();
                    s.detent = (0..sizes.len()).min_by(|a, b| near(a).total_cmp(&near(b))).unwrap_or(0);
                }
                ui.impulse(reach_id, if s.held > most { v * 0.2 } else { v });
            }
        } else if several {
            if g.clicked {
                s.detent = (s.detent + 1) % sizes.len();
            }
            if g.focused {
                let (more, less) = match self.edge {
                    Edge::Bottom => (Key::Up, Key::Down),
                    Edge::Top => (Key::Down, Key::Up),
                    Edge::Left => (Key::Right, Key::Left),
                    Edge::Right => (Key::Left, Key::Right),
                };
                if ui.consume_key(Modifiers::NONE, more) {
                    s.detent = (s.detent + 1).min(sizes.len() - 1);
                }
                if ui.consume_key(Modifiers::NONE, less) {
                    s.detent = s.detent.saturating_sub(1);
                }
            }
        }
        let rest = sizes[s.detent];
        // Another scale is not a motion: what is out in the window is as far out as before.
        if s.scale.0 != k {
            s.scale = (k, if s.scale.0 > 0.0 { 3 } else { 0 });
        }
        if s.scale.1 > 0 {
            // The size of the content follows in the frames after it.
            s.scale.1 -= 1;
            if known && s.rest > 0.0 && rest != s.rest {
                let v = ui.velocity(reach_id);
                s.reach *= rest / s.rest;
                ui.set_animation(reach_id, s.reach);
                ui.impulse(reach_id, v);
            }
            ui.request_repaint();
        }
        s.rest = if known { rest } else { 0.0 };
        if !dragged || !*open {
            let (goal, spring) = match (on && *open, known) {
                (true, true) => (rest, Spring::new(0.46, 0.80)),
                // The size of the content is known from the second frame on.
                (true, false) => (s.reach, Spring::SMOOTH),
                (false, _) => (0.0, Spring::new(0.34, 1.0)),
            };
            let before = s.reach;
            s.reach = ui.animate_from(reach_id, 0.0, goal, spring);
            if closing && s.reach <= 1.0 {
                s.reach = before;
                ui.request_repaint();
            }
        }
        if let Some(d) = detent {
            *d = s.detent;
        }
        let (reach, current) = (s.reach, s.detent);
        s.shown = on || reach > 1.0 || closing;
        let gone = !s.shown;
        ui.set_state(id, s);
        if gone {
            return None;
        }
        if !known {
            ui.request_repaint();
        }

        // --- Drawing ---
        let v = (reach / least).clamp(0.0, 1.0);
        let text = if *open {
            ui.set_state(id, self.text.clone());
            self.text
        } else {
            ui.state(id)
        };
        ui.describe(sheet, Semantics::new(Role::Dialog, &*text.title));
        if self.modal {
            // Clicks that miss everything inside must not reach the backdrop.
            ui.interact(sheet, Sense::TAP);
        }

        let root = if side { Style::row().align(Align::Stretch) } else { Style::column().align(Align::Center) };
        let root = root.padding((margin, top, margin, margin)).justify(if matches!(self.edge, Edge::Left | Edge::Top) { Justify::Start } else { Justify::End });
        let layer = match &modal {
            Some(m) => m.layer(ui, root, v, true),
            None => {
                let n = Node::new(id, root).overlay(Placement::Fill).priority(5).inert(!*open);
                if *open { n.dismissable() } else { n }
            }
        };
        let depth = modal.map_or(0.0, |m| m.depth);
        let length = reach.max(least);
        let style = Style::column().shrink(0.0);
        let style = if side {
            style.width(length)
        } else {
            let s = style.width(Len::FULL).max_width(self.breadth.unwrap_or(640.0 * k));
            if known { s.height(length) } else { s.max_height(room) }
        };
        // Until it is as large as its smallest size it does not grow but slide.
        let beside = if self.edge == Edge::Top { top } else { margin };
        let away = (least - reach).max(0.0) * (1.0 + (beside + 10.0) / least);
        let t = ui.theme();
        let mut glass = t.glass_overlay;
        glass.shadow_blur = 60.0;
        let radius = t.radius_xl;
        let n = Node::new(sheet, style)
            .glass(glass, radius, GlassState { amount: smoothstep(0.0, 0.3, v), touch: None })
            .opacity(if known { smoothstep(0.0, 0.08, v) } else { 0.0 })
            .offset(inwards * -away)
            .scale(1.0 - 0.05 * depth);

        let titled = !text.title.is_empty() || self.icon.is_some();
        let close = self.close.unwrap_or(titled && self.dismissable);
        let on_bar = ui.animate_bool(grip.with("hover"), g.hovered || g.pressed || h.pressed || g.focus_visible, Spring::SNAPPY);
        let held = ui.animate_bool(grip.with("held"), g.pressed || h.pressed, Spring::SNAPPY);
        if g.hovered || dragged {
            ui.set_cursor(if dragged { CursorIcon::Grabbing } else { CursorIcon::Grab });
        }
        if self.handle && several {
            ui.describe(grip, Semantics::new(Role::Button, "Resize").value(format!("{}/{}", current + 1, sizes.len())));
        }
        let (bar, focus) = (t.text_tertiary, g.focus_visible.then_some(t.focus));
        // A bar that gets longer and thinner while it is held.
        let bar = move |p: &mut crate::paint::Painter, r: Rect| {
            let (l, w) = ((38.0 + 10.0 * on_bar + 6.0 * held) * k, (5.0 - 1.0 * held) * k);
            let b = Rect::from_center_size(r.center(), if side { vec2(w, l) } else { vec2(l, w) });
            p.rect(b, Radii::PILL, bar.fade(0.8 + 0.5 * on_bar.clamp(0.0, 1.0)));
            if let Some(c) = focus {
                super::focus_ring(p, b, Radii::PILL, c);
            }
        };
        let handle = self.handle;
        let strip = move |ui: &mut Ui| {
            if handle && !side {
                ui.leaf(Node::new(grip, Style::row().height(22.0 * k).shrink(0.0)).paint(bar));
            }
        };
        let at_top = self.edge == Edge::Bottom;
        let bar_room = if handle && side { 10.0 * k } else { 0.0 };
        let (pad, close_to) = (22.0 * k, 4.0 * k);
        let content_style = {
            let top = if titled || (handle && at_top) { close_to } else { pad };
            let (l, r) = if self.edge == Edge::Right { (pad + bar_room, pad) } else { (pad, pad + bar_room) };
            self.content.scaled(k).padding((l, top, r, if handle && self.edge == Edge::Top { close_to } else { pad }))
        };
        let header_pad = if self.edge == Edge::Right { pad + bar_room } else { pad };
        let build = |ui: &mut Ui| {
            // Bottom up, so that the content can fill the footer although it comes first.
            let mut frame = Style::column().reverse().shrink(0.0);
            // Text must not wrap again and again while the glass is stretched sideways.
            frame = if side { frame.width(rest).height(Len::FULL) } else if known { frame.height(Len::FULL) } else { frame };
            ui.add(Node::new(id.with("frame"), frame), |ui| {
                let mut strip = Some(strip);
                if !at_top && let Some(s) = strip.take() {
                    s(ui);
                }
                ui.leaf(Node::new(slot, Style::column().shrink(0.0)));
                let area = ScrollArea::vertical().id(body).content(|_| content_style);
                let out = with_footer(ui, slot, |ui| ui.with_scope(id.with("scope"), |ui| area.show(ui, f)));
                if titled {
                    let above = if handle && at_top { 0.0 } else { 18.0 * k };
                    let right = if close { 58.0 * k } else { pad };
                    let style = Style::row().gap(12.0 * k).padding((header_pad, above, right, 10.0 * k)).min_height(above + 38.0 * k).shrink(0.0);
                    ui.add(Node::new(header, style), |ui| ui.with_scope(header, |ui| dialog_header(ui, &text, self.icon)));
                }
                if at_top && let Some(s) = strip.take() {
                    s(ui);
                }
                if close && close_button(ui, id.with("close"), 16.0 * k) {
                    *open = false;
                }
                out
            })
        };
        let align = if self.edge == Edge::Left { Justify::Start } else { Justify::End };
        Some(ui.add(layer, |ui| {
            ui.add(n, |ui| {
                let clip = if side { Style::row().align(Align::Stretch).justify(align) } else { Style::column() };
                let clip = Node::new(id.with("clip"), clip.height(if known || side { Len::FULL } else { Len::Auto })).clip(radius);
                let out = ui.add(clip, build);
                if handle && side {
                    let (l, r) = if self.edge == Edge::Left { (None, Some(0.0)) } else { (Some(0.0), None) };
                    ui.leaf(Node::new(grip, Style::row().width(20.0 * k).absolute(l, Some(0.0), r, Some(0.0))).paint(bar));
                }
                out
            })
        }))
    }
}
