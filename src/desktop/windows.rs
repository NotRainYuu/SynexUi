//! The windows of Windows that show the layers.

use super::{Desktop, DesktopScreen, LayerState, Screen};
use crate::accessibility;
use crate::geom::vec2;
use crate::id::Id;
use crate::input::{CursorIcon, Event, Key, Modifiers, PointerButton};
use crate::render::{Gpu, Renderer, View};
use crate::ui::Ui;
use std::cell::{Cell, RefCell};
use std::ptr::{null, null_mut};
use std::rc::Rc;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows_sys::Win32::UI::Input::Ime::{
    CFS_POINT, COMPOSITIONFORM, IACE_CHILDREN, IACE_DEFAULT, ImmAssociateContextEx, ImmGetContext, ImmReleaseContext, ImmSetCompositionWindow,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

type Wake = Arc<dyn Fn() + Send + Sync>;

/// How often a layer is drawn at most, and how often it looks whether something has changed
/// behind it: while that goes on, and when it has been quiet.
const PICTURES: Duration = Duration::from_micros(12_000);
const LOOK_SOON: Duration = Duration::from_micros(16_000);
const LOOK_LATER: Duration = Duration::from_millis(100);
/// After so many looks at the same picture it is quiet.
const QUIET: u32 = 40;
/// How long an empty layer keeps its window and its memory.
const KEEP: Duration = Duration::from_secs(10);

/// The screens as they are now.
pub(crate) fn finder(app: isize) -> super::Finder {
    Rc::new(move |want, known| {
        let ask = |m: HMONITOR| {
            let mut i = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
            let (mut dpi, mut same) = (96, 96);
            // SAFETY: both functions fill in what they are given; a screen that is gone makes them fail.
            unsafe {
                if m.is_null() || GetMonitorInfoW(m, &mut i) == 0 {
                    return None;
                }
                GetDpiForMonitor(m, MDT_EFFECTIVE_DPI, &mut dpi, &mut same);
            }
            let side = |r: RECT| [r.left, r.top, (r.right - r.left).max(1), (r.bottom - r.top).max(1)];
            Some(Screen { id: m as isize, area: side(i.rcWork), all: side(i.rcMonitor), sf: dpi.max(48) as f32 / 96.0 })
        };
        // SAFETY: plain questions; the handle of the window is only compared.
        let find = || unsafe {
            let mut p = POINT::default();
            match want {
                DesktopScreen::App => MonitorFromWindow(app as HWND, MONITOR_DEFAULTTOPRIMARY),
                DesktopScreen::Pointer if GetCursorPos(&mut p) != 0 => MonitorFromPoint(p, MONITOR_DEFAULTTOPRIMARY),
                _ => MonitorFromPoint(POINT::default(), MONITOR_DEFAULTTOPRIMARY),
            }
        };
        let screen = known.and_then(|k| ask(k as HMONITOR)).or_else(|| ask(find()));
        screen.unwrap_or(Screen { id: 0, area: [0, 0, 1280, 720], all: [0, 0, 1280, 720], sf: 1.0 })
    })
}

/// What reaches a window, in pixels of the desktop.
enum Input {
    Moved(POINT),
    Other(Event),
}

/// What the window procedure needs. It may run at any time a function of the system is called.
struct Shared {
    input: RefCell<Vec<Input>>,
    /// Somebody was told that there is input.
    told: Cell<bool>,
    wake: Wake,
    /// What catches clicks, in pixels of the window.
    solid: RefCell<Vec<[i32; 4]>>,
    cursor: Cell<CursorIcon>,
    /// The pointer is over it, and the buttons that are held.
    over: Cell<bool>,
    held: Cell<u32>,
    click_through: Cell<bool>,
    /// The pointer passes through at the moment.
    open: Cell<bool>,
    active: Cell<bool>,
    /// A button went down since the last frame.
    pressed: Cell<bool>,
    /// The first half of a character that takes two messages.
    half: Cell<u16>,
}

impl Shared {
    fn push(&self, i: Input) {
        if let Ok(mut all) = self.input.try_borrow_mut() {
            // Only the last place counts, unless something happened on the way.
            if let (Input::Moved(p), Some(Input::Moved(last))) = (&i, all.last_mut()) {
                *last = *p;
            } else {
                all.push(i);
            }
        }
        if !self.told.replace(true) {
            (self.wake)();
        }
    }
    fn event(&self, e: Event) {
        self.push(Input::Other(e));
    }
    fn catches(&self, window: HWND, p: POINT) -> bool {
        let mut r = RECT::default();
        // SAFETY: fills in the rectangle.
        unsafe { GetWindowRect(window, &mut r) };
        let (x, y) = (p.x - r.left, p.y - r.top);
        self.solid.try_borrow().is_ok_and(|s| s.iter().any(|s| x >= s[0] && y >= s[1] && x < s[2] && y < s[3]))
    }
    /// Let the pointer through to the programs below, or catch it again.
    fn set_open(&self, window: HWND, open: bool) {
        if self.open.replace(open) != open {
            // SAFETY: changes one bit of a window that exists.
            unsafe {
                let style = GetWindowLongW(window, GWL_EXSTYLE) as u32;
                let style = if open { style | WS_EX_TRANSPARENT } else { style & !WS_EX_TRANSPARENT };
                SetWindowLongW(window, GWL_EXSTYLE, style as i32);
            }
        }
    }
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

/// In the headers this is part of another chapter, which is not needed otherwise.
const WM_MOUSELEAVE: u32 = 0x02A3;
/// Asks where the pointer is while it passes through, because no message says so then.
const WATCH: usize = 1;

/// SAFETY: called by the system with a window of the class made below. The pointer in it was put
/// there by `Win::new`, and `Win` takes it out before it frees it.
unsafe extern "system" fn procedure(window: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let low = |v: isize| v as i16 as i32;
    unsafe {
        let shared = GetWindowLongPtrW(window, GWLP_USERDATA) as *const Shared;
        let Some(s) = shared.as_ref() else { return DefWindowProcW(window, message, w, l) };
        // In case the answer to this message closes the window.
        let at = || POINT { x: low(l), y: low(l >> 16) };
        let on_screen = || {
            let mut p = at();
            ClientToScreen(window, &mut p);
            p
        };
        let button = |button: PointerButton, bit: u32, pressed: bool| {
            let held = if pressed { s.held.get() | bit } else { s.held.get() & !bit };
            if s.held.replace(held) == 0 && held != 0 {
                SetCapture(window);
            }
            s.pressed.set(pressed || s.pressed.get());
            s.push(Input::Moved(on_screen()));
            s.event(Event::PointerButton { button, pressed });
            if held == 0 {
                ReleaseCapture();
            }
        };
        match message {
            WM_NCHITTEST => {
                if s.held.get() == 0 && (s.click_through.get() || !s.catches(window, at())) {
                    if !s.open.get() {
                        s.set_open(window, true);
                        if !s.click_through.get() {
                            SetTimer(window, WATCH, 15, None);
                        }
                    }
                    return HTTRANSPARENT as LRESULT;
                }
                return HTCLIENT as LRESULT;
            }
            WM_TIMER if w == WATCH => {
                let (mut p, mut r) = (POINT::default(), RECT::default());
                GetCursorPos(&mut p);
                GetWindowRect(window, &mut r);
                let away = p.x < r.left || p.y < r.top || p.x >= r.right || p.y >= r.bottom;
                if away || s.catches(window, p) {
                    KillTimer(window, WATCH);
                    s.set_open(window, s.click_through.get());
                }
                return 0;
            }
            WM_MOUSEACTIVATE => return MA_NOACTIVATE as LRESULT,
            WM_MOUSEMOVE => {
                if !s.over.replace(true) {
                    let mut t = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: window, dwHoverTime: 0 };
                    TrackMouseEvent(&mut t);
                }
                s.push(Input::Moved(on_screen()));
                return 0;
            }
            WM_MOUSELEAVE => {
                s.over.set(false);
                if s.held.get() == 0 {
                    s.event(Event::PointerLeft);
                }
                return 0;
            }
            WM_LBUTTONDOWN | WM_LBUTTONUP => {
                button(PointerButton::Primary, 1, message == WM_LBUTTONDOWN);
                return 0;
            }
            WM_RBUTTONDOWN | WM_RBUTTONUP => {
                button(PointerButton::Secondary, 2, message == WM_RBUTTONDOWN);
                return 0;
            }
            WM_MBUTTONDOWN | WM_MBUTTONUP => {
                button(PointerButton::Middle, 4, message == WM_MBUTTONDOWN);
                return 0;
            }
            WM_CAPTURECHANGED => {
                // Another window has taken the pointer away. That is no click.
                for (bit, button) in [(1, PointerButton::Primary), (2, PointerButton::Secondary), (4, PointerButton::Middle)] {
                    if s.held.get() & bit != 0 {
                        s.event(Event::PointerLeft);
                        s.event(Event::PointerButton { button, pressed: false });
                    }
                }
                s.held.set(0);
                return 0;
            }
            WM_MOUSEWHEEL | WM_MOUSEHWHEEL => {
                let v = low((w >> 16) as isize) as f32 / WHEEL_DELTA as f32 * 60.0;
                s.event(Event::Wheel(if message == WM_MOUSEWHEEL { vec2(0.0, v) } else { vec2(-v, 0.0) }));
                return 0;
            }
            WM_SETCURSOR if low(l) as u32 == HTCLIENT => {
                SetCursor(LoadCursorW(null_mut(), cursor(s.cursor.get())));
                return 1;
            }
            WM_KEYDOWN | WM_SYSKEYDOWN | WM_KEYUP | WM_SYSKEYUP => {
                let pressed = matches!(message, WM_KEYDOWN | WM_SYSKEYDOWN);
                let down = |k: VIRTUAL_KEY| GetKeyState(k as i32) < 0;
                let mods = Modifiers { shift: down(VK_SHIFT), ctrl: down(VK_CONTROL), alt: down(VK_MENU), logo: down(VK_LWIN) || down(VK_RWIN) };
                s.event(Event::Modifiers(mods));
                if let Some(key) = key(w as VIRTUAL_KEY) {
                    s.event(Event::Key { key, pressed, repeat: pressed && l & (1 << 30) != 0 });
                }
                // Alt+F4 closes the window of the program, not a part of it.
                if message == WM_SYSKEYDOWN && w as VIRTUAL_KEY == VK_F4 {
                    return 0;
                }
            }
            WM_CHAR => {
                let unit = w as u16;
                let text = match (s.half.replace(0), unit) {
                    (_, 0xD800..=0xDBFF) => {
                        s.half.set(unit);
                        return 0;
                    }
                    (first @ 1.., _) => String::from_utf16_lossy(&[first, unit]),
                    _ => String::from_utf16_lossy(&[unit]),
                };
                if !text.chars().any(char::is_control) {
                    s.event(Event::Text(text));
                }
                return 0;
            }
            WM_SETFOCUS | WM_KILLFOCUS => {
                let on = message == WM_SETFOCUS;
                s.active.set(on);
                s.event(Event::Modifiers(Modifiers::NONE));
                s.event(Event::WindowFocus(on));
            }
            WM_DISPLAYCHANGE | WM_SETTINGCHANGE if !s.told.replace(true) => (s.wake)(),
            WM_CLOSE => return 0,
            _ => {}
        }
        DefWindowProcW(window, message, w, l)
    }
}

/// The same keys as for the window of the program. What types something comes as text as well.
fn key(v: VIRTUAL_KEY) -> Option<Key> {
    Some(match v {
        VK_RETURN => Key::Enter,
        VK_TAB => Key::Tab,
        VK_SPACE => Key::Space,
        VK_BACK => Key::Backspace,
        VK_DELETE => Key::Delete,
        VK_ESCAPE => Key::Escape,
        VK_LEFT => Key::Left,
        VK_RIGHT => Key::Right,
        VK_UP => Key::Up,
        VK_DOWN => Key::Down,
        VK_HOME => Key::Home,
        VK_END => Key::End,
        VK_PRIOR => Key::PageUp,
        VK_NEXT => Key::PageDown,
        VK_APPS => Key::ContextMenu,
        VK_F1..=VK_F24 => Key::F((v - VK_F1 + 1) as u8),
        VK_0..=VK_9 | VK_A..=VK_Z => Key::Char((v as u8 as char).to_ascii_lowercase()),
        _ => {
            // SAFETY: a plain question. The upper bit marks an accent.
            let c = unsafe { MapVirtualKeyW(v as u32, MAPVK_VK_TO_CHAR) } & 0x7FFF_FFFF;
            char::from_u32(c).filter(|c| *c > ' ').and_then(|c| c.to_lowercase().next()).map(Key::Char)?
        }
    })
}

fn cursor(c: CursorIcon) -> *const u16 {
    match c {
        CursorIcon::Text => IDC_IBEAM,
        CursorIcon::Pointer => IDC_HAND,
        CursorIcon::ResizeH => IDC_SIZEWE,
        CursorIcon::ResizeV => IDC_SIZENS,
        CursorIcon::NotAllowed => IDC_NO,
        CursorIcon::Crosshair => IDC_CROSS,
        CursorIcon::Move | CursorIcon::Grabbing => IDC_SIZEALL,
        CursorIcon::Default | CursorIcon::Grab => IDC_ARROW,
    }
}

/// A picture in memory that Windows can show and draw into.
struct Sheet {
    dc: HDC,
    bitmap: HBITMAP,
    old: HGDIOBJ,
    pixels: *mut u8,
    size: (i32, i32),
}

impl Sheet {
    fn new((w, h): (i32, i32)) -> Option<Sheet> {
        let header = BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: w,
            // From the top down.
            biHeight: -h,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB,
            ..Default::default()
        };
        let info = BITMAPINFO { bmiHeader: header, ..Default::default() };
        let mut pixels = null_mut();
        // SAFETY: `info` describes the picture and lives until the call returns. Whatever was made
        // is freed again when something is missing.
        unsafe {
            let dc = CreateCompatibleDC(null_mut());
            let bitmap = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut pixels, null_mut(), 0);
            if dc.is_null() || bitmap.is_null() || pixels.is_null() {
                DeleteObject(bitmap);
                DeleteDC(dc);
                return None;
            }
            let old = SelectObject(dc, bitmap);
            Some(Sheet { dc, bitmap, old, pixels: pixels.cast(), size: (w, h) })
        }
    }
    fn len(&self) -> usize {
        (self.size.0 * self.size.1 * 4) as usize
    }
    fn bytes(&self) -> &[u8] {
        // SAFETY: the picture has this many bytes and lives as long as `self`. `GdiFlush` waits until
        // Windows has finished drawing into it.
        unsafe {
            GdiFlush();
            std::slice::from_raw_parts(self.pixels, self.len())
        }
    }
    fn write(&mut self, from: &[u8]) {
        let n = self.len().min(from.len());
        // SAFETY: as above, and `&mut self` makes sure that nobody reads it.
        unsafe {
            GdiFlush();
            std::ptr::copy_nonoverlapping(from.as_ptr(), self.pixels, n);
        }
    }
    /// Take a picture of the screen.
    fn look(&mut self, x: i32, y: i32) -> bool {
        // SAFETY: copies pixels between two surfaces that exist.
        unsafe {
            let screen = GetDC(null_mut());
            let ok = BitBlt(self.dc, 0, 0, self.size.0, self.size.1, screen, x, y, SRCCOPY);
            ReleaseDC(null_mut(), screen);
            ok != 0
        }
    }
}

