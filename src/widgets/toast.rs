//! Toasts: short messages that come by themselves and leave by themselves.

use super::button::icon_node;
use super::dialog::smoothstep;
use super::list::row_scale;
use super::sheet::{DragSpeed, rubber_band};
use super::{Button, Label, StatusKind, Tone};
use crate::anim::Spring;
use crate::color::Color;
use crate::geom::{Edges, Rect, Vec2, rect, vec2};
use crate::icons::{self, Icon};
use crate::id::Id;
use crate::input::{CursorIcon, Key, Modifiers};
use crate::paint::GlassState;
use crate::style::{Style, Styled};
use crate::ui::{Node, Placement, Role, Semantics, Sense, Ui};
use std::sync::Arc;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum ToastLook {
    #[default]
    Plain,
    Status(StatusKind),
    Loading,
}

/// A short message in a corner of the window. Show it with [`Ui::show_toast`].
///
/// ```no_run
/// # use synex_ui::prelude::*;
/// # fn demo(ui: &mut Ui) {
/// ui.toast("Saved");
///
/// // With an action, and asking for it in the following frames:
/// let undo = Id::new("undo-delete");
/// if ui.button("Delete").clicked() {
///     ui.show_toast(Toast::success("Deleted").description("3 photos").action("Undo").id(undo));
/// }
/// if ui.toast_action(undo) {
///     // bring them back
/// }
///
/// // Showing another one with the same id changes the first one in place:
/// let upload = Id::new("upload");
/// ui.show_toast(Toast::loading("Uploading…").id(upload));
/// ui.show_toast(Toast::success("Uploaded").id(upload));
/// # }
/// ```
#[derive(Clone)]
pub struct Toast {
    title: Arc<str>,
    description: Option<Arc<str>>,
    look: ToastLook,
    icon: Option<Icon>,
    action: Option<Arc<str>>,
    progress: Option<f32>,
    /// `None` is the usual time, infinity is until it is closed.
    duration: Option<f32>,
    id: Option<Id>,
    material: Option<std::rc::Rc<crate::material::Material>>,
}

impl Toast {
    /// Without an icon.
    pub fn new(title: impl Into<Arc<str>>) -> Self {
        Toast {
            title: title.into(),
            description: None,
            look: ToastLook::Plain,
            icon: None,
            action: None,
            progress: None,
            duration: None,
            id: None,
            material: None,
        }
    }
    fn with(title: impl Into<Arc<str>>, look: ToastLook) -> Self {
        Toast { look, ..Toast::new(title) }
    }
    /// With the blue sign for something worth knowing.
    pub fn info(title: impl Into<Arc<str>>) -> Self {
        Toast::with(title, ToastLook::Status(StatusKind::Info))
    }
    /// With the green tick for something that worked.
    pub fn success(title: impl Into<Arc<str>>) -> Self {
        Toast::with(title, ToastLook::Status(StatusKind::Success))
    }
    /// With the orange sign for something to look at.
    pub fn warning(title: impl Into<Arc<str>>) -> Self {
        Toast::with(title, ToastLook::Status(StatusKind::Warning))
    }
    /// With the red sign for something that failed.
    pub fn danger(title: impl Into<Arc<str>>) -> Self {
        Toast::with(title, ToastLook::Status(StatusKind::Danger))
    }
    /// With a spinner. It stays until you replace or dismiss it, so give it an
    /// [`id`](Toast::id).
    pub fn loading(title: impl Into<Arc<str>>) -> Self {
        Toast::with(title, ToastLook::Loading)
    }
    /// A quieter line below the title.
    pub fn description(mut self, s: impl Into<Arc<str>>) -> Self {
        self.description = Some(s.into());
        self
    }
    /// Instead of the sign that belongs to the kind.
    pub fn icon(mut self, i: Icon) -> Self {
        self.icon = Some(i);
        self
    }
    /// A button. Ask [`Ui::toast_action`] whether it was pressed.
    pub fn action(mut self, label: impl Into<Arc<str>>) -> Self {
        self.action = Some(label.into());
        self
    }
    /// How far the work it reports about has come, 0 to 1. Takes the place of the line that
    /// shows the remaining time. Show it again with the same id as the work goes on, but only
    /// while [`Ui::has_toast`] says yes: otherwise it comes back when the user throws it away.
    pub fn progress(mut self, p: f32) -> Self {
        self.progress = Some(if p.is_finite() { p.clamp(0.0, 1.0) } else { 0.0 });
        self
    }
    /// Seconds until it leaves: 4 unless set, and longer when there is more to read or do.
    pub fn duration(mut self, secs: f32) -> Self {
        self.duration = Some(if secs.is_nan() { 4.0 } else { secs.max(0.0) });
        self
    }
    /// Stay until it is closed.
    pub fn persistent(self) -> Self {
        self.duration(f32::INFINITY)
    }
    /// A toast with the id of one that is still there takes its place.
    pub fn id(mut self, id: Id) -> Self {
        self.id = Some(id);
        self
    }

