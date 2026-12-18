//! Platforms: the slab (its top level with the rails beside it, plus the platform height), the
//! yellow safety line along the track side, lamps, a shelter and the station's name boards.

use crate::geometry::{self, min_area_rectangle};
use crate::render::{shade, to_3d, Light, MeshBuilder, MATERIAL_ADDITIVE};
use crate::scenery::buildings::out_normal;
use crate::scenery::lettering::two_sided_sign;
use crate::scenery::props::bus_shelter;
use crate::terrain;
use crate::world::railway::{Platform, Station, PLATFORM_EDGE_CLEARANCE};
use crate::world::Chunks;
use macroquad::math::{Vec2, Vec3};

/// The colours of the slab's top and sides (and the ramps').
pub(super) const SLAB_COLOR: [u8; 3] = [148, 146, 154];
pub(super) const SIDE_COLOR: [u8; 3] = [104, 102, 112];
/// The sides reach this far under the ground below them, m.
pub(super) const SIDE_FOOTING: f32 = 0.3;
/// The safety line: inset this far from the edge, this wide, this far above the slab, m.
const SAFETY_LINE_INSET: f32 = 0.5;
const SAFETY_LINE_WIDTH: f32 = 0.12;
const SAFETY_LINE_LIFT: f32 = 0.01;
const SAFETY_LINE_COLOR: [u8; 3] = [240, 200, 40];
/// An edge gets the safety line when it lies within this distance of the rails' middle, m.
const TRACK_EDGE_REACH: f32 = PLATFORM_EDGE_CLEARANCE + 1.2;
/// Over an opening in the side for an underpass, the side comes down this far from the top, m.
pub(super) const LINTEL_DEPTH: f32 = 0.5;
/// Lamps: this far apart, this far in from the back edge of the platform, this tall, m.
const LAMP_SPACING: f32 = 25.0;
const LAMP_BACK_INSET: f32 = 0.6;
const LAMP_HEIGHT: f32 = 4.5;
const LAMP_POST_HALF_WIDTH: f32 = 0.06;
const LAMP_POST_COLOR: [u8; 3] = [60, 62, 74];
/// The lamp's head: half its size, m, and its light colour; its halo, m.
const LAMP_HEAD_HALF_SIZE: f32 = 0.18;
const LAMP_LIGHT: [u8; 3] = [255, 236, 200];
const LAMP_GLOW_RADIUS: f32 = 2.2;
const LAMP_GLOW_COLOR: [u8; 3] = [110, 96, 70];
/// Platforms narrower than this get no shelter or boards, only lamps, m.
const MIN_FURNISHED_WIDTH: f32 = 2.6;
/// The shelter stands this far in from the back edge (its middle), m.
const SHELTER_BACK_INSET: f32 = 1.2;
/// The name boards: a third of the platform's length from its middle, this high (their middle),
/// this long either way, letters this tall, m; on two posts this thick.
const BOARD_SPREAD_SHARE: f32 = 1.0 / 3.0;
const BOARD_HEIGHT: f32 = 2.6;
const BOARD_HALF_LENGTH: f32 = 1.6;
const BOARD_LETTER_HEIGHT: f32 = 0.42;
const BOARD_POST_HALF_WIDTH: f32 = 0.05;
/// The blue of PKP's station boards, and their white letters.
const BOARD_COLOR: [u8; 3] = [24, 60, 150];
const BOARD_LETTER_COLOR: [u8; 3] = [240, 244, 255];

/// Builds a platform and what stands on it. Returns the number of pieces built.
pub(super) fn build(chunks: &mut Chunks, platform: &Platform, stations: &[Station]) -> usize {
    let centre = geometry::centroid(&platform.outline);
    if !chunks.keeps(centre) {
        return 0;
    }
    slab(chunks, platform, centre);
    let rectangle = min_area_rectangle(&platform.outline);
    let axis = rectangle.long_axis;
    let across = Vec2::new(-axis.y, axis.x);
    // towards the back of the platform, away from the track
    let back = if across.dot(platform.towards_track) > 0.0 { -across } else { across };
    let back_line = |along: f32, inset: f32| rectangle.center + axis * along + back * (rectangle.half_width - inset);
    let mut count = 1;
    let lamps = (rectangle.half_length * 2.0 / LAMP_SPACING).floor() as i32;
    for lamp in 0..=lamps {
        let along = (lamp as f32 - lamps as f32 * 0.5) * LAMP_SPACING;
        let foot = back_line(along, LAMP_BACK_INSET);
        if platform.contains(foot) {
            lamp_post(chunks, foot, platform.top_at(foot));
            count += 1;
        }
    }
    if rectangle.half_width * 2.0 < MIN_FURNISHED_WIDTH {
        return count;
    }
    let shelter = back_line(0.0, SHELTER_BACK_INSET.min(rectangle.half_width));
    if platform.contains(shelter) {
        let top = platform.top_at(shelter);
        let variant = geometry::hash01(shelter.x, shelter.y, 41);
        let (mut mesh, mut glow) = (MeshBuilder::new(), MeshBuilder::new());
        bus_shelter(&mut mesh, &mut glow, shelter, axis, back, variant);
        place(chunks, shelter, top, &mesh, &glow);
        count += 1;
    }
    let Some(station) = platform.station.map(|index| &stations[index as usize]) else { return count };
    let name = station.name.to_uppercase();
    for side in [-1.0, 1.0] {
        let board = rectangle.center + axis * (side * rectangle.half_length * BOARD_SPREAD_SHARE);
        if !platform.contains(board) {
            continue;
        }
        let (mut mesh, mut glow) = (MeshBuilder::new(), MeshBuilder::new());
        for end in [-1.0, 1.0] {
            let post = board + axis * (end * BOARD_HALF_LENGTH);
            mesh.beam(to_3d(post, 0.0), to_3d(post, BOARD_HEIGHT), BOARD_POST_HALF_WIDTH, LAMP_POST_COLOR);
        }
        two_sided_sign(&mut mesh, &mut glow, board, axis, BOARD_HALF_LENGTH, BOARD_HEIGHT, BOARD_LETTER_HEIGHT, &name, BOARD_LETTER_COLOR, BOARD_COLOR);
        place(chunks, board, platform.top_at(board), &mesh, &glow);
        count += 1;
    }
    count
}

