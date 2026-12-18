//! Street lamps along the roads: pole, arm, neon head, a halo and a pool of light on the asphalt.

use super::chunks::Chunks;
use super::elevation::Profile;
use super::polyline::{perp, polyline_length, position_at, PolylinePosition};
use super::style::scale_color;
use crate::geometry;
use crate::render::{to_3d, Light, MATERIAL_ADDITIVE, MATERIAL_POOL};
use crate::scenery::mielno;
use macroquad::math::{Vec2, Vec3};

/// Lamp colours, each for hashes below its limit: mostly sodium orange, some pink, cyan, violet.
const LAMP_COLORS: [(f32, [u8; 3]); 4] = [(0.42, [255, 168, 80]), (0.66, [255, 60, 170]), (0.86, [60, 215, 255]), (1.0, [180, 90, 255])];
const POLE_COLOR: [u8; 3] = [44, 38, 58];
const POLE_HEIGHT: f32 = 7.2;
const POLE_HALF_WIDTH: f32 = 0.11;
/// The pole stands this far outside the road's edge, and the head reaches this far over it.
const POLE_OUTSIDE_EDGE: f32 = 0.7;
const HEAD_OVER_ROAD: f32 = 1.1;
/// The arm from the pole to the head: half its width and its thickness.
const ARM_HALF_WIDTH: f32 = 0.07;
const ARM_THICKNESS: f32 = 0.12;
/// The glowing head: half its size across, and its bottom and top below the pole's top.
const HEAD_HALF_SIZE: f32 = 0.35;
const HEAD_BOTTOM_BELOW_TOP: f32 = 0.28;
const HEAD_TOP_BELOW_TOP: f32 = 0.08;
/// The halo round the head: its centre below the pole's top, its radius, and its brightness.
const HALO_BELOW_TOP: f32 = 0.25;
const HALO_RADIUS: f32 = 1.5;
const HALO_BRIGHTNESS: f32 = 0.55;
/// The pool of light on the road: its centre (as a share of the half width from the centre
/// line), its half length along the road, its half width across (a share of the road's half
/// width plus a margin, at most a maximum), its brightness and its height above the road.
const POOL_CENTRE_SHARE: f32 = 0.35;
const POOL_HALF_LENGTH: f32 = 9.0;
const POOL_WIDTH_SHARE: f32 = 0.95;
const POOL_WIDTH_MARGIN: f32 = 0.8;
const POOL_MAX_HALF_WIDTH: f32 = 7.0;
const POOL_BRIGHTNESS: f32 = 0.42;
const POOL_LIFT: f32 = 0.07;
/// The light of a lamp: its colour times this, reaching this far (m), in a cone of this half
/// angle (radians), from this far under the bottom of its head (m).
const LIGHT_BRIGHTNESS: f32 = 5.0;
const LIGHT_RANGE: f32 = 26.0;
const LIGHT_CONE: f32 = 1.15;
const LIGHT_BELOW_HEAD: f32 = 0.05;
/// Lamps stop this far before the end of the road, m.
const END_MARGIN: f32 = 3.0;
/// Roads shorter than this share of the spacing get no lamps.
const MIN_LENGTH_SHARE: f32 = 0.6;
/// Mielno's lamps stand closer together, by this factor.
const RESORT_SPACING_FACTOR: f32 = 0.7;
/// The pole's foot is sunk this far into the pavement.
const POLE_SINK: f32 = 0.1;

