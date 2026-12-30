//! Text editing: one engine for single and multi line text, and the fields built on it.
//!
//! The engine has three parts. [`EditState`] owns caret, selection and history and works
//! on a plain `String`. [`Lines`] is the laid-out text, one entry per paragraph, so that a
//! key press in a long document only shapes the paragraph it changes. [`Edit`] connects
//! both to the pointer, the keyboard and the input method, and draws the result.

use super::list::row_scale;
use super::styled;
use super::{ControlSize, PressMotion, ScrollArea};
use crate::anim::Spring;
use crate::color::{Color, Fill};
use crate::geom::{Edges, Radii, Rect, Vec2, rect, vec2};
use crate::icons::{self, Icon};
use crate::id::Id;
use crate::input::{CursorIcon, Event, Key, Modifiers};
use crate::paint::{GlassState, Painter, Shadow, Transform};
use crate::style::{Align, Justify, Len, Style, Styled, finite};
use crate::text::{TextLayout, TextSpec, TextStyle};
use crate::theme::Theme;
use crate::ui::{Node, Response, Role, Semantics, Sense, Trim, Ui};
use std::ops::{Bound, Deref, Range, RangeBounds};
use std::rc::Rc;
use std::sync::Arc;
use unicode_segmentation::{GraphemeCursor, UnicodeSegmentation};

const MAC: bool = cfg!(target_os = "macos");
/// Room for the caret on both sides of the text.
const PAD: f32 = 1.5;
/// The caret and the text sliding below it share this spring, so that the caret seems to
/// stand still at the edge while the text moves.
const GLIDE: Spring = Spring::new(0.14, 0.92);
const BULLET: &str = "•";

// --- Graphemes and words -------------------------------------------------------

/// The closest place at or before `i` where a caret may stand.
fn snap(s: &str, i: usize) -> usize {
    let mut i = i.min(s.len());
    while !s.is_char_boundary(i) {
        i -= 1;
    }
    match GraphemeCursor::new(i, s.len(), true).is_boundary(s, 0) {
        Ok(false) => prev_grapheme(s, i),
        _ => i,
    }
}
fn next_grapheme(s: &str, i: usize) -> usize {
    GraphemeCursor::new(i, s.len(), true).next_boundary(s, 0).ok().flatten().unwrap_or(s.len())
}
fn prev_grapheme(s: &str, i: usize) -> usize {
    GraphemeCursor::new(i, s.len(), true).prev_boundary(s, 0).ok().flatten().unwrap_or(0)
}
/// Number of characters as a reader counts them.
pub(crate) fn count(s: &str) -> usize {
    if s.is_ascii() && !s.contains('\r') { s.len() } else { s.graphemes(true).count() }
}
/// The hard line around `i`, without its line break.
pub(super) fn paragraph(s: &str, i: usize) -> Range<usize> {
    let start = s[..i].rfind(['\n', '\r']).map_or(0, |p| p + 1);
    let end = s[i..].find(['\n', '\r']).map_or(s.len(), |p| i + p);
    start..end
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Class {
    Space,
    Word,
    Han,
    Kana,
    Punctuation,
    Other,
}

fn class(token: &str) -> Class {
    let Some(c) = token.chars().next() else { return Class::Other };
    match c {
        '\u{3400}'..='\u{4DBF}' | '\u{4E00}'..='\u{9FFF}' | '\u{F900}'..='\u{FAFF}' | '\u{20000}'..='\u{323AF}' | '々' | '〇' => Class::Han,
        '\u{3040}'..='\u{309F}' => Class::Kana,
        _ if c.is_whitespace() => Class::Space,
        _ if c.is_alphanumeric() || c == '_' => Class::Word,
        '\0'..='\u{206F}' | '\u{3000}'..='\u{303F}' | '\u{FF00}'..='\u{FFEF}' => Class::Punctuation,
        _ => Class::Other,
    }
}

/// Words, runs of spaces and runs of punctuation in one hard line. A run of Chinese
/// characters counts as one word: without a dictionary its parts are unknown, and
/// stopping at every character would make Ctrl+arrow the same as the plain arrow.
fn words(line: &str) -> Vec<(Range<usize>, Class)> {
    let mut out: Vec<(Range<usize>, Class)> = Vec::new();
    for (i, token) in line.split_word_bound_indices() {
        let c = class(token);
        match out.last_mut() {
            Some((r, last)) if *last == c && !matches!(c, Class::Word | Class::Other) => r.end = i + token.len(),
            _ => out.push((i..i + token.len(), c)),
        }
    }
    out
}

/// Where Ctrl+Right goes: the next word on Windows and Linux, the end of a word on macOS.
fn next_word(s: &str, i: usize) -> usize {
    let p = paragraph(s, i);
    if i >= p.end {
        return next_grapheme(s, i);
    }
    let tokens = words(&s[p.clone()]);
    let mut at = tokens.iter().position(|(r, _)| i - p.start < r.end).unwrap_or(0);
    let space = |k: usize| tokens.get(k).is_some_and(|(_, c)| *c == Class::Space);
    if MAC && space(at) && at + 1 < tokens.len() || !MAC && !space(at) && space(at + 1) {
        at += 1;
    }
    tokens.get(at).map_or(p.end, |(r, _)| p.start + r.end)
}
fn prev_word(s: &str, i: usize) -> usize {
    let p = paragraph(s, i);
    if i <= p.start {
        return prev_grapheme(s, i);
    }
    let tokens = words(&s[p.clone()]);
    let mut at = tokens.iter().rposition(|(r, _)| r.start < i - p.start).unwrap_or(0);
    if at > 0 && tokens[at].1 == Class::Space {
        at -= 1;
    }
    tokens.get(at).map_or(p.start, |(r, _)| p.start + r.start)
}
/// The word that contains the character at `i`.
pub(super) fn word_at(s: &str, i: usize) -> Range<usize> {
    let p = paragraph(s, i);
    let tokens = words(&s[p.clone()]);
    let hit = tokens.iter().find(|(r, _)| i - p.start < r.end).or(tokens.last());
    hit.map_or(i..i, |(r, _)| p.start + r.start..p.start + r.end)
}

/// The plain form of characters a Chinese input method types in full width.
pub(crate) fn half_width(c: char) -> Option<char> {
    match c {
        '。' => Some('.'),
        '\u{3000}' => Some(' '),
        '−' | '—' => Some('-'),
        '\u{FF01}'..='\u{FF5E}' => char::from_u32(c as u32 - 0xFEE0),
        _ => None,
    }
}

// --- Laid-out text ---------------------------------------------------------------

type LayoutFn<'a> = &'a mut dyn FnMut(&TextSpec, Option<f32>) -> Rc<TextLayout>;

#[derive(Clone, Debug)]
struct Para {
    /// First byte and length without the line break.
    start: usize,
    len: usize,
    top: f32,
    layout: Rc<TextLayout>,
}

/// Laid-out text, one entry per hard line.
#[derive(Debug, Default)]
pub(crate) struct Lines {
    text: String,
    style: TextStyle,
    wrap: Option<f32>,
    paras: Vec<Para>,
    pub size: Vec2,
}

impl PartialEq for Lines {
    /// What was laid out is the same, whether it was done once or twice.
    fn eq(&self, o: &Lines) -> bool {
        std::ptr::eq(self, o) || (self.wrap, self.size) == (o.wrap, o.size) && self.style == o.style && self.text == o.text
    }
}

impl Lines {
    /// Lay out `text`, keeping every paragraph of `old` that did not change.
    fn build(old: &Rc<Lines>, text: String, style: &TextStyle, wrap: Option<f32>, layout: LayoutFn) -> Rc<Lines> {
        let wrap = wrap.map(|w| w.max(16.0));
        let mut shape = |t: &str| {
            let mut spec = TextSpec::new(t, style.clone());
            spec.wrap = wrap.is_some();
            layout(&spec, wrap)
        };
        // Asking for one known paragraph tells whether fonts were changed meanwhile.
        let valid = old.style == *style
            && old.wrap == wrap
            && old.paras.first().is_some_and(|p| Rc::ptr_eq(&p.layout, &shape(&old.text[p.start..p.start + p.len])));
        if valid && old.text == text {
            return old.clone();
        }
        let mut ranges = Vec::new();
        let (mut at, bytes) = (0, text.as_bytes());
        while let Some(i) = text[at..].find(['\n', '\r']) {
            ranges.push(at..at + i);
            at += i + if bytes[at + i..].starts_with(b"\r\n") { 2 } else { 1 };
        }
        ranges.push(at..text.len());

        let same = |a: &Para, b: &Range<usize>| old.text[a.start..a.start + a.len] == text[b.clone()];
        let known: &[Para] = if valid { &old.paras } else { &[] };
        let head = known.iter().zip(&ranges).take_while(|(a, b)| same(a, b)).count();
        let most = known.len().min(ranges.len()) - head;
        let tail = known.iter().rev().zip(ranges.iter().rev()).take(most).take_while(|(a, b)| same(a, b)).count();

        let (n, mut top, mut width) = (ranges.len(), 0.0, 0.0f32);
        let mut paras = Vec::with_capacity(n);
        for (i, r) in ranges.into_iter().enumerate() {
            let layout = if i < head {
                known[i].layout.clone()
            } else if n - i <= tail {
                known[known.len() - (n - i)].layout.clone()
            } else {
                shape(&text[r.clone()])
            };
            let size = layout.size;
            paras.push(Para { start: r.start, len: r.len(), top, layout });
            top += size.y;
            width = width.max(size.x);
        }
        Rc::new(Lines { text, style: style.clone(), wrap, paras, size: vec2(width, top) })
    }
    /// Text that waits for its layout. `empty` is the layout of nothing.
    fn blank(text: String, style: &TextStyle, empty: Rc<TextLayout>) -> Rc<Lines> {
        let height = empty.size.y * (1 + text.matches('\n').count()) as f32;
        let paras = vec![Para { start: 0, len: text.len(), top: 0.0, layout: empty }];
        Rc::new(Lines { text, style: style.clone(), wrap: None, paras, size: vec2(0.0, height) })
    }
    fn line_height(&self) -> f32 {
        (self.style.size * self.style.line_height).max(1.0)
    }
    fn para(&self, index: usize) -> Option<&Para> {
        self.paras.get(self.paras.partition_point(|p| p.start <= index).max(1) - 1)
    }
    /// Caret rectangle, zero wide. `upstream` keeps it at the end of the upper line when
    /// `index` is where a long line was broken.
    fn caret(&self, index: usize, upstream: bool) -> Rect {
        let Some(p) = self.para(index) else { return rect(0.0, 0.0, 0.0, self.line_height()) };
        let local = (index - p.start).min(p.len);
        let mut c = p.layout.caret(local);
        if upstream && local > 0 {
            let before = prev_grapheme(&self.text[p.start..p.start + p.len], local);
            if let Some(r) = p.layout.selection(before..local).first()
                && r.y < c.y - 0.5
            {
                c = rect(r.right(), r.y, 0.0, r.h);
            }
        }
        c.translate(vec2(0.0, p.top))
    }
    /// The caret position closest to a point.
    fn hit(&self, at: Vec2) -> (usize, bool) {
        let i = self.paras.partition_point(|p| p.top <= at.y).max(1) - 1;
        let Some(p) = self.paras.get(i) else { return (0, false) };
        let text = &self.text[p.start..p.start + p.len];
        let mut local = p.layout.hit(vec2(at.x, at.y - p.top)).min(p.len);
        let floor = snap(text, local);
        if floor != local {
            // Between the parts of one emoji: take the nearer side of it.
            let next = next_grapheme(text, floor);
            let (a, b) = (p.layout.caret(floor).x, p.layout.caret(next).x);
            local = if (at.x - a).abs() <= (at.x - b).abs() { floor } else { next };
        }
        let index = p.start + local;
        let upstream = local > 0 && self.caret(index, false).y > at.y.max(0.0);
        (index, upstream)
    }
    /// Start of the character that contains the point.
    fn under(&self, at: Vec2) -> usize {
        let (i, upstream) = self.hit(at);
        let c = self.caret(i, upstream);
        let start = self.para(i).map_or(0, |p| p.start);
        if at.x < c.x && i > start { prev_grapheme(&self.text, i) } else { i }
    }
    /// First and last caret position of the visual line around `index`.
    fn line(&self, index: usize, upstream: bool) -> Range<usize> {
        let Some(p) = self.para(index) else { return 0..0 };
        let mut local = (index - p.start).min(p.len);
        if upstream && local > 0 {
            local = prev_grapheme(&self.text[p.start..p.start + p.len], local);
        }
        let r = p.layout.line_range(local);
        p.start + r.start..p.start + r.end
    }
    /// Highlight rectangles, top to bottom. Paragraphs `show` turns down are left out.
    fn selection(&self, range: &Range<usize>, show: impl Fn(Rect) -> bool) -> Vec<Rect> {
        let mut out: Vec<Rect> = Vec::new();
        if range.is_empty() {
            return out;
        }
        let first = self.paras.partition_point(|p| p.start + p.len < range.start);
        for p in &self.paras[first.min(self.paras.len())..] {
            if p.start >= range.end {
                break;
            }
            if !show(rect(0.0, p.top, self.size.x.max(1.0), p.layout.size.y)) {
                continue;
            }
            let (a, b) = (range.start.max(p.start) - p.start, range.end.min(p.start + p.len) - p.start);
            let old = out.len();
            out.extend(p.layout.selection(a..b).into_iter().map(|r| r.translate(vec2(0.0, p.top))));
            if range.end > p.start + p.len {
                // The line break is selected too and shows as a small tail.
                let w = self.line_height() * 0.25;
                match out.get_mut(old..).and_then(|n| n.last_mut()) {
                    Some(r) if b == p.len => r.w += w,
                    _ => out.push(Rect { w, ..p.layout.caret(a).translate(vec2(0.0, p.top)) }),
                }
            }
        }
        out
    }
}

// --- Caret, selection and history --------------------------------------------------

/// Which edits may be undone together.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Kind {
    Type,
    Erase,
    EraseAhead,
    Other,
}

#[derive(Clone, Debug)]
struct Step {
    at: usize,
    removed: String,
    inserted: String,
    before: (usize, usize),
    kind: Kind,
    time: f64,
}

#[derive(Clone, Debug)]
struct Preedit {
    text: String,
    /// The part being converted, or an empty range at the caret.
    cursor: Option<Range<usize>>,
}

/// How a text may be edited.
#[derive(Clone, Default)]
pub(crate) struct EditOptions {
    pub multiline: bool,
    pub read_only: bool,
    /// Show dots.
    pub masked: bool,
    /// Keep input methods away: passwords, codes and numbers.
    pub no_ime: bool,
    /// Typing replaces what follows, as in a row of single-character boxes.
    pub overwrite: bool,
    /// The widget handles the pointer itself.
    pub no_pointer: bool,
    pub max_length: Option<usize>,
    pub filter: Option<Rc<dyn Fn(char) -> bool>>,
    /// What a line break becomes in a single line, a space if not set.
    pub line_break: Option<char>,
    /// Enter does not break the line; Shift+Enter does.
    pub enter_submits: bool,
    pub escape_clears: bool,
    /// The first click selects everything, for fields that are usually replaced as a whole.
    pub select_all: bool,
}