/// The slab: its top, level with the rails beside each point (with holes for stairwells), and its
/// sides down into the ground (open where an underpass runs under them), with the safety line
/// along the edges beside the track.
fn slab(chunks: &mut Chunks, platform: &Platform, centre: Vec2) {
    let outline = &platform.outline;
    let mesh = chunks.absolute(centre);
    let top = |point: Vec2| to_3d(point, platform.top_at(point));
    for [corner_a, corner_b, corner_c] in geometry::triangulate(outline, &platform.holes) {
        mesh.triangle(top(corner_a), top(corner_b), top(corner_c), shade(SLAB_COLOR, Vec3::Y));
    }
    let count = outline.len();
    for index in 0..count {
        let (start, end) = (outline[index], outline[(index + 1) % count]);
        let normal = out_normal(start, end);
        let color = shade(SIDE_COLOR, Vec3::new(normal.x, 0.0, normal.y));
        let foot = |point: Vec2, top: f32| terrain::height(point).min(top) - SIDE_FOOTING;
        let closed = platform.closed_stretches(index);
        for &(from, to) in &closed {
            let (piece_start, piece_end) = (start.lerp(end, from), start.lerp(end, to));
            let (start_top, end_top) = (platform.top_at(piece_start), platform.top_at(piece_end));
            mesh.quad([to_3d(piece_start, foot(piece_start, start_top)), to_3d(piece_end, foot(piece_end, end_top)), to_3d(piece_end, end_top), to_3d(piece_start, start_top)], color);
        }
        // a lintel over each opening
        let mut opened_from = 0.0;
        for &(from, to) in closed.iter().chain([(1.0, 1.0)].iter()) {
            if from > opened_from {
                let (piece_start, piece_end) = (start.lerp(end, opened_from), start.lerp(end, from));
                let (start_top, end_top) = (platform.top_at(piece_start), platform.top_at(piece_end));
                mesh.quad([to_3d(piece_start, start_top - LINTEL_DEPTH), to_3d(piece_end, end_top - LINTEL_DEPTH), to_3d(piece_end, end_top), to_3d(piece_start, start_top)], color);
            }
            opened_from = to;
        }
        if platform.beside_track((start + end) * 0.5, TRACK_EDGE_REACH) {
            let (outer, inner) = (-normal * SAFETY_LINE_INSET, -normal * (SAFETY_LINE_INSET + SAFETY_LINE_WIDTH));
            let line = |point: Vec2, inset: Vec2| to_3d(point + inset, platform.top_at(point) + SAFETY_LINE_LIFT);
            mesh.quad([line(start, outer), line(end, outer), line(end, inner), line(start, inner)], SAFETY_LINE_COLOR);
        }
    }
}

/// Puts a piece built in local heights (and its lights) on the platform at `point`, whose top is
/// at `top`.
fn place(chunks: &mut Chunks, point: Vec2, top: f32, mesh: &MeshBuilder, glow: &MeshBuilder) {
    chunks.lifted(point, top).append(mesh);
    if !glow.indices.is_empty() {
        chunks.glow_lifted(point, top).append(glow);
    }
}

/// A lamp post standing on the platform at `foot`, its top at `top`.
fn lamp_post(chunks: &mut Chunks, foot: Vec2, top: f32) {
    let mesh = chunks.lifted(foot, top);
    mesh.beam(to_3d(foot, 0.0), to_3d(foot, LAMP_HEIGHT), LAMP_POST_HALF_WIDTH, LAMP_POST_COLOR);
    let head = Vec3::splat(LAMP_HEAD_HALF_SIZE);
    let centre = to_3d(foot, LAMP_HEIGHT);
    mesh.glow_box(centre - head, centre + head, LAMP_LIGHT);
    let glow = chunks.glow_lifted(foot, top);
    for axis in [Vec3::X, Vec3::Z] {
        glow.glow_fan(centre, axis * LAMP_GLOW_RADIUS, Vec3::Y * LAMP_GLOW_RADIUS, LAMP_GLOW_COLOR, MATERIAL_ADDITIVE);
    }
    /// The lamp's light on the platform: its colour times this bright, reaching this far (m) in
    /// a cone of this half angle (radians), from just under its head.
    const LAMP_BRIGHTNESS: f32 = 3.0;
    const LAMP_RANGE: f32 = 16.0;
    const LAMP_CONE: f32 = 1.2;
    glow.light(Light::downward(centre - Vec3::Y * (LAMP_HEAD_HALF_SIZE * 2.0), LAMP_LIGHT, LAMP_BRIGHTNESS, LAMP_RANGE, LAMP_CONE));
}
