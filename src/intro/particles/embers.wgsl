// Sparks rise from below, glow up and die away on their way.
fn i_mote(s: vec4f, t: f32) -> IMote {
    let z = s.z;
    let up = s.y + t * (0.045 + 0.110 * z);
    let age = fract(up);
    let turn = floor(up);
    let start = fract(s.x + intro_random(vec2f(turn, s.w * 97.0)));
    let sway = sin(t * (0.9 + s.w) + s.w * 40.0) * 0.018 + sin(t * 2.3 + s.x * 30.0) * 0.006;
    let x = fract(start + sway * (0.4 + age) + i_u.motes.z * 0.10 * age) * 1.1 - 0.05;
    let end = 0.55 + 0.45 * s.w;
    let y = 1.05 - age * 1.12;
    let near = i_ss(0.93, 1.0, z);
    let flicker = 0.62 + 0.38 * sin(t * (7.0 + 9.0 * s.w) + s.x * 60.0) * sin(t * 4.3 + s.y * 50.0);
    let alive = i_ss(0.0, 0.06, age) * i_ss(end, end * 0.45, age);
    let size = mix(7.0, 19.0, z * z) + near * 22.0;
    // Yellow, then orange, then dark red.
    let hot = mix(mix(i_u.mote.rgb, vec3f(1.0, 0.93, 0.72), 0.65), i_u.mote.rgb * vec3f(0.92, 0.52, 0.42), i_ss(0.0, end, age));
    return IMote(vec2f(x, y), vec2f(size), 0.0, alive * flicker * mix(0.6, 1.0, z) * (1.0 - 0.5 * near), mix(0.0, 1.0, near), 0.0, hot);
}
fn i_mote_look(uv: vec2f, look: vec4f, tint: vec3f) -> vec4f {
    let r = length(uv);
    let edge = i_ss(1.0, 0.55, r);
    let core = i_ss(0.30, 0.12, r) * (1.0 - look.y);
    let halo = (exp(-r * 4.2) * 0.62 + 0.30 * look.y * i_ss(1.0, 0.1, r)) * edge;
    let a = clamp(core + halo, 0.0, 1.0) * look.x;
    return vec4f(mix(tint, vec3f(1.0), 0.35 * core * (1.0 - i_u.look.y)) * a, a * mix(0.55, 1.0, max(core, i_u.look.y)));
}
