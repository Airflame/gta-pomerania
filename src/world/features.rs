//! Building the meshes of the linear features (roads, railways, waterways) and the areas
//! (land use, water, buildings), in parallel parts that are joined in order.

use crate::elevation::{self, Barrier, Elevation, Profile};
use crate::geom::{self, Grid};
use crate::osm::{Area, MapData};
use crate::render::{MAT_GLOW, MAT_TINT, MAT_WATER, MAT_WET};
use crate::terrain::GROUND_UV;
use crate::{buildings, campus, landmarks, mielno, par, park};
use macroquad::math::Vec2;
use std::collections::HashMap;
use super::{map2d::{label_rank, Map2D, MapLine}, mesh::{conformed, dashed, palm, ribbon, street_lamps, tree, Chunks, Cuts}, roads::{hidden_tunnel, oneway, rail_style, road_style, waterway_half_width, RoadKind, RoadSeg, Roads}, style::{area_style, PARKING, WATER}};

/// Number of buildings per 80 m cell: streets in built-up areas get pavements.
pub(super) struct Density(HashMap<(i32, i32), u32>);

impl Density {
    const CELL: f32 = 80.0;

    fn cell(p: Vec2) -> (i32, i32) {
        ((p.x / Self::CELL).floor() as i32, (p.y / Self::CELL).floor() as i32)
    }

    pub(super) fn of_buildings(data: &MapData) -> Density {
        let mut d = HashMap::new();
        for a in data.areas.iter().filter(|a| a.tags.contains_key("building")) {
            if let Some(p) = a.outer.first() {
                *d.entry(Self::cell(*p)).or_insert(0) += 1;
            }
        }
        Density(d)
    }

    /// At least 8 buildings in the 3 x 3 cells around `p`.
    fn urban(&self, p: Vec2) -> bool {
        let (cx, cy) = Self::cell(p);
        let n: u32 = (-1..=1).flat_map(|dx| (-1..=1).map(move |dy| (cx + dx, cy + dy))).map(|c| self.0.get(&c).copied().unwrap_or(0)).sum();
        n >= 8
    }
}

/// Street names, each stored once.
#[derive(Default)]
pub(super) struct Names {
    pub(super) list: Vec<String>,
    pub(super) index: HashMap<String, u32>,
}

impl Names {
    pub(super) fn intern(&mut self, name: &str) -> u32 {
        if let Some(i) = self.index.get(name) {
            return *i;
        }
        self.list.push(name.to_string());
        self.index.insert(name.to_string(), (self.list.len() - 1) as u32);
        (self.list.len() - 1) as u32
    }
}

/// A raised road or railway (on a bridge or a ramp) that vehicles can drive on.
pub struct Surface {
    pub pts: Vec<Vec2>,
    pub prof: Profile,
}

/// A raised segment of a surface, with its half width (indexed in a grid).
#[derive(Clone, Copy)]
pub struct SurfaceSeg {
    pub surface: u32,
    pub seg: u32,
    pub hw: f32,
}

/// What the roads, railways and waterways in a range of ways add to the world.
#[derive(Default)]
pub(super) struct LinesPart {
    pub(super) ch: Chunks,
    pub(super) barriers: Vec<Barrier>,
    pub(super) surfaces: Vec<Surface>,
    pub(super) surface_segs: Vec<SurfaceSeg>,
    pub(super) segs: Vec<RoadSeg>,
    pub(super) map_lines: Vec<MapLine>,
    /// pieces of named streets, for the map labels: (most important kind, polylines)
    pub(super) named: HashMap<u32, (RoadKind, Vec<Vec<Vec2>>)>,
    pub(super) roads: usize,
}

impl LinesPart {
    /// Adds the raised parts of a line to the drivable surfaces.
    fn add_surface(&mut self, pts: &[Vec2], prof: &Profile, hw: f32) {
        if !prof.raised() {
            return;
        }
        for i in 0..pts.len() - 1 {
            if prof.straight[i] || prof.off[i] > 0.05 || prof.off[i + 1] > 0.05 {
                self.surface_segs.push(SurfaceSeg { surface: self.surfaces.len() as u32, seg: i as u32, hw });
            }
        }
        self.surfaces.push(Surface { pts: pts.to_vec(), prof: prof.clone() });
    }

