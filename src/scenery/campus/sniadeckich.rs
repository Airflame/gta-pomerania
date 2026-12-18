//! The main campus at Śniadeckich 2: the main building (slabs A and C with the entrance
//! pavilion B), the pavilions D-I with their footbridges, and the sports hall next door.

use super::parts::*;
use crate::geometry;
use crate::render::{shade, to_3d, Facade, Light, MeshBuilder, MATERIAL_GLOW, MATERIAL_POOL};
use crate::scenery::buildings::{normalise, out_normal};
use crate::scenery::lettering::{lettering, sign_band};
use crate::scenery::shapes::{clip_half_plane, offset_ring, oriented_box, Frame};
use crate::world::perp;
use macroquad::math::{Vec2, Vec3};

const MAIN_FLOOR_HEIGHT: f32 = 3.4;
const MAIN_FLOORS: f32 = 8.0;
/// Where the entrance pavilion B meets the slabs, from the outline's north and south ends, m
/// (see `main_building`).
const NORTH_CUT_FROM_END: f32 = 39.2;
const SOUTH_CUT_FROM_END: f32 = 38.25;
/// A's gold-glazed stair strip: this share of the front's length south of its middle, standing
/// this far out, this wide and deep, rising this far above the roof.
const STAIR_STRIP_SOUTH_SHARE: f32 = 0.28;
const STAIR_STRIP_OUT: f32 = 0.25;
const STAIR_STRIP_HALF_WIDTH: f32 = 1.6;
const STAIR_STRIP_HALF_DEPTH: f32 = 0.35;
const STAIR_STRIP_ABOVE_ROOF: f32 = 0.6;
/// The lift machine room on A's roof.
const MACHINE_ROOM_HALF_LENGTH: f32 = 3.0;
const MACHINE_ROOM_HALF_WIDTH: f32 = 2.2;
const MACHINE_ROOM_HEIGHT: f32 = 2.6;
/// C's colour bands: green-grey up to floor 4, pale yellow, green-grey from floor 5 to 6, then
/// pale yellow.
const FIRST_YELLOW_FLOOR: f32 = 4.0;
const SECOND_GREEN_FLOOR: f32 = 5.0;
const SECOND_YELLOW_FLOOR: f32 = 6.0;
/// The name on C's north facade: its height below the roof and its letter height.
const NORTH_SIGN_BELOW_ROOF: f32 = 1.4;
const NORTH_SIGN_LETTER_HEIGHT: f32 = 1.5;
/// C's glazed stair shaft on the front.
const STAIR_SHAFT_OUT: f32 = 0.3;
const STAIR_SHAFT_HALF_WIDTH: f32 = 1.8;
const STAIR_SHAFT_HALF_DEPTH: f32 = 0.7;
const STAIR_SHAFT_ABOVE_ROOF: f32 = 2.4;
const STAIR_SHAFT_COLOR: [u8; 3] = [92, 112, 140];
/// The antennas stand this far behind the middle of C's roof.
const ANTENNAS_BEHIND: f32 = 4.0;
const SLAB_PARAPET_HEIGHT: f32 = 0.8;
/// A soft floodlight on the slabs' fronts.
const SLAB_FLOODLIGHT_OUT: f32 = 12.0;
const SLAB_FLOODLIGHT_HEIGHT_SHARE: f32 = 0.45;
const SLAB_FLOODLIGHT_HALF_WIDTH: f32 = 14.0;
const SLAB_FLOODLIGHT_HALF_HEIGHT_SHARE: f32 = 0.5;
const SLAB_FLOODLIGHT_COLOR: [u8; 3] = [26, 22, 34];
/// The floodlight's light on the slab: in its hue times this bright.
const SLAB_FLOODLIGHT_BRIGHTNESS: f32 = 1.8;

