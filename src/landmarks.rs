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
//! * Amphitheatre (1973, rebuilt 2019-2021): roofed stage canopy.
//! * Other churches (e.g. the Gothic brick church in Jamno with its west tower) get a
//!   generic Gothic church with a tower at the west end.

use crate::buildings::{facade_walls, normalise, out_normal};
use crate::geom;
use crate::osm::Area;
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
    Church { orthodox: bool, brick: bool, tower: bool },
}

fn identify(a: &Area, jamno: Option<Vec2>) -> Option<Kind> {
    let t = &a.tags;
    let name = t.get("name").map(|s| s.as_str()).unwrap_or("");
    let b = t.get("building").map(|s| s.as_str()).unwrap_or("");
    let church = matches!(b, "church" | "cathedral" | "chapel");
    if church && name.contains("Katedra") && name.contains("Niepokalanego") {
        return Some(Kind::Cathedral);
    }
    if t.get("amenity").map(|s| s == "townhall").unwrap_or(false) && name.contains("Urząd Miejski w Koszalinie") {
        return Some(Kind::TownHall);
    }
    if name.contains("Gertrudy") {
        return Some(Kind::Gertrude);
    }
    if t.get("man_made").map(|s| s == "tower").unwrap_or(false) && t.get("tower:type").map(|s| s == "observation").unwrap_or(false) {
        return Some(Kind::ObservationTower);
    }
    if name.contains("Amfiteatr") && b == "roof" {
        return Some(Kind::Amphitheatre);
    }
    if church {
        let c = geom::centroid(&a.outer);
        let in_jamno = jamno.map(|j| j.distance(c) < 1500.0).unwrap_or(false);
        let historic = t.contains_key("historic") || t.contains_key("heritage") || in_jamno;
        let small = geom::signed_area(&a.outer).abs() < 160.0 || b == "chapel";
        return Some(Kind::Church { orthodox: name.contains("Sobór") || name.contains("prawosław"), brick: historic, tower: !small });
    }
    None
}

/// Builds the landmark for this area if it is one. Returns false for ordinary buildings.
pub fn try_build(ch: &mut Chunks, a: &Area, walls_out: &mut Vec<(Vec2, Vec2)>, map: &mut Map2D, jamno: Option<Vec2>) -> bool {
    let Some(kind) = identify(a, jamno) else { return false };
    let Some((outer, holes, _area)) = normalise(&a.outer, &a.holes) else { return false };
    let c = geom::centroid(&outer);
    for t in geom::triangulate(&outer, &holes) {
        map.tris.push((t, [110, 60, 120]));
    }
    let n = outer.len();
    for i in 0..n {
        let (p, q) = (outer[i], outer[(i + 1) % n]);
        map.outlines.push((p, q));
        if kind != Kind::Amphitheatre {
            walls_out.push((p, q));
        }
    }
    let tag_h = a.tags.get("height").and_then(|s| crate::world::parse_num(s));
    let mut mb = MeshBuilder::new();
    let mut glow = MeshBuilder::new();
    match kind {
        Kind::Cathedral => cathedral(&mut mb, &mut glow, &outer),
        Kind::TownHall => town_hall(&mut mb, &mut glow, &outer, &holes, tag_h),
        Kind::Gertrude => gertrude(&mut mb, &outer),
        Kind::ObservationTower => observation_tower(&mut mb, &mut glow, &outer, tag_h.unwrap_or(31.5)),
        Kind::Amphitheatre => amphitheatre(&mut mb, &mut glow, &outer, &holes),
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

fn amphitheatre(mb: &mut MeshBuilder, glow: &mut MeshBuilder, outer: &[Vec2], holes: &[Vec<Vec2>]) {
    let h = 12.0;
    let membrane = [238, 236, 246];
    for t in geom::triangulate(outer, holes) {
        mb.tri(v3(t[0], h), v3(t[1], h), v3(t[2], h), shade(membrane, Vec3::Y));
        // underside lit by the stage lights
        mb.tri_m(v3(t[0], h - 0.25), v3(t[1], h - 0.25), v3(t[2], h - 0.25), [120, 70, 150], MAT_GLOW);
    }
    let n = outer.len();
    let c = geom::centroid(outer);
    let mut acc = 0.0;
    for i in 0..n {
        let (a, b) = (outer[i], outer[(i + 1) % n]);
        let col = if i % 2 == 0 { [255, 50, 170] } else { [50, 220, 255] };
        mb.quad_m([v3(a, h - 0.3), v3(b, h - 0.3), v3(b, h + 0.05), v3(a, h + 0.05)], [col; 4], MAT_GLOW);
        acc += a.distance(b);
        // masts with stays roughly every 18 m of the edge
        if acc > 18.0 {
            acc = 0.0;
            let d = (a - c).normalize_or_zero();
            let foot = a + d * 1.5;
            mb.beam(v3(foot, 0.0), v3(foot, h + 4.0), 0.18, [210, 210, 220]);
            mb.beam(v3(foot, h + 4.0), v3(a - d * 6.0, h), 0.04, [200, 200, 210]);
            mb.beam(v3(foot, h + 4.0), v3(a + d * 4.0, 0.0), 0.04, [200, 200, 210]);
        }
    }
    // coloured stage lights under the canopy
    for (k, col) in [[255, 40, 160], [40, 200, 255], [170, 70, 255]].iter().enumerate() {
        let p = c + Vec2::new((k as f32 - 1.0) * 6.0, 0.0);
        glow.glow_fan(v3(p, 0.5), Vec3::X * 9.0, Vec3::Z * 9.0, [col[0] / 4, col[1] / 4, col[2] / 4], MAT_ADD);
    }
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
