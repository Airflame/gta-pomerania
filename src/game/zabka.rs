//! What goes on in the Żabka stores: the assistant behind the counter, and the portal at the
//! back ("Żabi Skok"), which opens the map of the stores and takes the player to the one they
//! pick.

use super::person::{Gait, Look, Pose};
use super::{Game, Inside};
use crate::geometry::lerp_angle;
use crate::render::{GpuMesh, Renderer};
use crate::scenery::zabka::{self, Store};
use crate::ui::map::{Outcome, StoreMap, FLASH};
use crate::ui::neon::SUNSET;
use macroquad::prelude::*;

/// The portal is used from this near the middle of its pad, m.
const PORTAL_REACH: f32 = 1.9;
/// After a leap the player stands this far off the middle of the pad towards the door, m: away from
/// the wall behind the camera.
const ARRIVAL_STEP: f32 = 0.9;
/// The swirl in its ring turns at this rate, and a second one the other way at this, rad/s.
const SWIRL_RATE: f32 = -1.5;
const SECOND_SWIRL_RATE: f32 = 0.6;
/// After a leap the flash fades in this long, s.
const FLASH_TIME: f32 = 0.8;
/// The hint by the portal: this share of the screen's height down, and its size.
const HINT_HEIGHT_SHARE: f32 = 0.74;
const HINT_SIZE: f32 = 30.0;
const HINT: &str = "E: Żabi Skok";
/// The assistant, in the green of the chain, looks round at the player within this distance (m),
/// up to this far round (radians).
const ASSISTANT_LOOK: Look = Look { shirt: [0.1, 0.62, 0.3], trousers: [0.16, 0.17, 0.2], skin: [0.95, 0.78, 0.67], hair: [0.62, 0.45, 0.25] };
const NOTICED: f32 = 8.0;
const MAX_TURN: f32 = 1.0;

/// What the stores need besides their insides.
pub(super) struct Stores {
    /// the light turning in the portals
    swirl: Option<GpuMesh>,
    /// how the assistant stands (and breathes)
    assistant: Gait,
    /// the map, while it is open
    map: Option<StoreMap>,
    /// how long the flash of the last leap still lasts, s
    flash: f32,
}

impl Stores {
    pub fn new(renderer: &Renderer) -> Stores {
        Stores { swirl: renderer.upload(&zabka::swirl()), assistant: Gait::new(), map: None, flash: 0.0 }
    }

    /// Whether the map is open: the keys and the mouse are for it then.
    pub fn map_is_open(&self) -> bool {
        self.map.is_some()
    }
}

impl Game {
    /// The store the player is in, and its index.
    pub(super) fn store(&self) -> Option<(usize, &Store)> {
        let index = self.world.store_in(self.inside.map(|inside| inside.location))?;
        Some((index, &self.world.stores[index]))
    }

    /// The store whose portal the player stands at.
    fn store_of_portal(&self) -> Option<usize> {
        let (index, store) = self.store()?;
        let person = self.on_foot.as_ref()?;
        (person.position.distance(store.portal().position) < PORTAL_REACH).then_some(index)
    }

    /// One step of the stores, `dt` seconds long: the assistant, E at the portal and the open map.
    pub(super) fn update_stores(&mut self, dt: f32) {
        self.stores.assistant.advance(Vec2::ZERO, dt);
        self.stores.flash = (self.stores.flash - dt).max(0.0);
        let Some(map) = self.stores.map.as_mut() else {
            if is_key_pressed(KeyCode::E)
                && let Some(store) = self.store_of_portal()
            {
                self.open_store_map(store);
            }
            return;
        };
        match map.update(&self.world.stores, &self.hud, dt) {
            Outcome::Open => return,
            Outcome::Closed => {}
            Outcome::Arrived(store) => self.leap_to(store),
        }
        self.stores.map = None;
        // (no camera jump from the mouse having moved over the map)
        self.last_mouse = Vec2::from(mouse_position());
    }

