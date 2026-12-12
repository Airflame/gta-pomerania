//! Cable roofs hung between two edge arches, and the ring geometry to set them out.

use crate::geometry;
use crate::render::{shade, to_3d, MeshBuilder};
use crate::scenery::shapes::upward_normal;
use macroquad::math::{Vec2, Vec3};
use std::f32::consts::PI;

pub(super) const CONCRETE: [u8; 3] = [178, 174, 168];
pub(super) const STEEL: [u8; 3] = [214, 218, 224];
pub(super) const CABLE: [u8; 3] = [70, 72, 80];
/// The trapezoidal sheet cladding, in two shades by row, and its white underside.
const SHEET: [[u8; 3]; 2] = [[198, 202, 208], [184, 188, 196]];
const UNDERSIDE: [u8; 3] = [250, 250, 246];

/// Splits a closed ring at vertices `first` and `last` into the two chains that run from
/// `ring[first]` to `ring[last]`.
pub(super) fn split_ring(ring: &[Vec2], first: usize, last: usize) -> (Vec<Vec2>, Vec<Vec2>) {
    let count = ring.len();
    let walk = |step: usize| {
        let mut chain = vec![ring[first]];
        let mut index = first;
        while index != last {
            index = (index + step) % count;
            chain.push(ring[index]);
        }
        chain
    };
    (walk(1), walk(count - 1))
}

/// The point of a chain at `fraction` of the axis from `start` along unit `axis` (`length`
/// long), found by projection.
pub(super) fn chain_at(chain: &[Vec2], start: Vec2, axis: Vec2, length: f32, fraction: f32) -> Vec2 {
    let target = fraction * length;
    for pair in chain.windows(2) {
        let (first, second) = ((pair[0] - start).dot(axis), (pair[1] - start).dot(axis));
        if (first - target) * (second - target) <= 0.0 {
            let share = if (second - first).abs() < 1e-4 { 0.0 } else { (target - first) / (second - first) };
            return pair[0].lerp(pair[1], share);
        }
    }
    if fraction < 0.5 { chain[0] } else { chain[chain.len() - 1] }
}

/// The distance from `point` to the outline of a closed ring.
pub(super) fn ring_distance(point: Vec2, ring: &[Vec2]) -> f32 {
    let count = ring.len();
    (0..count)
        .map(|index| point.distance(geometry::closest_point_on_segment(point, ring[index], ring[(index + 1) % count]).0))
        .fold(f32::MAX, f32::min)
}

/// The farthest pair of vertices of a ring (the tips of a leaf-shaped roof).
pub(super) fn farthest_pair(ring: &[Vec2]) -> (usize, usize) {
    let mut best = (0, 0, 0.0f32);
    for first in 0..ring.len() {
        for second in first + 1..ring.len() {
            let distance_squared = ring[first].distance_squared(ring[second]);
            if distance_squared > best.2 {
                best = (first, second, distance_squared);
            }
        }
    }
    (best.0, best.1)
}

/// A cable roof hung between two edge arches (`back` and `front`, both running from `start` to
/// the far tip along `axis`). The arches rise from `end_height` at the tips to their crowns; the
/// cables between them sag by `sag` times their span.
pub(super) struct CableRoof {
    pub start: Vec2,
    pub axis: Vec2,
    pub length: f32,
    pub back: Vec<Vec2>,
    pub front: Vec<Vec2>,
    pub back_crown: f32,
    pub front_crown: f32,
    pub end_height: f32,
    /// shapes the arches: below 1 they rise steeply from the tips and are flatter at the crown
    pub crown_exponent: f32,
    pub sag: f32,
}

/// The cladding is this thick; the cables show this many thicknesses under its top.
const CLADDING_THICKNESS: f32 = 0.22;
const CABLE_DROP: f32 = 1.6;
const CABLE_HALF_WIDTH: f32 = 0.05;
/// Points within this share of the span beyond the edge arches count as under the roof.
const EDGE_TOLERANCE: f32 = 0.02;

