//! Władysław Hasior's "Płomienne ptaki" (Flaming Birds), 1982.

use crate::render::{shade, to_3d, Light, MeshBuilder, MATERIAL_POOL};
use crate::world::perp;
use macroquad::math::{Vec2, Vec3};
use std::f32::consts::TAU;

const CART_RED: [u8; 3] = [212, 40, 60];
const BIRD_BLUE: [u8; 3] = [56, 140, 236];
/// Twelve carts this far apart.
const CARTS: i32 = 12;
const CART_SPACING: f32 = 5.5;
/// Spoked wheels of this radius, this far either side of the middle, with this many segments
/// (a spoke at every other one).
const WHEEL_RADIUS: f32 = 0.85;
const WHEEL_OFFSET: f32 = 0.7;
const WHEEL_SEGMENTS: i32 = 12;
const RIM_HALF_WIDTH: f32 = 0.05;
const SPOKE_HALF_WIDTH: f32 = 0.025;
const AXLE_HALF_WIDTH: f32 = 0.05;
/// The drawbar runs down to the ground this far ahead.
const DRAWBAR_REACH: f32 = 2.4;
const DRAWBAR_FOOT: f32 = 0.15;
const DRAWBAR_HALF_WIDTH: f32 = 0.06;
/// The bird's body, from its tail (up and back from the hub) to its head (up and forward), on a
/// post from the hub; its wings swept back; its tail fin.
const TAIL_UP: f32 = 0.9;
const TAIL_BACK: f32 = 0.9;
const HEAD_UP: f32 = 1.3;
const HEAD_FORWARD: f32 = 1.3;
const POST_FORWARD: f32 = 0.6;
const POST_HALF_WIDTH: f32 = 0.05;
const BODY_HALF_WIDTH: f32 = 0.16;
const WING_ROOT_BACK: f32 = 0.6;
const WING_ROOT_FORWARD: f32 = 0.5;
const WING_SPAN: f32 = 1.5;
const WING_TIP_UP: f32 = 0.5;
const WING_TIP_BACK: f32 = 0.6;
const TAIL_FIN_BACK: f32 = 0.6;
const TAIL_FIN_UP: f32 = 0.4;
const TAIL_FIN_LOWER_BACK: f32 = 0.5;
const TAIL_FIN_DOWN: f32 = 0.1;
/// A cyan uplight for the neon night.
const UPLIGHT_HEIGHT: f32 = 0.2;
const UPLIGHT_RADIUS: f32 = 2.0;
const UPLIGHT_COLOR: [u8; 3] = [10, 50, 70];
/// The uplight itself stands this far in front of the cart (m) and shines at the bird in its
/// hue times this bright, reaching this far (m) in a cone of this half angle (radians).
const UPLIGHT_OUT: f32 = 1.6;
const UPLIGHT_BRIGHTNESS: f32 = 2.0;
const UPLIGHT_RANGE: f32 = 7.0;
const UPLIGHT_CONE: f32 = 0.7;

/// Władysław Hasior's "Płomienne ptaki" (Flaming Birds): a row of blue birds on red two-wheeled
/// carts on top of the embankment south of the main building, unveiled in 1982 with the
/// inscription "Tym, którzy walczyli o polskość i wolność Pomorza". Centred on its OSM node.
pub fn hasior_birds(mesh: &mut MeshBuilder, glow: &mut MeshBuilder, centre: Vec2) {
    // in photographs the row runs along the top of the slope, north-west to south-east
    let row = Vec2::new(1.0, 0.8).normalize();
    let first = centre - row * (CART_SPACING * ((CARTS - 1) as f32 * 0.5));
    // the carts point down the slope
    let forward = perp(row);
    let forward_3d = Vec3::new(forward.x, 0.0, forward.y);
    let axle = Vec3::new(row.x, 0.0, row.y);
    for cart in 0..CARTS {
        let position = first + row * (cart as f32 * CART_SPACING);
        let hub = to_3d(position, WHEEL_RADIUS);
        // two spoked wheels
        for offset in [-WHEEL_OFFSET, WHEEL_OFFSET] {
            let wheel = hub + axle * offset;
            for segment in 0..WHEEL_SEGMENTS {
                let (start_angle, end_angle) = (segment as f32 / WHEEL_SEGMENTS as f32 * TAU, (segment + 1) as f32 / WHEEL_SEGMENTS as f32 * TAU);
                let rim_start = wheel + (forward_3d * start_angle.cos() + Vec3::Y * start_angle.sin()) * WHEEL_RADIUS;
                let rim_end = wheel + (forward_3d * end_angle.cos() + Vec3::Y * end_angle.sin()) * WHEEL_RADIUS;
                mesh.beam(rim_start, rim_end, RIM_HALF_WIDTH, CART_RED);
                if segment % 2 == 0 {
                    mesh.beam(wheel, rim_start, SPOKE_HALF_WIDTH, CART_RED);
                }
            }
        }
        mesh.beam(hub - axle * WHEEL_OFFSET, hub + axle * WHEEL_OFFSET, AXLE_HALF_WIDTH, CART_RED);
        // drawbar down to the ground
        mesh.beam(hub, to_3d(position + forward * DRAWBAR_REACH, DRAWBAR_FOOT), DRAWBAR_HALF_WIDTH, CART_RED);
        // the bird: a body and two swept wings
        let tail = hub + Vec3::Y * TAIL_UP - forward_3d * TAIL_BACK;
        let head = hub + Vec3::Y * HEAD_UP + forward_3d * HEAD_FORWARD;
        mesh.beam(hub, tail + forward_3d * POST_FORWARD, POST_HALF_WIDTH, CART_RED);
        mesh.beam(tail, head, BODY_HALF_WIDTH, BIRD_BLUE);
        let wing_root = (tail + head) * 0.5;
        for sign in [-1.0f32, 1.0] {
            let tip = wing_root + axle * (WING_SPAN * sign) + Vec3::Y * WING_TIP_UP - forward_3d * WING_TIP_BACK;
            mesh.triangle(wing_root - forward_3d * WING_ROOT_BACK, wing_root + forward_3d * WING_ROOT_FORWARD, tip, shade(BIRD_BLUE, Vec3::Y));
        }
        mesh.triangle(tail, tail - forward_3d * TAIL_FIN_BACK + Vec3::Y * TAIL_FIN_UP, tail - forward_3d * TAIL_FIN_LOWER_BACK - Vec3::Y * TAIL_FIN_DOWN, BIRD_BLUE);
        glow.glow_fan(to_3d(position, UPLIGHT_HEIGHT), axle * UPLIGHT_RADIUS, forward_3d * UPLIGHT_RADIUS, UPLIGHT_COLOR, MATERIAL_POOL);
        let lamp = to_3d(position, UPLIGHT_HEIGHT) + forward_3d * UPLIGHT_OUT;
        glow.light(Light::aimed(lamp, wing_root - lamp, UPLIGHT_COLOR, UPLIGHT_BRIGHTNESS, UPLIGHT_RANGE, UPLIGHT_CONE));
    }
}
