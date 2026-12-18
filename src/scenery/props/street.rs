//! Street furniture: traffic lights, bus shelters and benches.

use super::{METAL, WOOD};
use crate::render::{shade, to_3d, Light, MeshBuilder, MATERIAL_ADDITIVE, MATERIAL_GLOW, MATERIAL_POOL};
use crate::world::{divide_color, perp};
use macroquad::math::{Vec2, Vec3};

const SIGNAL_POLE_HALF_WIDTH: f32 = 0.09;
const SIGNAL_POLE_HEIGHT: f32 = 5.4;
/// The arm reaches this far over the road, at this height.
const SIGNAL_ARM_LENGTH: f32 = 3.0;
const SIGNAL_ARM_HEIGHT: f32 = 5.3;
const SIGNAL_ARM_HALF_WIDTH: f32 = 0.07;
/// The head hangs from the arm's end down to this height.
const SIGNAL_HEAD_HALF_WIDTH: f32 = 0.22;
const SIGNAL_HEAD_BOTTOM: f32 = 4.2;
const SIGNAL_HEAD_COLOR: [u8; 3] = [30, 30, 36];
/// Red, amber and green, from the top lamp (at this height) down, this far apart, on the head's
/// face this far out.
const SIGNAL_LAMP_COLORS: [[u8; 3]; 3] = [[255, 30, 40], [255, 170, 20], [40, 255, 120]];
const SIGNAL_TOP_LAMP_HEIGHT: f32 = 5.05;
const SIGNAL_LAMP_SPACING: f32 = 0.33;
const SIGNAL_LAMP_FACE_OFFSET: f32 = 0.24;
const SIGNAL_LAMP_HALF_SIZE: f32 = 0.11;
/// Which lamp is on (fixed per junction): red below the first share, amber below the second,
/// green above.
const RED_SHARE: f32 = 0.45;
const AMBER_SHARE: f32 = 0.55;
/// Unlit lamps are the lit colour divided by this; the halo by the next.
const UNLIT_LAMP_DIVISOR: u8 = 6;
const LAMP_HALO_DIVISOR: u8 = 3;
const LAMP_HALO_RADIUS: f32 = 1.2;
/// The halo stands this share of the face offset in front of the lamp.
const LAMP_HALO_IN_FRONT: f32 = 0.3;
/// The lit colour on the road: this far in front of the head, this long and wide, this dim.
const ROAD_GLOW_DISTANCE: f32 = 6.0;
const ROAD_GLOW_HEIGHT: f32 = 0.45;
const ROAD_GLOW_HALF_LENGTH: f32 = 5.0;
const ROAD_GLOW_HALF_WIDTH: f32 = 3.0;
const ROAD_GLOW_DIVISOR: u8 = 8;
/// The lit signal's light on the road: aimed down by this much (per unit out), in its colour
/// times this bright, reaching this far (m) in a cone of this half angle (radians).
const SIGNAL_LIGHT_DIP: f32 = 0.3;
const SIGNAL_LIGHT_BRIGHTNESS: f32 = 1.5;
const SIGNAL_LIGHT_RANGE: f32 = 12.0;
const SIGNAL_LIGHT_CONE: f32 = 0.8;

