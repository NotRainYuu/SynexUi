//! Moving wallpapers: animated pictures, videos, and pictures an app makes itself.
//!
//! Another thread decodes a few pictures ahead and sleeps while there is nothing to do, so
//! neither the length of a film nor its size on the disk matters for the memory.

#[cfg(windows)]
#[path = "film/windows.rs"]
mod video;

use crate::background::{Cells, PREVIEW, Source};
use crate::color::srgb_to_linear;
use crate::geom::{Vec2, vec2};
use crate::image_data::{Image, ImageError};
use bytemuck::{Pod, Zeroable};
use std::collections::VecDeque;
use std::io::{BufRead, BufReader, Cursor, Read, Seek};
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

/// How often a moving wallpaper runs.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Repeat {
    #[default]
    Forever,
    /// So many times. Then the last picture stays, and the window can go idle.
    Times(u32),
}

impl Repeat {
    fn goes_on(self, after: u32) -> bool {
        match self {
            Repeat::Forever => true,
            Repeat::Times(n) => after < n,
        }
    }
}

/// Where a moving wallpaper is, see [`Ui::background_playback`](crate::ui::Ui::background_playback).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Playback {
    /// Seconds from the beginning of the file.
    pub position: f32,
    /// Length of the whole file in seconds. Of animated pictures it is known after the first round.
    pub length: Option<f32>,
    /// Width and height in pixels.
    pub size: Vec2,
    /// It moves at the moment.
    pub playing: bool,
    /// It has run as often as it should, see [`Background::repeat`](crate::background::Background::repeat).
    pub ended: bool,
}

/// Pictures an app makes itself, one after another: another video decoder, a camera, a
/// simulation. Pass it to [`Background::frames_from`](crate::background::Background::frames_from).
///
/// ```no_run
/// # use synex_ui::prelude::*;
/// struct Pulse(u32);
/// impl FrameSource for Pulse {
///     fn size(&self) -> (u32, u32) {
///         (64, 64)
///     }
///     fn next(&mut self, pixels: &mut [u8]) -> Option<f32> {
///         self.0 += 1;
///         let light = ((self.0 as f32 * 0.1).sin() * 60.0 + 120.0) as u8;
///         pixels.chunks_exact_mut(4).for_each(|p| p.copy_from_slice(&[light, 40, 160, 255]));
///         Some(1.0 / 30.0) // seconds this picture stays
///     }
/// }
/// let wall = Background::frames_from(|| Pulse(0)).blur(8.0);
/// ```
pub trait FrameSource: Send {
    /// Width and height of all pictures.
    fn size(&self) -> (u32, u32);
    /// Paint the next picture: RGBA, 8 bits, sRGB, rows from top to bottom. Returns how many
    /// seconds it stays, or `None` after the last one. This runs on a thread of its own.
    fn next(&mut self, pixels: &mut [u8]) -> Option<f32>;
    /// Start again from the first picture. Needed if [`next`](FrameSource::next) ever returns `None`.
    fn rewind(&mut self) {}
}

/// Ready-made pictures.
pub(crate) struct Stack {
    pub pictures: Arc<[Image]>,
    pub secs: f32,
    pub next: usize,
}

impl FrameSource for Stack {
    fn size(&self) -> (u32, u32) {
        self.pictures.first().map_or((0, 0), |p| (p.width(), p.height()))
    }
    fn next(&mut self, pixels: &mut [u8]) -> Option<f32> {
        let p = self.pictures.get(self.next)?;
        let (w, h) = self.size();
        // Others of another size are stretched to that of the first.
        pixels.copy_from_slice(p.resized(w, h).pixels());
        self.next += 1;
        Some(self.secs)
    }
    fn rewind(&mut self) {
        self.next = 0;
    }
}

/// How the numbers of one picture are stored.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Layout {
    Rgba,
    /// What video decoders make: brightness for every pixel, then colour for every four.
    Nv12 {
        /// Bytes per row, and rows of brightness in memory.
        stride: u32,
        rows: u32,
        /// Where the visible part starts.
        left: u32,
        top: u32,
        colors: Yuv,
        /// Quarter turns clockwise it has to be turned to be upright.
        turns: u32,
    },
}

/// How brightness and colour become red, green and blue.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
pub(crate) struct Yuv {
    /// Black, and the factor for brightness.
    pub low: f32,
    pub gain: f32,
    /// Red by Cr, green by Cb and by Cr, blue by Cb.
    pub red: f32,
    pub green_b: f32,
    pub green_r: f32,
    pub blue: f32,
}

impl Yuv {
    /// `kr` and `kb` are how much red and blue count for the brightness.
    fn new(kr: f32, kb: f32, full: bool) -> Yuv {
        let kg = 1.0 - kr - kb;
        let (low, gain, c) = if full { (0.0, 1.0, 1.0) } else { (16.0 / 255.0, 255.0 / 219.0, 255.0 / 224.0) };
        Yuv {
            low,
            gain,
            red: 2.0 * (1.0 - kr) * c,
            green_b: -2.0 * (1.0 - kb) * kb / kg * c,
            green_r: -2.0 * (1.0 - kr) * kr / kg * c,
            blue: 2.0 * (1.0 - kb) * c,
        }
    }
    #[cfg_attr(not(windows), allow(dead_code))]
    pub fn bt601(full: bool) -> Yuv {
        Yuv::new(0.299, 0.114, full)
    }
    #[cfg_attr(not(windows), allow(dead_code))]
    pub fn bt709(full: bool) -> Yuv {
        Yuv::new(0.2126, 0.0722, full)
    }
    #[cfg_attr(not(windows), allow(dead_code))]
    pub fn bt2020(full: bool) -> Yuv {
        Yuv::new(0.2627, 0.0593, full)
    }
    fn rgb(&self, y: u8, u: u8, v: u8) -> [u8; 3] {
        let y = (y as f32 / 255.0 - self.low) * self.gain;
        let (u, v) = ((u as f32 - 128.0) / 255.0, (v as f32 - 128.0) / 255.0);
        [y + self.red * v, y + self.green_b * u + self.green_r * v, y + self.blue * u].map(|c| (c.clamp(0.0, 1.0) * 255.0).round() as u8)
    }
}

/// What all pictures of a film have in common.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Format {
    /// Of the visible part, upright.
    pub width: u32,
    pub height: u32,
    /// The size it is shown in: the pixels of some videos are not square.
    pub shown: Vec2,
    pub layout: Layout,
}

impl Format {
    fn rgba(width: u32, height: u32) -> Format {
        Format { width, height, shown: vec2(width as f32, height as f32), layout: Layout::Rgba }
    }
    pub fn bytes(&self) -> usize {
        match self.layout {
            Layout::Rgba => self.width as usize * self.height as usize * 4,
            Layout::Nv12 { stride, rows, .. } => stride as usize * (rows as usize + rows.div_ceil(2) as usize),
        }
    }
    /// Colour of a pixel of the upright picture.
    fn at(&self, data: &[u8], x: usize, y: usize) -> [u8; 3] {
        let (w, h) = (self.width as usize, self.height as usize);
        match self.layout {
            Layout::Rgba => {
                let i = (y * w + x) * 4;
                [data[i], data[i + 1], data[i + 2]]
            }
            Layout::Nv12 { stride, rows, left, top, colors, turns } => {
                let (x, y) = match turns {
                    1 => (y, w - 1 - x),
                    2 => (w - 1 - x, h - 1 - y),
                    3 => (h - 1 - y, x),
                    _ => (x, y),
                };
                let (x, y, stride) = (x + left as usize, y + top as usize, stride as usize);
                let c = stride * (rows as usize + y / 2) + x / 2 * 2;
                colors.rgb(data[y * stride + x], data[c], data[c + 1])
            }
        }
    }
    /// A small upright copy that covers `w` x `h`.
    fn small(&self, data: &[u8], w: u32, h: u32) -> Option<Image> {
        // Two samples for each pixel of the result, which is then halved.
        let k = (2.0 * (w as f32 / self.width as f32).max(h as f32 / self.height as f32)).min(1.0);
        let (sw, sh) = (((self.width as f32 * k) as u32).max(1), ((self.height as f32 * k) as u32).max(1));
        let mut px = Vec::with_capacity(sw as usize * sh as usize * 4);
        for y in 0..sh as usize {
            for x in 0..sw as usize {
                let [r, g, b] = self.at(data, x * self.width as usize / sw as usize, y * self.height as usize / sh as usize);
                px.extend([r, g, b, 255]);
            }
        }
        Image::from_rgba(sw, sh, px).map(|i| i.covering(w, h))
    }
    fn cells(&self, data: &[u8]) -> Cells {
        let (w, h) = (self.width as usize, self.height as usize);
        Cells::sample(w, h, |x, y| self.at(data, x, y).map(|v| srgb_to_linear(v as f32 / 255.0)))
    }
}

/// Reads one picture after another. It stays on the thread it was made on.
trait Decoder {
    /// Of the last picture. It can change in the middle of a video.
    fn format(&self) -> Format;
    /// Seconds from the beginning, and how long the picture stays. `None` is the end. Those that
    /// are [over](is_over) at `from` do not have to be in `data`.
    fn next(&mut self, data: &mut Vec<u8>, from: f64) -> Result<Option<(f64, f64)>, ImageError>;
    /// Go to a picture at `to` or before it.
    fn seek(&mut self, to: f64) -> Result<(), ImageError>;
    fn length(&self) -> Option<f64> {
        None
    }
}

