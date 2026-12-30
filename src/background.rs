//! Wallpapers: pictures, animated pictures, videos, colours and animated scenes behind the glass.

use crate::anim::Easing;
use crate::color::{Color, linear_to_srgb, srgb_to_linear};
use crate::film::{Film, Pace, Plan, Stack, Wake};
pub use crate::film::{FrameSource, Playback, Repeat};
use crate::geom::{Rect, Vec2, vec2};
use crate::image_data::{Fit, Image, ImageError};
use bytemuck::{Pod, Zeroable};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, TryRecvError, channel};

/// Built-in scenes. They are computed on the graphics card and move slowly.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Scene {
    /// Soft patches of colour flowing into each other.
    Mesh,
    /// Northern lights over a dark sky.
    Aurora,
    /// Folds of silk.
    Silk,
    /// Glossy spheres floating in the dark.
    Orbs,
    /// Layered hills under a low sun.
    Hills,
}

impl Scene {
    pub const ALL: [Scene; 5] = [Scene::Mesh, Scene::Aurora, Scene::Silk, Scene::Orbs, Scene::Hills];

    pub fn name(self) -> &'static str {
        match self {
            Scene::Mesh => "Mesh",
            Scene::Aurora => "Aurora",
            Scene::Silk => "Silk",
            Scene::Orbs => "Orbs",
            Scene::Hills => "Hills",
        }
    }
    /// The colours used unless you pass your own.
    pub fn default_colors(self) -> [Color; 4] {
        let c = |v: [u32; 4]| v.map(Color::hex);
        match self {
            Scene::Mesh => c([0xFF5E7E, 0x5B5BFF, 0x16C5D8, 0xFFB04A]),
            Scene::Aurora => c([0x0B1230, 0x25E6A4, 0x3C8CFF, 0xB04CFF]),
            Scene::Silk => c([0x1B1464, 0x6A3DE8, 0xFF7AB8, 0xFFE3C2]),
            Scene::Orbs => c([0x101423, 0xFF6A3D, 0x4F7BFF, 0x19D3B0]),
            Scene::Hills => c([0x4B6CB7, 0xF6B79A, 0xFFD27A, 0x1B2A4A]),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Source {
    Color(Color),
    Image(Image),
    File(PathBuf),
    Bytes(Arc<[u8]>),
    Scene(Scene, [Color; 4]),
    Frames(Maker),
    Shader(Arc<str>, [Color; 4]),
}

impl Source {
    /// Whether it can be started again behind the back of the app. Its own pictures cannot: that
    /// could be a camera.
    pub fn can_be_read_again(&self) -> bool {
        !matches!(self, Source::Frames(m) if m.pictures.is_none())
    }
}

type Make = dyn Fn() -> Box<dyn FrameSource> + Send + Sync;

/// Makes the pictures of [`Background::frames_from`]. Only a copy of the same one is equal,
/// unless it is known which pictures come.
#[derive(Clone)]
pub(crate) struct Maker {
    make: Arc<Make>,
    /// All of them, and the seconds for each: those of [`Background::frames`].
    pictures: Option<(Arc<[Image]>, f32)>,
}

impl Maker {
    pub fn make(&self) -> Box<dyn FrameSource> {
        (self.make)()
    }
    /// The first picture, if it is known.
    pub fn first(&self) -> Option<&Image> {
        self.pictures.as_ref()?.0.first()
    }
    /// A number that stands for it.
    pub fn key(&self) -> u64 {
        use std::hash::{DefaultHasher, Hash, Hasher};
        let Some((all, secs)) = &self.pictures else { return Arc::as_ptr(&self.make).cast::<()>() as u64 };
        let mut h = DefaultHasher::new();
        secs.to_bits().hash(&mut h);
        all.iter().for_each(|p| p.id().hash(&mut h));
        h.finish()
    }
}
impl PartialEq for Maker {
    fn eq(&self, o: &Self) -> bool {
        match (&self.pictures, &o.pictures) {
            (Some(a), Some(b)) => a == b,
            _ => Arc::as_ptr(&self.make).cast::<()>() == Arc::as_ptr(&o.make).cast::<()>(),
        }
    }
}
impl std::fmt::Debug for Maker {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Maker")
    }
}

/// How one wallpaper gives way to the next.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Transition {
    /// A wave spreads from the pointer, or from the given point.
    #[default]
    Ripple,
    RippleFrom(Vec2),
    Fade,
    None,
}

/// What is drawn behind the interface.
///
/// ```no_run
/// # use synex_ui::prelude::*;
/// Background::file("wallpaper.jpg").blur(4.0).dim(0.1).parallax(12.0);
/// // Animated pictures and videos are files like any other.
/// Background::file("rain.gif").speed(0.8);
/// Background::file("city.mp4").part(2.0, 9.5).brightness(-0.1).max_fps(30.0);
/// ```
#[derive(Clone, Debug, PartialEq)]
pub struct Background {
    pub(crate) source: Source,
    pub(crate) fit: Fit,
    pub(crate) focus: Vec2,
    pub(crate) blur: f32,
    pub(crate) dim: f32,
    pub(crate) saturation: f32,
    pub(crate) vignette: f32,
    pub(crate) zoom: f32,
    pub(crate) parallax: f32,
    pub(crate) speed: f32,
    pub(crate) drift: bool,
    pub(crate) brightness: f32,
    pub(crate) contrast: f32,
    pub(crate) hue: f32,
    pub(crate) tint: Color,
    pub(crate) behind: Option<Color>,
    /// Left and right, top and bottom.
    pub(crate) flip: (bool, bool),
    pub(crate) playing: bool,
    pub(crate) repeat: Repeat,
    pub(crate) part: (f32, f32),
    pub(crate) max_fps: f32,
    pub(crate) rests: bool,
}

impl Default for Background {
    fn default() -> Self {
        Background::scene(Scene::Mesh)
    }
}

