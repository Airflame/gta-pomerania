//! The stations and halts (`railway=station` and `railway=halt` nodes), their platforms (mapped
//! ones, kept clear of the tracks, and made up beside the track where a stop has none mapped) and
//! the station buildings put up where a station has none mapped.

use super::graph::{Gauge, TrackGraph};
use super::path::TrackPath;
use super::platform::{Platform, PLATFORM_EDGE_CLEARANCE};
use super::RailHeights;
use crate::geometry::{self, Grid};
use crate::osm::{tag, MapData, Tags};
use crate::scenery::shapes::clip_half_plane;
use crate::world::areas::Site;
use crate::world::perp;
use macroquad::math::Vec2;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum StationKind {
    /// a station with a building, sidings and passing loops
    Station,
    /// a stop on the line: platforms and a shelter
    Halt,
}

#[derive(Clone, Debug)]
pub struct Station {
    pub name: String,
    pub position: Vec2,
    pub kind: StationKind,
    pub gauge: Gauge,
    /// some route stops here
    pub served: bool,
}

/// A station building put up beside a station's platform, facing along the track.
#[derive(Clone, Copy, Debug)]
pub struct StationBuilding {
    pub station: u32,
    pub centre: Vec2,
    /// unit direction along the track
    pub axis: Vec2,
    /// unit direction from the building towards the platform
    pub towards_platform: Vec2,
}

/// Platforms mapped as lines are this wide either side of the line, m.
const LINE_PLATFORM_HALF_WIDTH: f32 = 1.75;
/// A platform must come this near a track in use, m.
const PLATFORM_TRACK_REACH: f32 = 10.0;
/// Platforms smaller than this after they are kept clear of the tracks are dropped, m².
const MIN_PLATFORM_AREA: f32 = 12.0;
/// A platform belongs to the nearest station this near, m.
const STATION_PLATFORM_REACH: f32 = 400.0;
/// Clipping looks for tracks this far round the platform, m.
const CLIP_SEARCH_REACH: f32 = 12.0;
/// Made-up platforms are this long and this wide, sampled this far apart along the track, m.
pub const GENERATED_PLATFORM_LENGTH: f32 = 100.0;
const GENERATED_PLATFORM_WIDTH: f32 = 3.5;
const GENERATED_PLATFORM_STEP: f32 = 5.0;
/// The station's node marks a side of the track when it is this far from it, m.
const NODE_SIDE_DISTANCE: f32 = 2.5;
/// A platform serves a route when its outline comes this near the route's track, m.
pub const ADJACENT_REACH: f32 = 4.0;
/// A station has a building when one that looks like a station's stands this near it, m.
const STATION_BUILDING_REACH: f32 = 150.0;
/// The made-up station building: half its length and width, m; the gaps tried between it and
/// the platform, and the shifts along it, m. Its footprint keeps this far from roads and tracks.
pub const STATION_BUILDING_HALF_LENGTH: f32 = 9.0;
pub const STATION_BUILDING_HALF_WIDTH: f32 = 5.0;
const BUILDING_GAPS: [f32; 3] = [4.0, 9.0, 15.0];
const BUILDING_SHIFTS: [f32; 5] = [0.0, -15.0, 15.0, -30.0, 30.0];
const BUILDING_ROAD_CLEARANCE: f32 = 2.0;
const BUILDING_TRACK_CLEARANCE: f32 = 6.0;
/// Cell of the grid of the platforms, m.
const PLATFORM_GRID_CELL: f32 = 50.0;

/// The station and halt nodes, and which network each is on (the gauge of the nearest track).
pub(super) fn find_stations(data: &MapData, graph: &TrackGraph) -> Vec<Station> {
    data.points
        .iter()
        .filter_map(|point| {
            let kind = match tag(&point.tags, "railway") {
                "station" => StationKind::Station,
                "halt" => StationKind::Halt,
                _ => return None,
            };
            let name = point.tags.get("name")?.clone();
            let gauge = [Gauge::Standard, Gauge::Narrow]
                .into_iter()
                .filter_map(|gauge| graph.nearest_track(point.position, STATION_PLATFORM_REACH, gauge).map(|(closest, _)| (gauge, closest.distance(point.position))))
                .min_by(|(_, distance_a), (_, distance_b)| distance_a.total_cmp(distance_b))?
                .0;
            Some(Station { name, position: point.position, kind, gauge, served: false })
        })
        .collect()
}

/// Is a feature with these tags a platform still in use?
fn platform_tagged(tags: &Tags) -> bool {
    tag(tags, "railway") == "platform" && !tags.keys().any(|key| key.starts_with("abandoned") || key.starts_with("disused") || key.starts_with("razed"))
}

