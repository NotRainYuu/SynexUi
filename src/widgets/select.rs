//! Choosing from a list: [`Select`], [`MultiSelect`] and the rolling [`WheelPicker`].

use super::button::{PressMotion, focus_ring};
use super::list::row_scale;
use super::menu::{
    self, Columns, HEADER, ICON_COLUMN, INSET, Kind, LINE, MARK_COLUMN, Mark, Menu, MenuUi, PAD, ROW, Row, Session, SheetSpec, Start, chevron,
    label_width, root_sheet, starts_with,
};
use super::text_field::{Note, field_button};
use super::{ControlSize, styled};
use crate::anim::{Spring, SpringState};
use crate::color::{Color, Fill};
use crate::geom::{Radii, Rect, Vec2, lerp, rect, vec2};
use crate::icons::{self, Icon};
use crate::id::Id;
use crate::input::{CursorIcon, Event, Key, Modifiers};
use crate::paint::{GlassState, Painter, Transform};
use crate::style::{Align, Len, Style};
use crate::text::{Span, TextSpec, TextStyle};
use crate::theme::Theme;
use crate::ui::{Node, Placement, Response, Role, Semantics, Sense, Side, Ui};
use std::collections::{BTreeSet, HashSet};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::Arc;

// --- What can be chosen ----------------------------------------------------------

/// Something a [`Select`] can offer. Strings will do; [`SelectOption`] adds icons,
/// descriptions and groups; or implement it for a type of your own.
///
/// ```
/// use synex_ui::prelude::*;
/// struct City { name: String, country: String }
/// impl SelectItem for City {
///     fn label(&self) -> &str { &self.name }
///     fn group(&self) -> Option<&str> { Some(&self.country) }
/// }
/// ```
pub trait SelectItem {
    /// The text to show. Typing jumps to the option that starts with it.
    fn label(&self) -> &str;
    /// A symbol in front of the label.
    fn icon(&self) -> Option<Icon> {
        None
    }
    /// A quieter second line.
    fn description(&self) -> Option<&str> {
        None
    }
    /// Whether it can be chosen.
    fn enabled(&self) -> bool {
        true
    }
    /// Neighbours with the same group are listed below its name.
    fn group(&self) -> Option<&str> {
        None
    }
}

impl SelectItem for &str {
    fn label(&self) -> &str {
        self
    }
}
impl SelectItem for String {
    fn label(&self) -> &str {
        self
    }
}
impl SelectItem for Arc<str> {
    fn label(&self) -> &str {
        self
    }
}

/// An option with everything a [`Select`] can show.
///
/// ```
/// use synex_ui::prelude::*;
/// let o = SelectOption::new("Dark").icon(icons::MOON).description("Easy on the eyes");
/// ```
#[derive(Clone, Debug, PartialEq)]
pub struct SelectOption {
    label: Arc<str>,
    icon: Option<Icon>,
    description: Option<Arc<str>>,
    enabled: bool,
    group: Option<Arc<str>>,
}

impl SelectOption {
    /// An option with this label.
    pub fn new(label: impl Into<Arc<str>>) -> Self {
        SelectOption { label: label.into(), icon: None, description: None, enabled: true, group: None }
    }
    /// A symbol in front of the label.
    pub fn icon(mut self, i: Icon) -> Self {
        self.icon = Some(i);
        self
    }
    /// A quieter second line.
    pub fn description(mut self, text: impl Into<Arc<str>>) -> Self {
        self.description = Some(text.into());
        self
    }
    /// A disabled option is shown faintly and cannot be chosen.
    pub fn enabled(mut self, on: bool) -> Self {
        self.enabled = on;
        self
    }
    /// Neighbours with the same group are listed below its name.
    pub fn group(mut self, name: impl Into<Arc<str>>) -> Self {
        self.group = Some(name.into());
        self
    }
}

impl SelectItem for SelectOption {
    fn label(&self) -> &str {
        &self.label
    }
    fn icon(&self) -> Option<Icon> {
        self.icon
    }
    fn description(&self) -> Option<&str> {
        self.description.as_deref()
    }
    fn enabled(&self) -> bool {
        self.enabled
    }
    fn group(&self) -> Option<&str> {
        self.group.as_deref()
    }
}

/// What a [`Select`] edits: a `usize`, or an `Option<usize>` when nothing may be chosen yet.
pub trait SelectIndex {
    /// The option that is chosen, if there is one.
    fn index(&self) -> Option<usize>;
    /// Choose option `i`.
    fn set_index(&mut self, i: usize);
    /// Choose nothing. Returns whether that is possible.
    fn clear(&mut self) -> bool {
        false
    }
    /// Whether [`clear`](SelectIndex::clear) does something. [`Select::clearable`] shows its
    /// cross only then, so a type of your own needs both.
    fn can_clear(&self) -> bool {
        false
    }
}
impl SelectIndex for usize {
    fn index(&self) -> Option<usize> {
        Some(*self)
    }
    fn set_index(&mut self, i: usize) {
        *self = i;
    }
}
impl SelectIndex for Option<usize> {
    fn index(&self) -> Option<usize> {
        *self
    }
    fn set_index(&mut self, i: usize) {
        *self = Some(i);
    }
    fn clear(&mut self) -> bool {
        *self = None;
        true
    }
    fn can_clear(&self) -> bool {
        true
    }
}

/// What a [`MultiSelect`] edits: a list or set of indices, or one `bool` per option.
pub trait SelectIndices {
    /// Whether option `i` is chosen.
    fn has(&self, i: usize) -> bool;
    /// Choose option `i` or leave it out.
    fn set(&mut self, i: usize, on: bool);
}
impl SelectIndices for Vec<usize> {
    fn has(&self, i: usize) -> bool {
        self.contains(&i)
    }
    fn set(&mut self, i: usize, on: bool) {
        self.retain(|x| *x != i);
        if on {
            // Keep the order of the options.
            self.insert(self.iter().position(|x| *x > i).unwrap_or(self.len()), i);
        }
    }
}
impl SelectIndices for Vec<bool> {
    fn has(&self, i: usize) -> bool {
        self.get(i).copied().unwrap_or(false)
    }
    fn set(&mut self, i: usize, on: bool) {
        if i >= self.len() {
            self.resize(i + 1, false);
        }
        self[i] = on;
    }
}
impl SelectIndices for HashSet<usize> {
    fn has(&self, i: usize) -> bool {
        self.contains(&i)
    }
    fn set(&mut self, i: usize, on: bool) {
        if on { self.insert(i) } else { self.remove(&i) };
    }
}
impl SelectIndices for BTreeSet<usize> {
    fn has(&self, i: usize) -> bool {
        self.contains(&i)
    }
    fn set(&mut self, i: usize, on: bool) {
        if on { self.insert(i) } else { self.remove(&i) };
    }
}

// --- The list ----------------------------------------------------------------------

/// Free space between a list and the edge of the window.
const MARGIN: f32 = 10.0;
/// Tallest list as designed, like the sizes of a menu; longer ones scroll.
const MAX_LIST: f32 = 400.0;
const SEARCH_HEIGHT: f32 = 46.0;

/// Settings that both kinds of select have.
struct Options {
    label: Arc<str>,
    label_hidden: bool,
    placeholder: Arc<str>,
    search: bool,
    search_text: Arc<str>,
    empty_text: Arc<str>,
    note: Note,
    size: ControlSize,
    radius: Option<f32>,
    rows: Option<usize>,
    clearable: bool,
    enabled: bool,
    id: Option<Id>,
    style: Style,
}

impl Default for Options {
    fn default() -> Self {
        Options {
            label: "".into(),
            label_hidden: false,
            placeholder: "Select…".into(),
            search: false,
            search_text: "Search".into(),
            empty_text: "No results".into(),
            note: Note::default(),
            size: ControlSize::Medium,
            radius: None,
            rows: None,
            clearable: false,
            enabled: true,
            id: None,
            style: Style::row().gap(6.0).min_width(64.0).max_width(Len::FULL).designed(),
        }
    }
}

