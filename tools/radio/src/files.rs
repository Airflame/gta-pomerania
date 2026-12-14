//! Music files on the player's computer: finding them in folders, copying them into the
//! library, and how the library keeps their paths (relative to its folder when they are in it,
//! so that the folder can be moved; absolute otherwise).

use std::path::{Path, PathBuf};

/// The files the game can play, by extension.
const MUSIC_EXTENSIONS: [&str; 8] = ["mp3", "flac", "ogg", "oga", "wav", "m4a", "mp4", "aac"];
/// Folders with these names hold a station's jingles (idents, DJ talk, adverts), not songs.
const JINGLE_FOLDERS: [&str; 6] = ["jingles", "jingle", "idents", "adverts", "ads", "dj"];
/// Copied jingles go into this folder of their station's folder.
const COPIED_JINGLES: &str = "jingles";

pub fn is_music(path: &Path) -> bool {
    path.extension().is_some_and(|extension| MUSIC_EXTENSIONS.contains(&extension.to_string_lossy().to_lowercase().as_str()))
}

pub fn is_jingle_folder(path: &Path) -> bool {
    path.file_name().is_some_and(|name| JINGLE_FOLDERS.contains(&name.to_string_lossy().to_lowercase().as_str()))
}

/// The entries of a folder, sorted by name (none when it cannot be read).
pub fn entries(folder: &Path) -> Vec<PathBuf> {
    let mut entries: Vec<PathBuf> = std::fs::read_dir(folder).map(|listing| listing.filter_map(|entry| entry.ok().map(|entry| entry.path())).collect()).unwrap_or_default();
    entries.sort();
    entries
}

/// The music files at `path`: the file itself, or those in the folder and the folders in it,
/// by name, leaving out jingle folders when `skip_jingles`.
pub fn music_files(path: &Path, skip_jingles: bool) -> Vec<PathBuf> {
    if path.is_file() {
        return if is_music(path) { vec![path.to_path_buf()] } else { Vec::new() };
    }
    let mut files = Vec::new();
    for entry in entries(path) {
        if entry.is_dir() {
            if !(skip_jingles && is_jingle_folder(&entry)) {
                files.extend(music_files(&entry, skip_jingles));
            }
        } else if is_music(&entry) {
            files.push(entry);
        }
    }
    files
}

/// The music files in the jingle folders in `folder`, or in the folders in it.
pub fn jingle_files(folder: &Path) -> Vec<PathBuf> {
    let mut files = Vec::new();
    for entry in entries(folder) {
        if entry.is_dir() {
            files.extend(if is_jingle_folder(&entry) { music_files(&entry, false) } else { jingle_files(&entry) });
        }
    }
    files
}

/// The music one station gets from a file or a folder, named after it.
pub struct Group {
    pub name: String,
    pub songs: Vec<PathBuf>,
    pub jingles: Vec<PathBuf>,
}

impl Group {
    pub fn is_empty(&self) -> bool {
        self.songs.is_empty() && self.jingles.is_empty()
    }
}

/// A file's or a folder's own name (a station's name when it makes one).
pub fn own_name(path: &Path) -> String {
    let path = std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());
    path.file_name().map_or_else(|| path.to_string_lossy().into_owned(), |name| name.to_string_lossy().into_owned())
}

/// All the music at `path` for one station: a music file is a song; a folder gives the songs in
/// it and in the folders in it, and the jingles in its jingle folders (all of it jingles when it
/// is a jingle folder itself).
pub fn station_music(path: &Path) -> Group {
    let name = own_name(path);
    if path.is_dir() && is_jingle_folder(path) {
        return Group { name, songs: Vec::new(), jingles: music_files(path, false) };
    }
    let jingles = if path.is_dir() { jingle_files(path) } else { Vec::new() };
    Group { name, songs: music_files(path, true), jingles }
}

/// The stations a folder makes. It is one station when music lies right in it or it has a jingle
/// folder; otherwise each folder in it is one (a folder of stations).
pub fn station_groups(folder: &Path) -> Vec<Group> {
    let entries = entries(folder);
    let one_station = entries.iter().any(|entry| (entry.is_file() && is_music(entry)) || (entry.is_dir() && is_jingle_folder(entry)));
    let groups = if one_station { vec![station_music(folder)] } else { entries.iter().filter(|entry| entry.is_dir()).map(|entry| station_music(entry)).collect() };
    groups.into_iter().filter(|group| !group.is_empty()).collect()
}

