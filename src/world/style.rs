//! Colours and styles of the map features, and tag parsing helpers.

use super::roads::surface_cover;
use crate::osm::Tags;
use crate::render::GroundCover;
use crate::water::LAKE_SURFACE_LIFT;

/// The number at the start of a tag value ("12", "7,5 m", "3.25m"), ignoring units.
pub fn parse_number(text: &str) -> Option<f32> {
    let digits: String = text.trim().chars().take_while(|character| character.is_ascii_digit() || *character == '.' || *character == ',').collect();
    digits.replace(',', ".").parse::<f32>().ok()
}

/// A colour tag value: `#rrggbb`, `#rgb` or a common colour name (toned down to look natural).
pub fn parse_color(text: &str) -> Option<[u8; 3]> {
    let text = text.trim().to_lowercase();
    if let Some(hex) = text.strip_prefix('#') {
        if hex.len() == 6 {
            let value = u32::from_str_radix(hex, 16).ok()?;
            return Some([(value >> 16) as u8, (value >> 8) as u8, value as u8]);
        }
        if hex.len() == 3 {
            // each hex digit stands for a doubled one (#f80 = #ff8800)
            const DIGIT_TO_BYTE: u32 = 17;
            let value = u32::from_str_radix(hex, 16).ok()?;
            let (red, green, blue) = ((value >> 8) & 15, (value >> 4) & 15, value & 15);
            return Some([(red * DIGIT_TO_BYTE) as u8, (green * DIGIT_TO_BYTE) as u8, (blue * DIGIT_TO_BYTE) as u8]);
        }
        return None;
    }
    Some(match text.as_str() {
        "white" => [238, 236, 230],
        "black" => [50, 50, 52],
        "grey" | "gray" => [150, 150, 152],
        "darkgray" | "darkgrey" | "dark_grey" => [95, 95, 98],
        "lightgrey" | "lightgray" | "silver" => [200, 200, 202],
        "red" => [170, 70, 55],
        "darkred" | "maroon" => [120, 45, 40],
        "brown" => [125, 80, 55],
        "beige" | "tan" | "cream" => [225, 210, 175],
        "yellow" => [228, 205, 120],
        "orange" => [215, 140, 70],
        "pink" => [225, 170, 165],
        "blue" => [95, 125, 170],
        "lightblue" => [170, 195, 215],
        "green" => [110, 145, 95],
        _ => return None,
    })
}

/// One of `choices`, picked by `fraction` (0..1, usually a hash).
pub fn pick<T: Copy>(choices: &[T], fraction: f32) -> T {
    choices[((fraction * choices.len() as f32) as usize).min(choices.len() - 1)]
}

/// `color` made lighter (`factor` > 1) or darker (< 1).
pub fn scale_color(color: [u8; 3], factor: f32) -> [u8; 3] {
    [(color[0] as f32 * factor).min(255.0) as u8, (color[1] as f32 * factor).min(255.0) as u8, (color[2] as f32 * factor).min(255.0) as u8]
}

/// `color` with every channel divided (rounding down) by `divisor`: a dimmer shade, e.g. for a halo.
pub fn divide_color(color: [u8; 3], divisor: u8) -> [u8; 3] {
    color.map(|channel| channel / divisor)
}

pub(super) const WATER_COLOR: [u8; 3] = [72, 112, 150];

pub(super) const PARKING_COLOR: [u8; 3] = [64, 60, 76];

/// Neon palette for signs, trims and lamps.
pub const NEON_COLORS: [[u8; 3]; 6] = [[255, 40, 160], [40, 230, 255], [170, 70, 255], [255, 130, 40], [80, 255, 150], [255, 60, 110]];

/// Water on the 2D map (which has night-time colours).
const MAP_WATER_COLOR: [u8; 3] = [18, 70, 120];
/// Other areas on the 2D map: their colour darkened by this, plus a purple-blue tone.
const MAP_AREA_BRIGHTNESS: f32 = 0.30;
const MAP_AREA_TONE: [f32; 3] = [16.0, 10.0, 36.0];

