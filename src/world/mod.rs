//! Converts OpenStreetMap data into renderable chunks, collision data,
//! a drivable road graph and lookup structures (street names, districts).

mod features;
mod map2d;
mod mesh;
mod roads;
mod skyline;
mod style;

use crate::elevation::{self, Barrier, Elevation};
use crate::geom::{self, Grid};
use crate::osm::MapData;
use crate::render::{v3, GpuMesh, MeshBuilder, Renderer, MAT_WATER};
use crate::terrain::{self, height};
use crate::{landmarks, mielno, par, park, props};
use macroquad::math::Vec2;
use std::collections::HashMap;
pub use features::{Surface, SurfaceSeg};
pub use map2d::{join_chains, Map2D, MapLine, StreetLabel};
pub use mesh::{palm, perp, point_at, Chunks};
pub use roads::{hidden_tunnel, rail_style, road_style, waterway_half_width, RoadKind, RoadSeg, Roads};
pub use skyline::Skyline;
pub use style::{parse_colour, parse_num, pick, scale, NEON};
use features::{Density, LinesCtx, LinesPart, Names, Site};
use mesh::tree;
use map2d::build_labels;
use style::{map_area_col, WATER};

pub struct Edge {
    pub to: u32,
    pub speed: f32,
    /// lateral offset of the driving lane from the centreline (to the right)
    pub lane: f32,
}

pub struct Node {
    pub pos: Vec2,
    /// elevation of the road surface
    pub y: f32,
    pub edges: Vec<Edge>,
}

pub struct Place {
    pub pos: Vec2,
    pub name: String,
    pub radius: f32,
    /// a district of Koszalin (shown as "name, Koszalin") rather than a separate town or village
    pub in_koszalin: bool,
}

pub struct World {
    pub chunks: Vec<GpuMesh>,
    /// the Baltic Sea north of the coastline
    pub sea: Option<GpuMesh>,
    /// additive light geometry (lamp pools, halos), drawn after the opaque chunks
    pub glow: Vec<GpuMesh>,
    /// the terrain, in chunks
    pub ground: Vec<GpuMesh>,
    pub walls: Vec<(Vec2, Vec2)>,
    pub wall_grid: Grid,
    /// parapets and guard rails on bridges and ramps (they only stop what is at their height)
    pub barriers: Vec<Barrier>,
    barrier_grid: Grid,
    /// raised roads and railways (bridges, ramps): what vehicles can drive on above the ground
    surfaces: Vec<Surface>,
    surface_segs: Vec<SurfaceSeg>,
    surf_grid: Grid,
    pub segs: Vec<RoadSeg>,
    pub seg_grid: Grid,
    pub names: Vec<String>,
    pub nodes: Vec<Node>,
    pub node_grid: Grid,
    /// directed drivable edges (from, edge index in from.edges)
    pub dedges: Vec<(u32, u32)>,
    pub dedge_grid: Grid,
    pub places: Vec<Place>,
    /// street labels sorted by priority (major roads and long stretches first)
    pub labels: Vec<StreetLabel>,
    pub map2d: Map2D,
    /// heights of the static scenery, for aircraft
    pub skyline: Skyline,
    pub min: Vec2,
    pub max: Vec2,
    pub stats: String,
}

