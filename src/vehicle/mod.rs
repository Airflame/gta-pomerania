//! Vehicles: what all of them share (kinds, position, ground contact, collisions with the world).
//! What only cars have (driving, traffic, their models) is in `car`, what only aircraft have
//! (flight, the tractor beam, their models) in `aircraft`. Trains, which run on their own along
//! the railway's routes, are in `train`.

pub mod aircraft;
pub mod car;
#[cfg(test)]
mod tests;
pub mod train;

use crate::render::{GpuMesh, Renderer};
use crate::world::World;
use macroquad::math::{Mat4, Quat, Vec2, Vec3};
use macroquad::rand::gen_range;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum VehicleKind {
    Hatchback,
    Sedan,
    Estate,
    Van,
    Bus,
    Plane,
    Jet,
    Saucer,
}

/// Size and performance of a kind of vehicle.
pub struct VehicleSpec {
    pub length: f32,
    pub width: f32,
    /// top speed, m/s
    pub max_speed: f32,
    /// acceleration at full throttle from a standstill, m/s²
    pub acceleration: f32,
    pub wheelbase: f32,
    pub name: &'static str,
}

impl VehicleKind {
    /// Every kind, in the order of the spawn menu.
    pub const ALL: [VehicleKind; 8] = [
        VehicleKind::Hatchback,
        VehicleKind::Sedan,
        VehicleKind::Estate,
        VehicleKind::Van,
        VehicleKind::Bus,
        VehicleKind::Plane,
        VehicleKind::Jet,
        VehicleKind::Saucer,
    ];

    pub fn spec(self) -> VehicleSpec {
        let spec = |length, width, max_speed, acceleration, wheelbase, name| VehicleSpec { length, width, max_speed, acceleration, wheelbase, name };
        match self {
            VehicleKind::Hatchback => spec(4.0, 1.75, 48.0, 7.5, 2.5, "Hatchback"),
            VehicleKind::Sedan => spec(4.7, 1.82, 58.0, 9.0, 2.8, "Sedan"),
            VehicleKind::Estate => spec(4.8, 1.82, 54.0, 8.0, 2.8, "Estate"),
            VehicleKind::Van => spec(5.4, 2.0, 40.0, 5.5, 3.3, "Van"),
            VehicleKind::Bus => spec(12.0, 2.55, 26.0, 3.0, 6.0, "City bus"),
            // width is the fuselage (for collisions on the ground); the wings span 10.4 m
            VehicleKind::Plane => spec(8.0, 1.4, 75.0, 9.5, 3.0, "Prop plane"),
            // the wings span 9.4 m; max_speed is where thrust and drag meet (see `Aero::drag_factor`)
            VehicleKind::Jet => spec(12.8, 1.6, 190.0, 18.0, 5.0, "Jet"),
            VehicleKind::Saucer => spec(9.2, 9.2, aircraft::SAUCER_SPEED, 14.0, 4.0, "Flying saucer"),
        }
    }

    /// Anything that flies (has a `Flight` state).
    pub fn flies(self) -> bool {
        matches!(self, VehicleKind::Plane | VehicleKind::Jet | VehicleKind::Saucer)
    }

    /// Position in `ALL`.
    pub fn index(self) -> usize {
        VehicleKind::ALL.iter().position(|kind| *kind == self).unwrap()
    }

    /// Weight when vehicles push each other apart (relative).
    pub fn mass(self) -> f32 {
        match self {
            VehicleKind::Bus => 12.0,
            VehicleKind::Saucer => 8.0,
            VehicleKind::Van => 2.2,
            _ => 1.3,
        }
    }
}

// colours shared by the car and aircraft models
pub const GLASS: [u8; 3] = [42, 52, 64];
pub const TYRE: [u8; 3] = [28, 28, 30];
pub const TRIM: [u8; 3] = [40, 40, 44];
/// The body colour of the models, multiplied by the per-draw paint.
pub const PAINTABLE: [u8; 3] = [235, 235, 235];

/// Builds a vehicle model in local space: +x forward, y up, z right.
pub fn build_model(kind: VehicleKind, renderer: &Renderer) -> GpuMesh {
    if kind.flies() { aircraft::build_model(kind, renderer) } else { car::build_model(kind, renderer) }
}

