//! Park furniture: lanterns along lit paths, gazebos and picnic shelters.

use crate::osm::{tag, Tags};
use crate::render::{shade, to_3d, Light, MeshBuilder, MATERIAL_ADDITIVE, MATERIAL_POOL, MATERIAL_TINT};
use crate::terrain::height;
use crate::scenery::shapes::{flat_disc, from_angle, oriented_box};
use crate::world::{perp, point_at, polyline_length, road_style, Chunks, RoadKind, RoadStyle};
use macroquad::math::{Vec2, Vec3};
use std::f32::consts::TAU;

const LANTERN_POLE: [u8; 3] = [38, 44, 46];
const LANTERN_LIGHT: [u8; 3] = [255, 226, 168];

/// Is this a path with lamps (a lit footway, path or cycleway on the ground)? Returns its half-width.
pub fn lit_path(tags: &Tags) -> Option<f32> {
    if tag(tags, "lit") != "yes" || tags.contains_key("bridge") || tags.contains_key("tunnel") || matches!(tag(tags, "highway"), "steps") {
        return None;
    }
    let RoadStyle { half_width, kind, .. } = road_style(tags)?;
    matches!(kind, RoadKind::Foot | RoadKind::Cycle | RoadKind::Pedestrian).then_some(half_width)
}

/// Lanterns stand this far apart, on paths at least this long; the first is placed half the
/// leftover length (at least a minimum) plus a margin in, the last at least an end margin before
/// the end, this far beyond the path's edge.
const LANTERN_SPACING: f32 = 24.0;
const MIN_LANTERN_PATH: f32 = 10.0;
const MIN_LANTERN_LEFTOVER: f32 = 6.0;
const FIRST_LANTERN_MARGIN: f32 = 3.0;
const LAST_LANTERN_MARGIN: f32 = 2.0;
const LANTERN_SETBACK: f32 = 0.5;
/// The glow of the lantern's head, and the pool of light it casts on the path.
const LANTERN_GLOW_HEIGHT: f32 = 3.55;
const LANTERN_GLOW_RADIUS: f32 = 1.1;
const LANTERN_GLOW: [u8; 3] = [110, 90, 60];
const LIGHT_POOL_HEIGHT: f32 = 0.36;
const LIGHT_POOL_RADIUS: f32 = 5.5;
const LIGHT_POOL: [u8; 3] = [70, 56, 34];
/// The lantern's light: from the middle of its lamp (m above the ground), its colour times this
/// bright, reaching this far (m) in a cone of this half angle (radians).
const LANTERN_LIGHT_HEIGHT: f32 = 3.55;
const LANTERN_BRIGHTNESS: f32 = 3.0;
const LANTERN_RANGE: f32 = 14.0;
const LANTERN_CONE: f32 = 1.35;

/// Park lanterns along a lit path: a dark post with a lantern of warm light, alternating sides.
pub fn path_lanterns(chunks: &mut Chunks, points: &[Vec2], half_width: f32) -> usize {
    let total = polyline_length(points);
    if total < MIN_LANTERN_PATH {
        return 0;
    }
    let mut distance = (total % LANTERN_SPACING).max(MIN_LANTERN_LEFTOVER) * 0.5 + FIRST_LANTERN_MARGIN;
    let mut count = 0;
    while distance < total - LAST_LANTERN_MARGIN {
        let (point, direction) = point_at(points, distance);
        let side = if count % 2 == 0 { 1.0 } else { -1.0 };
        let base = point + perp(direction) * side * (half_width + LANTERN_SETBACK);
        lantern(chunks.on_ground(base), base);
        chunks.light(Light::downward(to_3d(base, height(base) + LANTERN_LIGHT_HEIGHT), LANTERN_LIGHT, LANTERN_BRIGHTNESS, LANTERN_RANGE, LANTERN_CONE));
        let glow = chunks.glow_on_ground(base);
        for axis in [Vec3::X, Vec3::Z] {
            glow.glow_fan(to_3d(base, LANTERN_GLOW_HEIGHT), axis * LANTERN_GLOW_RADIUS, Vec3::Y * LANTERN_GLOW_RADIUS, LANTERN_GLOW, MATERIAL_ADDITIVE);
        }
        glow.glow_fan(to_3d(base, LIGHT_POOL_HEIGHT), Vec3::X * LIGHT_POOL_RADIUS, Vec3::Z * LIGHT_POOL_RADIUS, LIGHT_POOL, MATERIAL_POOL);
        distance += LANTERN_SPACING;
        count += 1;
    }
    count
}

