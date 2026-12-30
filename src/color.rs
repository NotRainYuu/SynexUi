//! Colours: sRGB-encoded, straight alpha, components in 0..=1.

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Color {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

impl Color {
    pub const TRANSPARENT: Color = Color::rgba(0.0, 0.0, 0.0, 0.0);
    pub const WHITE: Color = Color::rgb(1.0, 1.0, 1.0);
    pub const BLACK: Color = Color::rgb(0.0, 0.0, 0.0);

    pub const fn rgb(r: f32, g: f32, b: f32) -> Self {
        Color { r, g, b, a: 1.0 }
    }
    pub const fn rgba(r: f32, g: f32, b: f32, a: f32) -> Self {
        Color { r, g, b, a }
    }
    /// `Color::hex(0x0A84FF)`
    pub const fn hex(v: u32) -> Self {
        Color::rgb(
            ((v >> 16) & 0xff) as f32 / 255.0,
            ((v >> 8) & 0xff) as f32 / 255.0,
            (v & 0xff) as f32 / 255.0,
        )
    }
    pub const fn white(a: f32) -> Self {
        Color::rgba(1.0, 1.0, 1.0, a)
    }
    pub const fn black(a: f32) -> Self {
        Color::rgba(0.0, 0.0, 0.0, a)
    }
    /// Parses `#rgb`, `#rrggbb` and `#rrggbbaa`; the `#` is optional.
    pub fn parse_hex(s: &str) -> Option<Self> {
        let s = s.trim().trim_start_matches('#');
        if !s.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        let v = u32::from_str_radix(s, 16).ok()?;
        match s.len() {
            3 => {
                let c = |sh: u32| ((v >> sh) & 0xf) as f32 / 15.0;
                Some(Color::rgb(c(8), c(4), c(0)))
            }
            6 => Some(Color::hex(v)),
            8 => Some(Color::hex(v >> 8).with_alpha((v & 0xff) as f32 / 255.0)),
            _ => None,
        }
    }
    /// `#RRGGBB`, plus `AA` when not opaque.
    pub fn to_hex(self) -> String {
        let [r, g, b, a] = self.to_u8();
        if a == 255 { format!("#{r:02X}{g:02X}{b:02X}") } else { format!("#{r:02X}{g:02X}{b:02X}{a:02X}") }
    }
    pub fn to_u8(self) -> [u8; 4] {
        [self.r, self.g, self.b, self.a].map(|c| (c.clamp(0.0, 1.0) * 255.0).round() as u8)
    }
    pub const fn to_array(self) -> [f32; 4] {
        [self.r, self.g, self.b, self.a]
    }
    pub const fn with_alpha(self, a: f32) -> Self {
        Color { a, ..self }
    }
    /// Multiply the current alpha.
    pub fn fade(self, k: f32) -> Self {
        Color { a: self.a * k, ..self }
    }
    pub fn lerp(self, o: Color, t: f32) -> Color {
        let m = |a: f32, b: f32| a + (b - a) * t;
        Color::rgba(m(self.r, o.r), m(self.g, o.g), m(self.b, o.b), m(self.a, o.a))
    }
    pub fn lighten(self, t: f32) -> Color {
        self.lerp(Color::WHITE.with_alpha(self.a), t)
    }
    pub fn darken(self, t: f32) -> Color {
        self.lerp(Color::BLACK.with_alpha(self.a), t)
    }
    /// Hardly anybody sees a difference.
    pub(crate) fn is_near(self, o: Color) -> bool {
        [self.r - o.r, self.g - o.g, self.b - o.b].iter().all(|d| d.abs() < 0.06)
    }
    /// WCAG relative luminance (linear light), 0 black to 1 white.
    pub fn luminance(self) -> f32 {
        0.2126 * srgb_to_linear(self.r) + 0.7152 * srgb_to_linear(self.g) + 0.0722 * srgb_to_linear(self.b)
    }
    /// WCAG contrast ratio, 1 to 21.
    pub fn contrast(self, o: Color) -> f32 {
        let (a, b) = (self.luminance(), o.luminance());
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }
    /// What it looks like on top of another colour.
    pub fn over(self, below: Color) -> Color {
        let a = self.a + below.a * (1.0 - self.a);
        if a <= 0.0 {
            return Color::TRANSPARENT;
        }
        let m = |c: f32, b: f32| (c * self.a + b * below.a * (1.0 - self.a)) / a;
        Color::rgba(m(self.r, below.r), m(self.g, below.g), m(self.b, below.b), a)
    }
    /// Black or white, whichever reads better on top of this colour. White wins
    /// close calls, which is what people expect on saturated accents.
    pub fn on_color(self) -> Color {
        if self.luminance() > 0.30 { Color::hex(0x101114) } else { Color::WHITE }
    }
    /// Hue 0..360, saturation and value 0..=1.
    pub fn from_hsv(h: f32, s: f32, v: f32) -> Color {
        let h = h.rem_euclid(360.0) / 60.0;
        let c = v * s;
        let x = c * (1.0 - (h % 2.0 - 1.0).abs());
        let m = v - c;
        let (r, g, b) = match h as u32 {
            0 => (c, x, 0.0),
            1 => (x, c, 0.0),
            2 => (0.0, c, x),
            3 => (0.0, x, c),
            4 => (x, 0.0, c),
            _ => (c, 0.0, x),
        };
        Color::rgb(r + m, g + m, b + m)
    }
    pub fn to_hsv(self) -> (f32, f32, f32) {
        let max = self.r.max(self.g).max(self.b);
        let min = self.r.min(self.g).min(self.b);
        let d = max - min;
        let h = if d < 1e-6 {
            0.0
        } else if max == self.r {
            60.0 * ((self.g - self.b) / d).rem_euclid(6.0)
        } else if max == self.g {
            60.0 * ((self.b - self.r) / d + 2.0)
        } else {
            60.0 * ((self.r - self.g) / d + 4.0)
        };
        (h, if max > 0.0 { d / max } else { 0.0 }, max)
    }
}

pub fn srgb_to_linear(c: f32) -> f32 {
    if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
}

pub fn linear_to_srgb(c: f32) -> f32 {
    if c <= 0.0031308 { c * 12.92 } else { 1.055 * c.powf(1.0 / 2.4) - 0.055 }
}

/// A solid colour or a two-stop linear gradient.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Fill {
    Solid(Color),
    /// `angle` in radians: 0 runs left to right, `PI / 2` runs top to bottom.
    Linear { from: Color, to: Color, angle: f32 },
}