/// Additive light around a vehicle (lamps, light on the road, underglow), tinted per draw.
pub fn build_glow(kind: VehicleKind, renderer: &Renderer) -> GpuMesh {
    if kind.flies() { aircraft::build_glow(kind, renderer) } else { car::build_glow(kind, renderer) }
}

/// How a vehicle leans with the ground under it, rad.
#[derive(Clone, Copy, Default, Debug, PartialEq, Serialize, Deserialize)]
pub struct Tilt {
    /// nose up
    pub pitch: f32,
    /// right side down
    pub roll: f32,
}

/// (Saved games keep the vehicles that are not traffic.)
#[derive(Clone, Serialize, Deserialize)]
pub struct Vehicle {
    pub kind: VehicleKind,
    pub position: Vec2,
    /// height of the wheels (the ground, a bridge, or in the air)
    pub y: f32,
    /// vertical speed while falling, m/s
    pub vertical_speed: f32,
    /// lean following the ground
    pub tilt: Tilt,
    pub heading: f32,
    pub velocity: Vec2,
    /// angle of the front wheels, rad
    pub steering: f32,
    pub color: [f32; 3],
    /// underglow colour (black = none)
    pub glow: [f32; 3],
    /// driven by the traffic AI (cars only)
    #[serde(skip)]
    pub traffic: Option<car::TrafficState>,
    pub is_player: bool,
    pub parked_time: f32,
    /// flight state (aircraft only)
    pub flight: Option<aircraft::Flight>,
    /// held in a tractor beam this frame (no physics of its own)
    #[serde(skip)]
    pub lifted: bool,
    /// driven into water deep enough to drown the engine: it no longer runs (cars only)
    pub flooded: bool,
}

/// Gravity, m/s².
pub const GRAVITY: f32 = 9.81;

/// The unit vector along `heading`.
pub fn forward(heading: f32) -> Vec2 {
    Vec2::new(heading.cos(), heading.sin())
}

const BUS_YELLOW: [f32; 3] = [0.95, 0.80, 0.18];
const SAUCER_SILVER: [f32; 3] = [0.80, 0.82, 0.88];

/// Paint for a new vehicle.
pub fn random_color(kind: VehicleKind) -> [f32; 3] {
    match kind {
        VehicleKind::Bus => BUS_YELLOW,
        VehicleKind::Saucer => SAUCER_SILVER,
        _ => car::PAINT[gen_range(0, car::PAINT.len())],
    }
}

/// Models are drawn this far above the vehicle's `y`, m.
pub const MODEL_LIFT: f32 = 0.36;
/// The wheels snap onto the ground when within this height above it, unless rising faster
/// than this.
const GROUND_SNAP: f32 = 0.3;
const MAX_SNAP_RISE: f32 = 0.5;
/// How fast the lean follows the slope (1/s), and the steepest lean, rad.
const TILT_RATE: f32 = 12.0;
const MAX_TILT: f32 = 0.5;
/// Walls are tested this far above the wheels.
const COLLISION_HEIGHT: f32 = 0.5;
/// A wall takes the speed into it and pushes back this share of it more; the vehicle keeps
/// this share of what is left.
const WALL_BOUNCE: f32 = 1.3;
const WALL_SPEED_KEPT: f32 = 0.85;

impl Vehicle {
    /// A parked vehicle, not driven by anyone, standing at height `y`.
    pub fn new(kind: VehicleKind, position: Vec2, y: f32, heading: f32, color: [f32; 3], glow: [f32; 3]) -> Vehicle {
        let flies = kind.flies();
        Vehicle {
            kind,
            position,
            y,
            vertical_speed: 0.0,
            tilt: Tilt::default(),
            heading,
            velocity: Vec2::ZERO,
            steering: 0.0,
            color,
            // aircraft use the tint for their (always-on) navigation lights
            glow: if flies { [1.0; 3] } else { glow },
            traffic: None,
            is_player: false,
            parked_time: 0.0,
            flight: flies.then(aircraft::Flight::default),
            lifted: false,
            flooded: false,
        }
    }

    /// Height above the road (0 for anything but a flying aircraft).
    pub fn altitude(&self) -> f32 {
        self.flight.as_ref().map(|flight| flight.altitude).unwrap_or(0.0)
    }

