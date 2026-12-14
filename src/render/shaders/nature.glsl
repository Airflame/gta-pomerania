// Nature in the scene: tree crowns, reeds and grass in the colours of the season, and the ground
// layers. Each land-use layer has a ground cover (`GroundCover` in mesh.rs) with a pattern of its
// own: farmland with a crop of its own per field, lawns, meadows in flower, the forest floor,
// rippled sand that turns wet by the water, wetland with pools, heath, scrub, allotments and
// flowerbeds. Every pattern fades into its average once a pixel covers a good part of it, so that
// nothing shimmers from afar.

const float PI = 3.14159265;
const float TAU = 6.28318531;

// Kinds of tree crown (see `Crown` in mesh.rs).
const float CROWN_BROADLEAF = 0.0;
const float CROWN_BIRCH = 1.0;
const float CROWN_GRASS = 4.0;

// uv.y of the ground: below GROUND_LAYER_BELOW a ground layer; the bare ground (`GROUND_UV`) and
// the ground under water (`BED_UV`, where uv.x is how deep the water over it is, m); from
// GROUND_COVER_UV_START down the ground covers, a unit each, with the cover's own value (0..1) in
// the middle GROUND_COVER_VALUE_SPAN of the unit (see `GroundCover::uv`).
const float GROUND_LAYER_BELOW = -1.1;
const float BARE_GROUND = -1.25;
const float UNDER_WATER = -1.45;
const float GROUND_COVERS_BELOW = -1.5;
const float GROUND_COVER_UV_START = -2.0;
const float GROUND_COVER_VALUE_MARGIN = 0.1;
const float GROUND_COVER_VALUE_SPAN = 0.8;
const float COVER_FARMLAND = 0.0;
// An area's pattern direction (uv.x, radians) is the middle of one of this many steps over 0..π
// (`PATTERN_DIRECTIONS` in render/mesh.rs): the step's number seeds the area's random choices.
// Interpolation moves uv.x by an ulp or so from pixel to pixel, which would scatter a hash of
// it into noise (two crops fighting over a field), but never by half a step.
const float PATTERN_DIRECTIONS = 256.0;
const float COVER_LAWN = 1.0;
const float COVER_MEADOW = 2.0;
const float COVER_FOREST_FLOOR = 3.0;
const float COVER_SAND = 4.0;
const float COVER_WETLAND = 5.0;
const float COVER_HEATH = 6.0;
const float COVER_SCRUB = 7.0;
const float COVER_ALLOTMENTS = 8.0;

// Green ground turns with the seasons from this much more green than red and blue (shares 0..1).
const vec2 GREEN_GROUND = vec2(0.01, 0.07);
// Every ground layer brightens and darkens over patches about this big (m), by up to this share.
const float TONE_PATCH = 23.0;
const float TONE_FIELD = 61.0;
const float TONE_SHARE = 0.2;

// Dots (`speckles`): their radius, as a share of their cell.
const float DOT_RADIUS = 0.2;
const float FLOWER_RADIUS = 0.11;

// Wildflowers: daisies, buttercups, cornflowers and poppies in drifts this big (m), one in a cell
// this big (m) at most, in this share of the cells at their peak; and the mean of their colours.
const float FLOWER_DRIFT = 12.0;
const float FLOWER_CELL = 0.3;
const float MEADOW_FLOWERS = 0.45;
const float LAWN_DAISIES = 0.06;
const vec3 WILDFLOWER_MEAN = vec3(0.82, 0.68, 0.55);

// Farmland: the shares of the fields under each crop, in this order (the rest lies fallow).
const float CEREAL_UP_TO = 0.52;
const float RAPESEED_UP_TO = 0.68;
const float MAIZE_UP_TO = 0.82;
const float LEY_UP_TO = 0.92;
// The farmland layer's own colour has about this luminance (the crops' colours are lit like it).
const float FARMLAND_LUMINANCE = 0.65;
// Crop rows this far apart (m), maize rows this far; tramlines (the tractor's twin wheel tracks)
// every TRAMLINE_SPACING m, the wheels TRAMLINE_GAUGE m apart, each track TRACK_WIDTH m wide and
// this much darker.
const float CROP_ROW_SPACING = 1.6;
const float MAIZE_ROW_SPACING = 0.75;
const float TRAMLINE_SPACING = 20.0;
const float TRAMLINE_GAUGE = 1.8;
const float TRACK_WIDTH = 0.45;
const float TRACK_DARKENING = 0.22;
// Grass leys and fallow fields are green like these.
const vec3 LEY_GREEN = vec3(0.42, 0.58, 0.30);
const vec3 FALLOW_GREEN = vec3(0.50, 0.56, 0.32);
// Lawns are mown in stripes this wide (m).
const float MOWING_STRIPE = 6.0;

