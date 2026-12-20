//! The light a car throws on the scene near the camera (see `render::lights`): its headlights
//! ahead of it, its red tail lights behind it, a bus's lit destination sign, and its underglow on
//! the road under it. All cast shadows; their pools drawn on the road (`models::build_glow`)
//! stand in for them further away.

use super::models::BUS_DESTINATION_SIGN;
use crate::render::{Light, ANY_DISTANCE, LAMP_FALLOFF};
use crate::vehicle::VehicleKind;
use crate::vehicle::Vehicle;
use macroquad::math::Vec3;

/// The headlights, as one light between the two: this far ahead of the car's front (m), at the
/// height of the lamps (m, above the model's base), aimed this far down (radians), this colour
/// times this bright, reaching this far (m) in a cone of this half angle (radians).
const HEADLIGHT_AHEAD: f32 = 0.15;
const HEADLIGHT_HEIGHT: f32 = 0.79;
const HEADLIGHT_DIP: f32 = 0.07;
const HEADLIGHT_COLOR: [f32; 3] = [1.0, 0.95, 0.84];
const HEADLIGHT_BRIGHTNESS: f32 = 9.0;
const HEADLIGHT_RANGE: f32 = 36.0;
const HEADLIGHT_CONE: f32 = 0.5;
/// The tail lights, as one light between the two: this far behind the car's back (m), at the
/// height of the lamps, aimed this far down (radians), this colour times this bright, reaching
/// this far (m) in a cone of this half angle (radians).
const TAIL_LIGHT_BEHIND: f32 = 0.12;
const TAIL_LIGHT_DIP: f32 = 0.3;
const TAIL_LIGHT_COLOR: [f32; 3] = [1.0, 0.1, 0.25];
const TAIL_LIGHT_BRIGHTNESS: f32 = 1.2;
const TAIL_LIGHT_RANGE: f32 = 6.0;
const TAIL_LIGHT_CONE: f32 = 0.9;
/// A bus's destination sign: its light from this far ahead of the bus's front (m), at the
/// height of the sign's middle (m, above the model's base; see `models`), aimed this much down per
/// metre ahead, this bright, reaching this far (m) in a cone of this half angle (radians).
const BUS_SIGN_AHEAD: f32 = 0.25;
const BUS_SIGN_HEIGHT: f32 = 2.7;
const BUS_SIGN_DIP: f32 = 0.6;
const BUS_SIGN_BRIGHTNESS: f32 = 1.0;
const BUS_SIGN_RANGE: f32 = 7.0;
const BUS_SIGN_CONE: f32 = 1.1;
/// The underglow: a light inside the car, this high above the model's base (high enough for the
/// ground round the car to lie inside its cone; the car itself casts no shadow from it), shining
/// down, this bright (times the underglow's colour), reaching this far (m) in a cone of this half
/// angle (radians), falling off this steeply. By day it is dimmed to this share, like its pool
/// (see `scene.frag`).
const UNDERGLOW_HEIGHT: f32 = 0.9;
const UNDERGLOW_BRIGHTNESS: f32 = 9.0;
const UNDERGLOW_RANGE: f32 = 5.5;
const UNDERGLOW_CONE: f32 = 1.3;
const UNDERGLOW_FALLOFF: f32 = 1.5;
const UNDERGLOW_BY_DAY: f32 = 0.35;

/// What the lights of a car light lies within this distance of it, m: the headlights', plus half
/// the length of a bus.
pub const LIGHTS_REACH: f32 = HEADLIGHT_RANGE + 8.0;

/// Adds the lights of `car` (vehicle number `index`) to `lights`, the city's lights being on by
/// `city_lights` (0..1).
pub fn car_lights(car: &Vehicle, index: usize, city_lights: f32, lights: &mut Vec<Light>) {
    let transform = car.transform();
    if city_lights > 0.0 {
        let front = car.kind.spec().length * 0.5 + HEADLIGHT_AHEAD;
        lights.push(Light {
            position: transform.transform_point3(Vec3::new(front, HEADLIGHT_HEIGHT, 0.0)),
            color: HEADLIGHT_COLOR.map(|channel| channel * HEADLIGHT_BRIGHTNESS * city_lights),
            range: HEADLIGHT_RANGE,
            direction: transform.transform_vector3(Vec3::new(HEADLIGHT_DIP.cos(), -HEADLIGHT_DIP.sin(), 0.0)),
            cone: HEADLIGHT_CONE,
            falloff: LAMP_FALLOFF,
            owner: Some(index),
            indoor: false,
            reach: ANY_DISTANCE,
        });
        let back = -(car.kind.spec().length * 0.5 + TAIL_LIGHT_BEHIND);
        lights.push(Light {
            position: transform.transform_point3(Vec3::new(back, HEADLIGHT_HEIGHT, 0.0)),
            color: TAIL_LIGHT_COLOR.map(|channel| channel * TAIL_LIGHT_BRIGHTNESS * city_lights),
            range: TAIL_LIGHT_RANGE,
            direction: transform.transform_vector3(Vec3::new(-TAIL_LIGHT_DIP.cos(), -TAIL_LIGHT_DIP.sin(), 0.0)),
            cone: TAIL_LIGHT_CONE,
            falloff: LAMP_FALLOFF,
            owner: Some(index),
            indoor: false,
            reach: ANY_DISTANCE,
        });
        if car.kind == VehicleKind::Bus {
            let position = transform.transform_point3(Vec3::new(front - HEADLIGHT_AHEAD + BUS_SIGN_AHEAD, BUS_SIGN_HEIGHT, 0.0));
            let direction = transform.transform_vector3(Vec3::new(1.0, -BUS_SIGN_DIP, 0.0));
            let sign = Light::aimed(position, direction, BUS_DESTINATION_SIGN, BUS_SIGN_BRIGHTNESS * city_lights, BUS_SIGN_RANGE, BUS_SIGN_CONE);
            lights.push(Light { owner: Some(index), ..sign.nearby() });
        }
    }
    if car.glow.iter().any(|channel| *channel > 0.0) {
        let brightness = UNDERGLOW_BRIGHTNESS * (UNDERGLOW_BY_DAY + (1.0 - UNDERGLOW_BY_DAY) * city_lights);
        lights.push(Light {
            position: transform.transform_point3(Vec3::new(0.0, UNDERGLOW_HEIGHT, 0.0)),
            color: car.glow.map(|channel| channel * brightness),
            range: UNDERGLOW_RANGE,
            direction: transform.transform_vector3(Vec3::NEG_Y),
            cone: UNDERGLOW_CONE,
            falloff: UNDERGLOW_FALLOFF,
            owner: Some(index),
            indoor: false,
            reach: ANY_DISTANCE,
        });
    }
}
