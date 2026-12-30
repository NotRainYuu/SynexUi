//! Choosing and tuning the wallpaper: the [`WallpaperPicker`], and a text form of
//! [`Background`] so that an app can save what the user chose.

use super::calendar::drop_rect;
use super::list::row_scale;
use super::{Button, Collapsible, ColorWell, Panel, PressMotion, Segmented, Slider, Switch, focus_ring};
use crate::anim::Spring;
use crate::background::{Background, PREVIEW, Repeat, Scene, Source, Transition};
use crate::color::{Color, Fill};
use crate::file_dialog::{FileDialog, dashed_outline};
use crate::geom::{Radii, Rect, Vec2, lerp, rect, vec2};
use crate::icons;
use crate::id::Id;
use crate::image_data::{Fit, Image, ImageError};
use crate::input::{CursorIcon, Key, Modifiers};
use crate::paint::{GlassState, Painter, Shadow};
use crate::style::{Align, Len, Style, Styled};
use crate::text::TextSpec;
use crate::theme::{Glass, Scheme};
use crate::ui::{Node, Response, Role, Semantics, Sense, Ui};
use std::collections::{HashMap, VecDeque};
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, TryRecvError, channel};
use std::sync::{Arc, Mutex, PoisonError};

/// Words the wallpaper picker uses. Part of [`Locale`](super::Locale).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WallpaperText {
    pub title: &'static str,
    pub reset: &'static str,
    pub scenes: &'static str,
    pub pictures: &'static str,
    pub recent: &'static str,
    pub add: &'static str,
    pub remove: &'static str,
    /// Shown while files are held over the window.
    pub drop: &'static str,
    /// Names of [`Scene::ALL`], in that order.
    pub scene_names: [&'static str; 5],
    pub plain_color: &'static str,
    pub picture: &'static str,
    /// Fill, fit, stretch, tile.
    pub fits: [&'static str; 4],
    pub preview: &'static str,
    pub focus: &'static str,
    pub blur: &'static str,
    pub dim: &'static str,
    pub saturation: &'static str,
    pub vignette: &'static str,
    pub zoom: &'static str,
    pub parallax: &'static str,
    pub speed: &'static str,
    /// For animated pictures and videos.
    pub playing: &'static str,
    /// Heading of the settings below.
    pub adjust: &'static str,
    pub brightness: &'static str,
    pub contrast: &'static str,
    pub hue: &'static str,
    pub tint: &'static str,
    pub mirror: &'static str,
    pub colors: &'static str,
    /// Automatic, light, dark.
    pub schemes: [&'static str; 3],
    pub accent_from_wallpaper: &'static str,
    pub accent: &'static str,
    pub glass: &'static str,
    /// Messages about a file; `{}` stands for its name.
    pub missing: &'static str,
    pub unreadable: &'static str,
    pub not_a_picture: &'static str,
    pub close: &'static str,
}

impl WallpaperText {
    pub const ENGLISH: WallpaperText = WallpaperText {
        title: "Wallpaper",
        reset: "Reset",
        scenes: "Living scenes",
        pictures: "Pictures",
        recent: "Your own",
        add: "Add picture or video",
        remove: "Remove",
        drop: "Let go to use it as wallpaper",
        scene_names: ["Mesh", "Aurora", "Silk", "Orbs", "Hills"],
        plain_color: "Plain colour",
        picture: "Picture",
        fits: ["Fill", "Fit", "Stretch", "Tile"],
        preview: "Preview",
        focus: "Part of the picture to keep",
        blur: "Blur",
        dim: "Dimming",
        saturation: "Saturation",
        vignette: "Vignette",
        zoom: "Zoom",
        parallax: "Depth",
        speed: "Speed",
        playing: "Play",
        adjust: "Adjust the picture",
        brightness: "Brightness",
        contrast: "Contrast",
        hue: "Hue",
        tint: "Tint",
        mirror: "Mirrored",
        colors: "Colours",
        schemes: ["Automatic", "Light", "Dark"],
        accent_from_wallpaper: "Accent colour from the wallpaper",
        accent: "Accent colour",
        glass: "Frost of the glass",
        missing: "“{}” is gone. It may have been moved or deleted.",
        unreadable: "“{}” cannot be read. Another program may be using it, or access is not allowed.",
        not_a_picture: "“{}” cannot be shown. PNG, JPEG, WebP, BMP and GIF work, and videos such as MP4 if the system can play them.",
        close: "Close",
    };
    pub const CHINESE: WallpaperText = WallpaperText {
        title: "壁纸",
        reset: "恢复默认",
        scenes: "动态场景",
        pictures: "图片",
        recent: "我的壁纸",
        add: "添加图片或视频",
        remove: "移除",
        drop: "松开即可设为壁纸",
        scene_names: ["流彩", "极光", "绸缎", "光球", "远山"],
        plain_color: "纯色",
        picture: "图片",
        fits: ["填充", "适应", "拉伸", "平铺"],
        preview: "预览",
        focus: "画面保留的位置",
        blur: "模糊",
        dim: "变暗",
        saturation: "饱和度",
        vignette: "暗角",
        zoom: "缩放",
        parallax: "视差",
        speed: "速度",
        playing: "播放",
        adjust: "画面调整",
        brightness: "亮度",
        contrast: "对比度",
        hue: "色相",
        tint: "叠加颜色",
        mirror: "左右翻转",
        colors: "配色",
        schemes: ["自动", "浅色", "深色"],
        accent_from_wallpaper: "强调色取自壁纸",
        accent: "强调色",
        glass: "玻璃浓度",
        missing: "找不到“{}”，它可能已被移动或删除。",
        unreadable: "无法读取“{}”，它可能正被其他程序占用，或没有访问权限。",
        not_a_picture: "无法显示“{}”。支持 PNG、JPEG、WebP、BMP、GIF，以及系统能播放的视频，例如 MP4。",
        close: "关闭",
    };

    fn scene(&self, s: Scene) -> &'static str {
        Scene::ALL.iter().position(|x| *x == s).map_or("", |i| self.scene_names[i])
    }
    fn about(&self, p: Problem, file: &str) -> String {
        let text = match p {
            Problem::Missing => self.missing,
            Problem::Unreadable => self.unreadable,
            Problem::NotAPicture => self.not_a_picture,
        };
        text.replace("{}", file)
    }
}

// --- Text form ---------------------------------------------------------------

const FITS: [(Fit, &str); 4] = [(Fit::Cover, "cover"), (Fit::Contain, "contain"), (Fit::Stretch, "stretch"), (Fit::Tile, "tile")];

impl Background {
    /// A short text for a settings file, such as `scene:Aurora;dim=0.2`. Read it again
    /// with [`Background::from_text`].
    ///
    /// `None` for what exists only in the program ([`Background::image`],
    /// [`Background::bytes`], [`Background::frames`] and [`Background::shader`]) and for paths
    /// that are not valid Unicode.
    ///
    /// ```
    /// # use synex_ui::prelude::*;
    /// let wall = Background::file("photos/lake.jpg").blur(4.0).focus(0.5, 0.3);
    /// let text = wall.to_text().unwrap();
    /// assert_eq!(text, "file:photos/lake.jpg;focus=0.5,0.3;blur=4");
    /// assert_eq!(Background::from_text(&text), Some(wall));
    /// ```
    pub fn to_text(&self) -> Option<String> {
        let mut out = match &self.source {
            Source::Color(c) => format!("color:{}", c.to_hex()),
            Source::File(p) => format!("file:{}", escape(p.to_str()?)),
            Source::Scene(s, c) => {
                let colors = if *c == s.default_colors() { String::new() } else { format!(";colors={}", c.map(Color::to_hex).join(",")) };
                format!("scene:{}{colors}", s.name())
            }
            Source::Image(_) | Source::Bytes(_) | Source::Frames(_) | Source::Shader(..) => return None,
        };
        let plain = Background { source: self.source.clone(), ..Background::default() };
        if self.fit != plain.fit {
            let name = FITS.iter().find(|f| f.0 == self.fit).map_or("cover", |f| f.1);
            out += &format!(";fit={name}");
        }
        if self.focus != plain.focus {
            out += &format!(";focus={},{}", self.focus.x, self.focus.y);
        }
        for (name, v, default) in [
            ("blur", self.blur, plain.blur),
            ("dim", self.dim, plain.dim),
            ("saturation", self.saturation, plain.saturation),
            ("vignette", self.vignette, plain.vignette),
            ("zoom", self.zoom, plain.zoom),
            ("parallax", self.parallax, plain.parallax),
            ("speed", self.speed, plain.speed),
            ("brightness", self.brightness, plain.brightness),
            ("contrast", self.contrast, plain.contrast),
            ("hue", self.hue, plain.hue),
            ("max_fps", self.max_fps, plain.max_fps),
        ] {
            if v != default {
                out += &format!(";{name}={v}");
            }
        }
        if self.drift {
            out += ";drift=1";
        }
        if self.tint != plain.tint {
            out += &format!(";tint={}", self.tint.to_hex());
        }
        if let Some(c) = self.behind {
            out += &format!(";behind={}", c.to_hex());
        }
        if self.flip != plain.flip {
            out += &format!(";flip={}{}", if self.flip.0 { "x" } else { "" }, if self.flip.1 { "y" } else { "" });
        }
        if !self.playing {
            out += ";playing=0";
        }
        if let Repeat::Times(n) = self.repeat {
            out += &format!(";repeat={n}");
        }
        if self.part != plain.part {
            let to = if self.part.1.is_finite() { format!(",{}", self.part.1) } else { String::new() };
            out += &format!(";part={}{to}", self.part.0);
        }
        if self.rests {
            out += ";pause_unfocused=1";
        }
        Some(out)
    }

    /// Read what [`Background::to_text`] wrote. Parts that make no sense are ignored, so
    /// settings from another version still work; `None` if there is no wallpaper in it.
    pub fn from_text(text: &str) -> Option<Background> {
        let mut parts = text.trim().split(';');
        let (kind, what) = parts.next()?.split_once(':')?;
        let mut b = match kind {
            "color" => Background::color(Color::parse_hex(what)?),
            "file" if !what.is_empty() => Background::file(unescape(what)),
            "scene" => Background::scene(Scene::ALL.into_iter().find(|s| s.name().eq_ignore_ascii_case(what))?),
            _ => return None,
        };
        for (name, value) in parts.filter_map(|p| p.split_once('=')) {
            let number = || value.parse::<f32>().ok().filter(|v| v.is_finite());
            b = match (name, number()) {
                ("blur", Some(v)) => b.blur(v),
                ("dim", Some(v)) => b.dim(v),
                ("saturation", Some(v)) => b.saturation(v),
                ("vignette", Some(v)) => b.vignette(v),
                ("zoom", Some(v)) => b.zoom(v),
                ("parallax", Some(v)) => b.parallax(v),
                ("speed", Some(v)) => b.speed(v),
                ("brightness", Some(v)) => b.brightness(v),
                ("contrast", Some(v)) => b.contrast(v),
                ("hue", Some(v)) => b.hue(v),
                ("max_fps", Some(v)) => b.max_fps(v),
                ("drift", Some(v)) => b.drift(v != 0.0),
                ("playing", Some(v)) => b.playing(v != 0.0),
                ("pause_unfocused", Some(v)) => b.pause_unfocused(v != 0.0),
                ("repeat", _) => value.parse().map_or(b.clone(), |n| b.repeat(Repeat::Times(n))),
                ("part", _) => {
                    let mut v = value.split(',').filter_map(|v| v.parse::<f32>().ok());
                    let from = v.next();
                    from.map_or(b.clone(), |f| b.part(f, v.next().unwrap_or(f32::INFINITY)))
                }
                ("flip", _) => b.flip(value.contains('x'), value.contains('y')),
                ("tint", _) => Color::parse_hex(value).map_or(b.clone(), |c| b.tint(c)),
                ("behind", _) => Color::parse_hex(value).map_or(b.clone(), |c| b.behind(c)),
                ("fit", _) => match FITS.iter().find(|f| f.1 == value) {
                    Some(f) => b.fit(f.0),
                    None => b,
                },
                ("focus", _) => {
                    let mut v = value.split(',').filter_map(|v| v.parse::<f32>().ok()).filter(|v| v.is_finite());
                    match (v.next(), v.next()) {
                        (Some(x), Some(y)) => b.focus(x, y),
                        _ => b,
                    }
                }
                ("colors", _) => {
                    let c: Vec<Color> = value.split(',').filter_map(Color::parse_hex).collect();
                    if let (Source::Scene(_, colors), Ok(c)) = (&mut b.source, <[Color; 4]>::try_from(c)) {
                        *colors = c;
                    }
                    b
                }
                _ => b,
            };
        }
        Some(b)
    }

    /// Everything but the source is as it was made.
    fn is_plain(&self) -> bool {
        *self == Background { source: self.source.clone(), ..Background::default() }
    }
}

/// Keep `;` and line breaks out of a path, so the text stays on one line.
fn escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        if matches!(c, '%' | ';') || c.is_control() {
            c.encode_utf8(&mut [0; 4]).bytes().for_each(|b| out += &format!("%{b:02X}"));
        } else {
            out.push(c);
        }
    }
    out
}

fn unescape(s: &str) -> String {
    let mut out = Vec::with_capacity(s.len());
    let mut rest = s.as_bytes();
    while let [b, tail @ ..] = rest {
        let hex = (*b == b'%').then(|| tail.get(..2)).flatten().and_then(|h| std::str::from_utf8(h).ok()).and_then(|h| u8::from_str_radix(h, 16).ok());
        out.push(hex.unwrap_or(*b));
        rest = if hex.is_some() { &tail[2..] } else { tail };
    }
    String::from_utf8_lossy(&out).into_owned()
}

