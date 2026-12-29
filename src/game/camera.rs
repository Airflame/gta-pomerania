//! The camera: behind the player (near or far), in the driver's seat or the cockpit, or high
//! above; aboard a train, inside it (see `trains::aboard`) or outside; on foot, over the shoulder or through the eyes, looking where the mouse points.
//! Turned with the mouse, kept above the ground and out of buildings, and inside a location
//! above its floor, under its ceiling and behind its walls.

use super::person::HIP_HEIGHT;
use super::Game;
use crate::geometry::lerp_angle;
use crate::terrain;
use crate::vehicle::aircraft::Flight;
use crate::vehicle::train::layout::FLOOR as TRAIN_FLOOR;
use crate::vehicle::VehicleKind;
use crate::water;
use macroquad::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CameraMode {
    Chase,
    Far,
    Hood,
    Top,
}

impl CameraMode {
    /// The next mode (V / C).
    pub fn next(self) -> CameraMode {
        match self {
            CameraMode::Chase => CameraMode::Far,
            CameraMode::Far => CameraMode::Hood,
            CameraMode::Hood => CameraMode::Top,
            CameraMode::Top => CameraMode::Chase,
        }
    }

    /// The next mode aboard a train: from the inside (`Hood`) out to the views from outside.
    pub fn next_aboard(self) -> CameraMode {
        match self {
            CameraMode::Hood => CameraMode::Chase,
            CameraMode::Chase => CameraMode::Far,
            CameraMode::Far => CameraMode::Top,
            CameraMode::Top => CameraMode::Hood,
        }
    }
}

/// Pitch of the chase cameras unless given, rad.
const DEFAULT_PITCH: f32 = 0.12;
/// The pitch stays within these limits behind a vehicle, and within these on foot (where it is
/// the angle looked down), rad.
pub(super) const MIN_PITCH: f32 = -0.25;
pub(super) const MAX_PITCH: f32 = 1.2;
pub(super) const ON_FOOT_MIN_PITCH: f32 = -1.0;
pub(super) const ON_FOOT_MAX_PITCH: f32 = 1.25;

pub struct Camera {
    /// heading the camera follows the player's with, and the mouse's orbit around it, rad
    pub yaw: f32,
    pub orbit: f32,
    pub pitch: f32,
    pub mode: CameraMode,
    pub eye: Vec3,
    /// distance as a share of the usual (the mouse wheel)
    pub zoom: f32,
    /// where the followed vehicle was last frame (the eye moves with aircraft before smoothing)
    followed: Vec3,
    /// how long the mouse has not turned the camera round a vehicle, s
    pub mouse_still: f32,
}

impl Camera {
    pub fn new(mode: CameraMode, pitch: Option<f32>, zoom: f32) -> Camera {
        Camera { yaw: 0.0, orbit: 0.0, pitch: pitch.unwrap_or(DEFAULT_PITCH), mode, eye: Vec3::ZERO, zoom, followed: Vec3::ZERO, mouse_still: 0.0 }
    }
}

