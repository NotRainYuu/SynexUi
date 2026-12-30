//! Menus made of liquid glass: attached to a button, at the pointer, nested, and as
//! a menu bar.
//!
//! All of them, and the lists of [`Select`](crate::widgets::Select), run on one engine.
//! A [`Session`] tracks the pointer and the keyboard over every open sheet at once,
//! [`sheet`] draws one of them, and [`MenuUi`] is what your closure fills it with.

use super::button::{Finish, PressMotion, focus_ring, icon_node};
use super::list::row_scale;
use super::{ControlSize, ScrollArea, styled};
use crate::anim::{Easing, Spring};
use crate::color::{Color, Fill};
use crate::geom::{Edges, Radii, Rect, Vec2, lerp, rect, vec2};
use crate::icons::{self, Icon};
use crate::id::Id;
use crate::input::{CursorIcon, Event, Key, Modifiers};
use crate::paint::{GlassState, Painter, Shadow, Transform};
use crate::style::{Justify, Style};
use crate::text::{TextSpec, TextStyle};
use crate::theme::{Glass, Theme};
use crate::ui::{Node, Placement, Response, Role, Semantics, Sense, Side, Ui};
use std::rc::Rc;
use std::sync::Arc;

// Sizes as designed. Whoever uses them multiplies them by the scale of the theme.

/// Between the edge of a sheet and its rows.
pub(crate) const PAD: f32 = 6.0;
/// Between the edge of a row and its content.
pub(crate) const INSET: f32 = 10.0;
/// Height of a row, and of one with a second line of text.
pub(crate) const ROW: f32 = 32.0;
pub(crate) const TALL_ROW: f32 = 48.0;
pub(crate) const HEADER: f32 = 28.0;
pub(crate) const LINE: f32 = 9.0;

/// Width of the columns for marks and icons, with the gap behind them.
pub(crate) const MARK_COLUMN: f32 = 22.0;
pub(crate) const BOX_COLUMN: f32 = 26.0;
pub(crate) const ICON_COLUMN: f32 = 26.0;

/// Above panels, popovers and dialogs, below toasts and tooltips.
const PRIORITY: i32 = 10;
/// Least width of a menu, and the most that long labels make of it.
const NARROW: f32 = 180.0;
const WIDE: f32 = 340.0;
/// How far a submenu lies over its parent.
const OVERLAP: f32 = 5.0;
/// Seconds the pointer rests on an item before its submenu opens.
const SUBMENU_DELAY: f64 = 0.16;
/// Seconds the pointer may stop on its way to a submenu.
const GRACE: f64 = 0.3;
/// Seconds from choosing an item until it acts and the menu closes.
const BLINK: f64 = 0.13;
/// How long rows take to appear, all of them together.
const UNFOLD: f32 = 0.4;

// --- Tracking ----------------------------------------------------------------

/// What choosing a row does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    /// Acts and closes the menu.
    Action,
    /// Acts and leaves the menu open.
    Stay,
    Submenu,
    /// Nothing: a disabled item.
    Off,
}

/// Where a row lies, relative to the list.
#[derive(Clone, Copy, Debug)]
struct Entry {
    id: Id,
    y: f32,
    h: f32,
    kind: Kind,
    danger: bool,
}

/// One open sheet.
struct Level {
    sheet: Id,
    /// The item of the level above that this one belongs to.
    opener: Option<Id>,
    /// Rows of the last frame, top to bottom.
    entries: Vec<Entry>,
    /// The highlighted one.
    active: Option<Id>,
    /// Highlight the first item as soon as the items are known.
    first: bool,
}

impl Level {
    fn new(sheet: Id, opener: Option<Id>, first: bool) -> Self {
        Level { sheet, opener, entries: Vec::new(), active: None, first }
    }
    fn active_entry(&self) -> Option<Entry> {
        let a = self.active?;
        self.entries.iter().find(|e| e.id == a).copied()
    }
}

/// Typed letters looking for an item.
struct Search {
    level: usize,
    text: String,
    /// Go on behind the current item, to walk through items with the same letter.
    onwards: bool,
    passed: bool,
    first: Option<Id>,
    next: Option<Id>,
}

impl Search {
    fn offer(&mut self, id: Id, label: &str, active: Option<Id>) {
        let current = active == Some(id);
        if (!current || !self.onwards) && starts_with(label, &self.text) {
            self.first.get_or_insert(id);
            if self.passed || current || active.is_none() {
                self.next.get_or_insert(id);
            }
        }
        self.passed |= current;
    }
}

/// The press that opened a menu, until it is released.
#[derive(Clone, Copy)]
struct Press {
    id: Id,
    at: Vec2,
    time: f64,
    /// By the right button, for context menus.
    right: bool,
}

/// How a menu came to open.
pub(crate) enum Start {
    /// By pressing this widget.
    Press(Id),
    /// By a key, so the first item is highlighted right away.
    Key,
    /// At the pointer, with a right click on this widget.
    Pointer(Id),
}

/// Everything about one open menu with all its submenus.
#[derive(Default)]
pub(crate) struct Session {
    pub open: bool,
    /// The item that acts in this frame.
    pub fire: Option<Id>,
    /// Close once this frame's items were shown.
    pub closing: bool,
    /// The user pressed somewhere else. The owner decides what that means.
    pub outside: bool,
    /// Left or right was pressed and no submenu wanted it.
    turn: i32,
    /// Typed text is not for jumping to items but handed on here.
    pub filter: bool,
    pub typed: Vec<Event>,
    /// Escape is handed on as well: there is typed text to take back first.
    pub keep: bool,
    /// What the list is called, for screen readers; empty for a menu.
    pub name: Arc<str>,
    root: Option<Id>,
    levels: Vec<Level>,
    /// The sheet that draws the shared glass.
    owner: Option<Id>,
    /// The glass comes from the menu that was open before.
    morph: bool,
    /// Where a context menu was opened.
    at: Vec2,
    chosen: Option<(Id, f64)>,

    pointer: Option<Vec2>,
    /// Trails behind the pointer, which tells where it is going.
    trail: Vec2,
    moved_at: f64,
    /// Until then the pointer is believed to be on its way to the submenu.
    grace: f64,
    look_again: bool,
    /// The keyboard moved the highlight, the pointer waits until it moves.
    by_key: bool,
    /// When the pointer came to the highlighted item.
    since: f64,
    press: Option<Press>,
    holding: bool,

    focus_back: Option<Id>,
    window_focused: bool,
    query: String,
    typed_at: f64,
    search: Option<Search>,
}

impl Session {
    /// Take the session of a menu out of the store; put it back with [`Session::store`].
    pub fn load(ui: &mut Ui, root: Id) -> Session {
        let s = ui.with_state(root, |s: &mut Session| std::mem::take(s));
        // One whose button or row went away while it was open is over.
        let there = s.levels.first().is_some_and(|l| ui.rect_of(l.sheet).is_some());
        if s.open && !there { Session::default() } else { s }
    }
    pub fn store(self, ui: &mut Ui, root: Id) {
        ui.set_state(root, self);
    }

    pub fn begin(&mut self, ui: &mut Ui, root: Id, sheet: Id, start: Start) {
        let (now, at) = (ui.time(), ui.pointer());
        let press = match start {
            Start::Press(id) if ui.is_pointer_down() => Some(Press { id, at: at.unwrap_or_default(), time: now, right: false }),
            Start::Pointer(id) if ui.is_secondary_down() => Some(Press { id, at: at.unwrap_or_default(), time: now, right: true }),
            _ => None,
        };
        let by_key = matches!(start, Start::Key);
        *self = Session {
            open: true,
            root: Some(root),
            levels: vec![Level::new(sheet, None, by_key)],
            owner: Some(sheet),
            at: at.unwrap_or_default(),
            pointer: at,
            trail: at.unwrap_or_default(),
            by_key,
            holding: press.is_some(),
            press,
            focus_back: ui.focused(),
            window_focused: ui.window_state().focused,
            ..Default::default()
        };
        ui.focus(sheet);
        ui.request_repaint();
    }
    fn shield(&self) -> Id {
        self.root.unwrap_or(Id::ROOT).with("shield")
    }
    /// Highlight a row of the first sheet, wherever the pointer is.
    pub fn highlight(&mut self, id: Id) {
        if let Some(l) = self.levels.first_mut() {
            (l.active, l.first) = (Some(id), false);
            self.by_key = true;
        }
    }

    /// The rows are about to change: go to the new first one.
    pub fn restart(&mut self) {
        if let Some(l) = self.levels.first_mut() {
            (l.active, l.first) = (None, true);
            self.by_key = true;
        }
    }

    /// Close at once and give the keyboard back.
    pub fn shut(&mut self, ui: &mut Ui) {
        if ui.focused().is_none_or(|f| self.levels.iter().any(|l| l.sheet == f)) {
            match self.focus_back {
                Some(id) => ui.focus(id),
                None => ui.clear_focus(),
            }
        }
        (self.open, self.closing, self.holding, self.morph) = (false, false, false, false);
        self.levels.clear();
        self.query.clear();
        self.typed.clear();
        (self.chosen, self.press, self.search) = (None, None, None);
        // Nothing may act a second time while the sheet fades out.
        self.fire = None;
        ui.request_repaint();
    }

    /// Follow the user through all open sheets. Call this before showing them.
    pub fn track(&mut self, ui: &mut Ui) {
        (self.fire, self.outside, self.turn) = (None, false, 0);
        self.typed.clear();
        let now = ui.time();
        let keys = self.take_keys(ui);
        let back = ui.interact(self.shield(), Sense::TAP);
        let sheets: Vec<Response> = self.levels.iter().map(|l| ui.interact(l.sheet, Sense::TAP | Sense::FOCUS)).collect();
        // Like every native menu, leave when another window comes to the front.
        let focused = ui.window_state().focused;
        if sheets.is_empty() || (self.window_focused && !focused) || !ui.is_enabled() {
            return self.shut(ui);
        }
        self.window_focused = focused;

        if let Some((id, since)) = self.chosen {
            if now - since >= BLINK {
                self.chosen = None;
                self.fire = Some(id);
                self.closing = true;
            }
            return ui.request_repaint();
        }

        let p = ui.pointer();
        let moved = p != self.pointer;
        let wheel = sheets.iter().any(|s| ui.wheel(s.id) != Vec2::ZERO);
        let held = self.press.is_some_and(|q| if q.right { ui.is_secondary_down() } else { ui.interact(q.id, Sense::NONE).pressed && ui.is_pointer_down() });
        let holding = held || sheets.iter().any(|s| s.pressed);
        let released = (self.holding && !holding) || sheets.iter().any(|s| s.clicked);
        // A slider inside the menu is being dragged, for example.
        let busy = ui.is_pointer_down() && !holding && !back.pressed;
        self.holding = holding;
        if moved || wheel {
            self.by_key = false;
        }
        let over = p.and_then(|p| self.hit(ui, p));
        if !busy && !self.by_key && (moved || wheel || released || self.look_again) {
            self.hover(ui, p, over, moved);
        }
        if moved {
            let p = p.unwrap_or(self.trail);
            // After a pause the direction starts from where the pointer rested.
            let from = if now - self.moved_at > 0.1 { self.pointer.unwrap_or(p) } else { self.trail };
            self.trail = from.lerp(p, 0.4);
            self.moved_at = now;
        }
        self.pointer = p;
        if holding && let (Some(p), Some((l, _))) = (p, over) {
            self.scroll_at_edge(ui, l, p);
        }

        let last = self.levels.len() - 1;
        if !self.by_key
            && let Some(e) = self.levels[last].active_entry()
            && e.kind == Kind::Submenu
        {
            let wait = SUBMENU_DELAY - (now - self.since);
            if wait <= 0.0 {
                self.open_submenu(last, e.id, false);
            } else {
                ui.request_repaint_after(wait as f32);
            }
        }

        if back.press_started || back.secondary_clicked {
            self.outside = true;
            if back.secondary_clicked {
                ui.set_state(Id::new(REOPEN), Reopen { since: Some(now), at: ui.pointer().unwrap_or_default(), best: None });
                ui.request_repaint();
            }
        } else if released {
            let press = self.press.take();
            // A quick press only opens the menu, even if it already lies under the pointer.
            // A context menu opens right at the pointer, so there one of both is enough.
            let tap = press.is_some_and(|q| {
                let (quick, near) = (now - q.time < 0.3, p.is_none_or(|p| p.distance(q.at) < 6.0));
                if q.right { quick || near } else { quick && near }
            });
            match over {
                _ if tap => {}
                Some((l, Some(e))) => self.choose(ui, l, e),
                Some(_) => {}
                None => {
                    // Dragged off the menu and let go.
                    self.outside |= press.is_some_and(|q| !p.zip(ui.rect_of(q.id)).is_some_and(|(p, r)| r.expand(4.0).contains(p)));
                }
            }
        }

        for (e, m) in keys {
            if !self.open || self.chosen.is_some() || self.fire.is_some() {
                break;
            }
            match e {
                Event::Key { key: Key::Backspace, .. } if self.filter => self.typed.push(e),
                Event::Key { key: Key::Space, .. } if self.filter => {}
                Event::Key { key: Key::Escape, .. } if self.keep => self.typed.push(e),
                Event::Key { key: Key::Char('v'), .. } if self.filter && m.command() => self.typed.extend(ui.clipboard_text().map(Event::Text)),
                Event::Key { key, .. } if m == Modifiers::NONE => self.key(ui, key),
                Event::Text(_) | Event::ImeCommit(_) | Event::ImePreedit { .. } if self.filter => self.typed.push(e),
                Event::Text(t) if !m.ctrl && !m.alt && !m.logo => self.jump(now, &t),
                _ => {}
            }
        }
    }

