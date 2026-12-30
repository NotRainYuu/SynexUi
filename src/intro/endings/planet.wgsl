// The drop starts to spin and becomes a planet. Grains gather around it and form its rings.
const PLANET_TILT = -0.36;
const PLANET_FLAT = 0.27;
const PLANET_SUN = vec3f(-0.62, -0.46, 0.64);

fn i_planet_size() -> f32 { return 0.375 * (1.0 - 0.45 * i_ss(0.0, 0.7, intro_leave())); }

fn shape(p: vec2f, grow: f32, time: f32) -> f32 {
    return length(p) - i_planet_size();
}
fn color(p: vec2f, d: f32, grow: f32, time: f32) -> vec4f {
    let size = i_planet_size();
    let q = intro_turn(p, PLANET_TILT) / size;
    let z = sqrt(max(1.0 - dot(q, q), 0.0));
    let sun = normalize(PLANET_SUN);
    let turned = intro_turn(sun.xy, PLANET_TILT);
    let n = vec3f(q, z);
    // Bands of cloud that run at different speeds.
    let lat = q.y * 0.97 - z * 0.24;
    let deep = q.y * 0.24 + z * 0.97;
    let lon = atan2(q.x, deep) + time * 0.55 + 0.12 * sin(lat * 9.0);
    let swirl = intro_cloud(vec2f(lon * 1.9, lat * 7.0)) - 0.5;
    let band = intro_noise(vec2f(lat * 6.5 + swirl * 1.3, 3.5));
    let fine = intro_cloud(vec2f(lon * 3.4 + swirl * 2.0, lat * 24.0));
    let low = mix(i_u.ice.rgb, i_u.glow.rgb, 0.52) * 0.72;
    var c = mix(low, i_u.ice.rgb, i_ss(0.25, 0.75, band));
    c = mix(c, vec3f(1.0), 0.34 * i_ss(0.50, 0.85, fine) + 0.10 * i_ss(0.7, 0.9, band));
    // One great storm.
    let storm = vec2f(i_mod(lon + 1.2, I_TAU) - I_TAU / 2.0, (lat - 0.34) * 2.1);
    c = mix(c, mix(i_u.glow.rgb, i_u.ice.rgb, 0.25), 0.60 * i_ss(0.34, 0.18, length(storm)));
    // Day and night.
    let day = dot(n, vec3f(turned, sun.z));
    let lit = i_ss(-0.12, 0.85, day);
    c *= 0.05 + 1.04 * lit;
    // Shadow of the rings.
    let over = abs(q.y - 0.10 * z - 0.05) ;
    c *= 1.0 - 0.34 * i_ss(0.075, 0.03, over) * i_ss(0.55, 1.0, grow) * lit;
    // Air at the edge.
    let edge = pow(1.0 - z, 2.6);
    c += i_u.glow.rgb * edge * (0.16 + 0.95 * i_ss(-0.35, 0.7, day));
    return vec4f(c, 1.0 - i_ss(0.12, 0.60, intro_leave()));
}
fn light(p: vec2f, grow: f32, time: f32) -> vec4f {
    let leave = intro_leave();
    let come = i_ss(0.18, 1.0, grow);
    if (come <= 0.0) { return vec4f(0.0); }
    let size = i_planet_size();
    var out = vec4f(0.0);
    // Air around it.
    let r = length(p);
    let sunny = 0.55 - 0.45 * dot(p / max(r, 1e-3), normalize(vec2f(0.62, 0.46)));
    let air = i_u.glow.rgb * 0.36 * exp(-max(r - size, 0.0) / 0.07) * step(size, r) * sunny * come * (1.0 - i_ss(0.0, 0.5, leave));
    out = vec4f(air, 0.0);

    let q = intro_turn(p, PLANET_TILT);
    let e = vec2f(q.x, q.y / PLANET_FLAT);
    // From far away while they gather, and away again at the end.
    let zoom = mix(1.75, 1.0, 1.0 - pow(1.0 - come, 3.0)) + 3.2 * leave * leave + 0.7 * leave;
    let rr = length(e) / zoom;
    if (rr > 0.46 && rr < 1.06) {
        let a = atan2(e.y, e.x);
        // The inner grains are faster.
        let turn = a - time * 0.9 / (rr * rr) * 0.55 - (1.0 - come) * 5.0 * (1.2 - rr);
        let fine = intro_noise(vec2f(rr * 95.0, 1.5)) * 0.55 + intro_noise(vec2f(rr * 34.0, 7.5)) * 0.45;
        var k = i_ss(0.50, 0.55, rr) * i_ss(1.0, 0.95, rr) * (0.35 + 0.80 * fine);
        k *= 1.0 - 0.88 * i_ss(0.018, 0.008, abs(rr - 0.815));
        k *= 1.0 - 0.45 * i_ss(0.62, 0.56, rr);
        // Single grains, which are all there is at the beginning and at the end.
        let cell = vec2f(floor(rr * 60.0), floor(i_mod(turn, I_TAU) / I_TAU * 260.0));
        let grain = i_ss(0.80, 1.0, intro_random(cell));
        let loose = max(1.0 - i_ss(0.45, 1.0, come), i_ss(0.0, 0.35, leave));
        k = mix(k * (0.88 + 0.35 * grain), grain * 0.95 * i_ss(0.48, 0.58, rr) * i_ss(1.04, 0.92, rr), loose);
        // Swept in from one side.
        let swept = i_ss(0.0, 0.22, come * 1.3 - i_mod(a + 2.2, I_TAU) / I_TAU);
        k *= swept * (1.0 - i_ss(0.25, 0.80, leave));
        // Behind the planet, and in its shadow.
        let behind = q.y < 0.0;
        if (behind) { k *= i_ss(size - 0.004, size + 0.004, r); }
        let sun = intro_turn(normalize(PLANET_SUN.xy), PLANET_TILT);
        let away = dot(e / zoom, -normalize(vec2f(sun.x, sun.y)));
        let beside = abs(dot(e / zoom, vec2f(-sun.y, sun.x)));
        k *= 1.0 - 0.82 * step(0.0, away) * i_ss(0.40, 0.33, beside) * step(q.y, 0.0) * (1.0 - leave);
        let c = mix(i_u.ring.rgb, i_u.ice.rgb, i_ss(0.55, 0.95, rr)) * (0.86 + 0.30 * fine);
        k = clamp(k, 0.0, 1.0);
        out = i_over(vec4f(c * k, k) * 0.94, out);
    }
    // A small moon.
    let m = time * 0.75 + 2.4;
    let orbit = vec2f(cos(m) * 1.27, sin(m) * 1.27 * PLANET_FLAT);
    let at = intro_turn(orbit * (1.0 + 2.0 * leave * leave), -PLANET_TILT);
    let md = length(p - at) - 0.036 * i_ss(0.55, 0.95, grow);
    let aa = 1.0 / i_u.large.x;
    let hidden = step(orbit.y, 0.0) * i_ss(size + 0.004, size - 0.004, r);
    let on = i_ss(aa, -aa, md) * (1.0 - hidden) * (1.0 - i_ss(0.2, 0.6, leave)) * i_ss(0.55, 0.8, grow);
    let phase = i_ss(-0.6, 0.8, dot((p - at) / 0.036, normalize(PLANET_SUN.xy)));
    return i_over(vec4f(mix(i_u.glow.rgb * 0.25, mix(i_u.ring.rgb, vec3f(1.0), 0.6), phase) * on, on), out);
}

