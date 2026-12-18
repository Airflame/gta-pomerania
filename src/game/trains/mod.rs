//! The trains in the game: running them, the level crossings' barriers and lights, trains pushing
//! cars and people off the track, and the player boarding a train at a platform (F), riding it,
//! taking its controls (E) and getting off (F).
//!
//! - `draw`: the trains and the crossings' barriers in the scene
//! - `hud`: the train panel when riding, the departures at a platform, the trains on the maps

mod draw;
mod hud;

pub(super) use draw::CrossingParts;

use super::on_foot::OnFoot;
use super::{Game, SAME_LEVEL};
use crate::render::Renderer;
use crate::scenery::stations::{crossing_posts, CrossingPost};
use crate::vehicle::aircraft::AIRBORNE;
use crate::vehicle::train::{CarPose, Rider, TrainModels, Trains};
use crate::world::railway::Railway;
use macroquad::prelude::*;

/// The trains, how they are drawn, and the state of the level crossings.
pub(super) struct TrainSystem {
    pub trains: Trains,
    models: TrainModels,
    crossing_parts: CrossingParts,
    /// how far down each crossing's barriers are: 0 up, 1 down
    barriers: Vec<f32>,
    /// how long each crossing's lights have been flashing (0: not), s
    warning: Vec<f32>,
    /// the poses of the cars of each visible train, this frame
    poses: Vec<(usize, Vec<CarPose>)>,
}

/// A crossing warns when a train's front is this many seconds away at its speed, or this near
/// (m), until its back is this far past (m).
const WARNING_TIME: f32 = 25.0;
const WARNING_DISTANCE: f32 = 80.0;
const CLEAR_DISTANCE: f32 = 10.0;
/// The barriers go down (and up) at this share of the way a second, once the lights have
/// flashed this long, s.
const BARRIER_RATE: f32 = 0.2;
const BARRIER_DELAY: f32 = 4.0;
/// A person can board a car from this far outside it, m.
const BOARD_REACH: f32 = 2.5;
/// Stepping off, the player lands this far out from the side of the car, m, and looks for the
/// platform's surface up to this far above the rails.
const STEP_OFF: f32 = 0.9;
const STEP_OFF_PROBE: f32 = 2.0;
/// Cars and people the trains hit are pushed out to this far beside the car, m, and given this
/// speed away from it, m/s.
const PERSON_CLEARANCE: f32 = 0.4;
const VEHICLE_CLEARANCE: f32 = 0.3;
const KNOCK_SPEED: f32 = 4.0;
/// Traffic stops for trains and lowered barriers: points along each car this far apart, m, and
/// along each barrier this many.
const OBSTACLE_SPACING: f32 = 3.0;
const BARRIER_OBSTACLE_POINTS: usize = 4;
/// Trains further than this from the player are not posed (nor drawn, pushing, nor in traffic's
/// way), m.
const POSE_RANGE: f32 = 2500.0;

impl TrainSystem {
    pub fn new(railway: &Railway, renderer: &Renderer) -> TrainSystem {
        let crossings = railway.scenery.crossings.len();
        TrainSystem {
            trains: Trains::new(railway),
            models: TrainModels::new(renderer),
            crossing_parts: CrossingParts::new(renderer),
            barriers: vec![0.0; crossings],
            warning: vec![0.0; crossings],
            poses: Vec::new(),
        }
    }

    /// The poses of the cars of train `index`, if it is in range this frame.
    pub fn poses_of(&self, index: usize) -> Option<&[CarPose]> {
        self.poses.iter().find(|(train, _)| *train == index).map(|(_, poses)| poses.as_slice())
    }

    /// The level crossings whose lights flash, and how far their barriers are down.
    fn update_crossings(&mut self, railway: &Railway, dt: f32) {
        let mut warns = vec![false; self.warning.len()];
        for train in self.trains.trains.iter().filter(|train| train.visible()) {
            let route = &railway.routes[train.route];
            for &(crossing, distance) in &route.crossings {
                let ahead = distance - train.front;
                if ahead < (train.speed * WARNING_TIME).max(WARNING_DISTANCE) && -ahead < train.length + CLEAR_DISTANCE {
                    warns[crossing as usize] = true;
                }
            }
        }
        for ((warning, barrier), warns) in self.warning.iter_mut().zip(&mut self.barriers).zip(warns) {
            if warns {
                *warning += dt;
                // (down once the lights have flashed a while)
                if *warning > BARRIER_DELAY {
                    *barrier = (*barrier + BARRIER_RATE * dt).min(1.0);
                }
            } else {
                *warning = 0.0;
                *barrier = (*barrier - BARRIER_RATE * dt).max(0.0);
            }
        }
    }

    /// Are crossing `index`'s lights flashing?
    fn flashing(&self, index: usize) -> bool {
        self.warning[index] > 0.0 || self.barriers[index] > 0.0
    }
}

