//! Saving the game and loading it again: what of the game is kept (`SavedGame`), taking it from the
//! running game, and putting it back. The traffic and the people walking about are not kept: the
//! streets fill again around the player, as at the start.
//!
//! The map may have been updated since a game was saved. So what is saved is found again by where
//! it is in the world, not by its number; and the trains, which fit only the tracks they ran on,
//! are put back only if those are still the same.

use super::camera::{Camera, CameraMode};
use super::on_foot::OnFoot;
use super::trains::Passenger;
use super::{Game, Inside};
use crate::environment::daynight;
use crate::environment::season::{Calendar, Season};
use crate::environment::weather::{Weather, WeatherKind};
use crate::saves::{self, Summary};
use crate::vehicle::train::Trains;
use crate::vehicle::Vehicle;
use crate::water::Waves;
use macroquad::prelude::*;
use serde::{Deserialize, Serialize};

/// The door a player was inside of is looked for this near where it was, m.
const DOOR_TOLERANCE: f32 = 5.0;

/// Everything kept of a game.
#[derive(Serialize, Deserialize)]
pub(super) struct SavedGame {
    time_of_day: f32,
    time_paused: bool,
    calendar: Calendar,
    weather: Weather,
    /// the season and the weather held in the settings (`None`: they change by themselves)
    held_season: Option<Season>,
    held_weather: Option<WeatherKind>,
    /// the player's vehicle and the parked ones
    vehicles: Vec<Vehicle>,
    player: SavedPlayer,
    camera: SavedCamera,
    trains: SavedTrains,
    /// the player has been welcomed to Mielno
    in_resort: bool,
    /// the marker on the map (games saved before there was one have none)
    #[serde(default)]
    marker: Option<Vec2>,
}

/// Where the player is.
#[derive(Serialize, Deserialize)]
enum SavedPlayer {
    /// in the vehicle marked as theirs
    InVehicle,
    OnFoot(SavedPerson),
    /// in a location (`person` in its own coordinates), which they entered by the door that
    /// stands here in the world
    Inside { door: Vec2, person: SavedPerson },
    /// on this train; `beside` is where they are in the world, on foot if the train is not
    /// put back
    Aboard { train: usize, passenger: Passenger, beside: SavedPerson },
}

#[derive(Clone, Copy, Serialize, Deserialize)]
struct SavedPerson {
    position: Vec2,
    y: f32,
    heading: f32,
}

#[derive(Serialize, Deserialize)]
struct SavedCamera {
    mode: CameraMode,
    pitch: f32,
    zoom: f32,
}

#[derive(Serialize, Deserialize)]
struct SavedTrains {
    /// the railway they run on (see `Railway::fingerprint`)
    railway: u64,
    trains: Trains,
}

impl SavedPerson {
    fn on_foot(self) -> OnFoot {
        OnFoot::new(self.position, self.y, self.heading)
    }
}

impl SavedGame {
    /// Is the player where the file says they are? (Not in one changed by hand, perhaps.)
    fn is_consistent(&self) -> bool {
        let driven = self.vehicles.iter().filter(|vehicle| vehicle.is_player).count();
        let flights_match = self.vehicles.iter().all(|vehicle| vehicle.flight.is_some() == vehicle.kind.flies());
        flights_match && driven == matches!(self.player, SavedPlayer::InVehicle) as usize
    }
}

impl Game {
    /// Saves the game to `slot`.
    pub(super) fn save_game(&mut self, slot: usize) -> Result<(), String> {
        let (point, _) = self.player_pose();
        let summary = Summary {
            place: self.place_names(point).0,
            date: self.calendar.date_text(),
            clock: daynight::clock_text(self.time_of_day),
            saved_at: saves::now(),
        };
        self.saves.write(slot, &summary, &self.saved_game())?;
        self.show_message(format!("Game saved in slot {}", slot + 1));
        Ok(())
    }

    /// Goes on with the game saved in `slot`. When it cannot be read, nothing changes.
    pub(super) fn load_game(&mut self, slot: usize) -> Result<(), String> {
        let saved: SavedGame = self.saves.read(slot)?;
        if !saved.is_consistent() {
            return Err(format!("The game in slot {} is damaged", slot + 1));
        }
        self.restore(saved);
        self.show_message("Game loaded");
        Ok(())
    }

    /// Loads the game in `slot`, picked in a menu, which closes; or stays open and says why it
    /// could not be. Returns whether it was loaded.
    pub(super) fn load_from_menu(&mut self, slot: usize) -> bool {
        let result = self.load_game(slot);
        self.finish_with_slot(slot, result)
    }