/// What is remembered about an edited text between frames.
#[derive(Default)]
pub(crate) struct EditState {
    /// The value as this state last saw it, to notice changes from outside.
    text: String,
    known: bool,
    anchor: usize,
    head: usize,
    upstream: bool,
    /// Column that Up and Down try to keep.
    goal: Option<f32>,
    preedit: Option<Preedit>,
    undo: Vec<Step>,
    redo: Vec<Step>,
    /// The next edit starts a new step.
    sealed: bool,

    clicks: u8,
    click: (f64, Vec2),
    /// What the first click selected; dragging extends by whole units.
    unit: Range<usize>,
    dragging: bool,
    /// Select everything once the button is released.
    whole: bool,

    lines: Rc<Lines>,
    /// Where the text is heading, sideways or, in an area, downwards.
    scroll: f32,
    /// Frames for which the caret is kept in view.
    follow: u8,
    touched: f64,
    focused: bool,
    sized: bool,
    /// Where the glow starts.
    from: Vec2,
}

impl Trim for EditState {
    fn trim(&mut self) {
        self.lines = Rc::default();
    }
}

impl EditState {
    fn selection(&self) -> Range<usize> {
        self.anchor.min(self.head)..self.anchor.max(self.head)
    }
    /// Notice when the value was changed by someone else.
    fn sync(&mut self, value: &str) {
        if !self.known {
            self.known = true;
            self.text = value.to_string();
            (self.anchor, self.head) = (value.len(), value.len());
            return;
        }
        if self.text == value {
            return;
        }
        // Keep the caret beside the text it was next to.
        let old = std::mem::replace(&mut self.text, value.to_string());
        let max = old.len().min(value.len());
        let head = old.bytes().zip(value.bytes()).take_while(|(a, b)| a == b).count();
        let tail = old.bytes().rev().zip(value.bytes().rev()).take(max - head).take_while(|(a, b)| a == b).count();
        let map = |i: usize| {
            let j = if i <= head {
                i
            } else if i >= old.len() - tail {
                value.len() - old.len().saturating_sub(i)
            } else {
                i.min(value.len() - tail)
            };
            snap(value, j)
        };
        (self.anchor, self.head) = (map(self.anchor), map(self.head));
        self.upstream = false;
        self.goal = None;
        self.unit = self.head..self.head;
        // Old steps do not fit the new text.
        self.undo.clear();
        self.redo.clear();
        self.sealed = true;
    }
    fn select(&mut self, anchor: usize, head: usize) {
        (self.anchor, self.head) = (anchor, head);
        self.upstream = false;
        self.goal = None;
        self.sealed = true;
    }
    fn replace(&mut self, value: &mut String, range: Range<usize>, with: &str, kind: Kind, now: f64) {
        let removed = value[range.clone()].to_string();
        if removed.is_empty() && with.is_empty() {
            return;
        }
        value.replace_range(range.clone(), with);
        self.text.clone_from(value);
        self.redo.clear();
        let merged = !self.sealed
            && self.undo.last_mut().is_some_and(|s| {
                let space = |c: Option<char>| c.is_some_and(char::is_whitespace);
                let fits = s.kind == kind
                    && now - s.time < 3.0
                    && match kind {
                        Kind::Type => {
                            removed.is_empty()
                                && range.start == s.at + s.inserted.len()
                                && !with.contains('\n')
                                // Undo goes back word by word.
                                && !(space(with.chars().next()) && !space(s.inserted.chars().last()))
                        }
                        Kind::Erase => range.end == s.at,
                        Kind::EraseAhead => range.start == s.at,
                        Kind::Other => false,
                    };
                if fits {
                    match kind {
                        Kind::Erase => {
                            s.at = range.start;
                            s.removed.insert_str(0, &removed);
                        }
                        Kind::EraseAhead => s.removed.push_str(&removed),
                        _ => s.inserted.push_str(with),
                    }
                    s.time = now;
                }
                fits
            });
        if !merged {
            if self.undo.len() >= 500 {
                self.undo.remove(0);
            }
            let before = (self.anchor, self.head);
            self.undo.push(Step { at: range.start, removed, inserted: with.to_string(), before, kind, time: now });
        }
        let at = range.start + with.len();
        self.select(at, at);
        // The button may still be held after selecting, and the old place may be gone.
        self.unit = at..at;
        self.sealed = false;
    }
    /// Put text in place of the selection. Returns `false` if some of it was not allowed.
    fn insert(&mut self, value: &mut String, text: &str, o: &EditOptions, kind: Kind, now: f64) -> bool {
        let text = if text.contains('\r') { text.replace("\r\n", "\n").replace('\r', "\n") } else { text.to_string() };
        let text = if o.multiline { &*text } else { text.trim_end_matches('\n') };
        let mut all = true;
        let mut clean = String::with_capacity(text.len());
        for c in text.chars() {
            let c = match c {
                '\n' if !o.multiline => o.line_break.unwrap_or(' '),
                '\t' if !o.multiline => ' ',
                _ => c,
            };
            if c.is_control() && c != '\n' && c != '\t' {
                continue;
            }
            match &o.filter {
                Some(f) if !f(c) => match half_width(c).filter(|h| f(*h)) {
                    Some(h) => clean.push(h),
                    None => all = false,
                },
                _ => clean.push(c),
            }
        }
        let mut sel = self.selection();
        if o.overwrite && o.max_length.is_some_and(|m| m > 1 && count(&clean) >= m) {
            // A whole code takes the place of what is there, wherever the caret is.
            sel = 0..value.len();
        } else if o.overwrite && sel.is_empty() {
            for _ in 0..count(&clean) {
                sel.end = next_grapheme(value, sel.end);
            }
        }
        if let Some(max) = o.max_length {
            let room = max.saturating_sub(count(&value[..sel.start]) + count(&value[sel.end..]));
            if let Some((cut, _)) = clean.grapheme_indices(true).nth(room) {
                clean.truncate(cut);
                all = false;
            }
        }
        // Nothing left of it: keep what was selected.
        if !clean.is_empty() {
            self.replace(value, sel, &clean, kind, now);
        }
        all
    }
    fn erase(&mut self, value: &mut String, range: Range<usize>, kind: Kind, now: f64) {
        let sel = self.selection();
        if sel.is_empty() { self.replace(value, range, "", kind, now) } else { self.replace(value, sel, "", Kind::Other, now) }
    }
    fn undo(&mut self, value: &mut String) -> bool {
        let Some(s) = self.undo.pop() else { return false };
        value.replace_range(s.at..s.at + s.inserted.len(), &s.removed);
        self.text.clone_from(value);
        self.select(s.before.0, s.before.1);
        self.unit = s.before.1..s.before.1;
        self.redo.push(s);
        true
    }
    fn redo(&mut self, value: &mut String) -> bool {
        let Some(s) = self.redo.pop() else { return false };
        value.replace_range(s.at..s.at + s.removed.len(), &s.inserted);
        self.text.clone_from(value);
        let at = s.at + s.inserted.len();
        self.select(at, at);
        self.unit = at..at;
        self.undo.push(s);
        true
    }

    /// The text as it is drawn: masked, on one line, with the composition in place.
    fn shown(&self, value: &str, o: &EditOptions) -> String {
        let plain = |t: &str| {
            if o.masked {
                BULLET.repeat(count(t))
            } else if o.multiline {
                t.to_string()
            } else {
                // One byte for one byte, so that positions stay the same.
                t.replace(['\n', '\r', '\t'], " ")
            }
        };
        match &self.preedit {
            None => plain(value),
            Some(p) => {
                let s = self.selection();
                plain(&value[..s.start]) + &plain(&p.text) + &plain(&value[s.end..])
            }
        }
    }
    /// Bytes `t` takes up in the shown text.
    fn shown_len(t: &str, o: &EditOptions) -> usize {
        if o.masked { count(t) * BULLET.len() } else { t.len() }
    }
    /// Position in the shown text for a position in the value.
    fn to_shown(value: &str, i: usize, o: &EditOptions) -> usize {
        Self::shown_len(&value[..i], o)
    }
    fn to_value(value: &str, i: usize, o: &EditOptions) -> usize {
        if o.masked {
            value.grapheme_indices(true).nth(i / BULLET.len()).map_or(value.len(), |(i, _)| i)
        } else {
            i.min(value.len())
        }
    }
}

// --- Editing -------------------------------------------------------------------------

/// What a text field reports.
#[derive(Clone, Copy, Debug)]
pub struct TextResponse {
    /// `changed` is set in the frame in which the user changed the text.
    pub response: Response,
    /// Enter was pressed.
    pub submitted: bool,
    /// The keyboard focus went elsewhere in this frame.
    pub lost_focus: bool,
}

impl Deref for TextResponse {
    type Target = Response;
    fn deref(&self) -> &Response {
        &self.response
    }
}

/// Colours and texts for [`Edit::line`] and [`Edit::area`].
#[derive(Clone)]
pub(crate) struct EditLook {
    pub color: Color,
    pub placeholder: Option<Arc<str>>,
    pub placeholder_color: Color,
    /// Moves the text down, to make room for a label above it.
    pub dy: f32,
    /// Width the text asks for when the layout leaves it open.
    pub width: f32,
}

impl EditLook {
    pub fn new(t: &Theme, placeholder: Option<Arc<str>>) -> Self {
        EditLook { color: t.text, placeholder, placeholder_color: t.text_tertiary, dy: 0.0, width: finite(140.0 * t.scale) }
    }
}

/// One frame of editing. [`Edit::begin`] handles input, [`Edit::line`] or [`Edit::area`]
/// draw the text inside the node `id`, [`Edit::end`] stores the state.
pub(crate) struct Edit {
    pub id: Id,
    pub resp: Response,
    pub submitted: bool,
    pub lost_focus: bool,
    /// Some of what was typed is not allowed here.
    pub rejected: bool,
    pub font: TextStyle,
    opts: EditOptions,
    st: EditState,
}

/// Everything needed to draw text with caret and selection.
struct TextPaint {
    lines: Rc<Lines>,
    color: Color,
    selection: Option<(Range<usize>, Color)>,
    /// The composition and the part of it being converted.
    preedit: Option<(Range<usize>, Range<usize>)>,
    accent: Color,
    /// Rectangle, opacity and the length of the tail it draws behind it.
    caret: Option<(Rect, f32, f32)>,
    /// Corners of the selection.
    round: f32,
}

impl TextPaint {
    fn draw(&self, p: &mut Painter, origin: Vec2) {
        let lines = &self.lines;
        if let Some((range, color)) = &self.selection {
            let rects = lines.selection(range, |r| p.is_visible(r.translate(origin)));
            paint_selection(p, &rects, origin, *color, self.round);
        }
        for q in &lines.paras {
            p.text(&q.layout, origin + vec2(0.0, q.top), self.color);
        }
        if let Some((all, clause)) = &self.preedit {
            let h = lines.line_height();
            for (range, w, c) in [(all, 1.0, self.color.fade(0.55)), (clause, 2.0, self.accent)] {
                for r in lines.selection(range, |_| true) {
                    let y = origin.y + r.bottom() - h * 0.1;
                    p.rect(rect(origin.x + r.x, y, (r.w - 0.5).max(1.0), w), w * 0.5, c);
                }
            }
        }
        if let Some((r, alpha, tail)) = self.caret {
            let r = r.translate(origin);
            let c = self.accent.fade(alpha);
            if tail.abs() > 0.5 {
                let x = if tail > 0.0 { r.x - tail } else { r.right() };
                let (a, b) = if tail > 0.0 { (c.fade(0.0), c.fade(0.7)) } else { (c.fade(0.7), c.fade(0.0)) };
                p.rect(rect(x, r.y, tail.abs(), r.h), 0.0, Fill::horizontal(a, b));
            }
            p.rect(r, r.w * 0.5, c);
        }
    }
}

/// A highlight in one piece: corners are only round where no other line continues it.
pub(crate) fn paint_selection(p: &mut Painter, rects: &[Rect], origin: Vec2, color: Color, radius: f32) {
    let px = p.scale_factor();
    let snap = |v: f32| (v * px).round() / px;
    for (i, r) in rects.iter().enumerate() {
        let near = |k: Option<usize>, x: f32| {
            k.and_then(|k| rects.get(k)).is_some_and(|o| {
                let touching = (o.bottom() - r.y).abs() < 1.0 || (r.bottom() - o.y).abs() < 1.0;
                touching && x > o.x - 0.5 && x < o.right() + 0.5
            })
        };
        let corner = |k: Option<usize>, x: f32| if near(k, x) { 0.0 } else { radius };
        let (up, down) = (i.checked_sub(1), Some(i + 1));
        let radii = Radii::new(corner(up, r.x), corner(up, r.right()), corner(down, r.right()), corner(down, r.x));
        let (y0, y1) = (snap(origin.y + r.y), snap(origin.y + r.bottom()));
        p.rect(rect(origin.x + r.x, y0, r.w, y1 - y0), radii, color);
    }
}

/// Opacity of a caret that has not moved for `idle` seconds, and when it changes next.
/// It fades instead of flashing, and rests after a while so that nothing is redrawn.
fn blink(idle: f32) -> (f32, Option<f32>) {
    const HOLD: f32 = 0.55;
    const FADE: f32 = 0.16;
    const OFF: f32 = 0.32;
    const CYCLE: f32 = 1.12;
    const TIMES: f32 = 12.0;
    const FRAME: f32 = 1.0 / 30.0;
    let ease = |t: f32| t * t * (3.0 - 2.0 * t);
    if idle < HOLD {
        return (1.0, Some(HOLD - idle));
    }
    let t = idle - HOLD;
    if t >= CYCLE * TIMES {
        return (1.0, None);
    }
    let t = t % CYCLE;
    if t < FADE {
        (1.0 - ease(t / FADE), Some(FRAME))
    } else if t < FADE + OFF {
        (0.0, Some(FADE + OFF - t))
    } else if t < FADE * 2.0 + OFF {
        (ease((t - FADE - OFF) / FADE), Some(FRAME))
    } else {
        (1.0, Some(CYCLE - t))
    }
}

/// Modifiers that still type characters: none, Shift, or AltGr.
fn types(m: Modifiers) -> bool {
    if MAC { !m.logo && !m.ctrl } else { m.ctrl == m.alt && !m.logo }
}

fn wants(key: Key, m: Modifiers, o: &EditOptions, empty: bool) -> bool {
    match key {
        // Alt+arrows go back and forward elsewhere, except on macOS.
        Key::Left | Key::Right | Key::Home | Key::End | Key::Backspace | Key::Delete => MAC || !m.alt,
        Key::Up | Key::Down | Key::PageUp | Key::PageDown => o.multiline && (MAC || !m.alt),
        Key::Enter => !m.alt && (MAC || !m.logo),
        Key::Space => types(m),
        Key::Escape => o.escape_clears && !empty && !o.read_only,
        Key::Char(c) => types(m) || (m.command() && !m.alt && "acxvzy".contains(c)),
        _ => false,
    }
}

