// Lights that wander and breathe.
fn i_mote(s: vec4f, t: f32) -> IMote {
    let z = s.z;
    let w = t * (0.16 + 0.16 * s.w);
    let a = s.w * 40.0;
    let way = vec2f(sin(w * 1.7 + a) + 0.5 * sin(w * 3.9 + a * 1.7), cos(w * 1.3 + a * 2.1) + 0.5 * sin(w * 3.1 + a));
    let p = fract(s.xy + way * vec2f(0.045, 0.060) + vec2f(t * i_u.motes.z * 0.004, 0.0)) * 1.1 - 0.05;
    let breath = pow(0.5 + 0.5 * sin(t * (0.9 + 0.9 * s.w) + s.x * 50.0), 2.2);
    let near = i_ss(0.86, 1.0, z);
    let size = mix(16.0, 34.0, z) + near * 46.0;
    return IMote(p, vec2f(size), 0.0, (0.06 + 0.94 * breath) * mix(0.55, 1.0, z) * (1.0 - 0.45 * near), near, 0.0, i_u.mote.rgb);
}
fn i_mote_look(uv: vec2f, look: vec4f, tint: vec3f) -> vec4f {
    let r = length(uv);
    let edge = i_ss(1.0, 0.45, r);
    let core = i_ss(mix(0.17, 0.42, look.y), 0.04, r);
    let halo = 0.42 * exp(-r * 3.4) * edge;
    let a = clamp(core * (1.0 - 0.5 * look.y) + halo, 0.0, 1.0) * look.x;
    return vec4f(mix(tint, vec3f(1.0), 0.60 * core * (1.0 - i_u.look.y)) * a, a * mix(0.45, 1.0, max(core, i_u.look.y)));
}
