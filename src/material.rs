//! What surfaces are made of: liquid, frosted, clear or coloured glass, a clean and very cheap
//! one, plain colours and gradients.
//!
//! ```no_run
//! # use synex_ui::prelude::*;
//! # fn demo(ui: &mut Ui) {
//! // Everything:
//! ui.set_material(Material::FROSTED);
//! // One part of the interface:
//! ui.with_material(Material::BLACK, |ui| ui.panel(|ui| ui.button("Dark glass")));
//! // One widget:
//! Button::new("Plain").material(Color::hex(0x2A2E37)).show(ui);
//! # }
//! ```

use crate::color::{Color, Fill};
use crate::geom::lerp;
use crate::theme::{Body, Glass, Scheme, Theme};

/// What surfaces are made of. Take one of the constants, or [`solid`](Material::solid),
/// [`gradient`](Material::gradient) or [`tinted`](Material::tinted), and change what you like.
///
/// It sets the glass of panels, cards, controls and overlays so that they go together and can
/// be told from each other, and picks light or dark text where the material asks for it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Material {
    base: Base,
    tint: Option<Color>,
    blur: f32,
    bend: f32,
    rim: f32,
    glow: f32,
    shadow: f32,
    grain: Option<f32>,
    scheme: Option<Scheme>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Base {
    Liquid,
    Frosted,
    Clear,
    Clean,
    Fill(Fill),
    Glass(Glass),
}

impl Default for Material {
    fn default() -> Self {
        Material::LIQUID
    }
}

impl Material {
    const fn of(base: Base) -> Material {
        Material { base, tint: None, blur: 1.0, bend: 1.0, rim: 1.0, glow: 1.0, shadow: 1.0, grain: None, scheme: None }
    }
    /// Thick glass that bends what is behind it. This is what the library looks like by itself.
    pub const LIQUID: Material = Material::of(Base::Liquid);
    /// Frosted glass: even and soft, with a fine grain, and without bending.
    pub const FROSTED: Material = Material::of(Base::Frosted);
    /// Clear glass, all but invisible except for its bent rim. Best over calm wallpapers.
    pub const CLEAR: Material = Material::of(Base::Clear);
    /// Black glass with light text, whatever is behind it.
    pub const BLACK: Material = Material { tint: Some(Color::rgba(0.0, 0.0, 0.0, 0.64)), scheme: Some(Scheme::Dark), ..Material::LIQUID };
    /// White glass with dark text, whatever is behind it.
    pub const WHITE: Material = Material { tint: Some(Color::rgba(1.0, 1.0, 1.0, 0.70)), scheme: Some(Scheme::Light), ..Material::LIQUID };
    /// A clean sheet with a soft sheen and a fine bright line around it. It does not look at what
    /// is behind, so it costs next to nothing: no blurring, and no memory for it.
    pub const CLEAN: Material = Material::of(Base::Clean);

    /// A plain colour. Cards and controls are a little lighter or darker, so that they show.
    pub const fn solid(c: Color) -> Material {
        Material::of(Base::Fill(Fill::Solid(c)))
    }
    /// A gradient; `angle` in radians: 0 runs left to right, `PI / 2` runs top to bottom.
    pub const fn gradient(from: Color, to: Color, angle: f32) -> Material {
        Material::of(Base::Fill(Fill::Linear { from, to, angle }))
    }
    /// Liquid glass in your own colour, as strong as its alpha says. A colour without
    /// transparency counts as half strong, or it would not be glass.
    pub const fn tinted(c: Color) -> Material {
        Material { tint: Some(c), ..Material::LIQUID }
    }
    /// Your own glass on every surface, thinner on small ones.
    pub const fn glass(g: Glass) -> Material {
        Material::of(Base::Glass(g))
    }