// --- Small pictures ----------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Problem {
    Missing,
    Unreadable,
    NotAPicture,
}

impl From<ImageError> for Problem {
    fn from(e: ImageError) -> Self {
        match e {
            ImageError::Io(e) if e.kind() == std::io::ErrorKind::NotFound => Problem::Missing,
            ImageError::Io(_) => Problem::Unreadable,
            ImageError::Decode(_) => Problem::NotAPicture,
        }
    }
}

/// A small version of a wallpaper and its main colours.
#[derive(Clone)]
struct Thumb {
    image: Image,
    palette: Arc<[Color]>,
}

type Work = Box<dyn FnOnce() + Send>;

/// Work for a few threads that live only while there is something to do.
#[derive(Default)]
struct Queue {
    jobs: VecDeque<(u64, Work)>,
    running: usize,
}

const THREADS: usize = 3;
/// More is not waiting: somebody scrolls through thousands of pictures.
const QUEUE_MAX: usize = 64;
/// Thumbnails kept in memory, about 200 KB each.
const THUMBS_MAX: usize = 160;
/// Size of a thumbnail, enough for a tile on a screen with a scale of 2.
const THUMB: (u32, u32) = (288, 180);

/// All thumbnails of a window. Lives in the state of [`Ui`], so several pickers share them.
#[derive(Default)]
struct Thumbs {
    /// `None` while on the way. The number tells when it was used last.
    entries: HashMap<u64, (Option<Result<Thumb, Problem>>, u64)>,
    queue: Arc<Mutex<Queue>>,
    post: Option<(Sender<Arrival>, Receiver<Arrival>)>,
    clock: u64,
    /// A scene that gets its next picture while the pointer is over it.
    moving: Option<u64>,
}

type Arrival = (u64, Result<Thumb, Problem>);

fn thumbs<R>(ui: &mut Ui, f: impl FnOnce(&mut Thumbs) -> R) -> R {
    ui.with_state(Id::new("synex-wallpaper-thumbs"), f)
}

impl Thumbs {
    /// Fetch what the threads have finished, and forget what was not used for long.
    fn collect(&mut self) {
        self.clock += 1;
        if let Some((_, inbox)) = &self.post {
            for (key, result) in inbox.try_iter() {
                if self.moving == Some(key) {
                    self.moving = None;
                }
                self.entries.insert(key, (Some(result), self.clock));
            }
        }
        while self.entries.len() > THUMBS_MAX {
            // Those on the way stay, or they would be made twice.
            let oldest = self.entries.iter().filter(|(_, e)| e.0.is_some() && e.1 + 2 < self.clock).min_by_key(|(_, e)| e.1);
            let Some(key) = oldest.map(|(k, _)| *k) else { break };
            self.entries.remove(&key);
        }
    }

    /// Run `make` on another thread and file the result under `key`.
    fn start(&mut self, key: u64, wake: Arc<dyn Fn() + Send + Sync>, make: impl FnOnce() -> Result<Thumb, Problem> + Send + 'static) {
        let (tx, _) = self.post.get_or_insert_with(channel);
        let tx = tx.clone();
        let work = Box::new(move || {
            // A decoder that trips over a broken file must not leave the tile waiting.
            let made = std::panic::catch_unwind(std::panic::AssertUnwindSafe(make)).unwrap_or(Err(Problem::NotAPicture));
            if tx.send((key, made)).is_ok() {
                wake();
            }
        });
        let mut q = self.queue.lock().unwrap_or_else(PoisonError::into_inner);
        // The last asked for comes first: it is what the user looks at.
        q.jobs.push_front((key, work));
        if q.jobs.len() > QUEUE_MAX
            && let Some((old, _)) = q.jobs.pop_back()
        {
            self.entries.remove(&old);
        }
        if q.running < THREADS {
            q.running += 1;
            let queue = self.queue.clone();
            std::thread::spawn(move || {
                loop {
                    let mut q = queue.lock().unwrap_or_else(PoisonError::into_inner);
                    let Some((_, work)) = q.jobs.pop_front() else {
                        q.running -= 1;
                        return;
                    };
                    drop(q);
                    work();
                }
            });
        }
    }
}

/// The small version of a wallpaper; `None` while it is being made.
/// `picture` saves reading the file if it is decoded already.
fn thumb(ui: &mut Ui, source: &Source, picture: Option<Image>) -> Option<Result<Thumb, Problem>> {
    let key = key_of(source);
    let wake = ui.wake.clone();
    thumbs(ui, |t| {
        let now = t.clock;
        if let Some((entry, used)) = t.entries.get_mut(&key) {
            *used = now;
            return entry.clone();
        }
        if let Source::Color(c) = source {
            let px = c.with_alpha(1.0).to_u8().repeat(4);
            let made = Image::from_rgba(2, 2, px).map(|image| Thumb { image, palette: [*c].into() }).ok_or(Problem::NotAPicture);
            t.entries.insert(key, (Some(made.clone()), now));
            return Some(made);
        }
        t.entries.insert(key, (None, now));
        let source = source.clone();
        t.start(key, wake, move || {
            // A film shows one of its best pictures, not the one it happens to begin with.
            if picture.is_none()
                && let Some(film) = crate::film::still(&source, THUMB.0, THUMB.1)
            {
                let image = film?;
                let palette = main_colors(&image).into();
                return Ok(Thumb { image, palette });
            }
            let full = match (picture, source) {
                // Only the window can draw it. This has at least its colours.
                (_, Source::Shader(_, colors)) => {
                    return Ok(Thumb { image: paint_scene(Scene::Mesh, &colors, THUMB.0, THUMB.1, STILL), palette: colors.into() });
                }
                (Some(i), _) | (None, Source::Image(i)) => i,
                (_, Source::Scene(s, colors)) => {
                    return Ok(Thumb { image: paint_scene(s, &colors, THUMB.0, THUMB.1, STILL), palette: colors.into() });
                }
                (_, Source::File(p)) => Image::open(p)?,
                (_, Source::Bytes(b)) => Image::decode(&b)?,
                (_, Source::Frames(m)) => m.first().cloned().ok_or(Problem::NotAPicture)?,
                (_, Source::Color(_)) => return Err(Problem::NotAPicture),
            };
            let image = full.covering(THUMB.0, THUMB.1);
            let palette = main_colors(&image).into();
            Ok(Thumb { image, palette })
        });
        None
    })
}

/// Paint the next picture of a scene. The last one stays until it is ready.
fn move_scene(ui: &mut Ui, scene: Scene, time: f32) {
    let wake = ui.wake.clone();
    let colors = scene.default_colors();
    let key = key_of(&Source::Scene(scene, colors));
    thumbs(ui, |t| {
        if t.moving.is_none() && t.entries.get(&key).is_some_and(|e| matches!(e.0, Some(Ok(_)))) {
            t.moving = Some(key);
            t.start(key, wake, move || Ok(Thumb { image: paint_scene(scene, &colors, THUMB.0, THUMB.1, time), palette: colors.into() }));
        }
    });
}

/// Colours that stand out in the current wallpaper, the most prominent first. Empty while
/// they are being looked for and for plain colours.
pub(super) fn wallpaper_colors(ui: &mut Ui) -> Vec<Color> {
    let source = ui.background().source.clone();
    if let Source::Color(_) = source {
        return Vec::new();
    }
    let picture = ui.wall.picture().map(|p| p.small().clone());
    thumbs(ui, Thumbs::collect);
    match thumb(ui, &source, picture) {
        Some(Ok(t)) => t.palette.to_vec(),
        _ => Vec::new(),
    }
}

/// A number that stands for a source.
fn key_of(s: &Source) -> u64 {
    let mut h = std::hash::DefaultHasher::new();
    let color = |c: &Color, h: &mut std::hash::DefaultHasher| c.to_array().map(f32::to_bits).hash(h);
    std::mem::discriminant(s).hash(&mut h);
    match s {
        Source::Color(c) => color(c, &mut h),
        Source::Image(i) => i.id().hash(&mut h),
        Source::File(p) => p.hash(&mut h),
        Source::Bytes(b) => (b.as_ptr() as usize, b.len()).hash(&mut h),
        Source::Scene(s, c) => {
            s.hash(&mut h);
            c.iter().for_each(|c| color(c, &mut h));
        }
        Source::Frames(m) => m.key().hash(&mut h),
        Source::Shader(code, c) => {
            code.hash(&mut h);
            c.iter().for_each(|c| color(c, &mut h));
        }
    }
    h.finish()
}

fn hash_of(v: impl Hash) -> u64 {
    let mut h = std::hash::DefaultHasher::new();
    v.hash(&mut h);
    h.finish()
}

/// Up to six colours that differ from each other and describe the picture best.
fn main_colors(img: &Image) -> Vec<Color> {
    let mut bins = vec![([0u32; 3], 0u32); 512];
    let px = img.pixels();
    let step = (px.len() / 4 / 20_000).max(1);
    let mut n = 0;
    for p in px.chunks_exact(4).step_by(step).filter(|p| p[3] > 127) {
        let b = &mut bins[(p[0] as usize >> 5) << 6 | (p[1] as usize >> 5) << 3 | p[2] as usize >> 5];
        b.0.iter_mut().zip(p).for_each(|(s, v)| *s += *v as u32);
        b.1 += 1;
        n += 1;
    }
    let mut left: Vec<(Color, f32)> = bins
        .iter()
        .filter(|b| b.1 * 400 > n)
        .map(|b| {
            let [r, g, bl] = b.0.map(|s| s as f32 / b.1 as f32 / 255.0);
            let c = Color::rgb(r, g, bl);
            let (_, s, v) = c.to_hsv();
            (c, (b.1 as f32 / n as f32).sqrt() * (0.12 + s * v))
        })
        .collect();
    let distance = |a: Color, b: Color| ((a.r - b.r).powi(2) + (a.g - b.g).powi(2) + (a.b - b.b).powi(2)).sqrt();
    let mut out = Vec::new();
    while out.len() < 6 {
        let Some((c, _)) = left.iter().copied().max_by(|a, b| a.1.total_cmp(&b.1)) else { break };
        out.push(c);
        // Prefer something different next.
        left.iter_mut().for_each(|(o, w)| *w *= (distance(*o, c) / 0.4).min(1.0).powi(2));
        left.retain(|(o, _)| distance(*o, c) > 0.16);
    }
    out
}

/// What changes the colours of a picture, and how it is mirrored.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Tone {
    saturation: f32,
    brightness: f32,
    contrast: f32,
    hue: f32,
    tint: Color,
    behind: Option<Color>,
    flip: (bool, bool),
}

impl Tone {
    const PLAIN: Tone =
        Tone { saturation: 1.0, brightness: 0.0, contrast: 1.0, hue: 0.0, tint: Color::TRANSPARENT, behind: None, flip: (false, false) };

    fn of(b: &Background) -> Tone {
        let Background { saturation, brightness, contrast, hue, tint, behind, flip, .. } = *b;
        Tone { saturation, brightness, contrast, hue, tint, behind, flip }
    }
    fn key(&self) -> u64 {
        let color = |c: Color| c.to_array().map(f32::to_bits);
        let numbers = [self.saturation, self.brightness, self.contrast, self.hue].map(f32::to_bits);
        hash_of((numbers, color(self.tint), self.behind.map(color), self.flip))
    }
    /// The same as the shader of the wallpaper does; 0 to 255.
    fn apply(&self, c: [f32; 3]) -> [u8; 3] {
        let l = c[0] * 0.2126 + c[1] * 0.7152 + c[2] * 0.0722;
        let mut c = c.map(|v| (l + (v - l) * self.saturation).max(0.0));
        if self.hue != 0.0 {
            let (sin, cos) = self.hue.to_radians().sin_cos();
            let mean = (c[0] + c[1] + c[2]) / 3.0 * (1.0 - cos);
            let side = sin * 0.57735;
            c = [c[0] * cos + (c[2] - c[1]) * side + mean, c[1] * cos + (c[0] - c[2]) * side + mean, c[2] * cos + (c[1] - c[0]) * side + mean];
        }
        let tint = [self.tint.r, self.tint.g, self.tint.b];
        std::array::from_fn(|i| {
            let v = ((c[i] - 127.5) * self.contrast + 127.5 + self.brightness * 255.0).clamp(0.0, 255.0);
            (v + (tint[i] * 255.0 - v) * self.tint.a).clamp(0.0, 255.0) as u8
        })
    }
}

/// Blur (standard deviation in pixels) and change the colours, as the graphics card does with
/// the real wallpaper.
fn develop(img: &Image, sigma: f32, tone: Tone) -> Image {
    // Strong blur does not need the full resolution.
    let k = (sigma / 2.0).floor().max(1.0);
    let small = img.covering((img.width() as f32 / k) as u32, (img.height() as f32 / k) as u32);
    let sigma = sigma * small.width() as f32 / img.width() as f32;
    let (w, h) = (small.width() as usize, small.height() as usize);
    let mut px: Vec<[f32; 3]> = small.pixels().chunks_exact(4).map(|p| {
        let c = [p[0] as f32, p[1] as f32, p[2] as f32];
        let Some(b) = tone.behind else { return c };
        let (b, a) = ([b.r, b.g, b.b], p[3] as f32 / 255.0);
        std::array::from_fn(|i| b[i] * 255.0 + (c[i] - b[i] * 255.0) * a)
    }).collect();
    if sigma > 0.2 {
        // Three box filters are nearly a Gaussian.
        let half = ((4.0 * sigma * sigma + 1.0).sqrt() - 1.0) * 0.5;
        let mut line = Vec::new();
        for _ in 0..3 {
            for y in 0..h {
                box_blur(&mut px, &mut line, y * w, 1, w, half);
            }
            for x in 0..w {
                box_blur(&mut px, &mut line, x, w, h, half);
            }
        }
    }
    if tone.flip.0 {
        px.chunks_exact_mut(w).for_each(<[_]>::reverse);
    }
    if tone.flip.1 {
        px = px.chunks_exact(w).rev().flatten().copied().collect();
    }
    let out = px
        .iter()
        .flat_map(|c| {
            let [r, g, b] = tone.apply(*c);
            [r, g, b, 255]
        })
        .collect();
    Image::from_rgba(w as u32, h as u32, out).unwrap_or(small)
}