impl Options {
    fn shown_label(&self) -> Option<Arc<str>> {
        (!self.label_hidden && !self.label.is_empty()).then(|| self.label.clone())
    }
    /// Height, horizontal padding, font and icon size of the control.
    fn metrics(&self, t: &Theme) -> (f32, f32, TextStyle, f32) {
        let (h, pad, text, icon) = self.size.metrics(t);
        let normal = ControlSize::Medium.metrics(t).2;
        (h, pad - 2.0 * t.scale, TextStyle { size: t.body.size * (text / normal), ..t.body.clone() }, icon)
    }
    /// Tallest list in a theme of scale `k`; longer ones scroll. `extra` is what it has besides
    /// the options.
    fn tallest<T: SelectItem>(&self, items: &[T], extra: f32, k: f32) -> f32 {
        let head = if self.search { SEARCH_HEIGHT * k } else { 0.0 };
        self.rows.map_or(MAX_LIST * k, |n| {
            let first = lines(&items[..n.clamp(1, items.len().max(1)).min(items.len())], "", None, k);
            first.height.max(ROW * k) + extra + PAD * 2.0 * k + head
        })
    }
}

/// Builder methods that both kinds of select have.
macro_rules! select_options {
    () => {
        /// A label in front of the control, which also names it for screen readers.
        pub fn label(mut self, text: impl Into<Arc<str>>) -> Self {
            self.o.label = text.into();
            self
        }
        /// Name the control for screen readers without showing the label.
        pub fn hidden_label(mut self, text: impl Into<Arc<str>>) -> Self {
            self.o.label = text.into();
            self.o.label_hidden = true;
            self
        }
        /// Shown while nothing is chosen.
        pub fn placeholder(mut self, text: impl Into<Arc<str>>) -> Self {
            self.o.placeholder = text.into();
            self
        }
        /// Typing filters the list. It then opens below the control, or above it if there is more
        /// room.
        pub fn searchable(mut self) -> Self {
            self.o.search = true;
            self
        }
        /// Hint in the empty search field.
        pub fn search_text(mut self, text: impl Into<Arc<str>>) -> Self {
            self.o.search_text = text.into();
            self
        }
        /// Shown instead of an empty list.
        pub fn empty_text(mut self, text: impl Into<Arc<str>>) -> Self {
            self.o.empty_text = text.into();
            self
        }
        /// Most rows to show before the list scrolls.
        pub fn max_rows(mut self, n: usize) -> Self {
            self.o.rows = Some(n);
            self
        }
        /// A cross that takes the choice away again, and the keys Delete and Backspace do so too.
        pub fn clearable(mut self, on: bool) -> Self {
            self.o.clearable = on;
            self
        }
        /// An explanation below the control.
        pub fn help(mut self, text: impl Into<Arc<str>>) -> Self {
            self.o.note.help = Some(text.into());
            self
        }
        /// What is wrong with the choice, in place of the help.
        pub fn error(mut self, text: Option<impl Into<Arc<str>>>) -> Self {
            self.o.note.error = text.map(Into::into);
            self
        }
        /// Height and text size of the control.
        pub fn control_size(mut self, s: ControlSize) -> Self {
            self.o.size = s;
            self
        }
        /// For tight places.
        pub fn small(self) -> Self {
            self.control_size(ControlSize::Small)
        }
        /// For the main control of a view.
        pub fn large(self) -> Self {
            self.control_size(ControlSize::Large)
        }
        /// Corner radius of the control. Unless set it is that of the theme, which is fully
        /// round by default.
        pub fn radius(mut self, r: f32) -> Self {
            self.o.radius = Some(r);
            self
        }
        /// A disabled control is shown faintly and does not open.
        pub fn enabled(mut self, on: bool) -> Self {
            self.o.enabled = on;
            self
        }
        /// Use this id instead of one made from the label.
        pub fn id(mut self, id: Id) -> Self {
            self.o.id = Some(id);
            self
        }
    };
}

/// One line of the list.
#[derive(Clone, Copy)]
enum Piece<'a> {
    Group(&'a str),
    Line,
    Item(usize),
}

/// The lines of a list, and how tall they are together.
struct Lines<'a> {
    pieces: Vec<Piece<'a>>,
    height: f32,
    /// Top of the item asked for.
    at: Option<f32>,
}

/// `k` is the scale of the theme.
fn lines<'a, T: SelectItem>(items: &'a [T], query: &str, find: Option<usize>, k: f32) -> Lines<'a> {
    let mut l = Lines { pieces: Vec::with_capacity(items.len()), height: 0.0, at: None };
    let mut group = None;
    for (i, item) in items.iter().enumerate() {
        if !query.is_empty() && position(item.label(), query).is_none() {
            continue;
        }
        let g = item.group();
        if g != group {
            match g {
                Some(g) => {
                    l.pieces.push(Piece::Group(g));
                    l.height += HEADER * k;
                }
                None => {
                    l.pieces.push(Piece::Line);
                    l.height += LINE * k;
                }
            }
            group = g;
        }
        if find == Some(i) {
            l.at = Some(l.height);
        }
        l.pieces.push(Piece::Item(i));
        l.height += Row::height(item.description().is_some(), k);
    }
    l
}

/// Where a label contains (lowercase) text, as a byte range.
fn position(label: &str, text: &str) -> Option<std::ops::Range<usize>> {
    label.char_indices().find_map(|(start, _)| {
        let mut wanted = text.chars().peekable();
        for (i, c) in label[start..].char_indices() {
            for low in c.to_lowercase() {
                wanted.next_if_eq(&low)?;
            }
            if wanted.peek().is_none() {
                return Some(start..start + i + c.len_utf8());
            }
        }
        None
    })
}

/// Lay a list over a control so that the point `at` of its content lies at the height
/// `line` of the window, if possible. Returns the top, the height and the scroll offset.
fn place_over(line: f32, at: f32, content: f32, window: f32, least: f32, most: f32) -> (f32, f32, f32) {
    let (lo, hi) = (MARGIN, (window - MARGIN).max(MARGIN));
    // The list as it would be without any limits, and the part of it in the window.
    let start = line - at;
    let (a, b) = (start.max(lo), (start + content).min(hi));
    let full = content.min(most).min(hi - lo);
    let h = full.min(b - a).max(least.min(full));
    let top = (line - h * 0.5).min(b - h).max(a).min(hi - h).max(lo);
    (top, h, (top - start).clamp(0.0, (content - h).max(0.0)))
}

/// A label the control shows or has just shown.
#[derive(Clone, PartialEq)]
struct Face {
    text: Arc<str>,
    icon: Option<Icon>,
    dim: bool,
}

/// What a select remembers between frames.
#[derive(Clone, Default)]
struct Memory {
    /// Labels on the drum of the control, by the turn they belong to.
    faces: Vec<(i32, Face)>,
    turn: i32,
    /// Index shown last, which tells the direction to roll.
    last: Option<usize>,
    /// The option that lies over the control while the list is open.
    pick: Option<usize>,
    above: bool,
    query: String,
    preedit: String,
    typed_at: f64,
    /// Widest label, valid for this hash of all labels.
    width: (u64, f32),
    full_width: (u64, f32),
}

impl Memory {
    /// Roll to a new label. Returns what is visible and its distance in rows.
    fn roll(&mut self, ui: &mut Ui, id: Id, face: Face, index: Option<usize>) -> Vec<(f32, Face)> {
        match self.faces.iter().find(|f| f.0 == self.turn) {
            Some(f) if f.1 == face => {}
            None => self.faces.push((self.turn, face)),
            Some(_) => {
                self.turn += if index < self.last { -1 } else { 1 };
                let turn = self.turn;
                self.faces.retain(|f| f.0 != turn);
                self.faces.push((turn, face));
            }
        }
        self.last = index;
        let at = ui.animate(id.with("roll"), self.turn as f32, Spring::new(0.34, 0.8));
        let turn = self.turn;
        self.faces.retain(|f| f.0 == turn || (f.0 as f32 - at).abs() < 1.0);
        self.faces.iter().map(|(n, f)| (*n as f32 - at, f.clone())).collect()
    }

    /// Width of the widest label. Looks at the first few only, unless `full`.
    fn widest<T: SelectItem>(&mut self, ui: &mut Ui, items: &[T], full: bool) -> f32 {
        const FEW: usize = 64;
        let style = ui.theme().body.clone();
        let seen = if full { items } else { &items[..items.len().min(FEW)] };
        let mut h = DefaultHasher::new();
        (items.len(), style.size.to_bits(), style.weight, style.italic, style.letter_spacing.to_bits(), &style.family).hash(&mut h);
        seen.iter().for_each(|i| i.label().hash(&mut h));
        let key = h.finish();
        let slot = if full { &mut self.full_width } else { &mut self.width };
        if slot.0 != key || slot.1 == 0.0 {
            let mut measure = |s: &str| ui.layout_text(&TextSpec::new(s, style.clone()), None).size.x;
            let w = if seen.len() <= FEW {
                seen.iter().map(|i| measure(i.label())).fold(0.0, f32::max)
            } else {
                // Measuring thousands of labels takes too long; the one with the most
                // letters is wide enough, give or take a little.
                seen.iter().max_by_key(|i| label_width(i.label())).map_or(0.0, |i| measure(i.label()) * 1.08)
            };
            *slot = (key, w.max(1.0));
        }
        slot.1
    }

