//! The radio, heard in any vehicle: stations the player sets up with their own music
//! (`tools/radio`, see docs/radio.md). Each station broadcasts all the time, whether anyone
//! listens or not, so tuning in lands in the middle of a song, as in GTA; its name and the song
//! come up on the HUD.
//!
//! - `library`: the stations and their music, as the tool writes them (it compiles the file too)
//! - `schedule`: what a station plays at any moment
//! - `player`: the sound output, on a thread of its own

pub mod library;
mod player;
mod schedule;

use library::{Library, Station};
use player::{Player, Request};
use schedule::{Kind, Slot};
use std::path::{Path, PathBuf};
use std::time::Instant;

/// The station's name and what it plays stay on the HUD this long after tuning in or a new
/// song, fading over the last of it, s.
const BANNER_SECONDS: f32 = 5.0;
const BANNER_FADE_SECONDS: f32 = 1.0;

/// A station on the air: its seed (its order of songs) and where its clock was when the game
/// started, s.
struct OnAir {
    station: Station,
    seed: u64,
    clock_start: f64,
}

/// What the HUD shows of the radio: the station's name in its colour, and the song (or the
/// station's genre during a jingle), at `alpha` (0..1).
pub struct Banner<'a> {
    pub station: &'a str,
    pub color: [u8; 3],
    pub line: String,
    pub alpha: f32,
}

pub struct Radio {
    /// where the library is (the tracks' paths start there)
    folder: PathBuf,
    stations: Vec<OnAir>,
    /// the station tuned to (None: the radio is off)
    tuned: Option<usize>,
    /// the sound output (None: silent, as in screenshots or without an audio device; the
    /// stations go on all the same)
    player: Option<Player>,
    started: Instant,
    /// the station and the slot of it that is playing
    playing: Option<(usize, Slot)>,
    /// the station was changed by the player (the next song comes under static)
    retuned: bool,
    /// the volume last sent to the player
    volume: f32,
    /// how long the banner stays on the HUD, s
    banner_left: f32,
    /// a message for the HUD (a file that could not be played)
    message: Option<String>,
}

/// A number that differs from run to run (the time).
fn run_seed() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |since| since.as_nanos() as u64)
}

/// A hash of a station's name (FNV-1a), so that each station gets its own order of songs.
fn name_hash(name: &str) -> u64 {
    name.bytes().fold(0xcbf2_9ce4_8422_2325, |hash, byte| (hash ^ byte as u64).wrapping_mul(0x0100_0000_01b3))
}

impl Radio {
    /// The radio with the library in `folder` (None: there is none), heard when `audible`.
    pub fn new(folder: Option<&Path>, audible: bool) -> Radio {
        let mut radio = Radio {
            folder: folder.map_or_else(PathBuf::new, Path::to_path_buf),
            stations: Vec::new(),
            tuned: None,
            player: None,
            started: Instant::now(),
            playing: None,
            retuned: false,
            volume: -1.0,
            banner_left: 0.0,
            message: None,
        };
        let Some(folder) = folder else { return radio };
        let library = match Library::load(folder) {
            Ok(library) => library,
            Err(error) => {
                eprintln!("Radio: {error}");
                return radio;
            }
        };
        let seed = run_seed();
        for mut station in library.stations {
            // files that have gone since the tool listed them are left out
            let mut missing = 0;
            for tracks in [&mut station.songs, &mut station.jingles] {
                let before = tracks.len();
                tracks.retain(|track| track.path(folder).is_file());
                missing += before - tracks.len();
            }
            if missing > 0 {
                eprintln!("Radio: {missing} files of {} are missing (tools/radio scan tidies the list)", station.name);
            }
            let length = schedule::songs_length(&station);
            if length <= 0.0 {
                eprintln!("Radio: {} has no songs to play", station.name);
                continue;
            }
            let station_seed = seed ^ name_hash(&station.name);
            // each station is somewhere in its first round when the game starts
            let clock_start = (station_seed >> 11) as f64 / (1u64 << 53) as f64 * length;
            radio.stations.push(OnAir { station, seed: station_seed, clock_start });
        }
        if audible && !radio.stations.is_empty() {
            radio.player = Player::start();
        }
        println!("Radio: {} stations", radio.stations.len());
        radio
    }

