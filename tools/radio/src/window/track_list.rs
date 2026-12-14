//! A station's songs or jingles: one row per track with its number, length, artist and title
//! (click either to edit it, drag the row to move it), and × to take it off. Music dropped on
//! the list goes into it.

use super::dragging::ListTarget;
use super::editor::Field;
use super::station_list::scroll_bar;
use super::widgets::{dashed, faded, fill, DIM, ERROR, FIELD, HEADING_SIZE, PADDING, PANEL, ROW, ROW_HOVER, SMALL_SIZE, TEXT, TEXT_SIZE};
use super::{App, Grab, Press, TrackRef};
use crate::stations::{count, duration, total};
use crate::ui::neon::{CYAN, SUNSET};
use macroquad::prelude::*;

/// A row's height, px (rows sit this far apart, with a gap of `ROW_SPACING` between them).
pub const ROW_HEIGHT: f32 = 30.0;
const ROW_SPACING: f32 = 2.0;
/// The room for the heading and for the columns' names over the rows, px.
const HEADING_ROOM: f32 = 38.0;
const COLUMN_NAMES_ROOM: f32 = 22.0;
/// The widths of the number, the length and the × columns, px; the artist gets this share of
/// what is left, the title the rest.
const NUMBER_WIDTH: f32 = 46.0;
const LENGTH_WIDTH: f32 = 70.0;
const REMOVE_WIDTH: f32 = 30.0;
const ARTIST_SHARE: f32 = 0.36;
/// Room for the scroll bar right of the rows, and its width, px.
const SCROLL_ROOM: f32 = 10.0;
const SCROLL_BAR_WIDTH: f32 = 4.0;
/// The space around the dashed box of an empty list, px.
const EMPTY_INSET: f32 = 4.0;

/// The columns of a row.
struct Columns {
    number: Rect,
    length: Rect,
    artist: Rect,
    title: Rect,
    remove: Rect,
}

fn columns(row: Rect) -> Columns {
    let names_width = row.w - NUMBER_WIDTH - LENGTH_WIDTH - REMOVE_WIDTH;
    let artist_width = (names_width * ARTIST_SHARE).floor();
    let at = |x: f32, width: f32| Rect::new(x, row.y, width, row.h);
    Columns {
        number: at(row.x, NUMBER_WIDTH),
        length: at(row.x + NUMBER_WIDTH, LENGTH_WIDTH),
        artist: at(row.x + NUMBER_WIDTH + LENGTH_WIDTH, artist_width),
        title: at(row.x + NUMBER_WIDTH + LENGTH_WIDTH + artist_width, names_width - artist_width),
        remove: at(row.right() - REMOVE_WIDTH, REMOVE_WIDTH),
    }
}

impl App {
    /// The songs (or the `jingle`s) of the station at `index`.
    pub(super) fn track_list(&mut self, area: Rect, index: usize, jingle: bool) {
        let id = self.ids[index];
        let color = if jingle { SUNSET } else { CYAN };
        let station = &self.library.stations[index];
        let tracks = if jingle { &station.jingles } else { &station.songs };
        let track_count = tracks.len();

        // the heading, what is in the list, and what can be done with it
        let heading = if jingle { "Jingles" } else { "Songs" };
        let heading_baseline = area.y + HEADING_SIZE;
        self.ui.glow(heading, area.x, heading_baseline, HEADING_SIZE, color);
        let stats = if jingle { count(track_count, "jingle") } else { format!("{}, {}", count(track_count, "song"), duration(total(tracks))) };
        let stats_x = area.x + self.ui.measure(heading, HEADING_SIZE) + PADDING * 2.0;
        self.ui.text(&stats, stats_x, heading_baseline, TEXT_SIZE, DIM);
        let hint = if jingle { "idents, DJ talk, adverts: drop them here" } else { "drop music here · drag a row to move it · click a name to edit it" };
        let hint_width = self.ui.measure(hint, SMALL_SIZE);
        self.ui.text(hint, area.right() - hint_width, heading_baseline, SMALL_SIZE, DIM);

        let rows = Rect::new(area.x, area.y + HEADING_ROOM + COLUMN_NAMES_ROOM, area.w, area.h - HEADING_ROOM - COLUMN_NAMES_ROOM);
        let visible = ((rows.h / ROW_HEIGHT).floor() as usize).max(1);
        let scroll = if jingle { &mut self.scroll.jingles } else { &mut self.scroll.songs };
        if rows.contains(self.ui.mouse) && self.ui.wheel != 0 {
            *scroll = scroll.saturating_add_signed(self.ui.wheel as isize);
        }
        *scroll = (*scroll).min(track_count.saturating_sub(visible));
        let first = *scroll;
        let list = ListTarget { area, rows, first, count: track_count };
        if jingle { self.targets.jingles = Some(list) } else { self.targets.songs = Some(list) }

        if track_count == 0 {
            let empty = Rect::new(rows.x + EMPTY_INSET, rows.y - COLUMN_NAMES_ROOM + EMPTY_INSET, rows.w - 2.0 * EMPTY_INSET, rows.h + COLUMN_NAMES_ROOM - 2.0 * EMPTY_INSET);
            dashed(empty, faded(color, 0.5));
            let text = if jingle { "Drop jingles here: music files, or folders of them" } else { "Drop songs here: music files, or folders of them" };
            self.ui.text_centred(text, empty, TEXT_SIZE, DIM);
            return;
        }

        let names = columns(Rect::new(rows.x, rows.y - COLUMN_NAMES_ROOM, rows.w - SCROLL_ROOM, COLUMN_NAMES_ROOM));
        for (name, rect) in [("#", names.number), ("Length", names.length), ("Artist", names.artist), ("Title", names.title)] {
            self.ui.text_in(name, rect, SMALL_SIZE, DIM);
        }
        let mut removed = None;
        for row in first..track_count.min(first + visible) {
            let rect = Rect::new(rows.x, rows.y + (row - first) as f32 * ROW_HEIGHT, rows.w - SCROLL_ROOM, ROW_HEIGHT - ROW_SPACING);
            let track = TrackRef { station: id, jingle, index: row };
            if self.track_row(track, rect) {
                removed = Some(row);
            }
        }
        if track_count > visible {
            scroll_bar(Rect::new(rows.right() - SCROLL_BAR_WIDTH, rows.y, SCROLL_BAR_WIDTH, visible as f32 * ROW_HEIGHT), first, visible, track_count);
        }
        if let Some(row) = removed {
            self.editing = None;
            let station = &mut self.library.stations[index];
            let track = if jingle { station.jingles.remove(row) } else { station.songs.remove(row) };
            self.note(format!("Took {} off {}", track.label(), self.library.stations[index].name));
            self.changed();
        }
    }

