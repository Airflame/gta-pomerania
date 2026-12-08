//! Mielno and Unieście, the seaside resort on the spit between Jezioro Jamno and the Baltic,
//! styled as a flashy, over-the-top Polish beach resort with a look of its own:
//!
//! * the resort zone (`zone`) covers the town and the spit up to the east end of Unieście;
//!   inside it the colour grade turns golden and more saturated (`mood`);
//! * hotels and apartment blocks become marble-and-gold "apartamentowce": gold floor bands,
//!   glass balconies with gold rails, a glowing gold crown, column porticos with a red carpet,
//!   rooftop infinity pools, penthouses and rooftop signs ("APARTAMENTY", "HOTEL *****");
//! * holiday bungalows are candy-coloured with fairy lights along the eaves and the odd pink
//!   flamingo on the lawn; shops and kiosks get loud signs and giant ice creams and beer mugs;
//! * streets get gold double-globe lamps, palms with LED-wrapped trunks, billboards and
//!   gold welcome arches on the roads into town;
//! * the deptak (ul. Kościuszki and the promenades) gets string lights across it and a row of
//!   stalls (gofry, lody, kebab, zapiekanki, ...); Skwer Mieleńskich Osadników gets a Ferris wheel;
//!   the artworks on the deptak become gold walruses (Mielno is the capital of winter sea
//!   bathing, the "morsy"), a gold queen and giant "MIELNO" letters;
//! * the beach is crowded with parawany (striped windbreak screens), with lifeguard towers,
//!   tiki beach bars and inflatable flamingos in the surf.
//!
//! Everything is placed from the OSM data (building tags, the deptak and road ways, the
//! artwork nodes, the beach and the coastline), so it follows the map when it is refreshed.

use crate::buildings::{out_normal, BuildingStyle};
use crate::campus::{glyph, lettering};
use crate::geom::{self, Grid};
use crate::landmarks::{obox, Frame};
use crate::osm::{self, Area, MapData, Tags};
use crate::render::{shade, v3, Env, Facade, MeshBuilder, MAT_ADD, MAT_GLOW, MAT_WATER};
use crate::world::{join_chains, perp, pick, scale, Chunks, RoadKind, RoadSeg};
use macroquad::math::{Vec2, Vec3};
use std::f32::consts::TAU;

const GOLD: [u8; 3] = [226, 178, 76];
const GOLD_LIGHT: [u8; 3] = [255, 208, 110];
const MARBLE: [u8; 3] = [244, 240, 234];
const PINK: [u8; 3] = [255, 60, 170];
const AQUA: [u8; 3] = [60, 230, 255];
const WARM: [u8; 3] = [255, 226, 170];
const STEEL: [u8; 3] = [150, 154, 166];
const DARK: [u8; 3] = [52, 48, 62];

/// Facades of the luxury apartment blocks: pearl, champagne, blush, ice mint, silver, cream.
const LUX: [[u8; 3]; 6] = [[246, 242, 236], [240, 226, 200], [250, 222, 222], [222, 240, 238], [236, 236, 244], [252, 236, 210]];
/// Gold-tinted frames for the glass towers.
const LUX_GLASS: [[u8; 3]; 3] = [[214, 180, 110], [196, 170, 130], [230, 206, 160]];
/// Holiday bungalows.
const CANDY: [[u8; 3]; 8] = [[255, 168, 204], [140, 228, 228], [255, 228, 130], [206, 170, 252], [166, 240, 186], [255, 186, 140], [255, 255, 255], [255, 140, 170]];
const CABIN_ROOF: [[u8; 3]; 5] = [[40, 160, 176], [196, 44, 64], [214, 60, 140], [236, 236, 240], [48, 60, 124]];
/// Shops, kiosks and stalls.
const LOUD: [[u8; 3]; 6] = [[255, 70, 160], [255, 214, 40], [40, 210, 230], [255, 130, 40], [160, 90, 255], [90, 230, 120]];
/// Light bulbs and LED strips.
const BULBS: [[u8; 3]; 5] = [[255, 226, 170], [255, 70, 170], [255, 200, 80], [70, 230, 255], [190, 110, 255]];
const SIGN_COLS: [[u8; 3]; 4] = [GOLD_LIGHT, [255, 90, 190], [90, 240, 255], [255, 250, 240]];

const ROOF_WORDS: [&str; 14] = [
    "APARTAMENTY", "PREMIUM", "HOTEL *****", "SPA", "RESORT", "VIP", "LUXURY", "DIAMOND", "PLATINUM", "GOLDEN", "RIVIERA", "PARADISE", "MARINA", "PALACE",
];
const STALL_WORDS: [&str; 18] = [
    "GOFRY", "LODY", "KEBAB", "ZAPIEKANKI", "FRYTKI", "PIWO", "RYBA", "SMAŻALNIA", "BURSZTYN", "PAMIĄTKI", "KUKURYDZA", "DRINKI", "HOT DOG", "WATA", "PĄCZKI",
    "OKULARY", "TATUAŻE", "LOTERIA",
];
const BILLBOARDS: [(&str, &str); 12] = [
    ("APARTAMENTY", "Z WIDOKIEM NA MORZE"),
    ("DISCO", "CO NOC DO RANA"),
    ("MIELNO ♥", "MIĘDZY DWOMA WODAMI"),
    ("LUNAPARK", "OTWARTE 24H"),
    ("KASYNO", "VIP ROOM"),
    ("SPA & WELLNESS", "PREMIUM"),
    ("GOFRY", "NAJLEPSZE NAD MORZEM"),
    ("HOTEL *****", "ALL INCLUSIVE"),
    ("KARAOKE", "KAŻDEJ NOCY"),
    ("AQUAPARK", "ZJEŻDŻALNIE"),
    ("SMAŻALNIA", "ŚWIEŻA RYBA"),
    ("PENTHOUSE", "NA SPRZEDAŻ"),
];

// ------------------------------------------------------------------ the resort zone

fn smoothstep(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// How much a point belongs to the resort: 1 in Mielno and on the spit up to the east end of
/// Unieście, fading to 0 within 150 m outside.
pub fn zone(p: Vec2) -> f32 {
    // the spit's centre line, halfway between the coast and the lake, and the town south of it
    let (a, b) = (osm::project(54.2567, 16.0380), osm::project(54.2759, 16.1180));
    let (q, _) = geom::closest_point_on_segment(p, a, b);
    let spit = 1.0 - smoothstep(430.0, 580.0, q.distance(p));
    let town = 1.0 - smoothstep(700.0, 850.0, p.distance(osm::project(54.2560, 16.0540)));
    spit.max(town)
}

pub fn in_resort(p: Vec2) -> bool {
    zone(p) > 0.5
}

/// Shifts the time-of-day environment towards the resort's look (`k` = zone at the camera):
/// golden highlights, magenta shadows, more saturation and a warmer, stronger sunset glow.
pub fn mood(env: &mut Env, k: f32) {
    if k <= 0.0 {
        return;
    }
    let mul = |c: &mut [f32; 4], m: [f32; 3]| {
        for i in 0..3 {
            c[i] *= 1.0 + (m[i] - 1.0) * k;
        }
    };
    mul(&mut env.grade_hi, [1.12, 0.99, 0.82]);
    mul(&mut env.grade_lo, [1.16, 0.90, 1.04]);
    env.grade_lo[3] += 0.28 * k;
    mul(&mut env.sky_hor, [1.08, 0.94, 0.78]);
    mul(&mut env.sky_low, [1.10, 0.90, 0.88]);
    mul(&mut env.sky_glow, [1.6, 1.35, 1.0]);
    env.sky_glow[3] *= 1.0 + 0.5 * k;
}

// ------------------------------------------------------------------ helpers

fn tag<'a>(t: &'a Tags, k: &str) -> &'a str {
    t.get(k).map(|s| s.as_str()).unwrap_or("")
}

fn h01(p: Vec2, seed: u32) -> f32 {
    geom::hash01(p.x, p.y, seed)
}

/// A beam drawn as self-lit neon.
fn glow_beam(mb: &mut MeshBuilder, a: Vec3, b: Vec3, r: f32, col: [u8; 3]) {
    let s = mb.v.len();
    mb.beam(a, b, r, col);
    for v in &mut mb.v[s..] {
        v.col = [col[0], col[1], col[2], MAT_GLOW];
    }
}

/// A vertical quad on the line a->b from y0 to y1, offset `off` along its normal `n`.
fn strip(mb: &mut MeshBuilder, a: Vec2, b: Vec2, n: Vec2, off: f32, y0: f32, y1: f32, col: [u8; 3]) {
    let (p, q) = (a + n * off, b + n * off);
    mb.quad([v3(p, y0), v3(q, y0), v3(q, y1), v3(p, y1)], shade(col, Vec3::new(n.x, 0.0, n.y)));
}

/// A self-lit strip (LED band) with a colour gradient along it.
fn led_strip(mb: &mut MeshBuilder, a: Vec2, b: Vec2, n: Vec2, off: f32, y0: f32, y1: f32, ca: [u8; 3], cb: [u8; 3]) {
    let (p, q) = (a + n * off, b + n * off);
    mb.quad_m([v3(p, y0), v3(q, y0), v3(q, y1), v3(p, y1)], [ca, cb, cb, ca], MAT_GLOW);
}

/// Glowing letters facing `facing`, centred on `c` at height `y`, fitted to `half_len`.
fn sign_text(mb: &mut MeshBuilder, glow: &mut MeshBuilder, c: Vec2, facing: Vec2, half_len: f32, y: f32, letter_h: f32, text: &str, col: [u8; 3]) {
    let s = perp(facing);
    lettering(mb, glow, c - s * half_len, c + s * half_len, y, letter_h, text, col);
}

/// Width of a text in pixel columns.
fn text_cols(text: &str) -> f32 {
    text.chars().map(|ch| glyph(ch)[0].len() as f32 + 1.0).sum::<f32>() - 1.0
}

/// The longest street-facing edge of a CCW ring, else the longest edge: (a, b, outward normal).
fn front_edge(ring: &[Vec2], street: &dyn Fn(Vec2, Vec2) -> bool) -> (Vec2, Vec2, Vec2) {
    let n = ring.len();
    let mut best = (ring[0], ring[1 % n], -1.0f32);
    for pass in 0..2 {
        for i in 0..n {
            let (a, b) = (ring[i], ring[(i + 1) % n]);
            let len = a.distance(b);
            if len > best.2 && (pass == 1 || street(a, b)) {
                best = (a, b, len);
            }
        }
        if best.2 > 0.0 {
            break;
        }
    }
    (best.0, best.1, out_normal(best.0, best.1))
}

