struct Shape {
    rect: vec4f,
    radii: vec4f,
    tint: vec4f,
}

struct Glass {
    bounds: vec4f,
    start: u32,
    count: u32,
    merge_k: f32,
    clip: u32,
    lens: vec4f,
    light: vec4f,
    shadow: vec4f,
    touch: vec4f,
    // amount, opacity, dark, grain
    mix: vec4f,
    fill: vec4f,
    fill2: vec4f,
    // What the two colours are for, and the direction from one to the other.
    body: vec2f,
    _pad: vec2f,
}

const WASHED: f32 = 1.0;
const FILLED: f32 = 2.0;

@group(1) @binding(0) var<storage, read> GLASS: array<Glass>;
@group(1) @binding(1) var<storage, read> SHAPES: array<Shape>;
// Everything drawn below this layer as it is, and from half the size on in linear light,
// with ever blurrier mips. Level 1 is the first of those.
@group(1) @binding(2) var SHARP: texture_2d<f32>;
@group(1) @binding(3) var BLURRED: texture_2d<f32>;

struct V {
    @builtin(position) pos: vec4f,
    @location(0) @interpolate(flat) i: u32,
}

fn quad(v: u32, g: Glass, pad: f32) -> vec4f {
    return to_ndc(g.bounds.xy - pad + corner(v) * (g.bounds.zw + pad * 2.0));
}

@vertex
fn vs(@builtin(vertex_index) v: u32, @builtin(instance_index) i: u32) -> V {
    return V(quad(v, GLASS[i], 2.0 + GLASS[i].merge_k * 0.5), i);
}

// A frame of ten corners around the surface. Below it there is no shadow, so most of a large
// panel is left out.
@vertex
fn vs_shadow(@builtin(vertex_index) v: u32, @builtin(instance_index) i: u32) -> V {
    let g = GLASS[i];
    if (g.shadow.x <= 0.0) {
        return V(vec4f(2.0, 2.0, 0.0, 1.0), i);
    }
    let ring = array(0u, 1u, 3u, 2u, 0u);
    let c = corner(ring[v / 2u]);
    if ((v & 1u) == 0u) {
        let pad = g.shadow.y * 1.6 + abs(g.shadow.z) + g.merge_k * 0.5;
        return V(to_ndc(g.bounds.xy - pad + c * (g.bounds.zw + pad * 2.0)), i);
    }
    // Far enough in to be clear of the round corners. Drops that flow together have no simple
    // middle: the hole shrinks to nothing.
    let r = SHAPES[g.start].radii;
    var hole = g.bounds.zw * 0.5;
    if (g.count == 1u) {
        hole = min(hole, vec2f(max(max(r.x, r.y), max(r.z, r.w)) * 1.22 + 1.0));
    }
    return V(to_ndc(g.bounds.xy + hole + c * (g.bounds.zw - hole * 2.0)), i);
}

struct Field {
    d: f32,
    tint: vec4f,
}

// Distance to the whole group. `soft` widens the corners, which gives the lens a
// normal that turns gradually instead of creasing along the diagonals.
fn field(g: Glass, p: vec2f, soft: f32) -> Field {
    var f = Field(1.0e6, vec4f(0.0));
    for (var i = 0u; i < g.count; i++) {
        let s = SHAPES[g.start + i];
        let h = s.rect.zw * 0.5;
        let r = min(max(s.radii, vec4f(soft)), vec4f(min(h.x, h.y)));
        let d = sd_box(p - s.rect.xy - h, h, r);
        if (i == 0u) {
            f = Field(d, s.tint);
        } else if (g.merge_k <= 0.01) {
            if (d < f.d) {
                f = Field(d, s.tint);
            }
        } else {
            let k = clamp(0.5 + 0.5 * (f.d - d) / g.merge_k, 0.0, 1.0);
            f.d = mix(f.d, d, k) - g.merge_k * k * (1.0 - k);
            f.tint = mix(f.tint, s.tint, k);
        }
    }
    return f;
}

