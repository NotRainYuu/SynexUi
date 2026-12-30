//! Cards that are swiped through, and pictures.

use super::list::{clean, cover, given, row_scale, rubber};
use super::{Button, focus_ring, icon_node, styled};
use crate::anim::Spring;
use crate::color::Color;
use crate::geom::{Edges, Radii, Rect, Vec2, vec2};
use crate::icons;
use crate::id::Id;
use crate::image_data::{Fit, Image, ImageError};
use crate::input::{CursorIcon, Key, Modifiers};
use crate::paint::GlassState;
use crate::style::{Align, Justify, Style};
use crate::text::TextSpec;
use crate::ui::{Node, Response, Role, Semantics, Sense, Trim, Ui};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

/// Pages or cards in a row, one of them in the middle. They follow the pointer, keep their
/// momentum and snap into place; the neighbours peek in from the sides, a little smaller.
///
/// ```no_run
/// # use synex_ui::prelude::*;
/// # fn demo(ui: &mut Ui, page: &mut usize) {
/// Carousel::new(4).card_height(180.0).auto_advance(5.0).show(ui, page, |ui, i| {
///     Panel::card().grow(1.0).show(ui, |ui| ui.heading(format!("Card {i}")));
/// });
/// # }
/// ```
pub struct Carousel {
    count: usize,
    card: Option<f32>,
    /// What the program has not set follows the scale of the theme.
    height: Option<f32>,
    gap: Option<f32>,
    peek: Option<f32>,
    side: f32,
    radius: Option<f32>,
    arrows: bool,
    dots: bool,
    endless: bool,
    cover_flow: bool,
    auto: Option<f32>,
    label: Arc<str>,
    enabled: bool,
    id: Option<Id>,
    style: Style,
}
styled!(Carousel);

#[derive(Clone, Copy, Default)]
struct CarouselState {
    ready: bool,
    /// Where it is heading, counted on without end when it goes round.
    target: i64,
    /// Index of the last frame, to notice when the app changes it.
    index: usize,
    /// Position and pointer when it was grabbed.
    grab: (f32, f32),
    held: bool,
    speed: f32,
    /// Sideways wheel movement not used yet, and when the wheel moved last.
    wheel: (f32, f64),
    next_at: f64,
}

impl Carousel {
    pub fn new(count: usize) -> Self {
        Carousel {
            count,
            card: None,
            height: None,
            gap: None,
            peek: None,
            side: 0.90,
            radius: None,
            arrows: true,
            dots: true,
            endless: false,
            cover_flow: false,
            auto: None,
            label: "Carousel".into(),
            enabled: true,
            id: None,
            style: Style::column().gap(10.0).designed(),
        }
    }
    pub fn card_height(mut self, v: f32) -> Self {
        self.height = given(v).map(|v| v.max(20.0));
        self
    }
    /// Width of a card. Without it a card takes the whole width, except for what the
    /// neighbours show.
    pub fn card_width(mut self, v: f32) -> Self {
        self.card = Some(clean(v, 200.0).max(20.0));
        self
    }
    /// Space between the cards.
    pub fn card_gap(mut self, v: f32) -> Self {
        self.gap = given(v);
        self
    }
    /// How much of the neighbours is visible.
    pub fn peek(mut self, v: f32) -> Self {
        self.peek = given(v);
        self
    }
    /// Size of the cards beside the middle one, 1 for the same.
    pub fn side_scale(mut self, v: f32) -> Self {
        self.side = clean(v, 0.9).clamp(0.3, 1.0);
        self
    }
    /// Corner radius of the cards, for the shade and the focus ring.
    pub fn radius(mut self, r: f32) -> Self {
        self.radius = Some(r);
        self
    }
    pub fn hide_arrows(mut self) -> Self {
        self.arrows = false;
        self
    }
    pub fn hide_dots(mut self) -> Self {
        self.dots = false;
        self
    }
    /// The first card follows the last one. Needs at least three.
    pub fn endless(mut self) -> Self {
        self.endless = true;
        self
    }
    /// Cards overlap like records on a shelf, the middle one in front. Meant for cards one
    /// cannot see through, such as pictures.
    pub fn cover_flow(mut self) -> Self {
        self.cover_flow = true;
        self
    }
    /// Go on by itself every few seconds (at least 0.5), and from the last card back to the
    /// first. It waits while the pointer or the keyboard is on it, while something is held
    /// down, while the window is not the one in use, and when the user prefers less motion.
    pub fn auto_advance(mut self, secs: f32) -> Self {
        self.auto = (secs.is_finite() && secs > 0.0).then_some(secs.max(0.5));
        self
    }
    /// What it shows, for screen readers.
    pub fn label(mut self, s: impl Into<Arc<str>>) -> Self {
        self.label = s.into();
        self
    }
    pub fn id(mut self, id: Id) -> Self {
        self.id = Some(id);
        self
    }

    /// Distance from the middle and size of a card `d` places away.
    fn arrange(&self, d: f32, w: f32, gap: f32) -> (f32, f32) {
        let (a, k) = (d.abs(), d.abs().min(1.0));
        if self.cover_flow {
            let x = k * w * 0.60 + (a - k) * w * 0.26;
            (x * d.signum(), 1.0 - 0.20 * k - 0.05 * (a - k).min(3.0))
        } else {
            let s = self.side;
            // Smaller cards move closer, so the gaps stay the same.
            let x = k * (w * (1.0 + s) * 0.5 + gap) + (a - k) * (w * s + gap);
            (x * d.signum(), 1.0 - (1.0 - s) * k)
        }
    }

