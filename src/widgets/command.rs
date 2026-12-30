//! The command palette, and the fuzzy matching it shares with the combo box.

use super::ScrollArea;
use super::dialog::FocusTrail;
use super::text_field::{Edit, EditLook, EditOptions, half_width, is_composing};
use crate::anim::Spring;
use crate::color::Color;
use crate::geom::{Edges, Radii, Rect, Vec2, rect, vec2};
use crate::icons::{self, Icon};
use crate::id::Id;
use crate::input::{CursorIcon, Key, Modifiers};
use crate::paint::{GlassState, Painter};
use crate::style::{Align, Justify, Len, Style, Styled};
use crate::text::{Span, TextSpec, TextStyle};
use crate::theme::Theme;
use crate::ui::{Node, Placement, Role, Semantics, Sense, Ui};
use std::ops::Range;
use std::rc::Rc;
use std::sync::Arc;

// --- Matching --------------------------------------------------------------------------

/// Characters that count as equal when searching: small and capital, half and full width.
pub(crate) fn fold(c: char) -> char {
    if c.is_ascii() {
        return c.to_ascii_lowercase();
    }
    let c = half_width(c).unwrap_or(c);
    c.to_lowercase().next().unwrap_or(c)
}

/// Letters considered in one text. What comes later cannot be seen in a list anyway.
const LONGEST: usize = 160;

/// How well `query` (folded, without spaces) fits `text`, higher is better, and the matched
/// parts. The letters must appear in order; starts of words and unbroken runs count more.
pub(crate) fn fuzzy(query: &[char], text: &str) -> Option<(f32, Vec<Range<usize>>)> {
    let query = &query[..query.len().min(64)];
    if query.is_empty() {
        return Some((0.0, Vec::new()));
    }
    // Most candidates fail here, without any memory being allocated.
    let mut rest = query.iter();
    let mut want = rest.next();
    for c in text.chars().take(LONGEST) {
        if want.is_some_and(|w| *w == fold(c)) {
            want = rest.next();
        }
    }
    if want.is_some() {
        return None;
    }
    let chars: Vec<(usize, char)> = text.char_indices().take(LONGEST).collect();
    let folded: Vec<char> = chars.iter().map(|(_, c)| fold(*c)).collect();
    let (n, m) = (query.len(), chars.len());
    let bonus = |j: usize| {
        let c = chars[j].1;
        let Some(p) = j.checked_sub(1).map(|k| chars[k].1) else { return 0.95 };
        if !p.is_alphanumeric() {
            0.9
        } else if p.is_lowercase() && c.is_uppercase() || p.is_ascii() != c.is_ascii() {
            0.75
        } else {
            // Every Chinese character is a small word.
            if c as u32 >= 0x2E80 { 0.45 } else { 0.0 }
        }
    };
    const NONE: f32 = -1.0e9;
    const GAP: f32 = 0.012;
    // `last[i][j]`: best score with letter i at place j; `best[i][j]`: at place j or before.
    let mut last = vec![NONE; n * m];
    let mut best = vec![NONE; n * m];
    for i in 0..n {
        let mut top = NONE;
        for j in i..m {
            if folded[j] == query[i] {
                last[i * m + j] = if i == 0 {
                    bonus(j) - GAP * 0.4 * j as f32
                } else if j == 0 {
                    NONE
                } else {
                    let (run, jump) = (last[(i - 1) * m + j - 1] + 1.0, best[(i - 1) * m + j - 1] + bonus(j));
                    run.max(jump)
                };
            }
            top = (top - GAP).max(last[i * m + j]);
            best[i * m + j] = top;
        }
    }
    // What comes after the last letter does not matter.
    let ends = &last[(n - 1) * m..];
    let end = (0..m).fold(0, |a, b| if ends[b] > ends[a] { b } else { a });
    let score = ends[end];
    // Letters scattered at random are not a match.
    if score < 0.22 * n as f32 {
        return None;
    }
    // Walk back the way the score came about.
    let (mut at, mut j) = (vec![end; n], end);
    for i in (0..n - 1).rev() {
        let run = last[i * m + j - 1] + 1.0 >= last[(i + 1) * m + j] - 1.0e-6;
        j -= 1;
        while j > i && !run && last[i * m + j] < best[i * m + j] - 1.0e-6 {
            j -= 1;
        }
        at[i] = j;
    }
    let ranges = join(at.into_iter().map(|j| chars[j].0..chars[j].0 + chars[j].1.len_utf8()));
    let whole = if n == m { 1.0 } else { 0.0 };
    Some((score + whole - 0.004 * m as f32, ranges))
}

