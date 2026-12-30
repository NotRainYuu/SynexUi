//! Dialogs and alerts: glass sheets that take over until they are answered.

use super::button::icon_node;
use super::list::{given, row_scale};
use super::{Button, ControlSize, ScrollArea, Tone};
use crate::anim::Spring;
use crate::color::{Color, Fill};
use crate::geom::{Edges, Radii, vec2};
use crate::icons::{self, Icon};
use crate::id::Id;
use crate::input::{Event, Key, Modifiers};
use crate::paint::{GlassState, Shadow};
use crate::style::{Align, Justify, Len, Style, Styled};
use crate::text::{TextSpec, TextStyle};
use crate::theme::Glass;
use crate::ui::{Node, Placement, Role, Semantics, Sense, Ui};
use std::sync::Arc;

// --- What everything modal has in common ---------------------------------------

/// Overlay priority of the lowest modal surface. Above popovers, below toasts.
const MODAL_PRIORITY: i32 = 10;

/// Modal surfaces on the screen, lowest first.
#[derive(Clone, Default)]
struct ModalStack(Vec<Stacked>);

#[derive(Clone, Copy)]
struct Stacked {
    id: Id,
    /// When it was added.
    at: f64,
    /// 0 while it is open, 1 in the frame in which it closes, then 2. Right after that frame the
    /// app may take it back, to ask whether to discard something, and then it keeps its place
    /// below the question.
    closed: u8,
}

fn stack_key() -> Id {
    Id::new("synex-modals")
}

/// Surfaces that are open and were shown in this frame.
#[derive(Clone, Default)]
struct Shown(Vec<(Id, f64)>);

fn shown_key() -> Id {
    Id::new("synex-shown")
}

/// Call at the end of a frame. An app may write `if open { dialog.show(..) }`: then nobody says
/// that the dialog was closed, and the focus is given back here.
pub(crate) fn return_focus(ui: &mut Ui) {
    let now = ui.time();
    let shown: Shown = ui.state(shown_key());
    let (here, gone): (Vec<_>, Vec<_>) = shown.0.into_iter().partition(|s| s.1 == now);
    if gone.is_empty() {
        return;
    }
    ui.set_state(shown_key(), Shown(here));
    for (id, _) in gone.into_iter().rev() {
        FocusTrail::end(ui, id);
    }
}

/// Whether a widget is in a surface, or in something that was opened from there.
pub(crate) fn is_inside(ui: &Ui, widget: Id, surface: Id) -> bool {
    ui.ancestors(widget).any(|a| a == surface)
}

/// Where the focus goes when a surface closes. Stored under the id of the surface.
#[derive(Clone, Default)]
pub(crate) struct FocusTrail {
    /// What had the focus before, and what the surface around that would give it back to. The
    /// first one that is still there gets it.
    before: Vec<Id>,
    closed: bool,
}

impl FocusTrail {
    /// Call when a surface opens, before it takes the focus.
    pub(crate) fn begin(ui: &mut Ui, id: Id) {
        let now = ui.focus_and_next().0;
        let mut before = now.map_or(Vec::new(), |f| Self::from(ui, f));
        if let Some(below) = Modal::topmost(ui, id) {
            before.extend(ui.state::<FocusTrail>(below).before);
        }
        Self::set(ui, id, before);
    }
    /// Call in every frame in which the surface is open.
    pub(crate) fn here(ui: &mut Ui, id: Id) {
        let now = ui.time();
        ui.with_state(shown_key(), |s: &mut Shown| match s.0.iter_mut().find(|s| s.0 == id) {
            Some(s) => s.1 = now,
            None => s.0.push((id, now)),
        });
    }
    /// The surface closed in the last frame, but the app opened it again. `inner` had the focus.
    pub(crate) fn resume(ui: &mut Ui, id: Id, inner: Id) {
        ui.with_state(id, |t: &mut FocusTrail| t.closed = false);
        ui.focus(inner);
    }
    /// The focus was at `f` and is taken away from there.
    fn add(ui: &mut Ui, id: Id, f: Id) {
        let mut before = Self::from(ui, f);
        before.extend(ui.state::<FocusTrail>(id).before);
        Self::set(ui, id, before);
    }
    fn set(ui: &mut Ui, id: Id, all: Vec<Id>) {
        let mut before = Vec::new();
        for f in all {
            if !before.contains(&f) && before.len() < 16 {
                before.push(f);
            }
        }
        ui.set_state(id, FocusTrail { before, closed: false });
    }
    fn from(ui: &mut Ui, f: Id) -> Vec<Id> {
        let around: Vec<Id> = ui.ancestors(f).collect();
        std::iter::once(f).chain(around.into_iter().flat_map(|a| ui.state::<FocusTrail>(a).before)).collect()
    }