    fn secs(&self) -> f32 {
        let long = self.action.is_some() || self.description.is_some() || self.look == ToastLook::Status(StatusKind::Danger);
        self.duration.unwrap_or(match self.look {
            ToastLook::Loading => f32::INFINITY,
            _ if long => 6.0,
            _ => 4.0,
        })
    }
    /// Make it, and what is in it, of another material than the rest. See
    /// [`Styled::material`](crate::style::Styled::material).
    pub fn material(mut self, m: impl Into<crate::material::Material>) -> Self {
        self.material = Some(std::rc::Rc::new(m.into()));
        self
    }
}

/// Where toasts appear.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ToastPosition {
    TopLeft,
    TopCenter,
    TopRight,
    BottomLeft,
    BottomCenter,
    #[default]
    BottomRight,
}

impl ToastPosition {
    fn at_bottom(self) -> bool {
        matches!(self, ToastPosition::BottomLeft | ToastPosition::BottomCenter | ToastPosition::BottomRight)
    }
    /// -1 at the left, 0 in the middle, 1 at the right.
    fn side(self) -> f32 {
        match self {
            ToastPosition::TopLeft | ToastPosition::BottomLeft => -1.0,
            ToastPosition::TopCenter | ToastPosition::BottomCenter => 0.0,
            ToastPosition::TopRight | ToastPosition::BottomRight => 1.0,
        }
    }
}

/// How all toasts of the window behave. See [`Ui::set_toast_options`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ToastOptions {
    /// The corner or edge they gather at.
    pub position: ToastPosition,
    /// Older ones are hidden behind the others: 3 unless set, 8 at most.
    pub max_visible: usize,
    /// Distance from the edges of the window, `Edges::all(20.0)` by default. Give an edge more
    /// when there is a bar that toasts must not cover.
    pub margin: Edges,
    /// Narrower in windows that have no room for it. The default of 356 follows a
    /// [scaled](crate::theme::Theme::scaled) theme, another width is taken as it is.
    pub width: f32,
}

const WIDTH: f32 = 356.0;

impl Default for ToastOptions {
    fn default() -> Self {
        ToastOptions { position: ToastPosition::default(), max_visible: 3, margin: Edges::all(20.0), width: WIDTH }
    }
}

struct LiveToast {
    id: Id,
    toast: Toast,
    /// What it said before, fading out.
    old: Option<Toast>,
    /// Goes up with every change.
    run: u32,
    left: f32,
    /// Time of the last frame.
    seen: f64,
    closing: bool,
    /// How tall its content is, 0 until that is known.
    height: f32,
    /// Pulled by the pointer, and which way it was thrown.
    pull: f32,
    thrown: f32,
    speed: DragSpeed,
}

#[derive(Default)]
struct Toasts {
    /// Oldest first.
    live: Vec<LiveToast>,
    options: ToastOptions,
    pressed: Vec<Id>,
    count: u64,
    spread: bool,
    /// Nobody could see the last frame.
    unseen: bool,
    /// What the spread deck covered in the last frame.
    area: Rect,
    /// What had the keyboard focus before a toast got it.
    back: Option<Id>,
    /// The scale of the last frame, and for how many more frames nothing glides because it changed.
    scale: (f32, u8),
}

/// More than this are never kept; the oldest go first.
const KEPT: usize = 40;
const GAP: f32 = 10.0;
const RADIUS: f32 = 22.0;
/// Height of a single line, used until the real height is known.
const LOW: f32 = 48.0;

