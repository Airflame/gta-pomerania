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
//!   red wheeled carts) on the embankment south of the main building (placed from props).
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

mod hasior;
mod kwiatkowskiego;
mod parts;
mod raclawicka;
mod sniadeckich;

use crate::geometry;
use crate::osm::{self, Area, Tags};
use crate::render::{Facade, MeshBuilder};
use crate::scenery::buildings::normalise;
use crate::world::{parse_number, pick, Chunks, Map2D};
use macroquad::math::Vec2;

pub use hasior::hasior_birds;

#[derive(Clone, Copy, PartialEq, Debug)]
enum CampusBuilding {
    /// Śniadeckich 2: slabs A and C with the entrance pavilion B, one outline in OSM
    Main,
    Pavilion(char),
    Footbridge,
    SportsHall,
    Raclawicka(&'static str),
    KwiatkowskiegoSlab,
    KwiatkowskiegoWing,
    KwiatkowskiegoLowWing,
    KwiatkowskiegoAnnex,
}

/// The campus centres (latitude, longitude) and radii, m.
const SNIADECKICH_CENTRE: (f64, f64) = (54.2040, 16.1980);
const SNIADECKICH_RADIUS: f32 = 160.0;
const RACLAWICKA_CENTRE: (f64, f64) = (54.1863, 16.1950);
const RACLAWICKA_RADIUS: f32 = 170.0;
const KWIATKOWSKIEGO_CENTRE: (f64, f64) = (54.2052, 16.1780);
const KWIATKOWSKIEGO_RADIUS: f32 = 90.0;
/// The unnamed Kwiatkowskiego buildings, by position relative to the campus centre (x east,
/// y south, and a radius; m).
const KWIATKOWSKIEGO_WING: (f32, f32, f32) = (-38.0, 7.0, 7.0);
const KWIATKOWSKIEGO_LOW_WING: (f32, f32, f32) = (-31.0, 20.0, 6.0);
const KWIATKOWSKIEGO_ANNEX: (f32, f32, f32) = (13.0, 4.0, 8.0);
/// The Racławicka buildings modelled by name.
const RACLAWICKA_NAMES: [&str; 12] = ["A", "A1", "B", "BC", "C", "D", "E", "H", "J", "L", "M", "W"];

fn identify(area: &Area) -> Option<CampusBuilding> {
    let tags = &area.tags;
    let tag = |key: &str| tags.get(key).map(|value| value.as_str()).unwrap_or("");
    let (building, name) = (tag("building"), tag("name"));
    let centre = geometry::centroid(&area.outer);
    let relative = |(latitude, longitude): (f64, f64)| centre - osm::project(latitude, longitude);

    if relative(SNIADECKICH_CENTRE).length() < SNIADECKICH_RADIUS {
        match building {
            "college" if name.len() == 1 && "DEFGHI".contains(name) => return name.chars().next().map(CampusBuilding::Pavilion),
            "college" if tag("addr:housenumber") == "2" => return Some(CampusBuilding::Main),
            "transportation" => return Some(CampusBuilding::Footbridge),
            _ => {}
        }
    }
    if tag("addr:street") == "Śniadeckich" && tag("addr:housenumber") == "4" {
        return Some(CampusBuilding::SportsHall);
    }
    if relative(RACLAWICKA_CENTRE).length() < RACLAWICKA_RADIUS {
        if let Some(known) = RACLAWICKA_NAMES.iter().find(|known| **known == name)
            && (building == "university" || matches!(name, "H" | "J" | "L"))
        {
            return Some(CampusBuilding::Raclawicka(known));
        }
        if building == "university" && name.is_empty() {
            return Some(CampusBuilding::Raclawicka(""));
        }
    }
    let offset = relative(KWIATKOWSKIEGO_CENTRE);
    if offset.length() < KWIATKOWSKIEGO_RADIUS {
        if name.contains("Politechnika") {
            return Some(CampusBuilding::KwiatkowskiegoSlab);
        }
        // the other campus buildings have no name in OSM: recognise them by position
        let near = |(x, y, radius): (f32, f32, f32)| offset.distance(Vec2::new(x, y)) < radius;
        if near(KWIATKOWSKIEGO_WING) {
            return Some(CampusBuilding::KwiatkowskiegoWing);
        }
        if near(KWIATKOWSKIEGO_LOW_WING) {
            return Some(CampusBuilding::KwiatkowskiegoLowWing);
        }
        if near(KWIATKOWSKIEGO_ANNEX) {
            return Some(CampusBuilding::KwiatkowskiegoAnnex);
        }
    }
    None
}

/// Campus buildings on the 2D map.
const MAP_COLOR: [u8; 3] = [70, 48, 100];

/// Builds the campus building for this area if it is one. Returns false for other buildings.
pub fn try_build(chunks: &mut Chunks, area: &Area, walls: &mut Vec<(Vec2, Vec2)>, map: &mut Map2D) -> bool {
    let Some(building) = identify(area) else { return false };
    let Some((outer, holes, _)) = normalise(&area.outer, &area.holes) else { return false };
    let centre = geometry::centroid(&outer);
    for triangle in geometry::triangulate(&outer, &holes) {
        map.triangles.push((triangle, MAP_COLOR));
    }
    for ring in std::iter::once(&outer).chain(holes.iter()) {
        let count = ring.len();
        for index in 0..count {
            let (start, end) = (ring[index], ring[(index + 1) % count]);
            map.outlines.push((start, end));
            // footbridges span over the ground
            if building != CampusBuilding::Footbridge {
                walls.push((start, end));
            }
        }
    }
    let levels = area.tags.get("building:levels").and_then(|value| parse_number(value));
    let mut mesh = MeshBuilder::new();
    let mut glow = MeshBuilder::new();
    match building {
        CampusBuilding::Main => sniadeckich::main_building(&mut mesh, &mut glow, &outer),
        CampusBuilding::Pavilion(letter) => sniadeckich::pavilion(&mut mesh, &mut glow, &outer, &holes, letter, levels),
        CampusBuilding::Footbridge => sniadeckich::footbridge(&mut mesh, &outer),
        CampusBuilding::SportsHall => sniadeckich::sports_hall(&mut mesh, &mut glow, &outer),
        CampusBuilding::Raclawicka(name) => raclawicka::building(&mut mesh, &mut glow, &outer, &holes, name, levels),
        CampusBuilding::KwiatkowskiegoSlab => kwiatkowskiego::slab(&mut mesh, &mut glow, &outer),
        CampusBuilding::KwiatkowskiegoWing => kwiatkowskiego::wing(&mut mesh, &outer),
        CampusBuilding::KwiatkowskiegoLowWing => kwiatkowskiego::low_wing(&mut mesh, &outer, &holes),
        CampusBuilding::KwiatkowskiegoAnnex => kwiatkowskiego::annex(&mut mesh, &mut glow, &outer),
    }
    chunks.on_ground(centre).append(&mesh);
    if !glow.indices.is_empty() {
        chunks.glow_on_ground(centre).append(&glow);
    }
    true
}

/// The 5-storey prefab blocks of Osiedle Śniadeckich are painted pale yellow, peach and cream.
const SNIADECKICH_BLOCK_COLORS: [[u8; 3]; 4] = [[238, 218, 162], [242, 202, 172], [234, 228, 198], [228, 214, 168]];
/// The art school (Zespół Szkół Plastycznych, Racławicka 9) is white with framed windows.
const ART_SCHOOL_WALL: [u8; 3] = [242, 238, 230];

/// Facade style and colour for ordinary buildings on Śniadeckich and Racławicka, from
/// photographs; `seed` (0..1) picks among the colours.
pub fn street_look(tags: &Tags, seed: f32) -> Option<(Facade, [u8; 3])> {
    let street = tags.get("addr:street").map(|value| value.as_str()).unwrap_or("");
    let building = tags.get("building").map(|value| value.as_str()).unwrap_or("");
    match (street, building) {
        ("Śniadeckich", "apartments") => Some((Facade::Prefab, pick(&SNIADECKICH_BLOCK_COLORS, seed))),
        ("Racławicka", "school") => Some((Facade::Prefab, ART_SCHOOL_WALL)),
        _ => None,
    }
}
