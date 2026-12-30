//! The heart of the library: [`Ui`].
//!
//! Every frame your code describes the whole interface by calling widgets. They
//! add [`Node`]s to a tree. When your code is done the tree is laid out (flexbox and
//! grid), painted, and remembered. Input of the next frame is matched against that
//! remembered layout, so `if ui.button("Save").clicked()` works without callbacks.

use crate::anim::{AnimStore, Easing, Spring};
use crate::app::BackgroundRelease;
use crate::background::{Background, BackgroundState, Playback, Transition};
use crate::color::{Color, Fill};
use crate::geom::{Edges, Radii, Rect, Vec2, rect, vec2};
use crate::id::{Id, QuickMap, QuickSet};
use crate::input::{CursorIcon, Event, Key, Modifiers, PointerButton, TouchPhase};
use crate::paint::{ClipSpec, ClipState, DrawList, GlassState, Painter, Transform};
use crate::style::{Style, finite};
use crate::text::{TextLayout, TextSpec, TextSystem};
use crate::material::Material;
use crate::theme::{Body, Glass, Quality, Scheme, Theme};
use std::any::{Any, TypeId};
use std::collections::VecDeque;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use taffy::prelude as tf;

/// What a node reacts to. Combine with `|`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Sense(u8);

impl Sense {
    pub const NONE: Sense = Sense(0);
    /// Knows when the pointer is over it, and shields what lies below.
    pub const HOVER: Sense = Sense(1);
    /// Clicks, and the keyboard focus that goes with them.
    pub const CLICK: Sense = Sense(1 | 2 | 8);
    /// Clicks without keyboard focus.
    pub const TAP: Sense = Sense(1 | 2);
    pub const DRAG: Sense = Sense(1 | 4);
    /// Drags to the left and right only. A finger that goes up or down scrolls the page instead.
    pub const DRAG_SIDEWAYS: Sense = Sense(1 | 4 | 32);
    /// Drags, but a finger has to rest on it for a moment first. A quick one scrolls the page
    /// instead. For rows that can be reordered.
    pub const DRAG_HELD: Sense = Sense(1 | 4 | 64);
    pub const FOCUS: Sense = Sense(1 | 8);
    /// Receives the mouse wheel.
    pub const SCROLL: Sense = Sense(1 | 16);

    pub fn has(self, o: Sense) -> bool {
        // HOVER is part of every flag, so compare the rest.
        let bits = o.0 & !1;
        if bits == 0 { self.0 & 1 != 0 } else { self.0 & bits == bits }
    }
}
impl std::ops::BitOr for Sense {
    type Output = Sense;
    fn bitor(self, o: Sense) -> Sense {
        Sense(self.0 | o.0)
    }
}

/// What happened to a widget since the last frame.
#[derive(Clone, Copy, Debug)]
pub struct Response {
    pub id: Id,
    /// Where the widget was drawn last frame. Empty the first time it appears.
    pub rect: Rect,
    /// The pointer is over it and nothing covers it.
    pub hovered: bool,
    /// Held down by the pointer or the keyboard. However short a press is, this is set in at
    /// least one frame.
    pub pressed: bool,
    /// The press began in this frame.
    pub press_started: bool,
    pub clicked: bool,
    pub double_clicked: bool,
    pub secondary_clicked: bool,
    pub drag_started: bool,
    pub dragged: bool,
    pub drag_stopped: bool,
    /// Pointer movement in this frame while dragging.
    pub drag_delta: Vec2,
    /// Pointer position in the same coordinates as `rect`.
    pub pointer: Option<Vec2>,
    pub focused: bool,
    /// Focused through the keyboard, so a focus ring should be shown.
    pub focus_visible: bool,
    /// The value the widget edits was changed by the user in this frame.
    pub changed: bool,
    pub enabled: bool,
}

impl Response {
    pub fn clicked(&self) -> bool {
        self.clicked
    }
    pub fn double_clicked(&self) -> bool {
        self.double_clicked
    }
    pub fn secondary_clicked(&self) -> bool {
        self.secondary_clicked
    }
    pub fn hovered(&self) -> bool {
        self.hovered
    }
    pub fn changed(&self) -> bool {
        self.changed
    }
    /// Combine two parts of one widget. Its place, id and pointer stay those of the first part.
    pub fn union(mut self, o: &Response) -> Response {
        if (o.dragged || o.drag_stopped) && !(self.dragged || self.drag_stopped) {
            self.drag_delta = o.drag_delta;
        }
        self.press_started |= o.press_started;
        self.drag_started |= o.drag_started;
        self.drag_stopped |= o.drag_stopped;
        self.focus_visible |= o.focus_visible;
        self.hovered |= o.hovered;
        self.pressed |= o.pressed;
        self.clicked |= o.clicked;
        self.double_clicked |= o.double_clicked;
        self.secondary_clicked |= o.secondary_clicked;
        self.dragged |= o.dragged;
        self.focused |= o.focused;
        self.changed |= o.changed;
        self
    }
}

/// What a widget is, for assistive technology and tests.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Label,
    Heading,
    Button,
    Link,
    Checkbox,
    Radio,
    Switch,
    Slider,
    TextField,
    ComboBox,
    ListItem,
    MenuItem,
    Tab,
    Dialog,
    Tooltip,
    Alert,
    Progress,
    Image,
    Group,
    Table,
    TreeItem,
    List,
    Menu,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Semantics {
    pub role: Role,
    pub label: String,
    pub value: Option<String>,
    /// On or off, selected or not.
    pub toggled: Option<bool>,
    pub expanded: Option<bool>,
    pub enabled: bool,
    /// The item inside that the arrow keys are at, for widgets that keep the keyboard focus
    /// to themselves. It has to be described as well.
    pub active: Option<Id>,
}

impl Semantics {
    pub fn new(role: Role, label: impl Into<String>) -> Self {
        Semantics { role, label: label.into(), value: None, toggled: None, expanded: None, enabled: true, active: None }
    }
    pub fn value(mut self, v: impl Into<String>) -> Self {
        self.value = Some(v.into());
        self
    }
    pub fn toggled(mut self, v: bool) -> Self {
        self.toggled = Some(v);
        self
    }
    pub fn expanded(mut self, v: bool) -> Self {
        self.expanded = Some(v);
        self
    }
    pub fn active(mut self, item: Option<Id>) -> Self {
        self.active = item;
        self
    }
}

/// The side of the anchor a popup opens on. It flips when there is no room.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Side {
    #[default]
    Bottom,
    Top,
    Left,
    Right,
}

/// Where an overlay goes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Placement {
    /// Covers the window; arrange the content with a [`Style`].
    Fill,
    /// Next to another node.
    Anchor {
        to: Id,
        side: Side,
        /// 0 aligns the starts, 0.5 the centres, 1 the ends.
        align: f32,
        gap: f32,
        /// At least as wide as the anchor.
        match_width: bool,
    },
    /// Top-left corner at a point, for context menus.
    At(Vec2),
}

#[derive(Clone, Copy, Debug)]
struct OverlaySpec {
    placement: Placement,
    /// Higher ones are drawn later. Equal ones go by their rank and then keep their order.
    priority: i32,
    rank: i32,
    /// Keyboard focus stays inside.
    modal: bool,
    /// Escape and clicks outside go to the topmost of these.
    dismissable: bool,
}

type PaintFn = Box<dyn FnOnce(&mut Painter, Rect)>;

enum Content {
    Text(TextSpec),
    Size(Vec2),
    /// Size for an optional maximum width.
    Custom(Box<dyn Measure>),
}

trait Measure {
    fn size(&self, text: &mut TextSystem, max: Option<f32>) -> Vec2;
    /// What the size depends on, if that is known.
    fn about(&self) -> Option<&dyn Any>;
    /// It is known, and `other` has the same size for every width.
    fn same(&self, other: &dyn Measure) -> bool;
}

/// Nobody knows what a closure looks at.
struct Unknown<F>(F);
impl<F: Fn(&mut TextSystem, Option<f32>) -> Vec2> Measure for Unknown<F> {
    fn size(&self, text: &mut TextSystem, max: Option<f32>) -> Vec2 {
        self.0(text, max)
    }
    fn about(&self) -> Option<&dyn Any> {
        None
    }
    fn same(&self, _: &dyn Measure) -> bool {
        false
    }
}

struct Known<T>(T, fn(&T, &mut TextSystem, Option<f32>) -> Vec2);
impl<T: PartialEq + 'static> Measure for Known<T> {
    fn size(&self, text: &mut TextSystem, max: Option<f32>) -> Vec2 {
        self.1(&self.0, text, max)
    }
    fn about(&self) -> Option<&dyn Any> {
        Some(self)
    }
    fn same(&self, other: &dyn Measure) -> bool {
        let other = other.about().and_then(|o| o.downcast_ref::<Self>());
        other.is_some_and(|o| std::ptr::fn_addr_eq(self.1, o.1) && self.0 == o.0)
    }
}

/// One box of the interface: a layout style plus how to draw it. Widgets are made
/// of these; see `docs/custom-widgets.md`.
pub struct Node {
    id: Id,
    style: Style,
    content: Option<Content>,
    glass: Option<(Glass, Radii, GlassState)>,
    /// What panels show where it was made, for plain colours on glass and the other way round.
    panel: Body,
    paint: Option<PaintFn>,
    paint_over: Option<PaintFn>,
    pub(crate) clip: Option<ClipSpec>,
    pub(crate) scroll: Vec2,
    scale: f32,
    offset: Vec2,
    opacity: f32,
    origin: Vec2,
    raised: bool,
    above_all: bool,
    glide: Option<Spring>,
    /// How fast it glides.
    speed: Option<f32>,
    overlay: Option<OverlaySpec>,
    // Filled in while building.
    sense: Sense,
    parent: Option<usize>,
    children: Vec<usize>,
    rect: Rect,
    disabled: bool,
    inert: bool,
    /// How dark the theme was that it was made with.
    dark: f32,
}

impl Node {
    pub fn new(id: Id, style: Style) -> Self {
        Node {
            id,
            style,
            content: None,
            glass: None,
            panel: Body::Glass,
            paint: None,
            paint_over: None,
            clip: None,
            scroll: Vec2::ZERO,
            scale: 1.0,
            offset: Vec2::ZERO,
            opacity: 1.0,
            origin: vec2(0.5, 0.5),
            raised: false,
            above_all: false,
            glide: None,
            speed: None,
            overlay: None,
            sense: Sense::NONE,
            parent: None,
            children: Vec::new(),
            rect: Rect::ZERO,
            disabled: false,
            inert: false,
            dark: 0.0,
        }
    }
    /// Size the node by this text. Drawing it is up to you; [`Ui::text_node`] does both.
    pub fn measure_text(mut self, spec: TextSpec) -> Self {
        self.content = Some(Content::Text(spec));
        self
    }
    /// Natural size of the content.
    pub fn content_size(mut self, size: Vec2) -> Self {
        self.content = Some(Content::Size(size));
        self
    }
    /// Compute the content size from the width that is available, if it is limited.
    ///
    /// Nobody knows what `f` looks at, so every box of the window is computed again in each frame
    /// with such a node. [`measure_by`](Node::measure_by) saves that.
    pub fn measure(mut self, f: impl Fn(&mut TextSystem, Option<f32>) -> Vec2 + 'static) -> Self {
        self.content = Some(Content::Custom(Box::new(Unknown(f))));
        self
    }
    /// Like [`measure`](Node::measure), with everything the size depends on in `by`. As long as it
    /// is equal to that of the frame before, the size stays the same and `f` is not called.
    ///
    /// ```
    /// use synex_ui::prelude::*;
    ///
    /// fn two_words(ui: &mut Ui, a: &str, b: &str) {
    ///     let style = ui.theme().body.clone();
    ///     let words = (TextSpec::new(a, style.clone()), TextSpec::new(b, style));
    ///     let node = Node::new(Id::new("words"), Style::row()).measure_by(words.clone(), |(a, b), ts, _| {
    ///         let (a, b) = (ts.layout(a, None).size, ts.layout(b, None).size);
    ///         vec2(a.x + 8.0 + b.x, a.y.max(b.y))
    ///     });
    ///     let ink = ui.theme().text;
    ///     ui.leaf(node.paint(move |p, r| {
    ///         let (a, b) = (p.layout_text(&words.0, None), p.layout_text(&words.1, None));
    ///         p.text(&a, r.min(), ink);
    ///         p.text(&b, vec2(r.x + a.size.x + 8.0, r.y), ink);
    ///     }));
    /// }
    /// # let mut t = synex_ui::testing::Harness::new(200.0, 100.0);
    /// # t.settle(&mut |ui: &mut Ui| two_words(ui, "Hello", "there"));
    /// ```
    pub fn measure_by<T: PartialEq + 'static>(mut self, by: T, f: fn(&T, &mut TextSystem, Option<f32>) -> Vec2) -> Self {
        self.content = Some(Content::Custom(Box::new(Known(by, f))));
        self
    }
    /// Make the node a glass surface. It and its children move one layer up, so the
    /// glass bends everything below, other glass included.
    pub fn glass(mut self, g: Glass, radii: impl Into<Radii>, state: GlassState) -> Self {
        self.glass = Some((g, radii.into(), state));
        self.raised = true;
        self
    }
    /// Draw below the children.
    pub fn paint(mut self, f: impl FnOnce(&mut Painter, Rect) + 'static) -> Self {
        self.paint = Some(Box::new(f));
        self
    }
    /// Draw above the children.
    pub fn paint_over(mut self, f: impl FnOnce(&mut Painter, Rect) + 'static) -> Self {
        self.paint_over = Some(Box::new(f));
        self
    }
    /// Cut children off at the edge.
    pub fn clip(mut self, radii: impl Into<Radii>) -> Self {
        self.clip = Some(ClipSpec { radii: radii.into(), ..self.clip.unwrap_or_default() });
        self
    }
    /// Let clipped children fade out near the edges instead of ending abruptly.
    pub fn clip_fade(mut self, fade: impl Into<Edges>) -> Self {
        self.clip = Some(ClipSpec { fade: fade.into(), ..self.clip.unwrap_or_default() });
        self
    }
    /// Let the shadows of clipped children reach beyond the edge.
    pub fn clip_bleed(mut self, x: f32, y: f32) -> Self {
        self.clip = Some(ClipSpec { bleed: Edges::xy(x, y), ..self.clip.unwrap_or_default() });
        self
    }
    /// Move the children by `-offset`.
    pub fn scroll(mut self, offset: Vec2) -> Self {
        self.scroll = offset;
        self
    }
    /// Scale when drawing, without affecting layout.
    pub fn scale(mut self, s: f32) -> Self {
        self.scale = s;
        self
    }
    /// Fixed point for `scale`, in fractions of the node.
    pub fn origin(mut self, x: f32, y: f32) -> Self {
        self.origin = vec2(x, y);
        self
    }
    /// Move when drawing, without affecting layout.
    pub fn offset(mut self, d: Vec2) -> Self {
        self.offset = d;
        self
    }
    pub fn opacity(mut self, o: f32) -> Self {
        self.opacity = o.clamp(0.0, 1.0);
        self
    }
    /// Ignore the pointer and the keyboard, children included. For things that are
    /// on their way out.
    pub fn inert(mut self, on: bool) -> Self {
        self.inert = on;
        self
    }
    /// Draw on the next layer up, above glass of the current layer.
    pub fn raised(mut self) -> Self {
        self.raised = true;
        self
    }
    /// Start above every layer that was drawn so far, however deep the glass there goes.
    /// For a cover over content that comes before it in the tree.
    pub(crate) fn above_all(mut self) -> Self {
        self.above_all = true;
        self
    }
    /// Glide to the new place when layout moves the node.
    pub fn glide(mut self, spring: Spring) -> Self {
        self.glide = Some(spring);
        self
    }
    /// Take the node out of its parent and float it above everything else. `priority`, `modal`
    /// and `dismissable` only count after this.
    pub fn overlay(mut self, placement: Placement) -> Self {
        self.overlay = Some(OverlaySpec { placement, priority: 0, rank: 0, modal: false, dismissable: false });
        self
    }
    /// Draw above overlays of lower priority. Tooltips use 100, toasts 50.
    pub fn priority(mut self, p: i32) -> Self {
        if let Some(o) = &mut self.overlay {
            o.priority = p;
        }
        self
    }
    /// Order among overlays of the same priority, for windows that come to the front.
    pub(crate) fn rank(mut self, r: i32) -> Self {
        if let Some(o) = &mut self.overlay {
            o.rank = r;
        }
        self
    }
    /// Keep keyboard focus inside this overlay.
    pub fn modal(mut self) -> Self {
        if let Some(o) = &mut self.overlay {
            o.modal = true;
        }
        self
    }
    /// Take part in [`Ui::dismissed`].
    pub fn dismissable(mut self) -> Self {
        if let Some(o) = &mut self.overlay {
            o.dismissable = true;
        }
        self
    }
}

/// The nodes of the frame before and the boxes they got. Most of the time only something like a
/// colour changes from one frame to the next, and then every box has the same size again.
#[derive(Default)]
struct Before {
    nodes: Vec<Node>,
    boxes: Vec<Place>,
    /// See [`TextSystem::version`].
    fonts: u64,
}

/// What the layout decides about a node.
#[derive(Clone, Copy, Default)]
struct Place {
    /// In its parent.
    at: Vec2,
    size: Vec2,
    /// Padding at the right and at the bottom.
    end: Vec2,
}

/// What is remembered about a node until the next frame.
#[derive(Clone, Debug)]
struct Info {
    rect: Rect,
    /// Visible part in window coordinates, transforms and clipping applied.
    screen: Rect,
    transform: Transform,
    sense: Sense,
    parent: Option<Id>,
    /// Overlays end the chain used for hovering but not the one for "inside of".
    is_overlay: bool,
    disabled: bool,
    content: Vec2,
    /// Before it was fitted to whole pixels.
    height: f32,
}

#[derive(Default)]
struct LastFrame {
    info: QuickMap<Id, Info>,
    /// Sensitive nodes, bottom to top.
    hits: Vec<Id>,
    focus_order: Vec<Id>,
    dismissable: Vec<Id>,
    sides: QuickMap<Id, Side>,
    semantics: Vec<(Id, Semantics)>,
    /// Modal surfaces that fill the window, and what belongs to the window itself.
    veils: Vec<Id>,
    chrome: Vec<Id>,
    /// Widgets that have a use for Escape themselves.
    escape: Vec<Id>,
    /// The open modal surface on top.
    modal: Option<Id>,
    /// Text fields, whether they have the keyboard or not.
    fields: Vec<Id>,
    /// What has a context menu.
    menus: Vec<Id>,
    /// Rows of lists, which hear of a right click on anything inside of them.
    rows: Vec<Id>,
}

impl LastFrame {
    fn top_at(&self, p: Vec2) -> Option<Id> {
        let mut under = self.hits.iter().rev().copied().filter(|id| self.info[id].screen.contains(p));
        let top = under.next()?;
        // A dialog keeps everything out of reach except the buttons that move and close the window.
        let window = if self.veils.contains(&top) { under.find(|id| self.chrome.contains(id)) } else { None };
        Some(window.unwrap_or(top))
    }
    /// The node and its ancestors, innermost first.
    fn chain(&self, from: Id, through_overlays: bool) -> Vec<Id> {
        let mut out = vec![from];
        let mut at = from;
        while let Some(i) = self.info.get(&at) {
            if i.is_overlay && !through_overlays {
                break;
            }
            match i.parent {
                // The length check guards against a cycle through reused ids.
                Some(p) if out.len() < 512 => {
                    out.push(p);
                    at = p;
                }
                _ => break,
            }
        }
        out
    }
}

