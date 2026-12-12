//! Heights of roads, railways and waterways over the terrain (the structures that carry them are
//! in `structures`).
//!
//! Every line follows the ground (`terrain::height`) plus an offset at each of its nodes.
//! Offsets come from the crossings OpenStreetMap marks with `bridge` and `tunnel` (and `layer`):
//! where a bridge passes over another line, or something passes over a tunnel, the upper line
//! must clear the lower one (a road, a railway, a river). The required lift spreads along the
//! network from node to node, shrinking with distance at a grade that suits the line (railways
//! climb gently, footpaths steeply), so the approaches become ramps. Tunnels themselves stay at
//! ground level: what crosses over them is raised, as with the railway embankments of Koszalin.
//! Bridge decks run straight between their nodes instead of following the ground, so a
//! viaduct spans a valley.

use super::polyline::polyline_length;
use super::roads::{hidden_tunnel, rail_style, road_style, waterway_half_width, RoadKind};
use crate::geometry::{self, Grid};
use crate::osm::MapData;
use crate::terrain::height;
use macroquad::math::Vec2;
use std::collections::{HashMap, HashSet};

/// Lines more than this above the ground count as raised (m).
pub(super) const RAISED_OFFSET: f32 = 0.05;
/// Half width of a railway's track bed, for what passes over it (m).
const RAIL_HALF_WIDTH: f32 = 1.9;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum LineKind {
    Road(RoadKind),
    Steps,
    Rail,
    /// waterway with its half width
    Water(f32),
}

pub struct Line {
    pub way: usize,
    pub kind: LineKind,
    /// half width of the carriageway, track bed or stream
    pub half_width: f32,
    /// the OSM layer: lines on higher layers pass over lower ones
    pub level: i32,
    pub bridge: bool,
    pub tunnel: bool,
}

impl Line {
    fn is_water(&self) -> bool {
        matches!(self.kind, LineKind::Water(_))
    }

    /// Rate at which a lift fades along the line (m per m).
    fn grade(&self) -> f32 {
        match self.kind {
            LineKind::Rail => 0.02,
            LineKind::Steps => 0.5,
            LineKind::Water(_) => 0.0,
            LineKind::Road(kind) => match kind {
                RoadKind::Major => 0.05,
                RoadKind::Minor | RoadKind::Living => 0.07,
                RoadKind::Service | RoadKind::Track | RoadKind::Pedestrian => 0.08,
                RoadKind::Cycle => 0.06,
                RoadKind::Foot => 0.1,
            },
        }
    }

    /// Height a line passing over this one needs above it (clear headroom plus the deck).
    fn clearance(&self) -> f32 {
        match self.kind {
            LineKind::Rail => 7.0,
            LineKind::Steps => 3.8,
            LineKind::Water(half_width) => {
                if half_width >= 5.0 {
                    2.6
                } else if half_width >= 2.5 {
                    2.0
                } else if half_width >= 1.2 {
                    1.5
                } else {
                    1.0
                }
            }
            LineKind::Road(kind) => match kind {
                RoadKind::Major => 6.0,
                RoadKind::Minor | RoadKind::Living | RoadKind::Service => 5.5,
                RoadKind::Track => 4.8,
                RoadKind::Pedestrian | RoadKind::Foot | RoadKind::Cycle => 3.8,
            },
        }
    }
}

/// Elevation along a polyline: an offset above the ground at every point; bridge segments run
/// straight between the points' elevations.
#[derive(Clone)]
pub struct Profile {
    /// height above the ground at each point
    pub offsets: Vec<f32>,
    /// height at each point
    pub heights: Vec<f32>,
    /// per segment: a bridge deck (straight, not following the ground)
    pub deck: Vec<bool>,
}

fn lerp(start: f32, end: f32, fraction: f32) -> f32 {
    start + (end - start) * fraction
}

impl Profile {
    /// On the ground everywhere.
    pub fn flat(points: &[Vec2]) -> Profile {
        Profile { offsets: vec![0.0; points.len()], heights: points.iter().map(|point| height(*point)).collect(), deck: vec![false; points.len().saturating_sub(1)] }
    }

