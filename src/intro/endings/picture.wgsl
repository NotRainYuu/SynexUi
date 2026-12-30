// An icon or a picture of the app.
fn shape(p: vec2f, grow: f32, time: f32) -> f32 {
    let c = clamp(p, vec2f(-I_HALF + 0.006), vec2f(I_HALF - 0.006));
    return textureSampleLevel(i_mark, i_smooth, (c + I_HALF) / (2.0 * I_HALF), 0.0).r + length(p - c);
}