    /// Appends the next part (in way order), apart from its chunks.
    fn append(&mut self, o: LinesPart) {
        self.barriers.extend(o.barriers);
        let base = self.surfaces.len() as u32;
        self.surfaces.extend(o.surfaces);
        self.surface_segs.extend(o.surface_segs.into_iter().map(|s| SurfaceSeg { surface: s.surface + base, ..s }));
        self.segs.extend(o.segs);
        self.map_lines.extend(o.map_lines);
        for (name, (kind, lines)) in o.named {
            let e = self.named.entry(name).or_insert((kind, Vec::new()));
            if label_rank(kind) < label_rank(e.0) {
                e.0 = kind;
            }
            e.1.extend(lines);
        }
        self.roads += o.roads;
    }
}

/// Read-only inputs for building the linear features.
pub(super) struct LinesCtx<'a> {
    pub(super) data: &'a MapData,
    pub(super) elev: &'a Elevation,
    pub(super) density: &'a Density,
    /// street name of each way
    pub(super) names: &'a [Option<u32>],
    /// the roads meeting at each junction (see `road_junctions`)
    pub(super) junctions: &'a HashMap<u64, Vec<u32>>,
}

/// Priority at a junction: a road's markings stop on roads of the same or a higher class.
fn class(kind: RoadKind) -> u8 {
    match kind {
        RoadKind::Major => 3,
        RoadKind::Minor => 2,
        RoadKind::Living => 1,
        _ => 0,
    }
}

/// The drawn roads cars drive on (see `RoadKind::drivable`): half width and kind.
fn junction_road(t: &crate::osm::Tags) -> Option<(f32, RoadKind)> {
    let (hw, _, _, kind) = road_style(t)?;
    (kind.drivable() && !hidden_tunnel(t, kind)).then_some((hw, kind))
}

/// The OSM nodes where two or more drivable roads meet, with the ways meeting there.
pub(super) fn road_junctions(data: &MapData) -> HashMap<u64, Vec<u32>> {
    let mut at: HashMap<u64, Vec<u32>> = HashMap::new();
    for (wi, w) in data.ways.iter().enumerate() {
        if junction_road(&w.tags).is_none() {
            continue;
        }
        for &n in w.nodes.iter().filter(|&&n| n != 0) {
            let ways = at.entry(n).or_default();
            if ways.last() != Some(&(wi as u32)) {
                ways.push(wi as u32);
            }
        }
    }
    at.retain(|_, ways| {
        ways.sort_unstable();
        ways.dedup();
        ways.len() >= 2
    });
    at
}

/// The asphalt of the other roads at the junctions of road `wi` that its markings must not
/// cross: those of class `min_class` or higher, within reach of the markings near each junction.
fn junction_cuts(data: &MapData, junctions: &HashMap<u64, Vec<u32>>, wi: usize, min_class: u8) -> Cuts {
    const REACH: f32 = 30.0;
    let w = &data.ways[wi];
    let mut cuts = Cuts::default();
    for (k, n) in w.nodes.iter().enumerate() {
        let Some(ways) = junctions.get(n) else { continue };
        let node = w.pts[k];
        for &oi in ways.iter().filter(|&&oi| oi as usize != wi) {
            let o = &data.ways[oi as usize];
            let Some((hw, _)) = junction_road(&o.tags).filter(|(_, kind)| class(*kind) >= min_class) else { continue };
            for s in o.pts.windows(2) {
                // the band ends square at the junction itself, round elsewhere
                let (a, b) = if s[1].distance_squared(node) < 1e-4 { (s[1], s[0]) } else { (s[0], s[1]) };
                if a.distance_squared(node) < 1e-4 {
                    cuts.add(a, b, hw);
                } else if geom::closest_point_on_segment(node, a, b).0.distance(node) < REACH {
                    // a stretch past the junction: round at both ends
                    cuts.add(a, b, hw);
                    cuts.add(b, a, hw);
                }
            }
        }
    }
    cuts
}

