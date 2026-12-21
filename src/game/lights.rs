//! The lights near the camera that light the scene themselves (see `render::lights`): the
//! world's lights (street lamps, park lanterns, floodlights, ...), the cars' headlights, tail
//! lights and underglow, the saucers' tractor beams, the trains' head lamps and the crossings'
//! flashing lights; inside a location, only its own (the malls' lights inside); and their shadow
//! maps.

use super::Game;
use super::shadows::{VEHICLE_HEIGHT, VEHICLE_REACH};
use crate::render::{ChangedArea, Light, Mover, ALL_ROUND_DISTANCE, CITY_LIGHTS, MAX_LIGHT_MAPS_PER_FRAME, MOVING_SHADOW_DISTANCE};
use crate::vehicle::{aircraft, car, Vehicle};
use crate::world::LightGroup;
use macroquad::prelude::*;

/// Lamps are looked for this far past where they show (see `Renderer::light_sight`; their light reaches what shows from a little
/// further off), m.
const LAMP_SEARCH_MARGIN: f32 = 30.0;
/// What moves is looked for this far past the lamps (the longest lights reach this far), m.
const MOVER_SEARCH_MARGIN: f32 = 60.0;
/// A vehicle slower than this (m/s) stands still: it does not make the lamps round it draw their
/// shadow maps again.
const STILL_SPEED: f32 = 0.01;
/// The player on foot reaches this far from the middle of their body, m.
const PERSON_REACH: f32 = 1.2;

impl Game {
    /// Picks the lights of the frame and draws their shadow maps (call with the camera set),
    /// `changed` being what has changed in the world since the last frame.
    pub(super) fn draw_light_shadows(&mut self, changed: &[ChangedArea]) {
        let candidates = self.lights_near_camera();
        let movers = self.movers();
        // (a screenshot draws them all at once)
        let budget = (!self.complete_world).then_some(MAX_LIGHT_MAPS_PER_FRAME);
        let to_draw = self.renderer.begin_lights(&candidates, &movers, changed, budget);
        if to_draw.is_empty() {
            return;
        }
        let casters = self.lamp_casters();
        for index in to_draw {
            let Some(light) = self.renderer.chosen_light(index).copied() else { continue };
            self.renderer.begin_light(index);
            self.draw_light_casters(&light, &casters);
        }
        self.renderer.end_shadows();
    }

    /// What moves and casts shadows near the camera (see `Mover`): the vehicles and the
    /// pedestrians that move, the trains, the crossings' barriers and the player on foot.
    fn movers(&self) -> Vec<Mover> {
        let renderer = &self.renderer;
        let camera = Vec2::new(renderer.camera_position.x, renderer.camera_position.z);
        let reach = renderer.light_sight() + LAMP_SEARCH_MARGIN + MOVER_SEARCH_MARGIN;
        let mut movers = Vec::new();
        // (inside a location the vehicles and the trains are elsewhere)
        let outdoors = self.inside.is_none();
        for vehicle in self.vehicles.iter().filter(|vehicle| outdoors && vehicle.position.distance(camera) < reach.min(MOVING_SHADOW_DISTANCE)) {
            if vehicle.velocity.length() > STILL_SPEED || vehicle.vertical_speed.abs() > STILL_SPEED {
                let centre = Vec3::new(vehicle.position.x, vehicle.y + VEHICLE_HEIGHT * 0.5, vehicle.position.y);
                movers.push(Mover { centre, radius: VEHICLE_REACH });
            }
        }
        if outdoors {
            movers.extend(self.pedestrian_movers());
            self.trains.movers(&self.world, camera, reach, &mut movers);
        }
        if let Some(person) = &self.on_foot {
            movers.push(Mover { centre: Vec3::new(person.position.x, person.y + PERSON_REACH, person.position.y), radius: PERSON_REACH });
        }
        movers
    }

    /// The lights that may light what the camera sees, and those all round it (see
    /// `ALL_ROUND_DISTANCE`).
    fn lights_near_camera(&self) -> Vec<Light> {
        let renderer = &self.renderer;
        let camera = Vec2::new(renderer.camera_position.x, renderer.camera_position.z);
        let city_lights = renderer.environment.light_levels[CITY_LIGHTS];
        let reach = renderer.light_sight() + LAMP_SEARCH_MARGIN;
        let mut lights = Vec::new();
        // the chunks' lights in sight and all round, a chunk at a time (inside a location, its own); the lights
        // indoors are on all day
        let eye = renderer.camera_position;
        let location = self.location();
        let groups: Box<dyn Iterator<Item = &LightGroup>> = match location {
            Some(location) => Box::new(location.lights().iter()),
            None => Box::new(self.world.streaming.lights_near(camera, reach)),
        };
        let groups = groups.filter(|group| {
            let distance = group.distance(eye);
            distance < reach && distance < group.reach && (distance < ALL_ROUND_DISTANCE || renderer.is_visible(group.min, group.max))
        });
        let lamps = groups.flat_map(|group| &group.lights).filter(|lamp| (lamp.indoor || city_lights > 0.0) && renderer.light_shows(lamp));
        lights.extend(lamps.map(|lamp| Light {
            color: if lamp.indoor { lamp.color } else { lamp.color.map(|channel| channel * city_lights) },
            ..*lamp
        }));
        if location.is_some() {
            return lights;
        }
        self.trains.lights(&self.world, camera, reach, city_lights, &mut lights);
        let shows = |vehicle: &Vehicle| vehicle.kind.flies() || renderer.lights_show_around(Vec3::new(vehicle.position.x, vehicle.y, vehicle.position.y), car::LIGHTS_REACH);
        for (index, vehicle) in self.vehicles.iter().enumerate().filter(|(_, vehicle)| vehicle.position.distance(camera) < reach && shows(vehicle)) {
            if vehicle.kind.flies() {
                lights.extend(aircraft::beam_light(&self.world, vehicle, renderer.time));
                aircraft::aircraft_lights(vehicle, index, city_lights, &mut lights);
            } else {
                car::car_lights(vehicle, index, city_lights, &mut lights);
            }
        }
        lights
    }
}
