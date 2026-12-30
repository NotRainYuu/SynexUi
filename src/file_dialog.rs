//! The system's own dialogs for choosing files, and a place to drop files on.
//!
//! Dialogs run on another thread, so the interface keeps moving behind them:
//!
//! ```no_run
//! # use synex_ui::prelude::*;
//! # fn demo(ui: &mut Ui, wallpaper: &mut std::path::PathBuf) {
//! let id = Id::new("pick a wallpaper");
//! if ui.button("Choose…").clicked() {
//!     ui.open_file_dialog(id, FileDialog::images());
//! }
//! if let Some(files) = ui.file_dialog_result(id) {
//!     *wallpaper = files[0].clone();
//! }
//! # }
//! ```

use crate::anim::Spring;
use crate::color::Color;
use crate::geom::{Rect, Vec2, vec2};
use crate::icons::{self, Icon};
use crate::id::Id;
use crate::input::CursorIcon;
use crate::paint::Painter;
use crate::style::{Align, Justify, Style, Styled};
use crate::text::{TextAlign, TextSpec};
use crate::ui::{Node, Response, Role, Semantics, Sense, Ui};
use crate::widgets::{PressMotion, focus_ring, row_scale};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, TryRecvError, channel};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Open,
    Save,
    Folder,
}

/// What to ask the user for. Show it with [`Ui::open_file_dialog`].
#[derive(Clone, Debug, PartialEq)]
pub struct FileDialog {
    kind: Kind,
    many: bool,
    title: Option<String>,
    folder: Option<PathBuf>,
    name: Option<String>,
    filters: Vec<(String, Vec<String>)>,
}

/// Endings of the pictures the library can read.
const PICTURES: [&str; 6] = ["png", "jpg", "jpeg", "webp", "bmp", "gif"];

impl FileDialog {
    fn new(kind: Kind) -> Self {
        FileDialog { kind, many: false, title: None, folder: None, name: None, filters: Vec::new() }
    }
    /// Choose an existing file.
    pub fn open() -> Self {
        FileDialog::new(Kind::Open)
    }
    /// Choose a name and a place to save to. The system asks before replacing a file.
    pub fn save() -> Self {
        FileDialog::new(Kind::Save)
    }
    /// Choose a folder.
    pub fn folder() -> Self {
        FileDialog::new(Kind::Folder)
    }
    /// Choose pictures [`Image::open`](crate::image_data::Image::open) can read, one or several.
    pub fn images() -> Self {
        FileDialog::open().filter("PNG, JPEG, WebP, BMP, GIF", &PICTURES).multiple()
    }
    /// Choose what [`Background::file`](crate::background::Background::file) can show: pictures,
    /// animated pictures, and videos where the system can play them.
    pub fn wallpapers() -> Self {
        if cfg!(not(windows)) {
            return FileDialog::images();
        }
        let all: Vec<&str> = PICTURES.into_iter().chain(crate::film::VIDEOS).collect();
        FileDialog::open().filter("PNG, JPEG, WebP, BMP, GIF, MP4, WebM, …", &all).multiple()
    }
    /// Allow more than one. Has no effect on [`FileDialog::save`].
    pub fn multiple(mut self) -> Self {
        self.many = true;
        self
    }
    pub fn title(mut self, t: impl Into<String>) -> Self {
        self.title = Some(t.into());
        self
    }
    /// Where to start looking. The system decides if there is no such folder.
    pub fn directory(mut self, p: impl Into<PathBuf>) -> Self {
        self.folder = Some(p.into());
        self
    }
    /// Suggested name when saving.
    pub fn file_name(mut self, n: impl Into<String>) -> Self {
        self.name = Some(n.into());
        self
    }
    /// Show only files with one of these endings, given without a dot. Several filters
    /// give the user a choice.
    pub fn filter(mut self, name: impl Into<String>, endings: &[&str]) -> Self {
        self.filters.push((name.into(), endings.iter().map(|e| e.trim_start_matches('.').to_string()).collect()));
        self
    }
    /// Whether a file passes one of the filters. Without filters everything does.
    pub fn accepts(&self, file: &Path) -> bool {
        let end = file.extension().map(|e| e.to_string_lossy());
        self.filters.is_empty()
            || self.filters.iter().flat_map(|f| &f.1).any(|e| e == "*" || end.as_ref().is_some_and(|x| x.eq_ignore_ascii_case(e)))
    }