/// Road, railway or waterway `wi`: ground ribbons, markings, lamps, bridges and tunnels, the
/// road segments for lookups and the lines of the 2D map.
fn linear_feature(out: &mut LinesPart, cx: &LinesCtx, wi: usize) {
    let w = &cx.data.ways[wi];
    let t = &w.tags;
    let line = cx.elev.line_of(wi);
    let flat;
    let prof = match line {
        Some(l) => &cx.elev.profiles[l],
        None => {
            flat = Profile::flat(&w.pts);
            &flat
        }
    };
    let ch = &mut out.ch;
    if let Some((hw, col, y, kind)) = road_style(t) {
        if hidden_tunnel(t, kind) {
            return;
        }
        out.roads += 1;
        let resort = mielno::in_resort(w.pts[w.pts.len() / 2]);
        let col = match kind {
            RoadKind::Pedestrian if resort => [232, 204, 178],
            RoadKind::Foot if resort => [222, 196, 176],
            _ => col,
        };
        let mat = if matches!(kind, RoadKind::Major | RoadKind::Minor | RoadKind::Living | RoadKind::Service) { MAT_WET } else { MAT_TINT };
        ribbon(ch, &w.pts, prof, hw, y, col, true, mat);
        let pavement = matches!(kind, RoadKind::Major | RoadKind::Minor) && cx.density.urban(w.pts[w.pts.len() / 2]);
        if pavement {
            // pavement on both sides, with a kerb line
            ribbon(ch, &w.pts, prof, hw + 2.3, 0.31, [176, 160, 176], false, MAT_TINT);
            ribbon(ch, &w.pts, prof, hw + 0.25, 0.33, [206, 198, 210], false, MAT_TINT);
        }
        if let Some(l) = line {
            // decks, ramps and tunnels
            let deck_hw = if pavement { hw + 2.3 } else { hw };
            let trim = (kind == RoadKind::Major).then_some(if resort { [255, 196, 70] } else { [255, 70, 180] });
            elevation::structures(ch, cx.elev, l, &w.pts, deck_hw, y, trim, &mut out.barriers);
            if cx.elev.lines[l].tunnel {
                elevation::tunnel(ch, cx.elev, l, &w.pts, deck_hw, [120, 230, 255]);
            }
            out.add_surface(&w.pts, prof, deck_hw);
        }
        let ch = &mut out.ch;
        if !t.contains_key("tunnel") {
            match kind {
                RoadKind::Major if hw >= 3.0 => street_lamps(ch, &w.pts, prof, hw, y, 36.0, hw >= 5.0),
                RoadKind::Minor => street_lamps(ch, &w.pts, prof, hw, y, 48.0, false),
                _ => {}
            }
        }
        // markings stop at junctions: centre lines on roads of the same or a higher class, edge
        // lines at any side road (each on the other's asphalt would z-fight with its markings)
        if matches!(kind, RoadKind::Major | RoadKind::Minor) && !oneway(t) && hw >= 2.9 {
            let cuts = junction_cuts(cx.data, cx.junctions, wi, class(kind));
            dashed(ch, &w.pts, prof, 0.0, y + 0.04, 3.0, 6.0, [255, 196, 110], MAT_GLOW, &cuts);
        }
        if kind == RoadKind::Major && hw >= 5.0 {
            // edge lines
            let edge = if resort { [255, 196, 70] } else { [255, 70, 180] };
            let cuts = junction_cuts(cx.data, cx.junctions, wi, 0);
            dashed(ch, &w.pts, prof, hw - 0.4, y + 0.04, 50.0, 0.01, edge, MAT_GLOW, &cuts);
            dashed(ch, &w.pts, prof, -(hw - 0.4), y + 0.04, 50.0, 0.01, edge, MAT_GLOW, &cuts);
        }
        let name = cx.names[wi];
        if let Some(n) = name {
            let e = out.named.entry(n).or_insert((kind, Vec::new()));
            if label_rank(kind) < label_rank(e.0) {
                e.0 = kind;
            }
            e.1.push(w.pts.clone());
        }
        let col = match kind {
            RoadKind::Major => [255, 64, 176],
            RoadKind::Minor | RoadKind::Living => [110, 214, 255],
            RoadKind::Service => [104, 112, 180],
            RoadKind::Cycle => [200, 90, 220],
            _ => [120, 96, 150],
        };
        let width = match kind {
            RoadKind::Major => (hw * 2.0).max(9.0),
            RoadKind::Minor | RoadKind::Living => (hw * 2.0).max(6.0),
            RoadKind::Service => 4.0,
            _ => 2.5,
        };
        for s in w.pts.windows(2) {
            out.segs.push(RoadSeg { a: s[0], b: s[1], kind, name });
            out.map_lines.push(MapLine { a: s[0], b: s[1], width, col });
        }
    } else if t.contains_key("railway") {
        let Some((gauge, active)) = rail_style(t) else { return };
        let bed = gauge * 0.5 + 1.2;
        ribbon(ch, &w.pts, prof, bed, 0.22, [110, 96, 100], false, MAT_TINT);
        if let Some(l) = line {
            elevation::structures(ch, cx.elev, l, &w.pts, bed, 0.22, None, &mut out.barriers);
            out.add_surface(&w.pts, prof, bed);
        }
        if active {
            for side in [-1.0f32, 1.0] {
                let rail = geom::offset_polyline(&w.pts, side * gauge * 0.5);
                ribbon(&mut out.ch, &rail, prof, 0.05, 0.38, [150, 140, 170], false, MAT_TINT);
            }
        }
        out.map_lines.extend(w.pts.windows(2).map(|s| MapLine { a: s[0], b: s[1], width: 3.0, col: [150, 128, 190] }));
    } else if let Some(hw) = waterway_half_width(t) {
        ribbon(ch, &w.pts, prof, hw, 0.21, WATER, true, MAT_WATER);
        out.map_lines.extend(w.pts.windows(2).map(|s| MapLine { a: s[0], b: s[1], width: (hw * 2.0).max(3.0), col: [40, 190, 240] }));
    }
}

