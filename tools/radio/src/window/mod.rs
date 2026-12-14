//! The window: drop music files and folders on it to make stations and fill them, and set the
//! stations up with the mouse. Every change is saved to `stations.json` as it is made.
//!
//! - `drop`: files and folders dropped on the window by the system
//! - `worker`: reads music files in on a thread of its own, so that the window stays responsive
//! - `reading`: what dropped music does, by where it lands, and taking in what the worker read
//! - `dragging`: moving stations and tracks with the mouse
//! - `station_list`: the stations down the left, in their order on the dial
//! - `editor`: the chosen station's name, genre, colour and how it plays, and editing text
//! - `track_list`: a station's songs and jingles
//! - `text_field`: editing a line of text
//! - `widgets`: the look (colours, text) and the small controls

mod dragging;
mod drop;
mod editor;
mod reading;
mod station_list;
mod text_field;
mod track_list;
mod widgets;
mod worker;

use crate::library::{Library, Station, LIBRARY_FILE};
use crate::stations;
use crate::ui::icon::window_icon;
use crate::ui::neon::{CYAN, LAVENDER, LOGO_TITLE_SIZE};
use editor::Editing;
use macroquad::prelude::*;
use reading::Batch;
use std::collections::HashSet;
use std::path::PathBuf;
use widgets::{button, check_box, fill, middle_baseline, neon_outline, outline, Ui, BACKGROUND, DIM, ERROR, PADDING, PANEL, SMALL_SIZE, TEXT_SIZE};
use worker::Worker;

/// The window's size when it opens, px.
const WINDOW_WIDTH: i32 = 1280;
const WINDOW_HEIGHT: i32 = 800;
/// The space around the window's parts and between them, px.
const MARGIN: f32 = 20.0;
/// The heights of the header (the logo, the options) and of the status bar at the bottom, px.
const HEADER_HEIGHT: f32 = 96.0;
const STATUS_HEIGHT: f32 = 36.0;
/// The width of the stations' column, px.
const STATION_COLUMN_WIDTH: f32 = 340.0;
/// The logo's scale (1: the game's HUD), and where the baseline of "Pomerania" is, px.
const LOGO_SCALE: f32 = 0.7;
const LOGO_BASELINE: f32 = 72.0;
/// The heading beside the logo: its size, and how far after the logo it starts, px.
const TITLE_SIZE: f32 = 32.0;
const TITLE_GAP: f32 = 30.0;
/// The header's controls: their height, the widths of the button and of the check box, px.
const HEADER_CONTROL_HEIGHT: f32 = 38.0;
const CHECK_BUTTON_WIDTH: f32 = 150.0;
const COPY_BOX_WIDTH: f32 = 360.0;
/// While files are read in, the library is saved at most this often, s; after a failed save it
/// waits this long before it tries again.
const SAVE_INTERVAL: f64 = 2.0;
const SAVE_RETRY: f64 = 5.0;
/// The log keeps this many lines, each this tall in its panel, which takes up to this share of
/// the window's height.
const LOG_LINES: usize = 300;
const LOG_LINE_HEIGHT: f32 = 22.0;
const LOG_HEIGHT_SHARE: f32 = 0.45;
/// The width of the Stop button in the status bar, px.
const STOP_WIDTH: f32 = 90.0;
/// The status bar's own message takes this share of its width; where the library is, the rest.
const STATUS_SHARE: f32 = 0.62;

pub fn run(folder: PathBuf) {
    let config = Conf {
        window_title: "GTA Pomerania: radio stations".to_string(),
        window_width: WINDOW_WIDTH,
        window_height: WINDOW_HEIGHT,
        icon: Some(window_icon()),
        ..Default::default()
    };
    macroquad::Window::from_config(config, async move {
        prevent_quit();
        let mut app = App::new(folder);
        loop {
            app.frame();
            if is_quit_requested() {
                app.commit_editing();
                app.save();
                break;
            }
            next_frame().await;
        }
    });
}

/// A station's song or jingle: by the station's lasting id, which list, and where in it.
#[derive(Clone, Copy, PartialEq)]
pub struct TrackRef {
    pub station: u64,
    pub jingle: bool,
    pub index: usize,
}

