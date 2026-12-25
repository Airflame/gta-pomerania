//! What stands inside a standard-gauge car, from its layout: seats, tables, screens, handrails,
//! luggage racks, the lights along the ceiling, and the driver's cab.

use super::block;
use crate::render::MeshBuilder;
use crate::vehicle::train::layout::{Block, Layout, Seat, DOOR_HALF_WIDTH, SEAT_WIDTH};
use macroquad::math::{Vec2, Vec3};

type Color = [u8; 3];

/// The colours of the seats: the covers and the headrests.
#[derive(Clone, Copy)]
pub struct Upholstery {
    pub cover: Color,
    pub headrest: Color,
}

const SEAT_SHELL: Color = [70, 72, 80];
const TABLE: Color = [206, 200, 190];
const TABLE_LEG: Color = [120, 122, 128];
const HANDRAIL: Color = [240, 196, 40];
const SCREEN_FRAME: Color = [150, 154, 162];
const RACK: Color = [172, 176, 184];
const LIGHT: Color = [255, 250, 238];
const MAT: Color = [232, 190, 50];
const CAB_WALL: Color = [206, 206, 204];
const DESK: Color = [52, 54, 62];
const DESK_SCREEN: Color = [70, 190, 210];
const CAB_CHAIR: Color = [44, 46, 54];

/// Seats, heights above the floor (m): the cushion's bottom and top, the backrest's top and the
/// headrest's; the armrests.
const CUSHION: (f32, f32) = (0.3, 0.46);
const BACKREST_TOP: f32 = 0.98;
const HEADREST_TOP: f32 = 1.2;
const ARMREST: (f32, f32) = (0.6, 0.65);
/// From the cushion's middle: to its front, to the backrest's front and to its back, m.
const CUSHION_FRONT: f32 = 0.24;
const BACKREST_FRONT: f32 = -0.24;
const BACKREST_BACK: f32 = -0.36;
/// Between neighbouring seats, m.
const SEAT_GAP: f32 = 0.015;
/// The table tops' height and thickness, m.
const TABLE_TOP: f32 = 0.74;
const TABLE_THICKNESS: f32 = 0.04;
/// The screens reach from here to here above the floor, m; half a handrail's thickness.
const SCREEN: (f32, f32) = (0.12, 0.86);
const HANDRAIL_TOP: f32 = 2.2;
const HANDRAIL_HALF: f32 = 0.018;
/// The racks: their height above the floor, thickness, and how far they reach from the wall, m.
const RACK_HEIGHT: f32 = 1.98;
const RACK_THICKNESS: f32 = 0.03;
const RACK_DEPTH: f32 = 0.42;
/// The ceiling lights: how far from the middle of the car, half their width, and their height
/// above the floor, m.
const LIGHT_ACROSS: f32 = 0.5;
const LIGHT_HALF_WIDTH: f32 = 0.07;
const LIGHT_HEIGHT: f32 = 2.32;

/// Furnishes a car.
pub fn furnish(mesh: &mut MeshBuilder, layout: &Layout, upholstery: Upholstery) {
    for place in &layout.seats {
        seat(mesh, layout.floor, place, upholstery);
    }
    for top in &layout.tables {
        table(mesh, layout.floor, top);
    }
    for glass in &layout.screens {
        screen(mesh, layout.floor, glass);
    }
    for door in &layout.doors {
        // a yellow line along the edge of either doorway
        const LINE_DEPTH: f32 = 0.12;
        for side in [-1.0f32, 1.0] {
            let (outer, inner) = (side * layout.half_width, side * (layout.half_width - LINE_DEPTH));
            block(mesh, Vec3::new(door - DOOR_HALF_WIDTH, layout.floor, outer.min(inner)), Vec3::new(door + DOOR_HALF_WIDTH, layout.floor + 0.004, outer.max(inner)), MAT);
        }
    }
    racks(mesh, layout);
    lights(mesh, layout.floor, layout.from, layout.to);
    if let Some(cab) = layout.cab {
        cab_wall(mesh, layout, cab.wall);
        drivers_place(mesh, layout.floor, cab.seat);
    }
}

/// A box between heights `low` and `high`, over the rectangle between two points in plan.
fn over(mesh: &mut MeshBuilder, first: Vec2, second: Vec2, (low, high): (f32, f32), color: Color) {
    let (min, max) = (first.min(second), first.max(second));
    block(mesh, Vec3::new(min.x, low, min.y), Vec3::new(max.x, high, max.y), color);
}

