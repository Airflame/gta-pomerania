//! What the command line and the window both do to the library: loading and saving it, finding
//! stations, the colours of new ones, and reading a music file in as a track.

use crate::files;
use crate::library::{Library, Station, Track, LIBRARY_FILE};
use crate::probe;
use std::path::{Path, PathBuf};

/// The colours new stations get, in turn: neon pink, cyan, orange, violet, green, coral, yellow.
pub const STATION_COLORS: [&str; 7] = ["#ff4fd8", "#3ff6ff", "#ffb347", "#b18cff", "#7dff9a", "#ff6b6b", "#ffe66d"];

/// The library in `folder` (an empty one when there is none yet).
pub fn load(folder: &Path) -> Result<Library, String> {
    if folder.join(LIBRARY_FILE).exists() { Library::load(folder) } else { Ok(Library::default()) }
}

/// Writes the library (through a temporary file, so that a failed write leaves the old one), and
/// says where.
pub fn save(folder: &Path, library: &Library) -> Result<PathBuf, String> {
    std::fs::create_dir_all(folder).map_err(|error| format!("{}: {error}", folder.display()))?;
    let text = serde_json::to_string_pretty(library).map_err(|error| error.to_string())?;
    let (path, temporary) = (folder.join(LIBRARY_FILE), folder.join(format!("{LIBRARY_FILE}.tmp")));
    std::fs::write(&temporary, text).map_err(|error| format!("{}: {error}", temporary.display()))?;
    std::fs::rename(&temporary, &path).map_err(|error| format!("{}: {error}", path.display()))?;
    Ok(path)
}

/// The station called `name`, in any case.
pub fn named(library: &Library, name: &str) -> Option<usize> {
    library.stations.iter().position(|station| station.name.eq_ignore_ascii_case(name))
}

/// The colour for the next new station, in turn from `STATION_COLORS`.
pub fn next_color(library: &Library) -> String {
    STATION_COLORS[library.stations.len() % STATION_COLORS.len()].to_string()
}

/// Whether the station has the file (as the library records it) among its songs or jingles.
pub fn has_file(station: &Station, file: &str) -> bool {
    station.songs.iter().chain(&station.jingles).any(|track| track.file == file)
}

/// Reads in the music file at `path` for the station called `station`: measures it and, with
/// `copy`, copies it into the library's folder `folder` (into the station's folder there). The
/// track records where the file ends up.
pub fn read_in(folder: &Path, station: &str, path: &Path, jingle: bool, copy: bool) -> Result<Track, String> {
    let mut track = probe::track(path, String::new())?;
    let source = if copy { files::copy_in(folder, station, path, jingle)? } else { path.to_path_buf() };
    track.file = files::recorded_path(folder, &source);
    Ok(track)
}

/// The colour as the library keeps it ("#rrggbb", lower case), if it is one.
pub fn normalized_color(text: &str) -> Option<String> {
    crate::library::parse_color(text).map(|[red, green, blue]| format!("#{red:02x}{green:02x}{blue:02x}"))
}

/// Seconds in a minute and in an hour, for showing lengths.
const SECONDS_PER_MINUTE: u64 = 60;
const SECONDS_PER_HOUR: u64 = 3600;

/// A length as "3:25", or "1:02:13".
pub fn duration(seconds: f64) -> String {
    let seconds = seconds.round() as u64;
    let (hours, minutes, seconds) = (seconds / SECONDS_PER_HOUR, seconds % SECONDS_PER_HOUR / SECONDS_PER_MINUTE, seconds % SECONDS_PER_MINUTE);
    if hours > 0 { format!("{hours}:{minutes:02}:{seconds:02}") } else { format!("{minutes}:{seconds:02}") }
}

/// The tracks' length together, s.
pub fn total(tracks: &[Track]) -> f64 {
    tracks.iter().map(|track| track.seconds).sum()
}

/// "1 song", "3 songs".
pub fn count(number: usize, thing: &str) -> String {
    if number == 1 { format!("1 {thing}") } else { format!("{number} {thing}s") }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lengths_colors_and_counts_read_well() {
        assert_eq!(duration(205.4), "3:25");
        assert_eq!(duration(3733.0), "1:02:13");
        assert_eq!(normalized_color("FF4FD8").as_deref(), Some("#ff4fd8"));
        assert_eq!(normalized_color("pink"), None);
        assert_eq!((count(1, "song"), count(3, "jingle")), ("1 song".to_string(), "3 jingles".to_string()));
    }
}
