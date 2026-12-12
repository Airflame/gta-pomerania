// The sky behind the scene: the colour gradient, stars and the Milky Way, cloud streaks, the retro
// sun, the moon, the cloud layer and lightning.

varying highp vec2 v_screen;
uniform highp mat4 inverse_view_projection;
// xyz: camera position, w: where the fog ends
uniform highp vec4 camera;
// xyz: direction towards the sun, w: seconds (for animations)
uniform highp vec4 sun;
// x: ground height under the camera
uniform highp vec4 camera_ground;
// xy: drift of the cloud layer, z: how dark the clouds are underneath
uniform highp vec4 clouds;
// x: azimuth of the lightning bolt, y: its random seed, z: the bolt, w: the flash
uniform highp vec4 lightning;

// latitude of Koszalin, 54.19 N (radians)
const float LATITUDE = 0.9458;
// height of the cloud layer above sea level, m
const float CLOUD_BASE = 1500.0;
// angular radius of the moon's disc, radians
const float MOON_RADIUS = 0.05;
// how high a lightning bolt reaches above the horizon (sine of the angle)
const float BOLT_TOP = 0.3;
const float PI = 3.14159;
const float TWO_PI = 6.28318;

float hash(vec2 point) {
    return fract(sin(dot(point, vec2(12.9898, 78.233))) * 43758.5453);
}

float value_noise(vec2 point) {
    vec2 cell = floor(point);
    vec2 offset = fract(point);
    offset = offset * offset * (3.0 - 2.0 * offset);
    return mix(mix(hash(cell), hash(cell + vec2(1.0, 0.0)), offset.x), mix(hash(cell + vec2(0.0, 1.0)), hash(cell + vec2(1.0, 1.0)), offset.x), offset.y);
}

// Fractal noise for the clouds, about 0..1.
float fractal_noise(vec2 point) {
    float sum = 0.0;
    float amplitude = 0.5;
    for (int octave = 0; octave < 5; octave++) {
        sum += amplitude * value_noise(point);
        point = point * 2.07 + vec2(13.1, 7.7);
        amplitude *= 0.5;
    }
    // (the sum of the amplitudes)
    return sum / 0.96875;
}

float hash_3d(vec3 point) {
    return fract(sin(dot(point, vec3(127.1, 311.7, 74.7))) * 43758.5453);
}

float value_noise_3d(vec3 point) {
    vec3 cell = floor(point);
    vec3 offset = fract(point);
    offset = offset * offset * (3.0 - 2.0 * offset);
    return mix(mix(mix(hash_3d(cell), hash_3d(cell + vec3(1.0, 0.0, 0.0)), offset.x),
                   mix(hash_3d(cell + vec3(0.0, 1.0, 0.0)), hash_3d(cell + vec3(1.0, 1.0, 0.0)), offset.x), offset.y),
               mix(mix(hash_3d(cell + vec3(0.0, 0.0, 1.0)), hash_3d(cell + vec3(1.0, 0.0, 1.0)), offset.x),
                   mix(hash_3d(cell + vec3(0.0, 1.0, 1.0)), hash_3d(cell + vec3(1.0, 1.0, 1.0)), offset.x), offset.y), offset.z);
}

// Star colour from a random number: mostly white and blue-white, some warm, a few pink.
vec3 star_color(float pick) {
    if (pick < 0.35) return vec3(0.74, 0.84, 1.0);
    if (pick < 0.75) return vec3(1.0, 0.97, 0.94);
    if (pick < 0.92) return vec3(1.0, 0.80, 0.60);
    return vec3(1.0, 0.66, 0.88);
}

