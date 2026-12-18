//! The structures that carry raised roads and railways: bridge decks with parapets and piers,
//! embankments with guard rails on the ramps, abutments where they meet, and tunnel boxes under
//! what passes over a tunnel.

use super::chunks::Chunks;
use super::elevation::Elevation;
use super::polyline::perp;
use crate::render::{shade, Light, MeshBuilder, MATERIAL_GLOW};
use crate::terrain::{bed, height};
use macroquad::math::{Vec2, Vec3};

const CONCRETE: [u8; 3] = [168, 160, 172];
const CONCRETE_DARK: [u8; 3] = [118, 110, 128];
const EMBANKMENT: [u8; 3] = [92, 124, 78];
const GUARD_RAIL: [u8; 3] = [196, 196, 206];

/// A low wall that stops vehicles between two heights (bridge parapets, guard rails).
pub struct Barrier {
    pub start: Vec2,
    pub end: Vec2,
    pub bottom: f32,
    pub top: f32,
}

/// Barriers stop what is from this far below the road to this far above it.
const BARRIER_REACH_BELOW: f32 = 0.6;
const BARRIER_REACH_ABOVE: f32 = 1.4;

impl Barrier {
    /// A barrier from `start` to `end` beside a road at heights `start_height` and `end_height`.
    fn beside_road(start: Vec2, end: Vec2, start_height: f32, end_height: f32) -> Barrier {
        Barrier { start, end, bottom: start_height.min(end_height) - BARRIER_REACH_BELOW, top: start_height.max(end_height) + BARRIER_REACH_ABOVE }
    }
}

/// Wall quad between two points, each from its first height to its second, shaded for its facing.
fn wall(mesh: &mut MeshBuilder, start: Vec2, end: Vec2, start_heights: (f32, f32), end_heights: (f32, f32), color: [u8; 3], facing: Vec2) {
    let color = shade(color, Vec3::new(facing.x, 0.0, facing.y));
    mesh.quad(
        [
            Vec3::new(start.x, start_heights.0, start.y),
            Vec3::new(end.x, end_heights.0, end.y),
            Vec3::new(end.x, end_heights.1, end.y),
            Vec3::new(start.x, start_heights.1, start.y),
        ],
        color,
    );
}

/// Box standing at `centre`, oriented along `direction`, `half_length` and `half_width` in
/// size, from height `bottom` to `top`.
fn pier(mesh: &mut MeshBuilder, centre: Vec2, direction: Vec2, half_length: f32, half_width: f32, bottom: f32, top: f32) {
    let across = perp(direction);
    let corners = [
        centre - direction * half_length - across * half_width,
        centre + direction * half_length - across * half_width,
        centre + direction * half_length + across * half_width,
        centre - direction * half_length + across * half_width,
    ];
    for corner in 0..4 {
        let (start, end) = (corners[corner], corners[(corner + 1) % 4]);
        let outwards = perp(end - start).normalize_or_zero() * -1.0;
        wall(mesh, start, end, (bottom, top), (bottom, top), CONCRETE_DARK, outwards);
    }
}

/// What a raised line carries: its half width (road and pavements), the height of its surface
/// above the profile, and the colour of the neon trim along its parapets, if any.
pub struct Deck {
    pub half_width: f32,
    pub surface_lift: f32,
    pub trim: Option<[u8; 3]>,
}

