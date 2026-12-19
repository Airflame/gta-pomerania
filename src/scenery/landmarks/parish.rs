//! The parish churches of the Assumption in Bobolice (1882-1886, neo-Gothic) and in Polanów (its
//! old tower, with a neo-Gothic belfry, nave and transept).
//!
//! Their frames' axes run from the tower to the apse; the parts are placed on them as the outlines
//! on the map have them (along from the middle, and across).

use super::masonry::{band, bay, brick_box, hipped_roof, pinnacle, Apse, Arch, Face, Part, SteppedGable};
use super::parts::{buttress_step, clock, cross, gable};
use super::GOLD;
use crate::render::{shade, to_3d, Facade, MeshBuilder};
use crate::scenery::shapes::{from_angle, oriented_box, upward_normal, Frame};
use macroquad::math::Vec3;
use std::f32::consts::{FRAC_PI_8, TAU};

const GLASS: [u8; 3] = [48, 44, 56];
const DOOR: [u8; 3] = [92, 46, 38];
const COPING: [u8; 3] = [92, 88, 92];
const FLOODLIGHT: [u8; 3] = [58, 36, 22];
const SPIRE_SIDES: usize = 8;
/// The inradius of an octagon as a share of its radius.
const OCTAGON_INRADIUS: f32 = 0.924;
/// Panes and louvres stand this far proud of their wall.
const PANE_OUT: f32 = 0.06;

/// Two steps of a buttress (half depth, bottom, top).
type ButtressSteps = [(f32, f32, f32); 2];

/// The side walls of a nave: a tall window in each bay, and buttresses between them.
fn bays(mesh: &mut MeshBuilder, face: &Face, height: f32, count: usize, steps: &ButtressSteps, half_width: f32, brick: [u8; 3]) {
    let span = (-face.half_width, face.half_width);
    face.lancets(mesh, span, (0.0, height), count, brick);
    for pier in 0..=count {
        let right = bay(span.0, span.1, count, pier).0.clamp(span.0 + half_width, span.1 - half_width);
        for &(half_depth, bottom, top) in steps {
            buttress_step(mesh, face.middle + face.right * right, face.out, half_depth, half_width, bottom, top, brick);
        }
    }
}

