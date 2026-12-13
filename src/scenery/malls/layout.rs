//! A plan placed on its footprint: the frame and the grid, what each cell is on each storey, the
//! height of the ground floor, and clipping of cells and walls to the footprint.

use super::plan::{Plan, UnitKind};
use super::{CELL, ROOF};
use crate::geometry;
use crate::scenery::shapes::{clip_half_plane, Frame as FootprintFrame};
use crate::terrain;
use crate::world::indoor::{CellGrid, Frame};
use macroquad::math::Vec2;

/// What a cell is on one storey.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Cell {
    /// not part of the building
    Outside,
    /// part of the building, but closed to visitors
    Closed,
    /// the mall's public floor (under a skylight if `skylit`)
    Public { skylit: bool },
    /// open down to the storey below
    Void,
    /// the unit with this index in the plan
    Unit(usize),
    /// on the upper storey: there is none here (the ground floor's roof is)
    NoStorey,
}

impl Cell {
    /// Cells visitors walk through: the mall and the food court.
    pub fn is_public(self, plan: &Plan) -> bool {
        match self {
            Cell::Public { .. } => true,
            Cell::Unit(index) => plan.units[index].kind == UnitKind::FoodCourt,
            _ => false,
        }
    }

    /// Cells with a floor that can be seen or walked on.
    pub fn has_floor(self) -> bool {
        matches!(self, Cell::Public { .. } | Cell::Unit(_))
    }
}

/// Corners of a footprint that stand at most this far off the line between their neighbours are
/// dropped (OSM draws long walls in short pieces), m.
const STRAIGHT_TOLERANCE: f32 = 0.6;

/// A ring with the corners that barely bend it dropped (none, if that would leave too few).
fn straighten(ring: Vec<Vec2>) -> Vec<Vec2> {
    let mut ring = ring;
    loop {
        let count = ring.len();
        if count <= 4 {
            return ring;
        }
        let bend = |index: usize| {
            let (previous, corner, next) = (ring[(index + count - 1) % count], ring[index], ring[(index + 1) % count]);
            geometry::closest_point_on_segment(corner, previous, next).0.distance(corner)
        };
        let Some((flattest, offset)) = (0..count).map(|index| (index, bend(index))).min_by(|(_, offset_a), (_, offset_b)| offset_a.total_cmp(offset_b)) else { return ring };
        if offset > STRAIGHT_TOLERANCE {
            return ring;
        }
        ring.remove(flattest);
    }
}

/// The ground floor stands this far above the highest ground under the building, m.
const FLOOR_ABOVE_GROUND: f32 = 0.3;
/// The ground is sampled this far apart under the building for its highest point, m.
const GROUND_SAMPLE_SPACING: f32 = 4.0;

/// A plan on its footprint.
pub struct Layout<'a> {
    pub plan: &'a Plan,
    pub grid: CellGrid,
    /// the footprint: one or more CCW polygons
    pub polygons: Vec<Vec<Vec2>>,
    /// which of them is the glazed link between two others
    pub link_index: Option<usize>,
    /// per storey, per cell
    cells: [Vec<Cell>; 2],
    /// height of the ground floor, m (absolute)
    pub base: f32,
}

