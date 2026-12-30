struct Wall {
    // 0 colour, 1 image, 2.. presets
    kind: u32,
    // 0 cover, 1 contain, 2 stretch, 3 tile
    fit: u32,
    blur: f32,
    dim: f32,
    colors: array<vec4f, 4>,
    image: vec2f,
    focus: vec2f,
    saturation: f32,
    zoom: f32,
    vignette: f32,
    // Seconds a scene has been running, at its own speed.
    time: f32,
    // Laid over it, and behind transparent parts.
    tint: vec4f,
    behind: vec4f,
    brightness: f32,
    contrast: f32,
    hue: f32,
    // 1 the colours are changed, 2 and 4 mirrored, 8 there is something behind it
    flags: u32,
}

struct Scene {
    walls: array<Wall, 2>,
    offset: vec2f,
    origin: vec2f,
    // 0 shows the old wallpaper, 1 the new one.
    progress: f32,
    // 0 fade, 1 ripple
    transition: u32,
    _pad: vec2f,
}

@group(1) @binding(0) var<uniform> S: Scene;
@group(1) @binding(1) var TEX_A: texture_2d<f32>;
@group(1) @binding(2) var TEX_B: texture_2d<f32>;
@group(1) @binding(3) var REPEAT: sampler;

@vertex
fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f {
    let p = vec2f(f32((i << 1u) & 2u), f32(i & 2u));
    return vec4f(p * 2.0 - 1.0, 0.0, 1.0);
}

// Soft patches of four colours drifting through each other.
fn mesh(w: Wall, p: vec2f, t: f32) -> vec3f {
    let q = p + 0.22 * vec2f(sin(p.y * 2.3 + t * 0.7), cos(p.x * 2.1 - t * 0.6));
    var c = vec3f(0.0);
    var sum = 0.0;
    for (var i = 0; i < 4; i++) {
        let k = f32(i);
        let at = vec2f(0.5) + 0.46 * vec2f(cos(t * 0.23 + k * 1.7 + 0.4), sin(t * 0.19 + k * 2.3));
        let d = q - at;
        let g = exp(-dot(d, d) * 5.0) + 0.0005;
        c += to_linear(w.colors[i].rgb) * g;
        sum += g;
    }
    return to_gamma(c / sum);
}

// Curtains of light over a dark sky with stars.
fn aurora(w: Wall, p: vec2f, t: f32) -> vec3f {
    var c = mix(w.colors[0].rgb, w.colors[0].rgb * 0.35, p.y);
    let star = hash(floor(p * 420.0));
    c += step(0.9975, star) * (0.35 + 0.35 * sin(t * 2.0 + star * 900.0)) * (1.0 - p.y);
    for (var i = 0; i < 3; i++) {
        let k = f32(i);
        let wave = 0.34 + 0.13 * k + 0.17 * (fbm(vec2f(p.x * 1.6 + k * 4.0 + t * 0.08, t * 0.11 + k)) - 0.5) * 2.0;
        let d = wave - p.y;
        let rays = 0.55 + 0.45 * noise(vec2f(p.x * 34.0 + k * 11.0 + t * 0.5, t * 0.35));
        let body = smoothstep(-0.02, 0.03, d) * exp(-max(d, 0.0) * (4.6 - k * 0.8)) * rays;
        c += w.colors[i + 1].rgb * body * 0.75;
    }
    return c;
}

// Folds of silk lit from one side.
fn silk(w: Wall, p: vec2f, t: f32) -> vec3f {
    let q = rotate(p - 0.5, -0.45) * vec2f(1.0, 1.7);
    let warp = fbm(q * 1.7 + vec2f(t * 0.05, -t * 0.04));
    let h = sin((q.y * 3.4 + warp * 3.1 + q.x * 0.7) * 3.0 + t * 0.16);
    let e = 0.012;
    let warp2 = fbm((q + vec2f(0.0, e)) * 1.7 + vec2f(t * 0.05, -t * 0.04));
    let h2 = sin(((q.y + e) * 3.4 + warp2 * 3.1 + q.x * 0.7) * 3.0 + t * 0.16);
    let slope = clamp((h2 - h) / e * 0.07, -1.0, 1.0);
    let base = mix(w.colors[0].rgb, w.colors[1].rgb, smoothstep(-1.0, 1.0, h));
    let c = mix(base, w.colors[2].rgb, smoothstep(0.15, 1.0, slope) * 0.75);
    return c * (0.62 + 0.38 * (0.5 - 0.5 * slope)) + w.colors[3].rgb * pow(max(slope, 0.0), 5.0) * 0.55;
}