/// The main building. The OSM outline covers both slabs and the pavilion between them. Split it
/// along the building's own wall grid where B meets the slabs: the walls between them stand
/// 39.6 m from the north end and 38.6 m from the south end (measured from the outline). The cuts
/// go 0.35-0.4 m into the slabs: the OSM walls there wobble by up to 10 cm, and a cut inside
/// that wobble would split a wall lengthwise into a full-height sliver. B owns the steps where
/// it meets the slabs.
pub(super) fn main_building(mesh: &mut MeshBuilder, glow: &mut MeshBuilder, outer: &[Vec2]) {
    // the axis points south, towards slab A
    let mut axis = wall_axis(outer);
    if axis.y < 0.0 {
        axis = -axis;
    }
    let front_direction = perp(axis); // west-south-west, the front with the entrance plaza
    let (lowest, highest) = geometry::extent(outer, axis);
    let (north_cut, south_cut) = (lowest + NORTH_CUT_FROM_END, highest - SOUTH_CUT_FROM_END);
    let slab_c = clip_half_plane(outer, axis, north_cut);
    let slab_a = clip_half_plane(outer, -axis, -south_cut);
    let pavilion_b = clip_half_plane(&clip_half_plane(outer, -axis, -north_cut), axis, south_cut);
    let height = MAIN_FLOORS * MAIN_FLOOR_HEIGHT;

    for (ring, is_a) in [(&slab_a, true), (&slab_c, false)] {
        let Some((ring, _, _)) = normalise(ring, &[]) else { continue };
        // red ground floor, cream upper floors
        walls(mesh, &ring, 0.0, MAIN_FLOOR_HEIGHT, PLINTH_RED, Facade::Brick, MAIN_FLOOR_HEIGHT);
        let roof_centre = geometry::centroid(&ring);
        let (front_start, front_end) = facing_edge(&ring, front_direction);
        let along = (front_end - front_start).normalize_or_zero();
        let front = out_normal(front_start, front_end);
        if is_a {
            // cream, with a gold-glazed stair strip on the front near the south end
            walls(mesh, &ring, MAIN_FLOOR_HEIGHT, height, CREAM, Facade::Prefab, MAIN_FLOOR_HEIGHT);
            let toward_south = if along.dot(axis) > 0.0 { along } else { -along };
            let strip = (front_start + front_end) * 0.5 + toward_south * (front_start.distance(front_end) * STAIR_STRIP_SOUTH_SHARE) + front * STAIR_STRIP_OUT;
            oriented_box(mesh, strip, along, STAIR_STRIP_HALF_WIDTH, STAIR_STRIP_HALF_DEPTH, MAIN_FLOOR_HEIGHT, height + STAIR_STRIP_ABOVE_ROOF, GOLD_GLASS, Some(Facade::Glass));
            oriented_box(mesh, roof_centre, axis, MACHINE_ROOM_HALF_LENGTH, MACHINE_ROOM_HALF_WIDTH, height, height + MACHINE_ROOM_HEIGHT, CREAM, None);
        } else {
            // pale yellow, with a green-grey band and lower floors, the name in gold letters on
            // the north facade, a glazed stair shaft on the front and antennas on the roof
            walls(mesh, &ring, MAIN_FLOOR_HEIGHT, FIRST_YELLOW_FLOOR * MAIN_FLOOR_HEIGHT, GREEN_GREY, Facade::Prefab, MAIN_FLOOR_HEIGHT);
            walls(mesh, &ring, FIRST_YELLOW_FLOOR * MAIN_FLOOR_HEIGHT, SECOND_GREEN_FLOOR * MAIN_FLOOR_HEIGHT, PALE_YELLOW, Facade::Prefab, MAIN_FLOOR_HEIGHT);
            walls(mesh, &ring, SECOND_GREEN_FLOOR * MAIN_FLOOR_HEIGHT, SECOND_YELLOW_FLOOR * MAIN_FLOOR_HEIGHT, GREEN_GREY, Facade::Prefab, MAIN_FLOOR_HEIGHT);
            walls(mesh, &ring, SECOND_YELLOW_FLOOR * MAIN_FLOOR_HEIGHT, height, PALE_YELLOW, Facade::Prefab, MAIN_FLOOR_HEIGHT);
            let (north_start, north_end) = facing_edge(&ring, -axis);
            sign_band(mesh, glow, north_start, north_end, height - NORTH_SIGN_BELOW_ROOF, NORTH_SIGN_LETTER_HEIGHT, NAME, SIGN_GOLD, PALE_YELLOW);
            let shaft = (front_start + front_end) * 0.5 + front * STAIR_SHAFT_OUT;
            oriented_box(mesh, shaft, along, STAIR_SHAFT_HALF_WIDTH, STAIR_SHAFT_HALF_DEPTH, MAIN_FLOOR_HEIGHT, height + STAIR_SHAFT_ABOVE_ROOF, STAIR_SHAFT_COLOR, Some(Facade::Glass));
            antennas(mesh, glow, roof_centre - front * ANTENNAS_BEHIND, axis, height);
        }
        roof(mesh, &ring, &[], height, ROOF_GREY);
        parapet(mesh, &ring, height, SLAB_PARAPET_HEIGHT, if is_a { CREAM } else { PALE_YELLOW });
        let lit = to_3d(roof_centre + front_direction * SLAB_FLOODLIGHT_OUT, height * SLAB_FLOODLIGHT_HEIGHT_SHARE);
        let half_height = height * SLAB_FLOODLIGHT_HALF_HEIGHT_SHARE;
        glow.glow_fan(lit, Vec3::new(axis.x, 0.0, axis.y) * SLAB_FLOODLIGHT_HALF_WIDTH, Vec3::Y * half_height, SLAB_FLOODLIGHT_COLOR, MATERIAL_POOL);
        let out = Vec3::new(front_direction.x, 0.0, front_direction.y);
        glow.light(Light::floodlight(lit, out, SLAB_FLOODLIGHT_HALF_WIDTH, half_height, 0.0, SLAB_FLOODLIGHT_COLOR, SLAB_FLOODLIGHT_BRIGHTNESS));
    }

    if let Some((ring, _, _)) = normalise(&pavilion_b, &[]) {
        let on_cut = |point: Vec2| (point.dot(axis) - north_cut).abs() < 0.02 || (point.dot(axis) - south_cut).abs() < 0.02;
        entrance_pavilion(mesh, glow, &ring, front_direction, &|start, end| on_cut(start) && on_cut(end));
    }
}