    /// Model transform: position, heading and the lean on the ground or, for aircraft in the
    /// air, pitch and roll.
    pub fn transform(&self) -> Mat4 {
        let yaw = Quat::from_rotation_y(-self.heading);
        let (pitch, roll) = match &self.flight {
            Some(flight) if flight.altitude > 0.0 => (flight.pitch, flight.roll),
            Some(flight) => (self.tilt.pitch + flight.pitch, self.tilt.roll + flight.roll),
            None => (self.tilt.pitch, self.tilt.roll),
        };
        Mat4::from_rotation_translation(yaw * Quat::from_rotation_z(pitch) * Quat::from_rotation_x(roll), Vec3::new(self.position.x, self.y + MODEL_LIFT, self.position.y))
    }

    /// Keeps the wheels on what is below (see `settle_on_ground`), and leans the vehicle with the
    /// slope.
    pub fn follow_ground(&mut self, world: &World, dt: f32) {
        if self.settle_on_ground(world, dt) {
            self.lean_with_ground(world, dt);
        }
    }

    /// The height of what the vehicle would stand on at `point`.
    fn ground_at(&self, world: &World, point: Vec2) -> f32 {
        if self.flight.is_none() { world.floor_height(point, self.y) } else { world.surface_height(point, self.y) }
    }

    /// Keeps the wheels on what is below: the ground, a bridge or a ramp (for a car, the bed
    /// under still water; aircraft rest on the water). Off an edge, the vehicle falls. Returns
    /// whether it stands.
    pub fn settle_on_ground(&mut self, world: &World, dt: f32) -> bool {
        let ground = self.ground_at(world, self.position);
        if self.y <= ground + GROUND_SNAP && self.vertical_speed <= MAX_SNAP_RISE {
            self.y = ground;
            self.vertical_speed = 0.0;
            true
        } else {
            self.vertical_speed -= GRAVITY * dt;
            self.y += self.vertical_speed * dt;
            if self.y <= ground {
                self.y = ground;
                self.vertical_speed = 0.0;
            }
            false
        }
    }

    /// Leans the vehicle, standing, with the slope under it.
    fn lean_with_ground(&mut self, world: &World, dt: f32) {
        let spec = self.kind.spec();
        let ahead = forward(self.heading);
        let right = Vec2::new(-ahead.y, ahead.x);
        let (half_wheelbase, half_width) = (spec.wheelbase * 0.5, spec.width * 0.5);
        let height_at = |point: Vec2| self.ground_at(world, point);
        let pitch = ((height_at(self.position + ahead * half_wheelbase) - height_at(self.position - ahead * half_wheelbase)) / spec.wheelbase).atan();
        let roll = ((height_at(self.position - right * half_width) - height_at(self.position + right * half_width)) / spec.width).atan();
        let follow = (TILT_RATE * dt).min(1.0);
        self.tilt.pitch += (pitch.clamp(-MAX_TILT, MAX_TILT) - self.tilt.pitch) * follow;
        self.tilt.roll += (roll.clamp(-MAX_TILT, MAX_TILT) - self.tilt.roll) * follow;
    }

    /// Speed along the heading (negative in reverse), m/s.
    pub fn speed(&self) -> f32 {
        self.velocity.dot(forward(self.heading))
    }

    /// Centres of the circles that stand for the vehicle in collisions: the front, the middle
    /// and the back, each of `collision_radius`.
    pub fn collision_circles(&self) -> [Vec2; 3] {
        let spec = self.kind.spec();
        let offset = forward(self.heading) * (spec.length * 0.5 - spec.width * 0.5);
        [self.position + offset, self.position, self.position - offset]
    }

    pub fn collision_radius(&self) -> f32 {
        self.kind.spec().width * 0.5
    }

    /// Resolves collisions with buildings; returns the impact speed.
    pub fn collide_world(&mut self, world: &World) -> f32 {
        let radius = self.collision_radius();
        let mut impact = 0.0;
        for centre in self.collision_circles() {
            let mut pushed = centre;
            let normal = world.collide_circle(&mut pushed, radius, self.y + COLLISION_HEIGHT);
            if normal != Vec2::ZERO {
                self.position += pushed - centre;
                let speed_into = self.velocity.dot(normal);
                if speed_into < 0.0 {
                    impact = f32::max(impact, -speed_into);
                    self.velocity -= normal * speed_into * WALL_BOUNCE;
                    self.velocity *= WALL_SPEED_KEPT;
                }
            }
        }
        impact
    }
}
