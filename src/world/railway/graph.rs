//! The track network: the OSM nodes of the railways in use are its nodes, the stretch of track
//! between two neighbouring nodes of a way is an edge. Routes over it are the cheapest paths,
//! keeping off sidings and yards and, where a line has two tracks, to the right-hand one (trains
//! in Poland run on the right).

use crate::geometry::{self, Grid};
use crate::osm::{tag, MapData, Tags};
use crate::world::perp;
use crate::world::roads::rail_style;
use macroquad::math::Vec2;
use serde::{Deserialize, Serialize};
use std::cmp::Ordering;
use std::collections::{BinaryHeap, HashMap, HashSet};

/// The two networks: the standard-gauge lines and the narrow-gauge tourist line.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Gauge {
    Standard,
    Narrow,
}

/// The railways trains run on (lines in use, not in tunnels) and their gauge.
pub fn running_gauge(tags: &Tags) -> Option<Gauge> {
    let style = rail_style(tags).filter(|style| style.has_rails)?;
    Some(if style.narrow() { Gauge::Narrow } else { Gauge::Standard })
}

/// Speed limits where the way has no `maxspeed` tag (m/s): main lines (120 km/h), branch lines
/// (80 km/h), sidings, yards and spurs (40 km/h), and the narrow gauge (30 km/h).
const MAIN_LINE_SPEED: f32 = 33.3;
const BRANCH_LINE_SPEED: f32 = 22.2;
const SERVICE_TRACK_SPEED: f32 = 11.1;
const NARROW_GAUGE_SPEED: f32 = 8.3;
/// km/h -> m/s
const MS_PER_KMH: f32 = 1.0 / 3.6;
/// The lines are rebuilt for this many times their real speeds (120 km/h becomes 200), up to this
/// speed, m/s (200 km/h).
const LINE_UPGRADE: f32 = 5.0 / 3.0;
const MAX_LINE_SPEED: f32 = 55.6;

/// The speed trains may run at on a railway (m/s): its real limit, upgraded.
fn line_speed(tags: &Tags, gauge: Gauge) -> f32 {
    (real_line_speed(tags, gauge) * LINE_UPGRADE).min(MAX_LINE_SPEED)
}

/// The real speed limit of a railway (m/s): its `maxspeed` tag in km/h, or one for its kind.
fn real_line_speed(tags: &Tags, gauge: Gauge) -> f32 {
    if let Some(speed) = tags.get("maxspeed").and_then(|value| value.split(|character: char| !character.is_ascii_digit()).next()).and_then(|digits| digits.parse::<f32>().ok()) {
        return speed * MS_PER_KMH;
    }
    match (gauge, tag(tags, "service"), tag(tags, "usage")) {
        (Gauge::Narrow, _, _) => NARROW_GAUGE_SPEED,
        (_, "siding" | "yard" | "spur" | "crossover", _) => SERVICE_TRACK_SPEED,
        (_, _, "main") => MAIN_LINE_SPEED,
        _ => BRANCH_LINE_SPEED,
    }
}

/// Is this a siding, a yard track or a spur (which routes keep off)?
fn service_track(tags: &Tags) -> bool {
    matches!(tag(tags, "service"), "siding" | "yard" | "spur")
}

#[derive(Clone, Debug)]
pub struct TrackNode {
    /// the OSM node's id
    pub id: u64,
    pub position: Vec2,
    pub gauge: Gauge,
    /// the edges meeting here
    pub edges: Vec<u32>,
}

#[derive(Clone, Debug)]
pub struct TrackEdge {
    /// the nodes at its ends
    pub start: u32,
    pub end: u32,
    /// the way it belongs to and its segment there (from `start` to `end`)
    pub way: u32,
    pub segment: u32,
    pub length: f32,
    /// the speed limit, m/s
    pub speed: f32,
    /// a siding, yard track or spur
    pub service: bool,
    /// another track runs alongside on its left and on its right, seen from `start` to `end`
    pub track_left: bool,
    pub track_right: bool,
}

impl TrackEdge {
    /// The node at the far end, travelling from `from`.
    pub fn other_end(&self, from: u32) -> u32 {
        if from == self.start { self.end } else { self.start }
    }
}

/// A step of a route: an edge, travelled from its start to its end (`forward`) or back.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct Step {
    pub edge: u32,
    pub forward: bool,
}

