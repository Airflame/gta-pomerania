//! What the vehicles around mean to a pedestrian: nothing, a car to wait for before stepping onto
//! the road, one to jump out of the way of, or a hit.

use super::pedestrian::RADIUS;
use crate::game::SAME_LEVEL;
use crate::vehicle::aircraft::AIRBORNE;
use crate::vehicle::{forward, Vehicle};
use crate::world::perp;
use macroquad::prelude::*;

/// Vehicles slower than this are no danger, m/s; those faster than the second make people jump.
const MIN_DANGEROUS_SPEED: f32 = 1.0;
const MIN_FRIGHTENING_SPEED: f32 = 6.0;
/// People wait for a car if the point this far ahead of them (m) is on its way within this time
/// (s) and they are not on it yet; its way is this much wider on each side than it, m.
const STEP_AHEAD: f32 = 1.6;
const WAITING_TIME: f32 = 2.0;
const WAY_MARGIN: f32 = 0.6;
/// They jump if it would hit them within this time, s.
const DODGE_TIME: f32 = 1.3;
/// Hit by something moving into them faster than this, people fall; slower, or brushed by its
/// side, they are pushed aside, m/s.
const KNOCK_DOWN_SPEED: f32 = 4.5;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Danger {
    None,
    /// a car is coming along the road ahead
    Wait,
    /// a car is coming at them: away from its way, in this direction (a unit vector)
    Dodge(Vec2),
}

/// A vehicle on the ground, as people see it.
pub struct Hazard {
    position: Vec2,
    y: f32,
    velocity: Vec2,
    /// which way it moves (or faces, standing), and how fast, m/s
    ahead: Vec2,
    speed: f32,
    half_length: f32,
    half_width: f32,
    circles: [Vec2; 3],
}

impl Hazard {
    /// None for what flies over the people.
    pub fn of(vehicle: &Vehicle) -> Option<Hazard> {
        let spec = vehicle.kind.spec();
        let speed = vehicle.velocity.length();
        (vehicle.altitude() < AIRBORNE).then(|| Hazard {
            position: vehicle.position,
            y: vehicle.y,
            velocity: vehicle.velocity,
            ahead: if speed > MIN_DANGEROUS_SPEED { vehicle.velocity / speed } else { forward(vehicle.heading) },
            speed,
            half_length: spec.length * 0.5,
            half_width: spec.width * 0.5,
            circles: vehicle.collision_circles(),
        })
    }

    /// Is it on the level of someone at height `y`?
    fn level_with(&self, y: f32) -> bool {
        (self.y - y).abs() < SAME_LEVEL
    }

    /// The danger it is to someone at `position` about to walk along `way_ahead` (a unit vector).
    fn danger(&self, position: Vec2, way_ahead: Vec2) -> Danger {
        if self.speed < MIN_DANGEROUS_SPEED {
            return Danger::None;
        }
        let right = perp(self.ahead);
        let half_way = self.half_width + WAY_MARGIN;
        let offset = position - self.position;
        let (along, sideways) = (offset.dot(self.ahead), offset.dot(right));
        if sideways.abs() < half_way {
            let reach = self.half_length + self.speed * DODGE_TIME;
            // (already on its way: they go on, and it stops for them, unless it is too fast)
            return if self.speed > MIN_FRIGHTENING_SPEED && along > 0.0 && along < reach { Danger::Dodge(right * 1f32.copysign(sideways)) } else { Danger::None };
        }
        let step = offset + way_ahead * STEP_AHEAD;
        let (step_along, step_sideways) = (step.dot(self.ahead), step.dot(right));
        let coming = step_along > -self.half_length - RADIUS && step_along < self.half_length + self.speed * WAITING_TIME;
        if coming && step_sideways.abs() < half_way { Danger::Wait } else { Danger::None }
    }

    /// The push out of it for someone at `position` (zero if it does not touch them).
    fn push(&self, position: Vec2) -> Vec2 {
        let reach = self.half_width + RADIUS;
        let mut pushed = position;
        for centre in self.circles {
            let offset = pushed - centre;
            if offset.length_squared() < reach * reach && offset.length_squared() > 1e-6 {
                pushed = centre + offset.normalize() * reach;
            }
        }
        pushed - position
    }
}

/// The worst danger of the `hazards` to someone at `position` (and height `y`) walking along
/// `way_ahead`.
pub fn danger(hazards: &[Hazard], position: Vec2, y: f32, way_ahead: Vec2) -> Danger {
    let mut worst = Danger::None;
    for hazard in hazards.iter().filter(|hazard| hazard.level_with(y)) {
        match hazard.danger(position, way_ahead) {
            Danger::None => {}
            Danger::Wait => worst = Danger::Wait,
            dodge => return dodge,
        }
    }
    worst
}

/// What touching the `hazards` does to someone at `position` (and height `y`): the push out of
/// them, and the velocity of one that hits them hard enough to knock them down.
pub fn contact(hazards: &[Hazard], position: Vec2, y: f32) -> (Vec2, Option<Vec2>) {
    let mut pushed = position;
    let mut knocked = None;
    for hazard in hazards.iter().filter(|hazard| hazard.level_with(y)) {
        let push = hazard.push(pushed);
        if push == Vec2::ZERO {
            continue;
        }
        pushed += push;
        if hazard.velocity.dot(push.normalize_or_zero()) > KNOCK_DOWN_SPEED {
            knocked = Some(hazard.velocity);
        }
    }
    (pushed - position, knocked)
}
