// The scene: baked and time-of-day lighting, the colour grade, sky-coloured fog, the seasons and
// the weather on the ground, procedural facades (windows, neon), reflective wet asphalt and water,
// interiors in their own light and pastel haze, and the additive light pass.

varying lowp vec3 v_color;
varying highp vec2 v_uv;
varying highp vec3 v_world;
varying highp float v_material;
varying highp vec3 v_from_camera;
uniform highp mat4 model;
// rgb: fog colour, w: where the fog starts
uniform highp vec4 fog;
// xyz: camera position, w: where the fog ends
uniform highp vec4 camera;
// xyz: direction towards the sun, w: seconds (for animations)
uniform highp vec4 sun;
// x: ground height under the camera, y: 1 for the sea, z: 1 for vehicles
uniform highp vec4 surface;

// Material codes (see `MATERIAL_*` in mesh.rs) and half the gap between two of them.
const float MATERIAL_WATER = 32.0;
const float MATERIAL_WET = 64.0;
const float MATERIAL_ADDITIVE = 96.0;
const float MATERIAL_GLOW = 128.0;
const float MATERIAL_LEAF = 160.0;
const float MATERIAL_ADDITIVE_TINT = 192.0;
const float MATERIAL_ADDITIVE_INDOOR = 208.0;
const float MATERIAL_INDOOR = 224.0;
const float MATERIAL_TOLERANCE = 8.0;

// Interiors: a soft lilac-pink grade, and a pastel haze that thickens with the distance (between
// these, up to this share).
const vec3 INDOOR_GRADE = vec3(1.02, 0.97, 1.04);
const vec3 INDOOR_HAZE = vec3(1.0, 0.80, 0.93);
const float INDOOR_HAZE_START = 12.0;
const float INDOOR_HAZE_END = 150.0;
const float INDOOR_HAZE_SHARE = 0.42;

// Kinds of tree crown (see `Crown` in mesh.rs).
const float CROWN_BROADLEAF = 0.0;
const float CROWN_BIRCH = 1.0;

// Facade styles (see `Facade` in mesh.rs): uv.x = style * FACADE_STYLE_STRIDE + distance along the
// facade; styles from FACADE_SHOP_STYLES up have shop-front neon.
const float FACADE_STYLE_STRIDE = 4000.0;
const float FACADE_SHOP_STYLES = 10.0;
const float STYLE_HOUSE = 0.0;
const float STYLE_TENEMENT = 1.0;
const float STYLE_PREFAB = 2.0;
const float STYLE_GLASS = 3.0;
const float STYLE_INDUSTRIAL = 4.0;
const float STYLE_GOTHIC = 5.0;
const float STYLE_BRICK = 6.0;
const float STYLE_STOREFRONT = 7.0;
const float STYLE_TIMBER = 8.0;
// height of a storey on a facade
const float FLOOR_HEIGHT = 3.0;
// width of a shop sign above the ground floor
const float SHOP_SIGN_WIDTH = 9.9;

// uv.y of ground layers (see `GROUND_UV`, `CROP_ROWS_UV` and `MOWING_STRIPES_UV` in Rust)
const float GROUND_LAYER_BELOW = -1.1;
const float FARMLAND_ABOVE = -2.5;
const float CROP_OR_MOWING_BELOW = -1.5;

// The baked light of the mesh colours (see `BAKED_LIGHT_DIRECTION`, `BAKED_AMBIENT` and
// `BAKED_DIFFUSE` in mesh.rs).
const vec3 BAKED_LIGHT = vec3(-0.7822, 0.5215, -0.3410);
const float BAKED_AMBIENT = 0.52;
const float BAKED_DIFFUSE = 0.55;

const vec3 LUMA = vec3(0.299, 0.587, 0.114);

bool is_material(float material, float code) {
    return abs(material - code) < MATERIAL_TOLERANCE;
}

bool is_style(float style, float code) {
    return style > code - 0.5 && style < code + 0.5;
}

float hash(vec2 point) {
    return fract(sin(dot(point, vec2(12.9898, 78.233))) * 43758.5453);
}