    /// The keyboard belongs to the menu while it is open, unless a widget inside it
    /// has the focus.
    fn take_keys(&mut self, ui: &mut Ui) -> Vec<(Event, Modifiers)> {
        let ours = ui.focused().is_none_or(|f| Some(f) == self.focus_back || self.levels.iter().any(|l| l.sheet == f));
        let mut keys = Vec::new();
        if ours {
            ui.consume_events(|e, m| {
                let tab = matches!(e, Event::Key { key: Key::Tab, .. });
                if !tab {
                    keys.push((e.clone(), m));
                }
                !tab
            });
        } else if let (Some(top), Some(root)) = (self.levels.last(), self.levels.first())
            && ui.dismissed(top.sheet, Some(root.sheet))
        {
            keys.push((Event::Key { key: Key::Escape, pressed: true, repeat: false }, Modifiers::NONE));
        }
        keys
    }

    /// The topmost sheet at a point, and the row there.
    fn hit(&self, ui: &Ui, p: Vec2) -> Option<(usize, Option<Entry>)> {
        let l = self.levels.iter().rposition(|l| ui.rect_of(l.sheet).is_some_and(|r| r.contains(p)))?;
        let entries = &self.levels[l].entries;
        let y = p.y - ui.rect_of(self.levels[l].sheet.with("list"))?.y;
        let i = entries.partition_point(|e| e.y + e.h <= y);
        Some((l, entries.get(i).filter(|e| e.y <= y).copied()))
    }

    fn hover(&mut self, ui: &mut Ui, p: Option<Vec2>, over: Option<(usize, Option<Entry>)>, moved: bool) {
        let now = ui.time();
        self.look_again = false;
        let (Some(p), Some((l, entry))) = (p, over) else {
            // Outside: only items whose submenu is open stay lit.
            if let Some(top) = self.levels.last_mut() {
                top.active = None;
            }
            return;
        };
        let hot = entry.filter(|e| e.kind != Kind::Off).map(|e| e.id);
        if let Some(sub) = self.levels.get_mut(l + 1) {
            if hot.is_none() || hot == sub.opener {
                // Back on the item it belongs to, or between items.
                sub.active = None;
                self.levels.truncate(l + 2);
                return;
            }
            if moved {
                let towards = ui.rect_of(sub.sheet).is_some_and(|r| heads_for(self.trail, p, r));
                self.grace = if towards { now + GRACE } else { now };
            }
            if now < self.grace {
                self.look_again = true;
                return ui.request_repaint_after((self.grace - now) as f32 + 0.001);
            }
            self.levels.truncate(l + 1);
        }
        if self.levels[l].active != hot {
            self.levels[l].active = hot;
            self.since = now;
        }
    }

    /// Scroll a long menu while an item is being dragged to its edge.
    fn scroll_at_edge(&mut self, ui: &mut Ui, l: usize, p: Vec2) {
        let area = self.levels[l].sheet.with("scroll");
        let Some(v) = ui.rect_of(area) else { return };
        let k = ui.theme().scale;
        let dir = if p.y < v.y + 18.0 * k { -1.0 } else if p.y > v.bottom() - 18.0 * k { 1.0 } else { return };
        let (at, max) = (ui.scroll_offset(area).y, ui.content_size_of(area).y - v.h);
        let to = (at + dir * 70.0 * k).clamp(0.0, max.max(0.0));
        if (to - at).abs() > 1.0 {
            ui.scroll_to(area, vec2(0.0, to));
            self.look_again = true;
        }
    }

    fn open_submenu(&mut self, l: usize, opener: Id, first: bool) {
        let sheet = opener.with("submenu");
        self.levels[l].active = Some(opener);
        self.by_key |= first;
        if let Some(sub) = self.levels.get_mut(l + 1).filter(|s| s.sheet == sheet) {
            if first && sub.active.is_none() {
                sub.active = sub.entries.iter().find(|e| e.kind != Kind::Off).map(|e| e.id);
            }
            return;
        }
        self.levels.truncate(l + 1);
        self.levels.push(Level::new(sheet, Some(opener), first));
    }

    fn choose(&mut self, ui: &mut Ui, l: usize, e: Entry) {
        match e.kind {
            Kind::Off => {}
            Kind::Submenu => self.open_submenu(l, e.id, self.by_key),
            Kind::Stay => self.fire = Some(e.id),
            Kind::Action => {
                self.levels.truncate(l + 1);
                self.levels[l].active = Some(e.id);
                if ui.reduced_motion() {
                    self.fire = Some(e.id);
                    self.closing = true;
                } else {
                    self.chosen = Some((e.id, ui.time()));
                    ui.request_repaint();
                }
            }
        }
    }

    fn key(&mut self, ui: &mut Ui, key: Key) {
        let l = self.levels.iter().rposition(|l| l.active.is_some()).unwrap_or(0);
        let active = self.levels[l].active_entry();
        match key {
            Key::Down | Key::Up | Key::Home | Key::End | Key::PageUp | Key::PageDown => self.walk(ui, l, key),
            Key::Enter | Key::Space => {
                if let Some(e) = active {
                    self.by_key = true;
                    self.choose(ui, l, e);
                }
            }
            Key::Right => match active {
                Some(e) if e.kind == Kind::Submenu => self.open_submenu(l, e.id, true),
                _ => self.turn = 1,
            },
            Key::Left if l > 0 || self.levels.len() > 1 => {
                self.levels.truncate(l.max(1));
                self.by_key = true;
            }
            Key::Left => self.turn = -1,
            Key::Escape if self.levels.len() > 1 => {
                self.levels.pop();
                self.by_key = true;
            }
            Key::Escape => self.shut(ui),
            _ => {}
        }
    }

    fn walk(&mut self, ui: &mut Ui, l: usize, key: Key) {
        let area = self.levels[l].sheet.with("scroll");
        let row = ROW * ui.theme().scale;
        let page = ui.rect_of(area).map_or(row, |r| (r.h * 0.8).max(row));
        let level = &mut self.levels[l];
        let es = &level.entries;
        let at = level.active.and_then(|a| es.iter().position(|e| e.id == a));
        let on = |i: &usize| es[*i].kind != Kind::Off;
        let y = at.map_or(0.0, |i| es[i].y);
        let next = match key {
            // Around the end and back to the start.
            Key::Down => (at.map_or(0, |i| i + 1)..es.len()).chain(0..at.unwrap_or(0)).find(on),
            Key::Up => (0..at.unwrap_or(0)).rev().chain((at.map_or(0, |i| i + 1)..es.len()).rev()).find(on),
            Key::Home => (0..es.len()).find(on),
            Key::End => (0..es.len()).rev().find(on),
            Key::PageDown => (at.unwrap_or(0)..es.len()).take_while(|i| es[*i].y <= y + page).filter(on).last(),
            _ => (0..=at.unwrap_or(0)).rev().take_while(|i| es.get(*i).is_some_and(|e| e.y >= y - page)).filter(on).last(),
        };
        self.by_key = true;
        if let Some(e) = next.map(|i| es[i]) {
            level.active = Some(e.id);
            self.levels.truncate(l + 1);
            reveal(ui, area, e);
        }
    }

    /// Letters typed in quick succession spell the start of a label.
    fn jump(&mut self, now: f64, text: &str) {
        if now - self.typed_at > 0.9 {
            self.query.clear();
        }
        let text = text.trim_start_matches(|c: char| self.query.is_empty() && c.is_whitespace());
        if text.is_empty() {
            return;
        }
        self.typed_at = now;
        self.query.push_str(&text.to_lowercase());
        let mut letters = self.query.chars();
        let first = letters.next();
        let same = letters.all(|c| Some(c) == first);
        self.search = Some(Search {
            level: self.levels.iter().rposition(|l| l.active.is_some()).unwrap_or(0),
            text: if same { first.into_iter().collect() } else { self.query.clone() },
            onwards: same,
            passed: false,
            first: None,
            next: None,
        });
    }

    /// Items are known now: settle what had to wait for them.
    fn arrived(&mut self, ui: &mut Ui, level: usize, entries: Vec<Entry>) {
        let search = self.search.take_if(|s| s.level == level);
        let Some(l) = self.levels.get_mut(level) else { return };
        l.entries = entries;
        if std::mem::take(&mut l.first) {
            l.active = l.entries.iter().find(|e| e.kind != Kind::Off).map(|e| e.id);
            ui.request_repaint();
        }
        if let Some(id) = search.and_then(|s| s.next.or(s.first)) {
            l.active = Some(id);
            if let Some(e) = l.active_entry() {
                reveal(ui, l.sheet.with("scroll"), e);
            }
            self.levels.truncate(level + 1);
            self.by_key = true;
        } else if l.active.is_some() && l.active_entry().is_none() {
            // The item is gone; whatever took its place is under the pointer now.
            l.active = None;
            self.look_again = true;
            ui.request_repaint();
        }
    }
}

/// Scroll a row into view, with a little room around it.
fn reveal(ui: &mut Ui, area: Id, e: Entry) {
    let Some(view) = ui.rect_of(area) else { return };
    if ui.content_size_of(area).y <= view.h + 0.5 {
        return;
    }
    let k = ui.theme().scale;
    let (y, room) = (PAD * k + e.y, (PAD + 14.0) * k);
    let (top, bottom) = (y - room, y + e.h + room);
    let at = ui.scroll_offset(area).y;
    let to = if top < at { top } else if bottom > at + view.h { bottom - view.h } else { at };
    ui.scroll_to(area, vec2(0.0, to));
}

/// Whether going from `from` to `to` leads to the near side of `target`.
fn heads_for(from: Vec2, to: Vec2, target: Rect) -> bool {
    let x = if from.x <= target.center().x { target.x } else { target.right() };
    let (a, b) = (vec2(x, target.y - 12.0), vec2(x, target.bottom() + 12.0));
    let side = |p: Vec2, q: Vec2| (q.x - p.x) * (to.y - p.y) - (q.y - p.y) * (to.x - p.x);
    let (s1, s2, s3) = (side(from, a), side(a, b), side(b, from));
    from != to && ((s1 >= 0.0 && s2 >= 0.0 && s3 >= 0.0) || (s1 <= 0.0 && s2 <= 0.0 && s3 <= 0.0))
}

/// Whether a label starts with (lowercase) text, or has it as its access key: `文件(F)`.
pub(crate) fn starts_with(label: &str, text: &str) -> bool {
    let mut l = label.trim_start().chars().flat_map(char::to_lowercase);
    if text.chars().all(|c| l.next() == Some(c)) {
        return true;
    }
    let mut t = text.chars();
    matches!((access_key(label), t.next(), t.next()), (Some(k), Some(c), None) if k == c)
}

/// The letter in brackets at the end of a label, as Windows writes access keys in
/// languages with other scripts.
fn access_key(label: &str) -> Option<char> {
    let mut end = label.trim_end().trim_end_matches(['…', '.']).chars().rev();
    let (close, key, open) = (end.next()?, end.next()?, end.next()?);
    (matches!(close, ')' | '）') && matches!(open, '(' | '（')).then(|| key.to_ascii_lowercase())
}

// --- Sheets ------------------------------------------------------------------

/// Where and how a sheet appears.
pub(crate) struct SheetSpec<'a> {
    pub id: Id,
    /// Owner of the springs that shape the glass. Sheets that share it flow into
    /// each other.
    pub glass: Id,
    pub place: Placement,
    /// What the glass grows out of.
    pub seed: Rect,
    pub style: Style,
    /// How far the list is scrolled when it opens.
    pub scroll: f32,
    /// Go back into the seed when it closes, instead of fading in place.
    pub fold: bool,
    /// Something above the list that does not scroll.
    #[allow(clippy::type_complexity)]
    pub head: Option<Box<dyn FnOnce(&mut Ui, f32) + 'a>>,
}