/// What a finger turned out to do.
#[derive(Clone, Copy, PartialEq)]
enum Touching {
    /// It may still become a tap, a drag, a hold or scrolling, so nobody hears of a press yet.
    Open,
    /// It is the pointer, with its button held down.
    Press,
    Scroll,
    /// It has done what it could, whatever comes next.
    Over,
}

/// Seconds a finger rests until a widget looks pressed, until it can be dragged although it
/// lies in something that scrolls, and until a menu opens.
const FINGER_RESTS: [f64; 3] = [0.1, 0.3, 0.5];

/// A finger on the screen, or the motion it left behind.
struct Finger {
    down: bool,
    does: Touching,
    from: Vec2,
    at: Vec2,
    began: f64,
    /// It has hardly moved so far.
    still: bool,
    /// What it was put down on, innermost first.
    on: Vec<Id>,
    scrolls: Vec<Id>,
    /// Movement in this frame and the speed it comes to, in pixels per second.
    moved: Vec2,
    velocity: Vec2,
    /// When it moved last.
    time: f64,
}

/// Pointer and keyboard state, plus what happened this frame.
#[derive(Default)]
struct Interaction {
    pointer: Option<Vec2>,
    modifiers: Modifiers,
    hover: Vec<Id>,
    active: Option<Id>,
    active_by_key: Option<(Id, Key)>,
    press_pos: Vec2,
    dragging: bool,
    /// What the next press is for: what a finger was put down on. That may have shrunk under it
    /// or moved away since.
    aimed: Option<Vec<Id>>,

    press_started: Option<Id>,
    clicked: Option<Id>,
    double_clicked: Option<Id>,
    secondary: Option<Id>,
    /// The right button is held down.
    secondary_down: bool,
    /// What the middle button was pressed on, and what it was clicked on in this frame, with
    /// everything around it.
    middle_down: Vec<Id>,
    middle: Vec<Id>,
    /// The press that goes on has done something already, so letting go is no click.
    used_up: bool,
    drag_started: Option<Id>,
    drag_stopped: Option<Id>,
    /// Something that was held was let go in this frame, wherever the pointer was.
    released: bool,
    drag_delta: Vec2,
    /// Nodes that contain this frame's press, overlays included.
    press_chain: Option<Vec<Id>>,
    wheel: Vec2,
    /// What was under the pointer when the wheel turned in this frame.
    wheel_on: Vec<Id>,
    finger: Option<Finger>,
    /// When the wheel turned last, and what was under the pointer when it began to turn.
    wheel_at: f64,
    wheel_from: Vec<Id>,

    last_click: Option<(Id, f64, Vec2)>,
    focus: Option<Id>,
    /// What had it before it was given to something that is not there yet.
    focus_before: Option<Id>,
    /// Frames the widget that was given the focus may take to appear.
    focus_wait: u8,
    /// Place of the focus in the Tab order, kept when the widget goes away.
    tab_at: Option<usize>,
    keyboard_mode: bool,
    /// The space bar was released again in the frame in which it was pressed.
    space_up: bool,
    /// Keys that are down.
    held: Vec<Key>,
    /// Key, text and input-method events nobody has used yet.
    keys: Vec<(Event, Modifiers)>,
    dropped: Vec<PathBuf>,
    file_hover: bool,
}

/// Something the window should do.
#[derive(Clone, Debug, PartialEq)]
pub enum WindowCommand {
    Close,
    Minimize,
    ToggleMaximize,
    SetFullscreen(bool),
    SetTitle(String),
    /// Bring the window to the front, whether it is hidden, minimised or behind others.
    Show,
    /// Take it off the screen and the taskbar, see [`Ui::hide_window`].
    Hide,
    /// See [`Ui::open_url`].
    OpenUrl(String),
    /// Move the window with the pointer; call while the button goes down.
    StartDrag,
}

/// What the window looks like at the moment.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WindowState {
    pub focused: bool,
    pub maximized: bool,
    pub fullscreen: bool,
    /// The window has no system title bar, so the interface should draw one.
    pub frameless: bool,
    /// [Hidden](Ui::hide_window), while the program goes on.
    pub hidden: bool,
}

pub(crate) struct FrameInput {
    pub size: Vec2,
    pub sf: f32,
    /// How far springs move in this frame. Short after a pause.
    pub dt: f32,
    /// Seconds since the last frame, pauses included.
    pub elapsed: f32,
    pub events: Vec<Event>,
    pub window: WindowState,
    /// Nobody can see the window: it is hidden, minimised or somewhere else.
    pub away: bool,
}

pub(crate) struct FrameOutput {
    /// Seconds until the film in the background has its next picture. Nothing else needs it.
    pub film: Option<f32>,
    /// Seconds until the next frame is needed; 0 is at once, `None` is not at all.
    pub repaint: Option<f32>,
    /// The same while nobody can see the window: without motion that never ends, and without clocks
    /// that run down. Those wait until somebody looks.
    pub unseen: Option<f32>,
    pub cursor: CursorIcon,
    /// Caret rectangle while a text field has focus.
    pub ime: Option<Rect>,
    pub commands: Vec<WindowCommand>,
    /// The icon beside the clock, and messages to send.
    pub tray: Option<crate::widgets::TraySpec>,
    pub notes: Vec<crate::widgets::Notification>,
    /// Nothing moves except clocks that run down, like the one of a toast.
    pub only_clocks: bool,
    /// Nothing moves except what never stops or creeps, and clocks. About 60 frames per second do.
    pub calm: bool,
    /// Seconds until the next frame, if it is enough to move along with the film in the
    /// background because the only other motion creeps, like the knob of a player. Of a pixel per
    /// picture nobody sees the difference, and there are not twice as many frames as pictures.
    pub with_film: Option<f32>,
    /// Seconds until a frame that is only there to give back memory, for a window that somebody sees.
    pub tidy: Option<f32>,
    /// The window is to stay above all others.
    pub on_top: bool,
    /// What can be made again was given back before this frame. The graphics card can do the same now.
    pub release: bool,
}

/// Asks for a new frame from another thread. Get one from [`Ui::waker`].
#[derive(Clone)]
pub struct Waker(Arc<dyn Fn() + Send + Sync>);

impl Waker {
    pub fn wake(&self) {
        (self.0)();
    }
}
impl std::fmt::Debug for Waker {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Waker")
    }
}

/// State that takes a lot of memory. `trim` gives up what can be made again.
pub(crate) trait Trim: 'static {
    fn trim(&mut self);
}

struct Heavy {
    /// In this frame.
    used: bool,
    /// When it was missing for the first time.
    gone: f64,
    trim: fn(&mut dyn Any),
}

/// Seconds without a frame after which memory is given back that a window at rest does not need.
pub(crate) const REST: f32 = 5.0;

type StateMap = QuickMap<(Id, TypeId), Box<dyn Any>>;

/// How fast springs move, `None` as designed.
fn speed(times: f32) -> Option<f32> {
    Some(times).filter(|t| t.is_finite() && *t != 1.0).map(|t| t.clamp(0.05, 20.0))
}

/// The states there is only one of, for the window and all layers.
fn shared_states() -> [Id; 4] {
    ["synex-toasts", "synex-file-dialogs", "synex-locale", "synex-pictures"].map(Id::new)
}

/// On the way to another material.
#[derive(Clone, Copy)]
struct Change {
    from: Material,
    /// It had not arrived when this began: so far it was on its way from `from` to this one.
    over: Option<(Material, f32)>,
    way: f32,
}
type ThemeHook = Rc<dyn Fn(&mut Theme)>;
type ThemeKey = (Color, Material, f32, bool);

/// Builds the interface. You get one per frame; see the [module docs](self).
pub struct Ui {
    pub(crate) text: TextSystem,
    pub(crate) wall: BackgroundState,
    pub(crate) list: DrawList,
    anim: AnimStore,
    motion_speed: Option<f32>,
    /// The outermost scope, so that ids in a layer differ from those in the window.
    root: Id,
    /// See [`Ui::set_zoom`], and what it was in the last frame.
    zoom: f32,
    zoomed: f32,
    theme: Rc<Theme>,
    scheme: Scheme,
    accent: Option<Color>,
    /// [`Ui::look`] when this frame began.
    look: (Scheme, Option<[u32; 4]>, u32, Quality),
    glass_density: f32,
    theme_hook: Option<ThemeHook>,
    material: Material,
    /// The material before it, and how far the change has come.
    changing: Option<Change>,
    /// How many widgets with a material of their own are being built around this place, and what
    /// was chosen for the whole program in there.
    in_material: u32,
    wanted: Option<Material>,
    /// See [`Ui::with_accent`]: so many changes of the theme were made outside of it.
    own_accent: Option<usize>,
    /// See [`Ui::with_theme`].
    theme_scopes: Vec<ThemeHook>,
    /// Themes that were made in this frame, by accent colour, material and darkness.
    themes: Vec<(ThemeKey, Rc<Theme>)>,
    /// The app decides about motion itself.
    motion_chosen: bool,
    /// Accent and glass density of this frame.
    mix: (Color, f32),
    quality: Quality,
    dark_now: bool,
    /// What it would be if the material had no wish.
    dark_by_itself: bool,
    /// The accent that was taken from a film, from which one, and when.
    taken: Option<(u64, Color, f64)>,

    size: Vec2,
    sf: f32,
    time: f64,
    window: WindowState,
    /// Nobody can see the window.
    away: bool,
    on_top: bool,
    /// What the window gives back while it is hidden, and while it is minimised.
    pub(crate) release: crate::app::release::Rules,
    /// See [`Ui::release_memory`]: asked for, and done before this frame.
    release_next: bool,
    released: bool,
    /// Everything was given back, and nobody has seen the window since. Until then widgets do not
    /// load it again.
    pub(crate) bare: bool,
    input: Interaction,
    /// Input that has to wait for the next frame, and when it arrived.
    late: VecDeque<(Event, f64)>,
    last: LastFrame,
    states: StateMap,
    /// States that take a lot of memory.
    heavy: QuickMap<(Id, TypeId), Heavy>,

    nodes: Vec<Node>,
    before: Before,
    /// Node to scroll into view, now and in the next frame.
    reveal: Option<Id>,
    reveal_next: Option<Id>,
    click_next: Option<Id>,
    /// Scroll areas in this frame that can move, inner ones first, and the keys that one of
    /// them gets in the next frame.
    scrollers: Vec<Id>,
    scroll_keys: Option<(Id, Vec<Key>)>,
    /// See [`Ui::keep_escape`].
    escape: Vec<Id>,
    /// See [`Ui::is_field`], [`Ui::has_menu`] and [`Ui::is_menu_row`].
    fields: Vec<Id>,
    menus: Vec<Id>,
    row_menus: Vec<Id>,
    menu_rows: Vec<(Id, Id)>,
    /// The main tree and the overlays, in drawing order.
    roots: Vec<usize>,
    stack: Vec<usize>,
    scopes: Vec<Id>,
    used_ids: QuickSet<Id>,
    /// How often [`Ui::make_id`] was asked for the same id.
    repeats: QuickMap<Id, u32>,
    senses: QuickMap<Id, Sense>,
    semantics: Vec<(Id, Semantics)>,
    /// A repeated id was reported already.
    warned: bool,
    disabled: u32,
    chrome: Vec<Id>,
    /// Height of the title bar the app draws itself, in this frame and the one before.
    title_bar: [f32; 2],
    /// The library's own words in the language of the interface; empty for English.
    pub(crate) words: &'static [(&'static str, &'static str)],

    cursor: CursorIcon,
    ime: Option<Rect>,
    commands: Vec<WindowCommand>,
    pub(crate) tray: crate::widgets::TrayLink,
    /// The area of selectable text that is being built, and the one that was pressed last.
    pub(crate) select: Option<crate::widgets::Collect>,
    pub(crate) select_owner: Option<Id>,
    /// What is dragged from one widget to another.
    pub(crate) drag: Option<Box<crate::widgets::Dragging>>,
    /// A widget is drawn a second time, as the picture that follows the pointer.
    echo: bool,
    /// The widget that gets every key in the next frame, and those of this frame if there is one.
    recorder: Option<Id>,
    recorded: Option<Vec<(Event, Modifiers)>>,
    /// The node of the form row with an error that is being filled.
    bad_row: Option<usize>,
    /// A table asks a cell what is edited in it.
    pub(crate) cell_value: Option<Option<Arc<str>>>,
    /// The user asked to close the window, for the next frame and for this one.
    close_next: bool,
    closing: bool,
    repaint: Option<f32>,
    clocks: bool,
    endless: bool,
    /// Real time since the last frame.
    elapsed: f32,
    pub(crate) wake: Arc<dyn Fn() + Send + Sync>,
    clipboard: Clipboard,
    /// The opening, while it plays.
    pub(crate) intro: Option<Box<crate::intro::Playing>>,
    /// What floats on the desktop.
    pub(crate) desktop: crate::desktop::Desktop,
    /// This is one of the layers there. Fonts and settings are only lent to it.
    layer: bool,
    /// Glass cannot look through it, see [`Material::unseeing`].
    pub(crate) unseeing: bool,
    /// The theme of the window that its own was made from.
    lent: Option<Rc<Theme>>,
}

enum Clipboard {
    System(Option<arboard::Clipboard>),
    Memory(String),
}

impl Ui {
    pub(crate) fn new(text: TextSystem, system_clipboard: bool, wake: Arc<dyn Fn() + Send + Sync>) -> Self {
        Ui {
            text,
            wall: BackgroundState::new(),
            list: DrawList::default(),
            anim: AnimStore::default(),
            motion_speed: None,
            root: Id::ROOT,
            zoom: 1.0,
            zoomed: 1.0,
            theme: Rc::new(Theme::dark(Theme::DEFAULT_ACCENT)),
            scheme: Scheme::Auto,
            accent: Some(Theme::DEFAULT_ACCENT),
            glass_density: 0.5,
            look: Default::default(),
            theme_hook: None,
            material: Material::LIQUID,
            changing: None,
            in_material: 0,
            wanted: None,
            own_accent: None,
            theme_scopes: Vec::new(),
            themes: Vec::new(),
            motion_chosen: false,
            mix: (Theme::DEFAULT_ACCENT, 0.5),
            quality: Quality::High,
            dark_now: true,
            dark_by_itself: true,
            taken: None,
            size: Vec2::ONE,
            sf: 1.0,
            time: 0.0,
            window: WindowState::default(),
            away: false,
            on_top: false,
            release: crate::app::release::DEFAULT_RULES,
            release_next: false,
            released: false,
            bare: false,
            input: Interaction::default(),
            late: VecDeque::new(),
            last: LastFrame::default(),
            states: QuickMap::default(),
            heavy: QuickMap::default(),
            nodes: Vec::new(),
            before: Before::default(),
            reveal: None,
            reveal_next: None,
            click_next: None,
            scrollers: Vec::new(),
            scroll_keys: None,
            escape: Vec::new(),
            fields: Vec::new(),
            menus: Vec::new(),
            row_menus: Vec::new(),
            menu_rows: Vec::new(),
            roots: Vec::new(),
            stack: Vec::new(),
            scopes: Vec::new(),
            used_ids: QuickSet::default(),
            repeats: QuickMap::default(),
            senses: QuickMap::default(),
            semantics: Vec::new(),
            warned: false,
            disabled: 0,
            chrome: Vec::new(),
            title_bar: [0.0; 2],
            words: &[],
            cursor: CursorIcon::Default,
            ime: None,
            commands: Vec::new(),
            tray: Default::default(),
            select: None,
            select_owner: None,
            drag: None,
            echo: false,
            recorder: None,
            recorded: None,
            bad_row: None,
            cell_value: None,
            close_next: false,
            closing: false,
            repaint: None,
            endless: false,
            elapsed: 0.0,
            clocks: false,
            wake,
            clipboard: if system_clipboard { Clipboard::System(None) } else { Clipboard::Memory(String::new()) },
            intro: None,
            desktop: Default::default(),
            layer: false,
            unseeing: false,
            lent: None,
        }
    }

    // --- Frame ---------------------------------------------------------------

    pub(crate) fn frame(&mut self, input: FrameInput, build: impl FnOnce(&mut Ui)) -> FrameOutput {
        self.begin(input);
        build(self);
        crate::widgets::return_focus(self);
        crate::widgets::draw_message(self);
        // Those of a layer are shown in the window.
        if !self.layer {
            crate::widgets::draw_toasts(self);
        }
        self.end()
    }

    // --- Layers on the desktop -------------------------------------------------

