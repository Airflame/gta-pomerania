//! The inside of a building that is walked in (a location, see `locations`): its storeys on a
//! grid of cells, the ramps and escalators between them, the walls inside, and what the game asks
//! of them (the floor under the player, the ceiling over the camera, collisions, lines of sight).
//!
//! An interior is laid out on a square grid in a frame of its own (see `Frame`). Each storey has
//! a floor height and, per cell, whether it has a floor and how high its ceiling is (none where
//! it is open to the storey above, as under a void, or to the sky, as under a skylight).

use super::queries::{push_circle, ray_fraction};
use super::structures::Barrier;
use crate::geometry::{self, Grid};
use macroquad::math::Vec2;

/// A frame on the ground: a centre and two unit axes (`across` is `perp(axis)`).
#[derive(Clone, Copy, Debug)]
pub struct Frame {
    pub centre: Vec2,
    pub axis: Vec2,
    pub across: Vec2,
}

impl Frame {
    /// The point `along` the axis and `across` it from the centre.
    pub fn point(&self, along: f32, across: f32) -> Vec2 {
        self.centre + self.axis * along + self.across * across
    }

    /// A point in the frame's coordinates (along, across).
    pub fn local(&self, point: Vec2) -> Vec2 {
        let offset = point - self.centre;
        Vec2::new(offset.dot(self.axis), offset.dot(self.across))
    }
}

/// The square cells an interior is laid out on.
#[derive(Clone, Copy, Debug)]
pub struct CellGrid {
    pub frame: Frame,
    /// the corner of cell (0, 0) in the frame's coordinates, and the side of a cell, m
    pub origin: Vec2,
    pub cell: f32,
    pub columns: usize,
    pub rows: usize,
}

impl CellGrid {
    /// The cell (column, row) a point lies in, if it is on the grid.
    pub fn cell_at(&self, point: Vec2) -> Option<(usize, usize)> {
        let local = (self.frame.local(point) - self.origin) / self.cell;
        let (column, row) = (local.x.floor(), local.y.floor());
        (column >= 0.0 && row >= 0.0 && (column as usize) < self.columns && (row as usize) < self.rows).then_some((column as usize, row as usize))
    }

    /// The cell's index in per-cell lists.
    pub fn index(&self, column: usize, row: usize) -> usize {
        row * self.columns + column
    }

    /// A point given in cells from the grid's corner (fractions allowed).
    pub fn point(&self, column: f32, row: f32) -> Vec2 {
        self.frame.point(self.origin.x + column * self.cell, self.origin.y + row * self.cell)
    }
}

/// One storey: its floor height and, per cell, its floor and ceiling.
pub struct Storey {
    /// height of the floor, m (absolute)
    pub floor: f32,
    /// per cell: whether it can be stood on
    pub has_floor: Vec<bool>,
    /// per cell: the height of the ceiling over it, m (absolute; NaN where it is open above)
    pub ceiling: Vec<f32>,
}

/// A sloping walkway between two heights (an escalator, a ramp at an entrance): a rectangle along
/// `axis`, from `start_height` at its back end to `end_height` at its front end. An escalator
/// carries what stands on it along the axis at `conveyor` m/s (backwards if negative).
#[derive(Clone, Copy, Debug)]
pub struct Ramp {
    pub centre: Vec2,
    pub axis: Vec2,
    pub half_length: f32,
    pub half_width: f32,
    pub start_height: f32,
    pub end_height: f32,
    pub conveyor: f32,
}

impl Ramp {
    /// The ramp's height at `point`, if the point is on it.
    pub fn height_at(&self, point: Vec2) -> Option<f32> {
        let offset = point - self.centre;
        let along = offset.dot(self.axis);
        let across = offset.perp_dot(self.axis);
        if along.abs() > self.half_length || across.abs() > self.half_width {
            return None;
        }
        let fraction = (along + self.half_length) / (2.0 * self.half_length);
        Some(self.start_height + (self.end_height - self.start_height) * fraction)
    }

    /// The box it lies in, in plan: its lowest and highest corner.
    pub fn bounds(&self) -> (Vec2, Vec2) {
        // (a margin of a millimetre for the rounding)
        let reach = self.axis.abs() * self.half_length + self.axis.perp().abs() * self.half_width + Vec2::splat(1e-3);
        (self.centre - reach, self.centre + reach)
    }
}

