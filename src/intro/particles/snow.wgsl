// Flakes near the eye are large and soft.
fn i_mote(s: vec4f, t: f32) -> IMote {
    let z = s.z;
    let x = fract(s.x + t * i_u.motes.z * (0.010 + 0.030 * z) + sin(t * (0.5 + s.w) + s.w * 40.0) * 0.010 * (1.0 + z)) * 1.12 - 0.06;
    let y = fract(s.y + t * (0.040 + 0.130 * z * z)) * 1.12 - 0.06;
    let big = i_ss(0.93, 1.0, z);
    let size = mix(2.0, 8.0, z * z * z) + big * 13.0;
    return IMote(vec2f(x, y), vec2f(size), 0.0, mix(0.35, 0.95, z) * (1.0 - 0.62 * big), mix(0.35, 0.0, big), 0.0, i_u.mote.rgb);
}
fn i_mote_look(uv: vec2f, look: vec4f, tint: vec3f) -> vec4f { return i_round(uv, look, tint); }