/// Size limits of a menu in a theme of scale `k`.
fn menu_style(min_width: f32, k: f32) -> Style {
    Style::column().min_width(min_width).max_width(min_width.max(WIDE * k))
}

/// What a sheet remembers between frames.
#[derive(Clone, Copy, Default)]
struct Memo {
    frames: u32,
    opened: f64,
    /// Scale of the theme that the widths belong to.
    scale: f32,
    /// Height at which it began to unfold.
    origin: f32,
    columns: Columns,
    min_width: f32,
    /// Target of the highlight.
    y: f32,
    h: f32,
    danger: bool,
    /// Highlight as drawn last.
    top: f32,
    alpha: f32,
}

impl Memo {
    /// Go on in a theme of another scale. What was measured goes along until it is measured
    /// again, or labels would lie on their icons for that long.
    fn rescale(&mut self, ui: &mut Ui, id: Id, k: f32) {
        let by = Some(k / self.scale).filter(|by| by.is_finite()).unwrap_or(0.0);
        self.scale = k;
        for v in [&mut self.columns.mark, &mut self.columns.icon, &mut self.min_width, &mut self.y, &mut self.h] {
            *v *= by;
        }
        let key = id.with("highlight");
        ui.set_animation(key.with("top"), self.y);
        ui.set_animation(key.with("bottom"), self.y + self.h);
    }
}

/// Columns that some row of the sheet uses, so all rows line up.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Columns {
    pub mark: f32,
    pub icon: f32,
    /// Some row has both, otherwise they share one column.
    pub both: bool,
}

impl Columns {
    pub fn width(&self) -> f32 {
        if self.both { self.mark + self.icon } else { self.mark.max(self.icon) }
    }
    fn union(self, o: Columns) -> Columns {
        Columns { mark: self.mark.max(o.mark), icon: self.icon.max(o.icon), both: self.both || o.both }
    }
}

/// The one highlight of a sheet, relative to the list.
#[derive(Clone, Copy, Default)]
struct Highlight {
    top: f32,
    bottom: f32,
    /// Narrower while it is stretched, like a drop.
    squeeze: f32,
    alpha: f32,
    /// 1 in the accent colour, 0 quiet because a submenu has the lead.
    strength: f32,
    color: Color,
    on_color: Color,
}

impl Highlight {
    /// How much of a row it covers.
    fn covers(&self, y: f32, h: f32) -> f32 {
        ((self.bottom.min(y + h) - self.top.max(y)) / h.max(1.0)).clamp(0.0, 1.0)
    }
    fn paint(&self, p: &mut Painter, list: Rect, look: &Look, radius: f32, quiet: Color) {
        let pad = PAD * look.k;
        let r = rect(list.x + self.squeeze, list.y + self.top, list.w - self.squeeze * 2.0, (self.bottom - self.top).max(2.0));
        // It never sticks out of the glass, which may still be on its way.
        let r = r.intersect(&look.glass.expand2(0.5 - pad, 0.5 - pad));
        if self.alpha < 0.004 || r.w < 2.0 || r.h < 2.0 {
            return;
        }
        p.rect(r, radius, quiet.fade(self.alpha * (1.0 - self.strength)));
        let k = self.alpha * self.strength;
        let c = self.color;
        p.shadow(r, radius, Shadow::new(c.with_alpha(0.32 * k), 12.0 * look.k, 3.0 * look.k));
        p.rect(r, radius, Fill::vertical(c.lighten(0.12).with_alpha(0.95 * k), c.with_alpha(0.95 * k)));
        p.stroke(r, radius, 1.0, Fill::vertical(Color::white(0.38 * k), Color::white(0.06 * k)));
    }
}

/// How the rows of a sheet look in this frame.
#[derive(Clone, Copy)]
struct Look {
    /// Scale of the theme where the menu was opened.
    k: f32,
    /// The glass as it is drawn now, which is not where layout put it while it moves.
    glass: Rect,
    origin: f32,
    age: f32,
    /// Opacity of everything on the glass.
    fade: f32,
    highlight: Highlight,
}

impl Look {
    /// Opacity and shift of something that appears with the sheet: it waits for the
    /// glass to reach it, then for its turn.
    fn reveal(&self, r: Rect) -> (f32, f32) {
        let far = r.center().y - self.origin;
        let late = (far.abs() / (ROW * self.k) * 0.013).min(0.15);
        let k = Easing::OutCubic.apply((self.age - 0.03 - late) / 0.2);
        let h = r.h.max(1.0);
        let inside = ((self.glass.bottom() - r.y) / h).min((r.bottom() - self.glass.y) / h).clamp(0.0, 1.0);
        // Also wait until the glass is about as wide as the row.
        let wide = ((self.glass.w / r.w.max(1.0) - 0.8) / 0.2).clamp(0.0, 1.0);
        (k * inside * inside * wide * self.fade, (1.0 - k) * -7.0 * self.k * far.signum())
    }
}

/// Theme colours for rows.
#[derive(Clone, Copy)]
struct Ink {
    text: Color,
    second: Color,
    accent: Color,
    on_accent: Color,
    danger: Color,
    line: Color,
    outline: Color,
}

impl Ink {
    fn new(t: &Theme) -> Self {
        Ink {
            text: t.text,
            second: t.text_secondary,
            accent: t.accent,
            on_accent: t.on_accent,
            danger: t.ink(t.danger),
            line: t.separator,
            outline: t.text_tertiary,
        }
    }
}

/// Show one sheet of a menu while it is open and while it fades out.
pub(crate) fn sheet<R>(ui: &mut Ui, s: &mut Session, level: usize, spec: SheetSpec, f: impl FnOnce(&mut MenuUi) -> R) -> Option<R> {
    let id = spec.id;
    let open = s.open && s.levels.get(level).is_some_and(|l| l.sheet == id);
    let live = ui.rect_of(id);
    if !open && live.is_none() {
        return None;
    }
    // Another menu of the same bar took over the glass.
    let ghost = spec.glass != id && s.owner != Some(id);
    let fade = Spring::new(0.22, 1.0);
    let mut v = ui.presence(id, open, fade)?.min(1.0);
    if spec.glass != id && !ghost {
        // Glass that came from another menu is there already.
        v = ui.presence(spec.glass, open, fade)?.min(1.0);
    }
    let (now, t) = (ui.time(), ui.theme());
    let mut memo: Memo = ui.state(id);
    if live.is_none() {
        memo = Memo { opened: now, scale: memo.scale, columns: memo.columns, min_width: memo.min_width, ..Default::default() };
    }
    let k = t.scale;
    if memo.scale.to_bits() != k.to_bits() {
        memo.rescale(ui, id, k);
    }
    memo.frames = memo.frames.saturating_add(1);
    if memo.frames <= 2 {
        memo.origin = spec.seed.center().y;
    }

    let fold = spec.fold && !open;
    let goal = if fold { Some(spec.seed) } else { live };
    let glass = if ghost { None } else { Some(flow(ui, spec.glass, goal, (memo.frames <= 2 && !s.morph).then_some(spec.seed))) };
    let age = if ui.reduced_motion() { 10.0 } else { (now - memo.opened) as f32 };
    if open && age < UNFOLD {
        ui.request_repaint();
    }
    let rows = live.unwrap_or(spec.seed);
    // In a menu bar the rows travel with the glass, those of the menu before as well.
    let shift = if spec.glass == id {
        0.0
    } else {
        let (g, _): (Rect, Rect) = ui.state(spec.glass);
        if live.is_some() && g.w > 0.0 { g.x - rows.x } else { 0.0 }
    };
    let mut look = Look {
        k,
        glass: glass.unwrap_or(rows).translate(vec2(-shift, 0.0)),
        origin: memo.origin.clamp(rows.y, rows.bottom().max(rows.y)),
        age,
        fade: if fold || ghost { v.powi(4) } else { 1.0 },
        highlight: highlight(ui, s, level, id, open, &mut memo, &t),
    };
    look.highlight.alpha *= look.fade;

    let (radius, material) = (t.radius_lg, t.glass_overlay);
    let mut n = Node::new(id, spec.style)
        .overlay(spec.place)
        .priority(if ghost { PRIORITY - 1 } else { PRIORITY })
        .opacity(if open { v * 1.7 } else { v })
        .offset(vec2(shift, 0.0))
        .inert(!open);
    if glass.is_some() {
        let g = look.glass;
        n = n.paint(move |p, _| p.glass(g, radius, &material, GlassState { amount: v, touch: None }));
    }
    if open {
        ui.interact(id, Sense::TAP | Sense::FOCUS);
        if level == 0 {
            let about = Semantics::new(if s.name.is_empty() { Role::Menu } else { Role::List }, &*s.name);
            // The first sheet keeps the focus, also while a submenu is being used.
            ui.describe(id, about.active(s.levels.iter().rev().find_map(|l| l.active)));
        }
        n = n.dismissable().modal();
    } else if !fold {
        let y = (memo.origin - rows.y) / rows.h.max(1.0);
        n = n.scale(0.97 + 0.03 * v).origin(0.5, y.clamp(0.0, 1.0));
    }

    let area = id.with("scroll");
    if memo.frames == 1 {
        // It would glide from where it was left the last time.
        ui.set_animation(area.with("y"), spec.scroll);
        ui.scroll_to(area, vec2(0.0, spec.scroll));
    }
    let top = if memo.frames == 1 { spec.scroll } else { ui.scroll_offset(area).y } - PAD * k;
    let view = (top, top + ui.rect_of(area).map_or(ui.window_size().y, |r| r.h));
    let quiet = t.fill_hover;
    let hl = look.highlight;

    let (out, entries, columns, width) = ui.add(n, |ui| {
        ui.with_scope(id, |ui| {
            if let Some(head) = spec.head {
                head(ui, look.reveal(rect(rows.x, rows.y, rows.w, ROW * k)).0);
            }
            ScrollArea::vertical().id(area).no_focus().radius(radius).content(|s| s.padding(PAD * k).gap(0.0)).show(ui, |ui| {
                let list = Node::new(id.with("list"), Style::column().min_width(memo.min_width).shrink(0.0))
                    .paint(move |p, r| hl.paint(p, r, &look, radius - PAD * k, quiet));
                ui.add(list, |ui| {
                    let blank = Response { hovered: false, pressed: false, clicked: false, focused: false, ..ui.interact(id, Sense::NONE) };
                    let mut m = MenuUi {
                        s: &mut *s,
                        level,
                        sheet: id,
                        open,
                        look,
                        ink: Ink::new(&t),
                        theme: t.clone(),
                        columns: memo.columns,
                        seen: Columns::default(),
                        entries: Vec::new(),
                        y: 0.0,
                        line: false,
                        skipped: 0.0,
                        view,
                        longest: None,
                        blank,
                        ui,
                    };
                    let out = f(&mut m);
                    let width = m.finish();
                    (out, m.entries, m.seen, width)
                })
            })
        })
    });
    if open {
        if columns != memo.columns || width > memo.min_width {
            ui.request_repaint();
        }
        memo.columns = columns;
        memo.min_width = width.max(memo.min_width);
        s.arrived(ui, level, entries);
    }
    ui.set_state(id, memo);
    Some(out)
}

/// The glass of a sheet on its way to where layout wants it. Every edge has a spring of
/// its own: those that move outwards lead, the others trail behind.
fn flow(ui: &mut Ui, key: Id, target: Option<Rect>, seed: Option<Rect>) -> Rect {
    let edges = ["left", "top", "right", "bottom"].map(|e| key.with(e));
    if let Some(r) = seed {
        for (e, v) in edges.iter().zip([r.x, r.y, r.right(), r.bottom()]) {
            ui.set_animation(*e, v);
        }
    }
    let (last, mut goal): (Rect, Rect) = ui.state(key);
    let last = seed.unwrap_or(last);
    goal = target.or(seed).unwrap_or(goal);
    let (lead, trail) = (Spring::new(0.29, 0.74), Spring::new(0.36, 0.84));
    let mut go = |i: usize, v: f32, outwards: bool| ui.animate(edges[i], v, if outwards { lead } else { trail });
    let min = vec2(go(0, goal.x, goal.x < last.x), go(1, goal.y, goal.y < last.y));
    let max = vec2(go(2, goal.right(), goal.right() > last.right()), go(3, goal.bottom(), goal.bottom() > last.bottom()));
    let r = Rect::from_min_max(min, max.max(min + Vec2::splat(4.0)));
    ui.set_state(key, (r, goal));
    r
}

