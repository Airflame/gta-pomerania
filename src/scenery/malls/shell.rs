//! The shell of a mall, seen from outside and from inside: they are built apart, the outside for
//! the world and the inside for the mall's location. Outside: the outer walls with their entrances
//! (see `entrances`), the signs on them, the roofs with their glazed skylights and plant, and the
//! car park on Forum's low roof. Inside: the lining of the outer walls, the entrances, the roofs'
//! undersides and the skylights' frames. Heights are above the ground floor.

use super::entrances::{self, entrance_size, Doorway, DOOR_TOP, ENTRANCE_WORD, LINING_INSET, SIGN_SPAN, WALL_SINK};
use super::fronts::subtract;
use super::layout::{Cell, Layout};
use super::plan::{Color, EntranceKind};
use super::{floor_of, Collisions, BARRIER_BELOW, CELL, PARAPET, ROOF};
use crate::geometry::{self, hash01};
use crate::render::{shade, to_3d, Facade, MeshBuilder};
use crate::scenery::buildings::{out_normal, PATTERN_FLOOR_HEIGHT};
use crate::scenery::lettering::lettering;
use crate::scenery::shapes::{neon_beam, oriented_box, STANDARD_FLOOR_HEIGHT};
use crate::terrain;
use crate::world::indoor::Ramp;
use crate::world::ray_fraction;
use macroquad::math::{Vec2, Vec3};

/// A point this far behind a wall tells what is there, m.
const PROBE: f32 = 0.5;
/// A wall with another part of the building this near outside it is a joint between the two, m.
const JOINT_PROBE: f32 = 0.05;
/// A wall goes straight on into the next one if their directions agree to this cosine.
const STRAIGHT_ON: f32 = 0.999;
/// The facade's plinth, and the band at the upper floor, m above the ground floor.
const PLINTH_TOP: f32 = 0.8;
const BAND_BOTTOM: f32 = 5.2;
const BAND_TOP: f32 = 6.6;
/// Pilasters between the wall pieces: half as wide as this, standing this far out, m.
const PILASTER_HALF_WIDTH: f32 = 0.2;
const PILASTER_DEPTH: f32 = 0.3;
/// Pilasters stand this far above the parapet, m.
const PILASTER_ABOVE: f32 = 0.1;
/// The neon line under the parapet: this far below the top, this thick, this far off the wall, m.
const TRIM_BELOW_TOP: f32 = 0.45;
const TRIM_HALF_WIDTH: f32 = 0.06;
const TRIM_OFFSET: f32 = 0.1;

/// The roofs: their membrane, the plant standing on this share of the upper roof's cells (boxes
/// up to this big, m), and the skylights' mullions (this thick, m).
const ROOF_COLOR: Color = [176, 170, 178];
const PLANT_SHARE: f32 = 0.05;
const PLANT_HALF_SIZE: f32 = 1.3;
const PLANT_HEIGHT: f32 = 1.6;
const PLANT_COLOR: Color = [150, 156, 164];
/// The smallest plant is this share of the largest; plant is this share as deep as wide.
const PLANT_MIN_SHARE: f32 = 0.6;
const PLANT_DEPTH_SHARE: f32 = 0.7;
const MULLION_HALF_WIDTH: f32 = 0.07;
const MULLION_COLOR: Color = [236, 238, 244];
/// Skylights stand this far above the roof, m.
const SKYLIGHT_CURB: f32 = 0.5;
/// Seen from outside, a skylight is glazed this far under its top, m.
const GLAZING_DROP: f32 = 0.05;
const GLAZING_COLOR: Color = [92, 112, 140];

/// A piece of an outer wall (CCW along its polygon, so `out_normal` points out).
struct Piece {
    start: Vec2,
    end: Vec2,
    /// the doorway this piece is (an index into the doorways)
    door: Option<usize>,
    /// a glazed wall (the link)
    glass: bool,
}

