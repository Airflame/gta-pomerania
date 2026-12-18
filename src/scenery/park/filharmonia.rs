//! Filharmonia Koszalińska on its OSM footprint, from the project description: a back of house
//! in clinker at the southern end, a glazed foyer under a zinc roof with the zinc front leaning
//! out over the entrance, and the faceted wooden body of the concert hall breaking out through
//! the glass of the west front.

use crate::geometry;
use crate::osm::{tag, Area};
use crate::render::{shade, to_3d, Facade, Light, MeshBuilder, MATERIAL_GLOW, MATERIAL_POOL};
use crate::scenery::buildings::{normalise, out_normal, MIN_WINDOWED_WALL, PATTERN_FLOOR_HEIGHT, PATTERN_START_CELLS};
use crate::scenery::lettering::lettering;
use crate::scenery::shapes::{clip_half_plane, oriented_box, STANDARD_FLOOR_HEIGHT};
use crate::world::{perp, Chunks, Map2D};
use macroquad::math::{Vec2, Vec3};

const ZINC: [u8; 3] = [158, 164, 172];
const ZINC_DARK: [u8; 3] = [112, 116, 126];
const ZINC_SEAM: [u8; 3] = [190, 196, 204];
const CLINKER: [u8; 3] = [124, 70, 56];
const BACK_ROOF: [u8; 3] = [74, 76, 84];
const FOYER_GLASS: [u8; 3] = [128, 176, 196];
const WOOD: [u8; 3] = [198, 134, 80];
/// Every other facet of the hall is a darker shade of the wood.
const WOOD_SHADED: [u8; 3] = [WOOD[0] - 14, WOOD[1] - 10, WOOD[2] - 6];
const WOOD_DARK: [u8; 3] = [140, 90, 56];
const SIGN: [u8; 3] = [255, 240, 214];
const DOOR_LIGHT: [u8; 3] = [255, 214, 150];
const MAP_COLOR: [u8; 3] = [110, 60, 120];
const FOYER_SPILL: [u8; 3] = [70, 58, 40];
const ENTRANCE_GLOW: [u8; 3] = [120, 96, 60];
const PROW_FLOODLIGHT: [u8; 3] = [90, 56, 30];
/// The light out of the glazed foyer and the entrance onto the square: from this high and this
/// far out from the glass (m), aimed down by this much (per unit out), in its hue times this
/// bright, reaching this far past its pool (m) in a cone of this half angle (radians).
const SPILL_LIGHT_HEIGHT: f32 = 3.0;
const SPILL_LIGHT_OUT: f32 = 0.5;
const SPILL_LIGHT_DIP: f32 = 0.7;
const SPILL_LIGHT_BRIGHTNESS: f32 = 2.0;
const SPILL_LIGHT_PAST_POOL: f32 = 6.0;
const SPILL_LIGHT_CONE: f32 = 1.1;
/// The floodlight on the prow: in its hue times this bright.
const PROW_LIGHT_BRIGHTNESS: f32 = 2.5;
const SQUARE_GLOW: [u8; 3] = [60, 44, 28];

/// Four storeys of 3.9 m; the foyer's zinc roof stands a little above them.
const STOREY: f32 = 3.9;
const STOREYS: f32 = 4.0;
const BACK_OF_HOUSE_HEIGHT: f32 = STOREYS * STOREY;
const ROOF_ABOVE_STOREYS: f32 = 1.2;
const ROOF_HEIGHT: f32 = BACK_OF_HOUSE_HEIGHT + ROOF_ABOVE_STOREYS;
/// The back of house is a share of the building's north-south depth, within limits.
const BACK_OF_HOUSE_SHARE: f32 = 0.3;
const BACK_OF_HOUSE_MIN_DEPTH: f32 = 12.0;
const BACK_OF_HOUSE_MAX_DEPTH: f32 = 20.0;
/// Edges this close to the line between the back of house and the foyer lie on it.
const SPLIT_TOLERANCE: f32 = 0.05;
const BACK_PARAPET: f32 = 0.6;
/// The zinc fascia around the foyer roof.
const FASCIA: f32 = 0.8;

