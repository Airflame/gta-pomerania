//! The lie of the land: a height grid built from the elevation tiles in `assets/koszalin_dem.bin`
//! (see `tools/dem`), lakes levelled, building pads graded flat, the sea at zero, the beds of the
//! lakes and the sea under them, and the ground mesh drawn from it.
//!
//! Everything is built on top of `height`: ground layers (land use, roads, water) are draped over
//! it vertex by vertex, objects stand on it (see `render::Placement`), and road and rail elevations
//! (`elevation`) are offsets above it. Over still water `height` is the level of its surface (the
//! sea's at 0); the ground under the water is `bed`, which the ground mesh follows. Without the
//! file the world is flat at height 0.
//!
//! The grid is triangulated (each cell split along its main diagonal) and `height` interpolates
//! on those triangles. Ground layers are cut along the same triangles (`conform`), so they lie
//! exactly on the ground mesh, a constant step above it.
//!
//! - `dem`: reading the elevation file
//! - `levelling`: softening the survey, levelling the lakes and the building pads
//! - `bed`: how deep the lakes and the sea are, and the water map the renderer reads
//! - `conform`: cutting ground layers along the grid's triangles
//! - `ground`: the ground mesh, detailed a region at a time and coarse elsewhere

mod bed;
mod conform;
mod dem;
mod ground;
mod levelling;
#[cfg(test)]
mod tests;

pub use bed::{WaterMap, WATER_MAP_DEPTH_RANGE};
pub use conform::conform;
pub use ground::{coarse_ground, detailed_ground, grid_bounds, GROUND_SINK, GROUND_UV};

use crate::osm::{self, MapData};
use crate::parallel;
use bed::WaterBody;
use dem::Dem;
use levelling::{blur, is_still_water, level_lake, level_pad, raster_triangle};
use macroquad::math::Vec2;
use std::sync::OnceLock;

/// Grid spacing (m); the source data is about 22 m.
const CELL_SIZE: f32 = 20.0;
/// Land is kept at least this high (a hair above the sea, which is drawn at `water::SEA_LEVEL`).
const MIN_LAND_HEIGHT: f32 = 0.3;
/// Passes of the blur that softens the survey's noise.
const BLUR_PASSES: usize = 2;
/// Lakes are levelled at a low point of their shore: this percentile of its heights.
const LAKE_LEVEL_PERCENTILE: usize = 20;
/// The highest point is kept per block of this many cells across (for `highest_near`).
const BLOCK_CELLS: usize = 8;
/// Pads are graded flat this far around their footprint (so that no slope reaches under it), m.
const PAD_MARGIN: f32 = 1.5 * CELL_SIZE;

pub struct Terrain {
    origin: Vec2,
    columns: usize,
    rows: usize,
    /// heights of the grid points, row by row: the ground, or the level of still water
    heights: Vec<f32>,
    /// how deep still water is over each grid point (0 on land), m
    depths: Vec<f32>,
    /// 1 at the grid points in the sea, 0 elsewhere
    sea: Vec<f32>,
    /// highest point per block of `BLOCK_CELLS` x `BLOCK_CELLS` cells
    block_highest: Vec<f32>,
    block_columns: usize,
}

static TERRAIN: OnceLock<Terrain> = OnceLock::new();

/// Ground height at `point` (world x, z), metres above sea level; over a lake or the sea, the
/// level of its water.
pub fn height(point: Vec2) -> f32 {
    TERRAIN.get().map(|terrain| terrain.height_at(point)).unwrap_or(0.0)
}

/// Height of the ground under still water at `point` (the same as `height` on land).
pub fn bed(point: Vec2) -> f32 {
    TERRAIN.get().map(|terrain| terrain.height_at(point) - terrain.interpolate(&terrain.depths, point)).unwrap_or(0.0)
}

/// How far below `height` the ground is drawn at `point`, m (negative): under still water down
/// on its bed. What stands in the water (piles, posts) reaches down this far.
pub fn drawn_ground_below(point: Vec2) -> f32 {
    bed(point) - height(point) - GROUND_SINK
}

/// How deep still water (a lake, a pond or the sea) is at `point`, measured from its level
/// (`height`) down to the `bed`; 0 on land.
pub fn water_depth(point: Vec2) -> f32 {
    TERRAIN.get().map(|terrain| terrain.interpolate(&terrain.depths, point)).unwrap_or(0.0)
}

