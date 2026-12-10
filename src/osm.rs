//! Loading of OpenStreetMap data (Overpass JSON with `out geom`) and projection
//! of geographic coordinates to local metres.
//!
//! World coordinates: x = east (m), z = south (m), y = up. Origin = Koszalin's
//! Old Town (Rynek Staromiejski area).

use macroquad::math::Vec2;
use serde::Deserialize;
use std::collections::HashMap;

pub const ORIGIN_LAT: f64 = 54.1903;
pub const ORIGIN_LON: f64 = 16.1817;

const M_PER_DEG_LAT: f64 = 111_220.0;

pub fn m_per_deg_lon() -> f64 {
    111_320.0 * ORIGIN_LAT.to_radians().cos()
}

/// Project lat/lon to world (x east, z south) in metres.
pub fn project(lat: f64, lon: f64) -> Vec2 {
    let x = (lon - ORIGIN_LON) * m_per_deg_lon();
    let z = -(lat - ORIGIN_LAT) * M_PER_DEG_LAT;
    Vec2::new(x as f32, z as f32)
}

/// World (x east, z south) in metres back to (lat, lon).
pub fn unproject(p: Vec2) -> (f64, f64) {
    (ORIGIN_LAT - p.y as f64 / M_PER_DEG_LAT, ORIGIN_LON + p.x as f64 / m_per_deg_lon())
}

pub type Tags = HashMap<String, String>;

/// The value of tag `k`, or "" if it is not set.
pub fn tag<'a>(t: &'a Tags, k: &str) -> &'a str {
    t.get(k).map(|s| s.as_str()).unwrap_or("")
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
    typ: String,
    #[serde(default)]
    role: String,
    geometry: Option<Vec<Option<LatLon>>>,
}

#[derive(Deserialize)]
struct RawElement {
    #[serde(rename = "type")]
    typ: String,
    lat: Option<f64>,
    lon: Option<f64>,
    nodes: Option<Vec<u64>>,
    geometry: Option<Vec<Option<LatLon>>>,
    members: Option<Vec<RawMember>>,
    tags: Option<Tags>,
}

/// An open or closed polyline (roads, rails, waterways).
pub struct Way {
    pub nodes: Vec<u64>,
    pub pts: Vec<Vec2>,
    pub tags: Tags,
}

/// A polygon with optional holes (buildings, landuse, water, ...).
pub struct Area {
    pub outer: Vec<Vec2>,
    pub holes: Vec<Vec<Vec2>>,
    pub tags: Tags,
}

pub struct PointFeature {
    pub pos: Vec2,
    pub tags: Tags,
}

pub struct MapData {
    pub ways: Vec<Way>,
    pub areas: Vec<Area>,
    pub points: Vec<PointFeature>,
}

fn is_area_tagged(tags: &Tags) -> bool {
    if tags.get("area").is_some_and(|s| s == "yes") {
        return true;
    }
    if tags.contains_key("building") || tags.contains_key("landuse") || tags.contains_key("leisure") {
        return true;
    }
    if tags.get("amenity").is_some_and(|s| s == "parking" || s == "fountain") {
        return true;
    }
    if let Some(n) = tags.get("natural") {
        return !matches!(n.as_str(), "tree_row" | "coastline" | "cliff" | "ridge" | "valley" | "earth_bank");
    }
    if tags.get("waterway").is_some_and(|s| s == "riverbank" || s == "dock") {
        return true;
    }
    false
}

fn is_line_tagged(tags: &Tags) -> bool {
    tags.contains_key("highway")
        || tags.contains_key("railway")
        || tags.contains_key("waterway")
        || tags.contains_key("barrier")
        || matches!(tags.get("natural").map(|s| s.as_str()), Some("coastline"))
        || matches!(tags.get("man_made").map(|s| s.as_str()), Some("pier" | "breakwater" | "groyne"))
}