impl Background {
    fn new(source: Source) -> Self {
        Background {
            source,
            fit: Fit::Cover,
            focus: vec2(0.5, 0.5),
            blur: 0.0,
            dim: 0.0,
            saturation: 1.0,
            vignette: 0.0,
            zoom: 1.0,
            parallax: 0.0,
            speed: 1.0,
            drift: false,
            brightness: 0.0,
            contrast: 1.0,
            hue: 0.0,
            tint: Color::TRANSPARENT,
            behind: None,
            flip: (false, false),
            playing: true,
            repeat: Repeat::Forever,
            part: (0.0, f32::INFINITY),
            max_fps: 0.0,
            rests: false,
        }
    }
    /// A picture or a video. It is decoded on another thread and appears when ready. While it
    /// is the wallpaper, setting it again with another look does not read it again.
    ///
    /// - Pictures: PNG, JPEG, WebP, BMP, GIF.
    /// - Animated pictures: GIF, WebP and PNG with more than one picture move by themselves.
    /// - Videos: on Windows whatever the system can decode: MP4 and MOV with H.264 always,
    ///   and usually also WebM, MKV, AVI and WMV. They run without sound. On other systems
    ///   use [`Background::frames_from`] with a decoder of your choice.
    pub fn file(path: impl Into<PathBuf>) -> Self {
        Background::new(Source::File(path.into()))
    }
    /// The same from memory, such as `include_bytes!("wall.jpg").as_slice()`.
    pub fn bytes(data: impl Into<Arc<[u8]>>) -> Self {
        Background::new(Source::Bytes(data.into()))
    }
    pub fn image(image: Image) -> Self {
        Background::new(Source::Image(image))
    }
    pub fn color(c: Color) -> Self {
        Background::new(Source::Color(c))
    }
    pub fn scene(s: Scene) -> Self {
        Background::new(Source::Scene(s, s.default_colors()))
    }
    pub fn scene_with_colors(s: Scene, colors: [Color; 4]) -> Self {
        Background::new(Source::Scene(s, colors))
    }
    /// Pictures one after another, so many in a second. For a slide show use less than one:
    /// `0.2` shows each for five seconds. Those of another size are stretched to the first. The
    /// same pictures again are the same wallpaper, so this can be set in every frame.
    pub fn frames(pictures: impl Into<Vec<Image>>, fps: f32) -> Self {
        let pictures: Arc<[Image]> = pictures.into().into();
        let secs = 1.0 / if fps.is_nan() { 1.0 } else { fps.clamp(0.001, 1000.0) };
        let known = Some((pictures.clone(), secs));
        let make = move || Box::new(Stack { pictures: pictures.clone(), secs, next: 0 }) as Box<dyn FrameSource>;
        Background::new(Source::Frames(Maker { make: Arc::new(make), pictures: known }))
    }
    /// Pictures your program makes while they are shown, see [`FrameSource`]. `make` runs once
    /// each time the wallpaper is shown. Two calls of this function are two different
    /// wallpapers, so keep the result and clone it instead of making it in every frame.
    pub fn frames_from<S: FrameSource + 'static>(make: impl Fn() -> S + Send + Sync + 'static) -> Self {
        Background::new(Source::Frames(Maker { make: Arc::new(move || Box::new(make())), pictures: None }))
    }
    /// A scene of your own, computed on the graphics card. `code` is WGSL with a function
    /// `fn wallpaper(uv: vec2f, time: f32) -> vec3f`:
    ///
    /// ```no_run
    /// # use synex_ui::prelude::*;
    /// let wall = Background::shader(
    ///     "fn wallpaper(uv: vec2f, time: f32) -> vec3f {
    ///         let wave = noise(uv * vec2f(aspect(), 1.0) * 4.0 + time * 0.2);
    ///         return mix(color(0), color(1), smoothstep(0.3, 0.7, wave));
    ///     }",
    ///     [Color::hex(0x101430), Color::hex(0x5B5BFF), Color::WHITE, Color::WHITE],
    /// );
    /// ```
    ///
    /// `uv` goes from (0, 0) at the top left to (1, 1). It returns the colour as it is written
    /// in a picture, so `vec3f(0.5)` is a medium grey. There are also `color(i)` with the four
    /// colours, `aspect()`, `pointer()` in the same coordinates as `uv` (outside of them if there
    /// is none), `noise(p)`, `fbm(p)`, `hash(p)` and `rotate(p, angle)`.
    ///
    /// A mistake in it leaves the first colour, and
    /// [`Ui::background_error`](crate::ui::Ui::background_error) says in which line it is.
    pub fn shader(code: impl Into<Arc<str>>, colors: [Color; 4]) -> Self {
        Background::new(Source::Shader(code.into(), colors))
    }

    pub fn fit(mut self, f: Fit) -> Self {
        self.fit = f;
        self
    }
    /// The part of the picture to keep when cropping: (0,0) top-left to (1,1) bottom-right.
    pub fn focus(mut self, x: f32, y: f32) -> Self {
        self.focus = vec2(x.clamp(0.0, 1.0), y.clamp(0.0, 1.0));
        self
    }
    /// Blur radius in logical pixels.
    pub fn blur(mut self, v: f32) -> Self {
        self.blur = v.max(0.0);
        self
    }
    /// Darken, 0..=1.
    pub fn dim(mut self, v: f32) -> Self {
        self.dim = v.clamp(0.0, 1.0);
        self
    }
    pub fn saturation(mut self, v: f32) -> Self {
        self.saturation = v.max(0.0);
        self
    }
    /// Darken towards the corners, 0..=1.
    pub fn vignette(mut self, v: f32) -> Self {
        self.vignette = v.clamp(0.0, 1.0);
        self
    }
    pub fn zoom(mut self, v: f32) -> Self {
        self.zoom = v.clamp(0.1, 10.0);
        self
    }
    /// How many pixels the wallpaper moves against the pointer, for depth.
    pub fn parallax(mut self, px: f32) -> Self {
        self.parallax = px.clamp(0.0, 200.0);
        self
    }
    /// Speed of whatever moves, 1 is normal; 0 freezes it and lets the window go idle.
    pub fn speed(mut self, v: f32) -> Self {
        self.speed = v.max(0.0);
        self
    }
    /// Slowly zoom a picture in and out. Keeps the window redrawing.
    pub fn drift(mut self, on: bool) -> Self {
        self.drift = on;
        self
    }
    /// Lighter or darker, -1..=1. Unlike [`dim`](Self::dim) it can also make it brighter.
    pub fn brightness(mut self, v: f32) -> Self {
        self.brightness = v.clamp(-1.0, 1.0);
        self
    }
    /// 1 leaves it as it is, 0 is plain grey.
    pub fn contrast(mut self, v: f32) -> Self {
        self.contrast = v.clamp(0.0, 4.0);
        self
    }
    /// Turn all colours by so many degrees.
    pub fn hue(mut self, degrees: f32) -> Self {
        self.hue = if degrees.is_finite() { degrees.rem_euclid(360.0) } else { 0.0 };
        self
    }
    /// A colour laid over it; its alpha is the strength.
    pub fn tint(mut self, c: Color) -> Self {
        self.tint = c;
        self
    }
    /// What shows behind transparent parts of a picture and in the bars of [`Fit::Contain`].
    /// Without it the bars show a blurred copy of the picture.
    pub fn behind(mut self, c: Color) -> Self {
        self.behind = Some(c);
        self
    }
    /// Mirror it: left and right, top and bottom.
    pub fn flip(mut self, horizontal: bool, vertical: bool) -> Self {
        self.flip = (horizontal, vertical);
        self
    }
    /// Whether animated pictures, videos and scenes move. While they stand still the window
    /// can go idle, and they go on where they were.
    pub fn playing(mut self, on: bool) -> Self {
        self.playing = on;
        self
    }
    /// How often an animated picture or a video runs; normally for ever.
    pub fn repeat(mut self, r: Repeat) -> Self {
        self.repeat = r;
        self
    }
    /// Show only a part of an animated picture or a video, in seconds from its beginning. Use
    /// `f32::INFINITY` as `to` for the rest of it, which is also what comes if `to` is not after
    /// `from`.
    pub fn part(mut self, from: f32, to: f32) -> Self {
        let from = if from.is_finite() { from.max(0.0) } else { 0.0 };
        self.part = (from, if to > from + 0.01 { to } else { f32::INFINITY });
        self
    }
    /// Leave out pictures of an animated picture or a video, so that there are at most so many
    /// in a second. That saves power. 0 shows them all.
    pub fn max_fps(mut self, v: f32) -> Self {
        self.max_fps = if v.is_finite() { v.max(0.0) } else { 0.0 };
        self
    }
    /// Stand still while the window is not the one in use. Behind a minimised or hidden window
    /// everything stands still anyway.
    pub fn pause_unfocused(mut self, on: bool) -> Self {
        self.rests = on;
        self
    }
    fn changed(&self) -> bool {
        self.brightness != 0.0 || self.contrast != 1.0 || self.hue != 0.0 || self.tint.a > 0.0
    }
    fn plan(&self) -> Plan {
        Plan { from: self.part.0 as f64, to: self.part.1 as f64, repeat: self.repeat }
    }
    /// How much it is darkened, see [`dim`](Self::dim).
    pub fn dimming(&self) -> f32 {
        self.dim
    }
    /// The file this wallpaper comes from, if it is one.
    pub fn path(&self) -> Option<&std::path::Path> {
        match &self.source {
            Source::File(p) => Some(p),
            _ => None,
        }
    }
}

