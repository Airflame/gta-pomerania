//! The pause menu (Esc): Resume, Settings (render distance, light distance, mouse sensitivity, radio
//! volume, season, weather), Quit; and the spawn menus, which pick a car (N) or an aircraft (J) to
//! appear in front of the player.
//! Works with the keyboard (arrows or W / S, Enter, Left / Right, Esc) and the mouse.

use crate::settings::Settings;
use crate::ui::hud::Hud;
use crate::ui::neon::{neon_rect, CYAN, LAVENDER, PINK};
use crate::vehicle::aircraft::AIRCRAFT;
use crate::vehicle::car::CARS;
use crate::vehicle::VehicleKind;
use macroquad::prelude::*;

/// What the game should do after the menu has handled this frame's input.
#[derive(PartialEq)]
pub enum Action {
    None,
    /// the menu was closed: the game goes on
    Resume,
    Quit,
    /// the menu was closed with a vehicle picked to appear in front of the player
    Spawn(VehicleKind),
}

/// What a spawn menu offers.
#[derive(Clone, Copy, PartialEq)]
pub enum Fleet {
    Cars,
    Aircraft,
}

impl Fleet {
    fn kinds(self) -> &'static [VehicleKind] {
        match self {
            Fleet::Cars => &CARS,
            Fleet::Aircraft => &AIRCRAFT,
        }
    }

    fn title(self) -> &'static str {
        match self {
            Fleet::Cars => "Pick a ride",
            Fleet::Aircraft => "Take to the sky",
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Page {
    Main,
    Settings,
    /// pick a vehicle to spawn (a menu of its own, not reached from the main page)
    Spawn(Fleet),
}

impl Page {
    fn rows(self) -> usize {
        match self {
            Page::Main => MAIN_ROWS.len(),
            // the values, and Back
            Page::Settings => SETTINGS.len() + 1,
            // and Cancel
            Page::Spawn(fleet) => fleet.kinds().len() + 1,
        }
    }
}

const MAIN_ROWS: [&str; 3] = ["Resume", "Settings", "Quit"];
const RESUME_ROW: usize = 0;
const SETTINGS_ROW: usize = 1;
const QUIT_ROW: usize = 2;
/// The rows of the settings page with a value to change (Back follows them).
const SETTINGS: [&str; 6] = ["Render distance", "Light distance", "Mouse sensitivity", "Radio volume", "Season", "Weather"];
/// (sliders; the other rows step through choices)
const RENDER_DISTANCE_ROW: usize = 0;
const LIGHT_DISTANCE_ROW: usize = 1;
const MOUSE_SENSITIVITY_ROW: usize = 2;
const RADIO_VOLUME_ROW: usize = 3;
const SEASON_ROW: usize = 4;
/// The number keys pick a vehicle in a spawn menu straight away.
const NUMBER_KEYS: [KeyCode; 9] = [KeyCode::Key1, KeyCode::Key2, KeyCode::Key3, KeyCode::Key4, KeyCode::Key5, KeyCode::Key6, KeyCode::Key7, KeyCode::Key8, KeyCode::Key9];

const BOX_WIDTH: f32 = 560.0;
/// height of the title above the rows
const TITLE_HEIGHT: f32 = 110.0;
const ROW_HEIGHT: f32 = 54.0;
/// room below the rows for the hint line
const FOOT_HEIGHT: f32 = 56.0;
/// The rows are inset this far from the sides of the box, and this much less tall than their
/// spacing.
const ROW_INSET: f32 = 28.0;
const ROW_GAP: f32 = 8.0;
/// width of the value column of a settings row ("<  Auto  >"), this far in from the right end
const VALUE_WIDTH: f32 = 240.0;
const VALUE_INSET: f32 = 16.0;
/// The slider in the value column: the value takes this much room at its right end, and the
/// track leaves this much room on either side; the track's thickness, and the knob's radius and
/// the share of it its bright core takes. The part of the track below the knob is drawn in the
/// value's colour, the rest in this share of its alpha.
const SLIDER_TEXT_WIDTH: f32 = 84.0;
const SLIDER_MARGIN: f32 = 14.0;
const SLIDER_THICKNESS: f32 = 3.0;
const KNOB_RADIUS: f32 = 8.0;
const KNOB_CORE_SHARE: f32 = 0.45;
const UNFILLED_TRACK_ALPHA: f32 = 0.3;
/// Labels with a value start this far into their row.
const LABEL_INSET: f32 = 18.0;

const SCREEN_DIMMING: Color = Color::from_rgba(8, 4, 20, 150);
const BOX_BACKGROUND: Color = Color::from_rgba(18, 6, 36, 235);
const TITLE_SIZE: f32 = 56.0;
/// The baseline of the title, below the top of the box.
const TITLE_BASELINE: f32 = 78.0;
const ROW_TEXT_SIZE: f32 = 26.0;
/// The baseline of a row's text, below its middle.
const ROW_BASELINE: f32 = 9.0;
/// The selected row: its fill and outline (alphas of the pink) and the outline's thickness.
const SELECTION_FILL_ALPHA: f32 = 0.16;
const SELECTION_OUTLINE_ALPHA: f32 = 0.8;
const SELECTION_OUTLINE: f32 = 2.0;
const HINT_SIZE: f32 = 16.0;
/// The baseline of the hint, above the bottom of the box.
const HINT_BASELINE: f32 = 22.0;
const HINT_COLOR: Color = Color::from_rgba(200, 180, 230, 255);
/// A share times this is a percentage.
const PERCENT: f32 = 100.0;
const METRES_PER_KM: f32 = 1000.0;
/// A speed in m/s times this, rounded, is tens of km/h.
const TENS_OF_KMH_PER_MS: f32 = 0.36;

pub struct Menu {
    pub open: bool,
    page: Page,
    selected: usize,
    /// what was picked last in each spawn menu (it opens there again)
    picked: [usize; 2],
    /// the mouse picks a row only when it moves (so it does not fight the keyboard)
    last_mouse: Vec2,
    /// the slider of this row is held with the mouse (it is saved when let go)
    sliding: Option<usize>,
}

/// Was any of the `keys` pressed this frame?
fn pressed(keys: &[KeyCode]) -> bool {
    keys.iter().any(|key| is_key_pressed(*key))
}

/// Left side of the value column of a row.
fn value_left(row: Rect) -> f32 {
    row.right() - VALUE_INSET - VALUE_WIDTH
}

/// Middle of the value column of a row.
fn value_centre(row: Rect) -> f32 {
    row.right() - VALUE_INSET - VALUE_WIDTH * 0.5
}

/// The ends of the slider's track in the value column of a row (x, in pixels).
fn slider_track(row: Rect) -> (f32, f32) {
    let left = value_left(row) + SLIDER_MARGIN;
    (left, value_left(row) + VALUE_WIDTH - SLIDER_TEXT_WIDTH - SLIDER_MARGIN)
}

/// Where along the slider of a row (0..1) the pointer at `x` is.
fn slider_at(row: Rect, x: f32) -> f32 {
    let (left, right) = slider_track(row);
    ((x - left) / (right - left)).clamp(0.0, 1.0)
}

/// A distance in metres, as shown in the settings.
fn kilometres(distance: f32) -> String {
    format!("{:.1} km", distance / METRES_PER_KM)
}

/// Is the settings row a slider?
fn is_slider(row: usize) -> bool {
    matches!(row, RENDER_DISTANCE_ROW | LIGHT_DISTANCE_ROW | MOUSE_SENSITIVITY_ROW | RADIO_VOLUME_ROW)
}

/// Where the slider of a settings row stands (0..1).
fn slider_value(row: usize, settings: &Settings) -> f32 {
    match row {
        RENDER_DISTANCE_ROW => settings.render_distance_slider(),
        LIGHT_DISTANCE_ROW => settings.light_distance_slider(),
        RADIO_VOLUME_ROW => settings.radio_volume,
        _ => settings.sensitivity_slider(),
    }
}

/// Moves the slider of a settings row to `share` (0..1) of the way along.
fn set_slider(row: usize, settings: &mut Settings, share: f32) {
    match row {
        RENDER_DISTANCE_ROW => settings.set_render_distance_slider(share),
        LIGHT_DISTANCE_ROW => settings.set_light_distance_slider(share),
        RADIO_VOLUME_ROW => settings.set_radio_volume(share),
        _ => settings.set_sensitivity_slider(share),
    }
}

/// Moves the slider of a settings row `step` steps.
fn step_slider(row: usize, settings: &mut Settings, step: i32) {
    match row {
        RENDER_DISTANCE_ROW => settings.step_render_distance(step),
        LIGHT_DISTANCE_ROW => settings.step_light_distance(step),
        RADIO_VOLUME_ROW => settings.step_radio_volume(step),
        _ => settings.step_mouse_sensitivity(step),
    }
}

impl Menu {
    pub fn new() -> Menu {
        Menu { open: false, page: Page::Main, selected: 0, picked: [0; 2], last_mouse: Vec2::ZERO, sliding: None }
    }

    /// Opens the menu on its main page, or on the settings page.
    pub fn open_at(&mut self, settings_page: bool) {
        self.open = true;
        if settings_page {
            self.show(Page::Settings, 0);
        } else {
            self.show(Page::Main, 0);
        }
    }

    /// Opens a spawn menu, on the vehicle picked there last time.
    pub fn open_spawn(&mut self, fleet: Fleet) {
        self.open = true;
        self.show(Page::Spawn(fleet), self.picked[fleet as usize]);
    }

    /// Closes a spawn menu with vehicle `index` of the fleet picked (Cancel if there is none).
    fn pick(&mut self, fleet: Fleet, index: usize) -> Action {
        self.open = false;
        match fleet.kinds().get(index) {
            Some(kind) => {
                self.picked[fleet as usize] = index;
                Action::Spawn(*kind)
            }
            None => Action::Resume,
        }
    }

    fn box_rect(&self) -> Rect {
        let height = TITLE_HEIGHT + self.page.rows() as f32 * ROW_HEIGHT + FOOT_HEIGHT;
        Rect::new(((screen_width() - BOX_WIDTH) * 0.5).round(), ((screen_height() - height) * 0.5).round(), BOX_WIDTH, height)
    }

    fn row_rect(&self, row: usize) -> Rect {
        let menu_box = self.box_rect();
        Rect::new(menu_box.x + ROW_INSET, menu_box.y + TITLE_HEIGHT + row as f32 * ROW_HEIGHT, menu_box.w - 2.0 * ROW_INSET, ROW_HEIGHT - ROW_GAP)
    }

    fn show(&mut self, page: Page, selected: usize) {
        self.page = page;
        self.selected = selected;
    }

    /// Esc opens the menu; while it is open, handles its input (and changes and saves `settings`).
    pub fn update(&mut self, settings: &mut Settings) -> Action {
        let mouse = Vec2::from(mouse_position());
        let moved = mouse != self.last_mouse;
        self.last_mouse = mouse;
        // the slider follows the held mouse wherever it goes, until let go (or the menu closes)
        if let Some(row) = self.sliding {
            if self.open && is_mouse_button_down(MouseButton::Left) {
                set_slider(row, settings, slider_at(self.row_rect(row), mouse.x));
                return Action::None;
            }
            self.sliding = None;
            settings.save();
        }
        if !self.open {
            if is_key_pressed(KeyCode::Escape) {
                self.open_at(false);
            }
            return Action::None;
        }
        if is_key_pressed(KeyCode::Escape) {
            if matches!(self.page, Page::Main | Page::Spawn(_)) {
                self.open = false;
                return Action::Resume;
            }
            self.show(Page::Main, SETTINGS_ROW);
            return Action::None;
        }

        let rows = self.page.rows();
        if pressed(&[KeyCode::Up, KeyCode::W]) {
            self.selected = (self.selected + rows - 1) % rows;
        }
        if pressed(&[KeyCode::Down, KeyCode::S, KeyCode::Tab]) {
            self.selected = (self.selected + 1) % rows;
        }
        let hovered = (0..rows).find(|&row| self.row_rect(row).contains(mouse));
        if let Some(row) = hovered.filter(|_| moved) {
            self.selected = row;
        }
        let clicked = is_mouse_button_pressed(MouseButton::Left) && hovered.is_some();
        if let Some(row) = hovered.filter(|_| clicked) {
            self.selected = row;
        }
        let activate = clicked || pressed(&[KeyCode::Enter, KeyCode::KpEnter, KeyCode::Space]);
        let step = pressed(&[KeyCode::Right, KeyCode::D]) as i32 - pressed(&[KeyCode::Left, KeyCode::A]) as i32;
        if let Page::Spawn(fleet) = self.page
            && let Some(index) = NUMBER_KEYS.iter().take(fleet.kinds().len()).position(|key| is_key_pressed(*key))
        {
            return self.pick(fleet, index);
        }

        match (self.page, self.selected) {
            (Page::Main, RESUME_ROW) if activate => {
                self.open = false;
                return Action::Resume;
            }
            (Page::Main, SETTINGS_ROW) if activate => self.show(Page::Settings, 0),
            (Page::Main, QUIT_ROW) if activate => return Action::Quit,
            (Page::Settings, row) if is_slider(row) => {
                // a click on the slider takes hold of it there; the arrows move it a step
                let row_rect = self.row_rect(row);
                if clicked && mouse.x > value_left(row_rect) {
                    self.sliding = Some(row);
                    set_slider(row, settings, slider_at(row_rect, mouse.x));
                } else if step != 0 {
                    step_slider(row, settings, step);
                    settings.save();
                }
            }
            (Page::Settings, row) if row < SETTINGS.len() && (activate || step != 0) => {
                // the arrows around the value step down or up; the rest of the row (and Enter)
                // steps up, going round at the end
                let (step, wrap) = if clicked {
                    let row_rect = self.row_rect(row);
                    if mouse.x > value_left(row_rect) { (if mouse.x < value_centre(row_rect) { -1 } else { 1 }, false) } else { (1, true) }
                } else if step != 0 {
                    (step, false)
                } else {
                    (1, true)
                };
                match row {
                    SEASON_ROW => settings.step_season(step, wrap),
                    _ => settings.step_weather(step, wrap),
                }
                settings.save();
            }
            (Page::Settings, row) if row == SETTINGS.len() && activate => self.show(Page::Main, SETTINGS_ROW),
            (Page::Spawn(fleet), index) if activate => return self.pick(fleet, index),
            _ => {}
        }
        Action::None
    }

    /// The label of a row, and the value shown with it (if any).
    fn row_text(&self, row: usize, settings: &Settings) -> (&'static str, Option<String>) {
        match self.page {
            Page::Main => (MAIN_ROWS[row], None),
            Page::Settings => match row {
                RENDER_DISTANCE_ROW => (SETTINGS[row], Some(kilometres(settings.render_distance))),
                LIGHT_DISTANCE_ROW => (SETTINGS[row], Some(settings.light_distance.map_or("Max".to_string(), kilometres))),
                MOUSE_SENSITIVITY_ROW => (SETTINGS[row], Some(format!("{:.0} %", settings.mouse_sensitivity * PERCENT))),
                RADIO_VOLUME_ROW => (SETTINGS[row], Some(format!("{:.0} %", settings.radio_volume * PERCENT))),
                SEASON_ROW => (SETTINGS[row], Some(format!("<  {}  >", settings.season.map_or("Auto", |season| season.name())))),
                _ if row < SETTINGS.len() => (SETTINGS[row], Some(format!("<  {}  >", settings.weather.map_or("Auto", |weather| weather.name())))),
                _ => ("Back", None),
            },
            Page::Spawn(fleet) => match fleet.kinds().get(row) {
                Some(VehicleKind::Saucer) => (VehicleKind::Saucer.spec().name, Some("tractor beam".to_string())),
                Some(kind) => (kind.spec().name, Some(format!("{:.0} km/h", (kind.spec().max_speed * TENS_OF_KMH_PER_MS).round() * 10.0))),
                None => ("Cancel", None),
            },
        }
    }

    /// The dimmed screen and the menu box over it (nothing when the menu is closed).
    pub fn draw(&self, hud: &mut Hud, settings: &Settings) {
        if !self.open {
            return;
        }
        draw_rectangle(0.0, 0.0, screen_width(), screen_height(), SCREEN_DIMMING);
        let menu_box = self.box_rect();
        draw_rectangle(menu_box.x, menu_box.y, menu_box.w, menu_box.h, BOX_BACKGROUND);
        neon_rect(menu_box.x, menu_box.y, menu_box.w, menu_box.h, PINK);

        let title = match self.page {
            Page::Main => "Paused",
            Page::Settings => "Settings",
            Page::Spawn(fleet) => fleet.title(),
        };
        let title_width = hud.measure_title(title, TITLE_SIZE);
        hud.neon_title(title, menu_box.x + (menu_box.w - title_width) * 0.5, menu_box.y + TITLE_BASELINE, TITLE_SIZE, PINK);

        for row in 0..self.page.rows() {
            let row_rect = self.row_rect(row);
            let selected = row == self.selected;
            if selected {
                draw_rectangle(row_rect.x, row_rect.y, row_rect.w, row_rect.h, Color { a: SELECTION_FILL_ALPHA, ..PINK });
                draw_rectangle_lines(row_rect.x, row_rect.y, row_rect.w, row_rect.h, SELECTION_OUTLINE, Color { a: SELECTION_OUTLINE_ALPHA, ..PINK });
            }
            let color = if selected { CYAN } else { LAVENDER };
            let baseline = row_rect.y + row_rect.h * 0.5 + ROW_BASELINE;
            let (label, value) = self.row_text(row, settings);
            match value {
                Some(value) => {
                    let label = match self.page {
                        Page::Spawn(_) => format!("{}  {label}", row + 1),
                        _ => label.to_string(),
                    };
                    hud.neon(&label, row_rect.x + LABEL_INSET, baseline, ROW_TEXT_SIZE, color);
                    let value_color = if selected { PINK } else { LAVENDER };
                    let width = hud.measure(&value, ROW_TEXT_SIZE);
                    if self.page == Page::Settings && is_slider(row) {
                        draw_slider(row_rect, slider_value(row, settings), value_color);
                        let text_centre = value_left(row_rect) + VALUE_WIDTH - SLIDER_TEXT_WIDTH * 0.5;
                        hud.neon(&value, text_centre - width * 0.5, baseline, ROW_TEXT_SIZE, value_color);
                    } else {
                        hud.neon(&value, value_centre(row_rect) - width * 0.5, baseline, ROW_TEXT_SIZE, value_color);
                    }
                }
                None => {
                    let width = hud.measure(label, ROW_TEXT_SIZE);
                    hud.neon(label, row_rect.x + (row_rect.w - width) * 0.5, baseline, ROW_TEXT_SIZE, color);
                }
            }
        }

        let hint = match self.page {
            Page::Settings => "Up / Down: select    Left / Right: change    Esc: back".to_string(),
            Page::Main => "Up / Down: select    Enter: confirm    Esc: resume".to_string(),
            Page::Spawn(fleet) => format!("1-{} or Up / Down, Enter: spawn    Esc: cancel", fleet.kinds().len()),
        };
        let width = hud.measure(&hint, HINT_SIZE);
        hud.text(&hint, menu_box.x + (menu_box.w - width) * 0.5, menu_box.bottom() - HINT_BASELINE, HINT_SIZE, HINT_COLOR);
    }
}

/// The slider in the value column of a row, with its knob at `share` (0..1) of the way along.
fn draw_slider(row: Rect, share: f32, color: Color) {
    let (left, right) = slider_track(row);
    let y = row.y + row.h * 0.5;
    let knob = left + (right - left) * share;
    draw_line(left, y, right, y, SLIDER_THICKNESS, Color { a: color.a * UNFILLED_TRACK_ALPHA, ..color });
    draw_line(left, y, knob, y, SLIDER_THICKNESS, color);
    draw_circle(knob, y, KNOB_RADIUS, color);
    draw_circle(knob, y, KNOB_RADIUS * KNOB_CORE_SHARE, WHITE);
}