fn key() -> Id {
    Id::new("synex-toasts")
}

impl Ui {
    /// Say something in passing: `ui.toast("Saved")`. Works anywhere in the frame.
    pub fn toast(&mut self, text: impl Into<Arc<str>>) -> Id {
        self.show_toast(Toast::new(text))
    }
    /// Show a toast, or change the one with the same id. Returns its id.
    pub fn show_toast(&mut self, toast: Toast) -> Id {
        let now = self.time();
        self.request_repaint();
        self.with_state(key(), |s: &mut Toasts| {
            s.count += 1;
            let id = toast.id.unwrap_or_else(|| key().with(s.count));
            let left = toast.secs();
            s.pressed.retain(|p| *p != id);
            if let Some(l) = s.live.iter_mut().find(|l| l.id == id) {
                let same = l.toast.title == toast.title && l.toast.description == toast.description && l.toast.look == toast.look && l.toast.action == toast.action;
                let before = std::mem::replace(&mut l.toast, toast);
                if !same {
                    (l.old, l.run) = (Some(before), l.run.wrapping_add(1));
                }
                l.left = left;
                // One that is only updated stays in the hand of the user who is pulling it.
                if l.closing {
                    (l.closing, l.thrown, l.pull) = (false, 0.0, 0.0);
                }
                return id;
            }
            if s.live.len() >= KEPT {
                s.live.remove(0);
            }
            s.live.push(LiveToast {
                id,
                toast,
                old: None,
                run: 0,
                left,
                seen: now,
                closing: false,
                height: 0.0,
                pull: 0.0,
                thrown: 0.0,
                speed: DragSpeed::default(),
            });
            id
        })
    }
    /// Whether the button of this toast was pressed. Says so once.
    pub fn toast_action(&mut self, id: Id) -> bool {
        self.with_state(key(), |s: &mut Toasts| {
            let n = s.pressed.len();
            s.pressed.retain(|p| *p != id);
            s.pressed.len() < n
        })
    }
    /// Close a toast early.
    pub fn dismiss_toast(&mut self, id: Id) {
        self.with_state(key(), |s: &mut Toasts| s.live.iter_mut().filter(|l| l.id == id).for_each(|l| l.closing = true));
        self.request_repaint();
    }
    /// Close all of them.
    pub fn dismiss_all_toasts(&mut self) {
        self.with_state(key(), |s: &mut Toasts| s.live.iter_mut().for_each(|l| l.closing = true));
        self.request_repaint();
    }
    /// Whether this toast is still there.
    pub fn has_toast(&mut self, id: Id) -> bool {
        self.with_state(key(), |s: &mut Toasts| s.live.iter().any(|l| l.id == id && !l.closing))
    }
    /// Position, number and size of all toasts. Call it once or in every frame.
    pub fn set_toast_options(&mut self, o: ToastOptions) {
        self.with_state(key(), |s: &mut Toasts| s.options = o);
    }
}

/// Called at the end of every frame, so that apps need not place toasts themselves.
pub(crate) fn draw_toasts(ui: &mut Ui) {
    if ui.with_state(key(), |s: &mut Toasts| s.live.is_empty()) {
        return;
    }
    let mut s = ui.with_state(key(), std::mem::take::<Toasts>);
    draw(ui, &mut s);
    ui.set_state(key(), s);
}

