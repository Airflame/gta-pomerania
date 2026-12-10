//! Procedural buildings from OSM footprints: facade style selection (houses, tenements,
//! prefab blocks, glass offices, brick, half-timbered, ...), walls with procedural windows,
//! roofs, and detail geometry (balconies, parapets, cornices, awnings, rooftop clutter,
//! chimneys and neon trims).

use crate::geom;
use crate::osm::Tags;
use crate::render::{shade, v3, Facade, MeshBuilder, MAT_ADD, MAT_GLOW};
use crate::world::{parse_colour, parse_num, perp, pick, scale, Chunks, Map2D, RoadKind, Roads, NEON};
use macroquad::math::{Vec2, Vec3};

pub struct BuildingStyle {
    pub height: f32,
    pub levels: f32,
    pub wall: [u8; 3],
    pub roof: [u8; 3],
    /// Some(true) gable, Some(false) hipped, None flat
    pub pitched: Option<bool>,
    pub windows: bool,
    pub facade: Facade,
    pub solid: bool,
    pub roof_only: bool,
    pub house: bool,
}

const BRICK: [[u8; 3]; 5] = [[160, 70, 50], [142, 62, 48], [172, 92, 64], [126, 58, 46], [196, 158, 112]];
const PLASTER: [[u8; 3]; 4] = [[240, 234, 222], [246, 240, 230], [236, 226, 206], [232, 230, 236]];
const BLOCK: [[u8; 3]; 10] = [
    [240, 186, 204], [176, 226, 214], [248, 214, 178], [186, 208, 242], [216, 194, 242],
    [244, 240, 232], [252, 228, 168], [160, 218, 232], [242, 172, 166], [200, 236, 196],
];
const TENEMENT: [[u8; 3]; 8] = [
    [236, 160, 176], [150, 214, 200], [246, 200, 150], [170, 190, 236], [204, 172, 232], [250, 220, 140], [232, 150, 140], [190, 226, 170],
];
const HOUSE: [[u8; 3]; 7] = [[248, 222, 228], [210, 236, 226], [250, 232, 206], [214, 222, 248], [232, 216, 246], [246, 242, 236], [250, 214, 190]];
const MODERN: [[u8; 3]; 5] = [[236, 236, 240], [228, 222, 214], [214, 226, 236], [240, 226, 232], [222, 236, 228]];
const GLASS_FRAME: [[u8; 3]; 3] = [[70, 74, 96], [210, 214, 226], [120, 110, 140]];
const IND: [[u8; 3]; 4] = [[176, 170, 196], [160, 172, 190], [196, 180, 190], [150, 164, 182]];
const SHOP: [[u8; 3]; 4] = [[236, 210, 230], [196, 230, 236], [244, 230, 210], [218, 200, 240]];
const AWNING: [[u8; 3]; 5] = [[230, 70, 120], [40, 170, 190], [120, 80, 200], [240, 140, 60], [60, 170, 110]];

