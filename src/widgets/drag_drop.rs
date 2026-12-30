//! Dragging things from one widget to another.

use crate::anim::Spring;
use crate::geom::{Vec2, vec2};
use crate::id::Id;
use crate::input::{CursorIcon, Key, Modifiers};
use crate::style::Style;
use crate::ui::{Node, Placement, Response, Sense, Ui};
use std::any::Any;

/// Above dialogs and toasts, below tooltips.
const PRIORITY: i32 = 90;
/// How much is left of a widget while it is in the hand.
const FADED: f32 = 0.35;

/// What is on its way from one widget to another.
pub(crate) struct Dragging {
    from: Id,
    /// Gone as soon as somebody took it.
    payload: Option<Box<dyn Any>>,
    /// Where the pointer holds it, and how wide it is.
    grab: Vec2,
    width: f32,
    /// Top left corner of its picture.
    at: Vec2,
    phase: Phase,
    /// Who wanted it in the last frame, and the innermost of them under the pointer.
    targets: Vec<Id>,
    over: Option<Id>,
    /// The widget it comes from is still shown.
    seen: bool,
    /// Frames until it counts as let go. It was moved and let go in the frame in which it was
    /// taken, when nobody could say yet that they want it.
    late: u8,
}

#[derive(Clone, Copy, PartialEq)]
enum Phase {
    Held,
    /// Let go in this frame, above `over`.
    Dropped,
    /// Nobody wanted it, so it goes home.
    Back,
    Taken,
}

/// Called at the start of a frame, so that it does not matter whether the target or the widget
/// that is dragged comes first.
pub(crate) fn step_drag(ui: &mut Ui) {
    let Some(mut d) = ui.drag.take() else { return };
    let targets = std::mem::take(&mut d.targets);
    if !std::mem::take(&mut d.seen) {
        // The widget it was taken from is gone, by a drop for example.
        return;
    }
    match d.phase {
        Phase::Held => {
            let r = ui.interact(d.from, Sense::NONE);
            d.over = innermost(ui, &targets);
            let let_go = r.drag_stopped || d.late == 1;
            if d.late > 0 {
                d.late -= 1;
                ui.request_repaint();
            }
            if ui.consume_key(Modifiers::NONE, Key::Escape) {
                ui.let_go();
                d.go(ui, Phase::Back);
            } else if let_go && d.over.is_some() {
                d.go(ui, Phase::Dropped);
            } else if !r.dragged && d.late == 0 {
                d.go(ui, Phase::Back);
            } else {
                scroll_near_edges(ui);
            }
        }
        Phase::Dropped => {
            let next = if d.payload.is_none() { Phase::Taken } else { Phase::Back };
            d.go(ui, next);
        }
        Phase::Back | Phase::Taken => {}
    }
    ui.drag = Some(d);
}

impl Dragging {
    fn go(&mut self, ui: &mut Ui, next: Phase) {
        self.phase = next;
        if next != Phase::Dropped {
            self.over = None;
            ui.set_animation(self.leaving(), 0.0);
        }
        ui.request_repaint();
    }
    fn leaving(&self) -> Id {
        self.from.with("drag-leaving")
    }
    fn holds<T: 'static>(&self) -> bool {
        self.payload.as_ref().is_some_and(|p| p.is::<T>())
    }
}

/// The target under the pointer; of several inside each other the innermost one.
fn innermost(ui: &Ui, targets: &[Id]) -> Option<Id> {
    let p = ui.pointer()?;
    let top = ui.under_pointer();
    let over = |id: &Id| {
        // Something that does not react to the pointer itself lies on what does.
        ui.is_under_pointer(*id) || ui.screen_rect(*id).is_some_and(|r| r.contains(p)) && top.is_none_or(|t| ui.ancestors(*id).any(|a| a == t))
    };
    targets.iter().copied().filter(over).max_by_key(|id| ui.ancestors(*id).count())
}