/// A small palm in a gold pot (on roofs, by entrances).
fn potted_palm(mb: &mut MeshBuilder, p: Vec2, y: f32, height: f32, h: f32) {
    mb.frustum(p, 0.42, 0.52, y, y + 0.6, 8, 0.0, GOLD, None);
    let la = h * TAU;
    let top = v3(p + Vec2::new(la.cos(), la.sin()) * (height * 0.1), y + height);
    mb.beam(v3(p, y + 0.5), top, 0.08 + height * 0.015, [150, 116, 86]);
    let greens: [[u8; 3]; 3] = [[64, 150, 82], [50, 132, 90], [82, 160, 74]];
    for f in 0..7 {
        let a = f as f32 / 7.0 * TAU + h * 5.0;
        let dir = Vec3::new(a.cos(), 0.0, a.sin());
        let side = Vec3::new(-a.sin(), 0.0, a.cos());
        let len = height * 0.5;
        let mid = top + dir * (len * 0.5) + Vec3::Y * (len * 0.12);
        let tip = top + dir * len - Vec3::Y * (len * 0.4);
        let col = shade(greens[f % 3], Vec3::Y + dir * 0.3);
        mb.tri(top, mid + side * (len * 0.2), tip, col);
        mb.tri(top, tip, mid - side * (len * 0.2), col);
    }
}

// ------------------------------------------------------------------ buildings

/// How a building in the resort is dressed.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Look {
    /// hotels and apartment blocks: marble, gold and glass
    Lux,
    /// shops, kiosks and food stands
    Kiosk,
    /// holiday bungalows and houses
    Cabin,
    /// new apartment blocks going up: bare concrete, a sales banner and a tower crane
    Construction,
    Plain,
}

/// Restyles a generic building inside the resort zone. Explicit `building:colour` and
/// `roof:colour` tags are kept.
pub fn restyle(style: &mut BuildingStyle, tags: &Tags, area: f32, seed: f32, seed2: f32) -> Look {
    let b = tag(tags, "building");
    let tourism = tag(tags, "tourism");
    let wall_tagged = tags.contains_key("building:colour");
    let roof_tagged = tags.contains_key("roof:colour");
    let shop = matches!(b, "retail" | "kiosk" | "commercial" | "supermarket" | "food_court") || tags.contains_key("shop");
    let look = if b == "construction" && style.levels >= 3.0 {
        Look::Construction
    } else if matches!(b, "church" | "chapel" | "public" | "school" | "kindergarten" | "train_station" | "garage" | "garages" | "shed" | "service" | "storage_tank" | "roof" | "construction" | "farm_auxiliary") {
        Look::Plain
    } else if b == "hotel" || matches!(tourism, "hotel" | "guest_house" | "apartment" | "hostel") || style.levels >= 3.0 {
        Look::Lux
    } else if shop && style.levels <= 2.0 {
        Look::Kiosk
    } else if style.house || matches!(b, "bungalow" | "cabin" | "chalet" | "static_caravan") || (b == "yes" && area < 160.0 && style.levels <= 2.0) {
        Look::Cabin
    } else {
        Look::Plain
    };
    match look {
        Look::Lux => {
            style.facade = if style.levels >= 5.0 && seed2 < 0.55 { Facade::Glass } else { Facade::Modernist };
            if !wall_tagged {
                style.wall = if style.facade == Facade::Glass { pick(&LUX_GLASS, seed) } else { pick(&LUX, seed) };
            }
            if !tags.contains_key("roof:shape") {
                style.pitched = None;
            }
            if !roof_tagged {
                style.roof = [196, 190, 182];
            }
        }
        Look::Kiosk => {
            style.facade = Facade::Storefront;
            if !wall_tagged {
                style.wall = pick(&LOUD, seed);
            }
            if !roof_tagged {
                style.roof = [236, 236, 240];
            }
        }
        Look::Cabin => {
            if style.facade != Facade::Timber {
                style.facade = Facade::House;
            }
            if !wall_tagged {
                style.wall = pick(&CANDY, seed);
            }
            if !roof_tagged {
                style.roof = pick(&CABIN_ROOF, seed2);
            }
        }
        Look::Construction => {
            style.facade = Facade::Prefab;
            style.wall = [178, 174, 170];
            style.pitched = None;
            style.roof = [150, 146, 142];
        }
        Look::Plain => {}
    }
    look
}

/// Extra geometry for a restyled building: `outer` is the CCW footprint, `h` the wall height.
pub fn dress(mb: &mut MeshBuilder, glow: &mut MeshBuilder, outer: &[Vec2], look: Look, style: &BuildingStyle, h: f32, floor_h: f32, area: f32, street: &dyn Fn(Vec2, Vec2) -> bool) {
    match look {
        Look::Lux => lux(mb, glow, outer, style, h, floor_h, area, street),
        Look::Kiosk => kiosk(mb, glow, outer, h, street),
        Look::Cabin => cabin(mb, glow, outer, style, h),
        Look::Construction => construction(mb, glow, outer, h, floor_h, area, street),
        Look::Plain => {}
    }
}

fn lux(mb: &mut MeshBuilder, glow: &mut MeshBuilder, outer: &[Vec2], style: &BuildingStyle, h: f32, floor_h: f32, area: f32, street: &dyn Fn(Vec2, Vec2) -> bool) {
    let c = geom::centroid(outer);
    let flat = style.pitched.is_none();
    let floors = (h / floor_h).round().max(1.0) as i32;
    let n = outer.len();
    let mut balconies = 0;
    for i in 0..n {
        let (a, b) = (outer[i], outer[(i + 1) % n]);
        let len = a.distance(b);
        if len < 0.8 {
            continue;
        }
        let nr = out_normal(a, b);
        let d = (b - a) / len;
        // gold bands at every floor
        for f in 1..floors {
            let y = f as f32 * floor_h;
            strip(mb, a, b, nr, 0.06, y - 0.1, y + 0.1, GOLD);
        }
        // the glowing gold crown along the parapet
        let top = if flat { h + 0.8 } else { h };
        led_strip(mb, a - d * 0.06, b + d * 0.06, nr, 0.1, top - 0.45, top - 0.15, GOLD_LIGHT, [255, 236, 170]);
        let hc = [70, 52, 20];
        glow.quad_m([v3(a + nr * 0.15, top - 0.15), v3(b + nr * 0.15, top - 0.15), v3(b + nr * 0.15, top + 0.4), v3(a + nr * 0.15, top + 0.4)], [hc, hc, [0; 3], [0; 3]], MAT_ADD);
        // glass balconies with gold rails on most long facades
        if len >= 8.0 && floors >= 3 && h01((a + b) * 0.5, 71) < 0.75 && balconies < 260 {
            let cell = 3.2;
            let cells = (len / cell).floor() as i32;
            let u0 = (len - cells as f32 * cell) * 0.5;
            for k in 0..cells {
                if k % 3 == 1 {
                    continue;
                }
                let p = a + d * (u0 + (k as f32 + 0.5) * cell);
                for f in 1..floors {
                    lux_balcony(mb, p, d, nr, f as f32 * floor_h + 0.1, cell * 0.42);
                    balconies += 1;
                }
            }
        }
        // coloured floodlights washing the street fronts
        if len >= 6.0 && street(a, b) {
            let col = if h01(a, 72) < 0.5 { [80, 16, 58] } else { [80, 58, 16] };
            glow.glow_fan(v3((a + b) * 0.5 + nr * 0.5, h * 0.35), Vec3::new(d.x, 0.0, d.y) * (len * 0.55), Vec3::Y * (h * 0.45), col, MAT_ADD);
        }
    }

    // the entrance: a portico of white columns with gold capitals, a canopy and a red carpet
    let (fa, fb, fnr) = front_edge(outer, street);
    let flen = fa.distance(fb);
    if flen >= 9.0 && floors >= 2 {
        let d = (fb - fa) / flen;
        let m = (fa + fb) * 0.5;
        let ch = (floor_h * 1.4).min(5.5);
        let half = (flen * 0.3).min(5.0);
        for k in [-1.0f32, -0.33, 0.33, 1.0] {
            let p = m + d * (half * k) + fnr * 2.6;
            mb.frustum(p, 0.32, 0.27, 0.0, ch - 0.35, 10, 0.0, MARBLE, None);
            obox(mb, p, d, 0.42, 0.42, ch - 0.35, ch, GOLD, None);
            obox(mb, p, d, 0.45, 0.45, 0.0, 0.3, GOLD, None);
        }
        obox(mb, m + fnr * 1.5, d, half + 0.7, 1.55, ch, ch + 0.5, MARBLE, None);
        led_strip(mb, m - d * (half + 0.7), m + d * (half + 0.7), fnr, 3.07, ch + 0.08, ch + 0.38, GOLD_LIGHT, WARM);
        // red carpet down to the street
        let (p0, p1) = (m - d * 0.8, m + d * 0.8);
        mb.flat_quad(p0 + fnr * 0.05, p1 + fnr * 0.05, p1 + fnr * 4.2, p0 + fnr * 4.2, 0.43, [176, 24, 44]);
        for s in [-1.0f32, 1.0] {
            potted_palm(mb, m + d * ((half + 1.6) * s) + fnr * 1.4, 0.0, 3.2, h01(m, 73 + s as u32));
        }
        glow.glow_fan(v3(m + fnr * 1.6, 0.45), Vec3::new(d.x, 0.0, d.y) * (half + 1.0), Vec3::new(fnr.x, 0.0, fnr.y) * 2.2, [90, 70, 40], MAT_ADD);
    }

    if !flat {
        return;
    }
    let roof_y = h;
    let f = Frame::of(outer);
    let inside = |pts: &[Vec2]| pts.iter().all(|p| geom::point_in_polygon(*p, outer));
    // rooftop infinity pool with a cyan LED rim, loungers and palms
    if area >= 150.0 {
        let (pl, pw) = ((f.hl * 0.55).min(9.0), (f.hw * 0.45).min(3.5));
        let pc = f.p(f.hl * 0.2, 0.0);
        let corners = [f.p(f.hl * 0.2 - pl, -pw), f.p(f.hl * 0.2 + pl, -pw), f.p(f.hl * 0.2 + pl, pw), f.p(f.hl * 0.2 - pl, pw)];
        if pl > 2.0 && pw > 1.2 && inside(&corners) {
            obox(mb, pc, f.e, pl + 0.3, pw + 0.3, roof_y, roof_y + 0.7, MARBLE, None);
            let wy = roof_y + 0.72;
            let wc = [72, 112, 150];
            mb.quad_m([v3(corners[0], wy), v3(corners[1], wy), v3(corners[2], wy), v3(corners[3], wy)], [wc; 4], MAT_WATER);
            for i in 0..4 {
                let (a, b) = (corners[i], corners[(i + 1) % 4]);
                let nr = (a + b) * 0.5 - pc;
                let nr = nr.normalize_or_zero();
                led_strip(mb, a, b, nr, 0.31, roof_y + 0.45, roof_y + 0.65, AQUA, [120, 200, 255]);
            }
            glow.glow_fan(v3(pc, wy + 0.6), Vec3::new(f.e.x, 0.0, f.e.y) * (pl + 2.0), Vec3::new(f.s.x, 0.0, f.s.y) * (pw + 2.0), [10, 60, 80], MAT_ADD);
            for k in 0..3 {
                let lp = f.p(f.hl * 0.2 - pl + 1.5 + k as f32 * 2.0, pw + 1.6);
                if inside(&[lp]) {
                    obox(mb, lp, f.s, 0.95, 0.35, roof_y, roof_y + 0.35, [250, 250, 250], None);
                }
            }
            for sx in [-1.0f32, 1.0] {
                let pp = f.p(f.hl * 0.2 + (pl + 1.2) * sx, -pw - 0.6);
                if inside(&[pp]) {
                    potted_palm(mb, pp, roof_y, 3.4, h01(pp, 74));
                }
            }
        }
    }
    // glass penthouse with a gold frame
    if area >= 320.0 {
        let pc = f.p(-f.hl * 0.45, 0.0);
        let (pl, pw) = ((f.hl * 0.25).min(7.0), (f.hw * 0.55).min(6.0));
        let corners = [f.p(-f.hl * 0.45 - pl, -pw), f.p(-f.hl * 0.45 + pl, -pw), f.p(-f.hl * 0.45 + pl, pw), f.p(-f.hl * 0.45 - pl, pw)];
        if pl > 2.0 && inside(&corners) {
            obox(mb, pc, f.e, pl, pw, roof_y, roof_y + 3.4, [214, 186, 120], Some(Facade::Glass));
            obox(mb, pc, f.e, pl + 0.3, pw + 0.3, roof_y + 3.4, roof_y + 3.75, GOLD, None);
            glow.glow_fan(v3(pc, roof_y + 1.7), Vec3::new(f.e.x, 0.0, f.e.y) * (pl + 1.5), Vec3::Y * 2.5, [50, 40, 24], MAT_ADD);
        }
    }
    // rooftop sign on a steel frame, set back from the front edge
    if h >= 9.0 {
        let (sa, sb, snr) = (fa, fb, fnr);
        let len = sa.distance(sb);
        if len >= 8.0 {
            let d = (sb - sa) / len;
            let word = pick(&ROOF_WORDS, h01(c, 75));
            let col = pick(&SIGN_COLS, h01(c, 76));
            let lh = (len * 0.11).clamp(1.4, 3.0);
            let px = (lh / 5.0).min(len * 0.8 / text_cols(word));
            let half = text_cols(word) * px * 0.5 + 0.6;
            let m = (sa + sb) * 0.5 - snr * 1.2;
            let (y0, y1) = (roof_y + 0.8, roof_y + 0.8 + px * 5.0 + 1.0);
            if inside(&[m - d * half, m + d * half]) {
                for k in [-1.0f32, 0.0, 1.0] {
                    let p = m + d * (half * k) - snr * 0.3;
                    mb.beam(v3(p, roof_y), v3(p, y1), 0.07, STEEL);
                }
                mb.beam(v3(m - d * half - snr * 0.3, y0 + 0.3), v3(m + d * half - snr * 0.3, y0 + 0.3), 0.06, STEEL);
                mb.beam(v3(m - d * half - snr * 0.3, y1 - 0.2), v3(m + d * half - snr * 0.3, y1 - 0.2), 0.06, STEEL);
                // a dark plate behind the letters, so they do not read mirrored from behind
                obox(mb, m - snr * 0.12, d, half, 0.06, y0 + 0.2, y1 - 0.1, DARK, None);
                sign_text(mb, glow, m, snr, half, (y0 + y1) * 0.5, lh, word, col);
            }
        }
    }
}