/// Average over `half` pixels to both sides, which need not be a whole number.
fn box_blur(px: &mut [[f32; 3]], line: &mut Vec<[f32; 3]>, start: usize, stride: usize, n: usize, half: f32) {
    line.clear();
    line.extend((0..n).map(|i| px[start + i * stride]));
    let (r, part) = (half as isize, half.fract());
    let at = |i: isize| line[i.clamp(0, n as isize - 1) as usize];
    let norm = 1.0 / (2.0 * half + 1.0);
    for c in 0..3 {
        let mut sum: f32 = (-r..=r).map(|i| at(i)[c]).sum();
        for i in 0..n as isize {
            let edges = at(i - r - 1)[c] + at(i + r + 1)[c];
            px[start + i as usize * stride][c] = (sum + part * edges) * norm;
            sum += at(i + r + 1)[c] - at(i - r)[c];
        }
    }
}

// --- Scenes on the processor -------------------------------------------------

/// The moment at which scenes are shown while they stand still.
const STILL: f32 = 14.0;

type Rgb = [f32; 3];

fn mix(a: Rgb, b: Rgb, t: f32) -> Rgb {
    [0, 1, 2].map(|i| lerp(a[i], b[i], t))
}
fn times(a: Rgb, k: f32) -> Rgb {
    a.map(|v| v * k)
}
fn plus(a: Rgb, b: Rgb, k: f32) -> Rgb {
    [0, 1, 2].map(|i| a[i] + b[i] * k)
}
fn smooth(from: f32, to: f32, v: f32) -> f32 {
    let t = ((v - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
fn frac(v: f32) -> f32 {
    v - v.floor()
}
fn turn(p: Vec2, a: f32) -> Vec2 {
    let (s, c) = a.sin_cos();
    vec2(c * p.x - s * p.y, s * p.x + c * p.y)
}
fn noise_cell(x: f32, y: f32) -> f32 {
    let q = [frac(x * 0.1031), frac(y * 0.1031)];
    let d = q[0] * (q[1] + 33.33) + q[1] * (q[0] + 33.33) + q[0] * (q[0] + 33.33);
    frac((q[0] + q[1] + 2.0 * d) * (q[0] + d))
}
fn noise(p: Vec2) -> f32 {
    let (x, y) = (p.x.floor(), p.y.floor());
    let ease = |f: f32| f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
    let (u, v) = (ease(p.x - x), ease(p.y - y));
    let top = lerp(noise_cell(x, y), noise_cell(x + 1.0, y), u);
    lerp(top, lerp(noise_cell(x, y + 1.0), noise_cell(x + 1.0, y + 1.0), u), v)
}
fn cloud(mut p: Vec2) -> f32 {
    let (mut a, mut s) = (0.5, 0.0);
    for _ in 0..4 {
        s += a * noise(p);
        p = turn(p, 0.6) * 2.03 + Vec2::splat(7.1);
        a *= 0.5;
    }
    s
}

/// The same pictures as in `background.wgsl`, computed pixel by pixel. Slow, so only for
/// thumbnails and on another thread.
fn paint_scene(scene: Scene, colors: &[Color; 4], w: u32, h: u32, t: f32) -> Image {
    let aspect = w as f32 / h as f32;
    let c = colors.map(|c| [c.r, c.g, c.b]);
    let mut px = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h {
        for x in 0..w {
            let p = vec2((x as f32 + 0.5) / w as f32, (y as f32 + 0.5) / h as f32);
            let rgb = match scene {
                Scene::Mesh => mesh(&c, p, t),
                Scene::Aurora => aurora(&c, p, t),
                Scene::Silk => silk(&c, p, t),
                Scene::Orbs => orbs(&c, p, t, aspect),
                Scene::Hills => hills(&c, p, t, aspect),
            };
            px.extend(rgb.map(|v| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8));
            px.push(255);
        }
    }
    // The sizes always match; one grey pixel is better than a crash all the same.
    Image::from_rgba(w, h, px).or_else(|| Image::from_rgba(1, 1, vec![128; 4])).expect("one pixel")
}

fn mesh(c: &[Rgb; 4], p: Vec2, t: f32) -> Rgb {
    let q = p + vec2((p.y * 2.3 + t * 0.7).sin(), (p.x * 2.1 - t * 0.6).cos()) * 0.22;
    let (mut sum, mut all) = ([0.0; 3], 0.0);
    for (i, c) in c.iter().enumerate() {
        let k = i as f32;
        let at = vec2(0.5, 0.5) + vec2((t * 0.23 + k * 1.7 + 0.4).cos(), (t * 0.19 + k * 2.3).sin()) * 0.46;
        let g = (-(q - at).dot(q - at) * 5.0).exp() + 0.0005;
        sum = plus(sum, c.map(crate::color::srgb_to_linear), g);
        all += g;
    }
    sum.map(|v| crate::color::linear_to_srgb(v / all))
}

fn aurora(c: &[Rgb; 4], p: Vec2, t: f32) -> Rgb {
    let mut out = mix(c[0], times(c[0], 0.35), p.y);
    for (i, color) in c[1..].iter().enumerate() {
        let k = i as f32;
        let wave = 0.34 + 0.13 * k + 0.34 * (cloud(vec2(p.x * 1.6 + k * 4.0 + t * 0.08, t * 0.11 + k)) - 0.5);
        let d = wave - p.y;
        let rays = 0.55 + 0.45 * noise(vec2(p.x * 34.0 + k * 11.0 + t * 0.5, t * 0.35));
        out = plus(out, *color, smooth(-0.02, 0.03, d) * (-d.max(0.0) * (4.6 - k * 0.8)).exp() * rays * 0.75);
    }
    // Single pixels are too large for the real stars, so there are fewer of them.
    let cell = (p * 150.0) + Vec2::splat(0.5);
    let star = noise_cell(cell.x.floor(), cell.y.floor());
    plus(out, [1.0; 3], if star > 0.9965 { 0.5 * (1.0 - p.y) } else { 0.0 })
}

fn silk(c: &[Rgb; 4], p: Vec2, t: f32) -> Rgb {
    let q = turn(p - vec2(0.5, 0.5), -0.45);
    let q = vec2(q.x, q.y * 1.7);
    let height = |q: Vec2| ((q.y * 3.4 + cloud(q * 1.7 + vec2(t * 0.05, -t * 0.04)) * 3.1 + q.x * 0.7) * 3.0 + t * 0.16).sin();
    let h = height(q);
    let e = 0.012;
    let slope = ((height(q + vec2(0.0, e)) - h) / e * 0.07).clamp(-1.0, 1.0);
    let base = mix(c[0], c[1], smooth(-1.0, 1.0, h));
    let lit = mix(base, c[2], smooth(0.15, 1.0, slope) * 0.75);
    plus(times(lit, 0.81 - 0.19 * slope), c[3], slope.max(0.0).powi(5) * 0.55)
}

fn orbs(c: &[Rgb; 4], p0: Vec2, t: f32, aspect: f32) -> Rgb {
    let p = vec2(p0.x * aspect, p0.y);
    let mut out = mix(c[0], times(c[0], 0.45), p0.distance(vec2(0.5, 0.35)));
    for i in 0..6 {
        let k = i as f32;
        let r = 0.10 + 0.11 * noise_cell(k, 3.7);
        let base = vec2((k + 0.5) / 6.0 * aspect, 0.25 + 0.55 * noise_cell(k, 9.1));
        let at = base + vec2((t * 0.21 + k * 2.1).sin(), (t * 0.17 + k * 1.3).cos()) * 0.05;
        let d = (p - at) / r;
        let l = d.length();
        let shade = (1.0 - (d - vec2(-0.38, -0.46)).length() * 0.62).clamp(0.0, 1.0);
        let col = c[1 + i % 3];
        let ball = plus(times(col, 0.10 + 1.05 * shade * shade), col, l.clamp(0.0, 1.0).powi(7) * 0.30);
        let ball = plus(ball, [1.0; 3], shade.powi(14) * 0.55);
        let glow = plus(out, col, (-(l - 1.0).max(0.0) * 3.2).exp() * 0.10);
        out = mix(glow, ball, 1.0 - smooth(1.0 - 0.0042 / r, 1.0, l));
    }
    out
}

fn hills(c: &[Rgb; 4], p: Vec2, t: f32, aspect: f32) -> Rgb {
    let sky = mix(c[1], c[0], smooth(0.62, 0.0, p.y));
    let sun = ((p.x - 0.68) * aspect).hypot(p.y - 0.36);
    let mut out = plus(sky, c[2], (-sun * 4.2).exp() * 0.42);
    out = mix(out, mix(c[2], [1.0; 3], 0.45), 1.0 - smooth(0.070, 0.074, sun));
    for i in 0..6 {
        let k = i as f32;
        let x = p.x * aspect * (0.85 + k * 0.30) + k * 13.7 + t * 0.006 * (k + 1.0);
        let ridge = 0.40 + k * 0.095 - 0.16 * (cloud(vec2(x * 1.5, k * 5.0)) - 0.35) - 0.018 * noise(vec2(x * 11.0, k));
        // Wider than on the graphics card, because the pixels are larger.
        let m = smooth(ridge - 0.003, ridge + 0.004, p.y);
        let depth = (k + 1.0) / 6.0;
        let haze = (-(p.y - ridge) * 5.0).exp() * 0.32 * (1.0 - depth * 0.6);
        let col = mix(mix(c[1], c[2], 0.25), c[3], depth.powf(0.75));
        out = mix(out, mix(col, c[1], haze), m);
    }
    out
}

// --- Picker ------------------------------------------------------------------

/// A result from another thread for something that changes often: while one is being
/// made, newer wishes wait, and only the last of them is made next.
struct Latest<T> {
    done: Option<(u64, T)>,
    running: Option<Receiver<(u64, T)>>,
    /// The last one that could not be made.
    failed: Option<u64>,
    /// What is being made.
    started: u64,
}

impl<T> Default for Latest<T> {
    fn default() -> Self {
        Latest { done: None, running: None, failed: None, started: 0 }
    }
}

impl<T: Clone + Send + 'static> Latest<T> {
    /// The newest result, which may still belong to an earlier wish.
    fn want(&mut self, ui: &Ui, key: u64, make: impl FnOnce() -> T + Send + 'static) -> Option<(u64, T)> {
        if let Some(r) = &self.running {
            match r.try_recv() {
                Ok(d) => (self.done, self.running) = (Some(d), None),
                Err(TryRecvError::Empty) => {}
                Err(TryRecvError::Disconnected) => (self.failed, self.running) = (Some(self.started), None),
            }
        }
        if self.running.is_none() && self.done.as_ref().is_none_or(|d| d.0 != key) && self.failed != Some(key) {
            let (tx, rx) = channel();
            let wake = ui.wake.clone();
            (self.running, self.started) = (Some(rx), key);
            std::thread::spawn(move || {
                if tx.send((key, make())).is_ok() {
                    wake();
                }
            });
        }
        self.done.clone()
    }
    fn is_waiting(&self) -> bool {
        self.running.is_some()
    }
}

/// What the preview shows of one wallpaper.
#[derive(Clone)]
struct Shown {
    key: u64,
    image: Image,
    /// Fills the bars beside a picture that does not cover everything.
    soft: Option<Image>,
}

#[derive(Default)]
struct PickerState {
    /// Where the current wallpaper is among the tiles, and for which list that was found.
    at: Option<(u64, Option<usize>)>,
    /// The tile the arrow keys are on.
    cursor: usize,
    /// Files the user added that have not been looked at yet.
    added: Vec<PathBuf>,
    /// The first of them that turns out to be a picture becomes the wallpaper.
    choose: bool,
    /// The full picture of this one is on its way; if it fails, go back.
    checking: Option<Background>,
    trouble: Option<(Arc<str>, f64)>,
    detail: Latest<Image>,
    look: Latest<(u64, Image, Option<Image>)>,
    shown: Option<Shown>,
    before: Option<Shown>,
    /// The user's own accent colour, kept while the wallpaper decides.
    accent: Option<Color>,
    recent: Vec<PathBuf>,
}

/// Seconds a message stays.
const TROUBLE: f64 = 9.0;
/// Pictures the user added that are kept in the list.
const RECENT_MAX: usize = 24;

/// A glass panel for choosing the wallpaper and tuning how it looks.
///
/// It shows the built-in scenes, pictures your app offers and pictures the user added
/// with the file dialog or by dropping them on the window. Every change is applied to
/// the window at once; `bg` holds it, so that you can save it with
/// [`Background::to_text`]. The value must be what the window shows: set it with
/// [`Ui::set_background`] when your app starts.
///
/// ```no_run
/// # use synex_ui::prelude::*;
/// # use std::path::PathBuf;
/// # fn demo(ui: &mut Ui, wall: &mut Background, own: &mut Vec<PathBuf>, included: &[PathBuf]) {
/// if WallpaperPicker::new().files(included).recent(own).show(ui, wall).changed() {
///     println!("save {:?}", wall.to_text());
/// }
/// # }
/// ```
pub struct WallpaperPicker<'a> {
    scenes: Vec<Scene>,
    pictures: Vec<(Arc<str>, Background)>,
    files: &'a [PathBuf],
    recent: Option<&'a mut Vec<PathBuf>>,
    add: bool,
    drops: bool,
    appearance: bool,
    glass: bool,
    look: Background,
    id: Option<Id>,
    style: Style,
}

impl Styled for WallpaperPicker<'_> {
    fn style_mut(&mut self) -> &mut Style {
        &mut self.style
    }
}

