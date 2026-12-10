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
//! The file is read three times: relations first (to know which ways are multipolygon members),
//! then nodes (coordinates near the box, and point features inside it), then ways.

use osmpbf::{Element, ElementReader, RelMemberType};
use serde_json::{json, Map, Value};
use std::collections::{HashMap, HashSet};
use std::io::{BufWriter, Write};

type Tags = Vec<(String, String)>;

#[derive(Clone, Copy)]
struct BBox {
    s: f64,
    w: f64,
    n: f64,
    e: f64,
}

impl BBox {
    fn contains(&self, lat: f64, lon: f64) -> bool {
        lat >= self.s && lat <= self.n && lon >= self.w && lon <= self.e
    }
    fn grow(&self, dlat: f64, dlon: f64) -> BBox {
        BBox { s: self.s - dlat, w: self.w - dlon, n: self.n + dlat, e: self.e + dlon }
    }
}

fn get<'a>(t: &'a Tags, k: &str) -> Option<&'a str> {
    t.iter().find(|(a, _)| a == k).map(|(_, v)| v.as_str())
}

fn has(t: &Tags, k: &str) -> bool {
    get(t, k).is_some()
}

fn is(t: &Tags, k: &str, vals: &[&str]) -> bool {
    get(t, k).map(|v| vals.contains(&v)).unwrap_or(false)
}

/// `way[...]` statements of the query.
fn way_wanted(t: &Tags) -> bool {
    ["highway", "building", "landuse", "natural", "leisure", "waterway", "railway"].iter().any(|k| has(t, k))
        || is(t, "amenity", &["parking", "fountain"])
        || is(t, "barrier", &["city_wall", "wall", "hedge"])
        || is(t, "man_made", &["pier", "tower", "breakwater", "groyne", "mast"])
}

/// `relation[type=multipolygon][...]` statements of the query.
fn relation_wanted(t: &Tags) -> bool {
    is(t, "type", &["multipolygon"]) && ["landuse", "natural", "leisure", "building"].iter().any(|k| has(t, k))
}

/// `node[...]` statements of the query.
fn node_wanted(t: &Tags) -> bool {
    is(t, "natural", &["tree"])
        || has(t, "place")
        || is(t, "railway", &["station"])
        || is(t, "man_made", &["tower", "mast", "lighthouse"])
        || is(t, "highway", &["traffic_signals", "bus_stop"])
        || is(t, "amenity", &["bench", "fountain", "shelter"])
        || is(t, "historic", &["memorial", "monument"])
        || is(t, "tourism", &["artwork"])
}

fn tags_json(t: &Tags) -> Value {
    let mut m = Map::new();
    for (k, v) in t {
        m.insert(k.clone(), Value::String(v.clone()));
    }
    Value::Object(m)
}

fn collect<'a>(it: impl Iterator<Item = (&'a str, &'a str)>) -> Tags {
    it.map(|(k, v)| (k.to_string(), v.to_string())).collect()
}

fn round7(x: f64) -> f64 {
    (x * 1e7).round() / 1e7
}

fn parse_bbox(s: &str) -> Result<BBox, String> {
    let v: Vec<f64> = s.split(',').map(|x| x.trim().parse::<f64>()).collect::<Result<_, _>>().map_err(|e| format!("bad bbox '{s}': {e}"))?;
    if v.len() != 4 {
        return Err(format!("bbox needs 4 numbers (s,w,n,e), got '{s}'"));
    }
    Ok(BBox { s: v[0], w: v[1], n: v[2], e: v[3] })
}

fn bbox_from_query(path: &str) -> Result<BBox, String> {
    let q = std::fs::read_to_string(path).map_err(|e| format!("cannot read {path}: {e}"))?;
    let start = q.find("[bbox:").ok_or_else(|| format!("no [bbox:...] setting in {path}"))? + 6;
    let end = q[start..].find(']').ok_or("unterminated [bbox:")? + start;
    parse_bbox(&q[start..end])
}

