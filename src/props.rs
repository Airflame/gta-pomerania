//! Small world detail built from OSM points and lines: the Baltic Sea (from the coastline),
//! traffic lights, bus shelters, benches, fountains, memorials, city walls and hedges,
//! piers and groynes, lattice masts, boats on large lakes and beach umbrellas. Fountain basins,
//! floating fountains, park lanterns, gazebos, artworks, busts and swans come from `park`.

use crate::geom;
use crate::osm::{tag, Area, MapData};
use crate::park::{self, Park, Parks};
use crate::render::{shade, v3, MeshBuilder, MAT_ADD, MAT_GLOW, MAT_WATER};
use crate::world::{parse_num, perp, Chunks, RoadKind, Roads};
use macroquad::math::{Vec2, Vec3};

const WOOD: [u8; 3] = [150, 110, 82];
const METAL: [u8; 3] = [70, 68, 82];
const STONE: [u8; 3] = [178, 172, 180];

fn half_width(k: RoadKind) -> f32 {
    match k {
        RoadKind::Major => 5.5,
        RoadKind::Minor => 3.3,
        _ => 2.6,
    }
}

/// Triangles of the sea north of the coastline (the coast here runs roughly west-east).
pub fn sea(data: &MapData) -> Vec<[Vec2; 3]> {
    let parts: Vec<Vec<Vec2>> = data.ways.iter().filter(|w| tag(&w.tags, "natural") == "coastline").map(|w| w.pts.clone()).collect();
    if parts.is_empty() {
        return Vec::new();
    }
    let mut chains = crate::world::join_chains(parts);
    chains.sort_by(|a, b| chain_len(b).partial_cmp(&chain_len(a)).unwrap());
    let mut chain = chains.swap_remove(0);
    if chain_len(&chain) < 2000.0 {
        return Vec::new();
    }
    if chain[0].x > chain.last().unwrap().x {
        chain.reverse();
    }
    let (first, last) = (chain[0], *chain.last().unwrap());
    let north = chain.iter().map(|p| p.y).fold(f32::MAX, f32::min) - 12000.0;
    let mut poly = chain.clone();
    poly.push(Vec2::new(last.x + 9000.0, last.y));
    poly.push(Vec2::new(last.x + 9000.0, north));
    poly.push(Vec2::new(first.x - 9000.0, north));
    poly.push(Vec2::new(first.x - 9000.0, first.y));
    geom::triangulate(&poly, &[])
}

fn chain_len(c: &[Vec2]) -> f32 {
    c.windows(2).map(|w| w[0].distance(w[1])).sum()
}

/// Lattice telecom tower / mast. Tall ones (`marked`) get red-white bands and red aviation
/// lights at three levels; ordinary mobile-phone masts are plain grey with one light on top.
pub fn lattice(mb: &mut MeshBuilder, glow: &mut MeshBuilder, c: Vec2, h: f32, marked: bool) {
    let base = (h * 0.055).clamp(1.5, 6.0);
    let top = base * 0.3;
    let seg = 6.0;
    let n = (h * 0.9 / seg).ceil() as i32;
    let body = n as f32 * seg;
    let corner = |k: i32, y: f32| {
        let t = y / body;
        let r = base + (top - base) * t;
        let a = std::f32::consts::FRAC_PI_4 + k as f32 * std::f32::consts::FRAC_PI_2;
        Vec3::new(c.x + a.cos() * r, y, c.y + a.sin() * r)
    };
    for i in 0..n {
        let (y0, y1) = (i as f32 * seg, (i + 1) as f32 * seg);
        let col = if !marked { [150, 150, 160] } else if (i / 2) % 2 == 0 { [220, 40, 50] } else { [236, 236, 240] };
        for k in 0..4 {
            let (a0, a1, b0, b1) = (corner(k, y0), corner(k, y1), corner(k + 1, y0), corner(k + 1, y1));
            mb.beam(a0, a1, 0.14, col);
            mb.beam(a1, b1, 0.06, col);
            mb.beam(a0, b1, 0.04, col);
            mb.beam(b0, a1, 0.04, col);
        }
    }
    // antenna platform and mast on top
    mb.frustum(c, top + 1.2, top + 1.2, body, body + 0.4, 8, 0.0, METAL, None);
    mb.frustum(c, 0.35, 0.25, body + 0.4, h, 8, 0.0, [236, 236, 240], None);
    let lights: &[f32] = if marked { &[0.35, 0.68, 1.0] } else { &[1.0] };
    for y in lights.iter().map(|f| if *f >= 1.0 { h - 0.2 } else { h * f }) {
        let r = if y < body { base + (top - base) * (y / body) } else { 0.4 };
        for k in 0..4 {
            let a = std::f32::consts::FRAC_PI_4 + k as f32 * std::f32::consts::FRAC_PI_2;
            let p = c + Vec2::new(a.cos(), a.sin()) * r;
            mb.glow_box(v3(p, y) - Vec3::splat(0.25), v3(p, y) + Vec3::splat(0.25), [255, 30, 40]);
        }
        glow.glow_fan(v3(c, y), Vec3::X * (r + 3.0), Vec3::Y * 3.0, [110, 8, 16], MAT_ADD);
        glow.glow_fan(v3(c, y), Vec3::Z * (r + 3.0), Vec3::Y * 3.0, [110, 8, 16], MAT_ADD);
    }
}

