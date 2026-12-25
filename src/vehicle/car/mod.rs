//! Cars: the hatchback, the sedan, the estate, the van and the city bus. They are `Vehicle`s
//! without a `Flight` state; this module holds what only they have.
//!
//! - `driving`: arcade driving physics
//! - `lights`: the headlights and the underglow lighting the scene near the camera
//! - `models`: meshes (bodies, headlight beams, underglow)
//! - `parts`: what the bodies share: wheels, lamps, mirrors, number plates, the seams of the doors
//! - `traffic`: AI traffic following the road graph
//! - `wading`: driving into the water, and drowning the engine
//! - `tests`: driving and traffic on a small world without the GPU (`World::for_tests`)

mod driving;
mod lights;
mod models;
mod parts;
#[cfg(test)]
mod tests;
mod traffic;
mod wading;

pub use lights::{car_lights, LIGHTS_REACH};
pub use models::{build_glow, build_model};
pub use traffic::{random_kind, TrafficState};

use crate::vehicle::VehicleKind;
use macroquad::rand::gen_range;

/// What drives, in the order of the spawn menu.
pub const CARS: [VehicleKind; 5] = [VehicleKind::Hatchback, VehicleKind::Sedan, VehicleKind::Estate, VehicleKind::Van, VehicleKind::Bus];

/// Roof heights of the models above their wheels (roughly), m.
const BUS_ROOF: f32 = 3.05;
const VAN_ROOF: f32 = 2.35;
const CAR_ROOF: f32 = 1.5;

impl VehicleKind {
    /// Roof height of the model above its wheels (roughly), m.
    pub fn roof_height(self) -> f32 {
        match self {
            VehicleKind::Bus => BUS_ROOF,
            VehicleKind::Van => VAN_ROOF,
            _ => CAR_ROOF,
        }
    }
}

/// Paint colours, rgb 0..1.
pub const PAINT: [[f32; 3]; 12] = [
    [1.00, 0.36, 0.66], // hot pink
    [0.20, 0.80, 0.82], // teal
    [0.95, 0.95, 0.93], // white
    [0.52, 0.76, 0.98], // baby blue
    [0.98, 0.55, 0.25], // sunset orange
    [0.58, 0.34, 0.88], // purple
    [0.10, 0.10, 0.14], // black
    [0.94, 0.86, 0.36], // lemon
    [0.86, 0.12, 0.24], // red
    [0.56, 0.92, 0.72], // mint
    [0.78, 0.79, 0.84], // silver
    [0.22, 0.32, 0.70], // royal blue
];

/// Neon underglow colours, rgb 0..1.
pub const GLOW_COLORS: [[f32; 3]; 5] = [[1.0, 0.15, 0.65], [0.1, 0.9, 1.0], [0.65, 0.25, 1.0], [0.3, 1.0, 0.5], [1.0, 0.5, 0.1]];
/// Share of traffic cars with an underglow.
const UNDERGLOW_SHARE: f32 = 0.35;

/// Random underglow for traffic: most cars have none (black).
pub fn random_glow() -> [f32; 3] {
    if gen_range(0.0f32, 1.0) < UNDERGLOW_SHARE { GLOW_COLORS[gen_range(0, GLOW_COLORS.len())] } else { [0.0; 3] }
}

/// Controls of a car.
pub struct DriveInput {
    /// 0..1
    pub throttle: f32,
    /// 0..1
    pub brake: f32,
    /// right (+1) / left (-1)
    pub steering: f32,
    pub handbrake: bool,
}