pub struct TrackGraph {
    pub nodes: Vec<TrackNode>,
    pub edges: Vec<TrackEdge>,
    node_grid: Grid,
    edge_grid: Grid,
}

impl Default for TrackGraph {
    /// No tracks.
    fn default() -> TrackGraph {
        TrackGraph { nodes: Vec::new(), edges: Vec::new(), node_grid: Grid::new(NODE_GRID_CELL), edge_grid: Grid::new(EDGE_GRID_CELL) }
    }
}

/// Cells of the grids of the nodes and of the edges, m.
const NODE_GRID_CELL: f32 = 100.0;
const EDGE_GRID_CELL: f32 = 50.0;
/// Routes count sidings, yards and spurs this many times their length, and the left-hand track of
/// a double-track line this many times.
const SERVICE_TRACK_COST: f32 = 4.0;
const WRONG_TRACK_COST: f32 = 3.0;
/// The way back of a service pays this many times for the tracks of its way out, so that where
/// a station has a loop, trains going opposite ways take different tracks and can pass there.
const AVOIDED_TRACK_COST: f32 = 6.0;
/// A route turns at most this much from one segment to the next (the cosine of the angle): a
/// train cannot go back the way it came over a switch.
const MAX_TURN_COSINE: f32 = 0.0;
/// The tracks of a double-track line lie about this far apart (centre to centre); a track counts
/// as running alongside when it passes within this of that spacing, at most this far off
/// parallel (as a cosine).
const TRACK_SPACING: f32 = 4.5;
const ALONGSIDE_TOLERANCE: f32 = 1.6;
const PARALLEL_COSINE: f32 = 0.95;
/// The nearest node is looked for this far round a point first, then twice as far, up to the
/// next distance, m.
const FIRST_SEARCH_RADIUS: f32 = 100.0;
const MAX_SEARCH_RADIUS: f32 = 4000.0;
/// Going straight on, the next edge turns by at most this much (as a cosine).
const STRAIGHT_ON_COSINE: f32 = 0.7;

/// A step waiting in the route search (`state` as in `TrackGraph::state`): what it took to make.
#[derive(Clone, Copy)]
struct Candidate {
    cost: f32,
    state: u32,
}

impl PartialEq for Candidate {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other) == Ordering::Equal
    }
}

impl Eq for Candidate {}

impl PartialOrd for Candidate {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Candidate {
    /// The cheapest first (the heap is a max-heap).
    fn cmp(&self, other: &Self) -> Ordering {
        other.cost.total_cmp(&self.cost).then(other.state.cmp(&self.state))
    }
}

impl TrackGraph {
    /// The graph of the railways in use.
    pub fn build(data: &MapData) -> TrackGraph {
        let mut graph = TrackGraph::default();
        let mut node_of_id: HashMap<u64, u32> = HashMap::new();
        for (way_index, way) in data.ways.iter().enumerate() {
            let Some(gauge) = running_gauge(&way.tags) else { continue };
            if way.nodes.len() != way.points.len() {
                continue;
            }
            let (speed, service) = (line_speed(&way.tags, gauge), service_track(&way.tags));
            let mut previous: Option<u32> = None;
            for (segment_end, (&id, &point)) in way.nodes.iter().zip(&way.points).enumerate() {
                // (a missing node is a gap: the ways on either side are not joined through it)
                let node = if id == 0 {
                    None
                } else {
                    Some(*node_of_id.entry(id).or_insert_with(|| {
                        graph.nodes.push(TrackNode { id, position: point, gauge, edges: Vec::new() });
                        (graph.nodes.len() - 1) as u32
                    }))
                };
                if let (Some(start), Some(end)) = (previous, node)
                    && start != end
                    && graph.nodes[start as usize].gauge == graph.nodes[end as usize].gauge
                {
                    let (start_point, end_point) = (graph.nodes[start as usize].position, graph.nodes[end as usize].position);
                    let edge = graph.edges.len() as u32;
                    graph.edges.push(TrackEdge {
                        start,
                        end,
                        way: way_index as u32,
                        segment: segment_end as u32 - 1,
                        length: start_point.distance(end_point),
                        speed,
                        service,
                        track_left: false,
                        track_right: false,
                    });
                    graph.nodes[start as usize].edges.push(edge);
                    graph.nodes[end as usize].edges.push(edge);
                    graph.edge_grid.insert_segment(start_point, end_point, edge);
                }
                previous = node;
            }
        }
        for (index, node) in graph.nodes.iter().enumerate() {
            if !node.edges.is_empty() {
                graph.node_grid.insert_box(node.position, node.position, index as u32);
            }
        }
        graph.find_neighbouring_tracks();
        graph
    }