/// The nearest point to `point` on an outer wall: the polygon, the edge and the distance along it.
fn nearest_wall(layout: &Layout, point: Vec2) -> Option<(usize, usize, f32)> {
    let mut nearest: Option<(f32, usize, usize, f32)> = None;
    for (polygon_index, polygon) in layout.polygons.iter().enumerate() {
        for edge in 0..polygon.len() {
            let (start, end) = (polygon[edge], polygon[(edge + 1) % polygon.len()]);
            let (closest, _) = geometry::closest_point_on_segment(point, start, end);
            if is_joint(layout, polygon_index, closest + out_normal(start, end) * JOINT_PROBE) {
                continue;
            }
            let distance = closest.distance(point);
            if nearest.is_none_or(|(best, ..)| distance < best) {
                nearest = Some((distance, polygon_index, edge, closest.distance(start)));
            }
        }
    }
    nearest.map(|(_, polygon_index, edge, along)| (polygon_index, edge, along))
}

/// Is a point just outside a wall of polygon `polygon_index` inside another of the polygons (so
/// the wall is a joint between two parts of the building)?
pub(super) fn is_joint(layout: &Layout, polygon_index: usize, outside: Vec2) -> bool {
    layout.polygons.iter().enumerate().any(|(index, polygon)| index != polygon_index && geometry::point_in_polygon(outside, polygon))
}

/// The stretches of the wall `start`-`end` of polygon `polygon_index` that are no joints (see
/// `is_joint`), as distances along it.
fn outer_stretches(layout: &Layout, polygon_index: usize, start: Vec2, end: Vec2) -> Vec<(f32, f32)> {
    let length = start.distance(end);
    let direction = (end - start) / length;
    let probe = out_normal(start, end) * JOINT_PROBE;
    // where the line just outside the wall enters and leaves the other polygons, taken back along
    // their edges onto the wall
    let mut cuts = vec![0.0, length];
    for (_, polygon) in layout.polygons.iter().enumerate().filter(|(index, _)| *index != polygon_index) {
        for edge in 0..polygon.len() {
            let (edge_start, edge_end) = (polygon[edge], polygon[(edge + 1) % polygon.len()]);
            if ray_fraction(start + probe, end + probe, edge_start, edge_end) < 1.0 {
                let along_edge = edge_end - edge_start;
                cuts.push(((edge_start - start).perp_dot(along_edge) / direction.perp_dot(along_edge)).clamp(0.0, length));
            }
        }
    }
    cuts.sort_by(f32::total_cmp);
    let joints: Vec<(f32, f32)> = cuts
        .windows(2)
        .map(|pair| (pair[0], pair[1]))
        .filter(|(from, to)| is_joint(layout, polygon_index, start + direction * ((from + to) * 0.5) + probe))
        .collect();
    subtract(length, &joints)
}

