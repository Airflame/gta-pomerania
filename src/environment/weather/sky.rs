//! What the weather does to the look of the world: an overcast or misty sky, the sun, moon and
//! stars behind the clouds, the softer and greyer light under them, lamps lit in the gloom,
//! lightning flashes, wet streets, snow and ice; and the drifting cloud layer.

use super::Weather;
use crate::geometry::smoothstep;
use crate::render::{Environment, CITY_LIGHTS, KEY_LIGHT_STRENGTH, MOON_VISIBILITY, NIGHT, SATURATION, STARS, SUN_HALO};

/// The clouds drift this many times faster than the wind (they cross the sky in minutes).
const CLOUD_DRIFT_SPEEDUP: f32 = 14.0;
/// The cloud drift wraps around at this distance, m (the cloud pattern is far smaller).
const CLOUD_DRIFT_WRAP: f64 = 1.0e5;

impl Weather {
    /// The cloud layer drifts with the wind.
    pub(super) fn drift_clouds(&mut self, real_seconds: f32) {
        for (drift, wind) in self.cloud_drift.iter_mut().zip([self.wind.x, self.wind.y]) {
            *drift = (*drift + (wind * CLOUD_DRIFT_SPEEDUP * real_seconds) as f64).rem_euclid(CLOUD_DRIFT_WRAP);
        }
    }

    /// Puts the weather into the shader environment: an overcast or misty sky, the sun, moon and
    /// stars behind the clouds, the softer and greyer light under them, lamps lit in the gloom,
    /// lightning flashes, and the scene's wet streets, snow and ice.
    pub fn apply(&self, environment: &mut Environment) {
        let (cloud, fog) = (self.cloud_cover, self.fog);
        let night = environment.moon[NIGHT];
        self.apply_to_sky(environment, cloud, fog, night);
        self.apply_to_light(environment, cloud, fog);
        // lightning lights up the scene and the sky
        let flash = self.flash();
        for channel in 0..3 {
            environment.grade_highlights[channel] += flash * FLASH_HIGHLIGHTS[channel];
            environment.grade_shadows[channel] += flash * FLASH_SHADOWS[channel];
        }
        for sky_color in sky_colors(environment) {
            for channel in 0..3 {
                sky_color[channel] += flash * FLASH_SKY[channel];
            }
        }
        environment.weather = [cloud, self.wetness, self.snow_cover, fog];
        environment.storm = [self.precipitation * (1.0 - self.snow_share), flash, self.lake_ice, 0.0];
    }

    /// Overcast, the sky pales to a lavender grey, darker under rain clouds; at night low cloud
    /// glows with the city's light. In the mist the whole sky takes the colour of the haze. The
    /// sun's glow, the stars and the moon are hidden behind the clouds.
    fn apply_to_sky(&self, environment: &mut Environment, cloud: f32, fog: f32, night: f32) {
        let horizon = environment.sky_horizon;
        let dimming = 1.0 - OVERCAST_DIMMING * self.cloud_darkness * cloud;
        let mist: [f32; 3] = {
            let mist_luminance = luminance(&horizon) * MIST_BRIGHTNESS + MIST_LIFT;
            std::array::from_fn(|channel| mist_luminance * MIST_TINT[channel] * (1.0 - night) + horizon[channel] * MIST_NIGHT_GLOW * night)
        };
        for sky_color in sky_colors(environment) {
            let grey_luminance = luminance(sky_color) * dimming;
            for channel in 0..3 {
                let grey = grey_luminance * OVERCAST_TINT[channel] * OVERCAST_GREY + sky_color[channel] * (1.0 - OVERCAST_GREY) * dimming;
                let overcast = grey + (horizon[channel] * OVERCAST_NIGHT_GLOW - grey) * night;
                sky_color[channel] += (overcast - sky_color[channel]) * cloud * OVERCAST_STRENGTH;
                sky_color[channel] += (mist[channel] - sky_color[channel]) * fog * MIST_STRENGTH;
            }
        }
        for glow in &mut environment.sun_glow[..SUN_HALO] {
            *glow *= 1.0 - SUN_GLOW_HIDDEN * cloud;
        }
        environment.sun_glow[SUN_HALO] *= 1.0 - cloud;
        environment.light_levels[STARS] *= (1.0 - cloud) * (1.0 - fog);
        environment.light_levels[MOON_VISIBILITY] *= (1.0 - MOON_HIDDEN * cloud) * (1.0 - fog);
    }

