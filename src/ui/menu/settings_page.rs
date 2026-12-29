//! The rows of the settings page: sliders, and values stepped through with the arrows.

use super::draw::{value_centre, value_left, SLIDER_MARGIN, SLIDER_TEXT_WIDTH, VALUE_WIDTH};
use crate::settings::Settings;
use macroquad::math::{Rect, Vec2};

/// The rows with a value to change (Back follows them).
pub(super) const SETTINGS: [&str; 6] = ["Render distance", "Light distance", "Mouse sensitivity", "Radio volume", "Season", "Weather"];
/// (sliders; the other rows step through choices)
const RENDER_DISTANCE_ROW: usize = 0;
const LIGHT_DISTANCE_ROW: usize = 1;
const MOUSE_SENSITIVITY_ROW: usize = 2;
const RADIO_VOLUME_ROW: usize = 3;
const SEASON_ROW: usize = 4;
/// A share times this is a percentage.
const PERCENT: f32 = 100.0;
const METRES_PER_KM: f32 = 1000.0;

/// The ends of the slider's track in the value column of a row (x, in pixels).
pub(super) fn slider_track(row: Rect) -> (f32, f32) {
    let left = value_left(row) + SLIDER_MARGIN;
    (left, value_left(row) + VALUE_WIDTH - SLIDER_TEXT_WIDTH - SLIDER_MARGIN)
}

/// Where along the slider of a row (0..1) the pointer at `x` is.
pub(super) fn slider_at(row: Rect, x: f32) -> f32 {
    let (left, right) = slider_track(row);
    ((x - left) / (right - left)).clamp(0.0, 1.0)
}

/// A distance in metres, as shown in the settings.
fn kilometres(distance: f32) -> String {
    format!("{:.1} km", distance / METRES_PER_KM)
}

/// Is the settings row a slider?
pub(super) fn is_slider(row: usize) -> bool {
    matches!(row, RENDER_DISTANCE_ROW | LIGHT_DISTANCE_ROW | MOUSE_SENSITIVITY_ROW | RADIO_VOLUME_ROW)
}

/// Where the slider of a settings row stands (0..1).
pub(super) fn slider_value(row: usize, settings: &Settings) -> f32 {
    match row {
        RENDER_DISTANCE_ROW => settings.render_distance_slider(),
        LIGHT_DISTANCE_ROW => settings.light_distance_slider(),
        RADIO_VOLUME_ROW => settings.radio_volume,
        _ => settings.sensitivity_slider(),
    }
}

/// Moves the slider of a settings row to `share` (0..1) of the way along.
pub(super) fn set_slider(row: usize, settings: &mut Settings, share: f32) {
    match row {
        RENDER_DISTANCE_ROW => settings.set_render_distance_slider(share),
        LIGHT_DISTANCE_ROW => settings.set_light_distance_slider(share),
        RADIO_VOLUME_ROW => settings.set_radio_volume(share),
        _ => settings.set_sensitivity_slider(share),
    }
}

/// Moves the slider of a settings row `step` steps.
pub(super) fn step_slider(row: usize, settings: &mut Settings, step: i32) {
    match row {
        RENDER_DISTANCE_ROW => settings.step_render_distance(step),
        LIGHT_DISTANCE_ROW => settings.step_light_distance(step),
        RADIO_VOLUME_ROW => settings.step_radio_volume(step),
        _ => settings.step_mouse_sensitivity(step),
    }
}

/// Steps through the choices of a settings row that is no slider: clicked at `clicked_at`, moved
/// with the arrow keys by `step`, or (neither) chosen with Enter. The arrows around the value step
/// down or up; the rest of the row (and Enter) steps up, going round at the end.
pub(super) fn step_choice(row: usize, row_rect: Rect, settings: &mut Settings, clicked_at: Option<Vec2>, step: i32) {
    let (step, wrap) = match clicked_at {
        Some(mouse) if mouse.x > value_left(row_rect) => (if mouse.x < value_centre(row_rect) { -1 } else { 1 }, false),
        None if step != 0 => (step, false),
        _ => (1, true),
    };
    match row {
        SEASON_ROW => settings.step_season(step, wrap),
        _ => settings.step_weather(step, wrap),
    }
}

/// The value shown in a settings row.
pub(super) fn value_text(row: usize, settings: &Settings) -> String {
    match row {
        RENDER_DISTANCE_ROW => kilometres(settings.render_distance),
        LIGHT_DISTANCE_ROW => settings.light_distance.map_or("Max".to_string(), kilometres),
        MOUSE_SENSITIVITY_ROW => format!("{:.0} %", settings.mouse_sensitivity * PERCENT),
        RADIO_VOLUME_ROW => format!("{:.0} %", settings.radio_volume * PERCENT),
        SEASON_ROW => format!("<  {}  >", settings.season.map_or("Auto", |season| season.name())),
        _ => format!("<  {}  >", settings.weather.map_or("Auto", |weather| weather.name())),
    }
}