fn highlight(ui: &mut Ui, s: &Session, level: usize, id: Id, open: bool, m: &mut Memo, t: &Theme) -> Highlight {
    let key = id.with("highlight");
    let (top, bottom) = (key.with("top"), key.with("bottom"));
    if m.frames == 1 {
        // Left over from the last time it was open.
        ui.set_animation(key.with("alpha"), 0.0);
        ui.set_animation(key.with("lead"), 1.0);
    }
    let target = if open { s.levels[level].active_entry() } else { None };
    if let Some(e) = target {
        if m.alpha < 0.03 {
            // It appears in place instead of coming from where it was last.
            ui.set_animation(top, e.y);
            ui.set_animation(bottom, e.y + e.h);
            m.top = e.y;
        }
        (m.y, m.h, m.danger) = (e.y, e.h, e.danger);
    }
    let (lead, trail) = (Spring::new(0.14, 0.8), Spring::new(0.23, 0.8));
    let down = m.y > m.top;
    let a = ui.animate(top, m.y, if down { trail } else { lead });
    let b = ui.animate(bottom, m.y + m.h, if down { lead } else { trail });
    m.top = a;
    // While the sheet fades out the chosen item stays lit.
    let fade = Spring::new(if target.is_some() { 0.13 } else { 0.26 }, 1.0);
    let on = if open { target.is_some() } else { m.alpha > 0.5 };
    m.alpha = ui.animate_bool(key.with("alpha"), on, fade).clamp(0.0, 1.0);
    let leading = !open || s.levels[level + 1..].iter().all(|l| l.active.is_none());
    let strength = ui.animate_bool(key.with("lead"), leading, Spring::new(0.2, 1.0)).clamp(0.0, 1.0);
    let danger = ui.animate_bool(key.with("danger"), m.danger, Spring::new(0.2, 1.0)).clamp(0.0, 1.0);
    let blink = s.chosen.map_or(0.0, |(_, since)| {
        let k = ((ui.time() - since) / (BLINK * 0.85)).clamp(0.0, 1.0) as f32;
        (k * std::f32::consts::PI).sin()
    });
    Highlight {
        top: a,
        bottom: b.max(a + 2.0),
        squeeze: ((b - a - m.h) * 0.05).clamp(0.0, 4.0),
        alpha: m.alpha * (1.0 - blink),
        strength,
        color: t.accent.lerp(t.danger, danger),
        on_color: t.on_accent.lerp(t.danger.on_color(), danger),
    }
}

/// Keeps the pointer away from everything below an open menu.
pub(crate) fn shield(ui: &mut Ui, s: &Session) {
    if s.open {
        let id = s.shield();
        ui.interact(id, Sense::TAP);
        ui.leaf(Node::new(id, Style::row()).overlay(Placement::Fill).priority(PRIORITY));
    }
}

// --- Rows --------------------------------------------------------------------

/// What stands in the first column of a row.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) enum Mark {
    #[default]
    None,
    /// A check mark, 0..=1.
    Check(f32),
    /// The dot of a radio item, 0..=1.
    Dot(f32),
    /// A check box: how far it is filled, and how much of the mark is a dash.
    Box(f32, f32),
}

/// What stands at the end of a row.
#[derive(Clone, Debug, Default)]
pub(crate) enum Tail {
    #[default]
    None,
    Text(TextSpec),
    Arrow,
}

pub(crate) struct Row {
    pub label: TextSpec,
    pub note: Option<TextSpec>,
    pub mark: Mark,
    pub icon: Option<Icon>,
    pub tail: Tail,
    pub danger: bool,
    pub enabled: bool,
}

impl Row {
    /// An empty row, to be filled in.
    pub fn new() -> Self {
        let label = TextSpec::new("", TextStyle::new(14.0, 400));
        Row { label, note: None, mark: Mark::None, icon: None, tail: Tail::None, danger: false, enabled: true }
    }
    /// In a theme of scale `k`.
    pub fn height(note: bool, k: f32) -> f32 {
        if note { TALL_ROW * k } else { ROW * k }
    }

    fn paint(&self, p: &mut Painter, r: Rect, y: f32, cols: Columns, look: &Look, ink: &Ink) {
        let (seen, dy) = look.reveal(r);
        let k = look.k;
        // What stands at the end waits until the glass is there.
        let end = ((look.glass.right() - PAD * k - r.right()) / (12.0 * k) + 1.0).clamp(0.0, 1.0);
        if seen < 0.004 || !p.is_visible(r) {
            return;
        }
        let hl = &look.highlight;
        let cover = hl.covers(y, r.h) * hl.alpha;
        let lit = cover * hl.strength;
        let t = Transform { scale: 1.0, translate: vec2(0.0, dy), opacity: seen * if self.enabled { 1.0 } else { 0.38 } };
        p.with_transform(t, |p| {
            let text = if self.danger { ink.danger } else { ink.text }.lerp(hl.on_color, lit);
            let second = ink.second.lerp(hl.on_color.fade(0.82), lit);
            let mut x = r.x + INSET * k;
            let cy = r.center().y;
            // Centre of the marks: that of the icons when they share a column.
            let mid = x + if !cols.both && cols.icon > 0.0 { 8.0 } else { 6.5 } * k;
            match self.mark {
                Mark::None => {}
                Mark::Check(v) => {
                    let b = Rect::from_center_size(vec2(mid, cy), Vec2::splat(15.0 * k));
                    stamp(p, icons::CHECK, b, ink.focus_or(text, lit), v);
                }
                Mark::Dot(v) => {
                    let v = v.max(0.0);
                    p.circle(vec2(mid, cy), 3.5 * k * v, ink.focus_or(text, lit).fade(v.min(1.0)));
                }
                Mark::Box(v, dash) => {
                    let v01 = v.clamp(0.0, 1.0);
                    let b = Rect::from_center_size(vec2(x + 8.0 * k, cy), Vec2::splat(16.0 * k));
                    p.stroke(b, 5.0 * k, 1.5, ink.outline.lerp(hl.on_color.fade(0.7), lit).fade(1.0 - v01));
                    p.rect(b.expand((v - 1.0) * 3.0 * k), 5.0 * k, ink.accent.lerp(hl.on_color, lit).fade(v01));
                    let mark = ink.on_accent.lerp(hl.color, lit);
                    stamp(p, icons::CHECK, b.expand(-1.5 * k), mark, v * (1.0 - dash));
                    stamp(p, icons::MINUS, b.expand(-1.5 * k), mark, v * dash);
                }
            }
            if cols.both {
                x += cols.mark;
            }
            if let Some(i) = self.icon {
                let c = if self.danger { text } else { second.lerp(text, 0.45) };
                p.icon(i, Rect::from_center_size(vec2(x + 8.0 * k, cy), Vec2::splat(17.0 * k)), c);
            }
            x = r.x + INSET * k + cols.width();
            let mut right = r.right() - INSET * k;
            match &self.tail {
                Tail::None => {}
                Tail::Text(t) => {
                    let l = p.layout_text(t, None);
                    p.text(&l, vec2(right - l.size.x, cy - l.size.y * 0.5), second.fade(end));
                    right -= l.size.x + 14.0 * k;
                }
                Tail::Arrow => {
                    p.icon(icons::CHEVRON_RIGHT, Rect::from_center_size(vec2(right - 5.0 * k, cy), Vec2::splat(15.0 * k)), second.fade(end));
                    right -= (14.0 + 8.0) * k;
                }
            }
            let room = (right - x).max(8.0);
            let l = p.layout_text(&self.label, Some(room + 0.5));
            let Some(note) = &self.note else {
                return p.text(&l, vec2(x, cy - l.size.y * 0.5), text);
            };
            let n = p.layout_text(note, Some(room + 0.5));
            let top = cy - (l.size.y + n.size.y + k) * 0.5;
            p.text(&l, vec2(x, top), text);
            p.text(&n, vec2(x, top + l.size.y + k), second);
        });
    }
}

impl Ink {
    /// Marks are tinted until the highlight reaches them.
    fn focus_or(&self, text: Color, lit: f32) -> Color {
        self.accent.lighten(if self.text.r > 0.5 { 0.3 } else { 0.0 }).lerp(text, lit)
    }
}

/// An icon that pops in.
fn stamp(p: &mut Painter, icon: Icon, r: Rect, c: Color, v: f32) {
    if v > 0.01 {
        p.with_scale(r.center(), 0.5 + 0.5 * v, |p| p.icon(icon, r, c.fade(v.min(1.0))));
    }
}

/// What you put into a menu. You get one in the closure of [`Menu`], [`ContextMenu`],
/// [`MenuButton`], [`SplitButton`] and [`MenuBar`].
///
/// ```no_run
/// # use synex_ui::prelude::*;
/// # #[derive(PartialEq)] enum Sort { Name, Date }
/// # fn demo(m: &mut MenuUi, grid: &mut bool, sort: &mut Sort) {
/// m.header("Edit");
/// if m.item("Copy").icon(icons::COPY).shortcut("Ctrl+C").clicked() {
///     m.ui().copy_text("copied");
/// }
/// if m.item("Delete").icon(icons::TRASH).danger().clicked() {
///     // ...
/// }
/// m.separator();
/// m.toggle("Show grid", grid);
/// m.radio("Sort by name", sort, Sort::Name);
/// m.radio("Sort by date", sort, Sort::Date);
/// m.submenu("Share", |m| {
///     m.item("Link").clicked();
/// });
/// # }
/// ```
pub struct MenuUi<'a> {
    ui: &'a mut Ui,
    s: &'a mut Session,
    level: usize,
    sheet: Id,
    open: bool,
    look: Look,
    ink: Ink,
    theme: Rc<Theme>,
    /// Columns of the last frame, and those needed in this one.
    columns: Columns,
    seen: Columns,
    entries: Vec<Entry>,
    y: f32,
    /// A separator waits for something to separate.
    line: bool,
    /// Height of rows that are too far away to be shown.
    skipped: f32,
    view: (f32, f32),
    /// The longest label that was skipped, so that scrolling does not change the width.
    longest: Option<(usize, Arc<str>)>,
    blank: Response,
}