/// Merge neighbouring ranges, which must be sorted.
fn join(ranges: impl Iterator<Item = Range<usize>>) -> Vec<Range<usize>> {
    let mut out: Vec<Range<usize>> = Vec::new();
    for r in ranges {
        match out.last_mut() {
            Some(l) if l.end >= r.start => l.end = l.end.max(r.end),
            _ => out.push(r),
        }
    }
    out
}

/// Text with the matched letters set apart.
pub(crate) fn highlighted(text: impl Into<Arc<str>>, font: TextStyle, marks: &[Range<usize>], color: Color) -> TextSpec {
    let mut spec = TextSpec::new(text, font).ellipsis();
    spec.spans = marks.iter().map(|r| Span { color: Some(color), weight: Some(700), ..Span::new(r.clone()) }).collect();
    spec
}

// --- A highlight that flows ----------------------------------------------------------------

/// The drop of glass behind the active row of a list. Its leading edge is faster than the
/// other one, so it stretches on the way.
pub(crate) struct ListDrop {
    id: Id,
    top: f32,
    bottom: f32,
    pub amount: f32,
}

impl ListDrop {
    /// `row` is top and height of the active row; `jump` puts the drop there at once.
    pub fn new(ui: &mut Ui, id: Id, row: Option<(f32, f32)>, jump: bool) -> ListDrop {
        let (a, b) = (id.with("top"), id.with("bottom"));
        let amount = ui.animate_bool(id.with("on"), row.is_some(), Spring::TIGHT).clamp(0.0, 1.0);
        let Some((top, h)) = row else {
            let hold = |ui: &mut Ui, id: Id| ui.state::<f32>(id);
            return ListDrop { id, top: hold(ui, a), bottom: hold(ui, b), amount };
        };
        if jump || amount < 0.05 {
            ui.set_animation(a, top);
            ui.set_animation(b, top + h);
        }
        ui.set_state(a, top);
        ui.set_state(b, top + h);
        let down = ui.state::<f32>(id) <= top;
        if ui.velocity(a).abs() < 1.0 {
            // Only choose the leading edge at rest, not in the middle of a movement.
            ui.set_state(id, top);
        }
        let (fast, slow) = (Spring::new(0.17, 0.86), Spring::new(0.25, 0.80));
        let top = ui.animate(a, top, if down { slow } else { fast });
        let bottom = ui.animate(b, row.map_or(0.0, |r| r.0 + r.1), if down { fast } else { slow });
        ListDrop { id, top, bottom, amount }
    }
    /// Add the drop to the box the rows are positioned in, before the rows. They must be
    /// [raised](Node::raised), because glass comes first within a layer.
    pub fn show(&self, ui: &mut Ui, radius: f32) {
        let t = ui.theme();
        let (h, amount) = ((self.bottom - self.top).max(4.0), self.amount);
        // Thinner while it is stretched, like something that keeps its volume.
        let slim = ((ui.velocity(self.id.with("top")).abs() - 60.0).max(0.0) * 0.0022).min(4.0);
        let mut g = t.glass_control;
        g.shadow *= 0.5;
        if !g.is_fill() {
            g.tint = if t.is_dark() { Color::white(0.15) } else { Color::white(0.55) };
        }
        let style = Style::row().absolute(Some(0.0), Some(self.top), Some(0.0), None).height(h);
        ui.leaf(Node::new(self.id, style).raised().paint(move |p, r| {
            p.glass(r.expand2(-slim, 0.0), radius, &g, GlassState { amount, touch: None });
        }));
    }
}

/// Keys of a shortcut such as `Ctrl+Shift+N`.
fn keys_of(s: &str) -> Vec<&str> {
    let mut out: Vec<&str> = s.split('+').map(str::trim).filter(|k| !k.is_empty()).collect();
    if s.trim_end().ends_with('+') {
        out.push("+");
    }
    out
}

/// Small key caps, right-aligned.
fn key_caps(ui: &mut Ui, id: Id, keys: &[&str], t: &Theme) {
    let k = t.scale;
    ui.add(Node::new(id, Style::row().gap(4.0 * k).shrink(0.0)), |ui| {
        for (i, key) in keys.iter().enumerate() {
            let font = TextStyle::new(11.5 * k, 500);
            let spec = TextSpec::new(*key, font);
            let w = ui.layout_text(&spec, None).size.x;
            let (fill, edge, color) = (t.fill, t.outline, t.text_secondary);
            let style = Style::row().size((w + 11.0 * k).max(22.0 * k), 22.0 * k).shrink(0.0);
            ui.leaf(Node::new(id.with(i), style).paint(move |p, r| {
                p.rect(r, 6.0 * k, fill);
                p.stroke(r, 6.0 * k, 1.0 / p.scale_factor(), edge);
                p.text_centered(&spec, r, color);
            }));
        }
    });
}