const BOBOLICE_BRICK: [u8; 3] = [202, 91, 70];
const BOBOLICE_NICHE: [u8; 3] = [166, 74, 60];
const BOBOLICE_ROOF: [u8; 3] = [142, 70, 64];
const BOBOLICE_SPIRE: [u8; 3] = [160, 80, 72];
const BOBOLICE_NAVE: ((f32, f32), (f32, f32)) = ((-16.9, 16.0), (-10.3, 10.1));
const BOBOLICE_EAVES: f32 = 12.0;
const BOBOLICE_ROOF_RISE: f32 = 9.3;
const BOBOLICE_BAYS: usize = 6;
const BOBOLICE_BUTTRESSES: ButtressSteps = [(0.42, 0.0, 6.0), (0.26, 6.0, 10.6)];
const BOBOLICE_BUTTRESS_HALF_WIDTH: f32 = 0.5;
const BOBOLICE_GABLE: SteppedGable = SteppedGable { steps: 5, eaves: 12.0, top: 22.6 };
/// The pinnacles on the nave's corners: half side, bottom, top of the shaft, tip.
const NAVE_PINNACLE: (f32, (f32, f32, f32)) = (0.6, (11.0, 15.2, 17.6));
const BOBOLICE_APSE: Apse = Apse { corners: &[(16.0, -4.6), (19.6, -4.7), (22.5, -1.6), (22.5, 1.5), (20.2, 4.5), (16.0, 4.6)], height: 9.0, ridge_end: (18.5, 0.0, 14.0) };
/// The low side rooms: between the tower and the nave, and the porches at the other end. From, to
/// along and across, height, and their roof's rise.
const SIDE_ROOMS: [(Part, f32, f32); 4] = [
    (((-20.0, -16.9), (-5.4, -3.0)), 6.4, 2.0),
    (((-20.0, -16.9), (2.4, 4.8)), 6.4, 2.0),
    (((11.2, 14.3), (-11.8, -10.3)), 4.4, 1.2),
    (((11.2, 14.3), (10.1, 11.8)), 4.4, 1.2),
];
/// The tower, square up to the octagon, in storeys parted by string courses.
const BOBOLICE_TOWER: ((f32, f32), (f32, f32)) = ((-22.4, -15.8), (-3.6, 3.0));
const BOBOLICE_TOWER_TOP: f32 = 25.0;
const TOWER_STOREYS: [f32; 3] = [12.4, 22.2, 25.0];
const STRING_COURSE: (f32, f32) = (0.35, 0.14);
const BOBOLICE_PORTAL: Arch = Arch::new(1.1, 0.0, 2.6, 1.9);
const BOBOLICE_PORTAL_DEPTH: f32 = 0.7;
/// The steep gable over the portal: its half width, from, to, and how far it stands out.
const PORTAL_GABLE: (f32, f32, f32, f32) = (1.7, 4.7, 7.6, 0.18);
/// The rose window over the portal: its height, and its radius with the surround.
const ROSE_HEIGHT: f32 = 9.8;
const ROSE_RADII: [(f32, [u8; 3], f32); 2] = [(1.15, BOBOLICE_NICHE, 0.06), (0.85, [150, 96, 72], 0.1)];
const ROSE_FOIL_RADIUS: f32 = 0.24;
const ROSE_FOILS: usize = 6;
const ROSE_FOIL_RING: f32 = 0.52;
const BELFRY_WINDOW: Arch = Arch::new(0.8, 14.2, 18.6, 1.6);
const BELFRY_WINDOW_DEPTH: f32 = 0.4;
/// The tower's corner buttresses: half side, and their tops, each step this much slimmer.
const CORNER_BUTTRESS_HALF_SIDE: f32 = 0.75;
const CORNER_BUTTRESS_TOPS: [f32; 3] = [7.0, 14.0, 21.0];
const CORNER_BUTTRESS_SLIMMING: f32 = 0.13;
const TOWER_PINNACLE: (f32, (f32, f32, f32)) = (0.5, (21.0, 26.6, 29.4));
const BOBOLICE_CLOCK: (f32, f32) = (23.6, 0.75);
/// The octagon with its louvred openings, and the spire, 43 m up.
const OCTAGON_RADIUS: f32 = 2.95;
const OCTAGON_TOP: f32 = 31.8;
const LOUVRES: Arch = Arch::new(0.62, 26.2, 29.6, 1.1);
const LOUVRE_COLOR: [u8; 3] = [72, 46, 42];
const SPIRE_FOOT_RADIUS: f32 = 3.35;
const BOBOLICE_SPIRE_TOP: f32 = 43.0;
const CROSS_HEIGHT: f32 = 2.4;

/// The church in Bobolice: a hall with stepped gables and buttressed bays, and in front of it a
/// tower that turns from a square into an octagon under a steep spire.
pub(super) fn bobolice(mesh: &mut MeshBuilder, glow: &mut MeshBuilder, frame: &Frame) {
    let nave = frame.part(BOBOLICE_NAVE.0, BOBOLICE_NAVE.1);
    for side in Face::sides(&nave) {
        bays(mesh, &side, BOBOLICE_EAVES, BOBOLICE_BAYS, &BOBOLICE_BUTTRESSES, BOBOLICE_BUTTRESS_HALF_WIDTH, BOBOLICE_BRICK);
    }
    gable(mesh, &nave, -nave.half_length, nave.half_length, nave.half_width, BOBOLICE_EAVES, BOBOLICE_ROOF_RISE, BOBOLICE_ROOF, BOBOLICE_BRICK, (false, false));
    for end in [Face::front(&nave), Face::back(&nave)] {
        // a window on each side of the tower (or the apse)
        end.lancets(mesh, (-end.half_width, end.half_width), (0.0, BOBOLICE_EAVES), 3, BOBOLICE_BRICK);
        BOBOLICE_GABLE.build(mesh, &end, BOBOLICE_BRICK, BOBOLICE_NICHE, COPING);
        let (half_side, heights) = NAVE_PINNACLE;
        for side in [-end.half_width, end.half_width] {
            pinnacle(mesh, end.middle + end.right * side, &nave, half_side, heights, BOBOLICE_BRICK, COPING);
        }
    }
    BOBOLICE_APSE.build(mesh, frame, BOBOLICE_BRICK, BOBOLICE_ROOF);
    for ((along, across), height, rise) in SIDE_ROOMS {
        let room = frame.part(along, across);
        brick_box(mesh, &room, 0.0, height, BOBOLICE_BRICK);
        hipped_roof(mesh, &room, height, rise, room.half_length * 0.5, BOBOLICE_ROOF);
    }
    bobolice_tower(mesh, glow, &frame.part(BOBOLICE_TOWER.0, BOBOLICE_TOWER.1));
}

