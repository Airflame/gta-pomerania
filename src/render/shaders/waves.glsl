// The sea's waves: the same sum of Gerstner waves as `Waves` in water/waves.rs (keep
// WAVE_COUNT in step with it). Each wave's pair of vectors:
// waves[2i]: direction (x, z), wavenumber (rad/m), angular frequency (rad/s);
// waves[2i + 1]: amplitude (m), horizontal swing (m), phase (rad), wavelength (m).
uniform highp vec4 waves[12];
// x: seconds, y: the waves' amplitude (m), z: 1 / the depth (m) under which they break,
// w: the swash, as a depth (m) (see `Waves::shoaling`)
uniform highp vec4 sea_state;

const int WAVE_COUNT = 6;

// The share of the waves' amplitude left over water this deep (m).
float shoaling(float depth) {
    return clamp((depth + sea_state.w) * sea_state.z, 0.0, 1.0);
}

// The phase of wave `index` at the still-water point `plan`.
float wave_angle(vec4 shape, vec4 size, vec2 plan) {
    return shape.z * dot(shape.xy, plan) - shape.w * sea_state.x + size.z;
}

// How far the waves carry the still-water point `plan` (x and z) and lift it (y), m. Each wave
// fades out where the mesh's `spacing` (m) is too coarse to draw it.
vec3 wave_displacement(vec2 plan, float spacing) {
    vec3 displacement = vec3(0.0);
    for (int index = 0; index < WAVE_COUNT; index++) {
        vec4 shape = waves[index * 2];
        vec4 size = waves[index * 2 + 1];
        float drawn = 1.0 - smoothstep(0.12, 0.25, spacing / size.w);
        float angle = wave_angle(shape, size, plan);
        displacement.xz += shape.xy * (size.y * cos(angle) * drawn);
        displacement.y += size.x * sin(angle) * drawn;
    }
    return displacement;
}

// The waves' normal at the still-water point `plan` (not normalised: its y falls towards 0
// where the crests sharpen), with the waves scaled by `scale`. Each wave fades out where a
// pixel (`footprint` wide, m) covers too much of it to show it.
vec3 wave_normal(vec2 plan, float footprint, float scale) {
    vec3 normal = vec3(0.0, 1.0, 0.0);
    for (int index = 0; index < WAVE_COUNT; index++) {
        vec4 shape = waves[index * 2];
        vec4 size = waves[index * 2 + 1];
        float shown = (1.0 - smoothstep(0.3, 0.8, footprint / size.w)) * scale;
        float angle = wave_angle(shape, size, plan);
        normal.xz -= shape.xy * (shape.z * size.x * cos(angle) * shown);
        normal.y -= shape.z * size.y * sin(angle) * shown;
    }
    return normal;
}
