//! The beds of the lakes and the sea: how deep the water is over each grid point, worked out from
//! its distance to the shore, and the water map the renderer reads (depth and where the sea is).
//!
//! The southern Baltic shelves gently: about a metre and a half deep fifty metres out, with a
//! sandbar further out where the bigger waves break, ten metres deep a kilometre and a half out
//! and twenty a few kilometres out. Lakes deepen from their shores to a depth that grows with
//! their size (Jamno, a shallow coastal lake, reaches about four metres).

use super::{Terrain, CELL_SIZE};
use crate::geometry;
use macroquad::math::Vec2;

/// A body of still water: the sea, or a lake with its own depth.
#[derive(Clone, Copy)]
pub(super) struct WaterBody {
    /// how deep it gets far from the shore, m
    deepest: f32,
    /// it gets 63 % of that deep this far from the shore, m
    shelf: f32,
    sea: bool,
}

// The sea bed's profile (see the module comment): a wide shelf, a steeper step close in, and a
// sandbar.
/// The shelf: so deep far out, 63 % of it this far out, m.
const SEA_DEEPEST: f32 = 22.0;
const SEA_SHELF: f32 = 2500.0;
/// The step close in: this much deeper, 63 % of it this far out, m.
const SEA_INSHORE_STEP: f32 = 1.2;
const SEA_INSHORE_LENGTH: f32 = 40.0;
/// The sandbar: this much shallower, centred this far out, this wide (its Gaussian width), m.
const SANDBAR_HEIGHT: f32 = 0.9;
const SANDBAR_DISTANCE: f32 = 130.0;
const SANDBAR_WIDTH: f32 = 35.0;
// Lakes: they get deeper by this much per square root of their area in km², between these depths
// (m); the shelf is this share of the square root of the area (m), within these lengths.
const LAKE_DEPTH_PER_ROOT_SQUARE_KILOMETRE: f32 = 0.9;
const MIN_LAKE_DEPTH: f32 = 1.5;
const MAX_LAKE_DEPTH: f32 = 4.5;
const LAKE_SHELF_SHARE: f32 = 0.125;
const MIN_LAKE_SHELF: f32 = 6.0;
const MAX_LAKE_SHELF: f32 = 150.0;
const SQUARE_METRES_PER_SQUARE_KILOMETRE: f32 = 1.0e6;
/// Water is at least this deep over a grid point it covers, m.
const MIN_DEPTH: f32 = 0.05;

impl WaterBody {
    pub(super) const SEA: WaterBody = WaterBody { deepest: SEA_DEEPEST, shelf: SEA_SHELF, sea: true };

    /// A lake with this outline.
    pub(super) fn lake(outline: &[Vec2]) -> WaterBody {
        let area = geometry::signed_area(outline).abs();
        let deepest = (LAKE_DEPTH_PER_ROOT_SQUARE_KILOMETRE * (area / SQUARE_METRES_PER_SQUARE_KILOMETRE).sqrt()).clamp(MIN_LAKE_DEPTH, MAX_LAKE_DEPTH);
        let shelf = (area.sqrt() * LAKE_SHELF_SHARE).clamp(MIN_LAKE_SHELF, MAX_LAKE_SHELF);
        WaterBody { deepest, shelf, sea: false }
    }

    /// How deep it is this far (m) from the shore.
    fn depth_at(&self, distance: f32) -> f32 {
        let shelf = self.deepest * (1.0 - (-distance / self.shelf).exp());
        let depth = if self.sea {
            let bar_offset = (distance - SANDBAR_DISTANCE) / SANDBAR_WIDTH;
            shelf + SEA_INSHORE_STEP * (1.0 - (-distance / SEA_INSHORE_LENGTH).exp()) - SANDBAR_HEIGHT * (-bar_offset * bar_offset).exp()
        } else {
            shelf
        };
        depth.max(MIN_DEPTH)
    }
}

/// How deep the water is over each grid point of a `columns` x `rows` grid (0 on land), given
/// the body of water covering each point (`body_of`, an index into `bodies`).
pub(super) fn depths(columns: usize, rows: usize, body_of: &[Option<u32>], bodies: &[WaterBody]) -> Vec<f32> {
    let wet: Vec<bool> = body_of.iter().map(Option::is_some).collect();
    let distances = distances_to_land(columns, rows, &wet);
    body_of
        .iter()
        .zip(distances)
        .map(|(body, distance)| match body {
            // the shore lies about halfway to the nearest dry grid point
            Some(body) => bodies[*body as usize].depth_at(((distance - 0.5) * CELL_SIZE).max(0.0)),
            None => 0.0,
        })
        .collect()
}

