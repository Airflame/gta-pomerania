//! The Amfiteatr im. I. J. Paderewskiego: Filipkowski's cable roof over a raked bowl of seats,
//! and the separate stage roof with the stage and the glazed backstage building.

use super::cable_roof::{chain_at, farthest_pair, ring_distance, split_ring, CableRoof, CABLE, CONCRETE, STEEL};
use crate::geometry;
use crate::render::{shade, to_3d, Facade, Light, MeshBuilder};
use crate::scenery::buildings::out_normal;
use crate::scenery::shapes::{oriented_box, oriented_box_walls};
use crate::world::perp;
use macroquad::math::{Vec2, Vec3};
use std::f32::consts::{PI, TAU};

const STEP_COLOR: [u8; 3] = [198, 194, 186];
const SEAT_COLORS: [[u8; 3]; 2] = [[44, 84, 156], [36, 70, 134]];

/// Roofs spanning less than this are left out, m.
const MIN_AUDIENCE_ROOF_SPAN: f32 = 10.0;
/// The audience roof: the crowns of its back and front arches, the height of its tips, the
/// arches' shape and the cables' sag (see `CableRoof`).
const AUDIENCE_BACK_CROWN: f32 = 18.0;
const AUDIENCE_FRONT_CROWN: f32 = 20.0;
const AUDIENCE_TIP_HEIGHT: f32 = 6.0;
const AUDIENCE_CROWN_EXPONENT: f32 = 0.6;
const AUDIENCE_SAG: f32 = 0.06;
const AUDIENCE_STEPS_ALONG: usize = 28;
const AUDIENCE_STEPS_ACROSS: usize = 12;
const AUDIENCE_ARCH_RADIUS: f32 = 0.45;
/// The abutments at the tips.
const ABUTMENT_HALF_LENGTH: f32 = 2.6;
const ABUTMENT_HALF_WIDTH: f32 = 3.2;
const ABUTMENT_ABOVE_TIP: f32 = 0.4;
/// Eight tie-rods per arch, reaching out by a share of the arch's height to anchor blocks.
const TIE_RODS: i32 = 8;
const TIE_ROD_REACH: f32 = 0.55;
const TIE_ROD_FOOT: f32 = 0.5;
const TIE_ROD_HALF_WIDTH: f32 = 0.07;
const ANCHOR_HALF_SIZE: f32 = 0.8;
const ANCHOR_HEIGHT: f32 = 0.6;
/// Pylons under the back arch: a post from just outside, a strut from further out to a share of
/// the height, on a footing.
const PYLON_FOOT_OUT: f32 = 0.5;
const PYLON_HALF_WIDTH: f32 = 0.3;
const STRUT_FOOT_OUT: f32 = 3.5;
const STRUT_HEAD_OUT: f32 = 0.3;
const STRUT_HEIGHT_SHARE: f32 = 0.6;
const STRUT_HALF_WIDTH: f32 = 0.16;
const PYLON_FOOTING_HALF_SIZE: f32 = 0.7;
const PYLON_FOOTING_HEIGHT: f32 = 0.5;
const PYLON_WALL_HALF_SIZE: f32 = 0.5;
/// Points within this distance of the stage roof's outline count as the stage's.
const STAGE_MARGIN: f32 = 2.0;

