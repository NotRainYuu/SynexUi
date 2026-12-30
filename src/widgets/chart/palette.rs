//! Colours for data series.

use crate::color::{Color, linear_to_srgb, srgb_to_linear};
use crate::theme::Theme;

/// Eight colours for data series that belong together.
///
/// The first one is the accent colour, made lighter or darker where it needs to be
/// to stand out from the glass. The others follow in an order in which neighbours can
/// be told apart by colour-blind people too; there is one such order for every
/// accent. Dark and light themes have their own shades.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ChartPalette(pub [Color; 8]);

/// Hue (OKLCH degrees), shade on dark glass, shade on light glass.
const FAMILIES: [(f32, Color, Color); 8] = [
    (255.0, Color::hex(0x5AA3FF), Color::hex(0x0072DD)), // blue
    (55.0, Color::hex(0xFF9645), Color::hex(0xE07400)),  // orange
    (190.0, Color::hex(0x4FE4DC), Color::hex(0x00A19B)), // teal
    (90.0, Color::hex(0xFFD24B), Color::hex(0xCFA508)),  // yellow
    (352.0, Color::hex(0xF971B3), Color::hex(0xD92D8E)), // pink
    (148.0, Color::hex(0x4BD76D), Color::hex(0x008935)), // green
    (298.0, Color::hex(0xA477F4), Color::hex(0x7529CE)), // violet
    (25.0, Color::hex(0xF4514F), Color::hex(0xD01C29)),  // red
];

/// For an accent from each family, the order that keeps neighbours furthest apart
/// under protanopia, deuteranopia and normal vision, in both themes.
const ORDERS: [[usize; 8]; 8] = [
    [0, 1, 2, 3, 4, 5, 6, 7],
    [1, 2, 6, 3, 4, 5, 0, 7],
    [2, 1, 6, 3, 4, 5, 0, 7],
    [3, 2, 6, 1, 4, 5, 0, 7],
    [4, 3, 0, 5, 6, 1, 2, 7],
    [5, 0, 4, 3, 7, 2, 1, 6],
    [6, 1, 2, 3, 4, 5, 0, 7],
    [7, 0, 3, 6, 2, 1, 4, 5],
];

impl ChartPalette {
    /// Use your own colours, in the order in which series get them.
    pub fn new(colors: [Color; 8]) -> Self {
        ChartPalette(colors)
    }
    /// The palette that goes with a theme.
    pub fn from_theme(t: &Theme) -> Self {
        ChartPalette::with_accent(t.accent, t.dark)
    }
    /// `dark` is 1 for dark glass and 0 for light glass.
    pub fn with_accent(accent: Color, dark: f32) -> Self {
        let (l, c, h) = to_oklch(accent);
        // A grey accent has no hue; treat it like the usual blue.
        let h = if c < 0.03 { 255.0 } else { h };
        let apart = |a: f32| ((a - h + 540.0).rem_euclid(360.0) - 180.0).abs();
        let family = (0..8).min_by(|a, b| apart(FAMILIES[*a].0).total_cmp(&apart(FAMILIES[*b].0))).unwrap_or(0);
        let shade = |lo: f32, hi: f32| from_oklch(l.clamp(lo, hi), c, h);
        let first = shade(0.50, 0.62).lerp(shade(0.68, 0.86), dark);
        ChartPalette(ORDERS[family].map(|i| if i == family { first } else { FAMILIES[i].2.lerp(FAMILIES[i].1, dark) }))
    }
    /// Colour of the series at `i`. After eight they repeat in a different shade.
    pub fn color(&self, i: usize) -> Color {
        let c = self.0[i % 8];
        match (i / 8) % 3 {
            0 => c,
            1 => c.lerp(Color::WHITE, 0.45),
            _ => c.lerp(Color::BLACK, 0.40),
        }
    }
}

fn to_oklch(c: Color) -> (f32, f32, f32) {
    let [r, g, b] = [c.r, c.g, c.b].map(|v| srgb_to_linear(v.clamp(0.0, 1.0)));
    let l = (0.412_221_47 * r + 0.536_332_54 * g + 0.051_445_995 * b).cbrt();
    let m = (0.211_903_5 * r + 0.680_699_5 * g + 0.107_396_96 * b).cbrt();
    let s = (0.088_302_46 * r + 0.281_718_85 * g + 0.629_978_7 * b).cbrt();
    let a = 1.977_998_5 * l - 2.428_592_2 * m + 0.450_593_7 * s;
    let bb = 0.025_904_037 * l + 0.782_771_77 * m - 0.808_675_77 * s;
    (0.210_454_26 * l + 0.793_617_8 * m - 0.004_072_047 * s, a.hypot(bb), bb.atan2(a).to_degrees())
}

