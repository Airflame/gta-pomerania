// The time-of-day uniforms (`Environment` in uniforms.rs, in the same order) and the sky colour
// for a view direction, shared by the sky pass and the fog of the scene.

uniform highp vec4 sky_horizon;
uniform highp vec4 sky_low;
uniform highp vec4 sky_middle;
uniform highp vec4 sky_zenith;
// rgb: horizon glow around the sun, w: strength of the sun's halo
uniform highp vec4 sun_glow;
// rgb: grade tint of dark surfaces, w: saturation
uniform highp vec4 grade_shadows;
// rgb: grade tint of bright surfaces
uniform highp vec4 grade_highlights;
// x: city lights (lamps, windows), y: stars, z: daylight, w: moon visibility
uniform highp vec4 light_levels;
// xyz: moon direction, w: night
uniform highp vec4 moon;
// xyz: key light for face shading (sun by day, moon by night), w: its strength
uniform highp vec4 key_light;
// x: cloud cover, y: how wet the ground is, z: snow lying, w: fog
uniform highp vec4 weather;
// x: rain (ripples on water), y: lightning flash, z: lake ice
uniform highp vec4 storm;
// tree crowns: x: autumn colours, y: leaves fallen, z: blossom, w: fresh spring green
uniform highp vec4 foliage;
// grass: the hue (luminance about 1) it turns towards, and how far (w)
uniform highp vec4 grass;
// farmland: the colour it turns to, and how far (w)
uniform highp vec4 farmland;
// fields of rapeseed and of maize: the colour they turn to, and how far (w)
uniform highp vec4 rapeseed;
uniform highp vec4 maize;
// x: wildflowers in the meadows, y: heather in bloom
uniform highp vec4 wildflowers;
// x: how strongly the key light casts shadows
uniform highp vec4 shadows;

// Keeps a horizontal direction defined when looking straight up or down.
const vec2 HEADING_EPSILON = vec2(1e-5);

vec3 sky_color(vec3 direction, vec3 sun_direction) {
    float elevation = direction.y;
    vec3 color = mix(sky_horizon.rgb, sky_low.rgb, smoothstep(0.0, 0.07, elevation));
    color = mix(color, sky_middle.rgb, smoothstep(0.05, 0.22, elevation));
    color = mix(color, sky_zenith.rgb, smoothstep(0.18, 0.75, elevation));
    // warm glow around the sun, hugging the horizon
    vec2 view_heading = normalize(direction.xz + HEADING_EPSILON);
    vec2 sun_heading = normalize(sun_direction.xz + HEADING_EPSILON);
    float towards_sun = max(dot(view_heading, sun_heading), 0.0);
    float sun_closeness = max(dot(direction, sun_direction), 0.0);
    color += sun_glow.rgb * pow(towards_sun, 6.0) * (1.0 - smoothstep(0.0, 0.35, elevation));
    color += mix(vec3(1.0, 0.55, 0.30), vec3(1.0, 0.92, 0.80), light_levels.z) * pow(sun_closeness, 40.0) * sun_glow.w;
    return color;
}

// From up high the ground melts into the haze at the fog distance, below eye level: the sky's
// horizon is lowered by this much (sine of the angle) to meet it. Negligible at street level.
float horizon_dip(float height_above_ground, float fog_end) {
    return min(max(height_above_ground, 0.0) / max(fog_end, 1.0), 0.9);
}

// Sky colour in `direction` with the lowered horizon; below it, the haze. Also the colour of
// fully fogged geometry, so the far scene melts into the sky behind it.
vec3 haze_color(vec3 direction, float dip, vec3 sun_direction) {
    return sky_color(vec3(direction.x, max(direction.y + dip, 0.02), direction.z), sun_direction);
}