    /// The interface of a layer, see [`DesktopLayer`](crate::desktop::DesktopLayer).
    pub(crate) fn new_layer(&self, id: Id) -> Ui {
        let mut ui = Ui::new(TextSystem::empty(), false, self.wake.clone());
        ui.layer = true;
        ui.root = id;
        ui
    }
    /// Run a frame of a layer in the middle of this one.
    pub(crate) fn layer_frame<R>(&mut self, layer: &mut Ui, input: FrameInput, build: impl FnOnce(&mut Ui) -> R) -> (R, FrameOutput) {
        layer.theme_hook = self.theme_hook.clone();
        layer.theme_scopes.clone_from(&self.theme_scopes);
        layer.themes.clear();
        (layer.scheme, layer.accent, layer.glass_density, layer.quality) = (self.scheme, self.accent, self.glass_density, self.quality);
        (layer.material, layer.changing, layer.mix, layer.words) = (self.material, self.changing, self.mix, self.words);
        (layer.own_accent, layer.time, layer.close_next) = (self.own_accent, self.time, self.closing);
        (layer.dark_now, layer.dark_by_itself, layer.anim.reduced) = (self.dark_now, self.dark_by_itself, self.anim.reduced);
        let speed = self.anim.speed;
        layer.motion_speed = speed;
        layer.motion_chosen = false;
        (layer.zoom, layer.on_top, layer.release) = (self.zoom, self.on_top, self.release);
        let t = &self.theme;
        let plain = [t.glass_panel, t.glass_card, t.glass_control, t.glass_overlay].iter().all(Glass::is_fill);
        if !layer.unseeing || plain {
            (layer.theme, layer.lent) = (self.theme.clone(), None);
        } else if layer.lent.as_ref().is_none_or(|t| !Rc::ptr_eq(t, &self.theme)) {
            layer.lent = Some(self.theme.clone());
            layer.theme = layer.mixed_theme(self.theme.dark);
        }
        self.lend(layer);
        let (mut result, mut heavy, disabled) = (None, Vec::new(), self.disabled);
        let frame = || {
            layer.frame(input, |ui| {
                ui.disabled = disabled;
                result = Some(build(ui));
                ui.disabled = 0;
                // What is lent is made smaller by its owner.
                let lent: Vec<_> = ui.heavy.keys().filter(|k| shared_states().contains(&k.0)).copied().collect();
                heavy = lent.into_iter().filter_map(|k| ui.heavy.remove_entry(&k)).collect();
            })
        };
        // The program may catch a panic of its own code. It needs its fonts after that.
        let made = std::panic::catch_unwind(std::panic::AssertUnwindSafe(frame));
        self.lend(layer);
        let mut out = made.unwrap_or_else(|e| std::panic::resume_unwind(e));
        self.heavy.extend(heavy);
        // What it has set is set for the whole program.
        (self.scheme, self.accent, self.glass_density, self.quality) = (layer.scheme, layer.accent, layer.glass_density, layer.quality);
        self.theme_hook = layer.theme_hook.take();
        self.words = layer.words;
        if layer.material != self.material {
            self.set_material(layer.material);
        }
        if layer.motion_chosen {
            self.set_reduced_motion(layer.anim.reduced);
        }
        self.set_zoom(layer.zoom);
        (self.on_top, self.release) = (layer.on_top, layer.release);
        self.release_next |= std::mem::take(&mut layer.release_next);
        if layer.motion_speed != speed {
            (self.motion_speed, self.anim.speed) = (layer.motion_speed, layer.motion_speed);
        }
        self.closing &= layer.closing;
        self.close_next |= std::mem::take(&mut layer.close_next);
        // Some would do something to the window that is somewhere else.
        let ours = |c: &WindowCommand| !matches!(c, WindowCommand::StartDrag | WindowCommand::ToggleMaximize | WindowCommand::Minimize);
        self.commands.extend(std::mem::take(&mut out.commands).into_iter().filter(ours));
        (result.expect("it was built"), out)
    }
    /// Swap what there is only one of.
    fn lend(&mut self, layer: &mut Ui) {
        use std::mem::swap;
        swap(&mut self.text, &mut layer.text);
        swap(&mut self.clipboard, &mut layer.clipboard);
        swap(&mut self.tray, &mut layer.tray);
        swap(&mut self.wall, &mut layer.wall);
        let shared = shared_states();
        fn take(from: &mut StateMap, ids: &[Id]) -> Vec<((Id, TypeId), Box<dyn Any>)> {
            let keys: Vec<_> = from.keys().filter(|k| ids.contains(&k.0)).copied().collect();
            keys.into_iter().filter_map(|k| from.remove_entry(&k)).collect()
        }
        let (mine, theirs) = (take(&mut self.states, &shared), take(&mut layer.states, &shared));
        self.states.extend(theirs);
        layer.states.extend(mine);
    }
    /// Seconds that springs move in this frame, and that have passed since the last one.
    pub(crate) fn steps(&self) -> (f32, f32) {
        (self.anim.dt, self.elapsed)
    }
    /// Something on the desktop only takes the keyboard from the program below when it is needed.
    pub(crate) fn has_keyboard(&self) -> bool {
        !self.layer || self.window.focused
    }
    /// Where something is that uses clicks.
    pub(crate) fn touchable(&self) -> Vec<Rect> {
        let used = |id: &&Id| self.last.info[*id].sense != Sense::NONE;
        self.last.hits.iter().filter(used).map(|id| self.last.info[id].screen).filter(|r| r.w > 0.0 && r.h > 0.0).collect()
    }

    fn begin(&mut self, mut f: FrameInput) {
        if let Some(i) = &mut self.intro
            && !i.step(f.elapsed, f.away, &mut f.events)
        {
            self.intro = None;
        }
        self.size = f.size.max(Vec2::ONE);
        self.sf = f.sf.max(0.1);
        if self.zoom != self.zoomed {
            // The pointer did not move, but its place has other numbers now.
            let k = self.zoomed / self.zoom;
            self.input.pointer = self.input.pointer.map(|p| p * k);
            self.input.press_pos = self.input.press_pos * k;
            self.zoomed = self.zoom;
        }
        if !self.layer {
            self.time += f.elapsed as f64;
        }
        self.elapsed = f.elapsed;
        (self.window, self.away) = (f.window, f.away);
        self.bare &= f.away;
        if !self.layer {
            self.text.begin_frame();
            self.desktop.begin();
        }
        self.released = std::mem::take(&mut self.release_next);
        if self.released {
            self.give_back(false);
        }
        self.anim.begin(f.dt);
        self.anim.speed = self.motion_speed;
        self.in_material = 0;
        self.cursor = CursorIcon::Default;
        self.ime = None;
        self.commands.clear();
        self.closing = std::mem::take(&mut self.close_next);
        self.repaint = None;
        self.clocks = false;
        self.endless = false;
        self.used_ids.clear();
        self.repeats.clear();
        self.senses.clear();
        self.semantics.clear();
        self.disabled = 0;
        self.select = None;
        self.title_bar = [0.0, self.title_bar[0]];
        self.reveal = self.reveal_next.take();
        self.process(f.events);
        self.sort_keys();
        crate::widgets::step_drag(self);
        if let Some(id) = self.click_next.take() {
            self.input.clicked = Some(id);
        }
        self.look = self.look();
        if !self.layer {
            self.update_theme();
        }

        // Nothing is compared with nodes that have no boxes.
        if !self.before.boxes.is_empty() {
            std::mem::swap(&mut self.nodes, &mut self.before.nodes);
        }
        self.nodes.clear();
        self.scopes = vec![self.root];
        let mut root = Node::new(Id::ROOT, Style::column());
        root.style = root.style.size(self.size.x, self.size.y);
        self.nodes.push(root);
        self.stack = vec![0];
    }

    /// Give the keys to the widget that records them, before anybody else sees them. Tab still
    /// leads on to the next one.
    fn sort_keys(&mut self) {
        self.recorded = None;
        if self.recorder.take().is_some_and(|id| self.input.focus == Some(id)) {
            let leads_on = |(e, m): &(Event, Modifiers)| matches!(e, Event::Key { key: Key::Tab, .. }) && Modifiers { shift: false, ..*m } == Modifiers::NONE;
            let (tabs, others) = std::mem::take(&mut self.input.keys).into_iter().partition(leads_on);
            (self.input.keys, self.recorded) = (tabs, Some(others));
        }
    }

    fn process(&mut self, events: Vec<Event>) {
        // A dialog for files takes the keyboard away as well, and what asked for it stays.
        let leaves = self.layer && events.contains(&Event::WindowFocus(false)) && crate::file_dialog::waiting(self).is_none();
        self.late.extend(events.into_iter().map(|e| (e, self.time)));
        let i = &mut self.input;
        i.press_started = None;
        i.clicked = None;
        i.double_clicked = None;
        i.secondary = None;
        i.middle.clear();
        i.drag_started = None;
        i.drag_stopped = None;
        i.released = false;
        i.drag_delta = Vec2::ZERO;
        i.press_chain = None;
        // Gliding ends where nothing takes up the movement any more.
        if i.wheel != Vec2::ZERO && i.finger.as_ref().is_some_and(|f| !f.down) {
            i.finger = None;
        }
        i.wheel = Vec2::ZERO;
        i.keys.clear();
        i.dropped.clear();

        let last = &self.last;
        // A widget that vanished while held must not stay active.
        if i.active.is_some_and(|a| !last.info.contains_key(&a)) {
            i.active = None;
            i.dragging = false;
        }
        if i.focus.is_none_or(|a| last.info.contains_key(&a)) {
            i.focus_wait = 0;
        } else if i.focus_wait > 0 {
            i.focus_wait -= 1;
        } else {
            i.focus = None;
        }
        let mut turned = None;
        let hover_chain = |p: Option<Vec2>| p.and_then(|p| last.top_at(p)).map_or(Vec::new(), |t| last.chain(t, false));
        let sense = |id: &Id| last.info.get(id).map_or(Sense::NONE, |n| n.sense);
        let target = |chain: &[Id]| chain.iter().copied().find(|id| sense(id).has(Sense::TAP) || sense(id).has(Sense::DRAG));
        // Whether there is more to see to the side and further down.
        let more = |id: &Id| {
            let n = last.info.get(id).filter(|n| n.sense.has(Sense::SCROLL));
            n.map_or((false, false), |n| (n.content.x - n.rect.w > 0.5, n.content.y - n.rect.h > 0.5))
        };
        let button = |button, pressed| Event::PointerButton { button, pressed };

        // --- A finger that rests ---
        if let Some(f) = i.finger.as_mut().filter(|f| f.down && f.still && matches!(f.does, Touching::Open | Touching::Press)) {
            let (chain, held) = (hover_chain(Some(f.from)), self.time - f.began);
            let a = target(&chain);
            let drags = a.is_some_and(|a| sense(&a).has(Sense::DRAG));
            let mut then = Vec::new();
            if !drags && !i.used_up && held >= FINGER_RESTS[2] && chain.iter().any(|id| last.menus.contains(id)) {
                f.does = Touching::Over;
                (i.active, i.dragging) = (None, false);
                then = vec![Event::PointerMoved(f.from), button(PointerButton::Secondary, true), button(PointerButton::Secondary, false)];
            } else if f.does == Touching::Open && drags && held >= FINGER_RESTS[1] {
                f.does = Touching::Press;
                i.aimed = Some(f.on.clone());
                then = vec![Event::PointerMoved(f.from), button(PointerButton::Primary, true), Event::PointerMoved(f.at)];
            } else if f.does == Touching::Open && !drags && held >= FINGER_RESTS[0] {
                // It only looks pressed. What it does waits until the finger is lifted.
                i.active = a;
            }
            for e in then.into_iter().rev() {
                self.late.push_front((e, self.time));
            }
        }

        // Tab or Enter, which may move the focus.
        let mut moving = None;
        while let Some((e, now)) = self.late.pop_front() {
            // A frame has room for one click. After it, and after Tab and Enter, other widgets
            // may be there and have the focus: what comes next is for them. A key that is held
            // does not wait, or a slow interface would fall behind.
            let wait = match &e {
                Event::PointerButton { pressed: true, .. } => i.press_chain.is_some() || i.clicked.is_some() || i.drag_stopped.is_some() || !i.keys.is_empty(),
                Event::Key { key, pressed: true, repeat } => moving.is_some_and(|k| k != *key || !repeat),
                Event::Text(_) | Event::ImePreedit { .. } | Event::ImeCommit(_) => moving.is_some(),
                // However short a press is, for one frame everybody sees it held down.
                Event::PointerButton { button: PointerButton::Primary, pressed: false } => i.press_started.is_some(),
                // Widgets look where the pointer was when they were pressed, and where it let go.
                Event::PointerMoved(_) => i.released || i.press_started.is_some_and(|a| sense(&a).has(Sense::DRAG)),
                // Widgets ask where something was let go: a click, a drop, the item of a menu.
                Event::PointerLeft => i.press_chain.is_some() || i.released,
                _ => false,
            };
            if wait {
                self.late.push_front((e, now));
                break;
            }
            match e {
                Event::PointerMoved(p) => {
                    let delta = p - i.pointer.unwrap_or(p);
                    i.pointer = Some(p);
                    if let Some(a) = i.active
                        && sense(&a).has(Sense::DRAG)
                    {
                        // A widget that also clicks needs a few pixels before it drags.
                        let slack = if sense(&a).has(Sense::TAP) { 4.0 } else { 0.0 };
                        if !i.dragging && p.distance(i.press_pos) > slack {
                            i.dragging = true;
                            i.drag_started = Some(a);
                            i.drag_delta += p - i.press_pos;
                        } else if i.dragging {
                            i.drag_delta += delta;
                        }
                    }
                }
                Event::PointerLeft => {
                    if i.active.is_none() {
                        i.pointer = None;
                    }
                }
                Event::PointerButton { button, pressed: true } => {
                    let Some(p) = i.pointer else { continue };
                    let top = last.top_at(p);
                    let chain = hover_chain(Some(p));
                    i.press_chain = Some(top.map_or(Vec::new(), |t| last.chain(t, true)));
                    match button {
                        PointerButton::Primary => {
                            let aimed = i.aimed.take();
                            let gone = aimed.as_deref().and_then(target).is_some_and(|a| !last.info.contains_key(&a));
                            let chain = if gone { Vec::new() } else { aimed.unwrap_or(chain) };
                            i.keyboard_mode = false;
                            i.active_by_key = None;
                            i.used_up = false;
                            i.active = target(&chain);
                            i.press_started = i.active;
                            i.press_pos = p;
                            i.dragging = false;
                            i.focus = chain.iter().copied().find(|id| sense(id).has(Sense::FOCUS));
                            i.tab_at = None;
                        }
                        PointerButton::Secondary => {
                            i.secondary_down = true;
                            // Whatever has a menu, then the first one that can be clicked.
                            let find = |f: &dyn Fn(&Id) -> bool| chain.iter().copied().find(f);
                            i.secondary = find(&|id| last.menus.contains(id) || last.rows.contains(id))
                                .or_else(|| find(&|id| sense(id).has(Sense::TAP) || sense(id).has(Sense::FOCUS)))
                                .or(chain.first().copied());
                        }
                        PointerButton::Middle => i.middle_down = chain,
                    }
                }
                Event::PointerButton { button: PointerButton::Primary, pressed: false } => {
                    if let Some(a) = i.active.take() {
                        i.released = true;
                        // What is held may have shrunk by a few pixels.
                        let inside = i.pointer.is_some_and(|p| last.info[&a].screen.expand(if p.distance(i.press_pos) < 1.0 { 8.0 } else { 2.0 }).contains(p));
                        if i.dragging {
                            i.drag_stopped = Some(a);
                        } else if inside && sense(&a).has(Sense::TAP) && !i.used_up {
                            i.clicked = Some(a);
                            let p = i.pointer.unwrap_or_default();
                            match i.last_click {
                                Some((id, t, at)) if id == a && now - t < 0.4 && at.distance(p) < 6.0 => {
                                    i.double_clicked = Some(a);
                                    i.last_click = None;
                                }
                                _ => i.last_click = Some((a, now, p)),
                            }
                        }
                        i.dragging = false;
                    }
                }
                Event::PointerButton { button: PointerButton::Secondary, pressed: false } => i.secondary_down = false,
                Event::PointerButton { button: PointerButton::Middle, pressed: false } => {
                    let here = hover_chain(i.pointer);
                    i.middle = std::mem::take(&mut i.middle_down);
                    i.middle.retain(|id| here.contains(id) && last.info.get(id).is_some_and(|n| !n.disabled));
                }
                Event::Touch { phase, at } => {
                    use PointerButton::{Primary, Secondary};
                    let mut then = Vec::new();
                    match (phase, &mut i.finger) {
                        (TouchPhase::Started, f) => {
                            i.used_up = false;
                            // Touching what still glides only stops it.
                            let scrolls = f.take().map_or(Vec::new(), |f| f.scrolls);
                            let chain = hover_chain(Some(at));
                            let only_drags = |s: Sense| s.has(Sense::DRAG) && !s.has(Sense::DRAG_SIDEWAYS) && !s.has(Sense::DRAG_HELD);
                            let does = if !scrolls.is_empty() {
                                Touching::Scroll
                            } else if target(&chain).is_some_and(|a| only_drags(sense(&a))) || !chain.iter().any(|id| more(id) != (false, false)) {
                                then = vec![Event::PointerMoved(at), button(Primary, true)];
                                Touching::Press
                            } else {
                                then = vec![Event::PointerMoved(at)];
                                Touching::Open
                            };
                            *f = Some(Finger { down: true, does, from: at, at, began: now, still: true, on: chain, scrolls, moved: Vec2::ZERO, velocity: Vec2::ZERO, time: now });
                        }
                        (TouchPhase::Moved, Some(f)) if f.down => {
                            let (d, way) = (at - f.at, at - f.from);
                            f.at = at;
                            f.still &= way.length() <= 8.0;
                            if f.does == Touching::Open && !f.still {
                                let sideways = way.x.abs() > way.y.abs();
                                let drags = |id: &Id| {
                                    let s = sense(id);
                                    s.has(Sense::DRAG) && !s.has(Sense::DRAG_HELD) && (sideways || !s.has(Sense::DRAG_SIDEWAYS))
                                };
                                let scrolls = |id: &Id| if sideways { more(id).0 } else { more(id).1 };
                                let mut chain = hover_chain(Some(f.from));
                                // The innermost one that has a use for this movement gets it.
                                let first = chain.iter().position(|id| drags(id) || scrolls(id));
                                (i.active, i.press_started) = (None, None);
                                match first {
                                    Some(n) if drags(&chain[n]) => {
                                        f.does = Touching::Press;
                                        then = vec![Event::PointerMoved(f.from), button(Primary, true), Event::PointerMoved(at)];
                                    }
                                    Some(_) => {
                                        chain.retain(scrolls);
                                        (f.does, f.scrolls, i.pointer) = (Touching::Scroll, chain, None);
                                        f.moved += way;
                                    }
                                    None => (f.does, i.pointer) = (Touching::Over, None),
                                }
                            } else if f.does == Touching::Press {
                                then = vec![Event::PointerMoved(at)];
                            } else if f.does == Touching::Scroll {
                                f.moved += d;
                            }
                        }
                        (TouchPhase::Ended, Some(f)) if f.does == Touching::Scroll => f.down = false,
                        (TouchPhase::Ended, f) => {
                            then = match f.take() {
                                Some(f) if f.does == Touching::Open => {
                                    (i.active, i.aimed) = (None, Some(f.on));
                                    vec![Event::PointerMoved(f.from), button(Primary, true), button(Primary, false)]
                                }
                                Some(f) if f.does == Touching::Press => {
                                    // Held without moving it: the menu of what could have been dragged.
                                    let chain = hover_chain(Some(f.from));
                                    let own = chain.iter().position(|id| last.menus.contains(id));
                                    let menu = f.still && !i.used_up && now - f.began >= FINGER_RESTS[2] && own.is_some() && own <= chain.iter().position(|id| Some(*id) == i.active);
                                    if menu {
                                        (i.active, i.dragging) = (None, false);
                                        vec![Event::PointerMoved(at), button(Secondary, true), button(Secondary, false)]
                                    } else {
                                        vec![Event::PointerMoved(at), button(Primary, false)]
                                    }
                                }
                                _ => Vec::new(),
                            };
                            then.push(Event::PointerLeft);
                        }
                        (TouchPhase::Cancelled, f) => {
                            *f = None;
                            (i.active, i.press_started, i.dragging, i.pointer) = (None, None, false, None);
                        }
                        _ => {}
                    }
                    for e in then.into_iter().rev() {
                        self.late.push_front((e, now));
                    }
                }
                Event::Wheel(d) => {
                    if i.finger.as_ref().is_some_and(|f| !f.down) {
                        i.finger = None;
                    }
                    i.wheel += d;
                    turned = i.pointer.or(turned);
                }
                Event::Modifiers(m) => i.modifiers = m,
                Event::Key { key, pressed, .. } => {
                    if key == Key::Space {
                        i.space_up = !pressed;
                    }
                    i.held.retain(|k| *k != key);
                    if pressed {
                        i.held.push(key);
                    }
                    if pressed {
                        if key == Key::Tab {
                            i.keyboard_mode = true;
                        }
                        if matches!(key, Key::Tab | Key::Enter) {
                            moving = Some(key);
                        }
                        i.keys.push((e, i.modifiers));
                    } else if let Some((id, k)) = i.active_by_key
                        && k == key
                    {
                        i.active_by_key = None;
                        if i.focus == Some(id) && !i.used_up {
                            i.clicked = Some(id);
                        }
                    }
                }
                Event::Text(_) | Event::ImePreedit { .. } | Event::ImeCommit(_) => i.keys.push((e, i.modifiers)),
                Event::FileHovered(_) => i.file_hover = true,
                Event::FileHoverLeft => i.file_hover = false,
                Event::FileDropped(p) => {
                    i.file_hover = false;
                    i.dropped.push(p);
                }
                Event::WindowFocus(false) => {
                    // Key releases go to another window from here on.
                    i.keys.retain(|(e, _)| !matches!(e, Event::Key { key: Key::Space, .. }));
                    i.modifiers = Modifiers::NONE;
                    i.held.clear();
                    i.active_by_key = None;
                    i.active = None;
                    i.secondary_down = false;
                    i.middle_down.clear();
                    i.dragging = false;
                    i.finger = None;
                    if leaves {
                        // The user clicked somewhere else, which a layer learns only in this way.
                        i.press_chain = Some(Vec::new());
                    }
                }
                Event::WindowFocus(true) => {}
            }
        }
        if let Some(f) = i.finger.as_mut().filter(|f| !f.scrolls.is_empty()) {
            let since = (self.time - f.time) as f32;
            if f.moved != Vec2::ZERO {
                i.wheel += f.moved;
                f.velocity = f.velocity.lerp(f.moved / since.max(0.004), 0.6);
                (f.moved, f.time) = (Vec2::ZERO, self.time);
            } else if f.down && since > 0.1 {
                // It rests before it is lifted.
                f.velocity = Vec2::ZERO;
            }
            if !f.down {
                i.wheel += f.velocity * self.anim.dt;
                f.velocity = f.velocity * (-3.0 * self.anim.dt).exp();
                if self.anim.reduced || f.velocity.length() < 20.0 {
                    i.finger = None;
                }
            }
        }
        i.hover = hover_chain(i.pointer);
        if i.wheel != Vec2::ZERO {
            // The pointer may have left since.
            i.wheel_on = hover_chain(turned.or(i.pointer));
            if i.wheel_from.is_empty() || self.time - i.wheel_at > 0.25 {
                i.wheel_from = i.wheel_on.clone();
            }
            i.wheel_at = self.time;
        }
    }

