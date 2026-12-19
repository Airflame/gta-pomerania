// Lights besides the sun and the moon (see `render/lights`): those in sight, each a cone of
// coloured light with its own shadow map in the light atlas. Only where more are in sight than
// fit do the pools of light drawn on the ground stand in for the furthest.

uniform sampler2D light_shadow_map;
// per tile of the screen, the lights that may light it, nearest first (see `render/light_tiles`):
// first a texel per tile with where its list starts (four bytes, the high one first; it ends where
// the next tile's starts), then the lists one after the other, two bytes per light, two lights to
// a texel
uniform sampler2D light_tiles;
// x: the pixels across a tile, y: the tiles across the screen, z: the first row of `light_tiles`
// that holds lists, w: 1 / its rows
uniform highp vec4 light_tiling;
// x: how many lights, y: 1 / the light atlas's side in texels, z, w: the pools fade in between
// these distances from the camera (m)
uniform highp vec4 lights;
// per light, four texels in a row, `LIGHTS_PER_ROW` lights to a row (see `render/light_data`):
// its position relative to the
// camera and range (m); its colour times its brightness, and the side of its square of the light
// atlas (a share of the atlas's side); the middle of its cone and the cosine of half the cone's
// angle; the square of how steeply it falls off with the distance (as
// 1 / (1 + falloff^2 * (distance / range)^2), cut off smoothly at its range), the tangent of half
// the angle its shadow map sees and the corner of its square of the light atlas. The rows after
// the lights hold a texel per bin of the distance from the camera: the first and the last of the
// lights that reach into it
uniform highp sampler2D light_data;

// The lights in `light_data`, and to a row of it (`MAX_LIGHTS` in render/lights.rs,
// `LIGHTS_PER_ROW` in render/light_data.rs).
const float MAX_LIGHTS = 16384.0;
const float LIGHTS_PER_ROW = 64.0;
// The bins: how many, and how long each is, m (`BINS` and `BIN_LENGTH` in render/light_data.rs).
const float BINS = 3072.0;
const float BIN_LENGTH = 2.0;
// The rows of `light_data` with lights, and all of them; the texels to a row.
const float LIGHT_ROWS = MAX_LIGHTS / LIGHTS_PER_ROW;
const float LIGHT_DATA_WIDTH = LIGHTS_PER_ROW * 4.0;
const float LIGHT_DATA_ROWS = LIGHT_ROWS + BINS / LIGHT_DATA_WIDTH;
// The texels to a row of `light_tiles` (`TEXTURE_WIDTH` in render/light_tiles.rs).
const float LIST_TEXTURE_WIDTH = 1024.0;
// A list is searched by halving it at most this many times (it holds at most `MAX_LIGHTS`).
const int MAX_HALVINGS = 15;
// A light casts shadows up to this many times its range from the camera (`SHADOW_RANGES` in
// render/lights.rs); they fade out over the last part of that, from this share of it on.
const float LIGHT_SHADOW_RANGES = 40.0;
const float LIGHT_SHADOW_FADE_FROM = 0.75;
// A light's shadow map starts this far from it, m (`NEAR_PLANE` in shadows/spot.rs).
const float LIGHT_NEAR_PLANE = 0.08;
// A light shining this close to straight up or down takes the x axis for its shadow map's up
// (`VERTICAL_LIGHT` in shadows/spot.rs).
const float VERTICAL_LIGHT = 0.99;
// A light fades out towards the edge of its cone over this share of it (of the cosine's range
// from the edge to the middle).
const float CONE_SOFTNESS = 0.3;
// Against shadow acne: a point is looked up this many texels out along its face's normal and
// towards the light (a texel of the map at the point's distance, see `texels_per_radian`).
const float LIGHT_NORMAL_OFFSET_TEXELS = 2.0;
const float LIGHT_DEPTH_BIAS_TEXELS = 1.5;
// The light wraps this far round the faces it lights (as a share of the cosine): ground it
// grazes still catches some of it, as it would off the kerbs and the cars round it.
const float LIGHT_WRAP = 0.3;
// The glint of the lights on glossy ground: how sharp it is (the power of the cosine), and how
// strong on dry and on wet streets.
const float GLINT_SHARPNESS = 24.0;
const float GLINT_DRY = 0.25;
const float GLINT_WET = 1.1;
// Light past this (the brightest channel, times the surface's own colour) is squeezed, so a wall
// right by a lamp glows rather than burns out.
const float LIGHT_KNEE = 1.4;
// Daylight drowns the lamps: in full daylight they show with this share of their light.
const float LIGHT_IN_DAYLIGHT = 0.3;

