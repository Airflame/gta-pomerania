//! The resort's "apartamentowce": hotels and apartment blocks in marble, gold and glass, with
//! gold floor bands, glass balconies, a glowing crown, a column portico with a red carpet, and
//! on flat roofs an infinity pool, a glass penthouse and a sign.

use super::parts::{band, front_edge, hash_at, led_strip, potted_palm, sign_text};
use super::{DARK, GOLD, GOLD_LIGHT, MARBLE, AQUA, SIGN_COLORS, STEEL, WARM, WHITE};
use crate::geometry;
use crate::render::{shade, to_3d, Facade, Light, MeshBuilder, MATERIAL_ADDITIVE, MATERIAL_POOL, MATERIAL_WATER};
use crate::scenery::buildings::{out_normal, BuildingStyle, PARAPET_HEIGHT};
use crate::scenery::lettering::{text_columns, GLYPH_ROWS};
use crate::scenery::shapes::{oriented_box, Frame};
use crate::world::pick;
use macroquad::math::{Vec2, Vec3};

/// Words on the rooftop signs.
const ROOF_WORDS: [&str; 14] = [
    "APARTAMENTY", "PREMIUM", "HOTEL *****", "SPA", "RESORT", "VIP", "LUXURY", "DIAMOND", "PLATINUM", "GOLDEN", "RIVIERA", "PARADISE", "MARINA", "PALACE",
];

/// Walls shorter than this are not dressed.
const MIN_DRESSED_WALL: f32 = 0.8;

/// A hotel or apartment block on the CCW footprint `outer`, with walls `height` tall.
#[allow(clippy::too_many_arguments)]
pub(super) fn apartment_block(
    mesh: &mut MeshBuilder,
    glow: &mut MeshBuilder,
    outer: &[Vec2],
    style: &BuildingStyle,
    height: f32,
    floor_height: f32,
    area: f32,
    street: &dyn Fn(Vec2, Vec2) -> bool,
) {
    let centre = geometry::centroid(outer);
    let flat = !style.roof_shape.is_pitched();
    let floors = (height / floor_height).round().max(1.0) as i32;
    let count = outer.len();
    let mut balconies = 0;
    for index in 0..count {
        let (start, end) = (outer[index], outer[(index + 1) % count]);
        if start.distance(end) >= MIN_DRESSED_WALL {
            dress_wall(mesh, glow, start, end, flat, height, floor_height, floors, street, &mut balconies);
        }
    }
    let front = front_edge(outer, street);
    if floors >= 2 {
        portico(mesh, glow, front, floor_height);
    }
    if !flat {
        return;
    }
    let frame = Frame::of(outer);
    let inside = |points: &[Vec2]| points.iter().all(|point| geometry::point_in_polygon(*point, outer));
    if area >= MIN_POOL_AREA {
        rooftop_pool(mesh, glow, &frame, height, &inside);
    }
    if area >= MIN_PENTHOUSE_AREA {
        penthouse(mesh, glow, &frame, height, &inside);
    }
    if height >= MIN_SIGN_BUILDING_HEIGHT {
        rooftop_sign(mesh, glow, front, centre, height, &inside);
    }
}