/// Files store times in coarse steps, so this much is no difference, in seconds.
const EDGE: f64 = 0.0005;

/// Whether a picture that begins at `at` is over at `from`.
fn is_over(at: f64, lasts: f64, from: f64) -> bool {
    at + lasts <= from + EDGE
}

// --- Animated pictures -------------------------------------------------------

trait Bytes: BufRead + Seek {}
impl<T: BufRead + Seek> Bytes for T {}

type Pictures = image::Frames<'static>;

/// GIF, WebP and PNG.
struct Animation {
    open: Box<dyn Fn() -> Result<Pictures, ImageError>>,
    pictures: Pictures,
    /// Already read, to see whether there is more than one.
    ready: VecDeque<image::Frame>,
    format: Format,
    clock: f64,
}

fn broken(e: impl std::fmt::Display) -> ImageError {
    ImageError::Decode(e.to_string())
}

impl Animation {
    /// `None` if there is only one picture, or if it is of another kind.
    fn open(source: &Source, head: &[u8]) -> Option<Result<Animation, ImageError>> {
        use image::AnimationDecoder;
        use image::codecs::{gif::GifDecoder, png::PngDecoder, webp::WebPDecoder};
        let source = source.clone();
        let read = move || read(&source);
        let open: Box<dyn Fn() -> Result<Pictures, ImageError>> = if head.starts_with(b"GIF8") {
            Box::new(move || Ok(GifDecoder::new(read()?).map_err(broken)?.into_frames()))
        } else if head.starts_with(b"\x89PNG") {
            if !PngDecoder::new(read().ok()?).ok()?.is_apng().ok()? {
                return None;
            }
            Box::new(move || Ok(PngDecoder::new(read()?).and_then(PngDecoder::apng).map_err(broken)?.into_frames()))
        } else if head.starts_with(b"RIFF") && head.get(8..12) == Some(b"WEBP") {
            if !WebPDecoder::new(read().ok()?).ok()?.has_animation() {
                return None;
            }
            Box::new(move || Ok(WebPDecoder::new(read()?).map_err(broken)?.into_frames()))
        } else {
            return None;
        };
        let mut pictures = open().ok()?;
        let first = pictures.next()?.ok()?;
        let second = pictures.next()?.ok()?;
        let (w, h) = first.buffer().dimensions();
        if w.max(h) > 8192 {
            return Some(Err(ImageError::Decode(format!("{w} x {h} pixels are too many for a moving picture"))));
        }
        Some(Ok(Animation { open, pictures, ready: [first, second].into(), format: Format::rgba(w, h), clock: 0.0 }))
    }
}

impl Decoder for Animation {
    fn format(&self) -> Format {
        self.format
    }
    fn next(&mut self, data: &mut Vec<u8>, _: f64) -> Result<Option<(f64, f64)>, ImageError> {
        // What comes after a damaged place is lost, but not what was before it.
        let Some(f) = self.ready.pop_front().or_else(|| self.pictures.next()?.ok()) else { return Ok(None) };
        let (ms, per) = f.delay().numer_denom_ms();
        let ms = ms as f64 / per.max(1) as f64;
        // As in all browsers: many files say "at once" and do not mean it.
        let lasts = if ms <= 10.0 { 0.1 } else { ms / 1000.0 };
        let at = self.clock;
        self.clock += lasts;
        *data = f.into_buffer().into_raw();
        if data.len() != self.format.bytes() {
            return Err(ImageError::Decode("the pictures have different sizes".into()));
        }
        Ok(Some((at, lasts)))
    }
    fn seek(&mut self, _: f64) -> Result<(), ImageError> {
        self.pictures = (self.open)()?;
        self.ready.clear();
        self.clock = 0.0;
        Ok(())
    }
}

/// Pictures the app makes.
struct Own {
    source: Box<dyn FrameSource>,
    format: Format,
    clock: f64,
}

impl Decoder for Own {
    fn format(&self) -> Format {
        self.format
    }
    fn next(&mut self, data: &mut Vec<u8>, _: f64) -> Result<Option<(f64, f64)>, ImageError> {
        data.resize(self.format.bytes(), 0);
        let Some(secs) = self.source.next(data) else { return Ok(None) };
        let (at, lasts) = (self.clock, if secs.is_finite() { secs.max(0.001) as f64 } else { 1e9 });
        self.clock += lasts;
        Ok(Some((at, lasts)))
    }
    fn seek(&mut self, _: f64) -> Result<(), ImageError> {
        self.source.rewind();
        self.clock = 0.0;
        Ok(())
    }
}

// --- What kind of file it is --------------------------------------------------

/// Endings of videos. Which of them can be shown depends on the system.
pub(crate) const VIDEOS: [&str; 10] = ["mp4", "m4v", "mov", "webm", "mkv", "avi", "wmv", "mpg", "mpeg", "ts"];

fn read(source: &Source) -> Result<Box<dyn Bytes>, ImageError> {
    Ok(match source {
        Source::File(p) => Box::new(BufReader::new(std::fs::File::open(p).map_err(ImageError::Io)?)),
        Source::Bytes(b) => Box::new(Cursor::new(b.clone())),
        _ => return Err(ImageError::Decode("not a file".into())),
    })
}

/// By its first bytes, or by its name if they say nothing.
fn is_video(head: &[u8], path: Option<&Path>) -> bool {
    let at4 = head.get(4..8).unwrap_or_default();
    let known = at4 == b"ftyp" && !matches!(head.get(8..12), Some(b"avif" | b"avis" | b"heic" | b"heix" | b"mif1"))
        || matches!(at4, b"moov" | b"mdat" | b"wide" | b"free")
        || head.starts_with(&[0x1A, 0x45, 0xDF, 0xA3])
        || head.starts_with(b"RIFF") && head.get(8..12) == Some(b"AVI ")
        || head.starts_with(&[0x30, 0x26, 0xB2, 0x75])
        || head.starts_with(&[0, 0, 1, 0xBA])
        || head.starts_with(&[0, 0, 1, 0xB3]);
    // A transport stream begins with this letter in every packet of 188 bytes.
    known || head.first() == Some(&0x47) && path.and_then(Path::extension).is_some_and(|e| VIDEOS.iter().any(|v| e.eq_ignore_ascii_case(v)))
}

/// `None` if the source is a picture that stands still, or no picture at all.
fn decoder(source: &Source) -> Option<Result<Box<dyn Decoder>, ImageError>> {
    if let Source::Frames(make) = source {
        let source = make.make();
        let (w, h) = source.size();
        if w == 0 || h == 0 || w.max(h) > 8192 {
            return Some(Err(ImageError::Decode(format!("pictures of {w} x {h} pixels cannot be shown"))));
        }
        return Some(Ok(Box::new(Own { source, format: Format::rgba(w, h), clock: 0.0 })));
    }
    let head = head(source)?;
    if !needs_system(source, &head) {
        return Animation::open(source, &head).map(|a| a.map(|a| Box::new(a) as Box<dyn Decoder>));
    }
    #[cfg(windows)]
    return Some(video::Video::open(source).map(|v| Box::new(v) as Box<dyn Decoder>));
    #[cfg(not(windows))]
    Some(Err(ImageError::Decode("videos need Windows; elsewhere pass your own decoder to Background::frames_from".into())))
}

/// What a file begins with.
fn head(source: &Source) -> Option<Vec<u8>> {
    let mut head = Vec::new();
    read(source).ok()?.take(16).read_to_end(&mut head).ok()?;
    Some(head)
}
/// Whether this is a video, which the decoders of the system read.
fn needs_system(source: &Source, head: &[u8]) -> bool {
    let path = if let Source::File(p) = source { Some(p.as_path()) } else { None };
    !head.starts_with(b"GIF8") && is_video(head, path)
}

/// Tests that open a video wait for each other. With several decoders at work, and others drawing
/// at the same time, a driver of the graphics card can hang until Windows resets it.
#[cfg(test)]
fn alone() -> MutexGuard<'static, ()> {
    static ONE: Mutex<()> = Mutex::new(());
    ONE.lock().unwrap_or_else(PoisonError::into_inner)
}

/// One good picture of a film, for a small preview. `None` for pictures the app makes: this would
/// start its camera a second time.
pub(crate) fn still(source: &Source, w: u32, h: u32) -> Option<Result<Image, ImageError>> {
    if let Source::Frames(_) = source {
        return None;
    }
    // Decoders take much memory, and drivers of graphics cards do not like many of them to come and
    // go at once. So there is only one for all previews.
    static ONE: Mutex<()> = Mutex::new(());
    let _one = needs_system(source, &head(source)?).then(|| ONE.lock().unwrap_or_else(PoisonError::into_inner));
    let mut d = match decoder(source)? {
        Ok(d) => d,
        Err(e) => return Some(Err(e)),
    };
    // Many videos begin with black.
    let mut data = Vec::new();
    let mut take = |d: &mut dyn Decoder, to: Option<f64>| {
        if let Some(t) = to {
            d.seek(t)?;
        }
        // The first one that comes is as good as the one at that place.
        Ok(d.next(&mut data, 0.0)?.and_then(|_| d.format().small(&data, w, h)))
    };
    let later = d.length().map(|l| (l * 0.2).min(3.0));
    let good = match take(&mut *d, later) {
        Ok(None) | Err(_) if later.is_some() => take(&mut *d, Some(0.0)),
        r => r,
    };
    Some(good.and_then(|i| i.ok_or_else(|| ImageError::Decode("there is no picture in it".into()))))
}

