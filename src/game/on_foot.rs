//! The player on foot: walking as in first-person games (forward and back, sideways, turned by
//! the mouse), getting into a vehicle (any vehicle: traffic is taken) and out of it again.

use super::camera::{MAX_PITCH, MIN_PITCH};
use super::controls::Arrows;
use super::person::{Gait, Pose};
use super::{Game, INDOOR_PROBE, SAME_LEVEL};
use crate::vehicle::aircraft::AIRBORNE;
use crate::vehicle::forward;
use macroquad::prelude::*;

/// Walking and sprinting speed, m/s; backwards at this share of the speed.
const WALK_SPEED: f32 = 4.2;
const SPRINT_SPEED: f32 = 8.0;
const BACKWARDS_SHARE: f32 = 0.6;
/// The person is a circle this wide against walls and vehicles, tested this high above the feet.
const PERSON_RADIUS: f32 = 0.35;
const COLLISION_HEIGHT: f32 = 0.5;
/// A vehicle can be entered from this far beyond its ends.
const ENTER_REACH: f32 = 3.5;
/// A vehicle can be left below this height (m) and speed (m/s); the player steps out this far
/// beside it.
const MAX_EXIT_ALTITUDE: f32 = 0.5;
const MAX_EXIT_SPEED: f32 = 6.0;
const STEP_OUT: f32 = 0.7;
/// The soles are drawn this far above the surface walked on, m: outdoors on the layers drawn
/// over the ground (pavements and plazas lie 0.3 m up, see `road_style`), indoors just clear of
/// the floor.
const OUTDOOR_SOLE_LIFT: f32 = 0.3;
const INDOOR_SOLE_LIFT: f32 = 0.02;

/// The player on foot.
pub struct OnFoot {
    pub position: Vec2,
    pub y: f32,
    pub heading: f32,
    pub gait: Gait,
    /// the soles are drawn this far above `y`, m
    pub sole_lift: f32,
}

impl OnFoot {
    pub fn new(position: Vec2, y: f32, heading: f32) -> OnFoot {
        OnFoot { position, y, heading, gait: Gait::new(), sole_lift: OUTDOOR_SOLE_LIFT }
    }

    /// The pose of the body, looking `look_pitch` down (rad).
    pub fn pose(&self, look_pitch: f32) -> Pose {
        let root = Mat4::from_rotation_translation(Quat::from_rotation_y(-self.heading), Vec3::new(self.position.x, self.y + self.sole_lift, self.position.y));
        Pose::new(root, &self.gait, look_pitch)
    }
}

/// A demo throttle past this sprints (`--throttle 2`).
const DEMO_SPRINT_THROTTLE: f32 = 1.0;

/// The walking velocity asked for, in the body's frame (x forward, y to the right), m/s: `wish`
/// is the way to go (forward or back, right or left), as fast diagonally as straight on, slower
/// backwards.
fn walking_velocity(wish: Vec2, sprinting: bool) -> Vec2 {
    let speed = if sprinting { SPRINT_SPEED } else { WALK_SPEED };
    let direction = wish.normalize_or_zero();
    direction * speed * if direction.x < 0.0 { BACKWARDS_SHARE } else { 1.0 }
}

