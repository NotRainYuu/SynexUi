//! Text that can be selected and copied although it is not in a text field.

use super::text_field::{paragraph, word_at};
use super::{ContextMenu, styled};
use crate::geom::{Rect, Vec2, vec2};
use crate::icons;
use crate::id::Id;
use crate::input::{CursorIcon, Key, Modifiers};
use crate::style::Style;
use crate::text::{TextLayout, TextSpec};
use crate::ui::{Node, Response, Sense, Ui, place_text};
use std::ops::Range;
use std::rc::Rc;
use std::sync::Arc;

/// A place in the text: which piece, and the byte in it.
type Place = (Id, usize);

/// One text on the screen that belongs to a selection.
pub(crate) struct Piece {
    id: Id,
    spec: TextSpec,
    /// Copied in front of it, such as the number of a list item.
    lead: Arc<str>,
    /// Whether it stands beside the one before it. Otherwise its place tells.
    beside: Option<bool>,
}

/// The area whose content is being built.
pub(crate) struct Collect {
    id: Id,
    pieces: Vec<Rc<Piece>>,
    /// In reading order.
    chosen: Option<(Place, Place)>,
    /// Between the first and the last piece of the selection.
    inside: bool,
    lead: Arc<str>,
    beside: Option<bool>,
}

#[derive(Default)]
struct SelectState {
    /// Those of the last frame, in reading order.
    pieces: Vec<Rc<Piece>>,
    anchor: Option<Place>,
    head: Option<Place>,
    /// What a double or triple click chose; dragging goes on by as much.
    unit: Option<(Place, Place)>,
    clicks: u32,
    click: (f64, Vec2),
    dragging: bool,
}

impl SelectState {
    fn index(&self, p: Place) -> Option<usize> {
        self.pieces.iter().position(|q| q.id == p.0)
    }
    /// Both ends in reading order, with their pieces. `None` if nothing is selected.
    fn chosen(&self) -> Option<((usize, usize), (usize, usize))> {
        let end = |p: Option<Place>| p.and_then(|p| Some((self.index(p)?, p.1)));
        let (a, b) = (end(self.anchor)?, end(self.head)?);
        (a != b).then_some((a.min(b), a.max(b)))
    }
    fn place(&self, (i, at): (usize, usize)) -> Place {
        (self.pieces[i].id, at)
    }
    fn clear(&mut self) {
        (self.anchor, self.head, self.unit, self.dragging) = (None, None, None, false);
    }
    fn select_all(&mut self) {
        if let (Some(a), Some(b)) = (self.pieces.first(), self.pieces.last()) {
            (self.anchor, self.head) = (Some((a.id, 0)), Some((b.id, b.spec.text.len())));
        }
    }
    /// The selected text. Pieces side by side are separated by a tab, as cells of a table are,
    /// others by a line break.
    fn text(&self, ui: &Ui) -> String {
        let Some(((first, from), (last, to))) = self.chosen() else { return String::new() };
        let mut out = String::new();
        let mut before: Option<Rect> = None;
        for (i, p) in self.pieces.iter().enumerate().take(last + 1).skip(first) {
            let t = &p.spec.text;
            let a = if i == first { floor(t, from) } else { 0 };
            let b = if i == last { floor(t, to) } else { t.len() };
            let r = ui.rect_of(p.id).unwrap_or_default();
            if let Some(o) = before.replace(r) {
                let beside = p.beside.unwrap_or(r.x >= o.right() - 1.0 && r.y < o.bottom() - 1.0 && o.y < r.bottom() - 1.0);
                out.push(if beside { '\t' } else { '\n' });
            }
            if a == 0 {
                out.push_str(&p.lead);
            }
            out.push_str(&t[a..b.max(a)]);
        }
        out
    }
}

fn floor(s: &str, mut i: usize) -> usize {
    i = i.min(s.len());
    while !s.is_char_boundary(i) {
        i -= 1;
    }
    i
}

