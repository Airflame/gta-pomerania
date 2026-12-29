//! The player aboard a train: boarding through its doors, walking about in its cars, taking a
//! seat, the driver's controls, and getting off. Where they are is kept in the car's own frame
//! (see `vehicle::train::layout`), so that the car carries them along, also when the train turns
//! back.

use super::super::camera::{CameraMode, MAX_PITCH, MIN_PITCH};
use super::super::controls::Arrows;
use super::super::on_foot::OnFoot;
use super::super::person::{Gait, Pose};
use super::super::{Game, SAME_LEVEL};
use crate::cli::Args;
use crate::vehicle::train::layout::{car_boundary, Layout};
use crate::vehicle::train::{CarKind, CarPose, Rider, TrainState};
use macroquad::prelude::*;
use serde::{Deserialize, Serialize};
use std::f32::consts::{PI, TAU};

/// Walking and hurrying through a train, m/s; backwards at this share of the speed.
const WALK_SPEED: f32 = 1.9;
const HURRY_SPEED: f32 = 3.6;
const BACKWARDS_SHARE: f32 = 0.7;
/// The eyes above the floor: standing, sitting on a passenger's seat and in the driver's, m; and
/// how far ahead of the middle of a seat they are, m.
const STANDING_EYES: f32 = 1.66;
const SEATED_EYES: f32 = 1.2;
const DRIVING_EYES: f32 = 1.34;
const SEATED_EYES_AHEAD: f32 = 0.02;
/// The near clip plane inside a car, m, and how near its end the next car is drawn with it.
pub(in crate::game) const INSIDE_NEAR_PLANE: f32 = 0.08;
const NEXT_CAR_REACH: f32 = 3.0;
/// A person can board a car from this far outside it, m.
const BOARD_REACH: f32 = 2.5;
/// Walking into an open doorway faster than this boards, m/s; the doorway counts this far either
/// side of its middle, m.
const BOARDING_SPEED: f32 = 0.5;
const DOORWAY_REACH: f32 = 0.75;
/// Walking out, the passenger has left the car this far beyond its inner side, m.
const OUT_OF_DOOR: f32 = 0.3;
/// Stepping off, the player lands this far out from the side of the car, m, and looks for the
/// platform's surface up to this far above the rails.
const STEP_OFF: f32 = 0.7;
const STEP_OFF_PROBE: f32 = 2.0;
/// The cab's door counts as looked at within this angle of straight ahead (as a cosine).
const LOOKING_AHEAD_COSINE: f32 = 0.4;

/// The player on a train.
#[derive(Clone, Serialize, Deserialize)]
pub(in crate::game) struct Passenger {
    /// where in the car they are, in plan in its own frame
    pub position: Vec2,
    /// which way they look, from the car's +x towards its +z, rad
    pub heading: f32,
    /// the seat they sit on
    seat: Option<usize>,
    #[serde(skip, default = "Gait::new")]
    gait: Gait,
    /// the camera they had before they boarded
    camera_before: CameraMode,
}

impl Passenger {
    pub fn new() -> Passenger {
        Passenger { position: Vec2::ZERO, heading: 0.0, seat: None, gait: Gait::new(), camera_before: CameraMode::Chase }
    }
}

/// The cars the camera is in: the train, and which of its cars.
pub(in crate::game) struct CarsAround {
    pub train: usize,
    pub cars: Vec<usize>,
}

/// What E does for the passenger where they are.
#[derive(Clone, Copy, PartialEq)]
enum Offer {
    GetUp,
    Sit(usize),
    TakeControls,
    HandBack,
    /// the cab at the back of the train
    WrongCab,
}

/// The way out of a car on `side` (-1 left, 1 right of its model), as an index into its doors'
/// sides.
fn side_index(side: f32) -> usize {
    if side < 0.0 { 0 } else { 1 }
}

