// Buildings: the walls of each facade style with their windows, doors, shop windows and neon
// signs (`Facade` in patterns.rs), and roofs in tiles, felt or sheet metal (`Surface`). The windows
// lie back in the wall, so that their reveals show from the side.

// Facade styles (see `Facade` in patterns.rs): uv.x = style * FACADE_STYLE_STRIDE + distance along the
// facade; styles from FACADE_SHOP_STYLES up have shop-front neon.
const float FACADE_STYLE_STRIDE = 1024.0;
const float FACADE_SHOP_STYLES = 10.0;
// From this far along a style's stretch of uv.x on, its walls have no windows.
const float FACADE_BLIND_START = 512.0;
const float STYLE_HOUSE = 0.0;
const float STYLE_TENEMENT = 1.0;
const float STYLE_PREFAB = 2.0;
const float STYLE_GLASS = 3.0;
const float STYLE_INDUSTRIAL = 4.0;
const float STYLE_GOTHIC = 5.0;
const float STYLE_BRICK = 6.0;
const float STYLE_STOREFRONT = 7.0;
const float STYLE_TIMBER = 8.0;
const float STYLE_MODERNIST = 9.0;
// height of a storey on a facade
const float FLOOR_HEIGHT = 3.0;
// width of a shop sign above the ground floor
const float SHOP_SIGN_WIDTH = 9.9;

// Surfaces (`Surface` in patterns.rs): uv.y from SURFACE_V_STRIDE up, a stride each, uv.x and uv.y (from
// the middle of the stride) being metres along and up the surface.
const float SURFACE_V_STRIDE = 1000.0;
const float SURFACE_TILES = 1.0;
const float SURFACE_FELT = 2.0;
const float SURFACE_SHEET_METAL = 3.0;
const float SURFACE_BARK = 4.0;
// Roof tiles: this wide and in courses this high (m).
const vec2 TILE_SIZE = vec2(0.26, 0.36);
// Roofing felt in strips this wide (m); standing seams this far apart (m).
const float FELT_STRIP = 1.05;
const float SEAM_SPACING = 0.55;
// Bark: lighter than this (luminance) it is a birch's, white with dark scars.
const float BIRCH_BARK = 0.6;

// Windows: how far back the frame lies in the wall (m), how wide the frame and its bars are (m),
// and at most how steeply one can look into a reveal (tangent).
const float REVEAL_DEPTH = 0.16;
const float FRAME_WIDTH = 0.065;
const float BAR_WIDTH = 0.05;
const float MAX_SLANT = 4.0;
// A window wider than this (m) has a bar down its middle.
const float WIDE_WINDOW = 0.85;
// The window sill: this high (m), reaching this far (m) past the window; the shadow under it.
const float SILL_HEIGHT = 0.07;
const float SILL_OVERHANG = 0.06;
const float SILL_SHADOW = 0.16;
// The shares of the windows with net curtains, with side curtains and with a blind half down.
const float NET_CURTAINS_UP_TO = 0.38;
const float SIDE_CURTAINS_UP_TO = 0.68;
const float BLINDS_UP_TO = 0.84;
// Doors: one in this many window columns of the ground floor, from this column on; this wide and
// high (shares of the cell).
const float DOOR_SPACING = 7.0;
const float DOOR_COLUMN = 6.0;
const vec2 DOOR_SIZE = vec2(0.42, 0.76);
// Shop windows are this deep (m), with shelves this far apart (m) at the back.
const float SHOP_DEPTH = 1.3;
const float SHELF_SPACING = 0.45;

bool is_style(float style, float code) {
    return style > code - 0.5 && style < code + 0.5;
}

vec3 neon_color(float pick) {
    if (pick < 0.25) return vec3(1.0, 0.18, 0.62);   // hot pink
    if (pick < 0.50) return vec3(0.15, 0.92, 1.0);   // cyan
    if (pick < 0.70) return vec3(0.66, 0.30, 1.0);   // violet
    if (pick < 0.85) return vec3(1.0, 0.55, 0.12);   // sunset orange
    return vec3(0.35, 1.0, 0.55);                    // mint
}

