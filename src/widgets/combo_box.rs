//! Text fields that help with typing: suggestions, and several values as chips.

use super::command::{ListDrop, arrive, fold, fuzzy, highlighted};
use super::text_field::{Edit, EditLook, EditOptions, FieldBase, FieldSkin, TextResponse, field_methods, is_composing};
use super::{ControlSize, Floating, ScrollArea, styled};
use crate::anim::Spring;
use crate::geom::{Edges, Rect, Vec2, rect, vec2};
use crate::icons::{self, Icon};
use crate::id::Id;
use crate::input::{CursorIcon, Event, Key, Modifiers};
use crate::style::{Align, Justify, Len, Style, Styled};
use crate::text::{TextSpec, TextStyle};
use crate::ui::{Node, Placement, Role, Semantics, Sense, Side, Ui};
use std::ops::Range;
use std::rc::Rc;
use std::sync::Arc;

// --- ComboBox -----------------------------------------------------------------------------

/// An option that matches, and the letters to set apart in it.
#[derive(Clone, Debug)]
struct Match {
    index: usize,
    marks: Vec<Range<usize>>,
}

/// Where `query` (folded) occurs in `text`: byte range, and 0 at the start, 1 at the start
/// of a word, 2 elsewhere.
fn find(query: &[char], text: &str) -> Option<(u8, Range<usize>)> {
    let mut best: Option<(u8, Range<usize>)> = None;
    let mut before: Option<char> = None;
    for (i, c) in text.char_indices() {
        let mut rest = text[i..].char_indices();
        let mut end = i;
        if query.iter().all(|q| rest.next().is_some_and(|(k, c)| {
            end = i + k + c.len_utf8();
            fold(c) == *q
        })) {
            let rank = match before {
                None => 0,
                Some(b) if !b.is_alphanumeric() => 1,
                _ => 2,
            };
            if best.as_ref().is_none_or(|b| rank < b.0) {
                best = Some((rank, i..end));
            }
            if rank < 2 {
                break;
            }
        }
        before = Some(c);
    }
    best
}

fn matches<'a>(options: impl Iterator<Item = &'a str> + Clone, query: &str) -> Vec<Match> {
    let q: Vec<char> = query.trim().chars().map(fold).collect();
    if q.is_empty() {
        return options.enumerate().map(|(index, _)| Match { index, marks: Vec::new() }).collect();
    }
    let mut found: Vec<(u8, Match)> =
        options.clone().enumerate().filter_map(|(index, o)| find(&q, o).map(|(rank, r)| (rank, Match { index, marks: vec![r] }))).collect();
    if found.is_empty() {
        // Perhaps a letter was left out.
        let q: Vec<char> = q.into_iter().filter(|c| !c.is_whitespace()).collect();
        let mut loose: Vec<(f32, Match)> =
            options.enumerate().filter_map(|(index, o)| fuzzy(&q, o).map(|(s, marks)| (s, Match { index, marks }))).collect();
        loose.sort_by(|a, b| b.0.total_cmp(&a.0));
        return loose.into_iter().map(|(_, m)| m).collect();
    }
    found.sort_by_key(|(rank, _)| *rank);
    found.into_iter().map(|(_, m)| m).collect()
}

#[derive(Clone, Default)]
struct ComboState {
    open: bool,
    /// The text in the field. Differs from the value while an entry is looked up.
    text: String,
    /// The value `text` belongs to.
    value: Option<String>,
    /// Something was typed since the list opened, so it is filtered.
    typed: bool,
    active: Option<usize>,
    reveal: bool,
    key: Option<(String, u64)>,
    found: Rc<Vec<Match>>,
    /// When `found` last changed.
    changed: f64,
    pointer: Option<Vec2>,
}

