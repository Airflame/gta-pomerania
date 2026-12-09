//! Converts OpenStreetMap data into renderable chunks, collision data,
//! a drivable road graph and lookup structures (street names, districts).

use crate::elevation::{self, Barrier, Profile};
use crate::geom::{self, Grid};
use crate::osm::{MapData, Tags};
use crate::render::{shade, v3, GpuMesh, MeshBuilder, Place as MeshPlace, Renderer, MAT_ADD, MAT_GLOW, MAT_TINT, MAT_WATER, MAT_WET};
use crate::terrain::{self, height, GROUND_UV};
use crate::{buildings, campus, landmarks, mielno, props};
use macroquad::math::{Vec2, Vec3};
use std::collections::HashMap;

const CHUNK: f32 = 256.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum RoadKind {
    Major,
    Minor,
    Living,
    Service,
    Track,
    Pedestrian,
    Foot,
    Cycle,
}

impl RoadKind {
    pub fn drivable_ai(self) -> bool {
        matches!(self, RoadKind::Major | RoadKind::Minor | RoadKind::Living)
    }
}

pub struct RoadSeg {
    pub a: Vec2,
    pub b: Vec2,
    pub kind: RoadKind,
    pub name: Option<u32>,
}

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

/// A candidate street-name label for the 2D map.
pub struct StreetLabel {
    pub name: u32,
    pub pos: Vec2,
    /// direction of the street at the label (radians, world x/z)
    pub angle: f32,
    /// length (m) of the roughly straight stretch the label sits on
    pub run: f32,
    pub kind: RoadKind,
}