/// Gold bands at every floor, this tall and standing this far off the wall.
const FLOOR_BAND_HALF_HEIGHT: f32 = 0.1;
const FLOOR_BAND_OFFSET: f32 = 0.06;
/// The glowing gold crown along the top of the wall (or of its parapet on a flat roof): it
/// overlaps the corners, stands off the wall and sits a little below the top, under a glow
/// rising above it.
const CROWN_CORNER_OVERLAP: f32 = 0.06;
const CROWN_OFFSET: f32 = 0.1;
const CROWN_BOTTOM_BELOW_TOP: f32 = 0.45;
const CROWN_TOP_BELOW_TOP: f32 = 0.15;
const CROWN_END_COLOR: [u8; 3] = [255, 236, 170];
const CROWN_GLOW_OFFSET: f32 = 0.15;
const CROWN_GLOW_ABOVE_TOP: f32 = 0.4;
const CROWN_GLOW: [u8; 3] = [70, 52, 20];
/// Glass balconies with gold rails on most walls at least this long, on blocks of at least this
/// many floors, up to a limit per block; cells of this width, every third one left out.
const MIN_BALCONY_WALL: f32 = 8.0;
const MIN_BALCONY_FLOORS: i32 = 3;
const BALCONY_WALL_SHARE: f32 = 0.75;
const MAX_BALCONIES: i32 = 260;
const BALCONY_CELL: f32 = 3.2;
const BALCONY_FLOOR_LIFT: f32 = 0.1;
const BALCONY_WIDTH_SHARE: f32 = 0.42;
/// Coloured floodlights washing street fronts at least this long: magenta or amber, from a
/// little in front of the wall, a share of the wall long and a share of the height up.
const MIN_FLOODLIT_WALL: f32 = 6.0;
const FLOODLIGHTS: [[u8; 3]; 2] = [[80, 16, 58], [80, 58, 16]];
/// The floodlights' light on the fronts: in their hue times this bright.
const FLOODLIGHT_BRIGHTNESS: f32 = 2.0;
const FLOODLIGHT_OFFSET: f32 = 0.5;
const FLOODLIGHT_CENTRE_SHARE: f32 = 0.35;
const FLOODLIGHT_LENGTH_SHARE: f32 = 0.55;
const FLOODLIGHT_HEIGHT_SHARE: f32 = 0.45;

/// One wall of the block: floor bands, the crown, balconies and a floodlight on street fronts.
#[allow(clippy::too_many_arguments)]
fn dress_wall(
    mesh: &mut MeshBuilder,
    glow: &mut MeshBuilder,
    start: Vec2,
    end: Vec2,
    flat: bool,
    height: f32,
    floor_height: f32,
    floors: i32,
    street: &dyn Fn(Vec2, Vec2) -> bool,
    balconies: &mut i32,
) {
    let length = start.distance(end);
    let normal = out_normal(start, end);
    let direction = (end - start) / length;
    // gold bands at every floor
    for floor in 1..floors {
        let y = floor as f32 * floor_height;
        band(mesh, start, end, normal, FLOOR_BAND_OFFSET, y - FLOOR_BAND_HALF_HEIGHT, y + FLOOR_BAND_HALF_HEIGHT, GOLD);
    }
    // the glowing gold crown along the parapet
    let top = if flat { height + PARAPET_HEIGHT } else { height };
    led_strip(
        mesh,
        start - direction * CROWN_CORNER_OVERLAP,
        end + direction * CROWN_CORNER_OVERLAP,
        normal,
        CROWN_OFFSET,
        top - CROWN_BOTTOM_BELOW_TOP,
        top - CROWN_TOP_BELOW_TOP,
        GOLD_LIGHT,
        CROWN_END_COLOR,
    );
    glow.quad_with_corner_colors(
        [
            to_3d(start + normal * CROWN_GLOW_OFFSET, top - CROWN_TOP_BELOW_TOP),
            to_3d(end + normal * CROWN_GLOW_OFFSET, top - CROWN_TOP_BELOW_TOP),
            to_3d(end + normal * CROWN_GLOW_OFFSET, top + CROWN_GLOW_ABOVE_TOP),
            to_3d(start + normal * CROWN_GLOW_OFFSET, top + CROWN_GLOW_ABOVE_TOP),
        ],
        [CROWN_GLOW, CROWN_GLOW, [0; 3], [0; 3]],
        MATERIAL_ADDITIVE,
    );
    // glass balconies with gold rails on most long facades
    if length >= MIN_BALCONY_WALL && floors >= MIN_BALCONY_FLOORS && hash_at((start + end) * 0.5, 71) < BALCONY_WALL_SHARE && *balconies < MAX_BALCONIES {
        let cells = (length / BALCONY_CELL).floor() as i32;
        let first_u = (length - cells as f32 * BALCONY_CELL) * 0.5;
        for cell in 0..cells {
            if cell % 3 == 1 {
                continue;
            }
            let point = start + direction * (first_u + (cell as f32 + 0.5) * BALCONY_CELL);
            for floor in 1..floors {
                balcony(mesh, point, direction, normal, floor as f32 * floor_height + BALCONY_FLOOR_LIFT, BALCONY_CELL * BALCONY_WIDTH_SHARE);
                *balconies += 1;
            }
        }
    }
    // coloured floodlights washing the street fronts
    if length >= MIN_FLOODLIT_WALL && street(start, end) {
        let color = if hash_at(start, 72) < 0.5 { FLOODLIGHTS[0] } else { FLOODLIGHTS[1] };
        let lit = to_3d((start + end) * 0.5 + normal * FLOODLIGHT_OFFSET, height * FLOODLIGHT_CENTRE_SHARE);
        let (half_width, half_height) = (length * FLOODLIGHT_LENGTH_SHARE, height * FLOODLIGHT_HEIGHT_SHARE);
        glow.glow_fan(lit, Vec3::new(direction.x, 0.0, direction.y) * half_width, Vec3::Y * half_height, color, MATERIAL_POOL);
        glow.light(Light::floodlight(lit, Vec3::new(normal.x, 0.0, normal.y), half_width, half_height, 0.0, color, FLOODLIGHT_BRIGHTNESS));
    }
}