const PAVILION_HEIGHT: f32 = 8.4;
const PAVILION_FLOOR_HEIGHT: f32 = 4.2;
const PAVILION_PARAPET_HEIGHT: f32 = 0.5;
const PAVILION_PARAPET_COLOR: [u8; 3] = [86, 90, 102];
/// The sign box above the entrance: a share of the front long, standing this far out.
const SIGN_BOX_SHARE: f32 = 0.46;
const SIGN_BOX_OUT: f32 = 0.25;
const SIGN_BOX_HALF_DEPTH: f32 = 0.2;
const SIGN_BOX_BOTTOM: f32 = 4.7;
const SIGN_BOX_TOP: f32 = 8.2;
const SIGN_BOX_COLOR: [u8; 3] = [44, 48, 60];
/// The name in white letters just in front of the box face (0.45 m out from the wall).
const NAME_OFFSET: f32 = 0.36;
const NAME_HEIGHT: f32 = 7.25;
const NAME_LETTER_HEIGHT: f32 = 1.2;
/// The blue "REKRUTACJA" board under it.
const BOARD_OUT: f32 = 0.47;
const BOARD_HALF_WIDTH: f32 = 3.6;
const BOARD_BOTTOM: f32 = 5.05;
const BOARD_TOP: f32 = 6.35;
const BOARD_COLOR: [u8; 3] = [34, 86, 196];
const BOARD_TEXT_OFFSET: f32 = 0.38;
const BOARD_TEXT_HEIGHT: f32 = 5.7;
const BOARD_LETTER_HEIGHT: f32 = 0.85;
const BOARD_TEXT_COLOR: [u8; 3] = [255, 255, 255];
/// Fairy lights along the top of the box, this far apart.
const FAIRY_LIGHTS_OUT: f32 = 0.5;
const FAIRY_LIGHTS_HEIGHT: f32 = 8.35;
const FAIRY_LIGHT_SPACING: f32 = 0.7;
const FAIRY_LIGHT_HALF_SIZE: f32 = 0.07;
const FAIRY_LIGHT_COLOR: [u8; 3] = [236, 244, 255];
/// The glass canopy on slender columns: a share of the front long (at most a maximum), this
/// deep, clear of the wall so that their faces do not fight.
const CANOPY_LENGTH_SHARE: f32 = 0.34;
const CANOPY_MAX_HALF_LENGTH: f32 = 9.0;
const CANOPY_HALF_DEPTH: f32 = 3.6;
const CANOPY_WALL_GAP: f32 = 0.1;
const CANOPY_BOTTOM: f32 = 4.2;
const CANOPY_TOP: f32 = 4.45;
const CANOPY_COLOR: [u8; 3] = [150, 186, 206];
const CANOPY_COLUMNS: [f32; 4] = [-1.0, -0.33, 0.33, 1.0];
const CANOPY_COLUMN_INSET: f32 = 0.3;
const CANOPY_COLUMN_HALF_WIDTH: f32 = 0.1;
/// Warm light from the glazed lobby onto the plaza and on the front.
const PLAZA_LIGHT_OUT: f32 = 3.0;
const PLAZA_LIGHT_HEIGHT: f32 = 0.4;
const PLAZA_LIGHT_DEPTH: f32 = 5.0;
const PLAZA_LIGHT_COLOR: [u8; 3] = [70, 58, 40];
const FRONT_LIGHT_OUT: f32 = 0.5;
const FRONT_LIGHT_HEIGHT: f32 = 4.0;
const FRONT_LIGHT_HALF_HEIGHT: f32 = 3.5;
const FRONT_LIGHT_COLOR: [u8; 3] = [40, 36, 30];
/// The light out of a glazed lobby or foyer onto the ground in front: from this high and this far
/// out (m), aimed down by this much (per unit out), in the pool's hue times this bright, reaching
/// this far (m) in a cone of this half angle (radians).
const LOBBY_LIGHT_HEIGHT: f32 = 3.5;
const LOBBY_LIGHT_OUT: f32 = 0.5;
const LOBBY_LIGHT_DIP: f32 = 0.8;
const LOBBY_LIGHT_BRIGHTNESS: f32 = 2.0;
const LOBBY_LIGHT_RANGE: f32 = 14.0;
const LOBBY_LIGHT_CONE: f32 = 1.1;
/// The floodlight on the stair tower: in its hue times this bright.
const STAIR_TOWER_LIGHT_BRIGHTNESS: f32 = 2.0;