fn bobolice_tower(mesh: &mut MeshBuilder, glow: &mut MeshBuilder, tower: &Frame) {
    let front = Face::front(tower);
    let [lower, belfry, top] = TOWER_STOREYS;
    for face in Face::all(tower) {
        let span = (-face.half_width, face.half_width);
        if face.out.dot(front.out) > 0.5 {
            face.arched_bay(mesh, span, (0.0, lower), 0.0, &BOBOLICE_PORTAL, BOBOLICE_PORTAL_DEPTH, BOBOLICE_BRICK, Some(DOOR));
        } else {
            face.wall(mesh, span, (0.0, lower), 0.0, BOBOLICE_BRICK);
        }
        face.arched_bay(mesh, span, (lower, belfry), 0.0, &BELFRY_WINDOW, BELFRY_WINDOW_DEPTH, BOBOLICE_BRICK, Some(GLASS));
        face.wall(mesh, span, (belfry, top), 0.0, BOBOLICE_BRICK);
        let (clock_height, clock_radius) = BOBOLICE_CLOCK;
        clock(mesh, glow, face.point(0.0, 0.0, clock_height), face.normal(), clock_radius);
    }
    let (half_width, foot, peak, out) = PORTAL_GABLE;
    mesh.triangle(front.point(-half_width, out, foot), front.point(half_width, out, foot), front.point(0.0, out, peak), shade(BOBOLICE_BRICK, front.normal()));
    for side in [-half_width, half_width] {
        mesh.beam(front.point(side, out, foot), front.point(0.0, out, peak), STRING_COURSE.1, COPING);
    }
    rose_window(mesh, &front);
    let (course_height, course_out) = STRING_COURSE;
    for storey in TOWER_STOREYS {
        band(mesh, tower, storey - course_height, storey, course_out, BOBOLICE_BRICK);
    }
    for (along, across) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
        let corner = tower.point(along * tower.half_length, across * tower.half_width);
        let mut bottom = 0.0;
        for (step, step_top) in CORNER_BUTTRESS_TOPS.into_iter().enumerate() {
            let half_side = CORNER_BUTTRESS_HALF_SIDE - step as f32 * CORNER_BUTTRESS_SLIMMING;
            oriented_box(mesh, corner, tower.axis, half_side, half_side, bottom, step_top, BOBOLICE_BRICK, None);
            bottom = step_top;
        }
        let (half_side, heights) = TOWER_PINNACLE;
        pinnacle(mesh, corner, tower, half_side, heights, BOBOLICE_BRICK, COPING);
    }

    // the octagon, its flats facing the square's sides, and the spire
    let turn = tower.rotation() + FRAC_PI_8;
    mesh.frustum(tower.centre, OCTAGON_RADIUS, OCTAGON_RADIUS, BOBOLICE_TOWER_TOP, OCTAGON_TOP, SPIRE_SIDES, turn, BOBOLICE_BRICK, Some(Facade::Brick.blind_uv_offset()));
    for side in 0..SPIRE_SIDES {
        let out = from_angle(tower.rotation() + side as f32 / SPIRE_SIDES as f32 * TAU);
        Face::looking(tower.centre, out, OCTAGON_RADIUS * OCTAGON_INRADIUS, LOUVRES.half_width).arched_plate(mesh, 0.0, &LOUVRES, PANE_OUT, LOUVRE_COLOR);
    }
    mesh.frustum(tower.centre, SPIRE_FOOT_RADIUS, 0.0, OCTAGON_TOP, BOBOLICE_SPIRE_TOP, SPIRE_SIDES, turn, BOBOLICE_SPIRE, None);
    cross(mesh, to_3d(tower.centre, BOBOLICE_SPIRE_TOP - 0.3), CROSS_HEIGHT, to_3d(tower.across, 0.0), COPING);
    front.floodlight(glow, BOBOLICE_TOWER_TOP, FLOODLIGHT);
}