/// What the areas (land use, water, buildings) in a range add to the world.
#[derive(Default)]
pub(super) struct AreasPart {
    pub(super) ch: Chunks,
    pub(super) walls: Vec<(Vec2, Vec2)>,
    /// building footprints and outlines for the 2D map
    pub(super) map: Map2D,
    /// land use for the 2D map: (layer height, triangle, colour)
    pub(super) ground: Vec<(f32, [Vec2; 3], [u8; 3])>,
    pub(super) buildings: usize,
    pub(super) trees: usize,
}

impl AreasPart {
    /// Appends the next part (in area order), apart from its chunks.
    fn append(&mut self, o: AreasPart) {
        self.walls.extend(o.walls);
        self.map.tris.extend(o.map.tris);
        self.map.lines.extend(o.map.lines);
        self.map.outlines.extend(o.map.outlines);
        self.ground.extend(o.ground);
        self.buildings += o.buildings;
        self.trees += o.trees;
    }
}

/// The road network and the building footprints, for placing things clear of them.
pub struct Site<'a> {
    pub roads: Roads<'a>,
    pub footprints: Vec<&'a [Vec2]>,
    footprint_grid: Grid,
    /// ponds, lakes and rivers drawn as areas (with their islands)
    water: Vec<&'a Area>,
    water_grid: Grid,
}

impl<'a> Site<'a> {
    pub(super) fn new(data: &'a MapData, roads: Roads<'a>) -> Site<'a> {
        let footprints: Vec<&[Vec2]> = data.areas.iter().filter(|a| a.tags.contains_key("building")).map(|a| a.outer.as_slice()).collect();
        let mut footprint_grid = Grid::new(40.0);
        for (i, f) in footprints.iter().enumerate() {
            let (lo, hi) = geom::bounds(f);
            footprint_grid.insert_aabb(lo, hi, i as u32);
        }
        let water: Vec<&Area> = data.areas.iter().filter(|a| area_style(&a.tags).is_some_and(|s| s.0 == WATER)).collect();
        let mut water_grid = Grid::new(128.0);
        for (i, a) in water.iter().enumerate() {
            let (lo, hi) = geom::bounds(&a.outer);
            water_grid.insert_aabb(lo, hi, i as u32);
        }
        Site { roads, footprints, footprint_grid, water, water_grid }
    }

    /// Is `p` on water (and not on an island)?
    pub fn in_water(&self, p: Vec2) -> bool {
        let mut hit = false;
        self.water_grid.query(p, p, |i| hit = hit || in_area(p, self.water[i as usize]));
        hit
    }

    /// Is `p` inside a building other than the one with footprint `own`?
    pub fn in_other_building(&self, p: Vec2, own: &[Vec2]) -> bool {
        let mut hit = false;
        self.footprint_grid.query(p, p, |i| {
            let f = self.footprints[i as usize];
            hit = hit || (!std::ptr::eq(f, own) && geom::point_in_polygon(p, f));
        });
        hit
    }

    /// Is `p` inside a building?
    pub fn in_building(&self, p: Vec2) -> bool {
        let mut hit = false;
        self.footprint_grid.query(p, p, |i| hit = hit || geom::point_in_polygon(p, self.footprints[i as usize]));
        hit
    }

    /// Is a road (not a footpath, cycleway or track) within `r` of `p`?
    pub fn near_road(&self, p: Vec2, r: f32) -> bool {
        self.roads.any_near(p, r, RoadKind::wide)
    }
}