    /// Whether something around a widget or surface is closing, which takes it along.
    pub(crate) fn is_leaving(ui: &mut Ui, id: Id) -> bool {
        let around: Vec<Id> = ui.ancestors(id).collect();
        around.into_iter().any(|a| ui.state::<FocusTrail>(a).closed)
    }

    /// Call when a surface closes: gives the focus back, unless it has moved on already.
    pub(crate) fn end(ui: &mut Ui, id: Id) {
        let before = Self::close(ui, id);
        let (now, next) = ui.focus_and_next();
        if next.is_some() || now.is_some_and(|f| !is_inside(ui, f, id)) {
            return;
        }
        // Another modal surface that is still open keeps everything else out of reach.
        let top = Modal::topmost(ui, id);
        let back = before.into_iter().find(|b| ui.can_focus(*b) && top.is_none_or(|t| is_inside(ui, *b, t)) && !Self::is_leaving(ui, *b));
        match back {
            Some(b) => ui.focus(b),
            None => ui.clear_focus(),
        }
    }
    /// Like [`end`](Self::end) for a surface that does not have the focus. Returns what had it before.
    pub(crate) fn close(ui: &mut Ui, id: Id) -> Vec<Id> {
        ui.with_state(shown_key(), |s: &mut Shown| s.0.retain(|s| s.0 != id));
        ui.with_state(id, |s: &mut FocusTrail| {
            s.closed = true;
            s.before.clone()
        })
    }
}

#[derive(Clone, Copy, Default)]
struct ModalState {
    open: bool,
    priority: i32,
    /// There is another one below.
    nested: bool,
    /// Nothing modal was on top of it in the last frame, not even a menu.
    front: bool,
    /// It has to find something inside to focus.
    seeking: bool,
    /// What had the focus inside last.
    inner: Option<Id>,
    /// What had the focus although it is out of reach.
    stray: Option<Id>,
}

/// Order, focus and backdrop of a modal surface; shared by dialogs, alerts and sheets.
pub(crate) struct Modal {
    pub id: Id,
    /// How many modal surfaces lie on top of this one, animated.
    pub depth: f32,
    /// The app wants it, and the surface it is in is not closing.
    pub open: bool,
    /// It closes in this frame. The app may open it again at once, so it is still drawn.
    pub closing: bool,
    /// Nothing modal is on top of it.
    pub top: bool,
    priority: i32,
    /// 1 when something modal below it darkens the window already, animated.
    nested: f32,
}

impl Modal {
    /// Whether the user wants to leave: Escape or a click beside the surface.
    pub(crate) fn wants_out(ui: &mut Ui, id: Id, open: bool) -> bool {
        let outside = ui.interact(id, Sense::TAP).clicked;
        if open && outside {
            // The press took the focus away. If the surface stays, it goes back.
            ui.with_state(id, |s: &mut ModalState| s.seeking = true);
        }
        open && (ui.escape_pressed(id) || outside)
    }

    /// The open modal surface on top, apart from `id` and what was opened in it.
    fn topmost(ui: &mut Ui, id: Id) -> Option<Id> {
        let (now, stack): (f64, ModalStack) = (ui.time(), ui.state(stack_key()));
        let shown = |e: &&Stacked| e.closed == 0 && (e.at == now || ui.rect_of(e.id).is_some());
        stack.0.iter().rev().filter(shown).map(|e| e.id).find(|e| *e != id && !is_inside(ui, *e, id))
    }

    /// For something that is not modal at the moment, but may have been before.
    pub(crate) fn forget(ui: &mut Ui, id: Id) {
        ui.with_state(stack_key(), |s: &mut ModalStack| s.0.retain(|e| e.id != id));
        ui.set_state(id, ModalState::default());
    }