    fn native(&self, owner: Option<&winit::window::Window>) -> rfd::FileDialog {
        // A zero byte ends the text for the system, and rfd does not expect one.
        let clean = |s: &str| s.replace('\0', "");
        let mut d = rfd::FileDialog::new();
        if let Some(w) = owner {
            d = d.set_parent(w);
        }
        if let Some(t) = &self.title {
            d = d.set_title(clean(t));
        }
        if let Some(p) = self.folder.as_ref().filter(|p| p.is_dir()) {
            d = d.set_directory(p);
        }
        if let Some(n) = &self.name {
            d = d.set_file_name(clean(n));
        }
        for (name, ends) in self.filters.iter().filter(|f| !f.1.is_empty()) {
            let ends: Vec<_> = ends.iter().map(|e| clean(e)).collect();
            d = d.add_filter(clean(name), &ends);
        }
        d
    }
}

/// Files the user chose; `None` when the dialog was cancelled.
type Answer = Option<Vec<PathBuf>>;

struct Open {
    id: Id,
    dialog: FileDialog,
    answer: Receiver<Answer>,
    /// The other end, when a test plays the user.
    reply: Option<Sender<Answer>>,
}

/// All dialogs of a window. Lives in the state of [`Ui`].
#[derive(Default)]
pub(crate) struct FileDialogs {
    /// Nothing may appear on the screen; [`answer`] stands in for the user.
    scripted: bool,
    /// The window dialogs belong to.
    owner: Option<Arc<winit::window::Window>>,
    open: Vec<Open>,
}

fn dialogs<R>(ui: &mut Ui, f: impl FnOnce(&mut FileDialogs) -> R) -> R {
    ui.with_state(Id::new("synex-file-dialogs"), f)
}

/// Let dialogs belong to this window.
pub(crate) fn set_owner(ui: &mut Ui, w: Arc<winit::window::Window>) {
    dialogs(ui, |d| d.owner = Some(w));
}
/// Never show a dialog; wait for [`answer`] instead.
pub(crate) fn script(ui: &mut Ui) {
    dialogs(ui, |d| d.scripted = true);
}
/// The dialog that waits longest.
pub(crate) fn waiting(ui: &mut Ui) -> Option<FileDialog> {
    dialogs(ui, |d| d.open.first().map(|o| o.dialog.clone()))
}
/// Answer the dialog that waits longest. Returns whether there was one.
pub(crate) fn answer(ui: &mut Ui, files: Answer) -> bool {
    dialogs(ui, |d| d.open.first().and_then(|o| o.reply.as_ref()).is_some_and(|r| r.send(files).is_ok()))
}

impl Ui {
    /// Show a file dialog of the system. It runs on another thread; get what the user
    /// chose from [`Ui::file_dialog_result`]. Does nothing while one with this id is open.
    pub fn open_file_dialog(&mut self, id: Id, dialog: FileDialog) {
        let wake = self.wake.clone();
        dialogs(self, |d| {
            if d.open.iter().any(|o| o.id == id) {
                return;
            }
            let (tx, answer) = channel();
            if d.scripted {
                d.open.push(Open { id, dialog, answer, reply: Some(tx) });
                return;
            }
            let (native, kind, many) = (dialog.native(d.owner.as_deref()), dialog.kind, dialog.many);
            d.open.push(Open { id, dialog, answer, reply: None });
            std::thread::spawn(move || {
                let one = |p: Option<PathBuf>| p.map(|p| vec![p]);
                let files = match (kind, many) {
                    (Kind::Open, false) => one(native.pick_file()),
                    (Kind::Open, true) => native.pick_files(),
                    (Kind::Folder, false) => one(native.pick_folder()),
                    (Kind::Folder, true) => native.pick_folders(),
                    (Kind::Save, _) => one(native.save_file()),
                };
                // Fails only when the app is gone.
                let _ = tx.send(files);
                wake();
            });
        })
    }
    /// What the user chose, once, in the first frame after the dialog closed. The list is
    /// never empty: `None` also means that the dialog was cancelled or is still open.
    pub fn file_dialog_result(&mut self, id: Id) -> Option<Vec<PathBuf>> {
        dialogs(self, |d| {
            let i = d.open.iter().position(|o| o.id == id)?;
            let files = match d.open[i].answer.try_recv() {
                Err(TryRecvError::Empty) => return None,
                Ok(a) => a,
                Err(TryRecvError::Disconnected) => None,
            };
            d.open.remove(i);
            files.filter(|f| !f.is_empty())
        })
    }
    /// The dialog with this id is on the screen, or its result has not been fetched yet.
    pub fn file_dialog_open(&mut self, id: Id) -> bool {
        dialogs(self, |d| d.open.iter().any(|o| o.id == id))
    }
}