    /// Colour it, as in [`tinted`](Material::tinted): `Material::FROSTED.tint(..)`.
    pub const fn tint(mut self, c: Color) -> Self {
        self.tint = Some(c);
        self.scheme = None;
        self
    }
    /// Blur more (above 1) or less.
    pub const fn blur(mut self, times: f32) -> Self {
        self.blur = times;
        self
    }
    /// Bend what is behind more (above 1) or less.
    pub const fn refraction(mut self, times: f32) -> Self {
        self.bend = times;
        self
    }
    /// A brighter (above 1) or fainter edge; 0 for none.
    pub const fn rim(mut self, times: f32) -> Self {
        self.rim = times;
        self
    }
    /// More or less light on the surface; 0 for none.
    pub const fn glow(mut self, times: f32) -> Self {
        self.glow = times;
        self
    }
    /// Deeper or fainter shadows; 0 for none.
    pub const fn shadow(mut self, times: f32) -> Self {
        self.shadow = times;
        self
    }
    /// Strength of the grain, 0..=1. Frosted glass has a little of it by itself.
    pub const fn grain(mut self, v: f32) -> Self {
        self.grain = Some(v);
        self
    }
    /// Light or dark text on it. By itself, a material with a strong colour of its own takes what
    /// can be read on it, and the others follow the rest of the interface.
    pub const fn scheme(mut self, s: Scheme) -> Self {
        self.scheme = Some(s);
        self
    }

    /// Whether it does without what is behind it, and with that without any blurring.
    pub fn is_plain(&self) -> bool {
        match self.base {
            Base::Clean | Base::Fill(_) => true,
            Base::Glass(g) => g.is_fill(),
            _ => false,
        }
    }

    /// Whether the text on it is light, if it decides that itself.
    pub(crate) fn dark(&self) -> Option<bool> {
        self.dark_on(None)
    }

    /// The same where the colour behind it is known: violet glass on a white panel is so light
    /// that white words could hardly be read on it.
    pub(crate) fn dark_on(&self, behind: Option<Color>) -> Option<bool> {
        match self.scheme {
            Some(Scheme::Dark) => return Some(true),
            Some(Scheme::Light) => return Some(false),
            Some(Scheme::Auto) => return None,
            None => {}
        }
        let own = self.own(behind.unwrap_or(BEHIND))?;
        // The one that reads better at the worse of the two ends.
        let worst = |ink: Color| own.map(|c| ink.contrast(c)).into_iter().fold(f32::MAX, f32::min);
        Some(worst(Color::WHITE) >= worst(Color::rgb(0.04, 0.045, 0.07)))
    }

    /// The colours of a panel, if they are strong enough to be known whatever is behind it.
    fn own(&self, behind: Color) -> Option<[Color; 2]> {
        let strong = |f: Fill| f.ends().iter().all(|c| c.a >= 0.5).then(|| f.ends().map(|c| c.over(behind)));
        let tint = self.tint.map(|c| c.with_alpha(strength(c)));
        match self.base {
            Base::Fill(f) => strong(tint.map_or(f, |c| Fill::from(c).over(f))),
            Base::Glass(g) => strong(Fill::from(tint.unwrap_or(g.tint)).over(g.body.fill().unwrap_or(Color::TRANSPARENT.into()))),
            _ => strong(tint?.into()),
        }
    }

    /// Put it on a theme that is entirely light or entirely dark.
    /// What comes closest where nobody knows what is behind.
    pub(crate) fn unseeing(self) -> Material {
        if self.is_plain() {
            return self;
        }
        Material { base: Base::Clean, tint: self.tint.map(|c| c.with_alpha(c.a.max(0.78))), ..self }
    }

