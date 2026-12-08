//! Politechnika Koszalińska (Koszalin University of Technology): its three campuses, modelled on
//! their real OSM footprints from photographs (Wikimedia Commons) and the university's own campus
//! illustration ("Koszalin and Its University", tu.koszalin.pl):
//!
//! * Śniadeckich 2, the main campus: two 8-storey cream slabs (A in the south, C in the north)
//!   with a red ground floor, joined by the low dark-glass entrance pavilion B that carries the
//!   lit "POLITECHNIKA KOSZALIŃSKA" sign and a canopy. A has a gold-glazed stair strip on its
//!   front; C has pale green-grey bands, a glazed stair shaft, the antennas and the name in gold
//!   letters on its north facade.
//!   Behind them, the six pavilions D-I of the 2007-2012 expansion (3-4 storeys; white, timber
//!   and orange cladding; maroon roof bands; glazed stair towers; rooftop plant frames), joined
//!   by glazed footbridges with diagonal timber trusses. Next to the campus: the sports hall
//!   (Hala Widowiskowo-Sportowa, Śniadeckich 4) with its outward-leaning facade patterned in dark
//!   grey and red rectangles, and Władysław Hasior's sculpture "Płomienne ptaki" (blue birds on
//!   red wheeled carts) on the embankment south of the main building (placed from props.rs).
//! * Kwiatkowskiego 6E: the 7-storey beige slab A with a stacked glazed bay, the name in letters
//!   and white pilasters on the gable; wing B with a patterned glass facade and an orange end
//!   panel; the 2-storey annex E with an orange band and the entrance portico with a blue glass
//!   canopy.
//! * Racławicka 15-17: buildings A, A1 (library, with a colonnade), B, B-C, C, D (with an
//!   external stair gallery), E (a hall with a roof lantern), H, J, L, M and W (with green fins),
//!   in cream with dark roofs and orange copings, as in the university's illustration.
//!
//! Buildings are recognised by campus area plus OSM name, letter or address, so the models
//! follow the OSM data when it is refreshed; anything not recognised falls back to the generic
//! building code.

use crate::buildings::{facade_walls, normalise, out_normal};
use crate::geom;
use crate::landmarks::{obox, Frame};
use crate::osm::{self, Area, Tags};
use crate::render::{shade, v3, Facade, MeshBuilder, MAT_ADD, MAT_GLOW};
use crate::world::{parse_num, perp, Chunks, Map2D};
use macroquad::math::{Vec2, Vec3};

// colours from the photographs
const CREAM: [u8; 3] = [236, 224, 186];
const PALE_YELLOW: [u8; 3] = [226, 226, 176];
const BEIGE: [u8; 3] = [230, 212, 168];
const GREEN_GREY: [u8; 3] = [196, 210, 188];
const PLINTH_RED: [u8; 3] = [150, 64, 54];
const GOLD_GLASS: [u8; 3] = [214, 176, 96];
const DARK_GLASS: [u8; 3] = [62, 68, 84];
const WHITE: [u8; 3] = [234, 236, 238];
const TIMBER: [u8; 3] = [200, 116, 60];
const ORANGE: [u8; 3] = [230, 130, 48];
const DARK_GREY: [u8; 3] = [72, 74, 84];
const MAROON: [u8; 3] = [130, 44, 48];
const ROOF_GREY: [u8; 3] = [104, 104, 114];
const STEEL: [u8; 3] = [150, 154, 164];
const STAIR_GLASS: [u8; 3] = [196, 204, 214];
const SIGN_GOLD: [u8; 3] = [255, 212, 128];
const SIGN_WHITE: [u8; 3] = [226, 238, 255];
// Racławicka, from the campus illustration
const R_WALL: [u8; 3] = [230, 218, 190];
const R_ROOF: [u8; 3] = [78, 84, 112];
const R_COPING: [u8; 3] = [206, 116, 52];
const FIN_GREEN: [u8; 3] = [70, 168, 96];

const NAME: &str = "POLITECHNIKA KOSZALIŃSKA";

