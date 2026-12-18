//! The rooms of a mall: floors (checkered in the mall, by kind in the units), ceilings with their
//! light panels, and what stands between two cells: walls, the shafts under the skylights, and
//! (handed to `fronts`) the shop fronts and the balustrades round the voids. Heights are above
//! the ground floor.

use super::fronts::{self, FrontPiece};
use super::layout::{Cell, Layout};
use super::plan::{Color, UnitKind};
use super::{ceiling_of, floor_of, Collisions, ROOF};
use crate::render::{shade, to_3d, Light, MeshBuilder, MATERIAL_POOL};
use crate::scenery::buildings::out_normal;
use crate::scenery::shapes::clip_half_plane;
use crate::geometry;
use macroquad::math::{Vec2, Vec3};

/// Walls between cells are this thick (half), m.
pub(super) const WALL_HALF_THICKNESS: f32 = 0.1;
/// The walls of the units are their sign's colour, this share of the way to white.
const UNIT_WALL_PALENESS: f32 = 0.72;
/// The floors of shops are their sign's colour, this share of the way to white.
const SHOP_FLOOR_PALENESS: f32 = 0.86;
/// Floors of the other kinds of unit.
const SUPERMARKET_FLOOR: Color = [214, 214, 222];
const ELECTRONICS_FLOOR: Color = [74, 72, 92];
const CINEMA_FLOOR: Color = [92, 58, 118];
const KIOSK_FLOOR: Color = [200, 196, 204];
/// Rooms closed to visitors.
const CLOSED_WALL: Color = [190, 186, 196];
/// The light panels in the ceilings: half their size, m, and their colour in the mall and in the
/// units; every other cell of the mall has a pool of light this big on the floor under it.
const PANEL_HALF_SIZE: f32 = 0.55;
const PANEL_DEPTH: f32 = 0.05;
const MALL_PANEL: Color = [255, 238, 248];
const UNIT_PANEL: Color = [246, 248, 255];
const POOL_RADIUS: f32 = 2.8;
const POOL_COLOR: Color = [34, 22, 30];
/// The pools lie this far above the floor, m.
const POOL_LIFT: f32 = 0.02;
/// The light of every other panel (over the pools in the mall's public cells): from this far under the panel (m), its colour times this
/// bright, reaching this far past the floor (m), in a cone of this half angle (radians).
const PANEL_LIGHT_BELOW: f32 = 0.1;
const PANEL_LIGHT_BRIGHTNESS: f32 = 1.4;
const PANEL_LIGHT_PAST_FLOOR: f32 = 7.0;
const PANEL_LIGHT_CONE: f32 = 1.25;

/// A colour `share` of the way to white.
pub(super) fn pastel(color: Color, share: f32) -> Color {
    color.map(|channel| (channel as f32 + (255.0 - channel as f32) * share) as u8)
}

/// The colour of the walls of the room a cell belongs to.
pub(super) fn wall_color(layout: &Layout, cell: Cell) -> Color {
    match cell {
        Cell::Unit(index) if layout.plan.units[index].kind != UnitKind::FoodCourt => pastel(layout.plan.units[index].color, UNIT_WALL_PALENESS),
        Cell::Closed => CLOSED_WALL,
        _ => layout.plan.look.wall,
    }
}

/// What stands between two cells on a storey.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Boundary {
    None,
    Wall,
    /// the front of a unit, towards the second cell if `forwards`
    Front { unit: usize, forwards: bool },
    /// a balustrade at the edge of a floor, the void on the second cell's side if `forwards`
    Balustrade { forwards: bool },
}

/// What stands between cells `first` and `second` on `storey`.
fn boundary(layout: &Layout, first: Cell, second: Cell) -> Boundary {
    let plan = layout.plan;
    let food = |cell: Cell| matches!(cell, Cell::Unit(index) if plan.units[index].kind == UnitKind::FoodCourt);
    let public = |cell: Cell| matches!(cell, Cell::Public { .. }) || food(cell);
    let shop = |cell: Cell| matches!(cell, Cell::Unit(_)) && !food(cell);
    let unit = |cell: Cell| match cell {
        Cell::Unit(index) => index,
        _ => usize::MAX,
    };
    let blank = |cell: Cell| matches!(cell, Cell::Closed | Cell::NoStorey);
    match (first, second) {
        (Cell::Outside, _) | (_, Cell::Outside) => Boundary::None,
        _ if first == second || (public(first) && public(second)) || (blank(first) && blank(second)) => Boundary::None,
        (Cell::Void, other) if public(other) => Boundary::Balustrade { forwards: false },
        (other, Cell::Void) if public(other) => Boundary::Balustrade { forwards: true },
        (Cell::Void, other) | (other, Cell::Void) if shop(other) => Boundary::Front { unit: unit(other), forwards: other == first },
        _ if shop(first) && public(second) => Boundary::Front { unit: unit(first), forwards: true },
        _ if shop(second) && public(first) => Boundary::Front { unit: unit(second), forwards: false },
        _ => Boundary::Wall,
    }
}

