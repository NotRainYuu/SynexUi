//! Vector icons on a 24 x 24 grid, written as SVG path data.
//!
//! Make your own with [`Icon::stroke`] or [`Icon::fill`]:
//! `const STAR: Icon = Icon::fill("M12 2l3 7h7l-6 4 2 7-6-4-6 4 2-7-6-4h7z");`

use tiny_skia::{FillRule, LineCap, LineJoin, Paint, Path, PathBuilder, Pixmap, Stroke, Transform};

/// A single-colour icon.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Icon {
    pub(crate) stroke: &'static str,
    pub(crate) fill: &'static str,
}

impl Icon {
    /// Outlined: every sub-path of this SVG path data, on a 24 x 24 grid, is drawn as a line with
    /// round ends. It is 1.7 units wide and grows with the icon, but is never thinner than 1.25
    /// pixels.
    pub const fn stroke(d: &'static str) -> Self {
        Icon { stroke: d, fill: "" }
    }
    /// Solid.
    pub const fn fill(d: &'static str) -> Self {
        Icon { stroke: "", fill: d }
    }
    /// Outlined parts plus solid parts.
    pub const fn mixed(stroke: &'static str, fill: &'static str) -> Self {
        Icon { stroke, fill }
    }

    /// Coverage mask of `size` x `size` pixels.
    pub(crate) fn rasterize(&self, size: u32) -> Vec<u8> {
        let mut out = vec![0; (size * size) as usize];
        let Some(mut pix) = Pixmap::new(size, size) else { return out };
        let s = size as f32 / 24.0;
        let t = Transform::from_scale(s, s);
        let mut paint = Paint::default();
        paint.set_color_rgba8(255, 255, 255, 255);
        paint.anti_alias = true;
        if let Some(p) = parse_path(self.fill) {
            pix.fill_path(&p, &paint, FillRule::EvenOdd, t, None);
        }
        if let Some(p) = parse_path(self.stroke) {
            // Small icons need slightly heavier lines to stay legible.
            let width = (1.7f32).max(1.25 / s);
            let stroke = Stroke { width, line_cap: LineCap::Round, line_join: LineJoin::Round, ..Default::default() };
            pix.stroke_path(&p, &paint, &stroke, t, None);
        }
        for (o, p) in out.iter_mut().zip(pix.pixels()) {
            *o = p.alpha();
        }
        out
    }
}

/// Parse SVG path data. Stops at the first error and keeps what came before it.
pub(crate) fn parse_path(d: &str) -> Option<Path> {
    let mut lex = Lexer { s: d.as_bytes(), i: 0 };
    let mut b = PathBuilder::new();
    let (mut x, mut y) = (0.0f32, 0.0f32);
    let (mut sx, mut sy) = (0.0, 0.0);
    // Last control point, for the smooth variants of cubic and quadratic curves.
    let mut ctrl: Option<(u8, f32, f32)> = None;
    let mut cmd = 0u8;
    let mut open = false;
    'outer: loop {
        match lex.command() {
            Some(c) => cmd = c,
            None if lex.at_number() && cmd != 0 => {
                // Repeated coordinates after a move are lines.
                if cmd == b'M' {
                    cmd = b'L'
                } else if cmd == b'm' {
                    cmd = b'l'
                }
            }
            None => break,
        }
        let rel = cmd.is_ascii_lowercase();
        let (ox, oy) = if rel { (x, y) } else { (0.0, 0.0) };
        macro_rules! n {
            () => {
                match lex.number() {
                    Some(v) => v,
                    None => break 'outer,
                }
            };
        }
        let up = cmd.to_ascii_uppercase();
        if up != b'M' && up != b'Z' && !open {
            b.move_to(x, y);
            open = true;
        }
        let mut next = None;
        match up {
            b'M' => {
                (x, y) = (ox + n!(), oy + n!());
                (sx, sy) = (x, y);
                b.move_to(x, y);
                open = true;
            }
            b'L' => {
                (x, y) = (ox + n!(), oy + n!());
                b.line_to(x, y);
            }
            b'H' => {
                x = ox + n!();
                b.line_to(x, y);
            }
            b'V' => {
                y = oy + n!();
                b.line_to(x, y);
            }
            b'C' | b'S' => {
                let (x1, y1) = if up == b'C' {
                    (ox + n!(), oy + n!())
                } else {
                    match ctrl {
                        Some((b'C', cx, cy)) => (2.0 * x - cx, 2.0 * y - cy),
                        _ => (x, y),
                    }
                };
                let (x2, y2) = (ox + n!(), oy + n!());
                (x, y) = (ox + n!(), oy + n!());
                b.cubic_to(x1, y1, x2, y2, x, y);
                next = Some((b'C', x2, y2));
            }
            b'Q' | b'T' => {
                let (x1, y1) = if up == b'Q' {
                    (ox + n!(), oy + n!())
                } else {
                    match ctrl {
                        Some((b'Q', cx, cy)) => (2.0 * x - cx, 2.0 * y - cy),
                        _ => (x, y),
                    }
                };
                (x, y) = (ox + n!(), oy + n!());
                b.quad_to(x1, y1, x, y);
                next = Some((b'Q', x1, y1));
            }
            b'A' => {
                let (rx, ry, rot) = (n!(), n!(), n!());
                let (Some(large), Some(sweep)) = (lex.flag(), lex.flag()) else { break };
                let (ex, ey) = (ox + n!(), oy + n!());
                arc(&mut b, (x, y), (rx, ry), rot.to_radians(), large, sweep, (ex, ey));
                (x, y) = (ex, ey);
            }
            b'Z' => {
                if open {
                    b.close();
                }
                (x, y) = (sx, sy);
                open = false;
            }
            _ => break,
        }
        ctrl = next;
    }
    b.finish()
}

struct Lexer<'a> {
    s: &'a [u8],
    i: usize,
}

impl Lexer<'_> {
    fn skip(&mut self) {
        while self.s.get(self.i).is_some_and(|c| c.is_ascii_whitespace() || *c == b',') {
            self.i += 1;
        }
    }
    fn command(&mut self) -> Option<u8> {
        self.skip();
        let c = *self.s.get(self.i)?;
        c.is_ascii_alphabetic().then(|| {
            self.i += 1;
            c
        })
    }
    fn at_number(&mut self) -> bool {
        self.skip();
        self.s.get(self.i).is_some_and(|c| c.is_ascii_digit() || matches!(c, b'-' | b'+' | b'.'))
    }
    fn number(&mut self) -> Option<f32> {
        self.skip();
        let start = self.i;
        let (mut dot, mut digits) = (false, false);
        while let Some(&c) = self.s.get(self.i) {
            match c {
                b'+' | b'-' if self.i == start => {}
                b'.' if !dot => dot = true,
                b'0'..=b'9' => digits = true,
                _ => break,
            }
            self.i += 1;
        }
        if !digits {
            return None;
        }
        std::str::from_utf8(&self.s[start..self.i]).ok()?.parse().ok()
    }
    /// Arc flags may be written without separators: `a1 1 0 011 1`.
    fn flag(&mut self) -> Option<bool> {
        self.skip();
        let c = *self.s.get(self.i)?;
        self.i += 1;
        match c {
            b'0' => Some(false),
            b'1' => Some(true),
            _ => None,
        }
    }
}

