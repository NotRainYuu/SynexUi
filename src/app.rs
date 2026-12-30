//! Opens a window and runs the interface in it.

pub(crate) mod release;

pub use release::BackgroundRelease;

use crate::accessibility;
use crate::background::{Background, Transition};
use crate::color::Color;
use crate::geom::{Vec2, vec2};
use crate::id::Id;
use crate::input::{self, CursorIcon, Event, Key, Modifiers, PointerButton};
use crate::intro::Intro;
use crate::render::{Globals, Gpu, GpuError, Renderer};
use crate::text::{FontLoader, TextSystem};
use crate::theme::Scheme;
use crate::ui::{FrameInput, Ui, WindowCommand, WindowState};
use crate::widgets::{Notification, TrayEvent, TraySpec};
use release::{Away, ReleaseClock, Rules, Stage, Step};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};
use winit::application::ApplicationHandler;
use winit::dpi::{LogicalPosition, LogicalSize, PhysicalPosition, PhysicalSize};
use winit::event::{ElementState, Ime, MouseButton, MouseScrollDelta, StartCause, TouchPhase, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{Key as WKey, KeyCode, KeyLocation, NamedKey, PhysicalKey};
use winit::window::{ResizeDirection, Window, WindowAttributes, WindowId, WindowLevel};

/// Why the app could not run.
#[derive(Debug)]
pub enum Error {
    EventLoop(winit::error::EventLoopError),
    Window(winit::error::OsError),
    Surface(wgpu::CreateSurfaceError),
    Gpu(GpuError),
    /// The graphics card cannot draw to this window.
    Unsupported,
}
impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::EventLoop(e) => write!(f, "event loop: {e}"),
            Error::Window(e) => write!(f, "could not open the window: {e}"),
            Error::Surface(e) => write!(f, "could not draw to the window: {e}"),
            Error::Gpu(e) => write!(f, "{e}"),
            Error::Unsupported => write!(f, "the graphics card cannot draw to this window"),
        }
    }
}
impl std::error::Error for Error {}

/// Settings for the window. Start here:
///
/// ```no_run
/// use synex_ui::prelude::*;
///
/// fn main() -> Result<(), synex_ui::Error> {
///     let mut count = 0;
///     App::new("Counter")
///         .background(Background::file("wallpaper.jpg"))
///         .run(move |ui| {
///             Panel::new().show(ui, |ui| {
///                 ui.heading(format!("{count}"));
///                 if ui.button("Add one").clicked() {
///                     count += 1;
///                 }
///             });
///         })
/// }
/// ```
///
/// A window at rest does not call your code. Work on another thread wakes it when it has news:
///
/// ```no_run
/// # use synex_ui::prelude::*;
/// # fn main() -> Result<(), synex_ui::Error> {
/// let (send, news) = std::sync::mpsc::channel();
/// let mut text = String::from("Loading");
/// App::new("Loader")
///     .setup(|ui| {
///         let waker = ui.waker();
///         std::thread::spawn(move || {
///             let _ = send.send(std::fs::read_to_string("notes.txt").unwrap_or_default());
///             waker.wake();
///         });
///     })
///     .run(move |ui| {
///         if let Ok(t) = news.try_recv() {
///             text = t;
///         }
///         ui.label(text.as_str());
///     })
/// # }
/// ```
pub struct App {
    title: String,
    size: Vec2,
    min_size: Option<Vec2>,
    max_size: Option<Vec2>,
    position: Option<Vec2>,
    background: Background,
    scheme: Scheme,
    accent: Option<Color>,
    frameless: bool,
    resizable: bool,
    low_power: bool,
    hidden: bool,
    on_top: bool,
    skip_taskbar: bool,
    release: Rules,
    icon: Option<crate::image_data::Image>,
    intro: Option<Box<Intro>>,
    setup: Option<Box<dyn FnOnce(&mut Ui)>>,
}

impl App {
    pub fn new(title: impl Into<String>) -> Self {
        App {
            title: title.into(),
            size: vec2(1180.0, 760.0),
            min_size: None,
            max_size: None,
            position: None,
            background: Background::default(),
            scheme: Scheme::Auto,
            accent: Some(crate::theme::Theme::DEFAULT_ACCENT),
            frameless: false,
            resizable: true,
            low_power: false,
            hidden: false,
            on_top: false,
            skip_taskbar: false,
            release: release::DEFAULT_RULES,
            icon: None,
            intro: None,
            setup: None,
        }
    }
    /// Initial size in logical pixels.
    pub fn size(mut self, w: f32, h: f32) -> Self {
        self.size = vec2(w, h);
        self
    }
    /// How small the user can make the window. Without this it is 420 x 320, or the initial size
    /// if that is smaller.
    pub fn min_size(mut self, w: f32, h: f32) -> Self {
        self.min_size = Some(vec2(w, h));
        self
    }
    /// How large the user can make the window. Without this there is no limit. It counts for more
    /// than [`min_size`](App::min_size).
    pub fn max_size(mut self, w: f32, h: f32) -> Self {
        self.max_size = Some(vec2(w, h));
        self
    }
    /// Where the window opens, in logical pixels from the top left corner of the main screen. A
    /// place that is on no screen, perhaps because one was unplugged, is left to the system, as it
    /// is without this.
    pub fn position(mut self, x: f32, y: f32) -> Self {
        self.position = Some(vec2(x, y));
        self
    }
    pub fn background(mut self, b: Background) -> Self {
        self.background = b;
        self
    }
    pub fn scheme(mut self, s: Scheme) -> Self {
        self.scheme = s;
        self
    }
    pub fn accent(mut self, c: Color) -> Self {
        self.accent = Some(c);
        self
    }
    /// Take the accent colour from the wallpaper.
    pub fn accent_from_background(mut self) -> Self {
        self.accent = None;
        self
    }
    /// Hide the system title bar. Draw your own with [`TitleBar`](crate::widgets::TitleBar).
    pub fn frameless(mut self) -> Self {
        self.frameless = true;
        self
    }
    pub fn resizable(mut self, on: bool) -> Self {
        self.resizable = on;
        self
    }
    /// Prefer the integrated graphics card to save battery.
    pub fn low_power(mut self) -> Self {
        self.low_power = true;
        self
    }
    /// Start without showing the window, for a program that starts with the system and waits in the
    /// [`Tray`](crate::widgets::Tray). Show it with [`Ui::show_window`]. Before that, the graphics card is not used.
    pub fn start_hidden(mut self) -> Self {
        self.hidden = true;
        self
    }
    /// Keep the window above all others from the beginning. [`Ui::set_always_on_top`] changes it
    /// later, and [`TitleBar::pin_button`](crate::widgets::TitleBar::pin_button) leaves it to the user.
    pub fn always_on_top(mut self, on: bool) -> Self {
        self.on_top = on;
        self
    }
    /// Do not show the window on the taskbar, for a small tool that is reached in another way, such
    /// as a [`Tray`](crate::widgets::Tray). Windows only.
    pub fn skip_taskbar(mut self, on: bool) -> Self {
        self.skip_taskbar = on;
        self
    }
    /// What a [hidden](Ui::hide_window) window gives back, and when. Without this it is
    /// [`BackgroundRelease::Full`] after 8 seconds.
    pub fn background_release(mut self, r: BackgroundRelease) -> Self {
        self.release[0] = r;
        self
    }
    /// The same for a minimised window: [`BackgroundRelease::Light`] after 20 seconds unless you
    /// say something else. One that is on another virtual desktop goes by this as well, but gives
    /// back no more than `Light` would, and not before a minute has passed.
    pub fn minimized_release(mut self, r: BackgroundRelease) -> Self {
        self.release[1] = r;
        self
    }
    /// Picture of the window in its title bar and on the taskbar, and of the
    /// [`Tray`](crate::widgets::Tray) unless that has its own.
    pub fn icon(mut self, img: crate::image_data::Image) -> Self {
        self.icon = Some(img);
        self
    }
    /// Play an opening over the interface when the window appears. The name of the program is enough,
    /// and [`Intro`] has everything that can be changed. Without this there is none, and it costs
    /// nothing.
    pub fn intro(mut self, i: impl Into<Intro>) -> Self {
        self.intro = Some(Box::new(i.into()));
        self
    }
    /// Runs once before the first frame: load fonts, change the theme.
    pub fn setup(mut self, f: impl FnOnce(&mut Ui) + 'static) -> Self {
        self.setup = Some(Box::new(f));
        self
    }

