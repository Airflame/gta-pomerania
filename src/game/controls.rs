//! The keys and the mouse (besides driving and flying, see `vehicles`, and walking, see
//! `on_foot`): the map, the help, the camera, the time of day, the season and the weather,
//! teleports, spawning and the radio.

use super::camera::{MAX_PITCH, MIN_PITCH, ON_FOOT_MAX_PITCH, ON_FOOT_MIN_PITCH};
use super::Game;
use crate::environment::daynight::{self, HOURS_PER_DAY, MINUTES_PER_HOUR};
use crate::geometry::lerp_angle;
use crate::scenery::mielno;
use crate::ui::menu::Fleet;
use macroquad::prelude::*;
use std::f32::consts::TAU;

/// Arrow keys or WASD held down.
#[derive(Clone, Copy)]
pub(super) struct Arrows {
    pub left: bool,
    pub right: bool,
    pub up: bool,
    pub down: bool,
}

impl Arrows {
    pub fn read() -> Arrows {
        Arrows {
            left: is_key_down(KeyCode::A) || is_key_down(KeyCode::Left),
            right: is_key_down(KeyCode::D) || is_key_down(KeyCode::Right),
            up: is_key_down(KeyCode::W) || is_key_down(KeyCode::Up),
            down: is_key_down(KeyCode::S) || is_key_down(KeyCode::Down),
        }
    }

    /// Right (+1), left (-1) or neither.
    pub fn sideways(self) -> f32 {
        (self.right as i32 - self.left as i32) as f32
    }

    /// Up (+1), down (-1) or neither.
    pub fn forwards(self) -> f32 {
        (self.up as i32 - self.down as i32) as f32
    }
}

/// Shown when the player tunes the radio and there are no stations.
const NO_STATIONS: &str = "No radio stations yet: set them up with tools/radio";

/// The number keys jump to the landmarks, in this order.
const TELEPORT_KEYS: [KeyCode; 10] = [KeyCode::Key1, KeyCode::Key2, KeyCode::Key3, KeyCode::Key4, KeyCode::Key5, KeyCode::Key6, KeyCode::Key7, KeyCode::Key8, KeyCode::Key9, KeyCode::Key0];
/// The welcome to Mielno is shown when the resort's zone reaches this, and again after it has
/// dropped below this.
const RESORT_ARRIVAL: f32 = 0.6;
const RESORT_DEPARTURE: f32 = 0.3;
/// Each notch of the mouse wheel zooms the map by this factor, within these limits.
const MAP_ZOOM_STEP: f32 = 1.2;
const MIN_MAP_ZOOM: f32 = 0.8;
const MAX_MAP_ZOOM: f32 = 48.0;
/// Each notch of the mouse wheel moves the camera this factor nearer, within these limits.
const CAMERA_ZOOM_STEP: f32 = 0.88;
const MIN_CAMERA_ZOOM: f32 = 0.4;
const MAX_CAMERA_ZOOM: f32 = 4.0;
/// Moving the caught mouse turns by this many radians per pixel (times the mouse sensitivity of
/// the settings): the player and the view up and down on foot, the camera round a vehicle.
const LOOK_PER_PIXEL: f32 = 0.0012;
/// The camera swings back behind the player at this rate (1/s): on foot when the middle button
/// is let go, in a vehicle once the mouse has stood still this long (s).
const ORBIT_RETURN_RATE: f32 = 1.5;
const ORBIT_RETURN_DELAY: f32 = 1.5;

