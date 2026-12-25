//! The narrow-gauge tourist train: a red diesel with a cab at its back, and open green carriages
//! with benches along their sides.

use super::super::consist::{CarKind, CarSpec};
use super::super::layout::{Layout, BENCH_DEPTH, DOOR_HALF_WIDTH, LOCOMOTIVE_CAB_LENGTH, NARROW_FLOOR};
use super::block;
use super::gear::{running_gear, NARROW_WHEEL_SPREAD, RUNNING_GEAR};
use crate::render::MeshBuilder;
use macroquad::math::Vec3;

type Color = [u8; 3];

const LOCOMOTIVE_RED: Color = [178, 40, 36];
const LOCOMOTIVE_ROOF: Color = [60, 60, 66];
const BUFFER_BEAM: Color = [230, 190, 40];
const CARRIAGE_GREEN: Color = [46, 104, 70];
const CARRIAGE_ROOF: Color = [90, 70, 60];
const CEILING: Color = [214, 196, 160];
const CREAM: Color = [230, 210, 150];
const WOOD: Color = [150, 104, 68];
const FLOOR_BOARDS: Color = [104, 80, 60];
const LAMP: Color = [255, 226, 160];
const DESK: Color = [52, 54, 62];

const FLOOR_THICKNESS: f32 = 0.12;
/// The bonnet: its top above the rails and half its width, m.
const BONNET_HEIGHT: f32 = 2.05;
const BONNET_HALF_WIDTH: f32 = 0.85;
/// The openings of the locomotive's windows, above the rails, m.
const CAB_WINDOW: (f32, f32) = (1.95, 2.85);

pub fn build(mesh: &mut MeshBuilder, kind: CarKind, spec: CarSpec) {
    running_gear(mesh, spec, NARROW_WHEEL_SPREAD);
    if kind == CarKind::NarrowLocomotive {
        locomotive(mesh, spec);
    } else {
        carriage(mesh, spec);
    }
}

/// The locomotive's lamps: two on the buffer beam and one on the bonnet.
pub fn lamp_positions(spec: CarSpec) -> [Vec3; 3] {
    let front = spec.length * 0.5 + 0.08;
    [Vec3::new(front, 1.3, -0.8), Vec3::new(front, 1.3, 0.8), Vec3::new(front, BONNET_HEIGHT - 0.25, 0.0)]
}

/// A box spanning x, y and z ranges.
fn bar(mesh: &mut MeshBuilder, along: (f32, f32), height: (f32, f32), across: (f32, f32), color: Color) {
    block(mesh, Vec3::new(along.0.min(along.1), height.0, across.0.min(across.1)), Vec3::new(along.0.max(along.1), height.1, across.0.max(across.1)), color);
}

/// The diesel: a cab at the back, open to look through, and a lower bonnet in front of it.
fn locomotive(mesh: &mut MeshBuilder, spec: CarSpec) {
    const WALL: f32 = 0.08;
    const POST: f32 = 0.16;
    let (half_length, half_width) = (spec.length * 0.5, spec.width * 0.5);
    let (back, front) = (-half_length, -half_length + LOCOMOTIVE_CAB_LENGTH);
    let eaves = spec.height - 0.18;
    bar(mesh, (back, front), (NARROW_FLOOR - FLOOR_THICKNESS, NARROW_FLOOR), (-half_width, half_width), FLOOR_BOARDS);
    // the cab's walls below and above its windows, with posts at the corners and half way
    for (height, color) in [((NARROW_FLOOR - FLOOR_THICKNESS, CAB_WINDOW.0), LOCOMOTIVE_RED), ((CAB_WINDOW.1, eaves), LOCOMOTIVE_RED)] {
        for side in [-1.0, 1.0] {
            bar(mesh, (back, front), height, (side * half_width, side * (half_width - WALL)), color);
        }
        for end in [back, front - WALL] {
            bar(mesh, (end, end + WALL), height, (-half_width, half_width), color);
        }
    }
    for side in [-1.0, 1.0] {
        for along in [back, (back + front - POST) * 0.5, front - POST] {
            bar(mesh, (along, along + POST), CAB_WINDOW, (side * half_width, side * (half_width - WALL)), LOCOMOTIVE_RED);
        }
    }
    bar(mesh, (back - 0.1, front + 0.1), (eaves, spec.height), (-half_width - 0.1, half_width + 0.1), LOCOMOTIVE_ROOF);
    // the driver's desk and stool
    if let Some(cab) = Layout::of(CarKind::NarrowLocomotive).cab {
        bar(mesh, (front - 0.5, front - WALL), (NARROW_FLOOR, NARROW_FLOOR + 0.85), (0.1, half_width - WALL), DESK);
        bar(mesh, (cab.seat.x - 0.2, cab.seat.x + 0.2), (NARROW_FLOOR + 0.42, NARROW_FLOOR + 0.5), (cab.seat.y - 0.2, cab.seat.y + 0.2), WOOD);
        bar(mesh, (cab.seat.x - 0.04, cab.seat.x + 0.04), (NARROW_FLOOR, NARROW_FLOOR + 0.42), (cab.seat.y - 0.04, cab.seat.y + 0.04), DESK);
    }
    // the bonnet, with a cream band and a yellow buffer beam
    bar(mesh, (front, half_length), (NARROW_FLOOR - FLOOR_THICKNESS, BONNET_HEIGHT), (-BONNET_HALF_WIDTH, BONNET_HALF_WIDTH), LOCOMOTIVE_RED);
    bar(mesh, (front, half_length + 0.01), (BONNET_HEIGHT - 0.5, BONNET_HEIGHT - 0.36), (-BONNET_HALF_WIDTH - 0.01, BONNET_HALF_WIDTH + 0.01), CREAM);
    bar(mesh, (front, half_length), (NARROW_FLOOR - FLOOR_THICKNESS, NARROW_FLOOR), (-half_width, half_width), RUNNING_GEAR);
    bar(mesh, (half_length - 0.15, half_length + 0.05), (NARROW_FLOOR - 0.2, NARROW_FLOOR + 0.45), (-half_width, half_width), BUFFER_BEAM);
    // the exhaust
    bar(mesh, (half_length - 2.0, half_length - 1.75), (BONNET_HEIGHT, BONNET_HEIGHT + 0.6), (-0.12, 0.12), RUNNING_GEAR);
}

