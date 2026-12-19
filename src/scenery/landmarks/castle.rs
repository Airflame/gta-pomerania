//! The Castle of the Pomeranian Dukes in Darłowo (from 1352, raised in the 15th and 16th
//! centuries): wings round a courtyard that is entered through the north gate house and the main
//! tower opposite it.
//!
//! The frame's axis runs from the gate house to the tower; the parts are placed on it as the
//! outline on the map has them (along from the middle, across to the south-west).

use super::masonry::{band, bay, brick_box, hipped_roof, walls_with_passages, Arch, Face, Part};
use super::parts::gable;
use crate::render::{to_3d, Facade, MeshBuilder};
use crate::scenery::shapes::{from_angle, oriented_box, Frame};
use macroquad::math::Vec2;
use std::f32::consts::{FRAC_PI_8, TAU};

const BRICK: [u8; 3] = [200, 103, 77];
const PLASTER: [u8; 3] = [230, 226, 216];
const OLD_PLASTER: [u8; 3] = [186, 178, 166];
const TILES: [u8; 3] = [196, 92, 58];
const COPPER: [u8; 3] = [112, 164, 142];
const GLASS: [u8; 3] = [48, 50, 64];
const FLOODLIGHT: [u8; 3] = [62, 42, 24];
/// Small windows and patches of plaster stand this far proud of the walls.
const PANE_OUT: f32 = 0.06;

/// The north-east wing with the knights' hall: its walls' height, its roof's rise.
const HALL_WING: Part = ((-15.5, 18.2), (-21.0, -11.7));
const HALL_EAVES: f32 = 14.5;
const HALL_ROOF_RISE: f32 = 7.5;
/// The hall's four great windows on the courtyard, between these points along the axis, in a ground
/// storey of this height; the rows of windows over it.
const HALL_WINDOWS_ALONG: (f32, f32) = (-10.0, 8.0);
const HALL_WINDOWS: usize = 4;
const HALL_WINDOW: Arch = Arch::new(1.25, 1.5, 3.4, 1.8);
const HALL_WINDOW_DEPTH: f32 = 0.45;
const HALL_STOREY: f32 = 5.8;
/// The south-east wing beside the tower, under a low copper roof.
const SOUTH_WING: Part = ((9.6, 18.8), (-3.1, 20.9));
const SOUTH_EAVES: f32 = 15.4;
const SOUTH_ROOF_RISE: f32 = 3.8;
/// The low range where the west wing stood, and the curtain wall between it and the gate house.
const WEST_RANGE: Part = ((-16.2, 9.6), (8.1, 20.9));
const WEST_EAVES: f32 = 5.9;
const WEST_ROOF_RISE: f32 = 3.0;
const CURTAIN: Part = ((-16.2, -13.5), (-1.4, 8.1));
const CURTAIN_HEIGHT: f32 = 7.0;

/// The plastered gate house on the north-west side: its walls, its steep roof across the way in,
/// and its small windows (how many in a row, their rows' feet).
const GATE_HOUSE: Part = ((-22.2, -13.5), (-12.7, -1.4));
const GATE_HOUSE_EAVES: f32 = 10.0;
const GATE_HOUSE_ROOF_RISE: f32 = 6.5;
const GATE_HOUSE_STOREY: f32 = 4.4;
const GATE_HOUSE_WINDOWS: usize = 3;
const GATE_HOUSE_WINDOW_ROWS: [f32; 2] = [5.0, 7.7];
const GATE_HOUSE_WINDOW: (f32, f32) = (0.4, 1.2);
/// The stair tower in the corner between the gate house and the hall wing.
const CORNER_STAIRS: Part = ((-13.5, -10.4), (-11.7, -8.6));
const CORNER_STAIRS_HEIGHT: f32 = 18.0;
const CORNER_STAIRS_ROOF_RISE: f32 = 1.4;

/// The main tower: 24 m to the eaves, a copper pyramid and a finial over it.
const TOWER: Part = ((14.0, 22.2), (-11.4, -3.1));
const TOWER_EAVES: f32 = 24.0;
const TOWER_STOREY: f32 = 6.5;
const TOWER_ROOF_RISE: f32 = 5.6;
const FINIAL_HEIGHT: f32 = 4.2;
const FINIAL_HALF_WIDTH: f32 = 0.09;
/// Its row of small blind niches, once under the battlements: how many, from, to in height.
const TOWER_NICHES: usize = 9;
const TOWER_NICHE: Arch = Arch::new(0.26, 17.0, 17.6, 0.35);
const TOWER_NICHE_DEPTH: f32 = 0.2;
const TOWER_NICHE_BAND: (f32, f32) = (16.4, 18.6);
/// The top storey's windows on each side of a patch of plaster.
const TOWER_WINDOW: Arch = Arch::new(0.42, 21.3, 22.3, 0.35);
const TOWER_WINDOW_OFFSET: f32 = 2.5;
const PLASTER_PATCH: (f32, (f32, f32)) = (1.4, (20.6, 23.6));
const CORNICE_HEIGHT: f32 = 0.35;
const CORNICE_OUT: f32 = 0.15;

