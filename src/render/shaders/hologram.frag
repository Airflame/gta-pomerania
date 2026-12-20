#version 100
// The map of the Żabka stores as a hologram: the map of the region, as drawn on the screen and
// copied from it (so upside down), in shades of green, under a grid of hexagons fixed to the
// ground, with scan lines, a radar sweep turning round the store the player is in, and rings
// running out from it. Distances are in (logical) pixels.
precision highp float;
varying lowp vec4 color;
varying lowp vec2 uv;
uniform sampler2D Texture;
// the size of the screen
uniform vec2 screen;
// where the store the player is in is on it, from the top left corner
uniform vec2 radar;
// a corner of the grid of hexagons on the screen, and the width of its cells
uniform vec3 grid;
// s, going round after a while
uniform float time;
// how brightly the minor streets show, 0..1 (they would fill the whole region)
uniform float detail;

const float TAU = 6.2831853;
// the rows of the grid are this many of its cells' widths apart, twice
const vec2 HEXAGON = vec2(1.0, 1.7320508);
// how far the glow of the main roads reaches, and in how many directions it is looked for
const float GLOW_REACH = 3.5;
const int GLOW_SAMPLES = 8;
// the radar turns at this rate (rad/s), its trail fading over this angle (rad); rings run out
// this far apart, at this speed (per second)
const float SWEEP_RATE = 0.9;
const float SWEEP_TRAIL = 0.9;
const float RING_SPACING = 260.0;
const float RING_SPEED = 70.0;

// the map's colours: how much each is that of water, of minor streets and of main roads
float water_in(vec3 map) {
    return smoothstep(0.25, 0.36, map.b - map.r) * (1.0 - smoothstep(0.35, 0.6, map.g));
}

float streets_in(vec3 map) {
    return smoothstep(0.3, 0.8, map.g);
}

float roads_in(vec3 map) {
    return smoothstep(0.3, 0.65, map.r - map.g);
}

// Distance from the middle of a hexagon of width 1 in steps of its edges: 0.5 on its edge.
float hexagon(vec2 offset) {
    offset = abs(offset);
    return max(dot(offset, HEXAGON * 0.5), offset.x);
}

float random(vec2 cell) {
    return fract(sin(dot(cell, vec2(12.9898, 78.233))) * 43758.547);
}

void main() {
    vec2 pixel = uv * screen;
    vec2 copied = vec2(uv.x, 1.0 - uv.y);
    vec3 map = texture2D(Texture, copied).rgb;
    float glow = 0.0;
    for (int index = 0; index < GLOW_SAMPLES; index++) {
        float angle = float(index) / float(GLOW_SAMPLES) * TAU;
        glow += roads_in(texture2D(Texture, copied + vec2(cos(angle), sin(angle)) * GLOW_REACH / screen).rgb);
    }
    glow /= float(GLOW_SAMPLES);

    float water = water_in(map);
    float brightness = dot(map, vec3(0.299, 0.587, 0.114));
    vec3 light = vec3(0.004, 0.030, 0.026);
    light += (1.0 - water) * brightness * vec3(0.04, 0.30, 0.18);
    light += water * vec3(0.0, 0.075, 0.105);
    light += streets_in(map) * mix(0.18, 0.75, detail) * vec3(0.04, 0.42, 0.30);
    light += roads_in(map) * vec3(0.14, 0.62, 0.30);
    light += glow * vec3(0.02, 0.22, 0.10);

    // the grid: the nearer of the middles of two interleaved rectangular grids
    vec2 place = (pixel - grid.xy) / grid.z;
    vec2 here = mod(place, HEXAGON) - HEXAGON * 0.5;
    vec2 between = mod(place - HEXAGON * 0.5, HEXAGON) - HEXAGON * 0.5;
    vec2 offset = dot(here, here) < dot(between, between) ? here : between;
    float edge = 0.5 - hexagon(offset);
    float line = 1.0 - smoothstep(0.0, 1.4 / grid.z, edge);
    light += line * vec3(0.01, 0.085, 0.065);
    // now and then a cell lights up
    vec2 cell = floor((place - offset) / (HEXAGON * 0.5) + 0.5);
    float seed = random(cell);
    float twinkle = smoothstep(0.985, 1.0, sin(time * 0.6 + seed * TAU * 7.0)) * step(0.8, seed);
    light += twinkle * vec3(0.01, 0.07, 0.045);

    // the radar
    vec2 from_store = pixel - radar;
    float distance = length(from_store);
    float behind = mod(time * SWEEP_RATE - atan(from_store.y, from_store.x), TAU);
    float fading = exp(-distance / (0.55 * screen.y));
    light += exp(-behind / SWEEP_TRAIL) * fading * vec3(0.02, 0.16, 0.08);
    float ring = mod(distance - time * RING_SPEED, RING_SPACING);
    light += (1.0 - smoothstep(0.0, 2.0, min(ring, RING_SPACING - ring))) * fading * vec3(0.04, 0.26, 0.14);

    // scan lines, a band of light running down, and darker corners
    light *= 0.93 + 0.07 * sin(pixel.y * TAU / 3.0);
    float band = fract(pixel.y / screen.y - time * 0.07);
    light *= 1.0 + 0.16 * smoothstep(0.93, 1.0, band);
    vec2 corner = uv * 2.0 - 1.0;
    light *= 1.0 - 0.38 * dot(corner, corner) * 0.5;
    gl_FragColor = vec4(light, 1.0) * color;
}
