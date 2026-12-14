//! The chosen station's panel: its name, genre and colour on the HUD (click to edit), whether
//! its songs are shuffled, how often a jingle plays, deleting it, and its songs and jingles
//! below (see `track_list`). Also editing any text in the window, and what the window shows
//! before there are stations.

use super::text_field::TextField;
use super::widgets::{button, check_box, dashed, faded, fill, middle_baseline, outline, panel, slider, station_color, swatch, hex_color, DIM, ERROR, FIELD, PADDING, SMALL_SIZE, TEXT, TEXT_SIZE};
use super::{App, Grab, Press, TrackRef};
use crate::library::Track;
use crate::stations::{named, normalized_color, STATION_COLORS};
use crate::ui::neon::{CYAN, LAVENDER, PINK, SUNSET};
use macroquad::prelude::*;

/// The size of the station's name, px.
pub const NAME_SIZE: f32 = 34.0;
/// The space inside the panel's edges and between its rows, px.
const INSET: f32 = 18.0;
const ROW_GAP: f32 = 14.0;
/// The name's box, and the room for a label over a control, px.
const NAME_HEIGHT: f32 = 50.0;
const LABEL_ROOM: f32 = 22.0;
/// The controls' height, and the widths of the genre's box, of the colour's box, of the
/// Delete button, of the shuffle box and of the slider, px.
const CONTROL_HEIGHT: f32 = 32.0;
const GENRE_WIDTH: f32 = 250.0;
const HEX_WIDTH: f32 = 104.0;
const DELETE_WIDTH: f32 = 210.0;
const SHUFFLE_WIDTH: f32 = 290.0;
const SLIDER_WIDTH: f32 = 180.0;
/// The Remove missing button's width, px.
const REMOVE_MISSING_WIDTH: f32 = 230.0;
/// The colour swatches' side, and the gap between them, px.
const SWATCH_SIDE: f32 = 26.0;
const SWATCH_GAP: f32 = 8.0;
/// The songs get this share of the height of the lists, the jingles the rest.
const SONGS_SHARE: f32 = 0.62;
/// A share times this is a percentage.
const PERCENT: f32 = 100.0;
/// Before there are stations: the heading's size, the lines under it and their spacing, px.
const WELCOME_SIZE: f32 = 44.0;
const WELCOME_LINES: [&str; 5] = [
    "Each folder you drop becomes a station, named after it.",
    "A folder with music right in it makes one station; a folder of folders, one from each.",
    "A 'jingles' folder inside a station's folder holds its idents, DJ talk and adverts.",
    "The game plays MP3, FLAC, Ogg Vorbis, WAV and AAC (.m4a) files.",
    "Then, in any car or aircraft, press . and , to tune in.",
];
const WELCOME_LINE_HEIGHT: f32 = 30.0;

/// A text that can be edited.
#[derive(Clone, Copy, PartialEq)]
pub enum Field {
    Name(u64),
    Genre(u64),
    Color(u64),
    Artist(TrackRef),
    Title(TrackRef),
}

/// How a text looks: its size and colour, what shows while it is empty, and whether it glows
/// (the station's name) rather than sitting in a box.
pub struct Look<'a> {
    pub size: f32,
    pub color: Color,
    pub placeholder: &'a str,
    pub glowing: bool,
}

/// A text being edited: which, the box with its text, and where the box is (and its text size).
pub struct Editing {
    pub field: Field,
    pub text: TextField,
    pub rect: Rect,
    pub size: f32,
}