struct Relation {
    id: i64,
    tags: Tags,
    /// (type, ref, role)
    members: Vec<(&'static str, i64, String)>,
}

fn run() -> Result<(), String> {
    let args: Vec<String> = std::env::args().collect();
    let mut pos = Vec::new();
    let mut bbox = None;
    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--bbox" => {
                bbox = Some(parse_bbox(args.get(i + 1).ok_or("--bbox needs a value")?)?);
                i += 1;
            }
            "--query" => {
                bbox = Some(bbox_from_query(args.get(i + 1).ok_or("--query needs a path")?)?);
                i += 1;
            }
            a => pos.push(a.to_string()),
        }
        i += 1;
    }
    let (Some(input), Some(output), Some(bbox)) = (pos.first(), pos.get(1), bbox) else {
        return Err("usage: pbf2json <input.osm.pbf> <output.json> (--query scripts/query.overpassql | --bbox s,w,n,e)".into());
    };
    let near = bbox.grow(0.15, 0.25);
    let t0 = std::time::Instant::now();
    let read = |what: &str| ElementReader::from_path(input).map_err(|e| format!("cannot open {input} for {what}: {e}"));

    // ---- pass 1: multipolygon relations of the wanted kinds
    let mut relations: Vec<Relation> = Vec::new();
    read("relations")?
        .for_each(|el| {
            if let Element::Relation(r) = el {
                let tags = collect(r.tags());
                if relation_wanted(&tags) {
                    let members = r
                        .members()
                        .map(|m| {
                            let typ = match m.member_type {
                                RelMemberType::Node => "node",
                                RelMemberType::Way => "way",
                                RelMemberType::Relation => "relation",
                            };
                            (typ, m.member_id, m.role().unwrap_or("").to_string())
                        })
                        .collect();
                    relations.push(Relation { id: r.id(), tags, members });
                }
            }
        })
        .map_err(|e| e.to_string())?;
    let member_ways: HashSet<i64> = relations.iter().flat_map(|r| r.members.iter().filter(|m| m.0 == "way").map(|m| m.1)).collect();
    eprintln!("pass 1: {} multipolygon relations ({:.1}s)", relations.len(), t0.elapsed().as_secs_f32());

    // ---- pass 2: node coordinates near the box, point features inside it
    let mut coords: Vec<(i64, f64, f64)> = Vec::new();
    let mut points: Vec<Value> = Vec::new();
    let mut node = |id: i64, lat: f64, lon: f64, tags: Tags| {
        if near.contains(lat, lon) {
            coords.push((id, lat, lon));
            if !tags.is_empty() && bbox.contains(lat, lon) && node_wanted(&tags) {
                points.push(json!({"type": "node", "id": id, "lat": round7(lat), "lon": round7(lon), "tags": tags_json(&tags)}));
            }
        }
    };
    read("nodes")?
        .for_each(|el| match el {
            Element::Node(n) => node(n.id(), n.lat(), n.lon(), collect(n.tags())),
            Element::DenseNode(n) => node(n.id(), n.lat(), n.lon(), collect(n.tags())),
            _ => {}
        })
        .map_err(|e| e.to_string())?;
    coords.sort_unstable_by_key(|c| c.0);
    let lookup = |id: i64| coords.binary_search_by_key(&id, |c| c.0).ok().map(|i| (coords[i].1, coords[i].2));
    eprintln!("pass 2: {} nodes near the area, {} point features ({:.1}s)", coords.len(), points.len(), t0.elapsed().as_secs_f32());

    // ---- pass 3: ways
    let mut ways: Vec<Value> = Vec::new();
    // geometry of multipolygon member ways, and whether they touch the box
    let mut member_geom: HashMap<i64, (Vec<Value>, bool)> = HashMap::new();
    read("ways")?
        .for_each(|el| {
            if let Element::Way(w) = el {
                let tags = collect(w.tags());
                let wanted = way_wanted(&tags);
                let member = member_ways.contains(&w.id());
                if !wanted && !member {
                    return;
                }
                let refs: Vec<i64> = w.refs().collect();
                let mut inside = false;
                let mut known = 0;
                let geom: Vec<Value> = refs
                    .iter()
                    .map(|&r| match lookup(r) {
                        Some((lat, lon)) => {
                            known += 1;
                            inside |= bbox.contains(lat, lon);
                            json!({"lat": round7(lat), "lon": round7(lon)})
                        }
                        None => Value::Null,
                    })
                    .collect();
                if known == 0 {
                    return;
                }
                if member {
                    member_geom.insert(w.id(), (geom.clone(), inside));
                }
                if wanted && inside {
                    ways.push(json!({"type": "way", "id": w.id(), "nodes": refs, "geometry": geom, "tags": tags_json(&tags)}));
                }
            }
        })
        .map_err(|e| e.to_string())?;
    eprintln!("pass 3: {} ways ({:.1}s)", ways.len(), t0.elapsed().as_secs_f32());

    // ---- relations that touch the box, with member geometry
    let mut rels: Vec<Value> = Vec::new();
    for r in &relations {
        if !r.members.iter().any(|m| m.0 == "way" && member_geom.get(&m.1).map(|g| g.1).unwrap_or(false)) {
            continue;
        }
        let members: Vec<Value> = r
            .members
            .iter()
            .map(|(typ, id, role)| {
                let mut m = json!({"type": typ, "ref": id, "role": role});
                if let Some((g, _)) = member_geom.get(id).filter(|_| *typ == "way") {
                    m["geometry"] = Value::Array(g.clone());
                }
                m
            })
            .collect();
        rels.push(json!({"type": "relation", "id": r.id, "members": members, "tags": tags_json(&r.tags)}));
    }

    // ---- write
    let tmp = format!("{output}.tmp");
    {
        let f = std::fs::File::create(&tmp).map_err(|e| format!("cannot create {tmp}: {e}"))?;
        let mut out = BufWriter::new(f);
        let io = |e: std::io::Error| e.to_string();
        write!(out, "{{\"version\":0.6,\"generator\":\"pbf2json\",\"osm3s\":{{\"copyright\":\"The data included in this document is from www.openstreetmap.org. The data is made available under ODbL.\"}},\"elements\":[").map_err(io)?;
        let mut first = true;
        for el in points.iter().chain(ways.iter()).chain(rels.iter()) {
            if !first {
                out.write_all(b",\n").map_err(io)?;
            }
            first = false;
            serde_json::to_writer(&mut out, el).map_err(|e| e.to_string())?;
        }
        out.write_all(b"]}\n").map_err(io)?;
        out.flush().map_err(io)?;
    }
    std::fs::rename(&tmp, output).map_err(|e| format!("cannot move {tmp} to {output}: {e}"))?;
    eprintln!(
        "wrote {output}: {} nodes, {} ways, {} relations ({:.1}s)",
        points.len(),
        ways.len(),
        rels.len(),
        t0.elapsed().as_secs_f32()
    );
    Ok(())
}

fn main() {
    if let Err(e) = run() {
        eprintln!("error: {e}");
        std::process::exit(1);
    }
}
