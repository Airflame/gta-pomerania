//! What a building looks like: its height, facade style, colours and roof shape, chosen from its
//! OSM tags, its size and where it stands.

use crate::osm::Tags;
use crate::render::Facade;
use crate::world::{parse_color, parse_number, pick};
use macroquad::math::Vec2;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum RoofShape {
    Flat,
    Gabled,
    Hipped,
}

impl RoofShape {
    pub fn is_pitched(self) -> bool {
        self != RoofShape::Flat
    }
}

pub struct BuildingStyle {
    /// height of the walls, m
    pub height: f32,
    pub levels: f32,
    pub wall: [u8; 3],
    pub roof: [u8; 3],
    pub roof_shape: RoofShape,
    pub windows: bool,
    pub facade: Facade,
    /// has walls that stop vehicles
    pub solid: bool,
    /// just a roof on posts (carports, canopies)
    pub roof_only: bool,
    pub house: bool,
}

pub(super) const BRICK: [[u8; 3]; 5] = [[160, 70, 50], [142, 62, 48], [172, 92, 64], [126, 58, 46], [196, 158, 112]];
const PLASTER: [[u8; 3]; 4] = [[240, 234, 222], [246, 240, 230], [236, 226, 206], [232, 230, 236]];
const PREFAB: [[u8; 3]; 10] = [
    [240, 186, 204], [176, 226, 214], [248, 214, 178], [186, 208, 242], [216, 194, 242],
    [244, 240, 232], [252, 228, 168], [160, 218, 232], [242, 172, 166], [200, 236, 196],
];
pub(super) const TENEMENT: [[u8; 3]; 8] = [
    [236, 160, 176], [150, 214, 200], [246, 200, 150], [170, 190, 236], [204, 172, 232], [250, 220, 140], [232, 150, 140], [190, 226, 170],
];
const HOUSE: [[u8; 3]; 7] = [[248, 222, 228], [210, 236, 226], [250, 232, 206], [214, 222, 248], [232, 216, 246], [246, 242, 236], [250, 214, 190]];
const MODERN: [[u8; 3]; 5] = [[236, 236, 240], [228, 222, 214], [214, 226, 236], [240, 226, 232], [222, 236, 228]];
const GLASS_FRAME: [[u8; 3]; 3] = [[70, 74, 96], [210, 214, 226], [120, 110, 140]];
const INDUSTRIAL: [[u8; 3]; 4] = [[176, 170, 196], [160, 172, 190], [196, 180, 190], [150, 164, 182]];
const SHOP: [[u8; 3]; 4] = [[236, 210, 230], [196, 230, 236], [244, 230, 210], [218, 200, 240]];
const SHED: [u8; 3] = [176, 168, 186];
const ROOF_TILES: [[u8; 3]; 7] = [[152, 66, 46], [124, 56, 42], [98, 62, 52], [72, 72, 78], [134, 82, 56], [110, 46, 40], [60, 84, 70]];
const FLAT_ROOFS: [[u8; 3]; 6] = [[104, 96, 118], [88, 86, 104], [118, 104, 116], [76, 74, 92], [84, 112, 86], [130, 126, 140]];

/// The Old Town lies within this distance of the origin (m), the countryside beyond the next.
const OLD_TOWN_RADIUS: f32 = 480.0;
const RURAL_DISTANCE: f32 = 4200.0;
/// Room for the roof structure above the top floor, m.
const ROOF_SPACE: f32 = 0.6;
/// Untagged sheds, garages and kiosks are this high, m.
const SMALL_BUILDING_HEIGHT: f32 = 2.7;
/// Untagged churches have walls at most this high (the tower is a landmark of its own), m.
const CHURCH_MAX_WALL_HEIGHT: f32 = 13.0;
/// Pitched roofs only on footprints at least this close to a rectangle (area over the bounding
/// box's) and at most this large (m²).
const PITCHED_MIN_RECTNESS: f32 = 0.8;
const PITCHED_MAX_AREA: f32 = 2500.0;
/// A tagged height includes a pitched roof: the walls take this share of it, at least this much.
const TAGGED_HEIGHT_WALL_SHARE: f32 = 0.72;
const MIN_WALL_HEIGHT: f32 = 2.6;

/// What is known about a building when its facade is chosen.
struct Facts<'a> {
    kind: &'a str,
    area: f32,
    levels: f32,
    height: f32,
    house: bool,
    small: bool,
    church: bool,
    historic: bool,
    old_town: bool,
    rural: bool,
    seed: f32,
    second_seed: f32,
}