/// Words a [`DropZone`] uses unless you give it your own. Part of [`Locale`](crate::widgets::Locale).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DropText {
    pub title: &'static str,
    pub hint: &'static str,
    /// Shown while files are held over the window.
    pub release: &'static str,
    /// Shown after a file of the wrong kind was dropped.
    pub rejected: &'static str,
}

impl DropText {
    pub const ENGLISH: DropText = DropText {
        title: "Drop files here",
        hint: "or click to choose them",
        release: "Let go to add them",
        rejected: "This kind of file does not work here",
    };
    pub const CHINESE: DropText = DropText {
        title: "把文件拖到这里",
        hint: "或者点击选择",
        release: "松开即可添加",
        rejected: "这里不支持这种文件",
    };
}

/// What happened to a [`DropZone`].
#[derive(Clone, Debug)]
pub struct DropZoneResponse {
    pub response: Response,
    /// Files that were dropped or chosen in this frame.
    pub files: Vec<PathBuf>,
}

#[derive(Clone, Copy, Default)]
struct DropZoneState {
    /// How far the dashes have travelled.
    phase: f32,
    rejected_at: Option<f64>,
}

/// Seconds the message about a wrong file stays.
const REJECTED: f64 = 2.4;

/// A dashed area for dropping files on. A click opens a file dialog.
///
/// The system does not tell where over the window files are held, so files dropped
/// anywhere on the window count.
///
/// ```no_run
/// # use synex_ui::prelude::*;
/// # fn demo(ui: &mut Ui) {
/// let drop = DropZone::new().dialog(FileDialog::images()).show(ui);
/// for file in drop.files {
///     println!("{}", file.display());
/// }
/// # }
/// ```
pub struct DropZone {
    title: Option<Arc<str>>,
    hint: Option<Arc<str>>,
    icon: Icon,
    dialog: FileDialog,
    enabled: bool,
    id: Option<Id>,
    style: Style,
}

impl Styled for DropZone {
    fn style_mut(&mut self) -> &mut Style {
        &mut self.style
    }
}

impl Default for DropZone {
    fn default() -> Self {
        DropZone::new()
    }
}

impl DropZone {
    pub fn new() -> Self {
        DropZone {
            title: None,
            hint: None,
            icon: icons::UPLOAD,
            dialog: FileDialog::open().multiple(),
            enabled: true,
            id: None,
            style: Style::column().padding((20.0, 22.0)).gap(3.0).min_height(136.0).align(Align::Center).justify(Justify::Center).designed(),
        }
    }
    pub fn title(mut self, t: impl Into<Arc<str>>) -> Self {
        self.title = Some(t.into());
        self
    }
    pub fn hint(mut self, t: impl Into<Arc<str>>) -> Self {
        self.hint = Some(t.into());
        self
    }
    pub fn icon(mut self, i: Icon) -> Self {
        self.icon = i;
        self
    }
    /// The dialog a click opens. Its filters also apply to dropped files, and without `multiple`
    /// only the first file counts. Unless set it takes all files, any number of them.
    pub fn dialog(mut self, d: FileDialog) -> Self {
        self.dialog = d;
        self
    }
    pub fn id(mut self, id: Id) -> Self {
        self.id = Some(id);
        self
    }

    /// A disabled one is shown faintly and takes nothing.
    pub fn enabled(mut self, on: bool) -> Self {
        self.enabled = on;
        self
    }

