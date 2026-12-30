// A bud whose petals turn open, one ring after the other, until the wind takes them.

// Petals per ring, the outermost first, how long and how wide they are, and when they open.
const BLOOM_COUNT = array<f32, 4>(9.0, 8.0, 7.0, 5.0);
const BLOOM_LONG = array<f32, 4>(0.92, 0.70, 0.49, 0.31);
const BLOOM_WIDE = array<f32, 4>(0.225, 0.195, 0.160, 0.125);
const BLOOM_WHEN = array<f32, 4>(0.0, 0.14, 0.28, 0.42);

struct IPetal { d: f32, along: f32, across: f32, id: f32, gone: f32 }

fn i_petal(p: vec2f, ring: i32, n: f32, grow: f32, time: f32) -> IPetal {
    let count = BLOOM_COUNT[ring];
    let f = f32(ring);
    let open = i_ss(BLOOM_WHEN[ring], BLOOM_WHEN[ring] + 0.55, grow);
    let id = intro_random(vec2f(i_mod(n, count) + 0.5, f * 7.0 + 0.5));
    // The outer petals leave first.
    let gone = clamp(intro_leave() * 1.9 - 0.10 * f - 0.35 * id, 0.0, 1.0);
    let sway = 0.022 * sin(time * 1.7 + id * 6.0) * open;
    let angle = (n + 0.5 * f32(ring % 2)) * I_TAU / count - 1.2 + (1.0 - open) * (1.5 - 0.25 * f) + sway + f * 0.13;
    var q = p - vec2f(0.55 + 0.4 * id, 0.10 - 0.5 * id) * gone * gone * 0.9;
    q = intro_turn(q, angle);
    q.x -= gone * (0.35 + 0.75 * id);
    q = intro_turn(q - vec2f(0.25, 0.0), gone * (id - 0.5) * 3.4) + vec2f(0.25, 0.0);
    let long = BLOOM_LONG[ring] * mix(0.36, 1.0, open) * (0.94 + 0.10 * id) * (1.0 - 0.45 * gone);
    let wide = BLOOM_WIDE[ring] * mix(0.62, 1.0, open) * (1.0 - 0.45 * gone);
    let t = clamp(q.x / long, 0.0, 1.0);
    // Narrow where it grows, round further out, with a small tip.
    let k = mix(0.50, 1.06, i_ss(0.0, 0.62, t)) * mix(1.0, 0.80, i_ss(0.80, 1.0, t));
    let r = vec2f(long * 0.5, wide);
    let e = vec2f(q.x - long * 0.5, q.y / k);
    let a = length(e / r);
    let b = length(e / (r * r));
    return IPetal(a * (a - 1.0) / max(b, 1e-3), t, q.y / (wide * k), id, gone);
}
// The petals around a point, ring after ring: the three closest of each ring, or all of them once
// they are no longer in order.
var<private> i_petals: array<IPetal, 29>;
var<private> i_ring_end: array<i32, 4>;
var<private> i_petals_at: vec2f = vec2f(1e9);