/// Sheds and garages are of corrugated metal up to this seed, of brick up to the next, the others
/// plastered.
const METAL_SHED_SHARE: f32 = 0.3;
const BRICK_SHED_SHARE: f32 = 0.55;

/// The facade style; the seeds pick among the styles that suit (the numbers are the shares).
fn choose_facade(facts: &Facts) -> Facade {
    let &Facts { kind, area, levels, height, house, small, church, historic, old_town, rural, seed, second_seed } = facts;
    if small {
        return if seed < METAL_SHED_SHARE {
            Facade::Industrial
        } else if seed < BRICK_SHED_SHARE {
            Facade::Brick
        } else {
            Facade::House
        };
    }
    if church {
        return Facade::Gothic;
    }
    match kind {
        "industrial" | "warehouse" | "manufacture" | "hangar" | "barn" | "farm_auxiliary" | "storage_tank" => {
            if rural && matches!(kind, "barn" | "farm_auxiliary") {
                if seed < 0.5 { Facade::Brick } else { Facade::Timber }
            } else {
                Facade::Industrial
            }
        }
        "retail" | "supermarket" => {
            if levels <= 2.0 { Facade::Storefront } else { Facade::Glass }
        }
        "office" | "commercial" => {
            if levels >= 4.0 || height > 14.0 {
                if seed < 0.6 { Facade::Glass } else { Facade::Modernist }
            } else if seed < 0.5 {
                Facade::Storefront
            } else {
                Facade::Modernist
            }
        }
        "hotel" => {
            if seed < 0.5 { Facade::Glass } else { Facade::Modernist }
        }
        "school" | "university" | "college" | "hospital" | "public" | "civic" | "government" | "kindergarten" | "train_station" => {
            if historic || seed < 0.3 { Facade::Brick } else { Facade::Modernist }
        }
        "apartments" | "residential" | "dormitory" => {
            if old_town {
                Facade::Tenement
            } else if levels >= 4.0 {
                if seed < 0.72 {
                    Facade::Prefab
                } else if seed < 0.86 {
                    Facade::Modernist
                } else {
                    Facade::Tenement
                }
            } else if seed < 0.6 {
                Facade::Tenement
            } else {
                Facade::Brick
            }
        }
        _ if house => {
            if historic || (rural && seed < 0.35) {
                if second_seed < 0.5 { Facade::Timber } else { Facade::Brick }
            } else if seed < 0.16 {
                Facade::Brick
            } else {
                Facade::House
            }
        }
        _ => {
            if old_town {
                Facade::Tenement
            } else if historic {
                Facade::Brick
            } else if area < 160.0 && levels <= 2.0 {
                if rural && seed < 0.3 { Facade::Timber } else { Facade::House }
            } else if levels >= 4.0 && area > 300.0 {
                if seed < 0.6 { Facade::Prefab } else { Facade::Tenement }
            } else if seed < 0.45 {
                Facade::Tenement
            } else if seed < 0.7 {
                Facade::Brick
            } else {
                Facade::Modernist
            }
        }
    }
}

/// The number of levels of a building without a `building:levels` tag.
fn default_levels(kind: &str, area: f32, house: bool, small: bool, old_town: bool) -> f32 {
    if small {
        return 1.0;
    }
    if house {
        return 2.0;
    }
    match kind {
        "apartments" | "residential" | "dormitory" => {
            if area > 900.0 {
                5.0
            } else if area > 350.0 {
                4.0
            } else {
                3.0
            }
        }
        "church" | "cathedral" | "chapel" => 3.0,
        "industrial" | "warehouse" | "commercial" | "retail" | "supermarket" | "manufacture" => 2.0,
        "school" | "university" | "college" | "hospital" | "office" | "public" | "civic" | "government" | "hotel" => 4.0,
        _ if old_town && area > 120.0 => 4.0,
        _ => {
            if area < 140.0 { 2.0 } else { 3.0 }
        }
    }
}