const GRID_W: usize = 24;
const GRID_H: usize = 14;

/// What the UI needs to know about a wallpaper: how bright it is and where, and
/// which colour stands out.
#[derive(Clone, Debug)]
pub(crate) struct Analysis {
    /// Relative luminance per cell, row by row.
    grid: Vec<f32>,
    pub luminance: f32,
    pub accent: Option<Color>,
}

/// Average colours in a grid over the picture, in linear light.
#[derive(Clone, Debug)]
pub(crate) struct Cells(Vec<[f32; 3]>);

impl Cells {
    /// `at` tells the colour of a pixel in linear light.
    pub fn sample(w: usize, h: usize, at: impl Fn(usize, usize) -> [f32; 3]) -> Cells {
        let mut cells = Vec::with_capacity(GRID_W * GRID_H);
        for gy in 0..GRID_H {
            for gx in 0..GRID_W {
                // 6 x 6 samples per cell are plenty for an average.
                let mut sum = [0.0f32; 3];
                for sy in 0..6 {
                    for sx in 0..6 {
                        let c = at((gx * 6 + sx) * w / (GRID_W * 6), (gy * 6 + sy) * h / (GRID_H * 6));
                        sum.iter_mut().zip(c).for_each(|(s, v)| *s += v);
                    }
                }
                cells.push(sum.map(|s| s / 36.0));
            }
        }
        Cells(cells)
    }
    /// Go a part of the way to other colours.
    pub fn towards(&mut self, to: &Cells, k: f32) {
        for (a, b) in self.0.iter_mut().zip(&to.0) {
            a.iter_mut().zip(b).for_each(|(a, b)| *a += (b - *a) * k);
        }
    }
}

impl Analysis {
    fn flat(c: Color) -> Self {
        let l = c.luminance();
        Analysis { grid: vec![l; GRID_W * GRID_H], luminance: l, accent: pick_accent(&[c]) }
    }

    fn of_scene(scene: Scene, colors: &[Color; 4]) -> Self {
        // Weights are how much of the picture each colour covers.
        let w = match scene {
            Scene::Mesh => [0.25, 0.25, 0.25, 0.25],
            Scene::Aurora => [0.8, 0.09, 0.07, 0.04],
            Scene::Silk => [0.42, 0.33, 0.2, 0.05],
            Scene::Orbs => [0.82, 0.05, 0.05, 0.05],
            Scene::Hills => [0.3, 0.25, 0.1, 0.35],
        };
        let l = colors.iter().zip(w).map(|(c, w)| c.luminance() * w).sum();
        Analysis { grid: vec![l; GRID_W * GRID_H], luminance: l, accent: pick_accent(colors) }
    }

    fn of_image(img: &Image) -> Self {
        let (w, px) = (img.width() as usize, img.pixels());
        Analysis::of_cells(&Cells::sample(w, img.height() as usize, |x, y| {
            let i = (y * w + x) * 4;
            [px[i], px[i + 1], px[i + 2]].map(|v| srgb_to_linear(v as f32 / 255.0))
        }))
    }

    fn of_cells(c: &Cells) -> Self {
        let grid: Vec<f32> = c.0.iter().map(|[r, g, b]| 0.2126 * r + 0.7152 * g + 0.0722 * b).collect();
        let cells: Vec<Color> = c.0.iter().map(|[r, g, b]| Color::rgb(linear_to_srgb(*r), linear_to_srgb(*g), linear_to_srgb(*b))).collect();
        let luminance = grid.iter().sum::<f32>() / grid.len() as f32;
        Analysis { grid, luminance, accent: pick_accent(&cells) }
    }

    /// Whether a theme made from it would look different.
    fn differs(&self, o: &Analysis) -> bool {
        let far = |a: f32, b: f32| (a - b).abs() > 0.02;
        let accent = match (self.accent, o.accent) {
            (Some(a), Some(b)) => far(a.r, b.r) || far(a.g, b.g) || far(a.b, b.b),
            (a, b) => a.is_some() != b.is_some(),
        };
        accent || far(self.luminance, o.luminance) || self.grid.iter().zip(&o.grid).any(|(a, b)| far(*a, *b))
    }

    /// Average luminance under a rectangle given in 0..1 window coordinates.
    pub fn under(&self, r: Rect) -> f32 {
        let x0 = ((r.x * GRID_W as f32).floor().max(0.0) as usize).min(GRID_W - 1);
        let y0 = ((r.y * GRID_H as f32).floor().max(0.0) as usize).min(GRID_H - 1);
        let x1 = ((r.right() * GRID_W as f32).ceil().max(0.0) as usize).clamp(x0 + 1, GRID_W);
        let y1 = ((r.bottom() * GRID_H as f32).ceil().max(0.0) as usize).clamp(y0 + 1, GRID_H);
        let (mut sum, mut n) = (0.0, 0);
        for y in y0..y1 {
            for x in x0..x1 {
                sum += self.grid[y * GRID_W + x];
                n += 1;
            }
        }
        sum / n as f32
    }
}

/// The most common lively hue, adjusted so that it works as a button colour.
/// Grey pictures have none.
fn pick_accent(colors: &[Color]) -> Option<Color> {
    let mut bins = [(0.0f32, vec2(0.0, 0.0), 0.0f32); 18];
    for c in colors {
        let (h, s, v) = c.to_hsv();
        let weight = s * s * v;
        if s < 0.18 || v < 0.15 {
            continue;
        }
        let b = &mut bins[(h / 20.0) as usize % 18];
        b.0 += weight;
        b.1 += Vec2::from_angle(h.to_radians()) * weight;
        b.2 += s * weight;
    }
    let best = bins.iter().max_by(|a, b| a.0.total_cmp(&b.0))?;
    if best.0 < 0.02 * colors.len() as f32 {
        return None;
    }
    let hue = best.1.angle().to_degrees();
    let sat = (best.2 / best.0).clamp(0.55, 0.85);
    // Yellow and green look far brighter than blue at the same value.
    let mut v = 1.0;
    while v > 0.4 && Color::from_hsv(hue, sat, v).luminance() > 0.40 {
        v -= 0.03;
    }
    Some(Color::from_hsv(hue, sat, v))
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Pod, Zeroable)]
pub(crate) struct GpuWall {
    kind: u32,
    fit: u32,
    blur: f32,
    dim: f32,
    colors: [[f32; 4]; 4],
    image: [f32; 2],
    focus: [f32; 2],
    saturation: f32,
    zoom: f32,
    vignette: f32,
    time: f32,
    tint: [f32; 4],
    behind: [f32; 4],
    brightness: f32,
    contrast: f32,
    hue: f32,
    flags: u32,
}

impl GpuWall {
    /// The number of the smallest copy of its picture that `picture` in `background.wgsl` reads
    /// in a window of this size. 0 is the picture itself, `top` the last one.
    pub fn smallest_copy(&self, size: [f32; 2], sf: f32, top: usize) -> usize {
        let [w, h] = self.image;
        let (x, y) = (size[0] / w, size[1] / h);
        let density = match self.fit {
            0 => 1.0 / (x.max(y) * self.zoom),
            1 => 1.0 / (x.min(y) * self.zoom),
            2 => w / size[0],
            _ => 1.0 / (sf * self.zoom),
        };
        let level = (density.max(0.0001) * (1.0 + self.blur * sf)).log2();
        if !level.is_finite() {
            return top;
        }
        // Between two copies both are read, and the card does not calculate exactly like this.
        let copy = (level + 0.01).ceil().max(0.0) as usize;
        let bars = if self.fit == 1 && self.flags & BEHIND == 0 { top.saturating_sub(3) } else { 0 };
        copy.max(bars).min(top)
    }
}