fn seat(mesh: &mut MeshBuilder, floor: f32, seat: &Seat, upholstery: Upholstery) {
    let ahead = Vec2::from_angle(seat.facing);
    let half_width = SEAT_WIDTH * 0.5 - SEAT_GAP;
    let at = |along: f32, across: f32| seat.position + ahead * along + ahead.perp() * across;
    let part = |mesh: &mut MeshBuilder, (from, to): (f32, f32), half_width: f32, (low, high): (f32, f32), color: Color| {
        over(mesh, at(from, -half_width), at(to, half_width), (floor + low, floor + high), color);
    };
    part(mesh, (BACKREST_BACK + 0.06, CUSHION_FRONT - 0.1), half_width * 0.35, (0.0, CUSHION.0), SEAT_SHELL);
    part(mesh, (BACKREST_FRONT, CUSHION_FRONT), half_width, CUSHION, upholstery.cover);
    part(mesh, (BACKREST_BACK + 0.03, BACKREST_FRONT), half_width, (CUSHION.0, BACKREST_TOP), upholstery.cover);
    part(mesh, (BACKREST_BACK, BACKREST_BACK + 0.03), half_width, (CUSHION.0, BACKREST_TOP), SEAT_SHELL);
    part(mesh, (BACKREST_BACK + 0.03, BACKREST_FRONT + 0.02), half_width * 0.75, (BACKREST_TOP, HEADREST_TOP), upholstery.headrest);
    // an armrest on the aisle's side
    let aisle_side = -seat.position.y.signum() * ahead.perp().y.signum();
    let arm = [at(BACKREST_FRONT, aisle_side * (half_width - 0.04)), at(CUSHION_FRONT - 0.08, aisle_side * half_width)];
    over(mesh, arm[0], arm[1], (floor + ARMREST.0, floor + ARMREST.1), SEAT_SHELL);
}

fn table(mesh: &mut MeshBuilder, floor: f32, top: &Block) {
    over(mesh, top.min, top.max, (floor + TABLE_TOP - TABLE_THICKNESS, floor + TABLE_TOP), TABLE);
    let middle = (top.min + top.max) * 0.5;
    over(mesh, middle - Vec2::splat(0.03), middle + Vec2::splat(0.03), (floor, floor + TABLE_TOP - TABLE_THICKNESS), TABLE_LEG);
}

/// A panel beside a doorway, with a handrail up its edge by the aisle.
fn screen(mesh: &mut MeshBuilder, floor: f32, panel: &Block) {
    over(mesh, panel.min, panel.max, (floor + SCREEN.0, floor + SCREEN.1), SCREEN_FRAME);
    let along = (panel.min.x + panel.max.x) * 0.5;
    let across = if panel.min.y > 0.0 { panel.min.y } else { panel.max.y };
    let rail = Vec2::new(along, across);
    over(mesh, rail - Vec2::splat(HANDRAIL_HALF), rail + Vec2::splat(HANDRAIL_HALF), (floor, floor + HANDRAIL_TOP), HANDRAIL);
    let wall = Vec2::new(along, across.signum() * panel.min.y.abs().max(panel.max.y.abs()));
    over(mesh, rail - Vec2::splat(HANDRAIL_HALF), wall + Vec2::splat(HANDRAIL_HALF), (floor + HANDRAIL_TOP - 0.7, floor + HANDRAIL_TOP - 0.66), HANDRAIL);
}

/// Luggage racks over the seats, between the doorways.
fn racks(mesh: &mut MeshBuilder, layout: &Layout) {
    /// they end this far from a doorway's middle and from the ends, m
    const FROM_DOOR: f32 = 1.0;
    const FROM_END: f32 = 0.15;
    /// shorter ones are left out, m
    const SHORTEST: f32 = 1.0;
    let mut from = layout.from + FROM_END;
    for door in layout.doors.iter().copied().chain([f32::INFINITY]) {
        let to = (door - FROM_DOOR).min(layout.to - FROM_END);
        if to - from > SHORTEST {
            for side in [-1.0, 1.0] {
                let (wall, edge) = (side * layout.half_width, side * (layout.half_width - RACK_DEPTH));
                let height = layout.floor + RACK_HEIGHT;
                over(mesh, Vec2::new(from, wall), Vec2::new(to, edge), (height, height + RACK_THICKNESS), RACK);
                over(mesh, Vec2::new(from, edge), Vec2::new(to, edge - side * 0.03), (height, height + 0.07), RACK);
            }
        }
        from = door + FROM_DOOR;
    }
}

