//! Brickwork of the Gothic and neo-Gothic landmarks: wall faces with pointed openings cut into them
//! (niches, windows, portals, passages), arcades of them, stepped gables, hipped roofs, pinnacles
//! and apses.

use super::parts::{EAVES_DROP, ROOF_OVERHANG};
use crate::geometry;
use crate::render::{shade, to_3d, Facade, Light, MeshBuilder, Surface, MATERIAL_POOL, PLAIN_UV};
use crate::scenery::buildings::{facade_walls, no_shops};
use crate::scenery::shapes::{oriented_box, upward_normal, Frame};
use macroquad::math::{Vec2, Vec3};
use std::f32::consts::FRAC_PI_4;

/// A vertical wall plane to build on: positions on it are (right of its middle as seen from
/// outside, out from it, height).
#[derive(Clone, Copy)]
pub(super) struct Face {
    pub(super) middle: Vec2,
    /// unit, to the right as seen from outside
    pub(super) right: Vec2,
    /// unit, outwards
    pub(super) out: Vec2,
    pub(super) half_width: f32,
    /// its walls are plastered smooth rather than bare brick
    pub(super) plastered: bool,
}

impl Face {
    /// The face at `distance` from `centre`, looking `out` (unit).
    pub(super) fn looking(centre: Vec2, out: Vec2, distance: f32, half_width: f32) -> Face {
        Face { middle: centre + out * distance, right: Vec2::new(out.y, -out.x), out, half_width, plastered: false }
    }

    /// The same face, plastered.
    pub(super) fn plaster(self) -> Face {
        Face { plastered: true, ..self }
    }

    /// The uv of its walls at a place along them and a height.
    fn wall_uv(&self, along: f32, y: f32) -> [f32; 2] {
        if self.plastered { PLAIN_UV } else { [Facade::Brick.blind_uv_offset() + BRICK_U_SHIFT + along, y] }
    }

    /// The face at the start of a rectangle's axis (the west front of a church).
    pub(super) fn front(frame: &Frame) -> Face {
        Face::looking(frame.centre, -frame.axis, frame.half_length, frame.half_width)
    }

    /// The face at the end of a rectangle's axis.
    pub(super) fn back(frame: &Frame) -> Face {
        Face::looking(frame.centre, frame.axis, frame.half_length, frame.half_width)
    }

    /// The two faces along a rectangle's axis: towards -across, towards +across.
    pub(super) fn sides(frame: &Frame) -> [Face; 2] {
        [-frame.across, frame.across].map(|out| Face::looking(frame.centre, out, frame.half_width, frame.half_length))
    }

    /// All four faces of a rectangle.
    pub(super) fn all(frame: &Frame) -> [Face; 4] {
        let [first_side, second_side] = Face::sides(frame);
        [Face::front(frame), Face::back(frame), first_side, second_side]
    }

    pub(super) fn point(&self, right: f32, out: f32, y: f32) -> Vec3 {
        to_3d(self.middle + self.right * right + self.out * out, y)
    }

    pub(super) fn normal(&self) -> Vec3 {
        Vec3::new(self.out.x, 0.0, self.out.y)
    }

    fn right_3d(&self) -> Vec3 {
        Vec3::new(self.right.x, 0.0, self.right.y)
    }

    /// A quad of wall through four (right, height) points, `out` from the face.
    fn wall_quad(&self, mesh: &mut MeshBuilder, corners: [(f32, f32); 4], out: f32, color: [u8; 3]) {
        let uvs = corners.map(|(right, y)| self.wall_uv(right, y));
        mesh.quad_with_uv(corners.map(|(right, y)| self.point(right, out, y)), shade(color, self.normal()), true, uvs);
    }

    /// Plain wall between two positions and heights, `out` from the face.
    pub(super) fn wall(&self, mesh: &mut MeshBuilder, (left, right): (f32, f32), (bottom, top): (f32, f32), out: f32, color: [u8; 3]) {
        self.wall_quad(mesh, [(left, bottom), (right, bottom), (right, top), (left, top)], out, color);
    }

