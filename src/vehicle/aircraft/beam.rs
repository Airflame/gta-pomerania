//! The flying saucer's tractor beam: cars under it rise into the hold, and can be dropped again.

use super::Cargo;
use crate::vehicle::{Vehicle, VehicleKind, MODEL_LIFT};
use macroquad::math::Vec2;

/// Height of a saucer's beam emitter above its `y`, m.
pub const BELLY: f32 = 1.2;
/// Radius of the tractor beam at the emitter, m.
pub const BEAM_TOP: f32 = 1.5;
/// Radius of the tractor beam at the ground (and how far from its axis it catches cars), m.
pub const BEAM_RADIUS: f32 = 5.0;
/// How far down the beam reaches, m.
pub const BEAM_RANGE: f32 = 90.0;
/// A saucer has to be this high to drop a car out of its hold, m.
const DROP_ALTITUDE: f32 = 6.0;
/// The beam switches on and off at this rate (1/s), and works from half strength.
const BEAM_SWITCH_RATE: f32 = 3.0;
const BEAM_WORKING_STRENGTH: f32 = 0.5;
/// How fast a car is drawn to the beam's axis (1/s), how fast it turns (rad/s) and rises (m/s).
const PULL_RATE: f32 = 1.5;
const TURN_RATE: f32 = 0.9;
const BUS_RISE: f32 = 2.5;
const VAN_RISE: f32 = 4.0;
const CAR_RISE: f32 = 6.0;
/// The tumble on the way up: how far it leans (rad), and how quickly it changes with height.
const TUMBLE: f32 = 0.18;
const PITCH_TUMBLE_RATE: f32 = 0.9;
const ROLL_TUMBLE_RATE: f32 = 0.6;
/// A dropped car starts this far below the belly.
const DROP_CLEARANCE: f32 = 0.4;

/// Runs the tractor beam of the saucer `saucer` (switched on while `on`): cars under it rise
/// towards the emitter, turning slowly, and go into the hold when they reach it. A car let go
/// falls back. Returns the names of the vehicles taken into the hold this frame.
pub fn tractor_beam(vehicles: &mut Vec<Vehicle>, saucer: usize, on: bool, dt: f32) -> Vec<&'static str> {
    let (axis, belly) = (vehicles[saucer].position, vehicles[saucer].y + BELLY);
    let Some(flight) = vehicles[saucer].flight.as_mut() else { return Vec::new() };
    let rate = BEAM_SWITCH_RATE * dt;
    flight.beam = (flight.beam + if on { rate } else { -rate }).clamp(0.0, 1.0);
    if flight.beam < BEAM_WORKING_STRENGTH || flight.altitude <= 0.0 {
        return Vec::new();
    }
    let pull = 1.0 - (-PULL_RATE * dt).exp();
    let mut taken = Vec::new();
    for (index, vehicle) in vehicles.iter_mut().enumerate() {
        let depth = belly - vehicle.y;
        if index == saucer || vehicle.kind.flies() || depth < 0.0 || depth > BEAM_RANGE || vehicle.position.distance(axis) > BEAM_RADIUS {
            continue;
        }
        vehicle.traffic = None;
        vehicle.parked_time = 0.0;
        vehicle.lifted = true;
        let rise = match vehicle.kind {
            VehicleKind::Bus => BUS_RISE,
            VehicleKind::Van => VAN_RISE,
            _ => CAR_RISE,
        };
        vehicle.y += rise * dt;
        vehicle.vertical_speed = 0.0;
        vehicle.velocity = Vec2::ZERO;
        vehicle.steering = 0.0;
        vehicle.position += (axis - vehicle.position) * pull;
        vehicle.heading += TURN_RATE * dt;
        // tumbling a little on the way up
        let (pitch, roll) = ((vehicle.y * PITCH_TUMBLE_RATE).sin() * TUMBLE, (vehicle.y * ROLL_TUMBLE_RATE).cos() * TUMBLE);
        vehicle.tilt.pitch += (pitch - vehicle.tilt.pitch) * pull;
        vehicle.tilt.roll += (roll - vehicle.tilt.roll) * pull;
        if vehicle.y + MODEL_LIFT + vehicle.kind.roof_height() >= belly {
            taken.push(index);
        }
    }
    if taken.is_empty() {
        return Vec::new();
    }
    let cargo: Vec<Cargo> = taken
        .iter()
        .map(|&index| {
            let vehicle = &vehicles[index];
            Cargo { kind: vehicle.kind, color: vehicle.color, glow: vehicle.glow }
        })
        .collect();
    let mut index = 0;
    vehicles.retain(|_| {
        index += 1;
        !taken.contains(&(index - 1))
    });
    let saucer = saucer - taken.iter().filter(|&&taken_index| taken_index < saucer).count();
    if let Some(flight) = vehicles[saucer].flight.as_mut() {
        flight.hold.extend_from_slice(&cargo);
    }
    cargo.iter().map(|item| item.kind.spec().name).collect()
}

/// Lets the last vehicle in the hold of the saucer `saucer` fall out of its belly. Returns its
/// name, or why nothing was dropped.
pub fn drop_cargo(vehicles: &mut Vec<Vehicle>, saucer: usize) -> Result<&'static str, &'static str> {
    let vehicle = &mut vehicles[saucer];
    let (position, y, heading) = (vehicle.position, vehicle.y, vehicle.heading);
    let Some(flight) = vehicle.flight.as_mut() else { return Err("Nothing to drop") };
    if flight.hold.is_empty() {
        return Err("The hold is empty: hold E over a car to beam it up");
    }
    if flight.altitude < DROP_ALTITUDE {
        return Err("Too low to drop anything");
    }
    let cargo = flight.hold.pop().unwrap();
    let top = y + BELLY - MODEL_LIFT - cargo.kind.roof_height() - DROP_CLEARANCE;
    vehicles.push(Vehicle::new(cargo.kind, position, top, heading, cargo.color, cargo.glow));
    Ok(cargo.kind.spec().name)
}
