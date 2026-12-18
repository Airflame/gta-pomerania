//! The deptak's artworks, gilded: the giant "MIELNO" letters, gold walruses in sunglasses, the
//! queen of the promenade and twisted gold cubes, on marble pedestals.

use super::parts::{hash_at, led_strip};
use super::{AQUA, GOLD, GOLD_LIGHT, MARBLE, PINK};
use crate::render::{shade, to_3d, Light, MeshBuilder, MATERIAL_ADDITIVE, MATERIAL_POOL};
use crate::scenery::lettering::{glyph, text_columns, GLYPH_ROWS};
use crate::scenery::shapes::{from_angle, oriented_box, oriented_box_walls};
use crate::world::perp;
use macroquad::math::{Vec2, Vec3};
use std::f32::consts::TAU;

const PALE_GOLD: [u8; 3] = [240, 200, 110];
const LED_DOT: [u8; 3] = [255, 244, 210];

/// Each pixel of the giant letters is a gold block this big, standing on a plinth this tall,
/// reaching past the text at the ends; a LED dot on the front of every block.
const LETTER_PIXEL: f32 = 0.55;
const LETTER_HALF_DEPTH: f32 = 0.35;
const PLINTH_HEIGHT: f32 = 0.5;
const PLINTH_END_MARGIN: f32 = 0.8;
const PLINTH_HALF_DEPTH: f32 = 1.0;
const PLINTH_LED_OFFSET: f32 = 1.02;
const PLINTH_LED_BOTTOM: f32 = 0.15;
const PLINTH_LED_TOP: f32 = 0.35;
const LED_DOT_OFFSET: f32 = 0.36;
const LED_DOT_HALF_SIZE: f32 = 0.05;
/// Floodlights on the letters and the ground in front of them.
const LETTERS_GLOW_OUT: f32 = 1.5;
const LETTERS_GLOW_HEIGHT: f32 = 1.8;
const LETTERS_GLOW_EXTRA_WIDTH: f32 = 2.0;
const LETTERS_GLOW_REACH: f32 = 2.2;
const LETTERS_GLOW: [u8; 3] = [90, 66, 24];
const LETTERS_GROUND_GLOW_OUT: f32 = 2.0;
const GROUND_GLOW_HEIGHT: f32 = 0.45;
const LETTERS_GROUND_GLOW_REACH: f32 = 2.5;
const LETTERS_GROUND_GLOW: [u8; 3] = [60, 40, 20];

/// Giant gold letters on a marble plinth at `centre`, with LED edges, facing the deptak.
pub(super) fn big_letters(mesh: &mut MeshBuilder, glow: &mut MeshBuilder, walls: &mut Vec<(Vec2, Vec2)>, centre: Vec2, facing: Vec2, text: &str) {
    let direction = -perp(facing); // text runs left to right as seen from the deptak
    let pixel = LETTER_PIXEL;
    let half_length = text_columns(text) * pixel * 0.5;
    let start = centre - direction * half_length;
    oriented_box(mesh, centre, direction, half_length + PLINTH_END_MARGIN, PLINTH_HALF_DEPTH, 0.0, PLINTH_HEIGHT, MARBLE, None);
    led_strip(
        mesh,
        centre - direction * (half_length + PLINTH_END_MARGIN),
        centre + direction * (half_length + PLINTH_END_MARGIN),
        facing,
        PLINTH_LED_OFFSET,
        PLINTH_LED_BOTTOM,
        PLINTH_LED_TOP,
        PINK,
        AQUA,
    );
    oriented_box_walls(walls, centre, direction, half_length + PLINTH_END_MARGIN, PLINTH_HALF_DEPTH);
    let mut first_column = 0.0;
    for character in text.chars() {
        let rows = glyph(character);
        for (row_index, row) in rows.iter().enumerate() {
            for (column, bit) in row.chars().enumerate() {
                if bit != '1' {
                    continue;
                }
                let block = start + direction * ((first_column + column as f32 + 0.5) * pixel);
                let top = PLINTH_HEIGHT + (GLYPH_ROWS - row_index as f32) * pixel;
                oriented_box(mesh, block, direction, pixel * 0.5, LETTER_HALF_DEPTH, top - pixel, top, GOLD, None);
                // LED dots on the front face
                let dot = to_3d(block + facing * LED_DOT_OFFSET, top - pixel * 0.5);
                mesh.glow_box(dot - Vec3::splat(LED_DOT_HALF_SIZE), dot + Vec3::splat(LED_DOT_HALF_SIZE), LED_DOT);
            }
        }
        first_column += rows[0].len() as f32 + 1.0;
    }
    let along = Vec3::new(direction.x, 0.0, direction.y);
    /// The floodlight on the letters: in its hue times this bright.
    const LETTERS_LIGHT_BRIGHTNESS: f32 = 2.0;
    let lit = to_3d(centre + facing * LETTERS_GLOW_OUT, LETTERS_GLOW_HEIGHT);
    glow.glow_fan(lit, along * (half_length + LETTERS_GLOW_EXTRA_WIDTH), Vec3::Y * LETTERS_GLOW_REACH, LETTERS_GLOW, MATERIAL_POOL);
    let facing_3d = Vec3::new(facing.x, 0.0, facing.y);
    glow.light(Light::floodlight(lit, facing_3d, half_length + LETTERS_GLOW_EXTRA_WIDTH, LETTERS_GLOW_REACH, 0.0, LETTERS_GLOW, LETTERS_LIGHT_BRIGHTNESS));
    glow.glow_fan(
        to_3d(centre + facing * LETTERS_GROUND_GLOW_OUT, GROUND_GLOW_HEIGHT),
        along * (half_length + LETTERS_GLOW_EXTRA_WIDTH),
        Vec3::new(facing.x, 0.0, facing.y) * LETTERS_GROUND_GLOW_REACH,
        LETTERS_GROUND_GLOW,
        MATERIAL_ADDITIVE,
    );
}

