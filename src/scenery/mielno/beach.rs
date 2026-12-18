//! The resort's beach: parawany crowding the sand, lifeguard towers, tiki beach bars, and swim
//! rings and inflatable flamingos in the surf.

use super::giants::{flamingo, ice_cream};
use super::parts::{hash_at, sign_text};
use super::{in_resort, BULBS, LOUD, SIGN_COLORS, STEEL, WHITE};
use crate::geometry::AreaSampler;
use crate::osm::{tag, Area, MapData};
use crate::render::{shade, to_3d, Light, MeshBuilder, MATERIAL_POOL};
use crate::scenery::buildings::out_normal;
use crate::scenery::shapes::{from_angle, oriented_box, oriented_box_walls};
use crate::world::{join_chains, perp, pick, point_at, polyline_length, Chunks};
use macroquad::math::{Vec2, Vec3};
use std::f32::consts::TAU;

/// Beaches smaller than this get nothing; others a parawan per this much sand, up to a limit.
const MIN_BEACH_AREA: f32 = 50.0;
const BEACH_AREA_PER_PARAWAN: f32 = 170.0;
const MAX_PARAWANY: f32 = 9000.0;

/// Parawany, umbrellas and towels on the parts of a beach inside the resort, densely. Returns
/// how many there are.
pub fn beach(chunks: &mut Chunks, sand: &Area) -> usize {
    let sampler = AreaSampler::new(&sand.outer, &sand.holes);
    if sampler.total < MIN_BEACH_AREA {
        return 0;
    }
    let wanted = (sampler.total / BEACH_AREA_PER_PARAWAN).min(MAX_PARAWANY) as usize;
    let seed = sand.outer[0];
    let mut placed = 0;
    for index in 0..wanted {
        let point = sampler.point(index, seed, 160);
        if !in_resort(point) {
            continue;
        }
        parawan(chunks.on_ground(point), point, hash_at(point, 162));
        placed += 1;
    }
    placed
}

/// Stripe colour pairs of the screens.
const SCREEN_STRIPES: [([u8; 3], [u8; 3]); 6] = [
    ([230, 40, 60], [250, 248, 240]),
    ([40, 90, 200], [250, 248, 240]),
    ([255, 200, 40], [40, 160, 90]),
    ([255, 90, 170], [255, 230, 120]),
    ([60, 200, 210], [240, 90, 60]),
    ([150, 70, 220], [250, 248, 240]),
];
const TOWELS: [[u8; 3]; 5] = [[255, 120, 60], [60, 200, 230], [255, 220, 60], [255, 80, 160], [120, 220, 120]];
const UMBRELLA_POLE: [u8; 3] = [230, 230, 230];
const UMBRELLA_STRIPE: [u8; 3] = [246, 244, 238];

