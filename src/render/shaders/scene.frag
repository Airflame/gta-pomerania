// The scene: baked and time-of-day lighting, the colour grade, sky-coloured fog, the weather on
// the ground (the seasons and the ground covers are in nature.glsl and paving.glsl, the facades and
// the roofs in facades.glsl), reflective wet asphalt and water,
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
// x: ground height under the camera, z: 1 for vehicles
uniform highp vec4 surface;

// Material codes (see `MATERIAL_*` in mesh.rs) and half the gap between two of them.
const float MATERIAL_WATER = 32.0;
const float MATERIAL_WET = 64.0;
const float MATERIAL_ADDITIVE = 96.0;
const float MATERIAL_POOL = 112.0;
const float MATERIAL_GLOW = 128.0;
const float MATERIAL_GLASS = 144.0;
const float MATERIAL_LEAF = 160.0;
const float MATERIAL_POOL_TINT = 176.0;
const float MATERIAL_ADDITIVE_TINT = 192.0;
const float MATERIAL_ADDITIVE_INDOOR = 208.0;
const float MATERIAL_INDOOR = 224.0;
const float MATERIAL_TOLERANCE = 8.0;

// Interiors: a soft lilac-pink grade, and a pastel haze that thickens with the distance (between
// these, up to this share).
const vec3 INDOOR_GRADE = vec3(1.02, 0.97, 1.04);
// Indoors the ceiling lights near the camera make up this share of the light (the rest is
// even: the light of all the others).
const float INDOOR_LAMPLIGHT = 0.2;
const vec3 INDOOR_HAZE = vec3(1.0, 0.80, 0.93);
const float INDOOR_HAZE_START = 12.0;
const float INDOOR_HAZE_END = 150.0;
const float INDOOR_HAZE_SHARE = 0.42;
// Inside vehicles the sun shines in through the windows: up to this much brighter where it falls.
const float INDOOR_SUNLIGHT = 0.75;

// Window glass: how much of the sky it mirrors seen straight on, and at a glancing angle.
const float GLASS_REFLECTION = 0.07;
const float GLASS_GLANCING_REFLECTION = 0.75;

// The ground under water (see `UNDER_WATER` in nature.glsl): wet, darker by this share; light rippling over it (caustics) in the
// shallows, this bright, fading out by this depth (m), in patterns this big (m).
const float WET_BED_DARKENING = 0.22;
const float CAUSTICS = 0.9;
const float CAUSTICS_DEPTH = 5.0;
const float CAUSTICS_SIZE = 2.4;

// The baked light of the mesh colours (see `BAKED_LIGHT_DIRECTION`, `BAKED_AMBIENT` and
// `BAKED_DIFFUSE` in mesh.rs).
const vec3 BAKED_LIGHT = vec3(-0.7822, 0.5215, -0.3410);
const float BAKED_AMBIENT = 0.52;
const float BAKED_DIFFUSE = 0.55;
// The lamps light a face as if it were this much brighter than its colour: a little sheen, so
// that their colours show on dark asphalt too.
const float LIGHT_SHEEN = 0.1;
// A puddle glints with the lamps this many times more than the street round it.
const float PUDDLE_GLINT = 2.5;
// In a shadow of the key light the ambient light is weaker by up to this share.
const float SHADOW_AMBIENT_LOSS = 0.3;

bool is_material(float material, float code) {
    return abs(material - code) < MATERIAL_TOLERANCE;
}

// Light focused by the ripples on the water onto the ground under it: bright where two layers of
// drifting noise cross, 0..1 (fading to its mean where a pixel, `footprint` wide, covers much of
// a pattern).
float caustics(vec2 point, float time, float footprint) {
    vec2 scaled = point / CAUSTICS_SIZE;
    float first = value_noise(scaled + vec2(0.40, 0.25) * time);
    float second = value_noise(scaled * 1.3 + vec2(-0.30, 0.35) * time + 5.0);
    float lines = pow(clamp(1.0 - abs(first - second) * 4.0, 0.0, 1.0), 4.0);
    return mix(lines, 0.12, smoothstep(0.3, 0.9, footprint / CAUSTICS_SIZE));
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
    bool pool = is_material(material, MATERIAL_POOL) || is_material(material, MATERIAL_POOL_TINT);
    bool tinted_light = is_material(material, MATERIAL_ADDITIVE_TINT) || is_material(material, MATERIAL_POOL_TINT);
    bool additive = is_material(material, MATERIAL_ADDITIVE) || tinted_light || additive_indoor || pool;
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
        float lights_on = tinted_light ? mix(0.35, 1.0, city_lights) : (additive_indoor ? 1.0 : city_lights);
        // fade light pools out early: at grazing angles far away they turn into streaks
        float shown = 1.0 - smoothstep(90.0, 380.0, view_distance);
#ifdef HAS_DERIVATIVES
        // near the camera the lights themselves light the scene instead
        if (pool) shown *= smoothstep(lights.z, lights.w, view_distance);
#endif
        gl_FragColor = vec4(v_color * lights_on * shown, 1.0);
        return;
    }

    if (is_material(material, MATERIAL_GLASS)) {
        float mirrored = GLASS_REFLECTION;
        vec3 reflected = view_direction;
#ifdef HAS_DERIVATIVES
        vec3 pane = normalize(cross(dFdx(v_from_camera), dFdy(v_from_camera)));
        reflected = reflect(view_direction, pane);
        mirrored = mix(GLASS_REFLECTION, GLASS_GLANCING_REFLECTION, pow(1.0 - abs(dot(view_direction, pane)), 4.0));
#endif
        // (below the horizon it mirrors the ground, about as bright as the sky just over it)
        reflected.y = max(abs(reflected.y), 0.02);
        gl_FragColor = vec4(v_color * sky_color(normalize(reflected), sun_direction) * mirrored * (1.0 - fog_amount), 1.0);
        return;
    }

    vec3 color = v_color;
    vec2 ground_position = v_world.xz;
