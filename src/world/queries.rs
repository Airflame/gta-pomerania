//! What the game asks the world: collisions, the height of what is under a vehicle, lines of
//! sight, the interiors, and the names of streets and places.

use super::indoor::Interior;
use super::lines::{Surface, SurfaceSegment};
use super::places::place_at;
use super::World;
use crate::geometry;
use crate::terrain::height;
use crate::water;
use macroquad::math::Vec2;

/// Collisions are resolved in this many passes (a circle pushed out of one wall into another).
const COLLISION_PASSES: usize = 2;
/// A circle is pushed this much further than needed, so it ends up clear of the wall.
const COLLISION_SLACK: f32 = 0.001;
/// What stands on a raised surface counts as on it this far beyond its side, m...
const SURFACE_SIDE_MARGIN: f32 = 0.6;
/// ...and steps up onto it by at most this much (so the road under a bridge stays under it).
pub(super) const MAX_STEP_UP: f32 = 1.2;
/// At most this many surfaces are looked at under one point.
const MAX_SURFACES_UNDER: usize = 24;
/// A surface carries on past a cap if it is at most this much narrower.
const CARRY_ON_WIDTH_TOLERANCE: f32 = 0.5;
/// Streets are named within this distance; other roads and paths count as this much further.
const STREET_NAME_REACH: f32 = 30.0;
const SIDE_ROAD_NAME_PENALTY: f32 = 8.0;

impl World {
    /// Push a circle at height `y` out of building walls and the barriers (and walls inside
    /// buildings) at that height.
    /// Returns accumulated push normal (zero if none).
    pub fn collide_circle(&self, centre: &mut Vec2, radius: f32, y: f32) -> Vec2 {
        let mut total = Vec2::ZERO;
        for _ in 0..COLLISION_PASSES {
            let start = *centre;
            // (penetration, push direction) of the deepest wall
            let mut deepest: Option<(f32, Vec2)> = None;
            let mut test = |wall_start: Vec2, wall_end: Vec2| {
                let (closest, _) = geometry::closest_point_on_segment(start, wall_start, wall_end);
                let away = start - closest;
                let distance = away.length();
                if distance < radius {
                    let normal = if distance > 1e-4 {
                        away / distance
                    } else {
                        Vec2::new(wall_end.y - wall_start.y, wall_start.x - wall_end.x).normalize_or_zero()
                    };
                    let penetration = radius - distance;
                    if deepest.is_none_or(|(deepest_penetration, _)| penetration > deepest_penetration) {
                        deepest = Some((penetration, normal));
                    }
                }
            };
            self.wall_grid.query(start - Vec2::splat(radius), start + Vec2::splat(radius), |index| {
                let (wall_start, wall_end) = self.walls[index as usize];
                test(wall_start, wall_end);
            });
            self.barrier_grid.query(start - Vec2::splat(radius), start + Vec2::splat(radius), |index| {
                let barrier = &self.barriers[index as usize];
                if y >= barrier.bottom && y <= barrier.top {
                    test(barrier.start, barrier.end);
                }
            });
            for interior in &self.interiors {
                interior.barriers_at(start - Vec2::splat(radius), start + Vec2::splat(radius), y, &mut test);
            }
            let Some((penetration, normal)) = deepest else { break };
            *centre += normal * (penetration + COLLISION_SLACK);
            total += normal;
        }
        total.normalize_or_zero()
    }

    /// Height of what can be stood or driven on at `point`, for something now at height `y`:
    /// the ground, or a bridge or ramp at most a step above `y` (so the road under a bridge
    /// stays under it), or a floor or escalator inside a building.
    ///
    /// A segment's surface also covers a round cap past its ends, at the height of the end. That
    /// fills the corners of bends, but on a slope the cap of a segment further on (higher up a
    /// ramp, or the end of the ramp over a sloping deck) would lift the wheels ahead of the
    /// surface they are on, a step at every node. So a cap does not count where a surface at
    /// least as wide passing through its end is nearer: that surface carries on from there.
    ///
    /// Over still water the ground counts at the water's level (vehicles and boats stay on it).
    pub fn surface_height(&self, point: Vec2, y: f32) -> f32 {
        self.surface_over(point, y, height(point))
    }

    /// As `surface_height`, but under still water the ground is its bed: what a person wades on
    /// and a car sinks to.
    pub fn floor_height(&self, point: Vec2, y: f32) -> f32 {
        self.surface_over(point, y, water::bed_under(point).unwrap_or_else(|| height(point)))
    }