/// Builds the Filharmonia on its OSM footprint. Returns false for other buildings.
pub fn try_build(chunks: &mut Chunks, area: &Area, walls: &mut Vec<(Vec2, Vec2)>, map: &mut Map2D) -> bool {
    let name = tag(&area.tags, "name");
    if !(name.contains("Filharmonia") && name.contains("Koszali")) {
        return false;
    }
    let Some((outer, holes, _)) = normalise(&area.outer, &area.holes) else { return false };
    let centre = geometry::centroid(&outer);
    for triangle in geometry::triangulate(&outer, &holes) {
        map.triangles.push((triangle, MAP_COLOR));
    }
    let count = outer.len();
    for index in 0..count {
        let edge = (outer[index], outer[(index + 1) % count]);
        map.outlines.push(edge);
        walls.push(edge);
    }
    let mut mesh = MeshBuilder::new();
    let mut glow = MeshBuilder::new();
    filharmonia(&mut mesh, &mut glow, &outer);
    chunks.on_ground(centre).append(&mesh);
    chunks.glow_on_ground(centre).append(&glow);
    true
}

/// One wall with a facade pattern from `bottom` to `top` (plain if the edge is short).
#[allow(clippy::too_many_arguments)]
fn wall(mesh: &mut MeshBuilder, start: Vec2, end: Vec2, bottom: f32, top: f32, color: [u8; 3], facade: Facade, floor_height: f32) {
    let length = start.distance(end);
    if length < 1e-3 {
        return;
    }
    let normal = out_normal(start, end);
    let shaded = shade(color, Vec3::new(normal.x, 0.0, normal.y));
    let corners = [to_3d(start, bottom), to_3d(end, bottom), to_3d(end, top), to_3d(start, top)];
    if length < MIN_WINDOWED_WALL {
        mesh.quad(corners, shaded);
        return;
    }
    let cell = facade.window_cell_width();
    let first_u = (length % cell) * 0.5 + cell * PATTERN_START_CELLS + facade.uv_offset(false);
    let top_v = (top - bottom) * PATTERN_FLOOR_HEIGHT / floor_height;
    mesh.quad_with_uv(corners, shaded, true, [[first_u, 0.0], [first_u + length, 0.0], [first_u + length, top_v], [first_u, top_v]]);
}

/// The footprint's northern part, which holds the foyer and the hall, and the line (y grows to
/// the south) where it meets the back of house.
struct Foyer {
    ring: Vec<Vec2>,
    split: f32,
}

/// The direction of Piastowska, which the entrance front faces, and how squarely a front face
/// must face it.
const NORTH_EAST: Vec2 = Vec2::new(std::f32::consts::FRAC_1_SQRT_2, -std::f32::consts::FRAC_1_SQRT_2);
const MIN_FRONT_FACING: f32 = 0.55;

impl Foyer {
    fn len(&self) -> usize {
        self.ring.len()
    }

    fn edge(&self, index: usize) -> (Vec2, Vec2) {
        (self.ring[index], self.ring[(index + 1) % self.len()])
    }

    fn on_split(&self, index: usize) -> bool {
        let (start, end) = self.edge(index);
        on_split(start, end, self.split)
    }

    /// Is this edge part of the zinc front over the entrance?
    fn is_front(&self, index: usize) -> bool {
        let (start, end) = self.edge(index);
        !on_split(start, end, self.split) && out_normal(start, end).dot(NORTH_EAST) > MIN_FRONT_FACING
    }
}

fn on_split(start: Vec2, end: Vec2, split: f32) -> bool {
    (start.y - split).abs() < SPLIT_TOLERANCE && (end.y - split).abs() < SPLIT_TOLERANCE
}