impl Drop for Sheet {
    fn drop(&mut self) {
        // SAFETY: made by `new` and used nowhere else.
        unsafe {
            SelectObject(self.dc, self.old);
            DeleteObject(self.bitmap);
            DeleteDC(self.dc);
        }
    }
}

/// The window of one layer.
/// What screen readers and similar tools want from a layer.
struct Reader {
    adapter: accesskit_windows::SubclassingAdapter,
    asked: Arc<Mutex<Vec<accesskit::ActionRequest>>>,
}

impl Reader {
    /// Before the window is shown for the first time.
    fn new(window: HWND, wake: Wake) -> Reader {
        /// The answer comes with the next frame.
        struct Begin(Wake);
        impl accesskit::ActivationHandler for Begin {
            fn request_initial_tree(&mut self) -> Option<accesskit::TreeUpdate> {
                (self.0)();
                None
            }
        }
        struct Act(Arc<Mutex<Vec<accesskit::ActionRequest>>>, Wake);
        impl accesskit::ActionHandler for Act {
            fn do_action(&mut self, r: accesskit::ActionRequest) {
                if let Ok(mut all) = self.0.lock() {
                    all.push(r);
                }
                (self.1)();
            }
        }
        let asked = Arc::new(Mutex::new(Vec::new()));
        let act = Act(asked.clone(), wake.clone());
        Reader { adapter: accesskit_windows::SubclassingAdapter::new(accesskit_windows::HWND(window), Begin(wake), act), asked }
    }
    /// Free of charge unless such a tool is running.
    fn update(&mut self, l: &LayerState) {
        let [x, y, ..] = l.canvas;
        if let Some(events) = self.adapter.update_if_active(|| accessibility::tree(&l.ui, "", [x, y])) {
            events.raise();
        }
    }
}