    /// Elevation of the centre line at `fraction` along segment `segment`, and how much points
    /// beside it follow the ground (1: draped over the ground, 0: a level cross-section, as on
    /// a bridge).
    pub fn centre(&self, points: &[Vec2], segment: usize, fraction: f32) -> (f32, f32) {
        if self.deck[segment] {
            return (lerp(self.heights[segment], self.heights[segment + 1], fraction), 0.0);
        }
        let offset = lerp(self.offsets[segment], self.offsets[segment + 1], fraction);
        (height(points[segment].lerp(points[segment + 1], fraction)) + offset, (1.0 - offset).clamp(0.0, 1.0))
    }

    /// Elevation at `point`, a point beside the centre line at `fraction` along segment `segment`.
    pub fn height_at(&self, points: &[Vec2], segment: usize, fraction: f32, point: Vec2) -> f32 {
        let (centre_height, ground_following) = self.centre(points, segment, fraction);
        if ground_following == 0.0 {
            return centre_height;
        }
        centre_height + ground_following * (height(point) - height(points[segment].lerp(points[segment + 1], fraction)))
    }

    /// If segment `segment` follows the ground (no deck, never lifted), its offsets at both
    /// ends: there the elevation at any point is `height` there plus the offset lerped along it.
    pub fn ground_offsets(&self, segment: usize) -> Option<(f32, f32)> {
        (!self.deck[segment] && self.offsets[segment] <= 0.0 && self.offsets[segment + 1] <= 0.0).then(|| (self.offsets[segment], self.offsets[segment + 1]))
    }

    /// Is any part lifted off the ground?
    pub fn raised(&self) -> bool {
        self.offsets.iter().any(|offset| *offset > RAISED_OFFSET) || self.deck.iter().any(|deck| *deck)
    }
}

/// A stretch of a raised line, for finding what stands on it.
struct RaisedSegment {
    line: u32,
    start: Vec2,
    end: Vec2,
    /// elevations at the ends (a deck) or offsets above the ground (a ramp)
    start_height: f32,
    end_height: f32,
    deck: bool,
}

/// A place where one line passes over another.
pub struct Crossing {
    pub upper: usize,
    pub lower: usize,
    /// the lower line's segment there
    pub lower_segment_ends: (Vec2, Vec2),
    pub(super) upper_segment: usize,
    pub(super) upper_fraction: f32,
    lower_segment: usize,
    lower_fraction: f32,
}

pub struct Elevation {
    pub lines: Vec<Line>,
    line_of_way: HashMap<usize, usize>,
    pub profiles: Vec<Profile>,
    pub crossings: Vec<Crossing>,
    /// crossings per line, where it is the upper / lower one
    crossings_as_upper: Vec<Vec<usize>>,
    pub(super) crossings_as_lower: Vec<Vec<usize>>,
    /// elevation of raised OSM nodes (the highest line through them)
    node_heights: HashMap<u64, f32>,
    /// the raised stretches of all lines, for `on_other_raised_line`
    raised_segments: Vec<RaisedSegment>,
    raised_grid: Grid,
}

impl Elevation {
    /// Margin beside the lower line's corridor that a crossing keeps free (deck, not embankment).
    const SPAN_MARGIN: f32 = 3.0;
    /// Widest carriageway half width looked for by `on_other_raised_line`.
    const REACH: f32 = 14.0;
    /// A point counts as on another line this far beyond its edge...
    const SIDE_MARGIN: f32 = 0.3;
    /// ...and within this height of it.
    const SAME_LEVEL: f32 = 1.5;

    pub fn line_of(&self, way: usize) -> Option<usize> {
        self.line_of_way.get(&way).copied()
    }

    /// Elevation of an OSM node of the road network at `point`.
    pub fn node_height(&self, id: u64, point: Vec2) -> f32 {
        self.node_heights.get(&id).copied().unwrap_or_else(|| height(point))
    }

    /// Does `point`, at height `y`, lie on the carriageway of another raised line at about that
    /// height? Parapets and guard rails are left out there: where pavements mapped as their own
    /// bridges run beside a road bridge, and where ramps meet at a junction, the railing of one
    /// would otherwise stand across the other.
    pub(super) fn on_other_raised_line(&self, line: usize, point: Vec2, y: f32) -> bool {
        let mut found = false;
        self.raised_grid.query(point - Vec2::splat(Self::REACH), point + Vec2::splat(Self::REACH), |index| {
            let segment = &self.raised_segments[index as usize];
            if found || segment.line as usize == line {
                return;
            }
            let (closest, fraction) = geometry::closest_point_on_segment(point, segment.start, segment.end);
            if closest.distance(point) > self.lines[segment.line as usize].half_width + Self::SIDE_MARGIN {
                return;
            }
            let segment_height = if segment.deck {
                lerp(segment.start_height, segment.end_height, fraction)
            } else {
                height(closest) + lerp(segment.start_height, segment.end_height, fraction)
            };
            found = (segment_height - y).abs() < Self::SAME_LEVEL;
        });
        found
    }

