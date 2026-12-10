//! Hand-modelled landmarks, built on top of their real OSM footprints and placed from
//! documented facts:
//!
//! * Cathedral of the Immaculate Conception (1300-1333): three-nave brick-Gothic basilica
//!   with a long polygonal chancel, stepped buttresses, a hexagonal stair turret and a small
//!   ridge turret; 56 m west tower of four storeys with a clock (1754), a tent roof, a
//!   hexagonal gallery, a lantern and an onion-shaped helm.
//! * Town hall (1958-1962, W. and M. Michałowski): modernist block with a projecting
//!   staircase bay (ryzalit) carrying a clock, topped by a small open pavilion (glorieta)
//!   and a flagpole.
//! * St Gertrude's chapel (1383): octagonal brick chapel with stepped corner buttresses,
//!   an octagonal drum and an eight-sided pointed helm with a spire.
//! * Observation tower on Góra Chełmska (1888, 31.5 m).
//! * Amfiteatr im. I. J. Paderewskiego (1973, M. Czerner and A. Katzer; rebuilt 2019-2021 by
//!   J. Bułat): the audience roof by prof. Jan Filipkowski (c. 1975) is a cable roof spanning
//!   between two inclined edge arches, each held by eight tie-rods to anchor blocks, with pylons on
//!   the perimeter, clad in trapezoidal sheet painted white underneath. Under it, a raked bowl of
//!   4107 seats in seven sectors with aisles on both sides, a cross-walkway with the director's
//!   platforms and a closing wall on the crown. The separate new stage roof (about 12 m over the
//!   stage) hangs on cables between three arched steel-tube ribs springing from two foundation
//!   blocks; under it the stage and the fully glazed backstage building.
//! * Other churches (e.g. the Gothic brick church in Jamno with its west tower) get a
//!   generic Gothic church with a tower at the west end.

use crate::buildings::{facade_walls, normalise, out_normal};
use crate::geom;
use crate::osm::{Area, MapData};
use crate::render::{shade, v3, Facade, MeshBuilder, MAT_ADD, MAT_GLOW};
use crate::world::{perp, Chunks, Map2D};
use macroquad::math::{Vec2, Vec3};

const CATHEDRAL_BRICK: [u8; 3] = [158, 68, 50];
const ROOF_TILE: [u8; 3] = [118, 50, 42];
const HELM: [u8; 3] = [64, 92, 86];
const GOLD: [u8; 3] = [236, 196, 96];
const CLOCK: [u8; 3] = [255, 240, 205];

#[derive(Clone, Copy, PartialEq, Debug)]
enum Kind {
    Cathedral,
    TownHall,
    Gertrude,
    ObservationTower,
    Amphitheatre,
    AmphitheatreStage,
    Church { orthodox: bool, brick: bool, tower: bool },
}

/// Facts about the map that some landmarks need beyond their own footprint.
pub struct Hints {
    /// the village of Jamno (its churches are historic brick Gothic)
    jamno: Option<Vec2>,
    /// footprints of the amphitheatre's audience roof and of the separate stage roof next to it
    amph_roof: Option<Vec<Vec2>>,
    amph_stage: Option<Vec<Vec2>>,
    /// Park Książąt Pomorskich, which keeps mostly its old broadleaf trees
    pub park: crate::park::Park,
}

impl Hints {
    pub fn find(data: &MapData) -> Hints {
        let jamno = data
            .points
            .iter()
            .find(|p| p.tags.get("name").is_some_and(|n| n == "Jamno") && p.tags.contains_key("place"))
            .map(|p| p.pos);
        let is_roof = |a: &Area| a.tags.get("building").is_some_and(|s| s == "roof");
        let is_amph = |a: &Area| is_roof(a) && a.tags.get("name").is_some_and(|n| n.contains("Amfiteatr"));
        let amph = data.areas.iter().find(|a| is_amph(a));
        // the stage roof is an unnamed building=roof (Piastowska 7) overlapping the audience roof's stage edge
        let amph_stage = amph.and_then(|am| {
            let c = geom::centroid(&geom::open_ring(&am.outer));
            data.areas
                .iter()
                .filter(|a| is_roof(a) && !is_amph(a))
                .map(|a| (a, geom::centroid(&geom::open_ring(&a.outer)).distance(c)))
                .filter(|(_, d)| *d < 70.0)
                .min_by(|x, y| x.1.total_cmp(&y.1))
                .map(|(a, _)| a.outer.clone())
        });
        Hints { jamno, amph_roof: amph.map(|a| a.outer.clone()), amph_stage, park: crate::park::Park::find(data) }
    }
}

fn identify(a: &Area, hints: &Hints) -> Option<Kind> {
    let t = &a.tags;
    let name = t.get("name").map(|s| s.as_str()).unwrap_or("");
    let b = t.get("building").map(|s| s.as_str()).unwrap_or("");
    let church = matches!(b, "church" | "cathedral" | "chapel");
    if church && name.contains("Katedra") && name.contains("Niepokalanego") {
        return Some(Kind::Cathedral);
    }
    if t.get("amenity").is_some_and(|s| s == "townhall") && name.contains("Urząd Miejski w Koszalinie") {
        return Some(Kind::TownHall);
    }
    if name.contains("Gertrudy") {
        return Some(Kind::Gertrude);
    }
    if t.get("man_made").is_some_and(|s| s == "tower") && t.get("tower:type").is_some_and(|s| s == "observation") {
        return Some(Kind::ObservationTower);
    }
    if name.contains("Amfiteatr") && b == "roof" {
        return Some(Kind::Amphitheatre);
    }
    if hints.amph_stage.as_ref().is_some_and(|s| *s == a.outer) {
        return Some(Kind::AmphitheatreStage);
    }
    if church {
        let c = geom::centroid(&a.outer);
        let in_jamno = hints.jamno.is_some_and(|j| j.distance(c) < 1500.0);
        let historic = t.contains_key("historic") || t.contains_key("heritage") || in_jamno;
        let small = geom::signed_area(&a.outer).abs() < 160.0 || b == "chapel";
        return Some(Kind::Church { orthodox: name.contains("Sobór") || name.contains("prawosław"), brick: historic, tower: !small });
    }
    None
}

