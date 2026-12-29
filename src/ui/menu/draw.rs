//! How the menu is laid out and drawn: a box in the middle of the screen with a title, the rows
//! and a line of hints.

use super::settings_page::{is_slider, slider_track, slider_value, value_text, SETTINGS};
use super::{Menu, Page, SlotUse};
use crate::settings::Settings;
use crate::ui::hud::Hud;
use crate::ui::neon::{neon_rect, CYAN, LAVENDER, PINK};
use crate::vehicle::VehicleKind;
use macroquad::prelude::*;

/// Width of the box, and of the wider one with the saved games.
const BOX_WIDTH: f32 = 560.0;
const SLOTS_BOX_WIDTH: f32 = 860.0;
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
pub(super) const VALUE_WIDTH: f32 = 240.0;
const VALUE_INSET: f32 = 16.0;
/// The slider in the value column: the value takes this much room at its right end, and the
/// track leaves this much room on either side; the track's thickness, and the knob's radius and
/// the share of it its bright core takes. The part of the track below the knob is drawn in the
/// value's colour, the rest in this share of its alpha.
pub(super) const SLIDER_TEXT_WIDTH: f32 = 84.0;
pub(super) const SLIDER_MARGIN: f32 = 14.0;
const SLIDER_THICKNESS: f32 = 3.0;
const KNOB_RADIUS: f32 = 8.0;
const KNOB_CORE_SHARE: f32 = 0.45;
const UNFILLED_TRACK_ALPHA: f32 = 0.3;
/// Labels with a value start this far into their row, and end at least this far before the value
/// (on the pages of the saved games, where they are cut short to fit).
const LABEL_INSET: f32 = 18.0;
const LABEL_GAP: f32 = 24.0;

const SCREEN_DIMMING: Color = Color::from_rgba(8, 4, 20, 150);
const BOX_BACKGROUND: Color = Color::from_rgba(18, 6, 36, 235);
const TITLE_SIZE: f32 = 56.0;
/// The baseline of the title, below the top of the box.
const TITLE_BASELINE: f32 = 78.0;
const ROW_TEXT_SIZE: f32 = 26.0;
/// The size of when a game was saved, beside where.
const SAVED_WHEN_SIZE: f32 = 20.0;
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
/// A speed in m/s times this, rounded, is tens of km/h.
const TENS_OF_KMH_PER_MS: f32 = 0.36;

/// Left side of the value column of a row.
pub(super) fn value_left(row: Rect) -> f32 {
    row.right() - VALUE_INSET - VALUE_WIDTH
}

/// Middle of the value column of a row.
pub(super) fn value_centre(row: Rect) -> f32 {
    row.right() - VALUE_INSET - VALUE_WIDTH * 0.5
}

/// `text` cut short, with an ellipsis, to be at most `width` pixels wide at `size`.
fn cut_to_fit(hud: &Hud, text: &str, size: f32, width: f32) -> String {
    let mut shown = text.to_string();
    let mut kept = text.chars().count();
    while kept > 0 && hud.measure(&shown, size) > width {
        kept -= 1;
        shown = text.chars().take(kept).collect::<String>().trim_end().to_string() + "...";
    }
    shown
}

impl Menu {
    fn box_rect(&self) -> Rect {
        let width = if matches!(self.page, Page::Slots(_)) { SLOTS_BOX_WIDTH } else { BOX_WIDTH };
        let height = TITLE_HEIGHT + self.page.rows() as f32 * ROW_HEIGHT + FOOT_HEIGHT;
        Rect::new(((screen_width() - width) * 0.5).round(), ((screen_height() - height) * 0.5).round(), width, height)
    }

    pub(super) fn row_rect(&self, row: usize) -> Rect {
        let menu_box = self.box_rect();
        Rect::new(menu_box.x + ROW_INSET, menu_box.y + TITLE_HEIGHT + row as f32 * ROW_HEIGHT, menu_box.w - 2.0 * ROW_INSET, ROW_HEIGHT - ROW_GAP)
    }