/// Two strips of light along the ceiling.
fn lights(mesh: &mut MeshBuilder, floor: f32, from: f32, to: f32) {
    /// the strips are this long, with gaps this long between them, m
    const STRIP: f32 = 2.2;
    const GAP: f32 = 0.25;
    let count = ((to - from) / (STRIP + GAP)).floor() as usize;
    let first = (from + to) * 0.5 - (count as f32 * (STRIP + GAP) - GAP) * 0.5;
    for strip in 0..count {
        let start = first + strip as f32 * (STRIP + GAP);
        for side in [-1.0, 1.0] {
            let across = side * LIGHT_ACROSS;
            mesh.glow_box(Vec3::new(start, floor + LIGHT_HEIGHT, across - LIGHT_HALF_WIDTH), Vec3::new(start + STRIP, floor + LIGHT_HEIGHT + 0.03, across + LIGHT_HALF_WIDTH), LIGHT);
        }
    }
}

/// The wall between the passengers and the driver: a door in the middle, with windows in it and
/// beside it to look ahead through.
fn cab_wall(mesh: &mut MeshBuilder, layout: &Layout, wall: f32) {
    /// the wall's half thickness, the windows' bottom and top above the floor, its top, m
    const HALF_THICKNESS: f32 = 0.03;
    const WINDOW: (f32, f32) = (0.95, 1.9);
    const TOP: f32 = 2.36;
    /// the posts between the windows: from here to here from the middle, m
    const DOOR_POST: (f32, f32) = (0.33, 0.43);
    const SIDE_POST: (f32, f32) = (1.12, 1.35);
    let floor = layout.floor;
    let mut part = |(inner, outer): (f32, f32), heights: (f32, f32)| {
        over(mesh, Vec2::new(wall - HALF_THICKNESS, inner), Vec2::new(wall + HALF_THICKNESS, outer), (floor + heights.0, floor + heights.1), CAB_WALL);
    };
    part((-SIDE_POST.1, SIDE_POST.1), (0.0, WINDOW.0));
    part((-SIDE_POST.1, SIDE_POST.1), (WINDOW.1, TOP));
    for side in [-1.0, 1.0] {
        for (inner, outer) in [DOOR_POST, SIDE_POST] {
            part((side * inner, side * outer), WINDOW);
        }
    }
    // the door's handle
    let handle = Vec2::new(wall - HALF_THICKNESS - 0.03, DOOR_POST.0 - 0.12);
    over(mesh, handle, handle + Vec2::new(0.03, 0.12), (floor + 1.0 - 0.1, floor + 1.0 - 0.07), DESK);
}

/// The driver's chair and the desk in front of it.
fn drivers_place(mesh: &mut MeshBuilder, floor: f32, chair: Vec2) {
    const CHAIR_HALF_WIDTH: f32 = 0.25;
    /// the desk: from here to here ahead of the driver, half its width, and its height, m
    const DESK_AHEAD: (f32, f32) = (0.5, 1.0);
    const DESK_HALF_WIDTH: f32 = 1.0;
    const DESK_HEIGHT: f32 = 0.78;
    let part = |mesh: &mut MeshBuilder, (from, to): (f32, f32), (left, right): (f32, f32), (low, high): (f32, f32), color: Color| {
        over(mesh, chair + Vec2::new(from, left), chair + Vec2::new(to, right), (floor + low, floor + high), color);
    };
    let seat = (-CHAIR_HALF_WIDTH, CHAIR_HALF_WIDTH);
    part(mesh, (-0.08, 0.02), (-0.05, 0.05), (0.0, 0.4), SEAT_SHELL);
    part(mesh, (-0.22, 0.24), seat, (0.4, 0.5), CAB_CHAIR);
    part(mesh, (-0.32, -0.22), seat, (0.4, 1.1), CAB_CHAIR);
    part(mesh, DESK_AHEAD, (-DESK_HALF_WIDTH, DESK_HALF_WIDTH), (0.0, DESK_HEIGHT), DESK);
    // the screens on the desk, and the levers either side
    for across in [-0.42f32, 0.0, 0.42] {
        let (from, to) = (chair + Vec2::new(0.86, across - 0.17), chair + Vec2::new(0.9, across + 0.17));
        over(mesh, from, to, (floor + DESK_HEIGHT, floor + DESK_HEIGHT + 0.17), DESK);
        mesh.glow_box(Vec3::new(from.x - 0.005, floor + DESK_HEIGHT + 0.02, from.y + 0.015), Vec3::new(from.x, floor + DESK_HEIGHT + 0.155, to.y - 0.015), DESK_SCREEN);
    }
    for across in [-0.4, 0.4] {
        part(mesh, (0.6, 0.63), (across - 0.015, across + 0.015), (DESK_HEIGHT, DESK_HEIGHT + 0.13), TABLE_LEG);
        part(mesh, (0.59, 0.64), (across - 0.04, across + 0.04), (DESK_HEIGHT + 0.13, DESK_HEIGHT + 0.17), [200, 60, 50]);
    }
}