// The colour of a surface at `place` (m along and up it).
vec3 surface_color(vec3 color, float surface_code, vec2 place, float footprint) {
    if (is_style(surface_code, SURFACE_TILES)) {
        // courses of tiles, each lapping over the one below, their rolls running up the roof
        vec2 scaled = place / TILE_SIZE;
        float course = floor(scaled.y);
        scaled.x += 0.5 * mod(course, 2.0);
        vec2 number = floor(scaled);
        vec2 within = fract(scaled);
        float shown = detail(footprint, TILE_SIZE.x);
        float weathered = noise_at(place, 2.4, footprint, 3.0) * 0.6 + noise_at(TURN_A * place, 0.6, footprint, 9.0) * 0.4;
        color *= 0.84 + 0.32 * weathered;
        vec3 tile = color * (0.86 + 0.28 * hash(number));
        tile *= 0.86 + 0.24 * sin(within.x * PI);
        // the shadow under the lap, and the light edge over it
        tile *= 1.0 - 0.42 * (1.0 - smoothstep(0.0, 0.16, 1.0 - within.y));
        tile *= 1.0 + 0.16 * (1.0 - smoothstep(0.0, 0.12, within.y));
        color = mix(color * 0.96, tile, shown);
        // lichen
        float lichen = smoothstep(0.66, 0.78, noise_at(TURN_B * place, 0.9, footprint, 17.0));
        return mix(color, dot(color, LUMA) * vec3(1.15, 1.2, 0.85) + 0.03, lichen * 0.4);
    }
    if (is_style(surface_code, SURFACE_FELT)) {
        // strips of felt with tarred seams, and the marks of puddles
        float stains = noise_at(TURN_A * place, 3.4, footprint, 5.0);
        color *= 0.86 + 0.28 * stains;
        float rim = 1.0 - smoothstep(0.0, 0.03, abs(stains - 0.62));
        color *= 1.0 + 0.10 * rim;
        float strip = place.x / FELT_STRIP;
        color *= 0.96 + 0.08 * hash(vec2(floor(strip), 3.0)) * detail(footprint, FELT_STRIP);
        color *= 1.0 - 0.30 * line_cover((0.5 - abs(fract(strip) - 0.5)) * FELT_STRIP, 0.05, footprint) * detail(footprint, FELT_STRIP * 0.5);
        return color * (0.88 + 0.24 * noise_at(place, 0.05, footprint, 0.0));
    }
    if (is_style(surface_code, SURFACE_SHEET_METAL)) {
        float seam = (0.5 - abs(fract(place.x / SEAM_SPACING) - 0.5)) * SEAM_SPACING;
        color *= 0.90 + 0.20 * noise_at(vec2(place.x / 0.5, place.y / 3.0), 1.0, footprint, 5.0);
        float shown = detail(footprint, SEAM_SPACING);
        color *= 1.0 + 0.22 * line_cover(seam, 0.05, footprint) * shown;
        return color * (1.0 - 0.28 * line_cover(seam - 0.05, 0.04, footprint) * shown);
    }
    // bark: ridges up the trunk, or the scars of a birch across it
    if (dot(color, LUMA) > BIRCH_BARK) {
        float scars = noise_at(vec2(place.x / 0.16, place.y / 0.05), 1.0, footprint / 0.05, 3.0);
        return mix(color, vec3(0.16, 0.14, 0.15), smoothstep(0.66, 0.76, scars) * 0.85);
    }
    float ridges = noise_at(vec2(place.x / 0.05, place.y / 0.35), 1.0, footprint / 0.05, 7.0);
    return color * (0.68 + 0.64 * ridges);
}

// Weather on a wall, `place` being m along and up it: blotches, streaks running down it and dirt
// splashed up at its foot.
float wall_weathering(vec2 place, float footprint) {
    float blotches = noise_at(place, 2.7, footprint, 3.0);
    float streaks = noise_at(vec2(place.x / 0.22, place.y / 3.5), 1.0, footprint / 0.22, 21.0);
    float splashes = exp(-max(place.y, 0.0) / 0.45) * (0.5 + 0.5 * noise_at(place, 0.4, footprint, 8.0));
    return (0.93 + 0.14 * blotches) * (0.95 + 0.10 * streaks) * (1.0 - 0.32 * splashes);
}

