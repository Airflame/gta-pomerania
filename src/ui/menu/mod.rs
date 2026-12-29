//! The menus: the title menu at the start (New game, Load game, Settings, Quit); the pause menu
//! (Esc: Resume, Save game, Load game, Settings, Quit); and the spawn menus, which pick a car (N) or
//! an aircraft (J) to appear in front of the player.
//! They work with the keyboard (arrows or W / S, Enter, Left / Right, Esc) and the mouse.
//!
//! - `settings_page`: the rows of the settings (render distance, light distance, mouse
//!   sensitivity, radio volume, season, weather)
//! - `slots`: the pages of the saved games
//! - `draw`: the layout, and drawing it

mod draw;
mod settings_page;
mod slots;

pub use slots::SlotUse;

use crate::saves::{Saves, SLOT_COUNT};
use crate::settings::Settings;
use crate::vehicle::aircraft::AIRCRAFT;
use crate::vehicle::car::CARS;
use crate::vehicle::VehicleKind;
use draw::value_left;
use macroquad::prelude::*;
use settings_page::{is_slider, set_slider, slider_at, step_choice, step_slider, SETTINGS};
use slots::SlotList;

/// What the game should do after the menu has handled this frame's input.
#[derive(PartialEq, Debug)]
pub enum Action {
    None,
    /// start a new game (from the title menu)
    NewGame,
    /// the menu was closed: the game goes on
    Resume,
    Quit,
    /// save the game to this slot, or load the one in it (the menu stays open: see `finish` and
    /// `fail`)
    Save(usize),
    Load(usize),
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

/// The rows of the title and the pause menu.
#[derive(Clone, Copy, PartialEq)]
enum Item {
    NewGame,
    Resume,
    SaveGame,
    LoadGame,
    Settings,
    Quit,
}

impl Item {
    fn label(self) -> &'static str {
        match self {
            Item::NewGame => "New game",
            Item::Resume => "Resume",
            Item::SaveGame => "Save game",
            Item::LoadGame => "Load game",
            Item::Settings => "Settings",
            Item::Quit => "Quit",
        }
    }
}

const TITLE_ITEMS: [Item; 4] = [Item::NewGame, Item::LoadGame, Item::Settings, Item::Quit];
const PAUSE_ITEMS: [Item; 5] = [Item::Resume, Item::SaveGame, Item::LoadGame, Item::Settings, Item::Quit];

#[derive(Clone, Copy, PartialEq)]
enum Page {
    Title,
    Pause,
    Settings,
    /// pick a slot to save to or to load
    Slots(SlotUse),
    /// pick a vehicle to spawn (a menu of its own, not reached from the pause menu)
    Spawn(Fleet),
}

impl Page {
    /// The rows of the title and the pause menu (none on the other pages).
    fn items(self) -> &'static [Item] {
        match self {
            Page::Title => &TITLE_ITEMS,
            Page::Pause => &PAUSE_ITEMS,
            _ => &[],
        }
    }

    fn rows(self) -> usize {
        match self {
            Page::Title | Page::Pause => self.items().len(),
            // the values, and Back
            Page::Settings => SETTINGS.len() + 1,
            Page::Slots(_) => SLOT_COUNT + 1,
            // and Cancel
            Page::Spawn(fleet) => fleet.kinds().len() + 1,
        }
    }

    /// The row of the title or the pause menu that opens this page.
    fn opened_by(self) -> Option<Item> {
        match self {
            Page::Settings => Some(Item::Settings),
            Page::Slots(SlotUse::Save) => Some(Item::SaveGame),
            Page::Slots(SlotUse::Load) => Some(Item::LoadGame),
            Page::Title | Page::Pause | Page::Spawn(_) => None,
        }
    }
}

/// The number keys pick a vehicle in a spawn menu straight away.
const NUMBER_KEYS: [KeyCode; 9] = [KeyCode::Key1, KeyCode::Key2, KeyCode::Key3, KeyCode::Key4, KeyCode::Key5, KeyCode::Key6, KeyCode::Key7, KeyCode::Key8, KeyCode::Key9];

pub struct Menu {
    pub open: bool,
    page: Page,
    /// the page Back leads to: the title menu until a game is started, then the pause menu
    home: Page,
    selected: usize,
    slots: SlotList,
    /// shown in place of the hint until the next page or row (why a game was not saved or loaded)
    notice: Option<String>,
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

impl Menu {
    pub fn new() -> Menu {
        Menu { open: false, page: Page::Pause, home: Page::Pause, selected: 0, slots: SlotList::new(), notice: None, picked: [0; 2], last_mouse: Vec2::ZERO, sliding: None }
    }

    /// Opens the title menu, until a game is started (see `finish`).
    pub fn open_title(&mut self) {
        self.open = true;
        self.home = Page::Title;
        self.show(Page::Title, 0);
    }

