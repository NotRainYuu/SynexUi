//! Text: shaping and wrapping (cosmic-text), caret geometry, and the glyph atlas.

use crate::atlas::{Atlas, AtlasSlot};
use crate::color::Color;
use crate::geom::{Rect, Vec2, rect, vec2};
use crate::icons::Icon;
use crate::id::QuickMap;
use cosmic_text::{
    Attrs, Buffer, CacheKey, Family, FontSystem, LetterSpacing, Metrics, Shaping, SwashCache, SwashContent, Weight, Wrap,
    fontdb,
};
use std::collections::HashMap;
use std::ops::Range;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::thread::JoinHandle;

#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub enum FontFamily {
    /// The system interface font.
    #[default]
    Ui,
    /// Fixed width, for code and numbers in columns.
    Mono,
    Named(Arc<str>),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum TextAlign {
    #[default]
    Start,
    Center,
    End,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TextStyle {
    pub size: f32,
    /// 100 (thin) to 900 (black).
    pub weight: u16,
    pub italic: bool,
    pub family: FontFamily,
    /// Line height as a multiple of `size`.
    pub line_height: f32,
    /// Extra space between letters, in em.
    pub letter_spacing: f32,
}

impl TextStyle {
    pub const fn new(size: f32, weight: u16) -> Self {
        TextStyle { size, weight, italic: false, family: FontFamily::Ui, line_height: 1.4, letter_spacing: 0.0 }
    }
    pub fn mono(mut self) -> Self {
        self.family = FontFamily::Mono;
        self
    }
    pub fn italic(mut self) -> Self {
        self.italic = true;
        self
    }
    pub fn size(mut self, s: f32) -> Self {
        self.size = s;
        self
    }
    pub fn weight(mut self, w: u16) -> Self {
        self.weight = w;
        self
    }
    pub fn line_height(mut self, l: f32) -> Self {
        self.line_height = l;
        self
    }
    pub fn letter_spacing(mut self, l: f32) -> Self {
        self.letter_spacing = l;
        self
    }
}
impl Default for TextStyle {
    fn default() -> Self {
        TextStyle::new(14.0, 400)
    }
}

/// Overrides for part of a text. `range` is in bytes and must lie on character boundaries.
#[derive(Clone, Debug, PartialEq)]
pub struct Span {
    pub range: Range<usize>,
    pub color: Option<Color>,
    pub weight: Option<u16>,
    pub italic: bool,
    pub mono: bool,
    pub underline: bool,
    /// A line through the text.
    pub strike: bool,
}

impl Span {
    pub fn new(range: Range<usize>) -> Self {
        Span { range, color: None, weight: None, italic: false, mono: false, underline: false, strike: false }
    }
}

/// Everything that decides how a piece of text is laid out.
#[derive(Clone, Debug, PartialEq)]
pub struct TextSpec {
    pub text: Arc<str>,
    pub style: TextStyle,
    pub align: TextAlign,
    /// Break lines at the available width.
    pub wrap: bool,
    /// Cut off after this many lines and end with an ellipsis.
    pub max_lines: Option<usize>,
    pub spans: Vec<Span>,
}

impl TextSpec {
    pub fn new(text: impl Into<Arc<str>>, style: TextStyle) -> Self {
        TextSpec { text: text.into(), style, align: TextAlign::Start, wrap: false, max_lines: None, spans: Vec::new() }
    }
    pub fn wrap(mut self) -> Self {
        self.wrap = true;
        self
    }
    pub fn align(mut self, a: TextAlign) -> Self {
        self.align = a;
        self
    }
    /// Stay on one line and end with `…` when there is not enough room.
    pub fn ellipsis(mut self) -> Self {
        self.max_lines = Some(1);
        self
    }
}

/// One glyph, positioned relative to the top-left of the layout.
#[derive(Clone, Debug)]
pub(crate) struct Glyph {
    pub key: CacheKey,
    /// Baseline origin in logical pixels.
    pub pos: Vec2,
    pub font_size: f32,
    pub color: Option<Color>,
}

/// A caret stop: a byte index and its x position on a line.
#[derive(Clone, Copy, Debug)]
struct Stop {
    index: usize,
    x: f32,
}

#[derive(Clone, Debug)]
struct Line {
    top: f32,
    height: f32,
    range: Range<usize>,
    /// Sorted by x.
    stops: Vec<Stop>,
}

/// Laid-out text. Byte indices refer to the original string.
#[derive(Clone, Debug)]
pub struct TextLayout {
    pub size: Vec2,
    pub(crate) glyphs: Vec<Glyph>,
    pub(crate) underlines: Vec<(Rect, Option<Color>)>,
    lines: Vec<Line>,
    pub truncated: bool,
    /// Some line runs from right to left, and so starts at the far end of the room.
    rtl: bool,
}

impl TextLayout {
    pub fn line_count(&self) -> usize {
        self.lines.len()
    }
    pub fn line_height(&self) -> f32 {
        self.lines.first().map_or(0.0, |l| l.height)
    }
    fn line_of(&self, index: usize) -> usize {
        self.lines
            .iter()
            // At a soft wrap both lines contain the index; the later one wins.
            .rposition(|l| l.range.start <= index && index <= l.range.end)
            .unwrap_or(0)
    }
    /// Caret rectangle (zero width) for a byte index.
    pub fn caret(&self, index: usize) -> Rect {
        let Some(line) = self.lines.get(self.line_of(index)) else { return Rect::ZERO };
        // Between stops (inside a cluster) snap to the closest earlier one.
        let x = line
            .stops
            .iter()
            .filter(|s| s.index <= index)
            .max_by_key(|s| s.index)
            .or(line.stops.first())
            .map_or(0.0, |s| s.x);
        rect(x, line.top, 0.0, line.height)
    }
    /// The byte index closest to a position.
    pub fn hit(&self, p: Vec2) -> usize {
        let i = self.lines.iter().position(|l| p.y < l.top + l.height).unwrap_or(self.lines.len().saturating_sub(1));
        self.lines.get(i).map_or(0, |l| Self::closest(l, p.x))
    }
    fn closest(line: &Line, x: f32) -> usize {
        line.stops
            .iter()
            .min_by(|a, b| (a.x - x).abs().total_cmp(&(b.x - x).abs()))
            .map_or(line.range.start, |s| s.index)
    }
    /// Start of the character below a position, where [`hit`](TextLayout::hit) may give its end.
    pub(crate) fn under(&self, p: Vec2) -> usize {
        let i = self.lines.iter().position(|l| p.y < l.top + l.height).unwrap_or(self.lines.len().saturating_sub(1));
        let Some(l) = self.lines.get(i) else { return 0 };
        // Stops are sorted by x. In text from right to left characters begin on the right.
        l.stops.iter().rev().find(|s| s.x <= p.x).or(l.stops.first()).map_or(l.range.start, |s| s.index)
    }
    /// The last place a caret can be.
    pub(crate) fn last_index(&self) -> usize {
        self.lines.last().map_or(0, |l| l.range.end)
    }
    /// Index one line up (`-1`) or down (`1`) at horizontal position `x`.
    /// Moving past the first or last line goes to the start or end of the text.
    pub fn move_line(&self, index: usize, dir: i32, x: f32) -> usize {
        let i = self.line_of(index) as i32 + dir;
        if i < 0 {
            return 0;
        }
        match self.lines.get(i as usize) {
            Some(l) => Self::closest(l, x),
            None => self.lines.last().map_or(0, |l| l.range.end),
        }
    }
    /// Byte range of the visual line containing `index`.
    pub fn line_range(&self, index: usize) -> Range<usize> {
        self.lines.get(self.line_of(index)).map_or(0..0, |l| l.range.clone())
    }
    /// Highlight rectangles for a byte range.
    pub fn selection(&self, range: Range<usize>) -> Vec<Rect> {
        let mut out = Vec::new();
        if range.is_empty() {
            return out;
        }
        for (i, l) in self.lines.iter().enumerate() {
            let (a, b) = (range.start.max(l.range.start), range.end.min(l.range.end));
            let continues = range.end > l.range.end && i + 1 < self.lines.len();
            if a > b || (a == b && !continues) || range.start > l.range.end {
                continue;
            }
            let xs = l.stops.iter().filter(|s| s.index >= a && s.index <= b).map(|s| s.x);
            let (min, max) = xs.fold((f32::MAX, f32::MIN), |(lo, hi), x| (lo.min(x), hi.max(x)));
            if min > max {
                continue;
            }
            // A selected line break shows as a small tail.
            let tail = if continues { l.height * 0.25 } else { 0.0 };
            out.push(rect(min, l.top, max - min + tail, l.height));
        }
        out
    }
}

#[derive(Clone, PartialEq, Eq, Hash)]
struct LayoutKey {
    text: Arc<str>,
    size: u32,
    weight: u16,
    italic: bool,
    family: FontFamily,
    line_height: u32,
    spacing: u32,
    align: TextAlign,
    wrap: bool,
    max_lines: usize,
    spans: u64,
    width: u32,
}

pub(crate) enum GlyphImage {
    Mask(AtlasSlot),
    Color(AtlasSlot),
}

/// The system fonts. Unlike [`TextSystem`] this can be loaded on another thread.
pub(crate) struct Fonts {
    system: FontSystem,
    ui: String,
    mono: String,
    han_weights: Vec<u16>,
}

impl Fonts {
    pub fn load() -> Self {
        let mut fonts = FontSystem::new();
        // Whenever a weight is used for the first time, the text library looks into all font files.
        // Opening them takes a tenth of a second each time, so they stay open. They can still be
        // replaced and deleted, and only the parts that are looked at come into memory.
        let all: Vec<_> = fonts.db().faces().map(|f| f.id).collect();
        for id in all {
            // SAFETY: what the text library does as well with every font it draws.
            unsafe { fonts.db_mut().make_shared_face_data(id) };
        }
        let has = |db: &fontdb::Database, name: &str| {
            db.faces().any(|f| f.families.iter().any(|(n, _)| n.eq_ignore_ascii_case(name)))
        };
        let pick = |db: &fontdb::Database, names: &[&str]| {
            names.iter().find(|n| has(db, n)).map_or_else(|| names[0].to_string(), |n| n.to_string())
        };
        let ui = pick(
            fonts.db(),
            &["Segoe UI Variable Text", "Segoe UI Variable", "SF Pro Text", ".SF NS", "Helvetica Neue", "Segoe UI", "Inter", "Noto Sans", "DejaVu Sans"],
        );
        let mono = pick(
            fonts.db(),
            &["Cascadia Code", "Cascadia Mono", "SF Mono", "Menlo", "Consolas", "JetBrains Mono", "Noto Sans Mono", "DejaVu Sans Mono"],
        );
        fonts.db_mut().set_sans_serif_family(ui.clone());
        fonts.db_mut().set_monospace_family(mono.clone());
        let han = pick(fonts.db(), &["Microsoft YaHei UI", "PingFang SC", "Noto Sans CJK SC", "Noto Sans SC", "Source Han Sans SC"]);
        let of_han = |f: &&fontdb::FaceInfo| f.families.iter().any(|(n, _)| n.eq_ignore_ascii_case(&han));
        let mut han_weights: Vec<u16> = fonts.db().faces().filter(of_han).map(|f| f.weight.0).collect();
        han_weights.sort();
        han_weights.dedup();
        Fonts { system: fonts, ui, mono, han_weights }
    }
    /// Read the fonts most interfaces need, including those for Chinese and
    /// emoji, so that the first frame does not have to wait for them.
    pub fn warm(mut self) -> Self {
        let mut b = Buffer::new(&mut self.system, Metrics::new(14.0, 20.0));
        for weight in [400, 600, 700] {
            let attrs = Attrs::new().family(Family::Name(&self.ui)).weight(Weight(weight));
            b.set_text("Aa 液态玻璃 😀", &attrs, Shaping::Advanced, None);
            b.shape_until_scroll(&mut self.system, false);
        }
        self
    }
}

/// Loads the fonts on another thread while the window and the graphics card are opened.
pub(crate) struct FontLoader(JoinHandle<Fonts>);

impl FontLoader {
    pub fn start() -> Self {
        FontLoader(std::thread::spawn(|| Fonts::load().warm()))
    }
    pub fn finish(self) -> Fonts {
        self.0.join().unwrap_or_else(|_| Fonts::load())
    }
}

/// No two are equal, so that another [`TextSystem`] is told apart as well.
fn next_version() -> u64 {
    static LAST: AtomicU64 = AtomicU64::new(0);
    LAST.fetch_add(1, Ordering::Relaxed)
}

/// More than any window shows. With this many in the layout cache, only what was used lately stays.
const MANY_GLYPHS: usize = 100_000;

/// Fonts, layout cache and glyph atlases.
pub struct TextSystem {
    fonts: FontSystem,
    swash: SwashCache,
    ui_family: String,
    mono_family: String,
    /// Weights the font for Chinese comes in.
    han_weights: Vec<u16>,
    /// Font files of openings, and the names in them.
    given: Vec<(Arc<[u8]>, String)>,
    cache: HashMap<LayoutKey, (Rc<TextLayout>, u64)>,
    /// Glyphs in `cache`, and how many are too many.
    weight: usize,
    limit: usize,
    /// Another number whenever the fonts change, and with them the size of any text.
    pub(crate) version: u64,
    /// The frame in which everything was measured last. What was used in it stays in `cache`.
    measured: u64,
    glyphs: QuickMap<CacheKey, Option<(GlyphImage, Vec2)>>,
    icons: HashMap<(Icon, u32), AtlasSlot>,
    /// Glyph and icon coverage, one byte per pixel.
    pub(crate) mask: Atlas,
    /// Emoji, four bytes per pixel.
    pub(crate) color: Atlas,
    frame: u64,
    /// The frame that started with an empty atlas.
    emptied: u64,
}

impl Default for TextSystem {
    fn default() -> Self {
        Self::new()
    }
}

impl TextSystem {
    /// Loads the system fonts, which takes a moment. Create one and share it.
    pub fn new() -> Self {
        TextSystem::with_fonts(Fonts::load())
    }
    pub(crate) fn with_fonts(f: Fonts) -> Self {
        let Fonts { system: fonts, ui, mono, han_weights } = f;
        TextSystem {
            fonts,
            swash: SwashCache::new(),
            ui_family: ui,
            mono_family: mono,
            han_weights,
            given: Vec::new(),
            cache: HashMap::new(),
            weight: 0,
            limit: MANY_GLYPHS,
            version: next_version(),
            measured: 0,
            glyphs: QuickMap::default(),
            icons: HashMap::new(),
            mask: Atlas::new(1),
            color: Atlas::new(4),
            frame: 0,
            emptied: 0,
        }
    }

    /// Without fonts and textures, to hold the place of another one.
    pub(crate) fn empty() -> Self {
        let system = FontSystem::new_with_locale_and_db(String::new(), fontdb::Database::new());
        let f = Fonts { system, ui: String::new(), mono: String::new(), han_weights: Vec::new() };
        TextSystem { mask: Atlas::empty(), color: Atlas::empty(), ..TextSystem::with_fonts(f) }
    }

    /// Add a font file (TTF, OTF, TTC). Use it with [`FontFamily::Named`].
    pub fn load_font(&mut self, data: Vec<u8>) {
        self.fonts.db_mut().load_font_data(data);
        self.forget_layouts();
    }
    pub(crate) fn fonts(&mut self) -> &mut FontSystem {
        &mut self.fonts
    }
    /// Name of the font in this file. It is added when it is new.
    pub(crate) fn given_font(&mut self, data: &Arc<[u8]>) -> Option<String> {
        if let Some((_, name)) = self.given.iter().find(|(d, _)| Arc::ptr_eq(d, data)) {
            return Some(name.clone());
        }
        let ids = self.fonts.db_mut().load_font_source(fontdb::Source::Binary(Arc::new(data.clone())));
        let name = self.fonts.db().face(*ids.first()?)?.families.first()?.0.clone();
        self.given.push((data.clone(), name.clone()));
        self.forget_layouts();
        Some(name)
    }
    /// Replace the default interface font. Returns `false` if it is not installed.
    pub fn set_ui_family(&mut self, name: &str) -> bool {
        let found = self.fonts.db().faces().any(|f| f.families.iter().any(|(n, _)| n.eq_ignore_ascii_case(name)));
        if found {
            self.ui_family = name.to_string();
            self.fonts.db_mut().set_sans_serif_family(name);
            self.forget_layouts();
        }
        found
    }

    fn forget_layouts(&mut self) {
        self.cache.clear();
        self.version = next_version();
    }

    /// The textures are gone with the graphics device that had them.
    pub(crate) fn upload_again(&mut self) {
        self.mask.mark_all();
        self.color.mark_all();
    }

    pub(crate) fn begin_frame(&mut self) {
        self.frame += 1;
        let now = self.frame;
        // Long texts make a new entry for every width while a window is resized.
        if self.weight > self.limit {
            self.forget_unused(3);
        } else if now.is_multiple_of(120) {
            self.forget_unused(120);
        }
        // A full atlas is emptied between frames, never during one, because the
        // draw list of the current frame points into it.
        if self.mask.wants_reset() | self.color.wants_reset() {
            self.mask.reset();
            self.color.reset();
            self.glyphs.clear();
            self.icons.clear();
            self.emptied = now;
        }
    }

    /// Every text of this frame is about to be measured.
    pub(crate) fn measure_all(&mut self) {
        self.measured = self.frame;
    }
    #[cfg(test)]
    pub(crate) fn measured_now(&self) -> bool {
        self.measured == self.frame
    }
    #[cfg(test)]
    pub(crate) fn layouts(&self) -> usize {
        self.cache.len()
    }

    /// Drop layouts that were not used in the last few frames.
    pub(crate) fn forget_unused(&mut self, frames: u64) {
        self.cache.retain(|_, (_, used)| self.frame - *used < frames || *used == self.measured);
        self.weight = self.cache.values().map(|(l, _)| l.glyphs.len()).sum();
        self.limit = MANY_GLYPHS.max(self.weight * 2);
        self.fonts.shape_run_cache.trim(1);
    }

    /// Let go of all that can be made again: drawn letters, laid out and shaped text. Only between
    /// frames, like emptying a full atlas. The fonts stay, because finding them takes long.
    pub(crate) fn release(&mut self) {
        self.mask.release();
        self.color.release();
        (self.glyphs, self.icons, self.cache) = Default::default();
        (self.weight, self.limit) = (0, MANY_GLYPHS);
        self.swash = SwashCache::new();
        self.fonts.shape_run_cache = Default::default();
        self.emptied = self.frame;
    }

    /// Something was left out because the atlas is full, and the next frame has room for it.
    /// Not when even an empty atlas was too small, or the window would never rest.
    pub(crate) fn wants_another_frame(&self) -> bool {
        (self.mask.full || self.color.full) && self.emptied != self.frame
    }

    /// Lay out text. `max_width` only matters for wrapping, alignment and ellipsis.
    pub fn layout(&mut self, spec: &TextSpec, max_width: Option<f32>) -> Rc<TextLayout> {
        // Half a pixel of slack: a box sized from the measured text must not wrap it.
        let width = max_width.filter(|w| w.is_finite()).map(|w| (w.max(0.0) * 8.0).ceil() / 8.0);
        let s = &spec.style;
        let mut key = LayoutKey {
            text: spec.text.clone(),
            size: s.size.to_bits(),
            weight: s.weight,
            italic: s.italic,
            family: s.family.clone(),
            line_height: s.line_height.to_bits(),
            spacing: s.letter_spacing.to_bits(),
            align: spec.align,
            wrap: spec.wrap,
            max_lines: spec.max_lines.unwrap_or(0),
            spans: hash_spans(&spec.spans),
            width: width.unwrap_or(-1.0).to_bits(),
        };
        let frame = self.frame;
        // A text that is narrower than the room it has looks the same with more or less of it.
        let free = |l: &TextLayout| !l.truncated && !l.rtl && l.lines.len() <= spec.max_lines.unwrap_or(usize::MAX) && width.is_some_and(|w| l.size.x <= w);
        let flexible = width.is_some() && spec.align == TextAlign::Start && (spec.wrap || spec.max_lines.is_some());
        if flexible {
            let limited = std::mem::replace(&mut key.width, (-1.0f32).to_bits());
            if let Some((l, used)) = self.cache.get_mut(&key).filter(|(l, _)| free(l)) {
                *used = frame;
                return l.clone();
            }
            key.width = limited;
        }
        if let Some((l, used)) = self.cache.get_mut(&key) {
            *used = frame;
            return l.clone();
        }
        let l = Rc::new(self.build(spec, width));
        // Spaces at the end of a line may have been left out.
        if flexible && free(&l) && l.lines.len() == 1 && !spec.text.ends_with(char::is_whitespace) {
            key.width = (-1.0f32).to_bits();
        }
        self.weight += l.glyphs.len();
        self.cache.insert(key, (l.clone(), frame));
        l
    }

    fn build(&mut self, spec: &TextSpec, width: Option<f32>) -> TextLayout {
        let max = spec.max_lines.unwrap_or(usize::MAX);
        let over = |l: &TextLayout, slack: f32| l.lines.len() > max || !spec.wrap && width.is_some_and(|w| l.size.x > w + slack);
        // If the start of a long text is too much already, the rest does not matter. With some
        // slack, as the last characters may be half of something narrower.
        let mut text: &str = &spec.text;
        if let (Some(_), Some(w)) = (spec.max_lines, width) {
            let mut n = 64.max((w / spec.style.size.max(1.0) * 3.0) as usize * max.min(100));
            while let Some((cut, _)) = text.char_indices().nth(n) {
                if over(&self.shape(spec, &text[..cut], width), spec.style.size * 8.0) {
                    text = &text[..cut];
                    break;
                }
                n *= 2;
            }
        }
        let fits = |l: &TextLayout| !over(l, 0.5);
        if text.len() == spec.text.len() {
            let full = self.shape(spec, text, width);
            if spec.max_lines.is_none() || fits(&full) {
                return full;
            }
        }
        // Find the longest prefix that fits together with an ellipsis.
        let cuts: Vec<usize> = text.char_indices().map(|(i, _)| i).collect();
        let (mut lo, mut hi) = (0usize, cuts.len());
        let mut best = None;
        while lo < hi {
            let mid = (lo + hi) / 2;
            let cut = cuts[mid];
            let candidate = format!("{}…", text[..cut].trim_end());
            let l = self.shape(spec, &candidate, width);
            if fits(&l) {
                best = Some(l);
                lo = mid + 1;
            } else {
                hi = mid;
            }
        }
        let mut l = best.unwrap_or_else(|| self.shape(spec, "…", width));
        l.truncated = true;
        l
    }

    fn shape(&mut self, spec: &TextSpec, text: &str, width: Option<f32>) -> TextLayout {
        let s = &spec.style;
        let size = if s.size.is_finite() { s.size.clamp(1.0, 1000.0) } else { 14.0 };
        let line_height = (size * s.line_height).max(1.0);
        let metrics = Metrics::new(size, line_height);
        let (ui, mono) = (self.ui_family.clone(), self.mono_family.clone());
        let base = {
            let family = match &s.family {
                FontFamily::Ui => Family::Name(&ui),
                FontFamily::Mono => Family::Name(&mono),
                FontFamily::Named(n) => Family::Name(n),
            };
            let mut a = Attrs::new().family(family).weight(Weight(s.weight));
            if s.italic {
                a = a.style(cosmic_text::Style::Italic);
            }
            if s.letter_spacing != 0.0 {
                a.letter_spacing_opt = Some(LetterSpacing(s.letter_spacing));
            }
            a
        };

        let mut buffer = Buffer::new(&mut self.fonts, metrics);
        buffer.set_wrap(if spec.wrap { Wrap::WordOrGlyph } else { Wrap::None });
        // Alignment is applied below so that unbounded text still measures tightly.
        buffer.set_size(if spec.wrap { width } else { None }, None);
        let mut parts: Vec<(&str, Attrs)> = Vec::new();
        if spec.spans.is_empty() {
            parts.push((text, base.clone()));
        } else {
            let mut at = 0;
            for (i, sp) in spec.spans.iter().enumerate() {
                let start = floor_char(text, sp.range.start).max(at);
                let end = floor_char(text, sp.range.end).max(start);
                if start > at {
                    parts.push((&text[at..start], base.clone()));
                }
                let mut a = base.clone().metadata(i + 1);
                if let Some(w) = sp.weight {
                    a = a.weight(Weight(w));
                }
                if sp.italic {
                    a = a.style(cosmic_text::Style::Italic);
                }
                if sp.mono {
                    a = a.family(Family::Name(&mono));
                }
                if end > start {
                    parts.push((&text[start..end], a));
                }
                at = end;
            }
            if at < text.len() {
                parts.push((&text[at..], base.clone()));
            }
        }
        let parts = fit_han(parts, &self.han_weights);
        match &parts[..] {
            [(all, attrs)] if spec.spans.is_empty() => buffer.set_text(all, attrs, Shaping::Advanced, None),
            _ => buffer.set_rich_text(parts, &base, Shaping::Advanced, None),
        }
        buffer.shape_until_scroll(&mut self.fonts, false);

        // Byte offset of every hard line inside the original text.
        let mut starts = Vec::with_capacity(buffer.lines.len());
        let mut at = 0;
        for line in &buffer.lines {
            starts.push(at);
            at += line.text().len();
            at += match text.as_bytes().get(at..) {
                Some([b'\r', b'\n', ..]) => 2,
                Some([b'\r' | b'\n', ..]) => 1,
                _ => 0,
            };
        }

        let mut out = TextLayout { size: Vec2::ZERO, glyphs: vec![], underlines: vec![], lines: vec![], truncated: false, rtl: false };
        let runs: Vec<_> = buffer.layout_runs().collect();
        let content_w = runs.iter().map(|r| r.line_w).fold(0.0, f32::max);
        let box_w = match width {
            Some(w) if spec.align != TextAlign::Start => w.max(content_w),
            _ => content_w,
        };
        out.rtl = runs.iter().any(|r| r.rtl);
        for (ri, run) in runs.iter().enumerate() {
            let base_i = starts.get(run.line_i).copied().unwrap_or(0);
            let dx = match spec.align {
                TextAlign::Start => 0.0,
                TextAlign::Center => (box_w - run.line_w) * 0.5,
                TextAlign::End => box_w - run.line_w,
            };
            let next_same = runs.get(ri + 1).is_some_and(|n| n.line_i == run.line_i);
            let start = run.glyphs.iter().map(|g| g.start).min().unwrap_or(0);
            let mut end = run.glyphs.iter().map(|g| g.end).max().unwrap_or(0);
            if !next_same {
                end = run.text.len();
            }
            let mut stops: Vec<Stop> = Vec::with_capacity(run.glyphs.len() + 1);
            // Lines below and through the text: the span and where it begins and ends.
            let mut lines: [Option<(usize, f32, f32)>; 2] = [None; 2];
            for g in run.glyphs {
                let rtl = g.level.is_rtl();
                // Ligatures cover several characters; spread their caret stops evenly.
                let cluster = run.text.get(g.start..g.end).unwrap_or("");
                let n = cluster.chars().count().max(1) as f32;
                for (k, (ci, _)) in cluster.char_indices().enumerate() {
                    let f = k as f32 / n;
                    let x = dx + g.x + if rtl { g.w * (1.0 - f) } else { g.w * f };
                    stops.push(Stop { index: base_i + g.start + ci, x });
                }
                if g.end == end || g.end == run.text.len() {
                    stops.push(Stop { index: base_i + g.end, x: dx + g.x + if rtl { 0.0 } else { g.w } });
                }
                let span = g.metadata.checked_sub(1).and_then(|i| spec.spans.get(i));
                let phys = g.physical((0.0, 0.0), 1.0);
                out.glyphs.push(Glyph {
                    key: phys.cache_key,
                    pos: vec2(dx + g.x + g.font_size * g.x_offset, run.line_y + g.y - g.font_size * g.y_offset),
                    font_size: g.font_size,
                    color: span.and_then(|s| s.color),
                });
                for (k, line) in lines.iter_mut().enumerate() {
                    match (line, span.filter(|s| if k == 0 { s.underline } else { s.strike })) {
                        (Some((m, _, x1)), Some(_)) if *m == g.metadata => *x1 = dx + g.x + g.w,
                        (u, now) => {
                            if let Some((m, x0, x1)) = u.take() {
                                out.underlines.push(line_rect(k == 1, x0, x1, run.line_y, size, &spec.spans, m));
                            }
                            *u = now.map(|_| (g.metadata, dx + g.x, dx + g.x + g.w));
                        }
                    }
                }
            }
            for (k, line) in lines.into_iter().enumerate() {
                if let Some((m, x0, x1)) = line {
                    out.underlines.push(line_rect(k == 1, x0, x1, run.line_y, size, &spec.spans, m));
                }
            }
            if stops.is_empty() {
                let x = match spec.align {
                    TextAlign::Start => 0.0,
                    TextAlign::Center => box_w * 0.5,
                    TextAlign::End => box_w,
                };
                stops.push(Stop { index: base_i, x });
            }
            // Combining marks share an x; keep one stop per index.
            stops.sort_by(|a, b| a.x.total_cmp(&b.x).then(a.index.cmp(&b.index)));
            stops.dedup_by_key(|s| s.index);
            out.lines.push(Line { top: run.line_top, height: run.line_height, range: base_i + start..base_i + end, stops });
        }
        let h = out.lines.last().map_or(line_height, |l| l.top + l.height);
        out.size = vec2(box_w, h);
        out
    }

    /// Atlas slot of an icon, `px` pixels on each side.
    pub(crate) fn icon(&mut self, icon: Icon, px: u32) -> Option<AtlasSlot> {
        if let Some(s) = self.icons.get(&(icon, px)) {
            return Some(*s);
        }
        let slot = self.mask.insert(px, px, &icon.rasterize(px))?;
        self.icons.insert((icon, px), slot);
        Some(slot)
    }

    /// Glyph bitmap for a layout glyph drawn at `scale`, with the sub-pixel x
    /// position `frac` (0..1). Returns the slot and the bitmap offset in pixels.
    pub(crate) fn glyph(&mut self, g: &Glyph, scale: f32, frac_x: f32) -> Option<(AtlasSlot, Vec2, bool)> {
        let (key, dx, _) = CacheKey::new(
            g.key.font_id,
            g.key.glyph_id,
            // Quarter-pixel size steps keep zoom animations from flooding the atlas.
            (g.font_size * scale * 4.0).round() / 4.0,
            (frac_x, 0.0),
            g.key.font_weight,
            g.key.flags,
        );
        let entry = if let Some(known) = self.glyphs.get(&key) {
            known
        } else {
            let entry = self.swash.get_image_uncached(&mut self.fonts, key).and_then(|img| {
                let (w, h) = (img.placement.width, img.placement.height);
                if w == 0 || h == 0 {
                    return None;
                }
                let offset = vec2(img.placement.left as f32, -img.placement.top as f32);
                let image = match img.content {
                    SwashContent::Mask => GlyphImage::Mask(self.mask.insert(w, h, &img.data)?),
                    SwashContent::Color => GlyphImage::Color(self.color.insert(w, h, &img.data)?),
                    SwashContent::SubpixelMask => {
                        let grey: Vec<u8> = img
                            .data
                            .chunks_exact(4)
                            .map(|p| ((p[0] as u16 + p[1] as u16 + p[2] as u16) / 3) as u8)
                            .collect();
                        GlyphImage::Mask(self.mask.insert(w, h, &grey)?)
                    }
                };
                Some((image, offset))
            });
            // Do not remember a glyph that only failed because the atlas is full.
            if entry.is_none() && (self.mask.full || self.color.full) {
                return None;
            }
            self.glyphs.entry(key).or_insert(entry)
        };
        let (image, offset) = entry.as_ref()?;
        let offset = *offset + vec2(dx as f32, 0.0);
        Some(match image {
            GlyphImage::Mask(s) => (*s, offset, false),
            GlyphImage::Color(s) => (*s, offset, true),
        })
    }
}

/// A line below the text, or through it.
fn line_rect(through: bool, x0: f32, x1: f32, baseline: f32, size: f32, spans: &[Span], meta: usize) -> (Rect, Option<Color>) {
    let color = meta.checked_sub(1).and_then(|i| spans.get(i)).and_then(|s| s.color);
    (rect(x0, baseline + size * if through { -0.3 } else { 0.12 }, x1 - x0, (size / 15.0).max(1.0)), color)
}

/// Give Chinese a weight its font has. A fallback font is only found by its exact
/// weight; otherwise each character comes from whichever font happens to match, and
/// the characters of one word end up with different shapes and heights.
fn fit_han<'a>(parts: Vec<(&'a str, Attrs<'a>)>, weights: &[u16]) -> Vec<(&'a str, Attrs<'a>)> {
    let is_han = |c: char| {
        matches!(c, '\u{2e80}'..='\u{2fdf}' | '\u{3000}'..='\u{303f}' | '\u{3400}'..='\u{4dbf}' | '\u{4e00}'..='\u{9fff}'
            | '\u{f900}'..='\u{faff}' | '\u{ff00}'..='\u{ffef}' | '\u{20000}'..='\u{3ffff}')
    };
    // A single face is probably a variable font, which has every weight.
    if weights.len() < 2 {
        return parts;
    }
    let mut out = Vec::with_capacity(parts.len());
    for (text, attrs) in parts {
        let want = attrs.weight.0;
        if weights.contains(&want) || !text.contains(is_han) {
            out.push((text, attrs));
            continue;
        }
        let near = weights.iter().copied().min_by_key(|w| (w.abs_diff(want), *w)).unwrap_or(want);
        let mut rest = text;
        while let Some(first) = rest.chars().next() {
            let han = is_han(first);
            let end = rest.find(|c| is_han(c) != han).unwrap_or(rest.len());
            let a = if han { attrs.clone().weight(Weight(near)) } else { attrs.clone() };
            out.push((&rest[..end], a));
            rest = &rest[end..];
        }
    }
    out
}

