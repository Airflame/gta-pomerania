//! The player on foot: walking as in first-person games (forward and back, sideways, turned by
//! the mouse), out in the world or inside a location (see `doors`), wading into the lakes and the
//! sea and swimming where they are deeper, riding their waves, getting into a vehicle (any
//! vehicle: traffic is taken) and out of it again.

use super::camera::{MAX_PITCH, MIN_PITCH};
use super::controls::Arrows;
use super::person::{Gait, Pose, HIP_HEIGHT};
use super::{Game, SAME_LEVEL};
use crate::terrain::GROUND_SINK;
use crate::vehicle::aircraft::AIRBORNE;
use crate::vehicle::forward;
use crate::water::{self, StillWater, Waves};
use crate::world::Surroundings;
use macroquad::prelude::*;

/// Walking and sprinting speed, m/s; backwards at this share of the speed.
const WALK_SPEED: f32 = 4.2;
const SPRINT_SPEED: f32 = 8.0;
const BACKWARDS_SHARE: f32 = 0.6;
/// The person is a circle this wide against walls and vehicles, tested this high above the feet.
pub(super) const PERSON_RADIUS: f32 = 0.35;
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

// In the water.
/// Water deeper than this over what is stood on is swum in, m; shallower it is waded through,
/// slower the deeper it is, down to this share of the walking speed.
const SWIM_DEPTH: f32 = 1.4;
const DEEPEST_WADING_SHARE: f32 = 0.35;
/// Swimming and swimming hard, m/s.
const SWIM_SPEED: f32 = 1.4;
const SWIM_SPRINT_SPEED: f32 = 2.2;
/// A swimmer's hips float this far under the surface, m: treading water (the shoulders just
/// under it) and swimming the crawl (the back just under it).
const TREADING_HIP_DEPTH: f32 = 0.55;
const CRAWL_HIP_DEPTH: f32 = 0.18;
/// In the water the body follows the height it should be at at this rate (1/s), so that it rides
/// the waves smoothly.
const FLOAT_RATE: f32 = 6.0;
/// Under water the soles stand on the bed as drawn (sunk under the terrain, see
/// `terrain::GROUND_SINK`); they get there over this depth of water from the waterline, m.
const SHORE_WADING_DEPTH: f32 = 0.4;

/// The player on foot.
pub struct OnFoot {
    pub position: Vec2,
    pub y: f32,
    pub heading: f32,
    pub gait: Gait,
    /// the soles are drawn this far above `y`, m
    pub sole_lift: f32,
    /// whether the water is too deep to stand in
    pub swimming: bool,
    /// the velocity walked (or swum) at, without what carries them (an escalator), m/s
    pub walking: Vec2,
}

