//! The mallsoft dressing of the halls: palms in planters, glowing fountains, classical busts on
//! columns in pink light, benches, long planters with ferns and round seating islands. Each is
//! built standing at height 0 (the caller lifts it to its floor).

use super::plan::Color;
use crate::render::{shade, to_3d, Light, MeshBuilder, MATERIAL_GLOW, MATERIAL_PLAIN, MATERIAL_POOL};
use crate::scenery::shapes::{flat_disc, from_angle, glow_beam, neon_beam, oriented_box};
use crate::world::perp;
use macroquad::math::{Vec2, Vec3};
use std::f32::consts::TAU;

/// Palms: a round planter this big (radius, height, m), narrower at its foot by this share, with
/// soil this far under its rim (m) over this share of it, in this many sides.
pub(super) const PLANTER_RADIUS: f32 = 0.6;
const PLANTER_HEIGHT: f32 = 0.7;
const PLANTER_FOOT_SHARE: f32 = 0.85;
const SOIL_DEPTH: f32 = 0.05;
const SOIL_SHARE: f32 = 0.92;
const PLANTER_SIDES: usize = 12;
const PLANTER_COLOR: Color = [244, 176, 192];
const SOIL_COLOR: Color = [80, 62, 56];
/// A palm's trunk: this tall and thick at its foot (radius), m, in this many rings of this many
/// sides; it thins by this share up its height, each ring by this share again, and its top leans
/// this far, m.
const TRUNK_HEIGHT: f32 = 3.4;
const TRUNK_RADIUS: f32 = 0.16;
const TRUNK_RINGS: usize = 6;
const TRUNK_SIDES: usize = 6;
const TRUNK_TAPER: f32 = 0.4;
const RING_TAPER_SHARE: f32 = 0.85;
const TRUNK_LEAN: f32 = 0.25;
const TRUNK_COLOR: Color = [150, 118, 96];
/// This many fronds this long and wide (half), m, rising this much at their middle and drooping
/// this much at their tips, m.
const FRONDS: usize = 8;
const FROND_LENGTH: f32 = 1.8;
const FROND_HALF_WIDTH: f32 = 0.28;
const FROND_RISE: f32 = 0.15;
const FROND_DROOP: f32 = 0.7;
const FROND_COLOR: Color = [86, 196, 150];

/// A palm in a round planter, turned by `seed`.
pub(super) fn palm(mesh: &mut MeshBuilder, point: Vec2, axis: Vec2, seed: f32) {
    mesh.frustum(point, PLANTER_RADIUS * PLANTER_FOOT_SHARE, PLANTER_RADIUS, 0.0, PLANTER_HEIGHT, PLANTER_SIDES, 0.0, PLANTER_COLOR, None);
    flat_disc(mesh, point, PLANTER_RADIUS * SOIL_SHARE, PLANTER_HEIGHT - SOIL_DEPTH, PLANTER_SIDES as u32, shade(SOIL_COLOR, Vec3::Y), MATERIAL_PLAIN);
    palm_top(mesh, point, axis, seed, PLANTER_HEIGHT);
}

/// A palm's trunk and fronds from height `foot`.
fn palm_top(mesh: &mut MeshBuilder, point: Vec2, axis: Vec2, seed: f32, foot: f32) {
    let lean = from_angle(seed * TAU) * TRUNK_LEAN;
    for ring in 0..TRUNK_RINGS {
        let (low, high) = (ring as f32 / TRUNK_RINGS as f32, (ring + 1) as f32 / TRUNK_RINGS as f32);
        let centre = point + lean * low * low;
        let radius = TRUNK_RADIUS * (1.0 - TRUNK_TAPER * low);
        mesh.frustum(centre, radius, radius * RING_TAPER_SHARE, foot + TRUNK_HEIGHT * low, foot + TRUNK_HEIGHT * high, TRUNK_SIDES, 0.0, TRUNK_COLOR, None);
    }
    let crown = point + lean;
    let crown_y = foot + TRUNK_HEIGHT;
    let turn = axis.y.atan2(axis.x) + seed * TAU;
    for frond in 0..FRONDS {
        let direction = from_angle(turn + frond as f32 / FRONDS as f32 * TAU);
        let side = perp(direction) * FROND_HALF_WIDTH;
        let side = Vec3::new(side.x, 0.0, side.y);
        let middle = crown + direction * (FROND_LENGTH * 0.5);
        let tip = crown + direction * FROND_LENGTH;
        let (base, mid, end) = (to_3d(crown, crown_y), to_3d(middle, crown_y + FROND_RISE), to_3d(tip, crown_y - FROND_DROOP));
        let color = shade(FROND_COLOR, Vec3::Y);
        mesh.triangle(base, mid + side, mid - side, color);
        mesh.triangle(end, mid - side, mid + side, color);
    }
}

