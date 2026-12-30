//! Look and feel: colours, type scale, metrics and glass materials.

use crate::color::{Color, Fill};
use crate::geom::{Radii, lerp};
use crate::text::TextStyle;

/// What a surface shows inside its outline.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Body {
    /// What is behind it, bent and blurred.
    #[default]
    Glass,
    /// The same with a colour or a gradient laid over it, as strong as its alpha says.
    Wash(Fill),
    /// This colour or gradient instead. Nothing behind it is bent or blurred, which makes it by
    /// far the cheapest; where it is translucent, what is behind shows through as it is.
    Fill(Fill),
}

impl Body {
    /// The colours laid on, if any.
    pub fn fill(self) -> Option<Fill> {
        match self {
            Body::Glass => None,
            Body::Wash(f) | Body::Fill(f) => Some(f),
        }
    }
    fn lerp(self, o: Body, t: f32) -> Body {
        if t <= 0.0 || self == o {
            return self;
        }
        if t >= 1.0 {
            return o;
        }
        match (self, o) {
            (Body::Fill(a), Body::Fill(b)) => Body::Fill(a.lerp(b, t)),
            // On the way from or to glass the colours lie over it.
            _ => Body::Wash(match (self.fill(), o.fill()) {
                (Some(a), Some(b)) => a.lerp(b, t),
                (None, Some(b)) => b.fade(t),
                (Some(a), None) => a.fade(1.0 - t),
                (None, None) => return Body::Glass,
            }),
        }
    }
}

/// The material of one surface. [`Material`](crate::material::Material) sets those of all.
///
/// Lengths are logical pixels. Every glass surface samples what was already drawn
/// below it, bends it near the rim like a thick lens, blurs it, tints it, and adds
/// a lit edge and a soft shadow.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Glass {
    /// Blur radius of the backdrop. 0 is perfectly clear.
    pub blur: f32,
    /// How far the rim bends the backdrop. Negative values bend outwards.
    pub refraction: f32,
    /// Width of the curved rim.
    pub bezel: f32,
    /// Colour fringing at the rim, 0..=1.
    pub dispersion: f32,
    /// Colour laid over the backdrop; its alpha is the strength.
    pub tint: Color,
    /// 1 keeps the backdrop's saturation, higher is more vivid.
    pub saturation: f32,
    /// Added to the backdrop's brightness, -1..=1.
    pub brightness: f32,
    /// Strength of the lit edge. On a [`Body::Fill`] it is a fine line, brightest at the top.
    /// Use 0 where you draw a line of your own around it: where both meet in a round corner,
    /// the light shows through between the pixels of the line, like beads.
    pub rim: f32,
    /// Strength of the soft light just inside the rim. On a [`Body::Fill`] it lies over the
    /// whole surface and fades downwards.
    pub glow: f32,
    /// Shadow opacity, blur radius and downward offset.
    pub shadow: f32,
    pub shadow_blur: f32,
    pub shadow_y: f32,
    /// How firmly extreme brightness is held back so that text stays readable,
    /// 0..=1: bright areas get darker in dark mode, dark ones lighter in light mode.
    pub legibility: f32,
    /// Strength of the fine grain of frosted glass, 0..=1.
    pub grain: f32,
    /// What it shows: what is behind it, or colours of its own.
    pub body: Body,
}

impl Glass {
    /// Nearly transparent: the wallpaper stays sharp and only the rim bends it.
    pub const CLEAR: Glass = Glass {
        blur: 1.5,
        refraction: 70.0,
        bezel: 34.0,
        dispersion: 0.5,
        tint: Color::white(0.04),
        saturation: 1.15,
        brightness: 0.02,
        rim: 1.0,
        glow: 0.5,
        shadow: 0.22,
        shadow_blur: 28.0,
        shadow_y: 10.0,
        legibility: 0.35,
        grain: 0.0,
        body: Body::Glass,
    };

