//! Fountains: the park's main fountain, the floating fountain on its pond, and basins on any
//! fountain outline.

use super::{Park, GRANITE};
use crate::geometry;
use crate::osm::{tag, Area, Tags};
use crate::render::{shade, to_3d, Light, MeshBuilder, MATERIAL_ADDITIVE, MATERIAL_POOL, MATERIAL_WATER};
use crate::scenery::buildings::{normalise, out_normal};
use crate::scenery::shapes::{flat_disc, from_angle, glow_beam, offset_ring};
use crate::world::{divide_color, Chunks};
use macroquad::math::{Vec2, Vec3};
use std::f32::consts::{PI, TAU};

const POOL_WATER: [u8; 3] = [72, 120, 156];
const INNER_WALL: [u8; 3] = [128, 124, 134];
/// Jets of water: pale and self-lit, so they read as white spray by day and LED-lit at night.
const JET: [u8; 3] = [214, 238, 255];
/// The water curtain spilling over the inner basin's rim.
const CURTAIN: [u8; 3] = [170, 210, 230];
/// LED colours of the fountains at night; their glow is the colour divided by this.
const LEDS: [[u8; 3]; 3] = [[40, 200, 255], [255, 60, 190], [150, 80, 255]];
const LED_GLOW_DIVISOR: u8 = 3;
const LIT_WATER: [u8; 3] = [16, 60, 90];

/// A flat ring between radii `inner` < `outer` at height `y` (the rim of a basin).
fn annulus(mesh: &mut MeshBuilder, centre: Vec2, inner: f32, outer: f32, y: f32, sides: u32, color: [u8; 3]) {
    let top = shade(color, Vec3::Y);
    for side in 0..sides {
        let (start, end) = (from_angle(side as f32 / sides as f32 * TAU), from_angle((side + 1) as f32 / sides as f32 * TAU));
        mesh.quad([to_3d(centre + start * inner, y), to_3d(centre + end * inner, y), to_3d(centre + end * outer, y), to_3d(centre + start * outer, y)], top);
    }
}

/// A round basin: outer wall, inner wall, rim and water.
#[allow(clippy::too_many_arguments)]
fn round_basin(mesh: &mut MeshBuilder, centre: Vec2, radius: f32, bottom: f32, top: f32, rim: f32, water_level: f32, sides: usize) {
    let inner = radius - rim;
    mesh.frustum(centre, radius, radius, bottom, top, sides, 0.0, GRANITE, None);
    mesh.frustum(centre, inner, inner, bottom, top, sides, 0.0, INNER_WALL, None);
    annulus(mesh, centre, inner, radius, top, sides as u32, GRANITE);
    flat_disc(mesh, centre, inner, water_level, sides as u32, POOL_WATER, MATERIAL_WATER);
}

/// Arcs are drawn in this many pieces, thinning by this share towards their end.
const ARC_SEGMENTS: i32 = 6;
const ARC_TAPER: f32 = 0.4;

/// A jet of water from `start` to `end` along a parabola rising `apex` above the straight line.
fn arc(mesh: &mut MeshBuilder, start: Vec3, end: Vec3, apex: f32, radius: f32) {
    let at = |fraction: f32| start.lerp(end, fraction) + Vec3::Y * (4.0 * apex * fraction * (1.0 - fraction));
    for segment in 0..ARC_SEGMENTS {
        let (from, to) = (at(segment as f32 / ARC_SEGMENTS as f32), at((segment + 1) as f32 / ARC_SEGMENTS as f32));
        glow_beam(mesh, from, to, radius * (1.0 - ARC_TAPER * segment as f32 / ARC_SEGMENTS as f32), JET);
    }
}

/// A column narrows to this share of its radius at the top.
const COLUMN_TOP_SHARE: f32 = 0.35;
const COLUMN_SIDES: usize = 6;
/// Spray falls from just below the top in arcs, turned by this much.
const SPRAY_ARCS: i32 = 8;
const SPRAY_TURN: f32 = 0.3;
const SPRAY_START_BELOW_TOP: f32 = 0.1;
const SPRAY_APEX: f32 = 0.35;
const SPRAY_RADIUS: f32 = 0.05;
/// The column's LED glow reaches this far past the spray, a share of the column's height up.
const COLUMN_GLOW_REACH: f32 = 0.6;
const COLUMN_GLOW_HEIGHT_SHARE: f32 = 0.6;

