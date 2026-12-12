//! Arcade driving physics: engine, brakes, steering, grip and slopes.

use super::Input;
use crate::vehicle::{forward, Vehicle, G};
use crate::world::World;
use macroquad::math::Vec2;

impl Vehicle {
    /// Arcade physics step for player-controlled (or coasting) vehicles. `traction` is the grip
    /// of the road as a share of the dry grip (wet and snowy roads are slippery, see `weather`):
    /// the tyres spin, brake and hold the corners less.
    pub fn physics(&mut self, inp: &Input, dt: f32, world: &World, traction: f32) -> f32 {
        let s = self.kind.spec();
        let fwd = forward(self.heading);
        let right = Vec2::new(-fwd.y, fwd.x);
        let mut vf = self.vel.dot(fwd);
        let mut vr = self.vel.dot(right);

        // engine / brakes
        if inp.throttle > 0.0 {
            if vf < -0.5 {
                vf += 14.0 * dt; // braking from reverse
            } else {
                let k = (1.0 - vf / s.max_speed).max(0.0);
                vf += s.accel * inp.throttle * (0.35 + 0.65 * k) * (0.55 + 0.45 * traction) * dt * if vf < s.max_speed { 1.0 } else { 0.0 };
            }
        }
        if inp.brake > 0.0 {
            if vf > 0.5 {
                vf -= 15.0 * (0.45 + 0.55 * traction) * inp.brake * dt;
            } else {
                vf = (vf - s.accel * 0.6 * dt).max(-11.0);
            }
        }
        // rolling resistance + aero drag
        let drag = 0.35 + 0.0009 * vf * vf;
        if vf.abs() < drag * dt {
            if inp.throttle == 0.0 && inp.brake == 0.0 {
                vf = 0.0;
            }
        } else {
            vf -= vf.signum() * drag * dt;
        }
        if inp.handbrake {
            vf -= vf.signum() * (6.0 * dt).min(vf.abs());
        }

        // steering (less lock at speed)
        let max_steer = 0.62 / (1.0 + vf.abs() * 0.06);
        let target = inp.steer * max_steer;
        let rate = 3.0 * dt;
        self.steer += (target - self.steer).clamp(-rate, rate);
        let yaw = vf / s.wheelbase * self.steer.tan();
        let yaw = if inp.handbrake { yaw * 1.45 } else { yaw };
        self.heading += yaw * dt;

        // lateral grip
        let grip = if inp.handbrake { 1.4 * (0.6 + 0.4 * traction) } else { 9.0 * traction };
        vr *= (-grip * dt).exp();

        let fwd2 = forward(self.heading);
        let right2 = Vec2::new(-fwd2.y, fwd2.x);
        // gravity along a slope (only when it is steep enough to matter)
        let slope = self.tilt.0.sin();
        if slope.abs() > 0.02 && (inp.throttle > 0.0 || inp.brake > 0.0 || vf.abs() > 1.0) {
            vf -= G * slope * 0.6 * dt;
        }
        self.vel = fwd2 * vf + right2 * vr;
        self.pos += self.vel * dt;
        let impact = self.collide_world(world);
        self.follow_ground(world, dt);
        impact
    }
}