/// Bits of `flags`: the colours are changed, mirrored in two ways, something is behind it.
const CHANGED: u32 = 1;
const FLIP_X: u32 = 2;
const FLIP_Y: u32 = 4;
const BEHIND: u32 = 8;

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Pod, Zeroable)]
pub(crate) struct GpuScene {
    pub walls: [GpuWall; 2],
    offset: [f32; 2],
    origin: [f32; 2],
    progress: f32,
    transition: u32,
    _pad: [f32; 2],
}

impl GpuScene {
    /// Without the clocks of wallpapers that do not look at them: equal means the same picture.
    pub fn look(mut self) -> Self {
        for w in self.walls.iter_mut().filter(|w| w.kind < 2) {
            w.time = 0.0;
        }
        self
    }
}

/// The decoded picture of a wallpaper, whether it came from a file, from bytes or ready-made.
pub(crate) struct Picture {
    /// All of it, until the graphics card has it. A second copy in memory would be the
    /// largest thing there.
    full: Option<Image>,
    /// Large enough for the previews in the wallpaper picker.
    small: Image,
    /// Of the full picture.
    id: u64,
    size: Vec2,
    moves: Moves,
}

/// Pictures that change.
enum Moves {
    No,
    Film(Film),
    /// Made on the graphics card.
    Shader(Drawn),
}

/// A wallpaper of [`Background::shader`] in this frame.
#[derive(Clone, Debug)]
pub(crate) struct Drawn {
    pub code: Arc<str>,
    pub colors: [Color; 4],
    pub time: f32,
}

