// Man-made ground: asphalt with cracks and patches, hexagonal slabs, setts, concrete plates,
// gravel, trodden earth, kerbs, the worn grass between houses, manhole covers and road paint
// (`GroundCover` in patterns.rs, from COVER_ASPHALT on).
//
// Roads of one class lie at one height and overlap where they meet, so on them a pattern may
// depend on the position alone (not on the road's direction): two different patterns in one plane
// would flicker.

const float COVER_ASPHALT = 10.0;
const float COVER_SLABS = 11.0;
const float COVER_SETTS = 12.0;
const float COVER_CONCRETE_PLATES = 13.0;
const float COVER_GRAVEL = 14.0;
const float COVER_EARTH = 15.0;
const float COVER_KERB = 16.0;
const float COVER_YARD = 17.0;
const float COVER_MANHOLE = 18.0;

// Asphalt: stones of the aggregate in cells this big (m) and how much they stand out; how much
// the wear lightens it; patches of newer, darker asphalt where the noise is over this, with a
// sealed edge; cracks this wide (m) along the middle of noise with features this big (m).
const float AGGREGATE_CELL = 0.05;
const float AGGREGATE_CONTRAST = 0.10;
const float ASPHALT_WEAR = 0.07;
const float ASPHALT_PATCH_LEVEL = 0.70;
const float ASPHALT_PATCH_DARKENING = 0.28;
const float CRACK_WIDTH = 0.018;
const float CRACK_SIZE = 3.1;
const float CRACK_DARKENING = 0.45;

// Joints between slabs: this wide (m), darkened by this much, some with moss.
const float JOINT_WIDTH = 0.012;
const float JOINT_DARKENING = 0.30;
const vec3 JOINT_MOSS = vec3(0.30, 0.36, 0.20);
// Hexagonal slabs (trylinka), this far across (m).
const float HEXAGON_SIZE = 0.38;
// Setts, this big (m), and how much they differ in tone.
const float SETT_SIZE = 0.16;
const float SETT_TONE = 0.30;
// Concrete road plates, this big (m), and the gap between them (m).
const vec2 PLATE_SIZE = vec2(3.0, 1.5);
const float PLATE_GAP = 0.03;

// The worn grass between houses: how the green of the lawn and the bare earth are tinted (of the
// layer's own luminance).
const vec3 YARD_GRASS = vec3(0.90, 1.12, 0.62);
const vec3 YARD_EARTH = vec3(1.14, 1.0, 0.80);

// Manhole covers: their studs are this far apart (m).
const float STUD_SPACING = 0.09;

// The hexagon of a honeycomb (each one unit across) that `point` is in: xy from its centre to the
// point, zw its number.
vec4 hexagon(vec2 point) {
    const vec2 SPACING = vec2(1.0, 1.7320508);
    vec4 numbers = floor(vec4(point / SPACING, point / SPACING - 0.5)) + 0.5;
    vec4 offsets = vec4(point - numbers.xy * SPACING, point - (numbers.zw + 0.5) * SPACING);
    return dot(offsets.xy, offsets.xy) < dot(offsets.zw, offsets.zw) ? vec4(offsets.xy, numbers.xy) : vec4(offsets.zw, numbers.zw + 0.5);
}

// How much of a line `width` wide (m) a pixel `footprint` wide shows, `offset` m from its middle.
float line_cover(float offset, float width, float footprint) {
    float edge = max(footprint, 0.002);
    return (1.0 - smoothstep(0.5 * width, 0.5 * width + edge, abs(offset))) * min(width / edge + 0.3, 1.0);
}

// A joint over `color`: `cover` of it shows, mossy in places.
vec3 with_joint(vec3 color, float cover, vec2 position, float footprint) {
    float moss = smoothstep(0.5, 0.75, noise_at(position, 1.7, footprint, 41.0));
    return mix(color, mix(color * (1.0 - JOINT_DARKENING), JOINT_MOSS * dot(color, LUMA) * 1.6, moss * 0.6), cover);
}

vec3 asphalt_color(vec3 color, vec2 position, float footprint) {
    float wear = noise_at(TURN_A * position, 6.0, footprint, 3.0) * 0.6 + noise_at(TURN_B * position, 1.4, footprint, 8.0) * 0.4;
    color += (wear - 0.5) * 2.0 * ASPHALT_WEAR;
    float patches = noise_at(TURN_B * position, 5.2, footprint, 19.0);
    float patched = smoothstep(ASPHALT_PATCH_LEVEL, ASPHALT_PATCH_LEVEL + 0.012, patches);
    float sealed = 1.0 - smoothstep(0.0, 0.014, abs(patches - ASPHALT_PATCH_LEVEL));
    color *= 1.0 - ASPHALT_PATCH_DARKENING * max(patched * 0.7, sealed);
    if (footprint < AGGREGATE_CELL * 0.9) {
        // the stones of the aggregate, some light, some dark
        vec2 fine = fine_position(position);
        float grain = noise_at(TURN_A * fine, AGGREGATE_CELL * 0.6, footprint, 0.0);
        float pick;
        float stones = speckles(fine, AGGREGATE_CELL, 0.3, 0.45, footprint, 2.0, pick);
        color += AGGREGATE_CONTRAST * ((grain - 0.5) * 0.7 + stones * (pick - 0.35) * 0.8) * (1.0 - 0.5 * patched) * detail(footprint, AGGREGATE_CELL);
    }
    // cracks, where the asphalt is old
    float old = smoothstep(0.52, 0.72, noise_at(position, 17.0, footprint, 27.0)) * (1.0 - patched);
    if (old > 0.0 && footprint < 0.12) {
        float bend = noise_at(position, 0.5, footprint, 6.0) * 0.12;
        float crack = abs(noise_at(TURN_A * position, CRACK_SIZE, footprint, 33.0) + bend - 0.56);
        // (the noise changes by about 1.5 over its size)
        color *= 1.0 - CRACK_DARKENING * old * line_cover(crack * CRACK_SIZE / 1.5, CRACK_WIDTH, footprint);
    }
    return max(color, 0.0);
}

