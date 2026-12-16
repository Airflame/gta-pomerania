//! Station underpasses: the footway tunnels under the tracks that mapped steps lead down into from
//! the platforms. `mark` has the world build them as it builds the tunnels of roads (the tracks
//! above them raised onto decks). `build` turns the mapped steps onto the platforms into stairs:
//! sunk into the platform (a stairwell, cut out of it) where they go down inside it to an
//! underpass, or beside it where they lead off it. It also opens the platforms' sides where an
//! underpass runs under them and lines the passage under each platform with walls.

use super::platform::Platform;
use super::ramps::{Ramp, LANDING};
use super::stations::mapped_outlines;
use super::STANDING_DEPTH;
use crate::geometry::{self, segment_intersection};
use crate::osm::{tag, MapData};
use crate::terrain::height;
use crate::world::elevation;
use crate::world::perp;
use crate::world::roads::{hidden_tunnel, road_style};
use crate::world::style::parse_number;
use macroquad::math::Vec2;
use std::collections::{HashMap, HashSet};

/// The tag `mark` puts on the footway tunnels of station underpasses. These are built like the
/// tunnels of roads; other footway tunnels are left out of the world.
pub const UNDERPASS_TAG: &str = "gta:station_underpass";
/// The passage under a platform is this wide either side of its middle, m.
pub const PASSAGE_HALF_WIDTH: f32 = 1.8;
/// Stairs are this wide either side of their middle unless tagged with a width, and within
/// these bounds, m.
const STAIRS_HALF_WIDTH: f32 = 1.2;
const MIN_STAIRS_HALF_WIDTH: f32 = 0.6;
const MAX_STAIRS_HALF_WIDTH: f32 = 2.0;
/// A stairwell keeps this far in from the platform's edges, m.
const STAIRWELL_EDGE_INSET: f32 = 0.4;
/// Stairs shorter than this (once the passage under them is left clear) are left out, m, and so
/// are those that go down less than this, m.
const MIN_FLIGHT: f32 = 2.0;
const MIN_DROP: f32 = 0.5;
/// An underpass is built where the tracks over it stand at least this high above the ground
/// without it, m; the ways within this distance of it decide how high, m.
const MIN_TRACK_RISE: f32 = 2.0;
const SOLVE_REACH: f32 = 800.0;
/// A stairwell meets a passage when its foot is this near the passage's middle line, m.
const MEETING_REACH: f32 = PASSAGE_HALF_WIDTH + 0.5;
/// A dead end reaches this much past the side of the widest stairwell coming down at it, m.
const DEAD_END_ROOM: f32 = 0.2;

/// A wall along the passage under a platform, from the ground up to the platform's top.
#[derive(Clone, Copy, Debug)]
pub struct PassageWall {
    pub start: Vec2,
    pub end: Vec2,
    /// the platform above it (an index into `RailwayScenery::platforms`)
    pub platform: u32,
    /// unit direction from the wall into the passage
    pub inwards: Vec2,
}

/// The stairs and passage walls of the platforms, and the platforms that have mapped stairs.
pub(super) struct Underpasses {
    pub stairs: Vec<Ramp>,
    pub walls: Vec<PassageWall>,
    pub platforms_with_stairs: HashSet<usize>,
}