pub fn build(ch: &mut Chunks, data: &MapData, roads: Roads, walls: &mut Vec<(Vec2, Vec2)>, the_park: &Park) -> usize {
    let mut count = 0;
    // fountains mapped as areas (a node inside one is the same fountain) and the ponds that
    // carry floating fountains
    let basins: Vec<&Area> = data.areas.iter().filter(|a| tag(&a.tags, "amenity") == "fountain").collect();
    let ponds: Vec<&Area> = data
        .areas
        .iter()
        .filter(|a| tag(&a.tags, "natural") == "water" && geom::signed_area(&a.outer).abs() < 2.0e5)
        .collect();
    // ---- point features
    for p in &data.points {
        let t = &p.tags;
        let h = geom::hash01(p.pos.x, p.pos.y, 40);
        let mut mb = MeshBuilder::new();
        let mut glow = MeshBuilder::new();
        match (tag(t, "highway"), tag(t, "amenity"), tag(t, "historic"), tag(t, "man_made")) {
            ("traffic_signals", _, _, _) => {
                let Some((q, d, k)) = roads.nearest(p.pos, 12.0, RoadKind::drivable) else { continue };
                let side = perp(d);
                let pole = q + side * (half_width(k) + 0.8);
                traffic_light(&mut mb, &mut glow, pole, -side, d, h);
            }
            ("bus_stop", _, _, _) => {
                let Some((q, d, k)) = roads.nearest(p.pos, 15.0, RoadKind::drivable) else { continue };
                let side = perp(d);
                let at = if (p.pos - q).dot(side) >= 0.0 { 1.0 } else { -1.0 };
                let pos = q + side * at * (half_width(k) + 2.4);
                bus_shelter(&mut mb, &mut glow, pos, d, side * at, h);
            }
            (_, "bench", _, _) => bench(&mut mb, p.pos, h * std::f32::consts::TAU),
            (_, "fountain", _, _) if basins.iter().any(|a| geom::point_in_polygon(p.pos, &a.outer)) => continue,
            (_, "fountain", _, _) if park::floating(t, p.pos, &ponds) => park::floating_fountain(&mut mb, &mut glow, p.pos),
            (_, "fountain", _, _) => fountain(&mut mb, &mut glow, p.pos),
            (_, "shelter", _, _) => {
                if !park::shelter(&mut mb, p.pos, tag(t, "shelter_type"), h) {
                    continue;
                }
            }
            // Władysław Hasior's "Płomienne ptaki" at the Politechnika (1982)
            (_, _, "memorial", _) if tag(t, "artist_name").contains("Hasior") => crate::campus::hasior_birds(&mut mb, &mut glow, p.pos),
            (_, _, "memorial" | "monument", _) if park::is_bust(t) => park::bust(&mut mb, &mut glow, p.pos, h),
            (_, _, "memorial" | "monument", _) => memorial(&mut mb, &mut glow, p.pos, h, tag(t, "memorial")),
            (_, _, _, "mast" | "tower") => {
                let mut height = t.get("height").and_then(|s| parse_num(s)).unwrap_or(0.0);
                // the radio and TV tower on Góra Chełmska (87 m) has no height tag
                if tag(t, "name").to_lowercase().contains("radiowo") {
                    height = height.max(87.0);
                }
                let telecom = matches!(tag(t, "tower:type"), "communication" | "") && (height >= 30.0 || tag(t, "man_made") == "mast" || tag(t, "tower:type") == "communication");
                if !telecom {
                    continue;
                }
                // untagged masts are mostly mobile-phone masts of about 30 m
                let height = if height > 0.0 { height } else { 30.0 };
                lattice(&mut mb, &mut glow, p.pos, height, height >= 60.0);
            }
            // artworks in the Mielno resort are its own (see mielno.rs)
            _ if tag(t, "tourism") == "artwork" && !crate::mielno::in_resort(p.pos) => park::artwork(&mut mb, &mut glow, p.pos, t, h),
            _ => continue,
        }
        ch.at(p.pos).append(&mb);
        if !glow.i.is_empty() {
            ch.glow_at(p.pos).append(&glow);
        }
        count += 1;
    }

    // ---- linear features
    for w in &data.ways {
        let t = &w.tags;
        match (tag(t, "barrier"), tag(t, "man_made")) {
            ("city_wall", _) => wall_line(ch, &w.pts, t.get("height").and_then(|s| parse_num(s)).unwrap_or(6.5), 0.75, [150, 78, 58], true, walls),
            ("wall", _) => wall_line(ch, &w.pts, t.get("height").and_then(|s| parse_num(s)).unwrap_or(1.8), 0.18, [196, 182, 190], false, walls),
            ("hedge", _) => wall_line(ch, &w.pts, 1.3, 0.45, [64, 120, 70], false, walls),
            (_, "pier") => pier(ch, &w.pts, t.get("width").and_then(|s| parse_num(s)).unwrap_or(3.0)),
            (_, "breakwater" | "groyne") => groyne(ch, &w.pts),
            _ => continue,
        }
        count += 1;
    }

    // ---- lanterns along the lit paths of parks
    let parks = Parks::new(data);
    for w in &data.ways {
        if let Some(hw) = park::lit_path(&w.tags)
            && w.pts.len() >= 2
            && parks.contains(w.pts[w.pts.len() / 2])
        {
            count += park::path_lanterns(ch, &w.pts, hw);
        }
    }

    // ---- fountain basins, swans on park ponds
    for a in &basins {
        count += park::fountain_area(ch, a, the_park, walls);
    }
    for a in &ponds {
        if parks.contains(a.outer[0]) || parks.contains(geom::centroid(&a.outer)) {
            count += park::pond(ch, a);
        }
    }

    // ---- boats on large lakes, umbrellas on beaches
    for a in &data.areas {
        let natural = tag(&a.tags, "natural");
        if natural == "water" {
            let area = geom::signed_area(&a.outer).abs();
            if area > 1.0e6 {
                count += boats(ch, a, area);
            }
        } else if natural == "beach" {
            count += umbrellas(ch, a);
            count += crate::mielno::beach(ch, a);
        }
    }
    count
}