/// A pedestal's sides, how it narrows to the top, its gold top band and pink LED ring.
const PEDESTAL_SIDES: usize = 12;
const PEDESTAL_TOP_SHARE: f32 = 0.92;
const PEDESTAL_BAND_SHARE: f32 = 1.04;
const PEDESTAL_BAND_HEIGHT: f32 = 0.18;
const PEDESTAL_RING_SHARE: f32 = 1.01;
const PEDESTAL_RING_BOTTOM: f32 = 0.15;
const PEDESTAL_RING_TOP: f32 = 0.3;
/// Floodlights on the statue above the pedestal, and the pink glow round its foot.
const STATUE_GLOW_ABOVE: f32 = 1.2;
const STATUE_GLOW_EXTRA_RADIUS: f32 = 1.5;
const STATUE_GLOW_REACH: f32 = 2.5;
const STATUE_GLOW: [u8; 3] = [70, 50, 20];
const FOOT_GLOW_HEIGHT: f32 = 0.42;
const FOOT_GLOW_EXTRA_RADIUS: f32 = 2.5;
const FOOT_GLOW: [u8; 3] = [50, 10, 36];

/// A marble pedestal of `radius` and `height` with a pink LED ring.
fn pedestal(mesh: &mut MeshBuilder, glow: &mut MeshBuilder, point: Vec2, radius: f32, height: f32) {
    mesh.frustum(point, radius, radius * PEDESTAL_TOP_SHARE, 0.0, height, PEDESTAL_SIDES, 0.0, MARBLE, None);
    mesh.frustum(point, radius * PEDESTAL_BAND_SHARE, radius * PEDESTAL_BAND_SHARE, height - PEDESTAL_BAND_HEIGHT, height, PEDESTAL_SIDES, 0.0, GOLD, None);
    let first_vertex = mesh.vertices.len();
    mesh.frustum(point, radius * PEDESTAL_RING_SHARE, radius * PEDESTAL_RING_SHARE, PEDESTAL_RING_BOTTOM, PEDESTAL_RING_TOP, PEDESTAL_SIDES, 0.0, PINK, None);
    mesh.mark_self_lit(first_vertex, PINK);
    /// The floodlight on the statue (from the south): in its hue times this bright.
    const STATUE_LIGHT_BRIGHTNESS: f32 = 2.0;
    for axis in [Vec3::X, Vec3::Z] {
        glow.glow_fan(to_3d(point, height + STATUE_GLOW_ABOVE), axis * (radius + STATUE_GLOW_EXTRA_RADIUS), Vec3::Y * STATUE_GLOW_REACH, STATUE_GLOW, MATERIAL_POOL);
    }
    glow.glow_fan(to_3d(point, FOOT_GLOW_HEIGHT), Vec3::X * (radius + FOOT_GLOW_EXTRA_RADIUS), Vec3::Z * (radius + FOOT_GLOW_EXTRA_RADIUS), FOOT_GLOW, MATERIAL_POOL);
    let lit = to_3d(point, height + STATUE_GLOW_ABOVE);
    glow.light(Light::floodlight(lit, Vec3::Z, radius + STATUE_GLOW_EXTRA_RADIUS, STATUE_GLOW_REACH, 0.0, STATUE_GLOW, STATUE_LIGHT_BRIGHTNESS));
}

