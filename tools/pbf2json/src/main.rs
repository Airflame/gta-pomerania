//! Converts an OpenStreetMap `.osm.pbf` extract (for example from Geofabrik) into the same JSON
//! that the Overpass query in `scripts/query.overpassql` returns with `out geom`, so the game can
//! be built from a downloaded file when the Overpass servers are overloaded.
//!
//!     pbf2json <input.osm.pbf> <output.json> --query scripts/query.overpassql
//!
//! The bounding box is read from the `[bbox:s,w,n,e]` setting of the query file (or given with
//! `--bbox s,w,n,e`). The feature selection below mirrors the statements of that query: an element
//! is kept if it matches the tags and has a node inside the box. Ways keep their geometry beyond the
//! box up to a margin of about 15 km, like Overpass returns whole ways.
//!
//! The file is read three times: relations first (to know which ways are relation members),
//! then nodes (coordinates near the box, and point features inside it), then ways.
//!
//! An output larger than `MAX_PART_BYTES` is split into parts, each a JSON file of its own, so
//! that each stays well under GitHub's file size limit: `koszalin.json` holds the first elements,
//! `koszalin-2.json`, `koszalin-3.json`, ... the next ones, in order (the game reads them one
//! after another, see `osm::part_path`). Parts left over from an earlier, larger output are
//! removed.

use osmpbf::{Element, ElementReader, RelMemberType};
use serde_json::{json, Map, Value};
use std::collections::{HashMap, HashSet};
use std::io::{BufWriter, Write};

type Tags = Vec<(String, String)>;

/// Node coordinates are kept this far beyond the box (degrees of latitude and longitude, about
/// 15 km), so that ways crossing its edge keep their whole shape.
const NEAR_MARGIN_LATITUDE: f64 = 0.15;
const NEAR_MARGIN_LONGITUDE: f64 = 0.25;
/// Coordinates are written to 7 decimals (about a centimetre), like OSM stores them.
const COORDINATE_SCALE: f64 = 1e7;
/// The start of the bounding box setting in an Overpass query.
const BBOX_SETTING: &str = "[bbox:";
/// What Overpass writes before the elements.
const HEADER: &str = "{\"version\":0.6,\"generator\":\"pbf2json\",\"osm3s\":{\"copyright\":\"The data included in this document is from www.openstreetmap.org. The data is made available under ODbL.\"},\"elements\":[";
/// What Overpass writes after the elements.
const FOOTER: &[u8] = b"]}\n";
/// A part of the output holds at most this many bytes (GitHub warns about files over 50 MB and
/// refuses those over 100 MB).
const MAX_PART_BYTES: usize = 45_000_000;
const USAGE: &str = "usage: pbf2json <input.osm.pbf> <output.json> (--query scripts/query.overpassql | --bbox s,w,n,e)";

#[derive(Clone, Copy)]
struct BoundingBox {
    south: f64,
    west: f64,
    north: f64,
    east: f64,
}

impl BoundingBox {
    fn contains(&self, latitude: f64, longitude: f64) -> bool {
        latitude >= self.south && latitude <= self.north && longitude >= self.west && longitude <= self.east
    }

    fn grow(&self, latitude_margin: f64, longitude_margin: f64) -> BoundingBox {
        BoundingBox {
            south: self.south - latitude_margin,
            west: self.west - longitude_margin,
            north: self.north + latitude_margin,
            east: self.east + longitude_margin,
        }
    }
}

fn tag<'a>(tags: &'a Tags, key: &str) -> Option<&'a str> {
    tags.iter().find(|(tag_key, _)| tag_key == key).map(|(_, value)| value.as_str())
}

fn has(tags: &Tags, key: &str) -> bool {
    tag(tags, key).is_some()
}

fn is(tags: &Tags, key: &str, values: &[&str]) -> bool {
    tag(tags, key).map(|value| values.contains(&value)).unwrap_or(false)
}

/// `way[...]` statements of the query.
fn way_wanted(tags: &Tags) -> bool {
    ["highway", "building", "landuse", "natural", "leisure", "waterway", "railway"].iter().any(|key| has(tags, key))
        || is(tags, "amenity", &["parking", "fountain"])
        || is(tags, "barrier", &["city_wall", "wall", "hedge"])
        || is(tags, "man_made", &["pier", "tower", "breakwater", "groyne", "mast"])
}