/// What the mouse took hold of.
#[derive(Clone, Copy, PartialEq)]
enum Grab {
    Station(u64),
    Track(TrackRef),
    /// the jingle share's slider, laid out in this rectangle
    JingleSlider(Rect),
}

/// The mouse button held down on something.
struct Press {
    grab: Grab,
    origin: Vec2,
    /// the text that a click (with no drag) edits, and its box
    cell: Option<(editor::Field, Rect)>,
    dragging: bool,
}

/// How far each list is scrolled, in rows.
#[derive(Default)]
struct Scroll {
    stations: usize,
    songs: usize,
    jingles: usize,
}

/// A line in the log, and whether it tells of a problem.
struct LogLine {
    text: String,
    error: bool,
}

pub struct App {
    /// the library's folder, its stations, and a lasting id for each station (in the same
    /// order) that stays with it as it moves
    folder: PathBuf,
    library: Library,
    ids: Vec<u64>,
    next_id: u64,
    selected: Option<u64>,
    /// whether dropped music is copied into the library's folder
    copy: bool,
    ui: Ui,
    editing: Option<Editing>,
    press: Option<Press>,
    scroll: Scroll,
    /// the tracks whose files are gone or cannot be read (as the library records them)
    missing: HashSet<String>,
    worker: Worker,
    batch: Batch,
    /// the file the worker read last
    reading: String,
    log: Vec<LogLine>,
    show_log: bool,
    /// the library could not be read, so nothing is saved, not to write over it
    unreadable: bool,
    /// the library has changes not yet saved; when it was last saved; no saving before this
    dirty: bool,
    saved_at: f64,
    save_blocked_until: f64,
    /// Delete station was clicked once (and the mouse is still on it)
    delete_armed: bool,
    targets: dragging::Targets,
    drop_installed: bool,
}

impl App {
    fn new(folder: PathBuf) -> App {
        let mut app = App {
            library: Library::default(),
            ids: Vec::new(),
            next_id: 0,
            selected: None,
            copy: false,
            ui: Ui::new(),
            editing: None,
            press: None,
            scroll: Scroll::default(),
            missing: HashSet::new(),
            worker: Worker::start(folder.clone()),
            batch: Batch::default(),
            reading: String::new(),
            log: Vec::new(),
            show_log: false,
            unreadable: false,
            dirty: false,
            saved_at: 0.0,
            save_blocked_until: 0.0,
            delete_armed: false,
            targets: dragging::Targets::default(),
            drop_installed: false,
            folder,
        };
        let file = app.folder.join(LIBRARY_FILE);
        match stations::load(&app.folder) {
            Ok(library) => {
                for station in library.stations {
                    app.push_station(station);
                }
                app.dirty = false;
                app.find_missing();
                let found = stations::count(app.library.stations.len(), "station");
                app.note(if file.exists() { format!("{found} in {}", file.display()) } else { "No stations yet: drop folders of music on the window".to_string() });
            }
            Err(error) => {
                app.unreadable = true;
                app.error(format!("Cannot read the library, so nothing will be saved: {error}"));
            }
        }
        app.selected = app.ids.first().copied();
        app
    }

    fn frame(&mut self) {
        if !self.drop_installed {
            self.drop_installed = drop::install();
        }
        self.ui.begin_frame();
        self.take_outcomes();
        self.before_controls();
        self.targets = dragging::Targets::default();

        clear_background(BACKGROUND);
        let (width, height) = (screen_width(), screen_height());
        let body_top = HEADER_HEIGHT;
        let status = Rect::new(MARGIN, height - MARGIN * 0.5 - STATUS_HEIGHT, width - 2.0 * MARGIN, STATUS_HEIGHT);
        let body_height = status.y - MARGIN * 0.5 - body_top;
        let column = Rect::new(MARGIN, body_top, STATION_COLUMN_WIDTH, body_height);
        let editor_left = column.right() + MARGIN;
        let editor = Rect::new(editor_left, body_top, width - MARGIN - editor_left, body_height);
        self.header(width);
        self.station_list(column);
        self.editor(editor);
        self.status_bar(status);
        self.follow_press();
        self.draw_log(status);
        for dropped in drop::take() {
            self.dropped(dropped);
        }
        self.autosave();
    }