pub fn build(data: &MapData, sea_tris: &[[Vec2; 3]], renderer: &Renderer) -> World {
    // bounds from buildings: long roads, rivers and the coastline run far outside the downloaded area
    let (min, max) = geom::bounds_of(data.areas.iter().filter(|a| a.tags.contains_key("building")).flat_map(|a| a.outer.iter().copied()));
    let density = Density::of_buildings(data);
    let hints = landmarks::Hints::find(data);

    // ---- elevations of roads, railways and waterways (bridges, ramps)
    let elev = elevation::solve(data);

    // ---- linear features: roads, rails, waterways
    let mut names = Names::default();
    let way_names: Vec<Option<u32>> = data
        .ways
        .iter()
        .map(|w| {
            let (_, _, _, kind) = road_style(&w.tags)?;
            if hidden_tunnel(&w.tags, kind) {
                return None;
            }
            w.tags.get("name").map(|n| names.intern(n))
        })
        .collect();
    let junctions = features::road_junctions(data);
    let cx = LinesCtx { data, elev: &elev, density: &density, names: &way_names, junctions: &junctions };
    let (lines, mut meshes) = features::linear_features(&cx);
    let LinesPart { ch: _, barriers, surfaces, surface_segs, segs, map_lines, named, roads: road_count } = lines;
    let labels = build_labels(named);

    let mut seg_grid = Grid::new(40.0);
    for (i, s) in segs.iter().enumerate() {
        seg_grid.insert_segment(s.a, s.b, i as u32);
    }

    // ---- areas (landuse/nature/water) and buildings
    let roads = Roads { segs: &segs, grid: &seg_grid };
    let site = Site::new(data, roads);
    let (areas, area_meshes) = features::area_features(data, &site, &hints);
    meshes.extend(area_meshes);
    let (mut ch, pieces) = Chunks::concat(meshes);
    let mut walls = areas.walls;
    let building_count = areas.buildings;
    let mut tree_count = areas.trees;
    // Map: the sea, areas by layer, then the buildings on top
    let mut ground = areas.ground;
    ground.sort_by(|a, b| a.0.total_cmp(&b.0));
    let map_area_tris = sea_tris.iter().map(|t| (*t, map_area_col(WATER))).chain(ground.into_iter().map(|(_, t, c)| (t, map_area_col(c))));
    let map = Map2D { tris: map_area_tris.chain(areas.map.tris).collect(), lines: map_lines, outlines: areas.map.outlines };

    // single trees
    for p in &data.points {
        if p.tags.get("natural").is_some_and(|s| s == "tree") && !site.near_road(p.pos, 3.5) && !site.in_water(p.pos) {
            let (h1, h2) = (geom::hash01(p.pos.x, p.pos.y, 3), geom::hash01(p.pos.x, p.pos.y, 4));
            if p.tags.get("denotation").is_some_and(|d| d == "natural_monument") {
                park::old_tree(ch.at(p.pos), p.pos, h1);
            } else if geom::hash01(p.pos.x, p.pos.y, 9) < hints.park.palm_share(p.pos, 0.7) || mielno::in_resort(p.pos) {
                palm(ch.at(p.pos), p.pos, h1, h2);
            } else {
                tree(ch.at(p.pos), p.pos, h1, h2);
            }
            tree_count += 1;
        }
    }

    // street furniture, walls, piers, masts, boats, beach umbrellas
    let mut prop_count = props::build(&mut ch, data, roads, &mut walls, &hints.park);

    // Mielno: palms along the streets, the deptak, the set pieces and the beach
    for w in &data.ways {
        let Some((hw, _, _, kind)) = road_style(&w.tags) else { continue };
        if matches!(kind, RoadKind::Major | RoadKind::Minor) && !w.tags.contains_key("tunnel") && w.pts.iter().any(|p| mielno::in_resort(*p)) {
            tree_count += mielno::road_palms(&mut ch, &w.pts, hw, &|p| site.in_building(p) || site.near_road(p, 2.6));
        }
    }
    prop_count += mielno::build(&mut ch, data, roads, &mut walls, &|p| site.in_building(p));

    // the Baltic Sea north of the coastline
    let sea = {
        let mut mb = MeshBuilder::new();
        for t in sea_tris {
            mb.tri_m(v3(t[0], 0.19), v3(t[1], 0.19), v3(t[2], 0.19), WATER, MAT_WATER);
        }
        renderer.upload(&mb)
    };

    let mut wall_grid = Grid::new(24.0);
    for (i, (a, b)) in walls.iter().enumerate() {
        wall_grid.insert_segment(*a, *b, i as u32);
    }

    let (nodes, node_grid, dedges, dedge_grid) = road_graph(data, &elev);
    let places = places(data);

    // ---- ground: the full terrain grid around the city, coarser beyond
    let ground = terrain::ground_meshes(renderer, min - Vec2::splat(1500.0), max + Vec2::splat(1500.0), 6000.0);

    let mut barrier_grid = Grid::new(24.0);
    for (i, b) in barriers.iter().enumerate() {
        barrier_grid.insert_segment(b.a, b.b, i as u32);
    }
    let mut surf_grid = Grid::new(30.0);
    for (k, s) in surface_segs.iter().enumerate() {
        let pts = &surfaces[s.surface as usize].pts;
        let (a, b) = (pts[s.seg as usize], pts[s.seg as usize + 1]);
        surf_grid.insert_aabb(a.min(b) - Vec2::splat(s.hw + 1.0), a.max(b) + Vec2::splat(s.hw + 1.0), k as u32);
    }

    // ---- skyline raster for aircraft (from the opaque geometry, before it goes to the GPU)
    let mut skyline = Skyline::new(min, max);
    skyline.add_meshes(&ch.map.values().collect::<Vec<_>>());
    // only solid structures count: trees and street furniture are flown through
    skyline.keep_solid(&walls, &site.footprints);

    // ---- upload chunks
    let verts = ch.map.values().chain(ch.glow.values()).map(|mb| mb.v.len()).sum::<usize>();
    let chunks: Vec<GpuMesh> = ch.map.values().filter_map(|mb| renderer.upload(mb)).collect();
    let glow: Vec<GpuMesh> = ch.glow.values().filter_map(|mb| renderer.upload(mb)).collect();
    // the CPU copies of the meshes are no longer needed
    par::drop_later((ch, pieces));

    let stats = format!(
        "{} buildings, {} road ways, {} trees, {} props, {} chunks, {:.1}M vertices, {} graph nodes, {} raised lines",
        building_count,
        road_count,
        tree_count,
        prop_count,
        chunks.len(),
        verts as f32 / 1e6,
        nodes.len(),
        surfaces.len()
    );

    World {
        chunks,
        sea,
        glow,
        ground,
        walls,
        wall_grid,
        barriers,
        barrier_grid,
        surfaces,
        surface_segs,
        surf_grid,
        segs,
        seg_grid,
        names: names.list,
        nodes,
        node_grid,
        dedges,
        dedge_grid,
        places,
        labels,
        map2d: map,
        skyline,
        min,
        max,
        stats,
    }
}