/// The audience: Filipkowski's cable roof over a raked bowl of seats facing the stage.
pub(super) fn audience(mesh: &mut MeshBuilder, walls: &mut Vec<(Vec2, Vec2)>, outer: &[Vec2], stage: Option<&[Vec2]>) {
    let (first_tip, second_tip) = farthest_pair(outer);
    let (start, end) = (outer[first_tip], outer[second_tip]);
    let length = start.distance(end);
    if length < MIN_AUDIENCE_ROOF_SPAN {
        return;
    }
    let axis = (end - start) / length;
    let (first_chain, second_chain) = split_ring(outer, first_tip, second_tip);
    let middle = |chain: &[Vec2]| chain_at(chain, start, axis, length, 0.5);
    // the front arch is the one over the stage (west of it in Koszalin when there is no stage data)
    let first_is_front = match stage {
        Some(stage) => middle(&first_chain).distance(geometry::centroid(stage)) < middle(&second_chain).distance(geometry::centroid(stage)),
        None => middle(&first_chain).x > middle(&second_chain).x,
    };
    let (front, back) = if first_is_front { (first_chain, second_chain) } else { (second_chain, first_chain) };
    let roof = CableRoof {
        start,
        axis,
        length,
        back,
        front,
        back_crown: AUDIENCE_BACK_CROWN,
        front_crown: AUDIENCE_FRONT_CROWN,
        end_height: AUDIENCE_TIP_HEIGHT,
        crown_exponent: AUDIENCE_CROWN_EXPONENT,
        sag: AUDIENCE_SAG,
    };
    let (back_middle, front_middle) = (middle(&roof.back), middle(&roof.front));

    // roof, edge arches, abutments at the tips
    roof.draw(mesh, AUDIENCE_STEPS_ALONG, AUDIENCE_STEPS_ACROSS);
    roof.arch(mesh, false, AUDIENCE_STEPS_ALONG, AUDIENCE_ARCH_RADIUS);
    roof.arch(mesh, true, AUDIENCE_STEPS_ALONG, AUDIENCE_ARCH_RADIUS);
    for tip in [start, end] {
        oriented_box(mesh, tip, axis, ABUTMENT_HALF_LENGTH, ABUTMENT_HALF_WIDTH, 0.0, roof.end_height + ABUTMENT_ABOVE_TIP, CONCRETE, None);
        oriented_box_walls(walls, tip, axis, ABUTMENT_HALF_LENGTH, ABUTMENT_HALF_WIDTH);
    }
    // eight tie-rods per arch down to anchor blocks; pylons (post and strut) under the back arch
    let in_stage = |point: Vec2| stage.is_some_and(|stage| geometry::point_in_polygon(point, stage) || ring_distance(point, stage) < STAGE_MARGIN);
    for (front_arch, crown) in [(false, roof.back_crown), (true, roof.front_crown)] {
        for rod in 0..TIE_RODS {
            let fraction = (rod as f32 + 0.5) / TIE_RODS as f32;
            let (back_point, front_point) = roof.ends(fraction);
            let (point, out) = if front_arch {
                (front_point, (front_point - back_point).normalize_or_zero())
            } else {
                (back_point, (back_point - front_point).normalize_or_zero())
            };
            let height = roof.edge_height(crown, fraction);
            let anchor = point + out * (height * TIE_ROD_REACH);
            if !in_stage(anchor) {
                mesh.beam(to_3d(point, height), to_3d(anchor, TIE_ROD_FOOT), TIE_ROD_HALF_WIDTH, CABLE);
                oriented_box(mesh, anchor, out, ANCHOR_HALF_SIZE, ANCHOR_HALF_SIZE, 0.0, ANCHOR_HEIGHT, CONCRETE, None);
            }
            if !front_arch {
                let foot = point + out * PYLON_FOOT_OUT;
                mesh.beam(to_3d(foot, 0.0), to_3d(point, height), PYLON_HALF_WIDTH, STEEL);
                mesh.beam(to_3d(point + out * STRUT_FOOT_OUT, 0.0), to_3d(point + out * STRUT_HEAD_OUT, height * STRUT_HEIGHT_SHARE), STRUT_HALF_WIDTH, STEEL);
                oriented_box(mesh, foot, out, PYLON_FOOTING_HALF_SIZE, PYLON_FOOTING_HALF_SIZE, 0.0, PYLON_FOOTING_HEIGHT, CONCRETE, None);
                oriented_box_walls(walls, foot, out, PYLON_WALL_HALF_SIZE, PYLON_WALL_HALF_SIZE);
            }
        }
    }
    seating_bowl(mesh, walls, outer, stage, &roof, back_middle, front_middle, &in_stage);
}

