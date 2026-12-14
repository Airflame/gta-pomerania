//! Moving stations and tracks with the mouse: a station up or down the dial; a track within its
//! list, between the songs and the jingles, or onto another station. Also where things are this
//! frame, for what is dragged or dropped to find its place.

use super::track_list::ROW_HEIGHT;
use super::widgets::{faded, fill, neon_outline, ROW_HOVER, SMALL_SIZE, TEXT, TEXT_SIZE};
use super::{App, Grab, TrackRef};
use crate::ui::neon::{CYAN, PINK};
use macroquad::prelude::*;

/// The mouse must move this far with the button down to drag, px.
const DRAG_DISTANCE: f32 = 6.0;
/// What is dragged follows the mouse at this size, px, and this far right of it.
const GHOST_SIZE: Vec2 = Vec2::new(300.0, 34.0);
const GHOST_OFFSET: f32 = 12.0;
/// The line where a dragged thing would go is this thick, px.
const INSERTION_THICKNESS: f32 = 3.0;
/// The jingle share moves in steps of this.
const SHARE_STEP: f32 = 0.05;

/// Where things are this frame.
#[derive(Default)]
pub struct Targets {
    /// the stations' column, the area of the cards in it, the first card shown and the distance
    /// from one card to the next, px
    pub stations: Rect,
    pub cards: Rect,
    pub first_card: usize,
    pub card_pitch: f32,
    /// each card shown, with its station's id
    pub card_ids: Vec<(Rect, u64)>,
    /// the chosen station's panel and lists
    pub editor: Rect,
    pub songs: Option<ListTarget>,
    pub jingles: Option<ListTarget>,
}

/// A list of tracks laid out: all of it (with its heading), its rows, the first row shown and
/// how many tracks it has.
pub struct ListTarget {
    pub area: Rect,
    pub rows: Rect,
    pub first: usize,
    pub count: usize,
}

impl ListTarget {
    /// Where a track let go at `y` goes: before this track (the count for the end).
    fn insertion(&self, y: f32) -> usize {
        let slot = ((y - self.rows.y) / ROW_HEIGHT).round().max(0.0) as usize;
        (self.first + slot).min(self.count)
    }

    fn insertion_y(&self, slot: usize) -> f32 {
        self.rows.y + (slot - self.first) as f32 * ROW_HEIGHT
    }
}

/// What lies at a point.
pub enum Spot {
    Card(u64),
    Stations,
    /// the chosen station's songs (false) or jingles (true)
    List(bool),
    Editor,
    Elsewhere,
}

impl App {
    pub(super) fn spot_at(&self, point: Vec2) -> Spot {
        let targets = &self.targets;
        if let Some((_, id)) = targets.card_ids.iter().find(|(rect, _)| rect.contains(point)) {
            return Spot::Card(*id);
        }
        if targets.stations.contains(point) {
            return Spot::Stations;
        }
        for (list, jingle) in [(&targets.songs, false), (&targets.jingles, true)] {
            if list.as_ref().is_some_and(|list| list.area.contains(point)) {
                return Spot::List(jingle);
            }
        }
        if targets.editor.contains(point) { Spot::Editor } else { Spot::Elsewhere }
    }

    /// Where a station let go at `y` goes: before this station (the count for the end).
    fn station_insertion(&self, y: f32) -> usize {
        let slot = ((y - self.targets.cards.y) / self.targets.card_pitch).round().max(0.0) as usize;
        (self.targets.first_card + slot).min(self.library.stations.len())
    }

    /// Follows the mouse while its button is down on something; when it comes up, drops what
    /// was dragged, or (for a click) starts editing what was clicked.
    pub(super) fn follow_press(&mut self) {
        let Some(press) = &mut self.press else { return };
        let mouse = self.ui.mouse;
        if let Grab::JingleSlider(rect) = press.grab {
            if self.ui.down {
                let share = (((mouse.x - rect.x) / rect.w).clamp(0.0, 1.0) / SHARE_STEP).round() * SHARE_STEP;
                if let Some(index) = self.selected_index()
                    && self.library.stations[index].jingle_share != share
                {
                    self.library.stations[index].jingle_share = share;
                    self.changed();
                }
            } else {
                self.press = None;
            }
            return;
        }
        if !press.dragging && mouse.distance(press.origin) > DRAG_DISTANCE {
            press.dragging = true;
            self.editing = None;
        }
        let (grab, dragging, cell) = (press.grab, press.dragging, press.cell);
        if dragging {
            self.draw_drag(grab);
        }
        if !self.ui.down {
            self.press = None;
            if dragging {
                self.drag_ended(grab);
            } else if let Some((field, rect)) = cell {
                self.start_editing(field, rect, TEXT_SIZE, Some(mouse.x));
            }
        }
    }

