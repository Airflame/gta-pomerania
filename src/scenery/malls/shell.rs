//! The shell of a mall: the outer walls with their entrances (doors, canopies, signs, steps and
//! bollards), the lining of the outer walls inside, the roofs with their skylights and plant, and
//! the car park on Forum's low roof. Heights are above the ground floor.

use super::layout::{Cell, Layout};
use super::plan::{Color, EntranceKind};
use super::{ceiling_of, floor_of, Collisions, CELL, PARAPET, ROOF};
use crate::geometry::{self, hash01};
use crate::render::{shade, to_3d, Facade, Light, MeshBuilder, MATERIAL_ADDITIVE, MATERIAL_POOL};
use crate::scenery::buildings::{out_normal, PATTERN_FLOOR_HEIGHT};
use crate::scenery::lettering::lettering;
use crate::scenery::shapes::{glow_beam, neon_beam, oriented_box, oriented_box_walls, STANDARD_FLOOR_HEIGHT};
use crate::terrain;
use crate::world::indoor::Ramp;
use crate::world::NEON_COLORS;
use macroquad::math::{Vec2, Vec3};

/// Outer walls reach this far into the ground.
const WALL_SINK: f32 = 0.3;
/// A point this far either side of a wall tells what is behind it, m.
const PROBE: f32 = 0.5;
/// The lining of the outer walls inside stands this far in from them, m.
const LINING_INSET: f32 = 0.25;
/// The facade's plinth, and the band at the upper floor, m above the ground floor.
const PLINTH_TOP: f32 = 0.8;
const BAND_BOTTOM: f32 = 5.2;
const BAND_TOP: f32 = 6.6;
/// Pilasters between the wall pieces: half as wide as this, standing this far out, m.
const PILASTER_HALF_WIDTH: f32 = 0.2;
const PILASTER_DEPTH: f32 = 0.3;
/// Pilasters stand this far above the parapet, m.
const PILASTER_ABOVE: f32 = 0.1;
/// The neon line under the parapet: this far below the top, this thick, this far off the wall, m.
const TRIM_BELOW_TOP: f32 = 0.45;
const TRIM_HALF_WIDTH: f32 = 0.06;
const TRIM_OFFSET: f32 = 0.1;

/// The top of the doorways, m.
const DOOR_TOP: f32 = 3.4;
/// Door frames: posts this thick, this far apart at most, m.
const FRAME_HALF_WIDTH: f32 = 0.08;
const DOOR_LEAF_WIDTH: f32 = 2.0;
const TRANSOM_HEIGHT: f32 = 0.25;
const FRAME_COLOR: Color = [70, 74, 86];
/// The glass of fixed panes in the additive pass.
const GLASS_SHEEN: Color = [26, 40, 52];