fn lux_balcony(mb: &mut MeshBuilder, p: Vec2, d: Vec2, n: Vec2, y: f32, w: f32) {
    let depth = 1.3;
    let (a0, b0) = (p - d * w, p + d * w);
    let (a1, b1) = (a0 + n * depth, b0 + n * depth);
    let slab = [236, 234, 230];
    mb.quad([v3(a0, y), v3(b0, y), v3(b1, y), v3(a1, y)], shade(slab, Vec3::Y));
    mb.quad([v3(a0, y - 0.2), v3(b0, y - 0.2), v3(b1, y - 0.2), v3(a1, y - 0.2)], shade(slab, -Vec3::Y));
    let glass = [176, 222, 232];
    let (n3, d3) = (Vec3::new(n.x, 0.0, n.y), Vec3::new(d.x, 0.0, d.y));
    mb.quad([v3(a1, y - 0.2), v3(b1, y - 0.2), v3(b1, y + 1.0), v3(a1, y + 1.0)], shade(glass, n3));
    mb.quad([v3(a0, y - 0.2), v3(a1, y - 0.2), v3(a1, y + 1.0), v3(a0, y + 1.0)], shade(glass, -d3));
    mb.quad([v3(b0, y - 0.2), v3(b1, y - 0.2), v3(b1, y + 1.0), v3(b0, y + 1.0)], shade(glass, d3));
    let (ra, rb) = (a1 + n * 0.03, b1 + n * 0.03);
    mb.quad([v3(ra, y + 0.98), v3(rb, y + 0.98), v3(rb, y + 1.1), v3(ra, y + 1.1)], shade(GOLD, n3));
}

fn kiosk(mb: &mut MeshBuilder, glow: &mut MeshBuilder, outer: &[Vec2], h: f32, street: &dyn Fn(Vec2, Vec2) -> bool) {
    let c = geom::centroid(outer);
    let (a, b, nr) = front_edge(outer, street);
    let len = a.distance(b);
    if len >= 2.5 {
        // a big sign box on the roof edge over the front
        let d = (b - a) / len;
        let m = (a + b) * 0.5;
        let half = (len * 0.48).min(6.0);
        let word = pick(&STALL_WORDS, h01(c, 80));
        let box_col = pick(&LOUD, h01(c, 81));
        obox(mb, m + nr * 0.2, d, half, 0.25, h, h + 1.6, box_col, None);
        sign_text(mb, glow, m + nr * 0.47, nr, half * 0.95, h + 0.8, 1.1, word, if h01(c, 82) < 0.5 { [255, 255, 240] } else { [255, 236, 90] });
        led_strip(mb, m - d * half, m + d * half, nr, 0.47, h + 0.02, h + 0.14, PINK, AQUA);
    }
    // string lights around the roof
    let n = outer.len();
    for i in 0..n {
        let (p, q) = (outer[i], outer[(i + 1) % n]);
        if p.distance(q) > 0.8 {
            led_strip(mb, p, q, out_normal(p, q), 0.08, h - 0.2, h - 0.08, BULBS[i % 5], BULBS[(i + 2) % 5]);
        }
    }
    // the odd giant ice cream or beer mug on the roof
    let r = h01(c, 83);
    if r < 0.4 && geom::point_in_polygon(c, outer) {
        if r < 0.22 {
            ice_cream(mb, glow, c, h, 1.0);
        } else {
            beer_mug(mb, c, h, 1.0);
        }
    }
}

/// A giant fibreglass ice-cream cone with three scoops.
fn ice_cream(mb: &mut MeshBuilder, glow: &mut MeshBuilder, p: Vec2, y: f32, s: f32) {
    mb.frustum(p, 0.12 * s, 0.9 * s, y, y + 2.6 * s, 10, 0.0, [214, 160, 90], None);
    let scoops = [[255, 150, 190], [250, 244, 226], [130, 80, 56]];
    for (k, col) in scoops.iter().enumerate() {
        let y0 = y + (2.5 + k as f32 * 0.75) * s;
        let r = (1.0 - k as f32 * 0.14) * s;
        mb.frustum(p, r, r * 1.05, y0, y0 + 0.35 * s, 10, 0.3, *col, None);
        mb.frustum(p, r * 1.05, r * 0.55, y0 + 0.35 * s, y0 + 0.85 * s, 10, 0.3, *col, None);
    }
    mb.frustum(p, 0.18 * s, 0.0, y + 4.6 * s, y + 5.0 * s, 6, 0.0, [220, 30, 50], None);
    glow.glow_fan(v3(p, y + 3.4 * s), Vec3::X * (2.0 * s), Vec3::Y * (2.6 * s), [60, 26, 40], MAT_ADD);
}

/// A giant beer mug with a foam head.
fn beer_mug(mb: &mut MeshBuilder, p: Vec2, y: f32, s: f32) {
    mb.frustum(p, 0.85 * s, 0.85 * s, y, y + 2.2 * s, 12, 0.0, [250, 196, 40], None);
    mb.frustum(p, 0.95 * s, 0.9 * s, y + 2.2 * s, y + 2.7 * s, 12, 0.0, [252, 250, 240], None);
    let hx = p + Vec2::new(1.0, 0.0) * s;
    mb.beam(v3(hx, y + 0.5 * s), v3(hx + Vec2::new(0.5, 0.0) * s, y + 0.7 * s), 0.12 * s, [240, 240, 236]);
    mb.beam(v3(hx + Vec2::new(0.5, 0.0) * s, y + 0.7 * s), v3(hx + Vec2::new(0.5, 0.0) * s, y + 1.7 * s), 0.12 * s, [240, 240, 236]);
    mb.beam(v3(hx + Vec2::new(0.5, 0.0) * s, y + 1.7 * s), v3(hx, y + 1.9 * s), 0.12 * s, [240, 240, 236]);
}

fn cabin(mb: &mut MeshBuilder, glow: &mut MeshBuilder, outer: &[Vec2], style: &BuildingStyle, h: f32) {
    let c = geom::centroid(outer);
    let n = outer.len();
    // fairy lights along the eaves on most of them
    if h01(c, 84) < 0.7 {
        let k0 = (h01(c, 85) * 5.0) as usize;
        let y = if style.pitched.is_some() { h - 0.34 } else { h - 0.15 };
        for i in 0..n {
            let (p, q) = (outer[i], outer[(i + 1) % n]);
            if p.distance(q) > 0.8 {
                led_strip(mb, p, q, out_normal(p, q), 0.07, y - 0.09, y, BULBS[(i + k0) % 5], BULBS[(i + k0 + 1) % 5]);
            }
        }
        glow.glow_fan(v3(c, y), Vec3::X * 7.0, Vec3::Z * 7.0, [18, 12, 10], MAT_ADD);
    }
    // a pink flamingo on the lawn
    if h01(c, 86) < 0.25 {
        let mut best = (outer[0], outer[1 % n], 0.0f32);
        for i in 0..n {
            let (p, q) = (outer[i], outer[(i + 1) % n]);
            if p.distance(q) > best.2 {
                best = (p, q, p.distance(q));
            }
        }
        let (p, q, _) = best;
        let nr = out_normal(p, q);
        flamingo(mb, (p + q) * 0.5 + nr * 1.8, (q - p).normalize_or_zero(), 1.0, 0.0);
    }
}