/// A vertical column of water from `bottom` to `top`, with spray falling from the top to radius
/// `fall`, landing at height `landing`; lit by `led` at night.
#[allow(clippy::too_many_arguments)]
/// The light of a lit column, shining down on its spray and the water from this far over its top
/// (m): in the LED's colour times this bright, reaching this far past the spray (m) in a cone
/// of this half angle (radians).
const COLUMN_LIGHT_ABOVE: f32 = 0.4;
const COLUMN_LIGHT_BRIGHTNESS: f32 = 2.0;
const COLUMN_LIGHT_PAST_SPRAY: f32 = 3.0;
const COLUMN_LIGHT_CONE: f32 = 1.25;
/// The light of the lit water of a bowl, shining up from halfway out over its middle: its colour
/// times this bright, reaching this far (m) in a cone of this half angle (radians).
const WATER_LIGHT_BRIGHTNESS: f32 = 2.0;
const WATER_LIGHT_RANGE: f32 = 6.0;
const WATER_LIGHT_CONE: f32 = 1.2;

fn column(mesh: &mut MeshBuilder, glow: &mut MeshBuilder, centre: Vec2, bottom: f32, top: f32, radius: f32, fall: f32, landing: f32, led: [u8; 3]) {
    let first_vertex = mesh.vertices.len();
    mesh.frustum(centre, radius, radius * COLUMN_TOP_SHARE, bottom, top, COLUMN_SIDES, 0.0, JET, None);
    mesh.mark_self_lit(first_vertex, JET);
    for spray in 0..SPRAY_ARCS {
        let direction = from_angle(spray as f32 / SPRAY_ARCS as f32 * TAU + SPRAY_TURN);
        arc(mesh, to_3d(centre, top - SPRAY_START_BELOW_TOP), to_3d(centre + direction * fall, landing), SPRAY_APEX, SPRAY_RADIUS);
    }
    let height = top - bottom;
    for axis in [Vec3::X, Vec3::Z] {
        glow.glow_fan(
            to_3d(centre, bottom + height * 0.5),
            axis * (fall + COLUMN_GLOW_REACH),
            Vec3::Y * (height * COLUMN_GLOW_HEIGHT_SHARE),
            divide_color(led, LED_GLOW_DIVISOR),
            MATERIAL_POOL,
        );
    }
    let range = top - landing + fall + COLUMN_LIGHT_PAST_SPRAY;
    glow.light(Light::aimed(to_3d(centre, top + COLUMN_LIGHT_ABOVE), Vec3::NEG_Y, led, COLUMN_LIGHT_BRIGHTNESS, range, COLUMN_LIGHT_CONE));
}

/// Is this fountain node on a pond (a floating fountain)?
pub fn floating(tags: &Tags, point: Vec2, ponds: &[&Area]) -> bool {
    tag(tags, "name").to_lowercase().contains("pływając")
        || ponds.iter().any(|pond| geometry::point_in_polygon(point, &pond.outer) && !pond.holes.iter().any(|hole| geometry::point_in_polygon(point, hole)))
}

/// The float lies at this height (the water's surface).
const FLOAT_LEVEL: f32 = 0.2;
const FLOAT_RADIUS: f32 = 1.3;
const FLOAT_TOP_RADIUS: f32 = 1.1;
const FLOAT_DRAFT: f32 = 0.05;
const FLOAT_FREEBOARD: f32 = 0.1;
const FLOAT_SIDES: usize = 10;
const FLOAT_COLOR: [u8; 3] = [52, 56, 64];
/// The central jet, its crown of spray, and the ring of low arcs.
const FLOATING_JET_HEIGHT: f32 = 6.5;
const FLOATING_JET_RADIUS: f32 = 0.2;
const FLOATING_JET_FALL: f32 = 2.4;
const RING_ARCS: i32 = 10;
const RING_ARC_START: f32 = 0.9;
const RING_ARC_END: f32 = 3.6;
const RING_ARC_APEX: f32 = 1.6;
const RING_ARC_RADIUS: f32 = 0.05;
/// Underwater lights, one per LED colour around the float.
const UNDERWATER_LIGHT_OFFSET: f32 = 1.6;
const UNDERWATER_LIGHT_LIFT: f32 = 0.03;
const UNDERWATER_LIGHT_RADIUS: f32 = 2.6;

