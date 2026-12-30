// The veil of the opening alone, for the moments until the rest is ready. It looks exactly like
// `i_fs_veil` before the ring opens.
struct Curtain {
    // Width, height, how much it covers, opacity.
    size: vec4f,
    // The last number says whether the target stores linear light.
    tint: vec4f,
}
@group(0) @binding(0) var<uniform> u: Curtain;

@vertex fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f {
    return vec4f(vec2f(f32((i << 1u) & 2u), f32(i & 2u)) * 2.0 - 1.0, 0.0, 1.0);
}
@fragment fn fs(@builtin(position) pos: vec4f) -> @location(0) vec4f {
    let r = length(pos.xy - 0.5 * u.size.xy) / u.size.y;
    let a = clamp(u.size.z * (0.93 + 0.16 * r), 0.0, 1.0);
    let noise = fract(sin(dot(pos.xy, vec2f(12.9898, 78.233))) * 43758.5453) - 0.5;
    let o = vec4f(u.tint.rgb * a + noise / 255.0, a) * u.size.w;
    if (u.tint.w < 0.5) { return o; }
    let e = max(o.rgb, vec3f(0.0));
    let l = pow(e, vec3f(2.2));
    let k = 0.6 * clamp(1.0 - o.a, 0.0, 1.0);
    return vec4f(l, 1.0 - clamp(dot(pow(e + k, vec3f(2.2)) - l, vec3f(1.0)) / (3.0 * 0.325), 0.0, 1.0));
}