fn traffic_light(mb: &mut MeshBuilder, glow: &mut MeshBuilder, pole: Vec2, toward: Vec2, d: Vec2, h: f32) {
    mb.cuboid(v3(pole, 0.0) - Vec3::new(0.09, 0.0, 0.09), v3(pole, 5.4) + Vec3::new(0.09, 0.0, 0.09), METAL, true);
    let arm_end = pole + toward * 3.0;
    mb.beam(v3(pole, 5.3), v3(arm_end, 5.3), 0.07, METAL);
    let head = arm_end;
    let lo = v3(head, 4.2) - Vec3::new(0.22, 0.0, 0.22);
    mb.cuboid(lo, v3(head, 5.3) + Vec3::new(0.22, 0.0, 0.22), [30, 30, 36], false);
    // which lamp is on (fixed per junction): red, amber or green
    let on = if h < 0.45 { 0 } else if h < 0.55 { 1 } else { 2 };
    let cols = [[255, 30, 40], [255, 170, 20], [40, 255, 120]];
    let face = Vec3::new(-d.x, 0.0, -d.y) * 0.24;
    for (i, col) in cols.iter().enumerate() {
        let y = 5.05 - i as f32 * 0.33;
        let c = v3(head, y) + face;
        let lit = i == on;
        let cc = if lit { *col } else { [col[0] / 6, col[1] / 6, col[2] / 6] };
        mb.glow_box(c - Vec3::splat(0.11), c + Vec3::splat(0.11), cc);
        if lit {
            glow.glow_fan(c + face * 0.3, Vec3::new(d.y, 0.0, -d.x) * 1.2, Vec3::Y * 1.2, [col[0] / 3, col[1] / 3, col[2] / 3], MAT_ADD);
            glow.glow_fan(v3(head + Vec2::new(-d.x, -d.y) * 6.0, 0.45), Vec3::new(d.x, 0.0, d.y) * 5.0, Vec3::new(d.y, 0.0, -d.x) * 3.0, [col[0] / 8, col[1] / 8, col[2] / 8], MAT_ADD);
        }
    }
}