/// The floating fountain on a pond: a float carrying a tall central jet with a crown of spray and
/// a ring of low arcs, lit from under the water at night.
pub fn floating_fountain(mesh: &mut MeshBuilder, glow: &mut MeshBuilder, point: Vec2) {
    let level = FLOAT_LEVEL;
    let deck = level + FLOAT_FREEBOARD;
    mesh.frustum(point, FLOAT_RADIUS, FLOAT_TOP_RADIUS, level - FLOAT_DRAFT, deck, FLOAT_SIDES, 0.0, FLOAT_COLOR, None);
    column(mesh, glow, point, deck, level + FLOATING_JET_HEIGHT, FLOATING_JET_RADIUS, FLOATING_JET_FALL, level, LEDS[0]);
    for jet in 0..RING_ARCS {
        let direction = from_angle(jet as f32 / RING_ARCS as f32 * TAU);
        arc(mesh, to_3d(point + direction * RING_ARC_START, deck), to_3d(point + direction * RING_ARC_END, level), RING_ARC_APEX, RING_ARC_RADIUS);
    }
    for (index, color) in LEDS.iter().enumerate() {
        let light = point + from_angle(index as f32 * TAU / LEDS.len() as f32) * UNDERWATER_LIGHT_OFFSET;
        glow.glow_fan(
            to_3d(light, level + UNDERWATER_LIGHT_LIFT),
            Vec3::X * UNDERWATER_LIGHT_RADIUS,
            Vec3::Z * UNDERWATER_LIGHT_RADIUS,
            divide_color(*color, LED_GLOW_DIVISOR),
            MATERIAL_POOL,
        );
        glow.light(Light::aimed(to_3d(light, level + UNDERWATER_LIGHT_LIFT), Vec3::Y, *color, WATER_LIGHT_BRIGHTNESS, WATER_LIGHT_RANGE, WATER_LIGHT_CONE));
    }
}

/// Fountains filling at least this share of their circumscribed circle are round; round ones at
/// least this large in the park are its main fountain, walled by a polygon of this many sides.
const ROUNDNESS: f32 = 0.8;
const MIN_MAIN_FOUNTAIN_RADIUS: f32 = 3.0;
const MAIN_FOUNTAIN_WALL_SIDES: i32 = 16;
/// Basins larger than this stop vehicles, m².
const MIN_WALLED_BASIN_AREA: f32 = 6.0;

/// A fountain mapped as an area. The main fountain of Park Książąt Pomorskich gets its two round
/// basins (a low outer bowl and a higher inner one) with a central jet and a ring of arcing jets;
/// others get a stone rim on their outline and a jet in the middle. Returns the number of props.
pub fn fountain_area(chunks: &mut Chunks, fountain: &Area, park: &Park, walls: &mut Vec<(Vec2, Vec2)>) -> usize {
    let Some((ring, _, area)) = normalise(&fountain.outer, &[]) else { return 0 };
    let centre = geometry::centroid(&ring);
    let max_radius = ring.iter().map(|point| point.distance(centre)).fold(0.0, f32::max);
    let round = area > ROUNDNESS * PI * max_radius * max_radius;
    let mut mesh = MeshBuilder::new();
    let mut glow = MeshBuilder::new();
    if round && max_radius > MIN_MAIN_FOUNTAIN_RADIUS && park.contains(centre) {
        let radius = (area / PI).sqrt();
        main_fountain(&mut mesh, &mut glow, centre, radius);
        let sides = MAIN_FOUNTAIN_WALL_SIDES;
        for side in 0..sides {
            walls.push((centre + from_angle(side as f32 / sides as f32 * TAU) * radius, centre + from_angle((side + 1) as f32 / sides as f32 * TAU) * radius));
        }
    } else {
        basin(&mut mesh, &mut glow, &ring, area);
        if area > MIN_WALLED_BASIN_AREA {
            let count = ring.len();
            walls.extend((0..count).map(|index| (ring[index], ring[(index + 1) % count])));
        }
    }
    chunks.on_ground(centre).append(&mesh);
    chunks.glow_on_ground(centre).append(&glow);
    1
}