impl<'a> MenuUi<'a> {
    /// A command. Shown when the returned [`MenuItem`] is dropped or asked for
    /// [`MenuItem::clicked`].
    pub fn item(&mut self, label: impl Into<Arc<str>>) -> MenuItem<'_, 'a> {
        MenuItem {
            menu: self,
            label: label.into(),
            note: None,
            icon: None,
            shortcut: None,
            mark: None,
            danger: false,
            enabled: true,
            stay: false,
            opens: false,
            act: None,
            shown: None,
        }
    }
    /// An item with a check mark that is switched on and off.
    pub fn toggle<'m>(&'m mut self, label: impl Into<Arc<str>>, on: &'m mut bool) -> MenuItem<'m, 'a> {
        let mut i = self.item(label);
        i.mark = Some((false, *on));
        i.act = Some(Box::new(move || *on = !*on));
        i
    }
    /// One of several items of which one is chosen. Choosing it stores `this`.
    pub fn radio<'m, T: PartialEq + 'm>(&'m mut self, label: impl Into<Arc<str>>, value: &'m mut T, this: T) -> MenuItem<'m, 'a> {
        let mut i = self.item(label);
        i.mark = Some((true, *value == this));
        i.act = Some(Box::new(move || *value = this));
        i
    }
    /// An item that opens another menu beside this one. Use
    /// [`MenuItem::submenu`] to give it an icon.
    pub fn submenu<R>(&mut self, label: impl Into<Arc<str>>, f: impl FnOnce(&mut MenuUi) -> R) -> Option<R> {
        self.item(label).submenu(f)
    }
    /// A thin line between groups. Lines at the start, at the end and next to each other
    /// are left out.
    pub fn separator(&mut self) {
        self.line = self.y > 0.0;
    }
    /// A small title above a group.
    pub fn header(&mut self, text: impl Into<Arc<str>>) {
        self.draw_line();
        let (y, k) = (self.y, self.look.k);
        let (h, inset) = (HEADER * k, INSET * k);
        if !self.place(h) {
            return;
        }
        let text = text.into();
        let id = self.ui.make_id("header");
        if self.open {
            self.ui.describe(id, Semantics::new(Role::Heading, &*text));
        }
        let spec = TextSpec::new(text, self.theme.caption.clone().weight(600)).ellipsis();
        let w = self.ui.layout_text(&spec, None).size.x + inset * 2.0;
        let (look, c) = (self.look, self.ink.second);
        let drop = if y > 0.0 { 3.0 } else { 1.0 } * k;
        self.ui.leaf(Node::new(id, Style::row().height(h).shrink(0.0)).content_size(vec2(w, h)).paint(move |p, r| {
            let (seen, dy) = look.reveal(r);
            let l = p.layout_text(&spec, Some(r.w - inset * 2.0 + 0.5));
            p.text(&l, vec2(r.x + inset, r.center().y - l.size.y * 0.5 + drop + dy), c.fade(seen));
        }));
    }
    /// Any other widgets, for example a slider. They keep the menu open.
    pub fn custom<R>(&mut self, f: impl FnOnce(&mut Ui) -> R) -> R {
        self.draw_line();
        self.skip();
        let id = self.ui.make_id("custom");
        let last = self.ui.rect_of(id).unwrap_or_default();
        self.y += last.h;
        let (seen, dy) = self.look.reveal(last);
        let k = self.look.k;
        let style = Style::column().padding((INSET * k, 6.0 * k)).gap(8.0 * k).shrink(0.0);
        self.ui.add(Node::new(id, style).opacity(seen).offset(vec2(0.0, dy)), |ui| ui.with_scope(id, f))
    }
    /// Close the menu, for buttons in [`MenuUi::custom`] content.
    pub fn close(&mut self) {
        self.s.closing |= self.open;
    }
    /// The interface, for everything but adding widgets, such as
    /// [`Ui::copy_text`] when an item is clicked.
    pub fn ui(&mut self) -> &mut Ui {
        self.ui
    }

    /// Reserve the place of a row. Returns whether it should be drawn.
    pub(crate) fn row(&mut self, id: Id, h: f32, kind: Kind, danger: bool, label: &str) -> bool {
        self.draw_line();
        self.entries.push(Entry { id, y: self.y, h, kind, danger });
        if let Some(q) = &mut self.s.search
            && q.level == self.level
            && self.open
            && kind != Kind::Off
        {
            q.offer(id, label, self.s.levels.get(self.level).and_then(|l| l.active));
        }
        self.place(h)
    }
    /// Draw a row that [`MenuUi::row`] just placed.
    pub(crate) fn draw(&mut self, id: Id, row: Row) {
        let k = self.look.k;
        self.seen.mark = self.seen.mark.max(match row.mark {
            Mark::None => 0.0,
            Mark::Check(_) | Mark::Dot(_) => MARK_COLUMN * k,
            Mark::Box(..) => BOX_COLUMN * k,
        });
        if row.icon.is_some() {
            self.seen.icon = ICON_COLUMN * k;
            self.seen.both |= row.mark != Mark::None;
        }
        let ui = &mut *self.ui;
        let mut w = ui.layout_text(&row.label, None).size.x;
        if let Some(n) = &row.note {
            w = w.max(ui.layout_text(n, None).size.x);
        }
        w += match &row.tail {
            Tail::None => 0.0,
            Tail::Text(t) => 30.0 * k + ui.layout_text(t, None).size.x,
            Tail::Arrow => 30.0 * k,
        };
        w += INSET * 2.0 * k + self.seen.union(self.columns).width() + 1.0;
        let h = Row::height(row.note.is_some(), k);
        let (y, cols, look, ink) = (self.y - h, self.columns, self.look, self.ink);
        let n = Node::new(id, Style::row().height(h).shrink(0.0)).content_size(vec2(w, h));
        ui.leaf(n.paint(move |p, r| row.paint(p, r, y, cols, &look, &ink)));
    }
    pub(crate) fn is_open(&self) -> bool {
        self.open
    }
    /// Scale of the theme where the menu was opened.
    pub(crate) fn scale(&self) -> f32 {
        self.look.k
    }
    pub(crate) fn fired(&self, id: Id) -> bool {
        self.s.fire == Some(id)
    }
    /// The space between groups as a row of its own.
    pub(crate) fn draw_line(&mut self) {
        let (h, inset) = (LINE * self.look.k, INSET * self.look.k);
        if !std::mem::take(&mut self.line) || !self.place(h) {
            return;
        }
        let id = self.ui.make_id("line");
        let (look, c) = (self.look, self.ink.line);
        self.ui.leaf(Node::new(id, Style::row().height(h).shrink(0.0)).paint(move |p, r| {
            let w = 1.0 / p.scale_factor();
            let l = rect(r.x + inset, r.center().y - w * 0.5, r.w - inset * 2.0, w.max(1.0));
            p.rect(l, 0.0, c.fade(look.reveal(r).0));
        }));
    }
    /// Move on by `h`. Returns whether something there can be seen.
    fn place(&mut self, h: f32) -> bool {
        let y = self.y;
        self.y += h;
        let near = y + h > self.view.0 - 160.0 && y < self.view.1 + 160.0;
        if near {
            self.skip();
        } else {
            self.skipped += h;
        }
        near
    }
    /// One empty box stands for all rows that were left out.
    fn skip(&mut self) {
        let h = std::mem::take(&mut self.skipped);
        if h > 0.0 {
            let id = self.ui.make_id("skipped");
            self.ui.leaf(Node::new(id, Style::row().height(h).shrink(0.0)));
        }
    }
    /// Returns the width that rows out of sight need.
    fn finish(&mut self) -> f32 {
        self.skip();
        if self.y <= 0.0 {
            // Nothing to show.
            self.close();
        }
        let Some((_, l)) = self.longest.take() else { return 0.0 };
        let spec = TextSpec::new(l, self.theme.body.clone());
        let w = self.ui.layout_text(&spec, None).size.x;
        let k = self.look.k;
        (w + INSET * 2.0 * k + self.seen.width()).min((WIDE - PAD * 2.0) * k)
    }

    fn show_submenu<R>(&mut self, opener: Id, f: impl FnOnce(&mut MenuUi) -> R) -> Option<R> {
        let id = opener.with("submenu");
        let live = self.ui.rect_of(id);
        let open = self.open && self.s.levels.get(self.level + 1).is_some_and(|l| l.sheet == id);
        if !open && live.is_none() {
            return None;
        }
        let parent = self.ui.rect_of(self.sheet).unwrap_or_default();
        let row = self.ui.rect_of(opener).unwrap_or(parent);
        let w = live.map_or(0.0, |r| r.w);
        let (left, right) = (parent.x - 8.0, self.ui.window_size().x - parent.right() - 8.0);
        let k = self.look.k;
        let (over, seed) = (OVERLAP * k, 16.0 * k);
        let to_right = w - over <= right || right >= left;
        let (x, edge) = if to_right { (parent.right() - over, parent.right() - seed) } else { (parent.x + over - w, parent.x) };
        let spec = SheetSpec {
            id,
            glass: id,
            place: Placement::At(vec2(x, row.y - PAD * k)),
            seed: rect(edge, row.y, seed, row.h),
            style: menu_style(150.0 * k, k),
            scroll: 0.0,
            fold: false,
            head: None,
        };
        sheet(self.ui, self.s, self.level + 1, spec, f)
    }
}

/// An item of a menu, built by [`MenuUi::item`], [`MenuUi::toggle`] and
/// [`MenuUi::radio`]. It adds itself to the menu when it goes out of scope.
pub struct MenuItem<'m, 'a> {
    menu: &'m mut MenuUi<'a>,
    label: Arc<str>,
    note: Option<Arc<str>>,
    icon: Option<Icon>,
    shortcut: Option<Arc<str>>,
    /// Whether it is a radio item, and whether it is on.
    mark: Option<(bool, bool)>,
    danger: bool,
    enabled: bool,
    stay: bool,
    opens: bool,
    act: Option<Box<dyn FnOnce() + 'm>>,
    shown: Option<Response>,
}

impl MenuItem<'_, '_> {
    /// A symbol in front of the label.
    pub fn icon(mut self, i: Icon) -> Self {
        self.icon = Some(i);
        self
    }
    /// The shortcut to show at the end. Handling the keys is up to you, because the
    /// menu is not there to hear them while it is closed.
    pub fn shortcut(mut self, keys: impl Into<Arc<str>>) -> Self {
        self.shortcut = Some(keys.into());
        self
    }
    /// A quieter second line.
    pub fn description(mut self, text: impl Into<Arc<str>>) -> Self {
        self.note = Some(text.into());
        self
    }
    /// A disabled item is shown faintly and cannot be chosen.
    pub fn enabled(mut self, on: bool) -> Self {
        self.enabled = on;
        self
    }
    /// An action that destroys something.
    pub fn danger(mut self) -> Self {
        self.danger = true;
        self
    }
    /// Leave the menu open when the item is chosen.
    pub fn keep_open(mut self) -> Self {
        self.stay = true;
        self
    }

    /// Show the item. `clicked` is set in the frame in which it is chosen.
    pub fn show(mut self) -> Response {
        self.finish()
    }
    /// Show the item and tell whether it was chosen.
    pub fn clicked(self) -> bool {
        self.show().clicked
    }
    /// Show the item and tell whether the value of a toggle or radio item changed.
    pub fn changed(self) -> bool {
        self.show().changed
    }
    /// Show the item with a menu that opens beside it. Returns `None` while that is closed.
    pub fn submenu<R>(mut self, f: impl FnOnce(&mut MenuUi) -> R) -> Option<R> {
        self.opens = true;
        let id = self.finish().id;
        self.menu.show_submenu(id, f)
    }

    fn finish(&mut self) -> Response {
        if let Some(r) = self.shown {
            return r;
        }
        let m = &mut *self.menu;
        let id = m.ui.make_id(("item", &*self.label));
        let kind = match () {
            _ if !self.enabled => Kind::Off,
            _ if self.opens => Kind::Submenu,
            _ if self.stay => Kind::Stay,
            _ => Kind::Action,
        };
        let visible = m.row(id, Row::height(self.note.is_some(), m.look.k), kind, self.danger, &self.label);
        let mut resp = if visible { m.ui.interact(id, Sense::HOVER) } else { Response { id, rect: Rect::ZERO, ..m.blank } };
        resp.enabled &= self.enabled;
        resp.clicked = self.enabled && m.fired(id);
        if resp.clicked && let Some(f) = self.act.take() {
            f();
            resp.changed = true;
        }
        self.shown = Some(resp);
        if !visible {
            let len = label_width(&self.label) + self.shortcut.as_deref().map_or(0, |s| label_width(s) + 4);
            if m.longest.as_ref().is_none_or(|l| l.0 < len) {
                let text = self.shortcut.as_ref().map_or_else(|| self.label.clone(), |s| format!("{}    {s}", self.label).into());
                m.longest = Some((len, text));
            }
            return resp;
        }
        if m.open {
            let mut s = Semantics::new(Role::MenuItem, &*self.label);
            s.enabled = self.enabled;
            s.value = self.shortcut.as_deref().map(String::from);
            s.toggled = self.mark.map(|k| k.1);
            s.expanded = self.opens.then(|| m.s.levels.get(m.level + 1).is_some_and(|l| l.opener == Some(id)));
            m.ui.describe(id, s);
        }
        let t = m.theme.clone();
        let mark = self.mark.map_or(Mark::None, |(radio, on)| {
            let v = m.ui.animate_bool(id.with("mark"), on, Spring::SNAPPY);
            if radio { Mark::Dot(v) } else { Mark::Check(v) }
        });
        let small = TextStyle { size: 12.5 * t.scale, ..t.body.clone() };
        let tail = match &self.shortcut {
            _ if self.opens => Tail::Arrow,
            Some(s) => Tail::Text(TextSpec::new(s.clone(), small)),
            None => Tail::None,
        };
        m.draw(id, Row {
            label: TextSpec::new(self.label.clone(), t.body.clone()).ellipsis(),
            note: self.note.take().map(|n| TextSpec::new(n, t.caption.clone()).ellipsis()),
            mark,
            icon: self.icon,
            tail,
            danger: self.danger,
            enabled: self.enabled,
        });
        resp
    }
}

impl Drop for MenuItem<'_, '_> {
    fn drop(&mut self) {
        if !std::thread::panicking() {
            self.finish();
        }
    }
}

/// Rough width of a label in Latin letters; Chinese characters count twice.
pub(crate) fn label_width(s: &str) -> usize {
    s.chars().map(|c| if c < '\u{1100}' { 1 } else { 2 }).sum()
}

// --- Menus -------------------------------------------------------------------

/// A menu that opens when a button is pressed.
///
/// Pressing, dragging onto an item and letting go works as well as clicking twice.
/// Every key does what it does in a native menu.
///
/// ```no_run
/// # use synex_ui::prelude::*;
/// # fn demo(ui: &mut Ui) {
/// let button = ui.icon_button(icons::MORE, "More");
/// Menu::new(&button).show(ui, |m| {
///     if m.item("Rename").icon(icons::EDIT).clicked() {
///         // ...
///     }
/// });
/// # }
/// ```
pub struct Menu {
    anchor: Response,
    side: Side,
    align: f32,
    min_width: Option<f32>,
    material: Option<std::rc::Rc<crate::material::Material>>,
}