/// Primitives for the 2D map texture.
pub struct Map2D {
    pub tris: Vec<([Vec2; 3], [u8; 3])>,
    pub lines: Vec<(Vec2, Vec2, f32, [u8; 3])>,
    /// building footprint edges (drawn on the detailed vector map)
    pub outlines: Vec<(Vec2, Vec2)>,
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
    surfaces: Vec<(Vec<Vec2>, Profile)>,
    /// (surface, segment, half width)
    surf_segs: Vec<(u32, u32, f32)>,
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

// ---------------------------------------------------------------- styling

pub fn parse_num(s: &str) -> Option<f32> {
    let t: String = s.trim().chars().take_while(|c| c.is_ascii_digit() || *c == '.' || *c == ',').collect();
    t.replace(',', ".").parse::<f32>().ok()
}

pub fn parse_colour(s: &str) -> Option<[u8; 3]> {
    let s = s.trim().to_lowercase();
    if let Some(hex) = s.strip_prefix('#') {
        if hex.len() == 6 {
            let v = u32::from_str_radix(hex, 16).ok()?;
            return Some([(v >> 16) as u8, (v >> 8) as u8, v as u8]);
        }
        if hex.len() == 3 {
            let v = u32::from_str_radix(hex, 16).ok()?;
            let (r, g, b) = ((v >> 8) & 15, (v >> 4) & 15, v & 15);
            return Some([(r * 17) as u8, (g * 17) as u8, (b * 17) as u8]);
        }
        return None;
    }
    Some(match s.as_str() {
        "white" => [238, 236, 230],
        "black" => [50, 50, 52],
        "grey" | "gray" => [150, 150, 152],
        "darkgray" | "darkgrey" | "dark_grey" => [95, 95, 98],
        "lightgrey" | "lightgray" | "silver" => [200, 200, 202],
        "red" => [170, 70, 55],
        "darkred" | "maroon" => [120, 45, 40],
        "brown" => [125, 80, 55],
        "beige" | "tan" | "cream" => [225, 210, 175],
        "yellow" => [228, 205, 120],
        "orange" => [215, 140, 70],
        "pink" => [225, 170, 165],
        "blue" => [95, 125, 170],
        "lightblue" => [170, 195, 215],
        "green" => [110, 145, 95],
        _ => return None,
    })
}

pub fn pick<T: Copy>(list: &[T], h: f32) -> T {
    list[((h * list.len() as f32) as usize).min(list.len() - 1)]
}

/// (half width, colour, y, kind)
pub fn road_style(tags: &Tags) -> Option<(f32, [u8; 3], f32, RoadKind)> {
    let hw = tags.get("highway")?.as_str();
    if matches!(tags.get("area").map(|s| s.as_str()), Some("yes")) {
        return None;
    }
    let lanes = tags.get("lanes").and_then(|l| parse_num(l));
    let asphalt = [50, 48, 60];
    let (w, col, y, kind) = match hw {
        "motorway" | "trunk" => (14.0, asphalt, 0.40, RoadKind::Major),
        "primary" => (11.0, asphalt, 0.40, RoadKind::Major),
        "secondary" => (9.5, asphalt, 0.40, RoadKind::Major),
        "tertiary" => (8.0, asphalt, 0.40, RoadKind::Major),
        "motorway_link" | "trunk_link" | "primary_link" | "secondary_link" | "tertiary_link" => (6.0, asphalt, 0.40, RoadKind::Major),
        "residential" | "unclassified" | "road" => (6.5, [58, 56, 68], 0.36, RoadKind::Minor),
        "living_street" => (5.0, [96, 84, 102], 0.36, RoadKind::Living),
        "service" => (4.2, [70, 66, 80], 0.32, RoadKind::Service),
        "track" => (3.2, [138, 112, 96], 0.28, RoadKind::Track),
        "pedestrian" => (6.0, [178, 150, 170], 0.30, RoadKind::Pedestrian),
        "footway" | "path" | "steps" | "bridleway" | "corridor" => (2.2, [184, 160, 168], 0.24, RoadKind::Foot),
        "cycleway" => (2.4, [176, 70, 126], 0.26, RoadKind::Cycle),
        _ => return None,
    };
    let w = match (kind, lanes) {
        (RoadKind::Major, Some(l)) => (l * 3.3 + 1.0).max(w * 0.7),
        _ => w,
    };
    Some((w * 0.5, col, y, kind))
}

const WATER: [u8; 3] = [72, 112, 150];
const PARKING: [u8; 3] = [64, 60, 76];

/// Neon palette for signs, trims and lamps.
pub const NEON: [[u8; 3]; 6] = [[255, 40, 160], [40, 230, 255], [170, 70, 255], [255, 130, 40], [80, 255, 150], [255, 60, 110]];

/// Night-time colour of an area on the 2D map.
fn map_area_col(c: [u8; 3]) -> [u8; 3] {
    if c == WATER {
        return [18, 70, 120];
    }
    [(c[0] as f32 * 0.30 + 16.0) as u8, (c[1] as f32 * 0.30 + 10.0) as u8, (c[2] as f32 * 0.30 + 36.0) as u8]
}

fn area_style(tags: &Tags) -> Option<([u8; 3], f32, f32)> {
    // (colour, y, tree spacing (0 = none))
    let g = |k: &str| tags.get(k).map(|s| s.as_str());
    if g("natural") == Some("water") || matches!(g("landuse"), Some("reservoir" | "basin")) || g("waterway") == Some("riverbank") {
        return Some((WATER, 0.20, 0.0));
    }
    if let Some(h) = g("highway") {
        let _ = h;
        return Some(([172, 164, 152], 0.30, 0.0));
    }
    if g("amenity") == Some("parking") {
        return Some((PARKING, 0.18, 0.0));
    }
    if let Some(l) = g("leisure") {
        return Some(match l {
            "park" | "garden" => ([96, 146, 74], 0.12, 22.0),
            "pitch" => ([88, 150, 78], 0.14, 0.0),
            "track" => ([168, 92, 72], 0.15, 0.0),
            "stadium" | "sports_centre" => ([130, 145, 112], 0.11, 0.0),
            "playground" => ([196, 176, 136], 0.14, 0.0),
            "nature_reserve" => return None,
            _ => ([110, 148, 86], 0.11, 0.0),
        });
    }
    if let Some(n) = g("natural") {
        return Some(match n {
            "wood" => ([60, 98, 52], 0.08, 15.0),
            "scrub" => ([96, 122, 72], 0.08, 25.0),
            "grassland" | "heath" | "fell" => ([128, 152, 88], 0.07, 0.0),
            "wetland" => ([96, 128, 104], 0.07, 0.0),
            "sand" | "beach" => ([212, 200, 160], 0.07, 0.0),
            "bare_rock" | "scree" => ([150, 145, 140], 0.07, 0.0),
            _ => return None,
        });
    }
    if let Some(l) = g("landuse") {
        return Some(match l {
            "forest" => ([60, 98, 52], 0.08, 15.0),
            "residential" => ([150, 158, 128], 0.04, 0.0),
            "commercial" | "retail" => ([168, 164, 156], 0.05, 0.0),
            "industrial" | "garages" | "railway" | "depot" => ([152, 148, 142], 0.05, 0.0),
            "farmland" => ([176, 170, 106], 0.04, 0.0),
            "farmyard" => ([158, 146, 108], 0.05, 0.0),
            "meadow" | "grass" | "village_green" | "recreation_ground" | "greenfield" => ([116, 152, 82], 0.06, 0.0),
            "orchard" | "vineyard" | "plant_nursery" => ([104, 142, 70], 0.06, 14.0),
            "allotments" => ([122, 146, 84], 0.06, 0.0),
            "cemetery" => ([102, 128, 88], 0.06, 16.0),
            "construction" | "brownfield" | "landfill" => ([168, 152, 122], 0.05, 0.0),
            "military" => ([132, 136, 112], 0.05, 0.0),
            _ => ([138, 150, 112], 0.04, 0.0),
        });
    }
    None
}

// ---------------------------------------------------------------- builder

/// Mesh builders per world chunk, for opaque geometry and for the additive glow pass.
pub struct Chunks {
    map: HashMap<(i32, i32), MeshBuilder>,
    glow: HashMap<(i32, i32), MeshBuilder>,
}

impl Chunks {
    fn key(p: Vec2) -> (i32, i32) {
        ((p.x / CHUNK).floor() as i32, (p.y / CHUNK).floor() as i32)
    }
    fn get(&mut self, p: Vec2, place: MeshPlace) -> &mut MeshBuilder {
        let mb = self.map.entry(Self::key(p)).or_insert_with(MeshBuilder::new);
        mb.place = place;
        mb
    }
    /// Mesh for an object standing on the ground at `p` (heights relative to the ground).
    pub fn at(&mut self, p: Vec2) -> &mut MeshBuilder {
        self.get(p, MeshPlace::Stand(height(p)))
    }
    /// Mesh for an object lifted to height `y` (on a bridge or a ramp).
    pub fn at_y(&mut self, p: Vec2, y: f32) -> &mut MeshBuilder {
        self.get(p, MeshPlace::Lift(y))
    }
    /// Mesh for geometry with absolute heights.
    pub fn raw(&mut self, p: Vec2) -> &mut MeshBuilder {
        self.get(p, MeshPlace::Local)
    }
    /// Mesh for ground layers draped over the terrain.
    pub fn drape(&mut self, p: Vec2) -> &mut MeshBuilder {
        self.get(p, MeshPlace::Drape)
    }
    pub fn glow_at(&mut self, p: Vec2) -> &mut MeshBuilder {
        let mb = self.glow.entry(Self::key(p)).or_insert_with(MeshBuilder::new);
        mb.place = MeshPlace::Stand(height(p));
        mb
    }
    pub fn glow_at_y(&mut self, p: Vec2, y: f32) -> &mut MeshBuilder {
        let mb = self.glow.entry(Self::key(p)).or_insert_with(MeshBuilder::new);
        mb.place = MeshPlace::Lift(y);
        mb
    }
}

pub fn scale(c: [u8; 3], k: f32) -> [u8; 3] {
    [(c[0] as f32 * k).min(255.0) as u8, (c[1] as f32 * k).min(255.0) as u8, (c[2] as f32 * k).min(255.0) as u8]
}

/// Street lamps along a road: pole, arm, neon head, a halo and a pool of light on the asphalt.
fn street_lamps(ch: &mut Chunks, pts: &[Vec2], prof: &Profile, hw: f32, y: f32, spacing: f32, both_sides: bool) {
    let total: f32 = pts.windows(2).map(|w| w[0].distance(w[1])).sum();
    if total < spacing * 0.6 {
        return;
    }
    // Mielno: gold double-globe lamps, closer together
    let lux = mielno::in_resort(pts[pts.len() / 2]);
    let spacing = if lux { spacing * 0.7 } else { spacing };
    let h = geom::hash01(pts[0].x, pts[0].y, 21);
    let col = if h < 0.42 { [255, 168, 80] } else if h < 0.66 { [255, 60, 170] } else if h < 0.86 { [60, 215, 255] } else { [180, 90, 255] };
    let pole_col = [44, 38, 58];
    let mut s = spacing * 0.5;
    let mut k = 0;
    while s < total - 3.0 {
        let (p, d, i, t) = point_at_i(pts, s);
        let side = if both_sides && k % 2 == 1 { -1.0 } else { 1.0 };
        let n = perp(d) * side;
        let base = p + n * (hw + 0.7);
        let head = p + n * (hw - 1.1);
        let ph = 7.2;
        if lux {
            mielno::lamp(ch, base, head, p, d, n, hw, y);
            s += spacing;
            k += 1;
            continue;
        }
        let yb = prof.at(pts, i, t, base) + y - 0.1;
        {
            let mb = ch.at_y(base, yb);
            mb.cuboid(v3(base, 0.0) - Vec3::new(0.11, 0.0, 0.11), v3(base, ph) + Vec3::new(0.11, 0.0, 0.11), pole_col, true);
            let (lo, hi) = (base.min(head), base.max(head));
            mb.cuboid(Vec3::new(lo.x - 0.07, ph - 0.12, lo.y - 0.07), Vec3::new(hi.x + 0.07, ph, hi.y + 0.07), pole_col, true);
            mb.glow_box(v3(head, ph - 0.28) - Vec3::new(0.35, 0.0, 0.35), v3(head, ph - 0.08) + Vec3::new(0.35, 0.0, 0.35), col);
        }
        let g = ch.glow_at_y(head, yb);
        let hp = v3(head, ph - 0.25);
        let hc = scale(col, 0.55);
        g.glow_fan(hp, Vec3::X * 1.5, Vec3::Y * 1.5, hc, MAT_ADD);
        g.glow_fan(hp, Vec3::Z * 1.5, Vec3::Y * 1.5, hc, MAT_ADD);
        // the pool of light, tilted with the road
        let pool = p + n * (hw * 0.35);
        let yp = prof.at(pts, i, t, pool);
        let (wa, wc) = (9.0, (hw * 0.95 + 0.8).min(7.0));
        let rise = |q: Vec2, s2: f32| {
            let (_, _, i2, t2) = point_at_i(pts, s2.clamp(0.0, total));
            prof.at(pts, i2, t2, q) - yp
        };
        let along = Vec3::new(d.x * wa, (rise(pool + d * wa, s + wa) - rise(pool - d * wa, s - wa)) * 0.5, d.y * wa);
        let across = Vec3::new(n.x * wc, (prof.at(pts, i, t, pool + n * wc) - prof.at(pts, i, t, pool - n * wc)) * 0.5, n.y * wc);
        let g = ch.glow_at_y(pool, yp);
        g.glow_fan(v3(pool, y + 0.07), along, across, scale(col, 0.42), MAT_ADD);
        s += spacing;
        k += 1;
    }
}

/// A palm tree with a leaning, slightly curved trunk and drooping fronds.
pub(crate) fn palm(mb: &mut MeshBuilder, p: Vec2, h01: f32, h02: f32) {
    let height = 7.5 + h02 * 6.0;
    let la = h01 * std::f32::consts::TAU;
    let lean = Vec2::new(la.cos(), la.sin()) * (0.6 + h02 * 1.6);
    let trunk_col = [150, 116, 86];
    let segs = 6;
    let pt = |t: f32| v3(p + lean * (t * t), height * t);
    for i in 0..segs {
        let (t0, t1) = (i as f32 / segs as f32, (i + 1) as f32 / segs as f32);
        let (c0, c1) = (pt(t0), pt(t1));
        let (r0, r1) = (0.26 - 0.1 * t0, 0.26 - 0.1 * t1);
        let base = mb.v.len() as u32;
        for k in 0..3 {
            let a = k as f32 / 3.0 * std::f32::consts::TAU + h01;
            let o = Vec3::new(a.cos(), 0.0, a.sin());
            let col = shade(if i % 2 == 0 { trunk_col } else { [128, 98, 74] }, o);
            mb.vert(c0 + o * r0, col, true, [0.0, -1.0]);
            mb.vert(c1 + o * r1, col, true, [0.0, -1.0]);
        }
        for k in 0..3u32 {
            let (a0, a1, b0, b1) = (base + k * 2, base + k * 2 + 1, base + ((k + 1) % 3) * 2, base + ((k + 1) % 3) * 2 + 1);
            mb.i.extend_from_slice(&[a0, b0, b1, a0, b1, a1]);
        }
    }
    let top = pt(1.0);
    let greens: [[u8; 3]; 3] = [[64, 150, 82], [50, 132, 90], [82, 160, 74]];
    let fronds = 8;
    for f in 0..fronds {
        let a = f as f32 / fronds as f32 * std::f32::consts::TAU + h02 * 5.0;
        let dir = Vec3::new(a.cos(), 0.0, a.sin());
        let side = Vec3::new(-a.sin(), 0.0, a.cos());
        let len = 3.4 + geom::hash01(p.x + f as f32, p.y, 9) * 1.4;
        let mid = top + dir * (len * 0.5) + Vec3::Y * 0.55;
        let tip = top + dir * len - Vec3::Y * (1.3 + h01);
        let w = 0.75;
        let col = greens[f % 3];
        let up = shade(col, Vec3::Y + dir * 0.3);
        let i0 = mb.vert(top, up, true, [0.0, -1.0]);
        let i1 = mb.vert(mid + side * w, up, true, [0.0, -1.0]);
        let i2 = mb.vert(mid - side * w, shade(col, Vec3::Y * 0.4 + side), true, [0.0, -1.0]);
        let i3 = mb.vert(tip, shade(col, dir), true, [0.0, -1.0]);
        mb.i.extend_from_slice(&[i0, i1, i2, i1, i3, i2]);
    }
    // coconuts
    let nut = [96, 70, 48];
    mb.cuboid(top - Vec3::new(0.32, 0.55, 0.32), top + Vec3::new(0.32, -0.05, 0.32), nut, true);
}

pub fn perp(d: Vec2) -> Vec2 {
    Vec2::new(-d.y, d.x)
}

/// Round cap at `c`; `y` gives the height at a point.
fn disc(mb: &mut MeshBuilder, c: Vec2, r: f32, y: impl Fn(Vec2) -> f32, col: [u8; 3], mat: u8) {
    let n = 10;
    let base = mb.vert_m(v3(c, y(c)), col, mat, GROUND_UV);
    for k in 0..n {
        let a = k as f32 / n as f32 * std::f32::consts::TAU;
        let p = c + Vec2::new(a.cos(), a.sin()) * r;
        mb.vert_m(v3(p, y(p)), col, mat, GROUND_UV);
    }
    for k in 0..n as u32 {
        mb.i.extend_from_slice(&[base, base + 1 + k, base + 1 + (k + 1) % n as u32]);
    }
}

/// A triangle of a ground layer cut along the terrain's triangles (see `terrain::conform`), each
/// corner at `yf`, so that it lies exactly on the ground.
fn conformed(mb: &mut MeshBuilder, tri: [Vec2; 3], yf: &dyn Fn(Vec2) -> f32, col: [u8; 3], mat: u8, uv: [f32; 2]) {
    // the pieces share their corners (keyed to the millimetre)
    thread_local! {
        static SEEN: std::cell::RefCell<HashMap<(i32, i32), u32>> = std::cell::RefCell::new(HashMap::new());
    }
    SEEN.with_borrow_mut(|seen| {
        seen.clear();
        let mut idx = Vec::with_capacity(8);
        terrain::conform(tri, &mut |poly: &[Vec2]| {
            idx.clear();
            for p in poly {
                let key = ((p.x * 1000.0).round() as i32, (p.y * 1000.0).round() as i32);
                let i = *seen.entry(key).or_insert_with(|| mb.vert_m(v3(*p, yf(*p)), col, mat, uv));
                if idx.last() != Some(&i) && idx.first() != Some(&i) {
                    idx.push(i);
                }
            }
            for k in 1..idx.len().saturating_sub(1) {
                mb.i.extend_from_slice(&[idx[0], idx[k], idx[k + 1]]);
            }
        });
    });
}

/// Height `y` above the ground beside segment `a`-`b` whose offsets are `off`, lerped along it.
fn on_ground(a: Vec2, b: Vec2, off: (f32, f32), y: f32) -> impl Fn(Vec2) -> f32 {
    let d = b - a;
    let l2 = d.length_squared().max(1e-6);
    move |p: Vec2| {
        let t = ((p - a).dot(d) / l2).clamp(0.0, 1.0);
        height(p) + off.0 + (off.1 - off.0) * t + y
    }
}

/// Quad of a ground layer, heights absolute.
fn ground_quad(mb: &mut MeshBuilder, p: [Vec3; 4], col: [u8; 3], mat: u8) {
    let base = mb.v.len() as u32;
    for q in p {
        mb.vert_m(q, col, mat, GROUND_UV);
    }
    mb.i.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
}

/// Builds a ribbon along a polyline `y` above its elevation profile, distributing segments into
/// chunks. Long segments are cut into short pieces so the ribbon follows the ground.
fn ribbon(ch: &mut Chunks, pts: &[Vec2], prof: &Profile, hw: f32, y: f32, col: [u8; 3], caps: bool, mat: u8) {
    let n = pts.len();
    if n < 2 {
        return;
    }
    let dirs: Vec<Vec2> = (0..n - 1).map(|i| (pts[i + 1] - pts[i]).normalize_or_zero()).collect();
    let mut offs = Vec::with_capacity(n);
    let mut sharp = vec![false; n];
    for i in 0..n {
        let o = if i == 0 {
            perp(dirs[0]) * hw
        } else if i == n - 1 {
            perp(dirs[n - 2]) * hw
        } else {
            let na = perp(dirs[i - 1]);
            let nb = perp(dirs[i]);
            let m = (na + nb).normalize_or_zero();
            let c = m.dot(na);
            if c < 0.7 {
                sharp[i] = true;
            }
            if m == Vec2::ZERO { na * hw } else { m * (hw / c.max(0.5)) }
        };
        offs.push(o);
    }
    for i in 0..n - 1 {
        let (a, b) = (pts[i], pts[i + 1]);
        if a.distance_squared(b) < 1e-6 {
            continue;
        }
        let mb = ch.raw((a + b) * 0.5);
        let (la, lb, ra, rb) = (a - offs[i], b - offs[i + 1], a + offs[i], b + offs[i + 1]);
        if let Some(off) = prof.ground_off(i) {
            let yf = on_ground(a, b, off, y);
            conformed(mb, [la, lb, rb], &yf, col, mat, GROUND_UV);
            conformed(mb, [la, rb, ra], &yf, col, mat, GROUND_UV);
            continue;
        }
        let m = (a.distance(b) / 6.0).ceil().max(1.0) as usize;
        let edge = |t: f32| {
            let (l, r) = (la.lerp(lb, t), ra.lerp(rb, t));
            (v3(l, prof.at(pts, i, t, l) + y), v3(r, prof.at(pts, i, t, r) + y))
        };
        let mut prev = edge(0.0);
        for k in 1..=m {
            let next = edge(k as f32 / m as f32);
            ground_quad(mb, [prev.0, next.0, next.1, prev.1], col, mat);
            prev = next;
        }
    }
    if caps {
        for i in 0..n {
            if i == 0 || i == n - 1 || sharp[i] {
                let (s, t) = if i + 1 < n { (i, 0.0) } else { (i - 1, 1.0) };
                if pts[s].distance_squared(pts[s + 1]) < 1e-6 {
                    continue;
                }
                let mb = ch.raw(pts[i]);
                match prof.ground_off(s) {
                    Some(off) => {
                        let yf = on_ground(pts[s], pts[s + 1], off, y);
                        let ring: Vec<Vec2> = (0..10).map(|k| pts[i] + Vec2::from_angle(k as f32 / 10.0 * std::f32::consts::TAU) * hw).collect();
                        for k in 0..10 {
                            conformed(mb, [pts[i], ring[k], ring[(k + 1) % 10]], &yf, col, mat, GROUND_UV);
                        }
                    }
                    None => disc(mb, pts[i], hw, |p| prof.at(pts, s, t, p) + y, col, mat),
                }
            }
        }
    }
}

fn dashed(ch: &mut Chunks, pts: &[Vec2], prof: &Profile, offset: f32, y: f32, dash: f32, gap: f32, col: [u8; 3], mat: u8) {
    let total: f32 = pts.windows(2).map(|w| w[0].distance(w[1])).sum();
    if total < 14.0 {
        return;
    }
    // a point of the line, `offset` to the side, at arc length s
    let at = |s: f32, side: f32| {
        let (p, d, i, t) = point_at_i(pts, s);
        let q = p + perp(d) * (offset + side);
        v3(q, prof.at(pts, i, t, q) + y)
    };
    let mut s = 4.0;
    while s + dash < total - 4.0 {
        // long dashes in pieces, so they follow the road
        let m = (dash / 5.0).ceil().max(1.0) as usize;
        let mb = ch.raw(point_at(pts, s).0);
        for k in 0..m {
            let (s0, s1) = (s + dash * k as f32 / m as f32, s + dash * (k + 1) as f32 / m as f32);
            let (q0, q1) = (at(s0, -0.08), at(s1, -0.08));
            let (i0, i1) = (point_at_i(pts, s0).2, point_at_i(pts, s1).2);
            match (prof.ground_off(i0), prof.ground_off(i1)) {
                (Some(_), Some(_)) => {
                    // offsets of a ground-following stretch are all but zero: take the dash's own
                    let o = (q0.y - height(Vec2::new(q0.x, q0.z)) + q1.y - height(Vec2::new(q1.x, q1.z))) * 0.5;
                    let yf = |p: Vec2| height(p) + o;
                    let (r0, r1) = (at(s0, 0.08), at(s1, 0.08));
                    let f = |q: Vec3| Vec2::new(q.x, q.z);
                    conformed(mb, [f(q0), f(q1), f(r1)], &yf, col, mat, GROUND_UV);
                    conformed(mb, [f(q0), f(r1), f(r0)], &yf, col, mat, GROUND_UV);
                }
                _ => ground_quad(mb, [q0, q1, at(s1, 0.08), at(s0, 0.08)], col, mat),
            }
        }
        s += dash + gap;
    }
}

pub(crate) fn point_at(pts: &[Vec2], s: f32) -> (Vec2, Vec2) {
    let (p, d, _, _) = point_at_i(pts, s);
    (p, d)
}

/// Point and direction at arc length `s`, with the segment index and the fraction along it.
pub(crate) fn point_at_i(pts: &[Vec2], s: f32) -> (Vec2, Vec2, usize, f32) {
    let mut acc = 0.0;
    for (i, w) in pts.windows(2).enumerate() {
        let l = w[0].distance(w[1]);
        if acc + l >= s && l > 0.0 {
            let d = (w[1] - w[0]) / l;
            let f = ((s - acc) / l).clamp(0.0, 1.0);
            return (w[0] + d * (s - acc).max(0.0), d, i, f);
        }
        acc += l;
    }
    let n = pts.len();
    (pts[n - 1], (pts[n - 1] - pts[n - 2]).normalize_or_zero(), n - 2, 1.0)
}

fn tree(mb: &mut MeshBuilder, p: Vec2, h01: f32, h02: f32) {
    // species: conifer, birch (white trunk), poplar (tall and narrow), broadleaf
    let conifer = h01 < 0.4;
    let birch = !conifer && h01 < 0.52;
    let poplar = !conifer && !birch && h01 < 0.6;
    let height = if poplar { 14.0 + h02 * 8.0 } else if birch { 8.0 + h02 * 6.0 } else { 7.0 + h02 * 9.0 };
    let trunk_col = if birch { [226, 222, 216] } else { [96, 74, 56] };
    let tr = if birch { 0.16 + h02 * 0.06 } else { 0.22 + h02 * 0.12 };
    // trunk: triangular prism
    let tb = mb.v.len() as u32;
    for k in 0..3 {
        let a = k as f32 / 3.0 * std::f32::consts::TAU + h01 * 3.0;
        let o = Vec2::new(a.cos(), a.sin()) * tr;
        let c = shade(trunk_col, Vec3::new(o.x, 0.0, o.y));
        mb.vert(v3(p + o, 0.0), c, true, [0.0, -1.0]);
        mb.vert(v3(p + o, height * 0.45), c, true, [0.0, -1.0]);
    }
    for k in 0..3u32 {
        let (a0, a1, b0, b1) = (tb + k * 2, tb + k * 2 + 1, tb + ((k + 1) % 3) * 2, tb + ((k + 1) % 3) * 2 + 1);
        mb.i.extend_from_slice(&[a0, b0, b1, a0, b1, a1]);
    }
    let greens: [[u8; 3]; 5] = [[58, 100, 48], [72, 112, 52], [50, 88, 46], [84, 120, 58], [64, 104, 60]];
    let mut g = pick(&greens, h02 * 0.7 + h01 * 0.3);
    if conifer {
        g = [g[0] / 2 + 15, g[1] - 10, g[2] / 2 + 20];
    } else if birch {
        g = [g[0] + 30, g[1] + 34, g[2] + 6];
    } else if h02 > 0.94 {
        g = [150, 92, 60]; // a copper beech here and there
    }
    let n = 6;
    let r = if conifer { 2.0 + h02 * 1.4 } else if poplar { 1.6 + h02 * 0.6 } else if birch { 1.8 + h02 * 1.2 } else { 2.6 + h02 * 2.4 };
    let ring_y = if conifer { height * 0.25 } else if poplar { height * 0.45 } else { height * 0.55 };
    let base = mb.v.len() as u32;
    for k in 0..n {
        let a = k as f32 / n as f32 * std::f32::consts::TAU + h02 * 2.0;
        let o = Vec2::new(a.cos(), a.sin());
        mb.vert(v3(p + o * r, ring_y), shade(g, Vec3::new(o.x, 0.3, o.y)), true, [0.0, -1.0]);
    }
    let top = mb.vert(v3(p, height), shade(g, Vec3::Y), true, [0.0, -1.0]);
    let bot_y = if conifer { height * 0.22 } else if poplar { height * 0.18 } else { height * 0.35 };
    let bot = mb.vert(v3(p, bot_y), shade(g, -Vec3::Y * 0.3 + Vec3::Y * 0.2), true, [0.0, -1.0]);
    for k in 0..n as u32 {
        let (a, b) = (base + k, base + (k + 1) % n as u32);
        mb.i.extend_from_slice(&[a, b, top, a, b, bot]);
    }
}

// ---------------------------------------------------------------- build

pub fn build(data: &MapData, renderer: &Renderer) -> World {
    let mut ch = Chunks { map: HashMap::new(), glow: HashMap::new() };
    let mut map = Map2D { tris: Vec::new(), lines: Vec::new(), outlines: Vec::new() };
    let mut walls = Vec::new();
    let mut segs: Vec<RoadSeg> = Vec::new();
    let mut names: Vec<String> = Vec::new();
    let mut name_idx: HashMap<String, u32> = HashMap::new();

    let mut min = Vec2::splat(f32::MAX);
    let mut max = Vec2::splat(f32::MIN);
    // bounds from buildings: long roads, rivers and the coastline run far outside the downloaded area
    for a in data.areas.iter().filter(|a| a.tags.contains_key("building")) {
        for p in &a.outer {
            min = min.min(*p);
            max = max.max(*p);
        }
    }

    // Building density per 80 m cell: streets in built-up areas get pavements.
    let mut density: HashMap<(i32, i32), u32> = HashMap::new();
    for a in &data.areas {
        if a.tags.contains_key("building") {
            if let Some(p) = a.outer.first() {
                *density.entry(((p.x / 80.0).floor() as i32, (p.y / 80.0).floor() as i32)).or_insert(0) += 1;
            }
        }
    }
    let urban = |p: Vec2| {
        let (cx, cy) = ((p.x / 80.0).floor() as i32, (p.y / 80.0).floor() as i32);
        let mut n = 0;
        for dx in -1..=1 {
            for dy in -1..=1 {
                n += density.get(&(cx + dx, cy + dy)).copied().unwrap_or(0);
            }
        }
        n >= 8
    };
    let hints = landmarks::Hints::find(data);

    // ---- elevations of roads, railways and waterways (bridges, ramps)
    let elev = elevation::solve(data);
    let mut barriers: Vec<Barrier> = Vec::new();
    let mut surfaces: Vec<(Vec<Vec2>, Profile)> = Vec::new();
    let mut surf_segs: Vec<(u32, u32, f32)> = Vec::new();
    let mut add_surface = |pts: &[Vec2], prof: &Profile, hw: f32| {
        if !prof.raised() {
            return;
        }
        for i in 0..pts.len() - 1 {
            if prof.straight[i] || prof.off[i] > 0.05 || prof.off[i + 1] > 0.05 {
                surf_segs.push((surfaces.len() as u32, i as u32, hw));
            }
        }
        surfaces.push((pts.to_vec(), prof.clone()));
    };

    // ---- linear features: roads, rails, waterways
    let mut road_count = 0;
    let mut named_lines: HashMap<u32, (RoadKind, Vec<Vec<Vec2>>)> = HashMap::new();
    for (wi, w) in data.ways.iter().enumerate() {
        let t = &w.tags;
        let line = elev.line_of(wi);
        let flat;
        let prof = match line {
            Some(l) => &elev.profiles[l],
            None => {
                flat = Profile::flat(&w.pts);
                &flat
            }
        };
        if let Some((hw, col, y, kind)) = road_style(t) {
            if matches!(t.get("tunnel").map(|s| s.as_str()), Some("yes" | "building_passage")) && kind != RoadKind::Major && kind != RoadKind::Minor {
                continue;
            }
            road_count += 1;
            let resort = mielno::in_resort(w.pts[w.pts.len() / 2]);
            let col = match kind {
                RoadKind::Pedestrian if resort => [232, 204, 178],
                RoadKind::Foot if resort => [222, 196, 176],
                _ => col,
            };
            let mat = if matches!(kind, RoadKind::Major | RoadKind::Minor | RoadKind::Living | RoadKind::Service) { MAT_WET } else { MAT_TINT };
            ribbon(&mut ch, &w.pts, prof, hw, y, col, true, mat);
            let pavement = matches!(kind, RoadKind::Major | RoadKind::Minor) && urban(w.pts[w.pts.len() / 2]);
            if pavement {
                // pavement on both sides, with a kerb line
                ribbon(&mut ch, &w.pts, prof, hw + 2.3, 0.31, [176, 160, 176], false, MAT_TINT);
                ribbon(&mut ch, &w.pts, prof, hw + 0.25, 0.33, [206, 198, 210], false, MAT_TINT);
            }
            if let Some(l) = line {
                // decks, ramps and tunnels
                let deck_hw = if pavement { hw + 2.3 } else { hw };
                let trim = (kind == RoadKind::Major).then(|| if resort { [255, 196, 70] } else { [255, 70, 180] });
                elevation::structures(&mut ch, &elev, l, &w.pts, deck_hw, y, trim, &mut barriers);
                if elev.lines[l].tunnel {
                    elevation::tunnel(&mut ch, &elev, l, &w.pts, deck_hw, [120, 230, 255]);
                }
                add_surface(&w.pts, prof, deck_hw);
            }
            let bridge_or_tunnel = t.get("tunnel").is_some();
            if !bridge_or_tunnel {
                match kind {
                    RoadKind::Major if hw >= 3.0 => street_lamps(&mut ch, &w.pts, prof, hw, y, 36.0, hw >= 5.0),
                    RoadKind::Minor => street_lamps(&mut ch, &w.pts, prof, hw, y, 48.0, false),
                    _ => {}
                }
            }
            let oneway = matches!(t.get("oneway").map(|s| s.as_str()), Some("yes" | "-1" | "true" | "1"))
                || t.get("junction").map(|j| j == "roundabout").unwrap_or(false);
            if matches!(kind, RoadKind::Major | RoadKind::Minor) && !oneway && hw >= 2.9 {
                dashed(&mut ch, &w.pts, prof, 0.0, y + 0.04, 3.0, 6.0, [255, 196, 110], MAT_GLOW);
            }
            if kind == RoadKind::Major && hw >= 5.0 {
                // edge lines
                let edge = if resort { [255, 196, 70] } else { [255, 70, 180] };
                dashed(&mut ch, &w.pts, prof, hw - 0.4, y + 0.04, 50.0, 0.01, edge, MAT_GLOW);
                dashed(&mut ch, &w.pts, prof, -(hw - 0.4), y + 0.04, 50.0, 0.01, edge, MAT_GLOW);
            }
            let name = t.get("name").map(|n| {
                *name_idx.entry(n.clone()).or_insert_with(|| {
                    names.push(n.clone());
                    (names.len() - 1) as u32
                })
            });
            if let Some(n) = name {
                if label_rank(kind).is_some() {
                    let e = named_lines.entry(n).or_insert((kind, Vec::new()));
                    if label_rank(kind) < label_rank(e.0) {
                        e.0 = kind;
                    }
                    e.1.push(w.pts.clone());
                }
            }
            let mcol = match kind {
                RoadKind::Major => [255, 64, 176],
                RoadKind::Minor | RoadKind::Living => [110, 214, 255],
                RoadKind::Service => [104, 112, 180],
                RoadKind::Cycle => [200, 90, 220],
                _ => [120, 96, 150],
            };
            for s in w.pts.windows(2) {
                segs.push(RoadSeg { a: s[0], b: s[1], kind, name });
                let mw = match kind {
                    RoadKind::Major => (hw * 2.0).max(9.0),
                    RoadKind::Minor | RoadKind::Living => (hw * 2.0).max(6.0),
                    RoadKind::Service => 4.0,
                    _ => 2.5,
                };
                map.lines.push((s[0], s[1], mw, mcol));
            }
        } else if let Some(r) = t.get("railway") {
            let (gauge, active) = match r.as_str() {
                "rail" | "light_rail" => (1.435, true),
                "narrow_gauge" => (1.0, true),
                "disused" | "abandoned" => (1.435, false),
                _ => continue,
            };
            if t.get("tunnel").is_some() {
                continue;
            }
            ribbon(&mut ch, &w.pts, prof, gauge * 0.5 + 1.2, 0.22, [110, 96, 100], false, MAT_TINT);
            if let Some(l) = line {
                elevation::structures(&mut ch, &elev, l, &w.pts, gauge * 0.5 + 1.2, 0.22, None, &mut barriers);
                add_surface(&w.pts, prof, gauge * 0.5 + 1.2);
            }
            if active {
                let n = w.pts.len();
                for side in [-1.0f32, 1.0] {
                    let pts: Vec<Vec2> = (0..n)
                        .map(|i| {
                            let d = if i + 1 < n { w.pts[i + 1] - w.pts[i] } else { w.pts[i] - w.pts[i - 1] };
                            w.pts[i] + perp(d.normalize_or_zero()) * side * gauge * 0.5
                        })
                        .collect();
                    ribbon(&mut ch, &pts, prof, 0.05, 0.38, [150, 140, 170], false, MAT_TINT);
                }
            }
            for s in w.pts.windows(2) {
                map.lines.push((s[0], s[1], 3.0, [150, 128, 190]));
            }
        } else if let Some(wt) = t.get("waterway") {
            let hw = match wt.as_str() {
                "river" => 6.0,
                "canal" => 3.0,
                "stream" => 1.6,
                "ditch" | "drain" => 0.8,
                _ => continue,
            };
            if t.get("tunnel").is_some() || t.get("culvert").is_some() {
                continue;
            }
            ribbon(&mut ch, &w.pts, prof, hw, 0.21, WATER, true, MAT_WATER);
            for s in w.pts.windows(2) {
                map.lines.push((s[0], s[1], (hw * 2.0).max(3.0), [40, 190, 240]));
            }
        }
    }

    let labels = build_labels(named_lines);

    let mut seg_grid = Grid::new(40.0);
    for (i, s) in segs.iter().enumerate() {
        seg_grid.insert_segment(s.a, s.b, i as u32);
    }

    // ---- areas (landuse/nature/water) and buildings
    let mut building_count = 0;
    let mut tree_count = 0;
    // building footprints, so that trees scattered over parks stay out of buildings in them
    let footprints: Vec<&[Vec2]> = data.areas.iter().filter(|a| a.tags.contains_key("building")).map(|a| a.outer.as_slice()).collect();
    let mut footprint_grid = Grid::new(40.0);
    for (i, f) in footprints.iter().enumerate() {
        let lo = f.iter().fold(Vec2::splat(f32::MAX), |m, p| m.min(*p));
        let hi = f.iter().fold(Vec2::splat(f32::MIN), |m, p| m.max(*p));
        footprint_grid.insert_aabb(lo, hi, i as u32);
    }
    let in_building = |p: Vec2| {
        let mut hit = false;
        footprint_grid.query(p, p, |i| hit = hit || geom::point_in_polygon(p, footprints[i as usize]));
        hit
    };
    let mut map_area_tris = Vec::new();
    for a in &data.areas {
        if a.tags.contains_key("building") {
            building_count += 1;
            if !campus::try_build(&mut ch, a, &mut walls, &mut map) && !landmarks::try_build(&mut ch, a, &mut walls, &mut map, &hints) {
                let ctx = buildings::Ctx { segs: &segs, seg_grid: &seg_grid };
                buildings::add_building(&mut ch, &ctx, &a.outer, &a.holes, &a.tags, &mut walls, &mut map);
            }
            continue;
        }
        let Some((col, y, spacing)) = area_style(&a.tags) else { continue };
        let outer = geom::open_ring(&a.outer);
        if outer.len() < 3 {
            continue;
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
        let lighten = |c: [u8; 3]| [(c[0] as u16 + 255) as u8 / 2 + 20, (c[1] as u16 + 255) as u8 / 2 + 20, (c[2] as u16 + 255) as u8 / 2 + 20];
        let _ = lighten;
        for t in tris {
            map_area_tris.push((y, t, col));
        }
        // trees
        let parkish = matches!(a.tags.get("leisure").map(|s| s.as_str()), Some("park" | "garden"));
        if spacing > 0.0 {
            let (mut lo, mut hi) = (Vec2::splat(f32::MAX), Vec2::splat(f32::MIN));
            for p in &outer {
                lo = lo.min(*p);
                hi = hi.max(*p);
            }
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
                    if near_road(&segs, &seg_grid, p, 7.0) || in_building(p) {
                        continue;
                    }
                    let palm_share = if mielno::in_resort(p) { 0.85 } else { 0.45 };
                    if parkish && geom::hash01(p.x, p.y, 9) < palm_share {
                        palm(ch.at(p), p, geom::hash01(p.x, p.y, 3), geom::hash01(p.x, p.y, 4));
                    } else {
                        tree(ch.at(p), p, geom::hash01(p.x, p.y, 3), geom::hash01(p.x, p.y, 4));
                    }
                    tree_count += 1;
                }
                y0 += spacing;
            }
        }
    }
    // Map: areas sorted by layer then buildings on top
    map_area_tris.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap());
    let building_tris = std::mem::take(&mut map.tris);
    map.tris = map_area_tris
        .into_iter()
        .map(|(_, t, c)| (t, map_area_col(c)))
        .collect();
    map.tris.extend(building_tris);

    // single trees
    for p in &data.points {
        if p.tags.get("natural").map(|s| s == "tree").unwrap_or(false) && !near_road(&segs, &seg_grid, p.pos, 3.5) {
            let (h1, h2) = (geom::hash01(p.pos.x, p.pos.y, 3), geom::hash01(p.pos.x, p.pos.y, 4));
            if geom::hash01(p.pos.x, p.pos.y, 9) < 0.7 || mielno::in_resort(p.pos) {
                palm(ch.at(p.pos), p.pos, h1, h2);
            } else {
                tree(ch.at(p.pos), p.pos, h1, h2);
            }
            tree_count += 1;
        }
    }

    // street furniture, walls, piers, masts, boats, beach umbrellas
    let mut prop_count = props::build(&mut ch, data, &segs, &seg_grid, &mut walls);

    // Mielno: palms along the streets, the deptak, the set pieces and the beach
    for w in &data.ways {
        let Some((hw, _, _, kind)) = road_style(&w.tags) else { continue };
        if matches!(kind, RoadKind::Major | RoadKind::Minor) && w.tags.get("tunnel").is_none() && w.pts.iter().any(|p| mielno::in_resort(*p)) {
            tree_count += mielno::road_palms(&mut ch, &w.pts, hw, &|p| in_building(p) || near_road(&segs, &seg_grid, p, 2.6));
        }
    }
    prop_count += mielno::build(&mut ch, data, &segs, &seg_grid, &mut walls, &in_building);

    // the Baltic Sea north of the coastline
    let sea_tris = props::sea(data);
    let sea = {
        let mut mb = MeshBuilder::new();
        for t in &sea_tris {
            mb.tri_m(v3(t[0], 0.19), v3(t[1], 0.19), v3(t[2], 0.19), WATER, MAT_WATER);
        }
        renderer.upload(&mb)
    };
    if !sea_tris.is_empty() {
        let mut tris: Vec<([Vec2; 3], [u8; 3])> = sea_tris.iter().map(|t| (*t, map_area_col(WATER))).collect();
        tris.append(&mut map.tris);
        map.tris = tris;
    }

    let mut wall_grid = Grid::new(24.0);
    for (i, (a, b)) in walls.iter().enumerate() {
        wall_grid.insert_segment(*a, *b, i as u32);
    }

    // ---- road graph for AI traffic
    let mut node_of: HashMap<u64, u32> = HashMap::new();
    let mut nodes: Vec<Node> = Vec::new();
    for w in &data.ways {
        let Some((hw, _, _, kind)) = road_style(&w.tags) else { continue };
        if !kind.drivable_ai() || w.nodes.len() != w.pts.len() {
            continue;
        }
        let t = &w.tags;
        let ow = t.get("oneway").map(|s| s.as_str());
        let roundabout = t.get("junction").map(|j| j == "roundabout").unwrap_or(false);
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
        let mut idx = Vec::with_capacity(w.nodes.len());
        for (k, id) in w.nodes.iter().enumerate() {
            let i = *node_of.entry(*id).or_insert_with(|| {
                nodes.push(Node { pos: w.pts[k], y: elev.node_elev(*id, w.pts[k]), edges: Vec::new() });
                (nodes.len() - 1) as u32
            });
            idx.push(i);
        }
        for k in 0..idx.len() - 1 {
            let (a, b) = (idx[k], idx[k + 1]);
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

    // ---- places (districts)
    let mut places = Vec::new();
    for p in &data.points {
        if let (Some(pl), Some(name)) = (p.tags.get("place"), p.tags.get("name")) {
            let radius = match pl.as_str() {
                "town" => 2200.0,
                "suburb" | "quarter" => 1300.0,
                "neighbourhood" => 700.0,
                "village" => 1200.0,
                "hamlet" | "locality" | "isolated_dwelling" => 500.0,
                _ => continue,
            };
            // (Unieście and the osiedla of Mielno are parts of Mielno, not of Koszalin)
            let in_koszalin = (matches!(pl.as_str(), "suburb" | "quarter" | "neighbourhood") || p.tags.get("is_in:city").map(|c| c == "Koszalin").unwrap_or(false)) && !mielno::in_resort(p.pos);
            places.push(Place { pos: p.pos, name: name.clone(), radius, in_koszalin });
        }
    }

    // ---- ground: the full terrain grid around the city, coarser beyond
    let ground = terrain::ground_meshes(renderer, min - Vec2::splat(1500.0), max + Vec2::splat(1500.0), 6000.0);

    let mut barrier_grid = Grid::new(24.0);
    for (i, b) in barriers.iter().enumerate() {
        barrier_grid.insert_segment(b.a, b.b, i as u32);
    }
    let mut surf_grid = Grid::new(30.0);
    for (k, (li, si, hw)) in surf_segs.iter().enumerate() {
        let pts = &surfaces[*li as usize].0;
        let (a, b) = (pts[*si as usize], pts[*si as usize + 1]);
        surf_grid.insert_aabb(a.min(b) - Vec2::splat(*hw + 1.0), a.max(b) + Vec2::splat(*hw + 1.0), k as u32);
    }

    // ---- skyline raster for aircraft (from the opaque geometry, before it goes to the GPU)
    let mut skyline = Skyline::new(min, max);
    for mb in ch.map.values() {
        skyline.add_mesh(mb);
    }
    // only solid structures count: trees and street furniture are flown through
    skyline.keep_solid(&walls, &footprints);

    // ---- upload chunks
    let mut verts = 0;
    let mut chunks = Vec::new();
    for (_, mb) in ch.map {
        verts += mb.v.len();
        if let Some(g) = renderer.upload(&mb) {
            chunks.push(g);
        }
    }
    let mut glow = Vec::new();
    for (_, mb) in ch.glow {
        verts += mb.v.len();
        if let Some(g) = renderer.upload(&mb) {
            glow.push(g);
        }
    }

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
        surf_segs,
        surf_grid,
        segs,
        seg_grid,
        names,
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

/// Lower = more important. None = never labelled.
pub fn label_rank(kind: RoadKind) -> Option<u8> {
    match kind {
        RoadKind::Major => Some(0),
        RoadKind::Minor | RoadKind::Living | RoadKind::Pedestrian => Some(1),
        RoadKind::Service => Some(2),
        RoadKind::Track | RoadKind::Foot | RoadKind::Cycle => Some(3),
    }
}

/// Joins polylines that share endpoints into longer chains.
pub fn join_chains(mut parts: Vec<Vec<Vec2>>) -> Vec<Vec<Vec2>> {
    let close = |a: Vec2, b: Vec2| a.distance_squared(b) < 0.25;
    let mut out = Vec::new();
    while let Some(mut cur) = parts.pop() {
        loop {
            let (head, tail) = (cur[0], *cur.last().unwrap());
            let found = parts.iter().position(|p| {
                close(p[0], tail) || close(*p.last().unwrap(), tail) || close(p[0], head) || close(*p.last().unwrap(), head)
            });
            let Some(i) = found else { break };
            let mut p = parts.swap_remove(i);
            if close(p[0], tail) {
                cur.extend_from_slice(&p[1..]);
            } else if close(*p.last().unwrap(), tail) {
                p.reverse();
                cur.extend_from_slice(&p[1..]);
            } else if close(*p.last().unwrap(), head) {
                p.extend_from_slice(&cur[1..]);
                cur = p;
            } else {
                p.reverse();
                p.extend_from_slice(&cur[1..]);
                cur = p;
            }
        }
        out.push(cur);
    }
    out
}

/// Length of the roughly straight stretch around arc position `s` in direction `d` (one way).
fn straight_run(pts: &[Vec2], total: f32, s: f32, d: Vec2, step: f32) -> f32 {
    let mut run = 0.0;
    let mut t = s;
    loop {
        let nt = t + step;
        if nt < 0.0 || nt > total || run >= 600.0 {
            return run;
        }
        let (_, dir) = point_at(pts, nt.clamp(0.0, total - 0.01));
        if dir.dot(d).abs() < 0.96 {
            return run;
        }
        run += step.abs();
        t = nt;
    }
}

fn build_labels(named: HashMap<u32, (RoadKind, Vec<Vec<Vec2>>)>) -> Vec<StreetLabel> {
    let mut labels = Vec::new();
    for (name, (kind, lines)) in named {
        for chain in join_chains(lines) {
            let total: f32 = chain.windows(2).map(|w| w[0].distance(w[1])).sum();
            if total < 25.0 {
                continue;
            }
            // one candidate per ~150 m (so part of a long street on screen still gets a label)
            let count = ((total / 150.0).floor() as usize).max(1);
            for k in 0..count {
                let s = total * (k as f32 + 0.5) / count as f32;
                let (p, d) = point_at(&chain, s);
                let fwd = straight_run(&chain, total, s, d, 5.0);
                let back = straight_run(&chain, total, s, d, -5.0);
                let pos = p + d * ((fwd - back) * 0.5);
                labels.push(StreetLabel { name, pos, angle: d.y.atan2(d.x), run: fwd + back, kind });
            }
        }
    }
    labels.sort_by(|a, b| {
        label_rank(a.kind).cmp(&label_rank(b.kind)).then(b.run.partial_cmp(&a.run).unwrap_or(std::cmp::Ordering::Equal))
    });
    labels
}

fn near_road(segs: &[RoadSeg], grid: &Grid, p: Vec2, r: f32) -> bool {
    let mut hit = false;
    grid.query(p - Vec2::splat(r), p + Vec2::splat(r), |i| {
        if hit {
            return;
        }
        let s = &segs[i as usize];
        if matches!(s.kind, RoadKind::Foot | RoadKind::Cycle | RoadKind::Track) {
            return;
        }
        let (q, _) = geom::closest_point_on_segment(p, s.a, s.b);
        if q.distance_squared(p) < r * r {
            hit = true;
        }
    });
    hit
}

/// True if a street (not a footpath or service road) passes within `r` of `p`.
pub fn near_street(segs: &[RoadSeg], grid: &Grid, p: Vec2, r: f32) -> bool {
    let mut hit = false;
    grid.query(p - Vec2::splat(r), p + Vec2::splat(r), |i| {
        let s = &segs[i as usize];
        if hit || !matches!(s.kind, RoadKind::Major | RoadKind::Minor | RoadKind::Living | RoadKind::Pedestrian) {
            return;
        }
        let (q, _) = geom::closest_point_on_segment(p, s.a, s.b);
        hit = q.distance_squared(p) < r * r;
    });
    hit
}

/// Coarse height raster of the solid scenery (buildings, landmarks, structures with collision
/// walls): the top of the tallest geometry in each cell above the ground, in whole metres.
/// Aircraft that dip below it crash.
pub struct Skyline {
    origin: Vec2,
    w: usize,
    h: usize,
    top: Vec<u8>,
    /// tallest geometry of any kind (trees and lamps too) per block of COARSE x COARSE cells
    coarse: Vec<u8>,
    cw: usize,
}

impl Skyline {
    const CELL: f32 = 5.0;
    /// geometry lower than this (roads, kerbs, low fences) is ignored
    const MIN_TOP: f32 = 1.5;
    /// cells per coarse block (8 x 5 m = 40 m)
    const COARSE: usize = 8;

    fn new(min: Vec2, max: Vec2) -> Self {
        if min.x > max.x {
            return Skyline { origin: Vec2::ZERO, w: 0, h: 0, top: Vec::new(), coarse: Vec::new(), cw: 0 };
        }
        let origin = min - Vec2::splat(300.0);
        let size = max + Vec2::splat(300.0) - origin;
        let (w, h) = ((size.x / Self::CELL).ceil() as usize + 1, (size.y / Self::CELL).ceil() as usize + 1);
        let (cw, ch) = (w.div_ceil(Self::COARSE), h.div_ceil(Self::COARSE));
        Skyline { origin, w, h, top: vec![0; w * h], coarse: vec![0; cw * ch], cw }
    }

    fn put(&mut self, i: usize, y: u8) {
        self.top[i] = self.top[i].max(y);
        let c = (i / self.w) / Self::COARSE * self.cw + (i % self.w) / Self::COARSE;
        self.coarse[c] = self.coarse[c].max(y);
    }

    fn cell(&self, p: Vec2) -> Option<usize> {
        let c = (p - self.origin) / Self::CELL;
        if c.x < 0.0 || c.y < 0.0 {
            return None;
        }
        let (x, z) = (c.x as usize, c.y as usize);
        (x < self.w && z < self.h).then_some(z * self.w + x)
    }

    fn mark(&mut self, p: Vec2, y: u8) {
        if let Some(i) = self.cell(p) {
            self.put(i, y);
        }
    }

    /// Rasterises the triangles of a mesh: edges as lines (walls are vertical, so they are
    /// lines in plan) and the cells whose centres lie inside (roofs).
    fn add_mesh(&mut self, mb: &MeshBuilder) {
        let step = Self::CELL * 0.5;
        for t in mb.i.chunks_exact(3) {
            let v = [t[0], t[1], t[2]].map(|k| Vec3::from(mb.v[k as usize].pos));
            // heights above the ground
            let top = v.iter().map(|q| q.y - height(Vec2::new(q.x, q.z))).fold(f32::MIN, f32::max);
            if top < Self::MIN_TOP {
                continue;
            }
            let y = top.ceil().min(255.0) as u8;
            let p = v.map(|q| Vec2::new(q.x, q.z));
            for k in 0..3 {
                let (a, b) = (p[k], p[(k + 1) % 3]);
                let n = (a.distance(b) / step).ceil().max(1.0) as usize;
                for s in 0..=n {
                    self.mark(a.lerp(b, s as f32 / n as f32), y);
                }
            }
            let (lo, hi) = (p[0].min(p[1]).min(p[2]), p[0].max(p[1]).max(p[2]));
            let area2 = (p[1] - p[0]).perp_dot(p[2] - p[0]);
            if area2.abs() < 2.0 || (hi - lo).max_element() < Self::CELL {
                continue;
            }
            let (c0, c1) = ((lo - self.origin) / Self::CELL, (hi - self.origin) / Self::CELL);
            for z in (c0.y.floor().max(0.0) as usize)..=(c1.y.floor().max(0.0) as usize).min(self.h.saturating_sub(1)) {
                for x in (c0.x.floor().max(0.0) as usize)..=(c1.x.floor().max(0.0) as usize).min(self.w.saturating_sub(1)) {
                    let q = self.origin + (Vec2::new(x as f32, z as f32) + 0.5) * Self::CELL;
                    let d = [0, 1, 2].map(|k| (p[(k + 1) % 3] - p[k]).perp_dot(q - p[k]) * area2.signum());
                    if d.iter().all(|d| *d >= 0.0) {
                        self.put(z * self.w + x, y);
                    }
                }
            }
        }
    }

    /// Clears every cell that is not on a collision wall or inside a building footprint.
    fn keep_solid(&mut self, walls: &[(Vec2, Vec2)], footprints: &[&[Vec2]]) {
        let mut solid = vec![false; self.top.len()];
        for (a, b) in walls {
            let n = (a.distance(*b) / (Self::CELL * 0.5)).ceil().max(1.0) as usize;
            for s in 0..=n {
                if let Some(i) = self.cell(a.lerp(*b, s as f32 / n as f32)) {
                    solid[i] = true;
                }
            }
        }
        for f in footprints {
            let lo = f.iter().fold(Vec2::splat(f32::MAX), |m, p| m.min(*p));
            let hi = f.iter().fold(Vec2::splat(f32::MIN), |m, p| m.max(*p));
            let (c0, c1) = (((lo - self.origin) / Self::CELL).max(Vec2::ZERO), ((hi - self.origin) / Self::CELL).max(Vec2::ZERO));
            for z in (c0.y as usize)..=(c1.y as usize).min(self.h.saturating_sub(1)) {
                for x in (c0.x as usize)..=(c1.x as usize).min(self.w.saturating_sub(1)) {
                    let q = self.origin + (Vec2::new(x as f32, z as f32) + 0.5) * Self::CELL;
                    if geom::point_in_polygon(q, f) {
                        solid[z * self.w + x] = true;
                    }
                }
            }
        }
        for (t, s) in self.top.iter_mut().zip(solid) {
            if !s {
                *t = 0;
            }
        }
    }

    /// Height above the ground of the tallest scenery of any kind (trees and lamps too) within
    /// about `r` of `p`. Outside the raster, tall trees are assumed.
    pub fn tallest_near(&self, p: Vec2, r: f32) -> f32 {
        const OUTSIDE: u8 = 30;
        if self.cw == 0 {
            return OUTSIDE as f32;
        }
        let block = Self::CELL * Self::COARSE as f32;
        let ch = self.coarse.len() / self.cw;
        let (c0, c1) = (((p - r - self.origin) / block).floor(), ((p + r - self.origin) / block).floor());
        let mut top = 0u8;
        for z in c0.y as i64..=c1.y as i64 {
            for x in c0.x as i64..=c1.x as i64 {
                top = top.max(if x < 0 || z < 0 || x >= self.cw as i64 || z >= ch as i64 {
                    OUTSIDE
                } else {
                    self.coarse[z as usize * self.cw + x as usize]
                });
            }
        }
        top as f32
    }

    /// Height of the solid scenery above the ground at `p` (0 outside the raster).
    pub fn at(&self, p: Vec2) -> f32 {
        self.cell(p).map(|i| self.top[i] as f32).unwrap_or(0.0)
    }
}

impl World {
    /// Push a circle at height `y` out of building walls and the barriers at that height.
    /// Returns accumulated push normal (zero if none).
    pub fn collide_circle(&self, p: &mut Vec2, r: f32, y: f32) -> Vec2 {
        let mut total = Vec2::ZERO;
        for _ in 0..2 {
            let mut pushed = false;
            let q0 = *p;
            let mut best: Option<(f32, Vec2)> = None;
            let mut test = |a: Vec2, b: Vec2| {
                let (c, _) = geom::closest_point_on_segment(q0, a, b);
                let d = q0 - c;
                let dist = d.length();
                if dist < r {
                    let n = if dist > 1e-4 { d / dist } else { Vec2::new(b.y - a.y, a.x - b.x).normalize_or_zero() };
                    let pen = r - dist;
                    if best.map(|(bp, _)| pen > bp).unwrap_or(true) {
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
            if let Some((pen, n)) = best {
                *p += n * (pen + 0.001);
                total += n;
                pushed = true;
            }
            if !pushed {
                break;
            }
        }
        total.normalize_or_zero()
    }

    /// Height of what can be stood or driven on at `p`, for something now at height `y`: the
    /// ground, or a bridge or ramp at most a step above `y` (so the road under a bridge stays
    /// under it).
    pub fn ground_y(&self, p: Vec2, y: f32) -> f32 {
        let mut best = height(p);
        self.surf_grid.query(p, p, |k| {
            let (li, si, hw) = self.surf_segs[k as usize];
            let (pts, prof) = &self.surfaces[li as usize];
            let (a, b) = (pts[si as usize], pts[si as usize + 1]);
            let (q, t) = geom::closest_point_on_segment(p, a, b);
            if q.distance_squared(p) > (hw + 0.6) * (hw + 0.6) {
                return;
            }
            let e = prof.at(pts, si as usize, t, p);
            if e <= y + 1.2 && e > best {
                best = e;
            }
        });
        best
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
                if d < r && best.map(|(bd, _)| d < bd).unwrap_or(true) {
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
                if d < r && best.map(|(bd, _)| d < bd).unwrap_or(true) {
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
