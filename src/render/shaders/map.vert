#version 100
// The 2D map's vertex shader (the fragment shader is the scene's). Like scene.vert, but the
// lines of the map can be widened: their vertices carry in uv how their corner moves (east,
// south) per metre of widening, and origin.w says how many metres. The map's colours are flat,
// so the fragment shader gets the plain uv.
attribute vec3 in_position;
attribute vec4 in_color;
attribute vec2 in_uv;
uniform mat4 mvp;
uniform mat4 model;
// w: how far the lines are widened on each side, m
uniform vec4 origin;
// xyz: camera position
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
// half the gap between two material codes
const float MATERIAL_TOLERANCE = 8.0;
// `PLAIN_UV` in patterns.rs: no windows, not a ground layer
const vec2 PLAIN_UV = vec2(0.0, -1.0);

void main() {
    vec4 world = model * vec4(in_position + vec3(in_uv.x, 0.0, in_uv.y) * origin.w, 1.0);
    v_from_camera = world.xyz - camera.xyz;
    gl_Position = mvp * world;
    vec3 color = in_color.rgb / 255.0;
    float material = in_color.a;
    float tinted = (material > MATERIAL_TINT - 5.0 || abs(material - MATERIAL_ADDITIVE_TINT) < MATERIAL_TOLERANCE) ? 1.0 : 0.0;
    v_color = mix(color, color * tint.rgb, tinted);
    v_material = material;
    v_uv = PLAIN_UV;
    v_world = world.xyz;
}