/// The low outer bowl.
const BOWL_SIDES: usize = 32;
const BOWL_TOP: f32 = 0.7;
const BOWL_RIM: f32 = 0.4;
const BOWL_WATER: f32 = 0.55;
/// The higher inner basin (its radius a share of the bowl's, within limits).
const INNER_RADIUS_SHARE: f32 = 0.42;
const INNER_MIN_RADIUS: f32 = 1.6;
const INNER_MAX_RADIUS: f32 = 3.0;
const INNER_SIDES: usize = 24;
const INNER_BOTTOM: f32 = 0.5;
const INNER_TOP: f32 = 1.35;
const INNER_RIM: f32 = 0.25;
const INNER_WATER: f32 = 1.25;
/// The curtain of water spilling over the inner basin's rim into the bowl.
const CURTAIN_BOTTOM_REACH: f32 = 0.28;
const CURTAIN_TOP_REACH: f32 = 0.04;
const CURTAIN_BOTTOM: f32 = 0.56;
const CURTAIN_TOP: f32 = 1.32;
/// The central jet, its spray falling back this far inside the inner basin's rim.
const CENTRAL_JET_TOP: f32 = 5.6;
const CENTRAL_JET_RADIUS: f32 = 0.17;
const CENTRAL_SPRAY_INSET: f32 = 0.5;
const CENTRAL_SPRAY_LANDING: f32 = 1.26;
/// A ring of jets in the bowl, from nozzles this far inside its rim, arcing in to this far
/// outside the inner basin.
const BOWL_JETS: i32 = 16;
const BOWL_JET_INSET: f32 = 0.8;
const BOWL_JET_LANDING_OUT: f32 = 0.5;
const BOWL_JET_HEIGHT: f32 = 0.56;
const BOWL_JET_APEX: f32 = 1.9;
const BOWL_JET_RADIUS: f32 = 0.045;
const NOZZLE_RADIUS: f32 = 0.09;
const NOZZLE_TOP_RADIUS: f32 = 0.07;
const NOZZLE_BOTTOM: f32 = 0.5;
const NOZZLE_TOP: f32 = 0.62;
const NOZZLE_SIDES: usize = 6;
const NOZZLE_COLOR: [u8; 3] = [60, 64, 72];
/// LED lights in the bowl, alternating colours, and the lit water at night.
const BOWL_LEDS: i32 = 8;
const BOWL_LED_HEIGHT: f32 = 1.4;
const BOWL_LED_HALF_WIDTH: f32 = 1.2;
const BOWL_LED_HALF_HEIGHT: f32 = 1.5;
const BOWL_WATER_GLOW_HEIGHT: f32 = 0.6;
const INNER_WATER_GLOW_HEIGHT: f32 = 1.3;
const INNER_WATER_GLOW: [u8; 3] = [70, 24, 80];

/// The main fountain of Park Książąt Pomorskich, of `radius`.
fn main_fountain(mesh: &mut MeshBuilder, glow: &mut MeshBuilder, centre: Vec2, radius: f32) {
    round_basin(mesh, centre, radius, 0.0, BOWL_TOP, BOWL_RIM, BOWL_WATER, BOWL_SIDES);
    // the higher inner basin, with water spilling over its rim into the bowl
    let inner = (radius * INNER_RADIUS_SHARE).clamp(INNER_MIN_RADIUS, INNER_MAX_RADIUS);
    round_basin(mesh, centre, inner, INNER_BOTTOM, INNER_TOP, INNER_RIM, INNER_WATER, INNER_SIDES);
    mesh.frustum(centre, inner + CURTAIN_BOTTOM_REACH, inner + CURTAIN_TOP_REACH, CURTAIN_BOTTOM, CURTAIN_TOP, INNER_SIDES, 0.0, CURTAIN, None);
    // the central jet with a crown of spray falling back into the inner basin
    column(mesh, glow, centre, INNER_WATER, CENTRAL_JET_TOP, CENTRAL_JET_RADIUS, inner - CENTRAL_SPRAY_INSET, CENTRAL_SPRAY_LANDING, LEDS[0]);
    // a ring of jets in the bowl arcing in towards the inner basin
    for jet in 0..BOWL_JETS {
        let direction = from_angle(jet as f32 / BOWL_JETS as f32 * TAU);
        let nozzle = centre + direction * (radius - BOWL_JET_INSET);
        arc(mesh, to_3d(nozzle, BOWL_JET_HEIGHT), to_3d(centre + direction * (inner + BOWL_JET_LANDING_OUT), BOWL_JET_HEIGHT), BOWL_JET_APEX, BOWL_JET_RADIUS);
        mesh.frustum(nozzle, NOZZLE_RADIUS, NOZZLE_TOP_RADIUS, NOZZLE_BOTTOM, NOZZLE_TOP, NOZZLE_SIDES, 0.0, NOZZLE_COLOR, None);
    }
    for light in 0..BOWL_LEDS {
        let direction = from_angle((light as f32 + 0.5) / BOWL_LEDS as f32 * TAU);
        let color = LEDS[light as usize % 2];
        glow.glow_fan(
            to_3d(centre + direction * ((radius + inner) * 0.5), BOWL_LED_HEIGHT),
            Vec3::new(direction.x, 0.0, direction.y) * BOWL_LED_HALF_WIDTH,
            Vec3::Y * BOWL_LED_HALF_HEIGHT,
            divide_color(color, LED_GLOW_DIVISOR),
            MATERIAL_ADDITIVE,
        );
    }
    glow.glow_fan(to_3d(centre, BOWL_WATER_GLOW_HEIGHT), Vec3::X * radius, Vec3::Z * radius, LIT_WATER, MATERIAL_ADDITIVE);
    let lit_water = to_3d(centre + Vec2::X * ((radius + inner) * 0.5), BOWL_WATER_GLOW_HEIGHT);
    glow.light(Light::aimed(lit_water, Vec3::Y, LIT_WATER, WATER_LIGHT_BRIGHTNESS, WATER_LIGHT_RANGE, WATER_LIGHT_CONE));
    glow.glow_fan(to_3d(centre, INNER_WATER_GLOW_HEIGHT), Vec3::X * inner, Vec3::Z * inner, INNER_WATER_GLOW, MATERIAL_ADDITIVE);
}