    pub fn is_empty(&self) -> bool {
        self.stations.is_empty()
    }

    /// Tunes to the station called `name` (the first one when there is none of that name), or
    /// switches the radio off.
    pub fn tune(&mut self, name: &str, off: bool) {
        self.tuned = if off || self.stations.is_empty() {
            None
        } else {
            Some(self.stations.iter().position(|on_air| on_air.station.name == name).unwrap_or(0))
        };
    }

    /// Tunes `step` stations on (or back, when negative), through "off" after the last one.
    /// Returns the station's name (None: off).
    pub fn step(&mut self, step: i32) -> Option<&str> {
        // (the stations, then off)
        let count = self.stations.len() as i32 + 1;
        let current = self.tuned.map_or(count - 1, |index| index as i32);
        let next = (current + step).rem_euclid(count) as usize;
        self.tuned = (next < self.stations.len()).then_some(next);
        self.retuned = true;
        self.banner_left = BANNER_SECONDS;
        self.tuned.map(|index| self.stations[index].station.name.as_str())
    }

    /// Plays the station tuned to while the player is `listening` (in a vehicle, the game going
    /// on), at `volume` (0..1); `dt`: the time since the last call, s.
    pub fn update(&mut self, listening: bool, volume: f32, dt: f32) {
        if volume != self.volume {
            self.send(Request::Volume(volume));
            self.volume = volume;
        }
        if let Some(failure) = self.player.as_ref().and_then(Player::failure) {
            self.message = Some(failure);
        }
        let time = self.started.elapsed().as_secs_f64();
        let wanted = match self.tuned.filter(|_| listening) {
            // the same slot until it ends (the schedule is asked only when it does)
            Some(index) => match self.playing {
                Some((playing, slot)) if playing == index && time + self.stations[index].clock_start < slot.end => Some((playing, slot)),
                _ => {
                    let on_air = &self.stations[index];
                    schedule::slot_at(&on_air.station, on_air.seed, time + on_air.clock_start).map(|slot| (index, slot))
                }
            },
            None => None,
        };
        if listening {
            self.banner_left = (self.banner_left - dt).max(0.0);
        }
        if wanted == self.playing {
            return;
        }
        match wanted {
            Some((index, slot)) => {
                let on_air = &self.stations[index];
                let track = match slot.kind {
                    Kind::Song => &on_air.station.songs[slot.index],
                    Kind::Jingle => &on_air.station.jingles[slot.index],
                };
                let continuing = self.playing.is_some_and(|(playing, _)| playing == index);
                let request = Request::Play { path: track.path(&self.folder), offset: time + on_air.clock_start - slot.start, fade: !continuing, tuning: self.retuned };
                self.send(request);
                if !continuing || slot.kind == Kind::Song {
                    self.banner_left = BANNER_SECONDS;
                }
            }
            None => self.send(Request::Stop),
        }
        self.playing = wanted;
        self.retuned = false;
    }

    /// Asks the sound output to do something (nothing when there is none).
    fn send(&self, request: Request) {
        if let Some(player) = &self.player {
            player.send(request);
        }
    }

    /// The station and what it plays, while they are shown on the HUD.
    pub fn banner(&self) -> Option<Banner<'_>> {
        let (index, slot) = self.playing?;
        if self.banner_left <= 0.0 {
            return None;
        }
        let station = &self.stations[index].station;
        let line = match slot.kind {
            Kind::Song => station.songs[slot.index].label(),
            Kind::Jingle => station.genre.clone(),
        };
        let color = station.rgb().or_else(|| library::parse_color(library::DEFAULT_COLOR)).unwrap_or([255, 255, 255]);
        Some(Banner { station: &station.name, color, line, alpha: (self.banner_left / BANNER_FADE_SECONDS).min(1.0) })
    }

    /// A message for the HUD, once.
    pub fn take_message(&mut self) -> Option<String> {
        self.message.take()
    }
}
