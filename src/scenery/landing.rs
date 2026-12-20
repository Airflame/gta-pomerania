//! The landing outside a door and the steps down from it, with the ramps that are walked on in
//! their place.

use super::shapes::oriented_box;
use crate::render::MeshBuilder;
use crate::world::indoor::Ramp;
use crate::world::perp;
use macroquad::math::Vec2;

/// The steps fall this much per metre at most, each by at most this much, m.
const STEPS_SLOPE: f32 = 0.5;
const STEP_RISE: f32 = 0.17;

/// A landing at height 0 outside a door.
pub struct Landing {
    /// the foot of the door, and the way out of it (unit)
    pub centre: Vec2,
    pub out: Vec2,
    pub half_width: f32,
    /// with its steps it reaches this far out at least, m: level for half of it
    pub depth: f32,
    /// its sides reach this far into the ground, m
    pub sink: f32,
    pub color: [u8; 3],
}

impl Landing {
    /// Adds the landing and the steps to the mesh, and the `ramps` walked on. `ground` gives the
    /// height of the ground, relative to the landing. Returns how far out the last step reaches, m.
    pub fn build(&self, mesh: &mut MeshBuilder, ramps: &mut Vec<Ramp>, ground: &dyn Fn(Vec2) -> f32) -> f32 {
        let (centre, normal, half_width) = (self.centre, self.out, self.half_width);
        let along = perp(normal);
        let foot_ground = |depth: f32| ground(centre + normal * depth).min(ground(centre + normal * depth - along * half_width)).min(ground(centre + normal * depth + along * half_width));
        let drop = (-foot_ground(self.depth)).max(0.0);
        let flat = self.depth * 0.5;
        let depth = self.depth.max(flat + drop / STEPS_SLOPE);
        let steps = (drop / STEP_RISE).ceil().max(1.0) as usize;
        let low = foot_ground(depth).min(0.0) - self.sink;
        oriented_box(mesh, centre + normal * (flat * 0.5), along, half_width, flat * 0.5, low, 0.0, self.color, None);
        for step in 0..steps {
            let (near, far) = (flat + (depth - flat) * step as f32 / steps as f32, flat + (depth - flat) * (step + 1) as f32 / steps as f32);
            let top = -drop * step as f32 / steps as f32;
            oriented_box(mesh, centre + normal * ((near + far) * 0.5), along, half_width, (far - near) * 0.5, low, top, self.color, None);
        }
        let ramp = |near: f32, far: f32, far_height: f32| Ramp { centre: centre + normal * ((near + far) * 0.5), axis: -normal, half_length: (far - near) * 0.5, half_width, start_height: far_height, end_height: 0.0, conveyor: 0.0 };
        ramps.push(ramp(0.0, flat, 0.0));
        ramps.push(ramp(flat, depth, -drop));
        depth
    }
}