/// B: the low dark-glass entrance pavilion with the lit sign and a glass canopy. `on_cut` tells
/// the edges where it meets the slabs (no parapet there).
fn entrance_pavilion(mesh: &mut MeshBuilder, glow: &mut MeshBuilder, ring: &[Vec2], front_direction: Vec2, on_cut: &dyn Fn(Vec2, Vec2) -> bool) {
    walls(mesh, ring, 0.0, PAVILION_HEIGHT, DARK_GLASS, Facade::Glass, PAVILION_FLOOR_HEIGHT);
    roof(mesh, ring, &[], PAVILION_HEIGHT, ROOF_GREY);
    parapet_except(mesh, ring, PAVILION_HEIGHT, PAVILION_PARAPET_HEIGHT, PAVILION_PARAPET_COLOR, on_cut);
    let (front_start, front_end) = front_span(ring, front_direction);
    let along = (front_end - front_start).normalize_or_zero();
    let normal = out_normal(front_start, front_end);
    let middle = (front_start + front_end) * 0.5;
    let length = front_start.distance(front_end);
    // sign box above the entrance: the name in white letters, under it the blue
    // "REKRUTACJA" board, and fairy lights along the top
    oriented_box(mesh, middle + normal * SIGN_BOX_OUT, along, length * SIGN_BOX_SHARE, SIGN_BOX_HALF_DEPTH, SIGN_BOX_BOTTOM, SIGN_BOX_TOP, SIGN_BOX_COLOR, None);
    lettering(mesh, glow, front_start + normal * NAME_OFFSET, front_end + normal * NAME_OFFSET, NAME_HEIGHT, NAME_LETTER_HEIGHT, NAME, SIGN_WHITE);
    let board = to_3d(middle + normal * BOARD_OUT, 0.0);
    let (along_3d, up) = (Vec3::new(along.x, 0.0, along.y), Vec3::Y);
    mesh.quad_with_corner_colors(
        [
            board + along_3d * BOARD_HALF_WIDTH + up * BOARD_BOTTOM,
            board - along_3d * BOARD_HALF_WIDTH + up * BOARD_BOTTOM,
            board - along_3d * BOARD_HALF_WIDTH + up * BOARD_TOP,
            board + along_3d * BOARD_HALF_WIDTH + up * BOARD_TOP,
        ],
        [BOARD_COLOR; 4],
        MATERIAL_GLOW,
    );
    lettering(mesh, glow, front_start + normal * BOARD_TEXT_OFFSET, front_end + normal * BOARD_TEXT_OFFSET, BOARD_TEXT_HEIGHT, BOARD_LETTER_HEIGHT, "REKRUTACJA", BOARD_TEXT_COLOR);
    let mut offset = -length * SIGN_BOX_SHARE;
    while offset <= length * SIGN_BOX_SHARE {
        let light = to_3d(middle + normal * FAIRY_LIGHTS_OUT + along * offset, FAIRY_LIGHTS_HEIGHT);
        mesh.glow_box(light - Vec3::splat(FAIRY_LIGHT_HALF_SIZE), light + Vec3::splat(FAIRY_LIGHT_HALF_SIZE), FAIRY_LIGHT_COLOR);
        offset += FAIRY_LIGHT_SPACING;
    }
    // glass canopy on slender columns
    let canopy_half_length = (length * CANOPY_LENGTH_SHARE).min(CANOPY_MAX_HALF_LENGTH);
    let canopy = middle + normal * (CANOPY_HALF_DEPTH + CANOPY_WALL_GAP);
    oriented_box(mesh, canopy, along, canopy_half_length, CANOPY_HALF_DEPTH, CANOPY_BOTTOM, CANOPY_TOP, CANOPY_COLOR, None);
    for share in CANOPY_COLUMNS {
        let column = canopy + along * (canopy_half_length * share) + normal * (CANOPY_HALF_DEPTH - CANOPY_COLUMN_INSET);
        mesh.beam(to_3d(column, 0.0), to_3d(column, CANOPY_BOTTOM), CANOPY_COLUMN_HALF_WIDTH, STEEL);
    }
    // warm light from the glazed lobby onto the plaza
    let (along_light, normal_3d) = (Vec3::new(along.x, 0.0, along.y) * (length * 0.5), Vec3::new(normal.x, 0.0, normal.y));
    glow.glow_fan(to_3d(middle + normal * PLAZA_LIGHT_OUT, PLAZA_LIGHT_HEIGHT), along_light, normal_3d * PLAZA_LIGHT_DEPTH, PLAZA_LIGHT_COLOR, MATERIAL_POOL);
    glow.glow_fan(to_3d(middle + normal * FRONT_LIGHT_OUT, FRONT_LIGHT_HEIGHT), along_light, Vec3::Y * FRONT_LIGHT_HALF_HEIGHT, FRONT_LIGHT_COLOR, MATERIAL_POOL);
    glow.light(lobby_light(middle, normal, PLAZA_LIGHT_COLOR));
}