    /// `false` fades it and makes it ignore the user.
    pub fn enabled(mut self, on: bool) -> Self {
        self.enabled = on;
        self
    }
    /// `changed` is set when the user went to another card, `clicked` when the one in the
    /// middle was clicked.
    pub fn show(mut self, ui: &mut Ui, index: &mut usize, mut card: impl FnMut(&mut Ui, usize)) -> Response {
        crate::widgets::dressed!(self, ui, show(index, card));
        if !self.enabled {
            return ui.disabled(true, |ui| self.enabled(true).show(ui, index, card));
        }
        let id = self.id.unwrap_or_else(|| ui.make_id("carousel"));
        let (pos_id, dots_id) = (id.with("pos"), id.with("dots"));
        let n = self.count;
        let scale = row_scale(ui);
        let (height, gap) = (self.height.unwrap_or(200.0 * scale), self.gap.unwrap_or(14.0 * scale));
        let (peek, radius) = (self.peek.unwrap_or(40.0 * scale), self.radius.unwrap_or(20.0 * scale));
        let style = self.style.clone().scaled(scale);
        ui.claim_drag(id, 6.0);
        let mut resp = ui.interact(id, if n > 0 { Sense::DRAG_SIDEWAYS | Sense::CLICK | Sense::SCROLL } else { Sense::HOVER });
        ui.describe(id, Semantics::new(Role::Group, &*self.label).value(if n > 0 { format!("{} / {n}", (*index).min(n - 1) + 1) } else { "0".into() }));
        if n == 0 {
            let stage = Style::column().height(height);
            ui.add(Node::new(id, style), |ui| ui.leaf(Node::new(id.with("stage"), stage)));
            return resp;
        }
        let was_index = (*index).min(n - 1);
        *index = was_index;
        let endless = self.endless && n > 2;
        let mut s: CarouselState = ui.state(id);
        let now = ui.time();
        let round = |k: i64| k.rem_euclid(n as i64) as usize;
        let last = n as i64 - 1;
        let limit = |k: i64| if endless { k } else { k.clamp(0, last) };
        // The shortest way to a card.
        let nearest = |from: i64, i: usize| {
            if !endless {
                return i as i64;
            }
            let d = (i as i64 - from).rem_euclid(n as i64);
            from + if d * 2 > n as i64 { d - n as i64 } else { d }
        };
        if !s.ready {
            (s.ready, s.target, s.index, s.next_at) = (true, was_index as i64, was_index, now + self.auto.unwrap_or(0.0) as f64);
        }
        if s.index != was_index || round(s.target) != was_index {
            s.target = nearest(s.target, was_index);
        }
        s.target = limit(s.target);

        let view = ui.rect_of(id.with("stage")).map_or(ui.window_size().x.min(600.0), |r| r.w).max(1.0);
        let w = self.card.unwrap_or(view - 2.0 * (peek + gap)).min(view).max(20.0);
        let step = self.arrange(1.0, w, gap).0.max(1.0);
        let spring = Spring::new(0.42, 0.84);
        let mut pos = ui.animate(pos_id, s.target as f32, spring);

        // --- Pointer
        let mut to = s.target;
        if let Some(p) = resp.pointer {
            if resp.press_started {
                // A moving carousel is caught.
                s.grab = (pos, p.x);
                (s.held, s.speed) = (true, 0.0);
            } else if resp.drag_started && !s.held {
                // The press began on something in a card.
                s.grab = (pos, p.x - resp.drag_delta.x);
                (s.held, s.speed) = (true, 0.0);
            }
            if s.held && resp.pressed {
                let want = s.grab.0 - if resp.dragged { (p.x - s.grab.1) / step } else { 0.0 };
                let inside = if endless { want } else { want.clamp(0.0, last as f32) };
                let next = inside + rubber(want - inside, 0.35);
                let speed = (next - pos) / ui.dt().max(0.001);
                s.speed += (speed - s.speed) * 0.45;
                pos = next;
                ui.set_animation(pos_id, pos);
                if resp.dragged {
                    ui.set_cursor(CursorIcon::Grabbing);
                }
            }
        }
        if s.held && !resp.pressed {
            s.held = false;
            if resp.drag_stopped {
                // Where it would roll to, but not further than what fits in the view.
                let reach = ((view / step * 0.5) as i64).max(1);
                let from = s.grab.0.round() as i64;
                to = ((pos + s.speed * 0.16).round() as i64).clamp(from - reach, from + reach);
                if to == from && s.speed.abs() > 0.9 {
                    to += s.speed.signum() as i64;
                }
                to = limit(to);
            } else {
                to = limit(pos.round() as i64);
            }
            ui.set_animation(pos_id, pos);
            ui.impulse(pos_id, s.speed.clamp(-14.0, 14.0));
        }
        if resp.clicked && resp.hovered && let Some(p) = resp.pointer {
            // A card at the side comes to the middle.
            let dx = p.x - resp.rect.center().x;
            let hit = (-8i64..=8)
                .map(|d| (d, self.arrange(d as f32, w, gap)))
                .filter(|(_, (x, k))| (dx - x).abs() <= w * k * 0.5)
                .min_by_key(|(d, _)| d.abs());
            if let Some((d, _)) = hit.filter(|(d, _)| *d != 0) {
                to = limit(s.target + d);
                resp.clicked = false;
            }
        }
        // Sideways wheels and touch pads go card by card.
        let wheel = ui.wheel(id).x;
        if wheel != 0.0 {
            if now - s.wheel.1 > 0.25 {
                s.wheel.0 = 0.0;
            }
            s.wheel = (s.wheel.0 + wheel, now);
            ui.take_wheel(true, false);
            if s.wheel.0.abs() > 50.0 {
                to = limit(s.target - s.wheel.0.signum() as i64);
                s.wheel.0 = 0.0;
            }
        }

        // --- Keyboard, dots and arrows
        if resp.focused {
            for (key, k) in [(Key::Left, to - 1), (Key::Right, to + 1), (Key::Home, nearest(to, 0)), (Key::End, nearest(to, n - 1))] {
                if ui.consume_key(Modifiers::NONE, key) {
                    to = limit(k);
                }
            }
        }
        let show_dots = self.dots && n > 1;
        let dots = Dots { count: n, pos: if endless { pos.rem_euclid(n as f32) } else { pos.clamp(0.0, last as f32) }, endless, scale };
        let mut dots_hot = 0.0;
        if show_dots {
            let r = ui.interact(dots_id, Sense::DRAG_SIDEWAYS);
            if r.hovered || r.pressed {
                ui.set_cursor(CursorIcon::Pointer);
            }
            if r.pressed && let Some(p) = r.pointer && let Some(i) = dots.at(p.x - r.rect.center().x) {
                to = nearest(to, i);
            }
            dots_hot = ui.animate_bool(dots_id.with("hot"), r.hovered || r.pressed, Spring::SNAPPY);
        }
        let over = resp.hovered || resp.pressed;
        let arrows = if self.arrows && n > 1 { ui.animate_bool(id.with("arrows"), over || resp.focus_visible, Spring::SMOOTH).clamp(0.0, 1.0) } else { 0.0 };

        if to != s.target {
            resp.changed = true;
            s.target = to;
        }
        if let Some(secs) = self.auto {
            let busy = over || resp.focused || ui.is_pointer_down() || ui.reduced_motion() || !ui.window_state().focused;
            if busy || resp.changed || s.index != was_index {
                s.next_at = now + secs as f64;
            } else if now >= s.next_at {
                s.target = if endless || s.target < last { s.target + 1 } else { 0 };
                s.next_at = now + secs as f64;
            }
            if !busy {
                ui.request_repaint_after((s.next_at - now).max(0.0) as f32);
            }
        }

        // --- Build, the farthest cards first so that nearer ones cover them
        let mut cards: Vec<(usize, f32)> = Vec::new();
        let middle = pos.round() as i64;
        let reach = ((view * 0.5 + w) / (step * 0.4)).ceil().clamp(1.0, 24.0) as i64;
        for d in 0..=reach {
            for k in [middle + d, middle - d] {
                let i = if endless { round(k) } else if (0..=last).contains(&k) { k as usize } else { continue };
                let away = k as f32 - pos;
                let (x, size) = self.arrange(away, w, gap);
                if x.abs() - w * size * 0.5 < view * 0.5 + 16.0 && !cards.iter().any(|c| c.0 == i) {
                    cards.push((i, away));
                }
            }
        }
        cards.sort_by(|a, b| b.1.abs().total_cmp(&a.1.abs()));
        let t = ui.theme();
        let ring = resp.focus_visible;
        let mut press = [false; 2];
        ui.add(Node::new(id, style), |ui| {
            let stage = Node::new(id.with("stage"), Style::column().height(height).shrink(0.0));
            let soft = if view > w + 8.0 * scale { 18.0 * scale } else { 0.0 };
            let stage = stage.clip(0.0).clip_fade(Edges::xy(soft, 0.0)).clip_bleed(0.0, 60.0);
            ui.add(stage, |ui| {
                let count = cards.len();
                for (rank, (i, away)) in cards.into_iter().enumerate() {
                    let (x, size) = self.arrange(away, w, gap);
                    let k = away.abs().min(1.0);
                    let cid = id.with(("card", i));
                    let style = Style::column().size(w, height).absolute(Some((view - w) * 0.5), Some(0.0), None, None);
                    let mut node = Node::new(cid, style).offset(vec2(x, 0.0)).scale(size).inert(away.abs() > 0.5);
                    if self.cover_flow {
                        let shade = Color::black(0.42 * k + 0.12 * (away.abs() - k).min(2.0));
                        node = node.paint_over(move |p, r| p.rect(r, radius, shade));
                    } else {
                        node = node.opacity(1.0 - 0.38 * k);
                    }
                    if ring {
                        let c = t.focus.fade(1.0 - k);
                        node = node.paint_over(move |p, r| p.raised(|p| focus_ring(p, r.expand(-4.0), radius - 4.0, c)));
                    }
                    let add = |ui: &mut Ui| ui.add(node, |ui| ui.with_scope(cid, |ui| card(ui, i)));
                    // The nearest ones go up, or glass on the cards below would shine through.
                    let ups = if self.cover_flow { (rank + 3).saturating_sub(count) } else { 0 };
                    let lift = |k: u32| Node::new(cid.with(("lift", k)), cover()).raised();
                    match ups {
                        0 => add(ui),
                        1 => ui.add(lift(0), add),
                        _ => ui.add(lift(0), |ui| ui.add(lift(1), add)),
                    }
                }
                if arrows > 0.0 {
                    let style = cover().justify(Justify::SpaceBetween).padding((10.0 * scale, 0.0));
                    // High enough to lie on top of glass inside of the cards.
                    ui.add(Node::new(id.with("arrows"), style).raised(), |ui| {
                        ui.add(Node::new(id.with("arrows-up"), Style::row().grow(1.0).justify(Justify::SpaceBetween)).raised(), |ui| {
                            for (k, (icon, name, on)) in [
                                (icons::CHEVRON_LEFT, "Previous", endless || s.target > 0),
                                (icons::CHEVRON_RIGHT, "Next", endless || s.target < last),
                            ]
                            .into_iter()
                            .enumerate()
                            {
                                let bid = id.with(("arrow", k));
                                let v = arrows * ui.animate_bool(bid.with("on"), on, Spring::SMOOTH).clamp(0.0, 1.0);
                                let from = if k == 0 { -10.0 } else { 10.0 } * scale;
                                let wrap = Node::new(bid.with("wrap"), Style::row()).opacity(v).offset(vec2(from * (1.0 - v), 0.0)).inert(!on || v < 0.3);
                                // Not for the keyboard: they only show up when it is at the carousel, whose
                                // arrow keys do the same.
                                ui.add(wrap, |ui| press[k] = Button::icon_only(icon, name).id(bid).no_focus().show(ui).clicked);
                            }
                        });
                    });
                }
            });
            if show_dots {
                let (idle, on) = (t.text.fade(0.30 + 0.12 * dots_hot.clamp(0.0, 1.0)), t.text);
                let style = Style::row().size(dots.width(), 16.0 * scale).shrink(0.0).align_self(Align::Center);
                ui.leaf(Node::new(dots_id, style).paint(move |p, r| {
                    for (x, w, h, a) in dots.shapes() {
                        let h = h * (1.0 + 0.2 * dots_hot);
                        let b = Rect::from_center_size(r.center() + vec2(x, 0.0), vec2(w * (1.0 + 0.06 * dots_hot), h));
                        p.rect(b, Radii::PILL, idle.lerp(on, a));
                    }
                }));
            }
        });
        for (on, by) in press.into_iter().zip([-1, 1]) {
            if on {
                s.target = limit(s.target + by);
                resp.changed = true;
                ui.request_repaint();
            }
        }
        *index = round(s.target);
        s.index = *index;
        ui.set_state(id, s);
        resp
    }
}