/// A text field with a list of suggestions that shrinks while typing.
///
/// The value is always one of the options, or empty, unless [`ComboBox::free_text`] allows
/// anything. `changed` is set when it changes and `submitted` when the user settles on a
/// value with Enter or a click.
///
/// ```no_run
/// # use synex_ui::prelude::*;
/// # fn demo(ui: &mut Ui, city: &mut String) {
/// ComboBox::new(&["Beijing", "Shanghai", "Shenzhen"]).label("City").show(ui, city);
/// # }
/// ```
pub struct ComboBox<'a> {
    base: FieldBase,
    style: Style,
    len: usize,
    get: Box<dyn Fn(usize) -> &'a str + 'a>,
    icon: Option<Icon>,
    free: bool,
    empty: Arc<str>,
    rows: usize,
}

impl Styled for ComboBox<'_> {
    fn style_mut(&mut self) -> &mut Style {
        &mut self.style
    }
}
field_methods!(ComboBox<'_>);

/// Height of a row as designed.
const ROW: f32 = 34.0;

impl<'a> ComboBox<'a> {
    pub fn new<S: AsRef<str>>(options: &'a [S]) -> Self {
        ComboBox {
            base: FieldBase::default(),
            style: Style::column().min_width(0.0),
            len: options.len(),
            get: Box::new(|i| options.get(i).map_or("", AsRef::as_ref)),
            icon: None,
            free: false,
            empty: "No matches".into(),
            rows: 7,
        }
    }
    /// Icon before the text.
    pub fn icon(mut self, i: Icon) -> Self {
        self.icon = Some(i);
        self
    }
    /// Accept text that is not among the options.
    pub fn free_text(mut self) -> Self {
        self.free = true;
        self
    }
    /// Shown when nothing matches.
    pub fn empty_text(mut self, s: impl Into<Arc<str>>) -> Self {
        self.empty = s.into();
        self
    }
    /// Rows that are visible without scrolling.
    pub fn max_rows(mut self, n: usize) -> Self {
        self.rows = n.clamp(1, 50);
        self
    }

    pub fn show(mut self, ui: &mut Ui, value: &mut String) -> TextResponse {
        crate::widgets::dressed!(self, ui, show(value));
        let enabled = self.base.enabled;
        ui.disabled(!enabled, |ui| self.build(ui, value))
    }

    fn options(&self) -> impl Iterator<Item = &'a str> + Clone + '_ {
        (0..self.len).map(|i| (self.get)(i))
    }
    fn stamp(&self) -> u64 {
        use std::hash::{Hash, Hasher};
        let mut h = std::hash::DefaultHasher::new();
        self.options().for_each(|o| o.hash(&mut h));
        h.finish()
    }

    fn build(self, ui: &mut Ui, value: &mut String) -> TextResponse {
        let t = ui.theme();
        let base = &self.base;
        let id = base.make_id(ui, "combo-box");
        let (fid, sid, chevron) = (id.with("list"), id.with("combo"), id.with("chevron"));
        let mut s: ComboState = ui.with_state(sid, |s: &mut ComboState| std::mem::take(s));
        let before = value.clone();
        if s.value.as_ref() != Some(value) {
            s.text = value.clone();
            s.value = Some(value.clone());
        }

        // A press anywhere in the list keeps the keyboard with the field.
        ui.interact(fid, Sense::FOCUS);
        if ui.has_focus(fid) {
            ui.focus(id);
        }
        let toggled = ui.interact(chevron, Sense::TAP).press_started;
        if toggled {
            ui.focus(id);
        }
        // Escape first ends a composition.
        if s.open && !is_composing(ui, id) && ui.dismissed(fid, Some(id)) {
            s.open = false;
        }
        let was_open = s.open;
        let mut picked = None;
        if ui.has_focus(id) && ui.is_enabled() && !is_composing(ui, id) {
            let mut steps = 0i64;
            for (key, d) in [(Key::Down, 1), (Key::Up, -1)] {
                while ui.consume_key(Modifiers::NONE, key) {
                    steps += d;
                }
            }
            let pages = [(Key::PageDown, 6), (Key::PageUp, -6)];
            for (key, d) in pages.into_iter().filter(|_| s.open) {
                while ui.consume_key(Modifiers::NONE, key) {
                    steps += d;
                }
            }
            let n = s.found.len() as i64;
            if steps != 0 && !s.open {
                s.open = true;
            } else if steps != 0 && n > 0 {
                let at = s.active.map(|a| a as i64);
                s.active = Some(match at {
                    None if steps > 0 => 0,
                    None => n - 1,
                    Some(a) if steps.abs() == 1 => (a + steps).rem_euclid(n),
                    Some(a) => (a + steps).clamp(0, n - 1),
                } as usize);
                s.reveal = true;
            }
            if s.open {
                let choice = s.active.and_then(|a| s.found.get(a));
                if let Some(m) = choice
                    && ui.consume_key(Modifiers::NONE, Key::Enter)
                {
                    picked = Some(m.index);
                }
                // Tab takes the highlighted entry along and moves on.
                let mut tab = false;
                ui.consume_events(|e, _| {
                    tab |= matches!(e, Event::Key { key: Key::Tab, .. });
                    false
                });
                if tab {
                    picked = picked.or(choice.filter(|_| s.typed).map(|m| m.index));
                    s.open = false;
                }
            }
        }

        let (h, pad, text_size, icon_size) = base.size.metrics(&t);
        let font = TextStyle { size: text_size, ..t.body.clone() };
        let mut e = Edit::begin(ui, id, &mut s.text, font.clone(), EditOptions { select_all: true, ..Default::default() });
        if toggled {
            s.open = !was_open;
        } else if e.resp.press_started {
            s.open = true;
        }
        if e.resp.changed {
            s.open = true;
            s.typed = true;
            s.active = None;
            if self.free || s.text.is_empty() {
                *value = s.text.clone();
            }
        }
        if let Some(m) = self.list_click(ui, fid, &mut s) {
            picked = Some(m);
        }
        if let Some(i) = picked {
            let text = (self.get)(i);
            e.set(&mut s.text, text, ui.time());
            *value = text.to_string();
            e.submitted = true;
            s.open = false;
        } else if e.submitted && !self.free {
            // Enter on something that is not an option.
            let exact = self.options().find(|o| o.to_lowercase() == s.text.trim().to_lowercase());
            match exact {
                Some(o) => {
                    e.set(&mut s.text, o, ui.time());
                    *value = o.to_string();
                }
                None if s.text.is_empty() => {}
                None => (e.submitted, e.rejected) = (false, true),
            }
            s.open &= !e.submitted;
        } else if e.submitted {
            s.open = false;
        }
        if e.lost_focus {
            s.open = false;
            s.text = value.clone();
        }
        e.resp.changed = *value != before;
        s.value = Some(value.clone());
        s.open &= ui.is_enabled();

        if s.open && !was_open {
            s.typed = e.resp.changed && picked.is_none();
            s.active = None;
        }
        if s.open {
            let query = if s.typed { s.text.clone() } else { String::new() };
            let stamp = self.stamp();
            let fresh = !was_open || s.key.as_ref().is_none_or(|k| k.0 != query || k.1 != stamp);
            if fresh {
                s.found = Rc::new(matches(self.options(), &query));
                s.key = Some((query, stamp));
                s.changed = ui.time();
                // With free text Enter must keep what was typed until an entry is chosen.
                s.active = if s.typed {
                    (!self.free && !s.found.is_empty()).then_some(0)
                } else {
                    s.found.iter().position(|m| (self.get)(m.index) == value.as_str())
                };
                s.reveal = true;
            }
        }

        let k = t.scale;
        let skin = FieldSkin::new(ui, &e, base.error.is_some(), base.corners(&t, h), base.face);
        let focus = skin.focus;
        base.shell(ui, id, self.style.clone(), focus, None, |ui| {
            let left = if self.icon.is_some() { pad - 4.0 * k } else { pad - 3.0 * k };
            let style = Style::row().height(h).padding((left, 0.0, (h.min(44.0 * k) - 26.0 * k) * 0.5, 0.0)).gap(7.0 * k).min_width(0.0);
            let node = skin.node(ui, id, style);
            ui.add(node, |ui| {
                if let Some(i) = self.icon {
                    let c = t.text_tertiary.lerp(t.text, focus * 0.8);
                    let style = Style::row().size(icon_size, icon_size).shrink(0.0);
                    ui.leaf(Node::new(id.with("icon"), style).paint(move |p, r| p.icon(i, r, c)));
                }
                e.line(ui, &s.text, &EditLook::new(&t, base.placeholder.clone()));
                let turn = ui.animate_bool(chevron.with("turn"), s.open, Spring::SNAPPY);
                self.chevron(ui, chevron, turn);
            });
        });
        let place = Placement::Anchor { to: id, side: Side::Bottom, align: 0.0, gap: 6.0 * k, match_width: true };
        let width = e.resp.rect.w.max(80.0);
        let radius = base.corners(&t, h) + 4.0 * k;
        let inner = 5.0 * k;
        Floating::new(fid, place).radius(radius).styled(|_| Style::column().padding(inner).width(width)).show(ui, s.open, |ui| {
            self.list(ui, fid, &mut s, value, &font, radius - inner);
        });
        let active = s.active.and_then(|a| s.found.get(a)).filter(|_| s.open).map(|m| fid.with(("row", m.index)));
        ui.describe(id, Semantics::new(Role::ComboBox, &*base.name()).value(s.text.clone()).expanded(s.open).active(active));
        ui.with_state(sid, |x: &mut ComboState| *x = s);
        e.end(ui)
    }

    fn chevron(&self, ui: &mut Ui, id: Id, turn: f32) {
        let t = ui.theme();
        let resp = ui.interact(id, Sense::TAP);
        if resp.hovered {
            ui.set_cursor(CursorIcon::Pointer);
        }
        let hover = ui.animate_bool(id.with("hover"), resp.hovered, Spring::SMOOTH).clamp(0.0, 1.0);
        let (fill, color) = (t.fill_hover.fade(hover), t.text_secondary.lerp(t.text, hover));
        let k = t.scale;
        ui.leaf(Node::new(id, Style::row().size(26.0 * k, 26.0 * k).shrink(0.0)).paint(move |p, r| {
            p.circle(r.center(), 13.0 * k, fill);
            p.icon_rotated(icons::CHEVRON_DOWN, r.centered_square(15.0 * k), color, turn * std::f32::consts::PI);
        }));
    }

    /// The option that was clicked.
    fn list_click(&self, ui: &mut Ui, fid: Id, s: &mut ComboState) -> Option<usize> {
        let resp = ui.interact(fid.with("rows"), Sense::TAP);
        let row = ROW * ui.theme().scale;
        let at = resp.pointer.filter(|_| resp.hovered || resp.clicked).map(|p| ((p.y - resp.rect.y) / row).floor().max(0.0) as usize);
        let under = at.filter(|i| *i < s.found.len());
        // A pointer that merely lies there must not take the highlight from the keyboard.
        if resp.pointer != s.pointer {
            if under.is_some() && s.pointer.is_some() {
                s.active = under;
            }
            s.pointer = resp.pointer;
        }
        if under.is_some() {
            ui.set_cursor(CursorIcon::Pointer);
        }
        under.filter(|_| resp.clicked && s.open).and_then(|i| s.found.get(i)).map(|m| m.index)
    }

    fn list(&self, ui: &mut Ui, fid: Id, s: &mut ComboState, value: &str, font: &TextStyle, radius: f32) {
        let t = ui.theme();
        let k = t.scale;
        let row_h = ROW * k;
        let (lid, n) = (fid.with("scroll"), s.found.len());
        let want = if n == 0 { 56.0 * k } else { row_h * n.min(self.rows) as f32 };
        let hid = fid.with("height");
        let known = ui.rect_of(fid).is_some();
        if !known {
            ui.set_animation(hid, want);
        }
        let height = ui.animate(hid, want, Spring::new(0.24, 0.9)).max(0.0);
        if n == 0 {
            let eid = fid.with("empty");
            ui.describe(eid, Semantics::new(Role::Label, &*self.empty));
            let style = Style::row().height(height).justify(Justify::Center);
            ui.add(Node::new(eid, style), |ui| {
                ui.text_node(eid.with("text"), Style::row(), TextSpec::new(ui.tr(&self.empty), t.body.clone()).ellipsis(), t.text_tertiary);
            });
            return;
        }
        let scroll = ui.scroll_offset(lid).y;
        if s.reveal {
            s.reveal = false;
            let top = s.active.unwrap_or(0) as f32 * row_h;
            let to = if known { scroll.min(top).max(top + row_h - want) } else { top - want * 0.5 + row_h * 0.5 };
            ui.scroll_to(lid, vec2(0.0, to.clamp(0.0, (n as f32 * row_h - want).max(0.0))));
        }
        let drop = ListDrop::new(ui, fid.with("drop"), s.active.map(|a| (a as f32 * row_h, row_h)), !known);
        let fresh = ui.time() - s.changed < 0.05;
        let first = (((scroll - row_h) / row_h).floor().max(0.0) as usize).min(n);
        let last = (((scroll + want + row_h) / row_h).ceil().max(0.0) as usize).min(n);
        let area = ScrollArea::vertical().id(lid).no_focus().radius(radius).content(|s| s.gap(0.0)).styled(|_| Style::column().height(height));
        // Without this the bar would flash while the list changes its height.
        let area = if n <= self.rows { area.hide_bars() } else { area };
        area.show(ui, |ui| {
            let style = Style::column().height(n as f32 * row_h).shrink(0.0);
            ui.add(Node::new(fid.with("rows"), style), |ui| {
                drop.show(ui, radius);
                for (i, m) in s.found.iter().enumerate().take(last).skip(first) {
                    let text = (self.get)(m.index);
                    let row = fid.with(("row", m.index));
                    let current = text == value;
                    ui.describe(row, Semantics::new(Role::ListItem, text).toggled(current));
                    let spec = highlighted(text, font.clone(), &m.marks, t.ink(t.accent));
                    let style = Style::row()
                        .absolute(Some(0.0), Some(i as f32 * row_h), Some(0.0), None)
                        .height(row_h)
                        .padding((10.0 * k, 0.0, 10.0 * k, 0.0))
                        .gap(8.0 * k);
                    let (dy, v) = arrive(ui, row, i as f32 * row_h, row_h, fresh);
                    ui.add(Node::new(row, style).raised().offset(vec2(0.0, dy)).opacity(v), |ui| {
                        ui.text_node(row.with("text"), Style::row().grow(1.0).min_width(0.0), spec, t.text);
                        if current {
                            let c = t.focus;
                            ui.leaf(Node::new(row.with("check"), Style::row().size(16.0 * k, 16.0 * k).shrink(0.0)).paint(move |p, r| p.icon(icons::CHECK, r, c)));
                        }
                    });
                }
            });
        });
    }
}

// --- TokenField ---------------------------------------------------------------------------

/// A chip that was removed and is still shrinking away.
#[derive(Clone, Debug)]
struct Ghost {
    text: Arc<str>,
    /// Relative to the box around the chips.
    rect: Rect,
    since: f64,
}

#[derive(Clone, Default)]
struct TokenState {
    text: String,
    /// Chips that exist when the field appears do not pop in.
    seen: bool,
    ghosts: Vec<Ghost>,
}

/// Several values as chips inside one field, for tags or addresses. Enter or a comma adds
/// what was typed, Backspace in an empty field removes the last one.
///
/// ```no_run
/// # use synex_ui::prelude::*;
/// # fn demo(ui: &mut Ui, tags: &mut Vec<String>) {
/// TokenField::new().label("Tags").placeholder("Add a tag").show(ui, tags);
/// # }
/// ```
pub struct TokenField {
    base: FieldBase,
    style: Style,
    max: usize,
    icon: Option<Icon>,
}
styled!(TokenField);
field_methods!(TokenField);

impl Default for TokenField {
    fn default() -> Self {
        TokenField::new()
    }
}

/// Characters that end a value, also as typed by a Chinese input method.
const SEPARATORS: [char; 6] = [',', '，', ';', '；', '、', '\n'];
/// Height of a chip as designed.
const CHIP: f32 = 26.0;

impl TokenField {
    pub fn new() -> Self {
        TokenField { base: FieldBase::default(), style: Style::column().min_width(0.0), max: usize::MAX, icon: None }
    }
    /// Icon inside every chip.
    pub fn icon(mut self, i: Icon) -> Self {
        self.icon = Some(i);
        self
    }
    /// Take no more than `n` values.
    pub fn max_tokens(mut self, n: usize) -> Self {
        self.max = n;
        self
    }

    pub fn show(mut self, ui: &mut Ui, tokens: &mut Vec<String>) -> TextResponse {
        crate::widgets::dressed!(self, ui, show(tokens));
        let enabled = self.base.enabled;
        ui.disabled(!enabled, |ui| self.build(ui, tokens))
    }

    fn build(self, ui: &mut Ui, tokens: &mut Vec<String>) -> TextResponse {
        let t = ui.theme();
        let base = &self.base;
        let id = base.make_id(ui, "token-field");
        let (sid, inner) = (id.with("tokens"), id.with("inner"));
        let mut s: TokenState = ui.state(sid);
        let now = ui.time();
        let mut changed = false;
        let chip_id = |token: &str, copy: usize| id.with(("chip", token, copy));
        // Equal values may come from outside; count them to tell their chips apart.
        let ids = |tokens: &[String]| -> Vec<Id> {
            let mut seen = std::collections::HashMap::<&str, usize>::new();
            tokens
                .iter()
                .map(|t| {
                    let n = seen.entry(t).or_default();
                    *n += 1;
                    chip_id(t, *n)
                })
                .collect()
        };

        let mut remove = None;
        for (i, c) in ids(tokens).into_iter().enumerate() {
            if ui.interact(c.with("remove"), Sense::TAP).clicked {
                remove = Some(i);
            }
        }
        if ui.has_focus(id) && s.text.is_empty() && !tokens.is_empty() && !is_composing(ui, id) && ui.is_enabled() {
            ui.consume_events(|e, m| {
                let Event::Key { key: Key::Backspace, repeat, .. } = e else { return false };
                // Holding the key empties the text, but does not go on with the chips.
                if !repeat && m == Modifiers::NONE {
                    remove = Some(tokens.len() - 1);
                }
                true
            });
        }
        if let Some(i) = remove {
            let c = ids(tokens)[i];
            let origin = ui.rect_of(inner).unwrap_or_default().min();
            let text = tokens.remove(i);
            if let Some(r) = ui.rect_of(c) {
                s.ghosts.push(Ghost { text: text.into(), rect: r.translate(-origin), since: now });
            }
            changed = true;
        }

        let full = tokens.len() >= self.max;
        let (h, _, text_size, _) = base.size.metrics(&t);
        // The chips are as large as the text beside them.
        let grown = text_size / ControlSize::Medium.metrics(&t).2;
        let k = t.scale * grown;
        let font = TextStyle { size: t.body.size * grown, ..t.body.clone() };
        let opts = EditOptions { line_break: Some(','), read_only: full, max_length: Some(500), ..Default::default() };
        let mut e = Edit::begin(ui, id, &mut s.text, font, opts);
        let mut parts: Vec<String> = Vec::new();
        if s.text.contains(SEPARATORS) {
            parts = s.text.split(SEPARATORS).map(str::to_string).collect();
            let rest = parts.pop().unwrap_or_default();
            e.set(&mut s.text, rest.trim_start(), now);
        } else if (e.submitted || e.lost_focus) && !s.text.trim().is_empty() {
            // Enter first adds what was typed and only submits an empty field.
            e.submitted = false;
            parts.push(std::mem::take(&mut s.text));
            e.set(&mut s.text, "", now);
        }
        for p in parts {
            let p = p.trim();
            if p.is_empty() || tokens.len() >= self.max {
                continue;
            }
            match tokens.iter().position(|t| t == p) {
                // Already there: point at it instead.
                Some(i) => {
                    let pop = chip_id(tokens[i].as_str(), 1).with("pop");
                    ui.animate(pop, 1.0, Spring::BOUNCY);
                    ui.impulse(pop, 5.0);
                }
                None => {
                    tokens.push(p.to_string());
                    changed = true;
                }
            }
        }
        e.resp.changed = changed;

        let radius = base.corners(&t, h);
        let skin = FieldSkin::new(ui, &e, base.error.is_some(), radius, base.face);
        let focus = skin.focus;
        let pad = (h - CHIP * k) * 0.5;
        // The box follows its content smoothly when a new line of chips begins.
        let hid = id.with("height");
        let natural = ui.rect_of(inner).map(|r| r.h.max(h));
        if !s.seen && let Some(h) = natural {
            ui.set_animation(hid, h);
        }
        let style = Style::column().min_width(0.0);
        let style = match natural {
            Some(n) => style.height(ui.animate(hid, n, Spring::new(0.22, 0.95))),
            None => style.min_height(h),
        };
        s.ghosts.retain(|g| now - g.since < 0.18);
        base.shell(ui, id, self.style.clone(), focus, None, |ui| {
            let node = skin.node(ui, id, style);
            ui.add(node.clip(radius), |ui| {
                let left = if tokens.is_empty() { 13.0 * k - pad } else { 0.0 };
                let style = Style::row().wrap().gap(5.0 * k).padding(Edges::all(pad)).width(Len::FULL).shrink(0.0);
                ui.add(Node::new(inner, style), |ui| {
                    for (i, g) in s.ghosts.iter().enumerate() {
                        self.ghost(ui, id.with(("ghost", i)), g, now, k);
                    }
                    for (c, text) in ids(tokens).into_iter().zip(tokens.iter()) {
                        self.chip(ui, c, text.as_str().into(), s.seen, k);
                    }
                    let left = ui.animate(id.with("left"), left, Spring::SNAPPY).max(0.0);
                    let style = Style::row().grow(1.0).min_width(if full { 8.0 } else { 84.0 } * k).height(CHIP * k).padding(Edges::new(left + 3.0 * k, 0.0, 6.0 * k, 0.0));
                    ui.add(Node::new(id.with("input"), style).glide(Spring::SNAPPY), |ui| {
                        let hint = base.placeholder.clone().filter(|_| tokens.is_empty() || e.resp.focused && !full);
                        let look = EditLook { width: 60.0 * k, ..EditLook::new(&t, hint) };
                        e.line(ui, &s.text, &look);
                    });
                });
            });
        });
        s.seen |= natural.is_some();
        ui.set_state(sid, s);
        ui.describe(id, Semantics::new(Role::TextField, &*base.name()).value(tokens.join(", ")));
        e.end(ui)
    }

    fn chip(&self, ui: &mut Ui, id: Id, text: Arc<str>, pop: bool, k: f32) {
        let t = ui.theme();
        let xid = id.with("remove");
        let resp = ui.interact(xid, Sense::TAP);
        if resp.hovered {
            ui.set_cursor(CursorIcon::Pointer);
        }
        let hover = ui.animate_bool(id.with("hover"), resp.hovered, Spring::SMOOTH).clamp(0.0, 1.0);
        let press = ui.animate_bool(id.with("press"), resp.pressed, Spring::TIGHT).clamp(0.0, 1.0);
        let v = ui.animate_from(id.with("pop"), if pop { 0.0 } else { 1.0 }, 1.0, Spring::new(0.32, 0.62));
        ui.describe(id, Semantics::new(Role::ListItem, &*text));
        ui.describe(xid, Semantics::new(Role::Button, ui.tr_with("Remove {}", &text)));
        let (fill, edge) = (t.fill_hover, t.separator);
        let (cross, back) = (t.text_secondary.lerp(t.text, hover), t.fill_pressed.fade(hover + press * 0.5));
        let style = Style::row().height(CHIP * k).padding((if self.icon.is_some() { 7.0 } else { 10.0 } * k, 0.0, 4.0 * k, 0.0)).gap(5.0 * k).min_width(0.0).max_width(Len::FULL);
        let node = Node::new(id, style).scale(0.6 + 0.4 * v).opacity(v).glide(Spring::SNAPPY).paint(move |p, r| {
            p.rect(r, 8.0 * k, fill);
            p.stroke(r, 8.0 * k, 1.0 / p.scale_factor(), edge);
        });
        ui.add(node, |ui| {
            if let Some(i) = self.icon {
                let c = t.text_secondary;
                ui.leaf(Node::new(id.with("icon"), Style::row().size(14.0 * k, 14.0 * k).shrink(0.0)).paint(move |p, r| p.icon(i, r, c)));
            }
            ui.text_node(id.with("text"), Style::row().min_width(0.0), TextSpec::new(text, t.body.clone().size(13.0 * k)).ellipsis(), t.text);
            ui.leaf(Node::new(xid, Style::row().size(18.0 * k, 18.0 * k).shrink(0.0)).paint(move |p, r| {
                p.circle(r.center(), 9.0 * k, back);
                p.icon(icons::CLOSE, r.centered_square(11.0 * k), cross);
            }));
        });
    }

    fn ghost(&self, ui: &mut Ui, id: Id, g: &Ghost, now: f64, scale: f32) {
        let t = ui.theme();
        let k = ((now - g.since) / 0.18).clamp(0.0, 1.0) as f32;
        ui.request_repaint();
        let spec = TextSpec::new(g.text.clone(), t.body.clone().size(13.0 * scale)).ellipsis();
        let (icon, left) = (self.icon, if self.icon.is_some() { 26.0 } else { 10.0 } * scale);
        let style = Style::row().absolute(Some(g.rect.x), Some(g.rect.y), None, None).size(g.rect.w, g.rect.h).align(Align::Center);
        ui.leaf(Node::new(id, style).scale(1.0 - 0.35 * k).opacity(1.0 - k).paint(move |p, r| {
            p.rect(r, 8.0 * scale, t.fill_hover);
            if let Some(i) = icon {
                p.icon(i, rect(r.x + 7.0 * scale, r.center().y - 7.0 * scale, 14.0 * scale, 14.0 * scale), t.text_secondary);
            }
            let l = p.layout_text(&spec, Some((r.w - left - 26.0 * scale).max(0.0)));
            p.text(&l, vec2(r.x + left, r.center().y - l.size.y * 0.5), t.text);
        }));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn order(options: &[&'static str], q: &str) -> Vec<&'static str> {
        matches(options.iter().copied(), q).into_iter().map(|m| options[m.index]).collect()
    }

    #[test]
    fn beginnings_come_before_middles() {
        let o = ["Reset", "Offset", "Settings", "Data set"];
        assert_eq!(order(&o, "SET"), ["Settings", "Data set", "Reset", "Offset"]);
        assert_eq!(order(&o, ""), o);
        assert_eq!(order(&o, "stgs"), ["Settings"]);
        assert!(order(&o, "xyz").is_empty());
    }

    #[test]
    fn chinese_matches_anywhere() {
        let m = matches(["上海市", "北京市海淀区"].into_iter(), "海");
        assert_eq!(m.len(), 2);
        assert_eq!(m[0].marks, [3..6]);
        assert_eq!(m[1].marks, [9..12]);
    }
}
