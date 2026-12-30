// Shared by every shader. All positions are physical pixels, y down.

struct Globals {
    size: vec2f,
    sf: f32,
    time: f32,
    pointer: vec2f,
    // 0 when the pointer is outside the window, 1 inside, animated in between.
    pointer_on: f32,
    _pad: f32,
    // Unit vector pointing towards the light.
    light: vec2f,
    _pad2: vec2f,
}

struct Clip {
    bounds: vec4f,
    round: vec4f,
    radii: vec4f,
    soft: vec4f,
    fade_box: vec4f,
    fade: vec4f,
}

@group(0) @binding(0) var<uniform> G: Globals;
@group(0) @binding(1) var<storage, read> CLIPS: array<Clip>;
@group(0) @binding(2) var LINEAR: sampler;

fn to_ndc(p: vec2f) -> vec4f {
    return vec4f(p.x / G.size.x * 2.0 - 1.0, 1.0 - p.y / G.size.y * 2.0, 0.0, 1.0);
}

fn corner(i: u32) -> vec2f {
    return vec2f(f32(i & 1u), f32(i >> 1u));
}

// Signed distance to a rounded box with continuous-curvature corners: the
// exponent grows with the length of the straight edges, so pills stay circular.
fn sd_box(p: vec2f, half: vec2f, radii: vec4f) -> f32 {
    let r0 = select(select(radii.x, radii.y, p.x > 0.0), select(radii.w, radii.z, p.x > 0.0), p.y > 0.0);
    let m = max(min(half.x, half.y), 0.001);
    let k = clamp(1.0 - r0 / m, 0.0, 1.0);
    let r = min(r0 * (1.0 + 0.22 * k), m);
    let q = abs(p) - half + r;
    let inside = min(max(q.x, q.y), 0.0);
    let o = max(q, vec2f(0.0));
    if (o.x <= 0.0 || o.y <= 0.0 || k < 0.02) {
        return inside + length(o) - r;
    }
    let n = 2.0 + 0.75 * k;
    return inside + pow(pow(o.x, n) + pow(o.y, n), 1.0 / n) - r;
}

fn coverage(d: f32) -> f32 {
    return clamp(0.5 - d, 0.0, 1.0);
}

fn clip_in(i: u32, p: vec2f, bounds: vec4f, fading: vec4f) -> f32 {
    let c = CLIPS[i];
    let e = min(p - bounds.xy, bounds.zw - p) + 0.5;
    var a = clamp(min(e.x, e.y), 0.0, 1.0);
    let f = clamp(vec4f(p - c.fade_box.xy, c.fade_box.zw - p) / max(c.fade, vec4f(0.001)), vec4f(0.0), vec4f(1.0));
    let s = select(vec4f(1.0), 1.0 - (1.0 - f * f * (3.0 - 2.0 * f)) * fading, c.fade > vec4f(0.0));
    a *= s.x * s.y * s.z * s.w;
    if (max(max(c.radii.x, c.radii.y), max(c.radii.z, c.radii.w)) > 0.0) {
        let h = c.round.zw * 0.5;
        a *= coverage(sd_box(p - c.round.xy - h, h, c.radii));
    }
    return a;
}

fn clip_alpha(i: u32, p: vec2f) -> f32 {
    return clip_in(i, p, CLIPS[i].bounds, vec4f(1.0));
}

// For shadows, which may leave a scrolling area. Where the edge has all but stopped fading
// they are there already, and do not pop up at the very end.
fn clip_shadow(i: u32, p: vec2f) -> f32 {
    return clip_in(i, p, CLIPS[i].soft, min(CLIPS[i].fade / (14.0 * G.sf), vec4f(1.0)));
}

fn to_gamma(c: vec3f) -> vec3f {
    let x = max(c, vec3f(0.0));
    return select(1.055 * pow(x, vec3f(1.0 / 2.4)) - 0.055, x * 12.92, x <= vec3f(0.0031308));
}

fn luma(c: vec3f) -> f32 {
    return dot(c, vec3f(0.2126, 0.7152, 0.0722));
}

fn rotate(p: vec2f, a: f32) -> vec2f {
    let s = sin(a);
    let c = cos(a);
    return vec2f(c * p.x - s * p.y, s * p.x + c * p.y);
}

// Area under a Gaussian, from 1 deep inside to 0 far outside.
fn gauss_edge(d: f32, sigma: f32) -> f32 {
    let x = d / (sigma * 1.41421356);
    let t = 1.0 / (1.0 + 0.3275911 * abs(x));
    let y = 1.0 - (((((1.061405429 * t - 1.453152027) * t) + 1.421413741) * t - 0.284496736) * t + 0.254829592) * t * exp(-x * x);
    return 0.5 - 0.5 * sign(x) * y;
}