    fn update_theme(&mut self) {
        let a = self.wall.analysis();
        self.dark_by_itself = match self.scheme {
            Scheme::Dark => true,
            Scheme::Light => false,
            // Some distance between the two limits, so a drifting scene cannot flicker.
            Scheme::Auto if self.dark_by_itself => a.luminance < 0.36,
            Scheme::Auto => a.luminance < 0.28,
        };
        let dark = self.material.dark().unwrap_or(self.dark_by_itself);
        self.dark_now = dark;
        let accent = self.accent.or(a.accent).unwrap_or(Theme::DEFAULT_ACCENT);
        // Every picture of a film has a slightly different one. Following each of them would keep
        // the whole window moving, so only a clear change counts, and at most one in a second.
        let film = self.wall.running().filter(|_| self.accent.is_none());
        let accent = match (film, self.taken) {
            (Some(id), Some((of, old, at))) if id == of && (old.is_near(accent) || self.time - at < 0.99) => old,
            (Some(id), _) => {
                self.taken = Some((id, accent, self.time));
                accent
            }
            _ => {
                self.taken = None;
                accent
            }
        };
        let id = Id::new("synex-theme");
        // The first time each of them is where it should be at once.
        let mut go = |key: &str, v: f32| self.anim.spring(if key.is_empty() { id } else { id.with(key) }, v, v, Spring::new(0.4, 1.0));
        let k = go("", if dark { 1.0 } else { 0.0 }).clamp(0.0, 1.0);
        let accent = Color::rgb(go("r", accent.r), go("g", accent.g), go("b", accent.b));
        let density = go("glass", self.glass_density);
        self.mix = (accent, density);
        if let Some(Change { way, .. }) = &mut self.changing {
            *way = self.anim.spring(id.with("material"), 0.0, 1.0, Spring::new(0.4, 1.0));
        }
        self.changing = self.changing.filter(|c| c.way < 0.999);
        self.themes.clear();
        self.theme_scopes.clear();
        // Left over if something went wrong in the middle of a frame.
        self.own_accent = None;
        let t = self.mixed_theme(k);
        if *self.theme != *t {
            self.theme = t;
        }
    }
    /// The theme between light and dark, with everything the app has set.
    fn mixed_theme(&mut self, dark: f32) -> Rc<Theme> {
        let (accent, density) = self.mix;
        let key = (accent, self.material, dark, self.own_accent.is_some());
        // The ones from inside a scope are different.
        if self.theme_scopes.is_empty()
            && let Some((_, t)) = self.themes.iter().find(|t| t.0 == key)
        {
            return t.clone();
        }
        let unseeing = self.unseeing;
        let dressed = |m: &Material| {
            let m = if unseeing { m.unseeing() } else { *m };
            let (light, night) = (|| m.dress(Theme::light(accent)), || m.dress(Theme::dark(accent)));
            match dark {
                0.0 => light(),
                1.0 => night(),
                _ => Theme::lerp(&light(), &night(), dark),
            }
        };
        let mut t = dressed(&self.material);
        if let Some(c) = self.changing {
            let mut start = dressed(&c.from);
            if let Some((m, way)) = c.over {
                start = Theme::lerp(&start, &dressed(&m), way);
            }
            t = Theme::lerp(&start, &t, c.way.clamp(0.0, 1.0));
        }
        t = t.glass_density(density);
        // An accent of its own is stronger than what was set around it.
        let own = (t.accent, t.on_accent, t.focus, t.selection);
        let (around, inside) = self.theme_scopes.split_at(self.own_accent.unwrap_or(0).min(self.theme_scopes.len()));
        self.theme_hook.iter().chain(around).for_each(|h| h(&mut t));
        if self.own_accent.is_some() {
            (t.accent, t.on_accent, t.focus, t.selection) = own;
        }
        inside.iter().for_each(|h| h(&mut t));
        let t = Rc::new(t.checked());
        if self.theme_scopes.is_empty() {
            self.themes.push((key, t.clone()));
        }
        t
    }
    /// Build something with another theme.
    fn themed<R>(&mut self, t: Rc<Theme>, f: impl FnOnce(&mut Ui) -> R) -> R {
        let before = std::mem::replace(&mut self.theme, t);
        let out = f(self);
        self.theme = before;
        out
    }

    fn end(&mut self) -> FrameOutput {
        let modal = self.keyboard_navigation();
        self.scroll_by_key(modal);
        self.last.modal = modal.map(|m| self.nodes[m.1].id);
        self.last.fields = std::mem::take(&mut self.fields);
        self.last.menus = std::mem::take(&mut self.menus);
        let lists = std::mem::take(&mut self.row_menus);
        self.last.menus.extend(self.menu_rows.iter().filter(|r| lists.contains(&r.1)).map(|r| r.0));
        self.last.rows = self.menu_rows.drain(..).map(|r| r.0).collect();
        let moved = self.layout();
        self.paint();
        if self.text.wants_another_frame() {
            self.request_repaint();
        }
        // What was set in this frame is seen in the next one, and only the last word counts.
        // What a layer has set is here by now.
        if !self.layer && self.look != self.look() {
            self.request_repaint();
        }
        self.trim_states();
        if self.elapsed > 0.5 {
            // Only room for the next frame by now, which nobody waits for.
            self.before.nodes = Vec::new();
        }
        let pointer = self.input.pointer;
        self.wall.focused = self.window.focused;
        let wall = !self.layer && self.wall.update(self.anim.dt, pointer, self.size, self.anim.reduced);
        // New or moved widgets read last frame's place, so show them once more.
        let glides = self.input.finger.as_ref().is_some_and(|f| !f.down);
        if self.anim.quick || wall || moved || glides || !self.late.is_empty() {
            self.repaint = Some(0.0);
        }
        // Look again when a resting finger comes to mean something else.
        if let Some(f) = self.input.finger.as_ref().filter(|f| f.down && f.still) {
            let held = self.time - f.began;
            if let Some(next) = FINGER_RESTS.into_iter().find(|t| *t > held) {
                self.request_repaint_after((next - held) as f32 + 0.001);
            }
        }
        // Behind a window that starts hidden it waits.
        if self.intro.is_some() && !self.away {
            self.repaint = Some(0.0);
        }
        // Of a layer the window decides, see `layer_frame`.
        if self.closing && !self.layer {
            self.commands.push(WindowCommand::Close);
        }
        if !self.layer {
            self.tray.events.clear();
        }
        let drifts = !self.layer && self.wall.drifts() && !self.anim.reduced;
        let creeps = self.anim.active && !(self.endless || self.clocks || drifts);
        self.endless |= self.anim.active || drifts;
        // What somebody asked for goes on without anybody looking, but not motion that never ends.
        let mut unseen = self.repaint;
        let calm = (self.clocks || self.endless) && self.repaint != Some(0.0);
        let only_clocks = calm && !self.endless;
        if calm {
            self.repaint = Some(0.0);
        }
        // A layer has neither a wallpaper nor an icon beside the clock.
        let (film, tray, notes) = if self.layer {
            (None, None, Vec::new())
        } else {
            self.desktop.end();
            // A film stands still behind a window that nobody sees.
            let (film, again) = self.wall.play(self.elapsed, self.anim.reduced || self.away);
            if again {
                (self.repaint, unseen) = (Some(0.0), Some(0.0));
            }
            (film, self.tray.wanted.take(), std::mem::take(&mut self.tray.notes))
        };
        FrameOutput {
            film,
            only_clocks,
            calm,
            with_film: film.filter(|s| calm && creeps && *s <= 1.0 / 22.0),
            repaint: self.repaint,
            unseen,
            // At rest there is one more, for what goes after a while here and in the renderer.
            tidy: (self.elapsed < REST).then_some(REST + 0.05),
            cursor: self.cursor,
            ime: self.ime,
            commands: std::mem::take(&mut self.commands),
            tray,
            notes,
            on_top: self.on_top,
            release: self.released,
        }
    }

    /// Let go of what can be made again, between two frames. `all` is for a window that nobody
    /// sees: then it is also what the last frame showed.
    pub(crate) fn give_back(&mut self, all: bool) {
        if !self.layer {
            self.text.release();
        }
        self.bare = all;
        let states = &mut self.states;
        self.heavy.retain(|k, h| {
            // Without an end while it is in use, see `trim_states`.
            let unused = all || h.gone != f64::MAX;
            if unused && let Some(s) = states.get_mut(k) {
                (h.trim)(s.as_mut());
            }
            !unused
        });
        self.states.shrink_to_fit();
        self.heavy.shrink_to_fit();
        self.list = DrawList::default();
        (self.nodes, self.roots, self.stack) = (Vec::new(), Vec::new(), Vec::new());
        self.before = Before::default();
        (self.used_ids, self.repeats, self.senses) = Default::default();
        for l in &mut self.desktop.layers {
            l.ui.give_back(all);
        }
    }

    /// Tab and Shift+Tab, unless a widget used them. Returns the topmost modal node and its
    /// priority.
    fn keyboard_navigation(&mut self) -> Option<(i32, usize)> {
        let mut steps = 0i32;
        self.input.keys.retain(|(e, m)| match e {
            Event::Key { key: Key::Tab, .. } if !m.ctrl && !m.alt => {
                steps += if m.shift { -1 } else { 1 };
                false
            }
            _ => true,
        });
        // The one that is drawn on top.
        let open = |n: &Node| n.overlay.filter(|o| o.modal && !n.inert);
        let modal = (0..self.nodes.len()).filter_map(|i| open(&self.nodes[i]).map(|o| (o.priority, i))).max();
        let stops: Vec<usize> = (0..self.nodes.len())
            .filter(|i| {
                let n = &self.nodes[*i];
                let sense = self.senses.get(&n.id).copied().unwrap_or_default();
                sense.has(Sense::FOCUS) && !n.inert && modal.is_none_or(|m| self.is_reachable(*i, m))
            })
            .collect();
        let order: Vec<Id> = stops.iter().map(|i| self.nodes[*i].id).collect();
        let focus = self.input.focus;
        let mut at = focus.and_then(|f| order.iter().position(|o| *o == f));
        if steps != 0 && !order.is_empty() {
            let next = match (at, focus.and_then(|f| self.nodes.iter().position(|n| n.id == f))) {
                (Some(i), _) => i as i32 + steps,
                // The focus was disabled or went away: go on from where it was.
                (None, place) => {
                    let gap = place.map(|p| stops.partition_point(|s| *s < p)).or(self.input.tab_at).unwrap_or(0);
                    gap.min(order.len()) as i32 + if steps > 0 { steps - 1 } else { steps }
                }
            };
            at = Some(next.rem_euclid(order.len() as i32) as usize);
            self.input.focus = at.map(|i| order[i]);
            self.reveal_next = self.input.focus;
            self.repaint = Some(0.0);
        }
        self.input.tab_at = at.or(self.input.tab_at);
        self.last.focus_order = order;
        modal
    }

    /// Whether the keyboard gets to a node while something modal is open: when it is inside
    /// of it or, like a toast, in an overlay above it.
    fn is_reachable(&self, i: usize, (priority, modal): (i32, usize)) -> bool {
        let mut at = Some(i);
        while let Some(p) = at {
            if p == modal || self.nodes[p].overlay.is_some_and(|o| o.priority > priority) {
                return true;
            }
            at = self.nodes[p].parent;
        }
        false
    }

    /// Keys that scroll and that no widget used go to the scroll area around the focus,
    /// otherwise to the one under the pointer, otherwise to the largest one.
    fn scroll_by_key(&mut self, modal: Option<(i32, usize)>) {
        let areas = std::mem::take(&mut self.scrollers);
        // The area they were for is gone.
        self.scroll_keys = None;
        let mut keys = Vec::new();
        self.input.keys.retain(|(e, m)| match e {
            Event::Key { key: key @ (Key::PageUp | Key::PageDown | Key::Home | Key::End), .. } if *m == Modifiers::NONE => {
                keys.push(*key);
                false
            }
            _ => true,
        });
        if keys.is_empty() {
            return;
        }
        let around = self.input.focus.map_or(Vec::new(), |f| self.last.chain(f, false));
        let size = |a: &Id| {
            let i = self.nodes.iter().position(|n| n.id == *a).filter(|i| !self.nodes[*i].inert && modal.is_none_or(|m| self.is_reachable(*i, m)))?;
            self.last.info.get(&self.nodes[i].id).map(|i| i.screen.w * i.screen.h)
        };
        let area = areas.iter().find(|a| around.contains(a)).or_else(|| areas.iter().find(|a| self.input.hover.contains(a)));
        let area = area.or_else(|| areas.iter().filter(|a| size(a).is_some()).max_by(|a, b| size(a).unwrap_or(0.0).total_cmp(&size(b).unwrap_or(0.0))));
        if let Some(a) = area {
            self.scroll_keys = Some((*a, keys));
            self.request_repaint();
        }
    }

    // --- Layout --------------------------------------------------------------

    /// Whether the boxes of the frame before are right for this one, because nothing that has a
    /// say in them is different.
    fn same_boxes(&self) -> bool {
        let b = &self.before;
        let content = |a: &Node, b: &Node| match (&a.content, &b.content) {
            (None, None) => true,
            (Some(Content::Text(a)), Some(Content::Text(b))) => a == b,
            (Some(Content::Size(a)), Some(Content::Size(b))) => a == b,
            (Some(Content::Custom(a)), Some(Content::Custom(b))) => a.same(&**b),
            _ => false,
        };
        // Where a floating box goes does not matter, but some are as wide as what they float beside.
        let floats = |n: &Node| match n.overlay.map(|o| o.placement) {
            None => 0,
            Some(Placement::Fill) => 1,
            Some(Placement::Anchor { match_width: true, .. }) => 2,
            Some(_) => 3,
        };
        let same = |(n, o): (&Node, &Node)| n.parent == o.parent && floats(n) == floats(o) && n.style == o.style && content(n, o);
        // The first node is as large as the window.
        let count = self.nodes.len();
        b.fonts == self.text.version && b.boxes.len() == count && b.nodes.len() == count && self.nodes.iter().zip(&b.nodes).all(same)
    }

