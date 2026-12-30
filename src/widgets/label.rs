//! Text: labels, headings, captions.

use super::list::row_scale;
use super::styled;
use crate::color::Color;
use crate::id::Id;
use crate::style::Style;
use crate::anim::Spring;
use crate::geom::{Vec2, rect};
use crate::input::CursorIcon;
use crate::paint::Painter;
use crate::text::{Span, TextAlign, TextLayout, TextSpec, TextStyle};
use crate::ui::{Node, Response, Role, Semantics, Sense, Ui, place_text};
use std::ops::Range;
use std::sync::Arc;

use super::text_field::paint_selection;

/// Which text colour of the theme to use.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Tone {
    #[default]
    Primary,
    Secondary,
    Tertiary,
    Accent,
    Danger,
    Success,
    Warning,
    Custom(Color),
}

impl Tone {
    pub fn color(self, ui: &Ui) -> Color {
        let t = ui.theme();
        match self {
            Tone::Primary => t.text,
            Tone::Secondary => t.text_secondary,
            Tone::Tertiary => t.text_tertiary,
            Tone::Accent => t.ink(t.accent),
            Tone::Danger => t.ink(t.danger),
            Tone::Success => t.ink(t.success),
            Tone::Warning => t.ink(t.warning),
            Tone::Custom(c) => c,
        }
    }
}

/// A piece of text.
pub struct Label {
    text: Arc<str>,
    font: Option<TextStyle>,
    size: Option<f32>,
    weight: Option<u16>,
    tone: Tone,
    align: TextAlign,
    wrap: bool,
    max_lines: Option<usize>,
    spans: Vec<Span>,
    role: Role,
    links: Vec<(Range<usize>, Arc<str>)>,
    /// Short pieces of code, which lie on a quiet patch.
    patches: Vec<Range<usize>>,
    selectable: bool,
    id: Option<Id>,
    style: Style,
}
styled!(Label);

impl Label {
    pub fn new(text: impl Into<Arc<str>>) -> Self {
        Label {
            text: text.into(),
            font: None,
            size: None,
            weight: None,
            tone: Tone::Primary,
            align: TextAlign::Start,
            wrap: true,
            max_lines: None,
            spans: Vec::new(),
            role: Role::Label,
            links: Vec::new(),
            patches: Vec::new(),
            selectable: false,
            id: None,
            style: Style::column(),
        }
    }
    /// A complete text style, usually one from the theme.
    pub fn font(mut self, f: TextStyle) -> Self {
        self.font = Some(f);
        self
    }
    pub fn text_size(mut self, s: f32) -> Self {
        self.size = Some(s);
        self
    }
    /// 100 (thin) to 900 (black).
    pub fn weight(mut self, w: u16) -> Self {
        self.weight = Some(w);
        self
    }
    pub fn tone(mut self, t: Tone) -> Self {
        self.tone = t;
        self
    }
    pub fn color(self, c: Color) -> Self {
        self.tone(Tone::Custom(c))
    }
    pub fn text_align(mut self, a: TextAlign) -> Self {
        self.align = a;
        self
    }
    /// Stay on one line, ending with `…` when there is not enough room.
    pub fn ellipsis(mut self) -> Self {
        self.wrap = false;
        self.max_lines = Some(1);
        self
    }
    /// Wrap, but cut off after this many lines.
    pub fn max_lines(mut self, n: usize) -> Self {
        self.max_lines = Some(n.max(1));
        self
    }
    /// Style parts of the text differently.
    pub fn spans(mut self, s: Vec<Span>) -> Self {
        self.spans = s;
        self
    }
    /// Let the user select the text with the pointer and copy it. For several texts at once put
    /// them into [`Ui::selectable`].
    pub fn selectable(mut self) -> Self {
        self.selectable = true;
        self
    }
    /// Make part of the text a link; `range` is in bytes, like the one of a [`Span`]. A click
    /// opens `http`, `https` and `mailto` addresses in the browser. Use [`Label::show_links`]
    /// for links to somewhere inside of the app.
    ///
    /// ```no_run
    /// # use synex_ui::prelude::*;
    /// # fn demo(ui: &mut Ui) {
    /// let text = "Read the terms before you go on.";
    /// let at = text.find("terms").unwrap();
    /// Label::new(text).link(at..at + 5, "https://example.com/terms").show(ui);
    /// # }
    /// ```
    pub fn link(mut self, range: Range<usize>, target: impl Into<Arc<str>>) -> Self {
        self.links.push((range, target.into()));
        self
    }
    /// Another part of the same link goes on after a change of its look.
    pub(crate) fn link_on(mut self, range: Range<usize>, target: &Arc<str>) -> Self {
        match self.links.last_mut() {
            Some((r, t)) if r.end == range.start && Arc::ptr_eq(t, target) => r.end = range.end,
            _ => self.links.push((range, target.clone())),
        }
        self
    }
    /// Only break where the text does.
    pub(crate) fn no_wrap(mut self) -> Self {
        self.wrap = false;
        self
    }
    pub(crate) fn patches(mut self, p: Vec<Range<usize>>) -> Self {
        self.patches = p;
        self
    }
    pub(crate) fn role(mut self, r: Role) -> Self {
        self.role = r;
        self
    }
    /// Give the label a fixed id.
    pub fn id(mut self, id: Id) -> Self {
        self.id = Some(id);
        self
    }

