//! What surrounds the map of the stores: the title and the keys, the list of towns on the left, the
//! store picked with the button that leaps there on the right, and the corners of the frame; and
//! drawing the whole map.

use super::nodes::{dial, AMBER, GREEN, PALE};
use super::{StoreMap, LEAP_TIME, OPENING_TIME};
use crate::osm;
use crate::render::Renderer;
use crate::scenery::zabka::Store;
use crate::ui::hud::Hud;
use crate::ui::map::views::{ATTRIBUTION, ATTRIBUTION_SIZE};
use crate::ui::neon::neon_rect;
use macroquad::prelude::*;

const TITLE: &str = "ŻABI SKOK";
const TITLE_PLACE: (Vec2, f32) = (Vec2::new(46.0, 74.0), 46.0);
const SUBTITLE: &str = "SIEĆ TELEPORTACYJNA ŻABKA";
const SUBTITLE_PLACE: (Vec2, f32) = (Vec2::new(48.0, 100.0), 17.0);
const KEYS: &str = "click / arrows: choose   click again / Enter: leap   wheel: zoom   drag: pan   Esc: back";
/// The keys are written this far above the bottom, pixels, in the middle.
const KEYS_PLACE: (f32, f32) = (44.0, 17.0);
/// The map data attribution is written this far above the bottom, pixels.
const ATTRIBUTION_ABOVE_BOTTOM: f32 = 26.0;
const PANEL_FILL: Color = Color::new(0.0, 0.07, 0.055, 0.8);
const DIM: Color = Color::new(0.4, 0.75, 0.58, 1.0);
/// The list of towns: where it starts, its width, its rows' height (less where they do not all fit,
/// keeping this much free under it), its text's size and inset, pixels.
const LIST: Rect = Rect::new(44.0, 128.0, 250.0, 25.0);
const LIST_BELOW: f32 = 74.0;
const LIST_TEXT_SIZE: f32 = 17.0;
const LIST_INSET: f32 = 14.0;
const LIST_TEXT_DROP: f32 = 0.72;
/// The panel of the store picked: its size and how far it is from the right and the top, pixels.
const PANEL_SIZE: Vec2 = Vec2::new(360.0, 396.0);
const PANEL_MARGIN: Vec2 = Vec2::new(44.0, 128.0);
const PANEL_INSET: f32 = 24.0;
/// The button at its foot: its height, and the size of its text.
const BUTTON_HEIGHT: f32 = 52.0;
const BUTTON_TEXT_SIZE: f32 = 26.0;
/// The dial at its top: its middle down from the top, its radius, and how fast it turns (rad/s).
const DIAL_DOWN: f32 = 92.0;
const DIAL_RADIUS: f32 = 46.0;
const DIAL_RATE: f32 = 0.5;
/// The corners of the frame round the screen: how far from its edges and how long, pixels.
const CORNER_INSET: f32 = 18.0;
const CORNER_LENGTH: f32 = 64.0;
/// The leap turns the screen white-green from this share of its time on.
const FLASH_FROM: f32 = 0.6;
pub const FLASH: Color = Color::new(0.72, 1.0, 0.78, 1.0);

/// The height of a row of the list of `towns` towns and a row for all of them.
fn row_height(towns: usize) -> f32 {
    LIST.h.min((screen_height() - LIST.y - LIST_BELOW) / (towns + 1) as f32)
}

/// The rectangle of the list.
fn list(towns: usize) -> Rect {
    Rect::new(LIST.x, LIST.y, LIST.w, row_height(towns) * (towns + 1) as f32)
}

/// The rectangle of the panel of the store picked, and of its button.
fn panel() -> Rect {
    Rect::new(screen_width() - PANEL_MARGIN.x - PANEL_SIZE.x, PANEL_MARGIN.y, PANEL_SIZE.x, PANEL_SIZE.y)
}

pub(super) fn button() -> Rect {
    let panel = panel();
    Rect::new(panel.x + PANEL_INSET, panel.y + panel.h - PANEL_INSET - BUTTON_HEIGHT, panel.w - 2.0 * PANEL_INSET, BUTTON_HEIGHT)
}

