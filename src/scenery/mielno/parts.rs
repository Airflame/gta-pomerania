//! Small pieces shared by the resort's set pieces: LED strips, signs, the front of a footprint
//! and potted palms.

use super::GOLD;
use crate::geometry;
use crate::render::{shade, to_3d, Crown, Light, MeshBuilder, MATERIAL_GLOW};
use crate::scenery::buildings::out_normal;
use crate::scenery::lettering::lettering;
use crate::world::perp;
use macroquad::math::{Vec2, Vec3};
use std::f32::consts::TAU;

/// A random number (0..1) for `point`, one per `seed`.
pub(super) fn hash_at(point: Vec2, seed: u32) -> f32 {
    geometry::hash01(point.x, point.y, seed)
}

/// A vertical band on the line `start`-`end` from `bottom` to `top`, `offset` out along its
/// outward `normal`.
#[allow(clippy::too_many_arguments)]
pub(super) fn band(mesh: &mut MeshBuilder, start: Vec2, end: Vec2, normal: Vec2, offset: f32, bottom: f32, top: f32, color: [u8; 3]) {
    let (from, to) = (start + normal * offset, end + normal * offset);
    mesh.quad([to_3d(from, bottom), to_3d(to, bottom), to_3d(to, top), to_3d(from, top)], shade(color, Vec3::new(normal.x, 0.0, normal.y)));
}

/// An LED strip's light on what stands before it and under it: a light at least every this far
/// along it (m), this far out from it (m), aimed out and this much down per metre out, this bright,
/// reaching this far (m) in a cone of this half angle (radians).
const STRIP_LIGHT_SPACING: f32 = 10.0;
const STRIP_LIGHT_OUT: f32 = 0.4;
const STRIP_LIGHT_DIP: f32 = 1.0;
const STRIP_LIGHT_BRIGHTNESS: f32 = 1.6;
const STRIP_LIGHT_RANGE: f32 = 8.0;
const STRIP_LIGHT_CONE: f32 = 1.2;

/// A self-lit band (an LED strip) like `band`, its colour fading from `start_color` to
/// `end_color`, with its light.
#[allow(clippy::too_many_arguments)]
pub(super) fn led_strip(mesh: &mut MeshBuilder, start: Vec2, end: Vec2, normal: Vec2, offset: f32, bottom: f32, top: f32, start_color: [u8; 3], end_color: [u8; 3]) {
    let (from, to) = (start + normal * offset, end + normal * offset);
    mesh.quad_with_corner_colors(
        [to_3d(from, bottom), to_3d(to, bottom), to_3d(to, top), to_3d(from, top)],
        [start_color, end_color, end_color, start_color],
        MATERIAL_GLOW,
    );
    let aim = Vec3::new(normal.x, -STRIP_LIGHT_DIP, normal.y);
    let lights = (from.distance(to) / STRIP_LIGHT_SPACING).ceil().max(1.0) as usize;
    for light in 0..lights {
        let share = (light as f32 + 0.5) / lights as f32;
        let color = [0, 1, 2].map(|channel| (start_color[channel] as f32 + (end_color[channel] as f32 - start_color[channel] as f32) * share) as u8);
        let position = to_3d(from.lerp(to, share) + normal * STRIP_LIGHT_OUT, (bottom + top) * 0.5);
        mesh.light(Light::aimed(position, aim, color, STRIP_LIGHT_BRIGHTNESS, STRIP_LIGHT_RANGE, STRIP_LIGHT_CONE).nearby());
    }
}

/// Glowing letters facing `facing`, centred on `centre` at height `y`, fitted to `half_length`.
#[allow(clippy::too_many_arguments)]
pub(super) fn sign_text(mesh: &mut MeshBuilder, glow: &mut MeshBuilder, centre: Vec2, facing: Vec2, half_length: f32, y: f32, letter_height: f32, text: &str, color: [u8; 3]) {
    let across = perp(facing);
    lettering(mesh, glow, centre - across * half_length, centre + across * half_length, y, letter_height, text, color);
}

