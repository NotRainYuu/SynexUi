//! What floats on the desktop, above the windows of other programs: a button that is always
//! within reach, a capsule that says that something is being recorded, a small player.
//!
//! ```no_run
//! # use synex_ui::prelude::*;
//! # fn demo(ui: &mut Ui, recording: bool) {
//! // Call it in every frame. The area inside is the whole screen without the taskbar.
//! ui.on_desktop("status", |ui| {
//!     let id = Id::new("status");
//!     if let Some(shown) = ui.presence(id, recording, Spring::SNAPPY) {
//!         let style = Style::row().padding((16.0, 10.0));
//!         let node = Node::new(id, style).overlay(Placement::At(vec2(24.0, 24.0))).opacity(shown);
//!         let glass = ui.theme().glass_overlay;
//!         ui.add(node.glass(glass, 16.0, GlassState::default()), |ui| ui.label("Recording"));
//!     }
//! });
//! # }
//! ```
//!
//! Everything that floats inside the window can float here as well.

use crate::geom::{Rect, Vec2, rect, vec2};
use crate::id::Id;
use crate::input::{CursorIcon, Event};
use crate::render::{Gpu, Renderer, View, bounds, looks_through};
use crate::text::TextSystem;
use crate::ui::{FrameInput, Ui, WindowState};
use std::hash::Hash;
use std::rc::Rc;

#[cfg(windows)]
mod windows;
#[cfg(windows)]
pub(crate) use windows::Host;

/// Nothing floats on the desktop here.
#[cfg(not(windows))]
pub(crate) struct Host;
#[cfg(not(windows))]
impl Host {
    pub fn new(_: &mut Desktop, _: isize, _: std::sync::Arc<dyn Fn() + Send + Sync>) -> Host {
        Host
    }
    pub fn collect(&mut self, _: &mut Desktop) {}
    pub fn shown(&self) -> bool {
        false
    }
    pub fn update(&mut self, _: &mut Ui, _: Option<(&Gpu, &mut Renderer)>, _: std::time::Instant) {}
    pub fn between(&mut self, _: &mut Ui, _: Option<(&Gpu, &mut Renderer)>, _: std::time::Instant) -> Option<std::time::Instant> {
        None
    }
    pub fn next(&self) -> Option<std::time::Instant> {
        None
    }
    pub fn forget(&mut self) {}
}

/// Which screen a [`DesktopLayer`] appears on. It is asked again whenever the layer comes back
/// after nothing was to be seen on it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DesktopScreen {
    /// The one with the window of the program.
    #[default]
    App,
    /// The one with the pointer, where the user is working now.
    Pointer,
    /// The main one.
    Main,
}

/// A see-through layer over the whole screen, above the windows of all programs.
///
/// Inside, [`Ui::window_size`] is the size of the screen without the taskbar, and everything that
/// floats works as in the window: panels that are carried around, menus, tooltips, sheets.
/// Whatever the user does beside of it reaches the programs below. The window of the program may be
/// hidden or minimised meanwhile, and nothing is taken from the desktop while the layer is empty.
///
/// The system gets a window that is just as large as what is on the layer. So give things that are
/// far apart, like a button at the bottom and a panel at the top, layers of their own.
///
/// On systems other than Windows the content floats inside the window of the program instead.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DesktopLayer {
    pub(crate) id: Id,
    live: bool,
    click_through: bool,
    on_top: bool,
    screen: DesktopScreen,
}

impl DesktopLayer {
    /// Layers are told apart by their keys.
    pub fn new(key: impl Hash) -> Self {
        DesktopLayer { id: Id::new("synex-desktop").with(key), live: false, click_through: false, on_top: true, screen: DesktopScreen::App }
    }
    /// Let glass blur and bend what is on the desktop behind it, also while that moves. Without this it
    /// is of [`Material::CLEAN`](crate::material::Material::CLEAN), which costs next to nothing; plain colours stay what they are.
    ///
    /// For this the program looks at that part of the screen all the time. The pictures stay on
    /// the graphics card and in memory and go nowhere else. The layer itself is then missing from
    /// screenshots and recordings of the screen, or it would see itself. Needs Windows 10
    /// version 2004; before that it is as if this were off.
    pub fn live_glass(mut self, on: bool) -> Self {
        self.live = on;
        self
    }
    /// Let the pointer pass through everything, for something that is only looked at.
    pub fn click_through(mut self, on: bool) -> Self {
        self.click_through = on;
        self
    }
    /// Whether it stays above the windows of other programs. On unless set.
    pub fn always_on_top(mut self, on: bool) -> Self {
        self.on_top = on;
        self
    }
    pub fn screen(mut self, s: DesktopScreen) -> Self {
        self.screen = s;
        self
    }

