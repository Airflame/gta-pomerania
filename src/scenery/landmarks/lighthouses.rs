//! The harbour lighthouses of Kołobrzeg (1948) and Darłówko (1885).

use super::masonry::{bay, framed_window, Arch, Face, Part};
use super::parts::{gable, turned};
use crate::render::{to_3d, Facade, Light, MeshBuilder, MATERIAL_ADDITIVE};
use crate::scenery::shapes::{from_angle, oriented_box, Frame};
use macroquad::math::{Vec2, Vec3};
use std::f32::consts::{FRAC_PI_4, TAU};

const WHITE: [u8; 3] = [232, 232, 228];
const DARK: [u8; 3] = [54, 54, 62];
const PANE: [u8; 3] = [40, 42, 54];
/// The lit lantern, and the glow round it: its half size and colour.
const LAMP: [u8; 3] = [255, 244, 206];
const LAMP_GLOW_RADIUS: f32 = 9.0;
const LAMP_GLOW: [u8; 3] = [110, 100, 70];
/// The lantern's light on the gallery and the ground round the tower.
const LAMP_BRIGHTNESS: f32 = 2.0;
const LAMP_RANGE: f32 = 45.0;
const LAMP_CONE: f32 = 1.5;
/// A lantern's glazing bars, and the railing's posts and rails, are this thick (half widths).
const GLAZING_BAR: f32 = 0.05;
const RAIL: f32 = 0.03;
const RAILING_HEIGHT: f32 = 1.1;

/// A round glazed lantern room, lit from inside, between two heights.
fn lantern(mesh: &mut MeshBuilder, glow: &mut MeshBuilder, centre: Vec2, radius: f32, (bottom, top): (f32, f32), sides: usize) {
    let first_vertex = mesh.vertices.len();
    mesh.frustum(centre, radius, radius, bottom, top, sides, 0.0, LAMP, None);
    mesh.mark_self_lit(first_vertex, LAMP);
    for side in 0..sides {
        let bar = centre + from_angle(side as f32 / sides as f32 * TAU) * radius;
        mesh.beam(to_3d(bar, bottom), to_3d(bar, top), GLAZING_BAR, WHITE);
    }
    let middle = to_3d(centre, (bottom + top) * 0.5);
    for axis in [Vec3::X, Vec3::Z] {
        glow.glow_fan(middle, axis * LAMP_GLOW_RADIUS, Vec3::Y * LAMP_GLOW_RADIUS, LAMP_GLOW, MATERIAL_ADDITIVE);
    }
    glow.light(Light::downward(middle, LAMP, LAMP_BRIGHTNESS, LAMP_RANGE, LAMP_CONE));
}

/// A railing on posts along a closed ring of points at height `y`.
fn railing(mesh: &mut MeshBuilder, ring: &[Vec2], y: f32, color: [u8; 3]) {
    for index in 0..ring.len() {
        let (post, next) = (ring[index], ring[(index + 1) % ring.len()]);
        mesh.beam(to_3d(post, y), to_3d(post, y + RAILING_HEIGHT), RAIL, color);
        for share in [0.5, 1.0] {
            mesh.beam(to_3d(post, y + RAILING_HEIGHT * share), to_3d(next, y + RAILING_HEIGHT * share), RAIL, color);
        }
    }
}

fn circle(centre: Vec2, radius: f32, points: usize) -> Vec<Vec2> {
    (0..points).map(|point| centre + from_angle(point as f32 / points as f32 * TAU) * radius).collect()
}