/// Builds the landmark for this area if it is one. Returns false for ordinary buildings.
pub fn try_build(ch: &mut Chunks, a: &Area, walls_out: &mut Vec<(Vec2, Vec2)>, map: &mut Map2D, hints: &Hints) -> bool {
    let Some(kind) = identify(a, hints) else { return false };
    let Some((outer, holes, _area)) = normalise(&a.outer, &a.holes) else { return false };
    let c = geom::centroid(&outer);
    for t in geom::triangulate(&outer, &holes) {
        map.tris.push((t, [110, 60, 120]));
    }
    let n = outer.len();
    for i in 0..n {
        let (p, q) = (outer[i], outer[(i + 1) % n]);
        map.outlines.push((p, q));
        // the amphitheatre is open under its roofs: its seating and stage add their own walls
        if !matches!(kind, Kind::Amphitheatre | Kind::AmphitheatreStage) {
            walls_out.push((p, q));
        }
    }
    let tag_h = a.tags.get("height").and_then(|s| crate::world::parse_num(s));
    let mut mb = MeshBuilder::new();
    let mut glow = MeshBuilder::new();
    let other = |f: &Option<Vec<Vec2>>| f.as_ref().and_then(|r| normalise(r, &[])).map(|(o, _, _)| o);
    match kind {
        Kind::Cathedral => cathedral(&mut mb, &mut glow, &outer),
        Kind::TownHall => town_hall(&mut mb, &mut glow, &outer, &holes, tag_h),
        Kind::Gertrude => gertrude(&mut mb, &outer),
        Kind::ObservationTower => observation_tower(&mut mb, &mut glow, &outer, tag_h.unwrap_or(31.5)),
        Kind::Amphitheatre => amphitheatre(&mut mb, walls_out, &outer, other(&hints.amph_stage).as_deref()),
        Kind::AmphitheatreStage => amphitheatre_stage(&mut mb, walls_out, &outer, other(&hints.amph_roof).as_deref()),
        Kind::Church { orthodox, brick, tower } => church(&mut mb, &mut glow, &outer, tag_h, orthodox, brick, tower),
    }
    ch.at(c).append(&mb);
    if !glow.i.is_empty() {
        ch.glow_at(c).append(&glow);
    }
    true
}

// ------------------------------------------------------------------ helpers

/// Local frame of a footprint: centre, unit axis pointing east-ish, half length, half width.
pub(crate) struct Frame {
    pub c: Vec2,
    pub e: Vec2,
    pub s: Vec2,
    pub hl: f32,
    pub hw: f32,
}

impl Frame {
    pub fn of(outer: &[Vec2]) -> Frame {
        let (oc, ou, oa, ob) = geom::min_area_obb(outer);
        let e = if ou.x >= 0.0 { ou } else { -ou };
        Frame { c: oc, e, s: perp(e), hl: oa, hw: ob }
    }
    pub fn p(&self, x: f32, y: f32) -> Vec2 {
        self.c + self.e * x + self.s * y
    }
    fn rot(&self) -> f32 {
        self.e.y.atan2(self.e.x)
    }
}

/// Oriented box: centre `c`, axis `ax` (unit), half sizes along/across.
pub(crate) fn obox(mb: &mut MeshBuilder, c: Vec2, ax: Vec2, hl: f32, hw: f32, y0: f32, y1: f32, col: [u8; 3], facade: Option<Facade>) {
    let s = perp(ax);
    let mut ring = vec![c - ax * hl - s * hw, c + ax * hl - s * hw, c + ax * hl + s * hw, c - ax * hl + s * hw];
    if geom::signed_area(&ring) < 0.0 {
        ring.reverse();
    }
    match facade {
        Some(f) => facade_walls(mb, &ring, y0, y1, col, f, true, 3.0, &|_, _| false),
        None => {
            for i in 0..4 {
                let (a, b) = (ring[i], ring[(i + 1) % 4]);
                let n = out_normal(a, b);
                mb.quad([v3(a, y0), v3(b, y0), v3(b, y1), v3(a, y1)], shade(col, Vec3::new(n.x, 0.0, n.y)));
            }
        }
    }
    let tc = shade(col, Vec3::Y);
    mb.quad([v3(ring[0], y1), v3(ring[1], y1), v3(ring[2], y1), v3(ring[3], y1)], tc);
}

/// Gable roof over a box in a frame: ridge along `e`.
fn gable(mb: &mut MeshBuilder, f: &Frame, x0: f32, x1: f32, hw: f32, y: f32, rise: f32, roof: [u8; 3], wall: [u8; 3], ends: (bool, bool)) {
    let o = 0.3;
    let a0 = v3(f.p(x0 - o * 0.3, -hw - o), y - 0.2);
    let a1 = v3(f.p(x1 + o * 0.3, -hw - o), y - 0.2);
    let b0 = v3(f.p(x0 - o * 0.3, hw + o), y - 0.2);
    let b1 = v3(f.p(x1 + o * 0.3, hw + o), y - 0.2);
    let r0 = v3(f.p(x0 - o * 0.3, 0.0), y + rise);
    let r1 = v3(f.p(x1 + o * 0.3, 0.0), y + rise);
    for p in [[a0, a1, r1, r0], [b0, b1, r1, r0]] {
        let n = (p[1] - p[0]).cross(p[3] - p[0]).normalize_or_zero();
        mb.quad(p, shade(roof, if n.y < 0.0 { -n } else { n }));
    }
    for (x, on, sgn) in [(x0, ends.0, -1.0f32), (x1, ends.1, 1.0)] {
        if on {
            let n = f.e * sgn;
            mb.tri(v3(f.p(x, -hw), y), v3(f.p(x, hw), y), v3(f.p(x, 0.0), y + rise - 0.2), shade(wall, Vec3::new(n.x, 0.0, n.y)));
        }
    }
}

/// A flat disc (clock face etc.) in the plane spanned by `ax`, `ay`.
fn disc(mb: &mut MeshBuilder, c: Vec3, ax: Vec3, ay: Vec3, col: [u8; 3], mat: u8) {
    let n = 16u32;
    let base = mb.vert_m(c, col, mat, [0.0, -1.0]);
    for k in 0..n {
        let a = k as f32 / n as f32 * std::f32::consts::TAU;
        mb.vert_m(c + ax * a.cos() + ay * a.sin(), col, mat, [0.0, -1.0]);
    }
    for k in 0..n {
        mb.i.extend_from_slice(&[base, base + 1 + k, base + 1 + (k + 1) % n]);
    }
}

/// Glowing clock face with hands on a wall facing `nrm` (unit, horizontal).
fn clock(mb: &mut MeshBuilder, glow: &mut MeshBuilder, c: Vec3, nrm: Vec3, r: f32) {
    let side = Vec3::new(-nrm.z, 0.0, nrm.x);
    disc(mb, c + nrm * 0.06, side * (r + 0.12), Vec3::Y * (r + 0.12), [40, 36, 30], 0);
    disc(mb, c + nrm * 0.1, side * r, Vec3::Y * r, CLOCK, MAT_GLOW);
    mb.beam(c + nrm * 0.16, c + nrm * 0.16 + Vec3::Y * r * 0.8, r * 0.05, [30, 26, 24]);
    mb.beam(c + nrm * 0.16, c + nrm * 0.16 + side * r * 0.55, r * 0.06, [30, 26, 24]);
    glow.glow_fan(c + nrm * 0.25, side * r * 2.2, Vec3::Y * r * 2.2, [90, 80, 60], MAT_ADD);
}

/// Onion helm from a radius profile [(y, r)].
fn onion(mb: &mut MeshBuilder, c: Vec2, profile: &[(f32, f32)], n: usize, rot: f32, col: [u8; 3]) {
    for w in profile.windows(2) {
        mb.frustum(c, w[0].1, w[1].1, w[0].0, w[1].0, n, rot, col, None);
    }
}

