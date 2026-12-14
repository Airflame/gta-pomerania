//! The stations down the left, in their order on the dial (drag a card to move it), with a
//! button for a new, empty station and room to drop folders of music on.

use super::widgets::{button, faded, fill, neon_outline, panel, station_color, DIM, ERROR, HEADING_SIZE, PADDING, ROW, ROW_HOVER, SMALL_SIZE, TEXT_SIZE};
use super::editor::{Field, NAME_SIZE};
use super::text_field::TextField;
use super::{App, Grab, Press};
use crate::library::Station;
use crate::stations::{count, duration, next_color, total};
use crate::ui::neon::{CYAN, PINK};
use macroquad::prelude::*;

/// A station's card: its height and the gap to the next, px.
pub const CARD_HEIGHT: f32 = 64.0;
const CARD_GAP: f32 = 8.0;
/// The coloured stripe down the left of a card, px.
const STRIPE_WIDTH: f32 = 6.0;
/// The size of the name on a card, px.
const CARD_NAME_SIZE: f32 = 22.0;
/// The space inside the column's edges, and the room for its heading at the top, px.
const INSET: f32 = 14.0;
const HEADING_ROOM: f32 = 52.0;
/// The New station button's height, and the room for the hint under it, px.
const NEW_BUTTON_HEIGHT: f32 = 40.0;
const HINT_ROOM: f32 = 50.0;
/// The lines of the hint, this far apart, px.
const HINT_LINES: [&str; 2] = ["Drop folders of music here:", "each one becomes a station."];
const HINT_LINE_HEIGHT: f32 = 19.0;
/// The scroll bar's width, px.
const SCROLL_BAR_WIDTH: f32 = 4.0;

impl App {
    pub(super) fn station_list(&mut self, area: Rect) {
        panel(area, PINK);
        self.targets.stations = area;
        let station_total = self.library.stations.len();
        self.ui.glow("Stations", area.x + INSET, area.y + INSET + HEADING_SIZE, HEADING_SIZE, PINK);
        if station_total > 0 {
            let number = station_total.to_string();
            let x = area.right() - INSET - self.ui.measure(&number, TEXT_SIZE);
            self.ui.text(&number, x, area.y + INSET + HEADING_SIZE, TEXT_SIZE, DIM);
        }

        let below = NEW_BUTTON_HEIGHT + HINT_ROOM + INSET;
        let cards = Rect::new(area.x + INSET, area.y + HEADING_ROOM, area.w - 2.0 * INSET, area.h - HEADING_ROOM - below);
        let pitch = CARD_HEIGHT + CARD_GAP;
        let visible = (((cards.h + CARD_GAP) / pitch).floor() as usize).max(1);
        let most = station_total.saturating_sub(visible);
        if self.ui.hovered(cards) && self.ui.wheel != 0 {
            self.scroll.stations = self.scroll.stations.saturating_add_signed(self.ui.wheel as isize);
        }
        self.scroll.stations = self.scroll.stations.min(most);
        let first = self.scroll.stations;
        (self.targets.cards, self.targets.first_card, self.targets.card_pitch) = (cards, first, pitch);

        for index in first..station_total.min(first + visible) {
            let rect = Rect::new(cards.x, cards.y + (index - first) as f32 * pitch, cards.w - SCROLL_BAR_WIDTH * 2.0, CARD_HEIGHT);
            let id = self.ids[index];
            self.targets.card_ids.push((rect, id));
            self.station_card(index, rect);
            if self.ui.clicked(rect) {
                self.commit_editing();
                self.select(id);
                self.press = Some(Press { grab: Grab::Station(id), origin: self.ui.mouse, cell: None, dragging: false });
            }
        }
        if station_total > visible {
            scroll_bar(Rect::new(cards.right() - SCROLL_BAR_WIDTH, cards.y, SCROLL_BAR_WIDTH, cards.h), first, visible, station_total);
        }

        let new_button = Rect::new(cards.x, area.bottom() - below, cards.w, NEW_BUTTON_HEIGHT);
        if button(&self.ui, new_button, "+  New station", CYAN) {
            self.new_station();
        }
        for (row, line) in HINT_LINES.iter().enumerate() {
            let baseline = new_button.bottom() + INSET + SMALL_SIZE + row as f32 * HINT_LINE_HEIGHT;
            self.ui.text(line, cards.x + PADDING, baseline, SMALL_SIZE, DIM);
        }
    }

    fn station_card(&self, index: usize, rect: Rect) {
        let station = &self.library.stations[index];
        let color = station_color(station);
        let chosen = self.selected == Some(self.ids[index]);
        fill(rect, if self.ui.hovered(rect) || chosen { ROW_HOVER } else { ROW });
        fill(Rect::new(rect.x, rect.y, STRIPE_WIDTH, rect.h), color);
        if chosen {
            neon_outline(rect, color);
        }
        let text_area = Rect::new(rect.x + STRIPE_WIDTH, rect.y, rect.w - STRIPE_WIDTH, rect.h);
        // the number on the dial, then the name and what is on it
        let number = (index + 1).to_string();
        let number_width = self.ui.measure(&number, SMALL_SIZE);
        self.ui.text(&number, text_area.right() - PADDING - number_width, text_area.y + PADDING + SMALL_SIZE, SMALL_SIZE, DIM);
        let name = Rect::new(text_area.x, text_area.y + PADDING * 0.5, text_area.w - number_width - PADDING, rect.h * 0.5);
        self.ui.text_in(&station.name, name, CARD_NAME_SIZE, color);
        let details = Rect::new(text_area.x, text_area.y + rect.h * 0.5, text_area.w, rect.h * 0.5 - PADDING * 0.5);
        let missing = self.missing_in(index);
        if missing > 0 {
            self.ui.text_in(&format!("{} · {missing} missing", summary(station)), details, SMALL_SIZE, ERROR);
        } else {
            self.ui.text_in(&summary(station), details, SMALL_SIZE, DIM);
        }
    }

    /// Adds an empty station, chooses it and starts on its name.
    fn new_station(&mut self) {
        let name = self.unused_name("New station");
        let color = next_color(&self.library);
        let id = self.push_station(Station { name, color, ..Station::default() });
        self.select(id);
        self.scroll.stations = usize::MAX;
        // the box is laid out when the station's panel is drawn
        self.start_editing(Field::Name(id), Rect::default(), NAME_SIZE, None);
        if let Some(editing) = &mut self.editing {
            editing.text = TextField::new("");
        }
    }
}

/// "12 songs · 48:10 · synthwave".
fn summary(station: &Station) -> String {
    let mut parts = vec![count(station.songs.len(), "song"), duration(total(&station.songs))];
    if !station.jingles.is_empty() {
        parts.push(count(station.jingles.len(), "jingle"));
    }
    if !station.genre.is_empty() {
        parts.push(station.genre.clone());
    }
    parts.join(" · ")
}

/// A thin bar showing which part of a list is in view: `shown` of `total` rows from `first`.
pub fn scroll_bar(rect: Rect, first: usize, shown: usize, total: usize) {
    fill(rect, faded(DIM, 0.2));
    let share = |rows: usize| rows as f32 / total as f32 * rect.h;
    fill(Rect::new(rect.x, rect.y + share(first), rect.w, share(shown.min(total - first))), faded(DIM, 0.8));
}
