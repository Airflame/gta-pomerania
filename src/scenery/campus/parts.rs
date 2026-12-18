//! Colours and building parts shared by the campus models.

use crate::geometry;
use crate::render::{shade, to_3d, Facade, Light, MeshBuilder, MATERIAL_ADDITIVE};
use crate::scenery::buildings::{facade_walls, no_shops, out_normal};
use crate::world::perp;
use macroquad::math::{Vec2, Vec3};

// colours from the photographs
pub(super) const CREAM: [u8; 3] = [236, 224, 186];
pub(super) const PALE_YELLOW: [u8; 3] = [226, 226, 176];
pub(super) const BEIGE: [u8; 3] = [230, 212, 168];
pub(super) const LIGHT_BEIGE: [u8; 3] = [232, 224, 198];
pub(super) const GREEN_GREY: [u8; 3] = [196, 210, 188];
pub(super) const PLINTH_RED: [u8; 3] = [150, 64, 54];
pub(super) const GOLD_GLASS: [u8; 3] = [214, 176, 96];
pub(super) const DARK_GLASS: [u8; 3] = [62, 68, 84];
pub(super) const WHITE: [u8; 3] = [234, 236, 238];
pub(super) const TIMBER: [u8; 3] = [200, 116, 60];
pub(super) const ORANGE: [u8; 3] = [230, 130, 48];
pub(super) const DARK_GREY: [u8; 3] = [72, 74, 84];
pub(super) const MAROON: [u8; 3] = [130, 44, 48];
pub(super) const ROOF_GREY: [u8; 3] = [104, 104, 114];
pub(super) const STEEL: [u8; 3] = [150, 154, 164];
pub(super) const STAIR_GLASS: [u8; 3] = [196, 204, 214];
pub(super) const SIGN_GOLD: [u8; 3] = [255, 212, 128];
pub(super) const SIGN_WHITE: [u8; 3] = [226, 238, 255];

pub(super) const NAME: &str = "POLITECHNIKA KOSZALIŃSKA";

/// Walls of a ring from `bottom` to `top` with a window pattern.
pub(super) fn walls(mesh: &mut MeshBuilder, ring: &[Vec2], bottom: f32, top: f32, color: [u8; 3], facade: Facade, floor_height: f32) {
    facade_walls(mesh, ring, bottom, top, color, facade, true, floor_height, &no_shops);
}

/// A flat roof at height `y`.
pub(super) fn roof(mesh: &mut MeshBuilder, outer: &[Vec2], holes: &[Vec<Vec2>], y: f32, color: [u8; 3]) {
    let shaded = shade(color, Vec3::Y);
    for triangle in geometry::triangulate(outer, holes) {
        mesh.triangle(to_3d(triangle[0], y), to_3d(triangle[1], y), to_3d(triangle[2], y), shaded);
    }
}

/// A parapet `height` high on every edge of a ring, from height `y`.
pub(super) fn parapet(mesh: &mut MeshBuilder, ring: &[Vec2], y: f32, height: f32, color: [u8; 3]) {
    parapet_except(mesh, ring, y, height, color, &|_, _| false);
}

/// A parapet on every edge except those `skip` accepts (edges shared with a taller block,
/// where it would lie in that block's wall and flicker).
pub(super) fn parapet_except(mesh: &mut MeshBuilder, ring: &[Vec2], y: f32, height: f32, color: [u8; 3], skip: &dyn Fn(Vec2, Vec2) -> bool) {
    let count = ring.len();
    for index in 0..count {
        let (start, end) = (ring[index], ring[(index + 1) % count]);
        if skip(start, end) {
            continue;
        }
        let normal = out_normal(start, end);
        mesh.quad([to_3d(start, y), to_3d(end, y), to_3d(end, y + height), to_3d(start, y + height)], shade(color, Vec3::new(normal.x, 0.0, normal.y)));
    }
}

/// Parapets on plain blocks are this high.
const BLOCK_PARAPET_HEIGHT: f32 = 0.5;

/// Walls with a facade pattern, a flat roof and a parapet.
#[allow(clippy::too_many_arguments)]
pub(super) fn block(mesh: &mut MeshBuilder, outer: &[Vec2], holes: &[Vec<Vec2>], bottom: f32, height: f32, wall: [u8; 3], facade: Facade, floor_height: f32, roof_color: [u8; 3]) {
    walls(mesh, outer, bottom, height, wall, facade, floor_height);
    for hole in holes {
        walls(mesh, hole, bottom, height, wall, facade, floor_height);
    }
    roof(mesh, outer, holes, height, roof_color);
    parapet(mesh, outer, height, BLOCK_PARAPET_HEIGHT, wall);
}

/// The edge of a CCW ring that best faces `direction` (length-weighted).
pub(super) fn facing_edge(ring: &[Vec2], direction: Vec2) -> (Vec2, Vec2) {
    let count = ring.len();
    let mut best = (ring[0], ring[1 % count]);
    let mut best_score = f32::MIN;
    for index in 0..count {
        let (start, end) = (ring[index], ring[(index + 1) % count]);
        let score = start.distance(end) * out_normal(start, end).dot(direction);
        if score > best_score {
            best_score = score;
            best = (start, end);
        }
    }
    best
}

