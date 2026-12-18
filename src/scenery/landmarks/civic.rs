//! The town hall (1958-1962) and the observation tower on Góra Chełmska (1888).

use super::parts::clock;
use crate::geometry;
use crate::render::{shade, to_3d, Facade, Light, MeshBuilder, MATERIAL_ADDITIVE, MATERIAL_PLAIN, MATERIAL_POOL};
use crate::scenery::buildings::{facade_walls, no_shops, out_normal};
use crate::scenery::shapes::oriented_box;
use crate::world::perp;
use macroquad::math::{Vec2, Vec3};
use std::f32::consts::TAU;

const TOWN_HALL_WALL: [u8; 3] = [236, 232, 222];
const TOWN_HALL_ROOF: [u8; 3] = [96, 92, 104];
const TOWN_HALL_PARAPET: [u8; 3] = [220, 214, 206];
/// The town hall's height without a height tag, its floors, its parapet.
const TOWN_HALL_HEIGHT: f32 = 15.0;
const TOWN_HALL_FLOOR_HEIGHT: f32 = 3.6;
const PARAPET_HEIGHT: f32 = 0.7;
/// The glazed staircase bay (ryzalit): its half width, its depth (overlapping the wall by a
/// little) and how far it rises above the roof.
const BAY_HALF_WIDTH: f32 = 3.6;
const BAY_DEPTH: f32 = 2.6;
const BAY_OVERLAP: f32 = 0.2;
const BAY_ABOVE_ROOF: f32 = 4.5;
const BAY_COLOR: [u8; 3] = [228, 224, 216];
/// The clock in a metal frame on the bay's upper part, with bars above and below it.
const CLOCK_BELOW_TOP: f32 = 2.1;
const CLOCK_OFFSET: f32 = 0.05;
const CLOCK_RADIUS: f32 = 1.2;
const CLOCK_FRAME_HALF_WIDTH: f32 = 2.0;
const CLOCK_FRAME_HALF_THICKNESS: f32 = 0.08;
const CLOCK_FRAME_BOTTOM_BELOW_TOP: f32 = 4.1;
const CLOCK_FRAME_TOP_BELOW_TOP: f32 = 0.1;
const CLOCK_FRAME_COLOR: [u8; 3] = [52, 54, 64];
const CLOCK_BAR_REACH: f32 = 1.9;
const CLOCK_BAR_OFFSET: f32 = 0.1;
const CLOCK_BAR_HALF_WIDTH: f32 = 0.08;
const CLOCK_BAR_COLOR: [u8; 3] = [150, 150, 160];
/// The glorieta: an open pavilion on the bay, on posts, with a flagpole.
const GLORIETA_HALF_SIZE: f32 = 1.5;
const GLORIETA_DEPTH_SHARE: f32 = 0.8;
const GLORIETA_POST_HEIGHT: f32 = 2.6;
const GLORIETA_POST_HALF_WIDTH: f32 = 0.09;
const GLORIETA_POST_COLOR: [u8; 3] = [210, 210, 214];
const GLORIETA_ROOF_OVERHANG: f32 = 0.3;
const GLORIETA_ROOF_TOP: f32 = 2.85;
const GLORIETA_ROOF_COLOR: [u8; 3] = [200, 200, 206];
const FLAGPOLE_TOP: f32 = 9.0;
const FLAGPOLE_HALF_WIDTH: f32 = 0.06;
const FLAGPOLE_COLOR: [u8; 3] = [200, 200, 210];
/// The flag, white over red, hangs this far below the pole's top; it is this long, each stripe
/// this high.
const FLAG_BELOW_TOP: f32 = 0.2;
const FLAG_LENGTH: f32 = 2.2;
const FLAG_STRIPE_HEIGHT: f32 = 0.7;
const FLAG_WHITE: [u8; 3] = [240, 240, 240];
const FLAG_RED: [u8; 3] = [210, 30, 50];
/// The facade floodlight, this far in front of the bay.
const FLOODLIGHT_OUT: f32 = 0.4;
const FLOODLIGHT_HALF_WIDTH: f32 = 6.0;
const FLOODLIGHT_HEIGHT_SHARE: f32 = 0.6;
const FLOODLIGHT_COLOR: [u8; 3] = [30, 26, 40];
/// The floodlight's light on the facade: in its hue times this bright.
const FLOODLIGHT_BRIGHTNESS: f32 = 2.0;