impl OnFoot {
    pub fn new(position: Vec2, y: f32, heading: f32) -> OnFoot {
        OnFoot { position, y, heading, gait: Gait::new(), sole_lift: OUTDOOR_SOLE_LIFT, swimming: false, walking: Vec2::ZERO }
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
    velocity(wish, if sprinting { SPRINT_SPEED } else { WALK_SPEED })
}

/// As `walking_velocity`, swimming.
fn swimming_velocity(wish: Vec2, sprinting: bool) -> Vec2 {
    velocity(wish, if sprinting { SWIM_SPRINT_SPEED } else { SWIM_SPEED })
}

/// The velocity `wish` asks for at `speed` (m/s), slower backwards.
fn velocity(wish: Vec2, speed: f32) -> Vec2 {
    let direction = wish.normalize_or_zero();
    direction * speed * if direction.x < 0.0 { BACKWARDS_SHARE } else { 1.0 }
}

/// The still water (with the sea's `waves` now) at a person at `position` with their soles at
/// `y`; what they stand on there; and how deep the water is over it, m (0 out of the water, or on
/// a pier over it, or indoors).
fn water_at(surroundings: &Surroundings, waves: &Waves, position: Vec2, y: f32) -> (Option<StillWater>, f32, f32) {
    let water = if surroundings.is_outdoors() { water::at(position, waves, get_time() as f32) } else { None };
    let floor = surroundings.floor_height(position, y);
    let depth = water.map_or(0.0, |water| (water.surface - floor).max(0.0));
    (water, floor, depth)
}

/// The share of the walking speed left wading through water `depth` deep (m).
fn wading_share(depth: f32) -> f32 {
    1.0 - (1.0 - DEEPEST_WADING_SHARE) * (depth / SWIM_DEPTH).clamp(0.0, 1.0)
}

impl Game {
    /// Gets into the nearest vehicle (or a train standing at a platform), or out of the player's.
    pub(super) fn get_in_or_out(&mut self) {
        if self.inside.is_some() {
            self.show_message("No vehicle nearby");
            return;
        }
        if self.riding.is_some() {
            self.leave_train();
            return;
        }
        if self.board_train() {
            return;
        }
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
    /// sideways (Shift: sprints), kept out of walls and vehicles; slower through water, and
    /// swimming where it is deep.
    pub(super) fn walk(&mut self, arrows: Arrows, dt: f32) {
        let surroundings = self.world.surroundings(self.inside.map(|inside| inside.location));
        let Some(person) = self.on_foot.as_mut() else { return };
        let (_, _, depth) = water_at(&surroundings, &self.waves, person.position, person.y);
        // W and S forward and back, A and D sideways (and the demo's throttle and steering)
        let wish = Vec2::new(arrows.forwards() + self.demo.throttle, arrows.sideways() + self.demo.steering).clamp(Vec2::NEG_ONE, Vec2::ONE);
        let sprinting = is_key_down(KeyCode::LeftShift) || self.demo.throttle > DEMO_SPRINT_THROTTLE;
        let velocity = if depth > SWIM_DEPTH {
            swimming_velocity(wish, sprinting)
        } else if depth > 0.0 {
            walking_velocity(wish, sprinting) * wading_share(depth)
        } else {
            walking_velocity(wish, sprinting)
        };
        let ahead = forward(person.heading);
        let right = Vec2::new(-ahead.y, ahead.x);
        person.walking = ahead * velocity.x + right * velocity.y;
        let mut position = person.position + person.walking * dt;
        person.gait.advance(velocity, dt);
        // escalators carry those standing on them
        position += surroundings.conveyor(position, person.y) * dt;
        person.position = surroundings.walk(person.position, position, PERSON_RADIUS, person.y + COLLISION_HEIGHT);
        let (water, floor, depth) = water_at(&surroundings, &self.waves, person.position, person.y);
        match water {
            Some(water) if depth > 0.0 => {
                // in the water: wading on the bed, or floating, bobbing with the waves
                person.swimming = depth > SWIM_DEPTH;
                let target = if person.swimming {
                    let hip_depth = TREADING_HIP_DEPTH + (CRAWL_HIP_DEPTH - TREADING_HIP_DEPTH) * person.gait.motion;
                    water.surface - HIP_HEIGHT - hip_depth
                } else {
                    floor
                };
                person.y += (target - person.y) * (FLOAT_RATE * dt).min(1.0);
                if !person.swimming {
                    person.y = person.y.max(floor);
                }
                let submerged = (depth / SHORE_WADING_DEPTH).min(1.0);
                person.sole_lift = if person.swimming { 0.0 } else { OUTDOOR_SOLE_LIFT + (-GROUND_SINK - OUTDOOR_SOLE_LIFT) * submerged };
            }
            _ => {
                person.swimming = false;
                person.y = surroundings.surface_height(person.position, person.y);
                person.sole_lift = if surroundings.is_outdoors() { OUTDOOR_SOLE_LIFT } else { INDOOR_SOLE_LIFT };
            }
        }
        person.gait.ease_swimming(person.swimming, dt);
        // push away from vehicles (which stay outdoors)
        let vehicles = self.vehicles.iter().filter(|_| surroundings.is_outdoors());
        for vehicle in vehicles.filter(|vehicle| vehicle.altitude() < AIRBORNE && (vehicle.y - person.y).abs() < SAME_LEVEL) {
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

    #[test]
    fn water_slows_the_wading_and_swimming_is_slower_still() {
        assert_eq!(wading_share(0.0), 1.0);
        assert!(wading_share(0.6) < 1.0 && wading_share(0.6) > wading_share(1.2));
        assert!((wading_share(SWIM_DEPTH) - DEEPEST_WADING_SHARE).abs() < 1e-6);
        let ahead = keys(true, false, false, false);
        assert_eq!(swimming_velocity(ahead, false), Vec2::new(SWIM_SPEED, 0.0));
        assert!(swimming_velocity(ahead, true).x > SWIM_SPEED && swimming_velocity(ahead, true).x < walking_velocity(ahead, false).x);
    }
}