    /// A wall with a row of tall stained-glass lancets, one in each of `bays` equal bays.
    pub(super) fn lancets(&self, mesh: &mut MeshBuilder, (left, right): (f32, f32), (bottom, top): (f32, f32), bays: usize, color: [u8; 3]) {
        // the facade pattern has a lancet per cell, stretched here over the bay
        let first_u = Facade::Gothic.uv_offset(false) + Facade::Gothic.window_cell_width() * LANCET_START_CELLS;
        let last_u = first_u + Facade::Gothic.window_cell_width() * bays as f32;
        let corners = [(left, bottom), (right, bottom), (right, top), (left, top)].map(|(right, y)| self.point(right, 0.0, y));
        mesh.quad_with_uv(corners, shade(color, self.normal()), true, [[first_u, 0.0], [last_u, 0.0], [last_u, LANCET_PATTERN_HEIGHT], [first_u, LANCET_PATTERN_HEIGHT]]);
    }

    /// A plate standing proud of the face by `out` (a window frame, a plaque, a string course).
    pub(super) fn plate(&self, mesh: &mut MeshBuilder, (left, right): (f32, f32), (bottom, top): (f32, f32), out: f32, color: [u8; 3]) {
        let middle = self.middle + self.right * ((left + right) * 0.5) + self.out * (out * 0.5);
        oriented_box(mesh, middle, self.right, (right - left) * 0.5, out * 0.5, bottom, top, color, None);
    }

    /// An arched plate (a window, a door) standing proud of the face by `out`, its middle at
    /// `middle`; it has no edges, so it must stand only a few cm out.
    pub(super) fn arched_plate(&self, mesh: &mut MeshBuilder, middle: f32, arch: &Arch, out: f32, color: [u8; 3]) {
        arch.fill(mesh, self, middle, out, color);
    }

    /// A bay of wall with an arched opening in its middle, `depth` deep: closed at the back
    /// in `filling` (a niche, a window, a door), or open (a passage).
    pub(super) fn arched_bay(&self, mesh: &mut MeshBuilder, (left, right): (f32, f32), (bottom, top): (f32, f32), middle: f32, arch: &Arch, depth: f32, color: [u8; 3], filling: Option<[u8; 3]>) {
        let outline = arch.outline();
        if arch.sill > bottom {
            self.wall(mesh, (left, right), (bottom, arch.sill), 0.0, color);
        }
        self.wall(mesh, (left, middle - arch.half_width), (arch.sill, top), 0.0, color);
        self.wall(mesh, (middle + arch.half_width, right), (arch.sill, top), 0.0, color);
        for pair in outline.windows(2) {
            let ((start, start_y), (end, end_y)) = (pair[0], pair[1]);
            self.wall_quad(mesh, [(middle + start, start_y), (middle + end, end_y), (middle + end, top), (middle + start, top)], 0.0, color);
        }
        // the reveals: the jambs, the arch and the sill
        let mut edge = vec![(-arch.half_width, arch.sill)];
        edge.extend(&outline);
        edge.push((arch.half_width, arch.sill));
        for pair in edge.windows(2) {
            let ((start, start_y), (end, end_y)) = (pair[0], pair[1]);
            // the outline runs left to right over the arch: the opening lies to its right
            let normal = self.right_3d() * (end_y - start_y) - Vec3::Y * (end - start);
            let corners = [self.point(middle + start, 0.0, start_y), self.point(middle + end, 0.0, end_y), self.point(middle + end, -depth, end_y), self.point(middle + start, -depth, start_y)];
            let uvs = [self.wall_uv(0.0, start_y), self.wall_uv(0.0, end_y), self.wall_uv(depth, end_y), self.wall_uv(depth, start_y)];
            mesh.quad_with_uv(corners, shade(color, normal), true, uvs);
        }
        if arch.sill > bottom {
            let sill = [(-arch.half_width, 0.0), (arch.half_width, 0.0), (arch.half_width, -depth), (-arch.half_width, -depth)].map(|(right, out)| self.point(middle + right, out, arch.sill));
            mesh.quad(sill, shade(color, Vec3::Y));
        }
        if let Some(filling) = filling {
            arch.fill(mesh, self, middle, -depth, filling);
        }
    }

    /// A row of `count` arched niches in equal bays (see `arched_bay`).
    pub(super) fn arcade(&self, mesh: &mut MeshBuilder, (left, right): (f32, f32), heights: (f32, f32), count: usize, arch: &Arch, depth: f32, color: [u8; 3], filling: [u8; 3]) {
        for index in 0..count {
            let (bay_left, bay_right) = bay(left, right, count, index);
            self.arched_bay(mesh, (bay_left, bay_right), heights, (bay_left + bay_right) * 0.5, arch, depth, color, Some(filling));
        }
    }