/// The town hall: a modernist block with a projecting staircase bay carrying a clock, topped by
/// a small open pavilion (glorieta) and a flagpole.
pub(super) fn town_hall(mesh: &mut MeshBuilder, glow: &mut MeshBuilder, outer: &[Vec2], holes: &[Vec<Vec2>], tagged_height: Option<f32>) {
    let height = tagged_height.unwrap_or(TOWN_HALL_HEIGHT);
    for ring in std::iter::once(outer).chain(holes.iter().map(|hole| hole.as_slice())) {
        facade_walls(mesh, ring, 0.0, height, TOWN_HALL_WALL, Facade::Modernist, true, TOWN_HALL_FLOOR_HEIGHT, &no_shops);
    }
    for triangle in geometry::triangulate(outer, holes) {
        mesh.triangle(to_3d(triangle[0], height), to_3d(triangle[1], height), to_3d(triangle[2], height), shade(TOWN_HALL_ROOF, Vec3::Y));
    }
    let count = outer.len();
    let edge = |index: usize| (outer[index], outer[(index + 1) % count]);
    for index in 0..count {
        let (start, end) = edge(index);
        let normal = out_normal(start, end);
        mesh.quad(
            [to_3d(start, height), to_3d(end, height), to_3d(end, height + PARAPET_HEIGHT), to_3d(start, height + PARAPET_HEIGHT)],
            shade(TOWN_HALL_PARAPET, Vec3::new(normal.x, 0.0, normal.y)),
        );
    }
    // the projecting staircase bay faces the market square (south: +z), on the longest such wall
    let (mut front_edge, mut best_score) = (0, f32::MIN);
    for index in 0..count {
        let (start, end) = edge(index);
        let score = start.distance(end) * out_normal(start, end).y;
        if score > best_score {
            best_score = score;
            front_edge = index;
        }
    }
    let (start, end) = edge(front_edge);
    let along = (end - start).normalize_or_zero();
    let normal = out_normal(start, end);
    let middle = (start + end) * 0.5;
    let top = height + BAY_ABOVE_ROOF;
    let bay_centre = middle + normal * (BAY_DEPTH * 0.5 - BAY_OVERLAP);
    oriented_box(mesh, bay_centre, along, BAY_HALF_WIDTH, BAY_DEPTH * 0.5, 0.0, top, BAY_COLOR, Some(Facade::Glass));
    // clock in a metal frame on the upper part of the bay
    let face = middle + normal * (BAY_DEPTH - BAY_OVERLAP);
    let normal_3d = Vec3::new(normal.x, 0.0, normal.y);
    let along_3d = Vec3::new(along.x, 0.0, along.y);
    let clock_centre = to_3d(face, top - CLOCK_BELOW_TOP) + normal_3d * CLOCK_OFFSET;
    oriented_box(mesh, face, along, CLOCK_FRAME_HALF_WIDTH, CLOCK_FRAME_HALF_THICKNESS, top - CLOCK_FRAME_BOTTOM_BELOW_TOP, top - CLOCK_FRAME_TOP_BELOW_TOP, CLOCK_FRAME_COLOR, None);
    let bar_reach = along_3d * CLOCK_BAR_REACH;
    let bar_lift = Vec3::Y * CLOCK_BAR_REACH;
    for (bar_start, bar_end) in [(clock_centre - bar_reach - bar_lift, clock_centre + bar_reach - bar_lift), (clock_centre - bar_reach + bar_lift, clock_centre + bar_reach + bar_lift)] {
        mesh.beam(bar_start + normal_3d * CLOCK_BAR_OFFSET, bar_end + normal_3d * CLOCK_BAR_OFFSET, CLOCK_BAR_HALF_WIDTH, CLOCK_BAR_COLOR);
    }
    clock(mesh, glow, clock_centre + normal_3d * CLOCK_BAR_OFFSET, normal_3d, CLOCK_RADIUS);
    // glorieta: open pavilion on the bay, with a flagpole
    let half_size = GLORIETA_HALF_SIZE;
    for (sign_along, sign_out) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
        let post = bay_centre + along * (half_size * sign_along) + normal * (half_size * GLORIETA_DEPTH_SHARE * sign_out);
        mesh.beam(to_3d(post, top), to_3d(post, top + GLORIETA_POST_HEIGHT), GLORIETA_POST_HALF_WIDTH, GLORIETA_POST_COLOR);
    }
    oriented_box(
        mesh,
        bay_centre,
        along,
        half_size + GLORIETA_ROOF_OVERHANG,
        half_size * GLORIETA_DEPTH_SHARE + GLORIETA_ROOF_OVERHANG,
        top + GLORIETA_POST_HEIGHT,
        top + GLORIETA_ROOF_TOP,
        GLORIETA_ROOF_COLOR,
        None,
    );
    let pole_top = top + FLAGPOLE_TOP;
    mesh.beam(to_3d(bay_centre, top + GLORIETA_ROOF_TOP), to_3d(bay_centre, pole_top), FLAGPOLE_HALF_WIDTH, FLAGPOLE_COLOR);
    // flag: white over red
    let flag = to_3d(bay_centre, pole_top - FLAG_BELOW_TOP);
    let length = along_3d * FLAG_LENGTH;
    let (stripe, two_stripes) = (Vec3::Y * FLAG_STRIPE_HEIGHT, Vec3::Y * (2.0 * FLAG_STRIPE_HEIGHT));
    mesh.quad_with_corner_colors([flag, flag + length, flag + length - stripe, flag - stripe], [FLAG_WHITE; 4], MATERIAL_PLAIN);
    mesh.quad_with_corner_colors([flag - stripe, flag + length - stripe, flag + length - two_stripes, flag - two_stripes], [FLAG_RED; 4], MATERIAL_PLAIN);
    // facade floodlight
    let lit = to_3d(face + normal * FLOODLIGHT_OUT, height * 0.5);
    glow.glow_fan(lit, along_3d * FLOODLIGHT_HALF_WIDTH, Vec3::Y * (height * FLOODLIGHT_HEIGHT_SHARE), FLOODLIGHT_COLOR, MATERIAL_POOL);
    glow.light(Light::floodlight(lit, normal_3d, FLOODLIGHT_HALF_WIDTH, height * FLOODLIGHT_HEIGHT_SHARE, 0.0, FLOODLIGHT_COLOR, FLOODLIGHT_BRIGHTNESS));
}