/// The outlines of the mapped platforms: the areas, the closed ways and the lines (widened).
pub(super) fn mapped_outlines(data: &MapData) -> Vec<Vec<Vec2>> {
    let areas = data.areas.iter().filter(|area| platform_tagged(&area.tags)).map(|area| geometry::open_ring(&area.outer));
    let ways = data.ways.iter().filter(|way| platform_tagged(&way.tags)).map(|way| {
        let closed = way.points.len() >= 4 && way.points[0].distance_squared(*way.points.last().unwrap()) < 1e-4;
        if closed {
            geometry::open_ring(&way.points)
        } else {
            let mut outline = geometry::offset_polyline(&way.points, -LINE_PLATFORM_HALF_WIDTH);
            outline.extend(geometry::offset_polyline(&way.points, LINE_PLATFORM_HALF_WIDTH).into_iter().rev());
            outline
        }
    });
    areas
        .chain(ways)
        .map(|mut outline| {
            if geometry::signed_area(&outline) < 0.0 {
                outline.reverse();
            }
            outline
        })
        .filter(|outline| outline.len() >= 3)
        .collect()
}

/// The outline cut back to `PLATFORM_EDGE_CLEARANCE` from the tracks near it (mapped platforms
/// often reach over the track bed).
fn clear_of_tracks(graph: &TrackGraph, outline: Vec<Vec2>) -> Vec<Vec2> {
    let centre = geometry::centroid(&outline);
    let (low, high) = geometry::bounds(&outline);
    let reach = (high - low).max_element() * 0.5 + CLIP_SEARCH_REACH;
    let mut edges = Vec::new();
    graph.edges_near(centre, reach, |edge| edges.push(edge));
    edges.sort_unstable();
    edges.dedup();
    let mut clipped = outline;
    for edge in edges {
        let (start, end) = graph.ends(edge);
        let direction = (end - start).normalize_or_zero();
        if direction == Vec2::ZERO || clipped.len() < 3 {
            continue;
        }
        // only where the platform runs beside this stretch of track
        let (along_low, along_high) = geometry::extent(&clipped, direction);
        if along_high < start.dot(direction) || along_low > end.dot(direction) {
            continue;
        }
        let mut normal = perp(direction);
        if (centre - start).dot(normal) < 0.0 {
            normal = -normal;
        }
        // keep (point - start) · normal >= clearance
        clipped = clip_half_plane(&clipped, -normal, -(start.dot(normal) + PLATFORM_EDGE_CLEARANCE));
    }
    clipped
}

/// The gauge of the nearest track within `reach` of any corner of the outline.
fn nearest_gauge(graph: &TrackGraph, outline: &[Vec2], reach: f32) -> Option<Gauge> {
    [Gauge::Standard, Gauge::Narrow]
        .into_iter()
        .filter_map(|gauge| {
            let nearest = outline.iter().filter_map(|corner| graph.nearest_track(*corner, reach, gauge)).map(|(closest, _)| closest).fold(f32::INFINITY, |best, closest| {
                best.min(outline.iter().map(|corner| corner.distance(closest)).fold(f32::INFINITY, f32::min))
            });
            nearest.is_finite().then_some((gauge, nearest))
        })
        .min_by(|(_, distance_a), (_, distance_b)| distance_a.total_cmp(distance_b))
        .map(|(gauge, _)| gauge)
}

/// The station nearest to `point` within `reach`, of `gauge`.
fn nearest_station(stations: &[Station], point: Vec2, reach: f32, gauge: Gauge) -> Option<u32> {
    stations
        .iter()
        .enumerate()
        .filter(|(_, station)| station.gauge == gauge)
        .map(|(index, station)| (index as u32, station.position.distance(point)))
        .filter(|(_, distance)| *distance < reach)
        .min_by(|(_, distance_a), (_, distance_b)| distance_a.total_cmp(distance_b))
        .map(|(index, _)| index)
}

/// The mapped platforms beside the tracks in use, kept clear of them, each with its station.
pub(super) fn mapped_platforms(data: &MapData, graph: &TrackGraph, heights: &RailHeights, stations: &[Station]) -> Vec<Platform> {
    mapped_outlines(data)
        .into_iter()
        .filter_map(|outline| {
            let gauge = nearest_gauge(graph, &outline, PLATFORM_TRACK_REACH)?;
            let outline = clear_of_tracks(graph, outline);
            if outline.len() < 3 || geometry::signed_area(&outline).abs() < MIN_PLATFORM_AREA {
                return None;
            }
            let station = nearest_station(stations, geometry::centroid(&outline), STATION_PLATFORM_REACH, gauge);
            Platform::new(graph, heights, outline, gauge, station)
        })
        .collect()
}

/// The platforms in a grid, by their bounds.
pub(super) fn platform_grid(platforms: &[Platform]) -> Grid {
    let mut grid = Grid::new(PLATFORM_GRID_CELL);
    for (index, platform) in platforms.iter().enumerate() {
        let (low, high) = geometry::bounds(&platform.outline);
        grid.insert_box(low, high, index as u32);
    }
    grid
}