/// Vertices within this distance of a ring's outermost one belong to its front.
const FRONT_TOLERANCE: f32 = 0.6;

/// The whole outermost face of a ring towards `direction`, even when OSM splits it into several
/// edges: the span of the vertices near the furthest one, as an edge whose outward side faces
/// `direction`.
pub(super) fn front_span(ring: &[Vec2], direction: Vec2) -> (Vec2, Vec2) {
    let furthest = ring.iter().map(|point| point.dot(direction)).fold(f32::MIN, f32::max);
    let side = perp(direction);
    let (lowest, highest) = geometry::extent(ring.iter().filter(|point| point.dot(direction) > furthest - FRONT_TOLERANCE), side);
    let (start, end) = (direction * furthest + side * lowest, direction * furthest + side * highest);
    if out_normal(start, end).dot(direction) > 0.0 { (start, end) } else { (end, start) }
}

/// Edge angles are multiplied by this before averaging, so that walls at right angles to one
/// another count as one direction.
const RIGHT_ANGLE_FOLD: f32 = 4.0;

/// The direction of a right-angled outline's walls: the length-weighted mean edge angle modulo
/// 90 degrees. Returns the one of the two wall directions along which the outline is longer.
pub(super) fn wall_axis(ring: &[Vec2]) -> Vec2 {
    let count = ring.len();
    let mut sum = Vec2::ZERO;
    for index in 0..count {
        let edge = ring[(index + 1) % count] - ring[index];
        let folded = edge.y.atan2(edge.x) * RIGHT_ANGLE_FOLD;
        sum += Vec2::new(folded.cos(), folded.sin()) * edge.length();
    }
    let angle = sum.y.atan2(sum.x) / RIGHT_ANGLE_FOLD;
    let axis = Vec2::new(angle.cos(), angle.sin());
    let extent = |direction: Vec2| {
        let (lowest, highest) = geometry::extent(ring, direction);
        highest - lowest
    };
    if extent(axis) >= extent(perp(axis)) { axis } else { perp(axis) }
}

/// Three masts along the axis, this far apart, at these offsets and heights, with two panel
/// antennas each and a red light on top.
const ANTENNA_MASTS: [(f32, f32); 3] = [(-1.0, 6.5), (0.0, 8.0), (1.0, 5.5)];
const ANTENNA_SPACING: f32 = 2.6;
const MAST_HALF_WIDTH: f32 = 0.09;
const PANEL_OFFSET: f32 = 0.35;
const PANEL_HALF_WIDTH: f32 = 0.12;
const PANEL_BOTTOM_BELOW_TOP: f32 = 2.2;
const PANEL_TOP_BELOW_TOP: f32 = 0.6;
const PANEL_COLOR: [u8; 3] = [214, 216, 222];
const LIGHT_HALF_SIZE: f32 = 0.14;
const LIGHT_HEIGHT: f32 = 0.28;
const LIGHT_COLOR: [u8; 3] = [255, 30, 40];
const LIGHT_HALO_LIFT: f32 = 0.1;
const LIGHT_HALO_RADIUS: f32 = 1.4;
const LIGHT_HALO_COLOR: [u8; 3] = [90, 6, 12];

/// Antenna masts with red lights on a roof at height `y`, along `axis` through `centre`.
pub(super) fn antennas(mesh: &mut MeshBuilder, glow: &mut MeshBuilder, centre: Vec2, axis: Vec2, y: f32) {
    for (offset, height) in ANTENNA_MASTS {
        let mast = centre + axis * (offset * ANTENNA_SPACING);
        mesh.beam(to_3d(mast, y), to_3d(mast, y + height), MAST_HALF_WIDTH, STEEL);
        let panel_half_size = Vec3::new(PANEL_HALF_WIDTH, 0.0, PANEL_HALF_WIDTH);
        for sign in [-1.0f32, 1.0] {
            let panel = mast + perp(axis) * (PANEL_OFFSET * sign);
            mesh.cuboid(to_3d(panel, y + height - PANEL_BOTTOM_BELOW_TOP) - panel_half_size, to_3d(panel, y + height - PANEL_TOP_BELOW_TOP) + panel_half_size, PANEL_COLOR, true);
        }
        mesh.glow_box(to_3d(mast, y + height) - Vec3::splat(LIGHT_HALF_SIZE), to_3d(mast, y + height + LIGHT_HEIGHT) + Vec3::splat(LIGHT_HALF_SIZE), LIGHT_COLOR);
        glow.glow_fan(to_3d(mast, y + height + LIGHT_HALO_LIFT), Vec3::X * LIGHT_HALO_RADIUS, Vec3::Y * LIGHT_HALO_RADIUS, LIGHT_HALO_COLOR, MATERIAL_ADDITIVE);
        glow.light(Light::beacon(to_3d(mast, y + height + LIGHT_HEIGHT * 2.0), LIGHT_COLOR));
    }
}
