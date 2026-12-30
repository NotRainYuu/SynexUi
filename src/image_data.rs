//! Decoded pictures that can be shared between frames and threads.

use crate::geom::{Vec2, vec2};
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

/// Why a picture could not be loaded.
#[derive(Debug)]
pub enum ImageError {
    Io(std::io::Error),
    Decode(String),
}

impl std::fmt::Display for ImageError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ImageError::Io(e) => write!(f, "could not read the image: {e}"),
            ImageError::Decode(e) => write!(f, "could not decode the image: {e}"),
        }
    }
}
impl std::error::Error for ImageError {}

#[derive(Debug)]
struct Inner {
    id: u64,
    width: u32,
    height: u32,
    /// RGBA, 8 bits, sRGB, straight alpha.
    pixels: Vec<u8>,
}

/// A decoded picture. Cloning is cheap: the pixels are shared.
#[derive(Clone, Debug)]
pub struct Image(Arc<Inner>);

impl PartialEq for Image {
    fn eq(&self, o: &Self) -> bool {
        self.0.id == o.0.id
    }
}

/// Longest side kept in memory. Larger pictures are scaled down when loading.
const MAX_SIDE: u32 = 4096;

impl Image {
    /// PNG, JPEG, WebP, BMP or GIF (first frame). A side of more than 4096 pixels is scaled down
    /// to that.
    pub fn open(path: impl AsRef<Path>) -> Result<Image, ImageError> {
        Image::decode(&std::fs::read(path).map_err(ImageError::Io)?)
    }
    pub fn decode(bytes: &[u8]) -> Result<Image, ImageError> {
        Image::decode_for(bytes, |_| 1.0).map(|(i, _)| i)
    }
    /// Half, a quarter, ... of the size if that is enough. `scale` gets the full size and says
    /// how much of it is needed. The full size comes along.
    pub(crate) fn decode_for(bytes: &[u8], scale: impl FnOnce(Vec2) -> f32) -> Result<(Image, Vec2), ImageError> {
        let err = |e: image::ImageError| ImageError::Decode(e.to_string());
        let reader = image::ImageReader::new(std::io::Cursor::new(bytes)).with_guessed_format().map_err(ImageError::Io)?;
        let mut decoder = reader.into_decoder().map_err(err)?;
        // Phone photos are stored sideways with a note on how to turn them.
        let turn = image::ImageDecoder::orientation(&mut decoder).unwrap_or(image::metadata::Orientation::NoTransforms);
        let mut img = image::DynamicImage::from_decoder(decoder).map_err(err)?;
        img.apply_orientation(turn);
        if img.width().max(img.height()) > MAX_SIDE {
            img = img.resize(MAX_SIDE, MAX_SIDE, image::imageops::FilterType::Triangle);
        }
        let full = vec2(img.width() as f32, img.height() as f32);
        let (scale, mut half) = (scale(full), 0);
        while scale <= 0.5f32.powi(half + 1) && img.width().max(img.height()) >> (half + 1) >= 128 {
            half += 1;
        }
        if half > 0 {
            img = img.thumbnail_exact((img.width() >> half).max(1), (img.height() >> half).max(1));
        }
        let img = img.into_rgba8();
        let (w, h) = img.dimensions();
        Image::from_rgba(w, h, img.into_raw()).map(|i| (i, full)).ok_or_else(|| ImageError::Decode("empty image".into()))
    }
    /// Straight-alpha RGBA rows, top to bottom. `None` if the size does not match.
    pub fn from_rgba(width: u32, height: u32, pixels: Vec<u8>) -> Option<Image> {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        if width == 0 || height == 0 || pixels.len() != width as usize * height as usize * 4 {
            return None;
        }
        Some(Image(Arc::new(Inner { id: NEXT.fetch_add(1, Ordering::Relaxed), width, height, pixels })))
    }
    pub fn width(&self) -> u32 {
        self.0.width
    }
    pub fn height(&self) -> u32 {
        self.0.height
    }
    pub fn size(&self) -> Vec2 {
        vec2(self.0.width as f32, self.0.height as f32)
    }
    pub fn pixels(&self) -> &[u8] {
        &self.0.pixels
    }
    /// A built-in icon as a picture of `px` x `px` pixels, for places that take only pictures.
    pub fn from_icon(icon: crate::icons::Icon, px: u32, c: crate::color::Color) -> Image {
        let px = px.clamp(1, 1024);
        let [r, g, b, a] = c.to_u8();
        let mask = icon.rasterize(px);
        let pixels = mask.iter().flat_map(|m| [r, g, b, (*m as u32 * a as u32 / 255) as u8]).collect();
        Image::from_rgba(px, px, pixels).expect("the size matches")
    }
    /// The same in white on a tile with round corners, as an icon for the window or the
    /// [`Tray`](crate::widgets::Tray).
    pub fn tile(icon: crate::icons::Icon, px: u32, c: crate::color::Color) -> Image {
        let px = px.clamp(8, 1024);
        let size = px as f32;
        let inner = (size * 0.68).round() as u32;
        let (mask, at) = (icon.rasterize(inner), (px - inner) / 2);
        let (top, r) = (c.lerp(crate::color::Color::WHITE, 0.18), size * 0.25);
        let mut pixels = Vec::with_capacity((px * px * 4) as usize);
        for y in 0..px {
            for x in 0..px {
                // Distance to the edge of the tile, which is one pixel soft.
                let half = size * 0.5;
                let d = |v: u32| ((v as f32 + 0.5 - half).abs() - (half - r)).max(0.0);
                let edge = (r - d(x).hypot(d(y)) + 0.5).clamp(0.0, 1.0);
                let inside = x >= at && y >= at && x < at + inner && y < at + inner;
                let white = if inside { mask[((y - at) * inner + x - at) as usize] as f32 / 255.0 } else { 0.0 };
                let [r, g, b, a] = top.lerp(c, y as f32 / size).lerp(crate::color::Color::WHITE, white).to_u8();
                pixels.extend([r, g, b, (a as f32 * edge).round() as u8]);
            }
        }
        Image::from_rgba(px, px, pixels).expect("the size matches")
    }
    /// A copy of exactly this size, for the system.
    #[cfg_attr(not(windows), allow(dead_code))]
    pub(crate) fn resized(&self, w: u32, h: u32) -> Image {
        if (w, h) == (self.width(), self.height()) {
            return self.clone();
        }
        // Colours of transparent pixels must not shine through.
        let mut p = self.pixels().to_vec();
        for c in p.chunks_exact_mut(4) {
            let a = c[3] as u32;
            c[..3].iter_mut().for_each(|v| *v = (*v as u32 * a / 255) as u8);
        }
        let full = image::RgbaImage::from_raw(self.width(), self.height(), p).expect("the size matches");
        let mut small = image::imageops::resize(&full, w.max(1), h.max(1), image::imageops::FilterType::Lanczos3).into_raw();
        for c in small.chunks_exact_mut(4) {
            let a = c[3].max(1) as u32;
            c[..3].iter_mut().for_each(|v| *v = (*v as u32 * 255 / a).min(255) as u8);
        }
        Image::from_rgba(w.max(1), h.max(1), small).expect("the size matches")
    }
    /// A smaller copy that still covers `w` x `h`. Pictures that are small already stay.
    pub(crate) fn covering(&self, w: u32, h: u32) -> Image {
        let (iw, ih) = (self.width(), self.height());
        let k = (w as f32 / iw as f32).max(h as f32 / ih as f32);
        // Extremely long pictures would stay large on one side.
        let k = k.min(4.0 * w as f32 / iw.max(ih) as f32);
        if k >= 1.0 {
            return self.clone();
        }
        let size = |v: u32| ((v as f32 * k).round() as u32).max(1);
        let full = image::ImageBuffer::<image::Rgba<u8>, _>::from_raw(iw, ih, self.pixels());
        let small = full.map(|b| image::imageops::thumbnail(&b, size(iw), size(ih)));
        small.and_then(|s| Image::from_rgba(s.width(), s.height(), s.into_raw())).unwrap_or_else(|| self.clone())
    }
    pub(crate) fn id(&self) -> u64 {
        self.0.id
    }
}

/// How a picture fills a box.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Fit {
    /// Fill the box and crop what sticks out.
    #[default]
    Cover,
    /// Show everything, leaving empty bars.
    Contain,
    /// Ignore the aspect ratio.
    Stretch,
    /// Repeat at original size (wallpapers only).
    Tile,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_wrong_sizes_and_garbage() {
        assert!(Image::from_rgba(2, 2, vec![0; 15]).is_none());
        assert!(Image::from_rgba(0, 2, vec![]).is_none());
        assert!(Image::decode(b"not an image").is_err());
        assert!(matches!(Image::open("no/such/file.png"), Err(ImageError::Io(_))));
    }
}