/// Pavilions have this many floors (H and I one more) of this height.
const PAVILION_FLOORS: f32 = 3.0;
const TALL_PAVILION_FLOORS: f32 = 4.0;
const PAVILION_STOREY: f32 = 3.8;
const PAVILION_ROOF_PARAPET_HEIGHT: f32 = 0.6;
const WHITE_PARAPET: [u8; 3] = [214, 216, 220];
/// The maroon roof band: along the middle, ending this far from the ends (at least this long),
/// a share of the width wide, this high.
const ROOF_BAND_END_MARGIN: f32 = 4.0;
const ROOF_BAND_MIN_HALF_LENGTH: f32 = 2.0;
const ROOF_BAND_WIDTH_SHARE: f32 = 0.34;
const ROOF_BAND_HEIGHT: f32 = 0.9;
/// The dark grey cladding strip, this far from one end, reaching this far above the roof.
const CLADDING_FROM_END: f32 = 4.0;
const CLADDING_HALF_WIDTH: f32 = 2.0;
const CLADDING_OUT: f32 = 0.15;
const CLADDING_ABOVE_ROOF: f32 = 0.3;
/// The glazed stair tower at the other end, against the side.
const STAIR_TOWER_FROM_END: f32 = 3.2;
const STAIR_TOWER_OUT: f32 = 0.3;
const STAIR_TOWER_HALF_LENGTH: f32 = 2.4;
const STAIR_TOWER_HALF_DEPTH: f32 = 1.1;
const STAIR_TOWER_ABOVE_ROOF: f32 = 1.6;
const STAIR_TOWER_GLOW_OUT: f32 = 1.5;
const STAIR_TOWER_GLOW_HALF_WIDTH: f32 = 3.5;
const STAIR_TOWER_GLOW_HEIGHT_SHARE: f32 = 0.55;
const STAIR_TOWER_GLOW_COLOR: [u8; 3] = [30, 52, 74];
/// The steel frame with air-handling units on the roof, at these shares of the half length
/// (towards the cladding end) and width; its half sizes and height, the beams' half widths, the
/// units' size.
const PLANT_FRAME_ALONG_SHARE: f32 = 0.45;
const PLANT_FRAME_ACROSS_SHARE: f32 = 0.55;
const PLANT_FRAME_HALF_LENGTH: f32 = 4.0;
const PLANT_FRAME_HALF_WIDTH: f32 = 2.4;
const PLANT_FRAME_HEIGHT: f32 = 2.8;
const PLANT_FRAME_POST_HALF_WIDTH: f32 = 0.08;
const PLANT_FRAME_BEAM_HALF_WIDTH: f32 = 0.07;
const PLANT_FRAME_RAFTER_HALF_WIDTH: f32 = 0.04;
/// Rafters across the frame, at this many to either side of the middle.
const PLANT_FRAME_RAFTERS: i32 = 3;
const PLANT_FRAME_RAFTER_SPACING_DIVISOR: f32 = 3.5;
const AIR_HANDLER_OFFSET: f32 = 1.8;
const AIR_HANDLER_HALF_LENGTH: f32 = 1.0;
const AIR_HANDLER_HALF_WIDTH: f32 = 0.9;
const AIR_HANDLER_HEIGHT: f32 = 1.5;
const AIR_HANDLER_COLOR: [u8; 3] = [206, 208, 214];