/// A building site: an unfinished top floor of bare columns, a sales banner and a tower crane.
fn construction(mb: &mut MeshBuilder, glow: &mut MeshBuilder, outer: &[Vec2], h: f32, floor_h: f32, area: f32, street: &dyn Fn(Vec2, Vec2) -> bool) {
    let c = geom::centroid(outer);
    let n = outer.len();
    let concrete = [190, 186, 180];
    for i in 0..n {
        let (a, b) = (outer[i], outer[(i + 1) % n]);
        let len = a.distance(b);
        let steps = (len / 4.0).ceil().max(1.0) as i32;
        let inward = -out_normal(a, b) * 0.3;
        for k in 0..steps {
            let p = a + (b - a) * (k as f32 / steps as f32) + inward;
            obox(mb, p, (b - a) / len.max(1e-3), 0.22, 0.22, h, h + floor_h, concrete, None);
            // rebar sticking out of the columns
            mb.beam(v3(p, h + floor_h), v3(p, h + floor_h + 0.9), 0.03, [120, 70, 50]);
        }
    }
    // the sales banner across the front
    let (a, b, nr) = front_edge(outer, street);
    let len = a.distance(b);
    if len >= 8.0 && h >= 7.0 {
        let d = (b - a) / len;
        let m = (a + b) * 0.5 + nr * 0.12;
        let half = (len * 0.45).min(14.0);
        let (y0, y1) = (h * 0.45, (h * 0.45 + 5.0).min(h - 0.5));
        mb.quad_m([v3(m - d * half, y0), v3(m + d * half, y0), v3(m + d * half, y1), v3(m - d * half, y1)], [[246, 244, 238]; 4], 0);
        mb.quad_m([v3(m - d * half + nr * 0.01, y0), v3(m + d * half + nr * 0.01, y0), v3(m + d * half + nr * 0.01, y0 + 0.5), v3(m - d * half + nr * 0.01, y0 + 0.5)], [GOLD; 4], 0);
        sign_text(mb, glow, m + nr * 0.02, nr, half * 0.92, y1 - (y1 - y0) * 0.36, ((y1 - y0) * 0.4).min(2.2), "APARTAMENTY PREMIUM", [20, 30, 80]);
        sign_text(mb, glow, m + nr * 0.02, nr, half * 0.6, y0 + (y1 - y0) * 0.3, ((y1 - y0) * 0.2).min(1.0), "SPRZEDAŻ 24H", [200, 30, 60]);
    }
    // a tower crane standing in the building's core
    if area >= 250.0 && geom::point_in_polygon(c, outer) {
        let f = Frame::of(outer);
        tower_crane(mb, glow, c, f.e, h + 22.0, (f.hl * 1.4).clamp(18.0, 34.0));
    }
}

/// A yellow tower crane: a lattice mast, a jib along `dir` with a trolley and hook, a counter-jib
/// with its weights, a cab and a red light on top.
fn tower_crane(mb: &mut MeshBuilder, glow: &mut MeshBuilder, base: Vec2, dir: Vec2, top: f32, jib: f32) {
    let yellow = [250, 200, 30];
    let side = perp(dir);
    let w = 0.9;
    let corner = |k: i32| base + dir * (if k == 0 || k == 3 { -w } else { w }) + side * (if k < 2 { -w } else { w });
    for k in 0..4 {
        mb.beam(v3(corner(k), 0.0), v3(corner(k), top), 0.09, yellow);
    }
    let mut y = 0.0;
    while y < top - 0.1 {
        for k in 0..4 {
            let (p, q) = (corner(k), corner((k + 1) % 4));
            mb.beam(v3(p, y), v3(q, y + 2.0), 0.04, yellow);
        }
        y += 2.0;
    }
    // cab, jib and counter-jib
    obox(mb, base + side * 1.3, dir, 1.0, 0.7, top - 2.2, top, [240, 240, 236], None);
    let (j0, j1) = (base - dir * (jib * 0.3), base + dir * jib);
    for s in [-0.6f32, 0.6] {
        mb.beam(v3(j0 + side * s, top), v3(j1 + side * s, top), 0.07, yellow);
    }
    mb.beam(v3(base, top + 1.6), v3(j1, top + 0.2), 0.06, yellow);
    mb.beam(v3(base, top + 1.6), v3(j0, top + 0.2), 0.06, yellow);
    let tip = v3(base, top + 4.0);
    mb.beam(v3(base, top), tip, 0.1, yellow);
    mb.beam(tip, v3(j1, top), 0.03, STEEL);
    mb.beam(tip, v3(j0, top), 0.03, STEEL);
    let mut t = 0.0;
    while t < jib {
        let p = base + dir * t;
        mb.beam(v3(p - side * 0.6, top), v3(p + dir * 1.5, top + 0.9), 0.03, yellow);
        mb.beam(v3(p + side * 0.6, top), v3(p + dir * 1.5, top + 0.9), 0.03, yellow);
        t += 3.0;
    }
    obox(mb, j0 + dir * 1.2, dir, 1.2, 0.9, top - 1.6, top, [130, 130, 136], None);
    // trolley, cable and a pallet of blocks
    let tr = base + dir * (jib * 0.6);
    obox(mb, tr, dir, 0.5, 0.7, top - 0.5, top, [60, 60, 66], None);
    mb.beam(v3(tr, top - 0.5), v3(tr, top * 0.55), 0.025, [40, 40, 44]);
    obox(mb, tr, dir, 0.7, 0.6, top * 0.55 - 1.0, top * 0.55, [170, 120, 90], None);
    mb.glow_box(tip - Vec3::splat(0.18), tip + Vec3::splat(0.18), [255, 30, 40]);
    mb.glow_box(v3(j1, top) - Vec3::splat(0.15), v3(j1, top) + Vec3::splat(0.15), [255, 30, 40]);
    glow.glow_fan(tip, Vec3::X * 1.6, Vec3::Y * 1.6, [110, 8, 14], MAT_ADD);
}

/// A plastic lawn flamingo (or a giant one with `s` > 1).
fn flamingo(mb: &mut MeshBuilder, p: Vec2, dir: Vec2, s: f32, y: f32) {
    let pink = [255, 110, 170];
    let side = perp(dir);
    for k in [-0.08f32, 0.08] {
        mb.beam(v3(p + side * (k * s), y), v3(p + side * (k * s), y + 0.75 * s), 0.02 * s, [60, 50, 56]);
    }
    obox(mb, p, dir, 0.32 * s, 0.14 * s, y + 0.72 * s, y + 1.0 * s, pink, None);
    let neck0 = v3(p + dir * (0.26 * s), y + 0.95 * s);
    let neck1 = v3(p + dir * (0.38 * s), y + 1.45 * s);
    let head = v3(p + dir * (0.3 * s), y + 1.6 * s);
    mb.beam(neck0, neck1, 0.05 * s, pink);
    mb.beam(neck1, head, 0.05 * s, pink);
    mb.beam(head, head + v3(dir * (0.2 * s), -0.12 * s), 0.035 * s, [30, 30, 34]);
}

// ------------------------------------------------------------------ street lamps and palms

/// A gold double-globe street lamp at `base`, its arm towards `head`, with a gold-pink pool.
pub fn lamp(ch: &mut Chunks, base: Vec2, head: Vec2, road: Vec2, d: Vec2, n: Vec2, hw: f32, y: f32) {
    let ph = 5.8;
    {
        let mb = ch.at(base);
        mb.frustum(base, 0.28, 0.22, 0.0, 0.7, 8, 0.0, GOLD, None);
        mb.frustum(base, 0.1, 0.08, 0.7, ph, 8, 0.0, GOLD, None);
        let arm = (head - base).normalize_or_zero();
        let (l, r) = (base + arm * 0.9, base - arm * 0.9);
        mb.beam(v3(l, ph - 0.1), v3(r, ph - 0.1), 0.05, GOLD);
        for g in [l, r] {
            globe(mb, g, ph + 0.3, 0.3, [255, 236, 196]);
        }
        mb.frustum(base, 0.12, 0.0, ph, ph + 0.8, 6, 0.0, GOLD, None);
    }
    let g = ch.glow_at(base);
    g.glow_fan(v3(base, ph + 0.25), Vec3::X * 2.0, Vec3::Y * 1.6, [130, 100, 60], MAT_ADD);
    g.glow_fan(v3(base, ph + 0.25), Vec3::Z * 2.0, Vec3::Y * 1.6, [130, 100, 60], MAT_ADD);
    let pool = road + n * (hw * 0.35);
    g.glow_fan(v3(pool, y + 0.07), Vec3::new(d.x, 0.0, d.y) * 8.0, Vec3::new(n.x, 0.0, n.y) * (hw * 0.95 + 0.8).min(7.0), [110, 66, 62], MAT_ADD);
}

/// A self-lit round lamp globe centred at height `y`.
fn globe(mb: &mut MeshBuilder, p: Vec2, y: f32, r: f32, col: [u8; 3]) {
    let s = mb.v.len();
    mb.frustum(p, r * 0.45, r, y - r * 0.7, y, 8, 0.0, col, None);
    mb.frustum(p, r, r * 0.45, y, y + r * 0.7, 8, 0.0, col, None);
    mb.frustum(p, r * 0.45, 0.0, y + r * 0.7, y + r * 0.95, 8, 0.0, col, None);
    for v in &mut mb.v[s..] {
        v.col = [col[0], col[1], col[2], MAT_GLOW];
    }
}

/// A palm with LED bands wrapped round the trunk and a coloured uplight.
pub fn led_palm(ch: &mut Chunks, p: Vec2) {
    let (a, b) = (h01(p, 3), h01(p, 4));
    crate::world::palm(ch.at(p), p, a, b);
    // the same trunk curve as world::palm
    let height = 7.5 + b * 6.0;
    let la = a * TAU;
    let lean = Vec2::new(la.cos(), la.sin()) * (0.6 + b * 1.6);
    let pair = if h01(p, 90) < 0.5 { (PINK, AQUA) } else { (GOLD_LIGHT, [190, 110, 255]) };
    let mb = ch.at(p);
    for (k, t) in [0.12f32, 0.27, 0.42, 0.57, 0.72].iter().enumerate() {
        let c = v3(p + lean * (t * t), height * t);
        let col = if k % 2 == 0 { pair.0 } else { pair.1 };
        mb.glow_box(c - Vec3::new(0.3, 0.05, 0.3), c + Vec3::new(0.3, 0.05, 0.3), col);
    }
    let top = v3(p + lean, height);
    ch.glow_at(p).glow_fan(top - Vec3::Y * 0.4, Vec3::X * 3.5, Vec3::Z * 3.5, scale(pair.0, 0.18), MAT_ADD);
}