impl Edit {
    /// Handle this frame's input for the text edited in node `id`.
    pub fn begin(ui: &mut Ui, id: Id, value: &mut String, font: TextStyle, opts: EditOptions) -> Edit {
        // One line is selected sideways; a finger that goes up or down is meant for the page.
        // Several lines are scrolled with a finger, unless it rests first.
        let drag = if opts.multiline { Sense::DRAG_HELD } else { Sense::DRAG_SIDEWAYS };
        let resp = ui.interact(id, drag | Sense::FOCUS);
        ui.is_field(id);
        ui.uses_heavy::<EditState>(id);
        let st = ui.with_state(id, |s: &mut EditState| std::mem::take(s));
        let mut e = Edit { id, resp, submitted: false, lost_focus: false, rejected: false, font, opts, st };
        e.st.sync(value);
        if resp.hovered || resp.pressed {
            ui.set_cursor(CursorIcon::Text);
        }
        if resp.secondary_clicked {
            ui.focus(id);
        }
        let focused = resp.enabled && ui.has_focus(id);
        e.resp.focused = focused;
        if focused && !e.st.focused {
            e.st.sealed = true;
            e.st.touched = ui.time();
            e.st.follow = 3;
            let r = resp.rect;
            e.st.from = if resp.press_started { resp.pointer.unwrap_or(r.center()) } else { vec2(r.x + 12.0 * row_scale(ui), r.center().y) };
            let tab = resp.focus_visible && !e.opts.multiline && !e.opts.overwrite;
            if !resp.press_started && (tab || e.opts.select_all) {
                // Arriving with Tab selects everything, ready to be replaced.
                e.st.select(0, value.len());
            }
            e.st.whole = resp.press_started && e.opts.select_all;
        }
        if !focused && e.st.focused {
            e.lost_focus = true;
            e.st.preedit = None;
            e.st.sealed = true;
            e.st.dragging = false;
            if !e.opts.multiline {
                e.st.scroll = 0.0;
            }
        }
        e.st.focused = focused;
        if e.st.preedit.is_none() && !e.opts.no_pointer {
            e.pointer(ui, value);
        }
        if e.st.whole && !resp.pressed && !resp.press_started {
            e.st.whole = false;
            if focused && e.st.selection().is_empty() {
                e.st.select(0, value.len());
            }
        }
        if focused {
            e.keyboard(ui, value);
            if e.st.preedit.is_some() || wants(Key::Escape, Modifiers::NONE, &e.opts, value.is_empty()) {
                ui.keep_escape(id);
            }
        }
        e.menu(ui, value);
        e
    }

    /// The menu for a right click: cut, copy, paste and so on.
    fn menu(&mut self, ui: &mut Ui, value: &mut String) {
        if !self.resp.enabled || self.opts.no_pointer {
            return;
        }
        let editable = !self.opts.read_only;
        let chosen = self.st.selection();
        let can_copy = !chosen.is_empty() && !self.opts.masked;
        let all = chosen.len() < value.len();
        let (undo, redo) = (!self.st.undo.is_empty(), !self.st.redo.is_empty());
        let key = |k: &str| if MAC { format!("⌘{k}") } else { format!("Ctrl+{k}") };
        let mut picked = None;
        super::ContextMenu::new(&self.resp).show(ui, |m| {
            let mut entry = |m: &mut super::MenuUi, icon, name: &str, keys: &str, on: bool| {
                let label = m.ui().tr(name);
                let mut item = m.item(label).shortcut(key(keys)).enabled(on);
                if let Some(i) = icon {
                    item = item.icon(i);
                }
                if item.clicked() {
                    picked = keys.chars().next_back();
                }
            };
            if editable {
                entry(m, Some(icons::UNDO), "Undo", "Z", undo);
                entry(m, Some(icons::REDO), "Redo", "Y", redo);
                m.separator();
                entry(m, Some(icons::CUT), "Cut", "X", can_copy);
            }
            entry(m, Some(icons::COPY), "Copy", "C", can_copy);
            if editable {
                entry(m, Some(icons::PASTE), "Paste", "V", true);
            }
            m.separator();
            entry(m, None, "Select all", "A", all);
        });
        if let Some(c) = picked {
            let (now, before) = (ui.time(), value.clone());
            self.command(ui, value, c.to_ascii_lowercase(), false, now);
            self.resp.changed |= *value != before;
            self.st.touched = now;
            ui.focus(self.id);
        }
    }

    /// What Ctrl (Cmd on macOS) and a letter do.
    fn command(&mut self, ui: &mut Ui, value: &mut String, c: char, shift: bool, now: f64) {
        let editable = !self.opts.read_only;
        let sel = self.st.selection();
        match c {
            'a' => self.st.select(0, value.len()),
            'c' | 'x' if !sel.is_empty() && !self.opts.masked => {
                ui.copy_text(&value[sel.clone()]);
                if c == 'x' && editable {
                    self.st.replace(value, sel, "", Kind::Other, now);
                }
            }
            'v' if editable => {
                if let Some(t) = ui.clipboard_text() {
                    self.insert(value, &t, Kind::Other, now);
                }
            }
            'z' | 'y' if editable => {
                if c == 'y' || shift { self.st.redo(value) } else { self.st.undo(value) };
            }
            _ => {}
        }
    }

    fn text_id(&self) -> Id {
        self.id.with("text")
    }
    fn wrap(&self, ui: &Ui) -> Option<f32> {
        self.opts.multiline.then(|| ui.rect_of(self.text_id()).map(|r| r.w)).flatten()
    }
    /// Bring the layout up to date with the text.
    fn layout(&mut self, ui: &mut Ui, value: &str) -> Rc<Lines> {
        let (shown, wrap) = (self.st.shown(value, &self.opts), self.wrap(ui));
        self.st.lines = if self.opts.multiline && wrap.is_none() && shown.len() > 10_000 {
            // The width comes with the first layout, and a long text is too much work to do twice.
            Lines::blank(shown, &self.font, ui.layout_text(&TextSpec::new("", self.font.clone()), None))
        } else {
            Lines::build(&self.st.lines, shown, &self.font, wrap, &mut |s, w| ui.layout_text(s, w))
        };
        self.st.lines.clone()
    }
    fn view(&self, ui: &Ui) -> Rect {
        ui.rect_of(self.id.with("view")).unwrap_or_default()
    }

    fn pointer(&mut self, ui: &mut Ui, value: &str) {
        let r = self.resp;
        let Some(p) = r.pointer else { return };
        let started = r.press_started;
        if !(started || r.pressed || r.secondary_clicked || r.drag_stopped) {
            self.st.dragging = false;
            return;
        }
        let view = self.view(ui);
        let Some(canvas) = ui.rect_of(self.text_id()) else { return };
        let lines = self.layout(ui, value);
        let multi = self.opts.multiline;
        let at = |p: Vec2, scroll: f32| if multi { p - canvas.min() } else { vec2(p.x - canvas.x - PAD + scroll, 0.0) };
        let now = ui.time();
        let o = self.opts.clone();
        let place = |local: Vec2| {
            let (i, up) = lines.hit(local);
            (EditState::to_value(value, i, &o), up)
        };
        let word = |local: Vec2| {
            if o.masked { 0..value.len() } else { word_at(value, EditState::to_value(value, lines.under(local), &o)) }
        };
        let drawn = if multi { 0.0 } else { ui.animate(self.id.with("scroll"), self.st.scroll, GLIDE) };
        let st = &mut self.st;
        if r.secondary_clicked {
            // Keep a selection that is clicked, for the menu. Both of its ends belong to it, so
            // it also stays after a click beside a text that is selected as a whole.
            let (i, up) = place(at(p, drawn));
            let sel = st.selection();
            if sel.is_empty() || i < sel.start || i > sel.end {
                st.select(i, i);
                st.upstream = up;
            }
            st.touched = now;
        } else if started {
            let again = now - st.click.0 < 0.4 && st.click.1.distance(p) < 5.0;
            st.clicks = if again { st.clicks % 3 + 1 } else { 1 };
            st.click = (now, p);
            st.dragging = false;
            st.touched = now;
            let local = at(p, drawn);
            let (i, up) = place(local);
            if ui.modifiers().shift {
                let anchor = st.anchor;
                st.select(anchor, i);
                st.unit = anchor..anchor;
                st.clicks = 1;
            } else {
                st.unit = match st.clicks {
                    1 => i..i,
                    2 => word(local),
                    _ => paragraph(value, i),
                };
                st.select(st.unit.start, st.unit.end);
            }
            st.upstream = up && st.clicks == 1;
        } else if r.pressed {
            st.dragging |= st.click.1.distance(p) > 3.0;
            if !st.dragging {
                return;
            }
            // Past the edge the text moves by itself, faster the further out.
            let (over, size) = if multi {
                ((p.y - view.y).min(0.0) + (p.y - view.bottom()).max(0.0), view.h)
            } else {
                ((p.x - view.x).min(0.0) + (p.x - view.right()).max(0.0), view.w)
            };
            if over != 0.0 {
                let content = if multi { canvas.h + 2.0 * (canvas.y + st.scroll_now(ui, self.id) - view.y) } else { lines.size.x + PAD * 2.0 };
                let before = st.scroll;
                let speed = over.signum() * (80.0 + over.abs() * 9.0).min(1500.0);
                st.scroll = (st.scroll + speed * ui.dt()).clamp(0.0, (content - size).max(0.0));
                if st.scroll != before {
                    ui.request_repaint();
                }
                if multi {
                    ui.scroll_to(self.id.with("area"), vec2(0.0, st.scroll));
                }
            } else if multi {
                st.scroll = st.scroll_now(ui, self.id);
            }
            let inside = if multi { vec2(p.x, view.clamp_point(p).y) } else { vec2(view.clamp_point(p).x, p.y) };
            let local = at(inside, drawn);
            let (i, up) = place(local);
            let (anchor, head) = match st.clicks {
                2 | 3 => {
                    let u = if st.clicks == 2 { word(local) } else { paragraph(value, i) };
                    if u.start < st.unit.start { (st.unit.end, u.start) } else { (st.unit.start, u.end.max(st.unit.end)) }
                }
                _ => (st.unit.start, i),
            };
            if (anchor, head) != (st.anchor, st.head) {
                st.select(anchor, head);
                st.touched = now;
            }
            st.upstream = up && st.clicks < 2;
        } else {
            // Released: a click on a half hidden letter brings it into view.
            st.dragging = false;
            st.follow = 3;
        }
    }

    fn keyboard(&mut self, ui: &mut Ui, value: &mut String) {
        let mut composing = self.st.preedit.is_some();
        let (o, empty) = (&self.opts, value.is_empty());
        let mut events = Vec::new();
        ui.consume_events(|e, m| {
            let mine = match e {
                Event::Text(_) | Event::ImeCommit(_) => true,
                Event::ImePreedit { text, .. } => {
                    composing = !text.is_empty();
                    true
                }
                // While text is being composed all keys belong to the input method.
                Event::Key { key, .. } => composing || wants(*key, m, o, empty),
                _ => false,
            };
            if mine {
                events.push((e.clone(), m));
            }
            mine
        });
        let before = value.clone();
        for (e, m) in events {
            let now = ui.time();
            self.st.touched = now;
            self.st.follow = 3;
            match e {
                Event::Text(t) if types(m) && !self.opts.read_only => self.insert(value, &t, Kind::Type, now),
                Event::ImeCommit(t) => {
                    self.st.preedit = None;
                    if !self.opts.read_only {
                        self.insert(value, &t, Kind::Other, now);
                    }
                }
                Event::ImePreedit { text, cursor } if !self.opts.read_only => {
                    let at = |i: usize| snap(&text, i);
                    let cursor = cursor.map(|(a, b)| at(a.min(b))..at(a.max(b)));
                    self.st.preedit = (!text.is_empty()).then_some(Preedit { text, cursor });
                }
                Event::Key { key, .. } if self.st.preedit.is_none() => self.key(ui, value, key, m),
                _ => {}
            }
        }
        self.resp.changed |= *value != before;
    }

    fn insert(&mut self, value: &mut String, text: &str, kind: Kind, now: f64) {
        if !self.st.insert(value, text, &self.opts, kind, now) {
            self.rejected = true;
        }
    }

    fn key(&mut self, ui: &mut Ui, value: &mut String, key: Key, m: Modifiers) {
        let now = ui.time();
        let word = if MAC { m.alt } else { m.ctrl };
        // Command+arrow goes to the edge on macOS.
        let edge = MAC && m.logo;
        let editable = !self.opts.read_only;
        let line = |e: &mut Edit, ui: &mut Ui, value: &str| {
            if e.opts.multiline { e.layout(ui, value).line(e.st.head, e.st.upstream) } else { 0..value.len() }
        };
        match key {
            Key::Left | Key::Right => {
                let back = key == Key::Left;
                let sel = self.st.selection();
                let to = if edge {
                    let l = line(self, ui, value);
                    if back { l.start } else { l.end }
                } else if word && self.opts.masked {
                    // Do not give away where the words of a password are.
                    if back { 0 } else { value.len() }
                } else if word {
                    if back { prev_word(value, self.st.head) } else { next_word(value, self.st.head) }
                } else if !sel.is_empty() && !m.shift {
                    if back { sel.start } else { sel.end }
                } else if back {
                    prev_grapheme(value, self.st.head)
                } else {
                    next_grapheme(value, self.st.head)
                };
                self.go(to, m.shift);
                self.st.upstream = edge && !back;
            }
            Key::Home | Key::End => {
                let all = m.ctrl || edge;
                let l = if all { 0..value.len() } else { line(self, ui, value) };
                self.go(if key == Key::Home { l.start } else { l.end }, m.shift);
                self.st.upstream = key == Key::End && !all;
            }
            Key::Up | Key::Down | Key::PageUp | Key::PageDown => {
                let up = matches!(key, Key::Up | Key::PageUp);
                if edge {
                    self.go(if up { 0 } else { value.len() }, m.shift);
                    return;
                }
                let lines = self.layout(ui, value);
                let c = lines.caret(self.st.head, self.st.upstream);
                let x = self.st.goal.unwrap_or(c.x);
                let step = if matches!(key, Key::Up | Key::Down) { c.h } else { (self.view(ui).h - c.h).max(c.h) };
                let y = c.center().y + if up { -step } else { step };
                let (to, upstream) = if y < 0.0 {
                    (0, false)
                } else if y > lines.size.y {
                    (value.len(), false)
                } else {
                    lines.hit(vec2(x, y))
                };
                self.go(to, m.shift);
                self.st.upstream = upstream;
                self.st.goal = Some(x);
            }
            Key::Backspace if editable => {
                let h = self.st.head;
                let from = if edge {
                    line(self, ui, value).start
                } else if word {
                    if self.opts.masked { 0 } else { prev_word(value, h) }
                } else {
                    prev_grapheme(value, h)
                };
                self.st.erase(value, from.min(h)..h, Kind::Erase, now);
            }
            Key::Delete if editable => {
                let h = self.st.head;
                let to = if word { if self.opts.masked { value.len() } else { next_word(value, h) } } else { next_grapheme(value, h) };
                self.st.erase(value, h..to.max(h), Kind::EraseAhead, now);
            }
            Key::Enter => {
                let breaks = self.opts.multiline && !m.command() && (!self.opts.enter_submits || m.shift);
                if breaks && editable {
                    self.insert(value, "\n", Kind::Type, now);
                } else if !breaks {
                    self.submitted = true;
                    self.st.sealed = true;
                }
            }
            Key::Escape if editable => self.clear(value, now),
            Key::Char(c) if m.command() && !m.alt => self.command(ui, value, c, m.shift, now),
            _ => {}
        }
    }
    fn go(&mut self, to: usize, extend: bool) {
        let anchor = if extend { self.st.anchor } else { to };
        self.st.select(anchor, to);
    }

    // --- For the widgets ---