// The colour of the wall of `style` at `place`, without its windows. `color` has its light in it.
vec3 wall_color(vec3 color, vec3 light, float style, vec2 place, vec2 in_cell, float footprint) {
    float floor_index = floor(place.y / FLOOR_HEIGHT);
    float floor_fraction = fract(place.y / FLOOR_HEIGHT);
    float in_floor = floor_fraction * FLOOR_HEIGHT;
    color *= wall_weathering(place, footprint);
    if (style > STYLE_GOTHIC - 0.5 && style < STYLE_BRICK + 0.5) {
        // brick: courses with offset joints and per-brick tone
        float brick_row = place.y / 0.09;
        float brick_column = place.x / 0.26 + 0.5 * mod(floor(brick_row), 2.0);
        float pick = hash(vec2(floor(brick_column), floor(brick_row)));
        vec3 brick = color * (0.80 + 0.36 * pick) * mix(vec3(1.06, 0.98, 0.94), vec3(0.94, 0.98, 1.06), fract(pick * 11.0));
        float joint = min((0.5 - abs(fract(brick_column) - 0.5)) * 0.26, (0.5 - abs(fract(brick_row) - 0.5)) * 0.09);
        brick = mix(brick, color * 1.3 + 0.03 * light, line_cover(joint, 0.014, footprint));
        return mix(color, brick, detail(footprint, 0.09));
    }
    if (is_style(style, STYLE_INDUSTRIAL)) {
        // corrugated metal in sheets, rust at its foot
        float wave = 0.5 + 0.5 * sin(place.x / 0.3 * TAU);
        color *= mix(0.95, 0.80 + 0.30 * wave, detail(footprint, 0.3));
        color *= 1.0 - 0.25 * line_cover(fract(place.y / 4.5 + 0.5) * 4.5 - 2.25, 0.04, footprint);
        float rust = smoothstep(0.55, 0.8, noise_at(vec2(place.x / 0.5, place.y / 1.6), 1.0, footprint, 13.0)) * exp(-max(place.y, 0.0) / 1.8);
        return mix(color, light * vec3(0.42, 0.22, 0.14), rust * 0.6);
    }
    // plaster or concrete: a fine grain
    color *= 0.94 + 0.12 * noise_at(place, 0.045, footprint, 0.0);
    if (is_style(style, STYLE_HOUSE)) {
        // a stone plinth
        if (place.y < 0.45) color = mix(color, light * vec3(0.44, 0.42, 0.44), 0.75) * (0.86 + 0.28 * hash(floor(place / vec2(0.42, 0.23))));
    } else if (is_style(style, STYLE_PREFAB)) {
        float joint = min(abs(fract(place.x / 6.0 + 0.5) - 0.5) * 6.0, min(in_floor, FLOOR_HEIGHT - in_floor));
        color *= 1.0 - 0.32 * line_cover(joint, 0.05, footprint);              // panel joints
        color *= 0.96 + 0.08 * hash(vec2(floor(place.x / 6.0 + 0.5), floor_index));   // each panel's own tone
        if (floor_fraction < 0.3) color *= 1.06;                               // spandrel band
    } else if (is_style(style, STYLE_TENEMENT)) {
        if (floor_fraction > 0.93) color *= 1.10;                              // string course, and its shadow
        else if (floor_index > 0.5 && floor_fraction > 0.90) color *= 0.72;
        if (floor_index < 0.5) {
            // the rusticated ground floor
            float groove = abs(fract(place.y / 0.45 + 0.5) - 0.5) * 0.45;
            color *= 1.0 - 0.28 * line_cover(groove, 0.05, footprint);
            if (floor_fraction < 0.12) color *= 0.72;                          // plinth
        }
    } else if (is_style(style, STYLE_TIMBER)) {
        // timber frame on white plaster
        float beam_x = fract(place.x / 1.4);
        bool beam = beam_x < 0.07 || floor_fraction < 0.05 || floor_fraction > 0.95 || abs(floor_fraction - 0.5) < 0.025;
        if (mod(floor(place.x / 1.4), 3.0) < 0.5 && abs(beam_x - floor_fraction) < 0.05) beam = true;
        if (beam) color = light * vec3(0.26, 0.17, 0.13) * (0.75 + 0.5 * noise_at(place, 0.05, footprint, 4.0));
    } else if (is_style(style, STYLE_STOREFRONT)) {
        // horizontal cladding
        if (floor_index > 0.5) color *= 1.0 - 0.25 * line_cover(abs(fract(place.y / 0.5 + 0.5) - 0.5) * 0.5, 0.03, footprint);
    } else if (is_style(style, STYLE_MODERNIST)) {
        if (floor_fraction < 0.3 || floor_fraction > 0.8) color *= 1.04;
        if (in_cell.x < 0.04 || in_cell.x > 0.96) color *= 0.75;               // mullions
    }
    return color;
}