    /// A plain surface in one colour, without glass, light or shadow. Add what you like, for
    /// example [`rim`](Glass::rim) for a fine line around it.
    pub const fn solid(c: Color) -> Glass {
        Glass {
            blur: 0.0,
            refraction: 0.0,
            bezel: 1.0,
            dispersion: 0.0,
            tint: Color::TRANSPARENT,
            saturation: 1.0,
            brightness: 0.0,
            rim: 0.0,
            glow: 0.0,
            shadow: 0.0,
            shadow_blur: 0.0,
            shadow_y: 0.0,
            legibility: 0.0,
            grain: 0.0,
            body: Body::Fill(Fill::Solid(c)),
        }
    }

    /// Show a colour or a gradient instead of what is behind.
    pub fn fill(mut self, f: impl Into<Fill>) -> Self {
        self.body = Body::Fill(f.into());
        self
    }
    /// Lay a colour or a gradient over what shows through.
    pub fn wash(mut self, f: impl Into<Fill>) -> Self {
        self.body = Body::Wash(f.into());
        self
    }
    /// Whether it does without what is behind it.
    pub fn is_fill(&self) -> bool {
        matches!(self.body, Body::Fill(_))
    }
    pub fn tint(mut self, c: Color) -> Self {
        self.tint = c;
        self
    }
    pub fn blur(mut self, v: f32) -> Self {
        self.blur = v;
        self
    }
    pub fn refraction(mut self, v: f32) -> Self {
        self.refraction = v;
        self
    }
    pub fn bezel(mut self, v: f32) -> Self {
        self.bezel = v;
        self
    }
    pub fn dispersion(mut self, v: f32) -> Self {
        self.dispersion = v;
        self
    }
    pub fn saturation(mut self, v: f32) -> Self {
        self.saturation = v;
        self
    }
    pub fn brightness(mut self, v: f32) -> Self {
        self.brightness = v;
        self
    }
    pub fn grain(mut self, v: f32) -> Self {
        self.grain = v;
        self
    }
    pub fn rim(mut self, v: f32) -> Self {
        self.rim = v;
        self
    }
    pub fn glow(mut self, v: f32) -> Self {
        self.glow = v;
        self
    }
    /// Shadow opacity, blur radius and downward offset.
    pub fn shadow(mut self, alpha: f32, blur: f32, y: f32) -> Self {
        (self.shadow, self.shadow_blur, self.shadow_y) = (alpha, blur, y);
        self
    }
    pub fn legibility(mut self, v: f32) -> Self {
        self.legibility = v;
        self
    }
    pub fn no_shadow(self) -> Self {
        self.shadow(0.0, 0.0, 0.0)
    }

    pub fn lerp(&self, o: &Glass, t: f32) -> Glass {
        let m = |a, b| lerp(a, b, t);
        Glass {
            blur: m(self.blur, o.blur),
            refraction: m(self.refraction, o.refraction),
            bezel: m(self.bezel, o.bezel),
            dispersion: m(self.dispersion, o.dispersion),
            tint: self.tint.lerp(o.tint, t),
            saturation: m(self.saturation, o.saturation),
            brightness: m(self.brightness, o.brightness),
            rim: m(self.rim, o.rim),
            glow: m(self.glow, o.glow),
            shadow: m(self.shadow, o.shadow),
            shadow_blur: m(self.shadow_blur, o.shadow_blur),
            shadow_y: m(self.shadow_y, o.shadow_y),
            legibility: m(self.legibility, o.legibility),
            grain: m(self.grain, o.grain),
            body: self.body.lerp(o.body, t),
        }
    }
    /// The same for something that slides over words and pictures, like the lens of a picker:
    /// they have to stay visible below it, whatever it is made of.
    pub(crate) fn see_through(mut self) -> Glass {
        if let Body::Fill(f) = self.body {
            self.body = Body::Fill(f.map(|c| c.with_alpha(c.a.min(0.14))));
        }
        self.tint.a = self.tint.a.min(0.46);
        self
    }
}
impl From<Color> for Glass {
    fn from(c: Color) -> Self {
        Glass::solid(c)
    }
}
impl From<Fill> for Glass {
    fn from(f: Fill) -> Self {
        Glass::solid(Color::TRANSPARENT).fill(f)
    }
}