/// Night-time colour of an area on the 2D map.
pub(super) fn map_area_color(color: [u8; 3]) -> [u8; 3] {
    if color == WATER_COLOR {
        return MAP_WATER_COLOR;
    }
    [
        (color[0] as f32 * MAP_AREA_BRIGHTNESS + MAP_AREA_TONE[0]) as u8,
        (color[1] as f32 * MAP_AREA_BRIGHTNESS + MAP_AREA_TONE[1]) as u8,
        (color[2] as f32 * MAP_AREA_BRIGHTNESS + MAP_AREA_TONE[2]) as u8,
    ]
}

/// How an area (land use, water, ...) is drawn on the ground.
#[derive(Clone, Copy)]
pub(super) struct AreaStyle {
    pub color: [u8; 3],
    /// height of the layer above the ground, m (layers higher up cover lower ones, see `roads`)
    pub lift: f32,
    /// spacing of the trees planted over the area, m (0 = none)
    pub tree_spacing: f32,
}

pub(super) fn area_style(tags: &Tags) -> Option<AreaStyle> {
    let style = |color: [u8; 3], lift: f32, tree_spacing: f32| AreaStyle { color, lift, tree_spacing };
    let tag = |key: &str| tags.get(key).map(|value| value.as_str());
    if tag("natural") == Some("water") || matches!(tag("landuse"), Some("reservoir" | "basin")) || tag("waterway") == Some("riverbank") {
        return Some(style(WATER_COLOR, LAKE_SURFACE_LIFT, 0.0));
    }
    if tag("highway").is_some() {
        // plazas: over the pedestrian ways across them (see `road_style`)
        return Some(style([172, 164, 152], 0.30, 0.0));
    }
    if tag("amenity") == Some("parking") {
        return Some(style(PARKING_COLOR, 0.18, 0.0));
    }
    if let Some(leisure) = tag("leisure") {
        return Some(match leisure {
            "park" | "garden" => style([96, 146, 74], 0.12, 22.0),
            "pitch" => style([88, 150, 78], 0.14, 0.0),
            "track" => style([168, 92, 72], 0.15, 0.0),
            "stadium" | "sports_centre" => style([130, 145, 112], 0.11, 0.0),
            "playground" => style([196, 176, 136], 0.14, 0.0),
            "nature_reserve" => return None,
            _ => style([110, 148, 86], 0.11, 0.0),
        });
    }
    if let Some(natural) = tag("natural") {
        return Some(match natural {
            "wood" => style([60, 98, 52], 0.08, 15.0),
            "scrub" => style([96, 122, 72], 0.08, 25.0),
            "grassland" | "heath" | "fell" => style([128, 152, 88], 0.07, 0.0),
            "wetland" => style([96, 128, 104], 0.07, 0.0),
            "sand" | "beach" => style([212, 200, 160], 0.07, 0.0),
            "bare_rock" | "scree" => style([150, 145, 140], 0.07, 0.0),
            _ => return None,
        });
    }
    if let Some(landuse) = tag("landuse") {
        return Some(match landuse {
            "forest" => style([60, 98, 52], 0.08, 15.0),
            "residential" => style([150, 158, 128], 0.04, 0.0),
            "commercial" | "retail" => style([168, 164, 156], 0.05, 0.0),
            "industrial" | "garages" | "railway" | "depot" => style([152, 148, 142], 0.05, 0.0),
            "farmland" => style([176, 170, 106], 0.04, 0.0),
            "farmyard" => style([158, 146, 108], 0.05, 0.0),
            "meadow" | "grass" | "village_green" | "recreation_ground" | "greenfield" => style([116, 152, 82], 0.06, 0.0),
            // (their trees stand in rows, see `vegetation::planting`)
            "orchard" | "vineyard" | "plant_nursery" => style([104, 142, 70], 0.06, 0.0),
            "flowerbed" => style([92, 124, 66], 0.06, 0.0),
            "allotments" => style([122, 146, 84], 0.06, 0.0),
            "cemetery" => style([102, 128, 88], 0.06, 16.0),
            "construction" | "brownfield" | "landfill" => style([168, 152, 122], 0.05, 0.0),
            "military" => style([132, 136, 112], 0.05, 0.0),
            _ => style([138, 150, 112], 0.04, 0.0),
        });
    }
    None
}

