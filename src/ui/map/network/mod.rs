//! "Żabi Skok": the map of all the Żabka stores that the portals in them open, where the player
//! picks the one to leap to. It is drawn as a hologram of the region with the stores as a network
//! over it. Here is its state and what the keys and the mouse do to it.
//!
//! - `hologram`: the map of the region turned into a hologram
//! - `nodes`: the stores and the links between them
//! - `panels`: the title, the list of towns, the store picked, and the frame round it all

mod hologram;
mod nodes;
mod panels;

pub(super) use hologram::Hologram;
pub use panels::FLASH;

use super::View;
use crate::scenery::zabka::Store;
use crate::ui::hud::Hud;
use macroquad::prelude::*;

/// The map is zoomed like the full-screen map (1: the whole region fits), by this factor a notch,
/// within these limits; this is how much of the screen's shorter side a town picked from the list
/// fills, and this many metres it shows at least.
const ZOOM_STEP: f32 = 1.25;
const ZOOMS: (f32, f32) = (0.8, 60.0);
const TOWN_FILL: f32 = 0.62;
const MIN_TOWN_SIZE: f32 = 2200.0;
/// The view eases to where it is wanted at this rate, 1/s.
const VIEW_RATE: f32 = 7.0;
/// The store picked with the keys is kept within this share of the screen round its middle.
const KEPT_IN_VIEW: f32 = 0.3;
/// A store is pointed at within this many pixels; the mouse drags the map once it has moved this
/// many with the button down.
const POINT_REACH: f32 = 18.0;
const DRAG_THRESHOLD: f32 = 5.0;
/// Going from store to store with the arrows, stores off the direction count as this many times
/// further per unit of their distance sideways, and only those within this much of it at all
/// (cosine).
const SIDEWAYS_WEIGHT: f32 = 2.0;
const MIN_ALIGNMENT: f32 = 0.35;
/// How long the map takes to appear and the leap to play, s.
const OPENING_TIME: f32 = 0.45;
const LEAP_TIME: f32 = 0.9;

/// What comes of a frame of the map.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// it stays open
    Open,
    /// the player turned it off
    Closed,
    /// the player leapt to this store
    Arrived(usize),
}

/// The stores of a town, for the list.
struct Town {
    name: String,
    count: usize,
    low: Vec2,
    high: Vec2,
}

/// The part of the world shown: its middle and the zoom.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Sight {
    centre: Vec2,
    zoom: f32,
}

/// The open map.
pub struct StoreMap {
    /// the store the player is in, and the one picked
    from: usize,
    picked: Option<usize>,
    /// the store and the row of the list the mouse points at
    pointed: Option<usize>,
    pointed_town: Option<usize>,
    /// the towns, those with the most stores first; before them the list has a row for all of them
    towns: Vec<Town>,
    /// the pairs of neighbouring stores that are linked
    links: Vec<(usize, usize)>,
    sight: Sight,
    wanted: Sight,
    /// where the mouse button went down, if it is down on the map, and whether it has dragged
    /// the map since
    pressed: Option<(Vec2, bool)>,
    last_mouse: Vec2,
    /// how long the map has been open, and how long the leap has been playing, s
    open_for: f32,
    leaping: Option<f32>,
}

impl StoreMap {
    /// The map opened in store `from`, showing its town.
    pub fn new(stores: &[Store], from: usize, hud: &Hud) -> StoreMap {
        let whole = Sight { centre: stores[from].position, zoom: 1.0 };
        let mut map = StoreMap {
            from,
            picked: None,
            pointed: None,
            pointed_town: None,
            links: nodes::links(stores),
            towns: towns(stores),
            sight: whole,
            wanted: whole,
            pressed: None,
            last_mouse: Vec2::from(mouse_position()),
            open_for: 0.0,
            leaping: None,
        };
        // (from the whole region it falls towards the town)
        map.show_town(map.towns.iter().position(|town| town.name == stores[from].town), hud);
        map
    }

    /// One frame of the map, `dt` seconds long: the keys, the mouse, the moving view and the leap.
    pub fn update(&mut self, stores: &[Store], hud: &Hud, dt: f32) -> Outcome {
        self.open_for += dt;
        let ease = 1.0 - (-VIEW_RATE * dt).exp();
        self.sight.centre = self.sight.centre.lerp(self.wanted.centre, ease);
        self.sight.zoom *= (self.wanted.zoom / self.sight.zoom).powf(ease);
        if let (Some(elapsed), Some(store)) = (self.leaping.as_mut(), self.picked) {
            *elapsed += dt;
            return if *elapsed >= LEAP_TIME { Outcome::Arrived(store) } else { Outcome::Open };
        }
        if is_key_pressed(KeyCode::Escape) || is_key_pressed(KeyCode::E) || is_key_pressed(KeyCode::M) {
            return Outcome::Closed;
        }
        self.use_mouse(stores, hud);
        self.use_keys(stores, hud);
        Outcome::Open
    }