    pub fn show(mut self, ui: &mut Ui) -> DropZoneResponse {
        crate::widgets::dressed!(self, ui, show());
        if !self.enabled {
            return ui.disabled(true, |ui| self.enabled(true).show(ui));
        }
        let id = self.id.unwrap_or_else(|| ui.make_id("drop-zone"));
        let t = ui.theme();
        let words = ui.locale().drop;
        let mut resp = ui.interact(id, Sense::CLICK);
        if resp.hovered {
            ui.set_cursor(CursorIcon::Pointer);
        }
        if resp.clicked {
            ui.open_file_dialog(id, self.dialog.clone());
        }
        let mut files = ui.file_dialog_result(id).unwrap_or_default();
        let mut s: DropZoneState = ui.state(id);
        if ui.is_enabled() && !ui.dropped_files().is_empty() {
            let (good, bad): (Vec<_>, Vec<_>) = ui.dropped_files().iter().cloned().partition(|f| self.dialog.accepts(f));
            if good.is_empty() && !bad.is_empty() {
                s.rejected_at = Some(ui.time());
                ui.impulse(id.with("shake"), 900.0);
            }
            files.extend(good);
        }
        if !self.dialog.many {
            files.truncate(1);
        }
        if !files.is_empty() {
            resp.changed = true;
            s.rejected_at = None;
            ui.impulse(id.with("scale"), 1.1);
        }

        let over = ui.files_hovering() && resp.enabled;
        let left = s.rejected_at.map_or(0.0, |at| REJECTED - (ui.time() - at));
        let rejected = left > 0.0 && !over;
        if rejected {
            ui.request_repaint_after(left as f32 + 0.01);
        }
        let title: Arc<str> = match (rejected, over) {
            (true, _) => words.rejected.into(),
            (_, true) => words.release.into(),
            _ => self.title.unwrap_or_else(|| words.title.into()),
        };
        let hint = self.hint.unwrap_or_else(|| words.hint.into());
        ui.describe(id, Semantics::new(Role::Button, &*title).value(&*hint));

        let m = PressMotion::new(ui, &resp);
        let o = ui.animate_bool(id.with("over"), over, Spring::SNAPPY);
        let no = ui.animate_bool(id.with("no"), rejected, Spring::SMOOTH).clamp(0.0, 1.0);
        let shake = ui.animate(id.with("shake"), 0.0, Spring::new(0.16, 0.22));
        // The dashes walk while a file is held above them. Under a mere pointer they take one
        // step and rest, so that a pointer left there costs nothing.
        let step = ui.animate(id.with("step"), if resp.hovered { 22.0 } else { 0.0 }, Spring::SMOOTH);
        let speed = ui.animate(id.with("speed"), if over { 46.0 } else { 0.0 }, Spring::SMOOTH);
        if !ui.reduced_motion() && speed.abs() > 0.2 {
            s.phase = (s.phase + speed * ui.dt()) % 1.0e4;
            ui.request_repaint();
        }
        ui.set_state(id, s);

        let o1 = o.clamp(0.0, 1.0);
        let line = t.text_tertiary.lerp(t.text_secondary, m.hover).lerp(t.focus, o1).lerp(t.danger, no);
        let fill = t.fill.fade(0.45 + 0.55 * m.hover).lerp(t.accent.with_alpha(0.20), o1);
        let (radius, phase, ring) = (t.radius_lg, s.phase + step, resp.focus_visible.then_some(t.focus));
        let k = row_scale(ui);
        let node = Node::new(id, self.style.scaled(k))
            .scale(m.scale + 0.012 * o)
            .offset(vec2(shake.clamp(-12.0, 12.0), 0.0))
            .paint(move |p, r| {
                p.rect(r, radius, fill);
                dashed_outline(p, r.expand(-0.75), radius, 1.5, phase, line);
                if let Some(c) = ring {
                    focus_ring(p, r, radius, c);
                }
            });
        ui.add(node, |ui| {
            let badge = ui.make_id("badge");
            let glyph = if rejected { icons::WARNING } else { self.icon };
            let back = t.fill_hover.lerp(t.accent, o1).lerp(t.danger, no);
            let front = t.text.lerp(t.on_accent, o1).lerp(Color::WHITE, no);
            let lift = vec2(0.0, -5.0 * o - 1.5 * m.hover) * k;
            ui.leaf(Node::new(badge, Style::row().size(44.0 * k, 44.0 * k).margin((0.0, 0.0, 0.0, 9.0 * k)).shrink(0.0)).offset(lift).scale(1.0 + 0.10 * o).paint(
                move |p, r| {
                    p.rect(r, r.w * 0.5, back);
                    p.icon(glyph, r.centered_square(21.0 * k), front);
                },
            ));
            for (key, text, font, color) in [
                ("title", title, &t.body_strong, t.text.lerp(t.danger, 0.35 * no)),
                ("hint", hint, &t.caption, t.text_secondary),
            ] {
                let id = ui.make_id(key);
                let mut spec = TextSpec::new(text, font.clone()).align(TextAlign::Center).wrap();
                spec.max_lines = Some(2);
                ui.text_node(id, Style::column(), spec, color);
            }
        });
        DropZoneResponse { response: resp, files }
    }
}