/// Elliptical arc as cubic segments (SVG implementation notes, F.6).
fn arc(b: &mut PathBuilder, p0: (f32, f32), r: (f32, f32), phi: f32, large: bool, sweep: bool, p1: (f32, f32)) {
    let (mut rx, mut ry) = (r.0.abs(), r.1.abs());
    if p0 == p1 {
        return;
    }
    if rx < 1e-6 || ry < 1e-6 {
        b.line_to(p1.0, p1.1);
        return;
    }
    let (sp, cp) = phi.sin_cos();
    let (dx, dy) = ((p0.0 - p1.0) / 2.0, (p0.1 - p1.1) / 2.0);
    let (xp, yp) = (cp * dx + sp * dy, -sp * dx + cp * dy);
    let l = (xp / rx).powi(2) + (yp / ry).powi(2);
    if l > 1.0 {
        rx *= l.sqrt();
        ry *= l.sqrt();
    }
    let den = (rx * yp).powi(2) + (ry * xp).powi(2);
    let mut k = (((rx * ry).powi(2) - den).max(0.0) / den).sqrt();
    if large == sweep {
        k = -k;
    }
    let (cxp, cyp) = (k * rx * yp / ry, -k * ry * xp / rx);
    let cx = cp * cxp - sp * cyp + (p0.0 + p1.0) / 2.0;
    let cy = sp * cxp + cp * cyp + (p0.1 + p1.1) / 2.0;
    let a0 = ((yp - cyp) / ry).atan2((xp - cxp) / rx);
    let a1 = ((-yp - cyp) / ry).atan2((-xp - cxp) / rx);
    let mut da = a1 - a0;
    if sweep && da < 0.0 {
        da += std::f32::consts::TAU;
    } else if !sweep && da > 0.0 {
        da -= std::f32::consts::TAU;
    }
    let n = (da.abs() / std::f32::consts::FRAC_PI_2).ceil().max(1.0) as usize;
    let step = da / n as f32;
    let t = 4.0 / 3.0 * (step / 4.0).tan();
    let at = |a: f32, dx: f32, dy: f32| {
        let (s, c) = a.sin_cos();
        let (x, y) = (rx * (c + dx * -s + dy), ry * (s + dx * c));
        (cx + cp * x - sp * y, cy + sp * x + cp * y)
    };
    for i in 0..n {
        let a = a0 + step * i as f32;
        let e = a + step;
        let c1 = at(a, t, 0.0);
        let c2 = at(e, -t, 0.0);
        let p = if i + 1 == n { p1 } else { at(e, 0.0, 0.0) };
        b.cubic_to(c1.0, c1.1, c2.0, c2.1, p.0, p.1);
    }
}

macro_rules! icons {
    ($($name:ident = $icon:expr;)*) => {
        $(pub const $name: Icon = $icon;)*
        /// Every built-in icon with its name.
        pub const ALL: &[(&str, Icon)] = &[$((stringify!($name), $name)),*];
    };
}

