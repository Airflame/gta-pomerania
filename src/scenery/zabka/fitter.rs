//! The tools a store's inside is built with. Everything is given in the frame of its plan (see
//! `plan`) and in heights above the floor.

use super::Color;
use crate::render::{shade, to_3d, MeshBuilder};
use crate::scenery::lettering::lettering;
use crate::scenery::shapes::oriented_box;
use crate::world::indoor::Frame;
use crate::world::{perp, Barrier};
use macroquad::math::{Vec2, Vec3};

/// What stops people reaches this far under the floor, m.
const BARRIER_BELOW: f32 = 0.6;
/// Lettering stands this far off the line it is given (see `lettering`), m.
const LETTERING_OFFSET: f32 = 0.12;

/// A store's inside being built.
pub(super) struct Fitter {
    pub frame: Frame,
    pub mesh: MeshBuilder,
    pub glow: MeshBuilder,
    /// the walls to walk into, in heights above the floor
    pub barriers: Vec<Barrier>,
}

impl Fitter {
    pub fn new(frame: Frame) -> Fitter {
        Fitter { frame, mesh: MeshBuilder::new(), glow: MeshBuilder::new(), barriers: Vec::new() }
    }

    /// A point of the plan in the world.
    pub fn point(&self, point: Vec2) -> Vec2 {
        self.frame.point(point.x, point.y)
    }

    /// A point of the plan at height `y` in the world.
    pub fn at(&self, point: Vec2, y: f32) -> Vec3 {
        to_3d(self.point(point), y)
    }

    /// A direction of the plan in the world.
    pub fn direction(&self, direction: Vec2) -> Vec2 {
        self.frame.axis * direction.x + self.frame.across * direction.y
    }

    /// A direction of the plan in the world, as a horizontal 3D vector.
    pub fn direction_3d(&self, direction: Vec2) -> Vec3 {
        to_3d(self.direction(direction), 0.0)
    }

    /// The direction in the world to the right of whoever looks at a face towards `facing` (a unit
    /// vector of the plan).
    pub fn viewers_right(&self, facing: Vec2) -> Vec3 {
        Vec3::Y.cross(self.direction_3d(facing))
    }

    /// A box between two opposite corners and two heights (without its underside).
    pub fn block(&mut self, corner: Vec2, opposite: Vec2, (bottom, top): (f32, f32), color: Color) {
        let half = (opposite - corner).abs() * 0.5;
        let centre = self.point((corner + opposite) * 0.5);
        oriented_box(&mut self.mesh, centre, self.frame.axis, half.x, half.y, bottom, top, color, None);
    }

    /// As `block`, self-lit, with its underside.
    pub fn lit_block(&mut self, corner: Vec2, opposite: Vec2, heights: (f32, f32), color: Color) {
        let first = self.mesh.vertices.len();
        self.block(corner, opposite, heights, color);
        self.level(corner, opposite, heights.0, color);
        self.mesh.mark_self_lit(first, color);
    }

    /// A level rectangle between two opposite corners at height `y`, in plain `color`.
    pub fn level(&mut self, corner: Vec2, opposite: Vec2, y: f32, color: Color) {
        let corners = [corner, Vec2::new(opposite.x, corner.y), opposite, Vec2::new(corner.x, opposite.y)].map(|corner| self.point(corner));
        self.mesh.flat_quad(corners[0], corners[1], corners[2], corners[3], y, color);
    }

    /// An upright rectangle over the line `start`-`end`, seen from the side `facing` points to.
    pub fn upright(&mut self, start: Vec2, end: Vec2, (bottom, top): (f32, f32), facing: Vec2, color: Color) {
        let normal = self.direction_3d(facing);
        let corners = [self.at(start, bottom), self.at(end, bottom), self.at(end, top), self.at(start, top)];
        self.mesh.quad(corners, shade(color, normal));
    }

    /// As `upright`, self-lit.
    pub fn lit_upright(&mut self, start: Vec2, end: Vec2, heights: (f32, f32), color: Color) {
        let first = self.mesh.vertices.len();
        self.upright(start, end, heights, Vec2::Y, color);
        self.mesh.mark_self_lit(first, color);
    }

    /// Self-lit letters `height` high round `middle` at height `y`, on a face towards `facing` (a
    /// unit vector of the plan) that is `width` wide.
    pub fn letters(&mut self, middle: Vec2, facing: Vec2, width: f32, (y, height): (f32, f32), text: &str, color: Color) {
        let normal = self.direction(facing);
        // (the wall's line that has its outward side there)
        let along = perp(normal) * (width * 0.5);
        let foot = self.point(middle) - normal * (LETTERING_OFFSET - 0.01);
        // (the letters' own light and halo are left out: the room is lit)
        let mut unused = MeshBuilder::new();
        lettering(&mut self.mesh, &mut unused, foot - along, foot + along, y, height, text, color);
    }

    /// Makes a box between two opposite corners solid from the floor to `top`.
    pub fn solid(&mut self, corner: Vec2, opposite: Vec2, top: f32) {
        let corners = [corner, Vec2::new(opposite.x, corner.y), opposite, Vec2::new(corner.x, opposite.y)];
        for index in 0..4 {
            self.wall(corners[index], corners[(index + 1) % 4], top);
        }
    }

    /// A wall to walk into from the floor to `top`.
    pub fn wall(&mut self, start: Vec2, end: Vec2, top: f32) {
        self.barriers.push(Barrier { start: self.point(start), end: self.point(end), bottom: -BARRIER_BELOW, top });
    }
}