/// The deck reaches this far beyond what it carries.
const DECK_OVERHANG: f32 = 0.4;
/// Structures are built in pieces of at most this length along the line.
const STRUCTURE_PIECE_LENGTH: f32 = 4.0;
/// Outside a bridge, a line this high above the ground over what it crosses still gets a deck.
const MIN_DECK_OFFSET: f32 = 0.3;
/// The slab of a deck is this thick below the road, its top lies this far under the road, and
/// its parapets are this high and this thick.
const SLAB_DEPTH: f32 = 0.9;
const SLAB_TOP_BELOW_ROAD: f32 = 0.04;
const PARAPET_HEIGHT: f32 = 1.0;
const PARAPET_THICKNESS: f32 = 0.3;
/// The parapet's inner face reaches this far below the road (to close the gap at the kerb).
const PARAPET_FOOT_BELOW_ROAD: f32 = 0.05;
/// The neon trim runs on top of the parapet (a hair above it, at this height above the road),
/// between these distances from its outer face.
const TRIM_HEIGHT: f32 = 1.02;
/// The trim's light on the parapet, the road beside it and what lies below the deck: on every
/// this many pieces, from this far over the trim (m), shining down, this bright, reaching this far
/// (m) in a cone of this half angle (radians).
const TRIM_LIGHT_PIECES: usize = 3;
const TRIM_LIGHT_ABOVE: f32 = 0.3;
const TRIM_LIGHT_BRIGHTNESS: f32 = 2.0;
const TRIM_LIGHT_RANGE: f32 = 10.0;
const TRIM_LIGHT_CONE: f32 = 1.3;
const TRIM_OUTER_INSET: f32 = 0.12;
const TRIM_INNER_INSET: f32 = 0.18;
/// Piers stand at least this far apart, under decks at least this high, half this long along
/// the line and this share of the deck's width across it, sunk this far into the ground and
/// reaching this far under the road.
const PIER_SPACING: f32 = 22.0;
/// (the first pier comes after a shorter stretch)
const FIRST_PIER_HEAD_START: f32 = 10.0;
const MIN_PIER_OFFSET: f32 = 2.6;
const PIER_HALF_LENGTH: f32 = 0.7;
const PIER_WIDTH_SHARE: f32 = 0.7;
const PIER_SINK: f32 = 0.5;
const PIER_TOP_BELOW_ROAD: f32 = 0.85;
/// Piers keep this much further from what passes below than the deck's span margin requires
/// (negative: they may stand a little inside the margin).
const PIER_CLEARANCE: f32 = -1.5;
/// Ramps higher than this get embankments, those higher than the next guard rails.
const MIN_EMBANKMENT_OFFSET: f32 = 0.25;
const MIN_GUARD_RAIL_OFFSET: f32 = 1.5;
/// Embankments slope this many metres out per metre down, reach this far beyond the slope's
/// foot and sink this far into the ground there; their top lies this far below the road.
const EMBANKMENT_SLOPE: f32 = 1.6;
const EMBANKMENT_FOOT_MARGIN: f32 = 0.3;
const EMBANKMENT_SINK: f32 = 0.4;
const EMBANKMENT_TOP_BELOW_ROAD: f32 = 0.06;
/// Guard rails stand this far inside the embankment's edge, from this height to this height
/// above the road.
const GUARD_RAIL_INSET: f32 = 0.2;
const GUARD_RAIL_BOTTOM: f32 = 0.45;
const GUARD_RAIL_TOP: f32 = 0.8;
/// Abutments reach this far into the ground.
const ABUTMENT_SINK: f32 = 0.5;

