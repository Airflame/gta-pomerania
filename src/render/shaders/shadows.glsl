// Shadows in the scene: how much of the key light (the sun by day, the moon by night) reaches a
// point, looked up in the cascades of the sun atlas (see `render/shadows`).

uniform sampler2D sun_shadow_map;
// camera-relative world to light space: x and y across the light, z along it (away from it)
uniform highp mat4 sun_shadow_view;
// x: how strong the shadows are (0: none), y: 1 / the atlas's side in texels, z: where they
// start to fade out and w: where they are gone (m from the camera)
uniform highp vec4 sun_shadow;
// per cascade: xy: the middle of its square in light space, z: 1 / half its side, w: a texel's
// side (m)
uniform highp vec4 sun_cascades[4];
// per cascade: x: the depth at its near end, y: 1 / its depth range (m)
uniform highp vec4 sun_cascade_depths[4];

// the key light's shadows beyond the cascades, and per map of them three rows that take a point
// relative to the camera to where it lies in the map: across it (-1..1, twice) and along the light
// (0..1); see `render/shadows/far.rs`
uniform sampler2D far_shadow_map;
uniform highp vec4 far_shadows[12];

const int CASCADE_COUNT = 4;
const int FAR_MAP_COUNT = 4;
// the texels of the far maps' atlas along a side (`FAR_ATLAS_SIZE` in render/shadows/mod.rs); the
// maps lie in a grid this many squares across
const float FAR_ATLAS_SIZE = 4096.0;
const float FAR_MAPS_ACROSS = 2.0;
// the cascades lie in a grid this many squares across
const float CASCADES_ACROSS = 2.0;
// A point is looked up in the first cascade it lies this many texels inside of (the filter
// reaches two texels round it).
const float CASCADE_MARGIN = 3.0;
// Against shadow acne: a point is looked up this many texels out along its face's normal, and
// this many texels nearer the light, more on faces the light grazes (by up to this many times).
const float NORMAL_OFFSET_TEXELS = 1.5;
const float DEPTH_BIAS_TEXELS = 1.0;
const float MAX_SLOPE_BIAS = 4.0;
// A full overcast scatters the key light: its shadows lose this share of their strength.
const float OVERCAST_SHADOW_LOSS = 0.75;

// How much light gets past the depth map `map` to a point at `depth` (0..1), at
// `texel_position` (in texels of the map, whose texels are `texel_size` of it wide): a 3 x 3
// box of bilinear comparisons, which is a tent four texels wide.
float filtered_light(sampler2D map, vec2 texel_position, float depth, float texel_size) {
    vec2 base = floor(texel_position - 0.5);
    vec2 offset = texel_position - 0.5 - base;
    float lit = 0.0;
    for (int row = 0; row < 4; row++) {
        // the weights of the four rows and columns: 1 - offset, 1, 1, offset (they add up to 3)
        float row_weight = row == 0 ? 1.0 - offset.y : (row == 3 ? offset.y : 1.0);
        for (int column = 0; column < 4; column++) {
            float column_weight = column == 0 ? 1.0 - offset.x : (column == 3 ? offset.x : 1.0);
            vec2 texel = base + vec2(float(column) - 0.5, float(row) - 0.5);
            lit += row_weight * column_weight * step(depth, texture2D(map, texel * texel_size).r);
        }
    }
    return lit / 9.0;
}

