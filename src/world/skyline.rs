//! The skyline raster: heights of the solid scenery, for aircraft.

use crate::geometry;
use crate::parallel;
use crate::render::MeshBuilder;
use crate::terrain::height;
use macroquad::math::{Vec2, Vec3};
use std::sync::atomic::{AtomicU8, Ordering};

/// Coarse height raster of the solid scenery (buildings, landmarks, structures with collision
/// walls): the top of the tallest geometry in each cell above the ground, in whole metres.
/// Aircraft that dip below it crash.
pub struct Skyline {
    origin: Vec2,
    columns: usize,
    rows: usize,
    /// height of the solid scenery per cell, row by row
    tops: Vec<u8>,
    /// tallest geometry of any kind (trees and lamps too) per block of BLOCK_CELLS x BLOCK_CELLS cells
    block_tops: Vec<u8>,
    block_columns: usize,
}

impl Skyline {
    const CELL_SIZE: f32 = 5.0;
    /// geometry lower than this (roads, kerbs, low fences) is ignored
    const MIN_TOP: f32 = 1.5;
    /// cells per block (8 x 5 m = 40 m)
    const BLOCK_CELLS: usize = 8;
    /// The raster reaches this far beyond the city's bounds, m.
    const MARGIN: f32 = 300.0;
    /// Triangles smaller than this (twice the area, m²) or narrower than a cell only count
    /// along their edges.
    const MIN_FILLED_DOUBLE_AREA: f32 = 2.0;
    /// Outside the raster, trees this tall are assumed, m.
    const OUTSIDE_TOP: u8 = 30;

    pub(super) fn new(min: Vec2, max: Vec2) -> Self {
        if min.x > max.x {
            return Skyline { origin: Vec2::ZERO, columns: 0, rows: 0, tops: Vec::new(), block_tops: Vec::new(), block_columns: 0 };
        }
        let origin = min - Vec2::splat(Self::MARGIN);
        let size = max + Vec2::splat(Self::MARGIN) - origin;
        let (columns, rows) = ((size.x / Self::CELL_SIZE).ceil() as usize + 1, (size.y / Self::CELL_SIZE).ceil() as usize + 1);
        let (block_columns, block_rows) = (columns.div_ceil(Self::BLOCK_CELLS), rows.div_ceil(Self::BLOCK_CELLS));
        Skyline { origin, columns, rows, tops: vec![0; columns * rows], block_tops: vec![0; block_columns * block_rows], block_columns }
    }

    fn cell(&self, point: Vec2) -> Option<usize> {
        let cell = (point - self.origin) / Self::CELL_SIZE;
        if cell.x < 0.0 || cell.y < 0.0 {
            return None;
        }
        let (column, row) = (cell.x as usize, cell.y as usize);
        (column < self.columns && row < self.rows).then_some(row * self.columns + column)
    }

    /// The centre of a cell.
    fn cell_centre(&self, column: usize, row: usize) -> Vec2 {
        self.origin + (Vec2::new(column as f32, row as f32) + 0.5) * Self::CELL_SIZE
    }

    /// Calls `visit` with the cell of every point along `start`-`end`, every half a cell.
    fn trace_line(&self, start: Vec2, end: Vec2, mut visit: impl FnMut(usize)) {
        let steps = (start.distance(end) / (Self::CELL_SIZE * 0.5)).ceil().max(1.0) as usize;
        for step in 0..=steps {
            if let Some(cell) = self.cell(start.lerp(end, step as f32 / steps as f32)) {
                visit(cell);
            }
        }
    }

    /// Rasterises the triangles of the meshes (on all cores), then sums up the blocks.
    pub(super) fn add_meshes(&mut self, meshes: &[&MeshBuilder]) {
        let tops: Vec<AtomicU8> = std::mem::take(&mut self.tops).into_iter().map(AtomicU8::new).collect();
        let this = &*self;
        parallel::map(meshes, |mesh| this.rasterise(mesh, &tops));
        self.tops = tops.into_iter().map(AtomicU8::into_inner).collect();
        for (index, top) in self.tops.iter().enumerate() {
            let block = (index / self.columns) / Self::BLOCK_CELLS * self.block_columns + (index % self.columns) / Self::BLOCK_CELLS;
            self.block_tops[block] = self.block_tops[block].max(*top);
        }
    }