/// Street lamps along a road of half width `half_width` (its surface `lift` above the profile),
/// `spacing` metres apart, on alternating sides with `both_sides`. Mielno gets gold double-globe
/// lamps, closer together.
#[allow(clippy::too_many_arguments)]
pub(super) fn street_lamps(chunks: &mut Chunks, points: &[Vec2], profile: &Profile, half_width: f32, lift: f32, spacing: f32, both_sides: bool) {
    let total = polyline_length(points);
    if total < spacing * MIN_LENGTH_SHARE {
        return;
    }
    let resort = mielno::in_resort(points[points.len() / 2]);
    let spacing = if resort { spacing * RESORT_SPACING_FACTOR } else { spacing };
    let color_hash = geometry::hash01(points[0].x, points[0].y, 21);
    let color = LAMP_COLORS.iter().find(|(limit, _)| color_hash < *limit).map_or(LAMP_COLORS[3].1, |(_, color)| *color);
    let mut distance = spacing * 0.5;
    let mut lamp_index = 0;
    while distance < total - END_MARGIN {
        let PolylinePosition { point, direction, segment, fraction } = position_at(points, distance);
        let side = if both_sides && lamp_index % 2 == 1 { -1.0 } else { 1.0 };
        let outwards = perp(direction) * side;
        let foot = point + outwards * (half_width + POLE_OUTSIDE_EDGE);
        let head = point + outwards * (half_width - HEAD_OVER_ROAD);
        if resort {
            mielno::lamp(chunks, foot, head, point, direction, outwards, half_width, lift);
            distance += spacing;
            lamp_index += 1;
            continue;
        }
        let foot_height = profile.height_at(points, segment, fraction, foot) + lift - POLE_SINK;
        {
            let mesh = chunks.lifted(foot, foot_height);
            let pole_half_size = Vec3::new(POLE_HALF_WIDTH, 0.0, POLE_HALF_WIDTH);
            mesh.cuboid(to_3d(foot, 0.0) - pole_half_size, to_3d(foot, POLE_HEIGHT) + pole_half_size, POLE_COLOR, true);
            let (arm_low, arm_high) = (foot.min(head), foot.max(head));
            mesh.cuboid(
                Vec3::new(arm_low.x - ARM_HALF_WIDTH, POLE_HEIGHT - ARM_THICKNESS, arm_low.y - ARM_HALF_WIDTH),
                Vec3::new(arm_high.x + ARM_HALF_WIDTH, POLE_HEIGHT, arm_high.y + ARM_HALF_WIDTH),
                POLE_COLOR,
                true,
            );
            let head_half_size = Vec3::new(HEAD_HALF_SIZE, 0.0, HEAD_HALF_SIZE);
            mesh.glow_box(to_3d(head, POLE_HEIGHT - HEAD_BOTTOM_BELOW_TOP) - head_half_size, to_3d(head, POLE_HEIGHT - HEAD_TOP_BELOW_TOP) + head_half_size, color);
        }
        let light_height = foot_height + POLE_HEIGHT - HEAD_BOTTOM_BELOW_TOP - LIGHT_BELOW_HEAD;
        chunks.light(Light::downward(to_3d(head, light_height), color, LIGHT_BRIGHTNESS, LIGHT_RANGE, LIGHT_CONE));
        let glow = chunks.glow_lifted(head, foot_height);
        let halo_centre = to_3d(head, POLE_HEIGHT - HALO_BELOW_TOP);
        let halo_color = scale_color(color, HALO_BRIGHTNESS);
        glow.glow_fan(halo_centre, Vec3::X * HALO_RADIUS, Vec3::Y * HALO_RADIUS, halo_color, MATERIAL_ADDITIVE);
        glow.glow_fan(halo_centre, Vec3::Z * HALO_RADIUS, Vec3::Y * HALO_RADIUS, halo_color, MATERIAL_ADDITIVE);
        // the pool of light, tilted with the road
        let pool = point + outwards * (half_width * POOL_CENTRE_SHARE);
        let pool_height = profile.height_at(points, segment, fraction, pool);
        let pool_half_width = (half_width * POOL_WIDTH_SHARE + POOL_WIDTH_MARGIN).min(POOL_MAX_HALF_WIDTH);
        let rise = |beside: Vec2, at_distance: f32| {
            let position = position_at(points, at_distance.clamp(0.0, total));
            profile.height_at(points, position.segment, position.fraction, beside) - pool_height
        };
        let along = Vec3::new(
            direction.x * POOL_HALF_LENGTH,
            (rise(pool + direction * POOL_HALF_LENGTH, distance + POOL_HALF_LENGTH) - rise(pool - direction * POOL_HALF_LENGTH, distance - POOL_HALF_LENGTH)) * 0.5,
            direction.y * POOL_HALF_LENGTH,
        );
        let across = Vec3::new(
            outwards.x * pool_half_width,
            (profile.height_at(points, segment, fraction, pool + outwards * pool_half_width) - profile.height_at(points, segment, fraction, pool - outwards * pool_half_width)) * 0.5,
            outwards.y * pool_half_width,
        );
        let glow = chunks.glow_lifted(pool, pool_height);
        glow.glow_fan(to_3d(pool, lift + POOL_LIFT), along, across, scale_color(color, POOL_BRIGHTNESS), MATERIAL_POOL);
        distance += spacing;
        lamp_index += 1;
    }
}