// Smooth B-spline lookup, four taps, so low mips never show their pixels.
fn tap(uv: vec2f, lod: f32) -> vec3f {
    let level = lod - 1.0;
    let size = vec2f(textureDimensions(BLURRED, i32(level)));
    let st = uv * size - 0.5;
    let f = fract(st);
    let b = st - f;
    let f2 = f * f;
    let f3 = f2 * f;
    let w0 = (1.0 - f) * (1.0 - f) * (1.0 - f) / 6.0;
    let w1 = (4.0 - 6.0 * f2 + 3.0 * f3) / 6.0;
    let w3 = f3 / 6.0;
    let w2 = 1.0 - w0 - w1 - w3;
    let s0 = w0 + w1;
    let s1 = w2 + w3;
    let t0 = (b - 0.5 + w1 / s0) / size;
    let t1 = (b + 1.5 + w3 / s1) / size;
    let a = textureSampleLevel(BLURRED, LINEAR, vec2f(t0.x, t0.y), level).rgb * s0.x + textureSampleLevel(BLURRED, LINEAR, vec2f(t1.x, t0.y), level).rgb * s1.x;
    let c = textureSampleLevel(BLURRED, LINEAR, vec2f(t0.x, t1.y), level).rgb * s0.x + textureSampleLevel(BLURRED, LINEAR, vec2f(t1.x, t1.y), level).rgb * s1.x;
    return a * s0.y + c * s1.y;
}

/// Darken a bright colour until white text can be read on it. Yellow and warm white that are
/// only made darker look like olive green blotches, so they go towards amber.
fn hold(c: vec3f) -> vec3f {
    let k = min(1.0, 0.44 / max(luma(c), 0.0001));
    let yellow = max(min(c.r, c.g) - c.b, 0.0) * smoothstep(0.7, 0.95, c.r / max(c.g, 0.0001));
    let warmth = (yellow + 0.12 * smoothstep(0.0, 0.05, yellow)) * k * (1.0 - k);
    return max(c * k + vec3f(1.4, -0.7, -0.3) * warmth, vec3f(0.0));
}

fn backdrop(p: vec2f, lod: f32) -> vec3f {
    // Mirror at the window edge, otherwise the rim shows a smeared line there.
    var uv = p / G.size;
    uv = 1.0 - abs(1.0 - abs(uv));
    if (lod < 0.02) {
        return to_linear(restore(textureSampleLevel(SHARP, LINEAR, uv, 0.0)));
    }
    let top = f32(textureNumLevels(BLURRED));
    let l = min(lod, top);
    let l0 = floor(l);
    var a: vec3f;
    if (l0 < 0.5) {
        a = to_linear(restore(textureSampleLevel(SHARP, LINEAR, uv, 0.0)));
    } else {
        a = tap(uv, l0);
    }
    if (l - l0 < 0.01) {
        return a;
    }
    return mix(a, tap(uv, min(l0 + 1.0, top)), l - l0);
}

@fragment
fn fs_shadow(in: V) -> @location(0) vec4f {
    let g = GLASS[in.i];
    let p = in.pos.xy;
    let d = field(g, p, 0.0).d;
    let outside = 1.0 - coverage(d);
    if (outside <= 0.0) {
        discard;
    }
    let sigma = max(g.shadow.y * 0.5, 0.5);
    let far = gauss_edge(field(g, p - vec2f(0.0, g.shadow.z), 0.0).d, sigma);
    // A second, tight shadow anchors the glass to what is right below it.
    let near = gauss_edge(d - 0.5, max(sigma * 0.14, 0.8)) * 0.55;
    let a = g.shadow.x * max(far, near) * outside * min(g.mix.x, 1.0) * g.mix.y;
    return vec4f(0.0, 0.0, 0.0, a * clip_shadow(g.clip, p));
}

// The surface's own colours at a point, premultiplied so that fading shows no grey band.
fn own(g: Glass, p: vec2f) -> vec4f {
    let dir = vec2f(cos(g.body.y), sin(g.body.y));
    let len = abs(dir.x) * g.bounds.z + abs(dir.y) * g.bounds.w;
    let t = clamp(dot(p - g.bounds.xy - g.bounds.zw * 0.5, dir) / max(len, 0.001) + 0.5, 0.0, 1.0);
    return mix(vec4f(g.fill.rgb * g.fill.a, g.fill.a), vec4f(g.fill2.rgb * g.fill2.a, g.fill2.a), t);
}

fn over(c: vec4f, below: vec4f) -> vec4f {
    return c + below * (1.0 - c.a);
}

// -1..1, the same for a pixel of the surface wherever that moves.
fn grain(g: Glass, p: vec2f) -> f32 {
    var q = fract(vec3f((floor(p - floor(g.bounds.xy)) + 0.5).xyx) * 0.1031);
    q += dot(q, q.yzx + 33.33);
    let a = fract((q.x + q.y) * q.z);
    return a + fract((q.x + q.z) * q.y) - 1.0;
}