// The share of the key light (0..1) that the far maps let through to a point `position` (relative
// to the camera) on a face with the normal `normal`, the light falling on it at an angle with the
// tangent `slope`. The ground is not in these maps, so a point `on_ground` needs no more than a
// little moving towards the light to keep clear of them: a house standing on it, no taller than a
// texel is wide, still casts its shadow there.
float far_light_reaching(vec3 position, vec3 normal, float slope, bool on_ground) {
    float texels_across = FAR_ATLAS_SIZE / FAR_MAPS_ACROSS;
    for (int index = 0; index < FAR_MAP_COUNT; index++) {
        vec4 first = far_shadows[index * 3];
        vec4 second = far_shadows[index * 3 + 1];
        vec4 along = far_shadows[index * 3 + 2];
        // (the rows' lengths are the map's scales; a map that is not there has none)
        float texel = 2.0 / (max(length(first.xyz), 1e-9) * texels_across);
        vec4 moved = vec4(on_ground ? position : position + normal * texel * NORMAL_OFFSET_TEXELS, 1.0);
        vec2 across = vec2(dot(first, moved), dot(second, moved));
        float bias = texel * DEPTH_BIAS_TEXELS * (on_ground ? 1.0 : 1.0 + slope);
        float depth = dot(along, moved) - bias * length(along.xyz);
        // (a point beyond the map's depths goes to a larger one, as with the cascades)
        if (max(abs(across.x), abs(across.y)) < 1.0 - CASCADE_MARGIN * 2.0 / texels_across && depth < 1.0) {
            vec2 tile = vec2(mod(float(index), FAR_MAPS_ACROSS), floor(float(index) / FAR_MAPS_ACROSS));
            vec2 in_atlas = (tile + across * 0.5 + 0.5) / FAR_MAPS_ACROSS;
            return filtered_light(far_shadow_map, in_atlas * FAR_ATLAS_SIZE, depth, 1.0 / FAR_ATLAS_SIZE);
        }
    }
    return 1.0;
}

// The share of the key light (0..1) reaching a point `position` (relative to the camera, at
// `distance` from it) on a face with the normal `normal`, turned `facing` (the cosine of the
// angle) to the light; `on_ground`: it is a point of the ground, or of what is draped over it.
float key_light_reaching(vec3 position, vec3 normal, float facing, float distance, bool on_ground) {
    if (sun_shadow.x <= 0.0 || distance >= sun_shadow.w) return 1.0;
    vec3 light_position = (sun_shadow_view * vec4(position, 1.0)).xyz;
    vec3 light_normal = (sun_shadow_view * vec4(normal, 0.0)).xyz;
    float texels_across = 1.0 / (sun_shadow.y * CASCADES_ACROSS);
    // the tangent of the angle the light falls at
    float slope = min(sqrt(max(1.0 - facing * facing, 0.0)) / max(facing, 1e-3), MAX_SLOPE_BIAS);
    float lit = 1.0;
    bool found = false;
    for (int index = 0; index < CASCADE_COUNT; index++) {
        vec4 square = sun_cascades[index];
        vec3 moved = light_position + light_normal * square.w * NORMAL_OFFSET_TEXELS;
        // -1..1 across the square
        vec2 across = (moved.xy - square.xy) * square.z;
        vec4 depths = sun_cascade_depths[index];
        float depth = (moved.z - square.w * DEPTH_BIAS_TEXELS * (1.0 + slope) - depths.x) * depths.y;
        // A cascade's square reaches along the light without end, its depths only through its
        // sphere: a point beyond that (the ground far below a camera up high) would read as
        // shadowed by everything, so a larger cascade takes it.
        if (max(abs(across.x), abs(across.y)) < 1.0 - CASCADE_MARGIN * 2.0 / texels_across && depth < 1.0) {
            vec2 tile = vec2(mod(float(index), CASCADES_ACROSS), floor(float(index) / CASCADES_ACROSS));
            vec2 in_atlas = (tile + across * 0.5 + 0.5) / CASCADES_ACROSS;
            lit = filtered_light(sun_shadow_map, in_atlas / sun_shadow.y, depth, sun_shadow.y);
            found = true;
            break;
        }
    }
    if (!found) lit = far_light_reaching(position, normal, slope, on_ground);
    float strength = sun_shadow.x * (1.0 - OVERCAST_SHADOW_LOSS * weather.x);
    return mix(1.0, mix(lit, 1.0, smoothstep(sun_shadow.z, sun_shadow.w, distance)), strength);
}