    /// The two ends of an edge.
    pub fn ends(&self, edge: u32) -> (Vec2, Vec2) {
        let edge = &self.edges[edge as usize];
        (self.nodes[edge.start as usize].position, self.nodes[edge.end as usize].position)
    }

    /// Marks the edges with another track alongside (the tracks of a double-track line).
    fn find_neighbouring_tracks(&mut self) {
        for index in 0..self.edges.len() {
            let (start, end) = self.ends(index as u32);
            let length = start.distance(end);
            if length < 1e-3 {
                continue;
            }
            let direction = (end - start) / length;
            let middle = (start + end) * 0.5;
            let alongside = |side: f32| {
                let probe = middle + perp(direction) * (side * TRACK_SPACING);
                let mut found = false;
                self.edge_grid.query(probe - Vec2::splat(ALONGSIDE_TOLERANCE), probe + Vec2::splat(ALONGSIDE_TOLERANCE), |other| {
                    if found || other as usize == index {
                        return;
                    }
                    let (other_start, other_end) = self.ends(other);
                    let other_direction = (other_end - other_start).normalize_or_zero();
                    let (closest, _) = geometry::closest_point_on_segment(probe, other_start, other_end);
                    found = closest.distance(probe) < ALONGSIDE_TOLERANCE && other_direction.dot(direction).abs() > PARALLEL_COSINE;
                });
                found
            };
            // (perp turns from east towards south: to the right, x east and y south)
            let (left, right) = (alongside(-1.0), alongside(1.0));
            self.edges[index].track_left = left;
            self.edges[index].track_right = right;
        }
    }

    /// What a route pays for travelling `edge` from `from`.
    fn cost(&self, edge: &TrackEdge, from: u32) -> f32 {
        let forward = from == edge.start;
        // on the left-hand track of a pair (the other one to its right): trains keep right
        let (left, right) = if forward { (edge.track_left, edge.track_right) } else { (edge.track_right, edge.track_left) };
        let wrong_track = right && !left;
        edge.length * if edge.service { SERVICE_TRACK_COST } else { 1.0 } * if wrong_track { WRONG_TRACK_COST } else { 1.0 }
    }

    /// The node of `gauge` nearest to `point`.
    pub fn nearest_node(&self, point: Vec2, gauge: Gauge) -> Option<u32> {
        let mut radius = FIRST_SEARCH_RADIUS;
        while radius <= MAX_SEARCH_RADIUS {
            let mut best: Option<(f32, u32)> = None;
            self.node_grid.query(point - Vec2::splat(radius), point + Vec2::splat(radius), |index| {
                let node = &self.nodes[index as usize];
                let distance = node.position.distance(point);
                if node.gauge == gauge && distance < radius && best.is_none_or(|(best_distance, _)| distance < best_distance) {
                    best = Some((distance, index));
                }
            });
            if let Some((_, index)) = best {
                return Some(index);
            }
            radius *= 2.0;
        }
        None
    }

    /// The nearest point on a track of `gauge` to `point` within `reach`: the point and the edge.
    pub fn nearest_track(&self, point: Vec2, reach: f32, gauge: Gauge) -> Option<(Vec2, u32)> {
        let mut best: Option<(f32, Vec2, u32)> = None;
        self.edge_grid.query(point - Vec2::splat(reach), point + Vec2::splat(reach), |index| {
            if self.nodes[self.edges[index as usize].start as usize].gauge != gauge {
                return;
            }
            let (start, end) = self.ends(index);
            let (closest, _) = geometry::closest_point_on_segment(point, start, end);
            let distance = closest.distance(point);
            if distance < reach && best.is_none_or(|(best_distance, _, _)| distance < best_distance) {
                best = Some((distance, closest, index));
            }
        });
        best.map(|(_, closest, edge)| (closest, edge))
    }

    /// Calls `visit` with every edge that may pass within `reach` of `point` (edges may repeat).
    pub fn edges_near(&self, point: Vec2, reach: f32, visit: impl FnMut(u32)) {
        self.edge_grid.query(point - Vec2::splat(reach), point + Vec2::splat(reach), visit);
    }

    /// The unit direction of a step.
    pub fn direction(&self, step: Step) -> Vec2 {
        let (start, end) = self.ends(step.edge);
        (if step.forward { end - start } else { start - end }).normalize_or_zero()
    }