/// An entrance of each kind: the width of its doorway, the depth and height of its canopy, m,
/// and the height of its letters, m.
fn entrance_size(kind: EntranceKind) -> (f32, f32, f32, f32) {
    match kind {
        EntranceKind::Main => (7.0, 4.5, 4.4, 2.2),
        EntranceKind::Side => (4.4, 2.6, 4.0, 0.7),
        EntranceKind::Unit => (4.0, 2.0, 4.0, 0.9),
    }
}
/// Canopies are this thick, reach this far beyond the doorway either side, m.
const CANOPY_THICKNESS: f32 = 0.45;
const CANOPY_OVERHANG: f32 = 1.5;
/// The light under a canopy: its strip, and the pool on the ground (radius, m).
const CANOPY_LIGHT: Color = [255, 236, 214];
const CANOPY_POOL: Color = [70, 60, 66];
const CANOPY_POOL_RADIUS: f32 = 4.0;
/// The light strip under a canopy stands this far in from its edge, this thick (half), this far
/// under it; the canopy's edge has a neon line as thick, m.
const CANOPY_STRIP_INSET: f32 = 0.4;
const CANOPY_STRIP_HALF_WIDTH: f32 = 0.06;
const CANOPY_STRIP_DROP: f32 = 0.03;
/// The pool of light reaches this share of the canopy's depth either side of its middle, this
/// far above the ground, m.
const CANOPY_POOL_DEPTH_SHARE: f32 = 0.6;
const CANOPY_POOL_LIFT: f32 = 0.05;
/// The canopy's light: from this far under its strip (m), its colour times this bright,
/// reaching this far (m) in a cone of this half angle (radians).
const CANOPY_LIGHT_BELOW: f32 = 0.1;
const CANOPY_LIGHT_BRIGHTNESS: f32 = 3.0;
const CANOPY_LIGHT_RANGE: f32 = 12.0;
const CANOPY_LIGHT_CONE: f32 = 1.25;
/// Signs over the side and unit entrances span this share of the main entrance's.
const SMALL_SIGN_SHARE: f32 = 0.4;
/// The letters over an entrance stand this far above its canopy, m, along at most this much wall.
const SIGN_ABOVE_CANOPY: f32 = 1.6;
const SIGN_SPAN: f32 = 26.0;
/// The word for "entrance" over side entrances.
const ENTRANCE_WORD: &str = "WEJŚCIE";

/// The landing outside a doorway is this deep at least, and the steps down from it rise this
/// much per metre at most; each step rises this much at most, m.
const LANDING_DEPTH: f32 = 2.5;
const STEPS_SLOPE: f32 = 0.5;
const STEP_RISE: f32 = 0.17;
/// The landing reaches this far beyond the doorway either side, m.
const LANDING_OVERHANG: f32 = 1.2;
const LANDING_COLOR: Color = [196, 188, 196];
/// Bollards keep cars from the doorway: this far beyond the landing, this big, with this much
/// space between them (a person passes, a car does not), m.
const BOLLARD_DISTANCE: f32 = 1.0;
const BOLLARD_HALF_SIZE: f32 = 0.14;
const BOLLARD_HEIGHT: f32 = 0.9;
const BOLLARD_SPACING: f32 = 1.25;
const BOLLARD_COLOR: Color = [92, 96, 110];
/// Each bollard has a neon band this far under its top, standing this far out of it, m.
const BOLLARD_BAND_DROP: f32 = 0.12;
const BOLLARD_BAND_OVERHANG: f32 = 0.01;
/// The band's light: from this far out in front of the bollard (m), aimed out and this much down
/// per metre out, this bright, reaching this far (m) in a cone of this half angle (radians).
const BOLLARD_LIGHT_OUT: f32 = 0.15;
const BOLLARD_LIGHT_DIP: f32 = 1.2;
const BOLLARD_LIGHT_BRIGHTNESS: f32 = 1.0;
const BOLLARD_LIGHT_RANGE: f32 = 3.5;
const BOLLARD_LIGHT_CONE: f32 = 1.1;

/// The roofs: their membrane, the plant standing on this share of the upper roof's cells (boxes
/// up to this big, m), and the skylights' mullions (this thick, m).
const ROOF_COLOR: Color = [176, 170, 178];
const PLANT_SHARE: f32 = 0.05;
const PLANT_HALF_SIZE: f32 = 1.3;
const PLANT_HEIGHT: f32 = 1.6;
const PLANT_COLOR: Color = [150, 156, 164];
/// The smallest plant is this share of the largest; plant is this share as deep as wide.
const PLANT_MIN_SHARE: f32 = 0.6;
const PLANT_DEPTH_SHARE: f32 = 0.7;
const MULLION_HALF_WIDTH: f32 = 0.07;
const MULLION_COLOR: Color = [236, 238, 244];
/// Skylights stand this far above the roof, m.
const SKYLIGHT_CURB: f32 = 0.5;

/// A piece of an outer wall (CCW along its polygon, so `out_normal` points out).
struct Piece {
    start: Vec2,
    end: Vec2,
    /// the doorway this piece is (an index into the doorways)
    door: Option<usize>,
    /// a glazed wall (the link)
    glass: bool,
}