const KOLOBRZEG_BRICK: [u8; 3] = [209, 105, 77];
const KOLOBRZEG_SIDES: usize = 28;
/// The drum of the old fort under the tower: its parapet stands up over its roof.
const FORT_ROOF: f32 = 6.2;
const FORT_PARAPET_TOP: f32 = 6.9;
const FORT_PARAPET_THICKNESS: f32 = 0.6;
const FORT_ROOF_COLOR: [u8; 3] = [150, 140, 130];
/// Its embrasures: how many, how wide, between these heights.
const EMBRASURES: usize = 9;
const EMBRASURE_HALF_WIDTH: f32 = 0.75;
const EMBRASURE_HEIGHTS: (f32, f32) = (3.9, 4.8);
/// The plates of embrasures stand out this far: the drum is many-sided, so its flats lie a little
/// inside its radius.
const EMBRASURE_OUT: f32 = 0.05;
/// The commemorative block against the drum: its size and the light slab on it.
const STELE_HALF_WIDTH: f32 = 1.9;
const STELE_OUT: f32 = 0.9;
const STELE_TOP: f32 = 8.4;
const STELE_SLAB_HALF_WIDTH: f32 = 1.2;
const STELE_SLAB_HEIGHTS: (f32, f32) = (1.6, 7.0);
const STELE_SLAB_OUT: f32 = 0.1;
const STELE_SLAB_COLOR: [u8; 3] = [214, 206, 178];
/// The tower: (radius, height) at its foot and under the corbels.
const SHAFT_FOOT_RADIUS: f32 = 4.3;
const SHAFT_TOP_RADIUS: f32 = 4.0;
const SHAFT_TOP: f32 = 17.8;
/// The light band of small arches under the projecting top.
const CORBELS: usize = 28;
const CORBEL_TOP: f32 = 18.6;
const CORBEL_HALF_WIDTH: f32 = 0.16;
const CORBEL_COLOR: [u8; 3] = [222, 206, 186];
const CROWN_RADIUS: f32 = 4.35;
const CROWN_TOP: f32 = 20.4;
/// The gallery round the open storey under the lantern.
const GALLERY_RADIUS: f32 = 4.6;
const GALLERY_TOP: f32 = 20.7;
const GALLERY_POSTS: usize = 20;
/// The open storey: a core, and columns that carry the upper gallery.
const CORE_RADIUS: f32 = 1.7;
const COLUMN_RING_RADIUS: f32 = 2.5;
const COLUMNS: usize = 8;
const COLUMN_HALF_WIDTH: f32 = 0.12;
const UPPER_GALLERY: (f32, f32) = (23.0, 23.25);
const UPPER_GALLERY_RADIUS: f32 = 3.0;
const UPPER_GALLERY_POSTS: usize = 14;
/// The lantern and its domed roof up to the tip, 26 m up.
const KOLOBRZEG_LANTERN_RADIUS: f32 = 1.75;
const KOLOBRZEG_LANTERN_TOP: f32 = 24.9;
const DOME_OVERHANG: f32 = 0.2;
const DOME_SHOULDER: (f32, f32) = (25.5, 1.2);
const DOME_TOP: f32 = 26.0;
const TIP_TOP: f32 = 27.0;
/// Windows one above the other on four sides, with white surrounds: their feet.
const TOWER_WINDOW_SILLS: [f32; 4] = [7.6, 9.9, 12.2, 14.5];
const TOWER_WINDOW: Arch = Arch::new(0.28, 0.0, 1.0, 0.3);
const TOWER_WINDOW_SURROUND: f32 = 0.24;

