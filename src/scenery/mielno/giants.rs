//! Fibreglass giants of the seaside: ice-cream cones, beer mugs and flamingos.

use crate::render::{to_3d, Light, MeshBuilder, MATERIAL_POOL};
use crate::scenery::shapes::oriented_box;
use crate::world::perp;
use macroquad::math::{Vec2, Vec3};

const WAFFLE: [u8; 3] = [214, 160, 90];
/// Strawberry, vanilla and chocolate.
const SCOOPS: [[u8; 3]; 3] = [[255, 150, 190], [250, 244, 226], [130, 80, 56]];
const CHERRY: [u8; 3] = [220, 30, 50];
const ICE_CREAM_GLOW: [u8; 3] = [60, 26, 40];

/// A giant fibreglass ice-cream cone with three scoops and a cherry, standing on `y`, `scale`
/// times its 5 m height.
pub(super) fn ice_cream(mesh: &mut MeshBuilder, glow: &mut MeshBuilder, point: Vec2, y: f32, scale: f32) {
    const SIDES: usize = 10;
    const CONE_TIP_RADIUS: f32 = 0.12;
    const CONE_RADIUS: f32 = 0.9;
    const CONE_HEIGHT: f32 = 2.6;
    /// Each scoop sits higher than the last by a step and is smaller by a share; it bulges out
    /// to its widest at its waist and rounds off to a share of its radius at its top.
    const FIRST_SCOOP: f32 = 2.5;
    const SCOOP_STEP: f32 = 0.75;
    const SCOOP_SHRINK: f32 = 0.14;
    const SCOOP_BULGE: f32 = 1.05;
    const SCOOP_WAIST: f32 = 0.35;
    const SCOOP_TOP: f32 = 0.85;
    const SCOOP_TOP_SHARE: f32 = 0.55;
    const SCOOP_TURN: f32 = 0.3;
    const CHERRY_RADIUS: f32 = 0.18;
    const CHERRY_BOTTOM: f32 = 4.6;
    const CHERRY_TOP: f32 = 5.0;
    const GLOW_CENTRE: f32 = 3.4;
    const GLOW_HALF_WIDTH: f32 = 2.0;
    const GLOW_HALF_HEIGHT: f32 = 2.6;

    mesh.frustum(point, CONE_TIP_RADIUS * scale, CONE_RADIUS * scale, y, y + CONE_HEIGHT * scale, SIDES, 0.0, WAFFLE, None);
    for (index, color) in SCOOPS.iter().enumerate() {
        let bottom = y + (FIRST_SCOOP + index as f32 * SCOOP_STEP) * scale;
        let radius = (1.0 - index as f32 * SCOOP_SHRINK) * scale;
        mesh.frustum(point, radius, radius * SCOOP_BULGE, bottom, bottom + SCOOP_WAIST * scale, SIDES, SCOOP_TURN, *color, None);
        mesh.frustum(point, radius * SCOOP_BULGE, radius * SCOOP_TOP_SHARE, bottom + SCOOP_WAIST * scale, bottom + SCOOP_TOP * scale, SIDES, SCOOP_TURN, *color, None);
    }
    mesh.frustum(point, CHERRY_RADIUS * scale, 0.0, y + CHERRY_BOTTOM * scale, y + CHERRY_TOP * scale, 6, 0.0, CHERRY, None);
    /// The floodlight on the cone (from the south): in its hue times this bright.
    const ICE_CREAM_LIGHT_BRIGHTNESS: f32 = 2.0;
    let lit = to_3d(point, y + GLOW_CENTRE * scale);
    glow.glow_fan(lit, Vec3::X * (GLOW_HALF_WIDTH * scale), Vec3::Y * (GLOW_HALF_HEIGHT * scale), ICE_CREAM_GLOW, MATERIAL_POOL);
    glow.light(Light::floodlight(lit, Vec3::Z, GLOW_HALF_WIDTH * scale, GLOW_HALF_HEIGHT * scale, y, ICE_CREAM_GLOW, ICE_CREAM_LIGHT_BRIGHTNESS));
}

const BEER: [u8; 3] = [250, 196, 40];
const FOAM: [u8; 3] = [252, 250, 240];
const GLASS_HANDLE: [u8; 3] = [240, 240, 236];