/// Palms in rows along both sides of a road in the resort. `blocked` rejects spots in
/// buildings or on other roads.
pub fn road_palms(ch: &mut Chunks, pts: &[Vec2], hw: f32, blocked: &dyn Fn(Vec2) -> bool) -> usize {
    let mut placed = 0;
    let mut s = 7.0;
    let total: f32 = pts.windows(2).map(|w| w[0].distance(w[1])).sum();
    while s < total - 4.0 {
        let (p, d) = crate::world::point_at(pts, s);
        for side in [-1.0f32, 1.0] {
            let q = p + perp(d) * (side * (hw + 3.2));
            if in_resort(q) && !blocked(q) {
                led_palm(ch, q);
                placed += 1;
            }
        }
        s += 17.0;
    }
    placed
}

// ------------------------------------------------------------------ the deptak and the set pieces

fn near_drivable(segs: &[RoadSeg], grid: &Grid, p: Vec2, r: f32) -> bool {
    let mut hit = false;
    grid.query(p - Vec2::splat(r), p + Vec2::splat(r), |i| {
        let s = &segs[i as usize];
        if hit || !matches!(s.kind, RoadKind::Major | RoadKind::Minor | RoadKind::Living | RoadKind::Service) {
            return;
        }
        let (q, _) = geom::closest_point_on_segment(p, s.a, s.b);
        hit = q.distance_squared(p) < r * r;
    });
    hit
}

fn box_walls(walls: &mut Vec<(Vec2, Vec2)>, c: Vec2, ax: Vec2, hl: f32, hw: f32) {
    let s = perp(ax);
    let r = [c - ax * hl - s * hw, c + ax * hl - s * hw, c + ax * hl + s * hw, c - ax * hl + s * hw];
    for i in 0..4 {
        walls.push((r[i], r[(i + 1) % 4]));
    }
}

/// Builds the resort's set pieces. `in_building` tests building footprints. Returns the number of props.
pub fn build(ch: &mut Chunks, data: &MapData, segs: &[RoadSeg], grid: &Grid, walls: &mut Vec<(Vec2, Vec2)>, in_building: &dyn Fn(Vec2) -> bool) -> usize {
    let mut count = 0;
    let clear = |p: Vec2, ax: Vec2, hl: f32, hw: f32| {
        let s = perp(ax);
        in_resort(p) && !near_drivable(segs, grid, p, hl.max(hw) + 1.0) && [p, p + ax * hl + s * hw, p - ax * hl + s * hw, p + ax * hl - s * hw, p - ax * hl - s * hw].iter().all(|q| !in_building(*q))
    };

    // ---- the deptak: ul. Kościuszki, the promenades and the other pedestrian streets
    for w in &data.ways {
        let t = &w.tags;
        let (hwy, name) = (tag(t, "highway"), tag(t, "name"));
        let deptak = hwy == "pedestrian" || (matches!(hwy, "footway" | "path") && name.starts_with("Promenada"));
        if !deptak || w.pts.len() < 2 || !in_resort(w.pts[w.pts.len() / 2]) {
            continue;
        }
        let hw = if hwy == "pedestrian" { 3.0 } else { 1.1 };
        count += string_lights(ch, &w.pts, hw, &|p| in_building(p) || near_drivable(segs, grid, p, 1.5));
        count += stalls(ch, walls, &w.pts, hw, &clear);
    }

    // ---- the artworks: gold walruses, the queen of the promenade, the MIELNO letters
    for p in &data.points {
        let t = &p.tags;
        if tag(t, "tourism") != "artwork" || !in_resort(p.pos) {
            continue;
        }
        let name = tag(t, "name");
        let face = nearest_path_normal(segs, grid, p.pos);
        let mut mb = MeshBuilder::new();
        let mut glow = MeshBuilder::new();
        if name == "Mielno" {
            big_letters(&mut mb, &mut glow, walls, p.pos, face, "MIELNO");
        } else if name.starts_with("Mors") {
            walrus(&mut mb, &mut glow, p.pos, face);
            box_walls(walls, p.pos, face, 1.6, 1.6);
        } else if name.contains("Królowa") {
            queen(&mut mb, &mut glow, p.pos, face);
            box_walls(walls, p.pos, face, 1.4, 1.4);
        } else {
            gold_sculpture(&mut mb, &mut glow, p.pos);
            box_walls(walls, p.pos, face, 1.2, 1.2);
        }
        ch.at(p.pos).append(&mb);
        ch.glow_at(p.pos).append(&glow);
        count += 1;
    }

    // ---- a Ferris wheel on Skwer Mieleńskich Osadników, by the deptak
    if let Some(a) = data.areas.iter().find(|a| tag(&a.tags, "leisure") == "park" && tag(&a.tags, "name").contains("Osadników")) {
        let outer = geom::open_ring(&a.outer);
        if outer.len() >= 3 {
            let f = Frame::of(&outer);
            let mut mb = MeshBuilder::new();
            let mut glow = MeshBuilder::new();
            ferris_wheel(&mut mb, &mut glow, walls, &f);
            ch.at(f.c).append(&mb);
            ch.glow_at(f.c).append(&glow);
            count += 1;
        }
    }

    // ---- billboards along the main roads and gold arches where they enter the town
    for w in &data.ways {
        let t = &w.tags;
        if !matches!(tag(t, "highway"), "primary" | "secondary" | "tertiary") || w.pts.len() < 2 {
            continue;
        }
        count += billboards(ch, &w.pts, &clear);
    }
    for (lat, lon, k) in [(54.2500, 16.0596, 0u32), (54.2530, 16.0385, 1), (54.2755, 16.1125, 2)] {
        if let Some((q, d)) = nearest_major(segs, grid, osm::project(lat, lon), 160.0) {
            let mut mb = MeshBuilder::new();
            let mut glow = MeshBuilder::new();
            arch(&mut mb, &mut glow, walls, q, d, k);
            ch.at(q).append(&mb);
            ch.glow_at(q).append(&glow);
            count += 1;
        }
    }

    // ---- the beach: lifeguard towers, beach bars and inflatables along the coast
    count += coast(ch, data, walls, in_building);
    count
}

/// The unit normal of the nearest street or path at `p`, pointing towards `p` (the direction a
/// statue there should face); east if there is none.
fn nearest_path_normal(segs: &[RoadSeg], grid: &Grid, p: Vec2) -> Vec2 {
    let r = 40.0;
    let mut best: Option<(f32, Vec2)> = None;
    grid.query(p - Vec2::splat(r), p + Vec2::splat(r), |i| {
        let s = &segs[i as usize];
        let (q, _) = geom::closest_point_on_segment(p, s.a, s.b);
        let d = q.distance(p);
        if d > 0.3 && best.map(|b| d < b.0).unwrap_or(true) {
            best = Some((d, (q - p) / d));
        }
    });
    best.map(|b| b.1).unwrap_or(Vec2::X)
}

fn nearest_major(segs: &[RoadSeg], grid: &Grid, p: Vec2, r: f32) -> Option<(Vec2, Vec2)> {
    let mut best: Option<(f32, Vec2, Vec2)> = None;
    grid.query(p - Vec2::splat(r), p + Vec2::splat(r), |i| {
        let s = &segs[i as usize];
        if s.kind != RoadKind::Major {
            return;
        }
        let (q, _) = geom::closest_point_on_segment(p, s.a, s.b);
        let d = q.distance(p);
        if d < r && best.map(|b| d < b.0).unwrap_or(true) {
            best = Some((d, q, (s.b - s.a).normalize_or_zero()));
        }
    });
    best.map(|b| (b.1, b.2))
}

/// Strings of coloured bulbs across the deptak every 8 m, sagging between two posts.
fn string_lights(ch: &mut Chunks, pts: &[Vec2], hw: f32, blocked: &dyn Fn(Vec2) -> bool) -> usize {
    let total: f32 = pts.windows(2).map(|w| w[0].distance(w[1])).sum();
    let mut s = 4.0;
    let mut k = 0;
    let mut placed = 0;
    while s < total - 2.0 {
        let (p, d) = crate::world::point_at(pts, s);
        s += 8.0;
        k += 1;
        let n = perp(d);
        let (l, r) = (p - n * (hw + 0.5), p + n * (hw + 0.5));
        if blocked(l) || blocked(r) {
            continue;
        }
        let mut mb = MeshBuilder::new();
        let top = 4.4;
        for e in [l, r] {
            mb.beam(v3(e, 0.0), v3(e, top + 0.2), 0.06, DARK);
        }
        let bulbs = ((hw * 2.0 + 1.0) / 0.7).ceil() as i32;
        for j in 0..=bulbs {
            let t = j as f32 / bulbs as f32;
            let y = top - 0.75 * (1.0 - (2.0 * t - 1.0).powi(2));
            let c = v3(l + (r - l) * t, y);
            mb.glow_box(c - Vec3::splat(0.08), c + Vec3::splat(0.08), BULBS[(j as usize + k) % 5]);
        }
        ch.at(p).append(&mb);
        if k % 2 == 0 {
            let g = ch.glow_at(p);
            g.glow_fan(v3(p, 0.45), Vec3::new(d.x, 0.0, d.y) * 5.0, Vec3::new(n.x, 0.0, n.y) * (hw + 1.0), [44, 30, 30], MAT_ADD);
            g.glow_fan(v3(p, top - 0.4), Vec3::new(n.x, 0.0, n.y) * (hw + 1.0), Vec3::Y * 1.0, [40, 26, 36], MAT_ADD);
        }
        placed += 1;
    }
    placed
}

/// Stalls along the deptak, alternating sides every 11 m where there is room.
fn stalls(ch: &mut Chunks, walls: &mut Vec<(Vec2, Vec2)>, pts: &[Vec2], hw: f32, clear: &dyn Fn(Vec2, Vec2, f32, f32) -> bool) -> usize {
    let total: f32 = pts.windows(2).map(|w| w[0].distance(w[1])).sum();
    let mut s = 6.0;
    let mut k = 0;
    let mut placed = 0;
    while s < total - 3.0 {
        let (p, d) = crate::world::point_at(pts, s);
        s += 11.0;
        k += 1;
        let side = if k % 2 == 0 { 1.0 } else { -1.0 };
        let n = perp(d) * side;
        let c = p + n * (hw + 1.9);
        if !clear(c, d, 1.6, 1.2) {
            continue;
        }
        let mut mb = MeshBuilder::new();
        let mut glow = MeshBuilder::new();
        stall(&mut mb, &mut glow, c, d, -n, h01(c, 91));
        ch.at(c).append(&mb);
        ch.glow_at(c).append(&glow);
        box_walls(walls, c, d, 1.5, 1.1);
        placed += 1;
    }
    placed
}