    /// Edit the search text. Returns whether it changed.
    fn edit(&mut self, now: f64, events: Vec<Event>) -> bool {
        let before = self.query.clone();
        for e in events {
            self.typed_at = now;
            match e {
                Event::Text(t) | Event::ImeCommit(t) => {
                    self.query.extend(t.chars().filter(|c| !c.is_control()));
                    self.preedit.clear();
                }
                Event::ImePreedit { text, .. } => self.preedit = text,
                Event::Key { key: Key::Backspace, .. } => {
                    self.query.pop();
                }
                // While text is being composed Escape belongs to the input method.
                Event::Key { key: Key::Escape, .. } if self.preedit.is_empty() => self.query.clear(),
                _ => {}
            }
        }
        self.query != before
    }
}

/// The glass control that shows the choice. `clear` says whether there is something that its
/// cross could take away. Returns whether that was pressed.
fn control(ui: &mut Ui, resp: &Response, o: &Options, style: Style, bad: f32, open: bool, faces: Vec<(f32, Face)>, width: f32, clear: bool) -> bool {
    let id = resp.id;
    let t = ui.theme();
    if resp.hovered {
        ui.set_cursor(CursorIcon::Pointer);
    }
    let m = PressMotion::new(ui, resp);
    let v = ui.animate_bool(id.with("open"), open, Spring::SNAPPY);
    let (h, pad, body, icon_size) = o.metrics(&t);
    let k = icon_size / 17.0;
    let column = ICON_COLUMN * k;
    let icon = if faces.iter().any(|f| f.1.icon.is_some()) { column } else { 0.0 };
    let radii = o.radius.map_or(t.control_corners(), Radii::all);
    let style = style.height(h).padding((pad, 0.0, 10.0 * k, 0.0));
    let mut n = Node::new(id, style).glass(m.light(t.glass_control), radii, m.glass_state(resp)).scale(m.scale);
    if bad > 0.0 {
        let red = t.danger.fade(bad);
        n = n.paint(move |p, r| p.stroke(r, radii, 1.5, red));
    }
    if resp.focus_visible {
        let c = t.focus;
        n = n.paint_over(move |p, r| focus_ring(p, r, radii, c));
    }
    ui.add(n, |ui| {
        let (text, dim, second, scale) = (t.text, t.text_tertiary, t.text.lerp(t.text_secondary, 0.55), t.scale);
        let style = Style::row().height(h).grow(1.0).min_width(0.0);
        ui.leaf(Node::new(id.with("label"), style).content_size(vec2(width + icon, h)).paint(move |p, r| {
            let one = |p: &mut Painter, f: &Face, dy: f32, seen: f32| {
                let at = Transform { scale: 1.0, translate: vec2(0.0, dy), opacity: seen };
                p.with_transform(at, |p| {
                    let mut x = r.x;
                    if let Some(i) = f.icon {
                        p.icon(i, Rect::from_center_size(vec2(x + 8.0 * k, r.center().y), Vec2::splat(icon_size)), second);
                        x += column;
                    }
                    let l = p.layout_text(&TextSpec::new(f.text.clone(), body.clone()).ellipsis(), Some((r.right() - x).max(1.0) + 0.5));
                    p.text(&l, vec2(x, r.center().y - l.size.y * 0.5), if f.dim { dim } else { text });
                });
            };
            if let [(d, f)] = &faces[..]
                && *d == 0.0
            {
                return one(p, f, 0.0, 1.0);
            }
            p.with_clip(r.inset((0.0, 2.0).into()), 0.0, |p| {
                for (d, f) in &faces {
                    one(p, f, d * 20.0 * scale, (1.0 - d.abs()).clamp(0.0, 1.0).powf(1.4));
                }
            });
        }));
        let cross = ui.animate_bool(id.with("clear"), clear, Spring::SMOOTH).clamp(0.0, 1.0);
        let cleared = cross > 0.01 && field_button(ui, id.with("clear-button"), icons::CLOSE, "Clear", 13.0 * k, cross, id).clicked && clear;
        chevron(ui, v, icon_size - 2.0 * k, t.text_secondary);
        cleared
    })
}

/// Put the label in front of the control, if there is one to show.
fn with_label<R>(ui: &mut Ui, label: Option<Arc<str>>, f: impl FnOnce(&mut Ui) -> R) -> R {
    let Some(label) = label else { return f(ui) };
    let id = ui.make_id("select-row");
    ui.add(Node::new(id, Style::row().gap(12.0 * row_scale(ui)).max_width(Len::FULL)), |ui| {
        let t = ui.theme();
        let text = ui.make_id("select-label");
        let spec = TextSpec::new(label, t.body.clone()).ellipsis();
        ui.text_node(text, Style::row().max_width(Len::Pct(0.55)).shrink(0.0), spec, t.text);
        ui.spacer();
        f(ui)
    })
}

/// Everything that can be seen while the list is closed. Returns whether the cross was pressed.
fn closed(ui: &mut Ui, resp: &Response, o: &mut Options, open: bool, faces: Vec<(f32, Face)>, width: f32, clear: bool) -> bool {
    let (style, note, label) = (std::mem::take(&mut o.style).scaled(row_scale(ui)), std::mem::take(&mut o.note), o.shown_label());
    let bad = note.bad(ui, resp.id);
    let pressed = note.show(ui, resp.id, style, label.is_some(), |ui, style| {
        with_label(ui, label, |ui| control(ui, resp, o, style, bad, open, faces, width, clear))
    });
    pressed || clear && resp.focused && !open && [Key::Delete, Key::Backspace].into_iter().any(|k| ui.consume_key(Modifiers::NONE, k))
}

/// The field above a list that is filtered by typing.
fn search_field(ui: &mut Ui, id: Id, mem: &Memory, hint: Arc<str>, opacity: f32) {
    let t = ui.theme();
    let k = t.scale;
    let (query, preedit) = (mem.query.clone(), mem.preedit.clone());
    // The caret blinks, and is always there right after typing.
    let phase = (ui.time() - mem.typed_at) % 1.06;
    ui.request_repaint_after((if phase < 0.53 { 0.53 - phase } else { 1.06 - phase }) as f32 + 0.005);
    if let Some(r) = ui.rect_of(id) {
        let spec = TextSpec::new(&*query, t.body.clone());
        let x = r.x + 32.0 * k + ui.layout_text(&spec, None).size.x.min(r.w - 44.0 * k);
        ui.set_ime_area(rect(x, r.y + 6.0 * k, 1.0, r.h - 12.0 * k));
    }
    let pad = PAD * k;
    let style = Style::row().height((SEARCH_HEIGHT - PAD - 6.0) * k).margin((pad, pad, pad, 0.0)).shrink(0.0);
    let radius = t.radius_lg - pad;
    ui.leaf(Node::new(id, style).opacity(opacity).paint(move |p, r| {
        p.rect(r, radius, t.well);
        p.stroke(r, radius, 1.0 / p.scale_factor(), Fill::vertical(t.separator.fade(0.4), t.separator.fade(1.3)));
        p.icon(icons::SEARCH, Rect::from_center_size(vec2(r.x + 17.0 * k, r.center().y), Vec2::splat(15.0 * k)), t.text_secondary);
        let inner = rect(r.x + 32.0 * k, r.y, (r.w - 42.0 * k).max(1.0), r.h);
        let mut spec = TextSpec::new(format!("{query}{preedit}"), t.body.clone());
        spec.spans.push(Span { underline: true, ..Span::new(query.len()..query.len() + preedit.len()) });
        let l = p.layout_text(&spec, None);
        // The end stays visible when the text gets too long.
        let shift = (l.size.x - inner.w + 2.0).max(0.0);
        let y = r.center().y - l.size.y * 0.5;
        p.with_clip(inner.expand2(1.0, 0.0), 0.0, |p| {
            if query.is_empty() && preedit.is_empty() {
                let l = p.layout_text(&TextSpec::new(hint, t.body.clone()).ellipsis(), Some(inner.w));
                p.text(&l, vec2(inner.x + 2.0, y), t.text_tertiary);
            }
            p.text(&l, vec2(inner.x - shift, y), t.text);
            if phase < 0.53 {
                let x = inner.x - shift + l.size.x;
                p.rect(rect(x, r.center().y - 9.0 * k, 1.5, 18.0 * k), 0.75, t.focus);
            }
        });
    }));
}