/// Bridge decks, embankments and parapets along raised line `line` (`points` being its
/// polyline). Parapets and guard rails also go into `barriers`.
pub fn structures(chunks: &mut Chunks, elevation: &Elevation, line: usize, points: &[Vec2], deck: Deck, barriers: &mut Vec<Barrier>) {
    let profile = &elevation.profiles[line];
    if !profile.raised() {
        return;
    }
    let Deck { half_width, surface_lift, trim } = deck;
    let half_width = half_width + DECK_OVERHANG;
    let mut since_pier = FIRST_PIER_HEAD_START;
    let mut previous_was_deck: Option<bool> = None;
    for segment in 0..points.len() - 1 {
        let (start, end) = (points[segment], points[segment + 1]);
        let length = start.distance(end);
        if length < 1e-3 {
            continue;
        }
        let direction = (end - start) / length;
        let across = perp(direction);
        let pieces = (length / STRUCTURE_PIECE_LENGTH).ceil().max(1.0) as usize;
        for piece in 0..pieces {
            let (start_fraction, end_fraction) = (piece as f32 / pieces as f32, (piece + 1) as f32 / pieces as f32);
            let (piece_start, piece_end) = (start.lerp(end, start_fraction), start.lerp(end, end_fraction));
            let (start_height, _) = profile.centre(points, segment, start_fraction);
            let (end_height, _) = profile.centre(points, segment, end_fraction);
            let middle = (piece_start + piece_end) * 0.5;
            let offset = (start_height + end_height) * 0.5 - height(middle);
            let is_deck = profile.deck[segment] || (offset > MIN_DECK_OFFSET && elevation.over_lower_line(line, middle, 0.0));
            let mesh = chunks.absolute(middle);
            // the surface's height at the ends of the piece
            let (start_surface, end_surface) = (start_height + surface_lift, end_height + surface_lift);
            if is_deck {
                for side in [-1.0f32, 1.0] {
                    let outwards = across * side;
                    let (outer_start, outer_end) = (piece_start + outwards * half_width, piece_end + outwards * half_width);
                    let slab_bottom = (start_height - SLAB_DEPTH, end_height - SLAB_DEPTH);
                    if railing_blocked(elevation, line, [outer_start, outer_end], (start_surface, end_surface)) {
                        // another deck carries on beside this one: just the slab edge
                        wall(mesh, outer_start, outer_end, (slab_bottom.0, start_surface - SLAB_TOP_BELOW_ROAD), (slab_bottom.1, end_surface - SLAB_TOP_BELOW_ROAD), CONCRETE, outwards);
                        continue;
                    }
                    // slab edge and parapet
                    let (start_top, end_top) = (start_surface + PARAPET_HEIGHT, end_surface + PARAPET_HEIGHT);
                    wall(mesh, outer_start, outer_end, (slab_bottom.0, start_top), (slab_bottom.1, end_top), CONCRETE, outwards);
                    let (inner_start, inner_end) = (outer_start - outwards * PARAPET_THICKNESS, outer_end - outwards * PARAPET_THICKNESS);
                    wall(mesh, inner_start, inner_end, (start_surface - PARAPET_FOOT_BELOW_ROAD, start_top), (end_surface - PARAPET_FOOT_BELOW_ROAD, end_top), CONCRETE, -outwards);
                    mesh.quad(
                        [
                            Vec3::new(inner_start.x, start_top, inner_start.y),
                            Vec3::new(inner_end.x, end_top, inner_end.y),
                            Vec3::new(outer_end.x, end_top, outer_end.y),
                            Vec3::new(outer_start.x, start_top, outer_start.y),
                        ],
                        shade(CONCRETE, Vec3::Y),
                    );
                    if let Some(trim_color) = trim {
                        let (trim_outer_start, trim_outer_end) = (outer_start - outwards * TRIM_OUTER_INSET, outer_end - outwards * TRIM_OUTER_INSET);
                        let (trim_inner_start, trim_inner_end) = (outer_start - outwards * TRIM_INNER_INSET, outer_end - outwards * TRIM_INNER_INSET);
                        let (start_trim, end_trim) = (start_surface + TRIM_HEIGHT, end_surface + TRIM_HEIGHT);
                        mesh.quad_with_corner_colors(
                            [
                                Vec3::new(trim_inner_start.x, start_trim, trim_inner_start.y),
                                Vec3::new(trim_inner_end.x, end_trim, trim_inner_end.y),
                                Vec3::new(trim_outer_end.x, end_trim, trim_outer_end.y),
                                Vec3::new(trim_outer_start.x, start_trim, trim_outer_start.y),
                            ],
                            [trim_color; 4],
                            MATERIAL_GLOW,
                        );
                        if piece % TRIM_LIGHT_PIECES == 0 {
                            let middle_trim = (trim_outer_start + trim_outer_end + trim_inner_start + trim_inner_end) * 0.25;
                            let position = Vec3::new(middle_trim.x, (start_trim + end_trim) * 0.5 + TRIM_LIGHT_ABOVE, middle_trim.y);
                            mesh.light(Light::aimed(position, Vec3::NEG_Y, trim_color, TRIM_LIGHT_BRIGHTNESS, TRIM_LIGHT_RANGE, TRIM_LIGHT_CONE).nearby());
                        }
                    }
                    barriers.push(Barrier::beside_road(inner_start, inner_end, start_height, end_height));
                }
                // deck top under the road (beyond its edges) and the soffit
                let (left_start, left_end) = (piece_start - across * half_width, piece_end - across * half_width);
                let (right_end, right_start) = (piece_end + across * half_width, piece_start + across * half_width);
                let (start_slab_top, end_slab_top) = (start_surface - SLAB_TOP_BELOW_ROAD, end_surface - SLAB_TOP_BELOW_ROAD);
                mesh.quad(
                    [
                        Vec3::new(left_start.x, start_slab_top, left_start.y),
                        Vec3::new(left_end.x, end_slab_top, left_end.y),
                        Vec3::new(right_end.x, end_slab_top, right_end.y),
                        Vec3::new(right_start.x, start_slab_top, right_start.y),
                    ],
                    shade(CONCRETE_DARK, Vec3::Y),
                );
                let (start_soffit, end_soffit) = (start_height - SLAB_DEPTH, end_height - SLAB_DEPTH);
                mesh.quad(
                    [
                        Vec3::new(left_start.x, start_soffit, left_start.y),
                        Vec3::new(left_end.x, end_soffit, left_end.y),
                        Vec3::new(right_end.x, end_soffit, right_end.y),
                        Vec3::new(right_start.x, start_soffit, right_start.y),
                    ],
                    shade(CONCRETE_DARK, -Vec3::Y),
                );
                // piers where the deck is high enough, not standing in what passes below
                since_pier += length / pieces as f32;
                // (under water, from its bed)
                let ground = bed(middle);
                if since_pier > PIER_SPACING && offset > MIN_PIER_OFFSET && !elevation.over_lower_line(line, middle, PIER_CLEARANCE) {
                    since_pier = 0.0;
                    pier(mesh, middle, direction, PIER_HALF_LENGTH, half_width * PIER_WIDTH_SHARE, ground - PIER_SINK, (start_height + end_height) * 0.5 - PIER_TOP_BELOW_ROAD);
                }
            } else if offset > MIN_EMBANKMENT_OFFSET && !elevation.over_lower_line(line, middle, EMBANKMENT_SLOPE * offset) {
                // embankment: grassy slopes down to the ground
                for side in [-1.0f32, 1.0] {
                    let outwards = across * side;
                    let (edge_start, edge_end) = (piece_start + outwards * half_width, piece_end + outwards * half_width);
                    let (start_offset, end_offset) = ((start_height - height(piece_start)).max(0.0), (end_height - height(piece_end)).max(0.0));
                    let foot_start = edge_start + outwards * (EMBANKMENT_SLOPE * start_offset + EMBANKMENT_FOOT_MARGIN);
                    let foot_end = edge_end + outwards * (EMBANKMENT_SLOPE * end_offset + EMBANKMENT_FOOT_MARGIN);
                    let slope_normal = Vec3::new(across.x * side, EMBANKMENT_SLOPE, across.y * side);
                    mesh.quad(
                        [
                            Vec3::new(edge_start.x, start_surface - EMBANKMENT_TOP_BELOW_ROAD, edge_start.y),
                            Vec3::new(edge_end.x, end_surface - EMBANKMENT_TOP_BELOW_ROAD, edge_end.y),
                            Vec3::new(foot_end.x, height(foot_end) - EMBANKMENT_SINK, foot_end.y),
                            Vec3::new(foot_start.x, height(foot_start) - EMBANKMENT_SINK, foot_start.y),
                        ],
                        shade(EMBANKMENT, slope_normal),
                    );
                    if offset > MIN_GUARD_RAIL_OFFSET && !railing_blocked(elevation, line, [edge_start, edge_end], (start_surface, end_surface)) {
                        let (rail_start, rail_end) = (edge_start - outwards * GUARD_RAIL_INSET, edge_end - outwards * GUARD_RAIL_INSET);
                        wall(
                            mesh,
                            rail_start,
                            rail_end,
                            (start_surface + GUARD_RAIL_BOTTOM, start_surface + GUARD_RAIL_TOP),
                            (end_surface + GUARD_RAIL_BOTTOM, end_surface + GUARD_RAIL_TOP),
                            GUARD_RAIL,
                            outwards,
                        );
                        barriers.push(Barrier::beside_road(rail_start, rail_end, start_height, end_height));
                    }
                }
            }
            // abutment where a deck meets an embankment
            if previous_was_deck.is_some_and(|was_deck| was_deck != is_deck) {
                let start_offset = start_height - height(piece_start);
                if start_offset > MIN_EMBANKMENT_OFFSET {
                    abutment(mesh, piece_start, across, half_width, start_surface, start_offset);
                }
            }
            previous_was_deck = Some(is_deck);
        }
    }
}

