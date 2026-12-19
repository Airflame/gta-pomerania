// The water: lakes, rivers and the sea, blended over their beds after the opaque scene
// (premultiplied alpha). Clear and turquoise over the shallows, deep blue far out, the sky
// mirrored more at grazing angles, the sun and the moon glittering on the waves (but in the
// shadows), the lamps near the camera glinting, foam where the sea's waves break and on the
// crests in a strong wind, raindrops ringing the surface, and ice on the lakes in a hard frost.
// `sky_common.glsl`, `surface_common.glsl`, `waves.glsl`, `shadows.glsl` and `lights.glsl` are put
// in front of it.

varying highp vec3 v_world;
varying highp vec2 v_plan;
varying highp float v_lift;
// rgb: fog colour, w: where the fog starts
uniform highp vec4 fog;
// xyz: camera position, w: where the fog ends
uniform highp vec4 camera;
// xyz: direction towards the sun, w: seconds (for animations)
uniform highp vec4 sun;
// x: ground height under the camera
uniform highp vec4 camera_ground;
// see `water.vert`
uniform highp vec4 water_kind;
uniform highp vec4 water_map_transform;
uniform sampler2D water_map;

// What the water looks like by day and by night: far out and over the shallows (shallow fully
// above this depth, deep fully below that one, m).
const vec3 SEA_DEEP = vec3(0.02, 0.20, 0.34);
const vec3 SEA_SHALLOW = vec3(0.10, 0.52, 0.52);
const vec3 SEA_DEEP_NIGHT = vec3(0.01, 0.03, 0.09);
const vec3 SEA_SHALLOW_NIGHT = vec3(0.02, 0.07, 0.11);
const vec3 LAKE_DEEP = vec3(0.04, 0.20, 0.25);
const vec3 LAKE_SHALLOW = vec3(0.13, 0.32, 0.28);
const vec3 LAKE_DEEP_NIGHT = vec3(0.02, 0.04, 0.10);
const vec3 LAKE_SHALLOW_NIGHT = vec3(0.03, 0.06, 0.09);
const float SHALLOW_BELOW = 0.5;
const float DEEP_BELOW = 6.0;
// The flat sea (drawn without the water map) looks this deep, m.
const float FLAT_SEA_DEPTH = 20.0;
// How fast the water hides the bed (per metre seen through it): the Baltic is clearer than the
// lakes. Lakes and rivers look at least this deep (rivers have no depth in the map); the view
// through the water counts as no flatter than this (the sine of its angle).
const float SEA_EXTINCTION = 0.3;
const float LAKE_EXTINCTION = 0.8;
const float LAKE_MIN_DEPTH = 0.8;
const float MIN_VIEW_SINE = 0.12;
// Light through the thin crests of the sea's waves, by day.
const vec3 CREST_GLOW = vec3(0.04, 0.16, 0.13);
// The lakes ripple with this share of the sea's waves.
const float LAKE_CHOP = 0.12;
// Wind ripples: this big (m), tilting the surface this much (plus this much per metre of the
// waves' amplitude), shown out to this far (m).
const float RIPPLE_SIZE = 1.6;
const float RIPPLE_TILT = 0.05;
const float RIPPLE_TILT_PER_AMPLITUDE = 0.06;
const float RIPPLE_REACH = 160.0;
// Raindrops tilt the surface by this share of their full ripple.
const float RAIN_TILT = 0.9;
// The sun's glint: its sharpness and strength, and a broader sheen; the moon's glint.
const float SUN_GLINT_SHARPNESS = 700.0;
const float SUN_GLINT = 9.0;
const float SUN_SHEEN_SHARPNESS = 40.0;
const float SUN_SHEEN = 0.25;
const float MOON_GLINT_SHARPNESS = 900.0;
const float MOON_GLINT = 2.5;
const vec3 LOW_SUN = vec3(1.0, 0.55, 0.32);
const vec3 HIGH_SUN = vec3(1.0, 0.95, 0.85);
const vec3 MOONLIGHT = vec3(0.75, 0.82, 1.0);
// Foam: its colour, lit this much at night; on the crests of the breaking waves (from this
// share of the crest's height to full at that), in the swash up to this depth (m), whitecaps from
// waves of this amplitude (m) to full at that, where the crests sharpen past these.
const vec3 FOAM = vec3(0.92, 0.96, 1.0);
const float FOAM_NIGHT_LIGHT = 0.16;
const float BREAKER_CREST_START = 0.15;
const float BREAKER_CREST_FULL = 0.7;
const float BREAKER_TRAIL = 0.35;
const float SWASH_FOAM_DEPTH = 0.7;
const float WHITECAP_AMPLITUDE_START = 0.45;
const float WHITECAP_AMPLITUDE_FULL = 1.3;
const float WHITECAP_SHARPNESS_START = 0.8;
const float WHITECAP_SHARPNESS_FULL = 0.5;
const float LAKE_SHORE_FOAM_DEPTH = 0.3;
const float LAKE_SHORE_FOAM = 0.45;
// In the key light's shadow the water's body is darker by up to this share.
const float WATER_SHADOW = 0.4;
// The lamps light the water's body this much (it scatters little), and glint off its surface
// this strongly.
const float WATER_LAMPLIGHT = 0.15;
const float WATER_GLINT = 1.5;