const BALCONY_SLAB: [u8; 3] = [236, 234, 230];
const BALCONY_GLASS: [u8; 3] = [176, 222, 232];

/// A glass balcony `half_width` each side of `point` on the wall along `direction`, its floor
/// at `y`: a slab, glass on three sides and a gold rail.
fn balcony(mesh: &mut MeshBuilder, point: Vec2, direction: Vec2, normal: Vec2, y: f32, half_width: f32) {
    const DEPTH: f32 = 1.3;
    const SLAB_THICKNESS: f32 = 0.2;
    const GLASS_TOP: f32 = 1.0;
    const RAIL_OFFSET: f32 = 0.03;
    const RAIL_BOTTOM: f32 = 0.98;
    const RAIL_TOP: f32 = 1.1;

    let (inner_left, inner_right) = (point - direction * half_width, point + direction * half_width);
    let (outer_left, outer_right) = (inner_left + normal * DEPTH, inner_right + normal * DEPTH);
    let bottom = y - SLAB_THICKNESS;
    mesh.quad([to_3d(inner_left, y), to_3d(inner_right, y), to_3d(outer_right, y), to_3d(outer_left, y)], shade(BALCONY_SLAB, Vec3::Y));
    mesh.quad([to_3d(inner_left, bottom), to_3d(inner_right, bottom), to_3d(outer_right, bottom), to_3d(outer_left, bottom)], shade(BALCONY_SLAB, -Vec3::Y));
    let (outwards, along) = (Vec3::new(normal.x, 0.0, normal.y), Vec3::new(direction.x, 0.0, direction.y));
    let glass_top = y + GLASS_TOP;
    mesh.quad([to_3d(outer_left, bottom), to_3d(outer_right, bottom), to_3d(outer_right, glass_top), to_3d(outer_left, glass_top)], shade(BALCONY_GLASS, outwards));
    mesh.quad([to_3d(inner_left, bottom), to_3d(outer_left, bottom), to_3d(outer_left, glass_top), to_3d(inner_left, glass_top)], shade(BALCONY_GLASS, -along));
    mesh.quad([to_3d(inner_right, bottom), to_3d(outer_right, bottom), to_3d(outer_right, glass_top), to_3d(inner_right, glass_top)], shade(BALCONY_GLASS, along));
    let (rail_left, rail_right) = (outer_left + normal * RAIL_OFFSET, outer_right + normal * RAIL_OFFSET);
    mesh.quad([to_3d(rail_left, y + RAIL_BOTTOM), to_3d(rail_right, y + RAIL_BOTTOM), to_3d(rail_right, y + RAIL_TOP), to_3d(rail_left, y + RAIL_TOP)], shade(GOLD, outwards));
}

