//! Player settings (render distance, mouse sensitivity, radio volume and station, season,
//! weather), kept in `settings.json` between runs.

use crate::environment::season::Season;
use crate::environment::weather::WeatherKind;
use serde::{Deserialize, Serialize};

const SETTINGS_FILE: &str = "settings.json";

/// Render distances the menu steps through: how far the scene reaches at street level, in metres
/// (from up high it reaches further, see `Game::draw_world`).
pub const RENDER_DISTANCES: [f32; 7] = [600.0, 800.0, 1100.0, 1600.0, 2400.0, 3200.0, 4500.0];
const DEFAULT_RENDER_DISTANCE: f32 = 1100.0;
/// Mouse sensitivity, a share of the usual: within these limits, at first this. The menu's slider
/// runs between the limits on a logarithmic scale (the usual is its middle), the arrow keys move
/// it by this share of its length, and the value is kept to this precision.
const MIN_MOUSE_SENSITIVITY: f32 = 0.25;
const MAX_MOUSE_SENSITIVITY: f32 = 4.0;
const DEFAULT_MOUSE_SENSITIVITY: f32 = 1.0;
const SENSITIVITY_STEP: f32 = 0.05;
const SENSITIVITY_PRECISION: f32 = 0.01;
/// The radio's volume (0..1): at first this; the menu's slider moves it by this much a step.
const DEFAULT_RADIO_VOLUME: f32 = 0.7;
const RADIO_VOLUME_STEP: f32 = 0.05;

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub render_distance: f32,
    /// how fast moving the mouse turns the camera (and the player on foot), a share of the usual
    /// (the files of older versions call it `mouse_look`)
    #[serde(alias = "mouse_look")]
    pub mouse_sensitivity: f32,
    /// a season held all the time; `None`: the year runs from today's date
    pub season: Option<Season>,
    /// a kind of weather held all the time; `None`: it changes by itself
    pub weather: Option<WeatherKind>,
    /// the radio's volume, 0..1
    pub radio_volume: f32,
    /// the radio station last tuned to, by name (empty: the first one), and whether the radio
    /// was switched off
    pub radio_station: String,
    pub radio_off: bool,
}

impl Default for Settings {
    fn default() -> Settings {
        Settings {
            render_distance: DEFAULT_RENDER_DISTANCE,
            mouse_sensitivity: DEFAULT_MOUSE_SENSITIVITY,
            season: None,
            weather: None,
            radio_volume: DEFAULT_RADIO_VOLUME,
            radio_station: String::new(),
            radio_off: false,
        }
    }
}

/// Index of the value in `choices` nearest to `value`.
fn nearest_index(choices: &[f32], value: f32) -> usize {
    let gap = |index: usize| (choices[index] - value).abs();
    (0..choices.len()).min_by(|&first, &second| gap(first).total_cmp(&gap(second))).unwrap_or(0)
}

/// The index `step` places on from `index` among `count` choices; past the ends it stops, or with
/// `wrap` goes round to the other end.
fn step_index(index: i32, step: i32, count: i32, wrap: bool) -> i32 {
    let index = index + step;
    if wrap { index.rem_euclid(count) } else { index.clamp(0, count - 1) }
}

/// The choice after `current` in `options` (`step` 1) or before it (-1), where `None` (auto) comes
/// first; past the ends it stops, or with `wrap` goes round to the other end.
fn step_option<T: Copy + PartialEq>(current: Option<T>, options: &[T], step: i32, wrap: bool) -> Option<T> {
    // (index 0 is auto)
    let index = current.and_then(|current| options.iter().position(|option| *option == current)).map_or(0, |index| index as i32 + 1);
    match step_index(index, step, options.len() as i32 + 1, wrap) {
        0 => None,
        index => Some(options[index as usize - 1]),
    }
}

impl Settings {
    /// The saved settings, or the defaults when there are none (or they cannot be read).
    pub fn load() -> Settings {
        let mut settings: Settings = std::fs::read_to_string(SETTINGS_FILE).ok().and_then(|text| serde_json::from_str(&text).ok()).unwrap_or_default();
        settings.render_distance = RENDER_DISTANCES[settings.distance_index()];
        let sensitivity = settings.mouse_sensitivity;
        settings.set_mouse_sensitivity(if sensitivity.is_finite() { sensitivity } else { DEFAULT_MOUSE_SENSITIVITY });
        let volume = settings.radio_volume;
        settings.set_radio_volume(if volume.is_finite() { volume } else { DEFAULT_RADIO_VOLUME });
        settings
    }

    pub fn save(&self) {
        let text = serde_json::to_string_pretty(self).expect("settings serialize");
        if let Err(error) = std::fs::write(SETTINGS_FILE, text) {
            eprintln!("Could not save {SETTINGS_FILE}: {error}");
        }
    }

    /// Index of the render distance nearest to the current one.
    fn distance_index(&self) -> usize {
        nearest_index(&RENDER_DISTANCES, self.render_distance)
    }

    /// The next (`step` 1) or previous (-1) render distance; past the ends it stops, or with
    /// `wrap` goes round to the other end.
    pub fn step_distance(&mut self, step: i32, wrap: bool) {
        let index = step_index(self.distance_index() as i32, step, RENDER_DISTANCES.len() as i32, wrap);
        self.render_distance = RENDER_DISTANCES[index as usize];
    }

    /// Sets the mouse sensitivity, kept within its limits and rounded to its precision.
    fn set_mouse_sensitivity(&mut self, sensitivity: f32) {
        let sensitivity = sensitivity.clamp(MIN_MOUSE_SENSITIVITY, MAX_MOUSE_SENSITIVITY);
        self.mouse_sensitivity = (sensitivity / SENSITIVITY_PRECISION).round() * SENSITIVITY_PRECISION;
    }