/// A parawan: a striped windbreak screen round three sides of a towel, open towards the sea,
/// sometimes with an umbrella. `seed` (0..1) varies its size, turn and colours.
fn parawan(mesh: &mut MeshBuilder, point: Vec2, seed: f32) {
    /// The open side faces north (towards the sea) give or take this much.
    const TURN_RANGE: f32 = 0.8;
    /// The screen's half-width and half-depth, plus up to more.
    const HALF_WIDTH: f32 = 1.2;
    const EXTRA_HALF_WIDTH: f32 = 0.6;
    const HALF_DEPTH: f32 = 1.0;
    const EXTRA_HALF_DEPTH: f32 = 0.5;
    /// Panels of about this width, from just above the sand.
    const PANEL_WIDTH: f32 = 0.9;
    const SCREEN_BOTTOM: f32 = 0.1;
    const SCREEN_TOP: f32 = 1.35;
    /// The towel, a little back from the middle.
    const TOWEL_BACK: f32 = 0.3;
    const TOWEL_HALF_WIDTH: f32 = 0.5;
    const TOWEL_HALF_LENGTH: f32 = 0.9;
    const TOWEL_HEIGHT: f32 = 0.12;
    /// Parawany with a seed above this have an umbrella, halfway to one side.
    const UMBRELLA_FROM_SEED: f32 = 0.6;
    const UMBRELLA_POLE_TOP: f32 = 2.3;
    const UMBRELLA_POLE_HALF_WIDTH: f32 = 0.03;
    const UMBRELLA_SEGMENTS: i32 = 8;
    const UMBRELLA_APEX: f32 = 2.5;
    const UMBRELLA_RIM: f32 = 2.0;
    const UMBRELLA_RADIUS: f32 = 1.3;
    /// Factors that spread the seed over the colour lists.
    const STRIPES_FACTOR: f32 = 61.0;
    const TOWEL_FACTOR: f32 = 37.0;
    const UMBRELLA_FACTOR: f32 = 53.0;

    let angle = (seed - 0.5) * TURN_RANGE;
    let forward = Vec2::new(angle.sin(), -angle.cos());
    let side = perp(forward);
    let (half_width, half_depth) = (HALF_WIDTH + seed * EXTRA_HALF_WIDTH, HALF_DEPTH + seed * EXTRA_HALF_DEPTH);
    let (first_color, second_color) = SCREEN_STRIPES[(seed * STRIPES_FACTOR) as usize % SCREEN_STRIPES.len()];
    let back = point - forward * half_depth;
    let corners = [point + forward * half_depth - side * half_width, back - side * half_width, back + side * half_width, point + forward * half_depth + side * half_width];
    let mut panel_index = 0;
    for edge in 0..3 {
        let (start, end) = (corners[edge], corners[edge + 1]);
        let panels = (start.distance(end) / PANEL_WIDTH).ceil().max(1.0) as i32;
        let normal = out_normal(start, end);
        for panel in 0..panels {
            let (from, to) = (start + (end - start) * (panel as f32 / panels as f32), start + (end - start) * ((panel + 1) as f32 / panels as f32));
            let color = if panel_index % 2 == 0 { first_color } else { second_color };
            mesh.quad([to_3d(from, SCREEN_BOTTOM), to_3d(to, SCREEN_BOTTOM), to_3d(to, SCREEN_TOP), to_3d(from, SCREEN_TOP)], shade(color, Vec3::new(normal.x, 0.0, normal.y)));
            panel_index += 1;
        }
    }
    // towel
    let towel_color = TOWELS[(seed * TOWEL_FACTOR) as usize % TOWELS.len()];
    let towel = point - forward * TOWEL_BACK;
    mesh.flat_quad(
        towel - side * TOWEL_HALF_WIDTH - forward * TOWEL_HALF_LENGTH,
        towel + side * TOWEL_HALF_WIDTH - forward * TOWEL_HALF_LENGTH,
        towel + side * TOWEL_HALF_WIDTH + forward * TOWEL_HALF_LENGTH,
        towel - side * TOWEL_HALF_WIDTH + forward * TOWEL_HALF_LENGTH,
        TOWEL_HEIGHT,
        towel_color,
    );
    if seed > UMBRELLA_FROM_SEED {
        let umbrella = point + side * (half_width * 0.5);
        let color = TOWELS[(seed * UMBRELLA_FACTOR) as usize % TOWELS.len()];
        mesh.beam(to_3d(umbrella, 0.0), to_3d(umbrella, UMBRELLA_POLE_TOP), UMBRELLA_POLE_HALF_WIDTH, UMBRELLA_POLE);
        for segment in 0..UMBRELLA_SEGMENTS {
            let (start_angle, end_angle) = (segment as f32 / UMBRELLA_SEGMENTS as f32 * TAU, (segment + 1) as f32 / UMBRELLA_SEGMENTS as f32 * TAU);
            let stripe = if segment % 2 == 0 { color } else { UMBRELLA_STRIPE };
            mesh.triangle(
                to_3d(umbrella, UMBRELLA_APEX),
                to_3d(umbrella + from_angle(start_angle) * UMBRELLA_RADIUS, UMBRELLA_RIM),
                to_3d(umbrella + from_angle(end_angle) * UMBRELLA_RADIUS, UMBRELLA_RIM),
                shade(stripe, Vec3::Y),
            );
        }
    }
}

