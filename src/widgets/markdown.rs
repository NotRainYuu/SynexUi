//! Shows Markdown.

use super::list::row_scale;
use super::selection::{self, Piece};
use super::{Button, ImageView, Label, ScrollArea, Tone, styled, tray};
use crate::color::{Color, Fill};
use crate::geom::{Edges, Radii, Rect, Vec2, rect};
use crate::icons;
use crate::id::Id;
use crate::image_data::Image;
use crate::markdown::{Block, Item, Token, Words, parse};
use crate::style::{Align, Len, Style, Styled};
use crate::text::{Span, TextAlign, TextSpec, TextStyle};
use crate::ui::{Node, Role, Ui};
use std::path::{Component, Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;

/// A text with Markdown: headings, **bold**, *italic*, ~~struck through~~, `code`, links, lists
/// in lists, tasks, quotes, tables, pictures and blocks of code with colours and a button to
/// copy them.
///
/// All of it can be selected and copied, see [`Selectable`](super::Selectable). A text that is
/// still growing, such as the answer of an assistant, can be shown while it arrives. It is as
/// high as its content; put it into a [`ScrollArea`] if that may be more than fits.
///
/// Web addresses open in the browser. Any other link is returned when it is clicked, so that
/// `[settings](page:settings)` can lead to a place in the app:
///
/// ```no_run
/// # use synex_ui::prelude::*;
/// # fn demo(ui: &mut Ui, page: &mut String) {
/// let text = "## 更新说明\n- **更快**：启动只要 0.2 秒\n- 见[设置](page:settings)";
/// if let Some(link) = Markdown::new(text).show(ui) {
///     *page = link.to_string();
/// }
/// # }
/// ```
///
/// HTML is shown as text and formulas are not drawn. Nothing is loaded from the internet:
/// pictures come from [`folder`](Markdown::folder) or [`images`](Markdown::images), and others
/// are shown as a link.
pub struct Markdown<'a> {
    text: Arc<str>,
    breaks: bool,
    selectable: bool,
    opens: bool,
    size: Option<f32>,
    folder: Option<PathBuf>,
    images: Option<Box<dyn Fn(&str) -> Option<Image> + 'a>>,
    id: Option<Id>,
    style: Style,
}
styled!(Markdown<'_>);

#[derive(Clone, Default)]
struct Read {
    text: Arc<str>,
    breaks: bool,
    blocks: Rc<Vec<Block>>,
}

/// From this many blocks on, only those in view are built.
const MANY: usize = 40;

/// What is known about the blocks of a long text.
#[derive(Default)]
struct Kept {
    blocks: Rc<Vec<Block>>,
    /// Size of the text, of a pixel and of the theme, and width: what the heights depend on.
    key: (f32, f32, f32, f32),
    /// Guessed until it was built once.
    heights: Vec<f32>,
    known: Vec<bool>,
    pieces: Vec<Option<Rc<[Rc<Piece>]>>>,
    /// Those of the last frame, and whether each took its own height.
    built: Vec<(usize, bool)>,
}

impl<'a> Markdown<'a> {
    pub fn new(text: impl Into<Arc<str>>) -> Self {
        Markdown { text: text.into(), breaks: false, selectable: true, opens: true, size: None, folder: None, images: None, id: None, style: Style::column() }
    }
    /// Size of the normal text; headings and distances follow. 14 in the themes of the library.
    pub fn text_size(mut self, px: f32) -> Self {
        self.size = Some(px).filter(|p| p.is_finite() && *p > 1.0);
        self
    }
    /// Every line break in the text is one on the screen, as in a chat. Otherwise it takes an
    /// empty line to begin a new paragraph.
    pub fn line_breaks(mut self) -> Self {
        self.breaks = true;
        self
    }
    /// `false`: the text cannot be selected, for example on a card that is clicked as a whole.
    pub fn selectable(mut self, on: bool) -> Self {
        self.selectable = on;
        self
    }
    /// `false`: also return web addresses instead of opening them.
    pub fn open_links(mut self, on: bool) -> Self {
        self.opens = on;
        self
    }
    /// Where the files of pictures are, `![](chart.png)`. Only files inside of it are shown.
    pub fn folder(mut self, path: impl Into<PathBuf>) -> Self {
        self.folder = Some(path.into());
        self
    }
    /// Pictures by their address. It is asked in every frame, so keep them in a map.
    pub fn images(mut self, find: impl Fn(&str) -> Option<Image> + 'a) -> Self {
        self.images = Some(Box::new(find));
        self
    }
    pub fn id(mut self, id: Id) -> Self {
        self.id = Some(id);
        self
    }

    /// Returns the address of a link that was clicked and that the library did not open.
    pub fn show(mut self, ui: &mut Ui) -> Option<Arc<str>> {
        crate::widgets::dressed!(self, ui, show());
        let id = self.id.unwrap_or_else(|| ui.make_id("markdown"));
        let blocks = ui.with_state(id, |r: &mut Read| {
            if r.text != self.text || r.breaks != self.breaks {
                *r = Read { blocks: Rc::new(parse(&self.text, self.breaks)), text: self.text.clone(), breaks: self.breaks };
            }
            r.blocks.clone()
        });
        let t = ui.theme();
        let size = self.size.unwrap_or(t.body.size);
        let hue = |dark, light| t.ink(Color::hex(if t.is_dark() { dark } else { light }));
        let mut page = Page {
            size,
            k: size / 14.0,
            scale: row_scale(ui),
            quoted: false,
            colors: [hue(0xFF7AB2, 0xAD3DA4), hue(0x9BE08A, 0x2E7D32), hue(0xF0C674, 0x9A5B00), t.text_tertiary, hue(0x7FB8FF, 0x1F5FBF)],
            folder: self.folder.as_deref(),
            images: self.images.as_deref(),
            clicked: None,
        };
        let own = self.selectable && selection::begin(ui, id);
        // Without this, texts would join the area around it.
        let around = if self.selectable { None } else { ui.select.take() };
        let gap = 11.0 * page.k;
        let inner = id.with("in");
        ui.add(Node::new(id, self.style.min_width(0.0)), |ui| {
            ui.add(Node::new(inner, Style::column().gap(gap).min_width(0.0)), |ui| {
                if blocks.len() < MANY { page.blocks(ui, inner, &blocks, 0) } else { page.long(ui, inner, &blocks, gap) }
            });
        });
        if own {
            selection::end(ui);
        }
        if !self.selectable {
            ui.select = around;
        }
        let clicked = page.clicked?;
        if self.opens && tray::is_web(&clicked) {
            ui.open_url(&*clicked);
            return None;
        }
        Some(clicked)
    }
}

impl Ui {
    /// A text with Markdown, see [`Markdown`]. Returns the link that was clicked, unless it is a
    /// web address, which opens in the browser.
    pub fn markdown(&mut self, text: impl Into<Arc<str>>) -> Option<Arc<str>> {
        Markdown::new(text).show(self)
    }
}

struct Page<'a> {
    size: f32,
    /// How much larger everything is than usual.
    k: f32,
    /// The scale of the theme, for what does not depend on the size of the text.
    scale: f32,
    quoted: bool,
    /// By [`Token`].
    colors: [Color; 5],
    folder: Option<&'a Path>,
    images: Option<&'a (dyn Fn(&str) -> Option<Image> + 'a)>,
    clicked: Option<Arc<str>>,
}