/// The pieces of the outer walls and the doorways in them.
fn pieces(layout: &Layout) -> (Vec<Piece>, Vec<Doorway>) {
    let plan = layout.plan;
    // per edge: the doorways (start and end along it, the doorway)
    let mut gaps: Vec<(usize, usize, f32, f32, usize)> = Vec::new();
    let mut doorways = Vec::new();
    for entrance in plan.entrances {
        let Some((polygon_index, edge, along)) = nearest_wall(layout, layout.point(entrance.at.0, entrance.at.1)) else { continue };
        let polygon = &layout.polygons[polygon_index];
        let (start, end) = (polygon[edge], polygon[(edge + 1) % polygon.len()]);
        let length = start.distance(end);
        let (width, ..) = entrance_size(entrance.kind);
        let half_width = (width * 0.5).min(length * 0.5);
        let middle = along.clamp(half_width, length - half_width);
        let direction = (end - start) / length;
        let centre = layout.point(entrance.at.0, entrance.at.1);
        let name = match entrance.kind {
            EntranceKind::Main => plan.name,
            EntranceKind::Side => ENTRANCE_WORD,
            EntranceKind::Unit => match layout.cell_at(0, centre - out_normal(start, end) * CELL) {
                Cell::Unit(index) => plan.units[index].name,
                _ => ENTRANCE_WORD,
            },
        };
        gaps.push((polygon_index, edge, middle - half_width, middle + half_width, doorways.len()));
        let room = middle.min(length - middle);
        doorways.push(Doorway { centre: start + direction * middle, along: direction, normal: out_normal(start, end), half_width, kind: entrance.kind, name, room });
    }
    let mut pieces = Vec::new();
    for (polygon_index, polygon) in layout.polygons.iter().enumerate() {
        let glass = layout.link_index == Some(polygon_index);
        for edge in 0..polygon.len() {
            let (start, end) = (polygon[edge], polygon[(edge + 1) % polygon.len()]);
            let length = start.distance(end);
            if length < 1e-3 {
                continue;
            }
            let direction = (end - start) / length;
            let mut edge_gaps: Vec<(f32, f32, usize)> = gaps.iter().filter(|gap| gap.0 == polygon_index && gap.1 == edge).map(|gap| (gap.2, gap.3, gap.4)).collect();
            edge_gaps.sort_by(|(start_a, ..), (start_b, ..)| start_a.total_cmp(start_b));
            let mut position = 0.0;
            let stretches = outer_stretches(layout, polygon_index, start, end);
            let solid = |from: f32, to: f32, pieces: &mut Vec<Piece>| {
                for (from, to) in stretches.iter().map(|(stretch_start, stretch_end)| (from.max(*stretch_start), to.min(*stretch_end))).filter(|(from, to)| to > from) {
                    let count = ((to - from) / CELL).ceil().max(1.0) as usize;
                    for index in 0..count {
                        let (piece_start, piece_end) = (from + (to - from) * index as f32 / count as f32, from + (to - from) * (index + 1) as f32 / count as f32);
                        if piece_end - piece_start < 1e-3 {
                            continue;
                        }
                        pieces.push(Piece { start: start + direction * piece_start, end: start + direction * piece_end, door: None, glass });
                    }
                }
            };
            for (gap_start, gap_end, door) in edge_gaps {
                if gap_start > position {
                    solid(position, gap_start, &mut pieces);
                }
                pieces.push(Piece { start: start + direction * gap_start, end: start + direction * gap_end, door: Some(door), glass });
                position = position.max(gap_end);
            }
            if position < length {
                solid(position, length, &mut pieces);
            }
        }
    }
    (pieces, doorways)
}

/// Is there an upper storey behind a piece of the outer wall?
fn has_upper(layout: &Layout, piece: &Piece) -> bool {
    let behind = (piece.start + piece.end) * 0.5 - out_normal(piece.start, piece.end) * PROBE;
    !matches!(layout.cell_at(1, behind), Cell::NoStorey | Cell::Outside)
}

/// The height of the roof behind a piece of the outer wall with (or without) an upper storey
/// behind it.
fn roof_behind(layout: &Layout, upper: bool) -> f32 {
    if upper { ROOF } else { layout.plan.low_roof }
}

/// The shell seen from outside, with the walls of the world (the doors closed: walking into one
/// goes through it, see `locations`) and the `ramps` up to the doors. Returns the doorways.
pub(super) fn build_outside(layout: &Layout, outside: &mut MeshBuilder, outside_glow: &mut MeshBuilder, walls: &mut Vec<(Vec2, Vec2)>, ramps: &mut Vec<Ramp>) -> Vec<Doorway> {
    let (pieces, doorways) = pieces(layout);
    let ground = |point: Vec2| terrain::height(point) - layout.base;
    for piece in &pieces {
        let normal = out_normal(piece.start, piece.end);
        let top = roof_behind(layout, has_upper(layout, piece)) + PARAPET;
        let bottom = (ground(piece.start) - WALL_SINK, ground(piece.end) - WALL_SINK);
        let bottom = if piece.door.is_some() { (DOOR_TOP, DOOR_TOP) } else { bottom };
        facade(layout, outside, piece.start, piece.end, bottom, top, piece.glass);
        walls.push((piece.start, piece.end));
        // the parapet's neon
        let trim = Vec3::new(normal.x, 0.0, normal.y) * TRIM_OFFSET + Vec3::Y * (top - TRIM_BELOW_TOP);
        neon_beam(outside, to_3d(piece.start, 0.0) + trim, to_3d(piece.end, 0.0) + trim, TRIM_HALF_WIDTH, layout.plan.look.trim, false);
        if piece.door.is_none() && !piece.glass {
            oriented_box(outside, piece.start + normal * PILASTER_DEPTH * 0.5, (piece.end - piece.start).normalize_or_zero(), PILASTER_HALF_WIDTH, PILASTER_DEPTH * 0.5, bottom.0, top + PILASTER_ABOVE, layout.plan.look.band, None);
        }
    }
    for doorway in &doorways {
        entrances::outside(layout, outside, outside_glow, walls, ramps, doorway);
    }
    for sign in layout.plan.signs {
        let point = layout.point(sign.at.0, sign.at.1);
        let Some((polygon_index, edge, along)) = nearest_wall(layout, point) else { continue };
        let polygon = &layout.polygons[polygon_index];
        let (start, end) = (polygon[edge], polygon[(edge + 1) % polygon.len()]);
        let length = start.distance(end);
        let half_span = (SIGN_SPAN * 0.5).min(length * 0.5);
        let middle = along.clamp(half_span, length - half_span);
        let direction = (end - start) / length;
        lettering(outside, outside_glow, start + direction * (middle - half_span), start + direction * (middle + half_span), sign.height, sign.letter_height, sign.text, sign.color);
    }
    roofs(layout, outside, outside_glow);
    doorways
}

