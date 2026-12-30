//! The title bar of windows without a system one, and toolbars.

use super::button::{PressMotion, focus_ring};
use super::list::row_scale;
use super::nav::overflow_list;
use super::overlay::Popover;
use super::styled;
use crate::anim::Spring;
use crate::color::{Color, Fill};
use crate::geom::{Edges, Radii, Rect, Vec2, rect, vec2};
use crate::icons::{self, Icon};
use crate::id::Id;
use crate::input::{CursorIcon, Key, Modifiers};
use crate::paint::{GlassState, Painter, Shadow};
use crate::style::{Align, Justify, Len, Style, Styled};
use crate::text::TextSpec;
use crate::theme::{Body, Glass};
use crate::ui::{Node, Response, Role, Semantics, Sense, Ui, WindowCommand, WindowState};
use std::sync::Arc;

// --- Title bar ---------------------------------------------------------------

/// How the buttons of a [`TitleBar`] look and where they are.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TitleBarButtons {
    /// What people are used to on this system.
    #[default]
    Auto,
    /// Three wide buttons at the end.
    Windows,
    /// Red, yellow and green lights at the start.
    Mac,
    /// None, for example because the content draws its own.
    Hidden,
}

type Slot<'a> = Box<dyn FnOnce(&mut Ui) + 'a>;