/// What stands this close above or below a ramp is on it (for the conveyor), m.
const ON_RAMP_TOLERANCE: f32 = 0.4;
/// Cells of the barrier grid, m.
const BARRIER_GRID_CELL: f32 = 16.0;
/// Things stand on a storey if its floor is at most this far above them, m (as on raised roads).
const MAX_STEP_UP: f32 = 1.2;
/// Someone is on a storey from this far below its floor (on the way up a ramp onto it), m.
const ON_STOREY_BELOW: f32 = 0.5;

/// The inside of a building, in the coordinates of its location.
pub struct Interior {
    /// the footprint: one or more polygons (CCW), together the inside of the building
    polygons: Vec<Vec<Vec2>>,
    bounds_min: Vec2,
    bounds_max: Vec2,
    pub grid: CellGrid,
    /// the storeys, from the ground floor up
    pub storeys: Vec<Storey>,
    /// per cell: the height of the roof over it, m (absolute)
    pub roof: Vec<f32>,
    pub ramps: Vec<Ramp>,
    /// walls inside, each between two heights
    barriers: Vec<Barrier>,
    barrier_grid: Grid,
}

impl Interior {
    pub fn new(polygons: Vec<Vec<Vec2>>, grid: CellGrid, storeys: Vec<Storey>, roof: Vec<f32>, ramps: Vec<Ramp>, barriers: Vec<Barrier>) -> Interior {
        let (mut bounds_min, mut bounds_max) = geometry::bounds_of(polygons.iter().flatten().copied());
        for ramp in &ramps {
            let reach = Vec2::splat(ramp.half_length + ramp.half_width);
            bounds_min = bounds_min.min(ramp.centre - reach);
            bounds_max = bounds_max.max(ramp.centre + reach);
        }
        let mut barrier_grid = Grid::new(BARRIER_GRID_CELL);
        for (index, barrier) in barriers.iter().enumerate() {
            barrier_grid.insert_segment(barrier.start, barrier.end, index as u32);
        }
        Interior { polygons, bounds_min, bounds_max, grid, storeys, roof, ramps, barriers, barrier_grid }
    }

    /// Is the point within the bounds of the building and its ramps (a quick test)?
    pub fn near(&self, point: Vec2, margin: f32) -> bool {
        point.cmpge(self.bounds_min - Vec2::splat(margin)).all() && point.cmple(self.bounds_max + Vec2::splat(margin)).all()
    }

    /// Is the point within the footprint?
    pub fn contains(&self, point: Vec2) -> bool {
        self.near(point, 0.0) && self.polygons.iter().any(|polygon| geometry::point_in_polygon(point, polygon))
    }

    /// The cell a point inside the footprint lies in, as an index into the per-cell lists.
    fn cell_index(&self, point: Vec2) -> Option<usize> {
        if !self.contains(point) {
            return None;
        }
        self.grid.cell_at(point).map(|(column, row)| self.grid.index(column, row))
    }

    /// The highest floor or ramp at `point` that something at height `y` stands on (at most a
    /// step above it).
    pub fn floor_height(&self, point: Vec2, y: f32) -> Option<f32> {
        if !self.near(point, 0.0) {
            return None;
        }
        let reachable = |height: f32| height <= y + MAX_STEP_UP;
        let storeys = self.cell_index(point).into_iter().flat_map(|cell| self.storeys.iter().filter(move |storey| storey.has_floor[cell]).map(|storey| storey.floor));
        let ramps = self.ramps.iter().filter_map(|ramp| ramp.height_at(point));
        storeys.chain(ramps).filter(|height| reachable(*height)).reduce(f32::max)
    }

    /// As `floor_height`, keeping `y` where there is no floor (outside the footprint).
    pub fn surface_height(&self, point: Vec2, y: f32) -> f32 {
        self.floor_height(point, y).unwrap_or(y)
    }