/// A doorway in an outer wall.
struct Doorway {
    centre: Vec2,
    /// along the wall (CCW) and out of it
    along: Vec2,
    normal: Vec2,
    half_width: f32,
    kind: EntranceKind,
    /// the name over it (the unit's, for a unit's own entrance)
    name: &'static str,
    /// how far the wall it is in runs on either side of its middle, m
    room: f32,
}

/// The nearest point to `point` on an outer wall: the polygon, the edge and the distance along it.
fn nearest_wall(layout: &Layout, point: Vec2) -> Option<(usize, usize, f32)> {
    let mut nearest: Option<(f32, usize, usize, f32)> = None;
    for (polygon_index, polygon) in layout.polygons.iter().enumerate() {
        for edge in 0..polygon.len() {
            let (start, end) = (polygon[edge], polygon[(edge + 1) % polygon.len()]);
            let (closest, _) = geometry::closest_point_on_segment(point, start, end);
            if is_joint(layout, polygon_index, closest + out_normal(start, end) * PROBE) {
                continue;
            }
            let distance = closest.distance(point);
            if nearest.is_none_or(|(best, ..)| distance < best) {
                nearest = Some((distance, polygon_index, edge, closest.distance(start)));
            }
        }
    }
    nearest.map(|(_, polygon_index, edge, along)| (polygon_index, edge, along))
}

/// Is a point just outside a wall of polygon `polygon_index` inside another of the polygons (so
/// the wall is a joint between two parts of the building)?
fn is_joint(layout: &Layout, polygon_index: usize, outside: Vec2) -> bool {
    layout.polygons.iter().enumerate().any(|(index, polygon)| index != polygon_index && geometry::point_in_polygon(outside, polygon))
}

/// The pieces of the outer walls and the doorways in them.
fn pieces(layout: &Layout) -> (Vec<Piece>, Vec<Doorway>) {
    let plan = layout.plan;
    // per edge: the doorways (start and end along it, the doorway)
    let mut gaps: Vec<(usize, usize, f32, f32, usize)> = Vec::new();
    let mut doorways = Vec::new();
    for entrance in plan.entrances {
        let Some((polygon_index, edge, along)) = nearest_wall(layout, layout.point(entrance.at.0, entrance.at.1)) else { continue };
        let polygon = &layout.polygons[polygon_index];
        let (start, end) = (polygon[edge], polygon[(edge + 1) % polygon.len()]);
        let length = start.distance(end);
        let (width, ..) = entrance_size(entrance.kind);
        let half_width = (width * 0.5).min(length * 0.5);
        let middle = along.clamp(half_width, length - half_width);
        let direction = (end - start) / length;
        let centre = layout.point(entrance.at.0, entrance.at.1);
        let name = match entrance.kind {
            EntranceKind::Main => plan.name,
            EntranceKind::Side => ENTRANCE_WORD,
            EntranceKind::Unit => match layout.cell_at(0, centre - out_normal(start, end) * CELL) {
                Cell::Unit(index) => plan.units[index].name,
                _ => ENTRANCE_WORD,
            },
        };
        gaps.push((polygon_index, edge, middle - half_width, middle + half_width, doorways.len()));
        let room = middle.min(length - middle);
        doorways.push(Doorway { centre: start + direction * middle, along: direction, normal: out_normal(start, end), half_width, kind: entrance.kind, name, room });
    }
    let mut pieces = Vec::new();
    for (polygon_index, polygon) in layout.polygons.iter().enumerate() {
        let glass = layout.link_index == Some(polygon_index);
        for edge in 0..polygon.len() {
            let (start, end) = (polygon[edge], polygon[(edge + 1) % polygon.len()]);
            let length = start.distance(end);
            if length < 1e-3 {
                continue;
            }
            let direction = (end - start) / length;
            let mut edge_gaps: Vec<(f32, f32, usize)> = gaps.iter().filter(|gap| gap.0 == polygon_index && gap.1 == edge).map(|gap| (gap.2, gap.3, gap.4)).collect();
            edge_gaps.sort_by(|(start_a, ..), (start_b, ..)| start_a.total_cmp(start_b));
            let mut position = 0.0;
            let solid = |from: f32, to: f32, pieces: &mut Vec<Piece>| {
                let count = ((to - from) / CELL).ceil().max(1.0) as usize;
                for index in 0..count {
                    let (piece_start, piece_end) = (from + (to - from) * index as f32 / count as f32, from + (to - from) * (index + 1) as f32 / count as f32);
                    if piece_end - piece_start < 1e-3 {
                        continue;
                    }
                    let (piece_start, piece_end) = (start + direction * piece_start, start + direction * piece_end);
                    if !is_joint(layout, polygon_index, (piece_start + piece_end) * 0.5 + out_normal(start, end) * PROBE) {
                        pieces.push(Piece { start: piece_start, end: piece_end, door: None, glass });
                    }
                }
            };
            for (gap_start, gap_end, door) in edge_gaps {
                if gap_start > position {
                    solid(position, gap_start, &mut pieces);
                }
                pieces.push(Piece { start: start + direction * gap_start, end: start + direction * gap_end, door: Some(door), glass });
                position = position.max(gap_end);
            }
            if position < length {
                solid(position, length, &mut pieces);
            }
        }
    }
    (pieces, doorways)
}

