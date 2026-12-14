//! Cutting ground layers along the terrain's triangles, so that a layer draped over the ground
//! lies exactly on it (see `conform`).

use super::{Terrain, CELL_SIZE, TERRAIN};
use macroquad::math::Vec2;

/// Cuts a triangle into convex pieces over each of which the ground is a single plane, and hands
/// them to `emit` (corners in the same winding). A layer draped over these pieces, each corner at
/// `height` plus a constant, lies exactly on the ground: flat pieces spanning several cells would
/// bridge its folds, floating above the valleys and sinking into the ridges.
pub fn conform(triangle: [Vec2; 3], emit: &mut dyn FnMut(&[Vec2])) {
    match TERRAIN.get() {
        Some(terrain) => terrain.conform(triangle, emit, 0),
        None => emit(&triangle),
    }
}

/// How far the ground may bend under a piece left whole (m).
const PLANAR_TOLERANCE: f32 = 0.02;
/// Triangles larger than this many cells across are halved (so that their flat parts can stay
/// whole), at most this many times.
const LARGE_TRIANGLE_CELLS: f32 = 6.0;
const MAX_HALVINGS: u32 = 16;
/// Pieces smaller than this (twice the area, m²) are dropped.
const MIN_PIECE_AREA: f32 = 1e-4;
/// Checking more grid points than this under a triangle is not worth it: it is cut instead.
const MAX_GRID_POINTS_CHECKED: usize = 4096;

impl Terrain {
    pub(super) fn conform(&self, triangle: [Vec2; 3], emit: &mut dyn FnMut(&[Vec2]), halvings: u32) {
        if self.planar_under(&triangle) {
            emit(&triangle);
            return;
        }
        let (low, high) = (triangle[0].min(triangle[1]).min(triangle[2]), triangle[0].max(triangle[1]).max(triangle[2]));
        if halvings < MAX_HALVINGS && (high - low).max_element() > LARGE_TRIANGLE_CELLS * CELL_SIZE {
            // large: halve along the longest edge, so the flat parts can stay whole
            let edge_length = |corner: usize| triangle[corner].distance_squared(triangle[(corner + 1) % 3]);
            let longest = (0..3).max_by(|&first, &second| edge_length(first).total_cmp(&edge_length(second))).unwrap_or(0);
            let (start, end, opposite) = (triangle[longest], triangle[(longest + 1) % 3], triangle[(longest + 2) % 3]);
            let middle = (start + end) * 0.5;
            self.conform([start, middle, opposite], emit, halvings + 1);
            self.conform([middle, end, opposite], emit, halvings + 1);
            return;
        }
        // cut along the grid lines and the cells' diagonals (x - z = const in cell units)
        let cut_lines: [fn(Vec2) -> f32; 3] = [|point| point.x, |point| point.y, |point| point.x - point.y];
        let mut pieces = vec![triangle.iter().map(|corner| (*corner - self.origin) / CELL_SIZE).collect::<Vec<_>>()];
        for level_of in cut_lines {
            let mut cut_pieces = Vec::with_capacity(pieces.len() * 2);
            for piece in pieces {
                slice(piece, level_of, &mut cut_pieces);
            }
            pieces = cut_pieces;
        }
        let mut world_piece = Vec::with_capacity(8);
        for piece in pieces {
            // twice the area (m²), taken about a corner: with world coordinates in the
            // thousands the products would lose whole square metres and drop real pieces
            let first = piece[0];
            let area: f32 = piece.windows(2).skip(1).map(|edge| (edge[0] - first).perp_dot(edge[1] - first)).sum::<f32>() * CELL_SIZE * CELL_SIZE;
            if area.abs() > MIN_PIECE_AREA {
                world_piece.clear();
                world_piece.extend(piece.iter().map(|corner| *corner * CELL_SIZE + self.origin));
                emit(&world_piece);
            }
        }
    }

    /// Is the ground under (and around) the triangle one plane through its corners?
    fn planar_under(&self, triangle: &[Vec2; 3]) -> bool {
        let corner_heights = triangle.map(|corner| self.height_at(corner));
        let (first_edge, second_edge) = (triangle[1] - triangle[0], triangle[2] - triangle[0]);
        let determinant = first_edge.perp_dot(second_edge);
        if determinant.abs() < 1e-6 {
            return true; // degenerate: nothing to show
        }
        // the gradient with gradient . first_edge = rise along it, and the same for the second
        let (first_rise, second_rise) = (corner_heights[1] - corner_heights[0], corner_heights[2] - corner_heights[0]);
        let gradient = Vec2::new(first_rise * second_edge.y - second_rise * first_edge.y, first_edge.x * second_rise - second_edge.x * first_rise) / determinant;
        let (low, high) = (triangle[0].min(triangle[1]).min(triangle[2]), triangle[0].max(triangle[1]).max(triangle[2]));
        let (first_cell, last_cell) = (((low - self.origin) / CELL_SIZE).floor(), ((high - self.origin) / CELL_SIZE).ceil());
        let (first_column, first_row) = (first_cell.x.max(0.0) as usize, first_cell.y.max(0.0) as usize);
        let (last_column, last_row) = ((last_cell.x.max(0.0) as usize).min(self.columns - 1), (last_cell.y.max(0.0) as usize).min(self.rows - 1));
        let column_count = last_column + 1 - first_column.min(last_column + 1);
        let row_count = last_row + 1 - first_row.min(last_row + 1);
        if column_count * row_count > MAX_GRID_POINTS_CHECKED {
            return false;
        }
        for row in first_row..=last_row {
            for column in first_column..=last_column {
                let point = self.grid_point(column, row);
                let plane_height = corner_heights[0] + gradient.dot(point - triangle[0]);
                if (self.heights[row * self.columns + column] - plane_height).abs() > PLANAR_TOLERANCE {
                    return false;
                }
            }
        }
        true
    }
}

/// Cuts a convex polygon along every integer level of `level_of` it spans.
fn slice(polygon: Vec<Vec2>, level_of: fn(Vec2) -> f32, pieces: &mut Vec<Vec<Vec2>>) {
    let (mut lowest, mut highest) = (f32::MAX, f32::MIN);
    for corner in &polygon {
        lowest = lowest.min(level_of(*corner));
        highest = highest.max(level_of(*corner));
    }
    let (first_cut, last_cut) = (lowest.floor() as i64 + 1, highest.ceil() as i64 - 1);
    let mut rest = polygon;
    for cut in first_cut..=last_cut {
        let cut = cut as f32;
        let (mut below, mut above) = (Vec::with_capacity(rest.len() + 1), Vec::with_capacity(rest.len() + 1));
        for edge in 0..rest.len() {
            let (start, end) = (rest[edge], rest[(edge + 1) % rest.len()]);
            let (start_level, end_level) = (level_of(start) - cut, level_of(end) - cut);
            if start_level <= 0.0 {
                below.push(start);
            }
            if start_level >= 0.0 {
                above.push(start);
            }
            if (start_level < 0.0 && end_level > 0.0) || (start_level > 0.0 && end_level < 0.0) {
                let crossing = start.lerp(end, start_level / (start_level - end_level));
                below.push(crossing);
                above.push(crossing);
            }
        }
        if below.len() >= 3 {
            pieces.push(below);
        }
        rest = above;
        if rest.len() < 3 {
            return;
        }
    }
    pieces.push(rest);
}
