// Everything falls into one point. After a moment of rest it bursts.
fn i_nova_size(grow: f32) -> f32 {
    return 0.36 * (1.0 + 0.10 * i_ss(0.0, 0.16, grow)) * (1.0 - i_ss(0.10, 0.74, grow)) + 0.034 * i_ss(0.35, 0.85, grow);
}
fn shape(p: vec2f, grow: f32, time: f32) -> f32 {
    let leave = intro_leave();
    return length(p) - i_nova_size(grow) * (1.0 - i_ss(0.0, 0.10, leave)) + 0.02 * i_ss(0.05, 0.12, leave);
}
fn color(p: vec2f, d: f32, grow: f32, time: f32) -> vec4f {
    // Like a small sun: golden at the edge, and hotter the smaller it gets.
    let hot = i_ss(0.15, 0.55, grow);
    let k = i_ss(0.0, mix(0.26, 0.012, hot), -d);
    return vec4f(mix(mix(i_u.glow.rgb, i_u.ice.rgb, 0.35 + 0.65 * hot), vec3f(1.0), k * 0.92), 1.0);
}
// A line of light through the middle that gets thinner towards its ends.
fn i_beam(p: vec2f, angle: f32, long: f32, wide: f32) -> f32 {
    let q = abs(intro_turn(p, angle));
    let k = clamp(1.0 - q.x / max(long, 1e-3), 0.0, 1.0);
    return k * k * exp(-q.y / (wide * (0.25 + 0.75 * k)));
}
fn light(p: vec2f, grow: f32, time: f32) -> vec4f {
    let leave = intro_leave();
    let r = length(p);
    let hot = mix(i_u.ice.rgb, vec3f(1.0), 0.7);
    var c = vec3f(0.0);

    // Sparks drawn in along straight lines, faster and faster.
    let pull = i_ss(0.05, 0.35, grow) * (1.0 - i_ss(0.72, 0.95, grow));
    if (pull > 0.0 && r < 1.7) {
        let lanes = 46.0;
        let at = atan2(p.y, p.x) / I_TAU * lanes;
        let lane = floor(at);
        let x = intro_random(vec2f(lane, 2.0));
        let k = fract(time * (0.75 + 0.5 * x) + x * 9.0);
        let head = mix(0.55 + 1.0 * intro_random(vec2f(lane, 5.0)), 0.04, k * k);
        let tail = 0.05 + 0.42 * k * k;
        let on = i_ss(head, head + 0.012, r) * i_ss(head + tail, head, r);
        let thin = exp(-i_sq((fract(at) - 0.5) * r * I_TAU / lanes / 0.0052));
        c += mix(i_u.glow.rgb, hot, 0.55) * on * thin * pull * i_ss(0.0, 0.25, k) * 0.95;
    }

    // The point itself: a glow and crossed beams, trembling a little.
    let lit = i_ss(0.45, 1.0, grow);
    let shiver = 1.0 + 0.07 * sin(time * 41.0) * sin(time * 27.0);
    let end = 1.0 - i_ss(0.0, 0.42, leave);
    let wide = 1.0 + 5.0 * leave;
    if (lit > 0.0) {
        let grown = lit * lit * shiver;
        var beams = i_beam(p, 0.0, 1.15 * grown * wide, 0.0085) + i_beam(p, I_TAU / 4.0, 0.80 * grown * wide, 0.0085);
        beams += 0.55 * (i_beam(p, I_TAU / 8.0, 0.36 * grown * wide, 0.0065) + i_beam(p, -I_TAU / 8.0, 0.36 * grown * wide, 0.0065));
        c += (mix(i_u.glow.rgb, hot, 0.65) * beams + hot * 0.5 * exp(-r / 0.045) + i_u.glow.rgb * 0.46 * exp(-r / 0.20)) * lit * end;
    }

    // The burst: a flash, long rays and a thin cloud behind the front.
    if (leave > 0.0) {
        let front = 2.6 * (1.0 - pow(1.0 - min(leave * 1.25, 1.0), 3.0));
        c += hot * 1.15 * exp(-leave * 15.0) * exp(-r / (0.35 + 3.0 * leave));
        let a = atan2(p.y, p.x) / I_TAU;
        var rays = 0.0;
        for (var i = 0; i < 2; i++) {
            let n = 34.0 + 27.0 * f32(i);
            let at = a * n + 0.37 * f32(i);
            let lane = i_mod(floor(at), n);
            let x = intro_random(vec2f(lane, 11.0 + f32(i)));
            let long = front * (0.30 + 0.70 * x * x);
            let near = long * i_ss(0.04, 0.55, leave) * 0.86;
            let k = clamp((r - near) / max(long - near, 1e-3), 0.0, 1.0);
            let thin = exp(-i_sq((fract(at) - 0.5) / ((0.10 + 0.10 * x) * (1.0 - 1.5 * min(leave, 0.5)))));
            rays += thin * i_ss(0.0, 0.12, k) * i_ss(1.0, 0.35, k) * (0.35 + 0.65 * x);
        }
        let fade = 1.0 - i_ss(0.10, 0.40, leave);
        c += mix(i_u.glow.rgb, hot, 0.45) * rays * fade * 0.75;
        let mist = intro_cloud(p * 2.2 / (0.4 + front) + 5.0);
        c += i_u.glow.rgb * 0.75 * mist * mist * i_ss(front * 0.95, front * 0.35, r) * i_ss(0.0, 0.1, leave) * (1.0 - i_ss(0.12, 0.62, leave));
    }
    // On paper light alone would not show.
    return vec4f(c, i_u.look.y * clamp(max(c.r, max(c.g, c.b)), 0.0, 1.0));
}