// Glossy spheres drifting in the dark: plenty of edges for the glass to bend.
fn orbs(w: Wall, p0: vec2f, t: f32, aspect: f32) -> vec3f {
    let p = vec2f(p0.x * aspect, p0.y);
    var c = mix(w.colors[0].rgb, w.colors[0].rgb * 0.45, length(p0 - vec2f(0.5, 0.35)));
    for (var i = 0; i < 6; i++) {
        let k = f32(i);
        let r = 0.10 + 0.11 * hash(vec2f(k, 3.7));
        let base = vec2f((k + 0.5) / 6.0 * aspect, 0.25 + 0.55 * hash(vec2f(k, 9.1)));
        let at = base + 0.05 * vec2f(sin(t * 0.21 + k * 2.1), cos(t * 0.17 + k * 1.3));
        let d = (p - at) / r;
        let l = length(d);
        let shade = clamp(1.0 - length(d - vec2f(-0.38, -0.46)) * 0.62, 0.0, 1.0);
        let col = w.colors[1 + i % 3].rgb;
        let ball = col * (0.10 + 1.05 * shade * shade) + pow(shade, 14.0) * 0.55 + pow(clamp(l, 0.0, 1.0), 7.0) * col * 0.30;
        let glow = col * exp(-max(l - 1.0, 0.0) * 3.2) * 0.10;
        c = mix(c + glow, ball, 1.0 - smoothstep(1.0 - 0.012 / r * 0.35, 1.0, l));
    }
    return c;
}

// Paper hills in the haze under a low sun.
fn hills(w: Wall, p: vec2f, t: f32, aspect: f32) -> vec3f {
    let sky = mix(w.colors[1].rgb, w.colors[0].rgb, smoothstep(0.62, 0.0, p.y));
    let sun = length((p - vec2f(0.68, 0.36)) * vec2f(aspect, 1.0));
    var c = sky + w.colors[2].rgb * exp(-sun * 4.2) * 0.42;
    c = mix(c, mix(w.colors[2].rgb, vec3f(1.0), 0.45), 1.0 - smoothstep(0.070, 0.074, sun));
    for (var i = 0; i < 6; i++) {
        let k = f32(i);
        let x = p.x * aspect * (0.85 + k * 0.30) + k * 13.7 + t * 0.006 * (k + 1.0);
        let ridge = 0.40 + k * 0.095 - 0.16 * (fbm(vec2f(x * 1.5, k * 5.0)) - 0.35) - 0.018 * noise(vec2f(x * 11.0, k));
        let m = smoothstep(ridge, ridge + 0.0022, p.y);
        let depth = (k + 1.0) / 6.0;
        let haze = exp(-(p.y - ridge) * 5.0) * 0.32 * (1.0 - depth * 0.6);
        let col = mix(mix(w.colors[1].rgb, w.colors[2].rgb, 0.25), w.colors[3].rgb, pow(depth, 0.75));
        c = mix(c, mix(col, w.colors[1].rgb, haze), m);
    }
    return c;
}

fn image_uv(w: Wall, p: vec2f) -> vec2f {
    let box = G.size;
    var scale = max(box.x / w.image.x, box.y / w.image.y);
    if (w.fit == 1u) {
        scale = min(box.x / w.image.x, box.y / w.image.y);
    } else if (w.fit == 2u) {
        return (p / box - 0.5) / w.zoom + 0.5;
    } else if (w.fit == 3u) {
        return p / (w.image * G.sf * w.zoom);
    }
    let shown = w.image * scale * w.zoom;
    return (p - (box - shown) * w.focus) / shown;
}

// B-spline lookup between two mips, so a blurred wallpaper stays smooth.
fn soft(tex: texture_2d<f32>, uv: vec2f, lod: f32) -> vec3f {
    let level = floor(lod);
    let size = vec2f(textureDimensions(tex, i32(level)));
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
    let a = textureSampleLevel(tex, LINEAR, vec2f(t0.x, t0.y), lod).rgb * s0.x + textureSampleLevel(tex, LINEAR, vec2f(t1.x, t0.y), lod).rgb * s1.x;
    let c = textureSampleLevel(tex, LINEAR, vec2f(t0.x, t1.y), lod).rgb * s0.x + textureSampleLevel(tex, LINEAR, vec2f(t1.x, t1.y), lod).rgb * s1.x;
    return a * s0.y + c * s1.y;
}