    /// Open the window and call `ui` for every frame until it is closed.
    pub fn run(self, ui: impl FnMut(&mut Ui) + 'static) -> Result<(), Error> {
        let event_loop = EventLoop::with_user_event().build().map_err(Error::EventLoop)?;
        let proxy = event_loop.create_proxy();
        let fonts = FontLoader::start();
        let mut runner = Runner { app: Some((self, fonts)), build: Box::new(ui), live: None, proxy, error: None };
        event_loop.run_app(&mut runner).map_err(Error::EventLoop)?;
        runner.error.map_or(Ok(()), Err)
    }
}

/// What reaches the event loop from other threads.
enum Message {
    /// Something finished in the background, so draw a new frame.
    Wake,
    Accessibility(accesskit_winit::Event),
    #[cfg_attr(not(windows), allow(dead_code))]
    Tray(TrayEvent),
}
impl From<accesskit_winit::Event> for Message {
    fn from(e: accesskit_winit::Event) -> Self {
        Message::Accessibility(e)
    }
}

struct Runner {
    app: Option<(App, FontLoader)>,
    build: Box<dyn FnMut(&mut Ui)>,
    live: Option<Live>,
    proxy: winit::event_loop::EventLoopProxy<Message>,
    error: Option<Error>,
}

/// What draws to the window. An update of the driver or a reset of the graphics card ends all of
/// it, and it has to be opened again.
struct Graphics {
    /// Gone while the window gives back what is as large as itself.
    surface: Option<wgpu::Surface<'static>>,
    config: wgpu::SurfaceConfiguration,
    gpu: Gpu,
    renderer: Renderer,
    /// Set by the graphics driver.
    lost: Arc<AtomicBool>,
}

struct Live {
    window: Arc<Window>,
    graphics: Option<Graphics>,
    /// The connection to the driver. It stays for a while when `graphics` goes.
    driver: Option<wgpu::Instance>,
    low_power: bool,
    /// How often the graphics card was opened again without a picture since, and when to try next.
    tries: u32,
    try_at: Option<Instant>,
    ui: Ui,
    events: Vec<Event>,
    last_frame: Option<Instant>,
    /// The previous frame asked for this one, so real time has passed in motion.
    was_animating: bool,
    /// The next frame follows at once.
    moving: bool,
    wake_at: Option<Instant>,
    /// Refresh rate of the screen in hertz, 0 if unknown, and when it was looked up.
    refresh: Option<(f32, Instant)>,
    /// The last time set by `next_beat`.
    beat: Option<Instant>,
    pointer_on: f32,
    pointer: Vec2,
    cursor: CursorIcon,
    /// The input method is on, for the widget that has focus.
    ime_for: Option<Option<Id>>,
    focused: bool,
    frameless: bool,
    resizable: bool,
    resize_zone: Option<ResizeDirection>,
    shown: bool,
    /// It was hidden, or never shown, on purpose.
    hidden: bool,
    /// It is on another virtual desktop, and when that was last asked.
    elsewhere: bool,
    asked: Option<Instant>,
    /// What to give back while nobody sees it.
    clock: ReleaseClock,
    /// So long the card stays for what floats on the desktop.
    layers_until: Option<Instant>,
    /// The card was opened only for that, and does not have the wallpaper.
    no_wall: bool,
    /// The system knows that it stays above all others.
    on_top: bool,
    /// Bring it to the front with the next picture.
    raise: bool,
    tray: TrayHost,
    /// The windows of what floats on the desktop.
    layers: crate::desktop::Host,
    touch: Option<u64>,
    accessibility: accesskit_winit::Adapter,
    proxy: winit::event_loop::EventLoopProxy<Message>,
    title: String,
}

/// The tray of the system, which is only opened when the interface wants something from it.
#[derive(Default)]
struct TrayHost {
    #[cfg(windows)]
    shell: Option<crate::system::tray::Shell>,
    /// Opening it failed.
    broken: bool,
    now: Option<TraySpec>,
    icon: Option<crate::image_data::Image>,
}

impl TrayHost {
    #[cfg(windows)]
    fn update(&mut self, spec: Option<TraySpec>, notes: Vec<Notification>, proxy: &winit::event_loop::EventLoopProxy<Message>) {
        if spec == self.now && notes.is_empty() || self.broken {
            return;
        }
        if self.shell.is_none() {
            let proxy = proxy.clone();
            self.shell = crate::system::tray::Shell::start(self.icon.clone(), Arc::new(move |e| _ = proxy.send_event(Message::Tray(e))));
            self.broken = self.shell.is_none();
        }
        let Some(shell) = &self.shell else { return };
        if spec != self.now {
            self.now = spec.clone();
            shell.tray(spec);
        }
        notes.into_iter().for_each(|n| shell.notify(n));
    }
    #[cfg(not(windows))]
    fn update(&mut self, _: Option<TraySpec>, _: Vec<Notification>, _: &winit::event_loop::EventLoopProxy<Message>) {}
}

impl ApplicationHandler<Message> for Runner {
    fn resumed(&mut self, el: &ActiveEventLoop) {
        let Some((app, fonts)) = self.app.take() else { return };
        match Live::open(app, fonts, el, self.proxy.clone()) {
            Ok(l) => self.live = Some(l),
            Err(e) => {
                self.error = Some(e);
                el.exit();
            }
        }
        self.frame(el);
    }

    fn user_event(&mut self, el: &ActiveEventLoop, m: Message) {
        let Some(l) = &mut self.live else { return };
        match m {
            // The tree is sent with the next frame.
            Message::Accessibility(e) => {
                if let accesskit_winit::WindowEvent::ActionRequested(r) = e.window_event {
                    l.events.extend(accessibility::act(&mut l.ui, &r));
                }
            }
            Message::Tray(e) => {
                if let TrayEvent::Notification(_) = e {
                    l.raise = true;
                }
                l.ui.tray.events.push(e);
            }
            Message::Wake => {
                // The mouse reports to layers on the desktop up to a thousand times a second.
                if let Some(at) = l.too_soon(Instant::now()) {
                    l.wake_at = Some(l.wake_at.map_or(at, |w| w.min(at)));
                    el.set_control_flow(l.sleep(Instant::now()));
                    return;
                }
            }
        }
        self.redraw(el);
    }

    fn new_events(&mut self, el: &ActiveEventLoop, cause: StartCause) {
        if let (StartCause::ResumeTimeReached { .. }, Some(l)) = (cause, &mut self.live) {
            let now = Instant::now();
            let was = l.elsewhere;
            l.look_elsewhere();
            if was && !l.away() {
                // It is seen again, which the system does not say: what stood still goes on.
                l.window.request_redraw();
            }
            l.give_back(now);
            let card = l.has_card();
            let g = l.graphics.as_mut().filter(|_| card).map(|g| (&g.gpu, &mut g.renderer));
            l.layers.between(&mut l.ui, g, now);
            // It woke up only for this.
            if l.wake_at.is_none_or(|at| at > now) {
                el.set_control_flow(l.sleep(now));
                return;
            }
            l.wake_at = None;
            el.set_control_flow(ControlFlow::Wait);
            self.redraw(el);
        }
    }

    fn window_event(&mut self, el: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        let Some(l) = &mut self.live else { return };
        l.accessibility.process_event(&l.window, &event);
        match event {
            WindowEvent::CloseRequested => {
                l.ui.request_close();
                self.frame(el);
            }
            WindowEvent::Resized(size) => {
                l.resize(size);
                // Draw at once, otherwise the window shows stretched content while resizing.
                self.frame(el);
            }
            WindowEvent::RedrawRequested => self.frame(el),
            WindowEvent::Occluded(false) | WindowEvent::ScaleFactorChanged { .. } => l.window.request_redraw(),
            e => {
                let hover = matches!(e, WindowEvent::CursorMoved { .. }) && !l.ui.is_pointer_down();
                if l.input(e) {
                    match l.after_hover().filter(|_| hover) {
                        Some(at) => {
                            l.wake_at = Some(at);
                            el.set_control_flow(ControlFlow::WaitUntil(at));
                        }
                        None => l.window.request_redraw(),
                    }
                }
            }
        }
    }
}

