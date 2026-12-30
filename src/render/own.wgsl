// Around the code of `Background::shader`.

struct Own {
    size: vec2f,
    pointer: vec2f,
    colors: array<vec4f, 4>,
    time: f32,
    _pad: vec3f,
}

@group(0) @binding(0) var<uniform> OWN: Own;

@vertex
fn own_vertex(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f {
    let p = vec2f(f32((i << 1u) & 2u), f32(i & 2u));
    return vec4f(p * 2.0 - 1.0, 0.0, 1.0);
}

@fragment
fn own_fragment(@builtin(position) pos: vec4f) -> @location(0) vec4f {
    return vec4f(clamp(wallpaper(pos.xy / OWN.size, OWN.time), vec3f(0.0), vec3f(1.0)), 1.0);
}

fn color(i: i32) -> vec3f {
    return OWN.colors[clamp(i, 0, 3)].rgb;
}

fn aspect() -> f32 {
    return OWN.size.x / OWN.size.y;
}

fn pointer() -> vec2f {
    return OWN.pointer;
}

fn rotate(p: vec2f, a: f32) -> vec2f {
    let s = sin(a);
    let c = cos(a);
    return vec2f(c * p.x - s * p.y, s * p.x + c * p.y);
}
