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

mod apartments;
mod beach;
mod buildings;
mod deptak;
mod giants;
mod parts;
mod statues;
mod street;

use crate::geometry;
use crate::osm::{self, tag, MapData};
use crate::render::{Environment, MeshBuilder, SATURATION, SUN_HALO};
use crate::scenery::shapes::{oriented_box_walls, Frame};
use crate::world::{perp, Chunks, RoadKind, Roads};
use macroquad::math::Vec2;

pub use beach::beach;
pub use buildings::{dress, restyle, Look};
pub use street::{lamp, road_palms};

const GOLD: [u8; 3] = [226, 178, 76];
const GOLD_LIGHT: [u8; 3] = [255, 208, 110];
const MARBLE: [u8; 3] = [244, 240, 234];
const PINK: [u8; 3] = [255, 60, 170];
const AQUA: [u8; 3] = [60, 230, 255];
const WARM: [u8; 3] = [255, 226, 170];
const STEEL: [u8; 3] = [150, 154, 166];
const DARK: [u8; 3] = [52, 48, 62];
const WHITE: [u8; 3] = [250, 250, 250];

/// Shops, kiosks and stalls.
const LOUD: [[u8; 3]; 6] = [[255, 70, 160], [255, 214, 40], [40, 210, 230], [255, 130, 40], [160, 90, 255], [90, 230, 120]];
/// Light bulbs and LED strips.
const BULBS: [[u8; 3]; 5] = [[255, 226, 170], [255, 70, 170], [255, 200, 80], [70, 230, 255], [190, 110, 255]];
/// Letters of the signs.
const SIGN_COLORS: [[u8; 3]; 4] = [GOLD_LIGHT, [255, 90, 190], [90, 240, 255], [255, 250, 240]];
/// What the food stalls and kiosks sell.
const STALL_WORDS: [&str; 18] = [
    "GOFRY", "LODY", "KEBAB", "ZAPIEKANKI", "FRYTKI", "PIWO", "RYBA", "SMAŻALNIA", "BURSZTYN", "PAMIĄTKI", "KUKURYDZA", "DRINKI", "HOT DOG", "WATA", "PĄCZKI",
    "OKULARY", "TATUAŻE", "LOTERIA",
];

// ------------------------------------------------------------------ the resort zone

/// The ends of the spit's centre line, halfway between the coast and the lake (latitude,
/// longitude); it is in the resort to a distance from that line, fading out over the next 150 m.
const SPIT_WEST_END: (f64, f64) = (54.2567, 16.0380);
const SPIT_EAST_END: (f64, f64) = (54.2759, 16.1180);
const SPIT_HALF_WIDTH: f32 = 430.0;
const SPIT_FADE_END: f32 = 580.0;
/// The town south of the spit: its centre, and the radius it is in the resort to.
const TOWN_CENTRE: (f64, f64) = (54.2560, 16.0540);
const TOWN_RADIUS: f32 = 700.0;
const TOWN_FADE_END: f32 = 850.0;

/// How much a point belongs to the resort: 1 in Mielno and on the spit up to the east end of
/// Unieście, fading to 0 within 150 m outside.
pub fn zone(point: Vec2) -> f32 {
    let (west, east) = (osm::project(SPIT_WEST_END.0, SPIT_WEST_END.1), osm::project(SPIT_EAST_END.0, SPIT_EAST_END.1));
    let (on_spit_line, _) = geometry::closest_point_on_segment(point, west, east);
    let spit = 1.0 - geometry::smoothstep(SPIT_HALF_WIDTH, SPIT_FADE_END, on_spit_line.distance(point));
    let town = 1.0 - geometry::smoothstep(TOWN_RADIUS, TOWN_FADE_END, point.distance(osm::project(TOWN_CENTRE.0, TOWN_CENTRE.1)));
    spit.max(town)
}

/// Can what the resort builds (see `build`) stand in the box `low`..`high`? (Its pieces stand in
/// its zone, the arches on the roads into it a little outside.)
pub fn may_reach(low: Vec2, high: Vec2) -> bool {
    /// The arches stand within this distance of the zone's edge, m.
    const ARCH_REACH: f32 = 500.0;
    let (west, east) = (osm::project(SPIT_WEST_END.0, SPIT_WEST_END.1), osm::project(SPIT_EAST_END.0, SPIT_EAST_END.1));
    let town = osm::project(TOWN_CENTRE.0, TOWN_CENTRE.1);
    let boxes = [
        (west.min(east) - Vec2::splat(SPIT_FADE_END + ARCH_REACH), west.max(east) + Vec2::splat(SPIT_FADE_END + ARCH_REACH)),
        (town - Vec2::splat(TOWN_FADE_END + ARCH_REACH), town + Vec2::splat(TOWN_FADE_END + ARCH_REACH)),
    ];
    boxes.iter().any(|(box_low, box_high)| low.cmple(*box_high).all() && high.cmpge(*box_low).all())
}