#ifdef HAS_DERIVATIVES
    // face normal (world space) from screen-space derivatives, and how much ground a pixel covers
    vec3 normal = normalize(cross(dFdx(v_from_camera), dFdy(v_from_camera)));
    if (dot(normal, v_from_camera) > 0.0) normal = -normal;
    float pixel_footprint = length(fwidth(ground_position));
    // and how much of any surface
    float surface_footprint = length(fwidth(v_from_camera));
#else
    // without derivatives only the ground layers are known to face up
    vec3 normal = v_uv.y < GROUND_LAYER_BELOW ? vec3(0.0, 1.0, 0.0) : vec3(0.0);
    float pixel_footprint = view_distance * 0.0025 / max(abs(view_direction.y), 0.05);
    float surface_footprint = view_distance * 0.0025;
#endif
    // the baked face shading of the mesh colour and the time of day's relight of it
    float baked = 1.0;
    float relit = 1.0;
    // the share of the key light that reaches the point (0 in a shadow)
    float key_lit = 1.0;
#ifdef HAS_DERIVATIVES
    if (!self_lit && !indoor) {
        // Relight by the time of day. Mesh colours carry face shading baked for a fixed light
        // (`BAKED_LIGHT_DIRECTION` in mesh.rs, in model space); the baked factor is divided out
        // and the current key light applied. Horizontal surfaces keep their brightness (the grade
        // handles overall exposure).
        // Faces turned to the key light lose its share where something stands in its way.
        vec3 model_normal = vec3(dot(model[0].xyz, normal), dot(model[1].xyz, normal), dot(model[2].xyz, normal));
        baked = BAKED_AMBIENT + BAKED_DIFFUSE * max(dot(model_normal, BAKED_LIGHT), 0.0);
        float diffuse = BAKED_DIFFUSE * key_light.w;
        float facing_key = max(dot(normal, key_light.xyz), 0.0);
        key_lit = facing_key > 0.0 ? key_light_reaching(v_from_camera, normal, facing_key, view_distance, v_uv.y < GROUND_LAYER_BELOW) : 1.0;
        // a shadow also keeps out the light the sunlit ground round it throws back
        float ambient = BAKED_AMBIENT * (1.0 - SHADOW_AMBIENT_LOSS * key_light.w * (1.0 - key_lit));
        float current = (ambient + diffuse * facing_key * key_lit) / (BAKED_AMBIENT + diffuse * max(key_light.y, 0.0)) * (BAKED_AMBIENT + BAKED_DIFFUSE * BAKED_LIGHT.y);
        relit = clamp(current / baked, 0.4, 1.8);
    }
