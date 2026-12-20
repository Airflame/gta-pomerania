//! Going in and out of the locations (the malls' insides) through their doors: the player on foot
//! walking into a door comes out on its other side, in the location or back in the world. The
//! locations near the player are loaded beforehand, so that going in seldom waits.

use super::on_foot::{OnFoot, PERSON_RADIUS};
use super::{Game, Inside};
use crate::world::locations::Passage;
use macroquad::math::Vec2;

impl Game {
    /// Loads the locations near the player and frees those far away; takes the player on foot
    /// through a door they walk into.
    pub(super) fn use_doors(&mut self) {
        let (point, _) = self.player_pose();
        self.world.locations.update(&self.renderer, point, self.inside.map(|inside| inside.location));
        let Some(person) = &self.on_foot else { return };
        let (position, y, heading, walking) = (person.position, person.y, person.heading, person.walking);
        let locations = &self.world.locations.list;
        match self.inside {
            None => {
                let entered = locations.iter().enumerate().find_map(|(location, site)| {
                    site.doors.iter().enumerate().find_map(|(door, through)| through.enter(position, y, heading, PERSON_RADIUS, walking).map(|passage| (location, door, passage)))
                });
                if let Some((location, door, passage)) = entered {
                    self.go_in(location, door, passage);
                }
            }
            Some(inside) => {
                if let Some(passage) = locations[inside.location].doors.iter().find_map(|door| door.leave(position, y, heading, PERSON_RADIUS, walking)) {
                    self.go_out(passage);
                }
            }
        }
    }

    /// Takes the player into `location` through `door`, waiting for it to load if it has not yet.
    fn go_in(&mut self, location: usize, door: usize, passage: Passage) {
        let interior = &self.world.locations.load(&self.renderer, location).interior;
        let y = interior.surface_height(passage.position, passage.floor);
        self.inside = Some(Inside { location, door });
        self.place_on_foot(passage.position, y, passage.heading);
        if let Some(greeting) = &self.world.locations.list[location].greeting {
            self.show_message(greeting.clone());
        }
    }

    /// Takes the player out of their location into the world.
    fn go_out(&mut self, passage: Passage) {
        self.inside = None;
        let y = self.world.surface_height(passage.position, passage.floor);
        self.place_on_foot(passage.position, y, passage.heading);
    }

    /// Moves the player on foot, keeping their gait; the camera starts afresh there.
    pub(super) fn place_on_foot(&mut self, position: Vec2, y: f32, heading: f32) {
        if let Some(person) = self.on_foot.as_mut() {
            person.position = position;
            person.y = y;
            person.heading = heading;
        }
        self.camera.yaw = heading;
        self.last_eye = None;
    }

    /// Puts the player on foot at `point` in the world inside the location whose building stands
    /// there, on the floor at most a step above height `y`, facing `heading` (for `--walk`).
    /// Returns false where no location is.
    pub(super) fn walk_in_at(&mut self, point: Vec2, y: f32, heading: f32) -> bool {
        let Some(location) = self.world.locations.at(point) else { return false };
        let door_index = self.world.locations.list[location].nearest_door(point);
        let Some(door) = self.world.locations.list[location].doors.get(door_index).copied() else { return false };
        let position = door.in_location(point);
        let interior = &self.world.locations.load(&self.renderer, location).interior;
        let y = interior.surface_height(position, y);
        self.on_foot = Some(OnFoot::new(position, y, door.heading_in_location(heading)));
        self.inside = Some(Inside { location, door: door_index });
        true
    }
}