// What is behind a window pane, `at` m from its lower left corner of `size`: curtains or a blind,
// by `pick` (0..1). Returns how light they are, and (w) how much they cover.
vec4 curtains(vec2 at, vec2 size, float pick, float footprint) {
    float folds = mix(0.88, 0.76 + 0.24 * sin(at.x * 55.0 + 3.0 * sin(at.x * 17.0)), detail(footprint, 0.11));
    if (pick < NET_CURTAINS_UP_TO) return vec4(vec3(0.95, 0.94, 0.90) * folds, 0.55);
    if (pick < SIDE_CURTAINS_UP_TO) {
        float gap = size.x * (0.16 + 0.12 * fract(pick * 31.0));
        float drawn = 1.0 - smoothstep(gap - 0.02, gap + 0.02, min(at.x, size.x - at.x));
        vec3 cloth = mix(vec3(0.92, 0.72, 0.62), vec3(0.62, 0.70, 0.92), fract(pick * 53.0));
        return vec4(cloth * folds, drawn * 0.9);
    }
    if (pick < BLINDS_UP_TO) {
        float bottom = size.y * (0.25 + 0.6 * fract(pick * 71.0));
        float slats = mix(0.85, 0.72 + 0.26 * step(0.3, fract(at.y / 0.06)), detail(footprint, 0.06));
        return vec4(vec3(0.90, 0.88, 0.84) * slats, step(bottom, at.y) * 0.92);
    }
    return vec4(0.0);
}

