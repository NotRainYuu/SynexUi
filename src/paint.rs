//! Drawing: the [`Painter`] widgets draw with, and the layered draw list it fills.
//!
//! Drawing is grouped into layers. Within a layer all glass comes first, then the
//! shapes and text on top of it. Before a layer with glass is drawn the renderer
//! captures everything below, which is what makes glass on glass look right.

use crate::atlas::AtlasSlot;
use crate::color::{Color, Fill};
use crate::geom::{Edges, Radii, Rect, Vec2, rect, vec2};
use crate::icons::Icon;
use crate::image_data::{Fit, Image};
use crate::text::{TextLayout, TextSpec, TextSystem};
use crate::theme::{Body, Glass};
use bytemuck::{Pod, Zeroable};
use std::rc::Rc;

pub(crate) mod kind {
    pub const FILL: u32 = 0;
    pub const STROKE: u32 = 1;
    pub const SHADOW: u32 = 2;
    pub const INSET_SHADOW: u32 = 3;
    pub const GLYPH: u32 = 4;
    pub const COLOR_GLYPH: u32 = 5;
    pub const IMAGE: u32 = 6;
    pub const ARC: u32 = 7;
    pub const SPOT: u32 = 8;
    pub const SPOT_STROKE: u32 = 9;
}

/// One shape, in physical pixels. Mirrors `Prim` in `prim.wgsl`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Pod, Zeroable)]
pub(crate) struct Prim {
    pub rect: [f32; 4],
    pub radii: [f32; 4],
    pub color: [f32; 4],
    pub color2: [f32; 4],
    pub uv: [f32; 4],
    pub params: [f32; 4],
    pub kind: u32,
    pub clip: u32,
    pub rotation: f32,
    /// Which picture it shows, so that two shapes are only equal if they look the same. The
    /// shaders do not read it.
    pub image: u32,
}

/// Mirrors `Clip` in the shaders: a hard box plus one rounded box.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
pub(crate) struct GpuClip {
    /// min x, min y, max x, max y
    pub bounds: [f32; 4],
    /// x, y, w, h
    pub round: [f32; 4],
    pub radii: [f32; 4],
    /// Like `bounds`, but shadows may reach a little further.
    pub soft: [f32; 4],
    /// Box whose edges fade out, and how far the fade reaches from each side.
    pub fade_box: [f32; 4],
    pub fade: [f32; 4],
}

/// Mirrors `Shape` in `glass.wgsl`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Pod, Zeroable)]
pub(crate) struct GpuGlassShape {
    pub rect: [f32; 4],
    pub radii: [f32; 4],
    pub tint: [f32; 4],
}

/// Mirrors `Glass` in `glass.wgsl`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Pod, Zeroable)]
pub(crate) struct GpuGlass {
    /// Union of the shapes: x, y, w, h.
    pub bounds: [f32; 4],
    pub start: u32,
    pub count: u32,
    pub merge: f32,
    pub clip: u32,
    /// blur, refraction, bezel, dispersion
    pub lens: [f32; 4],
    /// saturation, brightness, rim, glow
    pub light: [f32; 4],
    /// alpha, blur, offset y, legibility
    pub shadow: [f32; 4],
    /// x, y, strength, radius of the light under the pointer
    pub touch: [f32; 4],
    /// amount (0 invisible .. 1), opacity, dark (0 light .. 1), strength of the grain
    pub mix: [f32; 4],
    /// Colours of its own at both ends of a gradient.
    pub fill: [f32; 4],
    pub fill2: [f32; 4],
    /// How they are used, see [`GpuGlass::SHOWS`], and the direction of the gradient.
    pub body: [f32; 2],
    pub _pad: [f32; 2],
}

impl GpuGlass {
    /// It shows what is behind it, ...
    pub const SHOWS: f32 = 0.0;
    /// ... with its colours laid over that, ...
    pub const WASHED: f32 = 1.0;
    /// ... or only its colours.
    pub const FILLED: f32 = 2.0;

