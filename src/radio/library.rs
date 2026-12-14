//! The radio library: the stations and their music, kept in `radio/stations.json` on the
//! player's computer (the music is theirs, so it never comes with the game). `tools/radio`
//! writes it and compiles this very file, so the two always agree on the format: it uses
//! nothing but `serde` and `std`.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// The library is this file in this folder (in the working directory or beside the game).
pub const LIBRARY_FOLDER: &str = "radio";
pub const LIBRARY_FILE: &str = "stations.json";
/// The version of the file's format, written into it.
pub const FORMAT_VERSION: u32 = 1;
/// A new station's colour on the HUD (neon pink), and the share of the breaks between its songs
/// that get a jingle.
pub const DEFAULT_COLOR: &str = "#ff4fd8";
pub const DEFAULT_JINGLE_SHARE: f32 = 0.4;

#[derive(Serialize, Deserialize)]
#[serde(default)]
pub struct Library {
    pub version: u32,
    pub stations: Vec<Station>,
}

impl Default for Library {
    fn default() -> Library {
        Library { version: FORMAT_VERSION, stations: Vec::new() }
    }
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Station {
    pub name: String,
    /// its name's colour on the HUD, "#rrggbb"
    pub color: String,
    /// what it plays ("synthwave", "talk"), shown under its name during jingles
    pub genre: String,
    /// played in a new order each time round when `shuffle`, else in this order
    pub songs: Vec<Track>,
    pub shuffle: bool,
    /// station idents, DJ talk and adverts, played between the songs
    pub jingles: Vec<Track>,
    /// the share of the breaks between songs that get a jingle (0..1)
    pub jingle_share: f32,
}

impl Default for Station {
    fn default() -> Station {
        Station {
            name: String::new(),
            color: DEFAULT_COLOR.to_string(),
            genre: String::new(),
            songs: Vec::new(),
            shuffle: true,
            jingles: Vec::new(),
            jingle_share: DEFAULT_JINGLE_SHARE,
        }
    }
}

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Track {
    /// the music file: relative to the library's folder, or absolute
    pub file: String,
    pub title: String,
    pub artist: String,
    /// its length (measured by the tool), s
    pub seconds: f64,
}

impl Library {
    /// The library in `folder`.
    pub fn load(folder: &Path) -> Result<Library, String> {
        let path = folder.join(LIBRARY_FILE);
        let text = std::fs::read_to_string(&path).map_err(|error| format!("{}: {error}", path.display()))?;
        serde_json::from_str(&text).map_err(|error| format!("{}: {error}", path.display()))
    }
}

impl Station {
    /// Its colour on the HUD (None when `color` is not "#rrggbb").
    pub fn rgb(&self) -> Option<[u8; 3]> {
        parse_color(&self.color)
    }
}

impl Track {
    /// Where its file is, the library being in `folder`.
    pub fn path(&self, folder: &Path) -> PathBuf {
        let file = Path::new(&self.file);
        if file.is_absolute() { file.to_path_buf() } else { folder.join(file) }
    }

    /// "Artist - Title", or whichever of the two it has.
    pub fn label(&self) -> String {
        match (self.artist.is_empty(), self.title.is_empty()) {
            (false, false) => format!("{} - {}", self.artist, self.title),
            (true, _) => self.title.clone(),
            (false, true) => self.artist.clone(),
        }
    }
}

/// "#rrggbb" (or "rrggbb") -> its red, green and blue.
pub fn parse_color(text: &str) -> Option<[u8; 3]> {
    let digits = text.trim().trim_start_matches('#');
    if digits.len() != 6 || !digits.is_ascii() {
        return None;
    }
    let channel = |index: usize| u8::from_str_radix(&digits[index * 2..index * 2 + 2], 16).ok();
    Some([channel(0)?, channel(1)?, channel(2)?])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colors_parse() {
        assert_eq!(parse_color("#ff4fd8"), Some([255, 79, 216]));
        assert_eq!(parse_color("00FFaa"), Some([0, 255, 170]));
        assert_eq!(parse_color("#fff"), None);
        assert_eq!(parse_color("#gg0000"), None);
    }

    #[test]
    fn a_sparse_file_loads_with_defaults() {
        let library: Library = serde_json::from_str(r#"{ "stations": [ { "name": "Neon FM", "songs": [ { "file": "a.mp3", "seconds": 200 } ] } ] }"#).unwrap();
        let station = &library.stations[0];
        assert_eq!((library.version, station.shuffle, station.jingle_share), (FORMAT_VERSION, true, DEFAULT_JINGLE_SHARE));
        assert_eq!(station.rgb(), parse_color(DEFAULT_COLOR));
        assert_eq!(station.songs[0].path(Path::new("radio")), Path::new("radio").join("a.mp3"));
    }

    #[test]
    fn labels_use_what_there_is() {
        let track = |artist: &str, title: &str| Track { artist: artist.into(), title: title.into(), ..Track::default() };
        assert_eq!(track("Kavinsky", "Nightcall").label(), "Kavinsky - Nightcall");
        assert_eq!(track("", "Nightcall").label(), "Nightcall");
        assert_eq!(track("Kavinsky", "").label(), "Kavinsky");
    }
}
