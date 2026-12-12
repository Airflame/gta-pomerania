//! Flight models: arcade flying for the winged aircraft and hovering for the saucer.

use super::{FlyEvent, FlyInput, HoverInput, AIRBORNE, CEILING, SAUCER_SPEED};
use crate::vehicle::{forward, Kind, Vehicle, G};
use crate::world::World;
use macroquad::math::Vec2;

impl Vehicle {
    /// Arcade flight model for planes and jets: throttle, pitch and bank; turns follow the bank
    /// angle. Below the stall speed the plane sinks and drops its nose.
    pub fn fly(&mut self, inp: &FlyInput, dt: f32, world: &World) -> FlyEvent {
        let ground_here = world.ground_y(self.pos, self.y);
        let aero = self.kind.aero();
        let Some(f) = self.flight.as_mut() else { return FlyEvent::None };
        let on_ground = self.y <= ground_here + 0.02;
        f.throttle = (f.throttle + inp.throttle * 0.5 * dt).clamp(0.0, 1.0);
        let spin = if self.is_player && self.kind == Kind::Plane { 14.0 + 50.0 * f.throttle } else { 0.0 };
        f.prop = (f.prop + spin * dt) % std::f32::consts::TAU;

        // thrust, drag and gravity along the flight path
        let thrust = f.throttle * self.kind.spec().accel;
        let mut drag = aero.drag * f.speed * f.speed;
        if on_ground {
            drag += 0.4 + if inp.brake { 7.0 } else { 0.0 };
        }
        f.speed = (f.speed + (thrust - drag - G * f.pitch.sin()) * dt).max(0.0);

        let lift = (f.speed / aero.stall).powi(2);
        if on_ground {
            // nose-wheel steering, less at speed
            self.heading += inp.roll * 1.1 * dt * (f.speed / 3.0).min(1.0) / (1.0 + f.speed * 0.08);
            f.roll -= f.roll.clamp(-2.0 * dt, 2.0 * dt);
            // lift the nose for take-off once fast enough
            if inp.pitch > 0.0 && f.speed > aero.rotate {
                f.pitch += inp.pitch * 0.5 * dt;
            } else {
                f.pitch -= 0.8 * dt;
            }
            f.pitch = f.pitch.clamp(0.0, 0.25);
            f.sink = 0.0;
        } else {
            let authority = (f.speed / aero.stall).clamp(0.25, 1.0);
            f.pitch += inp.pitch * aero.pitch_rate * authority * dt;
            // bank towards the stick, level out when it is released
            let rate = 1.6 * aero.bank * authority.max(0.5) * dt;
            f.roll += (inp.roll * aero.bank - f.roll).clamp(-rate, rate);
            if lift < 1.0 {
                f.sink += G * (1.0 - lift) * dt;
                f.pitch -= (1.0 - lift) * 0.9 * dt;
            } else {
                f.sink *= (-2.5 * dt).exp();
            }
            f.pitch = f.pitch.clamp(-1.1, 1.1);
            // coordinated turn (a bit tighter than real) plus a touch of rudder
            self.heading += (aero.turn * G * f.roll.tan() / f.speed.max(15.0) + inp.roll * 0.12) * dt;
        }

        let climb = f.speed * f.pitch.sin() - f.sink;
        self.y += climb * dt;
        let fwd = forward(self.heading);
        self.vel = fwd * f.speed * f.pitch.cos();
        self.pos += self.vel * dt;
        let g = world.ground_y(self.pos, self.y);
        // taxiing down a slope keeps the wheels on the ground
        if on_ground && climb <= 0.05 && self.y - g < 1.0 {
            self.y = g;
        }
        f.alt = self.y - g;
        if f.alt >= CEILING {
            self.y = g + CEILING;
            f.alt = CEILING;
            f.pitch = f.pitch.min(0.0);
        }

        let mut ev = FlyEvent::None;
        if f.alt <= 0.0 {
            if !on_ground {
                let hard = climb < -7.0 || f.roll.abs() > 0.45 || f.pitch < -0.2;
                if hard {
                    f.ground();
                    self.vel = Vec2::ZERO;
                    ev = FlyEvent::HardLanding;
                } else {
                    ev = FlyEvent::Landed;
                }
            }
            f.alt = 0.0;
            self.y = g;
            self.vy = 0.0;
            f.sink = 0.0;
            f.pitch = f.pitch.max(0.0);
        } else if on_ground {
            ev = FlyEvent::TakeOff;
        }

        let low = f.alt < AIRBORNE;
        if f.alt <= 0.0 {
            self.lean_on_ground(world, 0.02);
        }
        if low {
            // low down: walls push back like for cars
            let impact = self.collide_world(world);
            let Some(f) = self.flight.as_mut() else { return ev };
            if impact > 12.0 {
                f.ground();
                self.vel = Vec2::ZERO;
                return FlyEvent::HitWall;
            }
            if impact > 0.0 {
                f.speed = self.vel.dot(fwd).max(0.0);
            }
        } else {
            // higher up: anything taller than the plane in the way is a crash, and so is
            // the ground rising in front of it
            let Some(f) = self.flight.as_ref() else { return ev };
            let nose = self.pos + fwd * aero.nose;
            if [self.pos, nose].iter().any(|p| self.y + 0.6 < world.ground_y(*p, self.y) + world.skyline.at(*p)) {
                return FlyEvent::Crash;
            }
            if f.alt < 3.0 && world.ground_y(self.pos + fwd * 8.0, self.y) > self.y + 1.0 {
                return FlyEvent::Crash;
            }
        }
        ev
    }