    /// Caret position in the value.
    pub fn caret(&self) -> usize {
        self.st.head
    }
    pub fn selection(&self) -> Range<usize> {
        self.st.selection()
    }
    pub fn select(&mut self, range: Range<usize>, value: &str) {
        self.st.sync(value);
        self.st.select(snap(value, range.start), snap(value, range.end));
        self.st.follow = 3;
    }
    /// Remove everything; it can be undone.
    pub fn clear(&mut self, value: &mut String, now: f64) {
        self.resp.changed |= !value.is_empty();
        self.st.replace(value, 0..value.len(), "", Kind::Other, now);
        self.st.touched = now;
    }
    /// Replace everything as one step.
    pub fn set(&mut self, value: &mut String, text: &str, now: f64) {
        if value != text {
            self.resp.changed = true;
            self.st.replace(value, 0..value.len(), text, Kind::Other, now);
        }
        self.st.select(value.len(), value.len());
        (self.st.touched, self.st.follow) = (now, 3);
    }

    /// Everything that is drawn, from the layout of this frame.
    fn paint(&mut self, ui: &mut Ui, value: &str, look: &EditLook) -> (TextPaint, Rect) {
        let t = ui.theme();
        // The widget may have tidied up the text since `begin`.
        self.st.sync(value);
        let lines = self.layout(ui, value);
        let o = &self.opts;
        let st = &self.st;
        let sel = st.selection();
        let start = EditState::to_shown(value, sel.start, o);
        let active = st.focused && ui.window_state().focused;
        // While text is composed, the caret of the input method takes over.
        let (caret_at, preedit) = match &st.preedit {
            Some(p) => {
                let at = |i: usize| start + EditState::shown_len(&p.text[..i], o);
                let clause = p.cursor.clone().unwrap_or(0..0);
                let caret = p.cursor.as_ref().map(|c| at(c.end));
                (caret, Some((start..at(p.text.len()), at(clause.start)..at(clause.end))))
            }
            None => ((sel.is_empty() && !o.read_only).then(|| EditState::to_shown(value, st.head, o)), None),
        };
        let upstream = st.upstream && preedit.is_none();
        let head = caret_at.unwrap_or(preedit.as_ref().map_or_else(|| EditState::to_shown(value, st.head, o), |p| p.0.end));
        let mut target = lines.caret(head, upstream);
        if let Some(w) = lines.wrap {
            // Spaces at the end of a full line hang over the edge.
            target.x = target.x.min(w - PAD);
        }

        let (cx, cy, on) = (self.id.with("caret-x"), self.id.with("caret-y"), self.id.with("caret-on"));
        let shown = active && caret_at.is_some();
        let v = ui.animate_bool(on, shown, Spring::TIGHT);
        if v < 0.05 {
            // Appears in place instead of flying in from where it was last.
            ui.set_animation(cx, target.x);
            ui.set_animation(cy, target.y);
        }
        let x = ui.animate(cx, target.x, GLIDE);
        let y = ui.animate(cy, target.y, GLIDE);
        let mut alpha = v.clamp(0.0, 1.0);
        if shown {
            let (a, next) = blink((ui.time() - self.st.touched) as f32);
            alpha *= a;
            if let Some(s) = next {
                // A little late, so that the change is due by then.
                ui.request_repaint_after(s + 0.002);
            }
        }
        let caret = (v > 0.01).then(|| {
            let h = (self.font.size * 1.24).min(target.h) * (0.5 + 0.5 * v);
            let tail = (ui.velocity(cx) * 0.012).clamp(-22.0, 22.0);
            (rect(x - 1.0, y + (target.h - h) * 0.5, 2.0, h), alpha, tail)
        });
        let selection = (preedit.is_none() && self.st.focused && !sel.is_empty()).then(|| {
            let color = if active { t.selection } else { t.fill_pressed };
            (start..EditState::to_shown(value, sel.end, o), color)
        });
        // The candidate window stays at the start of the composition.
        let area = match &preedit {
            Some((all, _)) => {
                let from = lines.caret(all.start, false);
                if (from.y - target.y).abs() < 0.5 { rect(from.x, from.y, (target.x - from.x).max(0.0), target.h) } else { target }
            }
            None => target,
        };
        (TextPaint { lines, color: look.color, selection, preedit, accent: t.focus, caret, round: 4.0 * row_scale(ui) }, area)
    }

    fn placeholder(&mut self, ui: &mut Ui, look: &EditLook, empty: bool) -> Option<(TextSpec, Color)> {
        let id = self.id.with("placeholder");
        if !empty {
            // Gone at once, so that it never mixes with typed letters.
            ui.set_animation(id, 0.0);
            return None;
        }
        let v = ui.animate(id, 1.0, Spring::SMOOTH).clamp(0.0, 1.0);
        look.placeholder.clone().map(|p| (TextSpec::new(p, self.font.clone()), look.placeholder_color.fade(v)))
    }

    /// The text on one line, filling the parent, which must be a row.
    pub fn line(&mut self, ui: &mut Ui, value: &str, look: &EditLook) {
        let (mut paint, area) = self.paint(ui, value, look);
        let empty = paint.lines.text.is_empty();
        let hint = self.placeholder(ui, look, empty);
        let (view, k) = (self.view(ui), row_scale(ui));
        let (width, lh) = (view.w - PAD * 2.0, paint.lines.line_height());
        let known = view.w > 0.0;
        let st = &mut self.st;
        let max = (paint.lines.size.x - width).max(0.0);
        if known && st.focused && st.follow > 0 && !st.dragging {
            let margin = (width * 0.2).min(18.0 * k);
            st.scroll = st.scroll.min(area.right() - margin).max(area.right() - width + margin);
        }
        st.follow = st.follow.saturating_sub(1);
        st.scroll = st.scroll.clamp(0.0, if known { max } else { f32::MAX });
        let sid = self.id.with("scroll");
        let scroll = ui.animate(sid, self.st.scroll, GLIDE);
        let dy = look.dy;
        let top = move |r: Rect| r.y + (r.h - lh) * 0.5 + dy;
        if self.st.focused && known {
            let at = vec2(view.x + PAD - self.st.scroll, top(view));
            self.set_ime(ui, area.translate(at));
        }
        let fade = |hidden: f32| hidden.clamp(0.0, 14.0 * k);
        let clip = Edges::new(fade(scroll), 0.0, fade(max - scroll), 0.0);
        let style = Style::row().grow(1.0).align_self(Align::Stretch).min_width(0.0);
        ui.add(Node::new(self.id.with("view"), style).clip(0.0).clip_fade(clip), |ui| {
            let style = Style::row().grow(1.0).align_self(Align::Stretch);
            ui.leaf(Node::new(self.text_id(), style).content_size(vec2(look.width, lh)).paint(move |p, r| {
                // Whole pixels at rest, like all other text.
                let px = p.scale_factor();
                let y = (top(r) * px).round() / px;
                if let Some((spec, color)) = hint {
                    let mut spec = spec;
                    spec.max_lines = Some(1);
                    let l = p.layout_text(&spec, Some((r.w - PAD * 2.0).max(0.0)));
                    p.text(&l, vec2(r.x + PAD, y), color);
                }
                if let Some(c) = &mut paint.caret {
                    c.0.x = c.0.x.max(scroll - PAD);
                }
                paint.draw(p, vec2(r.x + PAD - scroll, y));
            }));
        });
    }

    /// Wrapped text in a scroll area `rows` high, more when `max_rows` allows it.
    pub fn area(&mut self, ui: &mut Ui, value: &str, look: &EditLook, rows: (usize, usize), pad: Vec2, radius: f32) {
        let (paint, caret) = self.paint(ui, value, look);
        let empty = paint.lines.text.is_empty();
        let hint = self.placeholder(ui, look, empty);
        let lh = paint.lines.line_height();
        let area = self.id.with("area");
        let content = paint.lines.size.y + pad.y * 2.0;
        let limit = |n: usize| lh * n as f32 + pad.y * 2.0;
        let height = content.clamp(limit(rows.0), limit(rows.1));
        let hid = self.id.with("height");
        let known = paint.lines.wrap.is_some();
        if known && !self.st.sized {
            // The first layout did not know the width yet.
            ui.set_animation(hid, height);
        }
        self.st.sized = known;
        let h = ui.animate(hid, height, Spring::new(0.2, 1.0));
        let canvas = ui.rect_of(self.text_id()).unwrap_or_default();

        let st = &mut self.st;
        if known && st.focused && st.follow > 0 && !st.dragging {
            // Measured against the final height, so that growing does not scroll.
            let at = ui.scroll_offset(area).y;
            let max = (content - height).max(0.0);
            let (top, bottom) = (caret.y, caret.bottom() + pad.y * 2.0);
            let margin = if height > lh * 3.0 { lh * 0.6 } else { 0.0 };
            let to = at.min(top - margin).max(bottom + margin - height).clamp(0.0, max);
            if (to - at).abs() > 0.5 {
                ui.scroll_to(area, vec2(0.0, to));
            }
        }
        st.follow = st.follow.saturating_sub(1);
        if self.st.focused && known {
            self.set_ime(ui, caret.translate(canvas.min()));
        }
        let (lines, wrap) = (paint.lines.clone(), paint.lines.wrap);
        let scroll = ScrollArea::vertical().id(area).no_focus().radius(radius).content(|s| s.gap(0.0).padding((pad.x, pad.y))).styled(|_| Style::column().fill());
        let view = Node::new(self.id.with("view"), Style::column().width(Len::FULL).height(h).min_width(0.0));
        let text = self.text_id();
        ui.add(view, |ui| {
            scroll.show(ui, |ui| {
                let measured = lines.clone();
                let style = Style::column().min_width(0.0).min_height((height - pad.y * 2.0).max(0.0));
                let node = Node::new(text, style).measure_by(measured, |l, ts, w| {
                    let same = w.is_none() || w == l.wrap;
                    let l = if same { l.clone() } else { Lines::build(l, l.text.clone(), &l.style, w, &mut |s, w| ts.layout(s, w)) };
                    vec2(0.0, l.size.y)
                });
                ui.leaf(node.paint(move |p, r| {
                    if let Some((mut spec, color)) = hint {
                        spec.wrap = true;
                        let l = p.layout_text(&spec, Some(r.w));
                        p.text(&l, r.min(), color);
                    }
                    let mut paint = paint;
                    if wrap != Some(r.w.max(16.0)) {
                        paint.lines = Lines::build(&lines, lines.text.clone(), &lines.style, Some(r.w), &mut |s, w| p.layout_text(s, w));
                    }
                    paint.draw(p, r.min());
                }));
            });
        });
    }

    fn set_ime(&self, ui: &mut Ui, area: Rect) {
        if !self.opts.no_ime && !self.opts.read_only {
            ui.set_ime_area(area);
        }
    }

    pub fn end(self, ui: &mut Ui) -> TextResponse {
        let Edit { id, resp, submitted, lost_focus, st, .. } = self;
        ui.with_state(id, |s: &mut EditState| *s = st);
        TextResponse { response: resp, submitted, lost_focus }
    }
}

/// Begin anew with a field that went away while it was used.
pub(crate) fn forget_edit(ui: &mut Ui, id: Id) {
    ui.set_state(id, EditState::default());
}

/// Whether an input method is composing text in the field `id`. All keys belong to it then.
pub(crate) fn is_composing(ui: &mut Ui, id: Id) -> bool {
    ui.with_state(id, |s: &mut EditState| s.preedit.is_some())
}

impl EditState {
    fn scroll_now(&self, ui: &mut Ui, id: Id) -> f32 {
        ui.scroll_offset(id.with("area")).y
    }
}

// --- The look of a field ---------------------------------------------------------------

/// What a field is made of.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Face {
    /// A recess in the panel.
    #[default]
    Well,
    Glass,
    /// Nothing: whatever it lies on is its frame.
    Bare,
}

/// Surface of a field: a recess in the panel that lights up where it is touched, or glass.
pub(crate) struct FieldSkin {
    pub focus: f32,
    pub hover: f32,
    error: f32,
    from: Vec2,
    radii: Radii,
    face: Face,
    shake: f32,
    pointer: Option<Vec2>,
}

impl FieldSkin {
    pub fn new(ui: &mut Ui, e: &Edit, error: bool, radii: impl Into<Radii>, face: Face) -> FieldSkin {
        let id = e.id;
        let error = error || ui.is_in_bad_row();
        let was = ui.state::<bool>(id.with("had-error"));
        let shake = id.with("shake");
        let x = ui.animate(shake, 0.0, Spring::new(0.24, 0.26));
        if error && (!was || e.submitted) {
            ui.impulse(shake, 330.0);
        } else if e.rejected {
            ui.impulse(shake, 90.0);
        }
        ui.set_state(id.with("had-error"), error);
        FieldSkin {
            focus: ui.animate_bool(id.with("focus"), e.resp.focused, Spring::new(0.38, 0.95)).clamp(0.0, 1.0),
            hover: ui.animate_bool(id.with("hover"), e.resp.hovered && !e.resp.focused, Spring::SMOOTH).clamp(0.0, 1.0),
            error: ui.animate_bool(id.with("error"), error, Spring::SMOOTH).clamp(0.0, 1.0),
            from: e.st.from,
            radii: radii.into(),
            face,
            shake: x * row_scale(ui),
            pointer: e.resp.pointer,
        }
    }
    /// For a field without text to edit. It lights up while `on`.
    pub fn plain(ui: &mut Ui, r: &Response, on: bool, error: bool, radii: impl Into<Radii>, face: Face) -> FieldSkin {
        let id = r.id;
        let error = error || ui.is_in_bad_row();
        if r.press_started {
            ui.set_state(id.with("from"), r.pointer);
        } else if r.focus_visible {
            ui.set_state(id.with("from"), None::<Vec2>);
        }
        if error && !ui.state::<bool>(id.with("had-error")) {
            ui.impulse(id.with("shake"), 330.0);
        }
        ui.set_state(id.with("had-error"), error);
        let from: Option<Vec2> = ui.state(id.with("from"));
        FieldSkin {
            focus: ui.animate_bool(id.with("focus"), on, Spring::new(0.38, 0.95)).clamp(0.0, 1.0),
            hover: ui.animate_bool(id.with("hover"), r.hovered && !on, Spring::SMOOTH).clamp(0.0, 1.0),
            error: ui.animate_bool(id.with("error"), error, Spring::SMOOTH).clamp(0.0, 1.0),
            from: from.unwrap_or(vec2(r.rect.x + 12.0 * row_scale(ui), r.rect.center().y)),
            radii: radii.into(),
            face,
            shake: ui.animate(id.with("shake"), 0.0, Spring::new(0.24, 0.26)) * row_scale(ui),
            pointer: r.pointer,
        }
    }
    /// The node of the field itself.
    pub fn node(self, ui: &Ui, id: Id, style: Style) -> Node {
        let t = ui.theme();
        let mut n = Node::new(id, style).offset(vec2(self.shake, 0.0));
        if self.face == Face::Bare {
            return n;
        }
        if self.face == Face::Glass {
            let mut g = t.glass_control;
            g.brightness += 0.03 * self.hover;
            let touch = self.pointer.map(|p| (p, 0.3 * self.hover));
            n = n.glass(g, self.radii, GlassState { amount: 1.0, touch });
        }
        n.paint(move |p, r| self.paint(p, r, &t))
    }
    fn paint(&self, p: &mut Painter, r: Rect, t: &Theme) {
        let radii = self.radii.clamp_to(r.size());
        let px = 1.0 / p.scale_factor();
        if self.face == Face::Well {
            p.rect(r, radii, t.well);
            p.rect(r, radii, t.fill.fade(0.55 * self.hover));
            let depth = if t.is_dark() { 0.22 } else { 0.10 };
            p.inset_shadow(r, radii, Shadow::new(Color::black(depth), 5.0, 1.5));
            p.stroke(r, radii, px, Fill::vertical(t.separator.fade(0.4), t.separator.fade(1.5)));
        }
        let accent = t.accent.lerp(t.danger, self.error);
        let lit = self.focus.max(self.error);
        if lit < 0.002 {
            return;
        }
        // The light starts where the field was touched and runs around it.
        let far = r.size().length();
        let from = if self.focus > 0.0 { self.from } else { r.center() };
        let reach = 24.0 + far * 2.2 * self.focus;
        let even = if self.focus > 0.0 { self.focus.powi(3) } else { 1.0 } * lit;
        let spot = (1.0 - even) * self.focus.sqrt();
        let glow = 0.30 + 0.12 * self.focus;
        let mut ring = |grow: f32, width: f32, color: Color| {
            let radii = Radii(radii.0.map(|v| v + grow));
            p.stroke(r.expand(grow), radii, width, color.fade(even));
            p.spotlight_stroke(r.expand(grow), radii, width, from, reach, color.fade(spot));
        };
        for (k, a) in [1.0f32, 0.55, 0.24, 0.08].into_iter().enumerate() {
            let quiet = if self.focus > 0.5 { 1.0 } else { 0.35 + 1.3 * self.focus };
            ring(1.5 * (k + 1) as f32, 1.5, accent.with_alpha(glow * a * quiet));
        }
        ring(0.0, 1.5, accent.with_alpha(0.95));
        p.spotlight(r, radii, from, reach * 0.8, accent.with_alpha(0.10 * (1.0 - even)));
        p.rect(r, radii, accent.with_alpha(0.05 * even));
    }
}