fn bus_shelter(mb: &mut MeshBuilder, glow: &mut MeshBuilder, pos: Vec2, d: Vec2, out: Vec2, h: f32) {
    let (hl, depth) = (2.0, 1.4);
    let back = pos + out * (depth * 0.5);
    let front = pos - out * (depth * 0.5);
    for s in [-1.0f32, 1.0] {
        mb.beam(v3(back + d * (hl * s), 0.3), v3(back + d * (hl * s), 2.6), 0.05, METAL);
        mb.beam(v3(front + d * (hl * s), 0.3), v3(front + d * (hl * s), 2.6), 0.05, METAL);
    }
    // glass back wall (reflective glass via the facade shader would need uv; use tinted glass colour)
    mb.quad([v3(back - d * hl, 0.5), v3(back + d * hl, 0.5), v3(back + d * hl, 2.4), v3(back - d * hl, 2.4)], [70, 110, 140]);
    // roof with a neon edge
    let roof = [v3(back - d * (hl + 0.2), 2.6), v3(back + d * (hl + 0.2), 2.6), v3(front + d * (hl + 0.2) - out * 0.3, 2.7), v3(front - d * (hl + 0.2) - out * 0.3, 2.7)];
    mb.quad(roof, shade([200, 200, 212], Vec3::Y));
    let neon = if h < 0.5 { [40, 220, 255] } else { [255, 50, 170] };
    let fl = front - out * 0.3;
    mb.quad_m([v3(fl - d * (hl + 0.2), 2.55), v3(fl + d * (hl + 0.2), 2.55), v3(fl + d * (hl + 0.2), 2.72), v3(fl - d * (hl + 0.2), 2.72)], [neon; 4], MAT_GLOW);
    // bench inside
    let bc = back - out * 0.35;
    mb.quad([v3(bc - d * 1.5, 0.75), v3(bc + d * 1.5, 0.75), v3(bc + d * 1.5 - out * 0.4, 0.75), v3(bc - d * 1.5 - out * 0.4, 0.75)], WOOD);
    // lit advertising panel at one end
    let pe = pos + d * (hl + 0.05);
    let ad = if h < 0.5 { [255, 120, 200] } else { [120, 220, 255] };
    mb.quad_m([v3(pe - out * 0.6, 0.5), v3(pe + out * 0.6, 0.5), v3(pe + out * 0.6, 2.3), v3(pe - out * 0.6, 2.3)], [ad; 4], MAT_GLOW);
    glow.glow_fan(v3(pe + d * 0.1, 1.4), Vec3::new(out.x, 0.0, out.y) * 1.6, Vec3::Y * 1.6, [ad[0] / 4, ad[1] / 4, ad[2] / 4], MAT_ADD);
    // stop sign post
    let sp = front + d * (hl + 1.0);
    mb.beam(v3(sp, 0.3), v3(sp, 2.8), 0.04, METAL);
    mb.glow_box(v3(sp, 2.5) - Vec3::new(0.25, 0.0, 0.25), v3(sp, 2.95) + Vec3::new(0.25, 0.0, 0.25), [250, 210, 60]);
}