impl Fill {
    pub fn vertical(from: Color, to: Color) -> Self {
        Fill::Linear { from, to, angle: std::f32::consts::FRAC_PI_2 }
    }
    pub fn horizontal(from: Color, to: Color) -> Self {
        Fill::Linear { from, to, angle: 0.0 }
    }
    /// The colours at its two ends, which are the same for a solid one.
    pub fn ends(self) -> [Color; 2] {
        match self {
            Fill::Solid(c) => [c, c],
            Fill::Linear { from, to, .. } => [from, to],
        }
    }
    /// Change both colours in the same way.
    pub fn map(self, f: impl Fn(Color) -> Color) -> Self {
        match self {
            Fill::Solid(c) => Fill::Solid(f(c)),
            Fill::Linear { from, to, angle } => Fill::Linear { from: f(from), to: f(to), angle },
        }
    }
    /// Multiply the current alpha.
    pub fn fade(self, k: f32) -> Self {
        self.map(|c| c.fade(k))
    }
    pub fn lerp(self, o: Fill, t: f32) -> Fill {
        match (self, o) {
            (Fill::Solid(a), Fill::Solid(b)) => Fill::Solid(a.lerp(b, t)),
            _ => {
                // A solid one takes the direction of the other.
                let turn = |f: Fill| if let Fill::Linear { angle, .. } = f { Some(angle) } else { None };
                let (a, b) = (turn(self).or(turn(o)).unwrap_or(0.0), turn(o).or(turn(self)).unwrap_or(0.0));
                let ([f0, t0], [f1, t1]) = (self.ends(), o.ends());
                Fill::Linear { from: f0.lerp(f1, t), to: t0.lerp(t1, t), angle: a + (b - a) * t }
            }
        }
    }
    /// What it looks like on top of another one.
    pub fn over(self, below: Fill) -> Fill {
        match (self, below) {
            (Fill::Solid(a), f) => f.map(|b| a.over(b)),
            (f, Fill::Solid(b)) => f.map(|a| a.over(b)),
            (Fill::Linear { from, to, angle }, f) => {
                let [a, b] = f.ends();
                Fill::Linear { from: from.over(a), to: to.over(b), angle }
            }
        }
    }
}
impl From<Color> for Fill {
    fn from(c: Color) -> Self {
        Fill::Solid(c)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hex_round_trip() {
        for s in ["#0A84FF", "#123456", "#FFFFFF", "#0A84FF80"] {
            assert_eq!(Color::parse_hex(s).unwrap().to_hex(), s);
        }
        assert_eq!(Color::parse_hex("fff").unwrap(), Color::WHITE);
        for bad in ["", "#12", "xyzxyz", "+12345", "#1234567890"] {
            assert!(Color::parse_hex(bad).is_none(), "{bad}");
        }
    }

    #[test]
    fn hsv_round_trip() {
        for h in (0..360).step_by(15) {
            let c = Color::from_hsv(h as f32, 0.7, 0.8);
            let (h2, s, v) = c.to_hsv();
            assert!((h2 - h as f32).abs() < 0.01, "{h} -> {h2}");
            assert!((s - 0.7).abs() < 1e-4 && (v - 0.8).abs() < 1e-4);
        }
    }

    #[test]
    fn colours_lie_on_each_other() {
        let grey = Color::white(0.5).over(Color::BLACK);
        assert_eq!(grey, Color::rgb(0.5, 0.5, 0.5));
        assert_eq!(Color::TRANSPARENT.over(Color::hex(0x123456)), Color::hex(0x123456));
        assert_eq!(Color::TRANSPARENT.over(Color::TRANSPARENT), Color::TRANSPARENT);
        assert!((Color::white(0.5).over(Color::black(0.5)).a - 0.75).abs() < 1e-6);
    }

    #[test]
    fn fills_blend() {
        let (red, blue) = (Color::hex(0xFF0000), Color::hex(0x0000FF));
        let across = Fill::horizontal(red, blue);
        assert_eq!(Fill::from(red).lerp(across, 0.0), Fill::horizontal(red, red));
        assert_eq!(Fill::from(red).lerp(across, 1.0), across);
        assert_eq!(across.fade(0.5).ends(), [red.with_alpha(0.5), blue.with_alpha(0.5)]);
        assert_eq!(Fill::from(Color::TRANSPARENT).over(across), across);
        assert_eq!(across.over(Color::BLACK.into()), across);
    }

    #[test]
    fn contrast_extremes() {
        assert!((Color::WHITE.contrast(Color::BLACK) - 21.0).abs() < 0.01);
        assert_eq!(Color::hex(0xFFD60A).on_color(), Color::hex(0x101114));
        assert_eq!(Color::hex(0x0A84FF).on_color(), Color::WHITE);
    }
}