struct Win {
    id: Id,
    window: HWND,
    shared: Rc<Shared>,
    reader: Option<Reader>,
    view: Option<View>,
    /// What it shows.
    sheet: Option<Sheet>,
    /// What was behind it the last time, and room for the next look.
    behind: [Option<Sheet>; 2],
    /// Looks that found nothing new.
    quiet: u32,
    look_at: Option<Instant>,
    /// It does not appear in pictures of the screen, so it can look at what is behind.
    unseen: bool,
    on_top: Option<bool>,
    shown: bool,
    /// Where it is on the desktop.
    at: [i32; 4],
    drawn: Option<Instant>,
    /// Its newest state still has to be drawn.
    late: bool,
    /// It wanted the keyboard in the last frame.
    keys: bool,
    /// The window that had the keyboard before.
    before: HWND,
    /// Input methods are welcome.
    ime: bool,
    empty_since: Option<Instant>,
}

impl Win {
    fn new(id: Id, wake: Wake) -> Option<Win> {
        let class = wide("SynexUI layer");
        let title = wide("");
        let shared = Rc::new(Shared {
            input: Default::default(),
            told: Cell::new(false),
            wake: wake.clone(),
            solid: Default::default(),
            cursor: Cell::new(CursorIcon::Default),
            over: Cell::new(false),
            held: Cell::new(0),
            click_through: Cell::new(false),
            open: Cell::new(false),
            active: Cell::new(false),
            pressed: Cell::new(false),
            half: Cell::new(0),
        });
        // SAFETY: the class and the texts live until the calls return. The pointer that the window
        // gets stays valid, because `drop` closes the window first.
        unsafe {
            let module = GetModuleHandleW(null());
            let c = WNDCLASSW { lpfnWndProc: Some(procedure), hInstance: module, lpszClassName: class.as_ptr(), ..Default::default() };
            // Fails when it is there already, which is fine.
            RegisterClassW(&c);
            let style = WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE;
            let window = CreateWindowExW(style, class.as_ptr(), title.as_ptr(), WS_POPUP, 0, 0, 1, 1, null_mut(), null_mut(), module, null());
            if window.is_null() {
                log::warn!("could not open a window on the desktop: {}", std::io::Error::last_os_error());
                return None;
            }
            SetWindowLongPtrW(window, GWLP_USERDATA, Rc::as_ptr(&shared) as _);
            Some(Win {
                id,
                window,
                shared,
                reader: Some(Reader::new(window, wake)),
                view: None,
                sheet: None,
                behind: [None, None],
                quiet: 0,
                look_at: None,
                unseen: false,
                on_top: None,
                shown: false,
                at: [0; 4],
                drawn: None,
                late: false,
                keys: false,
                before: null_mut(),
                ime: true,
                empty_since: None,
            })
        }
    }