fn cross(mb: &mut MeshBuilder, base: Vec3, h: f32, along: Vec3, col: [u8; 3]) {
    mb.beam(base, base + Vec3::Y * h, 0.07, col);
    let arm = base + Vec3::Y * (h * 0.72);
    mb.beam(arm - along * (h * 0.28), arm + along * (h * 0.28), 0.06, col);
}

// ------------------------------------------------------------------ cathedral

fn cathedral(mb: &mut MeshBuilder, glow: &mut MeshBuilder, outer: &[Vec2]) {
    let f = Frame::of(outer);
    let brick = CATHEDRAL_BRICK;
    let tw = (f.hw * 2.0 * 0.6).clamp(8.0, 12.0); // tower side
    let x_tower = -f.hl + tw * 0.5;
    let xa = -f.hl + tw; // nave start (east face of the tower)
    let total = 2.0 * f.hl - tw;
    let lc = total * 0.32; // chancel length
    let xb = f.hl - lc;
    let wn = f.hw * 0.42; // half width of the central nave
    let xe = f.hl - wn * 0.707; // where the apse begins
    let h_aisle = 12.0;
    let h_nave = 21.0;
    let gothic = Some(Facade::Gothic);

    // aisles (full width) and clerestory of the central nave
    obox(mb, f.p((xa + xb) * 0.5, 0.0), f.e, (xb - xa) * 0.5, f.hw, 0.0, h_aisle, brick, gothic);
    obox(mb, f.p((xa + xb) * 0.5, 0.0), f.e, (xb - xa) * 0.5, wn, h_aisle, h_nave, brick, gothic);
    // lean-to roofs of the aisles
    for sgn in [-1.0f32, 1.0] {
        let p = [v3(f.p(xa, sgn * (f.hw + 0.3)), h_aisle - 0.1), v3(f.p(xb, sgn * (f.hw + 0.3)), h_aisle - 0.1), v3(f.p(xb, sgn * wn), h_aisle + 3.0), v3(f.p(xa, sgn * wn), h_aisle + 3.0)];
        let n = (p[1] - p[0]).cross(p[3] - p[0]).normalize_or_zero();
        mb.quad(p, shade(ROOF_TILE, if n.y < 0.0 { -n } else { n }));
    }
    // chancel with a three-sided apse
    let apse: Vec<Vec2> = [(-90.0f32), -45.0, 45.0, 90.0].iter().map(|d| {
        let a = d.to_radians();
        f.p(xe + a.cos() * wn, a.sin() * wn)
    }).collect();
    let mut ring = vec![f.p(xb, -wn)];
    ring.extend(apse.iter().copied());
    ring.push(f.p(xb, wn));
    if geom::signed_area(&ring) < 0.0 {
        ring.reverse();
    }
    facade_walls(mb, &ring, 0.0, h_nave, brick, Facade::Gothic, true, 3.0, &|_, _| false);
    // nave + chancel roof, hipped over the apse
    let rise = wn * 1.9;
    gable(mb, &f, xa, xe, wn, h_nave, rise, ROOF_TILE, brick, (true, false));
    let ridge_end = v3(f.p(xe + 0.1, 0.0), h_nave + rise);
    for w in apse.windows(2) {
        let (a, b) = (v3(w[0] + (w[0] - f.p(xe, 0.0)).normalize_or_zero() * 0.3, h_nave - 0.2), v3(w[1] + (w[1] - f.p(xe, 0.0)).normalize_or_zero() * 0.3, h_nave - 0.2));
        let n = (b - a).cross(ridge_end - a).normalize_or_zero();
        mb.tri(a, b, ridge_end, shade(ROOF_TILE, if n.y < 0.0 { -n } else { n }));
    }
    // stepped buttresses along the aisles and around the chancel
    let mut x = xa + 3.0;
    while x < xb - 1.0 {
        for sgn in [-1.0f32, 1.0] {
            obox(mb, f.p(x, sgn * (f.hw + 0.6)), f.e, 0.45, 0.6, 0.0, 8.5, brick, None);
            obox(mb, f.p(x, sgn * (f.hw + 0.35)), f.e, 0.4, 0.35, 8.5, 11.0, brick, None);
        }
        x += 5.4;
    }
    for p in &apse {
        let d = (*p - f.p(xe, 0.0)).normalize_or_zero();
        obox(mb, *p + d * 0.7, d, 0.7, 0.45, 0.0, 15.0, brick, None);
        obox(mb, *p + d * 0.4, d, 0.4, 0.4, 15.0, 18.5, brick, None);
    }
    // hexagonal stair turret on the north side
    let st = f.p(xa + 2.2, -(f.hw + 1.3));
    mb.frustum(st, 1.5, 1.5, 0.0, h_nave + 3.0, 6, 0.0, brick, Some(Facade::Brick.offset(false)));
    mb.frustum(st, 1.7, 0.0, h_nave + 3.0, h_nave + 6.5, 6, 0.0, ROOF_TILE, None);
    // ridge turret (sygnaturka)
    let sx = f.p((xa + xe) * 0.5, 0.0);
    let ry = h_nave + rise;
    mb.frustum(sx, 0.9, 0.9, ry - 1.5, ry + 2.2, 4, f.rot() + std::f32::consts::FRAC_PI_4, [70, 64, 70], None);
    mb.frustum(sx, 1.0, 0.0, ry + 2.2, ry + 6.5, 4, f.rot() + std::f32::consts::FRAC_PI_4, HELM, None);

    // west tower: four storeys to 36 m, tent roof, hexagonal gallery, lantern, onion helm; 56 m in total
    let tc = f.p(x_tower, 0.0);
    let th = 36.0;
    obox(mb, tc, f.e, tw * 0.5, tw * 0.5, 0.0, th, brick, gothic);
    // storey bands
    for k in 1..4 {
        let y = k as f32 * 9.0;
        obox(mb, tc, f.e, tw * 0.5 + 0.12, tw * 0.5 + 0.12, y - 0.25, y + 0.1, [190, 150, 120], None);
    }
    let rot45 = f.rot() + std::f32::consts::FRAC_PI_4;
    let r_sq = tw * 0.5 * std::f32::consts::SQRT_2;
    mb.frustum(tc, r_sq + 0.3, tw * 0.3, th, 42.0, 4, rot45, ROOF_TILE, None);
    // hexagonal gallery with a railing
    mb.frustum(tc, tw * 0.33, tw * 0.33, 42.0, 42.3, 6, 0.0, [150, 140, 130], None);
    for k in 0..6 {
        let a = k as f32 / 6.0 * std::f32::consts::TAU;
        let p = tc + Vec2::new(a.cos(), a.sin()) * tw * 0.33;
        mb.beam(v3(p, 42.3), v3(p, 43.4), 0.06, [60, 56, 60]);
    }
    mb.frustum(tc, tw * 0.335, tw * 0.335, 43.3, 43.45, 6, 0.0, [60, 56, 60], None);
    // lantern (glowing openings) and onion helm
    mb.frustum(tc, tw * 0.2, tw * 0.2, 42.3, 46.5, 6, 0.0, [80, 84, 80], Some(Facade::Gothic.offset(false)));
    let r = tw * 0.2;
    onion(mb, tc, &[(46.5, r), (47.2, r * 1.35), (48.3, r * 1.5), (49.3, r * 1.2), (50.3, r * 0.5), (51.3, r * 0.15), (51.8, 0.08)], 12, 0.0, HELM);
    cross(mb, v3(tc, 51.8), 4.2, Vec3::new(f.s.x, 0.0, f.s.y), GOLD);
    // clock faces (1754) high on the tower, one per side
    for (dir, nrm) in [(f.e, f.e), (-f.e, -f.e), (f.s, f.s), (-f.s, -f.s)] {
        let p = tc + dir * (tw * 0.5);
        clock(mb, glow, v3(p, 31.0), Vec3::new(nrm.x, 0.0, nrm.y), 1.4);
    }
    // warm floodlights on the west front and tower
    glow.glow_fan(v3(f.p(-f.hl - 0.2, 0.0), 14.0), Vec3::new(f.s.x, 0.0, f.s.y) * 9.0, Vec3::Y * 16.0, [60, 34, 20], MAT_ADD);
}