impl Runner {
    fn frame(&mut self, el: &ActiveEventLoop) {
        if let Some(l) = &mut self.live
            && let Err(e) = l.frame(&mut self.build, el)
        {
            self.error = Some(e);
            el.exit();
        }
        // It was asked to come back, and now there is something to show.
        if let Some(l) = &mut self.live
            && l.raise
            && l.away()
            && !el.exiting()
        {
            (l.hidden, l.elsewhere) = (false, false);
            if l.window.is_minimized() == Some(true) {
                l.window.set_minimized(false);
            }
            // Otherwise it is tried again with the next frame.
            if !l.away() {
                self.frame(el);
            }
        }
    }

    /// Run a frame soon. The system does not ask a window for a picture that nobody sees, but
    /// the program goes on.
    fn redraw(&mut self, el: &ActiveEventLoop) {
        match &self.live {
            Some(l) if l.away() || !l.shown => self.frame(el),
            Some(l) => l.window.request_redraw(),
            None => {}
        }
    }
}

impl Graphics {
    /// `driver` is the connection from the last time, if there is one, and then the one in use.
    fn open(window: &Arc<Window>, low_power: bool, driver: &mut Option<wgpu::Instance>, wake: Arc<dyn Fn() + Send + Sync>) -> Result<Graphics, Error> {
        // A film may be loading another driver at the same moment.
        let one = crate::render::one_driver();
        let power = if low_power { wgpu::PowerPreference::LowPower } else { wgpu::PowerPreference::HighPerformance };
        let open_on = |instance: wgpu::Instance| -> Result<_, Error> {
            let surface = instance.create_surface(window.clone()).map_err(Error::Surface)?;
            let gpu = Gpu::new(&instance, Some(&surface), power).map_err(Error::Gpu)?;
            Ok((surface, gpu, instance))
        };
        let open = |backends| {
            let mut desc = wgpu::InstanceDescriptor::new_without_display_handle();
            desc.backends = backends;
            open_on(wgpu::Instance::new(desc))
        };
        // Something may have happened to the driver meanwhile. Then it is loaded again.
        let known = driver.take().and_then(|i| open_on(i).map_err(|e| log::info!("connecting to the driver again: {e}")).ok());
        // Direct3D 12 needs several seconds to compile shaders the first time, Vulkan does not.
        let (surface, gpu, instance) = match (known, wgpu::Backends::from_env()) {
            (Some(k), _) => k,
            (_, Some(b)) => open(b)?,
            // OpenGL cannot run the shaders.
            (_, None) => open(wgpu::Backends::VULKAN).or_else(|e| {
                log::info!("no Vulkan, trying the other graphics interfaces: {e}");
                open(wgpu::Backends::PRIMARY)
            })?,
        };
        *driver = Some(instance);
        drop(one);
        let lost = Arc::new(AtomicBool::new(false));
        let flag = lost.clone();
        gpu.device.set_device_lost_callback(move |_, _| {
            flag.store(true, Ordering::Relaxed);
            wake();
        });
        let size = window.inner_size();
        let caps = surface.get_capabilities(&gpu.adapter);
        // Colours are already encoded, so the window must not encode them again.
        let format = caps
            .formats
            .iter()
            .copied()
            .find(|f| matches!(f, wgpu::TextureFormat::Bgra8Unorm | wgpu::TextureFormat::Rgba8Unorm))
            .or(caps.formats.iter().copied().find(|f| f.remove_srgb_suffix() == *f))
            .or(caps.formats.first().copied())
            .ok_or(Error::Unsupported)?;
        let mut config =
            surface.get_default_config(&gpu.adapter, size.width.max(1), size.height.max(1)).ok_or(Error::Unsupported)?;
        config.format = format;
        config.present_mode = wgpu::PresentMode::AutoVsync;
        config.desired_maximum_frame_latency = 1;
        surface.configure(&gpu.device, &config);
        let renderer = Renderer::new(&gpu, format);
        Ok(Graphics { surface: Some(surface), config, gpu, renderer, lost })
    }

    /// Get something to draw on again after [`Stage::Light`]. The rest is still there.
    fn surface_again(&mut self, driver: Option<&wgpu::Instance>, window: &Arc<Window>) -> Result<(), String> {
        let driver = driver.ok_or("the connection to the driver is gone")?;
        let surface = driver.create_surface(window.clone()).map_err(|e| e.to_string())?;
        crate::render::checked(&self.gpu.device, || surface.configure(&self.gpu.device, &self.config))?;
        self.surface = Some(surface);
        Ok(())
    }
}

impl Live {
    fn open(app: App, fonts: FontLoader, el: &ActiveEventLoop, proxy: winit::event_loop::EventLoopProxy<Message>) -> Result<Live, Error> {
        let mut attrs: WindowAttributes = Window::default_attributes()
            .with_title(&app.title)
            .with_inner_size(LogicalSize::new(app.size.x, app.size.y))
            .with_resizable(app.resizable)
            .with_decorations(!app.frameless)
            .with_window_level(level(app.on_top))
            // Shown after the first frame, so there is no white flash.
            .with_visible(false);
        let (m, max) = size_limits(app.size, app.min_size, app.max_size);
        attrs = attrs.with_min_inner_size(LogicalSize::new(m.x, m.y));
        if let Some(m) = max {
            attrs = attrs.with_max_inner_size(LogicalSize::new(m.x, m.y));
        }
        if let Some(i) = &app.icon {
            attrs = attrs.with_window_icon(winit::window::Icon::from_rgba(i.pixels().to_vec(), i.width(), i.height()).ok());
        }
        #[cfg(windows)]
        if app.frameless {
            use winit::platform::windows::{CornerPreference, WindowAttributesExtWindows};
            attrs = attrs.with_undecorated_shadow(true).with_corner_preference(CornerPreference::Round);
        }
        #[cfg(windows)]
        if app.skip_taskbar {
            attrs = winit::platform::windows::WindowAttributesExtWindows::with_skip_taskbar(attrs, true);
        }
        let window = Arc::new(el.create_window(attrs).map_err(Error::Window)?);
        if let Some(p) = app.position.filter(|p| p.x.is_finite() && p.y.is_finite()) {
            // The window may have begun on another screen than the one the place is counted from.
            let sf = window.primary_monitor().map_or(window.scale_factor(), |m| m.scale_factor());
            let at: PhysicalPosition<i32> = LogicalPosition::new(p.x, p.y).to_physical(sf);
            let screens = window.available_monitors().map(|m| (m.position(), m.size()));
            if in_reach(at, window.outer_size().width, screens) {
                window.set_outer_position(at);
            }
        }
        // Must exist before the window is shown.
        let accessibility = accesskit_winit::Adapter::with_event_loop_proxy(el, &window, proxy.clone());

        let to_loop = proxy.clone();
        let wake: Arc<dyn Fn() + Send + Sync> = Arc::new(move || {
            // Fails only while the app is shutting down.
            let _ = proxy.send_event(Message::Wake);
        });
        // A window that starts hidden may never need it, unless the app wants it to stay open.
        let mut driver = None;
        let later = app.hidden && release::closes_card(app.release);
        let graphics = if later { None } else { Some(Graphics::open(&window, app.low_power, &mut driver, wake.clone())?) };
        let text = TextSystem::with_fonts(fonts.finish());
        let mut ui = Ui::new(text, true, wake.clone());
        let layers = crate::desktop::Host::new(&mut ui.desktop, handle(&window), wake);
        ui.system_reduced_motion(crate::system::reduced_motion());
        crate::file_dialog::set_owner(&mut ui, window.clone());
        ui.tray.available = cfg!(windows);
        ui.set_scheme(app.scheme);
        ui.set_accent(app.accent);
        ui.set_always_on_top(app.on_top);
        ui.release = app.release;
        ui.set_background_with(app.background, Transition::Fade);
        if let Some(f) = app.setup {
            f(&mut ui);
        }
        if let Some(i) = app.intro {
            ui.open_with(*i, true);
        }
        Ok(Live {
            window,
            graphics,
            driver,
            low_power: app.low_power,
            tries: 0,
            try_at: None,
            ui,
            events: Vec::new(),
            last_frame: None,
            was_animating: false,
            moving: false,
            wake_at: None,
            refresh: None,
            beat: None,
            pointer_on: 0.0,
            pointer: Vec2::ZERO,
            cursor: CursorIcon::Default,
            ime_for: None,
            focused: true,
            frameless: app.frameless,
            resizable: app.resizable,
            resize_zone: None,
            shown: false,
            hidden: app.hidden,
            elsewhere: false,
            asked: None,
            clock: ReleaseClock::default(),
            layers_until: None,
            no_wall: false,
            on_top: app.on_top,
            raise: false,
            tray: TrayHost { icon: app.icon, ..Default::default() },
            layers,
            touch: None,
            accessibility,
            proxy: to_loop,
            title: app.title,
        })
    }