/// Points in plan along the barrier of `post`, down by `down` (0..1; traffic stops for it as
/// soon as it starts to come down).
fn barrier_points(post: &CrossingPost, down: f32) -> impl Iterator<Item = Vec2> + '_ {
    let reach = post.arm_length * down.max(1.0 / BARRIER_OBSTACLE_POINTS as f32);
    (1..=BARRIER_OBSTACLE_POINTS).map(move |point| post.foot + post.arm_direction * (reach * point as f32 / BARRIER_OBSTACLE_POINTS as f32))
}

impl Game {
    /// Runs the trains (with the player's controls, if they drive one), the level crossings, and
    /// pushes what the trains hit out of their way.
    pub(super) fn update_trains(&mut self, dt: f32) {
        if let Some(index) = self.riding {
            if is_key_pressed(KeyCode::E) {
                self.toggle_train_controls(index);
            }
            let throttle = (is_key_down(KeyCode::W) || is_key_down(KeyCode::Up)) as i32 as f32 - (is_key_down(KeyCode::S) || is_key_down(KeyCode::Down)) as i32 as f32;
            self.trains.trains.trains[index].throttle = (throttle + self.demo.throttle).clamp(-1.0, 1.0);
        }
        let railway = &self.world.railway;
        self.trains.trains.update(railway, dt);
        self.trains.update_crossings(railway, dt);
        // pose the trains near the player
        let (player, _) = self.player_pose();
        let poses: Vec<(usize, Vec<CarPose>)> = (0..self.trains.trains.trains.len())
            .filter(|index| self.trains.trains.trains[*index].visible())
            .map(|index| (index, self.trains.trains.poses(railway, index)))
            .filter(|(_, poses)| poses.iter().any(|pose| pose.position.distance(player) < POSE_RANGE))
            .collect();
        self.trains.poses = poses;
        self.push_off_the_track();
    }

    /// Pushes the vehicles and the person on foot that a train's cars overlap out to its side.
    fn push_off_the_track(&mut self) {
        for (train_index, poses) in &self.trains.poses {
            let speed = self.trains.trains.trains[*train_index].speed;
            for pose in poses {
                let spec = pose.kind.spec();
                let (forward, right) = (pose.forward(), Vec2::new(-pose.forward().y, pose.forward().x));
                // out to the nearer side, `clearance` beyond the car
                let out = |point: Vec2, clearance: f32| {
                    let offset = point - pose.position;
                    let across = offset.dot(right);
                    let side = if across >= 0.0 { 1.0 } else { -1.0 };
                    (point + right * (side * (spec.width * 0.5 + clearance) - across), right * side)
                };
                for vehicle in self.vehicles.iter_mut().filter(|vehicle| vehicle.altitude() < AIRBORNE && (vehicle.y - pose.y).abs() < SAME_LEVEL) {
                    let radius = vehicle.collision_radius();
                    if !vehicle.collision_circles().iter().any(|centre| pose.contains(*centre, radius)) {
                        continue;
                    }
                    let (position, away) = out(vehicle.position, radius + VEHICLE_CLEARANCE);
                    vehicle.position = position;
                    vehicle.velocity = forward * speed + away * KNOCK_SPEED;
                    if vehicle.traffic.is_some() {
                        vehicle.traffic = None;
                        vehicle.parked_time = 0.0;
                    }
                }
                if let Some(person) = self.on_foot.as_mut()
                    && self.inside.is_none()
                    && (person.y - pose.y).abs() < SAME_LEVEL
                    && pose.contains(person.position, PERSON_CLEARANCE)
                {
                    person.position = out(person.position, PERSON_CLEARANCE).0;
                }
            }
        }
    }

    /// The fraction along `from`-`to` where it first runs into the car of a train (other than the
    /// one ridden) whose body spans height `y` (1.0 if none), for keeping the camera out of them.
    pub(super) fn train_raycast(&self, from: Vec2, to: Vec2, y: f32) -> f32 {
        let mut nearest = 1.0f32;
        for (index, poses) in &self.trains.poses {
            if self.riding == Some(*index) {
                continue;
            }
            for pose in poses.iter().filter(|pose| pose.spans_height(y)) {
                nearest = nearest.min(pose.segment_hit(from, to));
            }
        }
        nearest
    }

