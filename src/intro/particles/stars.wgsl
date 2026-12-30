// A quiet sky. Now and then something falls through it.
fn i_mote(s: vec4f, t: f32) -> IMote {
    let z = s.z;
    if (s.w > 0.9962) {
        // Each has its own minute, so that they do not come together.
        let wait = 5.0 + 6.0 * s.x;
        let clock = t / wait + s.y * 7.0;
        let k = fract(clock) * wait / 0.85;
        let start = vec2f(intro_random(vec2f(floor(clock), s.x * 91.0)), intro_random(vec2f(floor(clock), s.y * 57.0)));
        let way = vec2f(0.82, 0.57) * i_u.res.y * 0.62;
        let at = (vec2f(0.9, 0.5) * start + vec2f(-0.05, 0.02)) * i_u.res.xy + way * k;
        let on = i_ss(0.0, 0.15, k) * i_ss(1.0, 0.55, k);
        return IMote(at / i_u.res.xy, vec2f(170.0, 5.0), atan2(way.y, way.x), on, 0.0, 2.0, i_u.mote.rgb);
    }
    let p = fract(s.xy + vec2f(t * i_u.motes.z * (0.0008 + 0.0022 * z), 0.0)) * 1.04 - 0.02;
    let blink = 0.62 + 0.38 * sin(t * (0.8 + 2.6 * s.w) + s.x * 60.0);
    let big = i_ss(0.955, 1.0, z);
    let size = mix(1.7, 3.6, z * z) + big * 22.0;
    // Some are bluish, some warm.
    let tone = mix(vec3f(0.74, 0.84, 1.0), vec3f(1.0, 0.90, 0.76), i_ss(0.35, 0.75, s.w));
    return IMote(p, vec2f(size), 0.0, blink * mix(0.35, 1.0, z), 0.25, step(0.001, big), i_u.mote.rgb * tone);
}
fn i_mote_look(uv: vec2f, look: vec4f, tint: vec3f) -> vec4f {
    if (look.z > 1.5) {
        let k = 0.5 + 0.5 * uv.x;
        let a = k * k * k * i_ss(1.0, 0.94, uv.x) * exp(-i_sq(uv.y / mix(0.10, 0.45, k))) * i_ss(1.0, 0.7, abs(uv.y)) * look.x;
        return vec4f(tint * a, a);
    }
    if (look.z > 0.5) {
        // Bright ones have a glint.
        let q = abs(uv);
        let r = length(uv);
        let cross = max(exp(-q.y * 26.0) * pow(max(1.0 - q.x, 0.0), 2.5), exp(-q.x * 26.0) * pow(max(1.0 - q.y, 0.0), 2.5));
        let a = clamp(i_ss(0.17, 0.06, r) + 0.75 * cross + 0.22 * exp(-r * 5.0) * i_ss(1.0, 0.6, r), 0.0, 1.0) * look.x;
        return vec4f(tint * a, a);
    }
    return i_round(uv, look, tint);
}
