//! The Baltic's rolling waves: a sum of Gerstner waves (each point of the surface goes round in a
//! circle, so the crests come out sharp and the troughs wide) rolling in towards the shore. Their
//! size follows the wind. The same sum moves the sea's mesh in `water.vert` and gives its normals
//! in `water.frag` (see `waves.glsl`); here it lifts what floats in the sea.
//!
//! Over a shallow bed the waves can be no higher than a share of the depth: they break there, in
//! the surf on the sandbar and on the beach (`shoaling`).

use crate::vehicle::GRAVITY;
use macroquad::math::Vec2;
use std::f32::consts::TAU;

/// The waves roll in towards this heading (rad, from +x towards +y): the coast here runs
/// east-north-east (from Mielno to Łazy), so they come in from the north-north-west.
const ONSHORE_HEADING: f32 = 1.14;

/// A component of the sum: its wavelength (m), how far its heading turns from the onshore one
/// (rad), its share of the total amplitude and its phase (rad). Long swell first, then the
/// wind's chop.
const COMPONENTS: [(f32, f32, f32, f32); WAVE_COUNT] = [
    (52.0, 0.0, 0.34, 0.0),
    (33.0, 0.26, 0.24, 1.7),
    (21.0, -0.34, 0.16, 4.1),
    (12.5, 0.52, 0.12, 2.6),
    (7.0, -0.68, 0.09, 5.3),
    (4.1, 0.9, 0.05, 0.9),
];
/// How many waves are summed (`waves.glsl` holds the same count).
pub const WAVE_COUNT: usize = 6;
/// The crests sharpen with the waves' height: at the highest seas the components' horizontal
/// swings add up to this share of what would fold the surface over.
const STEEPNESS: f32 = 0.75;

// The height of the waves (crest to trough, about the significant wave height) for the wind:
/// a swell that is always there, m, ...
const SWELL_HEIGHT: f32 = 0.35;
/// ...plus this much per (m/s)² of wind, ...
const HEIGHT_PER_WIND_SQUARED: f32 = 0.016;
/// ...up to this, m (the Baltic is too small for bigger waves to build).
const MAX_HEIGHT: f32 = 3.2;
/// The height eases to the wind's at this rate, 1/s.
const HEIGHT_EASE_RATE: f32 = 0.2;

/// A wave breaks where the water is shallower than this many times its height (the breaking
/// index); at the waterline the swash still runs up and down this much (as a depth, m).
const BREAKING_DEPTH_RATIO: f32 = 1.28;
const SWASH_DEPTH: f32 = 0.3;

/// Steps of the search for the still-water point that the waves carry over a given point.
const SURFACE_STEPS: usize = 8;

/// The state of the sea.
pub struct Waves {
    /// crest to trough, m
    height: f32,
}

impl Default for Waves {
    fn default() -> Self {
        Waves { height: SWELL_HEIGHT }
    }
}

/// One component, ready to evaluate.
struct Component {
    direction: Vec2,
    /// wavenumber (rad/m) and angular frequency (rad/s)
    wavenumber: f32,
    frequency: f32,
    amplitude: f32,
    /// the horizontal swing as a share of the amplitude
    steepness: f32,
    phase: f32,
}

impl Waves {
    /// Waves for this wind (m/s) at once.
    pub fn for_wind(wind_speed: f32) -> Waves {
        Waves { height: height_for_wind(wind_speed) }
    }

    /// Eases the height of the waves towards the wind's (`wind_speed`, m/s) over `dt` seconds.
    pub fn update(&mut self, wind_speed: f32, dt: f32) {
        self.height += (height_for_wind(wind_speed) - self.height) * (HEIGHT_EASE_RATE * dt).min(1.0);
    }

    /// The highest a crest rises above the still sea, m (half the height).
    pub fn amplitude(&self) -> f32 {
        self.height * 0.5
    }

    /// The waves break where the water is shallower than this, m.
    fn breaking_depth(&self) -> f32 {
        BREAKING_DEPTH_RATIO * self.height.max(1e-3)
    }

    /// The share of the waves' amplitude left over water `depth` deep (m): all of it in deep
    /// water, less where they break.
    pub fn shoaling(&self, depth: f32) -> f32 {
        ((depth + SWASH_DEPTH) / self.breaking_depth()).clamp(0.0, 1.0)
    }

    /// The sea's state for the shader at `time` (s): the time, the amplitude (m), 1 / the
    /// breaking depth (1/m) and the swash (m) (`sea_state` in `waves.glsl`).
    pub fn sea_state(&self, time: f32) -> [f32; 4] {
        [time, self.amplitude(), 1.0 / self.breaking_depth(), SWASH_DEPTH]
    }

