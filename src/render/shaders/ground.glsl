// Which pattern a ground layer gets: the covers of nature.glsl and paving.glsl put together.

// The colour of a ground layer (or the bare ground) whose uv is `uv`: its cover's pattern in the
// colours of the season (nature.glsl, paving.glsl), over tone patches. `footprint`: how wide a pixel is there (m).
vec3 ground_color(vec3 color, vec2 uv, vec2 position, float footprint, float view_distance, vec3 view_direction, vec3 sun_direction) {
    float tone = noise_at(position, TONE_PATCH, footprint, 0.0) * 0.5 + noise_at(position, TONE_FIELD, footprint, 7.0) * 0.5;
    color *= 1.0 - 0.5 * TONE_SHARE + TONE_SHARE * tone;
    if (uv.y > GROUND_COVERS_BELOW) {
        // plain layers and the bare ground (not the beds under water): grass where green
        float green = smoothstep(GREEN_GROUND.x, GREEN_GROUND.y, color.g - max(color.r, color.b));
        vec3 texture = uv.y > BARE_GROUND - 0.01 ? grass_texture(position, footprint, 0.4) : vec3(1.0);
        return seasonal_grass(color) * mix(vec3(1.0), texture, green);
    }
    float code = GROUND_COVER_UV_START - uv.y;
    float cover = floor(code);
    float value = clamp((code - cover - GROUND_COVER_VALUE_MARGIN) / GROUND_COVER_VALUE_SPAN, 0.0, 1.0);
    float direction = uv.x;
    float seed = floor(direction / PI * PATTERN_DIRECTIONS);
    if (cover < COVER_FARMLAND + 0.5) return farmland_color(color, direction, seed, position, footprint, view_distance);
    if (cover < COVER_LAWN + 0.5) return lawn_color(color, direction, position, footprint);
    if (cover < COVER_MEADOW + 0.5) return meadow_color(color, direction, seed, position, footprint);
    if (cover < COVER_FOREST_FLOOR + 0.5) return forest_floor_color(color, direction, position, footprint);
    if (cover < COVER_SAND + 0.5) return sand_color(color, direction, value, position, footprint, view_direction, sun_direction);
    if (cover < COVER_WETLAND + 0.5) return wetland_color(color, direction, position, footprint, view_direction, sun_direction);
    if (cover < COVER_HEATH + 0.5) return heath_color(color, position, footprint);
    if (cover < COVER_SCRUB + 0.5) return scrub_color(color, position, footprint);
    if (cover < COVER_ALLOTMENTS + 0.5) return allotments_color(color, direction, seed, position, footprint);
    if (cover < COVER_FLOWERBED + 0.5) return flowerbed_color(color, position, footprint);
    return paving_color(color, cover, direction, position, footprint);
}
