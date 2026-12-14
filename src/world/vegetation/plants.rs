//! Plants smaller than trees: bushes, clumps of reeds and of dune grass, and the round hay
//! bales left on the fields.

use super::Spread;
use crate::geometry;
use crate::render::{shade, to_3d, Crown, MeshBuilder, PLAIN_UV};
use crate::world::style::pick;
use macroquad::math::{Vec2, Vec3};
use std::f32::consts::TAU;

/// Bushes are domes of this many sides: a ring at the ground this share of their radius, the
/// widest ring at this share of their height; each vertex of the rings moved in or out by up to
/// this share of the radius, up or down by up to this share of the height (so that they are lumpy).
const BUSH_SIDES: usize = 5;
const BUSH_FOOT_SHARE: f32 = 0.75;
const BUSH_WIDEST_AT: f32 = 0.45;
const BUSH_LUMPS: f32 = 0.18;
const BUSH_BUMPS: f32 = 0.12;
const BUSH_GREENS: [[u8; 3]; 4] = [[80, 122, 58], [94, 134, 64], [72, 112, 56], [106, 140, 70]];
/// Evergreen bushes (junipers, yews): darker and bluer.
const EVERGREEN_BUSH_GREENS: [[u8; 3]; 2] = [[62, 100, 70], [76, 112, 74]];

/// A bush at `point`, `radius` wide and `height` tall; `seed` (0..1) turns it and picks its
/// green. Evergreen bushes keep their colour through the winter; the others turn and drop their
/// leaves with the trees.
pub(super) fn bush(mesh: &mut MeshBuilder, point: Vec2, radius: f32, height: f32, seed: f32, evergreen: bool) {
    let color = if evergreen { pick(&EVERGREEN_BUSH_GREENS, seed) } else { pick(&BUSH_GREENS, seed) };
    let first = mesh.next_index();
    let step = TAU / BUSH_SIDES as f32;
    for (ring, (radius_share, height_share, upwards)) in [(BUSH_FOOT_SHARE, 0.0, -0.2), (1.0, BUSH_WIDEST_AT, 0.4)].into_iter().enumerate() {
        for side in 0..BUSH_SIDES {
            // the widest ring is turned half a side against the foot
            let angle = (side as f32 + 0.5 * ring as f32) * step + seed * TAU;
            let outwards = Vec2::new(angle.cos(), angle.sin());
            let lump = geometry::hash01(point.x + side as f32, point.y + ring as f32, 13) - 0.5;
            let bump = if ring == 0 { 0.0 } else { (geometry::hash01(point.y + side as f32, point.x, 14) - 0.5) * BUSH_BUMPS };
            let position = point + outwards * radius * (radius_share + lump * 2.0 * BUSH_LUMPS);
            mesh.vertex(to_3d(position, height * (height_share + bump)), shade(color, Vec3::new(outwards.x, upwards, outwards.y)), true, PLAIN_UV);
        }
    }
    let top = mesh.vertex(to_3d(point, height), shade(color, Vec3::Y), true, PLAIN_UV);
    let (foot, widest) = (first, first + BUSH_SIDES as u32);
    for side in 0..BUSH_SIDES as u32 {
        let next = (side + 1) % BUSH_SIDES as u32;
        mesh.indices.extend_from_slice(&[foot + side, foot + next, widest + side, widest + side, foot + next, widest + next]);
        mesh.indices.extend_from_slice(&[widest + side, widest + next, top]);
    }
    mesh.mark_leaves(first as usize, if evergreen { Crown::Conifer } else { Crown::Broadleaf }, seed);
}

/// A kind of tall grass: how tall and how many blades a clump has, how far its tips fan out
/// (m), how wide a blade is at its foot (m), and its colours at the foot and the tip.
pub(super) struct GrassKind {
    pub height: Spread,
    pub blades: usize,
    pub spread: f32,
    pub blade_width: f32,
    pub foot_color: [u8; 3],
    pub tip_color: [u8; 3],
}

/// Common reed: tall, with brown plumes.
pub(super) const REEDS: GrassKind = GrassKind {
    height: Spread::new(1.5, 1.0),
    blades: 7,
    spread: 0.7,
    blade_width: 0.3,
    foot_color: [78, 112, 58],
    tip_color: [140, 116, 84],
};

/// Marram grass on the dunes: short, grey-green, its tips bleached.
pub(super) const DUNE_GRASS: GrassKind = GrassKind {
    height: Spread::new(0.55, 0.4),
    blades: 6,
    spread: 0.5,
    blade_width: 0.14,
    foot_color: [104, 132, 98],
    tip_color: [168, 168, 128],
};

