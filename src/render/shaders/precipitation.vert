#version 100
// Rain and snow: each particle a quad at a random place in a box around the camera (`in_position`,
// 0..1), which the shift moves through the box as the particles fall and the camera moves, wrapping
// at its sides. Raindrops are streaks along their motion relative to the camera, snowflakes
// round flakes that flutter as they fall. Positions are relative to the camera.
attribute vec3 in_position;
attribute vec4 in_color;
attribute vec2 in_uv;
uniform mat4 mvp;
// xyz: size of the box, w: 1 for snow
uniform vec4 particle_box;
// xyz: where the particles are in the box (fractions of it), w: seconds
uniform vec4 particle_shift;
// xyz: how far a drop moves relative to the camera while the frame is exposed
uniform vec4 streak;
varying highp vec2 v_uv;
varying highp float v_alpha;

const float TWO_PI = 6.283;

void main() {
    vec3 random = in_color.rgb / 255.0;
    vec3 position = (fract(in_position + particle_shift.xyz) - 0.5) * particle_box.xyz;
    bool snow = particle_box.w > 0.5;
    float time = particle_shift.w;
    if (snow) {
        position.x += sin(time * (0.6 + random.x) + random.y * TWO_PI) * 0.45;
        position.z += sin(time * (0.5 + random.z) + random.x * TWO_PI + 1.7) * 0.45;
    }
    float particle_distance = length(position);
    vec3 direction = position / max(particle_distance, 1e-3);
    vec3 corner;
    if (snow) {
        vec3 side = normalize(cross(direction, vec3(0.0, 1.0, 0.0)) + vec3(1e-4, 0.0, 0.0));
        vec3 up = cross(side, direction);
        float size = max(0.018 + 0.024 * random.z, particle_distance * 0.0016);
        corner = position + (side * in_uv.x + up * (in_uv.y * 2.0 - 1.0)) * size;
    } else {
        vec3 trail = streak.xyz * (0.75 + 0.5 * random.z);
        vec3 side = normalize(cross(direction, trail) + vec3(1e-5, 0.0, 0.0));
        corner = position - trail * in_uv.y + side * in_uv.x * max(0.004, particle_distance * 0.0011);
    }
    gl_Position = mvp * vec4(corner, 1.0);
    // fade out where they wrap at the box's sides, and right in front of the lens
    vec3 to_edge = abs(position) / (particle_box.xyz * 0.5);
    v_alpha = (1.0 - smoothstep(0.55, 1.0, max(max(to_edge.x, to_edge.y), to_edge.z))) * smoothstep(0.5, 2.0, particle_distance) * (0.55 + 0.45 * random.x);
    v_uv = in_uv;
}
