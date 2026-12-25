//! Ground layers along polylines (road surfaces, track beds, rivers) and the dashed markings on
//! roads, which stop at junctions (`Cuts`).

use super::chunks::Chunks;
use super::elevation::Profile;
use super::polyline::{perp, point_at, polyline_length, position_at, PolylinePosition};
use crate::geometry;
use crate::render::{to_3d, GroundCover, Light, MeshBuilder, MATERIAL_WATER};
use crate::terrain::{self, height, GROUND_UV};
use macroquad::math::{Vec2, Vec3};
use std::collections::HashMap;

/// Sides of the round caps at the ends and sharp bends of ribbons.
const CAP_SIDES: usize = 10;

/// Round cap at `centre`; `height_at` gives the height at a point.
pub(super) fn disc(mesh: &mut MeshBuilder, centre: Vec2, radius: f32, height_at: impl Fn(Vec2) -> f32, color: [u8; 3], material: u8, uv: [f32; 2]) {
    let first = mesh.vertex_with_material(to_3d(centre, height_at(centre)), color, material, uv);
    for side in 0..CAP_SIDES {
        let angle = side as f32 / CAP_SIDES as f32 * std::f32::consts::TAU;
        let point = centre + Vec2::new(angle.cos(), angle.sin()) * radius;
        mesh.vertex_with_material(to_3d(point, height_at(point)), color, material, uv);
    }
    for side in 0..CAP_SIDES as u32 {
        mesh.indices.extend_from_slice(&[first, first + 1 + side, first + 1 + (side + 1) % CAP_SIDES as u32]);
    }
}

/// A triangle of a ground layer cut along the terrain's triangles (see `terrain::conform`), each
/// corner at `height_at`, so that it lies exactly on the ground, with the uv `uv_at` it.
pub(super) fn conformed(mesh: &mut MeshBuilder, triangle: [Vec2; 3], height_at: &dyn Fn(Vec2) -> f32, color: [u8; 3], material: u8, uv_at: &dyn Fn(Vec2) -> [f32; 2]) {
    /// The pieces share their corners, keyed to the millimetre.
    const KEY_SCALE: f32 = 1000.0;
    thread_local! {
        static CORNERS: std::cell::RefCell<HashMap<(i32, i32), u32>> = std::cell::RefCell::new(HashMap::new());
    }
    CORNERS.with_borrow_mut(|corners| {
        corners.clear();
        let mut piece_indices = Vec::with_capacity(8);
        terrain::conform(triangle, &mut |piece: &[Vec2]| {
            piece_indices.clear();
            for corner in piece {
                let key = ((corner.x * KEY_SCALE).round() as i32, (corner.y * KEY_SCALE).round() as i32);
                let index = *corners.entry(key).or_insert_with(|| mesh.vertex_with_material(to_3d(*corner, height_at(*corner)), color, material, uv_at(*corner)));
                if piece_indices.last() != Some(&index) && piece_indices.first() != Some(&index) {
                    piece_indices.push(index);
                }
            }
            for corner in 1..piece_indices.len().saturating_sub(1) {
                mesh.indices.extend_from_slice(&[piece_indices[0], piece_indices[corner], piece_indices[corner + 1]]);
            }
        });
    });
}

/// A triangle of a ground layer cut like `conformed`, each piece in the chunk of its middle
/// (large areas such as forests reach over many chunks, and over regions that are loaded one
/// at a time), drawn in the water pass if `water`. Pieces in chunks not kept are skipped.
pub(super) fn conformed_in_chunks(chunks: &mut Chunks, water: bool, triangle: [Vec2; 3], height_at: &dyn Fn(Vec2) -> f32, color: [u8; 3], material: u8, uv_at: &dyn Fn(Vec2) -> [f32; 2]) {
    /// The pieces in a chunk share their corners, keyed by the chunk and the position to the
    /// millimetre.
    const KEY_SCALE: f32 = 1000.0;
    type CornerKey = ((i32, i32), (i32, i32));
    thread_local! {
        static CORNERS: std::cell::RefCell<HashMap<CornerKey, u32>> = std::cell::RefCell::new(HashMap::new());
    }
    CORNERS.with_borrow_mut(|corners| {
        corners.clear();
        let mut piece_indices = Vec::with_capacity(8);
        terrain::conform(triangle, &mut |piece: &[Vec2]| {
            let middle = piece.iter().copied().sum::<Vec2>() / piece.len() as f32;
            if !chunks.keeps(middle) {
                return;
            }
            let chunk = Chunks::key(middle);
            let mesh = if water { chunks.water_draped(middle) } else { chunks.draped(middle) };
            piece_indices.clear();
            for corner in piece {
                let key = (chunk, ((corner.x * KEY_SCALE).round() as i32, (corner.y * KEY_SCALE).round() as i32));
                let index = *corners.entry(key).or_insert_with(|| mesh.vertex_with_material(to_3d(*corner, height_at(*corner)), color, material, uv_at(*corner)));
                if piece_indices.last() != Some(&index) && piece_indices.first() != Some(&index) {
                    piece_indices.push(index);
                }
            }
            for corner in 1..piece_indices.len().saturating_sub(1) {
                mesh.indices.extend_from_slice(&[piece_indices[0], piece_indices[corner], piece_indices[corner + 1]]);
            }
        });
    });
}