/// Kołobrzeg's lighthouse: a round brick tower on the drum of Fort Ujście, with a band of corbel
/// arches, two galleries and a white lantern. `frame` gives the fort's centre, with its radius
/// `fort_radius`; the axis points at the square in front of it.
pub(super) fn kolobrzeg(mesh: &mut MeshBuilder, glow: &mut MeshBuilder, frame: &Frame) {
    let centre = frame.centre;
    let fort_radius = (frame.half_length + frame.half_width) * 0.5;
    let brick = Some(Facade::Brick.blind_uv_offset());
    let turn = frame.rotation();
    mesh.frustum(centre, fort_radius, fort_radius, 0.0, FORT_PARAPET_TOP, KOLOBRZEG_SIDES, turn, KOLOBRZEG_BRICK, brick);
    let inner = fort_radius - FORT_PARAPET_THICKNESS;
    mesh.frustum(centre, fort_radius, inner, FORT_PARAPET_TOP, FORT_PARAPET_TOP, KOLOBRZEG_SIDES, turn, KOLOBRZEG_BRICK, None);
    mesh.frustum(centre, inner, inner, FORT_ROOF, FORT_PARAPET_TOP, KOLOBRZEG_SIDES, turn, KOLOBRZEG_BRICK, None);
    mesh.frustum(centre, inner, 0.0, FORT_ROOF, FORT_ROOF, KOLOBRZEG_SIDES, turn, FORT_ROOF_COLOR, None);
    for embrasure in 0..EMBRASURES {
        // (none behind the stele)
        let angle = turn + (embrasure as f32 + 0.5) / EMBRASURES as f32 * TAU;
        let face = Face::looking(centre, from_angle(angle), fort_radius, EMBRASURE_HALF_WIDTH);
        face.plate(mesh, (-EMBRASURE_HALF_WIDTH, EMBRASURE_HALF_WIDTH), EMBRASURE_HEIGHTS, EMBRASURE_OUT, PANE);
    }
    let stele = Face::looking(centre, frame.axis, fort_radius, STELE_HALF_WIDTH);
    oriented_box(mesh, stele.middle, stele.right, STELE_HALF_WIDTH, STELE_OUT, 0.0, STELE_TOP, KOLOBRZEG_BRICK, None);
    let slab = Face { middle: stele.middle + stele.out * STELE_OUT, ..stele };
    slab.plate(mesh, (-STELE_SLAB_HALF_WIDTH, STELE_SLAB_HALF_WIDTH), STELE_SLAB_HEIGHTS, STELE_SLAB_OUT, STELE_SLAB_COLOR);

    mesh.frustum(centre, SHAFT_FOOT_RADIUS, SHAFT_TOP_RADIUS, FORT_ROOF, SHAFT_TOP, KOLOBRZEG_SIDES, turn, KOLOBRZEG_BRICK, brick);
    for side in 0..4 {
        let out = from_angle(turn + FRAC_PI_4 + side as f32 / 4.0 * TAU);
        for sill in TOWER_WINDOW_SILLS {
            let up = (sill - FORT_ROOF) / (SHAFT_TOP - FORT_ROOF);
            let radius = SHAFT_FOOT_RADIUS + (SHAFT_TOP_RADIUS - SHAFT_FOOT_RADIUS) * up;
            framed_window(mesh, &Face::looking(centre, out, radius, TOWER_WINDOW.half_width), &TOWER_WINDOW.lifted(sill), TOWER_WINDOW_SURROUND, WHITE, PANE);
        }
    }
    mesh.frustum(centre, SHAFT_TOP_RADIUS, CROWN_RADIUS, SHAFT_TOP, CORBEL_TOP, KOLOBRZEG_SIDES, turn, KOLOBRZEG_BRICK, None);
    for corbel in 0..CORBELS {
        let out = from_angle(turn + corbel as f32 / CORBELS as f32 * TAU);
        mesh.beam(to_3d(centre + out * SHAFT_TOP_RADIUS, SHAFT_TOP - CORBEL_HALF_WIDTH), to_3d(centre + out * CROWN_RADIUS, CORBEL_TOP), CORBEL_HALF_WIDTH, CORBEL_COLOR);
    }
    mesh.frustum(centre, CROWN_RADIUS, CROWN_RADIUS, CORBEL_TOP, CROWN_TOP, KOLOBRZEG_SIDES, turn, KOLOBRZEG_BRICK, brick);

    for (radius, bottom, top, posts) in [(GALLERY_RADIUS, CROWN_TOP, GALLERY_TOP, GALLERY_POSTS), (UPPER_GALLERY_RADIUS, UPPER_GALLERY.0, UPPER_GALLERY.1, UPPER_GALLERY_POSTS)] {
        mesh.frustum(centre, radius, radius, bottom, top, KOLOBRZEG_SIDES, turn, DARK, None);
        for y in [bottom, top] {
            mesh.frustum(centre, radius, 0.0, y, y, KOLOBRZEG_SIDES, turn, DARK, None);
        }
        railing(mesh, &circle(centre, radius, posts), top, WHITE);
    }
    mesh.frustum(centre, CORE_RADIUS, CORE_RADIUS, GALLERY_TOP, UPPER_GALLERY.0, COLUMNS, turn, WHITE, None);
    for column in circle(centre, COLUMN_RING_RADIUS, COLUMNS) {
        mesh.beam(to_3d(column, GALLERY_TOP), to_3d(column, UPPER_GALLERY.0), COLUMN_HALF_WIDTH, DARK);
    }
    lantern(mesh, glow, centre, KOLOBRZEG_LANTERN_RADIUS, (UPPER_GALLERY.1, KOLOBRZEG_LANTERN_TOP), COLUMNS * 2);
    let (shoulder, shoulder_radius) = DOME_SHOULDER;
    mesh.frustum(centre, KOLOBRZEG_LANTERN_RADIUS + DOME_OVERHANG, shoulder_radius, KOLOBRZEG_LANTERN_TOP, shoulder, COLUMNS * 2, turn, WHITE, None);
    mesh.frustum(centre, shoulder_radius, 0.0, shoulder, DOME_TOP, COLUMNS * 2, turn, DARK, None);
    mesh.beam(to_3d(centre, DOME_TOP - DOME_OVERHANG), to_3d(centre, TIP_TOP), RAIL, DARK);
}