pub fn building_style(tags: &Tags, area: f32, rectness: f32, seed: f32, seed2: f32, c: Vec2) -> BuildingStyle {
    let b = tags.get("building").map(|s| s.as_str()).unwrap_or("yes");
    let house = matches!(b, "house" | "detached" | "semidetached_house" | "terrace" | "bungalow" | "farm" | "cabin" | "villa");
    let small = matches!(b, "garage" | "garages" | "shed" | "carport" | "hut" | "kiosk" | "service" | "transformer_tower" | "greenhouse" | "toilets");
    let church = matches!(b, "church" | "cathedral" | "chapel");
    let levels_tag = tags.get("building:levels").and_then(|s| parse_num(s));
    let height_tag = tags.get("height").and_then(|s| parse_num(s));
    let historic = tags.contains_key("historic") || tags.contains_key("heritage");
    let dist = c.length();
    let old_town = dist < 480.0;
    let rural = dist > 4200.0;

    let default_levels = if small {
        1.0
    } else if house {
        2.0
    } else {
        match b {
            "apartments" | "residential" | "dormitory" => if area > 900.0 { 5.0 } else if area > 350.0 { 4.0 } else { 3.0 },
            "church" | "cathedral" | "chapel" => 3.0,
            "industrial" | "warehouse" | "commercial" | "retail" | "supermarket" | "manufacture" => 2.0,
            "school" | "university" | "college" | "hospital" | "office" | "public" | "civic" | "government" | "hotel" => 4.0,
            _ if old_town && area > 120.0 => 4.0,
            _ => if area < 140.0 { 2.0 } else { 3.0 },
        }
    };
    let levels = levels_tag.unwrap_or(default_levels).max(1.0);
    let floor_h = match b {
        "industrial" | "warehouse" | "retail" | "supermarket" | "commercial" | "manufacture" => 4.0,
        "church" | "cathedral" | "chapel" => 4.0,
        _ => 3.0,
    };
    let mut height = height_tag.unwrap_or(levels * floor_h + 0.6);
    if small && height_tag.is_none() && levels_tag.is_none() {
        height = 2.7;
    }

    let facade = if small {
        Facade::House
    } else if church {
        Facade::Gothic
    } else {
        match b {
            "industrial" | "warehouse" | "manufacture" | "hangar" | "barn" | "farm_auxiliary" | "storage_tank" => {
                if rural && matches!(b, "barn" | "farm_auxiliary") { if seed < 0.5 { Facade::Brick } else { Facade::Timber } } else { Facade::Industrial }
            }
            "retail" | "supermarket" => if levels <= 2.0 { Facade::Storefront } else { Facade::Glass },
            "office" | "commercial" => {
                if levels >= 4.0 || height > 14.0 { if seed < 0.6 { Facade::Glass } else { Facade::Modernist } } else if seed < 0.5 { Facade::Storefront } else { Facade::Modernist }
            }
            "hotel" => if seed < 0.5 { Facade::Glass } else { Facade::Modernist },
            "school" | "university" | "college" | "hospital" | "public" | "civic" | "government" | "kindergarten" | "train_station" => {
                if historic || seed < 0.3 { Facade::Brick } else { Facade::Modernist }
            }
            "apartments" | "residential" | "dormitory" => {
                if old_town { Facade::Tenement } else if levels >= 4.0 { if seed < 0.72 { Facade::Prefab } else if seed < 0.86 { Facade::Modernist } else { Facade::Tenement } } else if seed < 0.6 { Facade::Tenement } else { Facade::Brick }
            }
            _ if house => {
                if historic || (rural && seed < 0.35) { if seed2 < 0.5 { Facade::Timber } else { Facade::Brick } } else if seed < 0.16 { Facade::Brick } else { Facade::House }
            }
            _ => {
                if old_town { Facade::Tenement } else if historic { Facade::Brick } else if area < 160.0 && levels <= 2.0 { if rural && seed < 0.3 { Facade::Timber } else { Facade::House } } else if levels >= 4.0 && area > 300.0 { if seed < 0.6 { Facade::Prefab } else { Facade::Tenement } } else if seed < 0.45 { Facade::Tenement } else if seed < 0.7 { Facade::Brick } else { Facade::Modernist }
            }
        }
    };
    if church && height_tag.is_none() {
        height = height.min(13.0);
    }

    let wall = tags.get("building:colour").and_then(|c| parse_colour(c)).unwrap_or_else(|| match facade {
        Facade::Gothic | Facade::Brick => pick(&BRICK, seed),
        Facade::Timber => pick(&PLASTER, seed2),
        Facade::Glass => pick(&GLASS_FRAME, seed2),
        Facade::Industrial => pick(&IND, seed),
        Facade::Storefront => pick(&SHOP, seed),
        Facade::Prefab => pick(&BLOCK, seed),
        Facade::Tenement => pick(&TENEMENT, seed2),
        Facade::Modernist => pick(&MODERN, seed2),
        Facade::House => if small { [176, 168, 186] } else { pick(&HOUSE, seed) },
    });

    let roof_shape = tags.get("roof:shape").map(|s| s.as_str());
    let pitched_kind = matches!(facade, Facade::House | Facade::Brick | Facade::Timber | Facade::Gothic) || (facade == Facade::Tenement && seed2 < 0.5);
    let want_pitched = match roof_shape {
        Some("gabled") | Some("pitched") => Some(true),
        Some("hipped") | Some("half-hipped") | Some("pyramidal") => Some(false),
        Some(_) => None,
        None => {
            if (house || church || (pitched_kind && area < 900.0 && levels <= 4.0) || (b == "yes" && area < 220.0 && levels <= 2.0)) && !small {
                Some(seed2 < 0.55 || church)
            } else {
                None
            }
        }
    };
    let pitched = if rectness > 0.8 && area < 2500.0 { want_pitched } else { None };
    let tiles: [[u8; 3]; 7] = [[152, 66, 46], [124, 56, 42], [98, 62, 52], [72, 72, 78], [134, 82, 56], [110, 46, 40], [60, 84, 70]];
    let flats: [[u8; 3]; 6] = [[104, 96, 118], [88, 86, 104], [118, 104, 116], [76, 74, 92], [84, 112, 86], [130, 126, 140]];
    let roof = tags.get("roof:colour").and_then(|c| parse_colour(c)).unwrap_or_else(|| {
        if pitched.is_some() { pick(&tiles, seed2) } else { pick(&flats, seed2 * 0.7 + seed * 0.3) }
    });
    // a tagged height includes the roof: the walls are lower
    let height = if pitched.is_some() && height_tag.is_some() { (height * 0.72).max(2.6) } else { height };

    BuildingStyle {
        height,
        levels,
        wall,
        roof,
        pitched,
        windows: !small && !matches!(b, "roof" | "ruins" | "collapsed" | "construction"),
        facade,
        solid: !matches!(b, "roof" | "carport" | "collapsed"),
        roof_only: matches!(b, "roof" | "carport"),
        house,
    }
}

