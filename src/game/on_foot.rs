//! The player on foot: walking, getting into a vehicle (any vehicle: traffic is taken) and out
//! of it again, and the model of the person.

use super::controls::Arrows;
use super::{Game, SAME_LEVEL};
use crate::render::{GpuMesh, MeshBuilder, Renderer};
use crate::vehicle::aircraft::AIRBORNE;
use crate::vehicle::{forward, PAINTABLE};
use macroquad::prelude::*;

/// Walking and sprinting speed, m/s; turning rate, rad/s; backwards at this share of the speed.
const WALK_SPEED: f32 = 4.2;
const SPRINT_SPEED: f32 = 8.0;
const TURN_RATE: f32 = 2.8;
const BACKWARDS_SHARE: f32 = 0.6;
/// The stride goes round this many radians per metre walked.
const STRIDE_RATE: f32 = 2.2;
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
/// The model bobs up and down by this much with each stride, above a lift that keeps its feet
/// out of the ground.
const BOB_HEIGHT: f32 = 0.06;
const MODEL_LIFT: f32 = 0.3;
/// The shirt colour.
pub const SHIRT: [f32; 3] = [1.0, 0.35, 0.62];

/// The player on foot.
pub struct OnFoot {
    pub position: Vec2,
    pub y: f32,
    pub heading: f32,
    /// where in the walking cycle they are, rad
    pub stride: f32,
}

impl OnFoot {
    /// Model transform, bobbing with the stride.
    pub fn transform(&self) -> Mat4 {
        let bob = (self.stride).sin().abs() * BOB_HEIGHT;
        Mat4::from_rotation_translation(Quat::from_rotation_y(-self.heading), Vec3::new(self.position.x, self.y + MODEL_LIFT + bob, self.position.y))
    }
}

/// The on-foot character: legs, a shirt (painted per draw), the head and hair.
pub fn build_person(renderer: &Renderer) -> GpuMesh {
    const TROUSERS: [u8; 3] = [40, 48, 70];
    const SKIN: [u8; 3] = [226, 186, 160];
    const HAIR: [u8; 3] = [60, 40, 30];
    let mut mesh = MeshBuilder::new();
    // legs, the shirt, the head and the hair on it
    mesh.cuboid(Vec3::new(-0.12, 0.0, -0.22), Vec3::new(0.12, 0.9, -0.03), TROUSERS, false);
    mesh.cuboid(Vec3::new(-0.12, 0.0, 0.03), Vec3::new(0.12, 0.9, 0.22), TROUSERS, false);
    mesh.cuboid(Vec3::new(-0.15, 0.9, -0.25), Vec3::new(0.15, 1.5, 0.25), PAINTABLE, true);
    mesh.cuboid(Vec3::new(-0.11, 1.52, -0.11), Vec3::new(0.11, 1.78, 0.11), SKIN, false);
    mesh.cuboid(Vec3::new(-0.12, 1.74, -0.12), Vec3::new(0.12, 1.82, 0.12), HAIR, false);
    renderer.upload(&mesh).unwrap()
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
            self.on_foot = Some(OnFoot { position, y, heading: vehicle.heading, stride: 0.0 });
        }
    }

    /// The player on foot walks (Shift: sprints), kept out of walls and vehicles.
    pub(super) fn walk(&mut self, arrows: Arrows, dt: f32) {
        let Some(person) = self.on_foot.as_mut() else { return };
        let speed = if is_key_down(KeyCode::LeftShift) { SPRINT_SPEED } else { WALK_SPEED };
        person.heading += arrows.sideways() * TURN_RATE * dt;
        let walking = arrows.forwards();
        person.position += forward(person.heading) * walking * speed * dt * if walking < 0.0 { BACKWARDS_SHARE } else { 1.0 };
        if walking != 0.0 {
            person.stride += dt * speed * STRIDE_RATE;
        }
        // escalators carry those standing on them
        person.position += self.world.conveyor(person.position, person.y) * dt;
        self.world.collide_circle(&mut person.position, PERSON_RADIUS, person.y + COLLISION_HEIGHT);
        person.y = self.world.surface_height(person.position, person.y);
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
