fn color(p: vec2f, d: f32, grow: f32, time: f32) -> vec4f {
    let c = textureSampleLevel(i_mark_color, i_smooth, clamp(p / 1.2 + 0.5, vec2f(0.0), vec2f(1.0)), 0.0);
    return vec4f(c.rgb / max(c.a, 1e-3), 1.0);
}