/// A basin's rim, its water level and the rim's width (if the outline leaves room for it: the
/// pool keeps at least this share of the area).
const BASIN_RIM_HEIGHT: f32 = 0.5;
const BASIN_WATER: f32 = 0.4;
const BASIN_RIM_WIDTH: f32 = 0.3;
const BASIN_MIN_POOL_SHARE: f32 = 0.25;
const BASIN_INNER_WALL_BOTTOM: f32 = 0.1;
/// Basins larger than this (m²) have a jet, its height a share of the basin's size within
/// limits, its spray falling to a share of its height (at most a maximum).
const MIN_JET_BASIN_AREA: f32 = 4.0;
const BASIN_JET_HEIGHT_SHARE: f32 = 0.7;
const BASIN_JET_MIN_HEIGHT: f32 = 1.2;
const BASIN_JET_MAX_HEIGHT: f32 = 3.5;
const BASIN_JET_RADIUS: f32 = 0.1;
const BASIN_SPRAY_SHARE: f32 = 0.35;
const BASIN_MAX_SPRAY: f32 = 1.2;
const BASIN_WATER_GLOW_LIFT: f32 = 0.05;

/// A basin on any outline: a stone rim, water and a jet in the middle.
fn basin(mesh: &mut MeshBuilder, glow: &mut MeshBuilder, ring: &[Vec2], area: f32) {
    let (rim_height, water) = (BASIN_RIM_HEIGHT, BASIN_WATER);
    let inner = offset_ring(ring, -BASIN_RIM_WIDTH);
    let has_rim = geometry::signed_area(&inner) > BASIN_MIN_POOL_SHARE * area;
    let count = ring.len();
    for index in 0..count {
        let (start, end) = (ring[index], ring[(index + 1) % count]);
        let normal = out_normal(start, end);
        mesh.quad([to_3d(start, 0.0), to_3d(end, 0.0), to_3d(end, rim_height), to_3d(start, rim_height)], shade(GRANITE, Vec3::new(normal.x, 0.0, normal.y)));
        if has_rim {
            let (inner_start, inner_end) = (inner[index], inner[(index + 1) % count]);
            mesh.quad([to_3d(start, rim_height), to_3d(end, rim_height), to_3d(inner_end, rim_height), to_3d(inner_start, rim_height)], shade(GRANITE, Vec3::Y));
            mesh.quad(
                [to_3d(inner_start, BASIN_INNER_WALL_BOTTOM), to_3d(inner_end, BASIN_INNER_WALL_BOTTOM), to_3d(inner_end, rim_height), to_3d(inner_start, rim_height)],
                shade(INNER_WALL, Vec3::new(-normal.x, 0.0, -normal.y)),
            );
        }
    }
    let pool = if has_rim { inner } else { ring.to_vec() };
    for triangle in geometry::triangulate(&pool, &[]) {
        mesh.triangle_with_material(to_3d(triangle[0], water), to_3d(triangle[1], water), to_3d(triangle[2], water), POOL_WATER, MATERIAL_WATER);
    }
    if area > MIN_JET_BASIN_AREA {
        let centre = geometry::centroid(ring);
        let height = (area.sqrt() * BASIN_JET_HEIGHT_SHARE).clamp(BASIN_JET_MIN_HEIGHT, BASIN_JET_MAX_HEIGHT);
        column(mesh, glow, centre, water, water + height, BASIN_JET_RADIUS, (height * BASIN_SPRAY_SHARE).min(BASIN_MAX_SPRAY), water, LEDS[1]);
    }
    let centre = geometry::centroid(ring);
    let radius = area.sqrt() * 0.5;
    glow.glow_fan(to_3d(centre, water + BASIN_WATER_GLOW_LIFT), Vec3::X * radius, Vec3::Z * radius, LIT_WATER, MATERIAL_ADDITIVE);
}