fn filharmonia(mesh: &mut MeshBuilder, glow: &mut MeshBuilder, outer: &[Vec2]) {
    let (min, max) = geometry::bounds(outer);
    // the back of house is the southern end (y grows to the south)
    let split = max.y - ((max.y - min.y) * BACK_OF_HOUSE_SHARE).clamp(BACK_OF_HOUSE_MIN_DEPTH, BACK_OF_HOUSE_MAX_DEPTH);
    let back = clip_half_plane(outer, -Vec2::Y, -split);
    let foyer = Foyer { ring: clip_half_plane(outer, Vec2::Y, split), split };
    back_of_house(mesh, &back, split);
    if foyer.len() < 3 {
        return;
    }
    let sign_span = foyer_walls(mesh, glow, &foyer);
    for triangle in geometry::triangulate(&foyer.ring, &[]) {
        mesh.triangle(to_3d(triangle[0], ROOF_HEIGHT), to_3d(triangle[1], ROOF_HEIGHT), to_3d(triangle[2], ROOF_HEIGHT), shade(ZINC, Vec3::Y));
    }
    if let Some((start, end)) = sign_span {
        entrance(mesh, glow, start, end);
    }
    concert_hall(mesh, glow, &foyer);
}

/// The back of house: clinker panels, four storeys and a parapet, with a flat roof.
fn back_of_house(mesh: &mut MeshBuilder, back: &[Vec2], split: f32) {
    if back.len() < 3 {
        return;
    }
    let count = back.len();
    for index in 0..count {
        let (start, end) = (back[index], back[(index + 1) % count]);
        if on_split(start, end, split) {
            continue;
        }
        wall(mesh, start, end, 0.0, BACK_OF_HOUSE_HEIGHT, CLINKER, Facade::Brick, STOREY);
        let normal = out_normal(start, end);
        mesh.quad(
            [
                to_3d(start, BACK_OF_HOUSE_HEIGHT),
                to_3d(end, BACK_OF_HOUSE_HEIGHT),
                to_3d(end, BACK_OF_HOUSE_HEIGHT + BACK_PARAPET),
                to_3d(start, BACK_OF_HOUSE_HEIGHT + BACK_PARAPET),
            ],
            shade(CLINKER, Vec3::new(normal.x, 0.0, normal.y)),
        );
    }
    for triangle in geometry::triangulate(back, &[]) {
        mesh.triangle(
            to_3d(triangle[0], BACK_OF_HOUSE_HEIGHT),
            to_3d(triangle[1], BACK_OF_HOUSE_HEIGHT),
            to_3d(triangle[2], BACK_OF_HOUSE_HEIGHT),
            shade(BACK_ROOF, Vec3::Y),
        );
    }
}

/// The glazed ground floor under the zinc front, which leans out above it by `FRONT_LEAN` at the roof.
const GLAZED_GROUND_FLOOR: f32 = 4.6;
const FRONT_LEAN: f32 = 2.4;
/// Standing seams of the zinc sheet: their spacing, half-width and how far they stand out.
const SEAM_SPACING: f32 = 1.4;
const SEAM_HALF_WIDTH: f32 = 0.04;
const SEAM_PROJECTION: f32 = 0.04;
/// The slope of the seams' faces, for their shading.
const SEAM_TILT: f32 = 0.2;
/// The sign keeps this share of its face's length clear of a neighbouring front face.
const SIGN_END_INSET: f32 = 0.15;
/// The foyer's light spills this far out onto the square at night.
const SPILL_DISTANCE: f32 = 3.0;
const SPILL_REACH: f32 = 4.0;
const GROUND_GLOW_HEIGHT: f32 = 0.4;

/// How far out the zinc front leans at height `y`.
fn lean(y: f32) -> f32 {
    FRONT_LEAN * ((y - GLAZED_GROUND_FLOOR) / (ROOF_HEIGHT - GLAZED_GROUND_FLOOR)).clamp(0.0, 1.0)
}

