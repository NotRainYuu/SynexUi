//! What happens when: from a moment to the state of the picture, without the graphics card.

use super::letters::Word;
use super::{Ending, Intro, OwnShape, ParticleLook, Particles};
use crate::color::Color;
use bytemuck::{Pod, Zeroable};

/// Letters at most, as in the shader.
pub(super) const MAX: usize = 24;
/// Particles at most.
pub(super) const SEEDS: usize = 2700;

type Span = (f64, f64);

#[derive(Clone, Copy, Debug)]
pub(super) struct Timeline {
    dim: Span,
    motes: Span,
    first: Span,
    slide: Span,
    rise_start: f64,
    rise: f64,
    stagger: f64,
    gather: Span,
    form: Span,
    /// Everything leaves, and the interface begins to appear.
    pub release: f64,
    out: f64,
    pub end: f64,
}

/// What is special about an ending.
struct Manner {
    /// How much longer it takes to form and rests than a snowflake.
    form: f64,
    show: f64,
    /// Splinters.
    bits: u32,
    /// Drawn by `shape`, `color` and `light` instead of the snowflake's shader.
    painted: bool,
    /// It stays the liquid that the drop was made of.
    liquid: bool,
    /// It has its own way to leave, instead of growing and fading.
    leaves: bool,
}

fn manner(e: &Ending) -> Manner {
    let usual = Manner { form: 1.0, show: 1.0, bits: 220, painted: true, liquid: false, leaves: true };
    match e {
        Ending::Snowflake | Ending::Drop | Ending::Plain => Manner { painted: false, leaves: false, ..usual },
        Ending::Bloom => Manner { form: 1.6, show: 1.8, bits: 0, ..usual },
        Ending::Nova => Manner { form: 1.25, show: 0.6, bits: 420, ..usual },
        Ending::Ripple => Manner { form: 1.6, show: 0.5, bits: 160, liquid: true, ..usual },
        Ending::Planet => Manner { form: 2.0, show: 2.2, bits: 420, ..usual },
        Ending::Ink => Manner { form: 1.6, show: 0.8, bits: 120, ..usual },
        Ending::Own(_) => Manner { leaves: false, ..usual },
    }
}

impl Timeline {
    pub fn new(n: usize, c: &Intro, calm: bool) -> Self {
        const NEVER: Span = (1e9, 1e9 + 1.0);
        let d = |x: f32| if x.is_finite() { (x as f64).clamp(0.001, 600.0) } else { 0.001 };
        let t = &c.timing;
        if calm {
            let z = NEVER;
            return Timeline { dim: (0.0, 0.5), motes: z, first: z, slide: z, rise_start: 0.0, rise: 1.0, stagger: 0.0, gather: z, form: z, release: 1.8, out: 0.6, end: 2.4 };
        }
        let m = manner(&c.ending);
        let first = (d(t.first_delay), d(t.first_delay) + d(t.first_in));
        let s0 = first.1 + d(t.first_hold);
        let slide = (s0, s0 + d(t.slide));
        let (rise_start, rise) = (s0 + d(t.rise_delay), d(t.rise));
        let stagger = if n > 2 { d(t.stagger).min((rise * 0.4).max(0.5) / (n - 2) as f64) } else { 0.0 };
        let rise_end = if n > 1 { slide.1.max(rise_start + stagger * n.saturating_sub(2) as f64 + rise) } else { s0 };
        let g0 = rise_end + d(t.read);
        let gather = if c.ending != Ending::Plain { (g0, g0 + d(t.gather)) } else { NEVER };
        let c0 = gather.1 + d(t.drop);
        let forms = !matches!(c.ending, Ending::Plain | Ending::Drop);
        let form = if forms { (c0, c0 + d(t.form) * m.form) } else { NEVER };
        let release = d(t.show) * m.show
            + match c.ending {
                Ending::Drop => c0,
                Ending::Plain => g0,
                _ => form.1,
            };
        let out = d(t.out);
        Timeline { dim: (0.0, d(t.dim)), motes: (0.15, 1.6), first, slide, rise_start, rise, stagger, gather, form, release, out, end: release + out }
    }
}