// --- Playing -----------------------------------------------------------------

/// Which part runs, and how often.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Plan {
    pub from: f64,
    pub to: f64,
    pub repeat: Repeat,
}

/// One picture on its way to the window.
struct Shot {
    /// Seconds on the clock of the window, which never jumps back.
    due: f64,
    /// Seconds from the beginning of the file.
    at: f64,
    lasts: f64,
    round: u32,
    format: Format,
    data: Vec<u8>,
    /// Now and then: what the interface wants to know about the colours.
    cells: Option<Cells>,
}

/// Go to another place.
struct Order {
    at: f64,
    /// The time there, on the clock of the window.
    due: f64,
    rounds: u32,
    need: Need,
}

/// What is wanted from the new place on.
#[derive(Clone, Copy, PartialEq)]
enum Need {
    /// The picture there and all after it.
    Picture,
    /// Those after the picture on show, which ends there.
    Rest,
    /// Only the picture there, because the film has ended.
    Last,
}

struct Shared {
    queue: VecDeque<Shot>,
    /// Memory to use again.
    spare: Vec<Vec<u8>>,
    /// The picture the graphics card has, in case it loses it.
    shown: Option<(Vec<u8>, Format)>,
    /// All that is left of it after a long rest.
    small: Option<Image>,
    plan: Plan,
    seek: Option<Order>,
    rounds: u32,
    /// The round is over and the next has not begun.
    over: bool,
    /// The window waits for a picture.
    hungry: bool,
    /// The window shows nothing new before this time on its clock, see [`Pace::max_fps`].
    least: f64,
    /// The film stands still.
    still: bool,
    /// The one that reads the film; 0 is none. Any other has to end.
    thread: u32,
    /// How long a film stands still before it gives back its memory.
    patience: Duration,
    failed: Option<String>,
    length: Option<f64>,
}

impl Shared {
    /// Where a round begins. A part after the end of the file means all of it.
    fn from(&self) -> f64 {
        if self.length.is_some_and(|l| self.plan.from >= l - EDGE) { 0.0 } else { self.plan.from }
    }
    fn recycle(&mut self, data: Vec<u8>) {
        if self.spare.len() < AHEAD && data.capacity() > 0 && self.thread != 0 {
            self.spare.push(data);
        }
    }
    fn finished(&self) -> bool {
        self.failed.is_some() || self.over && self.seek.as_ref().is_none_or(|o| o.need == Need::Last) && !self.plan.repeat.goes_on(self.rounds)
    }
    /// Enough is decoded. Of pictures that stay for long, such as those of a slide show, one is.
    fn full(&self) -> bool {
        match (self.queue.front(), self.queue.back()) {
            (Some(f), Some(b)) => self.queue.len() >= AHEAD || b.due + b.lasts - f.due >= 1.0 && b.due + b.lasts > self.least,
            _ => false,
        }
    }
    /// There is something to do for the thread.
    fn wants(&self) -> bool {
        self.seek.is_some() || !self.full() && !self.finished()
    }
    fn order(&mut self, o: Order) {
        // Those on the way are of the old place.
        while let Some(shot) = self.queue.pop_front() {
            self.recycle(shot.data);
        }
        self.least = f64::MIN;
        self.seek = Some(o);
    }
    /// Leave out the first picture. What it says about the colours is good enough for the next.
    fn skip(&mut self) {
        let Some(f) = self.queue.pop_front() else { return };
        if let Some(next) = self.queue.front_mut() {
            next.cells = next.cells.take().or(f.cells);
        }
        self.recycle(f.data);
    }
    /// One that comes before the window shows anything new gives way to the next.
    fn push(&mut self, mut new: Shot) {
        while new.due <= self.least
            && let Some(old) = self.queue.pop_back()
        {
            new.cells = new.cells.or(old.cells);
            self.recycle(old.data);
        }
        self.queue.push_back(new);
    }
    /// Nobody needs the thread at the moment. What it decoded last may still wait for its time.
    fn rests(&self) -> bool {
        self.still || self.finished() && self.queue.is_empty()
    }
    /// Let the thread end, and keep nothing that another one can decode again.
    fn leave(&mut self) {
        // The end is only decoded, and nobody has seen it.
        self.over &= self.queue.is_empty();
        (self.thread, self.queue, self.spare) = (0, VecDeque::new(), Vec::new());
    }
}

type Channel = Arc<(Mutex<Shared>, Condvar)>;

fn lock(c: &Channel) -> MutexGuard<'_, Shared> {
    c.0.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Asks the window for a new frame.
pub(crate) type Wake = Arc<dyn Fn() + Send + Sync>;

/// Something has changed. The window only has to know if it waits for that.
fn tell(c: &Channel, mut s: MutexGuard<Shared>, wake: &Wake) {
    c.1.notify_all();
    let hungry = std::mem::take(&mut s.hungry);
    drop(s);
    if hungry {
        wake();
    }
}

/// Pictures decoded in advance. Enough to hide that some take longer than others.
const AHEAD: usize = 3;
/// How often the colours are looked at, in seconds.
const LOOK: f64 = 0.5;
/// See [`Shared::patience`].
const PATIENCE: Duration = Duration::from_secs(10);

/// The side of the window.
pub(crate) struct Film {
    channel: Channel,
    /// To read it again.
    source: Source,
    wake: Wake,
    threads: u32,
    pub format: Format,
    /// The picture on show, until the graphics card has it.
    data: Option<Vec<u8>>,
    /// Counts the pictures shown.
    pub number: u64,
    due: f64,
    at: f64,
    lasts: f64,
    round: u32,
    clock: f64,
    /// Before this the next picture must not come, see [`Pace::max_fps`].
    free: f64,
    /// When the window will come back, in seconds. `None` while it stands still.
    back_in: Option<f32>,
    cells: Cells,
    looks: u64,
    /// How many of them count for `cells`.
    seen: u32,
    moving: bool,
    ended: bool,
    /// The thread will wake the window, because it is late.
    late: bool,
    /// On the way to another place, which is shown even if the film stands still.
    jumps: bool,
    /// The picture on show is lost until the thread has it again.
    lost: bool,
    error: Option<String>,
    /// The error was passed on.
    told: bool,
}

/// How the window wants it to run in this frame.
pub(crate) struct Pace {
    /// Seconds since the last frame.
    pub elapsed: f32,
    /// 0 stands still.
    pub speed: f32,
    pub max_fps: f32,
    /// Block until the picture that should be shown is there.
    pub wait: bool,
}

/// The side of the thread.
pub(crate) struct Reel {
    channel: Channel,
    wake: Wake,
    /// Which thread it is, see [`Shared::thread`].
    number: u32,
    decoder: Box<dyn Decoder>,
    /// Another decoder can take its place later.
    again: bool,
    /// From the time in the file to the clock of the window.
    base: f64,
    /// The place it was sent to. What is before it is not shown.
    begin: f64,
    /// Begin and end of the last picture.
    last: f64,
    end: f64,
    /// The end of the last picture that was read, also of those before `begin`. Unlike `end` it is
    /// not cut to the part.
    passed: f64,
    looked: f64,
    /// Pictures of this round so far.
    got: u32,
}

/// Open a film and decode its first picture. `None` if the source is something else.
pub(crate) fn open(source: &Source, plan: Plan, wake: Wake) -> Option<Result<(Film, Reel), ImageError>> {
    Some(decoder(source)?.and_then(|d| begin(d, source, plan, wake)))
}

fn begin(mut d: Box<dyn Decoder>, source: &Source, plan: Plan, wake: Wake) -> Result<(Film, Reel), ImageError> {
    let known = d.length();
    let (mut length, mut start) = (known, plan.from);
    let mut data = Vec::new();
    let mut first = |d: &mut dyn Decoder, from: f64| {
        let mut end = 0.0;
        if from > 0.0 {
            d.seek(from)?;
        }
        while let Some((at, lasts)) = d.next(&mut data, from)? {
            if !is_over(at, lasts, from) {
                return Ok(Ok((at, lasts)));
            }
            end = at + lasts;
        }
        Ok::<_, ImageError>(Err(end))
    };
    let (at, lasts) = match first(&mut *d, start)? {
        Ok(found) => found,
        Err(end) if start > 0.0 => {
            log::warn!("the wallpaper is shorter than {start} seconds, so all of it is shown");
            // Never more than `start`, which would then be a place in it.
            length = Some(if end > 0.0 { end } else { known.unwrap_or(start).min(start) });
            start = 0.0;
            d.seek(0.0)?;
            first(&mut *d, 0.0)?.map_err(|_| nothing())?
        }
        Err(_) => return Err(nothing()),
    };
    let passed = at + lasts;
    let (at, lasts) = cut(at, lasts, start, plan.to, true);
    let format = d.format();
    let cells = format.cells(&data);
    let channel: Channel = Arc::new((
        Mutex::new(Shared {
            queue: VecDeque::new(),
            spare: Vec::new(),
            shown: None,
            small: None,
            plan,
            seek: None,
            rounds: 0,
            over: false,
            hungry: false,
            least: f64::MIN,
            still: false,
            thread: 1,
            patience: PATIENCE,
            failed: None,
            length,
        }),
        Condvar::new(),
    ));
    let film = Film {
        channel: channel.clone(),
        source: source.clone(),
        wake: wake.clone(),
        threads: 1,
        format,
        data: Some(data),
        number: 1,
        due: 0.0,
        at,
        lasts,
        round: 0,
        clock: 0.0,
        free: 0.0,
        back_in: None,
        cells,
        looks: 1,
        seen: 1,
        moving: false,
        ended: false,
        late: false,
        jumps: false,
        lost: false,
        error: None,
        told: false,
    };
    let reel = Reel { base: -at, begin: at, last: at, end: at + lasts, passed, looked: at, got: 1, ..Reel::new(channel, wake, 1, d, source) };
    Ok((film, reel))
}