// ------------------------------------------------------------------ town hall

fn town_hall(mb: &mut MeshBuilder, glow: &mut MeshBuilder, outer: &[Vec2], holes: &[Vec<Vec2>], tag_h: Option<f32>) {
    let wall = [236, 232, 222];
    let h = tag_h.unwrap_or(15.0);
    facade_walls(mb, outer, 0.0, h, wall, Facade::Modernist, true, 3.6, &|_, _| false);
    for hole in holes {
        facade_walls(mb, hole, 0.0, h, wall, Facade::Modernist, true, 3.6, &|_, _| false);
    }
    for t in geom::triangulate(outer, holes) {
        mb.tri(v3(t[0], h), v3(t[1], h), v3(t[2], h), shade([96, 92, 104], Vec3::Y));
    }
    let n = outer.len();
    for i in 0..n {
        let (a, b) = (outer[i], outer[(i + 1) % n]);
        let nr = out_normal(a, b);
        mb.quad([v3(a, h), v3(b, h), v3(b, h + 0.7), v3(a, h + 0.7)], shade([220, 214, 206], Vec3::new(nr.x, 0.0, nr.y)));
    }
    // the projecting staircase bay faces the market square (south: +z)
    let (mut best, mut score) = (0, f32::MIN);
    for i in 0..n {
        let (a, b) = (outer[i], outer[(i + 1) % n]);
        let s = a.distance(b) * out_normal(a, b).y;
        if s > score {
            score = s;
            best = i;
        }
    }
    let (a, b) = (outer[best], outer[(best + 1) % n]);
    let along = (b - a).normalize_or_zero();
    let nrm = out_normal(a, b);
    let mid = (a + b) * 0.5;
    let (bay_w, bay_d) = (3.6, 2.6);
    let top = h + 4.5;
    let bc = mid + nrm * (bay_d * 0.5 - 0.2);
    obox(mb, bc, along, bay_w, bay_d * 0.5, 0.0, top, [228, 224, 216], Some(Facade::Glass));
    // clock in a metal frame on the upper part of the bay
    let face = mid + nrm * (bay_d - 0.2);
    let n3 = Vec3::new(nrm.x, 0.0, nrm.y);
    let s3 = Vec3::new(along.x, 0.0, along.y);
    let cc = v3(face, top - 2.1) + n3 * 0.05;
    obox(mb, face, along, 2.0, 0.08, top - 4.1, top - 0.1, [52, 54, 64], None);
    for (p, q) in [(cc - s3 * 1.9 - Vec3::Y * 1.9, cc + s3 * 1.9 - Vec3::Y * 1.9), (cc - s3 * 1.9 + Vec3::Y * 1.9, cc + s3 * 1.9 + Vec3::Y * 1.9)] {
        mb.beam(p + n3 * 0.1, q + n3 * 0.1, 0.08, [150, 150, 160]);
    }
    clock(mb, glow, cc + n3 * 0.1, n3, 1.2);
    // glorieta: open pavilion on the bay, with a flagpole
    let gc = bc;
    let g = 1.5;
    for (sx, sy) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
        let p = gc + along * (g * sx) + nrm * (g * 0.8 * sy);
        mb.beam(v3(p, top), v3(p, top + 2.6), 0.09, [210, 210, 214]);
    }
    obox(mb, gc, along, g + 0.3, g * 0.8 + 0.3, top + 2.6, top + 2.85, [200, 200, 206], None);
    let pole_top = top + 9.0;
    mb.beam(v3(gc, top + 2.85), v3(gc, pole_top), 0.06, [200, 200, 210]);
    // flag: white over red
    let fl = v3(gc, pole_top - 0.2);
    let fw = s3 * 2.2;
    mb.quad_m([fl, fl + fw, fl + fw - Vec3::Y * 0.7, fl - Vec3::Y * 0.7], [[240, 240, 240]; 4], 0);
    mb.quad_m([fl - Vec3::Y * 0.7, fl + fw - Vec3::Y * 0.7, fl + fw - Vec3::Y * 1.4, fl - Vec3::Y * 1.4], [[210, 30, 50]; 4], 0);
    // facade floodlight
    glow.glow_fan(v3(face + nrm * 0.4, h * 0.5), s3 * 6.0, Vec3::Y * (h * 0.6), [30, 26, 40], MAT_ADD);
}

// ------------------------------------------------------------------ St Gertrude's chapel

fn gertrude(mb: &mut MeshBuilder, outer: &[Vec2]) {
    let c = geom::centroid(outer);
    let r = outer.iter().map(|p| p.distance(c)).sum::<f32>() / outer.len() as f32;
    let h = 8.5;
    let brick = [150, 64, 46];
    facade_walls(mb, outer, 0.0, h, brick, Facade::Gothic, true, 3.0, &|_, _| false);
    // eight stepped buttresses at the corners
    let rot = (outer[0] - c).y.atan2((outer[0] - c).x);
    for k in 0..8 {
        let a = rot + k as f32 / 8.0 * std::f32::consts::TAU;
        let d = Vec2::new(a.cos(), a.sin());
        let p = c + d * r;
        obox(mb, p + d * 0.55, d, 0.55, 0.38, 0.0, 5.2, brick, None);
        obox(mb, p + d * 0.3, d, 0.3, 0.38, 5.2, 7.4, brick, None);
    }
    // low roof to an octagonal drum, then an eight-sided pointed helm with a spire
    let rd = r * 0.55;
    mb.frustum(c, r + 0.35, rd, h - 0.1, h + 2.2, 8, rot, ROOF_TILE, None);
    mb.frustum(c, rd, rd, h + 2.2, h + 4.6, 8, rot, brick, Some(Facade::Brick.offset(false)));
    mb.frustum(c, rd + 0.3, 0.0, h + 4.6, h + 4.6 + r * 2.6, 8, rot, [92, 50, 46], None);
    let tip = h + 4.6 + r * 2.6;
    cross(mb, v3(c, tip - 0.3), 2.2, Vec3::X, GOLD);
}

