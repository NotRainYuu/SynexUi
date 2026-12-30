// The opening. One piece of `endings` (or the app's own) and one of `particles` are put behind
// this file. What starts with `i_` belongs to the library, what starts with `intro_` is there
// for the shapes of apps as well.

// Like `Uniforms` in timeline.rs.
struct IUniforms {
    res: vec4f, veil: vec4f, motes: vec4f, bits: vec4f,
    a: vec4f, b: vec4f, c: vec4f, d: vec4f,
    branch: vec4f, cell: vec4f, form: vec4f, look: vec4f, large: vec4f,
    text: vec4f, ice: vec4f, glow: vec4f, ring: vec4f, mote: vec4f, tint: vec4f,
    letters: array<vec4f, 24>, origin: array<vec4f, 24>,
}
@group(0) @binding(0) var<uniform> i_u: IUniforms;
@group(0) @binding(1) var i_glyphs: texture_2d<f32>;
@group(0) @binding(2) var i_smooth: sampler;
// The app's own ending: distance to its edge, and its colours.
@group(0) @binding(3) var i_mark: texture_2d<f32>;
@group(0) @binding(4) var i_mark_color: texture_2d<f32>;
// What the app's own particles look like.
@group(0) @binding(5) var i_sprite: texture_2d<f32>;
// The finished interface.
@group(0) @binding(6) var i_below: texture_2d<f32>;

const I_HALF = 0.8;
const I_TAU = 6.2831853;

// --- For the shapes of apps ---------------------------------------------------

// Two shapes as one, with a soft seam `k` wide.
fn intro_union(a: f32, b: f32, k: f32) -> f32 {
    let h = max(k - abs(a - b), 0.0) / k;
    return min(a, b) - h * h * k * 0.25;
}
// A line from `a` to `b` with round ends, `ra` thick at one end and `rb` at the other.
fn intro_line(p: vec2f, a: vec2f, b: vec2f, ra: f32, rb: f32) -> f32 {
    let d = b - a;
    let h = clamp(dot(p - a, d) / max(dot(d, d), 1e-6), 0.0, 1.0);
    return length(p - a - d * h) - mix(ra, rb, h);
}
// The point turned around the middle, clockwise on the screen.
fn intro_turn(p: vec2f, angle: f32) -> vec2f {
    let c = cos(angle);
    let s = sin(angle);
    return vec2f(p.x * c + p.y * s, p.y * c - p.x * s);
}
// A number in 0..1 that looks random.
fn intro_random(p: vec2f) -> f32 {
    var q = fract(vec3f(p.xyx) * 0.1031);
    q += dot(q, q.yzx + 33.33);
    return fract((q.x + q.y) * q.z);
}
// Soft hills in 0..1, about one per unit.
fn intro_noise(p: vec2f) -> f32 {
    let c = floor(p);
    let f = fract(p);
    let k = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
    let top = mix(intro_random(c), intro_random(c + vec2f(1.0, 0.0)), k.x);
    let low = mix(intro_random(c + vec2f(0.0, 1.0)), intro_random(c + vec2f(1.0, 1.0)), k.x);
    return mix(top, low, k.y);
}
// The same with ever finer detail, like a cloud.
fn intro_cloud(p: vec2f) -> f32 {
    var q = p;
    var sum = 0.0;
    var k = 0.5;
    for (var i = 0; i < 4; i++) {
        sum += k * intro_noise(q);
        q = vec2f(1.6 * q.x + 1.2 * q.y, 1.6 * q.y - 1.2 * q.x) + 17.3;
        k *= 0.5;
    }
    return sum / 0.9375;
}
// From 0 to 1 while everything leaves and the interface appears.
fn intro_leave() -> f32 { return i_u.form.z; }
// From the middle to the corner of the window.
fn intro_screen() -> vec2f { return 0.5 * i_u.res.xy / i_u.large.x; }
fn intro_text_color() -> vec3f { return i_u.text.rgb; }
fn intro_shape_color() -> vec3f { return i_u.ice.rgb; }
fn intro_glow_color() -> vec3f { return i_u.glow.rgb; }

// --- Tools --------------------------------------------------------------------