// Field `field` (0..3) of light `index` (see `light_data`).
vec4 light_field(float index, float field) {
    float row = floor(index / LIGHTS_PER_ROW);
    float column = index - row * LIGHTS_PER_ROW;
    return texture2D(light_data, vec2((column * 4.0 + field + 0.5) / LIGHT_DATA_WIDTH, (row + 0.5) / LIGHT_DATA_ROWS));
}

// The first and the last of the lights that reach as far from the camera as `distance`.
vec2 lights_at_distance(float distance) {
    float bin = min(floor(distance / BIN_LENGTH), BINS - 1.0);
    float row = floor(bin / LIGHT_DATA_WIDTH);
    return texture2D(light_data, vec2((bin - row * LIGHT_DATA_WIDTH + 0.5) / LIGHT_DATA_WIDTH, (LIGHT_ROWS + row + 0.5) / LIGHT_DATA_ROWS)).xy;
}

// The bytes of texel `index` of `light_tiles`, counted from the start of row `first_row`.
vec4 list_bytes(float index, float first_row) {
    float row = floor(index / LIST_TEXTURE_WIDTH);
    vec2 texel = vec2(index - row * LIST_TEXTURE_WIDTH, first_row + row) + 0.5;
    return floor(texture2D(light_tiles, texel * vec2(1.0 / LIST_TEXTURE_WIDTH, light_tiling.w)) * 255.0 + 0.5);
}

// Where the list of tile `tile` starts.
float list_start(float tile) {
    return dot(list_bytes(tile, 0.0), vec4(16777216.0, 65536.0, 256.0, 1.0));
}

// The light at `place` in the lists.
float listed_light(float place) {
    float texel = floor(place * 0.5);
    vec4 bytes = list_bytes(texel, light_tiling.z);
    vec2 pair = bytes.xz * 256.0 + bytes.yw;
    return place - texel * 2.0 < 0.5 ? pair.x : pair.y;
}

// The share of a light (0..1) that its shadow map lets through to a point `position` (relative to
// the camera) on a face with the normal `normal`, `distance_to_light` from it towards `to_light`
// (a unit vector). `placed`, `cone` and `shape` are the light's fields 0, 2 and 3 (see
// `light_data`), and `square_side` the side of its square (a share of the atlas's).
float light_passing(vec3 position, vec3 normal, vec3 to_light, float distance_to_light, vec4 placed, vec4 cone, vec4 shape, float square_side) {
    // a texel of the map is this wide at the point
    float square_texels = square_side / lights.y;
    float texel = distance_to_light * 2.0 * shape.y / square_texels;
    vec3 moved = position + normal * texel * LIGHT_NORMAL_OFFSET_TEXELS + to_light * texel * LIGHT_DEPTH_BIAS_TEXELS;
    // into the light's view, as `light_clip` in shadows/spot.rs
    vec3 up = abs(cone.y) > VERTICAL_LIGHT ? vec3(1.0, 0.0, 0.0) : vec3(0.0, 1.0, 0.0);
    vec3 side = normalize(cross(cone.xyz, up));
    vec3 above = cross(side, cone.xyz);
    vec3 offset = moved - placed.xyz;
    float ahead = dot(offset, cone.xyz);
    if (ahead <= LIGHT_NEAR_PLANE) return 1.0;
    vec2 device = vec2(dot(offset, side), dot(offset, above)) / (ahead * shape.y);
    if (max(abs(device.x), abs(device.y)) >= 1.0) return 1.0;
    float far = placed.w;
    float depth = (far + LIGHT_NEAR_PLANE) / (far - LIGHT_NEAR_PLANE) - 2.0 * far * LIGHT_NEAR_PLANE / ((far - LIGHT_NEAR_PLANE) * ahead);
    // the filter stays inside the square
    vec2 across = clamp(device, -1.0 + 4.0 / square_texels, 1.0 - 4.0 / square_texels);
    vec2 in_atlas = shape.zw + (across * 0.5 + 0.5) * square_side;
    return filtered_light(light_shadow_map, in_atlas / lights.y, depth * 0.5 + 0.5, lights.y);
}

