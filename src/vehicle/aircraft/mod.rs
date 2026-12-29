//! Aircraft: the prop plane, the jet and the flying saucer. They are `Vehicle`s with a `Flight`
//! state; this module holds what only they have.
//!
//! - `flight`: flight models (winged aircraft fly, the saucer hovers)
//! - `models`: meshes and drawing (bodies, lights, shadows, propeller, afterburner, beam)
//! - `lights`: the light their lamps throw on the scene
//! - `beam`: the saucer's tractor beam, which takes cars into its hold
//! - `tests`: flight and hovering on a small world without the GPU (`World::for_tests`)

mod beam;
mod flight;
mod lights;
mod models;
#[cfg(test)]
mod tests;

pub use beam::{drop_cargo, tractor_beam};
pub use lights::aircraft_lights;
pub use models::{beam_light, build_glow, build_model, Meshes};

use crate::vehicle::VehicleKind;
use macroquad::math::Vec3;
use serde::{Deserialize, Serialize};

/// What flies, in the order of the spawn menu.
pub const AIRCRAFT: [VehicleKind; 3] = [VehicleKind::Plane, VehicleKind::Jet, VehicleKind::Saucer];

/// Highest height above the ground anything flies, m.
const CEILING: f32 = 900.0;
/// Top speed of a flying saucer, m/s.
pub const SAUCER_SPEED: f32 = 60.0;
/// Above this height an aircraft is clear of cars, people and walls (but not of the skyline).
pub const AIRBORNE: f32 = 2.0;

impl VehicleKind {
    /// Flight characteristics of the winged aircraft.
    pub fn aero(self) -> Aero {
        match self {
            VehicleKind::Jet => Aero { stall_speed: 48.0, rotation_speed: 44.0, drag_factor: 0.0005, max_bank: 1.3, turn_factor: 3.2, pitch_rate: 1.25, nose_length: 6.5 },
            _ => Aero { stall_speed: 22.0, rotation_speed: 20.0, drag_factor: 0.0017, max_bank: 1.05, turn_factor: 1.5, pitch_rate: 1.0, nose_length: 3.3 },
        }
    }

    /// Eye of the cockpit camera in model space.
    pub fn cockpit(self) -> Vec3 {
        match self {
            VehicleKind::Jet => Vec3::new(2.0, 2.6, 0.0),
            VehicleKind::Saucer => Vec3::new(2.3, 2.75, 0.0),
            _ => Vec3::new(2.1, 2.75, 0.0),
        }
    }
}

/// Flight characteristics of a winged aircraft.
pub struct Aero {
    /// below this airspeed the wings stop carrying the plane, m/s
    pub stall_speed: f32,
    /// airspeed at which the nose can be lifted for take-off, m/s
    pub rotation_speed: f32,
    /// drag per airspeed squared (thrust = drag at the top speed)
    pub drag_factor: f32,
    /// greatest bank angle, rad
    pub max_bank: f32,
    /// how much tighter than a real coordinated turn it turns
    pub turn_factor: f32,
    /// pitch rate at full stick, rad/s
    pub pitch_rate: f32,
    /// from the centre to the nose (what flies into things first), m
    pub nose_length: f32,
}

/// A vehicle beamed up into a flying saucer.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Cargo {
    pub kind: VehicleKind,
    pub color: [f32; 3],
    pub glow: [f32; 3],
}

/// Flight state of an aircraft.
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
pub struct Flight {
    /// height of the wheels above the ground (or road) below, m
    pub altitude: f32,
    /// nose up, rad
    pub pitch: f32,
    /// right wing down, rad
    pub roll: f32,
    /// airspeed along the nose, m/s
    pub speed: f32,
    /// throttle setting 0..1
    pub throttle: f32,
    /// extra sink rate when flying below the stall speed, m/s
    pub sink_rate: f32,
    /// propeller angle (the spin of a saucer), rad
    pub spin: f32,
    /// tractor beam strength 0..1 (saucers)
    pub beam: f32,
    /// what a saucer has beamed up
    pub hold: Vec<Cargo>,
}

impl Flight {
    /// Parks the aircraft on the ground, engine idle (a saucer keeps its hold).
    pub fn ground(&mut self) {
        *self = Flight { spin: self.spin, hold: std::mem::take(&mut self.hold), ..Default::default() };
    }
}

/// Controls of a flying saucer.
pub struct HoverInput {
    /// forward (+1) / back (-1)
    pub forward: f32,
    /// turn right (+1) / left (-1)
    pub turn: f32,
    /// up (+1) / down (-1)
    pub lift: f32,
}

/// Controls of a plane or a jet.
pub struct FlightInput {
    /// throttle up (+1) / down (-1)
    pub throttle: f32,
    /// pull up (+1) / push the nose down (-1)
    pub pitch: f32,
    /// bank right (+1) / left (-1); nose-wheel steering on the ground
    pub roll: f32,
    /// wheel brakes
    pub brake: bool,
}

/// What happened to an aircraft in a step of its flight.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FlightEvent {
    None,
    TakeOff,
    Landed,
    /// touched down too fast, too steep or banked: stopped on the spot
    HardLanding,
    /// ran into a wall on the ground at speed: stopped on the spot
    HitWall,
    /// flew into a building, a tree or a structure
    Crash,
    /// came down on water, or taxied into it: it sinks
    Ditched,
}