// ------------------------------------------------------------------ observation tower

fn observation_tower(mb: &mut MeshBuilder, glow: &mut MeshBuilder, outer: &[Vec2], h: f32) {
    let c = geom::centroid(outer);
    let r = outer.iter().map(|p| p.distance(c)).sum::<f32>() / outer.len() as f32;
    let body = h * 0.86;
    let stone = [176, 132, 108];
    facade_walls(mb, outer, 0.0, body, stone, Facade::Brick, true, 4.5, &|_, _| false);
    // corbelled crown with battlements
    mb.frustum(c, r, r + 0.4, body, body + 0.6, 16, 0.0, stone, None);
    for k in 0..12 {
        let a = k as f32 / 12.0 * std::f32::consts::TAU;
        let d = Vec2::new(a.cos(), a.sin());
        obox(mb, c + d * (r + 0.2), perp(d), 0.45, 0.2, body + 0.6, body + 1.6, stone, None);
    }
    // glazed lookout and roof
    mb.frustum(c, r * 0.6, r * 0.6, body + 0.6, h - 1.2, 10, 0.0, [80, 80, 96], Some(Facade::Glass.offset(false)));
    mb.frustum(c, r * 0.75, 0.0, h - 1.2, h, 10, 0.0, [80, 70, 84], None);
    glow.glow_fan(v3(c, body + 2.0), Vec3::X * (r * 2.5), Vec3::Y * 3.0, [60, 30, 70], MAT_ADD);
    glow.glow_fan(v3(c, body + 2.0), Vec3::Z * (r * 2.5), Vec3::Y * 3.0, [60, 30, 70], MAT_ADD);
}

// ------------------------------------------------------------------ amphitheatre

const AMPH_CONCRETE: [u8; 3] = [178, 174, 168];
const AMPH_STEP: [u8; 3] = [198, 194, 186];
const AMPH_SEAT: [[u8; 3]; 2] = [[44, 84, 156], [36, 70, 134]];
const AMPH_STEEL: [u8; 3] = [214, 218, 224];
const AMPH_CABLE: [u8; 3] = [70, 72, 80];
const AMPH_SHEET: [[u8; 3]; 2] = [[198, 202, 208], [184, 188, 196]];
const AMPH_UNDER: [u8; 3] = [250, 250, 246];

/// Splits a closed ring at vertices `i` and `j` into the two chains that run from `ring[i]` to `ring[j]`.
fn split_ring(ring: &[Vec2], i: usize, j: usize) -> (Vec<Vec2>, Vec<Vec2>) {
    let n = ring.len();
    let walk = |step: usize| {
        let mut c = vec![ring[i]];
        let mut k = i;
        while k != j {
            k = (k + step) % n;
            c.push(ring[k]);
        }
        c
    };
    (walk(1), walk(n - 1))
}

/// Point of a chain at parameter `t` of the axis from `a` along `u` (length `len`), found by projection.
fn chain_at(chain: &[Vec2], a: Vec2, u: Vec2, len: f32, t: f32) -> Vec2 {
    let target = t * len;
    for w in chain.windows(2) {
        let (p0, p1) = ((w[0] - a).dot(u), (w[1] - a).dot(u));
        if (p0 - target) * (p1 - target) <= 0.0 {
            let f = if (p1 - p0).abs() < 1e-4 { 0.0 } else { (target - p0) / (p1 - p0) };
            return w[0].lerp(w[1], f);
        }
    }
    if t < 0.5 { chain[0] } else { chain[chain.len() - 1] }
}

fn ring_dist(p: Vec2, ring: &[Vec2]) -> f32 {
    let n = ring.len();
    (0..n).map(|i| p.distance(geom::closest_point_on_segment(p, ring[i], ring[(i + 1) % n]).0)).fold(f32::MAX, f32::min)
}

/// Collision walls around an oriented box (see `obox`).
pub(crate) fn obox_walls(walls_out: &mut Vec<(Vec2, Vec2)>, c: Vec2, ax: Vec2, hl: f32, hw: f32) {
    let s = perp(ax);
    let r = [c - ax * hl - s * hw, c + ax * hl - s * hw, c + ax * hl + s * hw, c - ax * hl + s * hw];
    for i in 0..4 {
        walls_out.push((r[i], r[(i + 1) % 4]));
    }
}

/// A cable roof hung between two edge arches (`back` and `front`, both running from `a` to the
/// far tip along `u`). The arches rise from `h_end` at the tips to their crowns; the cables
/// between them sag by `sag` times their span.
struct Shell {
    a: Vec2,
    u: Vec2,
    len: f32,
    back: Vec<Vec2>,
    front: Vec<Vec2>,
    crown_b: f32,
    crown_f: f32,
    h_end: f32,
    pw: f32,
    sag: f32,
}

impl Shell {
    fn edge_h(&self, crown: f32, t: f32) -> f32 {
        self.h_end + (crown - self.h_end) * (std::f32::consts::PI * t).sin().max(0.0).powf(self.pw)
    }
    fn ends(&self, t: f32) -> (Vec2, Vec2) {
        (chain_at(&self.back, self.a, self.u, self.len, t), chain_at(&self.front, self.a, self.u, self.len, t))
    }
    fn y(&self, t: f32, v: f32, w: Vec2, e: Vec2) -> f32 {
        let (hb, hf) = (self.edge_h(self.crown_b, t), self.edge_h(self.crown_f, t));
        hb + (hf - hb) * v - self.sag * w.distance(e) * 4.0 * v * (1.0 - v)
    }
    fn point(&self, t: f32, v: f32) -> Vec3 {
        let (w, e) = self.ends(t);
        v3(w.lerp(e, v), self.y(t, v, w, e))
    }
    /// Height of the roof over `p`, if it is under the roof.
    fn height_at(&self, p: Vec2) -> Option<f32> {
        let t = (p - self.a).dot(self.u) / self.len;
        if !(0.0..=1.0).contains(&t) {
            return None;
        }
        let (w, e) = self.ends(t);
        let d = e - w;
        if d.length_squared() < 1e-3 {
            return None;
        }
        let v = (p - w).dot(d) / d.length_squared();
        if !(-0.02..=1.02).contains(&v) {
            return None;
        }
        Some(self.y(t, v.clamp(0.0, 1.0), w, e))
    }
    /// Cladding of trapezoidal sheet (ribbed along the cables) with a white underside and the
    /// cables showing beneath it, on an `nt` x `nv` grid.
    fn draw(&self, mb: &mut MeshBuilder, nt: usize, nv: usize) {
        let g: Vec<Vec<Vec3>> = (0..=nt).map(|i| (0..=nv).map(|j| self.point(i as f32 / nt as f32, j as f32 / nv as f32)).collect()).collect();
        let down = Vec3::Y * 0.22;
        for i in 0..nt {
            for j in 0..nv {
                let p = [g[i][j], g[i + 1][j], g[i + 1][j + 1], g[i][j + 1]];
                let n = (p[1] - p[0]).cross(p[3] - p[0]).normalize_or_zero();
                let up = if n.y < 0.0 { -n } else { n };
                mb.quad(p, shade(AMPH_SHEET[i % 2], up));
                mb.quad(p.map(|q| q - down), shade(AMPH_UNDER, -up));
            }
        }
        for row in g.iter().step_by(2) {
            for w in row.windows(2) {
                mb.beam(w[0] - down * 1.6, w[1] - down * 1.6, 0.05, AMPH_CABLE);
            }
        }
    }
    /// The edge arch as a steel tube; `front` picks which one.
    fn arch(&self, mb: &mut MeshBuilder, front: bool, nt: usize, r: f32) {
        let v = if front { 1.0 } else { 0.0 };
        for i in 0..nt {
            let (p, q) = (self.point(i as f32 / nt as f32, v), self.point((i + 1) as f32 / nt as f32, v));
            mb.beam(p + Vec3::Y * r * 0.5, q + Vec3::Y * r * 0.5, r, AMPH_STEEL);
        }
    }
}