/// The title bar of a window made with [`App::frameless`](crate::App::frameless): it
/// moves the window when dragged and maximises it on a double click.
///
/// When the window has a system title bar, the title, the icon and the window buttons
/// are left out, so the same code works for both. Without any slots nothing is shown
/// then.
///
/// ```no_run
/// # use synex_ui::prelude::*;
/// # fn demo(ui: &mut Ui, query: &mut String) {
/// TitleBar::new("Notes")
///     .icon(icons::EDIT)
///     .end(|ui| {
///         ui.icon_button(icons::SEARCH, "Search");
///     })
///     .show(ui);
/// # }
/// ```
pub struct TitleBar<'a> {
    title: Arc<str>,
    icon: Option<Icon>,
    buttons: TitleBarButtons,
    start: Option<Slot<'a>>,
    middle: Option<Slot<'a>>,
    end: Option<Slot<'a>>,
    window: Option<WindowState>,
    manual: bool,
    glass: bool,
    pin: bool,
    labels: [Arc<str>; 4],
    id: Option<Id>,
    style: Style,
}
styled!(TitleBar<'_>);

/// What happened to a [`TitleBar`].
#[derive(Clone, Debug)]
pub struct TitleBarResponse {
    /// The bar itself.
    pub response: Response,
    /// What the user asked of the window. It was already carried out, unless the bar
    /// is [`manual`](TitleBar::manual).
    pub command: Option<WindowCommand>,
}

impl<'a> TitleBar<'a> {
    /// A bar with this title, which may be empty.
    pub fn new(title: impl Into<Arc<str>>) -> Self {
        TitleBar {
            title: title.into(),
            icon: None,
            buttons: TitleBarButtons::Auto,
            start: None,
            middle: None,
            end: None,
            window: None,
            manual: false,
            glass: false,
            pin: false,
            labels: ["Minimize".into(), "Maximize".into(), "Restore".into(), "Close".into()],
            id: None,
            style: Style::row().height(44.0).shrink(0.0),
        }
    }
    /// The icon of the app or document, before the title.
    pub fn icon(mut self, i: Icon) -> Self {
        self.icon = Some(i);
        self
    }
    /// How the window buttons look; as on this system by default.
    pub fn buttons(mut self, b: TitleBarButtons) -> Self {
        self.buttons = b;
        self
    }
    /// Content after the title, or after the lights of macOS.
    pub fn start(mut self, f: impl FnOnce(&mut Ui) + 'a) -> Self {
        self.start = Some(Box::new(f));
        self
    }
    /// Content in the middle of the window, such as tabs or a search field.
    pub fn middle(mut self, f: impl FnOnce(&mut Ui) + 'a) -> Self {
        self.middle = Some(Box::new(f));
        self
    }
    /// Content at the end, before the window buttons.
    pub fn end(mut self, f: impl FnOnce(&mut Ui) + 'a) -> Self {
        self.end = Some(Box::new(f));
        self
    }
    /// Put a pane of frosted glass behind the bar, for a window whose content or
    /// wallpaper reaches up to its top edge.
    pub fn glass(mut self) -> Self {
        self.glass = true;
        self
    }
    /// A button before those of the window that keeps it above all others, for a small tool or a
    /// note. It does what [`Ui::set_always_on_top`] does, also in a [`manual`](TitleBar::manual)
    /// bar, and like the other buttons it is left out when the window has a system title bar.
    pub fn pin_button(mut self) -> Self {
        self.pin = true;
        self
    }
    /// Do not send commands to the window; act on [`TitleBarResponse::command`]
    /// yourself, for example to ask about unsaved changes before closing.
    pub fn manual(mut self) -> Self {
        self.manual = true;
        self
    }
    /// Pretend the window is in this state, for previews.
    pub fn window(mut self, s: WindowState) -> Self {
        self.window = Some(s);
        self
    }
    /// What screen readers call the buttons: minimise, maximise, restore, close.
    pub fn button_labels(mut self, l: [&str; 4]) -> Self {
        self.labels = l.map(Into::into);
        self
    }
    /// Use this id instead of one made from the place in the code, for example to keep the
    /// state when the widget moves.
    pub fn id(mut self, id: Id) -> Self {
        self.id = Some(id);
        self
    }

    /// Draw the bar. Without content of its own it takes no room in a window that has a
    /// system title bar.
    pub fn show(mut self, ui: &mut Ui) -> TitleBarResponse {
        crate::widgets::dressed!(self, ui, show());
        let id = self.id.unwrap_or_else(|| ui.make_id("title-bar"));
        // A material with a colour of its own is behind the words, so it decides about them.
        if self.glass || ui.on_surface() || ui.material().dark().is_some() {
            return self.build(ui, id);
        }
        let area = ui.rect_of(id).unwrap_or_default();
        ui.on_wallpaper(area, |ui| self.build(ui, id))
    }

    fn build(self, ui: &mut Ui, id: Id) -> TitleBarResponse {
        let t = ui.theme();
        let window = self.window.unwrap_or(ui.window_state());
        let own = window.frameless;
        let response = ui.interact(id, if own { Sense::TAP | Sense::DRAG } else { Sense::NONE });
        if !own && self.start.is_none() && self.middle.is_none() && self.end.is_none() {
            return TitleBarResponse { response, command: None };
        }
        let mut command = None;
        if own {
            ui.window_part(id);
            if response.rect.y < 1.0 {
                ui.set_title_bar(response.rect.h);
            }
        }
        if own && response.drag_started {
            command = Some(WindowCommand::StartDrag);
        }
        if own && response.double_clicked {
            command = Some(resize_command(window));
        }

        let look = match self.buttons {
            TitleBarButtons::Auto if cfg!(target_os = "macos") => TitleBarButtons::Mac,
            TitleBarButtons::Auto => TitleBarButtons::Windows,
            b => b,
        };
        let mac = own && look == TitleBarButtons::Mac;
        let win = own && look == TitleBarButtons::Windows;
        let active = ui.animate_bool(id.with("active"), window.focused, Spring::SMOOTH).clamp(0.0, 1.0);
        let ink = t.text_tertiary.lerp(t.text, active);
        let (title, icon, labels) = (self.title, self.icon, self.labels);
        let heading = |ui: &mut Ui| {
            if let Some(i) = icon {
                let c = t.text_tertiary.lerp(t.ink(t.accent), active);
                ui.leaf(Node::new(id.with("icon"), Style::row().size(18.0, 18.0).shrink(0.0)).paint(move |p, r| p.icon(i, r, c)));
            }
            if !title.is_empty() {
                let tid = id.with("title");
                ui.describe(tid, Semantics::new(Role::Heading, &*title));
                let font = t.body.clone().size(13.5).weight(600);
                ui.text_node(tid, Style::row().shrink(1.0).min_width(0.0), TextSpec::new(title.clone(), font).ellipsis(), ink);
            }
        };

        let pad = if win { (14.0, 0.0, 0.0, 0.0) } else { (14.0, 0.0, 14.0, 0.0) };
        // Both sides take the same share, so the middle is the middle of the window
        // for as long as they fit.
        let side = |s: Style| s.grow(1.0).min_width(Len::Auto).height(Len::FULL).gap(10.0);
        let (start, middle, end) = (self.start, self.middle, self.end);
        let mut bar = Node::new(id, self.style.gap(12.0).padding(pad));
        if self.glass {
            // Without a rim, which would be cut off at the edges of the window.
            let pane = Glass { refraction: 0.0, bezel: 0.0, dispersion: 0.0, rim: 0.0, ..t.glass_panel };
            let line = t.separator;
            bar = bar.glass(pane, 0.0, GlassState::default()).paint_over(move |p, r| {
                let hair = 1.0 / p.scale_factor();
                p.rect(rect(r.x, r.bottom() - hair, r.w, hair), 0.0, line);
            });
        } else if !ui.on_surface() {
            // Words straight on a picture need some help: frost that thins out below them.
            let mut frost = Glass { refraction: 0.0, bezel: 0.0, dispersion: 0.0, rim: 0.0, glow: 0.0, tint: t.glass_panel.tint.fade(0.65), ..t.glass_panel }.no_shadow();
            if let Body::Fill(f) = frost.body {
                frost.body = Body::Fill(f.map(|c| if c.a >= 1.0 { c.fade(0.8) } else { c }));
            }
            bar = bar.raised().paint(move |p, r| {
                let r = rect(r.x, r.y, r.w, r.h + 26.0);
                p.with_fade(r, Edges::new(0.0, 0.0, 0.0, 48.0), |p| p.glass(r, 0.0, &frost, GlassState::default()));
            });
        }
        ui.add(bar, |ui| {
            ui.add(Node::new(id.with("start"), side(Style::row())), |ui| {
                if mac {
                    command = lights(ui, id, window, active, &labels).or(command.take());
                } else if own {
                    heading(ui);
                }
                if let Some(f) = start {
                    ui.with_scope(id.with("start"), f);
                }
            });
            if mac || middle.is_some() {
                ui.add(Node::new(id.with("middle"), Style::row().gap(8.0).min_width(0.0)), |ui| {
                    if mac {
                        heading(ui);
                    }
                    if let Some(f) = middle {
                        ui.with_scope(id.with("middle"), f);
                    }
                });
            }
            ui.add(Node::new(id.with("end"), side(Style::row()).justify(Justify::End)), |ui| {
                if let Some(f) = end {
                    ui.with_scope(id.with("end"), f);
                }
                if own && self.pin {
                    pin_button(ui, id.with("pin"), win, active);
                }
                if win {
                    command = wide_buttons(ui, id, window, active, &labels).or(command.take());
                }
            });
        });
        match command.as_ref().filter(|_| !self.manual) {
            // The app may want to ask first, as with the button of the system.
            Some(WindowCommand::Close) => ui.request_close(),
            Some(c) => ui.window_command(c.clone()),
            None => {}
        }
        TitleBarResponse { response, command }
    }
}

fn resize_command(w: WindowState) -> WindowCommand {
    if w.fullscreen { WindowCommand::SetFullscreen(false) } else { WindowCommand::ToggleMaximize }
}

fn window_button(ui: &mut Ui, id: Id, label: &Arc<str>) -> Response {
    let r = ui.interact(id, Sense::TAP);
    ui.window_part(id);
    ui.describe(id, Semantics::new(Role::Button, &**label));
    r
}

/// Keeps the window above all others while it is pushed in. `wide` is one next to the caption
/// buttons of Windows, and looks like them.
fn pin_button(ui: &mut Ui, id: Id, wide: bool, active: f32) {
    let t = ui.theme();
    let was = ui.is_always_on_top();
    let r = ui.interact(id, Sense::CLICK);
    ui.window_part(id);
    let on = was != r.clicked;
    ui.set_always_on_top(on);
    let label = ui.tr("Keep on top");
    ui.describe(id, Semantics::new(Role::Button, &*label).toggled(on));
    let m = PressMotion::new(ui, &r);
    let v = ui.animate_bool(id.with("on"), on, Spring::SNAPPY).clamp(0.0, 1.0);
    let rest = t.text_tertiary.lerp(t.text.fade(0.9), active).lerp(t.text, m.hover);
    // It is mostly the other windows that are in use while this one stays on top, and it still has to show.
    let c = rest.lerp(t.text_tertiary.lerp(t.ink(t.accent), 0.5 + 0.5 * active.max(m.hover)), v);
    let (well, light) = (t.well.fade(v), t.fill_hover.fade(m.hover * (1.0 - 0.4 * v)).lerp(t.fill_pressed, m.press));
    let dent = Shadow::new(Color::black(if t.is_dark() { 0.42 } else { 0.2 } * v), 3.0, 1.0);
    let edge = t.separator.fade(v);
    let (focus, ring) = (t.focus, r.focus_visible);
    // Without the gap to the next button, which belongs to the same row.
    let beside = Style::row().width(46.0).height(Len::FULL).margin((0.0, 0.0, -10.0, 0.0));
    let (size, room) = if wide { (beside, vec2(3.0, 5.0)) } else { (Style::row().size(38.0, 30.0), Vec2::ZERO) };
    ui.leaf(Node::new(id, size.shrink(0.0)).paint(move |p, r| {
        let r = r.expand2(-room.x, -room.y);
        p.rect(r, 9.0, well);
        p.rect(r, 9.0, light);
        let at = r.centered_square(16.0);
        if v < 1.0 {
            p.icon(icons::PIN, at, c.fade(1.0 - v));
        }
        if v > 0.0 {
            p.inset_shadow(r, 9.0, dent);
            p.stroke(r, 9.0, 1.0 / p.scale_factor(), Fill::vertical(edge.fade(0.4), edge.fade(1.3)));
            p.icon(icons::PIN_FILLED, at, c.fade(v));
        }
        if ring {
            focus_ring(p, r.expand(-3.0), 6.0, focus);
        }
    }));
    r.tooltip(ui, label);
}

/// The caption buttons of Windows. They reach into the corner of the window, but only
/// a rounded part of them lights up.
fn wide_buttons(ui: &mut Ui, id: Id, w: WindowState, active: f32, labels: &[Arc<str>; 4]) -> Option<WindowCommand> {
    let t = ui.theme();
    let big = w.maximized || w.fullscreen;
    let mut out = None;
    ui.add(Node::new(id.with("buttons"), Style::row().height(Len::FULL).align(Align::Stretch).shrink(0.0)), |ui| {
        let all = [
            (0, &labels[0], WindowCommand::Minimize),
            (1, &labels[if big { 2 } else { 1 }], resize_command(w)),
            (2, &labels[3], WindowCommand::Close),
        ];
        for (i, label, command) in all {
            let bid = id.with(("window-button", i));
            let r = window_button(ui, bid, label);
            if r.clicked {
                out = Some(command);
            }
            let m = PressMotion::new(ui, &r);
            let red = Color::hex(0xD13438);
            let (fill, hot) = if i == 2 { (red.fade(m.hover), Color::WHITE) } else { (t.fill_hover.fade(m.hover), t.text) };
            let fill = if i == 2 { fill.darken(0.18 * m.press) } else { fill.lerp(t.fill_pressed, m.press) };
            let c = t.text_tertiary.lerp(t.text.fade(0.9), active).lerp(hot, m.hover);
            ui.leaf(Node::new(bid, Style::row().width(46.0)).paint(move |p, r| {
                p.rect(r.expand2(-3.0, -5.0), 9.0, fill);
                caption_glyph(p, r.center(), i, big, c);
            }));
        }
    });
    out
}

fn caption_glyph(p: &mut Painter, c: Vec2, which: usize, big: bool, color: Color) {
    let hair = (1.0 / p.scale_factor()).max(0.75);
    let (x, y) = (c.x.round() - 5.0, c.y.round() - 5.0);
    match which {
        0 => p.rect(rect(x, y + 5.0, 10.0, hair), 0.0, color),
        1 if big => {
            p.stroke(rect(x, y + 2.0, 8.0, 8.0), 1.5, hair, color);
            // The window behind it, as far as it can be seen.
            p.with_clip(rect(x, y - 1.0, 11.0, 2.8), 0.0, |p| p.stroke(rect(x + 2.0, y, 8.0, 8.0), 1.5, hair, color));
            p.with_clip(rect(x + 8.2, y - 1.0, 3.0, 9.2), 0.0, |p| p.stroke(rect(x + 2.0, y, 8.0, 8.0), 1.5, hair, color));
        }
        1 => p.stroke(rect(x, y, 10.0, 10.0), 1.5, hair, color),
        _ => {
            let (a, b) = (vec2(x + 0.3, y + 0.3), vec2(x + 9.7, y + 9.7));
            p.line(a, b, hair * 1.15, color);
            p.line(vec2(a.x, b.y), vec2(b.x, a.y), hair * 1.15, color);
        }
    }
}

/// The three lights of macOS. Their signs show while the pointer is near any of them.
fn lights(ui: &mut Ui, id: Id, w: WindowState, active: f32, labels: &[Arc<str>; 4]) -> Option<WindowCommand> {
    let t = ui.theme();
    let big = w.maximized || w.fullscreen;
    let mut out = None;
    let group = id.with("buttons");
    let g = ui.interact(group, Sense::HOVER);
    let all = [
        (0, &labels[3], WindowCommand::Close, 0xFF5F57),
        (1, &labels[0], WindowCommand::Minimize, 0xFEBC2E),
        (2, &labels[if big { 2 } else { 1 }], resize_command(w), 0x28C840),
    ];
    let rs: Vec<Response> = all.iter().map(|b| window_button(ui, id.with(("window-button", b.0)), b.1)).collect();
    let near = g.hovered || rs.iter().any(|r| r.pressed);
    let signs = ui.animate_bool(group.with("signs"), near, Spring::new(0.2, 1.0)).clamp(0.0, 1.0);
    ui.add(Node::new(group, Style::row().height(28.0).shrink(0.0).margin((0.0, 0.0, 6.0, 0.0))), |ui| {
        for ((i, _, command, color), r) in all.into_iter().zip(rs) {
            if r.clicked {
                out = Some(command);
            }
            let m = PressMotion::new(ui, &r);
            // An inactive window has grey lights until the pointer comes near.
            let c = t.fill_pressed.lerp(Color::hex(color), active.max(signs)).lerp(Color::BLACK, 0.22 * m.press);
            let ink = Color::hex(color).darken(0.62).fade(signs);
            ui.leaf(Node::new(r.id, Style::row().size(21.0, 28.0)).scale(m.scale).paint(move |p, r| {
                let o = r.center();
                p.circle(o, 6.5, c);
                p.stroke(Rect::from_center_size(o, Vec2::splat(13.0)), 6.5, 0.75, Color::black(0.14));
                let d = 2.5;
                match i {
                    0 => {
                        p.line(o - Vec2::splat(d), o + Vec2::splat(d), 1.3, ink);
                        p.line(o + vec2(-d, d), o + vec2(d, -d), 1.3, ink);
                    }
                    1 => p.line(o - vec2(3.2, 0.0), o + vec2(3.2, 0.0), 1.4, ink),
                    _ if big => {
                        p.line(o - vec2(3.2, 0.0), o + vec2(3.2, 0.0), 1.4, ink);
                        p.line(o - vec2(0.0, 0.2), o + vec2(0.0, 0.2), 1.4, ink);
                    }
                    _ => {
                        p.line(o - vec2(3.0, 0.0), o + vec2(3.0, 0.0), 1.4, ink);
                        p.line(o - vec2(0.0, 3.0), o + vec2(0.0, 3.0), 1.4, ink);
                    }
                }
            }));
        }
    });
    out
}

// --- Toolbar -----------------------------------------------------------------

/// A bar of glass with icon buttons. What does not fit moves into a list behind a `…`
/// button; choosing it there counts as a click on the button.
///
/// ```no_run
/// # use synex_ui::prelude::*;
/// # fn demo(ui: &mut Ui, bold: &mut bool) {
/// Toolbar::new().show(ui, |t| {
///     if t.button(icons::UNDO, "Undo").clicked() {
///         // undo
///     }
///     t.separator();
///     t.group(|t| {
///         t.toggle(icons::BOLD, "Bold", bold);
///         t.button(icons::LINK, "Link");
///     });
///     t.spacer();
///     t.button(icons::SHARE, "Share");
/// });
/// # }
/// ```
pub struct Toolbar {
    flat: bool,
    id: Option<Id>,
    style: Style,
}
styled!(Toolbar);

/// A button that found no room.
#[derive(Clone)]
struct Spilled {
    id: Id,
    icon: Icon,
    label: Arc<str>,
    on: bool,
    enabled: bool,
}

/// What is remembered to decide how much fits.
#[derive(Clone, Default)]
struct ToolbarState {
    /// Width of each entry, gap included.
    widths: Vec<f32>,
    /// There is a spacer, so the bar takes all the width there is.
    stretch: bool,
    /// Chosen in the list; acts in the next frame.
    picked: Option<Id>,
    order: Vec<Id>,
    /// How large everything was.
    scale: f32,
}

struct ToolbarRun {
    id: Id,
    /// Entries to show; the rest spills.
    fit: usize,
    before: ToolbarState,
    now: ToolbarState,
    spilled: Vec<Spilled>,
    enabled: bool,
    /// How large everything is compared to the design.
    scale: f32,
}

/// Collects the content of a [`Toolbar`].
pub struct ToolbarList<'u> {
    ui: &'u mut Ui,
    run: &'u mut ToolbarRun,
}