/// The distance (in cells) from each wet grid point to the nearest dry one (0 on dry points), by
/// a two-pass Euclidean distance transform (8SSEDT): each point keeps the offset to the nearest
/// dry point found so far and offers it to its neighbours. Off the grid nothing is known: the
/// water there runs on.
fn distances_to_land(columns: usize, rows: usize, wet: &[bool]) -> Vec<f32> {
    /// Offset of a point with no dry point found yet (its square fits in an i64 many times).
    const FAR: i32 = 1 << 20;
    let mut nearest: Vec<(i32, i32)> = wet.iter().map(|&wet| if wet { (FAR, FAR) } else { (0, 0) }).collect();
    let length_squared = |(x, y): (i32, i32)| x as i64 * x as i64 + y as i64 * y as i64;
    // offers the neighbour at (column + x, row + y) the offset of its nearest dry point
    let offer = |nearest: &mut [(i32, i32)], column: usize, row: usize, x: i32, y: i32| {
        let (neighbour_column, neighbour_row) = (column as i64 + x as i64, row as i64 + y as i64);
        if neighbour_column < 0 || neighbour_row < 0 || neighbour_column >= columns as i64 || neighbour_row >= rows as i64 {
            return;
        }
        let (neighbour_x, neighbour_y) = nearest[neighbour_row as usize * columns + neighbour_column as usize];
        let candidate = (neighbour_x + x, neighbour_y + y);
        let here = &mut nearest[row * columns + column];
        if length_squared(candidate) < length_squared(*here) {
            *here = candidate;
        }
    };
    // down the grid: from the left, the row above and the point before; then from the right
    for row in 0..rows {
        for column in 0..columns {
            for (x, y) in [(-1, 0), (0, -1), (-1, -1), (1, -1)] {
                offer(&mut nearest, column, row, x, y);
            }
        }
        for column in (0..columns).rev() {
            offer(&mut nearest, column, row, 1, 0);
        }
    }
    // up the grid: from the right, the row below and the point after; then from the left
    for row in (0..rows).rev() {
        for column in (0..columns).rev() {
            for (x, y) in [(1, 0), (0, 1), (-1, 1), (1, 1)] {
                offer(&mut nearest, column, row, x, y);
            }
        }
        for column in 0..columns {
            offer(&mut nearest, column, row, -1, 0);
        }
    }
    nearest.into_iter().map(|offset| if offset.0 >= FAR { f32::MAX } else { (length_squared(offset) as f32).sqrt() }).collect()
}

/// The water depth is stored as a share of this, m (deeper is stored as this deep).
pub const WATER_MAP_DEPTH_RANGE: f32 = 32.0;
/// The sea's mask reaches this many cells past the sea's grid points, so that the sea drawn over
/// it is never cut short of the shore (the land in front hides what reaches too far).
const SEA_MASK_REACH: i64 = 2;

/// What the renderer needs to know about the water, one texel per grid point: red is the depth
/// (a share of `WATER_MAP_DEPTH_RANGE`), green 1 in and near the sea.
pub struct WaterMap {
    /// world position of the first texel's centre, and the spacing of the texels, m
    pub origin: Vec2,
    pub cell_size: f32,
    pub columns: usize,
    pub rows: usize,
    /// RGBA, row by row
    pub texels: Vec<u8>,
}

impl WaterMap {
    pub(super) fn of(terrain: &Terrain) -> WaterMap {
        let (columns, rows) = (terrain.columns, terrain.rows);
        let mut texels = vec![0u8; columns * rows * 4];
        for (index, depth) in terrain.depths.iter().enumerate() {
            texels[index * 4] = ((depth / WATER_MAP_DEPTH_RANGE).min(1.0) * 255.0).round() as u8;
            texels[index * 4 + 3] = u8::MAX;
        }
        for row in 0..rows {
            for column in 0..columns {
                if terrain.sea[row * columns + column] <= 0.0 {
                    continue;
                }
                for near_row in (row as i64 - SEA_MASK_REACH).max(0)..=(row as i64 + SEA_MASK_REACH).min(rows as i64 - 1) {
                    for near_column in (column as i64 - SEA_MASK_REACH).max(0)..=(column as i64 + SEA_MASK_REACH).min(columns as i64 - 1) {
                        texels[(near_row as usize * columns + near_column as usize) * 4 + 1] = u8::MAX;
                    }
                }
            }
        }
        WaterMap { origin: terrain.origin, cell_size: CELL_SIZE, columns, rows, texels }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn distances_reach_the_nearest_dry_point() {
        // a 9 x 7 pond with one dry column on the left and a dry point at (6, 3)
        let (columns, rows) = (9, 7);
        let wet: Vec<bool> = (0..columns * rows).map(|index| index % columns != 0 && index != 3 * columns + 6).collect();
        let distances = distances_to_land(columns, rows, &wet);
        for row in 0..rows {
            for column in 0..columns {
                let to_shore = column as f32;
                let to_point = ((column as f32 - 6.0).powi(2) + (row as f32 - 3.0).powi(2)).sqrt();
                let expected = to_shore.min(to_point);
                assert!((distances[row * columns + column] - expected).abs() < 1e-4, "({column}, {row}): {} instead of {expected}", distances[row * columns + column]);
            }
        }
    }

    #[test]
    fn the_sea_shelves_with_a_sandbar() {
        let sea = WaterBody::SEA;
        // about a metre and a half deep fifty metres out, shallower again over the bar
        assert!((1.2..1.8).contains(&sea.depth_at(50.0)));
        assert!(sea.depth_at(SANDBAR_DISTANCE) < sea.depth_at(SANDBAR_DISTANCE - 2.0 * SANDBAR_WIDTH) + 0.2);
        assert!((8.0..12.0).contains(&sea.depth_at(1500.0)));
        assert!(sea.depth_at(6000.0) > 18.0);
    }

    #[test]
    fn lakes_get_deeper_with_their_size() {
        let square = |side: f32| [Vec2::ZERO, Vec2::new(side, 0.0), Vec2::new(side, side), Vec2::new(0.0, side)];
        let pond = WaterBody::lake(&square(60.0));
        let jamno = WaterBody::lake(&square(4700.0));
        assert_eq!(pond.deepest, MIN_LAKE_DEPTH);
        assert!((3.5..=MAX_LAKE_DEPTH).contains(&jamno.deepest));
        // a pond is swimmable a few metres out, a big lake shelves for longer
        assert!(pond.depth_at(15.0) > 1.0);
        assert!(jamno.depth_at(15.0) < 0.5);
    }
}