    /// A floodlight from the ground on the lowest `height` of the face, in `color`.
    pub(super) fn floodlight(&self, glow: &mut MeshBuilder, height: f32, color: [u8; 3]) {
        let target = self.point(0.0, FLOODLIGHT_OUT, height * 0.5);
        glow.glow_fan(target, self.right_3d() * self.half_width, Vec3::Y * (height * 0.5), color, MATERIAL_POOL);
        glow.light(Light::floodlight(target, self.normal(), self.half_width, height * 0.5, 0.0, color, FLOODLIGHT_BRIGHTNESS));
    }
}

/// The lancets' pattern starts this many cells in, and one of its windows takes this much of v.
const LANCET_START_CELLS: f32 = 4.0;
const LANCET_PATTERN_HEIGHT: f32 = 9.0;
/// The floodlights' pools lie this far in front of the face, m; their brightness.
const FLOODLIGHT_OUT: f32 = 0.4;
const FLOODLIGHT_BRIGHTNESS: f32 = 2.5;
/// Keeps u on brickwork clear of the start of the blind stretch, m.
const BRICK_U_SHIFT: f32 = 100.0;

/// Bay `index` of `count` equal bays: from, to.
pub(super) fn bay(left: f32, right: f32, count: usize, index: usize) -> (f32, f32) {
    let width = (right - left) / count as f32;
    (left + width * index as f32, left + width * (index + 1) as f32)
}

/// An arched opening: upright sides from the `sill` to the height `spring`, and an arch of two
/// arcs rising by `rise` over them (round if that is the half width, pointed if more).
#[derive(Clone, Copy)]
pub(super) struct Arch {
    pub(super) half_width: f32,
    pub(super) sill: f32,
    pub(super) spring: f32,
    pub(super) rise: f32,
}

/// Straight pieces of each of the arch's two arcs.
const ARC_PIECES: usize = 4;

impl Arch {
    pub(super) const fn new(half_width: f32, sill: f32, spring: f32, rise: f32) -> Arch {
        Arch { half_width, sill, spring, rise }
    }

    /// The same arch moved up by `lift`.
    pub(super) fn lifted(&self, lift: f32) -> Arch {
        Arch { sill: self.sill + lift, spring: self.spring + lift, ..*self }
    }

    /// The arch from its left spring over the apex to its right one: (right of its middle, height).
    fn outline(&self) -> Vec<(f32, f32)> {
        // each arc's centre lies on the spring line, this far past the middle
        let past_middle = (self.rise * self.rise - self.half_width * self.half_width) / (2.0 * self.half_width);
        let radius = self.half_width + past_middle;
        let apex_angle = (past_middle / radius).acos();
        let left: Vec<(f32, f32)> = (0..=ARC_PIECES)
            .map(|piece| {
                let angle = apex_angle * piece as f32 / ARC_PIECES as f32;
                (past_middle - radius * angle.cos(), self.spring + radius * angle.sin())
            })
            .collect();
        let right = left.iter().rev().skip(1).map(|&(x, y)| (-x, y));
        left.iter().copied().chain(right).collect()
    }

    /// Fills the opening with a flat face `out` from the wall.
    fn fill(&self, mesh: &mut MeshBuilder, face: &Face, middle: f32, out: f32, color: [u8; 3]) {
        let color = shade(color, face.normal());
        for pair in self.outline().windows(2) {
            let ((start, start_y), (end, end_y)) = (pair[0], pair[1]);
            mesh.quad([(start, self.sill), (end, self.sill), (end, end_y), (start, start_y)].map(|(right, y)| face.point(middle + right, out, y)), color);
        }
    }
}

/// A brick box over a rectangle, without windows.
pub(super) fn brick_box(mesh: &mut MeshBuilder, frame: &Frame, bottom: f32, top: f32, color: [u8; 3]) {
    for face in Face::all(frame) {
        face.wall(mesh, (-face.half_width, face.half_width), (bottom, top), 0.0, color);
    }
    lid(mesh, frame, top, color);
}

/// A flat top over a rectangle.
pub(super) fn lid(mesh: &mut MeshBuilder, frame: &Frame, y: f32, color: [u8; 3]) {
    let (length, width) = (frame.half_length, frame.half_width);
    mesh.quad([(-length, -width), (length, -width), (length, width), (-length, width)].map(|(along, across)| to_3d(frame.point(along, across), y)), shade(color, Vec3::Y));
}