    /// The map's view now.
    fn view(&self, hud: &Hud) -> View {
        hud.full_screen_view(self.sight.centre, self.sight.zoom)
    }

    /// Shows the town at `index` of the list, or with None all of them.
    fn show_town(&mut self, index: Option<usize>, hud: &Hud) {
        let Some(town) = index.map(|index| &self.towns[index]) else {
            let (low, high) = self.towns.iter().fold((Vec2::INFINITY, Vec2::NEG_INFINITY), |(low, high), town| (low.min(town.low), high.max(town.high)));
            self.wanted = Sight { centre: (low + high) * 0.5, zoom: 1.0 };
            return;
        };
        let size = (town.high - town.low).max_element().max(MIN_TOWN_SIZE);
        let scale = screen_width().min(screen_height()) * TOWN_FILL / size;
        self.wanted = Sight { centre: (town.low + town.high) * 0.5, zoom: (scale / hud.map.full_map_scale(1.0)).clamp(ZOOMS.0, ZOOMS.1) };
    }

    /// The mouse: the wheel zooms round the pointer, dragging moves the map, a click picks a store
    /// or a town, a click on the store picked (or on the button) leaps there.
    fn use_mouse(&mut self, stores: &[Store], hud: &Hud) {
        let mouse = Vec2::from(mouse_position());
        let moved = mouse - self.last_mouse;
        self.last_mouse = mouse;
        let view = self.view(hud);
        let on_button = self.picked.is_some() && panels::button().contains(mouse);
        let on_panel = panels::covers(mouse, self.towns.len(), self.picked.is_some());
        self.pointed_town = panels::row_at(mouse, self.towns.len());
        self.pointed = if on_panel { None } else { nodes::at(stores, &view, mouse, POINT_REACH) };
        let wheel = mouse_wheel().1;
        if wheel != 0.0 && !on_panel {
            let zoom = (self.wanted.zoom * if wheel > 0.0 { ZOOM_STEP } else { 1.0 / ZOOM_STEP }).clamp(ZOOMS.0, ZOOMS.1);
            // (the point under the pointer stays there)
            let offset = (mouse - view.area.center()) / hud.map.full_map_scale(1.0);
            self.wanted.centre += offset * (1.0 / self.wanted.zoom - 1.0 / zoom);
            self.wanted.zoom = zoom;
        }
        if is_mouse_button_pressed(MouseButton::Left) {
            if on_button {
                self.leap();
            } else if let Some(row) = self.pointed_town {
                self.show_town(row.checked_sub(1), hud);
            } else if !on_panel {
                self.pressed = Some((mouse, false));
            }
        }
        let Some((start, dragging)) = self.pressed.as_mut() else { return };
        *dragging |= mouse.distance(*start) > DRAG_THRESHOLD;
        if *dragging {
            let shift = moved / view.pixels_per_metre;
            self.sight.centre -= shift;
            self.wanted.centre -= shift;
        }
        if !is_mouse_button_down(MouseButton::Left) {
            let clicked = !*dragging;
            self.pressed = None;
            match self.pointed {
                Some(store) if clicked && self.picked == Some(store) => self.leap(),
                Some(store) if clicked && store != self.from => self.picked = Some(store),
                _ => {}
            }
        }
    }