impl Game {
    /// Does the player see the inside of the train they ride?
    pub(in crate::game) fn inside_train(&self) -> bool {
        self.riding.is_some() && self.camera.mode == CameraMode::Hood
    }

    fn rider(&self) -> Option<(usize, Rider)> {
        let index = self.riding?;
        Some((index, self.trains.trains.trains[index].rider?))
    }

    /// The controls aboard: E (seats and the driver's controls), walking about, and the throttle.
    pub(super) fn act_aboard(&mut self, arrows: Arrows, dt: f32) {
        let Some((index, rider)) = self.rider() else { return };
        if is_key_pressed(KeyCode::E) {
            self.take_offer(index);
        }
        let throttle = if rider.driving { arrows.forwards() } else { 0.0 };
        self.trains.trains.trains[index].throttle = (throttle + self.demo.throttle).clamp(-1.0, 1.0);
        if !rider.driving && self.inside_train() {
            self.walk_aboard(index, arrows, dt);
        }
    }

    /// What E would do now.
    fn offer(&self, index: usize) -> Option<Offer> {
        let train = &self.trains.trains.trains[index];
        let rider = train.rider?;
        if rider.driving {
            return Some(Offer::HandBack);
        }
        // (from outside, the player just takes over)
        if !self.inside_train() {
            return Some(Offer::TakeControls);
        }
        let passenger = &self.passenger;
        if passenger.seat.is_some() {
            return Some(Offer::GetUp);
        }
        let kind = train.cars[rider.car].kind;
        let layout = Layout::of(kind);
        if layout.by_cab(passenger.position) && passenger.heading.cos() > LOOKING_AHEAD_COSINE {
            return Some(if rider.car == train.cab_car() { Offer::TakeControls } else { Offer::WrongCab });
        }
        // (nothing leads from an open carriage to its locomotive)
        let seat = layout.seat_near(passenger.position, passenger.heading).map(Offer::Sit);
        seat.or((kind == CarKind::NarrowCarriage).then_some(Offer::TakeControls))
    }