/// A dashed line along a rounded rectangle. `phase` moves the dashes, in pixels.
pub(crate) fn dashed_outline(p: &mut Painter, r: Rect, radius: f32, width: f32, phase: f32, color: Color) {
    if r.w < 4.0 || r.h < 4.0 || color.a <= 0.0 || !p.is_visible(r) {
        return;
    }
    let path = rounded_path(r, radius);
    let mut at = Vec::with_capacity(path.len());
    let mut length = 0.0;
    for (i, q) in path.iter().enumerate() {
        if i > 0 {
            length += q.distance(path[i - 1]);
        }
        at.push(length);
    }
    // A whole number of dashes, so that there is no seam.
    let n = (length / 11.0).round().clamp(4.0, 600.0);
    let step = length / n;
    let dash = step * 0.56;
    let point = |s: f32| {
        let i = at.partition_point(|v| *v < s).clamp(1, path.len() - 1);
        path[i - 1].lerp(path[i], (s - at[i - 1]) / (at[i] - at[i - 1]).max(1e-4))
    };
    let mut piece = Vec::with_capacity(8);
    for i in 0..n as usize {
        let a = (i as f32 * step + phase).rem_euclid(length);
        let b = a + dash;
        piece.clear();
        piece.push(point(a));
        for (lap, end) in [(0.0, b.min(length)), (length, b)] {
            piece.extend(path.iter().zip(&at).filter(|(_, s)| **s + lap > a && **s + lap < end).map(|(q, _)| *q));
        }
        piece.push(point(if b > length { b - length } else { b }));
        if let [a, b] = piece[..] {
            p.line(a, b, width, color);
        } else {
            p.polyline(&piece, width, color);
        }
    }
}

/// Points around a rounded rectangle, with the same soft corners as every other shape.
fn rounded_path(r: Rect, radius: f32) -> Vec<Vec2> {
    let m = r.w.min(r.h) * 0.5;
    let k = (1.0 - radius / m).clamp(0.0, 1.0);
    let c = (radius * (1.0 + 0.22 * k)).clamp(0.0, m);
    let n = 2.0 + 0.75 * k;
    const STEPS: usize = 14;
    let mut out = Vec::with_capacity(STEPS * 4 + 5);
    for (corner, (sx, sy)) in [(1.0, -1.0), (1.0, 1.0), (-1.0, 1.0), (-1.0, -1.0)].into_iter().enumerate() {
        let o = r.center() + vec2(sx * (r.w * 0.5 - c), sy * (r.h * 0.5 - c));
        for i in 0..=STEPS {
            // Clockwise from the top edge; every other corner runs the other way.
            let i = if corner % 2 == 0 { STEPS - i } else { i };
            let a = i as f32 / STEPS as f32 * std::f32::consts::FRAC_PI_2;
            let q = vec2(a.cos().max(0.0).powf(2.0 / n), a.sin().max(0.0).powf(2.0 / n)) * c;
            out.push(o + vec2(sx * q.x, sy * q.y));
        }
    }
    out.extend(out.first().copied());
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::rect;

    #[test]
    fn filters_ignore_case_and_dots() {
        let d = FileDialog::open().filter("a", &[".PNG"]);
        assert!(d.accepts(Path::new("x.png")) && d.accepts(Path::new("x.Png")));
        assert!(!d.accepts(Path::new("png")) && !d.accepts(Path::new("x.txt")));
        assert!(FileDialog::folder().accepts(Path::new("anything")));
    }

    #[test]
    fn the_outline_is_closed_and_stays_inside() {
        for (r, radius) in [(rect(0.0, 0.0, 200.0, 80.0), 20.0), (rect(5.0, 5.0, 30.0, 30.0), 99.0), (rect(0.0, 0.0, 50.0, 9.0), 0.0)] {
            let path = rounded_path(r, radius);
            assert_eq!(path.first(), path.last());
            for w in path.windows(2) {
                assert!(r.expand(0.01).contains(w[0]), "{:?}", w[0]);
                assert!(w[0].distance(w[1]) <= r.w.max(r.h));
            }
        }
    }
}
