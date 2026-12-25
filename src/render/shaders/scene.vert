#version 100
attribute vec3 in_position;
attribute vec4 in_color;
attribute vec2 in_uv;
uniform mat4 mvp;
uniform mat4 model;
// xyz: the point that `mvp` takes as the origin (the camera, see `Renderer::set_camera`)
uniform vec4 origin;
// xyz: camera position, w: where the fog ends
uniform vec4 camera;
uniform vec4 tint;
varying lowp vec3 v_color;
varying highp vec2 v_uv;
varying highp vec3 v_world;
varying highp float v_material;
varying highp vec3 v_from_camera;

// material codes multiplied by the tint (see `MATERIAL_*` in mesh.rs)
const float MATERIAL_TINT = 255.0;
const float MATERIAL_ADDITIVE_TINT = 192.0;
const float MATERIAL_POOL_TINT = 176.0;
const float MATERIAL_INDOOR = 224.0;
// half the gap between two material codes
const float MATERIAL_TOLERANCE = 8.0;

void main() {
    vec4 world = model * vec4(in_position, 1.0);
    v_from_camera = world.xyz - camera.xyz;
    // relative to the camera before the projection: world coordinates run to 13 km, where f32
    // steps are ~1 mm, and the projection would turn that rounding into centimetres of depth
    // jitter (the ground layers flicker far from the origin)
    gl_Position = mvp * vec4(world.xyz - origin.xyz, 1.0);
    vec3 color = in_color.rgb / 255.0;
    float material = in_color.a;
    float tinted = (material > MATERIAL_TINT - 5.0 || abs(material - MATERIAL_ADDITIVE_TINT) < MATERIAL_TOLERANCE || abs(material - MATERIAL_POOL_TINT) < MATERIAL_TOLERANCE || abs(material - MATERIAL_INDOOR) < MATERIAL_TOLERANCE) ? 1.0 : 0.0;
    v_color = mix(color, color * tint.rgb, tinted);
    v_material = material;
    v_uv = in_uv;
    v_world = world.xyz;
}