    fn hide(&mut self, now: Instant) {
        if self.shown {
            self.shown = false;
            // SAFETY: the window exists.
            unsafe {
                KillTimer(self.window, WATCH);
                ShowWindow(self.window, SW_HIDE);
            }
            self.shared.set_open(self.window, self.shared.click_through.get());
            (self.look_at, self.drawn, self.late) = (None, None, false);
            self.empty_since = Some(now);
        }
        if self.empty_since.is_some_and(|t| now - t >= KEEP) {
            self.rest();
        }
    }
    /// Give back everything large.
    fn rest(&mut self) {
        (self.view, self.sheet, self.behind) = (None, None, [None, None]);
        self.empty_since = None;
    }

    /// Look at what is behind. Returns whether that is something new.
    fn look(&mut self, now: Instant) -> bool {
        let [x, y, w, h] = self.at;
        let [last, next] = &mut self.behind;
        if next.as_ref().is_none_or(|s| s.size != (w, h)) {
            *next = Sheet::new((w, h));
        }
        let Some(n) = next else { return false };
        if !n.look(x, y) {
            // The screen is locked, or asks for a password.
            self.look_at = Some(now + LOOK_LATER);
            return false;
        }
        let new = last.as_ref().is_none_or(|l| l.size != n.size || l.bytes() != n.bytes());
        self.quiet = if new { 0 } else { self.quiet.saturating_add(1) };
        self.look_at = Some(now + if self.quiet < QUIET { LOOK_SOON } else { LOOK_LATER });
        if new {
            std::mem::swap(last, next);
        }
        new
    }