/// Builds the linear features of all ways on all cores. Returns what they add to the world
/// apart from the meshes, and the meshes of each part (in way order).
pub(super) fn linear_features(cx: &LinesCtx) -> (LinesPart, Vec<Chunks>) {
    let mut lines = LinesPart::default();
    let mut meshes = Vec::new();
    for mut part in par::map_ranges(cx.data.ways.len(), |r| {
        let mut out = LinesPart::default();
        r.for_each(|wi| linear_feature(&mut out, cx, wi));
        out
    }) {
        meshes.push(std::mem::take(&mut part.ch));
        lines.append(part);
    }
    (lines, meshes)
}

/// Builds all areas on all cores. Returns what they add to the world apart from the meshes,
/// and the meshes of each part (in area order).
pub(super) fn area_features(data: &MapData, site: &Site, hints: &landmarks::Hints) -> (AreasPart, Vec<Chunks>) {
    let lifts = layer_lifts(data);
    let mut areas = AreasPart::default();
    let mut meshes = Vec::new();
    for mut part in par::map_ranges(data.areas.len(), |r| {
        let mut out = AreasPart::default();
        r.for_each(|i| area_feature(&mut out, &data.areas[i], lifts[i], site, hints));
        out
    }) {
        meshes.push(std::mem::take(&mut part.ch));
        areas.append(part);
    }
    (areas, meshes)
}

/// Is `p` inside the area (and not in one of its holes)?
fn in_area(p: Vec2, a: &Area) -> bool {
    geom::point_in_polygon(p, &a.outer) && !a.holes.iter().any(|h| geom::point_in_polygon(p, h))
}

/// Do two areas overlap? (corners and edge midpoints of each tested against the other; areas
/// that only share a border may count as overlapping, which costs nothing)
fn overlap(a: &Area, b: &Area) -> bool {
    let probe = |x: &Area, y: &Area| x.outer.windows(2).any(|w| in_area(w[0], y) || in_area((w[0] + w[1]) * 0.5, y));
    probe(a, b) || probe(b, a)
}

/// Extra height (under 1 cm) for each ground layer. The land-use classes share heights
/// (`area_style`), and two layers at one height z-fight where they overlap (a church's
/// `religious` plot inside `residential`, `farmland` over `residential`, `wetland` on `grassland`).
/// So the smaller area goes on top: one sub-layer above the highest larger area of the same
/// height that it overlaps. Sub-layers are 2 mm apart, at most four of them, so that every layer
/// keeps 2 mm from its neighbours and from the next class 1 cm up: the depth buffer tells 2 mm
/// apart to the fog's end, not the fractions of a millimetre that halving steps came down to
/// (reed beds in a swamp in a marsh by Lubiatowo lake, 0.6 mm under the forest, flickered).
/// Deeper stacks are rare (two areas in the whole map) and share the top sub-layer.
fn layer_lifts(data: &MapData) -> Vec<f32> {
    struct Layer {
        i: usize,
        y: f32,
        size: f32,
        lo: Vec2,
        hi: Vec2,
    }
    let mut layers: Vec<Layer> = data
        .areas
        .iter()
        .enumerate()
        .filter(|(_, a)| a.outer.len() >= 4 && !a.tags.contains_key("building"))
        .filter_map(|(i, a)| {
            let (_, y, _) = area_style(&a.tags)?;
            let (lo, hi) = geom::bounds(&a.outer);
            Some(Layer { i, y, size: geom::signed_area(&a.outer).abs(), lo, hi })
        })
        .collect();
    // by height, then largest first (index for ties: the result must not depend on the run)
    layers.sort_by(|a, b| a.y.total_cmp(&b.y).then(b.size.total_cmp(&a.size)).then(a.i.cmp(&b.i)));
    let mut level = vec![0u32; data.areas.len()];
    let mut start = 0;
    while start < layers.len() {
        let end = start + layers[start..].iter().position(|l| l.y != layers[start].y).unwrap_or(layers.len() - start);
        // each height on its own: the larger areas already placed are in the grid
        let mut grid = Grid::new(256.0);
        for (k, l) in layers[start..end].iter().enumerate() {
            let mut top = None;
            grid.query(l.lo, l.hi, |j| {
                let o = &layers[start + j as usize];
                let under = level[o.i];
                if top.is_none_or(|t| under > t) && o.lo.cmple(l.hi).all() && l.lo.cmple(o.hi).all() && overlap(&data.areas[l.i], &data.areas[o.i]) {
                    top = Some(under);
                }
            });
            level[l.i] = top.map_or(0, |t| t + 1);
            grid.insert_aabb(l.lo, l.hi, k as u32);
        }
        start = end;
    }
    const STEP: f32 = 0.002;
    const LEVELS: u32 = 4;
    level.iter().map(|&k| STEP * k.min(LEVELS) as f32).collect()
}