/// A seaside stall: a coloured box with a lit serving hatch, a striped awning and a sign.
fn stall(mb: &mut MeshBuilder, glow: &mut MeshBuilder, c: Vec2, d: Vec2, front: Vec2, h: f32) {
    let col = pick(&LOUD, h);
    obox(mb, c, d, 1.5, 1.1, 0.0, 2.6, col, None);
    let f = c + front * 1.11;
    let (a, b) = (f - d * 1.2, f + d * 1.2);
    mb.quad_m([v3(a, 0.95), v3(b, 0.95), v3(b, 2.0), v3(a, 2.0)], [[255, 226, 170]; 4], MAT_GLOW);
    obox(mb, f + front * 0.2, d, 1.4, 0.25, 0.9, 1.0, [240, 240, 236], None);
    // striped awning
    let stripes = 6;
    for k in 0..stripes {
        let (s0, s1) = (-1.5 + 3.0 * k as f32 / stripes as f32, -1.5 + 3.0 * (k + 1) as f32 / stripes as f32);
        let cc = if k % 2 == 0 { pick(&LOUD, h * 7.0 % 1.0) } else { [250, 248, 240] };
        let (p0, p1) = (f + d * s0, f + d * s1);
        mb.quad([v3(p0, 2.55), v3(p1, 2.55), v3(p1 + front * 1.0, 2.05), v3(p0 + front * 1.0, 2.05)], shade(cc, Vec3::new(front.x, 1.6, front.y)));
    }
    // sign box on the roof
    let word = pick(&STALL_WORDS, h01(c, 92));
    obox(mb, c, d, 1.5, 0.12, 2.6, 3.4, [250, 250, 246], None);
    let tc = pick(&[[255, 40, 140], [20, 120, 220], [230, 40, 40], [120, 40, 200]], h01(c, 93));
    sign_text(mb, glow, c + front * 0.13, front, 1.45, 3.0, 0.6, word, tc);
    sign_text(mb, glow, c - front * 0.13, -front, 1.45, 3.0, 0.6, word, tc);
    glow.glow_fan(v3(f + front * 1.5, 0.45), Vec3::new(d.x, 0.0, d.y) * 2.5, Vec3::new(front.x, 0.0, front.y) * 2.0, [70, 56, 40], MAT_ADD);
}

/// Giant gold letters on a marble plinth, with LED edges, facing the deptak.
fn big_letters(mb: &mut MeshBuilder, glow: &mut MeshBuilder, walls: &mut Vec<(Vec2, Vec2)>, p: Vec2, face: Vec2, text: &str) {
    let dir = -perp(face); // text runs left to right as seen from the deptak
    let px = 0.55;
    let cols = text_cols(text);
    let half = cols * px * 0.5;
    let start = p - dir * half;
    obox(mb, p, dir, half + 0.8, 1.0, 0.0, 0.5, MARBLE, None);
    led_strip(mb, p - dir * (half + 0.8), p + dir * (half + 0.8), face, 1.02, 0.15, 0.35, PINK, AQUA);
    box_walls(walls, p, dir, half + 0.8, 1.0);
    let mut x0 = 0.0;
    for ch in text.chars() {
        let rows = glyph(ch);
        for (k, row) in rows.iter().enumerate() {
            for (j, bit) in row.chars().enumerate() {
                if bit != '1' {
                    continue;
                }
                let c = start + dir * ((x0 + j as f32 + 0.5) * px);
                let y1 = 0.5 + (5 - k) as f32 * px;
                obox(mb, c, dir, px * 0.5, 0.35, y1 - px, y1, GOLD, None);
                // LED dots on the front face
                let fc = c + face * 0.36;
                mb.glow_box(v3(fc, y1 - px * 0.5) - Vec3::splat(0.05), v3(fc, y1 - px * 0.5) + Vec3::splat(0.05), [255, 244, 210]);
            }
        }
        x0 += rows[0].len() as f32 + 1.0;
    }
    glow.glow_fan(v3(p + face * 1.5, 1.8), Vec3::new(dir.x, 0.0, dir.y) * (half + 2.0), Vec3::Y * 2.2, [90, 66, 24], MAT_ADD);
    glow.glow_fan(v3(p + face * 2.0, 0.45), Vec3::new(dir.x, 0.0, dir.y) * (half + 2.0), Vec3::new(face.x, 0.0, face.y) * 2.5, [60, 40, 20], MAT_ADD);
}

/// A marble pedestal with a pink LED ring.
fn pedestal(mb: &mut MeshBuilder, glow: &mut MeshBuilder, p: Vec2, r: f32, h: f32) {
    mb.frustum(p, r, r * 0.92, 0.0, h, 12, 0.0, MARBLE, None);
    mb.frustum(p, r * 1.04, r * 1.04, h - 0.18, h, 12, 0.0, GOLD, None);
    let s = mb.v.len();
    mb.frustum(p, r * 1.01, r * 1.01, 0.15, 0.3, 12, 0.0, PINK, None);
    for v in &mut mb.v[s..] {
        v.col = [PINK[0], PINK[1], PINK[2], MAT_GLOW];
    }
    glow.glow_fan(v3(p, h + 1.2), Vec3::X * (r + 1.5), Vec3::Y * 2.5, [70, 50, 20], MAT_ADD);
    glow.glow_fan(v3(p, h + 1.2), Vec3::Z * (r + 1.5), Vec3::Y * 2.5, [70, 50, 20], MAT_ADD);
    glow.glow_fan(v3(p, 0.42), Vec3::X * (r + 2.5), Vec3::Z * (r + 2.5), [50, 10, 36], MAT_ADD);
}

/// A gold walrus in sunglasses, sitting up on its front flippers (the "morsy", Mielno's winter swimmers).
fn walrus(mb: &mut MeshBuilder, glow: &mut MeshBuilder, p: Vec2, face: Vec2) {
    let y = 0.8;
    pedestal(mb, glow, p, 1.6, y);
    let back = p - face * 0.5;
    mb.frustum(back, 1.15, 1.2, y, y + 0.6, 10, 0.0, GOLD, None);
    mb.frustum(back + face * 0.15, 1.2, 0.95, y + 0.6, y + 1.6, 10, 0.0, GOLD, None);
    mb.frustum(back + face * 0.3, 0.95, 0.75, y + 1.6, y + 2.3, 10, 0.0, GOLD, None);
    let head = back + face * 0.55;
    mb.frustum(head, 0.75, 0.62, y + 2.3, y + 2.8, 10, 0.0, GOLD, None);
    mb.frustum(head, 0.62, 0.2, y + 2.8, y + 3.1, 10, 0.0, GOLD, None);
    // muzzle, tusks and sunglasses
    let muzzle = head + face * 0.55;
    obox(mb, muzzle, perp(face), 0.42, 0.22, y + 2.2, y + 2.55, [236, 196, 100], None);
    for s in [-0.22f32, 0.22] {
        let root = v3(muzzle + perp(face) * s + face * 0.12, y + 2.25);
        mb.beam(root, root + v3(face * 0.25, -1.0), 0.06, [250, 248, 236]);
    }
    let gl = head + face * 0.5;
    obox(mb, gl, perp(face), 0.55, 0.06, y + 2.62, y + 2.82, [20, 20, 28], None);
    mb.glow_box(v3(gl + face * 0.07 + perp(face) * 0.3, y + 2.78) - Vec3::splat(0.04), v3(gl + face * 0.07 + perp(face) * 0.3, y + 2.78) + Vec3::splat(0.04), [255, 255, 255]);
    // front flippers
    for s in [-1.0f32, 1.0] {
        let root = back + perp(face) * (0.95 * s) + face * 0.4;
        mb.tri(v3(root, y + 1.4), v3(root + face * 0.7 + perp(face) * (0.35 * s), y + 0.02), v3(root - face * 0.3 + perp(face) * (0.3 * s), y + 0.02), shade(GOLD, Vec3::new(s * perp(face).x, 0.3, s * perp(face).y)));
    }
}

/// The "Queen of the Promenade" as a gold statue holding up a glowing star.
fn queen(mb: &mut MeshBuilder, glow: &mut MeshBuilder, p: Vec2, face: Vec2) {
    let y = 1.6;
    pedestal(mb, glow, p, 1.4, y);
    mb.frustum(p, 0.95, 0.38, y, y + 2.2, 12, 0.0, GOLD, None);
    mb.frustum(p, 0.38, 0.3, y + 2.2, y + 3.0, 10, 0.0, GOLD, None);
    mb.frustum(p, 0.14, 0.14, y + 3.0, y + 3.15, 8, 0.0, GOLD, None);
    mb.frustum(p, 0.24, 0.2, y + 3.15, y + 3.6, 8, 0.0, GOLD, None);
    // crown
    for k in 0..5 {
        let a = k as f32 / 5.0 * TAU;
        let q = p + Vec2::new(a.cos(), a.sin()) * 0.17;
        mb.glow_box(v3(q, y + 3.6) - Vec3::new(0.04, 0.0, 0.04), v3(q, y + 3.9) + Vec3::new(0.04, 0.0, 0.04), GOLD_LIGHT);
    }
    // one arm raised with a star, the other on the hip
    let sh = v3(p + perp(face) * 0.32, y + 2.9);
    let hand = sh + v3(perp(face) * 0.3 + face * 0.15, 1.1);
    mb.beam(sh, hand, 0.08, GOLD);
    mb.glow_box(hand + Vec3::Y * 0.2 - Vec3::splat(0.22), hand + Vec3::Y * 0.2 + Vec3::splat(0.22), [255, 250, 200]);
    glow.glow_fan(hand + Vec3::Y * 0.2, Vec3::X * 2.2, Vec3::Y * 2.2, [120, 100, 50], MAT_ADD);
    glow.glow_fan(hand + Vec3::Y * 0.2, Vec3::Z * 2.2, Vec3::Y * 2.2, [120, 100, 50], MAT_ADD);
    let sh2 = v3(p - perp(face) * 0.32, y + 2.9);
    mb.beam(sh2, sh2 + v3(-perp(face) * 0.3, -0.5), 0.08, GOLD);
    mb.beam(sh2 + v3(-perp(face) * 0.3, -0.5), v3(p - perp(face) * 0.3, y + 2.1), 0.08, GOLD);
}