/// The farthest pair of vertices of a ring (the tips of a leaf-shaped roof).
fn tips(ring: &[Vec2]) -> (usize, usize) {
    let mut best = (0, 0, 0.0f32);
    for i in 0..ring.len() {
        for j in i + 1..ring.len() {
            let d = ring[i].distance_squared(ring[j]);
            if d > best.2 {
                best = (i, j, d);
            }
        }
    }
    (best.0, best.1)
}

/// The audience: Filipkowski's cable roof over a raked bowl of seats facing the stage.
fn amphitheatre(mb: &mut MeshBuilder, walls_out: &mut Vec<(Vec2, Vec2)>, outer: &[Vec2], stage: Option<&[Vec2]>) {
    let (i, j) = tips(outer);
    let (a, b) = (outer[i], outer[j]);
    let len = a.distance(b);
    if len < 10.0 {
        return;
    }
    let u = (b - a) / len;
    let (c1, c2) = split_ring(outer, i, j);
    let mid = |c: &[Vec2]| chain_at(c, a, u, len, 0.5);
    // the front arch is the one over the stage (west of it in Koszalin when there is no stage data)
    let c1_front = match stage {
        Some(s) => mid(&c1).distance(geom::centroid(s)) < mid(&c2).distance(geom::centroid(s)),
        None => mid(&c1).x > mid(&c2).x,
    };
    let (front, back) = if c1_front { (c1, c2) } else { (c2, c1) };
    let shell = Shell { a, u, len, back, front, crown_b: 18.0, crown_f: 20.0, h_end: 6.0, pw: 0.6, sag: 0.06 };
    let (mb_, mf_) = (mid(&shell.back), mid(&shell.front));

    // roof, edge arches, abutments at the tips
    shell.draw(mb, 28, 12);
    shell.arch(mb, false, 28, 0.45);
    shell.arch(mb, true, 28, 0.45);
    for p in [a, b] {
        obox(mb, p, u, 2.6, 3.2, 0.0, shell.h_end + 0.4, AMPH_CONCRETE, None);
        obox_walls(walls_out, p, u, 2.6, 3.2);
    }
    // eight tie-rods per arch down to anchor blocks; pylons (post and strut) under the back arch
    let in_stage = |p: Vec2| stage.is_some_and(|s| geom::point_in_polygon(p, s) || ring_dist(p, s) < 2.0);
    for (front_arch, crown) in [(false, shell.crown_b), (true, shell.crown_f)] {
        for k in 0..8 {
            let t = (k as f32 + 0.5) / 8.0;
            let (w, e) = shell.ends(t);
            let (p, o) = if front_arch { (e, (e - w).normalize_or_zero()) } else { (w, (w - e).normalize_or_zero()) };
            let h = shell.edge_h(crown, t);
            let anchor = p + o * (h * 0.55);
            if !in_stage(anchor) {
                mb.beam(v3(p, h), v3(anchor, 0.5), 0.07, AMPH_CABLE);
                obox(mb, anchor, o, 0.8, 0.8, 0.0, 0.6, AMPH_CONCRETE, None);
            }
            if !front_arch {
                let foot = p + o * 0.5;
                mb.beam(v3(foot, 0.0), v3(p, h), 0.3, AMPH_STEEL);
                mb.beam(v3(p + o * 3.5, 0.0), v3(p + o * 0.3, h * 0.6), 0.16, AMPH_STEEL);
                obox(mb, foot, o, 0.7, 0.7, 0.0, 0.5, AMPH_CONCRETE, None);
                obox_walls(walls_out, foot, o, 0.5, 0.5);
            }
        }
    }

    // ---- the seating bowl, in rows around a focus in the stage
    let (f, d_aud, r_start) = match stage {
        Some(s) => {
            let f = geom::centroid(s);
            let d = (mb_ - f).normalize_or_zero();
            let reach = s.iter().map(|p| (*p - f).dot(d)).fold(0.0f32, f32::max);
            (f, d, reach + 2.5)
        }
        None => (mf_.lerp(mb_, 0.15), (mb_ - mf_).normalize_or_zero(), 6.0),
    };
    if d_aud == Vec2::ZERO {
        return;
    }
    let side = perp(d_aud);
    let dir = |phi: f32| d_aud * phi.cos() + side * phi.sin();
    let at = |r: f32, phi: f32| f + dir(phi) * r;
    const DEP: f32 = 1.0; // row pitch
    const CROWN: f32 = 9.0; // height of the top row
    let r_max = outer.iter().map(|p| p.distance(f)).fold(0.0f32, f32::max);
    let rows = ((r_max - r_start) / DEP).ceil().max(1.0) as usize;
    let walk = rows * 2 / 5; // first row of the cross-walkway (three rows deep)
    let rise = (CROWN / rows.saturating_sub(2).max(1) as f32).min(0.34);
    let row_y = |k: usize| rise * (k.min(walk) + k.saturating_sub(walk + 2) + 1) as f32;
    let keep = |p: Vec2, y: f32| {
        geom::point_in_polygon(p, outer)
            && ring_dist(p, outer) > 0.8
            && !in_stage(p)
            && stage.is_none_or(|s| ring_dist(p, s) > 2.5)
            && shell.height_at(p).is_some_and(|h| h - y > 3.2)
    };
    // cells: per row an angular step of about 1.4 m
    let cells: Vec<(usize, f32, Vec<bool>)> = (0..rows)
        .map(|k| {
            let rm = r_start + (k as f32 + 0.5) * DEP;
            let n = ((std::f32::consts::TAU * rm / 1.4).ceil() as usize).max(8);
            let dphi = std::f32::consts::TAU / n as f32;
            let kept = (0..n).map(|jj| keep(at(rm, -std::f32::consts::PI + (jj as f32 + 0.5) * dphi), row_y(k))).collect();
            (n, dphi, kept)
        })
        .collect();
    let phi_of = |dphi: f32, jj: usize| -std::f32::consts::PI + jj as f32 * dphi;
    let (mut lo, mut hi) = (f32::MAX, f32::MIN);
    for (_, dphi, kept) in &cells {
        for jj in kept.iter().enumerate().filter(|(_, k)| **k).map(|(jj, _)| jj) {
            lo = lo.min(phi_of(*dphi, jj));
            hi = hi.max(phi_of(*dphi, jj + 1));
        }
    }
    if lo > hi {
        return;
    }
    // seven sectors with an aisle on both sides of each
    let aisles: Vec<f32> = (0..=7).map(|s| lo + (hi - lo) * s as f32 / 7.0).collect();
    for (k, (n, dphi, kept)) in cells.iter().enumerate() {
        let (r0, r1) = (r_start + k as f32 * DEP, r_start + (k + 1) as f32 * DEP);
        let rm = (r0 + r1) * 0.5;
        let y = row_y(k);
        let y_prev = if k > 0 { row_y(k - 1) } else { 0.0 };
        let walkway = (walk..walk + 3).contains(&k);
        for jj in 0..*n {
            if !kept[jj] {
                continue;
            }
            let (p0, p1) = (phi_of(*dphi, jj), phi_of(*dphi, jj + 1));
            let pm = (p0 + p1) * 0.5;
            let radial = Vec3::new(dir(pm).x, 0.0, dir(pm).y);
            let aisle = aisles.iter().any(|x| (pm - x).abs() * rm < 0.75);
            let q = [at(r0, p0), at(r0, p1), at(r1, p1), at(r1, p0)];
            mb.quad(q.map(|p| v3(p, y)), shade(if aisle || walkway { AMPH_STEP } else { AMPH_CONCRETE }, Vec3::Y));
            // front: a riser, or a wall down to the ground at the front of the bowl
            let front_kept = k > 0 && keep(at(rm - DEP, pm), y_prev);
            let y0 = if front_kept { y_prev } else { 0.0 };
            if y > y0 + 0.01 {
                mb.quad([v3(q[0], y0), v3(q[1], y0), v3(q[1], y), v3(q[0], y)], shade(AMPH_CONCRETE, -radial));
            }
            if !front_kept {
                walls_out.push((q[0], q[1]));
            }
            // crown wall at the back, parapets at the sides
            if !(k + 1 < rows && keep(at(rm + DEP, pm), row_y(k + 1))) {
                mb.quad([v3(q[3], 0.0), v3(q[2], 0.0), v3(q[2], y + 1.2), v3(q[3], y + 1.2)], shade(AMPH_CONCRETE, radial));
                walls_out.push((q[3], q[2]));
            }
            for (nb, e0, e1) in [((jj + n - 1) % n, q[0], q[3]), ((jj + 1) % n, q[1], q[2])] {
                if !kept[nb] {
                    let nrm = out_normal(e0, e1);
                    mb.quad([v3(e0, 0.0), v3(e1, 0.0), v3(e1, y + 1.0), v3(e0, y + 1.0)], shade(AMPH_CONCRETE, Vec3::new(nrm.x, 0.0, nrm.y)));
                    walls_out.push((e0, e1));
                }
            }
            if aisle || walkway {
                // step lights in the aisles
                if aisle && !walkway && front_kept && k % 3 == 0 && y > y_prev + 0.05 {
                    let lp = v3(at(r0 - 0.02, pm), (y + y_prev) * 0.5);
                    mb.glow_box(lp - Vec3::splat(0.07), lp + Vec3::splat(0.07), [255, 214, 150]);
                }
                continue;
            }
            // a row of seats: seat and backrest
            let sector = aisles.iter().filter(|x| **x < pm).count();
            let col = AMPH_SEAT[sector % 2];
            let (ra, rb) = (r0 + 0.22, r0 + 0.66);
            let (a0, a1, b0, b1) = (at(ra, p0), at(ra, p1), at(rb, p0), at(rb, p1));
            mb.quad([v3(a0, y + 0.42), v3(a1, y + 0.42), v3(b1, y + 0.42), v3(b0, y + 0.42)], shade(col, Vec3::Y));
            mb.quad([v3(a0, y), v3(a1, y), v3(a1, y + 0.42), v3(a0, y + 0.42)], shade(col, -radial));
            mb.quad([v3(b0, y + 0.42), v3(b1, y + 0.42), v3(b1, y + 0.8), v3(b0, y + 0.8)], shade(col, -radial));
        }
    }
    // the director's / technical platforms in the middle of the cross-walkway
    let rw = r_start + walk as f32 * DEP + DEP * 1.5;
    let yw = row_y(walk);
    if keep(at(rw, 0.0), yw) {
        let pc = at(rw, 0.0);
        obox(mb, pc - side * 2.4, side, 1.9, 1.1, yw, yw + 0.5, AMPH_CONCRETE, None);
        obox(mb, pc + side * 1.6, side, 1.9, 1.1, yw, yw + 2.5, [70, 76, 92], Some(Facade::Glass));
        mb.beam(v3(pc + side * 1.6 - d_aud * 1.2, yw + 0.1), v3(at(r_start, 0.0), 0.1), 0.15, [60, 60, 66]);
    }
}

