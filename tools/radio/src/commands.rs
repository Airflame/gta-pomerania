//! The commands: each loads the library, changes it and saves it (see `USAGE` in main.rs).

use crate::files::{self, Group};
use crate::library::{Library, Station, LIBRARY_FILE};
use crate::probe;
use crate::stations::{count, duration, has_file, named, next_color, normalized_color, read_in, total};
use crate::Arguments;
use std::path::{Path, PathBuf};

/// A share times this is a percentage.
const PERCENT: f32 = 100.0;

pub fn run(folder: &Path, arguments: &Arguments) -> Result<(), String> {
    let (command, words) = arguments.words.split_first().ok_or("no command")?;
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    let jingle = arguments.flag("--jingle");
    match (command.as_str(), words.as_slice()) {
        ("help", _) => {
            print!("{}", crate::USAGE);
            Ok(())
        }
        ("list", []) => list(folder),
        ("list", [station]) => list_station(folder, station),
        ("import", [source]) => import(folder, Path::new(source), arguments.flag("--copy")),
        ("new", [name]) => new_station(folder, name, arguments),
        ("add", [station, paths @ ..]) if !paths.is_empty() => add(folder, station, paths, jingle, arguments.flag("--copy")),
        ("remove", [station, tracks @ ..]) if !tracks.is_empty() => remove(folder, station, tracks, jingle),
        ("tag", [station, track]) => tag(folder, station, track, jingle, arguments),
        ("set", [station]) => set(folder, station, arguments),
        ("move", [station, position]) => move_station(folder, station, position),
        ("delete", [station]) => delete(folder, station),
        ("scan", []) => scan(folder),
        _ => Err(format!("'{}' is not a command this way (radio help shows how they go)", arguments.words.join(" "))),
    }
}

use crate::stations::load;

fn save(folder: &Path, library: &Library) -> Result<(), String> {
    println!("Saved {}", crate::stations::save(folder, library)?.display());
    Ok(())
}

/// The station called `key` (any case), or numbered so in `list`.
fn find(library: &Library, key: &str) -> Result<usize, String> {
    if let Ok(number) = key.parse::<usize>()
        && (1..=library.stations.len()).contains(&number)
    {
        return Ok(number - 1);
    }
    named(library, key).ok_or_else(|| {
        let names: Vec<&str> = library.stations.iter().map(|station| station.name.as_str()).collect();
        if names.is_empty() { format!("there is no station '{key}' (there are none yet)") } else { format!("there is no station '{key}' (there are: {})", names.join(", ")) }
    })
}

fn list(folder: &Path) -> Result<(), String> {
    let library = load(folder)?;
    if library.stations.is_empty() {
        println!("No stations in {} yet: 'radio import FOLDER' makes them from folders of music.", folder.join(LIBRARY_FILE).display());
        return Ok(());
    }
    for (index, station) in library.stations.iter().enumerate() {
        let genre = if station.genre.is_empty() { String::new() } else { format!(", {}", station.genre) };
        println!("{:>2}. {}  ({}{genre})", index + 1, station.name, station.color);
        println!(
            "      {}, {}{}; {} in {:.0}% of the breaks",
            count(station.songs.len(), "song"),
            duration(total(&station.songs)),
            if station.shuffle { ", shuffled" } else { ", in order" },
            count(station.jingles.len(), "jingle"),
            station.jingle_share * PERCENT
        );
    }
    Ok(())
}

fn list_station(folder: &Path, key: &str) -> Result<(), String> {
    let library = load(folder)?;
    let station = &library.stations[find(&library, key)?];
    println!("{}  ({}{})", station.name, station.color, if station.genre.is_empty() { String::new() } else { format!(", {}", station.genre) });
    for (heading, tracks) in [("Songs", &station.songs), ("Jingles", &station.jingles)] {
        println!("{heading} ({}, {}):", tracks.len(), duration(total(tracks)));
        for (index, track) in tracks.iter().enumerate() {
            let missing = if track.path(folder).is_file() { "" } else { "   [file missing]" };
            println!("  {:>3}. {:>8}  {}{missing}", index + 1, duration(track.seconds), track.label());
        }
    }
    Ok(())
}

