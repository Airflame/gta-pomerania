//! Day and night cycle: the sun and moon follow a real solar path over Koszalin through the year
//! (the declination comes from `season`), and the sky, colour grade and city lights blend
//! between four neon palettes (pastel Miami day, peach dawn, pink-orange dusk and violet night).

use crate::geometry::smoothstep;
use crate::render::Environment;
use macroquad::prelude::{Vec2, Vec3};
use std::f32::consts::TAU;

/// Game minutes per real second (a full day takes 24 real minutes).
pub const MINUTES_PER_SECOND: f32 = 1.0;
/// Extra speed while the fast-forward key is held (one game hour per second).
pub const FAST_FORWARD: f32 = 60.0;
/// The game starts this long before sunset (hours), for the classic neon-dusk look.
const START_BEFORE_SUNSET: f32 = 0.75;

/// Latitude of Koszalin, degrees north.
const LATITUDE: f32 = 54.19;
pub const HOURS_PER_DAY: f32 = 24.0;
pub const MINUTES_PER_HOUR: f32 = 60.0;
/// Solar noon, hours.
const NOON: f32 = 12.0;

// Heights of the sun (the sine of its elevation) at which the light of the day changes. On short
// days they shrink with the height the sun reaches at noon (see `sky`).
const DAYLIGHT_START: f32 = 0.08;
const DAYLIGHT_FULL: f32 = 0.5;
/// street lamps and windows start to switch off
const CITY_LIGHTS_FADE_START: f32 = 0.10;
const CITY_LIGHTS_OFF: f32 = 0.30;
const STARS_FADE_START: f32 = 0.08;
const STARS_GONE: f32 = 0.30;
// These do not shrink on short days:
/// full night (the sun well below the horizon)
const FULL_NIGHT: f32 = -0.22;
const NIGHT_START: f32 = -0.02;
/// the moon starts to show (it is opposite the sun, see `sky`)
const MOON_FADE_START: f32 = 0.2;

/// Height of the noon sun from which on the thresholds above apply as they are (early autumn).
const FULL_DAY_NOON_HEIGHT: f32 = 0.69;
/// The thresholds shrink at most to this fraction on the shortest days.
const SHORTEST_DAY_SCALE: f32 = 0.45;
/// How much weaker the face shading is by moonlight than by sunlight.
const MOONLIGHT_SHADING_LOSS: f32 = 0.55;
/// The key light is raised to at least this elevation (radians, ~29 degrees), so that walls
/// facing a low sun are lit rather than grazed.
const MIN_KEY_LIGHT_ELEVATION: f32 = 0.5;
/// The key light of the fixed dusk environment: the baked light (`BAKED_LIGHT_DIRECTION`,
/// normalized) at full strength, so the map keeps its baked shading.
const BAKED_KEY_LIGHT: [f32; 4] = [-0.7822, 0.5215, -0.3410, 1.0];

/// One mood of the sky and the scene.
#[derive(Clone, Copy)]
struct Palette {
    horizon: [f32; 3],
    low: [f32; 3],
    middle: [f32; 3],
    zenith: [f32; 3],
    /// glow hugging the horizon around the sun
    sun_glow: [f32; 3],
    /// strength of the halo right around the sun disc
    sun_halo: f32,
    /// colour grade: tint of dark and of bright surfaces, saturation
    shadow_tint: [f32; 3],
    highlight_tint: [f32; 3],
    saturation: f32,
}

/// The original neon dusk (sun on the horizon).
const DUSK: Palette = Palette {
    horizon: [1.00, 0.40, 0.42],
    low: [0.86, 0.20, 0.52],
    middle: [0.42, 0.10, 0.46],
    zenith: [0.07, 0.04, 0.20],
    sun_glow: [0.55, 0.2475, 0.066],
    sun_halo: 0.5,
    shadow_tint: [0.40, 0.30, 0.66],
    highlight_tint: [1.06, 0.70, 0.80],
    saturation: 1.3,
};

const DAWN: Palette = Palette {
    horizon: [1.00, 0.62, 0.52],
    low: [0.96, 0.46, 0.62],
    middle: [0.52, 0.38, 0.72],
    zenith: [0.12, 0.17, 0.42],
    sun_glow: [0.55, 0.36, 0.18],
    sun_halo: 0.5,
    shadow_tint: [0.42, 0.38, 0.72],
    highlight_tint: [1.06, 0.84, 0.86],
    saturation: 1.3,
};