/// The shell seen from inside: the lining of the outer walls and the walls along it, the
/// entrances, and the roofs over the rooms.
pub(super) fn build_inside(layout: &Layout, inside: &mut MeshBuilder, collisions: &mut Collisions) {
    let (pieces, doorways) = pieces(layout);
    for piece in &pieces {
        let upper = has_upper(layout, piece);
        let roof = roof_behind(layout, upper);
        lining(layout, inside, &pieces, piece, upper, roof);
        // (a doorway is closed by `entrances`, the wall over it stands on the storey above)
        let bottom = if piece.door.is_some() { DOOR_TOP } else { -BARRIER_BELOW };
        let inset = out_normal(piece.start, piece.end) * LINING_INSET;
        collisions.barrier(piece.start - inset, piece.end - inset, bottom, roof);
        for (corner, _) in corners(&pieces, piece) {
            collisions.barrier(corner - inset, corner, bottom, roof);
        }
    }
    for doorway in &doorways {
        entrances::inside(layout, inside, collisions, doorway);
    }
    roofs_inside(layout, inside);
}

/// The outside of a wall piece from `bottom` (at its two ends) to `top`: plinth, walls, the band
/// at the upper floor, or glass.
fn facade(layout: &Layout, mesh: &mut MeshBuilder, start: Vec2, end: Vec2, bottom: (f32, f32), top: f32, glass: bool) {
    let look = &layout.plan.look;
    let normal = out_normal(start, end);
    let facing = Vec3::new(normal.x, 0.0, normal.y);
    if glass {
        let along = start.distance(end);
        let scale = PATTERN_FLOOR_HEIGHT / STANDARD_FLOOR_HEIGHT;
        let offset = Facade::Glass.uv_offset(false);
        let uvs = [[offset, 0.0], [offset + along, 0.0], [offset + along, (top - bottom.1) * scale], [offset, (top - bottom.0) * scale]];
        mesh.quad_with_uv([to_3d(start, bottom.0), to_3d(end, bottom.1), to_3d(end, top), to_3d(start, top)], shade(look.facade, facing), true, uvs);
        return;
    }
    let mut lower = bottom;
    for (band_top, color) in [(PLINTH_TOP, look.plinth), (BAND_BOTTOM, look.facade), (BAND_TOP, look.band), (top, look.facade)] {
        let band_top = band_top.min(top);
        if band_top <= lower.0.max(lower.1) {
            continue;
        }
        mesh.quad([to_3d(start, lower.0), to_3d(end, lower.1), to_3d(end, band_top), to_3d(start, band_top)], shade(color, facing));
        lower = (band_top, band_top);
    }
}