/// The foyer's walls: glass sides, the zinc front leaning out over the entrance and the zinc
/// over the back of house. Returns where along the longest front face the name goes.
fn foyer_walls(mesh: &mut MeshBuilder, glow: &mut MeshBuilder, foyer: &Foyer) -> Option<(Vec2, Vec2)> {
    let count = foyer.len();
    let height = ROOF_HEIGHT;
    let mut sign_span: Option<(Vec2, Vec2)> = None;
    for index in 0..count {
        let (start, end) = foyer.edge(index);
        let normal = out_normal(start, end);
        let wall_shade = shade(ZINC, Vec3::new(normal.x, 0.0, normal.y));
        let fascia_shade = shade(ZINC_DARK, Vec3::new(normal.x, 0.0, normal.y));
        if foyer.on_split(index) {
            // above the lower back of house
            mesh.quad([to_3d(start, BACK_OF_HOUSE_HEIGHT), to_3d(end, BACK_OF_HOUSE_HEIGHT), to_3d(end, height), to_3d(start, height)], wall_shade);
        } else if foyer.is_front(index) {
            wall(mesh, start, end, 0.0, GLAZED_GROUND_FLOOR, FOYER_GLASS, Facade::Glass, STANDARD_FLOOR_HEIGHT);
            let tilt = normal * FRONT_LEAN;
            let tilted_shade = shade(ZINC, Vec3::new(normal.x, -FRONT_LEAN / (height - GLAZED_GROUND_FLOOR), normal.y));
            mesh.quad([to_3d(start, GLAZED_GROUND_FLOOR), to_3d(end, GLAZED_GROUND_FLOOR), to_3d(end + tilt, height), to_3d(start + tilt, height)], tilted_shade);
            // standing seams of the zinc sheet
            let (length, direction) = (start.distance(end), (end - start).normalize_or_zero());
            let seam_shade = shade(ZINC_SEAM, Vec3::new(normal.x, SEAM_TILT, normal.y));
            for seam in 1..(length / SEAM_SPACING) as usize {
                let point = start + direction * (seam as f32 * SEAM_SPACING) + normal * SEAM_PROJECTION;
                mesh.quad(
                    [
                        to_3d(point - direction * SEAM_HALF_WIDTH, GLAZED_GROUND_FLOOR),
                        to_3d(point + direction * SEAM_HALF_WIDTH, GLAZED_GROUND_FLOOR),
                        to_3d(point + direction * SEAM_HALF_WIDTH + tilt, height),
                        to_3d(point - direction * SEAM_HALF_WIDTH + tilt, height),
                    ],
                    seam_shade,
                );
            }
            mesh.quad([to_3d(start, height), to_3d(end, height), to_3d(end + tilt, height), to_3d(start + tilt, height)], shade(ZINC, Vec3::Y));
            mesh.quad([to_3d(start + tilt, height), to_3d(end + tilt, height), to_3d(end + tilt, height + FASCIA), to_3d(start + tilt, height + FASCIA)], fascia_shade);
            // the soffit under the lean and the ends of the folded sheet
            let previous = (index + count - 1) % count;
            let next = (index + 1) % count;
            for (corner, other) in [(start, previous), (end, next)] {
                if foyer.is_front(other) {
                    // close the wedge between two leaning faces
                    let (other_start, other_end) = foyer.edge(other);
                    let other_tilt = out_normal(other_start, other_end) * FRONT_LEAN;
                    mesh.triangle(to_3d(corner, GLAZED_GROUND_FLOOR), to_3d(corner + tilt, height), to_3d(corner + other_tilt, height), tilted_shade);
                    mesh.triangle(to_3d(corner, height), to_3d(corner + tilt, height), to_3d(corner + other_tilt, height), shade(ZINC, Vec3::Y));
                    mesh.quad(
                        [to_3d(corner + tilt, height), to_3d(corner + other_tilt, height), to_3d(corner + other_tilt, height + FASCIA), to_3d(corner + tilt, height + FASCIA)],
                        fascia_shade,
                    );
                } else {
                    let side = perp(normal);
                    mesh.triangle(to_3d(corner, GLAZED_GROUND_FLOOR), to_3d(corner, height + FASCIA), to_3d(corner + tilt, height + FASCIA), shade(ZINC_DARK, Vec3::new(side.x, 0.0, side.y)));
                }
            }
            if sign_span.is_none_or(|(span_start, span_end)| span_start.distance(span_end) < start.distance(end)) {
                // the sign keeps clear of a neighbouring front face, which can hide its end
                let start_clear = foyer.is_front((index + count - 2) % count) || foyer.is_front(previous);
                let end_clear = foyer.is_front((index + 2) % count) || foyer.is_front(next);
                let sign_start = if start_clear { start + (end - start) * SIGN_END_INSET } else { start };
                let sign_end = if end_clear { end - (end - start) * SIGN_END_INSET } else { end };
                sign_span = Some((sign_start, sign_end));
            }
        } else {
            wall(mesh, start, end, 0.0, height, FOYER_GLASS, Facade::Glass, STANDARD_FLOOR_HEIGHT);
            mesh.quad([to_3d(start, height), to_3d(end, height), to_3d(end, height + FASCIA), to_3d(start, height + FASCIA)], fascia_shade);
            // the foyer's light spills onto the square at night
            let middle = (start + end) * 0.5 + normal * SPILL_DISTANCE;
            let half_span = (end - start) * 0.5;
            glow.glow_fan(to_3d(middle, GROUND_GLOW_HEIGHT), Vec3::new(half_span.x, 0.0, half_span.y), Vec3::new(normal.x, 0.0, normal.y) * SPILL_REACH, FOYER_SPILL, MATERIAL_POOL);
            glow.light(spill_light((start + end) * 0.5, normal, FOYER_SPILL, SPILL_DISTANCE + SPILL_REACH));
        }
    }
    sign_span
}

