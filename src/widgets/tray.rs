//! The icon beside the clock with its menu, and messages of the system.

use crate::id::Id;
use crate::image_data::Image;
use crate::ui::Ui;
use std::sync::Arc;

/// One line of the menu, ready for the system.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum TrayEntry {
    Item { id: Id, label: Arc<str>, enabled: bool, checked: bool, bold: bool },
    Submenu { label: Arc<str>, enabled: bool, entries: Vec<TrayEntry> },
    Separator,
}

/// What the interface wants beside the clock in this frame.
#[derive(Clone, Debug, Default)]
pub(crate) struct TraySpec {
    pub tip: Arc<str>,
    pub icon: Option<Image>,
    pub menu: Vec<TrayEntry>,
}
impl PartialEq for TraySpec {
    fn eq(&self, o: &Self) -> bool {
        self.tip == o.tip && self.menu == o.menu && same_picture(&self.icon, &o.icon)
    }
}

/// A picture that is made anew in every frame is still the same one.
pub(crate) fn same_picture(a: &Option<Image>, b: &Option<Image>) -> bool {
    match (a, b) {
        (Some(a), Some(b)) => a == b || (a.width(), a.height()) == (b.width(), b.height()) && a.pixels() == b.pixels(),
        (None, None) => true,
        _ => false,
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum TrayEvent {
    Click,
    DoubleClick,
    Menu(Id),
    Notification(Id),
}

/// Everything about the tray that passes through a frame.
#[derive(Default)]
pub(crate) struct TrayLink {
    /// There is one on this system.
    pub available: bool,
    pub events: Vec<TrayEvent>,
    pub wanted: Option<TraySpec>,
    pub notes: Vec<Notification>,
}

/// An icon beside the clock, in the notification area of the taskbar, for programs that go on
/// while their window is hidden.
///
/// Call it in every frame; when it is not called any more, the icon goes away. The menu is the
/// one of the system, so it also opens while the window is hidden, and the frame function runs
/// when something in it is chosen. Windows only so far: elsewhere nothing is shown and
/// [`TrayResponse::available`] is `false`.
///
/// ```no_run
/// # use synex_ui::prelude::*;
/// # fn demo(ui: &mut Ui, watching: &mut bool) {
/// let tray = Tray::new("My program").symbol(icons::SHIELD, Color::hex(0x0A84FF)).show(ui, |m| {
///     if m.item("Open").bold().clicked() {
///         m.ui().show_window();
///     }
///     m.toggle("Keep watching", watching);
///     m.separator();
///     if m.item("Quit").clicked() {
///         m.ui().window_command(WindowCommand::Close);
///     }
/// });
/// if tray.clicked {
///     ui.show_window();
/// }
/// // The close button only hides the window.
/// if tray.available && ui.close_requested() {
///     ui.keep_open();
///     ui.hide_window();
/// }
/// # }
/// ```
pub struct Tray {
    tip: Arc<str>,
    icon: Option<Image>,
}

/// What happened to the icon beside the clock.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TrayResponse {
    /// The system can show the icon. Without it, do not hide the window: nobody could get it back.
    pub available: bool,
    /// Clicked with the left button. The right one opens the menu.
    pub clicked: bool,
    pub double_clicked: bool,
}

impl Tray {
    /// `tip` is shown when the pointer rests on the icon.
    pub fn new(tip: impl Into<Arc<str>>) -> Self {
        Tray { tip: tip.into(), icon: None }
    }
    /// A square picture, at least 32 pixels wide. Without one it is the
    /// [icon of the window](crate::App::icon).
    pub fn icon(mut self, img: Image) -> Self {
        self.icon = Some(img);
        self
    }
    /// A built-in icon in white on a tile of this colour, see [`Image::tile`].
    pub fn symbol(self, icon: crate::icons::Icon, c: crate::color::Color) -> Self {
        self.icon(Image::tile(icon, 64, c))
    }
    /// Show the icon with this menu for a right click.
    pub fn show(self, ui: &mut Ui, f: impl FnOnce(&mut TrayMenu)) -> TrayResponse {
        let mut entries = Vec::new();
        f(&mut TrayMenu { ui, entries: &mut entries, scope: Id::new("synex-tray") });
        let link = &mut ui.tray;
        link.wanted = Some(TraySpec { tip: self.tip, icon: self.icon, menu: entries });
        TrayResponse {
            available: link.available,
            clicked: link.events.contains(&TrayEvent::Click),
            double_clicked: link.events.contains(&TrayEvent::DoubleClick),
        }
    }
}

/// Fills the menu of a [`Tray`].
pub struct TrayMenu<'a> {
    ui: &'a mut Ui,
    entries: &'a mut Vec<TrayEntry>,
    scope: Id,
}