/// `relation[...]` statements of the query: multipolygons of the wanted kinds, and the borders of
/// powiats (admin level 6) and gminas (7).
fn relation_wanted(tags: &Tags) -> bool {
    (is(tags, "type", &["multipolygon"]) && ["landuse", "natural", "leisure", "building"].iter().any(|key| has(tags, key)))
        || (is(tags, "boundary", &["administrative"]) && is(tags, "admin_level", &["6", "7"]))
}

/// The names a Żabka convenience store goes by on the map, in lower case (as misspelt there too).
const ZABKA_NAMES: [&str; 3] = ["żabka", "žabka", "zabka"];

/// Does the name start with Żabka, whatever the case?
fn is_zabka(tags: &Tags) -> bool {
    let name = tag(tags, "name").unwrap_or("").to_lowercase();
    ZABKA_NAMES.iter().any(|zabka| name.starts_with(zabka))
}

/// `node[...]` statements of the query.
fn node_wanted(tags: &Tags) -> bool {
    is(tags, "natural", &["tree"])
        || has(tags, "place")
        || is(tags, "railway", &["station", "halt"])
        || is(tags, "man_made", &["tower", "mast", "lighthouse"])
        || is(tags, "highway", &["traffic_signals", "bus_stop"])
        || is(tags, "amenity", &["bench", "fountain", "shelter"])
        || is(tags, "historic", &["memorial", "monument"])
        || is(tags, "tourism", &["artwork"])
        || (has(tags, "shop") && is_zabka(tags))
}

fn tags_json(tags: &Tags) -> Value {
    let mut object = Map::new();
    for (key, value) in tags {
        object.insert(key.clone(), Value::String(value.clone()));
    }
    Value::Object(object)
}

fn collect_tags<'a>(tags: impl Iterator<Item = (&'a str, &'a str)>) -> Tags {
    tags.map(|(key, value)| (key.to_string(), value.to_string())).collect()
}

fn round_coordinate(degrees: f64) -> f64 {
    (degrees * COORDINATE_SCALE).round() / COORDINATE_SCALE
}

fn parse_bbox(text: &str) -> Result<BoundingBox, String> {
    let numbers: Vec<f64> = text.split(',').map(|number| number.trim().parse::<f64>()).collect::<Result<_, _>>().map_err(|error| format!("bad bbox '{text}': {error}"))?;
    if numbers.len() != 4 {
        return Err(format!("bbox needs 4 numbers (s,w,n,e), got '{text}'"));
    }
    Ok(BoundingBox { south: numbers[0], west: numbers[1], north: numbers[2], east: numbers[3] })
}

fn bbox_from_query(path: &str) -> Result<BoundingBox, String> {
    let query = std::fs::read_to_string(path).map_err(|error| format!("cannot read {path}: {error}"))?;
    let start = query.find(BBOX_SETTING).ok_or_else(|| format!("no [bbox:...] setting in {path}"))? + BBOX_SETTING.len();
    let end = query[start..].find(']').ok_or("unterminated [bbox:")? + start;
    parse_bbox(&query[start..end])
}

/// A member of a relation: its element type, id and role.
struct Member {
    kind: &'static str,
    id: i64,
    role: String,
}

struct Relation {
    id: i64,
    tags: Tags,
    members: Vec<Member>,
}

/// The input and output paths and the box, from the command line.
fn parse_args() -> Result<(String, String, BoundingBox), String> {
    let args: Vec<String> = std::env::args().collect();
    let mut paths = Vec::new();
    let mut bbox = None;
    let mut index = 1;
    while index < args.len() {
        match args[index].as_str() {
            "--bbox" => {
                bbox = Some(parse_bbox(args.get(index + 1).ok_or("--bbox needs a value")?)?);
                index += 1;
            }
            "--query" => {
                bbox = Some(bbox_from_query(args.get(index + 1).ok_or("--query needs a path")?)?);
                index += 1;
            }
            path => paths.push(path.to_string()),
        }
        index += 1;
    }
    match (paths.first(), paths.get(1), bbox) {
        (Some(input), Some(output), Some(bbox)) => Ok((input.clone(), output.clone(), bbox)),
        _ => Err(USAGE.into()),
    }
}

