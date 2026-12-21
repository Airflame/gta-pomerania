//! One pedestrian: walking their route, stopping now and then, waiting for cars at the kerb,
//! jumping out of the way of those that come at them, and knocked down by those that hit them
//! (to get up again a moment later).

use super::danger::Danger;
use super::looks::LOOKS;
use super::route::Route;
use crate::game::on_foot::COLLISION_HEIGHT;
use crate::game::person::{Gait, HIP_HEIGHT};
use crate::game::spawn_area::Place;
use crate::geometry::{lerp_angle, smoothstep};
use crate::vehicle::forward;
use crate::world::World;
use macroquad::prelude::*;
use macroquad::rand::gen_range;
use std::f32::consts::{FRAC_PI_2, TAU};

/// How fast people walk, m/s, from this to this; and the share of them who are out for a run, at
/// these speeds.
const WALKING_SPEEDS: (f32, f32) = (1.1, 1.7);
const JOGGER_SHARE: f32 = 0.05;
const JOGGING_SPEEDS: (f32, f32) = (2.6, 3.4);
/// People are this many times as tall as the player, from this to this.
const SIZES: (f32, f32) = (0.9, 1.06);
/// How fast they speed up and slow down, m/s², and turn (1/s).
const ACCELERATION: f32 = 4.0;
const TURN_RATE: f32 = 7.0;
/// Jumping out of the way of a car: so fast, m/s, and quick to start (and to stop at the kerb),
/// m/s².
const DODGE_SPEED: f32 = 5.0;
const QUICK_ACCELERATION: f32 = 18.0;
/// At the end of an edge this share of them stop for a while, s (from this to this).
const PAUSE_SHARE: f32 = 0.03;
const PAUSE_TIMES: (f32, f32) = (4.0, 15.0);
/// Nobody waits for a gap in the traffic longer than this, s: then the cars have to stop.
const MAX_WAIT: f32 = 10.0;
/// Held up (getting ahead at less than this share of their speed) for this long, s, they turn
/// back.
const HELD_UP_SHARE: f32 = 0.35;
const MAX_HELD_UP_TIME: f32 = 2.5;
/// The height of the soles follows the surface walked on at this rate (1/s).
const LIFT_RATE: f32 = 8.0;
/// Limbs swinging less than this share (see `Gait::motion`) count as still.
const STILL_MOTION: f32 = 0.01;
/// People are circles this wide against walls and vehicles, m.
pub const RADIUS: f32 = 0.3;

// Knocked down by a vehicle.
/// They are thrown at this share of its speed, at most this fast (m/s), and slide to a stop at
/// this rate (1/s).
const THROW_SHARE: f32 = 0.7;
const MAX_THROW_SPEED: f32 = 11.0;
const SLIDE_STOPPING_RATE: f32 = 2.2;
/// Falling takes this long, s; they lie until this time after the hit, and are up again at this
/// one.
const FALL_TIME: f32 = 0.45;
const LIE_UNTIL: f32 = 3.5;
const UP_AT: f32 = 4.8;
/// Lying, the middle of the body is this far above the ground, m.
const LYING_HEIGHT: f32 = 0.13;

/// Lying on the ground, or falling or getting up.
#[derive(Clone, Copy, Debug)]
struct Fall {
    /// since the hit, s
    time: f32,
    /// how fast they still slide, m/s
    velocity: Vec2,
    /// which way they fell (a unit vector)
    direction: Vec2,
}

impl Fall {
    /// How far they are down: 0 upright, 1 lying.
    fn depth(&self) -> f32 {
        smoothstep(0.0, FALL_TIME, self.time) * (1.0 - smoothstep(LIE_UNTIL, UP_AT, self.time))
    }
}

pub struct Pedestrian {
    pub position: Vec2,
    /// the height of what they walk on, and how far above it the soles are drawn, m
    pub y: f32,
    lift: f32,
    heading: f32,
    pub gait: Gait,
    /// which of the `LOOKS` is theirs
    pub look: usize,
    /// how tall they are, as a share of the player's height
    size: f32,
    /// the speed they like to walk at, and the one they walk at now, m/s
    pace: f32,
    speed: f32,
    route: Route,
    /// how much longer they stand about, how long they have waited for cars and have been held
    /// up by something, s
    pause: f32,
    waited: f32,
    held_up: f32,
    fall: Option<Fall>,
    /// there is no way on from where they are
    pub lost: bool,
}

impl Pedestrian {
    /// Someone at a place on the walkways, on either side and looking anyhow; None if a wall stands
    /// there.
    pub fn at(world: &World, place: Place) -> Option<Pedestrian> {
        let side = if gen_range(0.0, 1.0) < 0.5 { 1.0 } else { -1.0 };
        let (route, position) = Route::begin(world, place, side, gen_range(0.0, 1.0))?;
        let mut clear = position;
        let y = world.surface_height(position, world.walkways.nodes[place.from as usize].y);
        if world.collide_circle(&mut clear, RADIUS, y + COLLISION_HEIGHT) != Vec2::ZERO {
            return None;
        }
        let (slowest, fastest) = if gen_range(0.0, 1.0) < JOGGER_SHARE { JOGGING_SPEEDS } else { WALKING_SPEEDS };
        let pace = gen_range(slowest, fastest);
        let ahead = route.target(position) - position;
        Some(Pedestrian {
            position,
            y,
            lift: route.walkway(world).lift,
            heading: ahead.y.atan2(ahead.x),
            gait: Gait { phase: gen_range(0.0, TAU), pace, motion: 1.0, ..Gait::new() },
            look: gen_range(0, LOOKS.len()),
            size: gen_range(SIZES.0, SIZES.1),
            pace,
            speed: pace,
            route,
            pause: 0.0,
            waited: 0.0,
            held_up: 0.0,
            fall: None,
            lost: false,
        })
    }

