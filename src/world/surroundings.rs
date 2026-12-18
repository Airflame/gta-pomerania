//! What the player on foot and the camera ask of where they are: out in the world, or in a
//! location (see `locations`), whose interior answers on its own: nothing of the world reaches
//! into it, nor anything of it out.

use super::indoor::Interior;
use super::World;
use macroquad::math::Vec2;

/// Where the player is, in the coordinates of the world or of the location.
#[derive(Clone, Copy)]
pub enum Surroundings<'a> {
    Outdoors(&'a World),
    Indoors(&'a Interior),
}

impl Surroundings<'_> {
    pub fn is_outdoors(&self) -> bool {
        matches!(self, Surroundings::Outdoors(_))
    }

    /// Pushes a circle at height `y` out of the walls (see `World::collide_circle`).
    pub fn collide_circle(&self, centre: &mut Vec2, radius: f32, y: f32) -> Vec2 {
        match self {
            Surroundings::Outdoors(world) => world.collide_circle(centre, radius, y),
            Surroundings::Indoors(interior) => interior.collide_circle(centre, radius, y),
        }
    }

    /// The height of what something now at height `y` stands on (see `World::surface_height`).
    pub fn surface_height(&self, point: Vec2, y: f32) -> f32 {
        match self {
            Surroundings::Outdoors(world) => world.surface_height(point, y),
            Surroundings::Indoors(interior) => interior.surface_height(point, y),
        }
    }

    /// As `surface_height`, but under still water the bed (see `World::floor_height`).
    pub fn floor_height(&self, point: Vec2, y: f32) -> f32 {
        match self {
            Surroundings::Outdoors(world) => world.floor_height(point, y),
            Surroundings::Indoors(interior) => interior.surface_height(point, y),
        }
    }

    /// Fraction along `from`-`to` of the first wall hit at height `y` (1.0 if none).
    pub fn raycast(&self, from: Vec2, to: Vec2, y: f32) -> f32 {
        match self {
            Surroundings::Outdoors(world) => world.raycast(from, to),
            Surroundings::Indoors(interior) => interior.raycast(from, to, y),
        }
    }

    /// How fast an escalator under `point` at height `y` carries what stands on it.
    pub fn conveyor(&self, point: Vec2, y: f32) -> Vec2 {
        match self {
            Surroundings::Outdoors(_) => Vec2::ZERO,
            Surroundings::Indoors(interior) => interior.conveyor(point, y),
        }
    }
}