    pub(crate) fn dress(&self, mut t: Theme) -> Theme {
        if *self == Material::LIQUID {
            return t;
        }
        let dark = t.is_dark();
        // White on dark, all but black on light.
        let ink = |a: f32| if dark { Color::white(a) } else { Color::rgba(0.05, 0.06, 0.10, a) };
        let pick = |d: f32, l: f32| if dark { d } else { l };
        let flat = |g: Glass, blur: f32, rim: f32| Glass { blur, refraction: 0.0, dispersion: 0.0, bezel: g.bezel.min(10.0), rim, ..g };
        match self.base {
            Base::Liquid => {}
            Base::Frosted => {
                let veil = |a: f32| if dark { Color::rgba(0.075, 0.08, 0.10, a) } else { Color::white(a) };
                t.glass_panel = Glass { tint: veil(pick(0.46, 0.54)), saturation: 1.6, glow: 0.3, grain: 0.35, ..flat(t.glass_panel, 28.0, 0.42) };
                t.glass_overlay = Glass { tint: veil(pick(0.62, 0.72)), saturation: 1.6, glow: 0.3, grain: 0.35, ..flat(t.glass_overlay, 34.0, 0.46) };
                t.glass_card = flat(t.glass_card, 9.0, 0.36);
                t.glass_control = flat(t.glass_control, 9.0, 0.5);
            }
            Base::Clear => {
                t.glass_panel = Glass { blur: 0.6, dispersion: 0.5, tint: if dark { Color::black(0.10) } else { Color::white(0.14) }, saturation: 1.1, brightness: 0.0, legibility: 0.6, ..t.glass_panel };
                t.glass_overlay = Glass { blur: 7.0, tint: if dark { Color::black(0.34) } else { Color::white(0.40) }, saturation: 1.2, legibility: 1.0, ..t.glass_overlay };
                t.glass_card = Glass { blur: 0.4, tint: Color::white(pick(0.03, 0.16)), legibility: 0.2, ..t.glass_card };
                t.glass_control = Glass { blur: 0.4, tint: Color::white(pick(0.08, 0.26)), legibility: 0.3, ..t.glass_control };
            }
            Base::Clean => {
                let c = self.tint.map(|c| c.with_alpha(1.0)).unwrap_or(if dark { Color::rgb(0.075, 0.08, 0.10) } else { Color::rgb(0.955, 0.96, 0.975) });
                // Coloured, it says itself how much it lets through.
                let a = self.tint.map_or(pick(0.76, 0.78), |c| if c.a >= 1.0 { 0.78 } else { c.a });
                let sheet = |a: f32| Fill::vertical(c.with_alpha(a), c.darken(pick(0.42, 0.03)).with_alpha((a + 0.10).min(1.0)));
                let on = |f: Fill, g: Glass, rim: f32, glow: f32| Glass { rim, glow, shadow: g.shadow, shadow_blur: g.shadow_blur, shadow_y: g.shadow_y, ..Glass::from(f) };
                t.glass_panel = on(sheet(a), t.glass_panel, 1.0, 0.9);
                t.glass_overlay = on(sheet(a.max(0.93)), t.glass_overlay, 1.0, 1.0);
                t.glass_card = on(Color::white(pick(0.0, 0.30)).into(), t.glass_card, 0.85, 0.85).no_shadow();
                t.glass_control = on(Color::white(pick(0.06, 0.46)).into(), t.glass_control, 0.95, 1.0).shadow(pick(0.12, 0.07), 8.0, 2.0);
            }
            Base::Fill(f) => {
                let on = |f: Fill, g: Glass, rim: f32| Glass { rim, shadow: g.shadow * 0.85, shadow_blur: g.shadow_blur, shadow_y: g.shadow_y, ..Glass::from(f) };
                let raised = f.map(|c| ink(pick(0.045, 0.0)).over(c).with_alpha(if c.a >= 1.0 { 1.0 } else { c.a.max(0.93) }));
                t.glass_panel = on(f, t.glass_panel, 0.35);
                t.glass_overlay = on(raised, t.glass_overlay, 0.45);
                t.glass_card = on(ink(pick(0.055, 0.045)).into(), t.glass_card, 0.25).no_shadow();
                t.glass_control = on(ink(pick(0.11, 0.08)).into(), t.glass_control, 0.30).no_shadow();
            }
            Base::Glass(g) => {
                let on = |o: Glass| Glass { shadow: o.shadow, shadow_blur: o.shadow_blur, shadow_y: o.shadow_y, ..g };
                // Small things would be nothing but rim otherwise.
                let small = |o: Glass| {
                    let k = (o.bezel / g.bezel.max(0.01)).min(1.0);
                    let quiet = if g.is_fill() { Body::Fill(o.tint.into()) } else { Body::Glass };
                    Glass { bezel: g.bezel * k, refraction: g.refraction * k, blur: g.blur.min(o.blur.max(5.0)), tint: if g.is_fill() { Color::TRANSPARENT } else { o.tint }, body: quiet, grain: 0.0, ..on(o) }
                };
                (t.glass_card, t.glass_control) = (small(t.glass_card), small(t.glass_control));
                // What floats above other things must hide more of them.
                let over = on(t.glass_overlay);
                t.glass_overlay = match g.body {
                    Body::Fill(f) => Glass { body: Body::Fill(f.map(|c| c.with_alpha(c.a.max(0.93)))), ..over },
                    _ => Glass { tint: if g.tint.a >= 0.5 { g.tint } else { g.tint.over(t.glass_overlay.tint) }, ..over },
                };
                t.glass_panel = on(t.glass_panel);
            }
        }
        if let (Some(c), false) = (self.tint, self.base == Base::Clean) {
            let a = strength(c);
            t.glass_panel.tint = c.with_alpha(a);
            t.glass_overlay.tint = c.darken(pick(0.12, 0.0)).with_alpha((a + 0.14).min(a.max(0.92)));
            // Buttons also stand alone on the wallpaper, and there they are of the same glass.
            // Black needs more light on it than a colour, to be seen on black.
            let lift = if dark { lerp(0.20, 0.13, (c.luminance() * 4.0).min(1.0)) } else { 0.35 };
            t.glass_control.tint = c.lighten(lift).with_alpha((a * 0.86).min(0.7));
        }
        for g in [&mut t.glass_panel, &mut t.glass_card, &mut t.glass_control, &mut t.glass_overlay] {
            g.blur *= times(self.blur);
            g.refraction *= times(self.bend);
            g.dispersion *= times(self.bend).min(1.0);
            g.rim *= times(self.rim);
            g.glow *= times(self.glow);
            g.shadow = (g.shadow * times(self.shadow)).min(1.0);
        }
        if let Some(v) = self.grain {
            let v = if v.is_finite() { v.clamp(0.0, 1.0) } else { 0.0 };
            (t.glass_panel.grain, t.glass_overlay.grain) = (v, v);
        }
        if let Some(ends) = self.own(BEHIND).filter(|_| self.dark() == Some(dark)) {
            self.adjust_words(&mut t, ends);
        }
        t
    }