    /// Whether what is behind it goes into it.
    pub fn sees(&self) -> bool {
        self.body[0] != GpuGlass::FILLED
    }
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub(crate) struct MeshVertex {
    pub pos: [f32; 2],
    pub color: [f32; 4],
    pub clip: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Batch {
    /// Range of `prims`, and the picture they sample, if any.
    Prims { start: u32, end: u32, image: Option<u64> },
    /// Range of `indices`.
    Mesh { start: u32, end: u32 },
}

#[derive(Default)]
pub(crate) struct Layer {
    pub glass: Vec<GpuGlass>,
    pub batches: Vec<Batch>,
}

/// Everything to draw this frame.
#[derive(Default)]
pub(crate) struct DrawList {
    pub layers: Vec<Layer>,
    pub shapes: Vec<GpuGlassShape>,
    pub clips: Vec<GpuClip>,
    /// Per-layer lists; the renderer lays them out one after another.
    pub prims: Vec<Vec<Prim>>,
    /// Shapes that stand in for glass, until [`DrawList::settle`] puts them below all others.
    under: Vec<Vec<Prim>>,
    pub vertices: Vec<MeshVertex>,
    pub indices: Vec<Vec<u32>>,
    pub images: Vec<Image>,
}

/// More layers than this are drawn into the top one.
const MAX_LAYERS: usize = 24;

impl DrawList {
    pub fn clear(&mut self) {
        for l in &mut self.layers {
            l.glass.clear();
            l.batches.clear();
        }
        self.prims.iter_mut().chain(&mut self.under).for_each(Vec::clear);
        self.indices.iter_mut().for_each(Vec::clear);
        self.shapes.clear();
        self.clips.clear();
        self.vertices.clear();
        self.images.clear();
    }
    /// Glass comes first within a layer, and so does what stands in for it.
    pub fn settle(&mut self) {
        for (i, under) in self.under.iter_mut().enumerate().filter(|(_, u)| !u.is_empty()) {
            let n = under.len() as u32;
            under.append(&mut self.prims[i]);
            std::mem::swap(under, &mut self.prims[i]);
            let batches = &mut self.layers[i].batches;
            for b in batches.iter_mut() {
                if let Batch::Prims { start, end, .. } = b {
                    (*start, *end) = (*start + n, *end + n);
                }
            }
            match batches.first_mut() {
                Some(Batch::Prims { start, .. }) => *start = 0,
                _ => batches.insert(0, Batch::Prims { start: 0, end: n, image: None }),
            }
        }
    }
    /// Move everything by so many pixels.
    pub fn shift(&mut self, x: f32, y: f32) {
        let boxed = |r: &mut [f32; 4]| (r[0], r[1]) = (r[0] + x, r[1] + y);
        let corners = |r: &mut [f32; 4]| *r = [r[0] + x, r[1] + y, r[2] + x, r[3] + y];
        self.prims.iter_mut().flatten().for_each(|p| boxed(&mut p.rect));
        for g in self.layers.iter_mut().flat_map(|l| &mut l.glass) {
            boxed(&mut g.bounds);
            boxed(&mut g.touch);
        }
        self.shapes.iter_mut().for_each(|s| boxed(&mut s.rect));
        self.vertices.iter_mut().for_each(|v| v.pos = [v.pos[0] + x, v.pos[1] + y]);
        for c in &mut self.clips {
            boxed(&mut c.round);
            [&mut c.bounds, &mut c.soft, &mut c.fade_box].into_iter().for_each(corners);
        }
    }
    /// Where there is more than shadow and text.
    pub fn solid(&self) -> impl Iterator<Item = Rect> {
        let full = |r: [f32; 4]| rect(r[0], r[1], r[2], r[3]);
        let glass = self.layers.iter().flat_map(|l| &l.glass).filter(|g| g.mix[0] * g.mix[1] > 0.5);
        let drops = glass.flat_map(|g| &self.shapes[g.start as usize..(g.start + g.count) as usize]).map(move |s| full(s.rect));
        let filled = |p: &&Prim| matches!(p.kind, kind::FILL | kind::IMAGE) && p.color[3].max(p.color2[3]) > 0.5 && p.rect[2].min(p.rect[3]) > 6.0;
        drops.chain(self.prims.iter().flatten().filter(filled).map(move |p| full(p.rect)))
    }
    fn ensure(&mut self, layer: usize) {
        while self.layers.len() <= layer {
            self.layers.push(Layer::default());
            self.prims.push(Vec::new());
            self.indices.push(Vec::new());
        }
    }
}

/// Moves, scales and fades everything drawn while it is active.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Transform {
    pub scale: f32,
    pub translate: Vec2,
    pub opacity: f32,
}

impl Transform {
    pub const IDENTITY: Transform = Transform { scale: 1.0, translate: Vec2::ZERO, opacity: 1.0 };

    /// Scale around `origin`, then move by `offset`.
    pub fn about(origin: Vec2, scale: f32, offset: Vec2, opacity: f32) -> Self {
        Transform { scale, translate: origin - origin * scale + offset, opacity }
    }
    /// Apply `inner` first, then `self`.
    pub fn then_inner(&self, inner: &Transform) -> Transform {
        Transform {
            scale: self.scale * inner.scale,
            translate: inner.translate * self.scale + self.translate,
            opacity: self.opacity * inner.opacity,
        }
    }
    pub fn point(&self, p: Vec2) -> Vec2 {
        p * self.scale + self.translate
    }
    pub fn rect(&self, r: Rect) -> Rect {
        Rect::from_min_size(self.point(r.min()), r.size() * self.scale)
    }
    pub fn inverse_point(&self, p: Vec2) -> Vec2 {
        (p - self.translate) / self.scale.max(1e-4)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct ClipState {
    /// Window coordinates, after transforms.
    pub bounds: Rect,
    pub round: Rect,
    pub radii: Radii,
    pub soft: Rect,
    pub fade_box: Rect,
    pub fade: Edges,
}

impl ClipState {
    pub const NONE: ClipState = ClipState {
        bounds: Rect::EVERYTHING,
        round: Rect::EVERYTHING,
        radii: Radii::ZERO,
        soft: Rect::EVERYTHING,
        fade_box: Rect::EVERYTHING,
        fade: Edges::ZERO,
    };
}

/// How a node cuts off its children.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct ClipSpec {
    pub radii: Radii,
    /// Fade out over this distance instead of cutting hard.
    pub fade: Edges,
    /// How far shadows of the children may reach beyond the edge.
    pub bleed: Edges,
}

/// A soft shadow.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shadow {
    pub color: Color,
    pub blur: f32,
    pub offset: Vec2,
    pub spread: f32,
}

impl Shadow {
    pub fn new(color: Color, blur: f32, offset_y: f32) -> Self {
        Shadow { color, blur, offset: vec2(0.0, offset_y), spread: 0.0 }
    }
}

/// One drop of glass inside a group. Drops that come close flow together.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Blob {
    pub rect: Rect,
    pub radii: Radii,
    /// Replaces the material's tint for this drop; colours mix where drops meet.
    pub tint: Option<Color>,
}