fn bench(mb: &mut MeshBuilder, p: Vec2, a: f32) {
    let d = Vec2::new(a.cos(), a.sin());
    let s = perp(d);
    let seat = [v3(p - d * 0.9, 0.45), v3(p + d * 0.9, 0.45), v3(p + d * 0.9 + s * 0.45, 0.45), v3(p - d * 0.9 + s * 0.45, 0.45)];
    mb.quad(seat, shade(WOOD, Vec3::Y));
    mb.quad([v3(p - d * 0.9 + s * 0.45, 0.45), v3(p + d * 0.9 + s * 0.45, 0.45), v3(p + d * 0.9 + s * 0.5, 0.95), v3(p - d * 0.9 + s * 0.5, 0.95)], shade(WOOD, Vec3::new(-s.x, 0.4, -s.y)));
    for k in [-0.8f32, 0.8] {
        mb.beam(v3(p + d * k, 0.0), v3(p + d * k, 0.45), 0.04, METAL);
    }
}

fn fountain(mb: &mut MeshBuilder, glow: &mut MeshBuilder, p: Vec2) {
    let r = 3.2;
    mb.frustum(p, r, r, 0.0, 0.6, 12, 0.0, STONE, None);
    mb.frustum(p, r - 0.3, r - 0.3, 0.0, 0.6, 12, 0.0, STONE, None);
    // water surface
    let n = 12u32;
    let base = mb.vert_m(v3(p, 0.5), [72, 112, 150], MAT_WATER, [0.0, -1.0]);
    for k in 0..n {
        let a = k as f32 / n as f32 * std::f32::consts::TAU;
        mb.vert_m(v3(p + Vec2::new(a.cos(), a.sin()) * (r - 0.3), 0.5), [72, 112, 150], MAT_WATER, [0.0, -1.0]);
    }
    for k in 0..n {
        mb.i.extend_from_slice(&[base, base + 1 + k, base + 1 + (k + 1) % n]);
    }
    mb.frustum(p, 0.4, 0.3, 0.5, 1.6, 8, 0.0, STONE, None);
    // lit jets
    for (k, col) in [[60, 200, 255], [255, 80, 200], [60, 200, 255]].iter().enumerate() {
        let a = k as f32 * 2.1;
        let ax = Vec3::new(a.cos(), 0.0, a.sin()) * 0.9;
        glow.glow_fan(v3(p, 2.6), ax, Vec3::Y * 2.2, [col[0] / 2, col[1] / 2, col[2] / 2], MAT_ADD);
    }
    glow.glow_fan(v3(p, 0.56), Vec3::X * (r - 0.3), Vec3::Z * (r - 0.3), [20, 60, 90], MAT_ADD);
}

fn memorial(mb: &mut MeshBuilder, glow: &mut MeshBuilder, p: Vec2, h: f32, kind: &str) {
    mb.cuboid(v3(p, 0.0) - Vec3::new(1.0, 0.0, 1.0), v3(p, 0.5) + Vec3::new(1.0, 0.0, 1.0), STONE, true);
    match kind {
        "plaque" | "stone" | "stolperstein" => {
            mb.cuboid(v3(p, 0.5) - Vec3::new(0.6, 0.0, 0.25), v3(p, 1.6) + Vec3::new(0.6, 0.0, 0.25), [150, 146, 156], true);
        }
        _ if h < 0.5 => {
            // obelisk
            mb.frustum(p, 0.7, 0.45, 0.5, 6.5, 4, std::f32::consts::FRAC_PI_4, STONE, None);
            mb.frustum(p, 0.45, 0.0, 6.5, 7.3, 4, std::f32::consts::FRAC_PI_4, STONE, None);
        }
        _ => {
            // statue on a pedestal
            mb.cuboid(v3(p, 0.5) - Vec3::new(0.6, 0.0, 0.6), v3(p, 2.6) + Vec3::new(0.6, 0.0, 0.6), STONE, true);
            let bronze = [90, 110, 96];
            mb.frustum(p, 0.35, 0.3, 2.6, 4.2, 6, 0.0, bronze, None);
            mb.frustum(p, 0.2, 0.2, 4.2, 4.6, 6, 0.0, bronze, None);
        }
    }
    glow.glow_fan(v3(p, 3.0), Vec3::X * 2.0, Vec3::Y * 3.5, [40, 30, 60], MAT_ADD);
    glow.glow_fan(v3(p, 3.0), Vec3::Z * 2.0, Vec3::Y * 3.5, [40, 30, 60], MAT_ADD);
}