    /// Compute every node's rectangle. Returns whether anything moved.
    fn layout(&mut self) -> bool {
        let same = self.same_boxes();
        let mut boxes = std::mem::take(&mut self.before.boxes);
        if !same {
            self.text.measure_all();
            boxes.clear();
            boxes.resize(self.nodes.len(), Place::default());
        }
        // Nodes that need a new box.
        let count = if same { 0 } else { self.nodes.len() };
        let margin = 8.0;
        let fits: Vec<usize> = (0..count).filter(|i| self.nodes[*i].style.fit > 0.0).collect();
        let mut tree: tf::TaffyTree<usize> = tf::TaffyTree::with_capacity(count);
        tree.disable_rounding();
        let mut ids = vec![tf::NodeId::new(0); count];
        for i in (0..count).rev() {
            let n = &self.nodes[i];
            let mut style = n.style.t.clone();
            if n.parent.is_some_and(|p| self.nodes[p].style.stack) && n.overlay.is_none() {
                style.grid_row = tf::line(1);
                style.grid_column = tf::line(1);
            }
            // An explicit size wins over growing from nothing.
            let in_row = n.parent.is_some_and(|p| self.nodes[p].style.is_row());
            let main = if in_row { style.size.width } else { style.size.height };
            if !main.is_auto() {
                style.flex_basis = tf::Dimension::auto();
            }
            if let Some(o) = &n.overlay {
                match o.placement {
                    Placement::Fill => {
                        style.size = tf::Size { width: tf::length(self.size.x), height: tf::length(self.size.y) };
                    }
                    _ => {
                        // Stay inside the window, but keep a tighter limit from the caller.
                        let limit = |v: &mut tf::LengthPercentageAuto, max: f32| {
                            let own = v.resolve_to_option(max, |_, _| 0.0).unwrap_or(max);
                            *v = tf::LengthPercentageAuto::length(own.min(max));
                        };
                        limit(&mut style.max_size.width, self.size.x - margin * 2.0);
                        limit(&mut style.max_size.height, self.size.y - margin * 2.0);
                    }
                }
            }
            let kids: Vec<_> = n.children.iter().map(|c| ids[*c]).collect();
            ids[i] = if kids.is_empty() && n.content.is_some() {
                tree.new_leaf_with_context(style, i)
            } else {
                tree.new_with_children(style, &kids)
            }
            .expect("children exist");
        }

        let mut roots: Vec<usize> = (0..self.nodes.len()).filter(|i| self.nodes[*i].overlay.is_some()).collect();
        roots.sort_by_key(|i| self.nodes[*i].overlay.map_or((0, 0), |o| (o.priority, o.rank)));
        roots.insert(0, 0);
        let anchored = roots.iter().any(|r| matches!(self.nodes[*r].overlay, Some(OverlaySpec { placement: Placement::Anchor { .. }, .. })));
        let index: QuickMap<Id, usize> = self.nodes.iter().enumerate().filter(|_| anchored).map(|(i, n)| (n.id, i)).collect();
        self.last.sides.clear();

        // A place that is not a number never equals itself, and the window would never rest.
        let snap = |v: f32| (finite(v) * self.sf).round() / self.sf;
        let mut content = vec![Vec2::ZERO; self.nodes.len()];
        let mut heights = vec![0.0; self.nodes.len()];
        // The root of a node: the main tree or the overlay it is in.
        let root_of = |mut i: usize| {
            while let Some(p) = self.nodes[i].parent.filter(|_| self.nodes[i].overlay.is_none()) {
                i = p;
            }
            i
        };
        let fits: Vec<(usize, usize)> = fits.into_iter().map(|i| (root_of(i), i)).collect();
        for &r in &roots {
            // An overlay may be anchored to a node laid out just before it.
            let anchor = match self.nodes[r].overlay.map(|o| o.placement) {
                Some(Placement::Anchor { to, .. }) => match index.get(&to) {
                    Some(i) => Some(self.nodes[*i].rect),
                    None => self.last.info.get(&to).map(|i| i.rect),
                }
                .or(Some(rect(self.size.x * 0.5, self.size.y * 0.5, 0.0, 0.0))),
                _ => None,
            };
            if let (Some(a), Some(Placement::Anchor { match_width: true, .. })) = (anchor, self.nodes[r].overlay.map(|o| o.placement)) {
                let mut s = tree.style(ids[r]).expect("node exists").clone();
                s.min_size.width = tf::length(a.w);
                tree.set_style(ids[r], s).expect("node exists");
            }
            let space = tf::Size {
                width: tf::AvailableSpace::Definite(self.size.x),
                height: tf::AvailableSpace::Definite(self.size.y),
            };
            // Floating boxes shrink to their content.
            let space = match self.nodes[r].overlay.map(|o| o.placement) {
                None | Some(Placement::Fill) => space,
                _ => tf::Size { width: tf::AvailableSpace::MaxContent, height: tf::AvailableSpace::MaxContent },
            };
            let floats = !matches!(self.nodes[r].overlay.map(|o| o.placement), None | Some(Placement::Fill));
            let (nodes, text) = (&self.nodes, &mut self.text);
            for pass in 0..if same { 0 } else { 3 } {
                tree.compute_layout_with_measure(ids[r], space, |input, _, ctx, style| {
                    taffy::compute_leaf_layout(input, style, |_, _| 0.0, |known, avail| {
                        let Some(c) = ctx.and_then(|i| nodes[*i].content.as_ref()) else { return tf::Size::ZERO };
                        measure(text, c, known, avail)
                    })
                })
                .expect("tree is valid");
                if pass == 0 && floats {
                    let mut style = tree.style(ids[r]).expect("node exists").clone();
                    let widest = style.max_size.width.resolve_to_option(self.size.x, |_, _| 0.0).unwrap_or(f32::MAX);
                    if style.size.width.is_auto() && tree.layout(ids[r]).expect("computed").size.width > widest - 0.5 {
                        // It has no room for its content. With a definite width the content adapts.
                        style.size.width = tf::length(widest);
                        tree.set_style(ids[r], style).expect("node exists");
                        continue;
                    }
                }
                // How many columns fit is only known now.
                if pass == 2 || !fits.iter().filter(|(root, _)| *root == r).fold(false, |any, (_, i)| fit_grid(&mut tree, ids[*i], &nodes[*i].style) || any) {
                    break;
                }
            }

            let mut todo = if same { Vec::new() } else { vec![r] };
            while let Some(i) = todo.pop() {
                let l = tree.layout(ids[i]).expect("computed");
                boxes[i] = Place { at: vec2(l.location.x, l.location.y), size: vec2(l.size.width, l.size.height), end: vec2(l.padding.right, l.padding.bottom) };
                todo.extend(&self.nodes[i].children);
            }

            let size = boxes[r].size;
            let window = Rect::from_min_size(Vec2::ZERO, self.size);
            let pos = match self.nodes[r].overlay.map(|o| o.placement) {
                None | Some(Placement::Fill) => Vec2::ZERO,
                Some(Placement::At(p)) => {
                    let flip = |p: f32, s: f32, max: f32| if p + s > max - margin && p - s > margin { p - s } else { p };
                    vec2(flip(p.x, size.x, window.w), flip(p.y, size.y, window.h))
                }
                Some(Placement::Anchor { side, align, gap, .. }) => {
                    let (p, side) = place(anchor.unwrap_or_default(), size, side, align, gap, window.expand(-margin));
                    self.last.sides.insert(self.nodes[r].id, side);
                    p
                }
            };
            let pos = if r == 0 || matches!(self.nodes[r].overlay.map(|o| o.placement), Some(Placement::Fill)) {
                pos
            } else {
                vec2(
                    pos.x.min(window.w - margin - size.x).max(margin),
                    pos.y.min(window.h - margin - size.y).max(margin),
                )
            };
            // Parents come before children in `nodes`, so one stack is enough.
            let mut todo = vec![(r, pos)];
            while let Some((i, origin)) = todo.pop() {
                let l = boxes[i];
                let at = if i == r { origin } else { origin + l.at };
                let (x, y) = (snap(at.x), snap(at.y));
                heights[i] = l.size.y;
                self.nodes[i].rect = rect(x, y, snap(at.x + l.size.x) - x, snap(at.y + l.size.y) - y);
                // How far the content reaches, for scrolling. The offset stays out of it:
                // far from the start it would add a rounding error that never rests.
                content[i] = if self.nodes[i].clip.is_none() {
                    self.nodes[i].rect.size()
                } else {
                    self.nodes[i].children.iter().fold(Vec2::ZERO, |m, c| {
                        let end = at + (boxes[*c].at + boxes[*c].size);
                        m.max(vec2(snap(end.x) - x + l.end.x, snap(end.y) - y + l.end.y))
                    })
                };
                let s = self.nodes[i].scroll;
                let next = at - vec2(snap(s.x), snap(s.y));
                todo.extend(self.nodes[i].children.iter().map(|c| (*c, next)));
            }
        }

        // Of closures and of boxes as wide as another one nobody knows whether they stay the same,
        // so there is no need to keep anything.
        let unsure = |n: &Node| {
            matches!(&n.content, Some(Content::Custom(m)) if m.about().is_none())
                || matches!(n.overlay, Some(OverlaySpec { placement: Placement::Anchor { match_width: true, .. }, .. }))
        };
        if self.nodes.iter().any(unsure) {
            (boxes, self.before.nodes) = (Vec::new(), Vec::new());
        }
        (self.before.boxes, self.before.fonts) = (boxes, self.text.version);

        let mut info = QuickMap::with_capacity_and_hasher(self.nodes.len(), Default::default());
        for (i, n) in self.nodes.iter().enumerate() {
            let twin = info.insert(n.id, Info {
                rect: n.rect,
                screen: Rect::ZERO,
                transform: Transform::IDENTITY,
                sense: n.sense,
                parent: n.parent.map(|p| self.nodes[p].id),
                is_overlay: n.overlay.is_some(),
                disabled: n.disabled,
                content: content[i],
                height: heights[i],
            });
            if twin.is_some() && !std::mem::replace(&mut self.warned, true) {
                log::warn!("two widgets have the same id ({:?}), so they share clicks and motion; use `push_id` in loops", n.id);
            }
        }
        let moved = self.last.info.len() != info.len()
            || info.iter().any(|(id, n)| self.last.info.get(id).is_none_or(|o| o.rect != n.rect || o.content != n.content));
        self.last.info = info;
        // A sheet beside the page stays while popovers come and go, so it is the last one to close.
        let beside = |i: &&usize| self.nodes[**i].overlay.is_some_and(|o| !o.modal && matches!(o.placement, Placement::Fill));
        let mut order: Vec<&usize> = roots.iter().filter(|i| self.nodes[**i].overlay.is_some_and(|o| o.dismissable)).collect();
        order.sort_by_key(|i| !beside(i));
        self.last.dismissable = order.into_iter().map(|i| self.nodes[*i].id).collect();
        self.roots = roots;
        moved
    }

    /// Compute the next layout from nothing.
    #[cfg(test)]
    pub(crate) fn measure_anew(&mut self) {
        self.before.boxes.clear();
    }
    /// The window is hidden, minimised or somewhere else, so nobody sees this frame.
    pub(crate) fn is_unseen(&self) -> bool {
        self.away
    }
    /// What the layout made of every node of the last frame.
    #[cfg(test)]
    pub(crate) fn places(&self) -> Vec<(Rect, Vec2, f32)> {
        self.nodes.iter().map(|n| &self.last.info[&n.id]).map(|i| (i.rect, i.content, i.height)).collect()
    }

    // --- Painting ------------------------------------------------------------

    fn paint(&mut self) {
        self.list.clear();
        if self.away {
            // What is where still counts, but there is no picture.
            for n in &mut self.nodes {
                (n.glass, n.paint, n.paint_over) = (None, None, None);
            }
        }
        let mut hits: Vec<(usize, Id)> = Vec::new();
        let mut painter = Painter {
            list: &mut self.list,
            text: &mut self.text,
            layer: 0,
            top_layer: 0,
            clip: ClipState::NONE,
            transform: Transform::IDENTITY,
            sf: self.sf,
            flat_nested: self.quality == Quality::Balanced,
            under: false,
            dark: 0.0,
            window: Rect::from_min_size(Vec2::ZERO, self.size),
        };
        for (k, r) in std::mem::take(&mut self.roots).into_iter().enumerate() {
            painter.clip = ClipState::NONE;
            painter.transform = Transform::IDENTITY;
            painter.layer = if k == 0 { 0 } else { painter.top_layer + 1 };
            painter.top_layer = painter.layer;
            paint_node(&mut self.nodes, r, &mut painter, &mut self.anim, &mut self.last.info, &mut hits);
        }
        self.list.settle();
        // Deeper layers are drawn on top no matter where they are in the tree.
        hits.sort_by_key(|(layer, _)| *layer);
        self.last.hits = hits.into_iter().map(|(_, id)| id).collect();
        self.last.semantics = std::mem::take(&mut self.semantics);
        self.last.escape = std::mem::take(&mut self.escape);
        self.last.chrome = std::mem::take(&mut self.chrome);
        let fills = |n: &&Node| n.overlay.is_some_and(|o| o.modal && matches!(o.placement, Placement::Fill));
        self.last.veils = self.nodes.iter().filter(fills).map(|n| n.id).collect();
    }
}

/// Whether a key does something in a text field, or might: see [`Ui::shortcut`].
fn is_for_typing(m: Modifiers, key: Key) -> bool {
    let mac = cfg!(target_os = "macos");
    // Ctrl and Alt together are AltGr, which types characters.
    let types = if mac { !m.logo && !m.ctrl } else { m.ctrl == m.alt && !m.logo };
    match key {
        Key::Char(c) => types || (m.command() && !m.alt && "acxvzy".contains(c)),
        Key::Space => types,
        Key::Enter => !m.ctrl && !m.alt && !m.logo,
        Key::F(_) => false,
        _ => mac || !m.alt,
    }
}

/// Adapt a grid of [`Style::grid_fit`] to the width it got. Returns whether anything changed.
fn fit_grid(tree: &mut tf::TaffyTree<usize>, grid: tf::NodeId, style: &Style) -> bool {
    use taffy::ResolveOrZero;
    let l = tree.layout(grid).expect("computed");
    let inner = l.size.width - l.padding.horizontal_components().sum() - l.border.horizontal_components().sum();
    let gap = style.t.gap.width.resolve_or_zero(Some(inner), |_, _| 0.0);
    let (columns, narrow) = style.fitting(inner, gap);
    let mut changed = false;
    if let Some(min) = narrow {
        let mut s = tree.style(grid).expect("node exists").clone();
        let mut one = Style::grid_fit(min);
        std::mem::swap(&mut s.grid_template_columns, &mut one.t.grid_template_columns);
        tree.set_style(grid, s).expect("node exists");
        changed = true;
    }
    for c in tree.children(grid).expect("node exists") {
        let s = tree.style(c).expect("node exists");
        if matches!(s.grid_column.start, tf::GridPlacement::Span(n) if n > columns) {
            let mut s = s.clone();
            s.grid_column = taffy::prelude::span(columns);
            tree.set_style(c, s).expect("node exists");
            changed = true;
        }
    }
    changed
}

fn paint_node(
    nodes: &mut [Node],
    i: usize,
    p: &mut Painter,
    anim: &mut AnimStore,
    info: &mut QuickMap<Id, Info>,
    hits: &mut Vec<(usize, Id)>,
) {
    let n = &mut nodes[i];
    let r = n.rect;
    let (before_t, before_layer, before_clip) = (p.transform, p.layer, p.clip);
    let mut offset = n.offset;
    if let Some(spring) = n.glide {
        // Follow the place relative to the parent, so scrolling does not count as moving.
        let parent = n.parent.map(|q| (nodes[q].rect.min(), nodes[q].scroll)).unwrap_or_default();
        let at = r.min() - parent.0 + parent.1;
        let n = &nodes[i];
        anim.speed = n.speed;
        let x = anim.spring_px(n.id.with("glide-x"), at.x, at.x, spring, 1.0);
        let y = anim.spring_px(n.id.with("glide-y"), at.y, at.y, spring, 1.0);
        offset += vec2(x, y) - at;
    }
    let n = &mut nodes[i];
    if n.scale != 1.0 || n.opacity < 1.0 || offset != Vec2::ZERO {
        let origin = r.at(n.origin.x, n.origin.y);
        p.transform = before_t.then_inner(&Transform::about(origin, n.scale, offset, n.opacity));
    }
    if n.above_all {
        p.layer = p.top_layer;
    }
    if n.raised {
        p.layer = (p.layer + 1).min(23);
    }
    // Counted for each node, so that covers side by side do not pile up.
    let around = std::mem::replace(&mut p.top_layer, p.layer);
    let screen = p.transform.rect(r).intersect(&p.clip.bounds);
    if let Some(e) = info.get_mut(&n.id) {
        e.screen = screen;
        e.transform = p.transform;
    }
    if n.sense != Sense::NONE && !screen.is_empty() {
        hits.push((p.layer, n.id));
    }
    // Leave room for shadows, which reach beyond the box.
    let visible = p.is_visible(r.expand(80.0));
    let dark = n.dark;
    p.dark = dark;
    // Taken in any case: nodes are kept for another frame, and what they draw with is not.
    let paint = n.paint.take();
    if visible {
        if let Some((g, radii, state)) = n.glass.take() {
            p.glass(r, radii, &g, state);
        }
        if let Some(f) = paint {
            f(p, r);
        }
    }
    let over = n.paint_over.take();
    if let Some(c) = n.clip {
        p.push_clip(r, c);
    }
    for c in std::mem::take(&mut nodes[i].children) {
        if nodes[c].overlay.is_none() {
            paint_node(nodes, c, p, anim, info, hits);
        }
    }
    p.clip = before_clip;
    if visible && let Some(f) = over {
        p.dark = dark;
        f(p, r);
    }
    p.transform = before_t;
    p.layer = before_layer;
    p.top_layer = p.top_layer.max(around);
}

fn measure(text: &mut TextSystem, c: &Content, known: tf::Size<Option<f32>>, avail: tf::Size<tf::AvailableSpace>) -> tf::Size<f32> {
    let max = known.width.or(match avail.width {
        tf::AvailableSpace::Definite(w) => Some(w),
        _ => None,
    });
    let min_content = known.width.is_none() && avail.width == tf::AvailableSpace::MinContent;
    let size = match c {
        Content::Size(s) => *s,
        Content::Custom(m) => m.size(text, max),
        Content::Text(spec) => {
            let flexible = spec.wrap || spec.max_lines.is_some();
            let mut s = text.layout(spec, if flexible { max } else { None }).size;
            if flexible {
                if min_content {
                    s.x = s.x.min(spec.style.size * 2.0);
                } else if let Some(m) = max {
                    s.x = s.x.min(m.max(0.0));
                }
            }
            // Rounded up, so that snapping to pixels never forces a new line break.
            vec2((s.x * 4.0).ceil() / 4.0, s.y)
        }
    };
    tf::Size { width: known.width.unwrap_or(finite(size.x).max(0.0)), height: known.height.unwrap_or(finite(size.y).max(0.0)) }
}

/// The lines of a text in its box, and where they begin. `px` is the size of a pixel.
pub(crate) fn place_text(text: &mut TextSystem, s: &TextSpec, r: Rect, px: f32) -> (Rc<TextLayout>, Vec2) {
    // Snapping to pixels takes up to one of them away from the box.
    let mut l = text.layout(s, Some(r.w + px));
    // The box was measured without this pixel, and may be made for one more line.
    for w in [r.w, r.w - px] {
        if s.wrap && r.h - l.size.y > s.style.size {
            l = Some(text.layout(s, Some(w))).filter(|n| n.size.y < r.h + 1.0).unwrap_or(l);
        }
    }
    // Shorter than its box: centre it, as in a button of fixed height.
    let y = ((r.h - l.size.y) * 0.5).max(0.0);
    (l, r.min() + vec2(0.0, y))
}

/// Position a box beside an anchor, flipping to the other side if it does not fit.
fn place(a: Rect, size: Vec2, side: Side, align: f32, gap: f32, area: Rect) -> (Vec2, Side) {
    let room = |s: Side| match s {
        Side::Bottom => area.bottom() - a.bottom() - gap - size.y,
        Side::Top => a.y - gap - size.y - area.y,
        Side::Right => area.right() - a.right() - gap - size.x,
        Side::Left => a.x - gap - size.x - area.x,
    };
    let other = match side {
        Side::Bottom => Side::Top,
        Side::Top => Side::Bottom,
        Side::Left => Side::Right,
        Side::Right => Side::Left,
    };
    let side = if room(side) < 0.0 && room(other) > room(side) { other } else { side };
    let x = a.x + (a.w - size.x) * align;
    let y = a.y + (a.h - size.y) * align;
    let p = match side {
        Side::Bottom => vec2(x, a.bottom() + gap),
        Side::Top => vec2(x, a.y - gap - size.y),
        Side::Right => vec2(a.right() + gap, y),
        Side::Left => vec2(a.x - gap - size.x, y),
    };
    (p, side)
}

/// Building blocks for widgets.
impl Ui {
    /// An id for a widget: `key` combined with the enclosing scope. Equal keys in
    /// one scope get distinct ids in the order they appear.
    pub fn make_id(&mut self, key: impl std::hash::Hash) -> Id {
        let base = self.scopes.last().copied().unwrap_or(Id::ROOT).with(key);
        let mut id = base;
        while !self.used_ids.insert(id) {
            // Go on where the last one ended: a log may have thousands of equal labels.
            let n = self.repeats.entry(base).or_insert(0);
            *n += 1;
            id = base.with(*n);
        }
        id
    }
    /// The id that this one gets inside of the scope being built.
    pub(crate) fn in_scope(&self, id: Id) -> Id {
        match self.scopes.last() {
            Some(s) if *s != self.root => s.with(id),
            _ => id,
        }
    }
    /// Give everything inside its own namespace. Use this in loops, with a key that
    /// stays with the item, so state follows items that are moved or removed.
    pub fn push_id<R>(&mut self, key: impl std::hash::Hash, f: impl FnOnce(&mut Ui) -> R) -> R {
        let id = self.scopes.last().copied().unwrap_or(Id::ROOT).with(key);
        self.with_scope(id, f)
    }
    /// Like [`Ui::push_id`], with an id that already exists.
    pub fn with_scope<R>(&mut self, id: Id, f: impl FnOnce(&mut Ui) -> R) -> R {
        // Not the id itself: what is inside must not get the ids that the widget around it
        // made with `id.with(..)`.
        self.scopes.push(id.with("scope"));
        let r = f(self);
        self.scopes.pop();
        r
    }