/// The ground cover the shader draws on an area (None: plain, its colour and tone patches only).
/// The tags are looked at in the order of `area_style`.
pub(super) fn ground_cover(tags: &Tags) -> Option<GroundCover> {
    let tag = |key: &str| tags.get(key).map(|value| value.as_str());
    if tag("natural") == Some("water") || matches!(tag("landuse"), Some("reservoir" | "basin")) || tag("waterway") == Some("riverbank") {
        return None;
    }
    if tag("highway").is_some() {
        return Some(surface_cover(tags).unwrap_or(GroundCover::Setts));
    }
    if tag("amenity") == Some("parking") {
        return Some(surface_cover(tags).unwrap_or(GroundCover::Asphalt));
    }
    if let Some(leisure) = tag("leisure") {
        return matches!(leisure, "park" | "garden" | "pitch").then_some(GroundCover::Lawn);
    }
    if let Some(natural) = tag("natural") {
        return match natural {
            "wood" => Some(GroundCover::ForestFloor),
            "scrub" => Some(GroundCover::Scrub),
            "grassland" | "fell" => Some(GroundCover::Meadow),
            "heath" => Some(GroundCover::Heath),
            "wetland" if tag("wetland") == Some("wet_meadow") => Some(GroundCover::Meadow),
            "wetland" => Some(GroundCover::Wetland),
            "sand" | "beach" => Some(GroundCover::Sand),
            _ => None,
        };
    }
    match tag("landuse")? {
        "farmland" => Some(GroundCover::Farmland),
        "forest" => Some(GroundCover::ForestFloor),
        "meadow" | "greenfield" => Some(GroundCover::Meadow),
        "grass" | "village_green" | "recreation_ground" | "orchard" | "vineyard" | "plant_nursery" | "cemetery" => Some(GroundCover::Lawn),
        "allotments" => Some(GroundCover::Allotments),
        "flowerbed" => Some(GroundCover::Flowerbed),
        "residential" => Some(GroundCover::Yard),
        "commercial" | "retail" => Some(GroundCover::ConcretePlates),
        "industrial" | "garages" | "railway" | "depot" => Some(GroundCover::Gravel),
        "farmyard" | "construction" | "brownfield" | "landfill" => Some(GroundCover::Earth),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ground_covers() {
        let tags = |pairs: &[(&str, &str)]| pairs.iter().map(|(key, value)| (key.to_string(), value.to_string())).collect::<Tags>();
        assert_eq!(ground_cover(&tags(&[("landuse", "farmland")])), Some(GroundCover::Farmland));
        assert_eq!(ground_cover(&tags(&[("natural", "wood"), ("landuse", "forest")])), Some(GroundCover::ForestFloor));
        assert_eq!(ground_cover(&tags(&[("natural", "wetland"), ("wetland", "wet_meadow")])), Some(GroundCover::Meadow));
        assert_eq!(ground_cover(&tags(&[("natural", "water"), ("landuse", "reservoir")])), None);
        assert_eq!(ground_cover(&tags(&[("landuse", "residential")])), Some(GroundCover::Yard));
        assert_eq!(ground_cover(&tags(&[("landuse", "military")])), None);
        assert_eq!(ground_cover(&tags(&[("amenity", "parking"), ("surface", "gravel")])), Some(GroundCover::Gravel));
        assert_eq!(ground_cover(&tags(&[("amenity", "parking")])), Some(GroundCover::Asphalt));
    }

    #[test]
    fn numbers_with_units_and_commas() {
        assert_eq!(parse_number("12"), Some(12.0));
        assert_eq!(parse_number(" 7,5 m"), Some(7.5));
        assert_eq!(parse_number("3.25m"), Some(3.25));
        assert_eq!(parse_number("tall"), None);
    }

    #[test]
    fn colours() {
        assert_eq!(parse_color("#ff8000"), Some([255, 128, 0]));
        assert_eq!(parse_color("#F80"), Some([255, 136, 0]));
        assert_eq!(parse_color(" Grey "), parse_color("gray"));
        assert_eq!(parse_color("#12345"), None);
        assert_eq!(parse_color("plaid"), None);
    }

    #[test]
    fn colour_helpers() {
        assert_eq!(scale_color([100, 200, 250], 0.5), [50, 100, 125]);
        assert_eq!(divide_color([100, 200, 250], 3), [33, 66, 83]);
        assert_eq!(pick(&[1, 2, 3, 4], 0.0), 1);
        assert_eq!(pick(&[1, 2, 3, 4], 0.99), 4);
    }
}