    /// Make sure that words can be read on the colours of a panel, and that the accent colour
    /// does not vanish in them.
    fn adjust_words(&self, t: &mut Theme, ends: [Color; 2]) {
        let reads = |ink: Color| ends.map(|c| ink.over(c).contrast(c)).into_iter().fold(f32::MAX, f32::min);
        for (ink, need) in [(&mut t.text_secondary, 4.5), (&mut t.text_tertiary, 3.0)] {
            while ink.a < 1.0 && reads(*ink) < need {
                ink.a = (ink.a + 0.02).min(1.0);
            }
        }
        // The end on which coloured words are harder to read.
        let [a, b] = ends;
        t.surface = Some(if (a.luminance() > b.luminance()) == t.is_dark() { a } else { b });
        let near = |c: Color| ends.iter().any(|s| c.contrast(*s) < 1.35);
        if near(t.accent) {
            let away = |i: i32| if t.is_dark() { t.accent.lighten(i as f32 * 0.05) } else { t.accent.darken(i as f32 * 0.05) };
            let c = (1..=20).map(away).find(|c| !near(*c)).unwrap_or(away(20));
            (t.accent, t.on_accent, t.focus, t.selection) = (c, c.on_color(), c, c.with_alpha(t.selection.a));
        }
    }
}

/// Half way between the darkest and the brightest thing that glass lets through.
const BEHIND: Color = Color::rgb(0.42, 0.42, 0.42);