impl Default for WallpaperPicker<'_> {
    fn default() -> Self {
        WallpaperPicker::new()
    }
}

impl<'a> WallpaperPicker<'a> {
    pub fn new() -> Self {
        WallpaperPicker {
            scenes: Scene::ALL.to_vec(),
            pictures: Vec::new(),
            files: &[],
            recent: None,
            add: true,
            drops: true,
            appearance: true,
            glass: true,
            look: Background::default(),
            id: None,
            style: Style::column().padding(24.0).width(Len::FULL).min_width(240.0).designed(),
        }
    }
    /// The built-in scenes to offer. All of them by default.
    pub fn scenes(mut self, s: impl IntoIterator<Item = Scene>) -> Self {
        self.scenes = s.into_iter().collect();
        self
    }
    /// Offer a wallpaper of any kind under a name. If it has a look of its own, such as a
    /// blur, choosing it sets that look; otherwise the user's settings stay.
    pub fn picture(mut self, name: impl Into<Arc<str>>, bg: Background) -> Self {
        self.pictures.push((name.into(), bg));
        self
    }
    /// Offer picture files. Only those on the screen are read, so there may be thousands.
    pub fn files(mut self, f: &'a [PathBuf]) -> Self {
        self.files = f;
        self
    }
    /// Pictures the user added, the last one first, 24 at most: the picker cuts off the
    /// rest. It changes the list; save it if it should be there next time. Without this it
    /// is kept until the app ends. For a list of your own use `files`.
    pub fn recent(mut self, r: &'a mut Vec<PathBuf>) -> Self {
        self.recent = Some(r);
        self
    }
    /// Whether the user may add pictures. On by default.
    pub fn can_add(mut self, on: bool) -> Self {
        self.add = on;
        self
    }
    /// Whether pictures dropped anywhere on the window become the wallpaper. On by
    /// default, and always off with `can_add(false)`.
    pub fn accept_drops(mut self, on: bool) -> Self {
        self.drops = on;
        self
    }
    /// Whether to show light and dark, the accent colour and the glass. On by default.
    pub fn appearance(mut self, on: bool) -> Self {
        self.appearance = on;
        self
    }
    /// Blur, dimming, depth and so on that the reset button brings back; what is on this
    /// wallpaper does not matter. For apps that do not start with a plain one.
    pub fn default_look(mut self, bg: Background) -> Self {
        self.look = bg;
        self
    }
    /// Leave out the glass and the padding, to put the picker on a panel of your own.
    pub fn frameless(mut self) -> Self {
        self.glass = false;
        self
    }
    pub fn id(mut self, id: Id) -> Self {
        self.id = Some(id);
        self
    }

    pub fn show(mut self, ui: &mut Ui, bg: &mut Background) -> Response {
        crate::widgets::dressed!(self, ui, show(bg));
        let id = self.id.unwrap_or_else(|| ui.make_id("wallpaper-picker"));
        let words = ui.locale().wallpaper;
        let mut resp = ui.interact(id, Sense::HOVER);
        ui.describe(id, Semantics::new(Role::Group, words.title));
        // Taken out while the picker is built, because it also needs the `Ui`.
        let mut s: PickerState = ui.with_state(id, std::mem::take);
        thumbs(ui, Thumbs::collect);
        let before = bg.clone();
        let mut own = std::mem::take(&mut s.recent);
        let given = self.recent.take();
        let kept = given.is_some();
        let recent = given.unwrap_or(&mut own);

        let mut choice = self.take_files(ui, id, &mut s, recent, bg, &words);
        self.check_loading(ui, &mut s, bg, &words);

        let scale = row_scale(ui);
        let style = std::mem::take(&mut self.style).scaled(scale);
        let body = |ui: &mut Ui| {
            let inner = id.with("inner");
            let w = ui.rect_of(inner).map_or(0.0, |r| r.w);
            ui.add(Node::new(inner, Style::column().gap(16.0 * scale).width(Len::FULL)), |ui| {
                self.header(ui, id, &words, bg);
                trouble(ui, id, &words, &mut s.trouble);
                if w > 0.0 {
                    // In a narrow place choosing comes first and fine tuning last.
                    let wide = w >= 600.0 * scale;
                    self.controls(ui, id, &words, &mut s, bg, w, wide);
                    if let Some(c) = self.board(ui, id, &words, &mut s, bg, recent, w) {
                        choice = Some(c);
                    }
                    if !wide {
                        ui.add(Node::new(id.with("right"), Style::column().gap(12.0 * scale)), |ui| {
                            tuning(ui, id.with("tuning"), &words, bg);
                            if self.appearance {
                                appearance(ui, id.with("appearance"), &words, &mut s);
                            }
                        });
                    }
                } else {
                    // The width decides about the layout and is known in the next frame.
                    ui.request_repaint();
                }
            });
        };
        if self.glass {
            Panel::new().id(id).styled(|_| style).show(ui, body);
        } else {
            ui.add(Node::new(id, style.padding(0.0)), body);
        }

        if let Some((new, from)) = choice {
            *bg = new;
            ui.set_background_with(bg.clone(), Transition::RippleFrom(from));
            s.checking = Some(bg.clone());
        } else if *bg != before {
            ui.set_background_with(bg.clone(), Transition::None);
        }
        resp.changed = *bg != before;
        if !kept {
            s.recent = own;
        }
        ui.set_state(id, s);
        resp
    }

    /// Files from the dialog and dropped ones: put them on the list, look at them, and use
    /// the first one that is a picture.
    fn take_files(
        &self,
        ui: &mut Ui,
        id: Id,
        s: &mut PickerState,
        recent: &mut Vec<PathBuf>,
        bg: &Background,
        words: &WallpaperText,
    ) -> Option<(Background, Vec2)> {
        let mut files = ui.file_dialog_result(id.with("dialog")).unwrap_or_default();
        if self.add && self.drops && ui.is_enabled() && !ui.dropped_files().is_empty() {
            let accepts = FileDialog::wallpapers();
            let (good, bad): (Vec<_>, Vec<_>) = ui.dropped_files().iter().cloned().partition(|f| accepts.accepts(f));
            if let (true, Some(f)) = (good.is_empty(), bad.first()) {
                s.trouble = Some((words.about(Problem::NotAPicture, &file_name(f)).into(), ui.time()));
            }
            files.extend(good);
        }
        if !files.is_empty() {
            s.choose = true;
            s.trouble = None;
        }
        for f in files.into_iter().rev() {
            // It may have failed before and be repaired by now.
            let key = key_of(&Source::File(f.clone()));
            thumbs(ui, |t| {
                if let Some((Some(Err(_)), _)) = t.entries.get(&key) {
                    t.entries.remove(&key);
                }
            });
            if !self.files.contains(&f) {
                recent.retain(|r| *r != f);
                recent.insert(0, f.clone());
            }
            s.added.retain(|a| *a != f);
            s.added.insert(0, f);
        }
        recent.truncate(RECENT_MAX);

        let mut choice = None;
        let mut left = Vec::new();
        for f in std::mem::take(&mut s.added) {
            let source = Source::File(f.clone());
            match thumb(ui, &source, None) {
                None => left.push(f),
                Some(Ok(_)) if s.choose => {
                    s.choose = false;
                    let tile = tile_id(id, key_of(&source));
                    let from = ui.screen_rect(tile).unwrap_or(rect(0.0, 0.0, ui.window_size().x, ui.window_size().y));
                    choice = Some((dress(&Background { source, ..Background::default() }, bg), from.center()));
                }
                Some(Ok(_)) => {}
                Some(Err(p)) => {
                    recent.retain(|r| *r != f);
                    s.trouble = Some((words.about(p, &file_name(&f)).into(), ui.time()));
                }
            }
        }
        s.added = left;
        choice
    }

    /// If the picture itself cannot be loaded, go back to what the window shows.
    fn check_loading(&self, ui: &mut Ui, s: &mut PickerState, bg: &mut Background, words: &WallpaperText) {
        if !ui.background_loading()
            && let Some(tried) = s.checking.take()
        {
            if ui.background_error().is_some() {
                let p = tried.path().map(|p| if p.exists() { Problem::Unreadable } else { Problem::Missing });
                let name = tried.path().map_or_else(|| words.picture.to_string(), file_name);
                s.trouble = Some((words.about(p.unwrap_or(Problem::NotAPicture), &name).into(), ui.time()));
                *bg = ui.background().clone();
            }
        }
    }

    fn header(&self, ui: &mut Ui, id: Id, words: &WallpaperText, bg: &mut Background) {
        let t = ui.theme();
        // Colours that the app offers for a scene are as good as its own.
        let source = match &bg.source {
            Source::Scene(s, _) if !self.pictures.iter().any(|p| p.1.source == bg.source) => Source::Scene(*s, s.default_colors()),
            s => s.clone(),
        };
        let fresh = Background { source, ..self.look.clone() };
        let before: Option<Appearance> = ui.state::<Option<Appearance>>(Id::new(BEFORE)).filter(|_| self.appearance);
        let changed = *bg != fresh || before.is_some_and(|b| b != (ui.scheme(), ui.accent(), ui.glass_density()));
        let v = ui.animate_bool(id.with("reset-shown"), changed, Spring::SMOOTH).clamp(0.0, 1.0);
        // On a panel of its own it has a title; elsewhere the line is there only while needed.
        let k = row_scale(ui);
        let height = if self.glass { 28.0 * k } else { 28.0 * k * v };
        if height < 0.5 {
            return;
        }
        ui.add(Node::new(id.with("header"), Style::row().height(height).shrink(0.0).gap(8.0 * k)), |ui| {
            if self.glass {
                let title = id.with("title");
                ui.describe(title, Semantics::new(Role::Heading, words.title));
                ui.text_node(title, Style::row().grow(1.0), TextSpec::new(words.title, t.title2.clone()).ellipsis(), t.text);
            } else {
                ui.spacer();
            }
            if v > 0.01 {
                ui.add(Node::new(id.with("reset"), Style::row().shrink(0.0)).opacity(v).inert(!changed), |ui| {
                    let b = Button::new(words.reset).id(id.with("reset-button")).icon(icons::UNDO).plain().small();
                    if b.show(ui).clicked() {
                        *bg = fresh;
                        if let Some((scheme, accent, density)) = before {
                            ui.set_scheme(scheme);
                            ui.set_accent(accent);
                            ui.set_glass_density(density);
                        }
                    }
                });
            }
        });
    }

    fn controls(&self, ui: &mut Ui, id: Id, words: &WallpaperText, s: &mut PickerState, bg: &mut Background, w: f32, wide: bool) {
        let win = ui.window_size().max(Vec2::ONE);
        let left = if wide { (w * 0.55).round() } else { w };
        // Shaped like the window. In a tall window it gets narrower instead of very high.
        let high = (left * win.y / win.x).clamp(left * 0.25, left * 0.72).round();
        let size = vec2((high * win.x / win.y).round().min(left), high);
        let k = row_scale(ui);
        let outer = if wide { Style::row().align(Align::Start).gap(28.0 * k) } else { Style::column().gap(16.0 * k) };
        ui.add(Node::new(id.with("controls"), outer), |ui| {
            let column = |w: Option<f32>| {
                let c = Style::column().gap(12.0 * k);
                w.map_or(c.clone().grow(1.0), |w| c.width(w).shrink(0.0))
            };
            ui.add(Node::new(id.with("left"), column(Some(left))), |ui| {
                // The name the app gave it.
                let name = self.pictures.iter().find(|p| p.1.source == bg.source).map(|p| p.0.clone());
                preview(ui, id.with("preview"), words, s, bg, name, size);
                if self.appearance && wide {
                    appearance(ui, id.with("appearance"), words, s);
                }
            });
            if wide {
                ui.add(Node::new(id.with("right"), column(None)), |ui| tuning(ui, id.with("tuning"), words, bg));
            }
        });
    }
}

/// Combine a new wallpaper with the settings of the one before.
fn dress(new: &Background, now: &Background) -> Background {
    if !new.is_plain() {
        return new.clone();
    }
    // Zoom, focus and what is played belong to a picture, everything else to the user's taste.
    let fit = if now.fit == Fit::Tile { Fit::Cover } else { now.fit };
    Background { source: new.source.clone(), focus: new.focus, zoom: new.zoom, part: new.part, repeat: new.repeat, playing: true, fit, ..now.clone() }
}

fn file_name(p: &Path) -> String {
    p.file_name().unwrap_or(p.as_os_str()).to_string_lossy().into_owned()
}

