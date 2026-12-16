//! The walkways down from platforms: a sloping slab (or a flight of steps) on a base down into
//! the ground, with a handrail along each side; or a stairwell sunk into the platform, walled,
//! with a railing round it on the platform.

use super::platforms::{SIDE_COLOR, SIDE_FOOTING, SLAB_COLOR};
use crate::render::{shade, to_3d, MeshBuilder};
use crate::scenery::buildings::out_normal;
use crate::scenery::shapes::oriented_box;
use crate::terrain;
use crate::world::railway::Ramp;
use crate::world::Chunks;
use macroquad::math::{Vec2, Vec3};

/// A ramp is built in pieces about this long, so that its sides follow the ground, m.
const PIECE_LENGTH: f32 = 2.0;
/// Each step of stairs rises about this much, m.
const STEP_RISE: f32 = 0.18;
/// The handrails: this high over the walkway, their posts this far apart (at most), this thick, m.
const RAIL_HEIGHT: f32 = 1.0;
const RAIL_POST_SPACING: f32 = 3.0;
const RAIL_HALF_WIDTH: f32 = 0.03;
const RAIL_COLOR: [u8; 3] = [70, 74, 86];
/// The handrails stand this far in from the walkway's edges, m.
const RAIL_INSET: f32 = 0.1;
/// The landing is drawn this far under the platform's top, so that it shows only beyond the
/// platform's edge, m.
const LANDING_SINK: f32 = 0.02;

/// Builds a ramp or stairs. Returns the number of pieces built.
pub(super) fn build(chunks: &mut Chunks, ramp: &Ramp) -> usize {
    let middle = (ramp.top + ramp.foot) * 0.5;
    if !chunks.keeps(middle) {
        return 0;
    }
    let mut mesh = MeshBuilder::new();
    if ramp.stairs {
        stairs(&mut mesh, ramp);
    } else {
        slope(&mut mesh, ramp);
    }
    if ramp.sunken {
        stairwell(&mut mesh, ramp);
    } else {
        handrails(&mut mesh, ramp);
    }
    if ramp.landing > 0.0 {
        let [top_left, top_right, ..] = ramp.corners();
        let back = -ramp.direction() * ramp.landing;
        let height = ramp.top_height - LANDING_SINK;
        mesh.quad([to_3d(top_left + back, height), to_3d(top_right + back, height), to_3d(top_right, height), to_3d(top_left, height)], shade(SLAB_COLOR, Vec3::Y));
    }
    chunks.absolute(middle).append(&mesh);
    1
}

/// The point `along` the ramp from its top, `side` of its half width to the right, and the
/// height of its surface there.
fn on_ramp(ramp: &Ramp, along: f32, side: f32) -> (Vec2, f32) {
    let direction = ramp.direction();
    let across = Vec2::new(-direction.y, direction.x);
    let share = along / ramp.length();
    (ramp.top + direction * along + across * (side * ramp.half_width), ramp.top_height + (ramp.foot_height - ramp.top_height) * share)
}

/// A sloping slab: its top and its sides down into the ground.
fn slope(mesh: &mut MeshBuilder, ramp: &Ramp) {
    let length = ramp.length();
    let pieces = (length / PIECE_LENGTH).ceil().max(1.0) as usize;
    let up = {
        let direction = ramp.direction();
        let drop = ramp.top_height - ramp.foot_height;
        Vec3::new(direction.x * drop, length, direction.y * drop).normalize()
    };
    for piece in 0..pieces {
        let (start, end) = (length * piece as f32 / pieces as f32, length * (piece + 1) as f32 / pieces as f32);
        let corner = |along: f32, side: f32| {
            let (point, surface) = on_ramp(ramp, along, side);
            to_3d(point, surface)
        };
        mesh.quad([corner(start, -1.0), corner(start, 1.0), corner(end, 1.0), corner(end, -1.0)], shade(SLAB_COLOR, up));
        for side in [-1.0, 1.0] {
            let ((start_point, start_top), (end_point, end_top)) = (on_ramp(ramp, start, side), on_ramp(ramp, end, side));
            let footing = |point: Vec2, top: f32| terrain::height(point).min(top) - SIDE_FOOTING;
            let normal = out_normal(start_point, end_point) * if side > 0.0 { -1.0 } else { 1.0 };
            mesh.quad(
                [to_3d(start_point, footing(start_point, start_top)), to_3d(end_point, footing(end_point, end_top)), to_3d(end_point, end_top), to_3d(start_point, start_top)],
                shade(SIDE_COLOR, Vec3::new(normal.x, 0.0, normal.y)),
            );
        }
    }
}