/// A cast-iron park lantern: a base, a slim post, a bracket, the lamp and its pointed cap.
fn lantern(mesh: &mut MeshBuilder, point: Vec2) {
    const SIDES: usize = 6;
    const LAMP_BOTTOM: f32 = 3.3;
    const LAMP_TOP: f32 = 3.8;
    const LAMP_HALF_WIDTH: f32 = 0.15;
    mesh.frustum(point, 0.16, 0.12, 0.0, 0.5, SIDES, 0.0, LANTERN_POLE, None);
    mesh.frustum(point, 0.06, 0.05, 0.5, 3.2, SIDES, 0.0, LANTERN_POLE, None);
    mesh.frustum(point, 0.12, 0.2, 3.15, LAMP_BOTTOM, SIDES, 0.0, LANTERN_POLE, None);
    let half_lamp = Vec3::new(LAMP_HALF_WIDTH, 0.0, LAMP_HALF_WIDTH);
    mesh.glow_box(to_3d(point, LAMP_BOTTOM) - half_lamp, to_3d(point, LAMP_TOP) + half_lamp, LANTERN_LIGHT);
    mesh.frustum(point, 0.26, 0.0, LAMP_TOP, 4.05, SIDES, 0.0, LANTERN_POLE, None);
}

/// A shelter: a white octagonal gazebo (altana), or a timber picnic shelter with a table.
/// Shelters at bus stops are left to the bus stops. `turn` (0..1) is the share of a full turn it
/// is turned by. Returns false when nothing is built.
pub fn shelter(mesh: &mut MeshBuilder, point: Vec2, kind: &str, turn: f32) -> bool {
    let facing = from_angle(turn * TAU);
    match kind {
        "public_transport" => false,
        "picnic_shelter" | "lean_to" | "basic_hut" => {
            picnic_shelter(mesh, point, facing);
            true
        }
        _ => {
            gazebo(mesh, point, turn * TAU);
            true
        }
    }
}

const GAZEBO_WHITE: [u8; 3] = [236, 232, 224];
const GAZEBO_FLOOR: [u8; 3] = [176, 168, 160];
const GAZEBO_ROOF: [u8; 3] = [62, 104, 92];
const GAZEBO_FINIAL: [u8; 3] = [210, 180, 90];
const GAZEBO_BENCH: [u8; 3] = [150, 110, 82];

/// An octagonal gazebo of radius 2 m turned by `rotation`: posts, a railing open at the entrance,
/// a tent roof with a finial, and a bench along the inside.
fn gazebo(mesh: &mut MeshBuilder, centre: Vec2, rotation: f32) {
    const RADIUS: f32 = 2.0;
    const SIDES: usize = 8;
    const FLOOR_OVERHANG: f32 = 0.25;
    const FLOOR_TOP: f32 = 0.18;
    const POST_TOP: f32 = 2.55;
    const POST_HALF_WIDTH: f32 = 0.07;
    const RAIL_HEIGHT: f32 = 0.9;
    const RAIL_HALF_WIDTH: f32 = 0.04;
    const LOWER_RAIL_HEIGHT: f32 = 0.45;
    const LOWER_RAIL_HALF_WIDTH: f32 = 0.03;
    const BEAM_HEIGHT: f32 = 2.5;
    const BEAM_HALF_WIDTH: f32 = 0.06;
    const ROOF_OVERHANG: f32 = 0.55;
    const ROOF_APEX: f32 = 4.3;
    const FASCIA_BOTTOM: f32 = 2.47;
    const FINIAL_BOTTOM: f32 = 4.2;
    const FINIAL_TOP: f32 = 4.8;
    const FINIAL_HALF_WIDTH: f32 = 0.05;
    const BENCH_HEIGHT: f32 = 0.48;
    /// Share of the way from a post to the centre that the bench reaches.
    const BENCH_DEPTH_SHARE: f32 = 0.18;
    /// The side between posts 0 and 1 is the entrance, without railing or bench.
    const ENTRANCE: usize = 0;

    flat_disc(mesh, centre, RADIUS + FLOOR_OVERHANG, FLOOR_TOP, SIDES as u32, GAZEBO_FLOOR, MATERIAL_TINT);
    let post = |index: usize| centre + from_angle(rotation + index as f32 / SIDES as f32 * TAU) * RADIUS;
    for side in 0..SIDES {
        let (start, end) = (post(side), post(side + 1));
        mesh.beam(to_3d(start, FLOOR_TOP), to_3d(start, POST_TOP), POST_HALF_WIDTH, GAZEBO_WHITE);
        if side != ENTRANCE {
            mesh.beam(to_3d(start, RAIL_HEIGHT), to_3d(end, RAIL_HEIGHT), RAIL_HALF_WIDTH, GAZEBO_WHITE);
            mesh.beam(to_3d(start, LOWER_RAIL_HEIGHT), to_3d(end, LOWER_RAIL_HEIGHT), LOWER_RAIL_HALF_WIDTH, GAZEBO_WHITE);
        }
        mesh.beam(to_3d(start, BEAM_HEIGHT), to_3d(end, BEAM_HEIGHT), BEAM_HALF_WIDTH, GAZEBO_WHITE);
    }
    // roof: an eight-sided tent with a finial
    mesh.frustum(centre, RADIUS + ROOF_OVERHANG, 0.0, POST_TOP, ROOF_APEX, SIDES, rotation, GAZEBO_ROOF, None);
    mesh.frustum(centre, RADIUS + ROOF_OVERHANG, RADIUS + ROOF_OVERHANG, FASCIA_BOTTOM, POST_TOP, SIDES, rotation, GAZEBO_WHITE, None);
    mesh.beam(to_3d(centre, FINIAL_BOTTOM), to_3d(centre, FINIAL_TOP), FINIAL_HALF_WIDTH, GAZEBO_FINIAL);
    // bench along the inside
    for side in ENTRANCE + 1..SIDES {
        let (start, end) = (post(side), post(side + 1));
        let (inner_start, inner_end) = (start + (centre - start) * BENCH_DEPTH_SHARE, end + (centre - end) * BENCH_DEPTH_SHARE);
        mesh.quad(
            [to_3d(start, BENCH_HEIGHT), to_3d(end, BENCH_HEIGHT), to_3d(inner_end, BENCH_HEIGHT), to_3d(inner_start, BENCH_HEIGHT)],
            shade(GAZEBO_BENCH, Vec3::Y),
        );
    }
}