/// The dots below a carousel. The active one is a longer drop that flows to the next.
#[derive(Clone, Copy)]
struct Dots {
    count: usize,
    pos: f32,
    endless: bool,
    /// The one of the theme.
    scale: f32,
}

impl Dots {
    const GAP: f32 = 14.0;
    const MANY: usize = 9;

    fn gap(&self) -> f32 {
        Self::GAP * self.scale
    }
    fn width(&self) -> f32 {
        self.count.min(Self::MANY) as f32 * self.gap() + 20.0 * self.scale
    }
    /// How active a dot is, 0 to 1.
    fn near(&self, i: usize) -> f32 {
        let mut d = (i as f32 - self.pos).abs();
        if self.endless {
            d = d.min(self.count as f32 - d);
        }
        (1.0 - d).clamp(0.0, 1.0)
    }
    /// Position from the middle, width, height and strength of each dot.
    fn shapes(self) -> impl Iterator<Item = (f32, f32, f32, f32)> {
        let many = self.count > Self::MANY;
        let (first, last) = if many { (self.pos.floor() as i64 - 4, self.pos.ceil() as i64 + 4) } else { (0, self.count as i64 - 1) };
        let (gap, long, dot) = (self.gap(), 14.0 * self.scale, 6.0 * self.scale);
        let mut x = -(self.count as f32 * gap + long) * 0.5;
        (first..=last).filter_map(move |k| {
            if many {
                // Only those around the active one, fading out at both ends.
                let d = k as f32 - self.pos;
                let edge = (1.0 - (d.abs() / 4.6).powi(4)).max(0.0);
                let i = if self.endless { k.rem_euclid(self.count as i64) } else { k };
                if i < 0 || i >= self.count as i64 {
                    return None;
                }
                let a = (1.0 - d.abs()).clamp(0.0, 1.0);
                let shift = d.clamp(-1.0, 1.0) * long * 0.5;
                return Some((d * gap + shift, dot * edge.max(0.3) + long * a, dot * edge.max(0.3), a * edge));
            }
            let a = self.near(k as usize);
            let w = dot + long * a;
            let at = x + (gap + long * a) * 0.5;
            x += gap + long * a;
            Some((at, w, dot, a))
        })
    }
    /// The dot at a distance from the middle.
    fn at(&self, x: f32) -> Option<usize> {
        if self.count > Self::MANY {
            let i = (self.pos + x / self.gap()).round() as i64;
            return Some(if self.endless { i.rem_euclid(self.count as i64) as usize } else { i.clamp(0, self.count as i64 - 1) as usize });
        }
        let i = (0..self.count).zip(self.shapes()).min_by(|a, b| (a.1.0 - x).abs().total_cmp(&(b.1.0 - x).abs()));
        i.map(|(i, _)| i)
    }
}

