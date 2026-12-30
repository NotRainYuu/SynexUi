// Petals tumble down and show both sides.
fn i_mote(s: vec4f, t: f32) -> IMote {
    let z = s.z;
    let swing = t * (0.7 + 0.8 * s.w) + s.w * 40.0;
    let x = fract(s.x + t * i_u.motes.z * (0.018 + 0.040 * z) + sin(swing) * (0.012 + 0.020 * z)) * 1.16 - 0.08;
    let y = fract(s.y + t * (0.035 + 0.075 * z) + 0.010 * sin(swing * 2.0)) * 1.16 - 0.08;
    let near = i_ss(0.90, 1.0, z);
    let size = mix(9.0, 21.0, z * z) + near * 17.0;
    let turn = cos(t * (1.1 + 1.6 * s.w) + s.x * 40.0);
    let angle = s.y * I_TAU + sin(swing) * 0.9 + t * (s.w - 0.5) * 1.2;
    return IMote(vec2f(x, y), vec2f(size, size * mix(0.22, 0.86, abs(turn))), angle, mix(0.45, 0.95, z) * (1.0 - 0.45 * near), mix(0.90, 0.35, near), turn, i_u.mote.rgb);
}
fn i_mote_look(uv: vec2f, look: vec4f, tint: vec3f) -> vec4f {
    // Broad and notched at the tip, narrow where it grew.
    let t = 0.5 + 0.5 * uv.x;
    let wide = 0.96 * pow(sin(3.1415927 * pow(t, 0.80)), 0.62);
    let notch = 1.0 - 0.09 * i_ss(0.20, 0.0, abs(uv.y));
    let edge = max(abs(uv.y) / max(wide, 0.02), t / notch);
    let a = i_ss(1.0, look.y, edge) * look.x;
    let front = i_ss(-0.15, 0.15, look.z);
    let deep = tint * mix(vec3f(0.80, 0.70, 0.76), vec3f(1.0, 0.86, 0.91), front);
    var c = mix(deep, mix(tint, vec3f(1.0), 0.45 * front), i_ss(0.0, 0.9, t));
    c *= 1.0 - 0.10 * exp(-i_sq(uv.y / 0.08)) * (1.0 - t);
    return vec4f(c * a, a);
}
