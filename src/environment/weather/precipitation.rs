//! The rain and the snow falling around the camera: their particles fall (carried by the wind)
//! through boxes that follow the camera, lit by the time of day and the lightning.

use super::Weather;
use crate::render::{Environment, Precipitation, DAYLIGHT, MAX_PRECIPITATION_PARTICLES, NIGHT};
use macroquad::math::Vec3;

/// The boxes of falling rain and snow around the camera, m.
const RAIN_BOX: Vec3 = Vec3::new(40.0, 28.0, 40.0);
const SNOW_BOX: Vec3 = Vec3::new(34.0, 22.0, 34.0);
/// Fall speeds, m/s.
const RAIN_SPEED: f32 = 9.0;
const SNOW_SPEED: f32 = 1.1;
/// How much of the wind's speed the falling rain and snow take on.
const RAIN_WIND_CARRY: f32 = 0.8;
const SNOW_WIND_CARRY: f32 = 0.9;
/// Most snowflakes in the box (the rain uses all of `MAX_PRECIPITATION_PARTICLES`).
const MAX_SNOWFLAKES: usize = 9000;
/// A frame's exposure for the rain streaks, s.
const STREAK_EXPOSURE: f32 = 0.045;
/// Longest rain streak, m.
const MAX_STREAK_LENGTH: f32 = 3.5;
/// Less rain or snow than this is not drawn.
const MIN_VISIBLE_PRECIPITATION: f32 = 0.02;

/// Indices into `Weather::particle_fall`.
const RAIN: usize = 0;
const SNOW: usize = 1;

// The colours of the falling rain and snow (see `Weather::precipitation`).
/// a lightning flash lights the rain and snow up to this many times brighter
const FLASH_LIGHTS_PRECIPITATION: f32 = 1.5;
/// at dusk they take the horizon's colour by the dusk tint, the rest a grey this bright
const DUSK_PRECIPITATION_GREY: f32 = 0.6;
const RAIN_DAY_COLOR: [f32; 3] = [0.78, 0.82, 0.92];
const RAIN_DUSK_TINT: f32 = 0.5;
const RAIN_NIGHT_COLOR: [f32; 3] = [0.50, 0.45, 0.75];
/// the opacity of light rain, and how much more in full rain
const RAIN_OPACITY: f32 = 0.18;
const RAIN_OPACITY_PER_RAIN: f32 = 0.17;
const SNOW_DAY_COLOR: [f32; 3] = [0.97, 0.97, 1.0];
const SNOW_DUSK_TINT: f32 = 0.3;
const SNOW_NIGHT_COLOR: [f32; 3] = [0.72, 0.66, 0.88];
const SNOW_OPACITY: f32 = 0.9;

impl Weather {
    /// The rain and the snow fall, carried by the wind.
    pub(super) fn fall_precipitation(&mut self, real_seconds: f32) {
        let falls = [(RAIN_SPEED, RAIN_WIND_CARRY, RAIN_BOX), (SNOW_SPEED, SNOW_WIND_CARRY, SNOW_BOX)];
        for (fallen, (speed, wind_carry, box_size)) in self.particle_fall.iter_mut().zip(falls) {
            let velocity = [self.wind.x * wind_carry, -speed, self.wind.y * wind_carry];
            for axis in 0..3 {
                fallen[axis] = (fallen[axis] + (velocity[axis] * real_seconds) as f64).rem_euclid(box_size[axis] as f64);
            }
        }
    }

    /// The rain and the snow falling around the camera at `camera` (moving at `camera_velocity`),
    /// lit by `environment`; `time` animates the flakes.
    pub fn precipitation(&self, camera: Vec3, camera_velocity: Vec3, environment: &Environment, time: f32) -> Vec<Precipitation> {
        let (daylight, night) = (environment.light_levels[DAYLIGHT], environment.moon[NIGHT]);
        let flash = 1.0 + FLASH_LIGHTS_PRECIPITATION * self.flash();
        // by day grey-white, golden-pink at dusk, lit violet by the city at night
        let lit = |day_color: [f32; 3], dusk_tint: f32, night_color: [f32; 3]| -> [f32; 3] {
            std::array::from_fn(|channel| {
                let dusk = environment.sky_horizon[channel] * dusk_tint + (1.0 - dusk_tint) * DUSK_PRECIPITATION_GREY;
                let color = dusk + (day_color[channel] - dusk) * daylight;
                (color + (night_color[channel] - color) * night) * flash
            })
        };
        let mut falling = Vec::new();
        let snowing = self.precipitation * self.snow_share;
        let rain = self.precipitation - snowing;
        if rain > MIN_VISIBLE_PRECIPITATION {
            let fall = Vec3::new(self.wind.x * RAIN_WIND_CARRY, -RAIN_SPEED, self.wind.y * RAIN_WIND_CARRY);
            let [red, green, blue] = lit(RAIN_DAY_COLOR, RAIN_DUSK_TINT, RAIN_NIGHT_COLOR);
            falling.push(Precipitation {
                count: (MAX_PRECIPITATION_PARTICLES as f32 * rain) as usize,
                snow: false,
                box_size: RAIN_BOX,
                shift: self.particle_shift(RAIN, camera, RAIN_BOX),
                time,
                streak: ((fall - camera_velocity) * STREAK_EXPOSURE).clamp_length_max(MAX_STREAK_LENGTH),
                color: [red, green, blue, RAIN_OPACITY + RAIN_OPACITY_PER_RAIN * rain],
            });
        }
        if snowing > MIN_VISIBLE_PRECIPITATION {
            let [red, green, blue] = lit(SNOW_DAY_COLOR, SNOW_DUSK_TINT, SNOW_NIGHT_COLOR);
            falling.push(Precipitation {
                count: (MAX_SNOWFLAKES as f32 * snowing) as usize,
                snow: true,
                box_size: SNOW_BOX,
                shift: self.particle_shift(SNOW, camera, SNOW_BOX),
                time,
                streak: Vec3::ZERO,
                color: [red, green, blue, SNOW_OPACITY],
            });
        }
        falling
    }

    /// Where the particles of `fall` (`RAIN` or `SNOW`) are in their box around the camera, as
    /// fractions of it.
    fn particle_shift(&self, fall: usize, camera: Vec3, box_size: Vec3) -> [f32; 3] {
        std::array::from_fn(|axis| ((self.particle_fall[fall][axis] - camera[axis] as f64) / box_size[axis] as f64).rem_euclid(1.0) as f32)
    }
}