// --- Pictures ----------------------------------------------------------------

#[derive(Clone)]
enum Loading {
    Waiting,
    Running,
    /// With the size in the file. The picture itself can be smaller.
    Done(Image, Vec2),
    Failed(String),
}

struct Picture {
    state: Arc<Mutex<Loading>>,
    /// The same, larger. Only if it was needed.
    next: Option<Arc<Mutex<Loading>>>,
    used: f64,
}

/// Picture files that were shown lately, shared by all views.
#[derive(Default)]
struct Pictures {
    files: HashMap<PathBuf, Picture>,
    checked: f64,
}

impl Trim for Pictures {
    fn trim(&mut self) {
        self.files.clear();
    }
}

/// More would only compete for the same disk and processor.
const AT_ONCE: usize = 4;

/// The picture in a file, loaded on another thread and kept for a while. It is only as large
/// as `view`, in pixels, needs it. That is not known before the first layout.
fn load(ui: &mut Ui, path: &Path, view: Option<Vec2>, fit: Fit) -> Loading {
    let store = Id::new("synex-pictures");
    let (now, wake) = (ui.time(), ui.wake.clone());
    // Not into memory that was just given back, while nobody sees it.
    let view = view.filter(|_| !ui.bare);
    ui.uses_heavy::<Pictures>(store);
    ui.with_state(store, |all: &mut Pictures| {
        let read = |s: &Mutex<Loading>| s.lock().map(|s| s.clone()).unwrap_or(Loading::Failed("loading stopped".into()));
        if all.checked != now {
            all.checked = now;
            let bytes = all.files.values().map(|p| if let Loading::Done(i, _) = read(&p.state) { i.pixels().len() } else { 0 });
            if bytes.sum::<usize>() > 64 << 20 || all.files.len() > 1000 {
                all.files.retain(|_, p| now - p.used < 20.0);
            }
        }
        let mut state = Loading::Waiting;
        if let Some(p) = all.files.get_mut(path) {
            p.used = now;
            if let Some(n) = p.next.take_if(|n| matches!(read(n), Loading::Done(..))) {
                p.state = n;
            }
            state = read(&p.state);
            let small = match (&state, view) {
                (Loading::Done(i, full), Some(v)) => i.size().x < full.x && needed(*full, v, fit) > i.size().x / full.x * 1.01,
                _ => false,
            };
            if !small || p.next.is_some() {
                return state;
            }
        }
        let Some(view) = view else { return state };
        let slots = all.files.values().flat_map(|p| std::iter::once(&p.state).chain(&p.next));
        if slots.filter(|s| matches!(read(s), Loading::Running)).count() >= AT_ONCE {
            return state;
        }
        let slot = Arc::new(Mutex::new(Loading::Running));
        let (result, file) = (slot.clone(), path.to_owned());
        let job = move || {
            let done = match std::fs::read(&file).map_err(ImageError::Io).and_then(|b| Image::decode_for(&b, |full| needed(full, view, fit))) {
                Ok((i, full)) => Loading::Done(i, full),
                Err(e) => Loading::Failed(e.to_string()),
            };
            if let Ok(mut s) = result.lock() {
                *s = done;
            }
            wake();
        };
        if let Err(e) = std::thread::Builder::new().name("picture".into()).spawn(job)
            && let Ok(mut s) = slot.lock()
        {
            *s = Loading::Failed(e.to_string());
        }
        if let Some(p) = all.files.get_mut(path) {
            p.next = Some(slot);
            return state;
        }
        state = read(&slot);
        all.files.insert(path.to_owned(), Picture { state: slot, next: None, used: now });
        state
    })
}