impl Game {
    /// Gets into the nearest vehicle, or out of the player's.
    pub(super) fn get_in_or_out(&mut self) {
        if let Some(person) = self.on_foot.take() {
            let nearest = self
                .vehicles
                .iter()
                .enumerate()
                .filter(|(_, vehicle)| vehicle.altitude() < AIRBORNE && (vehicle.y - person.y).abs() < SAME_LEVEL)
                .map(|(index, vehicle)| (index, vehicle.position.distance(person.position) - vehicle.kind.spec().length * 0.5))
                .filter(|(_, distance)| *distance < ENTER_REACH)
                .min_by(|(_, distance_a), (_, distance_b)| distance_a.partial_cmp(distance_b).unwrap());
            match nearest {
                Some((index, _)) => {
                    let vehicle = &mut self.vehicles[index];
                    let stolen = vehicle.traffic.is_some();
                    vehicle.traffic = None;
                    vehicle.is_player = true;
                    vehicle.steering = 0.0;
                    let name = vehicle.kind.spec().name;
                    self.camera.yaw = vehicle.heading;
                    // (on foot the view may look further up and down than behind a vehicle)
                    self.camera.pitch = self.camera.pitch.clamp(MIN_PITCH, MAX_PITCH);
                    self.show_message(if stolen { format!("You took a {name}") } else { format!("Entered: {name}") });
                }
                None => {
                    self.on_foot = Some(person);
                    self.show_message("No vehicle nearby");
                }
            }
        } else if let Some(index) = self.player_index() {
            let vehicle = &mut self.vehicles[index];
            if vehicle.altitude() > MAX_EXIT_ALTITUDE {
                self.show_message("Land first to get out!");
                return;
            }
            if vehicle.speed().abs() > MAX_EXIT_SPEED {
                self.show_message("Slow down to get out!");
                return;
            }
            if let Some(flight) = vehicle.flight.as_mut() {
                flight.throttle = 0.0;
                flight.beam = 0.0;
            }
            vehicle.is_player = false;
            vehicle.parked_time = 0.0;
            let ahead = forward(vehicle.heading);
            let right = Vec2::new(-ahead.y, ahead.x);
            let mut position = vehicle.position - right * (vehicle.kind.spec().width * 0.5 + STEP_OUT);
            let y = vehicle.y;
            self.world.collide_circle(&mut position, PERSON_RADIUS, y + COLLISION_HEIGHT);
            let y = self.world.surface_height(position, y);
            self.on_foot = Some(OnFoot::new(position, y, vehicle.heading));
        }
    }

    /// The player on foot walks the way they face (turned by the mouse, see `handle_mouse`) and
    /// sideways (Shift: sprints), kept out of walls and vehicles.
    pub(super) fn walk(&mut self, arrows: Arrows, dt: f32) {
        let Some(person) = self.on_foot.as_mut() else { return };
        // W and S forward and back, A and D sideways (and the demo's throttle and steering)
        let wish = Vec2::new(arrows.forwards() + self.demo.throttle, arrows.sideways() + self.demo.steering).clamp(Vec2::NEG_ONE, Vec2::ONE);
        let velocity = walking_velocity(wish, is_key_down(KeyCode::LeftShift) || self.demo.throttle > DEMO_SPRINT_THROTTLE);
        let ahead = forward(person.heading);
        let right = Vec2::new(-ahead.y, ahead.x);
        person.position += (ahead * velocity.x + right * velocity.y) * dt;
        person.gait.advance(velocity, dt);
        // escalators carry those standing on them
        person.position += self.world.conveyor(person.position, person.y) * dt;
        self.world.collide_circle(&mut person.position, PERSON_RADIUS, person.y + COLLISION_HEIGHT);
        person.y = self.world.surface_height(person.position, person.y);
        person.sole_lift = if self.world.interior_at(person.position, person.y + INDOOR_PROBE).is_some() { INDOOR_SOLE_LIFT } else { OUTDOOR_SOLE_LIFT };
        // push away from vehicles
        for vehicle in self.vehicles.iter().filter(|vehicle| vehicle.altitude() < AIRBORNE && (vehicle.y - person.y).abs() < SAME_LEVEL) {
            for centre in vehicle.collision_circles() {
                let offset = person.position - centre;
                let reach = vehicle.collision_radius() + PERSON_RADIUS;
                if offset.length_squared() < reach * reach && offset.length_squared() > 1e-6 {
                    person.position = centre + offset.normalize() * reach;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn keys(up: bool, down: bool, left: bool, right: bool) -> Vec2 {
        let arrows = Arrows { left, right, up, down };
        Vec2::new(arrows.forwards(), arrows.sideways())
    }

    #[test]
    fn keys_walk_forward_back_and_sideways() {
        assert_eq!(walking_velocity(keys(true, false, false, false), false), Vec2::new(WALK_SPEED, 0.0));
        assert_eq!(walking_velocity(keys(false, true, false, false), false), Vec2::new(-WALK_SPEED * BACKWARDS_SHARE, 0.0));
        assert_eq!(walking_velocity(keys(false, false, false, true), false), Vec2::new(0.0, WALK_SPEED));
        assert_eq!(walking_velocity(keys(false, false, true, false), true), Vec2::new(0.0, -SPRINT_SPEED));
        assert_eq!(walking_velocity(keys(true, true, true, true), true), Vec2::ZERO);
        // diagonally no faster than straight on
        let diagonal = walking_velocity(keys(true, false, true, false), false);
        assert!((diagonal.length() - WALK_SPEED).abs() < 1e-4 && diagonal.x > 0.0 && diagonal.y < 0.0);
    }
}
