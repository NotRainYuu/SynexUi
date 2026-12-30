struct Prim {
    rect: vec4f,
    radii: vec4f,
    color: vec4f,
    color2: vec4f,
    uv: vec4f,
    params: vec4f,
    kind: u32,
    clip: u32,
    rotation: f32,
    // For the renderer only.
    image: u32,
}

@group(1) @binding(0) var<storage, read> PRIMS: array<Prim>;
@group(1) @binding(1) var MASK: texture_2d<f32>;
@group(1) @binding(2) var COLOR: texture_2d<f32>;
@group(2) @binding(0) var IMAGE: texture_2d<f32>;

struct V {
    @builtin(position) pos: vec4f,
    // Relative to the centre, before rotation.
    @location(0) local: vec2f,
    @location(1) uv: vec2f,
    @location(2) @interpolate(flat) i: u32,
}

@vertex
fn vs(@builtin(vertex_index) v: u32, @builtin(instance_index) i: u32) -> V {
    let p = PRIMS[i];
    let half = p.rect.zw * 0.5;
    var pad = 1.0;
    if (p.kind == 2u) {
        pad = p.params.z * 3.0;
    }
    let c = corner(v) * 2.0 - 1.0;
    var out: V;
    out.local = c * (half + pad);
    let world = p.rect.xy + half + rotate(out.local, p.rotation);
    out.pos = to_ndc(world);
    out.uv = p.uv.xy + (out.local / max(p.rect.zw, vec2f(0.001)) + 0.5) * p.uv.zw;
    out.i = i;
    return out;
}

fn gradient(p: Prim, local: vec2f) -> vec4f {
    let a = p.params.x;
    let dir = vec2f(cos(a), sin(a));
    let len = abs(dir.x) * p.rect.z + abs(dir.y) * p.rect.w;
    let t = clamp(dot(local, dir) / max(len, 0.001) + 0.5, 0.0, 1.0);
    // Mix premultiplied so fading to transparent never shows a grey band.
    let c = mix(vec4f(p.color.rgb * p.color.a, p.color.a), vec4f(p.color2.rgb * p.color2.a, p.color2.a), t);
    return c;
}

fn premul(c: vec4f, k: f32) -> vec4f {
    return vec4f(c.rgb * c.a, c.a) * k;
}

@fragment
fn fs(in: V) -> @location(0) vec4f {
    let p = PRIMS[in.i];
    let half = p.rect.zw * 0.5;
    // Taken up front: derivatives need uniform control flow. The pictures themselves are only
    // read by the shapes that show them.
    let dx = dpdx(in.uv);
    let dy = dpdy(in.uv);

    var out = vec4f(0.0);
    switch p.kind {
        case 0u: {
            out = gradient(p, in.local) * coverage(sd_box(in.local, half, p.radii));
        }
        case 1u: {
            let d = sd_box(in.local, half, p.radii);
            out = gradient(p, in.local) * (coverage(d) - coverage(d + p.params.y));
        }
        case 2u: {
            out = premul(p.color, gauss_edge(sd_box(in.local, half, p.radii), p.params.z));
        }
        case 3u: {
            let inside = coverage(sd_box(in.local, half, p.radii));
            let s = 1.0 - gauss_edge(sd_box(in.local - p.params.xy, half, p.radii), p.params.z);
            out = premul(p.color, inside * s);
        }
        case 4u: {
            // Stay inside the glyph's own cell, padding included.
            let edge = coverage(max(abs(in.local.x) - half.x, abs(in.local.y) - half.y) - 0.5);
            // Light text on dark looks thinner than it is, so lift its midtones.
            let k = mix(1.0, 0.82, luma(p.color.rgb));
            let mask = textureSampleLevel(MASK, LINEAR, in.uv / vec2f(textureDimensions(MASK)), 0.0).r;
            out = premul(p.color, pow(mask, k) * edge);
        }
        case 5u: {
            let emoji = textureSampleLevel(COLOR, LINEAR, in.uv / vec2f(textureDimensions(COLOR)), 0.0);
            out = vec4f(emoji.rgb * emoji.a, emoji.a) * p.color.a;
        }
        case 6u: {
            let img = textureSampleGrad(IMAGE, LINEAR, in.uv, dx, dy);
            out = premul(img * p.color, coverage(sd_box(in.local, half, p.radii)));
        }
        case 7u: {
            let start = p.params.x;
            let sweep = p.params.y;
            let w = p.params.z * 0.5;
            let r = p.params.w;
            let a = atan2(in.local.y, in.local.x) - start;
            let tau = 6.2831853;
            let t = a - floor(a / tau) * tau;
            var d = abs(length(in.local) - r) - w;
            var along = t / sweep;
            if (t > sweep) {
                let e0 = vec2f(cos(start), sin(start)) * r;
                let e1 = vec2f(cos(start + sweep), sin(start + sweep)) * r;
                let d0 = length(in.local - e0);
                let d1 = length(in.local - e1);
                d = min(d0, d1) - w;
                along = select(1.0, 0.0, d0 < d1);
            }
            let c = mix(vec4f(p.color.rgb * p.color.a, p.color.a), vec4f(p.color2.rgb * p.color2.a, p.color2.a), clamp(along, 0.0, 1.0));
            out = c * coverage(d);
        }
        case 8u, 9u: {
            let d = sd_box(in.local, half, p.radii);
            var k = coverage(d);
            if (p.kind == 9u) {
                k -= coverage(d + p.params.w);
            }
            let q = length(in.local - p.params.xy) / p.params.z;
            let f = max(1.0 - q, 0.0);
            out = premul(p.color, k * f * f * (3.0 - 2.0 * f));
        }
        default: {}
    }
    if (p.kind == 2u) {
        return store(out * clip_shadow(p.clip, in.pos.xy));
    }
    return store(out * clip_alpha(p.clip, in.pos.xy));
}