/// Footprint after normalisation: CCW outer ring and CW holes, or None if degenerate.
pub fn normalise(outer: &[Vec2], holes: &[Vec<Vec2>]) -> Option<(Vec<Vec2>, Vec<Vec<Vec2>>, f32)> {
    let mut outer = geom::open_ring(outer);
    if outer.len() < 3 {
        return None;
    }
    if geom::signed_area(&outer) < 0.0 {
        outer.reverse();
    }
    let holes: Vec<Vec<Vec2>> = holes
        .iter()
        .map(|h| {
            let mut h = geom::open_ring(h);
            if geom::signed_area(&h) > 0.0 {
                h.reverse();
            }
            h
        })
        .filter(|h| h.len() >= 3)
        .collect();
    let area = geom::signed_area(&outer) - holes.iter().map(|h| -geom::signed_area(h)).sum::<f32>();
    if area < 4.0 {
        return None;
    }
    Some((outer, holes, area))
}

/// Outward unit normal of edge a->b of a CCW ring.
pub fn out_normal(a: Vec2, b: Vec2) -> Vec2 {
    let d = (b - a).normalize_or_zero();
    Vec2::new(d.y, -d.x)
}

/// Walls of a ring with the facade pattern. `shop_of` decides per edge whether the facade gets shop neon.
pub fn facade_walls(mb: &mut MeshBuilder, ring: &[Vec2], y0: f32, h: f32, wall: [u8; 3], facade: Facade, windows: bool, floor_h: f32, shop_of: &dyn Fn(Vec2, Vec2) -> bool) {
    let n = ring.len();
    let window_scale = 3.0 / floor_h;
    let cell = facade.cell();
    for i in 0..n {
        let (a, b) = (ring[i], ring[(i + 1) % n]);
        let len = a.distance(b);
        if len < 1e-3 {
            continue;
        }
        let nrm = out_normal(a, b);
        let col = shade(wall, Vec3::new(nrm.x, 0.0, nrm.y));
        let has = windows && len > 2.5;
        let u0 = (len % cell) * 0.5 + cell * 4.0 + facade.offset(has && shop_of(a, b));
        let (wu0, wu1) = if has { (u0, u0 + len) } else { (0.0, 0.0) };
        let vh = if has { (h - y0) * window_scale } else { -1.0 };
        let v0 = if has { 0.0 } else { -1.0 };
        mb.quad_uv([v3(a, y0), v3(b, y0), v3(b, h), v3(a, h)], col, true, [[wu0, v0], [wu1, v0], [wu1, vh], [wu0, vh]]);
    }
}

