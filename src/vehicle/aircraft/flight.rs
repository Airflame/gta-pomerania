//! Flight models: arcade flying for the winged aircraft and hovering for the saucer.

use super::{FlightEvent, FlightInput, HoverInput, AIRBORNE, CEILING, SAUCER_SPEED};
use crate::vehicle::{forward, Vehicle, VehicleKind, GRAVITY};
use crate::world::World;
use macroquad::math::Vec2;
use std::f32::consts::TAU;

/// Wheels within this height of the ground are on it.
const ON_GROUND_TOLERANCE: f32 = 0.02;
/// The throttle lever moves this fast (1/s at full input).
const THROTTLE_RATE: f32 = 0.5;
/// The player's propeller turns this fast idling, and this much faster at full throttle (rad/s).
const PROPELLER_IDLE: f32 = 14.0;
const PROPELLER_GAIN: f32 = 50.0;
/// On the ground: rolling resistance and wheel brakes, m/s².
const ROLLING_RESISTANCE: f32 = 0.4;
const WHEEL_BRAKES: f32 = 7.0;
/// Nose-wheel steering (rad/s at full input), full from this speed up and less at speed.
const NOSE_WHEEL_STEERING: f32 = 1.1;
const NOSE_WHEEL_FULL_SPEED: f32 = 3.0;
const NOSE_WHEEL_SPEED_FALLOFF: f32 = 0.08;
/// On the ground the wings level out at this rate (rad/s), the nose lifts for take-off at this
/// rate and drops back at this one, up to this pitch.
const GROUND_LEVELLING: f32 = 2.0;
const ROTATION_RATE: f32 = 0.5;
const NOSE_DROP_RATE: f32 = 0.8;
const MAX_GROUND_PITCH: f32 = 0.25;
/// In the air: the controls keep this share of their authority at low speed; the bank follows
/// the stick at this rate (in banks per second, at least half authority).
const MIN_AUTHORITY: f32 = 0.25;
const BANK_RATE: f32 = 1.6;
const MIN_BANK_AUTHORITY: f32 = 0.5;
/// Below the stall speed the nose drops this fast (rad/s at no lift); above it extra sink dies
/// away at this rate (1/s).
const STALL_NOSE_DROP: f32 = 0.9;
const SINK_RECOVERY: f32 = 2.5;
const MAX_PITCH: f32 = 1.1;
/// Turns use at least this airspeed (m/s), plus a touch of rudder (rad/s at full stick).
const MIN_TURN_SPEED: f32 = 15.0;
const RUDDER: f32 = 0.12;
/// Taxiing down a slope keeps the wheels on the ground when not climbing faster than this, and
/// within this height of it.
const TAXI_MAX_CLIMB: f32 = 0.05;
const TAXI_MAX_HEIGHT: f32 = 1.0;
/// Landings sinking faster than this (m/s), banked more than this or nose down more than this
/// (rad) are hard.
const HARD_LANDING_SINK: f32 = -7.0;
const HARD_LANDING_BANK: f32 = 0.45;
const HARD_LANDING_PITCH: f32 = -0.2;
/// Ground contact is checked over this time step when standing still (s).
const GROUND_LEAN_STEP: f32 = 0.02;
/// Hitting a wall faster than this on the ground stops the aircraft (m/s).
const MAX_WALL_IMPACT: f32 = 12.0;
/// In the air, anything this far above the wheels in the way is a crash; low down, so is the
/// ground rising this far ahead of the plane, this much above its wheels.
const BODY_CLEARANCE: f32 = 0.6;
const TERRAIN_WARNING_ALTITUDE: f32 = 3.0;
const TERRAIN_LOOKAHEAD: f32 = 8.0;
const TERRAIN_CLEARANCE: f32 = 1.0;

