#version 100
precision highp float;
varying highp vec2 v_uv;
varying highp float v_alpha;
// xyz: size of the box, w: 1 for snow
uniform vec4 particle_box;
// rgb and opacity
uniform vec4 color;
void main() {
    float alpha;
    if (particle_box.w > 0.5) {
        // a round flake
        alpha = 1.0 - smoothstep(0.3, 1.0, length(vec2(v_uv.x, v_uv.y * 2.0 - 1.0)));
    } else {
        // a streak, brightest at its head
        alpha = (1.0 - abs(v_uv.x)) * (1.0 - 0.75 * v_uv.y);
    }
    alpha *= v_alpha * color.a;
    gl_FragColor = vec4(color.rgb * alpha, alpha);
}