/// Height of a line of normal text, as a multiple of its size.
const LINE: f32 = 1.6;

impl Page<'_> {
    fn font(&self) -> TextStyle {
        TextStyle::new(self.size, 400).line_height(LINE)
    }
    fn heading(&self, level: u8) -> TextStyle {
        let (size, weight, line) = [(24.0, 700, 1.3), (20.0, 700, 1.3), (17.0, 600, 1.35), (15.0, 600, 1.4), (14.0, 600, 1.45), (13.0, 600, 1.45)][level.clamp(1, 6) as usize - 1];
        TextStyle::new(size * self.k, weight).line_height(line)
    }

    fn blocks(&mut self, ui: &mut Ui, id: Id, blocks: &[Block], depth: usize) {
        for (i, b) in blocks.iter().enumerate() {
            self.block(ui, id.with(i), b, i == 0, depth);
        }
    }

    /// Many blocks below each other, of which only those in view are built. The others are
    /// measured little by little; until then their height is a guess.
    fn long(&mut self, ui: &mut Ui, id: Id, blocks: &Rc<Vec<Block>>, gap: f32) {
        let mut s = ui.with_state(id, |s: &mut Kept| std::mem::take(s));
        let place = |i: usize| id.with(("block", i));
        if !Rc::ptr_eq(&s.blocks, blocks) {
            // A text that grows keeps what is known about its beginning.
            let same = s.blocks.iter().zip(blocks.iter()).take_while(|(a, b)| a == b).count();
            s.heights.truncate(same);
            s.known.truncate(same);
            s.pieces.truncate(same);
            s.built.retain(|b| b.0 < same);
            s.blocks = blocks.clone();
        }
        let at = ui.rect_of(id).unwrap_or(Rect::from_min_size(Vec2::ZERO, ui.window_size()));
        let key = (self.size, ui.scale_factor(), self.scale, at.w);
        if s.key != key {
            s.known.fill(false);
            s.key = key;
        }
        for b in &blocks[s.heights.len()..] {
            s.heights.push(self.guess(b, at.w));
            s.known.push(false);
            s.pieces.push(None);
        }
        // The area that scrolls it, and where the text begins in there.
        let area = ui.ancestors(id).find(|a| ui.hidden_in(*a).y > 0.5);
        let view = area.and_then(|a| ui.rect_of(a)).unwrap_or(Rect::from_min_size(Vec2::ZERO, ui.window_size()));
        let origin = at.y - view.y + area.map_or(0.0, |a| ui.scroll_offset(a).y);
        // What was wrong above the view must not move what is in it.
        let (mut y, mut above, mut in_view, mut below) = (at.y - view.y, 0.0f32, 0.0f32, 0.0f32);
        let mut built = s.built.iter().peekable();
        for i in 0..blocks.len() {
            let before = s.heights[i];
            if let Some((_, own)) = built.next_if(|b| b.0 == i) {
                if let Some(h) = ui.exact_height(place(i).with("in")) {
                    let by = h - before;
                    if *own {
                        in_view += by;
                    } else if y + before <= 0.0 {
                        above += by;
                    } else {
                        below += by;
                    }
                    s.heights[i] = h;
                    s.known[i] = true;
                }
            }
            y += before + gap;
        }
        let mut now = 0.0;
        if let Some(a) = area {
            if above.abs() > 0.01 {
                ui.scroll_shift(a, above);
            }
            if in_view.abs().max(below.abs()) > 0.01 {
                ui.scroll_grow(a, in_view, below);
            }
            now = ui.scroll_now(a).y;
        }
        let top = now - origin;
        let near = (view.h * 0.5).max(300.0);
        // The keyboard stays where it is.
        let focus: Vec<Id> = ui.focused().map(|f| ui.ancestors(f).collect()).unwrap_or_default();
        s.built.clear();
        // About a page of text in each frame.
        let mut budget = 6000isize;
        let (mut y, mut skipped, mut rest) = (0.0, None::<f32>, false);
        let space = |ui: &mut Ui, i: usize, h: Option<f32>| {
            if let Some(h) = h {
                ui.leaf(Node::new(id.with(("space", i)), Style::row().height(h).shrink(0.0)));
            }
        };
        for (i, b) in blocks.iter().enumerate() {
            let h = s.heights[i];
            let seen = y + h >= top && y <= top + view.h;
            let close = y + h >= top - near && y <= top + view.h + near;
            y += h + gap;
            let measure = !s.known[i] && budget > 0;
            rest |= !s.known[i] && !measure;
            if !close && !measure && !focus.contains(&place(i)) {
                skipped = Some(skipped.map_or(h, |s| s + gap + h));
                ui.pass_pieces(s.pieces[i].as_deref().unwrap_or(&[]));
                continue;
            }
            space(ui, i, skipped.take());
            if measure {
                budget -= weight(b) as isize;
            }
            // Otherwise it gets the height that is expected of it, so that nothing moves.
            let own = seen && !s.known[i];
            let style = Style::column().shrink(0.0).min_width(0.0);
            let from = ui.piece_count();
            ui.add(Node::new(place(i), if own { style } else { style.height(h) }), |ui| {
                let inner = Style::column().shrink(0.0).min_width(0.0);
                ui.add(Node::new(place(i).with("in"), inner), |ui| self.block(ui, id.with(i), b, i == 0, 0));
            });
            if s.pieces[i].is_none() && ui.select.is_some() {
                s.pieces[i] = Some(ui.pieces_since(from));
            }
            s.built.push((i, own));
        }
        space(ui, blocks.len(), skipped);
        if rest {
            ui.request_repaint();
        }
        ui.set_state(id, s);
    }

    /// About how high a block is.
    fn guess(&self, b: &Block, width: f32) -> f32 {
        let (line, s) = (self.size * LINE, self.scale);
        let text = |w: &Words, size: f32| {
            let wide: f32 = w.text.chars().map(|c| if c.is_ascii() { 0.52 } else { 1.0 }).sum::<f32>() * size;
            (wide / width.max(40.0)).ceil().max(1.0)
        };
        let list = |all: &[Block], gap: f32| all.iter().map(|b| self.guess(b, width - 22.0 * self.k) + gap).sum::<f32>() - gap;
        match b {
            Block::Heading(n, w) => {
                let f = self.heading(*n);
                text(w, f.size) * f.size * f.line_height + 8.0 * self.k
            }
            Block::Paragraph(w) => text(w, self.size) * line,
            Block::Code { lang, text, .. } => text.lines().count().max(1) as f32 * 19.5 * self.k + if lang.is_empty() { 23.0 } else { 43.0 } * s,
            Block::Quote(b) => list(b, 8.0 * self.k),
            Block::List { items, tight, .. } => items.iter().map(|i| list(&i.blocks, 5.0 * s) + if *tight { 5.0 } else { 11.0 } * self.k).sum(),
            Block::Table { rows, .. } => rows.len() as f32 * (line + 13.0 * self.k),
            Block::Picture { .. } => 200.0 * s,
            Block::Rule => 11.0 * s,
        }
    }

    fn block(&mut self, ui: &mut Ui, id: Id, b: &Block, first: bool, depth: usize) {
        match b {
            Block::Heading(n, w) => {
                let above = if first { 0.0 } else { [10.0, 9.0, 6.0, 3.0, 0.0, 0.0][n.clamp(&1, &6).to_owned() as usize - 1] * self.k };
                let l = Label::new(w.text.clone()).font(self.heading(*n)).role(Role::Heading).margin(Edges::new(0.0, above, 0.0, 0.0));
                self.words(ui, id, w, if *n == 6 { l.tone(Tone::Secondary) } else { l });
            }
            Block::Paragraph(w) => {
                let l = Label::new(w.text.clone()).font(self.font());
                self.words(ui, id, w, if self.quoted { l.tone(Tone::Secondary) } else { l });
            }
            Block::Code { lang, text, tokens } => self.code(ui, id, lang, text, tokens),
            Block::Quote(inner) => {
                let (k, s, bar) = (self.k, self.scale, ui.theme().accent.fade(0.65));
                let style = Style::column().gap(8.0 * k).padding(Edges::new(15.0 * k, 2.0 * k, 0.0, 2.0 * k)).min_width(0.0);
                let node = Node::new(id, style).paint(move |p, r| p.rect(rect(r.x, r.y, 3.0 * s, r.h), Radii::PILL, bar));
                let before = std::mem::replace(&mut self.quoted, true);
                ui.add(node, |ui| self.blocks(ui, id.with("in"), inner, depth));
                self.quoted = before;
            }
            Block::List { start, tight, items } => self.list(ui, id, *start, *tight, items, depth),
            Block::Table { align, rows } => self.table(ui, id, align, rows),
            Block::Picture { url, alt } => self.picture(ui, id, url, alt),
            Block::Rule => {
                let c = ui.theme().separator;
                let style = Style::row().height(1.0).margin(Edges::xy(0.0, 5.0 * self.k)).shrink(0.0);
                ui.leaf(Node::new(id, style).paint(move |p, r| p.rect(r, 0.0, c)));
            }
        }
    }

    fn words(&mut self, ui: &mut Ui, id: Id, w: &Words, l: Label) {
        let (spans, patches) = looks(w);
        let mut l = l.spans(spans).patches(patches).id(id).min_width(0.0);
        for (r, look) in &w.looks {
            if let Some(url) = &look.link {
                l = l.link_on(r.clone(), url);
            }
        }
        if let Some(url) = l.show_links(ui) {
            self.clicked = Some(url);
        }
    }

    fn list(&mut self, ui: &mut Ui, id: Id, start: Option<u64>, tight: bool, items: &[Item], depth: usize) {
        let (k, scale) = (self.k, self.scale);
        let font = self.font();
        let number = |i: usize| start.map(|n| format!("{}.", n.saturating_add(i as u64)));
        let mut wide = 14.0 * k;
        if start.is_some() {
            // The first and the last can have different numbers of digits.
            for n in [number(0), number(items.len().saturating_sub(1))].into_iter().flatten() {
                wide = wide.max(ui.text_system().layout(&TextSpec::new(n, font.clone()), None).size.x.ceil() + 1.0);
            }
        }
        let t = ui.theme();
        let (quiet, ink, on, fill, edge) = (t.text_secondary, t.accent, t.on_accent, t.well, t.outline);
        ui.add(Node::new(id, Style::column().gap(if tight { 5.0 } else { 11.0 } * k).min_width(0.0)), |ui| {
            for (i, item) in items.iter().enumerate() {
                let id = id.with(i);
                let line = match item.blocks.first() {
                    Some(Block::Heading(n, _)) => {
                        let f = self.heading(*n);
                        f.size * f.line_height
                    }
                    _ => font.size * font.line_height,
                };
                let label = number(i);
                let sign = match (item.done, &label) {
                    (Some(d), _) => (if d { "- [x] " } else { "- [ ] " }).to_string(),
                    (_, Some(n)) => format!("{n} "),
                    _ => "- ".to_string(),
                };
                ui.copy_before("  ".repeat(depth) + &sign);
                ui.add(Node::new(id, Style::row().align(Align::Start).gap(8.0 * k).min_width(0.0)), |ui| {
                    let (done, spec) = (item.done, label.map(|n| TextSpec::new(n, font.clone())));
                    ui.leaf(Node::new(id.with("mark"), Style::row().size(wide, line).shrink(0.0)).paint(move |p, r| {
                        let c = r.center();
                        if let Some(done) = done {
                            let b = rect(r.right() - 15.0 * k, c.y - 7.5 * k, 15.0 * k, 15.0 * k);
                            if done {
                                p.rect(b, 4.5 * k, ink);
                                p.icon(icons::CHECK, b.expand(-1.5 * k), on);
                            } else {
                                p.rect(b, 4.5 * k, fill);
                                p.stroke(b, 4.5 * k, 1.2, edge);
                            }
                        } else if let Some(spec) = &spec {
                            let l = p.layout_text(spec, None);
                            p.text(&l, crate::geom::vec2(r.right() - l.size.x, c.y - l.size.y * 0.5), quiet);
                        } else {
                            let s = 5.0 * k;
                            let b = rect(r.right() - 4.0 * k - s, c.y - s * 0.5, s, s);
                            match depth % 3 {
                                0 => p.rect(b, Radii::PILL, quiet),
                                1 => p.stroke(b, Radii::PILL, 1.2 * k, quiet),
                                _ => p.rect(b, 1.0 * scale, quiet),
                            }
                        }
                    }));
                    let style = Style::column().gap(if tight { 5.0 } else { 9.0 } * k).grow(1.0).shrink(1.0).min_width(0.0);
                    // An empty one still takes a line.
                    ui.add(Node::new(id.with("text"), style.min_height(line)), |ui| self.blocks(ui, id.with("in"), &item.blocks, depth + 1));
                });
            }
        });
        ui.copy_before("");
    }

    fn code(&mut self, ui: &mut Ui, id: Id, lang: &Arc<str>, text: &Arc<str>, tokens: &[(std::ops::Range<usize>, Token)]) {
        let (k, s) = (self.k, self.scale);
        let t = ui.theme();
        let (fill, edge, radius) = (t.well, t.separator, t.radius_md);
        let node = Node::new(id, Style::column().min_width(0.0)).paint(move |p, r| {
            p.rect(r, radius, fill);
            p.stroke(r, radius, 1.0 / p.scale_factor(), Fill::vertical(edge.fade(0.4), edge.fade(1.3)));
        });
        let font = TextStyle { size: 13.0 * k, ..t.mono.clone() };
        let spans = tokens.iter().map(|(r, t)| Span { color: Some(self.colors[*t as usize]), ..Span::new(r.clone()) }).collect();
        ui.add(node, |ui| {
            let named = !lang.is_empty();
            if named {
                ui.add(Node::new(id.with("head"), Style::row().padding(Edges::new(14.0 * s, 5.0 * s, 6.0 * s, 0.0))), |ui| {
                    let around = ui.select.take();
                    Label::new(lang.clone()).font(ui.theme().caption.clone()).tone(Tone::Secondary).ellipsis().id(id.with("lang")).grow(1.0).show(ui);
                    ui.select = around;
                    copy_button(ui, id, text);
                });
            }
            let body = |ui: &mut Ui| {
                let edges = Edges::new(14.0 * s, if named { 3.0 } else { 11.0 } * s, 14.0 * s, 12.0 * s);
                ScrollArea::horizontal().sideways_only().radius(radius).id(id.with("scroll")).label("Code").min_width(0.0).content(|s| s.padding(edges)).show(ui, |ui| {
                    Label::new(text.clone()).font(font).spans(spans).no_wrap().id(id.with("code")).show(ui);
                });
            };
            if named {
                body(ui);
            } else {
                ui.add(Node::new(id.with("body"), Style::row().align(Align::Start).min_width(0.0)), |ui| {
                    ui.add(Node::new(id.with("side"), Style::column().grow(1.0).shrink(1.0).min_width(0.0)), body);
                    ui.add(Node::new(id.with("head"), Style::row().padding(Edges::new(0.0, 5.0 * s, 6.0 * s, 5.0 * s)).shrink(0.0)), |ui| copy_button(ui, id, text));
                });
            }
        });
    }

    fn table(&mut self, ui: &mut Ui, id: Id, align: &[TextAlign], rows: &[Vec<Words>]) {
        let k = self.k;
        let pad = 11.0 * k;
        let fonts = [TextStyle { weight: 600, ..self.font() }, self.font()];
        let font = |row: usize| fonts[row.min(1)].clone();
        let mut widths = vec![0.0f32; align.len()];
        for (n, row) in rows.iter().enumerate() {
            for (w, c) in widths.iter_mut().zip(row) {
                let mut spec = TextSpec::new(c.text.clone(), font(n));
                spec.spans = looks(c).0;
                *w = w.max(ui.text_system().layout(&spec, None).size.x.ceil() + 2.0 * pad + 1.0);
            }
        }
        // Long cells wrap. When not even that is enough, the table scrolls sideways.
        let least: f32 = widths.iter().map(|w| w.min(76.0 * k)).sum();
        let tight = ui.rect_of(id).is_some_and(|r| r.w > 0.0 && r.w < least);
        let t = ui.theme();
        let (fill, edge, radius) = (t.well, t.separator, t.radius_sm);
        let more = rows.len() > 1;
        let mut body = |ui: &mut Ui| {
            let mut style = Style::column().align_self(Align::Start).max_width(Len::FULL).min_width(0.0);
            if tight {
                style = Style::column().width(widths.iter().map(|w| w.min(240.0 * k)).sum::<f32>()).shrink(0.0);
            }
            let node = Node::new(id.with("table"), style).paint(move |p, r| {
                p.rect(r, radius, fill.fade(0.55));
                p.stroke(r, radius, 1.0 / p.scale_factor(), edge);
            });
            ui.add(node, |ui| {
                for (n, row) in rows.iter().enumerate() {
                    let rid = id.with(("row", n));
                    let node = Node::new(rid, Style::row().align(Align::Stretch).min_width(0.0)).paint(move |p, r| {
                        if n == 0 {
                            p.rect(r, if more { Radii::top(radius) } else { Radii::all(radius) }, fill);
                        } else {
                            p.rect(rect(r.x, r.y, r.w, 1.0 / p.scale_factor()), 0.0, edge);
                        }
                    });
                    ui.add(node, |ui| {
                        for (c, w) in row.iter().enumerate() {
                            ui.copy_beside(c > 0);
                            let cid = rid.with(c);
                            let style = Style::column().width(widths[c]).min_width(widths[c].min(76.0 * k)).shrink(1.0).padding(Edges::xy(pad, 6.5 * k));
                            ui.add(Node::new(cid.with("cell"), style), |ui| {
                                let l = Label::new(w.text.clone()).font(font(n)).text_align(align[c]);
                                self.words(ui, cid, w, if self.quoted { l.tone(Tone::Secondary) } else { l });
                            });
                        }
                    });
                }
            });
        };
        ui.add(Node::new(id, Style::column().min_width(0.0)), |ui| {
            if tight {
                ScrollArea::horizontal().sideways_only().radius(radius).id(id.with("scroll")).label("Table").min_width(0.0).show(ui, body);
            } else {
                body(ui);
            }
        });
    }

    fn picture(&mut self, ui: &mut Ui, id: Id, url: &Arc<str>, alt: &Arc<str>) {
        let view = match (self.images.and_then(|f| f(url)), self.folder.and_then(|f| inside(f, url))) {
            (Some(i), _) => Some(ImageView::new(&i).max_width(i.size().x.max(1.0))),
            (_, Some(path)) => {
                let wide = ui.view_size(id).map_or(Len::FULL, |s| Len::Px(s.x.max(1.0)));
                Some(ImageView::file(path).max_width(wide))
            }
            _ => None,
        };
        if let Some(v) = view {
            // As wide as there is room, but not larger than it is.
            let v = v.label(if alt.is_empty() { "Image".into() } else { alt.clone() }).id(id).width(Len::FULL);
            return ui.add(Node::new(id.with("frame"), Style::column().min_width(0.0)), |ui| _ = v.show(ui));
        }
        let (fill, quiet, k) = (ui.theme().fill, ui.theme().text_secondary, self.k);
        let style = Style::row().gap(8.0 * k).padding(Edges::xy(11.0 * k, 7.0 * k)).align_self(Align::Start).min_width(0.0).max_width(Len::FULL);
        ui.add(Node::new(id.with("frame"), style).paint(move |p, r| p.rect(r, 9.0 * k, fill)), |ui| {
            let mark = Style::row().size(16.0 * k, 16.0 * k).shrink(0.0);
            ui.leaf(Node::new(id.with("icon"), mark).paint(move |p, r| p.icon(icons::IMAGE, r, quiet)));
            let text = if alt.is_empty() { url.clone() } else { alt.clone() };
            let l = Label::new(text.clone()).font(TextStyle { size: 13.0 * k, ..self.font() }).ellipsis().id(id).min_width(0.0);
            if let Some(url) = l.link(0..text.len(), url.clone()).show_links(ui) {
                self.clicked = Some(url);
            }
        });
    }
}

