//! Shaping the height grid: softening the survey's noise, levelling lakes and building pads,
//! and finding the grid points under a shape.

use super::{Terrain, CELL_SIZE, LAKE_LEVEL_PERCENTILE, PAD_MARGIN};
use crate::geometry;
use crate::osm;
use macroquad::math::Vec2;

fn is_water(tags: &osm::Tags) -> bool {
    let tag = |key: &str| tags.get(key).map(|value| value.as_str());
    tag("natural") == Some("water") || matches!(tag("landuse"), Some("reservoir" | "basin")) || tag("waterway") == Some("riverbank")
}

/// Rivers and streams keep their slope (they are not levelled like lakes).
fn is_flowing_water(tags: &osm::Tags) -> bool {
    matches!(tags.get("water").map(|value| value.as_str()), Some("river" | "stream" | "canal" | "ditch" | "drain" | "stream_pool")) || tags.contains_key("waterway")
}

/// A lake, a pond or a reservoir: water that gets a level surface and a bed under it.
pub(super) fn is_still_water(tags: &osm::Tags) -> bool {
    is_water(tags) && !is_flowing_water(tags)
}

/// Gives a lake or pond a level surface at a low point of its shore. Returns the grid points it
/// covers (by index).
pub(super) fn level_lake(terrain: &mut Terrain, outer: &[Vec2], holes: &[Vec<Vec2>]) -> Vec<usize> {
    let outer = geometry::open_ring(outer);
    if outer.len() < 3 {
        return Vec::new();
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
    let mut covered = Vec::new();
    let Some(((first_column, last_column), (first_row, last_row))) = terrain.grid_points_within(low, high) else { return covered };
    for row in first_row..=last_row {
        for column in first_column..=last_column {
            let point = terrain.grid_point(column, row);
            let in_island = |point: Vec2| holes.iter().any(|hole| hole.len() >= 3 && geometry::point_in_polygon(point, hole));
            if geometry::point_in_polygon(point, &outer) && !in_island(point) {
                let index = row * terrain.columns + column;
                terrain.heights[index] = level;
                covered.push(index);
            }
        }
    }
    covered
}

/// Grades the ground under footprints flat, at the median height under them, out to
/// `PAD_MARGIN` beyond them.
pub(super) fn level_pad(terrain: &mut Terrain, footprints: &[Vec<Vec2>]) {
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

/// One pass of a 3 x 3 binomial filter over a grid of `columns` x `rows` values.
pub(super) fn blur(values: &mut [f32], columns: usize, rows: usize) {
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
pub(super) fn raster_triangle(terrain: &Terrain, triangle: &[Vec2; 3], mut visit: impl FnMut(usize)) {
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