// Sand: wind ripples this far apart (m) and this deep (share of the brightness); wet sand to
// this share of `SHORE_REACH` from the water (wandering by up to WATERLINE_WANDER), this much
// darker; a line of washed-up seaweed this far (shares of `SHORE_REACH`) above it.
const float RIPPLE_SPACING = 0.5;
const float RIPPLE_DEPTH = 0.07;
const float WATERLINE = 0.12;
const float WATERLINE_WANDER = 0.08;
const vec3 WET_SAND = vec3(0.74, 0.66, 0.58);
const float WRACK_ABOVE_WATERLINE = 0.05;
const float WRACK_HALF_WIDTH = 0.015;
const vec3 WRACK_COLOR = vec3(0.24, 0.21, 0.14);

// Wetland: pools of open water where the noise is above this, about this share of the ground
// (seen from afar); their dark peaty water, which mirrors a little of the sky.
const float POOL_LEVEL = 0.7;
const float POOL_MEAN_SHARE = 0.05;
const vec3 POOL_WATER = vec3(0.05, 0.07, 0.04);
// Sedge is a little yellower and greener than the layer's own colour.
const vec3 SEDGE = vec3(0.98, 1.08, 0.84);
const vec3 POOL_ICE = vec3(0.70, 0.78, 0.86);

// Heath: heather out of flower and in it.
const vec3 HEATHER = vec3(0.34, 0.31, 0.24);
const vec3 HEATHER_BLOOM = vec3(0.60, 0.34, 0.56);

// Allotments: plots this big (m: along, across), with paths this wide (m) between them, beds this
// far apart (m) on the vegetable plots.
const vec2 PLOT_SIZE = vec2(22.0, 13.0);
const float PLOT_PATH = 1.0;
const float BED_SPACING = 1.4;
const vec3 GARDEN_SOIL = vec3(0.34, 0.27, 0.20);
const vec3 GARDEN_PATH = vec3(0.60, 0.57, 0.50);

// How much of the fine detail of the ground shows at this distance.
float near_ground_detail(float view_distance) {
    return 1.0 - smoothstep(40.0, 160.0, view_distance);
}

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

// Daisies, buttercups, cornflowers and poppies (WILDFLOWER_MEAN is their mean by these shares).
vec3 wildflower_color(float pick) {
    if (pick < 0.35) return vec3(0.92, 0.92, 0.86);
    if (pick < 0.65) return vec3(0.95, 0.80, 0.18);
    if (pick < 0.85) return vec3(0.45, 0.45, 0.90);
    return vec3(0.85, 0.16, 0.10);
}

// Wildflowers over `color`: `density` (0..1) of the cells hold one.
vec3 with_flowers(vec3 color, vec2 position, float density, float footprint, float salt) {
    float pick;
    float cover = speckles(position, FLOWER_CELL, FLOWER_RADIUS, density, footprint, salt, pick);
    vec3 flower = mix(WILDFLOWER_MEAN, wildflower_color(pick), detail(footprint, FLOWER_CELL));
    return mix(color, flower, cover);
}

// Value noise is aligned to its grid: the octaves of a texture are turned against each other
// (by about 37 and 61 degrees) so that the grid does not show.
const mat2 TURN_A = mat2(0.799, 0.602, -0.602, 0.799);
const mat2 TURN_B = mat2(0.485, 0.875, -0.875, 0.485);

