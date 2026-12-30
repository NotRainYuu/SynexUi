// For every ending that is given by `shape`, `color` and `light`.
var<private> i_side: f32;

fn i_ending(p: vec2f, drop: f32) -> f32 {
    let k = i_u.form.y;
    if (i_u.look.x <= 0.0) { return drop; }
    let d = shape(p, i_u.form.x, k);
    if (i_u.look.x >= 1.0) { return d; }
    return mix(drop, d, i_u.look.x);
}
fn i_finish(px: vec4f, halo: vec4f, p: vec2f, d: f32, cov: f32) -> vec4f {
    var c = px;
    if (i_u.look.w > 0.0) {
        let own = color(p, d, i_u.form.x, i_u.form.y);
        c = mix(c, vec4f(own.rgb * own.a, own.a) * cov, i_u.look.w);
    }
    c += halo;
    if (i_u.look.x > 0.0) { c = i_over(light(p, i_u.form.x, i_u.form.y), c); }
    return c;
}