    /// Call every frame, open or not. `prefer` gets the focus when there is no text field.
    pub(crate) fn begin(ui: &mut Ui, id: Id, open: bool, prefer: Option<Id>) -> Modal {
        let open = open && !FocusTrail::is_leaving(ui, id);
        let now = ui.time();
        let mut stack: ModalStack = ui.state(stack_key());
        // Forget surfaces the app no longer shows.
        stack.0.retain(|e| ui.rect_of(e.id).is_some() || e.at == now);
        let mut resumed = false;
        match stack.0.iter().position(|e| e.id == id) {
            Some(i) if open && stack.0[i].closed < 2 => resumed = std::mem::take(&mut stack.0[i].closed) == 1,
            None if !open => {}
            Some(i) if !open => stack.0[i].closed = (stack.0[i].closed + 1).min(2),
            // It goes on top of the others, also if it was just fading out.
            _ => {
                stack.0.retain(|e| e.id != id);
                stack.0.push(Stacked { id, at: now, closed: 0 });
            }
        }
        let at = stack.0.iter().position(|e| e.id == id);
        let above = at.map_or(0, |i| stack.0[i + 1..].iter().filter(|e| e.closed == 0).count());
        let nested = at.is_some_and(|i| stack.0[..i].iter().any(|e| e.closed < 2));
        // A menu or the command palette may be in front as well.
        let modal = ui.modal_on_screen();
        let covered = above > 0 || modal.is_some_and(|m| !stack.0.iter().any(|e| e.id == m));
        let closing = at.is_some_and(|i| stack.0[i].closed == 1);
        ui.set_state(stack_key(), stack);

        let mut s: ModalState = ui.state(id);
        if ui.rect_of(id).is_none() {
            // It was not on the screen, so it opens anew, even if nobody said that it was closed.
            s = ModalState::default();
        }
        if let Some(i) = at {
            s.priority = MODAL_PRIORITY + (i as i32).min(30);
        }
        if open {
            s.nested = nested;
            FocusTrail::here(ui, id);
        }
        // The app may have asked for something inside already.
        let (focus, next) = ui.focus_and_next();
        if open && !s.open {
            if resumed {
                ui.with_state(id, |t: &mut FocusTrail| t.closed = false);
            } else {
                FocusTrail::begin(ui, id);
                (s.inner, s.stray) = (None, None);
            }
            if !covered && next.is_none() {
                match s.inner.filter(|f| ui.rect_of(*f).is_some()) {
                    Some(f) => ui.focus(f),
                    None => ui.clear_focus(),
                }
            }
            s.front = false;
            ui.request_repaint();
        }
        if !open && s.open {
            FocusTrail::end(ui, id);
            ui.request_repaint();
        }
        // From the second frame on it is known what can have the focus.
        let front = open && !covered && modal == Some(id);
        s.seeking = open && (s.seeking || front && !s.front);
        if front && next.is_some() {
            ui.request_repaint();
        } else if front {
            // The keyboard must not get to what lies behind. A toast in front may have the focus.
            let within = focus.is_some_and(|f| is_inside(ui, f, id));
            let stray = focus.filter(|f| !within && !ui.focusable_in(Id::ROOT).contains(f));
            let new = stray.filter(|_| stray != s.stray);
            (s.stray, s.seeking) = (stray, s.seeking || new.is_some());
            if s.seeking {
                s.seeking = false;
                if stray.is_some() || !focus.is_some_and(|f| ui.can_focus(f)) {
                    if let Some(f) = new {
                        FocusTrail::add(ui, id, f);
                    }
                    match Self::first_focus(ui, id, s.inner, prefer) {
                        Some(f) => {
                            ui.focus(f);
                            // Typing goes there, so it has to be seen.
                            if Self::is_field(ui, f) {
                                ui.scroll_into_view(f);
                            }
                        }
                        None => {
                            // Something may appear later.
                            s.seeking = true;
                            if new.is_some() {
                                ui.clear_focus();
                            }
                        }
                    }
                }
            }
            s.inner = ui.focused().filter(|f| is_inside(ui, *f, id)).or(s.inner);
        }
        (s.front, s.open) = (front, open);
        ui.set_state(id, s);
        let depth = ui.animate(id.with("depth"), above as f32, Spring::new(0.4, 0.85));
        let nested = if s.nested { 1.0 } else { 0.0 };
        if ui.rect_of(id).is_none() {
            ui.set_animation(id.with("nested"), nested);
        }
        let nested = ui.animate(id.with("nested"), nested, Spring::new(0.3, 1.0));
        Modal { id, depth, open, closing, top: front, priority: s.priority, nested }
    }

    fn is_field(ui: &Ui, id: Id) -> bool {
        ui.semantics().iter().any(|(i, s)| *i == id && s.role == Role::TextField)
    }