fn i_sq(x: f32) -> f32 { return x * x; }
// Unlike the one that is built in, it may run from high to low.
fn i_ss(a: f32, b: f32, x: f32) -> f32 {
    let t = clamp((x - a) / (b - a), 0.0, 1.0);
    return t * t * (3.0 - 2.0 * t);
}
fn i_mod(a: f32, b: f32) -> f32 { return a - b * floor(a / b); }
fn i_over(top: vec4f, low: vec4f) -> vec4f { return top + low * (1.0 - top.a); }

// Colours are multiplied by their alpha. On an sRGB target the graphics card blends in linear
// light, so look for the colour and alpha that come closest: the same as elsewhere on black and
// on medium grey (0.6), a little different on other colours.
fn i_emit(c: vec4f) -> vec4f {
    let o = c * i_u.cell.z;
    if (i_u.cell.w < 0.5) { return o; }
    let e = max(o.rgb, vec3f(0.0));
    let l = pow(e, vec3f(2.2));
    let k = 0.6 * clamp(1.0 - o.a, 0.0, 1.0);
    return vec4f(l, 1.0 - clamp(dot(pow(e + k, vec3f(2.2)) - l, vec3f(1.0)) / (3.0 * 0.325), 0.0, 1.0));
}

@vertex fn i_vs_full(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f {
    return vec4f(vec2f(f32((i << 1u) & 2u), f32(i & 2u)) * 2.0 - 1.0, 0.0, 1.0);
}

// --- Veil and ring: it opens from the inside of the ring ------------------------

@fragment fn i_fs_veil(@builtin(position) pos: vec4f) -> @location(0) vec4f {
    let r = length(pos.xy - 0.5 * i_u.res.xy) / i_u.res.y;
    let R = i_u.veil.y;
    let a = clamp(i_u.veil.x * (0.93 + 0.16 * r) * i_ss(R - 0.42, R + 0.02, r), 0.0, 1.0);
    let ring = exp(-i_sq((r - R) / 0.030)) * 0.30 + exp(-i_sq((r - R) / 0.13)) * 0.22;
    let noise = fract(sin(dot(pos.xy, vec2f(12.9898, 78.233))) * 43758.5453) - 0.5;
    return i_emit(vec4f(i_u.tint.rgb * a + i_u.ring.rgb * ring * i_u.veil.z * mix(1.0, 0.30, i_u.look.y) + noise / 255.0, a));
}

// --- Particles: each is a small square, and where it is depends on the time only ----

struct IMote {
    // Where, in parts of the window.
    p: vec2f,
    // Logical pixels, along `angle` and across.
    size: vec2f,
    angle: f32,
    alpha: f32,
    // Where its edge begins, from 0, all soft, to 1.
    soft: f32,
    // For `i_mote_look`.
    kind: f32,
    tint: vec3f,
}
struct IDot {
    @builtin(position) pos: vec4f,
    @location(0) uv: vec2f,
    @location(1) @interpolate(flat) look: vec4f,
    @location(2) @interpolate(flat) tint: vec3f,
}
fn i_corner(i: u32) -> vec2f { return vec2f(f32(i & 1u), f32(i >> 1u)) * 2.0 - 1.0; }
fn i_nothing() -> IDot { return IDot(vec4f(9.0, 9.0, 9.0, 1.0), vec2f(0.0), vec4f(0.0), vec3f(0.0)); }

// `p` and `size` are pixels here.
fn i_square(p: vec2f, size: vec2f, angle: f32, look: vec4f, tint: vec3f, i: u32) -> IDot {
    let k = i_corner(i);
    let h = k * size * 0.5;
    let q = p + select(vec2f(h.x * cos(angle) - h.y * sin(angle), h.x * sin(angle) + h.y * cos(angle)), h, angle == 0.0);
    return IDot(vec4f(q.x / i_u.res.x * 2.0 - 1.0, 1.0 - q.y / i_u.res.y * 2.0, 0.0, 1.0), k, look, tint);
}
// A place moved by what happens in the middle.
fn i_moved(at: vec2f) -> vec2f {
    var p = at;
    let c = p - 0.5 * i_u.res.xy;
    let r = length(c) / i_u.res.y;
    let dir = c / max(length(c), 1.0);
    p += dir * i_u.res.y * i_u.motes.w * 0.13 * exp(-i_sq((r - i_u.veil.y) / 0.16)); // The ring pushes it aside.
    p -= dir * i_u.res.y * i_u.bits.x * 0.07 * exp(-i_sq((r - 0.30) / 0.20)); // The drop pulls at it.
    return p;
}
fn i_place(m: IMote, i: u32) -> IDot {
    let p = i_moved(m.p * i_u.res.xy);
    return i_square(p, m.size * i_u.res.z * i_u.motes.y, m.angle, vec4f(i_u.veil.w * m.alpha, m.soft, m.kind, 0.0), m.tint, i);
}
fn i_built_in(s: vec4f, i: u32, front: bool) -> IDot {
    if ((s.z >= 0.84) != front) { return i_nothing(); }
    return i_place(i_mote(s, i_u.motes.x), i);
}
@vertex fn i_vs_far(@location(0) s: vec4f, @builtin(vertex_index) i: u32) -> IDot { return i_built_in(s, i, false); }
@vertex fn i_vs_near(@location(0) s: vec4f, @builtin(vertex_index) i: u32) -> IDot { return i_built_in(s, i, true); }

// Particles moved by the app: position, size, stretch / angle, alpha, softness, depth / colour.
fn i_own(a: vec4f, b: vec4f, c: vec4f, i: u32, front: bool) -> IDot {
    if ((b.w >= 0.84) != front) { return i_nothing(); }
    return i_place(IMote(a.xy, vec2f(a.z * a.w, a.z), b.x, b.y * c.a, b.z, 0.0, c.rgb), i);
}
@vertex fn i_vs_own_far(@location(0) a: vec4f, @location(1) b: vec4f, @location(2) c: vec4f, @builtin(vertex_index) i: u32) -> IDot { return i_own(a, b, c, i, false); }
@vertex fn i_vs_own_near(@location(0) a: vec4f, @location(1) b: vec4f, @location(2) c: vec4f, @builtin(vertex_index) i: u32) -> IDot { return i_own(a, b, c, i, true); }

@fragment fn i_fs_mote(v: IDot) -> @location(0) vec4f { return i_emit(i_mote_look(v.uv, v.look, v.tint)); }

// --- Splinters of the ending ----------------------------------------------------

// They start along the arms, fly outwards and sink.
fn i_splinter(s: vec4f, i: u32) -> IDot {
    let t = i_u.bits.y;
    let n = i_u.bits.z;
    let a = floor(s.x * n) * I_TAU / n - I_TAU / 4.0 + (s.w - 0.5) * 0.35;
    let v = clamp(t / (0.7 + 0.8 * s.z), 0.0, 1.0);
    let b = a + (s.z - 0.5) * 1.4;
    var p = vec2f(cos(a), sin(a)) * (0.10 + 0.85 * sqrt(s.y)) + vec2f(cos(b), sin(b)) * (1.0 - pow(1.0 - v, 3.0)) * (0.5 + 1.5 * s.w);
    p += vec2f(0.1 * sin(t * 3.0 + s.w * 20.0), 0.45 * v * v);
    let alpha = select(i_ss(0.0, 0.12, v) * (1.0 - v * v), 0.0, t <= 0.0 || v >= 1.0);
    let size = (1.6 + 5.0 * s.z * s.z) * i_u.res.z * (1.0 - 0.4 * v);
    return i_square(0.5 * i_u.res.xy + p * i_u.large.x, vec2f(size), 0.0, vec4f(alpha, 0.2, 0.0, 0.0), i_u.mote.rgb, i);
}
fn i_round(uv: vec2f, look: vec4f, tint: vec3f) -> vec4f {
    let a = i_ss(1.0, look.y, length(uv)) * look.x;
    return vec4f(tint * a, a);
}
@vertex fn i_vs_bits(@location(0) s: vec4f, @builtin(vertex_index) i: u32) -> IDot { return i_bit(s, i); }
@fragment fn i_fs_bits(v: IDot) -> @location(0) vec4f { return i_emit(i_bit_look(v.uv, v.look, v.tint)); }

// --- Letters, liquid, drop, ending: one distance field all the way, so there is no seam ---

@vertex fn i_vs_mark(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f {
    // Only as large as it has to be.
    return vec4f(i_corner(i) * min(vec2f(i_u.d.w, i_u.branch.w) / i_u.res.xy * 2.0, vec2f(1.0)), 0.0, 1.0);
}
fn i_glyph(i: i32, p: vec2f) -> f32 {
    let l = i_u.letters[i];
    let q = (p - l.xy) / l.z;
    let c = clamp(q, vec2f(-I_HALF + 0.006), vec2f(I_HALF - 0.006));
    return (textureSampleLevel(i_glyphs, i_smooth, i_u.origin[i].xy + (c + I_HALF) / (2.0 * I_HALF) * i_u.cell.xy, 0.0).r + length(q - c)) * l.z;
}
// All letters as one. The larger k, the sooner bridges of liquid grow between strokes.
fn i_word(p: vec2f) -> f32 {
    var d: array<f32, 24>;
    var m = 1e3;
    let n = i32(i_u.bits.w);
    let k = i_u.a.x;
    for (var i = 0; i < n; i++) {
        d[i] = i_glyph(i, p);
        m = min(m, d[i]);
    }
    if (k < 0.002) { return m; }
    var s = 0.0;
    for (var i = 0; i < n; i++) { s += exp((m - d[i]) / k); }
    return m - k * log(s);
}
fn i_shape(p: vec2f) -> f32 {
    let morph = i_u.a.z;
    var d = 1e3;
    if (morph < 0.999) { d = i_word(p); }
    if (morph > 0.001) {
        // The drop swings between flat and tall, and a little between other shapes.
        let t = atan2(p.y, p.x);
        let drop = length(p) - i_u.a.w * (1.0 + i_u.b.x * cos(2.0 * t) + i_u.b.y * cos(3.0 * t + 1.0));
        let e = i_ending(p, drop);
        if (morph < 0.999) { d = mix(d, e, morph); } else { d = e; }
    }
    return d;
}
@fragment fn i_fs_mark(@builtin(position) pos: vec4f) -> @location(0) vec4f {
    let unit = i_u.res.w * i_u.d.z;
    let p = (pos.xy - 0.5 * i_u.res.xy) / unit;
    let aa = 0.75 / unit;
    let mat = i_u.c.z;
    i_side = 0.0;
    let d = i_shape(p) + i_u.d.x;
    let sd = i_side;
    var cov = i_ss(aa, -aa, d);
    if (i_u.a.y < 0.5) { // Letters on their own: each has its own alpha and sharpness.
        var k = 1.0;
        for (var i = 0; i < i32(i_u.bits.w); i++) {
            let w = aa + i_u.origin[i].z;
            k *= 1.0 - i_u.letters[i].w * i_ss(w, -w, i_glyph(i, p));
        }
        cov = 1.0 - k;
    }
    var base = i_u.text.rgb * mix(1.0, 0.90, i_ss(-0.4, 0.4, p.y));
    base = mix(base, mix(i_u.ice.rgb, vec3f(1.0), 0.5 + 0.5 * sd), i_u.b.z);
    var c = vec4f(base, 1.0);
    if (mat > 0.001 && d < aa) { // Liquid: the distance field says which way its surface faces.
        var g = vec2f(0.0); // Compiles faster in a loop.
        for (var j = 0; j < 4; j++) {
            let e = select(-1.0, 1.0, j < 2) * select(vec2f(0.0, 1.0), vec2f(1.0, 0.0), j % 2 == 0);
            g += e * i_shape(p + e * 0.016);
        }
        g /= max(length(g), 1e-5);
        let q = 1.0 - clamp(-d / mix(0.075, max(i_u.form.w, 0.05), i_u.a.z), 0.0, 1.0);
        let n = vec3f(g * q, sqrt(max(1.0 - q * q, 0.0)));
        let sp = pow(max(dot(n, normalize(vec3f(-0.42, -0.62, 1.15))), 0.0), 120.0) * 1.2;
        let ca = pow(max(dot(n, normalize(vec3f(0.42, 0.70, 0.62))), 0.0), 7.0) * 0.50;
        let a = 0.20 + 0.62 * pow(max(1.0 - n.z, 0.0), 1.6) + 0.30 * i_u.look.y;
        c = mix(c, vec4f(i_u.ice.rgb * (a + ca) + sp, clamp(max(a, max(sp, ca)), 0.0, 1.0)), mat);
    }
    let gl = exp(-max(d, 0.0) / 0.085) * i_u.d.y * (1.0 - cov) * i_ss(1.6, 0.8, abs(p.y));
    // On paper it is a shadow instead of a light.
    let halo = vec4f(i_u.glow.rgb * gl, gl * i_u.look.y);
    return i_emit(i_finish(c * cov, halo, p, d, cov) * i_u.c.w);
}