    fn components(&self) -> impl Iterator<Item = Component> + '_ {
        let max_amplitude = MAX_HEIGHT * 0.5;
        COMPONENTS.iter().map(move |&(wavelength, turn, share, phase)| {
            let wavenumber = TAU / wavelength;
            Component {
                direction: Vec2::from_angle(ONSHORE_HEADING + turn),
                wavenumber,
                frequency: (GRAVITY * wavenumber).sqrt(),
                amplitude: share * self.amplitude(),
                steepness: STEEPNESS / (wavenumber * share * max_amplitude * WAVE_COUNT as f32),
                phase,
            }
        })
    }

    /// Where the surface over the still-water point `plan` is at `time` (s), at full size:
    /// its horizontal shift and its height above the still sea, m.
    fn displacement(&self, plan: Vec2, time: f32) -> (Vec2, f32) {
        let mut shift = Vec2::ZERO;
        let mut lift = 0.0;
        for component in self.components() {
            let angle = component.wavenumber * component.direction.dot(plan) - component.frequency * time + component.phase;
            shift += component.direction * (component.steepness * component.amplitude * angle.cos());
            lift += component.amplitude * angle.sin();
        }
        (shift, lift)
    }

    /// The height of the sea's surface above its still level at `point` and `time` (s), over
    /// water `depth` deep (m).
    pub fn height_at(&self, point: Vec2, time: f32, depth: f32) -> f32 {
        let scale = self.shoaling(depth);
        // the water over `point` comes from a little way off: find where
        let mut plan = point;
        for _ in 0..SURFACE_STEPS {
            plan = point - self.displacement(plan, time).0 * scale;
        }
        self.displacement(plan, time).1 * scale
    }

    /// The waves for the shader (`waves` in `waves.glsl`): per component, its direction (x, z),
    /// wavenumber and angular frequency; then its amplitude, horizontal swing (m), phase and
    /// wavelength.
    pub fn uniforms(&self) -> [[f32; 4]; WAVE_COUNT * 2] {
        let mut uniforms = [[0.0; 4]; WAVE_COUNT * 2];
        for (index, (component, &(wavelength, ..))) in self.components().zip(COMPONENTS.iter()).enumerate() {
            uniforms[index * 2] = [component.direction.x, component.direction.y, component.wavenumber, component.frequency];
            uniforms[index * 2 + 1] = [component.amplitude, component.steepness * component.amplitude, component.phase, wavelength];
        }
        uniforms
    }
}

/// The height of the waves (m) that a wind of this speed (m/s) raises.
fn height_for_wind(wind_speed: f32) -> f32 {
    (SWELL_HEIGHT + HEIGHT_PER_WIND_SQUARED * wind_speed * wind_speed).min(MAX_HEIGHT)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_wind_raises_the_waves() {
        let calm = Waves::for_wind(1.0);
        let storm = Waves::for_wind(14.0);
        assert!(calm.amplitude() < 0.3);
        assert!(storm.amplitude() > 1.3 && storm.amplitude() <= MAX_HEIGHT * 0.5);
        let mut easing = Waves::for_wind(1.0);
        easing.update(14.0, 1.0);
        assert!(easing.amplitude() > calm.amplitude() && easing.amplitude() < storm.amplitude());
    }

    /// The crests never fold over, even at the biggest waves.
    #[test]
    fn the_surface_never_folds() {
        let waves = Waves::for_wind(30.0);
        let folding: f32 = waves.components().map(|component| component.steepness * component.amplitude * component.wavenumber).sum();
        assert!(folding <= STEEPNESS + 1e-4, "{folding}");
    }

    #[test]
    fn the_waves_rise_and_fall_and_die_out_on_the_beach() {
        let waves = Waves::for_wind(10.0);
        let point = Vec2::new(1200.0, -8000.0);
        let heights: Vec<f32> = (0..200).map(|step| waves.height_at(point, step as f32 * 0.1, 20.0)).collect();
        let (lowest, highest) = heights.iter().fold((f32::MAX, f32::MIN), |(lowest, highest), height| (lowest.min(*height), highest.max(*height)));
        assert!(highest > 0.3 * waves.amplitude() && lowest < -0.3 * waves.amplitude(), "{lowest}..{highest}");
        assert!(highest <= waves.amplitude() + 1e-4);
        // on the beach only the swash is left
        assert_eq!(waves.shoaling(-SWASH_DEPTH), 0.0);
        assert!(waves.height_at(point, 3.0, 0.0).abs() < 0.2 * waves.amplitude());
        assert_eq!(waves.shoaling(100.0), 1.0);
    }

    /// The point found under the surface is carried over the point asked about.
    #[test]
    fn the_surface_is_found_over_the_point() {
        let waves = Waves::for_wind(12.0);
        let point = Vec2::new(-340.0, -5100.0);
        let time = 17.3;
        let mut plan = point;
        for _ in 0..SURFACE_STEPS {
            plan = point - waves.displacement(plan, time).0;
        }
        let (shift, _) = waves.displacement(plan, time);
        assert!((plan + shift).distance(point) < 0.05);
    }
}