/// A giant beer mug with a foam head and a handle to the east, standing on `y`, `scale` times
/// its 2.7 m height.
pub(super) fn beer_mug(mesh: &mut MeshBuilder, point: Vec2, y: f32, scale: f32) {
    const SIDES: usize = 12;
    const RADIUS: f32 = 0.85;
    const BEER_HEIGHT: f32 = 2.2;
    const FOAM_RADIUS: f32 = 0.95;
    const FOAM_TOP_RADIUS: f32 = 0.9;
    const FOAM_TOP: f32 = 2.7;
    /// The handle: from the side of the mug out and up, down its outer edge, and back in.
    const HANDLE_ROOT: f32 = 1.0;
    const HANDLE_REACH: f32 = 0.5;
    const HANDLE_BOTTOM: f32 = 0.5;
    const HANDLE_LOWER_BEND: f32 = 0.7;
    const HANDLE_UPPER_BEND: f32 = 1.7;
    const HANDLE_TOP: f32 = 1.9;
    const HANDLE_HALF_WIDTH: f32 = 0.12;

    mesh.frustum(point, RADIUS * scale, RADIUS * scale, y, y + BEER_HEIGHT * scale, SIDES, 0.0, BEER, None);
    mesh.frustum(point, FOAM_RADIUS * scale, FOAM_TOP_RADIUS * scale, y + BEER_HEIGHT * scale, y + FOAM_TOP * scale, SIDES, 0.0, FOAM, None);
    let root = point + Vec2::new(HANDLE_ROOT, 0.0) * scale;
    let outer_edge = root + Vec2::new(HANDLE_REACH, 0.0) * scale;
    let half_width = HANDLE_HALF_WIDTH * scale;
    mesh.beam(to_3d(root, y + HANDLE_BOTTOM * scale), to_3d(outer_edge, y + HANDLE_LOWER_BEND * scale), half_width, GLASS_HANDLE);
    mesh.beam(to_3d(outer_edge, y + HANDLE_LOWER_BEND * scale), to_3d(outer_edge, y + HANDLE_UPPER_BEND * scale), half_width, GLASS_HANDLE);
    mesh.beam(to_3d(outer_edge, y + HANDLE_UPPER_BEND * scale), to_3d(root, y + HANDLE_TOP * scale), half_width, GLASS_HANDLE);
}

const FLAMINGO_PINK: [u8; 3] = [255, 110, 170];
const FLAMINGO_LEGS: [u8; 3] = [60, 50, 56];
const FLAMINGO_BEAK: [u8; 3] = [30, 30, 34];

/// A plastic lawn flamingo facing `facing`, standing on `y` (or a giant one with `scale` > 1).
pub(super) fn flamingo(mesh: &mut MeshBuilder, point: Vec2, facing: Vec2, scale: f32, y: f32) {
    const LEG_SPREAD: f32 = 0.08;
    const LEG_HEIGHT: f32 = 0.75;
    const LEG_HALF_WIDTH: f32 = 0.02;
    const BODY_HALF_LENGTH: f32 = 0.32;
    const BODY_HALF_WIDTH: f32 = 0.14;
    const BODY_BOTTOM: f32 = 0.72;
    const BODY_TOP: f32 = 1.0;
    const NECK_HALF_WIDTH: f32 = 0.05;
    const BEAK_HALF_WIDTH: f32 = 0.035;

    let side = perp(facing);
    for offset in [-LEG_SPREAD, LEG_SPREAD] {
        let leg = point + side * (offset * scale);
        mesh.beam(to_3d(leg, y), to_3d(leg, y + LEG_HEIGHT * scale), LEG_HALF_WIDTH * scale, FLAMINGO_LEGS);
    }
    oriented_box(mesh, point, facing, BODY_HALF_LENGTH * scale, BODY_HALF_WIDTH * scale, y + BODY_BOTTOM * scale, y + BODY_TOP * scale, FLAMINGO_PINK, None);
    // the S of the neck up to the head, and the beak pointing down
    let neck_foot = to_3d(point + facing * (0.26 * scale), y + 0.95 * scale);
    let neck_bend = to_3d(point + facing * (0.38 * scale), y + 1.45 * scale);
    let head = to_3d(point + facing * (0.3 * scale), y + 1.6 * scale);
    mesh.beam(neck_foot, neck_bend, NECK_HALF_WIDTH * scale, FLAMINGO_PINK);
    mesh.beam(neck_bend, head, NECK_HALF_WIDTH * scale, FLAMINGO_PINK);
    mesh.beam(head, head + to_3d(facing * (0.2 * scale), -0.12 * scale), BEAK_HALF_WIDTH * scale, FLAMINGO_BEAK);
}