/// A message about a file that did not work.
fn trouble(ui: &mut Ui, id: Id, words: &WallpaperText, what: &mut Option<(Arc<str>, f64)>) {
    let id = id.with("trouble");
    let now = ui.time();
    if let Some((_, at)) = what {
        let left = TROUBLE - (now - *at);
        if left <= 0.0 {
            // Leave the text for the way out.
            *what = None;
        } else {
            ui.request_repaint_after(left as f32 + 0.02);
        }
    }
    let mut last: Option<Arc<str>> = ui.state(id);
    if let Some((text, _)) = what {
        last = Some(text.clone());
        ui.set_state(id, last.clone());
    }
    let (Some(v), Some(text)) = (ui.presence(id, what.is_some(), Spring::SNAPPY), last) else { return };
    let t = ui.theme();
    if what.is_some() {
        ui.describe(id, Semantics::new(Role::Alert, &*text));
    }
    // It pushes the rest down by its height, which is known after the first frame.
    let body = id.with("body");
    let h = ui.rect_of(body).map_or(0.0, |r| r.h);
    let shown = v.clamp(0.0, 1.0);
    let k = row_scale(ui);
    let outer = Style::column().height(h * v).margin((0.0, 0.0, 0.0, -16.0 * k * (1.0 - shown)));
    ui.add(Node::new(id, outer).opacity(shown).clip(0.0), |ui| {
        let (radius, tint) = (t.radius_md, t.warning);
        let style = Style::row().gap(10.0 * k).padding((14.0 * k, 6.0 * k, 8.0 * k, 6.0 * k)).min_height(44.0 * k).shrink(0.0);
        let node = Node::new(body, style).paint(move |p, r| {
            p.rect(r, radius, tint.with_alpha(0.16));
            p.stroke(r, radius, 1.0, tint.with_alpha(0.30));
        });
        ui.add(node, |ui| {
            super::button::icon_node(ui, icons::WARNING, 18.0 * k, t.warning);
            let font = t.body.clone().size(13.0 * k);
            ui.text_node(body.with("text"), Style::row().grow(1.0), TextSpec::new(text, font), t.text);
            if Button::icon_only(icons::CLOSE, words.close).id(body.with("close")).plain().small().show(ui).clicked() {
                *what = None;
            }
        });
    });
}

// --- Preview -----------------------------------------------------------------

/// Where the whole picture lands in an area, as in `image_uv` of `background.wgsl`.
/// `k` is the size of the area compared to the window.
fn placed(bg: &Background, picture: Vec2, area: Vec2, zoom: f32, k: f32) -> Rect {
    let (a, b) = (area.x / picture.x, area.y / picture.y);
    let shown = match bg.fit {
        Fit::Cover => picture * (a.max(b) * zoom),
        Fit::Contain => picture * (a.min(b) * zoom),
        Fit::Stretch => return Rect::from_center_size(area * 0.5, area * zoom),
        Fit::Tile => return Rect::from_min_size(Vec2::ZERO, picture * (k * zoom)),
    };
    Rect::from_min_size((area - shown) * bg.focus, shown)
}

/// Height of a scene painted 480 pixels wide. In a very narrow window the preview has no width.
fn detail_height(size: Vec2) -> u32 {
    (480.0 * size.y / size.x.max(1.0)).clamp(1.0, 2000.0) as u32
}

fn preview(ui: &mut Ui, id: Id, words: &WallpaperText, s: &mut PickerState, bg: &mut Background, name: Option<Arc<str>>, size: Vec2) {
    let t = ui.theme();
    let win = ui.window_size().max(Vec2::ONE);
    let k = size.x / win.x;
    let scale = row_scale(ui);
    let key = key_of(&bg.source);

    // The real picture if the window has it, otherwise the thumbnail for the moment.
    // What a shader paints is only on the graphics card.
    let shown = ui.wall.picture().filter(|_| ui.background().source == bg.source && !matches!(bg.source, Source::Shader(..)));
    let (picture, whole) = (shown.map(|p| p.small().clone()), shown.map(|p| p.size()));
    let real = match &bg.source {
        Source::Image(i) => Some(i.size()),
        _ => whole,
    };
    let is_picture = !matches!(bg.source, Source::Scene(..) | Source::Color(_) | Source::Shader(..));
    let (small, problem) = match thumb(ui, &bg.source, picture.clone()) {
        Some(Ok(t)) => (Some(t.image), None),
        Some(Err(p)) => (None, Some(p)),
        None => (None, None),
    };
    let detail = match (&bg.source, picture) {
        (Source::Scene(scene, colors), _) => {
            let (scene, colors, h) = (*scene, *colors, detail_height(size));
            let key = hash_of((key, h));
            s.detail.want(ui, key, move || paint_scene(scene, &colors, 480, h, STILL)).map(|d| (d.0 == key, d.1))
        }
        (_, Some(full)) => {
            let key = hash_of((key, "picture"));
            s.detail.want(ui, key, move || full.covering(PREVIEW.0, PREVIEW.1)).map(|d| (d.0 == key, d.1))
        }
        _ => None,
    };
    // Colours of a scene change while they are being dragged: keep showing the last ones.
    let kind = match &bg.source {
        Source::Scene(scene, _) => hash_of(scene),
        _ => key,
    };
    let known = s.shown.as_ref().is_some_and(|x| x.key == kind);
    let base = match detail {
        Some((true, i)) => Some(i),
        Some((false, i)) if known && !is_picture => Some(i),
        _ => small,
    };
    if let Some(base) = base {
        let picture = real.unwrap_or(base.size());
        // The shader blurs by averaging blocks and smoothing them, which is about this wide.
        let on_screen = placed(bg, picture, size, bg.zoom, k).w;
        let sigma = if is_picture && bg.blur > 0.5 { (bg.blur * 0.62 * k * base.size().x / on_screen.max(1.0)).min(60.0) } else { 0.0 };
        let (tone, bars) = (Tone::of(bg), is_picture && bg.fit == Fit::Contain);
        let plain = sigma < 0.2 && tone == Tone::PLAIN && !bars;
        let made = if plain {
            Some((kind, base.clone(), None))
        } else {
            let key = hash_of((base.id(), sigma.to_bits(), tone.key(), bars));
            let image = base.clone();
            let work = move || {
                let soft = bars.then(|| match tone.behind {
                    // One plain colour instead of a blurred copy.
                    Some(c) => develop(&Image::from_rgba(1, 1, c.with_alpha(1.0).to_u8().to_vec()).expect("one pixel"), 0.0, tone),
                    None => develop(&image.covering(80, 50), 4.0, tone),
                });
                (kind, develop(&image, sigma, tone), soft)
            };
            s.look.want(ui, key, work).map(|d| d.1).filter(|d| d.0 == kind)
        };
        // Better a picture without the look than none.
        let (_, image, soft) = made.unwrap_or((kind, base, None));
        if !known {
            s.before = s.shown.take();
            ui.set_animation(id.with("fade"), if s.before.is_some() { 0.0 } else { 1.0 });
        }
        s.shown = Some(Shown { key: kind, image, soft });
    }
    let fade = ui.animate(id.with("fade"), 1.0, Spring::new(0.38, 1.0)).clamp(0.0, 1.0);
    if fade > 0.995 {
        s.before = None;
    }

    // Focus: only where the picture sticks out or leaves room.
    let picture = real.or(s.shown.as_ref().map(|s| s.image.size())).unwrap_or(size);
    let slack = placed(bg, picture, size, bg.zoom, k).size() - size;
    let can = is_picture && matches!(bg.fit, Fit::Cover | Fit::Contain);
    let (can_x, can_y) = (can && slack.x.abs() > 1.0, can && slack.y.abs() > 1.0);
    let can = can_x || can_y;
    let resp = ui.interact(id, if can { Sense::DRAG | Sense::FOCUS } else { Sense::HOVER });
    let knob = KNOB * scale;
    let edge = Vec2::splat(knob * 0.5 + 5.0 * scale);
    if can {
        if resp.hovered {
            ui.set_cursor(if resp.pressed { CursorIcon::Grabbing } else { CursorIcon::Grab });
        }
        // In a mirrored picture the other side is meant.
        let mut f = mirrored(bg, bg.focus);
        if resp.pressed && let Some(p) = resp.pointer {
            f = (p - resp.rect.min() - edge) / (size - edge * 2.0).max(Vec2::ONE);
        }
        if resp.focused {
            for (mods, d) in [(Modifiers::NONE, 0.02), (Modifiers::SHIFT, 0.10)] {
                for (key, by) in [(Key::Left, vec2(-d, 0.0)), (Key::Right, vec2(d, 0.0)), (Key::Up, vec2(0.0, -d)), (Key::Down, vec2(0.0, d))] {
                    if ui.consume_key(mods, key) {
                        f = f + by;
                    }
                }
            }
        }
        if resp.double_clicked {
            f = vec2(0.5, 0.5);
        }
        let f = mirrored(bg, f);
        let f = vec2(if can_x { f.x } else { bg.focus.x }, if can_y { f.y } else { bg.focus.y });
        if f != bg.focus {
            *bg = bg.clone().focus(f.x, f.y);
        }
    }
    let waiting = s.detail.is_waiting() || s.look.is_waiting() || s.shown.is_none() && problem.is_none();
    let name = name.unwrap_or_else(|| match &bg.source {
        Source::Color(_) => words.plain_color.into(),
        Source::Scene(s, _) => words.scene(*s).into(),
        Source::File(p) => p.file_stem().unwrap_or(p.as_os_str()).to_string_lossy().into(),
        _ => words.picture.into(),
    });
    let percent = |v: f32| format!("{:.0}%", v * 100.0);
    let about = if can { Semantics::new(Role::Slider, words.focus) } else { Semantics::new(Role::Image, words.preview) };
    ui.describe(id, about.value(match problem {
        _ if waiting => "loading".into(),
        Some(p) => words.about(p, &name),
        None if can => format!("{}, {}", percent(bg.focus.x), percent(bg.focus.y)),
        None => name.to_string(),
    }));

    // Geometry moves on springs, but jumps along with a new picture, and with the place when the
    // theme gets another scale. Then the final width of the place is known one frame later.
    let zoom = bg.zoom * (1.0 + if is_picture { 2.0 * bg.parallax / win.x.min(win.y) } else { 0.0 });
    let to = if is_picture {
        let r = placed(bg, picture, size, zoom, k);
        let x = if bg.flip.0 && bg.fit != Fit::Tile { size.x - r.right() } else { r.x };
        rect(x, if bg.flip.1 && bg.fit != Fit::Tile { size.y - r.bottom() } else { r.y }, r.w, r.h)
    } else { Rect::from_min_size(Vec2::ZERO, size) };
    let spring = if resp.pressed { Spring::new(0.08, 1.0) } else { Spring::new(0.26, 0.95) };
    let mut geometry = [to.x, to.y, to.w, to.h];
    let moved = ui.with_state(id.with("of"), |(of, at, again): &mut (u64, f32, bool)| {
        let resized = *at > 0.0 && *at != scale;
        let moved = *of != kind || resized || *again;
        (*of, *at, *again) = (kind, scale, resized);
        moved
    });
    for (i, v) in geometry.iter_mut().enumerate() {
        let a = id.with(("geometry", i));
        if moved {
            ui.set_animation(a, *v);
        }
        *v = ui.animate(a, *v, spring);
    }
    let [x, y, w, h] = geometry;
    let place = rect(x, y, w, h);

    let over = Over {
        dim: ui.animate(id.with("dim"), bg.dim, Spring::TIGHT).clamp(0.0, 1.0),
        vignette: ui.animate(id.with("vignette"), bg.vignette, Spring::TIGHT).clamp(0.0, 1.0),
        thirds: ui.animate_bool(id.with("thirds"), resp.pressed && can, Spring::SMOOTH).clamp(0.0, 1.0),
        drop: ui.animate_bool(id.with("drop"), ui.files_hovering() && ui.is_enabled(), Spring::SNAPPY),
    };
    let tile = bg.fit == Fit::Tile && is_picture;
    let (shown, before) = (s.shown.clone(), s.before.clone());
    let radius = t.radius_md;
    let (empty, faint, line, accent, on_accent) = (t.well, t.text_tertiary, t.outline, t.accent, t.on_accent);
    let broken = problem.is_some() && s.shown.is_none();
    let ring = resp.focus_visible.then_some(t.focus);
    let (font, words_drop) = (t.body_strong.clone(), words.drop);
    let node = Node::new(id, Style::stack().size(size.x, size.y).shrink(0.0).align_self(Align::Center));
    let node = node.paint(move |p, r| {
        p.with_clip(r, radius, |p| {
            p.rect(r, 0.0, empty);
            if let Some(b) = &before {
                p.image(&b.image, r, 0.0, Fit::Cover);
            }
            if let Some(s) = &shown {
                p.with_opacity(fade, |p| paint_wall(p, r, s, place.translate(r.min()), tile));
            }
            over.paint(p, r);
            if broken {
                p.icon(icons::WARNING, r.centered_square(30.0 * scale), faint);
            }
        });
        // A soft edge, so that a dark picture does not melt into the glass.
        p.inset_shadow(r, radius, Shadow::new(Color::black(0.22), 6.0, 1.0));
        p.stroke(r, radius, 1.0 / p.scale_factor(), line);
        if let Some(c) = ring {
            focus_ring(p, r, radius, c);
        }
        let v = over.drop;
        if v > 0.01 {
            p.with_opacity(v, |p| {
                p.rect(r, radius, accent.with_alpha(0.62));
                let inner = r.expand(lerp(-22.0 * scale, -12.0 * scale, v));
                dashes(p, inner, (radius - 4.0 * scale).max(4.0 * scale), 2.0, scale, on_accent.fade(0.9));
                let c = r.center();
                p.icon(icons::IMAGE, Rect::from_center_size(c - vec2(0.0, 14.0 + 6.0 * v) * scale, Vec2::splat(32.0 * scale)), on_accent);
                p.text_centered(&TextSpec::new(words_drop, font), Rect::from_center_size(c + vec2(0.0, 18.0 * scale), vec2(r.w, 24.0 * scale)), on_accent);
            });
        }
    });
    let rest = 1.0 - over.drop.clamp(0.0, 1.0);
    ui.add(node, |ui| {
        // A small preview has no room for the size.
        let real = real.filter(|_| size.x > 230.0 * scale);
        chip(ui, id.with("chip"), &name, real, s.checking.is_some() && ui.background_loading(), rest);
        if let Some(v) = ui.presence(id.with("knob"), can, Spring::BOUNCY) {
            let at = edge + mirrored(bg, bg.focus) * (size - edge * 2.0);
            let spring = if resp.pressed { Spring::new(0.08, 1.0) } else { Spring::SNAPPY };
            let at = vec2(ui.animate(id.with("knob-x"), at.x, spring), ui.animate(id.with("knob-y"), at.y, spring));
            let grown = ui.animate(id.with("knob-size"), if resp.pressed { 1.28 } else if resp.hovered { 1.08 } else { 1.0 }, Spring::BOUNCY);
            let lens = Glass { blur: 0.0, refraction: 16.0, bezel: 10.0, tint: Color::white(0.10), legibility: 0.0, rim: 1.3, ..t.glass_control }.see_through();
            let lens = lens.shadow(0.40, 10.0, 2.0);
            let style = Style::row().size(knob, knob).absolute(Some(at.x - knob * 0.5), Some(at.y - knob * 0.5), None, None);
            let node = Node::new(id.with("knob"), style).scale(grown * lerp(0.5, 1.0, v)).opacity(v.min(1.0) * rest);
            ui.leaf(node.glass(lens, Radii::PILL, GlassState::default()).inert(true).paint(move |p, r| {
                p.circle(r.center() + vec2(0.0, 0.5 * scale), 3.6 * scale, Color::black(0.30));
                p.circle(r.center(), 3.0 * scale, Color::WHITE);
            }));
        }
    });
}

