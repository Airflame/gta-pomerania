//! Fonts of the interface: the first of a list of candidate files that loads, and an ASCII
//! fallback for the text when none does. The HUD and the logo have one each, and the map two
//! more: one for the districts of the towns and one for the lakes and rivers.

use macroquad::prelude::*;

/// The HUD font and the script font of the logo, loaded before the world so the loading screen
/// can use them (a cheap clone: the fonts' data is shared).
#[derive(Clone)]
pub struct Fonts {
    pub font: Option<Font>,
    pub title_font: Option<Font>,
}

impl Fonts {
    pub fn load() -> Fonts {
        Fonts { font: load_font(&HUD_FONT_CANDIDATES), title_font: load_font(&TITLE_FONT_CANDIDATES) }
    }
}

/// The fonts the map names places in besides the HUD font (which stands in for either when it
/// does not load).
pub struct MapFonts {
    pub district: Option<Font>,
    pub water: Option<Font>,
}

impl MapFonts {
    pub fn load() -> MapFonts {
        MapFonts { district: load_font(&DISTRICT_FONT_CANDIDATES), water: load_font(&WATER_FONT_CANDIDATES) }
    }
}

/// Italic sans fonts for the districts of the towns, in order of preference.
const DISTRICT_FONT_CANDIDATES: [&str; 7] = [
    "assets/district.ttf",
    "C:/Windows/Fonts/seguisbi.ttf",
    "C:/Windows/Fonts/segoeuii.ttf",
    "C:/Windows/Fonts/ariali.ttf",
    "/usr/share/fonts/truetype/dejavu/DejaVuSans-Oblique.ttf",
    "/usr/share/fonts/TTF/DejaVuSans-Oblique.ttf",
    "/System/Library/Fonts/Supplemental/Arial Italic.ttf",
];

/// Italic serif fonts for the lakes and rivers (as maps traditionally name water), in order of
/// preference.
const WATER_FONT_CANDIDATES: [&str; 6] = [
    "assets/water.ttf",
    "C:/Windows/Fonts/georgiai.ttf",
    "C:/Windows/Fonts/cambriai.ttf",
    "/usr/share/fonts/truetype/dejavu/DejaVuSerif-Italic.ttf",
    "/usr/share/fonts/TTF/DejaVuSerif-Italic.ttf",
    "/System/Library/Fonts/Supplemental/Georgia Italic.ttf",
];

/// Script fonts for the logo, in order of preference.
const TITLE_FONT_CANDIDATES: [&str; 5] = [
    "assets/title.ttf",
    "C:/Windows/Fonts/segoescb.ttf",
    "C:/Windows/Fonts/segoesc.ttf",
    "/usr/share/fonts/truetype/dejavu/DejaVuSerif-BoldItalic.ttf",
    "/System/Library/Fonts/Supplemental/Brush Script.ttf",
];

/// Fonts for the HUD, in order of preference.
const HUD_FONT_CANDIDATES: [&str; 12] = [
    "assets/font.ttf",
    "C:/Windows/Fonts/bahnschrift.ttf",
    "C:/Windows/Fonts/segoeuib.ttf",
    "C:/Windows/Fonts/segoeui.ttf",
    "C:/Windows/Fonts/arialbd.ttf",
    "C:/Windows/Fonts/arial.ttf",
    "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf",
    "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
    "/usr/share/fonts/TTF/DejaVuSans.ttf",
    "/usr/share/fonts/dejavu-sans-fonts/DejaVuSans.ttf",
    "/System/Library/Fonts/Supplemental/Arial.ttf",
    "/Library/Fonts/Arial.ttf",
];

/// The first of the `candidates` that can be read and loaded.
fn load_font(candidates: &[&str]) -> Option<Font> {
    for path in candidates {
        if let Ok(bytes) = std::fs::read(path)
            && let Ok(font) = load_ttf_font_from_bytes(&bytes)
        {
            return Some(font);
        }
    }
    None
}

/// Fallback transliteration of Polish diacritics for the built-in ASCII font.
pub fn ascii(text: &str) -> String {
    text.chars()
        .map(|letter| match letter {
            'ą' => 'a', 'ć' => 'c', 'ę' => 'e', 'ł' => 'l', 'ń' => 'n', 'ó' => 'o', 'ś' => 's', 'ź' | 'ż' => 'z',
            'Ą' => 'A', 'Ć' => 'C', 'Ę' => 'E', 'Ł' => 'L', 'Ń' => 'N', 'Ó' => 'O', 'Ś' => 'S', 'Ź' | 'Ż' => 'Z',
            '©' => 'c',
            letter if letter.is_ascii() => letter,
            _ => '?',
        })
        .collect()
}