impl<'a> TrayMenu<'a> {
    fn id_for(&self, label: &str) -> Id {
        let base = self.scope.with(label);
        let mut id = base;
        let taken = |id| self.entries.iter().any(|e| matches!(e, TrayEntry::Item { id: i, .. } if *i == id));
        for n in 1.. {
            if !taken(id) {
                break;
            }
            id = base.with(n);
        }
        id
    }
    /// A command. It is added when you ask whether it was [`clicked`](TrayItem::clicked).
    pub fn item(&mut self, label: impl Into<Arc<str>>) -> TrayItem<'_, 'a> {
        TrayItem { menu: self, label: label.into(), id: None, enabled: true, checked: false, bold: false }
    }
    /// An item with a check mark. Returns whether the user just switched it.
    pub fn toggle(&mut self, label: impl Into<Arc<str>>, on: &mut bool) -> bool {
        let mut i = self.item(label);
        i.checked = *on;
        let hit = i.clicked();
        if hit {
            *on = !*on;
            self.check_last(*on);
        }
        hit
    }
    /// One of several items of which one is chosen. Returns whether the user just chose it.
    pub fn radio<T: PartialEq>(&mut self, label: impl Into<Arc<str>>, value: &mut T, this: T) -> bool {
        let mut i = self.item(label);
        i.checked = *value == this;
        let hit = i.clicked();
        if hit {
            // Those above it still show the old choice until the next frame.
            *value = this;
            self.check_last(true);
            self.ui.request_repaint();
        }
        hit
    }
    fn check_last(&mut self, on: bool) {
        if let Some(TrayEntry::Item { checked, .. }) = self.entries.last_mut() {
            *checked = on;
        }
    }
    /// An item that opens another menu beside it.
    pub fn submenu(&mut self, label: impl Into<Arc<str>>, f: impl FnOnce(&mut TrayMenu)) {
        let label = label.into();
        let mut entries = Vec::new();
        f(&mut TrayMenu { scope: self.scope.with(("in", &label)), ui: self.ui, entries: &mut entries });
        self.entries.push(TrayEntry::Submenu { label, enabled: !entries.is_empty(), entries });
    }
    /// A line between groups. Lines at the start and next to each other are left out.
    pub fn separator(&mut self) {
        if !matches!(self.entries.last(), None | Some(TrayEntry::Separator)) {
            self.entries.push(TrayEntry::Separator);
        }
    }
    /// The interface, for [`Ui::show_window`] and the like.
    pub fn ui(&mut self) -> &mut Ui {
        self.ui
    }
}

/// A command in the menu of a [`Tray`].
#[must_use = "it is added by `clicked`"]
pub struct TrayItem<'m, 'a> {
    menu: &'m mut TrayMenu<'a>,
    label: Arc<str>,
    id: Option<Id>,
    enabled: bool,
    checked: bool,
    bold: bool,
}

impl TrayItem<'_, '_> {
    pub fn enabled(mut self, on: bool) -> Self {
        self.enabled = on;
        self
    }
    /// For the command that a click on the icon runs as well.
    pub fn bold(mut self) -> Self {
        self.bold = true;
        self
    }
    /// A fixed identity for a label that changes while the menu may be open, such as a countdown.
    pub fn id(mut self, id: Id) -> Self {
        self.id = Some(id);
        self
    }
    /// Add it, and tell whether the user chose it.
    pub fn clicked(self) -> bool {
        let id = self.id.unwrap_or_else(|| self.menu.id_for(&self.label));
        self.menu.entries.push(TrayEntry::Item { id, label: self.label, enabled: self.enabled, checked: self.checked, bold: self.bold });
        self.enabled && self.menu.ui.tray.events.contains(&TrayEvent::Menu(id))
    }
}