/// The saucer: how fast it spins (rad/s), turns (rad/s, less at speed), goes backwards (a share
/// of its speed) and climbs (m/s); how fast its speed follows the controls (1/s).
const SAUCER_SPIN: f32 = 1.3;
const SAUCER_TURN_RATE: f32 = 1.8;
const SAUCER_TURN_FALLOFF: f32 = 0.012;
const SAUCER_REVERSE_SHARE: f32 = 0.4;
const SAUCER_CLIMB_SPEED: f32 = 16.0;
const SAUCER_RESPONSE: f32 = 1.3;
const SAUCER_CLIMB_RESPONSE: f32 = 3.0;
/// It leans into its motion (rad at top speed), following at this rate (1/s).
const SAUCER_LEAN_RATE: f32 = 4.0;
const SAUCER_PITCH_LEAN: f32 = 0.16;
const SAUCER_ROLL_LEAN: f32 = 0.22;
/// It settles on a roof it comes down onto from this little above it; something this much
/// taller than where it was is a wall it bounces off, keeping this share of its speed.
const ROOF_LANDING_TOLERANCE: f32 = 0.05;
/// Touching down on water deeper than this ditches a plane, m.
const DITCH_DEPTH: f32 = 0.5;
const WALL_STEP: f32 = 0.5;
const SAUCER_BOUNCE: f32 = 0.2;

