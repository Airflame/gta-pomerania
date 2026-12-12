//! Vehicles: what all of them share (kinds, position, ground contact, collisions with the world).
//! What only cars have (driving, traffic, their models) is in `car`, what only aircraft have
//! (flight, the tractor beam, their models) in `aircraft`.

use crate::aircraft;
use crate::car;
use crate::render::{GpuMesh, MeshBuilder, Renderer};
use crate::world::World;
use macroquad::math::{Mat4, Quat, Vec2, Vec3};
use macroquad::rand::gen_range;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Hatchback,
    Sedan,
    Estate,
    Van,
    Bus,
    Plane,
    Jet,
    Saucer,
}

pub const KINDS: [Kind; 8] = [Kind::Hatchback, Kind::Sedan, Kind::Estate, Kind::Van, Kind::Bus, Kind::Plane, Kind::Jet, Kind::Saucer];

pub struct Spec {
    pub length: f32,
    pub width: f32,
    pub max_speed: f32,
    pub accel: f32,
    pub wheelbase: f32,
    pub name: &'static str,
}

impl Kind {
    pub fn spec(self) -> Spec {
        match self {
            Kind::Hatchback => Spec { length: 4.0, width: 1.75, max_speed: 48.0, accel: 7.5, wheelbase: 2.5, name: "Hatchback" },
            Kind::Sedan => Spec { length: 4.7, width: 1.82, max_speed: 58.0, accel: 9.0, wheelbase: 2.8, name: "Sedan" },
            Kind::Estate => Spec { length: 4.8, width: 1.82, max_speed: 54.0, accel: 8.0, wheelbase: 2.8, name: "Estate" },
            Kind::Van => Spec { length: 5.4, width: 2.0, max_speed: 40.0, accel: 5.5, wheelbase: 3.3, name: "Van" },
            Kind::Bus => Spec { length: 12.0, width: 2.55, max_speed: 26.0, accel: 3.0, wheelbase: 6.0, name: "City bus" },
            // width is the fuselage (for collisions on the ground); the wings span 10.4 m
            Kind::Plane => Spec { length: 8.0, width: 1.4, max_speed: 75.0, accel: 9.5, wheelbase: 3.0, name: "Prop plane" },
            // the wings span 9.4 m; max_speed is where thrust and drag meet (see `Aero::drag`)
            Kind::Jet => Spec { length: 12.8, width: 1.6, max_speed: 190.0, accel: 18.0, wheelbase: 5.0, name: "Jet" },
            Kind::Saucer => Spec { length: 9.2, width: 9.2, max_speed: aircraft::SAUCER_SPEED, accel: 14.0, wheelbase: 4.0, name: "Flying saucer" },
        }
    }

    /// Anything that flies (has a `Flight` state).
    pub fn flies(self) -> bool {
        matches!(self, Kind::Plane | Kind::Jet | Kind::Saucer)
    }

    pub fn index(self) -> usize {
        KINDS.iter().position(|k| *k == self).unwrap()
    }

    /// Weight when vehicles push each other apart (relative).
    pub fn mass(self) -> f32 {
        match self {
            Kind::Bus => 12.0,
            Kind::Saucer => 8.0,
            Kind::Van => 2.2,
            _ => 1.3,
        }
    }
}

// colours shared by the car and aircraft models
pub const GLASS: [u8; 3] = [42, 52, 64];
pub const TYRE: [u8; 3] = [28, 28, 30];
pub const TRIM: [u8; 3] = [40, 40, 44];

/// Builds a vehicle model in local space: +x forward, y up, z right.
pub fn build_model(kind: Kind, r: &Renderer) -> GpuMesh {
    if kind.flies() { aircraft::build_model(kind, r) } else { car::build_model(kind, r) }
}

/// Additive light around a vehicle (lamps, light on the road, underglow), tinted per draw.
pub fn build_glow(kind: Kind, r: &Renderer) -> GpuMesh {
    if kind.flies() { aircraft::build_glow(kind, r) } else { car::build_glow(kind, r) }
}

/// On-foot character model.
pub fn build_person(r: &Renderer) -> GpuMesh {
    let mut mb = MeshBuilder::new();
    mb.cuboid(Vec3::new(-0.12, 0.0, -0.22), Vec3::new(0.12, 0.9, -0.03), [40, 48, 70], false);
    mb.cuboid(Vec3::new(-0.12, 0.0, 0.03), Vec3::new(0.12, 0.9, 0.22), [40, 48, 70], false);
    mb.cuboid(Vec3::new(-0.15, 0.9, -0.25), Vec3::new(0.15, 1.5, 0.25), [235, 235, 235], true);
    mb.cuboid(Vec3::new(-0.11, 1.52, -0.11), Vec3::new(0.11, 1.78, 0.11), [226, 186, 160], false);
    mb.cuboid(Vec3::new(-0.12, 1.74, -0.12), Vec3::new(0.12, 1.82, 0.12), [60, 40, 30], false);
    r.upload(&mb).unwrap()
}

