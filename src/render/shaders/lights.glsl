// Lights besides the sun and the moon (see `render/lights`): those in sight, each a cone of
// coloured light with its own shadow map in the light atlas. Only where more are in sight than
// fit do the pools of light drawn on the ground stand in for the furthest.

uniform sampler2D light_shadow_map;
// per tile of the screen, the lights that may light it (see `render/light_tiles`): two bytes
// per light (the high one first), two lights to a texel, in a block of `TILE_BLOCK` texels
// square per tile
uniform sampler2D light_tiles;
// x: the pixels across a tile, y: the texels across a tile's block, zw: 1 / the size of
// `light_tiles` in texels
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
// the angle its shadow map sees and the corner of its square of the light atlas
uniform highp sampler2D light_data;

// The lights in `light_data`, and to a row of it (`MAX_LIGHTS` in render/lights.rs,
// `LIGHTS_PER_ROW` in render/light_data.rs).
const float MAX_LIGHTS = 7168.0;
const float LIGHTS_PER_ROW = 64.0;
// A tile's list takes a block this many texels square (`TILE_BLOCK` in render/light_tiles.rs),
// and ends at this number.
const int TILE_BLOCK = 8;
const float END_OF_LIST = 65535.0;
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
    return texture2D(light_data, vec2((column * 4.0 + field + 0.5) / (LIGHTS_PER_ROW * 4.0), (row + 0.5) / (MAX_LIGHTS / LIGHTS_PER_ROW)));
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
    // the shadow: a texel of the map is this wide at the point
    float square_side = colored.w;
    float square_texels = square_side / lights.y;
    float texel = distance_to_light * 2.0 * shape.y / square_texels;
    vec3 moved = position + normal * texel * LIGHT_NORMAL_OFFSET_TEXELS + to_light * texel * LIGHT_DEPTH_BIAS_TEXELS;
    // into the light's view, as `light_clip` in shadows/spot.rs
    vec3 up = abs(cone.y) > VERTICAL_LIGHT ? vec3(1.0, 0.0, 0.0) : vec3(0.0, 1.0, 0.0);
    vec3 side = normalize(cross(cone.xyz, up));
    vec3 above = cross(side, cone.xyz);
    vec3 offset = moved - placed.xyz;
    float ahead = dot(offset, cone.xyz);
    float lit = 1.0;
    if (ahead > LIGHT_NEAR_PLANE) {
        vec2 device = vec2(dot(offset, side), dot(offset, above)) / (ahead * shape.y);
        if (max(abs(device.x), abs(device.y)) < 1.0) {
            float far = placed.w;
            float depth = (far + LIGHT_NEAR_PLANE) / (far - LIGHT_NEAR_PLANE) - 2.0 * far * LIGHT_NEAR_PLANE / ((far - LIGHT_NEAR_PLANE) * ahead);
            // the filter stays inside the square
            vec2 across = clamp(device, -1.0 + 4.0 / square_texels, 1.0 - 4.0 / square_texels);
            vec2 in_atlas = shape.zw + (across * 0.5 + 0.5) * square_side;
            lit = filtered_light(light_shadow_map, in_atlas / lights.y, depth * 0.5 + 0.5, lights.y);
        }
    }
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
// its tile of the screen lists (see `render/light_tiles`).
vec3 lights_reaching(vec3 position, vec3 normal, vec3 view_direction, float glossy, float daylight, out vec3 glint) {
    vec3 total = vec3(0.0);
    glint = vec3(0.0);
    if (lights.x <= 0.0) return total;
    vec2 block = floor(gl_FragCoord.xy / light_tiling.x) * light_tiling.y;
    bool listed = true;
    for (int texel_row = 0; texel_row < TILE_BLOCK; texel_row++) {
        for (int texel_column = 0; texel_column < TILE_BLOCK; texel_column++) {
            vec4 bytes = floor(texture2D(light_tiles, (block + vec2(float(texel_column), float(texel_row)) + 0.5) * light_tiling.zw) * 255.0 + 0.5);
            vec2 pair = bytes.xz * 256.0 + bytes.yw;
            if (pair.x == END_OF_LIST) {
                listed = false;
                break;
            }
            add_light(pair.x, position, normal, view_direction, glossy, total, glint);
            if (pair.y == END_OF_LIST) {
                listed = false;
                break;
            }
            add_light(pair.y, position, normal, view_direction, glossy, total, glint);
        }
        if (!listed) break;
    }
    float brightest = max(total.r, max(total.g, total.b));
    float drowned = mix(1.0, LIGHT_IN_DAYLIGHT, daylight);
    glint *= drowned;
    return total * drowned / (1.0 + brightest / LIGHT_KNEE);
}