/// The part that both kinds of select share: open and close, lay the list over the control
/// or beside it, and fill it. `rows` gets the menu and the lines to show.
struct List<'a, T> {
    items: &'a [T],
    resp: Response,
    root: Id,
    /// The option to lay over the control, for single selects.
    current: Option<usize>,
    /// Width of the column for marks and height of the rows above the options, as designed.
    mark: f32,
    extra: f32,
}

fn option_id(root: Id, i: usize) -> Id {
    root.with(("option", i))
}

impl<'a, T: SelectItem> List<'a, T> {
    fn show(self, ui: &mut Ui, o: &Options, mem: &mut Memory, rows: impl FnOnce(&mut MenuUi, &Lines<'a>, &str)) {
        let k = ui.theme().scale;
        let List { items, resp, root, current, .. } = self;
        let (mark, extra) = (self.mark * k, self.extra * k);
        let id = root.with("sheet");
        let alt = resp.focused && ui.consume_key(Modifiers::ALT, Key::Down);
        let start = resp.press_started || resp.clicked || alt;
        if !start && ui.rect_of(id).is_none() {
            return;
        }
        let (most, inset) = (o.tallest(items, extra, k), o.metrics(&ui.theme()).1);
        let win = ui.window_size();
        let anchor = ui.rect_of(resp.id).unwrap_or(resp.rect);
        let mut s = Session::load(ui, root);
        if s.open {
            s.keep = o.search && !(mem.query.is_empty() && mem.preedit.is_empty());
            s.track(ui);
            let typed = std::mem::take(&mut s.typed);
            if mem.edit(ui.time(), typed) {
                s.restart();
                ui.request_repaint();
            }
        } else if start {
            s.begin(ui, root, id, if resp.press_started { Start::Press(resp.id) } else { Start::Key });
            s.filter = o.search;
            s.name = if o.label.is_empty() { "Options".into() } else { ui.tr_with("Options for {}", &o.label).into() };
            mem.query.clear();
            mem.preedit.clear();
            mem.typed_at = ui.time();
            mem.pick = current;
            let below = win.y - anchor.bottom();
            let wanted = lines(items, "", None, k).height + extra + PAD * 2.0 * k + if o.search { SEARCH_HEIGHT * k } else { 0.0 };
            mem.above = below - MARGIN - 6.0 * k < wanted.min(most) && anchor.y > below;
            match current {
                Some(i) => s.highlight(option_id(root, i)),
                None if o.search => s.restart(),
                None => {}
            }
        }

        let query = mem.query.trim().to_lowercase();
        let list = lines(items, &query, mem.pick, k);
        let icons = items.iter().any(|i| i.icon().is_some());
        let columns = Columns { mark, icon: if icons { ICON_COLUMN * k } else { 0.0 }, both: icons };
        let widest = mem.widest(ui, items, true).max(self.notes_width(ui));
        let natural = (PAD * 2.0 + INSET * 2.0) * k + columns.width() + widest + 6.0 * k;
        let room = (win.x - MARGIN * 2.0).max(40.0);

        let over = list.at.filter(|_| !o.search && extra == 0.0 && mem.pick.is_some());
        let (place, style, scroll) = match over.zip(mem.pick.and_then(|i| items.get(i))) {
            Some((at, item)) => {
                // Icons and labels of the list and the control lie on each other.
                let shift = (PAD + INSET) * k + mark - inset;
                let w = natural.max(anchor.w + shift + 8.0 * k).min(room);
                let mut x = anchor.x - shift;
                let (top, tall) = (PAD * k + at, Row::height(item.description().is_some(), k));
                let note = item.description().map_or(0.0, |d| {
                    let note = TextSpec::new(d, ui.theme().caption.clone());
                    ui.layout_text(&note, None).size.y + k
                });
                let content = list.height + PAD * 2.0 * k;
                let (mut y, h, scroll) = place_over(anchor.center().y, top + tall * 0.5 - note * 0.5, content, win.y, ((ROW * 5.0 + PAD) * k).min(win.y * 0.5), most);
                if k != 1.0 {
                    // Rows of odd sizes and the letters in them are fitted to whole pixels one by one,
                    // which could leave the label one beside that of the control.
                    let label = ui.layout_text(&TextSpec::new(item.label(), ui.theme().body.clone()), None);
                    let foot = label.glyphs.first().map_or(0.0, |g| g.pos.y);
                    let sf = ui.scale_factor();
                    let px = |v: f32| (v * sf).round() / sf;
                    if let Some(l) = ui.rect_of(resp.id.with("label")) {
                        x = px(l.x - INSET * k - mark) - PAD * k;
                    }
                    let row = px(y + top - px(scroll));
                    let here = (row + px(row + tall)) * 0.5 - (label.size.y + note) * 0.5 + foot;
                    let off = px(anchor.center().y - label.size.y * 0.5 + foot) - px(here);
                    // More than that means there is no room for it there.
                    if off.abs() * sf < 1.5 {
                        y = row + off - top + px(scroll);
                    }
                }
                let x = x.min(win.x - MARGIN - w).max(MARGIN);
                (Placement::At(vec2(x, y)), Style::column().size(w, h), scroll)
            }
            None => {
                let gap = 6.0 * k;
                let space = if mem.above { anchor.y } else { win.y - anchor.bottom() } - gap - MARGIN;
                let side = if mem.above { Side::Top } else { Side::Bottom };
                let w = natural.max(anchor.w).min(room);
                let style = Style::column().width(w).max_height(space.max(most.min(120.0 * k)).min(most));
                (Placement::Anchor { to: resp.id, side, align: 0.0, gap, match_width: false }, style, 0.0)
            }
        };
        let spec = SheetSpec {
            id,
            glass: id,
            place,
            seed: anchor,
            style,
            scroll,
            fold: over.is_some(),
            head: if o.search {
                ui.is_field(id);
                let (mem, hint) = (&*mem, ui.tr(&o.search_text));
                Some(Box::new(move |ui: &mut Ui, k: f32| search_field(ui, root.with("search"), mem, hint, k)))
            } else {
                None
            },
        };
        root_sheet(ui, &mut s, spec, |m| {
            rows(m, &list, &query);
            if list.pieces.is_empty() {
                let id = root.with("empty");
                if m.row(id, ROW * k, Kind::Off, false, "") {
                    let t = m.ui().theme();
                    let empty = m.ui().tr(&o.empty_text);
                    m.draw(id, Row { label: TextSpec::new(empty, t.body.clone()).ellipsis(), ..Row::new() });
                }
            }
        });
        s.store(ui, root);
    }

    /// Descriptions may be wider than the labels. Long ones are cut off.
    fn notes_width(&self, ui: &mut Ui) -> f32 {
        let (style, k) = (ui.theme().caption.clone(), ui.theme().scale);
        let notes = self.items.iter().take(200).filter_map(|i| i.description());
        notes.map(|d| ui.layout_text(&TextSpec::new(d, style.clone()), None).size.x).fold(0.0, f32::max).min(300.0 * k)
    }
}

/// Add an option to the list. Returns whether it was chosen.
fn option_row(m: &mut MenuUi, id: Id, item: &impl SelectItem, query: &str, kind: Kind, on: bool, mark: impl FnOnce(&mut Ui) -> Mark) -> bool {
    let kind = if item.enabled() { kind } else { Kind::Off };
    let note = item.description();
    if m.row(id, Row::height(note.is_some(), m.scale()), kind, false, item.label()) {
        let open = m.is_open();
        let ui = m.ui();
        let t = ui.theme();
        if open {
            let mut s = Semantics::new(Role::ListItem, item.label()).toggled(on);
            s.enabled = item.enabled();
            ui.describe(id, s);
        }
        ui.interact(id, Sense::HOVER);
        let mark = mark(ui);
        m.draw(id, Row {
            label: matched(item.label(), query, &t),
            note: note.map(|n| TextSpec::new(n, t.caption.clone()).ellipsis()),
            mark,
            icon: item.icon(),
            enabled: item.enabled(),
            ..Row::new()
        });
    }
    m.fired(id)
}

/// A label with the part that was searched for set in bold.
fn matched(label: &str, query: &str, t: &Theme) -> TextSpec {
    let mut spec = TextSpec::new(label, t.body.clone()).ellipsis();
    if !query.is_empty()
        && let Some(r) = position(label, query)
    {
        spec.spans.push(Span { weight: Some(700), ..Span::new(r) });
    }
    spec
}

// --- Select ------------------------------------------------------------------------

/// Chooses one of several options from a list that opens over the control, with the
/// current one exactly where it was.
///
/// Up and down, Home, End and letters change the choice without opening the list.
///
/// ```no_run
/// # use synex_ui::prelude::*;
/// # fn demo(ui: &mut Ui, size: &mut usize, font: &mut Option<usize>) {
/// Select::new(&["Small", "Medium", "Large"]).show(ui, size);
///
/// let fonts = [
///     SelectOption::new("Inter").description("Neutral").group("Sans"),
///     SelectOption::new("Georgia").description("Warm").group("Serif"),
/// ];
/// Select::new(&fonts).label("Font").placeholder("Choose a font").searchable().show(ui, font);
/// # }
/// ```
pub struct Select<'a, T> {
    items: &'a [T],
    o: Options,
}