    /// The dragged thing under the mouse, and the line where it would go.
    fn draw_drag(&self, grab: Grab) {
        let mouse = self.ui.mouse;
        let (label, color) = match grab {
            Grab::Station(id) => match self.index_of(id) {
                Some(index) => (self.library.stations[index].name.clone(), super::widgets::station_color(&self.library.stations[index])),
                None => return,
            },
            Grab::Track(track) => match self.track(track) {
                Some(found) => (found.label(), if track.jingle { crate::ui::neon::SUNSET } else { CYAN }),
                None => return,
            },
            Grab::JingleSlider(_) => return,
        };
        let line = |x: f32, y: f32, width: f32| draw_line(x, y, x + width, y, INSERTION_THICKNESS, PINK);
        match (grab, self.spot_at(mouse)) {
            (Grab::Station(_), Spot::Card(_) | Spot::Stations) => {
                let slot = self.station_insertion(mouse.y);
                let y = self.targets.cards.y + (slot - self.targets.first_card) as f32 * self.targets.card_pitch - (self.targets.card_pitch - super::station_list::CARD_HEIGHT) * 0.5;
                line(self.targets.cards.x, y, self.targets.cards.w);
            }
            (Grab::Track(track), Spot::List(jingle)) if Some(track.station) == self.selected => {
                let list = if jingle { &self.targets.jingles } else { &self.targets.songs };
                if let Some(list) = list {
                    let y = list.insertion_y(list.insertion(mouse.y));
                    line(list.rows.x, y, list.rows.w);
                }
            }
            (Grab::Track(track), Spot::Card(id)) if id != track.station => {
                if let Some((rect, _)) = self.targets.card_ids.iter().find(|(_, other)| *other == id) {
                    neon_outline(*rect, PINK);
                }
            }
            _ => {}
        }
        let ghost = Rect::new(mouse.x + GHOST_OFFSET, mouse.y - GHOST_SIZE.y * 0.5, GHOST_SIZE.x, GHOST_SIZE.y);
        fill(ghost, faded(ROW_HOVER, 0.92));
        neon_outline(ghost, color);
        self.ui.text_in(&label, ghost, if matches!(grab, Grab::Station(_)) { TEXT_SIZE } else { SMALL_SIZE }, TEXT);
    }

    fn drag_ended(&mut self, grab: Grab) {
        let mouse = self.ui.mouse;
        match (grab, self.spot_at(mouse)) {
            (Grab::Station(id), Spot::Card(_) | Spot::Stations) => {
                if let Some(from) = self.index_of(id) {
                    let to = self.station_insertion(mouse.y);
                    self.move_station(from, to);
                }
            }
            (Grab::Track(track), Spot::List(jingle)) if Some(track.station) == self.selected => {
                let list = if jingle { &self.targets.jingles } else { &self.targets.songs };
                if let Some(to) = list.as_ref().map(|list| list.insertion(mouse.y)) {
                    self.move_track(track, jingle, to);
                }
            }
            (Grab::Track(track), Spot::Card(id)) if id != track.station => self.move_to_station(track, id),
            _ => {}
        }
    }

    /// Moves a track within its station: before the track now at `to` in the songs or the
    /// jingles (to the end, for the length).
    fn move_track(&mut self, from: TrackRef, jingle: bool, to: usize) {
        let Some(index) = self.index_of(from.station) else { return };
        let to = if jingle == from.jingle && to > from.index { to - 1 } else { to };
        if jingle == from.jingle && to == from.index {
            return;
        }
        self.editing = None;
        let station = &mut self.library.stations[index];
        let source = if from.jingle { &mut station.jingles } else { &mut station.songs };
        if from.index >= source.len() {
            return;
        }
        let track = source.remove(from.index);
        let target = if jingle { &mut station.jingles } else { &mut station.songs };
        target.insert(to.min(target.len()), track);
        self.changed();
    }

    /// Moves a track to the end of the same list of another station.
    fn move_to_station(&mut self, from: TrackRef, id: u64) {
        let (Some(source_index), Some(target_index)) = (self.index_of(from.station), self.index_of(id)) else { return };
        let Some(track) = self.track(from).cloned() else { return };
        let target = &self.library.stations[target_index];
        if crate::stations::has_file(target, &track.file) {
            let name = target.name.clone();
            self.error(format!("{name} has {} already", track.label()));
            return;
        }
        self.editing = None;
        let source = &mut self.library.stations[source_index];
        if from.jingle { source.jingles.remove(from.index) } else { source.songs.remove(from.index) };
        let target = &mut self.library.stations[target_index];
        let (name, label) = (target.name.clone(), track.label());
        if from.jingle { target.jingles.push(track) } else { target.songs.push(track) }
        self.note(format!("Moved {label} to {name}"));
        self.changed();
    }
}