    pub fn open_pause(&mut self) {
        self.open = true;
        self.show(Page::Pause, 0);
    }

    pub fn open_settings(&mut self) {
        self.open = true;
        self.show(Page::Settings, 0);
    }

    /// Opens the page of the saved games to save one or to load one.
    pub fn open_slots(&mut self, slot_use: SlotUse, saves: &Saves) {
        self.open = true;
        let selected = self.slots.open(slot_use, saves);
        self.show(Page::Slots(slot_use), selected);
    }

    /// Opens a spawn menu, on the vehicle picked there last time.
    pub fn open_spawn(&mut self, fleet: Fleet) {
        self.open = true;
        self.show(Page::Spawn(fleet), self.picked[fleet as usize]);
    }

    /// Closes the menu: a game was started, or saved to or loaded from `slot`.
    pub fn finish(&mut self, slot: Option<usize>) {
        self.open = false;
        self.home = Page::Pause;
        if let Some(slot) = slot {
            self.slots.set_current(slot);
        }
    }

    /// Tells the player why the slot they picked was not saved to or loaded.
    pub fn fail(&mut self, reason: &str) {
        self.slots.stop_asking();
        self.notice = Some(reason.to_string());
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

    fn show(&mut self, page: Page, selected: usize) {
        self.page = page;
        self.notice = None;
        self.selected = selected;
    }

    /// Selects a row; moving to another one takes back what was asked or told about the last.
    fn select(&mut self, row: usize) {
        if row != self.selected {
            self.selected = row;
            self.notice = None;
            self.slots.stop_asking();
        }
    }

    /// Back to the title or the pause menu, on the row that led to this page.
    fn go_back(&mut self) {
        let opened_by = self.page.opened_by();
        let row = self.home.items().iter().position(|item| Some(*item) == opened_by).unwrap_or(0);
        self.show(self.home, row);
    }

    /// What Esc does in the open menu.
    fn escape(&mut self) -> Action {
        match self.page {
            Page::Title => {}
            Page::Pause | Page::Spawn(_) => {
                self.open = false;
                return Action::Resume;
            }
            Page::Slots(_) if self.slots.is_asking() => self.slots.stop_asking(),
            Page::Settings | Page::Slots(_) => self.go_back(),
        }
        Action::None
    }

    /// Chooses a row of the title or the pause menu.
    fn choose(&mut self, item: Item, saves: &Saves) -> Action {
        match item {
            Item::NewGame => return Action::NewGame,
            Item::Resume => {
                self.open = false;
                return Action::Resume;
            }
            Item::Quit => return Action::Quit,
            Item::SaveGame => self.open_slots(SlotUse::Save, saves),
            Item::LoadGame => self.open_slots(SlotUse::Load, saves),
            Item::Settings => self.open_settings(),
        }
        Action::None
    }

    /// Esc opens the menu; while it is open, handles its input (and changes and saves `settings`,
    /// and looks up what is in `saves`).
    pub fn update(&mut self, settings: &mut Settings, saves: &Saves) -> Action {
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
                self.open_pause();
            }
            return Action::None;
        }
        if is_key_pressed(KeyCode::Escape) {
            return self.escape();
        }

        let rows = self.page.rows();
        if pressed(&[KeyCode::Up, KeyCode::W]) {
            self.select((self.selected + rows - 1) % rows);
        }
        if pressed(&[KeyCode::Down, KeyCode::S, KeyCode::Tab]) {
            self.select((self.selected + 1) % rows);
        }
        let hovered = (0..rows).find(|&row| self.row_rect(row).contains(mouse));
        let clicked = is_mouse_button_pressed(MouseButton::Left) && hovered.is_some();
        if let Some(row) = hovered.filter(|_| moved || clicked) {
            self.select(row);
        }
        let activate = clicked || pressed(&[KeyCode::Enter, KeyCode::KpEnter, KeyCode::Space]);
        let step = pressed(&[KeyCode::Right, KeyCode::D]) as i32 - pressed(&[KeyCode::Left, KeyCode::A]) as i32;
        if let Page::Spawn(fleet) = self.page
            && let Some(index) = NUMBER_KEYS.iter().take(fleet.kinds().len()).position(|key| is_key_pressed(*key))
        {
            return self.pick(fleet, index);
        }

        match (self.page, self.selected) {
            (Page::Title | Page::Pause, row) if activate => return self.choose(self.page.items()[row], saves),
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
                step_choice(row, self.row_rect(row), settings, clicked.then_some(mouse), step);
                settings.save();
            }
            (Page::Slots(slot_use), slot) if slot < SLOT_COUNT && activate => return self.slots.pick(slot_use, slot),
            (Page::Settings | Page::Slots(_), _) if activate => self.go_back(),
            (Page::Spawn(fleet), index) if activate => return self.pick(fleet, index),
            _ => {}
        }
        Action::None
    }
}