/// Everything inside can be selected with the pointer and copied, across several texts, as on a
/// web page. For a single text there is [`Label::selectable`](super::Label::selectable).
///
/// Dragging selects, a double click takes a word and a third click the paragraph, Shift goes on
/// from where the selection began. Ctrl+C copies, Ctrl+A takes everything in the area, and a
/// right click offers both. Buttons and other widgets inside work as usual.
///
/// ```no_run
/// # use synex_ui::prelude::*;
/// # fn demo(ui: &mut Ui) {
/// Selectable::new().gap(6.0).show(ui, |ui| {
///     ui.subheading("Error 0x80070005");
///     ui.label("Access is denied. Ask the owner of the folder.");
/// });
/// # }
/// ```
pub struct Selectable {
    id: Option<Id>,
    style: Style,
}
styled!(Selectable);

impl Default for Selectable {
    fn default() -> Self {
        Selectable::new()
    }
}

impl Selectable {
    /// Children below each other, 10 px apart.
    pub fn new() -> Self {
        Selectable { id: None, style: Style::column().gap(10.0).designed() }
    }
    pub fn id(mut self, id: Id) -> Self {
        self.id = Some(id);
        self
    }
    pub fn show<R>(mut self, ui: &mut Ui, f: impl FnOnce(&mut Ui) -> R) -> R {
        crate::widgets::dressed!(self, ui, show(f));
        let id = self.id.unwrap_or_else(|| ui.make_id("selectable"));
        let own = begin(ui, id);
        let out = ui.add(Node::new(id, self.style.scaled(super::list::row_scale(ui))), |ui| ui.with_scope(id, f));
        if own {
            end(ui);
        }
        out
    }
}

impl Ui {
    /// Texts below each other that can be selected and copied together, see [`Selectable`].
    pub fn selectable<R>(&mut self, f: impl FnOnce(&mut Ui) -> R) -> R {
        Selectable::new().show(self, f)
    }
    /// What the user selected outside of text fields, if anything.
    pub fn selected_text(&mut self) -> Option<String> {
        let id = self.select_owner?;
        let s = self.with_state(id, |s: &mut SelectState| std::mem::take(s));
        let text = s.text(self);
        self.set_state(id, s);
        (!text.is_empty()).then_some(text)
    }
    /// What is copied in front of the next text, when that is selected from its start.
    pub(crate) fn copy_before(&mut self, lead: impl Into<Arc<str>>) {
        if let Some(c) = &mut self.select {
            c.lead = lead.into();
        }
    }
    /// Whether the next text is copied as if it stands beside the one before it.
    pub(crate) fn copy_beside(&mut self, on: bool) {
        if let Some(c) = &mut self.select {
            c.beside = Some(on);
        }
    }
    /// How many texts the area has so far.
    pub(crate) fn piece_count(&self) -> usize {
        self.select.as_ref().map_or(0, |c| c.pieces.len())
    }
    /// The texts since then, to be [passed](Ui::pass_pieces) while they are not built.
    pub(crate) fn pieces_since(&self, n: usize) -> Rc<[Rc<Piece>]> {
        self.select.as_ref().map_or(Rc::new([]), |c| c.pieces[n..].into())
    }
    /// Texts that are in the area but too far away to be built.
    pub(crate) fn pass_pieces(&mut self, pieces: &[Rc<Piece>]) {
        let Some(c) = &mut self.select else { return };
        for p in pieces {
            c.pieces.push(p.clone());
            c.part(p.id, p.spec.text.len());
        }
    }
}

impl Collect {
    /// The selected part of a text of `len` bytes that comes next.
    fn part(&mut self, id: Id, len: usize) -> Option<Range<usize>> {
        let (a, b) = self.chosen?;
        let from = if a.0 == id {
            self.inside = true;
            a.1
        } else if self.inside {
            0
        } else {
            return None;
        };
        let to = if b.0 == id {
            self.inside = false;
            b.1
        } else {
            len
        };
        (from < to).then_some(from..to)
    }
}