/// Along the coast every so far, this far inland: a lifeguard tower at every other stop, a
/// beach bar at every fourth (between them).
const COAST_SPACING: f32 = 120.0;
const COAST_INLAND: f32 = 16.0;
const TOWER_HALF_SIZE: f32 = 1.6;
const BAR_WALL_BACK: f32 = 1.2;
const BAR_WALL_HALF_LENGTH: f32 = 3.2;
const BAR_WALL_HALF_WIDTH: f32 = 0.5;
/// Swim rings bob this far out to sea (plus up to more), with a giant flamingo at every third
/// stop, sitting this low in the water.
const SURF_MIN_OUT: f32 = 10.0;
const SURF_EXTRA_OUT: f32 = 14.0;
const BIG_RING_RADIUS: f32 = 1.0;
const SMALL_RING_RADIUS: f32 = 0.8;
const GIANT_FLAMINGO_SCALE: f32 = 2.2;
const GIANT_FLAMINGO_SINK: f32 = -0.8;

/// Lifeguard towers, tiki beach bars and inflatable flamingos along the coast in the resort.
/// Returns how many there are.
pub(super) fn coast(chunks: &mut Chunks, data: &MapData, walls: &mut Vec<(Vec2, Vec2)>, in_building: &dyn Fn(Vec2) -> bool) -> usize {
    let parts: Vec<Vec<Vec2>> = data.ways.iter().filter(|way| tag(&way.tags, "natural") == "coastline").map(|way| way.points.clone()).collect();
    let mut placed = 0;
    for chain in join_chains(parts) {
        let total = polyline_length(&chain);
        let mut distance = 0.0;
        let mut stop = 0u32;
        while distance < total {
            let (point, direction) = point_at(&chain, distance);
            distance += COAST_SPACING;
            stop += 1;
            // inland: towards the south (the coast here runs west to east, the sea to the north)
            let inland = if perp(direction).y > 0.0 { perp(direction) } else { -perp(direction) };
            if !in_resort(point) {
                continue;
            }
            let mut mesh = MeshBuilder::new();
            let mut glow = MeshBuilder::new();
            let site = point + inland * COAST_INLAND;
            if stop.is_multiple_of(2) && !in_building(site) {
                lifeguard_tower(&mut mesh, &mut glow, site, inland);
                oriented_box_walls(walls, site, direction, TOWER_HALF_SIZE, TOWER_HALF_SIZE);
                placed += 1;
            } else if stop % 4 == 1 && !in_building(site) {
                beach_bar(&mut mesh, &mut glow, site, direction, inland, stop);
                oriented_box_walls(walls, site - inland * BAR_WALL_BACK, direction, BAR_WALL_HALF_LENGTH, BAR_WALL_HALF_WIDTH);
                placed += 1;
            }
            // inflatable flamingos and rings bobbing in the surf
            let surf = point - inland * (SURF_MIN_OUT + hash_at(point, 98) * SURF_EXTRA_OUT);
            let heading = from_angle(hash_at(point, 99) * TAU);
            if stop.is_multiple_of(3) {
                swim_ring(&mut mesh, surf, BIG_RING_RADIUS, pick(&LOUD, hash_at(point, 100)));
                flamingo(&mut mesh, surf, heading, GIANT_FLAMINGO_SCALE, GIANT_FLAMINGO_SINK);
            } else {
                swim_ring(&mut mesh, surf, SMALL_RING_RADIUS, pick(&LOUD, hash_at(point, 101)));
            }
            chunks.on_ground(point).append(&mesh);
            chunks.glow_on_ground(point).append(&glow);
            placed += 1;
        }
    }
    placed
}