/// The stage roof: cables hung between three arched steel ribs springing from two foundation
/// blocks, about 12 m over the stage, with the stage and the glazed backstage building under it.
fn amphitheatre_stage(mb: &mut MeshBuilder, walls_out: &mut Vec<(Vec2, Vec2)>, outer: &[Vec2], roof: Option<&[Vec2]>) {
    let sc = geom::centroid(outer);
    // facing the audience (in Koszalin the audience is west of the stage)
    let d_aud = roof.map(|r| (geom::centroid(r) - sc).normalize_or_zero()).filter(|d| *d != Vec2::ZERO).unwrap_or(-Vec2::X);
    let ax = perp(d_aud);
    let proj = |p: &Vec2| (*p - sc).dot(ax);
    let i = (0..outer.len()).min_by(|x, y| proj(&outer[*x]).total_cmp(&proj(&outer[*y]))).unwrap_or(0);
    let j = (0..outer.len()).max_by(|x, y| proj(&outer[*x]).total_cmp(&proj(&outer[*y]))).unwrap_or(0);
    let (a, b) = (outer[i], outer[j]);
    let len = a.distance(b);
    if len < 8.0 {
        return;
    }
    let u = (b - a) / len;
    let (c1, c2) = split_ring(outer, i, j);
    let mid = |c: &[Vec2]| chain_at(c, a, u, len, 0.5);
    let (front, back) = if (mid(&c1) - sc).dot(d_aud) > (mid(&c2) - sc).dot(d_aud) { (c1, c2) } else { (c2, c1) };
    let centre = vec![a, b];
    let (h_c, h_f, h_b) = (15.5, 12.8, 12.0);
    let front_half = Shell { a, u, len, back: centre.clone(), front, crown_b: h_c, crown_f: h_f, h_end: 0.0, pw: 0.5, sag: 0.03 };
    let back_half = Shell { a, u, len, back, front: centre, crown_b: h_b, crown_f: h_c, h_end: 0.0, pw: 0.5, sag: 0.03 };
    front_half.draw(mb, 20, 6);
    back_half.draw(mb, 20, 6);
    // the three ribs, the two foundation blocks
    front_half.arch(mb, false, 20, 0.34);
    front_half.arch(mb, true, 20, 0.3);
    back_half.arch(mb, false, 20, 0.3);
    for p in [a, b] {
        obox(mb, p, u, 2.2, 2.6, 0.0, 1.6, AMPH_CONCRETE, None);
        obox_walls(walls_out, p, u, 2.2, 2.6);
    }
    // the central rib is held at two points by stabilising supports
    let line = |t: f32| a + u * (t * len);
    for t in [0.2, 0.8] {
        let top = front_half.point(t, 0.0);
        for s in [-1.0f32, 1.0] {
            mb.beam(v3(line(t) + d_aud * (5.0 * s), 0.0), top, 0.18, AMPH_STEEL);
        }
    }
    // depth of the back rib behind the centre line, where the backstage building has to fit
    let depth_back = |t: f32| (line(t) - chain_at(&back_half.back, a, u, len, t)).dot(d_aud);
    let db = depth_back(0.3).min(depth_back(0.7)).min(depth_back(0.5));
    let cl = line(0.5);
    // backstage building, glazed all round
    let hw_b = ((db - 1.5) * 0.5).clamp(2.0, 5.5);
    let bc = cl - d_aud * (db - 1.5 - hw_b);
    obox(mb, bc, ax, len * 0.2, hw_b, 0.0, 7.2, [176, 192, 206], Some(Facade::Glass));
    obox_walls(walls_out, bc, ax, len * 0.2, hw_b);
    // stage: from the backstage building forward, extended over the former orchestra pit
    let s_back = db - 1.5 - 2.0 * hw_b;
    let depth_front = |t: f32| (chain_at(&front_half.front, a, u, len, t) - line(t)).dot(d_aud);
    let s_front = (depth_front(0.3).min(depth_front(0.7)) - 4.0).max(4.0);
    let (shl, shw) = (len * 0.22, (s_front + s_back) * 0.5);
    let pc = cl + d_aud * ((s_front - s_back) * 0.5);
    obox(mb, pc, ax, shl, shw, 0.0, 1.3, [62, 58, 62], None);
    mb.quad(
        [v3(pc - ax * shl - d_aud * shw, 1.32), v3(pc + ax * shl - d_aud * shw, 1.32), v3(pc + ax * shl + d_aud * shw, 1.32), v3(pc - ax * shl + d_aud * shw, 1.32)],
        shade([96, 74, 56], Vec3::Y),
    );
    obox_walls(walls_out, pc, ax, shl, shw);
    // lighting bars under the roof with coloured lamps, and their light on the stage
    let s3 = Vec3::new(ax.x, 0.0, ax.y);
    for (k, off) in [-0.3f32, 0.2, 0.7].iter().enumerate() {
        let p = pc + d_aud * (shw * off);
        let y = 10.0;
        mb.beam(v3(p, y) - s3 * shl, v3(p, y) + s3 * shl, 0.1, [40, 40, 46]);
        for m in 0..7 {
            let lp = v3(p, y - 0.35) + s3 * (shl * (m as f32 / 3.0 - 1.0) * 0.9);
            let col = [[255, 60, 170], [60, 200, 255], [255, 210, 120]][(m + k) % 3];
            mb.glow_box(lp - Vec3::splat(0.18), lp + Vec3::splat(0.18), col);
        }
    }
    // (no additive light pools here: they would show through the roofs)
}

