// Ink dropped into clear water: it unrolls into clouds, and the clouds dissolve.
fn shape(p: vec2f, grow: f32, time: f32) -> f32 {
    return length(p) - 0.36 * (1.0 - i_ss(0.10, 0.75, grow));
}
fn color(p: vec2f, d: f32, grow: f32, time: f32) -> vec4f { return vec4f(0.0); }

// How much ink there is.
fn i_ink(p: vec2f, grow: f32, time: f32) -> f32 {
    let leave = intro_leave();
    let out = 1.0 - pow(1.0 - grow, 2.2);
    let size = mix(0.37, 0.78, out) + 0.05 * time * grow + 1.5 * leave * (1.0 - 0.35 * leave);
    let r = length(p);
    if (r > size + 0.75) { return 0.0; }
    // Currents bend the cloud, further out more and more.
    let bend = 0.72 * out + 0.35 * leave;
    let slow = time * 0.16;
    let a = vec2f(intro_cloud(p * 1.7 + vec2f(1.3, slow)), intro_cloud(p * 1.7 + vec2f(slow, 8.7))) - 0.5;
    let q = p + a * bend * 1.35;
    let b = vec2f(intro_cloud(q * 3.1 + vec2f(4.1, -slow * 1.6)), intro_cloud(q * 3.1 + vec2f(-slow * 1.6, 2.9))) - 0.5;
    let w = q + b * bend * 0.62;
    let fill = i_ss(size, size * mix(0.93, 0.28, i_ss(0.0, 0.6, grow)), length(w));
    // Threads and folds: thin where the current pulls them apart.
    let folds = intro_cloud(w * 4.2 + a * 3.0);
    let thread = 1.0 - abs(2.0 * intro_cloud(w * 2.6 + 11.0) - 1.0);
    let rough = mix(1.0, 0.25 + 1.05 * i_ss(0.30, 0.72, folds) + 0.55 * thread * thread - 0.30, i_ss(0.05, 0.75, grow));
    var k = fill * rough;
    // Like a real wash it is darkest where it stops.
    k += 0.22 * i_ss(0.02, 0.14, k) * i_ss(0.34, 0.16, k);
    return clamp(k * mix(1.25, 0.92, out), 0.0, 1.0) * i_ss(0.0, 0.16, grow) * (1.0 - i_ss(0.10, 0.72, leave));
}
fn light(p: vec2f, grow: f32, time: f32) -> vec4f {
    let k = i_ink(p, grow, time);
    if (k <= 0.0) { return vec4f(0.0); }
    // Thin ink is bluish and lets the paper through.
    let c = mix(i_u.glow.rgb, i_u.ice.rgb, i_ss(0.10, 0.85, k));
    let a = 0.95 * k;
    return vec4f(c * a, a);
}

// Fine specks that drift away from the cloud.
fn i_bit(s: vec4f, i: u32) -> IDot {
    let t = i_u.bits.y;
    let v = clamp(t / (0.8 + 0.8 * s.z), 0.0, 1.0);
    let a = s.x * I_TAU;
    let far = 0.35 + 0.5 * s.y + (0.4 + 1.1 * s.w) * (1.0 - pow(1.0 - v, 2.0));
    let p = vec2f(cos(a), sin(a)) * far + vec2f(0.06 * sin(t * 2.0 + s.w * 20.0), 0.10 * v);
    let alpha = select(i_ss(0.0, 0.2, v) * (1.0 - v) * 0.7, 0.0, t <= 0.0 || v >= 1.0);
    let size = (2.0 + 9.0 * s.z * s.z) * i_u.res.z * (1.0 + 0.9 * v);
    return i_square(0.5 * i_u.res.xy + p * i_u.large.x, vec2f(size), 0.0, vec4f(alpha, 0.35 * (1.0 - v), 0.0, 0.0), i_u.ice.rgb, i);
}
fn i_bit_look(uv: vec2f, look: vec4f, tint: vec3f) -> vec4f { return i_round(uv, look, tint); }