// --- CommandPalette ---------------------------------------------------------------------------

/// One entry of a [`CommandPalette`].
#[derive(Clone, Debug)]
pub struct Command {
    id: Arc<str>,
    title: Arc<str>,
    subtitle: Option<Arc<str>>,
    icon: Option<Icon>,
    group: Option<Arc<str>>,
    shortcut: Option<Arc<str>>,
    keywords: Arc<str>,
}

impl Command {
    /// `id` must be different for every command; it tells them apart when the list changes.
    pub fn new(id: impl Into<Arc<str>>, title: impl Into<Arc<str>>) -> Self {
        Command { id: id.into(), title: title.into(), subtitle: None, icon: None, group: None, shortcut: None, keywords: "".into() }
    }
    pub fn icon(mut self, i: Icon) -> Self {
        self.icon = Some(i);
        self
    }
    /// Heading under which the command is listed.
    pub fn group(mut self, s: impl Into<Arc<str>>) -> Self {
        self.group = Some(s.into());
        self
    }
    /// A quiet remark after the title. It is not searched; put words that should find the
    /// command into `keywords`.
    pub fn subtitle(mut self, s: impl Into<Arc<str>>) -> Self {
        self.subtitle = Some(s.into());
        self
    }
    /// Keys to show on the right, joined with `+`. Handling them is up to the app.
    pub fn shortcut(mut self, s: impl Into<Arc<str>>) -> Self {
        self.shortcut = Some(s.into());
        self
    }
    /// More words that find this command, separated by spaces: synonyms, or pinyin.
    pub fn keywords(mut self, s: impl Into<Arc<str>>) -> Self {
        self.keywords = s.into();
        self
    }
    pub fn title(&self) -> &str {
        &self.title
    }
    /// The id given to [`Command::new`].
    pub fn key(&self) -> &str {
        &self.id
    }
}

/// A command that matches, and the letters to set apart in its title.
#[derive(Clone, Debug)]
struct Hit {
    index: usize,
    marks: Vec<Range<usize>>,
}

/// Commands that match the query, best first, but with groups kept together.
fn search(commands: &[Command], query: &str) -> Vec<Hit> {
    let terms: Vec<Vec<char>> = query.split_whitespace().map(|w| w.chars().map(fold).collect()).collect();
    let mut found: Vec<(f32, Hit)> = Vec::new();
    for (index, c) in commands.iter().enumerate() {
        let (mut score, mut marks) = (0.0, Vec::new());
        let all = terms.iter().all(|term| {
            let title = fuzzy(term, &c.title);
            let near = c.keywords.split_whitespace().filter_map(|k| fuzzy(term, k)).map(|(s, _)| s * 0.8);
            let near = near.chain(c.group.as_deref().and_then(|g| fuzzy(term, g)).map(|(s, _)| s * 0.4)).reduce(f32::max);
            match (title, near) {
                (Some((s, m)), near) if near.is_none_or(|n| s >= n) => {
                    score += s;
                    marks.extend(m);
                    true
                }
                (_, Some(n)) => {
                    score += n;
                    true
                }
                _ => false,
            }
        });
        if all {
            marks.sort_by_key(|r: &Range<usize>| r.start);
            found.push((score, Hit { index, marks: join(marks.into_iter()) }));
        }
    }
    // Rank of a group: its first appearance, or its best match while searching.
    let mut order: Vec<(Option<&Arc<str>>, f32)> = Vec::new();
    let mut place = std::collections::HashMap::new();
    let mut groups = Vec::with_capacity(found.len());
    for (score, h) in &found {
        let g = commands[h.index].group.as_ref();
        let i = *place.entry(g).or_insert_with(|| {
            order.push((g, f32::MIN));
            order.len() - 1
        });
        order[i].1 = order[i].1.max(*score);
        groups.push(i);
    }
    let searching = !terms.is_empty();
    let mut sorted: Vec<(usize, f32, Hit)> = groups.into_iter().zip(found).map(|(g, (s, h))| (g, s, h)).collect();
    if searching {
        sorted.sort_by(|a, b| order[b.0].1.total_cmp(&order[a.0].1).then(a.0.cmp(&b.0)).then(b.1.total_cmp(&a.1)));
    } else {
        sorted.sort_by_key(|(g, ..)| *g);
    }
    sorted.into_iter().map(|(.., h)| h).collect()
}