    /// Rasterises the triangles of a mesh into `tops`: edges as lines (walls are vertical, so
    /// they are lines in plan) and the cells whose centres lie inside (roofs).
    fn rasterise(&self, mesh: &MeshBuilder, tops: &[AtomicU8]) {
        let raise = |cell: usize, top: u8| {
            tops[cell].fetch_max(top, Ordering::Relaxed);
        };
        for triangle in mesh.indices.as_chunks::<3>().0 {
            let corners = [triangle[0], triangle[1], triangle[2]].map(|index| Vec3::from(mesh.vertices[index as usize].position));
            // heights above the ground
            let highest = corners.iter().map(|corner| corner.y - height(Vec2::new(corner.x, corner.z))).fold(f32::MIN, f32::max);
            if highest < Self::MIN_TOP {
                continue;
            }
            let top = highest.ceil().min(255.0) as u8;
            let plan = corners.map(|corner| Vec2::new(corner.x, corner.z));
            for edge in 0..3 {
                self.trace_line(plan[edge], plan[(edge + 1) % 3], |cell| raise(cell, top));
            }
            let (low, high) = geometry::bounds(&plan);
            let double_area = (plan[1] - plan[0]).perp_dot(plan[2] - plan[0]);
            if double_area.abs() < Self::MIN_FILLED_DOUBLE_AREA || (high - low).max_element() < Self::CELL_SIZE {
                continue;
            }
            let (first_cell, last_cell) = ((low - self.origin) / Self::CELL_SIZE, (high - self.origin) / Self::CELL_SIZE);
            for row in (first_cell.y.floor().max(0.0) as usize)..=(last_cell.y.floor().max(0.0) as usize).min(self.rows.saturating_sub(1)) {
                for column in (first_cell.x.floor().max(0.0) as usize)..=(last_cell.x.floor().max(0.0) as usize).min(self.columns.saturating_sub(1)) {
                    let centre = self.cell_centre(column, row);
                    // inside: on the inner side of all three edges
                    let sides = [0, 1, 2].map(|corner| (plan[(corner + 1) % 3] - plan[corner]).perp_dot(centre - plan[corner]) * double_area.signum());
                    if sides.iter().all(|side| *side >= 0.0) {
                        raise(row * self.columns + column, top);
                    }
                }
            }
        }
    }

    /// Clears every cell that is not on a collision wall or inside a building footprint.
    pub(super) fn keep_solid(&mut self, walls: &[(Vec2, Vec2)], footprints: &[&[Vec2]]) {
        let mut solid = vec![false; self.tops.len()];
        for (start, end) in walls {
            self.trace_line(*start, *end, |cell| solid[cell] = true);
        }
        for footprint in footprints {
            let (low, high) = geometry::bounds(footprint);
            let (first_cell, last_cell) = (((low - self.origin) / Self::CELL_SIZE).max(Vec2::ZERO), ((high - self.origin) / Self::CELL_SIZE).max(Vec2::ZERO));
            for row in (first_cell.y as usize)..=(last_cell.y as usize).min(self.rows.saturating_sub(1)) {
                for column in (first_cell.x as usize)..=(last_cell.x as usize).min(self.columns.saturating_sub(1)) {
                    if geometry::point_in_polygon(self.cell_centre(column, row), footprint) {
                        solid[row * self.columns + column] = true;
                    }
                }
            }
        }
        for (top, solid) in self.tops.iter_mut().zip(solid) {
            if !solid {
                *top = 0;
            }
        }
    }

    /// Height above the ground of the tallest scenery of any kind (trees and lamps too) within
    /// about `radius` of `point`. Outside the raster, tall trees are assumed.
    pub fn tallest_near(&self, point: Vec2, radius: f32) -> f32 {
        if self.block_columns == 0 {
            return Self::OUTSIDE_TOP as f32;
        }
        let block_size = Self::CELL_SIZE * Self::BLOCK_CELLS as f32;
        let block_rows = self.block_tops.len() / self.block_columns;
        let (first_block, last_block) = (((point - radius - self.origin) / block_size).floor(), ((point + radius - self.origin) / block_size).floor());
        let mut tallest = 0u8;
        for row in first_block.y as i64..=last_block.y as i64 {
            for column in first_block.x as i64..=last_block.x as i64 {
                let outside = column < 0 || row < 0 || column >= self.block_columns as i64 || row >= block_rows as i64;
                tallest = tallest.max(if outside { Self::OUTSIDE_TOP } else { self.block_tops[row as usize * self.block_columns + column as usize] });
            }
        }
        tallest as f32
    }

    /// Height of the solid scenery above the ground at `point` (0 outside the raster).
    pub fn height_at(&self, point: Vec2) -> f32 {
        self.cell(point).map(|cell| self.tops[cell] as f32).unwrap_or(0.0)
    }
}