fn i_gather_petals(p: vec2f, grow: f32, time: f32) {
    if (all(i_petals_at == p)) { return; }
    i_petals_at = p;
    let all_of_them = intro_leave() > 0.0;
    var at = 0;
    for (var ring = 0; ring < 4; ring++) {
        let count = i32(BLOOM_COUNT[ring]);
        let f = f32(ring);
        let open = i_ss(BLOOM_WHEN[ring], BLOOM_WHEN[ring] + 0.55, grow);
        let angle = atan2(p.y, p.x) + 1.2 - (1.0 - open) * (1.5 - 0.25 * f) - f * 0.13;
        let near = round(angle * BLOOM_COUNT[ring] / I_TAU - 0.5 * f32(ring % 2)) - 1.0;
        let n = select(3, count, all_of_them);
        for (var j = 0; j < n; j++) {
            i_petals[at] = i_petal(p, ring, f32(j) + select(near, 0.0, all_of_them), grow, time);
            at++;
        }
        i_ring_end[ring] = at;
    }
}
fn shape(p: vec2f, grow: f32, time: f32) -> f32 {
    let leave = intro_leave();
    let r = length(p);
    // Nothing is out here.
    if (r > 1.7 + leave * 2.0) { return r - 1.0 - leave * 2.0; }
    i_gather_petals(p, grow, time);
    var d = r - 0.10 * (1.0 - i_ss(0.0, 0.5, leave));
    for (var i = 0; i < i_ring_end[3]; i++) {
        d = min(d, i_petals[i].d + 9.0 * step(1.0, i_petals[i].gone));
    }
    return d;
}
fn color(p: vec2f, d: f32, grow: f32, time: f32) -> vec4f {
    let aa = 1.0 / i_u.large.x;
    if (d > aa) { return vec4f(0.0); }
    let leave = intro_leave();
    let deep = mix(i_u.glow.rgb, i_u.ice.rgb, 0.22);
    i_gather_petals(p, grow, time);
    var c = vec4f(0.0);
    var i = 0;
    for (var ring = 0; ring < 4; ring++) {
        let f = f32(ring);
        // Every ring throws a soft shadow on the one below it.
        var under = 1e3;
        for (var j = i; j < i_ring_end[ring]; j++) { under = min(under, i_petals[j].d + i_petals[j].gone); }
        c = vec4f(mix(c.rgb, c.rgb * mix(deep, vec3f(0.5), 0.35), 0.52 * exp(-max(under, 0.0) / 0.050)), c.a);
        for (; i < i_ring_end[ring]; i++) {
            let petal = i_petals[i];
            // A thin shadow between neighbours.
            let line = 0.30 * exp(-max(petal.d, 0.0) / 0.020) * (1.0 - petal.gone);
            c = vec4f(mix(c.rgb, c.rgb * deep, line), c.a);
            let on = i_ss(aa, -aa, petal.d) * (1.0 - i_ss(0.55, 1.0, petal.gone));
            if (on <= 0.0) { continue; }
            let t = petal.along;
            let s = petal.across;
            var col = mix(deep, i_u.ice.rgb, i_ss(0.02, 0.60, t));
            col = mix(col, vec3f(1.0), (0.70 - 0.08 * f) * i_ss(0.42, 1.0, t));
            // Curved across, with a fold along the middle and fine veins.
            let shade = 0.09 * (0.5 + 0.5 * s) + 0.09 * exp(-i_sq(s / 0.09)) * (1.0 - t) + 0.05 * (0.5 + 0.5 * sin(s * 30.0)) * i_ss(1.0, 0.3, t);
            col = mix(col, col * deep, shade * 1.4);
            col += 0.14 * exp(-i_sq(petal.d / 0.010));
            c = i_over(vec4f(col * on, on), c);
        }
    }
    // The heart: a small dome with golden dust around it.
    let heart = i_ss(0.25, 0.75, grow) * (1.0 - i_ss(0.0, 0.35, leave));
    let r = length(p);
    let gold = mix(vec3f(1.0, 0.80, 0.42), vec3f(1.0, 0.95, 0.72), i_ss(0.09, 0.0, length(p + vec2f(0.03, 0.04))));
    let on = i_ss(0.075 + aa, 0.075 - aa, r) * heart;
    c = i_over(vec4f(gold * on, on), vec4f(c.rgb * (1.0 - 0.35 * exp(-max(r - 0.075, 0.0) / 0.03) * heart), c.a));
    let a = floor(atan2(p.y, p.x) / I_TAU * 22.0) + 0.5;
    let at = (0.115 + 0.045 * intro_random(vec2f(a, 3.0))) * vec2f(cos(a * I_TAU / 22.0), sin(a * I_TAU / 22.0));
    let dust = i_ss(0.0125 + aa, 0.0125 - aa, length(p - at)) * heart;
    c = i_over(vec4f(vec3f(1.0, 0.86, 0.50) * dust, dust), c);
    return vec4f(c.rgb / max(c.a, 1e-3), c.a);
}
