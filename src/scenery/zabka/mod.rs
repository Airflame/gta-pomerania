//! The Żabka convenience stores, each where OpenStreetMap has one: a shop front on the street side
//! of the real building, and behind its door an inside to walk in (a location of its own, see
//! `world::locations`). The insides follow the look of the real ones (the counter with the
//! roller grill by the door, fridges along the back, shelves between them) but are laid out
//! anew for every store: its size, which side the counter is on, how the shelves run, the look
//! and the goods all come from hashes of where it stands. In every one a portal opposite the
//! door, "Żabi Skok" (the frog's leap), takes the player to any of the others (see
//! `game::zabka` and `ui::map::network`).
//!
//! - `sites`: the stores on the map, and the wall each has its front on
//! - `front`: the shop front, outside
//! - `emblem`: the frog on the signs
//! - `plan`: how a store is laid out inside
//! - `fitter`: the tools the inside is built with: boxes, signs and walls in the room's frame
//! - `room`: the floor, the walls, the ceiling with its lamps, and the front seen from inside
//! - `racks`: shelves and fridges, filled with goods
//! - `goods`: what the goods look like
//! - `furniture`: the counter, what stands on it and what is behind it
//! - `corner`: the corner by the window
//! - `portal`: the way to the other stores
//! - `tests`

mod corner;
mod emblem;
mod fitter;
mod front;
mod furniture;
mod goods;
mod plan;
mod portal;
mod racks;
mod room;
mod sites;
#[cfg(test)]
mod tests;

use crate::geometry::hash01;
use crate::render::MeshBuilder;
use crate::world::indoor::{Interior, Ramp};
use crate::world::locations::{Door, LocationBuilder};
use crate::world::{Chunks, Keep, Location};
use fitter::Fitter;
use macroquad::math::{Mat4, Vec2};
use plan::Plan;
use std::sync::Arc;

pub use front::Front;
pub use portal::swirl;

type Color = [u8; 3];

/// The brand's greens: of the signs, and of the neon of the portal and the trims.
const GREEN: Color = [0, 134, 62];
const NEON_GREEN: Color = [96, 255, 110];
const WHITE: Color = [244, 246, 240];
const GRAPHITE: Color = [44, 48, 50];
/// The doorway: half its width and its height, m.
const DOOR_HALF_WIDTH: f32 = 0.95;
const DOOR_TOP: f32 = 2.45;

/// Where a person stands and which way they face (radians).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spot {
    pub position: Vec2,
    pub heading: f32,
}

/// A store.
#[derive(Clone, Debug)]
pub struct Store {
    /// the street and number, or the street it faces
    pub address: String,
    /// the town or village it is in
    pub town: String,
    /// its door
    pub position: Vec2,
    /// the first corner of the building it is in, as in the map data (to recognise it by)
    building: Vec2,
    front: Front,
}

impl Store {
    /// A random number of the store's own (0..1), another for each `salt`.
    pub fn chance(&self, salt: u32) -> f32 {
        hash01(self.position.x, self.position.y, salt)
    }

    /// The middle of the portal's pad in the store's location, and the way off it: to the door.
    pub fn portal(&self) -> Spot {
        Plan::new(self).portal()
    }

    /// Puts something in the plane of x and y (see `swirl`) into the portal's ring.
    pub fn portal_ring(&self) -> Mat4 {
        Plan::new(self).portal_ring(self.front.floor)
    }

    /// The height of the floor, m.
    pub fn floor(&self) -> f32 {
        self.front.floor
    }

    /// Where the shop assistant stands in the store's location.
    pub fn assistant(&self) -> Spot {
        Plan::new(self).assistant()
    }

    /// The store's name, with its address.
    pub fn title(&self) -> String {
        format!("Żabka, {}", self.address)
    }

    /// A store at `position` on flat ground, for tests.
    #[cfg(test)]
    pub fn for_tests(town: &str, position: Vec2) -> Store {
        let front = Front { door: position, along: Vec2::X, out: Vec2::NEG_Y, before: 4.0, after: 3.0, floor: 0.0 };
        Store { address: town.to_string(), town: town.to_string(), position, building: position, front }
    }
}

/// The stores on the map.
#[derive(Clone, Default)]
pub struct Stores {
    pub list: Vec<Store>,
}

/// What the assistant says to whoever comes in.
const GREETINGS: [&str; 5] = [
    "Dzień dobry! Żappka jest?",
    "Dzień dobry! Dwa hot dogi w cenie jednego",
    "Dzień dobry! Świeża kawa, prosto z ekspresu",
    "Dzień dobry! Na końcu sklepu czeka Żabi Skok",
    "Dzień dobry! Doładować żappsy?",
];

impl Stores {
    /// The fronts on the building whose outline in the map data is `outer`.
    pub fn fronts_on(&self, outer: &[Vec2]) -> Vec<&Front> {
        self.list.iter().filter(|store| outer.first() == Some(&store.building)).map(|store| &store.front).collect()
    }

    /// Adds the stores' fronts to the chunks.
    pub fn build_fronts(&self, chunks: &mut Chunks) {
        for store in &self.list {
            if chunks.keeps(store.position) {
                store.front.build(store, chunks);
            }
        }
    }

    /// Adds the collision walls round the fronts, the landings walked on outside the doors, and
    /// the insides. Returns the index of the first store's location (the others follow in order).
    pub fn open(&self, walls: &mut Vec<(Vec2, Vec2)>, doorsteps: &mut Vec<Ramp>, locations: &mut Vec<Location>) -> usize {
        let first = locations.len();
        for store in &self.list {
            store.front.collide(walls, doorsteps);
            let greeting = crate::world::pick(&GREETINGS, store.chance(1)).to_string();
            let doors = vec![Door { outside: store.front.threshold_outside(), inside: store.front.threshold_inside() }];
            locations.push(Location { name: store.title(), greeting, footprint: vec![Plan::new(store).outline()], doors, builder: Arc::new(store.clone()) });
        }
        first
    }
}

impl LocationBuilder for Store {
    fn build(&self) -> (Chunks, Interior) {
        let plan = Plan::new(self);
        let mut fitter = Fitter::new(plan.frame);
        room::build(self, &plan, &mut fitter);
        for rack in &plan.racks {
            racks::build(&plan, rack, &mut fitter);
        }
        furniture::build(self, &plan, &mut fitter);
        corner::build(self, &plan, &mut fitter);
        portal::build(&plan, &mut fitter);
        let Fitter { mesh: mut inside, glow: mut inside_glow, barriers, .. } = fitter;
        inside.mark_indoor(0);
        inside_glow.mark_indoor(0);
        light_always(&mut inside);
        light_always(&mut inside_glow);
        let mut chunks = Chunks::new(Keep::All);
        let floor = self.front.floor;
        chunks.lifted(plan.frame.centre, floor).append(&inside);
        chunks.occluded_glow_lifted(plan.frame.centre, floor).append(&inside_glow);
        (chunks, plan.interior(floor, barriers))
    }
}

/// Makes the mesh's lights shine whatever the time of day, as indoor ones do.
fn light_always(mesh: &mut MeshBuilder) {
    for light in &mut mesh.lights {
        *light = light.inside();
    }
}