#[derive(Clone, Debug)]
enum Row {
    Heading(Arc<str>),
    /// Position in the list of hits.
    Item(usize),
}

/// Heights of the rows as designed, and the space before commands without a group.
const ITEM: f32 = 44.0;
const HEADING: f32 = 30.0;
const BETWEEN: f32 = 8.0;

#[derive(Clone, Default)]
struct PaletteState {
    was_open: bool,
    /// Counts how often it was opened, so that every time starts afresh.
    serial: u32,
    query: String,
    /// What `hits` were computed from.
    key: Option<(String, u64)>,
    hits: Rc<Vec<Hit>>,
    /// Rows with their top edge.
    rows: Rc<Vec<(f32, Row)>>,
    total: f32,
    active: usize,
    reveal: bool,
    /// When the results last changed.
    changed: f64,
    pointer: Option<Vec2>,
}

/// Finds and runs commands by typing a few letters of them, like Spotlight. Open it with a
/// shortcut of your choice:
///
/// ```no_run
/// # use synex_ui::prelude::*;
/// # fn demo(ui: &mut Ui, open: &mut bool) {
/// if ui.shortcut(Modifiers::COMMAND, Key::Char('k')) {
///     *open = true;
/// }
/// let commands = [
///     Command::new("new", "New window").icon(icons::WINDOW).group("File").shortcut("Ctrl+N"),
///     Command::new("dark", "Dark mode").icon(icons::MOON).group("View").keywords("night theme"),
/// ];
/// if let Some(i) = CommandPalette::new(&commands).show(ui, open) {
///     println!("run {}", commands[i].key());
/// }
/// # }
/// ```
pub struct CommandPalette<'a> {
    commands: &'a [Command],
    placeholder: Arc<str>,
    empty: Arc<str>,
    width: Option<f32>,
    id: Option<Id>,
    material: Option<std::rc::Rc<crate::material::Material>>,
}

impl<'a> CommandPalette<'a> {
    pub fn new(commands: &'a [Command]) -> Self {
        CommandPalette { commands, placeholder: "Type a command".into(), empty: "No results".into(), width: None, id: None, material: None }
    }
    /// Shown while nothing is typed.
    pub fn placeholder(mut self, s: impl Into<Arc<str>>) -> Self {
        self.placeholder = s.into();
        self
    }
    /// Shown when nothing matches.
    pub fn empty_text(mut self, s: impl Into<Arc<str>>) -> Self {
        self.empty = s.into();
        self
    }
    /// Width of the sheet, if the window is wide enough.
    pub fn width(mut self, w: f32) -> Self {
        self.width = w.is_finite().then_some(w.max(200.0));
        self
    }
    pub fn id(mut self, id: Id) -> Self {
        self.id = Some(id);
        self
    }