    /// Closes the menu after `slot` was saved to or loaded from, or says there why it was not.
    /// Returns whether it was.
    pub(super) fn finish_with_slot(&mut self, slot: usize, result: Result<(), String>) -> bool {
        match &result {
            Ok(()) => self.menu.finish(Some(slot)),
            Err(error) => {
                eprintln!("Slot {}: {error}", slot + 1);
                self.menu.fail(error);
            }
        }
        // (no camera jump from the mouse having moved over the menu)
        self.last_mouse = Vec2::from(mouse_position());
        result.is_ok()
    }

    /// The game as it is now.
    fn saved_game(&self) -> SavedGame {
        let (position, heading) = self.player_pose();
        let player = if let Some(train) = self.riding {
            SavedPlayer::Aboard { train, passenger: self.passenger.clone(), beside: SavedPerson { position, y: self.player_height(), heading } }
        } else if let Some(person) = &self.on_foot {
            let saved = SavedPerson { position: person.position, y: person.y, heading: person.heading };
            match self.entry_door() {
                Some(door) => SavedPlayer::Inside { door: door.outside.centre, person: saved },
                None => SavedPlayer::OnFoot(saved),
            }
        } else {
            SavedPlayer::InVehicle
        };
        SavedGame {
            time_of_day: self.time_of_day,
            time_paused: self.time_paused,
            calendar: self.calendar,
            weather: self.weather.clone(),
            held_season: self.settings.season,
            held_weather: self.settings.weather,
            vehicles: self.vehicles.iter().filter(|vehicle| vehicle.traffic.is_none()).cloned().collect(),
            player,
            camera: SavedCamera { mode: self.camera.mode, pitch: self.camera.pitch, zoom: self.camera.zoom },
            trains: SavedTrains { railway: self.world.railway.fingerprint(), trains: self.trains.trains.clone() },
            in_resort: self.in_resort,
            marker: self.marker,
        }
    }

    /// Puts a saved game in the place of the running one.
    fn restore(&mut self, saved: SavedGame) {
        self.time_of_day = saved.time_of_day;
        self.time_paused = saved.time_paused;
        self.calendar = saved.calendar;
        self.waves = Waves::for_wind(saved.weather.wind.length());
        self.weather = saved.weather;
        // (applied already: the calendar and the weather are as they were)
        self.applied_settings = (saved.held_season, saved.held_weather);
        if (self.settings.season, self.settings.weather) != self.applied_settings {
            (self.settings.season, self.settings.weather) = self.applied_settings;
            self.settings.save();
        }
        self.in_resort = saved.in_resort;
        self.marker = saved.marker;

        self.vehicles = saved.vehicles;
        self.traffic.refill();
        self.pedestrians.refill();

        let SavedTrains { railway, trains } = saved.trains;
        let trains_fit = railway == self.world.railway.fingerprint() && trains.trains.len() == self.trains.trains.trains.len();
        self.forget_train();
        if trains_fit {
            self.trains.put_back(trains, &self.world.railway);
        }

        self.on_foot = None;
        self.inside = None;
        // (before the player: boarding a train sees to the camera)
        self.camera = Camera::new(saved.camera.mode, Some(saved.camera.pitch), saved.camera.zoom);
        match saved.player {
            SavedPlayer::InVehicle => {}
            SavedPlayer::OnFoot(person) => self.on_foot = Some(person.on_foot()),
            SavedPlayer::Inside { door, person } => self.put_inside(door, person),
            SavedPlayer::Aboard { train, passenger, beside } => {
                if !(trains_fit && self.put_aboard(train, passenger)) {
                    let y = self.world.surface_height(beside.position, beside.y);
                    self.on_foot = Some(SavedPerson { y, ..beside }.on_foot());
                    self.camera.mode = CameraMode::Chase;
                }
            }
        }
        self.pose_trains();

        self.show_map = false;
        self.show_help = false;
        self.map_pan = Vec2::ZERO;
        self.place_camera();
    }

    /// Puts the player into the location behind the door that stands at `door` in the world, or
    /// in front of where it was if it has gone.
    fn put_inside(&mut self, door: Vec2, person: SavedPerson) {
        let locations = self.world.locations.list.iter().enumerate();
        let doors = locations.flat_map(|(location, site)| site.doors.iter().enumerate().map(move |(index, through)| (Inside { location, door: index }, through.distance(door))));
        let nearest = doors.min_by(|(_, distance_a), (_, distance_b)| distance_a.total_cmp(distance_b)).filter(|(_, distance)| *distance < DOOR_TOLERANCE);
        let Some((inside, _)) = nearest else {
            let y = self.world.surface_height(door, crate::terrain::height(door));
            self.on_foot = Some(OnFoot::new(door, y, person.heading));
            return;
        };
        let interior = &self.world.locations.load(&self.renderer, inside.location).interior;
        let y = interior.surface_height(person.position, person.y);
        self.on_foot = Some(SavedPerson { y, ..person }.on_foot());
        self.inside = Some(inside);
    }
}
