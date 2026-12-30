struct V {
    @builtin(position) pos: vec4f,
    @location(0) color: vec4f,
    @location(1) @interpolate(flat) clip: u32,
}

@vertex
fn vs(@location(0) pos: vec2f, @location(1) color: vec4f, @location(2) clip: u32) -> V {
    return V(to_ndc(pos), vec4f(color.rgb * color.a, color.a), clip);
}

@fragment
fn fs(in: V) -> @location(0) vec4f {
    return store(in.color * clip_alpha(in.clip, in.pos.xy));
}
