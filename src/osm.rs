//! Loading of OpenStreetMap data (Overpass-style JSON with `out geom`, as `tools/pbf2json` writes
//! it, possibly in several parts: see `part_path`) and projection of geographic coordinates to
//! local metres.
//!
//! Besides the features of the world, the data holds the borders of the powiats and gminas
//! (administrative boundary relations), which only the map draws.
//!
//! World coordinates: x = east (m), z = south (m), y = up. Origin = Koszalin's
//! Old Town (Rynek Staromiejski area).

use crate::geometry;
use macroquad::math::Vec2;
use serde::Deserialize;
use std::collections::HashMap;

pub const ORIGIN_LATITUDE: f64 = 54.1903;
pub const ORIGIN_LONGITUDE: f64 = 16.1817;

const METRES_PER_DEGREE_LATITUDE: f64 = 111_220.0;
/// A degree of longitude at the equator, m (it shrinks with the cosine of the latitude).
const METRES_PER_DEGREE_LONGITUDE_AT_EQUATOR: f64 = 111_320.0;

/// A degree of longitude at the origin, m.
fn metres_per_degree_longitude() -> f64 {
    METRES_PER_DEGREE_LONGITUDE_AT_EQUATOR * ORIGIN_LATITUDE.to_radians().cos()
}

/// Project latitude and longitude to world (x east, z south) in metres.
pub fn project(latitude: f64, longitude: f64) -> Vec2 {
    let x = (longitude - ORIGIN_LONGITUDE) * metres_per_degree_longitude();
    let z = -(latitude - ORIGIN_LATITUDE) * METRES_PER_DEGREE_LATITUDE;
    Vec2::new(x as f32, z as f32)
}

/// World (x east, z south) in metres back to (latitude, longitude).
pub fn unproject(point: Vec2) -> (f64, f64) {
    (ORIGIN_LATITUDE - point.y as f64 / METRES_PER_DEGREE_LATITUDE, ORIGIN_LONGITUDE + point.x as f64 / metres_per_degree_longitude())
}

pub type Tags = HashMap<String, String>;

/// The value of tag `key`, or "" if it is not set.
pub fn tag<'a>(tags: &'a Tags, key: &str) -> &'a str {
    tags.get(key).map(|value| value.as_str()).unwrap_or("")
}

#[derive(Deserialize)]
struct RawFile {
    elements: Vec<RawElement>,
}

#[derive(Deserialize, Clone, Copy)]
struct LatLon {
    lat: f64,
    lon: f64,
}

#[derive(Deserialize)]
struct RawMember {
    #[serde(rename = "type")]
    kind: String,
    /// the member's id
    #[serde(rename = "ref", default)]
    reference: u64,
    #[serde(default)]
    role: String,
    geometry: Option<Vec<Option<LatLon>>>,
}

#[derive(Deserialize)]
struct RawElement {
    #[serde(rename = "type")]
    kind: String,
    lat: Option<f64>,
    lon: Option<f64>,
    nodes: Option<Vec<u64>>,
    geometry: Option<Vec<Option<LatLon>>>,
    members: Option<Vec<RawMember>>,
    tags: Option<Tags>,
}

/// An open or closed polyline (roads, rails, waterways).
#[derive(Clone)]
pub struct Way {
    pub nodes: Vec<u64>,
    pub points: Vec<Vec2>,
    pub tags: Tags,
}

/// A polygon with optional holes (buildings, landuse, water, ...).
#[derive(Clone)]
pub struct Area {
    pub outer: Vec<Vec2>,
    pub holes: Vec<Vec<Vec2>>,
    pub tags: Tags,
}

#[derive(Clone)]
pub struct PointFeature {
    pub position: Vec2,
    pub tags: Tags,
}

/// A stretch of an administrative border, of the most important unit it bounds.
#[derive(Clone)]
pub struct Border {
    /// OSM admin level: 6 for a powiat, 7 for a gmina
    pub level: u8,
    pub points: Vec<Vec2>,
}

pub struct MapData {
    pub ways: Vec<Way>,
    pub areas: Vec<Area>,
    pub points: Vec<PointFeature>,
    /// the borders of the powiats and gminas, each stretch once
    pub borders: Vec<Border>,
}

impl MapData {
    /// A copy of the ways, areas and points at these indices (each list in ascending order, so
    /// that the copy keeps the order of the data), without the borders.
    pub fn subset(&self, ways: &[u32], areas: &[u32], points: &[u32]) -> MapData {
        MapData {
            ways: ways.iter().map(|&index| self.ways[index as usize].clone()).collect(),
            areas: areas.iter().map(|&index| self.areas[index as usize].clone()).collect(),
            points: points.iter().map(|&index| self.points[index as usize].clone()).collect(),
            borders: Vec::new(),
        }
    }
}