    /// Where they are going: the unit direction they walk in (or would, standing still).
    pub fn way_ahead(&self) -> Vec2 {
        (self.route.target(self.position) - self.position).try_normalize().unwrap_or_else(|| forward(self.heading))
    }

    pub fn is_down(&self) -> bool {
        self.fall.is_some()
    }

    /// Do they move, so that their shadow does?
    pub fn is_moving(&self) -> bool {
        self.gait.motion > STILL_MOTION || self.is_down()
    }

    /// Knocks them down, hit by something moving at `velocity` (m/s).
    pub fn knock_down(&mut self, velocity: Vec2) {
        let velocity = (velocity * THROW_SHARE).clamp_length_max(MAX_THROW_SPEED);
        self.fall = Some(Fall { time: 0.0, velocity, direction: velocity.try_normalize().unwrap_or(Vec2::X) });
        self.speed = 0.0;
    }

    /// One step `dt` seconds long, with the `danger` the traffic is to them.
    pub fn update(&mut self, dt: f32, world: &World, danger: Danger) {
        if let Some(mut fall) = self.fall.take() {
            fall.time += dt;
            fall.velocity *= (-SLIDE_STOPPING_RATE * dt).exp();
            self.gait.advance(Vec2::ZERO, dt);
            self.step(fall.velocity * dt, dt, world);
            self.fall = (fall.time < UP_AT).then_some(fall);
            return;
        }
        if danger == Danger::None {
            self.waited = 0.0;
        }
        let (direction, wanted, acceleration) = match danger {
            Danger::Dodge(direction) => (direction, DODGE_SPEED, QUICK_ACCELERATION),
            Danger::Wait if self.waited < MAX_WAIT => {
                self.waited += dt;
                (self.way_ahead(), 0.0, QUICK_ACCELERATION)
            }
            _ => {
                self.pause = (self.pause - dt).max(0.0);
                (self.way_ahead(), if self.pause > 0.0 || self.lost { 0.0 } else { self.pace }, ACCELERATION)
            }
        };
        self.speed += (wanted - self.speed).clamp(-acceleration * dt, acceleration * dt);
        self.heading = lerp_angle(self.heading, direction.y.atan2(direction.x), (TURN_RATE * dt).min(1.0));
        let before = self.position;
        self.step(direction * self.speed * dt, dt, world);
        self.gait.advance(Vec2::new(self.speed, 0.0), dt);
        // a wall or a parked car in the way
        let held_up = wanted > 0.0 && (self.position - before).dot(direction) < self.speed * dt * HELD_UP_SHARE;
        self.held_up = if held_up { self.held_up + dt } else { 0.0 };
        if !self.lost {
            self.follow_route(world);
        }
    }

    /// Moves by `movement`, kept out of the walls and on the ground.
    fn step(&mut self, movement: Vec2, dt: f32, world: &World) {
        self.position += movement;
        world.collide_circle(&mut self.position, RADIUS, self.y + COLLISION_HEIGHT);
        self.y = world.surface_height(self.position, self.y);
        self.lift += (self.route.walkway(world).lift - self.lift) * (LIFT_RATE * dt).min(1.0);
    }

    /// Goes on to the next edge at the end of this one, or turns back when held up too long.
    fn follow_route(&mut self, world: &World) {
        let next = if self.held_up > MAX_HELD_UP_TIME {
            self.held_up = 0.0;
            self.route.turn_back(world, self.position)
        } else if self.route.arrived(self.position) {
            if gen_range(0.0, 1.0) < PAUSE_SHARE {
                self.pause = gen_range(PAUSE_TIMES.0, PAUSE_TIMES.1);
            }
            self.route.go_on(world, self.position).or_else(|| self.route.turn_back(world, self.position))
        } else {
            return;
        };
        match next {
            Some(route) => self.route = route,
            None => self.lost = true,
        }
    }

    /// Where the body is: the transform of the point between the soles (see `Pose::new`).
    pub fn root(&self) -> Mat4 {
        let upright = Quat::from_rotation_y(-self.heading);
        let foot = Vec3::new(self.position.x, self.y + self.lift, self.position.y);
        let Some(fall) = &self.fall else { return Mat4::from_scale_rotation_translation(Vec3::splat(self.size), upright, foot) };
        // tipped over the way they fell, about the hips, which go down to the ground
        let depth = fall.depth();
        let direction = Vec3::new(fall.direction.x, 0.0, fall.direction.y);
        let tipped = Quat::from_axis_angle(Vec3::Y.cross(direction), FRAC_PI_2 * depth);
        let hip_height = HIP_HEIGHT * self.size;
        let hips = foot + Vec3::Y * (hip_height + (LYING_HEIGHT - hip_height) * depth);
        Mat4::from_scale_rotation_translation(Vec3::splat(self.size), tipped * upright, hips - tipped * Vec3::Y * hip_height)
    }
}
