//! An opening that plays over the interface when the program starts. It is only there for
//! programs that ask for it:
//!
//! ```no_run
//! # use synex_ui::prelude::*;
//! # fn main() -> Result<(), synex_ui::Error> {
//! App::new("Notes").intro("Notes").run(|ui| ui.label("Welcome"))
//! # }
//! ```
//!
//! The name is written letter by letter, flows together into a drop, and the drop turns into an
//! [`Ending`], while [`Particles`] pass by. Then a ring of light opens the view on the interface,
//! which has been there all the time. A click, a touch or Escape skips it. If the user wants
//! [less motion](crate::Ui::reduced_motion) the name only fades in and out, and if anything goes
//! wrong the interface is simply there at once.
//!
//! See [`Intro`] for everything that can be changed.

mod letters;
mod player;
mod timeline;

pub(crate) use player::{Playing, draw};

use crate::color::Color;
use crate::icons::Icon;
use crate::image_data::Image;
use std::sync::Arc;

/// What the drop turns into at the end of an [`Intro`].
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Ending {
    /// It freezes into a snowflake.
    #[default]
    Snowflake,
    /// It stays a drop and falls apart.
    Drop,
    /// The letters do not flow together at all, they just fade.
    Plain,
    /// A bud whose petals turn open, one ring after the other, until the wind takes them.
    Bloom,
    /// It falls into one bright point, and after a moment of rest the point bursts.
    Nova,
    /// It falls into still water. A crown stands up, and waves run over the interface.
    Ripple,
    /// It starts to spin and becomes a planet, and grains form its rings.
    Planet,
    /// Ink on paper: it unrolls into clouds that dissolve.
    Ink,
    /// Something of your own, see [`Ending::icon`], [`Ending::image`] and [`Ending::shader`].
    Own(OwnEnding),
}

/// Made by [`Ending::icon`], [`Ending::image`] and [`Ending::shader`].
#[derive(Clone, Debug, PartialEq)]
pub struct OwnEnding(pub(crate) OwnShape);

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum OwnShape {
    Icon(Icon),
    Image(Image),
    Shader(Arc<str>),
}

impl Ending {
    /// All that are built in.
    pub const ALL: [Ending; 8] =
        [Ending::Snowflake, Ending::Drop, Ending::Plain, Ending::Bloom, Ending::Nova, Ending::Ripple, Ending::Planet, Ending::Ink];

    pub fn name(&self) -> &'static str {
        match self {
            Ending::Snowflake => "Snowflake",
            Ending::Drop => "Drop",
            Ending::Plain => "Plain",
            Ending::Bloom => "Bloom",
            Ending::Nova => "Nova",
            Ending::Ripple => "Ripple",
            Ending::Planet => "Planet",
            Ending::Ink => "Ink",
            Ending::Own(_) => "Own",
        }
    }

    /// The drop takes the shape of an icon, for example your logo as
    /// [`Icon::fill`]`("M12 2l3 7h7l-6 4 2 7-6-4-6 4 2-7-6-4h7z")`.
    pub fn icon(icon: Icon) -> Ending {
        Ending::Own(OwnEnding(OwnShape::Icon(icon)))
    }
    /// The drop takes the shape of a picture and then its colours. What is transparent in the
    /// picture is not part of the shape.
    pub fn image(img: Image) -> Ending {
        Ending::Own(OwnEnding(OwnShape::Image(img)))
    }
    /// A shape of your own as a piece of [WGSL](https://www.w3.org/TR/WGSL/). It has to have
    ///
    /// ```wgsl
    /// // How far `p` is from the edge, negative inside.
    /// fn shape(p: vec2f, grow: f32, time: f32) -> f32
    /// ```
    ///
    /// `p` is measured from the middle of the window, y points down, and 1 is the size of the font,
    /// or more when a long name makes the font small. The drop has a radius of 0.36, and shapes up to 0.9 look good. `grow` goes
    /// from 0 to 1 while the shape forms, `time` counts the seconds since it began. The way from
    /// the drop to the shape is made for you.
    ///
    /// It may also have one or both of these:
    ///
    /// ```wgsl
    /// // The colour inside, `d` away from the edge. Without it: `shape_color`, lit from above.
    /// fn color(p: vec2f, d: f32, grow: f32, time: f32) -> vec4f
    /// // Something on top that may be larger than the shape. Multiply the colour by its alpha;
    /// // with an alpha of 0 it is light.
    /// fn light(p: vec2f, grow: f32, time: f32) -> vec4f
    /// ```
    ///
    /// These are there to help: `intro_union(a, b, k)` joins two shapes softly, `intro_line(p, a,
    /// b, ra, rb)` is a line with round ends, `intro_turn(p, angle)` turns a point,
    /// `intro_random(p)`, `intro_noise(p)` and `intro_cloud(p)` are numbers from 0 to 1,
    /// `intro_leave()` goes from 0 to 1 while everything leaves, `intro_screen()` is the corner of
    /// the window, and `intro_text_color()`, `intro_shape_color()` and `intro_glow_color()` are the
    /// colours of the [`Intro`]. Names that start with `i_` are taken.
    ///
    /// When there is a mistake in it, the log says where, and the interface appears without an
    /// opening.
    pub fn shader(wgsl: impl Into<Arc<str>>) -> Ending {
        Ending::Own(OwnEnding(OwnShape::Shader(wgsl.into())))
    }
}