impl Menu {
    /// A menu that belongs to `anchor`, usually a button. Pressing it opens the menu.
    pub fn new(anchor: &Response) -> Self {
        Menu { anchor: *anchor, side: Side::Bottom, align: 0.0, min_width: None, material: None }
    }
    /// Preferred side; the opposite one is used when there is no room.
    pub fn side(mut self, s: Side) -> Self {
        self.side = s;
        self
    }
    /// 0 lines up the starts, 0.5 the centres, 1 the ends.
    pub fn align_to(mut self, a: f32) -> Self {
        self.align = a;
        self
    }
    /// Menus are as wide as their items need, but at least this wide (0 to 600). They get no
    /// wider than 340 px, or than this if it is more; longer labels are cut off.
    pub fn min_width(mut self, w: f32) -> Self {
        self.min_width = Some(w.clamp(0.0, 600.0));
        self
    }
    /// Whether the menu of this widget is open.
    pub fn is_open(ui: &Ui, anchor: Id) -> bool {
        // The shield is there exactly as long as the menu takes input.
        ui.rect_of(anchor.with("menu").with("shield")).is_some()
    }
    /// Make it, and what is in it, of another material than the rest. See
    /// [`Styled::material`](crate::style::Styled::material).
    pub fn material(mut self, m: impl Into<crate::material::Material>) -> Self {
        self.material = Some(std::rc::Rc::new(m.into()));
        self
    }
    /// Returns what the closure returns, `None` while the menu is closed.
    pub fn show<R>(mut self, ui: &mut Ui, f: impl FnOnce(&mut MenuUi) -> R) -> Option<R> {
        crate::widgets::dressed!(self.material, self, ui, show(f));
        let a = self.anchor;
        let root = a.id.with("menu");
        let id = root.with("sheet");
        let key = a.clicked || (a.focused && ui.consume_key(Modifiers::NONE, Key::Down));
        if !a.press_started && !key && ui.rect_of(id).is_none() {
            return None;
        }
        let mut s = Session::load(ui, root);
        if s.open {
            s.track(ui);
        } else if a.press_started {
            s.begin(ui, root, id, Start::Press(a.id));
        } else if key {
            s.begin(ui, root, id, Start::Key);
        }
        let k = ui.theme().scale;
        let spec = SheetSpec {
            id,
            glass: id,
            place: Placement::Anchor { to: a.id, side: self.side, align: self.align, gap: 6.0 * k, match_width: false },
            seed: a.rect,
            style: menu_style(self.min_width.unwrap_or(NARROW * k), k),
            scroll: 0.0,
            fold: false,
            head: None,
        };
        let out = root_sheet(ui, &mut s, spec, f);
        s.store(ui, root);
        out
    }
}

/// The first sheet of a menu: shield, sheet, and closing afterwards.
pub(crate) fn root_sheet<R>(ui: &mut Ui, s: &mut Session, spec: SheetSpec, f: impl FnOnce(&mut MenuUi) -> R) -> Option<R> {
    if s.open && s.outside {
        s.shut(ui);
    }
    shield(ui, s);
    let out = sheet(ui, s, 0, spec, f);
    if s.open && s.closing {
        s.shut(ui);
    }
    out
}

/// Height of the titles in a menu bar.
const BAR: f32 = 32.0;
const REOPEN: &str = "synex-context-menu";

/// A right click beside an open menu closes it and wants to open the menu of what is
/// there. That is known one frame later, when nothing covers it any more.
#[derive(Clone, Copy, Default)]
struct Reopen {
    since: Option<f64>,
    at: Vec2,
    /// The smallest widget under the pointer that has a context menu.
    best: Option<(Id, f32)>,
}

/// A menu at the pointer, opened with a right click on a widget, the menu key or
/// Shift+F10. [`Response::context_menu`] is the short form.
///
/// Lists, tables and trees have a `context_menu` of their own that knows which row it is for.
pub struct ContextMenu {
    target: Response,
    min_width: Option<f32>,
    /// What it was about is not there any more.
    gone: bool,
    /// The target is a list and the menu is about one of its rows.
    of_row: bool,
    material: Option<std::rc::Rc<crate::material::Material>>,
}

impl ContextMenu {
    /// A menu for a right click on `target`.
    pub fn new(target: &Response) -> Self {
        ContextMenu { target: *target, min_width: None, gone: false, of_row: false, material: None }
    }
    /// Menus are as wide as their items need, but at least this wide (0 to 600). They get no
    /// wider than 340 px, or than this if it is more; longer labels are cut off.
    pub fn min_width(mut self, w: f32) -> Self {
        self.min_width = Some(w.clamp(0.0, 600.0));
        self
    }
    /// Make it, and what is in it, of another material than the rest. See
    /// [`Styled::material`](crate::style::Styled::material).
    pub fn material(mut self, m: impl Into<crate::material::Material>) -> Self {
        self.material = Some(std::rc::Rc::new(m.into()));
        self
    }
    /// Returns what the closure returns, `None` while the menu is closed.
    pub fn show<R>(mut self, ui: &mut Ui, f: impl FnOnce(&mut MenuUi) -> R) -> Option<R> {
        crate::widgets::dressed!(self.material, self, ui, show(f));
        let a = self.target;
        let root = a.id.with("context-menu");
        let id = root.with("sheet");
        if a.enabled && !self.of_row {
            ui.has_menu(a.id);
        }
        let key = a.focused && (ui.consume_key(Modifiers::SHIFT, Key::F(10)) || ui.consume_key(Modifiers::NONE, Key::ContextMenu));
        let click = Self::asked(ui, &a);
        if !click && !key && ui.rect_of(id).is_none() {
            return None;
        }
        let k = ui.theme().scale;
        let mut s = Session::load(ui, root);
        if s.open {
            s.track(ui);
            if self.gone || !a.enabled {
                s.shut(ui);
            }
        } else if key || click {
            s.begin(ui, root, id, if key { Start::Key } else { Start::Pointer(a.id) });
            if key {
                s.at = vec2(a.rect.x + (a.rect.w * 0.5).min(24.0 * k), a.rect.y + a.rect.h.min(40.0 * k));
            }
        }
        let spec = SheetSpec {
            id,
            glass: id,
            place: Placement::At(s.at),
            seed: Rect::from_center_size(s.at, Vec2::splat(24.0 * k)),
            style: menu_style(self.min_width.unwrap_or(NARROW * k), k),
            scroll: 0.0,
            fold: false,
            head: None,
        };
        let at = s.at;
        let out = root_sheet(ui, &mut s, spec, f);
        s.at = at;
        s.store(ui, root);
        out
    }
    /// Whether the user wants the menu of `a` in this frame.
    pub(crate) fn asked(ui: &mut Ui, a: &Response) -> bool {
        a.secondary_clicked || (a.hovered && Self::reopened(ui, a))
    }
    fn reopened(ui: &mut Ui, a: &Response) -> bool {
        let key = Id::new(REOPEN);
        let mut r: Reopen = ui.state(key);
        let moved = ui.pointer().is_none_or(|p| p.distance(r.at) > 4.0);
        if moved || r.since.is_none_or(|t| ui.time() - t > 0.25) {
            return false;
        }
        let size = a.rect.w * a.rect.h;
        let won = r.best.is_some_and(|b| b.0 == a.id);
        if won {
            r = Reopen::default();
        } else if r.best.is_none_or(|b| size < b.1) {
            r.best = Some((a.id, size));
        }
        ui.set_state(key, r);
        ui.request_repaint();
        won
    }
}

impl Response {
    /// A menu for a right click on the widget, the menu key or Shift+F10.
    ///
    /// ```no_run
    /// # use synex_ui::prelude::*;
    /// # fn demo(ui: &mut Ui) {
    /// ui.button("Photo").context_menu(ui, |m| {
    ///     if m.item("Copy").shortcut("Ctrl+C").clicked() {
    ///         // ...
    ///     }
    /// });
    /// # }
    /// ```
    pub fn context_menu<R>(self, ui: &mut Ui, f: impl FnOnce(&mut MenuUi) -> R) -> Response {
        ContextMenu::new(&self).show(ui, f);
        self
    }
}

/// Which row of a list the context menu is about: the one that was clicked, as long as the
/// menu is open, or the one the keyboard is at.
#[derive(Clone, Copy, Debug)]
pub(crate) struct RowMenu {
    row: Option<usize>,
    clicked: bool,
    /// The row was removed while its menu was open.
    gone: bool,
    rect: Rect,
}

#[derive(Clone, Copy, Default)]
struct RowMenuState(Option<(usize, Id)>);

/// Whether the context menu of `list` is still about the row it was opened for.
pub(crate) fn keeps_menu_row(ui: &mut Ui, list: &Response) -> bool {
    let root = list.id.with("context-menu");
    // While it fades out, the menu key asks for a new one.
    let next = list.focused && ui.menu_key_waits();
    ui.rect_of(root.with("sheet")).is_some() && (!next || ui.with_state(root, |s: &mut Session| s.open))
}

/// Where the menu of a row opens: at the part of the row that can be seen, or of the list.
pub(crate) fn menu_place(ui: &Ui, list: &Response, row: Option<Id>) -> Rect {
    let seen = |id: Id| ui.visible_rect(id).filter(|r| r.h > 0.0);
    row.and_then(seen).or_else(|| seen(list.id)).unwrap_or(list.rect)
}

/// Show the menu of a row. `gone`: the row was removed while its menu was open.
pub(crate) fn show_row_menu<R>(ui: &mut Ui, list: &Response, clicked: bool, gone: bool, place: Rect, f: impl FnOnce(&mut MenuUi) -> R) {
    let target = Response { secondary_clicked: clicked, hovered: false, rect: place, ..*list };
    ContextMenu { gone, of_row: true, ..ContextMenu::new(&target) }.show(ui, f);
}

impl RowMenu {
    /// `clicked` is the row that was clicked with the right button in this frame, and `row_id`
    /// the node of a row, which moves along with its item.
    pub fn find(ui: &mut Ui, list: &Response, clicked: Option<usize>, cursor: Option<usize>, count: usize, row_id: &dyn Fn(usize) -> Id) -> RowMenu {
        let key = list.id.with("row-menu");
        let of = |i: usize| (i, row_id(i));
        let mut gone = false;
        let at = match clicked.filter(|i| *i < count) {
            Some(i) => Some(of(i)),
            None if keeps_menu_row(ui, list) => ui.state::<RowMenuState>(key).0.and_then(|(i, id)| {
                if i < count && row_id(i) == id {
                    return Some((i, id));
                }
                // The items were sorted, or some of them removed.
                let now = (0..count).find(|i| row_id(*i) == id);
                gone = now.is_none();
                Some((now.or(count.checked_sub(1).map(|last| i.min(last)))?, id))
            }),
            None => cursor.filter(|i| *i < count).map(of),
        };
        ui.set_state(key, RowMenuState(at));
        RowMenu { row: at.map(|a| a.0), clicked: clicked.is_some(), gone, rect: menu_place(ui, list, at.map(|a| a.1)) }
    }
    pub fn row(&self) -> Option<usize> {
        self.row
    }
    pub fn show<R>(self, ui: &mut Ui, list: &Response, f: impl FnOnce(&mut MenuUi, usize) -> R) {
        ui.has_row_menu(list);
        let Some(row) = self.row else { return };
        show_row_menu(ui, list, self.clicked, self.gone, self.rect, |m| f(m, row));
    }
}

// --- Buttons with menus --------------------------------------------------------

/// A button that opens a menu, with a chevron that turns when it does.
///
/// ```no_run
/// # use synex_ui::prelude::*;
/// # fn demo(ui: &mut Ui, by_date: &mut bool) {
/// MenuButton::new("Sort").icon(icons::SORT).show(ui, |m| {
///     m.radio("By name", by_date, false);
///     m.radio("By date", by_date, true);
/// });
/// # }
/// ```
pub struct MenuButton {
    label: Arc<str>,
    icon: Option<Icon>,
    icon_only: bool,
    chevron: bool,
    finish: Finish,
    radius: Option<f32>,
    size: ControlSize,
    enabled: bool,
    id: Option<Id>,
    align: f32,
    min_width: Option<f32>,
    style: Style,
}
styled!(MenuButton);