/// Reads the music files into a station's songs (or jingles); with `copy`, those the game can
/// play are copied into the library. Files it has already are skipped.
fn add_files(folder: &Path, station: &mut Station, paths: &[PathBuf], jingle: bool, copy: bool) {
    for path in paths {
        match read_in(folder, &station.name, path, jingle, copy) {
            Ok(track) if !has_file(station, &track.file) => {
                println!("  + {:>8}  {}", duration(track.seconds), track.label());
                if jingle { station.jingles.push(track) } else { station.songs.push(track) }
            }
            Ok(_) => {}
            Err(error) => println!("  ! {}: {error}", path.display()),
        }
    }
}

/// The music at `paths` for one station (see `files::station_music`), or all of it as jingles.
fn music_at(paths: &[&str], jingle: bool) -> Result<Group, String> {
    let mut found = Group { name: String::new(), songs: Vec::new(), jingles: Vec::new() };
    for path in paths {
        let path = Path::new(path);
        if !path.exists() {
            return Err(format!("{} does not exist", path.display()));
        }
        if jingle {
            found.jingles.extend(files::music_files(path, false));
        } else {
            let group = files::station_music(path);
            found.songs.extend(group.songs);
            found.jingles.extend(group.jingles);
        }
    }
    if found.is_empty() {
        return Err("no music files there (MP3, FLAC, Ogg Vorbis, WAV, M4A)".to_string());
    }
    Ok(found)
}

fn import(folder: &Path, source: &Path, copy: bool) -> Result<(), String> {
    if !source.is_dir() {
        return Err(format!("{} is not a folder", source.display()));
    }
    let groups = files::station_groups(source);
    if groups.is_empty() {
        return Err(format!("no music in {} or in the folders in it", source.display()));
    }
    let mut library = load(folder)?;
    for group in groups {
        let index = named(&library, &group.name).unwrap_or_else(|| {
            let color = next_color(&library);
            library.stations.push(Station { name: group.name.clone(), color, ..Station::default() });
            library.stations.len() - 1
        });
        println!("{}:", group.name);
        add_files(folder, &mut library.stations[index], &group.songs, false, copy);
        add_files(folder, &mut library.stations[index], &group.jingles, true, copy);
    }
    save(folder, &library)
}

/// The colour given with --color, checked.
fn color_option(arguments: &Arguments) -> Result<Option<String>, String> {
    match arguments.value("--color") {
        Some(color) => normalized_color(color).map(Some).ok_or_else(|| format!("'{color}' is not a colour like #ff4fd8")),
        None => Ok(None),
    }
}

fn new_station(folder: &Path, name: &str, arguments: &Arguments) -> Result<(), String> {
    let mut library = load(folder)?;
    if named(&library, name).is_some() {
        return Err(format!("there is a station '{name}' already"));
    }
    let color = color_option(arguments)?.unwrap_or_else(|| next_color(&library));
    let station = Station { name: name.to_string(), color, genre: arguments.value("--genre").unwrap_or("").to_string(), ..Station::default() };
    library.stations.push(station);
    println!("New station {} (add music with: radio add \"{name}\" FILES_OR_FOLDERS)", library.stations.len());
    save(folder, &library)
}

fn add(folder: &Path, key: &str, paths: &[&str], jingle: bool, copy: bool) -> Result<(), String> {
    let mut library = load(folder)?;
    let index = find(&library, key)?;
    let found = music_at(paths, jingle)?;
    add_files(folder, &mut library.stations[index], &found.songs, false, copy);
    add_files(folder, &mut library.stations[index], &found.jingles, true, copy);
    save(folder, &library)
}

/// The track numbers (from 1) as indices into `count` tracks.
fn track_indices(numbers: &[&str], count: usize) -> Result<Vec<usize>, String> {
    numbers
        .iter()
        .map(|number| number.parse::<usize>().ok().filter(|number| (1..=count).contains(number)).map(|number| number - 1).ok_or_else(|| format!("there is no track {number} (there are {count})")))
        .collect()
}