/// What passes by in the background of an [`Intro`]. Every kind goes with every [`Ending`].
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Particles {
    None,
    #[default]
    Snow,
    /// They tumble down and show both sides.
    Petals,
    Rain,
    /// Glowing sparks that rise and die away.
    Embers,
    /// Lights that wander and breathe.
    Fireflies,
    /// A quiet sky with a falling star now and then.
    Stars,
    /// Something of your own, see [`Particles::icon`], [`Particles::image`] and
    /// [`Particles::custom`].
    Own(OwnParticles),
}

/// Made by [`Particles::icon`], [`Particles::image`] and [`Particles::custom`].
#[derive(Clone)]
pub struct OwnParticles {
    pub(crate) look: ParticleLook,
    pub(crate) motion: Option<Motion>,
}

type Motion = Arc<dyn Fn(ParticleSeed, f32) -> Particle + Send + Sync>;

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum ParticleLook {
    Dot,
    Icon(Icon),
    Image(Image),
}

impl PartialEq for OwnParticles {
    fn eq(&self, o: &Self) -> bool {
        let same = match (&self.motion, &o.motion) {
            (Some(a), Some(b)) => Arc::ptr_eq(a, b),
            (None, None) => true,
            _ => false,
        };
        same && self.look == o.look
    }
}
impl std::fmt::Debug for OwnParticles {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("OwnParticles").field("look", &self.look).field("motion", &self.motion.is_some()).finish()
    }
}

impl Particles {
    /// All that are built in.
    pub const ALL: [Particles; 7] =
        [Particles::None, Particles::Snow, Particles::Petals, Particles::Rain, Particles::Embers, Particles::Fireflies, Particles::Stars];