/// The graph of drivable roads for AI traffic: nodes (with their outgoing edges), a grid of the
/// nodes with edges, the directed edges and a grid of their midpoints.
fn road_graph(data: &MapData, elev: &Elevation) -> (Vec<Node>, Grid, Vec<(u32, u32)>, Grid) {
    let mut node_of: HashMap<u64, u32> = HashMap::new();
    let mut nodes: Vec<Node> = Vec::new();
    for w in &data.ways {
        let Some((hw, _, _, kind)) = road_style(&w.tags) else { continue };
        if !kind.drivable_ai() || w.nodes.len() != w.pts.len() {
            continue;
        }
        let t = &w.tags;
        let ow = t.get("oneway").map(|s| s.as_str());
        let roundabout = t.get("junction").is_some_and(|j| j == "roundabout");
        let (fwd, back) = match ow {
            Some("yes" | "true" | "1") => (true, false),
            Some("-1") => (false, true),
            _ if roundabout => (true, false),
            _ => (true, true),
        };
        let speed = match kind {
            RoadKind::Major => 14.0,
            RoadKind::Minor => 8.5,
            _ => 5.0,
        };
        let lane = if fwd && back { (hw * 0.5).min(2.0) } else { 0.0 };
        let idx: Vec<u32> = w
            .nodes
            .iter()
            .zip(&w.pts)
            .map(|(id, p)| {
                *node_of.entry(*id).or_insert_with(|| {
                    nodes.push(Node { pos: *p, y: elev.node_elev(*id, *p), edges: Vec::new() });
                    (nodes.len() - 1) as u32
                })
            })
            .collect();
        for k in idx.windows(2) {
            let (a, b) = (k[0], k[1]);
            if a == b {
                continue;
            }
            if fwd {
                nodes[a as usize].edges.push(Edge { to: b, speed, lane });
            }
            if back {
                nodes[b as usize].edges.push(Edge { to: a, speed, lane });
            }
        }
    }
    let mut node_grid = Grid::new(60.0);
    let mut dedges = Vec::new();
    let mut dedge_grid = Grid::new(100.0);
    for (i, n) in nodes.iter().enumerate() {
        if !n.edges.is_empty() {
            node_grid.insert_aabb(n.pos, n.pos, i as u32);
        }
        for (k, e) in n.edges.iter().enumerate() {
            let mid = (n.pos + nodes[e.to as usize].pos) * 0.5;
            dedge_grid.insert_aabb(mid, mid, dedges.len() as u32);
            dedges.push((i as u32, k as u32));
        }
    }
    (nodes, node_grid, dedges, dedge_grid)
}