// How much of the fine detail of the ground shows at this distance.
float near_ground_detail(float view_distance) {
    return 1.0 - smoothstep(40.0, 160.0, view_distance);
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

vec3 neon_color(float pick) {
    if (pick < 0.25) return vec3(1.0, 0.18, 0.62);   // hot pink
    if (pick < 0.50) return vec3(0.15, 0.92, 1.0);   // cyan
    if (pick < 0.70) return vec3(0.66, 0.30, 1.0);   // violet
    if (pick < 0.85) return vec3(1.0, 0.55, 0.12);   // sunset orange
    return vec3(0.35, 1.0, 0.55);                    // mint
}

// Smooth value noise, about 0..1, with features about one unit apart.
float value_noise(vec2 point) {
    vec2 cell = floor(point);
    vec2 offset = fract(point);
    offset = offset * offset * (3.0 - 2.0 * offset);
    return mix(mix(hash(cell), hash(cell + vec2(1.0, 0.0)), offset.x), mix(hash(cell + vec2(0.0, 1.0)), hash(cell + vec2(1.0, 1.0)), offset.x), offset.y);
}

// `value_noise`, fading to its mean once a pixel (`footprint` wide, in the same units) covers much
// of a feature, so that it does not shimmer from afar.
float value_noise_smooth(vec2 point, float footprint) {
    return mix(0.5, value_noise(point), 1.0 - smoothstep(0.35, 0.9, footprint));
}

// The time-of-day colour grade (dusk: purple shadows, warm pink light), a little extra saturation.
vec3 color_grade(vec3 color) {
    float luminance = dot(color, LUMA);
    color *= mix(grade_shadows.rgb, grade_highlights.rgb, smoothstep(0.12, 0.85, luminance));
    float graded_luminance = dot(color, LUMA);
    return max(mix(vec3(graded_luminance), color, grade_shadows.w), 0.0);
}

// A tree crown in the colours of the season. `kind`: see CROWN_*; `seed`: 0..1, the tree's own.
vec3 foliage_color(vec3 color, float kind, float seed) {
    float luminance = dot(color, LUMA);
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

// Rings of raindrops spreading on water: how far they tilt its reflection (xz).
vec2 ripples(vec2 point, float time) {
    vec2 tilt = vec2(0.0);
    for (int layer = 0; layer < 2; layer++) {
        float layer_number = float(layer);
        vec2 scaled = point / 0.85 + layer_number * vec2(0.37, 0.71);
        vec2 cell = floor(scaled);
        vec2 from_drop = fract(scaled) - 0.5 - (vec2(hash(cell + 3.7), hash(cell + 9.1)) - 0.5) * 0.5;
        float age = fract(time * 0.85 + hash(cell + layer_number * 19.0));
        float radius = length(from_drop);
        float ring = 1.0 - smoothstep(0.0, 0.07, abs(radius - age * 0.42));
        tilt += from_drop / max(radius, 1e-3) * ring * (1.0 - age);
    }
    return tilt * 0.18;
}

void main() {
    vec3 sun_direction = sun.xyz;
    vec3 to_fragment = v_world - camera.xyz;
    float view_distance = length(to_fragment);
    vec3 view_direction = to_fragment / max(view_distance, 1e-4);
    float material = v_material;
    bool self_lit = is_material(material, MATERIAL_GLOW);
    bool indoor = is_material(material, MATERIAL_INDOOR);
    bool additive_indoor = is_material(material, MATERIAL_ADDITIVE_INDOOR);
    bool additive = is_material(material, MATERIAL_ADDITIVE) || is_material(material, MATERIAL_ADDITIVE_TINT) || additive_indoor;
    bool is_leaf = is_material(material, MATERIAL_LEAF);
    bool is_road = is_material(material, MATERIAL_WET);
    bool is_water = is_material(material, MATERIAL_WATER);
    float fog_amount = clamp((view_distance - fog.w) / (camera.w - fog.w), 0.0, 1.0);
    float camera_above_ground = camera.y - surface.x;
    vec3 fog_color = haze_color(view_direction, horizon_dip(camera_above_ground, camera.w), sun_direction);

    float city_lights = light_levels.x;
    float daylight = light_levels.z;
    if (additive) {
        // lamps and headlights switch off by day; underglow (tinted) stays, dimmer
        // (indoor lights stay on)
        float lights_on = is_material(material, MATERIAL_ADDITIVE_TINT) ? mix(0.35, 1.0, city_lights) : (additive_indoor ? 1.0 : city_lights);
        // fade light pools out early: at grazing angles far away they turn into streaks
        gl_FragColor = vec4(v_color * lights_on * (1.0 - smoothstep(90.0, 380.0, view_distance)), 1.0);
        return;
    }

    vec3 color = v_color;
    vec2 ground_position = v_world.xz;
#ifdef HAS_DERIVATIVES
    // face normal (world space) from screen-space derivatives, and how much ground a pixel covers
    vec3 normal = normalize(cross(dFdx(v_from_camera), dFdy(v_from_camera)));
    if (dot(normal, v_from_camera) > 0.0) normal = -normal;
    float pixel_footprint = length(fwidth(ground_position));
#else
    // without derivatives only the ground layers are known to face up
    vec3 normal = v_uv.y < GROUND_LAYER_BELOW ? vec3(0.0, 1.0, 0.0) : vec3(0.0);
    float pixel_footprint = view_distance * 0.0025 / max(abs(view_direction.y), 0.05);
#endif
    // the baked face shading of the mesh colour and the time of day's relight of it
    float baked = 1.0;
    float relit = 1.0;
#ifdef HAS_DERIVATIVES
    if (!self_lit && !indoor) {
        // Relight by the time of day. Mesh colours carry face shading baked for a fixed light
        // (`BAKED_LIGHT_DIRECTION` in mesh.rs, in model space); the baked factor is divided out
        // and the current key light applied. Horizontal surfaces keep their brightness (the grade
        // handles overall exposure).
        vec3 model_normal = vec3(dot(model[0].xyz, normal), dot(model[1].xyz, normal), dot(model[2].xyz, normal));
        baked = BAKED_AMBIENT + BAKED_DIFFUSE * max(dot(model_normal, BAKED_LIGHT), 0.0);
        float diffuse = BAKED_DIFFUSE * key_light.w;
        float current = (BAKED_AMBIENT + diffuse * max(dot(normal, key_light.xyz), 0.0)) / (BAKED_AMBIENT + diffuse * max(key_light.y, 0.0)) * (BAKED_AMBIENT + BAKED_DIFFUSE * BAKED_LIGHT.y);
        relit = clamp(current / baked, 0.4, 1.8);
    }
#endif

    // the seasons: tree crowns, grass and fields change colour through the year
    bool is_ground = v_uv.y < GROUND_LAYER_BELOW && !self_lit && !is_road && !is_water;
    if (is_leaf) {
        color = foliage_color(color, floor(v_uv.x), fract(v_uv.x));
    } else if (is_ground) {
        float luminance = dot(color, LUMA);
        if (v_uv.y < CROP_OR_MOWING_BELOW && v_uv.y > FARMLAND_ABOVE) {
            // farmland (lit like the summer crop); each field (its rows' direction, uv.x) a little different
            color = mix(color, farmland.rgb * (0.9 + 0.2 * fract(v_uv.x * 7.31)) * (luminance / 0.65), farmland.w);
        } else {
            color = mix(color, vec3(luminance) * grass.rgb, smoothstep(0.01, 0.07, color.g - max(color.r, color.b)) * grass.w);
        }
    }

    // ground layers: large-scale tone variation, crop rows and mowing stripes. Patterns fade to
    // their average once a pixel covers a good part of a period (they would shimmer from afar).
    if (is_ground) {
        float tone_noise = mix(0.5, hash(floor(ground_position / 23.0)), 1.0 - smoothstep(4.0, 11.0, pixel_footprint)) * 0.5
                         + mix(0.5, hash(floor(ground_position / 61.0) + 7.0), 1.0 - smoothstep(10.0, 30.0, pixel_footprint)) * 0.5;
        color *= 0.9 + 0.2 * tone_noise;
        if (v_uv.y < CROP_OR_MOWING_BELOW) {
            vec2 row_direction = vec2(cos(v_uv.x), sin(v_uv.x));
            float across_rows = dot(ground_position, row_direction);
#ifdef HAS_DERIVATIVES
            float across_rows_per_pixel = fwidth(across_rows);
#else
            float across_rows_per_pixel = pixel_footprint;
#endif
            if (v_uv.y < FARMLAND_ABOVE) {
                // mowing stripes
                color *= mix(0.965, 0.93 + 0.07 * stripes(across_rows / 6.0, 0.5, across_rows_per_pixel / 6.0), 1.0 - smoothstep(1.0, 3.0, pixel_footprint));
            } else {
                // crop rows
                color *= mix(1.0, 0.86 + 0.14 * stripes(across_rows / 1.6, 0.45, across_rows_per_pixel / 1.6), near_ground_detail(view_distance) * (1.0 - smoothstep(0.3, 0.8, pixel_footprint)));
            }
        }
    }

    // snow lies on what faces up (crowns catch it on their slopes): in patches while it is thin,
    // cleared from the streets to grey slush at the sides; not on vehicles (surface.z)
    bool outdoors = surface.z < 0.5 && !indoor;
    float snow_cover = 0.0;
    if (weather.z > 0.0 && outdoors && !self_lit && !is_water) {
        float faces_up = is_leaf ? smoothstep(0.1, 0.5, normal.y) : smoothstep(0.55, 0.85, normal.y);
        if (faces_up > 0.0) {
            float patches = value_noise_smooth(ground_position / 7.0, pixel_footprint / 7.0) * 0.65 + value_noise_smooth(ground_position / 1.9 + 31.0, pixel_footprint / 1.9) * 0.35;
            float cover = weather.z * (is_road ? 0.55 : 1.0);
            snow_cover = faces_up * smoothstep(patches - 0.1, patches + 0.1, cover * 1.2 - 0.1);
            vec3 snow_color = is_road ? vec3(0.62, 0.62, 0.68) : vec3(0.93, 0.95, 1.0);
            color = mix(color, snow_color * baked * (0.96 + 0.08 * patches), snow_cover);
        }
    }
    // rain darkens what it wets (the streets reflect instead, below)
    if (weather.y > 0.0 && outdoors && !self_lit && !is_water && !is_road) {
        color *= 1.0 - 0.25 * weather.y * smoothstep(0.5, 0.9, normal.y) * (1.0 - snow_cover);
    }

    if (indoor) {
        color *= INDOOR_GRADE;
    } else if (!self_lit) {
        color = color_grade(color * relit);
    }
    // share of windows with the lights on
    float lit_window_share = mix(0.15, 1.0, city_lights);

    if (v_uv.y >= 0.0) {
        // facade: uv.x = style * FACADE_STYLE_STRIDE + distance along the facade, uv.y = height
        float style = floor(v_uv.x / FACADE_STYLE_STRIDE);
        float along = v_uv.x - style * FACADE_STYLE_STRIDE;
        bool shop = style > FACADE_SHOP_STYLES - 0.5;
        if (shop) style -= FACADE_SHOP_STYLES;
        float height = v_uv.y;
        float building_seed = hash(floor(v_world.xz / 37.0));
        // window cell width and window rectangle (fractions of the cell: x from, x to, y from, y to)
        float cell_width = 3.3; vec4 window_rect = vec4(0.27, 0.73, 0.30, 0.78);
        float cell_height = FLOOR_HEIGHT;
        if (style < STYLE_HOUSE + 0.5)           { cell_width = 3.6; window_rect = vec4(0.30, 0.70, 0.32, 0.74); }
        else if (style < STYLE_TENEMENT + 0.5)   { cell_width = 2.8; window_rect = vec4(0.31, 0.69, 0.20, 0.80); }
        else if (style < STYLE_PREFAB + 0.5)     { cell_width = 3.0; window_rect = vec4(0.15, 0.85, 0.34, 0.76); }
        else if (style < STYLE_GLASS + 0.5)      { cell_width = 1.6; window_rect = vec4(0.05, 0.95, 0.10, 0.94); }
        else if (style < STYLE_INDUSTRIAL + 0.5) { cell_width = 6.0; window_rect = vec4(0.06, 0.94, 0.62, 0.86); }
        else if (style < STYLE_GOTHIC + 0.5)     { cell_width = 4.2; window_rect = vec4(0.37, 0.63, 0.12, 0.86); cell_height = 9.0; }
        else if (style < STYLE_BRICK + 0.5)      { cell_width = 3.0; window_rect = vec4(0.30, 0.70, 0.28, 0.76); }
        else if (style < STYLE_STOREFRONT + 0.5) { cell_width = 3.3; window_rect = vec4(0.04, 0.96, 0.08, 0.80); }
        else if (style < STYLE_TIMBER + 0.5)     { cell_width = 2.8; window_rect = vec4(0.33, 0.67, 0.32, 0.70); }
        else                                     { cell_width = 1.8; window_rect = vec4(0.04, 0.96, 0.30, 0.80); } // modernist ribbon
        float cell_x = fract(along / cell_width);
        float cell_y = fract(height / cell_height);
        vec2 cell = vec2(floor(along / cell_width), floor(height / cell_height));
        float floor_index = floor(height / FLOOR_HEIGHT);
        float floor_fraction = fract(height / FLOOR_HEIGHT);
        bool in_window = cell_x > window_rect.x && cell_x < window_rect.y && cell_y > window_rect.z && cell_y < window_rect.w;
        float nearby = 1.0 - smoothstep(25.0, 70.0, view_distance);

        // wall texture per style
        if (style > STYLE_GOTHIC - 0.5 && style < STYLE_BRICK + 0.5) {
            // brick: courses with offset joints and per-brick tone
            float brick_row = height / 0.09;
            float brick_column = along / 0.26 + 0.5 * mod(floor(brick_row), 2.0);
            float tone = 0.88 + 0.24 * hash(vec2(floor(brick_column), floor(brick_row)));
            bool mortar = fract(brick_column) < 0.07 || fract(brick_row) < 0.14;
            color *= mix(1.0, mortar ? 1.3 : tone, nearby);
        } else if (is_style(style, STYLE_INDUSTRIAL)) {
            color *= 0.9 + 0.1 * step(0.5, fract(along / 0.45));                  // corrugated metal
        } else if (is_style(style, STYLE_PREFAB)) {
            if (fract(along / 6.0) < 0.01 || floor_fraction < 0.02) color *= 0.8;  // panel joints
            if (floor_fraction < 0.3) color *= 1.06;                               // spandrel band
        } else if (is_style(style, STYLE_TENEMENT)) {
            if (floor_fraction > 0.93) color *= 0.78;                              // string course
            if (floor_index < 0.5 && floor_fraction < 0.06) color *= 0.7;          // plinth
        } else if (is_style(style, STYLE_TIMBER)) {
            // timber frame on white plaster
            float beam_x = fract(along / 1.4);
            float bay = floor(along / 1.4);
            bool beam = beam_x < 0.07 || floor_fraction < 0.05 || floor_fraction > 0.95 || abs(floor_fraction - 0.5) < 0.025;
            if (mod(bay, 3.0) < 0.5 && abs(beam_x - floor_fraction) < 0.05) beam = true;
            if (beam && !in_window) color = vec3(0.20, 0.12, 0.10);
        } else if (is_style(style, STYLE_STOREFRONT)) {
            if (floor_index > 0.5 && fract(height / 1.5) < 0.1) color *= 0.82;     // horizontal cladding
        } else if (style > STYLE_TIMBER + 0.5) {
            if (floor_fraction < 0.3 || floor_fraction > 0.8) color *= 1.04;
            if (cell_x < 0.04 || cell_x > 0.96) color *= 0.75;                     // mullions
        }

        // which cells have windows
        if (is_style(style, STYLE_INDUSTRIAL) && floor_index > 0.5) in_window = false;   // one high band
        if (is_style(style, STYLE_STOREFRONT) && floor_index > 0.5) in_window = false;   // ground floor only
        if (is_style(style, STYLE_GOTHIC)) {
            // lancet: narrow pointed top
            float arch_start = window_rect.w - 0.14;
            if (cell_y > arch_start) {
                float taper = (window_rect.w - cell_y) / 0.14;
                float half_width = (window_rect.y - window_rect.x) * 0.5 * taper;
                in_window = abs(cell_x - 0.5) < half_width;
            }
        }

        if (in_window) {
            float lit_pick = hash(cell + building_seed * 17.0);
            float hue_pick = hash(cell.yx * 1.7 + 3.1 + building_seed);
            if (is_style(style, STYLE_GLASS)) {
                // office glass: whole floors lit or dark, reflective
                float floor_pick = hash(vec2(floor_index, building_seed * 7.0));
                vec3 reflected = vec3(view_direction.x, abs(view_direction.y) + 0.05, view_direction.z);
                color = vec3(0.04, 0.07, 0.16) + sky_color(normalize(reflected), sun_direction) * 0.42;
                if (floor_pick > 1.0 - 0.55 * lit_window_share && lit_pick > 0.15) { color = mix(vec3(0.75, 0.88, 1.0), vec3(1.0, 0.8, 0.95), hue_pick) * (0.55 + 0.3 * lit_pick); self_lit = true; }
                if (cell_x < 0.07 || cell_x > 0.93) color *= 0.4;
            } else if (is_style(style, STYLE_GOTHIC)) {
                // stained glass
                float pane_pick = hash(floor(vec2(along / 0.35, height / 0.35)));
                vec3 pane = pane_pick < 0.3 ? vec3(0.25, 0.35, 1.0) : (pane_pick < 0.55 ? vec3(1.0, 0.25, 0.3) : (pane_pick < 0.8 ? vec3(1.0, 0.75, 0.3) : vec3(0.4, 0.9, 0.6)));
                color = pane * mix(0.32, 0.55, city_lights);
                if (fract(along / 0.35) < 0.08 || fract(height / 0.35) < 0.08) color *= 0.3;
                self_lit = true;
            } else if (is_style(style, STYLE_STOREFRONT)) {
                color = mix(vec3(1.0, 0.85, 0.6), vec3(1.0, 0.6, 0.85), hue_pick) * (0.7 + 0.3 * lit_pick);  // shop window
                if (cell_x < 0.06 || cell_x > 0.94) color *= 0.35;
                self_lit = true;
            } else if (lit_pick > 1.0 - (style < STYLE_HOUSE + 0.5 ? 0.4 : 0.5) * lit_window_share) {
                // lit window: mostly warm, some neon-coloured
                vec3 light = hue_pick < 0.55 ? vec3(1.0, 0.74, 0.42) : (hue_pick < 0.72 ? vec3(1.0, 0.36, 0.78) : (hue_pick < 0.88 ? vec3(0.35, 0.90, 1.0) : vec3(0.72, 0.50, 1.0)));
                color = light * (0.65 + 0.45 * lit_pick);
                if (style > STYLE_TIMBER + 0.5 && fract(along / 0.9) < 0.08) color *= 0.5;   // ribbon mullions
                self_lit = true;
            } else {
                // dark glass reflecting the sky
                vec3 reflected = vec3(view_direction.x, abs(view_direction.y) + 0.05, view_direction.z);
                color = vec3(0.05, 0.04, 0.12) + sky_color(normalize(reflected), sun_direction) * mix(0.22, 0.42, daylight) * (0.6 + lit_pick);
            }
        } else if (style < STYLE_PREFAB + 0.5 && cell_y > window_rect.z - 0.04 && cell_y < window_rect.z && cell_x > window_rect.x - 0.02 && cell_x < window_rect.y + 0.02) {
            color = color * 0.7;                                                   // sills
        } else if (is_style(style, STYLE_BRICK) && cell_y > window_rect.w && cell_y < window_rect.w + 0.05 && cell_x > window_rect.x - 0.03 && cell_x < window_rect.y + 0.03) {
            color = vec3(0.85, 0.82, 0.78) * 0.7;                                  // light lintels on brick
        }

        // shop-front neon signs above the ground floor (street-facing facades only)
        float sign_fraction = fract(along / SHOP_SIGN_WIDTH);
        if (shop && floor_index < 0.5 && floor_fraction > 0.80 && floor_fraction < 0.93 && sign_fraction > 0.12 && sign_fraction < 0.88) {
            float sign_index = floor(along / SHOP_SIGN_WIDTH);
            float sign_pick = hash(vec2(sign_index, building_seed * 31.0));
            if (sign_pick > 0.45) {
                color = neon_color(hash(vec2(sign_index * 1.3, building_seed)));
                self_lit = true;
            }
        }
    }

    if (is_road || is_water) {
        float time = sun.w;
        vec3 reflected = vec3(view_direction.x, -view_direction.y, view_direction.z);
        if (is_water) {
            reflected.x += 0.025 * sin(v_world.z * 0.9 + time * 1.7) + 0.015 * sin(v_world.x * 1.7 - time * 2.3);
            reflected.z += 0.025 * sin(v_world.x * 0.8 + time * 1.3);
        }
        // puddles on wet streets
        float puddle = 0.0;
        if (is_road && weather.y > 0.3) {
            float puddle_noise = value_noise_smooth(ground_position / 3.5, pixel_footprint / 3.5) * 0.7 + value_noise_smooth(ground_position / 1.1 + 5.0, pixel_footprint / 1.1) * 0.3;
            puddle = smoothstep(0.64, 0.70, puddle_noise) * smoothstep(0.3, 0.8, weather.y) * (1.0 - snow_cover);
        }
        // raindrops ring the water and the puddles
        if (storm.x > 0.01 && view_distance < 45.0) {
            reflected.xz += ripples(ground_position, time) * storm.x * (1.0 - smoothstep(20.0, 45.0, view_distance)) * (is_water ? 1.0 : puddle);
        }
        reflected.y = max(reflected.y, 0.005);
        float facing = clamp(-view_direction.y, 0.0, 1.0);
        float fresnel = 0.04 + 0.96 * pow(1.0 - facing, 5.0);
        vec3 reflection = sky_color(normalize(reflected), sun_direction);
        if (is_water) {
            color = mix(mix(vec3(0.03, 0.06, 0.16), vec3(0.04, 0.32, 0.44), daylight), reflection, 0.25 + 0.7 * fresnel);
            // lakes and rivers freeze over in a hard frost (the sea does not, surface.y), and snow lies on the ice
            if (storm.z > 0.0 && surface.y < 0.5) {
                float floes = value_noise_smooth(ground_position / 23.0, pixel_footprint / 23.0) * 0.6 + value_noise_smooth(ground_position / 5.0 + 17.0, pixel_footprint / 5.0) * 0.4;
                float ice = smoothstep(floes - 0.06, floes + 0.06, storm.z * 1.15 - 0.08);
                float snow_on_ice = smoothstep(floes - 0.15, floes + 0.15, weather.z * 1.2 - 0.1);
                vec3 ice_color = color_grade(mix(vec3(0.55, 0.68, 0.80), vec3(0.84, 0.87, 0.95), snow_on_ice) * 0.81) + reflection * 0.12 * (1.0 - snow_on_ice);
                color = mix(color, ice_color, ice);
            }
        } else {
            // dry streets keep some of the neon wet look, wet ones mirror the sky (not under snow)
            color = mix(color, reflection * 0.85, fresnel * mix(0.75, 0.45, daylight) * mix(0.6, 1.0, weather.y) * (1.0 - snow_cover));
            color = mix(color, reflection * 0.8, puddle * (0.3 + 0.5 * fresnel));
        }
    }

    if (indoor) {
        color = mix(color, INDOOR_HAZE, INDOOR_HAZE_SHARE * smoothstep(INDOOR_HAZE_START, INDOOR_HAZE_END, view_distance));
    }
    gl_FragColor = vec4(mix(color, fog_color, self_lit ? fog_amount * 0.85 : fog_amount), 1.0);
}