/// The mesh for the piece of a ribbon at `point`: rivers (`MATERIAL_WATER`) are drawn in the
/// water pass.
fn ribbon_mesh(chunks: &mut Chunks, point: Vec2, material: u8) -> &mut MeshBuilder {
    if material == MATERIAL_WATER { chunks.water_absolute(point) } else { chunks.absolute(point) }
}

/// Height `lift` above the ground beside segment `start`-`end` whose offsets above the ground
/// are `offsets` (at the ends, lerped along it).
pub(super) fn height_beside_segment(start: Vec2, end: Vec2, offsets: (f32, f32), lift: f32) -> impl Fn(Vec2) -> f32 {
    let along = end - start;
    let length_squared = along.length_squared().max(1e-6);
    move |point: Vec2| {
        let fraction = ((point - start).dot(along) / length_squared).clamp(0.0, 1.0);
        height(point) + offsets.0 + (offsets.1 - offsets.0) * fraction + lift
    }
}

/// Quad of a ground layer, heights absolute.
fn ground_quad(mesh: &mut MeshBuilder, corners: [Vec3; 4], color: [u8; 3], material: u8, uv: [f32; 2]) {
    let first = mesh.next_index();
    for corner in corners {
        mesh.vertex_with_material(corner, color, material, uv);
    }
    mesh.indices.extend_from_slice(&[first, first + 1, first + 2, first, first + 2, first + 3]);
}

/// Corners whose two segments meet at more than this (cosine of half the turn) are sharp: the
/// ribbon gets a round cap there.
const SHARP_CORNER_COSINE: f32 = 0.7;
/// The ribbon's mitre at a corner is at most this much wider than the ribbon (1 / cosine).
const MIN_MITRE_COSINE: f32 = 0.5;
/// Raised segments are cut into pieces of at most this length, so the ribbon follows the profile.
const RAISED_PIECE_LENGTH: f32 = 6.0;

