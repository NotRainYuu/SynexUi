//! Points, rectangles, corner radii and edges. All values are logical pixels.

use std::ops::{Add, AddAssign, Div, Mul, Neg, Sub, SubAssign};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Vec2 {
    pub x: f32,
    pub y: f32,
}

pub const fn vec2(x: f32, y: f32) -> Vec2 {
    Vec2 { x, y }
}

impl Vec2 {
    pub const ZERO: Vec2 = vec2(0.0, 0.0);
    pub const ONE: Vec2 = vec2(1.0, 1.0);

    pub const fn splat(v: f32) -> Self {
        vec2(v, v)
    }
    pub fn length(self) -> f32 {
        self.x.hypot(self.y)
    }
    pub fn distance(self, other: Vec2) -> f32 {
        (self - other).length()
    }
    pub fn normalized(self) -> Vec2 {
        let l = self.length();
        if l > 1e-6 { self / l } else { Vec2::ZERO }
    }
    pub fn dot(self, o: Vec2) -> f32 {
        self.x * o.x + self.y * o.y
    }
    pub fn lerp(self, o: Vec2, t: f32) -> Vec2 {
        self + (o - self) * t
    }
    pub fn min(self, o: Vec2) -> Vec2 {
        vec2(self.x.min(o.x), self.y.min(o.y))
    }
    pub fn max(self, o: Vec2) -> Vec2 {
        vec2(self.x.max(o.x), self.y.max(o.y))
    }
    /// Unit vector at `radians`, clockwise from the positive x axis (y points down).
    pub fn from_angle(radians: f32) -> Vec2 {
        vec2(radians.cos(), radians.sin())
    }
    pub fn angle(self) -> f32 {
        self.y.atan2(self.x)
    }
}

macro_rules! vec_op {
    ($tr:ident, $f:ident, $op:tt) => {
        impl $tr for Vec2 {
            type Output = Vec2;
            fn $f(self, o: Vec2) -> Vec2 {
                vec2(self.x $op o.x, self.y $op o.y)
            }
        }
    };
}
vec_op!(Add, add, +);
vec_op!(Sub, sub, -);
vec_op!(Mul, mul, *);
vec_op!(Div, div, /);
impl Mul<f32> for Vec2 {
    type Output = Vec2;
    fn mul(self, s: f32) -> Vec2 {
        vec2(self.x * s, self.y * s)
    }
}
impl Div<f32> for Vec2 {
    type Output = Vec2;
    fn div(self, s: f32) -> Vec2 {
        vec2(self.x / s, self.y / s)
    }
}
impl Neg for Vec2 {
    type Output = Vec2;
    fn neg(self) -> Vec2 {
        vec2(-self.x, -self.y)
    }
}
impl AddAssign for Vec2 {
    fn add_assign(&mut self, o: Vec2) {
        *self = *self + o;
    }
}
impl SubAssign for Vec2 {
    fn sub_assign(&mut self, o: Vec2) {
        *self = *self - o;
    }
}
impl From<(f32, f32)> for Vec2 {
    fn from((x, y): (f32, f32)) -> Self {
        vec2(x, y)
    }
}

/// An axis-aligned rectangle: top-left corner plus size.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

pub const fn rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect { x, y, w, h }
}

impl Rect {
    pub const ZERO: Rect = rect(0.0, 0.0, 0.0, 0.0);
    /// Practically infinite; used as the "no clip" value.
    pub const EVERYTHING: Rect = rect(-1.0e6, -1.0e6, 2.0e6, 2.0e6);

    pub fn from_min_max(min: Vec2, max: Vec2) -> Rect {
        rect(min.x, min.y, max.x - min.x, max.y - min.y)
    }
    pub fn from_min_size(min: Vec2, size: Vec2) -> Rect {
        rect(min.x, min.y, size.x, size.y)
    }
    pub fn from_center_size(center: Vec2, size: Vec2) -> Rect {
        rect(center.x - size.x * 0.5, center.y - size.y * 0.5, size.x, size.y)
    }
    pub fn right(&self) -> f32 {
        self.x + self.w
    }
    pub fn bottom(&self) -> f32 {
        self.y + self.h
    }
    pub fn min(&self) -> Vec2 {
        vec2(self.x, self.y)
    }
    pub fn max(&self) -> Vec2 {
        vec2(self.right(), self.bottom())
    }
    pub fn size(&self) -> Vec2 {
        vec2(self.w, self.h)
    }
    pub fn center(&self) -> Vec2 {
        vec2(self.x + self.w * 0.5, self.y + self.h * 0.5)
    }
    pub fn is_empty(&self) -> bool {
        self.w <= 0.0 || self.h <= 0.0
    }
    pub fn contains(&self, p: Vec2) -> bool {
        p.x >= self.x && p.y >= self.y && p.x < self.right() && p.y < self.bottom()
    }
    pub fn intersects(&self, o: &Rect) -> bool {
        self.x < o.right() && o.x < self.right() && self.y < o.bottom() && o.y < self.bottom()
    }
    /// The overlap of both rectangles, or an empty one (never negative in size).
    pub fn intersect(&self, o: &Rect) -> Rect {
        let min = self.min().max(o.min());
        let max = self.max().min(o.max()).max(min);
        Rect::from_min_max(min, max)
    }
    pub fn union(&self, o: &Rect) -> Rect {
        Rect::from_min_max(self.min().min(o.min()), self.max().max(o.max()))
    }
    /// Grow (or shrink, when negative) by `d` on every side.
    pub fn expand(&self, d: f32) -> Rect {
        self.expand2(d, d)
    }
    pub fn expand2(&self, dx: f32, dy: f32) -> Rect {
        let w = (self.w + dx * 2.0).max(0.0);
        let h = (self.h + dy * 2.0).max(0.0);
        Rect::from_center_size(self.center(), vec2(w, h))
    }
    pub fn inset(&self, e: Edges) -> Rect {
        rect(
            self.x + e.left,
            self.y + e.top,
            (self.w - e.left - e.right).max(0.0),
            (self.h - e.top - e.bottom).max(0.0),
        )
    }
    pub fn translate(&self, d: Vec2) -> Rect {
        rect(self.x + d.x, self.y + d.y, self.w, self.h)
    }
    pub fn scale_about(&self, origin: Vec2, s: f32) -> Rect {
        Rect::from_min_size(origin + (self.min() - origin) * s, self.size() * s)
    }
    pub fn lerp(&self, o: &Rect, t: f32) -> Rect {
        rect(
            self.x + (o.x - self.x) * t,
            self.y + (o.y - self.y) * t,
            self.w + (o.w - self.w) * t,
            self.h + (o.h - self.h) * t,
        )
    }
    /// Position inside the rectangle, (0,0) top-left to (1,1) bottom-right.
    pub fn at(&self, u: f32, v: f32) -> Vec2 {
        vec2(self.x + self.w * u, self.y + self.h * v)
    }
    /// A centred square whose side is `size`.
    pub fn centered_square(&self, size: f32) -> Rect {
        Rect::from_center_size(self.center(), Vec2::splat(size))
    }
    /// Closest point inside the rectangle.
    pub fn clamp_point(&self, p: Vec2) -> Vec2 {
        vec2(
            p.x.clamp(self.x, self.right().max(self.x)),
            p.y.clamp(self.y, self.bottom().max(self.y)),
        )
    }
}

