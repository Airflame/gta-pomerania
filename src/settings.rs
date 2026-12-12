//! Player settings (render distance, season, weather), kept in `settings.json` between runs.

use crate::environment::season::Season;
use crate::environment::weather::WeatherKind;
use serde::{Deserialize, Serialize};

const SETTINGS_FILE: &str = "settings.json";

/// Render distances the menu steps through: how far the scene reaches at street level, in metres
/// (from up high it reaches further, see `Game::draw_world`).
pub const RENDER_DISTANCES: [f32; 7] = [600.0, 800.0, 1100.0, 1600.0, 2400.0, 3200.0, 4500.0];
const DEFAULT_RENDER_DISTANCE: f32 = 1100.0;

#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub render_distance: f32,
    /// a season held all the time; `None`: the year runs from today's date
    pub season: Option<Season>,
    /// a kind of weather held all the time; `None`: it changes by itself
    pub weather: Option<WeatherKind>,
}

impl Default for Settings {
    fn default() -> Settings {
        Settings { render_distance: DEFAULT_RENDER_DISTANCE, season: None, weather: None }
    }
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
        let gap = |index: usize| (RENDER_DISTANCES[index] - self.render_distance).abs();
        (0..RENDER_DISTANCES.len()).min_by(|&first, &second| gap(first).total_cmp(&gap(second))).unwrap_or(0)
    }

    /// The next (`step` 1) or previous (-1) render distance; past the ends it stops, or with
    /// `wrap` goes round to the other end.
    pub fn step_distance(&mut self, step: i32, wrap: bool) {
        let index = step_index(self.distance_index() as i32, step, RENDER_DISTANCES.len() as i32, wrap);
        self.render_distance = RENDER_DISTANCES[index as usize];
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
    fn old_settings_files_still_load() {
        let settings: Settings = serde_json::from_str(r#"{ "render_distance": 1600.0 }"#).unwrap();
        assert_eq!((settings.render_distance, settings.season, settings.weather), (1600.0, None, None));
        let settings: Settings = serde_json::from_str(r#"{ "season": "winter", "weather": "storm" }"#).unwrap();
        assert_eq!((settings.season, settings.weather), (Some(Season::Winter), Some(WeatherKind::Storm)));
    }
}