    /// What comes before the controls take the mouse: closing the log, keeping an edit when
    /// the mouse goes down elsewhere, and typing.
    fn before_controls(&mut self) {
        if self.show_log && self.ui.pressed {
            self.show_log = false;
            self.ui.pressed = false;
        }
        if self.ui.pressed && self.editing.as_ref().is_some_and(|editing| !editing.rect.contains(self.ui.mouse)) {
            self.commit_editing();
        }
        match &mut self.editing {
            Some(editing) => match editing.text.update(self.ui.time) {
                text_field::Outcome::Done => self.commit_editing(),
                text_field::Outcome::Cancelled => self.editing = None,
                text_field::Outcome::Editing => {}
            },
            None => while get_char_pressed().is_some() {},
        }
    }

    fn header(&mut self, width: f32) {
        self.ui.logo(MARGIN + PADDING, LOGO_BASELINE, LOGO_SCALE);
        let title_x = MARGIN + PADDING + self.ui.measure_title("Pomerania", LOGO_TITLE_SIZE * LOGO_SCALE) + TITLE_GAP;
        self.ui.glow("Radio stations", title_x, LOGO_BASELINE, TITLE_SIZE, CYAN);

        let top = (HEADER_HEIGHT - HEADER_CONTROL_HEIGHT) * 0.5;
        let check = Rect::new(width - MARGIN - CHECK_BUTTON_WIDTH, top, CHECK_BUTTON_WIDTH, HEADER_CONTROL_HEIGHT);
        if button(&self.ui, check, "Check files", LAVENDER) {
            self.check_files();
        }
        let copy = Rect::new(check.x - MARGIN - COPY_BOX_WIDTH, top, COPY_BOX_WIDTH, HEADER_CONTROL_HEIGHT);
        if check_box(&self.ui, copy, "Copy dropped music into the library", self.copy) {
            self.copy = !self.copy;
        }
    }

    /// The bar at the bottom: what is going on, or the last thing that happened (click: the
    /// log), and where the library is.
    fn status_bar(&mut self, rect: Rect) {
        fill(rect, PANEL);
        outline(rect, 1.0, widgets::faded(LAVENDER, 0.3));
        let message = Rect::new(rect.x, rect.y, rect.w * STATUS_SHARE, rect.h);
        if self.worker.busy() {
            let stop = Rect::new(message.right() - STOP_WIDTH, rect.y + 3.0, STOP_WIDTH, rect.h - 6.0);
            let progress = format!("Reading {} of {}: {}", self.worker.done + 1, self.worker.sent, self.reading);
            self.ui.text_in(&progress, Rect::new(message.x, message.y, message.w - STOP_WIDTH, message.h), TEXT_SIZE, CYAN);
            if button(&self.ui, stop, "Stop", ERROR) {
                self.worker.stop();
            }
        } else if let Some(line) = self.log.last() {
            self.ui.text_in(&line.text, message, TEXT_SIZE, if line.error { ERROR } else { LAVENDER });
            if self.ui.clicked(rect) {
                self.show_log = true;
            }
        }
        let place = self.folder.join(LIBRARY_FILE);
        let place = if self.unreadable { "Not saving".to_string() } else { format!("Library: {}", place.display()) };
        let room = rect.w - message.w;
        let fitted = self.ui.fit(&place, room - 2.0 * PADDING, SMALL_SIZE);
        let x = rect.right() - PADDING - self.ui.measure(&fitted, SMALL_SIZE);
        self.ui.text(&fitted, x, middle_baseline(rect, SMALL_SIZE), SMALL_SIZE, if self.unreadable { ERROR } else { DIM });
    }

