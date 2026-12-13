//! The lie of the land: a height grid built from the elevation tiles in `assets/koszalin_dem.bin`
//! (see `tools/dem`), lakes levelled, building pads graded flat, the sea at zero, and the ground
//! mesh drawn from it.
//!
//! Everything is built on top of `height`: ground layers (land use, roads, water) are draped over
//! it vertex by vertex, objects stand on it (see `render::Placement`), and road and rail elevations
//! (`elevation`) are offsets above it. Without the file the world is flat at height 0.
//!
//! The grid is triangulated (each cell split along its main diagonal) and `height` interpolates
//! on those triangles. Ground layers are cut along the same triangles (`conform`), so they lie
//! exactly on the ground mesh, a constant step above it.

use crate::osm::{self, MapData};
use crate::render::{shade, GpuMesh, MeshBuilder, Renderer, MATERIAL_TINT};
use crate::{geometry, parallel};
use macroquad::math::{Vec2, Vec3};
use std::sync::OnceLock;

/// Grid spacing (m); the source data is about 22 m.
const CELL_SIZE: f32 = 20.0;
/// The ground mesh lies this far below `height`, so that the draped layers above it never dip
/// into it between their vertices.
pub const GROUND_SINK: f32 = 0.35;
/// Ground colour where no land use covers it.
const GROUND_COLOR: [u8; 3] = [96, 128, 92];
/// uv marker of draped ground layers (the shader adds tone variation to them, see `render`).
pub const GROUND_UV: [f32; 2] = [0.0, -1.25];
/// Land is kept at least this high (a hair above the sea, which is drawn at 0.19 m).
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
    /// heights of the grid points, row by row
    heights: Vec<f32>,
    /// highest point per block of `BLOCK_CELLS` x `BLOCK_CELLS` cells
    block_highest: Vec<f32>,
    block_columns: usize,
}

static TERRAIN: OnceLock<Terrain> = OnceLock::new();