/// The bowl's first row starts this far beyond the stage (or from the focus without stage data).
const FIRST_ROW_BEYOND_STAGE: f32 = 2.5;
const FIRST_ROW_WITHOUT_STAGE: f32 = 6.0;
/// Without stage data, the focus lies this share of the way from the front arch to the back.
const FOCUS_WITHOUT_STAGE: f32 = 0.15;
/// Rows are this deep; the top row is at most this high, each row at most this much higher.
const ROW_DEPTH: f32 = 1.0;
const TOP_ROW_HEIGHT: f32 = 9.0;
const MAX_ROW_RISE: f32 = 0.34;
/// The cross-walkway, three rows deep, starts this share of the rows up.
const WALKWAY_ROWS: usize = 3;
const WALKWAY_SHARE_NUMERATOR: usize = 2;
const WALKWAY_SHARE_DENOMINATOR: usize = 5;
/// Rows are divided into cells about this long, at least this many per circle.
const CELL_LENGTH: f32 = 1.4;
const MIN_CELLS: usize = 8;
/// Seats keep this far inside the roof's outline and from the stage, with this much headroom.
const OUTLINE_MARGIN: f32 = 0.8;
const STAGE_CLEARANCE: f32 = 2.5;
const MIN_HEADROOM: f32 = 3.2;
/// Seven sectors with an aisle on both sides of each, this half wide.
const SECTORS: usize = 7;
const AISLE_HALF_WIDTH: f32 = 0.75;
/// The crown wall at the back and the parapets at the sides, above the row.
const CROWN_WALL_HEIGHT: f32 = 1.2;
const PARAPET_HEIGHT: f32 = 1.0;
/// Step lights in the aisles, every third row, just in front of the riser.
const STEP_LIGHT_ROW_INTERVAL: usize = 3;
const STEP_LIGHT_INSET: f32 = 0.02;
const STEP_LIGHT_HALF_SIZE: f32 = 0.07;
const STEP_LIGHT_COLOR: [u8; 3] = [255, 214, 150];
/// A step light's light on the steps below it: aimed down the aisle by this much down per metre
/// along, this bright, reaching this far (m) in a cone of this half angle (radians).
const STEP_LIGHT_DIP: f32 = 0.8;
const STEP_LIGHT_BRIGHTNESS: f32 = 0.8;
const STEP_LIGHT_RANGE: f32 = 3.5;
const STEP_LIGHT_CONE: f32 = 1.1;
/// The seats: from this far behind the row's front to the backrest, seat and backrest heights.
const SEAT_FRONT: f32 = 0.22;
const SEAT_BACK: f32 = 0.66;
const SEAT_HEIGHT: f32 = 0.42;
const BACKREST_TOP: f32 = 0.8;
/// The director's / technical platforms in the middle of the cross-walkway: an open platform and
/// a glazed booth beside it, with a cable duct to the stage.
const PLATFORM_DEPTH_INTO_WALKWAY: f32 = 1.5;
const PLATFORM_HALF_LENGTH: f32 = 1.9;
const PLATFORM_HALF_WIDTH: f32 = 1.1;
const OPEN_PLATFORM_OFFSET: f32 = 2.4;
const OPEN_PLATFORM_HEIGHT: f32 = 0.5;
const BOOTH_OFFSET: f32 = 1.6;
const BOOTH_HEIGHT: f32 = 2.5;
const BOOTH_COLOR: [u8; 3] = [70, 76, 92];
const DUCT_BACK: f32 = 1.2;
const DUCT_LIFT: f32 = 0.1;
const DUCT_HALF_WIDTH: f32 = 0.15;
const DUCT_COLOR: [u8; 3] = [60, 60, 66];