/// The pavilions D-I: colours from the campus illustration and photographs.
pub(super) fn pavilion(mesh: &mut MeshBuilder, glow: &mut MeshBuilder, outer: &[Vec2], holes: &[Vec<Vec2>], letter: char, levels: Option<f32>) {
    let floors = levels.unwrap_or(if matches!(letter, 'H' | 'I') { TALL_PAVILION_FLOORS } else { PAVILION_FLOORS });
    let storey = PAVILION_STOREY;
    let height = floors * storey;
    let (wall, facade) = match letter {
        'E' => (TIMBER, Facade::Modernist),
        'G' | 'I' => (ORANGE, Facade::Modernist),
        _ => (WHITE, Facade::Prefab),
    };
    // H stands on a dark ground floor
    let bottom = if letter == 'H' {
        walls(mesh, outer, 0.0, storey, DARK_GREY, Facade::Glass, storey);
        storey
    } else {
        0.0
    };
    walls(mesh, outer, bottom, height, wall, facade, storey);
    for hole in holes {
        walls(mesh, hole, 0.0, height, wall, facade, storey);
    }
    roof(mesh, outer, holes, height, ROOF_GREY);
    parapet(mesh, outer, height, PAVILION_ROOF_PARAPET_HEIGHT, if wall == WHITE { WHITE_PARAPET } else { wall });
    let frame = Frame::of(outer);
    let (half_length, half_width) = (frame.half_length, frame.half_width);
    // maroon roof band (roof:colour on E and F; the illustration shows it on all six)
    let band_half_length = (half_length - ROOF_BAND_END_MARGIN).max(ROOF_BAND_MIN_HALF_LENGTH);
    oriented_box(mesh, frame.centre, frame.axis, band_half_length, half_width * ROOF_BAND_WIDTH_SHARE, height, height + ROOF_BAND_HEIGHT, MAROON, None);
    // dark grey cladding strip and a glazed stair tower at one corner
    let cladding = frame.point(-half_length + CLADDING_FROM_END, 0.0);
    oriented_box(mesh, cladding, frame.axis, CLADDING_HALF_WIDTH, half_width + CLADDING_OUT, 0.0, height + CLADDING_ABOVE_ROOF, DARK_GREY, None);
    let tower = frame.point(half_length - STAIR_TOWER_FROM_END, -half_width - STAIR_TOWER_OUT);
    oriented_box(mesh, tower, frame.axis, STAIR_TOWER_HALF_LENGTH, STAIR_TOWER_HALF_DEPTH, 0.0, height + STAIR_TOWER_ABOVE_ROOF, STAIR_GLASS, Some(Facade::Glass));
    let lit = to_3d(tower - frame.across * STAIR_TOWER_GLOW_OUT, height * 0.5);
    let half_height = height * STAIR_TOWER_GLOW_HEIGHT_SHARE;
    glow.glow_fan(lit, Vec3::new(frame.axis.x, 0.0, frame.axis.y) * STAIR_TOWER_GLOW_HALF_WIDTH, Vec3::Y * half_height, STAIR_TOWER_GLOW_COLOR, MATERIAL_POOL);
    let out = -Vec3::new(frame.across.x, 0.0, frame.across.y);
    glow.light(Light::floodlight(lit, out, STAIR_TOWER_GLOW_HALF_WIDTH, half_height, 0.0, STAIR_TOWER_GLOW_COLOR, STAIR_TOWER_LIGHT_BRIGHTNESS));
    // steel frame with air-handling units on the roof
    let plant = frame.point(-half_length * PLANT_FRAME_ALONG_SHARE, half_width * PLANT_FRAME_ACROSS_SHARE);
    let across = perp(frame.axis);
    let (frame_half_length, frame_half_width, top) = (PLANT_FRAME_HALF_LENGTH, PLANT_FRAME_HALF_WIDTH, height + PLANT_FRAME_HEIGHT);
    let corners = [
        plant - frame.axis * frame_half_length - across * frame_half_width,
        plant + frame.axis * frame_half_length - across * frame_half_width,
        plant + frame.axis * frame_half_length + across * frame_half_width,
        plant - frame.axis * frame_half_length + across * frame_half_width,
    ];
    for index in 0..4 {
        mesh.beam(to_3d(corners[index], height), to_3d(corners[index], top), PLANT_FRAME_POST_HALF_WIDTH, STEEL);
        mesh.beam(to_3d(corners[index], top), to_3d(corners[(index + 1) % 4], top), PLANT_FRAME_BEAM_HALF_WIDTH, STEEL);
    }
    for rafter in -PLANT_FRAME_RAFTERS..=PLANT_FRAME_RAFTERS {
        let point = plant + frame.axis * (rafter as f32 * frame_half_length / PLANT_FRAME_RAFTER_SPACING_DIVISOR);
        mesh.beam(to_3d(point - across * frame_half_width, top), to_3d(point + across * frame_half_width, top), PLANT_FRAME_RAFTER_HALF_WIDTH, STEEL);
    }
    let unit_half_size = Vec3::new(AIR_HANDLER_HALF_LENGTH, 0.0, AIR_HANDLER_HALF_WIDTH);
    for sign in [-1.0f32, 1.0] {
        let unit = plant + frame.axis * (sign * AIR_HANDLER_OFFSET);
        mesh.cuboid(to_3d(unit, height) - unit_half_size, to_3d(unit, height + AIR_HANDLER_HEIGHT) + unit_half_size, AIR_HANDLER_COLOR, true);
    }
}