impl Vehicle {
    /// Arcade flight model for planes and jets: throttle, pitch and bank; turns follow the bank
    /// angle. Below the stall speed the plane sinks and drops its nose.
    pub fn fly(&mut self, input: &FlightInput, dt: f32, world: &World) -> FlightEvent {
        let ground_here = world.surface_height(self.position, self.y);
        let aero = self.kind.aero();
        let Some(flight) = self.flight.as_mut() else { return FlightEvent::None };
        let on_ground = self.y <= ground_here + ON_GROUND_TOLERANCE;
        flight.throttle = (flight.throttle + input.throttle * THROTTLE_RATE * dt).clamp(0.0, 1.0);
        let spin = if self.is_player && self.kind == VehicleKind::Plane { PROPELLER_IDLE + PROPELLER_GAIN * flight.throttle } else { 0.0 };
        flight.spin = (flight.spin + spin * dt) % TAU;

        // thrust, drag and gravity along the flight path
        let thrust = flight.throttle * self.kind.spec().acceleration;
        let mut drag = aero.drag_factor * flight.speed * flight.speed;
        if on_ground {
            drag += ROLLING_RESISTANCE + if input.brake { WHEEL_BRAKES } else { 0.0 };
        }
        flight.speed = (flight.speed + (thrust - drag - GRAVITY * flight.pitch.sin()) * dt).max(0.0);

        let lift = (flight.speed / aero.stall_speed).powi(2);
        if on_ground {
            // nose-wheel steering, less at speed
            self.heading += input.roll * NOSE_WHEEL_STEERING * dt * (flight.speed / NOSE_WHEEL_FULL_SPEED).min(1.0) / (1.0 + flight.speed * NOSE_WHEEL_SPEED_FALLOFF);
            flight.roll -= flight.roll.clamp(-GROUND_LEVELLING * dt, GROUND_LEVELLING * dt);
            // lift the nose for take-off once fast enough
            if input.pitch > 0.0 && flight.speed > aero.rotation_speed {
                flight.pitch += input.pitch * ROTATION_RATE * dt;
            } else {
                flight.pitch -= NOSE_DROP_RATE * dt;
            }
            flight.pitch = flight.pitch.clamp(0.0, MAX_GROUND_PITCH);
            flight.sink_rate = 0.0;
        } else {
            let authority = (flight.speed / aero.stall_speed).clamp(MIN_AUTHORITY, 1.0);
            flight.pitch += input.pitch * aero.pitch_rate * authority * dt;
            // bank towards the stick, level out when it is released
            let rate = BANK_RATE * aero.max_bank * authority.max(MIN_BANK_AUTHORITY) * dt;
            flight.roll += (input.roll * aero.max_bank - flight.roll).clamp(-rate, rate);
            if lift < 1.0 {
                flight.sink_rate += GRAVITY * (1.0 - lift) * dt;
                flight.pitch -= (1.0 - lift) * STALL_NOSE_DROP * dt;
            } else {
                flight.sink_rate *= (-SINK_RECOVERY * dt).exp();
            }
            flight.pitch = flight.pitch.clamp(-MAX_PITCH, MAX_PITCH);
            // coordinated turn (a bit tighter than real) plus a touch of rudder
            self.heading += (aero.turn_factor * GRAVITY * flight.roll.tan() / flight.speed.max(MIN_TURN_SPEED) + input.roll * RUDDER) * dt;
        }

        let climb = flight.speed * flight.pitch.sin() - flight.sink_rate;
        self.y += climb * dt;
        let ahead = forward(self.heading);
        self.velocity = ahead * flight.speed * flight.pitch.cos();
        self.position += self.velocity * dt;
        let ground = world.surface_height(self.position, self.y);
        // taxiing down a slope keeps the wheels on the ground
        if on_ground && climb <= TAXI_MAX_CLIMB && self.y - ground < TAXI_MAX_HEIGHT {
            self.y = ground;
        }
        flight.altitude = self.y - ground;
        if flight.altitude >= CEILING {
            self.y = ground + CEILING;
            flight.altitude = CEILING;
            flight.pitch = flight.pitch.min(0.0);
        }

        let mut event = FlightEvent::None;
        // a descent that ends within the tolerance of the ground touches down now: from the next
        // step on it would count as on the ground, and the landing would go unnoticed
        let touched_down = flight.altitude <= 0.0 || (flight.altitude <= ON_GROUND_TOLERANCE && climb <= 0.0);
        // on water (its bed well under what the wheels touch) a plane sinks
        if touched_down && world.floor_height(self.position, self.y) < ground - DITCH_DEPTH {
            flight.ground();
            self.velocity = Vec2::ZERO;
            return FlightEvent::Ditched;
        }
        if touched_down {
            if !on_ground {
                let hard = climb < HARD_LANDING_SINK || flight.roll.abs() > HARD_LANDING_BANK || flight.pitch < HARD_LANDING_PITCH;
                if hard {
                    flight.ground();
                    self.velocity = Vec2::ZERO;
                    event = FlightEvent::HardLanding;
                } else {
                    event = FlightEvent::Landed;
                }
            }
            flight.altitude = 0.0;
            self.y = ground;
            self.vertical_speed = 0.0;
            flight.sink_rate = 0.0;
            flight.pitch = flight.pitch.max(0.0);
        } else if on_ground {
            event = FlightEvent::TakeOff;
        }

        let low = flight.altitude < AIRBORNE;
        if flight.altitude <= 0.0 {
            self.lean_on_ground(world, GROUND_LEAN_STEP);
        }
        if low {
            // low down: walls push back like for cars
            let impact = self.collide_world(world);
            let Some(flight) = self.flight.as_mut() else { return event };
            if impact > MAX_WALL_IMPACT {
                flight.ground();
                self.velocity = Vec2::ZERO;
                return FlightEvent::HitWall;
            }
            if impact > 0.0 {
                flight.speed = self.velocity.dot(ahead).max(0.0);
            }
        } else {
            // higher up: anything taller than the plane in the way is a crash, and so is
            // the ground rising in front of it
            let Some(flight) = self.flight.as_ref() else { return event };
            let nose = self.position + ahead * aero.nose_length;
            if [self.position, nose].iter().any(|point| self.y + BODY_CLEARANCE < world.surface_height(*point, self.y) + world.skyline.height_at(*point)) {
                return FlightEvent::Crash;
            }
            if flight.altitude < TERRAIN_WARNING_ALTITUDE && world.surface_height(self.position + ahead * TERRAIN_LOOKAHEAD, self.y) > self.y + TERRAIN_CLEARANCE {
                return FlightEvent::Crash;
            }
        }
        event
    }

