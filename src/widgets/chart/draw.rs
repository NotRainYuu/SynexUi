//! Shapes the painter has no primitive for: filled bands, ring segments, smooth curves.

use crate::color::Color;
use crate::geom::{Vec2, vec2};
use crate::paint::Painter;
use std::f32::consts::{FRAC_PI_2, PI};

/// Fill the space between two lines with the same number of points, edges smoothed.
/// The colour may depend on the place, which is how gradients are made.
pub(in crate::widgets) fn band(p: &mut Painter, a: &[Vec2], b: &[Vec2], color: impl Fn(Vec2) -> Color) {
    let n = a.len().min(b.len());
    if n < 2 {
        return;
    }
    let aa = 1.0 / (p.scale_factor() * p.transform.scale).max(0.01);
    // The outline: along `a`, back along `b`.
    let at = |i: usize| if i < n { a[i] } else { b[2 * n - 1 - i] };
    let area: f32 = (0..2 * n).map(|i| (at(i), at((i + 1) % (2 * n)))).map(|(p, q)| p.x * q.y - q.x * p.y).sum();
    let turn = if area > 0.0 { 1.0 } else { -1.0 };
    let mut v = Vec::with_capacity(4 * n);
    for i in 0..2 * n {
        let q = at(i);
        let other = at(2 * n - 1 - i);
        let thick = q.distance(other);
        let (d0, d1) = ((q - at((i + 2 * n - 1) % (2 * n))).normalized(), (at((i + 1) % (2 * n)) - q).normalized());
        let (n0, n1) = (vec2(d0.y, -d0.x) * turn, vec2(d1.y, -d1.x) * turn);
        let m = (n0 + n1).normalized();
        let miter = if m == Vec2::ZERO { Vec2::ZERO } else { m / m.dot(if n1 == Vec2::ZERO { n0 } else { n1 }).max(0.5) };
        // Bands thinner than a pixel get paler instead of thinner.
        let c = color(q).fade((thick / aa).min(1.0));
        v.push((q - miter * (aa * 0.5).min(thick * 0.5), c));
        v.push((q + miter * (aa * 0.5), c.with_alpha(0.0)));
    }
    let mut idx = Vec::with_capacity(18 * n);
    let m = 2 * n as u32;
    for i in 0..n as u32 - 1 {
        let (j, k) = (m - 1 - i, m - 2 - i);
        idx.extend([i * 2, i * 2 + 2, k * 2, i * 2, k * 2, j * 2]);
    }
    for i in 0..m {
        let j = (i + 1) % m;
        idx.extend([i * 2, i * 2 + 1, j * 2 + 1, i * 2, j * 2 + 1, j * 2]);
    }
    p.mesh(&v, &idx);
}

/// Fill a closed outline that can be seen completely from `center`.
pub(super) fn star_shape(p: &mut Painter, center: Vec2, outline: &[Vec2], color: impl Fn(Vec2) -> Color) {
    let n = outline.len();
    if n < 3 {
        return;
    }
    let aa = 0.5 / (p.scale_factor() * p.transform.scale).max(0.01);
    let mut v = vec![(center, color(center))];
    let mut idx = Vec::with_capacity(n * 9);
    for (i, q) in outline.iter().enumerate() {
        let out = (*q - center).normalized() * aa;
        let c = color(*q);
        v.extend([(*q - out, c), (*q + out, c.with_alpha(0.0))]);
        let (a, b) = (1 + 2 * i as u32, 1 + 2 * ((i + 1) % n) as u32);
        idx.extend([0, a, b, a, a + 1, b + 1, a, b + 1, b]);
    }
    p.mesh(&v, &idx);
}

/// A piece of a ring with rounded corners and straight, parallel gaps to its
/// neighbours, as two lines for [`band`]. An inner radius of 0 makes a slice of a pie.
pub(super) fn ring_segment(c: Vec2, inner: f32, outer: f32, from: f32, to: f32, gap: f32, corner: f32) -> (Vec<Vec2>, Vec<Vec2>) {
    let (mid, half) = ((from + to) * 0.5, ((to - from) * 0.5).min(PI));
    let whole = half >= PI - 1.0e-3;
    let g = if whole { 0.0 } else { gap * 0.5 };
    let outer = outer.max(0.5);
    // Where the two gaps meet, a slice ends before the centre.
    let inner = inner.max(if whole { 0.0 } else { g / half.min(FRAC_PI_2).sin().max(1.0e-3) }).clamp(0.01, outer - 0.25);
    let side = |r: f32| (half - (g / r).min(1.0).asin()).max(0.0);
    let round = |r: f32| if whole { 0.0 } else { corner.min((outer - inner) * 0.5).min(side(r) * r * 0.9).max(0.0) };
    let edge = |r: f32, out: f32| {
        let (h, k) = (side(r), round(r));
        let mut line = Vec::new();
        const CORNER: usize = 5;
        let bend = |i: usize| {
            let (s, c) = (i as f32 / CORNER as f32 * FRAC_PI_2).sin_cos();
            ((k * (1.0 - c)) / r, r - out * k * (1.0 - s))
        };
        for i in 0..=CORNER {
            let (a, r) = bend(i);
            line.push((a - h, r));
        }
        let steps = ((to - from).abs() * outer / 4.0).ceil().clamp(2.0, 180.0) as usize;
        for i in 1..steps {
            let a = h - k / r;
            line.push((-a + 2.0 * a * i as f32 / steps as f32, r));
        }
        for i in (0..=CORNER).rev() {
            let (a, r) = bend(i);
            line.push((h - a, r));
        }
        line.into_iter().map(|(a, r)| c + Vec2::from_angle(mid + a) * r).collect::<Vec<_>>()
    };
    (edge(inner, -1.0), edge(outer, 1.0))
}

