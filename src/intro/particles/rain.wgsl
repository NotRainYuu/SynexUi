// Thin streaks, the near ones longer and faster.
fn i_mote(s: vec4f, t: f32) -> IMote {
    let z = s.z;
    let fast = 0.75 + 1.05 * z * z + 0.2 * s.w;
    let slant = 0.16 * i_u.motes.z;
    let fall = s.y + t * fast;
    let y = fract(fall) * 1.3 - 0.15;
    // Another place for every drop.
    let x = fract(s.x + intro_random(vec2f(floor(fall), s.w * 97.0)) + (y - 0.5) * slant * i_u.res.y / i_u.res.x) * 1.12 - 0.06;
    let near = i_ss(0.92, 1.0, z);
    let long = mix(20.0, 74.0, z * z) + near * 46.0;
    let thin = mix(2.2, 3.2, z) + near * 3.0;
    return IMote(vec2f(x, y), vec2f(long, thin), atan2(1.0, slant), mix(0.16, 0.50, z) * (1.0 - 0.45 * near), 0.0, 0.0, i_u.mote.rgb);
}
fn i_mote_look(uv: vec2f, look: vec4f, tint: vec3f) -> vec4f {
    let k = 0.5 + 0.5 * uv.x;
    let a = k * k * i_ss(1.0, 0.93, uv.x) * i_ss(1.0, 0.0, abs(uv.y)) * look.x;
    return vec4f(tint * a, a);
}