    /// The light under cloud and in the mist is soft (no sunny side), even and nearly colourless:
    /// the grade's tints fade towards grey (a little cool), darker under a heavy sky; and the lamps
    /// and windows come on.
    fn apply_to_light(&self, environment: &mut Environment, cloud: f32, fog: f32) {
        environment.key_light[KEY_LIGHT_STRENGTH] *= 1.0 - KEY_LIGHT_SOFTENING * cloud.max(fog);
        let flatness = (FLAT_LIGHT_BY_CLOUD * cloud + FLAT_LIGHT_BY_FOG * fog).min(1.0);
        for (grade, flattening) in [(&mut environment.grade_highlights, FLATTEN_HIGHLIGHTS), (&mut environment.grade_shadows, FLATTEN_SHADOWS)] {
            let grade_luminance = luminance(grade);
            for channel in 0..3 {
                grade[channel] += (grade_luminance * FLAT_LIGHT_TINT[channel] - grade[channel]) * flatness * flattening;
            }
        }
        let gloom = (cloud * (GLOOM_BY_CLOUD + GLOOM_BY_DARK_CLOUD * self.cloud_darkness) + GLOOM_BY_FOG * fog).min(1.0);
        for channel in 0..3 {
            environment.grade_highlights[channel] *= 1.0 - GLOOM_DARKENS_HIGHLIGHTS * gloom;
            environment.grade_shadows[channel] *= 1.0 - GLOOM_DARKENS_SHADOWS * gloom;
        }
        let saturation = environment.grade_shadows[SATURATION];
        environment.grade_shadows[SATURATION] = saturation - (saturation - 1.0) * GLOOM_DESATURATES * gloom;
        let (lamps_start, lamps_full) = GLOOM_LIGHTS_LAMPS;
        let lamps = smoothstep(lamps_start, lamps_full, gloom) * GLOOM_LAMPS;
        environment.light_levels[CITY_LIGHTS] = environment.light_levels[CITY_LIGHTS].max(lamps);
    }

    /// The sky shader's cloud layer and lightning: (drift x, drift z, darkness, -) and
    /// (bolt azimuth, bolt seed, bolt brightness, flash).
    pub fn sky(&self) -> ([f32; 4], [f32; 4]) {
        let clouds = [self.cloud_drift[0] as f32, self.cloud_drift[1] as f32, self.cloud_darkness, 0.0];
        (clouds, [self.bolt_azimuth, self.bolt_seed, self.bolt(), self.flash()])
    }
}

/// Luminance of an rgb(a) colour.
fn luminance(color: &[f32; 4]) -> f32 {
    0.299 * color[0] + 0.587 * color[1] + 0.114 * color[2]
}

/// The four colours of the sky's gradient, horizon to zenith.
fn sky_colors(environment: &mut Environment) -> [&mut [f32; 4]; 4] {
    [&mut environment.sky_horizon, &mut environment.sky_low, &mut environment.sky_middle, &mut environment.sky_zenith]
}

// How the weather changes the sky (see `Weather::apply_to_sky`).
/// how much dark clouds dim the overcast sky
const OVERCAST_DIMMING: f32 = 0.5;
/// the tint of the overcast grey, how much of the sky's colour turns to it, and how strongly
/// the clouds turn the sky to the overcast colour
const OVERCAST_TINT: [f32; 3] = [0.93, 0.92, 1.05];
const OVERCAST_GREY: f32 = 0.75;
const OVERCAST_STRENGTH: f32 = 0.85;
/// at night low cloud glows with this share of the horizon's (city-lit) colour
const OVERCAST_NIGHT_GLOW: f32 = 0.55;
/// the mist: the brightness of the horizon scaled and lifted, tinted; at night it glows with
/// this share of the horizon's colour; how strongly the fog turns the sky to it
const MIST_BRIGHTNESS: f32 = 1.05;
const MIST_LIFT: f32 = 0.05;
const MIST_TINT: [f32; 3] = [0.95, 0.93, 1.04];
const MIST_NIGHT_GLOW: f32 = 0.75;
const MIST_STRENGTH: f32 = 0.95;
/// how much of the sun's glow and of the moon the clouds hide
const SUN_GLOW_HIDDEN: f32 = 0.85;
const MOON_HIDDEN: f32 = 0.9;

// How the weather changes the light (see `Weather::apply_to_light`).
/// how much softer the face shading gets under full cloud or fog
const KEY_LIGHT_SOFTENING: f32 = 0.75;
/// how flat the light gets with the cloud and with the fog, how far that turns the grade's
/// highlights and shadows to grey, and the tint of the grey
const FLAT_LIGHT_BY_CLOUD: f32 = 0.6;
const FLAT_LIGHT_BY_FOG: f32 = 0.4;
const FLATTEN_HIGHLIGHTS: f32 = 0.6;
const FLATTEN_SHADOWS: f32 = 0.4;
const FLAT_LIGHT_TINT: [f32; 3] = [0.97, 0.98, 1.04];
/// how gloomy it gets with the cloud (more with dark clouds) and with the fog
const GLOOM_BY_CLOUD: f32 = 0.25;
const GLOOM_BY_DARK_CLOUD: f32 = 0.5;
const GLOOM_BY_FOG: f32 = 0.15;
/// what the gloom does: darkens the highlights and the shadows, takes the extra saturation away,
/// and switches on the lamps (between these gloom levels, up to this much)
const GLOOM_DARKENS_HIGHLIGHTS: f32 = 0.45;
const GLOOM_DARKENS_SHADOWS: f32 = 0.25;
const GLOOM_DESATURATES: f32 = 0.55;
const GLOOM_LIGHTS_LAMPS: (f32, f32) = (0.25, 0.7);
const GLOOM_LAMPS: f32 = 0.9;
/// a lightning flash brightens the grade's highlights and shadows and the sky by these
const FLASH_HIGHLIGHTS: [f32; 3] = [0.5, 0.52, 0.7];
const FLASH_SHADOWS: [f32; 3] = [0.25, 0.25, 0.4];
const FLASH_SKY: [f32; 3] = [0.16, 0.16, 0.26];
