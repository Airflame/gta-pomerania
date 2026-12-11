//! Player settings (render distance), kept in `settings.json` between runs.

use serde::{Deserialize, Serialize};

const FILE: &str = "settings.json";

/// Render distances the menu steps through: how far the scene reaches at street level, in metres
/// (from up high it reaches further, see `Game::draw_world`).
pub const RENDER_DISTANCES: [f32; 7] = [600.0, 800.0, 1100.0, 1600.0, 2400.0, 3200.0, 4500.0];

#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub render_distance: f32,
}

impl Default for Settings {
    fn default() -> Settings {
        Settings { render_distance: 1100.0 }
    }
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
}