    /// Is `point` over (or beside, within `margin` plus `SPAN_MARGIN`) the corridor of a line
    /// that `line` passes over?
    pub(super) fn over_lower_line(&self, line: usize, point: Vec2, margin: f32) -> bool {
        self.crossings_as_upper[line].iter().any(|&crossing| {
            let crossing = &self.crossings[crossing];
            let (closest, _) = geometry::closest_point_on_segment(point, crossing.lower_segment_ends.0, crossing.lower_segment_ends.1);
            closest.distance(point) < self.lines[crossing.lower].half_width + Self::SPAN_MARGIN + margin
        })
    }
}

/// Which lines take part, how they are tagged and what kinds they are.
fn classify(data: &MapData) -> Vec<Line> {
    let mut lines = Vec::new();
    for (way_index, way) in data.ways.iter().enumerate() {
        let tags = &way.tags;
        let tag = |key: &str| tags.get(key).map(|value| value.as_str());
        let bridge = tag("bridge").is_some_and(|value| value != "no");
        let (kind, half_width, tunnel) = if let Some(style) = road_style(tags) {
            if hidden_tunnel(tags, style.kind) {
                continue;
            }
            let kind = if tag("highway") == Some("steps") { LineKind::Steps } else { LineKind::Road(style.kind) };
            (kind, style.half_width, tag("tunnel") == Some("yes"))
        } else if tags.contains_key("railway") {
            if rail_style(tags).is_none() {
                continue;
            }
            (LineKind::Rail, RAIL_HALF_WIDTH, false)
        } else if let Some(half_width) = waterway_half_width(tags) {
            (LineKind::Water(half_width), half_width, false)
        } else {
            continue;
        };
        let default_level = if bridge {
            1
        } else if tunnel {
            -1
        } else {
            0
        };
        let level = tag("layer").and_then(|layer| layer.trim().parse::<i32>().ok()).unwrap_or(default_level);
        lines.push(Line { way: way_index, kind, half_width, level, bridge, tunnel });
    }
    lines
}

/// Where segments `first_start`-`first_end` and `second_start`-`second_end` cross: the fractions
/// along each.
fn segment_intersection(first_start: Vec2, first_end: Vec2, second_start: Vec2, second_end: Vec2) -> Option<(f32, f32)> {
    let (first, second) = (first_end - first_start, second_end - second_start);
    let denominator = first.perp_dot(second);
    if denominator.abs() < 1e-9 {
        return None;
    }
    let first_fraction = (second_start - first_start).perp_dot(second) / denominator;
    let second_fraction = (second_start - first_start).perp_dot(first) / denominator;
    ((0.0..=1.0).contains(&first_fraction) && (0.0..=1.0).contains(&second_fraction)).then_some((first_fraction, second_fraction))
}

/// The network of lines: OSM nodes shared by roads and railways (waterways do not join it).
struct Network {
    positions: Vec<Vec2>,
    /// per node: the nodes next to it, and how much a lift fades on the way there
    neighbours: Vec<Vec<(usize, f32)>>,
    /// per line: its nodes in the network
    line_nodes: Vec<Vec<usize>>,
}