/// The seating bowl under the audience roof, in rows around a focus in the stage.
#[allow(clippy::too_many_arguments)]
fn seating_bowl(
    mesh: &mut MeshBuilder,
    walls: &mut Vec<(Vec2, Vec2)>,
    outer: &[Vec2],
    stage: Option<&[Vec2]>,
    roof: &CableRoof,
    back_middle: Vec2,
    front_middle: Vec2,
    in_stage: &dyn Fn(Vec2) -> bool,
) {
    let (focus, toward_audience, first_row) = match stage {
        Some(stage) => {
            let focus = geometry::centroid(stage);
            let toward_audience = (back_middle - focus).normalize_or_zero();
            let reach = stage.iter().map(|point| (*point - focus).dot(toward_audience)).fold(0.0f32, f32::max);
            (focus, toward_audience, reach + FIRST_ROW_BEYOND_STAGE)
        }
        None => (front_middle.lerp(back_middle, FOCUS_WITHOUT_STAGE), (back_middle - front_middle).normalize_or_zero(), FIRST_ROW_WITHOUT_STAGE),
    };
    if toward_audience == Vec2::ZERO {
        return;
    }
    let side = perp(toward_audience);
    let direction = |angle: f32| toward_audience * angle.cos() + side * angle.sin();
    let at = |radius: f32, angle: f32| focus + direction(angle) * radius;
    let farthest = outer.iter().map(|point| point.distance(focus)).fold(0.0f32, f32::max);
    let rows = ((farthest - first_row) / ROW_DEPTH).ceil().max(1.0) as usize;
    let walkway_row = rows * WALKWAY_SHARE_NUMERATOR / WALKWAY_SHARE_DENOMINATOR;
    let rise = (TOP_ROW_HEIGHT / rows.saturating_sub(2).max(1) as f32).min(MAX_ROW_RISE);
    // the walkway rows are level with the row in front of them
    let row_height = |row: usize| rise * (row.min(walkway_row) + row.saturating_sub(walkway_row + 2) + 1) as f32;
    let keep = |point: Vec2, y: f32| {
        geometry::point_in_polygon(point, outer)
            && ring_distance(point, outer) > OUTLINE_MARGIN
            && !in_stage(point)
            && stage.is_none_or(|stage| ring_distance(point, stage) > STAGE_CLEARANCE)
            && roof.height_at(point).is_some_and(|height| height - y > MIN_HEADROOM)
    };
    // cells: per row (count, angular step, kept)
    let cells: Vec<(usize, f32, Vec<bool>)> = (0..rows)
        .map(|row| {
            let middle_radius = first_row + (row as f32 + 0.5) * ROW_DEPTH;
            let count = ((TAU * middle_radius / CELL_LENGTH).ceil() as usize).max(MIN_CELLS);
            let step = TAU / count as f32;
            let kept = (0..count).map(|cell| keep(at(middle_radius, -PI + (cell as f32 + 0.5) * step), row_height(row))).collect();
            (count, step, kept)
        })
        .collect();
    let angle_of = |step: f32, cell: usize| -PI + cell as f32 * step;
    let (mut lowest_angle, mut highest_angle) = (f32::MAX, f32::MIN);
    for (_, step, kept) in &cells {
        for cell in kept.iter().enumerate().filter(|(_, kept)| **kept).map(|(cell, _)| cell) {
            lowest_angle = lowest_angle.min(angle_of(*step, cell));
            highest_angle = highest_angle.max(angle_of(*step, cell + 1));
        }
    }
    if lowest_angle > highest_angle {
        return;
    }
    let aisles: Vec<f32> = (0..=SECTORS).map(|sector| lowest_angle + (highest_angle - lowest_angle) * sector as f32 / SECTORS as f32).collect();
    for (row, (count, step, kept)) in cells.iter().enumerate() {
        let (inner, outer_radius) = (first_row + row as f32 * ROW_DEPTH, first_row + (row + 1) as f32 * ROW_DEPTH);
        let middle_radius = (inner + outer_radius) * 0.5;
        let y = row_height(row);
        let previous_y = if row > 0 { row_height(row - 1) } else { 0.0 };
        let walkway = (walkway_row..walkway_row + WALKWAY_ROWS).contains(&row);
        for cell in 0..*count {
            if !kept[cell] {
                continue;
            }
            let (start_angle, end_angle) = (angle_of(*step, cell), angle_of(*step, cell + 1));
            let middle_angle = (start_angle + end_angle) * 0.5;
            let radial = Vec3::new(direction(middle_angle).x, 0.0, direction(middle_angle).y);
            let aisle = aisles.iter().any(|aisle| (middle_angle - aisle).abs() * middle_radius < AISLE_HALF_WIDTH);
            let corners = [at(inner, start_angle), at(inner, end_angle), at(outer_radius, end_angle), at(outer_radius, start_angle)];
            mesh.quad(corners.map(|corner| to_3d(corner, y)), shade(if aisle || walkway { STEP_COLOR } else { CONCRETE }, Vec3::Y));
            // front: a riser, or a wall down to the ground at the front of the bowl
            let front_kept = row > 0 && keep(at(middle_radius - ROW_DEPTH, middle_angle), previous_y);
            let bottom = if front_kept { previous_y } else { 0.0 };
            if y > bottom + 0.01 {
                mesh.quad([to_3d(corners[0], bottom), to_3d(corners[1], bottom), to_3d(corners[1], y), to_3d(corners[0], y)], shade(CONCRETE, -radial));
            }
            if !front_kept {
                walls.push((corners[0], corners[1]));
            }
            // crown wall at the back, parapets at the sides
            if !(row + 1 < rows && keep(at(middle_radius + ROW_DEPTH, middle_angle), row_height(row + 1))) {
                mesh.quad(
                    [to_3d(corners[3], 0.0), to_3d(corners[2], 0.0), to_3d(corners[2], y + CROWN_WALL_HEIGHT), to_3d(corners[3], y + CROWN_WALL_HEIGHT)],
                    shade(CONCRETE, radial),
                );
                walls.push((corners[3], corners[2]));
            }
            for (neighbour, edge_start, edge_end) in [((cell + count - 1) % count, corners[0], corners[3]), ((cell + 1) % count, corners[1], corners[2])] {
                if !kept[neighbour] {
                    let normal = out_normal(edge_start, edge_end);
                    mesh.quad(
                        [to_3d(edge_start, 0.0), to_3d(edge_end, 0.0), to_3d(edge_end, y + PARAPET_HEIGHT), to_3d(edge_start, y + PARAPET_HEIGHT)],
                        shade(CONCRETE, Vec3::new(normal.x, 0.0, normal.y)),
                    );
                    walls.push((edge_start, edge_end));
                }
            }
            if aisle || walkway {
                // step lights in the aisles
                if aisle && !walkway && front_kept && row % STEP_LIGHT_ROW_INTERVAL == 0 && y > previous_y + 0.05 {
                    let light = to_3d(at(inner - STEP_LIGHT_INSET, middle_angle), (y + previous_y) * 0.5);
                    mesh.glow_box(light - Vec3::splat(STEP_LIGHT_HALF_SIZE), light + Vec3::splat(STEP_LIGHT_HALF_SIZE), STEP_LIGHT_COLOR);
                    // shining down the aisle, towards the stage
                    let down_aisle = -direction(middle_angle);
                    let aim = Vec3::new(down_aisle.x, -STEP_LIGHT_DIP, down_aisle.y);
                    mesh.light(Light::aimed(light + aim.normalize() * STEP_LIGHT_HALF_SIZE * 2.0, aim, STEP_LIGHT_COLOR, STEP_LIGHT_BRIGHTNESS, STEP_LIGHT_RANGE, STEP_LIGHT_CONE).nearby());
                }
                continue;
            }
            // a row of seats: seat and backrest
            let sector = aisles.iter().filter(|aisle| **aisle < middle_angle).count();
            let color = SEAT_COLORS[sector % 2];
            let (seat_front, seat_back) = (inner + SEAT_FRONT, inner + SEAT_BACK);
            let (front_start, front_end, back_start, back_end) = (at(seat_front, start_angle), at(seat_front, end_angle), at(seat_back, start_angle), at(seat_back, end_angle));
            let seat = y + SEAT_HEIGHT;
            mesh.quad([to_3d(front_start, seat), to_3d(front_end, seat), to_3d(back_end, seat), to_3d(back_start, seat)], shade(color, Vec3::Y));
            mesh.quad([to_3d(front_start, y), to_3d(front_end, y), to_3d(front_end, seat), to_3d(front_start, seat)], shade(color, -radial));
            mesh.quad([to_3d(back_start, seat), to_3d(back_end, seat), to_3d(back_end, y + BACKREST_TOP), to_3d(back_start, y + BACKREST_TOP)], shade(color, -radial));
        }
    }
    // the director's / technical platforms in the middle of the cross-walkway
    let walkway_radius = first_row + walkway_row as f32 * ROW_DEPTH + ROW_DEPTH * PLATFORM_DEPTH_INTO_WALKWAY;
    let walkway_y = row_height(walkway_row);
    if keep(at(walkway_radius, 0.0), walkway_y) {
        let centre = at(walkway_radius, 0.0);
        oriented_box(mesh, centre - side * OPEN_PLATFORM_OFFSET, side, PLATFORM_HALF_LENGTH, PLATFORM_HALF_WIDTH, walkway_y, walkway_y + OPEN_PLATFORM_HEIGHT, CONCRETE, None);
        oriented_box(mesh, centre + side * BOOTH_OFFSET, side, PLATFORM_HALF_LENGTH, PLATFORM_HALF_WIDTH, walkway_y, walkway_y + BOOTH_HEIGHT, BOOTH_COLOR, Some(Facade::Glass));
        mesh.beam(
            to_3d(centre + side * BOOTH_OFFSET - toward_audience * DUCT_BACK, walkway_y + DUCT_LIFT),
            to_3d(at(first_row, 0.0), DUCT_LIFT),
            DUCT_HALF_WIDTH,
            DUCT_COLOR,
        );
    }
}