/// Corner radii: top-left, top-right, bottom-right, bottom-left.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Radii(pub [f32; 4]);

impl Radii {
    pub const ZERO: Radii = Radii([0.0; 4]);
    /// Fully round ends: always clamped to half the shorter side.
    pub const PILL: Radii = Radii([1.0e4; 4]);

    pub const fn all(r: f32) -> Self {
        Radii([r; 4])
    }
    pub const fn new(tl: f32, tr: f32, br: f32, bl: f32) -> Self {
        Radii([tl, tr, br, bl])
    }
    pub const fn top(r: f32) -> Self {
        Radii([r, r, 0.0, 0.0])
    }
    pub const fn bottom(r: f32) -> Self {
        Radii([0.0, 0.0, r, r])
    }
    pub const fn left(r: f32) -> Self {
        Radii([r, 0.0, 0.0, r])
    }
    pub const fn right(r: f32) -> Self {
        Radii([0.0, r, r, 0.0])
    }
    pub fn scale(self, s: f32) -> Self {
        Radii(self.0.map(|r| r * s))
    }
    /// Radii for a shape inset by `d`, so nested corners stay concentric.
    pub fn inset(self, d: f32) -> Self {
        Radii(self.0.map(|r| if r > 0.0 { (r - d).max(0.0) } else { 0.0 }))
    }
    pub fn clamp_to(self, size: Vec2) -> Self {
        let m = (size.x.min(size.y) * 0.5).max(0.0);
        Radii(self.0.map(|r| r.clamp(0.0, m)))
    }
    pub fn max(self) -> f32 {
        self.0.iter().copied().fold(0.0, f32::max)
    }
}
impl From<f32> for Radii {
    fn from(r: f32) -> Self {
        Radii::all(r)
    }
}

/// Per-side distances for padding, margin and insets.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Edges {
    pub left: f32,
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
}

impl Edges {
    pub const ZERO: Edges = Edges::all(0.0);

    pub const fn all(v: f32) -> Self {
        Edges { left: v, top: v, right: v, bottom: v }
    }
    /// Horizontal, then vertical.
    pub const fn xy(x: f32, y: f32) -> Self {
        Edges { left: x, top: y, right: x, bottom: y }
    }
    pub const fn new(left: f32, top: f32, right: f32, bottom: f32) -> Self {
        Edges { left, top, right, bottom }
    }
}
impl From<f32> for Edges {
    fn from(v: f32) -> Self {
        Edges::all(v)
    }
}
impl From<(f32, f32)> for Edges {
    fn from((x, y): (f32, f32)) -> Self {
        Edges::xy(x, y)
    }
}
impl From<(f32, f32, f32, f32)> for Edges {
    fn from((l, t, r, b): (f32, f32, f32, f32)) -> Self {
        Edges::new(l, t, r, b)
    }
}

pub fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// Map `v` from one range to another without clamping.
pub fn remap(v: f32, from: std::ops::RangeInclusive<f32>, to: std::ops::RangeInclusive<f32>) -> f32 {
    let span = from.end() - from.start();
    if span.abs() < f32::EPSILON {
        return *to.start();
    }
    lerp(*to.start(), *to.end(), (v - from.start()) / span)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn intersect_never_negative() {
        let r = rect(0.0, 0.0, 10.0, 10.0).intersect(&rect(50.0, 50.0, 5.0, 5.0));
        assert!(r.is_empty() && r.w >= 0.0 && r.h >= 0.0);
    }

    #[test]
    fn expand_clamps_at_zero() {
        assert_eq!(rect(0.0, 0.0, 10.0, 10.0).expand(-20.0).size(), Vec2::ZERO);
    }

    #[test]
    fn inset_radii_keep_square_corners_square() {
        assert_eq!(Radii::top(10.0).inset(4.0), Radii([6.0, 6.0, 0.0, 0.0]));
    }

    #[test]
    fn remap_handles_empty_range() {
        assert_eq!(remap(5.0, 1.0..=1.0, 2.0..=3.0), 2.0);
    }
}