/// A wall, city wall or hedge along a polyline. City walls get battlements and collision.
fn wall_line(ch: &mut Chunks, pts: &[Vec2], h: f32, half: f32, col: [u8; 3], battlements: bool, walls: &mut Vec<(Vec2, Vec2)>) {
    for w in pts.windows(2) {
        let (a, b) = (w[0], w[1]);
        let len = a.distance(b);
        if len < 0.05 {
            continue;
        }
        let d = (b - a) / len;
        let s = perp(d) * half;
        let mb = ch.at((a + b) * 0.5);
        let ring = [a - s, b - s, b + s, a + s];
        for i in 0..4 {
            let (p, q) = (ring[i], ring[(i + 1) % 4]);
            let n = crate::buildings::out_normal(p, q);
            mb.quad([v3(p, 0.0), v3(q, 0.0), v3(q, h), v3(p, h)], shade(col, Vec3::new(-n.x, 0.0, -n.y)));
        }
        mb.quad([v3(ring[0], h), v3(ring[1], h), v3(ring[2], h), v3(ring[3], h)], shade(col, Vec3::Y));
        if battlements {
            let mut t = 0.4;
            while t < len - 0.4 {
                let c = a + d * t;
                mb.cuboid(Vec3::new(c.x - 0.35, h, c.y - 0.35), Vec3::new(c.x + 0.35, h + 0.8, c.y + 0.35), col, true);
                t += 1.6;
            }
            walls.push((a, b));
        }
    }
}

fn pier(ch: &mut Chunks, pts: &[Vec2], width: f32) {
    let deck_y = 1.4;
    let hw = width * 0.5;
    let mut acc = 0.0;
    for w in pts.windows(2) {
        let (a, b) = (w[0], w[1]);
        let len = a.distance(b);
        if len < 0.05 {
            continue;
        }
        let d = (b - a) / len;
        let s = perp(d) * hw;
        {
            let mb = ch.at((a + b) * 0.5);
            mb.quad([v3(a - s, deck_y), v3(b - s, deck_y), v3(b + s, deck_y), v3(a + s, deck_y)], shade(WOOD, Vec3::Y));
            mb.quad([v3(a - s, deck_y - 0.3), v3(b - s, deck_y - 0.3), v3(b + s, deck_y - 0.3), v3(a + s, deck_y - 0.3)], shade(WOOD, -Vec3::Y));
            for sg in [-1.0f32, 1.0] {
                let e = s * sg;
                mb.quad([v3(a + e, deck_y - 0.3), v3(b + e, deck_y - 0.3), v3(b + e, deck_y), v3(a + e, deck_y)], WOOD);
                mb.beam(v3(a + e, deck_y + 1.0), v3(b + e, deck_y + 1.0), 0.04, [230, 226, 220]);
            }
        }
        let mut t = 0.0;
        while t < len {
            let p = a + d * t;
            let mb = ch.at(p);
            for sg in [-1.0f32, 1.0] {
                mb.beam(v3(p + s * sg, -1.0), v3(p + s * sg, deck_y + 1.0), 0.12, [120, 92, 70]);
            }
            if acc + t > 14.0 {
                acc = -t;
                // lamp with a pool of light on the deck
                let lp = p + s;
                mb.beam(v3(lp, deck_y), v3(lp, deck_y + 3.6), 0.06, METAL);
                mb.glow_box(v3(lp, deck_y + 3.6) - Vec3::new(0.22, 0.0, 0.22), v3(lp, deck_y + 3.9) + Vec3::new(0.22, 0.0, 0.22), [255, 190, 120]);
                let g = ch.glow_at(p);
                g.glow_fan(v3(p, deck_y + 0.05), Vec3::new(d.x, 0.0, d.y) * 5.0, Vec3::new(s.x, 0.0, s.y) * 1.2, [90, 60, 36], MAT_ADD);
                g.glow_fan(v3(lp, deck_y + 3.7), Vec3::X * 1.0, Vec3::Y * 1.0, [110, 76, 46], MAT_ADD);
            }
            t += 4.0;
        }
        acc += len;
    }
}