    fn resize(&mut self, size: PhysicalSize<u32>) {
        // The size of a minimised window is not the one it comes back with.
        let real = size.width > 0 && size.height > 0 && !self.is_minimized();
        let Some(g) = self.graphics.as_mut().filter(|_| real) else { return };
        let max = g.gpu.device.limits().max_texture_dimension_2d;
        g.config.width = size.width.min(max);
        g.config.height = size.height.min(max);
        if let Some(s) = &g.surface {
            s.configure(&g.gpu.device, &g.config);
        }
    }

    /// On Windows. A frameless window may keep some of its size when it is minimised.
    fn is_minimized(&self) -> bool {
        cfg!(windows) && self.window.is_minimized() == Some(true)
    }
    /// Why nobody can see the window, if that is so.
    fn why_away(&self) -> Option<Away> {
        let size = self.window.inner_size();
        let minimized = size.width == 0 || size.height == 0 || self.is_minimized();
        match (self.hidden, minimized, self.elsewhere) {
            (true, ..) => Some(Away::Hidden),
            (_, true, _) => Some(Away::Minimized),
            (.., true) => Some(Away::Elsewhere),
            _ => None,
        }
    }
    /// There is nobody to draw for.
    fn away(&self) -> bool {
        self.why_away().is_some()
    }
    /// Whether it is still on another virtual desktop.
    fn look_elsewhere(&mut self) {
        self.elsewhere = self.elsewhere && !self.raise && crate::system::is_elsewhere(&self.window);
    }

    /// Something on the desktop is drawn with the graphics card, or was until just now.
    fn layers_need(&self, now: Instant) -> bool {
        self.layers.shown() || self.layers_until.is_some_and(|at| at > now)
    }
    fn rules(&self, now: Instant) -> Rules {
        if self.layers_need(now) { release::with_layers(self.ui.release) } else { self.ui.release }
    }
    /// Give back what is not needed any more, if it is time.
    fn give_back(&mut self, now: Instant) {
        match self.clock.tick(self.why_away(), self.rules(now), now) {
            Some(Step::Release(stage)) => self.release(stage),
            Some(Step::Driver) => self.driver = None,
            None => {}
        }
    }
    fn release(&mut self, stage: Stage) {
        self.ui.wall.rest();
        if stage >= Stage::Full {
            // What an opening has on the card goes with it.
            if self.graphics.is_some() {
                self.ui.intro = None;
            }
            self.drop_graphics();
            // It did not break, so it may be opened again at any time.
            self.try_at = None;
            self.ui.wall.forget();
        }
        if stage == Stage::Deep {
            self.ui.give_back(true);
            self.events.shrink_to_fit();
        }
        if let Some(g) = &mut self.graphics {
            if stage == Stage::Light {
                // Before the device, and only this way: a surface cannot be told to let go of its pictures.
                g.surface = None;
            }
            let wall = &self.ui.wall;
            g.renderer.release_targets(&g.gpu, |id| wall.only_on_card(id));
            self.ui.text.upload_again();
        }
    }
    /// How long nothing happens.
    fn sleep(&self, now: Instant) -> ControlFlow {
        let release = self.clock.next(self.rules(now)).map(|(_, at)| at);
        // Then there is more to give back.
        let layers = self.layers_until.filter(|at| *at > now && !self.layers.shown() && self.away());
        let at = [self.wake_at, release, layers, self.layers.next(), self.elsewhere.then(|| now + LOOK_AGAIN)].into_iter().flatten().min();
        at.map_or(ControlFlow::Wait, ControlFlow::WaitUntil)
    }

    /// Pixels of the screen for every logical one.
    fn scale(&self) -> f64 {
        self.window.scale_factor() * self.ui.zoom() as f64
    }

    fn logical(&self, x: f64, y: f64) -> Vec2 {
        let s = self.scale();
        vec2((x / s) as f32, (y / s) as f32)
    }

    /// Edge of a frameless window under the pointer.
    fn zone_at(&self, p: Vec2) -> Option<ResizeDirection> {
        if !self.frameless || !self.resizable || self.window.is_maximized() || self.window.fullscreen().is_some() {
            return None;
        }
        let s = self.window.inner_size().to_logical::<f32>(self.scale());
        let b = 6.0;
        let (l, r, t, d) = (p.x < b, p.x > s.width - b, p.y < b, p.y > s.height - b);
        Some(match (l, r, t, d) {
            (true, _, true, _) => ResizeDirection::NorthWest,
            (_, true, true, _) => ResizeDirection::NorthEast,
            (true, _, _, true) => ResizeDirection::SouthWest,
            (_, true, _, true) => ResizeDirection::SouthEast,
            (true, ..) => ResizeDirection::West,
            (_, true, ..) => ResizeDirection::East,
            (_, _, true, _) => ResizeDirection::North,
            (_, _, _, true) => ResizeDirection::South,
            _ => return None,
        })
    }