/// Builds a ribbon of half width `half_width` along a polyline, `lift` above its elevation
/// profile, distributing segments into chunks. Segments that follow the ground are cut along
/// the terrain, the others into short pieces that follow the profile. With `caps`, the ends and
/// the sharp corners get round caps. `cover`: what it is paved with (None: plain).
#[allow(clippy::too_many_arguments)]
pub(super) fn ribbon(chunks: &mut Chunks, points: &[Vec2], profile: &Profile, half_width: f32, lift: f32, color: [u8; 3], caps: bool, material: u8, cover: Option<GroundCover>) {
    let uv = cover.map_or(GROUND_UV, |cover| cover.uv(0.0, 0.0));
    let count = points.len();
    if count < 2 {
        return;
    }
    let directions: Vec<Vec2> = (0..count - 1).map(|index| (points[index + 1] - points[index]).normalize_or_zero()).collect();
    // the offset from the centre line to the ribbon's left edge at each point (mitred at corners)
    let mut offsets = Vec::with_capacity(count);
    let mut sharp = vec![false; count];
    for index in 0..count {
        let offset = if index == 0 {
            perp(directions[0]) * half_width
        } else if index == count - 1 {
            perp(directions[count - 2]) * half_width
        } else {
            let normal_before = perp(directions[index - 1]);
            let normal_after = perp(directions[index]);
            let mitre = (normal_before + normal_after).normalize_or_zero();
            let cosine = mitre.dot(normal_before);
            if cosine < SHARP_CORNER_COSINE {
                sharp[index] = true;
            }
            if mitre == Vec2::ZERO { normal_before * half_width } else { mitre * (half_width / cosine.max(MIN_MITRE_COSINE)) }
        };
        offsets.push(offset);
    }
    for index in 0..count - 1 {
        let (start, end) = (points[index], points[index + 1]);
        if start.distance_squared(end) < 1e-6 || !chunks.keeps((start + end) * 0.5) {
            continue;
        }
        let mesh = ribbon_mesh(chunks, (start + end) * 0.5, material);
        let (start_left, end_left, start_right, end_right) = (start - offsets[index], end - offsets[index + 1], start + offsets[index], end + offsets[index + 1]);
        if let Some(ground_offsets) = profile.ground_offsets(index) {
            let height_at = height_beside_segment(start, end, ground_offsets, lift);
            conformed(mesh, [start_left, end_left, end_right], &height_at, color, material, &|_| uv);
            conformed(mesh, [start_left, end_right, start_right], &height_at, color, material, &|_| uv);
            continue;
        }
        let pieces = (start.distance(end) / RAISED_PIECE_LENGTH).ceil().max(1.0) as usize;
        let edge = |fraction: f32| {
            let (left, right) = (start_left.lerp(end_left, fraction), start_right.lerp(end_right, fraction));
            (to_3d(left, profile.height_at(points, index, fraction, left) + lift), to_3d(right, profile.height_at(points, index, fraction, right) + lift))
        };
        let mut previous_edge = edge(0.0);
        for piece in 1..=pieces {
            let next_edge = edge(piece as f32 / pieces as f32);
            ground_quad(mesh, [previous_edge.0, next_edge.0, next_edge.1, previous_edge.1], color, material, uv);
            previous_edge = next_edge;
        }
    }
    if caps {
        for index in 0..count {
            if index == 0 || index == count - 1 || sharp[index] {
                let (segment, fraction) = if index + 1 < count { (index, 0.0) } else { (index - 1, 1.0) };
                if points[segment].distance_squared(points[segment + 1]) < 1e-6 || !chunks.keeps(points[index]) {
                    continue;
                }
                let mesh = ribbon_mesh(chunks, points[index], material);
                match profile.ground_offsets(segment) {
                    Some(ground_offsets) => {
                        let height_at = height_beside_segment(points[segment], points[segment + 1], ground_offsets, lift);
                        let ring: Vec<Vec2> =
                            (0..CAP_SIDES).map(|side| points[index] + Vec2::from_angle(side as f32 / CAP_SIDES as f32 * std::f32::consts::TAU) * half_width).collect();
                        for side in 0..CAP_SIDES {
                            conformed(mesh, [points[index], ring[side], ring[(side + 1) % CAP_SIDES]], &height_at, color, material, &|_| uv);
                        }
                    }
                    None => disc(mesh, points[index], half_width, |point| profile.height_at(points, segment, fraction, point) + lift, color, material, uv),
                }
            }
        }
    }
}

/// The asphalt of other roads at a road's junctions, where its markings stop: stretches of
/// those roads near the junctions, as bands `radius` either side of a segment. A band ends square
/// at the junction node (`start`) and round elsewhere, so a side road cuts the near edge line of a
/// through road but not the far one.
#[derive(Default)]
pub(super) struct Cuts(Vec<Cut>);

struct Cut {
    start: Vec2,
    end: Vec2,
    radius: f32,
}

impl Cuts {
    /// Markings stop this far short of another road's edge.
    const MARGIN: f32 = 0.3;
    /// `free` finds the edges of the bands by sampling every this many metres...
    const SAMPLE_STEP: f32 = 0.25;
    /// ...then halving this many times (to a millimetre).
    const EDGE_HALVINGS: usize = 8;
    /// Free stretches shorter than this are not worth a quad.
    const MIN_FREE_LENGTH: f32 = 0.2;

    /// Adds segment `start`-`end` of another road of half width `half_width`, `start` being the
    /// junction node.
    pub(super) fn add(&mut self, start: Vec2, end: Vec2, half_width: f32) {
        if start.distance_squared(end) > 1e-6 {
            self.0.push(Cut { start, end, radius: half_width + Self::MARGIN });
        }
    }