/// Where the graphics card gets a picture from.
pub(crate) enum Content<'a> {
    Still(&'a Image),
    Film(&'a Film),
    Shader(&'a Drawn),
}

/// What the small copy covers.
pub(crate) const PREVIEW: (u32, u32) = (560, 350);

impl Picture {
    fn new(full: Image) -> Self {
        // Takes some milliseconds, so not on the thread of the window.
        Picture { small: full.covering(PREVIEW.0, PREVIEW.1), id: full.id(), size: full.size(), full: Some(full), moves: Moves::No }
    }
    fn of_film(film: Film) -> Self {
        let small = film.small(PREVIEW.0, PREVIEW.1).unwrap_or_else(blank);
        Picture { full: None, small, id: Film::new_id(), size: film.format.shown, moves: Moves::Film(film) }
    }
    /// The film cannot go on. What is known of it stays as a picture that stands still.
    fn stop(&mut self) {
        (self.moves, self.id) = (Moves::No, Film::new_id());
    }
    /// `None` for a source that is no picture, or one that moves.
    fn load(s: &Source) -> Option<Result<Image, ImageError>> {
        match s {
            Source::File(p) => Some(Image::open(p)),
            Source::Bytes(b) => Some(Image::decode(b)),
            _ => None,
        }
    }
    pub fn id(&self) -> u64 {
        self.id
    }
    pub fn size(&self) -> Vec2 {
        self.size
    }
    pub fn small(&self) -> &Image {
        &self.small
    }
    /// Changes with what is to be seen.
    pub fn version(&self) -> u64 {
        match &self.moves {
            Moves::No => 0,
            Moves::Film(f) => f.number,
            Moves::Shader(s) => s.time.to_bits() as u64,
        }
    }
    pub fn content(&self) -> Content<'_> {
        match &self.moves {
            Moves::No => Content::Still(self.pixels()),
            // Better than the dark, for the moment until the thread has it again.
            Moves::Film(f) if f.is_lost() => Content::Still(&self.small),
            Moves::Film(f) => Content::Film(f),
            Moves::Shader(s) => Content::Shader(s),
        }
    }
    /// The best there is.
    pub fn pixels(&self) -> &Image {
        self.full.as_ref().unwrap_or(&self.small)
    }
}

fn blank() -> Image {
    Image::from_rgba(1, 1, vec![0, 0, 0, 255]).expect("the size matches")
}

struct Wall {
    bg: Background,
    picture: Option<Picture>,
    /// Of the source alone, and with the look of the wallpaper.
    seen: Analysis,
    analysis: Analysis,
    /// It does not work, or not any more, and the error message says why.
    broken: bool,
}

impl Wall {
    fn new(bg: Background, picture: Option<Picture>) -> Self {
        let picture = match &bg.source {
            Source::Image(i) => Some(Picture { small: i.clone(), id: i.id(), size: i.size(), full: Some(i.clone()), moves: Moves::No }),
            Source::Shader(code, colors) => {
                let drawn = Drawn { code: code.clone(), colors: *colors, time: 0.0 };
                Some(Picture { full: None, small: blank(), id: Film::new_id(), size: Vec2::ONE, moves: Moves::Shader(drawn) })
            }
            _ => picture,
        };
        let seen = match (&bg.source, &picture) {
            (Source::Color(c), _) => Analysis::flat(*c),
            (Source::Scene(s, c), _) => Analysis::of_scene(*s, c),
            // Nobody knows what it draws. The colours are the best guess.
            (Source::Shader(_, c), _) => Analysis::of_scene(Scene::Mesh, c),
            (_, Some(Picture { moves: Moves::Film(f), .. })) => Analysis::of_cells(f.cells()),
            (_, Some(p)) => Analysis::of_image(p.pixels()),
            _ => Analysis::flat(Color::BLACK),
        };
        let mut wall = Wall { bg: bg.clone(), picture, analysis: seen.clone(), seen, broken: false };
        wall.change_look(bg);
        wall
    }
    /// The same source, but dimmed, blurred or placed in another way.
    fn change_look(&mut self, bg: Background) {
        self.bg = bg;
        if let Some(f) = self.film() {
            let plan = f.1.plan();
            f.0.set_plan(plan);
        }
        self.look_again();
    }
    /// The film and how it is shown.
    fn film(&mut self) -> Option<(&mut Film, &Background)> {
        match &mut self.picture {
            Some(Picture { moves: Moves::Film(f), .. }) => Some((f, &self.bg)),
            _ => None,
        }
    }
    /// What the look makes of the colours.
    fn look_again(&mut self) {
        let bg = &self.bg;
        let k = 1.0 - bg.dim;
        self.analysis = self.seen.clone();
        if bg.changed() {
            let over = bg.tint.luminance().powf(1.0 / 2.2);
            let change = |v: &mut f32| {
                let c = (v.max(0.0).powf(1.0 / 2.2) - 0.5) * bg.contrast + 0.5 + bg.brightness;
                *v = (c + (over - c) * bg.tint.a).clamp(0.0, 1.0).powf(2.2);
            };
            change(&mut self.analysis.luminance);
            self.analysis.grid.iter_mut().for_each(change);
        }
        if bg.flip.0 {
            self.analysis.grid.chunks_exact_mut(GRID_W).for_each(<[f32]>::reverse);
        }
        if bg.flip.1 {
            let rows: Vec<f32> = self.analysis.grid.chunks_exact(GRID_W).rev().flatten().copied().collect();
            self.analysis.grid = rows;
        }
        // Dimming happens on encoded values; squaring is close enough here.
        self.analysis.luminance *= k * k;
        self.analysis.grid.iter_mut().for_each(|v| *v *= k * k);
    }
    /// Whether it may move at the moment.
    fn runs(&self, focused: bool) -> bool {
        self.bg.playing && self.bg.speed > 0.0 && (focused || !self.bg.rests)
    }
    fn animated(&self) -> bool {
        match self.bg.source {
            Source::Scene(..) | Source::Shader(..) => !self.broken,
            _ => self.bg.drift && self.picture.is_some(),
        }
    }
    fn gpu(&self, time: f32) -> GpuWall {
        let b = &self.bg;
        let mut colors = [[0.0, 0.0, 0.0, 1.0]; 4];
        let (kind, image) = match &b.source {
            Source::Color(c) => {
                colors[0] = c.to_array();
                (0, Vec2::ONE)
            }
            Source::Scene(s, c) => {
                colors = c.map(Color::to_array);
                (2 + Scene::ALL.iter().position(|x| x == s).unwrap_or(0) as u32, Vec2::ONE)
            }
            source => {
                if let Source::Shader(_, c) = source {
                    colors[0] = c[0].to_array();
                }
                self.picture.as_ref().map_or((0, Vec2::ONE), |i| (1, i.size()))
            }
        };
        let mut zoom = b.zoom;
        if b.drift {
            zoom *= 1.06 + 0.06 * (time * 0.09).sin();
        }
        GpuWall {
            kind,
            fit: match b.fit {
                Fit::Cover => 0,
                Fit::Contain => 1,
                Fit::Stretch => 2,
                // What a shader draws is as large as the window already.
                Fit::Tile if matches!(b.source, Source::Shader(..)) => 2,
                Fit::Tile => 3,
            },
            blur: b.blur,
            dim: b.dim,
            colors,
            image: [image.x, image.y],
            focus: [b.focus.x, b.focus.y],
            saturation: b.saturation,
            zoom,
            vignette: b.vignette,
            time,
            tint: b.tint.to_array(),
            behind: b.behind.unwrap_or(Color::BLACK).to_array(),
            brightness: b.brightness,
            contrast: b.contrast,
            hue: b.hue.to_radians(),
            flags: [(b.changed(), CHANGED), (b.flip.0, FLIP_X), (b.flip.1, FLIP_Y), (b.behind.is_some(), BEHIND)]
                .into_iter()
                .filter(|f| f.0)
                .fold(0, |all, f| all | f.1),
        }
    }
}

/// A picture on its way from another thread, and what to do with it.
struct Loading {
    bg: Background,
    transition: Transition,
    origin: Vec2,
    result: Receiver<Result<Picture, ImageError>>,
}

/// Current and previous wallpaper, the transition between them, and loading.
pub(crate) struct BackgroundState {
    current: Wall,
    previous: Option<Wall>,
    /// How long the scenes of both have been moving. This only goes on while they may move.
    clocks: [f64; 2],
    elapsed: f32,
    transition: Transition,
    origin: Vec2,
    loading: Option<Loading>,
    /// Message for the last picture that failed to load.
    pub error: Option<String>,
    /// That picture, as long as it is still asked for in every frame.
    failed: Option<Source>,
    asked: bool,
    parallax: Vec2,
    /// The window is the one in use.
    pub focused: bool,
    /// Nobody has seen it for a while, see [`rest`](Self::rest).
    resting: bool,
    /// The graphics card is closed as well, see [`forget`](Self::forget).
    no_card: bool,
    /// Tests wait for the pictures of a film, so that they see the same every time.
    pub wait: bool,
}

const RIPPLE_SECS: f32 = 1.25;
const FADE_SECS: f32 = 0.7;

impl BackgroundState {
    pub fn new() -> Self {
        BackgroundState {
            current: Wall::new(Background::color(Color::hex(0x0C0E14)), None),
            previous: None,
            clocks: [0.0; 2],
            elapsed: 0.0,
            transition: Transition::None,
            origin: Vec2::ZERO,
            loading: None,
            error: None,
            failed: None,
            asked: false,
            parallax: Vec2::ZERO,
            focused: true,
            resting: false,
            no_card: false,
            wait: false,
        }
    }

    /// Of the wallpaper that covers most of the window: while a new one spreads, the
    /// old one counts until the new one has had time to get below the panels.
    pub fn analysis(&self) -> &Analysis {
        match &self.previous {
            Some(old) if self.elapsed < self.duration() * 0.3 => &old.analysis,
            _ => &self.current.analysis,
        }
    }
    pub fn background(&self) -> &Background {
        &self.current.bg
    }
    pub fn is_loading(&self) -> bool {
        self.loading.is_some()
    }

    /// Which film it is, while it runs and has taken over from the wallpaper before.
    pub fn running(&self) -> Option<u64> {
        if self.previous.is_some() {
            return None;
        }
        let p = self.current.picture.as_ref()?;
        matches!(&p.moves, Moves::Film(f) if f.playback().playing).then_some(p.id)
    }
    /// The picture on show.
    pub fn picture(&self) -> Option<&Picture> {
        self.current.picture.as_ref()
    }

    /// The graphics card has the pictures now. Those that can be loaded again leave the memory.
    pub fn uploaded(&mut self) {
        for w in self.previous.iter_mut().chain([&mut self.current]) {
            if let Some((f, _)) = w.film() {
                f.uploaded();
            } else if let (Source::File(_) | Source::Bytes(_), Some(p)) = (&w.bg.source, &mut w.picture) {
                p.full = None;
            }
        }
    }

    /// The graphics card cannot show a wallpaper, because of its shader for example.
    pub fn broken(&mut self, id: u64, why: String) {
        let current = self.previous.is_some() as usize;
        for (i, w) in self.previous.iter_mut().chain([&mut self.current]).enumerate() {
            let Some(p) = w.picture.as_mut().filter(|p| p.id == id) else { continue };
            log::warn!("the wallpaper cannot be shown: {why}");
            if let Moves::Film(_) = p.moves {
                p.stop();
            } else {
                w.picture = None;
            }
            w.broken = true;
            if i == current {
                self.error = Some(why);
            }
            return;
        }
    }

    /// Let films run, unless `still`. Returns when the next picture is due, in seconds, and
    /// whether the interface has to be built once more: what an app can ask for has changed, or
    /// the colours for the theme.
    pub fn play(&mut self, elapsed: f32, still: bool) -> (Option<f32>, bool) {
        let (mut next, mut again) = (None, false);
        let (wait, focused) = (self.wait, self.focused);
        if self.resting {
            return (None, false);
        }
        let current = self.previous.is_some() as usize;
        for (i, w) in self.previous.iter_mut().chain([&mut self.current]).enumerate() {
            let runs = w.runs(focused) && !still;
            let Some((f, bg)) = w.film() else { continue };
            let (looks, format) = (f.looks(), f.format);
            again |= f.advance(&Pace { elapsed, speed: if runs { bg.speed.min(100.0) } else { 0.0 }, max_fps: bg.max_fps, wait });
            next = [next, f.next_in()].into_iter().flatten().reduce(f32::min);
            let (new, size, error) = (f.looks() != looks, (f.format != format).then_some(f.format.shown), f.take_error());
            // Soon enough for the theme as well, which only follows at once what stays for long.
            let soon = f.next_in().is_some_and(|s| s < 0.9);
            if let (Some(s), Some(p)) = (size, &mut w.picture) {
                p.size = s;
            }
            if new && let Some((f, _)) = w.film() {
                let seen = Analysis::of_cells(f.cells());
                let differs = seen.differs(&w.seen);
                w.seen = seen;
                w.look_again();
                again |= differs && !soon;
            }
            if let Some(e) = error {
                log::warn!("the wallpaper stops: {e}");
                w.broken = true;
                if i == current {
                    self.error = Some(e);
                    again = true;
                }
            }
        }
        (next, again)
    }
    /// Go to a place in the film.
    pub fn seek(&mut self, to: f32) -> bool {
        let Some((f, _)) = self.current.film() else { return false };
        f.seek(to.max(0.0) as f64);
        // It tries again.
        if std::mem::take(&mut self.current.broken) {
            self.error = None;
        }
        true
    }
    pub fn playback(&self) -> Option<Playback> {
        match self.current.picture.as_ref()?.moves {
            Moves::Film(ref f) => Some(f.playback()),
            _ => None,
        }
    }

    /// Nobody has seen the window for a while: films end their thread and remember where they
    /// were. What the theme needs stays, and so does what only the app can make.
    pub fn rest(&mut self) {
        self.resting = true;
        // Nobody sees how one gives way to the other.
        self.previous = None;
        if let Some(p @ Picture { moves: Moves::Film(_), .. }) = &mut self.current.picture
            && let Moves::Film(f) = &mut p.moves
            && let Some(small) = f.rest()
        {
            p.small = small;
        }
    }
    /// Somebody looks again. The graphics card still has the pictures, otherwise it takes
    /// [`upload_again`](Self::upload_again).
    pub fn wake(&mut self) {
        if std::mem::take(&mut self.resting)
            && let Some(p) = &mut self.current.picture
            && let Moves::Film(f) = &mut p.moves
            && f.is_lost()
            && let Some(small) = f.again()
        {
            p.small = small;
        }
    }

    /// The graphics card has lost them. If a file is gone meanwhile, the small copy has to do.
    pub fn upload_again(&mut self) {
        (self.resting, self.no_card) = (false, false);
        for w in self.previous.iter_mut().chain([&mut self.current]) {
            let Some(p) = &mut w.picture else { continue };
            if let Moves::Film(f) = &mut p.moves {
                if let Some(small) = f.again() {
                    p.small = small;
                }
            } else if p.full.is_none()
                && let Some(Ok(i)) = Picture::load(&w.bg.source)
            {
                *p = Picture::new(i);
            }
        }
    }

    /// Switch wallpapers. `wake` is called from the loading thread when it is done. Returns
    /// whether that changes anything: some call it in every frame.
    pub fn set(&mut self, bg: Background, transition: Transition, pointer: Vec2, wake: impl Fn() + Send + Sync + 'static) -> bool {
        // The message about one that does not work stays until another wallpaper is set.
        let broken = self.current.broken;
        if bg == self.current.bg && self.loading.is_none() && (self.error.is_none() || broken) {
            return false;
        }
        if self.failed.as_ref() == Some(&bg.source) {
            self.asked = true;
            return false;
        }
        self.failed = None;
        if bg.source == self.current.bg.source {
            // Only the look changed, not the picture: nothing to load and no transition.
            self.loading = None;
            if !broken {
                self.error = None;
            }
            self.current.change_look(bg);
            if broken && self.current.film().is_some_and(|(f, _)| !f.has_failed()) {
                // Another part of a film is worth another try.
                (self.current.broken, self.error) = (false, None);
            }
            return true;
        }
        if let Some(l) = &mut self.loading
            && l.bg.source == bg.source
        {
            l.bg = bg;
            return false;
        }
        if !matches!(bg.source, Source::File(_) | Source::Bytes(_) | Source::Frames(_)) {
            self.loading = None;
            self.show(bg, None, transition, pointer);
            return true;
        }
        let (source, plan) = (bg.source.clone(), bg.plan());
        let (tx, result) = channel();
        let wake: Wake = Arc::new(wake);
        self.loading = Some(Loading { bg, transition, origin: pointer, result });
        std::thread::spawn(move || {
            // The receiver is gone if another wallpaper was chosen meanwhile.
            let send = |p| tx.send(p).is_ok_and(|_| {
                wake();
                true
            });
            // A broken file or a mistake of the app must not leave the window waiting.
            let film = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| crate::film::open(&source, plan, wake.clone())));
            match film {
                Ok(Some(Ok((film, reel)))) => {
                    if send(Ok(Picture::of_film(film))) {
                        reel.run();
                    }
                }
                Ok(Some(Err(e))) => _ = send(Err(e)),
                Ok(None) => _ = Picture::load(&source).map(|r| send(r.map(Picture::new))),
                Err(_) => _ = send(Err(ImageError::Decode("the decoder failed".into()))),
            }
        });
        true
    }

    fn show(&mut self, bg: Background, picture: Option<Picture>, transition: Transition, pointer: Vec2) {
        self.error = None;
        let old = std::mem::replace(&mut self.current, Wall::new(bg, picture));
        self.origin = match transition {
            Transition::RippleFrom(p) => p,
            _ => pointer,
        };
        self.transition = transition;
        self.elapsed = 0.0;
        self.clocks = [self.clocks[1], 0.0];
        self.previous = (transition != Transition::None).then_some(old);
    }

    /// Block until a picture that is being loaded has arrived (for tests and snapshots).
    pub fn finish_loading(&mut self) {
        if let Some(l) = self.loading.take()
            && let Ok(r) = l.result.recv()
        {
            self.arrived(l, r);
        }
    }
    fn arrived(&mut self, l: Loading, result: Result<Picture, ImageError>) {
        match result {
            Ok(img) => {
                self.show(l.bg, Some(img), l.transition, l.origin);
                if self.resting {
                    self.rest();
                }
                if self.no_card {
                    self.forget();
                }
            }
            Err(e) => {
                let path = l.bg.path().map(|p| format!(" {}", p.display())).unwrap_or_default();
                log::warn!("could not load the wallpaper{path}: {e}");
                self.error = Some(e.to_string());
                (self.failed, self.asked) = (Some(l.bg.source), true);
            }
        }
    }

    /// It never stands still.
    pub fn drifts(&self) -> bool {
        self.current.animated() && self.current.runs(self.focused)
    }

    /// Advance; returns whether something moves that will come to an end.
    pub fn update(&mut self, dt: f32, pointer: Option<Vec2>, size: Vec2, reduced: bool) -> bool {
        // Nobody asks for it any more, so the next time somebody does it is worth another try.
        if !std::mem::take(&mut self.asked) {
            self.failed = None;
        }
        // The theme follows the new wallpaper one frame later.
        let mut arrived = false;
        if let Some(l) = self.loading.take() {
            match l.result.try_recv() {
                Ok(r) => {
                    self.arrived(l, r);
                    arrived = true;
                }
                Err(TryRecvError::Disconnected) => {}
                Err(TryRecvError::Empty) => self.loading = Some(l),
            }
        }
        let mut active = arrived;
        if !reduced {
            let speed = |w: &Wall| if w.runs(self.focused) { (w.bg.speed * dt) as f64 } else { 0.0 };
            self.clocks[0] += self.previous.as_ref().map_or(0.0, speed);
            self.clocks[1] += speed(&self.current);
        }
        if self.previous.is_some() {
            self.elapsed += dt;
            if reduced || self.elapsed >= self.duration() {
                self.previous = None;
            } else {
                active = true;
            }
        }
        let k = self.current.bg.parallax;
        let target = match pointer {
            Some(p) if k > 0.0 && !reduced => (p / size.max(Vec2::ONE) - Vec2::splat(0.5)) * (2.0 * k),
            _ => Vec2::ZERO,
        };
        let step = 1.0 - (-dt * 5.0).exp();
        self.parallax = self.parallax.lerp(target, step);
        if self.parallax.distance(target) > 0.05 {
            active = true;
        } else {
            self.parallax = target;
        }
        active
    }

    /// A thread is about to wake the window.
    pub fn is_waiting(&self) -> bool {
        self.loading.is_some() || self.films().any(Film::is_late)
    }
    /// Give the films the time to work ahead (for tests).
    pub fn catch_up(&self) {
        self.films().for_each(Film::catch_up);
    }
    pub fn films(&self) -> impl Iterator<Item = &Film> {
        let walls = self.previous.iter().chain([&self.current]);
        walls.filter_map(|w| if let Moves::Film(f) = &w.picture.as_ref()?.moves { Some(f) } else { None })
    }

    fn duration(&self) -> f32 {
        match self.transition {
            Transition::Ripple | Transition::RippleFrom(_) => RIPPLE_SECS,
            _ => FADE_SECS,
        }
    }

    /// Uniforms and the pictures for the old and the new wallpaper.
    pub fn gpu(&mut self, sf: f32, size: Vec2) -> (GpuScene, [Option<&Picture>; 2]) {
        let (progress, ripple) = match (&self.previous, self.transition) {
            (None, _) => (1.0, false),
            (Some(_), Transition::Ripple | Transition::RippleFrom(_)) => {
                (Easing::Bezier(0.35, 0.1, 0.45, 1.0).apply(self.elapsed / RIPPLE_SECS), true)
            }
            _ => (Easing::InOutCubic.apply(self.elapsed / FADE_SECS), false),
        };
        // What a shader draws is as large as the window.
        let window = vec2((size.x * sf).round().max(1.0), (size.y * sf).round().max(1.0));
        for (w, clock) in [(self.previous.as_mut(), self.clocks[0]), (Some(&mut self.current), self.clocks[1])] {
            if let Some(Picture { moves: Moves::Shader(s), size, .. }) = w.and_then(|w| w.picture.as_mut()) {
                (s.time, *size) = (scene_time(clock), window);
            }
        }
        let mut new = self.current.gpu(scene_time(self.clocks[1]));
        if self.current.bg.parallax > 0.0 {
            // Room to move without showing the picture's edge.
            new.zoom *= 1.0 + 2.0 * self.current.bg.parallax / size.x.min(size.y).max(1.0);
        }
        let old = self.previous.as_ref();
        let scene = GpuScene {
            walls: [old.map_or(new, |w| w.gpu(scene_time(self.clocks[0]))), new],
            offset: [self.parallax.x * sf, self.parallax.y * sf],
            origin: [self.origin.x * sf, self.origin.y * sf],
            progress: if progress < 1.0 { progress } else { 1.0 },
            transition: ripple as u32,
            _pad: [0.0; 2],
        };
        (scene, [old.and_then(|w| w.picture.as_ref()), self.picture()])
    }
}

