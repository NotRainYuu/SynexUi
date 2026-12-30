//! The letters of an opening, each as a distance field: every pixel says how far the edge of the
//! letter is, negative inside. That way they can flow into each other.

use super::Intro;
use super::timeline::MAX;
use crate::image_data::Image;
use crate::text::TextSystem;
use cosmic_text::{Attrs, Buffer, Family, FontSystem, Metrics, Shaping, SwashCache, SwashContent, Weight, fontdb};
use std::collections::HashMap;

/// Side of the cell a letter gets, and size of the font in it, in pixels. `I_HALF` in the shader
/// is CELL / 2 / FS.
pub(super) const CELL: usize = 320;
const FS: f32 = 200.0;

pub(super) struct Letter {
    /// Its middle, in font sizes.
    pub x: f32,
    pub cell: u32,
}

pub(super) struct Word {
    pub letters: Vec<Letter>,
    pub width: f32,
    pub cols: u32,
    pub rows: u32,
}

/// Pixels as 16-bit floats.
pub(super) struct Field {
    pub width: u32,
    pub height: u32,
    pub data: Vec<u16>,
}

struct Ink {
    pen: f32,
    left: i32,
    top: i32,
    w: usize,
    h: usize,
    alpha: Vec<u8>,
    key: (fontdb::ID, u16),
}

/// The shapes of the letters, which need the fonts. The slow part comes after that and does not.
pub(super) struct Inks {
    letters: Vec<Ink>,
    cap: f32,
}

fn shape(fonts: &mut FontSystem, cache: &mut SwashCache, text: &str, attrs: &Attrs) -> Vec<Ink> {
    let mut b = Buffer::new(fonts, Metrics::new(FS, FS * 1.2));
    b.set_size(None, None);
    b.set_text(text, attrs, Shaping::Advanced, None);
    b.shape_until_scroll(fonts, false);
    let mut out = Vec::new();
    for g in b.layout_runs().flat_map(|r| r.glyphs.iter()) {
        // The picture is taken at whole pixels, `pen` keeps the exact place.
        let mut at = g.clone();
        (at.x, at.y) = (0.0, 0.0);
        let Some(img) = cache.get_image_uncached(fonts, at.physical((0.0, 0.0), 1.0).cache_key) else { continue };
        let (w, h) = (img.placement.width as usize, img.placement.height as usize);
        if w == 0 || h == 0 {
            continue;
        }
        let step = if img.content == SwashContent::Mask { 1 } else { 4 };
        let alpha = img.data.chunks_exact(step).map(|p| p[step - 1]).collect();
        out.push(Ink { pen: g.x, left: img.placement.left, top: img.placement.top, w, h, alpha, key: (g.font_id, g.glyph_id) });
    }
    out
}

impl Inks {
    /// `None` if there is nothing to see.
    pub fn new(c: &Intro, text: &mut TextSystem) -> Option<Inks> {
        let given = c.font_data.as_ref().and_then(|d| text.given_font(d));
        let fonts = text.fonts();
        let faces = |n: &str| -> Vec<u16> {
            fonts.db().faces().filter(|f| f.families.iter().any(|(k, _)| k.eq_ignore_ascii_case(n))).map(|f| f.weight.0).collect()
        };
        let family = given.iter().chain(&c.fonts).find(|n| !faces(n).is_empty()).cloned();
        // Without the exact weight take the closest one, and the bolder of two that are as close.
        let have = family.as_deref().map(faces).unwrap_or_default();
        let lighter = have.iter().copied().filter(|&w| w <= c.weight).max();
        let heavier = have.iter().copied().filter(|&w| w >= c.weight).min();
        let weight = match (lighter, heavier) {
            (Some(a), Some(b)) if b - c.weight <= c.weight - a => b,
            _ => c.weight,
        };
        let attrs = Attrs::new().family(family.as_deref().map_or(Family::SansSerif, Family::Name)).weight(Weight(weight));
        let mut cache = SwashCache::new();
        let cap = shape(fonts, &mut cache, "H", &attrs).first().map_or(FS * 0.7, |g| g.top as f32);
        let text: String = c.text.trim().chars().take(MAX).collect();
        let mut letters = shape(fonts, &mut cache, &text, &attrs);
        letters.truncate(MAX);
        (!letters.is_empty()).then_some(Inks { letters, cap })
    }