/// A swim ring of `radius` floating on the water, striped white.
fn swim_ring(mesh: &mut MeshBuilder, centre: Vec2, radius: f32, color: [u8; 3]) {
    const SEGMENTS: i32 = 10;
    const FLOAT_HEIGHT: f32 = 0.3;
    /// The tube's half-width, as a share of the ring's radius.
    const TUBE_SHARE: f32 = 0.25;
    for segment in 0..SEGMENTS {
        let (start_angle, end_angle) = (segment as f32 / SEGMENTS as f32 * TAU, (segment + 1) as f32 / SEGMENTS as f32 * TAU);
        let (start, end) = (centre + from_angle(start_angle) * radius, centre + from_angle(end_angle) * radius);
        mesh.beam(to_3d(start, FLOAT_HEIGHT), to_3d(end, FLOAT_HEIGHT), TUBE_SHARE * radius, if segment % 2 == 0 { color } else { WHITE });
    }
}

const WOPR_RED: [u8; 3] = [220, 30, 40];
const DECK: [u8; 3] = [240, 240, 236];
const SIGN_BOARD: [u8; 3] = [250, 248, 240];
const FLAG_POLE: [u8; 3] = [230, 230, 230];
const TOWER_GLOW: [u8; 3] = [50, 10, 14];
/// The four corners of a square, as (x, y) signs.
const SQUARE_CORNERS: [(f32, f32); 4] = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)];