/// Fountains: a basin rim this high and thick, m, in this many sides, its water this far under
/// the rim, m.
const BASIN_RIM_HEIGHT: f32 = 0.5;
const BASIN_RIM_THICKNESS: f32 = 0.3;
const BASIN_SIDES: usize = 24;
const WATER_DEPTH: f32 = 0.1;
const BASIN_COLOR: Color = [196, 236, 232];
const WATER_COLOR: Color = [110, 230, 240];
/// A column this thick (radius, m), narrowing to this share, in this many sides, to an upper
/// bowl this high (m) and this big (share of the basin), this deep (m), narrowing to this share
/// at its foot, in this many sides, filled to this share of its radius this far under its rim, m.
const COLUMN_RADIUS: f32 = 0.22;
const COLUMN_TOP_SHARE: f32 = 0.7;
const COLUMN_SIDES: usize = 10;
const BOWL_HEIGHT: f32 = 1.4;
const BOWL_SHARE: f32 = 0.35;
const BOWL_DEPTH: f32 = 0.25;
const BOWL_FOOT_SHARE: f32 = 0.4;
const BOWL_SIDES: usize = 16;
const BOWL_WATER_SHARE: f32 = 0.9;
const BOWL_WATER_DEPTH: f32 = 0.03;
/// A jet this high over the bowl and this thick (half), m.
const JET_HEIGHT: f32 = 1.1;
const JET_HALF_WIDTH: f32 = 0.05;
const JET_COLOR: Color = [220, 250, 255];
/// The glow over the water: this share (1 / n) of the neon colour.
const WATER_GLOW_DIVISOR: u8 = 3;
/// The fountain's light, shining down from over the top of its jet: in the neon's hue times this
/// bright, from this far over the jet, reaching this far (m) in a cone of this half angle
/// (radians).
const FOUNTAIN_LIGHT_BRIGHTNESS: f32 = 1.5;
const FOUNTAIN_LIGHT_ABOVE_JET: f32 = 0.3;
const FOUNTAIN_LIGHT_RANGE: f32 = 7.0;
const FOUNTAIN_LIGHT_CONE: f32 = 1.2;