/// A file in the folder, unless the address leads out of it.
fn inside(folder: &Path, url: &str) -> Option<PathBuf> {
    let path = Path::new(url.strip_prefix("./").unwrap_or(url));
    let good = !url.is_empty() && !url.contains(':') && path.components().all(|c| matches!(c, Component::Normal(_) | Component::CurDir));
    good.then(|| folder.join(path))
}

/// How the parts of a text look, and where there is code.
fn looks(w: &Words) -> (Vec<Span>, Vec<std::ops::Range<usize>>) {
    let mut spans = Vec::with_capacity(w.looks.len());
    let mut patches = Vec::new();
    for (r, l) in &w.looks {
        spans.push(Span { weight: l.bold.then_some(650), italic: l.italic, mono: l.code, strike: l.strike, ..Span::new(r.clone()) });
        if l.code {
            patches.push(r.clone());
        }
    }
    (spans, patches)
}

/// About how much work a block is to build.
fn weight(b: &Block) -> usize {
    40 + match b {
        Block::Heading(_, w) | Block::Paragraph(w) => w.text.len(),
        Block::Code { text, .. } => text.len(),
        Block::Quote(b) => b.iter().map(weight).sum(),
        Block::List { items, .. } => items.iter().flat_map(|i| &i.blocks).map(weight).sum(),
        Block::Table { rows, .. } => rows.iter().flatten().map(|c| c.text.len() + 40).sum(),
        Block::Picture { .. } | Block::Rule => 0,
    }
}

fn copy_button(ui: &mut Ui, id: Id, text: &Arc<str>) {
    let bid = id.with("copy");
    let since: Option<f64> = ui.state(bid);
    let left = since.map_or(0.0, |at| 1.4 - (ui.time() - at));
    let done = left > 0.0;
    if done {
        ui.request_repaint_after(left as f32);
    }
    let name = ui.tr(if done { "Copied" } else { "Copy" });
    let b = Button::icon_only(if done { icons::CHECK } else { icons::COPY }, name.clone()).plain().small().id(bid);
    if b.show(ui).tooltip(ui, name).clicked() {
        ui.copy_text(text.to_string());
        ui.set_state(bid, Some(ui.time()));
    }
}
