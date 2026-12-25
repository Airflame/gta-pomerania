//! Building the linear features (roads, railways, waterways): ground ribbons, markings, lamps,
//! bridges and tunnels, the road segments for lookups and the lines of the 2D map, in parallel
//! parts that are joined in order.

use super::chunks::{Chunks, Keep};
use super::elevation::{Elevation, Profile, RAISED_OFFSET};
use super::map2d::{label_rank, MapLine};
use super::road_details::{manholes, zebra_crossings};
use super::ribbons::{dashed, line_lights, ribbon, Cuts, DashPattern};
use super::roads::{hidden_tunnel, oneway, rail_style, road_style, unpaved, waterway_half_width, RailStyle, RoadKind, RoadSegment, RoadStyle};
use super::street_lamps::street_lamps;
use super::structures::{self, Barrier, Deck};
use super::style::WATER_COLOR;
use crate::geometry;
use crate::osm::{MapData, Tags, Way};
use crate::parallel;
use crate::render::{GroundCover, MATERIAL_GLOW, MATERIAL_TINT, MATERIAL_WATER, MATERIAL_WET};
use crate::scenery::mielno;
use macroquad::math::Vec2;
use std::collections::{HashMap, HashSet};

/// Number of buildings per cell of the map: streets in built-up areas get pavements.
pub(super) struct Density(HashMap<(i32, i32), u32>);

impl Density {
    const CELL_SIZE: f32 = 80.0;
    /// Built up: at least this many buildings in the 3 x 3 cells around a point.
    const URBAN_BUILDINGS: u32 = 8;

    fn cell(point: Vec2) -> (i32, i32) {
        ((point.x / Self::CELL_SIZE).floor() as i32, (point.y / Self::CELL_SIZE).floor() as i32)
    }

    pub(super) fn of_buildings(data: &MapData) -> Density {
        let mut counts = HashMap::new();
        for area in data.areas.iter().filter(|area| area.tags.contains_key("building")) {
            if let Some(corner) = area.outer.first() {
                *counts.entry(Self::cell(*corner)).or_insert(0) += 1;
            }
        }
        Density(counts)
    }

    /// Is `point` in a built-up area?
    pub(super) fn urban(&self, point: Vec2) -> bool {
        let (column, row) = Self::cell(point);
        let neighbourhood = (-1..=1).flat_map(|column_step| (-1..=1).map(move |row_step| (column + column_step, row + row_step)));
        let buildings: u32 = neighbourhood.map(|cell| self.0.get(&cell).copied().unwrap_or(0)).sum();
        buildings >= Self::URBAN_BUILDINGS
    }
}

/// Street names, each stored once.
#[derive(Default)]
pub(super) struct StreetNames {
    pub(super) list: Vec<String>,
    index: HashMap<String, u32>,
}

impl StreetNames {
    pub(super) fn intern(&mut self, name: &str) -> u32 {
        if let Some(index) = self.index.get(name) {
            return *index;
        }
        let index = self.list.len() as u32;
        self.list.push(name.to_string());
        self.index.insert(name.to_string(), index);
        index
    }
}

/// A raised road or railway (on a bridge or a ramp) that vehicles can drive on.
pub struct Surface {
    pub points: Vec<Vec2>,
    pub profile: Profile,
}

/// A raised segment of a surface, with its half width (indexed in a grid).
#[derive(Clone, Copy)]
pub struct SurfaceSegment {
    pub surface: u32,
    pub segment: u32,
    pub half_width: f32,
}

/// What the roads, railways and waterways in a range of ways add to the world.
#[derive(Default)]
pub(super) struct LinesPart {
    pub(super) chunks: Chunks,
    pub(super) barriers: Vec<Barrier>,
    pub(super) surfaces: Vec<Surface>,
    pub(super) surface_segments: Vec<SurfaceSegment>,
    pub(super) road_segments: Vec<RoadSegment>,
    pub(super) map_lines: Vec<MapLine>,
    /// pieces of named streets, for the map labels: (most important kind, polylines)
    pub(super) named: HashMap<u32, (RoadKind, Vec<Vec<Vec2>>)>,
    pub(super) road_count: usize,
}