    pub fn name(&self) -> &'static str {
        match self {
            Particles::None => "None",
            Particles::Snow => "Snow",
            Particles::Petals => "Petals",
            Particles::Rain => "Rain",
            Particles::Embers => "Embers",
            Particles::Fireflies => "Fireflies",
            Particles::Stars => "Stars",
            Particles::Own(_) => "Own",
        }
    }

    /// Icons that fall like leaves, in the [`particle_color`](Intro::particle_color).
    pub fn icon(icon: Icon) -> Particles {
        Particles::Own(OwnParticles { look: ParticleLook::Icon(icon), motion: None })
    }
    /// Pictures that fall like leaves.
    pub fn image(img: Image) -> Particles {
        Particles::Own(OwnParticles { look: ParticleLook::Image(img), motion: None })
    }
    /// Dots that move the way you say. `motion` is asked for every particle in every frame: it
    /// gets the numbers of the particle and the seconds that have passed.
    ///
    /// ```
    /// # use synex_ui::prelude::*;
    /// // Bubbles that rise.
    /// let bubbles = Particles::custom(|p, time| {
    ///     let y = 1.0 - (p.y + time * (0.05 + 0.1 * p.depth)).fract();
    ///     let x = p.x + (time * 2.0 + p.random * 40.0).sin() * 0.01;
    ///     Particle::at(x, y).size(4.0 + 10.0 * p.depth).alpha(0.2 + 0.4 * p.depth)
    /// });
    /// # let _ = Intro::new("Bubbles").particles(bubbles);
    /// ```
    pub fn custom(motion: impl Fn(ParticleSeed, f32) -> Particle + Send + Sync + 'static) -> Particles {
        Particles::Own(OwnParticles { look: ParticleLook::Dot, motion: Some(Arc::new(motion)) })
    }
    /// Move [icons](Particles::icon) or [pictures](Particles::image) the way you say. The kinds
    /// that are built in become [dots](Particles::custom).
    pub fn motion(self, motion: impl Fn(ParticleSeed, f32) -> Particle + Send + Sync + 'static) -> Particles {
        let look = if let Particles::Own(o) = self { o.look } else { ParticleLook::Dot };
        Particles::Own(OwnParticles { look, motion: Some(Arc::new(motion)) })
    }
}

/// Numbers from 0 to 1 that make each particle different. They stay the same all the time.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ParticleSeed {
    /// Where it could start, in parts of the window.
    pub x: f32,
    pub y: f32,
    /// How near it is. Those from 0.84 on are drawn in front of the letters.
    pub depth: f32,
    pub random: f32,
}

/// One particle in one frame, see [`Particles::custom`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Particle {
    pub(crate) x: f32,
    pub(crate) y: f32,
    pub(crate) size: f32,
    pub(crate) stretch: f32,
    pub(crate) angle: f32,
    pub(crate) alpha: f32,
    pub(crate) soft: f32,
    pub(crate) color: Option<Color>,
}

impl Particle {
    /// In parts of the window: 0, 0 is the top left corner and 1, 1 the bottom right one.
    pub fn at(x: f32, y: f32) -> Self {
        Particle { x, y, size: 5.0, stretch: 1.0, angle: 0.0, alpha: 1.0, soft: 0.7, color: None }
    }
    /// Diameter in logical pixels.
    pub fn size(mut self, px: f32) -> Self {
        self.size = px;
        self
    }
    /// How many times longer than wide. Turn it with [`angle`](Particle::angle).
    pub fn stretch(mut self, times: f32) -> Self {
        self.stretch = times;
        self
    }
    /// Clockwise, in radians.
    pub fn angle(mut self, radians: f32) -> Self {
        self.angle = radians;
        self
    }
    pub fn alpha(mut self, a: f32) -> Self {
        self.alpha = a;
        self
    }
    /// How blurred the edge of a dot is, from 0 to 1.
    pub fn soft(mut self, k: f32) -> Self {
        self.soft = k;
        self
    }
    /// Instead of the [`particle_color`](Intro::particle_color).
    pub fn color(mut self, c: Color) -> Self {
        self.color = Some(c);
        self
    }
}

/// How long each part of an [`Intro`] takes in seconds, in the order in which they happen. What
/// comes after a part moves along with it.
///
/// ```
/// # use synex_ui::prelude::*;
/// let intro = Intro::new("Notes").timing(IntroTiming { read: 0.6, ..Default::default() });
/// ```
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct IntroTiming {
    /// The interface gets dark. When a program starts with it, it is dark from the first frame.
    pub dim: f32,
    /// Until the first letter appears.
    pub first_delay: f32,
    /// The first letter fades in.
    pub first_in: f32,
    /// It rests in the middle.
    pub first_hold: f32,
    /// It moves to its place.
    pub slide: f32,
    /// From the start of that until the other letters rise.
    pub rise_delay: f32,
    /// How long each of them rises.
    pub rise: f32,
    /// Between one letter and the next. Less for long names.
    pub stagger: f32,
    /// The whole name can be read.
    pub read: f32,
    /// The letters flow together.
    pub gather: f32,
    /// The drop swings.
    pub drop: f32,
    /// The drop turns into the [`Ending`]. Some take longer: [`Ending::Bloom`], [`Ending::Ripple`]
    /// and [`Ending::Ink`] about 1.6 times this, [`Ending::Planet`] twice.
    pub form: f32,
    /// The ending rests.
    pub show: f32,
    /// Everything leaves and the interface appears.
    pub out: f32,
}

