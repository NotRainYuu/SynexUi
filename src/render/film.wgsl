// Turns a picture of a video into an ordinary one.

struct Film {
    // Size of the visible part, which starts at `first`.
    size: vec2f,
    first: vec2f,
    low: f32,
    gain: f32,
    red: f32,
    green_b: f32,
    green_r: f32,
    blue: f32,
    turns: u32,
    _pad: u32,
}

@group(0) @binding(0) var<uniform> F: Film;
@group(0) @binding(1) var LIGHT: texture_2d<f32>;
@group(0) @binding(2) var COLOR: texture_2d<f32>;
@group(0) @binding(3) var SMOOTH: sampler;

@vertex
fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f {
    let p = vec2f(f32((i << 1u) & 2u), f32(i & 2u));
    return vec4f(p * 2.0 - 1.0, 0.0, 1.0);
}

@fragment
fn fs(@builtin(position) pos: vec4f) -> @location(0) vec4f {
    var p = pos.xy;
    if (F.turns == 1u) {
        p = vec2f(p.y, F.size.y - p.x);
    } else if (F.turns == 2u) {
        p = F.size - p;
    } else if (F.turns == 3u) {
        p = vec2f(F.size.x - p.y, p.x);
    }
    let y = (textureLoad(LIGHT, vec2i(p + F.first), 0).r - F.low) * F.gain;
    // Colours are stored for every second pixel, starting with the first one of a row. They
    // are not mixed with those of the hidden part.
    let half = clamp(p, vec2f(1.0), F.size - 1.0) + F.first + vec2f(0.5, 0.0);
    let c = textureSampleLevel(COLOR, SMOOTH, half * 0.5 / vec2f(textureDimensions(COLOR)), 0.0).rg - 128.0 / 255.0;
    return vec4f(clamp(vec3f(y + F.red * c.y, y + F.green_b * c.x + F.green_r * c.y, y + F.blue * c.x), vec3f(0.0), vec3f(1.0)), 1.0);
}