/// Marks with `UNDERPASS_TAG` the footway tunnels that mapped steps from a platform lead to, and
/// the tunnels joined to them, where the tracks over them already stand high above the ground.
/// (The world cannot sink a passage below the ground: it lifts what crosses over it, which
/// elsewhere would put a hump in the line through the station.)
pub fn mark(data: &mut MapData) {
    let outlines = mapped_outlines(data);
    let on_platform = |point: Vec2| outlines.iter().any(|outline| geometry::point_in_polygon(point, outline));
    // the ways of the footway tunnels at each node
    let mut tunnels_at: HashMap<u64, Vec<usize>> = HashMap::new();
    for (index, way) in data.ways.iter().enumerate() {
        let tunnel = tag(&way.tags, "tunnel") == "yes" && road_style(&way.tags).is_some_and(|style| hidden_tunnel(&way.tags, style.kind));
        if tunnel {
            for node in &way.nodes {
                tunnels_at.entry(*node).or_default().push(index);
            }
        }
    }
    let starts: Vec<usize> = data
        .ways
        .iter()
        .filter(|way| tag(&way.tags, "highway") == "steps" && way.points.iter().any(|point| on_platform(*point)))
        .flat_map(|way| way.nodes.iter().filter_map(|node| tunnels_at.get(node)).flatten().copied())
        .collect();
    // the networks of joined tunnels
    let mut marked = HashSet::new();
    let mut networks: Vec<Vec<usize>> = Vec::new();
    for start in starts {
        let mut network = Vec::new();
        let mut queue = vec![start];
        while let Some(index) = queue.pop() {
            if marked.insert(index) {
                network.push(index);
                queue.extend(data.ways[index].nodes.iter().filter_map(|node| tunnels_at.get(node)).flatten().copied());
            }
        }
        if !network.is_empty() {
            networks.push(network);
        }
    }
    for network in networks {
        if tracks_stand_high(data, &network) {
            for index in network {
                data.ways[index].tags.insert(UNDERPASS_TAG.to_string(), "yes".to_string());
            }
        }
    }
}

/// Do the tracks over the tunnels of `network` (way indices) stand `MIN_TRACK_RISE` above the
/// ground everywhere (as the world lifts them without the tunnels)? Worked out on the ways
/// around the tunnels only, as what lifts a line there lies within `SOLVE_REACH`.
fn tracks_stand_high(data: &MapData, network: &[usize]) -> bool {
    let (low, high) = geometry::bounds_of(network.iter().flat_map(|index| data.ways[*index].points.iter().copied()));
    let (low, high) = (low - Vec2::splat(SOLVE_REACH), high + Vec2::splat(SOLVE_REACH));
    let nearby: Vec<u32> = (0..data.ways.len() as u32)
        .filter(|index| data.ways[*index as usize].points.iter().any(|point| point.cmpge(low).all() && point.cmple(high).all()))
        .collect();
    let local = data.subset(&nearby, &[], &[]);
    let elevation = elevation::solve(&local);
    let mut rises = Vec::new();
    for tunnel in network {
        for pair in data.ways[*tunnel].points.windows(2) {
            for (index, way) in local.ways.iter().enumerate().filter(|(_, way)| tag(&way.tags, "railway") == "rail") {
                let Some(line) = elevation.line_of(index) else { continue };
                let offsets = &elevation.profiles[line].offsets;
                for (segment, rail) in way.points.windows(2).enumerate() {
                    if let Some((_, fraction)) = segment_intersection(pair[0], pair[1], rail[0], rail[1]) {
                        rises.push(offsets[segment] + (offsets[segment + 1] - offsets[segment]) * fraction);
                    }
                }
            }
        }
    }
    !rises.is_empty() && rises.iter().all(|rise| *rise >= MIN_TRACK_RISE)
}