/// The rose window over the portal: a dark disc with a ring of foils.
fn rose_window(mesh: &mut MeshBuilder, front: &Face) {
    let disc = |mesh: &mut MeshBuilder, right: f32, up: f32, radius: f32, out: f32, color: [u8; 3]| {
        let corner = |index: usize| {
            let spoke = from_angle(index as f32 / (2 * SPIRE_SIDES) as f32 * TAU) * radius;
            front.point(right + spoke.x, out, up + spoke.y)
        };
        for index in 0..2 * SPIRE_SIDES {
            mesh.triangle(front.point(right, out, up), corner(index), corner(index + 1), shade(color, front.normal()));
        }
    };
    let mut foil_out = 0.0;
    for (radius, color, out) in ROSE_RADII {
        disc(mesh, 0.0, ROSE_HEIGHT, radius, out, color);
        foil_out = out + PANE_OUT;
    }
    disc(mesh, 0.0, ROSE_HEIGHT, ROSE_FOIL_RADIUS, foil_out, GLASS);
    for foil in 0..ROSE_FOILS {
        let spoke = from_angle(foil as f32 / ROSE_FOILS as f32 * TAU) * ROSE_FOIL_RING;
        disc(mesh, spoke.x, ROSE_HEIGHT + spoke.y, ROSE_FOIL_RADIUS, foil_out, GLASS);
    }
}

const POLANOW_BRICK: [u8; 3] = [200, 98, 74];
/// The tower's old masonry: brick mixed with field stones.
const POLANOW_OLD_BRICK: [u8; 3] = [183, 112, 91];
const POLANOW_NICHE: [u8; 3] = [145, 77, 65];
const POLANOW_ROOF: [u8; 3] = [154, 62, 50];
const POLANOW_SPIRE: [u8; 3] = [86, 80, 82];
const POLANOW_EAVES: f32 = 9.0;
/// The nave from the tower to the transept, and the transept, each with its roof's rise.
const POLANOW_NAVE: ((f32, f32), (f32, f32), f32) = ((-10.4, -3.5), (-5.4, 5.5), 6.2);
const POLANOW_NAVE_BAYS: usize = 2;
const POLANOW_NAVE_BUTTRESSES: ButtressSteps = [(0.35, 0.0, 4.5), (0.22, 4.5, 7.8)];
const POLANOW_BUTTRESS_HALF_WIDTH: f32 = 0.4;
const POLANOW_TRANSEPT: ((f32, f32), (f32, f32), f32) = ((-3.5, 9.9), (-13.0, 12.9), 7.6);
const POLANOW_GABLE: SteppedGable = SteppedGable { steps: 4, eaves: 9.0, top: 18.0 };
const TRANSEPT_PINNACLE: (f32, (f32, f32, f32)) = (0.65, (8.0, 12.0, 14.0));
/// The portals in the transept's gable walls.
const TRANSEPT_PORTAL: Arch = Arch::new(1.1, 0.0, 2.6, 1.7);
const TRANSEPT_PORTAL_DEPTH: f32 = 0.5;
const POLANOW_APSE: Apse = Apse { corners: &[(9.9, -5.7), (13.8, -3.7), (14.3, 2.6), (10.8, 5.4), (9.9, 5.6)], height: 9.0, ridge_end: (10.4, 0.0, 16.6) };
const SACRISTY: ((f32, f32), (f32, f32), f32, f32) = ((14.0, 17.7), (-3.2, 2.1), 3.8, 1.3);
/// The tower in storeys: the old lower ones, the one with blind niches, and the belfry.
const POLANOW_TOWER: ((f32, f32), (f32, f32)) = ((-17.8, -10.4), (-3.7, 4.1));
const POLANOW_TOWER_STOREYS: [f32; 4] = [7.2, 9.6, 14.8, 20.0];
const POLANOW_COURSE: (f32, f32) = (0.3, 0.12);
const POLANOW_PORTAL: Arch = Arch::new(1.0, 0.0, 2.5, 1.8);
const POLANOW_PORTAL_DEPTH: f32 = 0.6;
const POLANOW_TOWER_NICHES: usize = 6;
const POLANOW_TOWER_NICHE: Arch = Arch::new(0.28, 10.3, 13.2, 0.45);
const POLANOW_TOWER_NICHE_DEPTH: f32 = 0.25;
const POLANOW_BELFRY: Arch = Arch::new(0.95, 15.6, 18.0, 1.5);
const POLANOW_BELFRY_DEPTH: f32 = 0.4;
/// The four gables with the clock faces (their height and radius), and the spire behind them.
const TOWER_GABLE_RISE: f32 = 4.0;
const POLANOW_CLOCK: (f32, f32) = (21.3, 0.85);
const POLANOW_SPIRE_FOOT: (f32, f32) = (20.0, 3.9);
const POLANOW_SPIRE_TOP: f32 = 33.0;
const SPIRE_BALL_RADIUS: f32 = 0.3;

