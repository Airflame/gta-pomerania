//! Park Książąt Pomorskich (the Park of the Pomeranian Dukes) in the centre of Koszalin, and
//! the Filharmonia Koszalińska on its edge, from the city's project descriptions (koszalin.pl):
//!
//! * The park was laid out from 1817 below the town walls; its pond got a swan island in
//!   1933-1934. The 2011-2012 revitalisation built a new main fountain "of two round basins, a
//!   low outer bowl and a higher inner one", with LED-lit jets, a floating fountain on the pond
//!   lit from under the water, new lamps, gazebos and benches. The fountain is drawn on its OSM
//!   outline, the floating fountain at its OSM node. Around them stand the park's sculptures
//!   (Zygmunt Wujek's Syrenka and Muza Erato, 1967; Ryszard Moroz's Muzykanci; Hubert
//!   Marchlewicz's steel "Organy") and the bust of Cyprian Kamil Norwid. The park keeps mostly
//!   its old broadleaf trees, with the city's oldest tree, a maple that is a natural monument.
//! * Filharmonia Koszalińska im. Stanisława Moniuszki (Piastowska 2, design by Jacek Bułat's
//!   studio, Poznań; built 2010-2014): four storeys of 3.9 m. The northern part holds the concert
//!   hall (518 seats) and the foyer, the southern end the back of house. "The roof and the front
//!   wall are zinc-titanium sheet, the back of house clinker panels, the side curtain walls fully
//!   glazed and the body of the hall natural wood"; the hall's dynamic, faceted shape shows
//!   through the glass and breaks out through it. The main entrance is in the north-east front
//!   along Piastowska; a square runs along the west front by the river.
//!
//! Also used city-wide: fountain basins mapped as areas, the other fountains on ponds, park
//! lanterns along lit paths in parks, gazebos and picnic shelters, artworks outside Mielno,
//! busts, swans on park ponds with an island, and big old trees for natural monuments.

use crate::buildings::{normalise, out_normal};
use crate::campus::{clip, lettering, offset_ring};
use crate::geom::{self, Grid};
use crate::landmarks::obox;
use crate::osm::{tag, Area, MapData, Tags};
use crate::render::{shade, v3, Crown, Facade, MeshBuilder, MAT_ADD, MAT_GLOW, MAT_WATER};
use crate::world::{perp, road_style, Chunks, Map2D, RoadKind};
use macroquad::math::{Vec2, Vec3};
use std::f32::consts::{PI, TAU};

const GRANITE: [u8; 3] = [170, 164, 172];
const STATUE_STONE: [u8; 3] = [204, 198, 188];
const BRONZE: [u8; 3] = [88, 108, 94];
const STEEL: [u8; 3] = [168, 172, 182];
const POOL_WATER: [u8; 3] = [72, 120, 156];
/// jets of water: pale and self-lit, so they read as white spray by day and LED-lit at night
const JET: [u8; 3] = [214, 238, 255];
const CURTAIN: [u8; 3] = [170, 210, 230];
const LANTERN_POLE: [u8; 3] = [38, 44, 46];
const LANTERN_LIGHT: [u8; 3] = [255, 226, 168];
/// LED colours of the fountains at night
const LEDS: [[u8; 3]; 3] = [[40, 200, 255], [255, 60, 190], [150, 80, 255]];

// Filharmonia, from the project description
const ZINC: [u8; 3] = [158, 164, 172];
const ZINC_DARK: [u8; 3] = [112, 116, 126];
const CLINKER: [u8; 3] = [124, 70, 56];
const FOYER_GLASS: [u8; 3] = [128, 176, 196];
const WOOD: [u8; 3] = [198, 134, 80];
const WOOD_DARK: [u8; 3] = [140, 90, 56];
const SIGN: [u8; 3] = [255, 240, 214];
const STOREY: f32 = 3.9;

/// The outline of Park Książąt Pomorskich (in OSM: "Park Książąt Pomorskich 'A'").
#[derive(Default)]
pub struct Park {
    outline: Vec<Vec2>,
    lo: Vec2,
    hi: Vec2,
}

impl Park {
    pub fn find(data: &MapData) -> Park {
        data.areas
            .iter()
            .find(|a| tag(&a.tags, "leisure") == "park" && tag(&a.tags, "name").starts_with("Park Książąt Pomorskich"))
            .map(|a| {
                let outline = geom::open_ring(&a.outer);
                let (lo, hi) = geom::bounds(&outline);
                Park { outline, lo, hi }
            })
            .unwrap_or_default()
    }

    pub fn contains(&self, p: Vec2) -> bool {
        self.outline.len() >= 3 && p.cmpge(self.lo).all() && p.cmple(self.hi).all() && geom::point_in_polygon(p, &self.outline)
    }

    /// Share of palms among the trees at `p`: the historic park keeps mostly its broadleaf trees.
    pub fn palm_share(&self, p: Vec2, elsewhere: f32) -> f32 {
        if self.contains(p) { 0.15 } else { elsewhere }
    }
}

/// All parks, for finding the lit paths that run through them.
pub struct Parks<'a> {
    rings: Vec<&'a [Vec2]>,
    grid: Grid,
}