    /// Make it, and what is in it, of another material than the rest. See
    /// [`Styled::material`](crate::style::Styled::material).
    pub fn material(mut self, m: impl Into<crate::material::Material>) -> Self {
        self.material = Some(std::rc::Rc::new(m.into()));
        self
    }
    /// Returns the index of the command that was chosen in this frame, and closes. Escape
    /// and clicks beside the sheet close it as well.
    pub fn show(mut self, ui: &mut Ui, open: &mut bool) -> Option<usize> {
        crate::widgets::dressed!(self.material, self, ui, show(open));
        let id = self.id.unwrap_or_else(|| ui.make_id("command-palette"));
        let qid = id.with("query");
        let sid = id.with("sheet");
        let lid = id.with("list");
        let mut s = ui.with_state(id, |s: &mut PaletteState| std::mem::take(s));

        let back = ui.interact(id, Sense::TAP);
        // Without this a click on the sheet would count as one beside it.
        ui.interact(sid, Sense::TAP);
        if *open && s.was_open && (back.press_started || !is_composing(ui, qid) && ui.dismissed(id, None)) {
            *open = false;
        }
        // The app may have stopped showing it without closing it.
        s.was_open &= ui.rect_of(id).is_some();
        let opened = *open && !s.was_open;
        if opened {
            s = PaletteState { serial: s.serial.wrapping_add(1), ..Default::default() };
            FocusTrail::begin(ui, id);
        } else if !*open && s.was_open {
            FocusTrail::end(ui, id);
        }
        if *open {
            FocusTrail::here(ui, id);
        }
        s.was_open = *open;
        let spring = Spring::new(0.34, 0.76);
        let Some(v) = ui.presence(id.with("show"), *open, spring) else {
            ui.with_state(id, |x: &mut PaletteState| *x = s);
            return None;
        };

        let mut chosen = None;
        let mut steps = 0i64;
        let mut enter = false;
        if *open {
            ui.focus(qid);
            if !is_composing(ui, qid) {
                for (m, key, d) in [
                    (Modifiers::NONE, Key::Down, 1),
                    (Modifiers::NONE, Key::Up, -1),
                    (Modifiers::NONE, Key::Tab, 1),
                    (Modifiers::SHIFT, Key::Tab, -1),
                    (Modifiers::CTRL, Key::Char('n'), 1),
                    (Modifiers::CTRL, Key::Char('p'), -1),
                    (Modifiers::NONE, Key::PageDown, 6),
                    (Modifiers::NONE, Key::PageUp, -6),
                ] {
                    while ui.consume_key(m, key) {
                        steps += d;
                    }
                }
                enter = ui.consume_key(Modifiers::NONE, Key::Enter);
            }
        }

        let t = ui.theme();
        let k = t.scale;
        let font = TextStyle::new(20.0 * k, 400);
        let mut e = Edit::begin(ui, qid, &mut s.query, font, EditOptions { max_length: Some(200), ..Default::default() });
        let query = s.query.trim().to_lowercase();
        let stamp = self.stamp(k);
        let mut searched = opened;
        if s.key.as_ref().is_none_or(|k| k.0 != query || k.1 != stamp) {
            let typed = s.key.as_ref().is_some_and(|k| k.0 != query);
            s.hits = Rc::new(search(self.commands, &query));
            s.key = Some((query, stamp));
            (s.rows, s.total) = self.arrange(&s.hits, k);
            s.active = if typed { 0 } else { s.active.min(s.hits.len().saturating_sub(1)) };
            s.reveal = true;
            s.changed = ui.time();
            searched = true;
        }
        let n = s.hits.len();
        if steps != 0 && n > 0 {
            let at = s.active as i64 + steps;
            // Single steps go round, pages stop at the ends.
            s.active = if steps.abs() == 1 { at.rem_euclid(n as i64) } else { at.clamp(0, n as i64 - 1) } as usize;
            s.reveal = true;
        }
        if enter && let Some(h) = s.hits.get(s.active) {
            chosen = Some(h.index);
        }

        let window = ui.window_size();
        let width = self.width.unwrap_or(620.0 * k).min(window.x - 24.0).max(120.0);
        let head = 60.0 * k;
        let top = (window.y * 0.17).clamp(12.0, 220.0);
        let most = (window.y - top - head - 28.0).min(420.0 * k).max(ITEM * k);
        let pad = 8.0 * k;
        let content = if n == 0 { 128.0 * k } else { s.total + pad * 2.0 };
        let want = content.min(most);
        let hid = id.with("height");
        if opened {
            ui.set_animation(hid, want);
        }
        let height = ui.animate(hid, want, Spring::new(0.3, 0.8)).max(0.0);
        let clock = ui.tween_from(id.with(("clock", s.serial)), 0.0, 0.6, 0.6, crate::anim::Easing::Linear);

        let dim = if t.is_dark() { 0.42 } else { 0.22 };
        let style = Style::column().align(Align::Center).padding(Edges::new(0.0, top, 0.0, 0.0));
        let shade = v.clamp(0.0, 1.0);
        let root = Node::new(id, style).overlay(Placement::Fill).priority(30).inert(!*open);
        let root = if *open { root.modal().dismissable() } else { root };
        let radius = 24.0 * k;
        ui.describe(id, Semantics::new(Role::Dialog, &*self.placeholder));
        ui.add(root.paint(move |p, r| p.rect(r, 0.0, Color::black(dim * shade))), |ui| {
            let sheet = Node::new(sid, Style::column().width(width).shrink(0.0))
                .glass(t.glass_overlay, radius, GlassState { amount: v, touch: None })
                .opacity((v * 1.7).clamp(0.0, 1.0))
                .scale(0.93 + 0.07 * v)
                .origin(0.5, 0.0)
                .offset(vec2(0.0, -16.0 * k * (1.0 - v)));
            ui.add(sheet, |ui| {
                ui.add(Node::new(qid, Style::row().height(head).padding((20.0 * k, 0.0, 16.0 * k, 0.0)).gap(12.0 * k)), |ui| {
                    let c = t.text_secondary;
                    ui.leaf(Node::new(qid.with("icon"), Style::row().size(22.0 * k, 22.0 * k).shrink(0.0)).paint(move |p, r| p.icon(icons::SEARCH, r, c)));
                    e.line(ui, &s.query, &EditLook::new(&t, Some(ui.tr(&self.placeholder))));
                    key_caps(ui, qid.with("esc"), &["Esc"], &t);
                });
                let edge = t.separator;
                let line = move |p: &mut Painter, r: Rect| p.rect(rect(r.x, r.y, r.w, 1.0), 0.0, edge);
                ui.add(Node::new(id.with("results"), Style::column().height(height).min_height(0.0)).clip(Radii::bottom(radius)).paint(line), |ui| {
                    if n == 0 {
                        self.nothing(ui, id);
                    } else if let Some(i) = self.list(ui, lid, &mut s, want, pad, clock, searched) {
                        chosen = Some(i);
                    }
                });
            });
        });
        let active = s.hits.get(s.active).and_then(|h| self.commands.get(h.index)).map(|c| lid.with(("item", &c.id)));
        ui.describe(qid, Semantics::new(Role::ComboBox, &*self.placeholder).value(s.query.clone()).expanded(true).active(active));
        e.end(ui);
        if chosen.is_some() {
            *open = false;
            ui.request_repaint();
        }
        ui.with_state(id, |x: &mut PaletteState| *x = s);
        chosen
    }