/// The church in Polanów: a tower with clock gables round its spire, a short nave, and a transept
/// with stepped gables as wide as the church is long.
pub(super) fn polanow(mesh: &mut MeshBuilder, glow: &mut MeshBuilder, frame: &Frame) {
    let (along, across, rise) = POLANOW_NAVE;
    let nave = frame.part(along, across);
    for side in Face::sides(&nave) {
        bays(mesh, &side, POLANOW_EAVES, POLANOW_NAVE_BAYS, &POLANOW_NAVE_BUTTRESSES, POLANOW_BUTTRESS_HALF_WIDTH, POLANOW_BRICK);
    }
    // (the nave's roof runs on into the transept's, up to where the ridge of that stands)
    let into_transept = POLANOW_TRANSEPT.0 .1 - POLANOW_TRANSEPT.0 .0;
    gable(mesh, &nave, -nave.half_length, nave.half_length + into_transept * 0.5, nave.half_width, POLANOW_EAVES, rise, POLANOW_ROOF, POLANOW_BRICK, (true, false));
    let nave_front = Face::front(&nave);
    nave_front.wall(mesh, (-nave_front.half_width, nave_front.half_width), (0.0, POLANOW_EAVES), 0.0, POLANOW_BRICK);

    let (along, across, rise) = POLANOW_TRANSEPT;
    let transept = frame.part(along, across).crosswise();
    for side in Face::sides(&transept) {
        // the long sides, two bays in each arm beside the nave and the apse
        side.lancets(mesh, (-side.half_width, side.half_width), (0.0, POLANOW_EAVES), 6, POLANOW_BRICK);
    }
    gable(mesh, &transept, -transept.half_length, transept.half_length, transept.half_width, POLANOW_EAVES, rise, POLANOW_ROOF, POLANOW_BRICK, (false, false));
    for end in [Face::front(&transept), Face::back(&transept)] {
        let third = end.half_width / 3.0;
        for span in [(-end.half_width, -third), (third, end.half_width)] {
            end.lancets(mesh, span, (0.0, POLANOW_EAVES), 1, POLANOW_BRICK);
        }
        end.arched_bay(mesh, (-third, third), (0.0, POLANOW_EAVES), 0.0, &TRANSEPT_PORTAL, TRANSEPT_PORTAL_DEPTH, POLANOW_BRICK, Some(DOOR));
        POLANOW_GABLE.build(mesh, &end, POLANOW_BRICK, POLANOW_NICHE, COPING);
        let (half_side, heights) = TRANSEPT_PINNACLE;
        for side in [-end.half_width, end.half_width] {
            pinnacle(mesh, end.middle + end.right * side, &transept, half_side, heights, POLANOW_BRICK, COPING);
        }
    }
    POLANOW_APSE.build(mesh, frame, POLANOW_BRICK, POLANOW_ROOF);
    let (along, across, height, rise) = SACRISTY;
    let sacristy = frame.part(along, across);
    brick_box(mesh, &sacristy, 0.0, height, POLANOW_BRICK);
    hipped_roof(mesh, &sacristy, height, rise, 0.0, POLANOW_ROOF);
    polanow_tower(mesh, glow, &frame.part(POLANOW_TOWER.0, POLANOW_TOWER.1));
}