/// Would a railing from `ends[0]` to `ends[1]` (at heights `heights`) stand on another raised line?
fn railing_blocked(elevation: &Elevation, line: usize, ends: [Vec2; 2], heights: (f32, f32)) -> bool {
    [(ends[0], heights.0), ((ends[0] + ends[1]) * 0.5, (heights.0 + heights.1) * 0.5), (ends[1], heights.1)]
        .iter()
        .any(|&(point, point_height)| elevation.on_other_raised_line(line, point, point_height))
}

/// The wall across the line where a deck meets an embankment at `centre`, from the road's
/// surface (`surface`, `offset` above the ground) down to the foot of the embankment's slopes.
fn abutment(mesh: &mut MeshBuilder, centre: Vec2, across: Vec2, half_width: f32, surface: f32, offset: f32) {
    let foot_half_width = half_width + EMBANKMENT_SLOPE * offset + EMBANKMENT_FOOT_MARGIN;
    let (left, right) = (centre - across * half_width, centre + across * half_width);
    let (left_foot, right_foot) = (centre - across * foot_half_width, centre + across * foot_half_width);
    let color = shade(CONCRETE, Vec3::new(across.y, 0.0, -across.x));
    mesh.quad(
        [
            Vec3::new(left_foot.x, height(left_foot) - ABUTMENT_SINK, left_foot.y),
            Vec3::new(right_foot.x, height(right_foot) - ABUTMENT_SINK, right_foot.y),
            Vec3::new(right.x, surface, right.y),
            Vec3::new(left.x, surface, left.y),
        ],
        color,
    );
}