const DARLOWO_BRICK: [u8; 3] = [204, 91, 70];
const DARLOWO_ROOF: [u8; 3] = [78, 76, 82];
const SHUTTERS: [u8; 3] = [190, 34, 36];
/// The wings of the pilot house round the tower: from, to along the axis and across it, the walls'
/// height, the roof's rise, and whether its ridge runs across.
const PILOT_HOUSE: [(Part, f32, f32, bool); 3] = [
    (((-2.1, 8.4), (-5.7, 2.0)), 5.4, 2.3, false),
    (((-8.4, -2.1), (-5.1, -0.2)), 4.4, 1.6, false),
    (((-0.7, 5.4), (2.0, 5.6)), 4.4, 1.5, true),
];
const PLINTH_TOP: f32 = 0.9;
const PLINTH_OUT: f32 = 0.08;
const PLINTH_COLOR: [u8; 3] = [140, 138, 136];
/// Windows between red shutters, about this far apart.
const HOUSE_WINDOW_SPACING: f32 = 2.4;
const HOUSE_WINDOW: Arch = Arch::new(0.42, 1.7, 3.1, 0.14);
const HOUSE_WINDOW_OUT: f32 = 0.05;
const SHUTTER_WIDTH: f32 = 0.4;
const SHUTTER_GAP: f32 = 0.04;
/// The tower stands here in the house (along, across), this wide, up to the balcony.
const DARLOWO_TOWER: (f32, f32) = (3.6, -1.4);
const DARLOWO_TOWER_HALF_SIDE: f32 = 2.1;
const DARLOWO_TOWER_TOP: f32 = 16.2;
const DARLOWO_TOWER_WINDOW: Arch = Arch::new(0.4, 0.0, 1.5, 0.4);
const DARLOWO_TOWER_WINDOW_SILLS: [f32; 2] = [9.2, 12.4];
const DARLOWO_CORNICE: (f32, f32) = (15.5, 16.2);
const DARLOWO_CORNICE_OUT: f32 = 0.22;
const BALCONY_OUT: f32 = 0.45;
const BALCONY_TOP: f32 = 16.45;
/// The white iron lantern room of 1927 and its helm, 21 m up.
const DARLOWO_LANTERN_RADIUS: f32 = 1.3;
const DARLOWO_LANTERN_FOOT: f32 = 17.4;
const DARLOWO_LANTERN_TOP: f32 = 18.9;
const DARLOWO_LANTERN_SIDES: usize = 10;
/// The helm's profile: (height, radius).
const DARLOWO_HELM: [(f32, f32); 5] = [(18.9, 1.55), (19.5, 1.0), (20.1, 0.45), (20.6, 0.35), (21.2, 0.05)];

