//! Shows a new user around: one widget after the other in the light, with a card beside it.

use super::dialog::{Modal, smoothstep};
use super::list::row_scale;
use super::{Button, ScrollArea, styled};
use crate::anim::Spring;
use crate::color::Color;
use crate::geom::{Rect, Vec2, rect, vec2};
use crate::id::Id;
use crate::input::{Key, Modifiers};
use crate::paint::{GlassState, Painter};
use crate::style::{Style, Styled};
use crate::text::TextSpec;
use crate::ui::{Node, Role, Semantics, Sense, Side, Ui};
use std::sync::Arc;

/// Between the widget and the edge of the light, and from there to the card.
const AROUND: f32 = 6.0;
const GAP: f32 = 14.0;
/// The card keeps this distance from the edges of the window.
const EDGE: f32 = 12.0;

/// One stop of a [`Tour`].
#[derive(Clone)]
pub struct TourStep {
    target: Option<Id>,
    title: Arc<str>,
    text: Option<Arc<str>>,
    side: Side,
    radius: Option<f32>,
}

impl TourStep {
    /// Without a [`target`](TourStep::target) the card is in the middle of the window, for a
    /// welcome.
    pub fn new(title: impl Into<Arc<str>>) -> Self {
        TourStep { target: None, title: title.into(), text: None, side: Side::Bottom, radius: None }
    }
    /// The widget it is about: the `id` of its [`Response`](crate::ui::Response), or of a panel.
    /// It is scrolled into view. If it is not there, the card is in the middle.
    pub fn target(mut self, id: Id) -> Self {
        self.target = Some(id);
        self
    }
    pub fn text(mut self, s: impl Into<Arc<str>>) -> Self {
        self.text = Some(s.into());
        self
    }
    /// Where the card goes if there is room.
    pub fn side(mut self, s: Side) -> Self {
        self.side = s;
        self
    }
    /// Radius of the corners of the widget.
    pub fn radius(mut self, r: f32) -> Self {
        self.radius = Some(r);
        self
    }
}

/// How a [`Tour`] ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TourEnd {
    /// The user saw all of it.
    Finished,
    /// With the button or with Escape.
    Skipped,
}

/// Leads through the most important widgets of a window. The rest is dark and out of reach
/// meanwhile.
///
/// `step` is the stop it is at, counted from 0, and `None` while there is no tour. Call it in every
/// frame, after the widgets. Enter and the right arrow key go on, the left one goes back and Escape
/// leaves.
///
/// ```no_run
/// # use synex_ui::prelude::*;
/// # fn demo(ui: &mut Ui, tour: &mut Option<usize>, seen: &mut bool) {
/// let new = ui.button("New");
/// let search = ui.button("Search");
/// let end = Tour::new([
///     TourStep::new("Welcome").text("Two things you will need every day."),
///     TourStep::new("Start here").text("A new project.").target(new.id),
///     TourStep::new("Find anything").text("Or press Ctrl+F.").target(search.id).side(Side::Right),
/// ])
/// .show(ui, tour);
/// if end.is_some() {
///     *seen = true;
/// }
/// # }
/// ```
pub struct Tour {
    steps: Vec<TourStep>,
    id: Option<Id>,
    style: Style,
}
styled!(Tour);

#[derive(Clone, Copy, Default)]
struct TourState {
    /// The stop that is drawn, also while the tour fades out.
    at: usize,
    open: bool,
}

impl Tour {
    pub fn new(steps: impl IntoIterator<Item = TourStep>) -> Self {
        Tour { steps: steps.into_iter().collect(), id: None, style: Style::column().width(320.0).padding(18.0).gap(6.0).designed() }
    }
    pub fn id(mut self, id: Id) -> Self {
        self.id = Some(id);
        self
    }