pub(super) fn build(layout: &Layout, outside: &mut MeshBuilder, outside_glow: &mut MeshBuilder, inside: &mut MeshBuilder, walls: &mut Vec<(Vec2, Vec2)>, collisions: &mut Collisions) {
    let (pieces, doorways) = pieces(layout);
    let ground = |point: Vec2| terrain::height(point) - layout.base;
    for piece in &pieces {
        let normal = out_normal(piece.start, piece.end);
        let behind = (piece.start + piece.end) * 0.5 - normal * PROBE;
        let upper = !matches!(layout.cell_at(1, behind), Cell::NoStorey | Cell::Outside);
        let top = if upper { ROOF } else { layout.plan.low_roof } + PARAPET;
        let bottom = (ground(piece.start) - WALL_SINK, ground(piece.end) - WALL_SINK);
        match piece.door {
            Some(_) => {
                facade(layout, outside, piece.start, piece.end, (DOOR_TOP, DOOR_TOP), top, piece.glass);
                collisions.barrier(piece.start, piece.end, DOOR_TOP, top);
            }
            None => {
                facade(layout, outside, piece.start, piece.end, bottom, top, piece.glass);
                walls.push((piece.start, piece.end));
            }
        }
        // the parapet's neon
        let trim = Vec3::new(normal.x, 0.0, normal.y) * TRIM_OFFSET + Vec3::Y * (top - TRIM_BELOW_TOP);
        neon_beam(outside, to_3d(piece.start, 0.0) + trim, to_3d(piece.end, 0.0) + trim, TRIM_HALF_WIDTH, layout.plan.look.trim, false);
        if piece.door.is_none() && !piece.glass {
            oriented_box(outside, piece.start + normal * PILASTER_DEPTH * 0.5, (piece.end - piece.start).normalize_or_zero(), PILASTER_HALF_WIDTH, PILASTER_DEPTH * 0.5, bottom.0, top + PILASTER_ABOVE, layout.plan.look.band, None);
        }
        lining(layout, inside, piece, upper);
    }
    for doorway in &doorways {
        entrance(layout, outside, outside_glow, inside, walls, collisions, doorway);
    }
    for sign in layout.plan.signs {
        let point = layout.point(sign.at.0, sign.at.1);
        let Some((polygon_index, edge, along)) = nearest_wall(layout, point) else { continue };
        let polygon = &layout.polygons[polygon_index];
        let (start, end) = (polygon[edge], polygon[(edge + 1) % polygon.len()]);
        let length = start.distance(end);
        let half_span = (SIGN_SPAN * 0.5).min(length * 0.5);
        let middle = along.clamp(half_span, length - half_span);
        let direction = (end - start) / length;
        lettering(outside, outside_glow, start + direction * (middle - half_span), start + direction * (middle + half_span), sign.height, sign.letter_height, sign.text, sign.color);
    }
    roofs(layout, outside, outside_glow);
}