/// Each blade turns from the last by the golden angle, so that they fan out evenly.
const GOLDEN_ANGLE: f32 = 2.399_963;

/// A clump of grass of `kind` at `point`; `seed` (0..1) turns it and sizes its blades. The blades
/// turn to straw in autumn and winter, like the meadows.
pub(super) fn grass_clump(mesh: &mut MeshBuilder, point: Vec2, kind: &GrassKind, seed: f32) {
    let first = mesh.vertices.len();
    for blade in 0..kind.blades {
        let angle = seed * TAU + blade as f32 * GOLDEN_ANGLE;
        let outwards = Vec2::new(angle.cos(), angle.sin());
        let across = outwards.perp() * (kind.blade_width * 0.5);
        let blade_seed = geometry::hash01(point.x + blade as f32, point.y, 12);
        let tip = point + outwards * kind.spread * (0.4 + 0.6 * blade_seed);
        let facing = Vec3::new(outwards.x, 1.0, outwards.y);
        let foot_color = shade(kind.foot_color, facing);
        let left = mesh.vertex(to_3d(point - across, 0.0), foot_color, true, PLAIN_UV);
        let right = mesh.vertex(to_3d(point + across, 0.0), foot_color, true, PLAIN_UV);
        let top = mesh.vertex(to_3d(tip, kind.height.at(blade_seed)), shade(kind.tip_color, facing), true, PLAIN_UV);
        mesh.indices.extend_from_slice(&[left, right, top]);
    }
    mesh.mark_leaves(first, Crown::Grass, seed);
}

/// Round bales: their radius and width (m), sides, and colours: straw, or wrapped in white or
/// pale green film.
const BALE_RADIUS: f32 = 0.75;
const BALE_WIDTH: f32 = 1.2;
const BALE_SIDES: usize = 8;
const BALE_STRAW: [u8; 3] = [200, 172, 104];
const BALE_STRAW_END: [u8; 3] = [178, 150, 88];
const BALE_WRAPS: [[u8; 3]; 2] = [[226, 228, 224], [196, 214, 186]];
/// The share of the bales that are wrapped.
const WRAPPED_SHARE: f32 = 0.35;

/// A round bale lying on its side at `point`, its axis along `heading` (radians); `seed` (0..1)
/// picks straw or a wrapped one.
pub(super) fn hay_bale(mesh: &mut MeshBuilder, point: Vec2, heading: f32, seed: f32) {
    let wrapped = seed < WRAPPED_SHARE;
    let (side_color, end_color) = if wrapped {
        let wrap = pick(&BALE_WRAPS, seed / WRAPPED_SHARE);
        (wrap, wrap)
    } else {
        (BALE_STRAW, BALE_STRAW_END)
    };
    let axis = Vec3::new(heading.cos(), 0.0, heading.sin());
    let side = Vec3::new(-heading.sin(), 0.0, heading.cos());
    let centre = to_3d(point, BALE_RADIUS);
    let half = axis * (BALE_WIDTH * 0.5);
    let rim = |index: usize| {
        let angle = index as f32 / BALE_SIDES as f32 * TAU;
        side * angle.cos() + Vec3::Y * angle.sin()
    };
    for index in 0..BALE_SIDES {
        let (start, end) = (rim(index) * BALE_RADIUS, rim(index + 1) * BALE_RADIUS);
        let normal = rim(index) + rim(index + 1);
        mesh.quad([centre - half + start, centre + half + start, centre + half + end, centre - half + end], shade(side_color, normal));
    }
    for (end_centre, normal) in [(centre - half, -axis), (centre + half, axis)] {
        let hub = mesh.vertex(end_centre, shade(end_color, normal), true, PLAIN_UV);
        for index in 0..BALE_SIDES {
            mesh.vertex(end_centre + rim(index) * BALE_RADIUS, shade(end_color, normal), true, PLAIN_UV);
        }
        for index in 0..BALE_SIDES as u32 {
            mesh.indices.extend_from_slice(&[hub, hub + 1 + index, hub + 1 + (index + 1) % BALE_SIDES as u32]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plants_are_whole_meshes() {
        let mut mesh = MeshBuilder::new();
        bush(&mut mesh, Vec2::ZERO, 1.5, 1.2, 0.3, false);
        grass_clump(&mut mesh, Vec2::new(3.0, 0.0), &REEDS, 0.6);
        hay_bale(&mut mesh, Vec2::new(6.0, 0.0), 0.4, 0.8);
        assert!(mesh.indices.iter().all(|&index| (index as usize) < mesh.vertices.len()));
        assert_eq!(mesh.indices.len() % 3, 0);
        // nothing sinks below the ground
        assert!(mesh.vertices.iter().all(|vertex| vertex.position[1] >= -1e-4));
    }
}