    /// Where the mouse sensitivity is along the menu's slider, from 0 (the least) to 1 (the most).
    pub fn sensitivity_slider(&self) -> f32 {
        ((self.mouse_sensitivity / MIN_MOUSE_SENSITIVITY).ln() / (MAX_MOUSE_SENSITIVITY / MIN_MOUSE_SENSITIVITY).ln()).clamp(0.0, 1.0)
    }

    /// Sets the mouse sensitivity from a place along the menu's slider (0..1).
    pub fn set_sensitivity_slider(&mut self, slider: f32) {
        self.set_mouse_sensitivity(MIN_MOUSE_SENSITIVITY * (MAX_MOUSE_SENSITIVITY / MIN_MOUSE_SENSITIVITY).powf(slider.clamp(0.0, 1.0)));
    }

    /// Moves the menu's mouse sensitivity slider `step` steps up (or down, when negative), from
    /// the step nearest to where it is.
    pub fn step_mouse_sensitivity(&mut self, step: i32) {
        let nearest = (self.sensitivity_slider() / SENSITIVITY_STEP).round();
        self.set_sensitivity_slider((nearest + step as f32) * SENSITIVITY_STEP);
    }

    /// Sets the radio's volume (kept within 0..1, rounded to the slider's steps); it is also
    /// where the menu's slider is.
    pub fn set_radio_volume(&mut self, volume: f32) {
        self.radio_volume = ((volume.clamp(0.0, 1.0) / RADIO_VOLUME_STEP).round() * RADIO_VOLUME_STEP).clamp(0.0, 1.0);
    }

    /// Moves the radio's volume `step` steps up (or down, when negative).
    pub fn step_radio_volume(&mut self, step: i32) {
        self.set_radio_volume(self.radio_volume + step as f32 * RADIO_VOLUME_STEP);
    }

    /// The next or previous season setting: Auto, Spring, Summer, Autumn, Winter.
    pub fn step_season(&mut self, step: i32, wrap: bool) {
        self.season = step_option(self.season, &Season::ALL, step, wrap);
    }

    /// The next or previous weather setting: Auto, Clear, Cloudy, Rain, Thunderstorm, Fog, Snow.
    pub fn step_weather(&mut self, step: i32, wrap: bool) {
        self.weather = step_option(self.weather, &WeatherKind::ALL, step, wrap);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn options_step_through_auto_and_back() {
        let mut settings = Settings::default();
        settings.step_weather(1, true);
        assert_eq!(settings.weather, Some(WeatherKind::Clear));
        settings.step_weather(-1, true);
        assert_eq!(settings.weather, None);
        settings.step_weather(-1, true);
        assert_eq!(settings.weather, Some(WeatherKind::Snow));
        settings.step_weather(1, false);
        assert_eq!(settings.weather, Some(WeatherKind::Snow));
        settings.step_season(-1, false);
        assert_eq!(settings.season, None);
        settings.step_season(2, false);
        assert_eq!(settings.season, Some(Season::Summer));
    }

    #[test]
    fn distances_step_and_stop() {
        let mut settings = Settings::default();
        settings.step_distance(1, false);
        assert_eq!(settings.render_distance, 1600.0);
        settings.step_distance(10, false);
        assert_eq!(settings.render_distance, 4500.0);
        settings.step_distance(1, true);
        assert_eq!(settings.render_distance, 600.0);
    }

    #[test]
    fn mouse_sensitivity_slides_and_stops_at_its_limits() {
        let mut settings = Settings::default();
        assert!((settings.sensitivity_slider() - 0.5).abs() < 1e-4);
        settings.step_mouse_sensitivity(1);
        assert!(settings.mouse_sensitivity > DEFAULT_MOUSE_SENSITIVITY);
        settings.step_mouse_sensitivity(-1);
        assert!((settings.mouse_sensitivity - DEFAULT_MOUSE_SENSITIVITY).abs() < 1e-4);
        settings.step_mouse_sensitivity(-100);
        assert!((settings.mouse_sensitivity - MIN_MOUSE_SENSITIVITY).abs() < 1e-4);
        settings.set_sensitivity_slider(2.0);
        assert!((settings.mouse_sensitivity - MAX_MOUSE_SENSITIVITY).abs() < 1e-4);
        settings.set_sensitivity_slider(0.75);
        assert!((settings.mouse_sensitivity - 2.0).abs() < 1e-4);
    }

    #[test]
    fn old_settings_files_still_load() {
        let settings: Settings = serde_json::from_str(r#"{ "render_distance": 1600.0 }"#).unwrap();
        assert_eq!((settings.render_distance, settings.season, settings.weather), (1600.0, None, None));
        assert_eq!(settings.mouse_sensitivity, DEFAULT_MOUSE_SENSITIVITY);
        let settings: Settings = serde_json::from_str(r#"{ "mouse_look": 1.6 }"#).unwrap();
        assert_eq!(settings.mouse_sensitivity, 1.6);
        let settings: Settings = serde_json::from_str(r#"{ "season": "winter", "weather": "storm" }"#).unwrap();
        assert_eq!((settings.season, settings.weather), (Some(Season::Winter), Some(WeatherKind::Storm)));
        assert_eq!((settings.radio_volume, settings.radio_station.as_str(), settings.radio_off), (DEFAULT_RADIO_VOLUME, "", false));
    }

    #[test]
    fn radio_volume_steps_and_stops() {
        let mut settings = Settings::default();
        settings.step_radio_volume(2);
        assert!((settings.radio_volume - 0.8).abs() < 1e-5);
        settings.step_radio_volume(100);
        assert_eq!(settings.radio_volume, 1.0);
        settings.set_radio_volume(-3.0);
        assert_eq!(settings.radio_volume, 0.0);
    }
}