#[derive(Clone)]
enum Source {
    Image(Image),
    File(PathBuf),
}

/// A picture with rounded corners. Files are loaded in the background: light glides over
/// the empty frame until the picture fades in. Showing another one fades between them.
///
/// ```no_run
/// # use synex_ui::prelude::*;
/// # fn demo(ui: &mut Ui) {
/// ImageView::file("photo.jpg").label("Sunset").aspect(1.6).radius(16.0).show(ui);
/// ImageView::file("map.png").zoomable().height(400.0).show(ui);
/// # }
/// ```
pub struct ImageView {
    source: Source,
    fit: Fit,
    radius: Option<Radii>,
    zoom: Option<f32>,
    clickable: bool,
    label: Arc<str>,
    id: Option<Id>,
    style: Style,
}
styled!(ImageView);

#[derive(Clone, Default)]
struct ViewState {
    /// With their full size.
    shown: Option<(Image, Vec2)>,
    before: Option<(Image, Vec2)>,
    /// Where `shown` is from.
    file: Option<Id>,
    waited: bool,
    zoom: f32,
    pan: Vec2,
    grab: Vec2,
    speed: Vec2,
    /// When the zoom changed last, for the number.
    zoomed_at: Option<f64>,
}

impl Trim for ViewState {
    fn trim(&mut self) {
        (self.shown, self.before) = (None, None);
    }
}

impl Ui {
    /// The full size of the picture in an [`ImageView`], once it is there.
    pub(crate) fn view_size(&mut self, id: Id) -> Option<Vec2> {
        self.with_state(id, |s: &mut ViewState| s.shown.as_ref().map(|s| s.1))
    }
}

impl ImageView {
    fn with(source: Source) -> Self {
        ImageView { source, fit: Fit::Cover, radius: None, zoom: None, clickable: false, label: "Image".into(), id: None, style: Style::column() }
    }
    pub fn new(image: &Image) -> Self {
        ImageView::with(Source::Image(image.clone()))
    }
    pub fn file(path: impl Into<PathBuf>) -> Self {
        ImageView::with(Source::File(path.into()))
    }
    /// How the picture fills its frame. [`Fit::Tile`] is for wallpapers and works like
    /// [`Fit::Cover`] here.
    pub fn fit(mut self, f: Fit) -> Self {
        self.fit = f;
        self
    }
    pub fn radius(mut self, r: impl Into<Radii>) -> Self {
        self.radius = Some(r.into());
        self
    }
    /// Look closer: the wheel zooms where the pointer is, dragging moves, a double click
    /// goes in and out again. Plus, minus, 0 and the arrow keys do the same.
    pub fn zoomable(mut self) -> Self {
        self.zoom = Some(8.0);
        self
    }
    /// Like [`zoomable`](ImageView::zoomable), with a limit other than 8 times.
    pub fn max_zoom(mut self, times: f32) -> Self {
        self.zoom = Some(if times.is_finite() { times.clamp(1.0, 64.0) } else { 8.0 });
        self
    }
    /// It can be clicked and reacts to the pointer. Without this, clicks go to whatever
    /// the picture is part of, such as a row of a list.
    pub fn clickable(mut self) -> Self {
        self.clickable = true;
        self
    }
    /// What can be seen on it, for screen readers.
    pub fn label(mut self, s: impl Into<Arc<str>>) -> Self {
        self.label = s.into();
        self
    }
    pub fn id(mut self, id: Id) -> Self {
        self.id = Some(id);
        self
    }