/// Join a set of polylines into closed rings (for multipolygon relations).
fn join_rings(mut parts: Vec<Vec<Vec2>>) -> Vec<Vec<Vec2>> {
    let close = |a: Vec2, b: Vec2| a.distance_squared(b) < 0.01;
    let mut rings = Vec::new();
    while let Some(mut cur) = parts.pop() {
        loop {
            if cur.len() > 2 && close(cur[0], *cur.last().unwrap()) {
                break;
            }
            let end = *cur.last().unwrap();
            let mut found = None;
            for (i, p) in parts.iter().enumerate() {
                if close(p[0], end) {
                    found = Some((i, false));
                    break;
                }
                if close(*p.last().unwrap(), end) {
                    found = Some((i, true));
                    break;
                }
            }
            match found {
                Some((i, rev)) => {
                    let mut p = parts.swap_remove(i);
                    if rev {
                        p.reverse();
                    }
                    cur.extend_from_slice(&p[1..]);
                }
                None => break,
            }
        }
        if cur.len() >= 4 {
            rings.push(cur);
        }
    }
    rings
}

fn geometry_to_pts(g: &[Option<LatLon>]) -> Vec<Vec2> {
    g.iter().flatten().map(|ll| project(ll.lat, ll.lon)).collect()
}

pub fn load(path: &str) -> Result<MapData, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("Cannot read {path}: {e}"))?;
    let raw: RawFile = serde_json::from_str(&text).map_err(|e| format!("Cannot parse {path}: {e}"))?;
    drop(text);

    let mut data = MapData { ways: Vec::new(), areas: Vec::new(), points: Vec::new() };

    for el in raw.elements {
        let tags = el.tags.unwrap_or_default();
        match el.typ.as_str() {
            "node" => {
                if let (Some(lat), Some(lon)) = (el.lat, el.lon) {
                    data.points.push(PointFeature { pos: project(lat, lon), tags });
                }
            }
            "way" => {
                let Some(geom) = el.geometry else { continue };
                let nodes = el.nodes.unwrap_or_default();
                // Keep node ids aligned with points; drop missing geometry entries.
                let mut pts = Vec::with_capacity(geom.len());
                let mut ids = Vec::with_capacity(geom.len());
                for (i, g) in geom.iter().enumerate() {
                    if let Some(ll) = g {
                        pts.push(project(ll.lat, ll.lon));
                        ids.push(nodes.get(i).copied().unwrap_or(0));
                    }
                }
                if pts.len() < 2 {
                    continue;
                }
                let closed = pts.len() >= 4 && nodes.first() == nodes.last() && !nodes.is_empty();
                let line_first = tags.contains_key("barrier") && !tags.contains_key("building");
                if closed && !line_first && is_area_tagged(&tags) && !(tags.contains_key("highway") && tags.get("area").is_none_or(|a| a != "yes")) {
                    data.areas.push(Area { outer: pts, holes: Vec::new(), tags });
                } else if is_line_tagged(&tags) {
                    data.ways.push(Way { nodes: ids, pts, tags });
                } else if closed && tags.contains_key("natural") {
                    data.areas.push(Area { outer: pts, holes: Vec::new(), tags });
                }
            }
            "relation" => {
                let Some(members) = el.members else { continue };
                let mut outers = Vec::new();
                let mut inners = Vec::new();
                for m in members {
                    if m.typ != "way" {
                        continue;
                    }
                    let Some(g) = m.geometry else { continue };
                    let pts = geometry_to_pts(&g);
                    if pts.len() < 2 {
                        continue;
                    }
                    if m.role == "inner" {
                        inners.push(pts);
                    } else {
                        outers.push(pts);
                    }
                }
                let outer_rings = join_rings(outers);
                let inner_rings = join_rings(inners);
                for outer in outer_rings {
                    let holes: Vec<Vec<Vec2>> = inner_rings
                        .iter()
                        .filter(|h| crate::geom::point_in_polygon(h[0], &outer))
                        .cloned()
                        .collect();
                    data.areas.push(Area { outer, holes, tags: tags.clone() });
                }
            }
            _ => {}
        }
    }
    Ok(data)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tag_lookup() {
        let t: Tags = [("name".to_string(), "Rynek".to_string())].into_iter().collect();
        assert_eq!(tag(&t, "name"), "Rynek");
        assert_eq!(tag(&t, "highway"), "");
    }
}