/// A round fountain with a bowl on a column, glowing water, and light over it in `neon`.
pub(super) fn fountain(mesh: &mut MeshBuilder, glow: &mut MeshBuilder, point: Vec2, radius: f32, neon: Color) {
    let inner = radius - BASIN_RIM_THICKNESS;
    mesh.frustum(point, radius, radius, 0.0, BASIN_RIM_HEIGHT, BASIN_SIDES, 0.0, BASIN_COLOR, None);
    mesh.frustum(point, inner, inner, 0.0, BASIN_RIM_HEIGHT, BASIN_SIDES, 0.0, BASIN_COLOR, None);
    flat_disc(mesh, point, radius, BASIN_RIM_HEIGHT, BASIN_SIDES as u32, shade(BASIN_COLOR, Vec3::Y), MATERIAL_PLAIN);
    flat_disc(mesh, point, inner, BASIN_RIM_HEIGHT - WATER_DEPTH, BASIN_SIDES as u32, WATER_COLOR, MATERIAL_GLOW);
    mesh.frustum(point, COLUMN_RADIUS, COLUMN_RADIUS * COLUMN_TOP_SHARE, 0.0, BOWL_HEIGHT, COLUMN_SIDES, 0.0, BASIN_COLOR, None);
    let bowl = radius * BOWL_SHARE;
    mesh.frustum(point, bowl * BOWL_FOOT_SHARE, bowl, BOWL_HEIGHT - BOWL_DEPTH, BOWL_HEIGHT, BOWL_SIDES, 0.0, BASIN_COLOR, None);
    flat_disc(mesh, point, bowl * BOWL_WATER_SHARE, BOWL_HEIGHT - BOWL_WATER_DEPTH, BOWL_SIDES as u32, WATER_COLOR, MATERIAL_GLOW);
    glow_beam(mesh, to_3d(point, BOWL_HEIGHT), to_3d(point, BOWL_HEIGHT + JET_HEIGHT), JET_HALF_WIDTH, JET_COLOR);
    let halo = neon.map(|channel| channel / WATER_GLOW_DIVISOR);
    glow.glow_fan(to_3d(point, BASIN_RIM_HEIGHT), Vec3::X * radius, Vec3::Z * radius, halo, MATERIAL_POOL);
    let light = to_3d(point, BOWL_HEIGHT + JET_HEIGHT + FOUNTAIN_LIGHT_ABOVE_JET);
    glow.light(Light::aimed(light, Vec3::NEG_Y, neon, FOUNTAIN_LIGHT_BRIGHTNESS, FOUNTAIN_LIGHT_RANGE, FOUNTAIN_LIGHT_CONE).inside());
}

/// Busts: a plinth this big (half) and high, a fluted column this tall and thick (radius),
/// narrowing to this share, in this many sides, under a capital this big (half) and thick, m.
pub(super) const BUST_PLINTH_HALF_SIZE: f32 = 0.45;
const BUST_PLINTH_HEIGHT: f32 = 0.3;
const BUST_COLUMN_HEIGHT: f32 = 1.3;
const BUST_COLUMN_RADIUS: f32 = 0.25;
const BUST_COLUMN_TOP_SHARE: f32 = 0.9;
const BUST_COLUMN_SIDES: usize = 16;
const CAPITAL_HALF_SIZE: f32 = 0.32;
const CAPITAL_HEIGHT: f32 = 0.1;
const MARBLE: Color = [240, 234, 238];
/// The nose stands this far in front of the face, m.
const NOSE_OFFSET: f32 = 0.15;
/// Neon rings the plinth this far out from it, this high, this thick (half), m.
const PLINTH_NEON_GAP: f32 = 0.02;
const PLINTH_NEON_HEIGHT: f32 = 0.05;
const PLINTH_NEON_HALF_WIDTH: f32 = 0.025;
/// The pink light on a bust: this share (1 / n) of the neon colour, in a pool this big (radius)
/// this far above the floor, and a glow on the face this far in front of the column and this
/// high over the capital, this wide and tall (half), m.
const BUST_LIGHT_DIVISOR: u8 = 3;
const BUST_POOL_RADIUS: f32 = 1.6;
const BUST_POOL_LIFT: f32 = 0.03;
const FACE_GLOW_OFFSET: f32 = 0.3;
const FACE_GLOW_HEIGHT: f32 = 0.6;
const FACE_GLOW_HALF_WIDTH: f32 = 0.9;
const FACE_GLOW_HALF_HEIGHT: f32 = 1.1;
/// The pink uplight on a bust: on the floor this far in front of the plinth (m), aimed at the
/// face, in the neon's hue times this bright, reaching this far (m) in a cone of this half angle
/// (radians).
const BUST_LIGHT_OUT: f32 = 1.2;
const BUST_LIGHT_BRIGHTNESS: f32 = 1.5;
const BUST_LIGHT_RANGE: f32 = 6.0;
const BUST_LIGHT_CONE: f32 = 0.6;