fn polanow_tower(mesh: &mut MeshBuilder, glow: &mut MeshBuilder, tower: &Frame) {
    let front = Face::front(tower);
    let [old, middle, niches, top] = POLANOW_TOWER_STOREYS;
    let peak = top + TOWER_GABLE_RISE;
    let hub = to_3d(tower.centre, peak);
    for face in Face::all(tower) {
        let span = (-face.half_width, face.half_width);
        if face.out.dot(front.out) > 0.5 {
            face.arched_bay(mesh, span, (0.0, old), 0.0, &POLANOW_PORTAL, POLANOW_PORTAL_DEPTH, POLANOW_OLD_BRICK, Some(DOOR));
        } else {
            face.wall(mesh, span, (0.0, old), 0.0, POLANOW_OLD_BRICK);
        }
        face.wall(mesh, span, (old, middle), 0.0, POLANOW_OLD_BRICK);
        face.arcade(mesh, span, (middle, niches), POLANOW_TOWER_NICHES, &POLANOW_TOWER_NICHE, POLANOW_TOWER_NICHE_DEPTH, POLANOW_OLD_BRICK, POLANOW_NICHE);
        face.arched_bay(mesh, span, (niches, top), 0.0, &POLANOW_BELFRY, POLANOW_BELFRY_DEPTH, POLANOW_BRICK, Some(LOUVRE_COLOR));
        // the gable, and the two slopes of its roof back to the spire
        let (left, right, apex) = (face.point(span.0, 0.0, top), face.point(span.1, 0.0, top), face.point(0.0, 0.0, peak));
        mesh.triangle(left, right, apex, shade(POLANOW_BRICK, face.normal()));
        for corner in [left, right] {
            mesh.triangle(corner, apex, hub, shade(POLANOW_SPIRE, upward_normal(corner, apex, hub)));
            mesh.beam(corner, apex, POLANOW_COURSE.1, COPING);
        }
        let (clock_height, clock_radius) = POLANOW_CLOCK;
        clock(mesh, glow, face.point(0.0, 0.0, clock_height), face.normal(), clock_radius);
    }
    let (course_height, course_out) = POLANOW_COURSE;
    for storey in POLANOW_TOWER_STOREYS {
        band(mesh, tower, storey - course_height, storey, course_out, POLANOW_OLD_BRICK);
    }
    let (spire_foot, spire_radius) = POLANOW_SPIRE_FOOT;
    mesh.frustum(tower.centre, spire_radius, 0.0, spire_foot, POLANOW_SPIRE_TOP, SPIRE_SIDES, tower.rotation() + FRAC_PI_8, POLANOW_SPIRE, None);
    let ball = to_3d(tower.centre, POLANOW_SPIRE_TOP);
    mesh.cuboid(ball - Vec3::splat(SPIRE_BALL_RADIUS), ball + Vec3::splat(SPIRE_BALL_RADIUS), GOLD, true);
    cross(mesh, ball, CROSS_HEIGHT, to_3d(tower.across, 0.0), GOLD);
    front.floodlight(glow, top, FLOODLIGHT);
}