    /// The storey something at height `y` is on (0: the ground floor), if it is inside.
    pub fn storey_at(&self, point: Vec2, y: f32) -> Option<usize> {
        self.cell_index(point)?;
        self.storeys.iter().rposition(|storey| storey.floor <= y + ON_STOREY_BELOW).or(Some(0))
    }

    /// The lowest ceiling (or the roof) above height `y` at `point`, if it is inside.
    pub fn ceiling_above(&self, point: Vec2, y: f32) -> Option<f32> {
        let cell = self.cell_index(point)?;
        let ceilings = self.storeys.iter().map(|storey| storey.ceiling[cell]).filter(|ceiling| !ceiling.is_nan() && *ceiling > y);
        let roof = Some(self.roof[cell]).filter(|roof| *roof > y);
        ceilings.chain(roof).reduce(f32::min)
    }

    /// The speed at which an escalator under something at height `y` carries it (zero if none).
    pub fn conveyor(&self, point: Vec2, y: f32) -> Vec2 {
        self.ramps
            .iter()
            .filter(|ramp| ramp.conveyor != 0.0)
            .find(|ramp| ramp.height_at(point).is_some_and(|height| (height - y).abs() < ON_RAMP_TOLERANCE))
            .map_or(Vec2::ZERO, |ramp| ramp.axis * ramp.conveyor)
    }

    /// Calls `visit` with the walls inside near the box from `min` to `max` that stand at height `y`.
    pub fn barriers_at(&self, min: Vec2, max: Vec2, y: f32, mut visit: impl FnMut(Vec2, Vec2)) {
        if max.cmplt(self.bounds_min).any() || min.cmpgt(self.bounds_max).any() {
            return;
        }
        self.barrier_grid.query(min, max, |index| {
            let barrier = &self.barriers[index as usize];
            if y >= barrier.bottom && y <= barrier.top {
                visit(barrier.start, barrier.end);
            }
        });
    }

    /// Where a circle at height `y` ends up that moves from `from` to `to`: pushed out of the walls
    /// inside (see `World::collide_circle`). It stays where it was when that would take it through
    /// a wall, as in a sharp corner, where one wall pushes it through the other.
    pub fn walk(&self, from: Vec2, to: Vec2, radius: f32, y: f32) -> Vec2 {
        let mut end = to;
        push_circle(&mut end, radius, |min, max, visit| self.barriers_at(min, max, y, visit));
        if self.raycast(from, end, y) < 1.0 { from } else { end }
    }

