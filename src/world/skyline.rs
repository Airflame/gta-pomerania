//! The skyline raster: heights of the solid scenery, for aircraft. Each region adds its part as it
//! is built (see `streaming`): a `SkylinePatch` rasterised from its meshes, merged into the
//! `Skyline`, which keeps the raster in tiles, one per region.

use super::chunks::{region_bounds, RegionKey, REGION_SIZE};
use crate::geometry;
use crate::parallel;
use crate::render::MeshBuilder;
use crate::terrain::height;
use macroquad::math::{Vec2, Vec3};
use std::collections::HashMap;
use std::sync::atomic::{AtomicU8, Ordering};

/// Side of a raster cell, m.
const CELL_SIZE: f32 = 5.0;
/// geometry lower than this (roads, kerbs, low fences) is ignored
const MIN_TOP: f32 = 1.5;
/// cells per block (8 x 5 m = 40 m)
const BLOCK_CELLS: usize = 8;
/// A region's patch reaches this far beyond the region (what its chunks hold may reach over its
/// edges), m: a whole number of blocks.
const PATCH_MARGIN: f32 = 160.0;
/// Triangles smaller than this (twice the area, m²) or narrower than a cell only count along
/// their edges.
const MIN_FILLED_DOUBLE_AREA: f32 = 2.0;
/// Where no region has been built yet, trees this tall are assumed, m.
const OUTSIDE_TOP: u8 = 30;

/// Cells and blocks across a tile (a region).
const TILE_CELLS: usize = (REGION_SIZE / CELL_SIZE) as usize;
const TILE_BLOCKS: usize = TILE_CELLS / BLOCK_CELLS;

/// One region's part of the raster.
struct Tile {
    /// height of the solid scenery per cell, row by row
    tops: Vec<u8>,
    /// tallest geometry of any kind (trees and lamps too) per block of BLOCK_CELLS x BLOCK_CELLS cells
    block_tops: Vec<u8>,
}

impl Tile {
    fn new() -> Tile {
        Tile { tops: vec![0; TILE_CELLS * TILE_CELLS], block_tops: vec![0; TILE_BLOCKS * TILE_BLOCKS] }
    }
}

/// Coarse height raster of the solid scenery (buildings, landmarks, structures with collision
/// walls): the top of the tallest geometry in each cell above the ground, in whole metres.
/// Aircraft that dip below it crash.
#[derive(Default)]
pub struct Skyline {
    tiles: HashMap<RegionKey, Tile>,
}

/// The tile and the index in it of the cell (or block) at global `column`, `row` of a raster
/// whose tiles are `size` cells across.
fn tile_cell(column: i64, row: i64, size: usize) -> (RegionKey, usize) {
    let size = size as i64;
    let key = (column.div_euclid(size) as i32, row.div_euclid(size) as i32);
    (key, (row.rem_euclid(size) * size + column.rem_euclid(size)) as usize)
}

impl Skyline {
    /// Merges a region's patch in (the higher of the two in each cell).
    pub(super) fn add(&mut self, patch: &SkylinePatch) {
        // the patch's own region has been built, even if nothing in it stands tall
        self.tiles.entry(patch.region).or_insert_with(Tile::new);
        let first = (patch.origin / CELL_SIZE).round();
        for row in 0..patch.rows {
            for column in 0..patch.columns {
                let top = patch.tops[row * patch.columns + column];
                if top > 0 {
                    let (key, index) = tile_cell(first.x as i64 + column as i64, first.y as i64 + row as i64, TILE_CELLS);
                    let tile = self.tiles.entry(key).or_insert_with(Tile::new);
                    tile.tops[index] = tile.tops[index].max(top);
                }
            }
        }
        let first_block = (first / BLOCK_CELLS as f32).round();
        let block_rows = patch.block_tops.len() / patch.block_columns.max(1);
        for row in 0..block_rows {
            for column in 0..patch.block_columns {
                let top = patch.block_tops[row * patch.block_columns + column];
                if top > 0 {
                    let (key, index) = tile_cell(first_block.x as i64 + column as i64, first_block.y as i64 + row as i64, TILE_BLOCKS);
                    let tile = self.tiles.entry(key).or_insert_with(Tile::new);
                    tile.block_tops[index] = tile.block_tops[index].max(top);
                }
            }
        }
    }

    /// Height above the ground of the tallest scenery of any kind (trees and lamps too) within
    /// about `radius` of `point`. Where no region has been built, tall trees are assumed.
    pub fn tallest_near(&self, point: Vec2, radius: f32) -> f32 {
        let block_size = CELL_SIZE * BLOCK_CELLS as f32;
        let (first_block, last_block) = (((point - radius) / block_size).floor(), ((point + radius) / block_size).floor());
        let mut tallest = 0u8;
        for row in first_block.y as i64..=last_block.y as i64 {
            for column in first_block.x as i64..=last_block.x as i64 {
                let (key, index) = tile_cell(column, row, TILE_BLOCKS);
                tallest = tallest.max(self.tiles.get(&key).map_or(OUTSIDE_TOP, |tile| tile.block_tops[index]));
            }
        }
        tallest as f32
    }