/// Builds the rooms: floors, ceilings, lights, and what stands between the cells.
pub(super) fn build(layout: &Layout, mesh: &mut MeshBuilder, glow: &mut MeshBuilder, collisions: &mut Collisions) {
    let grid = layout.grid;
    for storey in 0..2 {
        for row in 0..grid.rows {
            for column in 0..grid.columns {
                let cell = layout.cell(storey, column as i64, row as i64);
                if !cell.has_floor() {
                    continue;
                }
                let pieces = layout.clip_cell(column, row);
                floor(layout, mesh, &pieces, storey, cell, column, row);
                let open_above = if storey == 0 { layout.cell(1, column as i64, row as i64) == Cell::Void } else { layout.skylight(column, row) };
                if !open_above {
                    ceiling(layout, mesh, glow, &pieces, storey, cell, column, row);
                }
            }
        }
    }
    let mut fronts: Vec<FrontPiece> = Vec::new();
    for storey in 0..2 {
        for row in 0..grid.rows {
            for column in 0..grid.columns {
                // the east and south sides (the others are a neighbour's)
                for (step_column, step_row, side) in [(1i64, 0i64, 1usize), (0, 1, 2)] {
                    let (next_column, next_row) = (column as i64 + step_column, row as i64 + step_row);
                    let first = layout.cell(storey, column as i64, row as i64);
                    let second = layout.cell(storey, next_column, next_row);
                    let corners = layout.corners(column, row);
                    let (start, end) = (corners[side], corners[(side + 1) % 4]);
                    if storey == 1 && first != Cell::Outside && second != Cell::Outside && layout.skylight(column, row) != layout.skylight_at(next_column, next_row) {
                        // the shaft up to a skylight, facing it
                        let facing = if layout.skylight(column, row) { -out_normal(start, end) } else { out_normal(start, end) };
                        for (piece_start, piece_end) in layout.clip_segment(start, end) {
                            upright(mesh, piece_start, piece_end, ceiling_of(1), ROOF, layout.plan.look.ceiling, facing);
                        }
                    }
                    let kind = boundary(layout, first, second);
                    for (piece_start, piece_end) in layout.clip_segment(start, end) {
                        match kind {
                            Boundary::None => {}
                            Boundary::Wall => wall(layout, mesh, collisions, piece_start, piece_end, storey, first, second),
                            Boundary::Front { unit, forwards } => {
                                let (front_start, front_end) = if forwards { (piece_start, piece_end) } else { (piece_end, piece_start) };
                                let facing_void = first == Cell::Void || second == Cell::Void;
                                fronts.push(FrontPiece { storey, unit, start: front_start, end: front_end, facing_void });
                            }
                            Boundary::Balustrade { forwards } => {
                                let (edge_start, edge_end) = if forwards { (piece_start, piece_end) } else { (piece_end, piece_start) };
                                fronts::balustrade(layout, mesh, glow, collisions, edge_start, edge_end);
                            }
                        }
                    }
                }
            }
        }
    }
    fronts::build(layout, mesh, glow, collisions, fronts);
}

/// A vertical quad from `bottom` to `top`, lit as facing `facing`.
pub(super) fn upright(mesh: &mut MeshBuilder, start: Vec2, end: Vec2, bottom: f32, top: f32, color: Color, facing: Vec2) {
    mesh.quad([to_3d(start, bottom), to_3d(end, bottom), to_3d(end, top), to_3d(start, top)], shade(color, Vec3::new(facing.x, 0.0, facing.y)));
}

/// A wall between two cells, each face in the colour of its room.
fn wall(layout: &Layout, mesh: &mut MeshBuilder, collisions: &mut Collisions, start: Vec2, end: Vec2, storey: usize, first: Cell, second: Cell) {
    let normal = out_normal(start, end);
    let offset = normal * WALL_HALF_THICKNESS;
    let (bottom, top) = (floor_of(storey), ceiling_of(storey));
    upright(mesh, start - offset, end - offset, bottom, top, wall_color(layout, first), -normal);
    upright(mesh, start + offset, end + offset, bottom, top, wall_color(layout, second), normal);
    collisions.storey_wall(start, end, storey);
}

