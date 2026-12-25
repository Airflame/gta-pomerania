//! Parts the landmarks are built from: gable roofs, clocks, helms and crosses.

use crate::render::{shade, to_3d, Light, MeshBuilder, Surface, MATERIAL_ADDITIVE, MATERIAL_GLOW, MATERIAL_PLAIN, PLAIN_UV};
use crate::scenery::shapes::{oriented_box, upward_normal, Frame};
use macroquad::math::{Vec2, Vec3};
use std::f32::consts::TAU;

/// Roofs overhang the side walls by this much (the gable ends by a share of it), and their eaves
/// are this far below the top of the walls.
pub(super) const ROOF_OVERHANG: f32 = 0.3;
const GABLE_END_OVERHANG: f32 = ROOF_OVERHANG * 0.3;
pub(super) const EAVES_DROP: f32 = 0.2;
/// Gable walls stop this far under the ridge.
const GABLE_WALL_BELOW_RIDGE: f32 = 0.2;

/// A gable roof over a box of `half_width` in a frame, from `start` to `end` along its axis, on
/// walls of `height`, rising by `rise`; the ridge runs along the axis. `gable_walls` closes the
/// start and end with wall triangles.
#[allow(clippy::too_many_arguments)]
pub(super) fn gable(mesh: &mut MeshBuilder, frame: &Frame, start: f32, end: f32, half_width: f32, height: f32, rise: f32, roof: [u8; 3], wall: [u8; 3], gable_walls: (bool, bool)) {
    let eaves = height - EAVES_DROP;
    let (roof_start, roof_end) = (start - GABLE_END_OVERHANG, end + GABLE_END_OVERHANG);
    let first_eaves_start = to_3d(frame.point(roof_start, -half_width - ROOF_OVERHANG), eaves);
    let first_eaves_end = to_3d(frame.point(roof_end, -half_width - ROOF_OVERHANG), eaves);
    let second_eaves_start = to_3d(frame.point(roof_start, half_width + ROOF_OVERHANG), eaves);
    let second_eaves_end = to_3d(frame.point(roof_end, half_width + ROOF_OVERHANG), eaves);
    let ridge_start = to_3d(frame.point(roof_start, 0.0), height + rise);
    let ridge_end = to_3d(frame.point(roof_end, 0.0), height + rise);
    for corners in [[first_eaves_start, first_eaves_end, ridge_end, ridge_start], [second_eaves_start, second_eaves_end, ridge_end, ridge_start]] {
        mesh.surface_polygon(&corners, shade(roof, upward_normal(corners[0], corners[1], corners[3])), Surface::of_roof(roof));
    }
    for (along, walled, sign) in [(start, gable_walls.0, -1.0f32), (end, gable_walls.1, 1.0)] {
        if walled {
            let normal = frame.axis * sign;
            mesh.triangle(
                to_3d(frame.point(along, -half_width), height),
                to_3d(frame.point(along, half_width), height),
                to_3d(frame.point(along, 0.0), height + rise - GABLE_WALL_BELOW_RIDGE),
                shade(wall, Vec3::new(normal.x, 0.0, normal.y)),
            );
        }
    }
}

const DISC_SEGMENTS: u32 = 16;

/// A flat disc (a clock face etc.) at `centre` in the plane spanned by `axis_x` and `axis_y`
/// (whose lengths are its radii).
fn disc(mesh: &mut MeshBuilder, centre: Vec3, axis_x: Vec3, axis_y: Vec3, color: [u8; 3], material: u8) {
    let first = mesh.vertex_with_material(centre, color, material, PLAIN_UV);
    for segment in 0..DISC_SEGMENTS {
        let angle = segment as f32 / DISC_SEGMENTS as f32 * TAU;
        mesh.vertex_with_material(centre + axis_x * angle.cos() + axis_y * angle.sin(), color, material, PLAIN_UV);
    }
    for segment in 0..DISC_SEGMENTS {
        mesh.indices.extend_from_slice(&[first, first + 1 + segment, first + 1 + (segment + 1) % DISC_SEGMENTS]);
    }
}