/// Named places: districts of Koszalin, towns and villages around it.
fn places(data: &MapData) -> Vec<Place> {
    let mut places = Vec::new();
    for p in &data.points {
        let (Some(pl), Some(name)) = (p.tags.get("place"), p.tags.get("name")) else { continue };
        let radius = match pl.as_str() {
            "town" => 2200.0,
            "suburb" | "quarter" => 1300.0,
            "neighbourhood" => 700.0,
            "village" => 1200.0,
            "hamlet" | "locality" | "isolated_dwelling" => 500.0,
            _ => continue,
        };
        // (Unieście and the osiedla of Mielno are parts of Mielno, not of Koszalin)
        let in_koszalin = (matches!(pl.as_str(), "suburb" | "quarter" | "neighbourhood") || p.tags.get("is_in:city").is_some_and(|c| c == "Koszalin")) && !mielno::in_resort(p.pos);
        places.push(Place { pos: p.pos, name: name.clone(), radius, in_koszalin });
    }
    places
}

impl World {
    /// Push a circle at height `y` out of building walls and the barriers at that height.
    /// Returns accumulated push normal (zero if none).
    pub fn collide_circle(&self, p: &mut Vec2, r: f32, y: f32) -> Vec2 {
        let mut total = Vec2::ZERO;
        for _ in 0..2 {
            let q0 = *p;
            let mut best: Option<(f32, Vec2)> = None;
            let mut test = |a: Vec2, b: Vec2| {
                let (c, _) = geom::closest_point_on_segment(q0, a, b);
                let d = q0 - c;
                let dist = d.length();
                if dist < r {
                    let n = if dist > 1e-4 { d / dist } else { Vec2::new(b.y - a.y, a.x - b.x).normalize_or_zero() };
                    let pen = r - dist;
                    if best.is_none_or(|(bp, _)| pen > bp) {
                        best = Some((pen, n));
                    }
                }
            };
            self.wall_grid.query(q0 - Vec2::splat(r), q0 + Vec2::splat(r), |i| {
                let (a, b) = self.walls[i as usize];
                test(a, b);
            });
            self.barrier_grid.query(q0 - Vec2::splat(r), q0 + Vec2::splat(r), |i| {
                let b = &self.barriers[i as usize];
                if y >= b.lo && y <= b.hi {
                    test(b.a, b.b);
                }
            });
            let Some((pen, n)) = best else { break };
            *p += n * (pen + 0.001);
            total += n;
        }
        total.normalize_or_zero()
    }