/// The outside of a wall piece from `bottom` (at its two ends) to `top`: plinth, walls, the band
/// at the upper floor, or glass.
fn facade(layout: &Layout, mesh: &mut MeshBuilder, start: Vec2, end: Vec2, bottom: (f32, f32), top: f32, glass: bool) {
    let look = &layout.plan.look;
    let normal = out_normal(start, end);
    let facing = Vec3::new(normal.x, 0.0, normal.y);
    if glass {
        let along = start.distance(end);
        let scale = PATTERN_FLOOR_HEIGHT / STANDARD_FLOOR_HEIGHT;
        let offset = Facade::Glass.uv_offset(false);
        let uvs = [[offset, 0.0], [offset + along, 0.0], [offset + along, (top - bottom.1) * scale], [offset, (top - bottom.0) * scale]];
        mesh.quad_with_uv([to_3d(start, bottom.0), to_3d(end, bottom.1), to_3d(end, top), to_3d(start, top)], shade(look.facade, facing), true, uvs);
        return;
    }
    let mut lower = bottom;
    for (band_top, color) in [(PLINTH_TOP, look.plinth), (BAND_BOTTOM, look.facade), (BAND_TOP, look.band), (top, look.facade)] {
        let band_top = band_top.min(top);
        if band_top <= lower.0.max(lower.1) {
            continue;
        }
        mesh.quad([to_3d(start, lower.0), to_3d(end, lower.1), to_3d(end, band_top), to_3d(start, band_top)], shade(color, facing));
        lower = (band_top, band_top);
    }
}

/// The lining of a wall piece inside, on each storey there is behind it (none in a doorway on
/// the ground floor), in the colour of the room behind it.
fn lining(layout: &Layout, mesh: &mut MeshBuilder, piece: &Piece, upper: bool) {
    let normal = out_normal(piece.start, piece.end);
    let (start, end) = (piece.start - normal * LINING_INSET, piece.end - normal * LINING_INSET);
    let behind = (start + end) * 0.5 - normal * PROBE;
    for storey in 0..if upper { 2 } else { 1 } {
        let color = super::rooms::wall_color(layout, layout.cell_at(storey, behind));
        let bottom = if storey == 0 && piece.door.is_some() { DOOR_TOP } else { floor_of(storey) };
        mesh.quad([to_3d(start, bottom), to_3d(end, bottom), to_3d(end, ceiling_of(storey)), to_3d(start, ceiling_of(storey))], shade(color, -Vec3::new(normal.x, 0.0, normal.y)));
    }
}