fn draw(ui: &mut Ui, s: &mut Toasts) {
    let now = ui.time();
    let win = ui.window_size();
    let o = s.options;
    let max = o.max_visible.clamp(1, 8);
    // The theme of the window, whatever the toast was shown from.
    let scale = row_scale(ui);
    let (gap, corner, low_height) = (GAP * scale, RADIUS * scale, LOW * scale);
    let width = if o.width == WIDTH { WIDTH * scale } else { o.width };
    let width = if width.is_nan() { 80.0 } else { width.clamp(80.0, 2000.0) };
    // Where there is no room the toast gets narrower, and when nobody could read it any more,
    // the margins do, the wider one first.
    let spare = win.x - width.min(240.0 * scale).min(win.x * 0.84);
    let (left, right) = (o.margin.left.max(0.0), o.margin.right.max(0.0));
    let (left_edge, right_edge) = (left.min((spare - right).max(spare * 0.5)), right.min((spare - left).max(spare * 0.5)));
    let width = width.min(win.x - left_edge - right_edge).max(40.0);
    let (bottom, side) = (o.position.at_bottom(), o.position.side());
    // From the edge into the window.
    let inwards = if bottom { -1.0 } else { 1.0 };

    // --- What the pointer does ---
    let mut hovered = false;
    let mut dragging = false;
    for l in s.live.iter_mut() {
        let r = ui.interact(l.id, Sense::DRAG);
        hovered |= r.hovered;
        dragging |= r.pressed;
        if l.closing || !(r.drag_started || r.dragged || r.drag_stopped) {
            // The system may take the finger or the window away in the middle of it.
            if !l.closing && !r.pressed {
                l.pull = 0.0;
            }
            continue;
        }
        // At the sides it goes out sideways, in the middle over the near edge.
        l.pull += if side == 0.0 { r.drag_delta.y } else { r.drag_delta.x };
        l.speed.push(now, l.pull);
        let out = if side == 0.0 { -inwards } else { side };
        let at = if l.pull * out >= 0.0 { l.pull } else { -out * rubber_band(-l.pull * out, 40.0) };
        ui.set_animation(l.id.with("pull"), at);
        ui.set_cursor(CursorIcon::Grabbing);
        if r.drag_stopped {
            let v = l.speed.end(now).clamp(-5000.0, 5000.0);
            let reach = if side == 0.0 { 36.0 * scale } else { width * 0.32 };
            if (l.pull + v * 0.12) * out > reach {
                l.closing = true;
                l.thrown = out;
            }
            l.pull = 0.0;
            ui.impulse(l.id.with("pull"), v);
        }
    }
    let kept = s.spread && ui.pointer().is_some_and(|p| s.area.expand(gap).contains(p));
    // Somebody who reached the button with the keyboard gets the time to press it.
    let holder = ui.focused().and_then(|f| s.live.iter().position(|l| !l.closing && ui.focusable_in(l.id).contains(&f)));
    let focused = holder.is_some();
    if focused {
        // Escape closes the toast and not what is below it.
        ui.top_dismissable().into_iter().for_each(|o| ui.keep_escape(o));
    } else {
        s.back = ui.focused();
    }
    if let Some(l) = holder.and_then(|i| s.live.get_mut(i))
        && ui.consume_key(Modifiers::NONE, Key::Escape)
    {
        l.closing = true;
    }
    let busy = hovered || dragging || kept || focused;
    s.spread = busy;

    // --- Time ---
    // It stands still while nobody can see the window.
    let unseen = std::mem::replace(&mut s.unseen, ui.is_unseen()) || s.unseen;
    for l in s.live.iter_mut() {
        // Without motion nobody asks for frames in between, so look at the clock.
        let step = if ui.reduced_motion() { (now - l.seen) as f32 } else { ui.dt() };
        l.seen = now;
        if !busy && !unseen && !l.closing {
            l.left -= step;
            l.closing |= l.left <= 0.0;
        }
    }
    let running = |l: &LiveToast| !l.closing && l.left.is_finite();
    if !busy && !s.unseen && s.live.iter().any(running) {
        if ui.reduced_motion() {
            let next = s.live.iter().filter(|l| running(l)).fold(f32::MAX, |m, l| m.min(l.left));
            ui.request_repaint_after(next.max(0.02));
        } else {
            ui.clock_runs();
        }
    }

    // --- Places, newest first ---
    // In a theme of another scale the words are larger or smaller at once, and so is their place.
    let by = if s.scale.0 > 0.0 { scale / s.scale.0 } else { 1.0 };
    s.scale = (scale, if by != 1.0 { 3 } else { s.scale.1.saturating_sub(1) });
    let jumps = s.scale.1 > 0;
    for l in s.live.iter_mut() {
        if by != 1.0 {
            // What was measured is still the old one.
            l.height = (l.height * by).max(low_height);
            continue;
        }
        // Rounded to whole pixels, the height depends on the place, which depends on the height.
        // Following every pixel would never come to rest.
        if let Some(r) = ui.rect_of(l.id.with("content").with(l.run)).filter(|r| (r.h.max(low_height) - l.height).abs() > 1.0) {
            l.height = r.h;
        }
        l.height = l.height.max(low_height);
    }
    let heights: Vec<f32> = s.live.iter().map(|l| l.height).collect();
    let front = s.live.iter().zip(&heights).rev().find(|(l, _)| !l.closing).map_or(low_height, |(_, h)| *h);
    let mut depth = 0usize;
    let mut stacked = 0.0;
    let mut places = vec![None; s.live.len()];
    for i in (0..s.live.len()).rev() {
        if s.live[i].closing {
            continue;
        }
        if depth < max {
            places[i] = Some((depth, if busy { stacked } else { 11.0 * scale * depth as f32 }));
            stacked += heights[i] + gap;
        }
        depth += 1;
    }
    let x = match side {
        s if s < 0.0 => left_edge,
        // In the middle of the window, unless a margin is in the way.
        0.0 => ((win.x - width) * 0.5).min(win.x - right_edge - width).max(left_edge),
        _ => win.x - right_edge - width,
    };
    let tall = (stacked - gap).max(0.0);
    // Clear of the title bar of a frameless window.
    let edge_y = if bottom { o.margin.bottom } else { o.margin.top.max(ui.title_bar_height() + 6.0) };
    let edge_y = edge_y.max(0.0).min((win.y - low_height).max(0.0) * 0.5);
    s.area = rect(x, if bottom { win.y - edge_y - tall } else { edge_y }, width, tall);

    // --- Drawing, oldest first ---
    let mut gone = Vec::new();
    for (i, l) in s.live.iter_mut().enumerate() {
        let id = l.id;
        let v = ui.presence(id, !l.closing, if l.closing { Spring::new(0.30, 1.0) } else { Spring::new(0.46, 0.76) });
        let Some(v) = v else {
            gone.push(id);
            continue;
        };
        // One that closes stays where it is.
        let place = places[i].or_else(|| if l.closing { ui.state(id.with("place")) } else { None });
        ui.set_state(id.with("place"), place);
        let hidden = place.is_none();
        let (d, y) = place.unwrap_or((max, if busy { stacked } else { 11.0 * scale * max as f32 }));
        let spring = Spring::new(0.38 + 0.03 * d as f32, 0.78);
        // Laid out where it will come to rest, so that text at rest is sharp.
        let rest = y;
        let tall = if busy || d == 0 { heights[i] } else { front };
        if jumps {
            ui.set_animation(id.with("y"), y);
            ui.set_animation(id.with("height"), tall);
        }
        let y = ui.animate(id.with("y"), y, spring) - rest;
        let shrink = ui.animate(id.with("shrink"), if busy { 0.0 } else { 0.055 * d as f32 }, spring);
        let seen = ui.animate(id.with("seen"), if hidden { 0.0 } else { 1.0 }, Spring::SMOOTH).clamp(0.0, 1.0);
        let words = ui.animate(id.with("words"), if busy || d == 0 { 1.0 } else { 0.0 }, Spring::new(0.28, 1.0)).clamp(0.0, 1.0);
        // Behind the front one they all have its size; nothing peeks out.
        let height = ui.animate(id.with("height"), tall, spring);
        let pull_goal = l.thrown * if side == 0.0 { height + edge_y * 2.0 } else { width + if side < 0.0 { left_edge } else { right_edge } * 2.0 };
        let pull = if l.pull == 0.0 { ui.animate(id.with("pull"), pull_goal, Spring::new(0.36, 0.9)) } else { ui.animate(id.with("pull"), l.pull, Spring::TIGHT) };
        if hidden && seen < 0.01 {
            continue;
        }

        let known = ui.rect_of(id).is_some();
        let resp_hover = ui.interact(id, Sense::DRAG);
        let near = ui.animate_bool(id.with("near"), resp_hover.hovered || resp_hover.pressed, Spring::SNAPPY);
        ui.describe(id, Semantics::new(Role::Alert, &*l.toast.title).value(l.toast.description.as_deref().unwrap_or_default()));
        let edge = if l.closing && l.thrown == 0.0 {
            // Leave towards the side, without crossing the others.
            if side == 0.0 { vec2(0.0, -inwards * 24.0 * scale * (1.0 - v)) } else { vec2(side * 60.0 * scale * (1.0 - v), 0.0) }
        } else if l.thrown != 0.0 {
            Vec2::ZERO
        } else {
            vec2(0.0, -inwards * (height + edge_y) * (1.0 - v))
        };
        let pulled = if side == 0.0 { vec2(0.0, pull) } else { vec2(pull, 0.0) };
        let far = 1.0 - 0.7 * (pull.abs() / (width * 0.9)).min(1.0);
        let material = l.toast.material.as_deref().copied().unwrap_or(ui.material());
        let (acted, close) = ui.with_material(material, |ui| {
            let t = ui.theme();
            let mut glass = t.glass_overlay;
            glass.shadow_blur = 34.0;
            glass.shadow_y = 12.0;
            glass.shadow *= 0.85;
            glass.glow += 0.2 * near;
            let inset = edge_y + rest;
            let (left, right) = if side > 0.0 { (None, Some(right_edge)) } else { (Some(x), None) };
            let (top, low) = if bottom { (None, Some(inset)) } else { (Some(inset), None) };
            let touch = Some((resp_hover.pointer.unwrap_or_default(), 0.25 * near.clamp(0.0, 1.0)));
            // Every toast is a layer of its own, so its glass bends the ones behind.
            let layer = Node::new(id.with("layer"), Style::row()).overlay(Placement::Fill).priority(50).inert(l.closing || hidden);
            let card = Node::new(id, Style::column().width(width).height(height.max(1.0)).absolute(left, top, right, low))
                .glass(glass, corner, GlassState { amount: v.min(1.0) * seen, touch })
                .opacity(if known { (v * 1.5).min(1.0) * seen * far } else { 0.0 })
                .scale((1.0 - shrink) * (0.9 + 0.1 * v))
                .origin(0.5, if bottom { 0.0 } else { 1.0 })
                .offset(vec2(0.0, inwards * y) + edge + pulled);
            // It turns only while somebody can see it.
            if l.toast.look == ToastLook::Loading && !ui.reduced_motion() && !ui.is_unseen() {
                ui.request_repaint();
            }

            let swap = ui.animate_from(id.with(("swap", l.run)), if l.run == 0 { 1.0 } else { 0.0 }, 1.0, Spring::new(0.42, 0.62));
            // Faded out completely by then.
            if swap >= 0.7 {
                l.old = None;
            }
            let total = l.toast.secs();
            let line = match l.toast.progress {
                Some(p) => Some(ui.animate(id.with("progress"), p, Spring::SMOOTH).clamp(0.0, 1.0)),
                None if total.is_finite() && total > 0.0 && !ui.reduced_motion() => Some((l.left / total).clamp(0.0, 1.0)),
                None => None,
            };
            let tint = look_color(ui, l.toast.look);
            let mut acted = false;
            let mut close = false;
            ui.add(layer, |ui| {
                ui.add(card, |ui| {
                    let fill = || Style::column().absolute(Some(0.0), Some(0.0), Some(0.0), Some(0.0));
                    ui.add(Node::new(id.with("clip"), fill()).clip(corner), |ui| {
                        if let Some(old) = &l.old {
                            let place = Style::column().absolute(Some(0.0), Some(0.0), Some(0.0), None);
                            let n = Node::new(id.with("old"), place).opacity(words * (1.0 - smoothstep(0.1, 0.7, swap))).inert(true);
                            let run = l.run.wrapping_sub(1);
                            ui.add(n, |ui| content(ui, id.with("content").with(run), old, 1.0 - 0.5 * swap.clamp(0.0, 1.0)));
                        }
                        let n = Node::new(id.with("new"), Style::column().shrink(0.0)).opacity(words * smoothstep(0.0, 0.6, swap));
                        acted = ui.add(n, |ui| content(ui, id.with("content").with(l.run), &l.toast, 0.4 + 0.6 * swap));
                        if let Some(k) = line {
                            ui.leaf(Node::new(id.with("line"), fill()).opacity(words).paint(move |p, r| {
                                let r = rect(r.x + corner - 2.0 * scale, r.bottom() - 6.0 * scale, r.w - corner * 2.0 + 4.0 * scale, 2.0 * scale);
                                p.rect(r, 1.0 * scale, tint.fade(0.16));
                                p.rect(rect(r.x, r.y, r.w * k, r.h), 1.0 * scale, tint.fade(0.85));
                            }));
                        }
                    });
                    // The cross sits on the corner and only comes out for the pointer.
                    if near > 0.01 {
                        let cross = id.with("cross");
                        let c = ui.interact(cross, Sense::TAP);
                        ui.describe(cross, Semantics::new(Role::Button, "Close"));
                        let over = ui.animate_bool(cross.with("over"), c.hovered, Spring::SMOOTH).clamp(0.0, 1.0);
                        close = c.clicked;
                        let mut g = ui.theme().glass_lifted();
                        g.brightness += 0.04 * over;
                        g.blur = 8.0;
                        let fg = t.text.fade(0.75 + 0.25 * over);
                        let place = Style::row().size(22.0 * scale, 22.0 * scale).absolute(Some(-6.0 * scale), Some(-6.0 * scale), None, None);
                        let n = Node::new(cross, place)
                            .scale((0.5 + 0.5 * near) * (1.0 + 0.08 * over))
                            .opacity(near)
                            .glass(g, 11.0 * scale, GlassState { amount: near.clamp(0.0, 1.0), touch: None })
                            .paint(move |p, r| p.icon(icons::CLOSE, r.centered_square(12.0 * scale), fg));
                        ui.leaf(n);
                    }
                });
            });
            (acted, close)
        });
        if acted && !l.closing {
            s.pressed.push(id);
        }
        if acted || close {
            l.closing = true;
            ui.request_repaint();
        }
    }
    if holder.and_then(|i| s.live.get(i)).is_some_and(|l| l.closing) {
        match s.back.filter(|b| ui.can_focus(*b)) {
            Some(b) => ui.focus(b),
            None => ui.clear_focus(),
        }
    }
    s.live.retain(|l| !gone.contains(&l.id));
    // Answers nobody asked for do not pile up.
    let n = s.pressed.len();
    s.pressed.drain(..n.saturating_sub(KEPT));
}