/// The stairs of the mapped steps onto `platforms`, cutting stairwells out of them and opening
/// their sides over the underpasses; and the walls of the passages under them.
pub(super) fn build(data: &MapData, platforms: &mut [Platform]) -> Underpasses {
    let underpasses: Vec<&[Vec2]> = data.ways.iter().filter(|way| way.tags.contains_key(UNDERPASS_TAG)).map(|way| way.points.as_slice()).collect();
    let underpass_nodes: HashSet<u64> = data.ways.iter().filter(|way| way.tags.contains_key(UNDERPASS_TAG)).flat_map(|way| way.nodes.iter().copied()).collect();
    for platform in platforms.iter_mut() {
        for points in &underpasses {
            platform.open_for(points, PASSAGE_HALF_WIDTH);
        }
    }
    let mut stairs = Vec::new();
    let mut platforms_with_stairs = HashSet::new();
    for way in data.ways.iter().filter(|way| tag(&way.tags, "highway") == "steps" && way.points.len() >= 2) {
        let ends = [(way.points[0], way.nodes[0]), (*way.points.last().unwrap(), *way.nodes.last().unwrap())];
        let half_width = way
            .tags
            .get("width")
            .and_then(|width| parse_number(width))
            .map_or(STAIRS_HALF_WIDTH, |width| width * 0.5)
            .clamp(MIN_STAIRS_HALF_WIDTH, MAX_STAIRS_HALF_WIDTH);
        for (index, platform) in platforms.iter_mut().enumerate() {
            let inside = ends.map(|(point, _)| platform.within_outline(point));
            let flight = match inside {
                [true, true] => stairwell(platform, ends, &underpass_nodes, half_width),
                [true, false] => stairs_off(platform, &way.points, half_width),
                [false, true] => stairs_off(platform, &way.points.iter().rev().copied().collect::<Vec<_>>(), half_width),
                [false, false] => None,
            };
            if let Some(flight) = flight {
                if flight.sunken {
                    platform.holes.push(flight.corners().to_vec());
                }
                stairs.push(flight);
                platforms_with_stairs.insert(index);
            }
        }
    }
    let corridors = corridors(data, &stairs);
    let walls = platforms.iter().enumerate().flat_map(|(index, platform)| passage_walls(index as u32, platform, &corridors, &stairs)).collect();
    Underpasses { stairs, walls, platforms_with_stairs }
}

/// Stairs sunk into the platform from the end of `ends` away from an underpass down to the end
/// at it, stopping at the side of the passage. None if neither end is at an underpass, or the
/// flight does not fit.
fn stairwell(platform: &Platform, ends: [(Vec2, u64); 2], underpass_nodes: &HashSet<u64>, half_width: f32) -> Option<Ramp> {
    let at_underpass = ends.map(|(_, node)| underpass_nodes.contains(&node));
    let (top, bottom) = match at_underpass {
        [false, true] => (ends[0].0, ends[1].0),
        [true, false] => (ends[1].0, ends[0].0),
        _ => return None,
    };
    let length = top.distance(bottom);
    if length - PASSAGE_HALF_WIDTH < MIN_FLIGHT {
        return None;
    }
    let foot = bottom + (top - bottom) / length * PASSAGE_HALF_WIDTH;
    // narrow enough to stay inside the platform, and moved across towards its middle as far as
    // it needs to (steps are often mapped a little off)
    let middle = (top + foot) * 0.5;
    let (section_middle, section_half_width) = platform.cross_section(platform.along(middle))?;
    let across = perp(platform.axis);
    let half_width = half_width.min(section_half_width - STAIRWELL_EDGE_INSET);
    let offset = (middle - section_middle).dot(across);
    let room = (section_half_width - STAIRWELL_EDGE_INSET - half_width).max(0.0);
    let shift = across * (offset.clamp(-room, room) - offset);
    let (top, foot) = (top + shift, foot + shift);
    let (top_height, foot_height) = (platform.top_at(top), height(foot) + STANDING_DEPTH);
    (half_width >= MIN_STAIRS_HALF_WIDTH && top_height - foot_height >= MIN_DROP).then_some(Ramp { top, foot, half_width, top_height, foot_height, stairs: true, sunken: true, landing: 0.0 })
}

/// Stairs down from the platform's edge along `points` (starting inside the platform) to their
/// last point. None if they do not leave the platform, or do not go down.
fn stairs_off(platform: &Platform, points: &[Vec2], half_width: f32) -> Option<Ramp> {
    let count = platform.outline.len();
    // where the steps leave the platform
    let top = points.windows(2).find_map(|pair| {
        (0..count).find_map(|index| {
            let (fraction, _) = segment_intersection(pair[0], pair[1], platform.outline[index], platform.outline[(index + 1) % count])?;
            Some(pair[0].lerp(pair[1], fraction))
        })
    })?;
    let foot = *points.last()?;
    let (top_height, foot_height) = (platform.top_at(top), height(foot) + STANDING_DEPTH);
    (top.distance(foot) >= MIN_FLIGHT && top_height - foot_height >= MIN_DROP).then_some(Ramp { top, foot, half_width, top_height, foot_height, stairs: true, sunken: false, landing: LANDING })
}