/// Stage roofs spanning less than this are left out, m.
const MIN_STAGE_ROOF_SPAN: f32 = 8.0;
/// The stage roof: the central rib's crown, the front and back ribs' crowns, the ribs' shape and
/// the cables' sag (see `CableRoof`).
const CENTRAL_RIB_CROWN: f32 = 15.5;
const FRONT_RIB_CROWN: f32 = 12.8;
const BACK_RIB_CROWN: f32 = 12.0;
const STAGE_CROWN_EXPONENT: f32 = 0.5;
const STAGE_SAG: f32 = 0.03;
const STAGE_STEPS_ALONG: usize = 20;
const STAGE_STEPS_ACROSS: usize = 6;
const CENTRAL_RIB_RADIUS: f32 = 0.34;
const OUTER_RIB_RADIUS: f32 = 0.3;
/// The foundation blocks the ribs spring from.
const FOUNDATION_HALF_LENGTH: f32 = 2.2;
const FOUNDATION_HALF_WIDTH: f32 = 2.6;
const FOUNDATION_HEIGHT: f32 = 1.6;
/// The central rib is held at two points by pairs of supports from this far either side.
const SUPPORT_POINTS: [f32; 2] = [0.2, 0.8];
const SUPPORT_SPREAD: f32 = 5.0;
const SUPPORT_HALF_WIDTH: f32 = 0.18;
/// The backstage building fits under the back rib, this far in from it, its half depth within
/// limits; it is a share of the span long and this high.
const BACKSTAGE_INSET: f32 = 1.5;
const BACKSTAGE_MIN_HALF_DEPTH: f32 = 2.0;
const BACKSTAGE_MAX_HALF_DEPTH: f32 = 5.5;
const BACKSTAGE_HALF_LENGTH_SHARE: f32 = 0.2;
const BACKSTAGE_HEIGHT: f32 = 7.2;
const BACKSTAGE_COLOR: [u8; 3] = [176, 192, 206];
/// The stage reaches forward to this far inside the front rib, at least this far; it is a share
/// of the span wide and this high, with a wooden floor.
const STAGE_FRONT_INSET: f32 = 4.0;
const STAGE_MIN_FRONT: f32 = 4.0;
const STAGE_HALF_LENGTH_SHARE: f32 = 0.22;
const STAGE_HEIGHT: f32 = 1.3;
const STAGE_FLOOR_HEIGHT: f32 = 1.32;
const STAGE_COLOR: [u8; 3] = [62, 58, 62];
const STAGE_FLOOR_COLOR: [u8; 3] = [96, 74, 56];
/// Lighting bars under the roof, at these shares of the stage's half depth, at this height, each
/// with seven coloured lamps.
const LIGHTING_BARS: [f32; 3] = [-0.3, 0.2, 0.7];
const LIGHTING_BAR_HEIGHT: f32 = 10.0;
const LIGHTING_BAR_HALF_WIDTH: f32 = 0.1;
const LIGHTING_BAR_COLOR: [u8; 3] = [40, 40, 46];
const LAMPS_PER_BAR: usize = 7;
const LAMP_DROP: f32 = 0.35;
const LAMP_SPREAD: f32 = 0.9;
const LAMP_HALF_SIZE: f32 = 0.18;
const LAMP_COLORS: [[u8; 3]; 3] = [[255, 60, 170], [60, 200, 255], [255, 210, 120]];
/// A stage lamp's light: aimed down and this much towards the audience per metre down, this
/// bright, reaching this far (m) in a cone of this half angle (radians).
const LAMP_LEAN: f32 = 0.25;
const LAMP_BRIGHTNESS: f32 = 5.0;
const LAMP_RANGE: f32 = 16.0;
const LAMP_CONE: f32 = 0.45;