/// A traffic light on a pole at `pole`, its arm reaching `toward` the road, the lamps facing the
/// traffic coming along `direction`; `variant` (0..1) picks the lit lamp.
pub(super) fn traffic_light(mesh: &mut MeshBuilder, glow: &mut MeshBuilder, pole: Vec2, toward: Vec2, direction: Vec2, variant: f32) {
    let pole_half_size = Vec3::new(SIGNAL_POLE_HALF_WIDTH, 0.0, SIGNAL_POLE_HALF_WIDTH);
    mesh.cuboid(to_3d(pole, 0.0) - pole_half_size, to_3d(pole, SIGNAL_POLE_HEIGHT) + pole_half_size, METAL, true);
    let head = pole + toward * SIGNAL_ARM_LENGTH;
    mesh.beam(to_3d(pole, SIGNAL_ARM_HEIGHT), to_3d(head, SIGNAL_ARM_HEIGHT), SIGNAL_ARM_HALF_WIDTH, METAL);
    let head_half_size = Vec3::new(SIGNAL_HEAD_HALF_WIDTH, 0.0, SIGNAL_HEAD_HALF_WIDTH);
    mesh.cuboid(to_3d(head, SIGNAL_HEAD_BOTTOM) - head_half_size, to_3d(head, SIGNAL_ARM_HEIGHT) + head_half_size, SIGNAL_HEAD_COLOR, false);
    let lit_lamp = if variant < RED_SHARE {
        0
    } else if variant < AMBER_SHARE {
        1
    } else {
        2
    };
    let face = Vec3::new(-direction.x, 0.0, -direction.y) * SIGNAL_LAMP_FACE_OFFSET;
    let across = Vec3::new(direction.y, 0.0, -direction.x);
    for (index, color) in SIGNAL_LAMP_COLORS.iter().enumerate() {
        let y = SIGNAL_TOP_LAMP_HEIGHT - index as f32 * SIGNAL_LAMP_SPACING;
        let lamp = to_3d(head, y) + face;
        let lit = index == lit_lamp;
        let lamp_color = if lit { *color } else { divide_color(*color, UNLIT_LAMP_DIVISOR) };
        mesh.glow_box(lamp - Vec3::splat(SIGNAL_LAMP_HALF_SIZE), lamp + Vec3::splat(SIGNAL_LAMP_HALF_SIZE), lamp_color);
        if lit {
            glow.glow_fan(lamp + face * LAMP_HALO_IN_FRONT, across * LAMP_HALO_RADIUS, Vec3::Y * LAMP_HALO_RADIUS, divide_color(*color, LAMP_HALO_DIVISOR), MATERIAL_ADDITIVE);
            glow.glow_fan(
                to_3d(head - direction * ROAD_GLOW_DISTANCE, ROAD_GLOW_HEIGHT),
                Vec3::new(direction.x, 0.0, direction.y) * ROAD_GLOW_HALF_LENGTH,
                across * ROAD_GLOW_HALF_WIDTH,
                divide_color(*color, ROAD_GLOW_DIVISOR),
                MATERIAL_POOL,
            );
            let toward_road = Vec3::new(-direction.x, -SIGNAL_LIGHT_DIP, -direction.y);
            glow.light(Light::aimed(lamp + face * LAMP_HALO_IN_FRONT, toward_road, *color, SIGNAL_LIGHT_BRIGHTNESS, SIGNAL_LIGHT_RANGE, SIGNAL_LIGHT_CONE));
        }
    }
}

const SHELTER_HALF_LENGTH: f32 = 2.0;
const SHELTER_DEPTH: f32 = 1.4;
/// Corner posts from their foot to the roof's back edge.
const SHELTER_POST_FOOT: f32 = 0.3;
const SHELTER_POST_HALF_WIDTH: f32 = 0.05;
const SHELTER_GLASS_BOTTOM: f32 = 0.5;
const SHELTER_GLASS_TOP: f32 = 2.4;
const SHELTER_GLASS_COLOR: [u8; 3] = [70, 110, 140];
/// The roof slopes up from the back to the front, overhanging the ends and the front.
const SHELTER_ROOF_BACK_HEIGHT: f32 = 2.6;
const SHELTER_ROOF_FRONT_HEIGHT: f32 = 2.7;
const SHELTER_ROOF_END_OVERHANG: f32 = 0.2;
const SHELTER_ROOF_FRONT_OVERHANG: f32 = 0.3;
const SHELTER_ROOF_COLOR: [u8; 3] = [200, 200, 212];
/// The neon strip along the roof's front edge, cyan or magenta.
const SHELTER_NEON_BOTTOM: f32 = 2.55;
const SHELTER_NEON_TOP: f32 = 2.72;
const SHELTER_NEON_COLORS: [[u8; 3]; 2] = [[40, 220, 255], [255, 50, 170]];
/// The bench inside: this far in front of the back wall, this long, deep and high.
const SHELTER_BENCH_OFF_BACK: f32 = 0.35;
const SHELTER_BENCH_HALF_LENGTH: f32 = 1.5;
const SHELTER_BENCH_DEPTH: f32 = 0.4;
const SHELTER_BENCH_HEIGHT: f32 = 0.75;
/// The lit advertising panel at one end, pink or blue, and its glow (this dim).
const AD_PANEL_END_GAP: f32 = 0.05;
const AD_PANEL_HALF_WIDTH: f32 = 0.6;
const AD_PANEL_BOTTOM: f32 = 0.5;
const AD_PANEL_TOP: f32 = 2.3;
const AD_PANEL_COLORS: [[u8; 3]; 2] = [[255, 120, 200], [120, 220, 255]];
const AD_GLOW_OUT: f32 = 0.1;
const AD_GLOW_HEIGHT: f32 = 1.4;
const AD_GLOW_RADIUS: f32 = 1.6;
const AD_GLOW_DIVISOR: u8 = 4;
/// The panel's light, out from its face: in its colour times this bright, reaching this far (m)
/// in a cone of this half angle (radians).
const AD_LIGHT_BRIGHTNESS: f32 = 1.2;
const AD_LIGHT_RANGE: f32 = 6.0;
const AD_LIGHT_CONE: f32 = 1.2;
/// The bus stop sign, on a post this far past the shelter's front corner.
const STOP_SIGN_PAST_END: f32 = 1.0;
const STOP_SIGN_POST_TOP: f32 = 2.8;
const STOP_SIGN_POST_HALF_WIDTH: f32 = 0.04;
const STOP_SIGN_BOTTOM: f32 = 2.5;
const STOP_SIGN_TOP: f32 = 2.95;
const STOP_SIGN_HALF_WIDTH: f32 = 0.25;
const STOP_SIGN_COLOR: [u8; 3] = [250, 210, 60];