/// Settings all fields have in common.
#[derive(Clone)]
pub(crate) struct FieldBase {
    pub label: Option<Arc<str>>,
    pub help: Option<Arc<str>>,
    pub error: Option<Arc<str>>,
    pub placeholder: Option<Arc<str>>,
    pub enabled: bool,
    pub read_only: bool,
    pub face: Face,
    pub autofocus: bool,
    pub size: ControlSize,
    pub radius: Option<f32>,
    pub id: Option<Id>,
}

impl Default for FieldBase {
    fn default() -> Self {
        FieldBase {
            label: None,
            help: None,
            error: None,
            placeholder: None,
            enabled: true,
            read_only: false,
            face: Face::Well,
            autofocus: false,
            size: ControlSize::Medium,
            radius: None,
            id: None,
        }
    }
}

/// An explanation, or what is wrong, for a control that is no text field.
#[derive(Clone, Default)]
pub(crate) struct Note {
    pub help: Option<Arc<str>>,
    pub error: Option<Arc<str>>,
}

impl Note {
    /// 0..1, how much the control shows that something is wrong.
    pub fn bad(&self, ui: &mut Ui, id: Id) -> f32 {
        ui.animate_bool(id.with("bad"), self.error.is_some(), Spring::SMOOTH).clamp(0.0, 1.0)
    }
    /// Show it below what `f` adds. `f` gets the style for that, which is `style` as long as there is
    /// nothing to explain; `labelled` when it adds more than a box of this style.
    pub fn show<R>(self, ui: &mut Ui, id: Id, style: Style, labelled: bool, f: impl FnOnce(&mut Ui, Style) -> R) -> R {
        let mid = id.with("message");
        // It stays until the message has slid shut.
        if self.help.is_none() && self.error.is_none() && ui.rect_of(mid).is_none() {
            return f(ui, style);
        }
        let mut around = Style::column();
        let mut inner = style;
        if labelled {
            around = around.max_width(Len::FULL);
        } else {
            // The place in the layout goes to the box around both.
            let auto = Style::default().t;
            macro_rules! hand_over {
                ($($f:ident),*) => {
                    $(around.t.$f = std::mem::replace(&mut inner.t.$f, auto.$f.clone());)*
                };
            }
            hand_over!(size, min_size, max_size, margin, flex_grow, flex_shrink, flex_basis, align_self, justify_self, position, inset, grid_row, grid_column);
            around.t.size.height = auto.size.height;
            inner = inner.min_width(0.0);
        }
        let base = FieldBase { help: self.help, error: self.error, ..Default::default() };
        // The first message slides open, unless it is there from the beginning.
        if ui.rect_of(mid).is_none() && ui.rect_of(id).is_some() {
            ui.set_animation(mid, 0.0);
        }
        ui.add(Node::new(id.with("noted"), around), |ui| {
            let r = f(ui, inner);
            base.message(ui, id, None);
            r
        })
    }
}

impl FieldBase {
    /// Corners of a field `h` high.
    pub fn corners(&self, t: &Theme, h: f32) -> f32 {
        self.radius.map_or_else(|| field_radius(t, h), |r| r.clamp(0.0, h * 0.5))
    }
    /// What the field is called.
    pub fn name(&self) -> Arc<str> {
        self.label.clone().or_else(|| self.placeholder.clone()).unwrap_or_default()
    }
    pub fn make_id(&self, ui: &mut Ui, kind: &str) -> Id {
        let id = self.id.unwrap_or_else(|| ui.make_id((kind, self.name())));
        if self.autofocus && ui.is_enabled() && !ui.state::<bool>(id.with("seen")) {
            ui.focus(id);
        }
        ui.set_state(id.with("seen"), true);
        id
    }

    /// Label above and explanation below the field that `body` adds.
    pub fn shell<R>(&self, ui: &mut Ui, id: Id, style: Style, focus: f32, count: Option<(usize, Option<usize>)>, body: impl FnOnce(&mut Ui) -> R) -> R {
        ui.add(Node::new(id.with("field"), style), |ui| {
            if let Some(l) = &self.label {
                self.title(ui, id, l.clone(), focus);
            }
            let out = body(ui);
            self.message(ui, id, count);
            out
        })
    }
    fn title(&self, ui: &mut Ui, id: Id, label: Arc<str>, focus: f32) {
        let (t, k) = (ui.theme(), row_scale(ui));
        let lid = id.with("label");
        let resp = ui.interact(lid, Sense::TAP);
        if resp.press_started && ui.is_enabled() {
            ui.focus(id);
            ui.request_repaint();
        }
        let color = t.text_secondary.lerp(t.text, focus);
        ui.text_node(lid, Style::row().margin(Edges::new(2.0 * k, 0.0, 2.0 * k, 6.0 * k)).align_self(Align::Start), label_spec(&t, label), color);
    }
    /// Help, or in its place the error, and the counter. Slides open and shut.
    pub fn message(&self, ui: &mut Ui, id: Id, count: Option<(usize, Option<usize>)>) {
        type Texts = (Option<Arc<str>>, Option<Arc<str>>);
        let (t, k) = (ui.theme(), row_scale(ui));
        let mid = id.with("message");
        let open = self.help.is_some() || self.error.is_some() || count.is_some();
        // Remembered, so that a text can fade out after it was taken away.
        let (help, error) = ui.with_state(mid, |s: &mut Texts| {
            if self.help.is_some() || !open {
                s.0 = self.help.clone().or(s.0.take());
            } else {
                s.0 = None;
            }
            if self.error.is_some() {
                s.1 = self.error.clone();
            }
            s.clone()
        });
        let bad = ui.animate_bool(mid.with("error"), self.error.is_some(), Spring::SNAPPY).clamp(0.0, 1.0);
        let spec = |s: &Arc<str>| TextSpec::new(s.clone(), t.caption.clone()).wrap();
        let line = t.caption.size * t.caption.line_height;
        let width = ui.rect_of(mid.with("text")).map(|r| r.w).filter(|w| *w > 0.0);
        let mut tall = |s: &Option<Arc<str>>, inset: f32| match s {
            Some(s) => ui.layout_text(&spec(s), width.map(|w| (w - inset).max(20.0))).size.y,
            None => 0.0,
        };
        let icon = 17.0 * k;
        let need = if self.error.is_some() { tall(&error, icon) } else { tall(&self.help, 0.0) };
        let target = if open { need.max(line) + 6.0 * k } else { 0.0 };
        let h = ui.animate(mid, target, if open { Spring::SNAPPY } else { Spring::new(0.2, 1.0) });
        if let Some(e) = &self.error {
            ui.describe(mid, Semantics::new(Role::Alert, &**e));
        }
        if !open && h < 0.5 {
            return;
        }
        let v = (h / target.max(line)).clamp(0.0, 1.0);
        let (quiet, red) = (t.text_secondary, t.ink(t.danger));
        let style = Style::row().height(h.max(0.0)).align(Align::Start).gap(12.0 * k).padding((2.0 * k, 0.0)).min_width(0.0);
        ui.add(Node::new(mid, style).clip(0.0), |ui| {
            let (help, error) = (help.as_ref().map(spec), error.as_ref().map(spec));
            ui.leaf(Node::new(mid.with("text"), Style::row().grow(1.0).height(line)).paint(move |p, r| {
                let y = r.y + 6.0 * k;
                if let Some(s) = help
                    && bad < 0.99
                {
                    let l = p.layout_text(&s, Some(r.w));
                    p.text(&l, vec2(r.x, y + 4.0 * k * bad), quiet.fade((1.0 - bad * 1.6).max(0.0) * v));
                }
                if let Some(s) = error
                    && bad > 0.01
                {
                    let l = p.layout_text(&s, Some((r.w - icon).max(20.0)));
                    let at = vec2(r.x, y - 5.0 * k * (1.0 - bad));
                    p.icon(icons::ERROR, rect(at.x, at.y + (line - 13.0 * k) * 0.5, 13.0 * k, 13.0 * k), red.fade(bad));
                    p.text(&l, at + vec2(icon, 0.0), red.fade(bad));
                }
            }));
            if let Some((n, max)) = count {
                let color = match max {
                    Some(m) if n >= m => t.ink(t.danger),
                    Some(m) if n * 10 >= m * 9 => t.ink(t.warning),
                    _ => t.text_tertiary,
                };
                let color = ui.animate_color(mid.with("count"), color, Spring::SMOOTH);
                let text = max.map_or_else(|| n.to_string(), |m| format!("{n}/{m}"));
                let style = Style::row().shrink(0.0).margin(Edges::new(0.0, 6.0 * k, 0.0, 0.0));
                ui.text_node(mid.with("counter"), style, TextSpec::new(text, t.caption.clone()), color);
            }
        });
    }
}

pub(crate) fn label_spec(t: &Theme, label: Arc<str>) -> TextSpec {
    TextSpec::new(label, t.caption.clone().size(12.5 * t.scale).weight(550)).ellipsis()
}

/// Builder methods shared by the fields, forwarded to their `base`.
macro_rules! field_methods {
    ($t:ty) => {
        impl $t {
            /// Shown while the field is empty.
            pub fn placeholder(mut self, s: impl Into<std::sync::Arc<str>>) -> Self {
                self.base.placeholder = Some(s.into());
                self
            }
            /// Name of the field, above it.
            pub fn label(mut self, s: impl Into<std::sync::Arc<str>>) -> Self {
                self.base.label = Some(s.into());
                self
            }
            /// An explanation below the field.
            pub fn help(mut self, s: impl Into<std::sync::Arc<str>>) -> Self {
                self.base.help = Some(s.into());
                self
            }
            /// What is wrong with the value, in place of the help. The field shakes when it appears.
            ///
            /// ```no_run
            /// # use synex_ui::prelude::*;
            /// # fn demo(ui: &mut Ui, port: &mut String) {
            /// let bad = port.parse::<u16>().is_err();
            /// TextField::new().label("Port").error(bad.then_some("Not a number")).show(ui, port);
            /// # }
            /// ```
            pub fn error(mut self, s: Option<impl Into<std::sync::Arc<str>>>) -> Self {
                self.base.error = s.map(Into::into);
                self
            }
            pub fn enabled(mut self, on: bool) -> Self {
                self.base.enabled = on;
                self
            }
            /// Made of glass instead of a recess, for use directly on the wallpaper.
            pub fn glass(mut self) -> Self {
                self.base.face = $crate::widgets::text_field::Face::Glass;
                self
            }
            /// Without a surface, a line or a light of its own: only the text and the caret. For a
            /// field inside a capsule or a bar that already is its frame. An error still shakes it
            /// and shows its message.
            ///
            /// ```no_run
            /// # use synex_ui::prelude::*;
            /// # fn demo(ui: &mut Ui, text: &mut String) {
            /// Panel::new().horizontal().radius(22.0).padding((8.0, 2.0)).show(ui, |ui| {
            ///     TextArea::new().placeholder("Message").rows(1, 6).bare().show(ui, text);
            /// });
            /// # }
            /// ```
            pub fn bare(mut self) -> Self {
                self.base.face = $crate::widgets::text_field::Face::Bare;
                self
            }
            /// Take the keyboard focus when shown for the first time.
            pub fn autofocus(mut self) -> Self {
                self.base.autofocus = true;
                self
            }
            pub fn control_size(mut self, s: $crate::widgets::ControlSize) -> Self {
                self.base.size = s;
                self
            }
            /// Corner radius; by default it follows the height.
            pub fn radius(mut self, r: f32) -> Self {
                self.base.radius = Some(r);
                self
            }
            /// For tight places.
            pub fn small(self) -> Self {
                self.control_size($crate::widgets::ControlSize::Small)
            }
            /// For the main field of a view.
            pub fn large(self) -> Self {
                self.control_size($crate::widgets::ControlSize::Large)
            }
            pub fn id(mut self, id: $crate::id::Id) -> Self {
                self.base.id = Some(id);
                self
            }
        }
    };
}
pub(crate) use field_methods;

/// Radius of a field `h` high.
pub(crate) fn field_radius(t: &Theme, h: f32) -> f32 {
    (t.radius_md * h / t.control_height).min(t.radius_md + 2.0 * t.scale) * 0.86
}

/// A small round button inside a field, with an icon of `size` pixels. `v` lets it grow in and out.
pub(crate) fn field_button(ui: &mut Ui, id: Id, icon: Icon, label: &str, size: f32, v: f32, focus: Id) -> Response {
    let t = ui.theme();
    let on = v > 0.5;
    let resp = ui.interact(id, if on { Sense::TAP } else { Sense::NONE });
    if on {
        ui.describe(id, Semantics::new(Role::Button, label));
        if resp.hovered {
            ui.set_cursor(CursorIcon::Pointer);
        }
        if resp.press_started {
            // Editing goes on where it was.
            ui.focus(focus);
        }
    }
    let m = PressMotion::new(ui, &resp);
    let (fill, fg) = (t.fill_hover, t.text_secondary.lerp(t.text, m.hover));
    let k = row_scale(ui);
    let d = (size + 9.0 * k).min(28.0 * k);
    ui.leaf(Node::new(id, Style::row().size(d, d).shrink(0.0)).scale(m.scale * (0.6 + 0.4 * v)).opacity(v).paint(move |p, r| {
        p.circle(r.center(), d * 0.5, fill.fade(m.hover + m.press * 0.6));
        p.icon(icon, r.centered_square(size), fg);
    }));
    resp
}

// --- TextField ---------------------------------------------------------------------------