    /// Add a node and build its children.
    pub fn add<R>(&mut self, node: Node, children: impl FnOnce(&mut Ui) -> R) -> R {
        // What floats above a selectable text is not part of it.
        let around = node.overlay.is_some().then(|| self.select.take());
        let inside = node.style.material.clone();
        self.push_node(node);
        let r = match inside {
            Some(m) => self.with_material(*m, children),
            None => children(self),
        };
        self.stack.pop();
        if let Some(s) = around {
            self.select = s;
        }
        r
    }
    /// Add a node without children.
    pub fn leaf(&mut self, node: Node) {
        self.push_node(node);
        self.stack.pop();
    }
    fn push_node(&mut self, mut node: Node) {
        let i = self.nodes.len();
        let parent = self.stack.last().copied().unwrap_or(0);
        // A widget with an id of its own keeps it, and what is drawn of it again gets another one.
        if self.echo && self.nodes.iter().any(|n| n.id == node.id) {
            node.id = node.id.with("echo");
        }
        node.parent = Some(parent);
        node.dark = self.theme.dark;
        node.speed = self.anim.speed;
        node.sense = self.senses.get(&node.id).copied().unwrap_or_default();
        // Fade a disabled group once, at its outermost nodes.
        node.disabled = self.disabled > 0;
        if node.disabled && !self.nodes[parent].disabled {
            node.opacity *= self.theme.disabled_opacity.clamp(0.0, 1.0);
        }
        if let Some((g, _, _)) = &mut node.glass {
            let t = &self.theme;
            if g.body != Body::Glass && (g.body == t.glass_card.body || g.body == t.glass_control.body) && self.bare_fill().is_some() {
                g.body = t.glass_panel.body;
            }
            node.panel = t.glass_panel.body;
        }
        // Glass shields what is below it even if nobody asked.
        if node.glass.is_some() && node.sense == Sense::NONE {
            node.sense = Sense::HOVER;
        }
        if let Some(o) = &mut node.overlay {
            // What an overlay opens, a menu in a dialog for example, belongs above it.
            let mut at = Some(parent);
            while let Some(p) = at {
                if let Some(outer) = self.nodes[p].overlay {
                    if outer.priority >= o.priority {
                        (o.priority, o.rank) = (outer.priority, o.rank.max(outer.rank));
                    }
                    break;
                }
                at = self.nodes[p].parent;
            }
        }
        node.inert |= self.nodes[parent].inert;
        if node.inert {
            node.sense = Sense::NONE;
        }
        if node.overlay.is_none() {
            self.nodes[parent].children.push(i);
        }
        self.nodes.push(node);
        self.stack.push(i);
    }
    pub(crate) fn parent_is_row(&self) -> bool {
        self.stack.last().is_some_and(|i| self.nodes[*i].style.is_row())
    }
    /// Whether the container being filled lies on glass or on something painted, and not on
    /// the bare wallpaper.
    pub(crate) fn on_surface(&self) -> bool {
        self.stack.iter().map(|i| &self.nodes[*i]).any(|n| n.glass.is_some() || n.paint.is_some())
    }
    pub(crate) fn on_glass(&self) -> bool {
        self.stack.iter().any(|i| self.nodes[*i].glass.is_some())
    }
    /// Cards and controls of a plain colour are made to lie on a panel of it. Right on the
    /// wallpaper, or on another material, they need the colour of the panel themselves, which
    /// is this one.
    pub(crate) fn bare_fill(&self) -> Option<Fill> {
        let panel = self.theme.glass_panel.body;
        let f = match panel {
            Body::Fill(f) => f,
            Body::Wash(f) if self.changing.is_some() => f,
            _ => return None,
        };
        let below = self.stack.iter().rev().map(|i| &self.nodes[*i]).find(|n| n.glass.is_some());
        below.is_none_or(|n| n.panel != panel).then_some(f)
    }
    /// The glass of a control that draws it by itself.
    pub(crate) fn control_glass(&self) -> Glass {
        let g = self.theme.glass_control;
        if g.body == Body::Glass || self.bare_fill().is_none() {
            return g;
        }
        Glass { body: self.theme.glass_panel.body, ..g }
    }
    /// The glass of a card here. A card is made to lie on a panel, whose glass already evens
    /// out the wallpaper; one that lies right on the wallpaper has to do that itself.
    pub(crate) fn card_glass(&self) -> Glass {
        let t = &self.theme;
        // One with a colour of its own is put on that of a panel where it needs it.
        if self.on_glass() || t.glass_card.is_fill() {
            return t.glass_card;
        }
        let (card, panel) = (t.glass_card, t.glass_panel);
        Glass { legibility: panel.legibility, blur: card.blur.max(panel.blur), tint: panel.tint, brightness: panel.brightness, ..card }
    }
    /// Add children to a node that was already added in this frame: a badge on a finished
    /// button, or a footer that content further down fills in. Without such a node they are
    /// added here.
    pub fn extend_node<R>(&mut self, id: Id, children: impl FnOnce(&mut Ui) -> R) -> R {
        let Some(i) = self.nodes.iter().rposition(|n| n.id == id) else { return children(self) };
        self.stack.push(i);
        let r = children(self);
        self.stack.pop();
        r
    }
    /// Space the container being filled puts between its children, horizontal and vertical.
    pub(crate) fn parent_gaps(&self) -> Vec2 {
        let gap = self.stack.last().map(|i| self.nodes[*i].style.t.gap);
        let px = |v: tf::LengthPercentage| tf::LengthPercentageAuto::from(v).resolve_to_option(0.0, |_, _| 0.0).unwrap_or(0.0);
        gap.map_or(Vec2::ZERO, |g| vec2(px(g.width), px(g.height)))
    }
    /// Space the current container leaves between its children, along its main axis.
    pub(crate) fn parent_gap(&self) -> f32 {
        use taffy::util::ResolveOrZero;
        let Some(n) = self.stack.last().map(|i| &self.nodes[*i]) else { return 0.0 };
        let gap = if n.style.is_row() { n.style.t.gap.width } else { n.style.t.gap.height };
        gap.resolve_or_zero(Some(0.0), |_, _| 0.0)
    }
    /// A node that shows text.
    pub fn text_node(&mut self, id: Id, style: Style, spec: TextSpec, color: Color) {
        self.marked_text(id, style, spec, color, |_, _, _| {});
    }
    /// A node that shows text on top of something that depends on its lines.
    pub(crate) fn marked_text(&mut self, id: Id, style: Style, spec: TextSpec, color: Color, below: impl FnOnce(&mut Painter, &TextLayout, Vec2) + 'static) {
        let s = spec.clone();
        self.leaf(Node::new(id, style).measure_text(spec).paint(move |p, r| {
            let px = 1.0 / p.scale_factor();
            let (l, at) = place_text(p.text, &s, r, px);
            below(p, &l, at);
            p.text(&l, at, color);
        }));
    }

    /// Declare what a widget reacts to and find out what happened to it. Call this
    /// before adding the node with the same id.
    pub fn interact(&mut self, id: Id, sense: Sense) -> Response {
        if self.echo {
            // It looks like the widget itself, but nothing happens twice.
            self.echo = false;
            let r = self.interact(id, Sense::NONE);
            self.echo = true;
            return Response { press_started: false, clicked: false, double_clicked: false, secondary_clicked: false, drag_started: false, dragged: false, drag_stopped: false, ..r };
        }
        let enabled = self.disabled == 0;
        // What scrolls still does, see `wheel_over`.
        let sense = if enabled { sense } else { Sense(1 | sense.0 & Sense::SCROLL.0) };
        let e = self.senses.entry(id).or_default();
        *e = *e | sense;
        let info = self.last.info.get(&id);
        let i = &self.input;
        let active = i.active == Some(id) || i.active_by_key.is_some_and(|(a, _)| a == id);
        let over = i.hover.contains(&id);
        let focused = i.focus == Some(id);
        let mut r = Response {
            id,
            rect: info.map_or(Rect::ZERO, |i| i.rect),
            hovered: over && (i.active.is_none() || active) && enabled,
            pressed: active,
            press_started: i.press_started == Some(id),
            clicked: i.clicked == Some(id),
            double_clicked: i.double_clicked == Some(id),
            secondary_clicked: i.secondary == Some(id),
            drag_started: i.drag_started == Some(id),
            dragged: i.dragging && i.active == Some(id),
            drag_stopped: i.drag_stopped == Some(id),
            drag_delta: if i.active == Some(id) || i.drag_stopped == Some(id) { i.drag_delta } else { Vec2::ZERO },
            pointer: i.pointer.map(|p| info.map_or(p, |i| i.transform.inverse_point(p))),
            focused,
            focus_visible: focused && i.keyboard_mode,
            changed: false,
            enabled,
        };
        if !enabled {
            r = Response { pressed: false, clicked: false, double_clicked: false, secondary_clicked: false, drag_started: false, dragged: false, drag_stopped: false, focused: false, focus_visible: false, press_started: false, ..r };
        } else if focused && sense.has(Sense::CLICK) && i.active_by_key.is_none() {
            // Enter acts at once; Space acts when it is released, like a mouse button.
            if self.consume_key(Modifiers::NONE, Key::Enter) {
                r.clicked = true;
            } else if self.consume_key(Modifiers::NONE, Key::Space) {
                if self.input.space_up {
                    r.clicked = true;
                } else {
                    self.input.active_by_key = Some((id, Key::Space));
                    self.input.used_up = false;
                    r.pressed = true;
                }
            }
        }
        r
    }
    /// What a node with this id looked like last frame, in layout coordinates.
    pub fn rect_of(&self, id: Id) -> Option<Rect> {
        self.last.info.get(&id).map(|i| i.rect)
    }
    /// Take over a press that began on something inside of `id` and became a drag there, so
    /// that a card can be swiped away also where it is covered by a button. What wants to be
    /// dragged itself, such as a slider, keeps the press. Call it before
    /// [`interact`](Ui::interact).
    pub(crate) fn claim_drag(&mut self, id: Id, slack: f32) {
        let i = &mut self.input;
        let (Some(a), Some(p)) = (i.active, i.pointer) else { return };
        let own = a == id || self.last.info.get(&a).is_none_or(|n| n.sense.has(Sense::DRAG));
        let d = p - i.press_pos;
        // Up and down belongs to the page, which a finger may be scrolling.
        if own || i.dragging || d.x.abs() <= slack || d.y.abs() > d.x.abs() || !self.last.chain(a, false).contains(&id) {
            return;
        }
        i.active = Some(id);
        i.dragging = true;
        i.drag_started = Some(id);
        i.drag_delta = p - i.press_pos;
    }
    /// The part of a node that was visible last frame, in the same coordinates as
    /// [`Ui::rect_of`]. Long lists build only what lies in it.
    pub fn visible_rect(&self, id: Id) -> Option<Rect> {
        let i = self.last.info.get(&id)?;
        Some(Rect::from_min_max(i.transform.inverse_point(i.screen.min()), i.transform.inverse_point(i.screen.max())))
    }
    /// Size of a clipping node's content last frame, padding included.
    pub fn content_size_of(&self, id: Id) -> Vec2 {
        self.last.info.get(&id).map_or(Vec2::ZERO, |i| i.content)
    }
    /// Height in the last frame, not fitted to whole pixels.
    pub(crate) fn exact_height(&self, id: Id) -> Option<f32> {
        self.last.info.get(&id).map(|i| i.height)
    }
    /// Describe a widget to assistive technology and tests.
    pub fn describe(&mut self, id: Id, mut s: Semantics) {
        if self.echo {
            return;
        }
        s.enabled &= self.disabled == 0;
        if let Some((_, w)) = self.words.iter().find(|w| *w.0 == *s.label) {
            s.label = (*w).into();
        }
        self.semantics.push((id, s));
    }
    /// Height of the first widget in a node that is being filled, if that is known before the layout.
    pub(crate) fn first_height(&self, id: Id) -> Option<f32> {
        let i = self.nodes.iter().rposition(|n| n.id == id)?;
        self.nodes[i + 1..].iter().find_map(|n| n.style.t.size.height.into_option())
    }
    /// Fill the control's side of a form row. While there is an error, its field shows that.
    pub(crate) fn in_row<R>(&mut self, bad: bool, f: impl FnOnce(&mut Ui) -> R) -> R {
        let row = self.stack.last().copied().filter(|_| bad);
        let around = std::mem::replace(&mut self.bad_row, row);
        let r = f(self);
        self.bad_row = around;
        r
    }
    /// The field being shown belongs to a form row with an error. One in a list that is opened
    /// from there does not.
    pub(crate) fn is_in_bad_row(&self) -> bool {
        self.bad_row.is_some_and(|row| self.stack.iter().skip_while(|i| **i != row).skip(1).all(|i| self.nodes[*i].overlay.is_none()))
    }
    /// Call the control in `f` by this name if it has none of its own. Returns whether it had none.
    pub(crate) fn named<R>(&mut self, name: &str, f: impl FnOnce(&mut Ui) -> R) -> (R, bool) {
        let before = self.semantics.len();
        let r = f(self);
        let text = |s: &Semantics| matches!(s.role, Role::Label | Role::Heading | Role::Image | Role::Group | Role::Alert | Role::Tooltip);
        let mut new: Vec<&mut Semantics> = self.semantics.iter_mut().skip(before).map(|s| &mut s.1).filter(|s| !text(s)).collect();
        // A field alone may have been called by its placeholder.
        let only = new.first().is_some_and(|s| matches!(s.role, Role::TextField | Role::ComboBox)) && new.iter().skip(1).all(|s| s.role == Role::Button);
        let found = new.iter_mut().find(|s| only || s.label.is_empty());
        (r, found.map(|s| s.label = name.into()).is_some())
    }
    pub(crate) fn semantics(&self) -> &[(Id, Semantics)] {
        &self.last.semantics
    }
    /// The nodes around this one, innermost first.
    pub(crate) fn ancestors(&self, id: Id) -> impl Iterator<Item = Id> {
        self.last.chain(id, true).into_iter().skip(1)
    }
    pub(crate) fn can_click(&self, id: Id) -> bool {
        self.last.info.get(&id).is_some_and(|i| i.sense.has(Sense::TAP))
    }
    pub(crate) fn can_focus(&self, id: Id) -> bool {
        self.last.info.get(&id).is_some_and(|i| i.sense.has(Sense::FOCUS))
    }
    /// Click a widget from code, as assistive technology does. The widget reports the
    /// click in the next frame.
    pub fn click(&mut self, id: Id) {
        if self.can_click(id) {
            self.click_next = Some(id);
            self.request_repaint();
        }
    }
    /// Something was pressed in this frame that is not inside of this node.
    pub(crate) fn pressed_elsewhere(&self, id: Id) -> bool {
        self.input.press_chain.as_ref().is_some_and(|c| !c.contains(&id))
    }
    /// Something inside of this node was pressed in this frame, or in an overlay opened from there.
    pub(crate) fn pressed_inside(&self, id: Id) -> bool {
        self.input.press_chain.as_ref().is_some_and(|c| c.contains(&id))
    }
    /// What lies on top under the pointer, as of the last frame.
    pub(crate) fn under_pointer(&self) -> Option<Id> {
        self.input.hover.first().copied()
    }
    /// The press that goes on has done what it was for: letting go of it is no click any more.
    pub(crate) fn use_up_press(&mut self) {
        let i = &mut self.input;
        i.used_up = true;
        // A finger that may still scroll becomes a press only when it is lifted.
        if let Some(f) = i.finger.as_mut().filter(|f| f.down && f.does == Touching::Open) {
            f.does = Touching::Over;
            i.active = None;
        }
    }
    /// Take what is dragged out of the hand.
    pub(crate) fn let_go(&mut self) {
        (self.input.active, self.input.dragging) = (None, false);
    }
    /// Let a widget that is there already be dragged, by a finger after a moment, and fade it.
    pub(crate) fn make_draggable(&mut self, id: Id, opacity: f32) {
        let sense = Sense::TAP | Sense::DRAG_HELD;
        let e = self.senses.entry(id).or_default();
        *e = *e | sense;
        if let Some(n) = self.nodes.iter_mut().rev().find(|n| n.id == id) {
            if !n.inert {
                n.sense = n.sense | sense;
            }
            n.opacity *= opacity;
        }
    }
    /// Draw widgets once more that are there already. They look the same and do nothing.
    pub(crate) fn echo<R>(&mut self, f: impl FnOnce(&mut Ui) -> R) -> R {
        let before = std::mem::replace(&mut self.echo, true);
        let r = f(self);
        self.echo = before;
        r
    }
    pub(crate) fn is_echo(&self) -> bool {
        self.echo
    }
    /// Get every key from the next frame on, before the shortcuts of the app and the dialog around
    /// it do. Say so in each frame, and with the keyboard focus. Returns the keys of this frame.
    pub(crate) fn record_keys(&mut self, id: Id) -> Vec<(Event, Modifiers)> {
        self.recorder = Some(id);
        self.recorded.as_mut().map(std::mem::take).unwrap_or_default()
    }
    /// Keys are being recorded, so they mean nothing to anybody else. That goes for Alt on its own
    /// as well.
    pub(crate) fn is_recording(&self) -> bool {
        self.recorded.is_some()
    }
    pub(crate) fn finger_on_screen(&self) -> bool {
        self.input.finger.as_ref().is_some_and(|f| f.down)
    }
    /// Resting on this widget opens a menu for a finger, which has no right button.
    pub(crate) fn rests_for_menu(&self, id: Id) -> bool {
        self.last.chain(id, false).iter().any(|a| self.last.menus.contains(a))
    }
    /// How much further the content of a scroll area goes than its view. Zero for other nodes.
    pub(crate) fn hidden_in(&self, id: Id) -> Vec2 {
        let i = self.last.info.get(&id).filter(|i| i.sense.has(Sense::SCROLL));
        i.map_or(Vec2::ZERO, |i| (i.content - i.rect.size()).max(Vec2::ZERO))
    }
    pub(crate) fn screen_rect(&self, id: Id) -> Option<Rect> {
        self.last.info.get(&id).map(|i| i.screen)
    }

    // --- Overlays ------------------------------------------------------------