/// The footbridge is shrunk by this much, so that its ends do not lie in the pavilion walls
/// (z-fighting).
const FOOTBRIDGE_SHRINK: f32 = 0.12;
/// It spans the first floor.
const FOOTBRIDGE_BOTTOM: f32 = 3.8;
const FOOTBRIDGE_TOP: f32 = 7.6;
const FOOTBRIDGE_GLASS: [u8; 3] = [206, 214, 222];
const FOOTBRIDGE_ROOF: [u8; 3] = [176, 180, 190];
const FOOTBRIDGE_UNDERSIDE: [u8; 3] = [150, 150, 160];
/// Timber trusses on sides at least this long, in diagonals about this long, this far off the
/// glass and short of the floor and roof.
const MIN_TRUSS_SIDE: f32 = 4.0;
const TRUSS_PANEL_LENGTH: f32 = 3.0;
const TRUSS_OFFSET: f32 = 0.14;
const TRUSS_INSET: f32 = 0.2;
const TRUSS_HALF_WIDTH: f32 = 0.07;
const TRUSS_COLOR: [u8; 3] = [182, 128, 72];

/// A glazed footbridge between pavilions, one storey above the ground, with diagonal timber
/// trusses.
pub(super) fn footbridge(mesh: &mut MeshBuilder, outer: &[Vec2]) {
    let outer = &offset_ring(outer, -FOOTBRIDGE_SHRINK);
    let (bottom, top) = (FOOTBRIDGE_BOTTOM, FOOTBRIDGE_TOP);
    walls(mesh, outer, bottom, top, FOOTBRIDGE_GLASS, Facade::Glass, top - bottom);
    roof(mesh, outer, &[], top, FOOTBRIDGE_ROOF);
    let underside = shade(FOOTBRIDGE_UNDERSIDE, -Vec3::Y);
    for triangle in geometry::triangulate(outer, &[]) {
        mesh.triangle(to_3d(triangle[0], bottom), to_3d(triangle[2], bottom), to_3d(triangle[1], bottom), underside);
    }
    let count = outer.len();
    for index in 0..count {
        let (start, end) = (outer[index], outer[(index + 1) % count]);
        let length = start.distance(end);
        if length < MIN_TRUSS_SIDE {
            continue;
        }
        let direction = (end - start) / length;
        let offset = out_normal(start, end) * TRUSS_OFFSET;
        let panels = (length / TRUSS_PANEL_LENGTH).floor() as i32;
        let panel_length = length / panels as f32;
        for panel in 0..panels {
            let (first, second) = (start + direction * (panel as f32 * panel_length) + offset, start + direction * ((panel + 1) as f32 * panel_length) + offset);
            let (low, high) = (bottom + TRUSS_INSET, top - TRUSS_INSET);
            if panel % 2 == 0 {
                mesh.beam(to_3d(first, low), to_3d(second, high), TRUSS_HALF_WIDTH, TRUSS_COLOR);
            } else {
                mesh.beam(to_3d(first, high), to_3d(second, low), TRUSS_HALF_WIDTH, TRUSS_COLOR);
            }
        }
    }
}

/// The glazed ground floor, set this far in, up to where the leaning facade starts; the roof.
const HALL_GROUND_FLOOR_INSET: f32 = 1.8;
const HALL_GROUND_FLOOR_TOP: f32 = 4.5;
const HALL_HEIGHT: f32 = 15.0;
const HALL_GLASS: [u8; 3] = [56, 62, 78];
const HALL_ROOF: [u8; 3] = [120, 122, 132];
const HALL_FACADE: [u8; 3] = [150, 152, 162];
const HALL_SOFFIT: [u8; 3] = [206, 206, 212];
/// Facade elements stand this far off the leaning facade.
const PATTERN_OFFSET: f32 = 0.04;
/// White edges at the bottom and the top of the leaning facade (as shares of its height).
const HALL_EDGES: [(f32, f32); 2] = [(0.0, 0.06), (0.94, 1.0)];
const HALL_EDGE_COLOR: [u8; 3] = [240, 240, 244];
/// The "pixel" pattern: eight rows of rectangles from this share of the height, this far apart
/// and this high, in cells about this long; dark grey runs of 1-3 cells for a share of the
/// cells, red single cells for the next share.
const PATTERN_ROWS: i32 = 8;
const PATTERN_FIRST_ROW: f32 = 0.12;
const PATTERN_ROW_PITCH: f32 = 0.1;
const PATTERN_ROW_HEIGHT: f32 = 0.055;
const PATTERN_CELL_LENGTH: f32 = 1.4;
const DARK_CELL_SHARE: f32 = 0.3;
const RED_CELL_SHARE: f32 = 0.36;
const PATTERN_RED: [u8; 3] = [204, 40, 52];
/// Successive walls hash their cells this far apart.
const PATTERN_HASH_STRIDE: f32 = 7.3;
/// Light spilling from the glazed foyer.
const FOYER_LIGHT_OUT: f32 = 3.0;
const FOYER_LIGHT_HEIGHT: f32 = 0.4;
const FOYER_LIGHT_DEPTH: f32 = 5.0;
const FOYER_LIGHT_COLOR: [u8; 3] = [50, 46, 60];