impl LinesPart {
    /// Adds the raised parts of a line to the drivable surfaces.
    fn add_surface(&mut self, points: &[Vec2], profile: &Profile, half_width: f32) {
        if !profile.raised() {
            return;
        }
        for segment in 0..points.len() - 1 {
            if profile.deck[segment] || profile.offsets[segment] > RAISED_OFFSET || profile.offsets[segment + 1] > RAISED_OFFSET {
                self.surface_segments.push(SurfaceSegment { surface: self.surfaces.len() as u32, segment: segment as u32, half_width });
            }
        }
        self.surfaces.push(Surface { points: points.to_vec(), profile: profile.clone() });
    }

    /// Adds a piece of a named street, keeping the most important kind of road for the name.
    fn add_named(&mut self, name: u32, kind: RoadKind, pieces: impl IntoIterator<Item = Vec<Vec2>>) {
        let (named_kind, lines) = self.named.entry(name).or_insert((kind, Vec::new()));
        if label_rank(kind) < label_rank(*named_kind) {
            *named_kind = kind;
        }
        lines.extend(pieces);
    }

    /// Appends the next part (in way order), apart from its chunks.
    fn append(&mut self, part: LinesPart) {
        self.barriers.extend(part.barriers);
        let first_surface = self.surfaces.len() as u32;
        self.surfaces.extend(part.surfaces);
        self.surface_segments.extend(part.surface_segments.into_iter().map(|segment| SurfaceSegment { surface: segment.surface + first_surface, ..segment }));
        self.road_segments.extend(part.road_segments);
        self.map_lines.extend(part.map_lines);
        for (name, (kind, lines)) in part.named {
            self.add_named(name, kind, lines);
        }
        self.road_count += part.road_count;
    }
}

/// Read-only inputs for building the linear features.
pub(super) struct LinesContext<'a> {
    pub(super) data: &'a MapData,
    pub(super) elevation: &'a Elevation,
    pub(super) density: &'a Density,
    /// street name of each way
    pub(super) way_names: &'a [Option<u32>],
    /// the roads meeting at each junction (see `road_junctions`)
    pub(super) junctions: &'a HashMap<u64, Vec<u32>>,
    /// the nodes where footways cross roads (see `road_details::crossing_nodes`)
    pub(super) crossings: &'a HashSet<u64>,
}

/// Priority at a junction: a road's markings stop on roads of the same or a higher class.
fn junction_priority(kind: RoadKind) -> u8 {
    match kind {
        RoadKind::Major => 3,
        RoadKind::Minor => 2,
        RoadKind::Living => 1,
        _ => 0,
    }
}

/// The drawn roads cars drive on (see `RoadKind::drivable`): half width and kind.
fn junction_road(tags: &Tags) -> Option<(f32, RoadKind)> {
    let style = road_style(tags)?;
    (style.kind.drivable() && !hidden_tunnel(tags, style.kind)).then_some((style.half_width, style.kind))
}

/// The OSM nodes where two or more drivable roads meet, with the ways meeting there.
pub(super) fn road_junctions(data: &MapData) -> HashMap<u64, Vec<u32>> {
    let mut ways_at_node: HashMap<u64, Vec<u32>> = HashMap::new();
    for (way_index, way) in data.ways.iter().enumerate() {
        if junction_road(&way.tags).is_none() {
            continue;
        }
        for &node in way.nodes.iter().filter(|&&node| node != 0) {
            let ways = ways_at_node.entry(node).or_default();
            if ways.last() != Some(&(way_index as u32)) {
                ways.push(way_index as u32);
            }
        }
    }
    ways_at_node.retain(|_, ways| {
        ways.sort_unstable();
        ways.dedup();
        ways.len() >= 2
    });
    ways_at_node
}