/// A classical marble bust on a fluted column, lit pink from below; `neon` rings its plinth.
pub(super) fn bust(mesh: &mut MeshBuilder, glow: &mut MeshBuilder, point: Vec2, axis: Vec2, neon: Color) {
    let turn = axis.y.atan2(axis.x);
    oriented_box(mesh, point, axis, BUST_PLINTH_HALF_SIZE, BUST_PLINTH_HALF_SIZE, 0.0, BUST_PLINTH_HEIGHT, MARBLE, None);
    mesh.frustum(point, BUST_COLUMN_RADIUS, BUST_COLUMN_RADIUS * BUST_COLUMN_TOP_SHARE, BUST_PLINTH_HEIGHT, BUST_PLINTH_HEIGHT + BUST_COLUMN_HEIGHT, BUST_COLUMN_SIDES, turn, MARBLE, None);
    let capital = BUST_PLINTH_HEIGHT + BUST_COLUMN_HEIGHT;
    oriented_box(mesh, point, axis, CAPITAL_HALF_SIZE, CAPITAL_HALF_SIZE, capital, capital + CAPITAL_HEIGHT, MARBLE, None);
    // shoulders and chest, neck, head, hair, nose (rows: radius at foot, at top, foot, top above
    // the capital, sides)
    let rows: [(f32, f32, f32, f32, usize); 5] = [(0.36, 0.26, 0.1, 0.45, 10), (0.09, 0.09, 0.45, 0.58, 8), (0.14, 0.15, 0.58, 0.78, 10), (0.15, 0.06, 0.78, 0.92, 10), (0.04, 0.0, 0.66, 0.7, 4)];
    let nose = rows.len() - 1;
    for (index, (bottom_radius, top_radius, bottom, top, sides)) in rows.into_iter().enumerate() {
        let centre = if index == nose { point + axis * NOSE_OFFSET } else { point };
        mesh.frustum(centre, bottom_radius, top_radius, capital + bottom, capital + top, sides, turn, MARBLE, None);
    }
    let ring = BUST_PLINTH_HALF_SIZE + PLINTH_NEON_GAP;
    let corner = |along: f32, side: f32| to_3d(point + axis * (along * ring) + perp(axis) * (side * ring), PLINTH_NEON_HEIGHT);
    for (start, end) in [((-1.0, -1.0), (1.0, -1.0)), ((1.0, -1.0), (1.0, 1.0)), ((1.0, 1.0), (-1.0, 1.0)), ((-1.0, 1.0), (-1.0, -1.0))] {
        neon_beam(mesh, corner(start.0, start.1), corner(end.0, end.1), PLINTH_NEON_HALF_WIDTH, neon, true);
    }
    let pink = neon.map(|channel| channel / BUST_LIGHT_DIVISOR);
    glow.glow_fan(to_3d(point, BUST_POOL_LIFT), Vec3::X * BUST_POOL_RADIUS, Vec3::Z * BUST_POOL_RADIUS, pink, MATERIAL_POOL);
    let side = perp(axis);
    glow.glow_fan(to_3d(point + axis * FACE_GLOW_OFFSET, capital + FACE_GLOW_HEIGHT), Vec3::new(side.x, 0.0, side.y) * FACE_GLOW_HALF_WIDTH, Vec3::Y * FACE_GLOW_HALF_HEIGHT, pink, MATERIAL_POOL);
    let lamp = to_3d(point + axis * (BUST_PLINTH_HALF_SIZE + BUST_LIGHT_OUT), PLINTH_NEON_HEIGHT);
    glow.light(Light::aimed(lamp, to_3d(point, capital + FACE_GLOW_HEIGHT) - lamp, neon, BUST_LIGHT_BRIGHTNESS, BUST_LIGHT_RANGE, BUST_LIGHT_CONE).inside());
}

/// Benches: half as long and deep as this, a seat this high and thick, on legs this far in from
/// its ends and this thick (half), m; lilac with white legs.
pub(super) const BENCH_HALF_LENGTH: f32 = 1.0;
pub(super) const BENCH_HALF_DEPTH: f32 = 0.25;
const BENCH_SEAT: f32 = 0.45;
const BENCH_SEAT_THICKNESS: f32 = 0.08;
const BENCH_LEG_INSET: f32 = 0.15;
const BENCH_LEG_HALF_WIDTH: f32 = 0.06;
const BENCH_COLOR: Color = [204, 182, 236];
const BENCH_LEGS: Color = [240, 240, 246];