/// `beside` tells whether a point lies in another building: walls shared with a neighbour (party
/// walls) get no parapet, cornice, balconies, awnings or trim, which would lie in the neighbour's
/// walls and roof, and pitched roofs end flush there instead of overhanging into the next roof.
pub fn add_building(ch: &mut Chunks, roads: Roads, outer: &[Vec2], holes: &[Vec<Vec2>], tags: &Tags, beside: &dyn Fn(Vec2) -> bool, walls_out: &mut Vec<(Vec2, Vec2)>, map: &mut Map2D) {
    let Some((outer, holes, area)) = normalise(outer, holes) else { return };
    let c = geom::centroid(&outer);
    let (oc, ou, oa, ob) = geom::min_area_obb(&outer);
    let rectness = if holes.is_empty() { area / (4.0 * oa * ob).max(1e-3) } else { 0.0 };
    let (seed, seed2) = (geom::hash01(c.x, c.y, 1), geom::hash01(c.x, c.y, 2));
    let tris = geom::triangulate(&outer, &holes);
    let mut style = building_style(tags, area, rectness, seed, seed2, c);
    if let Some((facade, wall)) = crate::campus::street_look(tags, seed) {
        style.facade = facade;
        style.wall = wall;
    }
    let look = if crate::mielno::in_resort(c) { crate::mielno::restyle(&mut style, tags, area, seed, seed2) } else { crate::mielno::Look::Plain };
    if beside(c) {
        // inside another building (a wing mapped over the main block): a little higher, so that
        // two roofs of one height do not z-fight
        style.height += 0.06;
    }
    let h = style.height;
    // the resort's buildings are gold on the map
    let map_col = if look == crate::mielno::Look::Plain { [70, 48, 100] } else { [128, 92, 44] };
    for t in &tris {
        map.tris.push((*t, map_col));
    }
    let floor_h = (h / style.levels).clamp(2.6, 4.5);
    let mut glow = MeshBuilder::new();
    let mb = ch.at(c);

    if style.roof_only {
        for t in &tris {
            mb.tri(v3(t[0], h), v3(t[1], h), v3(t[2], h), shade(style.roof, Vec3::Y));
            mb.tri(v3(t[0], h - 0.3), v3(t[1], h - 0.3), v3(t[2], h - 0.3), shade(style.roof, -Vec3::Y));
        }
        // support posts at the corners
        for p in outer.iter().step_by(2) {
            mb.cuboid(v3(*p, 0.0) - Vec3::new(0.15, 0.0, 0.15), v3(*p, h - 0.3) + Vec3::new(0.15, 0.0, 0.15), [90, 84, 100], true);
        }
        return;
    }

    for ring in std::iter::once(&outer).chain(holes.iter()) {
        let n = ring.len();
        for i in 0..n {
            let (a, b) = (ring[i], ring[(i + 1) % n]);
            if a.distance_squared(b) < 1e-6 {
                continue;
            }
            map.outlines.push((a, b));
            if style.solid {
                walls_out.push((a, b));
            }
        }
    }

    // Shop-front neon only on street-facing facades of suitable styles.
    let shop_style = matches!(style.facade, Facade::Tenement | Facade::Prefab | Facade::Brick | Facade::Storefront | Facade::Modernist);
    let street_facing = |a: Vec2, b: Vec2| -> bool {
        let mid = (a + b) * 0.5 + out_normal(a, b) * 2.0;
        a.distance(b) > 5.0 && roads.any_near(mid, 13.0, RoadKind::street)
    };
    let shop_of = |a: Vec2, b: Vec2| shop_style && style.levels >= 2.0 && street_facing(a, b);
    facade_walls(mb, &outer, 0.0, h, style.wall, style.facade, style.windows, floor_h, &shop_of);
    for hole in &holes {
        facade_walls(mb, hole, 0.0, h, style.wall, style.facade, style.windows, floor_h, &|_, _| false);
    }
    // walls against another building, probed just outside their middle
    let party: Vec<bool> = (0..outer.len())
        .map(|i| {
            let (a, b) = (outer[i], outer[(i + 1) % outer.len()]);
            a.distance_squared(b) > 0.25 && beside((a + b) * 0.5 + out_normal(a, b) * 0.3)
        })
        .collect();
    let shared_ends = [-1.0f32, 1.0].map(|s| beside(oc + ou * (s * (oa + 0.3))));
    let fp = Footprint { outer, party, shared_ends, area, tris, c, oc, ou, oa, ob, seed, seed2 };
    parapet(mb, &fp, &style);
    cornice(mb, &fp, &style);
    balconies(mb, &fp, &style, floor_h);
    if shop_style && style.levels >= 2.0 {
        awnings(mb, &fp, floor_h, &street_facing);
    }
    roof(mb, &mut glow, &fp, &style);
    neon_trim(mb, &mut glow, &fp, &style, look);
    crate::mielno::dress(mb, &mut glow, &fp.outer, look, &style, h, floor_h, area, &street_facing);
    if !glow.i.is_empty() {
        ch.glow_at(c).append(&glow);
    }
}