impl Network {
    fn build(data: &MapData, lines: &[Line]) -> Network {
        let mut node_of_id: HashMap<u64, usize> = HashMap::new();
        let mut positions: Vec<Vec2> = Vec::new();
        let mut neighbours: Vec<Vec<(usize, f32)>> = Vec::new();
        let mut line_nodes: Vec<Vec<usize>> = Vec::with_capacity(lines.len());
        for line in lines {
            let way = &data.ways[line.way];
            let aligned = way.nodes.len() == way.points.len();
            let mut nodes = Vec::with_capacity(way.points.len());
            for (index, point) in way.points.iter().enumerate() {
                let id = if aligned { way.nodes[index] } else { 0 };
                let shared = id != 0 && !line.is_water();
                let mut add_node = || {
                    positions.push(*point);
                    neighbours.push(Vec::new());
                    positions.len() - 1
                };
                let node = if shared { *node_of_id.entry(id).or_insert_with(add_node) } else { add_node() };
                nodes.push(node);
            }
            if !line.is_water() {
                for index in 0..nodes.len().saturating_sub(1) {
                    let (start, end) = (nodes[index], nodes[index + 1]);
                    let fade = line.grade() * positions[start].distance(positions[end]);
                    neighbours[start].push((end, fade));
                    neighbours[end].push((start, fade));
                }
            }
            line_nodes.push(nodes);
        }
        Network { positions, neighbours, line_nodes }
    }
}

/// The places where bridges pass over other lines, and other lines over tunnels.
fn find_crossings(data: &MapData, lines: &[Line], line_nodes: &[Vec<usize>]) -> Vec<Crossing> {
    const GRID_CELL: f32 = 40.0;
    let mut grid = Grid::new(GRID_CELL);
    // (line, segment) of each segment in the grid
    let mut segments: Vec<(u32, u32)> = Vec::new();
    for (line_index, line) in lines.iter().enumerate() {
        let points = &data.ways[line.way].points;
        for segment in 0..points.len() - 1 {
            grid.insert_segment(points[segment], points[segment + 1], segments.len() as u32);
            segments.push((line_index as u32, segment as u32));
        }
    }
    let mut crossings = Vec::new();
    let mut seen: HashSet<(usize, usize, usize, usize)> = HashSet::new();
    for (first_index, first) in lines.iter().enumerate() {
        if !first.bridge && !first.tunnel {
            continue;
        }
        let first_points = &data.ways[first.way].points;
        for first_segment in 0..first_points.len() - 1 {
            let (start, end) = (first_points[first_segment], first_points[first_segment + 1]);
            grid.query(start.min(end), start.max(end), |index| {
                let (second_index, second_segment) = segments[index as usize];
                let (second_index, second_segment) = (second_index as usize, second_segment as usize);
                if second_index == first_index {
                    return;
                }
                let second = &lines[second_index];
                let (upper, lower, upper_segment, lower_segment) = if first.level > second.level {
                    (first_index, second_index, first_segment, second_segment)
                } else if second.level > first.level {
                    (second_index, first_index, second_segment, first_segment)
                } else {
                    return;
                };
                let (upper_line, lower_line) = (&lines[upper], &lines[lower]);
                if !(upper_line.bridge || lower_line.tunnel) || upper_line.is_water() {
                    return;
                }
                if !seen.insert((upper, upper_segment, lower, lower_segment)) {
                    return;
                }
                let upper_points = &data.ways[upper_line.way].points;
                let lower_points = &data.ways[lower_line.way].points;
                // lines that meet at a node are joined, not crossing
                let (upper_nodes, lower_nodes) = (&line_nodes[upper], &line_nodes[lower]);
                let lower_ends = [lower_nodes[lower_segment], lower_nodes[lower_segment + 1]];
                if [upper_nodes[upper_segment], upper_nodes[upper_segment + 1]].iter().any(|node| lower_ends.contains(node)) {
                    return;
                }
                let intersection = segment_intersection(upper_points[upper_segment], upper_points[upper_segment + 1], lower_points[lower_segment], lower_points[lower_segment + 1]);
                if let Some((upper_fraction, lower_fraction)) = intersection {
                    crossings.push(Crossing {
                        upper,
                        lower,
                        lower_segment_ends: (lower_points[lower_segment], lower_points[lower_segment + 1]),
                        upper_segment,
                        upper_fraction,
                        lower_segment,
                        lower_fraction,
                    });
                }
            });
        }
    }
    crossings
}

/// Rounds of lifting and spreading at most (each round may uncover crossings that a lift
/// spreading from another crossing now leaves too low).
const MAX_LIFT_ROUNDS: usize = 6;
/// A lift spreads on only while it raises a node by more than this (m).
const SPREAD_TOLERANCE: f32 = 0.01;
/// Lines lower than this under what they must clear are lifted (m).
const MIN_LIFT: f32 = 0.05;
/// Bridge decks are checked against the ground below every this many metres, apart from this
/// far at their ends, and kept this high above it (m).
const DECK_CHECK_STEP: f32 = 5.0;
const DECK_CHECK_END_MARGIN: f32 = 3.0;
const DECK_GROUND_CLEARANCE: f32 = 0.6;