    /// Flying saucer: hovers where it is left, moves along its heading with a little drift,
    /// climbs and sinks straight up and down. It stops against buildings and settles on roofs.
    pub fn hover(&mut self, inp: &HoverInput, dt: f32, world: &World) -> FlyEvent {
        let player = self.is_player;
        let Some(f) = self.flight.as_mut() else { return FlyEvent::None };
        let was_down = f.alt <= 0.0;
        f.throttle = if player { 1.0 } else { 0.0 };
        f.prop = (f.prop + (if player { 1.3 } else { 0.0 }) * dt) % std::f32::consts::TAU;
        let speed = self.vel.length();
        self.heading += inp.turn * 1.8 / (1.0 + speed * 0.012) * dt;
        let fwd = forward(self.heading);
        let target = fwd * inp.forward * (if inp.forward < 0.0 { 0.4 } else { 1.0 }) * SAUCER_SPEED;
        self.vel += (target - self.vel) * (1.0 - (-1.3 * dt).exp());
        self.vy += (inp.lift * 16.0 - self.vy) * (1.0 - (-3.0 * dt).exp());
        if was_down && self.vy <= 0.0 {
            // standing on its legs
            self.vel = Vec2::ZERO;
            self.vy = 0.0;
        }
        // lean into the motion: nose down going forward, into the turn
        let k = 1.0 - (-4.0 * dt).exp();
        f.pitch += (-self.vel.dot(fwd) / SAUCER_SPEED * 0.16 - f.pitch) * k;
        f.roll += (inp.turn * (speed / SAUCER_SPEED).min(1.0) * 0.22 - f.roll) * k;
        f.speed = self.vel.length();

        let (old_pos, old_y) = (self.pos, self.y);
        self.pos += self.vel * dt;
        self.y += self.vy * dt;
        let g = world.ground_y(self.pos, self.y);
        if self.y - g >= AIRBORNE {
            let top_at = |p: Vec2| world.ground_y(p, old_y) + world.skyline.at(p);
            let top = top_at(self.pos);
            if self.y < top {
                if old_y >= top - 0.05 {
                    // came down onto a roof: rest on it
                    self.y = top;
                    self.vy = self.vy.max(0.0);
                } else if top > top_at(old_pos) + 0.5 {
                    // flew into the side of something taller
                    self.pos = old_pos;
                    self.vel = -self.vel * 0.2;
                }
            }
        }
        let g = world.ground_y(self.pos, self.y);
        let Some(f) = self.flight.as_mut() else { return FlyEvent::None };
        let mut ev = FlyEvent::None;
        if self.y <= g || (was_down && self.vy <= 0.0) {
            if !was_down {
                ev = FlyEvent::Landed;
            }
            self.y = g;
            self.vy = 0.0;
            f.alt = 0.0;
        } else {
            f.alt = self.y - g;
            if was_down {
                ev = FlyEvent::TakeOff;
            }
        }
        if f.alt >= CEILING {
            self.y = g + CEILING;
            f.alt = CEILING;
            self.vy = self.vy.min(0.0);
        }
        if f.alt < AIRBORNE {
            self.collide_world(world);
        }
        ev
    }

    /// Lean with the ground while standing or rolling on it.
    fn lean_on_ground(&mut self, world: &World, dt: f32) {
        let (y, vy) = (self.y, self.vy);
        self.follow_ground(world, dt.max(0.1));
        self.y = y;
        self.vy = vy;
    }
}