/// A place in the picture, seen in the mirror if the wallpaper is.
fn mirrored(bg: &Background, p: Vec2) -> Vec2 {
    vec2(if bg.flip.0 { 1.0 - p.x } else { p.x }, if bg.flip.1 { 1.0 - p.y } else { p.y })
}

/// Diameter of the handle for the focus point.
const KNOB: f32 = 30.0;

/// Name and size of the picture on a capsule of glass.
fn chip(ui: &mut Ui, id: Id, name: &Arc<str>, real: Option<Vec2>, loading: bool, opacity: f32) {
    let t = ui.theme();
    let k = row_scale(ui);
    // White on dark glass in both schemes: it lies on a picture, not on the panel.
    let glass = Glass { tint: Color::black(0.34), legibility: 0.0, blur: 10.0, ..t.glass_control }.shadow(0.22, 8.0, 2.0);
    let style = Style::row().gap(7.0 * k).height(26.0 * k).padding((11.0 * k, 0.0)).absolute(Some(9.0 * k), None, None, Some(9.0 * k)).max_width(Len::Pct(0.8));
    ui.add(Node::new(id, style).glass(glass, Radii::PILL, GlassState::default()).opacity(opacity).inert(true).glide(Spring::SNAPPY), |ui| {
        if let Some(v) = ui.presence(id.with("spinner"), loading, Spring::SMOOTH) {
            let turn = (ui.time() * 5.0) as f32;
            ui.request_repaint();
            ui.leaf(Node::new(id.with("spinner"), Style::row().size(12.0 * k, 12.0 * k).shrink(0.0)).opacity(v.min(1.0)).paint(move |p, r| {
                p.arc(r.center(), 5.0 * k, 1.75 * k, 0.0, std::f32::consts::TAU, Color::white(0.25));
                p.arc(r.center(), 5.0 * k, 1.75 * k, turn, 1.6, Color::WHITE);
            }));
        }
        let font = t.caption.clone().size(12.0 * k).weight(600);
        ui.text_node(id.with("name"), Style::row().min_width(0.0), TextSpec::new(name.clone(), font).ellipsis(), Color::WHITE);
        if let Some(r) = real {
            let size = format!("{} × {}", r.x, r.y);
            let font = t.caption.clone().size(11.5 * k);
            ui.text_node(id.with("size"), Style::row().shrink(0.0), TextSpec::new(size, font), Color::white(0.72));
        }
    });
}

/// The picture as the window shows it. `place` is where it lies, or its first copy.
fn paint_wall(p: &mut Painter, r: Rect, s: &Shown, place: Rect, tile: bool) {
    if tile {
        let (w, h) = (place.w.max(4.0), place.h.max(4.0));
        let (cols, rows) = (((r.w / w).ceil() as u32).min(64), ((r.h / h).ceil() as u32).min(64));
        for y in 0..rows {
            for x in 0..cols {
                p.image(&s.image, rect(r.x + x as f32 * w, r.y + y as f32 * h, w, h), 0.0, Fit::Stretch);
            }
        }
        return;
    }
    if place.x > r.x + 0.5 || place.y > r.y + 0.5 || place.right() < r.right() - 0.5 || place.bottom() < r.bottom() - 0.5 {
        match &s.soft {
            Some(soft) if soft.width() == 1 => p.image(soft, r, 0.0, Fit::Stretch),
            Some(soft) => p.image_tinted(soft, r.expand(r.w * 0.05), 0.0, Fit::Cover, Color::rgb(0.55, 0.55, 0.55)),
            None => p.rect(r, 0.0, Color::BLACK),
        }
    }
    p.image(&s.image, place, 0.0, Fit::Stretch);
}

/// What lies on the picture in the preview.
#[derive(Clone, Copy)]
struct Over {
    dim: f32,
    vignette: f32,
    thirds: f32,
    drop: f32,
}

impl Over {
    fn paint(&self, p: &mut Painter, r: Rect) {
        if self.vignette > 0.004 {
            // The same curve as in the shader, on a grid fine enough to look smooth.
            const N: u32 = 24;
            let aspect = (r.w / r.h).min(1.6);
            let mut v = Vec::with_capacity(((N + 1) * (N + 1)) as usize);
            for y in 0..=N {
                for x in 0..=N {
                    let (u, w) = (x as f32 / N as f32, y as f32 / N as f32);
                    let q = vec2((u - 0.5) * aspect, w - 0.5);
                    v.push((r.at(u, w), Color::black(self.vignette * smooth(0.25, 1.0, q.dot(q) * 1.6))));
                }
            }
            let idx: Vec<u32> = (0..N * N).flat_map(|i| {
                let a = i / N * (N + 1) + i % N;
                [a, a + 1, a + N + 1, a + 1, a + N + 2, a + N + 1]
            }).collect();
            p.mesh(&v, &idx);
        }
        if self.dim > 0.002 {
            p.rect(r, 0.0, Color::black(self.dim));
        }
        if self.thirds > 0.01 {
            let c = Color::white(0.42 * self.thirds);
            for i in [1.0, 2.0] {
                p.line(r.at(i / 3.0, 0.0), r.at(i / 3.0, 1.0), 1.0, c);
                p.line(r.at(0.0, i / 3.0), r.at(1.0, i / 3.0), 1.0, c);
            }
        }
    }
}

// --- Controls ----------------------------------------------------------------

fn tuning(ui: &mut Ui, id: Id, words: &WallpaperText, bg: &mut Background) {
    let well = 30.0 * row_scale(ui);
    let is_picture = !matches!(bg.source, Source::Scene(..) | Source::Color(_) | Source::Shader(..));
    // Known as soon as the window shows it.
    let film = is_picture && ui.background().source == bg.source && ui.background_playback().is_some();
    if let Source::Color(c) = &mut bg.source {
        labelled(ui, id.with("color"), words.plain_color, |ui| {
            ColorWell::new(words.plain_color).show(ui, c);
        });
        return;
    }
    let which = if let Source::Scene(s, _) = bg.source { Some(s) } else { None };
    if let Source::Scene(_, colors) | Source::Shader(_, colors) = &mut bg.source {
        labelled(ui, id.with(("colors", which)), words.colors, |ui| {
            for (i, c) in colors.iter_mut().enumerate() {
                ColorWell::new(format!("{} {}", words.colors, i + 1)).id(id.with(("color", i))).size(well, well).show(ui, c);
            }
        });
    } else {
        let mut at = FITS.iter().position(|f| f.0 == bg.fit).unwrap_or(0);
        if Segmented::new(words.fits).show(ui, &mut at).changed {
            bg.fit = FITS[at.min(3)].0;
        }
    }
    if film {
        Switch::new(words.playing).show(ui, &mut bg.playing);
    }
    if film || !is_picture {
        Slider::new(0.0..=4.0).label(words.speed).show(ui, &mut bg.speed);
    }
    if is_picture {
        Slider::new(0.0..=60.0).label(words.blur).show(ui, &mut bg.blur);
    }
    Slider::new(0.0..=0.8).label(words.dim).show(ui, &mut bg.dim);
    Slider::new(0.0..=2.0).label(words.saturation).show(ui, &mut bg.saturation);
    Slider::new(0.0..=1.0).label(words.vignette).show(ui, &mut bg.vignette);
    Slider::new(0.0..=40.0).label(words.parallax).show(ui, &mut bg.parallax);
    if is_picture {
        Slider::new(1.0..=4.0).label(words.zoom).show(ui, &mut bg.zoom);
    }
    let mut open = ui.with_state(id.with("adjust"), |o: &mut bool| *o);
    let head = Collapsible::new(words.adjust).key("adjust").plain().show(ui, &mut open, |ui| {
        Slider::new(-0.5..=0.5).label(words.brightness).show(ui, &mut bg.brightness);
        Slider::new(0.0..=2.0).label(words.contrast).show(ui, &mut bg.contrast);
        Slider::new(0.0..=360.0).label(words.hue).show(ui, &mut bg.hue);
        labelled(ui, id.with("tint"), words.tint, |ui| {
            ColorWell::new(words.tint).id(id.with("tint-color")).alpha(true).size(well, well).show(ui, &mut bg.tint);
        });
        if is_picture {
            Switch::new(words.mirror).show(ui, &mut bg.flip.0);
        }
    });
    if head.changed {
        ui.with_state(id.with("adjust"), |o: &mut bool| *o = open);
    }
}

type Appearance = (Scheme, Option<Color>, f32);
/// Where all pickers keep what the app had set before the user changed it.
const BEFORE: &str = "synex-wallpaper-appearance";

/// Light or dark, the accent colour, and how milky the glass is.
fn appearance(ui: &mut Ui, id: Id, words: &WallpaperText, s: &mut PickerState) {
    let had: Appearance = (ui.scheme(), ui.accent(), ui.glass_density());
    let schemes = [Scheme::Auto, Scheme::Light, Scheme::Dark];
    let mut at = schemes.iter().position(|x| *x == ui.scheme()).unwrap_or(0);
    if Segmented::new(words.schemes).show(ui, &mut at).changed {
        ui.set_scheme(schemes[at.min(2)]);
    }
    let mut from_wall = ui.accent().is_none();
    let before = from_wall;
    Switch::new(words.accent_from_wallpaper).show(ui, &mut from_wall);
    let own = id.with("accent");
    if let Some(v) = ui.presence(own, !from_wall, Spring::new(0.36, 0.86)) {
        let v = v.clamp(0.0, 1.0);
        let k = row_scale(ui);
        ui.add(Node::new(own, Style::column().height(34.0 * k * v).shrink(0.0)).opacity(v).inert(from_wall), |ui| {
            labelled(ui, id.with("accent-row"), words.accent, |ui| {
                let mut c = ui.accent().or(s.accent).unwrap_or(ui.theme().accent);
                if ColorWell::new(words.accent).id(id.with("accent-color")).size(30.0 * k, 30.0 * k).show(ui, &mut c).changed {
                    ui.set_accent(Some(c));
                    s.accent = Some(c);
                }
            });
        });
    }
    if from_wall != before {
        let own = s.accent.unwrap_or(ui.theme().accent);
        s.accent = Some(own);
        ui.set_accent((!from_wall).then_some(own));
    }
    let mut density = ui.glass_density();
    if Slider::new(0.0..=1.0).label(words.glass).show(ui, &mut density).changed {
        ui.set_glass_density(density);
    }
    if had != (ui.scheme(), ui.accent(), ui.glass_density()) {
        ui.with_state(Id::new(BEFORE), |b: &mut Option<Appearance>| _ = b.get_or_insert(had));
    }
}

/// A dashed line around `r`. It is enlarged as a whole, so that the dashes grow with its width.
fn dashes(p: &mut Painter, r: Rect, radius: f32, width: f32, k: f32, color: Color) {
    let plain = Rect::from_min_size(r.min(), r.size() * (1.0 / k));
    p.with_scale(r.min(), k, |p| dashed_outline(p, plain, radius / k, width, 0.0, color));
}

/// A line with a text on the left and controls on the right.
fn labelled(ui: &mut Ui, id: Id, text: &'static str, f: impl FnOnce(&mut Ui)) {
    let t = ui.theme();
    let k = row_scale(ui);
    ui.add(Node::new(id, Style::row().gap(10.0 * k).min_height(34.0 * k)), |ui| {
        let font = t.body.clone().size(13.0 * k);
        ui.text_node(id.with("text"), Style::row().grow(1.0), TextSpec::new(text, font).ellipsis(), t.text);
        f(ui);
    });
}

// --- Tiles -------------------------------------------------------------------