    fn title(&self) -> &'static str {
        match self.page {
            Page::Title => "Welcome",
            Page::Pause => "Paused",
            Page::Settings => "Settings",
            Page::Slots(SlotUse::Save) => "Save game",
            Page::Slots(SlotUse::Load) => "Load game",
            Page::Spawn(fleet) => fleet.title(),
        }
    }

    fn hint(&self) -> String {
        if let Some(notice) = &self.notice {
            return notice.clone();
        }
        match self.page {
            Page::Title => "Up / Down: select    Enter: confirm".to_string(),
            Page::Settings => "Up / Down: select    Left / Right: change    Esc: back".to_string(),
            Page::Pause => "Up / Down: select    Enter: confirm    Esc: resume".to_string(),
            Page::Slots(_) if self.slots.is_asking() => "Enter: overwrite    Esc: keep it".to_string(),
            Page::Slots(SlotUse::Save) => "Up / Down: select    Enter: save here    Esc: back".to_string(),
            Page::Slots(SlotUse::Load) => "Up / Down: select    Enter: load    Esc: back".to_string(),
            Page::Spawn(fleet) => format!("1-{} or Up / Down, Enter: spawn    Esc: cancel", fleet.kinds().len()),
        }
    }

    /// The label of a row, and the value shown with it (if any).
    fn row_text(&self, row: usize, settings: &Settings) -> (String, Option<String>) {
        match self.page {
            Page::Title | Page::Pause => (self.page.items()[row].label().to_string(), None),
            Page::Settings => match SETTINGS.get(row) {
                Some(label) => (label.to_string(), Some(value_text(row, settings))),
                None => ("Back".to_string(), None),
            },
            Page::Slots(_) if row + 1 == self.page.rows() => ("Back".to_string(), None),
            Page::Slots(_) => {
                let (label, value) = self.slots.row_text(row);
                (format!("{}  {label}", row + 1), Some(value))
            }
            Page::Spawn(fleet) => match fleet.kinds().get(row) {
                Some(kind) => {
                    let value = if *kind == VehicleKind::Saucer { "tractor beam".to_string() } else { format!("{:.0} km/h", (kind.spec().max_speed * TENS_OF_KMH_PER_MS).round() * 10.0) };
                    (format!("{}  {}", row + 1, kind.spec().name), Some(value))
                }
                None => ("Cancel".to_string(), None),
            },
        }
    }

    /// The menu box, over the dimmed screen (nothing when the menu is closed).
    pub fn draw(&self, hud: &mut Hud, settings: &Settings) {
        if !self.open {
            return;
        }
        // (the picture behind the title menu is not dimmed)
        if self.home != Page::Title {
            draw_rectangle(0.0, 0.0, screen_width(), screen_height(), SCREEN_DIMMING);
        }
        let menu_box = self.box_rect();
        draw_rectangle(menu_box.x, menu_box.y, menu_box.w, menu_box.h, BOX_BACKGROUND);
        neon_rect(menu_box.x, menu_box.y, menu_box.w, menu_box.h, PINK);

        let title = self.title();
        let title_width = hud.measure_title(title, TITLE_SIZE);
        hud.neon_title(title, menu_box.x + (menu_box.w - title_width) * 0.5, menu_box.y + TITLE_BASELINE, TITLE_SIZE, PINK);

        for row in 0..self.page.rows() {
            self.draw_row(row, hud, settings);
        }

        let hint = self.hint();
        let width = hud.measure(&hint, HINT_SIZE);
        hud.text(&hint, menu_box.x + (menu_box.w - width) * 0.5, menu_box.bottom() - HINT_BASELINE, HINT_SIZE, HINT_COLOR);
    }

    fn draw_row(&self, row: usize, hud: &mut Hud, settings: &Settings) {
        let row_rect = self.row_rect(row);
        let selected = row == self.selected;
        if selected {
            draw_rectangle(row_rect.x, row_rect.y, row_rect.w, row_rect.h, Color { a: SELECTION_FILL_ALPHA, ..PINK });
            draw_rectangle_lines(row_rect.x, row_rect.y, row_rect.w, row_rect.h, SELECTION_OUTLINE, Color { a: SELECTION_OUTLINE_ALPHA, ..PINK });
        }
        let color = if selected { CYAN } else { LAVENDER };
        let value_color = if selected { PINK } else { LAVENDER };
        let baseline = row_rect.y + row_rect.h * 0.5 + ROW_BASELINE;
        let (label, value) = self.row_text(row, settings);
        let Some(value) = value else {
            let width = hud.measure(&label, ROW_TEXT_SIZE);
            hud.neon(&label, row_rect.x + (row_rect.w - width) * 0.5, baseline, ROW_TEXT_SIZE, color);
            return;
        };
        let label_left = row_rect.x + LABEL_INSET;
        if matches!(self.page, Page::Slots(_)) {
            let right = row_rect.right() - VALUE_INSET;
            let room = right - hud.measure(&value, SAVED_WHEN_SIZE) - LABEL_GAP - label_left;
            let label = cut_to_fit(hud, &label, ROW_TEXT_SIZE, room);
            hud.neon(&label, label_left, baseline, ROW_TEXT_SIZE, color);
            hud.neon_right(&value, right, baseline, SAVED_WHEN_SIZE, value_color);
            return;
        }
        hud.neon(&label, label_left, baseline, ROW_TEXT_SIZE, color);
        let width = hud.measure(&value, ROW_TEXT_SIZE);
        if self.page == Page::Settings && is_slider(row) {
            draw_slider(row_rect, slider_value(row, settings), value_color);
            let text_centre = value_left(row_rect) + VALUE_WIDTH - SLIDER_TEXT_WIDTH * 0.5;
            hud.neon(&value, text_centre - width * 0.5, baseline, ROW_TEXT_SIZE, value_color);
        } else {
            hud.neon(&value, value_centre(row_rect) - width * 0.5, baseline, ROW_TEXT_SIZE, value_color);
        }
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