/// The portico in front of a front at least this long: columns a share of the front (at most a
/// maximum) each side of its middle, as tall as a share of a floor (at most a maximum).
const MIN_PORTICO_FRONT: f32 = 9.0;
const PORTICO_LENGTH_SHARE: f32 = 0.3;
const PORTICO_MAX_HALF_LENGTH: f32 = 5.0;
const PORTICO_FLOOR_SHARE: f32 = 1.4;
const PORTICO_MAX_HEIGHT: f32 = 5.5;
/// Four marble columns (at these shares of the half-length) this far out, with gold bases and
/// capitals.
const COLUMN_SHARES: [f32; 4] = [-1.0, -0.33, 0.33, 1.0];
const COLUMN_OUT: f32 = 2.6;
const COLUMN_RADIUS: f32 = 0.32;
const COLUMN_TOP_RADIUS: f32 = 0.27;
const COLUMN_SIDES: usize = 10;
const CAPITAL_HEIGHT: f32 = 0.35;
const CAPITAL_HALF_WIDTH: f32 = 0.42;
const BASE_HALF_WIDTH: f32 = 0.45;
const BASE_HEIGHT: f32 = 0.3;
/// The canopy on the columns, reaching past them at the ends, with an LED strip along its front.
const CANOPY_OUT: f32 = 1.5;
const CANOPY_HALF_DEPTH: f32 = 1.55;
const CANOPY_END_OVERHANG: f32 = 0.7;
const CANOPY_THICKNESS: f32 = 0.5;
const CANOPY_STRIP_OFFSET: f32 = 3.07;
const CANOPY_STRIP_BOTTOM: f32 = 0.08;
const CANOPY_STRIP_TOP: f32 = 0.38;
/// The red carpet down to the street.
const RED_CARPET: [u8; 3] = [176, 24, 44];
const CARPET_HALF_WIDTH: f32 = 0.8;
const CARPET_START: f32 = 0.05;
const CARPET_END: f32 = 4.2;
const CARPET_HEIGHT: f32 = 0.43;
/// Potted palms each side of the portico.
const PALM_BEYOND_PORTICO: f32 = 1.6;
const PALM_OUT: f32 = 1.4;
const PORTICO_PALM_HEIGHT: f32 = 3.2;
const PORTICO_GLOW_OUT: f32 = 1.6;
const PORTICO_GLOW_HEIGHT: f32 = 0.45;
const PORTICO_GLOW_EXTRA_WIDTH: f32 = 1.0;
const PORTICO_GLOW_REACH: f32 = 2.2;
const PORTICO_GLOW: [u8; 3] = [90, 70, 40];
/// The lamp under the portico: this high (m), its glow's hue times this bright, reaching this
/// far (m) in a cone of this half angle (radians).
const PORTICO_LIGHT_HEIGHT: f32 = 3.0;
const PORTICO_LIGHT_BRIGHTNESS: f32 = 2.5;
const PORTICO_LIGHT_RANGE: f32 = 10.0;
const PORTICO_LIGHT_CONE: f32 = 1.25;

/// The entrance on the front edge (start, end, outward normal): a portico of white columns with
/// gold capitals, a canopy and a red carpet.
fn portico(mesh: &mut MeshBuilder, glow: &mut MeshBuilder, (start, end, normal): (Vec2, Vec2, Vec2), floor_height: f32) {
    let length = start.distance(end);
    if length < MIN_PORTICO_FRONT {
        return;
    }
    let direction = (end - start) / length;
    let middle = (start + end) * 0.5;
    let column_height = (floor_height * PORTICO_FLOOR_SHARE).min(PORTICO_MAX_HEIGHT);
    let half_length = (length * PORTICO_LENGTH_SHARE).min(PORTICO_MAX_HALF_LENGTH);
    for share in COLUMN_SHARES {
        let column = middle + direction * (half_length * share) + normal * COLUMN_OUT;
        mesh.frustum(column, COLUMN_RADIUS, COLUMN_TOP_RADIUS, 0.0, column_height - CAPITAL_HEIGHT, COLUMN_SIDES, 0.0, MARBLE, None);
        oriented_box(mesh, column, direction, CAPITAL_HALF_WIDTH, CAPITAL_HALF_WIDTH, column_height - CAPITAL_HEIGHT, column_height, GOLD, None);
        oriented_box(mesh, column, direction, BASE_HALF_WIDTH, BASE_HALF_WIDTH, 0.0, BASE_HEIGHT, GOLD, None);
    }
    oriented_box(mesh, middle + normal * CANOPY_OUT, direction, half_length + CANOPY_END_OVERHANG, CANOPY_HALF_DEPTH, column_height, column_height + CANOPY_THICKNESS, MARBLE, None);
    led_strip(
        mesh,
        middle - direction * (half_length + CANOPY_END_OVERHANG),
        middle + direction * (half_length + CANOPY_END_OVERHANG),
        normal,
        CANOPY_STRIP_OFFSET,
        column_height + CANOPY_STRIP_BOTTOM,
        column_height + CANOPY_STRIP_TOP,
        GOLD_LIGHT,
        WARM,
    );
    // red carpet down to the street
    let (left, right) = (middle - direction * CARPET_HALF_WIDTH, middle + direction * CARPET_HALF_WIDTH);
    mesh.flat_quad(left + normal * CARPET_START, right + normal * CARPET_START, right + normal * CARPET_END, left + normal * CARPET_END, CARPET_HEIGHT, RED_CARPET);
    for (side, seed) in [(-1.0f32, 73), (1.0, 74)] {
        potted_palm(mesh, middle + direction * ((half_length + PALM_BEYOND_PORTICO) * side) + normal * PALM_OUT, 0.0, PORTICO_PALM_HEIGHT, hash_at(middle, seed));
    }
    glow.glow_fan(
        to_3d(middle + normal * PORTICO_GLOW_OUT, PORTICO_GLOW_HEIGHT),
        Vec3::new(direction.x, 0.0, direction.y) * (half_length + PORTICO_GLOW_EXTRA_WIDTH),
        Vec3::new(normal.x, 0.0, normal.y) * PORTICO_GLOW_REACH,
        PORTICO_GLOW,
        MATERIAL_POOL,
    );
    let lamp = to_3d(middle + normal * PORTICO_GLOW_OUT, PORTICO_LIGHT_HEIGHT);
    glow.light(Light::aimed(lamp, Vec3::NEG_Y, PORTICO_GLOW, PORTICO_LIGHT_BRIGHTNESS, PORTICO_LIGHT_RANGE, PORTICO_LIGHT_CONE));
}