    /// Draw the layer if it looks different, and put the window where it belongs.
    fn draw(&mut self, l: &LayerState, gpu: &Gpu, renderer: &mut Renderer, text: &mut crate::text::TextSystem, now: Instant, looks: bool) {
        let [x, y, ..] = l.screen.area;
        let [cx, cy, w, h] = l.canvas;
        let at = [x + cx, y + cy, w, h];
        let resized = !self.shown || self.at[2..] != at[2..];
        let moved = self.at != at;
        self.at = at;
        let new = looks && self.look(now);
        if !looks {
            (self.behind, self.look_at) = ([None, None], None);
        }
        let view = self.view.get_or_insert_with(|| renderer.new_view(gpu));
        if self.sheet.as_ref().is_none_or(|s| s.size != (w, h)) {
            self.sheet = Sheet::new((w, h));
        }
        let Some(sheet) = &mut self.sheet else { return };
        let behind = self.behind[0].as_ref().filter(|_| new).map(Sheet::bytes);
        let mut fresh = resized;
        l.draw(gpu, renderer, view, text, behind, &mut |pixels| {
            sheet.write(pixels);
            fresh = true;
        });
        let place = POINT { x: at[0], y: at[1] };
        // SAFETY: all pointers are to values that live until the calls return.
        unsafe {
            if fresh {
                let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8 };
                GdiFlush();
                UpdateLayeredWindow(self.window, null_mut(), &place, &SIZE { cx: w, cy: h }, sheet.dc, &POINT::default(), 0, &blend, ULW_ALPHA);
            } else if moved {
                SetWindowPos(self.window, null_mut(), at[0], at[1], 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
            }
        }
        (self.drawn, self.late) = (Some(now), false);
    }