vec3 slabs_color(vec3 color, vec2 position, float footprint) {
    float shown = detail(footprint, HEXAGON_SIZE * 0.7);
    color *= 0.92 + 0.16 * noise_at(TURN_A * position, 2.6, footprint, 5.0);
    if (shown <= 0.0) return color * 0.97;
    vec4 slab = hexagon(position / HEXAGON_SIZE);
    vec2 offset = abs(slab.xy);
    float to_edge = (0.5 - max(dot(offset, vec2(0.5, 0.8660254)), offset.x)) * HEXAGON_SIZE;
    float tone = hash(slab.zw);
    vec3 slab_color = color * (0.90 + 0.18 * tone) * mix(vec3(1.03, 1.0, 0.97), vec3(0.97, 1.0, 1.03), fract(tone * 7.0));
    slab_color *= 0.92 + 0.16 * noise_at(fine_position(position), 0.03, footprint, 0.0);
    // worn round at the edges
    slab_color *= 1.0 - 0.07 * (1.0 - smoothstep(0.0, 0.035, to_edge));
    // (a joint is shared by two slabs: half of it in each)
    slab_color = with_joint(slab_color, line_cover(to_edge, JOINT_WIDTH, footprint), position, footprint);
    return mix(color * 0.97, slab_color, shown);
}

// Small granite setts in courses along `direction`.
vec3 setts_color(vec3 color, float direction, vec2 position, float footprint) {
    float shown = detail(footprint, SETT_SIZE * 0.8);
    color *= 0.92 + 0.16 * noise_at(TURN_A * position, 3.1, footprint, 5.0);
    if (shown <= 0.0) return color * 0.92;
    vec2 axis = vec2(cos(direction), sin(direction));
    vec2 local = vec2(dot(position, axis), dot(position, vec2(-axis.y, axis.x))) / SETT_SIZE;
    // the courses wander a little, and each starts at a place of its own
    local.y += 0.35 * value_noise(position / 1.1);
    float course = floor(local.y);
    local.x += hash(vec2(course, 5.0));
    vec2 number = vec2(floor(local.x), course);
    vec2 from_middle = abs(fract(local) - 0.5);
    float to_edge = (0.5 - max(from_middle.x, from_middle.y)) * SETT_SIZE;
    float tone = hash(number);
    vec3 sett = color * (1.0 - 0.5 * SETT_TONE + SETT_TONE * tone) * mix(vec3(1.05, 0.99, 0.95), vec3(0.95, 1.0, 1.05), fract(tone * 9.0));
    // each stone is domed
    sett *= 1.06 - 0.8 * dot(from_middle, from_middle);
    sett = with_joint(sett, line_cover(to_edge, JOINT_WIDTH * 1.6, footprint), position, footprint);
    return mix(color * 0.92, sett, shown);
}

vec3 concrete_plates_color(vec3 color, vec2 position, float footprint) {
    vec2 scaled = position / PLATE_SIZE;
    scaled.x += 0.5 * mod(floor(scaled.y), 2.0);
    vec2 number = floor(scaled);
    vec2 to_edges = (0.5 - abs(fract(scaled) - 0.5)) * PLATE_SIZE;
    float shown = detail(footprint, PLATE_SIZE.y * 0.5);
    color *= 0.88 + 0.24 * (noise_at(TURN_A * position, 1.1, footprint, 5.0) * 0.6 + noise_at(TURN_B * position, 0.3, footprint, 15.0) * 0.4);
    color *= 0.93 + 0.14 * noise_at(fine_position(position), 0.035, footprint, 0.0);
    vec3 plate = color * (0.92 + 0.16 * hash(number));
    // chipped edges, and the gap
    float chips = noise_at(position, 0.16, footprint, 9.0) * 0.04;
    plate = with_joint(plate, line_cover(max(min(to_edges.x, to_edges.y) - chips, 0.0), PLATE_GAP, footprint), position, footprint);
    return mix(color, plate, shown);
}

