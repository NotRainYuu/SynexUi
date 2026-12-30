//! The notification area of Windows: icon, menu and messages.
//!
//! It lives on a thread of its own, because an open menu keeps its thread busy, and the window
//! should go on moving meanwhile.

use crate::id::Id;
use crate::image_data::Image;
use crate::widgets::{Notification, TrayEntry, TrayEvent, TraySpec, same_picture};
use std::cell::RefCell;
use std::collections::VecDeque;
use std::sync::{Arc, mpsc};
use std::thread::JoinHandle;
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress, LoadLibraryW};
use windows_sys::Win32::UI::Shell::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

enum Order {
    Tray(Option<TraySpec>),
    Notify(Notification),
    Quit,
}

type Send = Arc<dyn Fn(TrayEvent) + std::marker::Send + Sync>;

/// What the icon does.
const FROM_ICON: u32 = WM_APP + 1;
/// Orders are waiting.
const ORDERS: u32 = WM_APP + 2;

pub(crate) struct Shell {
    orders: mpsc::Sender<Order>,
    /// Address of the window that belongs to the thread.
    window: isize,
    thread: Option<JoinHandle<()>>,
}

impl Shell {
    /// `icon` is for when the interface does not choose one.
    pub fn start(icon: Option<Image>, send: Send) -> Option<Shell> {
        let (orders, inbox) = mpsc::channel();
        let (ready, started) = mpsc::channel();
        let thread = std::thread::Builder::new().name("tray".into()).stack_size(256 * 1024).spawn(move || run(inbox, icon, send, ready)).ok()?;
        match started.recv() {
            Ok(window) if window != 0 => Some(Shell { orders, window, thread: Some(thread) }),
            _ => {
                log::warn!("the notification area is not available");
                None
            }
        }
    }
    pub fn tray(&self, spec: Option<TraySpec>) {
        self.order(Order::Tray(spec));
    }
    pub fn notify(&self, n: Notification) {
        self.order(Order::Notify(n));
    }
    fn order(&self, o: Order) {
        if self.orders.send(o).is_ok() {
            // SAFETY: posting to a window that is gone fails and does nothing else.
            unsafe { PostMessageW(self.window as HWND, ORDERS, 0, 0) };
        }
    }
}

impl Drop for Shell {
    /// Takes the icon away, which Windows would leave there until the pointer passes it.
    fn drop(&mut self) {
        self.order(Order::Quit);
        if let Some(t) = self.thread.take() {
            // An open menu would keep the thread. Closing the window ends it.
            // SAFETY: as above.
            unsafe { PostMessageW(self.window as HWND, WM_CANCELMODE, 0, 0) };
            let _ = t.join();
        }
    }
}

/// An icon of Windows, freed when it is dropped.
struct Picture(HICON);
impl Picture {
    fn new(img: &Image, size: i32) -> Option<Picture> {
        let bytes = icon_bytes(&img.resized(size as u32, size as u32));
        // SAFETY: the pointer and the length describe `bytes`, which holds a complete icon.
        let h = unsafe { CreateIconFromResourceEx(bytes.as_ptr(), bytes.len() as u32, 1, 0x0003_0000, size, size, LR_DEFAULTCOLOR) };
        (!h.is_null()).then_some(Picture(h))
    }
}
impl Drop for Picture {
    fn drop(&mut self) {
        // SAFETY: made by `new` and used nowhere else any more.
        unsafe { DestroyIcon(self.0) };
    }
}

/// A picture as it is stored in an .ico file: a header, the rows from the bottom up in BGRA, and
/// a mask that is not needed besides transparency but has to be there.
fn icon_bytes(img: &Image) -> Vec<u8> {
    let (w, h) = (img.width(), img.height());
    let mask = w.div_ceil(32) * 4 * h;
    let mut out = Vec::with_capacity((40 + w * h * 4 + mask) as usize);
    for v in [40, w, h * 2, 1 | 32 << 16, 0, w * h * 4 + mask, 0, 0, 0, 0] {
        out.extend(v.to_le_bytes());
    }
    for row in img.pixels().chunks_exact(w as usize * 4).rev() {
        out.extend(row.chunks_exact(4).flat_map(|p| [p[2], p[1], p[0], p[3]]));
    }
    out.resize(out.len() + mask as usize, 0);
    out
}

struct State {
    window: HWND,
    inbox: mpsc::Receiver<Order>,
    send: Send,
    /// Icon of the program.
    own: Option<Image>,
    spec: Option<TraySpec>,
    small: Option<Picture>,
    /// The icon is there.
    shown: bool,
    /// Messages that have not appeared yet, the one that is on the screen, and its picture.
    waiting: VecDeque<Id>,
    current: Option<Id>,
    big: Option<Picture>,
    /// Windows sends this when the taskbar was started again.
    taskbar_created: u32,
}