/// How fast the camera turns to the player's heading (1/s; on foot it turns with them): in a
/// vehicle that moves faster than this (m/s), in one that stands.
const FOLLOW_MOVING: f32 = 3.5;
const MOVING_SPEED: f32 = 0.5;
const FOLLOW_STANDING: f32 = 1.0;
/// Length of what the camera follows when it is the player on foot, or nothing, m.
const PERSON_LENGTH: f32 = 1.0;
const NOTHING_LENGTH: f32 = 4.0;
/// The chase cameras tilt with this share of an aircraft's climb or dive.
const PITCH_FOLLOW: f32 = 0.85;
/// On foot the chase cameras turn around a point this high above the feet, this far from it
/// (near and far), and this much higher than it.
const ON_FOOT_PIVOT_HEIGHT: f32 = 1.55;
const ON_FOOT_DISTANCE: f32 = 3.6;
const ON_FOOT_FAR_DISTANCE: f32 = 6.5;
const ON_FOOT_RAISE: f32 = 0.35;
/// Distance behind and height above the player of the chase cameras: close behind a vehicle (a
/// base plus a share of its length) and far behind it. Pitching the camera up also raises it, by
/// this share of its distance.
const CHASE_DISTANCE: (f32, f32) = (3.8, 1.15);
const CHASE_HEIGHT: (f32, f32) = (1.9, 0.18);
const FAR_DISTANCE: (f32, f32) = (9.0, 1.6);
const FAR_HEIGHT: (f32, f32) = (4.5, 0.3);
const PITCH_RAISE: f32 = 0.9;
/// Behind a train they are this much higher, to see over the roofs of its cars, m.
const TRAIN_RAISE: f32 = 4.0;
/// The chase cameras look at a point this high above the vehicle, this far ahead.
const LOOK_HEIGHT_VEHICLE: f32 = 1.3;
const LOOK_AHEAD: f32 = 2.0;
/// The hood camera and the cockpit look this far ahead, a little down.
const HOOD_LOOK_DISTANCE: f32 = 10.0;
const COCKPIT_LOOK_DOWN: f32 = -0.03;
const HOOD_LOOK_DOWN: f32 = -0.05;
/// On foot the hood camera is the player's eyes: this high, this far forward of the middle of
/// the body.
const EYE_HEIGHT: f32 = 1.68;
const EYE_FORWARD: f32 = 0.12;
/// The top camera is this high above the player and this far behind (times the zoom).
const TOP_HEIGHT: f32 = 140.0;
const TOP_BEHIND: f32 = 40.0;
/// The eye follows where it should be at this rate (1/s; the hood camera and the cameras on foot
/// are not smoothed).
const EYE_SMOOTHING: f32 = 12.0;
/// The eye stays this far above the ground, and not more than this below the player's level
/// (not under the deck they are on) unless flying; over still water, this far above its surface
/// (riding the waves).
const GROUND_CLEARANCE: f32 = 0.6;
const BELOW_PLAYER: f32 = 0.5;
const WATER_CLEARANCE: f32 = 0.3;
/// Buildings between the target and the eye pull the eye in, to this far in front of them (and
/// not nearer to the target than this); not when it is this high above the ground (over most
/// roofs), nor when it is this close to the target.
const WALL_CLEARANCE: f32 = 0.6;
const MIN_DISTANCE: f32 = 0.3;
const ROOF_HEIGHT: f32 = 14.0;
const MIN_WALL_CHECK_DISTANCE: f32 = 0.5;
/// Inside a building the eye stays this far under the ceiling, m.
const CEILING_CLEARANCE: f32 = 0.4;