fn floor_char(s: &str, mut i: usize) -> usize {
    i = i.min(s.len());
    while !s.is_char_boundary(i) {
        i -= 1;
    }
    i
}

fn hash_spans(spans: &[Span]) -> u64 {
    if spans.is_empty() {
        return 0;
    }
    use std::hash::{Hash, Hasher};
    let mut h = std::hash::DefaultHasher::new();
    for s in spans {
        s.range.hash(&mut h);
        s.color.map(|c| c.to_array().map(f32::to_bits)).hash(&mut h);
        (s.weight, s.italic, s.mono, s.underline, s.strike).hash(&mut h);
    }
    h.finish() | 1
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spec(t: &str) -> TextSpec {
        TextSpec::new(t, TextStyle::new(16.0, 400))
    }

    #[test]
    fn chinese_gets_a_weight_its_font_has() {
        let parts = |w| fit_han(vec![("a中文b", Attrs::new().weight(Weight(w)))], &[300, 400, 700]);
        let got = |w| parts(w).iter().map(|(t, a)| (*t, a.weight.0)).collect::<Vec<_>>();
        assert_eq!(got(600), [("a", 600), ("中文", 700), ("b", 600)]);
        assert_eq!(got(400), [("a中文b", 400)]);
    }

    #[test]
    fn carets_and_hits_agree() {
        let mut ts = TextSystem::new();
        let text = "Hello 你好 wörld";
        let l = ts.layout(&spec(text), None);
        let mut last = -1.0;
        for (i, _) in text.char_indices().chain([(text.len(), ' ')]) {
            let c = l.caret(i);
            assert!(c.x > last, "caret must advance at byte {i}");
            last = c.x;
            assert_eq!(l.hit(vec2(c.x, c.y + 2.0)), i);
        }
    }

    #[test]
    fn hard_lines_keep_byte_offsets() {
        let mut ts = TextSystem::new();
        let text = "ab\r\ncd\n\nef";
        let l = ts.layout(&spec(text), None);
        assert_eq!(l.line_count(), 4);
        assert_eq!(l.line_range(4), 4..6);
        assert_eq!(l.line_range(7), 7..7);
        assert_eq!(l.line_range(8), 8..10);
        assert_eq!(l.move_line(5, 1, 0.0), 7);
        assert_eq!(l.move_line(7, 1, 0.0), 8);
        assert_eq!(l.move_line(0, -1, 0.0), 0);
        assert_eq!(l.move_line(9, 1, 0.0), 10);
    }

    #[test]
    fn trailing_newline_has_a_line() {
        let mut ts = TextSystem::new();
        let l = ts.layout(&spec("ab\n"), None);
        assert_eq!(l.line_count(), 2);
        assert!(l.caret(3).y > 0.0);
    }

    #[test]
    fn wrap_and_ellipsis() {
        let mut ts = TextSystem::new();
        let long = "The quick brown fox jumps over the lazy dog";
        let wrapped = ts.layout(&spec(long).wrap(), Some(100.0));
        assert!(wrapped.line_count() > 2 && wrapped.size.x <= 100.5);
        let cut = ts.layout(&spec(long).ellipsis(), Some(100.0));
        assert!(cut.truncated && cut.line_count() == 1 && cut.size.x <= 100.5);
        assert!(!ts.layout(&spec("Hi").ellipsis(), Some(100.0)).truncated);
    }

    #[test]
    fn measured_width_does_not_wrap_again() {
        let mut ts = TextSystem::new();
        for t in ["Save changes", "保存更改", "WWWWW iii 123", "a b c d e f"] {
            let free = ts.layout(&spec(t).wrap(), None);
            assert_eq!(ts.layout(&spec(t).wrap(), Some(free.size.x)).line_count(), 1, "{t}");
        }
    }

    #[test]
    fn empty_text_has_height() {
        let mut ts = TextSystem::new();
        let l = ts.layout(&spec(""), None);
        assert!(l.size.y > 0.0);
        assert_eq!(l.hit(vec2(50.0, 5.0)), 0);
        assert!(l.selection(0..0).is_empty());
    }

    #[test]
    fn selection_spans_lines() {
        let mut ts = TextSystem::new();
        let l = ts.layout(&spec("abc\ndef"), None);
        assert_eq!(l.selection(1..6).len(), 2);
        assert_eq!(l.selection(1..2).len(), 1);
    }

    #[test]
    fn a_layout_does_not_depend_on_earlier_ones() {
        let texts = ["Save", "", "two\nlines", "spaces at the end   ", "The quick brown fox jumps over the lazy dog", "שלום עולם", "a\nمرحبا بالعالم", "你好，世界"];
        let (mut used, mut fresh) = (TextSystem::new(), TextSystem::new());
        for w in [400.0, 90.0, 41.5, 600.0, 90.0, 12.0] {
            for t in texts {
                for s in [spec(t).wrap(), spec(t).ellipsis(), spec(t), TextSpec { max_lines: Some(2), ..spec(t).wrap() }] {
                    fresh.cache.clear();
                    let (a, b) = (used.layout(&s, Some(w)), fresh.layout(&s, Some(w)));
                    let places = |l: &TextLayout| l.glyphs.iter().map(|g| g.pos).collect::<Vec<_>>();
                    assert_eq!((a.size, a.truncated, places(&a)), (b.size, b.truncated, places(&b)), "{t:?} in {w}");
                }
            }
        }
    }

    #[test]
    fn the_end_of_a_shortened_text_does_not_matter() {
        let mut ts = TextSystem::new();
        let long = "The quick brown fox 你好 ".repeat(40_000);
        let start = std::time::Instant::now();
        for (lines, width) in [(1, 150.0), (1, 3.0), (1, 1200.0), (3, 200.0)] {
            let show = |ts: &mut TextSystem, t: &str| ts.layout(&TextSpec { wrap: lines > 1, max_lines: Some(lines), ..spec(t) }, Some(width));
            let (a, b) = (show(&mut ts, &long), show(&mut ts, &long[..27 * 40]));
            assert!(a.truncated && b.truncated);
            assert_eq!((a.size, a.glyphs.len()), (b.size, b.glyphs.len()));
        }
        // Laying out all of it takes many times as long, also while the computer is busy.
        assert!(start.elapsed().as_secs_f32() < 4.0, "{:?}", start.elapsed());
    }

    #[test]
    fn the_layout_cache_does_not_keep_every_width() {
        let mut ts = TextSystem::new();
        let long = "The quick brown fox jumps over the lazy dog. ".repeat(500);
        for i in 0..40 {
            ts.begin_frame();
            ts.layout(&spec(&long).wrap(), Some(600.0 - i as f32));
        }
        let kept: usize = ts.cache.values().map(|(l, _)| l.glyphs.len()).sum();
        assert!(kept < 200_000 && kept == ts.weight, "{kept} glyphs");
    }

    #[test]
    fn a_full_atlas_is_drawn_again_once() {
        let page = |n: u32, count: u32| (0..count).map(|i| char::from_u32(0x4e00 + n * 1000 + i).unwrap()).collect::<String>();
        let show = |t: &mut crate::testing::Harness, s: String| {
            let mut frames = 0;
            while frames == 0 || t.animating && frames < 100 {
                t.step(1.0 / 60.0, &mut |ui| crate::widgets::Label::new(s.as_str()).text_size(64.0).show(ui));
                frames += 1;
            }
            assert!(frames < 100, "it never comes to rest");
            t.ui.text.mask.full
        };
        let mut t = crate::testing::Harness::with_scale(3000.0, 3000.0, 2.0);
        assert!(!show(&mut t, page(0, 550)));
        // Too much for the rest of the atlas, but not for an empty one.
        assert!(!show(&mut t, page(1, 550)), "some of the text is missing");
        // More than it can ever hold.
        assert!(show(&mut t, page(2, 624) + &page(3, 1000)));
    }
}