// Foam in drifting streaks and blobs, covering `coverage` (0..1) of the surface; it thins to its
// mean coverage where a pixel (`footprint` wide, m) covers many blobs.
float foam_pattern(vec2 plan, float time, float footprint, float coverage) {
    if (coverage <= 0.0) return 0.0;
    float blobs = value_noise_smooth(plan / 1.9 + vec2(0.13, -0.09) * time, footprint / 1.9) * 0.6
                + value_noise_smooth(plan / 0.6 - vec2(0.21, 0.05) * time, footprint / 0.6) * 0.4;
    float threshold = 1.0 - coverage;
    float far = smoothstep(0.5, 3.0, footprint);
    return mix(smoothstep(threshold - 0.08, threshold + 0.08, blobs), coverage, far);
}

// Small ripples raised by the wind: how far they tilt the surface (xz).
vec2 wind_ripples(vec2 plan, float time, float footprint) {
    vec2 tilt = vec2(0.0);
    float size = RIPPLE_SIZE;
    for (int octave = 0; octave < 2; octave++) {
        vec2 point = plan / size + vec2(0.31, 0.17) * time * (1.0 + float(octave));
        float shown = 1.0 - smoothstep(0.25, 0.7, footprint / size);
        // the slope of the noise, by finite differences over a third of a ripple
        float here = value_noise(point);
        vec2 slope = vec2(value_noise(point + vec2(0.33, 0.0)) - here, value_noise(point + vec2(0.0, 0.33)) - here) / 0.33;
        tilt += slope * shown / (1.0 + float(octave));
        size *= 0.43;
    }
    return tilt;
}

