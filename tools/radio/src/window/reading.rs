//! What dropped music does, by where it lands, and taking in what the worker read. Music
//! dropped on a station goes into it; on the songs or the jingles, into that list of the chosen
//! station; anywhere else, folders make stations (see `files::station_groups`).

use super::dragging::Spot;
use super::drop::Dropped;
use super::worker::{Job, Outcome, Task};
use super::App;
use crate::files::{self, Group};
use crate::library::Station;
use crate::stations::{count, has_file, named, next_color};
use std::path::{Path, PathBuf};

/// What the worker has done since it was last idle, told in one line when it is done.
#[derive(Default)]
pub struct Batch {
    songs: usize,
    jingles: usize,
    /// files the station had already
    already: usize,
    /// files that could not be read in
    skipped: usize,
    /// tasks dropped by Stop
    stopped: usize,
    /// tracks measured again, and those of them missing
    checked: usize,
    missing: usize,
}

/// The formats, for when there is no music in what was dropped.
const FORMATS: &str = "MP3, FLAC, Ogg Vorbis, WAV or AAC";

impl App {
    pub(super) fn dropped(&mut self, dropped: Dropped) {
        self.commit_editing();
        // the station it goes into, and whether all of it as jingles
        let into = match self.spot_at(dropped.position) {
            Spot::Card(id) => Some((id, false)),
            Spot::List(jingle) => self.selected.map(|id| (id, jingle)),
            Spot::Editor => self.selected.map(|id| (id, false)),
            Spot::Stations | Spot::Elsewhere => None,
        };
        match into {
            Some((id, all_jingles)) => self.read_into(id, &dropped.paths, all_jingles),
            None => self.make_stations(&dropped.paths),
        }
    }

    /// Reads the music at `paths` into a station: as songs (with the jingles in jingle
    /// folders), or all of it as jingles.
    fn read_into(&mut self, id: u64, paths: &[PathBuf], all_jingles: bool) {
        let mut music = Group { name: String::new(), songs: Vec::new(), jingles: Vec::new() };
        for path in paths {
            if all_jingles {
                music.jingles.extend(files::music_files(path, false));
            } else {
                let group = files::station_music(path);
                music.songs.extend(group.songs);
                music.jingles.extend(group.jingles);
            }
        }
        if music.is_empty() {
            self.error(format!("No music in what was dropped (the game plays {FORMATS} files)"));
            return;
        }
        self.select(id);
        let files = self.queue(id, music);
        let name = self.index_of(id).map_or(String::new(), |index| self.library.stations[index].name.clone());
        self.note(format!("Reading {} into {name}…", count(files, "file")));
    }

    /// Makes stations of the folders at `paths` (music files dropped loose make one, named
    /// after their folder), or adds to the stations of the same names.
    fn make_stations(&mut self, paths: &[PathBuf]) {
        let mut groups = Vec::new();
        let mut loose = Vec::new();
        for path in paths {
            if path.is_dir() {
                groups.extend(files::station_groups(path));
            } else if files::is_music(path) {
                loose.push(path.clone());
            }
        }
        if let Some(first) = loose.first() {
            let name = first.parent().map_or_else(|| "New station".to_string(), files::own_name);
            groups.push(Group { name, songs: loose, jingles: Vec::new() });
        }
        if groups.is_empty() {
            self.error(format!("No music in what was dropped (the game plays {FORMATS} files)"));
            return;
        }
        let (station_count, mut file_count) = (groups.len(), 0);
        for (number, group) in groups.into_iter().enumerate() {
            let id = match named(&self.library, &group.name) {
                Some(index) => self.ids[index],
                None => {
                    let color = next_color(&self.library);
                    self.push_station(Station { name: group.name.clone(), color, ..Station::default() })
                }
            };
            if number == 0 {
                self.select(id);
            }
            file_count += self.queue(id, group);
        }
        self.note(format!("Reading {} into {}…", count(file_count, "file"), count(station_count, "station")));
    }

    /// Sends the group's songs and jingles to the worker for the station; gives their number.
    fn queue(&mut self, id: u64, group: Group) -> usize {
        let Some(index) = self.index_of(id) else { return 0 };
        let station_name = self.library.stations[index].name.clone();
        let files = group.songs.len() + group.jingles.len();
        let tasks = group.songs.into_iter().map(|path| (path, false)).chain(group.jingles.into_iter().map(|path| (path, true)));
        for (path, jingle) in tasks {
            self.worker.send(Task { station: id, station_name: station_name.clone(), path, jingle, job: Job::Add { copy: self.copy } });
        }
        files
    }