    /// Changes whenever the commands do, or the scale `k` of their rows.
    fn stamp(&self, k: f32) -> u64 {
        use std::hash::{Hash, Hasher};
        let mut h = std::hash::DefaultHasher::new();
        k.to_bits().hash(&mut h);
        for c in self.commands {
            (&c.id, &c.title, &c.group, &c.keywords).hash(&mut h);
        }
        h.finish()
    }

    fn arrange(&self, hits: &[Hit], k: f32) -> (Rc<Vec<(f32, Row)>>, f32) {
        let (mut rows, mut y) = (Vec::with_capacity(hits.len() + 8), 0.0);
        let mut group = None;
        for (i, h) in hits.iter().enumerate() {
            let g = self.commands[h.index].group.as_ref();
            if g != group || i == 0 {
                if let Some(name) = g {
                    rows.push((y, Row::Heading(name.clone())));
                    y += HEADING * k;
                } else if i > 0 {
                    y += BETWEEN * k;
                }
                group = g;
            }
            rows.push((y, Row::Item(i)));
            y += ITEM * k;
        }
        (Rc::new(rows), y)
    }

    fn nothing(&self, ui: &mut Ui, id: Id) {
        let t = ui.theme();
        let eid = id.with("empty");
        // Appears with the first frame it is needed in, not with the last one it was.
        if ui.rect_of(eid).is_none() {
            ui.set_animation(eid, 0.0);
        }
        let v = ui.animate(eid, 1.0, Spring::SMOOTH).clamp(0.0, 1.0);
        ui.describe(eid, Semantics::new(Role::Label, &*self.empty));
        let k = t.scale;
        let style = Style::column().fill().align(Align::Center).justify(Justify::Center).gap(8.0 * k);
        ui.add(Node::new(eid, style).opacity(v).scale(0.96 + 0.04 * v), |ui| {
            let c = t.text_tertiary;
            ui.leaf(Node::new(eid.with("icon"), Style::row().size(26.0 * k, 26.0 * k)).paint(move |p, r| p.icon(icons::SEARCH, r, c)));
            ui.text_node(eid.with("text"), Style::row(), TextSpec::new(ui.tr(&self.empty), t.body.clone()), t.text_secondary);
        });
    }