    /// The keys: the arrows (or WASD) go from store to store, Enter (or Space) leaps, + and - zoom.
    fn use_keys(&mut self, stores: &[Store], hud: &Hud) {
        let directions = [
            (KeyCode::Left, KeyCode::A, vec2(-1.0, 0.0)),
            (KeyCode::Right, KeyCode::D, vec2(1.0, 0.0)),
            (KeyCode::Up, KeyCode::W, vec2(0.0, -1.0)),
            (KeyCode::Down, KeyCode::S, vec2(0.0, 1.0)),
        ];
        for (arrow, letter, direction) in directions {
            if (is_key_pressed(arrow) || is_key_pressed(letter))
                && let Some(store) = next_store(stores, self.picked.unwrap_or(self.from), self.from, direction)
            {
                self.picked = Some(store);
                let wanted = hud.full_screen_view(self.wanted.centre, self.wanted.zoom);
                let offset = (wanted.to_screen(stores[store].position) - wanted.area.center()).abs();
                if offset.x > wanted.area.w * KEPT_IN_VIEW || offset.y > wanted.area.h * KEPT_IN_VIEW {
                    self.wanted.centre = stores[store].position;
                }
            }
        }
        let zooming = (is_key_pressed(KeyCode::Equal) || is_key_pressed(KeyCode::KpAdd)) as i32 - (is_key_pressed(KeyCode::Minus) || is_key_pressed(KeyCode::KpSubtract)) as i32;
        if zooming != 0 {
            self.wanted.zoom = (self.wanted.zoom * ZOOM_STEP.powi(zooming)).clamp(ZOOMS.0, ZOOMS.1);
        }
        if self.picked.is_some() && [KeyCode::Enter, KeyCode::KpEnter, KeyCode::Space].into_iter().any(is_key_pressed) {
            self.leap();
        }
    }

    /// Starts the leap to the store picked.
    fn leap(&mut self) {
        self.leaping = Some(0.0);
    }

    /// Picks the store furthest away, for demos.
    pub fn pick_furthest(&mut self, stores: &[Store]) {
        let here = stores[self.from].position;
        self.picked = (0..stores.len()).filter(|store| *store != self.from).max_by(|store_a, store_b| {
            let distance = |store: &usize| stores[*store].position.distance(here);
            distance(store_a).total_cmp(&distance(store_b))
        });
    }
}

/// The towns with stores, those with the most first (then by name).
fn towns(stores: &[Store]) -> Vec<Town> {
    let mut towns: Vec<Town> = Vec::new();
    for store in stores {
        match towns.iter_mut().find(|town| town.name == store.town) {
            Some(town) => {
                town.count += 1;
                town.low = town.low.min(store.position);
                town.high = town.high.max(store.position);
            }
            None => towns.push(Town { name: store.town.clone(), count: 1, low: store.position, high: store.position }),
        }
    }
    towns.sort_by(|town_a, town_b| town_b.count.cmp(&town_a.count).then_with(|| town_a.name.cmp(&town_b.name)));
    towns
}

/// The next store (other than `except`) from store `here` in a `direction` on the map, if there is
/// one that way.
fn next_store(stores: &[Store], here: usize, except: usize, direction: Vec2) -> Option<usize> {
    let cost = |store: usize| {
        let offset = stores[store].position - stores[here].position;
        let ahead = offset.dot(direction);
        (ahead > 0.0 && ahead > offset.length() * MIN_ALIGNMENT).then(|| ahead + SIDEWAYS_WEIGHT * offset.perp_dot(direction).abs())
    };
    (0..stores.len())
        .filter(|store| *store != here && *store != except)
        .filter_map(|store| Some((store, cost(store)?)))
        .min_by(|(_, cost_a), (_, cost_b)| cost_a.total_cmp(cost_b))
        .map(|(store, _)| store)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stores() -> Vec<Store> {
        let places = [("Koszalin", 0.0, 0.0), ("Koszalin", 500.0, 40.0), ("Koszalin", 0.0, 900.0), ("Mielno", -6000.0, -8000.0), ("Koszalin", 700.0, 400.0)];
        places.into_iter().map(|(town, x, y)| Store::for_tests(town, vec2(x, y))).collect()
    }

    #[test]
    fn arrows_go_to_the_nearest_store_that_way() {
        let stores = stores();
        assert_eq!(next_store(&stores, 0, 0, vec2(1.0, 0.0)), Some(1));
        assert_eq!(next_store(&stores, 0, 0, vec2(0.0, 1.0)), Some(2));
        assert_eq!(next_store(&stores, 0, 0, vec2(0.0, -1.0)), Some(3), "the only one that way");
        assert_eq!(next_store(&stores, 4, 0, vec2(1.0, 0.0)), None, "none that way");
        assert_eq!(next_store(&stores, 1, 0, vec2(-1.0, 0.0)), Some(2), "not back to where one stands");
    }

    #[test]
    fn towns_are_listed_by_their_stores() {
        let towns = towns(&stores());
        let listed: Vec<(&str, usize)> = towns.iter().map(|town| (town.name.as_str(), town.count)).collect();
        assert_eq!(listed, [("Koszalin", 4), ("Mielno", 1)]);
        assert_eq!((towns[0].low, towns[0].high), (Vec2::ZERO, vec2(700.0, 900.0)));
    }
}