impl MenuButton {
    /// A button with this label and a chevron.
    pub fn new(label: impl Into<Arc<str>>) -> Self {
        MenuButton {
            label: label.into(),
            icon: None,
            icon_only: false,
            chevron: true,
            finish: Finish::Glass,
            radius: None,
            size: ControlSize::Medium,
            enabled: true,
            id: None,
            align: 0.0,
            min_width: None,
            style: Style::row().gap(8.0).justify(Justify::Center).shrink(0.0).designed(),
        }
    }
    /// Only an icon and a chevron. The label is for screen readers.
    pub fn icon_only(icon: Icon, label: impl Into<Arc<str>>) -> Self {
        MenuButton { icon: Some(icon), icon_only: true, ..MenuButton::new(label) }
    }
    /// Icon before the text.
    pub fn icon(mut self, i: Icon) -> Self {
        self.icon = Some(i);
        self
    }
    /// Leave out the chevron. An icon alone becomes a round button.
    pub fn no_chevron(mut self) -> Self {
        self.chevron = false;
        self
    }
    /// Glass tinted with the accent colour.
    pub fn prominent(mut self) -> Self {
        self.finish = Finish::Tinted(None);
        self
    }
    /// Glass in your own colour.
    pub fn tinted(mut self, c: Color) -> Self {
        self.finish = Finish::Tinted(Some(c));
        self
    }
    /// No surface until the pointer is over it.
    pub fn plain(mut self) -> Self {
        self.finish = Finish::Plain;
        self
    }
    /// Your own glass or colour for it. The words are light or dark to match.
    pub fn glass(mut self, g: impl Into<Glass>) -> Self {
        self.finish = Finish::Own(g.into());
        self
    }
    /// An action that destroys something.
    pub fn danger(mut self) -> Self {
        self.finish = Finish::Danger;
        self
    }
    /// Corner radius. Unless set it is that of the theme, which is fully round by default.
    pub fn radius(mut self, r: f32) -> Self {
        self.radius = Some(r);
        self
    }
    /// Small, regular or large.
    pub fn control_size(mut self, s: ControlSize) -> Self {
        self.size = s;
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
    /// Use this id instead of one made from the label.
    pub fn id(mut self, id: Id) -> Self {
        self.id = Some(id);
        self
    }
    /// A disabled button is shown faintly and does not open.
    pub fn enabled(mut self, on: bool) -> Self {
        self.enabled = on;
        self
    }
    /// 0 lines up the starts of button and menu, 0.5 the centres, 1 the ends.
    pub fn align_to(mut self, a: f32) -> Self {
        self.align = a;
        self
    }
    /// Least width of the menu.
    pub fn menu_width(mut self, w: f32) -> Self {
        self.min_width = Some(w);
        self
    }

    /// Show the button, and its menu while it is open. The response is that of the button.
    pub fn show<R>(mut self, ui: &mut Ui, f: impl FnOnce(&mut MenuUi) -> R) -> Response {
        crate::widgets::dressed!(self, ui, show(f));
        let enabled = self.enabled;
        ui.disabled(!enabled, |ui| self.build(ui, f))
    }

    fn build<R>(self, ui: &mut Ui, f: impl FnOnce(&mut MenuUi) -> R) -> Response {
        let id = self.id.unwrap_or_else(|| ui.make_id(("menu-button", &self.label)));
        let t = ui.theme();
        let resp = ui.interact(id, Sense::CLICK);
        let open = Menu::is_open(ui, id);
        ui.describe(id, Semantics::new(Role::Button, &*self.label).expanded(open));
        if resp.hovered {
            ui.set_cursor(CursorIcon::Pointer);
        }
        let mut m = PressMotion::new(ui, &resp);
        let v = ui.animate_bool(id.with("open"), open, Spring::SNAPPY);
        // It stays lit as long as its menu is open.
        m.hover = m.hover.max(v.clamp(0.0, 1.0));
        let (h, pad, text_size, icon_size) = self.size.metrics(&t);
        let k = t.scale;
        let mut style = self.style.scaled(row_scale(ui)).height(h);
        style = if self.icon_only && !self.chevron {
            style.width(h)
        } else {
            let left = if self.icon.is_some() { pad - 3.0 * k } else { pad };
            style.padding((left, 0.0, if self.chevron { pad - 5.0 * k } else { pad }, 0.0))
        };
        let (n, fg) = surface(ui, Node::new(id, style), &resp, &m, self.finish, self.radius);
        let font = TextStyle { size: text_size, ..t.body_strong.clone() };
        ui.add(n, |ui| {
            if let Some(i) = self.icon {
                icon_node(ui, i, icon_size, fg);
            }
            if !self.icon_only {
                let id = ui.make_id("text");
                ui.text_node(id, Style::row(), TextSpec::new(self.label, font).ellipsis(), fg);
            }
            if self.chevron {
                chevron(ui, v, icon_size - 2.0 * k, fg.fade(0.75));
            }
        });
        let mut menu = Menu::new(&resp).align_to(self.align);
        if let Some(w) = self.min_width {
            menu = menu.min_width(w);
        }
        menu.show(ui, f);
        resp
    }
}

/// Surface and text colour of a control that looks like a button.
fn surface(ui: &Ui, n: Node, resp: &Response, m: &PressMotion, finish: Finish, radius: Option<f32>) -> (Node, Color) {
    let t = ui.theme();
    let radii = radius.map_or(t.control_corners(), Radii::all);
    let (glass, fg) = finish.dress(&t);
    let mut n = match glass {
        Some(g) => n.glass(m.light(g), radii, m.glass_state(resp)),
        None => {
            let fill = t.fill_hover.fade((m.hover + m.press * 0.5).min(1.3));
            n.paint(move |p, r| p.rect(r, radii, fill))
        }
    };
    if resp.focus_visible {
        let c = t.focus;
        n = n.paint_over(move |p, r| focus_ring(p, r, radii, c));
    }
    (n.scale(m.scale), fg)
}

/// A chevron that points down, or up when `v` is 1.
pub(crate) fn chevron(ui: &mut Ui, v: f32, size: f32, c: Color) {
    let id = ui.make_id("chevron");
    let n = Node::new(id, Style::row().size(size, size).shrink(0.0));
    ui.leaf(n.paint(move |p, r| p.icon_rotated(icons::CHEVRON_DOWN, r, c, v * std::f32::consts::PI)));
}

/// A button for the usual action with a second half that opens a menu of others.
///
/// ```no_run
/// # use synex_ui::prelude::*;
/// # fn demo(ui: &mut Ui) {
/// let save = SplitButton::new("Save").prominent().show(ui, |m| {
///     if m.item("Save as…").clicked() {
///         // ...
///     }
/// });
/// if save.clicked() {
///     // ...
/// }
/// # }
/// ```
pub struct SplitButton {
    label: Arc<str>,
    menu_label: Arc<str>,
    icon: Option<Icon>,
    finish: Finish,
    radius: Option<f32>,
    size: ControlSize,
    enabled: bool,
    id: Option<Id>,
    style: Style,
}
styled!(SplitButton);

impl SplitButton {
    /// A button with this label for the main action.
    pub fn new(label: impl Into<Arc<str>>) -> Self {
        SplitButton {
            label: label.into(),
            menu_label: "More options".into(),
            icon: None,
            finish: Finish::Glass,
            radius: None,
            size: ControlSize::Medium,
            enabled: true,
            id: None,
            style: Style::row().shrink(0.0),
        }
    }
    /// Icon before the text.
    pub fn icon(mut self, i: Icon) -> Self {
        self.icon = Some(i);
        self
    }
    /// What screen readers call the half with the menu.
    pub fn menu_label(mut self, label: impl Into<Arc<str>>) -> Self {
        self.menu_label = label.into();
        self
    }
    /// Glass tinted with the accent colour.
    pub fn prominent(mut self) -> Self {
        self.finish = Finish::Tinted(None);
        self
    }
    /// Glass in your own colour.
    pub fn tinted(mut self, c: Color) -> Self {
        self.finish = Finish::Tinted(Some(c));
        self
    }
    /// No surface until the pointer is over it.
    pub fn plain(mut self) -> Self {
        self.finish = Finish::Plain;
        self
    }
    /// Your own glass or colour for it. The words are light or dark to match.
    pub fn glass(mut self, g: impl Into<Glass>) -> Self {
        self.finish = Finish::Own(g.into());
        self
    }
    /// An action that destroys something.
    pub fn danger(mut self) -> Self {
        self.finish = Finish::Danger;
        self
    }
    /// Corner radius. Unless set it is that of the theme, which is fully round by default.
    pub fn radius(mut self, r: f32) -> Self {
        self.radius = Some(r);
        self
    }
    /// Small, regular or large.
    pub fn control_size(mut self, s: ControlSize) -> Self {
        self.size = s;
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
    /// Use this id instead of one made from the label.
    pub fn id(mut self, id: Id) -> Self {
        self.id = Some(id);
        self
    }
    /// A disabled button is shown faintly; both halves do nothing.
    pub fn enabled(mut self, on: bool) -> Self {
        self.enabled = on;
        self
    }

    /// Returns the response of the main half.
    pub fn show<R>(mut self, ui: &mut Ui, f: impl FnOnce(&mut MenuUi) -> R) -> Response {
        crate::widgets::dressed!(self, ui, show(f));
        let enabled = self.enabled;
        ui.disabled(!enabled, |ui| self.build(ui, f))
    }

    fn build<R>(self, ui: &mut Ui, f: impl FnOnce(&mut MenuUi) -> R) -> Response {
        let id = self.id.unwrap_or_else(|| ui.make_id(("split-button", &self.label)));
        let t = ui.theme();
        let main = ui.interact(id.with("main"), Sense::CLICK);
        let more = ui.interact(id.with("more"), Sense::CLICK);
        let open = Menu::is_open(ui, more.id);
        ui.describe(main.id, Semantics::new(Role::Button, &*self.label));
        ui.describe(more.id, Semantics::new(Role::Button, &*self.menu_label).expanded(open));
        if main.hovered || more.hovered {
            ui.set_cursor(CursorIcon::Pointer);
        }
        // Each half lights up by itself, but the glass gives way as one piece.
        let (a, b) = (PressMotion::new(ui, &main), PressMotion::new(ui, &more));
        let v = ui.animate_bool(id.with("open"), open, Spring::SNAPPY);
        let whole = Response { id, rect: ui.rect_of(id).unwrap_or_default(), focus_visible: false, ..main };
        let both = PressMotion { hover: a.hover.max(b.hover), press: a.press.max(b.press), scale: (a.scale + b.scale - 1.0).max(0.9) };
        let (h, pad, text_size, icon_size) = self.size.metrics(&t);
        let (n, fg) = surface(ui, Node::new(id, self.style.height(h)), &whole, &both, self.finish, self.radius);
        let font = TextStyle { size: text_size, ..t.body_strong.clone() };
        let half = |resp: &Response, k: f32, left: bool, style: Style| {
            let r = self.radius.or(t.control_radius).unwrap_or(h).clamp(0.0, h * 0.5);
            let radii = if left { Radii::left(r) } else { Radii::right(r) };
            let mut n = Node::new(resp.id, style.height(h).shrink(if left { 1.0 } else { 0.0 }));
            let fill = fg.with_alpha(0.12 * k);
            n = n.paint(move |p, r| {
                let edge = if left { Edges::new(1.5, 1.5, 0.0, 1.5) } else { Edges::new(0.0, 1.5, 1.5, 1.5) };
                p.rect(r.inset(edge), radii.inset(1.5), fill);
            });
            if resp.focus_visible {
                let c = t.focus;
                n = n.paint_over(move |p, r| focus_ring(p, r, radii, c));
            }
            n
        };
        ui.add(n, |ui| {
            let scale = t.scale;
            let left = if self.icon.is_some() { pad - 3.0 * scale } else { pad };
            let style = Style::row().gap(8.0 * scale).justify(Justify::Center).padding((left, 0.0, pad - 4.0 * scale, 0.0)).grow(1.0);
            ui.add(half(&main, a.hover * (1.0 - 0.5 * a.press), true, style), |ui| {
                if let Some(i) = self.icon {
                    icon_node(ui, i, icon_size, fg);
                }
                let id = ui.make_id("text");
                ui.text_node(id, Style::row(), TextSpec::new(self.label, font).ellipsis(), fg);
            });
            let line = ui.make_id("divider");
            ui.leaf(Node::new(line, Style::row().size(1.0, h * 0.5).shrink(0.0)).paint(move |p, r| p.rect(r, 0.0, fg.fade(0.22))));
            let k = (b.hover * (1.0 - 0.5 * b.press)).max(v.clamp(0.0, 1.0));
            let style = Style::row().justify(Justify::Center).padding((pad - 7.0 * scale, 0.0, pad - 5.0 * scale, 0.0));
            ui.add(half(&more, k, false, style), |ui| chevron(ui, v, icon_size - 2.0 * scale, fg.fade(0.85)));
        });
        Menu::new(&more).align_to(1.0).show(ui, f);
        main
    }
}

// --- Menu bar ------------------------------------------------------------------

/// Whether Alt is being tapped.
#[derive(Clone, Copy, Default, PartialEq)]
enum Tap {
    #[default]
    Up,
    /// Down, and nothing else happened since.
    Clean,
    Used,
}

#[derive(Default)]
struct Bar {
    s: Session,
    /// Titles of the last frame and their access keys.
    titles: Vec<(Id, Option<char>)>,
    /// The title whose menu is open.
    current: Option<Id>,
    /// The title chosen with the keyboard.
    cursor: Option<Id>,
    alt: Tap,
    /// What had the focus before the bar.
    focus: Option<Id>,
    /// Target of the highlight, left and right edge, and where its left edge was drawn.
    lit: (f32, f32),
    /// Top of the line it is in; a narrow bar has several.
    line: f32,
    left: f32,
    alpha: f32,
}

impl Bar {
    fn at(&self, id: Option<Id>) -> Option<usize> {
        self.titles.iter().position(|t| Some(t.0) == id)
    }
    fn open(&mut self, ui: &mut Ui, bar: Id, title: Id, start: Start) {
        self.s.begin(ui, bar, title.with("sheet"), start);
        self.s.focus_back = self.focus;
        self.current = Some(title);
        self.cursor = Some(title);
    }
    /// Go on to another menu; the glass comes along.
    fn switch(&mut self, ui: &mut Ui, title: Id, first: bool) {
        let sheet = title.with("sheet");
        self.s.levels = vec![Level::new(sheet, None, first)];
        self.s.owner = Some(sheet);
        self.s.morph = true;
        self.s.by_key = first;
        self.s.search = None;
        ui.focus(sheet);
        ui.request_repaint();
        (self.current, self.cursor) = (Some(title), Some(title));
    }
    fn leave(&mut self, ui: &mut Ui) {
        self.cursor = None;
        match self.focus {
            Some(id) => ui.focus(id),
            None => ui.clear_focus(),
        }
    }