/// Add a text to the area it is in. Returns the part of it that is selected.
pub(crate) fn add_piece(ui: &mut Ui, id: Id, spec: &TextSpec) -> Option<Range<usize>> {
    let c = ui.select.as_mut()?;
    c.pieces.push(Rc::new(Piece { id, spec: spec.clone(), lead: std::mem::take(&mut c.lead), beside: c.beside.take() }));
    c.part(id, spec.text.len())
}

/// Text and where it stands, as it was drawn in the last frame.
fn drawn(ui: &mut Ui, p: &Piece) -> Option<(Rc<TextLayout>, Vec2)> {
    let r = ui.rect_of(p.id)?;
    let px = 1.0 / ui.scale_factor();
    Some(place_text(ui.text_system(), &p.spec, r, px))
}

/// The piece closest to a point, first by height, then to the side.
fn nearest(ui: &Ui, pieces: &[Rc<Piece>], p: Vec2) -> Option<usize> {
    let away = |q: &Piece| {
        let r = ui.rect_of(q.id)?;
        let far = |v: f32, lo: f32, hi: f32| (lo - v).max(v - hi).max(0.0);
        Some((far(p.y, r.y, r.bottom()), far(p.x, r.x, r.right())))
    };
    let all = pieces.iter().enumerate().filter_map(|(i, q)| Some((i, away(q)?)));
    all.min_by(|a, b| a.1.0.total_cmp(&b.1.0).then(a.1.1.total_cmp(&b.1.1))).map(|(i, _)| i)
}

/// Start to collect the texts that follow. `false` inside of another area, which has them already.
pub(crate) fn begin(ui: &mut Ui, id: Id) -> bool {
    if ui.select.is_some() {
        return false;
    }
    let r = ui.interact(id, Sense::DRAG_HELD);
    let mut s = ui.with_state(id, |s: &mut SelectState| std::mem::take(s));
    // Its own menu is not elsewhere.
    let left = ui.pressed_elsewhere(id) && ui.pressed_elsewhere(id.with("context-menu").with("sheet"));
    if left && ui.select_owner == Some(id) {
        ui.select_owner = None;
    }
    if ui.select_owner != Some(id) {
        s.clear();
    }
    pointer(ui, id, &r, &mut s);
    if ui.select_owner == Some(id) {
        if ui.shortcut(Modifiers::COMMAND, Key::Char('a')) {
            s.select_all();
        }
        if s.chosen().is_some() && ui.shortcut(Modifiers::COMMAND, Key::Char('c')) {
            let text = s.text(ui);
            ui.copy_text(text);
        }
    }
    let some = s.chosen().is_some();
    let key = |k: &str| if cfg!(target_os = "macos") { format!("⌘{k}") } else { format!("Ctrl+{k}") };
    let (mut copy, mut all) = (false, false);
    ContextMenu::new(&r).show(ui, |m| {
        let (c, a) = (m.ui().tr("Copy"), m.ui().tr("Select all"));
        copy = m.item(c).icon(icons::COPY).shortcut(key("C")).enabled(some).clicked();
        all = m.item(a).shortcut(key("A")).clicked();
    });
    if copy {
        let text = s.text(ui);
        ui.copy_text(text);
    }
    if all {
        ui.select_owner = Some(id);
        s.select_all();
    }
    let chosen = s.chosen().map(|(a, b)| (s.place(a), s.place(b)));
    ui.select = Some(Collect { id, pieces: Vec::with_capacity(s.pieces.len()), chosen, inside: false, lead: "".into(), beside: None });
    ui.set_state(id, s);
    true
}

pub(crate) fn end(ui: &mut Ui) {
    if let Some(c) = ui.select.take() {
        ui.with_state(c.id, |s: &mut SelectState| s.pieces = c.pieces);
    }
}