// One layer of stars on the celestial sphere (direction `celestial`). The sphere is split into a
// cube-sphere grid with `cells` cells across each half face; a cell holds a star with probability
// `density`, placed away from the cell edges. `pixel_angle` is the angular size of a pixel, so
// stars keep their size on screen. `glint` adds a halo and four-point spikes to the brightest.
vec3 star_layer(vec3 celestial, float cells, float density, float seed, float pixel_angle, float min_brightness, float max_brightness,
                float size, float glint, float time, float twinkle) {
    vec3 magnitude = abs(celestial);
    vec3 axis_u;
    vec3 axis_v;
    vec3 face_normal;
    vec2 face_uv;
    if (magnitude.x >= magnitude.y && magnitude.x >= magnitude.z) {
        face_normal = vec3(sign(celestial.x), 0.0, 0.0); axis_u = vec3(0.0, 1.0, 0.0); axis_v = vec3(0.0, 0.0, 1.0); face_uv = celestial.yz / magnitude.x;
    } else if (magnitude.y >= magnitude.z) {
        face_normal = vec3(0.0, sign(celestial.y), 0.0); axis_u = vec3(1.0, 0.0, 0.0); axis_v = vec3(0.0, 0.0, 1.0); face_uv = celestial.xz / magnitude.y;
    } else {
        face_normal = vec3(0.0, 0.0, sign(celestial.z)); axis_u = vec3(1.0, 0.0, 0.0); axis_v = vec3(0.0, 1.0, 0.0); face_uv = celestial.xy / magnitude.z;
    }
    vec2 cell = floor(face_uv * cells);
    vec2 cell_seed = cell + vec2(dot(face_normal, vec3(1.0, 3.0, 9.0)) * 97.0 + seed);
    if (hash(cell_seed) > density) return vec3(0.0);
    float random_u = hash(cell_seed + 13.7);
    float random_v = hash(cell_seed + 29.1);
    float random_brightness = hash(cell_seed + 47.3);
    vec2 star_uv = (cell + 0.25 + 0.5 * vec2(random_u, random_v)) / cells;
    vec3 star = normalize(star_uv.x * axis_u + star_uv.y * axis_v + face_normal);
    vec3 offset = celestial - star;
    float angle = length(offset);
    float brightness = mix(min_brightness, max_brightness, random_brightness * random_brightness * random_brightness);
    float radius = pixel_angle * size * (0.8 + 0.5 * random_brightness);
    float light = exp(-angle * angle / (radius * radius));
    if (glint > 0.0) {
        float glint_strength = glint * random_brightness;
        light += glint_strength * 0.22 * exp(-angle / (pixel_angle * 3.5));
        float across_u = abs(dot(offset, axis_u)) / pixel_angle;
        float across_v = abs(dot(offset, axis_v)) / pixel_angle;
        light += glint_strength * 0.5 * (exp(-across_u * 1.6 - across_v * 0.22) + exp(-across_v * 1.6 - across_u * 0.22));
    }
    float twinkle_factor = 1.0 + twinkle * sin(time * (2.0 + 3.0 * random_u) + random_v * 60.0);
    return star_color(hash(cell_seed + 71.9)) * brightness * light * twinkle_factor;
}