    /// Translate a window event. Returns whether a new frame is needed.
    fn input(&mut self, e: WindowEvent) -> bool {
        match e {
            WindowEvent::CursorMoved { position, .. } => {
                let p = self.logical(position.x, position.y);
                self.pointer = p;
                let zone = if self.ui.is_pointer_down() { None } else { self.zone_at(p) };
                if zone != self.resize_zone {
                    self.resize_zone = zone;
                    match zone {
                        Some(z) => self.window.set_cursor(winit::window::CursorIcon::from(z)),
                        None => self.window.set_cursor(cursor(self.cursor)),
                    }
                }
                self.events.push(if zone.is_some() { Event::PointerLeft } else { Event::PointerMoved(p) });
            }
            WindowEvent::CursorLeft { .. } => {
                self.resize_zone = None;
                self.events.push(Event::PointerLeft);
            }
            WindowEvent::MouseInput { state, button, .. } => {
                let pressed = state == ElementState::Pressed;
                if let (Some(z), true, MouseButton::Left) = (self.resize_zone, pressed, button) {
                    if let Err(e) = self.window.drag_resize_window(z) {
                        log::warn!("could not start resizing: {e}");
                    }
                    return false;
                }
                let button = match button {
                    MouseButton::Left => PointerButton::Primary,
                    MouseButton::Right => PointerButton::Secondary,
                    MouseButton::Middle => PointerButton::Middle,
                    _ => return false,
                };
                self.events.push(Event::PointerButton { button, pressed });
            }
            WindowEvent::MouseWheel { delta, .. } => {
                let d = match delta {
                    MouseScrollDelta::LineDelta(x, y) => vec2(x, y) * 60.0,
                    MouseScrollDelta::PixelDelta(p) => self.logical(p.x, p.y),
                };
                self.events.push(Event::Wheel(d));
            }
            WindowEvent::Touch(t) => {
                // The first finger acts as the pointer.
                if self.touch.is_some_and(|id| id != t.id) {
                    return false;
                }
                let p = self.logical(t.location.x, t.location.y);
                self.pointer = p;
                let phase = match t.phase {
                    TouchPhase::Started => input::TouchPhase::Started,
                    TouchPhase::Moved => input::TouchPhase::Moved,
                    TouchPhase::Ended => input::TouchPhase::Ended,
                    TouchPhase::Cancelled => input::TouchPhase::Cancelled,
                };
                self.touch = matches!(t.phase, TouchPhase::Started | TouchPhase::Moved).then_some(t.id);
                self.events.push(Event::Touch { phase, at: p });
            }
            WindowEvent::ModifiersChanged(m) => {
                let s = m.state();
                self.events.push(Event::Modifiers(Modifiers {
                    shift: s.shift_key(),
                    ctrl: s.control_key(),
                    alt: s.alt_key(),
                    logo: s.super_key(),
                }));
            }
            WindowEvent::KeyboardInput { event, is_synthetic: false, .. } => {
                let pressed = event.state == ElementState::Pressed;
                if let Some(key) = key(&event) {
                    self.events.push(Event::Key { key, pressed, repeat: event.repeat });
                }
                if let (true, Some(t)) = (pressed, &event.text) {
                    // Ctrl+letter arrives as a control character.
                    let t: String = t.chars().filter(|c| !c.is_control()).collect();
                    if !t.is_empty() {
                        self.events.push(Event::Text(t));
                    }
                }
            }
            WindowEvent::Ime(ime) => self.events.push(match ime {
                Ime::Preedit(text, cursor) => Event::ImePreedit { text, cursor },
                Ime::Commit(t) => Event::ImeCommit(t),
                // Some systems switch off without clearing the composition first.
                Ime::Disabled => Event::ImePreedit { text: String::new(), cursor: None },
                Ime::Enabled => return false,
            }),
            WindowEvent::HoveredFile(p) => self.events.push(Event::FileHovered(p)),
            WindowEvent::HoveredFileCancelled => self.events.push(Event::FileHoverLeft),
            WindowEvent::DroppedFile(p) => self.events.push(Event::FileDropped(p)),
            WindowEvent::Focused(f) => {
                self.focused = f;
                if f {
                    // Perhaps changed in the settings meanwhile.
                    self.ui.system_reduced_motion(crate::system::reduced_motion());
                }
                self.events.push(Event::WindowFocus(f));
            }
            WindowEvent::ThemeChanged(_) => {}
            _ => return false,
        }
        true
    }

    /// Give the graphics card back.
    fn drop_graphics(&mut self) {
        self.layers.forget();
        self.graphics = None;
    }
    fn has_card(&self) -> bool {
        self.graphics.as_ref().is_some_and(|g| !g.lost.load(Ordering::Relaxed))
    }

    /// Open the graphics card if it is not there. Returns whether it is now.
    fn need_graphics(&mut self, el: &ActiveEventLoop) -> Result<bool, Error> {
        if !self.has_card() {
            let now = Instant::now();
            if let Some(at) = self.try_at.filter(|at| now < *at) {
                self.wake(el, at);
                return Ok(false);
            }
            // What an opening has on the card is lost as well. The interface is more important now.
            if self.graphics.is_some() {
                self.ui.intro = None;
                // It may be another driver from now on.
                self.driver = None;
            }
            // The old surface has to be gone before the window gets another one.
            self.drop_graphics();
            self.tries += 1;
            // Reading the wallpaper takes about as long as this, so both happen at the same time.
            // What floats on the desktop has none.
            let away = self.away();
            let pictures = if away { Default::default() } else { self.ui.wall.read_again() };
            let opened = Graphics::open(&self.window, self.low_power, &mut self.driver, self.ui.wake.clone());
            self.ui.wall.have_read(pictures);
            // The driver is away for some seconds while it is being replaced. Do not wait for ever.
            if self.tries > 60 {
                return Err(opened.err().unwrap_or(Error::Unsupported));
            }
            let at = Instant::now() + Duration::from_millis(500);
            self.try_at = Some(at);
            match opened {
                Ok(mut g) => {
                    if away {
                        // It is for the desktop, and nothing that is as large as the window is needed there.
                        g.surface = None;
                        self.clock.opened();
                    }
                    self.graphics = Some(g);
                }
                Err(e) => {
                    log::warn!("the graphics card is gone, trying again: {e}");
                    self.wake(el, at);
                    return Ok(false);
                }
            }
            self.ui.text.upload_again();
            self.no_wall = away;
            if !away {
                self.ui.wall.upload_again();
            }
        }
        Ok(true)
    }

    /// Run a frame at that time, unless there is a reason to do it earlier.
    fn wake(&mut self, el: &ActiveEventLoop, at: Instant) {
        self.wake_at = Some(at);
        el.set_control_flow(ControlFlow::WaitUntil(at));
    }

    /// The next picture of the window, or `None` if there is none at the moment.
    fn next_picture(&mut self, el: &ActiveEventLoop) -> Result<Option<wgpu::SurfaceTexture>, Error> {
        if self.away() {
            return Ok(None);
        }
        // Whatever was given back is made again from here on.
        self.clock = ReleaseClock::default();
        self.ui.wall.wake();
        if let Some(g) = &mut self.graphics
            && g.surface.is_none()
            && let Err(e) = g.surface_again(self.driver.as_ref(), &self.window)
        {
            log::warn!("opening the graphics card again: {e}");
            g.lost.store(true, Ordering::Relaxed);
        }
        if !self.need_graphics(el)? {
            return Ok(None);
        }
        if std::mem::take(&mut self.no_wall) {
            let pictures = self.ui.wall.read_again();
            self.ui.wall.have_read(pictures);
            self.ui.wall.upload_again();
        }
        let Some(g) = &mut self.graphics else { return Ok(None) };
        let Some(surface) = &g.surface else { return Ok(None) };
        use wgpu::CurrentSurfaceTexture as T;
        let picture = match surface.get_current_texture() {
            T::Outdated => {
                surface.configure(&g.gpu.device, &g.config);
                surface.get_current_texture()
            }
            p => p,
        };
        match picture {
            T::Success(t) | T::Suboptimal(t) => {
                self.tries = 0;
                return Ok(Some(t));
            }
            T::Outdated | T::Timeout => {}
            // Drawn again when the window becomes visible.
            T::Occluded => return Ok(None),
            T::Lost | T::Validation => g.lost.store(true, Ordering::Relaxed),
        }
        if self.shown {
            self.window.request_redraw();
        } else {
            // Windows never asks for a picture of a window that is not on the screen yet.
            self.wake(el, Instant::now() + Duration::from_millis(20));
        }
        Ok(None)
    }

    /// When to draw next because the pointer moved, if that is not at once. All that follows it
    /// is a soft light on the glass, for which every second picture of a fast screen is enough.
    /// Whatever moves under the pointer asks for every picture itself.
    fn after_hover(&self) -> Option<Instant> {
        if self.moving {
            return None;
        }
        let (hz, _) = self.refresh?;
        let at = self.last_frame? + hover_beat(hz)?;
        let at = self.wake_at.map_or(at, |w| w.min(at));
        (at > Instant::now()).then_some(at)
    }

    /// When to draw next because of something on the desktop, if that is not at once. Layers are not
    /// drawn more often than this.
    fn too_soon(&self, now: Instant) -> Option<Instant> {
        let at = self.last_frame? + Duration::from_millis(12);
        (at > now && !self.moving && self.layers.shown()).then_some(at)
    }

    /// Refresh rate of the screen in hertz, 0 if unknown.
    fn hertz(&mut self, now: Instant) -> f32 {
        // The window may have moved to another screen.
        if self.refresh.is_none_or(|(_, at)| now - at > Duration::from_secs(2)) {
            let rate = self.window.current_monitor().and_then(|m| m.refresh_rate_millihertz());
            self.refresh = Some((rate.unwrap_or(0) as f32 / 1000.0, now));
        }
        self.refresh.map_or(0.0, |r| r.0)
    }

    /// When to draw next while the only motion is one that never ends. `None` is at once.
    fn next_beat(&mut self, now: Instant) -> Option<Instant> {
        let step = beat(self.hertz(now))?;
        // Frames in between, for the pointer perhaps, do not change the rhythm.
        let at = match self.beat {
            Some(b) if b > now => b,
            Some(b) if b + step > now => b + step,
            _ => now + step,
        };
        self.beat = Some(at);
        Some(at)
    }

