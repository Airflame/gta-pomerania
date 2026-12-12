//! Cars: the hatchback, the sedan, the estate, the van and the city bus. They are `Vehicle`s
//! without a `Flight` state; this module holds what only they have.
//!
//! - `driving`: arcade driving physics
//! - `models`: meshes (bodies, headlight beams, underglow)
//! - `traffic`: AI traffic following the road graph

mod driving;
mod models;
mod traffic;

pub use models::{build_glow, build_model};
pub use traffic::{random_kind, Ai};

use crate::vehicle::Kind;
use macroquad::rand::gen_range;

/// What drives, in the order of the spawn menu.
pub const CARS: [Kind; 5] = [Kind::Hatchback, Kind::Sedan, Kind::Estate, Kind::Van, Kind::Bus];

impl Kind {
    /// Roof height of the model above its wheels (roughly), m.
    pub fn height(self) -> f32 {
        match self {
            Kind::Bus => 3.05,
            Kind::Van => 2.35,
            _ => 1.5,
        }
    }
}

/// Paint colours.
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

/// Neon underglow colours.
pub const GLOW_COLORS: [[f32; 3]; 5] = [[1.0, 0.15, 0.65], [0.1, 0.9, 1.0], [0.65, 0.25, 1.0], [0.3, 1.0, 0.5], [1.0, 0.5, 0.1]];

/// Random underglow for traffic: most cars have none (black).
pub fn random_glow() -> [f32; 3] {
    if gen_range(0.0f32, 1.0) < 0.35 { GLOW_COLORS[gen_range(0, GLOW_COLORS.len())] } else { [0.0; 3] }
}

/// Controls of a car.
pub struct Input {
    pub throttle: f32,
    pub brake: f32,
    pub steer: f32,
    pub handbrake: bool,
}
