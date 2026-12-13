//! The camera: behind the player (near or far), in the driver's seat or the cockpit, or high
//! above; turned with the mouse, kept above the ground and out of buildings, and inside a mall
//! under its ceiling and behind its walls.

use super::Game;
use crate::geometry::lerp_angle;
use crate::terrain;
use crate::vehicle::aircraft::Flight;
use crate::vehicle::VehicleKind;
use macroquad::prelude::*;

#[derive(Clone, Copy, PartialEq)]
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
}

/// Pitch of the chase cameras unless given, rad.
const DEFAULT_PITCH: f32 = 0.12;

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
}

impl Camera {
    pub fn new(mode: CameraMode, pitch: Option<f32>, zoom: f32) -> Camera {
        Camera { yaw: 0.0, orbit: 0.0, pitch: pitch.unwrap_or(DEFAULT_PITCH), mode, eye: Vec3::ZERO, zoom, followed: Vec3::ZERO }
    }
}

/// How fast the camera turns to the player's heading (1/s): on foot, in a vehicle that moves
/// faster than this (m/s), in one that stands.
const FOLLOW_ON_FOOT: f32 = 5.0;
const FOLLOW_MOVING: f32 = 3.5;
const MOVING_SPEED: f32 = 0.5;
const FOLLOW_STANDING: f32 = 1.0;
/// Length of what the camera follows when it is the player on foot, or nothing, m.
const PERSON_LENGTH: f32 = 1.0;
const NOTHING_LENGTH: f32 = 4.0;
/// The chase cameras tilt with this share of an aircraft's climb or dive.
const PITCH_FOLLOW: f32 = 0.85;
/// Distance behind and height above the player of the chase cameras: on foot; close behind a
/// vehicle (a base plus a share of its length) and far behind it. Pitching the camera up also
/// raises it, by this share of its distance.
const ON_FOOT_DISTANCE: f32 = 4.5;
const ON_FOOT_HEIGHT: f32 = 1.6;
const CHASE_DISTANCE: (f32, f32) = (3.8, 1.15);
const CHASE_HEIGHT: (f32, f32) = (1.9, 0.18);
const FAR_DISTANCE: (f32, f32) = (9.0, 1.6);
const FAR_HEIGHT: (f32, f32) = (4.5, 0.3);
const PITCH_RAISE: f32 = 0.9;
/// The chase cameras look at a point this high above the player on foot or in a vehicle, this
/// far ahead.
const LOOK_HEIGHT_ON_FOOT: f32 = 1.6;
const LOOK_HEIGHT_VEHICLE: f32 = 1.3;
const LOOK_AHEAD: f32 = 2.0;
/// The hood camera and the cockpit look this far ahead, a little down.
const HOOD_LOOK_DISTANCE: f32 = 10.0;
const COCKPIT_LOOK_DOWN: f32 = -0.03;
const HOOD_LOOK_DOWN: f32 = -0.05;
/// The hood camera sits this share of the vehicle's length forward of its middle, at the eye
/// height on foot or in a vehicle.
const HOOD_FORWARD_SHARE: f32 = 0.1;
const HOOD_HEIGHT_ON_FOOT: f32 = 1.7;
const HOOD_HEIGHT_VEHICLE: f32 = 1.35;
/// The top camera is this high above the player and this far behind (times the zoom).
const TOP_HEIGHT: f32 = 140.0;
const TOP_BEHIND: f32 = 40.0;
/// The eye follows where it should be at this rate (1/s; the hood camera is not smoothed).
const EYE_SMOOTHING: f32 = 12.0;
/// The eye stays this far above the ground, and not more than this below the player's level
/// (not under the deck they are on) unless flying.
const GROUND_CLEARANCE: f32 = 0.6;
const BELOW_PLAYER: f32 = 0.5;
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
        let (position, heading, length, speed) = if let Some(person) = &self.on_foot {
            (person.position, person.heading, PERSON_LENGTH, 0.0)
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
        // follow heading (reverse: keep looking forward)
        let follow = if on_foot {
            FOLLOW_ON_FOOT
        } else if speed.abs() > MOVING_SPEED {
            FOLLOW_MOVING
        } else {
            FOLLOW_STANDING
        };
        self.camera.yaw = lerp_angle(self.camera.yaw, heading, (follow * dt).min(1.0));
        let yaw = self.camera.yaw + self.camera.orbit;
        let level_ahead = Vec3::new(yaw.cos(), 0.0, yaw.sin());
        let followed = Vec3::new(position.x, player_height, position.y);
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
            CameraMode::Chase | CameraMode::Far => {
                let (distance, height) = if on_foot {
                    (ON_FOOT_DISTANCE, ON_FOOT_HEIGHT)
                } else if self.camera.mode == CameraMode::Chase {
                    (CHASE_DISTANCE.0 + length * CHASE_DISTANCE.1, CHASE_HEIGHT.0 + length * CHASE_HEIGHT.1)
                } else {
                    (FAR_DISTANCE.0 + length * FAR_DISTANCE.1, FAR_HEIGHT.0 + length * FAR_HEIGHT.1)
                };
                let distance = distance * zoom;
                let pitch = self.camera.pitch;
                let eye = followed - ahead * distance * pitch.cos() + Vec3::Y * (height + distance * pitch.sin().max(0.0) * PITCH_RAISE);
                let target = followed + Vec3::Y * (if on_foot { LOOK_HEIGHT_ON_FOOT } else { LOOK_HEIGHT_VEHICLE }) + ahead * LOOK_AHEAD;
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
                let eye = followed + heading_ahead * (length * HOOD_FORWARD_SHARE) + Vec3::Y * if on_foot { HOOD_HEIGHT_ON_FOOT } else { HOOD_HEIGHT_VEHICLE };
                (eye, eye + Vec3::new(yaw.cos(), HOOD_LOOK_DOWN, yaw.sin()) * HOOD_LOOK_DISTANCE)
            }
            CameraMode::Top => {
                let eye = followed + Vec3::Y * TOP_HEIGHT * zoom - level_ahead * TOP_BEHIND * zoom;
                (eye, followed)
            }
        };
        // smooth eye a little (not in hood mode)
        let eye = if self.camera.mode == CameraMode::Hood { eye } else { self.camera.eye.lerp(eye, (EYE_SMOOTHING * dt).min(1.0)) };
        // above the ground (and when following on foot or by car, not under the deck it is on)
        let floor = terrain::height(Vec2::new(eye.x, eye.z)).max(if aircraft.is_some() { f32::MIN } else { player_height - BELOW_PLAYER }) + GROUND_CLEARANCE;
        let eye = if eye.y < floor { Vec3::new(eye.x, floor, eye.z) } else { eye };
        // inside a building: under the ceiling over the player
        let indoors = self.interior().is_some();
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
        (eye, target, up)
    }

    /// The eye moved towards the target until no building stands between them.
    fn out_of_buildings(&self, eye: Vec3, target: Vec3) -> Vec3 {
        let target_point = Vec2::new(target.x, target.z);
        let eye_point = Vec2::new(eye.x, eye.z);
        let away = eye_point - target_point;
        let distance = away.length();
        if distance > MIN_WALL_CHECK_DISTANCE {
            let probe = target_point + away / distance * (distance + WALL_CLEARANCE);
            // (and out of the walls inside buildings, at the height looked from)
            let hit = self.world.raycast_at(target_point, probe, target.y);
            if hit < 1.0 {
                let clear = ((distance + WALL_CLEARANCE) * hit - WALL_CLEARANCE).max(MIN_DISTANCE);
                let point = target_point + away / distance * clear;
                return Vec3::new(point.x, eye.y, point.y);
            }
        }
        eye
    }
}