/// Roofs of at least this area get an infinity pool, a share of the way along the roof: a share
/// of its length and width (at most maxima), if at least this large.
const MIN_POOL_AREA: f32 = 150.0;
const POOL_ALONG_SHARE: f32 = 0.2;
const POOL_LENGTH_SHARE: f32 = 0.55;
const POOL_MAX_HALF_LENGTH: f32 = 9.0;
const POOL_WIDTH_SHARE: f32 = 0.45;
const POOL_MAX_HALF_WIDTH: f32 = 3.5;
const POOL_MIN_HALF_LENGTH: f32 = 2.0;
const POOL_MIN_HALF_WIDTH: f32 = 1.2;
/// The marble basin round it, the water level and the cyan LED rim.
const POOL_RIM: f32 = 0.3;
const POOL_BASIN_HEIGHT: f32 = 0.7;
const POOL_WATER_LEVEL: f32 = 0.72;
const POOL_WATER: [u8; 3] = [72, 112, 150];
const POOL_LED_OFFSET: f32 = 0.31;
const POOL_LED_BOTTOM: f32 = 0.45;
const POOL_LED_TOP: f32 = 0.65;
const POOL_LED_END_COLOR: [u8; 3] = [120, 200, 255];
const POOL_GLOW_ABOVE_WATER: f32 = 0.6;
const POOL_GLOW_REACH: f32 = 2.0;
const POOL_GLOW: [u8; 3] = [10, 60, 80];
/// The pool's lit water lights what stands round it from below: in its hue times this bright,
/// reaching this far (m) in a cone of this half angle (radians).
const POOL_LIGHT_BRIGHTNESS: f32 = 2.0;
const POOL_LIGHT_RANGE: f32 = 10.0;
const POOL_LIGHT_CONE: f32 = 1.3;
/// Loungers along one side, palms at the ends of the other.
const LOUNGERS: i32 = 3;
const FIRST_LOUNGER: f32 = 1.5;
const LOUNGER_SPACING: f32 = 2.0;
const LOUNGER_OUT: f32 = 1.6;
const LOUNGER_HALF_LENGTH: f32 = 0.95;
const LOUNGER_HALF_WIDTH: f32 = 0.35;
const LOUNGER_HEIGHT: f32 = 0.35;
const POOL_PALM_BEYOND_END: f32 = 1.2;
const POOL_PALM_OUT: f32 = 0.6;
const ROOF_PALM_HEIGHT: f32 = 3.4;