/// Pictures that are being read a second time, by the id of the first.
pub(crate) type Reading = Vec<(u64, std::thread::JoinHandle<Option<Picture>>)>;

/// While nobody sees the window.
impl BackgroundState {
    /// A picture that would have to be read from its file again, because only the graphics card
    /// has all of it.
    pub fn only_on_card(&self, id: u64) -> bool {
        let p = self.previous.iter().chain([&self.current]).filter_map(|w| w.picture.as_ref()).find(|p| p.id == id);
        p.is_some_and(|p| match p.moves {
            Moves::No => p.full.is_none(),
            Moves::Film(_) => true,
            Moves::Shader(_) => false,
        })
    }
    /// Pictures that can be read again leave the memory, although the graphics card may not have
    /// had them yet.
    pub fn forget(&mut self) {
        self.no_card = true;
        for w in self.previous.iter_mut().chain([&mut self.current]) {
            if let (Source::File(_) | Source::Bytes(_), Some(p @ Picture { moves: Moves::No, .. })) = (&w.bg.source, &mut w.picture) {
                p.full = None;
            }
        }
    }
    /// Begin to read what [`upload_again`](Self::upload_again) needs, on other threads.
    pub fn read_again(&self) -> Reading {
        let gone = |w: &&Wall| w.picture.as_ref().is_some_and(|p| p.full.is_none() && matches!(p.moves, Moves::No));
        let read = |w: &Wall| {
            let source = w.bg.source.clone();
            let thread = std::thread::Builder::new().name("wallpaper".into());
            let thread = thread.spawn(move || Picture::load(&source)?.ok().map(Picture::new)).ok()?;
            Some((w.picture.as_ref()?.id, thread))
        };
        self.previous.iter().chain([&self.current]).filter(gone).filter_map(read).collect()
    }
    /// Wait for them. What did not work is tried once more by [`upload_again`](Self::upload_again).
    pub fn have_read(&mut self, pictures: Reading) {
        for (id, thread) in pictures {
            let Ok(Some(new)) = thread.join() else { continue };
            for w in self.previous.iter_mut().chain([&mut self.current]) {
                if let Some(p) = w.picture.as_mut().filter(|p| p.id == id) {
                    *p = new;
                    break;
                }
            }
        }
    }
}

