//! Run an interface without a window: click it, type into it, and take pictures.
//!
//! ```no_run
//! use synex_ui::{prelude::*, testing::Harness};
//!
//! let mut count = 0;
//! let mut t = Harness::new(400.0, 300.0);
//! let mut ui = |ui: &mut Ui| {
//!     if ui.button("Add").clicked() {
//!         count += 1;
//!     }
//! };
//! t.settle(&mut ui);
//! t.click("Add", &mut ui);
//! t.save_png("add.png");
//! drop(ui);
//! assert_eq!(count, 1);
//! ```

use crate::background::{Background, Transition};
use crate::file_dialog::FileDialog;
use crate::desktop::{DesktopLayer, LayerState, Screen};
use crate::geom::{Rect, Vec2, rect, vec2};
use crate::id::Id;
use crate::image_data::Image;
use crate::input::{CursorIcon, Event, Key, Modifiers, PointerButton};
use crate::render::{Gpu, Renderer, View};
use crate::ui::{FrameInput, Semantics, Ui, WindowCommand, WindowState};
use crate::widgets::{TrayEntry, TrayEvent};
use std::collections::HashMap;
use std::hash::Hash;
use std::path::Path;
use std::rc::Rc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};

const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

/// An interface without a window. Time only passes when you step it.
pub struct Harness {
    pub ui: Ui,
    size: Vec2,
    sf: f32,
    events: Vec<Event>,
    pointer: Vec2,
    pointer_on: bool,
    graphics: Option<(Gpu, Renderer)>,
    target: Option<wgpu::Texture>,
    /// Pretend state of the window. It has the frame of the system at first; set
    /// `window.frameless` when the app is [frameless](crate::App::frameless), so that its
    /// [title bar](crate::widgets::TitleBar) shows the title and the buttons.
    pub window: WindowState,
    /// Everything the interface asked the window to do.
    pub commands: Vec<WindowCommand>,
    pub cursor: CursorIcon,
    /// Caret position reported to the input method in the last frame.
    pub ime: Option<Rect>,
    /// Whether the last frame asked for another one right away. The time that a toast has left
    /// does not count.
    pub animating: bool,
    /// Pictures wait until an opening is ready, so that they are the same every time.
    pub(crate) wait: bool,
    /// Only for motion that never stops, see `Ui::request_repaint_endless`.
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) calm: bool,
    /// When the next frame would come if nobody saw the window.
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) unseen: Option<f32>,
    /// The next picture is drawn from nothing, see `Ui::release_memory`.
    release: bool,
    wakes: Arc<AtomicUsize>,
    /// How many there were when the last frame began.
    awake: usize,
    /// When the last frame wants the next one, in seconds, and how much of that is over.
    next: Option<f32>,
    /// The same for one that is only there to give back memory.
    tidy: Option<f32>,
    passed: f32,
    tray: Option<crate::widgets::TraySpec>,
    /// Messages of the system that the interface sent: title and text.
    pub notifications: Vec<(String, String)>,
    notes: Vec<crate::widgets::Notification>,
    /// What the graphics card has for each layer on the desktop.
    views: HashMap<Id, View>,
}

/// One graphics device for the whole process. Creating and dropping many of them is slow,
/// and NVIDIA's Vulkan driver crashes when it is unloaded and loaded again too often.
pub(crate) fn shared_gpu() -> Gpu {
    static GPU: OnceLock<Gpu> = OnceLock::new();
    GPU.get_or_init(|| {
        let _one = crate::render::one_driver();
        let mut desc = wgpu::InstanceDescriptor::new_without_display_handle();
        desc.backends = wgpu::Backends::from_env().unwrap_or(wgpu::Backends::PRIMARY);
        let instance = wgpu::Instance::new(desc);
        Gpu::new(&instance, None, wgpu::PowerPreference::HighPerformance).expect("a graphics adapter")
    })
    .clone()
}

/// Tests run on several threads but share one graphics device. What one of them hands over must
/// not be sent off with the work of another, half way through its picture.
pub(crate) fn turn() -> MutexGuard<'static, ()> {
    static TURN: Mutex<()> = Mutex::new(());
    TURN.lock().unwrap_or_else(|e| e.into_inner())
}

type Build<'a> = &'a mut dyn FnMut(&mut Ui);

impl Harness {
    /// Size in logical pixels, one physical pixel each.
    pub fn new(w: f32, h: f32) -> Self {
        Harness::with_scale(w, h, 1.0)
    }
    pub fn with_scale(w: f32, h: f32, scale: f32) -> Self {
        let wakes = Arc::new(AtomicUsize::new(0));
        let count = wakes.clone();
        let wake = move || {
            count.fetch_add(1, Ordering::Relaxed);
        };
        let mut ui = Ui::new(crate::text::TextSystem::new(), false, Arc::new(wake));
        ui.set_background_with(Background::default().speed(0.0), Transition::None);
        ui.wall.wait = true;
        ui.tray.available = true;
        crate::file_dialog::script(&mut ui);
        Harness {
            ui,
            size: vec2(w, h),
            sf: scale,
            events: Vec::new(),
            pointer: Vec2::ZERO,
            pointer_on: false,
            graphics: None,
            target: None,
            window: WindowState { focused: true, ..Default::default() },
            commands: Vec::new(),
            cursor: CursorIcon::Default,
            ime: None,
            animating: false,
            wait: true,
            calm: false,
            unseen: None,
            release: false,
            wakes,
            awake: 0,
            tidy: None,
            next: Some(0.0),
            passed: 0.0,
            tray: None,
            notifications: Vec::new(),
            notes: Vec::new(),
            views: HashMap::new(),
        }
    }
    /// How often other threads asked for a new frame, through [`Ui::waker`] or in the library itself.
    pub fn wakes(&self) -> usize {
        self.wakes.load(Ordering::Relaxed)
    }
    /// Set the wallpaper at once, waiting for pictures to load.
    pub fn background(&mut self, b: Background) {
        self.ui.set_background_with(b, Transition::None);
        self.ui.wall.finish_loading();
    }
    pub fn resize(&mut self, w: f32, h: f32) {
        self.size = vec2(w, h);
    }