/// A string course round a rectangle, proud of it by `out`.
pub(super) fn band(mesh: &mut MeshBuilder, frame: &Frame, bottom: f32, top: f32, out: f32, color: [u8; 3]) {
    oriented_box(mesh, frame.centre, frame.axis, frame.half_length + out, frame.half_width + out, bottom, top, color, None);
}

/// A hipped roof over a rectangle, its ridge along the axis reaching `half_ridge` each way (0: a
/// pyramid).
pub(super) fn hipped_roof(mesh: &mut MeshBuilder, frame: &Frame, eaves: f32, rise: f32, half_ridge: f32, color: [u8; 3]) {
    let (length, width) = (frame.half_length + ROOF_OVERHANG, frame.half_width + ROOF_OVERHANG);
    let corner = |along: f32, across: f32| to_3d(frame.point(along * length, across * width), eaves - EAVES_DROP);
    let ridge = |along: f32| to_3d(frame.point(along * half_ridge, 0.0), eaves + rise);
    for side in [-1.0f32, 1.0] {
        let corners = [corner(-1.0, side), corner(1.0, side), ridge(1.0), ridge(-1.0)];
        mesh.surface_polygon(&corners, shade(color, upward_normal(corners[0], corners[1], corners[2])), Surface::of_roof(color));
        let (start, end, top) = (corner(side, -1.0), corner(side, 1.0), ridge(side));
        mesh.surface_polygon(&[start, end, top], shade(color, upward_normal(start, end, top)), Surface::of_roof(color));
    }
    // (the soffit shows from below, under the overhang)
    mesh.quad([corner(-1.0, -1.0), corner(1.0, -1.0), corner(1.0, 1.0), corner(-1.0, 1.0)], shade(color, Vec3::NEG_Y));
}

/// A square brick pinnacle of half side `half_side` with a pointed cap.
pub(super) fn pinnacle(mesh: &mut MeshBuilder, centre: Vec2, frame: &Frame, half_side: f32, (bottom, shaft_top, top): (f32, f32, f32), brick: [u8; 3], cap: [u8; 3]) {
    /// The cap overhangs the shaft by this share of its half side.
    const CAP_OVERHANG: f32 = 1.2;
    oriented_box(mesh, centre, frame.axis, half_side, half_side, bottom, shaft_top, brick, None);
    mesh.frustum(centre, half_side * CAP_OVERHANG * std::f32::consts::SQRT_2, 0.0, shaft_top, top, 4, frame.rotation() + FRAC_PI_4, cap, None);
}

/// A rectangle of a building's plan: from, to along its frame's axis and across it.
pub(super) type Part = ((f32, f32), (f32, f32));

/// A stepped gable: the steps on each side of the middle one, its eaves and its top. Each step
/// has a pointed blind niche.
pub(super) struct SteppedGable {
    pub(super) steps: usize,
    pub(super) eaves: f32,
    pub(super) top: f32,
}

const GABLE_THICKNESS: f32 = 0.7;
const GABLE_NICHE_DEPTH: f32 = 0.18;
/// The niches: their half width as a share of a step's width, from this far over the eaves, their
/// arches' feet this far under the top of the step; a step too low for one has none.
const GABLE_NICHE_WIDTH_SHARE: f32 = 0.28;
const GABLE_NICHE_SILL: f32 = 0.5;
const GABLE_NICHE_BELOW_TOP: f32 = 1.3;
const GABLE_NICHE_MIN_HEIGHT: f32 = 0.4;
/// The arches of the niches rise by this many times their half width.
const GABLE_NICHE_POINTING: f32 = 1.5;
/// The coping of each step: its height and overhang.
const COPING_HEIGHT: f32 = 0.18;
const COPING_OVERHANG: f32 = 0.08;