/// The white stair turret beside the tower: its place, radius, height, and the copper helm's.
const TURRET: (f32, f32) = (7.9, -0.9);
const TURRET_RADIUS: f32 = 1.75;
const TURRET_HEIGHT: f32 = 17.6;
const TURRET_HELM_RADIUS: f32 = 2.05;
const TURRET_HELM_TOP: f32 = 21.0;
/// Its windows climb round it with the stairs: the first one's foot, the step to the next.
const TURRET_WINDOWS: usize = 12;
const TURRET_WINDOW: Arch = Arch::new(0.3, 2.0, 2.9, 0.25);
const TURRET_WINDOW_CLIMB: f32 = 1.1;
const OCTAGON_INRADIUS: f32 = 0.924;

/// The ways in, through the gate house and the tower: from, to along the axis and their middle
/// across it, and the arch over them.
const PASSAGES: [((f32, f32), f32); 2] = [((-23.0, -13.0), -6.5), ((9.0, 23.0), -8.0)];
const PASSAGE: Arch = Arch::new(1.6, 0.0, 2.1, 1.8);

pub(super) fn castle(mesh: &mut MeshBuilder, glow: &mut MeshBuilder, walls: &mut Vec<(Vec2, Vec2)>, frame: &Frame, outer: &[Vec2], holes: &[Vec<Vec2>]) {
    let passages = PASSAGES.map(|(along, across)| frame.part(along, (across - PASSAGE.half_width, across + PASSAGE.half_width)));
    let rings: Vec<&[Vec2]> = std::iter::once(outer).chain(holes.iter().map(|hole| hole.as_slice())).collect();
    walls_with_passages(walls, &rings, &passages);

    let part = |(along, across): Part| frame.part(along, across);
    hall_wing(mesh, frame, &part(HALL_WING));
    let south_wing = part(SOUTH_WING).crosswise();
    oriented_box(mesh, south_wing.centre, south_wing.axis, south_wing.half_length, south_wing.half_width, 0.0, SOUTH_EAVES, BRICK, Some(Facade::Brick));
    hipped_roof(mesh, &south_wing, SOUTH_EAVES, SOUTH_ROOF_RISE, south_wing.half_length - south_wing.half_width * 0.5, COPPER);
    let west_range = part(WEST_RANGE);
    oriented_box(mesh, west_range.centre, west_range.axis, west_range.half_length, west_range.half_width, 0.0, WEST_EAVES, BRICK, Some(Facade::Brick));
    hipped_roof(mesh, &west_range, WEST_EAVES, WEST_ROOF_RISE, west_range.half_length - west_range.half_width * 0.5, TILES);
    brick_box(mesh, &part(CURTAIN), 0.0, CURTAIN_HEIGHT, BRICK);

    gate_house(mesh, frame, &part(GATE_HOUSE));
    let stairs = part(CORNER_STAIRS);
    oriented_box(mesh, stairs.centre, stairs.axis, stairs.half_length, stairs.half_width, 0.0, CORNER_STAIRS_HEIGHT, PLASTER, None);
    hipped_roof(mesh, &stairs, CORNER_STAIRS_HEIGHT, CORNER_STAIRS_ROOF_RISE, 0.0, COPPER);
    tower(mesh, glow, frame, &part(TOWER));
    turret(mesh, frame);
}

/// The way across a face (see `Face`) to the middle of the passage at `across` in the castle's
/// frame.
fn passage_on(face: &Face, frame: &Frame, across: f32) -> f32 {
    (frame.point(0.0, across) - face.middle).dot(face.right)
}

/// The wing with the great windows of the knights' hall on the courtyard.
fn hall_wing(mesh: &mut MeshBuilder, frame: &Frame, wing: &Frame) {
    let [outside, courtyard] = Face::sides(wing);
    oriented_box(mesh, wing.centre, wing.axis, wing.half_length, wing.half_width, HALL_STOREY, HALL_EAVES, BRICK, Some(Facade::Brick));
    for face in [outside, Face::front(wing), Face::back(wing)] {
        face.wall(mesh, (-face.half_width, face.half_width), (0.0, HALL_STOREY), 0.0, BRICK);
    }
    let on_face = |along: f32| (frame.point(along, 0.0) - courtyard.middle).dot(courtyard.right);
    let (first, second) = (on_face(HALL_WINDOWS_ALONG.0), on_face(HALL_WINDOWS_ALONG.1));
    let (left, right) = (first.min(second), first.max(second));
    courtyard.arcade(mesh, (left, right), (0.0, HALL_STOREY), HALL_WINDOWS, &HALL_WINDOW, HALL_WINDOW_DEPTH, BRICK, GLASS);
    for rest in [(-courtyard.half_width, left), (right, courtyard.half_width)] {
        courtyard.wall(mesh, rest, (0.0, HALL_STOREY), 0.0, BRICK);
    }
    gable(mesh, wing, -wing.half_length, wing.half_length, wing.half_width, HALL_EAVES, HALL_ROOF_RISE, TILES, OLD_PLASTER, (true, true));
}