// ------------------------------------------------------------------ generic church

fn church(mb: &mut MeshBuilder, glow: &mut MeshBuilder, outer: &[Vec2], tag_h: Option<f32>, orthodox: bool, brick: bool, tower: bool) {
    let f = Frame::of(outer);
    let wall = if brick { [154, 68, 50] } else { [236, 226, 210] };
    let h = tag_h.map(|t| t * 0.55).unwrap_or(10.0).clamp(5.0, 16.0);
    facade_walls(mb, outer, 0.0, h, wall, Facade::Gothic, true, 3.0, &|_, _| false);
    let roof = if orthodox { [70, 110, 100] } else { ROOF_TILE };
    gable(mb, &f, -f.hl, f.hl, f.hw, h, f.hw * 1.6, roof, wall, (true, true));
    if orthodox {
        // onion domes on drums: one large over the centre, one on the tower if any
        let c = f.c;
        let r = f.hw * 0.45;
        mb.frustum(c, r, r, h + f.hw * 1.2, h + f.hw * 1.2 + 3.0, 8, 0.0, wall, Some(Facade::House.offset(false)));
        let y = h + f.hw * 1.2 + 3.0;
        onion(mb, c, &[(y, r), (y + 1.0, r * 1.3), (y + 2.2, r * 1.3), (y + 3.2, r * 0.7), (y + 4.0, r * 0.15), (y + 4.3, 0.06)], 12, 0.0, [236, 196, 96]);
        cross(mb, v3(c, y + 4.3), 2.0, Vec3::new(f.s.x, 0.0, f.s.y), GOLD);
    }
    if !tower {
        // small ridge turret
        let p = f.c;
        let ry = h + f.hw * 1.6;
        mb.frustum(p, 0.6, 0.6, ry - 1.0, ry + 1.4, 4, f.rot() + std::f32::consts::FRAC_PI_4, wall, None);
        mb.frustum(p, 0.7, 0.0, ry + 1.4, ry + 4.0, 4, f.rot() + std::f32::consts::FRAC_PI_4, roof, None);
        return;
    }
    // west tower with a pointed spire
    let ts = (f.hw * 2.0 * 0.62).clamp(4.0, 8.5);
    let tc = f.p(-f.hl + ts * 0.5 - 0.3, 0.0);
    let th = (h * 2.3).max(18.0);
    obox(mb, tc, f.e, ts * 0.5, ts * 0.5, 0.0, th, wall, Some(Facade::Gothic));
    let rot45 = f.rot() + std::f32::consts::FRAC_PI_4;
    let rs = ts * 0.5 * std::f32::consts::SQRT_2 + 0.2;
    if orthodox {
        let y = th;
        let r = ts * 0.4;
        onion(mb, tc, &[(y, r), (y + 0.8, r * 1.3), (y + 1.8, r * 1.3), (y + 2.8, r * 0.6), (y + 3.6, r * 0.12), (y + 3.9, 0.05)], 12, 0.0, [236, 196, 96]);
        cross(mb, v3(tc, y + 3.9), 1.8, Vec3::new(f.s.x, 0.0, f.s.y), GOLD);
    } else {
        let spire = ts * 2.4;
        mb.frustum(tc, rs, 0.0, th, th + spire, 4, rot45, roof, None);
        cross(mb, v3(tc, th + spire - 0.2), 2.0, Vec3::new(f.s.x, 0.0, f.s.y), GOLD);
    }
    clock(mb, glow, v3(f.p(-f.hl - 0.3, 0.0), th - 3.0), Vec3::new(-f.e.x, 0.0, -f.e.y), 0.9);
}
