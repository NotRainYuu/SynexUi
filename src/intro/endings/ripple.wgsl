// The drop falls into still water: a crown stands up, and rings run over the interface.

// When it hits the water.
const RIPPLE_HIT = 0.36;

fn shape(p: vec2f, grow: f32, time: f32) -> f32 {
    let leave = intro_leave();
    let fall = clamp(grow / RIPPLE_HIT, 0.0, 1.0);
    let up = clamp((grow - RIPPLE_HIT) / (1.0 - RIPPLE_HIT), 0.0, 1.0);
    let rise = 1.0 - pow(1.0 - up, 2.6);
    let r = length(p);
    // It gets smaller while it falls away from the eye.
    var d = r - mix(0.36, 0.115, fall * fall) * (1.0 - i_ss(0.0, 0.22, up));
    if (up <= 0.0) { return d; }

    let gone = i_ss(0.0, 0.42, leave);
    let a = atan2(p.y, p.x) + 0.2;
    let n = 13.0;
    let lane = round(a * n / I_TAU);
    let x = intro_random(vec2f(i_mod(lane, n), 4.0));
    let wide = mix(0.12, 0.50, rise) + 0.9 * leave * (1.0 - 0.4 * leave);
    // The wall of the crown, thicker below each of its points.
    let lobes = pow(0.5 + 0.5 * cos(a * n), 2.0);
    let wall = abs(r - wide - 0.030 * lobes * rise) - (0.030 + 0.020 * lobes) * (1.0 - gone) * i_ss(0.0, 0.15, up) + 0.03 * gone;
    d = select(wall, intro_union(d, wall, 0.06), fall < 1.0 || up < 0.25);
    // Points that end in drops, and drops that came loose.
    let at = lane * I_TAU / n;
    let q = intro_turn(p, at - 0.2);
    let tip = wide + (0.075 + 0.075 * x) * rise;
    let stalk = intro_line(q, vec2f(wide, 0.0), vec2f(tip, 0.0), 0.024, 0.013) + 0.05 * gone;
    d = intro_union(d, stalk, 0.05);
    d = intro_union(d, length(q - vec2f(tip + 0.012, 0.0)) - (0.021 + 0.011 * x) * rise + 0.05 * gone, 0.03);
    let far = tip + (0.09 + 0.10 * x) * i_ss(0.25, 1.0, up) + 0.5 * leave;
    d = min(d, length(q - vec2f(far, 0.0)) - (0.008 + 0.011 * fract(x * 7.0)) * i_ss(0.25, 0.6, up) + 0.04 * gone);
    // The water swings back and throws up one round drop in the middle.
    let back = i_ss(0.35, 0.85, up);
    d = min(d, r - (0.095 + 0.010 * sin(time * 9.0)) * back + 0.14 * i_ss(0.0, 0.5, leave));
    d = min(d, abs(r - 0.235 * mix(0.7, 1.0, back) - 0.25 * leave) - 0.012 * back + 0.02 * gone);
    return d;
}
fn color(p: vec2f, d: f32, grow: f32, time: f32) -> vec4f { return vec4f(i_u.ice.rgb, 1.0); }

// How steep the water is, along the way out from the middle. `r` in heights of the window.
fn i_water(r: f32) -> f32 {
    let t = i_u.look.z;
    if (t <= 0.0) { return 0.0; }
    let em = i_u.large.x / i_u.res.y;
    var s = 0.0;
    // The first rings, from the drop itself.
    let front = 0.62 * t;
    let k = 60.0;
    s += sin((r - front) * k) * exp(-i_sq((r - front * 0.72) / (0.05 + 0.24 * t))) * exp(-t * 0.8) * i_ss(0.0, 0.2, t) * i_ss(0.10 * em, 0.55 * em, r);
    // The great wave that opens the veil, and those that follow it.
    let R = i_u.veil.y;
    if (R > 0.0) {
        let l = intro_leave();
        let back = (R - r) / 0.52;
        let wake = i_ss(-0.16, 0.06, back) * exp(-max(back, 0.0) * 2.1);
        s += 2.3 * sin((r - R) * 25.0) * wake * (1.0 - i_ss(0.55, 0.95, l));
    }
    return s;
}
fn light(p: vec2f, grow: f32, time: f32) -> vec4f {
    let q = p * i_u.large.x / i_u.res.y;
    let r = length(q);
    let s = i_water(r);
    if (abs(s) < 0.002) { return vec4f(0.0); }
    // Light falls in from the top left.
    let side = dot(q / max(r, 1e-4), normalize(vec2f(-0.55, -0.83)));
    let k = s * side;
    let m = max(k, 0.0);
    let a = clamp(0.34 * m * m / (0.6 + 0.6 * m) + 0.05 * max(s, 0.0), 0.0, 0.5);
    let dark = clamp(-k, 0.0, 1.0) * 0.13;
    return vec4f(mix(i_u.ice.rgb, vec3f(1.0), 0.55) * a, a * 0.45 + dark);
}

// The interface seen through the water. It is drawn below the veil.
@fragment fn i_fs_water(@builtin(position) pos: vec4f) -> @location(0) vec4f {
    let c = pos.xy - 0.5 * i_u.res.xy;
    let r = length(c) / i_u.res.y;
    let s = i_water(r);
    if (abs(s) < 0.002) { discard; }
    let dir = c / max(length(c), 1.0);
    let at = pos.xy - dir * s * 0.0085 * i_u.res.y;
    // How the picture is kept, see store.wgsl.
    let below = textureSampleLevel(i_below, i_smooth, clamp(at / i_u.res.xy, vec2f(0.0), vec2f(1.0)), 0.0).rgb * 1.6;
    return i_emit(vec4f(min(below, vec3f(1.0)), 1.0));
}

// Drops thrown up by the crown fall back.
fn i_bit(s: vec4f, i: u32) -> IDot {
    let t = i_u.bits.y;
    let v = clamp(t / (0.55 + 0.75 * s.z), 0.0, 1.0);
    let a = s.x * I_TAU;
    let p = vec2f(cos(a), sin(a)) * (0.52 + 0.12 * s.y + (0.35 + 1.5 * s.w) * (1.0 - pow(1.0 - v, 2.0)));
    // Larger while they are close to the eye.
    let high = sin(v * I_TAU * 0.5);
    let size = (2.5 + 8.0 * s.z * s.y) * (0.55 + 0.75 * high) * i_u.res.z;
    let alpha = select(i_ss(0.0, 0.08, v) * i_ss(1.0, 0.86, v), 0.0, t <= 0.0 || v >= 1.0);
    return i_square(0.5 * i_u.res.xy + p * i_u.large.x, vec2f(size), 0.0, vec4f(alpha, 0.0, 0.0, 0.0), i_u.ice.rgb, i);
}
fn i_bit_look(uv: vec2f, look: vec4f, tint: vec3f) -> vec4f {
    let r = length(uv);
    let on = i_ss(1.0, 0.75, r) * look.x;
    let rim = 0.22 + 0.55 * r * r;
    let spot = i_ss(0.34, 0.12, length(uv - vec2f(-0.30, -0.36)));
    return vec4f(tint * rim + spot, clamp(rim + spot, 0.0, 1.0)) * on;
}