/// Bright pastel day: turquoise sky with a pink haze on the horizon.
const DAY: Palette = Palette {
    horizon: [1.00, 0.82, 0.80],
    low: [0.74, 0.88, 0.98],
    middle: [0.34, 0.76, 0.98],
    zenith: [0.08, 0.44, 0.88],
    sun_glow: [0.22, 0.16, 0.10],
    sun_halo: 0.7,
    shadow_tint: [0.60, 0.56, 0.88],
    highlight_tint: [1.18, 1.03, 0.97],
    saturation: 1.4,
};

/// Violet night with a magenta light-pollution glow over the city.
const NIGHT: Palette = Palette {
    horizon: [0.46, 0.11, 0.42],
    low: [0.26, 0.06, 0.34],
    middle: [0.10, 0.03, 0.22],
    zenith: [0.015, 0.01, 0.06],
    sun_glow: [0.0, 0.0, 0.0],
    sun_halo: 0.0,
    shadow_tint: [0.20, 0.15, 0.42],
    highlight_tint: [0.56, 0.42, 0.80],
    saturation: 1.35,
};

fn mix_rgb(from: [f32; 3], to: [f32; 3], amount: f32) -> [f32; 3] {
    [from[0] + (to[0] - from[0]) * amount, from[1] + (to[1] - from[1]) * amount, from[2] + (to[2] - from[2]) * amount]
}

fn mix_palettes(from: &Palette, to: &Palette, amount: f32) -> Palette {
    Palette {
        horizon: mix_rgb(from.horizon, to.horizon, amount),
        low: mix_rgb(from.low, to.low, amount),
        middle: mix_rgb(from.middle, to.middle, amount),
        zenith: mix_rgb(from.zenith, to.zenith, amount),
        sun_glow: mix_rgb(from.sun_glow, to.sun_glow, amount),
        sun_halo: from.sun_halo + (to.sun_halo - from.sun_halo) * amount,
        shadow_tint: mix_rgb(from.shadow_tint, to.shadow_tint, amount),
        highlight_tint: mix_rgb(from.highlight_tint, to.highlight_tint, amount),
        saturation: from.saturation + (to.saturation - from.saturation) * amount,
    }
}

/// Direction towards the sun (x east, y up, z south) at a solar time in hours, on a day with the
/// solar declination `declination` (degrees).
pub fn sun_direction(hours: f32, declination: f32) -> Vec3 {
    let hour_angle = (hours - NOON) / HOURS_PER_DAY * TAU;
    let (latitude, declination) = (LATITUDE.to_radians(), declination.to_radians());
    let up = latitude.sin() * declination.sin() + latitude.cos() * declination.cos() * hour_angle.cos();
    let east = -declination.cos() * hour_angle.sin();
    let north = latitude.cos() * declination.sin() - latitude.sin() * declination.cos() * hour_angle.cos();
    Vec3::new(east, up, -north).normalize()
}

/// Solar time of sunset (the sun's centre on the horizon) on a day with this declination.
pub fn sunset(declination: f32) -> f32 {
    let (latitude, declination) = (LATITUDE.to_radians(), declination.to_radians());
    let sunset_hour_angle = (-latitude.tan() * declination.tan()).clamp(-1.0, 1.0).acos();
    NOON + sunset_hour_angle / TAU * HOURS_PER_DAY
}

/// The time of day the game starts at: a little before sunset.
pub fn start_hour(declination: f32) -> f32 {
    sunset(declination) - START_BEFORE_SUNSET
}

/// Sun direction and the shader environment for a time of day in hours, on a day with the solar
/// declination `declination` (degrees).
pub fn sky(hours: f32, declination: f32) -> (Vec3, Environment) {
    let hours = hours.rem_euclid(HOURS_PER_DAY);
    let sun = sun_direction(hours, declination);
    let sun_height = sun.y;
    // On short days the sun stays low: the day's light is reckoned against the height the sun
    // reaches at noon, so that a winter noon is day rather than a long golden hour (the eye gets
    // used to the low light). Days longer than early autumn's keep the thresholds as they are.
    let (latitude, declination) = (LATITUDE.to_radians(), declination.to_radians());
    let noon_height = (latitude - declination).cos();
    let day_scale = (noon_height / FULL_DAY_NOON_HEIGHT).clamp(SHORTEST_DAY_SCALE, 1.0);
    let daylight = smoothstep(DAYLIGHT_START * day_scale, DAYLIGHT_FULL * day_scale, sun_height);
    let night = 1.0 - smoothstep(FULL_NIGHT, NIGHT_START, sun_height);
    let golden_hour = if hours < NOON { &DAWN } else { &DUSK };
    let palette = mix_palettes(&mix_palettes(golden_hour, &DAY, daylight), &NIGHT, night);
    // street lamps and windows switch on as the sun gets low
    let city_lights = 1.0 - smoothstep(CITY_LIGHTS_FADE_START * day_scale, CITY_LIGHTS_OFF * day_scale, sun_height);
    let stars = 1.0 - smoothstep(STARS_FADE_START * day_scale, STARS_GONE * day_scale, sun_height);
    // full moon: opposite the sun
    let moon = -sun;
    let moon_visibility = (1.0 - smoothstep(0.0, MOON_FADE_START, sun_height)) * smoothstep(-0.05, 0.05, moon.y);
    // face shading: lit from the sun's side by day and the moon's by night (softer)
    let key_direction = (key_light(sun) * (1.0 - night) + key_light(moon) * night).normalize_or(Vec3::Y);
    let key_light = [key_direction.x, key_direction.y, key_direction.z, 1.0 - MOONLIGHT_SHADING_LOSS * night];
    let light_levels = [city_lights, stars, daylight, moon_visibility];
    // the shadows fade out while the key light swings from the sun over to the moon, and back
    let shadows = (1.0 - 2.0 * night).abs();
    (sun, to_environment(&palette, light_levels, [moon.x, moon.y, moon.z, night], key_light, shadows))
}

