// Helpers shared by the fragment shaders of the scene and the water: hashing and noise, the
// colour grade, and raindrops rippling water.

// Rec. 601 luma weights.
const vec3 LUMA = vec3(0.299, 0.587, 0.114);

float hash(vec2 point) {
    return fract(sin(dot(point, vec2(12.9898, 78.233))) * 43758.5453);
}

// Smooth value noise, about 0..1, with features about one unit apart.
float value_noise(vec2 point) {
    vec2 cell = floor(point);
    vec2 offset = fract(point);
    offset = offset * offset * (3.0 - 2.0 * offset);
    return mix(mix(hash(cell), hash(cell + vec2(1.0, 0.0)), offset.x), mix(hash(cell + vec2(0.0, 1.0)), hash(cell + vec2(1.0, 1.0)), offset.x), offset.y);
}

// `value_noise`, fading to its mean once a pixel (`footprint` wide, in the same units) covers much
// of a feature, so that it does not shimmer from afar.
float value_noise_smooth(vec2 point, float footprint) {
    return mix(0.5, value_noise(point), 1.0 - smoothstep(0.35, 0.9, footprint));
}

// The time-of-day colour grade (dusk: purple shadows, warm pink light), a little extra saturation.
vec3 color_grade(vec3 color) {
    float luminance = dot(color, LUMA);
    color *= mix(grade_shadows.rgb, grade_highlights.rgb, smoothstep(0.12, 0.85, luminance));
    float graded_luminance = dot(color, LUMA);
    return max(mix(vec3(graded_luminance), color, grade_shadows.w), 0.0);
}

// Rings of raindrops spreading on water: how far they tilt its reflection (xz).
vec2 ripples(vec2 point, float time) {
    vec2 tilt = vec2(0.0);
    for (int layer = 0; layer < 2; layer++) {
        float layer_number = float(layer);
        vec2 scaled = point / 0.85 + layer_number * vec2(0.37, 0.71);
        vec2 cell = floor(scaled);
        vec2 from_drop = fract(scaled) - 0.5 - (vec2(hash(cell + 3.7), hash(cell + 9.1)) - 0.5) * 0.5;
        float age = fract(time * 0.85 + hash(cell + layer_number * 19.0));
        float radius = length(from_drop);
        float ring = 1.0 - smoothstep(0.0, 0.07, abs(radius - age * 0.42));
        tilt += from_drop / max(radius, 1e-3) * ring * (1.0 - age);
    }
    return tilt * 0.18;
}

// Ice on still water in a hard frost (`storm.z`), in floes, with the snow lying on it
// (`weather.z`): its colour, mirroring a little of `reflection`, and (out) how much of the water at
// `position` it covers. `footprint`: how wide a pixel is there (m).
vec3 lake_ice(vec3 reflection, vec2 position, float footprint, out float ice) {
    float floes = value_noise_smooth(position / 23.0, footprint / 23.0) * 0.6 + value_noise_smooth(position / 5.0 + 17.0, footprint / 5.0) * 0.4;
    ice = smoothstep(floes - 0.06, floes + 0.06, storm.z * 1.15 - 0.08);
    float snow_on_ice = smoothstep(floes - 0.15, floes + 0.15, weather.z * 1.2 - 0.1);
    return color_grade(mix(vec3(0.55, 0.68, 0.80), vec3(0.84, 0.87, 0.95), snow_on_ice) * 0.81) + reflection * 0.12 * (1.0 - snow_on_ice);
}