// A surface that shows nothing of what is behind it: its colours, a soft sheen from above and a
// fine line around it. The pointer sheds no light on it, so it stands still while that moves.
fn filled(g: Glass, p: vec2f, f: Field) -> vec4f {
    let white = vec4f(1.0);
    let dark = g.mix.z;
    // What makes it stand out: light on dark ones, shade on light ones.
    let ink = mix(vec4f(0.0, 0.0, 0.0, 1.0), white, dark);
    var c = over(vec4f(f.tint.rgb * f.tint.a, f.tint.a), own(g, p));
    if (g.mix.w > 0.0) {
        let n = grain(g, p) * g.mix.w * 0.10;
        c = over(select(vec4f(0.0, 0.0, 0.0, -n), vec4f(n), n > 0.0) * c.a, c);
    }
    c = over(ink * clamp(g.light.y * 2.0, 0.0, 1.0), c);
    c = over(vec4f(0.0, 0.0, 0.0, clamp(-g.light.y * 2.0, 0.0, 1.0)), c);
    let v = clamp((p.y - g.bounds.y) / max(g.bounds.w, 1.0), 0.0, 1.0);
    let sheen = select(mix(0.065, 0.05, (v - 0.35) / 0.65), mix(0.13, 0.065, v / 0.35), v < 0.35);
    c = over(white * clamp(sheen * g.light.w, 0.0, 1.0), c);
    // A finger or the pointer on it.
    let to_touch = p - g.touch.xy;
    let tr = max(g.touch.w, 1.0);
    let near = exp(-dot(to_touch, to_touch) / (tr * tr)) * g.touch.z;
    c = over(ink * near * mix(0.06, 0.12, dark), c);
    // The line is lit from the top left, and a little from below. It runs down the surface and
    // not along it, or it would change its brightness across a wide one.
    let px = max(G.sf, 1.0);
    let run = vec2f(min(g.bounds.w, 120.0 * G.sf) * 0.5, g.bounds.w);
    let s = clamp(dot(p - g.bounds.xy, run) / max(dot(run, run), 0.001), 0.0, 1.0);
    let light = select(select(mix(0.07, 0.30, (s - 0.7) / 0.3), mix(0.12, 0.07, (s - 0.3) / 0.4), s < 0.7), mix(0.55, 0.12, s / 0.3), s < 0.3);
    let line = mix(vec4f(0.0, 0.0, 0.0, 0.09 + 0.09 * s), white * light, dark) * g.light.z;
    c = over(line / max(line.a, 1.0) * (1.0 - coverage(f.d + px)), c);
    return c * coverage(f.d);
}

