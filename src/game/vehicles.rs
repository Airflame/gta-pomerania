//! The vehicles that are not traffic: the player's (driven, flown or hovered with the keys) and
//! the parked ones, which coast, glide and settle. Also the saucer's tractor beam, collisions
//! between vehicles, and new vehicles from the spawn menus.

use super::controls::Arrows;
use super::on_foot::OnFoot;
use super::{Game, SAME_LEVEL};
use crate::vehicle::aircraft::{self, FlightEvent, FlightInput, HoverInput, AIRBORNE};
use crate::vehicle::car::{self, DriveInput};
use crate::vehicle::{self, forward, Vehicle, VehicleKind};
use macroquad::prelude::*;

/// A physics step moves a vehicle at most this far (m), in at most this many steps a frame.
const MAX_STEP_DISTANCE: f32 = 0.25;
const MAX_STEPS: usize = 10;
/// Vehicles further apart than this (squared, m²) cannot touch.
const MAX_CONTACT_DISTANCE_SQUARED: f32 = 225.0;
/// A hit harder than this (m/s) knocks an AI car out of the traffic.
const KNOCKOUT_IMPACT: f32 = 6.0;
/// Vehicles that overlap are pushed apart by at most this much a frame (m), and bounce off each
/// other with this restitution.
const MAX_SEPARATION: f32 = 1.0;
const COLLISION_RESTITUTION: f32 = 1.25;
/// A picked vehicle appears this far in front of the player, plus this share of its length.
const SPAWN_GAP: f32 = 6.0;
const SPAWN_LENGTH_SHARE: f32 = 0.6;

impl Game {
    /// Physics of the player's vehicle and the free (parked) cars and planes.
    pub(super) fn move_vehicles(&mut self, arrows: Arrows, dt: f32) {
        let key = |key| is_key_down(key) as i32 as f32;
        let drive = DriveInput {
            throttle: (arrows.up as i32 as f32).max(self.demo.throttle),
            brake: arrows.down as i32 as f32,
            steering: (arrows.sideways() + self.demo.steering).clamp(-1.0, 1.0),
            handbrake: is_key_down(KeyCode::Space),
        };
        let coast = DriveInput { throttle: 0.0, brake: 0.0, steering: 0.0, handbrake: false };
        // planes: W / S throttle, A / D bank, Space or Down pull up, Shift or Up push the nose down
        let fly = FlightInput {
            throttle: (key(KeyCode::W) - key(KeyCode::S) + self.demo.throttle).clamp(-1.0, 1.0),
            pitch: (key(KeyCode::Space).max(key(KeyCode::Down)) - key(KeyCode::LeftShift).max(key(KeyCode::RightShift)).max(key(KeyCode::Up))),
            roll: (arrows.sideways() + self.demo.steering).clamp(-1.0, 1.0),
            brake: is_key_down(KeyCode::S),
        };
        let parked_aircraft = FlightInput { throttle: 0.0, pitch: 0.0, roll: 0.0, brake: true };
        // saucers: W / S or Up / Down forward / back, A / D turn, Space up, Shift down
        let hover = HoverInput {
            forward: (arrows.forwards() + self.demo.throttle).clamp(-1.0, 1.0),
            turn: drive.steering,
            lift: key(KeyCode::Space) - key(KeyCode::LeftShift).max(key(KeyCode::RightShift)),
        };
        let parked_saucer = HoverInput { forward: 0.0, turn: 0.0, lift: 0.0 };

        // wet and snowy roads are slippery
        let traction = self.weather.traction();
        let mut player_event = FlightEvent::None;
        let mut crashed = None;
        let mut drowned = false;
        for (index, vehicle) in self.vehicles.iter_mut().enumerate().filter(|(_, vehicle)| vehicle.traffic.is_none()) {
            if vehicle.lifted {
                // held by a tractor beam (which lets go of it unless it is still caught)
                vehicle.lifted = false;
                continue;
            }
            let steps = ((vehicle.velocity.length() * dt / MAX_STEP_DISTANCE).ceil() as usize).clamp(1, MAX_STEPS);
            let step = dt / steps as f32;
            if vehicle.kind == VehicleKind::Saucer {
                let input = if vehicle.is_player { &hover } else { &parked_saucer };
                for _ in 0..steps {
                    let event = vehicle.hover(input, step, &self.world);
                    if vehicle.is_player && event != FlightEvent::None {
                        player_event = event;
                    }
                }
            } else if vehicle.flight.is_some() {
                let input = if vehicle.is_player { &fly } else { &parked_aircraft };
                for _ in 0..steps {
                    let event = vehicle.fly(input, step, &self.world);
                    if vehicle.is_player && event != FlightEvent::None {
                        player_event = event;
                    }
                    if matches!(event, FlightEvent::Crash | FlightEvent::Ditched) {
                        crashed = Some(index);
                        break;
                    }
                }
            } else {
                // (a drowned engine does not run)
                let input = if vehicle.is_player && !vehicle.flooded { &drive } else { &coast };
                for _ in 0..steps {
                    vehicle.drive(input, step, &self.world, traction);
                    drowned |= vehicle.wade(step) && vehicle.is_player;
                }
            }
            if !vehicle.is_player {
                vehicle.parked_time += dt;
            }
        }
        if let Some(index) = crashed {
            // the pilot of a ditched plane is left swimming where it sank
            let vehicle = &mut self.vehicles[index];
            if vehicle.is_player && player_event == FlightEvent::Ditched {
                vehicle.is_player = false;
                self.on_foot = Some(OnFoot::new(vehicle.position, vehicle.y, vehicle.heading));
            }
            self.reset_to_road(index);
        }
        match player_event {
            FlightEvent::HardLanding => self.show_message("Hard landing!"),
            FlightEvent::HitWall => self.show_message("Crashed into a building!"),
            FlightEvent::Crash => self.show_message("Crash! The aircraft was towed to the nearest road"),
            FlightEvent::Ditched => self.show_message("Ditched in the water! The aircraft was towed to the nearest road"),
            _ => {}
        }
        if drowned {
            self.show_message("The engine drowned! Get out (F) and swim for it");
        }
    }

