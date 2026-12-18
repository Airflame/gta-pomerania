//! The deptak: string lights across it, a row of stalls along it, and the Ferris wheel by it.

use super::parts::{hash_at, sign_text};
use super::{BULBS, DARK, LOUD, MARBLE, PINK, STALL_WORDS, STEEL, WARM, WHITE};
use crate::render::{shade, to_3d, Light, MeshBuilder, MATERIAL_ADDITIVE, MATERIAL_GLOW, MATERIAL_POOL};
use crate::scenery::shapes::{glow_beam, oriented_box, oriented_box_walls, Frame};
use crate::world::{perp, pick, point_at, polyline_length, Chunks};
use macroquad::math::{Vec2, Vec3};
use std::f32::consts::TAU;

/// Strings of lights hang every few metres, from a little way in to a little before the end,
/// between posts just beyond the deptak's edges; they sag in the middle, with a bulb about
/// every 0.7 m.
const STRING_SPACING: f32 = 8.0;
const FIRST_STRING: f32 = 4.0;
const LAST_STRING_MARGIN: f32 = 2.0;
const POST_SETBACK: f32 = 0.5;
const POST_HALF_WIDTH: f32 = 0.06;
const STRING_HEIGHT: f32 = 4.4;
const POST_ABOVE_STRING: f32 = 0.2;
const STRING_SAG: f32 = 0.75;
const BULB_SPACING: f32 = 0.7;
const BULB_HALF_SIZE: f32 = 0.08;
/// Every other string lights the paving and glows along itself.
const PAVING_GLOW_HEIGHT: f32 = 0.45;
const PAVING_GLOW_LENGTH: f32 = 5.0;
const PAVING_GLOW_EXTRA_WIDTH: f32 = 1.0;
const PAVING_GLOW: [u8; 3] = [44, 30, 30];
const STRING_GLOW_BELOW: f32 = 0.4;
const STRING_GLOW_HEIGHT: f32 = 1.0;
const STRING_GLOW: [u8; 3] = [40, 26, 36];
/// The strings' light on the paving, from under every other string: in its hue times this
/// bright, reaching this far (m) in a cone of this half angle (radians).
const STRING_LIGHT_BRIGHTNESS: f32 = 2.0;
const STRING_LIGHT_RANGE: f32 = 12.0;
const STRING_LIGHT_CONE: f32 = 1.3;

/// Strings of coloured bulbs across the deptak (of `half_width`), sagging between two posts.
/// `blocked` rejects post positions. Returns how many there are.
pub(super) fn string_lights(chunks: &mut Chunks, points: &[Vec2], half_width: f32, blocked: &dyn Fn(Vec2) -> bool) -> usize {
    let total = polyline_length(points);
    let mut distance = FIRST_STRING;
    let mut index = 0;
    let mut placed = 0;
    while distance < total - LAST_STRING_MARGIN {
        let (point, direction) = point_at(points, distance);
        distance += STRING_SPACING;
        index += 1;
        let across = perp(direction);
        let (left, right) = (point - across * (half_width + POST_SETBACK), point + across * (half_width + POST_SETBACK));
        if blocked(left) || blocked(right) {
            continue;
        }
        let mut mesh = MeshBuilder::new();
        for post in [left, right] {
            mesh.beam(to_3d(post, 0.0), to_3d(post, STRING_HEIGHT + POST_ABOVE_STRING), POST_HALF_WIDTH, DARK);
        }
        let bulbs = ((half_width * 2.0 + 1.0) / BULB_SPACING).ceil() as i32;
        for bulb in 0..=bulbs {
            let along = bulb as f32 / bulbs as f32;
            let y = STRING_HEIGHT - STRING_SAG * (1.0 - (2.0 * along - 1.0).powi(2));
            let centre = to_3d(left + (right - left) * along, y);
            mesh.glow_box(centre - Vec3::splat(BULB_HALF_SIZE), centre + Vec3::splat(BULB_HALF_SIZE), BULBS[(bulb as usize + index) % 5]);
        }
        chunks.on_ground(point).append(&mesh);
        if index % 2 == 0 {
            let glow = chunks.glow_on_ground(point);
            let across_3d = Vec3::new(across.x, 0.0, across.y);
            glow.glow_fan(
                to_3d(point, PAVING_GLOW_HEIGHT),
                Vec3::new(direction.x, 0.0, direction.y) * PAVING_GLOW_LENGTH,
                across_3d * (half_width + PAVING_GLOW_EXTRA_WIDTH),
                PAVING_GLOW,
                MATERIAL_POOL,
            );
            glow.light(Light::aimed(to_3d(point, STRING_HEIGHT - STRING_GLOW_BELOW), Vec3::NEG_Y, STRING_GLOW, STRING_LIGHT_BRIGHTNESS, STRING_LIGHT_RANGE, STRING_LIGHT_CONE));
            glow.glow_fan(to_3d(point, STRING_HEIGHT - STRING_GLOW_BELOW), across_3d * (half_width + PAVING_GLOW_EXTRA_WIDTH), Vec3::Y * STRING_GLOW_HEIGHT, STRING_GLOW, MATERIAL_ADDITIVE);
        }
        placed += 1;
    }
    placed
}