    /// Measures every track again, finding those that are gone.
    pub(super) fn check_files(&mut self) {
        let mut tasks = Vec::new();
        for (station, id) in self.library.stations.iter().zip(&self.ids) {
            for (tracks, jingle) in [(&station.songs, false), (&station.jingles, true)] {
                for track in tracks {
                    let path = track.path(&self.folder);
                    tasks.push(Task { station: *id, station_name: station.name.clone(), path, jingle, job: Job::Recheck { file: track.file.clone() } });
                }
            }
        }
        if tasks.is_empty() {
            self.note("There are no files to check yet".to_string());
            return;
        }
        self.note(format!("Checking {}…", count(tasks.len(), "file")));
        for task in tasks {
            self.worker.send(task);
        }
    }

    /// Takes what the worker has read, and sums it up when it is done.
    pub(super) fn take_outcomes(&mut self) {
        let outcomes = self.worker.receive();
        if outcomes.is_empty() {
            return;
        }
        for outcome in outcomes {
            self.take_outcome(outcome);
        }
        if !self.worker.busy() {
            self.sum_up();
        }
    }

    fn take_outcome(&mut self, outcome: Outcome) {
        let Outcome { task, result } = outcome;
        self.reading = file_name(&task.path);
        let Some(result) = result else {
            self.batch.stopped += 1;
            return;
        };
        let Some(index) = self.index_of(task.station) else { return };
        match (task.job, result) {
            (Job::Add { .. }, Ok(track)) => {
                let station = &mut self.library.stations[index];
                if has_file(station, &track.file) {
                    self.batch.already += 1;
                    return;
                }
                self.missing.remove(&track.file);
                if task.jingle {
                    self.batch.jingles += 1;
                    station.jingles.push(track);
                } else {
                    self.batch.songs += 1;
                    station.songs.push(track);
                }
                self.changed();
            }
            (Job::Add { .. }, Err(error)) => {
                self.batch.skipped += 1;
                self.error(format!("Skipped {}: {error}", task.path.display()));
            }
            (Job::Recheck { file }, result) => {
                self.batch.checked += 1;
                let station = &mut self.library.stations[index];
                let tracks = if task.jingle { &mut station.jingles } else { &mut station.songs };
                let Some(track) = tracks.iter_mut().find(|track| track.file == file) else { return };
                match result {
                    Ok(measured) => {
                        track.seconds = measured.seconds;
                        if track.title.is_empty() && track.artist.is_empty() {
                            (track.title, track.artist) = (measured.title, measured.artist);
                        }
                        self.missing.remove(&file);
                        self.changed();
                    }
                    Err(error) => {
                        self.batch.missing += 1;
                        self.missing.insert(file.clone());
                        self.error(format!("{file}: {error}"));
                    }
                }
            }
        }
    }

    /// One line on what the worker did.
    fn sum_up(&mut self) {
        let batch = std::mem::take(&mut self.batch);
        let mut parts = Vec::new();
        if batch.songs + batch.jingles + batch.already + batch.skipped > 0 {
            let added: Vec<String> = [(batch.songs, "song"), (batch.jingles, "jingle")].iter().filter(|(number, _)| *number > 0).map(|(number, thing)| count(*number, thing)).collect();
            let mut line = if added.is_empty() { "Nothing new read in".to_string() } else { format!("Read in {}", added.join(" and ")) };
            if batch.already > 0 {
                line += &format!(", {} there already", count(batch.already, "file"));
            }
            if batch.skipped > 0 {
                line += &format!(", {} skipped (click for the log)", count(batch.skipped, "file"));
            }
            parts.push(line);
        }
        if batch.checked > 0 {
            parts.push(match batch.missing {
                0 => format!("Checked {}: all there", count(batch.checked, "file")),
                missing => format!("Checked {}: {missing} missing or unreadable (click for the log)", count(batch.checked, "file")),
            });
        }
        if batch.stopped > 0 {
            parts.push(format!("stopped before {}", count(batch.stopped, "file")));
        }
        if !parts.is_empty() {
            self.add_log(parts.join("; "), batch.skipped + batch.missing > 0);
        }
    }

    /// Takes the station's missing tracks off it.
    pub(super) fn remove_missing(&mut self, index: usize) {
        self.editing = None;
        let missing = &self.missing;
        let station = &mut self.library.stations[index];
        let before = station.songs.len() + station.jingles.len();
        station.songs.retain(|track| !missing.contains(&track.file));
        station.jingles.retain(|track| !missing.contains(&track.file));
        let removed = before - station.songs.len() - station.jingles.len();
        let name = station.name.clone();
        self.note(format!("Took {} off {name}", count(removed, "missing file")));
        self.changed();
    }
}

fn file_name(path: &Path) -> String {
    path.file_name().map_or_else(|| path.display().to_string(), |name| name.to_string_lossy().into_owned())
}