/// Any other artwork in the resort: a stack of twisted gold cubes on a pedestal.
fn gold_sculpture(mb: &mut MeshBuilder, glow: &mut MeshBuilder, p: Vec2) {
    let y = 1.0;
    pedestal(mb, glow, p, 1.2, y);
    for k in 0..5 {
        let a = k as f32 * 0.45 + h01(p, 94) * 3.0;
        let s = 0.75 - k as f32 * 0.1;
        let y0 = y + k as f32 * s * 1.3;
        obox(mb, p, Vec2::new(a.cos(), a.sin()), s, s, y0, y0 + s * 1.3, if k % 2 == 0 { GOLD } else { [240, 200, 110] }, None);
    }
}

/// A Ferris wheel in the plane of the park's long axis, with LED spokes and rims and
/// coloured gondolas.
fn ferris_wheel(mb: &mut MeshBuilder, glow: &mut MeshBuilder, walls: &mut Vec<(Vec2, Vec2)>, f: &Frame) {
    let r = (f.hl - 3.0).clamp(8.0, 17.0);
    let hub_y = r + 3.0;
    let (e3, s3) = (Vec3::new(f.e.x, 0.0, f.e.y), Vec3::new(f.s.x, 0.0, f.s.y));
    let hub = v3(f.c, hub_y);
    // A-frame legs and the axle
    for side in [-1.0f32, 1.0] {
        for x in [-1.0f32, 1.0] {
            let foot = f.p(x * r * 0.55, side * 3.4);
            mb.beam(v3(foot, 0.0), hub + s3 * (side * 2.2), 0.28, [240, 240, 246]);
            obox(mb, foot, f.e, 0.8, 0.8, 0.0, 0.6, MARBLE, None);
            box_walls(walls, foot, f.e, 0.8, 0.8);
        }
    }
    mb.beam(hub - s3 * 2.4, hub + s3 * 2.4, 0.4, STEEL);
    let spokes = 20;
    let at = |i: i32, side: f32| {
        let a = i as f32 / spokes as f32 * TAU;
        hub + e3 * (a.cos() * r) + Vec3::Y * (a.sin() * r) + s3 * side
    };
    for side in [-1.4f32, 1.4] {
        for i in 0..spokes {
            let (p, q) = (at(i, side), at(i + 1, side));
            mb.beam(p, q, 0.16, [236, 236, 244]);
            glow_beam(mb, hub + s3 * side, p, 0.05, BULBS[i as usize % 5]);
            for k in 0..3 {
                let t = k as f32 / 3.0;
                let b = p + (q - p) * t;
                mb.glow_box(b - Vec3::splat(0.1), b + Vec3::splat(0.1), BULBS[(i as usize + k) % 5]);
            }
        }
    }
    // gondolas hanging from every other spoke
    for i in (0..spokes).step_by(2) {
        let pivot = at(i, 0.0);
        mb.beam(at(i, -1.4), at(i, 1.4), 0.07, STEEL);
        let g = Vec2::new(pivot.x, pivot.z);
        let col = LOUD[(i / 2) as usize % LOUD.len()];
        mb.beam(pivot, pivot - Vec3::Y * 0.8, 0.05, STEEL);
        obox(mb, g, f.e, 0.8, 0.9, pivot.y - 2.4, pivot.y - 0.8, col, None);
        obox(mb, g, f.e, 0.9, 1.0, pivot.y - 0.8, pivot.y - 0.65, [250, 250, 250], None);
    }
    // the ticket booth with the LUNAPARK sign
    let booth = f.p(0.0, 5.2);
    obox(mb, booth, f.e, 1.6, 1.0, 0.0, 2.6, PINK, None);
    sign_text(mb, glow, booth + f.s * 1.05, f.s, 1.55, 2.0, 0.5, "LUNAPARK", [255, 255, 240]);
    box_walls(walls, booth, f.e, 1.6, 1.0);
    glow.glow_fan(hub, e3 * (r + 6.0), Vec3::Y * (r + 6.0), [40, 18, 40], MAT_ADD);
    glow.glow_fan(v3(f.c, 0.45), e3 * (r + 4.0), s3 * 8.0, [50, 30, 40], MAT_ADD);
}

/// Billboards on poles along a main road in the resort, every ~150 m.
fn billboards(ch: &mut Chunks, pts: &[Vec2], clear: &dyn Fn(Vec2, Vec2, f32, f32) -> bool) -> usize {
    let total: f32 = pts.windows(2).map(|w| w[0].distance(w[1])).sum();
    let mut s = 60.0;
    let mut k = 0;
    let mut placed = 0;
    while s < total - 20.0 {
        let (p, d) = crate::world::point_at(pts, s);
        s += 150.0;
        k += 1;
        let side = if k % 2 == 0 { 1.0 } else { -1.0 };
        let n = perp(d) * side;
        let c = p + n * 12.0;
        if !clear(c, d, 4.6, 1.0) {
            continue;
        }
        let mut mb = MeshBuilder::new();
        let mut glow = MeshBuilder::new();
        let (title, sub) = BILLBOARDS[((h01(c, 95) * BILLBOARDS.len() as f32) as usize).min(BILLBOARDS.len() - 1)];
        let face = -n;
        for x in [-2.4f32, 2.4] {
            mb.beam(v3(c + d * x, 0.0), v3(c + d * x, 6.6), 0.16, STEEL);
        }
        obox(&mut mb, c, d, 4.6, 0.2, 6.4, 10.6, [40, 40, 48], None);
        let bg = pick(&[[110, 14, 80], [18, 30, 110], [24, 20, 34], [120, 60, 10]], h01(c, 96));
        let f = c + face * 0.21;
        let (a, b) = (f - d * 4.45, f + d * 4.45);
        mb.quad_m([v3(a, 6.55), v3(b, 6.55), v3(b, 10.45), v3(a, 10.45)], [bg; 4], MAT_GLOW);
        led_strip(&mut mb, a, b, face, 0.01, 10.3, 10.45, GOLD_LIGHT, PINK);
        led_strip(&mut mb, a, b, face, 0.01, 6.55, 6.7, PINK, GOLD_LIGHT);
        sign_text(&mut mb, &mut glow, c + face * 0.23, face, 4.2, 9.1, 1.9, title, pick(&SIGN_COLS, h01(c, 97)));
        sign_text(&mut mb, &mut glow, c + face * 0.23, face, 4.2, 7.4, 0.8, sub, [255, 255, 255]);
        glow.glow_fan(v3(c + face * 2.0, 8.5), Vec3::new(d.x, 0.0, d.y) * 6.0, Vec3::Y * 4.0, scale(bg, 0.5), MAT_ADD);
        ch.at(c).append(&mb);
        ch.glow_at(c).append(&glow);
        placed += 1;
    }
    placed
}

/// A gold welcome arch over a road: two pillars with LED palms on top and a sign across.
fn arch(mb: &mut MeshBuilder, glow: &mut MeshBuilder, walls: &mut Vec<(Vec2, Vec2)>, q: Vec2, d: Vec2, k: u32) {
    let n = perp(d);
    let span = 8.2;
    for s in [-1.0f32, 1.0] {
        let p = q + n * (span * s);
        obox(mb, p, d, 0.7, 0.7, 0.0, 9.0, GOLD, None);
        obox(mb, p, d, 0.95, 0.95, 0.0, 0.8, MARBLE, None);
        obox(mb, p, d, 0.95, 0.95, 9.0, 9.4, MARBLE, None);
        potted_palm(mb, p, 9.4, 4.2, 0.3 + s * 0.2);
        box_walls(walls, p, d, 0.95, 0.95);
        glow.glow_fan(v3(p, 4.5), Vec3::new(n.x, 0.0, n.y) * 2.5, Vec3::Y * 5.5, [80, 60, 20], MAT_ADD);
    }
    // the sign beam with letters on both faces and LED edges
    obox(mb, q, n, span, 0.4, 6.4, 8.6, [36, 30, 52], None);
    let (a, b) = (q - n * span, q + n * span);
    let text = ["WITAMY W MIELNIE", "MIĘDZY DWOMA WODAMI", "WITAMY W UNIEŚCIU"][k as usize % 3];
    for f in [d, -d] {
        sign_text(mb, glow, q + f * 0.41, f, span - 0.8, 7.5, 1.4, text, GOLD_LIGHT);
        led_strip(mb, a, b, f, 0.42, 8.4, 8.55, PINK, AQUA);
        led_strip(mb, a, b, f, 0.42, 6.45, 6.6, AQUA, PINK);
    }
}

// ------------------------------------------------------------------ the beach

/// Parawany, umbrellas and towels on the parts of a beach inside the resort, densely.
pub fn beach(ch: &mut Chunks, a: &Area) -> usize {
    let tris = geom::triangulate(&a.outer, &a.holes);
    let areas: Vec<f32> = tris.iter().map(|t| ((t[1] - t[0]).perp_dot(t[2] - t[0]) * 0.5).abs()).collect();
    let total: f32 = areas.iter().sum();
    if total < 50.0 {
        return 0;
    }
    let want = (total / 170.0).min(9000.0) as usize;
    let seed = a.outer[0];
    let mut placed = 0;
    for k in 0..want {
        let mut r = geom::hash01(k as f32, seed.x, 160) * total;
        let mut ti = 0;
        while ti + 1 < tris.len() && r > areas[ti] {
            r -= areas[ti];
            ti += 1;
        }
        let t = tris[ti];
        let (mut u, mut v) = (geom::hash01(seed.y, k as f32, 161), geom::hash01(k as f32, seed.y, 163));
        if u + v > 1.0 {
            (u, v) = (1.0 - u, 1.0 - v);
        }
        let p = t[0] + (t[1] - t[0]) * u + (t[2] - t[0]) * v;
        if !in_resort(p) {
            continue;
        }
        parawan(ch.at(p), p, h01(p, 162));
        placed += 1;
    }
    placed
}