/// Is a closed way with these tags an area (rather than a closed line)?
fn is_area_tagged(tags: &Tags) -> bool {
    if tags.get("area").is_some_and(|value| value == "yes") {
        return true;
    }
    if tags.contains_key("building") || tags.contains_key("landuse") || tags.contains_key("leisure") {
        return true;
    }
    if tags.get("amenity").is_some_and(|value| value == "parking" || value == "fountain") {
        return true;
    }
    if let Some(natural) = tags.get("natural") {
        return !matches!(natural.as_str(), "tree_row" | "coastline" | "cliff" | "ridge" | "valley" | "earth_bank");
    }
    if tags.get("waterway").is_some_and(|value| value == "riverbank" || value == "dock") {
        return true;
    }
    false
}

fn is_line_tagged(tags: &Tags) -> bool {
    tags.contains_key("highway")
        || tags.contains_key("railway")
        || tags.contains_key("waterway")
        || tags.contains_key("barrier")
        || matches!(tags.get("natural").map(|value| value.as_str()), Some("coastline" | "tree_row"))
        || matches!(tags.get("man_made").map(|value| value.as_str()), Some("pier" | "breakwater" | "groyne"))
}

/// Join a set of polylines into closed rings (for multipolygon relations).
fn join_rings(mut parts: Vec<Vec<Vec2>>) -> Vec<Vec<Vec2>> {
    /// Ends closer than this (squared, m²) are joined.
    const JOIN_DISTANCE_SQUARED: f32 = 0.01;
    /// A closed ring has at least this many points (the first one repeated at the end).
    const MIN_RING_POINTS: usize = 4;
    let touch = |first: Vec2, second: Vec2| first.distance_squared(second) < JOIN_DISTANCE_SQUARED;
    let mut rings = Vec::new();
    while let Some(mut ring) = parts.pop() {
        loop {
            if ring.len() > 2 && touch(ring[0], *ring.last().unwrap()) {
                break;
            }
            let end = *ring.last().unwrap();
            let mut next_part = None;
            for (index, part) in parts.iter().enumerate() {
                if touch(part[0], end) {
                    next_part = Some((index, false));
                    break;
                }
                if touch(*part.last().unwrap(), end) {
                    next_part = Some((index, true));
                    break;
                }
            }
            match next_part {
                Some((index, reversed)) => {
                    let mut part = parts.swap_remove(index);
                    if reversed {
                        part.reverse();
                    }
                    ring.extend_from_slice(&part[1..]);
                }
                None => break,
            }
        }
        if ring.len() >= MIN_RING_POINTS {
            rings.push(ring);
        }
    }
    rings
}

fn project_all(positions: &[Option<LatLon>]) -> Vec<Vec2> {
    positions.iter().flatten().map(|position| project(position.lat, position.lon)).collect()
}

/// The runs of known positions (of at least two points) between the missing ones. (The
/// converter leaves out the nodes far beyond the box; a border must not jump across the gap.)
fn known_runs(positions: &[Option<LatLon>]) -> Vec<Vec<Vec2>> {
    positions
        .split(|position| position.is_none())
        .filter(|run| run.len() >= 2)
        .map(project_all)
        .collect()
}

/// A way of the borders: the lowest admin level of the relations it belongs to, and the runs of
/// its points that the data holds.
type BorderWay = (u8, Vec<Vec<Vec2>>);

/// The admin level of a powiat or gmina boundary relation with these tags.
fn border_level(tags: &Tags) -> Option<u8> {
    if tag(tags, "boundary") != "administrative" {
        return None;
    }
    tag(tags, "admin_level").parse().ok()
}

/// The path of part `number` (from 1) of the map data at `path`: the file itself, then
/// `name-2.json`, `name-3.json`, ... beside it. (A large map is split so that no file goes over
/// GitHub's size limit; `tools/pbf2json` writes the parts.)
pub fn part_path(path: &str, number: usize) -> String {
    if number == 1 {
        return path.to_string();
    }
    match path.rfind('.').filter(|&dot| !path[dot..].contains(['/', '\\'])) {
        Some(dot) => format!("{}-{number}{}", &path[..dot], &path[dot..]),
        None => format!("{path}-{number}"),
    }
}

/// The elements of the map data at `path` and of the parts that follow it, in order.
fn read_parts(path: &str) -> Result<Vec<RawElement>, String> {
    let mut elements = Vec::new();
    for number in 1.. {
        let part = part_path(path, number);
        if number > 1 && !std::path::Path::new(&part).exists() {
            break;
        }
        let text = std::fs::read_to_string(&part).map_err(|error| format!("Cannot read {part}: {error}"))?;
        let raw: RawFile = serde_json::from_str(&text).map_err(|error| format!("Cannot parse {part}: {error}"))?;
        elements.extend(raw.elements);
    }
    Ok(elements)
}