    /// One track's row. Returns whether its × was clicked.
    fn track_row(&mut self, reference: TrackRef, rect: Rect) -> bool {
        let Some(track) = self.track(reference) else { return false };
        let (artist, title, seconds) = (track.artist.clone(), track.title.clone(), track.seconds);
        let missing = self.missing.contains(&track.file);
        let hovered = self.ui.hovered(rect);
        fill(rect, if hovered { ROW_HOVER } else if reference.index.is_multiple_of(2) { ROW } else { PANEL });
        let cells = columns(rect);
        let text_color = if missing { ERROR } else { TEXT };
        self.ui.text_in(&(reference.index + 1).to_string(), cells.number, SMALL_SIZE, DIM);
        self.ui.text_in(&duration(seconds), cells.length, TEXT_SIZE, if missing { ERROR } else { DIM });
        let title = if missing { format!("{title}  (file missing)") } else { title };
        for (field, cell, value) in [(Field::Artist(reference), cells.artist, artist), (Field::Title(reference), cells.title, title)] {
            self.cell(field, cell, &value, text_color, hovered);
        }

        // × takes it off
        let remove_hovered = self.ui.hovered(cells.remove);
        self.ui.text_centred("×", cells.remove, TEXT_SIZE, if remove_hovered { ERROR } else if hovered { DIM } else { faded(DIM, 0.4) });
        if self.ui.clicked(cells.remove) {
            return true;
        }
        if self.ui.clicked(rect) && !self.editing_any(&[Field::Artist(reference), Field::Title(reference)]) {
            let cell = [(Field::Artist(reference), cells.artist), (Field::Title(reference), cells.title)].into_iter().find(|(_, cell)| cell.contains(self.ui.mouse));
            self.press = Some(Press { grab: Grab::Track(reference), origin: self.ui.mouse, cell, dragging: false });
        }
        false
    }

    /// An artist or title cell: its text, or the box while it is edited.
    fn cell(&mut self, field: Field, rect: Rect, value: &str, color: Color, row_hovered: bool) {
        if let Some(editing) = &mut self.editing
            && editing.field == field
        {
            (editing.rect, editing.size) = (rect, TEXT_SIZE);
            if self.ui.clicked(rect) {
                editing.text.place_cursor(&self.ui, self.ui.mouse.x - rect.x - PADDING, TEXT_SIZE);
            }
            editing.text.draw(&self.ui, rect, TEXT_SIZE, CYAN);
            return;
        }
        if row_hovered && self.ui.hovered(rect) {
            fill(rect, FIELD);
        }
        if value.is_empty() {
            self.ui.text_in("—", rect, TEXT_SIZE, faded(DIM, 0.6));
        } else {
            self.ui.text_in(value, rect, TEXT_SIZE, color);
        }
    }

    /// Whether one of these texts is being edited.
    fn editing_any(&self, fields: &[Field]) -> bool {
        self.editing.as_ref().is_some_and(|editing| fields.contains(&editing.field))
    }
}
