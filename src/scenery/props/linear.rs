//! Features along OSM lines: walls, city walls and hedges, piers, and groynes.

use super::{METAL, WOOD};
use crate::render::{shade, to_3d, Light, MATERIAL_ADDITIVE, MATERIAL_POOL};
use crate::scenery::buildings::out_normal;
use crate::terrain::drawn_ground_below;
use crate::world::{perp, Chunks};
use macroquad::math::{Vec2, Vec3};

/// Segments shorter than this are skipped, m.
const MIN_SEGMENT_LENGTH: f32 = 0.05;

pub(super) struct WallStyle {
    /// height when the way has no height tag, m
    pub height: f32,
    pub half_thickness: f32,
    pub color: [u8; 3],
    /// battlements on top; such walls also stop vehicles
    pub battlements: bool,
}

pub(super) const CITY_WALL: WallStyle = WallStyle { height: 6.5, half_thickness: 0.75, color: [150, 78, 58], battlements: true };
pub(super) const GARDEN_WALL: WallStyle = WallStyle { height: 1.8, half_thickness: 0.18, color: [196, 182, 190], battlements: false };
pub(super) const HEDGE: WallStyle = WallStyle { height: 1.3, half_thickness: 0.45, color: [64, 120, 70], battlements: false };

/// Merlons on city walls: this wide and high, this far apart, starting this far from a
/// segment's start.
const MERLON_HALF_WIDTH: f32 = 0.35;
const MERLON_HEIGHT: f32 = 0.8;
const MERLON_SPACING: f32 = 1.6;
const MERLON_END_MARGIN: f32 = 0.4;

/// A wall, city wall or hedge of `height` along a polyline. City walls get battlements and
/// stop vehicles (their segments go into `walls`).
pub(super) fn wall_line(chunks: &mut Chunks, points: &[Vec2], height: f32, style: &WallStyle, walls: &mut Vec<(Vec2, Vec2)>) {
    let color = style.color;
    for pair in points.windows(2) {
        let (start, end) = (pair[0], pair[1]);
        let length = start.distance(end);
        if length < MIN_SEGMENT_LENGTH {
            continue;
        }
        let direction = (end - start) / length;
        let side = perp(direction) * style.half_thickness;
        let mesh = chunks.on_ground((start + end) * 0.5);
        let ring = [start - side, end - side, end + side, start + side];
        for index in 0..4 {
            let (corner, next) = (ring[index], ring[(index + 1) % 4]);
            let normal = out_normal(corner, next);
            mesh.quad([to_3d(corner, 0.0), to_3d(next, 0.0), to_3d(next, height), to_3d(corner, height)], shade(color, Vec3::new(-normal.x, 0.0, -normal.y)));
        }
        mesh.quad([to_3d(ring[0], height), to_3d(ring[1], height), to_3d(ring[2], height), to_3d(ring[3], height)], shade(color, Vec3::Y));
        if style.battlements {
            let mut distance = MERLON_END_MARGIN;
            while distance < length - MERLON_END_MARGIN {
                let merlon = start + direction * distance;
                mesh.cuboid(
                    Vec3::new(merlon.x - MERLON_HALF_WIDTH, height, merlon.y - MERLON_HALF_WIDTH),
                    Vec3::new(merlon.x + MERLON_HALF_WIDTH, height + MERLON_HEIGHT, merlon.y + MERLON_HALF_WIDTH),
                    color,
                    true,
                );
                distance += MERLON_SPACING;
            }
            walls.push((start, end));
        }
    }
}

/// The pier's deck: its height above the water, its thickness, and the railings on it.
const DECK_HEIGHT: f32 = 1.4;
const DECK_THICKNESS: f32 = 0.3;
const RAILING_HEIGHT: f32 = 1.0;
const RAILING_HALF_WIDTH: f32 = 0.04;
const RAILING_COLOR: [u8; 3] = [230, 226, 220];
/// Piles on both sides, this far apart, from this deep (or down to the bed under water) up to
/// the railing.
const PILE_SPACING: f32 = 4.0;
const PILE_FOOT: f32 = -1.0;
const PILE_HALF_WIDTH: f32 = 0.12;
const PILE_COLOR: [u8; 3] = [120, 92, 70];
/// A lamp on one side about this far apart, with a pool of light on the deck.
const LAMP_SPACING: f32 = 14.0;
const LAMP_POLE_HEIGHT: f32 = 3.6;
const LAMP_POLE_HALF_WIDTH: f32 = 0.06;
const LAMP_HEAD_HALF_WIDTH: f32 = 0.22;
const LAMP_HEAD_HEIGHT: f32 = 0.3;
const LAMP_COLOR: [u8; 3] = [255, 190, 120];
const LAMP_POOL_LIFT: f32 = 0.05;
const LAMP_POOL_HALF_LENGTH: f32 = 5.0;
/// The pool reaches this share of the way across the deck from its middle.
const LAMP_POOL_WIDTH_SHARE: f32 = 1.2;
/// The lamp's light on the deck: from just under its head, its colour times this bright,
/// reaching this far (m) in a cone of this half angle (radians).
const LAMP_BRIGHTNESS: f32 = 3.0;
const LAMP_RANGE: f32 = 14.0;
const LAMP_CONE: f32 = 1.2;
const LAMP_POOL_COLOR: [u8; 3] = [90, 60, 36];
const LAMP_HALO_HEIGHT: f32 = 0.1;
const LAMP_HALO_RADIUS: f32 = 1.0;
const LAMP_HALO_COLOR: [u8; 3] = [110, 76, 46];

