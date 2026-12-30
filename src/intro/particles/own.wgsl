// An icon or a picture of the app, falling like a leaf unless the app moves it.
fn i_mote(s: vec4f, t: f32) -> IMote {
    let z = s.z;
    let swing = t * (0.6 + 0.7 * s.w) + s.w * 40.0;
    let x = fract(s.x + t * i_u.motes.z * (0.012 + 0.030 * z) + sin(swing) * 0.014) * 1.16 - 0.08;
    let y = fract(s.y + t * (0.035 + 0.080 * z)) * 1.16 - 0.08;
    let near = i_ss(0.92, 1.0, z);
    let size = mix(11.0, 26.0, z * z) + near * 16.0;
    return IMote(vec2f(x, y), vec2f(size), sin(swing) * 0.55, mix(0.40, 0.95, z) * (1.0 - 0.45 * near), 1.0, 0.0, i_u.mote.rgb);
}
fn i_mote_look(uv: vec2f, look: vec4f, tint: vec3f) -> vec4f {
    let c = textureSample(i_sprite, i_smooth, uv * 0.5 + 0.5) * look.x;
    return vec4f(c.rgb * tint, c.a);
}