    fn frame(&mut self, build: &mut dyn FnMut(&mut Ui), el: &ActiveEventLoop) -> Result<(), Error> {
        self.look_elsewhere();
        let picture = self.next_picture(el)?;
        let away = self.away();
        // Somebody who closes a window that is covered still gets an answer.
        let closing = self.ui.close_pending();
        // So does what floats on the desktop.
        if picture.is_none() && !closing && !away && self.ui.desktop.layers.is_empty() {
            return Ok(());
        }
        self.layers.collect(&mut self.ui.desktop);

        let now = Instant::now();
        // After a pause, motion that starts now starts at its beginning.
        let real = self.last_frame.map_or(0.0, |t| (now - t).as_secs_f32());
        let dt = if away && !self.layers.shown() {
            // Nobody sees the motion, so let it arrive.
            real.min(1.0)
        } else if self.was_animating { real.min(0.05) } else { real.min(1.0 / 60.0) };
        self.last_frame = Some(now);

        let sf = self.scale() as f32;
        // Of the last frame, before anybody zoomed.
        let last = self.ui.window_size() * self.ui.scale_factor();
        let size = self.graphics.as_ref().map_or((last.x as u32, last.y as u32), |g| (g.config.width, g.config.height));
        let input = FrameInput {
            size: vec2(size.0 as f32 / sf, size.1 as f32 / sf),
            sf,
            dt,
            elapsed: real,
            events: std::mem::take(&mut self.events),
            window: WindowState {
                focused: self.focused,
                maximized: self.window.is_maximized(),
                fullscreen: self.window.fullscreen().is_some(),
                frameless: self.frameless,
                hidden: self.hidden,
            },
            away,
        };
        let out = self.ui.frame(input, build);

        // The light around the pointer fades in and out with it.
        let on = if self.ui.pointer().is_some() { 1.0 } else { 0.0 };
        self.pointer_on += (on - self.pointer_on) * (1.0 - (-dt * 10.0).exp());
        let light_moving = (on - self.pointer_on).abs() > 0.004;
        if !light_moving {
            // Below what can be seen. The glass is only drawn again when something about it changes.
            self.pointer_on = on;
        }

        let drawn = picture.is_some();
        if let (Some(picture), Some(g)) = (picture, &mut self.graphics) {
            let globals = globals(&self.ui, size, self.pointer, self.pointer_on);
            let view = picture.texture.create_view(&Default::default());
            if out.release {
                let wall = &self.ui.wall;
                g.renderer.release_targets(&g.gpu, |id| wall.only_on_card(id));
                self.ui.text.upload_again();
            }
            let wall = self.ui.wall.gpu(sf, self.ui.window_size());
            g.renderer.render(&g.gpu, &globals, wall, &self.ui.list, &mut self.ui.text, &view, size);
            self.ui.wall.uploaded();
            while let Some((id, why)) = g.renderer.take_broken() {
                self.ui.wall.broken(id, why);
                self.window.request_redraw();
            }
            crate::intro::draw(&mut self.ui, &g.gpu, &g.renderer, g.config.format, &view, size, sf, false);
            self.window.pre_present_notify();
            g.gpu.queue.present(picture);
        }
        // A window that is hidden may have given back the graphics card.
        let floating = self.ui.desktop.shown();
        if floating && self.need_graphics(el)? && self.try_at.is_none_or(|at| at <= now) {
            // It has worked for a while.
            self.tries = 0;
        }
        let card = self.has_card();
        let g = self.graphics.as_mut().filter(|_| card).map(|g| (&g.gpu, &mut g.renderer));
        self.layers.update(&mut self.ui, g, now);
        if floating {
            self.layers_until = Some(now + LAYERS_STAY);
        }
        if closing && !drawn && !self.hidden && !out.commands.iter().any(|c| matches!(c, WindowCommand::Close | WindowCommand::Hide)) {
            // The app has a question.
            self.window.set_minimized(false);
        }
        if !self.shown && !self.hidden {
            self.shown = true;
            self.window.set_visible(true);
            self.asked = Some(now);
        }
        if self.raise && drawn {
            self.raise = false;
            self.window.focus_window();
            // The system may only be on its way to the desktop of the window.
            self.asked = Some(now);
        }

        // Free of charge unless a screen reader or a similar tool is running.
        let (ui, title) = (&self.ui, &self.title);
        self.accessibility.update_if_active(|| accessibility::tree(ui, title, [0; 2]));

        if out.cursor != self.cursor && self.resize_zone.is_none() {
            self.window.set_cursor(cursor(out.cursor));
        }
        self.cursor = out.cursor;
        let ime_for = out.ime.map(|_| self.ui.focused());
        if ime_for != self.ime_for {
            // Switched off in between, so that a composition does not move on to the next field.
            if self.ime_for.is_some() {
                self.window.set_ime_allowed(false);
            }
            if ime_for.is_some() {
                self.window.set_ime_allowed(true);
            }
            self.ime_for = ime_for;
        }
        if let Some(r) = out.ime {
            let k = sf / self.window.scale_factor() as f32;
            self.window.set_ime_cursor_area(LogicalPosition::new(r.x * k, r.y * k), LogicalSize::new((r.w * k).max(1.0), r.h * k));
        }
        for c in out.commands {
            match c {
                WindowCommand::Close => el.exit(),
                WindowCommand::Show => {
                    // With the next picture, so that an old one does not flash.
                    self.raise = true;
                    self.window.request_redraw();
                }
                WindowCommand::Hide => {
                    self.window.set_visible(false);
                    (self.hidden, self.shown, self.raise) = (true, false, false);
                    // The pointer is somewhere else when it comes back.
                    self.resize_zone = None;
                    self.events.push(Event::PointerLeft);
                }
                WindowCommand::OpenUrl(url) => crate::system::open_url(url),
                WindowCommand::Minimize => self.window.set_minimized(true),
                WindowCommand::ToggleMaximize => self.window.set_maximized(!self.window.is_maximized()),
                WindowCommand::SetFullscreen(on) => {
                    self.window.set_fullscreen(on.then_some(winit::window::Fullscreen::Borderless(None)))
                }
                WindowCommand::SetTitle(t) => {
                    self.window.set_title(&t);
                    self.title = t;
                }
                WindowCommand::StartDrag => {
                    // The system takes over the pointer and never reports the release.
                    self.events.push(Event::PointerButton { button: PointerButton::Primary, pressed: false });
                    if let Err(e) = self.window.drag_window() {
                        log::warn!("could not move the window: {e}");
                    }
                }
            }
        }

        self.tray.update(out.tray, out.notes, &self.proxy);

        let after = |s: f32| now + Duration::from_secs_f32(s.clamp(0.0, 3600.0));
        // Layers are drawn at most every 12 ms, so more frames would be for nothing.
        let floats = self.ui.desktop.repaint.map(|s| after(s.max(1.0 / 80.0)));
        let retry = self.try_at.filter(|at| *at > now && !self.has_card());

        // Only while it can be seen. winit shows a window when it changes this: a hidden one would
        // flash, a minimised one could not come back, and one on another desktop would take the user there.
        if out.on_top != self.on_top && !self.away() {
            self.on_top = out.on_top;
            self.window.set_window_level(level(self.on_top));
        }

        // Something goes on, but perhaps on another virtual desktop. The system does not say so.
        let goes_on = out.repaint.is_some() || out.film.is_some() || light_moving;
        if goes_on && self.shown && !self.raise && !self.away() && self.asked.is_none_or(|at| now - at >= ASK_AGAIN) {
            self.asked = Some(now);
            self.elsewhere = crate::system::is_elsewhere(&self.window);
        }
        match self.why_away().filter(|_| out.release) {
            Some(Away::Elsewhere) => self.release(Stage::Unseen),
            Some(_) if self.layers_need(now) => self.release(Stage::Light),
            Some(_) => {
                self.release(Stage::Deep);
                self.clock.did_all();
            }
            None => {}
        }
        self.give_back(now);
        if self.away() {
            self.was_animating = floats.is_some();
            self.moving = false;
            let next = out.unseen.map(|s| now + rest(s));
            self.wake_at = [next, floats, self.ui.desktop.tidy.map(after), retry].into_iter().flatten().min();
            el.set_control_flow(self.sleep(now));
            return Ok(());
        }
        let repaint = if light_moving { Some(0.0) } else { out.repaint };
        self.was_animating = repaint == Some(0.0);
        self.hertz(now);
        let beat = match out.with_film {
            _ if !out.calm || light_moving => None,
            Some(s) => Some(after(s)),
            None => self.next_beat(now),
        };
        // Without a picture nothing waits for the screen, and frames would follow one another at once.
        self.moving = self.was_animating && beat.is_none() && drawn;
        self.was_animating |= floats.is_some();
        if self.moving {
            self.window.request_redraw();
            return Ok(());
        }
        // A film in the background needs a new picture only as often as it has one.
        let own = if drawn { beat.or(repaint.map(after)) } else { repaint.map(|s| after(s.max(1.0 / 60.0))) };
        self.wake_at = [own, out.film.map(after), floats, out.tidy.map(after), retry].into_iter().flatten().min();
        el.set_control_flow(self.sleep(now));
        Ok(())
    }
}