/// A wooden pier of `width` along a polyline, on piles, with railings and lamps.
pub(super) fn pier(chunks: &mut Chunks, points: &[Vec2], width: f32) {
    let half_width = width * 0.5;
    let deck_bottom = DECK_HEIGHT - DECK_THICKNESS;
    let railing_top = DECK_HEIGHT + RAILING_HEIGHT;
    // distance along the pier since the last lamp (minus the current segment's start)
    let mut since_lamp = 0.0;
    for pair in points.windows(2) {
        let (start, end) = (pair[0], pair[1]);
        let length = start.distance(end);
        if length < MIN_SEGMENT_LENGTH {
            continue;
        }
        let direction = (end - start) / length;
        let side = perp(direction) * half_width;
        {
            let mesh = chunks.on_ground((start + end) * 0.5);
            mesh.quad([to_3d(start - side, DECK_HEIGHT), to_3d(end - side, DECK_HEIGHT), to_3d(end + side, DECK_HEIGHT), to_3d(start + side, DECK_HEIGHT)], shade(WOOD, Vec3::Y));
            mesh.quad([to_3d(start - side, deck_bottom), to_3d(end - side, deck_bottom), to_3d(end + side, deck_bottom), to_3d(start + side, deck_bottom)], shade(WOOD, -Vec3::Y));
            for sign in [-1.0f32, 1.0] {
                let edge = side * sign;
                mesh.quad([to_3d(start + edge, deck_bottom), to_3d(end + edge, deck_bottom), to_3d(end + edge, DECK_HEIGHT), to_3d(start + edge, DECK_HEIGHT)], WOOD);
                mesh.beam(to_3d(start + edge, railing_top), to_3d(end + edge, railing_top), RAILING_HALF_WIDTH, RAILING_COLOR);
            }
        }
        let mut distance = 0.0;
        while distance < length {
            let point = start + direction * distance;
            let mesh = chunks.on_ground(point);
            for sign in [-1.0f32, 1.0] {
                let pile = point + side * sign;
                let foot = drawn_ground_below(pile).min(PILE_FOOT);
                mesh.beam(to_3d(pile, foot), to_3d(pile, railing_top), PILE_HALF_WIDTH, PILE_COLOR);
            }
            if since_lamp + distance > LAMP_SPACING {
                since_lamp = -distance;
                let lamp = point + side;
                let lamp_top = DECK_HEIGHT + LAMP_POLE_HEIGHT;
                mesh.beam(to_3d(lamp, DECK_HEIGHT), to_3d(lamp, lamp_top), LAMP_POLE_HALF_WIDTH, METAL);
                let head_half_size = Vec3::new(LAMP_HEAD_HALF_WIDTH, 0.0, LAMP_HEAD_HALF_WIDTH);
                mesh.glow_box(to_3d(lamp, lamp_top) - head_half_size, to_3d(lamp, lamp_top + LAMP_HEAD_HEIGHT) + head_half_size, LAMP_COLOR);
                let glow = chunks.glow_on_ground(point);
                glow.glow_fan(
                    to_3d(point, DECK_HEIGHT + LAMP_POOL_LIFT),
                    Vec3::new(direction.x, 0.0, direction.y) * LAMP_POOL_HALF_LENGTH,
                    Vec3::new(side.x, 0.0, side.y) * LAMP_POOL_WIDTH_SHARE,
                    LAMP_POOL_COLOR,
                    MATERIAL_POOL,
                );
                glow.light(Light::downward(to_3d(lamp, lamp_top - LAMP_HEAD_HEIGHT), LAMP_COLOR, LAMP_BRIGHTNESS, LAMP_RANGE, LAMP_CONE));
                glow.glow_fan(to_3d(lamp, lamp_top + LAMP_HALO_HEIGHT), Vec3::X * LAMP_HALO_RADIUS, Vec3::Y * LAMP_HALO_RADIUS, LAMP_HALO_COLOR, MATERIAL_ADDITIVE);
            }
            distance += PILE_SPACING;
        }
        since_lamp += length;
    }
}

/// A groyne: a row of wooden posts this far apart, from this deep (or down to the bed under
/// water) to this high.
const GROYNE_POST_SPACING: f32 = 0.45;
const GROYNE_POST_RADIUS: f32 = 0.16;
const GROYNE_POST_FOOT: f32 = -0.5;
const GROYNE_POST_TOP: f32 = 0.9;
const GROYNE_POST_SIDES: usize = 6;
const GROYNE_COLOR: [u8; 3] = [110, 86, 70];

/// A groyne or breakwater along a polyline.
pub(super) fn groyne(chunks: &mut Chunks, points: &[Vec2]) {
    for pair in points.windows(2) {
        let (start, end) = (pair[0], pair[1]);
        let length = start.distance(end);
        let direction = (end - start).normalize_or_zero();
        let mut distance = 0.0;
        while distance < length {
            let post = start + direction * distance;
            let foot = drawn_ground_below(post).min(GROYNE_POST_FOOT);
            chunks.on_ground(post).frustum(post, GROYNE_POST_RADIUS, GROYNE_POST_RADIUS, foot, GROYNE_POST_TOP, GROYNE_POST_SIDES, 0.0, GROYNE_COLOR, None);
            distance += GROYNE_POST_SPACING;
        }
    }
}
