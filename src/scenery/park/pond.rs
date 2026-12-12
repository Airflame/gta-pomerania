//! Swans and swan houses on park ponds with an island.

use super::hash_at;
use crate::geometry;
use crate::osm::{tag, Area};
use crate::render::{shade, to_3d, MeshBuilder};
use crate::scenery::shapes::{from_angle, oriented_box};
use crate::world::{perp, Chunks};
use macroquad::math::{Vec2, Vec3};
use std::f32::consts::{PI, TAU};

/// Ponds larger than this (m²) are lakes, without swans; islands between these sizes get a swan house.
const MAX_POND_AREA: f32 = 60000.0;
const MIN_ISLAND_AREA: f32 = 30.0;
const MAX_ISLAND_AREA: f32 = 3000.0;
/// Up to this many swans swim round an island, a random distance past its shore.
const SWANS_PER_ISLAND: u32 = 4;
const SWAN_MIN_OFFSHORE: f32 = 3.0;
const SWAN_EXTRA_OFFSHORE: f32 = 5.0;

/// Swans on a park pond with an island, and a small swan house on the island. Returns the number of props.
pub fn pond(chunks: &mut Chunks, water: &Area) -> usize {
    let tags = &water.tags;
    let is_pond = tag(tags, "water") == "pond" || tag(tags, "landuse") == "basin";
    let area = geometry::signed_area(&water.outer).abs();
    if !is_pond || area > MAX_POND_AREA || water.holes.is_empty() {
        return 0;
    }
    let mut count = 0;
    for island in &water.holes {
        let island_area = geometry::signed_area(island).abs();
        if !(MIN_ISLAND_AREA..MAX_ISLAND_AREA).contains(&island_area) {
            continue;
        }
        let centre = geometry::centroid(&geometry::open_ring(island));
        let facing = from_angle(hash_at(centre, 61) * TAU);
        swan_house(chunks.on_ground(centre), centre, facing);
        let radius = (island_area / PI).sqrt();
        let on_water = |point: Vec2| geometry::point_in_polygon(point, &water.outer) && !water.holes.iter().any(|hole| geometry::point_in_polygon(point, hole));
        for swan_index in 0..SWANS_PER_ISLAND {
            let angle = hash_at(centre, 62 + swan_index) * TAU;
            let point = centre + from_angle(angle) * (radius + SWAN_MIN_OFFSHORE + SWAN_EXTRA_OFFSHORE * hash_at(centre, 70 + swan_index));
            if on_water(point) {
                // swimming round the island
                swan(chunks.on_ground(point), point, from_angle(angle + PI * 0.5));
                count += 1;
            }
        }
        count += 1;
    }
    count
}

const SWAN_HOUSE_BASE: [u8; 3] = [140, 104, 76];
const SWAN_HOUSE_WALL: [u8; 3] = [238, 234, 226];
const SWAN_HOUSE_ROOF: [u8; 3] = [168, 64, 52];
const SWAN_HOUSE_OPENING: [u8; 3] = [36, 30, 34];