/// How far the outline comes to the path between `from` and `to` along it, and the stretch of the
/// path beside it.
pub(super) fn beside_path(path: &TrackPath, outline: &[Vec2], from: f32, to: f32) -> (f32, f32, f32) {
    let mut nearest = f32::INFINITY;
    let (mut low, mut high) = (f32::INFINITY, f32::NEG_INFINITY);
    for corner in outline {
        let (along, distance) = path.project(*corner, from, to);
        nearest = nearest.min(distance);
        low = low.min(along);
        high = high.max(along);
    }
    (nearest, low, high)
}

/// A platform made up beside the path, centred `centre` metres along it: on the side of the
/// station's node, unless another track runs there and not on the other side. It is kept clear
/// of the tracks.
pub(super) fn generated_platform(graph: &TrackGraph, heights: &RailHeights, path: &TrackPath, centre: f32, station: u32, station_position: Vec2) -> Option<Platform> {
    let middle = path.at(centre);
    let right = perp(middle.direction);
    let step = path.steps[middle.segment];
    let edge = &graph.edges[step.edge as usize];
    let (track_left, track_right) = if step.forward { (edge.track_left, edge.track_right) } else { (edge.track_right, edge.track_left) };
    let offset = station_position - middle.point;
    let node_side = if offset.length() > NODE_SIDE_DISTANCE { offset.dot(right).signum() } else { 1.0 };
    let taken = |side: f32| if side > 0.0 { track_right } else { track_left };
    let side = if taken(node_side) && !taken(-node_side) { -node_side } else { node_side };
    let half_length = GENERATED_PLATFORM_LENGTH * 0.5;
    let samples = (GENERATED_PLATFORM_LENGTH / GENERATED_PLATFORM_STEP) as usize;
    let mut inner = Vec::new();
    let mut outer = Vec::new();
    for sample in 0..=samples {
        let distance = centre - half_length + GENERATED_PLATFORM_STEP * sample as f32;
        let at = path.at(distance);
        let across = perp(at.direction) * side;
        inner.push(at.point + across * PLATFORM_EDGE_CLEARANCE);
        outer.push(at.point + across * (PLATFORM_EDGE_CLEARANCE + GENERATED_PLATFORM_WIDTH));
    }
    let mut outline = inner;
    outline.extend(outer.into_iter().rev());
    if geometry::signed_area(&outline) < 0.0 {
        outline.reverse();
    }
    let outline = clear_of_tracks(graph, outline);
    if outline.len() < 3 || geometry::signed_area(&outline).abs() < MIN_PLATFORM_AREA {
        return None;
    }
    let gauge = graph.nodes[edge.start as usize].gauge;
    Platform::new(graph, heights, outline, gauge, Some(station))
}

/// Does a building with these tags look like a station's?
fn station_like(tags: &Tags) -> bool {
    tags.contains_key("building") && (tag(tags, "building") == "train_station" || tag(tags, "railway") == "station" || tag(tags, "name").to_lowercase().contains("dworzec"))
}

/// Station buildings for the served stations without one mapped: beside the first platform of
/// the station, away from the track, where there is room.
pub(super) fn station_buildings(data: &MapData, graph: &TrackGraph, site: &Site, stations: &[Station], platforms: &[Platform]) -> Vec<StationBuilding> {
    let mapped: Vec<Vec2> = data.areas.iter().filter(|area| station_like(&area.tags)).map(|area| geometry::centroid(&area.outer)).collect();
    let mut buildings = Vec::new();
    for (index, station) in stations.iter().enumerate() {
        if station.kind != StationKind::Station || !station.served || mapped.iter().any(|building| building.distance(station.position) < STATION_BUILDING_REACH) {
            continue;
        }
        let Some(platform) = platforms.iter().find(|platform| platform.station == Some(index as u32)) else { continue };
        let rectangle = geometry::min_area_rectangle(&platform.outline);
        let axis = rectangle.long_axis;
        let away = -platform.towards_track;
        let away = (away - axis * away.dot(axis)).normalize_or_zero();
        let free = |centre: Vec2| {
            let across = perp(axis);
            let corners = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0), (0.0, 0.0)]
                .map(|(along, side): (f32, f32)| centre + axis * (along * STATION_BUILDING_HALF_LENGTH) + across * (side * STATION_BUILDING_HALF_WIDTH));
            corners.iter().all(|corner| {
                !site.in_building(*corner) && !site.near_road(*corner, BUILDING_ROAD_CLEARANCE) && !site.in_water(*corner) && graph.nearest_track(*corner, BUILDING_TRACK_CLEARANCE, station.gauge).is_none()
            })
        };
        let placed = BUILDING_GAPS.iter().flat_map(|gap| BUILDING_SHIFTS.iter().map(move |shift| (gap, shift))).find_map(|(gap, shift)| {
            let centre = rectangle.center + away * (rectangle.half_width + gap + STATION_BUILDING_HALF_WIDTH) + axis * *shift;
            free(centre).then_some(centre)
        });
        if let Some(centre) = placed {
            buildings.push(StationBuilding { station: index as u32, centre, axis, towards_platform: -away });
        }
    }
    buildings
}