/// A footprint made ready for building on, and what is derived from it.
struct Footprint {
    outer: Vec<Vec2>,
    /// per edge of `outer`: a party wall, against another building
    party: Vec<bool>,
    /// whether the ends of the bounding box's long axis (-u, +u) are against another building
    shared_ends: [bool; 2],
    area: f32,
    tris: Vec<[Vec2; 3]>,
    /// centroid
    c: Vec2,
    /// minimum-area bounding box: centre, unit axis, half length and half width
    oc: Vec2,
    ou: Vec2,
    oa: f32,
    ob: f32,
    /// per-building random numbers
    seed: f32,
    seed2: f32,
}

/// Parapet around flat roofs (double-sided quad, plain).
fn parapet(mb: &mut MeshBuilder, fp: &Footprint, style: &BuildingStyle) {
    let (outer, h, n) = (&fp.outer, style.height, fp.outer.len());
    let (flat, area) = (style.pitched.is_none(), fp.area);
    if !(flat && !matches!(style.facade, Facade::House | Facade::Timber | Facade::Gothic) && area > 60.0) {
        return;
    }
    let pc = scale(style.wall, 0.86);
    for i in (0..n).filter(|&i| !fp.party[i]) {
        let (a, b) = (outer[i], outer[(i + 1) % n]);
        let nrm = out_normal(a, b);
        mb.quad([v3(a, h), v3(b, h), v3(b, h + 0.8), v3(a, h + 0.8)], shade(pc, Vec3::new(nrm.x, 0.0, nrm.y)));
    }
}

/// Cornice on tenements and brick buildings.
fn cornice(mb: &mut MeshBuilder, fp: &Footprint, style: &BuildingStyle) {
    let (outer, h, n) = (&fp.outer, style.height, fp.outer.len());
    let flat = style.pitched.is_none();
    if !(matches!(style.facade, Facade::Tenement | Facade::Brick) && style.levels >= 2.0) {
        return;
    }
    let cc = scale(style.wall, if style.facade == Facade::Brick { 1.3 } else { 1.12 });
    let top = if flat { h } else { h - 0.15 };
    for i in (0..n).filter(|&i| !fp.party[i]) {
        let (a, b) = (outer[i], outer[(i + 1) % n]);
        let nrm = out_normal(a, b);
        let d = (b - a).normalize_or_zero();
        let (ao, bo) = (a + nrm * 0.3 - d * 0.3, b + nrm * 0.3 + d * 0.3);
        mb.quad([v3(ao, top - 0.5), v3(bo, top - 0.5), v3(bo, top), v3(ao, top)], shade(cc, Vec3::new(nrm.x, 0.0, nrm.y)));
        mb.quad([v3(a, top), v3(b, top), v3(bo, top), v3(ao, top)], shade(cc, Vec3::Y));
        mb.quad([v3(a, top - 0.5), v3(b, top - 0.5), v3(bo, top - 0.5), v3(ao, top - 0.5)], shade(cc, -Vec3::Y));
    }
}

/// Balconies on prefab and some modernist blocks.
fn balconies(mb: &mut MeshBuilder, fp: &Footprint, style: &BuildingStyle, floor_h: f32) {
    let (outer, n, c, seed2) = (&fp.outer, fp.outer.len(), fp.c, fp.seed2);
    let balcony_style = style.facade == Facade::Prefab || (style.facade == Facade::Modernist && seed2 < 0.35);
    if !(balcony_style && style.levels >= 3.0 && !style.house) {
        return;
    }
    let accent = pick(&TENEMENT, geom::hash01(c.x, c.y, 13));
    let cell = style.facade.cell();
    let mut count = 0;
    for i in 0..n {
        let (a, b) = (outer[i], outer[(i + 1) % n]);
        let len = a.distance(b);
        if len < 9.0 || count > 240 || fp.party[i] {
            continue;
        }
        // not every facade has balconies
        if geom::hash01(a.x, a.y, 14) < 0.35 {
            continue;
        }
        let nrm = out_normal(a, b);
        let d = (b - a) / len;
        let u0 = (len % cell) * 0.5;
        let mut k = 0;
        let mut s = u0 + cell * 0.5;
        while s < len - cell * 0.5 {
            if k % 2 == 1 {
                let p = a + d * s;
                for f in 1..style.levels as i32 {
                    balcony(mb, p, d, nrm, f as f32 * floor_h, accent);
                    count += 1;
                }
            }
            k += 1;
            s += cell;
        }
    }
}