/// Area `a`: a building, or a ground layer (land use, water) with trees scattered over it,
/// `lift` above its class's height (see `layer_lifts`).
fn area_feature(out: &mut AreasPart, a: &Area, lift: f32, site: &Site, hints: &landmarks::Hints) {
    let ch = &mut out.ch;
    if a.tags.contains_key("building") {
        out.buildings += 1;
        if !park::try_build(ch, a, &mut out.walls, &mut out.map) && !campus::try_build(ch, a, &mut out.walls, &mut out.map) && !landmarks::try_build(ch, a, &mut out.walls, &mut out.map, hints) {
            buildings::add_building(ch, site.roads, &a.outer, &a.holes, &a.tags, &|p| site.in_other_building(p, &a.outer), &mut out.walls, &mut out.map);
        }
        return;
    }
    let Some((col, y, spacing)) = area_style(&a.tags) else { return };
    let y = y + lift;
    let outer = geom::open_ring(&a.outer);
    if outer.len() < 3 {
        return;
    }
    let holes: Vec<Vec<Vec2>> = a.holes.iter().map(|h| geom::open_ring(h)).filter(|h| h.len() >= 3).collect();
    let tris = geom::triangulate(&outer, &holes);
    let c = geom::centroid(&outer);
    {
        let mb = ch.drape(c);
        let mat = if col == WATER { MAT_WATER } else if col == PARKING { MAT_WET } else { MAT_TINT };
        // ground pattern: crop rows on farmland, mowing stripes on lawns (direction per area)
        let g = |k: &str| a.tags.get(k).map(|s| s.as_str());
        let pattern = if g("landuse") == Some("farmland") {
            -2.0
        } else if matches!(g("leisure"), Some("park" | "garden" | "pitch")) || matches!(g("landuse"), Some("grass" | "meadow" | "village_green" | "recreation_ground")) {
            -3.0
        } else {
            GROUND_UV[1]
        };
        let uv = [geom::hash01(c.x, c.y, 17) * std::f32::consts::PI, pattern];
        // `drape` adds the ground height to every corner
        for t in &tris {
            conformed(mb, *t, &|_| y, col, mat, uv);
        }
    }
    out.ground.extend(tris.into_iter().map(|t| (y, t, col)));
    if spacing <= 0.0 {
        return;
    }
    // trees on a jittered grid (palms in parks)
    let parkish = matches!(a.tags.get("leisure").map(|s| s.as_str()), Some("park" | "garden"));
    let (lo, hi) = geom::bounds(&outer);
    let mut y0 = lo.y;
    while y0 < hi.y {
        let mut x0 = lo.x;
        while x0 < hi.x {
            let j1 = geom::hash01(x0, y0, 7);
            let j2 = geom::hash01(x0, y0, 8);
            let p = Vec2::new(x0 + (j1 - 0.5) * spacing * 0.8, y0 + (j2 - 0.5) * spacing * 0.8);
            x0 += spacing;
            if !geom::point_in_polygon(p, &outer) || holes.iter().any(|h| geom::point_in_polygon(p, h)) {
                continue;
            }
            if site.near_road(p, 7.0) || site.in_building(p) || site.in_water(p) {
                continue;
            }
            let palm_share = if mielno::in_resort(p) { 0.85 } else { hints.park.palm_share(p, 0.45) };
            if parkish && geom::hash01(p.x, p.y, 9) < palm_share {
                palm(ch.at(p), p, geom::hash01(p.x, p.y, 3), geom::hash01(p.x, p.y, 4));
            } else {
                tree(ch.at(p), p, geom::hash01(p.x, p.y, 3), geom::hash01(p.x, p.y, 4));
            }
            out.trees += 1;
        }
        y0 += spacing;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn area(tag: (&str, &str), x0: f32, y0: f32, size: f32) -> Area {
        let outer = vec![Vec2::new(x0, y0), Vec2::new(x0 + size, y0), Vec2::new(x0 + size, y0 + size), Vec2::new(x0, y0 + size), Vec2::new(x0, y0)];
        Area { outer, holes: Vec::new(), tags: [(tag.0.to_string(), tag.1.to_string())].into() }
    }

    /// Overlapping layers of one height are stacked smallest on top, under the next class.
    #[test]
    fn same_height_layers_are_stacked() {
        let data = MapData {
            ways: Vec::new(),
            points: Vec::new(),
            areas: vec![
                area(("landuse", "religious"), 1400.0, -13200.0, 40.0),   // church plot in the estate
                area(("landuse", "residential"), 1300.0, -13300.0, 500.0), // the estate
                area(("landuse", "farmland"), 1700.0, -13000.0, 300.0),    // overlaps the estate's corner
                area(("landuse", "residential"), 3000.0, -13300.0, 100.0), // elsewhere
                area(("landuse", "commercial"), 1450.0, -13250.0, 50.0),   // a class of its own
                area(("building", "yes"), 1410.0, -13190.0, 10.0),
            ],
        };
        let l = layer_lifts(&data);
        assert_eq!(l[1], 0.0, "the largest stays at its class's height");
        assert_eq!((l[0], l[2]), (0.002, 0.002), "one sub-layer up, 2 mm: {l:?}");
        assert_eq!((l[3], l[4], l[5]), (0.0, 0.0, 0.0), "no overlap at the same height: {l:?}");
    }

    /// A residential street meeting a primary road at a T: the street's centre line stops short
    /// of the primary's asphalt, the primary's near edge line is cut at the street's mouth and
    /// its centre and far edge lines run on.
    #[test]
    fn markings_stop_at_junctions() {
        let way = |nodes: &[u64], pts: &[(f32, f32)], highway: &str| crate::osm::Way {
            nodes: nodes.to_vec(),
            pts: pts.iter().map(|&p| Vec2::from(p)).collect(),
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
        };
        let junctions = road_junctions(&data);
        assert_eq!(junctions.len(), 1, "footways are no junctions: {junctions:?}");
        assert_eq!(junctions[&2], vec![0, 1]);

        // the street's centre line, from the junction
        let street = junction_cuts(&data, &junctions, 1, class(RoadKind::Minor));
        let mut runs = Vec::new();
        street.free(0.0, 20.0, |s| Vec2::new(100.0, s), &mut runs);
        assert_eq!(runs.len(), 1, "{runs:?}");
        assert!((runs[0].0 - 5.8).abs() < 0.01 && runs[0].1 == 20.0, "{runs:?}");

        // the primary's centre line runs past a street of a lower class
        assert!(junction_cuts(&data, &junctions, 0, class(RoadKind::Major)).is_empty());

        // its edge lines (4.6 m to the sides)
        let edges = junction_cuts(&data, &junctions, 0, 0);
        edges.free(80.0, 120.0, |s| Vec2::new(s, 4.6), &mut runs);
        assert_eq!(runs.len(), 2, "{runs:?}");
        assert!((runs[0].1 - 96.45).abs() < 0.01 && (runs[1].0 - 103.55).abs() < 0.01, "{runs:?}");
        edges.free(80.0, 120.0, |s| Vec2::new(s, -4.6), &mut runs);
        assert_eq!(runs, vec![(80.0, 120.0)], "far edge line");
    }
}