/// What the system calls the window, on Windows.
fn handle(w: &Window) -> isize {
    use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
    match w.window_handle().map(|h| h.as_raw()) {
        Ok(RawWindowHandle::Win32(h)) => h.hwnd.get(),
        _ => 0,
    }
}

/// How long the graphics card stays for a layer on the desktop after the last one has gone. There
/// is often another one soon, and opening the card takes longer than anybody wants to wait then.
const LAYERS_STAY: Duration = Duration::from_secs(8);
/// How often a window in which something moves asks whether it is on the virtual desktop in use.
const ASK_AGAIN: Duration = Duration::from_secs(1);
/// The same while it is not. So long it may show its last picture when somebody goes there.
const LOOK_AGAIN: Duration = Duration::from_millis(250);

fn level(on_top: bool) -> WindowLevel {
    if on_top { WindowLevel::AlwaysOnTop } else { WindowLevel::Normal }
}

/// The least size of a window, and the largest if there is a limit. winit ends the program when
/// they contradict each other or are no numbers.
fn size_limits(size: Vec2, min: Option<Vec2>, max: Option<Vec2>) -> (Vec2, Option<Vec2>) {
    // One side may have no limit.
    const MOST: f32 = 32_000.0;
    let max = max.map(|m| vec2(m.x.min(MOST).max(1.0), m.y.min(MOST).max(1.0)));
    let most = max.unwrap_or(Vec2::splat(MOST));
    let least = |v: f32, most: f32| if v.is_finite() { v.max(0.0).min(most) } else { 0.0 };
    let m = min.unwrap_or(vec2(420.0, 320.0).min(size));
    (vec2(least(m.x, most.x), least(m.y, most.y)), max)
}

/// Whether enough of the top edge of a window is on a screen, so that it can be seen and moved.
fn in_reach(at: PhysicalPosition<i32>, width: u32, screens: impl IntoIterator<Item = (PhysicalPosition<i32>, PhysicalSize<u32>)>) -> bool {
    const ENOUGH: i64 = 40;
    let (x, y, width) = (at.x as i64, at.y as i64, width as i64);
    screens.into_iter().any(|(p, s)| {
        let (left, top) = (p.x as i64, p.y as i64);
        let seen = (x + width).min(left + s.width as i64) - x.max(left);
        seen >= ENOUGH.min(width) && y >= top - ENOUGH / 2 && y + ENOUGH <= top + s.height as i64
    })
}

/// How long a window that nobody sees waits for its next frame. Nothing in it has to be smooth.
fn rest(secs: f32) -> Duration {
    Duration::from_secs_f32(secs.clamp(0.1, 3600.0))
}

/// Time between two pictures of a motion that goes on for ever, for a screen with this many
/// hertz: every second, third, ... picture of the screen, so that it stays even, but never
/// less than 50 in a second. `None` is every one.
fn beat(hz: f32) -> Option<Duration> {
    let every = (hz / 50.0).floor();
    (every >= 2.0).then(|| Duration::from_secs_f32(every / hz))
}

/// The same for the light that follows the pointer.
fn hover_beat(hz: f32) -> Option<Duration> {
    // A little less, so that the picture after next is not missed.
    (hz >= 100.0).then(|| Duration::from_secs_f32(1.75 / hz))
}

pub(crate) fn globals(ui: &Ui, size: (u32, u32), pointer: Vec2, pointer_on: f32) -> Globals {
    let sf = ui.scale_factor();
    // From the top left; it leans a little with the pointer so edges feel alive.
    let lean = ((pointer.x * sf / size.0.max(1) as f32) - 0.5) * 0.5 * pointer_on;
    let light = vec2(-0.55 + lean, -0.83).normalized();
    Globals {
        size: [size.0 as f32, size.1 as f32],
        sf,
        // Kept small, because 32-bit time gets jerky after a few hours.
        time: (ui.time() % 7200.0) as f32,
        pointer: [pointer.x * sf, pointer.y * sf],
        pointer_on,
        light: [light.x, light.y],
        ..Default::default()
    }
}

fn key(e: &winit::event::KeyEvent) -> Option<Key> {
    use winit::platform::modifier_supplement::KeyEventExtModifierSupplement;
    key_name(e.key_without_modifiers(), &e.logical_key, e.location, e.physical_key)
}

/// `plain` is the key without modifiers, `logical` is what it does at the moment.
fn key_name(plain: WKey, logical: &WKey, location: KeyLocation, physical: PhysicalKey) -> Option<Key> {
    // Without modifiers also means without NumLock: the 7 of the numeric pad would be Home.
    let typed = location == KeyLocation::Numpad && matches!(logical, WKey::Character(_));
    Some(match if typed { logical.clone() } else { plain } {
        WKey::Named(n) => match n {
            NamedKey::Enter => Key::Enter,
            NamedKey::Tab => Key::Tab,
            NamedKey::Space => Key::Space,
            NamedKey::Backspace => Key::Backspace,
            NamedKey::Delete => Key::Delete,
            NamedKey::Escape => Key::Escape,
            NamedKey::ArrowLeft => Key::Left,
            NamedKey::ArrowRight => Key::Right,
            NamedKey::ArrowUp => Key::Up,
            NamedKey::ArrowDown => Key::Down,
            NamedKey::Home => Key::Home,
            NamedKey::End => Key::End,
            NamedKey::PageUp => Key::PageUp,
            NamedKey::PageDown => Key::PageDown,
            NamedKey::ContextMenu => Key::ContextMenu,
            NamedKey::F1 => Key::F(1),
            NamedKey::F2 => Key::F(2),
            NamedKey::F3 => Key::F(3),
            NamedKey::F4 => Key::F(4),
            NamedKey::F5 => Key::F(5),
            NamedKey::F6 => Key::F(6),
            NamedKey::F7 => Key::F(7),
            NamedKey::F8 => Key::F(8),
            NamedKey::F9 => Key::F(9),
            NamedKey::F10 => Key::F(10),
            NamedKey::F11 => Key::F(11),
            NamedKey::F12 => Key::F(12),
            NamedKey::F13 => Key::F(13),
            NamedKey::F14 => Key::F(14),
            NamedKey::F15 => Key::F(15),
            NamedKey::F16 => Key::F(16),
            NamedKey::F17 => Key::F(17),
            NamedKey::F18 => Key::F(18),
            NamedKey::F19 => Key::F(19),
            NamedKey::F20 => Key::F(20),
            NamedKey::F21 => Key::F(21),
            NamedKey::F22 => Key::F(22),
            NamedKey::F23 => Key::F(23),
            NamedKey::F24 => Key::F(24),
            _ => return None,
        },
        WKey::Character(s) => Key::Char(latin(s.chars().next()?.to_lowercase().next()?, physical)),
        _ => return None,
    })
}

