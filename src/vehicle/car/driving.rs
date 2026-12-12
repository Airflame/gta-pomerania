//! Arcade driving physics: engine, brakes, steering, grip and slopes.

use super::DriveInput;
use crate::vehicle::{forward, Vehicle, GRAVITY};
use crate::world::World;
use macroquad::math::Vec2;

/// Rolling the other way faster than this, the throttle (or the brake) brakes, m/s.
const DIRECTION_CHANGE_SPEED: f32 = 0.5;
/// The throttle brakes a car rolling backwards this hard, m/s².
const REVERSE_BRAKING: f32 = 14.0;
/// The engine pulls with this share of its acceleration at top speed, and this much more from a
/// standstill.
const ENGINE_PULL_AT_TOP_SPEED: f32 = 0.35;
const ENGINE_PULL_GAIN: f32 = 0.65;
/// On a road without grip the wheels spin and pull with this share, and this much more with full grip.
const SPINNING_PULL: f32 = 0.55;
const GRIP_PULL_GAIN: f32 = 0.45;
/// Brakes, m/s², working with this share without grip and this much more with full grip.
const BRAKING: f32 = 15.0;
const SLIDING_BRAKING: f32 = 0.45;
const GRIP_BRAKING_GAIN: f32 = 0.55;
/// Reversing: this share of the acceleration, up to a top speed, m/s.
const REVERSE_ACCELERATION_SHARE: f32 = 0.6;
const MAX_REVERSE_SPEED: f32 = 11.0;
/// Rolling resistance, m/s², and air drag per speed squared.
const ROLLING_RESISTANCE: f32 = 0.35;
const AIR_DRAG: f32 = 0.0009;
/// The handbrake slows the car this hard, m/s².
const HANDBRAKE_BRAKING: f32 = 6.0;
/// Steering lock (rad), less at speed; how fast the wheels turn (rad/s).
const MAX_STEERING: f32 = 0.62;
const STEERING_SPEED_FALLOFF: f32 = 0.06;
const STEERING_RATE: f32 = 3.0;
/// With the handbrake on the car turns this much more sharply.
const HANDBRAKE_YAW: f32 = 1.45;
/// How fast sideways sliding dies away (1/s): with grip, and with the handbrake on (with this
/// share without grip and this much more with full grip).
const LATERAL_GRIP: f32 = 9.0;
const HANDBRAKE_GRIP: f32 = 1.4;
const HANDBRAKE_SLIDING_GRIP: f32 = 0.6;
const HANDBRAKE_GRIP_GAIN: f32 = 0.4;
/// Slopes steeper than this (as a sine) pull a car that is driven or rolling faster than this
/// (m/s), with this share of gravity.
const MIN_SLOPE: f32 = 0.02;
const MIN_ROLLING_SPEED: f32 = 1.0;
const SLOPE_PULL: f32 = 0.6;

impl Vehicle {
    /// Arcade physics step for player-controlled (or coasting) vehicles. `traction` is the grip
    /// of the road as a share of the dry grip (wet and snowy roads are slippery, see `weather`):
    /// the tyres spin, brake and hold the corners less. Returns the impact speed of a collision.
    pub fn drive(&mut self, input: &DriveInput, dt: f32, world: &World, traction: f32) -> f32 {
        let spec = self.kind.spec();
        let ahead = forward(self.heading);
        let right = Vec2::new(-ahead.y, ahead.x);
        let mut forward_speed = self.velocity.dot(ahead);
        let mut sideways_speed = self.velocity.dot(right);

        // engine / brakes
        if input.throttle > 0.0 {
            if forward_speed < -DIRECTION_CHANGE_SPEED {
                forward_speed += REVERSE_BRAKING * dt;
            } else {
                let headroom = (1.0 - forward_speed / spec.max_speed).max(0.0);
                let below_top_speed = if forward_speed < spec.max_speed { 1.0 } else { 0.0 };
                forward_speed += spec.acceleration
                    * input.throttle
                    * (ENGINE_PULL_AT_TOP_SPEED + ENGINE_PULL_GAIN * headroom)
                    * (SPINNING_PULL + GRIP_PULL_GAIN * traction)
                    * dt
                    * below_top_speed;
            }
        }
        if input.brake > 0.0 {
            if forward_speed > DIRECTION_CHANGE_SPEED {
                forward_speed -= BRAKING * (SLIDING_BRAKING + GRIP_BRAKING_GAIN * traction) * input.brake * dt;
            } else {
                forward_speed = (forward_speed - spec.acceleration * REVERSE_ACCELERATION_SHARE * dt).max(-MAX_REVERSE_SPEED);
            }
        }
        // rolling resistance + aero drag
        let drag = ROLLING_RESISTANCE + AIR_DRAG * forward_speed * forward_speed;
        if forward_speed.abs() < drag * dt {
            if input.throttle == 0.0 && input.brake == 0.0 {
                forward_speed = 0.0;
            }
        } else {
            forward_speed -= forward_speed.signum() * drag * dt;
        }
        if input.handbrake {
            forward_speed -= forward_speed.signum() * (HANDBRAKE_BRAKING * dt).min(forward_speed.abs());
        }

        // steering (less lock at speed)
        let max_steering = MAX_STEERING / (1.0 + forward_speed.abs() * STEERING_SPEED_FALLOFF);
        let target = input.steering * max_steering;
        let rate = STEERING_RATE * dt;
        self.steering += (target - self.steering).clamp(-rate, rate);
        let yaw_rate = forward_speed / spec.wheelbase * self.steering.tan();
        let yaw_rate = if input.handbrake { yaw_rate * HANDBRAKE_YAW } else { yaw_rate };
        self.heading += yaw_rate * dt;

        // lateral grip
        let grip = if input.handbrake { HANDBRAKE_GRIP * (HANDBRAKE_SLIDING_GRIP + HANDBRAKE_GRIP_GAIN * traction) } else { LATERAL_GRIP * traction };
        sideways_speed *= (-grip * dt).exp();

        let new_ahead = forward(self.heading);
        let new_right = Vec2::new(-new_ahead.y, new_ahead.x);
        // gravity along a slope (only when it is steep enough to matter)
        let slope = self.tilt.pitch.sin();
        if slope.abs() > MIN_SLOPE && (input.throttle > 0.0 || input.brake > 0.0 || forward_speed.abs() > MIN_ROLLING_SPEED) {
            forward_speed -= GRAVITY * slope * SLOPE_PULL * dt;
        }
        self.velocity = new_ahead * forward_speed + new_right * sideways_speed;
        self.position += self.velocity * dt;
        let impact = self.collide_world(world);
        self.follow_ground(world, dt);
        impact
    }
}