/// A WOPR lifeguard tower: a red and white cabin on stilts facing the sea, a ladder and a
/// red-and-white flag.
fn lifeguard_tower(mesh: &mut MeshBuilder, glow: &mut MeshBuilder, point: Vec2, inland: Vec2) {
    const STILT_OFFSET: f32 = 1.2;
    const STILT_HEIGHT: f32 = 3.2;
    const STILT_HALF_WIDTH: f32 = 0.1;
    const DECK_HALF_SIZE: f32 = 1.5;
    const DECK_TOP: f32 = 3.4;
    const CABIN_HALF_SIZE: f32 = 1.2;
    const CABIN_TOP: f32 = 5.4;
    const ROOF_TOP: f32 = 5.6;
    /// The sign board on the cabin's sea side.
    const BOARD_OUT: f32 = 1.21;
    const BOARD_HALF_WIDTH: f32 = 1.0;
    const BOARD_BOTTOM: f32 = 4.3;
    const BOARD_TOP: f32 = 5.2;
    const TEXT_OUT: f32 = 0.02;
    const TEXT_HALF_LENGTH: f32 = 0.9;
    const TEXT_HEIGHT: f32 = 4.75;
    const LETTER_HEIGHT: f32 = 0.6;
    /// The ladder on the land side.
    const LADDER_TOP_OUT: f32 = 1.4;
    const LADDER_FOOT_OUT: f32 = 1.6;
    const LADDER_TOP: f32 = 3.3;
    const LADDER_HALF_WIDTH: f32 = 0.06;
    /// The flag pole at the sea-side corner, and the flag: white over red.
    const POLE_OFFSET: f32 = 1.4;
    const POLE_TOP: f32 = 8.0;
    const POLE_HALF_WIDTH: f32 = 0.05;
    const FLAG_LENGTH: f32 = 1.6;
    const FLAG_TOP_AT_POLE: f32 = 7.9;
    const FLAG_TOP_AT_END: f32 = 7.6;
    const FLAG_MIDDLE_AT_END: f32 = 6.9;
    const FLAG_MIDDLE_AT_POLE: f32 = 7.2;
    const FLAG_BOTTOM_AT_END: f32 = 6.2;
    const FLAG_BOTTOM_AT_POLE: f32 = 6.5;
    const GLOW_OUT: f32 = 1.6;
    const GLOW_HEIGHT: f32 = 4.6;
    const GLOW_HALF_WIDTH: f32 = 2.0;
    const GLOW_HALF_HEIGHT: f32 = 1.8;

    let sea = -inland;
    let along = perp(sea);
    for (x, y) in SQUARE_CORNERS {
        let stilt = point + along * (x * STILT_OFFSET) + sea * (y * STILT_OFFSET);
        mesh.beam(to_3d(stilt, 0.0), to_3d(stilt, STILT_HEIGHT), STILT_HALF_WIDTH, WHITE);
    }
    oriented_box(mesh, point, along, DECK_HALF_SIZE, DECK_HALF_SIZE, STILT_HEIGHT, DECK_TOP, DECK, None);
    oriented_box(mesh, point, along, CABIN_HALF_SIZE, CABIN_HALF_SIZE, DECK_TOP, CABIN_TOP, WOPR_RED, None);
    oriented_box(mesh, point, along, DECK_HALF_SIZE, DECK_HALF_SIZE, CABIN_TOP, ROOF_TOP, WHITE, None);
    let board = point + sea * BOARD_OUT;
    let (left, right) = (board - along * BOARD_HALF_WIDTH, board + along * BOARD_HALF_WIDTH);
    mesh.quad_with_corner_colors([to_3d(left, BOARD_BOTTOM), to_3d(right, BOARD_BOTTOM), to_3d(right, BOARD_TOP), to_3d(left, BOARD_TOP)], [SIGN_BOARD; 4], 0);
    sign_text(mesh, glow, board + sea * TEXT_OUT, sea, TEXT_HALF_LENGTH, TEXT_HEIGHT, LETTER_HEIGHT, "WOPR", WOPR_RED);
    // ladder and flag
    let ladder_top = point + inland * LADDER_TOP_OUT;
    mesh.beam(to_3d(ladder_top + inland * LADDER_FOOT_OUT, 0.0), to_3d(ladder_top, LADDER_TOP), LADDER_HALF_WIDTH, WHITE);
    let pole = point + along * POLE_OFFSET + sea * POLE_OFFSET;
    mesh.beam(to_3d(pole, 0.0), to_3d(pole, POLE_TOP), POLE_HALF_WIDTH, FLAG_POLE);
    let flag_end = pole + along * FLAG_LENGTH;
    let white_half = [to_3d(pole, FLAG_TOP_AT_POLE), to_3d(flag_end, FLAG_TOP_AT_END), to_3d(flag_end, FLAG_MIDDLE_AT_END), to_3d(pole, FLAG_MIDDLE_AT_POLE)];
    mesh.quad(white_half, WHITE);
    mesh.quad([white_half[3], white_half[2], to_3d(flag_end, FLAG_BOTTOM_AT_END), to_3d(pole, FLAG_BOTTOM_AT_POLE)], WOPR_RED);
    /// The floodlight on the tower's sea side: in its hue times this bright.
    const TOWER_LIGHT_BRIGHTNESS: f32 = 2.0;
    let lit = to_3d(point + sea * GLOW_OUT, GLOW_HEIGHT);
    glow.glow_fan(lit, Vec3::new(along.x, 0.0, along.y) * GLOW_HALF_WIDTH, Vec3::Y * GLOW_HALF_HEIGHT, TOWER_GLOW, MATERIAL_POOL);
    glow.light(Light::floodlight(lit, Vec3::new(sea.x, 0.0, sea.y), GLOW_HALF_WIDTH, GLOW_HALF_HEIGHT, 0.0, TOWER_GLOW, TOWER_LIGHT_BRIGHTNESS));
}

const BAR_DECK: [u8; 3] = [168, 120, 84];
const BAR_POST: [u8; 3] = [120, 86, 60];
const STRAW: [u8; 3] = [214, 180, 110];
const BAR_COUNTER: [u8; 3] = [96, 60, 40];
const BAR_TOP: [u8; 3] = [236, 220, 190];
const BAR_GLOW: [u8; 3] = [70, 44, 30];
/// The bar's name, chosen by its stop along the coast.
const BAR_NAMES: [&str; 5] = ["BEACH BAR", "TIKI BAR", "MOJITO", "COCKTAIL BAR", "DRINK BAR"];