    pub(super) fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Is `point` on another road?
    pub(super) fn hits(&self, point: Vec2) -> bool {
        self.0.iter().any(|cut| {
            let along = cut.end - cut.start;
            let fraction = (point - cut.start).dot(along) / along.length_squared();
            fraction >= 0.0 && geometry::closest_point_on_segment(point, cut.start, cut.end).0.distance_squared(point) < cut.radius * cut.radius
        })
    }

    /// Could any point within `reach` of `point` be on another road?
    fn near(&self, point: Vec2, reach: f32) -> bool {
        self.0.iter().any(|cut| geometry::closest_point_on_segment(point, cut.start, cut.end).0.distance(point) < cut.radius + reach)
    }

    /// The stretches of `start`..`end` (distances along a line, `point_at` giving the point
    /// there) that are not on another road, to a few millimetres.
    pub(super) fn free(&self, start: f32, end: f32, point_at: impl Fn(f32) -> Vec2, stretches: &mut Vec<(f32, f32)>) {
        stretches.clear();
        if self.is_empty() || !self.near(point_at((start + end) * 0.5), (end - start) * 0.5 + 0.1) {
            stretches.push((start, end));
            return;
        }
        // the band edge between a free and a cut sample
        let band_edge = |mut free: f32, mut cut: f32| {
            for _ in 0..Self::EDGE_HALVINGS {
                let middle = (free + cut) * 0.5;
                if self.hits(point_at(middle)) { cut = middle } else { free = middle }
            }
            free
        };
        let samples = ((end - start) / Self::SAMPLE_STEP).ceil().max(1.0) as usize;
        let sample_at = |sample: usize| start + (end - start) * sample as f32 / samples as f32;
        let mut stretch_start = (!self.hits(point_at(start))).then_some(start);
        let mut previous = start;
        for sample in 1..=samples {
            let distance = sample_at(sample);
            match (stretch_start, self.hits(point_at(distance))) {
                (Some(free_start), true) => {
                    stretches.push((free_start, band_edge(previous, distance)));
                    stretch_start = None;
                }
                (None, false) => stretch_start = Some(band_edge(distance, previous)),
                _ => {}
            }
            previous = distance;
        }
        if let Some(free_start) = stretch_start {
            stretches.push((free_start, end));
        }
        // slivers left at a band's edge are not worth a quad
        stretches.retain(|(stretch_start, stretch_end)| stretch_end - stretch_start > Self::MIN_FREE_LENGTH);
    }
}

/// How a road's dashed line looks.
#[derive(Clone, Copy)]
pub(super) struct DashPattern {
    /// distance from the centre line (to the left)
    pub offset: f32,
    /// height above the road's profile
    pub lift: f32,
    pub dash: f32,
    pub gap: f32,
    pub color: [u8; 3],
    pub material: u8,
}

/// Lines shorter than this get no markings, m.
const MIN_MARKED_LENGTH: f32 = 14.0;
/// Markings start and end this far from the line's ends, m.
const MARKING_END_MARGIN: f32 = 4.0;
/// Half the width of a marking line, m.
const MARKING_HALF_WIDTH: f32 = 0.08;
/// Long dashes are built in pieces of at most this length, so they follow the road.
const DASH_PIECE_LENGTH: f32 = 5.0;

/// A stripe of paint along a road.
#[derive(Clone, Copy)]
pub(super) struct Stripe {
    /// distance of its middle from the centre line (to the left), and half its width, m
    pub offset: f32,
    pub half_width: f32,
    /// height above the road's profile
    pub lift: f32,
    pub color: [u8; 3],
    pub material: u8,
    pub uv: [f32; 2],
}

