//! The car park on Forum's low roof (over Kaufland and the single-storey wings): bays painted
//! on the asphalt in rows either side of the aisles, parked cars, and lamp posts.

use super::layout::{Cell, Layout};
use super::plan::Color;
use crate::geometry::hash01;
use crate::render::{shade, to_3d, Light, MeshBuilder, MATERIAL_POOL};
use crate::scenery::shapes::oriented_box;
use macroquad::math::Vec3;

/// The deck's surface.
pub(super) const ASPHALT: Color = [74, 72, 82];
/// Rows of cells: every this many, one is an aisle (the rest are bays).
const ROWS_PER_AISLE: usize = 3;
/// The bay lines: this thick, this far above the deck, m.
const LINE_HALF_WIDTH: f32 = 0.06;
const LINE_LIFT: f32 = 0.02;
const LINE_COLOR: Color = [236, 236, 236];
/// This share of the bays has a car in it.
const PARKED_SHARE: f32 = 0.45;
/// A parked car: its body (half length, half width, height), its cabin (half length, height), m.
const CAR_BODY: (f32, f32, f32) = (2.1, 0.88, 0.8);
const CAR_CABIN: (f32, f32) = (1.15, 1.4);
/// The cabin sits this far back from the car's middle, and is this share of the body's width.
const CABIN_BACK: f32 = 0.2;
const CABIN_WIDTH_SHARE: f32 = 0.9;
const CAR_COLORS: [Color; 6] = [[210, 210, 214], [40, 42, 48], [150, 30, 40], [60, 90, 150], [170, 172, 180], [230, 200, 214]];
/// Cars' cabins are their colour darkened to this share.
const CABIN_SHADE: f32 = 0.55;
/// A lamp post on every this many cells of an aisle: this tall, its lamp head and the light
/// under it (pool radius, m).
const LAMP_EVERY: usize = 5;
const LAMP_HEIGHT: f32 = 6.0;
const LAMP_POST_HALF_WIDTH: f32 = 0.09;
const LAMP_POST_COLOR: Color = [120, 124, 134];
const LAMP_LIGHT: Color = [255, 228, 190];
const LAMP_POOL: Color = [60, 52, 40];
const LAMP_POOL_RADIUS: f32 = 7.0;
/// The lamp head: half its size, m.
const LAMP_HEAD_HALF_SIZE: f32 = 0.25;
/// The lamp's light: its colour times this bright, reaching this far (m) in a cone of this half
/// angle (radians), from just under the head.
const LAMP_BRIGHTNESS: f32 = 3.5;
const LAMP_RANGE: f32 = 20.0;
const LAMP_CONE: f32 = 1.2;

/// The markings, car and lamp of one deck cell at height `deck`.
pub(super) fn bay(layout: &Layout, mesh: &mut MeshBuilder, glow: &mut MeshBuilder, column: usize, row: usize, deck: f32) {
    let corners = layout.corners(column, row);
    let middle = (corners[0] + corners[2]) * 0.5;
    if !layout.contains(middle) {
        return;
    }
    let axis = layout.grid.frame.axis;
    let across = layout.grid.frame.across;
    if row % ROWS_PER_AISLE == 1 {
        if column.is_multiple_of(LAMP_EVERY) {
            let top = to_3d(middle, deck + LAMP_HEIGHT);
            mesh.beam(to_3d(middle, deck), top, LAMP_POST_HALF_WIDTH, LAMP_POST_COLOR);
            mesh.glow_box(top - Vec3::splat(LAMP_HEAD_HALF_SIZE), top + Vec3::new(LAMP_HEAD_HALF_SIZE, 0.0, LAMP_HEAD_HALF_SIZE), LAMP_LIGHT);
            glow.glow_fan(to_3d(middle, deck + LINE_LIFT * 2.0), Vec3::X * LAMP_POOL_RADIUS, Vec3::Z * LAMP_POOL_RADIUS, LAMP_POOL, MATERIAL_POOL);
            glow.light(Light::downward(top - Vec3::Y * (LAMP_HEAD_HALF_SIZE * 2.0), LAMP_LIGHT, LAMP_BRIGHTNESS, LAMP_RANGE, LAMP_CONE));
        }
        return;
    }
    // a line along the cell's west side, where the bay next to it is also on the deck
    if matches!(layout.cell(1, column as i64 - 1, row as i64), Cell::NoStorey) {
        let (start, end) = (corners[0], corners[3]);
        let line = |point| to_3d(point, deck + LINE_LIFT);
        let side = Vec3::new(axis.x, 0.0, axis.y) * LINE_HALF_WIDTH;
        mesh.quad([line(start) - side, line(start) + side, line(end) + side, line(end) - side], shade(LINE_COLOR, Vec3::Y));
    }
    let seed = hash01(column as f32, row as f32, 91);
    if seed < PARKED_SHARE {
        // cars stand across the rows, facing the aisle
        let facing = if row.is_multiple_of(ROWS_PER_AISLE) { across } else { -across };
        let color = CAR_COLORS[(hash01(column as f32, row as f32, 92) * CAR_COLORS.len() as f32) as usize % CAR_COLORS.len()];
        let (body_half_length, body_half_width, body_height) = CAR_BODY;
        let (cabin_half_length, cabin_height) = CAR_CABIN;
        oriented_box(mesh, middle, facing, body_half_length, body_half_width, deck, deck + body_height, color, None);
        let cabin_color = color.map(|channel| (channel as f32 * CABIN_SHADE) as u8);
        oriented_box(mesh, middle - facing * CABIN_BACK, facing, cabin_half_length, body_half_width * CABIN_WIDTH_SHARE, deck + body_height, deck + cabin_height, cabin_color, None);
    }
}