/// An entrance: the door frames, the canopy and its light, the name over it, the landing and
/// steps down to the ground, and the bollards.
fn entrance(layout: &Layout, outside: &mut MeshBuilder, outside_glow: &mut MeshBuilder, inside: &mut MeshBuilder, walls: &mut Vec<(Vec2, Vec2)>, collisions: &mut Collisions, doorway: &Doorway) {
    let look = &layout.plan.look;
    let (_, canopy_depth, canopy_height, letter_height) = entrance_size(doorway.kind);
    let (along, normal, centre, half_width) = (doorway.along, doorway.normal, doorway.centre, doorway.half_width);
    let ground = |point: Vec2| terrain::height(point) - layout.base;
    // door frames: posts between the leaves, a transom, a soffit in the reveal
    let leaves = ((2.0 * half_width) / DOOR_LEAF_WIDTH).round().max(1.0) as usize;
    for post in 0..=leaves {
        let point = centre + along * (-half_width + 2.0 * half_width * post as f32 / leaves as f32);
        oriented_box(outside, point, along, FRAME_HALF_WIDTH, FRAME_HALF_WIDTH, 0.0, DOOR_TOP, FRAME_COLOR, None);
    }
    oriented_box(outside, centre, along, half_width, FRAME_HALF_WIDTH * 2.0, DOOR_TOP - TRANSOM_HEIGHT, DOOR_TOP, FRAME_COLOR, None);
    let reveal = [centre - along * half_width, centre + along * half_width, centre + along * half_width - normal * LINING_INSET, centre - along * half_width - normal * LINING_INSET];
    inside.flat_quad(reveal[0], reveal[1], reveal[2], reveal[3], DOOR_TOP, look.ceiling);
    // the sliding leaves stand open: a sheen of glass fades up the doorway
    outside_glow.quad_with_corner_colors(
        [to_3d(centre - along * half_width, 0.0), to_3d(centre + along * half_width, 0.0), to_3d(centre + along * half_width, DOOR_TOP), to_3d(centre - along * half_width, DOOR_TOP)].map(|corner| corner - Vec3::new(normal.x, 0.0, normal.y) * (LINING_INSET * 0.5)),
        [GLASS_SHEEN, GLASS_SHEEN, [0, 0, 0], [0, 0, 0]],
        MATERIAL_ADDITIVE,
    );
    // the canopy, its light and the pool of light under it
    let canopy_half_width = half_width + CANOPY_OVERHANG;
    oriented_box(outside, centre + normal * (canopy_depth * 0.5), along, canopy_half_width, canopy_depth * 0.5, canopy_height, canopy_height + CANOPY_THICKNESS, look.band, None);
    let strip = centre + normal * (canopy_depth - CANOPY_STRIP_INSET);
    let strip_y = canopy_height - CANOPY_STRIP_DROP;
    glow_beam(outside, to_3d(strip - along * canopy_half_width, strip_y), to_3d(strip + along * canopy_half_width, strip_y), CANOPY_STRIP_HALF_WIDTH, CANOPY_LIGHT);
    let edge_glow = centre + normal * canopy_depth;
    neon_beam(outside, to_3d(edge_glow - along * canopy_half_width, canopy_height + CANOPY_THICKNESS * 0.5), to_3d(edge_glow + along * canopy_half_width, canopy_height + CANOPY_THICKNESS * 0.5), CANOPY_STRIP_HALF_WIDTH, look.trim, false);
    let pool = centre + normal * (canopy_depth * 0.5);
    outside_glow.glow_fan(to_3d(pool, ground(pool).max(0.0) + CANOPY_POOL_LIFT), Vec3::new(along.x, 0.0, along.y) * CANOPY_POOL_RADIUS, Vec3::new(normal.x, 0.0, normal.y) * (canopy_depth * CANOPY_POOL_DEPTH_SHARE), CANOPY_POOL, MATERIAL_POOL);
    outside_glow.light(Light::downward(to_3d(strip, strip_y - CANOPY_LIGHT_BELOW), CANOPY_LIGHT, CANOPY_LIGHT_BRIGHTNESS, CANOPY_LIGHT_RANGE, CANOPY_LIGHT_CONE));
    // the name over it
    let sign_y = canopy_height + CANOPY_THICKNESS + SIGN_ABOVE_CANOPY + letter_height * 0.5;
    let span = half_width.max(SIGN_SPAN * 0.5 * if doorway.kind == EntranceKind::Main { 1.0 } else { SMALL_SIGN_SHARE }).min(doorway.room);
    let color = match doorway.kind {
        EntranceKind::Main => look.trim,
        _ => NEON_COLORS[(hash01(centre.x, centre.y, 41) * NEON_COLORS.len() as f32) as usize % NEON_COLORS.len()],
    };
    lettering(outside, outside_glow, centre - along * span, centre + along * span, sign_y, letter_height, &doorway.name.to_uppercase(), color);
    // the landing and the steps down from it, and what walks on them
    let landing_half_width = half_width + LANDING_OVERHANG;
    let foot_ground = |depth: f32| ground(centre + normal * depth).min(ground(centre + normal * depth - along * landing_half_width)).min(ground(centre + normal * depth + along * landing_half_width));
    let drop = (-foot_ground(LANDING_DEPTH)).max(0.0);
    let flat = LANDING_DEPTH * 0.5;
    let depth = LANDING_DEPTH.max(flat + drop / STEPS_SLOPE);
    let steps = (drop / STEP_RISE).ceil().max(1.0) as usize;
    let low = foot_ground(depth).min(0.0) - WALL_SINK;
    oriented_box(outside, centre + normal * (flat * 0.5), along, landing_half_width, flat * 0.5, low, 0.0, LANDING_COLOR, None);
    for step in 0..steps {
        let (near, far) = (flat + (depth - flat) * step as f32 / steps as f32, flat + (depth - flat) * (step + 1) as f32 / steps as f32);
        let top = -drop * step as f32 / steps as f32;
        oriented_box(outside, centre + normal * ((near + far) * 0.5), along, landing_half_width, (far - near) * 0.5, low, top, LANDING_COLOR, None);
    }
    let ramp = |near: f32, far: f32, far_height: f32| Ramp { centre: centre + normal * ((near + far) * 0.5), axis: -normal, half_length: (far - near) * 0.5, half_width: landing_half_width, start_height: far_height, end_height: 0.0, conveyor: 0.0 };
    collisions.ramps.push(ramp(0.0, flat, 0.0));
    collisions.ramps.push(ramp(flat, depth, -drop));
    // bollards across the way in
    let row = centre + normal * (depth + BOLLARD_DISTANCE);
    let count = ((2.0 * landing_half_width) / BOLLARD_SPACING).ceil() as usize + 1;
    for index in 0..count {
        let point = row + along * (-landing_half_width + 2.0 * landing_half_width * index as f32 / (count - 1) as f32);
        let foot = ground(point);
        oriented_box(outside, point, along, BOLLARD_HALF_SIZE, BOLLARD_HALF_SIZE, foot - WALL_SINK, foot + BOLLARD_HEIGHT, BOLLARD_COLOR, None);
        let band = to_3d(point, foot + BOLLARD_HEIGHT - BOLLARD_BAND_DROP);
        let half = Vec3::new(along.x, 0.0, along.y) * BOLLARD_HALF_SIZE;
        glow_beam(outside, band - half, band + half, BOLLARD_HALF_SIZE + BOLLARD_BAND_OVERHANG, look.trim);
        // the band's light on the paving before the bollard
        let out = Vec3::new(normal.x, 0.0, normal.y);
        let lamp = band + out * (BOLLARD_HALF_SIZE + BOLLARD_LIGHT_OUT);
        outside.light(Light::aimed(lamp, out + Vec3::NEG_Y * BOLLARD_LIGHT_DIP, look.trim, BOLLARD_LIGHT_BRIGHTNESS, BOLLARD_LIGHT_RANGE, BOLLARD_LIGHT_CONE).nearby());
        oriented_box_walls(walls, point, along, BOLLARD_HALF_SIZE, BOLLARD_HALF_SIZE);
    }
}