const CLOCK_FACE_COLOR: [u8; 3] = [255, 240, 205];
/// The dark rim around the face, this wide, this far off the wall (the face and hands further).
const CLOCK_RIM_WIDTH: f32 = 0.12;
const CLOCK_RIM_OFFSET: f32 = 0.06;
const CLOCK_RIM_COLOR: [u8; 3] = [40, 36, 30];
const CLOCK_FACE_OFFSET: f32 = 0.1;
const CLOCK_HANDS_OFFSET: f32 = 0.16;
const CLOCK_HANDS_COLOR: [u8; 3] = [30, 26, 24];
/// The hands' lengths and half widths, as shares of the radius.
const MINUTE_HAND_LENGTH: f32 = 0.8;
const MINUTE_HAND_WIDTH: f32 = 0.05;
const HOUR_HAND_LENGTH: f32 = 0.55;
const HOUR_HAND_WIDTH: f32 = 0.06;
/// The glow around the face: its offset, its size (a share of the radius) and colour.
const CLOCK_GLOW_OFFSET: f32 = 0.25;
const CLOCK_GLOW_SIZE: f32 = 2.2;
const CLOCK_GLOW_COLOR: [u8; 3] = [90, 80, 60];
/// The face's light on the wall round it and below it: from this many radii out in front of it,
/// aimed back at the wall and this much down per metre back, this bright, reaching this many radii
/// (plus this far, m) in a cone of this half angle (radians).
const CLOCK_LIGHT_OUT: f32 = 1.5;
const CLOCK_LIGHT_DIP: f32 = 0.6;
const CLOCK_LIGHT_BRIGHTNESS: f32 = 1.2;
const CLOCK_LIGHT_RADII: f32 = 5.0;
const CLOCK_LIGHT_RANGE: f32 = 3.0;
const CLOCK_LIGHT_CONE: f32 = 1.1;

/// A glowing clock face of `radius` with hands, at `centre` on a wall facing `normal` (unit,
/// horizontal).
pub(super) fn clock(mesh: &mut MeshBuilder, glow: &mut MeshBuilder, centre: Vec3, normal: Vec3, radius: f32) {
    let side = Vec3::new(-normal.z, 0.0, normal.x);
    let rim_radius = radius + CLOCK_RIM_WIDTH;
    disc(mesh, centre + normal * CLOCK_RIM_OFFSET, side * rim_radius, Vec3::Y * rim_radius, CLOCK_RIM_COLOR, MATERIAL_PLAIN);
    disc(mesh, centre + normal * CLOCK_FACE_OFFSET, side * radius, Vec3::Y * radius, CLOCK_FACE_COLOR, MATERIAL_GLOW);
    let hub = centre + normal * CLOCK_HANDS_OFFSET;
    mesh.beam(hub, hub + Vec3::Y * radius * MINUTE_HAND_LENGTH, radius * MINUTE_HAND_WIDTH, CLOCK_HANDS_COLOR);
    mesh.beam(hub, hub + side * radius * HOUR_HAND_LENGTH, radius * HOUR_HAND_WIDTH, CLOCK_HANDS_COLOR);
    glow.glow_fan(centre + normal * CLOCK_GLOW_OFFSET, side * radius * CLOCK_GLOW_SIZE, Vec3::Y * radius * CLOCK_GLOW_SIZE, CLOCK_GLOW_COLOR, MATERIAL_ADDITIVE);
    let aim = -normal + Vec3::NEG_Y * CLOCK_LIGHT_DIP;
    glow.light(Light::aimed(centre + normal * (radius * CLOCK_LIGHT_OUT), aim, CLOCK_FACE_COLOR, CLOCK_LIGHT_BRIGHTNESS, radius * CLOCK_LIGHT_RADII + CLOCK_LIGHT_RANGE, CLOCK_LIGHT_CONE).nearby());
}

/// A solid of revolution (an onion helm, a dome) through the (height, radius) points of `profile`.
pub(super) fn turned(mesh: &mut MeshBuilder, centre: Vec2, profile: &[(f32, f32)], sides: usize, rotation: f32, color: [u8; 3]) {
    for pair in profile.windows(2) {
        let ((bottom, bottom_radius), (top, top_radius)) = (pair[0], pair[1]);
        mesh.frustum(centre, bottom_radius, top_radius, bottom, top, sides, rotation, color, None);
    }
}

/// The cross's post and arm half widths; the arm at a share of the height, a share of it long
/// to each side.
const CROSS_POST_HALF_WIDTH: f32 = 0.07;
const CROSS_ARM_HALF_WIDTH: f32 = 0.06;
const CROSS_ARM_HEIGHT: f32 = 0.72;
const CROSS_ARM_HALF_LENGTH: f32 = 0.28;

/// A cross of `height` standing on `base`, its arm along `along`.
pub(super) fn cross(mesh: &mut MeshBuilder, base: Vec3, height: f32, along: Vec3, color: [u8; 3]) {
    mesh.beam(base, base + Vec3::Y * height, CROSS_POST_HALF_WIDTH, color);
    let arm = base + Vec3::Y * (height * CROSS_ARM_HEIGHT);
    mesh.beam(arm - along * (height * CROSS_ARM_HALF_LENGTH), arm + along * (height * CROSS_ARM_HALF_LENGTH), CROSS_ARM_HALF_WIDTH, color);
}

/// One step of a buttress against a wall at `wall_point`, sticking out along `out` by twice
/// `half_depth`, from `bottom` to `top`.
#[allow(clippy::too_many_arguments)]
pub(super) fn buttress_step(mesh: &mut MeshBuilder, wall_point: Vec2, out: Vec2, half_depth: f32, half_width: f32, bottom: f32, top: f32, color: [u8; 3]) {
    oriented_box(mesh, wall_point + out * half_depth, out, half_depth, half_width, bottom, top, color, None);
}