/// The parts of the screen the panels take up, with a store `picked` or not.
pub(super) fn areas(towns: usize, picked: bool) -> Vec<Rect> {
    let title = Rect::new(TITLE_PLACE.0.x, TITLE_PLACE.0.y - TITLE_PLACE.1, LIST.w, TITLE_PLACE.1 + SUBTITLE_PLACE.1 * 2.0);
    let mut areas = vec![title, list(towns)];
    if picked {
        areas.push(panel());
    }
    areas
}

/// Whether the point `at` of the screen is on one of the panels.
pub(super) fn covers(at: Vec2, towns: usize, picked: bool) -> bool {
    areas(towns, picked).iter().any(|area| area.contains(at))
}

/// The row of the list at the point `at` of the screen: 0 all the towns, then each of them.
pub(super) fn row_at(at: Vec2, towns: usize) -> Option<usize> {
    list(towns).contains(at).then(|| (((at.y - LIST.y) / row_height(towns)) as usize).min(towns))
}

/// Which way `offset` (on the ground) points, as on a compass.
fn compass(offset: Vec2) -> &'static str {
    const POINTS: [&str; 8] = ["E", "SE", "S", "SW", "W", "NW", "N", "NE"];
    let eighths = offset.y.atan2(offset.x) / std::f32::consts::FRAC_PI_4;
    POINTS[(eighths.round() as i32).rem_euclid(POINTS.len() as i32) as usize]
}

impl Hud {
    /// The full-screen map of the stores.
    pub fn store_map(&mut self, renderer: &Renderer, stores: &[Store], map: &StoreMap) {
        let view = map.view(self);
        draw_rectangle(0.0, 0.0, view.area.w, view.area.h, BLACK);
        self.map.draw_base(renderer, &view);
        self.map.hologram.draw(&view, stores[map.from].position);
        map.draw_network(self, stores, &view);
        draw_frame();
        self.neon(TITLE, TITLE_PLACE.0.x, TITLE_PLACE.0.y, TITLE_PLACE.1, GREEN);
        self.text(SUBTITLE, SUBTITLE_PLACE.0.x, SUBTITLE_PLACE.0.y, SUBTITLE_PLACE.1, DIM);
        let (screen_w, screen_h) = (screen_width(), screen_height());
        let width = self.measure(KEYS, KEYS_PLACE.1);
        self.text(KEYS, (screen_w - width) * 0.5, screen_h - KEYS_PLACE.0, KEYS_PLACE.1, PALE);
        self.text(ATTRIBUTION, LIST.x, screen_h - ATTRIBUTION_ABOVE_BOTTOM, ATTRIBUTION_SIZE, DIM);
        self.draw_towns(stores, map);
        if let Some(picked) = map.picked {
            self.draw_picked(stores, map.from, picked);
        }
        // the map lights up when it opens, and ends in a flash
        let opening = (1.0 - map.open_for / OPENING_TIME).max(0.0);
        draw_rectangle(0.0, 0.0, screen_w, screen_h, Color::new(0.0, 0.06, 0.04, opening));
        let flash = map.leaping.map_or(0.0, |elapsed| ((elapsed / LEAP_TIME - FLASH_FROM) / (1.0 - FLASH_FROM)).clamp(0.0, 1.0));
        draw_rectangle(0.0, 0.0, screen_w, screen_h, Color { a: flash, ..FLASH });
    }

    /// The list of towns with how many stores they have.
    fn draw_towns(&mut self, stores: &[Store], map: &StoreMap) {
        let (area, row_height) = (list(map.towns.len()), row_height(map.towns.len()));
        draw_rectangle(area.x, area.y, area.w, area.h, PANEL_FILL);
        let all = ("CAŁA SIEĆ", stores.len());
        let rows = std::iter::once(all).chain(map.towns.iter().map(|town| (town.name.as_str(), town.count)));
        for (row, (name, count)) in rows.enumerate() {
            let top = area.y + row as f32 * row_height;
            let pointed = map.pointed_town == Some(row);
            if pointed {
                draw_rectangle(area.x, top, area.w, row_height, Color { a: 0.22, ..GREEN });
            }
            let here = row > 0 && name == stores[map.from].town;
            let color = if here { AMBER } else if pointed || row == 0 { PALE } else { DIM };
            let baseline = top + row_height * LIST_TEXT_DROP;
            self.text(name, area.x + LIST_INSET, baseline, LIST_TEXT_SIZE, color);
            let count = count.to_string();
            let right = area.x + area.w - LIST_INSET - self.measure(&count, LIST_TEXT_SIZE);
            self.text(&count, right, baseline, LIST_TEXT_SIZE, color);
        }
        draw_rectangle(area.x, area.y, 3.0, area.h, GREEN);
    }