/// Light direction for face shading: the body's azimuth, raised to at least
/// `MIN_KEY_LIGHT_ELEVATION`.
fn key_light(direction: Vec3) -> Vec3 {
    let heading = Vec2::new(direction.x, direction.z).normalize_or(Vec2::NEG_X);
    let elevation = direction.y.clamp(-1.0, 1.0).asin().max(MIN_KEY_LIGHT_ELEVATION);
    Vec3::new(heading.x * elevation.cos(), elevation.sin(), heading.y * elevation.cos())
}

/// The fixed neon-dusk environment (used for the map, which should not change with the time).
pub fn dusk_environment() -> Environment {
    // city lights and stars on, no daylight, no moon
    let light_levels = [1.0, 1.0, 0.0, 0.0];
    let moon_below_horizon = [0.0, -1.0, 0.0, 0.0];
    to_environment(&DUSK, light_levels, moon_below_horizon, BAKED_KEY_LIGHT, 0.0)
}

/// The environment of a palette; `shadows`: how strongly the key light casts shadows (0..1).
fn to_environment(palette: &Palette, light_levels: [f32; 4], moon: [f32; 4], key_light: [f32; 4], shadows: f32) -> Environment {
    let with_w = |rgb: [f32; 3], w: f32| [rgb[0], rgb[1], rgb[2], w];
    Environment {
        sky_horizon: with_w(palette.horizon, 0.0),
        sky_low: with_w(palette.low, 0.0),
        sky_middle: with_w(palette.middle, 0.0),
        sky_zenith: with_w(palette.zenith, 0.0),
        sun_glow: with_w(palette.sun_glow, palette.sun_halo),
        grade_shadows: with_w(palette.shadow_tint, palette.saturation),
        grade_highlights: with_w(palette.highlight_tint, 0.0),
        light_levels,
        moon,
        key_light,
        // no weather and no season (see `weather` and `season`, which fill these in): no change
        // to the colour of the grass and the fields
        weather: [0.0; 4],
        storm: [0.0; 4],
        foliage: [0.0; 4],
        grass: [1.0, 1.0, 1.0, 0.0],
        farmland: [1.0, 1.0, 1.0, 0.0],
        rapeseed: [1.0, 1.0, 1.0, 0.0],
        maize: [1.0, 1.0, 1.0, 0.0],
        wildflowers: [0.0; 4],
        shadows: [shadows, 0.0, 0.0, 0.0],
    }
}

/// "HH:MM" for the HUD clock.
pub fn clock_text(hours: f32) -> String {
    let minutes = (hours.rem_euclid(HOURS_PER_DAY) * MINUTES_PER_HOUR) as u32;
    let minutes_per_hour = MINUTES_PER_HOUR as u32;
    format!("{:02}:{:02}", minutes / minutes_per_hour, minutes % minutes_per_hour)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn days_are_long_in_summer_and_short_in_winter() {
        // solar time at 54.2 N: about 20:20 at midsummer, 15:40 at midwinter, 18:00 at the equinox
        assert!((sunset(23.44) - 20.4).abs() < 0.25, "{}", sunset(23.44));
        assert!((sunset(-23.44) - 15.6).abs() < 0.25, "{}", sunset(-23.44));
        assert!((sunset(0.0) - 18.0).abs() < 1e-3);
        // the sun is on the horizon at sunset
        for declination in [-23.0, -5.0, 8.0, 23.0] {
            assert!(sun_direction(sunset(declination), declination).y.abs() < 1e-3);
            assert!(sun_direction(start_hour(declination), declination).y > 0.0);
        }
    }
}