    /// Whether the user wants a [dismissable](Node::dismissable) overlay to go away:
    /// Escape while it is the topmost one, or a press outside of it. Presses on
    /// `anchor` do not count, because the anchor toggles the overlay itself.
    pub fn dismissed(&mut self, id: Id, anchor: Option<Id>) -> bool {
        if self.escape_pressed(id) {
            return true;
        }
        self.last.info.contains_key(&id)
            && self.input.press_chain.as_ref().is_some_and(|c| !c.contains(&id) && anchor.is_none_or(|a| !c.contains(&a)))
    }
    /// Escape was pressed while this [dismissable](Node::dismissable) overlay was the topmost
    /// one. For overlays that decide themselves what a press outside means.
    pub fn escape_pressed(&mut self, id: Id) -> bool {
        let kept = self.last.escape.iter().any(|e| self.last.chain(*e, true).contains(&id));
        self.last.dismissable.last() == Some(&id) && !kept && self.consume_key(Modifiers::NONE, Key::Escape)
    }
    /// Say in every frame in which it is true that a widget has a use for Escape itself, such
    /// as giving up a drag or taking back what was typed. A dialog around it asks for the key
    /// first and would close otherwise.
    pub fn keep_escape(&mut self, id: Id) {
        if self.disabled == 0 {
            self.escape.push(id);
        }
    }
    /// Something outside of `id` has a use for Escape, see [`Ui::keep_escape`].
    pub(crate) fn escape_kept_beside(&self, id: Id) -> bool {
        self.last.escape.iter().any(|e| !self.last.chain(*e, true).contains(&id))
    }
    /// The overlay that Escape would close.
    pub(crate) fn top_dismissable(&self) -> Option<Id> {
        self.last.dismissable.last().copied()
    }
    /// The side an anchored overlay ended up on.
    pub fn overlay_side(&self, id: Id) -> Option<Side> {
        self.last.sides.get(&id).copied()
    }
    /// Animate something in and out. Returns 0..=1 (with overshoot, depending on the
    /// spring) while any of it should be drawn and `None` once it is gone.
    pub fn presence(&mut self, id: Id, open: bool, spring: Spring) -> Option<f32> {
        let id = id.with("presence");
        if !open && !self.anim.contains(id) {
            return None;
        }
        // Closing never bounces back into view.
        let spring = if open { spring } else { Spring::new(spring.response * 0.7, 1.0) };
        let v = self.anim.spring(id, 0.0, if open { 1.0 } else { 0.0 }, spring);
        (open || v > 0.004).then_some(v.max(0.0))
    }

    // --- Motion --------------------------------------------------------------

    /// Spring towards `target`. The first call starts at the target, without moving.
    pub fn animate(&mut self, id: Id, target: f32, spring: Spring) -> f32 {
        self.anim.spring(id, target, target, spring)
    }
    /// The same for a value of which one unit moves something by `px` pixels. Knowing that, a
    /// motion too slow to see does not keep a fast screen busy.
    pub(crate) fn animate_px(&mut self, id: Id, target: f32, spring: Spring, px: f32) -> f32 {
        self.anim.spring_px(id, target, target, spring, px)
    }
    /// Spring towards `target`, starting from `initial` when first shown.
    pub fn animate_from(&mut self, id: Id, initial: f32, target: f32, spring: Spring) -> f32 {
        self.anim.spring(id, initial, target, spring)
    }
    /// 0 when off, 1 when on, springing in between.
    pub fn animate_bool(&mut self, id: Id, on: bool, spring: Spring) -> f32 {
        self.animate(id, if on { 1.0 } else { 0.0 }, spring)
    }
    pub fn animate_color(&mut self, id: Id, c: Color, spring: Spring) -> Color {
        Color::rgba(
            self.animate(id.with("r"), c.r, spring),
            self.animate(id.with("g"), c.g, spring),
            self.animate(id.with("b"), c.b, spring),
            self.animate(id.with("a"), c.a, spring),
        )
    }
    /// Move over a fixed time instead of with a spring.
    pub fn tween(&mut self, id: Id, target: f32, secs: f32, easing: Easing) -> f32 {
        self.anim.tween(id, target, target, secs, easing)
    }
    pub fn tween_from(&mut self, id: Id, initial: f32, target: f32, secs: f32, easing: Easing) -> f32 {
        self.anim.tween(id, initial, target, secs, easing)
    }
    /// Push a running spring; it wobbles and settles where it was heading.
    pub fn impulse(&mut self, id: Id, velocity: f32) {
        self.anim.impulse(id, velocity);
    }
    /// How fast a spring is moving, in units per second.
    pub fn velocity(&self, id: Id) -> f32 {
        self.anim.velocity(id)
    }
    /// Jump to a value without animating.
    pub fn set_animation(&mut self, id: Id, value: f32) {
        self.anim.set(id, value);
    }
    /// The user or the app asked for less motion.
    pub fn reduced_motion(&self) -> bool {
        self.anim.reduced
    }
    /// Without this the setting of the system counts (on Windows).
    pub fn set_reduced_motion(&mut self, on: bool) {
        self.anim.reduced = on;
        self.motion_chosen = true;
    }
    /// How fast everything moves: 1 is as designed, 2 twice as fast. It counts for springs and
    /// fades, not for what a finger throws and not for pictures and videos.
    pub fn set_motion_speed(&mut self, times: f32) {
        self.motion_speed = speed(times);
        self.anim.speed = self.motion_speed;
    }
    /// How fast everything moves here.
    pub fn motion_speed(&self) -> f32 {
        self.anim.speed.unwrap_or(1.0)
    }
    /// Let part of the interface move faster or slower than the rest: `times` as fast as designed.
    pub fn with_motion_speed<R>(&mut self, times: f32, f: impl FnOnce(&mut Ui) -> R) -> R {
        let here = std::mem::replace(&mut self.anim.speed, speed(times));
        let r = f(self);
        self.anim.speed = here;
        r
    }
    pub(crate) fn system_reduced_motion(&mut self, on: bool) {
        if !self.motion_chosen {
            self.anim.reduced = on;
        }
    }
    /// Play an opening now, for example to show it again. When the program starts,
    /// [`App::intro`](crate::App::intro) is simpler. Call it once, not in every frame.
    pub fn play_intro(&mut self, i: impl Into<crate::intro::Intro>) {
        self.open_with(i.into(), false);
    }
    /// `veiled`: the program is just starting, see `Playing`.
    pub(crate) fn open_with(&mut self, i: crate::intro::Intro, veiled: bool) {
        let real = matches!(self.clipboard, Clipboard::System(_));
        self.intro = crate::intro::Playing::new(i, self, real, veiled).map(Box::new);
        if self.intro.is_none() {
            log::warn!("the opening has no text that could be shown");
        }
        self.request_repaint();
    }
    /// Let the opening fade out, as a click does.
    pub fn skip_intro(&mut self) {
        if let Some(i) = &mut self.intro {
            i.skip();
        }
    }
    /// An opening is there, or is about to start. It is over in the frame in which this is `false`
    /// again.
    pub fn intro_playing(&self) -> bool {
        self.intro.is_some()
    }
    /// Seconds since the app started. Call [`Ui::request_repaint`] when you draw with it.
    pub fn time(&self) -> f64 {
        self.time
    }
    /// Length of this frame in seconds.
    pub fn dt(&self) -> f32 {
        self.anim.dt
    }
    /// The same for what moves by itself, see [`Ui::set_motion_speed`].
    pub(crate) fn motion_dt(&self) -> f32 {
        self.anim.dt * self.motion_speed()
    }
    /// Draw another frame right after this one, as often as the screen shows a new picture.
    pub fn request_repaint(&mut self) {
        self.repaint = Some(0.0);
    }
    /// Like [`request_repaint`](Ui::request_repaint), for motion that goes on all the time: a
    /// player, a running spectrum, a scene. It stays smooth, but a screen with 120 hertz or
    /// more does not get every picture: between 50 and 100 in a second. That costs a fraction
    /// of the power. While something else moves or the pointer is used, there are as many
    /// frames as ever.
    pub fn request_repaint_endless(&mut self) {
        self.endless = true;
    }
    /// Draw another frame right away because time is running out, though nothing moves.
    pub(crate) fn clock_runs(&mut self) {
        self.clocks = true;
    }
    /// Draw another frame in `secs` seconds. That also counts while the window is hidden or
    /// minimised, so it is good for work that has to go on in the background.
    pub fn request_repaint_after(&mut self, secs: f32) {
        // Nobody knows when something that is no number is.
        if !secs.is_nan() {
            let secs = secs.max(0.0);
            self.repaint = Some(self.repaint.map_or(secs, |r| r.min(secs)));
        }
    }

    /// For other threads: a window at rest does not run your code until something happens in it,
    /// so call [`Waker::wake`] when there is something new to show.
    pub fn waker(&self) -> Waker {
        Waker(self.wake.clone())
    }

    // --- State ---------------------------------------------------------------