/// A parawan: a striped windbreak screen round three sides of a towel, open towards the sea,
/// sometimes with an umbrella.
fn parawan(mb: &mut MeshBuilder, p: Vec2, h: f32) {
    let ang = (h - 0.5) * 0.8; // open side roughly north, towards the sea
    let fwd = Vec2::new(ang.sin(), -ang.cos());
    let side = perp(fwd);
    let (w, dpt) = (1.2 + h * 0.6, 1.0 + h * 0.5);
    let pairs: [([u8; 3], [u8; 3]); 6] = [
        ([230, 40, 60], [250, 248, 240]),
        ([40, 90, 200], [250, 248, 240]),
        ([255, 200, 40], [40, 160, 90]),
        ([255, 90, 170], [255, 230, 120]),
        ([60, 200, 210], [240, 90, 60]),
        ([150, 70, 220], [250, 248, 240]),
    ];
    let (c0, c1) = pairs[(h * 61.0) as usize % pairs.len()];
    let back = p - fwd * dpt;
    let corners = [p + fwd * dpt - side * w, back - side * w, back + side * w, p + fwd * dpt + side * w];
    let mut k = 0;
    for e in 0..3 {
        let (a, b) = (corners[e], corners[e + 1]);
        let len = a.distance(b);
        let panels = (len / 0.9).ceil().max(1.0) as i32;
        let nr = out_normal(a, b);
        for j in 0..panels {
            let (p0, p1) = (a + (b - a) * (j as f32 / panels as f32), a + (b - a) * ((j + 1) as f32 / panels as f32));
            let col = if k % 2 == 0 { c0 } else { c1 };
            mb.quad([v3(p0, 0.1), v3(p1, 0.1), v3(p1, 1.35), v3(p0, 1.35)], shade(col, Vec3::new(nr.x, 0.0, nr.y)));
            k += 1;
        }
    }
    // towel
    let towels = [[255, 120, 60], [60, 200, 230], [255, 220, 60], [255, 80, 160], [120, 220, 120]];
    let tc = towels[(h * 37.0) as usize % towels.len()];
    let tp = p - fwd * 0.3;
    mb.flat_quad(tp - side * 0.5 - fwd * 0.9, tp + side * 0.5 - fwd * 0.9, tp + side * 0.5 + fwd * 0.9, tp - side * 0.5 + fwd * 0.9, 0.12, tc);
    if h > 0.6 {
        let up = p + side * (w * 0.5);
        let col = towels[(h * 53.0) as usize % towels.len()];
        mb.beam(v3(up, 0.0), v3(up, 2.3), 0.03, [230, 230, 230]);
        for i in 0..8 {
            let (a0, a1) = (i as f32 / 8.0 * TAU, (i + 1) as f32 / 8.0 * TAU);
            let c = if i % 2 == 0 { col } else { [246, 244, 238] };
            mb.tri(v3(up, 2.5), v3(up + Vec2::new(a0.cos(), a0.sin()) * 1.3, 2.0), v3(up + Vec2::new(a1.cos(), a1.sin()) * 1.3, 2.0), shade(c, Vec3::Y));
        }
    }
}

/// Lifeguard towers, tiki beach bars and inflatable flamingos along the coast in the resort.
fn coast(ch: &mut Chunks, data: &MapData, walls: &mut Vec<(Vec2, Vec2)>, in_building: &dyn Fn(Vec2) -> bool) -> usize {
    let parts: Vec<Vec<Vec2>> = data.ways.iter().filter(|w| tag(&w.tags, "natural") == "coastline").map(|w| w.pts.clone()).collect();
    let mut placed = 0;
    for chain in join_chains(parts) {
        let total: f32 = chain.windows(2).map(|w| w[0].distance(w[1])).sum();
        let mut s = 0.0;
        let mut k = 0u32;
        while s < total {
            let (p, d) = crate::world::point_at(&chain, s);
            s += 120.0;
            k += 1;
            // inland: towards the south (the coast here runs west to east, the sea to the north)
            let inland = if perp(d).y > 0.0 { perp(d) } else { -perp(d) };
            if !in_resort(p) {
                continue;
            }
            let mut mb = MeshBuilder::new();
            let mut glow = MeshBuilder::new();
            let at = p + inland * 16.0;
            if k % 2 == 0 && !in_building(at) {
                lifeguard_tower(&mut mb, &mut glow, at, inland);
                box_walls(walls, at, d, 1.6, 1.6);
                placed += 1;
            } else if k % 4 == 1 && !in_building(at) {
                beach_bar(&mut mb, &mut glow, at, d, inland, k);
                box_walls(walls, at - inland * 1.2, d, 3.2, 0.5);
                placed += 1;
            }
            // inflatable flamingos and rings bobbing in the surf
            let sea = p - inland * (10.0 + h01(p, 98) * 14.0);
            let dir = Vec2::new((h01(p, 99) * TAU).cos(), (h01(p, 99) * TAU).sin());
            if k % 3 == 0 {
                float_ring(&mut mb, sea, 1.0, pick(&LOUD, h01(p, 100)));
                flamingo(&mut mb, sea, dir, 2.2, -0.8);
            } else {
                float_ring(&mut mb, sea, 0.8, pick(&LOUD, h01(p, 101)));
            }
            ch.at(p).append(&mb);
            ch.glow_at(p).append(&glow);
            placed += 1;
        }
    }
    placed
}

/// A swim ring floating on the water.
fn float_ring(mb: &mut MeshBuilder, p: Vec2, r: f32, col: [u8; 3]) {
    let n = 10;
    for i in 0..n {
        let (a0, a1) = (i as f32 / n as f32 * TAU, (i + 1) as f32 / n as f32 * TAU);
        let (q0, q1) = (p + Vec2::new(a0.cos(), a0.sin()) * r, p + Vec2::new(a1.cos(), a1.sin()) * r);
        mb.beam(v3(q0, 0.3), v3(q1, 0.3), 0.25 * r, if i % 2 == 0 { col } else { [250, 250, 250] });
    }
}

/// A WOPR lifeguard tower: a red and white cabin on stilts with a flag.
fn lifeguard_tower(mb: &mut MeshBuilder, glow: &mut MeshBuilder, p: Vec2, inland: Vec2) {
    let sea = -inland;
    let ax = perp(sea);
    for (x, y) in [(-1.0f32, -1.0f32), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
        let q = p + ax * (x * 1.2) + sea * (y * 1.2);
        mb.beam(v3(q, 0.0), v3(q, 3.2), 0.1, [250, 250, 250]);
    }
    obox(mb, p, ax, 1.5, 1.5, 3.2, 3.4, [240, 240, 236], None);
    obox(mb, p, ax, 1.2, 1.2, 3.4, 5.4, [220, 30, 40], None);
    obox(mb, p, ax, 1.5, 1.5, 5.4, 5.6, [250, 250, 250], None);
    let wf = p + sea * 1.21;
    let (a, b) = (wf - ax * 1.0, wf + ax * 1.0);
    mb.quad_m([v3(a, 4.3), v3(b, 4.3), v3(b, 5.2), v3(a, 5.2)], [[250, 248, 240]; 4], 0);
    sign_text(mb, glow, wf + sea * 0.02, sea, 0.9, 4.75, 0.6, "WOPR", [220, 30, 40]);
    // ladder and flag
    let lb = p + inland * 1.4;
    mb.beam(v3(lb + inland * 1.6, 0.0), v3(lb, 3.3), 0.06, [250, 250, 250]);
    let pole = p + ax * 1.4 + sea * 1.4;
    mb.beam(v3(pole, 0.0), v3(pole, 8.0), 0.05, [230, 230, 230]);
    let fl = [v3(pole, 7.9), v3(pole + ax * 1.6, 7.6), v3(pole + ax * 1.6, 6.9), v3(pole, 7.2)];
    mb.quad(fl, [250, 250, 250]);
    mb.quad([fl[3], fl[2], v3(pole + ax * 1.6, 6.2), v3(pole, 6.5)], [220, 30, 40]);
    glow.glow_fan(v3(p + sea * 1.6, 4.6), Vec3::new(ax.x, 0.0, ax.y) * 2.0, Vec3::Y * 1.8, [50, 10, 14], MAT_ADD);
}

/// A tiki beach bar: a thatched roof on posts over a bar counter, with a neon sign and lights.
fn beach_bar(mb: &mut MeshBuilder, glow: &mut MeshBuilder, p: Vec2, d: Vec2, inland: Vec2, k: u32) {
    let sea = -inland;
    let (hl, hw) = (4.0, 3.0);
    obox(mb, p, d, hl + 0.5, hw + 0.5, 0.0, 0.35, [168, 120, 84], None);
    for (x, y) in [(-1.0f32, -1.0f32), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
        let q = p + d * (x * hl) + sea * (y * hw);
        mb.beam(v3(q, 0.35), v3(q, 3.2), 0.12, [120, 86, 60]);
    }
    // thatched roof: a low pyramid in straw
    let straw = [214, 180, 110];
    let apex = v3(p, 5.6);
    let rc = [p + d * (hl + 1.0) + sea * (hw + 1.0), p - d * (hl + 1.0) + sea * (hw + 1.0), p - d * (hl + 1.0) - sea * (hw + 1.0), p + d * (hl + 1.0) - sea * (hw + 1.0)];
    for i in 0..4 {
        let (a, b) = (v3(rc[i], 3.0), v3(rc[(i + 1) % 4], 3.0));
        let nrm = (b - a).cross(apex - a).normalize_or_zero();
        let nrm = if nrm.y < 0.0 { -nrm } else { nrm };
        mb.tri(a, b, apex, shade(straw, nrm));
    }
    // bar counter facing the sea, stools and the sign
    let cc = p + sea * (hw - 0.6);
    obox(mb, cc, d, hl - 0.6, 0.45, 0.35, 1.45, [96, 60, 40], None);
    obox(mb, cc, d, hl - 0.4, 0.6, 1.45, 1.55, [236, 220, 190], None);
    for j in -2..=2 {
        let sp = cc + d * (j as f32 * 1.4) + sea * 1.3;
        mb.frustum(sp, 0.25, 0.25, 0.75, 0.85, 8, 0.0, pick(&LOUD, j as f32 * 0.19 + 0.5), None);
        mb.beam(v3(sp, 0.35), v3(sp, 0.75), 0.04, STEEL);
    }
    let text = ["BEACH BAR", "TIKI BAR", "MOJITO", "COCKTAIL BAR", "DRINK BAR"][k as usize % 5];
    let sc = p + sea * (hw + 1.05);
    sign_text(mb, glow, sc, sea, hl, 2.75, 0.8, text, pick(&SIGN_COLS, h01(p, 102)));
    // bulbs round the eaves
    for i in 0..4 {
        let (a, b) = (rc[i], rc[(i + 1) % 4]);
        let nb = 10;
        for j in 0..nb {
            let q = a + (b - a) * (j as f32 / nb as f32);
            mb.glow_box(v3(q, 2.9) - Vec3::splat(0.08), v3(q, 2.9) + Vec3::splat(0.08), BULBS[(i * nb + j) % 5]);
        }
    }
    glow.glow_fan(v3(p, 0.6), Vec3::new(d.x, 0.0, d.y) * (hl + 4.0), Vec3::new(sea.x, 0.0, sea.y) * (hw + 4.0), [70, 44, 30], MAT_ADD);
    ice_cream(mb, glow, p + d * (hl + 2.2) + sea * (hw - 0.5), 0.0, 0.7);
}
