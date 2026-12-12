//! Trees: conifers, birches, poplars and broadleaf trees, and palms (low-poly, with leaves the
//! shader sways and colours by the season, see `render::Crown`).

use super::style::pick;
use crate::geometry;
use crate::render::{shade, to_3d, Crown, MeshBuilder, PLAIN_UV};
use macroquad::math::{Vec2, Vec3};
use std::f32::consts::TAU;

/// A size that varies from tree to tree: `base` plus up to `range` more.
#[derive(Clone, Copy)]
struct Spread {
    base: f32,
    range: f32,
}

impl Spread {
    const fn new(base: f32, range: f32) -> Spread {
        Spread { base, range }
    }

    fn at(self, seed: f32) -> f32 {
        self.base + seed * self.range
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Species {
    Conifer,
    /// white trunk, light leaves
    Birch,
    /// tall and narrow
    Poplar,
    Broadleaf,
}

/// The shape of a species: the tree's height, the trunk's radius, the crown's radius, and the
/// heights of the crown's widest ring and of its bottom as shares of the tree's height.
struct SpeciesShape {
    height: Spread,
    trunk_radius: Spread,
    crown_radius: Spread,
    crown_ring_share: f32,
    crown_bottom_share: f32,
}

impl Species {
    /// The species for `variant_seed`: 40% conifers, 12% birches, 8% poplars, the rest broadleaf.
    fn of(variant_seed: f32) -> Species {
        if variant_seed < 0.4 {
            Species::Conifer
        } else if variant_seed < 0.52 {
            Species::Birch
        } else if variant_seed < 0.6 {
            Species::Poplar
        } else {
            Species::Broadleaf
        }
    }

    fn shape(self) -> SpeciesShape {
        const TRUNK: Spread = Spread::new(0.22, 0.12);
        const TALL: Spread = Spread::new(7.0, 9.0);
        match self {
            Species::Conifer => SpeciesShape { height: TALL, trunk_radius: TRUNK, crown_radius: Spread::new(2.0, 1.4), crown_ring_share: 0.25, crown_bottom_share: 0.22 },
            Species::Birch => SpeciesShape { height: Spread::new(8.0, 6.0), trunk_radius: Spread::new(0.16, 0.06), crown_radius: Spread::new(1.8, 1.2), crown_ring_share: 0.55, crown_bottom_share: 0.35 },
            Species::Poplar => SpeciesShape { height: Spread::new(14.0, 8.0), trunk_radius: TRUNK, crown_radius: Spread::new(1.6, 0.6), crown_ring_share: 0.45, crown_bottom_share: 0.18 },
            Species::Broadleaf => SpeciesShape { height: TALL, trunk_radius: TRUNK, crown_radius: Spread::new(2.6, 2.4), crown_ring_share: 0.55, crown_bottom_share: 0.35 },
        }
    }

    fn crown(self) -> Crown {
        match self {
            Species::Conifer => Crown::Conifer,
            Species::Birch | Species::Poplar => Crown::Birch,
            Species::Broadleaf => Crown::Broadleaf,
        }
    }
}

const TRUNK_COLOR: [u8; 3] = [96, 74, 56];
const BIRCH_TRUNK_COLOR: [u8; 3] = [226, 222, 216];
const LEAF_GREENS: [[u8; 3]; 5] = [[58, 100, 48], [72, 112, 52], [50, 88, 46], [84, 120, 58], [64, 104, 60]];
/// A copper beech here and there (among the broadleaf trees with the largest size seeds).
const COPPER_BEECH_COLOR: [u8; 3] = [150, 92, 60];
const COPPER_BEECH_SEED: f32 = 0.94;
/// The trunk reaches this share of the tree's height (into the crown).
const TRUNK_HEIGHT_SHARE: f32 = 0.45;
/// Sides of the crown's ring.
const CROWN_SIDES: usize = 6;

/// A tree standing at `point`; `variant_seed` (0..1) picks the species and turns it,
/// `size_seed` (0..1) sizes it and varies its colour.
pub(super) fn tree(mesh: &mut MeshBuilder, point: Vec2, variant_seed: f32, size_seed: f32) {
    let species = Species::of(variant_seed);
    let shape = species.shape();
    let height = shape.height.at(size_seed);
    let trunk_color = if species == Species::Birch { BIRCH_TRUNK_COLOR } else { TRUNK_COLOR };
    let trunk_radius = shape.trunk_radius.at(size_seed);
    // trunk: triangular prism
    let trunk_first = mesh.next_index();
    for side in 0..3 {
        let angle = side as f32 / 3.0 * TAU + variant_seed * 3.0;
        let offset = Vec2::new(angle.cos(), angle.sin()) * trunk_radius;
        let color = shade(trunk_color, Vec3::new(offset.x, 0.0, offset.y));
        mesh.vertex(to_3d(point + offset, 0.0), color, true, PLAIN_UV);
        mesh.vertex(to_3d(point + offset, height * TRUNK_HEIGHT_SHARE), color, true, PLAIN_UV);
    }
    prism_sides(mesh, trunk_first);
    let mut green = pick(&LEAF_GREENS, size_seed * 0.7 + variant_seed * 0.3);
    if species == Species::Conifer {
        // darker and bluer
        green = [green[0] / 2 + 15, green[1] - 10, green[2] / 2 + 20];
    } else if species == Species::Birch {
        green = [green[0] + 30, green[1] + 34, green[2] + 6];
    } else if size_seed > COPPER_BEECH_SEED {
        green = COPPER_BEECH_COLOR;
    }
    // crown: a double cone from a ring, to a top and to a bottom point
    let crown_radius = shape.crown_radius.at(size_seed);
    let ring_height = height * shape.crown_ring_share;
    let ring_first = mesh.next_index();
    for side in 0..CROWN_SIDES {
        let angle = side as f32 / CROWN_SIDES as f32 * TAU + size_seed * 2.0;
        let outwards = Vec2::new(angle.cos(), angle.sin());
        mesh.vertex(to_3d(point + outwards * crown_radius, ring_height), shade(green, Vec3::new(outwards.x, 0.3, outwards.y)), true, PLAIN_UV);
    }
    let top = mesh.vertex(to_3d(point, height), shade(green, Vec3::Y), true, PLAIN_UV);
    let bottom_height = height * shape.crown_bottom_share;
    let bottom = mesh.vertex(to_3d(point, bottom_height), shade(green, -Vec3::Y * 0.3 + Vec3::Y * 0.2), true, PLAIN_UV);
    for side in 0..CROWN_SIDES as u32 {
        let (current, next) = (ring_first + side, ring_first + (side + 1) % CROWN_SIDES as u32);
        mesh.indices.extend_from_slice(&[current, next, top, current, next, bottom]);
    }
    mesh.mark_leaves(ring_first as usize, species.crown(), variant_seed * 7.13 + size_seed * 3.71);
}

/// The sides of a triangular prism whose vertices come in (bottom, top) pairs from `first`.
fn prism_sides(mesh: &mut MeshBuilder, first: u32) {
    for side in 0..3u32 {
        let next = (side + 1) % 3;
        let (bottom, top, next_bottom, next_top) = (first + side * 2, first + side * 2 + 1, first + next * 2, first + next * 2 + 1);
        mesh.indices.extend_from_slice(&[bottom, next_bottom, next_top, bottom, next_top, top]);
    }
}

const PALM_HEIGHT: Spread = Spread::new(7.5, 6.0);
/// How far the top of the trunk leans out from its foot, m.
const PALM_LEAN: Spread = Spread::new(0.6, 1.6);
const PALM_TRUNK_COLORS: [[u8; 3]; 2] = [[150, 116, 86], [128, 98, 74]];
/// The trunk is built of this many rings (alternately coloured), tapering from the radius at
/// the foot by the given amount.
const PALM_TRUNK_RINGS: usize = 6;
const PALM_TRUNK_RADIUS: f32 = 0.26;
const PALM_TRUNK_TAPER: f32 = 0.1;
const PALM_FROND_GREENS: [[u8; 3]; 3] = [[64, 150, 82], [50, 132, 90], [82, 160, 74]];
const PALM_FRONDS: usize = 8;
const PALM_FROND_LENGTH: Spread = Spread::new(3.4, 1.4);
const PALM_FROND_HALF_WIDTH: f32 = 0.75;
/// The middle of a frond arches up by this much, and its tip droops by this much (and more).
const PALM_FROND_ARCH: f32 = 0.55;
const PALM_FROND_DROOP: f32 = 1.3;
const COCONUT_COLOR: [u8; 3] = [96, 70, 48];
/// The bunch of coconuts under the fronds: its half width, and its bottom and top below the top
/// of the trunk.
const COCONUTS_HALF_WIDTH: f32 = 0.32;
const COCONUTS_BOTTOM_BELOW_TOP: f32 = 0.55;
const COCONUTS_TOP_BELOW_TOP: f32 = 0.05;

/// The centre line of the trunk of the palm at `point` (see `palm`): its centre at a share
/// (0..1) of its height, curving more towards the top.
pub fn palm_trunk(point: Vec2, variant_seed: f32, size_seed: f32) -> impl Fn(f32) -> Vec3 {
    let height = PALM_HEIGHT.at(size_seed);
    let lean_angle = variant_seed * TAU;
    let lean = Vec2::new(lean_angle.cos(), lean_angle.sin()) * PALM_LEAN.at(size_seed);
    move |share: f32| to_3d(point + lean * (share * share), height * share)
}

/// A palm tree with a leaning, slightly curved trunk and drooping fronds; `variant_seed` (0..1)
/// sets the direction it leans and the droop of its fronds, `size_seed` (0..1) its height.
pub fn palm(mesh: &mut MeshBuilder, point: Vec2, variant_seed: f32, size_seed: f32) {
    let trunk_at = palm_trunk(point, variant_seed, size_seed);
    for ring in 0..PALM_TRUNK_RINGS {
        let (bottom_share, top_share) = (ring as f32 / PALM_TRUNK_RINGS as f32, (ring + 1) as f32 / PALM_TRUNK_RINGS as f32);
        let (bottom_centre, top_centre) = (trunk_at(bottom_share), trunk_at(top_share));
        let (bottom_radius, top_radius) = (PALM_TRUNK_RADIUS - PALM_TRUNK_TAPER * bottom_share, PALM_TRUNK_RADIUS - PALM_TRUNK_TAPER * top_share);
        let first = mesh.next_index();
        for side in 0..3 {
            let angle = side as f32 / 3.0 * TAU + variant_seed;
            let outwards = Vec3::new(angle.cos(), 0.0, angle.sin());
            let color = shade(PALM_TRUNK_COLORS[ring % 2], outwards);
            mesh.vertex(bottom_centre + outwards * bottom_radius, color, true, PLAIN_UV);
            mesh.vertex(top_centre + outwards * top_radius, color, true, PLAIN_UV);
        }
        prism_sides(mesh, first);
    }
    let top = trunk_at(1.0);
    let crown_first = mesh.vertices.len();
    for frond in 0..PALM_FRONDS {
        let angle = frond as f32 / PALM_FRONDS as f32 * TAU + size_seed * 5.0;
        let outwards = Vec3::new(angle.cos(), 0.0, angle.sin());
        let side = Vec3::new(-angle.sin(), 0.0, angle.cos());
        let length = PALM_FROND_LENGTH.at(geometry::hash01(point.x + frond as f32, point.y, 9));
        let middle = top + outwards * (length * 0.5) + Vec3::Y * PALM_FROND_ARCH;
        let tip = top + outwards * length - Vec3::Y * (PALM_FROND_DROOP + variant_seed);
        let color = PALM_FROND_GREENS[frond % 3];
        let upper_side = shade(color, Vec3::Y + outwards * 0.3);
        let base_index = mesh.vertex(top, upper_side, true, PLAIN_UV);
        let left_index = mesh.vertex(middle + side * PALM_FROND_HALF_WIDTH, upper_side, true, PLAIN_UV);
        let right_index = mesh.vertex(middle - side * PALM_FROND_HALF_WIDTH, shade(color, Vec3::Y * 0.4 + side), true, PLAIN_UV);
        let tip_index = mesh.vertex(tip, shade(color, outwards), true, PLAIN_UV);
        mesh.indices.extend_from_slice(&[base_index, left_index, right_index, left_index, tip_index, right_index]);
    }
    mesh.mark_leaves(crown_first, Crown::Palm, variant_seed * 3.1 + size_seed);
    mesh.cuboid(
        top - Vec3::new(COCONUTS_HALF_WIDTH, COCONUTS_BOTTOM_BELOW_TOP, COCONUTS_HALF_WIDTH),
        top + Vec3::new(COCONUTS_HALF_WIDTH, -COCONUTS_TOP_BELOW_TOP, COCONUTS_HALF_WIDTH),
        COCONUT_COLOR,
        true,
    );
}
