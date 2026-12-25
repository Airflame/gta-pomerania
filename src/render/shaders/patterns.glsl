// Building blocks of the procedural surfaces (nature.glsl, paving.glsl, facades.glsl): noise,
// stripes and dots that fade into their average once a pixel covers a good part of them, so that
// nothing shimmers from afar.

const float PI = 3.14159265;
const float TAU = 6.28318531;

// Dots (`speckles`): their radius, as a share of their cell.
const float DOT_RADIUS = 0.2;

// Grains of a few centimetres repeat every this many metres: tens of kilometres from the origin
// the numbers of their cells would be too large for `hash` to tell apart.
const float FINE_PERIOD = 512.0;

// The position for patterns with features of a few centimetres (see `FINE_PERIOD`).
vec2 fine_position(vec2 position) {
    return mod(position, FINE_PERIOD);
}

// Value noise is aligned to its grid: the octaves of a texture are turned against each other
// (by about 37 and 61 degrees) so that the grid does not show.
const mat2 TURN_A = mat2(0.799, 0.602, -0.602, 0.799);
const mat2 TURN_B = mat2(0.485, 0.875, -0.875, 0.485);

// How much of a pattern with features `size` apart shows to a pixel `footprint` wide (1 near, 0
// far; as `value_noise_smooth`).
float detail(float footprint, float size) {
    return 1.0 - smoothstep(0.35, 0.9, footprint / size);
}

// Value noise with features `size` apart (m), moved by `salt`, fading to its mean from afar.
float noise_at(vec2 position, float size, float footprint, float salt) {
    return value_noise_smooth(position / size + salt, footprint / size);
}

// Stripes: 1 where fract(position) >= threshold, else 0, averaged over the pixel_width periods a
// pixel spans, so that they blur into their mean instead of shimmering when a pixel covers much
// of a stripe. (The width is held above 0.02: the position runs to thousands of periods, where
// fract keeps ~0.001 of a period.)
float stripes(float position, float threshold, float pixel_width) {
    pixel_width = max(pixel_width, 0.02);
    vec2 ends = vec2(position - 0.5 * pixel_width, position + 0.5 * pixel_width);
    vec2 fractions = fract(ends);
    return ((floor(ends.y) - floor(ends.x)) * (1.0 - threshold) + max(fractions.y - threshold, 0.0) - max(fractions.x - threshold, 0.0)) / pixel_width;
}

// Distance along `direction` (radians) and how much of it a pixel spans.
vec2 along_direction(vec2 position, float direction, float footprint) {
    float along = dot(position, vec2(cos(direction), sin(direction)));
#ifdef HAS_DERIVATIVES
    return vec2(along, fwidth(along));
#else
    return vec2(along, footprint);
#endif
}

// Dots in a grid of cells `cell` wide (m): in `density` (0..1) of the cells a round dot of
// `radius` (share of the cell) at a random spot, a little bigger or smaller. Returns how much of
// the pixel they cover, fading into their mean cover from afar; `pick` (0..1) tells them apart.
float speckles(vec2 position, float cell, float radius, float density, float footprint, float salt, out float pick) {
    vec2 scaled = position / cell;
    vec2 cell_index = floor(scaled);
    vec2 centre = vec2(0.5) + (vec2(hash(cell_index + salt), hash(cell_index + salt + 17.0)) - 0.5) * (1.0 - 2.0 * radius);
    float present = step(hash(cell_index + salt + 31.0), density);
    pick = hash(cell_index + salt + 47.0);
    float dot_radius = radius * (0.7 + 0.6 * fract(pick * 7.0));
    float edge = max(footprint / cell, 0.02);
    float dot_cover = present * (1.0 - smoothstep(dot_radius - edge, dot_radius + edge, length(fract(scaled) - centre)));
    return mix(PI * radius * radius * density, dot_cover, detail(footprint, cell));
}

// Smooth noise in space, 0..1, with features `size` apart (m), fading to its mean from afar.
float noise_in_space(vec3 position, float size, float footprint) {
    vec3 scaled = position / size;
    float layer = floor(scaled.y);
    float between = fract(scaled.y);
    between = between * between * (3.0 - 2.0 * between);
    // (each layer is a plane of `value_noise` of its own)
    float below = value_noise(scaled.xz + layer * vec2(37.0, 17.0));
    float above = value_noise(scaled.xz + (layer + 1.0) * vec2(37.0, 17.0));
    return mix(0.5, mix(below, above, between), detail(footprint, size));
}