    /// Build what is on it. Call it in every frame, also while nothing is there, so that
    /// things can fade out.
    pub fn show<R>(mut self, ui: &mut Ui, f: impl FnOnce(&mut Ui) -> R) -> R {
        let Some(find) = ui.desktop.finder.clone() else {
            return ui.push_id(self.id, f);
        };
        let key = self.id;
        // In a loop the scope tells them apart, and otherwise their order.
        self.id = ui.in_scope(self.id);
        while ui.desktop.layers.iter().any(|l| l.used && l.spec.id == self.id) {
            self.id = self.id.with("again");
        }
        let at = ui.desktop.layers.iter().position(|l| l.spec.id == self.id);
        // Taken out, because the content may use the interface around it.
        let mut l = match at {
            Some(i) => ui.desktop.layers.remove(i),
            None => LayerState::new(self, find(self.screen, None), ui.new_layer(self.id)),
        };
        let before = std::mem::replace(&mut l.spec, self);
        l.screen = find(self.screen, Some(l.screen.id).filter(|_| l.shown && before.screen == self.screen));
        l.screen.sf *= ui.zoom();
        (l.used, l.key) = (true, key);
        let (dt, elapsed) = ui.steps();
        let input = FrameInput {
            size: l.screen.size(),
            sf: l.screen.sf,
            // What begins after a pause begins at its beginning.
            dt: if l.moving { dt.min(0.05) } else { dt.min(1.0 / 60.0) },
            elapsed,
            events: std::mem::take(&mut l.events),
            window: WindowState { focused: l.active, ..ui.window_state() },
            // Somebody sees this, whatever is with the window.
            away: false,
        };
        l.ui.unseeing = !self.live || ui.desktop.blind;
        let (result, out) = ui.layer_frame(&mut l.ui, input, f);
        l.moving = out.repaint == Some(0.0) && !out.calm;
        (l.cursor, l.caret) = (out.cursor, out.ime);
        // Escape and the arrow keys belong to what is open, and to what is typed into.
        l.keys = l.ui.is_typing() || l.ui.is_modal_open() || l.ui.top_dismissable().is_some();
        let glows = l.glow(dt);
        l.fit();
        let d = &mut ui.desktop;
        let again = if glows { Some(0.0) } else { out.repaint };
        d.repaint = [d.repaint, again].into_iter().flatten().min_by(f32::total_cmp);
        d.tidy = d.tidy.or(out.tidy);
        d.layers.insert(at.unwrap_or(d.layers.len()).min(d.layers.len()), l);
        result
    }
}

impl Ui {
    /// Let something float on the desktop, above the windows of all programs. This is short for a
    /// [`DesktopLayer`] without changes.
    pub fn on_desktop<R>(&mut self, key: impl Hash, f: impl FnOnce(&mut Ui) -> R) -> R {
        DesktopLayer::new(key).show(self, f)
    }
    /// Whether a [`DesktopLayer`] really floats above other programs here. Otherwise it is part of
    /// the window.
    pub fn has_desktop(&self) -> bool {
        self.desktop.finder.is_some()
    }
}

/// A screen of the computer, in its own pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Screen {
    /// The name the system has for it.
    pub id: isize,
    /// Left, top, width and height without the taskbar, ...
    pub area: [i32; 4],
    /// ... and with it.
    pub all: [i32; 4],
    pub sf: f32,
}

impl Screen {
    fn size(&self) -> Vec2 {
        vec2(self.area[2] as f32, self.area[3] as f32) / self.sf
    }
    /// From pixels of the desktop to the coordinates of a layer.
    #[cfg_attr(not(windows), allow(dead_code))]
    pub fn point(&self, x: i32, y: i32) -> Vec2 {
        vec2((x - self.area[0]) as f32, (y - self.area[1]) as f32) / self.sf
    }
}

type Finder = Rc<dyn Fn(DesktopScreen, Option<isize>) -> Screen>;

/// All layers of a program.
#[derive(Default)]
pub(crate) struct Desktop {
    /// Finds a screen, or asks again about one. `None` where layers cannot float on the desktop.
    pub finder: Option<Finder>,
    /// The system does not let layers see what is behind them.
    pub blind: bool,
    pub layers: Vec<LayerState>,
    /// Seconds until one of them wants the next frame.
    pub repaint: Option<f32>,
    /// Seconds until a frame that is only there to give back memory.
    pub tidy: Option<f32>,
}

impl Desktop {
    pub fn begin(&mut self) {
        (self.repaint, self.tidy) = (None, None);
        self.layers.iter_mut().for_each(|l| l.used = false);
    }
    /// Those nobody asked for in this frame are gone.
    pub fn end(&mut self) {
        self.layers.retain(|l| l.used);
    }
    /// Something can be seen on the desktop.
    pub fn shown(&self) -> bool {
        self.layers.iter().any(|l| l.shown)
    }
}

pub(crate) struct LayerState {
    pub spec: DesktopLayer,
    /// The id without the scope it was made in.
    pub key: Id,
    pub ui: Box<Ui>,
    pub screen: Screen,
    /// It was asked for in this frame.
    used: bool,
    pub events: Vec<Event>,
    /// It has the keyboard.
    pub active: bool,
    pub moving: bool,
    pub cursor: CursorIcon,
    /// Where the text cursor is, while somebody types something that an input method may help with.
    pub caret: Option<Rect>,
    /// Somebody types, or something is open that listens to the keyboard.
    pub keys: bool,
    /// There is something on it.
    pub shown: bool,
    /// What there is, and the window for it: left, top, width and height in pixels from the
    /// corner of the area. The window is a little larger, so that it seldom changes.
    inked: [i32; 4],
    pub canvas: [i32; 4],
    /// The light around the pointer.
    pointer: Vec2,
    pointer_on: f32,
}