fn nothing() -> ImageError {
    ImageError::Decode("there is no picture in it".into())
}

/// What there is to see of a picture between two places. The first one stands for what is missing
/// before it as well.
fn cut(at: f64, lasts: f64, from: f64, to: f64, first: bool) -> (f64, f64) {
    let a = if first { from } else { at.max(from) };
    let z = if at < to - EDGE { (at + lasts).min(to) } else { to };
    (a, (z - a).max(2.0 * EDGE))
}

impl Reel {
    fn new(channel: Channel, wake: Wake, number: u32, decoder: Box<dyn Decoder>, source: &Source) -> Reel {
        Reel { channel, wake, number, decoder, again: source.can_be_read_again(), base: 0.0, begin: 0.0, last: 0.0, end: 0.0, passed: 0.0, looked: f64::MIN, got: 0 }
    }

    /// Decode until the window does not want the film any more. The window is woken when a
    /// picture arrives that it waits for.
    pub fn run(mut self) {
        let (channel, wake, number) = (self.channel.clone(), self.wake.clone(), self.number);
        // A mistake of the app must not leave the window waiting.
        let work = std::panic::AssertUnwindSafe(move || self.work());
        if std::panic::catch_unwind(work).is_err() {
            stop(&channel, number, "the decoder failed".into(), &wake, true);
        }
    }

    fn work(&mut self) {
        // Looking for the first picture of a new place, and how often in vain.
        let (mut looking, mut vain, mut rested) = (false, 0, false);
        loop {
            let mut s = lock(&self.channel);
            while s.thread == self.number && !looking && !s.wants() {
                if rested || !s.rests() {
                    s = self.channel.1.wait(s).unwrap_or_else(PoisonError::into_inner);
                    continue;
                }
                let patience = s.patience;
                let (guard, time) = self.channel.1.wait_timeout(s, patience).unwrap_or_else(PoisonError::into_inner);
                s = guard;
                if !time.timed_out() || s.wants() || s.thread != self.number || !s.rests() {
                    continue;
                }
                rested = true;
                s.spare = Vec::new();
                if self.again {
                    let shown = s.shown.take();
                    s.leave();
                    drop(s);
                    let small = shown.and_then(|(data, f)| f.small(&data, PREVIEW.0, PREVIEW.1));
                    lock(&self.channel).small = small;
                    return;
                }
            }
            if s.thread != self.number {
                return;
            }
            rested = false;
            // A place in the file, and its time on the clock of the window.
            let mut place = None;
            if let Some(o) = s.seek.take() {
                place = Some((o.at, o.due));
                (self.got, vain) = ((o.need == Need::Rest) as u32, 0);
                let last = o.need == Need::Last;
                (s.rounds, s.over) = (if last { s.rounds.max(o.rounds + 1) } else { o.rounds }, last);
            } else if !looking && std::mem::take(&mut s.over) {
                place = Some((s.from(), self.base + self.end));
                self.got = 0;
            }
            let mut data = s.spare.pop().unwrap_or_default();
            drop(s);

            let mut ready = Ok(());
            if let Some((at, due)) = place {
                looking = true;
                ready = self.go(at, due);
            }
            let next = ready.and_then(|_| self.decoder.next(&mut data, self.begin));
            let mut cells = None;
            if let Ok(Some((at, lasts))) = next {
                self.passed = self.passed.max(at + lasts);
                if self.last == self.begin && is_over(at, lasts, self.begin) {
                    lock(&self.channel).recycle(data);
                    continue;
                }
                if (at - self.looked).abs() >= LOOK || lasts >= LOOK {
                    self.looked = at;
                    cells = Some(self.decoder.format().cells(&data));
                }
            }

            let mut s = lock(&self.channel);
            if s.thread != self.number || s.seek.is_some() {
                // It was meant for another place.
                s.recycle(data);
                continue;
            }
            let to = s.plan.to;
            match next {
                Ok(Some((at, lasts))) if at < to - EDGE || self.got == 0 => {
                    // Some files have wrong times. It never runs backwards.
                    let at = if self.got == 0 { at } else { at.max(self.last) };
                    let (at, lasts) = cut(at, lasts, self.last, to, self.got == 0);
                    (looking, vain) = (false, 0);
                    self.got += 1;
                    (self.last, self.end) = (at, at + lasts);
                    let due = at + self.base;
                    let round = s.rounds;
                    s.push(Shot { due, at, lasts, round, format: self.decoder.format(), data, cells });
                    if due + lasts > s.least {
                        tell(&self.channel, s, &self.wake);
                    } else {
                        // The next one takes its place, so nobody has to know.
                        self.channel.1.notify_all();
                    }
                }
                Ok(None) if self.got == 0 && vain == 0 => {
                    s.recycle(data);
                    vain = 1;
                    // It is shorter than it was said to be.
                    if self.passed > 0.0 {
                        s.length = Some(self.passed);
                    }
                    let from = s.from();
                    let at = if self.begin > s.plan.from { (self.passed - 2.0 * EDGE).max(from) } else { from };
                    drop(s);
                    let due = self.begin + self.base;
                    if let Err(e) = self.go(at, due) {
                        stop(&self.channel, self.number, e.to_string(), &self.wake, false);
                        looking = false;
                    }
                }
                Ok(None) | Err(_) if self.got == 0 => {
                    drop(s);
                    looking = false;
                    stop(&self.channel, self.number, next.err().unwrap_or_else(nothing).to_string(), &self.wake, false);
                }
                // The end, or a damaged place, which is the end as well.
                end => {
                    looking = false;
                    match end {
                        // What is missing up to the end of the part counts as well.
                        Ok(Some(_)) => self.end = to,
                        // The length in the file is often that of the sound.
                        Ok(None) => s.length = Some(if self.passed > 0.0 { self.passed } else { self.end }),
                        Err(_) => {}
                    }
                    s.recycle(data);
                    s.over = true;
                    s.rounds += 1;
                    if s.finished() {
                        tell(&self.channel, s, &self.wake);
                    } else {
                        self.channel.1.notify_all();
                    }
                }
            }
        }
    }

    fn go(&mut self, at: f64, due: f64) -> Result<(), ImageError> {
        (self.base, self.begin, self.last, self.end) = (due - at, at, at, at);
        (self.passed, self.looked) = (0.0, f64::MIN);
        self.decoder.seek(at)
    }
}

/// There are no more pictures from here on. `gone` if the thread ends as well.
fn stop(channel: &Channel, number: u32, why: String, wake: &Wake, gone: bool) {
    let mut s = lock(channel);
    if s.thread == number {
        s.failed = Some(why);
        if gone {
            s.thread = 0;
        }
        tell(channel, s, wake);
    }
}

impl Film {
    /// Move on. Returns whether something has changed that the app can ask for: it runs or
    /// stands still, or it has ended.
    pub fn advance(&mut self, pace: &Pace) -> bool {
        let before = (self.moving, self.ended);
        let runs = pace.speed > 0.0;
        let channel = self.channel.clone();
        let mut s = lock(&channel);
        if s.still == runs {
            s.still = !runs;
            channel.1.notify_all();
        }
        if !runs && !self.jumps {
            (self.moving, self.late, self.back_in, s.hungry) = (false, false, None, false);
            return before.0;
        }
        if s.thread == 0 && s.failed.is_none() && (self.jumps || !s.finished()) {
            self.start(&mut s);
        }
        // Time in which nobody drew anything does not count.
        let elapsed = pace.elapsed.min(self.back_in.map_or(0.0, |b| b + 0.25));
        self.clock += (elapsed * pace.speed.max(0.0)) as f64;
        if self.late && !pace.wait {
            // Neither does that in which the picture was missing, or some would be left out now.
            self.clock = self.clock.min((self.due + self.lasts).max(self.free));
        }
        // A little early is better than one picture of the screen late. While it stands still this
        // is about one that is due now, give or take what is lost in calculating.
        let now = self.clock + if runs { 0.004 } else { EDGE };
        let limit = pace.max_fps > 0.0 && runs && !self.jumps;
        let gap = if limit { (pace.speed / pace.max_fps) as f64 } else { 0.0 };
        self.free = self.free.min(now + gap);
        let mut least = if limit { self.free } else { f64::MIN };
        loop {
            // There is no time to show the first one.
            while runs && s.queue.get(1).is_some_and(|f| f.due <= least.max(now)) {
                s.skip();
                channel.1.notify_all();
            }
            let known = s.queue.back().map_or(self.due + self.lasts, |b| b.due + b.lasts);
            let missing = if self.jumps && s.queue.is_empty() { s.failed.is_none() } else { runs && known <= now && !s.finished() };
            if pace.wait && missing {
                if s.thread == 0 {
                    self.start(&mut s);
                }
                // Even one that stays for long is over by then, so the thread has to go on.
                s.least = s.least.max(now);
                channel.1.notify_all();
                let (guard, time) = channel.1.wait_timeout(s, Duration::from_secs(10)).unwrap_or_else(PoisonError::into_inner);
                s = guard;
                if time.timed_out() {
                    break;
                }
                continue;
            }
            if s.queue.front().is_none_or(|f| f.due > now || now < least) {
                break;
            }
            let Some(f) = s.queue.pop_front() else { break };
            let old = s.shown.take().map(|o| o.0);
            [old, self.data.replace(f.data)].into_iter().flatten().for_each(|d| s.recycle(d));
            (self.due, self.at, self.lasts, self.round, self.format) = (f.due, f.at, f.lasts, f.round, f.format);
            let jumped = std::mem::take(&mut self.jumps);
            self.lost = false;
            self.free = least.max(f.due) + gap;
            if limit {
                least = self.free;
            }
            self.number += 1;
            if let Some(c) = f.cells {
                // Slowly, so that the theme does not follow every flash. One that stays for a
                // second, at this speed, counts alone.
                (self.looks, self.seen) = (self.looks + 1, if jumped { 1 } else { self.seen + 1 });
                let alone = f.lasts.max(gap) >= (1.0 - EDGE) * pace.speed as f64;
                self.cells.towards(&c, if alone { 1.0 } else { 1.0 / self.seen.min(8) as f32 });
            }
            channel.1.notify_all();
        }
        if s.queue.is_empty()
            && let Some(e) = &s.failed
        {
            self.jumps = false;
            if !std::mem::replace(&mut self.told, true) {
                self.error = Some(e.clone());
            }
        }
        let next = s.queue.front().map(|f| f.due.max(least));
        // The earliest time for another picture.
        let end = (self.due + self.lasts).max(least);
        if next.is_none() {
            self.clock = self.clock.min(end);
        }
        // The thread wakes the window. Until then the clock stands still, so that nothing is
        // left out. While there is time it need not be asked.
        let more = next.is_some() || !s.finished();
        self.late = next.is_none() && more && (end - self.clock) < 0.1 * pace.speed as f64;
        s.hungry = self.late || self.jumps;
        s.least = least;
        // The last picture has its time as well.
        self.moving = runs && (more || self.clock + 0.001 < end);
        // One that is only brought back does not run again.
        self.ended &= self.jumps;
        self.ended |= !more && self.clock + 0.001 >= end;
        let until = next.unwrap_or(if self.late { self.clock } else { end });
        self.back_in = self.moving.then(|| ((until - self.clock).max(0.0) as f32 / pace.speed).min(3600.0));
        (self.moving, self.ended) != before
    }