/// A flight of steps, each a block from the ground up to its tread.
fn stairs(mesh: &mut MeshBuilder, ramp: &Ramp) {
    let length = ramp.length();
    let rise = ramp.top_height - ramp.foot_height;
    let steps = (rise / STEP_RISE).round().max(1.0) as usize;
    let (run, step_rise) = (length / steps as f32, rise / steps as f32);
    let direction = ramp.direction();
    for step in 0..steps {
        let centre = ramp.top + direction * (run * (step as f32 + 0.5));
        let tread = ramp.top_height - step_rise * step as f32;
        let bottom = terrain::height(centre).min(tread) - SIDE_FOOTING;
        oriented_box(mesh, centre, direction, run * 0.5, ramp.half_width, bottom, tread, SLAB_COLOR, None);
    }
}

/// A handrail along each side: posts and a rail following the walkway's slope.
fn handrails(mesh: &mut MeshBuilder, ramp: &Ramp) {
    let length = ramp.length();
    let posts = (length / RAIL_POST_SPACING).ceil().max(1.0) as usize;
    let side_share = (ramp.half_width - RAIL_INSET) / ramp.half_width;
    for side in [-side_share, side_share] {
        let at = |along: f32| {
            let (point, surface) = on_ramp(ramp, along, side);
            (to_3d(point, surface), to_3d(point, surface + RAIL_HEIGHT))
        };
        for post in 0..=posts {
            let (foot, head) = at(length * post as f32 / posts as f32);
            mesh.beam(foot, head, RAIL_HALF_WIDTH, RAIL_COLOR);
        }
        mesh.beam(at(0.0).1, at(length).1, RAIL_HALF_WIDTH, RAIL_COLOR);
    }
}

/// The walls of a stairwell from the ground up to the platform's top, and a railing round it on
/// the platform (along its sides and across its foot; its top is the way in).
fn stairwell(mesh: &mut MeshBuilder, ramp: &Ramp) {
    let [top_left, top_right, foot_right, foot_left] = ramp.corners();
    let platform_top = ramp.top_height;
    for (start, end) in [(top_left, foot_left), (foot_right, top_right)] {
        let normal = out_normal(start, end);
        let bottom = |point: Vec2| terrain::height(point) - SIDE_FOOTING;
        mesh.quad([to_3d(start, bottom(start)), to_3d(end, bottom(end)), to_3d(end, platform_top), to_3d(start, platform_top)], shade(SIDE_COLOR, Vec3::new(normal.x, 0.0, normal.y)));
    }
    for (start, end) in [(top_left, foot_left), (foot_left, foot_right), (foot_right, top_right)] {
        let posts = (start.distance(end) / RAIL_POST_SPACING).ceil().max(1.0) as usize;
        for post in 0..=posts {
            let point = start.lerp(end, post as f32 / posts as f32);
            mesh.beam(to_3d(point, platform_top), to_3d(point, platform_top + RAIL_HEIGHT), RAIL_HALF_WIDTH, RAIL_COLOR);
        }
        mesh.beam(to_3d(start, platform_top + RAIL_HEIGHT), to_3d(end, platform_top + RAIL_HEIGHT), RAIL_HALF_WIDTH, RAIL_COLOR);
    }
}