// Gravel in stones of many tones, with potholes of darker, damp ground.
vec3 gravel_color(vec3 color, vec2 position, float footprint) {
    float hollows = noise_at(TURN_A * position, 2.8, footprint, 13.0) * 0.65 + noise_at(TURN_B * position, 0.8, footprint, 3.0) * 0.35;
    color *= 1.06 - 0.26 * smoothstep(0.5, 0.75, hollows);
    vec2 fine = fine_position(position);
    float pick;
    float stones = speckles(fine, 0.07, 0.34, 0.75, footprint, 4.0, pick);
    color *= mix(1.0, 0.72 + 0.62 * pick, stones);
    float pebbles = speckles(TURN_A * fine, 0.19, 0.24, 0.3, footprint, 9.0, pick);
    color = mix(color, color * (0.8 + 0.6 * pick), pebbles);
    return color * (0.9 + 0.2 * noise_at(TURN_B * fine, 0.035, footprint, 7.0));
}

// Trodden earth: clods, a few pebbles, and grass coming through in places.
vec3 earth_color(vec3 color, vec2 position, float footprint) {
    float clods = noise_at(TURN_A * position, 0.5, footprint, 3.0) * 0.5 + noise_at(TURN_B * position, 0.14, footprint, 6.0) * 0.5;
    color *= 0.78 + 0.44 * clods;
    float pick;
    float pebbles = speckles(fine_position(position), 0.22, 0.17, 0.35, footprint, 5.0, pick);
    color = mix(color, color * (0.9 + 0.7 * pick), pebbles);
    float grassy = smoothstep(0.58, 0.74, noise_at(position, 1.9, footprint, 23.0) * 0.7 + noise_at(TURN_A * position, 0.4, footprint, 2.0) * 0.3);
    return mix(color, seasonal_grass(dot(color, LUMA) * vec3(0.78, 1.02, 0.50)), grassy * 0.8);
}

// The ground between houses: lawns worn down to the earth in places.
vec3 yard_color(vec3 color, vec2 position, float footprint) {
    float luminance = dot(color, LUMA);
    vec3 lawn = seasonal_grass(luminance * YARD_GRASS) * grass_texture(position, footprint, 0.55);
    lawn = with_flowers(lawn, position, wildflowers.x * LAWN_DAISIES * 1.5, footprint, 9.0);
    float worn = noise_at(TURN_A * position, 6.5, footprint, 29.0) * 0.55 + noise_at(TURN_B * position, 1.5, footprint, 7.0) * 0.3 + noise_at(position, 0.35, footprint, 4.0) * 0.15;
    vec3 earth = luminance * YARD_EARTH * (0.84 + 0.32 * noise_at(TURN_A * position, 0.2, footprint, 11.0));
    return mix(lawn, earth, smoothstep(0.56, 0.68, worn) * 0.85);
}

// Granite kerbstones: black and white grains.
vec3 kerb_color(vec3 color, vec2 position, float footprint) {
    vec2 fine = fine_position(position);
    color *= 0.90 + 0.20 * noise_at(TURN_A * position, 0.9, footprint, 3.0);
    return color * (0.84 + 0.32 * noise_at(TURN_B * fine, 0.022, footprint, 0.0));
}

// Cast iron with a grid of studs.
vec3 manhole_color(vec3 color, vec2 position, float footprint) {
    vec2 from_stud = abs(fract(position / STUD_SPACING) - 0.5);
    float stud = 1.0 - smoothstep(0.24, 0.32, max(from_stud.x, from_stud.y));
    color *= mix(1.0, 0.72 + 0.62 * stud, detail(footprint, STUD_SPACING));
    float rust = smoothstep(0.45, 0.8, noise_at(position, 0.3, footprint, 3.0));
    return mix(color, color * vec3(1.35, 0.95, 0.75), rust * 0.6);
}

// Paint on asphalt, worn through in places.
vec3 road_paint_color(vec3 color, vec2 position, float footprint) {
    float worn = noise_at(TURN_A * position, 0.7, footprint, 3.0) * 0.55 + noise_at(TURN_B * fine_position(position), 0.06, footprint, 5.0) * 0.45;
    return mix(color, color * 0.42, smoothstep(0.54, 0.68, worn) * 0.75);
}

// The colour of man-made ground with this `cover`.
vec3 paving_color(vec3 color, float cover, float direction, vec2 position, float footprint) {
    if (cover < COVER_ASPHALT + 0.5) return asphalt_color(color, position, footprint);
    if (cover < COVER_SLABS + 0.5) return slabs_color(color, position, footprint);
    if (cover < COVER_SETTS + 0.5) return setts_color(color, direction, position, footprint);
    if (cover < COVER_CONCRETE_PLATES + 0.5) return concrete_plates_color(color, position, footprint);
    if (cover < COVER_GRAVEL + 0.5) return gravel_color(color, position, footprint);
    if (cover < COVER_EARTH + 0.5) return earth_color(color, position, footprint);
    if (cover < COVER_KERB + 0.5) return kerb_color(color, position, footprint);
    if (cover < COVER_YARD + 0.5) return yard_color(color, position, footprint);
    if (cover < COVER_MANHOLE + 0.5) return manhole_color(color, position, footprint);
    return road_paint_color(color, position, footprint);
}