    /// Returns how it ended, in the frame in which it does.
    pub fn show(mut self, ui: &mut Ui, step: &mut Option<usize>) -> Option<TourEnd> {
        super::dressed!(self, ui, show(step));
        let id = self.id.unwrap_or_else(|| ui.make_id("tour"));
        let (next, scroll) = (id.with("next"), id.with("scroll"));
        let count = self.steps.len();
        if count == 0 {
            *step = None;
        }
        let mut s: TourState = ui.state(id);
        let mut end = None;
        // A click beside the card is easily made, so it only shows where to go on.
        let escape = step.is_some() && ui.escape_pressed(id);
        if Modal::wants_out(ui, id, step.is_some()) {
            ui.impulse(id.with("nudge"), 0.5);
        }
        let modal = Modal::begin(ui, id, step.is_some(), Some(next));
        if ui.rect_of(id).is_none() {
            if !modal.open {
                return None;
            }
            // Left over from the last time, when it went away without closing.
            ui.set_animation(id.with("presence"), 0.0);
            s.open = false;
        }
        let v = ui.presence(id, modal.open, Spring::new(0.4, 0.9)).or(modal.closing.then_some(1.0))?;

        let mut to = step.map(|i| i.min(count - 1));
        if escape {
            (to, end) = (None, Some(TourEnd::Skipped));
        } else if let Some(i) = to.filter(|_| modal.top) {
            if ui.consume_key(Modifiers::NONE, Key::Right) {
                (to, end) = Self::after(i, count);
            } else if ui.consume_key(Modifiers::NONE, Key::Left) {
                to = Some(i.saturating_sub(1));
            }
        }
        let fresh = !s.open && to.is_some();
        if let Some(i) = to {
            if fresh || i != s.at {
                if let Some(t) = self.steps[i].target {
                    ui.scroll_into_view(t);
                }
                ui.set_animation(id.with("words"), 0.0);
                // The next text begins at its top.
                ui.set_animation(scroll.with("y"), 0.0);
                ui.scroll_to(scroll, Vec2::ZERO);
            }
            s.at = i;
        }
        let at = s.at.min(count.saturating_sub(1));
        s.open = to.is_some();
        ui.set_state(id, s);
        let stop = self.steps.get(at)?.clone();

        // --- The light ---
        let (t, k) = (ui.theme(), row_scale(ui));
        let win = ui.window_size();
        let place = stop.target.and_then(|t| ui.screen_rect(t)).filter(|r| !r.is_empty() && r.w.is_finite() && r.h.is_finite());
        // At the edge of the window it stays inside, or its outline would be cut off.
        let inside = |r: Rect| r.expand(AROUND * k).intersect(&rect(3.0, 3.0, win.x - 6.0, win.y - 6.0));
        let hole = place.map_or(Rect::from_center_size(win * 0.5, Vec2::ZERO), inside);
        let around = if hole.h <= t.control_height * 1.8 { t.radius_md } else { t.radius_lg };
        let radius = place.map_or(0.0, |r| stop.radius.unwrap_or(around.min(r.h * 0.5)) + AROUND * k);
        if fresh {
            // It closes in on the first widget.
            let wide = hole.expand(if place.is_some() { 60.0 * k } else { 0.0 });
            for (key, v) in [("x", wide.x), ("y", wide.y), ("w", wide.w), ("h", wide.h), ("r", radius)] {
                ui.set_animation(id.with(key), v);
            }
            ui.set_animation(id.with("lit"), 0.0);
        }
        let mut go = |key: &str, to: f32| ui.animate(id.with(key), to, Spring::new(0.42, 0.88));
        let light = rect(go("x", hole.x), go("y", hole.y), go("w", hole.w).max(0.0), go("h", hole.h).max(0.0));
        let radius = go("r", radius).max(0.0);
        let lit = ui.animate_bool(id.with("lit"), place.is_some(), Spring::SMOOTH).clamp(0.0, 1.0);
        let nudge = ui.animate(id.with("nudge"), 0.0, Spring::new(0.34, 0.4));
        let dim = Color::black((0.46 + 0.16 * t.dark) * v.clamp(0.0, 1.0));
        let ring = Color::white(0.85).fade(lit * v.clamp(0.0, 1.0));

        // --- The card ---
        let card = id.with("card");
        // Not fitted to pixels, or the size would depend on the place and the place on the size.
        let size = vec2(ui.rect_of(card).map_or(320.0 * k, |r| r.w.round()), ui.exact_height(card).unwrap_or(170.0 * k));
        let spot = place.map_or((win - size) * 0.5, |_| beside(hole, size, win, stop.side, GAP * k));
        if fresh {
            ui.set_animation(id.with("card-x"), spot.x);
            ui.set_animation(id.with("card-y"), spot.y);
        }
        let now = vec2(ui.animate(id.with("card-x"), spot.x, Spring::new(0.42, 0.88)), ui.animate(id.with("card-y"), spot.y, Spring::new(0.42, 0.88)));
        let fade = ui.animate(id.with("words"), 1.0, Spring::new(0.4, 1.0)).clamp(0.0, 1.0);

        let mut about = Semantics::new(Role::Dialog, &*stop.title);
        about.value = stop.text.as_ref().map(|s| s.to_string());
        ui.describe(id, about);
        let layer = modal.layer(ui, Style::column(), v, false).paint(move |p, r| {
            shade(p, r, light, radius, dim);
            let out = 1.5 + 130.0 * k * nudge.abs();
            p.stroke(light.expand(out), radius + out, 1.5, ring);
        });
        ui.interact(card, Sense::TAP);
        let style = self.style.scaled(k).max_width((win.x - 2.0 * EDGE).max(40.0)).max_height((win.y - 2.0 * EDGE).max(40.0)).absolute(Some(spot.x), Some(spot.y), None, None);
        let mut picked = None;
        ui.add(layer, |ui| {
            let node = Node::new(card, style)
                .glass(t.glass_overlay, t.radius_lg, GlassState { amount: v, touch: None })
                .opacity((v * 1.6).clamp(0.0, 1.0))
                .scale(0.92 + 0.08 * v + nudge)
                .offset(now - spot)
                .inert(!modal.open);
            ui.add(node, |ui| {
                let shown = smoothstep(0.1, 0.9, fade);
                let text = Node::new(id.with("text"), Style::column().min_height(0.0)).opacity(shown).offset(vec2(0.0, 6.0 * k * (1.0 - shown)));
                // In a low window the text scrolls, and the buttons stay where they are.
                let words = ScrollArea::vertical().id(scroll).content(|s| s.gap(4.0 * k));
                ui.add(text, |ui| words.show(ui, |ui| {
                    if count > 1 {
                        let n = ui.tr("{} of {}").replacen("{}", &(at + 1).to_string(), 1).replacen("{}", &count.to_string(), 1);
                        ui.text_node(id.with("count"), Style::row(), TextSpec::new(n, t.caption.clone()), t.text_secondary);
                    }
                    ui.text_node(id.with("title"), Style::row(), TextSpec::new(stop.title.clone(), t.title3.clone()).wrap(), t.text);
                    if let Some(s) = &stop.text {
                        ui.text_node(id.with("words"), Style::row(), TextSpec::new(s.clone(), t.body.clone()).wrap(), t.text_secondary);
                    }
                }));
                // Short in English, where others say what they mean.
                let word = |ui: &Ui, long: &str, short: &str| {
                    let w = ui.tr(long);
                    if &*w == long { short.into() } else { w }
                };
                ui.add(Node::new(id.with("buttons"), Style::row().wrap().gap(8.0 * k).padding((0.0, 12.0 * k, 0.0, 0.0)).shrink(0.0)), |ui| {
                    let last = at + 1 >= count;
                    if !last {
                        let skip = word(ui, "Skip tour", "Skip");
                        // Its words stand below the others.
                        if Button::new(skip).plain().small().margin((-12.0 * k, 0.0, 0.0, 0.0)).id(id.with("skip")).show(ui).clicked() {
                            picked = Some((None, Some(TourEnd::Skipped)));
                        }
                    }
                    ui.spacer();
                    if at > 0 {
                        let back = word(ui, "Previous step", "Back");
                        if Button::new(back).small().id(id.with("back")).show(ui).clicked() {
                            picked = Some((Some(at - 1), None));
                        }
                    }
                    let label = if last { ui.tr("Done") } else { word(ui, "Next step", "Next") };
                    if Button::new(label).prominent().small().id(next).show(ui).clicked() {
                        picked = Some(Self::after(at, count));
                    }
                });
            });
        });
        if let Some(p) = picked.filter(|_| modal.open && end.is_none()) {
            (to, end) = p;
            // The button that was pressed may be gone, and Enter goes on from there.
            ui.focus(next);
        }
        if *step != to && step.is_some() {
            *step = to;
            ui.request_repaint();
        }
        end
    }