void main() {
    vec4 far_point = inverse_view_projection * vec4(v_screen, 1.0, 1.0);
    vec3 direction = normalize(far_point.xyz / far_point.w - camera.xyz);
    vec3 sun_direction = normalize(sun.xyz);
    float time = sun.w;
    // elevation above the lowered horizon (see horizon_dip; camera.w is the fog distance)
    float dip = horizon_dip(camera.y - camera_ground.x, camera.w);
    float elevation = direction.y + dip;
    vec3 color = haze_color(direction, dip, sun_direction);
    float daylight = light_levels.z;
    float night = moon.w;
    // angular size of a pixel
#ifdef HAS_DERIVATIVES
    float pixel_angle = max(max(length(dFdx(direction)), length(dFdy(direction))), 1e-4);
#else
    float pixel_angle = 0.0012;
#endif

    // Stars and the Milky Way. They sit on a celestial sphere that turns about the pole with the
    // sun's hour angle, so the night sky wheels around Polaris as the hours pass.
    if (elevation > 0.0 && light_levels.y > 0.0) {
        vec3 pole = vec3(0.0, sin(LATITUDE), -cos(LATITUDE));
        vec3 celestial_x = normalize(sun_direction - dot(sun_direction, pole) * pole);
        vec3 celestial_y = cross(pole, celestial_x);
        vec3 celestial = vec3(dot(direction, celestial_x), dot(direction, celestial_y), dot(direction, pole));

        // fainter towards the horizon (thicker air) and against the brighter city glow
        float luminance = dot(color, vec3(0.30, 0.55, 0.15));
        float visibility = light_levels.y * smoothstep(0.0, 0.08, elevation) * mix(0.45, 1.0, smoothstep(0.02, 0.4, elevation))
                         * (1.0 - smoothstep(0.06, 0.40, luminance));
        float twinkle = mix(0.55, 0.15, smoothstep(0.0, 0.5, elevation));

        // the Milky Way: a soft, mottled violet band with a dark rift, richer in faint stars
        vec3 galactic_pole = normalize(vec3(0.87, 0.20, 0.454));
        float galactic_latitude = dot(celestial, galactic_pole);
        float band = exp(-galactic_latitude * galactic_latitude / 0.03) + 0.35 * exp(-galactic_latitude * galactic_latitude / 0.14);
        float milky_way = 0.0;
        if (band > 0.02) {
            float mottling = value_noise_3d(celestial * 3.0) * 0.55 + value_noise_3d(celestial * 7.0) * 0.30 + value_noise_3d(celestial * 17.0) * 0.15;
            float rift = smoothstep(0.45, 0.75, value_noise_3d(celestial * 5.0 + 11.0)) * exp(-galactic_latitude * galactic_latitude / 0.006);
            milky_way = band * smoothstep(0.25, 0.85, mottling) * (1.0 - 0.7 * rift);
            color += vec3(0.42, 0.34, 0.78) * milky_way * 0.17 * visibility;
        }

        vec3 stars = star_layer(celestial, 90.0, 0.30 + 0.45 * milky_way, 0.0, pixel_angle, 0.10, 0.45, 0.85, 0.0, time, twinkle)
                   + star_layer(celestial, 32.0, 0.28, 101.0, pixel_angle, 0.35, 1.00, 1.00, 0.0, time, twinkle)
                   + star_layer(celestial, 9.0, 0.30, 233.0, pixel_angle, 0.80, 1.40, 1.15, 1.0, time, twinkle);
        // Polaris, almost still above the north
        float from_polaris = length(direction - pole);
        stars += vec3(1.0, 0.95, 0.88) * (exp(-from_polaris * from_polaris / (pixel_angle * pixel_angle * 1.6)) + 0.18 * exp(-from_polaris / (pixel_angle * 3.5)));
        color += stars * visibility;
    }

    // long cloud streaks above the horizon: pink/orange at dusk, white by day, dark violet at night
    if (elevation > 0.0) {
        float wave = sin(elevation * 140.0 + sin(atan(direction.z, direction.x) * 7.0 + time * 0.02) * 2.2);
        float streak = smoothstep(0.55, 1.0, wave) * smoothstep(0.02, 0.06, elevation) * (1.0 - smoothstep(0.08, 0.20, elevation));
        vec2 view_heading = normalize(direction.xz + HEADING_EPSILON);
        float towards_sun = max(dot(view_heading, normalize(sun_direction.xz + HEADING_EPSILON)), 0.0);
        vec3 shaded_color = mix(vec3(0.55, 0.12, 0.45), vec3(0.98, 0.88, 0.96), daylight);
        vec3 lit_color = mix(vec3(1.0, 0.62, 0.40), vec3(1.0, 0.98, 0.95), daylight);
        vec3 streak_color = mix(mix(shaded_color, lit_color, pow(towards_sun, 3.0)), vec3(0.30, 0.07, 0.30), night);
        color = mix(color, streak_color, streak * mix(0.55, 0.7, daylight) * (1.0 - weather.x) * (1.0 - weather.w));
    }

    // big retro sun with horizontal cut-outs in its lower half (on the horizon only);
    // by day a smaller, paler disc
    float sun_angle = acos(clamp(dot(direction, sun_direction), -1.0, 1.0));
    float sun_radius = mix(0.11, 0.065, daylight);
    if (sun_angle < sun_radius) {
        float height_on_disc = (direction.y - sun_direction.y) / sun_radius;   // -1 bottom .. 1 top
        vec3 disc_color = mix(vec3(1.0, 0.25, 0.55), vec3(1.0, 0.88, 0.35), clamp(height_on_disc * 0.5 + 0.6, 0.0, 1.0));
        disc_color = mix(disc_color, vec3(1.0, 0.97, 0.86), daylight);
        float cut = 1.0;
        float stripe_strength = 1.0 - smoothstep(0.12, 0.35, sun_direction.y);
        if (height_on_disc < 0.15 && stripe_strength > 0.0) {
            float cut_depth = (0.15 - height_on_disc) / 1.15;
            float stripe = fract(height_on_disc * 7.0);
            cut = step(cut_depth * 0.55 * stripe_strength, stripe);
        }
        float edge = smoothstep(sun_radius, sun_radius - 0.004, sun_angle);
        color = mix(color, disc_color, edge * cut);
    }
    color += mix(vec3(1.0, 0.35, 0.45), vec3(1.0, 0.85, 0.70), daylight) * exp(-sun_angle * 9.0) * 0.35 * (1.0 - night);

    // full moon opposite the sun: a pale lavender-cyan disc with a soft halo
    if (light_levels.w > 0.0) {
        vec3 moon_direction = normalize(moon.xyz);
        float moon_angle = acos(clamp(dot(direction, moon_direction), -1.0, 1.0));
        if (moon_angle < MOON_RADIUS) {
            vec3 right = normalize(cross(moon_direction, vec3(0.0, 1.0, 0.0)));
            vec3 up = cross(right, moon_direction);
            vec2 on_disc = vec2(dot(direction, right), dot(direction, up)) / MOON_RADIUS;
            vec3 moon_color = mix(vec3(0.62, 0.84, 1.0), vec3(1.0, 0.80, 0.96), clamp(on_disc.y * 0.5 + 0.5, 0.0, 1.0));
            float craters = smoothstep(0.30, 0.22, length(on_disc - vec2(-0.30, 0.25)))
                          + smoothstep(0.20, 0.13, length(on_disc - vec2(0.35, -0.20)))
                          + smoothstep(0.16, 0.10, length(on_disc - vec2(-0.05, -0.48)))
                          + smoothstep(0.12, 0.07, length(on_disc - vec2(0.42, 0.40)));
            moon_color *= 1.0 - 0.2 * clamp(craters, 0.0, 1.0);
            float edge = smoothstep(MOON_RADIUS, MOON_RADIUS - 0.003, moon_angle);
            color = mix(color, moon_color, edge * light_levels.w);
        }
        color += vec3(0.55, 0.45, 1.0) * exp(-moon_angle * 12.0) * 0.28 * light_levels.w;
    }

    // a lightning flash brightens what is left of the open sky
    color += vec3(0.25, 0.25, 0.40) * lightning.w * 0.5;

    // A layer of cloud CLOUD_BASE up, drifting with the wind: scattered in fair weather, a blanket
    // when it rains (see `weather`). It passes over the sun, the moon and the stars.
    float cover = weather.x * (1.0 - 0.85 * weather.w);
    if (elevation > 0.0 && cover > 0.004) {
        // along the view ray to the cloud base (meeting the lowered horizon, like the haze)
        float distance_to_clouds = max(CLOUD_BASE - camera.y, 200.0) / max(elevation, 0.003);
        float pattern = fractal_noise((camera.xz + direction.xz * distance_to_clouds + clouds.xy) / 2400.0);
        // far off the pattern is too fine to show: it evens out into a sheet
        pattern = mix(pattern, 0.5, smoothstep(6000.0, 30000.0, distance_to_clouds) * 0.7);
        float threshold = 1.0 - cover;
        float density = max(smoothstep(threshold - 0.10, threshold + 0.16, pattern), smoothstep(0.85, 1.0, cover));
        float thickness = clamp((pattern - threshold) * 2.2 + cover * 0.4, 0.0, 1.0);
        vec2 view_heading = normalize(direction.xz + HEADING_EPSILON);
        float towards_sun = max(dot(view_heading, normalize(sun_direction.xz + HEADING_EPSILON)), 0.0);
        // white by day, pink and gold at dusk, lit from below by the city at night; rain clouds
        // are dark underneath
        vec3 lit_color = mix(mix(sky_horizon.rgb * 1.05 + 0.08, vec3(0.97, 0.96, 1.0), daylight), sky_horizon.rgb * 0.85, night);
        lit_color += sun_glow.rgb * pow(towards_sun, 4.0) * (1.0 - night);
        vec3 cloud_color = mix(lit_color, lit_color * mix(0.80, 0.42, clouds.z) * vec3(0.94, 0.93, 1.05), thickness);
        // the sun behind thin cloud lights up its edges
        cloud_color += mix(vec3(1.0, 0.62, 0.42), vec3(1.0, 0.96, 0.88), daylight) * pow(max(dot(direction, sun_direction), 0.0), 10.0) * (1.0 - thickness) * (1.0 - night) * 0.9;
        // lightning lights the clouds from within
        cloud_color += vec3(0.70, 0.70, 0.95) * lightning.w * (0.35 + 0.65 * thickness);
        // towards the horizon the clouds thin into the haze
        color = mix(color, cloud_color, density * exp(-distance_to_clouds / 40000.0) * smoothstep(0.0, 0.03, elevation));
    }

    // a lightning bolt from the cloud base down to the horizon, with a fork
    if (lightning.z > 0.0 && elevation > 0.0 && elevation < BOLT_TOP) {
        float from_bolt = mod(atan(direction.z, direction.x) - lightning.x + PI, TWO_PI) - PI;
        if (abs(from_bolt) < 0.25) {
            float down_the_bolt = elevation / BOLT_TOP;
            float wiggle = (value_noise(vec2(down_the_bolt * 7.0, lightning.y)) - 0.5) * 0.07 + (value_noise(vec2(down_the_bolt * 29.0, lightning.y + 5.0)) - 0.5) * 0.02;
            float from_core = abs(from_bolt - wiggle);
            float fork = 0.4 + 0.3 * fract(lightning.y * 0.37);
            float from_fork = down_the_bolt < fork ? abs(from_bolt - wiggle - (fork - down_the_bolt) * (fract(lightning.y) > 0.5 ? 0.3 : -0.3) - (value_noise(vec2(down_the_bolt * 23.0, lightning.y + 9.0)) - 0.5) * 0.02) : 1.0;
            float core = exp(-from_core / (pixel_angle * 1.3)) + 0.6 * exp(-from_fork / pixel_angle);
            float halo = exp(-min(from_core, from_fork) / 0.015);
            color += vec3(0.85, 0.82, 1.0) * (core * 1.4 + halo * 0.35) * lightning.z * smoothstep(0.0, 0.1, 1.0 - down_the_bolt);
        }
    }

    // below the horizon: city haze
    if (elevation < 0.0) {
        color = haze_color(direction, dip, sun_direction);
    }
    gl_FragColor = vec4(color, 1.0);
}
