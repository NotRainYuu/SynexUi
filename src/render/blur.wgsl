// Builds the backdrop: half the size in linear light, then one half-size mip after another.
@group(0) @binding(0) var SRC: texture_2d<f32>;
@group(0) @binding(1) var SMP: sampler;

@vertex
fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f {
    let p = vec2f(f32((i << 1u) & 2u), f32(i & 2u));
    return vec4f(p * 2.0 - 1.0, 0.0, 1.0);
}

fn taken(uv: vec2f, first: bool) -> vec3f {
    let c = textureSampleLevel(SRC, SMP, uv, 0.0);
    if (first) {
        return to_linear(restore(c));
    }
    return c.rgb;
}

// 13 taps in overlapping boxes: no shimmer when things move below the glass.
fn down(pos: vec2f, first: bool) -> vec4f {
    let size = vec2f(textureDimensions(SRC));
    let uv = pos * 2.0 / size;
    let o = 1.0 / size;
    var c = taken(uv, first) * 0.125;
    for (var y = -1; y <= 1; y += 2) {
        for (var x = -1; x <= 1; x += 2) {
            let d = vec2f(f32(x), f32(y));
            c += taken(uv + d * o, first) * 0.125;
            c += taken(uv + d * o * 2.0, first) * 0.03125;
        }
    }
    c += taken(uv + vec2f(2.0, 0.0) * o, first) * 0.0625;
    c += taken(uv - vec2f(2.0, 0.0) * o, first) * 0.0625;
    c += taken(uv + vec2f(0.0, 2.0) * o, first) * 0.0625;
    c += taken(uv - vec2f(0.0, 2.0) * o, first) * 0.0625;
    return vec4f(c, 1.0);
}

@fragment
fn fs_half(@builtin(position) pos: vec4f) -> @location(0) vec4f {
    return down(pos.xy, true);
}

@fragment
fn fs_down(@builtin(position) pos: vec4f) -> @location(0) vec4f {
    return down(pos.xy, false);
}

// Plain downsample that keeps alpha, for the mips of user pictures.
@fragment
fn fs_mip(@builtin(position) pos: vec4f) -> @location(0) vec4f {
    let size = vec2f(textureDimensions(SRC));
    return textureSampleLevel(SRC, SMP, pos.xy * 2.0 / size, 0.0);
}

// To the window, with a little noise so dark gradients do not band.
@fragment
fn fs_present(@builtin(position) pos: vec4f) -> @location(0) vec4f {
    let c = restore(textureLoad(SRC, vec2i(pos.xy), 0));
    let n = fract(52.9829189 * fract(dot(floor(pos.xy), vec2f(0.06711056, 0.00583715)))) - 0.5;
    return vec4f(c + n / 255.0, 1.0);
}

// The screen behind a window that others show through, as if nothing covered it so far.
@fragment
fn fs_behind(@builtin(position) pos: vec4f) -> @location(0) vec4f {
    let size = textureDimensions(SRC);
    if (any(vec2u(pos.xy) >= size)) {
        return vec4f(0.0);
    }
    return vec4f(store(vec4f(textureLoad(SRC, vec2i(pos.xy), 0).rgb, 1.0)).rgb, 0.0);
}
