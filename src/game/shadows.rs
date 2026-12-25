//! The shadow pass: everything opaque near the camera, drawn into the key light's shadow cascades
//! and the lights' shadow maps before the scene (see `render::shadows`). Inside a location, only
//! the location and the player cast shadows.

use super::person::PLAYER_LOOK;
use super::scene::{draw_visible, vehicle_in_view};
use super::Game;
use crate::render::{ChangedArea, Light, MOVING_SHADOW_DISTANCE, SUN_CASCADE_COUNT, SUN_SHADOW_DISTANCE};
use crate::vehicle::Vehicle;
use macroquad::prelude::*;

/// A vehicle reaches at most this far from its middle (half a bus, or half a wingspan), m; and
/// this high above its wheels.
pub(super) const VEHICLE_REACH: f32 = 8.0;
pub(super) const VEHICLE_HEIGHT: f32 = 5.0;
/// The trains cast shadows up to this far beyond the shadows' reach (a long train's middle may lie
/// outside it while its end lies inside), m.
const TRAIN_MARGIN: f32 = 100.0;
/// A train's car reaches at most this far from its middle, m.
const TRAIN_CAR_REACH: f32 = 15.0;

/// What casts shadows from the lamps and moves, near enough to the camera for them to show: found
/// once a frame, for all the lights whose maps are drawn in it.
pub(super) struct LampCasters {
    /// the numbers of the vehicles and of the pedestrians in the game's lists
    vehicles: Vec<usize>,
    people: Vec<usize>,
}

impl Game {
    /// Draws the key light's shadow maps for a camera at `eye` looking at `target`, with a
    /// vertical field of view `field_of_view` (radians) and the width:height `aspect`, `changed`
    /// being what has changed in the world since the last frame. The shadows are seen from as far
    /// off as the lamps' light.
    pub(super) fn draw_sun_shadows(&mut self, eye: Vec3, target: Vec3, field_of_view: f32, aspect: f32, changed: &[ChangedArea]) {
        // (a location is all within the cascades)
        let distance = if self.location().is_some() { SUN_SHADOW_DISTANCE } else { self.renderer.light_sight() };
        if self.renderer.begin_sun_shadows(eye, target, field_of_view, aspect, distance) {
            for cascade in 0..SUN_CASCADE_COUNT {
                self.renderer.begin_cascade(cascade);
                self.draw_sun_casters();
            }
            self.renderer.end_shadows();
        }
        let far_maps = self.renderer.begin_far_shadows(distance, changed, self.complete_world);
        if far_maps.is_empty() {
            return;
        }
        for index in far_maps {
            self.renderer.begin_far_map(index);
            draw_visible(&self.renderer, self.world.streaming.opaque());
        }
        self.renderer.end_shadows();
    }

    /// Everything that casts a shadow, for the cascade being drawn: the ground (not the layers
    /// draped over it), the world's opaque chunks, the vehicles, the pedestrians, the trains and the player on
    /// foot;
    /// inside a location, the location and the player.
    fn draw_sun_casters(&self) {
        let renderer = &self.renderer;
        let camera = Vec2::new(renderer.camera_position.x, renderer.camera_position.z);
        if let Some(location) = self.location() {
            draw_visible(renderer, [location.opaque()]);
            self.draw_assistant();
            if let Some(person) = &self.on_foot {
                self.person_model.draw(renderer, &person.pose(self.camera.pitch), &PLAYER_LOOK);
            }
            return;
        }
        renderer.set_ground_casts(true);
        draw_visible(renderer, self.world.streaming.ground());
        renderer.set_ground_casts(false);
        draw_visible(renderer, self.world.streaming.opaque());
        for vehicle in self.vehicles.iter().filter(|vehicle| vehicle_in_view(renderer, vehicle)) {
            self.draw_vehicle(vehicle);
        }
        self.draw_pedestrian_sun_shadows();
        self.trains.draw_opaque(renderer, &self.world, camera, SUN_SHADOW_DISTANCE + TRAIN_MARGIN, None);
        self.draw_passenger();
        if let Some(person) = &self.on_foot {
            self.person_model.draw(renderer, &person.pose(self.camera.pitch), &PLAYER_LOOK);
        }
    }

    /// What moves and casts shadows from the lamps (see `LampCasters`).
    pub(super) fn lamp_casters(&self) -> LampCasters {
        let eye = self.renderer.camera_position;
        let camera = Vec2::new(eye.x, eye.z);
        let vehicles = (0..self.vehicles.len()).filter(|index| self.vehicles[*index].position.distance(camera) < MOVING_SHADOW_DISTANCE);
        LampCasters { vehicles: vehicles.collect(), people: self.pedestrians.casting_lamp_shadows(eye).collect() }
    }

    /// Everything that casts a shadow within the reach of `light`, for its shadow map (`near`:
    /// what moves near the camera, see `lamp_casters`): the
    /// world's opaque chunks, the vehicles (but the one it belongs to), the pedestrians, the trains
    /// and the player on foot; inside a location, the location and the player.
    pub(super) fn draw_light_casters(&self, light: &Light, near: &LampCasters) {
        let renderer = &self.renderer;
        let plan = Vec2::new(light.position.x, light.position.z);
        if let Some(location) = self.location() {
            draw_visible(renderer, [location.opaque()]);
            self.draw_assistant();
        } else {
            draw_visible(renderer, self.world.streaming.opaque_near(plan, light.range));
            let casts = |vehicle: &Vehicle| vehicle.position.distance(plan) < light.range + VEHICLE_REACH && vehicle_in_view(renderer, vehicle);
            for index in near.vehicles.iter().filter(|index| Some(**index) != light.owner && casts(&self.vehicles[**index])) {
                self.draw_vehicle(&self.vehicles[*index]);
            }
            self.draw_pedestrian_lamp_shadows(&near.people, plan, light.range);
            self.trains.draw_opaque(renderer, &self.world, plan, light.range + TRAIN_CAR_REACH, None);
        }
        if let Some(person) = &self.on_foot
            && person.position.distance(plan) < light.range + VEHICLE_REACH
        {
            self.person_model.draw(renderer, &person.pose(self.camera.pitch), &PLAYER_LOOK);
        }
    }
}