/// A rooftop infinity pool with a cyan LED rim, loungers and palms, if it fits on the roof.
fn rooftop_pool(mesh: &mut MeshBuilder, glow: &mut MeshBuilder, frame: &Frame, roof: f32, inside: &dyn Fn(&[Vec2]) -> bool) {
    let (half_length, half_width) = ((frame.half_length * POOL_LENGTH_SHARE).min(POOL_MAX_HALF_LENGTH), (frame.half_width * POOL_WIDTH_SHARE).min(POOL_MAX_HALF_WIDTH));
    let along = frame.half_length * POOL_ALONG_SHARE;
    let centre = frame.point(along, 0.0);
    let corners = [
        frame.point(along - half_length, -half_width),
        frame.point(along + half_length, -half_width),
        frame.point(along + half_length, half_width),
        frame.point(along - half_length, half_width),
    ];
    if half_length <= POOL_MIN_HALF_LENGTH || half_width <= POOL_MIN_HALF_WIDTH || !inside(&corners) {
        return;
    }
    oriented_box(mesh, centre, frame.axis, half_length + POOL_RIM, half_width + POOL_RIM, roof, roof + POOL_BASIN_HEIGHT, MARBLE, None);
    let water = roof + POOL_WATER_LEVEL;
    mesh.quad_with_corner_colors([to_3d(corners[0], water), to_3d(corners[1], water), to_3d(corners[2], water), to_3d(corners[3], water)], [POOL_WATER; 4], MATERIAL_WATER);
    for index in 0..4 {
        let (start, end) = (corners[index], corners[(index + 1) % 4]);
        let outwards = ((start + end) * 0.5 - centre).normalize_or_zero();
        led_strip(mesh, start, end, outwards, POOL_LED_OFFSET, roof + POOL_LED_BOTTOM, roof + POOL_LED_TOP, AQUA, POOL_LED_END_COLOR);
    }
    glow.glow_fan(
        to_3d(centre, water + POOL_GLOW_ABOVE_WATER),
        Vec3::new(frame.axis.x, 0.0, frame.axis.y) * (half_length + POOL_GLOW_REACH),
        Vec3::new(frame.across.x, 0.0, frame.across.y) * (half_width + POOL_GLOW_REACH),
        POOL_GLOW,
        MATERIAL_ADDITIVE,
    );
    glow.light(Light::aimed(to_3d(centre, water + POOL_GLOW_ABOVE_WATER), Vec3::Y, POOL_GLOW, POOL_LIGHT_BRIGHTNESS, POOL_LIGHT_RANGE, POOL_LIGHT_CONE));
    for lounger in 0..LOUNGERS {
        let point = frame.point(along - half_length + FIRST_LOUNGER + lounger as f32 * LOUNGER_SPACING, half_width + LOUNGER_OUT);
        if inside(&[point]) {
            oriented_box(mesh, point, frame.across, LOUNGER_HALF_LENGTH, LOUNGER_HALF_WIDTH, roof, roof + LOUNGER_HEIGHT, WHITE, None);
        }
    }
    for end in [-1.0f32, 1.0] {
        let point = frame.point(along + (half_length + POOL_PALM_BEYOND_END) * end, -half_width - POOL_PALM_OUT);
        if inside(&[point]) {
            potted_palm(mesh, point, roof, ROOF_PALM_HEIGHT, hash_at(point, 74));
        }
    }
}