/// Points along a line through `pts`. Smooth lines never swing beyond the data
/// (monotone cubic, Fritsch and Carlson).
pub(super) fn curve(pts: &[Vec2], smooth: bool) -> Vec<Vec2> {
    let n = pts.len();
    if !smooth || n < 3 {
        return pts.to_vec();
    }
    let slope = |i: usize| {
        let d = pts[i + 1] - pts[i];
        if d.x > 1.0e-3 { d.y / d.x } else { 0.0 }
    };
    let mut tangent = vec![0.0f32; n];
    (tangent[0], tangent[n - 1]) = (slope(0), slope(n - 2));
    for i in 1..n - 1 {
        let (a, b) = (slope(i - 1), slope(i));
        tangent[i] = if a * b <= 0.0 {
            0.0
        } else {
            // Weighted harmonic mean: stays within three times the smaller slope.
            let (h0, h1) = (pts[i].x - pts[i - 1].x, pts[i + 1].x - pts[i].x);
            let (w0, w1) = (2.0 * h1 + h0, h1 + 2.0 * h0);
            (w0 + w1) / (w0 / a + w1 / b)
        };
    }
    let mut out = Vec::with_capacity(n * 6);
    for i in 0..n - 1 {
        let (p, q, dx) = (pts[i], pts[i + 1], pts[i + 1].x - pts[i].x);
        out.push(p);
        let steps = (dx / 3.0).ceil().clamp(1.0, 40.0) as usize;
        for k in 1..steps {
            let t = k as f32 / steps as f32;
            let (t2, t3) = (t * t, t * t * t);
            let y = (2.0 * t3 - 3.0 * t2 + 1.0) * p.y
                + (t3 - 2.0 * t2 + t) * dx * tangent[i]
                + (3.0 * t2 - 2.0 * t3) * q.y
                + (t3 - t2) * dx * tangent[i + 1];
            out.push(vec2(p.x + dx * t, y));
        }
    }
    out.push(pts[n - 1]);
    out
}

/// Height of a flattened line at `x`; `None` left and right of it.
pub(super) fn height_at(line: &[Vec2], x: f32) -> Option<f32> {
    let i = line.partition_point(|p| p.x < x);
    let b = line.get(i)?;
    if i == 0 {
        return (b.x - x < 0.5).then_some(b.y);
    }
    let a = line[i - 1];
    let t = if b.x - a.x > 1.0e-3 { (x - a.x) / (b.x - a.x) } else { 1.0 };
    Some(a.y + (b.y - a.y) * t)
}

/// Cut a line into dashes.
pub(super) fn dashes(line: &[Vec2], on: f32, off: f32) -> Vec<Vec<Vec2>> {
    let mut out: Vec<Vec<Vec2>> = Vec::new();
    let (mut left, mut drawing) = (on, true);
    let mut cur: Vec<Vec2> = line.first().copied().into_iter().collect();
    for w in line.windows(2) {
        let (mut a, b) = (w[0], w[1]);
        loop {
            let d = a.distance(b);
            // A wild line gets no more than this many dashes; the rest is solid.
            if d <= left || out.len() >= 4000 {
                left -= d;
                if drawing {
                    cur.push(b);
                }
                break;
            }
            a = a.lerp(b, left / d);
            if drawing {
                cur.push(a);
                out.push(std::mem::take(&mut cur));
            } else {
                cur = vec![a];
            }
            drawing = !drawing;
            left = if drawing { on } else { off };
        }
    }
    if cur.len() > 1 {
        out.push(cur);
    }
    out
}

/// The outline of a line with many more points than pixels: its highest and its lowest
/// place in every pixel column. `None` if the line can be drawn as it is.
pub(super) fn envelope(pts: &[Vec2], px: f32) -> Option<(Vec<Vec2>, Vec<Vec2>)> {
    let (first, last) = (pts.first()?, pts.last()?);
    if (pts.len() as f32) < ((last.x - first.x).abs() / px).max(1.0) * 3.0 {
        return None;
    }
    let (mut upper, mut lower): (Vec<Vec2>, Vec<Vec2>) = (Vec::new(), Vec::new());
    let (mut i, mut before) = (0, first.y);
    while i < pts.len() {
        let col = ((pts[i].x - first.x) / px).floor();
        // The way from the last column belongs to it too.
        let (mut top, mut bottom) = (before, before);
        loop {
            (top, bottom, before) = (top.min(pts[i].y), bottom.max(pts[i].y), pts[i].y);
            i += 1;
            if i >= pts.len() || ((pts[i].x - first.x) / px).floor() != col {
                break;
            }
        }
        let x = first.x + (col + 0.5) * px;
        upper.push(vec2(x, top));
        lower.push(vec2(x, bottom));
    }
    (upper.len() > 1).then_some((upper, lower))
}