/// A line of text the user can edit.
///
/// ```no_run
/// # use synex_ui::prelude::*;
/// # fn demo(ui: &mut Ui, name: &mut String) {
/// let r = TextField::new().label("Name").placeholder("Ada Lovelace").show(ui, name);
/// if r.submitted {
///     println!("Hello {name}");
/// }
/// # }
/// ```
pub struct TextField {
    base: FieldBase,
    style: Style,
    floating: bool,
    icon: Option<Icon>,
    trailing: Option<Icon>,
    prefix: Option<Arc<str>>,
    suffix: Option<Arc<str>>,
    clearable: bool,
    password: bool,
    search: bool,
    counter: bool,
    max_length: Option<usize>,
    filter: Option<Rc<dyn Fn(char) -> bool>>,
    font: Option<TextStyle>,
}
styled!(TextField);
field_methods!(TextField);

impl Default for TextField {
    fn default() -> Self {
        TextField::new()
    }
}

impl TextField {
    pub fn new() -> Self {
        TextField {
            base: FieldBase::default(),
            style: Style::column().min_width(0.0),
            floating: false,
            icon: None,
            trailing: None,
            prefix: None,
            suffix: None,
            clearable: false,
            password: false,
            search: false,
            counter: false,
            max_length: None,
            filter: None,
            font: None,
        }
    }
    /// Keep the label inside the field; it moves up when there is text.
    pub fn floating(mut self) -> Self {
        self.floating = true;
        self
    }
    /// Icon before the text.
    pub fn icon(mut self, i: Icon) -> Self {
        self.icon = Some(i);
        self
    }
    /// Icon after the text.
    pub fn trailing_icon(mut self, i: Icon) -> Self {
        self.trailing = Some(i);
        self
    }
    /// Fixed text before the value, such as `https://`.
    pub fn prefix(mut self, s: impl Into<Arc<str>>) -> Self {
        self.prefix = Some(s.into());
        self
    }
    /// Fixed text after the value, such as a unit.
    pub fn suffix(mut self, s: impl Into<Arc<str>>) -> Self {
        self.suffix = Some(s.into());
        self
    }
    /// A small button empties the field.
    pub fn clearable(mut self) -> Self {
        self.clearable = true;
        self
    }
    /// Show dots, with a button that reveals the text. It can only be copied while it is
    /// revealed, and input methods stay off so that they cannot learn it.
    pub fn password(mut self) -> Self {
        self.password = true;
        self
    }
    /// A round field with a magnifying glass. Escape empties it.
    pub fn search(mut self) -> Self {
        self.search = true;
        self.clearable = true;
        self
    }
    /// Longest text in characters. More cannot be typed or pasted.
    pub fn max_length(mut self, n: usize) -> Self {
        self.max_length = Some(n);
        self
    }
    /// Show how long the text is, together with the maximum.
    pub fn counter(mut self) -> Self {
        self.counter = true;
        self
    }
    /// Only accept some characters. Full-width forms of accepted ones are converted.
    pub fn filter(mut self, f: impl Fn(char) -> bool + 'static) -> Self {
        self.filter = Some(Rc::new(f));
        self
    }
    /// The text can be selected and copied but not changed.
    pub fn read_only(mut self, on: bool) -> Self {
        self.base.read_only = on;
        self
    }
    /// Another font for the text.
    pub fn font(mut self, f: TextStyle) -> Self {
        self.font = Some(f);
        self
    }

    pub fn show(mut self, ui: &mut Ui, value: &mut String) -> TextResponse {
        crate::widgets::dressed!(self, ui, show(value));
        let enabled = self.base.enabled;
        ui.disabled(!enabled, |ui| self.build(ui, value))
    }

    fn build(self, ui: &mut Ui, value: &mut String) -> TextResponse {
        let (t, k) = (ui.theme(), row_scale(ui));
        let mut base = self.base;
        if self.search && base.placeholder.is_none() {
            base.placeholder = Some(ui.tr("Search"));
        }
        let id = base.make_id(ui, "text-field");
        let (h, pad, text_size, icon_size) = base.size.metrics(&t);
        let font = self.font.unwrap_or(TextStyle { size: text_size, ..t.body.clone() });
        let eye = id.with("eye");
        let mut revealed = self.password && ui.state::<bool>(eye);
        let opts = EditOptions {
            read_only: base.read_only,
            masked: self.password && !revealed,
            no_ime: self.password,
            max_length: self.max_length,
            filter: self.filter,
            escape_clears: self.search,
            ..Default::default()
        };
        let mut e = Edit::begin(ui, id, value, font, opts);

        let name = base.name();
        let floating = if self.floating { base.label.take() } else { None };
        let h = if floating.is_some() { h + 16.0 * k } else { h };
        let radius = if self.search && base.radius.is_none() { h * 0.5 } else { base.corners(&t, h) };
        let skin = FieldSkin::new(ui, &e, base.error.is_some(), radius, base.face);
        let focus = skin.focus;
        let count = self.counter.then(|| (count(value), self.max_length));
        let icon = self.icon.or(self.search.then_some(icons::SEARCH));

        base.shell(ui, id, self.style, focus, count, |ui| {
            let has_button = self.clearable || self.password;
            let left = if icon.is_some() { pad - 4.0 * k } else { pad - 3.0 * k };
            let right = if has_button { (h.min(44.0 * k) - 26.0 * k) * 0.5 } else { pad - 3.0 * k };
            let style = Style::row().height(h).padding((left, 0.0, right, 0.0)).gap(7.0 * k).min_width(0.0);
            let node = skin.node(ui, id, style);
            ui.add(node, |ui| {
                if let Some(i) = icon {
                    let c = t.text_tertiary.lerp(t.text, focus * 0.8);
                    let style = Style::row().size(icon_size, icon_size).shrink(0.0);
                    ui.leaf(Node::new(id.with("icon"), style).paint(move |p, r| p.icon(i, r, c)));
                }
                let font = e.font.clone();
                let affix = |ui: &mut Ui, key: &str, s: &Option<Arc<str>>| {
                    if let Some(s) = s {
                        ui.text_node(id.with(key), Style::row().shrink(0.0), TextSpec::new(s.clone(), font.clone()), t.text_tertiary);
                    }
                };
                affix(ui, "prefix", &self.prefix);
                let mut look = EditLook::new(&t, base.placeholder.clone());
                if let Some(label) = floating {
                    let up = e.resp.focused || !value.is_empty();
                    let v = ui.animate_bool(id.with("float"), up, Spring::SNAPPY);
                    look.dy = 8.0 * k;
                    look.placeholder_color = look.placeholder_color.fade(v.clamp(0.0, 1.0));
                    let font = e.font.clone();
                    let color = t.text_tertiary.lerp(t.text_secondary, focus);
                    let style = Style::stack().grow(1.0).align_self(Align::Stretch).min_width(0.0);
                    let node = Node::new(id.with("label"), style).paint(move |p, r| {
                        // Set in the size it is nearest to, so that it is sharp at both ends.
                        let size = font.size.max(1.0);
                        let small = 11.0 * k;
                        let set = if v > 0.5 { small } else { size };
                        let scale = (size + (small - size) * v) / set;
                        let l = p.layout_text(&TextSpec::new(label, font.size(set)).ellipsis(), Some(r.w));
                        let from = vec2(r.x + PAD, r.y + (r.h - l.size.y * scale) * 0.5);
                        let at = from.lerp(vec2(r.x + PAD, r.y + 8.0 * k), v);
                        p.with_transform(Transform::about(at, scale, Vec2::ZERO, 1.0), |p| p.text(&l, at, color));
                    });
                    ui.add(node, |ui| {
                        ui.add(Node::new(id.with("row"), Style::row().fill().min_width(0.0)), |ui| e.line(ui, value, &look))
                    });
                } else {
                    e.line(ui, value, &look);
                }
                affix(ui, "suffix", &self.suffix);
                if let Some(i) = self.trailing {
                    let c = t.text_tertiary;
                    let style = Style::row().size(icon_size, icon_size).shrink(0.0);
                    ui.leaf(Node::new(id.with("trailing"), style).paint(move |p, r| p.icon(i, r, c)));
                }
                if self.clearable {
                    let on = !value.is_empty() && !base.read_only;
                    let v = ui.animate_bool(id.with("clear-on"), on, Spring::SNAPPY);
                    if field_button(ui, id.with("clear"), icons::CLOSE, "Clear", 14.0 * k, v, id).clicked && on {
                        e.clear(value, ui.time());
                    }
                }
                if self.password {
                    let (icon, label) = if revealed { (icons::EYE_OFF, "Hide password") } else { (icons::EYE, "Show password") };
                    if field_button(ui, eye, icon, label, 16.0 * k, 1.0, id).clicked {
                        revealed = !revealed;
                        ui.set_state(eye, revealed);
                        ui.request_repaint();
                    }
                }
            });
        });
        let spoken = if self.password { BULLET.repeat(value.graphemes(true).count()) } else { value.clone() };
        ui.describe(id, Semantics::new(Role::TextField, &*name).value(spoken));
        e.end(ui)
    }
}

// --- TextArea ----------------------------------------------------------------------------

/// Text of several lines. It wraps, grows with its content and then scrolls.
///
/// ```no_run
/// # use synex_ui::prelude::*;
/// # fn demo(ui: &mut Ui, text: &mut String) {
/// TextArea::new().placeholder("Notes").rows(3, 8).max_length(500).counter().show(ui, text);
/// # }
/// ```
pub struct TextArea {
    base: FieldBase,
    style: Style,
    rows: (usize, usize),
    counter: bool,
    max_length: Option<usize>,
    filter: Option<Rc<dyn Fn(char) -> bool>>,
    font: Option<TextStyle>,
    submit_on_enter: bool,
}
styled!(TextArea);
field_methods!(TextArea);

impl Default for TextArea {
    fn default() -> Self {
        TextArea::new()
    }
}

impl TextArea {
    pub fn new() -> Self {
        TextArea {
            base: FieldBase::default(),
            style: Style::column().min_width(0.0),
            rows: (3, 8),
            counter: false,
            max_length: None,
            filter: None,
            font: None,
            submit_on_enter: false,
        }
    }
    /// Lines that are always shown, and lines after which the text scrolls: 3 and 8 unless set.
    pub fn rows(mut self, min: usize, max: usize) -> Self {
        let min = min.clamp(1, 1000);
        self.rows = (min, max.clamp(min, 1000));
        self
    }
    /// Show how long the text is, together with the maximum.
    pub fn counter(mut self) -> Self {
        self.counter = true;
        self
    }
    /// Longest text in characters. More cannot be typed or pasted.
    pub fn max_length(mut self, n: usize) -> Self {
        self.max_length = Some(n);
        self
    }
    /// Only accept some characters.
    pub fn filter(mut self, f: impl Fn(char) -> bool + 'static) -> Self {
        self.filter = Some(Rc::new(f));
        self
    }
    /// The text can be selected and copied but not changed.
    pub fn read_only(mut self, on: bool) -> Self {
        self.base.read_only = on;
        self
    }
    /// Another font for the text, for example `theme.mono`.
    pub fn font(mut self, f: TextStyle) -> Self {
        self.font = Some(f);
        self
    }
    /// Enter submits, as in a chat, and Shift+Enter breaks the line. Without this
    /// Ctrl+Enter submits.
    pub fn submit_on_enter(mut self) -> Self {
        self.submit_on_enter = true;
        self
    }

    pub fn show(mut self, ui: &mut Ui, value: &mut String) -> TextResponse {
        crate::widgets::dressed!(self, ui, show(value));
        let enabled = self.base.enabled;
        ui.disabled(!enabled, |ui| self.build(ui, value))
    }

    fn build(self, ui: &mut Ui, value: &mut String) -> TextResponse {
        let (t, k) = (ui.theme(), row_scale(ui));
        let base = self.base;
        let id = base.make_id(ui, "text-area");
        let (h, pad, text_size, _) = base.size.metrics(&t);
        let font = self.font.unwrap_or(TextStyle { size: text_size, line_height: 1.5, ..t.body.clone() });
        let opts = EditOptions {
            multiline: true,
            read_only: base.read_only,
            max_length: self.max_length,
            filter: self.filter,
            enter_submits: self.submit_on_enter,
            ..Default::default()
        };
        let mut e = Edit::begin(ui, id, value, font, opts);
        let radius = base.corners(&t, h);
        let skin = FieldSkin::new(ui, &e, base.error.is_some(), radius, base.face);
        let focus = skin.focus;
        let count = self.counter.then(|| (count(value), self.max_length));
        base.shell(ui, id, self.style, focus, count, |ui| {
            let node = skin.node(ui, id, Style::column().min_width(0.0));
            ui.add(node, |ui| {
                let look = EditLook::new(&t, base.placeholder.clone());
                // One row is as high as a normal field.
                let lh = e.font.size * e.font.line_height;
                e.area(ui, value, &look, self.rows, vec2(pad - 2.0 * k, ((h - lh) * 0.5).max(4.0 * k)), radius);
            });
        });
        ui.describe(id, Semantics::new(Role::TextField, &*base.name()).value(value.clone()));
        e.end(ui)
    }
}

// --- NumberField -------------------------------------------------------------------------

#[derive(Clone, Default)]
struct NumberState {
    /// What is being typed.
    text: String,
    /// The value `text` was made from.
    shown: Option<f64>,
    /// The value when editing began, for Escape.
    start: f64,
    editing: bool,
    /// Value and distance since the drag on the label began.
    drag: Option<(f64, f32)>,
    /// When a held stepper button acts again.
    again: f64,
}

/// A number with small buttons to step it. The label can be dragged sideways to change
/// the value, Up and Down step it, and Shift makes steps ten times larger.
///
/// ```no_run
/// # use synex_ui::prelude::*;
/// # fn demo(ui: &mut Ui, width: &mut f64) {
/// NumberField::new().label("Width").range(0.0..=4096.0).step(1.0).suffix("px").show(ui, width);
/// # }
/// ```
pub struct NumberField {
    base: FieldBase,
    style: Style,
    min: f64,
    max: f64,
    step: f64,
    decimals: Option<usize>,
    prefix: Option<Arc<str>>,
    suffix: Option<Arc<str>>,
    steppers: bool,
}
styled!(NumberField);
field_methods!(NumberField);

impl Default for NumberField {
    fn default() -> Self {
        NumberField::new()
    }
}

impl NumberField {
    pub fn new() -> Self {
        NumberField {
            base: FieldBase::default(),
            style: Style::column().min_width(0.0),
            min: f64::NEG_INFINITY,
            max: f64::INFINITY,
            step: 1.0,
            decimals: None,
            prefix: None,
            suffix: None,
            steppers: true,
        }
    }
    /// Smallest and largest value; either end may be left open.
    pub fn range(mut self, r: impl RangeBounds<f64>) -> Self {
        let end = |b: Bound<&f64>, open: f64| match b {
            Bound::Included(v) | Bound::Excluded(v) if !v.is_nan() => *v,
            _ => open,
        };
        let (a, b) = (end(r.start_bound(), f64::NEG_INFINITY), end(r.end_bound(), f64::INFINITY));
        (self.min, self.max) = (a.min(b), a.max(b));
        self
    }
    /// How much one step changes the value.
    pub fn step(mut self, s: f64) -> Self {
        if s.is_finite() && s != 0.0 {
            self.step = s.abs();
        }
        self
    }
    /// Digits after the point. Taken from the step if not set.
    pub fn decimals(mut self, n: usize) -> Self {
        self.decimals = Some(n.min(12));
        self
    }
    /// A short text inside the field before the number. It can be dragged as well.
    pub fn prefix(mut self, s: impl Into<Arc<str>>) -> Self {
        self.prefix = Some(s.into());
        self
    }
    /// The unit.
    pub fn suffix(mut self, s: impl Into<Arc<str>>) -> Self {
        self.suffix = Some(s.into());
        self
    }
    /// Leave out the step buttons.
    pub fn hide_steppers(mut self) -> Self {
        self.steppers = false;
        self
    }