    pub fn show(mut self, ui: &mut Ui) -> Response {
        crate::widgets::dressed!(self, ui, show());
        let id = self.id.unwrap_or_else(|| ui.make_id(("image", &self.label)));
        let t = ui.theme();
        let k = row_scale(ui);
        let radii = self.radius.unwrap_or(Radii::all(t.radius_md));
        let mut s: ViewState = ui.state(id);
        ui.uses_heavy::<ViewState>(id);
        let (state, file) = match &self.source {
            Source::Image(i) => (Loading::Done(i.clone(), i.size()), None),
            Source::File(p) => {
                // Looking closer needs all of it.
                let zoom = self.zoom.filter(|_| s.zoom > 1.0).unwrap_or(1.0) * ui.scale_factor();
                let view = ui.rect_of(id).map(|r| r.size() * zoom);
                (load(ui, p, view, self.fit), Some(Id::new(p)))
            }
        };
        let (mut loading, mut failed) = (false, None);
        match state {
            Loading::Done(i, full) => {
                if file.is_some() && s.file == file && s.shown.is_some() {
                    // The same, perhaps sharper.
                    s.shown = Some((i, full));
                } else if s.shown.as_ref().map(|p| &p.0) != Some(&i) {
                    // At once if it was there from the start.
                    let first = s.shown.is_none() && !s.waited;
                    s.before = s.shown.replace((i, full));
                    ui.set_animation(id.with("mix"), if first { 1.0 } else { 0.0 });
                    (s.zoom, s.pan) = (1.0, Vec2::ZERO);
                }
                s.waited = false;
                s.file = file;
            }
            Loading::Failed(e) => (failed, s.shown) = (Some(e), None),
            _ => (loading, s.waited) = (true, true),
        }
        let mix = ui.animate(id.with("mix"), 1.0, Spring::new(0.5, 1.0)).clamp(0.0, 1.0);
        if mix == 1.0 {
            s.before = None;
        }

        // Without a height the picture decides, gliding from a guess to its own shape.
        let mut style = self.style.clone();
        if style.t.size.height.is_auto() && style.t.aspect_ratio.is_none() && style.t.flex_grow == 0.0 {
            let ratio = s.shown.as_ref().map_or(1.5, |(_, full)| full.x / full.y);
            style = style.aspect(ui.animate(id.with("ratio"), ratio.clamp(0.05, 20.0), Spring::SMOOTH));
        }

        let sense = match (self.zoom.is_some(), self.clickable) {
            (true, _) => Sense::DRAG_SIDEWAYS | Sense::TAP | Sense::FOCUS | Sense::SCROLL,
            (_, true) => Sense::CLICK,
            _ => Sense::HOVER,
        };
        let resp = ui.interact(id, sense);
        let size = s.shown.as_ref().map(|(_, full)| frame(*full, resp.rect.size(), self.fit));
        let mut lens = (1.0, Vec2::ZERO);
        if let (Some(max), Some(size)) = (self.zoom, size) {
            lens = zoom(ui, id, &resp, &mut s, size, max);
        }
        if self.clickable && self.zoom.is_none() {
            // It comes a little closer.
            let hot = ui.animate_bool(id.with("hover"), resp.hovered || resp.pressed || resp.focus_visible, Spring::SMOOTH);
            let press = ui.animate_bool(id.with("press"), resp.pressed, Spring::SNAPPY);
            lens.0 = (1.0 + 0.045 * hot - 0.02 * press).max(1.0);
            if resp.hovered {
                ui.set_cursor(CursorIcon::Pointer);
            }
        }
        let mut sem = Semantics::new(if self.clickable { Role::Button } else { Role::Image }, &*self.label);
        sem.value = match (&failed, loading, self.zoom) {
            (Some(e), ..) => Some(e.clone()),
            (_, true, _) if s.shown.is_none() => Some("loading".into()),
            (.., Some(_)) => Some(format!("{:.0}%", s.zoom.max(1.0) * 100.0)),
            _ => None,
        };
        ui.describe(id, sem);

        let empty = ui.animate_bool(id.with("empty"), s.shown.is_none(), Spring::SMOOTH).clamp(0.0, 1.0);
        let shimmer = loading && !ui.reduced_motion() && !ui.bare;
        if shimmer {
            ui.request_repaint();
        }
        let phase = (ui.time() * 0.75).fract() as f32;
        let (fill, light) = (t.fill, if t.is_dark() { Color::white(0.16) } else { Color::white(0.55) });
        let (now, old, fit) = (s.shown.clone(), s.before.clone(), self.fit);
        let (ring, focus, edge) = (resp.focus_visible, t.focus, t.separator);
        let node = Node::new(id, style).paint(move |p, r| {
            p.with_clip(r, radii, |p| {
                p.rect(r, radii, fill.fade(empty));
                let covers = fit != Fit::Contain;
                if let Some((i, full)) = &old {
                    let b = Rect::from_center_size(r.center(), frame(*full, r.size(), fit));
                    // Below the new one it can stay solid, or both would let the wall through.
                    p.image_tinted(i, b, 0.0, Fit::Stretch, Color::WHITE.fade(if covers { 1.0 } else { 1.0 - mix }));
                }
                if let Some((i, full)) = &now {
                    let size = frame(*full, r.size(), fit) * (lens.0 * (1.05 - 0.05 * mix));
                    p.image_tinted(i, Rect::from_center_size(r.center() + lens.1, size), 0.0, Fit::Stretch, Color::WHITE.fade(mix));
                }
                if shimmer {
                    let wide = r.w.max(r.h) * 0.55;
                    let x = r.x - wide + (r.w + 2.0 * wide) * phase;
                    p.spotlight(r, radii, vec2(x, r.y + r.h * 0.4), wide, light);
                }
            });
            if fit != Fit::Contain || empty > 0.0 {
                // A hairline keeps bright pictures apart from bright glass.
                p.stroke(r, radii, 1.0 / p.scale_factor(), edge);
            }
            if ring {
                focus_ring(p, r, radii, focus);
            }
        });
        let broken = failed.is_some();
        ui.add(node, |ui| {
            if broken {
                ui.add(Node::new(id.with("broken"), cover().justify(Justify::Center)), |ui| {
                    icon_node(ui, icons::IMAGE, (resp.rect.h * 0.3).clamp(14.0 * k, 30.0 * k), t.text_tertiary);
                });
            }
            // How large it is, for a moment.
            let fresh = s.zoomed_at.map_or(f64::MAX, |at| ui.time() - at);
            let v = ui.animate_bool(id.with("badge"), fresh < 0.9, Spring::SMOOTH).clamp(0.0, 1.0);
            if fresh < 0.9 {
                ui.request_repaint_after((0.91 - fresh) as f32);
            }
            if v > 0.0 && self.zoom.is_some() {
                let style = cover().justify(Justify::Center).align(Align::End).padding(12.0 * k);
                ui.add(Node::new(id.with("badge-box"), style).inert(true), |ui| {
                    let pill = Style::row().height(26.0 * k).padding((11.0 * k, 0.0));
                    let mut g = t.glass_overlay;
                    (g.shadow_y, g.shadow_blur) = (4.0, 14.0);
                    let pill = Node::new(id.with("badge-pill"), pill).glass(g, Radii::PILL, GlassState { amount: v, touch: None });
                    ui.add(pill.opacity(v).offset(vec2(0.0, 6.0 * k * (1.0 - v))), |ui| {
                        let spec = TextSpec::new(format!("{:.0}%", lens.0 * 100.0), t.caption.clone().weight(600));
                        ui.text_node(id.with("badge-text"), Style::row(), spec, t.text);
                    });
                });
            }
        });
        ui.set_state(id, s);
        resp
    }
}

