// How the picture is kept while it is being drawn, for every shader.

// The built-in scenes have lights brighter than white, which make the glass above them glow.
// So white is not the largest number that fits: there is room up to this.
const ROOM: f32 = 1.6;

// What a shader draws into the picture.
fn store(c: vec4f) -> vec4f {
    return vec4f(c.rgb / ROOM, c.a);
}

// What it was before.
fn restore(c: vec4f) -> vec3f {
    return c.rgb * ROOM;
}

fn to_linear(c: vec3f) -> vec3f {
    let x = max(c, vec3f(0.0));
    return select(pow((x + 0.055) / 1.055, vec3f(2.4)), x / 12.92, x <= vec3f(0.04045));
}
