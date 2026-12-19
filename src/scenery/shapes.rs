//! Modelling primitives shared by the hand-modelled scenery: a footprint's local frame,
//! oriented boxes, the facing of roof planes, polygon clipping and offsetting, discs and
//! self-lit beams.

use crate::geometry::{self, OrientedRect};
use crate::render::{shade, to_3d, Facade, Light, MeshBuilder, PLAIN_UV};
use crate::scenery::buildings::{facade_walls, no_shops, out_normal};
use crate::world::perp;
use macroquad::math::{Vec2, Vec3};
use std::f32::consts::{FRAC_PI_2, TAU};

/// Floor height of the window pattern on modelled walls, m.
pub const STANDARD_FLOOR_HEIGHT: f32 = 3.0;

/// Local frame of a footprint (from its bounding box, the smallest one or one along its walls).
#[derive(Clone, Copy)]
pub struct Frame {
    pub centre: Vec2,
    /// unit axis: the long one, pointing east-ish (x ≥ 0), unless made by `facing`
    pub axis: Vec2,
    /// unit axis across, `perp(axis)`
    pub across: Vec2,
    pub half_length: f32,
    pub half_width: f32,
}

impl Frame {
    pub fn of(outer: &[Vec2]) -> Frame {
        let OrientedRect { center, long_axis, half_length, half_width } = geometry::min_area_rectangle(outer);
        let axis = if long_axis.x >= 0.0 { long_axis } else { -long_axis };
        Frame { centre: center, axis, across: perp(axis), half_length, half_width }
    }

    /// The frame of a footprint whose axis runs the way most of its outline does (or at right
    /// angles to that), whichever is nearest to `heading` (radians). Unlike `of`, it keeps to the
    /// walls of a cross-shaped plan and does not turn round when the outline changes a little.
    pub fn facing(outer: &[Vec2], heading: f32) -> Frame {
        // the edges' directions, averaged by length; those at right angles count as one
        let count = outer.len();
        let directions = (0..count).map(|index| outer[(index + 1) % count] - outer[index]).map(|edge| from_angle(4.0 * edge.y.atan2(edge.x)) * edge.length()).sum::<Vec2>();
        let walls = directions.y.atan2(directions.x) / 4.0;
        let angle = walls + ((heading - walls) / FRAC_PI_2).round() * FRAC_PI_2;
        let axis = from_angle(angle);
        let across = perp(axis);
        let ((along_low, along_high), (across_low, across_high)) = (geometry::extent(outer, axis), geometry::extent(outer, across));
        let centre = axis * ((along_low + along_high) * 0.5) + across * ((across_low + across_high) * 0.5);
        Frame { centre, axis, across, half_length: (along_high - along_low) * 0.5, half_width: (across_high - across_low) * 0.5 }
    }

    /// The frame of a rectangular part of a building: from, to along the axis and across it.
    pub fn part(&self, along: (f32, f32), across: (f32, f32)) -> Frame {
        let centre = self.point((along.0 + along.1) * 0.5, (across.0 + across.1) * 0.5);
        Frame { centre, axis: self.axis, across: self.across, half_length: (along.1 - along.0) * 0.5, half_width: (across.1 - across.0) * 0.5 }
    }

    /// The same rectangle with its axis turned a quarter (for a ridge that runs across).
    pub fn crosswise(&self) -> Frame {
        Frame { centre: self.centre, axis: self.across, across: -self.axis, half_length: self.half_width, half_width: self.half_length }
    }

    /// The point `along` the axis and `across` it from the centre.
    pub fn point(&self, along: f32, across: f32) -> Vec2 {
        self.centre + self.axis * along + self.across * across
    }

    /// The axis's angle, radians.
    pub fn rotation(&self) -> f32 {
        self.axis.y.atan2(self.axis.x)
    }
}

/// The corners of a box at `centre` along unit `axis`, with half sizes along and across it.
fn box_corners(centre: Vec2, axis: Vec2, half_length: f32, half_width: f32) -> [Vec2; 4] {
    let across = perp(axis);
    [
        centre - axis * half_length - across * half_width,
        centre + axis * half_length - across * half_width,
        centre + axis * half_length + across * half_width,
        centre - axis * half_length + across * half_width,
    ]
}

/// An oriented box from height `bottom` to `top`: walls (with a facade pattern, if given) and a
/// lid.
#[allow(clippy::too_many_arguments)]
pub fn oriented_box(mesh: &mut MeshBuilder, centre: Vec2, axis: Vec2, half_length: f32, half_width: f32, bottom: f32, top: f32, color: [u8; 3], facade: Option<Facade>) {
    let mut ring = box_corners(centre, axis, half_length, half_width).to_vec();
    if geometry::signed_area(&ring) < 0.0 {
        ring.reverse();
    }
    match facade {
        Some(facade) => facade_walls(mesh, &ring, bottom, top, color, facade, true, STANDARD_FLOOR_HEIGHT, &no_shops),
        None => {
            for index in 0..4 {
                let (start, end) = (ring[index], ring[(index + 1) % 4]);
                let normal = out_normal(start, end);
                mesh.quad([to_3d(start, bottom), to_3d(end, bottom), to_3d(end, top), to_3d(start, top)], shade(color, Vec3::new(normal.x, 0.0, normal.y)));
            }
        }
    }
    mesh.quad([to_3d(ring[0], top), to_3d(ring[1], top), to_3d(ring[2], top), to_3d(ring[3], top)], shade(color, Vec3::Y));
}