/// The stage roof: cables hung between three arched steel ribs springing from two foundation
/// blocks, about 12 m over the stage, with the stage and the glazed backstage building under it.
pub(super) fn stage(mesh: &mut MeshBuilder, walls: &mut Vec<(Vec2, Vec2)>, outer: &[Vec2], audience_roof: Option<&[Vec2]>) {
    let stage_centre = geometry::centroid(outer);
    // facing the audience (in Koszalin the audience is west of the stage)
    let toward_audience = audience_roof
        .map(|roof| (geometry::centroid(roof) - stage_centre).normalize_or_zero())
        .filter(|direction| *direction != Vec2::ZERO)
        .unwrap_or(-Vec2::X);
    let axis_across = perp(toward_audience);
    let projection = |point: &Vec2| (*point - stage_centre).dot(axis_across);
    let first_tip = (0..outer.len()).min_by(|first, second| projection(&outer[*first]).total_cmp(&projection(&outer[*second]))).unwrap_or(0);
    let second_tip = (0..outer.len()).max_by(|first, second| projection(&outer[*first]).total_cmp(&projection(&outer[*second]))).unwrap_or(0);
    let (start, end) = (outer[first_tip], outer[second_tip]);
    let length = start.distance(end);
    if length < MIN_STAGE_ROOF_SPAN {
        return;
    }
    let axis = (end - start) / length;
    let (first_chain, second_chain) = split_ring(outer, first_tip, second_tip);
    let middle = |chain: &[Vec2]| chain_at(chain, start, axis, length, 0.5);
    let (front, back) = if (middle(&first_chain) - stage_centre).dot(toward_audience) > (middle(&second_chain) - stage_centre).dot(toward_audience) {
        (first_chain, second_chain)
    } else {
        (second_chain, first_chain)
    };
    let central_rib = vec![start, end];
    let half = |back: Vec<Vec2>, front: Vec<Vec2>, back_crown: f32, front_crown: f32| CableRoof {
        start,
        axis,
        length,
        back,
        front,
        back_crown,
        front_crown,
        end_height: 0.0,
        crown_exponent: STAGE_CROWN_EXPONENT,
        sag: STAGE_SAG,
    };
    let front_half = half(central_rib.clone(), front, CENTRAL_RIB_CROWN, FRONT_RIB_CROWN);
    let back_half = half(back, central_rib, BACK_RIB_CROWN, CENTRAL_RIB_CROWN);
    front_half.draw(mesh, STAGE_STEPS_ALONG, STAGE_STEPS_ACROSS);
    back_half.draw(mesh, STAGE_STEPS_ALONG, STAGE_STEPS_ACROSS);
    // the three ribs, the two foundation blocks
    front_half.arch(mesh, false, STAGE_STEPS_ALONG, CENTRAL_RIB_RADIUS);
    front_half.arch(mesh, true, STAGE_STEPS_ALONG, OUTER_RIB_RADIUS);
    back_half.arch(mesh, false, STAGE_STEPS_ALONG, OUTER_RIB_RADIUS);
    for tip in [start, end] {
        oriented_box(mesh, tip, axis, FOUNDATION_HALF_LENGTH, FOUNDATION_HALF_WIDTH, 0.0, FOUNDATION_HEIGHT, CONCRETE, None);
        oriented_box_walls(walls, tip, axis, FOUNDATION_HALF_LENGTH, FOUNDATION_HALF_WIDTH);
    }
    // the central rib is held at two points by stabilising supports
    let centre_line = |fraction: f32| start + axis * (fraction * length);
    for fraction in SUPPORT_POINTS {
        let top = front_half.point(fraction, 0.0);
        for sign in [-1.0f32, 1.0] {
            mesh.beam(to_3d(centre_line(fraction) + toward_audience * (SUPPORT_SPREAD * sign), 0.0), top, SUPPORT_HALF_WIDTH, STEEL);
        }
    }
    // depth of the back rib behind the centre line, where the backstage building has to fit
    let depth_behind = |fraction: f32| (centre_line(fraction) - chain_at(&back_half.back, start, axis, length, fraction)).dot(toward_audience);
    let room_behind = depth_behind(0.3).min(depth_behind(0.7)).min(depth_behind(0.5));
    let middle_point = centre_line(0.5);
    // backstage building, glazed all round
    let backstage_half_depth = ((room_behind - BACKSTAGE_INSET) * 0.5).clamp(BACKSTAGE_MIN_HALF_DEPTH, BACKSTAGE_MAX_HALF_DEPTH);
    let backstage = middle_point - toward_audience * (room_behind - BACKSTAGE_INSET - backstage_half_depth);
    oriented_box(mesh, backstage, axis_across, length * BACKSTAGE_HALF_LENGTH_SHARE, backstage_half_depth, 0.0, BACKSTAGE_HEIGHT, BACKSTAGE_COLOR, Some(Facade::Glass));
    oriented_box_walls(walls, backstage, axis_across, length * BACKSTAGE_HALF_LENGTH_SHARE, backstage_half_depth);
    // stage: from the backstage building forward, extended over the former orchestra pit
    let stage_back = room_behind - BACKSTAGE_INSET - 2.0 * backstage_half_depth;
    let depth_ahead = |fraction: f32| (chain_at(&front_half.front, start, axis, length, fraction) - centre_line(fraction)).dot(toward_audience);
    let stage_front = (depth_ahead(0.3).min(depth_ahead(0.7)) - STAGE_FRONT_INSET).max(STAGE_MIN_FRONT);
    let (stage_half_length, stage_half_depth) = (length * STAGE_HALF_LENGTH_SHARE, (stage_front + stage_back) * 0.5);
    let platform = middle_point + toward_audience * ((stage_front - stage_back) * 0.5);
    oriented_box(mesh, platform, axis_across, stage_half_length, stage_half_depth, 0.0, STAGE_HEIGHT, STAGE_COLOR, None);
    let (along_stage, into_stage) = (axis_across * stage_half_length, toward_audience * stage_half_depth);
    mesh.quad(
        [
            to_3d(platform - along_stage - into_stage, STAGE_FLOOR_HEIGHT),
            to_3d(platform + along_stage - into_stage, STAGE_FLOOR_HEIGHT),
            to_3d(platform + along_stage + into_stage, STAGE_FLOOR_HEIGHT),
            to_3d(platform - along_stage + into_stage, STAGE_FLOOR_HEIGHT),
        ],
        shade(STAGE_FLOOR_COLOR, Vec3::Y),
    );
    oriented_box_walls(walls, platform, axis_across, stage_half_length, stage_half_depth);
    // lighting bars under the roof with coloured lamps
    // (no additive light pools here: they would show through the roofs)
    let across_3d = Vec3::new(axis_across.x, 0.0, axis_across.y);
    for (bar, share) in LIGHTING_BARS.iter().enumerate() {
        let point = platform + toward_audience * (stage_half_depth * share);
        let y = LIGHTING_BAR_HEIGHT;
        mesh.beam(to_3d(point, y) - across_3d * stage_half_length, to_3d(point, y) + across_3d * stage_half_length, LIGHTING_BAR_HALF_WIDTH, LIGHTING_BAR_COLOR);
        let middle_lamp = (LAMPS_PER_BAR - 1) as f32 * 0.5;
        for lamp in 0..LAMPS_PER_BAR {
            let position = to_3d(point, y - LAMP_DROP) + across_3d * (stage_half_length * (lamp as f32 / middle_lamp - 1.0) * LAMP_SPREAD);
            let color = LAMP_COLORS[(lamp + bar) % LAMP_COLORS.len()];
            mesh.glow_box(position - Vec3::splat(LAMP_HALF_SIZE), position + Vec3::splat(LAMP_HALF_SIZE), color);
            let aim = Vec3::new(toward_audience.x * LAMP_LEAN, -1.0, toward_audience.y * LAMP_LEAN);
            mesh.light(Light::aimed(position + Vec3::NEG_Y * (LAMP_HALF_SIZE * 2.0), aim, color, LAMP_BRIGHTNESS, LAMP_RANGE, LAMP_CONE).nearby());
        }
    }
}