impl SteppedGable {
    /// Builds the gable over the top of a face.
    pub(super) fn build(&self, mesh: &mut MeshBuilder, face: &Face, brick: [u8; 3], niche: [u8; 3], coping: [u8; 3]) {
        let columns = 2 * self.steps + 1;
        for column in 0..columns {
            let (left, right) = bay(-face.half_width, face.half_width, columns, column);
            let level = self.steps - column.abs_diff(self.steps);
            let top = self.eaves + (self.top - self.eaves) * (level + 1) as f32 / (self.steps + 1) as f32;
            let half_width = (right - left) * GABLE_NICHE_WIDTH_SHARE;
            let arch = Arch::new(half_width, self.eaves + GABLE_NICHE_SILL, top - GABLE_NICHE_BELOW_TOP, half_width * GABLE_NICHE_POINTING);
            if arch.spring - arch.sill > GABLE_NICHE_MIN_HEIGHT {
                face.arched_bay(mesh, (left, right), (self.eaves, top), (left + right) * 0.5, &arch, GABLE_NICHE_DEPTH, brick, Some(niche));
            } else {
                face.wall(mesh, (left, right), (self.eaves, top), 0.0, brick);
            }
            face.wall(mesh, (left, right), (self.eaves, top), -GABLE_THICKNESS, brick);
            for (edge, sign) in [(left, -1.0), (right, 1.0)] {
                let corners = [(0.0, self.eaves), (-GABLE_THICKNESS, self.eaves), (-GABLE_THICKNESS, top), (0.0, top)].map(|(out, y)| face.point(edge, out, y));
                mesh.quad(corners, shade(brick, face.right_3d() * sign));
            }
            let middle = face.middle + face.right * ((left + right) * 0.5) - face.out * (GABLE_THICKNESS * 0.5);
            oriented_box(mesh, middle, face.right, (right - left) * 0.5 + COPING_OVERHANG, GABLE_THICKNESS * 0.5 + COPING_OVERHANG, top, top + COPING_HEIGHT, coping, None);
        }
    }
}

/// A polygonal end of a church: its walls with lancets, and its roof.
pub(super) struct Apse<'a> {
    /// (along, across) from one end of the wall it joins round to the other
    pub(super) corners: &'a [(f32, f32)],
    pub(super) height: f32,
    /// where the ridge ends, over the polygon: (along, across, height)
    pub(super) ridge_end: (f32, f32, f32),
}

impl Apse<'_> {
    pub(super) fn build(&self, mesh: &mut MeshBuilder, frame: &Frame, wall: [u8; 3], roof: [u8; 3]) {
        let mut ring: Vec<Vec2> = self.corners.iter().map(|&(along, across)| frame.point(along, across)).collect();
        let (ridge_along, ridge_across, ridge_height) = self.ridge_end;
        let end = to_3d(frame.point(ridge_along, ridge_across), ridge_height);
        let (Some(&(start_along, _)), Some(last)) = (self.corners.first(), ring.len().checked_sub(2)) else { return };
        let start = to_3d(frame.point(start_along, ridge_across), ridge_height);
        let middle = geometry::centroid(&ring);
        let eaves = |corner: Vec2| to_3d(corner + (corner - middle).normalize_or_zero() * ROOF_OVERHANG, self.height - EAVES_DROP);
        let surface = Surface::of_roof(roof);
        for (index, pair) in ring.windows(2).enumerate() {
            let (from, to) = (eaves(pair[0]), eaves(pair[1]));
            let color = shade(roof, upward_normal(from, to, end));
            // the first and the last slope run along the ridge, the others up to its end
            if index == 0 {
                mesh.surface_polygon(&[from, to, end, start], color, surface);
            } else if index == last {
                mesh.surface_polygon(&[from, to, start, end], color, surface);
            } else {
                mesh.surface_polygon(&[from, to, end], color, surface);
            }
        }
        if geometry::signed_area(&ring) < 0.0 {
            ring.reverse();
        }
        // (a floor height that gives one lancet over the whole height)
        facade_walls(mesh, &ring, 0.0, self.height, wall, Facade::Gothic, true, self.height / LANCETS_PER_WALL, &no_shops);
    }
}

/// A lancet takes this many floors of the facade pattern.
const LANCETS_PER_WALL: f32 = 3.0;

/// A round solid's window on its side at `angle`: a light surround and a dark arched pane.
pub(super) fn framed_window(mesh: &mut MeshBuilder, face: &Face, arch: &Arch, surround: f32, frame_color: [u8; 3], pane: [u8; 3]) {
    /// The surround and the pane stand this far proud of the wall.
    const SURROUND_OUT: f32 = 0.1;
    const PANE_OUT: f32 = 0.15;
    let outer = Arch::new(arch.half_width + surround, arch.sill - surround, arch.spring, arch.rise + surround);
    face.arched_plate(mesh, 0.0, &outer, SURROUND_OUT, frame_color);
    face.arched_plate(mesh, 0.0, arch, PANE_OUT, pane);
}