/// Which colour scheme to use.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Scheme {
    /// Follow the wallpaper: light text on dark images, dark text on bright ones.
    #[default]
    Auto,
    Light,
    Dark,
}

/// Glass quality, for weaker graphics hardware.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Quality {
    /// Every glass surface refracts what is below it.
    #[default]
    High,
    /// Panels and larger overlays refract. Glass less than 64 pixels high or wide that lies on
    /// other glass or in an overlay is drawn flat.
    Balanced,
}

/// On the way from light to dark, panels are about here so dark that white text reads better.
const DARK_FROM: f32 = 0.58;

#[derive(Clone, Debug, PartialEq)]
pub struct Theme {
    /// 1 for dark, 0 for light, in between while switching.
    pub dark: f32,

    pub accent: Color,
    /// Text and icons on top of the accent colour.
    pub on_accent: Color,
    pub danger: Color,
    pub warning: Color,
    pub success: Color,

    pub text: Color,
    pub text_secondary: Color,
    pub text_tertiary: Color,

    /// Quiet fill for controls inside a panel, and its hover and pressed states.
    pub fill: Color,
    pub fill_hover: Color,
    pub fill_pressed: Color,
    /// Recessed areas: tracks, wells, text fields.
    pub well: Color,
    pub separator: Color,
    pub outline: Color,
    pub focus: Color,
    pub selection: Color,

    /// Large surfaces: panels and sidebars.
    pub glass_panel: Glass,
    /// Surfaces inside a panel: cards and groups.
    pub glass_card: Glass,
    /// Small controls: buttons, thumbs, switches.
    pub glass_control: Glass,
    /// Menus, dialogs and everything floating on top.
    pub glass_overlay: Glass,
    /// The knobs of switches and sliders. `None` for the white drops that turn into lenses when
    /// they are held.
    pub glass_knob: Option<Glass>,
    /// The colour of panels, where their material has one of its own.
    pub surface: Option<Color>,

    pub radius_sm: f32,
    pub radius_md: f32,
    pub radius_lg: f32,
    pub radius_xl: f32,
    /// Height of a normal control.
    pub control_height: f32,
    /// Corners of buttons, choices and other controls that are fully round while this is `None`.
    pub control_radius: Option<f32>,
    /// How large everything is compared to the design, see [`Theme::scaled`]. Widgets use it for
    /// what has no field of its own: icons, padding and rows.
    pub scale: f32,
    /// How much a dialog dims and blurs what is behind it: 1 is as designed, 0 not at all.
    pub backdrop: f32,
    /// How much of a disabled widget can still be seen, 0..=1.
    pub disabled_opacity: f32,

    pub caption: TextStyle,
    pub body: TextStyle,
    pub body_strong: TextStyle,
    pub title3: TextStyle,
    pub title2: TextStyle,
    pub title1: TextStyle,
    pub large_title: TextStyle,
    pub mono: TextStyle,
}

impl Theme {
    pub const DEFAULT_ACCENT: Color = Color::hex(0x0A84FF);

