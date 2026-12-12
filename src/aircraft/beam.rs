//! The flying saucer's tractor beam: cars under it rise into the hold, and can be dropped again.

use super::Cargo;
use crate::vehicle::{Kind, Vehicle};
use macroquad::math::Vec2;

/// Height of a saucer's beam emitter above its `y`, m.
pub const BELLY: f32 = 1.2;
/// radius of the tractor beam at the emitter, m
pub const BEAM_TOP: f32 = 1.5;
/// radius of the tractor beam at the ground (and how far from its axis it catches cars), m
pub const BEAM_RADIUS: f32 = 5.0;
/// how far down the beam reaches, m
pub const BEAM_RANGE: f32 = 90.0;
/// a saucer has to be this high to drop a car out of its hold, m
const DROP_ALT: f32 = 6.0;

/// Runs the tractor beam of saucer `s` (switched on while `on`): cars under it rise towards the
/// emitter, turning slowly, and go into the hold when they reach it. A car let go falls back.
/// Returns the names of the vehicles taken into the hold this frame.
pub fn tractor_beam(vehicles: &mut Vec<Vehicle>, s: usize, on: bool, dt: f32) -> Vec<&'static str> {
    let (axis, belly) = (vehicles[s].pos, vehicles[s].y + BELLY);
    let Some(f) = vehicles[s].flight.as_mut() else { return Vec::new() };
    let rate = 3.0 * dt;
    f.beam = (f.beam + if on { rate } else { -rate }).clamp(0.0, 1.0);
    if f.beam < 0.5 || f.alt <= 0.0 {
        return Vec::new();
    }
    let pull = 1.0 - (-1.5 * dt).exp();
    let mut taken = Vec::new();
    for (i, v) in vehicles.iter_mut().enumerate() {
        let depth = belly - v.y;
        if i == s || v.kind.flies() || depth < 0.0 || depth > BEAM_RANGE || v.pos.distance(axis) > BEAM_RADIUS {
            continue;
        }
        v.ai = None;
        v.parked_time = 0.0;
        v.lifted = true;
        let rise = match v.kind {
            Kind::Bus => 2.5,
            Kind::Van => 4.0,
            _ => 6.0,
        };
        v.y += rise * dt;
        v.vy = 0.0;
        v.vel = Vec2::ZERO;
        v.steer = 0.0;
        v.pos += (axis - v.pos) * pull;
        v.heading += 0.9 * dt;
        // tumbling a little on the way up
        let wobble = ((v.y * 0.9).sin() * 0.18, (v.y * 0.6).cos() * 0.18);
        v.tilt.0 += (wobble.0 - v.tilt.0) * pull;
        v.tilt.1 += (wobble.1 - v.tilt.1) * pull;
        if v.y + 0.36 + v.kind.height() >= belly {
            taken.push(i);
        }
    }
    if taken.is_empty() {
        return Vec::new();
    }
    let cargo: Vec<Cargo> = taken.iter().map(|&i| {
        let v = &vehicles[i];
        Cargo { kind: v.kind, color: v.color, glow: v.glow }
    }).collect();
    let mut i = 0;
    vehicles.retain(|_| {
        i += 1;
        !taken.contains(&(i - 1))
    });
    let s = s - taken.iter().filter(|&&i| i < s).count();
    if let Some(f) = vehicles[s].flight.as_mut() {
        f.hold.extend_from_slice(&cargo);
    }
    cargo.iter().map(|c| c.kind.spec().name).collect()
}

/// Lets the last vehicle in the hold of saucer `s` fall out of its belly. Returns its name, or
/// why nothing was dropped.
pub fn drop_cargo(vehicles: &mut Vec<Vehicle>, s: usize) -> Result<&'static str, &'static str> {
    let v = &mut vehicles[s];
    let (pos, y, heading) = (v.pos, v.y, v.heading);
    let Some(f) = v.flight.as_mut() else { return Err("Nothing to drop") };
    if f.hold.is_empty() {
        return Err("The hold is empty: hold E over a car to beam it up");
    }
    if f.alt < DROP_ALT {
        return Err("Too low to drop anything");
    }
    let c = f.hold.pop().unwrap();
    let top = y + BELLY - 0.36 - c.kind.height() - 0.4;
    vehicles.push(Vehicle::new(c.kind, pos, top, heading, c.color, c.glow));
    Ok(c.kind.spec().name)
}