/// A station's name as a folder name: letters, digits, spaces and dashes kept, the rest "_".
pub fn folder_name(station: &str) -> String {
    let name: String = station.chars().map(|character| if character.is_alphanumeric() || character == ' ' || character == '-' { character } else { '_' }).collect();
    let name = name.trim().to_string();
    if name.is_empty() { "station".to_string() } else { name }
}

/// Copies a music file into the library (`library` its folder), into the station's folder (its
/// jingles into a folder of their own there), without overwriting another file. Returns where
/// it went.
pub fn copy_in(library: &Path, station: &str, path: &Path, jingle: bool) -> Result<PathBuf, String> {
    let mut folder = library.join(folder_name(station));
    if jingle {
        folder = folder.join(COPIED_JINGLES);
    }
    std::fs::create_dir_all(&folder).map_err(|error| format!("{}: {error}", folder.display()))?;
    let name = path.file_name().ok_or("not a file")?;
    let mut target = folder.join(name);
    let (stem, extension) = (path.file_stem().unwrap_or(name).to_string_lossy(), path.extension().map_or(String::new(), |extension| format!(".{}", extension.to_string_lossy())));
    let mut copy = 1;
    while target.exists() {
        // the same file copied before is not copied again
        if std::fs::metadata(&target).map(|metadata| metadata.len()).ok() == std::fs::metadata(path).map(|metadata| metadata.len()).ok() {
            return Ok(target);
        }
        copy += 1;
        target = folder.join(format!("{stem} ({copy}){extension}"));
    }
    std::fs::copy(path, &target).map_err(|error| format!("cannot copy {}: {error}", path.display()))?;
    Ok(target)
}

/// How the library (`library` its folder) records the file at `path`.
pub fn recorded_path(library: &Path, path: &Path) -> String {
    let absolute = |path: &Path| std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());
    let file = absolute(path);
    match file.strip_prefix(absolute(library)) {
        Ok(relative) => relative.components().map(|part| part.as_os_str().to_string_lossy()).collect::<Vec<_>>().join("/"),
        Err(_) => file.to_string_lossy().into_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_in_the_library_are_relative() {
        let library = Path::new("radio");
        assert_eq!(recorded_path(library, &library.join("Neon FM").join("a.mp3")), "Neon FM/a.mp3");
        assert!(Path::new(&recorded_path(library, Path::new("elsewhere/b.mp3"))).is_absolute());
    }

    #[test]
    fn folders_of_music_make_stations() {
        let root = std::env::temp_dir().join(format!("gta-pomerania-radio-groups-{}", std::process::id()));
        let touch = |relative: &str| {
            let path = root.join(relative);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, b"").unwrap();
        };
        touch("Stations/Neon FM/album/a.mp3");
        touch("Stations/Neon FM/Jingles/ident.ogg");
        touch("Stations/Neon FM/cover.jpg");
        touch("Stations/Talk/b.flac");
        touch("Stations/Talk/live/dj/hello.wav");
        touch("Stations/Empty/notes.txt");

        let stations = station_groups(&root.join("Stations"));
        let summary: Vec<(String, usize, usize)> = stations.iter().map(|group| (group.name.clone(), group.songs.len(), group.jingles.len())).collect();
        assert_eq!(summary, [("Neon FM".to_string(), 1, 1), ("Talk".to_string(), 1, 1)]);
        // a station's own folder (with a jingle folder in it) makes that one station
        let neon = station_groups(&root.join("Stations/Neon FM"));
        assert_eq!(neon.len(), 1);
        assert_eq!(station_music(&root.join("Stations/Neon FM/Jingles")).jingles.len(), 1);
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn names_and_kinds_of_files() {
        assert_eq!(folder_name("Radio Bałtyk: 101.5 FM"), "Radio Bałtyk_ 101_5 FM");
        assert!(is_music(Path::new("song.MP3")) && !is_music(Path::new("cover.jpg")));
        assert!(is_jingle_folder(Path::new("Neon FM/Jingles")) && !is_jingle_folder(Path::new("Neon FM/album")));
    }
}