    /// The offer in words, for the panel.
    pub(super) fn offer_text(&self) -> &'static str {
        match self.riding.and_then(|index| self.offer(index)) {
            Some(Offer::GetUp) => "E: get up",
            Some(Offer::Sit(_)) => "E: sit down",
            Some(Offer::TakeControls) => "E: drive",
            Some(Offer::HandBack) => "E: hand back",
            Some(Offer::WrongCab) => "The driver sits at the other end",
            None => "The driver's cab is at the front",
        }
    }

    fn take_offer(&mut self, index: usize) {
        match self.offer(index) {
            Some(Offer::Sit(seat)) => {
                let layout = self.ridden_layout(index);
                self.take_seat(&layout, seat);
            }
            Some(Offer::GetUp) => self.get_up(index),
            Some(Offer::TakeControls | Offer::HandBack) => self.toggle_train_controls(index),
            Some(Offer::WrongCab) => self.show_message("The driver sits at the other end of the train"),
            None => {}
        }
    }

    fn ridden_layout(&self, index: usize) -> Layout {
        let train = &self.trains.trains.trains[index];
        Layout::of(train.cars[train.rider.map_or(0, |rider| rider.car)].kind)
    }

    fn take_seat(&mut self, layout: &Layout, seat: usize) {
        self.passenger.seat = Some(seat);
        self.passenger.position = layout.seats[seat].position;
        self.passenger.heading = layout.seats[seat].facing;
    }

    fn get_up(&mut self, index: usize) {
        if let Some(seat) = self.passenger.seat.take() {
            self.passenger.position = self.ridden_layout(index).beside_seat(seat);
        }
    }

    /// Takes the controls of the ridden train (from its cab), or hands them back.
    fn toggle_train_controls(&mut self, index: usize) {
        self.get_up(index);
        let train = &mut self.trains.trains.trains[index];
        let cab_car = train.cab_car();
        let Some(rider) = train.rider.as_mut() else { return };
        rider.driving = !rider.driving;
        let driving = rider.driving;
        let layout = Layout::of(train.cars[cab_car].kind);
        rider.car = cab_car;
        train.throttle = 0.0;
        if driving {
            if let Some(cab) = layout.cab {
                self.passenger.position = cab.seat;
            }
            // (looking the way the train goes)
            self.passenger.heading = if train.cars[cab_car].reversed { PI } else { 0.0 };
        } else if layout.doors.is_empty() {
            // from the locomotive back into the first carriage
            let carriage = if cab_car == 0 { 1 } else { cab_car - 1 };
            rider.car = carriage.min(train.cars.len() - 1);
            self.passenger.position = Vec2::ZERO;
        } else if let Some(cab) = layout.cab {
            /// from the cab's wall, m
            const BEHIND_CAB: f32 = 0.5;
            self.passenger.position = Vec2::new(cab.wall - BEHIND_CAB, 0.0);
        }
        self.show_message(if driving { "You drive the train: W power, S brake - E: hand back" } else { "The driver takes over" });
    }

    /// Walks the passenger the way they face and sideways, into the next cars and out of open doors.
    fn walk_aboard(&mut self, index: usize, arrows: Arrows, dt: f32) {
        let Some((_, rider)) = self.rider() else { return };
        let wish = Vec2::new(arrows.forwards() + self.demo.throttle, arrows.sideways() + self.demo.steering).clamp(Vec2::NEG_ONE, Vec2::ONE);
        if self.passenger.seat.is_some() {
            if wish == Vec2::ZERO {
                return;
            }
            self.get_up(index);
        }
        let speed = if is_key_down(KeyCode::LeftShift) { HURRY_SPEED } else { WALK_SPEED };
        let direction = wish.normalize_or_zero();
        let velocity = direction * speed * if direction.x < 0.0 { BACKWARDS_SHARE } else { 1.0 };
        let train = &self.trains.trains.trains[index];
        let kind = train.cars[rider.car].kind;
        let layout = Layout::of(kind);
        let open = if train.standing() { train.open_doors(rider.car) } else { [false; 2] };
        let passenger = &mut self.passenger;
        passenger.gait.advance(velocity, dt);
        // (doors that shut on them push them in)
        let from = layout.out_of_doorway(passenger.position, open);
        passenger.position = layout.walk(from, from + Vec2::from_angle(passenger.heading).rotate(velocity) * dt, open);
        let position = passenger.position;
        if position.y.abs() > layout.half_width + OUT_OF_DOOR {
            self.step_off(index, position.x, position.y.signum());
        } else if position.x.abs() > car_boundary(kind) {
            self.enter_next_car(index, rider.car);
        }
    }

    /// Moves the passenger from car `car` into the one beyond the end they are at.
    fn enter_next_car(&mut self, index: usize, car: usize) {
        let poses = self.trains.trains.poses(&self.world.railway, index);
        let at_front = (self.passenger.position.x > 0.0) != poses[car].reversed;
        let next = if at_front { car.checked_sub(1) } else { Some(car + 1).filter(|next| *next < poses.len()) };
        let Some(next) = next else { return };
        (self.passenger.position, self.passenger.heading) = poses[car].step_into(&poses[next], self.passenger.position, self.passenger.heading);
        if let Some(rider) = &mut self.trains.trains.trains[index].rider {
            rider.car = next;
        }
    }

    /// Boards the train car standing nearest the player on foot, if one is in reach. Returns
    /// whether there was one (its doors may be shut).
    pub(in crate::game) fn board_train(&mut self) -> bool {
        let Some(person) = self.on_foot.as_ref() else { return false };
        let nearest = self
            .trains
            .poses
            .iter()
            .filter(|(index, _)| self.trains.trains.trains[*index].standing())
            .flat_map(|(index, poses)| poses.iter().enumerate().map(move |(car, pose)| (*index, car, pose)))
            .filter(|(_, _, pose)| (pose.y - person.y).abs() < SAME_LEVEL && pose.contains(person.position, BOARD_REACH) && !Layout::of(pose.kind).doors.is_empty())
            .min_by(|(_, _, pose_a), (_, _, pose_b)| pose_a.position.distance(person.position).total_cmp(&pose_b.position.distance(person.position)));
        let Some((index, car, _)) = nearest else { return false };
        if !matches!(self.trains.trains.trains[index].state, TrainState::Dwelling { .. }) {
            self.show_message("Its doors are shut: board at a platform");
            return true;
        }
        self.enter_train(index, car);
        true
    }

    /// The doorway the player on foot walks into: the train and the car of it.
    pub(super) fn entered_doorway(&self) -> Option<(usize, usize)> {
        let person = self.on_foot.as_ref().filter(|_| self.inside.is_none())?;
        for (index, poses) in &self.trains.poses {
            let train = &self.trains.trains.trains[*index];
            if !train.standing() {
                continue;
            }
            for (car, pose) in poses.iter().enumerate() {
                if (person.y - pose.y).abs() > SAME_LEVEL || !pose.contains(person.position, super::PERSON_CLEARANCE) {
                    continue;
                }
                let place = pose.to_local(person.position);
                let walking = Vec2::from_angle(-pose.model_heading()).rotate(person.walking);
                let at_door = Layout::of(pose.kind).doors.iter().any(|door| (door - place.x).abs() < DOORWAY_REACH);
                if at_door && train.open_doors(car)[side_index(place.y)] && -walking.y * place.y.signum() > BOARDING_SPEED {
                    return Some((*index, car));
                }
            }
        }
        None
    }

    /// Takes the player on foot into car `car` of train `index`, through its nearest doorway.
    pub(super) fn enter_train(&mut self, index: usize, car: usize) {
        let Some(pose) = self.trains.poses_of(index).and_then(|poses| poses.get(car)).copied() else { return };
        let Some(person) = self.on_foot.take() else { return };
        let place = pose.to_local(person.position);
        self.passenger = Passenger {
            position: Layout::of(pose.kind).inside_door(place.x, place.y.signum()),
            heading: (person.heading - pose.model_heading()).rem_euclid(TAU),
            seat: None,
            gait: Gait::new(),
            camera_before: self.camera.mode,
        };
        self.settle_aboard(index, car);
        let train = &self.trains.trains.trains[index];
        let destination = self.world.railway.routes[train.route].destination;
        let name = self.world.railway.spec_of(train.route).name();
        self.show_message(format!("{name} to {destination} - V: look from outside, F: get off"));
    }

    /// Makes the player a rider in car `car` of train `index`, seeing it from inside.
    fn settle_aboard(&mut self, index: usize, car: usize) {
        self.riding = Some(index);
        self.trains.trains.trains[index].rider = Some(Rider { car, driving: false });
        self.camera.mode = CameraMode::Hood;
        self.camera.orbit = 0.0;
        self.camera.pitch = 0.0;
    }

    /// Gets off the ridden train when it stands, through the nearest doorway.
    pub(in crate::game) fn leave_train(&mut self) {
        let Some((index, rider)) = self.rider() else { return };
        let train = &self.trains.trains.trains[index];
        if !train.standing() {
            self.show_message("Wait for the train to stop!");
            return;
        }
        let Some(pose) = self.trains.trains.poses(&self.world.railway, index).get(rider.car).copied() else { return };
        // the side the doors open on, or where there is a platform
        let open = train.open_doors(rider.car);
        let reach = pose.kind.spec().width * 0.5 + STEP_OFF;
        let along = self.passenger.position.x;
        let at_platform = |side: f32| {
            let beside = pose.position + Vec2::from_angle(pose.model_heading()).rotate(Vec2::new(along, side * reach));
            self.world.railway.platform_top(beside).is_some()
        };
        let sides = [1.0, -1.0];
        let side = sides.into_iter().find(|side| open[side_index(*side)]).or_else(|| sides.into_iter().find(|side| at_platform(*side))).unwrap_or(1.0);
        let door = Layout::of(pose.kind).inside_door(along, side).x;
        self.step_off(index, door, side);
    }

    /// Puts the passenger on foot beside the car, `along` it on `side` (-1 left, 1 right).
    fn step_off(&mut self, index: usize, along: f32, side: f32) {
        let Some((_, rider)) = self.rider() else { return };
        let Some(pose) = self.trains.trains.poses(&self.world.railway, index).get(rider.car).copied() else { return };
        let reach = pose.kind.spec().width * 0.5 + STEP_OFF;
        let turn = Vec2::from_angle(pose.model_heading());
        let position = pose.position + turn.rotate(Vec2::new(along, side * reach));
        let y = self.world.surface_height(position, pose.y + STEP_OFF_PROBE);
        // (facing out, or the way they walked)
        let walking_out = self.inside_train() && self.passenger.heading.sin() * side > 0.0;
        let heading = if walking_out { self.passenger.heading + pose.model_heading() } else { turn.rotate(Vec2::new(0.0, side)).to_angle() };
        self.trains.trains.trains[index].rider = None;
        self.riding = None;
        self.camera.mode = self.passenger.camera_before;
        self.camera.orbit = 0.0;
        self.on_foot = Some(OnFoot::new(position, y, heading.rem_euclid(TAU)));
    }

    /// The next camera mode (V / C). Aboard a train: from the inside to the views of it from
    /// outside.
    pub(in crate::game) fn step_camera_mode(&mut self) {
        self.camera.mode = if self.riding.is_some() { self.camera.mode.next_aboard() } else { self.camera.mode.next() };
        if self.riding.is_some() {
            // (a person may look further up and down than the camera behind a vehicle)
            self.camera.pitch = if self.inside_train() { 0.0 } else { self.camera.pitch.clamp(MIN_PITCH, MAX_PITCH) };
            self.camera.orbit = 0.0;
        }
    }

    /// The eye, what it looks at and the up direction, seen from inside the ridden train.
    pub(in crate::game) fn view_from_train(&self) -> Option<(Vec3, Vec3, Vec3)> {
        let car = self.ridden_car().filter(|_| self.inside_train())?;
        let (_, rider) = self.rider()?;
        let layout = Layout::of(car.kind);
        let passenger = &self.passenger;
        let (ahead, height) = match (rider.driving, passenger.seat) {
            (true, _) => (Vec2::ZERO, DRIVING_EYES),
            (false, Some(seat)) => (Vec2::from_angle(layout.seats[seat].facing) * SEATED_EYES_AHEAD, SEATED_EYES),
            (false, None) => (Vec2::ZERO, STANDING_EYES),
        };
        let place = passenger.position + ahead;
        let transform = car.transform();
        let eye = transform.transform_point3(Vec3::new(place.x, layout.floor + height, place.y));
        let (heading, pitch) = (passenger.heading + self.camera.orbit, self.camera.pitch);
        let look = Vec3::new(heading.cos() * pitch.cos(), -pitch.sin(), heading.sin() * pitch.cos());
        /// the target's distance only gives the direction, m
        const LOOK_DISTANCE: f32 = 10.0;
        Some((eye, eye + transform.transform_vector3(look) * LOOK_DISTANCE, transform.transform_vector3(Vec3::Y)))
    }

    /// The cars drawn round the camera inside a train, nearer than the scene can show them.
    pub(in crate::game) fn cars_around_camera(&self) -> Option<CarsAround> {
        let (index, rider) = self.rider().filter(|_| self.inside_train())?;
        let train = &self.trains.trains.trains[index];
        let car = train.cars[rider.car];
        let mut cars = vec![rider.car];
        let position = self.passenger.position.x;
        if position.abs() > car_boundary(car.kind) - NEXT_CAR_REACH && !rider.driving {
            let at_front = (position > 0.0) != car.reversed;
            let next = if at_front { rider.car.checked_sub(1) } else { Some(rider.car + 1).filter(|next| *next < train.cars.len()) };
            cars.extend(next);
        }
        Some(CarsAround { train: index, cars })
    }

    /// The player's body aboard the train, for the views from outside.
    pub(in crate::game) fn passenger_pose(&self) -> Option<Pose> {
        let car = self.ridden_car().filter(|_| !self.inside_train())?;
        let (_, rider) = self.rider()?;
        let passenger = &self.passenger;
        let layout = Layout::of(car.kind);
        // (someone sitting faces the way of the seat, wherever they look)
        let heading = match passenger.seat {
            Some(seat) => layout.seats[seat].facing,
            None if rider.driving && car.reversed => PI,
            None if rider.driving => 0.0,
            None => passenger.heading,
        };
        let root = car.transform() * Mat4::from_rotation_translation(Quat::from_rotation_y(-heading), Vec3::new(passenger.position.x, layout.floor, passenger.position.y));
        let seated = rider.driving || passenger.seat.is_some();
        Some(if seated { Pose::sitting(root) } else { Pose::new(root, &passenger.gait, 0.0) })
    }

    /// Puts the player aboard the `number`th train on the map (counting round) that has a stop
    /// ahead, for `--train`: in the car, on the seat or at the controls that `args` ask for,
    /// looking the way the train goes turned by its yaw.
    pub(in crate::game) fn ride_train(&mut self, number: usize, args: &Args) {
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
        let cars = &self.trains.trains.trains[index].cars;
        let car = args.car.unwrap_or(0).min(cars.len() - 1);
        // (nobody rides in the locomotive)
        let car = if Layout::of(cars[car].kind).doors.is_empty() { (car + 1).min(cars.len() - 1) } else { car };
        let reversed = cars[car].reversed;
        self.settle_aboard(index, car);
        let layout = self.ridden_layout(index);
        self.passenger.position = Vec2::new(layout.doors[0], 0.0);
        self.passenger.heading = if reversed { PI } else { 0.0 };
        if let Some(seat) = args.seat.filter(|seat| *seat < layout.seats.len()) {
            self.take_seat(&layout, seat);
        }
        if args.drive {
            self.toggle_train_controls(index);
        }
        self.camera.mode = args.camera.unwrap_or(CameraMode::Hood);
        // (from outside the yaw turns the camera round the train)
        *if self.inside_train() { &mut self.passenger.heading } else { &mut self.camera.orbit } += args.yaw.unwrap_or(0.0);
        self.camera.pitch = args.pitch.unwrap_or(self.camera.pitch);
        self.trains.poses = vec![(index, self.trains.trains.poses(&self.world.railway, index))];
    }

    /// The player is no longer on the train they ride, if any (they are about to be put elsewhere).
    pub(in crate::game) fn forget_train(&mut self) {
        if let Some(index) = self.riding.take() {
            let train = &mut self.trains.trains.trains[index];
            train.rider = None;
            train.throttle = 0.0;
        }
        self.passenger = Passenger::new();
    }

    /// Puts the player back aboard train `index` of a saved game, which knows them as its rider,
    /// as `passenger`. Returns false if that cannot be.
    pub(in crate::game) fn put_aboard(&mut self, index: usize, passenger: Passenger) -> bool {
        let Some(train) = self.trains.trains.trains.get(index) else { return false };
        let Some(car) = train.rider.and_then(|rider| train.cars.get(rider.car)) else { return false };
        if passenger.seat.is_some_and(|seat| seat >= Layout::of(car.kind).seats.len()) {
            return false;
        }
        self.riding = Some(index);
        self.passenger = passenger;
        true
    }

    /// The ridden car's pose.
    pub(in crate::game) fn ridden_car(&self) -> Option<CarPose> {
        let (index, rider) = self.rider()?;
        self.trains.trains.poses(&self.world.railway, index).get(rider.car).copied()
    }
}