    pub fn dark(accent: Color) -> Theme {
        let panel = Glass {
            blur: 13.0,
            refraction: 78.0,
            bezel: 38.0,
            dispersion: 0.4,
            tint: Color::rgba(0.05, 0.055, 0.075, 0.38),
            saturation: 1.45,
            brightness: -0.02,
            rim: 0.95,
            glow: 0.42,
            shadow: 0.34,
            shadow_blur: 44.0,
            shadow_y: 18.0,
            legibility: 1.0,
            grain: 0.0,
            body: Body::Glass,
        };
        Theme {
            dark: 1.0,
            accent,
            on_accent: accent.on_color(),
            danger: Color::hex(0xFF453A),
            warning: Color::hex(0xFF9F0A),
            success: Color::hex(0x30D158),
            text: Color::white(0.96),
            text_secondary: Color::white(0.80),
            text_tertiary: Color::white(0.58),
            fill: Color::white(0.10),
            fill_hover: Color::white(0.16),
            fill_pressed: Color::white(0.22),
            well: Color::black(0.24),
            separator: Color::white(0.12),
            outline: Color::white(0.18),
            focus: accent.lighten(0.25),
            selection: accent.with_alpha(0.45),
            glass_panel: panel,
            glass_card: Glass {
                blur: 6.0,
                refraction: 30.0,
                bezel: 18.0,
                dispersion: 0.3,
                tint: Color::white(0.06),
                saturation: 1.15,
                brightness: -0.02,
                rim: 0.7,
                glow: 0.3,
                shadow: 0.16,
                shadow_blur: 18.0,
                shadow_y: 6.0,
                legibility: 0.35,
                grain: 0.0,
                body: Body::Glass,
            },
            glass_control: Glass {
                blur: 3.0,
                refraction: 20.0,
                bezel: 13.0,
                dispersion: 0.4,
                tint: Color::white(0.13),
                saturation: 1.2,
                brightness: 0.03,
                rim: 0.95,
                glow: 0.4,
                shadow: 0.2,
                shadow_blur: 10.0,
                shadow_y: 3.0,
                legibility: 0.5,
                grain: 0.0,
                body: Body::Glass,
            },
            glass_overlay: Glass {
                blur: 20.0,
                refraction: 56.0,
                bezel: 28.0,
                tint: Color::rgba(0.07, 0.075, 0.1, 0.56),
                shadow: 0.42,
                shadow_blur: 52.0,
                shadow_y: 22.0,
                ..panel
            },
            glass_knob: None,
            surface: None,
            radius_sm: 8.0,
            radius_md: 14.0,
            radius_lg: 20.0,
            radius_xl: 28.0,
            control_height: 36.0,
            control_radius: None,
            scale: 1.0,
            backdrop: 1.0,
            disabled_opacity: 0.45,
            caption: TextStyle::new(12.0, 400),
            body: TextStyle::new(14.0, 400),
            body_strong: TextStyle::new(14.0, 600),
            title3: TextStyle::new(17.0, 600).line_height(1.3),
            title2: TextStyle::new(22.0, 650).line_height(1.25),
            title1: TextStyle::new(28.0, 700).line_height(1.2).letter_spacing(-0.01),
            large_title: TextStyle::new(40.0, 700).line_height(1.12).letter_spacing(-0.02),
            mono: TextStyle::new(13.0, 400).mono().line_height(1.5),
        }
    }

    pub fn light(accent: Color) -> Theme {
        let d = Theme::dark(accent);
        Theme {
            dark: 0.0,
            danger: Color::hex(0xE0332A),
            warning: Color::hex(0xC96F00),
            success: Color::hex(0x1E9E43),
            text: Color::rgba(0.04, 0.045, 0.07, 0.94),
            text_secondary: Color::rgba(0.04, 0.045, 0.07, 0.68),
            text_tertiary: Color::rgba(0.04, 0.045, 0.07, 0.50),
            fill: Color::rgba(0.05, 0.06, 0.1, 0.07),
            fill_hover: Color::rgba(0.05, 0.06, 0.1, 0.11),
            fill_pressed: Color::rgba(0.05, 0.06, 0.1, 0.17),
            well: Color::rgba(0.05, 0.06, 0.1, 0.10),
            separator: Color::rgba(0.05, 0.06, 0.1, 0.12),
            outline: Color::rgba(0.05, 0.06, 0.1, 0.16),
            focus: accent,
            selection: accent.with_alpha(0.30),
            glass_panel: Glass {
                tint: Color::white(0.42),
                brightness: 0.06,
                rim: 1.0,
                glow: 0.6,
                shadow: 0.17,
                ..d.glass_panel
            },
            glass_card: Glass { tint: Color::white(0.30), brightness: 0.0, glow: 0.5, shadow: 0.08, ..d.glass_card },
            glass_control: Glass {
                tint: Color::white(0.46),
                brightness: 0.05,
                glow: 0.6,
                shadow: 0.13,
                ..d.glass_control
            },
            glass_overlay: Glass {
                tint: Color::white(0.62),
                brightness: 0.06,
                rim: 1.0,
                glow: 0.6,
                shadow: 0.22,
                ..d.glass_overlay
            },
            ..d
        }
    }