#endif

    // the seasons and the ground covers: tree crowns, grass and fields change colour through the
    // year, and each kind of ground has a pattern of its own (see nature.glsl)
    bool is_ground = v_uv.y < GROUND_LAYER_BELOW && !self_lit && !is_water;
    if (is_leaf) {
        color = foliage_color(color, floor(v_uv.x), fract(v_uv.x)) * crown_texture(v_world, floor(v_uv.x), surface_footprint);
    } else if (is_ground) {
        color = ground_color(color, v_uv, ground_position, pixel_footprint, view_distance, view_direction, sun_direction);
    } else if (v_uv.y >= SURFACE_V_STRIDE) {
        float surface_code = floor(v_uv.y / SURFACE_V_STRIDE);
        color = surface_color(color, surface_code, vec2(v_uv.x, v_uv.y - (surface_code + 0.5) * SURFACE_V_STRIDE), surface_footprint);
    }

    // the ground under water (from the shore, where it turns wet, out)
    float submerged = v_uv.y < BARE_GROUND && v_uv.y > GROUND_COVERS_BELOW ? clamp((BARE_GROUND - v_uv.y) / (BARE_GROUND - UNDER_WATER), 0.0, 1.0) : 0.0;

    // snow lies on what faces up (crowns catch it on their slopes): in patches while it is thin,
    // cleared from the streets to grey slush at the sides; not on vehicles (surface.z), nor under water
    bool outdoors = surface.z < 0.5 && !indoor;
    float snow_cover = 0.0;
    if (weather.z > 0.0 && outdoors && !self_lit && !is_water) {
        float faces_up = is_leaf ? smoothstep(0.1, 0.5, normal.y) : smoothstep(0.55, 0.85, normal.y);
        if (faces_up > 0.0) {
            float patches = value_noise_smooth(ground_position / 7.0, pixel_footprint / 7.0) * 0.65 + value_noise_smooth(ground_position / 1.9 + 31.0, pixel_footprint / 1.9) * 0.35;
            float cover = weather.z * (is_road ? 0.55 : 1.0);
            snow_cover = faces_up * smoothstep(patches - 0.1, patches + 0.1, cover * 1.2 - 0.1) * (1.0 - submerged);
            vec3 snow_color = is_road ? vec3(0.62, 0.62, 0.68) : vec3(0.93, 0.95, 1.0);
            color = mix(color, snow_color * baked * (0.96 + 0.08 * patches), snow_cover);
        }
    }
    // rain darkens what it wets (the streets reflect instead, below)
    if (weather.y > 0.0 && outdoors && !self_lit && !is_water && !is_road) {
        color *= 1.0 - 0.25 * weather.y * smoothstep(0.5, 0.9, normal.y) * (1.0 - snow_cover) * (1.0 - submerged);
    }
    if (submerged > 0.0) {
        // wet, and lit by the ripples' caustics where the sun reaches down
        float sunlit = key_light.w * smoothstep(0.0, 0.15, sun_direction.y) * (1.0 - 0.8 * weather.x) * key_lit;
        float shallow = 1.0 - smoothstep(0.0, CAUSTICS_DEPTH, v_uv.x);
        color *= (1.0 - WET_BED_DARKENING * submerged) * (1.0 + CAUSTICS * caustics(ground_position, sun.w, pixel_footprint) * sunlit * shallow * submerged);
    }

    // the lamps and the headlights near the camera, and their glint on the streets and the water
    // (ungraded: they are lit in their own colours, on the colour of the surface without its baked
    // shading)
    vec3 glint = vec3(0.0);
    vec3 lamplit = vec3(0.0);
#ifdef HAS_DERIVATIVES
    if (lights.x > 0.0 && !self_lit) {
        float glossy = is_water ? GLINT_WET : (is_road ? mix(GLINT_DRY, GLINT_WET, weather.y) * (1.0 - snow_cover) : 0.0);
        lamplit = (color / baked + LIGHT_SHEEN) * lights_reaching(v_from_camera, normal, view_direction, glossy, indoor ? 0.0 : light_levels.z, glint);
    }
#endif
    if (indoor) {
        float sunlight = 0.0;
#ifdef HAS_DERIVATIVES
        float facing_sun = dot(normal, key_light.xyz);
        if (surface.z > 0.5 && facing_sun > 0.0) {
            sunlight = facing_sun * key_light_reaching(v_from_camera, normal, facing_sun, view_distance, false) * key_light.w * daylight;
        }
#endif
        color = color * INDOOR_GRADE * (1.0 - INDOOR_LAMPLIGHT) * (1.0 + INDOOR_SUNLIGHT * sunlight) + lamplit;
    } else if (!self_lit) {
        color = color_grade(color * relit) + lamplit;
    }
    if (v_uv.y >= 0.0 && v_uv.y < SURFACE_V_STRIDE) {
        // the light on the wall: what its colour (without the baked shading) has become
        vec3 light = color / max(v_color / baked, 0.03);
        bool glows;
        color = facade_color(color, light, v_uv, v_world, normal, view_direction, sun_direction, surface_footprint, glows);
        self_lit = self_lit || glows;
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
            // pools and fountains freeze over in a hard frost, and snow lies on the ice
            if (storm.z > 0.0) {
                float ice;
                vec3 ice_color = lake_ice(reflection, ground_position, pixel_footprint, ice);
                color = mix(color, ice_color, ice);
            }
        } else {
            // dry streets keep some of the neon wet look, wet ones mirror the sky (not under snow)
            color = mix(color, reflection * 0.85, fresnel * mix(0.75, 0.45, daylight) * mix(0.6, 1.0, weather.y) * (1.0 - snow_cover));
            color = mix(color, reflection * 0.8, puddle * (0.3 + 0.5 * fresnel));
            // a puddle mirrors the lamps rather than scattering their light
            glint *= 1.0 + PUDDLE_GLINT * puddle;
        }
    }

    color += glint;
    if (indoor) {
        color = mix(color, INDOOR_HAZE, INDOOR_HAZE_SHARE * smoothstep(INDOOR_HAZE_START, INDOOR_HAZE_END, view_distance));
    }
    gl_FragColor = vec4(mix(color, fog_color, self_lit ? fog_amount * 0.85 : fog_amount), 1.0);
}