    /// Let another thread read it. The last one has left.
    fn start(&mut self, s: &mut Shared) {
        if s.seek.is_none() {
            s.order(if self.jumps { self.back() } else { self.on() });
        }
        self.threads += 1;
        s.thread = self.threads;
        let (channel, source, wake, number) = (self.channel.clone(), self.source.clone(), self.wake.clone(), self.threads);
        std::thread::spawn(move || {
            let made = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| decoder(&source)));
            match made.unwrap_or(None).unwrap_or_else(|| Err(nothing())) {
                Ok(d) => Reel::new(channel, wake, number, d, &source).run(),
                Err(e) => stop(&channel, number, e.to_string(), &wake, true),
            }
        });
    }

    /// To the picture that should be on show.
    fn back(&self) -> Order {
        let place = self.at + (self.clock - self.due).clamp(0.0, self.lasts);
        // At the end itself there is nothing.
        let at = place.min(self.at + self.lasts - 2.0 * EDGE).max(self.at);
        Order { at, due: self.clock - (place - at), rounds: self.round, need: if self.ended { Need::Last } else { Need::Picture } }
    }
    /// To what comes after it.
    fn on(&self) -> Order {
        Order { at: self.at + self.lasts, due: self.due + self.lasts, rounds: self.round, need: Need::Rest }
    }

    /// Seconds until the next picture, if it is there.
    pub fn next_in(&self) -> Option<f32> {
        self.back_in.filter(|_| self.moving && !self.late)
    }

    pub fn set_plan(&mut self, plan: Plan) {
        let mut s = lock(&self.channel);
        let old = std::mem::replace(&mut s.plan, plan);
        if old == plan {
            return;
        }
        self.channel.1.notify_all();
        if (old.from, old.to) == (plan.from, plan.to) {
            return;
        }
        let from = s.from();
        if s.failed.is_some() {
            // The trouble may be in the old part.
            drop(s);
            return self.go(from, 0);
        }
        let outside = |at, lasts| is_over(at, lasts, from) || at >= plan.to - EDGE;
        if outside(self.at, self.lasts) {
            drop(s);
            return self.go(from, self.round);
        }
        self.lasts = self.lasts.min(plan.to - self.at);
        // The picture on show covers the beginning of the new part, but the place is before it.
        let early = !self.jumps && self.at + (self.clock - self.due).clamp(0.0, self.lasts) < from - EDGE;
        if early {
            (self.lasts, self.at, self.due) = (self.lasts - (from - self.at), from, self.clock);
        }
        // What is on the way belongs to the old part.
        let mut last = self.at;
        let stale = early || s.queue.iter().any(|f| outside(f.at, f.lasts) || std::mem::replace(&mut last, f.at) > f.at);
        if self.jumps && stale {
            drop(s);
            self.go(self.at, self.round);
        } else if !self.jumps && (stale || s.over) {
            s.order(self.on());
        }
    }
    pub fn seek(&mut self, to: f64) {
        self.go(to, 0);
    }
    fn go(&mut self, to: f64, rounds: u32) {
        let mut s = lock(&self.channel);
        if !self.source.can_be_read_again() && (s.failed.is_some() || to.is_infinite() && s.length.is_none()) {
            // Nor is there an end of a camera to go to.
            return;
        }
        let from = s.from();
        let to = to.clamp(from, (s.plan.to.min(s.length.unwrap_or(f64::MAX)) - 2.0 * EDGE).max(from));
        s.order(Order { at: to, due: self.clock, rounds, need: Need::Picture });
        s.failed = None;
        (self.due, self.at, self.lasts, self.round) = (self.clock, to, 0.0, rounds);
        (self.jumps, self.ended, self.told) = (true, false, false);
        self.channel.1.notify_all();
    }

    /// Nobody sees it for a while: end the thread and give back the decoder and all pictures.
    /// Returns a small copy of the one on show. It goes on by itself, or with [`again`](Self::again)
    /// if the graphics card does not have that one either. What an app makes stays, because it cannot be
    /// made again.
    pub fn rest(&mut self) -> Option<Image> {
        let mut s = lock(&self.channel);
        s.spare = Vec::new();
        if !self.source.can_be_read_again() {
            return None;
        }
        // The graphics card has never had this one.
        self.lost |= self.data.is_some();
        let (data, shown, small) = (self.data.take().map(|d| (d, self.format)), s.shown.take(), s.small.take());
        s.leave();
        self.channel.1.notify_all();
        drop(s);
        data.or(shown).and_then(|(d, f)| f.small(&d, PREVIEW.0, PREVIEW.1)).or(small)
    }
    /// The graphics card has lost the picture on show. It comes back at once if it is still in
    /// memory. Otherwise the thread has to decode it again, and [`is_lost`](Self::is_lost) says
    /// so. Returns a small copy of it if there is one that is newer than those before.
    pub fn again(&mut self) -> Option<Image> {
        let mut s = lock(&self.channel);
        if self.data.is_none() {
            self.data = s.shown.take().map(|o| o.0);
        }
        if self.data.is_some() {
            return None;
        }
        (self.lost, self.number) = (true, self.number + 1);
        if !self.jumps && s.failed.is_none() {
            s.order(self.back());
            self.jumps = true;
            self.channel.1.notify_all();
        }
        s.small.take()
    }
    pub fn is_lost(&self) -> bool {
        self.lost
    }

    pub fn playback(&self) -> Playback {
        Playback {
            position: (self.at + (self.clock - self.due).clamp(0.0, self.lasts)) as f32,
            length: lock(&self.channel).length.map(|l| l as f32),
            size: self.format.shown,
            playing: self.moving,
            ended: self.ended,
        }
    }
    /// There are no more pictures, and nobody has tried it again.
    pub fn has_failed(&self) -> bool {
        lock(&self.channel).failed.is_some()
    }
    /// Why there are no more pictures, once.
    pub fn take_error(&mut self) -> Option<String> {
        self.error.take()
    }
    /// Goes up when [`cells`](Self::cells) may be different.
    pub fn looks(&self) -> u64 {
        self.looks
    }
    pub fn cells(&self) -> &Cells {
        &self.cells
    }
    /// What the graphics card does not have yet.
    pub fn data(&self) -> Option<&[u8]> {
        self.data.as_deref()
    }
    pub fn uploaded(&mut self) {
        if let Some(d) = self.data.take() {
            let mut s = lock(&self.channel);
            s.small = None;
            if let Some((old, _)) = s.shown.replace((d, self.format)) {
                s.recycle(old);
            }
        }
    }
    pub fn small(&self, w: u32, h: u32) -> Option<Image> {
        self.format.small(self.data.as_ref()?, w, h)
    }
    pub fn new_id() -> u64 {
        // Far away from those of pictures.
        static NEXT: AtomicU64 = AtomicU64::new(1 << 62);
        NEXT.fetch_add(1, Ordering::Relaxed)
    }

    /// The thread is about to wake the window.
    pub fn is_late(&self) -> bool {
        self.late || self.jumps
    }
    /// Give the thread the time to work ahead (for tests).
    pub fn catch_up(&self) {
        let until = Instant::now() + Duration::from_secs(5);
        let mut s = lock(&self.channel);
        while s.thread != 0 && s.wants() && Instant::now() < until {
            s = self.channel.1.wait_timeout(s, Duration::from_millis(100)).unwrap_or_else(PoisonError::into_inner).0;
        }
    }
}