    /// Everything about the window besides its picture.
    fn dress(&mut self, l: &LayerState) {
        let s = &self.shared;
        *s.solid.borrow_mut() = l.solid().iter().map(|r| [r.x.floor(), r.y.floor(), r.right().ceil(), r.bottom().ceil()].map(|v| v as i32)).collect();
        if s.cursor.replace(l.cursor) != l.cursor && (s.over.get() || s.held.get() != 0) {
            // Nobody asks for it while a button is held.
            // SAFETY: a cursor of the system.
            unsafe { SetCursor(LoadCursorW(null_mut(), cursor(l.cursor))) };
        }
        let through = l.click_through();
        if s.click_through.replace(through) != through {
            s.set_open(self.window, through);
        }
        // SAFETY: the window exists, and the structure lives until the call returns.
        unsafe {
            if self.on_top != Some(l.on_top()) || !self.shown && l.on_top() {
                self.on_top = Some(l.on_top());
                let place = if l.on_top() { HWND_TOPMOST } else { HWND_NOTOPMOST };
                SetWindowPos(self.window, place, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
            }
            if !self.shown {
                self.shown = true;
                self.empty_since = None;
                ShowWindow(self.window, SW_SHOWNOACTIVATE);
            }
            // The keyboard stays with the program that has it until somebody has a use for it here.
            let pressed = s.pressed.take();
            let begins = l.keys && !std::mem::replace(&mut self.keys, true);
            let ends = !l.keys && std::mem::replace(&mut self.keys, l.keys);
            if l.keys && !s.active.get() && (begins || pressed) {
                self.before = GetForegroundWindow();
                SetForegroundWindow(self.window);
                SetFocus(self.window);
            }
            if ends && s.active.get() && IsWindowVisible(self.before) != 0 {
                SetForegroundWindow(self.before);
            }
            // Not for passwords and numbers.
            let ime = l.caret.is_some() || !l.ui.is_typing();
            if std::mem::replace(&mut self.ime, ime) != ime {
                ImmAssociateContextEx(self.window, null_mut(), if ime { IACE_DEFAULT } else { IACE_CHILDREN });
            }
            if let Some(c) = l.caret {
                let sf = l.screen.sf;
                let p = POINT { x: (c.x * sf) as i32 - l.canvas[0], y: (c.y * sf) as i32 - l.canvas[1] };
                let context = ImmGetContext(self.window);
                if !context.is_null() {
                    ImmSetCompositionWindow(context, &COMPOSITIONFORM { dwStyle: CFS_POINT, ptCurrentPos: p, rcArea: RECT::default() });
                    ImmReleaseContext(self.window, context);
                }
            }
        }
    }
}

impl Drop for Win {
    fn drop(&mut self) {
        // It has changed the window procedure.
        self.reader = None;
        // SAFETY: after this, the window procedure finds nothing any more, and `shared` can go.
        unsafe {
            SetWindowLongPtrW(self.window, GWLP_USERDATA, 0);
            DestroyWindow(self.window);
        }
    }
}

/// The windows of all layers.
pub(crate) struct Host {
    windows: Vec<Win>,
    wake: Wake,
}

impl Host {
    /// `app` is the window of the program.
    pub fn new(desktop: &mut Desktop, app: isize, wake: Wake) -> Host {
        desktop.finder = Some(finder(app));
        // Before version 2004 of Windows 10, what must not see itself is black in pictures instead.
        desktop.blind = crate::system::windows_build() < 19041;
        Host { windows: Vec::new(), wake }
    }