/// A bus shelter at `position` along `direction`, its back wall towards `out` (away from the
/// road); `variant` (0..1) picks its colours.
pub(crate) fn bus_shelter(mesh: &mut MeshBuilder, glow: &mut MeshBuilder, position: Vec2, direction: Vec2, out: Vec2, variant: f32) {
    let half_length = SHELTER_HALF_LENGTH;
    let back = position + out * (SHELTER_DEPTH * 0.5);
    let front = position - out * (SHELTER_DEPTH * 0.5);
    for end in [-1.0f32, 1.0] {
        for side in [back, front] {
            let post = side + direction * (half_length * end);
            mesh.beam(to_3d(post, SHELTER_POST_FOOT), to_3d(post, SHELTER_ROOF_BACK_HEIGHT), SHELTER_POST_HALF_WIDTH, METAL);
        }
    }
    // tinted glass back wall
    mesh.quad(
        [
            to_3d(back - direction * half_length, SHELTER_GLASS_BOTTOM),
            to_3d(back + direction * half_length, SHELTER_GLASS_BOTTOM),
            to_3d(back + direction * half_length, SHELTER_GLASS_TOP),
            to_3d(back - direction * half_length, SHELTER_GLASS_TOP),
        ],
        SHELTER_GLASS_COLOR,
    );
    // roof with a neon edge
    let roof_half_length = half_length + SHELTER_ROOF_END_OVERHANG;
    let roof_front = front - out * SHELTER_ROOF_FRONT_OVERHANG;
    let roof = [
        to_3d(back - direction * roof_half_length, SHELTER_ROOF_BACK_HEIGHT),
        to_3d(back + direction * roof_half_length, SHELTER_ROOF_BACK_HEIGHT),
        to_3d(front + direction * roof_half_length - out * SHELTER_ROOF_FRONT_OVERHANG, SHELTER_ROOF_FRONT_HEIGHT),
        to_3d(front - direction * roof_half_length - out * SHELTER_ROOF_FRONT_OVERHANG, SHELTER_ROOF_FRONT_HEIGHT),
    ];
    mesh.quad(roof, shade(SHELTER_ROOF_COLOR, Vec3::Y));
    let neon = if variant < 0.5 { SHELTER_NEON_COLORS[0] } else { SHELTER_NEON_COLORS[1] };
    mesh.quad_with_corner_colors(
        [
            to_3d(roof_front - direction * roof_half_length, SHELTER_NEON_BOTTOM),
            to_3d(roof_front + direction * roof_half_length, SHELTER_NEON_BOTTOM),
            to_3d(roof_front + direction * roof_half_length, SHELTER_NEON_TOP),
            to_3d(roof_front - direction * roof_half_length, SHELTER_NEON_TOP),
        ],
        [neon; 4],
        MATERIAL_GLOW,
    );
    // bench inside
    let bench = back - out * SHELTER_BENCH_OFF_BACK;
    mesh.quad(
        [
            to_3d(bench - direction * SHELTER_BENCH_HALF_LENGTH, SHELTER_BENCH_HEIGHT),
            to_3d(bench + direction * SHELTER_BENCH_HALF_LENGTH, SHELTER_BENCH_HEIGHT),
            to_3d(bench + direction * SHELTER_BENCH_HALF_LENGTH - out * SHELTER_BENCH_DEPTH, SHELTER_BENCH_HEIGHT),
            to_3d(bench - direction * SHELTER_BENCH_HALF_LENGTH - out * SHELTER_BENCH_DEPTH, SHELTER_BENCH_HEIGHT),
        ],
        WOOD,
    );
    // lit advertising panel at one end
    let panel = position + direction * (half_length + AD_PANEL_END_GAP);
    let advert = if variant < 0.5 { AD_PANEL_COLORS[0] } else { AD_PANEL_COLORS[1] };
    mesh.quad_with_corner_colors(
        [
            to_3d(panel - out * AD_PANEL_HALF_WIDTH, AD_PANEL_BOTTOM),
            to_3d(panel + out * AD_PANEL_HALF_WIDTH, AD_PANEL_BOTTOM),
            to_3d(panel + out * AD_PANEL_HALF_WIDTH, AD_PANEL_TOP),
            to_3d(panel - out * AD_PANEL_HALF_WIDTH, AD_PANEL_TOP),
        ],
        [advert; 4],
        MATERIAL_GLOW,
    );
    glow.glow_fan(
        to_3d(panel + direction * AD_GLOW_OUT, AD_GLOW_HEIGHT),
        Vec3::new(out.x, 0.0, out.y) * AD_GLOW_RADIUS,
        Vec3::Y * AD_GLOW_RADIUS,
        divide_color(advert, AD_GLOW_DIVISOR),
        MATERIAL_POOL,
    );
    let ahead = Vec3::new(direction.x, 0.0, direction.y);
    glow.light(Light::aimed(to_3d(panel + direction * AD_GLOW_OUT, AD_GLOW_HEIGHT), ahead, advert, AD_LIGHT_BRIGHTNESS, AD_LIGHT_RANGE, AD_LIGHT_CONE));
    // bus stop sign
    let sign = front + direction * (half_length + STOP_SIGN_PAST_END);
    mesh.beam(to_3d(sign, SHELTER_POST_FOOT), to_3d(sign, STOP_SIGN_POST_TOP), STOP_SIGN_POST_HALF_WIDTH, METAL);
    let sign_half_size = Vec3::new(STOP_SIGN_HALF_WIDTH, 0.0, STOP_SIGN_HALF_WIDTH);
    mesh.glow_box(to_3d(sign, STOP_SIGN_BOTTOM) - sign_half_size, to_3d(sign, STOP_SIGN_TOP) + sign_half_size, STOP_SIGN_COLOR);
}