    /// What was focused inside last, otherwise the first text field, otherwise `prefer`.
    fn first_focus(ui: &Ui, id: Id, inner: Option<Id>, prefer: Option<Id>) -> Option<Id> {
        let inside = ui.focusable_in(id);
        let field = || inside.iter().copied().find(|f| Self::is_field(ui, *f));
        // The first one, but not the button that closes everything if there is a choice.
        let first = || inside.iter().copied().find(|f| *f != id.with("close"));
        let known = |f: &Id| inside.contains(f);
        inner.filter(known).or_else(field).or(prefer.filter(known)).or_else(first).or(inside.first().copied())
    }

    /// The window-filling node below the surface. `v` is how far it has come in.
    pub(crate) fn layer(&self, ui: &Ui, style: Style, v: f32, backdrop: bool) -> Node {
        let mut n = Node::new(self.id, style).overlay(Placement::Fill).priority(self.priority).inert(!self.open);
        let much = ui.theme().backdrop;
        if backdrop && much > 0.0 {
            let v = v.clamp(0.0, 1.0);
            let k = v * (1.0 - 0.45 * self.nested) * much.min(1.0);
            let dark = ui.theme().dark;
            // Beyond what is designed it only gets darker.
            let more = much.clamp(1.0, 3.0);
            let dim = ((0.16 + 0.14 * dark) * more).min(0.9);
            // Out of focus and darker, most of all right behind the surface.
            let g = Glass { tint: Color::black(dim), blur: 5.0, saturation: 1.0, brightness: 0.0, legibility: 0.0, ..Glass::CLEAR }
                .refraction(0.0)
                .bezel(1.0)
                .rim(0.0)
                .glow(0.0)
                .no_shadow();
            let middle = Color::black(((0.20 + 0.14 * dark) * k * more).min(0.9));
            // Where the surface is a plain colour, blurring all of the window would cost more
            // than everything else together.
            let plain = ui.theme().glass_overlay.is_fill();
            if plain {
                n = n.paint(move |p, r| {
                    p.rect(r, 0.0, Color::black(((0.24 + 0.14 * dark) * k * more).min(0.9)));
                    p.spotlight(r, 0.0, r.center(), r.size().length() * 0.52, middle);
                });
            } else {
                n = n.glass(g, 0.0, GlassState { amount: k, touch: None }).paint(move |p, r| {
                    p.spotlight(r, 0.0, r.center(), r.size().length() * 0.52, middle);
                });
            }
        }
        if self.open {
            n = n.modal().dismissable();
        }
        n
    }
}