impl App {
    pub(super) fn editor(&mut self, area: Rect) {
        self.targets.editor = area;
        let Some(index) = self.selected_index() else {
            self.welcome(area);
            return;
        };
        let id = self.ids[index];
        let station = &self.library.stations[index];
        let color = station_color(station);
        let (name, genre, hex, shuffle, share) = (station.name.clone(), station.genre.clone(), station.color.clone(), station.shuffle, station.jingle_share);
        panel(area, color);
        let inner = Rect::new(area.x + INSET, area.y + INSET, area.w - 2.0 * INSET, area.h - 2.0 * INSET);

        // the name, and deleting the station
        let delete = Rect::new(inner.right() - DELETE_WIDTH, inner.y + (NAME_HEIGHT - CONTROL_HEIGHT) * 0.5, DELETE_WIDTH, CONTROL_HEIGHT);
        let name_rect = Rect::new(inner.x, inner.y, delete.x - ROW_GAP - inner.x, NAME_HEIGHT);
        self.field(Field::Name(id), name_rect, name, Look { size: NAME_SIZE, color, placeholder: "Name the station", glowing: true });
        // a first click arms it, until the mouse leaves it; a second deletes
        if !self.ui.hovered(delete) {
            self.delete_armed = false;
        }
        let armed = self.delete_armed;
        if button(&self.ui, delete, if armed { "Click again to delete" } else { "Delete station" }, ERROR) {
            if armed {
                let station = self.remove_station(index);
                self.note(format!("Deleted {} (its music files stay where they are)", station.name));
                return;
            }
            self.delete_armed = true;
        }

        // the genre and the colour on the HUD
        let labels = name_rect.bottom() + ROW_GAP;
        let controls = labels + LABEL_ROOM;
        self.label("Genre (shown during jingles)", inner.x, labels);
        let genre_look = Look { size: TEXT_SIZE, color: CYAN, placeholder: "e.g. synthwave", glowing: false };
        self.field(Field::Genre(id), Rect::new(inner.x, controls, GENRE_WIDTH, CONTROL_HEIGHT), genre, genre_look);
        let colors_x = inner.x + GENRE_WIDTH + INSET * 2.0;
        self.label("Colour on the HUD", colors_x, labels);
        let swatch_top = controls + (CONTROL_HEIGHT - SWATCH_SIDE) * 0.5;
        for (number, choice) in STATION_COLORS.iter().enumerate() {
            let rect = Rect::new(colors_x + number as f32 * (SWATCH_SIDE + SWATCH_GAP), swatch_top, SWATCH_SIDE, SWATCH_SIDE);
            if swatch(&self.ui, rect, hex_color(choice), hex.eq_ignore_ascii_case(choice)) {
                self.commit_editing();
                self.library.stations[index].color = choice.to_string();
                self.changed();
            }
        }
        let hex_x = colors_x + STATION_COLORS.len() as f32 * (SWATCH_SIDE + SWATCH_GAP) + SWATCH_GAP;
        let hex_look = Look { size: TEXT_SIZE, color, placeholder: "#rrggbb", glowing: false };
        self.field(Field::Color(id), Rect::new(hex_x, controls, HEX_WIDTH, CONTROL_HEIGHT), hex, hex_look);

        // how it plays
        let labels = controls + CONTROL_HEIGHT + ROW_GAP;
        let controls = labels + LABEL_ROOM;
        self.label("Order", inner.x, labels);
        if check_box(&self.ui, Rect::new(inner.x, controls, SHUFFLE_WIDTH, CONTROL_HEIGHT), "Shuffle the songs each round", shuffle) {
            self.library.stations[index].shuffle = !shuffle;
            self.changed();
        }
        let jingles_x = inner.x + SHUFFLE_WIDTH + INSET;
        self.label("Jingles", jingles_x, labels);
        let slider_rect = Rect::new(jingles_x, controls, SLIDER_WIDTH, CONTROL_HEIGHT);
        if slider(&self.ui, slider_rect, share, SUNSET) {
            self.commit_editing();
            self.press = Some(Press { grab: Grab::JingleSlider(slider_rect), origin: self.ui.mouse, cell: None, dragging: false });
        }
        let share_text = format!("in {:.0}% of the breaks", share * PERCENT);
        self.ui.text(&share_text, slider_rect.right() + INSET, middle_baseline(slider_rect, TEXT_SIZE), TEXT_SIZE, LAVENDER);
        let missing = self.missing_in(index);
        if missing > 0 {
            let rect = Rect::new(inner.right() - REMOVE_MISSING_WIDTH, controls, REMOVE_MISSING_WIDTH, CONTROL_HEIGHT);
            if button(&self.ui, rect, &format!("Remove {missing} missing"), ERROR) {
                self.remove_missing(index);
            }
        }

        // the songs and the jingles
        let top = controls + CONTROL_HEIGHT + ROW_GAP * 1.5;
        let lists = Rect::new(inner.x, top, inner.w, inner.bottom() - top);
        let songs_height = ((lists.h - ROW_GAP) * SONGS_SHARE).floor();
        self.track_list(Rect::new(lists.x, lists.y, lists.w, songs_height), index, false);
        self.track_list(Rect::new(lists.x, lists.y + songs_height + ROW_GAP, lists.w, lists.h - songs_height - ROW_GAP), index, true);
    }

    /// A label over a control whose box starts at `top`.
    fn label(&self, text: &str, x: f32, top: f32) {
        self.ui.text(text, x, top + SMALL_SIZE, SMALL_SIZE, DIM);
    }

    /// What the panel shows before there are stations.
    fn welcome(&self, area: Rect) {
        panel(area, PINK);
        let inner = Rect::new(area.x + INSET, area.y + INSET, area.w - 2.0 * INSET, area.h - 2.0 * INSET);
        dashed(inner, faded(PINK, 0.5));
        let height = WELCOME_SIZE + WELCOME_LINES.len() as f32 * WELCOME_LINE_HEIGHT;
        let mut baseline = inner.y + (inner.h - height) * 0.5 + WELCOME_SIZE;
        let heading = "Drop your music here";
        self.ui.glow(heading, inner.x + (inner.w - self.ui.measure(heading, WELCOME_SIZE)) * 0.5, baseline, WELCOME_SIZE, PINK);
        baseline += WELCOME_LINE_HEIGHT * 0.5;
        for line in WELCOME_LINES {
            baseline += WELCOME_LINE_HEIGHT;
            self.ui.text(line, inner.x + (inner.w - self.ui.measure(line, TEXT_SIZE)) * 0.5, baseline, TEXT_SIZE, LAVENDER);
        }
    }