// Grains of the rings go on turning while they fly away.
fn i_bit(s: vec4f, i: u32) -> IDot {
    let t = i_u.bits.y;
    let v = clamp(t / (0.7 + 0.8 * s.z), 0.0, 1.0);
    let far = 0.52 + 0.48 * s.y + (0.9 + 2.4 * s.w) * (1.0 - pow(1.0 - v, 2.0));
    let a = s.x * I_TAU + (1.0 - pow(1.0 - v, 2.0)) * (1.5 - s.y);
    let p = intro_turn(vec2f(cos(a), sin(a) * PLANET_FLAT) * far, -PLANET_TILT);
    let alpha = select(i_ss(0.0, 0.10, v) * (1.0 - v * v), 0.0, t <= 0.0 || v >= 1.0);
    let size = (1.4 + 3.6 * s.z * s.z) * i_u.res.z * (1.0 + 0.5 * v);
    return i_square(0.5 * i_u.res.xy + p * i_u.large.x, vec2f(size), 0.0, vec4f(alpha, 0.25, 0.0, 0.0), mix(i_u.ring.rgb, i_u.ice.rgb, s.w), i);
}
fn i_bit_look(uv: vec2f, look: vec4f, tint: vec3f) -> vec4f { return i_round(uv, look, tint); }