/// Scroll on while something is held near an end of what the pointer is in.
fn scroll_near_edges(ui: &mut Ui) {
    let (Some(p), Some(top)) = (ui.pointer(), ui.under_pointer()) else { return };
    let areas: Vec<Id> = std::iter::once(top).chain(ui.ancestors(top)).filter(|a| ui.hidden_in(*a) != Vec2::ZERO).collect();
    for area in areas {
        let (Some(r), hidden, at) = (ui.screen_rect(area), ui.hidden_in(area), ui.scroll_offset(area)) else { continue };
        let push = |p: f32, from: f32, to: f32| {
            let zone = ((to - from) * 0.25).clamp(1.0, 44.0);
            (((p - (to - zone)) / zone).clamp(0.0, 1.0) - (((from + zone) - p) / zone).clamp(0.0, 1.0)) * 1100.0 * ui.dt()
        };
        let by = vec2(if hidden.x > 0.0 { push(p.x, r.x, r.right()) } else { 0.0 }, if hidden.y > 0.0 { push(p.y, r.y, r.bottom()) } else { 0.0 });
        let to = (at + by).max(Vec2::ZERO).min(hidden);
        if to.distance(at) > 0.01 {
            // At once, because a spring would lag behind all the time.
            ui.set_animation(area.with("x"), to.x);
            ui.set_animation(area.with("y"), to.y);
            ui.scroll_to(area, to);
            return;
        }
    }
}