const TOOL: f32 = 36.0;
const TOOL_GAP: f32 = 2.0;

impl ToolbarList<'_> {
    /// Count an entry and say whether there is room for it.
    fn enter(&mut self, width: f32) -> bool {
        self.run.now.widths.push(width);
        self.run.now.widths.len() <= self.run.fit
    }
    /// An icon button. The label shows as a tooltip and in the list of what did not fit.
    pub fn button(&mut self, icon: Icon, label: impl Into<Arc<str>>) -> Response {
        self.selectable(icon, label, false)
    }
    /// A button that stays on until it is clicked again.
    pub fn toggle(&mut self, icon: Icon, label: impl Into<Arc<str>>, on: &mut bool) -> Response {
        let mut r = self.tool(icon, label.into(), *on, true);
        if r.clicked {
            *on = !*on;
            r.changed = true;
        }
        r
    }
    /// A button that is drawn as selected while `on`.
    pub fn selectable(&mut self, icon: Icon, label: impl Into<Arc<str>>, on: bool) -> Response {
        self.tool(icon, label.into(), on, on)
    }
    fn tool(&mut self, icon: Icon, label: Arc<str>, on: bool, stateful: bool) -> Response {
        let k = self.run.scale;
        let room = self.enter((TOOL + TOOL_GAP) * k);
        let enabled = self.run.enabled;
        let ui = &mut *self.ui;
        let id = ui.make_id(("tool", &label));
        let mut r = ui.disabled(!enabled, |ui| ui.interact(id, Sense::CLICK));
        if enabled && self.run.before.picked == Some(id) {
            r.clicked = true;
        }
        if !room {
            self.run.spilled.push(Spilled { id, icon, label, on, enabled });
            return r;
        }
        if enabled {
            self.run.now.order.push(id);
        }
        let mut s = Semantics::new(Role::Button, &*label);
        if stateful {
            s = s.toggled(on);
        }
        let t = ui.theme();
        if r.hovered {
            ui.set_cursor(CursorIcon::Pointer);
        }
        let m = PressMotion::new(ui, &r);
        let v = ui.animate_bool(id.with("on"), on, Spring::SNAPPY).clamp(0.0, 1.0);
        let c = t.text.fade(0.86).lerp(t.text, m.hover).lerp(t.focus, v);
        let fill = t.fill_hover.fade((m.hover * (1.0 - 0.4 * v) + v * 0.95).min(1.4));
        let (focus, ring) = (t.focus, r.focus_visible);
        ui.disabled(!enabled, |ui| {
            ui.describe(id, s);
            ui.leaf(Node::new(id, Style::row().size(TOOL * k, TOOL * k).shrink(0.0)).scale(m.scale).paint(move |p, r| {
                p.rect(r, Radii::PILL, fill);
                p.icon(icon, r.centered_square(18.0 * k), c);
                if ring {
                    focus_ring(p, r.expand(-2.0), Radii::PILL, focus);
                }
            }));
        });
        r.tooltip(ui, label)
    }
    /// A thin line between groups.
    pub fn separator(&mut self) {
        let k = self.run.scale;
        if !self.enter((13.0 + TOOL_GAP) * k) {
            return;
        }
        let id = self.ui.make_id("tool-separator");
        let c = self.ui.theme().outline;
        self.ui.leaf(Node::new(id, Style::row().size(13.0 * k, TOOL * k).shrink(0.0)).paint(move |p, r| p.rect(Rect::from_center_size(r.center(), vec2(1.0, 18.0 * k)), 0.5, c)));
    }
    /// Push what follows to the far end. The bar gets as wide as it can.
    pub fn spacer(&mut self) {
        self.run.now.stretch = true;
        if self.enter(TOOL_GAP * self.run.scale) {
            let id = self.ui.make_id("tool-spacer");
            self.ui.leaf(Node::new(id, Style::row().grow(1.0)));
        }
    }
    /// Buttons that belong together, on a common ground.
    pub fn group(&mut self, f: impl FnOnce(&mut ToolbarList<'_>)) {
        // The ground needs a little room of its own.
        let k = self.run.scale;
        if !self.enter(6.0 * k) {
            return f(self);
        }
        let id = self.ui.make_id("tool-group");
        let fill = self.ui.theme().fill;
        let node = Node::new(id, Style::row().gap(TOOL_GAP * k).shrink(0.0).margin((2.0 * k, 0.0))).paint(move |p, r| p.rect(r, Radii::PILL, fill));
        let run = &mut *self.run;
        self.ui.add(node, |ui| f(&mut ToolbarList { ui, run }));
    }
    /// Any other widget. It is left out when there is no room.
    pub fn custom(&mut self, f: impl FnOnce(&mut Ui)) {
        let i = self.run.now.widths.len();
        let id = self.run.id.with(("custom", i));
        let last = self.run.before.widths.get(i).copied().unwrap_or(0.0);
        let same = self.run.before.scale == self.run.scale;
        let width = self.ui.rect_of(id).filter(|_| same).map_or(last, |r| r.w + TOOL_GAP * self.run.scale);
        if self.enter(width) {
            self.ui.add(Node::new(id, Style::row().shrink(0.0)), |ui| ui.with_scope(id, f));
        }
    }
    /// Switch off the buttons inside.
    pub fn disabled(&mut self, disabled: bool, f: impl FnOnce(&mut ToolbarList<'_>)) {
        let before = self.run.enabled;
        self.run.enabled &= !disabled;
        f(self);
        self.run.enabled = before;
    }
}

impl Default for Toolbar {
    fn default() -> Self {
        Toolbar::new()
    }
}

impl Toolbar {
    /// A bar of glass, as wide as its buttons.
    pub fn new() -> Self {
        Toolbar { flat: false, id: None, style: Style::row() }
    }
    /// A quiet ground instead of glass, for use inside a panel.
    pub fn flat(mut self) -> Self {
        self.flat = true;
        self
    }
    /// Use this id instead of one made from the place in the code, for example to keep the
    /// state when the widget moves.
    pub fn id(mut self, id: Id) -> Self {
        self.id = Some(id);
        self
    }

    /// Draw the bar; `f` adds the buttons in order.
    pub fn show(mut self, ui: &mut Ui, f: impl FnOnce(&mut ToolbarList<'_>)) -> Response {
        crate::widgets::dressed!(self, ui, show(f));
        let id = self.id.unwrap_or_else(|| ui.make_id("toolbar"));
        let t = ui.theme();
        let response = ui.interact(id, Sense::NONE);
        let mut before: ToolbarState = ui.with_state(id, std::mem::take);
        let k = row_scale(ui);
        let (tool, gap, pad) = (TOOL * k, TOOL_GAP * k, 4.0 * k);
        let mut room = response.rect.w;
        if before.scale != k && before.scale > 0.0 {
            // What had room keeps it while everything changes its size.
            let by = k / before.scale;
            before.widths.iter_mut().for_each(|w| *w *= by);
            room *= by;
        }

        // --- What fits ---
        let natural = before.widths.iter().sum::<f32>() - gap + pad * 2.0;
        let known = room > 0.0 && !before.widths.is_empty();
        let mut fit = usize::MAX;
        if known && natural > room + 0.5 {
            let mut left = room - pad * 2.0 - tool;
            fit = before.widths.iter().take_while(|w| { left -= **w; left >= 0.0 }).count();
        }

        // --- Keyboard ---
        if let Some(at) = ui.focused().and_then(|f| before.order.iter().position(|o| *o == f)) {
            let to = if ui.consume_key(Modifiers::NONE, Key::Left) {
                at.checked_sub(1)
            } else if ui.consume_key(Modifiers::NONE, Key::Right) {
                Some(at + 1)
            } else {
                None
            };
            if let Some(o) = to.and_then(|i| before.order.get(i)) {
                ui.focus(*o);
            }
        }

        let mut style = self.style.gap(gap).padding(pad).height(tool + pad * 2.0).min_height(tool + pad * 2.0).max_width(Len::FULL).min_width(0.0);
        if before.stretch {
            style = style.width(Len::FULL);
        } else if known {
            style = style.width(natural);
        }
        let mut node = Node::new(id, style);
        if self.flat {
            let (well, edge) = (t.well, t.separator);
            node = node.paint(move |p, r| {
                p.rect(r, Radii::PILL, well);
                p.stroke(r, Radii::PILL, 1.0 / p.scale_factor(), Fill::vertical(edge.fade(0.4), edge.fade(1.3)));
            });
        } else {
            node = node.glass(t.glass_panel, Radii::PILL, GlassState::default());
        }
        let mut run = ToolbarRun { id, fit, before, now: ToolbarState { scale: k, ..Default::default() }, spilled: Vec::new(), enabled: true, scale: k };
        ui.add(node, |ui| {
            ui.with_scope(id, |ui| {
                f(&mut ToolbarList { ui, run: &mut run });
                if !run.spilled.is_empty() {
                    if run.now.stretch && !run.now.widths.is_empty() {
                        // Keep the button at the end even when the spacer spilled.
                        ui.leaf(Node::new(id.with("push"), Style::row().grow(1.0)));
                    }
                    run.now.order.push(id.with("more"));
                    run.now.picked = more(ui, id.with("more"), k, &run.spilled);
                }
            });
        });
        if run.now.widths != run.before.widths || run.now.scale != run.before.scale || run.now.picked.is_some() || run.now.stretch != run.before.stretch {
            ui.request_repaint();
        }
        ui.set_state(id, run.now);
        response
    }
}

/// The `…` button with the list of what did not fit. Returns the entry chosen.
fn more(ui: &mut Ui, id: Id, k: f32, spilled: &[Spilled]) -> Option<Id> {
    let t = ui.theme();
    let r = ui.interact(id, Sense::CLICK);
    let mut open: bool = ui.state(id);
    if r.clicked {
        open = !open;
    }
    ui.describe(id, Semantics::new(Role::Button, "More").expanded(open));
    if r.hovered {
        ui.set_cursor(CursorIcon::Pointer);
    }
    let m = PressMotion::new(ui, &r);
    let on = ui.animate_bool(id.with("on"), open, Spring::SMOOTH).clamp(0.0, 1.0);
    let (fill, c, focus, ring) = (t.fill_hover.fade(m.hover.max(on)), t.text.fade(0.86).lerp(t.text, m.hover), t.focus, r.focus_visible);
    ui.leaf(Node::new(id, Style::row().size(TOOL * k, TOOL * k).shrink(0.0)).scale(m.scale).paint(move |p, r| {
        p.rect(r, Radii::PILL, fill);
        p.icon(icons::MORE, r.centered_square(18.0 * k), c);
        if ring {
            focus_ring(p, r.expand(-2.0), Radii::PILL, focus);
        }
    }));
    let usable: Vec<&Spilled> = spilled.iter().filter(|s| s.enabled).collect();
    let picked = Popover::new(&r).align_to(1.0).padding(6.0 * k).show(ui, &mut open, |ui| {
        overflow_list(ui, usable.len(), |i| (Some(usable[i].icon), usable[i].label.clone(), usable[i].on))
    });
    let picked = picked.flatten();
    ui.set_state(id, open && picked.is_none());
    picked.map(|i| usable[i].id)
}