impl Default for IntroTiming {
    fn default() -> Self {
        IntroTiming {
            dim: 0.9,
            first_delay: 0.3,
            first_in: 0.7,
            first_hold: 0.15,
            slide: 0.5,
            rise_delay: 0.15,
            rise: 1.25,
            stagger: 0.09,
            read: 0.35,
            gather: 1.3,
            drop: 0.42,
            form: 0.78,
            show: 0.22,
            out: 1.7,
        }
    }
}

/// Settings for an opening. Pass it to [`App::intro`](crate::App::intro), or to
/// [`Ui::play_intro`](crate::Ui::play_intro) at any other time. What you do not set has a default,
/// and colours come from the [`Ending`] and the [`Particles`].
///
/// ```no_run
/// # use synex_ui::prelude::*;
/// # fn main() -> Result<(), synex_ui::Error> {
/// App::new("Notes")
///     .intro(
///         Intro::new("Notes")
///             .ending(Ending::Bloom)
///             .particles(Particles::Petals)
///             .particle_amount(1.5)
///             .speed(1.3),
///     )
///     .run(|ui| ui.label("Welcome"))
/// # }
/// ```
#[derive(Clone, Debug, PartialEq)]
pub struct Intro {
    pub(crate) text: String,
    pub(crate) fonts: Vec<String>,
    pub(crate) font_data: Option<Arc<[u8]>>,
    pub(crate) weight: u16,
    pub(crate) size: f32,
    pub(crate) fit: f32,
    pub(crate) color: Option<Color>,
    pub(crate) shape_color: Option<Color>,
    pub(crate) glow: Option<Color>,
    pub(crate) ring: Option<Color>,
    pub(crate) particle_color: Option<Color>,
    pub(crate) tint: Option<Color>,
    pub(crate) dim: Option<f32>,
    pub(crate) glow_strength: f32,
    pub(crate) amount: f32,
    pub(crate) particle_size: f32,
    pub(crate) particle_speed: f32,
    pub(crate) wind: f32,
    pub(crate) rise_from: f32,
    pub(crate) arms: u32,
    pub(crate) speed: f32,
    pub(crate) timing: IntroTiming,
    pub(crate) ending: Ending,
    pub(crate) particles: Particles,
}

impl From<&str> for Intro {
    fn from(s: &str) -> Self {
        Intro::new(s)
    }
}
impl From<String> for Intro {
    fn from(s: String) -> Self {
        Intro::new(s)
    }
}

impl Intro {
    /// `text` can have up to 24 characters in any language.
    pub fn new(text: impl Into<String>) -> Self {
        Intro {
            text: text.into(),
            fonts: ["Jost", "Century Gothic", "Segoe UI", "Microsoft YaHei"].map(String::from).to_vec(),
            font_data: None,
            weight: 500,
            size: 230.0,
            fit: 0.78,
            color: None,
            shape_color: None,
            glow: None,
            ring: None,
            particle_color: None,
            tint: None,
            dim: None,
            glow_strength: 1.0,
            amount: 1.0,
            particle_size: 1.0,
            particle_speed: 1.0,
            wind: 1.0,
            rise_from: 1.55,
            arms: 6,
            speed: 1.0,
            timing: IntroTiming::default(),
            ending: Ending::default(),
            particles: Particles::default(),
        }
    }

    /// What the letters turn into.
    pub fn ending(mut self, e: Ending) -> Self {
        self.ending = e;
        self
    }
    /// What passes by in the background.
    pub fn particles(mut self, p: Particles) -> Self {
        self.particles = p;
        self
    }