fn run() -> Result<(), String> {
    let (input, output, bbox) = parse_args()?;
    let near = bbox.grow(NEAR_MARGIN_LATITUDE, NEAR_MARGIN_LONGITUDE);
    let started = std::time::Instant::now();
    let read = |what: &str| ElementReader::from_path(&input).map_err(|error| format!("cannot open {input} for {what}: {error}"));

    // ---- pass 1: relations of the wanted kinds
    let mut relations: Vec<Relation> = Vec::new();
    read("relations")?
        .for_each(|element| {
            if let Element::Relation(relation) = element {
                let tags = collect_tags(relation.tags());
                if relation_wanted(&tags) {
                    let members = relation
                        .members()
                        .map(|member| {
                            let kind = match member.member_type {
                                RelMemberType::Node => "node",
                                RelMemberType::Way => "way",
                                RelMemberType::Relation => "relation",
                            };
                            Member { kind, id: member.member_id, role: member.role().unwrap_or("").to_string() }
                        })
                        .collect();
                    relations.push(Relation { id: relation.id(), tags, members });
                }
            }
        })
        .map_err(|error| error.to_string())?;
    let member_ways: HashSet<i64> = relations.iter().flat_map(|relation| relation.members.iter().filter(|member| member.kind == "way").map(|member| member.id)).collect();
    eprintln!("pass 1: {} relations ({:.1}s)", relations.len(), started.elapsed().as_secs_f32());

    // ---- pass 2: node coordinates near the box, point features inside it
    let mut coordinates: Vec<(i64, f64, f64)> = Vec::new();
    let mut points: Vec<Value> = Vec::new();
    let mut add_node = |id: i64, latitude: f64, longitude: f64, tags: Tags| {
        if near.contains(latitude, longitude) {
            coordinates.push((id, latitude, longitude));
            if !tags.is_empty() && bbox.contains(latitude, longitude) && node_wanted(&tags) {
                points.push(json!({"type": "node", "id": id, "lat": round_coordinate(latitude), "lon": round_coordinate(longitude), "tags": tags_json(&tags)}));
            }
        }
    };
    read("nodes")?
        .for_each(|element| match element {
            Element::Node(node) => add_node(node.id(), node.lat(), node.lon(), collect_tags(node.tags())),
            Element::DenseNode(node) => add_node(node.id(), node.lat(), node.lon(), collect_tags(node.tags())),
            _ => {}
        })
        .map_err(|error| error.to_string())?;
    coordinates.sort_unstable_by_key(|&(id, _, _)| id);
    let lookup = |id: i64| coordinates.binary_search_by_key(&id, |&(node_id, _, _)| node_id).ok().map(|index| (coordinates[index].1, coordinates[index].2));
    eprintln!("pass 2: {} nodes near the area, {} point features ({:.1}s)", coordinates.len(), points.len(), started.elapsed().as_secs_f32());

    // ---- pass 3: ways
    let mut ways: Vec<Value> = Vec::new();
    // geometry of relation member ways, and whether they touch the box
    let mut member_geometry: HashMap<i64, (Vec<Value>, bool)> = HashMap::new();
    read("ways")?
        .for_each(|element| {
            if let Element::Way(way) = element {
                let tags = collect_tags(way.tags());
                let wanted = way_wanted(&tags);
                let member = member_ways.contains(&way.id());
                if !wanted && !member {
                    return;
                }
                let node_ids: Vec<i64> = way.refs().collect();
                let mut inside = false;
                let mut known = 0;
                let geometry: Vec<Value> = node_ids
                    .iter()
                    .map(|&node_id| match lookup(node_id) {
                        Some((latitude, longitude)) => {
                            known += 1;
                            inside |= bbox.contains(latitude, longitude);
                            json!({"lat": round_coordinate(latitude), "lon": round_coordinate(longitude)})
                        }
                        None => Value::Null,
                    })
                    .collect();
                if known == 0 {
                    return;
                }
                if member {
                    member_geometry.insert(way.id(), (geometry.clone(), inside));
                }
                if wanted && inside {
                    ways.push(json!({"type": "way", "id": way.id(), "nodes": node_ids, "geometry": geometry, "tags": tags_json(&tags)}));
                }
            }
        })
        .map_err(|error| error.to_string())?;
    eprintln!("pass 3: {} ways ({:.1}s)", ways.len(), started.elapsed().as_secs_f32());

    // ---- relations that touch the box, with member geometry
    let mut relations_json: Vec<Value> = Vec::new();
    for relation in &relations {
        let touches_box = relation.members.iter().any(|member| member.kind == "way" && member_geometry.get(&member.id).map(|(_, inside)| *inside).unwrap_or(false));
        if !touches_box {
            continue;
        }
        let members: Vec<Value> = relation
            .members
            .iter()
            .map(|member| {
                let mut member_json = json!({"type": member.kind, "ref": member.id, "role": member.role});
                if let Some((geometry, _)) = member_geometry.get(&member.id).filter(|_| member.kind == "way") {
                    member_json["geometry"] = Value::Array(geometry.clone());
                }
                member_json
            })
            .collect();
        relations_json.push(json!({"type": "relation", "id": relation.id, "members": members, "tags": tags_json(&relation.tags)}));
    }

    // ---- the elements, in parts of at most MAX_PART_BYTES
    let mut parts: Vec<Vec<u8>> = Vec::new();
    for element in points.iter().chain(ways.iter()).chain(relations_json.iter()) {
        let text = serde_json::to_vec(element).map_err(|error| error.to_string())?;
        let starts_part = parts.last().is_none_or(|part| part.len() + text.len() + b",\n".len() + FOOTER.len() > MAX_PART_BYTES && part.len() > HEADER.len());
        if starts_part {
            parts.push(HEADER.as_bytes().to_vec());
        } else {
            parts.last_mut().expect("a part was started").extend_from_slice(b",\n");
        }
        parts.last_mut().expect("a part was started").extend_from_slice(&text);
    }
    if parts.is_empty() {
        parts.push(HEADER.as_bytes().to_vec());
    }

    // ---- write (to temporary files first, so a failed run leaves the old output)
    let paths: Vec<String> = (1..=parts.len()).map(|number| part_path(&output, number)).collect();
    for (part, path) in parts.iter_mut().zip(&paths) {
        part.extend_from_slice(FOOTER);
        let partial = format!("{path}.tmp");
        let file = std::fs::File::create(&partial).map_err(|error| format!("cannot create {partial}: {error}"))?;
        let mut writer = BufWriter::new(file);
        writer.write_all(part).and_then(|_| writer.flush()).map_err(|error| format!("cannot write {partial}: {error}"))?;
    }
    for path in &paths {
        let partial = format!("{path}.tmp");
        std::fs::rename(&partial, path).map_err(|error| format!("cannot move {partial} to {path}: {error}"))?;
    }
    // parts of an earlier, larger output
    for number in parts.len() + 1.. {
        let stale = part_path(&output, number);
        if std::fs::remove_file(&stale).is_err() {
            break;
        }
    }
    eprintln!(
        "wrote {}: {} nodes, {} ways, {} relations ({:.1}s)",
        paths.join(", "),
        points.len(),
        ways.len(),
        relations_json.len(),
        started.elapsed().as_secs_f32()
    );
    Ok(())
}

/// The path of part `number` (from 1) of the output `output`: the output itself, then
/// `name-2.json`, `name-3.json`, ... beside it. (The game finds them with `osm::part_path`.)
fn part_path(output: &str, number: usize) -> String {
    if number == 1 {
        return output.to_string();
    }
    match output.rfind('.').filter(|&dot| !output[dot..].contains(['/', '\\'])) {
        Some(dot) => format!("{}-{number}{}", &output[..dot], &output[dot..]),
        None => format!("{output}-{number}"),
    }
}

fn main() {
    if let Err(error) = run() {
        eprintln!("error: {error}");
        std::process::exit(1);
    }
}