    /// A text that becomes a box to type in when clicked: the station's name glows in its
    /// colour (`glowing`), the others sit in boxes.
    pub(super) fn field(&mut self, field: Field, rect: Rect, value: String, look: Look) {
        let Look { size, color, placeholder, glowing } = look;
        if let Some(editing) = &mut self.editing
            && editing.field == field
        {
            (editing.rect, editing.size) = (rect, size);
            if self.ui.clicked(rect) {
                editing.text.place_cursor(&self.ui, self.ui.mouse.x - rect.x - PADDING, size);
            }
            editing.text.draw(&self.ui, rect, size, color);
            return;
        }
        let hovered = self.ui.hovered(rect);
        if hovered || !glowing {
            fill(rect, FIELD);
            outline(rect, 1.0, faded(color, if hovered { 0.8 } else { 0.3 }));
        }
        if value.is_empty() {
            self.ui.text_in(placeholder, rect, size, DIM);
        } else if glowing {
            let fitted = self.ui.fit(&value, rect.w - 2.0 * PADDING, size);
            self.ui.glow(&fitted, rect.x + PADDING, middle_baseline(rect, size), size, color);
        } else {
            self.ui.text_in(&value, rect, size, TEXT);
        }
        if self.ui.clicked(rect) {
            self.start_editing(field, rect, size, Some(self.ui.mouse.x));
        }
    }

    /// Starts editing a text, with the cursor where it was clicked (at `click_x`) or at the end.
    pub(super) fn start_editing(&mut self, field: Field, rect: Rect, size: f32, click_x: Option<f32>) {
        self.commit_editing();
        let Some(value) = self.value_of(field) else { return };
        let mut text = TextField::new(&value);
        if let Some(x) = click_x {
            text.place_cursor(&self.ui, x - rect.x - PADDING, size);
        }
        self.editing = Some(Editing { field, text, rect, size });
    }

    fn value_of(&self, field: Field) -> Option<String> {
        let station = |id: u64| self.index_of(id).map(|index| &self.library.stations[index]);
        match field {
            Field::Name(id) => station(id).map(|station| station.name.clone()),
            Field::Genre(id) => station(id).map(|station| station.genre.clone()),
            Field::Color(id) => station(id).map(|station| station.color.clone()),
            Field::Artist(track) => self.track(track).map(|track| track.artist.clone()),
            Field::Title(track) => self.track(track).map(|track| track.title.clone()),
        }
    }

    /// Keeps the text being edited, if it will do.
    pub(super) fn commit_editing(&mut self) {
        let Some(editing) = self.editing.take() else { return };
        let text = editing.text.text().trim().to_string();
        if self.value_of(editing.field).as_deref() == Some(text.as_str()) {
            return;
        }
        match editing.field {
            Field::Name(id) => {
                let Some(index) = self.index_of(id) else { return };
                if text.is_empty() {
                    self.error("A station needs a name".to_string());
                } else if named(&self.library, &text).is_some_and(|other| other != index) {
                    self.error(format!("There is a station called {text} already"));
                } else {
                    self.library.stations[index].name = text;
                    self.changed();
                }
            }
            Field::Genre(id) => {
                let Some(index) = self.index_of(id) else { return };
                self.library.stations[index].genre = text;
                self.changed();
            }
            Field::Color(id) => {
                let Some(index) = self.index_of(id) else { return };
                match normalized_color(&text) {
                    Some(color) => {
                        self.library.stations[index].color = color;
                        self.changed();
                    }
                    None => self.error(format!("'{text}' is not a colour like #ff4fd8")),
                }
            }
            Field::Artist(track) | Field::Title(track) => {
                let artist = matches!(editing.field, Field::Artist(_));
                let Some(found) = self.track_mut(track) else { return };
                if artist { found.artist = text } else { found.title = text }
                self.changed();
            }
        }
    }

    pub(super) fn track(&self, track: TrackRef) -> Option<&Track> {
        let station = &self.library.stations[self.index_of(track.station)?];
        if track.jingle { station.jingles.get(track.index) } else { station.songs.get(track.index) }
    }

    fn track_mut(&mut self, track: TrackRef) -> Option<&mut Track> {
        let index = self.index_of(track.station)?;
        let station = &mut self.library.stations[index];
        if track.jingle { station.jingles.get_mut(track.index) } else { station.songs.get_mut(track.index) }
    }
}