impl CableRoof {
    /// The height of an edge arch with `crown` at `fraction` of the way along.
    pub fn edge_height(&self, crown: f32, fraction: f32) -> f32 {
        self.end_height + (crown - self.end_height) * (PI * fraction).sin().max(0.0).powf(self.crown_exponent)
    }

    /// The points of the back and front arches at `fraction` of the way along.
    pub fn ends(&self, fraction: f32) -> (Vec2, Vec2) {
        (chain_at(&self.back, self.start, self.axis, self.length, fraction), chain_at(&self.front, self.start, self.axis, self.length, fraction))
    }

    /// The height of the roof at `fraction` along and `across` (0 at the back arch, 1 at the
    /// front) between the arch points `back` and `front`.
    fn height(&self, fraction: f32, across: f32, back: Vec2, front: Vec2) -> f32 {
        let (back_height, front_height) = (self.edge_height(self.back_crown, fraction), self.edge_height(self.front_crown, fraction));
        back_height + (front_height - back_height) * across - self.sag * back.distance(front) * 4.0 * across * (1.0 - across)
    }

    /// The roof's point at `fraction` along and `across` (0 at the back arch, 1 at the front).
    pub fn point(&self, fraction: f32, across: f32) -> Vec3 {
        let (back, front) = self.ends(fraction);
        to_3d(back.lerp(front, across), self.height(fraction, across, back, front))
    }

    /// The height of the roof over `point`, if it is under the roof.
    pub fn height_at(&self, point: Vec2) -> Option<f32> {
        let fraction = (point - self.start).dot(self.axis) / self.length;
        if !(0.0..=1.0).contains(&fraction) {
            return None;
        }
        let (back, front) = self.ends(fraction);
        let span = front - back;
        if span.length_squared() < 1e-3 {
            return None;
        }
        let across = (point - back).dot(span) / span.length_squared();
        if !(-EDGE_TOLERANCE..=1.0 + EDGE_TOLERANCE).contains(&across) {
            return None;
        }
        Some(self.height(fraction, across.clamp(0.0, 1.0), back, front))
    }

    /// Cladding of trapezoidal sheet (ribbed along the cables) with a white underside and the
    /// cables showing beneath it, on a grid of `steps_along` × `steps_across`.
    pub fn draw(&self, mesh: &mut MeshBuilder, steps_along: usize, steps_across: usize) {
        let grid: Vec<Vec<Vec3>> = (0..=steps_along)
            .map(|step| (0..=steps_across).map(|across| self.point(step as f32 / steps_along as f32, across as f32 / steps_across as f32)).collect())
            .collect();
        let thickness = Vec3::Y * CLADDING_THICKNESS;
        for step in 0..steps_along {
            for across in 0..steps_across {
                let corners = [grid[step][across], grid[step + 1][across], grid[step + 1][across + 1], grid[step][across + 1]];
                let up = upward_normal(corners[0], corners[1], corners[3]);
                mesh.quad(corners, shade(SHEET[step % 2], up));
                mesh.quad(corners.map(|corner| corner - thickness), shade(UNDERSIDE, -up));
            }
        }
        for row in grid.iter().step_by(2) {
            for pair in row.windows(2) {
                mesh.beam(pair[0] - thickness * CABLE_DROP, pair[1] - thickness * CABLE_DROP, CABLE_HALF_WIDTH, CABLE);
            }
        }
    }

    /// An edge arch as a steel tube of `radius` in `steps`; `front` picks which one.
    pub fn arch(&self, mesh: &mut MeshBuilder, front: bool, steps: usize, radius: f32) {
        let across = if front { 1.0 } else { 0.0 };
        for step in 0..steps {
            let (start, end) = (self.point(step as f32 / steps as f32, across), self.point((step + 1) as f32 / steps as f32, across));
            mesh.beam(start + Vec3::Y * radius * 0.5, end + Vec3::Y * radius * 0.5, radius, STEEL);
        }
    }
}