/// The ends of `piece` where no other of the `pieces` goes straight on, each with the direction
/// along the wall past it. The lining turns back to the wall there: where a corner juts into the
/// building the linings of its two walls, standing in from them, do not meet.
fn corners(pieces: &[Piece], piece: &Piece) -> Vec<(Vec2, Vec2)> {
    let direction = (piece.end - piece.start).normalize_or_zero();
    let goes_on = |next: &Piece, corner: Vec2, next_corner: Vec2| corner.distance(next_corner) < 1e-3 && (next.end - next.start).normalize_or_zero().dot(direction) > STRAIGHT_ON;
    let mut corners = Vec::new();
    if !pieces.iter().any(|next| goes_on(next, piece.start, next.end)) {
        corners.push((piece.start, -direction));
    }
    if !pieces.iter().any(|next| goes_on(next, piece.end, next.start)) {
        corners.push((piece.end, direction));
    }
    corners
}

/// The lining of one of the wall `pieces` inside, on each storey there is behind it (none in a
/// doorway on the ground floor), in the colour of the room behind it: up to the next storey's
/// floor, and on the top storey up to the `roof`, so that it closes the space over the ceilings
/// too.
fn lining(layout: &Layout, mesh: &mut MeshBuilder, pieces: &[Piece], piece: &Piece, upper: bool, roof: f32) {
    let normal = out_normal(piece.start, piece.end);
    let (start, end) = (piece.start - normal * LINING_INSET, piece.end - normal * LINING_INSET);
    let behind = (start + end) * 0.5 - normal * PROBE;
    let storeys = if upper { 2 } else { 1 };
    for storey in 0..storeys {
        let color = super::rooms::wall_color(layout, layout.cell_at(storey, behind));
        let bottom = if storey == 0 && piece.door.is_some() { DOOR_TOP } else { floor_of(storey) };
        let top = if storey + 1 < storeys { floor_of(storey + 1) } else { roof };
        super::rooms::upright(mesh, start, end, bottom, top, color, -normal);
        for (corner, past) in corners(pieces, piece) {
            super::rooms::upright(mesh, corner - normal * LINING_INSET, corner, bottom, top, color, past);
        }
    }
}

/// The roofs over each cell: the membrane, open skylights with their mullions and curbs, plant
/// on the upper roof, the car park on the low roof, and the steps between the two.
fn roofs(layout: &Layout, mesh: &mut MeshBuilder, glow: &mut MeshBuilder) {
    let grid = layout.grid;
    let axis = grid.frame.axis;
    for row in 0..grid.rows {
        for column in 0..grid.columns {
            let pieces = layout.clip_cell(column, row);
            if pieces.is_empty() {
                continue;
            }
            let height = layout.roof_height(column, row);
            let low = height < ROOF;
            let parking = low && layout.plan.roof_parking;
            if layout.skylight(column, row) {
                skylight(layout, mesh, column, row, height);
                let glazing = height + SKYLIGHT_CURB - GLAZING_DROP;
                for piece in &pieces {
                    for triangle in geometry::triangulate(piece, &[]) {
                        mesh.triangle(to_3d(triangle[0], glazing), to_3d(triangle[1], glazing), to_3d(triangle[2], glazing), shade(GLAZING_COLOR, Vec3::Y));
                    }
                }
            } else {
                let color = if parking { super::deck::ASPHALT } else { ROOF_COLOR };
                for piece in &pieces {
                    for triangle in geometry::triangulate(piece, &[]) {
                        mesh.triangle(to_3d(triangle[0], height), to_3d(triangle[1], height), to_3d(triangle[2], height), shade(color, Vec3::Y));
                    }
                }
                let corners = layout.corners(column, row);
                let middle = (corners[0] + corners[2]) * 0.5;
                if !low && hash01(column as f32, row as f32, 77) < PLANT_SHARE && layout.contains(middle) {
                    let size = PLANT_HALF_SIZE * (PLANT_MIN_SHARE + (1.0 - PLANT_MIN_SHARE) * hash01(column as f32, row as f32, 78));
                    oriented_box(mesh, middle, axis, size, size * PLANT_DEPTH_SHARE, height, height + PLANT_HEIGHT, PLANT_COLOR, None);
                }
                if parking {
                    super::deck::bay(layout, mesh, glow, column, row, height);
                }
            }
            for (start, end, next_height) in roof_steps(layout, column, row) {
                let (bottom, top) = (height.min(next_height), height.max(next_height) + PARAPET);
                facade(layout, mesh, start, end, (bottom, bottom), top, false);
            }
        }
    }
}

