// Hands a window over that others show through: what it covers of them, and with what.
@group(0) @binding(0) var SRC: texture_2d<f32>;
@group(1) @binding(0) var BEHIND: texture_2d<f32>;

@vertex
fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f {
    let p = vec2f(f32((i << 1u) & 2u), f32(i & 2u));
    return vec4f(p * 2.0 - 1.0, 0.0, 1.0);
}

@fragment
fn fs_over(@builtin(position) pos: vec4f) -> @location(0) vec4f {
    let s = textureLoad(SRC, vec2i(pos.xy), 0);
    let a = clamp(s.a, 0.0, 1.0);
    // The glass was drawn on a picture of the screen. The part of that which still shows
    // is added by the system again.
    var behind = vec3f(0.0);
    if (all(vec2u(pos.xy) < textureDimensions(BEHIND))) {
        behind = textureLoad(BEHIND, vec2i(pos.xy), 0).rgb;
    }
    let n = fract(52.9829189 * fract(dot(floor(pos.xy), vec2f(0.06711056, 0.00583715)))) - 0.5;
    let c = restore(s) - behind * (1.0 - a) + n / 255.0 * a;
    return vec4f(clamp(c, vec3f(0.0), vec3f(a)), a);
}