// Adds the light of light `index` reaching a point `position` (relative to the camera) on a face
// with the normal `normal`, seen along `view_direction`, to `total`; and its glint off it, if it
// is `glossy` (0..1), to `glint`.
void add_light(float index, vec3 position, vec3 normal, vec3 view_direction, float glossy, inout vec3 total, inout vec3 glint) {
    vec4 placed = light_field(index, 0.0);
    vec3 to_light = placed.xyz - position;
    float distance_to_light = length(to_light);
    if (distance_to_light >= placed.w) return;
    to_light /= max(distance_to_light, 1e-4);
    float facing = (dot(normal, to_light) + LIGHT_WRAP) / (1.0 + LIGHT_WRAP);
    if (facing <= 0.0) return;
    vec4 cone = light_field(index, 2.0);
    float spot = smoothstep(cone.w, mix(cone.w, 1.0, CONE_SOFTNESS), dot(-to_light, cone.xyz));
    if (spot <= 0.0) return;
    vec4 shape = light_field(index, 3.0);
    vec4 colored = light_field(index, 1.0);
    float share = distance_to_light / placed.w;
    float falloff = (1.0 - share * share) * (1.0 - share * share) / (1.0 + shape.x * share * share);
    // its shadow, fading out with the light's distance from the camera (a square with no side: the
    // light has no map)
    float shadow = 1.0 - smoothstep(LIGHT_SHADOW_FADE_FROM, 1.0, length(placed.xyz) / (placed.w * LIGHT_SHADOW_RANGES));
    float lit = 1.0;
    if (colored.w > 0.0 && shadow > 0.0) lit = mix(1.0, light_passing(position, normal, to_light, distance_to_light, placed, cone, shape, colored.w), shadow);
    vec3 arriving = colored.rgb * (falloff * spot * lit);
    total += arriving * facing;
    if (glossy > 0.0) {
        vec3 halfway = normalize(to_light - view_direction);
        glint += arriving * pow(max(dot(normal, halfway), 0.0), GLINT_SHARPNESS) * glossy;
    }
}

// The light of the lights reaching a point `position` (relative to the camera) on a face with the
// normal `normal`, seen along `view_direction`; and (out) their glint off it, if it is
// `glossy` (0..1), under `daylight` (0..1: indoors 0). The point's pixel goes through the lights
// its tile of the screen lists (see `render/light_tiles`), from the first to the last of those
// that reach as far from the camera as it lies.
vec3 lights_reaching(vec3 position, vec3 normal, vec3 view_direction, float glossy, float daylight, out vec3 glint) {
    vec3 total = vec3(0.0);
    glint = vec3(0.0);
    if (lights.x <= 0.0) return total;
    vec2 reaching = lights_at_distance(length(position));
    vec2 tile = floor(gl_FragCoord.xy / light_tiling.x);
    float tile_index = tile.y * light_tiling.y + tile.x;
    float place = list_start(tile_index);
    float end = list_start(tile_index + 1.0);
    // the lists are in the lights' order: the first one from `reaching.x` on
    float after = end;
    for (int halving = 0; halving < MAX_HALVINGS; halving++) {
        if (place >= after) break;
        float middle = floor((place + after) * 0.5);
        if (listed_light(middle) < reaching.x) {
            place = middle + 1.0;
        } else {
            after = middle;
        }
    }
    for (int count = 0; count < int(MAX_LIGHTS); count++) {
        if (place >= end) break;
        float index = listed_light(place);
        if (index > reaching.y) break;
        add_light(index, position, normal, view_direction, glossy, total, glint);
        place += 1.0;
    }
    float brightest = max(total.r, max(total.g, total.b));
    float drowned = mix(1.0, LIGHT_IN_DAYLIGHT, daylight);
    glint *= drowned;
    return total * drowned / (1.0 + brightest / LIGHT_KNEE);
}