    /// Height of the solid scenery above the ground at `point` (0 where no region has been built).
    pub fn height_at(&self, point: Vec2) -> f32 {
        let cell = (point / CELL_SIZE).floor();
        let (key, index) = tile_cell(cell.x as i64, cell.y as i64, TILE_CELLS);
        self.tiles.get(&key).map_or(0.0, |tile| tile.tops[index] as f32)
    }
}

/// The skyline of one region's meshes, over the region and a margin around it.
pub(super) struct SkylinePatch {
    region: RegionKey,
    origin: Vec2,
    columns: usize,
    rows: usize,
    /// height of the solid scenery per cell, row by row
    tops: Vec<u8>,
    /// tallest geometry of any kind per block of BLOCK_CELLS x BLOCK_CELLS cells
    block_tops: Vec<u8>,
    block_columns: usize,
}

impl SkylinePatch {
    /// An empty patch for region `key`.
    pub(super) fn new(key: RegionKey) -> Self {
        let (low, high) = region_bounds(key);
        let origin = low - Vec2::splat(PATCH_MARGIN);
        let size = high + Vec2::splat(PATCH_MARGIN) - origin;
        let (columns, rows) = ((size.x / CELL_SIZE).round() as usize, (size.y / CELL_SIZE).round() as usize);
        let (block_columns, block_rows) = (columns.div_ceil(BLOCK_CELLS), rows.div_ceil(BLOCK_CELLS));
        SkylinePatch { region: key, origin, columns, rows, tops: vec![0; columns * rows], block_tops: vec![0; block_columns * block_rows], block_columns }
    }

    /// The box the patch covers.
    pub(super) fn bounds(&self) -> (Vec2, Vec2) {
        (self.origin, self.origin + Vec2::new(self.columns as f32, self.rows as f32) * CELL_SIZE)
    }

    fn cell(&self, point: Vec2) -> Option<usize> {
        let cell = (point - self.origin) / CELL_SIZE;
        if cell.x < 0.0 || cell.y < 0.0 {
            return None;
        }
        let (column, row) = (cell.x as usize, cell.y as usize);
        (column < self.columns && row < self.rows).then_some(row * self.columns + column)
    }

    fn cell_centre(&self, column: usize, row: usize) -> Vec2 {
        self.origin + (Vec2::new(column as f32, row as f32) + 0.5) * CELL_SIZE
    }

    /// Calls `visit` with the cell of every point along `start`-`end`, every half a cell.
    fn trace_line(&self, start: Vec2, end: Vec2, mut visit: impl FnMut(usize)) {
        let steps = (start.distance(end) / (CELL_SIZE * 0.5)).ceil().max(1.0) as usize;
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
            let block = (index / self.columns) / BLOCK_CELLS * self.block_columns + (index % self.columns) / BLOCK_CELLS;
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
            if highest < MIN_TOP {
                continue;
            }
            let top = highest.ceil().min(255.0) as u8;
            let plan = corners.map(|corner| Vec2::new(corner.x, corner.z));
            for edge in 0..3 {
                self.trace_line(plan[edge], plan[(edge + 1) % 3], |cell| raise(cell, top));
            }
            let (low, high) = geometry::bounds(&plan);
            let double_area = (plan[1] - plan[0]).perp_dot(plan[2] - plan[0]);
            if double_area.abs() < MIN_FILLED_DOUBLE_AREA || (high - low).max_element() < CELL_SIZE {
                continue;
            }
            let (first_cell, last_cell) = ((low - self.origin) / CELL_SIZE, (high - self.origin) / CELL_SIZE);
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
            let (first_cell, last_cell) = (((low - self.origin) / CELL_SIZE).max(Vec2::ZERO), ((high - self.origin) / CELL_SIZE).max(Vec2::ZERO));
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
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A tower rasterised into the patch of one region shows in the skyline, also where the
    /// patch reaches into the next region (west of the origin, where tile indices wrap).
    #[test]
    fn patches_merge_into_tiles() {
        let mut skyline = Skyline::default();
        assert_eq!(skyline.height_at(Vec2::new(-3.0, 4.0)), 0.0);
        assert_eq!(skyline.tallest_near(Vec2::new(-3.0, 4.0), 10.0), OUTSIDE_TOP as f32);
        let mut patch = SkylinePatch::new((0, 0));
        let mut tower = MeshBuilder::new();
        tower.cuboid(Vec3::new(-12.0, 0.0, 2.0), Vec3::new(8.0, 40.0, 22.0), [1, 2, 3], false);
        patch.add_meshes(&[&tower]);
        let footprint = [Vec2::new(-12.0, 2.0), Vec2::new(8.0, 2.0), Vec2::new(8.0, 22.0), Vec2::new(-12.0, 22.0)];
        patch.keep_solid(&[], &[&footprint]);
        skyline.add(&patch);
        assert_eq!(skyline.height_at(Vec2::new(-3.0, 10.0)), 40.0);
        assert_eq!(skyline.height_at(Vec2::new(3.0, 10.0)), 40.0);
        assert_eq!(skyline.height_at(Vec2::new(30.0, 10.0)), 0.0);
        assert_eq!(skyline.tallest_near(Vec2::new(-3.0, 10.0), 1.0), 40.0);
        assert_eq!(skyline.tallest_near(Vec2::new(600.0, 600.0), 1.0), 0.0);
    }
}