/// Striped awnings over some shop fronts.
fn awnings(mb: &mut MeshBuilder, fp: &Footprint, floor_h: f32, street_facing: &dyn Fn(Vec2, Vec2) -> bool) {
    let (outer, n) = (&fp.outer, fp.outer.len());
    for i in 0..n {
        let (a, b) = (outer[i], outer[(i + 1) % n]);
        let len = a.distance(b);
        if fp.party[i] || !(4.0..=40.0).contains(&len) || geom::hash01(a.x, b.y, 15) > 0.4 || !street_facing(a, b) {
            continue;
        }
        let nrm = out_normal(a, b);
        let d = (b - a) / len;
        let col = pick(&AWNING, geom::hash01(b.x, a.y, 16));
        let (yw, yo) = (floor_h * 0.86, floor_h * 0.7);
        let stripes = (len / 0.9).floor().max(1.0) as i32;
        let w = len / stripes as f32;
        let sn = Vec3::new(nrm.x, 1.6, nrm.y);
        for k in 0..stripes {
            let (s0, s1) = (a + d * (k as f32 * w), a + d * ((k + 1) as f32 * w));
            let cc = if k % 2 == 0 { col } else { [242, 238, 230] };
            mb.quad([v3(s0 + nrm * 0.05, yw), v3(s1 + nrm * 0.05, yw), v3(s1 + nrm * 1.4, yo), v3(s0 + nrm * 1.4, yo)], shade(cc, sn));
        }
        // valance
        mb.quad([v3(a + nrm * 1.4, yo), v3(b + nrm * 1.4, yo), v3(b + nrm * 1.4, yo - 0.25), v3(a + nrm * 1.4, yo - 0.25)], shade(col, Vec3::new(nrm.x, 0.0, nrm.y)));
    }
}