pub struct Vehicle {
    pub kind: Kind,
    pub pos: Vec2,
    /// height of the wheels (the ground, a bridge, or in the air)
    pub y: f32,
    /// vertical speed while falling, m/s
    pub vy: f32,
    /// lean following the ground: nose up, right side down (rad)
    pub tilt: (f32, f32),
    pub heading: f32,
    pub vel: Vec2,
    pub steer: f32,
    pub color: [f32; 3],
    /// underglow colour (black = none)
    pub glow: [f32; 3],
    /// driven by the traffic AI (cars only)
    pub ai: Option<car::Ai>,
    pub is_player: bool,
    pub parked_time: f32,
    /// flight state (aircraft only)
    pub flight: Option<aircraft::Flight>,
    /// held in a tractor beam this frame (no physics of its own)
    pub lifted: bool,
}

/// gravity, m/s²
pub const G: f32 = 9.81;
pub fn forward(h: f32) -> Vec2 {
    Vec2::new(h.cos(), h.sin())
}

/// Paint for a new vehicle.
pub fn random_color(kind: Kind) -> [f32; 3] {
    if kind == Kind::Bus {
        return [0.95, 0.80, 0.18];
    }
    if kind == Kind::Saucer {
        return [0.80, 0.82, 0.88];
    }
    car::PAINT[gen_range(0, car::PAINT.len())]
}

impl Vehicle {
    /// A parked vehicle, not driven by anyone, standing at height `y`.
    pub fn new(kind: Kind, pos: Vec2, y: f32, heading: f32, color: [f32; 3], glow: [f32; 3]) -> Vehicle {
        let plane = kind.flies();
        Vehicle {
            kind,
            pos,
            y,
            vy: 0.0,
            tilt: (0.0, 0.0),
            heading,
            vel: Vec2::ZERO,
            steer: 0.0,
            color,
            // planes use the tint for their (always-on) navigation lights
            glow: if plane { [1.0; 3] } else { glow },
            ai: None,
            is_player: false,
            parked_time: 0.0,
            flight: plane.then(aircraft::Flight::default),
            lifted: false,
        }
    }

    /// Height above the road (0 for anything but a flying plane).
    pub fn alt(&self) -> f32 {
        self.flight.as_ref().map(|f| f.alt).unwrap_or(0.0)
    }

    /// Model transform: position, heading and the lean on the ground or, for planes in the
    /// air, pitch and roll.
    pub fn transform(&self) -> Mat4 {
        let yaw = Quat::from_rotation_y(-self.heading);
        let (pitch, roll) = match &self.flight {
            Some(f) if f.alt > 0.0 => (f.pitch, f.roll),
            Some(f) => (self.tilt.0 + f.pitch, self.tilt.1 + f.roll),
            None => self.tilt,
        };
        Mat4::from_rotation_translation(yaw * Quat::from_rotation_z(pitch) * Quat::from_rotation_x(roll), Vec3::new(self.pos.x, self.y + 0.36, self.pos.y))
    }

    /// Keeps the wheels on what is below: the ground, a bridge or a ramp. Off an edge, the
    /// vehicle falls. Also leans it with the slope.
    pub fn follow_ground(&mut self, world: &World, dt: f32) {
        let g = world.ground_y(self.pos, self.y);
        let grounded = if self.y <= g + 0.3 && self.vy <= 0.5 {
            self.y = g;
            self.vy = 0.0;
            true
        } else {
            self.vy -= G * dt;
            self.y += self.vy * dt;
            if self.y <= g {
                self.y = g;
                self.vy = 0.0;
            }
            false
        };
        if grounded {
            let s = self.kind.spec();
            let f = forward(self.heading);
            let r = Vec2::new(-f.y, f.x);
            let (hl, hw) = (s.wheelbase * 0.5, s.width * 0.5);
            let at = |p: Vec2| world.ground_y(p, self.y);
            let pitch = ((at(self.pos + f * hl) - at(self.pos - f * hl)) / s.wheelbase).atan();
            let roll = ((at(self.pos - r * hw) - at(self.pos + r * hw)) / s.width).atan();
            let k = (12.0 * dt).min(1.0);
            self.tilt.0 += (pitch.clamp(-0.5, 0.5) - self.tilt.0) * k;
            self.tilt.1 += (roll.clamp(-0.5, 0.5) - self.tilt.1) * k;
        }
    }

    pub fn speed(&self) -> f32 {
        self.vel.dot(forward(self.heading))
    }

    pub fn circles(&self) -> [Vec2; 3] {
        let s = self.kind.spec();
        let f = forward(self.heading) * (s.length * 0.5 - s.width * 0.5);
        [self.pos + f, self.pos, self.pos - f]
    }

    pub fn radius(&self) -> f32 {
        self.kind.spec().width * 0.5
    }

    /// Resolves collisions with buildings; returns impact speed.
    pub fn collide_world(&mut self, world: &World) -> f32 {
        let r = self.radius();
        let mut impact = 0.0;
        let circles = self.circles();
        for c in circles {
            let mut p = c;
            let n = world.collide_circle(&mut p, r, self.y + 0.5);
            if n != Vec2::ZERO {
                self.pos += p - c;
                let vn = self.vel.dot(n);
                if vn < 0.0 {
                    impact = f32::max(impact, -vn);
                    self.vel -= n * vn * 1.3;
                    self.vel *= 0.85;
                }
            }
        }
        impact
    }
}

pub fn lerp_angle(a: f32, b: f32, t: f32) -> f32 {
    let mut d = (b - a) % std::f32::consts::TAU;
    if d > std::f32::consts::PI {
        d -= std::f32::consts::TAU;
    }
    if d < -std::f32::consts::PI {
        d += std::f32::consts::TAU;
    }
    a + d * t
}