    /// Height of what can be stood or driven on at `p`, for something now at height `y`: the
    /// ground, or a bridge or ramp at most a step above `y` (so the road under a bridge stays
    /// under it).
    ///
    /// A segment's surface also covers a round cap past its ends, at the height of the end. That
    /// fills the corners of bends, but on a slope the cap of a segment further on (higher up a
    /// ramp, or the end of the ramp over a sloping deck) would lift the wheels ahead of the
    /// surface they are on, a step at every node. So a cap does not count where a surface at
    /// least as wide passing through its end is nearer: that surface carries on from there.
    pub fn ground_y(&self, p: Vec2, y: f32) -> f32 {
        const N: usize = 24;
        // (height, surface, half width, distance, end of the cap or None if beside the segment)
        let mut hits: [(f32, u32, f32, f32, Option<Vec2>); N] = [(0.0, 0, 0.0, 0.0, None); N];
        let mut n = 0;
        self.surf_grid.query(p, p, |k| {
            let SurfaceSeg { surface, seg, hw } = self.surface_segs[k as usize];
            let Surface { pts, prof } = &self.surfaces[surface as usize];
            let (a, b) = (pts[seg as usize], pts[seg as usize + 1]);
            let (q, t) = geom::closest_point_on_segment(p, a, b);
            let d = q.distance(p);
            if d > hw + 0.6 {
                return;
            }
            let e = prof.at(pts, seg as usize, t, p);
            if e > y + 1.2 {
                return;
            }
            if n < N {
                hits[n] = (e, surface, hw, d, (t <= 0.0 || t >= 1.0).then_some(q));
                n += 1;
            }
        });
        let hits = &hits[..n];
        let carried_on = |end: Vec2, hw: f32, d: f32| {
            hits.iter().any(|&(_, s, hw2, d2, _)| hw2 >= hw - 0.5 && d2 < d - 1e-3 && self.surfaces[s as usize].pts.iter().any(|v| v.distance_squared(end) < 1e-4))
        };
        hits.iter().filter(|&&(_, _, hw, d, c)| c.is_none_or(|end| !carried_on(end, hw, d))).fold(height(p), |best, &(e, ..)| best.max(e))
    }

    /// Fraction along a->b of the first building wall hit (1.0 if none).
    pub fn raycast(&self, a: Vec2, b: Vec2) -> f32 {
        let mut best = 1.0f32;
        let r = b - a;
        self.wall_grid.query(a.min(b), a.max(b), |i| {
            let (p, q) = self.walls[i as usize];
            let s = q - p;
            let denom = r.perp_dot(s);
            if denom.abs() < 1e-9 {
                return;
            }
            let t = (p - a).perp_dot(s) / denom;
            let u = (p - a).perp_dot(r) / denom;
            if (0.0..=1.0).contains(&t) && (0.0..=1.0).contains(&u) {
                best = best.min(t);
            }
        });
        best
    }

    pub fn street_at(&self, p: Vec2) -> Option<&str> {
        let r = 30.0;
        let mut best: Option<(f32, u32)> = None;
        self.seg_grid.query(p - Vec2::splat(r), p + Vec2::splat(r), |i| {
            let s = &self.segs[i as usize];
            if let Some(n) = s.name {
                let (q, _) = geom::closest_point_on_segment(p, s.a, s.b);
                let mut d = q.distance(p);
                if !matches!(s.kind, RoadKind::Major | RoadKind::Minor | RoadKind::Living | RoadKind::Pedestrian) {
                    d += 8.0;
                }
                if d < r && best.is_none_or(|(bd, _)| d < bd) {
                    best = Some((d, n));
                }
            }
        });
        best.map(|(_, n)| self.names[n as usize].as_str())
    }

    /// Nearest district or place: (name, whether it is part of Koszalin).
    pub fn district_at(&self, p: Vec2) -> Option<(&str, bool)> {
        self.places
            .iter()
            .filter(|pl| pl.pos.distance(p) < pl.radius)
            .min_by(|a, b| (a.pos.distance(p) / a.radius).partial_cmp(&(b.pos.distance(p) / b.radius)).unwrap())
            .map(|pl| (pl.name.as_str(), pl.in_koszalin))
    }

    pub fn nearest_node(&self, p: Vec2) -> Option<u32> {
        let mut r = 60.0;
        while r < 5000.0 {
            let mut best: Option<(f32, u32)> = None;
            self.node_grid.query(p - Vec2::splat(r), p + Vec2::splat(r), |i| {
                let d = self.nodes[i as usize].pos.distance(p);
                if d < r && best.is_none_or(|(bd, _)| d < bd) {
                    best = Some((d, i));
                }
            });
            if let Some((_, i)) = best {
                return Some(i);
            }
            r *= 2.0;
        }
        None
    }
}