/// Hala Widowiskowo-Sportowa: a glazed ground floor under an outward-leaning grey facade with a
/// pattern of dark grey and red rectangles, edged in white.
pub(super) fn sports_hall(mesh: &mut MeshBuilder, glow: &mut MeshBuilder, outer: &[Vec2]) {
    let (facade_bottom, top) = (HALL_GROUND_FLOOR_TOP, HALL_HEIGHT);
    let inner = offset_ring(outer, -HALL_GROUND_FLOOR_INSET);
    walls(mesh, &inner, 0.0, facade_bottom, HALL_GLASS, Facade::Glass, facade_bottom);
    roof(mesh, outer, &[], top, HALL_ROOF);
    let count = outer.len();
    let lerp = |from: Vec3, to: Vec3, fraction: f32| from + (to - from) * fraction;
    for index in 0..count {
        let next = (index + 1) % count;
        let (bottom_start, bottom_end) = (to_3d(inner[index], facade_bottom), to_3d(inner[next], facade_bottom));
        let (top_start, top_end) = (to_3d(outer[index], top), to_3d(outer[next], top));
        let length = outer[index].distance(outer[next]);
        if length < 0.2 {
            continue;
        }
        let normal = (bottom_end - bottom_start).cross(top_start - bottom_start).normalize_or_zero();
        let outward = out_normal(outer[index], outer[next]);
        let normal = if normal.dot(Vec3::new(outward.x, 0.0, outward.y)) < 0.0 { -normal } else { normal };
        mesh.quad([bottom_start, bottom_end, top_end, top_start], shade(HALL_FACADE, normal));
        // soffit under the overhang
        mesh.quad([bottom_start, to_3d(outer[index], facade_bottom), to_3d(outer[next], facade_bottom), bottom_end], shade(HALL_SOFFIT, -Vec3::Y));
        // a point of the facade, `along` (0..1) and `up` (0..1)
        let at = |along: f32, up: f32| lerp(lerp(bottom_start, bottom_end, along), lerp(top_start, top_end, along), up) + normal * PATTERN_OFFSET;
        for (low, high) in HALL_EDGES {
            mesh.quad([at(0.0, low), at(1.0, low), at(1.0, high), at(0.0, high)], shade(HALL_EDGE_COLOR, normal));
        }
        // the "pixel" pattern: rows of dark grey and red rectangles
        let cells = (length / PATTERN_CELL_LENGTH).floor().max(1.0) as i32;
        for row in 0..PATTERN_ROWS {
            let (low, high) = (PATTERN_FIRST_ROW + row as f32 * PATTERN_ROW_PITCH, PATTERN_FIRST_ROW + row as f32 * PATTERN_ROW_PITCH + PATTERN_ROW_HEIGHT);
            let mut cell = 0;
            while cell < cells {
                let variant = geometry::hash01(index as f32 * PATTERN_HASH_STRIDE + cell as f32, row as f32, 77);
                let (run, color) = if variant < DARK_CELL_SHARE {
                    (1 + (variant * 10.0) as i32 % 3, DARK_GREY)
                } else if variant < RED_CELL_SHARE {
                    (1, PATTERN_RED)
                } else {
                    cell += 1;
                    continue;
                };
                let (start, end) = (cell as f32 / cells as f32, ((cell + run).min(cells)) as f32 / cells as f32);
                mesh.quad([at(start, low), at(end, low), at(end, high), at(start, high)], shade(color, normal));
                cell += run + 1;
            }
        }
    }
    // light spilling from the glazed foyer
    let (foyer_start, foyer_end) = facing_edge(&inner, Vec2::new(0.0, 1.0));
    let along = (foyer_end - foyer_start).normalize_or_zero();
    let normal = out_normal(foyer_start, foyer_end);
    glow.glow_fan(
        to_3d((foyer_start + foyer_end) * 0.5 + normal * FOYER_LIGHT_OUT, FOYER_LIGHT_HEIGHT),
        Vec3::new(along.x, 0.0, along.y) * (foyer_start.distance(foyer_end) * 0.5),
        Vec3::new(normal.x, 0.0, normal.y) * FOYER_LIGHT_DEPTH,
        FOYER_LIGHT_COLOR,
        MATERIAL_POOL,
    );
    glow.light(lobby_light((foyer_start + foyer_end) * 0.5, normal, FOYER_LIGHT_COLOR));
}

/// The light out of glazing at `middle` (in plan) facing `normal`, in the hue of `color`.
fn lobby_light(middle: Vec2, normal: Vec2, color: [u8; 3]) -> Light {
    let out = Vec3::new(normal.x, -LOBBY_LIGHT_DIP, normal.y);
    Light::aimed(to_3d(middle + normal * LOBBY_LIGHT_OUT, LOBBY_LIGHT_HEIGHT), out, color, LOBBY_LIGHT_BRIGHTNESS, LOBBY_LIGHT_RANGE, LOBBY_LIGHT_CONE)
}
