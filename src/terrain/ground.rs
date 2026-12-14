//! The ground mesh: the full grid in chunks around the city, coarser cells beyond. Under the
//! lakes and the sea it follows their beds, in sand or silt.

use super::{bed, in_sea, water_depth, CELL_SIZE, TERRAIN};
use crate::parallel;
use crate::render::{shade, GpuMesh, MeshBuilder, Renderer, MATERIAL_TINT};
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