    /// Where the letters are, and how many cells they need.
    pub fn word(&self) -> (Word, Vec<usize>) {
        let (Some(a), Some(b)) = (self.letters.first(), self.letters.last()) else { unreachable!("never empty") };
        let (left, right) = (a.pen + a.left as f32, b.pen + b.left as f32 + b.w as f32);
        let mid = (left + right) / 2.0;
        // The same letter twice shares a cell.
        let mut cells = HashMap::new();
        let mut unique = Vec::new();
        let mut letters = Vec::new();
        for (i, g) in self.letters.iter().enumerate() {
            let cell = *cells.entry(g.key).or_insert_with(|| {
                unique.push(i);
                unique.len() as u32 - 1
            });
            letters.push(Letter { x: (g.pen + CELL as f32 / 2.0 - origin_x(g) - mid) / FS, cell });
        }
        let cols = unique.len().min(6);
        let rows = unique.len().div_ceil(cols);
        (Word { letters, width: (right - left) / FS, cols: cols as u32, rows: rows as u32 }, unique)
    }

    pub fn field(&self, word: &Word, unique: &[usize]) -> Field {
        let (cols, rows) = (word.cols as usize, word.rows as usize);
        let mut data = vec![0u16; cols * rows * CELL * CELL];
        let mut mask = vec![0u8; CELL * CELL];
        let mut distance = Distance::new();
        for (n, &i) in unique.iter().enumerate() {
            let g = &self.letters[i];
            mask.fill(0);
            let x0 = origin_x(g) as i32 + g.left;
            let y0 = (CELL as f32 / 2.0 + self.cap / 2.0).round() as i32 - g.top;
            for y in 0..g.h {
                for x in 0..g.w {
                    let (px, py) = (x0 + x as i32, y0 + y as i32);
                    if (0..CELL as i32).contains(&px) && (0..CELL as i32).contains(&py) {
                        mask[py as usize * CELL + px as usize] = g.alpha[y * g.w + x];
                    }
                }
            }
            let at = (n / cols) * CELL * cols * CELL + (n % cols) * CELL;
            distance.write(&mask, &mut data[at..], cols * CELL);
        }
        Field { width: (cols * CELL) as u32, height: (rows * CELL) as u32, data }
    }
}

fn origin_x(g: &Ink) -> f32 {
    (CELL as f32 / 2.0 - (g.left as f32 + g.w as f32 / 2.0)).round()
}

/// Side of the square in a cell that a picture gets: 1.2 font sizes.
pub(super) const PICTURE: usize = 240;

/// The field of a picture given by its alpha, `PICTURE` pixels wide and high. `None` if there is nothing in it.
pub(super) fn field_of(alpha: &[u8]) -> Option<Field> {
    if alpha.iter().all(|a| *a < 128) {
        return None;
    }
    let mut mask = vec![0u8; CELL * CELL];
    let edge = (CELL - PICTURE) / 2;
    for (y, row) in alpha.chunks_exact(PICTURE).enumerate() {
        let at = (y + edge) * CELL + edge;
        mask[at..at + PICTURE].copy_from_slice(row);
    }
    let mut data = vec![0u16; CELL * CELL];
    Distance::new().write(&mask, &mut data, CELL);
    Some(Field { width: CELL as u32, height: CELL as u32, data })
}