/// The gate house: an arched way through its ground storey, small windows over it.
fn gate_house(mesh: &mut MeshBuilder, frame: &Frame, house: &Frame) {
    let across = PASSAGES[0].1;
    for (face, depth) in [(Face::front(house).plaster(), 2.0 * house.half_length), (Face::back(house).plaster(), 0.0)] {
        let span = (-face.half_width, face.half_width);
        face.arched_bay(mesh, span, (0.0, GATE_HOUSE_STOREY), passage_on(&face, frame, across), &PASSAGE, depth, PLASTER, None);
    }
    for face in Face::sides(house).map(Face::plaster) {
        face.wall(mesh, (-face.half_width, face.half_width), (0.0, GATE_HOUSE_STOREY), 0.0, PLASTER);
    }
    oriented_box(mesh, house.centre, house.axis, house.half_length, house.half_width, GATE_HOUSE_STOREY, GATE_HOUSE_EAVES, PLASTER, None);
    let (half_width, height) = GATE_HOUSE_WINDOW;
    for face in Face::all(house) {
        for window in 0..GATE_HOUSE_WINDOWS {
            let (left, right) = bay(-face.half_width, face.half_width, GATE_HOUSE_WINDOWS, window);
            let middle = (left + right) * 0.5;
            for foot in GATE_HOUSE_WINDOW_ROWS {
                face.plate(mesh, (middle - half_width, middle + half_width), (foot, foot + height), PANE_OUT, GLASS);
            }
        }
    }
    let roof = house.crosswise();
    gable(mesh, &roof, -roof.half_length, roof.half_length, roof.half_width, GATE_HOUSE_EAVES, GATE_HOUSE_ROOF_RISE, TILES, PLASTER, (true, true));
}

/// The main tower over the south-east way in.
fn tower(mesh: &mut MeshBuilder, glow: &mut MeshBuilder, frame: &Frame, tower: &Frame) {
    let across = PASSAGES[1].1;
    let (outside, inside) = (Face::back(tower), Face::front(tower));
    for (face, depth) in [(outside, 2.0 * tower.half_length), (inside, 0.0)] {
        face.arched_bay(mesh, (-face.half_width, face.half_width), (0.0, TOWER_STOREY), passage_on(&face, frame, across), &PASSAGE, depth, BRICK, None);
    }
    for face in Face::sides(tower) {
        face.wall(mesh, (-face.half_width, face.half_width), (0.0, TOWER_STOREY), 0.0, BRICK);
    }
    for face in Face::all(tower) {
        let span = (-face.half_width, face.half_width);
        face.wall(mesh, span, (TOWER_STOREY, TOWER_NICHE_BAND.0), 0.0, BRICK);
        face.arcade(mesh, span, TOWER_NICHE_BAND, TOWER_NICHES, &TOWER_NICHE, TOWER_NICHE_DEPTH, BRICK, OLD_PLASTER);
        face.wall(mesh, span, (TOWER_NICHE_BAND.1, TOWER_EAVES), 0.0, BRICK);
        for offset in [-TOWER_WINDOW_OFFSET, TOWER_WINDOW_OFFSET] {
            face.arched_plate(mesh, offset, &TOWER_WINDOW, PANE_OUT, GLASS);
        }
        let (half_width, heights) = PLASTER_PATCH;
        face.plate(mesh, (-half_width, half_width), heights, PANE_OUT, OLD_PLASTER);
    }
    band(mesh, tower, TOWER_EAVES - CORNICE_HEIGHT, TOWER_EAVES, CORNICE_OUT, BRICK);
    hipped_roof(mesh, tower, TOWER_EAVES, TOWER_ROOF_RISE, 0.0, COPPER);
    let tip = to_3d(tower.centre, TOWER_EAVES + TOWER_ROOF_RISE);
    mesh.beam(tip, tip + to_3d(Vec2::ZERO, FINIAL_HEIGHT), FINIAL_HALF_WIDTH, COPPER);
    for face in [outside, inside] {
        face.floodlight(glow, TOWER_EAVES, FLOODLIGHT);
    }
}

/// The white octagonal stair turret in the courtyard.
fn turret(mesh: &mut MeshBuilder, frame: &Frame) {
    let centre = frame.point(TURRET.0, TURRET.1);
    let turn = frame.rotation() + FRAC_PI_8;
    mesh.frustum(centre, TURRET_RADIUS, TURRET_RADIUS, 0.0, TURRET_HEIGHT, 8, turn, PLASTER, None);
    mesh.frustum(centre, TURRET_HELM_RADIUS, 0.0, TURRET_HEIGHT, TURRET_HELM_TOP, 8, turn, COPPER, None);
    for window in 0..TURRET_WINDOWS {
        let out = from_angle(frame.rotation() + window as f32 / 8.0 * TAU);
        let face = Face::looking(centre, out, TURRET_RADIUS * OCTAGON_INRADIUS, TURRET_WINDOW.half_width);
        face.arched_plate(mesh, 0.0, &TURRET_WINDOW.lifted(window as f32 * TURRET_WINDOW_CLIMB), PANE_OUT, GLASS);
    }
}