    #[allow(clippy::too_many_arguments)]
    fn list(&self, ui: &mut Ui, lid: Id, s: &mut PaletteState, view: f32, pad: f32, clock: f32, searched: bool) -> Option<usize> {
        let cid = lid.with("rows");
        let k = ui.theme().scale;
        let item_h = ITEM * k;
        let resp = ui.interact(cid, Sense::TAP);
        let item_at = |y: f32| {
            let i = s.rows.partition_point(|(top, _)| *top <= y).checked_sub(1)?;
            match &s.rows[i] {
                (top, Row::Item(k)) if y < top + item_h => Some(*k),
                _ => None,
            }
        };
        let under = resp.pointer.filter(|_| resp.hovered || resp.clicked).and_then(|p| item_at(p.y - resp.rect.y));
        let mut chosen = None;
        // A pointer that merely lies there must not take the highlight from the keyboard.
        if resp.pointer != s.pointer {
            if let Some(k) = under
                && s.pointer.is_some()
            {
                s.active = k;
            }
            s.pointer = resp.pointer;
        }
        if under.is_some() {
            ui.set_cursor(CursorIcon::Pointer);
        }
        if resp.clicked
            && let Some(k) = under
        {
            s.active = k;
            chosen = s.hits.get(k).map(|h| h.index);
        }
        let top_of = |k: usize| {
            let i = s.rows.partition_point(|(_, r)| matches!(r, Row::Item(i) if *i < k) || matches!(r, Row::Heading(_)) && false);
            s.rows.get(i..).and_then(|r| r.iter().find(|(_, r)| matches!(r, Row::Item(i) if *i == k))).map_or(0.0, |(y, _)| *y)
        };
        let active = top_of(s.active);
        let scroll = ui.scroll_offset(lid).y;
        if s.reveal {
            s.reveal = false;
            // The heading above the first row comes along.
            let up = if s.active == 0 { 0.0 } else { active };
            let to = scroll.min(up).max(active + item_h + pad * 2.0 - view);
            if searched {
                ui.scroll_to(lid, vec2(0.0, if s.active == 0 { 0.0 } else { to }));
            } else if (to - scroll).abs() > 0.5 {
                ui.scroll_to(lid, vec2(0.0, to));
            }
        }
        let mut drop = ListDrop::new(ui, lid.with("drop"), Some((active, item_h)), searched && ui.rect_of(cid).is_none());
        // Rows arrive one after another when the palette opens.
        let come = |k: usize| crate::anim::Easing::OutCubic.apply(((clock - 0.03 - 0.022 * k as f32) / 0.24).clamp(0.0, 1.0));
        drop.amount *= come(0);

        let fresh = ui.time() - s.changed < 0.05;
        let (from, to) = (scroll - item_h * 2.0, scroll + view + item_h * 2.0);
        let first = s.rows.partition_point(|(y, _)| *y < from);
        let area = ScrollArea::vertical().id(lid).no_focus().content(|s| s.gap(0.0).padding(pad)).styled(|_| Style::column().height(Len::FULL));
        // Without this the bar would flash while the sheet changes its height.
        let area = if s.total + pad * 2.0 <= view + 0.5 { area.hide_bars() } else { area };
        let (rows, hits, total) = (s.rows.clone(), s.hits.clone(), s.total);
        area.show(ui, |ui| {
            ui.add(Node::new(cid, Style::column().height(total).shrink(0.0)), |ui| {
                drop.show(ui, 14.0 * k);
                for (k, (y, row)) in rows[first.min(rows.len())..].iter().enumerate() {
                    if *y > to {
                        break;
                    }
                    let come = come(k);
                    match row {
                        Row::Heading(g) => heading(ui, lid.with(("group", g)), g, *y, come, fresh),
                        Row::Item(i) => {
                            let Some(h) = hits.get(*i) else { continue };
                            let c = &self.commands[h.index];
                            item(ui, lid.with(("item", &c.id)), c, h, (*y, come), *i == s.active, fresh);
                        }
                    }
                }
            });
        });
        chosen
    }
}

/// Where a row of height `h` is drawn, as offset and opacity: it glides to its new place, or
/// fades in if it was not there. Rows that merely scroll into view are not `fresh`.
pub(crate) fn arrive(ui: &mut Ui, id: Id, y: f32, h: f32, fresh: bool) -> (f32, f32) {
    let (yid, vid) = (id.with("y"), id.with("in"));
    let new = ui.rect_of(id).is_none();
    let from = if new { y } else { ui.state::<f32>(yid) };
    ui.set_state(yid, y);
    if new || (from - y).abs() > h * 1.5 {
        // From far away it only comes the last bit, or the highlight would wait for it.
        ui.set_animation(yid, y + (from - y).clamp(-14.0, 14.0));
        ui.set_animation(vid, if fresh { 0.0 } else { 1.0 });
    }
    (ui.animate(yid, y, Spring::new(0.25, 0.85)) - y, ui.animate(vid, 1.0, Spring::new(0.2, 1.0)).clamp(0.0, 1.0))
}

fn heading(ui: &mut Ui, id: Id, name: &Arc<str>, y: f32, come: f32, fresh: bool) {
    let t = ui.theme();
    let k = t.scale;
    let (dy, v) = arrive(ui, id, y, ITEM * k, fresh);
    ui.describe(id, Semantics::new(Role::Heading, &**name));
    let style = Style::row().absolute(Some(0.0), Some(y), Some(0.0), None).height(HEADING * k).padding((12.0 * k, 4.0 * k, 12.0 * k, 0.0));
    ui.add(Node::new(id, style).raised().opacity(v * come).offset(vec2(0.0, dy)), |ui| {
        let spec = TextSpec::new(name.clone(), t.caption.clone().weight(600)).ellipsis();
        ui.text_node(id.with("text"), Style::row().min_width(0.0), spec, t.text_tertiary);
    });
}