/// One thing that can be chosen.
enum Item<'b> {
    Scene(Scene),
    Given(&'b Arc<str>, &'b Background),
    File(&'b Path),
    /// A file the user added, which can be removed.
    Own(&'b Path),
    Add,
}

/// Where the tiles are. Everything follows from the width, so tiles outside of the
/// window need not be laid out at all.
struct Plan {
    cols: usize,
    /// Size of a picture, without the name below.
    tile: Vec2,
    /// For each section, the index of its first tile, how many it has, and where they start.
    sections: [(usize, usize, f32); 3],
    height: f32,
    /// The one of the theme. All sizes below are multiplied by it.
    scale: f32,
}

const TILE_GAP: f32 = 12.0;
/// Height of a tile's name, and of a section's title.
const NAME: f32 = 24.0;
const SECTION: f32 = 26.0;
const TILE_RADIUS: f32 = 12.0;

impl Plan {
    fn new(width: f32, counts: [usize; 3], scale: f32) -> Plan {
        let gap = TILE_GAP * scale;
        let cols = (((width + gap) / ((122.0 + TILE_GAP) * scale)).floor() as usize).max(2);
        let w = ((width - gap * (cols - 1) as f32) / cols as f32).max(1.0);
        let tile = vec2(w, (w / 1.6).round());
        let (mut first, mut y) = (0, 0.0);
        let sections = counts.map(|n| {
            if n == 0 {
                return (first, 0, y);
            }
            let s = (first, n, y + SECTION * scale);
            first += n;
            y += SECTION * scale + n.div_ceil(cols) as f32 * (tile.y + NAME * scale + 8.0 * scale) + 6.0 * scale;
            s
        });
        Plan { cols, tile, sections, height: (y - 14.0 * scale).max(0.0), scale }
    }
    fn count(&self) -> usize {
        self.sections.iter().map(|s| s.1).sum()
    }
    fn pitch(&self) -> f32 {
        self.tile.y + NAME * self.scale + 8.0 * self.scale
    }
    fn section(&self, i: usize) -> Option<(usize, usize, f32)> {
        self.sections.into_iter().find(|s| i >= s.0 && i < s.0 + s.1)
    }
    fn rect(&self, i: usize) -> Rect {
        let Some((first, _, top)) = self.section(i) else { return Rect::ZERO };
        let (row, col) = ((i - first) / self.cols, (i - first) % self.cols);
        rect(col as f32 * (self.tile.x + TILE_GAP * self.scale), top + row as f32 * self.pitch(), self.tile.x, self.tile.y)
    }
    /// Tiles between two heights.
    fn between(&self, top: f32, bottom: f32) -> Vec<usize> {
        let mut out = Vec::new();
        for (first, n, y) in self.sections {
            if n > 0 && bottom > y {
                let row = |v: f32| ((v - y) / self.pitch()).floor().max(0.0) as usize;
                let (from, to) = ((row(top) * self.cols).min(n), ((row(bottom) + 1) * self.cols).min(n));
                out.extend(first + from..first + to);
            }
        }
        out
    }
    /// The tile above or below, also across sections.
    fn step(&self, i: usize, down: bool) -> usize {
        let from = self.rect(i);
        let near = |j: &usize| {
            let r = self.rect(*j);
            (r.y - from.y).abs() * 1000.0 + (r.x - from.x).abs()
        };
        // A row and the ends of the neighbouring sections are all that can be next to it.
        let n = self.count();
        let reach = self.cols * 2;
        let all = i.saturating_sub(reach)..(i + reach + 1).min(n);
        all.filter(|j| if down { self.rect(*j).y > from.y } else { self.rect(*j).y < from.y }).min_by(|a, b| near(a).total_cmp(&near(b))).unwrap_or(i)
    }
}

/// Tiles are known by what they show, so they keep their state when a list changes.
fn tile_id(picker: Id, key: u64) -> Id {
    picker.with("tile").with(key)
}

/// What the user did to a tile.
enum Act {
    Nothing,
    Choose(Background),
    Remove,
    Browse,
    Explain(Problem),
}

/// How a tile is shown in this frame.
struct TileState {
    selected: bool,
    focus: bool,
    /// Tiles arrive one after another.
    order: usize,
    /// Enter or Space was pressed on it.
    act: bool,
    remove: bool,
}

impl WallpaperPicker<'_> {
    fn item<'b>(&'b self, plan: &Plan, recent: &'b [PathBuf], i: usize) -> Option<Item<'b>> {
        let section = plan.sections.iter().position(|s| i >= s.0 && i < s.0 + s.1)?;
        let k = i - plan.sections[section].0;
        Some(match section {
            0 => Item::Scene(*self.scenes.get(k)?),
            1 => match self.pictures.get(k) {
                Some((name, b)) => Item::Given(name, b),
                None => Item::File(self.files.get(k - self.pictures.len())?),
            },
            _ => recent.get(k).map_or(Item::Add, |p| Item::Own(p)),
        })
    }

    /// The tile of the current wallpaper.
    fn find(&self, s: &mut PickerState, plan: &Plan, recent: &[PathBuf], bg: &Background) -> Option<usize> {
        let is = |i: usize| match (self.item(plan, recent, i), &bg.source) {
            (Some(Item::Scene(a)), Source::Scene(b, _)) => a == *b,
            (Some(Item::Given(_, a)), b) => a.source == *b,
            (Some(Item::File(a) | Item::Own(a)), Source::File(b)) => a == b.as_path(),
            _ => false,
        };
        // Looking through thousands of files takes a while, so only when something changed.
        let list = (key_of(&bg.source), plan.count(), self.files.first(), self.files.last(), recent.first());
        let list = hash_of(list);
        if let Some((l, at)) = s.at
            && l == list
            && at.is_none_or(is)
        {
            return at;
        }
        let at = (0..plan.count()).find(|i| is(*i));
        s.at = Some((list, at));
        at
    }

    #[allow(clippy::too_many_arguments)]
    fn board(
        &self,
        ui: &mut Ui,
        id: Id,
        words: &WallpaperText,
        s: &mut PickerState,
        bg: &Background,
        recent: &mut Vec<PathBuf>,
        w: f32,
    ) -> Option<(Background, Vec2)> {
        let k = row_scale(ui);
        let plan = Plan::new(w, [self.scenes.len(), self.pictures.len() + self.files.len(), recent.len() + self.add as usize], k);
        let n = plan.count();
        if n == 0 {
            return None;
        }
        let t = ui.theme();
        let board = id.with("board");
        let selected = self.find(s, &plan, recent, bg);
        let resp = ui.interact(board, Sense::FOCUS);
        let had = ui.with_state(board.with("focus"), |f: &mut bool| std::mem::replace(f, resp.focused));
        s.cursor = s.cursor.min(n - 1);
        let (mut act, mut remove) = (false, false);
        if resp.focused {
            let mut to = s.cursor;
            if !had && let Some(i) = selected {
                to = i;
            }
            let moves = [
                (Key::Left, to.saturating_sub(1)),
                (Key::Right, (to + 1).min(n - 1)),
                (Key::Up, plan.step(to, false)),
                (Key::Down, plan.step(to, true)),
                (Key::Home, 0),
                (Key::End, n - 1),
            ];
            for (key, i) in moves {
                if ui.consume_key(Modifiers::NONE, key) {
                    to = i;
                }
            }
            act = ui.consume_key(Modifiers::NONE, Key::Enter) || ui.consume_key(Modifiers::NONE, Key::Space);
            remove = ui.consume_key(Modifiers::NONE, Key::Delete) || ui.consume_key(Modifiers::NONE, Key::Backspace);
            if to != s.cursor {
                s.cursor = to;
                ui.scroll_into_view(board.with("cursor"));
            }
        }

        let screen = ui.screen_rect(board).map_or(0.0, |r| r.y);
        let mut visible = plan.between(-screen - plan.pitch(), ui.window_size().y - screen + plan.pitch());
        if resp.focused && !visible.contains(&s.cursor) {
            visible.push(s.cursor);
        }
        let fresh = ui.animate_from(board.with("fresh"), 1.0, 0.0, Spring::SMOOTH) > 0.3;
        let ring = drop_rect(ui, board.with("ring"), selected.map(|i| plan.rect(i)));
        let accent = t.accent;
        let node = Node::new(board, Style::stack().width(Len::FULL).height(plan.height).shrink(0.0)).paint_over(move |p, r| {
            if let Some((at, v)) = ring {
                let at = at.translate(r.min()).expand(lerp(-6.0 * k, 3.25 * k, v));
                p.with_opacity(v.min(1.0), |p| p.stroke(at, (TILE_RADIUS + 3.25) * k, 2.5 * k, accent));
            }
        });

        let (mut choice, mut gone, mut active) = (None, None, None);
        ui.add(node, |ui| {
            for ((_, count, y), title) in plan.sections.into_iter().zip([words.scenes, words.pictures, words.recent]) {
                if count > 0 {
                    let style = Style::row().height(20.0 * k).absolute(Some(0.0), Some(y - SECTION * k), Some(0.0), None);
                    let title_id = board.with(title);
                    ui.describe(title_id, Semantics::new(Role::Heading, title));
                    ui.text_node(title_id, style, TextSpec::new(title, t.caption.clone().size(12.5 * k).weight(600)), t.text_secondary);
                }
            }
            let cursor = Style::stack().size(plan.tile.x, plan.tile.y + NAME * k);
            let at = plan.rect(s.cursor);
            ui.leaf(Node::new(board.with("cursor"), cursor.absolute(Some(at.x), Some(at.y), None, None)).inert(true));
            let mut seen: Vec<Id> = Vec::with_capacity(visible.len());
            for (order, i) in visible.into_iter().enumerate() {
                let Some(item) = self.item(&plan, recent, i) else { continue };
                let on_cursor = resp.focused && i == s.cursor;
                let state = TileState {
                    selected: selected == Some(i),
                    focus: on_cursor && resp.focus_visible,
                    order: if fresh { order } else { (i - plan.section(i).map_or(i, |s| s.0)) % plan.cols },
                    act: on_cursor && act,
                    remove: on_cursor && remove,
                };
                let (tile, what) = self.tile(ui, id, words, &item, plan.rect(i), &state, &mut seen);
                active = active.or(on_cursor.then_some(tile));
                match what {
                    Act::Nothing => {}
                    Act::Choose(_) if state.selected => {}
                    Act::Choose(new) => {
                        let from = ui.screen_rect(tile).map_or(ui.window_size() * 0.5, |r| r.center() - vec2(0.0, NAME * k * 0.5));
                        choice = Some((dress(&new, bg), from));
                    }
                    Act::Remove => gone = Some(i),
                    Act::Browse => ui.open_file_dialog(id.with("dialog"), FileDialog::wallpapers().title(words.add)),
                    Act::Explain(p) => {
                        let name = match item {
                            Item::File(f) | Item::Own(f) => file_name(f),
                            Item::Given(name, _) => name.to_string(),
                            _ => String::new(),
                        };
                        s.trouble = Some((words.about(p, &name).into(), ui.time()));
                    }
                }
            }
        });
        ui.describe(board, Semantics::new(Role::Group, words.title).active(active));
        if let Some(i) = gone {
            let first = plan.sections[2].0;
            if i >= first && i - first < recent.len() {
                recent.remove(i - first);
            }
        }
        choice
    }

    #[allow(clippy::too_many_arguments)]
    fn tile(
        &self,
        ui: &mut Ui,
        picker: Id,
        words: &WallpaperText,
        item: &Item,
        at: Rect,
        state: &TileState,
        seen: &mut Vec<Id>,
    ) -> (Id, Act) {
        let t = ui.theme();
        let k = row_scale(ui);
        let (name_height, radius) = (NAME * k, TILE_RADIUS * k);
        let (key, name, bg): (u64, Arc<str>, Option<Background>) = match item {
            Item::Scene(s) => (hash_of(s), words.scene(*s).into(), Some(Background::scene(*s))),
            Item::Given(name, b) => (hash_of((key_of(&b.source), name)), (*name).clone(), Some((*b).clone())),
            Item::File(p) | Item::Own(p) => {
                let b = Background::file(*p);
                (key_of(&b.source), p.file_stem().unwrap_or(p.as_os_str()).to_string_lossy().into(), Some(b))
            }
            Item::Add => (0, words.add.into(), None),
        };
        // The app may offer the same picture twice.
        let mut id = tile_id(picker, key);
        while seen.contains(&id) {
            id = id.with("again");
        }
        seen.push(id);

        let resp = ui.interact(id, Sense::TAP);
        if resp.hovered {
            ui.set_cursor(CursorIcon::Pointer);
        }
        let thumb = bg.as_ref().map(|b| thumb(ui, &b.source, None));
        let (image, problem) = match &thumb {
            Some(Some(Ok(t))) => (Some(t.image.clone()), None),
            Some(Some(Err(p))) => (None, Some(*p)),
            _ => (None, None),
        };
        let loading = matches!(thumb, Some(None));
        let mut about = Semantics::new(Role::Button, &*name).toggled(state.selected);
        match problem {
            Some(p) => about = about.value(words.about(p, &name)),
            None if loading => about = about.value(&*ui.tr("loading")),
            None => {}
        }
        ui.describe(id, about);

        let (own, danger) = (matches!(item, Item::Own(_)), t.danger);
        let clicked = resp.clicked || state.act;
        let mut act = match (&bg, problem) {
            _ if !clicked => Act::Nothing,
            (None, _) => Act::Browse,
            (_, Some(p)) => Act::Explain(p),
            (Some(b), _) => Act::Choose(b.clone()),
        };
        if own && state.remove {
            act = Act::Remove;
        }

        let m = PressMotion::new(ui, &resp);
        let h = ui.animate_bool(id.with("lift"), resp.hovered || state.focus, Spring::new(0.34, 0.86));
        let arrive = ui.animate_from(id.with("in"), -0.09 * state.order.min(16) as f32, 1.0, Spring::new(0.46, 0.86));
        let ready = ui.animate_bool(id.with("ready"), image.is_some(), Spring::SMOOTH).clamp(0.0, 1.0);
        if let Item::Scene(s) = item {
            // The scene comes to life under the pointer and slows down when it leaves, or
            // when it has been there for so long that nobody is looking any more.
            let dt = ui.dt();
            let (now, pace) = ui.with_state(id.with("clock"), |(now, held): &mut (f32, f32)| {
                *held = if h > 0.02 { *held + dt } else { 0.0 };
                let pace = h.clamp(0.0, 1.0) * (1.0 - smooth(6.0, 8.0, *held));
                *now += dt * 3.0 * pace;
                (*now, pace)
            });
            if pace > 0.02 && image.is_some() && !ui.reduced_motion() {
                move_scene(ui, *s, STILL + now);
                ui.request_repaint();
            }
        }
        if loading {
            // About thirty times a second is enough for a soft shimmer.
            ui.request_repaint_after(0.03);
        }
        let shimmer = if loading { 0.5 + 0.5 * (ui.time() as f32 * 4.0 - at.x * 0.012).sin() } else { 0.0 };
        let (add, hovering) = (matches!(item, Item::Add), ui.files_hovering());
        let over = ui.animate_bool(id.with("over"), add && hovering, Spring::SNAPPY).clamp(0.0, 1.0);
        let on = ui.animate_bool(id.with("on"), state.selected, Spring::SMOOTH).clamp(0.0, 1.0);
        // Leaves without a bounce.
        let badge = ui.animate_bool(id.with("badge"), state.selected, if state.selected { Spring::BOUNCY } else { Spring::TIGHT });

        let style = Style::stack().size(at.w, at.h + name_height).absolute(Some(at.x), Some(at.y), None, None);
        let focus = state.focus.then_some(t.focus);
        let (font, color) = (t.caption.clone().size(12.0 * k).weight(if state.selected { 600 } else { 450 }), t.text_secondary.lerp(t.text, on.max(h.clamp(0.0, 1.0))));
        let node = Node::new(id, style)
            .scale(m.scale * lerp(0.86, 1.0, arrive.clamp(0.0, 1.1)))
            .opacity(arrive.clamp(0.0, 1.0))
            .glide(Spring::SNAPPY)
            .paint(move |p, r| {
                let r = rect(r.x, r.y, r.w, r.h - name_height);
                if add {
                    let line = t.text_tertiary.lerp(t.text_secondary, m.hover).lerp(t.focus, over);
                    p.rect(r, radius, t.fill.fade(0.5 + 0.5 * m.hover).lerp(t.accent.with_alpha(0.25), over));
                    dashes(p, r.expand(-0.75 * k), radius, 1.5, k, line);
                    let c = r.center();
                    p.with_scale(c, 1.0 + 0.12 * h, |p| p.icon(icons::PLUS, Rect::from_center_size(c, Vec2::splat(24.0 * k)), t.text_secondary.lerp(t.text, m.hover)));
                } else {
                    p.shadow(r, radius, Shadow::new(Color::black(0.10 + 0.16 * h.clamp(0.0, 1.0)), 9.0 + 7.0 * h, 2.0 + 3.0 * h));
                    p.with_clip(r, radius, |p| {
                        p.rect(r, 0.0, t.fill.fade(0.7 + 0.6 * shimmer));
                        if let Some(i) = &image {
                            // The picture comes a little closer while its frame stays.
                            let size = i.size() * (r.w / i.size().x).max(r.h / i.size().y);
                            let place = Rect::from_center_size(r.center(), size * (1.0 + 0.07 * h));
                            p.with_opacity(ready, |p| p.image(i, place, 0.0, Fit::Stretch));
                        }
                        if problem.is_some() {
                            p.icon(icons::WARNING, r.centered_square(24.0 * k), t.text_tertiary);
                        }
                    });
                    let edge = Fill::vertical(Color::white(0.30 + 0.25 * h.clamp(0.0, 1.0)), Color::white(0.08));
                    p.stroke(r, radius, 1.0, edge);
                    if badge > 0.01 {
                        // The ring alone could be mistaken for the one of the keyboard.
                        let c = vec2(r.right() - 15.0 * k, r.bottom() - 15.0 * k);
                        let disc = Rect::from_center_size(c, Vec2::splat(18.0 * k));
                        p.with_opacity(badge.min(1.0), |p| {
                            p.with_scale(c, lerp(0.4, 1.0, badge), |p| {
                                p.shadow(disc, Radii::PILL, Shadow::new(Color::black(0.35), 5.0, 1.0));
                                p.circle(c, 9.0 * k, t.accent);
                                p.stroke(disc, Radii::PILL, 1.0, Color::white(0.55));
                                p.icon(icons::CHECK, Rect::from_center_size(c, Vec2::splat(12.0 * k)), t.on_accent);
                            });
                        });
                    }
                }
                if let Some(c) = focus {
                    focus_ring(p, r, radius, c);
                }
                let l = p.layout_text(&TextSpec::new(name, font).ellipsis(), Some(r.w));
                p.text(&l, vec2(r.center().x - l.size.x * 0.5, r.bottom() + 5.0 * k), color);
            });
        ui.add(node, |ui| {
            if !own {
                return;
            }
            let x = id.with("remove");
            let r = ui.interact(x, Sense::TAP);
            if r.clicked {
                act = Act::Remove;
            }
            let v = ui.animate_bool(x.with("shown"), resp.hovered || state.focus, Spring::SNAPPY).clamp(0.0, 1.0);
            if v < 0.01 {
                return;
            }
            ui.describe(x, Semantics::new(Role::Button, words.remove));
            let back = Color::black(0.52).lerp(danger, ui.animate_bool(x.with("hover"), r.hovered, Spring::SMOOTH).clamp(0.0, 1.0));
            let style = Style::row().size(26.0 * k, 26.0 * k).absolute(None, Some(2.0 * k), Some(2.0 * k), None);
            ui.leaf(Node::new(x, style).opacity(v).scale(lerp(0.6, 1.0, v)).paint(move |p, r| {
                p.circle(r.center(), 10.0 * k, back);
                p.stroke(r.centered_square(20.0 * k), Radii::PILL, 1.0, Color::white(0.22));
                p.icon(icons::CLOSE, r.centered_square(12.0 * k), Color::WHITE);
            }));
        });
        (id, act)
    }
}