impl Blob {
    pub fn new(rect: Rect, radii: impl Into<Radii>) -> Self {
        Blob { rect, radii: radii.into(), tint: None }
    }
    pub fn tint(mut self, c: Color) -> Self {
        self.tint = Some(c);
        self
    }
}

/// State of a glass surface that changes from frame to frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GlassState {
    /// 0 is invisible, 1 is fully formed. In between the glass condenses out of
    /// the backdrop instead of fading like a picture.
    pub amount: f32,
    /// Light that follows the pointer: position and strength.
    pub touch: Option<(Vec2, f32)>,
}

impl Default for GlassState {
    fn default() -> Self {
        GlassState { amount: 1.0, touch: None }
    }
}

/// Draws shapes, text, pictures and glass. Coordinates are logical pixels in the
/// window, the same space as the rectangle a widget is given.
pub struct Painter<'a> {
    pub(crate) list: &'a mut DrawList,
    pub(crate) text: &'a mut TextSystem,
    pub(crate) layer: usize,
    pub(crate) top_layer: usize,
    pub(crate) clip: ClipState,
    pub(crate) transform: Transform,
    /// Physical pixels per logical pixel.
    pub(crate) sf: f32,
    /// Draw glass inside glass as flat shapes.
    pub(crate) flat_nested: bool,
    /// What is drawn now stands in for glass.
    pub(crate) under: bool,
    /// How dark the theme of the node is that is being painted. Glass keeps text readable by it.
    pub(crate) dark: f32,
    pub(crate) window: Rect,
}