@fragment
fn fs(in: V) -> @location(0) vec4f {
    let g = GLASS[in.i];
    let p = in.pos.xy;
    let f = field(g, p, 0.0);
    let clip = clip_alpha(g.clip, p);
    if (f.d > 1.5 || clip <= 0.0) {
        discard;
    }
    let amount = g.mix.x;
    let formed = min(amount, 1.0);
    if (g.body.x == FILLED) {
        return store(clamp(filled(g, p, f), vec4f(0.0), vec4f(1.0)) * clip * g.mix.y * formed);
    }

    // --- Shape of the lens ---
    let bezel = max(g.lens.z, 0.5);
    let depth = max(-f.d, 0.0);
    // Which way the rim faces. The flat middle, most of a panel, has no use for it: everything
    // that `n` goes into is zero there.
    var n = vec2f(0.0);
    if (depth < max(bezel, 1.55 * G.sf)) {
        let e = 0.75;
        let grad = vec2f(
            field(g, p + vec2f(e, 0.0), bezel).d - field(g, p - vec2f(e, 0.0), bezel).d,
            field(g, p + vec2f(0.0, e), bezel).d - field(g, p - vec2f(0.0, e), bezel).d);
        n = grad / max(length(grad), 0.0001);
    }
    let t = clamp(depth / bezel, 0.0, 1.0);

    // A convex squircle rim. Its slope decides how light is bent (Snell, n = 1.5).
    let u = 1.0 - t;
    let u4 = u * u * u * u;
    let height = pow(max(1.0 - u4, 0.0), 0.25);
    let slope = u * u * u / max(pow(max(1.0 - u4, 0.0), 0.75), 0.02);
    let th1 = atan(slope);
    let th2 = asin(sin(th1) / 1.5);
    let bend = tan(th1 - th2) / 1.118 * (0.6 + 0.4 * height);
    var shift = -n * bend * g.lens.y * amount;

    // Pressing pushes a shallow dent into the surface.
    let to_touch = p - g.touch.xy;
    let tr = max(g.touch.w, 1.0);
    let near = exp(-dot(to_touch, to_touch) / (tr * tr)) * g.touch.z;
    shift -= to_touch * near * 0.16;

    // --- What shows through ---
    // The rim is a little clearer than the body, so the bending stays readable.
    let lod = log2(1.0 + g.lens.x * formed) * mix(0.42, 1.0, smoothstep(0.0, 0.85, t));
    var c: vec3f;
    let split = g.lens.w * 0.16 * bend;
    if (split * abs(g.lens.y) > 0.4) {
        c = vec3f(
            backdrop(p + shift * (1.0 - split), lod).r,
            backdrop(p + shift, lod).g,
            backdrop(p + shift * (1.0 + split), lod).b);
    } else {
        c = backdrop(p + shift, lod);
    }
    c = to_gamma(c);

    // --- Body colour ---
    let l0 = luma(c);
    c = max(mix(vec3f(l0), c, mix(1.0, g.light.x, formed)), vec3f(0.0));
    c += g.light.y * formed;
    let tint = f.tint;
    // Keep content readable: hold very bright areas down in dark mode and lift
    // very dark ones in light mode.
    let guard = g.shadow.w * formed;
    let l = max(luma(c), 0.0001);
    let held = hold(c);
    let lifted = mix(c, vec3f(1.0), clamp(0.55 - l, 0.0, 0.55) * 0.95);
    c = mix(c, mix(lifted, mix(c, held, 0.85), g.mix.z), guard);
    if (g.body.x == WASHED) {
        let w = own(g, p) * formed;
        c = c * (1.0 - w.a) + w.rgb;
    }
    c = mix(c, tint.rgb, tint.a * formed);
    if (g.mix.w > 0.0) {
        c += grain(g, p) * g.mix.w * 0.06 * formed;
    }
    // A gentle top-to-bottom falloff gives the slab some volume.
    let v = clamp((p.y - g.bounds.y) / max(g.bounds.w, 1.0), 0.0, 1.0);
    c += (0.5 - v) * 0.045 * g.light.w * formed;

    // --- Light on the rim ---
    let px = G.sf;
    let facing = dot(n, G.light);
    let direct = pow(max(facing, 0.0), 1.6);
    let bounce = pow(max(-facing, 0.0), 2.2);
    let to_pointer = G.pointer - p;
    let reach = 150.0 * px;
    let cursor = exp(-dot(to_pointer, to_pointer) / (reach * reach)) * G.pointer_on;

    // Softer sheen across the curved part.
    let sheen = u * u * u;
    let spec = sheen * (0.05 + 0.26 * direct + 0.12 * bounce + 0.16 * cursor) * g.light.w;
    // The rim mirrors a blurred piece of its surroundings.
    let fresnel = u4 * 0.30 * g.light.z;
    if (fresnel > 0.01) {
        let env = to_gamma(backdrop(p + n * (18.0 * px + bezel), 4.5));
        c = 1.0 - (1.0 - c) * (1.0 - env * fresnel * formed);
    }
    c = c + (1.0 - min(c, vec3f(1.0))) * clamp(spec, 0.0, 1.0) * formed;
    // A thin dark line inside the highlight keeps the edge visible on white.
    let groove = smoothstep(1.2 * px, 2.0 * px, depth) * (1.0 - smoothstep(2.0 * px, 5.0 * px, depth));
    c *= 1.0 - groove * 0.05 * g.light.z * formed;
    // Light pooling under the finger.
    c += (1.0 - min(c, vec3f(1.0))) * near * 0.26;

    // Hairline highlight, brightest where the rim faces the light. It lies over the edge as a
    // layer of its own, so that half of a pixel outside the glass is lit as it should be.
    // One pixel wide, and where pixels are small wider and fading inwards.
    let wide = 1.55 * max(px, 1.0);
    let covered = clamp(min(0.5 - f.d, wide - 0.49) - max(-0.5 - f.d, 0.0), 0.0, 1.0);
    let fading = 1.0 - smoothstep(clamp(1.8 - 0.8 * px, 0.3, 1.0), wide, depth);
    // Never quite white: a line that is cut off at white has no soft edge left. And half the
    // light is more than half the number, or the line looks like beads where it is slanted.
    let shine = (0.16 + 0.80 * direct + 0.46 * bounce + 0.55 * cursor) * g.light.z;
    let line = shine / pow(1.0 + shine * shine * shine * shine, 0.25) * pow(covered, 0.62) * fading * formed;

    let a = coverage(f.d);
    let glass = vec4f(clamp(c, vec3f(0.0), vec3f(1.0)) * a, a);
    return store((glass * (1.0 - line) + line) * clip * g.mix.y);
}