/// Reduces the chroma until the colour can be shown.
fn from_oklch(l: f32, c: f32, h: f32) -> Color {
    let (sin, cos) = h.to_radians().sin_cos();
    let linear = |c: f32| {
        let (a, b) = (c * cos, c * sin);
        let x = (l + 0.396_337_78 * a + 0.215_803_76 * b).powi(3);
        let y = (l - 0.105_561_346 * a - 0.063_854_17 * b).powi(3);
        let z = (l - 0.089_484_18 * a - 1.291_485_5 * b).powi(3);
        [
            4.076_741_7 * x - 3.307_711_6 * y + 0.230_969_94 * z,
            -1.268_438 * x + 2.609_757_4 * y - 0.341_319_4 * z,
            -0.004_196_086 * x - 0.703_418_6 * y + 1.707_614_7 * z,
        ]
    };
    let fits = |v: &[f32; 3]| v.iter().all(|v| (-1.0e-3..=1.001).contains(v));
    let (mut lo, mut hi) = (0.0, c);
    if !fits(&linear(c)) {
        for _ in 0..14 {
            let mid = (lo + hi) * 0.5;
            if fits(&linear(mid)) { lo = mid } else { hi = mid }
        }
    } else {
        lo = c;
    }
    let [r, g, b] = linear(lo).map(|v| linear_to_srgb(v.clamp(0.0, 1.0)));
    Color::rgb(r, g, b)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Distance in OKLab times 100, as seen with a colour vision deficiency
    /// (Machado, Oliveira and Fernandes 2009, severity 1).
    fn distance(a: Color, b: Color, m: &[[f32; 3]; 3]) -> f32 {
        let see = |c: Color| {
            let v = [c.r, c.g, c.b].map(srgb_to_linear);
            let [r, g, b] = m.map(|k| linear_to_srgb((k[0] * v[0] + k[1] * v[1] + k[2] * v[2]).clamp(0.0, 1.0)));
            let (l, c, h) = to_oklch(Color::rgb(r, g, b));
            [l, c * h.to_radians().cos(), c * h.to_radians().sin()]
        };
        let (a, b) = (see(a), see(b));
        100.0 * ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
    }

    const NORMAL: [[f32; 3]; 3] = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
    const PROTAN: [[f32; 3]; 3] = [[0.152286, 1.052583, -0.204868], [0.114503, 0.786281, 0.099216], [-0.003882, -0.048116, 1.051998]];
    const DEUTAN: [[f32; 3]; 3] = [[0.367322, 0.860646, -0.227968], [0.280085, 0.672501, 0.047413], [-0.011820, 0.042940, 0.968881]];

    #[test]
    fn neighbours_differ_for_everyone_with_any_accent() {
        let mut bad = Vec::new();
        for hue in (0..360).step_by(10) {
            for (l, c) in [(0.45, 0.2), (0.62, 0.2), (0.8, 0.12), (0.6, 0.0)] {
                for dark in [0.0, 1.0] {
                    let p = ChartPalette::with_accent(from_oklch(l, c, hue as f32), dark).0;
                    for w in p.windows(2) {
                        let (n, cvd) = (distance(w[0], w[1], &NORMAL), distance(w[0], w[1], &PROTAN).min(distance(w[0], w[1], &DEUTAN)));
                        if !(n > 14.0 && cvd > 7.0) {
                            bad.push(format!("accent {hue} l {l} c {c} dark {dark}: {} {} {n:.1} {cvd:.1}", w[0].to_hex(), w[1].to_hex()));
                        }
                    }
                }
            }
        }
        assert!(bad.is_empty(), "{}", bad.join("\n"));
    }

    #[test]
    fn oklch_round_trip() {
        for c in [0x0A84FF, 0xFF9F0A, 0x30D158, 0x808080] {
            let c = Color::hex(c);
            let (l, k, h) = to_oklch(c);
            assert_eq!(from_oklch(l, k, h).to_hex(), c.to_hex());
        }
    }

    #[test]
    fn more_than_eight_series_get_new_shades() {
        let p = ChartPalette::from_theme(&Theme::dark(Theme::DEFAULT_ACCENT));
        assert_ne!(p.color(0), p.color(8));
        assert_ne!(p.color(8), p.color(16));
        p.color(usize::MAX);
    }
}