const BENCH_HALF_LENGTH: f32 = 0.9;
const BENCH_SEAT_HEIGHT: f32 = 0.45;
const BENCH_SEAT_DEPTH: f32 = 0.45;
/// The backrest leans back to this far behind the seat's front, up to this height; its shading
/// normal tilts up this much.
const BENCH_BACKREST_LEAN: f32 = 0.5;
const BENCH_BACKREST_TOP: f32 = 0.95;
const BENCH_BACKREST_TILT: f32 = 0.4;
const BENCH_LEG_OFFSET: f32 = 0.8;
const BENCH_LEG_HALF_WIDTH: f32 = 0.04;

/// A park bench at `point`, turned by `angle` (radians).
pub(super) fn bench(mesh: &mut MeshBuilder, point: Vec2, angle: f32) {
    let direction = Vec2::new(angle.cos(), angle.sin());
    let back = perp(direction);
    let (start, end) = (point - direction * BENCH_HALF_LENGTH, point + direction * BENCH_HALF_LENGTH);
    let seat = [
        to_3d(start, BENCH_SEAT_HEIGHT),
        to_3d(end, BENCH_SEAT_HEIGHT),
        to_3d(end + back * BENCH_SEAT_DEPTH, BENCH_SEAT_HEIGHT),
        to_3d(start + back * BENCH_SEAT_DEPTH, BENCH_SEAT_HEIGHT),
    ];
    mesh.quad(seat, shade(WOOD, Vec3::Y));
    mesh.quad(
        [
            to_3d(start + back * BENCH_SEAT_DEPTH, BENCH_SEAT_HEIGHT),
            to_3d(end + back * BENCH_SEAT_DEPTH, BENCH_SEAT_HEIGHT),
            to_3d(end + back * BENCH_BACKREST_LEAN, BENCH_BACKREST_TOP),
            to_3d(start + back * BENCH_BACKREST_LEAN, BENCH_BACKREST_TOP),
        ],
        shade(WOOD, Vec3::new(-back.x, BENCH_BACKREST_TILT, -back.y)),
    );
    for offset in [-BENCH_LEG_OFFSET, BENCH_LEG_OFFSET] {
        mesh.beam(to_3d(point + direction * offset, 0.0), to_3d(point + direction * offset, BENCH_SEAT_HEIGHT), BENCH_LEG_HALF_WIDTH, METAL);
    }
}