/// The tunnel's roof lies this far under the lowest deck above, its walls this far outside the
/// road and this far below it; tunnels lower than this are left open.
const TUNNEL_ROOF_BELOW_DECK: f32 = 1.05;
const TUNNEL_WALL_OUTSIDE_ROAD: f32 = 0.6;
const TUNNEL_WALL_BELOW_ROAD: f32 = 0.3;
const MIN_TUNNEL_HEADROOM: f32 = 3.0;
/// Tunnels are built in pieces of at most this length.
const TUNNEL_PIECE_LENGTH: f32 = 6.0;
/// The strip of light along each wall: this far below the roof, this tall, and this far off
/// the wall.
const TUNNEL_LIGHT_BELOW_ROOF: f32 = 0.6;
const TUNNEL_LIGHT_HEIGHT: f32 = 0.12;
const TUNNEL_LIGHT_INSET: f32 = 0.05;
/// The strip's light, one per piece and wall: from this far out from the strip (m), aimed down
/// and this much across the road per metre down, this bright, reaching this far (m) in a cone
/// of this half angle (radians).
const TUNNEL_LAMP_OUT: f32 = 0.2;
const TUNNEL_LAMP_LEAN: f32 = 0.5;
const TUNNEL_LAMP_BRIGHTNESS: f32 = 2.0;
const TUNNEL_LAMP_RANGE: f32 = 9.0;
const TUNNEL_LAMP_CONE: f32 = 1.2;