/// Loads the map data at `path` (and the parts that follow it, see `part_path`).
pub fn load(path: &str) -> Result<MapData, String> {
    let raw = RawFile { elements: read_parts(path)? };

    let mut data = MapData { ways: Vec::new(), areas: Vec::new(), points: Vec::new(), borders: Vec::new() };
    let mut border_ways: HashMap<u64, BorderWay> = HashMap::new();

    for element in raw.elements {
        let tags = element.tags.unwrap_or_default();
        match element.kind.as_str() {
            "node" => {
                if let (Some(latitude), Some(longitude)) = (element.lat, element.lon) {
                    data.points.push(PointFeature { position: project(latitude, longitude), tags });
                }
            }
            "way" => {
                let Some(geometry) = element.geometry else { continue };
                let nodes = element.nodes.unwrap_or_default();
                // Keep node ids aligned with points; drop missing geometry entries.
                let mut points = Vec::with_capacity(geometry.len());
                let mut ids = Vec::with_capacity(geometry.len());
                for (index, position) in geometry.iter().enumerate() {
                    if let Some(position) = position {
                        points.push(project(position.lat, position.lon));
                        ids.push(nodes.get(index).copied().unwrap_or(0));
                    }
                }
                if points.len() < 2 {
                    continue;
                }
                let closed = points.len() >= 4 && nodes.first() == nodes.last() && !nodes.is_empty();
                // fences and walls around something are lines, not areas
                let barrier_line = tags.contains_key("barrier") && !tags.contains_key("building");
                let highway_line = tags.contains_key("highway") && tags.get("area").is_none_or(|area| area != "yes");
                if closed && !barrier_line && is_area_tagged(&tags) && !highway_line {
                    data.areas.push(Area { outer: points, holes: Vec::new(), tags });
                } else if is_line_tagged(&tags) {
                    // a fence or a hedge drawn as the outline of the land it closes in (allotment
                    // gardens, fenced estates) is that land too
                    if closed && barrier_line && !highway_line && is_area_tagged(&tags) {
                        data.areas.push(Area { outer: points.clone(), holes: Vec::new(), tags: tags.clone() });
                    }
                    data.ways.push(Way { nodes: ids, points, tags });
                } else if closed && tags.contains_key("natural") {
                    data.areas.push(Area { outer: points, holes: Vec::new(), tags });
                }
            }
            "relation" => {
                let Some(members) = element.members else { continue };
                if let Some(level) = border_level(&tags) {
                    for member in members {
                        let Some(geometry) = member.geometry.filter(|_| member.kind == "way") else { continue };
                        let entry = border_ways.entry(member.reference).or_insert_with(|| (level, known_runs(&geometry)));
                        entry.0 = entry.0.min(level);
                    }
                    continue;
                }
                let mut outers = Vec::new();
                let mut inners = Vec::new();
                for member in members {
                    if member.kind != "way" {
                        continue;
                    }
                    let Some(geometry) = member.geometry else { continue };
                    let points = project_all(&geometry);
                    if points.len() < 2 {
                        continue;
                    }
                    if member.role == "inner" {
                        inners.push(points);
                    } else {
                        outers.push(points);
                    }
                }
                let outer_rings = join_rings(outers);
                let inner_rings = join_rings(inners);
                for outer in outer_rings {
                    let holes: Vec<Vec<Vec2>> = inner_rings.iter().filter(|hole| geometry::point_in_polygon(hole[0], &outer)).cloned().collect();
                    data.areas.push(Area { outer, holes, tags: tags.clone() });
                }
            }
            _ => {}
        }
    }
    let mut border_ways: Vec<(u64, BorderWay)> = border_ways.into_iter().collect();
    border_ways.sort_unstable_by_key(|(id, _)| *id);
    data.borders = border_ways.into_iter().flat_map(|(_, (level, runs))| runs.into_iter().map(move |points| Border { level, points })).collect();
    Ok(data)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tag_lookup() {
        let tags: Tags = [("name".to_string(), "Rynek".to_string())].into_iter().collect();
        assert_eq!(tag(&tags, "name"), "Rynek");
        assert_eq!(tag(&tags, "highway"), "");
    }

    #[test]
    fn part_paths() {
        assert_eq!(part_path("assets/koszalin.json", 1), "assets/koszalin.json");
        assert_eq!(part_path("assets/koszalin.json", 3), "assets/koszalin-3.json");
        assert_eq!(part_path("./maps.v2/koszalin", 2), "./maps.v2/koszalin-2");
    }

    #[test]
    fn projection_round_trip() {
        let point = project(54.2, 16.2);
        let (latitude, longitude) = unproject(point);
        assert!((latitude - 54.2).abs() < 1e-6 && (longitude - 16.2).abs() < 1e-6);
    }
}