/// Size of a picture so that it fills a box in the way asked for.
fn frame(image: Vec2, view: Vec2, fit: Fit) -> Vec2 {
    let (a, b) = (view.x / image.x.max(1.0), view.y / image.y.max(1.0));
    match fit {
        Fit::Cover | Fit::Tile => image * a.max(b),
        Fit::Contain => image * a.min(b),
        Fit::Stretch => view,
    }
}

/// How much of its full size a picture needs to be sharp there.
fn needed(full: Vec2, view: Vec2, fit: Fit) -> f32 {
    let k = frame(full, view, fit) / full.max(Vec2::ONE);
    k.x.max(k.y)
}

/// Input of a view that can be zoomed. Returns the magnification and how far the middle of
/// the picture is from the middle of the view.
fn zoom(ui: &mut Ui, id: Id, resp: &Response, s: &mut ViewState, size: Vec2, max: f32) -> (f32, Vec2) {
    let (view, middle) = (resp.rect.size(), resp.rect.center());
    let now = ui.time();
    s.zoom = s.zoom.clamp(1.0, max);
    let room = |z: f32| ((size * z - view) * 0.5).max(Vec2::ZERO);
    let inside = |p: Vec2, z: f32| p.max(-room(z)).min(room(z));
    let at = resp.pointer.unwrap_or(middle) - middle;
    // Zoom around a point: what is there stays there.
    let go = |s: &mut ViewState, z: f32, at: Vec2| {
        let z = z.clamp(1.0, max);
        if z != s.zoom {
            s.pan = inside(at - (at - s.pan) * (z / s.zoom), z);
            s.zoom = z;
            s.zoomed_at = Some(now);
        }
    };
    let wheel = ui.wheel(id).y;
    if (wheel > 0.0 && s.zoom < max) || (wheel < 0.0 && s.zoom > 1.0) {
        go(s, s.zoom * (wheel * 0.0032).exp(), at);
        ui.take_wheel(true, true);
    }
    if resp.double_clicked {
        go(s, if s.zoom > 1.01 { 1.0 } else { 2.5f32.min(max) }, at);
    }
    if resp.focused {
        for (keys, by) in [(['+', '='], 1.4), (['-', '_'], 1.0 / 1.4), (['0', ')'], 0.0)] {
            for k in keys {
                if ui.consume_key(Modifiers::NONE, Key::Char(k)) || ui.consume_key(Modifiers::SHIFT, Key::Char(k)) {
                    go(s, if by == 0.0 { 1.0 } else { s.zoom * by }, Vec2::ZERO);
                }
            }
        }
        // Arrow keys only while there is somewhere to go.
        if room(s.zoom) != Vec2::ZERO {
            for (k, d) in [(Key::Left, vec2(60.0, 0.0)), (Key::Right, vec2(-60.0, 0.0)), (Key::Up, vec2(0.0, 60.0)), (Key::Down, vec2(0.0, -60.0))] {
                if ui.consume_key(Modifiers::NONE, k) {
                    s.pan = inside(s.pan + d, s.zoom);
                }
            }
        }
    }
    let spring = Spring::new(0.26, 1.0);
    let (zid, xid, yid) = (id.with("zoom"), id.with("pan-x"), id.with("pan-y"));
    if resp.press_started {
        s.grab = resp.pointer.unwrap_or(middle) - s.pan;
        s.speed = Vec2::ZERO;
    }
    if resp.dragged {
        let want = resp.pointer.unwrap_or(middle) - s.grab;
        let held = inside(want, s.zoom);
        s.speed = s.speed.lerp(resp.drag_delta / ui.dt().max(0.001), 0.4);
        // It gives a little at the edges, except where it cannot move at all.
        let (free, over) = (room(s.zoom), want - held);
        let give = |free: f32, over: f32| if free > 0.5 && s.zoom > 1.01 { rubber(over, 60.0) } else { 0.0 };
        s.pan = held + vec2(give(free.x, over.x), give(free.y, over.y));
        ui.set_cursor(CursorIcon::Grabbing);
        // It sticks to the pointer.
        ui.set_animation(xid, s.pan.x);
        ui.set_animation(yid, s.pan.y);
    } else if resp.drag_stopped {
        s.pan = inside(s.pan + s.speed * 0.10, s.zoom);
    } else if resp.hovered && room(s.zoom) != Vec2::ZERO {
        ui.set_cursor(CursorIcon::Grab);
    }
    if !resp.dragged && resp.rect.w > 0.0 {
        s.pan = inside(s.pan, s.zoom);
    }
    (ui.animate(zid, s.zoom, spring), vec2(ui.animate(xid, s.pan.x, spring), ui.animate(yid, s.pan.y, spring)))
}