/// The roof shape asked for by the tags, or else a likely one; pitched roofs only on fairly
/// rectangular, not too large footprints.
fn choose_roof_shape(tags: &Tags, facts: &Facts, facade: Facade, rectness: f32) -> RoofShape {
    let &Facts { kind, area, levels, house, small, church, second_seed, .. } = facts;
    let pitched_style = matches!(facade, Facade::House | Facade::Brick | Facade::Timber | Facade::Gothic) || (facade == Facade::Tenement && second_seed < 0.5);
    let wanted = match tags.get("roof:shape").map(|value| value.as_str()) {
        Some("gabled") | Some("pitched") => RoofShape::Gabled,
        Some("hipped") | Some("half-hipped") | Some("pyramidal") => RoofShape::Hipped,
        Some(_) => RoofShape::Flat,
        None => {
            let likely_pitched = house || church || (pitched_style && area < 900.0 && levels <= 4.0) || (kind == "yes" && area < 220.0 && levels <= 2.0);
            if likely_pitched && !small {
                // a little over half gabled, churches always
                if second_seed < 0.55 || church { RoofShape::Gabled } else { RoofShape::Hipped }
            } else {
                RoofShape::Flat
            }
        }
    };
    if rectness > PITCHED_MIN_RECTNESS && area < PITCHED_MAX_AREA { wanted } else { RoofShape::Flat }
}

/// The style of a building with these tags, footprint `area` (m²) and `rectness` (how close it
/// is to a rectangle), standing at `centre`; `seed` and `second_seed` (0..1) vary it.
pub fn building_style(tags: &Tags, area: f32, rectness: f32, seed: f32, second_seed: f32, centre: Vec2) -> BuildingStyle {
    let kind = tags.get("building").map(|value| value.as_str()).unwrap_or("yes");
    let house = matches!(kind, "house" | "detached" | "semidetached_house" | "terrace" | "bungalow" | "farm" | "cabin" | "villa");
    let small = matches!(kind, "garage" | "garages" | "shed" | "carport" | "hut" | "kiosk" | "service" | "transformer_tower" | "greenhouse" | "toilets");
    let church = matches!(kind, "church" | "cathedral" | "chapel");
    let levels_tag = tags.get("building:levels").and_then(|value| parse_number(value));
    let height_tag = tags.get("height").and_then(|value| parse_number(value));
    let historic = tags.contains_key("historic") || tags.contains_key("heritage");
    let distance = centre.length();
    let old_town = distance < OLD_TOWN_RADIUS;
    let rural = distance > RURAL_DISTANCE;

    let levels = levels_tag.unwrap_or(default_levels(kind, area, house, small, old_town)).max(1.0);
    let floor_height = match kind {
        "industrial" | "warehouse" | "retail" | "supermarket" | "commercial" | "manufacture" => 4.0,
        "church" | "cathedral" | "chapel" => 4.0,
        _ => 3.0,
    };
    let mut height = height_tag.unwrap_or(levels * floor_height + ROOF_SPACE);
    if small && height_tag.is_none() && levels_tag.is_none() {
        height = SMALL_BUILDING_HEIGHT;
    }
    let facts = Facts { kind, area, levels, height, house, small, church, historic, old_town, rural, seed, second_seed };
    let facade = choose_facade(&facts);
    if church && height_tag.is_none() {
        height = height.min(CHURCH_MAX_WALL_HEIGHT);
    }

    let wall = tags.get("building:colour").and_then(|value| parse_color(value)).unwrap_or_else(|| match facade {
        Facade::Gothic | Facade::Brick => pick(&BRICK, seed),
        Facade::Timber => pick(&PLASTER, second_seed),
        Facade::Glass => pick(&GLASS_FRAME, second_seed),
        Facade::Industrial => pick(&INDUSTRIAL, seed),
        Facade::Storefront => pick(&SHOP, seed),
        Facade::Prefab => pick(&PREFAB, seed),
        Facade::Tenement => pick(&TENEMENT, second_seed),
        Facade::Modernist => pick(&MODERN, second_seed),
        Facade::House => {
            if small { SHED } else { pick(&HOUSE, seed) }
        }
    });

    let roof_shape = choose_roof_shape(tags, &facts, facade, rectness);
    let roof = tags.get("roof:colour").and_then(|value| parse_color(value)).unwrap_or_else(|| {
        if roof_shape.is_pitched() { pick(&ROOF_TILES, second_seed) } else { pick(&FLAT_ROOFS, second_seed * 0.7 + seed * 0.3) }
    });
    // a tagged height includes the roof: the walls are lower
    let height = if roof_shape.is_pitched() && height_tag.is_some() { (height * TAGGED_HEIGHT_WALL_SHARE).max(MIN_WALL_HEIGHT) } else { height };

    BuildingStyle {
        height,
        levels,
        wall,
        roof,
        roof_shape,
        windows: !small && !matches!(kind, "roof" | "ruins" | "collapsed" | "construction"),
        facade,
        solid: !matches!(kind, "roof" | "carport" | "collapsed"),
        roof_only: matches!(kind, "roof" | "carport"),
        house,
    }
}
