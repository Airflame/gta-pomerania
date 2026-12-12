//! Big old broadleaf trees (natural monuments).

use crate::geometry;
use crate::render::{shade, to_3d, Crown, MeshBuilder, MATERIAL_TINT};
use crate::scenery::shapes::{flat_disc, from_angle};
use macroquad::math::{Vec2, Vec3};
use std::f32::consts::TAU;

const BARK: [u8; 3] = [88, 70, 56];
const GREENS: [[u8; 3]; 3] = [[66, 108, 50], [58, 98, 46], [78, 118, 56]];

/// The tree is this tall, plus up to this much more; its trunk reaches a share of that height,
/// tapering from its base radius, and forks into limbs a little lower.
const OLD_TREE_HEIGHT: f32 = 19.0;
const OLD_TREE_EXTRA_HEIGHT: f32 = 5.0;
const TRUNK_SIDES: usize = 7;
const TRUNK_RADIUS: f32 = 0.95;
const TRUNK_TOP_RADIUS: f32 = 0.6;
const TRUNK_HEIGHT_SHARE: f32 = 0.32;
const FORK_HEIGHT_SHARE: f32 = 0.3;
/// Spreading limbs, each reaching out and up to a share of the height, under its own crown.
const LIMBS: usize = 5;
const LIMB_MIN_REACH: f32 = 3.6;
const LIMB_EXTRA_REACH: f32 = 1.6;
const LIMB_TIP_HEIGHT_SHARE: f32 = 0.55;
const LIMB_EXTRA_HEIGHT_SHARE: f32 = 0.1;
const LIMB_HALF_WIDTH: f32 = 0.28;
const LIMB_CROWN_MIN_RADIUS: f32 = 3.4;
const LIMB_CROWN_EXTRA_RADIUS: f32 = 1.4;
/// A limb's crown hangs this far below its tip, and is this many times as tall as it is wide.
const LIMB_CROWN_DROP: f32 = 1.0;
const LIMB_CROWN_ASPECT: f32 = 1.3;
/// The central crown: its bottom, radius and height.
const CENTRAL_CROWN_BOTTOM_SHARE: f32 = 0.62;
const CENTRAL_CROWN_RADIUS: f32 = 5.0;
const CENTRAL_CROWN_HEIGHT_SHARE: f32 = 0.4;

/// A big old broadleaf tree (natural monuments, such as the maple in Park Książąt Pomorskich
/// that is the oldest tree in Koszalin): a thick trunk, spreading limbs and a broad crown.
/// `seed` (0..1) varies its size and shape, and its season colours.
pub fn old_tree(mesh: &mut MeshBuilder, point: Vec2, seed: f32) {
    let height = OLD_TREE_HEIGHT + seed * OLD_TREE_EXTRA_HEIGHT;
    mesh.frustum(point, TRUNK_RADIUS, TRUNK_TOP_RADIUS, 0.0, height * TRUNK_HEIGHT_SHARE, TRUNK_SIDES, seed, BARK, None);
    let fork = to_3d(point, height * FORK_HEIGHT_SHARE);
    for limb in 0..LIMBS {
        let angle = seed * 7.0 + limb as f32 / LIMBS as f32 * TAU;
        let reach = LIMB_MIN_REACH + LIMB_EXTRA_REACH * geometry::hash01(point.x + limb as f32, point.y, 5);
        let tip = point + from_angle(angle) * reach;
        let tip_height = height * (LIMB_TIP_HEIGHT_SHARE + LIMB_EXTRA_HEIGHT_SHARE * geometry::hash01(point.x, point.y + limb as f32, 6));
        mesh.beam(fork, to_3d(tip, tip_height), LIMB_HALF_WIDTH, BARK);
        let radius = LIMB_CROWN_MIN_RADIUS + LIMB_CROWN_EXTRA_RADIUS * geometry::hash01(point.x - limb as f32, point.y, 7);
        crown(mesh, tip, tip_height - LIMB_CROWN_DROP, radius, radius * LIMB_CROWN_ASPECT, GREENS[limb % GREENS.len()], seed);
    }
    crown(mesh, point, height * CENTRAL_CROWN_BOTTOM_SHARE, CENTRAL_CROWN_RADIUS, height * CENTRAL_CROWN_HEIGHT_SHARE, GREENS[1], seed);
}

/// A crown's sides; its bowl narrows to a share of its radius at the bottom, bulging out to full
/// radius at a share of its height, and its dome narrows to a share at another before the top.
const CROWN_SIDES: usize = 7;
const CROWN_BOTTOM_SHARE: f32 = 0.45;
const CROWN_WIDEST_AT: f32 = 0.4;
const CROWN_SHOULDER_AT: f32 = 0.85;
const CROWN_SHOULDER_SHARE: f32 = 0.35;

/// A low-poly crown: a bowl below and a dome above (`seed`: the tree's, for its season colours).
fn crown(mesh: &mut MeshBuilder, centre: Vec2, bottom: f32, radius: f32, height: f32, color: [u8; 3], seed: f32) {
    let first_vertex = mesh.vertices.len();
    let widest = bottom + height * CROWN_WIDEST_AT;
    let shoulder = bottom + height * CROWN_SHOULDER_AT;
    // turned by the centre's x, so neighbouring crowns do not line up
    let turn = centre.x;
    mesh.frustum(centre, radius * CROWN_BOTTOM_SHARE, radius, bottom, widest, CROWN_SIDES, turn, color, None);
    mesh.frustum(centre, radius, radius * CROWN_SHOULDER_SHARE, widest, shoulder, CROWN_SIDES, turn, color, None);
    mesh.frustum(centre, radius * CROWN_SHOULDER_SHARE, 0.0, shoulder, bottom + height, CROWN_SIDES, turn, color, None);
    flat_disc(mesh, centre, radius * CROWN_BOTTOM_SHARE, bottom, CROWN_SIDES as u32, shade(color, -Vec3::Y), MATERIAL_TINT);
    mesh.mark_leaves(first_vertex, Crown::Broadleaf, seed);
}