impl Ui {
    /// A picture as wide as there is room for, with rounded corners.
    pub fn image(&mut self, image: &Image) -> Response {
        ImageView::new(image).show(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::Harness;
    use crate::style::Styled;

    fn wait(t: &mut Harness, ui: &mut dyn FnMut(&mut Ui)) {
        for _ in 0..2000 {
            t.step(1.0 / 60.0, ui);
            let busy = t.ui.with_state(Id::new("synex-pictures"), |all: &mut Pictures| {
                let busy = |s: &Arc<Mutex<Loading>>| s.lock().is_ok_and(|s| matches!(*s, Loading::Running));
                all.files.values().any(|p| busy(&p.state) || p.next.is_some())
            });
            if !busy && !t.animating {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        panic!("still loading");
    }

    #[test]
    fn pictures_are_as_large_as_they_are_needed() {
        let file = concat!(env!("CARGO_MANIFEST_DIR"), "/assets/wallpapers/dunes.jpg");
        let full = Image::open(file).unwrap();
        let mut t = Harness::new(1000.0, 800.0);
        let (id, width) = (Id::new("photo"), std::cell::Cell::new(100.0));
        let mut ui = |ui: &mut Ui| _ = ImageView::file(file).id(id).zoomable().width(width.get()).show(ui);
        let shown = |t: &mut Harness| t.ui.with_state(id, |s: &mut ViewState| s.shown.as_ref().map(|i| i.0.width()).unwrap_or(0));
        wait(&mut t, &mut ui);
        let small = shown(&mut t);
        assert!((100..=300).contains(&small), "{small} pixels for 100");
        // The shape is the one of the file, not that of the rounded copy.
        let ratio = |t: &Harness| t.ui.rect_of(id).map(|r| r.w / r.h).unwrap();
        assert!((ratio(&t) - full.size().x / full.size().y).abs() < 0.02);

        // A sharper copy takes its place without a new fade.
        width.set(700.0);
        for _ in 0..2000 {
            t.step(1.0 / 60.0, &mut ui);
            assert!(shown(&mut t) > 0 && t.ui.with_state(id, |s: &mut ViewState| s.before.is_none()));
            if shown(&mut t) > small {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert!(shown(&mut t) >= 700);
        wait(&mut t, &mut ui);

        // Looking closer needs all of it, and keeps its place meanwhile.
        t.move_to(vec2(200.0, 100.0));
        t.event(crate::input::Event::Wheel(vec2(0.0, 300.0)));
        t.step(1.0 / 60.0, &mut ui);
        let zoom = t.ui.with_state(id, |s: &mut ViewState| s.zoom);
        wait(&mut t, &mut ui);
        assert_eq!(shown(&mut t), full.width());
        assert!(zoom > 1.5 && t.ui.with_state(id, |s: &mut ViewState| s.zoom) == zoom);
    }

    #[test]
    fn pictures_go_some_time_after_they_were_shown() {
        let file = concat!(env!("CARGO_MANIFEST_DIR"), "/assets/wallpapers/dunes.jpg");
        let mut t = Harness::new(400.0, 300.0);
        let id = Id::new("photo");
        let mut ui = |ui: &mut Ui| _ = ImageView::file(file).id(id).width(100.0).show(ui);
        let mut other = |ui: &mut Ui| ui.label("something else");
        let kept = |t: &mut Harness| {
            let files = t.ui.with_state(Id::new("synex-pictures"), |all: &mut Pictures| all.files.len());
            (files, t.ui.with_state(id, |s: &mut ViewState| s.shown.is_some()))
        };
        wait(&mut t, &mut ui);
        t.run(5.0, &mut other);
        assert_eq!(kept(&mut t), (1, true), "going back is free for a while");
        t.run(20.0, &mut other);
        assert_eq!(kept(&mut t), (0, false));
        wait(&mut t, &mut ui);
        assert_eq!(kept(&mut t), (1, true));
    }
}