impl<'a> Parks<'a> {
    pub fn new(data: &'a MapData) -> Parks<'a> {
        let rings: Vec<&[Vec2]> = data.areas.iter().filter(|a| tag(&a.tags, "leisure") == "park").map(|a| a.outer.as_slice()).collect();
        let mut grid = Grid::new(128.0);
        for (i, r) in rings.iter().enumerate() {
            let (lo, hi) = geom::bounds(r);
            grid.insert_aabb(lo, hi, i as u32);
        }
        Parks { rings, grid }
    }

    pub fn contains(&self, p: Vec2) -> bool {
        let mut hit = false;
        self.grid.query(p, p, |i| hit = hit || geom::point_in_polygon(p, self.rings[i as usize]));
        hit
    }
}

fn dir(a: f32) -> Vec2 {
    Vec2::new(a.cos(), a.sin())
}

fn h01(p: Vec2, seed: u32) -> f32 {
    geom::hash01(p.x, p.y, seed)
}

/// Flat disc of `n` sides at height `y`.
fn disc(mb: &mut MeshBuilder, c: Vec2, r: f32, y: f32, n: u32, col: [u8; 3], mat: u8) {
    let base = mb.vert_m(v3(c, y), col, mat, [0.0, -1.0]);
    for k in 0..n {
        mb.vert_m(v3(c + dir(k as f32 / n as f32 * TAU) * r, y), col, mat, [0.0, -1.0]);
    }
    for k in 0..n {
        mb.i.extend_from_slice(&[base, base + 1 + k, base + 1 + (k + 1) % n]);
    }
}

/// Flat ring between radii `r0` < `r1` at height `y` (the rim of a basin).
fn annulus(mb: &mut MeshBuilder, c: Vec2, r0: f32, r1: f32, y: f32, n: u32, col: [u8; 3]) {
    let top = shade(col, Vec3::Y);
    for k in 0..n {
        let (a, b) = (dir(k as f32 / n as f32 * TAU), dir((k + 1) as f32 / n as f32 * TAU));
        mb.quad([v3(c + a * r0, y), v3(c + b * r0, y), v3(c + b * r1, y), v3(c + a * r1, y)], top);
    }
}

/// A round basin: outer wall, inner wall, rim and water.
fn round_basin(mb: &mut MeshBuilder, c: Vec2, r: f32, y0: f32, y1: f32, rim: f32, water: f32, n: usize) {
    mb.frustum(c, r, r, y0, y1, n, 0.0, GRANITE, None);
    mb.frustum(c, r - rim, r - rim, y0, y1, n, 0.0, [128, 124, 134], None);
    annulus(mb, c, r - rim, r, y1, n as u32, GRANITE);
    disc(mb, c, r - rim, water, n as u32, POOL_WATER, MAT_WATER);
}

/// A jet of water from `a` to `b` along a parabola rising `apex` above the straight line.
fn arc(mb: &mut MeshBuilder, a: Vec3, b: Vec3, apex: f32, r: f32) {
    let seg = 6;
    let at = |t: f32| a.lerp(b, t) + Vec3::Y * (4.0 * apex * t * (1.0 - t));
    for k in 0..seg {
        let (p, q) = (at(k as f32 / seg as f32), at((k + 1) as f32 / seg as f32));
        glow_beam(mb, p, q, r * (1.0 - 0.4 * k as f32 / seg as f32), JET);
    }
}

/// A self-lit square beam (spray, neon).
fn glow_beam(mb: &mut MeshBuilder, a: Vec3, b: Vec3, r: f32, col: [u8; 3]) {
    let s = mb.v.len();
    mb.beam(a, b, r, col);
    for v in &mut mb.v[s..] {
        v.col = [col[0], col[1], col[2], MAT_GLOW];
    }
}

/// A vertical column of water from `y0` to `y1`, with spray falling from the top to radius `fall`.
fn column(mb: &mut MeshBuilder, glow: &mut MeshBuilder, c: Vec2, y0: f32, y1: f32, r: f32, fall: f32, land: f32, led: [u8; 3]) {
    let s = mb.v.len();
    mb.frustum(c, r, r * 0.35, y0, y1, 6, 0.0, JET, None);
    for v in &mut mb.v[s..] {
        v.col = [JET[0], JET[1], JET[2], MAT_GLOW];
    }
    for k in 0..8 {
        let d = dir(k as f32 / 8.0 * TAU + 0.3);
        arc(mb, v3(c, y1 - 0.1), v3(c + d * fall, land), 0.35, 0.05);
    }
    let h = y1 - y0;
    glow.glow_fan(v3(c, y0 + h * 0.5), Vec3::X * (fall + 0.6), Vec3::Y * (h * 0.6), [led[0] / 3, led[1] / 3, led[2] / 3], MAT_ADD);
    glow.glow_fan(v3(c, y0 + h * 0.5), Vec3::Z * (fall + 0.6), Vec3::Y * (h * 0.6), [led[0] / 3, led[1] / 3, led[2] / 3], MAT_ADD);
}

// ------------------------------------------------------------------ fountains

/// Is this fountain node on a pond (a floating fountain)?
pub fn floating(tags: &Tags, p: Vec2, ponds: &[&Area]) -> bool {
    tag(tags, "name").to_lowercase().contains("pływając")
        || ponds.iter().any(|a| geom::point_in_polygon(p, &a.outer) && !a.holes.iter().any(|h| geom::point_in_polygon(p, h)))
}

/// The floating fountain on a pond: a float carrying a tall central jet with a crown of spray and
/// a ring of low arcs, lit from under the water at night.
pub fn floating_fountain(mb: &mut MeshBuilder, glow: &mut MeshBuilder, p: Vec2) {
    let y = 0.2;
    mb.frustum(p, 1.3, 1.1, y - 0.05, y + 0.1, 10, 0.0, [52, 56, 64], None);
    column(mb, glow, p, y + 0.1, y + 6.5, 0.2, 2.4, y, LEDS[0]);
    for k in 0..10 {
        let d = dir(k as f32 / 10.0 * TAU);
        arc(mb, v3(p + d * 0.9, y + 0.1), v3(p + d * 3.6, y), 1.6, 0.05);
    }
    // underwater lights
    for (k, col) in LEDS.iter().enumerate() {
        let c = p + dir(k as f32 * TAU / 3.0) * 1.6;
        glow.glow_fan(v3(c, y + 0.03), Vec3::X * 2.6, Vec3::Z * 2.6, [col[0] / 3, col[1] / 3, col[2] / 3], MAT_ADD);
    }
}

/// A fountain mapped as an area. The main fountain of Park Książąt Pomorskich gets its two round
/// basins (a low outer bowl and a higher inner one) with a central jet and a ring of arcing jets;
/// others get a stone rim on their outline and a jet in the middle. Returns the number of props.
pub fn fountain_area(ch: &mut Chunks, a: &Area, park: &Park, walls: &mut Vec<(Vec2, Vec2)>) -> usize {
    let Some((ring, _, area)) = normalise(&a.outer, &[]) else { return 0 };
    let c = geom::centroid(&ring);
    let rmax = ring.iter().map(|p| p.distance(c)).fold(0.0, f32::max);
    let round = area > 0.8 * PI * rmax * rmax;
    let mut mb = MeshBuilder::new();
    let mut glow = MeshBuilder::new();
    if round && rmax > 3.0 && park.contains(c) {
        let r = (area / PI).sqrt();
        grand_fountain(&mut mb, &mut glow, c, r);
        let n = 16;
        for k in 0..n {
            walls.push((c + dir(k as f32 / n as f32 * TAU) * r, c + dir((k + 1) as f32 / n as f32 * TAU) * r));
        }
    } else {
        basin(&mut mb, &mut glow, &ring, area);
        if area > 6.0 {
            let n = ring.len();
            walls.extend((0..n).map(|i| (ring[i], ring[(i + 1) % n])));
        }
    }
    ch.at(c).append(&mb);
    ch.glow_at(c).append(&glow);
    1
}

fn grand_fountain(mb: &mut MeshBuilder, glow: &mut MeshBuilder, c: Vec2, r: f32) {
    let n = 32;
    // the low outer bowl
    round_basin(mb, c, r, 0.0, 0.7, 0.4, 0.55, n);
    // the higher inner basin, with water spilling over its rim into the bowl
    let ri = (r * 0.42).clamp(1.6, 3.0);
    round_basin(mb, c, ri, 0.5, 1.35, 0.25, 1.25, 24);
    mb.frustum(c, ri + 0.28, ri + 0.04, 0.56, 1.32, 24, 0.0, CURTAIN, None);
    // the central jet with a crown of spray falling back into the inner basin
    column(mb, glow, c, 1.25, 5.6, 0.17, ri - 0.5, 1.26, LEDS[0]);
    // a ring of jets in the bowl arcing in towards the inner basin
    let jets = 16;
    for k in 0..jets {
        let d = dir(k as f32 / jets as f32 * TAU);
        arc(mb, v3(c + d * (r - 0.8), 0.56), v3(c + d * (ri + 0.5), 0.56), 1.9, 0.045);
        mb.frustum(c + d * (r - 0.8), 0.09, 0.07, 0.5, 0.62, 6, 0.0, [60, 64, 72], None);
    }
    // LED lights in the bowl, alternating colours, and the lit water at night
    for k in 0..8 {
        let d = dir((k as f32 + 0.5) / 8.0 * TAU);
        let col = LEDS[k % 2];
        glow.glow_fan(v3(c + d * ((r + ri) * 0.5), 1.4), Vec3::new(d.x, 0.0, d.y) * 1.2, Vec3::Y * 1.5, [col[0] / 3, col[1] / 3, col[2] / 3], MAT_ADD);
    }
    glow.glow_fan(v3(c, 0.6), Vec3::X * r, Vec3::Z * r, [16, 60, 90], MAT_ADD);
    glow.glow_fan(v3(c, 1.3), Vec3::X * ri, Vec3::Z * ri, [70, 24, 80], MAT_ADD);
}

/// A basin on any outline: a stone rim, water and a jet in the middle.
fn basin(mb: &mut MeshBuilder, glow: &mut MeshBuilder, ring: &[Vec2], area: f32) {
    let (rim_h, water) = (0.5, 0.4);
    let inner = offset_ring(ring, -0.3);
    let inner_ok = geom::signed_area(&inner) > 0.25 * area;
    let n = ring.len();
    for i in 0..n {
        let (a, b) = (ring[i], ring[(i + 1) % n]);
        let nr = out_normal(a, b);
        mb.quad([v3(a, 0.0), v3(b, 0.0), v3(b, rim_h), v3(a, rim_h)], shade(GRANITE, Vec3::new(nr.x, 0.0, nr.y)));
        if inner_ok {
            let (ia, ib) = (inner[i], inner[(i + 1) % n]);
            mb.quad([v3(a, rim_h), v3(b, rim_h), v3(ib, rim_h), v3(ia, rim_h)], shade(GRANITE, Vec3::Y));
            mb.quad([v3(ia, 0.1), v3(ib, 0.1), v3(ib, rim_h), v3(ia, rim_h)], shade([128, 124, 134], Vec3::new(-nr.x, 0.0, -nr.y)));
        }
    }
    let pool = if inner_ok { inner } else { ring.to_vec() };
    for t in geom::triangulate(&pool, &[]) {
        mb.tri_m(v3(t[0], water), v3(t[1], water), v3(t[2], water), POOL_WATER, MAT_WATER);
    }
    if area > 4.0 {
        let c = geom::centroid(ring);
        let h = (area.sqrt() * 0.7).clamp(1.2, 3.5);
        column(mb, glow, c, water, water + h, 0.1, (h * 0.35).min(1.2), water, LEDS[1]);
    }
    let c = geom::centroid(ring);
    let r = area.sqrt() * 0.5;
    glow.glow_fan(v3(c, water + 0.05), Vec3::X * r, Vec3::Z * r, [16, 60, 90], MAT_ADD);
}

// ------------------------------------------------------------------ park furniture

/// Is this a path with lamps (a lit footway, path or cycleway on the ground)?
pub fn lit_path(t: &Tags) -> Option<f32> {
    if tag(t, "lit") != "yes" || t.contains_key("bridge") || t.contains_key("tunnel") || matches!(tag(t, "highway"), "steps") {
        return None;
    }
    let (hw, _, _, kind) = road_style(t)?;
    matches!(kind, RoadKind::Foot | RoadKind::Cycle | RoadKind::Pedestrian).then_some(hw)
}

/// Park lanterns along a lit path: a dark post with a lantern of warm light, alternating sides.
pub fn path_lanterns(ch: &mut Chunks, pts: &[Vec2], hw: f32) -> usize {
    let total: f32 = pts.windows(2).map(|w| w[0].distance(w[1])).sum();
    let spacing = 24.0;
    if total < 10.0 {
        return 0;
    }
    let mut s = (total % spacing).max(6.0) * 0.5 + 3.0;
    let mut k = 0;
    while s < total - 2.0 {
        let (p, d) = crate::world::point_at(pts, s);
        let side = if k % 2 == 0 { 1.0 } else { -1.0 };
        let base = p + perp(d) * side * (hw + 0.5);
        lantern(ch.at(base), base);
        let g = ch.glow_at(base);
        g.glow_fan(v3(base, 3.55), Vec3::X * 1.1, Vec3::Y * 1.1, [110, 90, 60], MAT_ADD);
        g.glow_fan(v3(base, 3.55), Vec3::Z * 1.1, Vec3::Y * 1.1, [110, 90, 60], MAT_ADD);
        g.glow_fan(v3(base, 0.36), Vec3::X * 5.5, Vec3::Z * 5.5, [70, 56, 34], MAT_ADD);
        s += spacing;
        k += 1;
    }
    k
}

fn lantern(mb: &mut MeshBuilder, p: Vec2) {
    mb.frustum(p, 0.16, 0.12, 0.0, 0.5, 6, 0.0, LANTERN_POLE, None);
    mb.frustum(p, 0.06, 0.05, 0.5, 3.2, 6, 0.0, LANTERN_POLE, None);
    mb.frustum(p, 0.12, 0.2, 3.15, 3.3, 6, 0.0, LANTERN_POLE, None);
    mb.glow_box(v3(p, 3.3) - Vec3::new(0.15, 0.0, 0.15), v3(p, 3.8) + Vec3::new(0.15, 0.0, 0.15), LANTERN_LIGHT);
    mb.frustum(p, 0.26, 0.0, 3.8, 4.05, 6, 0.0, LANTERN_POLE, None);
}

/// A shelter: a white octagonal gazebo (altana), or a timber picnic shelter with a table.
/// Shelters at bus stops are left to the bus stops. Returns false when nothing is built.
pub fn shelter(mb: &mut MeshBuilder, p: Vec2, kind: &str, h: f32) -> bool {
    let face = dir(h * TAU);
    match kind {
        "public_transport" => false,
        "picnic_shelter" | "lean_to" | "basic_hut" => {
            picnic_shelter(mb, p, face);
            true
        }
        _ => {
            gazebo(mb, p, h * TAU);
            true
        }
    }
}

fn gazebo(mb: &mut MeshBuilder, p: Vec2, rot: f32) {
    let (r, n) = (2.0, 8);
    let white = [236, 232, 224];
    disc(mb, p, r + 0.25, 0.18, n as u32, [176, 168, 160], crate::render::MAT_TINT);
    let post = |k: usize| p + dir(rot + k as f32 / n as f32 * TAU) * r;
    for k in 0..n {
        let (a, b) = (post(k), post(k + 1));
        mb.beam(v3(a, 0.18), v3(a, 2.55), 0.07, white);
        // railing with a gap for the entrance
        if k != 0 {
            mb.beam(v3(a, 0.9), v3(b, 0.9), 0.04, white);
            mb.beam(v3(a, 0.45), v3(b, 0.45), 0.03, white);
        }
        mb.beam(v3(a, 2.5), v3(b, 2.5), 0.06, white);
    }
    // roof: an eight-sided tent with a finial
    mb.frustum(p, r + 0.55, 0.0, 2.55, 4.3, n, rot, [62, 104, 92], None);
    mb.frustum(p, r + 0.55, r + 0.55, 2.47, 2.55, n, rot, white, None);
    mb.beam(v3(p, 4.2), v3(p, 4.8), 0.05, [210, 180, 90]);
    // bench along the inside
    for k in 1..n {
        let (a, b) = (post(k), post(k + 1));
        let (ia, ib) = (a + (p - a) * 0.18, b + (p - b) * 0.18);
        mb.quad([v3(a, 0.48), v3(b, 0.48), v3(ib, 0.48), v3(ia, 0.48)], shade([150, 110, 82], Vec3::Y));
    }
}

fn picnic_shelter(mb: &mut MeshBuilder, p: Vec2, d: Vec2) {
    let s = perp(d);
    let timber = [138, 98, 66];
    for (x, y) in [(-1.6f32, -1.2f32), (1.6, -1.2), (1.6, 1.2), (-1.6, 1.2)] {
        let q = p + d * x + s * y;
        mb.beam(v3(q, 0.0), v3(q, 2.3), 0.08, timber);
    }
    // gable roof along d
    let roof = [120, 70, 56];
    for side in [-1.0f32, 1.0] {
        let eave = s * (side * 1.7);
        let nr = Vec3::new(eave.x, 1.2, eave.y);
        mb.quad([v3(p - d * 2.0 + eave, 2.2), v3(p + d * 2.0 + eave, 2.2), v3(p + d * 2.0, 3.1), v3(p - d * 2.0, 3.1)], shade(roof, nr));
    }
    for end in [-1.0f32, 1.0] {
        let e = p + d * (end * 1.95);
        mb.tri(v3(e - s * 1.6, 2.25), v3(e + s * 1.6, 2.25), v3(e, 3.05), shade(timber, Vec3::new(d.x * end, 0.0, d.y * end)));
    }
    // table and benches
    obox(mb, p, d, 1.0, 0.4, 0.72, 0.78, timber, None);
    mb.beam(v3(p, 0.0), v3(p, 0.72), 0.06, timber);
    for side in [-1.0f32, 1.0] {
        obox(mb, p + s * (side * 0.75), d, 1.0, 0.16, 0.42, 0.47, timber, None);
    }
}

// ------------------------------------------------------------------ sculptures

fn floodlight(glow: &mut MeshBuilder, p: Vec2, h: f32) {
    glow.glow_fan(v3(p, h * 0.6), Vec3::X * 1.8, Vec3::Y * (h * 0.7), [44, 36, 56], MAT_ADD);
    glow.glow_fan(v3(p, h * 0.6), Vec3::Z * 1.8, Vec3::Y * (h * 0.7), [44, 36, 56], MAT_ADD);
}

/// An artwork outside the resort: the mermaid, the organ pipes, a statue on a pedestal (two for
/// "Muzykanci", a lyre for the Muse) or an abstract carved stone.
pub fn artwork(mb: &mut MeshBuilder, glow: &mut MeshBuilder, p: Vec2, t: &Tags, h: f32) {
    let name = tag(t, "name").to_lowercase();
    let col = match tag(t, "material") {
        "bronze" | "copper" => BRONZE,
        "steel" | "metal" | "iron" => STEEL,
        "plastic" | "concrete" => [224, 220, 210],
        _ => STATUE_STONE,
    };
    let face = dir(h * TAU);
    if name.contains("syren") {
        mermaid(mb, p, face, col);
        floodlight(glow, p, 3.0);
    } else if name.contains("organy") {
        organ(mb, p, face, col);
        floodlight(glow, p, 5.5);
    } else if tag(t, "artwork_type") == "statue" || name.contains("muza") {
        let figures = if name.contains("muzykanci") { 2 } else { 1 };
        let ped = 1.1;
        obox(mb, p, face, 0.5 + 0.45 * (figures - 1) as f32, 0.5, 0.0, ped, GRANITE, None);
        for k in 0..figures {
            let off = (k as f32 - (figures - 1) as f32 * 0.5) * 0.9;
            figure(mb, p + perp(face) * off, face, ped, 1.1, col);
        }
        if name.contains("erato") {
            lyre(mb, p + face * 0.32 + perp(face) * 0.12, face, ped + 0.95, col);
        }
        floodlight(glow, p, ped + 2.0);
    } else {
        carved_stone(mb, p, h, col);
        floodlight(glow, p, 2.5);
    }
}

/// A standing figure in a long robe facing `f`, on a base at `y0`, `s` times life size.
fn figure(mb: &mut MeshBuilder, p: Vec2, f: Vec2, y0: f32, s: f32, col: [u8; 3]) {
    let side = perp(f);
    mb.frustum(p, 0.3 * s, 0.2 * s, y0, y0 + 0.95 * s, 8, 0.0, col, None);
    mb.frustum(p, 0.2 * s, 0.26 * s, y0 + 0.95 * s, y0 + 1.42 * s, 8, 0.0, col, None);
    mb.frustum(p, 0.07 * s, 0.07 * s, y0 + 1.42 * s, y0 + 1.5 * s, 6, 0.0, col, None);
    mb.frustum(p, 0.11 * s, 0.13 * s, y0 + 1.5 * s, y0 + 1.66 * s, 7, 0.0, col, None);
    mb.frustum(p, 0.13 * s, 0.0, y0 + 1.66 * s, y0 + 1.8 * s, 7, 0.0, col, None);
    for k in [-1.0f32, 1.0] {
        let sh = p + side * (k * 0.27 * s);
        let hand = p + side * (k * 0.24 * s) + f * (0.22 * s);
        mb.beam(v3(sh, y0 + 1.36 * s), v3(hand, y0 + 0.98 * s), 0.055 * s, col);
    }
}

fn lyre(mb: &mut MeshBuilder, p: Vec2, f: Vec2, y: f32, col: [u8; 3]) {
    let s = perp(f);
    for k in [-1.0f32, 1.0] {
        mb.beam(v3(p, y), v3(p + s * (k * 0.16), y + 0.42), 0.025, col);
    }
    mb.beam(v3(p - s * 0.18, y + 0.42), v3(p + s * 0.18, y + 0.42), 0.02, col);
}

/// The mermaid on a rock: the tail curls over the rock, the body rises from it.
fn mermaid(mb: &mut MeshBuilder, p: Vec2, f: Vec2, col: [u8; 3]) {
    let rock = [150, 146, 150];
    mb.frustum(p, 1.1, 0.7, 0.0, 0.8, 7, 0.4, rock, None);
    mb.frustum(p + f * 0.2, 0.7, 0.35, 0.8, 1.15, 6, 1.1, rock, None);
    let side = perp(f);
    // tail: from the waist down over the side of the rock to a fin
    let pts = [v3(p, 1.25), v3(p + side * 0.45 - f * 0.2, 1.05), v3(p + side * 0.85 + f * 0.1, 0.85), v3(p + side * 1.05 + f * 0.5, 0.95)];
    for (k, w) in pts.windows(2).enumerate() {
        mb.beam(w[0], w[1], 0.2 - 0.05 * k as f32, col);
    }
    let tip = pts[3];
    let (up, out) = (Vec3::Y * 0.35, Vec3::new(f.x, 0.0, f.y) * 0.3);
    mb.tri(tip, tip + up + out, tip + out * 1.6 - up * 0.2, shade(col, Vec3::new(side.x, 0.3, side.y)));
    mb.tri(tip, tip - up * 0.5 + out, tip + out * 1.6 - up * 0.2, shade(col, Vec3::new(side.x, -0.3, side.y)));
    // body, head and raised arms
    mb.frustum(p, 0.2, 0.24, 1.2, 1.7, 8, 0.0, col, None);
    mb.frustum(p, 0.06, 0.06, 1.7, 1.78, 6, 0.0, col, None);
    mb.frustum(p, 0.11, 0.13, 1.78, 1.94, 7, 0.0, col, None);
    mb.frustum(p, 0.13, 0.04, 1.94, 2.1, 7, 0.0, col, None);
    for k in [-1.0f32, 1.0] {
        mb.beam(v3(p + side * (k * 0.22), 1.64), v3(p + side * (k * 0.34) + f * 0.12, 2.15), 0.05, col);
    }
}

/// Steel organ pipes of different heights in a shallow arc.
fn organ(mb: &mut MeshBuilder, p: Vec2, f: Vec2, col: [u8; 3]) {
    let side = perp(f);
    obox(mb, p, side, 1.6, 0.5, 0.0, 0.35, GRANITE, None);
    let n = 9;
    for k in 0..n {
        let x = (k as f32 - (n - 1) as f32 * 0.5) * 0.34;
        let h = 2.2 + 3.4 * (1.0 - (x / 1.6).abs().powf(1.5)) + 0.4 * ((k * 7 % 3) as f32 - 1.0);
        let c = p + side * x - f * (x * x * 0.12);
        mb.frustum(c, 0.13, 0.13, 0.35, h, 8, 0.0, col, None);
        // the mouth of the pipe
        mb.frustum(c + f * 0.11, 0.04, 0.04, 0.9, 1.05, 4, 0.0, [40, 42, 50], None);
    }
}

/// An abstract carved stone: offset blocks, turned against each other.
fn carved_stone(mb: &mut MeshBuilder, p: Vec2, h: f32, col: [u8; 3]) {
    mb.frustum(p, 0.7, 0.6, 0.0, 0.5, 6, h, GRANITE, None);
    let mut y = 0.5;
    for k in 0..3 {
        let r = 0.55 - 0.1 * k as f32;
        let tall = 0.7 - 0.12 * k as f32;
        let c = p + dir(h * 9.0 + k as f32 * 2.0) * 0.12;
        mb.frustum(c, r, r * 0.8, y, y + tall, 5, h * 3.0 + k as f32 * 0.7, col, None);
        y += tall;
    }
}

/// A memorial that is a bust (OSM "popiersie" or memorial=bust).
pub fn is_bust(t: &Tags) -> bool {
    tag(t, "memorial") == "bust" || tag(t, "name").to_lowercase().contains("popiersie")
}

/// A bronze bust on a stone pillar.
pub fn bust(mb: &mut MeshBuilder, glow: &mut MeshBuilder, p: Vec2, h: f32) {
    let col = BRONZE;
    mb.frustum(p, 0.75, 0.75, 0.0, 0.25, 4, PI * 0.25 + h, GRANITE, None);
    mb.frustum(p, 0.36, 0.32, 0.25, 1.65, 4, PI * 0.25 + h, GRANITE, None);
    mb.frustum(p, 0.42, 0.42, 1.65, 1.75, 4, PI * 0.25 + h, GRANITE, None);
    mb.frustum(p, 0.34, 0.22, 1.75, 2.12, 8, h, col, None);
    mb.frustum(p, 0.08, 0.08, 2.12, 2.2, 6, 0.0, col, None);
    mb.frustum(p, 0.13, 0.14, 2.2, 2.4, 7, 0.0, col, None);
    mb.frustum(p, 0.14, 0.05, 2.4, 2.55, 7, 0.0, col, None);
    floodlight(glow, p, 2.6);
}

// ------------------------------------------------------------------ pond and trees

/// Swans on a park pond with an island, and a small swan house on the island.
pub fn pond(ch: &mut Chunks, a: &Area) -> usize {
    let t = &a.tags;
    let pondish = tag(t, "water") == "pond" || tag(t, "landuse") == "basin";
    let area = geom::signed_area(&a.outer).abs();
    if !pondish || area > 60000.0 || a.holes.is_empty() {
        return 0;
    }
    let mut count = 0;
    for hole in &a.holes {
        let ha = geom::signed_area(hole).abs();
        if !(30.0..3000.0).contains(&ha) {
            continue;
        }
        let c = geom::centroid(&geom::open_ring(hole));
        let face = dir(h01(c, 61) * TAU);
        swan_house(ch.at(c), c, face);
        let r = (ha / PI).sqrt();
        let on_water = |q: Vec2| geom::point_in_polygon(q, &a.outer) && !a.holes.iter().any(|h| geom::point_in_polygon(q, h));
        for k in 0..4 {
            let ang = h01(c, 62 + k) * TAU;
            let q = c + dir(ang) * (r + 3.0 + 5.0 * h01(c, 70 + k));
            if on_water(q) {
                swan(ch.at(q), q, dir(ang + PI * 0.5));
                count += 1;
            }
        }
        count += 1;
    }
    count
}

fn swan_house(mb: &mut MeshBuilder, p: Vec2, f: Vec2) {
    let s = perp(f);
    obox(mb, p, f, 1.3, 1.0, 0.1, 0.45, [140, 104, 76], None);
    obox(mb, p, f, 0.8, 0.6, 0.45, 1.35, [238, 234, 226], None);
    let roof = [168, 64, 52];
    for side in [-1.0f32, 1.0] {
        let e = s * (side * 0.8);
        mb.quad([v3(p - f * 0.95 + e, 1.3), v3(p + f * 0.95 + e, 1.3), v3(p + f * 0.95, 1.85), v3(p - f * 0.95, 1.85)], shade(roof, Vec3::new(e.x, 1.0, e.y)));
    }
    for end in [-1.0f32, 1.0] {
        let e = p + f * (end * 0.8);
        mb.tri(v3(e - s * 0.6, 1.35), v3(e + s * 0.6, 1.35), v3(e, 1.82), shade([238, 234, 226], Vec3::new(f.x * end, 0.0, f.y * end)));
    }
    // the opening, facing the water
    let door = p + f * 0.81;
    mb.quad([v3(door - s * 0.22, 0.45), v3(door + s * 0.22, 0.45), v3(door + s * 0.22, 0.95), v3(door - s * 0.22, 0.95)], [36, 30, 34]);
}

fn swan(mb: &mut MeshBuilder, p: Vec2, f: Vec2) {
    let white = [244, 244, 246];
    let y = 0.2;
    obox(mb, p, f, 0.42, 0.2, y, y + 0.24, white, None);
    mb.tri(v3(p - f * 0.42, y + 0.24), v3(p - f * 0.7, y + 0.36), v3(p - f * 0.42 + perp(f) * 0.01, y + 0.1), shade(white, Vec3::Y));
    let neck = [v3(p + f * 0.3, y + 0.2), v3(p + f * 0.36, y + 0.55), v3(p + f * 0.3, y + 0.8)];
    mb.beam(neck[0], neck[1], 0.05, white);
    mb.beam(neck[1], neck[2], 0.045, white);
    let head = neck[2];
    mb.beam(head, head + Vec3::new(f.x, 0.0, f.y) * 0.14 + Vec3::Y * 0.02, 0.05, white);
    mb.beam(head + Vec3::new(f.x, 0.0, f.y) * 0.12, head + Vec3::new(f.x, 0.0, f.y) * 0.26 - Vec3::Y * 0.03, 0.025, [236, 120, 40]);
}

/// A big old broadleaf tree (natural monuments, such as the maple in Park Książąt Pomorskich
/// that is the oldest tree in Koszalin): a thick trunk, spreading limbs and a broad crown.
pub fn old_tree(mb: &mut MeshBuilder, p: Vec2, h: f32) {
    let bark = [88, 70, 56];
    let height = 19.0 + h * 5.0;
    mb.frustum(p, 0.95, 0.6, 0.0, height * 0.32, 7, h, bark, None);
    let greens: [[u8; 3]; 3] = [[66, 108, 50], [58, 98, 46], [78, 118, 56]];
    let fork = v3(p, height * 0.3);
    for k in 0..5 {
        let a = h * 7.0 + k as f32 / 5.0 * TAU;
        let reach = 3.6 + 1.6 * geom::hash01(p.x + k as f32, p.y, 5);
        let tip = p + dir(a) * reach;
        let ty = height * (0.55 + 0.1 * geom::hash01(p.x, p.y + k as f32, 6));
        mb.beam(fork, v3(tip, ty), 0.28, bark);
        let r = 3.4 + 1.4 * geom::hash01(p.x - k as f32, p.y, 7);
        let col = greens[k % 3];
        crown(mb, tip, ty - 1.0, r, r * 1.3, col, h);
    }
    crown(mb, p, height * 0.62, 5.0, height * 0.4, greens[1], h);
}

/// A low-poly crown: a bowl below and a dome above (`seed`: the tree's, for its season colours).
fn crown(mb: &mut MeshBuilder, c: Vec2, y: f32, r: f32, h: f32, col: [u8; 3], seed: f32) {
    let start = mb.v.len();
    let mid = y + h * 0.4;
    mb.frustum(c, r * 0.45, r, y, mid, 7, c.x, col, None);
    mb.frustum(c, r, r * 0.35, mid, y + h * 0.85, 7, c.x, col, None);
    mb.frustum(c, r * 0.35, 0.0, y + h * 0.85, y + h, 7, c.x, col, None);
    disc(mb, c, r * 0.45, y, 7, shade(col, -Vec3::Y), crate::render::MAT_TINT);
    mb.mark_leaves(start, Crown::Broadleaf, seed);
}

// ------------------------------------------------------------------ Filharmonia Koszalińska

/// Builds the Filharmonia on its OSM footprint. Returns false for other buildings.
pub fn try_build(ch: &mut Chunks, a: &Area, walls_out: &mut Vec<(Vec2, Vec2)>, map: &mut Map2D) -> bool {
    let name = tag(&a.tags, "name");
    if !(name.contains("Filharmonia") && name.contains("Koszali")) {
        return false;
    }
    let Some((outer, holes, _)) = normalise(&a.outer, &a.holes) else { return false };
    let c = geom::centroid(&outer);
    for t in geom::triangulate(&outer, &holes) {
        map.tris.push((t, [110, 60, 120]));
    }
    let n = outer.len();
    for i in 0..n {
        map.outlines.push((outer[i], outer[(i + 1) % n]));
        walls_out.push((outer[i], outer[(i + 1) % n]));
    }
    let mut mb = MeshBuilder::new();
    let mut glow = MeshBuilder::new();
    filharmonia(&mut mb, &mut glow, &outer);
    ch.at(c).append(&mb);
    ch.glow_at(c).append(&glow);
    true
}

/// One wall with a facade pattern from `y0` to `y1` (plain if the edge is short).
fn wall(mb: &mut MeshBuilder, a: Vec2, b: Vec2, y0: f32, y1: f32, col: [u8; 3], f: Facade, floor_h: f32) {
    let len = a.distance(b);
    if len < 1e-3 {
        return;
    }
    let nr = out_normal(a, b);
    let c = shade(col, Vec3::new(nr.x, 0.0, nr.y));
    if len < 2.5 {
        mb.quad([v3(a, y0), v3(b, y0), v3(b, y1), v3(a, y1)], c);
        return;
    }
    let cell = f.cell();
    let u0 = (len % cell) * 0.5 + cell * 4.0 + f.offset(false);
    let vh = (y1 - y0) * 3.0 / floor_h;
    mb.quad_uv([v3(a, y0), v3(b, y0), v3(b, y1), v3(a, y1)], c, true, [[u0, 0.0], [u0 + len, 0.0], [u0 + len, vh], [u0, vh]]);
}

/// Vertical timber battens over a facet of the hall (bottom edge b0-b1, top edge t0-t1).
fn battens(mb: &mut MeshBuilder, b0: Vec3, b1: Vec3, t0: Vec3, t1: Vec3, centre: Vec3) {
    let mut nr = (b1 - b0).cross(t0 - b0).normalize_or_zero();
    if nr.dot((b0 + t1) * 0.5 - centre) < 0.0 {
        nr = -nr;
    }
    let n = ((b1 - b0).length() / 1.1) as usize;
    let col = shade(WOOD_DARK, nr);
    for i in 1..n {
        let u = i as f32 / n as f32;
        let (p, q) = (b0.lerp(b1, u) + nr * 0.05, t0.lerp(t1, u) + nr * 0.05);
        let w = (b1 - b0).normalize_or_zero() * 0.07;
        mb.quad([p - w, p + w, q + w, q - w], col);
    }
}

/// Triangle shaded by its own normal (the facets of the hall).
fn facet(mb: &mut MeshBuilder, a: Vec3, b: Vec3, c: Vec3, col: [u8; 3], centre: Vec3) {
    let mut nr = (b - a).cross(c - a).normalize_or_zero();
    if nr.dot((a + b + c) / 3.0 - centre) < 0.0 {
        nr = -nr;
    }
    mb.tri(a, b, c, shade(col, nr));
}

fn filharmonia(mb: &mut MeshBuilder, glow: &mut MeshBuilder, outer: &[Vec2]) {
    let (lo, hi) = geom::bounds(outer);
    // the back of house is the southern end (y grows to the south)
    let split = hi.y - ((hi.y - lo.y) * 0.3).clamp(12.0, 20.0);
    let back = clip(outer, -Vec2::Y, -split);
    let front = clip(outer, Vec2::Y, split);
    let on_split = |a: Vec2, b: Vec2| (a.y - split).abs() < 0.05 && (b.y - split).abs() < 0.05;
    let h_back = 4.0 * STOREY;
    let h = 4.0 * STOREY + 1.2;

    // ---- back of house: clinker panels, four storeys
    if back.len() >= 3 {
        let m = back.len();
        for i in 0..m {
            let (a, b) = (back[i], back[(i + 1) % m]);
            if on_split(a, b) {
                continue;
            }
            wall(mb, a, b, 0.0, h_back, CLINKER, Facade::Brick, STOREY);
            let nr = out_normal(a, b);
            mb.quad([v3(a, h_back), v3(b, h_back), v3(b, h_back + 0.6), v3(a, h_back + 0.6)], shade(CLINKER, Vec3::new(nr.x, 0.0, nr.y)));
        }
        for t in geom::triangulate(&back, &[]) {
            mb.tri(v3(t[0], h_back), v3(t[1], h_back), v3(t[2], h_back), shade([74, 76, 84], Vec3::Y));
        }
    }
    if front.len() < 3 {
        return;
    }

    // ---- the foyer: glass side walls, the zinc front leaning out over the entrance and the
    // zinc roof folded over it
    let ne = Vec2::new(1.0, -1.0).normalize();
    let m = front.len();
    let is_front = |i: usize| {
        let (a, b) = (front[i], front[(i + 1) % m]);
        !on_split(a, b) && out_normal(a, b).dot(ne) > 0.55
    };
    let (ground, tilt) = (4.6, 2.4);
    let lean = |y: f32| tilt * ((y - ground) / (h - ground)).clamp(0.0, 1.0);
    let mut longest: Option<(Vec2, Vec2)> = None;
    for i in 0..m {
        let (a, b) = (front[i], front[(i + 1) % m]);
        let nr = out_normal(a, b);
        if on_split(a, b) {
            // above the lower back of house
            mb.quad([v3(a, h_back), v3(b, h_back), v3(b, h), v3(a, h)], shade(ZINC, Vec3::new(nr.x, 0.0, nr.y)));
        } else if is_front(i) {
            wall(mb, a, b, 0.0, ground, FOYER_GLASS, Facade::Glass, 3.0);
            let t = nr * tilt;
            let shade_tilt = shade(ZINC, Vec3::new(nr.x, -tilt / (h - ground), nr.y));
            mb.quad([v3(a, ground), v3(b, ground), v3(b + t, h), v3(a + t, h)], shade_tilt);
            // standing seams of the zinc sheet
            let (len, d) = (a.distance(b), (b - a).normalize_or_zero());
            let seam = shade([190, 196, 204], Vec3::new(nr.x, 0.2, nr.y));
            for k in 1..(len / 1.4) as usize {
                let p = a + d * (k as f32 * 1.4) + nr * 0.04;
                mb.quad([v3(p - d * 0.04, ground), v3(p + d * 0.04, ground), v3(p + d * 0.04 + t, h), v3(p - d * 0.04 + t, h)], seam);
            }
            mb.quad([v3(a, h), v3(b, h), v3(b + t, h), v3(a + t, h)], shade(ZINC, Vec3::Y));
            mb.quad([v3(a + t, h), v3(b + t, h), v3(b + t, h + 0.8), v3(a + t, h + 0.8)], shade(ZINC_DARK, Vec3::new(nr.x, 0.0, nr.y)));
            // the soffit under the lean and the ends of the folded sheet
            let prev = (i + m - 1) % m;
            let next = (i + 1) % m;
            for (v, other, other_front) in [(a, prev, is_front(prev)), (b, next, is_front(next))] {
                if other_front {
                    // close the wedge between two leaning faces
                    let (oa, ob) = (front[other], front[(other + 1) % m]);
                    let t2 = out_normal(oa, ob) * tilt;
                    mb.tri(v3(v, ground), v3(v + t, h), v3(v + t2, h), shade_tilt);
                    mb.tri(v3(v, h), v3(v + t, h), v3(v + t2, h), shade(ZINC, Vec3::Y));
                    mb.quad([v3(v + t, h), v3(v + t2, h), v3(v + t2, h + 0.8), v3(v + t, h + 0.8)], shade(ZINC_DARK, Vec3::new(nr.x, 0.0, nr.y)));
                } else {
                    mb.tri(v3(v, ground), v3(v, h + 0.8), v3(v + t, h + 0.8), shade(ZINC_DARK, Vec3::new(perp(nr).x, 0.0, perp(nr).y)));
                }
            }
            if longest.is_none_or(|(la, lb)| la.distance(lb) < a.distance(b)) {
                // the sign keeps clear of a neighbouring front face, which can hide its end
                let (a2, b2) = (if is_front((i + m - 2) % m) || is_front(prev) { a + (b - a) * 0.15 } else { a }, if is_front((i + 2) % m) || is_front(next) { b - (b - a) * 0.15 } else { b });
                longest = Some((a2, b2));
            }
        } else {
            wall(mb, a, b, 0.0, h, FOYER_GLASS, Facade::Glass, 3.0);
            mb.quad([v3(a, h), v3(b, h), v3(b, h + 0.8), v3(a, h + 0.8)], shade(ZINC_DARK, Vec3::new(nr.x, 0.0, nr.y)));
            // the foyer's light spills onto the square at night
            let mid = (a + b) * 0.5 + nr * 3.0;
            let d = (b - a) * 0.5;
            glow.glow_fan(v3(mid, 0.4), Vec3::new(d.x, 0.0, d.y), Vec3::new(nr.x, 0.0, nr.y) * 4.0, [70, 58, 40], MAT_ADD);
        }
    }
    for t in geom::triangulate(&front, &[]) {
        mb.tri(v3(t[0], h), v3(t[1], h), v3(t[2], h), shade(ZINC, Vec3::Y));
    }

    // ---- the entrance under a canopy, and the name on the zinc front
    if let Some((a, b)) = longest {
        let nr = out_normal(a, b);
        let d = (b - a).normalize();
        let mid = (a + b) * 0.5;
        let half = (a.distance(b) * 0.3).min(7.0);
        obox(mb, mid + nr * 1.6, d, half, 1.6, 3.9, 4.15, ZINC_DARK, None);
        mb.quad_m([v3(mid - d * 2.0 + nr * 0.06, 0.3), v3(mid + d * 2.0 + nr * 0.06, 0.3), v3(mid + d * 2.0 + nr * 0.06, 3.0), v3(mid - d * 2.0 + nr * 0.06, 3.0)], [[255, 214, 150]; 4], MAT_GLOW);
        glow.glow_fan(v3(mid + nr * 2.5, 0.4), Vec3::new(d.x, 0.0, d.y) * (half + 1.0), Vec3::new(nr.x, 0.0, nr.y) * 3.5, [120, 96, 60], MAT_ADD);
        let y = 11.5;
        let off = lean(y + 0.6) + 0.12;
        lettering(mb, glow, a + nr * off, b + nr * off, y, 1.0, "FILHARMONIA KOSZALIŃSKA", SIGN);
    }

    // ---- the concert hall: a faceted body of natural wood. It stands over the foyer, rises
    // above the roof and breaks out through the glass of the west front, leaning over the square.
    let west = (0..m)
        .filter(|&i| !on_split(front[i], front[(i + 1) % m]))
        .max_by(|&i, &j| {
            let score = |k: usize| {
                let (a, b) = (front[k], front[(k + 1) % m]);
                -out_normal(a, b).x * a.distance(b)
            };
            score(i).total_cmp(&score(j))
        })
        .unwrap();
    let (wa, wb) = (front[west], front[(west + 1) % m]);
    let w_out = out_normal(wa, wb);
    let mut north = (wb - wa).normalize();
    if north.y > 0.0 {
        north = -north;
    }
    // where the west wall meets the back of house
    let o = wa + (wb - wa) * ((split - wa.y) / (wb.y - wa.y));
    let inward = -w_out;
    let (len, depth) = (28.0, 24.0);
    let corner = |along: f32, into: f32| o + north * along + inward * into;
    let mut hall = vec![corner(1.0, -2.0), corner(1.0, depth), corner(len, depth), corner(len, -2.0)];
    if geom::signed_area(&hall) < 0.0 {
        hall.reverse();
    }
    // keep 3 m inside the other walls (but not the west one or the back of house; notches in
    // the outline that face the hall are not walls it could cross)
    let hc0 = geom::centroid(&hall);
    for i in 0..m {
        let (a, b) = (front[i], front[(i + 1) % m]);
        let nr = out_normal(a, b);
        if i == west || on_split(a, b) || (hc0 - a).dot(nr) > 0.0 {
            continue;
        }
        hall = clip(&hall, nr, a.dot(nr) - 3.0);
    }
    if hall.len() < 3 {
        return;
    }
    // more vertices for folds: a midpoint on every edge
    let mut ring = Vec::new();
    for i in 0..hall.len() {
        let (a, b) = (hall[i], hall[(i + 1) % hall.len()]);
        ring.push(a);
        if a.distance(b) > 6.0 {
            ring.push((a + b) * 0.5);
        }
    }
    let hc = geom::centroid(&ring);
    let base_y = ground - 0.8;
    let (sy, ny) = (ring.iter().map(|p| p.y).fold(f32::MIN, f32::max), ring.iter().map(|p| p.y).fold(f32::MAX, f32::min));
    let top: Vec<Vec3> = ring
        .iter()
        .enumerate()
        .map(|(k, p)| {
            // higher over the stage (south), folded in and out, leaning out on the west
            let south = ((p.y - ny) / (sy - ny).max(1.0)).clamp(0.0, 1.0);
            let out_w = (*p - o).dot(inward) < 0.5;
            let fold = if k % 2 == 1 { 1.8 } else { -0.8 };
            let q = if out_w { *p - inward * (3.2 + 1.2 * (k % 2) as f32) } else { *p + (*p - hc).normalize_or_zero() * fold };
            v3(q, h + 1.4 + 5.0 * south + if k % 2 == 1 { 1.2 } else { 0.0 })
        })
        .collect();
    let base: Vec<Vec3> = ring.iter().map(|p| v3(*p, base_y)).collect();
    let centre = v3(hc, (base_y + h + 4.0) * 0.5);
    let r = ring.len();
    for k in 0..r {
        let j = (k + 1) % r;
        let col = if k % 2 == 0 { WOOD } else { [WOOD[0] - 14, WOOD[1] - 10, WOOD[2] - 6] };
        facet(mb, base[k], base[j], top[j], col, centre);
        facet(mb, base[k], top[j], top[k], col, centre);
        battens(mb, base[k], base[j], top[k], top[j], centre);
    }
    // the hall's roof is zinc like the rest; its underside over the square is dark wood
    let apex = v3(hc, top.iter().map(|p| p.y).sum::<f32>() / r as f32 + 0.8);
    for k in 0..r {
        let j = (k + 1) % r;
        facet(mb, top[k], top[j], apex, ZINC, v3(hc, 0.0));
    }
    for t in geom::triangulate(&ring, &[]) {
        mb.tri(v3(t[0], base_y), v3(t[1], base_y), v3(t[2], base_y), shade(WOOD_DARK, -Vec3::Y));
    }
    // floodlights on the wooden prow over the square
    let prow = o + north * (len * 0.5) - inward * 1.5;
    glow.glow_fan(v3(prow - inward * 1.5, h * 0.75), Vec3::new(north.x, 0.0, north.y) * 12.0, Vec3::Y * 7.0, [90, 56, 30], MAT_ADD);
    glow.glow_fan(v3(prow - inward * 4.0, 0.4), Vec3::new(north.x, 0.0, north.y) * 12.0, Vec3::new(w_out.x, 0.0, w_out.y) * 4.0, [60, 44, 28], MAT_ADD);
}