/// A stretch of an underpass: its ends, and whether each end is a dead end (joined to no other
/// underpass).
struct Corridor {
    start: Vec2,
    end: Vec2,
    dead_ends: [bool; 2],
}

/// The stretches of the underpasses, one per segment of their ways. A dead end reaches on past
/// the feet of the stairwells that come down at it.
fn corridors(data: &MapData, stairs: &[Ramp]) -> Vec<Corridor> {
    let ways: Vec<_> = data.ways.iter().filter(|way| way.tags.contains_key(UNDERPASS_TAG) && way.points.len() >= 2).collect();
    let mut ways_at: HashMap<u64, usize> = HashMap::new();
    for way in &ways {
        for node in &way.nodes {
            *ways_at.entry(*node).or_default() += 1;
        }
    }
    let dead_end = |node: u64| ways_at.get(&node).copied().unwrap_or(0) <= 1;
    let mut corridors = Vec::new();
    for way in ways {
        let last = way.points.len() - 2;
        for (index, pair) in way.points.windows(2).enumerate() {
            let dead_ends = [index == 0 && dead_end(way.nodes[0]), index == last && dead_end(way.nodes[last + 1])];
            let direction = (pair[1] - pair[0]).normalize_or_zero();
            let room = |point: Vec2| {
                let meeting = stairs.iter().filter(|flight| flight.sunken && (flight.foot + flight.direction() * PASSAGE_HALF_WIDTH).distance(point) < MEETING_REACH);
                meeting.map(|flight| flight.half_width + DEAD_END_ROOM).fold(0.0, f32::max)
            };
            let start = if dead_ends[0] { pair[0] - direction * room(pair[0]) } else { pair[0] };
            let end = if dead_ends[1] { pair[1] + direction * room(pair[1]) } else { pair[1] };
            corridors.push(Corridor { start, end, dead_ends });
        }
    }
    corridors
}

/// The stretch of the line from `start` to `end` (as fractions of it) inside the corridor, if any
/// (its edges excluded).
fn inside_corridor(start: Vec2, end: Vec2, corridor: &Corridor) -> Option<(f32, f32)> {
    let length = corridor.start.distance(corridor.end);
    if length < 1e-3 {
        return None;
    }
    let direction = (corridor.end - corridor.start) / length;
    let across = perp(direction);
    let (mut from, mut to) = (0.0f32, 1.0f32);
    // each bound as (the value at `start`, its change along the line, the lowest and highest allowed)
    let half_width = PASSAGE_HALF_WIDTH - 1e-3;
    let bounds = [
        ((start - corridor.start).dot(direction), (end - start).dot(direction), 0.0, length),
        ((start - corridor.start).dot(across), (end - start).dot(across), -half_width, half_width),
    ];
    for (value, change, low, high) in bounds {
        if change.abs() < 1e-6 {
            if value <= low || value >= high {
                return None;
            }
            continue;
        }
        let (enter, leave) = ((low - value) / change, (high - value) / change);
        from = from.max(enter.min(leave));
        to = to.min(enter.max(leave));
    }
    (to - from > 1e-4).then_some((from, to))
}

/// `stretch` (from, to) with the `gaps` taken out of it.
fn without(stretch: (f32, f32), mut gaps: Vec<(f32, f32)>) -> Vec<(f32, f32)> {
    gaps.sort_by(|(from_a, _), (from_b, _)| from_a.total_cmp(from_b));
    let (mut start, end) = stretch;
    let mut pieces = Vec::new();
    for (gap_from, gap_to) in gaps {
        if gap_from > start {
            pieces.push((start, gap_from.min(end)));
        }
        start = start.max(gap_to);
    }
    if end > start {
        pieces.push((start, end));
    }
    pieces.retain(|(from, to)| to - from > 1e-3);
    pieces
}