void main() {
    bool is_sea = water_kind.x > 0.5;
    bool has_waves = is_sea && water_kind.x < 1.5;
    vec4 map = texture2D(water_map, (v_plan - water_map_transform.xy) * water_map_transform.zw);
    // the sea's mesh spans the land too: only the sea and its shore are drawn
    if (has_waves && map.g < 0.5) discard;
    float depth = water_kind.x > 1.5 ? FLAT_SEA_DEPTH : map.r * water_kind.y;
    float time = sun.w;
    vec3 sun_direction = sun.xyz;
    vec3 to_fragment = v_world - camera.xyz;
    float view_distance = length(to_fragment);
    vec3 view_direction = to_fragment / max(view_distance, 1e-4);
    float fog_amount = clamp((view_distance - fog.w) / (camera.w - fog.w), 0.0, 1.0);
    vec3 fog_color = haze_color(view_direction, horizon_dip(camera.y - camera_ground.x, camera.w), sun_direction);
    float daylight = light_levels.z;
#ifdef HAS_DERIVATIVES
    float footprint = length(fwidth(v_plan));
#else
    float footprint = view_distance * 0.0025 / max(abs(view_direction.y), 0.05);
#endif

    // the slopes of the waves, the wind's ripples and the rain's
    float wave_scale = has_waves ? shoaling(depth) : LAKE_CHOP;
    vec3 wave = wave_normal(v_plan, footprint, wave_scale);
    vec3 normal = normalize(wave);
    float near = 1.0 - smoothstep(0.5 * RIPPLE_REACH, RIPPLE_REACH, view_distance);
    normal.xz += wind_ripples(v_plan, time, footprint) * (RIPPLE_TILT + RIPPLE_TILT_PER_AMPLITUDE * sea_state.y) * near;
    if (storm.x > 0.01 && view_distance < 45.0) {
        normal.xz += ripples(v_plan, time) * RAIN_TILT * storm.x * (1.0 - smoothstep(20.0, 45.0, view_distance));
    }
    normal = normalize(normal);

    // the sky mirrored, more of it at grazing angles
    vec3 reflected = reflect(view_direction, normal);
    reflected.y = max(reflected.y, 0.005);
    reflected = normalize(reflected);
    float facing = clamp(-dot(view_direction, normal), 0.0, 1.0);
    float fresnel = 0.02 + 0.98 * pow(1.0 - facing, 5.0);
    vec3 reflection = sky_color(reflected, sun_direction);
    // the sun's and the moon's glitter, dimmed by the clouds
    float clear_sky = 1.0 - 0.85 * weather.x;
    vec3 sun_light = mix(LOW_SUN, HIGH_SUN, smoothstep(0.05, 0.4, sun_direction.y)) * smoothstep(-0.02, 0.05, sun_direction.y);
    float sun_alignment = max(dot(reflected, sun_direction), 0.0);
    vec3 glitter = sun_light * (SUN_GLINT * pow(sun_alignment, SUN_GLINT_SHARPNESS) + SUN_SHEEN * pow(sun_alignment, SUN_SHEEN_SHARPNESS));
    glitter += MOONLIGHT * MOON_GLINT * pow(max(dot(reflected, moon.xyz), 0.0), MOON_GLINT_SHARPNESS) * light_levels.w;
    glitter *= clear_sky;
    // the key light's shadows (on the still surface)
    float key_lit = 1.0;
    vec3 lamp_glint = vec3(0.0);
    vec3 lamplight = vec3(0.0);
#ifdef HAS_DERIVATIVES
    if (key_light.y > 0.0) key_lit = key_light_reaching(to_fragment, vec3(0.0, 1.0, 0.0), key_light.y, view_distance, true);
    if (lights.x > 0.0) lamplight = lights_reaching(to_fragment, normal, view_direction, WATER_GLINT, daylight, lamp_glint);
#endif
    glitter *= key_lit;

    // the water itself: turquoise over the shallows, deep blue far out; the crests let light through
    float shallow = 1.0 - smoothstep(SHALLOW_BELOW, DEEP_BELOW, depth);
    vec3 deep_color = is_sea ? mix(SEA_DEEP_NIGHT, SEA_DEEP, daylight) : mix(LAKE_DEEP_NIGHT, LAKE_DEEP, daylight);
    vec3 shallow_color = is_sea ? mix(SEA_SHALLOW_NIGHT, SEA_SHALLOW, daylight) : mix(LAKE_SHALLOW_NIGHT, LAKE_SHALLOW, daylight);
    float crest = has_waves ? clamp(v_lift / max(sea_state.y * wave_scale, 0.05), 0.0, 1.0) : 0.0;
    vec3 body = color_grade(mix(deep_color, shallow_color, shallow) + CREST_GLOW * crest * crest * daylight);
    body *= 1.0 - WATER_SHADOW * key_light.w * (1.0 - key_lit);
    body += lamplight * WATER_LAMPLIGHT;
    // how much of the bed it hides, seen at this angle through this much of it
    float seen_depth = (is_sea ? depth : max(depth, LAKE_MIN_DEPTH)) + water_kind.w;
    float body_alpha = 1.0 - exp(-(is_sea ? SEA_EXTINCTION : LAKE_EXTINCTION) * seen_depth / max(-view_direction.y, MIN_VIEW_SINE));

    // foam: breaking waves and the swash on the sea, whitecaps in a strong wind, lapping on the
    // lakes' shores
    float coverage;
    if (has_waves) {
        float breaking = 1.0 - clamp(depth * sea_state.z, 0.0, 1.0);
        float breakers = breaking * (smoothstep(BREAKER_CREST_START, BREAKER_CREST_FULL, crest) + BREAKER_TRAIL * crest);
        float swash = 1.0 - smoothstep(0.0, SWASH_FOAM_DEPTH, depth);
        float whitecaps = smoothstep(WHITECAP_AMPLITUDE_START, WHITECAP_AMPLITUDE_FULL, sea_state.y) * smoothstep(WHITECAP_SHARPNESS_START, WHITECAP_SHARPNESS_FULL, wave.y);
        coverage = clamp(breakers + swash + whitecaps, 0.0, 1.0);
    } else {
        coverage = is_sea ? 0.0 : LAKE_SHORE_FOAM * (1.0 - smoothstep(0.0, LAKE_SHORE_FOAM_DEPTH, depth));
    }
    float foam = foam_pattern(v_plan, time, footprint, coverage);
    vec3 foam_color = color_grade(FOAM * (FOAM_NIGHT_LIGHT + (1.0 - FOAM_NIGHT_LIGHT) * daylight));

    // premultiplied: what the water scatters, the mirrored sky and the glitter, over the bed it
    // lets through
    vec3 color = body * body_alpha * (1.0 - fresnel) + reflection * fresnel + glitter + lamp_glint;
    float alpha = 1.0 - (1.0 - body_alpha) * (1.0 - fresnel);
    color = mix(color, foam_color, foam);
    alpha = mix(alpha, 1.0, foam);
    // lakes and rivers freeze over in a hard frost (the sea does not), and snow lies on the ice
    if (storm.z > 0.0 && !is_sea) {
        float ice;
        vec3 iced = lake_ice(reflection, v_plan, footprint, ice);
        color = mix(color, iced, ice);
        alpha = mix(alpha, 1.0, ice);
    }
    gl_FragColor = vec4(mix(color, fog_color * alpha, fog_amount), alpha);
}