/// A bench along `direction`.
pub(super) fn bench(mesh: &mut MeshBuilder, point: Vec2, direction: Vec2) {
    let seat_bottom = BENCH_SEAT - BENCH_SEAT_THICKNESS;
    oriented_box(mesh, point, direction, BENCH_HALF_LENGTH, BENCH_HALF_DEPTH, seat_bottom, BENCH_SEAT, BENCH_COLOR, None);
    for end in [-1.0f32, 1.0] {
        oriented_box(mesh, point + direction * (end * (BENCH_HALF_LENGTH - BENCH_LEG_INSET)), direction, BENCH_LEG_HALF_WIDTH, BENCH_HALF_DEPTH, 0.0, seat_bottom, BENCH_LEGS, None);
    }
}

/// Long planters: half as long and wide as this, this high, m, with this many ferns this big
/// (radius) and tall, m, in this many sides; a fern's lower part is this share of its height and
/// narrows to this share of its radius at its foot.
pub(super) const LONG_PLANTER_HALF_LENGTH: f32 = 1.6;
pub(super) const LONG_PLANTER_HALF_WIDTH: f32 = 0.4;
const LONG_PLANTER_HEIGHT: f32 = 0.6;
const FERN_COLOR: Color = [96, 200, 140];
const FERNS: usize = 3;
const FERN_RADIUS: f32 = 0.45;
const FERN_HEIGHT: f32 = 0.8;
const FERN_SIDES: usize = 7;
const FERN_LOWER_SHARE: f32 = 0.6;
const FERN_FOOT_SHARE: f32 = 0.6;

/// A long planter along `direction`, with ferns.
pub(super) fn planter(mesh: &mut MeshBuilder, point: Vec2, direction: Vec2) {
    oriented_box(mesh, point, direction, LONG_PLANTER_HALF_LENGTH, LONG_PLANTER_HALF_WIDTH, 0.0, LONG_PLANTER_HEIGHT, PLANTER_COLOR, None);
    let waist = LONG_PLANTER_HEIGHT + FERN_HEIGHT * FERN_LOWER_SHARE;
    for fern in 0..FERNS {
        // from -1 to 1 along the planter; it also turns the fern
        let along = (fern as f32 + 0.5) / FERNS as f32 * 2.0 - 1.0;
        let centre = point + direction * (along * (LONG_PLANTER_HALF_LENGTH - FERN_RADIUS));
        mesh.frustum(centre, FERN_RADIUS * FERN_FOOT_SHARE, FERN_RADIUS, LONG_PLANTER_HEIGHT, waist, FERN_SIDES, along, FERN_COLOR, None);
        mesh.frustum(centre, FERN_RADIUS, 0.0, waist, LONG_PLANTER_HEIGHT + FERN_HEIGHT, FERN_SIDES, along, FERN_COLOR, None);
    }
}

/// Seating islands: a round bench this big (radius, m), in this many sides, round a palm in a
/// planter standing this far above the seat, m.
pub(super) const ISLAND_RADIUS: f32 = 1.5;
const ISLAND_SIDES: usize = 16;
const ISLAND_PLANTER_HEIGHT: f32 = 0.3;

/// A round bench round a palm, turned by `seed`.
pub(super) fn island(mesh: &mut MeshBuilder, point: Vec2, axis: Vec2, seed: f32) {
    mesh.frustum(point, ISLAND_RADIUS, ISLAND_RADIUS, 0.0, BENCH_SEAT, ISLAND_SIDES, 0.0, BENCH_COLOR, None);
    flat_disc(mesh, point, ISLAND_RADIUS, BENCH_SEAT, ISLAND_SIDES as u32, shade(BENCH_COLOR, Vec3::Y), MATERIAL_PLAIN);
    mesh.frustum(point, PLANTER_RADIUS, PLANTER_RADIUS, BENCH_SEAT, BENCH_SEAT + ISLAND_PLANTER_HEIGHT, PLANTER_SIDES, 0.0, PLANTER_COLOR, None);
    palm_top(mesh, point, axis, seed, BENCH_SEAT + ISLAND_PLANTER_HEIGHT);
}