impl<'a> Layout<'a> {
    /// The plan on the footprint `polygons` (the first one sets the frame; a link between the
    /// first two is added if the plan has one).
    pub fn new(plan: &'a Plan, polygons: Vec<Vec<Vec2>>) -> Layout<'a> {
        let footprint = FootprintFrame::of(&polygons[0]);
        let mut polygons: Vec<Vec<Vec2>> = polygons.into_iter().map(straighten).collect();
        let frame = Frame { centre: footprint.centre, axis: footprint.axis, across: footprint.across };
        let mut link_index = None;
        if let (Some((along, start, end)), true) = (plan.link, polygons.len() >= 2)
            && let Some(link) = link_polygon(&frame, &polygons[0], &polygons[1], along, start, end)
        {
            link_index = Some(polygons.len());
            polygons.push(link);
        }
        let rows = plan.storeys[0].len();
        let columns = plan.storeys[0].iter().map(|row| row.chars().count()).max().unwrap_or(0);
        let grid = CellGrid { frame, origin: Vec2::new(plan.origin.0, plan.origin.1), cell: CELL, columns, rows };
        let mut layout = Layout { plan, grid, polygons, link_index, cells: [Vec::new(), Vec::new()], base: 0.0 };
        let cells = [0, 1].map(|storey| layout.parse(storey));
        layout.cells = cells;
        layout.base = layout.highest_ground() + FLOOR_ABOVE_GROUND;
        layout
    }

    /// Is the point inside the footprint?
    pub fn contains(&self, point: Vec2) -> bool {
        self.polygons.iter().any(|polygon| geometry::point_in_polygon(point, polygon))
    }

    /// The cells of one storey from the plan. Cells whose middle is outside the footprint but
    /// which reach into it take the kind of a neighbour inside (the mall's floor first), so that
    /// the rooms run up to the outer walls.
    fn parse(&self, storey: usize) -> Vec<Cell> {
        let plan = self.plan;
        let character = |column: usize, row: usize| plan.storeys[storey].get(row).and_then(|line| line.chars().nth(column)).unwrap_or(' ');
        let kind = |character: char| match character {
            '.' => Cell::Public { skylit: false },
            '*' => Cell::Public { skylit: true },
            'o' => Cell::Void,
            '#' => Cell::Closed,
            ' ' if storey == 0 => Cell::Closed,
            ' ' => Cell::NoStorey,
            id => plan.unit_index(id).map_or(Cell::Closed, Cell::Unit),
        };
        let (columns, rows) = (self.grid.columns, self.grid.rows);
        let inside: Vec<bool> = (0..rows).flat_map(|row| (0..columns).map(move |column| (column, row))).map(|(column, row)| self.contains(self.grid.point(column as f32 + 0.5, row as f32 + 0.5))).collect();
        let mut cells = vec![Cell::Outside; columns * rows];
        for row in 0..rows {
            for column in 0..columns {
                if inside[self.grid.index(column, row)] {
                    cells[self.grid.index(column, row)] = kind(character(column, row));
                }
            }
        }
        // cells reaching into the footprint from outside
        let mut filled = cells.clone();
        for row in 0..rows {
            for column in 0..columns {
                let index = self.grid.index(column, row);
                if inside[index] || self.clip_cell(column, row).is_empty() {
                    continue;
                }
                let neighbours = [(-1, 0), (1, 0), (0, -1), (0, 1)].into_iter().filter_map(|(step_column, step_row)| {
                    let (next_column, next_row) = (column as i64 + step_column, row as i64 + step_row);
                    (next_column >= 0 && next_row >= 0 && (next_column as usize) < columns && (next_row as usize) < rows).then(|| cells[self.grid.index(next_column as usize, next_row as usize)])
                });
                let neighbours: Vec<Cell> = neighbours.filter(|cell| *cell != Cell::Outside).collect();
                let pick = neighbours.iter().find(|cell| cell.is_public(plan)).or_else(|| neighbours.iter().find(|cell| matches!(cell, Cell::Unit(_)))).or(neighbours.first());
                filled[index] = pick.copied().unwrap_or(if storey == 0 { Cell::Closed } else { Cell::NoStorey });
            }
        }
        filled
    }

    /// What cell (column, row) is on `storey` (outside the grid: `Outside`).
    pub fn cell(&self, storey: usize, column: i64, row: i64) -> Cell {
        if column < 0 || row < 0 || column as usize >= self.grid.columns || row as usize >= self.grid.rows {
            return Cell::Outside;
        }
        self.cells[storey][self.grid.index(column as usize, row as usize)]
    }

    /// What the cell under `point` is on `storey`.
    pub fn cell_at(&self, storey: usize, point: Vec2) -> Cell {
        match self.grid.cell_at(point) {
            Some((column, row)) => self.cell(storey, column as i64, row as i64),
            None => Cell::Outside,
        }
    }

    /// The point `u` along and `v` across the frame.
    pub fn point(&self, u: f32, v: f32) -> Vec2 {
        self.grid.frame.point(u, v)
    }

    /// The corners of a cell, CCW.
    pub fn corners(&self, column: usize, row: usize) -> [Vec2; 4] {
        let (column, row) = (column as f32, row as f32);
        [self.grid.point(column, row), self.grid.point(column + 1.0, row), self.grid.point(column + 1.0, row + 1.0), self.grid.point(column, row + 1.0)]
    }

    /// The part of a cell inside the footprint, as CCW polygons (the whole cell if it lies inside).
    pub fn clip_cell(&self, column: usize, row: usize) -> Vec<Vec<Vec2>> {
        let corners = self.corners(column, row);
        let (low, high) = geometry::bounds(&corners);
        let mut pieces = Vec::new();
        for polygon in &self.polygons {
            let (polygon_low, polygon_high) = geometry::bounds(polygon);
            if polygon_high.cmplt(low).any() || polygon_low.cmpgt(high).any() {
                continue;
            }
            let corners_inside = corners.iter().all(|corner| geometry::point_in_polygon(*corner, polygon));
            let vertex_within = polygon.iter().any(|vertex| vertex.cmpgt(low).all() && vertex.cmplt(high).all());
            if corners_inside && !vertex_within {
                return vec![corners.to_vec()];
            }
            // the polygon cut by the cell's four sides
            let mut piece = polygon.clone();
            for index in 0..4 {
                let (start, end) = (corners[index], corners[(index + 1) % 4]);
                let outwards = crate::scenery::buildings::out_normal(start, end);
                piece = clip_half_plane(&piece, outwards, start.dot(outwards));
                if piece.len() < 3 {
                    break;
                }
            }
            if piece.len() >= 3 && geometry::signed_area(&piece) > 1e-3 {
                pieces.push(piece);
            }
        }
        pieces
    }

    /// The parts of the segment `start`-`end` inside the footprint.
    pub fn clip_segment(&self, start: Vec2, end: Vec2) -> Vec<(Vec2, Vec2)> {
        let mut cuts = vec![0.0, 1.0];
        let direction = end - start;
        for polygon in &self.polygons {
            for index in 0..polygon.len() {
                let (edge_start, edge_end) = (polygon[index], polygon[(index + 1) % polygon.len()]);
                let edge = edge_end - edge_start;
                let denominator = direction.perp_dot(edge);
                if denominator.abs() < 1e-9 {
                    continue;
                }
                let along = (edge_start - start).perp_dot(edge) / denominator;
                let along_edge = (edge_start - start).perp_dot(direction) / denominator;
                if along > 0.0 && along < 1.0 && (0.0..=1.0).contains(&along_edge) {
                    cuts.push(along);
                }
            }
        }
        cuts.sort_by(f32::total_cmp);
        cuts.windows(2)
            .filter(|pair| pair[1] - pair[0] > 1e-4 && self.contains(start + direction * ((pair[0] + pair[1]) * 0.5)))
            .map(|pair| (start + direction * pair[0], start + direction * pair[1]))
            .collect()
    }

    /// The height of the roof over a cell, above the ground floor.
    pub fn roof_height(&self, column: usize, row: usize) -> f32 {
        match self.cell(1, column as i64, row as i64) {
            Cell::NoStorey => self.plan.low_roof,
            _ => ROOF,
        }
    }

    /// Is the cell open to the sky through a skylight (over a void or a skylit floor)?
    pub fn skylight(&self, column: usize, row: usize) -> bool {
        self.skylight_at(column as i64, row as i64)
    }

    /// As `skylight`, for any cell (none off the grid).
    pub fn skylight_at(&self, column: i64, row: i64) -> bool {
        matches!(self.cell(1, column, row), Cell::Void | Cell::Public { skylit: true })
    }

    /// The highest ground under the footprint (its corners and a grid inside it).
    fn highest_ground(&self) -> f32 {
        let mut highest = f32::MIN;
        for polygon in &self.polygons {
            for vertex in polygon {
                highest = highest.max(terrain::height(*vertex));
            }
            let (low, high) = geometry::bounds(polygon);
            let mut y = low.y;
            while y < high.y {
                let mut x = low.x;
                while x < high.x {
                    let point = Vec2::new(x, y);
                    if geometry::point_in_polygon(point, polygon) {
                        highest = highest.max(terrain::height(point));
                    }
                    x += GROUND_SAMPLE_SPACING;
                }
                y += GROUND_SAMPLE_SPACING;
            }
        }
        highest
    }
}

/// The link between two footprints: across the frame from `start` to `end`, from the first
/// footprint's wall to the second's, looking for them from the middle `along` the axis. Its sides
/// lie on the two walls. CCW.
fn link_polygon(frame: &Frame, first: &[Vec2], second: &[Vec2], along: f32, start: f32, end: f32) -> Option<Vec<Vec2>> {
    // where a line along the axis at `across` leaves a polygon towards `side` (-1: back, 1: ahead)
    let wall = |polygon: &[Vec2], across: f32, side: f32| -> Option<Vec2> {
        let origin = frame.point(along, across);
        let direction = frame.axis * side;
        let mut nearest: Option<f32> = None;
        for index in 0..polygon.len() {
            let (edge_start, edge_end) = (polygon[index], polygon[(index + 1) % polygon.len()]);
            let edge = edge_end - edge_start;
            let denominator = direction.perp_dot(edge);
            if denominator.abs() < 1e-9 {
                continue;
            }
            let distance = (edge_start - origin).perp_dot(edge) / denominator;
            let along_edge = (edge_start - origin).perp_dot(direction) / denominator;
            if distance >= 0.0 && (0.0..=1.0).contains(&along_edge) && nearest.is_none_or(|nearest| distance < nearest) {
                nearest = Some(distance);
            }
        }
        nearest.map(|distance| origin + direction * distance)
    };
    let corners = [wall(first, start, -1.0)?, wall(second, start, 1.0)?, wall(second, end, 1.0)?, wall(first, end, -1.0)?];
    let mut ring = corners.to_vec();
    if geometry::signed_area(&ring) < 0.0 {
        ring.reverse();
    }
    Some(ring)
}