impl Ui {
    /// Let a widget be dragged to a [`drop_target`](Ui::drop_target). Call it in every frame, right
    /// after the widget was shown. `payload` is asked for once, when the user begins to drag, and
    /// `ghost` draws what follows the pointer: usually the same widget again, or a card with a few
    /// words. It is as wide as the widget, does not react to anything and keeps out of the way of
    /// the pointer.
    ///
    /// Returns whether the widget is in the hand. Meanwhile it is faded; let go where nobody
    /// wants it, the ghost flies back to it. Escape gives up. A finger has to rest on it for a
    /// moment first in something that scrolls. The drag ends when the widget goes away, for
    /// example because its row in a [`VirtualList`](super::VirtualList) is scrolled out of view.
    ///
    /// The keyboard has no way to drag, so offer the same in a menu or with a shortcut.
    ///
    /// ```no_run
    /// # use synex_ui::prelude::*;
    /// # fn demo(ui: &mut Ui, tasks: &mut Vec<String>, done: &mut Vec<String>) {
    /// fn card(ui: &mut Ui, task: &str) -> Response {
    ///     let id = ui.make_id(task);
    ///     let r = ui.interact(id, Sense::HOVER);
    ///     Panel::card().id(id).show(ui, |ui| ui.label(task));
    ///     r
    /// }
    /// for (i, task) in tasks.iter().enumerate() {
    ///     let r = card(ui, task);
    ///     ui.drag_source(&r, || i, |ui| card(ui, task));
    /// }
    ///
    /// let bin = Id::new("done");
    /// let over = ui.drop_hovered::<usize>(bin);
    /// let tint = Color::white(if over { 0.3 } else { 0.1 });
    /// Panel::card().id(bin).tint(tint).show(ui, |ui| ui.label("Done"));
    /// if let Some(i) = ui.drop_target::<usize>(bin) {
    ///     done.push(tasks.remove(i));
    /// }
    /// # }
    /// ```
    pub fn drag_source<T: 'static, R>(&mut self, r: &Response, payload: impl FnOnce() -> T, ghost: impl FnOnce(&mut Ui) -> R) -> bool {
        if self.is_echo() || !r.enabled {
            return false;
        }
        if r.drag_started && self.drag.as_ref().is_none_or(|d| d.phase != Phase::Held) {
            let pointer = self.pointer().unwrap_or_default();
            // The pointer has moved a little before this counted as dragging.
            let grab = pointer - r.drag_delta - r.rect.min();
            self.drag = Some(Box::new(Dragging {
                from: r.id,
                payload: Some(Box::new(payload())),
                grab,
                width: r.rect.w,
                at: r.rect.min(),
                phase: Phase::Held,
                targets: Vec::new(),
                over: None,
                seen: true,
                late: if r.drag_stopped { 2 } else { 0 },
            }));
            self.set_animation(r.id.with("drag-lift"), 0.0);
            self.set_animation(r.id.with("drag-leaving"), 0.0);
            self.request_repaint();
        }
        let Some(mut d) = self.drag.take_if(|d| d.from == r.id) else {
            self.make_draggable(r.id, 1.0);
            return false;
        };
        d.seen = true;
        let held = matches!(d.phase, Phase::Held | Phase::Dropped);
        if let Some(p) = self.pointer().filter(|_| held) {
            d.at = p - d.grab;
            self.set_cursor(CursorIcon::Grabbing);
        }
        // Up into the hand, and down again where it can be let go.
        let up = if held && d.over.is_none() { 1.0 } else { 0.0 };
        let lift = self.animate_from(r.id.with("drag-lift"), 0.0, up, Spring::SNAPPY);
        let spring = if d.phase == Phase::Taken { Spring::new(0.16, 1.0) } else { Spring::new(0.34, 0.95) };
        let gone = if held { 0.0 } else { self.animate(d.leaving(), 1.0, spring).clamp(0.0, 1.0) };
        // On its way home the ghost becomes the widget when it is there; two of them would blur.
        let back = if d.phase == Phase::Taken || gone > 0.995 { gone } else { 0.0 };
        self.make_draggable(r.id, FADED + (1.0 - FADED) * back);
        if gone > 0.995 {
            return false;
        }
        let (at, opacity, scale) = match d.phase {
            Phase::Taken => (d.at, 0.94 * (1.0 - gone), 1.0 - 0.12 * gone),
            Phase::Back => (d.at.lerp(r.rect.min(), gone), 0.94 + 0.06 * gone, 1.0),
            _ => (d.at, 0.94, 1.0),
        };
        let id = r.id.with("drag-ghost");
        let hand = (d.grab.x / d.width.max(1.0)).clamp(0.0, 1.0);
        let layer = Node::new(id.with("layer"), Style::column()).overlay(Placement::Fill).priority(PRIORITY).inert(true);
        let node = Node::new(id, Style::column().width(d.width).absolute(Some(at.x), Some(at.y), None, None))
            .opacity(opacity)
            .scale(scale * (1.0 + 0.035 * lift))
            .origin(hand, 0.5);
        self.drag = Some(d);
        self.add(layer, |ui| ui.add(node, |ui| _ = ui.echo(|ui| ui.with_scope(id, ghost))));
        held
    }
    /// What was dropped on this widget in this frame, if it is a `T`. The widget may be any node
    /// with this id, also a [`Panel`](super::Panel) or a [`Container`](super::Container). Ask in
    /// every frame, before or after the widget is shown: only who asks is a target. Of targets
    /// inside each other the innermost one gets it.
    ///
    /// Use a type of your own for what is dragged, such as `struct TaskId(u64)`, so that nothing
    /// else fits. See [`drag_source`](Ui::drag_source) for an example.
    pub fn drop_target<T: 'static>(&mut self, id: Id) -> Option<T> {
        if self.is_echo() || !self.is_enabled() {
            return None;
        }
        let d = self.drag.as_mut().filter(|d| d.holds::<T>())?;
        d.targets.push(id);
        if d.phase != Phase::Dropped || d.over != Some(id) {
            return None;
        }
        let taken = d.payload.take()?.downcast::<T>().ok()?;
        self.request_repaint();
        Some(*taken)
    }
    /// Whether something is held above this [`drop_target`](Ui::drop_target) that it would get now.
    /// For lighting it up.
    pub fn drop_hovered<T: 'static>(&self, id: Id) -> bool {
        self.drag.as_ref().is_some_and(|d| d.phase == Phase::Held && d.over == Some(id) && d.holds::<T>())
    }
    /// Look at what is being dragged, if it is a `T`: to show where it can go, or to ask for it
    /// only where it fits. `None` while nothing is dragged.
    ///
    /// ```no_run
    /// # use synex_ui::prelude::*;
    /// # struct File { folder: usize }
    /// # fn demo(ui: &mut Ui, folder: usize, id: Id) {
    /// // Not into the folder in which it is already.
    /// if ui.dragged(|f: &File| f.folder != folder) == Some(true) {
    ///     let dropped = ui.drop_target::<File>(id);
    /// }
    /// # }
    /// ```
    pub fn dragged<T: 'static, R>(&self, f: impl FnOnce(&T) -> R) -> Option<R> {
        let d = self.drag.as_ref().filter(|d| matches!(d.phase, Phase::Held | Phase::Dropped))?;
        d.payload.as_ref()?.downcast_ref::<T>().map(f)
    }
}
