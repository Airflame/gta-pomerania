//! Player settings (render distance, season, weather), kept in `settings.json` between runs.

use crate::season::Season;
use crate::weather;
use serde::{Deserialize, Serialize};

const FILE: &str = "settings.json";

/// Render distances the menu steps through: how far the scene reaches at street level, in metres
/// (from up high it reaches further, see `Game::draw_world`).
pub const RENDER_DISTANCES: [f32; 7] = [600.0, 800.0, 1100.0, 1600.0, 2400.0, 3200.0, 4500.0];

#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub render_distance: f32,
    /// a season held all the time; `None`: the year runs from today's date
    pub season: Option<Season>,
    /// a kind of weather held all the time; `None`: it changes by itself
    pub weather: Option<weather::Kind>,
}

impl Default for Settings {
    fn default() -> Settings {
        Settings { render_distance: 1100.0, season: None, weather: None }
    }
}

/// The choice after `current` in `options` (`step` 1) or before it (-1), where `None` (auto) comes
/// first; past the ends it stops, or with `wrap` goes round to the other end.
fn step_option<T: Copy + PartialEq>(current: Option<T>, options: &[T], step: i32, wrap: bool) -> Option<T> {
    let n = options.len() as i32 + 1;
    let i = current.and_then(|c| options.iter().position(|o| *o == c)).map_or(0, |i| i as i32 + 1) + step;
    let i = if wrap { i.rem_euclid(n) } else { i.clamp(0, n - 1) };
    if i == 0 { None } else { Some(options[i as usize - 1]) }
}

impl Settings {
    /// The saved settings, or the defaults when there are none (or they cannot be read).
    pub fn load() -> Settings {
        let mut s: Settings = std::fs::read_to_string(FILE).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
        s.render_distance = RENDER_DISTANCES[s.distance_index()];
        s
    }

    pub fn save(&self) {
        let text = serde_json::to_string_pretty(self).expect("settings serialize");
        if let Err(e) = std::fs::write(FILE, text) {
            eprintln!("Could not save {FILE}: {e}");
        }
    }

    /// Index of the render distance nearest to the current one.
    fn distance_index(&self) -> usize {
        (0..RENDER_DISTANCES.len())
            .min_by(|&a, &b| (RENDER_DISTANCES[a] - self.render_distance).abs().total_cmp(&(RENDER_DISTANCES[b] - self.render_distance).abs()))
            .unwrap_or(0)
    }

    /// The next (`step` 1) or previous (-1) render distance; past the ends it stops, or with
    /// `wrap` goes round to the other end.
    pub fn step_distance(&mut self, step: i32, wrap: bool) {
        let n = RENDER_DISTANCES.len() as i32;
        let i = self.distance_index() as i32 + step;
        let i = if wrap { i.rem_euclid(n) } else { i.clamp(0, n - 1) };
        self.render_distance = RENDER_DISTANCES[i as usize];
    }

    /// The next or previous season setting: Auto, Spring, Summer, Autumn, Winter.
    pub fn step_season(&mut self, step: i32, wrap: bool) {
        self.season = step_option(self.season, &Season::ALL, step, wrap);
    }

    /// The next or previous weather setting: Auto, Clear, Cloudy, Rain, Thunderstorm, Fog, Snow.
    pub fn step_weather(&mut self, step: i32, wrap: bool) {
        self.weather = step_option(self.weather, &weather::Kind::ALL, step, wrap);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn options_step_through_auto_and_back() {
        let mut s = Settings::default();
        s.step_weather(1, true);
        assert_eq!(s.weather, Some(weather::Kind::Clear));
        s.step_weather(-1, true);
        assert_eq!(s.weather, None);
        s.step_weather(-1, true);
        assert_eq!(s.weather, Some(weather::Kind::Snow));
        s.step_weather(1, false);
        assert_eq!(s.weather, Some(weather::Kind::Snow));
        s.step_season(-1, false);
        assert_eq!(s.season, None);
        s.step_season(2, false);
        assert_eq!(s.season, Some(Season::Summer));
    }

    #[test]
    fn old_settings_files_still_load() {
        let s: Settings = serde_json::from_str(r#"{ "render_distance": 1600.0 }"#).unwrap();
        assert_eq!((s.render_distance, s.season, s.weather), (1600.0, None, None));
        let s: Settings = serde_json::from_str(r#"{ "season": "winter", "weather": "storm" }"#).unwrap();
        assert_eq!((s.season, s.weather), (Some(Season::Winter), Some(weather::Kind::Storm)));
    }
}