    /// Run one frame that lasts `dt` seconds.
    pub fn step(&mut self, dt: f32, build: Build) {
        let elapsed = dt + std::mem::take(&mut self.passed);
        self.frame(dt, elapsed, build);
    }
    fn frame(&mut self, dt: f32, elapsed: f32, build: Build) {
        self.awake = self.wakes();
        let zoom = self.ui.zoom();
        let input = FrameInput {
            size: self.size * (1.0 / zoom),
            sf: self.sf * zoom,
            dt,
            elapsed,
            events: std::mem::take(&mut self.events),
            window: self.window,
            away: self.window.hidden,
        };
        let out = self.ui.frame(input, build);
        for c in &out.commands {
            match c {
                WindowCommand::Hide => self.window.hidden = true,
                WindowCommand::Show => self.window.hidden = false,
                _ => {}
            }
        }
        self.commands.extend(out.commands);
        self.tray = out.tray;
        self.notifications.extend(out.notes.iter().map(|n| (n.title.to_string(), n.body.to_string())));
        self.notes.extend(out.notes);
        self.cursor = out.cursor;
        self.ime = out.ime;
        self.animating = out.repaint == Some(0.0) && !out.only_clocks || self.ui.desktop.layers.iter().any(|l| l.moving);
        (self.calm, self.unseen) = (out.calm, out.unseen);
        self.release |= out.release;
        // At once means with the next picture of the screen. Motion that never ends waits until
        // somebody can see it.
        let wanted = if self.window.hidden { out.unseen } else { out.repaint };
        let soon = wanted.map(|s| if s == 0.0 { out.with_film.unwrap_or(1.0 / 60.0) } else { s });
        self.next = [soon, out.film].into_iter().flatten().reduce(f32::min);
        self.tidy = out.tidy.filter(|_| !self.window.hidden);
    }
    /// Let `secs` seconds pass as in a window that nobody touches: there is only a frame when
    /// something moves, when a timer runs out, or when another thread asks for one. Returns how
    /// many there were, which is none for an interface that rests.
    ///
    /// ```no_run
    /// # use synex_ui::{prelude::*, testing::Harness};
    /// let mut t = Harness::new(400.0, 300.0);
    /// let mut ui = |ui: &mut Ui| ui.label("Nothing moves here");
    /// t.settle(&mut ui);
    /// assert_eq!(t.idle(60.0, &mut ui), 0);
    /// ```
    pub fn idle(&mut self, secs: f32, build: Build) -> usize {
        let (mut left, mut frames) = (secs, 0);
        let wait = std::mem::replace(&mut self.ui.wall.wait, false);
        loop {
            // The time of a test runs faster than any thread could decode a film.
            self.ui.wall.catch_up();
            let mut next = if self.is_awake() { 0.0 } else { self.next.unwrap_or(f32::INFINITY) - self.passed };
            // The one that only gives back memory does not count.
            let tidy = self.tidy.map_or(f32::INFINITY, |s| s - self.passed);
            let counts = next <= tidy;
            next = next.min(tidy);
            if next > left {
                self.passed += left;
                break;
            }
            let elapsed = self.passed + next.max(0.0);
            (left, self.passed, frames) = (left - next.max(0.0), 0.0, frames + counts as usize);
            // After a pause, motion that starts now starts at its beginning.
            let most = if self.animating { 0.05 } else { 1.0 / 60.0 };
            self.frame(elapsed.min(most), elapsed, build);
        }
        self.ui.wall.wait = wait;
        frames
    }
    /// Whether another thread has asked for a frame, or does so soon.
    fn is_awake(&self) -> bool {
        let start = std::time::Instant::now();
        while self.wakes() == self.awake {
            if !self.ui.wall.is_waiting() || start.elapsed().as_secs() >= 5 {
                return false;
            }
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        true
    }
    /// Run at 60 frames per second for `secs` seconds.
    pub fn run(&mut self, secs: f32, build: Build) {
        for _ in 0..(secs * 60.0).round().max(1.0) as usize {
            self.step(1.0 / 60.0, build);
        }
    }
    /// Run until nothing moves any more, for at most ten seconds. Toasts stay where they are;
    /// use [`run`](Harness::run) to let their time pass.
    pub fn settle(&mut self, build: Build) {
        for i in 0..600 {
            self.step(1.0 / 60.0, build);
            if i >= 2 && !self.animating {
                return;
            }
        }
    }

    pub fn event(&mut self, e: Event) {
        match e {
            Event::PointerMoved(p) => (self.pointer, self.pointer_on) = (p, true),
            Event::PointerLeft => self.pointer_on = false,
            Event::Touch { at, .. } => (self.pointer, self.pointer_on) = (at, true),
            _ => {}
        }
        self.events.push(e);
    }
    pub fn move_to(&mut self, p: Vec2) {
        self.event(Event::PointerMoved(p));
    }
    pub fn press(&mut self) {
        self.event(Event::PointerButton { button: PointerButton::Primary, pressed: true });
    }
    pub fn release(&mut self) {
        self.event(Event::PointerButton { button: PointerButton::Primary, pressed: false });
    }
    /// Click a point and let the interface settle.
    pub fn click_at(&mut self, p: Vec2, build: Build) {
        self.move_to(p);
        self.step(1.0 / 60.0, build);
        self.press();
        self.step(1.0 / 60.0, build);
        self.release();
        self.step(1.0 / 60.0, build);
        self.settle(build);
    }
    /// Click the widget with this label. Panics when there is none, listing all labels.
    pub fn click(&mut self, label: &str, build: Build) {
        let p = self.find(label).center();
        self.click_at(p, build);
    }
    pub fn right_click_at(&mut self, p: Vec2, build: Build) {
        self.move_to(p);
        self.step(1.0 / 60.0, build);
        for pressed in [true, false] {
            self.event(Event::PointerButton { button: PointerButton::Secondary, pressed });
            self.step(1.0 / 60.0, build);
        }
        self.settle(build);
    }
    /// Drag from one point to another in ten steps.
    pub fn drag(&mut self, from: Vec2, to: Vec2, build: Build) {
        self.move_to(from);
        self.step(1.0 / 60.0, build);
        self.press();
        self.step(1.0 / 60.0, build);
        for i in 1..=10 {
            self.move_to(from.lerp(to, i as f32 / 10.0));
            self.step(1.0 / 60.0, build);
        }
        self.release();
        self.step(1.0 / 60.0, build);
        self.settle(build);
    }
    pub fn key(&mut self, mods: Modifiers, key: Key, build: Build) {
        self.event(Event::Modifiers(mods));
        for pressed in [true, false] {
            self.event(Event::Key { key, pressed, repeat: false });
            self.step(1.0 / 60.0, build);
        }
        self.event(Event::Modifiers(Modifiers::NONE));
        self.step(1.0 / 60.0, build);
    }
    /// Type text, one character per frame.
    pub fn type_text(&mut self, text: &str, build: Build) {
        for c in text.chars() {
            self.event(Event::Text(c.to_string()));
            self.step(1.0 / 60.0, build);
        }
    }

    /// The menu of the [tray icon](crate::widgets::Tray), one line each: `[x]` stands before
    /// what is checked, `(…)` around what is disabled, and what is in a submenu is indented.
    /// `None` while there is no icon.
    pub fn tray(&self) -> Option<Vec<String>> {
        fn lines(entries: &[TrayEntry], depth: usize, out: &mut Vec<String>) {
            for e in entries {
                let (label, on) = match e {
                    TrayEntry::Item { label, enabled, checked, .. } => (format!("{}{label}", if *checked { "[x] " } else { "" }), enabled),
                    TrayEntry::Submenu { label, enabled, .. } => (format!("{label} >"), enabled),
                    TrayEntry::Separator => ("---".into(), &true),
                };
                out.push("  ".repeat(depth) + &if *on { label } else { format!("({label})") });
                if let TrayEntry::Submenu { entries, .. } = e {
                    lines(entries, depth + 1, out);
                }
            }
        }
        let mut out = Vec::new();
        lines(&self.tray.as_ref()?.menu, 0, &mut out);
        Some(out)
    }
    /// Click the tray icon with the left button.
    pub fn click_tray(&mut self, build: Build) {
        assert!(self.tray.is_some(), "there is no tray icon");
        self.ui.tray.events.push(TrayEvent::Click);
        self.step(1.0 / 60.0, build);
    }
    /// Choose something in the menu of the tray icon. Panics when it is not there or disabled.
    pub fn choose_in_tray(&mut self, label: &str, build: Build) {
        fn find(entries: &[TrayEntry], want: &str) -> Option<crate::id::Id> {
            entries.iter().find_map(|e| match e {
                TrayEntry::Item { id, label, enabled: true, .. } if &**label == want => Some(*id),
                TrayEntry::Submenu { entries, enabled: true, .. } => find(entries, want),
                _ => None,
            })
        }
        let id = self.tray.as_ref().and_then(|t| find(&t.menu, label));
        let id = id.unwrap_or_else(|| panic!("nothing to choose is called {label:?} in the tray: {:?}", self.tray()));
        self.ui.tray.events.push(TrayEvent::Menu(id));
        self.step(1.0 / 60.0, build);
    }
    /// Click the last notification with this title.
    pub fn click_notification(&mut self, title: &str, build: Build) {
        let id = self.notes.iter().rev().find(|n| &*n.title == title).map(|n| n.id);
        let id = id.unwrap_or_else(|| panic!("no notification is called {title:?}: {:?}", self.notifications));
        self.window.hidden = false;
        self.ui.tray.events.push(TrayEvent::Notification(id));
        self.step(1.0 / 60.0, build);
    }

    /// The file dialog that is open, if any. No real one ever appears in a test.
    pub fn file_dialog(&mut self) -> Option<FileDialog> {
        crate::file_dialog::waiting(&mut self.ui)
    }
    /// Choose these files in the open file dialog; none cancel it. Panics when no dialog is open.
    pub fn answer_file_dialog(&mut self, files: &[impl AsRef<Path>]) {
        let files: Vec<_> = files.iter().map(|f| f.as_ref().to_path_buf()).collect();
        let files = (!files.is_empty()).then_some(files);
        assert!(crate::file_dialog::answer(&mut self.ui, files), "no file dialog is open");
    }

    /// Pretend that there is a desktop of this size for [`DesktopLayer`]s to float on, as on Windows.
    /// Without this they are part of the window, as on other systems.
    pub fn with_desktop(mut self, w: f32, h: f32) -> Self {
        let sf = self.sf;
        let all = [0, 0, (w * sf) as i32, (h * sf) as i32];
        self.ui.desktop.finder = Some(Rc::new(move |_, _| Screen { id: 1, area: all, all, sf }));
        self
    }
    fn layer_state(&self, key: impl Hash) -> Option<&LayerState> {
        let id = DesktopLayer::new(key).id;
        self.ui.desktop.layers.iter().find(|l| l.key == id)
    }
    /// The part of the desktop that a layer covers, `None` while there is nothing on it.
    pub fn layer(&self, key: impl Hash) -> Option<Rect> {
        let l = self.layer_state(key).filter(|l| l.shown)?;
        let [x, y, w, h] = l.canvas.map(|v| v as f32 / l.screen.sf);
        Some(rect(x, y, w, h))
    }
    /// Visible rectangle of the last widget with this label on a layer, on the desktop. Panics when
    /// there is none.
    pub fn find_on_layer(&self, key: impl Hash, label: &str) -> Rect {
        let l = self.layer_state(key).expect("the layer is shown");
        let mut found = l.ui.semantics().iter().rev().filter(|(_, s)| s.label == label);
        let r = found.find_map(|(id, _)| l.ui.screen_rect(*id).filter(|r| !r.is_empty()));
        r.unwrap_or_else(|| {
            let all: Vec<_> = l.ui.semantics().iter().map(|(_, s)| s.label.as_str()).collect();
            panic!("nothing on the layer is labelled {label:?}; there are {all:?}")
        })
    }
    /// How many layers there are, also those with nothing on them.
    pub fn layers(&self) -> usize {
        self.ui.desktop.layers.len()
    }
    /// Whether a layer takes the keyboard from the program that has it: somebody types there, or
    /// something is open that Escape would close.
    pub fn wants_keyboard(&self, key: impl Hash) -> bool {
        self.layer_state(key).is_some_and(|l| l.keys)
    }
    /// Let something happen on a layer. Places are on the desktop. A pointer beside of what is
    /// on the layer goes to other programs, so it does not arrive.
    pub fn layer_event(&mut self, key: impl Hash, e: Event) {
        let id = DesktopLayer::new(key).id;
        let l = self.ui.desktop.layers.iter_mut().find(|l| l.key == id).expect("the layer is shown");
        if let Event::PointerMoved(p) = e {
            let at = p * l.screen.sf - vec2(l.canvas[0] as f32, l.canvas[1] as f32);
            if !l.ui.is_pointer_down() && !l.solid().iter().any(|r| r.contains(at)) {
                return l.events.push(Event::PointerLeft);
            }
        }
        l.events.push(e);
    }
    /// Click the widget with this label on a layer and let the interface settle.
    pub fn click_on_layer(&mut self, key: impl Hash + Copy, label: &str, build: Build) {
        let p = self.find_on_layer(key, label).center();
        self.layer_event(key, Event::PointerMoved(p));
        self.step(1.0 / 60.0, build);
        for pressed in [true, false] {
            self.layer_event(key, Event::PointerButton { button: PointerButton::Primary, pressed });
            self.step(1.0 / 60.0, build);
        }
        self.settle(build);
    }
    /// Draw a layer as it looks on this desktop, or without one on nothing: a picture as large as
    /// [`Harness::layer`]. `None` while there is nothing on it.
    pub fn layer_snapshot(&mut self, key: impl Hash, desktop: Option<&Image>) -> Option<Image> {
        let _turn = turn();
        let id = DesktopLayer::new(key).id;
        let l = self.ui.desktop.layers.iter().find(|l| l.key == id && l.shown)?;
        let (gpu, renderer) = self.graphics.get_or_insert_with(|| {
            let gpu = shared_gpu();
            let r = Renderer::new(&gpu, FORMAT);
            (gpu, r)
        });
        let mut view = self.views.remove(&id).unwrap_or_else(|| renderer.new_view(gpu));
        // Drawn from the beginning, so that there is a picture even if nothing has changed.
        view.forget();
        let [x, y, w, h] = l.canvas;
        let at = |i: usize| (x + i as i32 % w, y + i as i32 / w);
        let below = |i: usize| {
            let (x, y) = at(i);
            let d = desktop.filter(|d| x >= 0 && y >= 0 && x < d.width() as i32 && y < d.height() as i32)?;
            let k = (y as usize * d.width() as usize + x as usize) * 4;
            Some([d.pixels()[k], d.pixels()[k + 1], d.pixels()[k + 2]])
        };
        let count = (w * h) as usize;
        let behind: Vec<u8> = (0..count).flat_map(|i| below(i).map_or([0; 4], |[r, g, b]| [b, g, r, 255])).collect();
        let mut out = vec![0u8; count * 4];
        let sees = desktop.is_some() && l.sees();
        l.draw(gpu, renderer, &mut view, &mut self.ui.text, sees.then_some(&behind[..]), &mut |p| {
            for (i, (to, p)) in out.chunks_exact_mut(4).zip(p.chunks_exact(4)).enumerate() {
                let (c, a) = ([p[2], p[1], p[0]], p[3]);
                to.copy_from_slice(&match below(i) {
                    Some(b) => {
                        let mix = |c: u8, b: u8| (c as u32 + (b as u32 * (255 - a as u32) + 127) / 255).min(255) as u8;
                        [mix(c[0], b[0]), mix(c[1], b[1]), mix(c[2], b[2]), 255]
                    }
                    None => {
                        let whole = |c: u8| if a == 0 { 0 } else { (c as u32 * 255 / a as u32).min(255) as u8 };
                        [whole(c[0]), whole(c[1]), whole(c[2]), a]
                    }
                });
            }
        });
        self.views.insert(id, view);
        Image::from_rgba(w as u32, h as u32, out)
    }

    /// Everything widgets said about themselves in the last frame.
    pub fn semantics(&self) -> Vec<Semantics> {
        self.ui.semantics().iter().map(|(_, s)| s.clone()).collect()
    }
    pub fn get(&self, label: &str) -> Option<Semantics> {
        self.ui.semantics().iter().find(|(_, s)| s.label == label).map(|(_, s)| s.clone())
    }
    /// Id of the last widget with this label, for use with [`Ui::rect_of`].
    pub fn id_of(&self, label: &str) -> Option<crate::id::Id> {
        self.ui.semantics().iter().rev().find(|(_, s)| s.label == label).map(|(id, _)| *id)
    }
    /// Visible rectangle of the last widget with this label (the topmost, if several).
    pub fn find(&self, label: &str) -> Rect {
        let mut found = self.ui.semantics().iter().rev().filter(|(_, s)| s.label == label);
        let r = found.find_map(|(id, _)| self.ui.screen_rect(*id).filter(|r| !r.is_empty()));
        r.unwrap_or_else(|| {
            let all: Vec<_> = self.ui.semantics().iter().map(|(_, s)| s.label.as_str()).collect();
            panic!("no visible widget is labelled {label:?}; there are {all:?}")
        })
    }

    #[cfg(test)]
    pub(crate) fn device(&self) -> &wgpu::Device {
        &self.graphics.as_ref().expect("something was drawn").0.device
    }
    /// Draw the last frame and wait for the graphics card, without reading the picture back.
    pub fn draw(&mut self) {
        let _ = self.render();
        let (gpu, _) = self.graphics.as_ref().expect("created by render");
        gpu.device.poll(wgpu::PollType::wait_indefinitely()).expect("the graphics device answers");
    }

    fn render(&mut self) -> (wgpu::Texture, wgpu::Extent3d) {
        let _turn = turn();
        let (gpu, renderer) = self.graphics.get_or_insert_with(|| {
            let gpu = shared_gpu();
            let r = Renderer::new(&gpu, FORMAT);
            (gpu, r)
        });
        let (w, h) = ((self.size.x * self.sf).round() as u32, (self.size.y * self.sf).round() as u32);
        let extent = wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 };
        // Kept, because making one takes longer than drawing a frame.
        let old = self.target.take().filter(|t| t.size() == extent);
        let target = old.unwrap_or_else(|| {
            gpu.device.create_texture(&wgpu::TextureDescriptor {
                label: Some("snapshot"),
                size: extent,
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: FORMAT,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
                view_formats: &[],
                texture_binding_view_dimension: None,
            })
        });
        self.target = Some(target.clone());
        let globals = crate::app::globals(&self.ui, (w, h), self.pointer, if self.pointer_on { 1.0 } else { 0.0 });
        if std::mem::take(&mut self.release) {
            let wall = &self.ui.wall;
            renderer.release_targets(gpu, |id| wall.only_on_card(id));
            self.ui.text.upload_again();
        }
        let sf = self.ui.scale_factor();
        let wall = self.ui.wall.gpu(sf, self.ui.window_size());
        let view = target.create_view(&Default::default());
        renderer.render(gpu, &globals, wall, &self.ui.list, &mut self.ui.text, &view, (w, h));
        self.ui.wall.uploaded();
        while let Some((id, why)) = renderer.take_broken() {
            self.ui.wall.broken(id, why);
        }
        crate::intro::draw(&mut self.ui, gpu, renderer, FORMAT, &view, (w, h), sf, self.wait);
        (target, extent)
    }