/// The entrance canopy: a share of its face's length (at most a maximum) each side of its
/// middle, reaching out over the pavement.
const CANOPY_LENGTH_SHARE: f32 = 0.3;
const CANOPY_MAX_HALF_LENGTH: f32 = 7.0;
const CANOPY_HALF_DEPTH: f32 = 1.6;
const CANOPY_BOTTOM: f32 = 3.9;
const CANOPY_TOP: f32 = 4.15;
/// The lit doors under it.
const DOORS_HALF_WIDTH: f32 = 2.0;
const DOORS_PROJECTION: f32 = 0.06;
const DOORS_BOTTOM: f32 = 0.3;
const DOORS_TOP: f32 = 3.0;
const ENTRANCE_GLOW_DISTANCE: f32 = 2.5;
const ENTRANCE_GLOW_EXTRA_WIDTH: f32 = 1.0;
const ENTRANCE_GLOW_REACH: f32 = 3.5;
/// The name on the zinc front: its letters' baseline, height, and how far they stand off the
/// leaning sheet (measured at mid-letter).
const SIGN_BASELINE: f32 = 11.5;
const SIGN_LETTER_HEIGHT: f32 = 1.0;
const SIGN_MID_LETTER: f32 = 0.6;
const SIGN_STAND_OFF: f32 = 0.12;

/// The entrance under a canopy on the front face between `start` and `end`, and the name above it.
fn entrance(mesh: &mut MeshBuilder, glow: &mut MeshBuilder, start: Vec2, end: Vec2) {
    let normal = out_normal(start, end);
    let direction = (end - start).normalize();
    let middle = (start + end) * 0.5;
    let half_length = (start.distance(end) * CANOPY_LENGTH_SHARE).min(CANOPY_MAX_HALF_LENGTH);
    oriented_box(mesh, middle + normal * CANOPY_HALF_DEPTH, direction, half_length, CANOPY_HALF_DEPTH, CANOPY_BOTTOM, CANOPY_TOP, ZINC_DARK, None);
    mesh.quad_with_corner_colors(
        [
            to_3d(middle - direction * DOORS_HALF_WIDTH + normal * DOORS_PROJECTION, DOORS_BOTTOM),
            to_3d(middle + direction * DOORS_HALF_WIDTH + normal * DOORS_PROJECTION, DOORS_BOTTOM),
            to_3d(middle + direction * DOORS_HALF_WIDTH + normal * DOORS_PROJECTION, DOORS_TOP),
            to_3d(middle - direction * DOORS_HALF_WIDTH + normal * DOORS_PROJECTION, DOORS_TOP),
        ],
        [DOOR_LIGHT; 4],
        MATERIAL_GLOW,
    );
    glow.glow_fan(
        to_3d(middle + normal * ENTRANCE_GLOW_DISTANCE, GROUND_GLOW_HEIGHT),
        Vec3::new(direction.x, 0.0, direction.y) * (half_length + ENTRANCE_GLOW_EXTRA_WIDTH),
        Vec3::new(normal.x, 0.0, normal.y) * ENTRANCE_GLOW_REACH,
        ENTRANCE_GLOW,
        MATERIAL_POOL,
    );
    glow.light(spill_light(middle, normal, ENTRANCE_GLOW, ENTRANCE_GLOW_DISTANCE + ENTRANCE_GLOW_REACH));
    let stand_off = lean(SIGN_BASELINE + SIGN_MID_LETTER) + SIGN_STAND_OFF;
    lettering(mesh, glow, start + normal * stand_off, end + normal * stand_off, SIGN_BASELINE, SIGN_LETTER_HEIGHT, "FILHARMONIA KOSZALIŃSKA", SIGN);
}