fn groyne(ch: &mut Chunks, pts: &[Vec2]) {
    for w in pts.windows(2) {
        let (a, b) = (w[0], w[1]);
        let len = a.distance(b);
        let d = (b - a).normalize_or_zero();
        let mut t = 0.0;
        while t < len {
            let p = a + d * t;
            ch.at(p).frustum(p, 0.16, 0.16, -0.5, 0.9, 6, 0.0, [110, 86, 70], None);
            t += 0.45;
        }
    }
}

/// Sailboats and motorboats scattered on a large lake, with mast-top lights.
fn boats(ch: &mut Chunks, a: &Area, area: f32) -> usize {
    let (lo, hi) = geom::bounds(&a.outer);
    let want = ((area / 1.0e6) * 2.5).min(60.0) as usize;
    let mut placed = 0;
    let mut tries = 0;
    while placed < want && tries < want * 20 {
        tries += 1;
        let (h1, h2) = (geom::hash01(tries as f32, lo.x, 50), geom::hash01(lo.y, tries as f32, 51));
        let p = Vec2::new(lo.x + (hi.x - lo.x) * h1, lo.y + (hi.y - lo.y) * h2);
        if !geom::point_in_polygon(p, &a.outer) || a.holes.iter().any(|h| geom::point_in_polygon(p, h)) {
            continue;
        }
        // keep some distance from the shore
        if a.outer.iter().any(|q| q.distance_squared(p) < 60.0 * 60.0) {
            continue;
        }
        let ang = geom::hash01(p.x, p.y, 52) * std::f32::consts::TAU;
        let sail = geom::hash01(p.x, p.y, 53) < 0.65;
        let mut mb = MeshBuilder::new();
        let mut glow = MeshBuilder::new();
        boat(&mut mb, &mut glow, p, ang, sail, geom::hash01(p.x, p.y, 54));
        ch.at(p).append(&mb);
        ch.glow_at(p).append(&glow);
        placed += 1;
    }
    placed
}

fn boat(mb: &mut MeshBuilder, glow: &mut MeshBuilder, p: Vec2, ang: f32, sail: bool, h: f32) {
    let d = Vec2::new(ang.cos(), ang.sin());
    let s = perp(d);
    let (len, w) = if sail { (8.0, 1.4) } else { (6.0, 1.2) };
    let hull = [[240, 240, 244], [40, 60, 110], [220, 60, 90]][(h * 3.0) as usize % 3];
    let y0 = 0.15;
    let y1 = 0.95;
    let bow = p + d * (len * 0.5);
    let stern_l = p - d * (len * 0.5) - s * w;
    let stern_r = p - d * (len * 0.5) + s * w;
    let mid_l = p + d * (len * 0.1) - s * w;
    let mid_r = p + d * (len * 0.1) + s * w;
    // deck and hull sides
    let dc = shade([200, 180, 150], Vec3::Y);
    mb.quad([v3(stern_l, y1), v3(mid_l, y1), v3(bow, y1), v3(mid_r, y1)], dc);
    mb.tri(v3(stern_l, y1), v3(mid_r, y1), v3(stern_r, y1), dc);
    for (a, b) in [(stern_l, mid_l), (mid_l, bow), (bow, mid_r), (mid_r, stern_r), (stern_r, stern_l)] {
        let n = crate::buildings::out_normal(a, b);
        mb.quad([v3(a, y0), v3(b, y0), v3(b, y1), v3(a, y1)], shade(hull, Vec3::new(-n.x, 0.0, -n.y)));
    }
    if sail {
        let mast = p + d * 0.6;
        let top = 9.5;
        mb.beam(v3(mast, y1), v3(mast, top), 0.06, [220, 220, 226]);
        let sc = shade([246, 244, 236], Vec3::new(s.x, 0.2, s.y));
        mb.tri(v3(mast, y1 + 0.8), v3(mast, top - 0.4), v3(p - d * 3.2, y1 + 0.9), sc);
        mb.tri(v3(mast, y1 + 1.0), v3(mast, top - 1.0), v3(bow, y1 + 0.3), sc);
        mb.glow_box(v3(mast, top) - Vec3::splat(0.12), v3(mast, top) + Vec3::splat(0.12), [255, 255, 230]);
        glow.glow_fan(v3(mast, top), Vec3::X * 0.9, Vec3::Y * 0.9, [90, 90, 80], MAT_ADD);
    } else {
        mb.cuboid(v3(p - d * 0.5, y1) - Vec3::new(0.7, 0.0, 0.7), v3(p - d * 0.5, y1 + 1.1) + Vec3::new(0.7, 0.0, 0.7), [230, 230, 236], true);
    }
    // navigation lights and their reflection on the water
    mb.glow_box(v3(bow - s * 0.5, y1 + 0.1) - Vec3::splat(0.08), v3(bow - s * 0.5, y1 + 0.1) + Vec3::splat(0.08), [255, 40, 40]);
    mb.glow_box(v3(bow + s * 0.5, y1 + 0.1) - Vec3::splat(0.08), v3(bow + s * 0.5, y1 + 0.1) + Vec3::splat(0.08), [40, 255, 90]);
    glow.glow_fan(v3(p, 0.24), Vec3::new(d.x, 0.0, d.y) * 6.0, Vec3::new(s.x, 0.0, s.y) * 3.0, [30, 26, 40], MAT_ADD);
}