    /// Opens the map of the stores in store `from`.
    fn open_store_map(&mut self, from: usize) {
        self.show_map = false;
        self.show_help = false;
        self.stores.map = Some(StoreMap::new(&self.world.stores, from, &self.hud));
    }

    /// Opens the map in the store the player is in, if they are in one, with one picked far away
    /// (for `--map zabka`).
    pub(super) fn show_store_map(&mut self) {
        let Some((from, _)) = self.store() else { return };
        self.open_store_map(from);
        if let Some(map) = self.stores.map.as_mut() {
            map.pick_furthest(&self.world.stores);
        }
    }

    /// Takes the player to the portal of `store`, turned to its door.
    fn leap_to(&mut self, store: usize) {
        let location = self.world.first_store_location + store;
        let portal = self.world.stores[store].portal();
        let interior = &self.world.locations.load(&self.renderer, location).interior;
        let position = portal.position + Vec2::from_angle(portal.heading) * ARRIVAL_STEP;
        let y = interior.surface_height(position, self.world.stores[store].floor());
        self.inside = Some(Inside { location, door: 0 });
        self.place_on_foot(position, y, portal.heading);
        self.stores.flash = FLASH_TIME;
        let Store { address, town, .. } = &self.world.stores[store];
        self.show_message(format!("Żabi Skok: {address}, {town}"));
    }

    /// Draws the assistant of the store the player is in.
    pub(super) fn draw_assistant(&self) {
        let Some((_, store)) = self.store() else { return };
        let place = store.assistant();
        let mut heading = place.heading;
        if let Some(person) = &self.on_foot {
            let towards = person.position - place.position;
            // (attention fades in with nearness, so that they do not snap round)
            let attention = ((NOTICED - towards.length()) / (NOTICED * 0.5)).clamp(0.0, 1.0);
            let wanted = lerp_angle(place.heading, towards.y.atan2(towards.x), attention);
            let turn = (wanted - place.heading + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
            heading += turn.clamp(-MAX_TURN, MAX_TURN);
        }
        let root = Mat4::from_rotation_translation(Quat::from_rotation_y(-heading), Vec3::new(place.position.x, store.floor(), place.position.y));
        self.person_model.draw(&self.renderer, &Pose::new(root, &self.stores.assistant, 0.0), &ASSISTANT_LOOK);
    }

    /// Draws the light turning in the portal of the store the player is in (additive).
    pub(super) fn draw_swirl(&self) {
        let (Some((_, store)), Some(swirl)) = (self.store(), &self.stores.swirl) else { return };
        let ring = store.portal_ring();
        let time = get_time() as f32;
        for rate in [SWIRL_RATE, SECOND_SWIRL_RATE] {
            self.renderer.draw(swirl, ring * Mat4::from_rotation_z((time * rate).rem_euclid(std::f32::consts::TAU)), [1.0; 3]);
        }
    }

    /// Draws the map of the stores if it is open. Returns whether it is.
    pub(super) fn draw_store_map(&mut self) -> bool {
        let Some(map) = &self.stores.map else { return false };
        self.hud.store_map(&self.renderer, &self.world.stores, map);
        true
    }

    /// Draws the hint at the portal, and the flash of a leap fading.
    pub(super) fn draw_portal_hud(&mut self) {
        let (screen_w, screen_h) = (screen_width(), screen_height());
        if self.store_of_portal().is_some() {
            let width = self.hud.measure(HINT, HINT_SIZE);
            self.hud.neon(HINT, ((screen_w - width) * 0.5).round(), (screen_h * HINT_HEIGHT_SHARE).round(), HINT_SIZE, SUNSET);
        }
        if self.stores.flash > 0.0 {
            let left = self.stores.flash / FLASH_TIME;
            draw_rectangle(0.0, 0.0, screen_w, screen_h, Color { a: left * left, ..FLASH });
        }
    }
}