/// The walls and roof of a tunnel under raised lines (`line` being the one through it, of
/// half width `half_width`), lit by strips of `light`.
pub fn tunnel(chunks: &mut Chunks, elevation: &Elevation, line: usize, points: &[Vec2], half_width: f32, light: [u8; 3]) {
    let crossings = &elevation.crossings_as_lower[line];
    if crossings.is_empty() {
        return;
    }
    let profile = &elevation.profiles[line];
    // the roof is just under the lowest deck above
    let lowest_deck = crossings
        .iter()
        .map(|&crossing| {
            let crossing = &elevation.crossings[crossing];
            let upper_heights = &elevation.profiles[crossing.upper].heights;
            upper_heights[crossing.upper_segment] + (upper_heights[crossing.upper_segment + 1] - upper_heights[crossing.upper_segment]) * crossing.upper_fraction
        })
        .fold(f32::MAX, f32::min);
    let roof = lowest_deck - TUNNEL_ROOF_BELOW_DECK;
    let wall_offset = half_width + TUNNEL_WALL_OUTSIDE_ROAD;
    for segment in 0..points.len() - 1 {
        let (start, end) = (points[segment], points[segment + 1]);
        let length = start.distance(end);
        if length < 1e-3 {
            continue;
        }
        let across = perp((end - start) / length);
        let pieces = (length / TUNNEL_PIECE_LENGTH).ceil().max(1.0) as usize;
        for piece in 0..pieces {
            let (start_fraction, end_fraction) = (piece as f32 / pieces as f32, (piece + 1) as f32 / pieces as f32);
            let (piece_start, piece_end) = (start.lerp(end, start_fraction), start.lerp(end, end_fraction));
            let (start_height, _) = profile.centre(points, segment, start_fraction);
            let (end_height, _) = profile.centre(points, segment, end_fraction);
            if roof < start_height.max(end_height) + MIN_TUNNEL_HEADROOM {
                continue;
            }
            let mesh = chunks.absolute((piece_start + piece_end) * 0.5);
            for side in [-1.0f32, 1.0] {
                let outwards = across * side;
                let (wall_start, wall_end) = (piece_start + outwards * wall_offset, piece_end + outwards * wall_offset);
                wall(mesh, wall_start, wall_end, (start_height - TUNNEL_WALL_BELOW_ROAD, roof), (end_height - TUNNEL_WALL_BELOW_ROAD, roof), CONCRETE_DARK, -outwards);
                // a strip of light along each wall
                let (light_start, light_end) = (wall_start - outwards * TUNNEL_LIGHT_INSET, wall_end - outwards * TUNNEL_LIGHT_INSET);
                let light_bottom = roof - TUNNEL_LIGHT_BELOW_ROOF;
                let light_top = light_bottom + TUNNEL_LIGHT_HEIGHT;
                mesh.quad_with_corner_colors(
                    [
                        Vec3::new(light_start.x, light_bottom, light_start.y),
                        Vec3::new(light_end.x, light_bottom, light_end.y),
                        Vec3::new(light_end.x, light_top, light_end.y),
                        Vec3::new(light_start.x, light_top, light_start.y),
                    ],
                    [light; 4],
                    MATERIAL_GLOW,
                );
                let lamp = (light_start + light_end) * 0.5 - outwards * TUNNEL_LAMP_OUT;
                let aim = Vec3::new(-outwards.x * TUNNEL_LAMP_LEAN, -1.0, -outwards.y * TUNNEL_LAMP_LEAN);
                mesh.light(Light::aimed(Vec3::new(lamp.x, light_bottom, lamp.y), aim, light, TUNNEL_LAMP_BRIGHTNESS, TUNNEL_LAMP_RANGE, TUNNEL_LAMP_CONE).nearby());
            }
            let (left_start, left_end) = (piece_start - across * wall_offset, piece_end - across * wall_offset);
            let (right_end, right_start) = (piece_end + across * wall_offset, piece_start + across * wall_offset);
            mesh.quad(
                [
                    Vec3::new(left_start.x, roof, left_start.y),
                    Vec3::new(left_end.x, roof, left_end.y),
                    Vec3::new(right_end.x, roof, right_end.y),
                    Vec3::new(right_start.x, roof, right_start.y),
                ],
                shade(CONCRETE_DARK, -Vec3::Y),
            );
        }
    }
}