/// How much of what is behind a tint covers.
fn strength(c: Color) -> f32 {
    if c.a >= 1.0 { 0.5 } else { c.a }
}
fn times(k: f32) -> f32 {
    if k.is_finite() { k.clamp(0.0, 20.0) } else { 1.0 }
}

impl From<Color> for Material {
    fn from(c: Color) -> Self {
        Material::solid(c)
    }
}
impl From<Fill> for Material {
    fn from(f: Fill) -> Self {
        Material::of(Base::Fill(f))
    }
}
impl From<Glass> for Material {
    fn from(g: Glass) -> Self {
        Material::glass(g)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ends() -> [Theme; 2] {
        [Theme::dark(Theme::DEFAULT_ACCENT), Theme::light(Theme::DEFAULT_ACCENT)]
    }

    #[test]
    fn liquid_changes_nothing() {
        for t in ends() {
            assert_eq!(Material::LIQUID.dress(t.clone()), t);
        }
        assert_eq!(Material::default(), Material::LIQUID);
    }

    #[test]
    fn each_picks_text_that_can_be_read() {
        assert_eq!(Material::BLACK.dark(), Some(true));
        assert_eq!(Material::WHITE.dark(), Some(false));
        for m in [Material::LIQUID, Material::FROSTED, Material::CLEAR, Material::CLEAN, Material::tinted(Color::hex(0xFF0000).with_alpha(0.3))] {
            assert_eq!(m.dark(), None);
        }
        assert_eq!(Material::from(Color::hex(0x101418)).dark(), Some(true));
        assert_eq!(Material::from(Color::hex(0xF4F5F7)).dark(), Some(false));
        assert_eq!(Material::from(Color::hex(0x101418)).scheme(Scheme::Light).dark(), Some(false));
        // Whatever the colour, all three kinds of text can be read on it.
        for h in 0..12 {
            for (s, v) in [(0.9, 0.9), (0.6, 0.5), (0.3, 0.7), (0.8, 0.25), (0.0, h as f32 / 11.0)] {
                let c = Color::from_hsv(h as f32 * 30.0, s, v);
                let m = Material::solid(c);
                let dark = m.dark().unwrap();
                let t = m.dress(if dark { ends()[0].clone() } else { ends()[1].clone() });
                let on = |ink: Color| ink.over(c).contrast(c);
                assert!(on(t.text) >= 4.2, "{c:?} {}", on(t.text));
                assert!(on(t.text_secondary) >= 4.1 && on(t.text_tertiary) >= 2.95, "{c:?}");
                assert!(t.accent.contrast(c) >= 1.3, "{c:?}");
            }
        }
    }

    #[test]
    fn surfaces_can_be_told_apart() {
        let all = [Material::FROSTED, Material::CLEAR, Material::BLACK, Material::WHITE, Material::CLEAN, Color::hex(0x202226).into(), Color::WHITE.into()];
        for m in all {
            for t in ends() {
                let t = m.dress(t);
                assert_ne!(t.glass_panel, t.glass_control);
                assert_ne!(t.glass_panel, t.glass_card);
                assert!(t.glass_overlay.tint.a <= 1.0 && t.glass_control.tint.a <= 1.0);
            }
        }
        // The plain ones never ask for what is behind them.
        for m in [Material::CLEAN, Color::hex(0x202226).into(), Fill::vertical(Color::BLACK, Color::WHITE).into()] {
            assert!(m.is_plain());
            for t in ends() {
                let t = m.dress(t);
                assert!([t.glass_panel, t.glass_card, t.glass_control, t.glass_overlay].iter().all(Glass::is_fill));
            }
        }
    }

    #[test]
    fn odd_numbers_do_no_harm() {
        let m = Material::FROSTED.blur(f32::NAN).rim(f32::INFINITY).shadow(-3.0).grain(f32::NAN).glow(1e30);
        for t in ends() {
            let g = m.dress(t).glass_panel;
            assert!([g.blur, g.rim, g.shadow, g.grain, g.glow].iter().all(|v| v.is_finite() && *v >= 0.0), "{g:?}");
        }
    }
}