const MUZZLE: [u8; 3] = [236, 196, 100];
const TUSK: [u8; 3] = [250, 248, 236];
const SUNGLASSES: [u8; 3] = [20, 20, 28];
const GLINT: [u8; 3] = [255, 255, 255];

/// A gold walrus in sunglasses, sitting up on its front flippers (the "morsy", Mielno's winter
/// swimmers), on a pedestal.
pub(super) fn walrus(mesh: &mut MeshBuilder, glow: &mut MeshBuilder, point: Vec2, facing: Vec2) {
    const PEDESTAL_RADIUS: f32 = 1.6;
    const PEDESTAL_HEIGHT: f32 = 0.8;
    const SIDES: usize = 10;
    let y = PEDESTAL_HEIGHT;
    pedestal(mesh, glow, point, PEDESTAL_RADIUS, y);
    let side = perp(facing);
    // the body, leaning forward as it rises: (forward of its back, bottom radius, top radius,
    // bottom, top above the pedestal)
    let back = point - facing * 0.5;
    let body: [(f32, f32, f32, f32, f32); 3] = [(0.0, 1.15, 1.2, 0.0, 0.6), (0.15, 1.2, 0.95, 0.6, 1.6), (0.3, 0.95, 0.75, 1.6, 2.3)];
    for (forward, bottom_radius, top_radius, bottom, top) in body {
        mesh.frustum(back + facing * forward, bottom_radius, top_radius, y + bottom, y + top, SIDES, 0.0, GOLD, None);
    }
    let head = back + facing * 0.55;
    mesh.frustum(head, 0.75, 0.62, y + 2.3, y + 2.8, SIDES, 0.0, GOLD, None);
    mesh.frustum(head, 0.62, 0.2, y + 2.8, y + 3.1, SIDES, 0.0, GOLD, None);
    // muzzle, tusks and sunglasses
    let muzzle = head + facing * 0.55;
    oriented_box(mesh, muzzle, side, 0.42, 0.22, y + 2.2, y + 2.55, MUZZLE, None);
    for offset in [-0.22f32, 0.22] {
        let root = to_3d(muzzle + side * offset + facing * 0.12, y + 2.25);
        mesh.beam(root, root + to_3d(facing * 0.25, -1.0), 0.06, TUSK);
    }
    let glasses = head + facing * 0.5;
    oriented_box(mesh, glasses, side, 0.55, 0.06, y + 2.62, y + 2.82, SUNGLASSES, None);
    let glint = to_3d(glasses + facing * 0.07 + side * 0.3, y + 2.78);
    mesh.glow_box(glint - Vec3::splat(0.04), glint + Vec3::splat(0.04), GLINT);
    // front flippers
    for flipper_side in [-1.0f32, 1.0] {
        let root = back + side * (0.95 * flipper_side) + facing * 0.4;
        mesh.triangle(
            to_3d(root, y + 1.4),
            to_3d(root + facing * 0.7 + side * (0.35 * flipper_side), y + 0.02),
            to_3d(root - facing * 0.3 + side * (0.3 * flipper_side), y + 0.02),
            shade(GOLD, Vec3::new(flipper_side * side.x, 0.3, flipper_side * side.y)),
        );
    }
}

const STAR: [u8; 3] = [255, 250, 200];
const STAR_GLOW: [u8; 3] = [120, 100, 50];
/// The star's light on the statue and round its pedestal, and the crown's on the statue: from
/// just over each, shining down, this bright, reaching this far (m) in a cone of this half angle
/// (radians).
const STAR_LIGHT_BRIGHTNESS: f32 = 2.5;
const STAR_LIGHT_RANGE: f32 = 10.0;
const STAR_LIGHT_CONE: f32 = 1.3;
const CROWN_LIGHT_BRIGHTNESS: f32 = 1.0;
const CROWN_LIGHT_RANGE: f32 = 5.0;
const CROWN_LIGHT_CONE: f32 = 1.2;