impl<T> crate::style::Styled for Select<'_, T> {
    fn style_mut(&mut self) -> &mut Style {
        &mut self.o.style
    }
}

impl<'a, T: SelectItem> Select<'a, T> {
    /// A control that offers `items`.
    pub fn new(items: &'a [T]) -> Self {
        Select { items, o: Options::default() }
    }
    select_options!();

    /// `value` is a `usize` or an `Option<usize>`. An index without an option shows the
    /// placeholder.
    pub fn show(mut self, ui: &mut Ui, value: &mut impl SelectIndex) -> Response {
        crate::widgets::dressed!(self.o.style.material, self, ui, show(value));
        let enabled = self.o.enabled;
        ui.disabled(!enabled, |ui| self.build(ui, value))
    }

    fn build(self, ui: &mut Ui, value: &mut impl SelectIndex) -> Response {
        let items = self.items;
        let id = self.o.id.unwrap_or_else(|| ui.make_id(("select", &self.o.label)));
        let mut resp = ui.interact(id, Sense::CLICK);
        let mut mem = ui.with_state(id, |m: &mut Memory| std::mem::take(m));
        let root = id.with("menu");
        let open = Menu::is_open(ui, id);
        let mut current = value.index().filter(|i| *i < items.len());
        if resp.focused
            && !open
            && let Some(i) = self.keys(ui, &mut mem, current)
        {
            value.set_index(i);
            current = Some(i);
            resp.changed = true;
        }

        let item = current.map(|i| &items[i]);
        let face = Face {
            text: item.map_or_else(|| ui.tr(&self.o.placeholder), |i| i.label().into()),
            icon: item.and_then(|i| i.icon()),
            dim: item.is_none(),
        };
        let name = if self.o.label.is_empty() { face.text.clone() } else { self.o.label.clone() };
        let mut s = Semantics::new(Role::ComboBox, &*name).expanded(open);
        s.value = item.map(|i| i.label().to_string());
        ui.describe(id, s);
        let grown = self.o.metrics(&ui.theme()).2.size / ui.theme().body.size;
        let mut width = mem.widest(ui, items, false).min(260.0 * ui.theme().scale);
        if item.is_none() {
            let spec = TextSpec::new(ui.tr(&self.o.placeholder), ui.theme().body.clone());
            width = width.max(ui.layout_text(&spec, None).size.x);
        }
        let faces = mem.roll(ui, id, face, current);
        let mut o = self.o;
        let clear = o.clearable && current.is_some() && value.can_clear();
        if closed(ui, &resp, &mut o, open, faces, width * grown, clear) && value.clear() {
            (resp.changed, current) = (true, None);
            ui.request_repaint();
        }

        let mut picked = None;
        let list = List { items, resp, root, current, mark: MARK_COLUMN, extra: 0.0 };
        list.show(ui, &o, &mut mem, |m, list, query| {
            for p in &list.pieces {
                match *p {
                    Piece::Group(g) => m.header(g),
                    Piece::Line => m.separator(),
                    Piece::Item(i) => {
                        let on = current == Some(i);
                        let check = |_: &mut Ui| if on { Mark::Check(1.0) } else { Mark::None };
                        if option_row(m, option_id(root, i), &items[i], query, Kind::Action, on, check) {
                            picked = Some(i);
                        }
                    }
                }
            }
        });
        if let Some(i) = picked {
            resp.changed |= current != Some(i);
            value.set_index(i);
            ui.request_repaint();
        }
        ui.set_state(id, mem);
        resp
    }

    /// Change the choice without opening the list.
    fn keys(&self, ui: &mut Ui, mem: &mut Memory, current: Option<usize>) -> Option<usize> {
        let items = self.items;
        let on = |i: &usize| items[*i].enabled();
        let after = current.map_or(0, |i| i + 1);
        if ui.consume_key(Modifiers::NONE, Key::Down) {
            return (after..items.len()).find(on);
        }
        if ui.consume_key(Modifiers::NONE, Key::Up) {
            return (0..current.unwrap_or(0)).rev().find(on);
        }
        if ui.consume_key(Modifiers::NONE, Key::Home) {
            return (0..items.len()).find(on).filter(|i| Some(*i) != current);
        }
        if ui.consume_key(Modifiers::NONE, Key::End) {
            return (0..items.len()).rev().find(on).filter(|i| Some(*i) != current);
        }
        let mut typed = String::new();
        ui.consume_events(|e, m| match e {
            Event::Text(t) if !m.ctrl && !m.alt && !m.logo && !t.trim().is_empty() => {
                typed.push_str(&t.to_lowercase());
                true
            }
            _ => false,
        });
        if typed.is_empty() {
            return None;
        }
        let now = ui.time();
        if now - mem.typed_at > 0.9 {
            mem.query.clear();
        }
        mem.typed_at = now;
        mem.query.push_str(&typed);
        let first = mem.query.chars().next();
        let same = mem.query.chars().all(|c| Some(c) == first);
        // The same letter again and again walks through all options that start with it.
        let (text, from) = if same { (first.into_iter().collect(), after) } else { (mem.query.clone(), current.unwrap_or(0)) };
        let found = (from..items.len()).chain(0..from.min(items.len())).filter(on).find(|i| starts_with(items[*i].label(), &text));
        found.filter(|i| Some(*i) != current)
    }
}

// --- MultiSelect ---------------------------------------------------------------------

/// Chooses any number of options. The list stays open until you click elsewhere or
/// press Escape.
///
/// ```no_run
/// # use synex_ui::prelude::*;
/// # fn demo(ui: &mut Ui, days: &mut Vec<usize>) {
/// MultiSelect::new(&["Mon", "Tue", "Wed", "Thu", "Fri"]).label("Repeat").select_all("Every day").show(ui, days);
/// # }
/// ```
pub struct MultiSelect<'a, T> {
    items: &'a [T],
    all: Option<Arc<str>>,
    #[allow(clippy::type_complexity)]
    summary: Option<Box<dyn Fn(usize) -> String + 'a>>,
    o: Options,
}

impl<T> crate::style::Styled for MultiSelect<'_, T> {
    fn style_mut(&mut self) -> &mut Style {
        &mut self.o.style
    }
}

impl<'a, T: SelectItem> MultiSelect<'a, T> {
    /// A control that offers `items`.
    pub fn new(items: &'a [T]) -> Self {
        MultiSelect { items, all: None, summary: None, o: Options::default() }
    }
    select_options!();
    /// Add a first row that switches all options on or off.
    pub fn select_all(mut self, label: impl Into<Arc<str>>) -> Self {
        self.all = Some(label.into());
        self
    }
    /// Text for more than two chosen options; "3 selected" by default. When all are chosen and
    /// there is a `select_all`, its label is shown.
    pub fn summary(mut self, f: impl Fn(usize) -> String + 'a) -> Self {
        self.summary = Some(Box::new(f));
        self
    }

    /// `chosen` is a list or set of indices, or a `Vec<bool>`.
    pub fn show(mut self, ui: &mut Ui, chosen: &mut impl SelectIndices) -> Response {
        crate::widgets::dressed!(self.o.style.material, self, ui, show(chosen));
        let enabled = self.o.enabled;
        ui.disabled(!enabled, |ui| self.build(ui, chosen))
    }