// Blades, tufts and clumps of grass, and a hue drifting between lush and dry over tens of
// metres: what to multiply the ground's colour by (about 1). `strength`: how rough the grass is
// (0..1).
vec3 grass_texture(vec2 position, float footprint, float strength) {
    float blades = noise_at(TURN_B * position, 0.12, footprint, 31.0);
    float tufts = noise_at(TURN_A * position, 0.45, footprint, 0.0);
    float clumps = noise_at(position, 2.2, footprint, 11.0);
    float lushness = noise_at(TURN_B * position, 14.0, footprint, 23.0);
    vec3 hue = mix(vec3(0.95, 1.0, 1.04), vec3(1.06, 1.0, 0.90), lushness);
    return hue * (1.0 + strength * (0.35 * (blades - 0.5) + 0.45 * (tufts - 0.5) + 0.3 * (clumps - 0.5)));
}

// Green ground in the colour of the season (see `grass` in `season`).
vec3 seasonal_grass(vec3 color) {
    return mix(color, vec3(dot(color, LUMA)) * grass.rgb, smoothstep(GREEN_GROUND.x, GREEN_GROUND.y, color.g - max(color.r, color.b)) * grass.w);
}

// A tree crown (or reeds, grass) in the colours of the season. `kind`: see CROWN_*; `seed`: 0..1,
// the tree's own.
vec3 foliage_color(vec3 color, float kind, float seed) {
    float luminance = dot(color, LUMA);
    if (kind > CROWN_GRASS - 0.5) {
        // reeds and tall grass: further than the meadows towards straw
        return mix(color, vec3(luminance) * grass.rgb, min(grass.w * 1.6, 1.0));
    }
    if (kind > CROWN_BIRCH + 0.5) {
        // evergreens darken and dull a little in winter
        return mix(color, vec3(luminance) * vec3(0.9, 1.04, 0.95), 0.3 * foliage.y) * (1.0 - 0.1 * foliage.y);
    }
    // each tree keeps a calendar of its own: some turn and drop their leaves before others
    float turned = clamp((foliage.x - seed * 0.45) / 0.55, 0.0, 1.0);
    float bare = clamp((foliage.y - seed * 0.3) / 0.7, 0.0, 1.0);
    // late spring: fresh lime green
    color = mix(color, color * vec3(1.0, 1.22, 0.78) + vec3(0.02, 0.04, 0.0), foliage.w * 0.8);
    // fruit trees in blossom, pink or white
    if (kind < CROWN_BROADLEAF + 0.5 && seed > 0.86) {
        vec3 blossom = fract(seed * 37.0) < 0.6 ? vec3(1.0, 0.62, 0.82) : vec3(1.0, 0.95, 0.97);
        color = mix(color, blossom * (luminance * 2.4 + 0.1), foliage.z);
    }
    // autumn: gold, orange, red or rust (birches and poplars go gold)
    float pick = fract(seed * 13.7);
    vec3 autumn = kind > CROWN_BROADLEAF + 0.5 ? vec3(1.0, 0.80, 0.25)
           : (pick < 0.35 ? vec3(1.0, 0.70, 0.16) : (pick < 0.65 ? vec3(1.0, 0.44, 0.12) : (pick < 0.87 ? vec3(0.92, 0.20, 0.14) : vec3(0.72, 0.42, 0.22))));
    color = mix(color, autumn * (luminance * 1.9 + 0.04), turned);
    // bare branches: a grey-violet haze of twigs
    return mix(color, vec3(0.50, 0.42, 0.46) * (luminance * 1.4 + 0.08), bare);
}