    /// Hand the input over, before a frame is built.
    pub fn collect(&mut self, d: &mut Desktop) {
        for w in &self.windows {
            let Some(l) = d.layers.iter_mut().find(|l| l.id() == w.id) else { continue };
            w.shared.told.set(false);
            l.active = w.shared.active.get();
            for i in w.shared.input.take() {
                l.events.push(match i {
                    Input::Moved(p) => Event::PointerMoved(l.screen.point(p.x, p.y)),
                    Input::Other(e) => e,
                });
            }
            let asked = w.reader.as_ref().and_then(|r| r.asked.lock().ok().map(|mut a| std::mem::take(&mut *a)));
            for r in asked.unwrap_or_default() {
                let events = accessibility::act(&mut l.ui, &r);
                l.events.extend(events);
            }
        }
    }

    /// Something can be seen on the desktop.
    pub fn shown(&self) -> bool {
        self.windows.iter().any(|w| w.shown)
    }

    /// Bring all windows up to date after a frame. Without the graphics card they only disappear.
    pub fn update(&mut self, ui: &mut Ui, mut graphics: Option<(&Gpu, &mut Renderer)>, now: Instant) {
        let Ui { desktop, text, .. } = ui;
        self.windows.retain(|w| desktop.layers.iter().any(|l| l.id() == w.id));
        for l in &desktop.layers {
            let at = self.windows.iter().position(|w| w.id == l.id());
            if !l.shown {
                at.into_iter().for_each(|i| self.windows[i].hide(now));
                // It may come at any moment, and nobody wants to wait for it then.
                if let Some((gpu, renderer)) = &mut graphics {
                    renderer.prepare_views(gpu);
                }
                continue;
            }
            let i = match at {
                Some(i) => i,
                None => {
                    let Some(w) = Win::new(l.id(), self.wake.clone()) else { continue };
                    self.windows.push(w);
                    self.windows.len() - 1
                }
            };
            let Some((gpu, renderer)) = &mut graphics else { continue };
            let w = &mut self.windows[i];
            let live = l.spec.live && !desktop.blind;
            if live != w.unseen {
                // SAFETY: the window exists.
                let ok = unsafe { SetWindowDisplayAffinity(w.window, if live { WDA_EXCLUDEFROMCAPTURE } else { WDA_NONE }) } != 0;
                w.unseen = live && ok;
                desktop.blind |= live && !ok;
            }
            // Faster screens do not make it look better, only more expensive.
            if w.shown && w.drawn.is_some_and(|t| now - t < PICTURES) {
                w.late = true;
            } else {
                w.draw(l, gpu, renderer, text, now, w.unseen && l.sees());
            }
            w.dress(l);
            if let Some(r) = &mut w.reader {
                r.update(l);
            }
        }
    }