    /// Whether anything was blurred so far.
    #[cfg(test)]
    pub(crate) fn has_blurred(&self) -> bool {
        self.graphics.as_ref().is_some_and(|(_, r)| r.has_blurred())
    }
    /// Forget everything that was drawn, as after the driver of the graphics card was reset.
    #[cfg(test)]
    pub(crate) fn lose_graphics(&mut self) {
        (self.graphics, self.target) = (None, None);
    }
    /// A graphics card that cannot have larger pictures than this.
    #[cfg(test)]
    pub(crate) fn limit_graphics(&mut self, side: u32) {
        self.draw();
        if let Some((_, r)) = &mut self.graphics {
            r.max_side = side;
        }
    }
    #[cfg(test)]
    pub(crate) fn pictures_on_card(&self) -> usize {
        self.graphics.as_ref().map_or(0, |(_, r)| r.picture_count())
    }

    /// Draw the last frame to a picture. Needs a graphics card or a software driver.
    pub fn snapshot(&mut self) -> Image {
        let (target, extent) = self.render();
        let (w, h) = (extent.width, extent.height);
        let (gpu, _) = self.graphics.as_ref().expect("created by render");

        // Rows in a buffer must be padded to 256 bytes.
        let stride = (w * 4).next_multiple_of(256);
        let buffer = gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("snapshot"),
            size: stride as u64 * h as u64,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut enc = gpu.device.create_command_encoder(&Default::default());
        enc.copy_texture_to_buffer(
            target.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(stride), rows_per_image: Some(h) },
            },
            extent,
        );
        let turn = turn();
        gpu.queue.submit([enc.finish()]);
        drop(turn);
        buffer.map_async(wgpu::MapMode::Read, .., |r| r.expect("snapshot buffer"));
        gpu.device.poll(wgpu::PollType::wait_indefinitely()).expect("the graphics device answers");
        let data = buffer.get_mapped_range(..).expect("mapped");
        let pixels = data.chunks(stride as usize).flat_map(|r| &r[..w as usize * 4]).copied().collect();
        Image::from_rgba(w, h, pixels).expect("size matches")
    }
    /// Record motion: `frames` pictures of `area`, `dt` seconds apart, side by side in
    /// one PNG file. Start the motion first, for example with [`Harness::press`].
    pub fn filmstrip(&mut self, path: impl AsRef<Path>, area: Rect, frames: usize, dt: f32, build: Build) {
        let s = self.sf * self.ui.zoom();
        let (x, y) = ((area.x.max(0.0) * s) as u32, (area.y.max(0.0) * s) as u32);
        let mut out: Option<image::RgbaImage> = None;
        for i in 0..frames {
            // Springs are exact, but a real display steps at about 60 Hz.
            let n = (dt * 60.0).round().max(1.0) as usize;
            for _ in 0..n {
                self.step(dt / n as f32, build);
            }
            let shot = self.snapshot();
            let full = image::RgbaImage::from_raw(shot.width(), shot.height(), shot.pixels().to_vec()).expect("size matches");
            let (w, h) = (((area.w * s) as u32).min(shot.width() - x), ((area.h * s) as u32).min(shot.height() - y));
            let part = image::imageops::crop_imm(&full, x, y, w, h).to_image();
            let sheet = out.get_or_insert_with(|| image::RgbaImage::new((w + 4) * frames as u32, h));
            image::imageops::replace(sheet, &part, ((w + 4) * i as u32) as i64, 0);
        }
        if let (Some(img), Some(dir)) = (out, path.as_ref().parent()) {
            std::fs::create_dir_all(dir).expect("create the folder");
            img.save(path).expect("write the picture");
        }
    }
    /// Save [`Harness::snapshot`] as a PNG file.
    pub fn save_png(&mut self, path: impl AsRef<Path>) {
        let img = self.snapshot();
        if let Some(dir) = path.as_ref().parent() {
            std::fs::create_dir_all(dir).expect("create the folder");
        }
        image::save_buffer(path, img.pixels(), img.width(), img.height(), image::ColorType::Rgba8).expect("write the picture");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::color::Color;
    use crate::style::Styled;

    #[test]
    fn only_what_never_stops_may_run_slower() {
        let mut t = Harness::new(400.0, 300.0);
        let mut on = false;
        let mut ui = |ui: &mut Ui| {
            ui.request_repaint_endless();
            crate::widgets::Switch::new("Wi-Fi").show(ui, &mut on);
        };
        t.run(1.0, &mut ui);
        assert!(t.animating && t.calm);
        // A switch on its way gets every picture of the screen.
        t.move_to(t.find("Wi-Fi").center());
        t.press();
        t.step(1.0 / 60.0, &mut ui);
        t.release();
        t.step(1.0 / 60.0, &mut ui);
        t.step(1.0 / 60.0, &mut ui);
        assert!(t.animating && !t.calm);
        t.run(2.0, &mut ui);
        assert!(t.animating && t.calm);
        // A slider that follows a song creeps along and does not count as a move.
        let mut at = 0.0;
        let mut song = |ui: &mut Ui| {
            at += ui.dt() / 100.0;
            ui.request_repaint_endless();
            crate::widgets::Slider::new(0.0..=1.0).label("Song").show(ui, &mut at);
        };
        t.run(1.0, &mut song);
        assert!(t.animating && t.calm);
        // The same goes for a moving wallpaper, unless motion is not wanted.
        t.background(Background::scene(crate::background::Scene::Aurora));
        t.run(1.0, &mut |_| ());
        assert!(t.animating && t.calm);
        t.ui.set_reduced_motion(true);
        t.run(1.0, &mut |_| ());
        assert!(!t.animating);
    }

    /// A program that looks for mail every minute does so behind a moving wallpaper as well, and a
    /// message that says how long it stays does not run out before somebody has seen it.
    #[test]
    fn timers_go_on_while_nobody_looks() {
        let mut t = Harness::new(400.0, 300.0);
        t.background(Background::scene(crate::background::Scene::Aurora));
        t.window.hidden = true;
        t.run(1.0, &mut |ui: &mut Ui| ui.request_repaint_after(60.0));
        assert_eq!((t.unseen, t.calm), (Some(60.0), true));
        t.run(1.0, &mut |_| ());
        assert_eq!((t.unseen, t.calm), (None, true));
        t.ui.toast("Saved");
        t.run(1.0, &mut |_| ());
        assert_eq!(t.unseen, None);
        t.step(1.0 / 60.0, &mut |ui: &mut Ui| ui.request_repaint_after(f32::NAN));
        assert_eq!(t.unseen, None);
        t.step(1.0 / 60.0, &mut |ui: &mut Ui| ui.request_repaint_after(-1.0));
        assert_eq!(t.unseen, Some(0.0));
    }

    /// Some scenes have such lights, and tinted glass above them glows. White itself stays white.
    #[test]
    fn a_light_brighter_than_white_shines_through_glass() {
        let glass = crate::theme::Glass { legibility: 0.0, tint: Color::black(0.5), ..crate::theme::Glass::CLEAR };
        let look = |v: f32| {
            let mut t = Harness::new(300.0, 200.0);
            t.background(Background::color(Color::rgb(v, v, v)));
            t.settle(&mut |ui: &mut Ui| _ = crate::widgets::Panel::new().glass(glass).width(280.0).height(180.0).show(ui, |_| ()));
            let img = t.snapshot();
            let at = |x: u32, y: u32| img.pixels()[((y * img.width() + x) * 4) as usize];
            (at(299, 199), at(140, 90))
        };
        let (white, bright) = (look(1.0), look(1.5));
        assert!(white.0 >= 253 && bright.0 >= 253, "{white:?} {bright:?}");
        assert!(bright.1 > white.1 + 30, "{white:?} {bright:?}");
    }

    /// Two interfaces that differ in one thing after another. Where the boxes of the last frame
    /// are used again they have to be those that a new layout makes.
    #[test]
    fn boxes_are_used_again_only_if_nothing_they_depend_on_changed() {
        use crate::id::Id;
        use crate::style::{Len, Style};
        use crate::text::{TextSpec, TextStyle};
        use crate::ui::{Node, Placement, Side};
        fn page(ui: &mut Ui, v: usize) {
            // Ids that an app made by hand.
            let node = |i: u64, s: Style| Node::new(Id(i), s);
            let text = TextSpec::new(if v == 1 { "Longer" } else { "Text" }, TextStyle::new(if v == 2 { 20.0 } else { 14.0 }, 400));
            let text = if v == 3 { TextSpec { spans: vec![crate::text::Span { weight: Some(700), ..crate::text::Span::new(0..4) }], ..text } } else { text };
            let row = if v == 4 { Style::column() } else { Style::row() };
            let row = if v == 5 { row.padding(9.0) } else { row };
            ui.add(node(1, if v == 6 { Style::stack() } else { row }), |ui| {
                ui.leaf(node(2, Style::column()).measure_text(text));
                ui.leaf(node(3, Style::column()).content_size(if v == 7 { vec2(31.0, 9.0) } else { vec2(30.0, 9.0) }));
                if v == 8 {
                    ui.leaf(node(4, Style::column().width(20.0).height(10.0)));
                }
            });
            if v != 8 {
                ui.leaf(node(4, Style::column().width(20.0).height(10.0)));
            }
            let part = Style::column().width(if v == 9 { Len::Pct(0.5) } else { Len::Px(90.0) }).height(40.0);
            let part = node(5, part).clip(0.0).scroll(vec2(0.0, if v == 10 { 7.0 } else { 0.0 }));
            ui.add(part, |ui| ui.leaf(node(6, Style::column().width(10.0).height(200.0))));
            ui.add(node(7, Style::grid_fit(if v == 11 { 50.0 } else { 80.0 }).width(200.0)), |ui| {
                (8..12).for_each(|i| ui.leaf(node(i, Style::column().height(5.0))));
            });
            let to = |i| Placement::Anchor { to: Id(i), side: Side::Bottom, align: 0.0, gap: 4.0, match_width: v == 12 || v == 13 };
            let place = match v {
                14 => Placement::Fill,
                15 => Placement::At(vec2(30.0, 40.0)),
                _ => to(if v == 13 { 5 } else { 3 }),
            };
            ui.add(node(12, Style::column()).overlay(place), |ui| ui.leaf(node(13, Style::column().width(12.0).height(12.0))));
            if v == 16 {
                ui.leaf(node(14, Style::column().height(3.0)));
            }
            match v {
                17 | 18 => ui.leaf(node(14, Style::column()).measure(move |_, _| vec2(5.0, v as f32))),
                19 | 20 => ui.leaf(node(14, Style::column()).measure_by(v as f32, |v, _, _| vec2(5.0, *v))),
                21 => ui.leaf(node(14, Style::column()).measure_by(20.0f32, |v, _, _| vec2(*v, 5.0))),
                22 => ui.leaf(node(14, Style::column()).measure_by(20.0f64, |v, _, _| vec2(4.0, *v as f32))),
                _ => {}
            }
        }
        let (mut quick, mut slow) = (Harness::new(400.0, 300.0), Harness::new(400.0, 300.0));
        let mut both = |v: usize, change: &dyn Fn(&mut Harness)| {
            for t in [&mut quick, &mut slow] {
                change(t);
            }
            slow.ui.measure_anew();
            for t in [&mut quick, &mut slow] {
                t.step(1.0 / 60.0, &mut |ui| page(ui, v));
            }
            assert_eq!(quick.ui.places(), slow.ui.places(), "{v}");
            assert!(slow.ui.text.measured_now());
            !quick.ui.text.measured_now()
        };
        for a in 0..23 {
            for b in 0..23 {
                both(a, &|_| ());
                both(b, &|_| ());
                // What is as wide as something else and what a closure measures is always new.
                assert_eq!(both(b, &|_| ()), !matches!(b, 12 | 13 | 17 | 18), "{b}");
            }
        }
        both(0, &|_| ());
        assert!(!both(0, &|t| t.resize(390.0, 300.0)));
        assert!(both(0, &|t| t.sf = 1.5));
        let found = std::cell::Cell::new(false);
        assert!(!both(0, &|t| found.set(t.ui.text.set_ui_family("Arial"))) || !found.get());
        assert!(both(0, &|_| ()));
        assert!(!both(0, &|t| t.ui.text = crate::text::TextSystem::new()));
    }

    /// Widgets that measure by themselves say when their size is another one.
    #[test]
    fn widgets_with_their_own_size_keep_their_boxes() {
        use crate::prelude::*;
        struct Page {
            label: &'static str,
            hint: Option<&'static str>,
            required: bool,
            control: f32,
            link: &'static str,
            room: f32,
            time: &'static str,
            events: usize,
            gap: f32,
            text: String,
            size: f32,
        }
        let mut p = Page {
            label: "Name",
            hint: None,
            required: false,
            control: 220.0,
            link: "More about this",
            room: 260.0,
            time: "09:12",
            events: 2,
            gap: 22.0,
            text: "Some words that need more than one line in a narrow field".into(),
            size: 14.0,
        };
        let page = |ui: &mut Ui, p: &mut Page| {
            ui.add(Node::new(Id(1), Style::column().width(p.room).gap(8.0)), |ui| {
                Form::new().control_width(p.control).show(ui, |ui| {
                    let row = FormRow::new(p.label);
                    let row = if let Some(h) = p.hint { row.hint(h) } else { row };
                    let row = if p.required { row.required() } else { row };
                    row.show(ui, |ui| Switch::new("On").show(ui, &mut true));
                    FormRow::new("Shortcut").show(ui, |ui| ShortcutField::new().show(ui, &mut None));
                });
                Link::new(p.link).show(ui);
                Timeline::new().times_first().spacing(p.gap).show(ui, |ui| {
                    for i in 0..p.events {
                        TimelineEvent::new(["One", "Two", "Three"][i]).time(p.time).show(ui);
                    }
                });
                let style = TextStyle { size: p.size, ..ui.theme().body.clone() };
                TextArea::new().font(style).show(ui, &mut p.text);
                ui.label("The end");
            });
        };
        let changes: [&dyn Fn(&mut Page); 12] = [
            &|p| p.label = "A name with many words in it",
            &|p| p.hint = Some("Something to know"),
            &|p| p.required = true,
            &|p| p.control = 120.0,
            &|p| p.link = "Less",
            &|p| p.room = 90.0,
            &|p| p.time = "09:12:44",
            &|p| p.events = 3,
            &|p| p.gap = 40.0,
            &|p| p.text.push_str(" and then some more"),
            &|p| p.size = 19.0,
            &|p| p.room = 300.0,
        ];
        let (mut quick, mut slow) = (Harness::new(400.0, 900.0), Harness::new(400.0, 900.0));
        for (i, change) in std::iter::once(None).chain(changes.into_iter().map(Some)).enumerate() {
            if let Some(c) = change {
                c(&mut p);
            }
            let mut computed = 0;
            for frame in 0..90 {
                slow.ui.measure_anew();
                for t in [&mut quick, &mut slow] {
                    t.step(1.0 / 60.0, &mut |ui| page(ui, &mut p));
                }
                assert_eq!(quick.ui.places(), slow.ui.places(), "change {i}, frame {frame}");
                computed = if quick.ui.text.measured_now() { frame } else { computed };
            }
            assert!(computed < 80, "change {i}: still computed in frame {computed}");
        }
    }

    /// What is only measured, and not drawn, must not be laid out again after a while.
    #[test]
    fn measured_texts_stay_while_nothing_changes() {
        let mut t = Harness::new(300.0, 200.0);
        let mut n = 0;
        t.run(6.0, &mut |ui| {
            ui.label("Some text");
            ui.button("Save");
            n += 1;
        });
        assert_eq!(n, 360);
        let known = t.ui.text.layouts();
        t.ui.measure_anew();
        t.step(1.0 / 60.0, &mut |ui| {
            ui.label("Some text");
            ui.button("Save");
        });
        assert_eq!(t.ui.text.layouts(), known);
    }

    /// A graphics device that no other test uses at the same time.
    fn own_graphics() -> (Gpu, Renderer) {
        let _one = crate::render::one_driver();
        let mut desc = wgpu::InstanceDescriptor::new_without_display_handle();
        desc.backends = wgpu::Backends::from_env().unwrap_or(wgpu::Backends::PRIMARY);
        let gpu = Gpu::new(&wgpu::Instance::new(desc), None, wgpu::PowerPreference::HighPerformance).expect("a graphics adapter");
        let renderer = Renderer::new(&gpu, FORMAT);
        (gpu, renderer)
    }

    /// It gives back the copies of the picture, which take four bytes per pixel each.
    #[test]
    fn at_rest_there_is_one_more_frame_and_no_other() {
        let mut t = Harness::new(300.0, 200.0);
        t.graphics = Some(own_graphics());
        t.background(Background::scene(crate::background::Scene::Orbs).speed(0.0));
        let moving = std::cell::Cell::new(true);
        let mut ui = |ui: &mut Ui| {
            ui.panel(|ui| {
                ui.button("Save");
                if moving.get() {
                    ui.spinner();
                }
            })
        };
        let state = |t: &Harness| {
            let (gpu, r) = t.graphics.as_ref().expect("drawn before");
            gpu.device.poll(wgpu::PollType::wait_indefinitely()).expect("the graphics device answers");
            (r.copies(), gpu.device.generate_allocator_report().map_or(0, |a| a.total_allocated_bytes))
        };
        for _ in 0..20 {
            t.step(1.0 / 60.0, &mut ui);
            t.draw();
        }
        moving.set(false);
        t.settle(&mut ui);
        t.draw();
        let (copies, before) = state(&t);
        assert_eq!(copies, [true; 2]);
        let wait = t.tidy.expect("one more");
        assert!(!t.animating && wait > 1.0, "{wait}");
        t.step(wait, &mut ui);
        t.draw();
        let (copies, after) = state(&t);
        assert_eq!((copies, t.next, t.tidy), ([false; 2], None, None));
        // Not every graphics driver is asked for memory in a way that can be counted.
        assert!(before == 0 || after + 2 * 4 * 300 * 200 <= before, "{before} {after}");
    }

    /// The last frame, drawn by another renderer from nothing. The one of the harness goes on
    /// undisturbed.
    fn drawn_anew(t: &mut Harness) -> Image {
        let (gpu, first) = t.graphics.take().expect("just used");
        t.graphics = Some((gpu.clone(), Renderer::new(&gpu, FORMAT)));
        t.ui.text.upload_again();
        let whole = t.snapshot();
        t.graphics = Some((gpu, first));
        whole
    }
    fn difference(a: &Image, b: &Image) -> u8 {
        a.pixels().iter().zip(b.pixels()).map(|(a, b)| a.abs_diff(*b)).max().unwrap_or(0)
    }

    /// The renderer only draws again what changed. That must look like drawing everything.
    #[test]
    fn drawing_only_what_changed_gives_the_same_picture() {
        let mut t = Harness::new(640.0, 420.0);
        t.background(Background::scene(crate::background::Scene::Orbs).speed(0.0));
        let picture = |v: u8| Image::from_rgba(2, 2, [v, 255 - v, 90, 255].repeat(4)).expect("size matches");
        let pictures = [picture(20), picture(220)];
        let (mut song, mut name, mut on, mut frames) = (0.2, String::from("Aa"), false, 0);
        // Everything as usual, more than fits into the first buffers, or nothing that moves.
        let (usual, much, rest) = (0, 1, 2);
        let show = std::cell::Cell::new(usual);
        let mut ui = |ui: &mut Ui| {
            use crate::widgets::*;
            if show.get() != rest {
                frames += 1;
                song = (song + 0.003) % 1.0;
            }
            Container::new(crate::style::Style::row().fill().padding(16.0).gap(16.0)).show(ui, |ui| {
                // The first shapes stay, whatever comes after them.
                Label::new("All of this stays where it is from the first to the last frame").text_size(4.0).show(ui);
                Panel::new().grow(1.0).show(ui, |ui| {
                    ui.label(format!("{} s", frames / 10));
                    Slider::new(0.0..=1.0).label("Song").show(ui, &mut song);
                    Switch::new("Wi-Fi").show(ui, &mut on);
                    if show.get() == much {
                        Label::new("The quick brown fox ".repeat(500)).text_size(2.5).wrap().show(ui);
                    } else {
                        ui.image(&pictures[frames / 25 % 2]);
                    }
                    if show.get() != rest {
                        ui.spinner();
                    }
                    // Ids that an app made by hand, and a line.
                    let x = ui.animate(crate::id::Id(1), (frames / 20 % 2) as f32 * 80.0, crate::anim::Spring::SNAPPY);
                    let line = crate::ui::Node::new(crate::id::Id(2), crate::style::Style::column().width(120.0).height(20.0));
                    ui.leaf(line.paint(move |p, r| p.polyline(&[r.min(), r.min() + vec2(x, 9.0), r.max()], 2.0, Color::WHITE)));
                });
                Panel::new().grow(1.0).show(ui, |ui| {
                    TextField::new().label("Name").show(ui, &mut name);
                    Panel::card().show(ui, |ui| _ = ui.button("Save"));
                    if on {
                        Panel::card().show(ui, |ui| ui.label("Connected"));
                    }
                    if show.get() == much {
                        let small = |ui: &mut Ui, i| Panel::card().height(9.0).padding(0.0).id(crate::id::Id(i)).show(ui, |_| ());
                        Container::new(crate::style::Style::grid(9).gap(2.0)).show(ui, |ui| (100..190).for_each(|i| small(ui, i)));
                    }
                });
            });
        };
        t.run(0.5, &mut ui);
        let (mut most, mut kept) = (0, 0);
        for i in 0..150 {
            let mut dt = 1.0 / 60.0;
            match i {
                20 => t.move_to(t.find("Wi-Fi").center()),
                30 => t.press(),
                31 => t.release(),
                50 => t.move_to(t.find("Name").center()),
                52 => t.press(),
                53 => t.release(),
                60 | 64 => t.event(Event::Text("w".into())),
                75 => t.event(Event::PointerLeft),
                90 => show.set(much),
                100 => show.set(usual),
                110 => show.set(rest),
                // The large copies are given back, and made again later.
                118 => dt = 6.0,
                122 => show.set(usual),
                // Something changes after a pause, as when a clock shows the next minute.
                140 | 141 => dt = 6.0,
                _ => {}
            }
            t.step(dt, &mut ui);
            let quick = t.snapshot();
            let first = |t: &Harness| t.graphics.as_ref().map_or((0, [false; 2]), |(_, r)| (r.kept(), r.copies()));
            let (still, copies) = first(&t);
            kept = kept.max(still);
            match i {
                89 | 139 | 149 => assert!(kept > 1 && copies == [true; 2], "the still part is kept"),
                118..=121 | 140 | 141 => {
                    assert_eq!(copies, [false; 2], "nobody needs them");
                    kept = 0;
                }
                _ => {}
            }
            let off = difference(&quick, &drawn_anew(&mut t));
            most = most.max(off);
            assert!(off <= 1, "frame {i} is off by {off}");
        }
        println!("off by {most} at most");
    }

    /// All that can be made again looks the same when it was, down to the pixel, and it stays that
    /// way while only what changed is drawn.
    #[test]
    fn released_memory_comes_back_unseen() {
        let photo = |n: u8| Image::from_rgba(64, 40, (0..64 * 40).flat_map(|i| [i as u8, n, (i / 64) as u8 * 6, 255]).collect()).expect("size matches");
        let (wall, picture) = (photo(90), photo(200));
        let file = concat!(env!("CARGO_MANIFEST_DIR"), "/assets/wallpapers/dunes.jpg");
        let shader = Background::shader("fn wallpaper(uv: vec2f, time: f32) -> vec3f { return mix(color(0), color(1), uv.x * uv.y); }", [Color::BLACK, Color::hex(0x5B5BFF), Color::WHITE, Color::WHITE]);
        let scene = Background::scene(crate::background::Scene::Orbs);
        let film = Background::frames([photo(30), photo(60)], 0.001);
        for bg in [Background::file(file), Background::image(wall), scene.speed(0.0), shader.speed(0.0), film] {
            let mut t = Harness::with_scale(420.0, 300.0, 1.5);
            t.background(bg);
            let (mut name, mut n) = (String::from("Text 笔记 😀"), 0);
            let mut ui = |ui: &mut Ui| {
                use crate::widgets::*;
                Panel::new().show(ui, |ui| {
                    ui.heading("Heading 标题");
                    TextField::new().label("Name").show(ui, &mut name);
                    if ui.button(format!("Pressed {n} times")).clicked() {
                        n += 1;
                    }
                    ui.image(&picture);
                });
            };
            t.settle(&mut ui);
            let before = t.snapshot();
            let (gpu, _) = t.graphics.as_ref().expect("just used");
            let (gpu, wakes) = (gpu.clone(), t.wakes());
            let on_card = |t: &Harness| t.graphics.as_ref().expect("just used").1.picture_count();
            let pictures = on_card(&t);

            t.ui.release_memory();
            t.step(1.0 / 60.0, &mut ui);
            assert!(t.release, "the card gives back its part with the next picture");
            assert!(t.snapshot().pixels() == before.pixels() && !t.release);
            assert_eq!(on_card(&t), pictures);
            t.settle(&mut ui);
            assert!(!t.animating && t.wakes() == wakes, "it was enough to ask once");
            assert!(t.snapshot().pixels() == before.pixels());

            // What a minimised window does: only the card gives something back, and nothing new
            // is laid out before the next picture.
            let keep = &t.ui.wall;
            let (_, renderer) = t.graphics.as_mut().expect("just used");
            renderer.release_targets(&gpu, |id| keep.only_on_card(id));
            assert!(renderer.picture_count() <= 1, "at most the wallpaper is left");
            // Twice does no harm.
            renderer.release_targets(&gpu, |id| keep.only_on_card(id));
            t.ui.text.upload_again();
            assert!(t.snapshot().pixels() == before.pixels());

            // And it is as alive as before.
            t.click("Pressed 0 times", &mut ui);
            t.event(Event::PointerLeft);
            t.settle(&mut ui);
            let quick = t.snapshot();
            assert!(t.get("Pressed 1 times").is_some() && quick.pixels() != before.pixels());
            t.graphics = Some((gpu.clone(), Renderer::new(&gpu, FORMAT)));
            (t.ui.text.upload_again(), t.ui.wall.upload_again());
            // A film needs a moment until it has read its picture again.
            t.settle(&mut ui);
            assert!(t.snapshot().pixels() == quick.pixels());
        }
    }

    /// Hidden for a long time, everything goes, and comes back when the window does.
    #[test]
    fn a_window_that_was_away_looks_the_same() {
        let mut t = Harness::new(420.0, 300.0);
        t.background(Background::file(concat!(env!("CARGO_MANIFEST_DIR"), "/assets/wallpapers/dunes.jpg")));
        let (mut on, mut built) = (true, 0);
        let mut ui = |ui: &mut Ui| {
            use crate::widgets::*;
            built += 1;
            Panel::new().show(ui, |ui| {
                ui.heading("Heading 😀");
                Switch::new("Wi-Fi").show(ui, &mut on);
            });
        };
        t.settle(&mut ui);
        let before = t.snapshot();
        let used = t.ui.text.mask.data.len();
        assert!(used > 0);

        t.window.hidden = true;
        t.settle(&mut ui);
        (t.graphics, t.target) = (None, None);
        t.ui.wall.rest();
        t.ui.wall.forget();
        t.ui.give_back(true);
        assert_eq!((t.ui.text.mask.data.len(), t.ui.text.color.data.len()), (0, 0));
        // It goes on without a picture, so nothing of that comes back.
        for _ in 0..30 {
            t.step(0.1, &mut ui);
        }
        assert!(!t.animating && t.ui.list.prims.iter().all(Vec::is_empty), "nothing is drawn");
        assert_eq!((t.ui.text.mask.data.len(), t.ui.text.color.data.len()), (0, 0));
        assert!(t.get("Wi-Fi").is_some_and(|s| s.toggled == Some(true)), "but it can be asked for");

        t.window.hidden = false;
        t.step(1.0 / 60.0, &mut ui);
        let pictures = t.ui.wall.read_again();
        assert_eq!(pictures.len(), 1, "the wallpaper is only in its file");
        t.ui.wall.have_read(pictures);
        assert!(t.ui.wall.read_again().is_empty());
        t.ui.text.upload_again();
        t.ui.wall.upload_again();
        assert!(t.snapshot().pixels() == before.pixels(), "with the very first picture");
        t.settle(&mut ui);
        assert!(t.snapshot().pixels() == before.pixels());
        assert!(built > 30);
    }

    /// Widgets that are in use lose what they can make again, but not what the user did, and nothing
    /// moves into its place a second time.
    #[test]
    fn widgets_go_on_where_they_were() {
        use crate::widgets::*;
        let mut t = Harness::new(500.0, 640.0);
        let (mut name, mut notes, mut page) = (String::from("One"), "Many\nlines\n".repeat(9), 1usize);
        let mut ui = |ui: &mut Ui| {
            LineChart::new().series(ChartSeries::new("A", [1.0, 3.0, 2.0])).series(ChartSeries::new("B", [2.0, 1.0, 4.0])).height(160.0).show(ui);
            Heatmap::new((0..90).map(|i| i as f64 % 7.0)).show(ui);
            TextField::new().label("Name").show(ui, &mut name);
            TextArea::new().label("Notes").show(ui, &mut notes);
            Tabs::new(["Left", "Right"]).show(ui, &mut page);
        };
        t.settle(&mut ui);
        t.click("A", &mut ui);
        t.click("Notes", &mut ui);
        t.key(Modifiers::default(), Key::End, &mut ui);
        t.event(Event::PointerLeft);
        t.run(3.0, &mut ui);
        // Without the caret, which blinks.
        t.ui.clear_focus();
        t.settle(&mut ui);
        let before = t.snapshot();
        for frames in [0, 3] {
            t.window.hidden = true;
            t.step(0.1, &mut ui);
            t.ui.give_back(true);
            (0..frames).for_each(|_| t.step(0.1, &mut ui));
            t.window.hidden = false;
            t.step(1.0 / 60.0, &mut ui);
            assert!(t.snapshot().pixels() == before.pixels(), "after {frames} frames");
        }
        // Also when it happens in the very frame in which something is pressed.
        t.click("Notes", &mut ui);
        for k in [Key::Home, Key::End, Key::PageUp, Key::Down, Key::Backspace, Key::Tab, Key::Right] {
            t.ui.release_memory();
            t.key(Modifiers::default(), k, &mut ui);
        }
        t.ui.release_memory();
        t.click("Name", &mut ui);
        t.type_text("!", &mut ui);
        assert!(name.contains('!') && notes.len() == 98, "{name} {}", notes.len());
    }

    /// The app goes on working behind a window that has given back everything.
    #[test]
    fn pictures_stay_away_until_somebody_looks() {
        let file = concat!(env!("CARGO_MANIFEST_DIR"), "/assets/wallpapers/dunes.jpg");
        let mut t = Harness::new(300.0, 300.0);
        let mut ui = |ui: &mut Ui| _ = crate::widgets::ImageView::file(file).label("Dunes").height(200.0).show(ui);
        let loads = |t: &mut Harness, ui: Build| {
            for _ in 0..400 {
                t.step(0.02, ui);
                std::thread::sleep(std::time::Duration::from_millis(5));
                if t.get("Dunes").is_some_and(|s| s.value.is_none()) {
                    return true;
                }
            }
            false
        };
        assert!(loads(&mut t, &mut ui));
        // A window that is only hidden keeps it.
        t.window.hidden = true;
        t.step(0.1, &mut ui);
        t.ui.give_back(true);
        let wakes = t.wakes();
        assert!(!loads(&mut t, &mut ui) && t.wakes() == wakes, "it was read again for nobody");
        assert!(!t.animating, "it waits quietly");
        t.window.hidden = false;
        assert!(loads(&mut t, &mut ui));
    }

    /// Only the edge that cuts shapes off moves, or only one of many shapes changes.
    #[test]
    fn a_change_of_one_thing_is_drawn() {
        use crate::ui::Node;
        let mut t = Harness::new(300.0, 100.0);
        t.background(Background::scene(crate::background::Scene::Orbs).speed(0.0));
        let now = std::cell::Cell::new((100.0, 0));
        let mut ui = |ui: &mut Ui| {
            let (edge, white) = now.get();
            let part = |id, w| Node::new(crate::id::Id(id), crate::style::Style::row().width(w).height(20.0));
            let bars = part(2, 5.0).paint(move |p, r| {
                for i in 0..50 {
                    let bar = Rect::from_min_size(r.min() + vec2(i as f32 * 5.0, 0.0), vec2(4.0, 20.0));
                    p.rect(bar, 0.0, if i == white { Color::WHITE } else { Color::BLACK });
                }
            });
            ui.add(part(1, edge).clip(0.0), |ui| ui.leaf(bars));
        };
        t.settle(&mut ui);
        let mut before = t.snapshot();
        for v in [(60.0, 0), (90.0, 0), (94.0, 0), (91.0, 0), (90.0, 17), (90.0, 2), (250.0, 49), (250.0, 48), (10.0, 48), (10.0, 0)] {
            now.set(v);
            t.step(1.0 / 60.0, &mut ui);
            let quick = t.snapshot();
            assert!(difference(&quick, &before) > 9, "{v:?} is seen");
            assert!(difference(&quick, &drawn_anew(&mut t)) <= 1, "{v:?}");
            before = quick;
        }
    }

    /// What `app.rs` does after an update of the graphics driver. While the device is lost,
    /// drawing must not panic either.
    #[test]
    fn a_new_graphics_device_draws_the_same_picture() {
        let mut t = Harness::new(300.0, 200.0);
        let picture = Image::from_rgba(4, 4, [200, 40, 90, 255].repeat(16)).expect("size matches");
        t.background(Background::image(picture));
        let title = std::cell::Cell::new("Title");
        let mut ui = |ui: &mut Ui| {
            ui.panel(|ui| {
                ui.heading(title.get());
                ui.button("Save");
            })
        };
        t.settle(&mut ui);
        (t.graphics, t.target) = (Some(own_graphics()), None);
        let before = t.snapshot();

        let (gpu, _) = t.graphics.as_ref().expect("just set");
        let lost = Arc::new(AtomicUsize::new(0));
        let count = lost.clone();
        gpu.device.set_device_lost_callback(move |_, _| {
            count.fetch_add(1, Ordering::Relaxed);
        });
        gpu.device.destroy();
        t.resize(320.0, 200.0);
        t.settle(&mut ui);
        t.render();
        let (gpu, _) = t.graphics.as_ref().expect("just set");
        let _ = gpu.device.poll(wgpu::PollType::Poll);
        assert_eq!(lost.load(Ordering::Relaxed), 1);

        t.resize(300.0, 200.0);
        t.settle(&mut ui);
        (t.graphics, t.target) = (Some(own_graphics()), None);
        t.ui.text.upload_again();
        assert!(t.snapshot().pixels() == before.pixels());
        // It goes on with what the new device has, and not with what the old one had.
        for name in ["Titles", "Title", "Other", "Title"] {
            title.set(name);
            t.step(1.0 / 60.0, &mut ui);
            let quick = t.snapshot();
            assert!(difference(&quick, &drawn_anew(&mut t)) <= 1);
        }
    }
}