/// Colours that go with an ending.
struct Palette {
    text: u32,
    shape: u32,
    glow: u32,
    ring: u32,
    tint: u32,
    dim: f32,
}

fn palette(e: &Ending) -> Palette {
    let usual = Palette { text: 0xf6faff, shape: 0xadd9ff, glow: 0x6ba8ff, ring: 0xb8dbff, tint: 0x040916, dim: 0.78 };
    match e {
        Ending::Bloom => Palette { text: 0xfff7fa, shape: 0xffc6d9, glow: 0xf0588c, ring: 0xffd3e2, tint: 0x14060f, ..usual },
        Ending::Nova => Palette { text: 0xfffaf0, shape: 0xffe3ae, glow: 0xff9838, ring: 0xffd596, tint: 0x0b0609, dim: 0.84, ..usual },
        Ending::Ripple => Palette { text: 0xf2fffd, shape: 0x9ce9e4, glow: 0x33b3c4, ring: 0xb2f8ee, tint: 0x02131a, ..usual },
        Ending::Planet => Palette { text: 0xfbf8ff, shape: 0xffd2a1, glow: 0x8f6cff, ring: 0xd2c2ff, tint: 0x070414, dim: 0.86, ..usual },
        Ending::Ink => Palette { text: 0x1a1d23, shape: 0x171b22, glow: 0x5d6f82, ring: 0xfffdf6, tint: 0xf0ebe0, dim: 0.95 },
        _ => usual,
    }
}

/// Colour of the particles on a dark veil and on a light one, and how many there are of them for
/// each flake of snow.
fn mote(p: &Particles) -> (u32, u32, f64) {
    match p {
        Particles::None => (0, 0, 0.0),
        Particles::Snow => (0xedf5ff, 0x9aa6b8, 1.0),
        Particles::Petals => (0xffbdd2, 0xe0758f, 0.30),
        Particles::Rain => (0xb4d2ff, 0x5c6a80, 1.0),
        Particles::Embers => (0xff8a3c, 0xc8432a, 0.80),
        Particles::Fireflies => (0xd9ff73, 0x7f9a35, 0.26),
        Particles::Stars => (0xffffff, 0x3a4152, 0.85),
        Particles::Own(o) => (0xffffff, 0x4a5262, if o.look == ParticleLook::Dot { 0.6 } else { 0.28 }),
    }
}

/// Exactly `IUniforms` in the shader. Everything is a vec4, so there is no padding.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(super) struct Uniforms {
    /// Width, height, pixels per logical pixel, size of the font in pixels.
    res: [f32; 4],
    /// Veil, radius of the ring, its light, alpha of the particles.
    veil: [f32; 4],
    /// Particles: time, size, wind, how much the ring pushes them.
    pub motes: [f32; 4],
    /// How much the drop pulls, time of the splinters, arms, letters.
    bits: [f32; 4],
    /// Reach of the bridges between letters, whether they flow, how much of a drop it is, its radius.
    a: [f32; 4],
    /// Two ways the drop swings, how much of a snowflake it is, and how soft that is.
    b: [f32; 4],
    /// Length of the arms, their angle, how liquid it is, alpha.
    c: [f32; 4],
    /// Eroded, glow, scale, half the width that is drawn in pixels.
    d: [f32; 4],
    /// Three pairs of branches, half the height that is drawn.
    branch: [f32; 4],
    /// Size of a cell in the texture, alpha of everything, whether the target is sRGB.
    cell: [f32; 4],
    /// `grow`, `time`, `leave`, and how thick the liquid is.
    form: [f32; 4],
    /// How much of the way from the drop to the shape, whether the veil is light, seconds since the
    /// drop hit the water, how much of the shape's own colour.
    look: [f32; 4],
    /// Size of the font in pixels as far as the ending is concerned, and room for more.
    large: [f32; 4],
    text: [f32; 4],
    ice: [f32; 4],
    glow: [f32; 4],
    ring: [f32; 4],
    pub mote: [f32; 4],
    tint: [f32; 4],
    /// x, y, scale, alpha.
    letters: [[f32; 4]; MAX],
    /// Where the cell is, and how blurred the letter is.
    origin: [[f32; 4]; MAX],
}

