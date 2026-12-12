//! The pause menu (Esc): Resume, Settings (render distance), Quit; and the aircraft menu (J),
//! which picks what to spawn: the prop plane, the jet or the flying saucer.
//! Works with the keyboard (arrows or W / S, Enter, Left / Right, Esc) and the mouse.

use crate::hud::{self, Hud};
use crate::settings::Settings;
use crate::aircraft::AIRCRAFT;
use crate::vehicle::Kind;
use macroquad::prelude::*;

/// What the game should do after the menu has handled this frame's input.
#[derive(PartialEq)]
pub enum Action {
    None,
    /// the menu was closed: the game goes on
    Resume,
    Quit,
    /// the menu was closed with an aircraft picked to appear in front of the player
    Spawn(Kind),
}

#[derive(Clone, Copy, PartialEq)]
enum Page {
    Main,
    Settings,
    /// pick an aircraft to spawn (a menu of its own, not reached from the main page)
    Aircraft,
}

impl Page {
    fn rows(self) -> usize {
        match self {
            Page::Main => 3,
            Page::Settings => 2,
            Page::Aircraft => AIRCRAFT.len() + 1,
        }
    }
}

const BOX_W: f32 = 520.0;
/// height of the title above the rows
const TITLE_H: f32 = 110.0;
const ROW_H: f32 = 54.0;
/// room below the rows for the hint line
const FOOT_H: f32 = 56.0;
/// width of the value column of a settings row ("< 1100 m >")
const VALUE_W: f32 = 190.0;

pub struct Menu {
    pub open: bool,
    page: Page,
    sel: usize,
    /// the mouse picks a row only when it moves (so it does not fight the keyboard)
    last_mouse: Vec2,
}

fn pressed(keys: &[KeyCode]) -> bool {
    keys.iter().any(|k| is_key_pressed(*k))
}