fn item(ui: &mut Ui, id: Id, c: &Command, h: &Hit, (y, come): (f32, f32), active: bool, fresh: bool) {
    let t = ui.theme();
    let k = t.scale;
    let (dy, v) = arrive(ui, id, y, ITEM * k, fresh);
    ui.describe(id, Semantics::new(Role::MenuItem, &*c.title).toggled(active));
    let on = ui.animate_bool(id.with("active"), active, Spring::TIGHT).clamp(0.0, 1.0);
    let style = Style::row().absolute(Some(0.0), Some(y), Some(0.0), None).height(ITEM * k).padding((8.0 * k, 0.0, 12.0 * k, 0.0)).gap(12.0 * k);
    let node = Node::new(id, style).raised().opacity(v * come).offset(vec2(0.0, dy + 10.0 * k * (1.0 - come)));
    ui.add(node, |ui| {
        if let Some(i) = c.icon {
            let (fill, color) = (t.fill.lerp(t.accent.with_alpha(0.9), on), t.text_secondary.lerp(t.on_accent, on));
            ui.leaf(Node::new(id.with("icon"), Style::row().size(28.0 * k, 28.0 * k).shrink(0.0)).paint(move |p, r| {
                p.rect(r, 8.0 * k, fill);
                p.icon(i, r.centered_square(17.0 * k), color);
            }));
        }
        let spec = highlighted(c.title.clone(), t.body.clone().size(14.5 * k), &h.marks, t.ink(t.accent));
        let style = Style::row().min_width(0.0).margin(Edges::new(if c.icon.is_some() { 0.0 } else { 4.0 * k }, 0.0, 0.0, 0.0));
        ui.text_node(id.with("title"), style, spec, t.text);
        if let Some(s) = &c.subtitle {
            // Gives way before the title does.
            let spec = TextSpec::new(s.clone(), t.caption.clone()).ellipsis();
            ui.text_node(id.with("subtitle"), Style::row().min_width(0.0).shrink(50.0), spec, t.text_tertiary);
        }
        ui.leaf(Node::new(id.with("space"), Style::row().grow(1.0)));
        if let Some(s) = &c.shortcut {
            key_caps(ui, id.with("keys"), &keys_of(s), &t);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn score(q: &str, t: &str) -> Option<(f32, Vec<Range<usize>>)> {
        fuzzy(&q.chars().map(fold).collect::<Vec<_>>(), t)
    }

    #[test]
    fn better_matches_score_higher() {
        let order = |q: &str, better: &str, worse: &str| {
            let (a, b) = (score(q, better).expect(better).0, score(q, worse).map_or(f32::MIN, |s| s.0));
            assert!(a > b, "{q}: {better} {a} <= {worse} {b}");
        };
        order("set", "Settings", "Reset");
        order("nw", "New Window", "Unwind");
        order("open", "Open", "Open file");
        order("窗口", "新建窗口", "窗户入口");
        order("gc", "gitCommit", "magic");
    }

    #[test]
    fn matched_letters_are_reported() {
        assert_eq!(score("nw", "New Window").unwrap().1, [0..1, 4..5]);
        assert_eq!(score("win", "New Window").unwrap().1, [4..7]);
        let t = "打开设置";
        assert_eq!(score("设置", t).unwrap().1, [6..12]);
        // Full width letters from an input method count as well.
        assert_eq!(score("ＮＥＷ", "New Window").unwrap().1, [0..3]);
        assert!(score("xyz", "New Window").is_none());
        assert!(score("", "").is_some() && score("a", "").is_none());
    }

    #[test]
    fn long_texts_are_no_problem() {
        let long = "word ".repeat(10_000);
        assert!(score("wd", &long).is_some());
        assert!(score(&"w".repeat(500), &long).is_none());
    }

    #[test]
    fn groups_stay_together() {
        let c = [
            Command::new("a", "Save").group("File"),
            Command::new("b", "Zoom").group("View"),
            Command::new("c", "Save all").group("File"),
            Command::new("d", "Loose"),
        ];
        let order = |q: &str| search(&c, q).into_iter().map(|h| h.index).collect::<Vec<_>>();
        assert_eq!(order(""), [0, 2, 1, 3]);
        assert_eq!(order("save"), [0, 2]);
        assert_eq!(order("save all"), [2]);
        assert_eq!(order("view"), [1]);
    }

    #[test]
    fn shortcuts_are_split_into_keys() {
        assert_eq!(keys_of("Ctrl+Shift+N"), ["Ctrl", "Shift", "N"]);
        assert_eq!(keys_of("Ctrl++"), ["Ctrl", "+"]);
        assert_eq!(keys_of(""), Vec::<&str>::new());
    }
}