// A facade at the point with this `uv` and `world` position: `color` as lit, `light` the light on
// it. `glows` tells whether the point shines of its own light (a lit window, a sign).
vec3 facade_color(vec3 color, vec3 light, vec2 uv, vec3 world, vec3 normal, vec3 view_direction, vec3 sun_direction, float footprint, out bool glows) {
    glows = false;
    float city_lights = light_levels.x;
    float daylight = light_levels.z;
    // share of windows with the lights on
    float lit_window_share = mix(0.15, 1.0, city_lights);
    float style = floor(uv.x / FACADE_STYLE_STRIDE);
    float along = uv.x - style * FACADE_STYLE_STRIDE;
    bool shop = style > FACADE_SHOP_STYLES - 0.5;
    if (shop) style -= FACADE_SHOP_STYLES;
    bool blind = along > FACADE_BLIND_START;
    vec2 place = vec2(along, uv.y);
    float building_seed = hash(floor(world.xz / 37.0));

    // window cell and window rectangle (fractions of the cell: x from, x to, y from, y to)
    vec2 cell_size = vec2(3.3, FLOOR_HEIGHT);
    vec4 window_rect = vec4(0.27, 0.73, 0.30, 0.78);
    if (style < STYLE_HOUSE + 0.5)           { cell_size.x = 3.6; window_rect = vec4(0.30, 0.70, 0.32, 0.74); }
    else if (style < STYLE_TENEMENT + 0.5)   { cell_size.x = 2.8; window_rect = vec4(0.31, 0.69, 0.20, 0.80); }
    else if (style < STYLE_PREFAB + 0.5)     { cell_size.x = 3.0; window_rect = vec4(0.15, 0.85, 0.34, 0.76); }
    else if (style < STYLE_GLASS + 0.5)      { cell_size.x = 1.6; window_rect = vec4(0.05, 0.95, 0.10, 0.94); }
    else if (style < STYLE_INDUSTRIAL + 0.5) { cell_size.x = 6.0; window_rect = vec4(0.06, 0.94, 0.62, 0.86); }
    else if (style < STYLE_GOTHIC + 0.5)     { cell_size = vec2(4.2, 9.0); window_rect = vec4(0.37, 0.63, 0.12, 0.86); }
    else if (style < STYLE_BRICK + 0.5)      { cell_size.x = 3.0; window_rect = vec4(0.30, 0.70, 0.28, 0.76); }
    else if (style < STYLE_STOREFRONT + 0.5) { cell_size.x = 3.3; window_rect = vec4(0.04, 0.96, 0.08, 0.80); }
    else if (style < STYLE_TIMBER + 0.5)     { cell_size.x = 2.8; window_rect = vec4(0.33, 0.67, 0.32, 0.70); }
    else                                     { cell_size.x = 1.8; window_rect = vec4(0.04, 0.96, 0.30, 0.80); } // modernist ribbon
    vec2 cell = floor(place / cell_size);
    vec2 in_cell = fract(place / cell_size);
    float floor_index = floor(place.y / FLOOR_HEIGHT);
    float floor_fraction = fract(place.y / FLOOR_HEIGHT);

    // entrance doors in place of some windows of the ground floor
    bool door = !blind && !shop && floor_index < 0.5 && mod(cell.x, DOOR_SPACING) == DOOR_COLUMN
        && (is_style(style, STYLE_TENEMENT) || is_style(style, STYLE_PREFAB) || is_style(style, STYLE_BRICK));
    if (door) window_rect = vec4(0.5 - 0.5 * DOOR_SIZE.x, 0.5 + 0.5 * DOOR_SIZE.x, 0.0, DOOR_SIZE.y);

    // which cells have windows
    bool in_window = in_cell.x > window_rect.x && in_cell.x < window_rect.y && in_cell.y > window_rect.z && in_cell.y < window_rect.w;
    if (blind) in_window = false;
    if (is_style(style, STYLE_INDUSTRIAL) && floor_index > 0.5) in_window = false;   // one high band
    if (is_style(style, STYLE_STOREFRONT) && floor_index > 0.5) in_window = false;   // ground floor only
    float arch_width = 1.0;
    if (is_style(style, STYLE_GOTHIC)) {
        // lancet: narrow pointed top
        float arch_start = window_rect.w - 0.14;
        if (in_cell.y > arch_start) arch_width = clamp((window_rect.w - in_cell.y) / 0.14, 0.0, 1.0);
        if (abs(in_cell.x - 0.5) >= (window_rect.y - window_rect.x) * 0.5 * arch_width) in_window = false;
    }

    // how far the line of sight moves along and up the wall per metre behind it
    vec2 slant = vec2(0.0);
    float inwards = -dot(view_direction, normal);
    if (inwards > 0.0) slant = clamp(vec2(dot(view_direction, vec3(-normal.z, 0.0, normal.x)), view_direction.y) / max(inwards, 0.05), -MAX_SLANT, MAX_SLANT);

    // the ground floor's neon signs (street-facing facades only)
    float sign_fraction = fract(along / SHOP_SIGN_WIDTH);
    if (shop && floor_index < 0.5 && floor_fraction > 0.80 && floor_fraction < 0.93 && sign_fraction > 0.12 && sign_fraction < 0.88) {
        float sign_index = floor(along / SHOP_SIGN_WIDTH);
        if (hash(vec2(sign_index, building_seed * 31.0)) > 0.45) {
            glows = true;
            vec3 neon = neon_color(hash(vec2(sign_index * 1.3, building_seed)));
            // a brighter tube along its middle, a darker edge
            float across = abs(floor_fraction - 0.865) / 0.065;
            return neon * mix(0.92, mix(1.12, 0.62, smoothstep(0.55, 1.0, across)), detail(footprint, 0.2));
        }
    }

    if (!in_window) {
        color = wall_color(color, light, style, place, in_cell, footprint);
        if (blind || is_style(style, STYLE_GLASS) || is_style(style, STYLE_INDUSTRIAL) || is_style(style, STYLE_GOTHIC) || is_style(style, STYLE_STOREFRONT) || is_style(style, STYLE_MODERNIST)) return color;
        // sills, their shadows and what is round the windows, m from the opening's edges
        vec2 past = max(window_rect.xz - in_cell, in_cell - window_rect.yw) * cell_size;
        float below = (window_rect.z - in_cell.y) * cell_size.y;
        if (!door && past.x < SILL_OVERHANG && below > 0.0) {
            if (below < SILL_HEIGHT) return light * vec3(0.80, 0.78, 0.78);
            return color * (1.0 - 0.35 * (1.0 - smoothstep(SILL_HEIGHT, SILL_SHADOW, below)));
        }
        float above = (in_cell.y - window_rect.w) * cell_size.y;
        if (is_style(style, STYLE_BRICK) && above > 0.0 && above < 0.15 && past.x < 0.09) return light * vec3(0.72, 0.69, 0.66);   // light lintels on brick
        if (is_style(style, STYLE_TENEMENT)) {
            // plaster surrounds, with a cornice over the windows
            if (above > 0.13 && above < 0.22 && past.x < 0.2) return color * 1.16;
            if (above > 0.0 && above < 0.30 && past.x < 0.2 && above >= 0.22) return color;
            if (max(past.x, past.y) < 0.13) return color * 1.11;
        }
        return color;
    }

    float lit_pick = hash(cell + building_seed * 17.0);
    float hue_pick = hash(cell.yx * 1.7 + 3.1 + building_seed);
    // each pane hangs a little out of true, so that they mirror different bits of the sky
    vec3 reflected = vec3(view_direction.x + 0.08 * (hue_pick - 0.5), abs(view_direction.y) + 0.05 + 0.08 * lit_pick, view_direction.z);
    vec3 mirrored = sky_color(normalize(reflected), sun_direction);
    // the opening, and the point of it that the line of sight meets where the frame is
    vec2 size = (window_rect.yw - window_rect.xz) * cell_size;
    vec2 at_wall = (in_cell - window_rect.xz) * cell_size;

    if (is_style(style, STYLE_GLASS)) {
        // office glass: whole floors lit or dark, reflective
        float floor_pick = hash(vec2(floor_index, building_seed * 7.0));
        color = vec3(0.04, 0.07, 0.16) + mirrored * (0.36 + 0.12 * hue_pick);
        if (floor_pick > 1.0 - 0.55 * lit_window_share && lit_pick > 0.15) {
            // ceiling lamps in rows, deep in the room
            float ceiling = fract((at_wall.y + slant.y * 1.5) / 0.9);
            color = mix(vec3(0.75, 0.88, 1.0), vec3(1.0, 0.8, 0.95), hue_pick) * (0.50 + 0.3 * lit_pick + 0.14 * ceiling);
            glows = true;
        }
        if (in_cell.x < 0.07 || in_cell.x > 0.93) color *= 0.4;
        return color * (1.0 - 0.45 * line_cover(at_wall.y - 0.75, 0.05, footprint));   // a transom
    }
    if (is_style(style, STYLE_GOTHIC)) {
        // stained glass between stone mullions
        float edge = ((window_rect.y - window_rect.x) * 0.5 * arch_width - abs(in_cell.x - 0.5)) * cell_size.x;
        if (edge < 0.07) return light * vec3(0.60, 0.55, 0.52);
        float pane_pick = hash(floor(place / 0.35));
        vec3 pane = pane_pick < 0.3 ? vec3(0.25, 0.35, 1.0) : (pane_pick < 0.55 ? vec3(1.0, 0.25, 0.3) : (pane_pick < 0.8 ? vec3(1.0, 0.75, 0.3) : vec3(0.4, 0.9, 0.6)));
        color = pane * mix(0.32, 0.55, city_lights) * (0.85 + 0.3 * noise_at(place, 0.12, footprint, 3.0));
        if (fract(place.x / 0.35) < 0.08 || fract(place.y / 0.35) < 0.08) color *= 0.3;
        glows = true;
        return color;
    }
    if (is_style(style, STYLE_STOREFRONT)) {
        // shop window: goods on shelves at the back, under a bright ceiling
        glows = true;
        if (in_cell.x < 0.06 || in_cell.x > 0.94) return light * vec3(0.24, 0.23, 0.28);
        vec3 shop_light = mix(vec3(1.0, 0.85, 0.6), vec3(1.0, 0.6, 0.85), hue_pick) * (0.7 + 0.3 * lit_pick);
        vec2 back = at_wall + slant * SHOP_DEPTH;
        if (back.y > size.y) return shop_light * 1.08;
        if (back.y < 0.0) return shop_light * 0.62;
        vec2 shelf = vec2(back.x / 0.28, back.y / SHELF_SPACING);
        float goods_pick = hash(floor(shelf) + cell.x * 7.0);
        vec3 goods = mix(vec3(1.0), 0.45 + 0.6 * neon_color(fract(goods_pick * 13.0)), 0.55);
        bool on_shelf = fract(shelf.y) < 0.35 + 0.45 * goods_pick && fract(shelf.x) > 0.1 && back.y < size.y - 0.5;
        vec3 inside = shop_light * (on_shelf ? goods * 0.72 : vec3(0.86));
        if (fract(shelf.y) < 0.07) inside = shop_light * 0.55;
        return mix(shop_light * 0.82, inside, detail(footprint, 0.28));
    }

    vec2 at = at_wall + slant * REVEAL_DEPTH;
    if (at.x < 0.0 || at.x > size.x || at.y < 0.0 || at.y > size.y) {
        // the reveal: light below, in shadow above
        return color * (at.y < 0.0 ? 0.92 : (at.y > size.y ? 0.50 : 0.68));
    }
    float to_edge = min(min(at.x, size.x - at.x), min(at.y, size.y - at.y));
    vec3 frame_color = is_style(style, STYLE_TIMBER) ? vec3(0.40, 0.25, 0.17) : (is_style(style, STYLE_MODERNIST) ? vec3(0.30, 0.31, 0.36) : vec3(0.84, 0.84, 0.86));
    float shade = 1.0 - 0.45 * exp(-(size.y - at.y) / 0.12);
    if (door) {
        // a panelled door with a pane of glass, under a fanlight
        float pick = hash(cell + 5.0);
        vec3 paint = pick < 0.35 ? vec3(0.34, 0.20, 0.14) : (pick < 0.6 ? vec3(0.16, 0.30, 0.26) : (pick < 0.8 ? vec3(0.44, 0.15, 0.17) : vec3(0.25, 0.27, 0.36)));
        bool fanlight = at.y > size.y - 0.38;
        vec2 panel = abs(vec2(at.x - 0.5 * size.x, fanlight ? at.y - size.y + 0.19 : at.y - 1.25)) - vec2(0.5 * size.x - 0.16, fanlight ? 0.12 : 0.42);
        if (max(panel.x, panel.y) < 0.0) {
            bool lamp = city_lights > 0.5;
            glows = lamp;
            return lamp ? vec3(1.0, 0.80, 0.50) * 0.7 : vec3(0.05, 0.05, 0.10) + mirrored * 0.3;
        }
        float lower_panel = max(abs(at.x - 0.5 * size.x) - 0.5 * size.x + 0.2, abs(at.y - 0.42) - 0.26);
        paint *= 1.0 - 0.3 * line_cover(lower_panel, 0.03, footprint);
        return light * paint * shade;
    }
    float frame = 1.0 - smoothstep(FRAME_WIDTH, FRAME_WIDTH + max(footprint, 0.004), to_edge);
    if (size.x > WIDE_WINDOW) frame = max(frame, line_cover(at.x - 0.5 * size.x, BAR_WIDTH, footprint));
    if (is_style(style, STYLE_TENEMENT)) frame = max(frame, line_cover(at.y - 0.70 * size.y, BAR_WIDTH, footprint));
    // from afar a window is a flat pane
    frame *= detail(footprint, FRAME_WIDTH * 3.0);

    vec4 curtain = curtains(at, size, hash(cell * 1.3 + building_seed * 5.0), footprint);
    bool lit = lit_pick > 1.0 - (style < STYLE_HOUSE + 0.5 ? 0.4 : 0.5) * lit_window_share;
    vec3 pane;
    if (lit) {
        // lit window: mostly warm, some neon-coloured, brightest near its lamp
        vec3 lamp = hue_pick < 0.55 ? vec3(1.0, 0.74, 0.42) : (hue_pick < 0.72 ? vec3(1.0, 0.36, 0.78) : (hue_pick < 0.88 ? vec3(0.35, 0.90, 1.0) : vec3(0.72, 0.50, 1.0)));
        vec2 from_lamp = at + slant * 0.8 - size * vec2(0.3 + 0.4 * hue_pick, 0.8);
        pane = lamp * (0.65 + 0.45 * lit_pick) * (0.80 + 0.34 * exp(-dot(from_lamp, from_lamp) * 1.2));
        pane = mix(pane, pane * (0.45 + 0.6 * curtain.rgb), curtain.w);
        glows = frame < 0.5;
    } else {
        // dark glass over the curtains, reflecting the sky
        pane = vec3(0.05, 0.04, 0.12);
        pane = mix(pane, light * curtain.rgb * 0.42, curtain.w);
        pane = pane * shade + mirrored * mix(0.22, 0.42, daylight) * (0.6 + lit_pick) * (1.0 - 0.45 * curtain.w);
    }
    return mix(pane, light * frame_color * shade, frame);
}
