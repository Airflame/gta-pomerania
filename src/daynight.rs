//! Day and night cycle: the sun and moon follow a real solar path over Koszalin through the year
//! (the declination comes from `season`), and the sky, colour grade and city lights blend
//! between four neon palettes (pastel Miami day, peach dawn, pink-orange dusk and violet night).

use crate::geom::smoothstep;
use crate::render::Env;
use macroquad::prelude::{Vec2, Vec3};

/// Game minutes per real second (a full day takes 24 real minutes).
pub const MINUTES_PER_SECOND: f32 = 1.0;
/// Extra speed while the fast-forward key is held (one game hour per second).
pub const FAST_FORWARD: f32 = 60.0;
/// The game starts this long before sunset, for the classic neon-dusk look.
const START_BEFORE_SUNSET: f32 = 0.75;

const LATITUDE: f32 = 54.19;

/// One mood of the sky and the scene.
#[derive(Clone, Copy)]
struct Palette {
    horizon: [f32; 3],
    low: [f32; 3],
    mid: [f32; 3],
    zenith: [f32; 3],
    /// glow hugging the horizon around the sun
    glow: [f32; 3],
    /// strength of the halo right around the sun disc
    halo: f32,
    /// colour grade: tint of dark and of bright surfaces, saturation
    shadow: [f32; 3],
    light: [f32; 3],
    saturation: f32,
}

/// The original neon dusk (sun on the horizon).
const DUSK: Palette = Palette {
    horizon: [1.00, 0.40, 0.42],
    low: [0.86, 0.20, 0.52],
    mid: [0.42, 0.10, 0.46],
    zenith: [0.07, 0.04, 0.20],
    glow: [0.55, 0.2475, 0.066],
    halo: 0.5,
    shadow: [0.40, 0.30, 0.66],
    light: [1.06, 0.70, 0.80],
    saturation: 1.3,
};

const DAWN: Palette = Palette {
    horizon: [1.00, 0.62, 0.52],
    low: [0.96, 0.46, 0.62],
    mid: [0.52, 0.38, 0.72],
    zenith: [0.12, 0.17, 0.42],
    glow: [0.55, 0.36, 0.18],
    halo: 0.5,
    shadow: [0.42, 0.38, 0.72],
    light: [1.06, 0.84, 0.86],
    saturation: 1.3,
};

/// Bright pastel day: turquoise sky with a pink haze on the horizon.
const DAY: Palette = Palette {
    horizon: [1.00, 0.82, 0.80],
    low: [0.74, 0.88, 0.98],
    mid: [0.34, 0.76, 0.98],
    zenith: [0.08, 0.44, 0.88],
    glow: [0.22, 0.16, 0.10],
    halo: 0.7,
    shadow: [0.60, 0.56, 0.88],
    light: [1.18, 1.03, 0.97],
    saturation: 1.4,
};

/// Violet night with a magenta light-pollution glow over the city.
const NIGHT: Palette = Palette {
    horizon: [0.46, 0.11, 0.42],
    low: [0.26, 0.06, 0.34],
    mid: [0.10, 0.03, 0.22],
    zenith: [0.015, 0.01, 0.06],
    glow: [0.0, 0.0, 0.0],
    halo: 0.0,
    shadow: [0.20, 0.15, 0.42],
    light: [0.56, 0.42, 0.80],
    saturation: 1.35,
};

fn mix3(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]
}

fn mix_pal(a: &Palette, b: &Palette, t: f32) -> Palette {
    Palette {
        horizon: mix3(a.horizon, b.horizon, t),
        low: mix3(a.low, b.low, t),
        mid: mix3(a.mid, b.mid, t),
        zenith: mix3(a.zenith, b.zenith, t),
        glow: mix3(a.glow, b.glow, t),
        halo: a.halo + (b.halo - a.halo) * t,
        shadow: mix3(a.shadow, b.shadow, t),
        light: mix3(a.light, b.light, t),
        saturation: a.saturation + (b.saturation - a.saturation) * t,
    }
}

/// Direction towards the sun (x east, y up, z south) at a solar time in hours, on a day with the
/// solar declination `declination` (degrees).
pub fn sun_dir(hours: f32, declination: f32) -> Vec3 {
    let h = (hours - 12.0) / 24.0 * std::f32::consts::TAU;
    let (lat, dec) = (LATITUDE.to_radians(), declination.to_radians());
    let up = lat.sin() * dec.sin() + lat.cos() * dec.cos() * h.cos();
    let east = -dec.cos() * h.sin();
    let north = lat.cos() * dec.sin() - lat.sin() * dec.cos() * h.cos();
    Vec3::new(east, up, -north).normalize()
}