/// Roofs of at least this area get a glass penthouse with a gold frame, a share of the way back
/// along the roof, a share of its length and width (at most maxima), if at least this long.
const MIN_PENTHOUSE_AREA: f32 = 320.0;
const PENTHOUSE_ALONG_SHARE: f32 = 0.45;
const PENTHOUSE_LENGTH_SHARE: f32 = 0.25;
const PENTHOUSE_MAX_HALF_LENGTH: f32 = 7.0;
const PENTHOUSE_WIDTH_SHARE: f32 = 0.55;
const PENTHOUSE_MAX_HALF_WIDTH: f32 = 6.0;
const PENTHOUSE_MIN_HALF_LENGTH: f32 = 2.0;
const PENTHOUSE_HEIGHT: f32 = 3.4;
const PENTHOUSE_GLASS: [u8; 3] = [214, 186, 120];
const PENTHOUSE_FRAME_OVERHANG: f32 = 0.3;
const PENTHOUSE_FRAME_TOP: f32 = 3.75;
const PENTHOUSE_GLOW_EXTRA_LENGTH: f32 = 1.5;
const PENTHOUSE_GLOW_REACH: f32 = 2.5;
const PENTHOUSE_GLOW: [u8; 3] = [50, 40, 24];
/// The penthouse's light through its glass, from either long side: this far out from it (m), at
/// this share of its height, aimed out and this much down per metre out, this bright, reaching
/// half its length plus this far (m) in a cone of this half angle (radians).
const PENTHOUSE_LIGHT_OUT: f32 = 0.4;
const PENTHOUSE_LIGHT_HEIGHT_SHARE: f32 = 0.8;
const PENTHOUSE_LIGHT_DIP: f32 = 0.8;
const PENTHOUSE_LIGHT_BRIGHTNESS: f32 = 2.5;
const PENTHOUSE_LIGHT_RANGE: f32 = 8.0;
const PENTHOUSE_LIGHT_CONE: f32 = 1.1;

/// A glass penthouse with a gold frame, if it fits on the roof.
fn penthouse(mesh: &mut MeshBuilder, glow: &mut MeshBuilder, frame: &Frame, roof: f32, inside: &dyn Fn(&[Vec2]) -> bool) {
    let along = -frame.half_length * PENTHOUSE_ALONG_SHARE;
    let centre = frame.point(along, 0.0);
    let (half_length, half_width) = ((frame.half_length * PENTHOUSE_LENGTH_SHARE).min(PENTHOUSE_MAX_HALF_LENGTH), (frame.half_width * PENTHOUSE_WIDTH_SHARE).min(PENTHOUSE_MAX_HALF_WIDTH));
    let corners = [
        frame.point(along - half_length, -half_width),
        frame.point(along + half_length, -half_width),
        frame.point(along + half_length, half_width),
        frame.point(along - half_length, half_width),
    ];
    if half_length <= PENTHOUSE_MIN_HALF_LENGTH || !inside(&corners) {
        return;
    }
    oriented_box(mesh, centre, frame.axis, half_length, half_width, roof, roof + PENTHOUSE_HEIGHT, PENTHOUSE_GLASS, Some(Facade::Glass));
    oriented_box(
        mesh,
        centre,
        frame.axis,
        half_length + PENTHOUSE_FRAME_OVERHANG,
        half_width + PENTHOUSE_FRAME_OVERHANG,
        roof + PENTHOUSE_HEIGHT,
        roof + PENTHOUSE_FRAME_TOP,
        GOLD,
        None,
    );
    glow.glow_fan(
        to_3d(centre, roof + PENTHOUSE_HEIGHT * 0.5),
        Vec3::new(frame.axis.x, 0.0, frame.axis.y) * (half_length + PENTHOUSE_GLOW_EXTRA_LENGTH),
        Vec3::Y * PENTHOUSE_GLOW_REACH,
        PENTHOUSE_GLOW,
        MATERIAL_ADDITIVE,
    );
    // the light through its glass onto the roof round it, from either long side
    for side in [-1.0f32, 1.0] {
        let out = frame.across * side;
        let lamp = to_3d(frame.point(along, side * (half_width + PENTHOUSE_LIGHT_OUT)), roof + PENTHOUSE_HEIGHT * PENTHOUSE_LIGHT_HEIGHT_SHARE);
        let aim = Vec3::new(out.x, -PENTHOUSE_LIGHT_DIP, out.y);
        glow.light(Light::aimed(lamp, aim, PENTHOUSE_GLOW, PENTHOUSE_LIGHT_BRIGHTNESS, half_length + PENTHOUSE_LIGHT_RANGE, PENTHOUSE_LIGHT_CONE).nearby());
    }
}