/// The roofs over each cell: the membrane, open skylights with their mullions and curbs, plant
/// on the upper roof, the car park on the low roof, and the steps between the two.
fn roofs(layout: &Layout, mesh: &mut MeshBuilder, glow: &mut MeshBuilder) {
    let grid = layout.grid;
    let axis = grid.frame.axis;
    for row in 0..grid.rows {
        for column in 0..grid.columns {
            let pieces = layout.clip_cell(column, row);
            if pieces.is_empty() {
                continue;
            }
            let height = layout.roof_height(column, row);
            let low = height < ROOF;
            let parking = low && layout.plan.roof_parking;
            if layout.skylight(column, row) {
                skylight(layout, mesh, column, row, height);
            } else {
                let color = if parking { super::deck::ASPHALT } else { ROOF_COLOR };
                for piece in &pieces {
                    for triangle in geometry::triangulate(piece, &[]) {
                        mesh.triangle(to_3d(triangle[0], height), to_3d(triangle[1], height), to_3d(triangle[2], height), shade(color, Vec3::Y));
                    }
                }
                let corners = layout.corners(column, row);
                let middle = (corners[0] + corners[2]) * 0.5;
                if !low && hash01(column as f32, row as f32, 77) < PLANT_SHARE && layout.contains(middle) {
                    let size = PLANT_HALF_SIZE * (PLANT_MIN_SHARE + (1.0 - PLANT_MIN_SHARE) * hash01(column as f32, row as f32, 78));
                    oriented_box(mesh, middle, axis, size, size * PLANT_DEPTH_SHARE, height, height + PLANT_HEIGHT, PLANT_COLOR, None);
                }
                if parking {
                    super::deck::bay(layout, mesh, glow, column, row, height);
                }
            }
            // steps up to the higher roof of a neighbour (east and south; the others look back)
            for (step_column, step_row, edge) in [(1i64, 0i64, 1usize), (0, 1, 2)] {
                let (next_column, next_row) = (column as i64 + step_column, row as i64 + step_row);
                if next_column as usize >= grid.columns || next_row as usize >= grid.rows || layout.clip_cell(next_column as usize, next_row as usize).is_empty() {
                    continue;
                }
                let next_height = layout.roof_height(next_column as usize, next_row as usize);
                if (next_height - height).abs() < 1e-3 {
                    continue;
                }
                let corners = layout.corners(column, row);
                let (edge_start, edge_end) = (corners[edge], corners[(edge + 1) % 4]);
                let (bottom, top) = (height.min(next_height), height.max(next_height) + PARAPET);
                for (start, end) in layout.clip_segment(edge_start, edge_end) {
                    facade(layout, mesh, start, end, (bottom, bottom), top, false);
                }
            }
        }
    }
}