/// Is `point` in the resort (more than halfway into its zone)?
pub fn in_resort(point: Vec2) -> bool {
    zone(point) > 0.5
}

/// The resort's colour grade at full strength, as multipliers of the time of day's colours:
/// golden highlights, magenta shadows, more saturation and a warmer, stronger sunset glow.
const HIGHLIGHT_TINT: [f32; 3] = [1.12, 0.99, 0.82];
const SHADOW_TINT: [f32; 3] = [1.16, 0.90, 1.04];
const SATURATION_BOOST: f32 = 0.28;
const HORIZON_TINT: [f32; 3] = [1.08, 0.94, 0.78];
const LOW_SKY_TINT: [f32; 3] = [1.10, 0.90, 0.88];
const SUN_GLOW_TINT: [f32; 3] = [1.6, 1.35, 1.0];
const SUN_HALO_BOOST: f32 = 0.5;

/// Shifts the time-of-day environment towards the resort's look by `strength` (the zone at the camera).
pub fn mood(environment: &mut Environment, strength: f32) {
    if strength <= 0.0 {
        return;
    }
    let tint = |color: &mut [f32; 4], multipliers: [f32; 3]| {
        for (channel, multiplier) in color.iter_mut().zip(multipliers) {
            *channel *= 1.0 + (multiplier - 1.0) * strength;
        }
    };
    tint(&mut environment.grade_highlights, HIGHLIGHT_TINT);
    tint(&mut environment.grade_shadows, SHADOW_TINT);
    environment.grade_shadows[SATURATION] += SATURATION_BOOST * strength;
    tint(&mut environment.sky_horizon, HORIZON_TINT);
    tint(&mut environment.sky_low, LOW_SKY_TINT);
    tint(&mut environment.sun_glow, SUN_GLOW_TINT);
    environment.sun_glow[SUN_HALO] *= 1.0 + SUN_HALO_BOOST * strength;
}

// ------------------------------------------------------------------ the set pieces

/// Set pieces keep this far from drivable roads (beyond their own size).
const ROAD_CLEARANCE: f32 = 1.0;
/// The deptak's half-width: a pedestrian street, or a promenade footway.
const PEDESTRIAN_STREET_HALF_WIDTH: f32 = 3.0;
const PROMENADE_HALF_WIDTH: f32 = 1.1;
/// String lights keep this far from drivable roads.
const STRING_LIGHT_ROAD_CLEARANCE: f32 = 1.5;
/// Artworks face the nearest road within this distance.
const ARTWORK_ROAD_SEARCH: f32 = 40.0;
/// The walls that stop vehicles round the statues: walrus, queen and any other.
const WALRUS_HALF_SIZE: f32 = 1.6;
const QUEEN_HALF_SIZE: f32 = 1.4;
const SCULPTURE_HALF_SIZE: f32 = 1.2;
/// The roads into town that get a welcome arch (latitude, longitude, and which sign it carries),
/// found within this distance.
const ARCHES: [(f64, f64, u32); 3] = [(54.2500, 16.0596, 0), (54.2530, 16.0385, 1), (54.2755, 16.1125, 2)];
const ARCH_ROAD_SEARCH: f32 = 160.0;