impl Ui {
    /// A panel for choosing and tuning the wallpaper, with the built-in scenes.
    pub fn wallpaper_picker(&mut self, bg: &mut Background) -> Response {
        WallpaperPicker::new().show(self, bg)
    }
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_round_trip() {
        let mine = [0x102030, 0xFFFFFF, 0x00FF00, 0xABCDEF].map(Color::hex);
        let walls = [
            Background::scene(Scene::Silk),
            Background::scene_with_colors(Scene::Orbs, mine).speed(0.0).dim(0.25).parallax(12.5),
            Background::color(Color::hex(0x123456)),
            Background::file("C:\\图片\\100% ;=日落\n.jpg").blur(3.5).saturation(1.7).vignette(0.3).zoom(1.25).drift(true),
            Background::file("a.png").fit(Fit::Tile).focus(0.1, 1.0),
            Background::file("a.mp4").part(1.5, 7.25).repeat(Repeat::Times(3)).max_fps(24.0).playing(false).pause_unfocused(true),
            Background::file("a.gif").part(2.0, f32::INFINITY).brightness(-0.2).contrast(1.4).hue(200.5).flip(true, false),
            Background::file("b.png").tint(Color::hex(0x336699).with_alpha(0.2)).behind(Color::hex(0x112233)).flip(true, true),
        ];
        for w in walls {
            let text = w.to_text().unwrap();
            assert!(!text.contains('\n'), "{text}");
            assert_eq!(Background::from_text(&text), Some(w), "{text}");
        }
        let px = Image::from_rgba(1, 1, vec![0; 4]).unwrap();
        assert_eq!(Background::image(px).to_text(), None);
    }

    #[test]
    fn strange_text_does_no_harm() {
        for s in ["", ";", ":", "file:", "scene:Nothing", "color:red", "video:a.mp4", "Aurora"] {
            assert_eq!(Background::from_text(s), None, "{s}");
        }
        let plain = Background::scene(Scene::Aurora);
        for s in ["dim=NaN", "zoom=inf", "blur=", "focus=0.5", "fit=round", "colors=#fff,#000", "later=1", "==", ";;", "part=x", "repeat=-1", "tint=blue", "behind=", "flip="] {
            assert_eq!(Background::from_text(&format!("scene:aurora;{s}")), Some(plain.clone()), "{s}");
        }
        let b = Background::from_text("file:%zz%4;dim=7;zoom=-3").unwrap();
        assert_eq!((b.path(), b.dim, b.zoom), (Some(Path::new("%zz%4")), 1.0, 0.1));
    }

    fn picture(w: u32, h: u32, f: impl Fn(u32, u32) -> [u8; 3]) -> Image {
        let px = (0..h).flat_map(|y| (0..w).map(move |x| (x, y))).flat_map(|(x, y)| {
            let [r, g, b] = f(x, y);
            [r, g, b, 255]
        });
        Image::from_rgba(w, h, px.collect()).unwrap()
    }

    #[test]
    fn thumbnails_cover_their_tile() {
        for (w, h) in [(4000, 3000), (10_000, 20), (20, 5000), (300, 200), (1, 1)] {
            let s = picture(w, h, |_, _| [9, 9, 9]).covering(288, 180);
            assert!(s.width() <= 1152 && s.height() <= 1152 || s.width() == w, "{w}x{h}: {:?}", s.size());
            assert!(s.width() >= 1 && s.height() >= 1);
        }
        let s = picture(4000, 3000, |_, _| [9, 9, 9]).covering(288, 180);
        assert_eq!((s.width(), s.height()), (288, 216));
    }

    #[test]
    fn main_colors_differ() {
        let c = main_colors(&picture(90, 30, |x, _| [[220, 40, 40], [40, 200, 60], [30, 60, 220]][x as usize / 30]));
        assert_eq!(c.len(), 3);
        assert!(main_colors(&Image::from_rgba(1, 1, vec![0, 0, 0, 0]).unwrap()).is_empty());
    }

    #[test]
    fn developing_keeps_the_average() {
        let img = picture(64, 40, |x, _| if x < 32 { [200, 100, 50] } else { [20, 60, 90] });
        for sigma in [0.0, 0.7, 2.0, 9.0, 60.0] {
            let out = develop(&img, sigma, Tone::PLAIN);
            let mean = |i: &Image| i.pixels().chunks(4).map(|p| p[0] as f32).sum::<f32>() / (i.pixels().len() / 4) as f32;
            assert!((mean(&out) - mean(&img)).abs() < 4.0, "{sigma}");
        }
        let grey = develop(&img, 0.0, Tone { saturation: 0.0, ..Tone::PLAIN });
        assert!(grey.pixels().chunks(4).all(|p| p[0] == p[1] && p[1] == p[2]));
        develop(&picture(1, 1, |_, _| [1, 2, 3]), 60.0, Tone { saturation: 2.0, ..Tone::PLAIN });
    }

    #[test]
    fn every_scene_has_a_picture() {
        for s in Scene::ALL {
            let img = paint_scene(s, &s.default_colors(), 48, 30, STILL);
            let (lo, hi) = img.pixels().chunks(4).map(|p| p[0].max(p[1]).max(p[2])).fold((255, 0), |a, v| (a.0.min(v), a.1.max(v)));
            assert!(hi - lo > 60, "{s:?} is flat");
        }
    }

    #[test]
    fn plan_finds_what_it_lays_out() {
        let plan = Plan::new(700.0, [5, 10_000, 3], 1.0);
        assert_eq!(plan.count(), 10_008);
        for i in [0, 4, 5, 6, 777, 10_004, 10_005, 10_007] {
            let r = plan.rect(i);
            assert!(plan.between(r.y, r.bottom()).contains(&i), "{i}");
            assert!(r.right() <= 700.5 && r.bottom() <= plan.height + 1.0, "{i}");
        }
        // Only what can be seen is laid out.
        assert!(plan.between(5000.0, 5800.0).len() < 60);
        assert_eq!(plan.step(0, true), 5);
        assert_eq!(plan.step(5, false), 0);
        assert_eq!(plan.step(0, false), 0);
        assert_eq!(plan.step(10_007, true), 10_007);
        // Widths that make no sense, and nothing at all.
        Plan::new(0.0, [1, 1, 1], 1.0);
        assert_eq!(Plan::new(300.0, [0, 0, 0], 1.0).height, 0.0);
        // In a larger theme it is the same plan, only larger.
        let large = Plan::new(1400.0, [5, 10_000, 3], 2.0);
        let (a, b) = (plan.rect(4), large.rect(4));
        assert!(large.cols == plan.cols && (b.x - a.x * 2.0).abs() < 0.1 && b.y == a.y * 2.0, "{a:?} {b:?}");
    }

    #[test]
    fn the_preview_lies_as_the_shader_puts_it() {
        let (area, pic) = (vec2(400.0, 200.0), vec2(1000.0, 1000.0));
        let b = Background::color(Color::BLACK).focus(0.0, 1.0);
        assert_eq!(placed(&b, pic, area, 1.0, 0.5), rect(0.0, -200.0, 400.0, 400.0));
        assert_eq!(placed(&b.clone().fit(Fit::Contain), pic, area, 1.0, 0.5), rect(0.0, 0.0, 200.0, 200.0));
        assert_eq!(placed(&b.clone().fit(Fit::Stretch), pic, area, 1.0, 0.5), rect(0.0, 0.0, 400.0, 200.0));
        assert_eq!(placed(&b.fit(Fit::Tile), pic, area, 1.0, 0.5), rect(0.0, 0.0, 500.0, 500.0));
    }

    #[test]
    fn previews_in_odd_windows_stay_small() {
        assert_eq!(detail_height(vec2(400.0, 250.0)), 300);
        assert_eq!(detail_height(vec2(0.0, 14.0)), 2000);
        assert_eq!(detail_height(vec2(0.0, 0.0)), 1);
        assert_eq!(detail_height(vec2(1.0, 1.0e9)), 2000);
    }
}