    fn build(mut self, ui: &mut Ui, chosen: &mut impl SelectIndices) -> Response {
        let items = self.items;
        let id = self.o.id.unwrap_or_else(|| ui.make_id(("multi-select", &self.o.label)));
        let mut resp = ui.interact(id, Sense::CLICK);
        let mut mem = ui.with_state(id, |m: &mut Memory| std::mem::take(m));
        let root = id.with("menu");
        let open = Menu::is_open(ui, id);
        if resp.focused && !open && ui.consume_key(Modifiers::NONE, Key::Down) {
            resp.clicked = true;
        }

        let count = (0..items.len()).filter(|i| chosen.has(*i)).count();
        let summary = |n: usize| self.summary.as_ref().map_or_else(|| ui.tr_with("{} selected", n), |f| f(n));
        let text: Arc<str> = match count {
            0 => ui.tr(&self.o.placeholder),
            1 | 2 => {
                let names: Vec<&str> = (0..items.len()).filter(|i| chosen.has(*i)).map(|i| items[i].label()).collect();
                names.join(if names.iter().any(|n| n.chars().any(|c| c >= '\u{1100}')) { "、" } else { ", " }).into()
            }
            n if n == items.len() && self.all.is_some() => self.all.clone().unwrap_or_default(),
            n => summary(n).into(),
        };
        let name = if self.o.label.is_empty() { text.clone() } else { self.o.label.clone() };
        ui.describe(id, Semantics::new(Role::ComboBox, &*name).value(if count == 0 { "" } else { &text }).expanded(open));
        let grown = self.o.metrics(&ui.theme()).2.size / ui.theme().body.size;
        let k = ui.theme().scale;
        let width = mem.widest(ui, items, false).max(90.0 * k).min(220.0 * k) * grown;
        let faces = mem.roll(ui, id, Face { text, icon: None, dim: count == 0 }, Some(count));
        let mut o = std::mem::take(&mut self.o);
        let clear = o.clearable && (0..items.len()).any(|i| items[i].enabled() && chosen.has(i));
        let cleared = closed(ui, &resp, &mut o, open, faces, width, clear);
        if cleared {
            (0..items.len()).filter(|i| items[*i].enabled()).for_each(|i| chosen.set(i, false));
            resp.changed = true;
            ui.request_repaint();
        }

        let extra = if self.all.is_some() { ROW + LINE } else { 0.0 };
        let list = List { items, resp, root, current: None, mark: menu::BOX_COLUMN, extra };
        let usable = |i: &usize| items[*i].enabled();
        let all = self.all.as_ref().filter(|_| !items.is_empty());
        let mut toggled = None;
        list.show(ui, &o, &mut mem, |m, list, query| {
            if let Some(all) = all.filter(|_| query.is_empty()) {
                let id = root.with("all");
                let total = (0..items.len()).filter(usable).count();
                let on = (0..items.len()).filter(usable).filter(|i| chosen.has(*i)).count();
                if m.fired(id) {
                    let to = on < total;
                    (0..items.len()).filter(usable).for_each(|i| chosen.set(i, to));
                    toggled = Some(());
                }
                if m.row(id, ROW * k, Kind::Stay, false, all) {
                    let open = m.is_open();
                    let ui = m.ui();
                    if open {
                        ui.describe(id, Semantics::new(Role::ListItem, &**all).toggled(on == total));
                    }
                    ui.interact(id, Sense::HOVER);
                    let some = ui.animate_bool(id.with("some"), on > 0, Spring::SNAPPY);
                    let dash = ui.animate_bool(id.with("dash"), on > 0 && on < total, Spring::new(0.2, 1.0));
                    let label = TextSpec::new(all.clone(), ui.theme().body.clone()).ellipsis();
                    m.draw(id, Row { label, mark: Mark::Box(some, dash.clamp(0.0, 1.0)), ..Row::new() });
                }
                m.separator();
            }
            for p in &list.pieces {
                match *p {
                    Piece::Group(g) => m.header(g),
                    Piece::Line => m.separator(),
                    Piece::Item(i) => {
                        let on = chosen.has(i);
                        let id = option_id(root, i);
                        let mark = |ui: &mut Ui| Mark::Box(ui.animate_bool(id.with("on"), on, Spring::SNAPPY), 0.0);
                        if option_row(m, id, &items[i], query, Kind::Stay, on, mark) {
                            chosen.set(i, !on);
                            toggled = Some(());
                        }
                    }
                }
            }
        });
        if toggled.is_some() {
            resp.changed = true;
            ui.request_repaint();
        }
        ui.set_state(id, mem);
        resp
    }
}

// --- WheelPicker -----------------------------------------------------------------------

/// Angle between two rows on the drum.
const STEP: f32 = 0.35;
/// Width of the rim of the glass strip that rows are seen through.
const RIM: f32 = 5.0;
/// How long a thrown drum keeps going.
const COAST: f32 = 0.26;

#[derive(Clone, Default)]
struct Drum {
    /// Position in rows and speed in rows per second.
    at: SpringState,
    target: f32,
    /// The value it was asked to show last.
    value: Option<usize>,
    coasting: bool,
    /// The press that is being held stopped it.
    caught: bool,
    speed: f32,
    wheel: f32,
    query: String,
    typed_at: f64,
}