/// The walls along both sides of the underpasses where they run under `platform` (number
/// `index`), open where a stairwell comes down into the passage or another passage joins it, and
/// across the dead ends.
fn passage_walls(index: u32, platform: &Platform, corridors: &[Corridor], stairs: &[Ramp]) -> Vec<PassageWall> {
    let mut walls = Vec::new();
    let count = platform.outline.len();
    for (number, corridor) in corridors.iter().enumerate() {
        let (start, end) = (corridor.start, corridor.end);
        let length = start.distance(end);
        if length < 1e-3 {
            continue;
        }
        let direction = (end - start) / length;
        let across = perp(direction);
        let others = || corridors.iter().enumerate().filter(move |(other, _)| *other != number).map(|(_, other)| other);
        // the stretches of the segment under the platform
        let mut fractions = vec![0.0, 1.0];
        for corner in 0..count {
            if let Some((fraction, _)) = segment_intersection(start, end, platform.outline[corner], platform.outline[(corner + 1) % count]) {
                fractions.push(fraction);
            }
        }
        fractions.sort_by(f32::total_cmp);
        for stretch in fractions.windows(2) {
            let (from, to) = (stretch[0] * length, stretch[1] * length);
            if to - from < 1e-3 || !platform.within_outline(start + direction * ((from + to) * 0.5)) {
                continue;
            }
            for side in [-1.0f32, 1.0] {
                let offset = across * (side * PASSAGE_HALF_WIDTH);
                let (line_start, line_end) = (start + offset, end + offset);
                // where stairwells on this side come down, and where other passages join
                let stairwells = stairs
                    .iter()
                    .filter(|flight| flight.sunken && (flight.top - start).dot(across) * side > 0.0)
                    .filter(|flight| geometry::closest_point_on_segment(flight.foot, start, end).0.distance(flight.foot) < MEETING_REACH)
                    .map(|flight| {
                        let [.., foot_right, foot_left] = flight.corners();
                        let (along_a, along_b) = ((foot_right - start).dot(direction), (foot_left - start).dot(direction));
                        (along_a.min(along_b), along_a.max(along_b))
                    });
                let joins = others().filter_map(|other| inside_corridor(line_start, line_end, other)).map(|(gap_from, gap_to)| (gap_from * length, gap_to * length));
                for (wall_from, wall_to) in without((from, to), stairwells.chain(joins).collect()) {
                    walls.push(PassageWall { start: line_start + direction * wall_from, end: line_start + direction * wall_to, platform: index, inwards: -across * side });
                }
            }
        }
        for (dead_end, point, inwards) in [(corridor.dead_ends[0], start, direction), (corridor.dead_ends[1], end, -direction)] {
            if dead_end && platform.within_outline(point) {
                let half = across * PASSAGE_HALF_WIDTH;
                walls.push(PassageWall { start: point - half, end: point + half, platform: index, inwards });
            }
        }
    }
    walls
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::osm::Way;

    /// A way of `kind` (key, value) through these nodes and points.
    fn way(nodes: &[u64], points: &[(f32, f32)], pairs: &[(&str, &str)]) -> Way {
        let tags = pairs.iter().map(|(key, value)| (key.to_string(), value.to_string())).collect();
        Way { nodes: nodes.to_vec(), points: points.iter().map(|&point| Vec2::from(point)).collect(), tags }
    }

    /// The total length of the walls along the line x = `x` (or y = `y`).
    fn wall_length(walls: &[PassageWall], on_line: impl Fn(Vec2) -> bool) -> f32 {
        walls.iter().filter(|wall| on_line(wall.start) && on_line(wall.end)).map(|wall| wall.start.distance(wall.end)).sum()
    }

    #[test]
    fn a_stairwell_comes_down_into_a_passage_walled_and_closed_at_its_end() {
        // a platform 100 m long and 8 m wide along x, 5 m up; a passage under it from the south
        // up to its middle line at x 50, and steps down along the platform to the passage's end
        let mut platforms = vec![Platform::level(vec![Vec2::new(0.0, -4.0), Vec2::new(100.0, -4.0), Vec2::new(100.0, 4.0), Vec2::new(0.0, 4.0)], 5.0)];
        let data = MapData {
            ways: vec![
                way(&[1, 2], &[(50.0, 20.0), (50.0, 0.0)], &[("highway", "footway"), ("tunnel", "yes"), (UNDERPASS_TAG, "yes")]),
                way(&[3, 2], &[(38.0, 0.0), (50.0, 0.0)], &[("highway", "steps")]),
            ],
            areas: Vec::new(),
            points: Vec::new(),
            borders: Vec::new(),
        };
        let built = build(&data, &mut platforms);
        assert_eq!(built.stairs.len(), 1);
        let flight = &built.stairs[0];
        // from the platform's top down to the side of the passage
        assert!(flight.sunken && flight.landing == 0.0);
        assert!(flight.foot.distance(Vec2::new(50.0 - PASSAGE_HALF_WIDTH, 0.0)) < 1e-3, "{flight:?}");
        assert!((flight.top_height - platforms[0].top_at(flight.top)).abs() < 1e-5);
        assert_eq!(platforms[0].holes.len(), 1);
        assert!(!platforms[0].contains(Vec2::new(44.0, 0.0)) && platforms[0].within_outline(Vec2::new(44.0, 0.0)));
        // the south side is open where the passage comes in
        assert_eq!(platforms[0].openings.len(), 1);
        // the west wall from the platform's edge (y 4) on past the end, open where the stairs come
        // down (y -1.2..1.2); the east wall whole; the end closed past the foot of the stairs
        let (west, east) = (50.0 - PASSAGE_HALF_WIDTH, 50.0 + PASSAGE_HALF_WIDTH);
        let end = -(flight.half_width + DEAD_END_ROOM);
        let walls = &built.walls;
        assert!((wall_length(walls, |point| (point.x - west).abs() < 1e-3) - (4.0 - flight.half_width + (-end - flight.half_width))).abs() < 1e-3, "{walls:?}");
        assert!((wall_length(walls, |point| (point.x - east).abs() < 1e-3) - (4.0 - end)).abs() < 1e-3, "{walls:?}");
        assert!((wall_length(walls, |point| (point.y - end).abs() < 1e-3) - PASSAGE_HALF_WIDTH * 2.0).abs() < 1e-3, "{walls:?}");
        assert!(built.platforms_with_stairs.contains(&0));
    }

    #[test]
    fn joined_passages_leave_each_other_open() {
        let corridor = Corridor { start: Vec2::new(0.0, -10.0), end: Vec2::new(0.0, 10.0), dead_ends: [false, false] };
        // a wall running across it is cut where it crosses, and one beside it is left whole
        let across = inside_corridor(Vec2::new(-10.0, 0.0), Vec2::new(10.0, 0.0), &corridor).unwrap();
        assert!((across.0 * 20.0 - (10.0 - PASSAGE_HALF_WIDTH)).abs() < 1e-2 && (across.1 * 20.0 - (10.0 + PASSAGE_HALF_WIDTH)).abs() < 1e-2, "{across:?}");
        assert!(inside_corridor(Vec2::new(PASSAGE_HALF_WIDTH, -5.0), Vec2::new(PASSAGE_HALF_WIDTH, 5.0), &corridor).is_none());
        assert_eq!(without((0.0, 10.0), vec![(6.0, 7.0), (2.0, 3.0)]), vec![(0.0, 2.0), (3.0, 6.0), (7.0, 10.0)]);
        assert_eq!(without((0.0, 10.0), vec![(-1.0, 11.0)]), Vec::<(f32, f32)>::new());
    }
}