/// Ease in and out between two points of an animation.
pub(crate) fn smoothstep(from: f32, to: f32, v: f32) -> f32 {
    let t = ((v - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// How a dialog comes in, leaves, recedes and bounces.
struct Surface {
    id: Id,
    width: f32,
    radius: f32,
    v: f32,
}

impl Surface {
    /// Runs the shared behaviour. `None` while there is nothing to draw.
    fn begin(ui: &mut Ui, id: Id, open: &mut bool, prefer: Option<Id>, dismissable: bool) -> Option<(Modal, f32)> {
        let bounce = id.with("bounce");
        ui.animate(bounce, 0.0, Spring::new(0.38, 0.38));
        if Modal::wants_out(ui, id, *open) {
            if dismissable {
                *open = false;
            } else {
                ui.impulse(bounce, 0.55);
            }
        }
        let modal = Modal::begin(ui, id, *open, prefer);
        if ui.rect_of(id).is_none() {
            if !modal.open {
                return None;
            }
            // Left over from the last time, when it went away without closing.
            ui.set_animation(id.with("presence"), 0.0);
        }
        let v = ui.presence(id, modal.open, Spring::new(0.44, 0.72)).or(modal.closing.then_some(1.0))?;
        Some((modal, v))
    }

    fn show<R>(self, ui: &mut Ui, modal: Modal, open: bool, f: impl FnOnce(&mut Ui) -> R) -> R {
        let Surface { id, width, radius, v } = self;
        let sheet = id.with("sheet");
        // Clicks that miss everything inside must not reach the backdrop.
        ui.interact(sheet, Sense::TAP);
        let (win, k) = (ui.window_size(), row_scale(ui));
        let edge = (win.x * 0.05).clamp(8.0, 24.0);
        // The optical middle is a little above the real one.
        // In a low window the content needs the room more than the margins do.
        let tall = ((win.y - 200.0 * k) / (200.0 * k)).clamp(0.0, 1.0);
        let lift = (win.y * 0.05).min(32.0) * tall;
        let above = 6.0 + (edge - 6.0) * tall;
        let root = Style::column().align(Align::Center).justify(Justify::Center).padding((edge, above, edge, above + lift));
        let style = Style::column()
            .width(width.max(40.0).min(win.x - edge * 2.0).max(0.0))
            .max_height((win.y - above * 2.0 - lift).max(40.0))
            .shrink(0.0);

        let bounce = ui.animate(id.with("bounce"), 0.0, Spring::new(0.38, 0.38));
        let t = ui.theme();
        let mut g = t.glass_overlay;
        // Pushed back it loses its shadow, and it stands out more while it bounces.
        g.shadow = (g.shadow * (1.25 - 0.5 * modal.depth.clamp(0.0, 1.0))).min(1.0);
        g.shadow_blur = 64.0;
        g.shadow_y = 28.0 + 200.0 * bounce.max(0.0);
        let scale = (0.86 + 0.14 * v) * (1.0 - 0.055 * modal.depth) * (1.0 + bounce);
        let offset = vec2(0.0, 30.0 * k * (1.0 - v) - 16.0 * k * modal.depth);
        let layer = modal.layer(ui, root, v, true);
        ui.add(layer, |ui| {
            let n = Node::new(sheet, style)
                .glass(g, radius, GlassState { amount: v, touch: None })
                .opacity((v * 1.8).min(1.0))
                .scale(scale)
                .offset(offset)
                .inert(!open);
            ui.add(n, |ui| {
                // The glass forms first, then what is written on it.
                let inner = Node::new(id.with("inner"), Style::column().shrink(1.0).min_height(0.0)).opacity(smoothstep(0.12, 0.85, v));
                ui.add(inner, |ui| ui.with_scope(id.with("scope"), f))
            })
        })
    }
}

// --- Dialog --------------------------------------------------------------------

/// Where [`Ui::dialog_footer`] puts its buttons: a slot in the innermost open dialog.
fn footer_key() -> Id {
    Id::new("synex-dialog-footer")
}

#[derive(Clone, Default)]
pub(crate) struct DialogText {
    pub title: Arc<str>,
    pub subtitle: Option<Arc<str>>,
}

/// A sheet of glass in the middle of the window that has to be dealt with first.
///
/// It takes the keyboard focus (the first text field, otherwise the main button) and
/// gives it back when it closes. Escape and clicks beside it close it, unless
/// [`dismissable`](Dialog::dismissable) is off. The content scrolls when the window
/// is too low. Call `show` in every frame, also while the dialog is closed, so
/// that it can fade out.
///
/// ```no_run
/// # use synex_ui::prelude::*;
/// # fn demo(ui: &mut Ui, open: &mut bool) {
/// if ui.button("New project").clicked() {
///     *open = true;
/// }
/// let mut close = false;
/// Dialog::new("New project").width(420.0).show(ui, open, |ui| {
///     ui.label("Where should it go?");
///     ui.dialog_footer(|ui| {
///         close |= ui.button("Cancel").clicked();
///         close |= ui.primary_button("Create").clicked();
///     });
/// });
/// if close {
///     *open = false;
/// }
/// # }
/// ```
///
/// Escape and a click outside set `open` to false. To ask before something is lost, set it
/// back to true in the same frame and show an [`Alert`] on top:
///
/// ```no_run
/// # use synex_ui::prelude::*;
/// # fn demo(ui: &mut Ui, open: &mut bool, ask: &mut bool, name: &mut String) {
/// let was = *open;
/// Dialog::new("New project").show(ui, open, |ui| {
///     TextField::new().label("Name").show(ui, name);
/// });
/// if was && !*open && !name.is_empty() {
///     (*open, *ask) = (true, true);
/// }
/// if Alert::new("Discard this project?").buttons(["Keep", "Discard"]).danger().show(ui, ask) == Some(1) {
///     *open = false;
///     name.clear();
/// }
/// # }
/// ```
pub struct Dialog {
    text: DialogText,
    icon: Option<Icon>,
    width: Option<f32>,
    dismissable: bool,
    close: Option<bool>,
    content: Style,
    id: Option<Id>,
    material: Option<std::rc::Rc<crate::material::Material>>,
}

impl Dialog {
    /// An empty title leaves out the header, unless there is an icon.
    pub fn new(title: impl Into<Arc<str>>) -> Self {
        Dialog {
            text: DialogText { title: title.into(), subtitle: None },
            icon: None,
            width: None,
            dismissable: true,
            close: None,
            content: Style::column().gap(14.0).designed(),
            id: None,
            material: None,
        }
    }
    /// A quieter line below the title.
    pub fn subtitle(mut self, s: impl Into<Arc<str>>) -> Self {
        self.text.subtitle = Some(s.into());
        self
    }
    /// Shown before the title.
    pub fn icon(mut self, i: Icon) -> Self {
        self.icon = Some(i);
        self
    }
    /// 440 by default, and never wider than the window.
    pub fn width(mut self, w: f32) -> Self {
        self.width = given(w);
        self
    }
    /// Whether Escape and clicks outside close it. If not, it bounces instead and has no
    /// close button unless you ask for one.
    pub fn dismissable(mut self, on: bool) -> Self {
        self.dismissable = on;
        self
    }
    /// The round button in the corner.
    pub fn close_button(mut self, on: bool) -> Self {
        self.close = Some(on);
        self
    }
    /// Arrange the content, for example `.content(|s| s.gap(20.0))`.
    pub fn content(mut self, f: impl FnOnce(Style) -> Style) -> Self {
        self.content = f(self.content);
        self
    }
    /// Dialogs are told apart by the order they are shown in. Give them ids when some of
    /// them are only shown now and then.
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
        let id = self.id.unwrap_or_else(|| ui.make_id("dialog"));
        let slot = id.with("footer");
        // By convention the main button is the last one.
        let main = ui.focusable_in(slot).last().copied();
        let (modal, v) = Surface::begin(ui, id, open, main, self.dismissable)?;
        // Titles often name what the dialog is about, which may be gone while it fades out.
        let text = if *open {
            ui.set_state(id, self.text.clone());
            self.text
        } else {
            ui.state(id)
        };
        ui.describe(id.with("sheet"), Semantics::new(Role::Dialog, &*text.title));

        let shown = *open;
        let (radius, k) = (ui.theme().radius_xl, row_scale(ui));
        let close = self.close.unwrap_or(self.dismissable);
        let out = Surface { id, width: self.width.unwrap_or(440.0 * k), radius, v }.show(ui, modal, shown, |ui| {
            // Bottom up, so that the content can fill the footer although it comes first.
            let frame = Style::column().reverse().shrink(1.0).min_height(0.0);
            let header = !text.title.is_empty() || self.icon.is_some();
            ui.add(Node::new(id.with("frame"), frame), |ui| {
                ui.leaf(Node::new(slot, Style::column().shrink(0.0)));
                let (pad, top) = (24.0 * k, if header { 4.0 * k } else { 24.0 * k });
                let body = ScrollArea::vertical().id(id.with("body")).content(|_| self.content.scaled(k).padding((pad, top, pad, pad)));
                let out = with_footer(ui, slot, |ui| body.show(ui, f));
                if header {
                    let right = if close { 58.0 * k } else { pad };
                    let style = Style::row().gap(12.0 * k).padding((pad, 18.0 * k, right, 10.0 * k)).min_height(56.0 * k).shrink(0.0);
                    ui.add(Node::new(id.with("header"), style), |ui| dialog_header(ui, &text, self.icon));
                }
                if close && close_button(ui, id.with("close"), 16.0 * k) {
                    *open = false;
                }
                out
            })
        });
        Some(out)
    }
}

/// Title, subtitle and icon of a dialog or sheet.
pub(crate) fn dialog_header(ui: &mut Ui, text: &DialogText, icon: Option<Icon>) {
    let (t, k) = (ui.theme(), row_scale(ui));
    if let Some(i) = icon {
        icon_node(ui, i, 20.0 * k, t.focus);
    }
    super::column().gap(2.0 * k).grow(1.0).show(ui, |ui| {
        let id = ui.make_id("title");
        ui.describe(id, Semantics::new(Role::Heading, &*text.title));
        let title = TextSpec { max_lines: Some(2), ..TextSpec::new(text.title.clone(), t.title3.clone()).wrap() };
        ui.text_node(id, Style::row(), title, t.text);
        if let Some(s) = &text.subtitle {
            super::Label::new(s.clone()).text_size(13.0 * k).tone(Tone::Secondary).show(ui);
        }
    });
}

/// The round button in the top right corner, `inset` pixels away from both edges.
pub(crate) fn close_button(ui: &mut Ui, id: Id, inset: f32) -> bool {
    let place = Style::row().absolute(None, Some(inset), Some(inset), None);
    ui.add(Node::new(id.with("place"), place), |ui| Button::icon_only(icons::CLOSE, "Close").small().id(id).show(ui).clicked())
}

impl Ui {
    /// Buttons at the bottom of the [`Dialog`] or [`Sheet`](super::Sheet) this is called in.
    /// They stay in place while the content scrolls. The main button goes last.
    pub fn dialog_footer<R>(&mut self, f: impl FnOnce(&mut Ui) -> R) -> R {
        let slot: Option<Id> = self.state(footer_key());
        let k = row_scale(self);
        let padding = if slot.is_some() { Edges::new(24.0 * k, 4.0 * k, 24.0 * k, 22.0 * k) } else { Edges::ZERO };
        let style = Style::row().gap(10.0 * k).justify(Justify::End).wrap().padding(padding);
        let build = |ui: &mut Ui| {
            let id = ui.make_id("dialog-footer");
            ui.add(Node::new(id, style), f)
        };
        match slot {
            Some(s) => self.extend_node(s, build),
            None => build(self),
        }
    }
}

/// Run `f` with [`Ui::dialog_footer`] filling `slot`.
pub(crate) fn with_footer<R>(ui: &mut Ui, slot: Id, f: impl FnOnce(&mut Ui) -> R) -> R {
    let before: Option<Id> = ui.state(footer_key());
    ui.set_state(footer_key(), Some(slot));
    let out = f(ui);
    ui.set_state(footer_key(), before);
    out
}

// --- Alert ---------------------------------------------------------------------

#[derive(Clone, Default)]
struct AlertContent {
    title: Arc<str>,
    message: Arc<str>,
    icon: Option<Icon>,
    danger: bool,
    buttons: Vec<Arc<str>>,
}

/// A short question that must be answered with one of its buttons.
///
/// The last button is the default: it is highlighted and Enter presses it. The first
/// one cancels: Escape presses it. Both can be changed.
///
/// ```no_run
/// # use synex_ui::prelude::*;
/// # fn demo(ui: &mut Ui, asking: &mut bool) {
/// let answer = Alert::new("Delete “Holiday.mov”?")
///     .message("This cannot be undone.")
///     .icon(icons::TRASH)
///     .danger()
///     .buttons(["Cancel", "Delete"])
///     .show(ui, asking);
/// if answer == Some(1) {
///     // delete it
/// }
/// # }
/// ```
pub struct Alert {
    content: AlertContent,
    default: Option<usize>,
    cancel: Option<usize>,
    width: Option<f32>,
    id: Option<Id>,
    material: Option<std::rc::Rc<crate::material::Material>>,
}

impl Alert {
    /// An alert with this question as its title.
    pub fn new(title: impl Into<Arc<str>>) -> Self {
        Alert {
            content: AlertContent { title: title.into(), ..Default::default() },
            default: None,
            cancel: None,
            width: None,
            id: None,
            material: None,
        }
    }
    /// What happens and why, in a sentence or two.
    pub fn message(mut self, m: impl Into<Arc<str>>) -> Self {
        self.content.message = m.into();
        self
    }
    /// Shown on a coloured tile above the title.
    pub fn icon(mut self, i: Icon) -> Self {
        self.content.icon = Some(i);
        self
    }
    /// The default button destroys something: show it in red.
    pub fn danger(mut self) -> Self {
        self.content.danger = true;
        self
    }
    /// One to about four short labels. Without any there is a single "OK".
    pub fn buttons<T: Into<Arc<str>>>(mut self, labels: impl IntoIterator<Item = T>) -> Self {
        self.content.buttons = labels.into_iter().map(Into::into).collect();
        self
    }
    /// The button that Enter presses; the last one unless set.
    pub fn default_button(mut self, index: usize) -> Self {
        self.default = Some(index);
        self
    }
    /// The button that Escape presses; the first one unless set.
    pub fn cancel_button(mut self, index: usize) -> Self {
        self.cancel = Some(index);
        self
    }
    /// 320 by default.
    pub fn width(mut self, w: f32) -> Self {
        self.width = given(w);
        self
    }
    /// See [`Dialog::id`].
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
    /// Returns the index of the chosen button in the frame it is chosen, and sets `open` to
    /// false.
    pub fn show(mut self, ui: &mut Ui, open: &mut bool) -> Option<usize> {
        crate::widgets::dressed!(self.material, self, ui, show(open));
        let id = self.id.unwrap_or_else(|| ui.make_id("alert"));
        let mut c = self.content;
        if c.buttons.is_empty() {
            c.buttons.push(ui.tr("OK").into());
        }
        let last = c.buttons.len() - 1;
        let default = self.default.unwrap_or(last).min(last);
        let cancel = self.cancel.unwrap_or(0).min(last);
        let button = |i: usize| id.with(("button", i));

        let mut answer = None;
        if *open {
            // Holding down the key that opened the alert must not answer it.
            ui.consume_events(|e, _| matches!(e, Event::Key { key: Key::Enter | Key::Space, repeat: true, .. }));
            if ui.escape_pressed(id) {
                answer = Some(cancel);
                *open = false;
            }
        }
        let (modal, v) = Surface::begin(ui, id, open, Some(button(default)), false)?;
        // Keep the words while it fades out, whatever the app says by then.
        if *open || answer.is_some() {
            ui.set_state(id, c.clone());
        } else {
            c = ui.state(id);
        }
        ui.describe(id.with("sheet"), Semantics::new(Role::Alert, &*c.title).value(&*c.message));

        let (t, k) = (ui.theme(), row_scale(ui));
        let width = self.width.unwrap_or(320.0 * k).max(120.0).min(ui.window_size().x - 24.0);
        let (pad, gap) = (16.0 * k, 10.0 * k);
        // Side by side when every label fits its share of the width.
        let n = c.buttons.len();
        let share = (width - pad * 2.0 - gap * (n - 1) as f32) / n as f32;
        let (_, inside, size, _) = ControlSize::Medium.metrics(&t);
        let font = TextStyle { size, ..t.body_strong.clone() };
        let beside = n == 1 || c.buttons.iter().all(|b| ui.layout_text(&TextSpec::new(b.clone(), font.clone()), None).size.x + inside * 2.0 + 2.0 * k <= share);

        let shown = *open;
        // Corners concentric with the round buttons.
        let radius = pad + t.control_height * 0.5;
        let top = modal.top;
        Surface { id, width, radius, v }.show(ui, modal, shown, |ui| {
            let words = Style::column().gap(6.0 * k).padding((pad + 8.0 * k, 22.0 * k, pad + 8.0 * k, 16.0 * k));
            ScrollArea::vertical().id(id.with("body")).content(|_| words).show(ui, |ui| {
                if let Some(i) = c.icon {
                    icon_tile(ui, id.with("tile"), i, if c.danger { t.danger } else { t.accent }, v);
                    ui.space(4.0 * k);
                }
                if !c.title.is_empty() {
                    ui.subheading(c.title.clone());
                }
                if !c.message.is_empty() {
                    super::Label::new(c.message.clone()).tone(Tone::Secondary).show(ui);
                }
            });
            let row = if beside { Style::row() } else { Style::column() };
            let row = row.gap(gap).padding((pad, 4.0 * k, pad, pad)).shrink(0.0);
            ui.add(Node::new(id.with("buttons"), row), |ui| {
                // Stacked, the most likely answer is on top.
                let mut order: Vec<usize> = (0..n).collect();
                if !beside {
                    order.sort_by_key(|i| if *i == default { 0 } else if *i == cancel { 2 } else { 1 });
                }
                for i in order {
                    let mut b = Button::new(c.buttons[i].clone()).id(button(i));
                    if beside {
                        b = b.grow(1.0);
                    }
                    if i == default {
                        b = if c.danger { b.danger(ui) } else { b.prominent() };
                    }
                    if b.show(ui).clicked() {
                        answer = answer.or(Some(i));
                    }
                }
            });
        });
        // Enter works even when nothing has the focus.
        if shown && top && answer.is_none() && ui.consume_key(Modifiers::NONE, Key::Enter) {
            answer = Some(default);
        }
        if answer.is_some() {
            *open = false;
            ui.request_repaint();
        }
        answer
    }
}

/// A coloured tile with an icon that pops in a moment after its surroundings.
fn icon_tile(ui: &mut Ui, id: Id, icon: Icon, color: Color, v: f32) {
    let (on, k) = (v > 0.35, row_scale(ui));
    let pop = ui.animate_from(id.with("pop"), 0.0, if on { 1.0 } else { 0.0 }, if on { Spring::new(0.42, 0.55) } else { Spring::TIGHT });
    let style = Style::row().size(Len::Px(46.0 * k), Len::Px(46.0 * k)).align_self(Align::Start).shrink(0.0);
    let n = Node::new(id, style).scale(0.6 + 0.4 * pop).opacity(pop).paint(move |p, r| {
        let radii = Radii::all(14.0 * k);
        p.shadow(r, radii, Shadow::new(color.darken(0.4).with_alpha(0.35), 14.0, 5.0));
        p.rect(r, radii, Fill::vertical(color.lighten(0.16), color.darken(0.10)));
        p.stroke(r, radii, 1.0, Fill::vertical(Color::white(0.45), Color::white(0.08)));
        p.icon(icon, r.centered_square(25.0 * k), color.on_color());
    });
    ui.leaf(n);
}