/// Fewer points for a line that has more than fit on the screen: the lowest and the
/// highest of every column of `px` pixels, so no spike gets lost.
pub(super) fn thin_out(pts: Vec<Vec2>, px: f32) -> Vec<Vec2> {
    let (Some(first), Some(last)) = (pts.first().copied(), pts.last().copied()) else { return pts };
    let columns = ((last.x - first.x).abs() / px).max(1.0);
    if (pts.len() as f32) < columns * 3.0 {
        return pts;
    }
    let mut out = vec![first];
    let mut i = 0;
    while i < pts.len() {
        let col = ((pts[i].x - first.x) / px).floor();
        let (mut lo, mut hi, mut end) = (i, i, i + 1);
        while end < pts.len() && ((pts[end].x - first.x) / px).floor() == col {
            lo = if pts[end].y < pts[lo].y { end } else { lo };
            hi = if pts[end].y > pts[hi].y { end } else { hi };
            end += 1;
        }
        out.push(pts[lo.min(hi)]);
        if lo != hi {
            out.push(pts[lo.max(hi)]);
        }
        i = end;
    }
    out.push(last);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn smooth_curves_stay_between_their_points() {
        let pts: Vec<Vec2> = [0.0, 100.0, 100.0, 20.0, 90.0].iter().enumerate().map(|(i, y)| vec2(i as f32 * 50.0, *y)).collect();
        let c = curve(&pts, true);
        assert!(c.iter().all(|p| p.y >= -0.01 && p.y <= 100.01));
        for p in &pts {
            assert!((height_at(&c, p.x).unwrap() - p.y).abs() < 0.01);
        }
        assert!(height_at(&c, -5.0).is_none() && height_at(&c, 500.0).is_none());
    }

    #[test]
    fn points_on_top_of_each_other_are_fine() {
        let c = curve(&[vec2(1.0, 0.0), vec2(1.0, 5.0), vec2(1.0, 9.0), vec2(4.0, 2.0)], true);
        assert!(c.iter().all(|p| p.x.is_finite() && p.y.is_finite()));
    }

    #[test]
    fn the_envelope_covers_every_point() {
        let pts: Vec<Vec2> = (0..5000).map(|i| vec2(i as f32 * 0.05, ((i * 7919) % 101) as f32)).collect();
        let (a, b) = envelope(&pts, 1.0).expect("many points per pixel");
        assert!(a.len() == b.len() && a.len() < 260);
        for q in &pts {
            let i = q.x.floor() as usize;
            assert!(a[i].y <= q.y && q.y <= b[i].y, "{q:?}");
        }
        assert!(envelope(&pts[..2], 0.01).is_none() && envelope(&[], 1.0).is_none());
        assert!(envelope(&[vec2(f32::NAN, 2.0); 9], 1.0).is_none_or(|e| e.0.len() < 10));
        assert!(envelope(&[vec2(1.0, 2.0); 9], 1.0).is_none(), "one column is not a line");
    }

    #[test]
    fn thinning_keeps_the_spikes() {
        let mut pts: Vec<Vec2> = (0..10_000).map(|i| vec2(i as f32 * 0.05, 0.0)).collect();
        pts[5_003].y = 77.0;
        let t = thin_out(pts, 2.0);
        assert!(t.len() < 800);
        assert!(t.iter().any(|p| p.y == 77.0));
        assert!(t.windows(2).all(|w| w[0].x <= w[1].x));
    }

    #[test]
    fn dashes_have_the_right_length() {
        let d = dashes(&[vec2(0.0, 0.0), vec2(100.0, 0.0)], 6.0, 4.0);
        assert_eq!(d.len(), 10);
        assert!((d[3][1].x - d[3][0].x - 6.0).abs() < 1e-3);
        assert!(dashes(&[vec2(0.0, 0.0), vec2(1.0e30, 0.0), vec2(0.0, 5.0)], 6.0, 4.0).len() < 5000);
    }

    #[test]
    fn ring_segments_are_finite_at_any_size() {
        for (a, b) in [(0.0, 0.0), (0.0, 0.001), (1.0, 4.5), (0.0, std::f32::consts::TAU)] {
            for inner in [0.0, 30.0, 49.9, 80.0] {
                let (i, o) = ring_segment(vec2(50.0, 50.0), inner, 50.0, a, b, 3.0, 5.0);
                assert_eq!(i.len(), o.len());
                assert!(i.iter().chain(&o).all(|p| p.x.is_finite() && p.y.is_finite() && p.distance(vec2(50.0, 50.0)) < 50.1));
            }
        }
    }
}