impl Menu {
    pub fn new() -> Menu {
        Menu { open: false, page: Page::Main, sel: 0, last_mouse: Vec2::ZERO }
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

    /// Opens the aircraft menu, on the aircraft picked last time.
    pub fn open_aircraft(&mut self) {
        self.open = true;
        let last = if self.page == Page::Aircraft { self.sel.min(AIRCRAFT.len() - 1) } else { 0 };
        self.show(Page::Aircraft, last);
    }

    fn box_rect(&self) -> Rect {
        let h = TITLE_H + self.page.rows() as f32 * ROW_H + FOOT_H;
        Rect::new(((screen_width() - BOX_W) * 0.5).round(), ((screen_height() - h) * 0.5).round(), BOX_W, h)
    }

    fn row_rect(&self, i: usize) -> Rect {
        let b = self.box_rect();
        Rect::new(b.x + 28.0, b.y + TITLE_H + i as f32 * ROW_H, b.w - 56.0, ROW_H - 8.0)
    }

    fn show(&mut self, page: Page, sel: usize) {
        self.page = page;
        self.sel = sel;
    }

    /// Esc opens the menu; while it is open, handles its input (and changes and saves `settings`).
    pub fn update(&mut self, settings: &mut Settings) -> Action {
        let mouse = Vec2::from(mouse_position());
        let moved = mouse != self.last_mouse;
        self.last_mouse = mouse;
        if !self.open {
            if is_key_pressed(KeyCode::Escape) {
                self.open_at(false);
            }
            return Action::None;
        }
        if is_key_pressed(KeyCode::Escape) {
            if matches!(self.page, Page::Main | Page::Aircraft) {
                self.open = false;
                return Action::Resume;
            }
            self.show(Page::Main, 1);
            return Action::None;
        }

        let rows = self.page.rows();
        if pressed(&[KeyCode::Up, KeyCode::W]) {
            self.sel = (self.sel + rows - 1) % rows;
        }
        if pressed(&[KeyCode::Down, KeyCode::S, KeyCode::Tab]) {
            self.sel = (self.sel + 1) % rows;
        }
        let hover = (0..rows).find(|&i| self.row_rect(i).contains(mouse));
        if let Some(i) = hover.filter(|_| moved) {
            self.sel = i;
        }
        let clicked = is_mouse_button_pressed(MouseButton::Left) && hover.is_some();
        if let Some(i) = hover.filter(|_| clicked) {
            self.sel = i;
        }
        let activate = clicked || pressed(&[KeyCode::Enter, KeyCode::KpEnter, KeyCode::Space]);
        let step = pressed(&[KeyCode::Right, KeyCode::D]) as i32 - pressed(&[KeyCode::Left, KeyCode::A]) as i32;
        if self.page == Page::Aircraft {
            // the number keys pick an aircraft straight away
            let digits = [KeyCode::Key1, KeyCode::Key2, KeyCode::Key3, KeyCode::Key4];
            if let Some(k) = digits.iter().take(AIRCRAFT.len()).position(|k| is_key_pressed(*k)) {
                self.sel = k;
                self.open = false;
                return Action::Spawn(AIRCRAFT[k]);
            }
        }

        match (self.page, self.sel) {
            (Page::Main, 0) if activate => {
                self.open = false;
                return Action::Resume;
            }
            (Page::Main, 1) if activate => self.show(Page::Settings, 0),
            (Page::Main, 2) if activate => return Action::Quit,
            (Page::Settings, 0) if activate || step != 0 => {
                if clicked {
                    // the arrows around the value step down or up; the rest of the row steps up
                    let r = self.row_rect(0);
                    let mid = r.right() - 16.0 - VALUE_W * 0.5;
                    if mouse.x > r.right() - 16.0 - VALUE_W {
                        settings.step_distance(if mouse.x < mid { -1 } else { 1 }, false);
                    } else {
                        settings.step_distance(1, true);
                    }
                } else if step != 0 {
                    settings.step_distance(step, false);
                } else {
                    settings.step_distance(1, true);
                }
                settings.save();
            }
            (Page::Settings, 1) if activate => self.show(Page::Main, 1),
            (Page::Aircraft, k) if activate => {
                self.open = false;
                return match AIRCRAFT.get(k) {
                    Some(kind) => Action::Spawn(*kind),
                    None => Action::Resume,
                };
            }
            _ => {}
        }
        Action::None
    }

    /// The dimmed screen and the menu box over it (nothing when the menu is closed).
    pub fn draw(&self, hud: &mut Hud, settings: &Settings) {
        if !self.open {
            return;
        }
        draw_rectangle(0.0, 0.0, screen_width(), screen_height(), Color::from_rgba(8, 4, 20, 150));
        let b = self.box_rect();
        draw_rectangle(b.x, b.y, b.w, b.h, Color::from_rgba(18, 6, 36, 235));
        hud::neon_rect(b.x, b.y, b.w, b.h, hud::PINK);

        let title = match self.page {
            Page::Main => "Paused",
            Page::Settings => "Settings",
            Page::Aircraft => "Take to the sky",
        };
        let tw = hud.measure_title(title, 56.0);
        hud.neon_title(title, b.x + (b.w - tw) * 0.5, b.y + 78.0, 56.0, hud::PINK);

        for i in 0..self.page.rows() {
            let r = self.row_rect(i);
            let selected = i == self.sel;
            if selected {
                draw_rectangle(r.x, r.y, r.w, r.h, Color::new(hud::PINK.r, hud::PINK.g, hud::PINK.b, 0.16));
                draw_rectangle_lines(r.x, r.y, r.w, r.h, 2.0, Color::new(hud::PINK.r, hud::PINK.g, hud::PINK.b, 0.8));
            }
            let col = if selected { hud::CYAN } else { hud::LAVENDER };
            let size = 26.0;
            let base = r.y + r.h * 0.5 + 9.0;
            let (label, value) = match (self.page, i) {
                (Page::Main, _) => (["Resume", "Settings", "Quit"][i], None),
                (Page::Settings, 0) => ("Render distance", Some(format!("<  {:.0} m  >", settings.render_distance))),
                (Page::Settings, _) => ("Back", None),
                (Page::Aircraft, k) => match AIRCRAFT.get(k) {
                    Some(Kind::Saucer) => (Kind::Saucer.spec().name, Some("tractor beam".to_string())),
                    Some(kind) => (kind.spec().name, Some(format!("{:.0} km/h", (kind.spec().max_speed * 0.36).round() * 10.0))),
                    None => ("Cancel", None),
                },
            };
            match value {
                Some(v) => {
                    let label = match self.page {
                        Page::Aircraft => format!("{}  {label}", i + 1),
                        _ => label.to_string(),
                    };
                    hud.neon(&label, r.x + 18.0, base, size, col);
                    let w = hud.measure(&v, size);
                    let centre = r.right() - 16.0 - VALUE_W * 0.5;
                    hud.neon(&v, centre - w * 0.5, base, size, if selected { hud::PINK } else { hud::LAVENDER });
                }
                None => {
                    let w = hud.measure(label, size);
                    hud.neon(label, r.x + (r.w - w) * 0.5, base, size, col);
                }
            }
        }

        let hint = match self.page {
            Page::Settings => "Up / Down: select    Left / Right: change    Esc: back",
            Page::Main => "Up / Down: select    Enter: confirm    Esc: resume",
            Page::Aircraft => "1-3 or Up / Down, Enter: spawn    Esc: cancel",
        };
        let size = 16.0;
        let w = hud.measure(hint, size);
        hud.text(hint, b.x + (b.w - w) * 0.5, b.bottom() - 22.0, size, Color::from_rgba(200, 180, 230, 255));
    }
}