/// Collision walls around an oriented box (see `oriented_box`).
pub fn oriented_box_walls(walls: &mut Vec<(Vec2, Vec2)>, centre: Vec2, axis: Vec2, half_length: f32, half_width: f32) {
    let corners = box_corners(centre, axis, half_length, half_width);
    for index in 0..4 {
        walls.push((corners[index], corners[(index + 1) % 4]));
    }
}

/// The upward-facing unit normal of the plane through three points.
pub fn upward_normal(first: Vec3, second: Vec3, third: Vec3) -> Vec3 {
    let normal = (second - first).cross(third - first).normalize_or_zero();
    if normal.y < 0.0 { -normal } else { normal }
}

/// Keeps the part of a polygon where `point · normal <= distance` (Sutherland-Hodgman clipping
/// against one half-plane).
pub fn clip_half_plane(polygon: &[Vec2], normal: Vec2, distance: f32) -> Vec<Vec2> {
    let mut kept = Vec::new();
    let count = polygon.len();
    for index in 0..count {
        let (start, end) = (polygon[index], polygon[(index + 1) % count]);
        let (start_side, end_side) = (start.dot(normal) - distance, end.dot(normal) - distance);
        if start_side <= 0.0 {
            kept.push(start);
        }
        if (start_side <= 0.0) != (end_side <= 0.0) {
            kept.push(start + (end - start) * (start_side / (start_side - end_side)));
        }
    }
    kept.dedup_by(|first, second| first.distance_squared(*second) < 1e-4);
    kept
}

/// Mitres at corners sharper than this (the cosine between the mitre and the edge normal) are
/// cut short.
const MIN_MITRE_COSINE: f32 = 0.4;

/// A CCW ring moved outwards by `distance` (inwards if negative), with mitred corners.
pub fn offset_ring(ring: &[Vec2], distance: f32) -> Vec<Vec2> {
    let count = ring.len();
    (0..count)
        .map(|index| {
            let (previous, corner, next) = (ring[(index + count - 1) % count], ring[index], ring[(index + 1) % count]);
            let (incoming, outgoing) = (out_normal(previous, corner), out_normal(corner, next));
            let mitre = (incoming + outgoing).normalize_or_zero();
            corner + mitre * (distance / mitre.dot(incoming).max(MIN_MITRE_COSINE))
        })
        .collect()
}

/// The unit vector at `angle` (radians).
pub fn from_angle(angle: f32) -> Vec2 {
    Vec2::new(angle.cos(), angle.sin())
}

/// A flat disc of `sides` at height `y`.
pub fn flat_disc(mesh: &mut MeshBuilder, centre: Vec2, radius: f32, y: f32, sides: u32, color: [u8; 3], material: u8) {
    let first = mesh.vertex_with_material(to_3d(centre, y), color, material, PLAIN_UV);
    for side in 0..sides {
        mesh.vertex_with_material(to_3d(centre + from_angle(side as f32 / sides as f32 * TAU) * radius, y), color, material, PLAIN_UV);
    }
    for side in 0..sides {
        mesh.indices.extend_from_slice(&[first, first + 1 + side, first + 1 + (side + 1) % sides]);
    }
}

/// A self-lit square beam (spray, neon).
pub fn glow_beam(mesh: &mut MeshBuilder, start: Vec3, end: Vec3, half_width: f32, color: [u8; 3]) {
    let first_vertex = mesh.vertices.len();
    mesh.beam(start, end, half_width, color);
    mesh.mark_self_lit(first_vertex, color);
}

/// A neon tube's light on what lies under it: a light at least every this far along it (m), this
/// far under it (m), shining down, this bright, reaching this far (m) in a cone of this half angle
/// (radians).
const NEON_LIGHT_SPACING: f32 = 8.0;
const NEON_LIGHT_BELOW: f32 = 0.15;
const NEON_LIGHT_BRIGHTNESS: f32 = 1.2;
const NEON_LIGHT_RANGE: f32 = 5.0;
const NEON_LIGHT_CONE: f32 = 1.35;

/// A neon tube: a `glow_beam` with its light; `inside` a building (see `Light::inside`), or out.
pub fn neon_beam(mesh: &mut MeshBuilder, start: Vec3, end: Vec3, half_width: f32, color: [u8; 3], inside: bool) {
    glow_beam(mesh, start, end, half_width, color);
    let lights = (start.distance(end) / NEON_LIGHT_SPACING).ceil().max(1.0) as usize;
    for light in 0..lights {
        let position = start.lerp(end, (light as f32 + 0.5) / lights as f32) + Vec3::NEG_Y * (half_width + NEON_LIGHT_BELOW);
        let lamp = Light::aimed(position, Vec3::NEG_Y, color, NEON_LIGHT_BRIGHTNESS, NEON_LIGHT_RANGE, NEON_LIGHT_CONE).nearby();
        mesh.light(if inside { lamp.inside() } else { lamp });
    }
}