/// The steps from the roof over a cell to the roof of a different height over a neighbour (east
/// and south; the others look back): the pieces of their edge, and the neighbour's roof height.
fn roof_steps(layout: &Layout, column: usize, row: usize) -> Vec<(Vec2, Vec2, f32)> {
    let grid = layout.grid;
    let height = layout.roof_height(column, row);
    let mut steps = Vec::new();
    for (step_column, step_row, edge) in [(1i64, 0i64, 1usize), (0, 1, 2)] {
        let (next_column, next_row) = (column as i64 + step_column, row as i64 + step_row);
        if next_column as usize >= grid.columns || next_row as usize >= grid.rows || layout.clip_cell(next_column as usize, next_row as usize).is_empty() {
            continue;
        }
        let next_height = layout.roof_height(next_column as usize, next_row as usize);
        if (next_height - height).abs() < 1e-3 {
            continue;
        }
        let corners = layout.corners(column, row);
        let (edge_start, edge_end) = (corners[edge], corners[(edge + 1) % 4]);
        steps.extend(layout.clip_segment(edge_start, edge_end).into_iter().map(|(start, end)| (start, end, next_height)));
    }
    steps
}

/// The roofs seen from inside: their undersides (in the colour of the ceilings), the walls between
/// roofs of two heights, and the skylights' frames and curbs, open to the sky.
fn roofs_inside(layout: &Layout, mesh: &mut MeshBuilder) {
    let grid = layout.grid;
    let color = layout.plan.look.ceiling;
    for row in 0..grid.rows {
        for column in 0..grid.columns {
            let pieces = layout.clip_cell(column, row);
            if pieces.is_empty() {
                continue;
            }
            let height = layout.roof_height(column, row);
            if layout.skylight(column, row) {
                skylight(layout, mesh, column, row, height);
            } else {
                for piece in &pieces {
                    for triangle in geometry::triangulate(piece, &[]) {
                        mesh.triangle(to_3d(triangle[0], height), to_3d(triangle[1], height), to_3d(triangle[2], height), shade(color, -Vec3::Y));
                    }
                }
            }
            for (start, end, next_height) in roof_steps(layout, column, row) {
                // (facing the side of the higher roof, from under which it is seen)
                let facing = if height > next_height { -out_normal(start, end) } else { out_normal(start, end) };
                super::rooms::upright(mesh, start, end, height.min(next_height), height.max(next_height), color, facing);
            }
        }
    }
}

/// A skylight over a cell: its glazing bars and the curb round it (where the next cell has none).
fn skylight(layout: &Layout, mesh: &mut MeshBuilder, column: usize, row: usize, height: f32) {
    let corners = layout.corners(column, row);
    let top = height + SKYLIGHT_CURB;
    let neighbours = [(0i64, -1i64), (1, 0), (0, 1), (-1, 0)];
    for (side, (step_column, step_row)) in neighbours.into_iter().enumerate() {
        let (start, end) = (corners[side], corners[(side + 1) % 4]);
        let neighbour_lit = layout.skylight_at(column as i64 + step_column, row as i64 + step_row);
        if !neighbour_lit {
            for (clipped_start, clipped_end) in layout.clip_segment(start, end) {
                mesh.quad([to_3d(clipped_start, height), to_3d(clipped_end, height), to_3d(clipped_end, top), to_3d(clipped_start, top)], shade(MULLION_COLOR, Vec3::Y));
            }
        }
        // the glazing bars along the cell's north and west sides, and through its middle
        if side == 0 || side == 3 || !neighbour_lit {
            mesh.beam(to_3d(start, top), to_3d(end, top), MULLION_HALF_WIDTH, MULLION_COLOR);
        }
    }
    let middle = |first: usize, second: usize| (corners[first] + corners[second]) * 0.5;
    mesh.beam(to_3d(middle(0, 1), top), to_3d(middle(3, 2), top), MULLION_HALF_WIDTH, MULLION_COLOR);
    mesh.beam(to_3d(middle(0, 3), top), to_3d(middle(1, 2), top), MULLION_HALF_WIDTH, MULLION_COLOR);
}