/// The asphalt of the other roads at the junctions of road `way_index` that its markings must
/// not cross: those of priority `min_priority` or higher, within reach of the markings near each
/// junction.
pub(super) fn junction_cuts(data: &MapData, junctions: &HashMap<u64, Vec<u32>>, way_index: usize, min_priority: u8) -> Cuts {
    /// Stretches of the other roads this close to the junction count.
    const REACH: f32 = 30.0;
    let way = &data.ways[way_index];
    let mut cuts = Cuts::default();
    for (index, node) in way.nodes.iter().enumerate() {
        let Some(ways) = junctions.get(node) else { continue };
        let junction = way.points[index];
        for &other_index in ways.iter().filter(|&&other_index| other_index as usize != way_index) {
            let other = &data.ways[other_index as usize];
            let Some((half_width, _)) = junction_road(&other.tags).filter(|(_, kind)| junction_priority(*kind) >= min_priority) else { continue };
            for segment in other.points.windows(2) {
                // the band ends square at the junction itself, round elsewhere
                let (start, end) = if segment[1].distance_squared(junction) < 1e-4 { (segment[1], segment[0]) } else { (segment[0], segment[1]) };
                if start.distance_squared(junction) < 1e-4 {
                    cuts.add(start, end, half_width);
                } else if geometry::closest_point_on_segment(junction, start, end).0.distance(junction) < REACH {
                    // a stretch past the junction: round at both ends
                    cuts.add(start, end, half_width);
                    cuts.add(end, start, half_width);
                }
            }
        }
    }
    cuts
}

const RESORT_PEDESTRIAN_COLOR: [u8; 3] = [232, 204, 178];
const RESORT_FOOTPATH_COLOR: [u8; 3] = [222, 196, 176];
/// Pavements beside urban streets: this wide, this high, and their kerbs.
pub(super) const PAVEMENT_WIDTH: f32 = 2.3;
pub(super) const PAVEMENT_LIFT: f32 = 0.31;
const PAVEMENT_COLOR: [u8; 3] = [176, 160, 176];
const KERB_WIDTH: f32 = 0.25;
const KERB_LIFT: f32 = 0.33;
const KERB_COLOR: [u8; 3] = [206, 198, 210];
/// Neon trim on the parapets of major road bridges, and their edge lines (gold in Mielno).
const NEON_TRIM_COLOR: [u8; 3] = [255, 70, 180];
const RESORT_TRIM_COLOR: [u8; 3] = [255, 196, 70];
/// The strips of light along tunnels (and station underpasses).
pub const TUNNEL_LIGHT_COLOR: [u8; 3] = [120, 230, 255];
/// Lamps: on major roads at least this wide, on both sides of those at least the next wide.
const MIN_LIT_MAJOR_HALF_WIDTH: f32 = 3.0;
const MIN_TWO_SIDED_LAMPS_HALF_WIDTH: f32 = 5.0;
const MAJOR_LAMP_SPACING: f32 = 36.0;
const MINOR_LAMP_SPACING: f32 = 48.0;
/// Markings lie this high above the road.
const MARKING_LIFT: f32 = 0.04;
/// Centre lines on two-way roads at least this wide.
const MIN_CENTRE_LINE_HALF_WIDTH: f32 = 2.9;
const CENTRE_LINE_DASH: f32 = 3.0;
const CENTRE_LINE_GAP: f32 = 6.0;
const CENTRE_LINE_COLOR: [u8; 3] = [255, 196, 110];
/// Edge lines on major roads at least this wide, this far inside the edge (solid: long dashes
/// with hardly a gap).
const MIN_EDGE_LINES_HALF_WIDTH: f32 = 5.0;
const EDGE_LINE_INSET: f32 = 0.4;
const EDGE_LINE_DASH: f32 = 50.0;
const EDGE_LINE_GAP: f32 = 0.01;

/// The 2D map's colour and width of a road.
fn road_map_line(kind: RoadKind, half_width: f32) -> ([u8; 3], f32) {
    match kind {
        RoadKind::Major => ([255, 64, 176], (half_width * 2.0).max(9.0)),
        RoadKind::Minor | RoadKind::Living => ([110, 214, 255], (half_width * 2.0).max(6.0)),
        RoadKind::Service => ([104, 112, 180], 4.0),
        RoadKind::Cycle => ([200, 90, 220], 2.5),
        _ => ([120, 96, 150], 2.5),
    }
}