/// The offset above the ground of every node of the network, such that every upper line clears
/// what it crosses and bridge decks clear the ground they span.
fn solve_offsets(lines: &[Line], network: &Network, crossings: &[Crossing]) -> Vec<f32> {
    let Network { positions, neighbours, line_nodes } = network;
    let node_count = positions.len();
    let ground: Vec<f32> = positions.iter().map(|position| height(*position)).collect();
    // the lifts the crossings ask for, and the offsets once they have spread
    let mut required = vec![0f32; node_count];
    let mut offsets = vec![0f32; node_count];
    // What passes under something stays down there: a ramp spreading along the network (say,
    // from a slip road's bridge back to the motorway it crosses) must not lift it.
    let mut max_offset = vec![f32::MAX; node_count];
    for crossing in crossings {
        let nodes = &line_nodes[crossing.lower];
        if !lines[crossing.lower].bridge {
            max_offset[nodes[crossing.lower_segment]] = 0.0;
            max_offset[nodes[crossing.lower_segment + 1]] = 0.0;
        }
    }
    let height_on_line = |offsets: &[f32], line_index: usize, segment: usize, fraction: f32| -> f32 {
        let line = &lines[line_index];
        let nodes = &line_nodes[line_index];
        let (start, end) = (nodes[segment], nodes[segment + 1]);
        if line.is_water() {
            return height(positions[start].lerp(positions[end], fraction));
        }
        if line.bridge {
            lerp(ground[start] + offsets[start], ground[end] + offsets[end], fraction)
        } else {
            height(positions[start].lerp(positions[end], fraction)) + lerp(offsets[start], offsets[end], fraction)
        }
    };
    for _round in 0..MAX_LIFT_ROUNDS {
        // spread
        offsets.copy_from_slice(&required);
        let mut pending: Vec<usize> = (0..node_count).filter(|node| offsets[*node] > 0.0).collect();
        while let Some(node) = pending.pop() {
            for &(neighbour, fade) in &neighbours[node] {
                let spread = (offsets[node] - fade).min(max_offset[neighbour]);
                if spread > offsets[neighbour] + SPREAD_TOLERANCE {
                    offsets[neighbour] = spread;
                    pending.push(neighbour);
                }
            }
        }
        let mut changed = false;
        let raise = |required: &mut [f32], line_index: usize, segment: usize, lift: f32| {
            let nodes = &line_nodes[line_index];
            for node in [nodes[segment], nodes[segment + 1]] {
                required[node] = required[node].max(offsets[node] + lift);
            }
        };
        for crossing in crossings {
            let lift = height_on_line(&offsets, crossing.lower, crossing.lower_segment, crossing.lower_fraction) + lines[crossing.lower].clearance()
                - height_on_line(&offsets, crossing.upper, crossing.upper_segment, crossing.upper_fraction);
            if lift > MIN_LIFT {
                raise(&mut required, crossing.upper, crossing.upper_segment, lift);
                changed = true;
            }
        }
        // bridge decks stay above the ground they span
        for (line_index, line) in lines.iter().enumerate() {
            if !line.bridge {
                continue;
            }
            let nodes = &line_nodes[line_index];
            for segment in 0..nodes.len() - 1 {
                let (start, end) = (positions[nodes[segment]], positions[nodes[segment + 1]]);
                let length = start.distance(end);
                let steps = (length / DECK_CHECK_STEP).floor() as usize;
                let mut lift = 0f32;
                for step in 1..steps {
                    let fraction = step as f32 / steps as f32;
                    if (fraction * length) < DECK_CHECK_END_MARGIN || ((1.0 - fraction) * length) < DECK_CHECK_END_MARGIN {
                        continue;
                    }
                    lift = lift.max(height(start.lerp(end, fraction)) + DECK_GROUND_CLEARANCE - height_on_line(&offsets, line_index, segment, fraction));
                }
                if lift > MIN_LIFT {
                    raise(&mut required, line_index, segment, lift);
                    changed = true;
                }
            }
        }
        if !changed {
            break;
        }
    }
    offsets
}