    /// The panel of the store picked: its number, where it is and how far, and the button.
    fn draw_picked(&mut self, stores: &[Store], from: usize, picked: usize) {
        let (store, area) = (&stores[picked], panel());
        draw_rectangle(area.x, area.y, area.w, area.h, PANEL_FILL);
        neon_rect(area.x, area.y, area.w, area.h, GREEN);
        let centre = vec2(area.x + area.w * 0.5, area.y + DIAL_DOWN);
        let turn = get_time() as f32 * DIAL_RATE;
        dial(centre, DIAL_RADIUS, (36, 6.0), turn, Color { a: 0.8, ..GREEN });
        dial(centre, DIAL_RADIUS + 11.0, (12, 10.0), -turn * 1.6, Color { a: 0.4, ..GREEN });
        let number = format!("{:03}", picked + 1);
        self.centred(&number, centre.x, centre.y + 13.0, 38.0, PALE);
        let offset = store.position - stores[from].position;
        let (latitude, longitude) = osm::unproject(store.position);
        // (down from the dial: the text, its size and colour, and whether it glows)
        let lines: [(String, f32, f32, Color); 4] = [
            (store.address.clone(), 190.0, 27.0, PALE),
            (store.town.clone(), 220.0, 20.0, GREEN),
            (format!("{:.1} km {}", offset.length() / 1000.0, compass(offset)), 258.0, 22.0, AMBER),
            (format!("{latitude:.4}° N  {longitude:.4}° E"), 284.0, 15.0, DIM),
        ];
        for (text, down, size, color) in lines {
            // long addresses are written smaller
            let size = size.min(size * (area.w - 2.0 * PANEL_INSET) / self.measure(&text, size).max(1.0)).floor();
            self.centred(&text, centre.x, area.y + down, size, color);
        }
        let button = button();
        let pointed = button.contains(Vec2::from(mouse_position()));
        draw_rectangle(button.x, button.y, button.w, button.h, Color { a: if pointed { 0.45 } else { 0.22 }, ..GREEN });
        neon_rect(button.x, button.y, button.w, button.h, GREEN);
        self.centred("SKOK!  [ENTER]", centre.x, button.y + button.h * 0.5 + BUTTON_TEXT_SIZE * 0.36, BUTTON_TEXT_SIZE, WHITE);
    }

    /// Neon text in the middle of `centre`.
    fn centred(&mut self, text: &str, centre: f32, y: f32, size: f32, color: Color) {
        let width = self.measure(text, size);
        self.neon(text, (centre - width * 0.5).round(), y, size, color);
    }
}

/// The corners of the frame round the screen.
fn draw_frame() {
    let (right, bottom) = (screen_width() - CORNER_INSET, screen_height() - CORNER_INSET);
    for (x, y, across, down) in [(CORNER_INSET, CORNER_INSET, 1.0, 1.0), (right, CORNER_INSET, -1.0, 1.0), (right, bottom, -1.0, -1.0), (CORNER_INSET, bottom, 1.0, -1.0)] {
        for (thickness, alpha) in [(6.0, 0.15), (2.0, 0.9)] {
            let color = Color { a: alpha, ..GREEN };
            draw_line(x, y, x + across * CORNER_LENGTH, y, thickness, color);
            draw_line(x, y, x, y + down * CORNER_LENGTH, thickness, color);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_compass_points_the_right_way() {
        // (y runs south)
        assert_eq!(compass(vec2(0.0, -5.0)), "N");
        assert_eq!(compass(vec2(5.0, 0.1)), "E");
        assert_eq!(compass(vec2(-5.0, 5.0)), "SW");
        assert_eq!(compass(vec2(-5.0, -0.1)), "W");
    }
}