impl Painter<'_> {
    /// Physical pixels per logical pixel. One physical pixel is `1.0 / scale_factor()`.
    pub fn scale_factor(&self) -> f32 {
        self.sf
    }
    /// Opacity from enclosing transforms.
    pub fn opacity(&self) -> f32 {
        self.transform.opacity
    }

    // --- State ---------------------------------------------------------------

    /// Draw on the next layer up, so glass drawn inside bends what is around it.
    pub fn raised<R>(&mut self, f: impl FnOnce(&mut Self) -> R) -> R {
        let before = self.layer;
        self.layer = (self.layer + 1).min(MAX_LAYERS - 1);
        self.top_layer = self.top_layer.max(self.layer);
        let r = f(self);
        self.layer = before;
        r
    }
    pub fn with_opacity<R>(&mut self, opacity: f32, f: impl FnOnce(&mut Self) -> R) -> R {
        self.with_transform(Transform { opacity: opacity.clamp(0.0, 1.0), ..Transform::IDENTITY }, f)
    }
    pub fn with_scale<R>(&mut self, origin: Vec2, scale: f32, f: impl FnOnce(&mut Self) -> R) -> R {
        self.with_transform(Transform::about(origin, scale, Vec2::ZERO, 1.0), f)
    }
    pub fn with_transform<R>(&mut self, t: Transform, f: impl FnOnce(&mut Self) -> R) -> R {
        let before = self.transform;
        self.transform = before.then_inner(&t);
        let r = f(self);
        self.transform = before;
        r
    }
    pub fn with_clip<R>(&mut self, r: Rect, radii: impl Into<Radii>, f: impl FnOnce(&mut Self) -> R) -> R {
        let before = self.clip;
        self.push_clip(r, ClipSpec { radii: radii.into(), ..Default::default() });
        let out = f(self);
        self.clip = before;
        out
    }
    /// Let what is drawn vanish softly towards the edges of a rectangle.
    pub(crate) fn with_fade<R>(&mut self, r: Rect, fade: Edges, f: impl FnOnce(&mut Self) -> R) -> R {
        let before = self.clip;
        self.push_clip(r, ClipSpec { fade, ..Default::default() });
        let out = f(self);
        self.clip = before;
        out
    }
    pub(crate) fn push_clip(&mut self, r: Rect, c: ClipSpec) {
        let r = self.transform.rect(r);
        let k = self.transform.scale;
        let (b, p) = (c.bleed, r.min());
        let soft = rect(p.x - b.left * k, p.y - b.top * k, r.w + (b.left + b.right) * k, r.h + (b.top + b.bottom) * k);
        self.clip.soft = self.clip.bounds.intersect(&soft);
        self.clip.bounds = self.clip.bounds.intersect(&r);
        if c.radii.max() > 0.0 {
            self.clip.round = r;
            self.clip.radii = c.radii.scale(k).clamp_to(r.size());
        }
        if c.fade != Edges::ZERO {
            self.clip.fade_box = r;
            self.clip.fade = Edges::new(c.fade.left * k, c.fade.top * k, c.fade.right * k, c.fade.bottom * k);
        }
    }
    /// Whether a rectangle can be seen at all; skip expensive drawing if not.
    pub fn is_visible(&self, r: Rect) -> bool {
        let r = self.transform.rect(r);
        self.transform.opacity > 0.001 && r.intersects(&self.clip.bounds) && r.intersects(&self.window)
    }

    // --- Shapes --------------------------------------------------------------

    pub fn rect(&mut self, r: Rect, radii: impl Into<Radii>, fill: impl Into<Fill>) {
        let (color, color2, angle) = split_fill(fill.into());
        self.prim(r, radii.into(), 0.0, Prim { color, color2, params: [angle, 0.0, 0.0, 0.0], kind: kind::FILL, ..Default::default() });
    }
    /// An outline drawn inside the rectangle.
    pub fn stroke(&mut self, r: Rect, radii: impl Into<Radii>, width: f32, fill: impl Into<Fill>) {
        let (color, color2, angle) = split_fill(fill.into());
        let w = width * self.transform.scale * self.sf;
        self.prim(r, radii.into(), 0.0, Prim { color, color2, params: [angle, w, 0.0, 0.0], kind: kind::STROKE, ..Default::default() });
    }
    pub fn circle(&mut self, center: Vec2, radius: f32, fill: impl Into<Fill>) {
        self.rect(Rect::from_center_size(center, Vec2::splat(radius * 2.0)), radius, fill);
    }
    pub fn shadow(&mut self, r: Rect, radii: impl Into<Radii>, s: Shadow) {
        let sigma = (s.blur * 0.5).max(0.01) * self.transform.scale * self.sf;
        let radii = Radii(radii.into().0.map(|v| if v > 0.0 { v + s.spread } else { 0.0 }));
        self.prim(
            r.expand(s.spread).translate(s.offset),
            radii,
            s.blur * 1.5,
            Prim { color: s.color.to_array(), params: [0.0, 0.0, sigma, 0.0], kind: kind::SHADOW, ..Default::default() },
        );
    }
    /// A shadow falling into the shape from its edges.
    pub fn inset_shadow(&mut self, r: Rect, radii: impl Into<Radii>, s: Shadow) {
        let k = self.transform.scale * self.sf;
        let sigma = (s.blur * 0.5).max(0.01) * k;
        self.prim(
            r,
            radii.into(),
            0.0,
            Prim { color: s.color.to_array(), params: [s.offset.x * k, s.offset.y * k, sigma, 0.0], kind: kind::INSET_SHADOW, ..Default::default() },
        );
    }
    /// A soft round light at `center`, clipped to the rectangle.
    pub fn spotlight(&mut self, r: Rect, radii: impl Into<Radii>, center: Vec2, radius: f32, color: Color) {
        self.spot(r, radii.into(), center, radius, color, 0.0, kind::SPOT);
    }
    /// An outline that is only lit near `center`.
    pub fn spotlight_stroke(&mut self, r: Rect, radii: impl Into<Radii>, width: f32, center: Vec2, radius: f32, color: Color) {
        self.spot(r, radii.into(), center, radius, color, width, kind::SPOT_STROKE);
    }
    #[allow(clippy::too_many_arguments)]
    fn spot(&mut self, r: Rect, radii: Radii, center: Vec2, radius: f32, color: Color, width: f32, kind: u32) {
        let k = self.transform.scale * self.sf;
        let d = (center - r.center()) * k;
        self.prim(
            r,
            radii,
            0.0,
            Prim { color: color.to_array(), params: [d.x, d.y, (radius * k).max(0.01), width * k], kind, ..Default::default() },
        );
    }
    /// Part of a ring with round ends. Angles in radians, clockwise, 0 at the right.
    /// The fill runs along the arc.
    pub fn arc(&mut self, center: Vec2, radius: f32, width: f32, start: f32, sweep: f32, fill: impl Into<Fill>) {
        if sweep.abs() < 1e-4 || radius <= 0.0 {
            return;
        }
        let (start, sweep) = if sweep < 0.0 { (start + sweep, -sweep) } else { (start, sweep) };
        let (color, color2, _) = split_fill(fill.into());
        let k = self.transform.scale * self.sf;
        self.prim(
            Rect::from_center_size(center, Vec2::splat((radius + width * 0.5) * 2.0)),
            Radii::ZERO,
            0.0,
            Prim {
                color,
                color2,
                params: [start, sweep.min(std::f32::consts::TAU), width * k, radius * k],
                kind: kind::ARC,
                ..Default::default()
            },
        );
    }
    pub fn line(&mut self, a: Vec2, b: Vec2, width: f32, color: impl Into<Color>) {
        let d = b - a;
        let r = Rect::from_center_size((a + b) * 0.5, vec2(d.length() + width, width));
        self.prim_rotated(r, Radii::all(width * 0.5), d.angle(), Prim { color: color.into().to_array(), color2: [0.0; 4], params: [f32::NAN, 0.0, 0.0, 0.0], kind: kind::FILL, ..Default::default() });
    }
    /// A connected, anti-aliased line through the points.
    pub fn polyline(&mut self, points: &[Vec2], width: f32, color: Color) {
        self.polyline_colored(points, width, |_| color);
    }
    /// Like [`Painter::polyline`], with a colour per point.
    pub fn polyline_colored(&mut self, points: &[Vec2], width: f32, color: impl Fn(usize) -> Color) {
        let mut pts: Vec<(Vec2, Color)> = Vec::with_capacity(points.len());
        for (i, p) in points.iter().enumerate() {
            if pts.last().is_none_or(|l| l.0.distance(*p) > 0.01) {
                pts.push((*p, color(i)));
            }
        }
        if pts.len() < 2 {
            return;
        }
        // Four vertices per point: transparent, solid, solid, transparent.
        let aa = 1.0 / (self.sf * self.transform.scale).max(0.01);
        let half = (width * 0.5 - aa * 0.5).max(aa * 0.25);
        let mut v = Vec::with_capacity(pts.len() * 4);
        let mut idx = Vec::with_capacity(pts.len() * 18);
        let n = pts.len();
        for i in 0..n {
            let (p, c) = pts[i];
            let before = if i > 0 { (p - pts[i - 1].0).normalized() } else { Vec2::ZERO };
            let after = if i + 1 < n { (pts[i + 1].0 - p).normalized() } else { Vec2::ZERO };
            let (n0, n1) = (vec2(-before.y, before.x), vec2(-after.y, after.x));
            let m = (n0 + n1).normalized();
            let m = if m == Vec2::ZERO { n0 } else { m };
            // Miter, limited so sharp corners do not shoot out.
            let miter = 1.0 / m.dot(if i + 1 < n { n1 } else { n0 }).abs().max(0.4);
            let (solid, soft) = (m * (half * miter), m * ((half + aa) * miter));
            let clear = c.with_alpha(0.0);
            v.extend([(p - soft, clear), (p - solid, c), (p + solid, c), (p + soft, clear)]);
            if i + 1 < n {
                let b = (i * 4) as u32;
                for k in 0..3 {
                    idx.extend([b + k, b + k + 1, b + k + 4, b + k + 1, b + k + 5, b + k + 4]);
                }
            }
        }
        self.mesh(&v, &idx);
        if width > 2.0 {
            self.circle(pts[0].0, width * 0.5, pts[0].1);
            self.circle(pts[n - 1].0, width * 0.5, pts[n - 1].1);
        }
    }
    /// Triangles with a colour per corner. Edges are not smoothed.
    pub fn mesh(&mut self, vertices: &[(Vec2, Color)], indices: &[u32]) {
        if self.transform.opacity <= 0.001 || indices.is_empty() {
            return;
        }
        let clip = self.clip_index();
        let base = self.list.vertices.len() as u32;
        let (t, sf) = (self.transform, self.sf);
        self.list.vertices.extend(vertices.iter().map(|(p, c)| {
            let p = t.point(*p) * sf;
            MeshVertex { pos: [p.x, p.y], color: c.fade(t.opacity).to_array(), clip }
        }));
        self.list.ensure(self.layer);
        let idx = &mut self.list.indices[self.layer];
        let start = idx.len() as u32;
        idx.extend(indices.iter().filter(|i| (**i as usize) < vertices.len()).map(|i| i + base));
        // Dropping a bad index would shift every later triangle.
        idx.truncate(start as usize + (idx.len() - start as usize) / 3 * 3);
        let end = idx.len() as u32;
        match self.list.layers[self.layer].batches.last_mut() {
            Some(Batch::Mesh { end: e, .. }) if *e == start => *e = end,
            _ => self.list.layers[self.layer].batches.push(Batch::Mesh { start, end }),
        }
    }

    // --- Text, icons, pictures -----------------------------------------------

    /// Lay out text without drawing it.
    pub fn layout_text(&mut self, spec: &TextSpec, max_width: Option<f32>) -> Rc<TextLayout> {
        self.text.layout(spec, max_width)
    }
    /// Draw laid-out text with its top-left corner at `pos`.
    pub fn text(&mut self, layout: &TextLayout, pos: Vec2, color: Color) {
        if !self.is_visible(Rect::from_min_size(pos, layout.size).expand(8.0)) {
            return;
        }
        let (s, shift) = (self.transform.scale, self.transform.translate * self.sf);
        let k = s * self.sf;
        // Text at rest sits on whole pixels. A movement carries it along from there, so
        // that it neither jumps nor turns from soft to sharp when the movement ends.
        // Glyphs come in steps of size, see `TextSystem::glyph`; `grow` fills the gaps.
        let step = |v: f32| v / ((v * 4.0).round() / 4.0).max(0.25);
        let clip = self.clip_index();
        let seen = self.clip.bounds.intersect(&self.window);
        let (min, max) = (seen.min() * self.sf, seen.max() * self.sf);
        for g in &layout.glyphs {
            let o = self.transform.point(pos + g.pos) * self.sf;
            let extent = g.font_size * k * 1.6;
            if o.y + extent < min.y || o.y - extent > max.y || o.x + extent < min.x || o.x - extent > max.x {
                continue;
            }
            let rest = (pos + g.pos) * self.sf;
            let frac = rest.x - rest.x.floor();
            let (x, y) = (rest.x.floor() * s + frac * (s - 1.0) + shift.x, rest.y.round() * s + shift.y);
            let grow = if s == 1.0 { 1.0 } else { step(g.font_size * k) / step(g.font_size * self.sf) };
            let Some((slot, off, is_color)) = self.text.glyph(g, k, frac) else { continue };
            let c = g.color.map_or(color, |c| c.fade(color.a)).fade(self.transform.opacity);
            self.push(Prim {
                rect: [x + off.x * grow, y + off.y * grow, slot.w as f32 * grow, slot.h as f32 * grow],
                color: c.to_array(),
                uv: slot_uv(slot),
                kind: if is_color { kind::COLOR_GLYPH } else { kind::GLYPH },
                clip,
                ..Default::default()
            }, None);
        }
        for (r, c) in &layout.underlines {
            self.rect(r.translate(pos), 0.0, c.map_or(color, |c| c.fade(color.a)));
        }
    }
    /// Draw a single line of text centred in a rectangle, shortened if needed.
    pub fn text_centered(&mut self, spec: &TextSpec, r: Rect, color: Color) {
        let mut spec = spec.clone();
        spec.max_lines = spec.max_lines.or(Some(1));
        let l = self.text.layout(&spec, Some(r.w));
        self.text(&l, r.center() - l.size * 0.5, color);
    }
    /// Draw an icon in the largest centred square.
    pub fn icon(&mut self, icon: Icon, r: Rect, color: Color) {
        self.icon_rotated(icon, r, color, 0.0);
    }
    /// `angle` in radians, clockwise around the centre.
    pub fn icon_rotated(&mut self, icon: Icon, r: Rect, color: Color, angle: f32) {
        let side = r.w.min(r.h);
        if side <= 0.0 || !self.is_visible(r) {
            return;
        }
        let k = self.transform.scale * self.sf;
        let px = ((side * k).round() as u32).clamp(1, 512);
        let Some(slot) = self.text.icon(icon, px) else { return };
        // Like text, it is carried along from its place on whole pixels.
        let whole = (side * self.sf).round().max(1.0);
        let at = r.center() * self.sf - Vec2::splat(whole * 0.5);
        let size = whole * self.transform.scale;
        let o = vec2(at.x.round(), at.y.round()) * self.transform.scale + self.transform.translate * self.sf;
        let clip = self.clip_index();
        self.push(Prim {
            rect: [o.x, o.y, size, size],
            color: color.fade(self.transform.opacity).to_array(),
            uv: slot_uv(slot),
            kind: kind::GLYPH,
            clip,
            rotation: angle,
            ..Default::default()
        }, None);
    }
    pub fn image(&mut self, img: &Image, r: Rect, radii: impl Into<Radii>, fit: Fit) {
        self.image_tinted(img, r, radii, fit, Color::WHITE);
    }
    /// Draw a picture multiplied by a colour.
    pub fn image_tinted(&mut self, img: &Image, r: Rect, radii: impl Into<Radii>, fit: Fit, tint: Color) {
        if r.is_empty() || !self.is_visible(r) {
            return;
        }
        let (iw, ih) = (img.width() as f32, img.height() as f32);
        let (mut r, mut uv) = (r, [0.0, 0.0, 1.0, 1.0]);
        let (box_ar, img_ar) = (r.w / r.h, iw / ih);
        match fit {
            Fit::Cover | Fit::Tile => {
                if img_ar > box_ar {
                    let w = box_ar / img_ar;
                    uv = [(1.0 - w) * 0.5, 0.0, w, 1.0];
                } else {
                    let h = img_ar / box_ar;
                    uv = [0.0, (1.0 - h) * 0.5, 1.0, h];
                }
            }
            Fit::Contain => {
                let size = if img_ar > box_ar { vec2(r.w, r.w / img_ar) } else { vec2(r.h * img_ar, r.h) };
                r = Rect::from_center_size(r.center(), size);
            }
            Fit::Stretch => {}
        }
        if !self.list.images.contains(img) {
            self.list.images.push(img.clone());
        }
        let p = self.finish(r, radii.into(), 0.0, Prim { color: tint.to_array(), uv, kind: kind::IMAGE, image: img.id() as u32, ..Default::default() });
        self.push(p, Some(img.id()));
    }

    // --- Glass ---------------------------------------------------------------

    /// A single glass surface.
    pub fn glass(&mut self, r: Rect, radii: impl Into<Radii>, glass: &Glass, state: GlassState) {
        self.glass_group(&[Blob::new(r, radii)], 0.0, glass, state);
    }
    /// Several drops sharing one material. Drops closer than about `merge` pixels
    /// flow into each other like liquid. At most 16 in one call; more are left out.
    pub fn glass_group(&mut self, blobs: &[Blob], merge: f32, glass: &Glass, state: GlassState) {
        let amount = state.amount.clamp(0.0, 1.5);
        let opacity = self.transform.opacity;
        let blobs: Vec<&Blob> = blobs.iter().filter(|b| b.rect.w > 0.1 && b.rect.h > 0.1).take(16).collect();
        if blobs.is_empty() || amount <= 0.001 || opacity <= 0.001 {
            return;
        }
        // One that shows nothing of what is behind it is cheap as it is.
        if self.flat_nested && !glass.is_fill() && self.layer > 1 && blobs.iter().all(|b| b.rect.w.min(b.rect.h) < 64.0) {
            self.under = true;
            for b in blobs {
                self.glass_flat(b.rect, b.radii, &Glass { tint: b.tint.unwrap_or(glass.tint), ..*glass }, amount);
            }
            self.under = false;
            return;
        }
        let bounds = blobs.iter().skip(1).fold(blobs[0].rect, |a, b| a.union(&b.rect));
        if !self.is_visible(bounds.expand(glass.shadow_blur * 2.0 + glass.shadow_y.abs())) {
            return;
        }
        let k = self.transform.scale * self.sf;
        let start = self.list.shapes.len() as u32;
        for b in &blobs {
            let r = self.transform.rect(b.rect);
            let radii = b.radii.clamp_to(b.rect.size()).scale(k);
            self.list.shapes.push(GpuGlassShape {
                rect: scaled(r, self.sf),
                radii: radii.0,
                tint: b.tint.unwrap_or(glass.tint).to_array(),
            });
        }
        let small = blobs.iter().map(|b| b.rect.w.min(b.rect.h)).fold(f32::MAX, f32::min);
        // The rim may not reach past the middle, or the lens would fold over.
        let bezel = glass.bezel.min(small * 0.5);
        let refraction = glass.refraction * (bezel / glass.bezel.max(0.01));
        let touch = state.touch.map_or([0.0; 4], |(p, s)| {
            let p = self.transform.point(p) * self.sf;
            [p.x, p.y, s, (small * 1.1).clamp(40.0, 190.0) * k]
        });
        let clip = self.clip_index();
        let (body, fill) = match glass.body {
            Body::Glass => (GpuGlass::SHOWS, Fill::Solid(Color::TRANSPARENT)),
            Body::Wash(f) => (GpuGlass::WASHED, f),
            Body::Fill(f) => (GpuGlass::FILLED, f),
        };
        let angle = if let Fill::Linear { angle, .. } = fill { angle } else { 0.0 };
        let [fill, fill2] = fill.ends().map(Color::to_array);
        let g = GpuGlass {
            bounds: scaled(self.transform.rect(bounds), self.sf),
            start,
            count: blobs.len() as u32,
            merge: merge * k,
            clip,
            lens: [glass.blur * k, refraction * k, bezel * k, glass.dispersion],
            light: [glass.saturation, glass.brightness, glass.rim, glass.glow],
            shadow: [glass.shadow, glass.shadow_blur * k, glass.shadow_y * k, glass.legibility],
            touch,
            mix: [amount, opacity, self.dark, glass.grain],
            fill,
            fill2,
            body: [body, angle],
            _pad: [0.0; 2],
        };
        self.list.ensure(self.layer);
        self.list.layers[self.layer].glass.push(g);
    }
    /// A cheap stand-in for glass: tint, rim light and shadow without refraction.
    pub fn glass_flat(&mut self, r: Rect, radii: impl Into<Radii>, glass: &Glass, amount: f32) {
        let radii = radii.into();
        self.with_opacity(amount, |p| {
            if glass.shadow > 0.0 {
                p.shadow(r, radii, Shadow::new(Color::black(glass.shadow * 0.7), glass.shadow_blur, glass.shadow_y));
            }
            if let Some(f) = glass.body.fill() {
                p.rect(r, radii, f);
            }
            p.rect(r, radii, glass.tint);
            p.rect(r, radii, Fill::vertical(Color::white(0.10 * glass.glow), Color::white(0.0)));
            let w = 1.0;
            p.stroke(r, radii, w, Fill::Linear { from: Color::white(0.42 * glass.rim), to: Color::white(0.10 * glass.rim), angle: 1.1 });
        });
    }

    // --- Internals -----------------------------------------------------------

    fn clip_index(&mut self) -> u32 {
        let sf = self.sf;
        let c = self.clip;
        let corners = |b: Rect| [b.x * sf, b.y * sf, b.right() * sf, b.bottom() * sf];
        let g = GpuClip {
            bounds: corners(c.bounds),
            round: scaled(c.round, sf),
            radii: c.radii.scale(sf).0,
            soft: corners(c.soft),
            fade_box: corners(c.fade_box),
            fade: [c.fade.left * sf, c.fade.top * sf, c.fade.right * sf, c.fade.bottom * sf],
        };
        // Neighbouring shapes nearly always share their clip.
        if let Some(i) = self.list.clips.iter().rev().take(8).position(|x| *x == g) {
            return (self.list.clips.len() - 1 - i) as u32;
        }
        self.list.clips.push(g);
        (self.list.clips.len() - 1) as u32
    }
    fn finish(&mut self, r: Rect, radii: Radii, rotation: f32, mut p: Prim) -> Prim {
        let radii = radii.clamp_to(r.size()).scale(self.transform.scale * self.sf);
        p.rect = scaled(self.transform.rect(r), self.sf);
        p.radii = radii.0;
        p.color[3] *= self.transform.opacity;
        p.color2[3] *= self.transform.opacity;
        p.rotation = rotation;
        p.clip = self.clip_index();
        p
    }
    fn prim(&mut self, r: Rect, radii: Radii, margin: f32, p: Prim) {
        if r.w <= 0.0 || r.h <= 0.0 || !self.is_visible(r.expand(margin)) {
            return;
        }
        let p = self.finish(r, radii, 0.0, p);
        self.push(p, None);
    }
    fn prim_rotated(&mut self, r: Rect, radii: Radii, angle: f32, mut p: Prim) {
        if !self.is_visible(r.expand(r.w.max(r.h))) {
            return;
        }
        if p.params[0].is_nan() {
            // Solid.
            p.params[0] = 0.0;
            p.color2 = p.color;
        }
        let p = self.finish(r, radii, angle, p);
        self.push(p, None);
    }
    fn push(&mut self, p: Prim, image: Option<u64>) {
        if p.color[3] <= 0.0005 && p.color2[3] <= 0.0005 {
            return;
        }
        self.list.ensure(self.layer);
        if self.under {
            let under = &mut self.list.under;
            under.resize_with(under.len().max(self.layer + 1), Vec::new);
            return under[self.layer].push(p);
        }
        let prims = &mut self.list.prims[self.layer];
        let i = prims.len() as u32;
        prims.push(p);
        if let Some(Batch::Prims { end, image: b, .. }) = self.list.layers[self.layer].batches.last_mut()
            && *end == i
            // Shapes without a picture can join any batch.
            && (image.is_none() || *b == image || b.is_none())
        {
            *end = i + 1;
            *b = b.or(image);
            return;
        }
        self.list.layers[self.layer].batches.push(Batch::Prims { start: i, end: i + 1, image });
    }
}