/// Striped beach umbrellas with towels.
fn umbrellas(ch: &mut Chunks, a: &Area) -> usize {
    // Sample positions uniformly over the triangulated beach: coastal beaches are long and thin,
    // so sampling their bounding box would almost always miss.
    let tris = geom::triangulate(&a.outer, &a.holes);
    let areas: Vec<f32> = tris.iter().map(|t| ((t[1] - t[0]).perp_dot(t[2] - t[0]) * 0.5).abs()).collect();
    let total: f32 = areas.iter().sum();
    if total < 50.0 {
        return 0;
    }
    let want = (total / 900.0).min(600.0) as usize;
    let seed = a.outer[0];
    let mut placed = 0;
    for k in 0..want {
        // pick a triangle by area, then a uniform point in it
        let mut r = geom::hash01(k as f32, seed.x, 60) * total;
        let mut ti = 0;
        while ti + 1 < tris.len() && r > areas[ti] {
            r -= areas[ti];
            ti += 1;
        }
        let t = tris[ti];
        let (mut u, mut v) = (geom::hash01(seed.y, k as f32, 61), geom::hash01(k as f32, seed.y, 63));
        if u + v > 1.0 {
            (u, v) = (1.0 - u, 1.0 - v);
        }
        let p = t[0] + (t[1] - t[0]) * u + (t[2] - t[0]) * v;
        if crate::mielno::in_resort(p) {
            continue; // Mielno's beach gets parawany instead (mielno::beach)
        }
        let h = geom::hash01(p.x, p.y, 62);
        let cols = [[255, 70, 160], [60, 210, 230], [255, 200, 70], [150, 90, 240], [255, 120, 60]];
        let col = cols[(h * 5.0) as usize % 5];
        let mb = ch.at(p);
        mb.beam(v3(p, 0.0), v3(p, 2.3), 0.03, [230, 230, 230]);
        // eight-segment canopy with alternating stripes
        for i in 0..8 {
            let (a0, a1) = (i as f32 / 8.0 * std::f32::consts::TAU, (i + 1) as f32 / 8.0 * std::f32::consts::TAU);
            let c = if i % 2 == 0 { col } else { [246, 244, 238] };
            let r = 1.3;
            mb.tri(v3(p, 2.5), v3(p + Vec2::new(a0.cos(), a0.sin()) * r, 2.0), v3(p + Vec2::new(a1.cos(), a1.sin()) * r, 2.0), shade(c, Vec3::Y));
        }
        let towel_d = Vec2::new((h * 9.0).cos(), (h * 9.0).sin());
        let ts = perp(towel_d);
        let tp = p + towel_d * 1.6;
        mb.quad([v3(tp - towel_d * 0.9 - ts * 0.45, 0.1), v3(tp + towel_d * 0.9 - ts * 0.45, 0.1), v3(tp + towel_d * 0.9 + ts * 0.45, 0.1), v3(tp - towel_d * 0.9 + ts * 0.45, 0.1)], cols[(h * 13.0) as usize % 5]);
        placed += 1;
    }
    placed
}