/// The picture in the middle of a square, with colours multiplied by their alpha.
pub(super) fn square(img: &Image, side: u32) -> Vec<u8> {
    let k = side as f32 / img.width().max(img.height()) as f32;
    let (w, h) = (((img.width() as f32 * k).round() as u32).clamp(1, side), ((img.height() as f32 * k).round() as u32).clamp(1, side));
    let mut px = img.pixels().to_vec();
    for p in px.chunks_exact_mut(4) {
        let a = p[3] as u32;
        p[..3].iter_mut().for_each(|c| *c = ((*c as u32 * a + 127) / 255) as u8);
    }
    let mut out = image::RgbaImage::new(side, side);
    if let Some(full) = image::RgbaImage::from_raw(img.width(), img.height(), px) {
        let small = image::imageops::resize(&full, w, h, image::imageops::FilterType::Triangle);
        image::imageops::replace(&mut out, &small, ((side - w) / 2) as i64, ((side - h) / 2) as i64);
    }
    out.into_raw()
}

/// Distance transform by Felzenszwalb and Huttenlocher, with room that is used again.
struct Distance {
    out: Vec<f32>,
    inn: Vec<f32>,
    f: Vec<f32>,
    v: Vec<usize>,
    z: Vec<f32>,
}
const INF: f32 = 1e12;

impl Distance {
    fn new() -> Self {
        Distance { out: vec![0.0; CELL * CELL], inn: vec![0.0; CELL * CELL], f: vec![0.0; CELL], v: vec![0; CELL], z: vec![0.0; CELL + 1] }
    }
    fn write(&mut self, mask: &[u8], dst: &mut [u16], stride: usize) {
        for (i, &a) in mask.iter().enumerate() {
            let d = 0.5 - a as f32 / 255.0;
            (self.out[i], self.inn[i]) = match a {
                0 => (INF, 0.0),
                255 => (0.0, INF),
                _ => (d.max(0.0).powi(2), d.min(0.0).powi(2)),
            };
        }
        for g in [&mut self.out, &mut self.inn] {
            for x in 0..CELL {
                line(g, x, CELL, &mut self.f, &mut self.v, &mut self.z);
            }
            for y in 0..CELL {
                line(g, y * CELL, 1, &mut self.f, &mut self.v, &mut self.z);
            }
        }
        for y in 0..CELL {
            for x in 0..CELL {
                let i = y * CELL + x;
                dst[y * stride + x] = half((self.out[i].sqrt() - self.inn[i].sqrt()) / FS);
            }
        }
    }
}

fn line(g: &mut [f32], off: usize, stride: usize, f: &mut [f32], v: &mut [usize], z: &mut [f32]) {
    for q in 0..CELL {
        f[q] = g[off + q * stride];
    }
    let mut k = 0usize;
    (v[0], z[0], z[1]) = (0, f32::NEG_INFINITY, f32::INFINITY);
    for q in 1..CELL {
        // z[0] is minus infinity, so k never gets below 0.
        let s = loop {
            let r = v[k];
            let s = (f[q] - f[r] + (q * q) as f32 - (r * r) as f32) / (q - r) as f32 / 2.0;
            if s > z[k] {
                break s;
            }
            k -= 1;
        };
        k += 1;
        (v[k], z[k], z[k + 1]) = (q, s, f32::INFINITY);
    }
    k = 0;
    for q in 0..CELL {
        while z[k + 1] < q as f32 {
            k += 1;
        }
        let d = q as f32 - v[k] as f32;
        g[off + q * stride] = f[v[k]] + d * d;
    }
}

/// To a 16-bit float. All values here are within ±2, so none is too large.
fn half(x: f32) -> u16 {
    let b = x.to_bits();
    let (sign, exp, man) = ((b >> 16 & 0x8000) as u16, (b >> 23 & 255) as i32 - 112, b & 0x7f_ffff);
    match exp {
        ..=-11 => sign,
        ..=0 => sign | ((man | 0x80_0000) >> (14 - exp)) as u16,
        _ => sign | (((exp as u32) << 10 | man >> 13) + (man >> 12 & 1)) as u16,
    }
}