    /// The cheapest way from node `from` to a node `goal` accepts, setting off along `heading`
    /// (if given: the way the train arrived), without turning more than a switch allows, and
    /// paying `AVOIDED_TRACK_COST` times for the edges in `avoid`.
    pub fn route(&self, from: u32, heading: Option<Vec2>, goal: impl Fn(u32) -> bool, avoid: &HashSet<u32>) -> Option<Vec<Step>> {
        // a state is a step: edge * 2, plus 1 going forward
        let state = |step: Step| step.edge * 2 + step.forward as u32;
        let step_of = |state: u32| Step { edge: state / 2, forward: state % 2 == 1 };
        let mut best = vec![f32::INFINITY; self.edges.len() * 2];
        let mut came_from: Vec<Option<u32>> = vec![None; self.edges.len() * 2];
        let mut heap = BinaryHeap::new();
        let step_cost = |step: Step| {
            let edge = &self.edges[step.edge as usize];
            let from = if step.forward { edge.start } else { edge.end };
            self.cost(edge, from) * if avoid.contains(&step.edge) { AVOIDED_TRACK_COST } else { 1.0 }
        };
        let leaving = |node: u32| {
            self.nodes[node as usize].edges.iter().map(move |&edge| Step { edge, forward: self.edges[edge as usize].start == node })
        };
        if goal(from) {
            return Some(Vec::new());
        }
        for step in leaving(from) {
            if heading.is_none_or(|heading| self.direction(step).dot(heading) > MAX_TURN_COSINE) {
                let cost = step_cost(step);
                best[state(step) as usize] = cost;
                heap.push(Candidate { cost, state: state(step) });
            }
        }
        let mut reached = None;
        while let Some(Candidate { cost, state: current }) = heap.pop() {
            if cost > best[current as usize] {
                continue;
            }
            let step = step_of(current);
            let edge = &self.edges[step.edge as usize];
            let node = if step.forward { edge.end } else { edge.start };
            if goal(node) {
                reached = Some(current);
                break;
            }
            let direction = self.direction(step);
            for next in leaving(node) {
                if next.edge == step.edge || self.direction(next).dot(direction) <= MAX_TURN_COSINE {
                    continue;
                }
                let next_cost = cost + step_cost(next);
                let next_state = state(next) as usize;
                if next_cost < best[next_state] {
                    best[next_state] = next_cost;
                    came_from[next_state] = Some(current);
                    heap.push(Candidate { cost: next_cost, state: next_state as u32 });
                }
            }
        }
        let mut steps = vec![step_of(reached?)];
        while let Some(previous) = came_from[state(*steps.last().unwrap()) as usize] {
            steps.push(step_of(previous));
        }
        steps.reverse();
        Some(steps)
    }

    /// The steps going straight on from `node` in `direction` for at least `distance` metres (or
    /// to the end of the track), keeping off service tracks where it can.
    pub fn straight_on(&self, node: u32, direction: Vec2, distance: f32) -> Vec<Step> {
        let mut steps = Vec::new();
        let (mut node, mut direction, mut travelled) = (node, direction, 0.0);
        while travelled < distance {
            let position = self.nodes[node as usize].position;
            let next = self.nodes[node as usize]
                .edges
                .iter()
                .map(|&edge| {
                    let far = self.nodes[self.edges[edge as usize].other_end(node) as usize].position;
                    (edge, (far - position).normalize_or_zero().dot(direction))
                })
                .filter(|(_, alignment)| *alignment > STRAIGHT_ON_COSINE)
                .max_by(|(edge_a, alignment_a), (edge_b, alignment_b)| {
                    let main = |edge: u32| !self.edges[edge as usize].service;
                    main(*edge_a).cmp(&main(*edge_b)).then(alignment_a.total_cmp(alignment_b))
                });
            let Some((edge_index, _)) = next else { break };
            let edge = &self.edges[edge_index as usize];
            let far = edge.other_end(node);
            steps.push(Step { edge: edge_index, forward: node == edge.start });
            direction = (self.nodes[far as usize].position - position).normalize_or_zero();
            travelled += edge.length;
            node = far;
        }
        steps
    }

    /// The node a run of steps from `start` ends at.
    pub fn end_of(&self, start: u32, steps: &[Step]) -> u32 {
        steps.iter().fold(start, |node, step| self.edges[step.edge as usize].other_end(node))
    }

}