/// What there is to draw.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Plan {
    pub motes: u32,
    pub mark: bool,
    pub bits: u32,
    pub water: bool,
}

/// What a picture depends on besides the time.
pub(super) struct Scene<'a> {
    pub intro: &'a Intro,
    pub timeline: &'a Timeline,
    pub word: &'a Word,
    /// The user wants less motion.
    pub calm: bool,
    /// Of the window in pixels, and pixels per logical pixel.
    pub size: (u32, u32),
    pub scale: f32,
    pub opacity: f32,
    pub srgb: bool,
    /// The interface has never been seen, so it does not get dark, it is.
    pub veiled: bool,
}

fn clamp01(x: f64) -> f64 {
    x.clamp(0.0, 1.0)
}
fn seg(t: f64, (a, b): Span) -> f64 {
    clamp01((t - a) / (b - a))
}
fn smooth(a: f64, b: f64, x: f64) -> f64 {
    let x = clamp01((x - a) / (b - a));
    x * x * (3.0 - 2.0 * x)
}
fn mix(a: f64, b: f64, k: f64) -> f64 {
    a + (b - a) * k
}
fn out_cubic(x: f64) -> f64 {
    1.0 - (1.0 - x).powi(3)
}
fn in_out_cubic(x: f64) -> f64 {
    if x < 0.5 { 4.0 * x * x * x } else { 1.0 - (-2.0 * x + 2.0).powi(3) / 2.0 }
}
fn in_back(x: f64) -> f64 {
    1.9 * x * x * x - 0.9 * x * x
}

fn v3(own: Option<Color>, usual: u32) -> [f32; 4] {
    let c = own.unwrap_or(Color::hex(usual));
    [c.r, c.g, c.b, 1.0]
}
/// Colour of the veil, and how much it covers.
pub(super) fn veil(c: &Intro) -> ([f32; 4], f32) {
    let colors = palette(&c.ending);
    (v3(c.tint, colors.tint), c.dim.unwrap_or(colors.dim).clamp(0.0, 1.0))
}