/// Stalls stand every few metres on alternating sides, from a little way in to a little before
/// the end, just beyond the deptak's edge; they need room of this size.
const STALL_SPACING: f32 = 11.0;
const FIRST_STALL: f32 = 6.0;
const LAST_STALL_MARGIN: f32 = 3.0;
const STALL_SETBACK: f32 = 1.9;
const STALL_ROOM_HALF_LENGTH: f32 = 1.6;
const STALL_ROOM_HALF_WIDTH: f32 = 1.2;
/// The stall's box.
const STALL_HALF_LENGTH: f32 = 1.5;
const STALL_HALF_WIDTH: f32 = 1.1;
const STALL_HEIGHT: f32 = 2.6;

/// Stalls along the deptak (of `half_width`), alternating sides where `clear` finds room.
/// Returns how many there are.
pub(super) fn stalls(chunks: &mut Chunks, walls: &mut Vec<(Vec2, Vec2)>, points: &[Vec2], half_width: f32, clear: &dyn Fn(Vec2, Vec2, f32, f32) -> bool) -> usize {
    let total = polyline_length(points);
    let mut distance = FIRST_STALL;
    let mut index = 0;
    let mut placed = 0;
    while distance < total - LAST_STALL_MARGIN {
        let (point, direction) = point_at(points, distance);
        distance += STALL_SPACING;
        index += 1;
        let side = if index % 2 == 0 { 1.0 } else { -1.0 };
        let outwards = perp(direction) * side;
        let centre = point + outwards * (half_width + STALL_SETBACK);
        if !clear(centre, direction, STALL_ROOM_HALF_LENGTH, STALL_ROOM_HALF_WIDTH) {
            continue;
        }
        let mut mesh = MeshBuilder::new();
        let mut glow = MeshBuilder::new();
        stall(&mut mesh, &mut glow, centre, direction, -outwards, hash_at(centre, 91));
        chunks.on_ground(centre).append(&mesh);
        chunks.glow_on_ground(centre).append(&glow);
        oriented_box_walls(walls, centre, direction, STALL_HALF_LENGTH, STALL_HALF_WIDTH);
        placed += 1;
    }
    placed
}

const COUNTER: [u8; 3] = [240, 240, 236];
const AWNING_LIGHT: [u8; 3] = [250, 248, 240];
const SIGN_BOX: [u8; 3] = [250, 250, 246];
const STALL_LETTERS: [[u8; 3]; 4] = [[255, 40, 140], [20, 120, 220], [230, 40, 40], [120, 40, 200]];
const STALL_GLOW: [u8; 3] = [70, 56, 40];
/// The light out of the hatch: aimed down by this much (per unit out), in its hue times this
/// bright, reaching this far (m) in a cone of this half angle (radians).
const STALL_LIGHT_DIP: f32 = 0.6;
const STALL_LIGHT_BRIGHTNESS: f32 = 2.0;
const STALL_LIGHT_RANGE: f32 = 8.0;
const STALL_LIGHT_CONE: f32 = 1.0;