impl Game {
    /// Moves the camera after the player; returns the eye, the target and the up direction.
    pub(super) fn update_camera(&mut self, dt: f32) -> (Vec3, Vec3, Vec3) {
        // aboard a train the passenger's eyes go with the car
        if let (Some((eye, target, up)), Some(car)) = (self.view_from_train(), self.ridden_car()) {
            self.camera.eye = eye;
            self.camera.yaw = car.heading;
            return (eye, target, up);
        }
        // a swimmer lies forward in the water, the eyes turned with the body about the hips
        let body_pitch = self.on_foot.as_ref().map_or(0.0, |person| person.gait.body_pitch());
        let ridden = self.ridden_car();
        let (position, heading, length, speed) = if let Some(person) = &self.on_foot {
            (person.position, person.heading, PERSON_LENGTH, 0.0)
        } else if let (Some(car), Some(index)) = (ridden, self.riding) {
            (car.position, car.heading, car.kind.spec().length, self.trains.trains.trains[index].speed)
        } else if let Some(index) = self.player_index() {
            let vehicle = &self.vehicles[index];
            (vehicle.position, vehicle.heading, vehicle.kind.spec().length, vehicle.speed())
        } else {
            (Vec2::ZERO, 0.0, NOTHING_LENGTH, 0.0)
        };
        let player_height = self.player_height();
        let on_foot = self.on_foot.is_some();
        // in an aircraft: its model transform, cockpit and pitch (a saucer's lean is not followed)
        let aircraft = self.player_index().filter(|_| !on_foot).and_then(|index| {
            let vehicle = &self.vehicles[index];
            let pitch = |flight: &Flight| if vehicle.kind == VehicleKind::Saucer { 0.0 } else { flight.pitch };
            vehicle.flight.as_ref().map(|flight| (vehicle.transform(), vehicle.kind.cockpit(), pitch(flight)))
        });
        let aircraft_pitch = aircraft.map(|(_, _, pitch)| pitch).unwrap_or(0.0);
        // on foot the camera turns with the player (the mouse turns both); behind a vehicle it
        // follows its heading (reverse: keep looking forward)
        if on_foot {
            self.camera.yaw = heading;
        } else {
            let follow = if speed.abs() > MOVING_SPEED { FOLLOW_MOVING } else { FOLLOW_STANDING };
            self.camera.yaw = lerp_angle(self.camera.yaw, heading, (follow * dt).min(1.0));
        }
        let yaw = self.camera.yaw + self.camera.orbit;
        // on foot: where the player looks (pitch is the angle looked down)
        let pitch = self.camera.pitch;
        let look = Vec3::new(yaw.cos() * pitch.cos(), -pitch.sin(), yaw.sin() * pitch.cos());
        let level_ahead = Vec3::new(yaw.cos(), 0.0, yaw.sin());
        // (on foot, from the soles: the layers over the ground lift them)
        let sole_lift = self.on_foot.as_ref().map_or(0.0, |person| person.sole_lift) + if ridden.is_some() { TRAIN_FLOOR } else { 0.0 };
        let followed = Vec3::new(position.x, player_height + sole_lift, position.y);
        // a flying aircraft drags the eye along before smoothing (so it does not trail far behind)
        if aircraft.is_some() {
            self.camera.eye += followed - self.camera.followed;
        }
        self.camera.followed = followed;
        // chase cameras tilt with the aircraft's climb or dive
        let tilt = aircraft_pitch * PITCH_FOLLOW;
        let ahead = Vec3::new(yaw.cos() * tilt.cos(), tilt.sin(), yaw.sin() * tilt.cos());
        let zoom = self.camera.zoom;
        let mut up = Vec3::Y;
        let (eye, target) = match self.camera.mode {
            CameraMode::Chase | CameraMode::Far if on_foot => {
                // over the shoulder, turning around the head (which the walls are checked from)
                let distance = if self.camera.mode == CameraMode::Chase { ON_FOOT_DISTANCE } else { ON_FOOT_FAR_DISTANCE } * zoom;
                let pivot = followed + Vec3::Y * ON_FOOT_PIVOT_HEIGHT;
                (pivot - look * distance + Vec3::Y * ON_FOOT_RAISE, pivot)
            }
            CameraMode::Chase | CameraMode::Far => {
                let (distance, height) = if self.camera.mode == CameraMode::Chase {
                    (CHASE_DISTANCE.0 + length * CHASE_DISTANCE.1, CHASE_HEIGHT.0 + length * CHASE_HEIGHT.1)
                } else {
                    (FAR_DISTANCE.0 + length * FAR_DISTANCE.1, FAR_HEIGHT.0 + length * FAR_HEIGHT.1)
                };
                let distance = distance * zoom;
                let height = if ridden.is_some() { height + TRAIN_RAISE } else { height };
                let pitch = self.camera.pitch;
                let eye = followed - ahead * distance * pitch.cos() + Vec3::Y * (height + distance * pitch.sin().max(0.0) * PITCH_RAISE);
                let target = followed + Vec3::Y * LOOK_HEIGHT_VEHICLE + ahead * LOOK_AHEAD;
                (eye, target)
            }
            CameraMode::Hood if aircraft.is_some() => {
                // cockpit: above the cowling, looking along the nose; the horizon rolls
                let (transform, cockpit, _) = aircraft.unwrap();
                let eye = transform.transform_point3(cockpit);
                let look = transform.transform_vector3(Vec3::new(self.camera.orbit.cos(), COCKPIT_LOOK_DOWN, self.camera.orbit.sin()));
                up = transform.transform_vector3(Vec3::Y);
                (eye, eye + look * HOOD_LOOK_DISTANCE)
            }
            CameraMode::Hood => {
                let heading_ahead = Vec3::new(heading.cos(), 0.0, heading.sin());
                if on_foot {
                    // through the player's eyes
                    let eye_above_hips = EYE_HEIGHT - HIP_HEIGHT;
                    let eye_forward = EYE_FORWARD + eye_above_hips * body_pitch.sin();
                    let eye_height = EYE_HEIGHT - eye_above_hips * (1.0 - body_pitch.cos());
                    let eye = followed + heading_ahead * eye_forward + Vec3::Y * eye_height;
                    (eye, eye + look * HOOD_LOOK_DISTANCE)
                } else {
                    // before the windscreen, leaning with the vehicle
                    let eye = self.hood_vehicle().map_or(followed, |index| self.vehicles[index].transform().transform_point3(self.vehicles[index].kind.hood_eye()));
                    (eye, eye + Vec3::new(yaw.cos(), HOOD_LOOK_DOWN, yaw.sin()) * HOOD_LOOK_DISTANCE)
                }
            }
            CameraMode::Top => {
                let eye = followed + Vec3::Y * TOP_HEIGHT * zoom - level_ahead * TOP_BEHIND * zoom;
                (eye, followed)
            }
        };
        // smooth eye a little (not in hood mode, nor on foot, where the mouse turns it at once)
        let eye = if self.camera.mode == CameraMode::Hood || on_foot { eye } else { self.camera.eye.lerp(eye, (EYE_SMOOTHING * dt).min(1.0)) };
        // above the ground (and when following on foot or by car, not under the deck it is on;
        // inside a location there is no ground, only the floor the player is on)
        let lowest = if aircraft.is_some() { f32::MIN } else { player_height - BELOW_PLAYER };
        let indoors = self.interior().is_some();
        let floor = if indoors {
            lowest + GROUND_CLEARANCE
        } else {
            match water::at(Vec2::new(eye.x, eye.z), &self.waves, get_time() as f32) {
                Some(water) => (water.surface + WATER_CLEARANCE).max(lowest + GROUND_CLEARANCE),
                None => terrain::height(Vec2::new(eye.x, eye.z)).max(lowest) + GROUND_CLEARANCE,
            }
        };
        let eye = if eye.y < floor { Vec3::new(eye.x, floor, eye.z) } else { eye };
        // inside a building: under the ceiling over the player
        let ceiling = self.interior().and_then(|interior| interior.ceiling_above(position, player_height + super::INDOOR_PROBE));
        let eye = match ceiling {
            Some(ceiling) if eye.y > ceiling - CEILING_CLEARANCE && self.camera.mode != CameraMode::Top => Vec3::new(eye.x, ceiling - CEILING_CLEARANCE, eye.z),
            _ => eye,
        };
        // keep the camera out of buildings (the check is 2D, so skip it when the camera is high
        // above most roofs, unless inside)
        let behind_player = matches!(self.camera.mode, CameraMode::Chase | CameraMode::Far);
        let eye = if behind_player && (indoors || eye.y - terrain::height(Vec2::new(eye.x, eye.z)) < ROOF_HEIGHT) { self.out_of_buildings(eye, target) } else { eye };
        self.camera.eye = eye;
        // on foot the chase cameras look where the player looks, from wherever the eye ended up
        let target = if on_foot && behind_player { eye + look * HOOD_LOOK_DISTANCE } else { target };
        (eye, target, up)
    }