/// The hall's box before clipping: from its corner on the west wall, along it to the north and
/// in from it, starting a little past the corner and reaching a little out of the wall.
const HALL_LENGTH: f32 = 28.0;
const HALL_DEPTH: f32 = 24.0;
const HALL_START: f32 = 1.0;
const HALL_OUT: f32 = 2.0;
/// It keeps this far inside the other walls, and gets a fold in the middle of edges longer than this.
const HALL_WALL_CLEARANCE: f32 = 3.0;
const MIN_FOLDED_EDGE: f32 = 6.0;
/// The hall stands this far below the glazed ground floor's top.
const HALL_BASE_BELOW_GLAZING: f32 = 0.8;
/// The top edge: folded in and out round the hall, leaning out over the square on the west,
/// rising from above the roof to over the stage (south).
const FOLD_OUT: f32 = 1.8;
const FOLD_IN: f32 = -0.8;
const WEST_SIDE_TOLERANCE: f32 = 0.5;
const WEST_LEAN: f32 = 3.2;
const WEST_LEAN_FOLD: f32 = 1.2;
const HALL_ABOVE_ROOF: f32 = 1.4;
const HALL_RISE_TO_STAGE: f32 = 5.0;
const HALL_FOLD_RISE: f32 = 1.2;
/// The middle of the hall, for facing its facets out, is this far above the roof halfway up.
const HALL_CENTRE_ABOVE_ROOF: f32 = 4.0;
const HALL_APEX_RISE: f32 = 0.8;
/// Floodlights on the wooden prow over the square.
const PROW_OUT: f32 = 1.5;
const PROW_FLOODLIGHT_OUT: f32 = 1.5;
const PROW_FLOODLIGHT_HEIGHT_SHARE: f32 = 0.75;
const PROW_GLOW_HALF_WIDTH: f32 = 12.0;
const PROW_FLOODLIGHT_REACH: f32 = 7.0;
const SQUARE_GLOW_OUT: f32 = 4.0;
const SQUARE_GLOW_REACH: f32 = 4.0;