/// Ground height at `point` (world x, z), metres above sea level.
pub fn height(point: Vec2) -> f32 {
    TERRAIN.get().map(|terrain| terrain.height_at(point)).unwrap_or(0.0)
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

impl Terrain {
    fn height_at(&self, point: Vec2) -> f32 {
        let cell = (point - self.origin) / CELL_SIZE;
        // (just inside the last cell, so that its far corners exist)
        let column_position = cell.x.clamp(0.0, (self.columns - 1) as f32 - 1e-3);
        let row_position = cell.y.clamp(0.0, (self.rows - 1) as f32 - 1e-3);
        let (column, row) = (column_position as usize, row_position as usize);
        let (across, down) = (column_position - column as f32, row_position - row as f32);
        let index = row * self.columns + column;
        let top_left = self.heights[index];
        let top_right = self.heights[index + 1];
        let bottom_left = self.heights[index + self.columns];
        let bottom_right = self.heights[index + self.columns + 1];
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

/// The elevation file as stored by `tools/dem`: `KDEM`, then u32 version, zoom, first pixel x
/// and y, width and height, then the heights as i16 decimetres, row by row (little endian).
const DEM_MAGIC: &[u8; 4] = b"KDEM";
const DEM_HEADER_BYTES: usize = 28;
const DEM_HEIGHT_UNIT: f32 = 0.1;
/// Web Mercator tiles are this many pixels across.
const TILE_PIXELS: f64 = 256.0;

/// The elevation tiles as stored by `tools/dem`: Web Mercator pixels at one zoom.
struct Dem {
    zoom: u32,
    first_pixel_x: f64,
    first_pixel_y: f64,
    columns: usize,
    rows: usize,
    heights: Vec<f32>,
}

impl Dem {
    fn read(path: &str) -> Result<Dem, String> {
        let bytes = std::fs::read(path).map_err(|error| format!("{path}: {error}"))?;
        if bytes.len() < DEM_HEADER_BYTES || &bytes[0..4] != DEM_MAGIC {
            return Err(format!("{path}: not an elevation file"));
        }
        // the header's u32 fields after the magic: 0 version, 1 zoom, 2 x, 3 y, 4 width, 5 height
        let field = |index: usize| {
            let start = DEM_MAGIC.len() + index * 4;
            u32::from_le_bytes([bytes[start], bytes[start + 1], bytes[start + 2], bytes[start + 3]])
        };
        let (zoom, first_pixel_x, first_pixel_y, columns, rows) = (field(1), field(2), field(3), field(4) as usize, field(5) as usize);
        let data_end = DEM_HEADER_BYTES + columns * rows * 2;
        if bytes.len() < data_end {
            return Err(format!("{path}: truncated"));
        }
        let heights = bytes[DEM_HEADER_BYTES..data_end].as_chunks::<2>().0.iter().map(|pair| i16::from_le_bytes(*pair) as f32 * DEM_HEIGHT_UNIT).collect();
        Ok(Dem { zoom, first_pixel_x: first_pixel_x as f64, first_pixel_y: first_pixel_y as f64, columns, rows, heights })
    }

    /// The size of the Web Mercator world in pixels at the file's zoom.
    fn world_pixels(&self) -> f64 {
        TILE_PIXELS * (1u64 << self.zoom) as f64
    }

    /// Position of a place in the grid of samples (fractional column and row).
    fn sample_position(&self, latitude: f64, longitude: f64) -> (f64, f64) {
        let world_pixels = self.world_pixels();
        let latitude_radians = latitude.to_radians();
        let x = (longitude + 180.0) / 360.0 * world_pixels;
        let y = (1.0 - (latitude_radians.tan() + 1.0 / latitude_radians.cos()).ln() / std::f64::consts::PI) / 2.0 * world_pixels;
        // sample (column, row) is the centre of pixel (first_pixel_x + column, first_pixel_y + row)
        (x - self.first_pixel_x - 0.5, y - self.first_pixel_y - 0.5)
    }

    /// The height at a place, interpolated between the samples.
    fn sample(&self, latitude: f64, longitude: f64) -> f32 {
        let (x, y) = self.sample_position(latitude, longitude);
        let x = x.clamp(0.0, (self.columns - 1) as f64 - 1e-6);
        let y = y.clamp(0.0, (self.rows - 1) as f64 - 1e-6);
        let (column, row) = (x as usize, y as usize);
        let (across, down) = ((x - column as f64) as f32, (y - row as f64) as f32);
        let index = row * self.columns + column;
        let top = self.heights[index] + (self.heights[index + 1] - self.heights[index]) * across;
        let bottom = self.heights[index + self.columns] + (self.heights[index + self.columns + 1] - self.heights[index + self.columns]) * across;
        top + (bottom - top) * down
    }

    /// World-space corners (min, max) of the covered area.
    fn extent(&self) -> (Vec2, Vec2) {
        let world_pixels = self.world_pixels();
        let longitude = |x: f64| x / world_pixels * 360.0 - 180.0;
        let latitude = |y: f64| (std::f64::consts::PI * (1.0 - 2.0 * y / world_pixels)).sinh().atan().to_degrees();
        let first_corner = osm::project(latitude(self.first_pixel_y), longitude(self.first_pixel_x));
        let last_corner = osm::project(latitude(self.first_pixel_y + self.rows as f64), longitude(self.first_pixel_x + self.columns as f64));
        (first_corner.min(last_corner), first_corner.max(last_corner))
    }
}

fn is_water(tags: &osm::Tags) -> bool {
    let tag = |key: &str| tags.get(key).map(|value| value.as_str());
    tag("natural") == Some("water") || matches!(tag("landuse"), Some("reservoir" | "basin")) || tag("waterway") == Some("riverbank")
}

/// Rivers and streams keep their slope (they are not levelled like lakes).
fn is_flowing_water(tags: &osm::Tags) -> bool {
    matches!(tags.get("water").map(|value| value.as_str()), Some("river" | "stream" | "canal" | "ditch" | "drain" | "stream_pool")) || tags.contains_key("waterway")
}

/// Loads the elevation file next to the map and sets up `height`. The sea (`sea` triangles)
/// is put at 0, every lake gets a level surface, and the ground under each of `pads` (the
/// footprints of large buildings standing on graded ground, each pad one or more footprints
/// levelled together) is made flat.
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
    let mut terrain = Terrain { origin, columns, rows, heights, block_highest: Vec::new(), block_columns: 0 };

    // the sea at 0, land a little above it
    let mut in_sea = vec![false; columns * rows];
    for triangle in sea {
        raster_triangle(&terrain, triangle, |index| in_sea[index] = true);
    }
    for (index, height) in terrain.heights.iter_mut().enumerate() {
        *height = if in_sea[index] { 0.0 } else { height.max(MIN_LAND_HEIGHT) };
    }

    for lake in data.areas.iter().filter(|area| is_water(&area.tags) && !is_flowing_water(&area.tags)) {
        level_lake(&mut terrain, &lake.outer, &lake.holes);
    }
    for pad in pads {
        level_pad(&mut terrain, pad);
    }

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
    println!("terrain {columns} x {rows} cells of {CELL_SIZE} m, {lowest:.0}..{highest:.0} m");
    TERRAIN.set(terrain).map_err(|_| "terrain already loaded".to_string())
}

/// Gives a lake or pond a level surface at a low point of its shore.
fn level_lake(terrain: &mut Terrain, outer: &[Vec2], holes: &[Vec<Vec2>]) {
    let outer = geometry::open_ring(outer);
    if outer.len() < 3 {
        return;
    }
    let mut shore: Vec<f32> = Vec::new();
    for index in 0..outer.len() {
        let (start, end) = (outer[index], outer[(index + 1) % outer.len()]);
        let steps = (start.distance(end) / CELL_SIZE).ceil().max(1.0) as usize;
        for step in 0..steps {
            shore.push(terrain.height_at(start.lerp(end, step as f32 / steps as f32)));
        }
    }
    shore.sort_by(|first, second| first.total_cmp(second));
    let level = shore[shore.len() * LAKE_LEVEL_PERCENTILE / 100];
    let holes: Vec<Vec<Vec2>> = holes.iter().map(|hole| geometry::open_ring(hole)).collect();
    let (low, high) = geometry::bounds(&outer);
    let Some(((first_column, last_column), (first_row, last_row))) = terrain.grid_points_within(low, high) else { return };
    for row in first_row..=last_row {
        for column in first_column..=last_column {
            let point = terrain.grid_point(column, row);
            let in_island = |point: Vec2| holes.iter().any(|hole| hole.len() >= 3 && geometry::point_in_polygon(point, hole));
            if geometry::point_in_polygon(point, &outer) && !in_island(point) {
                terrain.heights[row * terrain.columns + column] = level;
            }
        }
    }
}

/// Grades the ground under footprints flat, at the median height under them, out to
/// `PAD_MARGIN` beyond them.
fn level_pad(terrain: &mut Terrain, footprints: &[Vec<Vec2>]) {
    let footprints: Vec<Vec<Vec2>> = footprints.iter().map(|footprint| geometry::open_ring(footprint)).filter(|footprint| footprint.len() >= 3).collect();
    if footprints.is_empty() {
        return;
    }
    let (low, high) = geometry::bounds_of(footprints.iter().flatten().copied());
    let Some(((first_column, last_column), (first_row, last_row))) = terrain.grid_points_within(low - Vec2::splat(PAD_MARGIN), high + Vec2::splat(PAD_MARGIN)) else { return };
    let distance_to = |point: Vec2| {
        let to_footprint = |footprint: &Vec<Vec2>| {
            if geometry::point_in_polygon(point, footprint) {
                return 0.0;
            }
            (0..footprint.len()).map(|index| geometry::closest_point_on_segment(point, footprint[index], footprint[(index + 1) % footprint.len()]).0.distance(point)).fold(f32::MAX, f32::min)
        };
        footprints.iter().map(to_footprint).fold(f32::MAX, f32::min)
    };
    let mut under: Vec<(usize, f32)> = Vec::new();
    for row in first_row..=last_row {
        for column in first_column..=last_column {
            let distance = distance_to(terrain.grid_point(column, row));
            if distance <= PAD_MARGIN {
                under.push((row * terrain.columns + column, distance));
            }
        }
    }
    let mut heights: Vec<f32> = under.iter().filter(|(_, distance)| *distance == 0.0).map(|(index, _)| terrain.heights[*index]).collect();
    if heights.is_empty() {
        return;
    }
    heights.sort_by(|first, second| first.total_cmp(second));
    let level = heights[heights.len() / 2];
    for (index, _) in under {
        terrain.heights[index] = level;
    }
}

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
    fn conform(&self, triangle: [Vec2; 3], emit: &mut dyn FnMut(&[Vec2]), halvings: u32) {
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

/// One pass of a 3 x 3 binomial filter over a grid of `columns` x `rows` values.
fn blur(values: &mut [f32], columns: usize, rows: usize) {
    let mut horizontal = values.to_vec();
    for row in 0..rows {
        for column in 0..columns {
            let left = values[row * columns + column.saturating_sub(1)];
            let right = values[row * columns + (column + 1).min(columns - 1)];
            horizontal[row * columns + column] = (left + 2.0 * values[row * columns + column] + right) * 0.25;
        }
    }
    for row in 0..rows {
        for column in 0..columns {
            let up = horizontal[row.saturating_sub(1) * columns + column];
            let down = horizontal[(row + 1).min(rows - 1) * columns + column];
            values[row * columns + column] = (up + 2.0 * horizontal[row * columns + column] + down) * 0.25;
        }
    }
}

/// Calls `visit` with the index of every grid point inside the triangle.
fn raster_triangle(terrain: &Terrain, triangle: &[Vec2; 3], mut visit: impl FnMut(usize)) {
    let low = triangle[0].min(triangle[1]).min(triangle[2]);
    let high = triangle[0].max(triangle[1]).max(triangle[2]);
    let double_area = (triangle[1] - triangle[0]).perp_dot(triangle[2] - triangle[0]);
    if double_area.abs() < 1e-6 {
        return;
    }
    let Some(((first_column, last_column), (first_row, last_row))) = terrain.grid_points_within(low, high) else { return };
    for row in first_row..=last_row {
        for column in first_column..=last_column {
            let point = terrain.grid_point(column, row);
            // inside: on the inner side of all three edges
            let sides = [0, 1, 2].map(|corner| (triangle[(corner + 1) % 3] - triangle[corner]).perp_dot(point - triangle[corner]) * double_area.signum());
            if sides.iter().all(|side| *side >= 0.0) {
                visit(row * terrain.columns + column);
            }
        }
    }
}

// ---------------------------------------------------------------- ground mesh

/// The detailed ground is built in chunks of this many cells across.
const CHUNK_CELLS: usize = 16;
/// The coarse ground's cells are this many grid cells across, in blocks of this many cells.
const COARSE_CELLS: usize = 8;
/// Skirts hang this far down from the edges of the ground patches, m.
const SKIRT_DEPTH: f32 = 6.0;

/// The ground: the full grid (20 m) over `detail_low..detail_high` in chunks, and coarser cells
/// (160 m) around it reaching `reach` metres further, where heights continue from the grid's edge.
pub fn ground_meshes(renderer: &Renderer, detail_low: Vec2, detail_high: Vec2, reach: f32) -> Vec<GpuMesh> {
    let (origin, grid_columns, grid_rows) = match TERRAIN.get() {
        Some(terrain) => (terrain.origin, terrain.columns, terrain.rows),
        None => (Vec2::ZERO, 0, 0),
    };
    // detailed region in whole chunks, inside the grid
    let chunk_size = CELL_SIZE * CHUNK_CELLS as f32;
    let detail_low_snapped = ((detail_low - origin) / chunk_size).floor() * chunk_size + origin;
    let detail_high_snapped = ((detail_high - origin) / chunk_size).ceil() * chunk_size + origin;
    let grid_end = origin + Vec2::new((grid_columns.max(1) - 1) as f32, (grid_rows.max(1) - 1) as f32) * CELL_SIZE;
    let (detail_low_snapped, detail_high_snapped) =
        if grid_columns > 0 { (detail_low_snapped.max(origin), detail_high_snapped.min(grid_end)) } else { (Vec2::ZERO, Vec2::ZERO) };
    // the meshes are built on all cores and uploaded in order
    let mut meshes = Vec::new();
    let mut detail_cells = Vec2::ZERO;
    if detail_high_snapped.x > detail_low_snapped.x && detail_high_snapped.y > detail_low_snapped.y {
        detail_cells = ((detail_high_snapped - detail_low_snapped) / CELL_SIZE).round();
        let (columns, rows) = (detail_cells.x as usize, detail_cells.y as usize);
        let chunk_corners: Vec<(usize, usize)> =
            (0..rows).step_by(CHUNK_CELLS).flat_map(|first_row| (0..columns).step_by(CHUNK_CELLS).map(move |first_column| (first_column, first_row))).collect();
        meshes.extend(parallel::map(&chunk_corners, |&(first_column, first_row)| {
            let mut mesh = MeshBuilder::new();
            let (chunk_columns, chunk_rows) = ((columns - first_column).min(CHUNK_CELLS), (rows - first_row).min(CHUNK_CELLS));
            let corner = detail_low_snapped + Vec2::new(first_column as f32, first_row as f32) * CELL_SIZE;
            // skirts on the edges of the detailed region (towards the coarse cells)
            let skirts = [first_row == 0, first_column + chunk_columns == columns, first_row + chunk_rows == rows, first_column == 0];
            ground_patch(&mut mesh, corner, chunk_columns, chunk_rows, CELL_SIZE, skirts);
            mesh
        }));
    }
    // coarse surroundings, in blocks of COARSE_CELLS x COARSE_CELLS cells
    let coarse_cell_size = CELL_SIZE * COARSE_CELLS as f32;
    let block_size = coarse_cell_size * COARSE_CELLS as f32;
    let (low, high) = if grid_columns > 0 {
        (origin - Vec2::splat(reach), grid_end + Vec2::splat(reach))
    } else {
        (detail_low - Vec2::splat(reach), detail_high + Vec2::splat(reach))
    };
    // align the coarse lattice with the detailed region's corner
    let first_block = detail_low_snapped + ((low - detail_low_snapped) / block_size).floor() * block_size;
    let in_detail = |point: Vec2| {
        detail_cells != Vec2::ZERO
            && point.x >= detail_low_snapped.x - 0.5
            && point.y >= detail_low_snapped.y - 0.5
            && point.x <= detail_high_snapped.x + 0.5
            && point.y <= detail_high_snapped.y + 0.5
    };
    let mut blocks = Vec::new();
    let mut block_z = first_block.y;
    while block_z < high.y {
        let mut block_x = first_block.x;
        while block_x < high.x {
            blocks.push(Vec2::new(block_x, block_z));
            block_x += block_size;
        }
        block_z += block_size;
    }
    meshes.extend(parallel::map(&blocks, |block| {
        let mut mesh = MeshBuilder::new();
        for cell in 0..COARSE_CELLS * COARSE_CELLS {
            let corner = *block + Vec2::new((cell % COARSE_CELLS) as f32, (cell / COARSE_CELLS) as f32) * coarse_cell_size;
            let centre = corner + Vec2::splat(coarse_cell_size * 0.5);
            if in_detail(centre) {
                continue;
            }
            // skirts where the cell meets the detailed region (north, east, south, west)
            let neighbours = [
                centre - Vec2::new(0.0, coarse_cell_size),
                centre + Vec2::new(coarse_cell_size, 0.0),
                centre + Vec2::new(0.0, coarse_cell_size),
                centre - Vec2::new(coarse_cell_size, 0.0),
            ];
            ground_patch(&mut mesh, corner, 1, 1, coarse_cell_size, neighbours.map(in_detail));
        }
        mesh
    }));
    meshes.iter().filter_map(|mesh| renderer.upload(mesh)).collect()
}

/// A grid of `columns` x `rows` cells of size `cell_size` from `corner`, split like the height
/// grid, with optional skirts hanging from the edges (north, east, south, west) to hide cracks
/// against neighbours of another resolution.
fn ground_patch(mesh: &mut MeshBuilder, corner: Vec2, columns: usize, rows: usize, cell_size: f32, skirts: [bool; 4]) {
    let point = |column: usize, row: usize| corner + Vec2::new(column as f32, row as f32) * cell_size;
    let surface_height = |point: Vec2| height(point) - GROUND_SINK;
    let normal = |point: Vec2| {
        let step = cell_size.min(CELL_SIZE);
        let rise_x = height(point + Vec2::new(step, 0.0)) - height(point - Vec2::new(step, 0.0));
        let rise_z = height(point + Vec2::new(0.0, step)) - height(point - Vec2::new(0.0, step));
        Vec3::new(-rise_x, 2.0 * step, -rise_z)
    };
    let first = mesh.next_index();
    for row in 0..=rows {
        for column in 0..=columns {
            let position = point(column, row);
            mesh.vertex_with_material(Vec3::new(position.x, surface_height(position), position.y), shade(GROUND_COLOR, normal(position)), MATERIAL_TINT, GROUND_UV);
        }
    }
    let index = |column: usize, row: usize| first + (row * (columns + 1) + column) as u32;
    for row in 0..rows {
        for column in 0..columns {
            let (top_left, top_right, bottom_right, bottom_left) = (index(column, row), index(column + 1, row), index(column + 1, row + 1), index(column, row + 1));
            mesh.indices.extend_from_slice(&[top_left, top_right, bottom_right, top_left, bottom_right, bottom_left]);
        }
    }
    let edges: [Vec<(usize, usize)>; 4] = [
        (0..=columns).map(|column| (column, 0)).collect(),
        (0..=rows).map(|row| (columns, row)).collect(),
        (0..=columns).map(|column| (column, rows)).collect(),
        (0..=rows).map(|row| (0, row)).collect(),
    ];
    for (edge, has_skirt) in edges.iter().zip(skirts) {
        if !has_skirt {
            continue;
        }
        for pair in edge.windows(2) {
            let (start, end) = (point(pair[0].0, pair[0].1), point(pair[1].0, pair[1].1));
            let color = shade(GROUND_COLOR, Vec3::Y);
            let (start_height, end_height) = (surface_height(start), surface_height(end));
            let first = mesh.next_index();
            mesh.vertex_with_material(Vec3::new(start.x, start_height, start.y), color, MATERIAL_TINT, GROUND_UV);
            mesh.vertex_with_material(Vec3::new(end.x, end_height, end.y), color, MATERIAL_TINT, GROUND_UV);
            mesh.vertex_with_material(Vec3::new(end.x, end_height - SKIRT_DEPTH, end.y), color, MATERIAL_TINT, GROUND_UV);
            mesh.vertex_with_material(Vec3::new(start.x, start_height - SKIRT_DEPTH, start.y), color, MATERIAL_TINT, GROUND_UV);
            mesh.indices.extend_from_slice(&[first, first + 1, first + 2, first, first + 2, first + 3]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Pieces cut from a triangle cover it exactly, also far from the origin (Jamno lies 13 km
    /// out, where a careless area test dropped metre-sized pieces and left holes in the ground).
    #[test]
    fn conform_covers_the_triangle_far_out() {
        let (columns, rows) = (16, 16);
        let heights = (0..columns * rows).map(|index| ((index * 7919) % 13) as f32 * 0.5).collect();
        let terrain = Terrain { origin: Vec2::new(1300.0, -13300.0), columns, rows, heights, block_highest: Vec::new(), block_columns: 0 };
        let area = |polygon: &[Vec2]| (1..polygon.len() - 1).map(|corner| (polygon[corner] - polygon[0]).perp_dot(polygon[corner + 1] - polygon[0]) as f64).sum::<f64>().abs() * 0.5;
        for case in 0..200 {
            let corner = Vec2::new(1340.0 + (case % 20) as f32 * 3.7, -13250.0 + (case / 20) as f32 * 4.1);
            let size = 1.0 + (case % 7) as f32 * 2.3;
            let triangle = [corner, corner + Vec2::new(size, 0.3 * size), corner + Vec2::new(0.2 * size, 0.9 * size)];
            let mut covered = 0.0;
            terrain.conform(triangle, &mut |piece: &[Vec2]| covered += area(&piece.iter().map(|point| *point - corner).collect::<Vec<_>>()), 0);
            let expected = area(&triangle.map(|point| point - corner));
            assert!((covered - expected).abs() < 1e-3 * expected.max(1.0), "triangle {case}: pieces {covered} m², triangle {expected} m²");
        }
    }
}