    /// The log, over the window above the status bar, newest at the bottom.
    fn draw_log(&self, status: Rect) {
        if !self.show_log {
            return;
        }
        let room = ((screen_height() * LOG_HEIGHT_SHARE - 2.0 * PADDING) / LOG_LINE_HEIGHT).floor().max(1.0) as usize;
        let shown = &self.log[self.log.len().saturating_sub(room)..];
        let height = shown.len() as f32 * LOG_LINE_HEIGHT + 2.0 * PADDING;
        let rect = Rect::new(status.x, status.y - MARGIN * 0.5 - height, status.w, height);
        fill(rect, PANEL);
        neon_outline(rect, LAVENDER);
        for (row, line) in shown.iter().enumerate() {
            let line_rect = Rect::new(rect.x, rect.y + PADDING + row as f32 * LOG_LINE_HEIGHT, rect.w, LOG_LINE_HEIGHT);
            self.ui.text_in(&line.text, line_rect, SMALL_SIZE, if line.error { ERROR } else { LAVENDER });
        }
    }

    fn note(&mut self, text: String) {
        self.add_log(text, false);
    }

    fn error(&mut self, text: String) {
        self.add_log(text, true);
    }

    fn add_log(&mut self, text: String, error: bool) {
        self.log.push(LogLine { text, error });
        if self.log.len() > LOG_LINES {
            self.log.remove(0);
        }
    }

    fn changed(&mut self) {
        self.dirty = true;
    }

    /// Saves now and then: after each change, but while files are being read in, at most every
    /// `SAVE_INTERVAL`.
    fn autosave(&mut self) {
        let time = self.ui.time;
        if self.dirty && time >= self.save_blocked_until && (!self.worker.busy() || time - self.saved_at > SAVE_INTERVAL) {
            self.save();
        }
    }

    fn save(&mut self) {
        if !self.dirty || self.unreadable {
            return;
        }
        match stations::save(&self.folder, &self.library) {
            Ok(_) => {
                self.dirty = false;
                self.saved_at = self.ui.time;
            }
            Err(error) => {
                self.save_blocked_until = self.ui.time + SAVE_RETRY;
                self.error(format!("Cannot save: {error}"));
            }
        }
    }

    /// The tracks whose files are not there.
    fn find_missing(&mut self) {
        let folder = &self.folder;
        self.missing = self.library.stations.iter().flat_map(|station| station.songs.iter().chain(&station.jingles)).filter(|track| !track.path(folder).is_file()).map(|track| track.file.clone()).collect();
    }

    /// How many of the station's tracks are missing.
    fn missing_in(&self, index: usize) -> usize {
        let station = &self.library.stations[index];
        station.songs.iter().chain(&station.jingles).filter(|track| self.missing.contains(&track.file)).count()
    }

    fn index_of(&self, id: u64) -> Option<usize> {
        self.ids.iter().position(|other| *other == id)
    }

    fn selected_index(&self) -> Option<usize> {
        self.selected.and_then(|id| self.index_of(id))
    }

    fn select(&mut self, id: u64) {
        if self.selected != Some(id) {
            self.selected = Some(id);
            (self.scroll.songs, self.scroll.jingles) = (0, 0);
            self.delete_armed = false;
        }
    }

    /// Adds a station at the end of the dial, and gives its lasting id.
    fn push_station(&mut self, station: Station) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        self.library.stations.push(station);
        self.ids.push(id);
        self.changed();
        id
    }

    fn remove_station(&mut self, index: usize) -> Station {
        self.editing = None;
        let station = self.library.stations.remove(index);
        let id = self.ids.remove(index);
        if self.selected == Some(id) {
            self.selected = self.ids.get(index.min(self.ids.len().saturating_sub(1))).copied();
        }
        self.changed();
        station
    }

    /// Moves the station at `from` to before the one now at `to` (to the end, for the length).
    fn move_station(&mut self, from: usize, to: usize) {
        let to = if to > from { to - 1 } else { to };
        if to == from {
            return;
        }
        self.editing = None;
        let station = self.library.stations.remove(from);
        let id = self.ids.remove(from);
        self.library.stations.insert(to, station);
        self.ids.insert(to, id);
        self.changed();
    }

    /// A name no station has yet: `base`, or `base` and a number.
    fn unused_name(&self, base: &str) -> String {
        (1..).map(|number| if number == 1 { base.to_string() } else { format!("{base} {number}") }).find(|name| stations::named(&self.library, name).is_none()).unwrap_or_default()
    }
}