/// Does a road whose middle point is `middle` have pavements?
pub(super) fn has_pavement(kind: RoadKind, density: &Density, middle: Vec2) -> bool {
    matches!(kind, RoadKind::Major | RoadKind::Minor) && density.urban(middle)
}

/// A road: its surface (and pavements in town), bridges and tunnels, lamps and markings, the
/// segments for lookups, the street name and the 2D map's lines.
fn road_feature(part: &mut LinesPart, context: &LinesContext, way_index: usize, line: Option<usize>, profile: &Profile, style: RoadStyle) {
    let way = &context.data.ways[way_index];
    let tags = &way.tags;
    let RoadStyle { half_width, color, lift, kind, cover } = style;
    if hidden_tunnel(tags, kind) {
        return;
    }
    part.road_count += 1;
    let points = &way.points;
    let middle = points[points.len() / 2];
    let resort = mielno::in_resort(middle);
    let color = match kind {
        RoadKind::Pedestrian if resort => RESORT_PEDESTRIAN_COLOR,
        RoadKind::Foot if resort => RESORT_FOOTPATH_COLOR,
        _ => color,
    };
    let material = if kind.drivable() && !unpaved(cover) { MATERIAL_WET } else { MATERIAL_TINT };
    ribbon(&mut part.chunks, points, profile, half_width, lift, color, true, material, Some(cover));
    let pavement = has_pavement(kind, context.density, middle);
    if pavement {
        // pavement on both sides, with a kerb line
        ribbon(&mut part.chunks, points, profile, half_width + PAVEMENT_WIDTH, PAVEMENT_LIFT, PAVEMENT_COLOR, false, MATERIAL_TINT, Some(GroundCover::Slabs));
        ribbon(&mut part.chunks, points, profile, half_width + KERB_WIDTH, KERB_LIFT, KERB_COLOR, false, MATERIAL_TINT, Some(GroundCover::Kerb));
    }
    let neon = if resort { RESORT_TRIM_COLOR } else { NEON_TRIM_COLOR };
    if let Some(line) = line {
        // decks, ramps and tunnels
        let deck_half_width = if pavement { half_width + PAVEMENT_WIDTH } else { half_width };
        let trim = (kind == RoadKind::Major).then_some(neon);
        structures::structures(&mut part.chunks, context.elevation, line, points, Deck { half_width: deck_half_width, surface_lift: lift, trim }, &mut part.barriers);
        if context.elevation.lines[line].tunnel {
            structures::tunnel(&mut part.chunks, context.elevation, line, points, deck_half_width, TUNNEL_LIGHT_COLOR);
        }
        part.add_surface(points, profile, deck_half_width);
    }
    if !tags.contains_key("tunnel") {
        match kind {
            RoadKind::Major if half_width >= MIN_LIT_MAJOR_HALF_WIDTH => {
                street_lamps(&mut part.chunks, points, profile, half_width, lift, MAJOR_LAMP_SPACING, half_width >= MIN_TWO_SIDED_LAMPS_HALF_WIDTH)
            }
            RoadKind::Minor => street_lamps(&mut part.chunks, points, profile, half_width, lift, MINOR_LAMP_SPACING, false),
            _ => {}
        }
    }
    // markings stop at junctions: centre lines on roads of the same or a higher class, edge
    // lines at any side road (each on the other's asphalt would z-fight with its markings)
    let marked = matches!(kind, RoadKind::Major | RoadKind::Minor) && !unpaved(cover);
    let crossings = if marked { zebra_crossings(&mut part.chunks, context, way_index, profile, half_width, lift + MARKING_LIFT) } else { Vec::new() };
    if pavement && !unpaved(cover) {
        manholes(&mut part.chunks, context, way_index, profile, half_width, lift + MARKING_LIFT * 0.5);
    }
    if marked && !oneway(tags) && half_width >= MIN_CENTRE_LINE_HALF_WIDTH {
        let mut cuts = junction_cuts(context.data, context.junctions, way_index, junction_priority(kind));
        // nor across the zebra crossings
        crossings.iter().for_each(|&(start, end)| cuts.add(start, end, 0.0));
        let centre_line = DashPattern { offset: 0.0, lift: lift + MARKING_LIFT, dash: CENTRE_LINE_DASH, gap: CENTRE_LINE_GAP, color: CENTRE_LINE_COLOR, material: MATERIAL_GLOW };
        dashed(&mut part.chunks, points, profile, centre_line, &cuts);
    }
    if kind == RoadKind::Major && half_width >= MIN_EDGE_LINES_HALF_WIDTH {
        let cuts = junction_cuts(context.data, context.junctions, way_index, 0);
        let edge_line = |offset: f32| DashPattern { offset, lift: lift + MARKING_LIFT, dash: EDGE_LINE_DASH, gap: EDGE_LINE_GAP, color: neon, material: MATERIAL_GLOW };
        for side in [1.0, -1.0] {
            let offset = side * (half_width - EDGE_LINE_INSET);
            dashed(&mut part.chunks, points, profile, edge_line(offset), &cuts);
            line_lights(&mut part.chunks, points, profile, offset, lift + MARKING_LIFT, neon);
        }
    }
    let name = context.way_names[way_index];
    if let Some(name) = name {
        part.add_named(name, kind, [points.clone()]);
    }
    let (map_color, map_width) = road_map_line(kind, half_width);
    for segment in points.windows(2) {
        part.road_segments.push(RoadSegment { start: segment[0], end: segment[1], kind, name });
        part.map_lines.push(MapLine { start: segment[0], end: segment[1], width: map_width, color: map_color });
    }
}

