//! Editing a line of text: typing, the cursor keys, Backspace and Delete (which repeat while
//! held), pasting with Ctrl+V; Enter or Tab keeps the text, Escape drops the change.

use super::widgets::{fill, middle_baseline, neon_outline, Ui, FIELD, PADDING, TEXT};
use macroquad::prelude::*;

/// A held key repeats after this long, then at this interval, s.
const REPEAT_DELAY: f64 = 0.45;
const REPEAT_INTERVAL: f64 = 0.035;
/// The cursor blinks on and off over this period, s, and is this wide, px. It reaches this share
/// of the text size above the baseline and this share below it.
const BLINK_PERIOD: f64 = 1.0;
const CURSOR_WIDTH: f32 = 2.0;
const CURSOR_ABOVE: f32 = 0.8;
const CURSOR_BELOW: f32 = 0.15;
/// The keys that repeat while held.
const REPEATING_KEYS: [KeyCode; 4] = [KeyCode::Backspace, KeyCode::Delete, KeyCode::Left, KeyCode::Right];

pub struct TextField {
    characters: Vec<char>,
    /// the cursor is before this character
    cursor: usize,
    /// the key held down, and when it next repeats
    held: Option<(KeyCode, f64)>,
    /// the text is drawn shifted this far left so that the cursor stays in the box, px
    shift: f32,
}

/// What became of the editing this frame.
#[derive(PartialEq)]
pub enum Outcome {
    Editing,
    Done,
    Cancelled,
}

impl TextField {
    pub fn new(text: &str) -> TextField {
        let characters: Vec<char> = text.chars().collect();
        TextField { cursor: characters.len(), characters, held: None, shift: 0.0 }
    }

    pub fn text(&self) -> String {
        self.characters.iter().collect()
    }

    /// Puts the cursor at the gap between characters nearest to `x` (px from where the text
    /// starts), for text of this size.
    pub fn place_cursor(&mut self, ui: &Ui, x: f32, size: f32) {
        let x = x + self.shift;
        let widths = (0..=self.characters.len()).map(|count| ui.measure(&self.characters[..count].iter().collect::<String>(), size));
        self.cursor = widths.enumerate().min_by(|(_, width_a), (_, width_b)| (width_a - x).abs().total_cmp(&(width_b - x).abs())).map_or(0, |(count, _)| count);
    }

    /// Takes this frame's typing.
    pub fn update(&mut self, time: f64) -> Outcome {
        while let Some(character) = get_char_pressed() {
            if !character.is_control() {
                self.characters.insert(self.cursor, character);
                self.cursor += 1;
            }
        }
        let control = is_key_down(KeyCode::LeftControl) || is_key_down(KeyCode::RightControl);
        if control && is_key_pressed(KeyCode::V) {
            let pasted = macroquad::miniquad::window::clipboard_get().unwrap_or_default();
            for character in pasted.lines().next().unwrap_or("").chars().filter(|character| !character.is_control()) {
                self.characters.insert(self.cursor, character);
                self.cursor += 1;
            }
        }
        if is_key_pressed(KeyCode::Home) {
            self.cursor = 0;
        }
        if is_key_pressed(KeyCode::End) {
            self.cursor = self.characters.len();
        }
        for key in REPEATING_KEYS {
            if is_key_pressed(key) {
                self.held = Some((key, time + REPEAT_DELAY));
                self.press(key);
            }
        }
        if let Some((key, next)) = self.held {
            if !is_key_down(key) {
                self.held = None;
            } else if time >= next {
                self.held = Some((key, next + REPEAT_INTERVAL));
                self.press(key);
            }
        }
        if is_key_pressed(KeyCode::Escape) {
            Outcome::Cancelled
        } else if is_key_pressed(KeyCode::Enter) || is_key_pressed(KeyCode::KpEnter) || is_key_pressed(KeyCode::Tab) {
            Outcome::Done
        } else {
            Outcome::Editing
        }
    }

    fn press(&mut self, key: KeyCode) {
        match key {
            KeyCode::Backspace if self.cursor > 0 => {
                self.cursor -= 1;
                self.characters.remove(self.cursor);
            }
            KeyCode::Delete if self.cursor < self.characters.len() => {
                self.characters.remove(self.cursor);
            }
            KeyCode::Left => self.cursor = self.cursor.saturating_sub(1),
            KeyCode::Right => self.cursor = (self.cursor + 1).min(self.characters.len()),
            _ => {}
        }
    }

    /// Draws the box with the text and the blinking cursor, in `color`.
    pub fn draw(&mut self, ui: &Ui, rect: Rect, size: f32, color: Color) {
        fill(rect, FIELD);
        neon_outline(rect, color);
        let room = rect.w - 2.0 * PADDING;
        let before_cursor = ui.measure(&self.characters[..self.cursor].iter().collect::<String>(), size);
        // keep the cursor inside the box
        self.shift = self.shift.min(before_cursor).max(before_cursor - room).max(0.0);
        let text = self.text();
        let baseline = middle_baseline(rect, size);
        // what lies to the left of the box is left out, a character at a time
        let mut skipped = 0;
        while skipped < self.characters.len() && ui.measure(&self.characters[..skipped + 1].iter().collect::<String>(), size) <= self.shift {
            skipped += 1;
        }
        let skipped_width = ui.measure(&self.characters[..skipped].iter().collect::<String>(), size);
        let visible: String = text.chars().skip(skipped).collect();
        let fitted = ui.fit(&visible, room + self.shift - skipped_width, size);
        ui.text(&fitted, rect.x + PADDING + skipped_width - self.shift, baseline, size, TEXT);
        if ui.time % BLINK_PERIOD < BLINK_PERIOD * 0.5 {
            let x = rect.x + PADDING + before_cursor - self.shift;
            draw_line(x, baseline - size * CURSOR_ABOVE, x, baseline + size * CURSOR_BELOW, CURSOR_WIDTH, color);
        }
    }
}