/// On keyboards for other scripts, Russian or Greek for example, shortcuts go by the place of
/// the key: Ctrl+C is where a US keyboard has its C. Windows and browsers do the same.
fn latin(c: char, key: PhysicalKey) -> char {
    use KeyCode as K;
    const US: [(K, char); 47] = [
        (K::KeyA, 'a'), (K::KeyB, 'b'), (K::KeyC, 'c'), (K::KeyD, 'd'), (K::KeyE, 'e'), (K::KeyF, 'f'), (K::KeyG, 'g'),
        (K::KeyH, 'h'), (K::KeyI, 'i'), (K::KeyJ, 'j'), (K::KeyK, 'k'), (K::KeyL, 'l'), (K::KeyM, 'm'), (K::KeyN, 'n'),
        (K::KeyO, 'o'), (K::KeyP, 'p'), (K::KeyQ, 'q'), (K::KeyR, 'r'), (K::KeyS, 's'), (K::KeyT, 't'), (K::KeyU, 'u'),
        (K::KeyV, 'v'), (K::KeyW, 'w'), (K::KeyX, 'x'), (K::KeyY, 'y'), (K::KeyZ, 'z'),
        (K::Digit0, '0'), (K::Digit1, '1'), (K::Digit2, '2'), (K::Digit3, '3'), (K::Digit4, '4'),
        (K::Digit5, '5'), (K::Digit6, '6'), (K::Digit7, '7'), (K::Digit8, '8'), (K::Digit9, '9'),
        (K::Comma, ','), (K::Period, '.'), (K::Slash, '/'), (K::Semicolon, ';'), (K::Quote, '\''), (K::Backquote, '`'),
        (K::BracketLeft, '['), (K::BracketRight, ']'), (K::Backslash, '\\'), (K::Minus, '-'), (K::Equal, '='),
    ];
    // Latin letters with accents stay: they are what is printed on the key.
    let other = c >= '\u{250}';
    US.iter().find(|(k, _)| other && key == PhysicalKey::Code(*k)).map_or(c, |(_, c)| *c)
}

fn cursor(c: CursorIcon) -> winit::window::CursorIcon {
    use winit::window::CursorIcon as W;
    match c {
        CursorIcon::Default => W::Default,
        CursorIcon::Pointer => W::Pointer,
        CursorIcon::Text => W::Text,
        CursorIcon::Grab => W::Grab,
        CursorIcon::Grabbing => W::Grabbing,
        CursorIcon::ResizeH => W::EwResize,
        CursorIcon::ResizeV => W::NsResize,
        CursorIcon::NotAllowed => W::NotAllowed,
        CursorIcon::Crosshair => W::Crosshair,
        CursorIcon::Move => W::Move,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_limits_of_a_window_never_contradict_each_other() {
        let size = vec2(1180.0, 760.0);
        assert_eq!(size_limits(size, None, None), (vec2(420.0, 320.0), None));
        assert_eq!(size_limits(vec2(300.0, 200.0), None, None), (vec2(300.0, 200.0), None));
        assert_eq!(size_limits(size, Some(vec2(500.0, 400.0)), None), (vec2(500.0, 400.0), None));
        assert_eq!(size_limits(size, None, Some(vec2(360.0, 900.0))), (vec2(360.0, 320.0), Some(vec2(360.0, 900.0))));
        // The largest size counts.
        assert_eq!(size_limits(size, Some(vec2(800.0, 100.0)), Some(vec2(600.0, 400.0))), (vec2(600.0, 100.0), Some(vec2(600.0, 400.0))));
        let odd = [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, -5.0, 0.0, 1e30, 700.0].map(Vec2::splat);
        for size in odd {
            for min in odd.map(Some).into_iter().chain([None]) {
                for max in odd.map(Some).into_iter().chain([None]) {
                    let (min, max) = size_limits(size, min, max);
                    let max = max.unwrap_or(Vec2::splat(f32::MAX));
                    // What winit does with them.
                    for (v, a, b) in [(size.x, min.x, max.x), (size.y, min.y, max.y)] {
                        assert!(a >= 0.0 && b >= 1.0);
                        _ = v.clamp(a, b);
                    }
                }
            }
        }
    }

    #[test]
    fn a_window_opens_only_where_somebody_can_reach_it() {
        let screens = [(0, 0, 2560, 1440), (-1920, 200, 1920, 1080)].map(|(x, y, w, h)| (PhysicalPosition::new(x, y), PhysicalSize::new(w, h)));
        let ok = |x, y| in_reach(PhysicalPosition::new(x, y), 1200, screens);
        for (x, y) in [(0, 0), (100, 80), (2500, 1300), (-1150, 0), (-1920, 200), (-3000, 700), (-8, -8)] {
            assert!(ok(x, y), "{x} {y}");
        }
        // Next to the screens, above them, below them, and far away.
        for (x, y) in [(2540, 100), (-1180, 100), (-3200, 700), (100, -200), (100, 1430), (i32::MAX, i32::MAX), (i32::MIN, i32::MIN)] {
            assert!(!ok(x, y), "{x} {y}");
        }
        assert!(!in_reach(PhysicalPosition::new(0, 0), 1200, []), "no screen at all");
        assert!(in_reach(PhysicalPosition::new(0, 0), 10, screens), "a tiny window");
    }

    #[test]
    fn endless_motion_takes_every_second_or_third_picture_of_a_fast_screen() {
        let fps = |hz| beat(hz).map_or(hz, |d| 1.0 / d.as_secs_f32()).round();
        for (hz, want) in [(60.0, 60.0), (59.94, 60.0), (75.0, 75.0), (90.0, 90.0), (120.0, 60.0), (144.0, 72.0), (165.0, 55.0), (240.0, 60.0), (360.0, 51.0)] {
            assert_eq!(fps(hz), want, "{hz}");
        }
        assert!(beat(0.0).is_none(), "unknown");
        assert!(hover_beat(0.0).is_none() && hover_beat(60.0).is_none());
        let after = hover_beat(165.0).unwrap().as_secs_f32() * 165.0;
        assert!(after > 1.0 && after < 2.0, "{after}");
    }

    fn character(s: &str) -> WKey {
        WKey::Character(s.into())
    }

    /// What winit reports for the numeric pad, with NumLock on and off.
    #[test]
    fn the_numeric_pad_types_digits_or_moves() {
        let pad = |plain, logical, code| key_name(WKey::Named(plain), &logical, KeyLocation::Numpad, PhysicalKey::Code(code));
        assert_eq!(pad(NamedKey::Home, character("7"), KeyCode::Numpad7), Some(Key::Char('7')));
        assert_eq!(pad(NamedKey::ArrowUp, character("8"), KeyCode::Numpad8), Some(Key::Char('8')));
        assert_eq!(pad(NamedKey::Delete, character("."), KeyCode::NumpadDecimal), Some(Key::Char('.')));
        assert_eq!(pad(NamedKey::Home, WKey::Named(NamedKey::Home), KeyCode::Numpad7), Some(Key::Home));
        assert_eq!(pad(NamedKey::Enter, WKey::Named(NamedKey::Enter), KeyCode::NumpadEnter), Some(Key::Enter));
    }

    #[test]
    fn shortcuts_work_on_keyboards_for_other_scripts() {
        let name = |plain: &str, logical: &str, code| key_name(character(plain), &character(logical), KeyLocation::Standard, PhysicalKey::Code(code));
        assert_eq!(name("\u{441}", "\u{421}", KeyCode::KeyC), Some(Key::Char('c')));
        assert_eq!(name("\u{431}", "\u{431}", KeyCode::Comma), Some(Key::Char(',')));
        assert_eq!(name("\u{6f1}", "\u{6f1}", KeyCode::Digit1), Some(Key::Char('1')));
        // Latin letters go by what is printed on the key: AZERTY, QWERTZ, German.
        assert_eq!(name("a", "A", KeyCode::KeyQ), Some(Key::Char('a')));
        assert_eq!(name("z", "Z", KeyCode::KeyY), Some(Key::Char('z')));
        assert_eq!(name("\u{f6}", "\u{d6}", KeyCode::Semicolon), Some(Key::Char('\u{f6}')));
    }
}