/// The concert hall: a faceted body of natural wood. It stands over the foyer, rises above the
/// roof and breaks out through the glass of the west front, leaning over the square.
fn concert_hall(mesh: &mut MeshBuilder, glow: &mut MeshBuilder, foyer: &Foyer) {
    let count = foyer.len();
    let height = ROOF_HEIGHT;
    let west = (0..count)
        .filter(|&index| !foyer.on_split(index))
        .max_by(|&first, &second| {
            // the longest edge facing west
            let score = |index: usize| {
                let (start, end) = foyer.edge(index);
                -out_normal(start, end).x * start.distance(end)
            };
            score(first).total_cmp(&score(second))
        })
        .unwrap();
    let (west_start, west_end) = foyer.edge(west);
    let west_out = out_normal(west_start, west_end);
    let mut north = (west_end - west_start).normalize();
    if north.y > 0.0 {
        north = -north;
    }
    // where the west wall meets the back of house
    let origin = west_start + (west_end - west_start) * ((foyer.split - west_start.y) / (west_end.y - west_start.y));
    let inward = -west_out;
    let corner = |along: f32, into: f32| origin + north * along + inward * into;
    let mut hall = vec![corner(HALL_START, -HALL_OUT), corner(HALL_START, HALL_DEPTH), corner(HALL_LENGTH, HALL_DEPTH), corner(HALL_LENGTH, -HALL_OUT)];
    if geometry::signed_area(&hall) < 0.0 {
        hall.reverse();
    }
    // keep inside the other walls (but not the west one or the back of house; notches in the
    // outline that face the hall are not walls it could cross)
    let box_centre = geometry::centroid(&hall);
    for index in 0..count {
        let (start, end) = foyer.edge(index);
        let normal = out_normal(start, end);
        if index == west || foyer.on_split(index) || (box_centre - start).dot(normal) > 0.0 {
            continue;
        }
        hall = clip_half_plane(&hall, normal, start.dot(normal) - HALL_WALL_CLEARANCE);
    }
    if hall.len() < 3 {
        return;
    }
    // more vertices for folds: a midpoint on every long edge
    let mut ring = Vec::new();
    for index in 0..hall.len() {
        let (start, end) = (hall[index], hall[(index + 1) % hall.len()]);
        ring.push(start);
        if start.distance(end) > MIN_FOLDED_EDGE {
            ring.push((start + end) * 0.5);
        }
    }
    let hall_centre = geometry::centroid(&ring);
    let base_height = GLAZED_GROUND_FLOOR - HALL_BASE_BELOW_GLAZING;
    let (south_y, north_y) = (ring.iter().map(|point| point.y).fold(f32::MIN, f32::max), ring.iter().map(|point| point.y).fold(f32::MAX, f32::min));
    let top: Vec<Vec3> = ring
        .iter()
        .enumerate()
        .map(|(index, point)| {
            let folded_out = index % 2 == 1;
            let southness = ((point.y - north_y) / (south_y - north_y).max(1.0)).clamp(0.0, 1.0);
            let on_west_side = (*point - origin).dot(inward) < WEST_SIDE_TOLERANCE;
            let fold = if folded_out { FOLD_OUT } else { FOLD_IN };
            let moved = if on_west_side {
                *point - inward * (WEST_LEAN + WEST_LEAN_FOLD * (index % 2) as f32)
            } else {
                *point + (*point - hall_centre).normalize_or_zero() * fold
            };
            to_3d(moved, height + HALL_ABOVE_ROOF + HALL_RISE_TO_STAGE * southness + if folded_out { HALL_FOLD_RISE } else { 0.0 })
        })
        .collect();
    let base: Vec<Vec3> = ring.iter().map(|point| to_3d(*point, base_height)).collect();
    let centre = to_3d(hall_centre, (base_height + height + HALL_CENTRE_ABOVE_ROOF) * 0.5);
    let corners = ring.len();
    for index in 0..corners {
        let next = (index + 1) % corners;
        let color = if index % 2 == 0 { WOOD } else { WOOD_SHADED };
        facet(mesh, base[index], base[next], top[next], color, centre);
        facet(mesh, base[index], top[next], top[index], color, centre);
        battens(mesh, base[index], base[next], top[index], top[next], centre);
    }
    // the hall's roof is zinc like the rest; its underside over the square is dark wood
    let apex = to_3d(hall_centre, top.iter().map(|point| point.y).sum::<f32>() / corners as f32 + HALL_APEX_RISE);
    for index in 0..corners {
        let next = (index + 1) % corners;
        facet(mesh, top[index], top[next], apex, ZINC, to_3d(hall_centre, 0.0));
    }
    for triangle in geometry::triangulate(&ring, &[]) {
        mesh.triangle(to_3d(triangle[0], base_height), to_3d(triangle[1], base_height), to_3d(triangle[2], base_height), shade(WOOD_DARK, -Vec3::Y));
    }
    // floodlights on the wooden prow over the square
    let prow = origin + north * (HALL_LENGTH * 0.5) - inward * PROW_OUT;
    let along_north = Vec3::new(north.x, 0.0, north.y);
    glow.glow_fan(
        to_3d(prow - inward * PROW_FLOODLIGHT_OUT, height * PROW_FLOODLIGHT_HEIGHT_SHARE),
        along_north * PROW_GLOW_HALF_WIDTH,
        Vec3::Y * PROW_FLOODLIGHT_REACH,
        PROW_FLOODLIGHT,
        MATERIAL_POOL,
    );
    let lit = to_3d(prow - inward * PROW_FLOODLIGHT_OUT, height * PROW_FLOODLIGHT_HEIGHT_SHARE);
    let out = -Vec3::new(inward.x, 0.0, inward.y);
    glow.light(Light::floodlight(lit, out, PROW_GLOW_HALF_WIDTH, PROW_FLOODLIGHT_REACH, 0.0, PROW_FLOODLIGHT, PROW_LIGHT_BRIGHTNESS));
    glow.glow_fan(
        to_3d(prow - inward * SQUARE_GLOW_OUT, GROUND_GLOW_HEIGHT),
        along_north * PROW_GLOW_HALF_WIDTH,
        Vec3::new(west_out.x, 0.0, west_out.y) * SQUARE_GLOW_REACH,
        SQUARE_GLOW,
        MATERIAL_POOL,
    );
}