/// The level of the still water at `point` (`height` at the grid points around it that lie in a
/// lake or the sea), or None away from the water. Near the shore it is the water's level even
/// where `height` already rises up the bank.
pub fn water_level(point: Vec2) -> Option<f32> {
    let terrain = TERRAIN.get()?;
    let cell = ((point - terrain.origin) / CELL_SIZE).floor();
    if cell.x < 0.0 || cell.y < 0.0 || cell.x >= (terrain.columns - 1) as f32 || cell.y >= (terrain.rows - 1) as f32 {
        return None;
    }
    let index = cell.y as usize * terrain.columns + cell.x as usize;
    [index, index + 1, index + terrain.columns, index + terrain.columns + 1]
        .into_iter()
        .filter(|&corner| terrain.depths[corner] > 0.0)
        .map(|corner| terrain.heights[corner])
        .reduce(f32::max)
}

/// Is `point` in the sea (rather than on land or in a lake)?
pub fn in_sea(point: Vec2) -> bool {
    /// The share of sea among the grid points around, above which a point counts as in it.
    const SEA_SHARE: f32 = 0.5;
    TERRAIN.get().is_some_and(|terrain| terrain.interpolate(&terrain.sea, point) > SEA_SHARE)
}

/// Highest ground within about `radius` of `point`.
pub fn highest_near(point: Vec2, radius: f32) -> f32 {
    let Some(terrain) = TERRAIN.get() else { return 0.0 };
    let block_size = CELL_SIZE * BLOCK_CELLS as f32;
    let block_rows = terrain.block_highest.len() / terrain.block_columns.max(1);
    let first_block = ((point - radius - terrain.origin) / block_size).floor();
    let last_block = ((point + radius - terrain.origin) / block_size).floor();
    let mut highest = f32::MIN;
    for row in (first_block.y.max(0.0) as usize)..=(last_block.y.max(0.0) as usize).min(block_rows.saturating_sub(1)) {
        for column in (first_block.x.max(0.0) as usize)..=(last_block.x.max(0.0) as usize).min(terrain.block_columns.saturating_sub(1)) {
            highest = highest.max(terrain.block_highest[row * terrain.block_columns + column]);
        }
    }
    if highest == f32::MIN { terrain.height_at(point) } else { highest }
}

/// The water map for the renderer (see `WaterMap`), if the terrain is loaded.
pub fn water_map() -> Option<WaterMap> {
    TERRAIN.get().map(WaterMap::of)
}

impl Terrain {
    fn height_at(&self, point: Vec2) -> f32 {
        self.interpolate(&self.heights, point)
    }

    /// A value given at the grid points (`values`, row by row), interpolated at `point`.
    fn interpolate(&self, values: &[f32], point: Vec2) -> f32 {
        let cell = (point - self.origin) / CELL_SIZE;
        // (just inside the last cell, so that its far corners exist)
        let column_position = cell.x.clamp(0.0, (self.columns - 1) as f32 - 1e-3);
        let row_position = cell.y.clamp(0.0, (self.rows - 1) as f32 - 1e-3);
        let (column, row) = (column_position as usize, row_position as usize);
        let (across, down) = (column_position - column as f32, row_position - row as f32);
        let index = row * self.columns + column;
        let top_left = values[index];
        let top_right = values[index + 1];
        let bottom_left = values[index + self.columns];
        let bottom_right = values[index + self.columns + 1];
        // triangles (top left, top right, bottom right) and (top left, bottom right, bottom left)
        if across >= down {
            top_left + (top_right - top_left) * across + (bottom_right - top_right) * down
        } else {
            top_left + (bottom_right - bottom_left) * across + (bottom_left - top_left) * down
        }
    }

    /// World position of a grid point.
    fn grid_point(&self, column: usize, row: usize) -> Vec2 {
        self.origin + Vec2::new(column as f32, row as f32) * CELL_SIZE
    }

    /// The range of grid points (columns, rows) inside the box `low`..`high`, or None if it lies
    /// off the grid.
    fn grid_points_within(&self, low: Vec2, high: Vec2) -> Option<((usize, usize), (usize, usize))> {
        let first_column = ((low.x - self.origin.x) / CELL_SIZE).ceil().max(0.0) as usize;
        let first_row = ((low.y - self.origin.y) / CELL_SIZE).ceil().max(0.0) as usize;
        let last_column = ((high.x - self.origin.x) / CELL_SIZE).floor().min((self.columns - 1) as f32);
        let last_row = ((high.y - self.origin.y) / CELL_SIZE).floor().min((self.rows - 1) as f32);
        if last_column < 0.0 || last_row < 0.0 {
            return None;
        }
        Some(((first_column, last_column as usize), (first_row, last_row as usize)))
    }
}