/// The "Queen of the Promenade" as a gold statue holding up a glowing star, on a pedestal.
pub(super) fn queen(mesh: &mut MeshBuilder, glow: &mut MeshBuilder, point: Vec2, facing: Vec2) {
    const PEDESTAL_RADIUS: f32 = 1.4;
    const PEDESTAL_HEIGHT: f32 = 1.6;
    const CROWN_POINTS: i32 = 5;
    const CROWN_RADIUS: f32 = 0.17;
    const CROWN_POINT_HALF_WIDTH: f32 = 0.04;
    const ARM_HALF_WIDTH: f32 = 0.08;
    const STAR_ABOVE_HAND: f32 = 0.2;
    const STAR_HALF_SIZE: f32 = 0.22;
    const STAR_GLOW_RADIUS: f32 = 2.2;
    let y = PEDESTAL_HEIGHT;
    pedestal(mesh, glow, point, PEDESTAL_RADIUS, y);
    // gown, bodice, neck and head
    mesh.frustum(point, 0.95, 0.38, y, y + 2.2, 12, 0.0, GOLD, None);
    mesh.frustum(point, 0.38, 0.3, y + 2.2, y + 3.0, 10, 0.0, GOLD, None);
    mesh.frustum(point, 0.14, 0.14, y + 3.0, y + 3.15, 8, 0.0, GOLD, None);
    mesh.frustum(point, 0.24, 0.2, y + 3.15, y + 3.6, 8, 0.0, GOLD, None);
    // crown
    let half_point = Vec3::new(CROWN_POINT_HALF_WIDTH, 0.0, CROWN_POINT_HALF_WIDTH);
    for crown_point in 0..CROWN_POINTS {
        let tip = point + from_angle(crown_point as f32 / CROWN_POINTS as f32 * TAU) * CROWN_RADIUS;
        mesh.glow_box(to_3d(tip, y + 3.6) - half_point, to_3d(tip, y + 3.9) + half_point, GOLD_LIGHT);
    }
    glow.light(Light::aimed(to_3d(point, y + 4.0), Vec3::NEG_Y, GOLD_LIGHT, CROWN_LIGHT_BRIGHTNESS, CROWN_LIGHT_RANGE, CROWN_LIGHT_CONE).nearby());
    // one arm raised with a star, the other on the hip
    let side = perp(facing);
    let shoulder = to_3d(point + side * 0.32, y + 2.9);
    let hand = shoulder + to_3d(side * 0.3 + facing * 0.15, 1.1);
    mesh.beam(shoulder, hand, ARM_HALF_WIDTH, GOLD);
    let star = hand + Vec3::Y * STAR_ABOVE_HAND;
    mesh.glow_box(star - Vec3::splat(STAR_HALF_SIZE), star + Vec3::splat(STAR_HALF_SIZE), STAR);
    glow.light(Light::aimed(star + Vec3::Y * (STAR_HALF_SIZE * 2.0), Vec3::NEG_Y, STAR, STAR_LIGHT_BRIGHTNESS, STAR_LIGHT_RANGE, STAR_LIGHT_CONE).nearby());
    for axis in [Vec3::X, Vec3::Z] {
        glow.glow_fan(star, axis * STAR_GLOW_RADIUS, Vec3::Y * STAR_GLOW_RADIUS, STAR_GLOW, MATERIAL_ADDITIVE);
    }
    let other_shoulder = to_3d(point - side * 0.32, y + 2.9);
    let elbow = other_shoulder + to_3d(-side * 0.3, -0.5);
    mesh.beam(other_shoulder, elbow, ARM_HALF_WIDTH, GOLD);
    mesh.beam(elbow, to_3d(point - side * 0.3, y + 2.1), ARM_HALF_WIDTH, GOLD);
}

/// Any other artwork in the resort: a stack of twisted gold cubes on a pedestal.
pub(super) fn gold_sculpture(mesh: &mut MeshBuilder, glow: &mut MeshBuilder, point: Vec2) {
    const PEDESTAL_RADIUS: f32 = 1.2;
    const PEDESTAL_HEIGHT: f32 = 1.0;
    const CUBES: i32 = 5;
    /// Each cube is turned a step further and smaller by a step than the one below; cubes are
    /// this many times as tall as wide.
    const TWIST_STEP: f32 = 0.45;
    const RANDOM_TWIST: f32 = 3.0;
    const FIRST_HALF_SIZE: f32 = 0.75;
    const SIZE_STEP: f32 = 0.1;
    const CUBE_ASPECT: f32 = 1.3;
    let y = PEDESTAL_HEIGHT;
    pedestal(mesh, glow, point, PEDESTAL_RADIUS, y);
    for cube in 0..CUBES {
        let angle = cube as f32 * TWIST_STEP + hash_at(point, 94) * RANDOM_TWIST;
        let half_size = FIRST_HALF_SIZE - cube as f32 * SIZE_STEP;
        let bottom = y + cube as f32 * half_size * CUBE_ASPECT;
        let color = if cube % 2 == 0 { GOLD } else { PALE_GOLD };
        oriented_box(mesh, point, from_angle(angle), half_size, half_size, bottom, bottom + half_size * CUBE_ASPECT, color, None);
    }
}