/// Collision walls of a building with ways through it: the edges of `rings`, left open where a
/// passage (a rectangle reaching past the building's both faces) cuts them, and the passages' own
/// sides, along their axes.
pub(super) fn walls_with_passages(walls: &mut Vec<(Vec2, Vec2)>, rings: &[&[Vec2]], passages: &[Frame]) {
    for ring in rings {
        for index in 0..ring.len() {
            let mut pieces = vec![(ring[index], ring[(index + 1) % ring.len()])];
            for passage in passages {
                pieces = pieces.into_iter().flat_map(|(start, end)| outside(passage, start, end)).collect();
            }
            walls.append(&mut pieces);
        }
    }
    for passage in passages {
        for side in [-passage.half_width, passage.half_width] {
            walls.push((passage.point(-passage.half_length, side), passage.point(passage.half_length, side)));
        }
    }
}

/// The pieces of the segment `start`-`end` outside a rectangle.
fn outside(rectangle: &Frame, start: Vec2, end: Vec2) -> Vec<(Vec2, Vec2)> {
    /// Pieces shorter than this are dropped, m.
    const MIN_PIECE: f32 = 0.01;
    let (mut enters, mut leaves) = (0.0f32, 1.0f32);
    for (axis, half_size) in [(rectangle.axis, rectangle.half_length), (rectangle.across, rectangle.half_width)] {
        let (from, to) = ((start - rectangle.centre).dot(axis), (end - rectangle.centre).dot(axis));
        let change = to - from;
        if change.abs() < 1e-4 {
            if from.abs() > half_size {
                return vec![(start, end)];
            }
            continue;
        }
        let (first, second) = ((-half_size - from) / change, (half_size - from) / change);
        enters = enters.max(first.min(second));
        leaves = leaves.min(first.max(second));
    }
    if enters >= leaves {
        return vec![(start, end)];
    }
    [(start, start.lerp(end, enters)), (start.lerp(end, leaves), end)].into_iter().filter(|(from, to)| from.distance(*to) > MIN_PIECE).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arches_reach_from_spring_to_spring_over_the_apex() {
        for (half_width, rise) in [(2.0, 2.0), (2.0, 3.5), (2.0, 1.2)] {
            let outline = Arch::new(half_width, 0.0, 3.0, rise).outline();
            assert_eq!(outline.len(), 2 * ARC_PIECES + 1);
            let near = |(x, y): (f32, f32), (expected_x, expected_y): (f32, f32)| (x - expected_x).abs() < 1e-3 && (y - expected_y).abs() < 1e-3;
            assert!(near(outline[0], (-half_width, 3.0)) && near(outline[ARC_PIECES], (0.0, 3.0 + rise)) && near(outline[2 * ARC_PIECES], (half_width, 3.0)), "{outline:?}");
            assert!(outline.windows(2).all(|pair| pair[0].0 < pair[1].0), "{outline:?}");
        }
    }

    #[test]
    fn passages_open_the_walls_they_cut() {
        let ring = [Vec2::new(-5.0, -5.0), Vec2::new(5.0, -5.0), Vec2::new(5.0, 5.0), Vec2::new(-5.0, 5.0)];
        let passage = Frame::facing(&ring, 0.0).part((-5.5, 5.5), (-2.0, 2.0));
        let mut walls = Vec::new();
        walls_with_passages(&mut walls, &[&ring], &[passage]);
        // two whole walls, two cut in two, and the passage's sides
        assert_eq!(walls.len(), 2 + 4 + 2);
        // nothing stands across the way through
        let crosses = |&(start, end): &(Vec2, Vec2)| geometry::segment_intersection(start, end, Vec2::new(-9.0, 0.0), Vec2::new(9.0, 0.0)).is_some();
        assert!(!walls.iter().any(crosses), "{walls:?}");
    }

    #[test]
    fn frames_keep_to_the_walls_and_the_heading() {
        // a rectangle 8 x 4 turned by 30 degrees, seen from each of the four ways
        let turn = 30f32.to_radians();
        let (axis, across) = (Vec2::new(turn.cos(), turn.sin()), Vec2::new(-turn.sin(), turn.cos()));
        let ring = [(-4.0, -2.0), (4.0, -2.0), (4.0, 2.0), (-4.0, 2.0)].map(|(x, y)| axis * x + across * y);
        for (heading, half_length) in [(20.0f32, 4.0), (110.0, 2.0), (200.0, 4.0), (-70.0, 2.0)] {
            let frame = Frame::facing(&ring, heading.to_radians());
            let off = frame.axis.dot(Vec2::new(heading.to_radians().cos(), heading.to_radians().sin()));
            assert!(off > 0.98 && (frame.half_length - half_length).abs() < 1e-3, "{heading}: {off} {}", frame.half_length);
        }
    }
}
