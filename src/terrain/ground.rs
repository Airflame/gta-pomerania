//! The ground mesh: the full grid around the player, a region at a time (see
//! `world::streaming`), and coarser cells everywhere else. Under the lakes and the sea it follows
//! their beds, in sand or silt.

use super::{bed, in_sea, water_depth, CELL_SIZE, TERRAIN};
use crate::render::{shade, MeshBuilder, MATERIAL_TINT};
use macroquad::math::{Vec2, Vec3};

/// The ground mesh lies this far below `height` (or the bed), so that the draped layers above
/// it never dip into it between their vertices.
pub const GROUND_SINK: f32 = 0.35;
/// Ground colour where no land use covers it.
const GROUND_COLOR: [u8; 3] = [96, 128, 92];
/// The beds: sand under the sea, silt under the lakes.
const SEA_BED_COLOR: [u8; 3] = [196, 180, 132];
const LAKE_BED_COLOR: [u8; 3] = [118, 108, 80];
/// uv marker of draped ground layers (the shader adds tone variation to them, see `render`).
pub const GROUND_UV: [f32; 2] = [0.0, -1.25];
/// uv.y of the ground under water, whose uv.x is how deep the water over it is (m); between it
/// and the bare ground's `GROUND_UV` the shore turns wet (see `scene.frag`).
const BED_UV: f32 = -1.45;

/// The detailed ground is built in patches of this many cells across.
const PATCH_CELLS: usize = 16;
/// The coarse ground's cells are this many grid cells across.
const COARSE_CELLS: usize = 8;
/// Skirts hang this far down from the edges of the ground patches, m.
const SKIRT_DEPTH: f32 = 6.0;

/// The corners of the terrain grid, if the elevation file is loaded.
pub fn grid_bounds() -> Option<(Vec2, Vec2)> {
    let terrain = TERRAIN.get()?;
    let end = terrain.origin + Vec2::new((terrain.columns.max(1) - 1) as f32, (terrain.rows.max(1) - 1) as f32) * CELL_SIZE;
    Some((terrain.origin, end))
}

/// The full grid (20 m cells) over the box `low`..`high` (a region, whose corners lie on grid
/// lines), in patches, with skirts hanging from the box's edges to hide the cracks against the
/// coarse ground beside it. Empty unless the box lies on the grid.
pub fn detailed_ground(low: Vec2, high: Vec2) -> Vec<MeshBuilder> {
    let Some((grid_low, grid_high)) = grid_bounds() else { return Vec::new() };
    if low.cmplt(grid_low).any() || high.cmpgt(grid_high).any() {
        return Vec::new();
    }
    let cells = ((high - low) / CELL_SIZE).round();
    let (columns, rows) = (cells.x as usize, cells.y as usize);
    let mut patches = Vec::new();
    for first_row in (0..rows).step_by(PATCH_CELLS) {
        for first_column in (0..columns).step_by(PATCH_CELLS) {
            let mut mesh = MeshBuilder::new();
            let (patch_columns, patch_rows) = ((columns - first_column).min(PATCH_CELLS), (rows - first_row).min(PATCH_CELLS));
            let corner = low + Vec2::new(first_column as f32, first_row as f32) * CELL_SIZE;
            let skirts = [first_row == 0, first_column + patch_columns == columns, first_row + patch_rows == rows, first_column == 0];
            ground_patch(&mut mesh, corner, patch_columns, patch_rows, CELL_SIZE, skirts);
            patches.push(mesh);
        }
    }
    patches
}

/// Coarse cells (160 m) over the box `low`..`high` (a region), with skirts hanging from all its
/// edges. Off the grid the heights continue from the grid's edge.
pub fn coarse_ground(low: Vec2, high: Vec2) -> MeshBuilder {
    let coarse_cell_size = CELL_SIZE * COARSE_CELLS as f32;
    let cells = ((high - low) / coarse_cell_size).round();
    let (columns, rows) = (cells.x as usize, cells.y as usize);
    let mut mesh = MeshBuilder::new();
    for row in 0..rows {
        for column in 0..columns {
            let corner = low + Vec2::new(column as f32, row as f32) * coarse_cell_size;
            let skirts = [row == 0, column + 1 == columns, row + 1 == rows, column == 0];
            ground_patch(&mut mesh, corner, 1, 1, coarse_cell_size, skirts);
        }
    }
    mesh
}

/// A grid of `columns` x `rows` cells of size `cell_size` from `corner`, split like the height
/// grid, with optional skirts hanging from the edges (north, east, south, west) to hide cracks
/// against neighbours of another resolution.
fn ground_patch(mesh: &mut MeshBuilder, corner: Vec2, columns: usize, rows: usize, cell_size: f32, skirts: [bool; 4]) {
    let point = |column: usize, row: usize| corner + Vec2::new(column as f32, row as f32) * cell_size;
    let surface_height = |point: Vec2| bed(point) - GROUND_SINK;
    let normal = |point: Vec2| {
        let step = cell_size.min(CELL_SIZE);
        let rise_x = bed(point + Vec2::new(step, 0.0)) - bed(point - Vec2::new(step, 0.0));
        let rise_z = bed(point + Vec2::new(0.0, step)) - bed(point - Vec2::new(0.0, step));
        Vec3::new(-rise_x, 2.0 * step, -rise_z)
    };
    let first = mesh.next_index();
    for row in 0..=rows {
        for column in 0..=columns {
            let position = point(column, row);
            let (color, uv) = ground_look(position);
            mesh.vertex_with_material(Vec3::new(position.x, surface_height(position), position.y), shade(color, normal(position)), MATERIAL_TINT, uv);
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
            let ((start_color, start_uv), (end_color, end_uv)) = (ground_look(start), ground_look(end));
            let (start_color, end_color) = (shade(start_color, Vec3::Y), shade(end_color, Vec3::Y));
            let (start_height, end_height) = (surface_height(start), surface_height(end));
            let first = mesh.next_index();
            mesh.vertex_with_material(Vec3::new(start.x, start_height, start.y), start_color, MATERIAL_TINT, start_uv);
            mesh.vertex_with_material(Vec3::new(end.x, end_height, end.y), end_color, MATERIAL_TINT, end_uv);
            mesh.vertex_with_material(Vec3::new(end.x, end_height - SKIRT_DEPTH, end.y), end_color, MATERIAL_TINT, end_uv);
            mesh.vertex_with_material(Vec3::new(start.x, start_height - SKIRT_DEPTH, start.y), start_color, MATERIAL_TINT, start_uv);
            mesh.indices.extend_from_slice(&[first, first + 1, first + 2, first, first + 2, first + 3]);
        }
    }
}

/// The colour (before shading) and uv of the ground at a grid point: bare ground, or the bed of
/// the sea or a lake with the depth of the water over it.
fn ground_look(point: Vec2) -> ([u8; 3], [f32; 2]) {
    let depth = water_depth(point);
    if depth <= 0.0 {
        return (GROUND_COLOR, GROUND_UV);
    }
    (if in_sea(point) { SEA_BED_COLOR } else { LAKE_BED_COLOR }, [depth, BED_UV])
}