/// A seaside stall along `direction`, its front towards `front`: a coloured box with a lit
/// serving hatch, a striped awning and a sign on the roof. `seed` (0..1) picks its colours.
fn stall(mesh: &mut MeshBuilder, glow: &mut MeshBuilder, centre: Vec2, direction: Vec2, front: Vec2, seed: f32) {
    /// The serving hatch in the front wall, and the counter in front of it.
    const HATCH_OFFSET: f32 = 1.11;
    const HATCH_HALF_WIDTH: f32 = 1.2;
    const HATCH_BOTTOM: f32 = 0.95;
    const HATCH_TOP: f32 = 2.0;
    const COUNTER_OUT: f32 = 0.2;
    const COUNTER_HALF_LENGTH: f32 = 1.4;
    const COUNTER_HALF_WIDTH: f32 = 0.25;
    const COUNTER_BOTTOM: f32 = 0.9;
    const COUNTER_TOP: f32 = 1.0;
    /// The awning: stripes along the stall's length, sloping out and down from the roof.
    const STRIPES: i32 = 6;
    const STALL_LENGTH: f32 = 3.0;
    const AWNING_TOP: f32 = 2.55;
    const AWNING_BOTTOM: f32 = 2.05;
    const AWNING_DEPTH: f32 = 1.0;
    const AWNING_SLOPE: f32 = 1.6;
    /// The sign box on the roof, with the word on both faces.
    const SIGN_HALF_DEPTH: f32 = 0.12;
    const SIGN_TOP: f32 = 3.4;
    const SIGN_FACE_OFFSET: f32 = 0.13;
    const SIGN_TEXT_HALF_LENGTH: f32 = 1.45;
    const SIGN_TEXT_HEIGHT: f32 = 3.0;
    const SIGN_LETTER_HEIGHT: f32 = 0.6;
    const GLOW_OUT: f32 = 1.5;
    const GLOW_HEIGHT: f32 = 0.45;
    const GLOW_HALF_WIDTH: f32 = 2.5;
    const GLOW_REACH: f32 = 2.0;

    let color = pick(&LOUD, seed);
    oriented_box(mesh, centre, direction, STALL_HALF_LENGTH, STALL_HALF_WIDTH, 0.0, STALL_HEIGHT, color, None);
    let hatch = centre + front * HATCH_OFFSET;
    let (left, right) = (hatch - direction * HATCH_HALF_WIDTH, hatch + direction * HATCH_HALF_WIDTH);
    mesh.quad_with_corner_colors([to_3d(left, HATCH_BOTTOM), to_3d(right, HATCH_BOTTOM), to_3d(right, HATCH_TOP), to_3d(left, HATCH_TOP)], [WARM; 4], MATERIAL_GLOW);
    oriented_box(mesh, hatch + front * COUNTER_OUT, direction, COUNTER_HALF_LENGTH, COUNTER_HALF_WIDTH, COUNTER_BOTTOM, COUNTER_TOP, COUNTER, None);
    // striped awning
    for stripe in 0..STRIPES {
        let (from, to) = (
            -STALL_HALF_LENGTH + STALL_LENGTH * stripe as f32 / STRIPES as f32,
            -STALL_HALF_LENGTH + STALL_LENGTH * (stripe + 1) as f32 / STRIPES as f32,
        );
        let stripe_color = if stripe % 2 == 0 { pick(&LOUD, seed * 7.0 % 1.0) } else { AWNING_LIGHT };
        let (start, end) = (hatch + direction * from, hatch + direction * to);
        mesh.quad(
            [to_3d(start, AWNING_TOP), to_3d(end, AWNING_TOP), to_3d(end + front * AWNING_DEPTH, AWNING_BOTTOM), to_3d(start + front * AWNING_DEPTH, AWNING_BOTTOM)],
            shade(stripe_color, Vec3::new(front.x, AWNING_SLOPE, front.y)),
        );
    }
    // sign box on the roof
    let word = pick(&STALL_WORDS, hash_at(centre, 92));
    oriented_box(mesh, centre, direction, STALL_HALF_LENGTH, SIGN_HALF_DEPTH, STALL_HEIGHT, SIGN_TOP, SIGN_BOX, None);
    let letters = pick(&STALL_LETTERS, hash_at(centre, 93));
    sign_text(mesh, glow, centre + front * SIGN_FACE_OFFSET, front, SIGN_TEXT_HALF_LENGTH, SIGN_TEXT_HEIGHT, SIGN_LETTER_HEIGHT, word, letters);
    sign_text(mesh, glow, centre - front * SIGN_FACE_OFFSET, -front, SIGN_TEXT_HALF_LENGTH, SIGN_TEXT_HEIGHT, SIGN_LETTER_HEIGHT, word, letters);
    glow.glow_fan(
        to_3d(hatch + front * GLOW_OUT, GLOW_HEIGHT),
        Vec3::new(direction.x, 0.0, direction.y) * GLOW_HALF_WIDTH,
        Vec3::new(front.x, 0.0, front.y) * GLOW_REACH,
        STALL_GLOW,
        MATERIAL_POOL,
    );
    let out = Vec3::new(front.x, -STALL_LIGHT_DIP, front.y);
    glow.light(Light::aimed(to_3d(hatch + front * GLOW_OUT, GLOW_HEIGHT), out, STALL_GLOW, STALL_LIGHT_BRIGHTNESS, STALL_LIGHT_RANGE, STALL_LIGHT_CONE));
}

const WHEEL_WHITE: [u8; 3] = [236, 236, 244];
const LEG_WHITE: [u8; 3] = [240, 240, 246];
const BOOTH_LETTERS: [u8; 3] = [255, 255, 240];
const WHEEL_GLOW: [u8; 3] = [40, 18, 40];
const SQUARE_GLOW: [u8; 3] = [50, 30, 40];