/// Darłówko's lighthouse: a square brick tower rising out of the harbour pilots' house, with a
/// white balcony and an iron lantern. The frame's axis runs along the house.
pub(super) fn darlowo(mesh: &mut MeshBuilder, glow: &mut MeshBuilder, frame: &Frame) {
    for ((along, across), height, rise, ridge_across) in PILOT_HOUSE {
        let wing = frame.part(along, across);
        oriented_box(mesh, wing.centre, wing.axis, wing.half_length + PLINTH_OUT, wing.half_width + PLINTH_OUT, 0.0, PLINTH_TOP, PLINTH_COLOR, None);
        for face in Face::all(&wing) {
            face.wall(mesh, (-face.half_width, face.half_width), (0.0, height), 0.0, DARLOWO_BRICK);
            let windows = (2.0 * face.half_width / HOUSE_WINDOW_SPACING) as usize;
            for window in 0..windows {
                let (left, right) = bay(-face.half_width, face.half_width, windows, window);
                let middle = (left + right) * 0.5;
                framed_shutters(mesh, &face, middle);
            }
        }
        let roof = if ridge_across { wing.crosswise() } else { wing };
        gable(mesh, &roof, -roof.half_length, roof.half_length, roof.half_width, height, rise, DARLOWO_ROOF, DARLOWO_BRICK, (true, true));
    }

    let centre = frame.point(DARLOWO_TOWER.0, DARLOWO_TOWER.1);
    let half_side = DARLOWO_TOWER_HALF_SIDE;
    for out in [frame.axis, -frame.axis, frame.across, -frame.across] {
        let face = Face::looking(centre, out, half_side, half_side);
        face.wall(mesh, (-half_side, half_side), (0.0, DARLOWO_TOWER_TOP), 0.0, DARLOWO_BRICK);
        for sill in DARLOWO_TOWER_WINDOW_SILLS {
            face.arched_plate(mesh, 0.0, &DARLOWO_TOWER_WINDOW.lifted(sill), HOUSE_WINDOW_OUT, PANE);
        }
    }
    let cornice = half_side + DARLOWO_CORNICE_OUT;
    oriented_box(mesh, centre, frame.axis, cornice, cornice, DARLOWO_CORNICE.0, DARLOWO_CORNICE.1, DARLOWO_BRICK, None);
    let balcony = half_side + BALCONY_OUT;
    oriented_box(mesh, centre, frame.axis, balcony, balcony, DARLOWO_TOWER_TOP, BALCONY_TOP, WHITE, None);
    let corners = [(-1.0, -1.0), (0.0, -1.0), (1.0, -1.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0), (-1.0, 1.0), (-1.0, 0.0)];
    railing(mesh, &corners.map(|(along, across)| centre + (frame.axis * along + frame.across * across) * balcony), BALCONY_TOP, WHITE);
    mesh.frustum(centre, DARLOWO_LANTERN_RADIUS, DARLOWO_LANTERN_RADIUS, BALCONY_TOP, DARLOWO_LANTERN_FOOT, DARLOWO_LANTERN_SIDES, 0.0, WHITE, None);
    lantern(mesh, glow, centre, DARLOWO_LANTERN_RADIUS, (DARLOWO_LANTERN_FOOT, DARLOWO_LANTERN_TOP), DARLOWO_LANTERN_SIDES);
    turned(mesh, centre, &DARLOWO_HELM, DARLOWO_LANTERN_SIDES, 0.0, WHITE);
}

/// A window of the pilot house with its open shutters, `middle` along a face.
fn framed_shutters(mesh: &mut MeshBuilder, face: &Face, middle: f32) {
    face.arched_plate(mesh, middle, &HOUSE_WINDOW, HOUSE_WINDOW_OUT, PANE);
    let inner = HOUSE_WINDOW.half_width + SHUTTER_GAP;
    for (left, right) in [(-inner - SHUTTER_WIDTH, -inner), (inner, inner + SHUTTER_WIDTH)] {
        face.plate(mesh, (middle + left, middle + right), (HOUSE_WINDOW.sill, HOUSE_WINDOW.spring), HOUSE_WINDOW_OUT, SHUTTERS);
    }
}
