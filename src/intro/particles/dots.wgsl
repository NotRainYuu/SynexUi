// Moved by the app.
fn i_mote(s: vec4f, t: f32) -> IMote { return IMote(vec2f(9.0), vec2f(0.0), 0.0, 0.0, 0.0, 0.0, vec3f(0.0)); }
fn i_mote_look(uv: vec2f, look: vec4f, tint: vec3f) -> vec4f { return i_round(uv, look, tint); }