/// A message of the system that also appears while the window is hidden or behind others. For
/// something inside of the window use [`Toast`](super::Toast).
///
/// Clicking it brings the window to the front. Windows only so far; it shows the name of the
/// program's file above the message, cuts long texts, and stays silent while the user does not
/// want to be disturbed.
///
/// ```no_run
/// # use synex_ui::prelude::*;
/// # fn demo(ui: &mut Ui, finished: bool, page: &mut usize) {
/// if finished {
///     Notification::new("Backup finished").body("1 284 files").id(Id::new("backup")).show(ui);
/// }
/// if ui.notification_clicked(Id::new("backup")) {
///     *page = 2;
/// }
/// # }
/// ```
#[derive(Clone, Debug)]
pub struct Notification {
    pub(crate) id: Id,
    pub(crate) title: Arc<str>,
    pub(crate) body: Arc<str>,
    pub(crate) icon: Option<Image>,
    pub(crate) silent: bool,
}

impl Notification {
    pub fn new(title: impl Into<Arc<str>>) -> Self {
        Notification { id: Id::new("notification"), title: title.into(), body: "".into(), icon: None, silent: false }
    }
    /// The text below the title.
    pub fn body(mut self, s: impl Into<Arc<str>>) -> Self {
        self.body = s.into();
        self
    }
    /// A square picture beside the text. Without one it is the icon of the [`Tray`] or the window.
    pub fn icon(mut self, img: Image) -> Self {
        self.icon = Some(img);
        self
    }
    /// Without a sound.
    pub fn silent(mut self) -> Self {
        self.silent = true;
        self
    }
    /// What [`Ui::notification_clicked`] asks for.
    pub fn id(mut self, id: Id) -> Self {
        self.id = id;
        self
    }
    /// Send it. Call this once, not in every frame. `false` if this system is not supported.
    pub fn show(self, ui: &mut Ui) -> bool {
        let there = ui.tray.available;
        if there {
            ui.tray.notes.push(self);
        }
        there
    }
}

impl Ui {
    /// Send a message of the system, see [`Notification`].
    pub fn notify(&mut self, title: impl Into<Arc<str>>, body: impl Into<Arc<str>>) -> bool {
        Notification::new(title).body(body).show(self)
    }
    /// The user clicked the [`Notification`] with this id. The window comes to the front by itself.
    pub fn notification_clicked(&self, id: Id) -> bool {
        self.tray.events.contains(&TrayEvent::Notification(id))
    }
    /// Take the window off the screen and the taskbar; the program goes on. Only do this while
    /// something can bring it back, such as a [`Tray`]. While it is hidden, nothing is drawn, the
    /// memory of the graphics card is given back after some seconds, and the frame function
    /// runs only for timers, other threads and the tray.
    pub fn hide_window(&mut self) {
        self.window_command(crate::ui::WindowCommand::Hide);
    }
    /// Bring the window to the front, whether it is hidden, minimised or behind others.
    pub fn show_window(&mut self) {
        self.window_command(crate::ui::WindowCommand::Show);
    }
    /// Open a page in the browser, or a letter in the mail program. Only `http`, `https` and
    /// `mailto` addresses are opened, so texts from others cannot start programs.
    pub fn open_url(&mut self, url: impl Into<String>) {
        let url = url.into();
        if is_web(&url) {
            self.window_command(crate::ui::WindowCommand::OpenUrl(url));
        } else {
            log::warn!("not a web address, so it is not opened: {url}");
        }
    }
}

pub(crate) fn is_web(url: &str) -> bool {
    let starts = |s: &str| url.get(..s.len()).is_some_and(|u| u.eq_ignore_ascii_case(s));
    ["https://", "http://", "mailto:"].into_iter().any(starts) && !url.contains(|c: char| c.is_control() || c == '"')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_web_addresses_are_opened() {
        for good in ["https://a.b", "HTTP://a.b/?q=1&x=2#y", "mailto:a@b.c"] {
            assert!(is_web(good), "{good}");
        }
        for bad in ["", "file:///c:/x.exe", "calc.exe", "javascript:1", "https:/a", "https://a\n.b", "https://a\" b", "\u{fe}"] {
            assert!(!is_web(bad), "{bad}");
        }
    }
}