// Farmland: each field (`seed`; `direction` turns its rows) grows a crop of its own, in the
// colour of the season, in rows with tramlines; leys are mown grass, fallow fields rough grass
// in flower.
vec3 farmland_color(vec3 color, float direction, float seed, vec2 position, float footprint, float view_distance) {
    float luminance = dot(color, LUMA);
    float field = hash(vec2(seed, 7.31));
    float crop = hash(vec2(seed, 3.7));
    vec2 across_rows = along_direction(position, direction, footprint);
    if (crop >= MAIZE_UP_TO) {
        if (crop < LEY_UP_TO) {
            color = seasonal_grass(LEY_GREEN * (luminance / FARMLAND_LUMINANCE)) * grass_texture(position, footprint, 0.3);
            return color * mix(0.965, 0.93 + 0.07 * stripes(across_rows.x / MOWING_STRIPE, 0.5, across_rows.y / MOWING_STRIPE), 1.0 - smoothstep(1.0, 3.0, footprint));
        }
        color = seasonal_grass(FALLOW_GREEN * (luminance / FARMLAND_LUMINANCE)) * grass_texture(position, footprint, 0.6);
        return with_flowers(color, position, wildflowers.x * MEADOW_FLOWERS * noise_at(position, FLOWER_DRIFT, footprint, field * 40.0), footprint, field);
    }
    vec4 season = crop < CEREAL_UP_TO ? farmland : (crop < RAPESEED_UP_TO ? rapeseed : maize);
    color = mix(color, season.rgb * (0.9 + 0.2 * field) * (luminance / FARMLAND_LUMINANCE), season.w);
    // the crop grows better in some parts of the field
    color *= 0.94 + 0.12 * noise_at(position, 30.0, footprint, field * 50.0);
    float near = near_ground_detail(view_distance) * (1.0 - smoothstep(0.3, 0.8, footprint));
    if (crop >= RAPESEED_UP_TO) {
        // maize: wide rows, the soil showing between them
        return color * mix(1.0, 0.78 + 0.22 * stripes(across_rows.x / MAIZE_ROW_SPACING, 0.4, across_rows.y / MAIZE_ROW_SPACING), near);
    }
    color *= mix(1.0, 0.86 + 0.14 * stripes(across_rows.x / CROP_ROW_SPACING, 0.45, across_rows.y / CROP_ROW_SPACING), near);
    // tramlines, while a crop or its stubble stands (not on the bare soil)
    float standing = smoothstep(0.12, 0.2, season.g - season.b);
    float offset = across_rows.x + field * TRAMLINE_SPACING;
    float track_share = TRACK_WIDTH / TRAMLINE_SPACING;
    float tracks = stripes(offset / TRAMLINE_SPACING, 1.0 - track_share, across_rows.y / TRAMLINE_SPACING)
                 + stripes((offset + TRAMLINE_GAUGE) / TRAMLINE_SPACING, 1.0 - track_share, across_rows.y / TRAMLINE_SPACING);
    return color * (1.0 - TRACK_DARKENING * tracks * standing);
}

// Meadows and grassland: tall grass in tussocks, dry straw-coloured patches, drifts of wildflowers.
vec3 meadow_color(vec3 color, float direction, float seed, vec2 position, float footprint) {
    color = seasonal_grass(color) * grass_texture(position, footprint, 0.7);
    float dryness = noise_at(position, 9.0, footprint, direction * 40.0);
    color = mix(color, dot(color, LUMA) * vec3(1.25, 1.1, 0.62), smoothstep(0.55, 0.85, dryness) * 0.45);
    float drifts = smoothstep(0.45, 0.8, noise_at(position, FLOWER_DRIFT, footprint, 3.0 + direction * 20.0));
    return with_flowers(color, position, wildflowers.x * MEADOW_FLOWERS * drifts, footprint, seed);
}

// Lawns: short grass, mown in stripes (in `direction`), a daisy here and there in season.
vec3 lawn_color(vec3 color, float direction, vec2 position, float footprint) {
    color = seasonal_grass(color) * grass_texture(position, footprint, 0.3);
    vec2 across = along_direction(position, direction, footprint);
    color *= mix(0.965, 0.93 + 0.07 * stripes(across.x / MOWING_STRIPE, 0.5, across.y / MOWING_STRIPE), 1.0 - smoothstep(1.0, 3.0, footprint));
    return with_flowers(color, position, wildflowers.x * LAWN_DAISIES, footprint, 5.0);
}

// The forest floor: moss and leaf litter (in autumn's colours as the leaves come down), fern
// beds that die back in winter, and twigs.
vec3 forest_floor_color(vec3 color, float direction, vec2 position, float footprint) {
    float luminance = dot(color, LUMA);
    color = seasonal_grass(color);
    float litter_share = noise_at(position, 3.0, footprint, direction * 13.0) * 0.65 + noise_at(position, 0.8, footprint, 2.0) * 0.35;
    vec3 litter = luminance * mix(vec3(1.45, 1.05, 0.62), vec3(1.7, 0.95, 0.45), foliage.x * 0.6);
    color = mix(color * vec3(0.95, 1.08, 0.9), litter, smoothstep(0.45, 0.7, litter_share) * (0.55 + 0.3 * foliage.y));
    float ferns = noise_at(position, 7.0, footprint, 5.0);
    color = mix(color, color * vec3(0.85, 1.15, 0.8), smoothstep(0.6, 0.75, ferns) * (1.0 - 0.7 * foliage.y));
    return color * (0.92 + 0.16 * noise_at(position, 0.25, footprint, 9.0));
}