/// Everything at the moment `t`.
pub(super) fn at(t: f64, s: &Scene) -> (Uniforms, Plan) {
    let (tl, c, word) = (s.timeline, s.intro, s.word);
    let m = manner(&c.ending);
    let colors = palette(&c.ending);
    let (w, h) = (s.size.0 as f64, s.size.1 as f64);
    let px = s.scale.max(0.1) as f64;
    let size = c.size.max(1.0) as f64;
    let em = (w * c.fit.clamp(0.02, 2.0) as f64 / word.width as f64).min(h * 0.30 * (size / 230.0).max(1.0)).min(size * px);

    let large = if m.painted { em.max((h * 0.30).min(w * 0.30).min(size * px)) } else { em };

    let (tint, dim) = veil(c);
    let mut dim = dim as f64 * if s.veiled { 1.0 } else { smooth(tl.dim.0, tl.dim.1, t) };
    let mut motes = smooth(tl.motes.0, tl.motes.1, t);
    let (mut r, mut ring, mut push, mut pull, mut bits) = (-1.0, 0.0, 0.0, 0.0, -1.0);
    let (mut k, mut fuse, mut morph, mut rad, mut a2, mut a3) = (0.0, 0.0, 0.0, 0.36, 0.0, 0.0);
    let (mut cry, mut kf, mut arm, mut rot, mut mat) = (0.0, 0.09, 0.0, 0.0, 0.0);
    let (mut fade, mut erode, mut glow, mut scale, mut branch) = (1.0, 0.0, if s.veiled { 0.10 * smooth(0.0, 0.5, t) } else { 0.10 }, 1.0, [0.0f64; 3]);
    let (mut grow, mut leave, mut thick, mut blend, mut wet, mut own) = (0.0, 0.0, None, 0.0, 0.0, 0.0);
    let mut letters = [[0.0f32; 4]; MAX];
    let mut origin = [[0.0f32; 4]; MAX];
    let cell = (1.0 / word.cols as f32, 1.0 / word.rows as f32);

    let u = seg(t, tl.gather);
    // They open a little to gather strength, then rush to the middle.
    let spread = 1.0 - in_back(u);
    let shrink = 1.0 - 0.42 * smooth(0.35, 1.0, u);
    for (i, l) in word.letters.iter().enumerate() {
        let lx = l.x as f64;
        let (x, y, alpha, soft);
        if s.calm {
            (x, y, soft) = (lx, 0.0, 0.0);
            alpha = smooth(0.2, 0.8, t) * (1.0 - smooth(1.7, 2.2, t));
        } else if i == 0 {
            let f = seg(t, tl.first);
            (x, y) = (lx * in_out_cubic(seg(t, tl.slide)), 0.0);
            (alpha, soft) = (smooth(0.0, 1.0, f), 0.10 * (1.0 - out_cubic(f)));
        } else {
            let start = tl.rise_start + tl.stagger * (i - 1) as f64;
            let f = seg(t, (start, start + tl.rise));
            (x, y) = (lx, c.rise_from as f64 * (1.0 - out_cubic(f)));
            (alpha, soft) = (smooth(0.0, 0.45, f), 0.06 * (1.0 - out_cubic(f)));
        }
        letters[i] = [(x * spread) as f32, y as f32, shrink as f32, alpha as f32];
        origin[i] = [(l.cell % word.cols) as f32 * cell.0, (l.cell / word.cols) as f32 * cell.1, soft as f32, 0.0];
    }

    if s.calm {
        dim *= 1.0 - smooth(1.8, 2.4, t);
        motes = 0.0;
    } else {
        if u > 0.0 {
            fuse = 1.0;
            // Goes on after they have met.
            let g = (t - tl.gather.0) / (tl.gather.1 - tl.gather.0);
            k = 0.045 * smooth(0.3, 0.7, u) + 0.075 * smooth(0.7, 1.0, u);
            // They become a drop once they lie on top of each other.
            morph = smooth(0.87, 1.12, g);
            mat = smooth(0.62, 1.0, u);
            pull = smooth(0.0, 0.9, u);
            glow = 0.10 + 0.32 * smooth(0.4, 1.0, u);
            // The drop swings from the impact.
            let since = (t - tl.gather.1).max(0.0);
            a2 = 0.42 * (-5.2 * since).exp() * (16.0 * since).cos();
            a3 = 0.06 * (-4.0 * since).exp() * (25.0 * since).sin();
        }
        let v = seg(t, tl.form);
        if v > 0.0 {
            pull = 1.0 - smooth(0.0, 0.6, v);
            if m.painted {
                // The letters of a long name are small, but what they turn into is not.
                scale = mix(1.0, large / em, in_out_cubic(v));
                grow = v * v * (3.0 - 2.0 * v);
                blend = smooth(0.0, 0.5, v);
                if m.liquid {
                    thick = Some(mix(0.36, 0.055, smooth(0.30, 0.55, v)));
                } else {
                    own = smooth(0.04, 0.38, v);
                    mat = 1.0 - own;
                }
                wet = t - mix(tl.form.0, tl.form.1, 0.41);
            } else {
                let g = out_cubic(v);
                cry = smooth(0.0, 0.45, v);
                mat = 1.0 - smooth(0.1, 0.6, v);
                rad = mix(0.36, 0.085, in_out_cubic(clamp01(v * 1.5)));
                arm = 0.84 * g;
                kf = mix(0.10, 0.012, smooth(0.1, 0.8, v));
                branch = [0.22, 0.38, 0.52].map(|b| out_cubic(seg(v, (b, b + 0.45))));
                rot = 0.55 * (1.0 - g);
            }
        }
        let e = (t - tl.release) * 1.7 / tl.out;
        if e > 0.0 {
            // On a very wide window the ring has to reach the corners as well.
            r = out_cubic(seg(e, (0.0, 1.25))) * 1.75 * ((w / h).hypot(1.0) / 2.5).max(1.0);
            ring = 1.0 - smooth(0.25, 0.95, e);
            push = 1.0 - smooth(0.5, 1.5, e);
            leave = clamp01(e / 1.7);
            if m.leaves {
                fade = 1.0 - smooth(0.80, 0.98, leave);
            } else {
                scale *= 1.0 + if c.ending == Ending::Plain { 0.14 } else { 0.55 } * out_cubic(seg(e, (0.0, 0.6)));
                erode = 0.034 * smooth(0.0, 0.5, e);
                fade = 1.0 - smooth(0.08, 0.5, e);
            }
            glow *= 1.0 - smooth(0.0, 0.22, e);
            rot = -0.12 * out_cubic(seg(e, (0.0, 0.6)));
            bits = if c.ending == Ending::Plain { -1.0 } else { e };
            motes = 1.0 - smooth(0.7, 1.65, e);
            dim *= 1.0 - smooth(1.0, 1.4, e);
        }
    }

    let near = (
        ((word.width as f64 / 2.0 * 1.06 + 0.4).max(1.7) * em).ceil(),
        ((c.rise_from.abs() as f64 + 0.85).max(2.4) * em).ceil(),
    );
    // Shapes may have light around them that goes further.
    let half = if grow > 0.0 { (w, h) } else { near };
    let f = |v: [f64; 4]| v.map(|x| x as f32);
    let light = Color::rgb(tint[0], tint[1], tint[2]).luminance() > 0.35;
    let (on_dark, on_light, dense) = mote(&c.particles);
    // Pictures have colours of their own.
    let picture = matches!(&c.particles, Particles::Own(o) if matches!(o.look, ParticleLook::Image(_)));
    let time = t - if tl.form.0 < 1e8 { tl.form.0 } else { t };
    // A splinter of an icon or a picture may come from anywhere.
    let arms = if matches!(&c.ending, Ending::Own(_)) { 24.0 } else { c.arms.clamp(2, 64) as f64 };
    let uniforms = Uniforms {
        res: f([w, h, px, em]),
        veil: f([dim, r, ring, motes]),
        motes: f([(t + 3.0) * c.particle_speed as f64, c.particle_size as f64, c.wind as f64, push]),
        bits: f([pull, bits, arms, word.letters.len() as f64]),
        a: f([k, fuse, morph, rad]),
        b: f([a2, a3, cry, kf]),
        c: f([arm, rot, mat, fade]),
        d: f([erode, glow * c.glow_strength as f64, scale, half.0]),
        branch: f([branch[0], branch[1], branch[2], half.1]),
        cell: [cell.0, cell.1, s.opacity, s.srgb as u32 as f32],
        form: f([grow, time.max(0.0), leave, thick.unwrap_or(rad)]),
        look: f([blend, light as u32 as f64, wet, own]),
        large: f([large, 0.0, 0.0, 0.0]),
        text: v3(c.color, colors.text),
        ice: v3(c.shape_color, colors.shape),
        glow: v3(c.glow, colors.glow),
        ring: v3(c.ring, colors.ring),
        mote: v3(c.particle_color, if light && !picture { on_light } else { on_dark }),
        tint,
        letters,
        origin,
    };
    let area = w * h / (px * px);
    let amount = c.amount.max(0.0) as f64 * dense;
    let count = if motes > 0.0 { ((area / 1700.0).clamp(220.0, 900.0) * amount).round().min(SEEDS as f64) as u32 } else { 0 };
    let water = c.ending == Ending::Ripple && wet > 0.0 && leave < 0.96;
    (uniforms, Plan { motes: count, mark: fade > 0.0, bits: if bits > 0.0 { m.bits } else { 0 }, water })
}

