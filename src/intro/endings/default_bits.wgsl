fn i_bit(s: vec4f, i: u32) -> IDot { return i_splinter(s, i); }
fn i_bit_look(uv: vec2f, look: vec4f, tint: vec3f) -> vec4f { return i_round(uv, look, tint); }