// Sand: grains, wind ripples (across `direction`) bent by the wind, swells, shells and pebbles;
// `shore` (0..1 of `SHORE_REACH`) from the water: wet and shining by it, with a line of
// washed-up seaweed above the wet sand.
vec3 sand_color(vec3 color, float direction, float shore, vec2 position, float footprint, vec3 view_direction, vec3 sun_direction) {
    color *= 0.95 + 0.1 * noise_at(position, 0.07, footprint, 0.0);
    color *= 0.93 + 0.14 * noise_at(position, 9.0, footprint, 9.0);
    vec2 across = along_direction(position, direction, footprint);
    float bend = noise_at(position, 2.5, footprint, 5.0) * 2.5;
    color *= 1.0 + RIPPLE_DEPTH * sin((across.x / RIPPLE_SPACING + bend) * TAU) * detail(max(footprint, across.y), RIPPLE_SPACING);
    float pick;
    float shells = speckles(position, 0.5, DOT_RADIUS, 0.25, footprint, 3.0, pick);
    color = mix(color, pick < 0.5 ? vec3(0.95, 0.93, 0.88) : vec3(0.45, 0.42, 0.40), shells * 0.8);
    // the waterline wanders, and the sand above it is dry
    float waterline = WATERLINE + WATERLINE_WANDER * (noise_at(position, 7.0, footprint, 13.0) - 0.5);
    float wrack = (1.0 - smoothstep(0.0, WRACK_HALF_WIDTH, abs(shore - waterline - WRACK_ABOVE_WATERLINE))) * smoothstep(0.4, 0.7, noise_at(position, 1.2, footprint, 21.0));
    color = mix(color, WRACK_COLOR, wrack * 0.7);
    float wet = 1.0 - smoothstep(waterline - 0.02, waterline + 0.02, shore);
    vec3 reflected = vec3(view_direction.x, max(-view_direction.y, 0.005), view_direction.z);
    float fresnel = 0.04 + 0.96 * pow(1.0 - clamp(-view_direction.y, 0.0, 1.0), 5.0);
    vec3 wet_sand = color * WET_SAND + sky_color(normalize(reflected), sun_direction) * 0.15 * fresnel;
    return mix(color, wet_sand, wet);
}

// Wetland: sedge in tussocks, reeds in streaks of straw, and pools of open water mirroring the sky
// (frozen in a hard frost), with a muddy rim.
vec3 wetland_color(vec3 color, float direction, vec2 position, float footprint, vec3 view_direction, vec3 sun_direction) {
    color = seasonal_grass(color * SEDGE) * grass_texture(position, footprint, 0.6);
    vec2 along = vec2(cos(direction), sin(direction));
    vec2 streaked = vec2(dot(position, along), dot(position, vec2(-along.y, along.x)) * 2.5);
    float reeds = noise_at(streaked, 6.0, footprint, direction * 30.0);
    color = mix(color, dot(color, LUMA) * vec3(1.35, 1.15, 0.65), smoothstep(0.45, 0.75, reeds) * 0.55);
    float pools = noise_at(position, 13.0, footprint, direction * 31.0) * 0.7 + noise_at(position, 3.0, footprint, 4.0) * 0.3;
    float far = 1.0 - detail(footprint, 13.0);
    float pool = mix(smoothstep(POOL_LEVEL - 0.015, POOL_LEVEL + 0.015, pools), POOL_MEAN_SHARE, far);
    float mud = mix(smoothstep(POOL_LEVEL - 0.08, POOL_LEVEL, pools), POOL_MEAN_SHARE * 2.0, far);
    color *= 1.0 - 0.35 * mud;
    vec3 reflected = vec3(view_direction.x, max(-view_direction.y, 0.005), view_direction.z);
    float fresnel = 0.04 + 0.96 * pow(1.0 - clamp(-view_direction.y, 0.0, 1.0), 5.0);
    vec3 water = POOL_WATER + sky_color(normalize(reflected), sun_direction) * (0.05 + 0.25 * fresnel);
    return mix(color, mix(water, POOL_ICE, storm.z), pool);
}