const TOWER_STONE: [u8; 3] = [176, 132, 108];
/// The shaft takes this share of the height; its window pattern has floors this high.
const SHAFT_SHARE: f32 = 0.86;
const SHAFT_FLOOR_HEIGHT: f32 = 4.5;
/// The corbelled crown widens by this much over this height, with battlements on it.
const CORBEL_WIDENING: f32 = 0.4;
const CORBEL_HEIGHT: f32 = 0.6;
const CORBEL_SIDES: usize = 16;
const MERLONS: i32 = 12;
const MERLON_OUT: f32 = 0.2;
const MERLON_HALF_LENGTH: f32 = 0.45;
const MERLON_HALF_THICKNESS: f32 = 0.2;
/// The merlons' tops, above the shaft.
const MERLON_TOP: f32 = 1.6;
/// The glazed lookout (radius a share of the tower's) up to its roof, this far under the top.
const LOOKOUT_RADIUS_SHARE: f32 = 0.6;
const LOOKOUT_ROOF_RADIUS_SHARE: f32 = 0.75;
const LOOKOUT_ROOF_HEIGHT: f32 = 1.2;
const LOOKOUT_SIDES: usize = 10;
const LOOKOUT_COLOR: [u8; 3] = [80, 80, 96];
const LOOKOUT_ROOF_COLOR: [u8; 3] = [80, 70, 84];
/// The glow around the crown.
const CROWN_GLOW_ABOVE_SHAFT: f32 = 2.0;
const CROWN_GLOW_RADIUS_SHARE: f32 = 2.5;
const CROWN_GLOW_HALF_HEIGHT: f32 = 3.0;
const CROWN_GLOW_COLOR: [u8; 3] = [60, 30, 70];

/// The observation tower on Góra Chełmska: a stone shaft with a corbelled, battlemented crown
/// and a glazed lookout.
pub(super) fn observation_tower(mesh: &mut MeshBuilder, glow: &mut MeshBuilder, outer: &[Vec2], height: f32) {
    let centre = geometry::centroid(outer);
    let radius = outer.iter().map(|point| point.distance(centre)).sum::<f32>() / outer.len() as f32;
    let shaft_top = height * SHAFT_SHARE;
    facade_walls(mesh, outer, 0.0, shaft_top, TOWER_STONE, Facade::Brick, true, SHAFT_FLOOR_HEIGHT, &no_shops);
    // corbelled crown with battlements
    let crown_top = shaft_top + CORBEL_HEIGHT;
    mesh.frustum(centre, radius, radius + CORBEL_WIDENING, shaft_top, crown_top, CORBEL_SIDES, 0.0, TOWER_STONE, None);
    for merlon in 0..MERLONS {
        let angle = merlon as f32 / MERLONS as f32 * TAU;
        let out = Vec2::new(angle.cos(), angle.sin());
        oriented_box(mesh, centre + out * (radius + MERLON_OUT), perp(out), MERLON_HALF_LENGTH, MERLON_HALF_THICKNESS, crown_top, shaft_top + MERLON_TOP, TOWER_STONE, None);
    }
    // glazed lookout and roof
    let lookout_top = height - LOOKOUT_ROOF_HEIGHT;
    let lookout_radius = radius * LOOKOUT_RADIUS_SHARE;
    mesh.frustum(centre, lookout_radius, lookout_radius, crown_top, lookout_top, LOOKOUT_SIDES, 0.0, LOOKOUT_COLOR, Some(Facade::Glass.uv_offset(false)));
    mesh.frustum(centre, radius * LOOKOUT_ROOF_RADIUS_SHARE, 0.0, lookout_top, height, LOOKOUT_SIDES, 0.0, LOOKOUT_ROOF_COLOR, None);
    for axis in [Vec3::X, Vec3::Z] {
        glow.glow_fan(
            to_3d(centre, shaft_top + CROWN_GLOW_ABOVE_SHAFT),
            axis * (radius * CROWN_GLOW_RADIUS_SHARE),
            Vec3::Y * CROWN_GLOW_HALF_HEIGHT,
            CROWN_GLOW_COLOR,
            MATERIAL_ADDITIVE,
        );
    }
}
