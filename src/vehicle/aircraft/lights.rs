//! The light an aircraft's lamps throw on the scene near the camera (see `render::lights`): the
//! navigation lights of a plane and a jet, a plane's landing light, a jet's hot nozzles, and a
//! saucer's rim lights and the light on its antenna. (A saucer's tractor beam is
//! `models::beam_light`.)

use super::models::{rim_light, PORT_LIGHT, RIM_LIGHTS, STARBOARD_LIGHT, TAIL_LIGHT};
use crate::render::Light;
use crate::vehicle::{Vehicle, VehicleKind};
use macroquad::math::Vec3;

/// A navigation light: this bright, reaching this far (m) in a cone of this half angle (radians).
const NAVIGATION_BRIGHTNESS: f32 = 1.5;
const NAVIGATION_RANGE: f32 = 6.0;
const NAVIGATION_CONE: f32 = 1.3;
/// A plane's landing light: this colour times this bright, reaching this far (m) in a cone of
/// this half angle (radians), aimed this much down per metre ahead.
const LANDING_LIGHT_COLOR: [u8; 3] = [255, 248, 220];
const LANDING_LIGHT_BRIGHTNESS: f32 = 8.0;
const LANDING_LIGHT_RANGE: f32 = 60.0;
const LANDING_LIGHT_CONE: f32 = 0.3;
const LANDING_LIGHT_DIP: f32 = 0.12;
/// A jet's hot nozzles, as one light behind them: this colour times this bright, reaching this
/// far (m) in a cone of this half angle (radians).
const NOZZLE_COLOR: [u8; 3] = [255, 120, 60];
const NOZZLE_BRIGHTNESS: f32 = 1.5;
const NOZZLE_RANGE: f32 = 7.0;
const NOZZLE_CONE: f32 = 1.2;
/// Every this many of a saucer's rim lights throws light, from this far out from the lamp (m),
/// out from the rim and this much down per metre out, this bright, reaching this far (m) in a cone of this half angle (radians); its
/// antenna light shines down on its dome.
const RIM_LIGHT_EVERY: usize = 2;
const RIM_LIGHT_OUT: f32 = 0.2;
const RIM_LIGHT_DIP: f32 = 0.5;
const RIM_LIGHT_BRIGHTNESS: f32 = 1.5;
const RIM_LIGHT_RANGE: f32 = 8.0;
const RIM_LIGHT_CONE: f32 = 1.1;
const ANTENNA_LIGHT_COLOR: [u8; 3] = [255, 60, 180];
const ANTENNA_LIGHT_BRIGHTNESS: f32 = 1.0;
const ANTENNA_LIGHT_RANGE: f32 = 5.0;
const ANTENNA_LIGHT_CONE: f32 = 1.3;

/// The lamps of a kind of aircraft (model space, from the lamps' boxes in `models`): where each
/// shines from, which way, its colour, brightness, range (m) and half cone (radians).
fn lamps(kind: VehicleKind) -> Vec<(Vec3, Vec3, [u8; 3], f32, f32, f32)> {
    let navigation = |position: Vec3, direction: Vec3, color: [u8; 3]| (position, direction, color, NAVIGATION_BRIGHTNESS, NAVIGATION_RANGE, NAVIGATION_CONE);
    match kind {
        VehicleKind::Plane => vec![
            navigation(Vec3::new(0.35, 2.69, -5.5), Vec3::NEG_Z, PORT_LIGHT),
            navigation(Vec3::new(0.35, 2.69, 5.5), Vec3::Z, STARBOARD_LIGHT),
            navigation(Vec3::new(-4.9, 3.25, 0.0), Vec3::NEG_X, TAIL_LIGHT),
            (Vec3::new(1.4, 2.69, -2.05), Vec3::new(1.0, -LANDING_LIGHT_DIP, 0.0), LANDING_LIGHT_COLOR, LANDING_LIGHT_BRIGHTNESS, LANDING_LIGHT_RANGE, LANDING_LIGHT_CONE),
        ],
        VehicleKind::Jet => vec![
            navigation(Vec3::new(-4.25, 1.36, -5.0), Vec3::NEG_Z, PORT_LIGHT),
            navigation(Vec3::new(-4.25, 1.36, 5.0), Vec3::Z, STARBOARD_LIGHT),
            navigation(Vec3::new(-5.2, 2.21, 0.0), Vec3::NEG_X, TAIL_LIGHT),
            (Vec3::new(-6.3, 1.4, 0.0), Vec3::NEG_X, NOZZLE_COLOR, NOZZLE_BRIGHTNESS, NOZZLE_RANGE, NOZZLE_CONE),
        ],
        VehicleKind::Saucer => {
            let mut lamps: Vec<_> = (0..RIM_LIGHTS)
                .step_by(RIM_LIGHT_EVERY)
                .map(|index| {
                    let (centre, color) = rim_light(index);
                    let out = Vec3::new(centre.x, 0.0, centre.z).normalize_or_zero();
                    (centre + out * RIM_LIGHT_OUT, out + Vec3::NEG_Y * RIM_LIGHT_DIP, color, RIM_LIGHT_BRIGHTNESS, RIM_LIGHT_RANGE, RIM_LIGHT_CONE)
                })
                .collect();
            lamps.push((Vec3::new(0.0, 4.3, 0.0), Vec3::NEG_Y, ANTENNA_LIGHT_COLOR, ANTENNA_LIGHT_BRIGHTNESS, ANTENNA_LIGHT_RANGE, ANTENNA_LIGHT_CONE));
            lamps
        }
        _ => Vec::new(),
    }
}

/// Adds the lights of the lamps of `aircraft` (vehicle number `index`) to `lights`, the city's
/// lights being on by `city_lights` (0..1: the lamps' light shows only at night).
pub fn aircraft_lights(aircraft: &Vehicle, index: usize, city_lights: f32, lights: &mut Vec<Light>) {
    if city_lights <= 0.0 {
        return;
    }
    let transform = aircraft.body_transform();
    for (position, direction, color, brightness, range, cone) in lamps(aircraft.kind) {
        let lamp = Light::aimed(transform.transform_point3(position), transform.transform_vector3(direction), color, brightness * city_lights, range, cone);
        lights.push(Light { owner: Some(index), ..lamp.nearby() });
    }
}