    /// As `surface_height`, with the ground at height `ground` at the point.
    fn surface_over(&self, point: Vec2, y: f32, ground: f32) -> f32 {
        /// A surface found under the point.
        #[derive(Clone, Copy, Default)]
        struct Hit {
            height: f32,
            surface: u32,
            half_width: f32,
            distance: f32,
            /// the end of the segment, if the point is on its cap rather than beside it
            cap_end: Option<Vec2>,
        }
        let mut hits = [Hit::default(); MAX_SURFACES_UNDER];
        let mut hit_count = 0;
        self.surface_grid.query(point, point, |index| {
            let SurfaceSegment { surface, segment, half_width } = self.surface_segments[index as usize];
            let Surface { points, profile } = &self.surfaces[surface as usize];
            let (start, end) = (points[segment as usize], points[segment as usize + 1]);
            let (closest, fraction) = geometry::closest_point_on_segment(point, start, end);
            let distance = closest.distance(point);
            if distance > half_width + SURFACE_SIDE_MARGIN {
                return;
            }
            let surface_height = profile.height_at(points, segment as usize, fraction, point);
            if surface_height > y + MAX_STEP_UP {
                return;
            }
            if hit_count < MAX_SURFACES_UNDER {
                hits[hit_count] = Hit { height: surface_height, surface, half_width, distance, cap_end: (fraction <= 0.0 || fraction >= 1.0).then_some(closest) };
                hit_count += 1;
            }
        });
        let hits = &hits[..hit_count];
        let carried_on = |cap_end: Vec2, half_width: f32, distance: f32| {
            hits.iter().any(|other| {
                other.half_width >= half_width - CARRY_ON_WIDTH_TOLERANCE
                    && other.distance < distance - 1e-3
                    && self.surfaces[other.surface as usize].points.iter().any(|corner| corner.distance_squared(cap_end) < 1e-4)
            })
        };
        let outdoors = hits
            .iter()
            .filter(|hit| hit.cap_end.is_none_or(|cap_end| !carried_on(cap_end, hit.half_width, hit.distance)))
            .fold(ground, |highest, hit| highest.max(hit.height));
        // a platform or a ramp up to one, where it is no higher than a step
        let platform = self.railway.standing_height(point).filter(|top| *top <= y + MAX_STEP_UP);
        let outdoors = platform.map_or(outdoors, |top| outdoors.max(top));
        self.interiors.iter().filter_map(|interior| interior.floor_height(point, y)).fold(outdoors, f32::max)
    }

    /// Fraction along `from`-`to` of the first building wall hit (1.0 if none).
    pub fn raycast(&self, from: Vec2, to: Vec2) -> f32 {
        let mut nearest = 1.0f32;
        self.wall_grid.query(from.min(to), from.max(to), |index| {
            let (wall_start, wall_end) = self.walls[index as usize];
            nearest = nearest.min(ray_fraction(from, to, wall_start, wall_end));
        });
        nearest
    }

    /// As `raycast`, also stopped by the walls inside buildings that stand at height `y`.
    pub fn raycast_at(&self, from: Vec2, to: Vec2, y: f32) -> f32 {
        let mut nearest = self.raycast(from, to);
        for interior in &self.interiors {
            interior.barriers_at(from.min(to), from.max(to), y, |wall_start, wall_end| nearest = nearest.min(ray_fraction(from, to, wall_start, wall_end)));
        }
        nearest
    }

    /// The building that `point` at height `y` is inside, under its roof.
    pub fn interior_at(&self, point: Vec2, y: f32) -> Option<&Interior> {
        self.interiors.iter().find(|interior| interior.shelters(point, y))
    }

    /// How fast an escalator under `point` at height `y` carries what stands on it.
    pub fn conveyor(&self, point: Vec2, y: f32) -> Vec2 {
        self.interiors.iter().filter(|interior| interior.near(point, 0.0)).map(|interior| interior.conveyor(point, y)).sum()
    }

    /// The name of the street at `point`.
    pub fn street_at(&self, point: Vec2) -> Option<&str> {
        let reach = STREET_NAME_REACH;
        let mut best: Option<(f32, u32)> = None;
        self.road_segment_grid.query(point - Vec2::splat(reach), point + Vec2::splat(reach), |index| {
            let segment = &self.road_segments[index as usize];
            if let Some(name) = segment.name {
                let (closest, _) = geometry::closest_point_on_segment(point, segment.start, segment.end);
                let mut distance = closest.distance(point);
                if !segment.kind.street() {
                    distance += SIDE_ROAD_NAME_PENALTY;
                }
                if distance < reach && best.is_none_or(|(best_distance, _)| distance < best_distance) {
                    best = Some((distance, name));
                }
            }
        });
        best.map(|(_, name)| self.street_names[name as usize].as_str())
    }

    /// Nearest district or place: (name, whether it is part of Koszalin).
    pub fn district_at(&self, point: Vec2) -> Option<(&str, bool)> {
        place_at(&self.places, point)
    }

    /// The road graph's node with edges nearest to `point`.
    pub fn nearest_node(&self, point: Vec2) -> Option<u32> {
        self.road_graph.nearest_node(point)
    }
}

/// Fraction along the ray `from`-`to` where it crosses the wall `wall_start`-`wall_end` (1.0 if it
/// does not).
fn ray_fraction(from: Vec2, to: Vec2, wall_start: Vec2, wall_end: Vec2) -> f32 {
    let (ray, wall) = (to - from, wall_end - wall_start);
    let denominator = ray.perp_dot(wall);
    if denominator.abs() < 1e-9 {
        return 1.0;
    }
    let ray_fraction = (wall_start - from).perp_dot(wall) / denominator;
    let wall_fraction = (wall_start - from).perp_dot(ray) / denominator;
    if (0.0..=1.0).contains(&ray_fraction) && (0.0..=1.0).contains(&wall_fraction) { ray_fraction } else { 1.0 }
}