fn picture(w: Wall, tex: texture_2d<f32>, p: vec2f) -> vec3f {
    let uv = image_uv(w, p);
    // Texels per pixel, plus the requested blur.
    var density = w.image.x / G.size.x;
    if (w.fit != 2u) {
        let a = image_uv(w, p + vec2f(1.0, 0.0));
        density = abs(a.x - uv.x) * w.image.x;
    }
    let top = f32(textureNumLevels(tex) - 1u);
    let lod = clamp(log2(max(density, 0.0001) * (1.0 + w.blur * G.sf)), 0.0, top);
    var c: vec3f;
    if (w.fit == 3u) {
        c = textureSampleLevel(tex, REPEAT, uv, lod).rgb;
    } else if (w.blur > 0.5) {
        c = soft(tex, uv, lod);
    } else {
        c = textureSampleLevel(tex, LINEAR, uv, lod).rgb;
    }
    if ((w.flags & 8u) != 0u) {
        c = mix(w.behind.rgb, c, textureSampleLevel(tex, LINEAR, uv, lod).a);
    }
    if (w.fit == 1u) {
        // The bars show a blurred, enlarged copy instead of plain black.
        let e = max(abs(uv - 0.5) - 0.5, vec2f(0.0)) * w.image;
        if (max(e.x, e.y) > 0.0 && (w.flags & 8u) != 0u) {
            c = w.behind.rgb;
        } else if (max(e.x, e.y) > 0.0) {
            var fill = w;
            fill.fit = 0u;
            fill.zoom = 1.1;
            c = soft(tex, image_uv(fill, p), max(top - 3.0, 0.0)) * 0.55;
        }
    }
    return c;
}

// Turn the colours around the grey axis.
fn turn_hue(c: vec3f, a: f32) -> vec3f {
    let k = vec3f(0.57735);
    return c * cos(a) + cross(k, c) * sin(a) + k * dot(k, c) * (1.0 - cos(a));
}

fn wall(w: Wall, tex: texture_2d<f32>, at: vec2f) -> vec3f {
    let p = select(at, G.size - at, vec2<bool>((w.flags & 2u) != 0u, (w.flags & 4u) != 0u));
    let uv = p / G.size;
    let aspect = G.size.x / G.size.y;
    let t = w.time;
    var c = w.colors[0].rgb;
    switch w.kind {
        case 1u: { c = picture(w, tex, p); }
        case 2u: { c = mesh(w, uv, t); }
        case 3u: { c = aurora(w, uv, t); }
        case 4u: { c = silk(w, uv, t); }
        case 5u: { c = orbs(w, uv, t, aspect); }
        case 6u: { c = hills(w, uv, t, aspect); }
        default: {}
    }
    c = max(mix(vec3f(luma(c)), c, w.saturation), vec3f(0.0));
    if ((w.flags & 1u) != 0u) {
        c = (turn_hue(c, w.hue) - 0.5) * w.contrast + 0.5 + w.brightness;
        c = mix(clamp(c, vec3f(0.0), vec3f(1.0)), w.tint.rgb, w.tint.a);
    }
    let q = (uv - 0.5) * vec2f(min(aspect, 1.6), 1.0);
    c *= 1.0 - w.vignette * smoothstep(0.25, 1.0, dot(q, q) * 1.6);
    return c * (1.0 - w.dim);
}

@fragment
fn fs(@builtin(position) pos: vec4f) -> @location(0) vec4f {
    var p = pos.xy + S.offset;
    if (S.progress >= 1.0) {
        return store(vec4f(wall(S.walls[1], TEX_B, p), 1.0));
    }
    var k = S.progress;
    if (S.transition == 1u) {
        // A drop of water: the new picture spreads from a point, behind a wave.
        let d = pos.xy - S.origin;
        let dist = length(d);
        let far = length(max(S.origin, G.size - S.origin));
        let band = 90.0 * G.sf;
        let front = S.progress * (far + band * 2.0) - band;
        let x = (dist - front) / band;
        let wave = exp(-x * x * 3.0) * (1.0 - S.progress * 0.6);
        p += d / max(dist, 1.0) * wave * sin(x * 4.5) * 34.0 * G.sf;
        k = 1.0 - smoothstep(-0.25, 0.25, x);
        let c = mix(wall(S.walls[0], TEX_A, p), wall(S.walls[1], TEX_B, p), k);
        return store(vec4f(c + wave * wave * 0.10, 1.0));
    }
    return store(vec4f(mix(wall(S.walls[0], TEX_A, p), wall(S.walls[1], TEX_B, p), k), 1.0));
}