impl Game {
    /// Map (and R on it: the railway map), help, camera mode, getting in and out, weather,
    /// season, teleports.
    pub(super) fn handle_toggles(&mut self) {
        if is_key_pressed(KeyCode::M) {
            self.show_map = !self.show_map;
            self.railway_map = false;
            self.map_pan = Vec2::ZERO;
        }
        if self.show_map && is_key_pressed(KeyCode::R) {
            self.railway_map = !self.railway_map;
        }
        if is_key_pressed(KeyCode::H) || is_key_pressed(KeyCode::F1) {
            self.show_help = !self.show_help;
        }
        if is_key_pressed(KeyCode::V) || is_key_pressed(KeyCode::C) {
            self.camera.mode = self.camera.mode.next();
        }
        if is_key_pressed(KeyCode::F) || is_key_pressed(KeyCode::Enter) {
            self.get_in_or_out();
        }
        if is_key_pressed(KeyCode::K) {
            self.settings.step_weather(1, true);
            self.settings.save();
            self.show_message(match self.settings.weather {
                Some(weather) => format!("Weather: {} (K: next)", weather.name().to_lowercase()),
                None => "The weather changes by itself (K: next)".to_string(),
            });
        }
        if is_key_pressed(KeyCode::L) {
            self.settings.step_season(1, true);
            self.settings.save();
            self.show_message(match self.settings.season {
                Some(season) => format!("Season: {} (L: next)", season.name().to_lowercase()),
                None => format!("The year runs on: {}, {} (L: next)", self.calendar.season().name().to_lowercase(), self.calendar.date_text()),
            });
        }
        for (landmark, key) in TELEPORT_KEYS.iter().enumerate() {
            if is_key_pressed(*key) {
                self.teleport(landmark);
            }
        }
        // in a vehicle: , and . tune the radio back and on
        let radio_step = is_key_pressed(KeyCode::Period) as i32 - is_key_pressed(KeyCode::Comma) as i32;
        if radio_step != 0 && (self.player_index().is_some() || self.riding.is_some()) {
            self.tune_radio(radio_step);
        }
    }

    /// Tunes the radio `step` stations on (or back), through "off", and keeps the choice.
    fn tune_radio(&mut self, step: i32) {
        if self.radio.is_empty() {
            self.show_message(NO_STATIONS);
            return;
        }
        let station = self.radio.step(step).map(str::to_string);
        self.settings.radio_off = station.is_none();
        match station {
            Some(name) => self.settings.radio_station = name,
            None => self.show_message("Radio off"),
        }
        self.settings.save();
    }

    /// Time of day (P: pause, hold T: fast-forward, also while paused), and the seasons and the
    /// weather with it.
    pub(super) fn advance_clock(&mut self, dt: f32) {
        if is_key_pressed(KeyCode::P) {
            self.time_paused = !self.time_paused;
            self.show_message(if self.time_paused { "Time paused (P to resume)" } else { "Time resumed" });
        }
        let rate = daynight::MINUTES_PER_SECOND
            * if is_key_down(KeyCode::T) {
                daynight::FAST_FORWARD
            } else if self.time_paused {
                0.0
            } else {
                1.0
            };
        let minutes = dt * rate;
        self.time_of_day = (self.time_of_day + minutes / MINUTES_PER_HOUR).rem_euclid(HOURS_PER_DAY);
        // the seasons and the weather go with the clock (lightning and falling rain with real time)
        self.calendar.advance(minutes / MINUTES_PER_HOUR);
        self.weather.update(minutes, dt, &self.calendar, self.time_of_day);
    }

    /// Applies season and weather settings changed in the menu or with L and K.
    pub(super) fn apply_settings(&mut self) {
        let (season, weather) = (self.settings.season, self.settings.weather);
        if season != self.applied_settings.0 {
            self.calendar.hold(season);
            // a jump to another season brings its ground with it (snow, frozen lakes)
            if season.is_some() {
                self.weather.settle_ground(&self.calendar, self.time_of_day);
            }
        }
        if weather != self.applied_settings.1 {
            self.weather.hold(weather);
        }
        self.applied_settings = (season, weather);
    }

    /// A message when the player arrives in the resort.
    pub(super) fn greet_resort(&mut self) {
        let resort = mielno::zone(self.player_pose().0);
        if resort > RESORT_ARRIVAL && !self.in_resort {
            self.in_resort = true;
            self.show_message("Witamy w Mielnie! Między dwoma wodami");
        } else if resort < RESORT_DEPARTURE {
            self.in_resort = false;
        }
    }