/// The track bed reaches this far beyond the rails.
const TRACK_BED_MARGIN: f32 = 1.2;
const TRACK_BED_LIFT: f32 = 0.22;
const TRACK_BED_COLOR: [u8; 3] = [110, 96, 100];
const RAIL_HALF_WIDTH: f32 = 0.05;
const RAIL_LIFT: f32 = 0.38;
const RAIL_COLOR: [u8; 3] = [150, 140, 170];
const RAILWAY_MAP_WIDTH: f32 = 3.0;
const RAILWAY_MAP_COLOR: [u8; 3] = [150, 128, 190];

/// A railway: its track bed, the rails (on lines still in use), bridges and the 2D map's line.
fn railway_feature(part: &mut LinesPart, context: &LinesContext, way: &Way, line: Option<usize>, profile: &Profile, style: RailStyle) {
    let RailStyle { gauge, has_rails } = style;
    let bed_half_width = gauge * 0.5 + TRACK_BED_MARGIN;
    ribbon(&mut part.chunks, &way.points, profile, bed_half_width, TRACK_BED_LIFT, TRACK_BED_COLOR, false, MATERIAL_TINT, Some(GroundCover::Gravel));
    if let Some(line) = line {
        structures::structures(&mut part.chunks, context.elevation, line, &way.points, Deck { half_width: bed_half_width, surface_lift: TRACK_BED_LIFT, trim: None }, &mut part.barriers);
        part.add_surface(&way.points, profile, bed_half_width);
    }
    if has_rails {
        for side in [-1.0f32, 1.0] {
            let rail = geometry::offset_polyline(&way.points, side * gauge * 0.5);
            ribbon(&mut part.chunks, &rail, profile, RAIL_HALF_WIDTH, RAIL_LIFT, RAIL_COLOR, false, MATERIAL_TINT, None);
        }
    }
    part.map_lines.extend(way.points.windows(2).map(|segment| MapLine { start: segment[0], end: segment[1], width: RAILWAY_MAP_WIDTH, color: RAILWAY_MAP_COLOR }));
}

const WATERWAY_LIFT: f32 = 0.21;
const WATERWAY_MIN_MAP_WIDTH: f32 = 3.0;
const WATERWAY_MAP_COLOR: [u8; 3] = [40, 190, 240];