/// A tiki beach bar along `direction`: a thatched roof on posts over a bar counter facing the
/// sea, with stools, a neon sign, bulbs round the eaves and a giant ice cream beside it.
fn beach_bar(mesh: &mut MeshBuilder, glow: &mut MeshBuilder, centre: Vec2, direction: Vec2, inland: Vec2, stop: u32) {
    const HALF_LENGTH: f32 = 4.0;
    const HALF_WIDTH: f32 = 3.0;
    const DECK_MARGIN: f32 = 0.5;
    const DECK_HEIGHT: f32 = 0.35;
    const POST_TOP: f32 = 3.2;
    const POST_HALF_WIDTH: f32 = 0.12;
    /// The thatched roof: a low pyramid reaching past the posts.
    const ROOF_OVERHANG: f32 = 1.0;
    const EAVES_HEIGHT: f32 = 3.0;
    const ROOF_APEX: f32 = 5.6;
    /// The counter near the sea side, its top, and stools in front of it.
    const COUNTER_INSET: f32 = 0.6;
    const COUNTER_HALF_WIDTH: f32 = 0.45;
    const COUNTER_TOP: f32 = 1.45;
    const TOP_INSET: f32 = 0.4;
    const TOP_HALF_WIDTH: f32 = 0.6;
    const TOP_TOP: f32 = 1.55;
    const STOOLS_EACH_SIDE: i32 = 2;
    const STOOL_SPACING: f32 = 1.4;
    const STOOL_OUT: f32 = 1.3;
    const STOOL_RADIUS: f32 = 0.25;
    const STOOL_SEAT_BOTTOM: f32 = 0.75;
    const STOOL_SEAT_TOP: f32 = 0.85;
    const STOOL_LEG_HALF_WIDTH: f32 = 0.04;
    /// Spreads the stools' seats over the loud colours.
    const STOOL_COLOR_STEP: f32 = 0.19;
    /// The sign under the eaves on the sea side.
    const SIGN_OUT: f32 = 1.05;
    const SIGN_HEIGHT: f32 = 2.75;
    const SIGN_LETTER_HEIGHT: f32 = 0.8;
    /// Bulbs round the eaves.
    const BULBS_PER_SIDE: usize = 10;
    const BULB_HEIGHT: f32 = 2.9;
    const BULB_HALF_SIZE: f32 = 0.08;
    const GLOW_HEIGHT: f32 = 0.6;
    const GLOW_EXTRA: f32 = 4.0;
    /// The giant ice cream past the bar's end, towards the sea.
    const ICE_CREAM_BEYOND_END: f32 = 2.2;
    const ICE_CREAM_INSET: f32 = 0.5;
    const ICE_CREAM_SCALE: f32 = 0.7;

    let sea = -inland;
    oriented_box(mesh, centre, direction, HALF_LENGTH + DECK_MARGIN, HALF_WIDTH + DECK_MARGIN, 0.0, DECK_HEIGHT, BAR_DECK, None);
    for (x, y) in SQUARE_CORNERS {
        let post = centre + direction * (x * HALF_LENGTH) + sea * (y * HALF_WIDTH);
        mesh.beam(to_3d(post, DECK_HEIGHT), to_3d(post, POST_TOP), POST_HALF_WIDTH, BAR_POST);
    }
    // thatched roof: a low pyramid in straw
    let apex = to_3d(centre, ROOF_APEX);
    let (roof_half_length, roof_half_width) = (HALF_LENGTH + ROOF_OVERHANG, HALF_WIDTH + ROOF_OVERHANG);
    let eaves = [
        centre + direction * roof_half_length + sea * roof_half_width,
        centre - direction * roof_half_length + sea * roof_half_width,
        centre - direction * roof_half_length - sea * roof_half_width,
        centre + direction * roof_half_length - sea * roof_half_width,
    ];
    for index in 0..4 {
        let (start, end) = (to_3d(eaves[index], EAVES_HEIGHT), to_3d(eaves[(index + 1) % 4], EAVES_HEIGHT));
        let normal = (end - start).cross(apex - start).normalize_or_zero();
        let upward = if normal.y < 0.0 { -normal } else { normal };
        mesh.triangle(start, end, apex, shade(STRAW, upward));
    }
    // bar counter facing the sea, stools and the sign
    let counter = centre + sea * (HALF_WIDTH - COUNTER_INSET);
    oriented_box(mesh, counter, direction, HALF_LENGTH - COUNTER_INSET, COUNTER_HALF_WIDTH, DECK_HEIGHT, COUNTER_TOP, BAR_COUNTER, None);
    oriented_box(mesh, counter, direction, HALF_LENGTH - TOP_INSET, TOP_HALF_WIDTH, COUNTER_TOP, TOP_TOP, BAR_TOP, None);
    for stool in -STOOLS_EACH_SIDE..=STOOLS_EACH_SIDE {
        let seat = counter + direction * (stool as f32 * STOOL_SPACING) + sea * STOOL_OUT;
        mesh.frustum(seat, STOOL_RADIUS, STOOL_RADIUS, STOOL_SEAT_BOTTOM, STOOL_SEAT_TOP, 8, 0.0, pick(&LOUD, stool as f32 * STOOL_COLOR_STEP + 0.5), None);
        mesh.beam(to_3d(seat, DECK_HEIGHT), to_3d(seat, STOOL_SEAT_BOTTOM), STOOL_LEG_HALF_WIDTH, STEEL);
    }
    let name = BAR_NAMES[stop as usize % BAR_NAMES.len()];
    let sign = centre + sea * (HALF_WIDTH + SIGN_OUT);
    sign_text(mesh, glow, sign, sea, HALF_LENGTH, SIGN_HEIGHT, SIGN_LETTER_HEIGHT, name, pick(&SIGN_COLORS, hash_at(centre, 102)));
    // bulbs round the eaves
    for side in 0..4 {
        let (start, end) = (eaves[side], eaves[(side + 1) % 4]);
        for bulb in 0..BULBS_PER_SIDE {
            let position = to_3d(start + (end - start) * (bulb as f32 / BULBS_PER_SIDE as f32), BULB_HEIGHT);
            mesh.glow_box(position - Vec3::splat(BULB_HALF_SIZE), position + Vec3::splat(BULB_HALF_SIZE), BULBS[(side * BULBS_PER_SIDE + bulb) % 5]);
        }
    }
    glow.glow_fan(
        to_3d(centre, GLOW_HEIGHT),
        Vec3::new(direction.x, 0.0, direction.y) * (HALF_LENGTH + GLOW_EXTRA),
        Vec3::new(sea.x, 0.0, sea.y) * (HALF_WIDTH + GLOW_EXTRA),
        BAR_GLOW,
        MATERIAL_POOL,
    );
    /// The bulbs' light on the sand on the sea side: from this far out past the bar, in the
    /// glow's hue times this bright, reaching this far (m) in a cone of this half angle
    /// (radians).
    const BAR_LIGHT_OUT: f32 = 0.5;
    const BAR_LIGHT_BRIGHTNESS: f32 = 2.5;
    const BAR_LIGHT_RANGE: f32 = 12.0;
    const BAR_LIGHT_CONE: f32 = 1.3;
    let lamp = to_3d(centre + sea * (HALF_WIDTH + BAR_LIGHT_OUT), BULB_HEIGHT);
    glow.light(Light::aimed(lamp, Vec3::NEG_Y, BAR_GLOW, BAR_LIGHT_BRIGHTNESS, BAR_LIGHT_RANGE, BAR_LIGHT_CONE));
    ice_cream(mesh, glow, centre + direction * (HALF_LENGTH + ICE_CREAM_BEYOND_END) + sea * (HALF_WIDTH - ICE_CREAM_INSET), 0.0, ICE_CREAM_SCALE);
}