    pub fn show(mut self, ui: &mut Ui, value: &mut f64) -> TextResponse {
        crate::widgets::dressed!(self, ui, show(value));
        let enabled = self.base.enabled;
        ui.disabled(!enabled, |ui| self.build(ui, value))
    }

    fn digits(&self) -> usize {
        self.decimals.unwrap_or_else(|| (0..=9).find(|n| (self.step * 10f64.powi(*n) - (self.step * 10f64.powi(*n)).round()).abs() < 1e-6).unwrap_or(9) as usize)
    }
    fn tidy(&self, v: f64) -> f64 {
        let v = if v.is_finite() { v } else { 0.0 };
        let k = 10f64.powi(self.digits() as i32);
        let r = (v * k).round() / k;
        // Adding zero turns -0 into 0.
        if r.is_finite() { r } else { v }.clamp(self.min, self.max) + 0.0
    }
    fn format(&self, v: f64) -> String {
        if v.is_finite() { format!("{:.*}", self.digits(), v + 0.0) } else { String::new() }
    }

    fn build(self, ui: &mut Ui, value: &mut f64) -> TextResponse {
        let (t, k) = (ui.theme(), row_scale(ui));
        let base = &self.base;
        let id = base.make_id(ui, "number-field");
        let (h, pad, text_size, _) = base.size.metrics(&t);
        let before = *value;
        let sid = id.with("number");
        let mut s: NumberState = ui.state(sid);
        let mut nudge = 0.0f64;

        // Steps: keys first, because the text field would leave them to a scroll area.
        let mut steps = 0.0;
        if ui.has_focus(id) && ui.is_enabled() {
            for (m, k) in [(Modifiers::NONE, 1.0), (Modifiers::SHIFT, 10.0)] {
                for (key, d) in [(Key::Up, k), (Key::Down, -k), (Key::PageUp, 10.0), (Key::PageDown, -10.0)] {
                    while ui.consume_key(m, key) {
                        steps += d;
                    }
                }
            }
            if s.editing && ui.consume_key(Modifiers::NONE, Key::Escape) {
                *value = s.start;
                s.shown = None;
                s.editing = false;
            }
        }
        let now = ui.time();
        let shift = if ui.modifiers().shift { 10.0 } else { 1.0 };
        let mut buttons = Vec::new();
        for (key, d) in [("up", 1.0), ("down", -1.0)] {
            let r = ui.interact(id.with(key), if self.steppers { Sense::TAP | Sense::DRAG_HELD } else { Sense::NONE });
            if r.press_started {
                steps += d * shift;
                s.again = now + 0.4;
                ui.focus(id);
            } else if r.pressed {
                // Held: repeat.
                if now >= s.again {
                    steps += d * shift;
                    s.again = now + 0.055;
                }
                ui.request_repaint_after((s.again - now).max(0.0) as f32 + 0.001);
            }
            buttons.push((id.with(key), d, r));
        }
        // Dragging the label or the prefix sideways.
        let (mut scrubbing, mut parts) = (false, Vec::new());
        for lid in [id.with("label"), id.with("prefix")] {
            let r = ui.interact(lid, Sense::DRAG_SIDEWAYS);
            if r.hovered || r.pressed {
                ui.set_cursor(CursorIcon::ResizeH);
            }
            if r.press_started {
                s.drag = Some((self.tidy(*value), 0.0));
            }
            if r.pressed || r.drag_stopped {
                scrubbing = r.pressed;
                if let Some((start, moved)) = &mut s.drag {
                    let fine = if ui.modifiers().alt { 0.1 } else { shift as f32 };
                    *moved += r.drag_delta.x * fine;
                    // A short range takes about 240 px from end to end.
                    let all = ((self.max - self.min) / self.step) as f32;
                    let px = if all.is_finite() { (240.0 / all.max(1.0)).clamp(1.0, 12.0) } else { 4.0 };
                    let to = self.tidy(*start + (*moved / px).round() as f64 * self.step);
                    if to != *value && moved.abs() >= px * 0.5 {
                        nudge = to - *value;
                        *value = to;
                        s.shown = None;
                    }
                }
            }
            parts.push(r);
        }
        if steps != 0.0 {
            // Typed text counts before it is stepped.
            let from = parse(&s.text).filter(|_| s.editing).unwrap_or(*value);
            let from = self.tidy(from);
            let to = self.tidy(from + steps * self.step);
            nudge = if to != from { steps } else { 0.0 };
            *value = to;
            s.shown = None;
        }
        // Someone else changed the value, or it was stepped: show it.
        if s.shown.is_none_or(|v| v.to_bits() != value.to_bits()) {
            s.text = self.format(*value);
            s.shown = Some(*value);
        }

        let whole = self.digits() == 0;
        let signed = self.min < 0.0;
        let opts = EditOptions {
            select_all: true,
            no_ime: true,
            read_only: base.read_only,
            max_length: Some(40),
            filter: Some(Rc::new(move |c| c.is_ascii_digit() || matches!(c, 'e' | 'E' | '+') || c == '.' && !whole || c == '-' && signed)),
            ..Default::default()
        };
        let font = TextStyle { size: text_size, ..t.body.clone() };
        let mut e = Edit::begin(ui, id, &mut s.text, font, opts);
        if e.resp.focused && !s.editing {
            (s.editing, s.start) = (true, *value);
        }
        if steps != 0.0 && e.resp.focused {
            e.select(s.text.len()..s.text.len(), &s.text);
        }
        if e.resp.changed
            && let Some(v) = parse(&s.text).filter(|v| (self.min..=self.max).contains(v))
        {
            // Valid so far: apply it right away. Rounding waits until the end.
            *value = v;
            s.shown = Some(v);
        }
        if e.submitted || e.lost_focus {
            match parse(&s.text) {
                Some(v) => *value = self.tidy(v),
                // No number from the start, and still none.
                None if s.text.is_empty() && !value.is_finite() => {}
                None => {
                    // Back to the last value that made sense.
                    *value = if value.is_finite() { *value } else { s.start };
                    ui.impulse(id.with("shake"), 220.0);
                }
            }
            s.text = self.format(*value);
            s.shown = Some(*value);
            s.start = *value;
            s.editing = !e.lost_focus;
            if e.submitted {
                e.select(0..s.text.len(), &s.text);
            }
        }
        if s.editing && e.resp.focused && s.text != self.format(s.start) {
            ui.keep_escape(id);
        }
        // The digits give a little in the direction of the change.
        let hop = id.with("hop");
        let dy = ui.animate(hop, 0.0, Spring::new(0.26, 0.55)) * k;
        if nudge != 0.0 {
            ui.impulse(hop, if nudge > 0.0 { -70.0 } else { 70.0 });
        }

        let skin = FieldSkin::new(ui, &e, base.error.is_some(), base.corners(&t, h), base.face);
        let focus = skin.focus;
        ui.add(Node::new(id.with("field"), self.style.clone()), |ui| {
            let scrub = ui.animate_bool(id.with("scrub"), scrubbing, Spring::SNAPPY).clamp(0.0, 1.0);
            if let Some(l) = &base.label {
                let lid = id.with("label");
                let hover = ui.interact(lid, Sense::DRAG_SIDEWAYS).hovered;
                let v = ui.animate_bool(lid.with("hover"), hover || scrubbing, Spring::SMOOTH).clamp(0.0, 1.0);
                let spec = label_spec(&t, l.clone());
                let color = t.text_secondary.lerp(t.text, focus.max(v)).lerp(t.focus, scrub);
                let style = Style::row().margin(Edges::new(2.0 * k, 0.0, 2.0 * k, 6.0 * k)).align_self(Align::Start).padding((0.0, 0.0, 18.0 * k, 0.0));
                let s2 = spec.clone();
                ui.leaf(Node::new(lid, style).measure_text(spec).paint(move |p, r| {
                    let l = p.layout_text(&s2, Some((r.w - 18.0 * k).max(0.0) + 0.5));
                    p.text(&l, r.min(), color);
                    // Two arrows tell that it can be dragged.
                    let at = rect(r.right() - 15.0 * k + 2.0 * k * (v - 1.0), r.y + (r.h - 13.0 * k) * 0.5, 13.0 * k, 13.0 * k);
                    p.icon_rotated(icons::CHEVRONS_UP_DOWN, at, color.fade(v * 0.8), std::f32::consts::FRAC_PI_2);
                }));
            }
            let right = if self.steppers { 4.0 * k } else { pad - 3.0 * k };
            let style = Style::row().height(h).padding((pad - 3.0 * k, 0.0, right, 0.0)).gap(7.0 * k).min_width(0.0);
            let node = skin.node(ui, id, style);
            ui.add(node, |ui| {
                if let Some(p) = &self.prefix {
                    let color = t.text_tertiary.lerp(t.focus, scrub);
                    ui.text_node(id.with("prefix"), Style::row().shrink(0.0), TextSpec::new(p.clone(), e.font.clone()), color);
                }
                let look = EditLook { dy, width: 64.0 * k, ..EditLook::new(&t, base.placeholder.clone()) };
                e.line(ui, &s.text, &look);
                if let Some(u) = &self.suffix {
                    ui.text_node(id.with("suffix"), Style::row().shrink(0.0), TextSpec::new(u.clone(), e.font.clone()), t.text_tertiary);
                }
                if self.steppers {
                    self.stepper(ui, id, h, *value, &buttons);
                }
            });
            base.message(ui, id, None);
        });
        // Who waits with saving until it is let go has to know that it is held.
        for r in parts.iter().chain(buttons.iter().map(|b| &b.2)) {
            let held = Response { hovered: false, clicked: false, double_clicked: false, secondary_clicked: false, focused: false, ..r.clone() };
            e.resp = e.resp.union(&held);
        }
        e.resp.changed = value.to_bits() != before.to_bits();
        ui.set_state(sid, s);
        ui.describe(id, Semantics::new(Role::TextField, &*base.name()).value(self.format(*value)));
        e.end(ui)
    }

    fn stepper(&self, ui: &mut Ui, id: Id, h: f32, value: f64, buttons: &[(Id, f64, Response)]) {
        let (t, k) = (ui.theme(), row_scale(ui));
        let (w, bh) = (22.0 * k, (h - 8.0 * k) * 0.5);
        ui.add(Node::new(id.with("steps"), Style::column().shrink(0.0)), |ui| {
            for (bid, d, r) in buttons {
                let up = *d > 0.0;
                let end = if up { value >= self.max } else { value <= self.min };
                let hover = ui.animate_bool(bid.with("hover"), r.hovered && !end, Spring::SMOOTH).clamp(0.0, 1.0);
                let press = ui.animate_bool(bid.with("press"), r.pressed && !end, Spring::TIGHT).clamp(0.0, 1.0);
                if r.hovered {
                    ui.set_cursor(CursorIcon::Pointer);
                }
                ui.describe(*bid, Semantics::new(Role::Button, if up { "Increase" } else { "Decrease" }));
                let fill = t.fill_hover;
                let color = t.text_secondary.lerp(t.text, hover).fade(if end { 0.35 } else { 1.0 });
                // Outer corners follow the field, inner ones are nearly square.
                let (outer, inner) = (4.0 * k, 3.0 * k);
                let round = (self.base.corners(&t, h) - outer).max(if self.base.radius.is_some() { 0.0 } else { inner });
                let radii = if up { Radii::new(outer, round, inner, inner) } else { Radii::new(inner, inner, round, outer) };
                ui.leaf(Node::new(*bid, Style::row().size(w, bh)).paint(move |p, r| {
                    p.rect(r, radii, fill.fade(hover * 0.8 + press * 0.9));
                    let at = r.translate(vec2(0.0, if up { 0.5 - press } else { press - 0.5 } * k)).centered_square(12.0 * k);
                    p.icon(if up { icons::CHEVRON_UP } else { icons::CHEVRON_DOWN }, at, color);
                }));
            }
        });
    }
}

fn parse(s: &str) -> Option<f64> {
    s.trim().parse::<f64>().ok().filter(|v| v.is_finite())
}

// --- PinField ----------------------------------------------------------------------------

#[derive(Clone, Default)]
struct PinState {
    /// Characters as last shown, so that a removed one can fade away.
    shown: Vec<String>,
    /// When the last box was filled.
    done: Option<f64>,
}

/// Separate boxes for a one-time code. Pasting fills all of them.
///
/// `submitted` is reported in the frame in which the last box is filled.
///
/// ```no_run
/// # use synex_ui::prelude::*;
/// # fn demo(ui: &mut Ui, code: &mut String) {
/// if PinField::new(6).show(ui, code).submitted {
///     println!("checking {code}");
/// }
/// # }
/// ```
pub struct PinField {
    style: Style,
    length: usize,
    group: usize,
    letters: bool,
    masked: bool,
    base: FieldBase,
}
styled!(PinField);

impl PinField {
    /// `length` boxes, at most 32.
    pub fn new(length: usize) -> Self {
        PinField {
            style: Style::column().min_width(0.0),
            length: length.clamp(1, 32),
            group: 0,
            letters: false,
            masked: false,
            base: FieldBase::default(),
        }
    }
    /// Name of the field, above it.
    pub fn label(mut self, s: impl Into<Arc<str>>) -> Self {
        self.base.label = Some(s.into());
        self
    }
    /// An explanation below the boxes.
    pub fn help(mut self, s: impl Into<Arc<str>>) -> Self {
        self.base.help = Some(s.into());
        self
    }
    /// What is wrong with the code. The boxes shake when it appears.
    pub fn error(mut self, s: Option<impl Into<Arc<str>>>) -> Self {
        self.base.error = s.map(Into::into);
        self
    }
    /// A dash after every `n` boxes.
    pub fn group(mut self, n: usize) -> Self {
        self.group = n;
        self
    }
    /// Accept letters as well as digits. They are turned into capitals.
    pub fn letters(mut self) -> Self {
        self.letters = true;
        self
    }
    /// Show dots.
    pub fn masked(mut self) -> Self {
        self.masked = true;
        self
    }
    pub fn enabled(mut self, on: bool) -> Self {
        self.base.enabled = on;
        self
    }
    /// Take the keyboard focus when shown for the first time.
    pub fn autofocus(mut self) -> Self {
        self.base.autofocus = true;
        self
    }
    pub fn id(mut self, id: Id) -> Self {
        self.base.id = Some(id);
        self
    }

    pub fn show(mut self, ui: &mut Ui, value: &mut String) -> TextResponse {
        crate::widgets::dressed!(self, ui, show(value));
        let enabled = self.base.enabled;
        ui.disabled(!enabled, |ui| self.build(ui, value))
    }