/// Road, railway or waterway `way_index`.
fn linear_feature(part: &mut LinesPart, context: &LinesContext, way_index: usize) {
    let way = &context.data.ways[way_index];
    let tags = &way.tags;
    let line = context.elevation.line_of(way_index);
    let flat;
    let profile = match line {
        Some(line) => &context.elevation.profiles[line],
        None => {
            flat = Profile::flat(&way.points);
            &flat
        }
    };
    if let Some(style) = road_style(tags) {
        road_feature(part, context, way_index, line, profile, style);
    } else if tags.contains_key("railway") {
        let Some(style) = rail_style(tags) else { return };
        railway_feature(part, context, way, line, profile, style);
    } else if let Some(half_width) = waterway_half_width(tags) {
        ribbon(&mut part.chunks, &way.points, profile, half_width, WATERWAY_LIFT, WATER_COLOR, true, MATERIAL_WATER, None);
        let map_width = (half_width * 2.0).max(WATERWAY_MIN_MAP_WIDTH);
        part.map_lines.extend(way.points.windows(2).map(|segment| MapLine { start: segment[0], end: segment[1], width: map_width, color: WATERWAY_MAP_COLOR }));
    }
}

/// Builds the linear features of the ways `ways` (indices, in ascending order) on all cores,
/// keeping the chunks `keep` covers. Returns what they add to the world apart from the meshes,
/// and the meshes of each part (in way order).
pub(super) fn linear_features(context: &LinesContext, ways: &[u32], keep: Keep) -> (LinesPart, Vec<Chunks>) {
    let mut lines = LinesPart::default();
    let mut meshes = Vec::new();
    for mut part in parallel::map_ranges(ways.len(), |range| {
        let mut part = LinesPart { chunks: Chunks::new(keep), ..LinesPart::default() };
        range.for_each(|index| linear_feature(&mut part, context, ways[index] as usize));
        part
    }) {
        meshes.push(std::mem::take(&mut part.chunks));
        lines.append(part);
    }
    (lines, meshes)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A residential street meeting a primary road at a T: the street's centre line stops short
    /// of the primary's asphalt, the primary's near edge line is cut at the street's mouth and
    /// its centre and far edge lines run on.
    #[test]
    fn markings_stop_at_junctions() {
        let way = |nodes: &[u64], points: &[(f32, f32)], highway: &str| Way {
            nodes: nodes.to_vec(),
            points: points.iter().map(|&point| Vec2::from(point)).collect(),
            tags: [("highway".to_string(), highway.to_string())].into(),
        };
        let data = MapData {
            ways: vec![
                way(&[1, 2, 3], &[(0.0, 0.0), (100.0, 0.0), (200.0, 0.0)], "primary"), // half width 5.5
                way(&[2, 4], &[(100.0, 0.0), (100.0, 100.0)], "residential"),         // half width 3.25
                way(&[3, 5], &[(200.0, 0.0), (200.0, 50.0)], "footway"),
            ],
            points: Vec::new(),
            areas: Vec::new(),
            borders: Vec::new(),
        };
        let junctions = road_junctions(&data);
        assert_eq!(junctions.len(), 1, "footways are no junctions: {junctions:?}");
        assert_eq!(junctions[&2], vec![0, 1]);

        // the street's centre line, from the junction
        let street = junction_cuts(&data, &junctions, 1, junction_priority(RoadKind::Minor));
        let mut stretches = Vec::new();
        street.free(0.0, 20.0, |distance| Vec2::new(100.0, distance), &mut stretches);
        assert_eq!(stretches.len(), 1, "{stretches:?}");
        assert!((stretches[0].0 - 5.8).abs() < 0.01 && stretches[0].1 == 20.0, "{stretches:?}");

        // the primary's centre line runs past a street of a lower class
        assert!(junction_cuts(&data, &junctions, 0, junction_priority(RoadKind::Major)).is_empty());

        // its edge lines (4.6 m to the sides)
        let edges = junction_cuts(&data, &junctions, 0, 0);
        edges.free(80.0, 120.0, |distance| Vec2::new(distance, 4.6), &mut stretches);
        assert_eq!(stretches.len(), 2, "{stretches:?}");
        assert!((stretches[0].1 - 96.45).abs() < 0.01 && (stretches[1].0 - 103.55).abs() < 0.01, "{stretches:?}");
        edges.free(80.0, 120.0, |distance| Vec2::new(distance, -4.6), &mut stretches);
        assert_eq!(stretches, vec![(80.0, 120.0)], "far edge line");
    }
}