/// A drum that rolls through values, as on a phone: throw it, turn the mouse wheel, click
/// a row, use the arrow keys or type a number.
///
/// ```no_run
/// # use synex_ui::prelude::*;
/// # fn demo(ui: &mut Ui, hour: &mut usize, minute: &mut usize) {
/// WheelPickerGroup::new().show(ui, |ui| {
///     WheelPicker::from_fn(24, |h| format!("{h:02}")).label("Hour").looping().show(ui, hour);
///     WheelPicker::from_fn(60, |m| format!("{m:02}")).label("Minute").looping().show(ui, minute);
/// });
/// # }
/// ```
pub struct WheelPicker<'a> {
    count: usize,
    #[allow(clippy::type_complexity)]
    text: Box<dyn Fn(usize) -> String + 'a>,
    label: Arc<str>,
    unit: Option<Arc<str>>,
    rows: usize,
    looping: bool,
    enabled: bool,
    id: Option<Id>,
    style: Style,
}
styled!(WheelPicker<'_>);

/// Ids of the wheels in the group that is being built.
#[derive(Clone, Default)]
struct Wheels(Option<Vec<Id>>);

const WHEELS: &str = "synex-wheel-group";

fn wheel_row(ui: &Ui) -> f32 {
    ui.theme().control_height - 2.0 * row_scale(ui)
}

impl<'a> WheelPicker<'a> {
    /// A drum with one row per item.
    pub fn new<T: SelectItem>(items: &'a [T]) -> Self {
        WheelPicker::from_fn(items.len(), |i| items[i].label().to_string())
    }
    /// `count` rows whose text is computed when they come into view.
    pub fn from_fn(count: usize, text: impl Fn(usize) -> String + 'a) -> Self {
        WheelPicker {
            count,
            text: Box::new(text),
            label: "".into(),
            unit: None,
            rows: 5,
            looping: false,
            enabled: true,
            id: None,
            style: Style::row().min_width(44.0).grow(1.0).designed(),
        }
    }
    /// Name for screen readers.
    pub fn label(mut self, text: impl Into<Arc<str>>) -> Self {
        self.label = text.into();
        self
    }
    /// Something that stays behind the chosen value, such as "min".
    pub fn unit(mut self, text: impl Into<Arc<str>>) -> Self {
        self.unit = Some(text.into());
        self
    }
    /// How many rows are visible, an odd number from 3 to 9.
    pub fn rows(mut self, n: usize) -> Self {
        self.rows = n.clamp(3, 9) | 1;
        self
    }
    /// The last row is followed by the first one.
    pub fn looping(mut self) -> Self {
        self.looping = true;
        self
    }
    /// Use this id instead of one made from the label.
    pub fn id(mut self, id: Id) -> Self {
        self.id = Some(id);
        self
    }
    /// A disabled drum is shown faintly and does not move.
    pub fn enabled(mut self, on: bool) -> Self {
        self.enabled = on;
        self
    }

    /// Show the drum. `value` changes as soon as it is clear where the drum will stop.
    pub fn show(mut self, ui: &mut Ui, value: &mut usize) -> Response {
        crate::widgets::dressed!(self, ui, show(value));
        let enabled = self.enabled;
        ui.disabled(!enabled, |ui| self.build(ui, value))
    }

    fn build(self, ui: &mut Ui, value: &mut usize) -> Response {
        let id = self.id.unwrap_or_else(|| ui.make_id(("wheel-picker", &self.label)));
        let mut resp = ui.interact(id, Sense::CLICK | Sense::DRAG | Sense::SCROLL);
        let t = ui.theme();
        let (row, k) = (wheel_row(ui), row_scale(ui));
        let mut d = ui.with_state(id, |d: &mut Drum| std::mem::take(d));
        let before = *value;
        if self.count > 0 {
            *value = self.turn(ui, &resp, &mut d, before.min(self.count - 1), row);
            resp.changed = *value != before;
        }
        let shown = if self.count > 0 { (self.text)(*value) } else { String::new() };
        let name = if self.label.is_empty() { &*shown } else { &*self.label };
        ui.describe(id, Semantics::new(Role::Slider, name).value(shown.clone()));
        if resp.pressed && resp.dragged {
            ui.set_cursor(CursorIcon::Grabbing);
        }

        let grouped = ui.with_state(Id::new(WHEELS), |w: &mut Wheels| {
            w.0.as_mut().map(|ids| ids.push(id)).is_some()
        });
        let hover = ui.animate_bool(id.with("hover"), resp.hovered, Spring::SMOOTH).clamp(0.0, 1.0);
        let lens = (!grouped).then(|| Lens::new(&t, &resp, hover));
        let half = (self.rows as f32 * 0.5).min(1.45 / STEP);
        // Text of every row that can be seen.
        let first = (d.at.value - half - 1.0).ceil();
        let rows: Vec<(f32, String)> = (0..=(half * 2.0 + 2.0) as usize)
            .map(|k| first + k as f32)
            .filter_map(|n| Some((n - d.at.value, (self.text)(self.index(n)?))))
            .collect();
        let font = TextStyle { size: 19.0 * k, weight: 500, ..t.body.clone() };
        let unit = self.unit.map(|u| TextSpec::new(u, t.body.clone()));
        let (near, far) = (t.text, t.text_secondary.lerp(t.text, 0.25 * hover));
        let focus = resp.focus_visible.then_some(t.focus);

        let mut width = 0.0f32;
        for (_, s) in &rows {
            width = width.max(ui.layout_text(&TextSpec::new(&**s, font.clone()), None).size.x);
        }
        // The unit keeps its place while the numbers roll by.
        let unit_w = unit.as_ref().map_or(0.0, |u| ui.layout_text(u, None).size.x + 6.0 * k);
        // Wide enough for what comes next, without twitching with every row.
        let natural = ui.animate(id.with("width"), (width / (8.0 * k)).ceil() * 8.0 * k, Spring::SMOOTH) + unit_w + 28.0 * k;
        let height = row * self.rows as f32;
        let n = Node::new(id, self.style.scaled(k).height(height)).content_size(vec2(natural, height)).paint(move |p, r| {
            let c = r.center();
            let radius = row / STEP;
            let band = Rect::from_center_size(c, vec2(r.w, row));
            // Too little space: smaller letters first, dots only when that is not enough.
            let room = (r.w - unit_w - 4.0 * k).max(8.0 * k);
            let fit = (room / width.max(1.0)).clamp(0.6, 1.0);
            let draw = |p: &mut Painter| {
                for (off, s) in &rows {
                    let angle = off * STEP;
                    if angle.abs() >= 1.5 {
                        continue;
                    }
                    // Rows turn away towards the edges: closer together, smaller, fainter.
                    let depth = angle.cos();
                    let mid = (1.0 - off.abs()).clamp(0.0, 1.0);
                    let edge = ((r.h * 0.5 - (radius * angle.sin()).abs()) / (row * 0.9)).clamp(0.0, 1.0);
                    let l = p.layout_text(&TextSpec::new(&**s, font.clone()).ellipsis(), Some(room / fit + 0.5));
                    let at = vec2(c.x - unit_w * 0.5, c.y + radius * angle.sin());
                    let color = far.lerp(near, mid).fade(lerp(0.85, 1.0, mid) * depth.powf(1.3) * edge);
                    p.with_scale(at, (0.58 + 0.42 * depth) * fit, |p| p.text(&l, at - l.size * 0.5, color));
                }
            };
            // Outside the strip the rows lie under its rim, inside they stay crisp.
            let core = band.expand2(0.0, -RIM);
            p.with_clip(rect(r.x, r.y, r.w, core.y - r.y), 0.0, draw);
            p.with_clip(rect(r.x, core.bottom(), r.w, r.bottom() - core.bottom()), 0.0, draw);
            p.raised(|p| {
                if let Some(l) = lens {
                    l.paint(p, band);
                }
                p.with_clip(core, 0.0, draw);
                if let Some(u) = &unit {
                    let l = p.layout_text(u, None);
                    p.text(&l, vec2(c.x - unit_w * 0.5 + width * fit * 0.5 + 6.0 * k, c.y - l.size.y * 0.5 + k), far);
                }
                if let Some(f) = focus {
                    p.stroke(band.expand2(-3.0, -3.0), row * 0.5 - 3.0, 2.0, f);
                }
            });
        });
        ui.leaf(n);
        ui.set_state(id, d);
        resp
    }

    /// The option at a row of the endless drum.
    fn index(&self, n: f32) -> Option<usize> {
        if self.looping && self.count > 1 {
            Some((n as i64).rem_euclid(self.count as i64) as usize)
        } else {
            (n >= 0.0 && (n as usize) < self.count).then_some(n as usize)
        }
    }
    fn clamp(&self, target: f32) -> f32 {
        if self.looping && self.count > 1 { target } else { target.clamp(0.0, (self.count - 1) as f32) }
    }
    /// The row closest to `from` that shows option `i`.
    fn nearest(&self, i: usize, from: f32) -> f32 {
        if !self.looping || self.count < 2 {
            return i as f32;
        }
        let n = self.count as f32;
        i as f32 + ((from - i as f32) / n).round() * n
    }

    /// Move the drum. Returns the value it shows or is heading for.
    fn turn(&self, ui: &mut Ui, resp: &Response, d: &mut Drum, value: usize, row: f32) -> usize {
        let (now, dt) = (ui.time(), ui.dt());
        if d.value.is_none() {
            d.target = value as f32;
            d.at = SpringState::at(d.target);
        } else if d.value != Some(value) {
            // Changed from outside: roll there.
            d.target = self.nearest(value, d.at.value);
            d.coasting = false;
        }
        let end = (self.count - 1) as f32;
        let go = |d: &mut Drum, to: f32| {
            d.target = to;
            d.coasting = false;
        };

        if resp.dragged {
            let mut by = -resp.drag_delta.y / row;
            let past = !self.looping && ((d.at.value < 0.0 && by < 0.0) || (d.at.value > end && by > 0.0));
            if past {
                // It gives way less and less beyond the ends.
                let over = (-d.at.value).max(d.at.value - end);
                by *= 0.45 / (1.0 + over * 1.5);
            }
            let k = 1.0 - (-dt / 0.045).exp();
            d.speed += (by / dt.max(1e-3) - d.speed) * k;
            d.at = SpringState::at(d.at.value + by);
            d.target = self.clamp(d.at.value.round());
        } else if resp.drag_stopped {
            let speed = d.speed.clamp(-70.0, 70.0);
            d.target = self.clamp((d.at.value + speed * COAST).round());
            d.coasting = (d.target - d.at.value).abs() > 1.0;
            d.at.velocity = if d.coasting { (d.target - d.at.value) / COAST } else { speed.clamp(-8.0, 8.0) };
            d.speed = 0.0;
        } else if resp.press_started {
            // Touching a rolling drum stops it.
            d.caught = d.at.velocity.abs() > 1.0;
            if d.caught {
                go(d, self.clamp((d.at.value + d.at.velocity.signum() * 0.4).round()));
            }
        } else if resp.clicked
            && !std::mem::take(&mut d.caught)
            && let Some(p) = resp.pointer.filter(|p| resp.rect.contains(*p))
        {
            let sine = ((p.y - resp.rect.center().y) * STEP / row).clamp(-1.0, 1.0);
            go(d, self.clamp(d.at.value.round() + (sine.asin() / STEP).round()));
        }

        let wheel = ui.wheel_at_rest(resp.id);
        let can = self.looping || (wheel > 0.0 && d.target > 0.0) || (wheel < 0.0 && d.target < end);
        if wheel != 0.0 && can {
            ui.take_wheel(false, true);
            // One notch, 60 pixels, is one row; a touchpad adds up smaller steps.
            d.wheel -= wheel / 60.0;
            let steps = (d.wheel + d.wheel.signum() * 0.001).trunc();
            d.wheel -= steps;
            if steps != 0.0 {
                go(d, self.clamp(d.target + steps));
            }
        }
        if resp.focused {
            let page = (self.rows - 1) as f32;
            let last = self.nearest(self.count - 1, d.target);
            for (key, to) in [
                (Key::Up, d.target - 1.0),
                (Key::Down, d.target + 1.0),
                (Key::PageUp, d.target - page),
                (Key::PageDown, d.target + page),
                (Key::Home, self.nearest(0, d.target)),
                (Key::End, last),
            ] {
                if ui.consume_key(Modifiers::NONE, key) {
                    go(d, self.clamp(to));
                }
            }
            if let Some(i) = self.typed(ui, d, now) {
                go(d, self.nearest(i, d.target));
            }
        }

        if ui.reduced_motion() && !resp.dragged {
            d.at = SpringState::at(d.target);
        } else if !resp.dragged {
            d.coasting &= (d.target - d.at.value).abs() > 0.6;
            let spring = if d.coasting { Spring::new(std::f32::consts::TAU * COAST, 1.0) } else { Spring::new(0.38, 0.84) };
            // What a finger has thrown keeps its own speed.
            d.at.step(d.target, spring, if d.coasting { dt } else { ui.motion_dt() });
            if d.at.settled(d.target, 0.002) {
                d.at = SpringState::at(d.target);
                if self.looping && d.target.abs() > 1000.0 {
                    // Stay near zero, where numbers are exact.
                    let base = self.index(d.target).unwrap_or(0) as f32;
                    (d.target, d.at.value) = (base, base);
                }
            } else {
                ui.request_repaint();
            }
        }
        let value = self.index(d.target).unwrap_or(value);
        d.value = Some(value);
        value
    }

    /// Typed letters or digits jump to the row that starts with them.
    fn typed(&self, ui: &mut Ui, d: &mut Drum, now: f64) -> Option<usize> {
        let mut text = String::new();
        ui.consume_events(|e, m| match e {
            Event::Text(t) if !m.ctrl && !m.alt && !m.logo && !t.trim().is_empty() => {
                text.push_str(&t.to_lowercase());
                true
            }
            _ => false,
        });
        if text.is_empty() {
            return None;
        }
        if now - d.typed_at > 0.9 {
            d.query.clear();
        }
        d.typed_at = now;
        d.query.push_str(&text);
        let find = |q: &str| (0..self.count).find(|i| starts_with((self.text)(*i).trim_start_matches('0'), q) || starts_with(&(self.text)(*i), q));
        find(&d.query).or_else(|| {
            // Not a longer word, so it begins a new one.
            d.query = text.clone();
            find(&text)
        })
    }
}

/// The strip of clear glass under the chosen row. Rows bend at its rim as they roll in.
#[derive(Clone, Copy)]
struct Lens {
    glass: crate::theme::Glass,
    state: GlassState,
}

impl Lens {
    fn new(t: &Theme, resp: &Response, hover: f32) -> Self {
        let g = t.glass_control;
        let tint = if t.is_dark() { Color::white(0.10) } else { Color::white(0.30) };
        let at = resp.pointer.unwrap_or(resp.rect.center());
        Lens {
            glass: g.blur(0.0).refraction(8.0).bezel(11.0).tint(tint).legibility(0.0).shadow(g.shadow * 0.8, 10.0, 3.0).see_through(),
            state: GlassState { amount: 1.0, touch: Some((at, 0.2 * hover)) },
        }
    }
    fn paint(&self, p: &mut Painter, band: Rect) {
        p.glass(band, Radii::PILL, &self.glass, self.state);
    }
}

/// Several [`WheelPicker`]s side by side under one strip of glass. Left and right move
/// from wheel to wheel.
pub struct WheelPickerGroup {
    style: Style,
}
styled!(WheelPickerGroup);

impl Default for WheelPickerGroup {
    fn default() -> Self {
        WheelPickerGroup::new()
    }
}

impl WheelPickerGroup {
    /// An empty group.
    pub fn new() -> Self {
        WheelPickerGroup { style: Style::row().align(Align::Center).padding((10.0, 0.0)).designed() }
    }
    /// Show the group. Add the wheels in `f`.
    pub fn show<R>(mut self, ui: &mut Ui, f: impl FnOnce(&mut Ui) -> R) -> R {
        crate::widgets::dressed!(self, ui, show(f));
        let id = ui.make_id("wheel-group");
        let resp = ui.interact(id, Sense::HOVER);
        let t = ui.theme();
        let row = wheel_row(ui);
        let hover = ui.animate_bool(id.with("hover"), resp.hovered, Spring::SMOOTH).clamp(0.0, 1.0);
        let lens = Lens::new(&t, &resp, hover);
        let n = Node::new(id, self.style.scaled(row_scale(ui))).paint(move |p, r| {
            p.raised(|p| lens.paint(p, Rect::from_center_size(r.center(), vec2(r.w, row))));
        });
        let outer = ui.with_state(Id::new(WHEELS), |w: &mut Wheels| w.0.replace(Vec::new()));
        let out = ui.add(n, |ui| ui.with_scope(id, f));
        let wheels = ui.with_state(Id::new(WHEELS), |w: &mut Wheels| std::mem::replace(&mut w.0, outer)).unwrap_or_default();
        if let Some(i) = wheels.iter().position(|w| ui.has_focus(*w)) {
            let step = ui.consume_key(Modifiers::NONE, Key::Right) as usize + wheels.len() - ui.consume_key(Modifiers::NONE, Key::Left) as usize;
            if step != wheels.len() {
                ui.focus(wheels[(i + step) % wheels.len()]);
                ui.request_repaint();
            }
        }
        out
    }
}

impl Ui {
    /// Choose one of `options`, with a label in front.
    pub fn select<T: SelectItem>(&mut self, label: impl Into<Arc<str>>, value: &mut impl SelectIndex, options: &[T]) -> Response {
        Select::new(options).label(label).show(self, value)
    }
    /// Choose any number of `options`, with a label in front.
    pub fn multi_select<T: SelectItem>(&mut self, label: impl Into<Arc<str>>, chosen: &mut impl SelectIndices, options: &[T]) -> Response {
        MultiSelect::new(options).label(label).show(self, chosen)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_text_in_labels() {
        assert_eq!(position("Hello World", "wor"), Some(6..9));
        assert_eq!(position("上海 Shanghai", "海"), Some(3..6));
        assert_eq!(position("aab", "ab"), Some(1..3));
        assert_eq!(position("abc", "abcd"), None);
        assert_eq!(position("", "a"), None);
    }

    #[test]
    fn a_list_lies_over_the_control_where_it_can() {
        let row_on_screen = |(top, _, scroll): (f32, f32, f32), at: f32| top - scroll + at;
        // Plenty of room.
        let p = place_over(300.0, 70.0, 200.0, 600.0, 100.0, MAX_LIST);
        assert_eq!((p.1, p.2), (200.0, 0.0));
        assert_eq!(row_on_screen(p, 70.0), 300.0);
        // A long list scrolls and is centred on the control.
        let p = place_over(300.0, 5000.0, 10_000.0, 600.0, 100.0, MAX_LIST);
        assert_eq!(p.1, MAX_LIST);
        assert!((row_on_screen(p, 5000.0) - 300.0).abs() < 0.01 && (p.0 + p.1 * 0.5 - 300.0).abs() < 0.01);
        // Near the top the part that does not fit is scrolled away.
        let p = place_over(30.0, 180.0, 200.0, 600.0, 40.0, MAX_LIST);
        assert!(p.0 >= MARGIN && (row_on_screen(p, 180.0) - 30.0).abs() < 0.01);
        // Too little room: it moves away but stays inside.
        for line in [-50.0, 5.0, 595.0, 900.0] {
            let p = place_over(line, 20.0, 320.0, 600.0, 160.0, MAX_LIST);
            assert!(p.0 >= MARGIN && p.0 + p.1 <= 600.0 - MARGIN + 0.01 && p.1 >= 160.0, "{p:?}");
        }
        // Absurd windows do not panic.
        place_over(0.0, 0.0, 0.0, 0.0, 0.0, MAX_LIST);
    }

    #[test]
    fn index_lists_stay_sorted() {
        let mut v = vec![1, 4];
        SelectIndices::set(&mut v, 3, true);
        SelectIndices::set(&mut v, 3, true);
        assert_eq!(v, [1, 3, 4]);
        SelectIndices::set(&mut v, 4, false);
        assert_eq!(v, [1, 3]);
        let mut b: Vec<bool> = Vec::new();
        b.set(2, true);
        assert_eq!(b, [false, false, true]);
    }
}