/// Windows grow in steps of so many pixels.
const STEP: i32 = 32;

impl LayerState {
    fn new(spec: DesktopLayer, screen: Screen, ui: Ui) -> Self {
        LayerState {
            key: spec.id,
            spec,
            ui: Box::new(ui),
            screen,
            used: true,
            events: Vec::new(),
            active: false,
            moving: false,
            cursor: CursorIcon::Default,
            caret: None,
            keys: false,
            shown: false,
            inked: [0; 4],
            canvas: [0; 4],
            pointer: Vec2::ZERO,
            pointer_on: 0.0,
        }
    }
    #[cfg_attr(not(windows), allow(dead_code))]
    pub fn id(&self) -> Id {
        self.spec.id
    }
    #[cfg_attr(not(windows), allow(dead_code))]
    pub fn on_top(&self) -> bool {
        self.spec.on_top
    }
    #[cfg_attr(not(windows), allow(dead_code))]
    pub fn click_through(&self) -> bool {
        self.spec.click_through
    }
    /// Glass on it wants to see what is behind.
    pub fn sees(&self) -> bool {
        self.spec.live && self.shown && looks_through(&self.ui.list)
    }

    /// The light on the glass follows the pointer and fades with it. Returns whether it still moves.
    fn glow(&mut self, dt: f32) -> bool {
        if let Some(p) = self.ui.pointer() {
            self.pointer = p;
        }
        let on = if self.ui.pointer().is_some() && !self.spec.click_through { 1.0 } else { 0.0 };
        self.pointer_on += (on - self.pointer_on) * (1.0 - (-dt * 10.0).exp());
        let moves = (on - self.pointer_on).abs() > 0.004;
        if !moves {
            self.pointer_on = on;
        }
        moves
    }

    /// Find out how large the window has to be, and move the drawing into it.
    fn fit(&mut self) {
        let [x, y, ..] = self.screen.area;
        let [ax, ay, aw, ah] = self.screen.all;
        let room = [(ax - x) as f32, (ay - y) as f32, (ax - x + aw) as f32, (ay - y + ah) as f32];
        let ink = bounds(&self.ui.list).map(|b| [b[0].max(room[0]).floor(), b[1].max(room[1]).floor(), b[2].min(room[2]).ceil(), b[3].min(room[3]).ceil()].map(|v| v as i32));
        let Some([l, t, r, b]) = ink.filter(|b| b[0] < b[2] && b[1] < b[3]) else {
            self.shown = false;
            return;
        };
        let ink = [l, t, r - l, b - t];
        let (old, c) = (self.inked, self.canvas);
        let holds = c[0] <= l && c[1] <= t && c[0] + c[2] >= r && c[1] + c[3] >= b;
        let size = |v: i32| (v / STEP + 2) * STEP;
        if self.shown && ink[2..] == old[2..] {
            // It is only somewhere else: then its window moves, and nothing is drawn again.
            self.canvas = [c[0] + l - old[0], c[1] + t - old[1], c[2], c[3]];
        } else if !self.shown || !holds || c[2] > size(ink[2]) * 2 || c[3] > size(ink[3]) * 2 {
            let (w, h) = (size(ink[2]), size(ink[3]));
            self.canvas = [l - (w - ink[2]) / 2, t - (h - ink[3]) / 2, w, h];
        }
        (self.inked, self.shown) = (ink, true);
        self.ui.list.shift(-self.canvas[0] as f32, -self.canvas[1] as f32);
    }

    /// What catches clicks, in pixels from the corner of the window. The shadow does not.
    pub fn solid(&self) -> Vec<Rect> {
        let (sf, at) = (self.screen.sf, vec2(self.canvas[0] as f32, self.canvas[1] as f32));
        let touched = self.ui.touchable().into_iter().map(|r| rect(r.x * sf - at.x, r.y * sf - at.y, r.w * sf, r.h * sf));
        touched.chain(self.ui.list.solid()).collect()
    }

    /// Draw it. `behind` is what the screen shows there, if that is known and has changed, and `read`
    /// gets the picture if it is a new one: see [`Renderer::render_over`].
    pub fn draw(&self, gpu: &Gpu, renderer: &mut Renderer, view: &mut View, text: &mut TextSystem, behind: Option<&[u8]>, read: &mut dyn FnMut(&[u8])) {
        let [x, y, w, h] = self.canvas;
        let size = (w as u32, h as u32);
        let pointer = self.pointer - vec2(x as f32, y as f32) / self.screen.sf;
        let globals = crate::app::globals(&self.ui, size, pointer, self.pointer_on);
        renderer.render_over(gpu, view, &globals, &self.ui.list, text, behind, size, read);
    }
}