/// The profile of every line from the offsets of the network's nodes.
fn build_profiles(data: &MapData, lines: &[Line], line_nodes: &[Vec<usize>], node_offsets: &[f32]) -> Vec<Profile> {
    let mut profiles = Vec::with_capacity(lines.len());
    for (line_index, line) in lines.iter().enumerate() {
        let points = &data.ways[line.way].points;
        let nodes = &line_nodes[line_index];
        let mut offsets: Vec<f32> = nodes.iter().map(|node| if line.is_water() { 0.0 } else { node_offsets[*node] }).collect();
        let mut heights: Vec<f32> = points.iter().zip(&offsets).map(|(point, offset)| height(*point) + offset).collect();
        if line.bridge && points.len() > 2 {
            // a deck spans the whole bridge: no sagging into the valley at inner nodes
            let total = polyline_length(points);
            let (first_height, last_height) = (heights[0], *heights.last().unwrap());
            let mut distance = 0.0;
            for index in 0..points.len() {
                if index > 0 {
                    distance += points[index].distance(points[index - 1]);
                }
                let straight_height = lerp(first_height, last_height, distance / total.max(1e-3));
                if straight_height > heights[index] {
                    heights[index] = straight_height;
                    offsets[index] = straight_height - height(points[index]);
                }
            }
        }
        profiles.push(Profile { offsets, heights, deck: vec![line.bridge; points.len().saturating_sub(1)] });
    }
    profiles
}

/// Works out the elevations of all roads, railways and waterways.
pub fn solve(data: &MapData) -> Elevation {
    let lines = classify(data);
    let line_of_way: HashMap<usize, usize> = lines.iter().enumerate().map(|(index, line)| (line.way, index)).collect();
    let network = Network::build(data, &lines);
    let crossings = find_crossings(data, &lines, &network.line_nodes);
    let node_offsets = solve_offsets(&lines, &network, &crossings);
    let profiles = build_profiles(data, &lines, &network.line_nodes, &node_offsets);

    let mut crossings_as_upper = vec![Vec::new(); lines.len()];
    let mut crossings_as_lower = vec![Vec::new(); lines.len()];
    for (index, crossing) in crossings.iter().enumerate() {
        crossings_as_upper[crossing.upper].push(index);
        crossings_as_lower[crossing.lower].push(index);
    }
    let mut node_heights: HashMap<u64, f32> = HashMap::new();
    for (line, profile) in lines.iter().zip(&profiles) {
        let way = &data.ways[line.way];
        if way.nodes.len() != way.points.len() || line.is_water() {
            continue;
        }
        for (index, id) in way.nodes.iter().enumerate() {
            if profile.offsets[index] > RAISED_OFFSET {
                let highest = node_heights.entry(*id).or_insert(f32::MIN);
                *highest = highest.max(profile.heights[index]);
            }
        }
    }
    const RAISED_GRID_CELL: f32 = 32.0;
    let mut raised_segments = Vec::new();
    let mut raised_grid = Grid::new(RAISED_GRID_CELL);
    for (line_index, (line, profile)) in lines.iter().zip(&profiles).enumerate() {
        if line.is_water() || !profile.raised() {
            continue;
        }
        let points = &data.ways[line.way].points;
        for segment in 0..points.len() - 1 {
            let deck = profile.deck[segment];
            if !deck && profile.offsets[segment] <= RAISED_OFFSET && profile.offsets[segment + 1] <= RAISED_OFFSET {
                continue;
            }
            let (start_height, end_height) =
                if deck { (profile.heights[segment], profile.heights[segment + 1]) } else { (profile.offsets[segment], profile.offsets[segment + 1]) };
            raised_grid.insert_segment(points[segment], points[segment + 1], raised_segments.len() as u32);
            raised_segments.push(RaisedSegment { line: line_index as u32, start: points[segment], end: points[segment + 1], start_height, end_height, deck });
        }
    }
    let raised_count = profiles.iter().filter(|profile| profile.raised()).count();
    println!("elevation: {} lines, {} crossings, {} raised", lines.len(), crossings.len(), raised_count);
    Elevation { lines, line_of_way, profiles, crossings, crossings_as_upper, crossings_as_lower, node_heights, raised_segments, raised_grid }
}