fn pointer(ui: &mut Ui, id: Id, r: &Response, s: &mut SelectState) {
    let Some(p) = r.pointer else { return };
    if !(r.hovered || r.pressed || r.press_started) {
        s.dragging = false;
        return;
    }
    let Some(i) = nearest(ui, &s.pieces, p) else { return };
    let piece = s.pieces[i].clone();
    let Some((layout, at)) = drawn(ui, &piece) else { return };
    let text = &piece.spec.text;
    let local = p - at;
    // A shortened text ends with dots, which stand for all the rest.
    let whole = |i: usize| if layout.truncated && i >= layout.last_index() { text.len() } else { floor(text, i) };
    if r.hovered || r.pressed {
        let over = Rect::from_min_size(at, layout.size).expand(3.0).contains(p);
        if over || s.dragging {
            ui.set_cursor(CursorIcon::Text);
        }
    }
    let here = (piece.id, whole(layout.hit(local)));
    let around = |clicks: u32| {
        let u = match clicks {
            2 => word_at(text, whole(layout.under(local)).min(text.len())),
            _ => paragraph(text, here.1),
        };
        ((piece.id, u.start), (piece.id, u.end))
    };
    if r.press_started {
        let again = ui.time() - s.click.0 < 0.4 && s.click.1.distance(p) < 5.0;
        s.clicks = if again { s.clicks % 3 + 1 } else { 1 };
        s.click = (ui.time(), p);
        s.dragging = false;
        let goes_on = ui.modifiers().shift && ui.select_owner == Some(id) && s.anchor.is_some();
        ui.select_owner = Some(id);
        // A finger that rests on a word wants that word.
        if ui.finger_on_screen() {
            s.clicks = 2;
        }
        if goes_on {
            (s.head, s.unit, s.clicks) = (Some(here), None, 1);
        } else if s.clicks == 1 {
            (s.anchor, s.head, s.unit) = (Some(here), Some(here), None);
        } else {
            let u = around(s.clicks);
            (s.anchor, s.head, s.unit) = (Some(u.0), Some(u.1), Some(u));
        }
    } else if r.pressed && ui.select_owner == Some(id) {
        s.dragging |= s.click.1.distance(p) > 3.0;
        if !s.dragging {
            return;
        }
        if let Some((a, b)) = s.unit {
            let u = around(s.clicks);
            let order = |q: Place| s.index(q).map(|i| (i, q.1));
            let back = order(u.0) < order(a);
            (s.anchor, s.head) = if back { (Some(b), Some(u.0)) } else { (Some(a), Some(u.1)) };
        } else {
            s.head = Some(here);
        }
        follow(ui, piece.id);
    }
}

/// Past the edge the text around `piece` moves by itself, faster the further out.
fn follow(ui: &mut Ui, piece: Id) {
    let Some(p) = ui.pointer() else { return };
    let areas: Vec<Id> = ui.ancestors(piece).collect();
    for a in areas {
        let (Some(v), hidden) = (ui.screen_rect(a), ui.hidden_in(a)) else { continue };
        let out = |p: f32, lo: f32, hi: f32, on: bool| if on { (p - lo).min(0.0) + (p - hi).max(0.0) } else { 0.0 };
        let by = vec2(out(p.x, v.x, v.right(), hidden.x > 0.5), out(p.y, v.y, v.bottom(), hidden.y > 0.5));
        if by == Vec2::ZERO {
            continue;
        }
        // The area glides after its target, which therefore runs ahead a little.
        let ahead = |d: f32| if d == 0.0 { 0.0 } else { d.signum() * (12.0 + d.abs() * 1.2).min(220.0) };
        let at = ui.scroll_offset(a);
        let to = (at + vec2(ahead(by.x), ahead(by.y))).max(Vec2::ZERO).min(hidden);
        if to != at {
            ui.scroll_to(a, to);
        }
        return;
    }
}