/// A skylight over a cell: its glazing bars and the curb round it (where the next cell has none).
fn skylight(layout: &Layout, mesh: &mut MeshBuilder, column: usize, row: usize, height: f32) {
    let corners = layout.corners(column, row);
    let top = height + SKYLIGHT_CURB;
    let neighbours = [(0i64, -1i64), (1, 0), (0, 1), (-1, 0)];
    for (side, (step_column, step_row)) in neighbours.into_iter().enumerate() {
        let (start, end) = (corners[side], corners[(side + 1) % 4]);
        let neighbour_lit = layout.skylight_at(column as i64 + step_column, row as i64 + step_row);
        if !neighbour_lit {
            for (clipped_start, clipped_end) in layout.clip_segment(start, end) {
                mesh.quad([to_3d(clipped_start, height), to_3d(clipped_end, height), to_3d(clipped_end, top), to_3d(clipped_start, top)], shade(MULLION_COLOR, Vec3::Y));
            }
        }
        // the glazing bars along the cell's north and west sides, and through its middle
        if side == 0 || side == 3 || !neighbour_lit {
            mesh.beam(to_3d(start, top), to_3d(end, top), MULLION_HALF_WIDTH, MULLION_COLOR);
        }
    }
    let middle = |first: usize, second: usize| (corners[first] + corners[second]) * 0.5;
    mesh.beam(to_3d(middle(0, 1), top), to_3d(middle(3, 2), top), MULLION_HALF_WIDTH, MULLION_COLOR);
    mesh.beam(to_3d(middle(0, 3), top), to_3d(middle(1, 2), top), MULLION_HALF_WIDTH, MULLION_COLOR);
}