    /// The tractor beam of the player's saucer: hold E to lift cars into the hold, Q drops one.
    pub(super) fn run_tractor_beam(&mut self, dt: f32) {
        let Some(saucer) = self.player_index().filter(|&index| self.on_foot.is_none() && self.vehicles[index].kind == VehicleKind::Saucer) else { return };
        let on = is_key_down(KeyCode::E) || self.demo.beam;
        let taken = aircraft::tractor_beam(&mut self.vehicles, saucer, on, dt);
        let in_hold = self.player_index().and_then(|index| self.vehicles[index].flight.as_ref()).map_or(0, |flight| flight.hold.len());
        if let Some(name) = taken.last() {
            self.show_message(format!("Beamed up a {}! ({in_hold} in the hold, Q to drop)", name.to_lowercase()));
        }
        if is_key_pressed(KeyCode::Q)
            && let Some(saucer) = self.player_index()
        {
            match aircraft::drop_cargo(&mut self.vehicles, saucer) {
                Ok(name) => self.show_message(format!("Dropped a {}", name.to_lowercase())),
                Err(why) => self.show_message(why),
            }
        }
    }

    /// Vehicles push each other apart (AI cars are not pushed, unless hit hard).
    pub(super) fn collide_vehicles(&mut self) {
        let count = self.vehicles.len();
        // (the AI cars keep clear of each other: only pairs with one that is free matter)
        let free: Vec<usize> = (0..count).filter(|index| self.vehicles[*index].traffic.is_none()).collect();
        for &free_index in &free {
            for other in 0..count {
                // each pair once, the earlier vehicle first
                if other == free_index || (other < free_index && self.vehicles[other].traffic.is_none()) {
                    continue;
                }
                let (first, second) = (free_index.min(other), free_index.max(other));
                let (vehicle_a, vehicle_b) = (&self.vehicles[first], &self.vehicles[second]);
                if vehicle_a.altitude() >= AIRBORNE || vehicle_b.altitude() >= AIRBORNE {
                    continue;
                }
                if vehicle_a.position.distance_squared(vehicle_b.position) > MAX_CONTACT_DISTANCE_SQUARED || (vehicle_a.y - vehicle_b.y).abs() > SAME_LEVEL {
                    continue;
                }
                let reach = vehicle_a.collision_radius() + vehicle_b.collision_radius();
                let mut push = Vec2::ZERO;
                for centre_a in vehicle_a.collision_circles() {
                    for centre_b in vehicle_b.collision_circles() {
                        let offset = centre_a - centre_b;
                        let distance = offset.length();
                        if distance < reach && distance > 1e-4 {
                            push += offset / distance * (reach - distance);
                        }
                    }
                }
                if push == Vec2::ZERO {
                    continue;
                }
                let normal = push.normalize();
                let impact = -(vehicle_a.velocity - vehicle_b.velocity).dot(normal);
                // a hard hit knocks AI cars out of traffic
                for index in [first, second] {
                    let vehicle = &mut self.vehicles[index];
                    if vehicle.traffic.is_some() && impact > KNOCKOUT_IMPACT {
                        vehicle.traffic = None;
                        vehicle.parked_time = 0.0;
                    }
                }
                // AI cars stay on their course: all the push goes to the other one
                let inverse_mass = |vehicle: &Vehicle| if vehicle.traffic.is_some() { 0.0 } else { 1.0 / vehicle.kind.mass() };
                let (share_a, share_b) = (inverse_mass(&self.vehicles[first]), inverse_mass(&self.vehicles[second]));
                let total = share_a + share_b;
                if total == 0.0 {
                    continue;
                }
                let separation = push.length().min(MAX_SEPARATION);
                self.vehicles[first].position += normal * separation * (share_a / total);
                self.vehicles[second].position -= normal * separation * (share_b / total);
                if impact > 0.0 {
                    let impulse = impact * COLLISION_RESTITUTION / total;
                    self.vehicles[first].velocity += normal * impulse * share_a;
                    self.vehicles[second].velocity -= normal * impulse * share_b;
                }
            }
        }
    }