    // --- Text ---

    /// Name of an installed font. Without it, or if it is not there: Jost, Century Gothic, Segoe UI
    /// or what the system has.
    pub fn font(mut self, name: impl Into<String>) -> Self {
        self.fonts.insert(0, name.into());
        self
    }
    /// A font file (TTF, OTF) that comes with your program: `include_bytes!("my.ttf")`.
    pub fn font_data(mut self, data: impl AsRef<[u8]>) -> Self {
        self.font_data = Some(data.as_ref().into());
        self
    }
    /// From 100, thin, to 900, black. 500 by default.
    pub fn weight(mut self, w: u16) -> Self {
        self.weight = w;
        self
    }
    /// Largest size of the font in logical pixels, 230 by default. It gets smaller by itself in a
    /// small window.
    pub fn size(mut self, px: f32) -> Self {
        self.size = px;
        self
    }
    /// How much of the width of the window the text may take, 0.78 by default.
    pub fn fit(mut self, part: f32) -> Self {
        self.fit = part;
        self
    }
    /// How far below their place the letters start, in font sizes. Negative is above.
    pub fn rise_from(mut self, ems: f32) -> Self {
        self.rise_from = ems;
        self
    }

    // --- Colours ---

    /// Colour of the letters.
    pub fn color(mut self, c: Color) -> Self {
        self.color = Some(c);
        self
    }
    /// Colour of the drop and of what it turns into.
    pub fn shape_color(mut self, c: Color) -> Self {
        self.shape_color = Some(c);
        self
    }
    /// Colour of the glow, and the second colour of some endings.
    pub fn glow(mut self, c: Color) -> Self {
        self.glow = Some(c);
        self
    }
    /// 1 by default, 0 for no glow around the letters.
    pub fn glow_strength(mut self, k: f32) -> Self {
        self.glow_strength = k;
        self
    }
    /// Colour of the ring that opens the view on the interface.
    pub fn ring(mut self, c: Color) -> Self {
        self.ring = Some(c);
        self
    }
    /// Colour of the veil over the interface.
    pub fn tint(mut self, c: Color) -> Self {
        self.tint = Some(c);
        self
    }
    /// How much the veil covers, from 0 to 1.
    pub fn dim(mut self, k: f32) -> Self {
        self.dim = Some(k);
        self
    }

    // --- Particles ---

    pub fn particle_color(mut self, c: Color) -> Self {
        self.particle_color = Some(c);
        self
    }
    /// How many there are: 1 by default, 2 is twice as many, 0 is none.
    pub fn particle_amount(mut self, times: f32) -> Self {
        self.amount = times;
        self
    }
    pub fn particle_size(mut self, times: f32) -> Self {
        self.particle_size = times;
        self
    }
    pub fn particle_speed(mut self, times: f32) -> Self {
        self.particle_speed = times;
        self
    }
    /// Sideways wind: 1 by default, negative to the left.
    pub fn wind(mut self, times: f32) -> Self {
        self.wind = times;
        self
    }

    // --- Motion ---

    /// Arms of the [`Ending::Snowflake`], 6 by default.
    pub fn arms(mut self, n: u32) -> Self {
        self.arms = n;
        self
    }
    /// How fast everything goes. 1 takes about 8 seconds.
    pub fn speed(mut self, times: f32) -> Self {
        self.speed = times;
        self
    }
    /// How long each part takes.
    pub fn timing(mut self, t: IntroTiming) -> Self {
        self.timing = t;
        self
    }

    /// Seconds until the interface can be used, and until the opening is over, for a name of so
    /// many letters.
    pub fn duration(&self, letters: usize) -> (f32, f32) {
        let t = timeline::Timeline::new(letters.min(timeline::MAX), self, false);
        let speed = self.pace();
        ((t.release / speed) as f32, (t.end / speed) as f32)
    }
    /// Never so slow that it would not end.
    pub(crate) fn pace(&self) -> f64 {
        if self.speed.is_finite() { self.speed.clamp(0.05, 50.0) as f64 } else { 1.0 }
    }
}