icons! {
    CHECK = Icon::stroke("M5 12.5l4.5 4.5L19 7.5");
    MINUS = Icon::stroke("M5.5 12h13");
    PLUS = Icon::stroke("M12 5.5v13M5.5 12h13");
    CLOSE = Icon::stroke("M6.5 6.5l11 11M17.5 6.5l-11 11");
    CHEVRON_DOWN = Icon::stroke("M6.5 9.5l5.5 5.5 5.5-5.5");
    CHEVRON_UP = Icon::stroke("M6.5 14.5L12 9l5.5 5.5");
    CHEVRON_LEFT = Icon::stroke("M14.5 6.5L9 12l5.5 5.5");
    CHEVRON_RIGHT = Icon::stroke("M9.5 6.5L15 12l-5.5 5.5");
    SEARCH = Icon::stroke("M10.5 4a6.5 6.5 0 1 0 0 13a6.5 6.5 0 1 0 0-13zM15.3 15.3L20 20");
    SETTINGS = Icon::stroke("M4 7h9M17 7h3M4 17h3M11 17h9M15 5a2 2 0 1 0 0 4a2 2 0 1 0 0-4zM9 15a2 2 0 1 0 0 4a2 2 0 1 0 0-4z");
    HOME = Icon::stroke("M4 11l8-7 8 7v8a1.5 1.5 0 0 1-1.5 1.5h-13A1.5 1.5 0 0 1 4 19zM9.5 20.5V14h5v6.5");
    IMAGE = Icon::stroke("M6 4h12a2.5 2.5 0 0 1 2.5 2.5v11A2.5 2.5 0 0 1 18 20H6a2.5 2.5 0 0 1-2.5-2.5v-11A2.5 2.5 0 0 1 6 4zM4 17l5-5 4 4 2.5-2.5L20 18M15.5 7.5a1.3 1.3 0 1 0 0 2.6a1.3 1.3 0 1 0 0-2.6z");
    ARROW_UP = Icon::stroke("M12 19V5M6 11l6-6 6 6");
    ARROW_DOWN = Icon::stroke("M12 5v14M6 13l6 6 6-6");
    ARROW_LEFT = Icon::stroke("M19 12H5M11 6l-6 6 6 6");
    ARROW_RIGHT = Icon::stroke("M5 12h14M13 6l6 6-6 6");
    CHEVRONS_UP_DOWN = Icon::stroke("M8 9.5L12 5.5l4 4M8 14.5l4 4 4-4");
    CARET_DOWN = Icon::fill("M7 9.5h10l-5 6z");
    CARET_RIGHT = Icon::fill("M9.5 7v10l6-5z");
    MENU = Icon::stroke("M4 7h16M4 12h16M4 17h16");
    MORE = Icon::fill("M3.9 12a1.6 1.6 0 1 0 3.2 0a1.6 1.6 0 1 0 -3.2 0zM10.4 12a1.6 1.6 0 1 0 3.2 0a1.6 1.6 0 1 0 -3.2 0zM16.9 12a1.6 1.6 0 1 0 3.2 0a1.6 1.6 0 1 0 -3.2 0z");
    MORE_VERTICAL = Icon::fill("M10.4 5.5a1.6 1.6 0 1 0 3.2 0a1.6 1.6 0 1 0 -3.2 0zM10.4 12a1.6 1.6 0 1 0 3.2 0a1.6 1.6 0 1 0 -3.2 0zM10.4 18.5a1.6 1.6 0 1 0 3.2 0a1.6 1.6 0 1 0 -3.2 0z");
    GRIP = Icon::fill("M7.75 6.5a1.25 1.25 0 1 0 2.5 0a1.25 1.25 0 1 0 -2.5 0zM7.75 12a1.25 1.25 0 1 0 2.5 0a1.25 1.25 0 1 0 -2.5 0zM7.75 17.5a1.25 1.25 0 1 0 2.5 0a1.25 1.25 0 1 0 -2.5 0zM13.75 6.5a1.25 1.25 0 1 0 2.5 0a1.25 1.25 0 1 0 -2.5 0zM13.75 12a1.25 1.25 0 1 0 2.5 0a1.25 1.25 0 1 0 -2.5 0zM13.75 17.5a1.25 1.25 0 1 0 2.5 0a1.25 1.25 0 1 0 -2.5 0z");
    GEAR = Icon::stroke("M21.02 10.17L21.02 13.83L18.69 14.07L18.19 15.27L19.67 17.08L17.08 19.67L15.27 18.19L14.07 18.69L13.83 21.02L10.17 21.02L9.93 18.69L8.73 18.19L6.92 19.67L4.33 17.08L5.81 15.27L5.31 14.07L2.98 13.83L2.98 10.17L5.31 9.93L5.81 8.73L4.33 6.92L6.92 4.33L8.73 5.81L9.93 5.31L10.17 2.98L13.83 2.98L14.07 5.31L15.27 5.81L17.08 4.33L19.67 6.92L18.19 8.73L18.69 9.93zM9.1 12a2.9 2.9 0 1 0 5.8 0a2.9 2.9 0 1 0 -5.8 0z");
    SLIDERS = Icon::stroke("M6.5 4v6M6.5 14.5V20M12 4v2.5M12 11v9M17.5 4v9M17.5 17.5V20M4 14.5h5M9.5 6.5h5M15 17.5h5");
    FILTER = Icon::stroke("M4 6h16M7 12h10M10.2 18h3.6");
    SORT = Icon::stroke("M8 5v14M4.5 15.5L8 19l3.5-3.5M16 19V5M12.5 8.5L16 5l3.5 3.5");
    USER = Icon::stroke("M8 8.2a4 4 0 1 0 8 0a4 4 0 1 0 -8 0zM4.5 20c.7-3.9 3.5-6 7.5-6s6.8 2.1 7.5 6");
    USERS = Icon::stroke("M5.4 8.5a3.6 3.6 0 1 0 7.2 0a3.6 3.6 0 1 0 -7.2 0zM2.5 19.5c.6-3.6 3-5.5 6.5-5.5s5.9 1.9 6.5 5.5M15.5 5.2a3.6 3.6 0 0 1 0 6.6M18 14.5c2 .8 3.2 2.5 3.5 5");
    MAIL = Icon::stroke("M5.8 5h12.4a2.3 2.3 0 0 1 2.3 2.3v9.4a2.3 2.3 0 0 1 -2.3 2.3h-12.4a2.3 2.3 0 0 1 -2.3 -2.3v-9.4a2.3 2.3 0 0 1 2.3 -2.3zM4.3 7l7.7 6 7.7-6");
    CHAT = Icon::stroke("M5.5 4.5h13a2 2 0 0 1 2 2v8.5a2 2 0 0 1-2 2H12l-4.5 3.5V17h-2a2 2 0 0 1-2-2V6.5a2 2 0 0 1 2-2z");
    BELL = Icon::stroke("M6 16.5V11a6 6 0 1 1 12 0v5.5l1.5 1.5h-15zM10 20.7h4");
    PHONE = Icon::stroke("M7.5 3.8l2.3 4.7-2 1.9c1 2.5 3.2 4.8 5.8 5.8l1.9-2 4.7 2.3c0 2.5-1.5 4-3.7 3.9C9.5 20 4 14.5 3.6 7.5c-.1-2.2 1.4-3.7 3.9-3.7z");
    CALENDAR = Icon::stroke("M6.3 5h11.4a2.3 2.3 0 0 1 2.3 2.3v10.9a2.3 2.3 0 0 1 -2.3 2.3h-11.4a2.3 2.3 0 0 1 -2.3 -2.3v-10.9a2.3 2.3 0 0 1 2.3 -2.3zM4 10h16M8.5 3v4M15.5 3v4");
    CLOCK = Icon::stroke("M3.5 12a8.5 8.5 0 1 0 17 0a8.5 8.5 0 1 0 -17 0zM12 7.2V12l3.3 2");
    HEART = Icon::stroke("M12 20C6 15.6 3.5 12.6 3.5 9.2A4.7 4.7 0 0 1 12 6.4a4.7 4.7 0 0 1 8.5 2.8C20.5 12.6 18 15.6 12 20z");
    HEART_FILLED = Icon::fill("M12 20C6 15.6 3.5 12.6 3.5 9.2A4.7 4.7 0 0 1 12 6.4a4.7 4.7 0 0 1 8.5 2.8C20.5 12.6 18 15.6 12 20z");
    STAR = Icon::stroke("M12 3.4L14.35 9.36L20.75 9.76L15.8 13.84L17.41 20.04L12 16.6L6.59 20.04L8.2 13.84L3.25 9.76L9.65 9.36z");
    STAR_FILLED = Icon::fill("M12 2.8L14.53 9.12L21.32 9.57L16.09 13.93L17.76 20.53L12 16.9L6.24 20.53L7.91 13.93L2.68 9.57L9.47 9.12z");
    BOOKMARK = Icon::stroke("M7 4h10a1.5 1.5 0 0 1 1.5 1.5V20.5L12 16l-6.5 4.5V5.5A1.5 1.5 0 0 1 7 4z");
    TAG = Icon::mixed("M4 5.5A1.5 1.5 0 0 1 5.5 4h6.2l8.3 8.3a1.8 1.8 0 0 1 0 2.5L14.8 20a1.8 1.8 0 0 1-2.5 0L4 11.7z", "M6.9 8.3a1.4 1.4 0 1 0 2.8 0a1.4 1.4 0 1 0 -2.8 0z");
    FLAG = Icon::stroke("M5.5 21V4M5.5 4.8c4-2 7 2 13 0v9c-6 2-9-2-13 0");
    LOCK = Icon::stroke("M7.2 10.5h9.6a2.2 2.2 0 0 1 2.2 2.2v5.6a2.2 2.2 0 0 1 -2.2 2.2h-9.6a2.2 2.2 0 0 1 -2.2 -2.2v-5.6a2.2 2.2 0 0 1 2.2 -2.2zM8 10.5V7.5a4 4 0 0 1 8 0v3");
    UNLOCK = Icon::stroke("M7.2 10.5h9.6a2.2 2.2 0 0 1 2.2 2.2v5.6a2.2 2.2 0 0 1 -2.2 2.2h-9.6a2.2 2.2 0 0 1 -2.2 -2.2v-5.6a2.2 2.2 0 0 1 2.2 -2.2zM8 10.5V7.5a4 4 0 0 1 7.7-1.5");
    KEY = Icon::stroke("M3.8 15.5a4.2 4.2 0 1 0 8.4 0a4.2 4.2 0 1 0 -8.4 0zM11 12.5L19.5 4M15.5 8l3 3M18 5.5l2.5 2.5");
    SHIELD = Icon::stroke("M12 3l7.5 2.8v5.4c0 4.6-2.9 7.9-7.5 9.8-4.6-1.9-7.5-5.2-7.5-9.8V5.8z");
    EYE = Icon::stroke("M2.5 12c2.4-4.4 5.6-6.5 9.5-6.5s7.1 2.1 9.5 6.5c-2.4 4.4-5.6 6.5-9.5 6.5S4.9 16.4 2.5 12zM9 12a3 3 0 1 0 6 0a3 3 0 1 0 -6 0z");
    EYE_OFF = Icon::stroke("M9.9 5.7c.7-.13 1.4-.2 2.1-.2 3.9 0 7.1 2.1 9.5 6.5-.7 1.3-1.5 2.4-2.4 3.3M15.8 17.6c-1.2.6-2.4.9-3.8.9-3.9 0-7.1-2.1-9.5-6.5 1.1-2 2.4-3.6 3.9-4.7M9.9 9.9a3 3 0 0 0 4.2 4.2M4 4l16 16");
    TRASH = Icon::stroke("M4.5 6.5h15M9.5 6.5V4.8a1.3 1.3 0 0 1 1.3-1.3h2.4a1.3 1.3 0 0 1 1.3 1.3v1.7M6.5 6.5l.9 12a2 2 0 0 0 2 1.9h5.2a2 2 0 0 0 2-1.9l.9-12M10.2 10.5v6M13.8 10.5v6");
    EDIT = Icon::stroke("M4 20l1-4.5L16 4.5a2 2 0 0 1 2.9 0l.6.6a2 2 0 0 1 0 2.9L8.5 19zM14 6.5l3.5 3.5");
    COPY = Icon::stroke("M10.7 8.5h7.6a2.2 2.2 0 0 1 2.2 2.2v7.6a2.2 2.2 0 0 1 -2.2 2.2h-7.6a2.2 2.2 0 0 1 -2.2 -2.2v-7.6a2.2 2.2 0 0 1 2.2 -2.2zM15.5 8.5V5.7a2.2 2.2 0 0 0-2.2-2.2H5.7a2.2 2.2 0 0 0-2.2 2.2v7.6a2.2 2.2 0 0 0 2.2 2.2h2.8");
    CUT = Icon::stroke("M3.7 6.5a2.8 2.8 0 1 0 5.6 0a2.8 2.8 0 1 0 -5.6 0zM3.7 17.5a2.8 2.8 0 1 0 5.6 0a2.8 2.8 0 1 0 -5.6 0zM8.9 8L20 18.5M8.9 16L20 5.5");
    PASTE = Icon::stroke("M8.5 5H6.5a2 2 0 0 0-2 2v12a2 2 0 0 0 2 2h11a2 2 0 0 0 2-2V7a2 2 0 0 0-2-2h-2M9.8 3h4.4a1.3 1.3 0 0 1 1.3 1.3v1.4a1.3 1.3 0 0 1 -1.3 1.3h-4.4a1.3 1.3 0 0 1 -1.3 -1.3v-1.4a1.3 1.3 0 0 1 1.3 -1.3z");
    SAVE = Icon::stroke("M5.5 4h10.5l4 4v10.5a1.5 1.5 0 0 1-1.5 1.5h-13A1.5 1.5 0 0 1 4 18.5v-13A1.5 1.5 0 0 1 5.5 4zM8 4v5h7V4M7.5 20v-6.5h9V20");
    UNDO = Icon::stroke("M8.5 4.5L4 9l4.5 4.5M4 9h10a5.5 5.5 0 0 1 0 11h-4");
    REDO = Icon::stroke("M15.5 4.5L20 9l-4.5 4.5M20 9H10a5.5 5.5 0 0 0 0 11h4");
    REFRESH = Icon::stroke("M19.8 10A8.2 8.2 0 0 0 5 7.5L3.8 9.2M3.8 4.5v4.7h4.7M4.2 14A8.2 8.2 0 0 0 19 16.5l1.2-1.7M20.2 19.5v-4.7h-4.7");
    DOWNLOAD = Icon::stroke("M12 4v11M7 10.5l5 5 5-5M4.5 20h15");
    UPLOAD = Icon::stroke("M12 15.5V4.5M7 9l5-5 5 5M4.5 20h15");
    SHARE = Icon::stroke("M3.9 12a2.6 2.6 0 1 0 5.2 0a2.6 2.6 0 1 0 -5.2 0zM14.4 6a2.6 2.6 0 1 0 5.2 0a2.6 2.6 0 1 0 -5.2 0zM14.4 18a2.6 2.6 0 1 0 5.2 0a2.6 2.6 0 1 0 -5.2 0zM8.8 10.7l5.9-3.4M8.8 13.3l5.9 3.4");
    LINK = Icon::stroke("M10 14a4 4 0 0 0 5.7 0l3.6-3.6a4 4 0 0 0-5.7-5.7L12 6.3M14 10a4 4 0 0 0-5.7 0L4.7 13.6a4 4 0 0 0 5.7 5.7L12 17.7");
    EXTERNAL = Icon::stroke("M13.5 4H20v6.5M20 4l-9 9M17.5 13.5V18a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2V8.5a2 2 0 0 1 2-2h4.5");
    FILE = Icon::stroke("M7 3.5h7l5 5V18.5a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2v-13a2 2 0 0 1 2-2zM14 3.5v5h5");
    FILE_TEXT = Icon::stroke("M7 3.5h7l5 5V18.5a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2v-13a2 2 0 0 1 2-2zM14 3.5v5h5M8.5 12.5h7M8.5 16h5");
    FOLDER = Icon::stroke("M3.5 7a2 2 0 0 1 2-2h4l2 2.5h7a2 2 0 0 1 2 2V17a2 2 0 0 1-2 2h-13a2 2 0 0 1-2-2z");
    FOLDER_OPEN = Icon::stroke("M3.5 17V7a2 2 0 0 1 2-2h3.7l2 2.5h6.3a2 2 0 0 1 2 2V11M3.5 17l2.3-4.9A2 2 0 0 1 7.6 11H20a1.3 1.3 0 0 1 1.2 1.8l-2.1 5A2 2 0 0 1 17.3 19H5.5a2 2 0 0 1-2-2z");
    ARCHIVE = Icon::stroke("M4.7 4.5h14.6a1.2 1.2 0 0 1 1.2 1.2v2.1a1.2 1.2 0 0 1 -1.2 1.2h-14.6a1.2 1.2 0 0 1 -1.2 -1.2v-2.1a1.2 1.2 0 0 1 1.2 -1.2zM5 9v8.5a2 2 0 0 0 2 2h10a2 2 0 0 0 2-2V9M10 13h4");
    CLOUD = Icon::stroke("M7.5 19a4.5 4.5 0 0 1-.6-8.96A5.8 5.8 0 0 1 18 11.2 3.95 3.95 0 0 1 17.6 19z");
    SUN = Icon::stroke("M8 12a4 4 0 1 0 8 0a4 4 0 1 0 -8 0zM19 12L21.3 12M16.95 16.95L18.58 18.58M12 19L12 21.3M7.05 16.95L5.42 18.58M5 12L2.7 12M7.05 7.05L5.42 5.42M12 5L12 2.7M16.95 7.05L18.58 5.42");
    MOON = Icon::stroke("M20 14.3A8.3 8.3 0 0 1 9.7 4a8.3 8.3 0 1 0 10.3 10.3z");
    RAIN = Icon::stroke("M7.3 15a4.1 4.1 0 0 1-.4-8.16A5.5 5.5 0 0 1 17.5 7.9 3.6 3.6 0 0 1 17.2 15zM8.5 18l-1 2.5M12.5 18l-1 2.5M16.5 18l-1 2.5");
    SNOW = Icon::stroke("M12 3v18M4.2 7.5l15.6 9M19.8 7.5l-15.6 9M9.5 4.5L12 7l2.5-2.5M9.5 19.5L12 17l2.5 2.5");
    WIND = Icon::stroke("M3.5 9h10a2.7 2.7 0 1 0-2.5-3.7M3.5 13h14.3a2.7 2.7 0 1 1-2.5 3.7M3.5 17h7");
    DROP = Icon::stroke("M12 3.5c4 4.5 6.3 7.6 6.3 10.8a6.3 6.3 0 0 1-12.6 0C5.7 11.1 8 8 12 3.5z");
    PLAY = Icon::fill("M8 5.2a1 1 0 0 1 1.5-.86l10 6.8a1 1 0 0 1 0 1.72l-10 6.8A1 1 0 0 1 8 18.8z");
    PAUSE = Icon::fill("M7.7 5h1.6a1.2 1.2 0 0 1 1.2 1.2v11.6a1.2 1.2 0 0 1 -1.2 1.2h-1.6a1.2 1.2 0 0 1 -1.2 -1.2v-11.6a1.2 1.2 0 0 1 1.2 -1.2zM14.7 5h1.6a1.2 1.2 0 0 1 1.2 1.2v11.6a1.2 1.2 0 0 1 -1.2 1.2h-1.6a1.2 1.2 0 0 1 -1.2 -1.2v-11.6a1.2 1.2 0 0 1 1.2 -1.2z");
    STOP = Icon::fill("M8.4 6h7.2a2.4 2.4 0 0 1 2.4 2.4v7.2a2.4 2.4 0 0 1 -2.4 2.4h-7.2a2.4 2.4 0 0 1 -2.4 -2.4v-7.2a2.4 2.4 0 0 1 2.4 -2.4z");
    NEXT = Icon::fill("M5.5 6a.9.9 0 0 1 1.4-.74l8.1 6a.9.9 0 0 1 0 1.48l-8.1 6A.9.9 0 0 1 5.5 18zM17.5 5h0.4a1 1 0 0 1 1 1v12a1 1 0 0 1 -1 1h-0.4a1 1 0 0 1 -1 -1v-12a1 1 0 0 1 1 -1z");
    PREVIOUS = Icon::fill("M18.5 6a.9.9 0 0 0-1.4-.74l-8.1 6a.9.9 0 0 0 0 1.48l8.1 6A.9.9 0 0 0 18.5 18zM6.1 5h0.4a1 1 0 0 1 1 1v12a1 1 0 0 1 -1 1h-0.4a1 1 0 0 1 -1 -1v-12a1 1 0 0 1 1 -1z");
    RECORD = Icon::mixed("M3.5 12a8.5 8.5 0 1 0 17 0a8.5 8.5 0 1 0 -17 0z", "M7.8 12a4.2 4.2 0 1 0 8.4 0a4.2 4.2 0 1 0 -8.4 0z");
    VOLUME = Icon::stroke("M4 9.5h3.5L12 5.5v13L7.5 14.5H4zM15.5 9a4.2 4.2 0 0 1 0 6M18 6.5a7.8 7.8 0 0 1 0 11");
    VOLUME_OFF = Icon::stroke("M4 9.5h3.5L12 5.5v13L7.5 14.5H4zM16 9.5l5 5M21 9.5l-5 5");
    MIC = Icon::stroke("M12 3h0a3.2 3.2 0 0 1 3.2 3.2v5.1a3.2 3.2 0 0 1 -3.2 3.2h0a3.2 3.2 0 0 1 -3.2 -3.2v-5.1a3.2 3.2 0 0 1 3.2 -3.2zM5.5 11.5a6.5 6.5 0 0 0 13 0M12 18v3");
    MUSIC = Icon::stroke("M4.2 17.5a2.8 2.8 0 1 0 5.6 0a2.8 2.8 0 1 0 -5.6 0zM14.4 15.5a2.8 2.8 0 1 0 5.6 0a2.8 2.8 0 1 0 -5.6 0zM9.8 17.5V6L20 4v11.5");
    SHUFFLE = Icon::stroke("M3.5 7H7c5 0 5 10 10 10h3.5M3.5 17H7c1.6 0 2.7-1 3.6-2.3M13.5 9.2C14.4 7.9 15.4 7 17 7h3.5M18 4.5L20.5 7 18 9.5M18 14.5l2.5 2.5-2.5 2.5");
    REPEAT = Icon::stroke("M4 11V9.5a2.5 2.5 0 0 1 2.5-2.5H20M17 4l3 3-3 3M20 13v1.5a2.5 2.5 0 0 1-2.5 2.5H4M7 20l-3-3 3-3");
    HEADPHONES = Icon::stroke("M4.5 15v-2.5a7.5 7.5 0 0 1 15 0V15M5.1 14h0.8a1.6 1.6 0 0 1 1.6 1.6v3.3a1.6 1.6 0 0 1 -1.6 1.6h-0.8a1.6 1.6 0 0 1 -1.6 -1.6v-3.3a1.6 1.6 0 0 1 1.6 -1.6zM18.1 14h0.8a1.6 1.6 0 0 1 1.6 1.6v3.3a1.6 1.6 0 0 1 -1.6 1.6h-0.8a1.6 1.6 0 0 1 -1.6 -1.6v-3.3a1.6 1.6 0 0 1 1.6 -1.6z");
    CAMERA = Icon::stroke("M5 7.5h2.8l1.5-2.5h5.4l1.5 2.5H19a1.8 1.8 0 0 1 1.8 1.8v8.4a1.8 1.8 0 0 1-1.8 1.8H5a1.8 1.8 0 0 1-1.8-1.8V9.3A1.8 1.8 0 0 1 5 7.5zM8.6 13.2a3.4 3.4 0 1 0 6.8 0a3.4 3.4 0 1 0 -6.8 0z");
    VIDEO = Icon::stroke("M5.2 6.5h8.1a2.2 2.2 0 0 1 2.2 2.2v6.6a2.2 2.2 0 0 1 -2.2 2.2h-8.1a2.2 2.2 0 0 1 -2.2 -2.2v-6.6a2.2 2.2 0 0 1 2.2 -2.2zM15.5 10.8l5.5-3v8.4l-5.5-3");
    INFO = Icon::mixed("M3.5 12a8.5 8.5 0 1 0 17 0a8.5 8.5 0 1 0 -17 0zM12 11.3v5", "M10.85 8a1.15 1.15 0 1 0 2.3 0a1.15 1.15 0 1 0 -2.3 0z");
    WARNING = Icon::mixed("M10.4 4.9a1.85 1.85 0 0 1 3.2 0l6.9 12a1.85 1.85 0 0 1-1.6 2.8H5.1a1.85 1.85 0 0 1-1.6-2.8zM12 9.5v4", "M10.9 16.4a1.1 1.1 0 1 0 2.2 0a1.1 1.1 0 1 0 -2.2 0z");
    ERROR = Icon::stroke("M3.5 12a8.5 8.5 0 1 0 17 0a8.5 8.5 0 1 0 -17 0zM9 9l6 6M15 9l-6 6");
    SUCCESS = Icon::stroke("M3.5 12a8.5 8.5 0 1 0 17 0a8.5 8.5 0 1 0 -17 0zM8.2 12.3l2.7 2.7 5-5.2");
    HELP = Icon::mixed("M3.5 12a8.5 8.5 0 1 0 17 0a8.5 8.5 0 1 0 -17 0zM9.5 9.7a2.5 2.5 0 1 1 3.7 2.2c-.8.5-1.2 1-1.2 1.8", "M10.9 16.6a1.1 1.1 0 1 0 2.2 0a1.1 1.1 0 1 0 -2.2 0z");
    MAP_PIN = Icon::stroke("M12 21c4.5-4.6 6.8-8 6.8-11a6.8 6.8 0 1 0-13.6 0c0 3 2.3 6.4 6.8 11zM9.4 10a2.6 2.6 0 1 0 5.2 0a2.6 2.6 0 1 0 -5.2 0z");
    GLOBE = Icon::stroke("M3.5 12a8.5 8.5 0 1 0 17 0a8.5 8.5 0 1 0 -17 0zM3.5 12h17M12 3.5c2.5 2.5 3.7 5.3 3.7 8.5s-1.2 6-3.7 8.5c-2.5-2.5-3.7-5.3-3.7-8.5s1.2-6 3.7-8.5z");
    COMPASS = Icon::stroke("M3.5 12a8.5 8.5 0 1 0 17 0a8.5 8.5 0 1 0 -17 0zM15.8 8.2l-2.2 5.4-5.4 2.2 2.2-5.4z");
    LAYERS = Icon::stroke("M12 3.5l8.5 4.7L12 13 3.5 8.2zM3.5 12.5L12 17.2l8.5-4.7M3.5 16.5L12 21l8.5-4.5");
    GRID = Icon::stroke("M5.6 4h3.6a1.6 1.6 0 0 1 1.6 1.6v3.6a1.6 1.6 0 0 1 -1.6 1.6h-3.6a1.6 1.6 0 0 1 -1.6 -1.6v-3.6a1.6 1.6 0 0 1 1.6 -1.6zM5.6 13.2h3.6a1.6 1.6 0 0 1 1.6 1.6v3.6a1.6 1.6 0 0 1 -1.6 1.6h-3.6a1.6 1.6 0 0 1 -1.6 -1.6v-3.6a1.6 1.6 0 0 1 1.6 -1.6zM14.8 4h3.6a1.6 1.6 0 0 1 1.6 1.6v3.6a1.6 1.6 0 0 1 -1.6 1.6h-3.6a1.6 1.6 0 0 1 -1.6 -1.6v-3.6a1.6 1.6 0 0 1 1.6 -1.6zM14.8 13.2h3.6a1.6 1.6 0 0 1 1.6 1.6v3.6a1.6 1.6 0 0 1 -1.6 1.6h-3.6a1.6 1.6 0 0 1 -1.6 -1.6v-3.6a1.6 1.6 0 0 1 1.6 -1.6z");
    LIST = Icon::mixed("M9 6.5h11M9 12h11M9 17.5h11", "M3.6 6.5a1.2 1.2 0 1 0 2.4 0a1.2 1.2 0 1 0 -2.4 0zM3.6 12a1.2 1.2 0 1 0 2.4 0a1.2 1.2 0 1 0 -2.4 0zM3.6 17.5a1.2 1.2 0 1 0 2.4 0a1.2 1.2 0 1 0 -2.4 0z");
    SIDEBAR = Icon::stroke("M5.9 4.5h12.2a2.4 2.4 0 0 1 2.4 2.4v10.2a2.4 2.4 0 0 1 -2.4 2.4h-12.2a2.4 2.4 0 0 1 -2.4 -2.4v-10.2a2.4 2.4 0 0 1 2.4 -2.4zM9.5 4.5v15");
    COLUMNS = Icon::stroke("M5.9 4.5h12.2a2.4 2.4 0 0 1 2.4 2.4v10.2a2.4 2.4 0 0 1 -2.4 2.4h-12.2a2.4 2.4 0 0 1 -2.4 -2.4v-10.2a2.4 2.4 0 0 1 2.4 -2.4zM12 4.5v15");
    MAXIMIZE = Icon::stroke("M4.5 9V5.5a1 1 0 0 1 1-1H9M15 4.5h3.5a1 1 0 0 1 1 1V9M19.5 15v3.5a1 1 0 0 1-1 1H15M9 19.5H5.5a1 1 0 0 1-1-1V15");
    MINIMIZE = Icon::stroke("M9 4.5V8a1 1 0 0 1-1 1H4.5M19.5 9H16a1 1 0 0 1-1-1V4.5M15 19.5V16a1 1 0 0 1 1-1h3.5M4.5 15H8a1 1 0 0 1 1 1v3.5");
    CHART_BAR = Icon::stroke("M4 20h16M7 16.5v-5M12 16.5V5M17 16.5V9");
    CHART_LINE = Icon::stroke("M4 4v14.5A1.5 1.5 0 0 0 5.5 20H20M7.5 15l4-4.5 3 2.5L20 7");
    CHART_PIE = Icon::stroke("M12 3.5a8.5 8.5 0 1 0 8.5 8.5H12z M15.5 3.2a8.5 8.5 0 0 1 5.3 5.3h-5.3z");
    ACTIVITY = Icon::stroke("M3 12h4l3-7.5 4.5 15 3-7.5H21");
    TREND_UP = Icon::stroke("M3.5 17l6-6 4 4L20.5 8M15 8h5.5v5.5");
    TREND_DOWN = Icon::stroke("M3.5 7l6 6 4-4 7 7M15 16h5.5v-5.5");
    CPU = Icon::stroke("M8 6h8a2 2 0 0 1 2 2v8a2 2 0 0 1 -2 2h-8a2 2 0 0 1 -2 -2v-8a2 2 0 0 1 2 -2zM10.5 9.7h3a0.8 0.8 0 0 1 0.8 0.8v3a0.8 0.8 0 0 1 -0.8 0.8h-3a0.8 0.8 0 0 1 -0.8 -0.8v-3a0.8 0.8 0 0 1 0.8 -0.8zM9.5 3v3M14.5 3v3M9.5 18v3M14.5 18v3M3 9.5h3M3 14.5h3M18 9.5h3M18 14.5h3");
    DATABASE = Icon::stroke("M4.5 6.5c0-1.7 3.4-3 7.5-3s7.5 1.3 7.5 3-3.4 3-7.5 3-7.5-1.3-7.5-3zM4.5 6.5v11c0 1.7 3.4 3 7.5 3s7.5-1.3 7.5-3v-11M4.5 12c0 1.7 3.4 3 7.5 3s7.5-1.3 7.5-3");
    TERMINAL = Icon::stroke("M5.9 4.5h12.2a2.4 2.4 0 0 1 2.4 2.4v10.2a2.4 2.4 0 0 1 -2.4 2.4h-12.2a2.4 2.4 0 0 1 -2.4 -2.4v-10.2a2.4 2.4 0 0 1 2.4 -2.4zM7.5 9.5l3 2.5-3 2.5M12.5 15h4");
    CODE = Icon::stroke("M8.5 7L3.5 12l5 5M15.5 7l5 5-5 5M13.5 4.5l-3 15");
    WIFI = Icon::mixed("M3 9.5c5.3-4.7 12.7-4.7 18 0M6 13c3.6-3 8.4-3 12 0M9 16.4c1.8-1.4 4.2-1.4 6 0", "M10.8 19.4a1.2 1.2 0 1 0 2.4 0a1.2 1.2 0 1 0 -2.4 0z");
    BLUETOOTH = Icon::stroke("M7 8l10 8-5 4.5V3.5L17 8 7 16");
    BATTERY = Icon::mixed("M5.2 7.5h11.1a2.2 2.2 0 0 1 2.2 2.2v4.6a2.2 2.2 0 0 1 -2.2 2.2h-11.1a2.2 2.2 0 0 1 -2.2 -2.2v-4.6a2.2 2.2 0 0 1 2.2 -2.2zM21 10.8v2.4", "M6 9.7h6.4a0.8 0.8 0 0 1 0.8 0.8v3a0.8 0.8 0 0 1 -0.8 0.8h-6.4a0.8 0.8 0 0 1 -0.8 -0.8v-3a0.8 0.8 0 0 1 0.8 -0.8z");
    POWER = Icon::stroke("M12 3.5v8M7 6.5a7.7 7.7 0 1 0 10 0");
    MONITOR = Icon::stroke("M5.2 4.5h13.6a2.2 2.2 0 0 1 2.2 2.2v8.1a2.2 2.2 0 0 1 -2.2 2.2h-13.6a2.2 2.2 0 0 1 -2.2 -2.2v-8.1a2.2 2.2 0 0 1 2.2 -2.2zM8.5 20.5h7M12 17v3.5");
    ZAP = Icon::stroke("M13 3L5 13.5h6L10.5 21 19 10.5h-6z");
    SPARKLES = Icon::stroke("M10.5 4.5c.8 4.2 2.3 5.7 6.5 6.5-4.2.8-5.7 2.3-6.5 6.5-.8-4.2-2.3-5.7-6.5-6.5 4.2-.8 5.7-2.3 6.5-6.5zM18 15.5v5M15.5 18h5M19 3.5v3M17.5 5h3");
    PALETTE = Icon::mixed("M12 3.5a8.5 8.5 0 0 0 0 17c1.5 0 2-.9 1.6-2.1-.5-1.5.4-2.7 2-2.7h1.9c1.9 0 3-1.3 3-3.3 0-5-3.9-8.9-8.5-8.9z", "M6.3 12.2a1.3 1.3 0 1 0 2.6 0a1.3 1.3 0 1 0 -2.6 0zM8.4 8a1.3 1.3 0 1 0 2.6 0a1.3 1.3 0 1 0 -2.6 0zM13 7.6a1.3 1.3 0 1 0 2.6 0a1.3 1.3 0 1 0 -2.6 0z");
    PIPETTE = Icon::stroke("M13 6.5l4.5 4.5M11.5 8l-6.8 6.8-.7 5.2 5.2-.7L16 12.5M14.5 8l2.7-2.7a2.1 2.1 0 0 1 3 0 2.1 2.1 0 0 1 0 3L17.5 11");
    CROP = Icon::stroke("M7 2.5V17h14.5M2.5 7H17v14.5");
    LAYOUT = Icon::stroke("M5.9 4.5h12.2a2.4 2.4 0 0 1 2.4 2.4v10.2a2.4 2.4 0 0 1 -2.4 2.4h-12.2a2.4 2.4 0 0 1 -2.4 -2.4v-10.2a2.4 2.4 0 0 1 2.4 -2.4zM3.5 9.5h17M10 9.5v10");
    WINDOW = Icon::mixed("M5.9 4.5h12.2a2.4 2.4 0 0 1 2.4 2.4v10.2a2.4 2.4 0 0 1 -2.4 2.4h-12.2a2.4 2.4 0 0 1 -2.4 -2.4v-10.2a2.4 2.4 0 0 1 2.4 -2.4zM3.5 9h17", "M5.55 6.8a0.75 0.75 0 1 0 1.5 0a0.75 0.75 0 1 0 -1.5 0zM8.05 6.8a0.75 0.75 0 1 0 1.5 0a0.75 0.75 0 1 0 -1.5 0z");
    KEYBOARD = Icon::stroke("M4.7 6h14.6a2.2 2.2 0 0 1 2.2 2.2v8.1a2.2 2.2 0 0 1 -2.2 2.2h-14.6a2.2 2.2 0 0 1 -2.2 -2.2v-8.1a2.2 2.2 0 0 1 2.2 -2.2zM6.5 10h.01M10.2 10h.01M13.8 10h.01M17.5 10h.01M8 14.5h8");
    MOUSE = Icon::stroke("M12 3h0a5.5 5.5 0 0 1 5.5 5.5v7a5.5 5.5 0 0 1 -5.5 5.5h0a5.5 5.5 0 0 1 -5.5 -5.5v-7a5.5 5.5 0 0 1 5.5 -5.5zM12 7v3");
    CART = Icon::mixed("M3 4h2.3l2.4 11h10l2-8H6.2", "M7.5 18.8a1.5 1.5 0 1 0 3 0a1.5 1.5 0 1 0 -3 0zM15 18.8a1.5 1.5 0 1 0 3 0a1.5 1.5 0 1 0 -3 0z");
    CARD = Icon::stroke("M5.3 5.5h13.4a2.3 2.3 0 0 1 2.3 2.3v8.4a2.3 2.3 0 0 1 -2.3 2.3h-13.4a2.3 2.3 0 0 1 -2.3 -2.3v-8.4a2.3 2.3 0 0 1 2.3 -2.3zM3 10h18M6.5 15h4");
    GIFT = Icon::stroke("M4.5 8h15a1 1 0 0 1 1 1v2.2a1 1 0 0 1 -1 1h-15a1 1 0 0 1 -1 -1v-2.2a1 1 0 0 1 1 -1zM5 12.2V19a1.5 1.5 0 0 0 1.5 1.5h11A1.5 1.5 0 0 0 19 19v-6.8M12 8v12.5M12 8C9 8 7.5 7 7.5 5.5S9.7 3.2 12 8c2.3-4.8 4.5-4 4.5-2.5S15 8 12 8z");
    PACKAGE = Icon::stroke("M12 3l8 4.5v9L12 21l-8-4.5v-9zM4 7.5l8 4.5 8-4.5M12 12v9");
    ROCKET = Icon::stroke("M9 15l-2.5-2.5C8 7 12 3.5 19.5 4.5 20.5 12 17 16 11.5 17.5zM9.5 9H6l-2.5 3.5 3 .5M15 14.5V18l-3.5 2.5-.5-3M4 20c.2-1.8.8-2.9 2.2-3.4M13 9.5a1.5 1.5 0 1 0 3 0a1.5 1.5 0 1 0 -3 0z");
    BOLD = Icon::stroke("M7.5 5h5.3a3.4 3.4 0 0 1 0 6.8H7.5zM7.5 11.8h6.2a3.6 3.6 0 0 1 0 7.2H7.5z");
    ITALIC = Icon::stroke("M10 5h7M7 19h7M14 5l-4 14");
    UNDERLINE = Icon::stroke("M7 4.5V11a5 5 0 0 0 10 0V4.5M6 20h12");
    ALIGN_LEFT = Icon::stroke("M4 6h16M4 10h10M4 14h16M4 18h10");
    ALIGN_CENTER = Icon::stroke("M4 6h16M7 10h10M4 14h16M7 18h10");
    ALIGN_RIGHT = Icon::stroke("M4 6h16M10 10h10M4 14h16M10 18h10");
    THUMBS_UP = Icon::stroke("M7.5 11v9H5a1.5 1.5 0 0 1-1.5-1.5v-6A1.5 1.5 0 0 1 5 11zM7.5 11l3.7-7.2c1.7 0 2.6 1.2 2.3 2.8L13 9.5h5.3a1.9 1.9 0 0 1 1.9 2.3l-1.3 6.6a2 2 0 0 1-2 1.6H7.5");
    SEND = Icon::stroke("M20.5 3.5L3.5 10l6.5 3.5 3.5 7zM20.5 3.5L10 13.5");
    PAPERCLIP = Icon::stroke("M19.5 11.5l-7.7 7.7a4.7 4.7 0 0 1-6.7-6.7l8-8a3.1 3.1 0 0 1 4.5 4.5l-7.9 7.9a1.6 1.6 0 0 1-2.3-2.3l7-7");
    PIN = Icon::stroke("M8 3.8h8M9.4 3.8v6.2L6.6 14.2h10.8L14.6 10V3.8M12 14.2v6.3");
    PIN_FILLED = Icon::mixed("M8 3.8h8M9.4 3.8v6.2L6.6 14.2h10.8L14.6 10V3.8M12 14.2v6.3", "M9.4 3.8h5.2V10l2.8 4.2H6.6L9.4 10z");
    SMILE = Icon::mixed("M3.5 12a8.5 8.5 0 1 0 17 0a8.5 8.5 0 1 0 -17 0zM8.3 14c1.8 2.6 5.6 2.6 7.4 0", "M8.1 10a1.1 1.1 0 1 0 2.2 0a1.1 1.1 0 1 0 -2.2 0zM13.7 10a1.1 1.1 0 1 0 2.2 0a1.1 1.1 0 1 0 -2.2 0z");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_icon_draws_something_inside_the_grid() {
        for (name, icon) in ALL {
            for d in [icon.stroke, icon.fill].into_iter().filter(|d| !d.is_empty()) {
                let b = parse_path(d).unwrap_or_else(|| panic!("{name} does not parse")).bounds();
                assert!(b.left() >= 1.0 && b.top() >= 1.0 && b.right() <= 23.0 && b.bottom() <= 23.0, "{name}: {b:?}");
            }
            assert!(icon.rasterize(24).iter().any(|v| *v > 120), "{name} is empty");
        }
    }

    #[test]
    fn full_circle_from_two_arcs() {
        let p = parse_path("M12 4a8 8 0 1 0 0 16a8 8 0 1 0 0-16z").unwrap().bounds();
        assert!((p.left() - 4.0).abs() < 0.05 && (p.right() - 20.0).abs() < 0.05, "{p:?}");
    }

    #[test]
    fn compact_syntax() {
        assert!(parse_path("M1 1l.5.5-1-1h3v3a1 1 0 011 1z").is_some());
        assert!(parse_path("").is_none());
        assert!(parse_path("garbage").is_none());
    }
}
