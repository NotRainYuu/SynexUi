// The drop freezes: arms grow out of it, then their branches.
var<private> i_side: f32;

fn i_flake(p: vec2f) -> f32 {
    let w = I_TAU / i_u.bits.z;
    let k = i_u.b.w;
    let a = i_mod(atan2(p.y, p.x) + i_u.c.y + I_TAU / 4.0 + w * 0.5, w) - w * 0.5;
    i_side = sign(a);
    let q = length(p) * vec2f(cos(a), abs(sin(a)));
    let v = vec2f(0.5, 0.8660254);
    var d = intro_line(q, vec2f(0.0), vec2f(i_u.c.x, 0.0), 0.034, 0.017);
    if (i_u.branch.x > 0.001) { d = intro_union(d, intro_line(q, vec2f(0.27, 0.0), vec2f(0.27, 0.0) + v * 0.17 * i_u.branch.x, 0.024, 0.014), k); }
    if (i_u.branch.y > 0.001) { d = intro_union(d, intro_line(q, vec2f(0.47, 0.0), vec2f(0.47, 0.0) + v * 0.21 * i_u.branch.y, 0.022, 0.013), k); }
    if (i_u.branch.z > 0.001) { d = intro_union(d, intro_line(q, vec2f(0.65, 0.0), vec2f(0.65, 0.0) + v * 0.11 * i_u.branch.z, 0.019, 0.012), k); }
    return d;
}
fn i_ending(p: vec2f, drop: f32) -> f32 {
    if (i_u.b.z > 0.001) { return intro_union(drop, i_flake(p), i_u.b.w); }
    return drop;
}
fn i_finish(px: vec4f, halo: vec4f, p: vec2f, d: f32, cov: f32) -> vec4f { return px + halo; }
fn i_bit(s: vec4f, i: u32) -> IDot { return i_splinter(s, i); }
fn i_bit_look(uv: vec2f, look: vec4f, tint: vec3f) -> vec4f { return i_round(uv, look, tint); }