/// Kept small, because 32-bit time gets jerky after a few hours. It runs back and forth: the
/// scenes have no common period, so starting again would show another picture.
fn scene_time(clock: f64) -> f32 {
    (7200.0 - (clock.rem_euclid(14400.0) - 7200.0).abs()) as f32
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Scenes would show another picture if their time jumped, wherever it is.
    #[test]
    fn the_time_of_the_wallpaper_never_jumps() {
        let mut b = BackgroundState::new();
        b.set(Background::scene(Scene::Aurora), Transition::None, Vec2::ZERO, || ());
        let mut last = 0.0;
        let mut step = |dt: f32| {
            b.update(dt, None, Vec2::splat(100.0), false);
            let now = b.gpu(1.0, Vec2::splat(100.0)).0.walls[1].time;
            let by = (now - last).abs();
            last = now;
            (now, by)
        };
        for _ in 0..3 {
            step(7199.0);
            for _ in 0..20 {
                let (now, by) = step(0.1);
                assert!(by > 0.0 && by < 0.11 && (0.0..=7200.0).contains(&now), "{now} {by}");
            }
        }
    }

    fn picture(f: impl Fn(u32, u32) -> [u8; 4]) -> Image {
        let px = (0..64u32).flat_map(|y| (0..64u32).map(move |x| (x, y))).flat_map(|(x, y)| f(x, y)).collect();
        Image::from_rgba(64, 64, px).unwrap()
    }

    #[test]
    fn analysis_sees_bright_and_dark_halves() {
        let img = picture(|x, _| if x < 32 { [0, 0, 0, 255] } else { [255, 255, 255, 255] });
        let a = Analysis::of_image(&img);
        assert!((a.luminance - 0.5).abs() < 0.05);
        assert!(a.under(crate::geom::rect(0.0, 0.0, 0.4, 1.0)) < 0.05);
        assert!(a.under(crate::geom::rect(0.6, 0.0, 0.4, 1.0)) > 0.95);
        assert!(a.accent.is_none());
        // Off-window rectangles must not panic.
        a.under(crate::geom::rect(-5.0, 3.0, 1.0, 1.0));
    }

    #[test]
    fn accent_follows_the_dominant_hue() {
        let img = picture(|_, _| [220, 60, 40, 255]);
        let (h, s, _) = Analysis::of_image(&img).accent.unwrap().to_hsv();
        assert!((h - 6.7).abs() < 6.0 && s >= 0.5, "hue {h}");
    }

    #[test]
    fn a_picture_rests_with_its_window() {
        let mut t = crate::testing::Harness::new(80.0, 45.0);
        let gif = include_bytes!("../tests/media/one.gif").as_slice();
        t.background(Background::bytes(gif));
        let before = (t.snapshot(), t.ui.wall.analysis().luminance);
        (t.ui.wall.rest(), t.ui.wall.forget());
        assert!(t.ui.wall.picture().unwrap().full.is_none());
        t.lose_graphics();
        t.step(1.0, &mut |_| {});
        assert_eq!(t.ui.wall.analysis().luminance, before.1);
        t.ui.wall.upload_again();
        assert!(t.snapshot().pixels() == before.0.pixels());
        // One that arrives while nobody looks rests at once, and nothing glides. Where the graphics
        // card stays, nobody would read it again.
        for card in [true, false] {
            t.ui.wall.rest();
            if !card {
                t.ui.wall.forget();
            }
            t.ui.set_background(Background::bytes(gif).blur(3.0));
            t.ui.set_background(Background::bytes([gif, &[card as u8]].concat()));
            t.ui.wall.finish_loading();
            assert!(t.ui.wall.previous.is_none());
            assert_eq!(t.ui.wall.picture().unwrap().full.is_some(), card);
            if card {
                t.ui.wall.wake();
            } else {
                t.ui.wall.upload_again();
            }
            t.snapshot();
        }
        // Whatever is there, it does no harm.
        for b in [Background::color(Color::WHITE), Background::scene(Scene::Aurora), Background::shader("", [Color::WHITE; 4]), Background::image(before.0)] {
            t.background(b);
            (0..2).for_each(|_| t.ui.wall.rest());
            t.step(0.1, &mut |_| {});
            (0..2).for_each(|_| t.ui.wall.upload_again());
            t.step(0.1, &mut |_| {});
            t.snapshot();
        }
    }

    #[test]
    fn as_many_small_copies_as_are_read() {
        let wall = |fit, blur, zoom| Wall::new(Background::color(Color::BLACK).fit(fit).blur(blur).zoom(zoom), None).gpu(0.0);
        let copies = |fit, blur, zoom, window: [f32; 2], sf| GpuWall { image: [1920.0, 1080.0], ..wall(fit, blur, zoom) }.smallest_copy(window, sf, 10);
        // In the size of the picture or a larger one there is nothing to do.
        assert_eq!(copies(Fit::Cover, 0.0, 1.0, [1920.0, 1080.0], 1.0), 1);
        assert_eq!(copies(Fit::Cover, 0.0, 1.0, [2560.0, 1440.0], 1.0), 0);
        assert_eq!(copies(Fit::Stretch, 0.0, 1.0, [3840.0, 1080.0], 2.0), 0);
        assert_eq!(copies(Fit::Tile, 0.0, 1.5, [100.0, 100.0], 1.0), 0);
        assert_eq!(copies(Fit::Cover, 0.0, 3.0, [960.0, 540.0], 1.0), 0);
        // Smaller or blurred.
        assert_eq!(copies(Fit::Cover, 0.0, 1.0, [900.0, 506.0], 1.0), 2);
        assert_eq!(copies(Fit::Cover, 20.0, 1.0, [1920.0, 1080.0], 1.0), 5);
        // The bars are a blurred copy.
        assert_eq!(copies(Fit::Contain, 0.0, 1.0, [1920.0, 1200.0], 1.0), 7);
        // Nonsense makes all of them, which is never wrong.
        for bad in [0.0, -1.0, f32::NAN, f32::INFINITY] {
            assert!(copies(Fit::Cover, bad, bad, [bad, bad], bad) <= 10);
        }
    }

    #[test]
    fn failed_load_keeps_the_old_wallpaper() {
        let mut s = BackgroundState::new();
        s.set(Background::color(Color::WHITE), Transition::None, Vec2::ZERO, || {});
        s.set(Background::file("does/not/exist.png"), Transition::Fade, Vec2::ZERO, || {});
        s.finish_loading();
        assert!(s.error.is_some());
        assert_eq!(s.background(), &Background::color(Color::WHITE));
    }

    #[test]
    fn a_new_look_does_not_load_the_file_again() {
        let path = "assets/wallpapers/petals.jpg";
        let mut s = BackgroundState::new();
        s.set(Background::file(path), Transition::None, Vec2::ZERO, || {});
        // Changes made while it is loading are not lost and do not start over.
        s.set(Background::file(path).dim(0.2), Transition::None, Vec2::ZERO, || {});
        s.finish_loading();
        assert_eq!(s.background(), &Background::file(path).dim(0.2));
        let first = s.picture().map(Picture::id);
        assert!(first.is_some());
        s.set(Background::file(path).blur(3.0), Transition::Ripple, Vec2::ZERO, || {});
        assert!(!s.is_loading() && s.picture().map(Picture::id) == first);
        assert!(!s.update(0.01, None, Vec2::ONE, false), "no transition");
        assert_eq!(s.background().path(), Some(std::path::Path::new(path)));
    }

    #[test]
    fn a_picture_on_the_graphics_card_leaves_the_memory_and_comes_back_when_needed() {
        let path = "assets/wallpapers/petals.jpg";
        let mut s = BackgroundState::new();
        s.set(Background::file(path), Transition::None, Vec2::ZERO, || {});
        s.finish_loading();
        let whole = s.picture().unwrap().size();
        let bright = s.analysis().luminance;
        s.uploaded();
        let p = s.picture().unwrap();
        assert!(p.size() == whole && p.pixels().size().x < whole.x * 0.5);
        assert!(p.small().width() >= PREVIEW.0 && p.small().height() >= PREVIEW.1);
        // The look changes without the pixels, there and back.
        s.set(Background::file(path).dim(0.5), Transition::None, Vec2::ZERO, || {});
        assert!((s.analysis().luminance - bright * 0.25).abs() < 1e-4);
        s.set(Background::file(path), Transition::None, Vec2::ZERO, || {});
        assert!((s.analysis().luminance - bright).abs() < 1e-4 && !s.is_loading());
        s.upload_again();
        assert_eq!(s.picture().unwrap().pixels().size(), whole);
        // One the app made itself cannot be loaded again, so it stays.
        let made = Image::from_rgba(1200, 800, vec![9; 1200 * 800 * 4]).unwrap();
        s.set(Background::image(made.clone()), Transition::None, Vec2::ZERO, || {});
        s.uploaded();
        assert_eq!(s.picture().unwrap().pixels(), &made);
    }

    #[test]
    fn transition_ends() {
        let mut s = BackgroundState::new();
        s.set(Background::scene(Scene::Orbs).speed(0.0), Transition::Ripple, Vec2::ZERO, || {});
        assert!(s.update(0.1, None, Vec2::ONE, false));
        assert!(s.gpu(1.0, Vec2::ONE).0.progress < 1.0);
        assert!(!s.update(5.0, None, Vec2::ONE, false));
        assert_eq!(s.gpu(1.0, Vec2::ONE).0.progress, 1.0);
    }

    #[test]
    fn changing_only_the_blur_does_not_animate() {
        let mut s = BackgroundState::new();
        let b = Background::scene(Scene::Silk).speed(0.0);
        s.set(b.clone(), Transition::None, Vec2::ZERO, || {});
        s.set(b.blur(5.0), Transition::Ripple, Vec2::ZERO, || {});
        assert!(!s.update(0.01, None, Vec2::ONE, false));
    }
}