fn scaled(r: Rect, sf: f32) -> [f32; 4] {
    let r = rect(r.x * sf, r.y * sf, r.w * sf, r.h * sf);
    [r.x, r.y, r.w, r.h]
}

fn slot_uv(s: AtlasSlot) -> [f32; 4] {
    [s.x as f32, s.y as f32, s.w as f32, s.h as f32]
}

fn split_fill(f: Fill) -> ([f32; 4], [f32; 4], f32) {
    match f {
        Fill::Solid(c) => (c.to_array(), c.to_array(), 0.0),
        Fill::Linear { from, to, angle } => (from.to_array(), to.to_array(), angle),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn transforms_nest() {
        let outer = Transform::about(vec2(10.0, 10.0), 2.0, Vec2::ZERO, 0.5);
        let inner = Transform::about(vec2(0.0, 0.0), 1.0, vec2(3.0, 0.0), 0.5);
        let t = outer.then_inner(&inner);
        let p = vec2(5.0, 7.0);
        assert_eq!(t.point(p), outer.point(inner.point(p)));
        assert_eq!(t.opacity, 0.25);
        let back = t.inverse_point(t.point(p));
        assert!((back.x - p.x).abs() < 1e-4 && (back.y - p.y).abs() < 1e-4);
    }

    #[test]
    fn scale_about_keeps_origin() {
        let o = vec2(40.0, 50.0);
        assert_eq!(Transform::about(o, 0.5, Vec2::ZERO, 1.0).point(o), o);
    }

    #[test]
    fn only_the_visible_part_of_a_long_line_is_drawn() {
        use crate::testing::Harness;
        let mut t = Harness::new(400.0, 300.0);
        let long = "The quick brown fox ".repeat(2000);
        let drawn = |t: &Harness| t.ui.list.prims.iter().map(Vec::len).sum::<usize>();
        t.settle(&mut |ui| ui.text_node(crate::id::Id::new("line"), crate::style::Style::row(), TextSpec::new(long.as_str(), crate::text::TextStyle::new(14.0, 400)), Color::WHITE));
        assert!((20..400).contains(&drawn(&t)), "{} shapes for one line", drawn(&t));
        t.settle(&mut |ui| ui.label(long.as_str()));
        assert!((400..6000).contains(&drawn(&t)), "{} shapes for one page", drawn(&t));
    }
}