/// Draws `stripe` from `start` to `end` (distances along the road).
pub(super) fn painted_stripe(mesh: &mut MeshBuilder, points: &[Vec2], profile: &Profile, stripe: &Stripe, start: f32, end: f32) {
    let &Stripe { offset, half_width, lift, color, material, uv } = stripe;
    // a point of the stripe, `side` to the side of its middle, at distance `distance`
    let edge_point = |distance: f32, side: f32| {
        let PolylinePosition { point, direction, segment, fraction } = position_at(points, distance);
        let beside = point + perp(direction) * (offset + side);
        to_3d(beside, profile.height_at(points, segment, fraction, beside) + lift)
    };
    let (start_right, end_right) = (edge_point(start, -half_width), edge_point(end, -half_width));
    let (start_segment, end_segment) = (position_at(points, start).segment, position_at(points, end).segment);
    match (profile.ground_offsets(start_segment), profile.ground_offsets(end_segment)) {
        (Some(_), Some(_)) => {
            // offsets of a ground-following stretch are all but zero: take the stripe's own
            let stripe_offset = (start_right.y - height(Vec2::new(start_right.x, start_right.z)) + end_right.y - height(Vec2::new(end_right.x, end_right.z))) * 0.5;
            let height_at = |point: Vec2| height(point) + stripe_offset;
            let (start_left, end_left) = (edge_point(start, half_width), edge_point(end, half_width));
            let flat = |point: Vec3| Vec2::new(point.x, point.z);
            conformed(mesh, [flat(start_right), flat(end_right), flat(end_left)], &height_at, color, material, &|_| uv);
            conformed(mesh, [flat(start_right), flat(end_left), flat(start_left)], &height_at, color, material, &|_| uv);
        }
        _ => ground_quad(mesh, [start_right, end_right, edge_point(end, half_width), edge_point(start, half_width)], color, material, uv),
    }
}

/// Dashed line along a road; not drawn on other roads (`cuts`).
pub(super) fn dashed(chunks: &mut Chunks, points: &[Vec2], profile: &Profile, pattern: DashPattern, cuts: &Cuts) {
    let DashPattern { offset, lift, dash, gap, color, material } = pattern;
    let total = polyline_length(points);
    if total < MIN_MARKED_LENGTH {
        return;
    }
    let stripe = Stripe { offset, half_width: MARKING_HALF_WIDTH, lift, color, material, uv: GROUND_UV };
    let middle_point = |distance: f32| {
        let (point, direction) = point_at(points, distance);
        point + perp(direction) * offset
    };
    let mut stretches = Vec::new();
    let mut dash_start = MARKING_END_MARGIN;
    while dash_start + dash < total - MARKING_END_MARGIN {
        let pieces = (dash / DASH_PIECE_LENGTH).ceil().max(1.0) as usize;
        let mesh = chunks.absolute(point_at(points, dash_start).0);
        for piece in 0..pieces {
            let piece_start = dash_start + dash * piece as f32 / pieces as f32;
            let piece_end = dash_start + dash * (piece + 1) as f32 / pieces as f32;
            cuts.free(piece_start, piece_end, middle_point, &mut stretches);
            for &(start, end) in &stretches {
                painted_stripe(mesh, points, profile, &stripe, start, end);
            }
        }
        dash_start += dash + gap;
    }
}

/// A glowing line's light on the road round it: a light every this far along it (m), this high
/// over it (m), shining down, this bright, reaching this far (m) in a cone of this half angle
/// (radians).
const LINE_LIGHT_SPACING: f32 = 6.0;
const LINE_LIGHT_ABOVE: f32 = 0.8;
const LINE_LIGHT_BRIGHTNESS: f32 = 3.0;
const LINE_LIGHT_RANGE: f32 = 4.0;
const LINE_LIGHT_CONE: f32 = 1.4;

/// The light of a glowing line `offset` to the left of the line through `points`, `lift` over
/// its `profile`, in the hue of `color` (see `render::lights`).
pub(super) fn line_lights(chunks: &mut Chunks, points: &[Vec2], profile: &Profile, offset: f32, lift: f32, color: [u8; 3]) {
    let total = polyline_length(points);
    if total < MIN_MARKED_LENGTH {
        return;
    }
    let count = (total / LINE_LIGHT_SPACING).floor().max(1.0) as usize;
    for index in 0..count {
        let distance = total * (index as f32 + 0.5) / count as f32;
        let PolylinePosition { point, direction, segment, fraction } = position_at(points, distance);
        let beside = point + perp(direction) * offset;
        let position = to_3d(beside, profile.height_at(points, segment, fraction, beside) + lift + LINE_LIGHT_ABOVE);
        chunks.light(Light::aimed(position, Vec3::NEG_Y, color, LINE_LIGHT_BRIGHTNESS, LINE_LIGHT_RANGE, LINE_LIGHT_CONE).nearby());
    }
}
