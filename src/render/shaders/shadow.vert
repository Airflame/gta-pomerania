#version 100
// The shadow pass: the opaque scene as seen from a light, into a depth map. The ground layers
// (roads, fields, lawns), draped a few centimetres over the ground, cast no shadows of their own:
// they would throw their edges onto the layers beside them. The ground under them casts instead.
// Self-lit geometry (lamp heads, globes, neon, signs) casts shadows like anything else, but not
// near the light whose map is drawn: there it is the light's own fixture (see `shadow.frag`).
attribute vec3 in_position;
attribute vec4 in_color;
attribute vec2 in_uv;
uniform mat4 model;
// camera-relative world to the light's clip space (see `Casting`)
uniform mat4 light_clip;
// xyz: the camera, which `light_clip` takes as the origin
uniform vec4 origin;
// x: 1 when the ground layers cast too (the ground itself)
uniform vec4 options;

// the point relative to the camera, and 1 on self-lit geometry
varying vec3 v_relative;
varying float v_self_lit;

// uv.y below this marks a ground layer (see `GROUND_LAYER_BELOW` in nature.glsl)
const float GROUND_LAYER_BELOW = -1.1;
// the material code of self-lit geometry (`MATERIAL_GLOW` in mesh.rs), and half the gap between
// two codes
const float MATERIAL_GLOW = 128.0;
const float MATERIAL_TOLERANCE = 8.0;

void main() {
    if (in_uv.y < GROUND_LAYER_BELOW && options.x < 0.5) {
        // outside the clip volume: the whole triangle is dropped
        gl_Position = vec4(2.0, 2.0, 2.0, 1.0);
        return;
    }
    v_self_lit = abs(in_color.a - MATERIAL_GLOW) < MATERIAL_TOLERANCE ? 1.0 : 0.0;
    vec4 world = model * vec4(in_position, 1.0);
    v_relative = world.xyz - origin.xyz;
    gl_Position = light_clip * vec4(v_relative, 1.0);
}