/// The same numbers in every run, so the snow is always the same.
pub(super) fn seeds() -> Vec<f32> {
    let mut s = 7u32;
    (0..SEEDS * 4)
        .map(|_| {
            s = s.wrapping_add(0x6D2B_79F5);
            let mut t = (s ^ s >> 15).wrapping_mul(1 | s);
            t ^= t.wrapping_add((t ^ t >> 7).wrapping_mul(61 | t));
            (t ^ t >> 14) as f32 / 4_294_967_296.0
        })
        .collect()
}

/// The shader of an opening: what is common, its ending and its particles. If a part of it comes from the
/// app, also the lines before that.
pub(super) fn shader(c: &Intro) -> (String, Option<usize>) {
    let mut own = None;
    let mut parts = vec![include_str!("main.wgsl")];
    // Without the colours and the light that an app leaves out, there are the usual ones.
    let has = |src: &str, name: &str| src.split("fn ").skip(1).any(|f| f.trim_start().strip_prefix(name).is_some_and(|r| r.trim_start().starts_with('(')));
    const COLOR: &str = include_str!("endings/default_color.wgsl");
    const LIGHT: &str = include_str!("endings/default_light.wgsl");
    const BITS: &str = include_str!("endings/default_bits.wgsl");
    const PAINTED: &str = include_str!("endings/painted.wgsl");
    const PICTURE: &str = include_str!("endings/picture.wgsl");
    match &c.ending {
        Ending::Snowflake | Ending::Drop | Ending::Plain => parts.push(include_str!("endings/snowflake.wgsl")),
        Ending::Bloom => parts.extend([PAINTED, LIGHT, BITS, include_str!("endings/bloom.wgsl")]),
        Ending::Nova => parts.extend([PAINTED, include_str!("endings/nova.wgsl")]),
        Ending::Ripple => parts.extend([PAINTED, include_str!("endings/ripple.wgsl")]),
        Ending::Planet => parts.extend([PAINTED, include_str!("endings/planet.wgsl")]),
        Ending::Ink => parts.extend([PAINTED, include_str!("endings/ink.wgsl")]),
        Ending::Own(o) => match &o.0 {
            OwnShape::Icon(_) => parts.extend([PAINTED, LIGHT, BITS, PICTURE, COLOR]),
            OwnShape::Image(_) => parts.extend([PAINTED, LIGHT, BITS, PICTURE, include_str!("endings/picture_color.wgsl")]),
            OwnShape::Shader(src) => {
                parts.extend([PAINTED, BITS]);
                if !has(src, "color") {
                    parts.push(COLOR);
                }
                if !has(src, "light") {
                    parts.push(LIGHT);
                }
                own = Some(parts.iter().map(|p| p.lines().count() + p.ends_with('\n') as usize).sum());
                parts.push(src);
            }
        },
    }
    parts.push(match &c.particles {
        Particles::None | Particles::Snow => include_str!("particles/snow.wgsl"),
        Particles::Petals => include_str!("particles/petals.wgsl"),
        Particles::Rain => include_str!("particles/rain.wgsl"),
        Particles::Embers => include_str!("particles/embers.wgsl"),
        Particles::Fireflies => include_str!("particles/fireflies.wgsl"),
        Particles::Stars => include_str!("particles/stars.wgsl"),
        Particles::Own(o) if o.look == ParticleLook::Dot => include_str!("particles/dots.wgsl"),
        Particles::Own(_) => include_str!("particles/own.wgsl"),
    });
    (parts.join("\n"), own)
}
