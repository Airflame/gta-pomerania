//! The path of a route along the tracks: its points, how far along it each is, the edge of the
//! track graph under each segment, the height of the rails (which follow the ground, or run
//! straight over a bridge deck, as the railway is drawn) and the speed limit along it.

use super::graph::{Step, TrackGraph};
use crate::world::elevation::{Elevation, Profile};
use crate::osm::MapData;
use crate::terrain;
use macroquad::math::Vec2;

/// The rails lie this far above the elevation of their line (as `lines::railway_feature` draws
/// them), m.
pub const RAIL_TOP: f32 = 0.38;
/// In curves a train keeps its sideways acceleration under this, m/s²...
const LATERAL_ACCELERATION: f32 = 1.0;
/// ...measuring the curve's radius over this distance each way of a point, m.
const CURVE_WINDOW: f32 = 30.0;
/// A curve gentler than this (turning angle over the window, radians) does not slow a train.
const MIN_CURVE_ANGLE: f32 = 1e-3;

/// How the rails rise along a segment: as a ground-following line (offsets above the ground at
/// its ends) or a bridge deck (straight between heights at its ends).
#[derive(Clone, Copy, Debug)]
struct SegmentElevation {
    start_offset: f32,
    end_offset: f32,
    start_height: f32,
    end_height: f32,
    deck: bool,
}

#[derive(Clone, Debug, Default)]
pub struct TrackPath {
    pub points: Vec<Vec2>,
    /// the track graph's node at each point
    pub nodes: Vec<u32>,
    /// distance along the path to each point, m
    pub distances: Vec<f32>,
    /// the steps of the track graph, one per segment
    pub steps: Vec<Step>,
    elevations: Vec<SegmentElevation>,
    /// the speed limit along each segment (its track's), m/s
    pub limits: Vec<f32>,
    /// the speed limit at each point (in curves), m/s
    pub curve_limits: Vec<f32>,
}

/// A point on a path: where, which way, and on which segment.
#[derive(Clone, Copy, Debug)]
pub struct PathPoint {
    pub point: Vec2,
    /// unit direction of travel
    pub direction: Vec2,
    pub segment: usize,
    pub fraction: f32,
}

impl TrackPath {
    /// The path along `steps` from node `start`. Each segment's elevation is the one its way is
    /// drawn with (see `lines::linear_feature`).
    pub fn new(graph: &TrackGraph, data: &MapData, elevation: &Elevation, start: u32, steps: Vec<Step>) -> TrackPath {
        let mut points = vec![graph.nodes[start as usize].position];
        let mut nodes = vec![start];
        let mut distances = vec![0.0];
        let mut elevations = Vec::with_capacity(steps.len());
        let mut node = start;
        for step in &steps {
            let edge = &graph.edges[step.edge as usize];
            node = edge.other_end(node);
            let point = graph.nodes[node as usize].position;
            distances.push(distances.last().unwrap() + points.last().unwrap().distance(point));
            points.push(point);
            nodes.push(node);
            let way = &data.ways[edge.way as usize];
            let flat;
            let profile = match elevation.line_of(edge.way as usize) {
                Some(line) => &elevation.profiles[line],
                None => {
                    flat = Profile::flat(&way.points);
                    &flat
                }
            };
            let segment = edge.segment as usize;
            let (first, second) = if step.forward { (segment, segment + 1) } else { (segment + 1, segment) };
            elevations.push(SegmentElevation {
                start_offset: profile.offsets[first],
                end_offset: profile.offsets[second],
                start_height: profile.heights[first],
                end_height: profile.heights[second],
                deck: profile.deck[segment],
            });
        }
        let limits = steps.iter().map(|step| graph.edges[step.edge as usize].speed).collect();
        let mut path = TrackPath { points, nodes, distances, steps, elevations, limits, curve_limits: Vec::new() };
        path.curve_limits = path.curve_limits();
        path
    }

    pub fn length(&self) -> f32 {
        *self.distances.last().unwrap_or(&0.0)
    }

    /// The segment at distance `distance` and how far along it (0..1), clamped to the path.
    fn locate(&self, distance: f32) -> (usize, f32) {
        let last = self.points.len() - 2;
        let segment = self.distances.partition_point(|start| *start <= distance).saturating_sub(1).min(last);
        let length = self.distances[segment + 1] - self.distances[segment];
        let fraction = if length > 0.0 { ((distance - self.distances[segment]) / length).clamp(0.0, 1.0) } else { 0.0 };
        (segment, fraction)
    }

    /// The point at `distance` along the path (clamped to its ends).
    pub fn at(&self, distance: f32) -> PathPoint {
        let (segment, fraction) = self.locate(distance);
        let (start, end) = (self.points[segment], self.points[segment + 1]);
        PathPoint { point: start.lerp(end, fraction), direction: (end - start).normalize_or_zero(), segment, fraction }
    }

    /// The height of the rails at `distance` along the path.
    pub fn rail_height(&self, distance: f32) -> f32 {
        let PathPoint { point, segment, fraction, .. } = self.at(distance);
        let elevation = self.elevations[segment];
        let line = if elevation.deck {
            elevation.start_height + (elevation.end_height - elevation.start_height) * fraction
        } else {
            terrain::height(point) + elevation.start_offset + (elevation.end_offset - elevation.start_offset) * fraction
        };
        line + RAIL_TOP
    }

    /// The distance along the path of the point on it nearest to `point`, within `[from, to]`,
    /// and how far that is from `point`.
    pub fn project(&self, point: Vec2, from: f32, to: f32) -> (f32, f32) {
        let (first, _) = self.locate(from);
        let (last, _) = self.locate(to);
        let mut best = (from, f32::INFINITY);
        for segment in first..=last {
            let (start, end) = (self.points[segment], self.points[segment + 1]);
            let (closest, fraction) = crate::geometry::closest_point_on_segment(point, start, end);
            let distance = closest.distance(point);
            if distance < best.1 {
                let along = self.distances[segment] + (self.distances[segment + 1] - self.distances[segment]) * fraction;
                best = (along.clamp(from, to), distance);
            }
        }
        best
    }

    /// The lowest speed limit between distances `from` and `to` along the path, m/s: of the
    /// segments there and the curves at the points there.
    pub fn limit_between(&self, from: f32, to: f32) -> f32 {
        let (first, _) = self.locate(from);
        let (last, _) = self.locate(to);
        let segments = self.limits[first..=last].iter().copied().fold(f32::INFINITY, f32::min);
        let points = (first + 1..=last).map(|point| self.curve_limits[point]).fold(f32::INFINITY, f32::min);
        segments.min(points)
    }

    /// The speed limit at each point: in curves, the speed that keeps the sideways acceleration
    /// within `LATERAL_ACCELERATION` (unlimited elsewhere).
    fn curve_limits(&self) -> Vec<f32> {
        self.distances
            .iter()
            .map(|&distance| {
                let (behind, ahead) = (self.at(distance - CURVE_WINDOW).direction, self.at(distance + CURVE_WINDOW).direction);
                let angle = behind.angle_between(ahead).abs();
                if angle < MIN_CURVE_ANGLE {
                    return f32::INFINITY;
                }
                let radius = 2.0 * CURVE_WINDOW / angle;
                (LATERAL_ACCELERATION * radius).sqrt()
            })
            .collect()
    }
}