#[derive(Clone, Copy, PartialEq, Debug)]
enum Part {
    /// Śniadeckich 2: slabs A and C with the entrance pavilion B, one outline in OSM
    Main,
    Pavilion(char),
    Footbridge,
    SportsHall,
    Raclawicka(&'static str),
    KwSlab,
    KwWing,
    KwWingLow,
    KwAnnex,
}

const RACLAWICKA: [&str; 12] = ["A", "A1", "B", "BC", "C", "D", "E", "H", "J", "L", "M", "W"];

fn identify(a: &Area) -> Option<Part> {
    let t = &a.tags;
    let g = |k: &str| t.get(k).map(|s| s.as_str()).unwrap_or("");
    let (b, name) = (g("building"), g("name"));
    let c = geom::centroid(&a.outer);
    let rel = |lat: f64, lon: f64| c - osm::project(lat, lon);

    if rel(54.2040, 16.1980).length() < 160.0 {
        match b {
            "college" if name.len() == 1 && "DEFGHI".contains(name) => return name.chars().next().map(Part::Pavilion),
            "college" if g("addr:housenumber") == "2" => return Some(Part::Main),
            "transportation" => return Some(Part::Footbridge),
            _ => {}
        }
    }
    if g("addr:street") == "Śniadeckich" && g("addr:housenumber") == "4" {
        return Some(Part::SportsHall);
    }
    if rel(54.1863, 16.1950).length() < 170.0 {
        if let Some(n) = RACLAWICKA.iter().find(|n| **n == name) {
            if b == "university" || matches!(name, "H" | "J" | "L") {
                return Some(Part::Raclawicka(n));
            }
        }
        if b == "university" && name.is_empty() {
            return Some(Part::Raclawicka(""));
        }
    }
    let o = rel(54.2052, 16.1780);
    if o.length() < 90.0 {
        if name.contains("Politechnika") {
            return Some(Part::KwSlab);
        }
        // the other campus buildings have no name in OSM: recognise them by position
        // relative to the campus centre (x east, y south, metres)
        let near = |x: f32, y: f32, r: f32| o.distance(Vec2::new(x, y)) < r;
        if near(-38.0, 7.0, 7.0) {
            return Some(Part::KwWing);
        }
        if near(-31.0, 20.0, 6.0) {
            return Some(Part::KwWingLow);
        }
        if near(13.0, 4.0, 8.0) {
            return Some(Part::KwAnnex);
        }
    }
    None
}

/// Builds the campus building for this area if it is one. Returns false for other buildings.
pub fn try_build(ch: &mut Chunks, a: &Area, walls_out: &mut Vec<(Vec2, Vec2)>, map: &mut Map2D) -> bool {
    let Some(part) = identify(a) else { return false };
    let Some((outer, holes, _)) = normalise(&a.outer, &a.holes) else { return false };
    let c = geom::centroid(&outer);
    for t in geom::triangulate(&outer, &holes) {
        map.tris.push((t, [70, 48, 100]));
    }
    for ring in std::iter::once(&outer).chain(holes.iter()) {
        let n = ring.len();
        for i in 0..n {
            let (p, q) = (ring[i], ring[(i + 1) % n]);
            map.outlines.push((p, q));
            // footbridges span over the ground
            if part != Part::Footbridge {
                walls_out.push((p, q));
            }
        }
    }
    let levels = a.tags.get("building:levels").and_then(|s| parse_num(s));
    let mut mb = MeshBuilder::new();
    let mut glow = MeshBuilder::new();
    match part {
        Part::Main => main_building(&mut mb, &mut glow, &outer),
        Part::Pavilion(l) => pavilion(&mut mb, &mut glow, &outer, &holes, l, levels),
        Part::Footbridge => footbridge(&mut mb, &outer),
        Part::SportsHall => sports_hall(&mut mb, &mut glow, &outer),
        Part::Raclawicka(n) => raclawicka(&mut mb, &mut glow, &outer, &holes, n, levels),
        Part::KwSlab => kw_slab(&mut mb, &mut glow, &outer),
        Part::KwWing => kw_wing(&mut mb, &outer),
        Part::KwWingLow => {
            block(&mut mb, &outer, &holes, 0.0, 4.0, [232, 224, 198], Facade::Modernist, 4.0, ROOF_GREY);
        }
        Part::KwAnnex => kw_annex(&mut mb, &mut glow, &outer),
    }
    ch.at(c).append(&mb);
    if !glow.i.is_empty() {
        ch.glow_at(c).append(&glow);
    }
    true
}

// ------------------------------------------------------------------ helpers

fn walls(mb: &mut MeshBuilder, ring: &[Vec2], y0: f32, y1: f32, col: [u8; 3], f: Facade, floor_h: f32) {
    facade_walls(mb, ring, y0, y1, col, f, true, floor_h, &|_, _| false);
}

fn roof(mb: &mut MeshBuilder, outer: &[Vec2], holes: &[Vec<Vec2>], y: f32, col: [u8; 3]) {
    let c = shade(col, Vec3::Y);
    for t in geom::triangulate(outer, holes) {
        mb.tri(v3(t[0], y), v3(t[1], y), v3(t[2], y), c);
    }
}

fn parapet(mb: &mut MeshBuilder, ring: &[Vec2], y: f32, h: f32, col: [u8; 3]) {
    parapet_except(mb, ring, y, h, col, &|_, _| false);
}

/// A parapet on every edge except those `skip` accepts (edges shared with a taller block,
/// where it would lie in that block's wall and flicker).
fn parapet_except(mb: &mut MeshBuilder, ring: &[Vec2], y: f32, h: f32, col: [u8; 3], skip: &dyn Fn(Vec2, Vec2) -> bool) {
    let n = ring.len();
    for i in 0..n {
        let (a, b) = (ring[i], ring[(i + 1) % n]);
        if skip(a, b) {
            continue;
        }
        let nr = out_normal(a, b);
        mb.quad([v3(a, y), v3(b, y), v3(b, y + h), v3(a, y + h)], shade(col, Vec3::new(nr.x, 0.0, nr.y)));
    }
}

/// Walls with a facade pattern, a flat roof and a parapet.
fn block(mb: &mut MeshBuilder, outer: &[Vec2], holes: &[Vec<Vec2>], y0: f32, h: f32, wall: [u8; 3], f: Facade, floor_h: f32, roof_col: [u8; 3]) {
    walls(mb, outer, y0, h, wall, f, floor_h);
    for hole in holes {
        walls(mb, hole, y0, h, wall, f, floor_h);
    }
    roof(mb, outer, holes, h, roof_col);
    parapet(mb, outer, h, 0.5, wall);
}

/// The edge of a CCW ring that best faces `dir` (length-weighted).
fn facing_edge(ring: &[Vec2], dir: Vec2) -> (Vec2, Vec2) {
    let n = ring.len();
    let mut best = (ring[0], ring[1 % n]);
    let mut score = f32::MIN;
    for i in 0..n {
        let (a, b) = (ring[i], ring[(i + 1) % n]);
        let s = a.distance(b) * out_normal(a, b).dot(dir);
        if s > score {
            score = s;
            best = (a, b);
        }
    }
    best
}

/// The whole outermost face of a ring towards `dir`, even when OSM splits it into several
/// edges: the span of the vertices within 0.6 m of the furthest one, as an edge a->b whose
/// outward side faces `dir`.
fn front_span(ring: &[Vec2], dir: Vec2) -> (Vec2, Vec2) {
    let m = ring.iter().map(|p| p.dot(dir)).fold(f32::MIN, f32::max);
    let side = perp(dir);
    let (lo, hi) = ring.iter().filter(|p| p.dot(dir) > m - 0.6).fold((f32::MAX, f32::MIN), |(lo, hi), p| (lo.min(p.dot(side)), hi.max(p.dot(side))));
    let (a, b) = (dir * m + side * lo, dir * m + side * hi);
    if out_normal(a, b).dot(dir) > 0.0 { (a, b) } else { (b, a) }
}

/// Keeps the part of a polygon where `p·n <= d` (Sutherland-Hodgman against one half-plane).
fn clip(poly: &[Vec2], n: Vec2, d: f32) -> Vec<Vec2> {
    let mut out = Vec::new();
    let m = poly.len();
    for i in 0..m {
        let (a, b) = (poly[i], poly[(i + 1) % m]);
        let (da, db) = (a.dot(n) - d, b.dot(n) - d);
        if da <= 0.0 {
            out.push(a);
        }
        if (da <= 0.0) != (db <= 0.0) {
            out.push(a + (b - a) * (da / (da - db)));
        }
    }
    out.dedup_by(|a, b| a.distance_squared(*b) < 1e-4);
    out
}

/// The direction of a right-angled outline's walls: the length-weighted mean edge angle modulo
/// 90 degrees. Returns the one of the two wall directions along which the outline is longer.
fn wall_axis(ring: &[Vec2]) -> Vec2 {
    let n = ring.len();
    let mut acc = Vec2::ZERO;
    for i in 0..n {
        let d = ring[(i + 1) % n] - ring[i];
        let a = d.y.atan2(d.x) * 4.0;
        acc += Vec2::new(a.cos(), a.sin()) * d.length();
    }
    let ang = acc.y.atan2(acc.x) / 4.0;
    let u = Vec2::new(ang.cos(), ang.sin());
    let extent = |v: Vec2| {
        let (lo, hi) = ring.iter().fold((f32::MAX, f32::MIN), |(lo, hi), p| (lo.min(p.dot(v)), hi.max(p.dot(v))));
        hi - lo
    };
    if extent(u) >= extent(perp(u)) { u } else { perp(u) }
}

/// Ring moved outwards by `d` (inwards if negative), with mitred corners.
fn offset_ring(ring: &[Vec2], d: f32) -> Vec<Vec2> {
    let n = ring.len();
    (0..n)
        .map(|i| {
            let (p, c, q) = (ring[(i + n - 1) % n], ring[i], ring[(i + 1) % n]);
            let (n1, n2) = (out_normal(p, c), out_normal(c, q));
            let m = (n1 + n2).normalize_or_zero();
            c + m * (d / m.dot(n1).max(0.4))
        })
        .collect()
}

/// Pixel font for the signs: 5 rows, 3 columns (4 for N, 5 for M, W and a few symbols).
/// Polish letters use their base glyph plus the accent from `accent`.
pub(crate) fn glyph(ch: char) -> [&'static str; 5] {
    match ch {
        'P' => ["111", "101", "111", "100", "100"],
        'O' | 'Ó' | '0' => ["111", "101", "101", "101", "111"],
        'L' => ["100", "100", "100", "100", "111"],
        'Ł' => ["100", "100", "110", "100", "111"],
        'I' => ["111", "010", "010", "010", "111"],
        'T' => ["111", "010", "010", "010", "010"],
        'E' | 'Ę' => ["111", "100", "110", "100", "111"],
        'C' | 'Ć' => ["111", "100", "100", "100", "111"],
        'H' => ["101", "101", "111", "101", "101"],
        'N' | 'Ń' => ["1001", "1101", "1011", "1001", "1001"],
        'K' => ["101", "110", "100", "110", "101"],
        'A' | 'Ą' => ["010", "101", "111", "101", "101"],
        'S' | 'Ś' | '5' => ["111", "100", "111", "001", "111"],
        'Z' | 'Ż' | 'Ź' => ["111", "001", "010", "100", "111"],
        'R' => ["110", "101", "110", "101", "101"],
        'U' => ["101", "101", "101", "101", "111"],
        'J' => ["001", "001", "001", "101", "111"],
        'B' => ["110", "101", "110", "101", "110"],
        'D' => ["110", "101", "101", "101", "110"],
        'F' => ["111", "100", "110", "100", "100"],
        'G' => ["111", "100", "101", "101", "111"],
        'M' => ["10001", "11011", "10101", "10001", "10001"],
        'Q' => ["111", "101", "101", "110", "011"],
        'V' => ["101", "101", "101", "101", "010"],
        'W' => ["10001", "10001", "10101", "10101", "01010"],
        'X' => ["101", "101", "010", "101", "101"],
        'Y' => ["101", "101", "010", "010", "010"],
        '1' => ["010", "110", "010", "010", "111"],
        '2' => ["111", "001", "111", "100", "111"],
        '3' => ["111", "001", "011", "001", "111"],
        '4' => ["101", "101", "111", "001", "001"],
        '6' => ["111", "100", "111", "101", "111"],
        '7' => ["111", "001", "001", "010", "010"],
        '8' => ["111", "101", "111", "101", "111"],
        '9' => ["111", "101", "111", "001", "111"],
        '*' => ["10101", "01110", "11111", "01110", "10101"],
        '♥' => ["01010", "11111", "11111", "01110", "00100"],
        '!' => ["1", "1", "1", "0", "1"],
        '.' => ["0", "0", "0", "0", "1"],
        '-' => ["000", "000", "111", "000", "000"],
        '&' => ["010", "101", "010", "101", "011"],
        _ => ["000", "000", "000", "000", "000"],
    }
}

/// Extra pixel (column, row; row -1 is above the letter, 5 below it) for Polish letters.
fn accent(ch: char) -> Option<(usize, i32)> {
    match ch {
        'Ń' => Some((2, -1)),
        'Ó' | 'Ś' | 'Ć' | 'Ź' => Some((2, -1)),
        'Ż' => Some((1, -1)),
        'Ą' | 'Ę' => Some((2, 5)),
        _ => None,
    }
}

/// Glowing letters centred on the wall edge a->b (outward side), centred at height `y`.
/// The letter height is reduced to fit `max_w` of the edge.
pub(crate) fn lettering(mb: &mut MeshBuilder, glow: &mut MeshBuilder, a: Vec2, b: Vec2, y: f32, letter_h: f32, text: &str, col: [u8; 3]) {
    let len = a.distance(b);
    let width = |ch: char| glyph(ch)[0].len() as f32 + 1.0;
    let cols = text.chars().map(width).sum::<f32>() - 1.0;
    let px = (letter_h / 5.0).min(len * 0.86 / cols);
    // seen from outside, text runs from b towards a
    let r = (a - b) / len.max(1e-3);
    let nrm = out_normal(a, b);
    let mid = (a + b) * 0.5 + nrm * 0.12;
    let start = mid - r * (cols * px * 0.5);
    let r3 = Vec3::new(r.x, 0.0, r.y);
    let top = y + px * 2.5;
    let s = px * 0.86;
    let mut x0 = 0.0;
    for ch in text.chars() {
        let rows = glyph(ch);
        let mut pixels: Vec<(usize, i32)> = Vec::new();
        for (k, row) in rows.iter().enumerate() {
            for (j, bit) in row.chars().enumerate() {
                if bit == '1' {
                    pixels.push((j, k as i32));
                }
            }
        }
        if let Some(p) = accent(ch) {
            pixels.push(p);
        }
        let x = x0;
        x0 += width(ch);
        for (j, k) in pixels {
            let p = start + r * ((x + j as f32 + 0.5) * px);
            let cy = top - (k as f32 + 0.5) * px;
            let c = v3(p, cy);
            mb.quad_m([c - r3 * (s * 0.5) - Vec3::Y * (s * 0.5), c + r3 * (s * 0.5) - Vec3::Y * (s * 0.5), c + r3 * (s * 0.5) + Vec3::Y * (s * 0.5), c - r3 * (s * 0.5) + Vec3::Y * (s * 0.5)], [col; 4], MAT_GLOW);
        }
    }
    let halo = [col[0] / 5, col[1] / 5, col[2] / 5];
    glow.glow_fan(v3(mid + nrm * 0.3, y), r3 * (cols * px * 0.6), Vec3::Y * (px * 6.0), halo, MAT_ADD);
}

/// Letters on a plain band standing 0.3 m off the wall, so they do not mix with the windows.
fn sign_band(mb: &mut MeshBuilder, glow: &mut MeshBuilder, a: Vec2, b: Vec2, y: f32, letter_h: f32, text: &str, col: [u8; 3], band: [u8; 3]) {
    let len = a.distance(b);
    let d = (b - a) / len.max(1e-3);
    let nrm = out_normal(a, b);
    // the same letter size as lettering() picks
    let cols = text.chars().map(|ch| glyph(ch)[0].len() as f32 + 1.0).sum::<f32>() - 1.0;
    let px = (letter_h / 5.0).min(len * 0.86 / cols);
    let half_w = (cols * px * 0.5 + px * 2.0).min(len * 0.5 - 0.2);
    let half_h = px * 4.0;
    obox(mb, (a + b) * 0.5 + nrm * 0.17, d, half_w, 0.15, y - half_h, y + half_h, band, None);
    lettering(mb, glow, a + nrm * 0.24, b + nrm * 0.24, y, letter_h, text, col);
}

/// Antenna masts with red lights on a roof.
fn antennas(mb: &mut MeshBuilder, glow: &mut MeshBuilder, c: Vec2, e: Vec2, y: f32) {
    for (k, h) in [(-1.0f32, 6.5f32), (0.0, 8.0), (1.0, 5.5)] {
        let p = c + e * (k * 2.6);
        mb.beam(v3(p, y), v3(p, y + h), 0.09, STEEL);
        for s in [-1.0f32, 1.0] {
            let pan = p + perp(e) * (0.35 * s);
            mb.cuboid(v3(pan, y + h - 2.2) - Vec3::new(0.12, 0.0, 0.12), v3(pan, y + h - 0.6) + Vec3::new(0.12, 0.0, 0.12), [214, 216, 222], true);
        }
        mb.glow_box(v3(p, y + h) - Vec3::splat(0.14), v3(p, y + h + 0.28) + Vec3::splat(0.14), [255, 30, 40]);
        glow.glow_fan(v3(p, y + h + 0.1), Vec3::X * 1.4, Vec3::Y * 1.4, [90, 6, 12], MAT_ADD);
    }
}

// ------------------------------------------------------------------ Śniadeckich 2

const MAIN_FLOOR: f32 = 3.4;

fn main_building(mb: &mut MeshBuilder, glow: &mut MeshBuilder, outer: &[Vec2]) {
    // The OSM outline covers both slabs and the pavilion between them. Split it along the
    // building's own wall grid where B meets the slabs: the walls between them stand 39.6 m from
    // the north end and 38.6 m from the south end (measured from the outline). The cuts go
    // 0.35-0.4 m into the slabs: the OSM walls there wobble by up to 10 cm, and a cut inside
    // that wobble would split a wall lengthwise into a full-height sliver. B owns the steps
    // where it meets the slabs. The axis points south, towards slab A.
    let mut ax = wall_axis(outer);
    if ax.y < 0.0 {
        ax = -ax;
    }
    let ay = perp(ax); // points west-south-west, the front with the entrance plaza
    let (lo, hi) = outer.iter().fold((f32::MAX, f32::MIN), |(lo, hi), p| (lo.min(p.dot(ax)), hi.max(p.dot(ax))));
    let (t1, t2) = (lo + 39.2, hi - 38.25);
    let part_c = clip(outer, ax, t1);
    let part_a = clip(outer, -ax, -t2);
    let part_b = clip(&clip(outer, -ax, -t1), ax, t2);
    let h = 8.0 * MAIN_FLOOR;

    for (ring, is_a) in [(&part_a, true), (&part_c, false)] {
        let Some((ring, _, _)) = normalise(ring, &[]) else { continue };
        // red ground floor, cream upper floors
        walls(mb, &ring, 0.0, MAIN_FLOOR, PLINTH_RED, Facade::Brick, MAIN_FLOOR);
        let rc = geom::centroid(&ring);
        let (sa, sb) = facing_edge(&ring, ay);
        let d = (sb - sa).normalize_or_zero();
        let front = out_normal(sa, sb);
        if is_a {
            // cream, with a gold-glazed stair strip on the front near the south end
            walls(mb, &ring, MAIN_FLOOR, h, CREAM, Facade::Prefab, MAIN_FLOOR);
            let toward_south = if d.dot(ax) > 0.0 { d } else { -d };
            let strip = (sa + sb) * 0.5 + toward_south * (sa.distance(sb) * 0.28) + front * 0.25;
            obox(mb, strip, d, 1.6, 0.35, MAIN_FLOOR, h + 0.6, GOLD_GLASS, Some(Facade::Glass));
            obox(mb, rc, ax, 3.0, 2.2, h, h + 2.6, CREAM, None); // lift machine room
        } else {
            // pale yellow, with a green-grey band and lower floors, the name in gold letters on
            // the north facade, a glazed stair shaft on the front and antennas on the roof
            walls(mb, &ring, MAIN_FLOOR, 4.0 * MAIN_FLOOR, GREEN_GREY, Facade::Prefab, MAIN_FLOOR);
            walls(mb, &ring, 4.0 * MAIN_FLOOR, 5.0 * MAIN_FLOOR, PALE_YELLOW, Facade::Prefab, MAIN_FLOOR);
            walls(mb, &ring, 5.0 * MAIN_FLOOR, 6.0 * MAIN_FLOOR, GREEN_GREY, Facade::Prefab, MAIN_FLOOR);
            walls(mb, &ring, 6.0 * MAIN_FLOOR, h, PALE_YELLOW, Facade::Prefab, MAIN_FLOOR);
            let (ea, eb) = facing_edge(&ring, -ax);
            sign_band(mb, glow, ea, eb, h - 1.4, 1.5, NAME, SIGN_GOLD, PALE_YELLOW);
            let mid = (sa + sb) * 0.5 + front * 0.3;
            obox(mb, mid, d, 1.8, 0.7, MAIN_FLOOR, h + 2.4, [92, 112, 140], Some(Facade::Glass));
            antennas(mb, glow, rc - front * 4.0, ax, h);
        }
        roof(mb, &ring, &[], h, ROOF_GREY);
        parapet(mb, &ring, h, 0.8, if is_a { CREAM } else { PALE_YELLOW });
        // soft floodlight on the facades
        glow.glow_fan(v3(rc + ay * 12.0, h * 0.45), Vec3::new(ax.x, 0.0, ax.y) * 14.0, Vec3::Y * (h * 0.5), [26, 22, 34], MAT_ADD);
    }

    // B: the low dark-glass entrance pavilion with the lit sign and a glass canopy
    if let Some((ring, _, _)) = normalise(&part_b, &[]) {
        let hb = 8.4;
        walls(mb, &ring, 0.0, hb, DARK_GLASS, Facade::Glass, 4.2);
        roof(mb, &ring, &[], hb, ROOF_GREY);
        let on_cut = |p: Vec2| (p.dot(ax) - t1).abs() < 0.02 || (p.dot(ax) - t2).abs() < 0.02;
        parapet_except(mb, &ring, hb, 0.5, [86, 90, 102], &|a, b| on_cut(a) && on_cut(b));
        let (fa, fb) = front_span(&ring, ay);
        let d = (fb - fa).normalize_or_zero();
        let nrm = out_normal(fa, fb);
        let mid = (fa + fb) * 0.5;
        let len = fa.distance(fb);
        // sign box above the entrance: the name in white letters, under it the blue
        // "REKRUTACJA" board, and fairy lights along the top. The letters sit just in front
        // of the box face (0.45 m out from the wall).
        obox(mb, mid + nrm * 0.25, d, len * 0.46, 0.2, 4.7, 8.2, [44, 48, 60], None);
        lettering(mb, glow, fa + nrm * 0.36, fb + nrm * 0.36, 7.25, 1.2, NAME, SIGN_WHITE);
        let board = mid + nrm * 0.47;
        let (d3, up) = (Vec3::new(d.x, 0.0, d.y), Vec3::Y);
        let (bw, by0, by1) = (3.6, 5.05, 6.35);
        let bc = v3(board, 0.0);
        mb.quad_m([bc + d3 * bw + up * by0, bc - d3 * bw + up * by0, bc - d3 * bw + up * by1, bc + d3 * bw + up * by1], [[34, 86, 196]; 4], MAT_GLOW);
        lettering(mb, glow, fa + nrm * 0.38, fb + nrm * 0.38, 5.7, 0.85, "REKRUTACJA", [255, 255, 255]);
        let mut s = -len * 0.46;
        while s <= len * 0.46 {
            let p = v3(mid + nrm * 0.5 + d * s, 8.35);
            mb.glow_box(p - Vec3::splat(0.07), p + Vec3::splat(0.07), [236, 244, 255]);
            s += 0.7;
        }
        // glass canopy on slender columns
        let (cl, cd) = ((len * 0.34).min(9.0), 3.6);
        let cc = mid + nrm * (cd + 0.1); // clear of the wall, so their faces do not fight
        obox(mb, cc, d, cl, cd, 4.2, 4.45, [150, 186, 206], None);
        for sx in [-1.0f32, -0.33, 0.33, 1.0] {
            let p = cc + d * (cl * sx) + nrm * (cd - 0.3);
            mb.beam(v3(p, 0.0), v3(p, 4.2), 0.1, STEEL);
        }
        // warm light from the glazed lobby onto the plaza
        glow.glow_fan(v3(mid + nrm * 3.0, 0.4), Vec3::new(d.x, 0.0, d.y) * (len * 0.5), Vec3::new(nrm.x, 0.0, nrm.y) * 5.0, [70, 58, 40], MAT_ADD);
        glow.glow_fan(v3(mid + nrm * 0.5, 4.0), Vec3::new(d.x, 0.0, d.y) * (len * 0.5), Vec3::Y * 3.5, [40, 36, 30], MAT_ADD);
    }
}

/// The pavilions D-I: colours from the campus illustration and photographs.
fn pavilion(mb: &mut MeshBuilder, glow: &mut MeshBuilder, outer: &[Vec2], holes: &[Vec<Vec2>], letter: char, levels: Option<f32>) {
    let floors = levels.unwrap_or(if matches!(letter, 'H' | 'I') { 4.0 } else { 3.0 });
    let fh = 3.8;
    let h = floors * fh;
    let (wall, facade) = match letter {
        'E' => (TIMBER, Facade::Modernist),
        'G' | 'I' => (ORANGE, Facade::Modernist),
        _ => (WHITE, Facade::Prefab),
    };
    // H stands on a dark ground floor
    let y0 = if letter == 'H' {
        walls(mb, outer, 0.0, fh, DARK_GREY, Facade::Glass, fh);
        fh
    } else {
        0.0
    };
    walls(mb, outer, y0, h, wall, facade, fh);
    for hole in holes {
        walls(mb, hole, 0.0, h, wall, facade, fh);
    }
    roof(mb, outer, holes, h, ROOF_GREY);
    parapet(mb, outer, h, 0.6, if wall == WHITE { [214, 216, 220] } else { wall });
    let f = Frame::of(outer);
    // maroon roof band (roof:colour on E and F; the illustration shows it on all six)
    obox(mb, f.c, f.e, (f.hl - 4.0).max(2.0), f.hw * 0.34, h, h + 0.9, MAROON, None);
    // dark grey cladding strip and a glazed stair tower at one corner
    obox(mb, f.p(-f.hl + 4.0, 0.0), f.e, 2.0, f.hw + 0.15, 0.0, h + 0.3, DARK_GREY, None);
    let tc = f.p(f.hl - 3.2, -f.hw - 0.3);
    obox(mb, tc, f.e, 2.4, 1.1, 0.0, h + 1.6, STAIR_GLASS, Some(Facade::Glass));
    glow.glow_fan(v3(tc - f.s * 1.5, h * 0.5), Vec3::new(f.e.x, 0.0, f.e.y) * 3.5, Vec3::Y * (h * 0.55), [30, 52, 74], MAT_ADD);
    // steel frame with air-handling units on the roof
    let pc = f.p(-f.hl * 0.45, f.hw * 0.55);
    let s = perp(f.e);
    let (a, b, top) = (4.0, 2.4, h + 2.8);
    let corners = [pc - f.e * a - s * b, pc + f.e * a - s * b, pc + f.e * a + s * b, pc - f.e * a + s * b];
    for i in 0..4 {
        mb.beam(v3(corners[i], h), v3(corners[i], top), 0.08, STEEL);
        mb.beam(v3(corners[i], top), v3(corners[(i + 1) % 4], top), 0.07, STEEL);
    }
    for k in -3..=3 {
        let x = pc + f.e * (k as f32 * a / 3.5);
        mb.beam(v3(x - s * b, top), v3(x + s * b, top), 0.04, STEEL);
    }
    for k in [-1.0f32, 1.0] {
        let u = pc + f.e * (k * 1.8);
        mb.cuboid(v3(u, h) - Vec3::new(1.0, 0.0, 0.9), v3(u, h + 1.5) + Vec3::new(1.0, 0.0, 0.9), [206, 208, 214], true);
    }
}

/// Glazed footbridge between pavilions, one storey above the ground, with diagonal timber trusses.
fn footbridge(mb: &mut MeshBuilder, outer: &[Vec2]) {
    // shrink a little, so the ends do not lie in the pavilion walls (z-fighting)
    let outer = &offset_ring(outer, -0.12);
    let (y0, y1) = (3.8, 7.6);
    walls(mb, outer, y0, y1, [206, 214, 222], Facade::Glass, y1 - y0);
    roof(mb, outer, &[], y1, [176, 180, 190]);
    let under = shade([150, 150, 160], -Vec3::Y);
    for t in geom::triangulate(outer, &[]) {
        mb.tri(v3(t[0], y0), v3(t[2], y0), v3(t[1], y0), under);
    }
    let n = outer.len();
    for i in 0..n {
        let (a, b) = (outer[i], outer[(i + 1) % n]);
        let len = a.distance(b);
        if len < 4.0 {
            continue;
        }
        let d = (b - a) / len;
        let off = out_normal(a, b) * 0.14;
        let steps = (len / 3.0).floor() as i32;
        let step = len / steps as f32;
        for k in 0..steps {
            let (p, q) = (a + d * (k as f32 * step) + off, a + d * ((k + 1) as f32 * step) + off);
            if k % 2 == 0 {
                mb.beam(v3(p, y0 + 0.2), v3(q, y1 - 0.2), 0.07, [182, 128, 72]);
            } else {
                mb.beam(v3(p, y1 - 0.2), v3(q, y0 + 0.2), 0.07, [182, 128, 72]);
            }
        }
    }
}

/// Hala Widowiskowo-Sportowa: a glazed ground floor under an outward-leaning grey facade with a
/// pattern of dark grey and red rectangles, edged in white.
fn sports_hall(mb: &mut MeshBuilder, glow: &mut MeshBuilder, outer: &[Vec2]) {
    let (yb, yt) = (4.5, 15.0);
    let inner = offset_ring(outer, -1.8);
    walls(mb, &inner, 0.0, yb, [56, 62, 78], Facade::Glass, yb);
    roof(mb, outer, &[], yt, [120, 122, 132]);
    let n = outer.len();
    let lerp3 = |a: Vec3, b: Vec3, t: f32| a + (b - a) * t;
    for i in 0..n {
        let j = (i + 1) % n;
        let (a0, b0, a1, b1) = (v3(inner[i], yb), v3(inner[j], yb), v3(outer[i], yt), v3(outer[j], yt));
        let len = outer[i].distance(outer[j]);
        if len < 0.2 {
            continue;
        }
        let nrm = (b0 - a0).cross(a1 - a0).normalize_or_zero();
        let nrm = if nrm.dot(Vec3::new(out_normal(outer[i], outer[j]).x, 0.0, out_normal(outer[i], outer[j]).y)) < 0.0 { -nrm } else { nrm };
        mb.quad([a0, b0, b1, a1], shade([150, 152, 162], nrm));
        // soffit under the overhang
        mb.quad([a0, v3(outer[i], yb), v3(outer[j], yb), b0], shade([206, 206, 212], -Vec3::Y));
        // white edges at the top and the bottom of the leaning facade
        let at = |u: f32, v: f32| lerp3(lerp3(a0, b0, u), lerp3(a1, b1, u), v) + nrm * 0.04;
        for (v0, v1) in [(0.0, 0.06), (0.94, 1.0)] {
            mb.quad([at(0.0, v0), at(1.0, v0), at(1.0, v1), at(0.0, v1)], shade([240, 240, 244], nrm));
        }
        // the "pixel" pattern: rows of dark grey and red rectangles
        let cells = (len / 1.4).floor().max(1.0) as i32;
        for row in 0..8 {
            let (v0, v1) = (0.12 + row as f32 * 0.1, 0.12 + row as f32 * 0.1 + 0.055);
            let mut k = 0;
            while k < cells {
                let h = geom::hash01(i as f32 * 7.3 + k as f32, row as f32, 77);
                let (run, col) = if h < 0.3 {
                    (1 + (h * 10.0) as i32 % 3, DARK_GREY)
                } else if h < 0.36 {
                    (1, [204, 40, 52])
                } else {
                    k += 1;
                    continue;
                };
                let (u0, u1) = (k as f32 / cells as f32, ((k + run).min(cells)) as f32 / cells as f32);
                mb.quad([at(u0, v0), at(u1, v0), at(u1, v1), at(u0, v1)], shade(col, nrm));
                k += run + 1;
            }
        }
    }
    // light spilling from the glazed foyer
    let (ea, eb) = facing_edge(&inner, Vec2::new(0.0, 1.0));
    let d = (eb - ea).normalize_or_zero();
    let nr = out_normal(ea, eb);
    glow.glow_fan(v3((ea + eb) * 0.5 + nr * 3.0, 0.4), Vec3::new(d.x, 0.0, d.y) * (ea.distance(eb) * 0.5), Vec3::new(nr.x, 0.0, nr.y) * 5.0, [50, 46, 60], MAT_ADD);
}

// ------------------------------------------------------------------ Racławicka 15-17

fn raclawicka(mb: &mut MeshBuilder, glow: &mut MeshBuilder, outer: &[Vec2], holes: &[Vec<Vec2>], name: &str, levels: Option<f32>) {
    // storeys as drawn in the university's campus illustration
    let (floors, fh) = match name {
        "A" | "B" | "C" => (3.0, 3.5),
        "H" => (4.0, 3.5),
        "A1" => (2.0, 4.0),
        "D" => (4.0, 3.4),
        "E" => (2.0, 4.2),
        "M" => (3.0, 3.6),
        "W" => (3.0, 4.4),
        _ => (2.0, 3.5),
    };
    let h = levels.unwrap_or(floors) * fh;
    let facade = if name == "W" { Facade::Industrial } else { Facade::Prefab };
    walls(mb, outer, 0.0, h, R_WALL, facade, fh);
    for hole in holes {
        walls(mb, hole, 0.0, h, R_WALL, facade, fh);
    }
    roof(mb, outer, holes, h, R_ROOF);
    parapet(mb, outer, h, 0.45, R_COPING);
    let f = Frame::of(outer);
    let e3 = Vec3::new(f.e.x, 0.0, f.e.y);
    match name {
        "A1" => {
            // the library entrance: a colonnade under a flat canopy along the long side
            let (a, b) = facing_edge(outer, Vec2::new(0.0, 1.0));
            let d = (b - a).normalize_or_zero();
            let nr = out_normal(a, b);
            let len = a.distance(b);
            let mut s = 2.0;
            while s < len - 1.5 {
                let p = a + d * s + nr * 2.4;
                mb.frustum(p, 0.3, 0.3, 0.0, 4.0, 8, 0.0, [240, 236, 226], None);
                s += 3.2;
            }
            obox(mb, (a + b) * 0.5 + nr * 1.5, d, len * 0.5, 1.5, 4.0, 4.4, [240, 236, 226], None);
            glow.glow_fan(v3((a + b) * 0.5 + nr * 1.5, 0.3), Vec3::new(d.x, 0.0, d.y) * (len * 0.5), Vec3::new(nr.x, 0.0, nr.y) * 2.5, [60, 50, 34], MAT_ADD);
        }
        "D" => {
            // external stair gallery at the north end
            let (a, b) = facing_edge(outer, Vec2::new(0.0, -1.0));
            let d = (b - a).normalize_or_zero();
            let nr = out_normal(a, b);
            let gc = (a + b) * 0.5 + nr * 1.6;
            let hw = (a.distance(b) * 0.4).min(7.0);
            for sx in [-1.0f32, 1.0] {
                for sy in [-1.0f32, 1.0] {
                    let p = gc + d * (hw * sx) + nr * (1.4 * sy);
                    mb.beam(v3(p, 0.0), v3(p, h), 0.1, STEEL);
                }
            }
            let mut y = fh;
            while y < h + 0.1 {
                obox(mb, gc, d, hw, 1.4, y - 0.2, y, [170, 172, 182], None);
                mb.beam(v3(gc + d * hw + nr * 1.4, y + 1.0), v3(gc - d * hw + nr * 1.4, y + 1.0), 0.04, STEEL);
                y += fh;
            }
        }
        "E" => {
            // a long roof lantern over the hall
            obox(mb, f.c, f.e, (f.hl - 4.0).max(2.0), f.hw * 0.28, h, h + 2.2, [200, 206, 216], Some(Facade::Glass));
            glow.glow_fan(v3(f.c, h + 2.6), e3 * (f.hl - 4.0), Vec3::new(f.s.x, 0.0, f.s.y) * (f.hw * 0.5), [28, 34, 44], MAT_ADD);
        }
        "M" | "W" => {
            // green fins on the east facade
            let (a, b) = facing_edge(outer, Vec2::new(1.0, 0.3).normalize());
            let d = (b - a).normalize_or_zero();
            let nr = out_normal(a, b);
            let len = a.distance(b);
            let mut s = 1.0;
            while s < len - 0.5 {
                obox(mb, a + d * s + nr * 0.2, d, 0.25, 0.2, 0.0, h + 0.3, FIN_GREEN, None);
                s += 2.2;
            }
        }
        _ => {}
    }
}

// ------------------------------------------------------------------ Kwiatkowskiego 6E

fn kw_slab(mb: &mut MeshBuilder, glow: &mut MeshBuilder, outer: &[Vec2]) {
    let fh = 3.3;
    let h = 7.0 * fh;
    walls(mb, outer, 0.0, fh, [214, 196, 152], Facade::Prefab, fh);
    walls(mb, outer, fh, h, BEIGE, Facade::Prefab, fh);
    roof(mb, outer, &[], h, ROOF_GREY);
    parapet(mb, outer, h, 0.7, BEIGE);
    // the long east facade: a stacked glazed bay near its south end and the name along the top
    let (a, b) = facing_edge(outer, Vec2::new(1.0, 0.0));
    let d = (b - a).normalize_or_zero();
    let nr = out_normal(a, b);
    let len = a.distance(b);
    let south_end = if a.y > b.y { a } else { b };
    let toward_north = if a.y > b.y { d } else { -d };
    let bay = south_end + toward_north * (len * 0.3) + nr * 0.4;
    obox(mb, bay, d, 3.4, 0.5, fh, h - fh, [238, 240, 244], Some(Facade::Glass));
    sign_band(mb, glow, a, b, h - 1.3, 1.3, NAME, SIGN_GOLD, BEIGE);
    // white pilaster strips on the south gable
    let (ga, gb) = facing_edge(outer, Vec2::new(0.0, 1.0));
    let gd = (gb - ga).normalize_or_zero();
    let gn = out_normal(ga, gb);
    for s in [0.25f32, 0.75] {
        let p = ga + (gb - ga) * s + gn * 0.15;
        obox(mb, p, gd, 0.35, 0.15, fh, h + 0.4, [246, 246, 242], None);
    }
    // white lift and stair tower with antennas at the north end
    let f = Frame::of(outer);
    let north = if f.p(f.hl, 0.0).y < f.p(-f.hl, 0.0).y { 1.0 } else { -1.0 };
    let tc = f.p(north * (f.hl - 4.0), 0.0);
    obox(mb, tc, f.e, 4.0, f.hw * 0.7, h, h + 3.2, [240, 240, 236], None);
    antennas(mb, glow, tc, f.s, h + 3.2);
}

fn kw_wing(mb: &mut MeshBuilder, outer: &[Vec2]) {
    let fh = 3.4;
    let h = 4.0 * fh;
    walls(mb, outer, 0.0, fh, [232, 224, 198], Facade::Modernist, fh);
    walls(mb, outer, fh, h, [84, 100, 132], Facade::Glass, fh);
    roof(mb, outer, &[], h, ROOF_GREY);
    parapet(mb, outer, h, 0.5, [200, 202, 210]);
    // orange panel on the west end
    let (a, b) = facing_edge(outer, Vec2::new(-1.0, 0.0));
    let nr = out_normal(a, b);
    let (p, q) = (a + nr * 0.12, b + nr * 0.12);
    mb.quad([v3(p, fh), v3(q, fh), v3(q, h), v3(p, h)], shade(ORANGE, Vec3::new(nr.x, 0.0, nr.y)));
}

fn kw_annex(mb: &mut MeshBuilder, glow: &mut MeshBuilder, outer: &[Vec2]) {
    let fh = 3.6;
    let h = 2.0 * fh;
    walls(mb, outer, 0.0, h, [238, 222, 150], Facade::Modernist, fh);
    roof(mb, outer, &[], h, ROOF_GREY);
    parapet(mb, outer, h, 0.6, [238, 222, 150]);
    // orange band along the top floor
    let n = outer.len();
    for i in 0..n {
        let (a, b) = (outer[i], outer[(i + 1) % n]);
        let nr = out_normal(a, b);
        let (p, q) = (a + nr * 0.06, b + nr * 0.06);
        mb.quad([v3(p, h - 0.9), v3(q, h - 0.9), v3(q, h - 0.1), v3(p, h - 0.1)], shade(ORANGE, Vec3::new(nr.x, 0.0, nr.y)));
    }
    // entrance portico on the south side, at the end towards the slab: a square frame with a
    // sloping blue glass canopy and steps
    let (a, b) = facing_edge(outer, Vec2::new(0.0, 1.0));
    let d = (b - a).normalize_or_zero();
    let nr = out_normal(a, b);
    let west = if a.x < b.x { a } else { b };
    let along = if a.x < b.x { d } else { -d };
    let pc = west + along * 5.0;
    let n3 = Vec3::new(nr.x, 0.0, nr.y);
    let frame_col = [240, 232, 200];
    for s in [-3.2f32, 3.2] {
        obox(mb, pc + along * s + nr * 3.6, along, 0.45, 0.45, 0.0, 7.4, frame_col, None);
    }
    obox(mb, pc + nr * 3.6, along, 3.65, 0.45, 6.6, 7.4, frame_col, None);
    let a3 = Vec3::new(along.x, 0.0, along.y);
    let c0 = v3(pc, 6.4);
    let blue = [70, 130, 200];
    mb.quad_m([c0 - a3 * 5.0, c0 + a3 * 5.0, c0 + a3 * 5.0 + n3 * 6.0 - Vec3::Y * 1.0, c0 - a3 * 5.0 + n3 * 6.0 - Vec3::Y * 1.0], [blue; 4], 0);
    for k in -4..=4 {
        let p = c0 + a3 * (k as f32 * 1.2);
        mb.beam(p, p + n3 * 6.0 - Vec3::Y * 1.0, 0.05, [60, 100, 170]);
    }
    for (k, w) in [3.4f32, 2.6, 1.8].iter().enumerate() {
        obox(mb, pc + nr * (w * 0.5 + 0.2), along, 3.0, w * 0.5, k as f32 * 0.16, (k + 1) as f32 * 0.16, [150, 84, 70], None);
    }
    glow.glow_fan(v3(pc + nr * 3.0, 0.3), a3 * 4.0, n3 * 3.5, [70, 80, 110], MAT_ADD);
}

// ------------------------------------------------------------------ "Płomienne ptaki"

/// Władysław Hasior's "Płomienne ptaki" (Flaming Birds): a row of blue birds on red two-wheeled
/// carts on top of the embankment south of the main building, unveiled in 1982 with the
/// inscription "Tym, którzy walczyli o polskość i wolność Pomorza". Centred on its OSM node.
pub fn hasior_birds(mb: &mut MeshBuilder, glow: &mut MeshBuilder, centre: Vec2) {
    // in photographs the row runs along the top of the slope, north-west to south-east
    let dir = Vec2::new(1.0, 0.8).normalize();
    let start = centre - dir * (5.5 * 5.5);
    let side = perp(dir);
    let red = [212, 40, 60];
    let blue = [56, 140, 236];
    for k in 0..12 {
        let p = start + dir * (k as f32 * 5.5);
        let fwd = side; // the carts point down the slope
        let f3 = Vec3::new(fwd.x, 0.0, fwd.y);
        let axle = Vec3::new(dir.x, 0.0, dir.y);
        let r = 0.85;
        let hub = v3(p, r);
        // two spoked wheels
        for s in [-0.7f32, 0.7] {
            let c = hub + axle * s;
            let n = 12;
            for i in 0..n {
                let (a0, a1) = (i as f32 / n as f32 * std::f32::consts::TAU, (i + 1) as f32 / n as f32 * std::f32::consts::TAU);
                let q0 = c + (f3 * a0.cos() + Vec3::Y * a0.sin()) * r;
                let q1 = c + (f3 * a1.cos() + Vec3::Y * a1.sin()) * r;
                mb.beam(q0, q1, 0.05, red);
                if i % 2 == 0 {
                    mb.beam(c, q0, 0.025, red);
                }
            }
        }
        mb.beam(hub - axle * 0.7, hub + axle * 0.7, 0.05, red);
        // drawbar down to the ground
        mb.beam(hub, v3(p + fwd * 2.4, 0.15), 0.06, red);
        // the bird: a body and two swept wings
        let body0 = hub + Vec3::Y * 0.9 - f3 * 0.9;
        let body1 = hub + Vec3::Y * 1.3 + f3 * 1.3;
        mb.beam(hub, body0 + f3 * 0.6, 0.05, red);
        mb.beam(body0, body1, 0.16, blue);
        let wing_root = (body0 + body1) * 0.5;
        for s in [-1.0f32, 1.0] {
            let tip = wing_root + axle * (1.5 * s) + Vec3::Y * 0.5 - f3 * 0.6;
            mb.tri(wing_root - f3 * 0.6, wing_root + f3 * 0.5, tip, shade(blue, Vec3::Y));
        }
        mb.tri(body0, body0 - f3 * 0.6 + Vec3::Y * 0.4, body0 - f3 * 0.5 - Vec3::Y * 0.1, blue);
        // a cyan uplight for the neon night
        glow.glow_fan(v3(p, 0.2), axle * 2.0, f3 * 2.0, [10, 50, 70], MAT_ADD);
    }
}

// ------------------------------------------------------------------ neighbours on the three streets

/// Facade colour and style for ordinary buildings on Śniadeckich and Racławicka, from photographs:
/// the 5-storey prefab blocks of Osiedle Śniadeckich are painted pale yellow, peach and cream;
/// the art school (Zespół Szkół Plastycznych, Racławicka 9) is white with framed windows.
pub fn street_look(tags: &Tags, seed: f32) -> Option<(Facade, [u8; 3])> {
    let street = tags.get("addr:street").map(|s| s.as_str()).unwrap_or("");
    let b = tags.get("building").map(|s| s.as_str()).unwrap_or("");
    match (street, b) {
        ("Śniadeckich", "apartments") => {
            let pal = [[238, 218, 162], [242, 202, 172], [234, 228, 198], [228, 214, 168]];
            Some((Facade::Prefab, pal[((seed * 4.0) as usize).min(3)]))
        }
        ("Racławicka", "school") => Some((Facade::Prefab, [242, 238, 230])),
        _ => None,
    }
}