    /// Fraction along `from`-`to` of the first wall inside standing at height `y` (1.0 if none).
    pub fn raycast(&self, from: Vec2, to: Vec2, y: f32) -> f32 {
        let mut nearest = 1.0f32;
        self.barriers_at(from.min(to), from.max(to), y, |wall_start, wall_end| nearest = nearest.min(ray_fraction(from, to, wall_start, wall_end)));
        nearest
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Two cells side by side, 4 m each: the first with an upper floor at 6 m, the second open
    /// above, with a ramp up through it along x, and a wall across the first cell's upper floor.
    fn two_cells() -> Interior {
        let frame = Frame { centre: Vec2::ZERO, axis: Vec2::X, across: Vec2::Y };
        let grid = CellGrid { frame, origin: Vec2::new(-4.0, -2.0), cell: 4.0, columns: 2, rows: 1 };
        let footprint = vec![Vec2::new(-4.0, -2.0), Vec2::new(4.0, -2.0), Vec2::new(4.0, 2.0), Vec2::new(-4.0, 2.0)];
        let storeys = vec![
            Storey { floor: 0.0, has_floor: vec![true, true], ceiling: vec![5.0, f32::NAN] },
            Storey { floor: 6.0, has_floor: vec![true, false], ceiling: vec![11.0, f32::NAN] },
        ];
        let ramp = Ramp { centre: Vec2::new(2.0, 0.0), axis: -Vec2::X, half_length: 2.0, half_width: 1.0, start_height: 0.0, end_height: 6.0, conveyor: 0.5 };
        let wall = Barrier { start: Vec2::new(-2.0, -2.0), end: Vec2::new(-2.0, 2.0), bottom: 5.5, top: 11.0 };
        Interior::new(vec![footprint], grid, storeys, vec![12.0, 12.0], vec![ramp], vec![wall])
    }

    #[test]
    fn floors_are_found_within_a_step() {
        let interior = two_cells();
        let first = Vec2::new(-2.5, 0.0);
        assert_eq!(interior.floor_height(first, 0.0), Some(0.0), "the upper floor is out of reach from the ground floor");
        assert_eq!(interior.floor_height(first, 6.0), Some(6.0));
        assert_eq!(interior.storey_at(first, 6.0), Some(1));
        assert_eq!(interior.floor_height(Vec2::new(10.0, 0.0), 0.0), None, "nothing outside");
        // the ramp climbs from x = 4 to x = 0
        assert_eq!(interior.floor_height(Vec2::new(2.0, 0.0), 3.0), Some(3.0));
        assert_eq!(interior.conveyor(Vec2::new(2.0, 0.0), 3.0), Vec2::new(-0.5, 0.0));
        assert_eq!(interior.conveyor(Vec2::new(2.0, 0.0), 0.0), Vec2::ZERO, "nothing carries what walks under the ramp");
    }

    #[test]
    fn ceilings_roof_and_walls() {
        let interior = two_cells();
        assert_eq!(interior.ceiling_above(Vec2::new(-2.5, 0.0), 1.0), Some(5.0));
        assert_eq!(interior.ceiling_above(Vec2::new(-2.5, 0.0), 7.0), Some(11.0));
        assert_eq!(interior.ceiling_above(Vec2::new(2.0, 0.0), 1.0), Some(12.0), "open up to the roof");
        assert_eq!(interior.ceiling_above(Vec2::new(2.0, 0.0), 13.0), None, "nothing over the roof");
        // (the grid may hand over a wall more than once)
        let (mut upstairs, mut downstairs) = (false, false);
        interior.barriers_at(Vec2::new(-3.0, -1.0), Vec2::new(-1.0, 1.0), 6.5, |_, _| upstairs = true);
        interior.barriers_at(Vec2::new(-3.0, -1.0), Vec2::new(-1.0, 1.0), 0.5, |_, _| downstairs = true);
        assert!(upstairs && !downstairs, "the wall stands on the upper floor only");
        let start = Vec2::new(-2.6, 0.0);
        let end = interior.walk(start, Vec2::new(-2.2, 0.0), 0.35, 6.5);
        assert!(end.x < -2.34, "pushed off the wall upstairs: {end}");
        assert!(interior.raycast(Vec2::new(-3.0, 0.0), Vec2::new(-1.0, 0.0), 6.5) < 1.0 && interior.raycast(Vec2::new(-3.0, 0.0), Vec2::new(-1.0, 0.0), 0.5) == 1.0);
    }

    /// Running on into the sharp corner between two walls, whichever way, never leads out of it,
    /// however slow the frames are.
    #[test]
    fn a_sharp_corner_holds() {
        let wall = |end: Vec2| Barrier { start: Vec2::ZERO, end, bottom: 0.0, top: 5.0 };
        let grid = CellGrid { frame: Frame { centre: Vec2::ZERO, axis: Vec2::X, across: Vec2::Y }, origin: Vec2::ZERO, cell: 4.0, columns: 1, rows: 1 };
        let footprint = vec![Vec2::new(-10.0, -10.0), Vec2::new(10.0, -10.0), Vec2::new(10.0, 10.0), Vec2::new(-10.0, 10.0)];
        let (upper, lower) = (Vec2::new(8.0, 1.5), Vec2::new(8.0, -1.5));
        let interior = Interior::new(vec![footprint], grid, Vec::new(), Vec::new(), Vec::new(), vec![wall(upper), wall(lower)]);
        /// A sprint's step in the longest frame, m.
        const LONGEST_STEP: f32 = 0.4;
        for direction in 0..72 {
            let step = Vec2::from_angle((direction as f32 * 5.0).to_radians()) * LONGEST_STEP;
            let mut position = Vec2::new(5.0, 0.0);
            for _ in 0..200 {
                position = interior.walk(position, position + step, 0.35, 1.0);
                if position.x > 7.5 {
                    break;
                }
                assert!(position.x > 0.0 && position.y.abs() < position.x * upper.y / upper.x, "walking along {step} led to {position}");
            }
        }
    }
}