    /// A colour such as [`danger`](Theme::danger) made readable as words or small icons on
    /// glass: lighter in dark mode, darker in light mode.
    pub fn ink(&self, c: Color) -> Color {
        // Panels over a bright picture in dark mode, and over a dusky one in light mode.
        let dark = self.is_dark();
        let glass = self.surface.unwrap_or(if dark { Color::rgb(0.33, 0.33, 0.33) } else { Color::rgb(0.70, 0.70, 0.70) });
        let mix = |i: i32| if dark { c.lighten(i as f32 / 20.0) } else { c.darken(i as f32 / 20.0) };
        (0..20).map(mix).find(|c| c.contrast(glass) >= 4.5).unwrap_or(mix(20))
    }

    /// Blend two themes; used to fade between light and dark.
    pub fn lerp(a: &Theme, b: &Theme, t: f32) -> Theme {
        if t <= 0.0 {
            return a.clone();
        }
        if t >= 1.0 {
            return b.clone();
        }
        let dark = lerp(a.dark, b.dark, t);
        // Words turn all but at once. On the way of the glass they would be as grey as it is.
        let ink = if a.dark == b.dark {
            t
        } else {
            let k = ((dark - DARK_FROM) / 0.08 + 0.5).clamp(0.0, 1.0);
            if a.dark < b.dark { k } else { 1.0 - k }
        };
        macro_rules! mix {
            ($($c:ident),* ; $($g:ident),*) => {
                Theme {
                    dark,
                    text: a.text.lerp(b.text, ink),
                    text_secondary: a.text_secondary.lerp(b.text_secondary, ink),
                    text_tertiary: a.text_tertiary.lerp(b.text_tertiary, ink),
                    $($c: a.$c.lerp(b.$c, t),)*
                    $($g: a.$g.lerp(&b.$g, t),)*
                    glass_knob: a.glass_knob.zip(b.glass_knob).map(|(a, b)| a.lerp(&b, t)).or(b.glass_knob),
                    ..b.clone()
                }
            };
        }
        mix!(accent, on_accent, danger, warning, success, fill, fill_hover,
             fill_pressed, well, separator, outline, focus, selection;
             glass_panel, glass_card, glass_control, glass_overlay)
    }

    /// Make all glass clearer (towards 0) or milkier (towards 1). 0.5 is as designed.
    pub fn glass_density(mut self, d: f32) -> Theme {
        let k = if d.is_finite() { (d.clamp(0.0, 1.0) - 0.5) * 2.0 } else { 0.0 };
        if k == 0.0 {
            return self;
        }
        for (g, most) in [
            (&mut self.glass_panel, 0.93),
            (&mut self.glass_overlay, 0.96),
            // On top of the others, so these only need to stay visible.
            (&mut self.glass_card, 0.0),
            (&mut self.glass_control, 0.0),
        ] {
            if let Body::Fill(f) = g.body {
                // Only what is translucent on purpose gets clearer or milkier.
                if most > 0.0 {
                    let a = |c: Color| if c.a >= 1.0 { c.a } else if k < 0.0 { c.a * (1.0 + 0.6 * k) } else { lerp(c.a, 1.0, k) };
                    g.body = Body::Fill(f.map(|c| c.with_alpha(a(c))));
                }
                continue;
            }
            let a = g.tint.a;
            if k < 0.0 {
                g.tint.a = a * (1.0 + 0.85 * k);
                g.blur *= 1.0 + 0.85 * k;
                g.saturation = lerp(g.saturation, 1.1, -k);
            } else {
                g.tint.a = lerp(a, f32::max(most, (a * 1.4).min(0.9)), k);
                g.blur *= 1.0 + 0.8 * k;
            }
        }
        self
    }