    fn after(i: usize, count: usize) -> (Option<usize>, Option<TourEnd>) {
        if i + 1 < count { (Some(i + 1), None) } else { (None, Some(TourEnd::Finished)) }
    }
}

/// Darken everything in `r` except for the light: with one very thick frame around it, because
/// that has smooth corners.
fn shade(p: &mut Painter, r: Rect, light: Rect, radius: f32, dim: Color) {
    let half = light.w.min(light.h) as f64 * 0.5;
    if half < 0.5 {
        return p.rect(r, 0.0, dim);
    }
    // Corners are rounder than an arc, the more so the longer the sides are beside them. For the
    // outside of the frame that is next to nothing, so its inside would not fit the outline of the
    // light. This is the arc that comes closest to it.
    const LONGER: f64 = 0.22;
    let radius = (radius as f64).min(half);
    let k = 1.0 - radius / half;
    let cut = |n: f64| 1.0 - 0.5f64.powf(1.0 / n);
    let arc = radius * (1.0 + LONGER * k) * cut(2.0 + 0.75 * k) / cut(2.0);
    // And this is what makes an arc of it that far outside.
    let far = 64.0 * (half + 8.0) + r.size().length() as f64;
    let m = half + far;
    let root = ((1.0 + LONGER).powi(2) - 4.0 * LONGER * (arc + far) / m).max(0.0).sqrt();
    let outer = m * (1.0 + LONGER - root) / (2.0 * LONGER);
    p.stroke(light.expand(far as f32), outer as f32, far as f32, dim);
}

/// Where the card goes: on the side that was asked for, on another one with enough room, or on top
/// of a widget that fills the window.
fn beside(hole: Rect, card: Vec2, win: Vec2, side: Side, gap: f32) -> Vec2 {
    let room = |s: &Side| match s {
        Side::Bottom => win.y - hole.bottom() >= card.y + gap + EDGE,
        Side::Top => hole.y >= card.y + gap + EDGE,
        Side::Right => win.x - hole.right() >= card.x + gap + EDGE,
        Side::Left => hole.x >= card.x + gap + EDGE,
    };
    let middle = hole.center() - card * 0.5;
    let at = match [side, Side::Bottom, Side::Top, Side::Right, Side::Left].into_iter().find(room) {
        Some(Side::Bottom) => vec2(middle.x, hole.bottom() + gap),
        Some(Side::Top) => vec2(middle.x, hole.y - gap - card.y),
        Some(Side::Right) => vec2(hole.right() + gap, middle.y),
        Some(Side::Left) => vec2(hole.x - gap - card.x, middle.y),
        None => vec2(middle.x, win.y - card.y - 2.0 * EDGE),
    };
    at.min(win - card - Vec2::splat(EDGE)).max(Vec2::splat(EDGE))
}