/// Loads the elevation file next to the map and sets up `height`. The sea (`sea` triangles)
/// is put at 0, every lake gets a level surface, and the ground under each of `pads` (the
/// footprints of large buildings standing on graded ground, each pad one or more footprints
/// levelled together) is made flat. Then the beds of the lakes and the sea are dug out under
/// their surfaces.
pub fn init(path: &str, data: &MapData, sea: &[[Vec2; 3]], pads: &[Vec<Vec<Vec2>>]) -> Result<(), String> {
    let dem = Dem::read(path)?;
    let (low, high) = dem.extent();
    let origin = (low / CELL_SIZE).floor() * CELL_SIZE;
    let columns = ((high.x - origin.x) / CELL_SIZE).ceil() as usize + 1;
    let rows = ((high.y - origin.y) / CELL_SIZE).ceil() as usize + 1;
    let row_heights = parallel::map_ranges(rows, |row_range| {
        row_range
            .flat_map(|row| (0..columns).map(move |column| origin + Vec2::new(column as f32, row as f32) * CELL_SIZE))
            .map(|point| {
                let (latitude, longitude) = osm::unproject(point);
                dem.sample(latitude, longitude)
            })
            .collect::<Vec<f32>>()
    });
    let mut heights = row_heights.concat();
    // soften the survey's noise (the radar data catches some roofs and treetops)
    for _ in 0..BLUR_PASSES {
        blur(&mut heights, columns, rows);
    }
    let point_count = columns * rows;
    let mut terrain = Terrain { origin, columns, rows, heights, depths: vec![0.0; point_count], sea: vec![0.0; point_count], block_highest: Vec::new(), block_columns: 0 };

    // the sea at 0, land a little above it
    let mut in_sea = vec![false; point_count];
    for triangle in sea {
        raster_triangle(&terrain, triangle, |index| in_sea[index] = true);
    }
    for (index, height) in terrain.heights.iter_mut().enumerate() {
        *height = if in_sea[index] { 0.0 } else { height.max(MIN_LAND_HEIGHT) };
    }

    // which body of still water covers each grid point: the sea, or a lake (levelled)
    let mut bodies = vec![WaterBody::SEA];
    let mut body_of: Vec<Option<u32>> = in_sea.iter().map(|&sea| sea.then_some(0)).collect();
    for lake in data.areas.iter().filter(|area| is_still_water(&area.tags)) {
        let covered = level_lake(&mut terrain, &lake.outer, &lake.holes);
        if !covered.is_empty() {
            let body = bodies.len() as u32;
            bodies.push(WaterBody::lake(&lake.outer));
            for index in covered {
                body_of[index] = Some(body);
            }
        }
    }
    for pad in pads {
        level_pad(&mut terrain, pad);
    }
    terrain.depths = bed::depths(columns, rows, &body_of, &bodies);
    terrain.sea = in_sea.iter().map(|&sea| sea as i32 as f32).collect();

    let block_columns = columns.div_ceil(BLOCK_CELLS);
    let block_rows = rows.div_ceil(BLOCK_CELLS);
    let mut block_highest = vec![f32::MIN; block_columns * block_rows];
    for row in 0..rows {
        for column in 0..columns {
            let highest = &mut block_highest[(row / BLOCK_CELLS) * block_columns + column / BLOCK_CELLS];
            *highest = highest.max(terrain.heights[row * columns + column]);
        }
    }
    terrain.block_highest = block_highest;
    terrain.block_columns = block_columns;
    let (lowest, highest) = terrain.heights.iter().fold((f32::MAX, f32::MIN), |(lowest, highest), height| (lowest.min(*height), highest.max(*height)));
    let deepest = terrain.depths.iter().fold(0.0f32, |deepest, depth| deepest.max(*depth));
    println!("terrain {columns} x {rows} cells of {CELL_SIZE} m, {lowest:.0}..{highest:.0} m, water up to {deepest:.0} m deep");
    TERRAIN.set(terrain).map_err(|_| "terrain already loaded".to_string())
}