    pub fn is_dark(&self) -> bool {
        self.dark > DARK_FROM
    }
    /// Corners of controls: fully round, or as [`control_radius`](Theme::control_radius) says.
    pub fn control_corners(&self) -> Radii {
        self.control_radius.map_or(Radii::PILL, Radii::all)
    }
    /// The colour for words on something of this material.
    pub fn text_on(&self, g: &Glass) -> Color {
        // Whatever covers what is below it decides by itself.
        let own = match g.body {
            Body::Fill(f) | Body::Wash(f) => {
                let [a, b] = f.ends();
                Some(a.lerp(b, 0.5)).filter(|c| c.a > 0.5)
            }
            Body::Glass => None,
        };
        Some(g.tint).filter(|c| c.a > 0.5).or(own).map_or(self.text, Color::on_color)
    }

    /// Glass for headings that lie on what scrolls below them.
    pub(crate) fn glass_heading(&self) -> Glass {
        let o = self.glass_overlay;
        let g = if o.is_fill() { Glass { body: o.body, tint: o.tint, ..self.glass_card } } else { Glass { tint: o.tint.fade(0.85), ..self.glass_card } };
        g.blur(12.0).shadow(g.shadow, 12.0, 3.0)
    }
    /// Glass for something small that floats above others of its kind, like a dragged row.
    pub(crate) fn glass_lifted(&self) -> Glass {
        // A control of a plain colour is made to lie on a panel, and shows everything below it.
        let o = self.glass_overlay;
        if o.is_fill() { Glass { body: o.body, tint: o.tint, ..self.glass_control } } else { self.glass_control }
    }

    /// Change the materials of all surfaces at once.
    pub fn map_glass(mut self, f: impl Fn(Glass) -> Glass) -> Theme {
        for g in [&mut self.glass_panel, &mut self.glass_card, &mut self.glass_control, &mut self.glass_overlay] {
            *g = f(*g);
        }
        self
    }

    /// A scale that a program has set by hand and that nothing could be drawn at does no harm.
    pub(crate) fn checked(mut self) -> Theme {
        self.scale = if self.scale.is_finite() { self.scale.clamp(0.1, 20.0) } else { 1.0 };
        self
    }
    /// Everything larger or smaller: text, controls, icons, their padding and corners. 1 is as
    /// designed; about 0.85 suits dense tools.
    pub fn scaled(mut self, k: f32) -> Theme {
        let k = if k.is_finite() { k.clamp(0.4, 4.0) } else { 1.0 };
        for v in [&mut self.radius_sm, &mut self.radius_md, &mut self.radius_lg, &mut self.radius_xl, &mut self.control_height] {
            *v *= k;
        }
        self.control_radius = self.control_radius.map(|r| r * k);
        for s in [
            &mut self.caption,
            &mut self.body,
            &mut self.body_strong,
            &mut self.title3,
            &mut self.title2,
            &mut self.title1,
            &mut self.large_title,
            &mut self.mono,
        ] {
            s.size *= k;
        }
        self.scale *= k;
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn glass_density_goes_both_ways() {
        let t = Theme::dark(Theme::DEFAULT_ACCENT);
        let tint = |d: f32| t.clone().glass_density(d).glass_panel.tint.a;
        assert_eq!(t.clone().glass_density(0.5), t);
        assert_eq!(t.clone().glass_density(f32::NAN), t);
        assert!(tint(0.0) < tint(0.5) && tint(0.5) < tint(1.0) && tint(9.0) <= 1.0);
    }

    #[test]
    fn lerp_hits_both_ends() {
        let (a, b) = (Theme::dark(Theme::DEFAULT_ACCENT), Theme::light(Theme::DEFAULT_ACCENT));
        assert_eq!(Theme::lerp(&a, &b, 0.0), a);
        assert_eq!(Theme::lerp(&a, &b, 1.0), b);
        assert!((Theme::lerp(&a, &b, 0.5).dark - 0.5).abs() < 1e-6);
    }
}
