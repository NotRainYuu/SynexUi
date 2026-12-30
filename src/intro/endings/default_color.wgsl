fn color(p: vec2f, d: f32, grow: f32, time: f32) -> vec4f {
    // A little deeper at the edge, and lit from above.
    let k = clamp(0.62 - 0.55 * p.y, 0.0, 1.0) * i_ss(-0.004, -0.03, d) + 0.12;
    return vec4f(mix(i_u.ice.rgb, vec3f(1.0), k * (1.0 - i_u.look.y)), 1.0);
}