/// Solar time of sunset (the sun's centre on the horizon) on a day with this declination.
pub fn sunset(declination: f32) -> f32 {
    let (lat, dec) = (LATITUDE.to_radians(), declination.to_radians());
    let h = (-lat.tan() * dec.tan()).clamp(-1.0, 1.0).acos();
    12.0 + h / std::f32::consts::TAU * 24.0
}

/// The time of day the game starts at: a little before sunset.
pub fn start_hour(declination: f32) -> f32 {
    sunset(declination) - START_BEFORE_SUNSET
}

/// Sun direction and the shader environment for a time of day in hours, on a day with the solar
/// declination `declination` (degrees).
pub fn sky(hours: f32, declination: f32) -> (Vec3, Env) {
    let hours = hours.rem_euclid(24.0);
    let sun = sun_dir(hours, declination);
    let s = sun.y;
    // On short days the sun stays low: the day's light is reckoned against the height the sun
    // reaches at noon, so that a winter noon is day rather than a long golden hour (the eye gets
    // used to the low light). Days longer than early autumn's keep the thresholds as they are.
    let (lat, dec) = (LATITUDE.to_radians(), declination.to_radians());
    let k = ((lat - dec).cos() / 0.69).clamp(0.45, 1.0);
    let day = smoothstep(0.08 * k, 0.5 * k, s);
    let night = 1.0 - smoothstep(-0.22, -0.02, s);
    let golden = if hours < 12.0 { &DAWN } else { &DUSK };
    let p = mix_pal(&mix_pal(golden, &DAY, day), &NIGHT, night);
    // street lamps and windows switch on as the sun gets low
    let lights = 1.0 - smoothstep(0.10 * k, 0.30 * k, s);
    let stars = 1.0 - smoothstep(0.08 * k, 0.30 * k, s);
    // full moon: opposite the sun
    let moon = -sun;
    let moon_vis = (1.0 - smoothstep(0.0, 0.2, s)) * smoothstep(-0.05, 0.05, moon.y);
    // face shading: lit from the sun's side by day and the moon's by night (softer)
    let key = (key_light(sun) * (1.0 - night) + key_light(moon) * night).normalize_or(Vec3::Y);
    let light = [key.x, key.y, key.z, 1.0 - 0.55 * night];
    (sun, to_env(&p, [lights, stars, day, moon_vis], [moon.x, moon.y, moon.z, night], light))
}

/// Light direction for face shading: the body's azimuth, raised to at least ~29 degrees
/// so walls facing a low sun are lit rather than grazed.
fn key_light(dir: Vec3) -> Vec3 {
    let h = Vec2::new(dir.x, dir.z).normalize_or(Vec2::NEG_X);
    let e = dir.y.clamp(-1.0, 1.0).asin().max(0.5);
    Vec3::new(h.x * e.cos(), e.sin(), h.y * e.cos())
}

/// The fixed neon-dusk environment (used for the map, which should not change with the time).
pub fn dusk_env() -> Env {
    to_env(&DUSK, [1.0, 1.0, 0.0, 0.0], [0.0, -1.0, 0.0, 0.0], [-0.7822, 0.5215, -0.3410, 1.0])
}

fn to_env(p: &Palette, env: [f32; 4], moon: [f32; 4], light: [f32; 4]) -> Env {
    let v4 = |c: [f32; 3], w: f32| [c[0], c[1], c[2], w];
    Env {
        sky_hor: v4(p.horizon, 0.0),
        sky_low: v4(p.low, 0.0),
        sky_mid: v4(p.mid, 0.0),
        sky_zen: v4(p.zenith, 0.0),
        sky_glow: v4(p.glow, p.halo),
        grade_lo: v4(p.shadow, p.saturation),
        grade_hi: v4(p.light, 0.0),
        env,
        moon,
        light,
        // no weather and no season (see `weather` and `season`, which fill these in)
        weather: [0.0; 4],
        storm: [0.0; 4],
        foliage: [0.0; 4],
        grass: [1.0, 1.0, 1.0, 0.0],
        field: [1.0, 1.0, 1.0, 0.0],
    }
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
        for dec in [-23.0, -5.0, 8.0, 23.0] {
            assert!(sun_dir(sunset(dec), dec).y.abs() < 1e-3);
            assert!(sun_dir(start_hour(dec), dec).y > 0.0);
        }
    }
}

/// "HH:MM" for the HUD clock.
pub fn clock_text(hours: f32) -> String {
    let m = (hours.rem_euclid(24.0) * 60.0) as u32;
    format!("{:02}:{:02}", m / 60, m % 60)
}