    fn update(&mut self, ui: &mut Ui, id: Id, enabled: bool) {
        let p = ui.pointer();
        let over = p.and_then(|p| self.titles.iter().find(|t| ui.rect_of(t.0).is_some_and(|r| r.contains(p)))).map(|t| t.0);
        let count = self.titles.len();
        if self.s.open {
            let moved = self.s.pointer != p;
            self.s.track(ui);
            let other = over.filter(|o| Some(*o) != self.current);
            if self.s.open && let Some(o) = other.filter(|_| moved || self.s.outside) {
                self.switch(ui, o, false);
                self.s.outside = false;
            } else if self.s.open && self.s.outside {
                self.s.shut(ui);
            } else if self.s.open && self.s.turn != 0 && count > 0 {
                let i = self.at(self.current).unwrap_or(0) as i32 + self.s.turn;
                let next = self.titles[i.rem_euclid(count as i32) as usize].0;
                self.switch(ui, next, true);
            }
            if !self.s.open {
                (self.current, self.cursor) = (None, None);
            }
            return;
        }

        self.current = None;
        if let Some(t) = self.titles.iter().find(|t| ui.interact(t.0, Sense::TAP).press_started).map(|t| t.0) {
            return self.open(ui, id, t, Start::Press(t));
        }
        let bar = ui.interact(id, Sense::FOCUS);
        if !bar.focused {
            self.cursor = None;
            self.focus = ui.focused();
        }
        if !enabled || count == 0 || !ui.is_enabled() {
            return;
        }
        // Alt on its own goes to the bar and back, as F10 does.
        let mut other_keys = ui.is_recording();
        ui.consume_events(|_, _| {
            other_keys = true;
            false
        });
        let alt = ui.modifiers() == Modifiers::ALT;
        let tapped = !alt && self.alt == Tap::Clean && ui.modifiers() == Modifiers::NONE && !other_keys;
        self.alt = match self.alt {
            _ if !alt => Tap::Up,
            Tap::Up if !other_keys => Tap::Clean,
            Tap::Clean if !other_keys && !ui.is_pointer_down() => Tap::Clean,
            _ => Tap::Used,
        };
        if tapped || ui.consume_key(Modifiers::NONE, Key::F(10)) {
            if bar.focused {
                return self.leave(ui);
            }
            ui.focus(id);
            self.cursor = Some(self.titles[0].0);
            ui.request_repaint();
            return;
        }
        // Alt and a letter opens a menu directly.
        let letter = self.titles.iter().find(|t| {
            t.1.is_some_and(|c| ui.consume_key(Modifiers::ALT, Key::Char(c)) || (bar.focused && ui.consume_key(Modifiers::NONE, Key::Char(c))))
        });
        if let Some(t) = letter.map(|t| t.0) {
            return self.open(ui, id, t, Start::Key);
        }
        if !bar.focused {
            return;
        }
        if self.cursor.is_none() && !bar.focus_visible {
            // Only a click between the titles.
            return self.leave(ui);
        }
        let at = self.at(self.cursor).unwrap_or(0) as i32;
        let step = ui.consume_key(Modifiers::NONE, Key::Right) as i32 - ui.consume_key(Modifiers::NONE, Key::Left) as i32;
        let title = self.titles[(at + step).rem_euclid(count as i32) as usize].0;
        self.cursor = Some(title);
        if [Key::Down, Key::Up, Key::Enter, Key::Space].into_iter().any(|k| ui.consume_key(Modifiers::NONE, k)) {
            self.open(ui, id, title, Start::Key);
        } else if ui.consume_key(Modifiers::NONE, Key::Escape) {
            self.leave(ui);
        }
    }
}

/// A row of menus, as at the top of a desktop application.
///
/// Once a menu is open, moving to another title is enough to open that one. Alt or F10
/// takes the keyboard there; the arrow keys do the rest.
///
/// ```no_run
/// # use synex_ui::prelude::*;
/// # fn demo(ui: &mut Ui, grid: &mut bool) {
/// MenuBar::new().show(ui, |bar| {
///     bar.menu("File", |m| {
///         if m.item("Open…").shortcut("Ctrl+O").clicked() {
///             // ...
///         }
///     });
///     bar.menu("View", |m| {
///         m.toggle("Show grid", grid);
///     });
/// });
/// # }
/// ```
pub struct MenuBar {
    keyboard: bool,
    style: Style,
}
styled!(MenuBar);

impl Default for MenuBar {
    fn default() -> Self {
        MenuBar::new()
    }
}

impl MenuBar {
    /// An empty bar.
    pub fn new() -> Self {
        MenuBar { keyboard: true, style: Style::row().min_height(BAR).wrap().designed() }
    }
    /// Do not listen to Alt and F10, for a second bar in the same window.
    pub fn no_shortcuts(mut self) -> Self {
        self.keyboard = false;
        self
    }
    /// Show the bar. Add its menus in `f`.
    pub fn show<R>(mut self, ui: &mut Ui, f: impl FnOnce(&mut MenuBarUi) -> R) -> R {
        crate::widgets::dressed!(self, ui, show(f));
        let id = ui.make_id("menu-bar");
        let mut bar = ui.with_state(id, |b: &mut Bar| std::mem::take(b));
        bar.update(ui, id, self.keyboard);
        ui.interact(id, Sense::FOCUS);
        shield(ui, &bar.s);

        let t = ui.theme();
        let (k, height) = (t.scale, BAR * t.scale);
        let hot = bar.titles.iter().map(|t| t.0).find(|t| {
            let hovered = !bar.s.open && bar.cursor.is_none() && ui.interact(*t, Sense::TAP).hovered;
            Some(*t) == bar.cursor || hovered
        });
        let place = hot.and_then(|t| ui.rect_of(t)).zip(ui.rect_of(id)).map(|(t, b)| (t.x - b.x, t.right() - b.x, t.y - b.y));
        let (l, r) = (id.with("left"), id.with("right"));
        if let Some(to) = place {
            if bar.alpha < 0.03 {
                ui.set_animation(l, to.0);
                ui.set_animation(r, to.1);
                bar.left = to.0;
            }
            bar.lit = (to.0, to.1);
            bar.line = to.2;
        }
        let (lead, trail) = (Spring::new(0.18, 0.8), Spring::new(0.3, 0.8));
        let forward = bar.lit.0 > bar.left;
        let left = ui.animate(l, bar.lit.0, if forward { trail } else { lead });
        let right = ui.animate(r, bar.lit.1, if forward { lead } else { trail });
        bar.left = left;
        bar.alpha = ui.animate_bool(id.with("lit"), place.is_some(), Spring::new(0.18, 1.0)).clamp(0.0, 1.0);
        let strong = ui.animate_bool(id.with("strong"), bar.s.open || bar.cursor.is_some(), Spring::SMOOTH).clamp(0.0, 1.0);
        let fill = t.fill_hover.lerp(t.fill_pressed, strong).fade(bar.alpha);
        let shine = Color::white(lerp(0.0, if t.is_dark() { 0.16 } else { 0.5 }, strong) * bar.alpha);
        let line = bar.line;
        let n = Node::new(id, self.style.scaled(row_scale(ui))).paint(move |p, b| {
            let r = rect(b.x + left, b.y + line, (right - left).max(2.0), height).inset(Edges::xy(0.0, 1.0));
            p.rect(r, 10.0 * k, fill);
            p.stroke(r, 10.0 * k, 1.0, Fill::vertical(shine, shine.fade(0.2)));
        });
        ui.describe(id, Semantics::new(Role::Group, "Menu bar").active(bar.cursor));
        let out = ui.add(n, |ui| {
            ui.with_scope(id, |ui| {
                let mut b = MenuBarUi { ui, bar: &mut bar, id, titles: Vec::new() };
                let out = f(&mut b);
                let titles = b.titles;
                bar.titles = titles;
                out
            })
        });
        if bar.s.open && bar.s.closing {
            bar.s.shut(ui);
            (bar.current, bar.cursor) = (None, None);
        }
        ui.set_state(id, bar);
        out
    }
}

/// Takes the menus of a [`MenuBar`].
pub struct MenuBarUi<'a> {
    ui: &'a mut Ui,
    bar: &'a mut Bar,
    id: Id,
    titles: Vec<(Id, Option<char>)>,
}

impl MenuBarUi<'_> {
    /// A menu with its title. The first letter opens it together with Alt, or the one
    /// in brackets: `文件(F)`.
    pub fn menu<R>(&mut self, title: impl Into<Arc<str>>, f: impl FnOnce(&mut MenuUi) -> R) -> Option<R> {
        let title = title.into();
        let ui = &mut *self.ui;
        let id = ui.make_id(("title", &title));
        let key = access_key(&title).or_else(|| title.chars().next()).and_then(|c| c.to_lowercase().next());
        self.titles.push((id, key));
        ui.interact(id, Sense::TAP);
        let current = self.bar.current == Some(id);
        ui.describe(id, Semantics::new(Role::Button, &*title).expanded(current));
        let t = ui.theme();
        let k = t.scale;
        ui.add(Node::new(id, Style::row().height(BAR * k).padding((11.0 * k, 0.0)).shrink(0.0)), |ui| {
            let text = ui.make_id("text");
            ui.text_node(text, Style::row(), TextSpec::new(title, t.body.clone()).ellipsis(), t.text);
        });
        let sheet_id = id.with("sheet");
        if !current && ui.rect_of(sheet_id).is_none() {
            return None;
        }
        let place = ui.rect_of(id).unwrap_or_default();
        let spec = SheetSpec {
            id: sheet_id,
            glass: self.id.with("glass"),
            place: Placement::Anchor { to: id, side: Side::Bottom, align: 0.0, gap: 5.0 * k, match_width: false },
            seed: place,
            style: menu_style(200.0 * k, k),
            scroll: 0.0,
            fold: false,
            head: None,
        };
        sheet(ui, &mut self.bar.s, 0, spec, f)
    }
}

impl Ui {
    /// A button that opens a menu.
    pub fn menu_button<R>(&mut self, label: impl Into<Arc<str>>, f: impl FnOnce(&mut MenuUi) -> R) -> Response {
        MenuButton::new(label).show(self, f)
    }
    /// A row of menus.
    pub fn menu_bar<R>(&mut self, f: impl FnOnce(&mut MenuBarUi) -> R) -> R {
        MenuBar::new().show(self, f)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn letters_match_labels_and_access_keys() {
        assert!(starts_with("Copy", "co"));
        assert!(starts_with("ÄRGER", "ä"));
        assert!(!starts_with("Copy", "x"));
        assert!(starts_with("文件(F)", "f"));
        assert!(starts_with("另存为(A)…", "a"));
        assert!(!starts_with("文件(F)", "fx"));
        assert!(!starts_with("", "a"));
    }

    #[test]
    fn moving_towards_a_submenu_is_recognised() {
        let sub = rect(200.0, 100.0, 150.0, 200.0);
        let from = vec2(100.0, 110.0);
        assert!(heads_for(from, vec2(120.0, 125.0), sub));
        assert!(!heads_for(from, vec2(100.0, 140.0), sub), "straight down");
        assert!(!heads_for(from, vec2(80.0, 115.0), sub), "away");
        assert!(!heads_for(from, from, sub), "resting");
        let left = rect(-200.0, 100.0, 150.0, 200.0);
        assert!(heads_for(from, vec2(80.0, 120.0), left));
    }
}