    fn build(self, ui: &mut Ui, value: &mut String) -> TextResponse {
        let (t, k) = (ui.theme(), row_scale(ui));
        let n = self.length;
        let id = self.base.make_id(ui, "pin-field");
        let sid = id.with("pin");
        let slot = |i: usize| id.with(("box", i));
        let letters = self.letters;
        let opts = EditOptions {
            no_ime: true,
            no_pointer: true,
            overwrite: true,
            masked: self.masked,
            max_length: Some(n),
            filter: Some(Rc::new(move |c| if letters { c.is_ascii_alphanumeric() } else { c.is_ascii_digit() })),
            ..Default::default()
        };
        let font = TextStyle::new(22.0 * k, 600);
        let before = count(value);
        let mut e = Edit::begin(ui, id, value, font.clone(), opts);
        if letters && value.bytes().any(|b| b.is_ascii_lowercase()) {
            // Same length, so caret and history still fit.
            value.make_ascii_uppercase();
            e.st.text.make_ascii_uppercase();
        }
        let filled = count(value).min(n);
        if (e.resp.press_started || e.resp.pressed)
            && let Some(p) = e.resp.pointer
        {
            // The box under the pointer, but not beyond the first empty one.
            let i = (0..n).filter(|i| ui.rect_of(slot(*i)).is_some_and(|r| p.x >= r.x - 5.0 * k)).count().saturating_sub(1).min(filled);
            let at = value.grapheme_indices(true).nth(i).map_or(value.len(), |(i, _)| i);
            if e.resp.press_started {
                e.select(at..at, value);
            }
        }
        let mut s: PinState = ui.state(sid);
        let now = ui.time();
        let full = filled == n;
        if e.resp.changed && full && (before < n || e.selection().is_empty()) {
            e.submitted = true;
            s.done = Some(now);
        } else if !full {
            s.done = None;
            // Enter does nothing before the code is complete.
            e.submitted = false;
        }

        let error = self.base.error.is_some();
        let skin = FieldSkin::new(ui, &e, error, 0.0, Face::Well);
        let (focus, bad, shake) = (skin.focus, skin.error, skin.shake);
        let sel = {
            let r = e.selection();
            count(&value[..r.start])..count(&value[..r.end])
        };
        let head = count(&value[..e.caret()]).min(n - 1);
        s.shown.resize(n, String::new());
        for (i, g) in value.graphemes(true).take(n).enumerate() {
            s.shown[i] = if self.masked { BULLET.into() } else { g.into() };
        }
        // The ring glides from box to box and stretches on the way, like a drop.
        let origin = ui.rect_of(id).unwrap_or_default();
        let goal = ui.rect_of(slot(head)).unwrap_or_default();
        let (left, right) = (id.with("ring-l"), id.with("ring-r"));
        let (l, r) = (goal.x - origin.x, goal.right() - origin.x);
        if focus < 0.02 {
            ui.set_animation(left, l);
            ui.set_animation(right, r);
        }
        let ahead = ui.velocity(left) + ui.velocity(right) >= 0.0;
        let (fast, slow) = (Spring::new(0.2, 0.85), Spring::new(0.3, 0.8));
        let l = ui.animate(left, l, if ahead { slow } else { fast });
        let r = ui.animate(right, r, if ahead { fast } else { slow });
        let blinking = e.resp.focused && head == filled && sel.is_empty() && ui.window_state().focused;
        let caret = if blinking {
            let (a, next) = blink((now - e.st.touched) as f32);
            if let Some(s) = next {
                ui.request_repaint_after(s + 0.002);
            }
            a
        } else {
            0.0
        };

        let radius = t.radius_md * 0.86;
        let accent = t.focus.lerp(t.danger, bad);
        self.base.shell(ui, id, self.style, focus, None, |ui| {
            let ring = move |p: &mut Painter, b: Rect| {
                if focus < 0.01 {
                    return;
                }
                let r = rect(b.x + l, b.y, (r - l).max(8.0 * k), b.h);
                for (i, a) in [0.42f32, 0.22, 0.08].into_iter().enumerate() {
                    let g = 1.5 * (i + 1) as f32;
                    p.stroke(r.expand(g), radius + g, 1.5, accent.with_alpha(a * focus));
                }
                p.stroke(r, radius, 1.75, accent.fade(focus));
                p.rect(r, radius, accent.with_alpha(0.08 * focus));
                let h = 24.0 * k;
                p.rect(rect(r.center().x - 1.0, r.center().y - h * 0.5, 2.0, h), 1.0, accent.fade(caret * focus));
            };
            let style = Style::row().gap(8.0 * k).height(52.0 * k).min_width(0.0).justify(Justify::Start);
            ui.add(Node::new(id, style).offset(vec2(shake, 0.0)).paint_over(ring), |ui| {
                for i in 0..n {
                    let bid = slot(i);
                    if i > 0 && self.group > 0 && i % self.group == 0 {
                        let c = t.text_tertiary;
                        let style = Style::row().size(10.0 * k, 2.0 * k).shrink(0.0);
                        ui.leaf(Node::new(bid.with("dash"), style).paint(move |p, r| p.rect(r, 1.0 * k, c)));
                    }
                    let on = i < filled;
                    let v = ui.animate_bool(bid.with("on"), on, if on { Spring::new(0.3, 0.55) } else { Spring::new(0.16, 1.0) });
                    // A small wave runs through the boxes when the code is complete.
                    let mut lift = 0.0;
                    if let Some(done) = s.done
                        && !ui.reduced_motion()
                    {
                        let at = ((now - done) as f32 - 0.05 - i as f32 * 0.045) / 0.32;
                        if at < 1.0 {
                            ui.request_repaint();
                            lift = -5.0 * k * (at.max(0.0) * std::f32::consts::PI).sin();
                        }
                    }
                    let picked = sel.contains(&i);
                    let pick = ui.animate_bool(bid.with("picked"), picked && e.resp.focused, Spring::TIGHT).clamp(0.0, 1.0);
                    let spec = TextSpec::new(s.shown[i].as_str(), font.clone());
                    let (t, red) = (t.clone(), bad);
                    let style = Style::row().grow(1.0).max_width(46.0 * k).height(Len::FULL).min_width(0.0);
                    ui.leaf(Node::new(bid, style).offset(vec2(0.0, lift)).paint(move |p, r| {
                        p.rect(r, radius, t.well);
                        p.rect(r, radius, t.fill.fade(0.7 * v.clamp(0.0, 1.0)));
                        p.rect(r, radius, t.selection.fade(pick * 0.8));
                        p.inset_shadow(r, radius, Shadow::new(Color::black(if t.is_dark() { 0.22 } else { 0.1 }), 5.0, 1.5));
                        p.stroke(r, radius, 1.0 / p.scale_factor(), Fill::vertical(t.separator.fade(0.4), t.separator.fade(1.5)));
                        p.stroke(r, radius, 1.5, t.danger.fade(red * 0.8));
                        if v > 0.01 {
                            let l = p.layout_text(&spec, None);
                            p.with_transform(Transform::about(r.center(), 0.5 + 0.5 * v, Vec2::ZERO, v.clamp(0.0, 1.0)), |p| {
                                p.text(&l, r.center() - l.size * 0.5, t.text);
                            });
                        }
                    }));
                }
            });
        });
        ui.set_state(sid, s);
        let spoken = if self.masked { BULLET.repeat(filled) } else { value.clone() };
        let name = if self.base.label.is_some() { self.base.name() } else { "Verification code".into() };
        ui.describe(id, Semantics::new(Role::TextField, &*name).value(spoken));
        e.end(ui)
    }
}

impl Ui {
    /// A line of text the user can edit.
    pub fn text_field(&mut self, placeholder: impl Into<Arc<str>>, value: &mut String) -> TextResponse {
        TextField::new().placeholder(placeholder).show(self, value)
    }
    /// A text field that shows dots.
    pub fn password_field(&mut self, placeholder: impl Into<Arc<str>>, value: &mut String) -> TextResponse {
        TextField::new().placeholder(placeholder).password().show(self, value)
    }
    /// A round field with a magnifying glass.
    pub fn search_field(&mut self, placeholder: impl Into<Arc<str>>, value: &mut String) -> TextResponse {
        TextField::new().placeholder(placeholder).search().show(self, value)
    }
    /// Text of several lines that grows with its content.
    pub fn text_area(&mut self, placeholder: impl Into<Arc<str>>, value: &mut String) -> TextResponse {
        TextArea::new().placeholder(placeholder).show(self, value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stops(s: &str, from: usize, f: fn(&str, usize) -> usize) -> Vec<usize> {
        let (mut out, mut i) = (Vec::new(), from);
        loop {
            let j = f(s, i);
            if j == i {
                return out;
            }
            out.push(j);
            i = j;
        }
    }

    #[test]
    fn carets_stand_between_whole_characters() {
        let s = "a👨‍👩‍👧e\u{301}\r\n🇨🇳中";
        let right = stops(s, 0, next_grapheme);
        let mut left = stops(s, s.len(), prev_grapheme);
        assert_eq!(right.len(), 6);
        left.reverse();
        assert_eq!(left[1..], right[..5]);
        for i in 0..=s.len() + 3 {
            assert!(right.contains(&snap(s, i)) || snap(s, i) == 0);
        }
    }

    #[test]
    fn words_make_sense_in_chinese_and_english() {
        let s = "你好，世界 use Rust编写 don't";
        let parts: Vec<&str> = words(s).into_iter().map(|(r, _)| &s[r]).collect();
        assert_eq!(parts, ["你好", "，", "世界", " ", "use", " ", "Rust", "编写", " ", "don't"]);
        assert_eq!(&s[word_at(s, s.find("界").unwrap())], "世界");
        assert_eq!(&s[word_at(s, s.len())], "don't");
        if !MAC {
            let at: Vec<&str> = stops(s, 0, next_word).into_iter().map(|i| &s[i..]).collect();
            assert_eq!(at, ["，世界 use Rust编写 don't", "世界 use Rust编写 don't", "use Rust编写 don't", "Rust编写 don't", "编写 don't", "don't", ""]);
        }
        let back: Vec<&str> = stops(s, s.len(), prev_word).into_iter().map(|i| &s[i..]).collect();
        assert_eq!(back[..3], ["don't", "编写 don't", "Rust编写 don't"]);
        assert_eq!(next_word("a\nb", 1), 2);
        assert_eq!(prev_word("a\nb", 2), 1);
    }

    #[test]
    fn undo_goes_back_word_by_word_and_redo_returns() {
        let o = EditOptions { multiline: true, ..Default::default() };
        let (mut st, mut v) = (EditState::default(), String::new());
        st.sync(&v);
        for (i, c) in "hello big world".chars().enumerate() {
            st.insert(&mut v, &c.to_string(), &o, Kind::Type, i as f64 * 0.1);
        }
        let mut seen = vec![v.clone()];
        while st.undo(&mut v) {
            seen.push(v.clone());
        }
        assert_eq!(seen, ["hello big world", "hello big", "hello", ""]);
        while st.redo(&mut v) {}
        assert_eq!(v, "hello big world");
        for i in 0..5 {
            let to = v.len();
            st.erase(&mut v, to - 1..to, Kind::Erase, 2.0 + i as f64 * 0.1);
        }
        assert_eq!(v, "hello big ");
        st.undo(&mut v);
        assert_eq!((v.as_str(), st.head), ("hello big world", 15));
    }

    #[test]
    fn outside_changes_move_the_caret_with_its_text() {
        let mut st = EditState::default();
        st.sync("123456");
        assert_eq!(st.head, 6);
        st.sync("123 456");
        assert_eq!(st.head, 7);
        st.select(2, 2);
        st.sync("0123 456");
        assert_eq!(st.head, 3);
        st.sync("中");
        assert!(st.head == 0 || st.head == 3);
        st.sync("");
        assert_eq!(st.head, 0);
    }

    #[test]
    fn limits_and_filters() {
        let o = EditOptions { max_length: Some(3), filter: Some(Rc::new(|c: char| c.is_ascii_digit())), ..Default::default() };
        let (mut st, mut v) = (EditState::default(), String::new());
        st.sync(&v);
        assert!(!st.insert(&mut v, "1a２345\n", &o, Kind::Other, 0.0));
        assert_eq!(v, "123");
        st.select(0, 3);
        // Nothing usable: the selection stays.
        st.insert(&mut v, "abc", &o, Kind::Other, 0.0);
        assert_eq!((v.as_str(), st.selection()), ("123", 0..3));
        let o = EditOptions { max_length: Some(2), ..Default::default() };
        st.insert(&mut v, "👨‍👩‍👧👍🏽x", &o, Kind::Other, 0.0);
        assert_eq!(v, "👨‍👩‍👧👍🏽");
    }

    #[test]
    fn layout_reuses_paragraphs() {
        let mut ts = crate::text::TextSystem::new();
        let font = TextStyle::new(14.0, 400);
        let mut text: Vec<String> = (0..200).map(|i| format!("line {i} 你好")).collect();
        let a = Lines::build(&Rc::default(), text.join("\n"), &font, Some(300.0), &mut |s, w| ts.layout(s, w));
        text[100] = "changed".into();
        text.insert(101, "new\r\nand".into());
        let b = Lines::build(&a, text.join("\n"), &font, Some(300.0), &mut |s, w| ts.layout(s, w));
        assert_eq!(b.paras.len(), 202);
        assert!(Rc::ptr_eq(&a.paras[99].layout, &b.paras[99].layout));
        assert!(Rc::ptr_eq(&a.paras[101].layout, &b.paras[103].layout));
        for i in [0, 150, 1200, b.text.len()] {
            let i = snap(&b.text, i);
            let c = b.caret(i, false);
            assert_eq!(b.hit(vec2(c.x, c.y + 3.0)).0, i);
        }
        // Everything but the paragraphs below the caret is selected.
        assert_eq!(b.selection(&(0..b.text.len()), |_| true).len(), 202);
    }

    #[test]
    fn a_broken_line_has_two_places_for_the_caret() {
        let mut ts = crate::text::TextSystem::new();
        let l = Lines::build(&Rc::default(), "一二三四五六七八九十".repeat(3), &TextStyle::new(16.0, 400), Some(100.0), &mut |s, w| ts.layout(s, w));
        let first = l.line(0, false);
        let (upper, lower) = (l.caret(first.end, true), l.caret(first.end, false));
        assert!(upper.y < lower.y && upper.x > 80.0 && lower.x < 1.0, "{upper:?} {lower:?}");
        assert_eq!(l.hit(vec2(99.0, 3.0)), (first.end, true));
        assert_eq!(l.line(first.end, true), first);
    }

    #[test]
    fn a_resting_caret_stops_blinking() {
        assert_eq!(blink(0.0).0, 1.0);
        assert_eq!(blink(0.9), (0.0, blink(0.9).1));
        assert_eq!(blink(60.0), (1.0, None));
    }

    #[test]
    fn a_long_text_is_not_laid_out_before_its_width_is_known() {
        use crate::testing::Harness;
        let mut text = "The quick brown fox jumps over the lazy dog, twice.\n".repeat(400);
        let mut t = Harness::new(300.0, 300.0);
        let mut ui = |ui: &mut Ui| _ = TextArea::new().id(Id::new("text")).show(ui, &mut text);
        let lines = |t: &mut Harness| t.ui.with_state(Id::new("text"), |s: &mut EditState| s.lines.clone());
        t.step(1.0 / 60.0, &mut ui);
        assert_eq!(lines(&mut t).paras.len(), 1);
        assert!(t.animating && !t.ui.list.prims.iter().all(Vec::is_empty));
        t.settle(&mut ui);
        let l = lines(&mut t);
        assert_eq!(l.paras.len(), 401);
        assert!(l.wrap.is_some() && l.size.y > 401.0 * l.line_height());
        // It goes when the field was closed for some time, and comes back.
        t.run(25.0, &mut |ui| ui.label("something else"));
        assert!(lines(&mut t).paras.is_empty());
        t.settle(&mut ui);
        assert_eq!(lines(&mut t).paras.len(), 401);
    }
}