const TIMBER: [u8; 3] = [138, 98, 66];
const PICNIC_ROOF: [u8; 3] = [120, 70, 56];

/// A timber picnic shelter facing `facing`: four posts, a gable roof along `facing`, and a table
/// with benches.
fn picnic_shelter(mesh: &mut MeshBuilder, centre: Vec2, facing: Vec2) {
    const POST_ALONG: f32 = 1.6;
    const POST_ACROSS: f32 = 1.2;
    const POST_TOP: f32 = 2.3;
    const POST_HALF_WIDTH: f32 = 0.08;
    const ROOF_HALF_LENGTH: f32 = 2.0;
    const EAVES_REACH: f32 = 1.7;
    const EAVES_HEIGHT: f32 = 2.2;
    const RIDGE_HEIGHT: f32 = 3.1;
    /// The slope of the roof planes, for their shading.
    const ROOF_PITCH: f32 = 1.2;
    const GABLE_ALONG: f32 = 1.95;
    const GABLE_HALF_WIDTH: f32 = 1.6;
    const GABLE_BOTTOM: f32 = 2.25;
    const GABLE_TOP: f32 = 3.05;
    const TABLE_HALF_LENGTH: f32 = 1.0;
    const TABLE_HALF_WIDTH: f32 = 0.4;
    const TABLE_BOTTOM: f32 = 0.72;
    const TABLE_TOP: f32 = 0.78;
    const TABLE_LEG_HALF_WIDTH: f32 = 0.06;
    const BENCH_OFFSET: f32 = 0.75;
    const BENCH_HALF_WIDTH: f32 = 0.16;
    const BENCH_BOTTOM: f32 = 0.42;
    const BENCH_TOP: f32 = 0.47;

    let across = perp(facing);
    for (along, sideways) in [(-POST_ALONG, -POST_ACROSS), (POST_ALONG, -POST_ACROSS), (POST_ALONG, POST_ACROSS), (-POST_ALONG, POST_ACROSS)] {
        let post = centre + facing * along + across * sideways;
        mesh.beam(to_3d(post, 0.0), to_3d(post, POST_TOP), POST_HALF_WIDTH, TIMBER);
    }
    // gable roof along the facing
    for side in [-1.0f32, 1.0] {
        let eaves = across * (side * EAVES_REACH);
        let normal = Vec3::new(eaves.x, ROOF_PITCH, eaves.y);
        mesh.quad(
            [
                to_3d(centre - facing * ROOF_HALF_LENGTH + eaves, EAVES_HEIGHT),
                to_3d(centre + facing * ROOF_HALF_LENGTH + eaves, EAVES_HEIGHT),
                to_3d(centre + facing * ROOF_HALF_LENGTH, RIDGE_HEIGHT),
                to_3d(centre - facing * ROOF_HALF_LENGTH, RIDGE_HEIGHT),
            ],
            shade(PICNIC_ROOF, normal),
        );
    }
    for end in [-1.0f32, 1.0] {
        let gable = centre + facing * (end * GABLE_ALONG);
        mesh.triangle(
            to_3d(gable - across * GABLE_HALF_WIDTH, GABLE_BOTTOM),
            to_3d(gable + across * GABLE_HALF_WIDTH, GABLE_BOTTOM),
            to_3d(gable, GABLE_TOP),
            shade(TIMBER, Vec3::new(facing.x * end, 0.0, facing.y * end)),
        );
    }
    // table and benches
    oriented_box(mesh, centre, facing, TABLE_HALF_LENGTH, TABLE_HALF_WIDTH, TABLE_BOTTOM, TABLE_TOP, TIMBER, None);
    mesh.beam(to_3d(centre, 0.0), to_3d(centre, TABLE_BOTTOM), TABLE_LEG_HALF_WIDTH, TIMBER);
    for side in [-1.0f32, 1.0] {
        oriented_box(mesh, centre + across * (side * BENCH_OFFSET), facing, TABLE_HALF_LENGTH, BENCH_HALF_WIDTH, BENCH_BOTTOM, BENCH_TOP, TIMBER, None);
    }
}