// Heath: heather in clumps between the grass, purple in late summer.
vec3 heath_color(vec3 color, vec2 position, float footprint) {
    color = seasonal_grass(color) * grass_texture(position, footprint, 0.5);
    float heather = noise_at(position, 2.2, footprint, 0.0) * 0.65 + noise_at(position, 0.6, footprint, 3.0) * 0.35;
    return mix(color, mix(HEATHER, HEATHER_BLOOM, wildflowers.y), smoothstep(0.42, 0.58, heather) * 0.8);
}

// Scrub: dark bushes in clumps over rough grass.
vec3 scrub_color(vec3 color, vec2 position, float footprint) {
    color = seasonal_grass(color) * grass_texture(position, footprint, 0.6);
    float bushes = noise_at(position, 2.6, footprint, 0.0) * 0.7 + noise_at(position, 0.7, footprint, 5.0) * 0.3;
    return mix(color, color * vec3(0.72, 0.8, 0.66), smoothstep(0.48, 0.62, bushes) * 0.7);
}

// Allotments: plots in a grid (along `direction`) with paths between them, each a vegetable
// patch in beds (bare in winter), a lawn or a tangle of flowers.
vec3 allotments_color(vec3 color, float direction, float seed, vec2 position, float footprint) {
    color = seasonal_grass(color) * grass_texture(position, footprint, 0.4);
    vec2 axis = vec2(cos(direction), sin(direction));
    vec2 local = vec2(dot(position, axis), dot(position, vec2(-axis.y, axis.x)));
    vec2 plot = floor(local / PLOT_SIZE);
    vec2 in_plot = (local / PLOT_SIZE - plot) * PLOT_SIZE;
    float kind = hash(plot + seed);
    vec3 plot_color = color;
    if (kind < 0.5) {
        float beds = stripes(in_plot.x / BED_SPACING, 0.45, footprint / BED_SPACING);
        vec3 crops = mix(GARDEN_SOIL, color * vec3(0.9, 1.1, 0.85), 1.0 - foliage.y);
        plot_color = mix(GARDEN_SOIL, crops, beds);
    } else if (kind > 0.8) {
        plot_color = with_flowers(color * 0.9, position, 0.5 * (1.0 - foliage.y), footprint, kind * 60.0);
    }
    float path = step(in_plot.x, PLOT_PATH) + step(in_plot.y, PLOT_PATH) - step(in_plot.x, PLOT_PATH) * step(in_plot.y, PLOT_PATH);
    plot_color = mix(plot_color, GARDEN_PATH * dot(color, LUMA) * 2.0, path);
    // from afar: the plots' mean, a little darker than the lawn
    return mix(color * 0.85, plot_color, detail(footprint, PLOT_PATH * 2.0));
}

// Flowerbeds: blooms of many colours on dark leaves from late spring to autumn.
vec3 flowerbed_color(vec3 color, vec2 position, float footprint) {
    color = seasonal_grass(color) * 0.7;
    float pick;
    float blooms = speckles(position, 0.2, DOT_RADIUS, 0.9 * (1.0 - foliage.y), footprint, 7.0, pick);
    vec3 bloom = pick < 0.3 ? vec3(0.92, 0.18, 0.22) : (pick < 0.5 ? vec3(1.0, 0.55, 0.75) : (pick < 0.7 ? vec3(1.0, 0.82, 0.2) : (pick < 0.85 ? vec3(0.95, 0.95, 0.92) : vec3(0.55, 0.35, 0.85))));
    return mix(color, mix(vec3(0.85, 0.55, 0.5), bloom, detail(footprint, 0.2)), blooms);
}

// The colour of a ground layer (or the bare ground) whose uv is `uv`: its cover's pattern in the
// colours of the season, over tone patches. `footprint`: how wide a pixel is there (m).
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
    return flowerbed_color(color, position, footprint);
}