/// The light spilling out of glass at `middle` (in plan, on the glass) facing `normal`, in the
/// hue of `color`, onto a pool reaching `reach` out from the glass (m).
fn spill_light(middle: Vec2, normal: Vec2, color: [u8; 3], reach: f32) -> Light {
    let out = Vec3::new(normal.x, -SPILL_LIGHT_DIP, normal.y);
    Light::aimed(to_3d(middle + normal * SPILL_LIGHT_OUT, SPILL_LIGHT_HEIGHT), out, color, SPILL_LIGHT_BRIGHTNESS, reach + SPILL_LIGHT_PAST_POOL, SPILL_LIGHT_CONE)
}

/// A normal of the plane through `first`, `second` and `third`, turned away from `centre`
/// (seen from `towards`, a point on the face).
fn outward_normal(first: Vec3, second: Vec3, third: Vec3, towards: Vec3, centre: Vec3) -> Vec3 {
    let normal = (second - first).cross(third - first).normalize_or_zero();
    if normal.dot(towards - centre) < 0.0 { -normal } else { normal }
}

/// Battens are spaced this far apart, this wide and standing this far off the facet.
const BATTEN_SPACING: f32 = 1.1;
const BATTEN_HALF_WIDTH: f32 = 0.07;
const BATTEN_STAND_OFF: f32 = 0.05;

/// Vertical timber battens over a facet of the hall (bottom edge from `bottom_start` to
/// `bottom_end`, top edge from `top_start` to `top_end`).
fn battens(mesh: &mut MeshBuilder, bottom_start: Vec3, bottom_end: Vec3, top_start: Vec3, top_end: Vec3, centre: Vec3) {
    let normal = outward_normal(bottom_start, bottom_end, top_start, (bottom_start + top_end) * 0.5, centre);
    let count = ((bottom_end - bottom_start).length() / BATTEN_SPACING) as usize;
    let color = shade(WOOD_DARK, normal);
    for index in 1..count {
        let along = index as f32 / count as f32;
        let (bottom, top) = (bottom_start.lerp(bottom_end, along) + normal * BATTEN_STAND_OFF, top_start.lerp(top_end, along) + normal * BATTEN_STAND_OFF);
        let half_width = (bottom_end - bottom_start).normalize_or_zero() * BATTEN_HALF_WIDTH;
        mesh.quad([bottom - half_width, bottom + half_width, top + half_width, top - half_width], color);
    }
}

/// A triangle shaded by its own normal, facing away from `centre` (the facets of the hall).
fn facet(mesh: &mut MeshBuilder, first: Vec3, second: Vec3, third: Vec3, color: [u8; 3], centre: Vec3) {
    let normal = outward_normal(first, second, third, (first + second + third) / 3.0, centre);
    mesh.triangle(first, second, third, shade(color, normal));
}