/// The longest edge of a ring that `accept`s, if longer than `best`, else `best`: (start, end, length).
pub(super) fn longest_edge(ring: &[Vec2], accept: impl Fn(Vec2, Vec2) -> bool, mut best: (Vec2, Vec2, f32)) -> (Vec2, Vec2, f32) {
    let count = ring.len();
    for index in 0..count {
        let (start, end) = (ring[index], ring[(index + 1) % count]);
        let length = start.distance(end);
        if length > best.2 && accept(start, end) {
            best = (start, end, length);
        }
    }
    best
}

/// The longest street-facing edge of a CCW ring, else the longest edge: (start, end, outward normal).
pub(super) fn front_edge(ring: &[Vec2], street: &dyn Fn(Vec2, Vec2) -> bool) -> (Vec2, Vec2, Vec2) {
    let mut best = longest_edge(ring, street, (ring[0], ring[1 % ring.len()], -1.0));
    if best.2 <= 0.0 {
        best = longest_edge(ring, |_, _| true, best);
    }
    (best.0, best.1, out_normal(best.0, best.1))
}

const PALM_TRUNK: [u8; 3] = [150, 116, 86];
const PALM_GREENS: [[u8; 3]; 3] = [[64, 150, 82], [50, 132, 90], [82, 160, 74]];

/// A small palm `height` tall in a gold pot standing on `y` (on roofs, by entrances); `seed`
/// (0..1) sets its lean and the turn of its fronds.
pub(super) fn potted_palm(mesh: &mut MeshBuilder, point: Vec2, y: f32, height: f32, seed: f32) {
    const POT_RADIUS: f32 = 0.42;
    const POT_TOP_RADIUS: f32 = 0.52;
    const POT_HEIGHT: f32 = 0.6;
    const POT_SIDES: usize = 8;
    /// The trunk rises from inside the pot, leaning out by a share of its height.
    const TRUNK_FOOT: f32 = 0.5;
    const LEAN_SHARE: f32 = 0.1;
    const TRUNK_HALF_WIDTH: f32 = 0.08;
    const TRUNK_WIDTH_SHARE: f32 = 0.015;
    const FRONDS: usize = 7;
    /// A frond reaches out a share of the height, arching up and drooping by shares of its length.
    const FROND_LENGTH_SHARE: f32 = 0.5;
    const FROND_ARCH: f32 = 0.12;
    const FROND_DROOP: f32 = 0.4;
    const FROND_HALF_WIDTH: f32 = 0.2;
    const FROND_TILT: f32 = 0.3;

    mesh.frustum(point, POT_RADIUS, POT_TOP_RADIUS, y, y + POT_HEIGHT, POT_SIDES, 0.0, GOLD, None);
    let lean_angle = seed * TAU;
    let top = to_3d(point + Vec2::new(lean_angle.cos(), lean_angle.sin()) * (height * LEAN_SHARE), y + height);
    mesh.beam(to_3d(point, y + TRUNK_FOOT), top, TRUNK_HALF_WIDTH + height * TRUNK_WIDTH_SHARE, PALM_TRUNK);
    let crown_first = mesh.vertices.len();
    for frond in 0..FRONDS {
        let angle = frond as f32 / FRONDS as f32 * TAU + seed * 5.0;
        let outwards = Vec3::new(angle.cos(), 0.0, angle.sin());
        let side = Vec3::new(-angle.sin(), 0.0, angle.cos());
        let length = height * FROND_LENGTH_SHARE;
        let middle = top + outwards * (length * 0.5) + Vec3::Y * (length * FROND_ARCH);
        let tip = top + outwards * length - Vec3::Y * (length * FROND_DROOP);
        let color = shade(PALM_GREENS[frond % PALM_GREENS.len()], Vec3::Y + outwards * FROND_TILT);
        mesh.triangle(top, middle + side * (length * FROND_HALF_WIDTH), tip, color);
        mesh.triangle(top, tip, middle - side * (length * FROND_HALF_WIDTH), color);
    }
    mesh.mark_leaves(crown_first, Crown::Palm, seed);
}