/// Buildings at least this tall with a front at least this long get a rooftop sign, set back
/// from the front edge; its letters a share of the front high (within limits), the text at most
/// a share of the front long, its frame reaching past the text at the ends.
const MIN_SIGN_BUILDING_HEIGHT: f32 = 9.0;
const MIN_SIGN_FRONT: f32 = 8.0;
const SIGN_SETBACK: f32 = 1.2;
const SIGN_LETTER_SHARE: f32 = 0.11;
const SIGN_MIN_LETTER_HEIGHT: f32 = 1.4;
const SIGN_MAX_LETTER_HEIGHT: f32 = 3.0;
const SIGN_MAX_TEXT_SHARE: f32 = 0.8;
const SIGN_END_MARGIN: f32 = 0.6;
/// The steel frame: posts behind the sign from the roof to its top, rails across it near the
/// bottom and top; the frame stands on the roof and reaches past the letters by a metre.
const SIGN_BOTTOM_ABOVE_ROOF: f32 = 0.8;
const SIGN_FRAME_ABOVE_TEXT: f32 = 1.0;
const SIGN_POST_SHARES: [f32; 3] = [-1.0, 0.0, 1.0];
const SIGN_FRAME_BEHIND: f32 = 0.3;
const SIGN_POST_HALF_WIDTH: f32 = 0.07;
const SIGN_RAIL_HALF_WIDTH: f32 = 0.06;
const SIGN_LOWER_RAIL: f32 = 0.3;
const SIGN_UPPER_RAIL_BELOW_TOP: f32 = 0.2;
/// A dark plate behind the letters, so they do not read mirrored from behind.
const SIGN_PLATE_BEHIND: f32 = 0.12;
const SIGN_PLATE_HALF_THICKNESS: f32 = 0.06;
const SIGN_PLATE_BOTTOM: f32 = 0.2;
const SIGN_PLATE_BELOW_TOP: f32 = 0.1;

/// A rooftop sign on a steel frame, set back from the front edge (start, end, outward normal).
fn rooftop_sign(mesh: &mut MeshBuilder, glow: &mut MeshBuilder, (start, end, normal): (Vec2, Vec2, Vec2), centre: Vec2, roof: f32, inside: &dyn Fn(&[Vec2]) -> bool) {
    let length = start.distance(end);
    if length < MIN_SIGN_FRONT {
        return;
    }
    let direction = (end - start) / length;
    let word = pick(&ROOF_WORDS, hash_at(centre, 75));
    let color = pick(&SIGN_COLORS, hash_at(centre, 76));
    let letter_height = (length * SIGN_LETTER_SHARE).clamp(SIGN_MIN_LETTER_HEIGHT, SIGN_MAX_LETTER_HEIGHT);
    let pixel = (letter_height / GLYPH_ROWS).min(length * SIGN_MAX_TEXT_SHARE / text_columns(word));
    let half_length = text_columns(word) * pixel * 0.5 + SIGN_END_MARGIN;
    let middle = (start + end) * 0.5 - normal * SIGN_SETBACK;
    let (bottom, top) = (roof + SIGN_BOTTOM_ABOVE_ROOF, roof + SIGN_BOTTOM_ABOVE_ROOF + pixel * GLYPH_ROWS + SIGN_FRAME_ABOVE_TEXT);
    if !inside(&[middle - direction * half_length, middle + direction * half_length]) {
        return;
    }
    for share in SIGN_POST_SHARES {
        let post = middle + direction * (half_length * share) - normal * SIGN_FRAME_BEHIND;
        mesh.beam(to_3d(post, roof), to_3d(post, top), SIGN_POST_HALF_WIDTH, STEEL);
    }
    let (rail_left, rail_right) = (middle - direction * half_length - normal * SIGN_FRAME_BEHIND, middle + direction * half_length - normal * SIGN_FRAME_BEHIND);
    mesh.beam(to_3d(rail_left, bottom + SIGN_LOWER_RAIL), to_3d(rail_right, bottom + SIGN_LOWER_RAIL), SIGN_RAIL_HALF_WIDTH, STEEL);
    mesh.beam(to_3d(rail_left, top - SIGN_UPPER_RAIL_BELOW_TOP), to_3d(rail_right, top - SIGN_UPPER_RAIL_BELOW_TOP), SIGN_RAIL_HALF_WIDTH, STEEL);
    oriented_box(mesh, middle - normal * SIGN_PLATE_BEHIND, direction, half_length, SIGN_PLATE_HALF_THICKNESS, bottom + SIGN_PLATE_BOTTOM, top - SIGN_PLATE_BELOW_TOP, DARK, None);
    sign_text(mesh, glow, middle, normal, half_length, (bottom + top) * 0.5, letter_height, word, color);
}