/// A Ferris wheel in the plane of the square's long axis (`frame`), with LED spokes and rims,
/// coloured gondolas and a ticket booth.
pub(super) fn ferris_wheel(mesh: &mut MeshBuilder, glow: &mut MeshBuilder, walls: &mut Vec<(Vec2, Vec2)>, frame: &Frame) {
    /// The wheel fits the square, keeping this far from its ends, within limits; its hub is this
    /// far above its bottom.
    const END_CLEARANCE: f32 = 3.0;
    const MIN_RADIUS: f32 = 8.0;
    const MAX_RADIUS: f32 = 17.0;
    const HUB_ABOVE_BOTTOM: f32 = 3.0;
    /// A-frame legs: feet at a share of the radius along and this far to each side, meeting the
    /// axle this far out, on marble footings.
    const FOOT_SPREAD_SHARE: f32 = 0.55;
    const FOOT_OUT: f32 = 3.4;
    const LEG_TOP_OUT: f32 = 2.2;
    const LEG_HALF_WIDTH: f32 = 0.28;
    const FOOTING_HALF_SIZE: f32 = 0.8;
    const FOOTING_HEIGHT: f32 = 0.6;
    const AXLE_HALF_LENGTH: f32 = 2.4;
    const AXLE_HALF_WIDTH: f32 = 0.4;
    /// The two rims, this far each side of the wheel's plane, with spokes and bulbs.
    const SPOKES: i32 = 20;
    const RIM_OFFSET: f32 = 1.4;
    const RIM_HALF_WIDTH: f32 = 0.16;
    const SPOKE_HALF_WIDTH: f32 = 0.05;
    const BULBS_PER_SEGMENT: usize = 3;
    const BULB_HALF_SIZE: f32 = 0.1;
    /// Gondolas on every other spoke, hanging below a crossbar.
    const CROSSBAR_HALF_WIDTH: f32 = 0.07;
    const HANGER_LENGTH: f32 = 0.8;
    const HANGER_HALF_WIDTH: f32 = 0.05;
    const GONDOLA_HALF_LENGTH: f32 = 0.8;
    const GONDOLA_HALF_WIDTH: f32 = 0.9;
    const GONDOLA_BOTTOM: f32 = 2.4;
    const ROOF_HALF_LENGTH: f32 = 0.9;
    const ROOF_HALF_WIDTH: f32 = 1.0;
    const ROOF_TOP: f32 = 0.65;
    /// The ticket booth beside the wheel.
    const BOOTH_OUT: f32 = 5.2;
    const BOOTH_HALF_LENGTH: f32 = 1.6;
    const BOOTH_HALF_WIDTH: f32 = 1.0;
    const BOOTH_HEIGHT: f32 = 2.6;
    const BOOTH_SIGN_OFFSET: f32 = 1.05;
    const BOOTH_SIGN_HALF_LENGTH: f32 = 1.55;
    const BOOTH_SIGN_HEIGHT: f32 = 2.0;
    const BOOTH_LETTER_HEIGHT: f32 = 0.5;
    /// The wheel's glow, and the lit square under it.
    const WHEEL_GLOW_EXTRA: f32 = 6.0;
    const SQUARE_GLOW_HEIGHT: f32 = 0.45;
    const SQUARE_GLOW_EXTRA_LENGTH: f32 = 4.0;
    const SQUARE_GLOW_HALF_WIDTH: f32 = 8.0;
    /// The wheel's light on the square: from this far under the hub (m), in the square's glow's
    /// hue times this bright, reaching this far past the ground (m) in a cone of this half angle
    /// (radians).
    const WHEEL_LIGHT_BELOW_HUB: f32 = 0.8;
    const WHEEL_LIGHT_BRIGHTNESS: f32 = 2.5;
    const WHEEL_LIGHT_PAST_GROUND: f32 = 8.0;
    const WHEEL_LIGHT_CONE: f32 = 1.3;

    let radius = (frame.half_length - END_CLEARANCE).clamp(MIN_RADIUS, MAX_RADIUS);
    let hub_height = radius + HUB_ABOVE_BOTTOM;
    let (along, across) = (Vec3::new(frame.axis.x, 0.0, frame.axis.y), Vec3::new(frame.across.x, 0.0, frame.across.y));
    let hub = to_3d(frame.centre, hub_height);
    // A-frame legs and the axle
    for side in [-1.0f32, 1.0] {
        for end in [-1.0f32, 1.0] {
            let foot = frame.point(end * radius * FOOT_SPREAD_SHARE, side * FOOT_OUT);
            mesh.beam(to_3d(foot, 0.0), hub + across * (side * LEG_TOP_OUT), LEG_HALF_WIDTH, LEG_WHITE);
            oriented_box(mesh, foot, frame.axis, FOOTING_HALF_SIZE, FOOTING_HALF_SIZE, 0.0, FOOTING_HEIGHT, MARBLE, None);
            oriented_box_walls(walls, foot, frame.axis, FOOTING_HALF_SIZE, FOOTING_HALF_SIZE);
        }
    }
    mesh.beam(hub - across * AXLE_HALF_LENGTH, hub + across * AXLE_HALF_LENGTH, AXLE_HALF_WIDTH, STEEL);
    // the point at spoke `spoke` on the rim `offset` out of the wheel's plane
    let rim = |spoke: i32, offset: f32| {
        let angle = spoke as f32 / SPOKES as f32 * TAU;
        hub + along * (angle.cos() * radius) + Vec3::Y * (angle.sin() * radius) + across * offset
    };
    for offset in [-RIM_OFFSET, RIM_OFFSET] {
        for spoke in 0..SPOKES {
            let (start, end) = (rim(spoke, offset), rim(spoke + 1, offset));
            mesh.beam(start, end, RIM_HALF_WIDTH, WHEEL_WHITE);
            glow_beam(mesh, hub + across * offset, start, SPOKE_HALF_WIDTH, BULBS[spoke as usize % 5]);
            for bulb in 0..BULBS_PER_SEGMENT {
                let along_segment = bulb as f32 / BULBS_PER_SEGMENT as f32;
                let centre = start + (end - start) * along_segment;
                mesh.glow_box(centre - Vec3::splat(BULB_HALF_SIZE), centre + Vec3::splat(BULB_HALF_SIZE), BULBS[(spoke as usize + bulb) % 5]);
            }
        }
    }
    // gondolas hanging from every other spoke
    for spoke in (0..SPOKES).step_by(2) {
        let pivot = rim(spoke, 0.0);
        mesh.beam(rim(spoke, -RIM_OFFSET), rim(spoke, RIM_OFFSET), CROSSBAR_HALF_WIDTH, STEEL);
        let gondola = Vec2::new(pivot.x, pivot.z);
        let color = LOUD[(spoke / 2) as usize % LOUD.len()];
        mesh.beam(pivot, pivot - Vec3::Y * HANGER_LENGTH, HANGER_HALF_WIDTH, STEEL);
        oriented_box(mesh, gondola, frame.axis, GONDOLA_HALF_LENGTH, GONDOLA_HALF_WIDTH, pivot.y - GONDOLA_BOTTOM, pivot.y - HANGER_LENGTH, color, None);
        oriented_box(mesh, gondola, frame.axis, ROOF_HALF_LENGTH, ROOF_HALF_WIDTH, pivot.y - HANGER_LENGTH, pivot.y - ROOF_TOP, WHITE, None);
    }
    // the ticket booth with the LUNAPARK sign
    let booth = frame.point(0.0, BOOTH_OUT);
    oriented_box(mesh, booth, frame.axis, BOOTH_HALF_LENGTH, BOOTH_HALF_WIDTH, 0.0, BOOTH_HEIGHT, PINK, None);
    sign_text(mesh, glow, booth + frame.across * BOOTH_SIGN_OFFSET, frame.across, BOOTH_SIGN_HALF_LENGTH, BOOTH_SIGN_HEIGHT, BOOTH_LETTER_HEIGHT, "LUNAPARK", BOOTH_LETTERS);
    oriented_box_walls(walls, booth, frame.axis, BOOTH_HALF_LENGTH, BOOTH_HALF_WIDTH);
    glow.glow_fan(hub, along * (radius + WHEEL_GLOW_EXTRA), Vec3::Y * (radius + WHEEL_GLOW_EXTRA), WHEEL_GLOW, MATERIAL_ADDITIVE);
    glow.glow_fan(to_3d(frame.centre, SQUARE_GLOW_HEIGHT), along * (radius + SQUARE_GLOW_EXTRA_LENGTH), across * SQUARE_GLOW_HALF_WIDTH, SQUARE_GLOW, MATERIAL_POOL);
    let range = hub_height + WHEEL_LIGHT_PAST_GROUND;
    glow.light(Light::aimed(hub - Vec3::Y * WHEEL_LIGHT_BELOW_HUB, Vec3::NEG_Y, SQUARE_GLOW, WHEEL_LIGHT_BRIGHTNESS, range, WHEEL_LIGHT_CONE));
}