    /// Work on a value stored under `id`. It is created on first use and kept.
    pub fn with_state<T: Default + 'static, R>(&mut self, id: Id, f: impl FnOnce(&mut T) -> R) -> R {
        let e = self.states.entry((id, TypeId::of::<T>())).or_insert_with(|| Box::new(T::default()));
        f(e.downcast_mut().expect("keyed by type"))
    }
    /// A copy of the value stored under `id`.
    pub fn state<T: Clone + Default + 'static>(&mut self, id: Id) -> T {
        self.with_state(id, |s: &mut T| s.clone())
    }
    pub fn set_state<T: 'static>(&mut self, id: Id, value: T) {
        self.states.insert((id, TypeId::of::<T>()), Box::new(value));
    }
    /// Say in each frame that the state `T` of `id` is in use. Some time after the last one, it
    /// is made smaller.
    pub(crate) fn uses_heavy<T: Trim>(&mut self, id: Id) {
        self.heavy.insert((id, TypeId::of::<T>()), Heavy { used: true, gone: 0.0, trim: |s| _ = s.downcast_mut::<T>().map(T::trim) });
    }
    fn trim_states(&mut self) {
        // Long enough for going back to a page to be free.
        const KEEP: f64 = 20.0;
        let (now, mut next, count) = (self.time, None::<f64>, self.heavy.len());
        self.heavy.retain(|k, h| {
            if std::mem::take(&mut h.used) {
                h.gone = f64::MAX;
                return true;
            }
            h.gone = h.gone.min(now);
            let left = h.gone + KEEP - now;
            if left > 0.0 {
                next = Some(next.map_or(left, |n| n.min(left)));
            } else if let Some(s) = self.states.get_mut(k) {
                (h.trim)(s.as_mut());
            }
            left > 0.0
        });
        if self.heavy.len() < count {
            self.text.forget_unused(3);
        }
        if let Some(s) = next {
            self.request_repaint_after(s as f32 + 0.01);
        }
    }

    // --- Input ---------------------------------------------------------------

    pub fn pointer(&self) -> Option<Vec2> {
        self.input.pointer
    }
    pub fn modifiers(&self) -> Modifiers {
        self.input.modifiers
    }
    /// The middle button was clicked on this widget, or on something inside of it.
    pub fn middle_clicked(&self, id: Id) -> bool {
        self.disabled == 0 && self.input.middle.contains(&id)
    }
    /// The widget has been held down for `secs` seconds without moving, with the pointer, a finger
    /// or the space bar. True once for each press.
    ///
    /// Letting go after that is no click, so nothing happens twice: `clicked` stays false. It can
    /// still be dragged with the mouse. Call it in every frame, not only while it is held.
    ///
    /// A finger that rests on something with a [`ContextMenu`](crate::widgets::ContextMenu) opens
    /// that after half a second. A long press that is shorter comes before it, and then the menu
    /// stays closed.
    ///
    /// ```no_run
    /// # use synex_ui::prelude::*;
    /// # fn demo(ui: &mut Ui, selecting: &mut bool) {
    /// let photo = ui.button("Photo");
    /// if ui.long_pressed(&photo, 0.5) {
    ///     *selecting = true;
    /// } else if photo.clicked() {
    ///     // show it
    /// }
    /// # }
    /// ```
    pub fn long_pressed(&mut self, r: &Response, secs: f32) -> bool {
        #[derive(Clone, Copy, Default)]
        struct Held {
            since: Option<f64>,
            at: Vec2,
            over: bool,
        }
        let id = r.id.with("long-press");
        if !r.pressed || self.echo {
            self.with_state(id, |h: &mut Held| h.since = None);
            return false;
        }
        // For the space bar it does not matter where the pointer goes.
        let at = self.input.pointer.filter(|_| self.is_pointer_down()).unwrap_or_default();
        let now = self.time;
        let mut h: Held = self.state(id);
        if h.since.is_none() || r.press_started {
            // A finger has been there for a moment before it counts as a press.
            let since = self.input.finger.as_ref().filter(|f| f.down).map_or(now, |f| f.began);
            h = Held { since: Some(since), at, over: false };
        }
        h.over |= r.dragged || at.distance(h.at) > 8.0;
        let left = secs.max(0.0) - h.since.map_or(0.0, |s| (now - s) as f32);
        let long = !h.over && left <= 0.0;
        if long {
            h.over = true;
            self.use_up_press();
        } else if !h.over && left.is_finite() {
            self.request_repaint_after(left + 0.001);
        }
        self.set_state(id, h);
        long
    }
    /// Something is being held or dragged with the pointer.
    pub fn is_pointer_down(&self) -> bool {
        self.input.active.is_some()
    }
    /// Wheel movement for a node with [`Sense::SCROLL`]: every one under
    /// the pointer sees it. Handle it after adding the children, so that inner areas
    /// come first, and use [`Ui::take_wheel`] to mark it as used. Disabled widgets get none.
    pub fn wheel(&self, id: Id) -> Vec2 {
        if self.disabled == 0 { self.wheel_over(id) } else { Vec2::ZERO }
    }
    /// The same for scroll areas, which also work while what is in them is disabled.
    pub(crate) fn wheel_over(&self, id: Id) -> Vec2 {
        let on = match &self.input.finger {
            Some(f) if !f.scrolls.is_empty() => &f.scrolls,
            _ => &self.input.wheel_on,
        };
        if on.contains(&id) { self.input.wheel } else { Vec2::ZERO }
    }
    /// Whether a finger scrolls this node: `Some(true)` while it is on the screen, `Some(false)`
    /// while the content glides on.
    pub(crate) fn finger_on(&self, id: Id) -> Option<bool> {
        self.input.finger.as_ref().filter(|f| f.scrolls.contains(&id)).map(|f| f.down)
    }
    /// [`Ui::wheel`] up and down for a widget that changes its value with it. A wheel that was
    /// already turning when the widget came under the pointer belongs to the page.
    pub(crate) fn wheel_at_rest(&self, id: Id) -> f32 {
        if self.input.wheel_from.contains(&id) { self.wheel(id).y } else { 0.0 }
    }
    /// Under the pointer last frame and not covered, also when it is disabled.
    pub(crate) fn is_under_pointer(&self, id: Id) -> bool {
        self.input.hover.contains(&id)
    }
    /// The right mouse button is held down.
    pub(crate) fn is_secondary_down(&self) -> bool {
        self.input.secondary_down
    }
    /// Whether a node is already a place for the keyboard focus in this frame.
    pub(crate) fn takes_focus(&self, id: Id) -> bool {
        self.senses.get(&id).is_some_and(|s| s.has(Sense::FOCUS))
    }
    /// Take part in scrolling by keys. Returns those meant for this area.
    pub(crate) fn scroll_keys(&mut self, area: Id) -> Vec<Key> {
        self.scrollers.push(area);
        self.scroll_keys.take_if(|k| k.0 == area).map_or(Vec::new(), |k| k.1)
    }
    /// Bring a node into view in all scroll areas around it.
    pub fn scroll_into_view(&mut self, id: Id) {
        self.reveal_next = Some(id);
        self.request_repaint();
    }
    /// Rectangle inside scroll area `area` that should become visible now.
    pub(crate) fn reveal_in(&self, area: Id) -> Option<Rect> {
        let id = self.reveal?;
        (id != area && self.last.chain(id, false).contains(&area)).then(|| self.rect_of(id)).flatten()
    }
    /// Whether some of what is to be brought into view can be seen already.
    pub(crate) fn reveals_seen(&self) -> bool {
        self.reveal.and_then(|i| self.screen_rect(i)).is_some_and(|r| !r.is_empty())
    }
    /// The container whose children are being added.
    pub(crate) fn current_node(&mut self) -> &mut Node {
        let i = self.stack.last().copied().unwrap_or(0);
        &mut self.nodes[i]
    }
    /// Use up part of the wheel movement, so outer scroll areas do not move as well.
    pub fn take_wheel(&mut self, x: bool, y: bool) {
        if x {
            self.input.wheel.x = 0.0;
        }
        if y {
            self.input.wheel.y = 0.0;
        }
    }
    /// Whether this key is held down right now, for example to speak for as long as it is. While
    /// another program has the keyboard, no key is. Nothing is used up: ask
    /// [`is_typing`](Ui::is_typing) as well when the key could also write something.
    pub fn is_key_down(&self, key: Key) -> bool {
        self.input.held.contains(&key)
    }
    /// Whether this key was pressed, using it up. Modifiers must match exactly.
    pub fn consume_key(&mut self, mods: Modifiers, key: Key) -> bool {
        let at = self
            .input
            .keys
            .iter()
            .position(|(e, m)| *m == mods && matches!(e, Event::Key { key: k, .. } if *k == key));
        at.map(|i| self.input.keys.remove(i)).is_some()
    }
    /// Whether a shortcut of the app was pressed, using it up: `ui.shortcut(Modifiers::NONE,
    /// Key::Space)` to play and pause, `ui.shortcut(Modifiers::COMMAND, Key::Char('s'))` to save.
    ///
    /// Ask at the start of the frame, before the widgets: then it also works while a button or
    /// a list has the keyboard. It stays out of the way when something else needs the key:
    ///
    /// - While the user types in a text field, only the F keys count, and characters, Space or
    ///   Enter together with Ctrl, Alt or Command. Copy, paste, undo, characters with Ctrl and Alt
    ///   together (AltGr), Escape, Tab, Backspace, Delete and the keys that move the caret always
    ///   belong to the field, with Ctrl as well.
    /// - While a dialog, a menu or the like is open, only shortcuts asked for inside it count.
    /// - A key that is held down counts once. Use [`consume_key`](Ui::consume_key) for something
    ///   that goes on and on.
    pub fn shortcut(&mut self, mods: Modifiers, key: Key) -> bool {
        let inside = |id: &Id| self.stack.iter().any(|i| self.nodes[*i].id == *id);
        let below = self.last.modal.is_some_and(|m| !inside(&m));
        // A dialog on its way out does nothing any more.
        let leaving = self.stack.iter().any(|i| self.nodes[*i].inert);
        // Escape first closes what is open and takes back what was begun.
        let escape = (mods, key) == (Modifiers::NONE, Key::Escape) && (!self.last.escape.is_empty() || !self.last.dismissable.iter().all(inside));
        if below || leaving || escape || !self.is_enabled() || (self.is_typing() && is_for_typing(mods, key)) {
            return false;
        }
        let (mut hit, mut typed) = (false, false);
        self.input.keys.retain(|(e, m)| match e {
            Event::Key { key: k, repeat, .. } => {
                typed = *k == key && *m == mods;
                hit |= typed && !repeat;
                !typed
            }
            // The character that the key types comes right after it.
            Event::Text(_) => !std::mem::take(&mut typed) || mods.command(),
            _ => true,
        });
        hit
    }
    /// Text is typed or at least read and copied here; see [`Ui::is_typing`].
    pub(crate) fn is_field(&mut self, id: Id) {
        self.fields.push(id);
    }
    /// This has a context menu: a right click or a finger that rests on something inside of it
    /// belongs to it.
    pub(crate) fn has_menu(&mut self, id: Id) {
        self.menus.push(id);
    }
    /// The same for a list: its rows have menus, the space around them has none.
    pub(crate) fn has_row_menu(&mut self, list: &Response) {
        if list.enabled {
            self.row_menus.push(list.id);
        }
    }
    pub(crate) fn is_menu_row(&mut self, row: Id, list: Id) {
        self.menu_rows.push((row, list));
    }
    /// The menu key or Shift+F10 was pressed and nobody has used it yet.
    pub(crate) fn menu_key_waits(&self) -> bool {
        self.input.keys.iter().any(|(e, m)| {
            matches!(e, Event::Key { key: Key::ContextMenu, .. } if *m == Modifiers::NONE) || matches!(e, Event::Key { key: Key::F(10), .. } if *m == Modifiers::SHIFT)
        })
    }
    /// The keyboard was used last to get to a widget, not the pointer, so the focus is shown.
    pub(crate) fn focus_shows(&self) -> bool {
        self.input.keyboard_mode
    }
    /// Whether a text field has the keyboard.
    pub fn is_typing(&self) -> bool {
        self.input.focus.is_some_and(|f| self.last.fields.contains(&f))
    }
    /// The modal surface on top in the last frame.
    pub(crate) fn modal_on_screen(&self) -> Option<Id> {
        self.last.modal
    }
    /// Whether a dialog, a menu or something else that keeps the rest out of reach is open, as
    /// of the last frame.
    pub fn is_modal_open(&self) -> bool {
        self.last.modal.is_some()
    }
    /// Go through keyboard and input-method events in order. Return `true` to use one up.
    pub fn consume_events(&mut self, mut f: impl FnMut(&Event, Modifiers) -> bool) {
        self.input.keys.retain(|(e, m)| !f(e, *m));
    }
    /// Give a widget the keyboard focus. It may also be one that is shown from the next frame on.
    pub fn focus(&mut self, id: Id) {
        if self.input.focus != Some(id) {
            if self.input.focus.is_none_or(|f| self.last.info.contains_key(&f)) {
                self.input.focus_before = self.input.focus;
            }
            self.input.focus = Some(id);
            self.input.focus_wait = 2;
            self.request_repaint();
        }
    }
    pub fn clear_focus(&mut self) {
        self.input.focus = None;
        self.input.tab_at = None;
    }
    /// What has the focus on the screen, and what is waiting to appear with it.
    pub(crate) fn focus_and_next(&self) -> (Option<Id>, Option<Id>) {
        match self.input.focus {
            Some(f) if !self.last.info.contains_key(&f) => (self.input.focus_before, Some(f)),
            f => (f, None),
        }
    }
    pub fn focused(&self) -> Option<Id> {
        self.input.focus
    }
    /// Everything inside a node that can have the keyboard focus, in Tab order, as of the
    /// last frame.
    pub fn focusable_in(&self, id: Id) -> Vec<Id> {
        self.last.focus_order.iter().copied().filter(|f| *f != id && self.last.chain(*f, true).contains(&id)).collect()
    }
    pub fn has_focus(&self, id: Id) -> bool {
        self.input.focus == Some(id)
    }
    /// Files dropped on the window in this frame.
    pub fn dropped_files(&self) -> &[PathBuf] {
        &self.input.dropped
    }
    /// Files are being dragged over the window.
    pub fn files_hovering(&self) -> bool {
        self.input.file_hover
    }
    pub fn set_cursor(&mut self, c: CursorIcon) {
        self.cursor = c;
    }
    /// Tell the input method where the caret is. Needed while text is being edited.
    pub fn set_ime_area(&mut self, caret: Rect) {
        self.ime = Some(caret);
        self.fields.extend(self.input.focus);
    }
    pub fn copy_text(&mut self, text: impl Into<String>) {
        let text = text.into();
        match &mut self.clipboard {
            Clipboard::Memory(m) => *m = text,
            Clipboard::System(c) => {
                if c.is_none() {
                    *c = arboard::Clipboard::new().ok();
                }
                if let Some(Err(e)) = c.as_mut().map(|c| c.set_text(text)) {
                    log::warn!("could not write the clipboard: {e}");
                }
            }
        }
    }
    pub fn clipboard_text(&mut self) -> Option<String> {
        match &mut self.clipboard {
            Clipboard::Memory(m) => (!m.is_empty()).then(|| m.clone()),
            Clipboard::System(c) => {
                if c.is_none() {
                    *c = arboard::Clipboard::new().ok();
                }
                c.as_mut()?.get_text().ok()
            }
        }
    }

    /// Run `f` with everything inside switched off and faded.
    pub fn disabled<R>(&mut self, disabled: bool, f: impl FnOnce(&mut Ui) -> R) -> R {
        self.disabled += disabled as u32;
        let r = f(self);
        self.disabled -= disabled as u32;
        r
    }
    pub fn is_enabled(&self) -> bool {
        self.disabled == 0
    }

    // --- Window and look -----------------------------------------------------

    /// Size of the window in logical pixels.
    pub fn window_size(&self) -> Vec2 {
        self.size
    }
    /// Pixels of the screen for every logical pixel. The [zoom](Ui::set_zoom) is part of it.
    pub fn scale_factor(&self) -> f32 {
        self.sf
    }
    /// Show everything in the window larger or smaller, like Ctrl and plus in a browser: 1 is as the
    /// system says, and it goes from 0.5 to 4. Text and glass are drawn anew and stay sharp. The
    /// window keeps its size, so there is less room in it at 1.5. Set it once, not in every frame.
    ///
    /// ```no_run
    /// # use synex_ui::prelude::*;
    /// # fn demo(ui: &mut Ui) {
    /// for (key, by) in [('=', 1.1), ('-', 1.0 / 1.1), ('0', 0.0)] {
    ///     if ui.shortcut(Modifiers::COMMAND, Key::Char(key)) {
    ///         ui.set_zoom(if by == 0.0 { 1.0 } else { ui.zoom() * by });
    ///     }
    /// }
    /// # }
    /// ```
    ///
    /// For a part of the window see [`Ui::with_theme`] and [`Theme::scaled`].
    pub fn set_zoom(&mut self, k: f32) {
        let k = if k.is_finite() { k.clamp(0.5, 4.0) } else { 1.0 };
        if k != self.zoom {
            self.zoom = k;
            self.request_repaint();
        }
    }
    /// See [`Ui::set_zoom`].
    pub fn zoom(&self) -> f32 {
        self.zoom
    }
    pub fn window_state(&self) -> WindowState {
        self.window
    }
    /// Mark a widget as part of the window, like the button that closes it: it stays within
    /// reach while a dialog is open.
    pub(crate) fn window_part(&mut self, id: Id) {
        self.chrome.push(id);
    }
    pub(crate) fn set_title_bar(&mut self, height: f32) {
        self.title_bar[0] = self.title_bar[0].max(height);
    }
    /// Height of a [`TitleBar`](crate::widgets::TitleBar) at the top of a frameless window,
    /// otherwise 0. What floats above everything stays below it.
    pub fn title_bar_height(&self) -> f32 {
        self.title_bar[0].max(self.title_bar[1])
    }
    pub fn window_command(&mut self, c: WindowCommand) {
        self.commands.push(c);
    }
    /// Keep the window above all others, or let them cover it again. Something that fills the
    /// whole screen and other windows of this kind may still be above it.
    ///
    /// ```
    /// # use synex_ui::prelude::*;
    /// # fn f(ui: &mut Ui) {
    /// let mut on = ui.is_always_on_top();
    /// if Switch::new("Keep on top").show(ui, &mut on).changed() {
    ///     ui.set_always_on_top(on);
    /// }
    /// # }
    /// ```
    pub fn set_always_on_top(&mut self, on: bool) {
        if self.on_top != on {
            self.on_top = on;
            // What was added before this may show it.
            self.request_repaint();
        }
    }
    /// Whether the window is to [stay above all others](Ui::set_always_on_top).
    pub fn is_always_on_top(&self) -> bool {
        self.on_top
    }

    /// Change what a hidden window gives back, see
    /// [`App::background_release`](crate::App::background_release).
    pub fn set_background_release(&mut self, r: BackgroundRelease) {
        self.release[0] = r;
    }
    /// The same for a minimised window, see
    /// [`App::minimized_release`](crate::App::minimized_release).
    pub fn set_minimized_release(&mut self, r: BackgroundRelease) {
        self.release[1] = r;
    }
    /// Give back all memory that can be filled again when it is needed: drawn letters, laid out
    /// text, pictures that are not in use, and what the graphics card has for them. Nothing on the
    /// screen changes, but the next frame takes a little longer, so do this once after something
    /// large was closed, and not all the time. A hidden or minimised window gives back everything,
    /// as with [`BackgroundRelease::Deep`].
    pub fn release_memory(&mut self) {
        self.release_next = true;
        self.request_repaint();
    }

    /// The user wants to close the window, with its close button or Alt+F4 for example. It
    /// closes after this frame, unless you call [`Ui::keep_open`].
    ///
    /// ```no_run
    /// # use synex_ui::prelude::*;
    /// # fn f(ui: &mut Ui, unsaved: bool, ask: &mut bool) {
    /// if unsaved && ui.close_requested() {
    ///     ui.keep_open();
    ///     // Show a dialog that closes the window with `WindowCommand::Close`.
    ///     *ask = true;
    /// }
    /// # }
    /// ```
    pub fn close_requested(&self) -> bool {
        self.closing
    }
    /// The next frame will be told that the user wants to close the window.
    pub(crate) fn close_pending(&self) -> bool {
        self.close_next
    }
    /// Do not close the window now, although [the user asked for it](Ui::close_requested).
    pub fn keep_open(&mut self) {
        self.closing = false;
    }
    /// Do what the close button of the window does. [`WindowCommand::Close`] closes the window
    /// without asking.
    pub fn request_close(&mut self) {
        self.close_next = true;
        self.request_repaint();
    }

    pub fn theme(&self) -> Rc<Theme> {
        self.theme.clone()
    }
    pub fn scheme(&self) -> Scheme {
        self.scheme
    }
    /// Whether the window is dark now, by its [`scheme`](Self::scheme) or, with
    /// [`Scheme::Auto`], by the wallpaper. This is what a button that switches between light and
    /// dark has to ask. `ui.theme().is_dark()` gives another answer in a title bar and in
    /// [`on_wallpaper`](Self::on_wallpaper), where the theme goes by the picture behind it.
    ///
    /// ```
    /// # use synex_ui::prelude::*;
    /// # fn f(ui: &mut Ui) {
    /// let dark = ui.is_dark();
    /// if ui.button(if dark { "Light" } else { "Dark" }).clicked() {
    ///     ui.set_scheme(if dark { Scheme::Light } else { Scheme::Dark });
    /// }
    /// # }
    /// ```
    pub fn is_dark(&self) -> bool {
        self.dark_now
    }
    /// What the program can set at any time and the next frame is made of. Numbers by their bits:
    /// one that is none is not equal to itself.
    fn look(&self) -> (Scheme, Option<[u32; 4]>, u32, Quality) {
        (self.scheme, self.accent.map(|c| c.to_array().map(f32::to_bits)), self.glass_density.to_bits(), self.quality)
    }
    pub fn set_scheme(&mut self, s: Scheme) {
        self.scheme = s;
    }
    /// The accent colour, or `None` to take it from the wallpaper.
    pub fn set_accent(&mut self, c: Option<Color>) {
        self.accent = c;
    }
    /// The accent colour in use, or `None` while it is taken from the wallpaper.
    pub fn accent(&self) -> Option<Color> {
        self.accent
    }
    /// How milky all glass is: 0 is nearly clear, 0.5 as designed, 1 nearly solid.
    pub fn set_glass_density(&mut self, d: f32) {
        self.glass_density = if d.is_finite() { d.clamp(0.0, 1.0) } else { 0.5 };
    }
    pub fn glass_density(&self) -> f32 {
        self.glass_density
    }
    /// Change the theme after it was computed: radii, fonts, glass, anything. There is one such
    /// change: the next call takes the place of this one.
    pub fn customize_theme(&mut self, f: impl Fn(&mut Theme) + 'static) {
        self.theme_hook = Some(Rc::new(f));
    }
    /// What all surfaces are made of: glass of several kinds, plain colours or gradients.
    ///
    /// ```no_run
    /// # use synex_ui::prelude::*;
    /// # fn demo(ui: &mut Ui) {
    /// ui.set_material(Material::FROSTED);
    /// ui.set_material(Material::tinted(Color::hex(0x7C3AED)));
    /// ui.set_material(Color::hex(0x15171C));
    /// ui.set_material(Fill::vertical(Color::hex(0x1E293B), Color::hex(0x0F172A)));
    /// # }
    /// ```
    ///
    /// Black, white and strongly coloured ones also decide between light and dark text.
    pub fn set_material(&mut self, m: impl Into<Material>) {
        let m = m.into();
        if self.in_material > 0 {
            // It is meant for the whole program, not for the widget this is called from.
            self.wanted = Some(m);
            return;
        }
        if m == self.material {
            return;
        }
        let id = Id::new("synex-theme");
        let before = std::mem::replace(&mut self.material, m);
        if self.last.info.is_empty() {
            // Nothing was shown so far, so there is nothing to fade from.
            let dark = m.dark().unwrap_or(self.dark_by_itself);
            self.dark_now = dark;
            self.anim.set(id, dark as u8 as f32);
            self.theme = self.mixed_theme(dark as u8 as f32);
        } else if !self.anim.reduced {
            let change = match self.changing {
                // On the way back it goes on from where it is.
                Some(c) if c.from == m && c.over.is_none() => Change { from: before, over: None, way: 1.0 - c.way },
                // On another way it begins with what is on the screen now.
                Some(c) => Change { from: c.over.filter(|o| o.1 > 0.5).map_or(c.from, |o| o.0), over: Some((before, c.way)), way: 0.0 },
                None => Change { from: before, over: None, way: 0.0 },
            };
            self.anim.set(id.with("material"), change.way);
            self.changing = Some(change);
        }
        self.request_repaint();
    }
    /// The material in use here.
    pub fn material(&self) -> Material {
        self.material
    }
    /// Build part of the interface from another material. Menus, dialogs and other things that
    /// are opened in there are made of it as well. For a single widget use
    /// [`Styled::material`](crate::style::Styled::material).
    pub fn with_material<R>(&mut self, m: impl Into<Material>, f: impl FnOnce(&mut Ui) -> R) -> R {
        let m = m.into();
        if m == self.material {
            return f(self);
        }
        let behind = self.theme.surface.filter(|_| self.on_glass());
        let dark = match (m.dark_on(behind), self.material.dark()) {
            (Some(d), _) => d as u8 as f32,
            // Outside the text is not what it would be by itself, but what lies on a surface of
            // the other material has that behind it, and not the wallpaper.
            (None, Some(_)) if !self.on_glass() => self.dark_by_itself as u8 as f32,
            (None, Some(_)) => self.theme.dark,
            (None, None) => self.theme.dark,
        };
        let before = (std::mem::replace(&mut self.material, m), self.changing.take());
        let t = self.mixed_theme(dark);
        self.in_material += 1;
        let out = self.themed(t, f);
        self.in_material = self.in_material.saturating_sub(1);
        (self.material, self.changing) = before;
        if self.in_material == 0
            && let Some(m) = self.wanted.take()
        {
            self.set_material(m);
        }
        out
    }
    /// Build part of the interface with a changed theme: other colours, corners, fonts or sizes.
    ///
    /// ```no_run
    /// # use synex_ui::prelude::*;
    /// # fn demo(ui: &mut Ui) {
    /// // A dense toolbar with square buttons.
    /// ui.with_theme(|t| *t = t.clone().scaled(0.85), |ui| ui.row(|ui| ui.button("Cut")));
    /// # }
    /// ```
    ///
    /// Put it around a list rather than around each of its rows: every use makes a theme.
    pub fn with_theme<R>(&mut self, change: impl Fn(&mut Theme) + 'static, f: impl FnOnce(&mut Ui) -> R) -> R {
        let mut t = (*self.theme).clone();
        change(&mut t);
        self.theme_scopes.push(Rc::new(change));
        let out = self.themed(Rc::new(t.checked()), f);
        self.theme_scopes.pop();
        out
    }
    /// Build part of the interface in another accent colour.
    pub fn with_accent<R>(&mut self, c: Color, f: impl FnOnce(&mut Ui) -> R) -> R {
        let before = (self.mix.0, self.own_accent);
        (self.mix.0, self.own_accent) = (c, Some(self.theme_scopes.len()));
        let t = self.mixed_theme(self.theme.dark);
        let out = self.themed(t, f);
        (self.mix.0, self.own_accent) = before;
        out
    }
    pub fn quality(&self) -> Quality {
        self.quality
    }
    pub fn set_quality(&mut self, q: Quality) {
        self.quality = q;
    }

    /// Change the wallpaper with a wave spreading from the pointer.
    pub fn set_background(&mut self, bg: Background) {
        self.set_background_with(bg, Transition::Ripple);
    }
    pub fn set_background_with(&mut self, bg: Background, t: Transition) {
        let p = self.input.pointer.unwrap_or(self.size * 0.5);
        let wake = self.wake.clone();
        if self.wall.set(bg, t, p, move || wake()) {
            self.request_repaint();
        }
    }
    pub fn background(&self) -> &Background {
        self.wall.background()
    }
    /// Where the animated picture or video in the background is. `None` for everything else.
    pub fn background_playback(&self) -> Option<Playback> {
        self.wall.playback()
    }
    /// Go to a place in the animated picture or video in the background, in seconds from its
    /// beginning. It also works while it stands still.
    pub fn seek_background(&mut self, secs: f32) {
        if self.wall.seek(secs) {
            self.request_repaint();
        }
    }
    pub fn background_loading(&self) -> bool {
        self.wall.is_loading()
    }
    /// Why the last wallpaper could not be loaded, or why it stopped later: a file that is gone,
    /// or a [`FrameSource`](crate::background::FrameSource) that panicked. The last picture stays
    /// then, and [`seek_background`](Self::seek_background) tries a file again.
    pub fn background_error(&self) -> Option<&str> {
        self.wall.error.as_deref()
    }
    /// The colour that stands out in the wallpaper.
    pub fn background_accent(&self) -> Option<Color> {
        self.wall.analysis().accent
    }
    /// Average brightness of the wallpaper below a rectangle, 0..=1.
    pub fn background_luminance(&self, r: Rect) -> f32 {
        let s = self.size;
        self.wall.analysis().under(rect(r.x / s.x, r.y / s.y, r.w / s.x, r.h / s.y))
    }

    /// For what stands right on the wallpaper, without glass in between. Inside the closure the
    /// theme is light or dark by the wallpaper behind `area` (window coordinates, for example
    /// last frame's [`Response::rect`]), so that text can be read whatever the rest looks like.
    pub fn on_wallpaper<R>(&mut self, area: Rect, f: impl FnOnce(&mut Ui) -> R) -> R {
        let id = self.make_id("on-wallpaper");
        if area.is_empty() {
            return f(self);
        }
        let light = self.background_luminance(area);
        // Some distance between the two limits, as for the whole window.
        let dark = light < if self.state::<Option<bool>>(id).unwrap_or(self.dark_now) { 0.27 } else { 0.21 };
        self.set_state(id, Some(dark));
        let k = self.animate_bool(id.with("dark"), dark, Spring::new(0.4, 1.0)).clamp(0.0, 1.0);
        let theme = self.mixed_theme(k);
        self.themed(theme, f)
    }

    /// Lay out text now, for example to size a widget by it.
    pub fn layout_text(&mut self, spec: &TextSpec, max_width: Option<f32>) -> Rc<TextLayout> {
        self.text.layout(spec, max_width)
    }
    pub fn text_system(&mut self) -> &mut TextSystem {
        &mut self.text
    }
}