// Sparks on long arcs, white at first, then golden, then red.
fn i_bit(s: vec4f, i: u32) -> IDot {
    let t = i_u.bits.y;
    let v = clamp(t / (0.55 + 1.0 * s.z), 0.0, 1.0);
    let a = s.x * I_TAU;
    let speed = 0.55 + 2.6 * s.y * (0.35 + 0.65 * s.w);
    let slow = 1.0 - pow(1.0 - v, 2.6);
    let p = vec2f(cos(a), sin(a)) * speed * slow + vec2f(0.0, 0.95 * v * v);
    let go = vec2f(cos(a), sin(a)) * speed * 2.6 * pow(1.0 - v, 1.6) + vec2f(0.0, 1.9 * v);
    let px = i_u.res.z;
    let thin = (1.3 + 2.4 * s.z * s.z) * px;
    let long = thin + length(go) * i_u.large.x * 0.085 * (1.0 - 0.5 * v);
    let glint = 0.72 + 0.28 * sin(t * 38.0 + s.w * 60.0);
    let alpha = select(i_ss(0.0, 0.03, v) * (1.0 - v * v) * mix(1.0, glint, v), 0.0, t <= 0.0 || v >= 1.0);
    let warm = mix(mix(vec3f(1.0), i_u.ice.rgb, i_ss(0.0, 0.25, v)), i_u.glow.rgb * vec3f(1.0, 0.72, 0.6), i_ss(0.3, 0.9, v));
    return i_square(0.5 * i_u.res.xy + p * i_u.large.x, vec2f(long, thin * 2.2), atan2(go.y, go.x), vec4f(alpha, 0.0, 0.0, 0.0), warm, i);
}
fn i_bit_look(uv: vec2f, look: vec4f, tint: vec3f) -> vec4f {
    // Bright in front, fading along the trail.
    let k = 0.5 + 0.5 * uv.x;
    let a = exp(-i_sq(uv.y / mix(0.12, 0.42, k))) * k * k * i_ss(1.0, 0.86, uv.x) * i_ss(1.0, 0.7, abs(uv.y)) * look.x;
    return vec4f(tint * a, a * mix(0.35, 1.0, i_u.look.y));
}