thread_local! {
    static STATE: RefCell<Option<State>> = const { RefCell::new(None) };
}

/// Never held while Windows may call back.
fn with<R>(f: impl FnOnce(&mut State) -> R) -> Option<R> {
    STATE.with(|s| s.try_borrow_mut().ok()?.as_mut().map(f))
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

/// Copy a text into a field of fixed size, cut at a character if it is too long.
fn put(field: &mut [u16], s: &str) {
    let room = field.len() - 1;
    let fits = s.encode_utf16().count() <= room;
    let mut n = 0;
    for c in s.chars() {
        if n + c.len_utf16() > room - if fits { 0 } else { 1 } {
            break;
        }
        c.encode_utf16(&mut field[n..]);
        n += c.len_utf16();
    }
    if !fits {
        field[n] = '…' as u16;
        n += 1;
    }
    field[n..].fill(0);
}

fn run(inbox: mpsc::Receiver<Order>, own: Option<Image>, send: Send, ready: mpsc::Sender<isize>) {
    let class = wide("SynexTray");
    // SAFETY: the class name outlives the calls, `message` has the signature Windows expects, and
    // the window is only used on this thread, except for posting to it.
    let window = unsafe {
        let module = GetModuleHandleW(std::ptr::null());
        let c = WNDCLASSW { lpfnWndProc: Some(message), hInstance: module, lpszClassName: class.as_ptr(), ..Default::default() };
        // Fails when it is registered already, which is fine.
        RegisterClassW(&c);
        // Not one for messages only: those do not hear about the taskbar.
        CreateWindowExW(WS_EX_TOOLWINDOW, class.as_ptr(), class.as_ptr(), WS_POPUP, 0, 0, 0, 0, std::ptr::null_mut(), std::ptr::null_mut(), module, std::ptr::null())
    };
    if window.is_null() {
        let _ = ready.send(0);
        return;
    }
    dark_menus();
    // SAFETY: the text ends with a zero.
    let taskbar_created = unsafe { RegisterWindowMessageW(wide("TaskbarCreated").as_ptr()) };
    let state = State { window, inbox, send, own, spec: None, small: None, shown: false, waiting: VecDeque::new(), current: None, big: None, taskbar_created };
    STATE.with(|s| *s.borrow_mut() = Some(state));
    let _ = ready.send(window as isize);
    let mut m = MSG::default();
    // SAFETY: the plain message loop.
    unsafe {
        while GetMessageW(&mut m, std::ptr::null_mut(), 0, 0) > 0 {
            DispatchMessageW(&m);
        }
    }
    STATE.with(|s| *s.borrow_mut() = None);
}

/// Let menus follow the dark look of the system, as the Explorer does. Windows has no official
/// call for it; this one is what browsers and editors use.
fn dark_menus() {
    if super::windows_build() < 18362 {
        return;
    }
    // SAFETY: the function numbers mean this since build 18362, which is checked, and both
    // signatures are the ones of that version.
    unsafe {
        let lib = LoadLibraryW(wide("uxtheme.dll").as_ptr());
        if lib.is_null() {
            return;
        }
        let number = |n: usize| GetProcAddress(lib, n as *const u8);
        if let (Some(set), Some(flush)) = (number(135), number(136)) {
            let set: unsafe extern "system" fn(i32) -> i32 = std::mem::transmute(set);
            let flush: unsafe extern "system" fn() = std::mem::transmute(flush);
            const ALLOW_DARK: i32 = 1;
            set(ALLOW_DARK);
            flush();
        }
    }
}

impl State {
    fn data(&self, flags: u32) -> NOTIFYICONDATAW {
        let mut d = NOTIFYICONDATAW { cbSize: size_of::<NOTIFYICONDATAW>() as u32, hWnd: self.window, uID: 1, uFlags: flags, uCallbackMessage: FROM_ICON, ..Default::default() };
        d.hIcon = self.small.as_ref().map_or(std::ptr::null_mut(), |p| p.0);
        put(&mut d.szTip, self.spec.as_ref().map_or("", |s| &s.tip));
        d
    }
    /// Windows' own size for icons there, at the scale of the screen.
    fn load_small(&mut self) {
        let img = self.spec.as_ref().and_then(|s| s.icon.clone()).or_else(|| self.own.clone());
        // SAFETY: only asks for a number.
        let size = unsafe { GetSystemMetrics(SM_CXSMICON) }.max(16);
        self.small = Some(img.unwrap_or_else(plain)).and_then(|i| Picture::new(&i, size));
    }
    fn add(&mut self) {
        if self.small.is_none() {
            self.load_small();
        }
        let mut d = self.data(NIF_MESSAGE | NIF_ICON | NIF_TIP | NIF_SHOWTIP);
        d.Anonymous.uVersion = NOTIFYICON_VERSION_4;
        // SAFETY: `d` is filled in completely. It fails while the taskbar is not there yet, which
        // announces itself later.
        self.shown = unsafe { Shell_NotifyIconW(NIM_ADD, &d) != 0 && Shell_NotifyIconW(NIM_SETVERSION, &d) != 0 };
    }
    fn remove(&mut self) {
        if std::mem::take(&mut self.shown) {
            // SAFETY: as above.
            unsafe { Shell_NotifyIconW(NIM_DELETE, &self.data(0)) };
        }
    }
    fn tray(&mut self, spec: Option<TraySpec>) {
        let old = std::mem::replace(&mut self.spec, spec);
        let Some(new) = &self.spec else {
            self.small = None;
            // A message on the screen would vanish with it.
            if self.current.is_none() && self.waiting.is_empty() {
                self.remove();
            }
            return;
        };
        let picture = !old.as_ref().is_some_and(|o| same_picture(&o.icon, &new.icon));
        let tip = old.is_none_or(|o| o.tip != new.tip);
        if picture {
            self.load_small();
        }
        if !self.shown {
            self.add();
        } else if picture || tip {
            // SAFETY: as above.
            unsafe { Shell_NotifyIconW(NIM_MODIFY, &self.data(NIF_ICON | NIF_TIP | NIF_SHOWTIP)) };
        }
    }
    fn notify(&mut self, n: Notification) {
        if !self.shown {
            self.add();
        }
        let img = n.icon.clone().or_else(|| self.spec.as_ref().and_then(|s| s.icon.clone())).or_else(|| self.own.clone());
        // SAFETY: only asks for a number.
        let size = unsafe { GetSystemMetrics(SM_CXICON) }.max(32);
        self.big = img.and_then(|i| Picture::new(&i, size));
        let mut d = self.data(NIF_INFO);
        put(&mut d.szInfoTitle, &n.title);
        // Without a text there is no message.
        put(&mut d.szInfo, if n.body.is_empty() { " " } else { &n.body });
        d.dwInfoFlags = NIIF_RESPECT_QUIET_TIME | if n.silent { NIIF_NOSOUND } else { 0 };
        if let Some(p) = &self.big {
            d.dwInfoFlags |= NIIF_USER | NIIF_LARGE_ICON;
            d.hBalloonIcon = p.0;
        }
        // SAFETY: as above, and the picture is kept.
        if unsafe { Shell_NotifyIconW(NIM_MODIFY, &d) } != 0 {
            self.waiting.push_back(n.id);
        } else {
            log::warn!("Windows did not take the notification");
            self.message_over();
        }
    }
    /// The icon that was only there for a message goes away with the last one.
    fn message_over(&mut self) {
        self.current = None;
        if self.spec.is_none() && self.waiting.is_empty() {
            self.remove();
        }
    }
}

/// A round dot, for programs without an icon.
fn plain() -> Image {
    Image::tile(crate::icons::DROP, 64, crate::theme::Theme::DEFAULT_ACCENT)
}

unsafe extern "system" fn message(window: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match msg {
        ORDERS => {
            while let Some(o) = with(|s| s.inbox.try_recv().ok()).flatten() {
                match o {
                    Order::Tray(t) => _ = with(|s| s.tray(t)),
                    Order::Notify(n) => _ = with(|s| s.notify(n)),
                    Order::Quit => {
                        with(|s| s.remove());
                        // SAFETY: it belongs to this thread.
                        unsafe { DestroyWindow(window) };
                        return 0;
                    }
                }
            }
            0
        }
        FROM_ICON => {
            from_icon(window, l as u32 & 0xFFFF, (w as u32 & 0xFFFF) as i16 as i32, (w as u32 >> 16) as i16 as i32);
            0
        }
        WM_DESTROY => {
            // SAFETY: ends the loop of this thread.
            unsafe { PostQuitMessage(0) };
            0
        }
        _ => {
            if with(|s| s.taskbar_created) == Some(msg) && msg != 0 {
                with(|s| {
                    s.shown = false;
                    if s.spec.is_some() {
                        s.add();
                    }
                });
            }
            // SAFETY: what every window does with the rest.
            unsafe { DefWindowProcW(window, msg, w, l) }
        }
    }
}

fn from_icon(window: HWND, what: u32, x: i32, y: i32) {
    // The space bar and Enter send the second one.
    const KEY: u32 = NIN_SELECT | 1;
    let say = |e| {
        if let Some(send) = with(|s| s.send.clone()) {
            send(e);
        }
    };
    match what {
        NIN_SELECT | KEY => say(TrayEvent::Click),
        WM_LBUTTONDBLCLK => say(TrayEvent::DoubleClick),
        WM_CONTEXTMENU => {
            let menu = with(|s| s.spec.as_ref().map(|t| t.menu.clone())).flatten().unwrap_or_default();
            if let Some(id) = open_menu(window, &menu, x, y) {
                say(TrayEvent::Menu(id));
            }
        }
        NIN_BALLOONSHOW => _ = with(|s| s.current = s.waiting.pop_front().or(s.current)),
        NIN_BALLOONUSERCLICK => {
            let id = with(|s| s.current.or_else(|| s.waiting.pop_front())).flatten();
            with(|s| s.message_over());
            if let Some(id) = id {
                say(TrayEvent::Notification(id));
            }
        }
        NIN_BALLOONHIDE | NIN_BALLOONTIMEOUT => _ = with(|s| s.message_over()),
        _ => {}
    }
}

/// Show the menu and wait for a choice.
fn open_menu(window: HWND, entries: &[TrayEntry], x: i32, y: i32) -> Option<Id> {
    let mut ids = Vec::new();
    let menu = build_menu(entries, &mut ids)?;
    // SAFETY: the menu is valid until it is destroyed below, together with those inside of it.
    let chosen = unsafe {
        // Otherwise a click elsewhere would not close it.
        SetForegroundWindow(window);
        let right = GetSystemMetrics(SM_MENUDROPALIGNMENT) != 0;
        let flags = TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON | TPM_BOTTOMALIGN | if right { TPM_RIGHTALIGN } else { TPM_LEFTALIGN };
        let n = TrackPopupMenuEx(menu, flags, x, y, window, std::ptr::null());
        PostMessageW(window, WM_NULL, 0, 0);
        DestroyMenu(menu);
        n
    };
    ids.get((chosen as usize).checked_sub(1)?).copied()
}

/// Items are numbered from 1 in the order of `ids`.
fn build_menu(entries: &[TrayEntry], ids: &mut Vec<Id>) -> Option<HMENU> {
    let shown = entries.len() - entries.iter().rev().take_while(|e| **e == TrayEntry::Separator).count();
    if shown == 0 {
        return None;
    }
    // A single & would mark the next letter.
    let text = |s: &str| wide(&s.replace('&', "&&").replace(['\t', '\n'], " "));
    // SAFETY: every text ends with a zero and lives until the call returns, which copies it.
    unsafe {
        let menu = CreatePopupMenu();
        if menu.is_null() {
            return None;
        }
        for e in &entries[..shown] {
            let grey = |on: &bool| if *on { MF_ENABLED } else { MF_GRAYED };
            match e {
                TrayEntry::Separator => _ = AppendMenuW(menu, MF_SEPARATOR, 0, std::ptr::null()),
                TrayEntry::Submenu { label, enabled, entries } => {
                    if let Some(sub) = build_menu(entries, ids) {
                        AppendMenuW(menu, MF_POPUP | grey(enabled), sub as usize, text(label).as_ptr());
                    }
                }
                TrayEntry::Item { id, label, enabled, checked, bold } => {
                    ids.push(*id);
                    let check = if *checked { MF_CHECKED } else { MF_UNCHECKED };
                    AppendMenuW(menu, MF_STRING | check | grey(enabled), ids.len(), text(label).as_ptr());
                    if *bold {
                        SetMenuDefaultItem(menu, ids.len() as u32, 0);
                    }
                }
            }
        }
        Some(menu)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn texts_are_cut_at_a_character() {
        let read = |f: &[u16]| String::from_utf16(&f[..f.iter().position(|c| *c == 0).unwrap()]).unwrap();
        for (s, want) in [("", ""), ("abc", "abc"), ("1234567", "1234567"), ("12345678", "123456…"), ("12345😀8", "12345…"), ("守卫正在运行的呢", "守卫正在运行…")] {
            let mut f = [7u16; 8];
            put(&mut f, s);
            assert_eq!(read(&f), want);
        }
    }

    #[test]
    fn icons_are_accepted_by_windows() {
        for size in [16, 20, 24, 32, 48] {
            assert!(Picture::new(&plain(), size).is_some(), "{size}");
        }
    }

    #[test]
    fn menus_leave_out_what_is_empty() {
        let item = |s: &str| TrayEntry::Item { id: Id::new(s), label: s.into(), enabled: true, checked: false, bold: true };
        let mut ids = Vec::new();
        let sub = TrayEntry::Submenu { label: "more".into(), enabled: true, entries: vec![item("b")] };
        let menu = build_menu(&[item("a & b"), TrayEntry::Separator, sub, TrayEntry::Separator], &mut ids).unwrap();
        // SAFETY: made above.
        unsafe {
            assert_eq!(GetMenuItemCount(menu), 3);
            DestroyMenu(menu);
        }
        assert_eq!(ids, [Id::new("a & b"), Id::new("b")]);
        assert!(build_menu(&[], &mut ids).is_none());
    }
}