    /// What there is to do between frames: look at what is behind the glass, and draw what
    /// came too early. Returns when to come back.
    pub fn between(&mut self, ui: &mut Ui, graphics: Option<(&Gpu, &mut Renderer)>, now: Instant) -> Option<Instant> {
        let Ui { desktop, text, .. } = ui;
        if let Some((gpu, renderer)) = graphics {
            for w in self.windows.iter_mut().filter(|w| w.shown) {
                let Some(l) = desktop.layers.iter().find(|l| l.id() == w.id) else { continue };
                let due = w.late && w.drawn.is_none_or(|t| now - t >= PICTURES);
                if due || w.look_at.is_some_and(|t| t <= now) {
                    w.draw(l, gpu, renderer, text, now, w.unseen && l.sees());
                }
            }
        }
        for w in &mut self.windows {
            w.hide_if_empty(now);
        }
        self.next()
    }
    /// When to call [`Host::between`].
    pub fn next(&self) -> Option<Instant> {
        let of = |w: &Win| [w.look_at, w.drawn.filter(|_| w.late).map(|t| t + PICTURES), w.empty_since.map(|t| t + KEEP)];
        self.windows.iter().flat_map(of).flatten().min()
    }

    /// The graphics card is gone, or is given back.
    pub fn forget(&mut self) {
        for w in &mut self.windows {
            // Without a time when it was drawn, the next chance is taken at once.
            (w.view, w.behind) = (None, [None, None]);
            (w.look_at, w.drawn, w.late) = (None, None, false);
        }
    }
}

impl Win {
    fn hide_if_empty(&mut self, now: Instant) {
        if !self.shown {
            self.hide(now);
        }
    }
}
