//! Colours and styles of the map features, and tag parsing helpers.

use crate::osm::Tags;

pub fn parse_num(s: &str) -> Option<f32> {
    let t: String = s.trim().chars().take_while(|c| c.is_ascii_digit() || *c == '.' || *c == ',').collect();
    t.replace(',', ".").parse::<f32>().ok()
}

pub fn parse_colour(s: &str) -> Option<[u8; 3]> {
    let s = s.trim().to_lowercase();
    if let Some(hex) = s.strip_prefix('#') {
        if hex.len() == 6 {
            let v = u32::from_str_radix(hex, 16).ok()?;
            return Some([(v >> 16) as u8, (v >> 8) as u8, v as u8]);
        }
        if hex.len() == 3 {
            let v = u32::from_str_radix(hex, 16).ok()?;
            let (r, g, b) = ((v >> 8) & 15, (v >> 4) & 15, v & 15);
            return Some([(r * 17) as u8, (g * 17) as u8, (b * 17) as u8]);
        }
        return None;
    }
    Some(match s.as_str() {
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

pub fn pick<T: Copy>(list: &[T], h: f32) -> T {
    list[((h * list.len() as f32) as usize).min(list.len() - 1)]
}

pub(super) const WATER: [u8; 3] = [72, 112, 150];

pub(super) const PARKING: [u8; 3] = [64, 60, 76];

/// Neon palette for signs, trims and lamps.
pub const NEON: [[u8; 3]; 6] = [[255, 40, 160], [40, 230, 255], [170, 70, 255], [255, 130, 40], [80, 255, 150], [255, 60, 110]];

/// Night-time colour of an area on the 2D map.
pub(super) fn map_area_col(c: [u8; 3]) -> [u8; 3] {
    if c == WATER {
        return [18, 70, 120];
    }
    [(c[0] as f32 * 0.30 + 16.0) as u8, (c[1] as f32 * 0.30 + 10.0) as u8, (c[2] as f32 * 0.30 + 36.0) as u8]
}

pub(super) fn area_style(tags: &Tags) -> Option<([u8; 3], f32, f32)> {
    // (colour, y, tree spacing (0 = none))
    let g = |k: &str| tags.get(k).map(|s| s.as_str());
    if g("natural") == Some("water") || matches!(g("landuse"), Some("reservoir" | "basin")) || g("waterway") == Some("riverbank") {
        return Some((WATER, 0.20, 0.0));
    }
    if g("highway").is_some() {
        // plazas: over the pedestrian ways across them (see `road_style`)
        return Some(([172, 164, 152], 0.30, 0.0));
    }
    if g("amenity") == Some("parking") {
        return Some((PARKING, 0.18, 0.0));
    }
    if let Some(l) = g("leisure") {
        return Some(match l {
            "park" | "garden" => ([96, 146, 74], 0.12, 22.0),
            "pitch" => ([88, 150, 78], 0.14, 0.0),
            "track" => ([168, 92, 72], 0.15, 0.0),
            "stadium" | "sports_centre" => ([130, 145, 112], 0.11, 0.0),
            "playground" => ([196, 176, 136], 0.14, 0.0),
            "nature_reserve" => return None,
            _ => ([110, 148, 86], 0.11, 0.0),
        });
    }
    if let Some(n) = g("natural") {
        return Some(match n {
            "wood" => ([60, 98, 52], 0.08, 15.0),
            "scrub" => ([96, 122, 72], 0.08, 25.0),
            "grassland" | "heath" | "fell" => ([128, 152, 88], 0.07, 0.0),
            "wetland" => ([96, 128, 104], 0.07, 0.0),
            "sand" | "beach" => ([212, 200, 160], 0.07, 0.0),
            "bare_rock" | "scree" => ([150, 145, 140], 0.07, 0.0),
            _ => return None,
        });
    }
    if let Some(l) = g("landuse") {
        return Some(match l {
            "forest" => ([60, 98, 52], 0.08, 15.0),
            "residential" => ([150, 158, 128], 0.04, 0.0),
            "commercial" | "retail" => ([168, 164, 156], 0.05, 0.0),
            "industrial" | "garages" | "railway" | "depot" => ([152, 148, 142], 0.05, 0.0),
            "farmland" => ([176, 170, 106], 0.04, 0.0),
            "farmyard" => ([158, 146, 108], 0.05, 0.0),
            "meadow" | "grass" | "village_green" | "recreation_ground" | "greenfield" => ([116, 152, 82], 0.06, 0.0),
            "orchard" | "vineyard" | "plant_nursery" => ([104, 142, 70], 0.06, 14.0),
            "allotments" => ([122, 146, 84], 0.06, 0.0),
            "cemetery" => ([102, 128, 88], 0.06, 16.0),
            "construction" | "brownfield" | "landfill" => ([168, 152, 122], 0.05, 0.0),
            "military" => ([132, 136, 112], 0.05, 0.0),
            _ => ([138, 150, 112], 0.04, 0.0),
        });
    }
    None
}

pub fn scale(c: [u8; 3], k: f32) -> [u8; 3] {
    [(c[0] as f32 * k).min(255.0) as u8, (c[1] as f32 * k).min(255.0) as u8, (c[2] as f32 * k).min(255.0) as u8]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_with_units_and_commas() {
        assert_eq!(parse_num("12"), Some(12.0));
        assert_eq!(parse_num(" 7,5 m"), Some(7.5));
        assert_eq!(parse_num("3.25m"), Some(3.25));
        assert_eq!(parse_num("tall"), None);
    }

    #[test]
    fn colours() {
        assert_eq!(parse_colour("#ff8000"), Some([255, 128, 0]));
        assert_eq!(parse_colour("#F80"), Some([255, 136, 0]));
        assert_eq!(parse_colour(" Grey "), parse_colour("gray"));
        assert_eq!(parse_colour("#12345"), None);
        assert_eq!(parse_colour("plaid"), None);
    }

    #[test]
    fn colour_helpers() {
        assert_eq!(scale([100, 200, 250], 0.5), [50, 100, 125]);
        assert_eq!(pick(&[1, 2, 3, 4], 0.0), 1);
        assert_eq!(pick(&[1, 2, 3, 4], 0.99), 4);
    }
}
