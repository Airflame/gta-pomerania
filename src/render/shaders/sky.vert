#version 100
attribute vec3 in_position;
attribute vec4 in_color;
attribute vec2 in_uv;
varying highp vec2 v_screen;
void main() {
    gl_Position = vec4(in_position.xy, 0.0, 1.0);
    v_screen = in_position.xy;
}