    /// A message when the player walks into a mall.
    pub(super) fn greet_mall(&mut self) {
        let mall = self.interior().map(|interior| (interior.name, interior.greeting));
        if let Some((name, greeting)) = mall
            && self.in_mall != Some(name)
        {
            self.show_message(greeting);
        }
        self.in_mall = mall.map(|(name, _)| name);
    }

    /// R: back to the road (not on the map, where it shows the railway), N: the car menu, J: the
    /// aircraft menu.
    pub(super) fn handle_spawn_keys(&mut self) {
        if !self.show_map
            && is_key_pressed(KeyCode::R)
            && let Some(index) = self.player_index()
            && self.reset_to_road(index)
        {
            self.show_message("Vehicle reset to the nearest road");
        }
        if is_key_pressed(KeyCode::N) {
            self.menu.open_spawn(Fleet::Cars);
        }
        if is_key_pressed(KeyCode::J) {
            self.menu.open_spawn(Fleet::Aircraft);
        }
    }

    /// Mouse: on foot it turns the player and looks up and down (held middle button: looks around
    /// them); in a vehicle it turns the camera round it and up and down, and the camera swings
    /// back behind it when the mouse stands still; the wheel sets the camera's distance. On the
    /// map it pans and zooms.
    pub(super) fn handle_mouse(&mut self, dt: f32) {
        let mouse = Vec2::from(mouse_position());
        let moved = mouse - self.last_mouse;
        self.last_mouse = mouse;
        let wheel = mouse_wheel().1;
        if self.show_map {
            if wheel != 0.0 {
                self.map_zoom = (self.map_zoom * if wheel > 0.0 { MAP_ZOOM_STEP } else { 1.0 / MAP_ZOOM_STEP }).clamp(MIN_MAP_ZOOM, MAX_MAP_ZOOM);
            }
            if is_mouse_button_down(MouseButton::Left) {
                self.map_pan -= moved / self.hud.map.full_map_scale(self.map_zoom);
            }
        } else {
            if wheel != 0.0 {
                self.camera.zoom = (self.camera.zoom * if wheel > 0.0 { CAMERA_ZOOM_STEP } else { 1.0 / CAMERA_ZOOM_STEP }).clamp(MIN_CAMERA_ZOOM, MAX_CAMERA_ZOOM);
            }
            let turn = moved * LOOK_PER_PIXEL * self.settings.mouse_sensitivity;
            if let Some(person) = self.on_foot.as_mut() {
                let free_look = is_mouse_button_down(MouseButton::Middle);
                if free_look {
                    self.camera.orbit += turn.x;
                } else {
                    if self.pointer.caught {
                        person.heading = (person.heading + turn.x).rem_euclid(TAU);
                    }
                    self.camera.orbit = lerp_angle(self.camera.orbit, 0.0, (ORBIT_RETURN_RATE * dt).min(1.0));
                }
                if free_look || self.pointer.caught {
                    self.camera.pitch = (self.camera.pitch + turn.y).clamp(ON_FOOT_MIN_PITCH, ON_FOOT_MAX_PITCH);
                }
            } else if self.pointer.caught && moved != Vec2::ZERO {
                self.camera.orbit = (self.camera.orbit + turn.x).rem_euclid(TAU);
                self.camera.pitch = (self.camera.pitch + turn.y).clamp(MIN_PITCH, MAX_PITCH);
                self.camera.mouse_still = 0.0;
            } else {
                self.camera.mouse_still += dt;
                if self.camera.mouse_still > ORBIT_RETURN_DELAY {
                    self.camera.orbit = lerp_angle(self.camera.orbit, 0.0, (ORBIT_RETURN_RATE * dt).min(1.0));
                }
            }
        }
    }
}