    pub fn show(mut self, ui: &mut Ui) {
        crate::widgets::dressed!(self, ui, show());
        if let Some(url) = self.show_links(ui).filter(|u| super::tray::is_web(u)) {
            ui.open_url(&*url);
        }
    }
    /// Like [`Label::show`], but what a [`link`](Label::link) does is up to you: returns the
    /// address of the one that was clicked.
    pub fn show_links(mut self, ui: &mut Ui) -> Option<Arc<str>> {
        crate::widgets::dressed!(self, ui, show_links());
        let id = self.id.unwrap_or_else(|| ui.make_id("label"));
        let mut font = self.font.unwrap_or_else(|| ui.theme().body.clone());
        if let Some(s) = self.size {
            font.size = s;
        }
        if let Some(w) = self.weight {
            font.weight = w;
        }
        let color = self.tone.color(ui);
        // A text that is a link as a whole is described once, as the link.
        if self.role != Role::Label || !matches!(&self.links[..], [(r, _)] if *r == (0..self.text.len())) {
            ui.describe(id, Semantics::new(self.role, &*self.text));
        }
        let mut spec = TextSpec::new(self.text, font).align(self.align);
        spec.wrap = self.wrap;
        spec.max_lines = self.max_lines;
        spec.spans = self.spans;
        if self.links.is_empty() && self.patches.is_empty() && !self.selectable && ui.select.is_none() {
            ui.text_node(id, self.style, spec, color);
            return None;
        }
        let t = ui.theme();
        let ink = t.ink(t.accent);
        for (range, _) in &self.links {
            mark(&mut spec.spans, range.clone(), |s| s.color = s.color.or(Some(ink)));
        }
        let own = self.selectable && super::selection::begin(ui, id);
        // With links it takes two nodes, one for the text and one around it.
        let text_id = if self.links.is_empty() { id } else { id.with("text") };
        let chosen = super::selection::add_piece(ui, text_id, &spec);
        let (patches, patch, size, selection, k) = (self.patches, t.fill_hover, spec.style.size, t.selection, row_scale(ui));
        let below = move |p: &mut Painter, l: &TextLayout, at: Vec2| {
            for r in patches.into_iter().flat_map(|p| l.selection(p)) {
                let h = size * 1.36;
                p.rect(rect(at.x + r.x - 2.5 * k, at.y + r.center().y - h * 0.5 + size * 0.02, r.w + 5.0 * k, h), 4.5 * k, patch);
            }
            if let Some(c) = chosen {
                paint_selection(p, &l.selection(c), at, selection, 4.0 * k);
            }
        };
        let mut hit = None;
        if self.links.is_empty() {
            ui.marked_text(id, self.style, spec, color, below);
        } else {
            let last = ui.rect_of(text_id).zip(ui.rect_of(id));
            let lines = last.map(|(r, outer)| {
                let px = 1.0 / ui.scale_factor();
                let (l, at) = place_text(ui.text_system(), &spec, r, px);
                (l, at - outer.min())
            });
            let words = spec.text.clone();
            ui.add(Node::new(id, self.style), |ui| {
                ui.marked_text(text_id, Style::column(), spec, color, below);
                let Some((l, at)) = lines else { return };
                for (k, (range, target)) in self.links.iter().enumerate() {
                    if link(ui, id.with(("link", k)), &l, at, range.clone(), &words, target, size) {
                        hit = Some(target.clone());
                    }
                }
            });
        }
        if own {
            super::selection::end(ui);
        }
        hit
    }
}

/// The places of a link that can be clicked, one for each line it is on. Returns whether it was.
#[allow(clippy::too_many_arguments)]
fn link(ui: &mut Ui, id: Id, l: &TextLayout, at: Vec2, range: Range<usize>, words: &str, target: &Arc<str>, size: f32) -> bool {
    let (t, k) = (ui.theme(), row_scale(ui));
    let name = words.get(range.clone()).unwrap_or(target);
    ui.describe(id, Semantics::new(Role::Link, name).value(&**target));
    let boxes = l.selection(range);
    // The keyboard stops at the first one only.
    let place = |i: usize| if i == 0 { id } else { id.with(i) };
    let all: Vec<Response> = (0..boxes.len()).map(|i| ui.interact(place(i), if i == 0 { Sense::CLICK } else { Sense::TAP })).collect();
    let hovered = all.iter().any(|r| r.hovered);
    let hover = ui.animate_bool(id.with("hover"), hovered, Spring::SMOOTH).clamp(0.0, 1.0);
    if hovered {
        ui.set_cursor(CursorIcon::Pointer);
    }
    let ink = t.ink(t.accent);
    for (i, b) in boxes.iter().enumerate() {
        let style = Style::row().size(b.w, b.h).absolute(Some(at.x + b.x), Some(at.y + b.y), None, None);
        let (ring, focus) = (all[0].focus_visible, t.focus);
        ui.leaf(Node::new(place(i), style).paint(move |p, r| {
            let px = 1.0 / p.scale_factor();
            let y = ((r.center().y + size * 0.56) / px).round() * px;
            p.rect(rect(r.x, y, r.w, px.max(1.0)), 0.0, ink.fade(0.35 + 0.65 * hover));
            if ring {
                super::focus_ring(p, r, 4.0 * k, focus);
            }
        }));
        if *name != **target {
            all[i].tooltip(ui, target.clone());
        }
    }
    all.iter().any(|r| r.clicked)
}