impl Drop for Film {
    fn drop(&mut self) {
        lock(&self.channel).leave();
        self.channel.1.notify_all();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::background::Background;
    use crate::testing::Harness;
    use std::sync::atomic::AtomicUsize;

    const RED: [u8; 3] = [255, 0, 0];
    const LIME: [u8; 3] = [0, 255, 0];
    const BLUE: [u8; 3] = [0, 0, 255];

    /// Pictures with a begin and a length each. The red of a picture is its number.
    #[derive(Clone)]
    struct Fake {
        pictures: Vec<(f64, f64)>,
        next: usize,
        /// What the file says, which can be wrong.
        length: Option<f64>,
        /// Pictures after this one are twice as large.
        grows: usize,
        asked: Arc<AtomicUsize>,
    }

    fn fake(pictures: &[(f64, f64)]) -> Fake {
        Fake { pictures: pictures.into(), next: 0, length: None, grows: usize::MAX, asked: Arc::default() }
    }

    impl Decoder for Fake {
        fn format(&self) -> Format {
            if self.next > self.grows { Format::rgba(4, 4) } else { Format::rgba(2, 2) }
        }
        fn next(&mut self, data: &mut Vec<u8>, _: f64) -> Result<Option<(f64, f64)>, ImageError> {
            self.asked.fetch_add(1, Ordering::Relaxed);
            let Some(p) = self.pictures.get(self.next) else { return Ok(None) };
            self.next += 1;
            *data = [self.next as u8, 0, 0, 255].repeat(self.format().bytes() / 4);
            Ok(Some(*p))
        }
        fn seek(&mut self, to: f64) -> Result<(), ImageError> {
            self.next = self.pictures.iter().rposition(|p| p.0 <= to).unwrap_or(0);
            Ok(())
        }
        fn length(&self) -> Option<f64> {
            self.length
        }
    }

    fn plan(from: f64, to: f64) -> Plan {
        Plan { from, to, repeat: Repeat::Forever }
    }
    fn play(f: Fake, plan: Plan) -> Film {
        // It cannot be opened again, so that a test would see that.
        let (mut film, reel) = begin(Box::new(f.clone()), &Source::Bytes(Vec::new().into()), plan, Arc::new(|| ())).unwrap();
        // The decoder of a reel stays on its thread, so this one gets another.
        let (channel, base, begin, end) = (reel.channel.clone(), reel.base, reel.begin, reel.end);
        std::thread::spawn(move || {
            let mut d = Box::new(f);
            // Up to where the first one is.
            while d.next(&mut Vec::new(), 0.0).unwrap().is_some_and(|(at, lasts)| is_over(at, lasts, begin)) {}
            Reel { base, begin, last: begin, end, got: 1, ..Reel::new(channel, Arc::new(|| ()), 1, d, &Source::Bytes(Vec::new().into())) }.run();
        });
        // Its time begins with the first frame.
        pass(&mut film, 0.0);
        film
    }
    const STILL: Pace = Pace { elapsed: 0.1, speed: 0.0, max_fps: 0.0, wait: true };
    fn pass(f: &mut Film, elapsed: f32) -> (f64, u8) {
        f.advance(&Pace { elapsed, speed: 1.0, max_fps: 0.0, wait: true });
        let red = f.data.as_ref().map_or(0, |d| d[0]);
        (f.playback().position as f64, red)
    }

    #[test]
    fn gaps_and_wrong_times() {
        // Nothing from 0.2 to 0.6, and one that is said to come before the one before it.
        let f = &mut play(fake(&[(0.0, 0.1), (0.1, 0.1), (0.6, 0.1), (0.5, 0.1), (0.7, 0.1)]), plan(0.0, f64::MAX));
        for round in 0..3 {
            let mut last = -1.0;
            for i in 0..16 {
                let (at, red) = pass(f, if round + i == 0 { 0.025 } else { 0.05 });
                let clock = i as f64 * 0.05 + 0.025;
                assert!(at >= last, "round {round}: {at} after {last}");
                last = at;
                match clock {
                    ..0.1 => assert_eq!(red, 1),
                    0.1..0.6 => assert_eq!(red, 2, "at {clock}"),
                    0.6..0.7 => assert!(red == 3 || red == 4, "{red} at {clock}"),
                    _ => assert_eq!(red, 5, "at {clock}"),
                }
            }
        }
    }

    /// A round never takes no time, or the thread would work for nothing for ever.
    #[test]
    fn a_part_without_the_beginning_of_a_picture() {
        let f = fake(&[(0.0, 1.0), (1.0, 1.0)]);
        let asked = f.asked.clone();
        let f = &mut play(f, plan(0.2, 0.6));
        for i in 0..40 {
            let (at, red) = pass(f, if i == 0 { 0.05 } else { 0.1 });
            assert!((at - (0.2 + (i as f64 * 0.1 + 0.05) % 0.4)).abs() < 0.01, "{i}: {at}");
            assert_eq!(red, 1);
        }
        f.catch_up();
        let n = asked.load(Ordering::Relaxed);
        assert!(n < 50, "asked {n} times for ten rounds");
        std::thread::sleep(Duration::from_millis(50));
        assert_eq!(asked.load(Ordering::Relaxed), n);
    }

    #[test]
    fn a_file_that_is_shorter_than_it_says() {
        let short = || Fake { length: Some(10.0), ..fake(&[(0.0, 0.5), (0.5, 0.5)]) };
        // From the start, and changed while it runs.
        let whole = |f: &mut Film, name: &str| {
            for (elapsed, want) in [(0.25, 1), (0.5, 2), (0.5, 1), (0.5, 2)] {
                assert_eq!(pass(f, elapsed).1, want, "{name}");
            }
            assert_eq!(f.playback().length, Some(1.0), "{name}");
        };
        whole(&mut play(short(), plan(5.0, 7.0)), "opened");
        let f = &mut play(short(), plan(0.0, f64::MAX));
        pass(f, 0.1);
        f.set_plan(plan(5.0, 7.0));
        pass(f, 0.0);
        whole(f, "changed");
        // To a place that is not there: the end of what is.
        let f = &mut play(short(), plan(0.0, f64::MAX));
        f.seek(8.0);
        f.advance(&STILL);
        assert_eq!(f.data.as_ref().unwrap()[0], 2);
        pass(f, 0.0);
        assert_eq!(pass(f, 0.3).1, 1);
    }

    #[test]
    fn another_size_in_the_middle() {
        let f = &mut play(Fake { grows: 1, ..fake(&[(0.0, 0.5), (0.5, 0.5)]) }, plan(0.0, f64::MAX));
        for i in 0..6 {
            pass(f, if i == 0 { 0.25 } else { 0.5 });
            let side = if i % 2 == 0 { 2 } else { 4 };
            assert_eq!((f.format.width, f.data.as_ref().unwrap().len()), (side, (side * side * 4) as usize));
        }
    }

    #[test]
    fn another_part_leaves_out_what_was_on_its_way() {
        let tenths: Vec<_> = (0..20).map(|i| (i as f64 / 10.0, 0.1)).collect();
        let f = &mut play(fake(&tenths), plan(0.0, 2.0));
        pass(f, 0.05);
        f.catch_up();
        f.set_plan(plan(0.0, 0.2));
        for _ in 0..12 {
            let (at, red) = pass(f, 0.1);
            assert!(at < 0.2 && red <= 2, "picture {red} at {at}");
        }
        // More of it again.
        f.set_plan(plan(0.0, 2.0));
        let most = (0..15).map(|_| pass(f, 0.1).1).max();
        assert!(most > Some(10), "{most:?}");
    }

    /// What is on show only depends on the time that has passed, whatever the film is like and
    /// however often the window draws.
    #[test]
    fn the_right_picture_at_every_time() {
        let mut seed = 0x9E3779B97F4A7C15u64;
        let mut some = |n: usize| {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            (seed >> 20) as usize % n
        };
        for case in 0..300 {
            let kind = some(4);
            let mut pictures = vec![(0.0, 0.0)];
            for i in 0..=some(12) {
                let lasts = [1.0 / 60.0, 1.0 / 25.0, 0.01 + some(300) as f64 / 1000.0, 0.5 + some(5000) as f64 / 1000.0][kind];
                pictures.resize(i + 1, (pictures.last().map_or(0.0, |p| p.0 + p.1), lasts));
                pictures[i].1 = lasts;
            }
            let length = pictures.last().map_or(0.0, |p| p.0 + p.1);
            let from = if some(2) == 0 { 0.0 } else { length * some(80) as f64 / 100.0 };
            let to = if some(2) == 0 { f64::MAX } else { from + 0.02 + length * some(100) as f64 / 100.0 };
            let times = some(6) as u32;
            let (speed, max_fps, idle) = ([1.0, 1.0, 0.25, 2.0][some(4)], [0.0, 0.0, 10.0, 24.0][some(4)], some(2) == 0);
            let repeat = if times == 0 || times > 3 { Repeat::Forever } else { Repeat::Times(times) };
            let what = format!("case {case}: {pictures:?} from {from} to {to} {repeat:?} speed {speed} max_fps {max_fps} idle {idle}");
            let f = &mut play(fake(&pictures), Plan { from, to, repeat });
            let pace = |elapsed| Pace { elapsed, speed: speed as f32, max_fps, wait: !idle };
            f.advance(&pace(0.0));
            let round = to.min(length) - from;
            let gap = if max_fps > 0.0 { speed / max_fps as f64 } else { 0.0 };
            let (mut time, mut first) = (0.0, f.number);
            for i in 0..120 {
                let elapsed = if idle { f.back_in.unwrap_or(0.3) } else { [0.003f32, 0.0167, 0.1][some(3)].min(f.back_in.map_or(9.0, |b| b + 0.2)) };
                if idle {
                    f.catch_up();
                }
                f.advance(&pace(elapsed));
                time += elapsed as f64 * speed;
                let p = f.playback();
                let (at, end) = (p.position as f64, if repeat == Repeat::Forever { f64::MAX } else { times as f64 * round });
                let want = if time >= end { from + round } else { from + time % round };
                let off = (at - want).abs();
                let near = 0.01 + gap + i as f64 * 1e-4;
                assert!(off < near || time < end && (off - round).abs() < near, "{what}: at {at} instead of {want}");
                assert!(p.playing != p.ended, "{what}: {p:?}");
                assert!(if p.ended { time > end - near } else { time < end + 2.0 * near }, "{what}: {p:?} after {time} of {end}");
                assert_eq!(f.take_error(), None, "{what}");
                let shown = pictures[f.data.as_ref().unwrap()[0] as usize - 1];
                assert!(gap > 0.0 || (shown.0 - near..shown.0 + shown.1 + near).contains(&at), "{what}: {shown:?} at {at}");
                first = first.min(f.number);
                assert!(gap == 0.0 || ((f.number - first) as f64) < time / gap + 2.0, "{what}: too many pictures");
            }
        }
    }

    /// Slides that stay for longer than the thread works ahead, and several of them at once.
    #[test]
    fn many_slides_at_once_do_not_wait_for_each_other() {
        let start = Instant::now();
        let f = &mut play(fake(&[(0.0, 2.0), (2.0, 2.0), (4.0, 2.0)]), plan(0.0, f64::MAX));
        let mut time = 0.0;
        for _ in 0..5 {
            f.catch_up();
            let elapsed = f.back_in.unwrap() + 0.2;
            f.advance(&Pace { elapsed, speed: 20.0, max_fps: 0.0, wait: true });
            time += elapsed as f64 * 20.0;
            let p = f.playback().position as f64;
            assert!((p - time % 6.0).abs() < 0.01 && f.data.as_ref().unwrap()[0] == 1 + (p / 2.0) as u8, "{p} after {time}");
        }
        assert!(start.elapsed() < Duration::from_secs(5), "{:?}", start.elapsed());
    }

    /// The end of a part is not the end of the file.
    #[test]
    fn a_part_that_ends_in_the_last_picture() {
        let two = || fake(&[(0.0, 1.0), (1.0, 1.0)]);
        for (from, to) in [(0.0, 1.5), (0.5, 1.2), (1.2, 1.7)] {
            let f = &mut play(two(), plan(from, to));
            (0..40).for_each(|_| _ = pass(f, 0.1));
            assert_eq!(f.playback().length, Some(2.0), "{from} to {to}");
            f.seek(1.9);
            f.set_plan(plan(1.8, 1.95));
            for _ in 0..5 {
                let (at, red) = pass(f, 0.04);
                assert!(red == 2 && (1.8..=1.951).contains(&at), "{red} at {at}");
            }
        }
        // It begins exactly where the file ends, as far as files know that.
        for end in [1.9999999, 2.0, 2.0000001] {
            let f = &mut play(fake(&[(0.0, 1.0), (1.0, end - 1.0)]), plan(2.0, 3.0));
            for i in 0..50 {
                let (at, red) = pass(f, 0.1);
                assert!((at - (i as f64 * 0.1 + 0.1) % 2.0).abs() < 0.01 || at > 1.99, "{end}: {at} in step {i}");
                assert_eq!(red, if at < 0.999 { 1 } else { 2 });
            }
            assert!(f.take_error().is_none() && f.playback().playing);
        }
    }

    #[test]
    fn a_part_that_begins_later_in_the_picture_on_show() {
        let f = &mut play(fake(&[(0.0, 2.0), (2.0, 1.0)]), plan(0.0, f64::MAX));
        pass(f, 0.3);
        f.catch_up();
        f.set_plan(plan(1.5, f64::MAX));
        assert_eq!(pass(f, 0.0), (1.5, 1));
        f.catch_up();
        let (at, red) = pass(f, 0.4);
        assert!((at - 1.9).abs() < 0.01 && red == 1, "{red} at {at}");
        let (at, red) = pass(f, 0.3);
        assert!((at - 2.2).abs() < 0.01 && red == 2, "{red} at {at}");
    }

    /// The clock has any value when a film stops, and times are not exact.
    #[test]
    fn every_place_is_shown_while_it_stands_still() {
        let f = &mut play(fake(&[(0.0, 10.0), (10.0, 10.0), (20.0, 10.0)]), plan(0.0, f64::MAX));
        for i in 0..100 {
            f.clock = i as f64 / 7.0;
            let to = (i * 7 % 30) as f64 / 1.03;
            f.seek(to);
            f.advance(&STILL);
            assert!(!f.jumps && f.data.as_ref().unwrap()[0] == 1 + (to / 10.0) as u8, "{to} at {}", f.clock);
        }
    }

    fn gif(plan: Plan) -> Film {
        let (send, get) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let source = Source::Bytes(include_bytes!("../tests/media/three.gif").as_slice().into());
            let (film, reel) = open(&source, plan, Arc::new(|| ())).unwrap().unwrap();
            send.send(film).unwrap();
            reel.run();
        });
        let mut film = get.recv().unwrap();
        pass(&mut film, 0.0);
        film
    }
    #[track_caller]
    fn near(got: &[u8], want: [u8; 3]) {
        assert!(got.iter().zip(want).all(|(a, b)| a.abs_diff(b) <= 6), "{:?} instead of {want:?}", &got[..3]);
    }
    /// The corners of the test pictures are not of one colour.
    fn center(f: &Film) -> [u8; 3] {
        f.format.at(f.data.as_ref().unwrap(), 80, 45)
    }
    /// Whether the thread and all it has in memory are gone.
    fn is_gone(c: &Channel) -> bool {
        let start = Instant::now();
        while Arc::strong_count(c) > 2 {
            if start.elapsed() > Duration::from_secs(5) {
                return false;
            }
            std::thread::sleep(Duration::from_millis(1));
        }
        true
    }

    #[test]
    fn one_that_stands_still_for_long_gives_back_its_memory() {
        let film = &mut gif(plan(0.0, f64::MAX));
        let c = film.channel.clone();
        lock(&c).patience = Duration::from_millis(20);
        pass(film, 0.7);
        near(&center(film), LIME);
        film.uploaded();
        assert!(lock(&c).shown.is_some());
        film.advance(&STILL);
        assert!(is_gone(&c));
        {
            let s = lock(&c);
            assert!(s.thread == 0 && s.queue.is_empty() && s.spare.is_empty() && s.shown.is_none());
            near(s.small.as_ref().unwrap().pixels(), LIME);
        }
        // It costs nothing, and goes on where it was.
        film.advance(&STILL);
        assert!((film.playback().position - 0.7).abs() < 0.01);
        pass(film, 0.0);
        pass(film, 0.1);
        assert!(film.data.is_none(), "the same picture again");
        assert!((film.playback().position - 0.8).abs() < 0.01);
        pass(film, 0.3);
        near(&center(film), BLUE);
        film.uploaded();
        // Another place while the thread is away, and a graphics card that has lost it.
        film.advance(&STILL);
        assert!(is_gone(&c));
        film.seek(0.2);
        film.advance(&STILL);
        near(&center(film), RED);
        film.uploaded();
        assert!(is_gone(&c));
        near(film.again().unwrap().pixels(), RED);
        assert!(film.is_lost());
        film.advance(&STILL);
        near(&center(film), RED);
        assert!(!film.is_lost());
    }

    #[test]
    fn one_that_has_ended_gives_back_its_memory() {
        let film = &mut gif(Plan { repeat: Repeat::Times(1), ..plan(0.0, f64::MAX) });
        let c = film.channel.clone();
        lock(&c).patience = Duration::from_millis(20);
        (0..20).for_each(|_| _ = pass(film, 0.1));
        assert!(film.playback().ended && is_gone(&c));
        (0..5).for_each(|_| _ = pass(film, 0.1));
        assert!(film.playback().ended && is_gone(&c), "it was opened again");
        // More rounds than before.
        film.set_plan(plan(0.0, f64::MAX));
        pass(film, 0.1);
        pass(film, 0.1);
        near(&center(film), RED);
    }

    /// The thread has read all of the file long before its last picture is due.
    #[test]
    fn the_last_picture_is_not_forgotten() {
        for stops in [false, true] {
            let film = &mut gif(Plan { repeat: Repeat::Times(1), ..plan(0.0, f64::MAX) });
            let c = film.channel.clone();
            lock(&c).patience = Duration::from_millis(10);
            pass(film, 0.7);
            film.catch_up();
            if stops {
                film.advance(&STILL);
                assert!(is_gone(&c));
            } else {
                std::thread::sleep(Duration::from_millis(60));
            }
            near(&center(film), LIME);
            pass(film, 0.0);
            pass(film, 0.4);
            near(&center(film), BLUE);
            assert!(!film.playback().ended);
            pass(film, 0.5);
            assert!(film.playback().ended);
            assert!(is_gone(&c));
        }
    }

    // --- In a window ------------------------------------------------------------

    fn film(t: &Harness) -> &Film {
        t.ui.wall.films().next().unwrap()
    }
    fn mid(t: &mut Harness) -> [u8; 3] {
        let i = t.snapshot();
        let p = ((i.height() / 2 * i.width() + i.width() / 2) * 4) as usize;
        i.pixels()[p..p + 3].try_into().unwrap()
    }
    #[track_caller]
    fn check(t: &mut Harness, want: [u8; 3]) {
        near(&mid(t), want);
    }
    fn show(b: Background) -> Harness {
        let mut t = Harness::new(160.0, 90.0);
        t.background(b);
        t.step(0.0, &mut |_| {});
        t
    }
    fn files() -> Vec<Background> {
        let mut all = vec![include_bytes!("../tests/media/three.gif").as_slice()];
        if cfg!(windows) {
            all.push(include_bytes!("../tests/media/three.mp4"));
        }
        all.into_iter().map(Background::bytes).collect()
    }

    #[test]
    fn a_window_that_was_away_goes_on_where_it_was() {
        let _one = alone();
        for b in files() {
            for (playing, card) in [(true, true), (false, true), (false, false)] {
                let t = &mut show(b.clone().playing(playing).repeat(Repeat::Times(2)));
                t.ui.seek_background(0.0);
                t.step(0.0, &mut |_| {});
                // In the second round, if it runs.
                t.idle(2.2, &mut |_| {});
                t.step(0.0, &mut |_| {});
                if !playing {
                    t.ui.seek_background(0.7);
                    t.step(0.0, &mut |_| {});
                }
                check(t, LIME);
                let c = film(t).channel.clone();
                t.ui.wall.rest();
                assert!(is_gone(&c));
                assert!(film(t).data.is_none() && lock(&c).shown.is_none() && lock(&c).queue.is_empty());
                // Frames of a hidden window do not wake it.
                t.window.hidden = true;
                (0..3).for_each(|_| t.step(1.0, &mut |_| {}));
                assert_eq!(lock(&c).thread, 0);
                // It may have been too short for that.
                if card {
                    t.lose_graphics();
                }
                t.ui.wall.upload_again();
                t.window.hidden = false;
                // The very first picture is not black.
                t.ui.wall.wait = false;
                check(t, LIME);
                t.step(0.0, &mut |_| {});
                check(t, LIME);
                t.ui.wall.wait = true;
                t.step(0.0, &mut |_| {});
                check(t, LIME);
                assert!(!film(t).is_lost());
                let p = t.ui.background_playback().unwrap();
                assert!((p.position - 0.7).abs() < 0.03 && p.playing == playing, "{p:?}");
                if playing {
                    // There is no third round.
                    t.idle(0.5, &mut |_| {});
                    check(t, BLUE);
                    t.idle(5.0, &mut |_| {});
                    check(t, BLUE);
                    assert!(t.ui.background_playback().unwrap().ended);
                    assert_eq!(t.idle(60.0, &mut |_| {}), 0);
                }
            }
        }
    }

    /// The window was only minimised, so the graphics card still has the picture on show.
    #[test]
    fn it_goes_on_with_what_the_graphics_card_still_has() {
        let _one = alone();
        for b in files() {
            let t = &mut show(b.repeat(Repeat::Times(2)));
            t.ui.seek_background(0.0);
            t.step(0.0, &mut |_| {});
            t.idle(0.7, &mut |_| {});
            t.step(0.0, &mut |_| {});
            check(t, LIME);
            t.window.hidden = true;
            t.step(0.1, &mut |_| {});
            assert!(!t.ui.background_playback().unwrap().playing);
            t.ui.wall.rest();
            (0..3).for_each(|_| t.step(1.0, &mut |_| {}));
            t.window.hidden = false;
            t.ui.wall.wake();
            check(t, LIME);
            assert!(!film(t).is_lost());
            t.step(0.0, &mut |_| {});
            check(t, LIME);
            let p = t.ui.background_playback().unwrap();
            assert!((p.position - 0.7).abs() < 0.12 && p.playing, "{p:?}");
            t.idle(5.0, &mut |_| {});
            check(t, BLUE);
            assert!(t.ui.background_playback().unwrap().ended);
        }
        // One that came while nobody looked was never drawn.
        for b in files() {
            let t = &mut show(Background::color(crate::color::Color::BLACK));
            t.window.hidden = true;
            t.ui.wall.rest();
            t.background(b);
            t.step(0.1, &mut |_| {});
            t.window.hidden = false;
            t.ui.wall.wake();
            t.step(0.0, &mut |_| {});
            t.idle(0.7, &mut |_| {});
            t.step(0.0, &mut |_| {});
            check(t, LIME);
        }
    }

    #[test]
    fn one_that_had_ended_is_not_run_again() {
        let _one = alone();
        for b in files() {
            let t = &mut show(b.repeat(Repeat::Times(1)));
            t.idle(3.0, &mut |_| {});
            check(t, BLUE);
            let before = t.ui.background_playback().unwrap();
            for rests in [true, false] {
                if rests {
                    t.ui.wall.rest();
                }
                t.lose_graphics();
                t.ui.wall.upload_again();
                check(t, BLUE);
                for _ in 0..5 {
                    t.step(0.2, &mut |_| {});
                    let p = t.ui.background_playback().unwrap();
                    assert!(p.ended && !p.playing && (p.position - before.position).abs() < 0.01, "{p:?} instead of {before:?}");
                }
                check(t, BLUE);
                assert!(!film(t).is_lost());
                assert_eq!(t.idle(60.0, &mut |_| {}), 0);
            }
        }
    }

    /// A camera is not switched on a second time, and it does not work while nobody looks.
    #[test]
    fn what_the_app_makes_is_made_once() {
        struct Camera(Arc<AtomicUsize>);
        impl FrameSource for Camera {
            fn size(&self) -> (u32, u32) {
                (2, 2)
            }
            fn next(&mut self, pixels: &mut [u8]) -> Option<f32> {
                self.0.fetch_add(1, Ordering::Relaxed);
                pixels.fill(255);
                Some(0.1)
            }
        }
        let (made, frames) = (Arc::new(AtomicUsize::new(0)), Arc::new(AtomicUsize::new(0)));
        let (m, f) = (made.clone(), frames.clone());
        let t = &mut show(Background::frames_from(move || {
            m.fetch_add(1, Ordering::Relaxed);
            Camera(f.clone())
        }));
        t.idle(1.0, &mut |_| {});
        check(t, [255; 3]);
        t.ui.wall.rest();
        t.lose_graphics();
        let n = frames.load(Ordering::Relaxed);
        std::thread::sleep(Duration::from_millis(50));
        assert!(frames.load(Ordering::Relaxed) <= n + AHEAD);
        t.ui.wall.upload_again();
        check(t, [255; 3]);
        t.idle(1.0, &mut |_| {});
        check(t, [255; 3]);
        assert!(frames.load(Ordering::Relaxed) >= n + 8);
        assert_eq!(made.load(Ordering::Relaxed), 1);
        assert!(still(&t.ui.background().source, 8, 8).is_none());
    }

    /// A driver that was reset: the picture on show is still in memory.
    #[test]
    fn another_graphics_card() {
        let _one = alone();
        for b in files() {
            let t = &mut show(b.playing(false));
            t.ui.seek_background(0.7);
            t.step(0.0, &mut |_| {});
            check(t, LIME);
            t.lose_graphics();
            t.ui.wall.upload_again();
            assert!(film(t).data.is_some() && !film(t).is_lost());
            check(t, LIME);
            t.idle(1.0, &mut |_| {});
            assert_eq!(t.idle(60.0, &mut |_| {}), 0);
        }
    }

    #[test]
    fn a_film_the_graphics_card_cannot_show() {
        let wide = Image::from_rgba(200, 2, [0, 0, 255, 255].repeat(400)).unwrap();
        let t = &mut show(Background::frames(vec![wide.clone(), wide], 10.0));
        t.limit_graphics(128);
        t.snapshot();
        assert!(t.ui.background_error().is_some_and(|e| e.contains("200 x 2")), "{:?}", t.ui.background_error());
        // What is known of it stays.
        t.step(0.1, &mut |_| {});
        check(t, BLUE);
        assert_eq!(t.idle(60.0, &mut |_| {}), 0);
    }

    #[test]
    fn a_small_copy_of_all_kinds() {
        let _one = alone();
        for b in files() {
            let i = still(&b.source, 32, 18).unwrap().unwrap();
            assert_eq!((i.width(), i.height()), (32, 18));
        }
        let p = Image::from_rgba(1, 1, vec![1, 2, 3, 255]).unwrap();
        assert!(still(&Background::image(p).source, 32, 18).is_none());
    }

    /// The parts of a round, as decoders and plans can make them.
    #[test]
    fn cut_never_makes_nothing() {
        assert_eq!(cut(1.0, 1.0, 1.2, 1.8, true), (1.2, 1.8 - 1.2));
        assert_eq!(cut(1.0, 1.0, 0.5, 9.0, false), (1.0, 1.0));
        assert_eq!(cut(1.0, 1.0, 0.5, 9.0, true), (0.5, 1.5));
        for (at, lasts, from, to) in [(1.0, 0.0, 1.0, 1.0), (2.0, 1.0, 1.0, 1.5), (0.0, 1.0, 5.0, 5.0)] {
            let (_, l) = cut(at, lasts, from, to, true);
            assert!(l > 0.0, "{l}");
        }
    }
}