    /// Flying saucer: hovers where it is left, moves along its heading with a little drift,
    /// climbs and sinks straight up and down. It stops against buildings and settles on roofs.
    pub fn hover(&mut self, input: &HoverInput, dt: f32, world: &World) -> FlightEvent {
        let player = self.is_player;
        let Some(flight) = self.flight.as_mut() else { return FlightEvent::None };
        let was_down = flight.altitude <= 0.0;
        flight.throttle = if player { 1.0 } else { 0.0 };
        flight.spin = (flight.spin + (if player { SAUCER_SPIN } else { 0.0 }) * dt) % TAU;
        let speed = self.velocity.length();
        self.heading += input.turn * SAUCER_TURN_RATE / (1.0 + speed * SAUCER_TURN_FALLOFF) * dt;
        let ahead = forward(self.heading);
        let target = ahead * input.forward * (if input.forward < 0.0 { SAUCER_REVERSE_SHARE } else { 1.0 }) * SAUCER_SPEED;
        self.velocity += (target - self.velocity) * (1.0 - (-SAUCER_RESPONSE * dt).exp());
        self.vertical_speed += (input.lift * SAUCER_CLIMB_SPEED - self.vertical_speed) * (1.0 - (-SAUCER_CLIMB_RESPONSE * dt).exp());
        if was_down && self.vertical_speed <= 0.0 {
            // standing on its legs
            self.velocity = Vec2::ZERO;
            self.vertical_speed = 0.0;
        }
        // lean into the motion: nose down going forward, into the turn
        let follow = 1.0 - (-SAUCER_LEAN_RATE * dt).exp();
        flight.pitch += (-self.velocity.dot(ahead) / SAUCER_SPEED * SAUCER_PITCH_LEAN - flight.pitch) * follow;
        flight.roll += (input.turn * (speed / SAUCER_SPEED).min(1.0) * SAUCER_ROLL_LEAN - flight.roll) * follow;
        flight.speed = self.velocity.length();

        let (old_position, old_y) = (self.position, self.y);
        self.position += self.velocity * dt;
        self.y += self.vertical_speed * dt;
        let ground = world.surface_height(self.position, self.y);
        if self.y - ground >= AIRBORNE {
            let top_at = |point: Vec2| world.surface_height(point, old_y) + world.skyline.height_at(point);
            let top = top_at(self.position);
            if self.y < top {
                if old_y >= top - ROOF_LANDING_TOLERANCE {
                    // came down onto a roof: rest on it
                    self.y = top;
                    self.vertical_speed = self.vertical_speed.max(0.0);
                } else if top > top_at(old_position) + WALL_STEP {
                    // flew into the side of something taller
                    self.position = old_position;
                    self.velocity = -self.velocity * SAUCER_BOUNCE;
                }
            }
        }
        let ground = world.surface_height(self.position, self.y);
        let Some(flight) = self.flight.as_mut() else { return FlightEvent::None };
        let mut event = FlightEvent::None;
        if self.y <= ground || (was_down && self.vertical_speed <= 0.0) {
            if !was_down {
                event = FlightEvent::Landed;
            }
            self.y = ground;
            self.vertical_speed = 0.0;
            flight.altitude = 0.0;
        } else {
            flight.altitude = self.y - ground;
            if was_down {
                event = FlightEvent::TakeOff;
            }
        }
        if flight.altitude >= CEILING {
            self.y = ground + CEILING;
            flight.altitude = CEILING;
            self.vertical_speed = self.vertical_speed.min(0.0);
        }
        if flight.altitude < AIRBORNE {
            self.collide_world(world);
        }
        event
    }

    /// Leans with the ground while standing or rolling on it, without moving up or down.
    fn lean_on_ground(&mut self, world: &World, dt: f32) {
        /// The lean follows the ground at least this fast (as a time step), s.
        const MIN_LEAN_STEP: f32 = 0.1;
        let (y, vertical_speed) = (self.y, self.vertical_speed);
        self.follow_ground(world, dt.max(MIN_LEAN_STEP));
        self.y = y;
        self.vertical_speed = vertical_speed;
    }
}