/// Change the look of part of a text, keeping what is set already. Spans stay sorted and do not
/// overlap.
pub(crate) fn mark(spans: &mut Vec<Span>, range: Range<usize>, f: impl Fn(&mut Span)) {
    let mut out: Vec<Span> = Vec::with_capacity(spans.len() + 2);
    let mut at = range.start;
    let mut add = |s: Span| {
        if !s.range.is_empty() {
            out.push(s);
        }
    };
    let part = |s: &Span, from: usize, to: usize| Span { range: from.min(to)..to, ..s.clone() };
    for s in spans.iter() {
        let (a, b) = (s.range.start, s.range.end);
        add(part(s, a, b.min(range.start)));
        // The gap before it.
        if at < a.min(range.end) {
            let mut gap = Span::new(at..a.min(range.end));
            f(&mut gap);
            add(gap);
        }
        let mut both = part(s, a.max(range.start), b.min(range.end));
        f(&mut both);
        add(both);
        at = at.max(b);
        add(part(s, a.max(range.end), b));
    }
    if at < range.end {
        let mut rest = Span::new(at..range.end);
        f(&mut rest);
        add(rest);
    }
    out.sort_by_key(|s| s.range.start);
    *spans = out;
}

impl Ui {
    /// Body text that wraps.
    pub fn label(&mut self, text: impl Into<Arc<str>>) {
        Label::new(text).show(self);
    }
    /// Quieter body text for explanations.
    pub fn secondary(&mut self, text: impl Into<Arc<str>>) {
        Label::new(text).tone(Tone::Secondary).show(self);
    }
    /// Small print.
    pub fn caption(&mut self, text: impl Into<Arc<str>>) {
        let f = self.theme().caption.clone();
        Label::new(text).font(f).tone(Tone::Secondary).show(self);
    }
    /// Title of a panel or section.
    pub fn heading(&mut self, text: impl Into<Arc<str>>) {
        let f = self.theme().title2.clone();
        Label::new(text).font(f).role(Role::Heading).show(self);
    }
    /// Title of a card or group.
    pub fn subheading(&mut self, text: impl Into<Arc<str>>) {
        let f = self.theme().title3.clone();
        Label::new(text).font(f).role(Role::Heading).show(self);
    }
    /// The biggest title.
    pub fn title(&mut self, text: impl Into<Arc<str>>) {
        let f = self.theme().large_title.clone();
        Label::new(text).font(f).role(Role::Heading).show(self);
    }
    /// Fixed-width text.
    pub fn code(&mut self, text: impl Into<Arc<str>>) {
        let f = self.theme().mono.clone();
        Label::new(text).font(f).show(self);
    }
    /// Width follows the content; an empty stretchable gap pushes things apart.
    pub fn spacer(&mut self) {
        let id = self.make_id("spacer");
        self.leaf(crate::ui::Node::new(id, Style::row().grow(1.0)));
    }
    /// A fixed gap along both axes.
    pub fn space(&mut self, px: f32) {
        let id = self.make_id("space");
        self.leaf(crate::ui::Node::new(id, Style::row().size(px, px).shrink(0.0)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn marks_split_spans_and_keep_the_rest() {
        let bold = |r| Span { weight: Some(700), ..Span::new(r) };
        let look = |v: &[Span]| v.iter().map(|s| (s.range.clone(), s.weight.is_some(), s.underline)).collect::<Vec<_>>();
        let marked = |spans: &[Span], r| {
            let mut v = spans.to_vec();
            mark(&mut v, r, |s| s.underline = true);
            look(&v)
        };
        assert_eq!(marked(&[], 2..5), [(2..5, false, true)]);
        assert_eq!(marked(&[bold(0..10)], 2..5), [(0..2, true, false), (2..5, true, true), (5..10, true, false)]);
        assert_eq!(marked(&[bold(0..3), bold(6..9)], 2..7), [(0..2, true, false), (2..3, true, true), (3..6, false, true), (6..7, true, true), (7..9, true, false)]);
        assert_eq!(marked(&[bold(0..2), bold(8..9)], 4..6), [(0..2, true, false), (4..6, false, true), (8..9, true, false)]);
        assert_eq!(marked(&[bold(3..4)], 0..9), [(0..3, false, true), (3..4, true, true), (4..9, false, true)]);
    }
}