    /// What AI traffic stops for besides other vehicles: the trains' cars and the lowered
    /// barriers of the level crossings (points and heights).
    pub(super) fn train_obstacles(&self) -> Vec<(Vec2, f32)> {
        let mut obstacles = Vec::new();
        for (_, poses) in &self.trains.poses {
            for pose in poses {
                let half_length = pose.kind.spec().length * 0.5;
                let count = (half_length * 2.0 / OBSTACLE_SPACING).ceil() as i32;
                for point in 0..=count {
                    let along = -half_length + half_length * 2.0 * point as f32 / count as f32;
                    obstacles.push((pose.position + pose.forward() * along, pose.y));
                }
            }
        }
        let (player, _) = self.player_pose();
        for (index, (crossing, barrier)) in self.world.railway.scenery.crossings.iter().zip(&self.trains.barriers).enumerate() {
            if !self.trains.flashing(index) || crossing.position.distance(player) > POSE_RANGE {
                continue;
            }
            let y = crate::terrain::height(crossing.position);
            for post in crossing_posts(crossing) {
                obstacles.extend(barrier_points(&post, *barrier).map(|point| (point, y)));
            }
        }
        obstacles
    }

    /// Boards the train car standing nearest the player on foot, if one is in reach. Returns
    /// whether they boarded.
    pub(super) fn board_train(&mut self) -> bool {
        let Some(person) = self.on_foot.as_ref() else { return false };
        let nearest = self
            .trains
            .poses
            .iter()
            .filter(|(index, _)| self.trains.trains.trains[*index].standing())
            .flat_map(|(index, poses)| poses.iter().enumerate().map(move |(car, pose)| (*index, car, pose)))
            .filter(|(_, _, pose)| (pose.y - person.y).abs() < SAME_LEVEL && pose.contains(person.position, BOARD_REACH))
            .min_by(|(_, _, pose_a), (_, _, pose_b)| pose_a.position.distance(person.position).total_cmp(&pose_b.position.distance(person.position)));
        let Some((index, car, _)) = nearest else { return false };
        self.on_foot = None;
        self.riding = Some(index);
        let train = &mut self.trains.trains.trains[index];
        train.rider = Some(Rider { car, driving: false });
        let route = &self.world.railway.routes[train.route];
        let name = self.world.railway.spec_of(train.route).name();
        self.show_message(format!("{name} to {} - E: drive, F: get off", route.destination));
        true
    }

    /// Gets off the ridden train when it stands, onto the platform beside the car if there is
    /// one (else to its right).
    pub(super) fn leave_train(&mut self) {
        let Some(index) = self.riding else { return };
        let train = &self.trains.trains.trains[index];
        if !train.standing() {
            self.show_message("Wait for the train to stop!");
            return;
        }
        let car = train.rider.map_or(0, |rider| rider.car);
        let Some(pose) = self.trains.poses_of(index).and_then(|poses| poses.get(car)).copied() else { return };
        let right = Vec2::new(-pose.forward().y, pose.forward().x);
        let reach = pose.kind.spec().width * 0.5 + STEP_OFF;
        let sides = [pose.position + right * reach, pose.position - right * reach];
        let railway = &self.world.railway;
        let position = sides.iter().copied().find(|point| railway.platform_top(*point).is_some()).unwrap_or(sides[0]);
        let y = self.world.surface_height(position, pose.y + STEP_OFF_PROBE);
        self.trains.trains.trains[index].rider = None;
        self.riding = None;
        let heading = (position - pose.position).to_angle();
        self.on_foot = Some(OnFoot::new(position, y, heading));
    }

    /// Takes the controls of the ridden train (from its cab at the front), or hands them back.
    fn toggle_train_controls(&mut self, index: usize) {
        let train = &mut self.trains.trains.trains[index];
        let Some(rider) = train.rider.as_mut() else { return };
        rider.driving = !rider.driving;
        let driving = rider.driving;
        if driving {
            rider.car = 0;
        }
        train.throttle = 0.0;
        self.show_message(if driving { "You drive the train: W power, S brake - E: hand back" } else { "The driver takes over" });
    }

    /// Puts the player aboard the `number`th train on the map (counting round) that has a stop
    /// ahead, for `--train`.
    pub(super) fn ride_train(&mut self, number: usize) {
        let routes = &self.world.railway.routes;
        let visible: Vec<usize> = (0..self.trains.trains.trains.len())
            .filter(|index| {
                let train = &self.trains.trains.trains[*index];
                train.visible() && train.next_stop < routes[train.route].stops.len()
            })
            .collect();
        if visible.is_empty() {
            return;
        }
        let index = visible[number % visible.len()];
        if let Some(vehicle) = self.player_index() {
            self.vehicles[vehicle].is_player = false;
        }
        self.on_foot = None;
        self.riding = Some(index);
        self.trains.trains.trains[index].rider = Some(Rider { car: 0, driving: false });
        self.trains.poses = vec![(index, self.trains.trains.poses(&self.world.railway, index))];
    }

    /// The ridden car's pose.
    pub(super) fn ridden_car(&self) -> Option<CarPose> {
        let index = self.riding?;
        let car = self.trains.trains.trains[index].rider.map_or(0, |rider| rider.car);
        let railway = &self.world.railway;
        self.trains.trains.poses(railway, index).get(car).copied()
    }
}