/// The floor of a cell: checkered tiles (two to a cell's side) in the mall, plain in the units.
fn floor(layout: &Layout, mesh: &mut MeshBuilder, pieces: &[Vec<Vec2>], storey: usize, cell: Cell, column: usize, row: usize) {
    let plan = layout.plan;
    let y = floor_of(storey);
    let plain = match cell {
        Cell::Unit(index) => match plan.units[index].kind {
            UnitKind::FoodCourt => None,
            UnitKind::Supermarket => Some(SUPERMARKET_FLOOR),
            UnitKind::Electronics => Some(ELECTRONICS_FLOOR),
            UnitKind::Cinema => Some(CINEMA_FLOOR),
            UnitKind::Kiosk => Some(KIOSK_FLOOR),
            UnitKind::Shop | UnitKind::Anchor => Some(pastel(plan.units[index].color, SHOP_FLOOR_PALENESS)),
        },
        _ => None,
    };
    let fill = |mesh: &mut MeshBuilder, polygon: &[Vec2], color: Color| {
        for triangle in geometry::triangulate(polygon, &[]) {
            mesh.triangle(to_3d(triangle[0], y), to_3d(triangle[1], y), to_3d(triangle[2], y), shade(color, Vec3::Y));
        }
    };
    match plain {
        Some(color) => pieces.iter().for_each(|piece| fill(mesh, piece, color)),
        None => {
            // the cell cut into four tiles along its middle lines
            let corners = layout.corners(column, row);
            let middle_along = (corners[0] + corners[1]) * 0.5;
            let middle_across = (corners[0] + corners[3]) * 0.5;
            let (axis, across) = (layout.grid.frame.axis, layout.grid.frame.across);
            for piece in pieces {
                for (quarter_column, keep_along) in [(0, -1.0f32), (1, 1.0)] {
                    let half = clip_half_plane(piece, axis * -keep_along, -keep_along * middle_along.dot(axis));
                    for (quarter_row, keep_across) in [(0, -1.0f32), (1, 1.0)] {
                        let quarter = clip_half_plane(&half, across * -keep_across, -keep_across * middle_across.dot(across));
                        if quarter.len() >= 3 {
                            let tile = (2 * column + quarter_column + 2 * row + quarter_row) % 2;
                            fill(mesh, &quarter, plan.look.tiles[tile]);
                        }
                    }
                }
            }
        }
    }
}

/// The ceiling of a cell, its light panel, and a pool of light under it.
fn ceiling(layout: &Layout, mesh: &mut MeshBuilder, glow: &mut MeshBuilder, pieces: &[Vec<Vec2>], storey: usize, cell: Cell, column: usize, row: usize) {
    let y = ceiling_of(storey);
    for piece in pieces {
        for triangle in geometry::triangulate(piece, &[]) {
            mesh.triangle(to_3d(triangle[0], y), to_3d(triangle[1], y), to_3d(triangle[2], y), shade(layout.plan.look.ceiling, -Vec3::Y));
        }
    }
    let corners = layout.corners(column, row);
    let middle = (corners[0] + corners[2]) * 0.5;
    if !layout.contains(middle) {
        return;
    }
    let public = cell.is_public(layout.plan);
    let (axis, across) = (layout.grid.frame.axis, layout.grid.frame.across);
    let panel = |along: f32, side: f32| to_3d(middle + axis * along + across * side, y - PANEL_DEPTH);
    let first = mesh.vertices.len();
    mesh.quad([panel(-PANEL_HALF_SIZE, -PANEL_HALF_SIZE), panel(PANEL_HALF_SIZE, -PANEL_HALF_SIZE), panel(PANEL_HALF_SIZE, PANEL_HALF_SIZE), panel(-PANEL_HALF_SIZE, PANEL_HALF_SIZE)], MALL_PANEL);
    mesh.mark_self_lit(first, if public { MALL_PANEL } else { UNIT_PANEL });
    if (column + row).is_multiple_of(2) {
        if public {
            glow.glow_fan(to_3d(middle, floor_of(storey) + POOL_LIFT), Vec3::new(axis.x, 0.0, axis.y) * POOL_RADIUS, Vec3::new(across.x, 0.0, across.y) * POOL_RADIUS, POOL_COLOR, MATERIAL_POOL);
        }
        let range = y - floor_of(storey) + PANEL_LIGHT_PAST_FLOOR;
        let color = if public { MALL_PANEL } else { UNIT_PANEL };
        glow.light(Light::downward(to_3d(middle, y - PANEL_DEPTH - PANEL_LIGHT_BELOW), color, PANEL_LIGHT_BRIGHTNESS, range, PANEL_LIGHT_CONE).inside());
    }
}