    /// Parks the vehicle picked in a spawn menu in front of the player (not inside a location:
    /// vehicles stay outdoors).
    pub(super) fn spawn_picked(&mut self, kind: VehicleKind) {
        if self.inside.is_some() {
            self.show_message("Vehicles stay outside");
            return;
        }
        self.spawn_in_front(kind, SPAWN_GAP + kind.spec().length * SPAWN_LENGTH_SHARE);
        let hint = if kind.flies() { "F to get in, H for controls" } else { "F to get in" };
        self.show_message(format!("A {} appeared in front of you ({hint})", kind.spec().name.to_lowercase()));
    }

    /// Parks a new vehicle `distance` metres in front of the player.
    fn spawn_in_front(&mut self, kind: VehicleKind, distance: f32) {
        let (player, heading) = self.player_pose();
        let color = vehicle::random_color(kind);
        let position = player + forward(heading) * distance;
        let y = self.world.surface_height(position, self.player_height());
        self.vehicles.push(Vehicle::new(kind, position, y, heading, color, car::random_glow()));
    }

    /// Puts vehicle `index` back on the nearest road node, stopped (and landed).
    pub(super) fn reset_to_road(&mut self, index: usize) -> bool {
        let Some(node_index) = self.world.nearest_node(self.vehicles[index].position) else { return false };
        let nodes = &self.world.road_graph.nodes;
        let node = &nodes[node_index as usize];
        let vehicle = &mut self.vehicles[index];
        vehicle.position = node.position;
        vehicle.y = node.y;
        vehicle.vertical_speed = 0.0;
        vehicle.velocity = Vec2::ZERO;
        // (a car towed out of the water is dried out)
        vehicle.flooded = false;
        if let Some(edge) = node.edges.first() {
            let along = nodes[edge.to as usize].position - node.position;
            vehicle.heading = along.y.atan2(along.x);
        }
        if let Some(flight) = vehicle.flight.as_mut() {
            flight.ground();
        }
        true
    }
}