/// Builds the resort's set pieces. `in_building` tests building footprints. Returns the number of props.
pub fn build(chunks: &mut Chunks, data: &MapData, roads: Roads, walls: &mut Vec<(Vec2, Vec2)>, in_building: &dyn Fn(Vec2) -> bool) -> usize {
    let mut count = 0;
    // is there room for a piece at `centre` along `axis` with these half-sizes?
    let clear = |centre: Vec2, axis: Vec2, half_length: f32, half_width: f32| {
        let across = perp(axis);
        in_resort(centre)
            && !roads.any_near(centre, half_length.max(half_width) + ROAD_CLEARANCE, RoadKind::drivable)
            && [
                centre,
                centre + axis * half_length + across * half_width,
                centre - axis * half_length + across * half_width,
                centre + axis * half_length - across * half_width,
                centre - axis * half_length - across * half_width,
            ]
            .iter()
            .all(|corner| !in_building(*corner))
    };

    // ---- the deptak: ul. Kościuszki, the promenades and the other pedestrian streets
    for way in &data.ways {
        let tags = &way.tags;
        let (highway, name) = (tag(tags, "highway"), tag(tags, "name"));
        let is_deptak = highway == "pedestrian" || (matches!(highway, "footway" | "path") && name.starts_with("Promenada"));
        if !is_deptak || way.points.len() < 2 || !in_resort(way.points[way.points.len() / 2]) {
            continue;
        }
        let half_width = if highway == "pedestrian" { PEDESTRIAN_STREET_HALF_WIDTH } else { PROMENADE_HALF_WIDTH };
        count += deptak::string_lights(chunks, &way.points, half_width, &|point| in_building(point) || roads.any_near(point, STRING_LIGHT_ROAD_CLEARANCE, RoadKind::drivable));
        count += deptak::stalls(chunks, walls, &way.points, half_width, &clear);
    }

    // ---- the artworks: gold walruses, the queen of the promenade, the MIELNO letters
    for node in &data.points {
        let tags = &node.tags;
        if tag(tags, "tourism") != "artwork" || !in_resort(node.position) {
            continue;
        }
        let name = tag(tags, "name");
        let facing = roads.facing(node.position, ARTWORK_ROAD_SEARCH).unwrap_or(Vec2::X);
        let mut mesh = MeshBuilder::new();
        let mut glow = MeshBuilder::new();
        if name == "Mielno" {
            statues::big_letters(&mut mesh, &mut glow, walls, node.position, facing, "MIELNO");
        } else if name.starts_with("Mors") {
            statues::walrus(&mut mesh, &mut glow, node.position, facing);
            oriented_box_walls(walls, node.position, facing, WALRUS_HALF_SIZE, WALRUS_HALF_SIZE);
        } else if name.contains("Królowa") {
            statues::queen(&mut mesh, &mut glow, node.position, facing);
            oriented_box_walls(walls, node.position, facing, QUEEN_HALF_SIZE, QUEEN_HALF_SIZE);
        } else {
            statues::gold_sculpture(&mut mesh, &mut glow, node.position);
            oriented_box_walls(walls, node.position, facing, SCULPTURE_HALF_SIZE, SCULPTURE_HALF_SIZE);
        }
        chunks.on_ground(node.position).append(&mesh);
        chunks.glow_on_ground(node.position).append(&glow);
        count += 1;
    }

    // ---- a Ferris wheel on Skwer Mieleńskich Osadników, by the deptak
    if let Some(square) = data.areas.iter().find(|area| tag(&area.tags, "leisure") == "park" && tag(&area.tags, "name").contains("Osadników")) {
        let outer = geometry::open_ring(&square.outer);
        if outer.len() >= 3 {
            let frame = Frame::of(&outer);
            let mut mesh = MeshBuilder::new();
            let mut glow = MeshBuilder::new();
            deptak::ferris_wheel(&mut mesh, &mut glow, walls, &frame);
            chunks.on_ground(frame.centre).append(&mesh);
            chunks.glow_on_ground(frame.centre).append(&glow);
            count += 1;
        }
    }

    // ---- billboards along the main roads and gold arches where they enter the town
    for way in &data.ways {
        if !matches!(tag(&way.tags, "highway"), "primary" | "secondary" | "tertiary") || way.points.len() < 2 {
            continue;
        }
        count += street::billboards(chunks, &way.points, &clear);
    }
    for (latitude, longitude, sign) in ARCHES {
        if let Some((point, direction, _)) = roads.nearest(osm::project(latitude, longitude), ARCH_ROAD_SEARCH, |kind| kind == RoadKind::Major) {
            let mut mesh = MeshBuilder::new();
            let mut glow = MeshBuilder::new();
            street::arch(&mut mesh, &mut glow, walls, point, direction, sign);
            chunks.on_ground(point).append(&mesh);
            chunks.glow_on_ground(point).append(&glow);
            count += 1;
        }
    }

    // ---- the beach: lifeguard towers, beach bars and inflatables along the coast
    count += beach::coast(chunks, data, walls, in_building);
    count
}