fn look_color(ui: &Ui, look: ToastLook) -> Color {
    let t = ui.theme();
    match look {
        ToastLook::Status(k) => k.color(ui),
        ToastLook::Loading => t.accent,
        ToastLook::Plain => t.text.with_alpha(0.7),
    }
}

/// Icon, words and button. Returns whether the button was pressed.
fn content(ui: &mut Ui, id: Id, toast: &Toast, pop: f32) -> bool {
    let t = ui.theme();
    let k = row_scale(ui);
    let color = look_color(ui, toast.look);
    let ink = if t.is_dark() { color.lighten(0.15) } else { color };
    let style = Style::row().gap(12.0 * k).padding((16.0 * k, 12.0 * k, 12.0 * k, 13.0 * k)).min_height(LOW * k).shrink(0.0);
    ui.add(Node::new(id, style), |ui| {
        ui.with_scope(id.with("scope"), |ui| {
            let icon = toast.icon.or(match toast.look {
                ToastLook::Status(k) => Some(k.icon()),
                _ => None,
            });
            if toast.look == ToastLook::Loading && toast.icon.is_none() {
                let turn = if ui.reduced_motion() { 0.0 } else { (ui.time() * 5.2 % std::f64::consts::TAU) as f32 };
                let track = t.text.fade(0.16);
                ui.leaf(Node::new(id.with("spinner"), Style::row().size(20.0 * k, 20.0 * k).shrink(0.0)).scale(pop).paint(move |p, r| {
                    p.arc(r.center(), 7.6 * k, 2.2 * k, 0.0, std::f32::consts::TAU, track);
                    p.arc(r.center(), 7.6 * k, 2.2 * k, turn, 1.7, ink);
                }));
            } else if let Some(i) = icon {
                ui.add(Node::new(id.with("sign"), Style::row().shrink(0.0)).scale(pop), |ui| icon_node(ui, i, 20.0 * k, ink));
            }
            super::column().gap(1.0 * k).grow(1.0).show(ui, |ui| {
                Label::new(toast.title.clone()).font(t.body_strong.clone()).max_lines(2).show(ui);
                if let Some(d) = &toast.description {
                    Label::new(d.clone()).text_size(13.0 * k).tone(Tone::Secondary).max_lines(3).show(ui);
                }
            });
            toast.action.as_ref().is_some_and(|a| Button::new(a.clone()).small().show(ui).clicked())
        })
    })
}