fn remove(folder: &Path, key: &str, numbers: &[&str], jingle: bool) -> Result<(), String> {
    let mut library = load(folder)?;
    let index = find(&library, key)?;
    let station = &mut library.stations[index];
    let tracks = if jingle { &mut station.jingles } else { &mut station.songs };
    let mut indices = track_indices(numbers, tracks.len())?;
    indices.sort_unstable();
    indices.dedup();
    for index in indices.into_iter().rev() {
        println!("  - {}", tracks.remove(index).label());
    }
    save(folder, &library)
}

fn tag(folder: &Path, key: &str, number: &str, jingle: bool, arguments: &Arguments) -> Result<(), String> {
    let mut library = load(folder)?;
    let index = find(&library, key)?;
    let station = &mut library.stations[index];
    let tracks = if jingle { &mut station.jingles } else { &mut station.songs };
    let track_index = track_indices(&[number], tracks.len())?[0];
    let track = &mut tracks[track_index];
    if let Some(title) = arguments.value("--title") {
        track.title = title.to_string();
    }
    if let Some(artist) = arguments.value("--artist") {
        track.artist = artist.to_string();
    }
    println!("  {}", track.label());
    save(folder, &library)
}

fn set(folder: &Path, key: &str, arguments: &Arguments) -> Result<(), String> {
    let mut library = load(folder)?;
    let index = find(&library, key)?;
    if let Some(name) = arguments.value("--name")
        && library.stations.iter().enumerate().any(|(other, station)| other != index && station.name.eq_ignore_ascii_case(name))
    {
        return Err(format!("there is a station '{name}' already"));
    }
    let color = color_option(arguments)?;
    let station = &mut library.stations[index];
    if let Some(name) = arguments.value("--name") {
        station.name = name.to_string();
    }
    if let Some(color) = color {
        station.color = color;
    }
    if let Some(genre) = arguments.value("--genre") {
        station.genre = genre.to_string();
    }
    if let Some(share) = arguments.value("--jingles") {
        // a share (0.4) or a percentage (40%)
        let value = match share.strip_suffix('%') {
            Some(percent) => percent.trim().parse::<f32>().map(|percent| percent / PERCENT),
            None => share.parse::<f32>(),
        };
        station.jingle_share = value.ok().filter(|value| (0.0..=1.0).contains(value)).ok_or_else(|| format!("'{share}' is not a share from 0 to 1 (or 0% to 100%)"))?;
    }
    if let Some(shuffle) = arguments.value("--shuffle") {
        station.shuffle = match shuffle.to_lowercase().as_str() {
            "yes" | "on" | "true" => true,
            "no" | "off" | "false" => false,
            _ => return Err(format!("--shuffle takes yes or no, not '{shuffle}'")),
        };
    }
    save(folder, &library)
}

fn move_station(folder: &Path, key: &str, position: &str) -> Result<(), String> {
    let mut library = load(folder)?;
    let index = find(&library, key)?;
    let count = library.stations.len();
    let position = position.parse::<usize>().ok().filter(|position| (1..=count).contains(position)).ok_or_else(|| format!("the position goes from 1 to {count}"))?;
    let station = library.stations.remove(index);
    library.stations.insert(position - 1, station);
    save(folder, &library)
}

fn delete(folder: &Path, key: &str) -> Result<(), String> {
    let mut library = load(folder)?;
    let station = library.stations.remove(find(&library, key)?);
    println!("Deleted {} (its music files are where they were)", station.name);
    save(folder, &library)
}

fn scan(folder: &Path) -> Result<(), String> {
    let mut library = load(folder)?;
    for station in &mut library.stations {
        println!("{}:", station.name);
        for tracks in [&mut station.songs, &mut station.jingles] {
            tracks.retain_mut(|track| {
                let path = track.path(folder);
                match probe::track(&path, track.file.clone()) {
                    Ok(measured) => {
                        // the length again; the names only where there were none
                        track.seconds = measured.seconds;
                        if track.title.is_empty() && track.artist.is_empty() {
                            (track.title, track.artist) = (measured.title, measured.artist);
                        }
                        true
                    }
                    Err(error) => {
                        println!("  - {}: {error}", track.file);
                        false
                    }
                }
            });
        }
    }
    save(folder, &library)
}