    /// The road vehicle the hood camera looks over the bonnet of, if it does.
    pub(super) fn hood_vehicle(&self) -> Option<usize> {
        let driving = self.camera.mode == CameraMode::Hood && self.on_foot.is_none() && self.riding.is_none();
        self.player_index().filter(|index| driving && !self.vehicles[*index].kind.flies())
    }

    /// The eye moved towards the target until no building stands between them.
    fn out_of_buildings(&self, eye: Vec3, target: Vec3) -> Vec3 {
        let target_point = Vec2::new(target.x, target.z);
        let eye_point = Vec2::new(eye.x, eye.z);
        let away = eye_point - target_point;
        let distance = away.length();
        if distance > MIN_WALL_CHECK_DISTANCE {
            let probe = target_point + away / distance * (distance + WALL_CLEARANCE);
            // (inside a location, out of its walls at the height looked from)
            let hit = self.surroundings().raycast(target_point, probe, target.y);
            let hit = if self.inside.is_none() { hit.min(self.train_raycast(target_point, probe, eye.y)) } else { hit };
            if hit < 1.0 {
                let clear = ((distance + WALL_CLEARANCE) * hit - WALL_CLEARANCE).max(MIN_DISTANCE);
                let point = target_point + away / distance * clear;
                return Vec3::new(point.x, eye.y, point.y);
            }
        }
        eye
    }
}