/// Flat roof with rooftop clutter, or a gable or hipped roof with a chimney.
fn roof(mb: &mut MeshBuilder, glow: &mut MeshBuilder, fp: &Footprint, style: &BuildingStyle) {
    let &Footprint { ref outer, ref tris, area, c, oc, ou, oa, ob, seed, seed2, .. } = fp;
    let h = style.height;
    let v = perp(ou);
    match style.pitched {
        None => {
            let rc = shade(style.roof, Vec3::Y);
            for t in tris {
                mb.tri(v3(t[0], h), v3(t[1], h), v3(t[2], h), rc);
            }
            // rooftop clutter: machine rooms, AC units, aerials
            if area > 250.0 && !matches!(style.facade, Facade::House | Facade::Timber | Facade::Gothic) {
                let k = 1 + (seed * 3.0) as i32;
                for j in 0..k {
                    let r1 = geom::hash01(c.x, c.y, 20 + j as u32) * 2.0 - 1.0;
                    let r2 = geom::hash01(c.x, c.y, 30 + j as u32) * 2.0 - 1.0;
                    let p = oc + ou * (r1 * oa * 0.55) + v * (r2 * ob * 0.55);
                    if !geom::point_in_polygon(p, outer) {
                        continue;
                    }
                    let sz = 1.2 + geom::hash01(p.x, p.y, 21) * 3.0;
                    let hh = 1.2 + geom::hash01(p.x, p.y, 22) * 2.2;
                    let col = if j == 0 { scale(style.wall, 0.8) } else { [150, 146, 160] };
                    // sunk a little into the roof: a bottom face in its plane would z-fight with it
                    mb.cuboid(v3(p, h - 0.05) - Vec3::new(sz * 0.5, 0.0, sz * 0.4), v3(p, h + hh) + Vec3::new(sz * 0.5, 0.0, sz * 0.4), col, true);
                }
                if h >= 22.0 {
                    // aerial mast with a red aviation light
                    let p = oc + ou * (oa * 0.3);
                    let top = h + 6.0 + seed2 * 6.0;
                    mb.cuboid(v3(p, h - 0.05) - Vec3::new(0.08, 0.0, 0.08), v3(p, top) + Vec3::new(0.08, 0.0, 0.08), [120, 116, 130], true);
                    mb.glow_box(v3(p, top) - Vec3::new(0.25, 0.0, 0.25), v3(p, top + 0.4) + Vec3::new(0.25, 0.0, 0.25), [255, 30, 40]);
                    glow.glow_fan(v3(p, top + 0.2), Vec3::X * 1.6, Vec3::Y * 1.6, [120, 8, 14], MAT_ADD);
                    glow.glow_fan(v3(p, top + 0.2), Vec3::Z * 1.6, Vec3::Y * 1.6, [120, 8, 14], MAT_ADD);
                }
            }
        }
        Some(gable) => {
            let o = 0.35;
            // no overhang at an end against the next house: semi-detached and terraced houses of
            // one height have roofs in one plane, which would z-fight where they overlapped
            let ou_end = fp.shared_ends.map(|s| if s { 0.0 } else { o });
            let end = |su: f32| if su < 0.0 { ou_end[0] } else { ou_end[1] };
            let rise = (ob * 0.8).min(6.0) * if style.facade == Facade::Gothic { 1.6 } else { 1.0 };
            let corner = |su: f32, sv: f32| oc + ou * (su * (oa + end(su))) + v * (sv * (ob + o));
            let (r0, r1) = if gable {
                (v3(oc - ou * (oa + ou_end[0]), h + rise), v3(oc + ou * (oa + ou_end[1]), h + rise))
            } else {
                let ridge_half = (oa - ob).max(0.0);
                (v3(oc - ou * ridge_half, h + rise), v3(oc + ou * ridge_half, h + rise))
            };
            let roof_face = |mb: &mut MeshBuilder, p: [Vec3; 4]| {
                let nrm = (p[1] - p[0]).cross(p[3] - p[0]).normalize_or_zero();
                let nrm = if nrm.y < 0.0 { -nrm } else { nrm };
                mb.quad(p, shade(style.roof, nrm));
            };
            let roof_tri = |mb: &mut MeshBuilder, a: Vec3, b: Vec3, c: Vec3, col: [u8; 3]| {
                let nrm = (b - a).cross(c - a).normalize_or_zero();
                let nrm = if nrm.y < 0.0 { -nrm } else { nrm };
                mb.tri(a, b, c, shade(col, nrm));
            };
            let eh = h - 0.15;
            roof_face(mb, [v3(corner(-1.0, 1.0), eh), v3(corner(1.0, 1.0), eh), r1, r0]);
            roof_face(mb, [v3(corner(-1.0, -1.0), eh), v3(corner(1.0, -1.0), eh), r1, r0]);
            if gable {
                for s in [-1.0f32, 1.0] {
                    let a = oc + ou * (s * oa) + v * ob;
                    let b = oc + ou * (s * oa) - v * ob;
                    let top = v3(oc + ou * (s * oa), h + rise - 0.2);
                    let nrm = ou * s;
                    mb.tri(v3(a, h), v3(b, h), top, shade(style.wall, Vec3::new(nrm.x, 0.0, nrm.y)));
                }
            } else {
                roof_tri(mb, v3(corner(-1.0, -1.0), eh), v3(corner(-1.0, 1.0), eh), r0, style.roof);
                roof_tri(mb, v3(corner(1.0, -1.0), eh), v3(corner(1.0, 1.0), eh), r1, style.roof);
            }
            let rc = shade(style.roof, -Vec3::Y);
            for t in tris {
                mb.tri(v3(t[0], h - 0.05), v3(t[1], h - 0.05), v3(t[2], h - 0.05), rc);
            }
            // chimney
            if matches!(style.facade, Facade::House | Facade::Brick | Facade::Timber | Facade::Tenement) && seed2 > 0.25 {
                let p = oc + ou * ((seed - 0.5) * oa) + v * (ob * 0.35 * if seed2 > 0.6 { 1.0 } else { -1.0 });
                let base = h + rise * 0.55;
                mb.cuboid(v3(p, base - 1.0) - Vec3::new(0.35, 0.0, 0.35), v3(p, h + rise + 0.9) + Vec3::new(0.35, 0.0, 0.35), pick(&BRICK, seed2), true);
            }
        }
    }
}

