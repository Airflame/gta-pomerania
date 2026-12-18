#version 100
// The shadow pass writes depth only (the colour is masked off). Self-lit geometry near the light
// whose map is drawn is that light's own fixture, and casts no shadow from it.
precision highp float;

// xyz: the light relative to the camera, w: how near it self-lit geometry is its fixture (0 for
// the sun and the moon), m
uniform vec4 fixture;

varying vec3 v_relative;
varying float v_self_lit;

void main() {
    if (v_self_lit > 0.5 && distance(v_relative, fixture.xyz) < fixture.w) discard;
    gl_FragColor = vec4(1.0);
}