/// A summer carriage: low side walls between the doorways, posts, benches along the sides, lamps
/// under the roof.
fn carriage(mesh: &mut MeshBuilder, spec: CarSpec) {
    const WALL_TOP: f32 = 1.9;
    const WALL: f32 = 0.06;
    const POST: f32 = 0.1;
    const POST_SPACING: f32 = 1.7;
    const BENCH: (f32, f32) = (0.38, 0.45);
    let layout = Layout::of(CarKind::NarrowCarriage);
    let (half_length, half_width) = (spec.length * 0.5, spec.width * 0.5);
    let eaves = spec.height - 0.22;
    bar(mesh, (-half_length, half_length), (NARROW_FLOOR - FLOOR_THICKNESS, NARROW_FLOOR), (-half_width, half_width), FLOOR_BOARDS);
    let door = layout.doors[1];
    let sides = [(-half_length, -door - DOOR_HALF_WIDTH), (-door + DOOR_HALF_WIDTH, door - DOOR_HALF_WIDTH), (door + DOOR_HALF_WIDTH, half_length)];
    for side in [-1.0, 1.0] {
        let (outer, inner) = (side * half_width, side * (half_width - WALL));
        for (from, to) in sides {
            bar(mesh, (from, to), (NARROW_FLOOR - FLOOR_THICKNESS, WALL_TOP), (outer, inner), CARRIAGE_GREEN);
            bar(mesh, (from, to), (WALL_TOP - 0.1, WALL_TOP), (side * (half_width + 0.02), side * (half_width - WALL - 0.02)), CREAM);
            let posts = ((to - from) / POST_SPACING).round().max(1.0);
            for post in 0..=posts as usize {
                let along = from + (to - from - POST) * post as f32 / posts;
                bar(mesh, (along, along + POST), (WALL_TOP, eaves), (outer, side * (half_width - POST)), CARRIAGE_GREEN);
            }
        }
        // the bench and its back rest
        let (from, to) = sides[1];
        let (wall, edge) = (side * layout.half_width, side * (layout.half_width - BENCH_DEPTH));
        for slat in 0..3 {
            let share = |slat: f32| wall + (edge - wall) * slat / 3.0;
            bar(mesh, (from, to), (NARROW_FLOOR + BENCH.0, NARROW_FLOOR + BENCH.1), (share(slat as f32 + 0.06), share(slat as f32 + 0.94)), WOOD);
        }
        bar(mesh, (from, to), (NARROW_FLOOR + 0.62, NARROW_FLOOR + 0.8), (wall, wall - side * 0.04), WOOD);
        for along in [from + 0.2, 0.0, to - 0.2] {
            bar(mesh, (along - 0.03, along + 0.03), (NARROW_FLOOR, NARROW_FLOOR + BENCH.0), (wall, edge), DESK);
        }
        // the end walls, open between
        for end in [-half_length, half_length - WALL] {
            bar(mesh, (end, end + WALL), (NARROW_FLOOR, WALL_TOP), (-half_width, half_width), CARRIAGE_GREEN);
        }
    }
    bar(mesh, (-half_length, half_length), (eaves - 0.03, eaves), (-half_width, half_width), CEILING);
    bar(mesh, (-half_length - 0.15, half_length + 0.15), (eaves, spec.height), (-half_width - 0.15, half_width + 0.15), CARRIAGE_ROOF);
    for along in [-3.0, 0.0, 3.0] {
        mesh.glow_box(Vec3::new(along - 0.12, eaves - 0.12, -0.12), Vec3::new(along + 0.12, eaves - 0.03, 0.12), LAMP);
    }
}