/// Neon trim along the top of the facade, with a soft additive halo.
fn neon_trim(mb: &mut MeshBuilder, glow: &mut MeshBuilder, fp: &Footprint, style: &BuildingStyle, look: crate::mielno::Look) {
    let (outer, n, c, area, h) = (&fp.outer, fp.outer.len(), fp.c, fp.area, style.height);
    let flat = style.pitched.is_none();
    let trim_seed = geom::hash01(c.x, c.y, 11);
    let tall = h >= 8.0;
    let trims_ok = style.windows && !matches!(style.facade, Facade::Gothic | Facade::Timber) && look != crate::mielno::Look::Lux;
    let glass_tower = style.facade == Facade::Glass && h > 14.0;
    if !(trims_ok && (glass_tower || (tall && trim_seed < 0.55) || (!tall && trim_seed < 0.08))) {
        return;
    }
    let col = NEON[(geom::hash01(c.x, c.y, 12) * NEON.len() as f32) as usize % NEON.len()];
    let base = if flat && area > 60.0 && !matches!(style.facade, Facade::House) { h + 0.8 } else { h };
    let (y0, y1) = if style.pitched.is_some() { (h - 0.42, h - 0.2) } else { (base - 0.5, base - 0.22) };
    for i in 0..n {
        let (a, b) = (outer[i], outer[(i + 1) % n]);
        let len = a.distance(b);
        if len < 0.5 || fp.party[i] {
            continue;
        }
        let o = out_normal(a, b) * 0.08;
        let e = (b - a) / len * 0.08;
        let (a2, b2) = (a + o - e, b + o + e);
        mb.quad_m([v3(a2, y0), v3(b2, y0), v3(b2, y1), v3(a2, y1)], [col; 4], MAT_GLOW);
        let (ga, gb) = (a2 + o * 0.5, b2 + o * 0.5);
        let hc = scale(col, 0.3);
        glow.quad_m([v3(ga, y1), v3(gb, y1), v3(gb, y1 + 0.45), v3(ga, y1 + 0.45)], [hc, hc, [0; 3], [0; 3]], MAT_ADD);
        glow.quad_m([v3(ga, y0), v3(gb, y0), v3(gb, y0 - 0.9), v3(ga, y0 - 0.9)], [hc, hc, [0; 3], [0; 3]], MAT_ADD);
        // vertical neon edges on glass towers
        if glass_tower && trim_seed < 0.5 {
            let o2 = out_normal(a, b) * 0.1;
            mb.quad_m([v3(a + o2, 0.5), v3(a + o2 + (b - a) / len * 0.25, 0.5), v3(a + o2 + (b - a) / len * 0.25, y0), v3(a + o2, y0)], [col; 4], MAT_GLOW);
        }
    }
}

/// A balcony slab with a solid front parapet, projecting from a facade.
fn balcony(mb: &mut MeshBuilder, p: Vec2, d: Vec2, nrm: Vec2, y: f32, accent: [u8; 3]) {
    let w = 1.25;
    let depth = 1.1;
    let corners = |off: f32| [p - d * w + nrm * off, p + d * w + nrm * off];
    let [a0, b0] = corners(0.0);
    let [a1, b1] = corners(depth);
    let slab = [170, 164, 176];
    // slab top and underside
    mb.quad([v3(a0, y), v3(b0, y), v3(b1, y), v3(a1, y)], shade(slab, Vec3::Y));
    mb.quad([v3(a0, y - 0.15), v3(b0, y - 0.15), v3(b1, y - 0.15), v3(a1, y - 0.15)], shade(slab, -Vec3::Y));
    // front parapet and sides
    let n3 = Vec3::new(nrm.x, 0.0, nrm.y);
    let d3 = Vec3::new(d.x, 0.0, d.y);
    mb.quad([v3(a1, y - 0.15), v3(b1, y - 0.15), v3(b1, y + 1.0), v3(a1, y + 1.0)], shade(accent, n3));
    mb.quad([v3(a0, y - 0.15), v3(a1, y - 0.15), v3(a1, y + 1.0), v3(a0, y + 1.0)], shade(accent, -d3));
    mb.quad([v3(b0, y - 0.15), v3(b1, y - 0.15), v3(b1, y + 1.0), v3(b0, y + 1.0)], shade(accent, d3));
}