/// A small white swan house on a timber deck, with a red gable roof and an opening at the front.
fn swan_house(mesh: &mut MeshBuilder, centre: Vec2, facing: Vec2) {
    const DECK_HALF_LENGTH: f32 = 1.3;
    const DECK_HALF_WIDTH: f32 = 1.0;
    const DECK_BOTTOM: f32 = 0.1;
    const DECK_TOP: f32 = 0.45;
    const HOUSE_HALF_LENGTH: f32 = 0.8;
    const HOUSE_HALF_WIDTH: f32 = 0.6;
    const HOUSE_TOP: f32 = 1.35;
    const ROOF_HALF_LENGTH: f32 = 0.95;
    const EAVES_REACH: f32 = 0.8;
    const EAVES_HEIGHT: f32 = 1.3;
    const RIDGE_HEIGHT: f32 = 1.85;
    const GABLE_TOP: f32 = 1.82;
    const OPENING_FORWARD: f32 = 0.81;
    const OPENING_HALF_WIDTH: f32 = 0.22;
    const OPENING_TOP: f32 = 0.95;

    let across = perp(facing);
    oriented_box(mesh, centre, facing, DECK_HALF_LENGTH, DECK_HALF_WIDTH, DECK_BOTTOM, DECK_TOP, SWAN_HOUSE_BASE, None);
    oriented_box(mesh, centre, facing, HOUSE_HALF_LENGTH, HOUSE_HALF_WIDTH, DECK_TOP, HOUSE_TOP, SWAN_HOUSE_WALL, None);
    for side in [-1.0f32, 1.0] {
        let eaves = across * (side * EAVES_REACH);
        mesh.quad(
            [
                to_3d(centre - facing * ROOF_HALF_LENGTH + eaves, EAVES_HEIGHT),
                to_3d(centre + facing * ROOF_HALF_LENGTH + eaves, EAVES_HEIGHT),
                to_3d(centre + facing * ROOF_HALF_LENGTH, RIDGE_HEIGHT),
                to_3d(centre - facing * ROOF_HALF_LENGTH, RIDGE_HEIGHT),
            ],
            shade(SWAN_HOUSE_ROOF, Vec3::new(eaves.x, 1.0, eaves.y)),
        );
    }
    for end in [-1.0f32, 1.0] {
        let gable = centre + facing * (end * HOUSE_HALF_LENGTH);
        mesh.triangle(
            to_3d(gable - across * HOUSE_HALF_WIDTH, HOUSE_TOP),
            to_3d(gable + across * HOUSE_HALF_WIDTH, HOUSE_TOP),
            to_3d(gable, GABLE_TOP),
            shade(SWAN_HOUSE_WALL, Vec3::new(facing.x * end, 0.0, facing.y * end)),
        );
    }
    // the opening, facing the water
    let opening = centre + facing * OPENING_FORWARD;
    mesh.quad(
        [
            to_3d(opening - across * OPENING_HALF_WIDTH, DECK_TOP),
            to_3d(opening + across * OPENING_HALF_WIDTH, DECK_TOP),
            to_3d(opening + across * OPENING_HALF_WIDTH, OPENING_TOP),
            to_3d(opening - across * OPENING_HALF_WIDTH, OPENING_TOP),
        ],
        SWAN_HOUSE_OPENING,
    );
}

const SWAN_WHITE: [u8; 3] = [244, 244, 246];
const SWAN_BEAK: [u8; 3] = [236, 120, 40];

/// A swan swimming towards `facing`: body, raised tail, curved neck, head and beak.
fn swan(mesh: &mut MeshBuilder, point: Vec2, facing: Vec2) {
    /// The water line.
    const Y: f32 = 0.2;
    const BODY_HALF_LENGTH: f32 = 0.42;
    const BODY_HALF_WIDTH: f32 = 0.2;
    const BODY_HEIGHT: f32 = 0.24;

    oriented_box(mesh, point, facing, BODY_HALF_LENGTH, BODY_HALF_WIDTH, Y, Y + BODY_HEIGHT, SWAN_WHITE, None);
    // the tail, raised behind
    mesh.triangle(
        to_3d(point - facing * BODY_HALF_LENGTH, Y + BODY_HEIGHT),
        to_3d(point - facing * 0.7, Y + 0.36),
        to_3d(point - facing * BODY_HALF_LENGTH + perp(facing) * 0.01, Y + 0.1),
        shade(SWAN_WHITE, Vec3::Y),
    );
    let neck = [to_3d(point + facing * 0.3, Y + 0.2), to_3d(point + facing * 0.36, Y + 0.55), to_3d(point + facing * 0.3, Y + 0.8)];
    mesh.beam(neck[0], neck[1], 0.05, SWAN_WHITE);
    mesh.beam(neck[1], neck[2], 0.045, SWAN_WHITE);
    let head = neck[2];
    let forward = Vec3::new(facing.x, 0.0, facing.y);
    mesh.beam(head, head + forward * 0.14 + Vec3::Y * 0.02, 0.05, SWAN_WHITE);
    mesh.beam(head + forward * 0.12, head + forward * 0.26 - Vec3::Y * 0.03, 0.025, SWAN_BEAK);
}
