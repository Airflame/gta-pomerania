//! Trees: spruces, pines, birches, poplars, broadleaf and fruit trees, in the mix of the woodland
//! they stand in, and palms (low-poly, with leaves the shader sways and colours by the season, see
//! `render::Crown`).

use super::{prism_sides, Spread};
use crate::geometry;
use crate::osm::Tags;
use crate::render::{shade, to_3d, Crown, MeshBuilder, Surface, PLAIN_UV};
use crate::world::style::pick;
use macroquad::math::{Vec2, Vec3};
use std::f32::consts::TAU;

#[derive(Clone, Copy, PartialEq)]
enum Species {
    /// a tiered cone
    Spruce,
    /// Scots pine: a tall bare trunk, orange near the top, under a flat crown
    Pine,
    /// white trunk, light leaves
    Birch,
    /// tall and narrow
    Poplar,
    Broadleaf,
}

/// The mix of species where a tree stands (from OSM `leaf_type`).
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Woodland {
    Mixed,
    /// needleleaved: pines and spruces, a birch here and there
    Coniferous,
    /// broadleaved: beeches, oaks, birches
    Deciduous,
}

impl Woodland {
    pub fn of(tags: &Tags) -> Woodland {
        match tags.get("leaf_type").map(|value| value.as_str()) {
            Some("needleleaved") => Woodland::Coniferous,
            Some("broadleaved") => Woodland::Deciduous,
            _ => Woodland::Mixed,
        }
    }

    /// The shares of spruces, pines, birches and poplars (the rest are broadleaf trees).
    fn shares(self) -> [f32; 4] {
        match self {
            Woodland::Mixed => [0.25, 0.15, 0.12, 0.08],
            Woodland::Coniferous => [0.30, 0.55, 0.10, 0.0],
            Woodland::Deciduous => [0.04, 0.04, 0.12, 0.04],
        }
    }

    /// The species for `variant_seed` (0..1).
    fn species(self, variant_seed: f32) -> Species {
        let mut threshold = 0.0;
        for (share, species) in self.shares().into_iter().zip([Species::Spruce, Species::Pine, Species::Birch, Species::Poplar]) {
            threshold += share;
            if variant_seed < threshold {
                return species;
            }
        }
        Species::Broadleaf
    }
}

/// The shape of a species: the tree's height, the trunk's radius and how far up the tree it
/// reaches, the crown's radius, and the heights of the crown's widest ring and of its bottom as
/// shares of the tree's height.
struct SpeciesShape {
    height: Spread,
    trunk_radius: Spread,
    trunk_share: f32,
    crown_radius: Spread,
    crown_ring_share: f32,
    crown_bottom_share: f32,
}

impl Species {
    fn shape(self) -> SpeciesShape {
        const TRUNK: Spread = Spread::new(0.22, 0.12);
        const TALL: Spread = Spread::new(7.0, 9.0);
        const TRUNK_SHARE: f32 = 0.45;
        match self {
            Species::Spruce => SpeciesShape { height: TALL, trunk_radius: TRUNK, trunk_share: TRUNK_SHARE, crown_radius: Spread::new(2.0, 1.4), crown_ring_share: 0.25, crown_bottom_share: 0.22 },
            Species::Pine => SpeciesShape { height: Spread::new(11.0, 8.0), trunk_radius: Spread::new(0.2, 0.12), trunk_share: 0.8, crown_radius: Spread::new(2.2, 1.4), crown_ring_share: 0.8, crown_bottom_share: 0.62 },
            Species::Birch => SpeciesShape { height: Spread::new(8.0, 6.0), trunk_radius: Spread::new(0.16, 0.06), trunk_share: TRUNK_SHARE, crown_radius: Spread::new(1.8, 1.2), crown_ring_share: 0.55, crown_bottom_share: 0.35 },
            Species::Poplar => SpeciesShape { height: Spread::new(14.0, 8.0), trunk_radius: TRUNK, trunk_share: TRUNK_SHARE, crown_radius: Spread::new(1.6, 0.6), crown_ring_share: 0.45, crown_bottom_share: 0.18 },
            Species::Broadleaf => SpeciesShape { height: TALL, trunk_radius: TRUNK, trunk_share: TRUNK_SHARE, crown_radius: Spread::new(2.6, 2.4), crown_ring_share: 0.55, crown_bottom_share: 0.35 },
        }
    }

    fn crown(self) -> Crown {
        match self {
            Species::Spruce | Species::Pine => Crown::Conifer,
            Species::Birch | Species::Poplar => Crown::Birch,
            Species::Broadleaf => Crown::Broadleaf,
        }
    }
}

const TRUNK_COLOR: [u8; 3] = [96, 74, 56];
const BIRCH_TRUNK_COLOR: [u8; 3] = [226, 222, 216];
/// The upper trunk of a Scots pine, bare and orange.
const PINE_TRUNK_COLOR: [u8; 3] = [150, 92, 62];
const LEAF_GREENS: [[u8; 3]; 5] = [[58, 100, 48], [72, 112, 52], [50, 88, 46], [84, 120, 58], [64, 104, 60]];
/// A copper beech here and there (among the broadleaf trees with the largest size seeds).
const COPPER_BEECH_COLOR: [u8; 3] = [150, 92, 60];
const COPPER_BEECH_SEED: f32 = 0.94;
/// Sides of the crown's rings.
const CROWN_SIDES: usize = 6;
/// A rounded crown's upper ring: this share of the way from its widest ring up to the top, and
/// this share of its radius.
const UPPER_RING_RISE: f32 = 0.5;
const UPPER_RING_RADIUS: f32 = 0.72;
/// A spruce's upper tier: its ring this share of the way up the tree and this share of the
/// lower tier's radius; the lower tier's tip this share of the way up the tree, the upper tier's
/// underside this share.
const SPRUCE_UPPER_RING_SHARE: f32 = 0.52;
const SPRUCE_UPPER_RADIUS: f32 = 0.62;
const SPRUCE_LOWER_TIP_SHARE: f32 = 0.72;
const SPRUCE_UPPER_BOTTOM_SHARE: f32 = 0.45;

/// A tree standing at `point`, of a species of `woodland`; `variant_seed` (0..1) picks the
/// species and turns it, `size_seed` (0..1) sizes it and varies its colour.
pub fn woodland_tree(mesh: &mut MeshBuilder, point: Vec2, woodland: Woodland, variant_seed: f32, size_seed: f32) {
    let species = woodland.species(variant_seed);
    let shape = species.shape();
    let height = shape.height.at(size_seed);
    let trunk_color = match species {
        Species::Birch => BIRCH_TRUNK_COLOR,
        Species::Pine => PINE_TRUNK_COLOR,
        _ => TRUNK_COLOR,
    };
    trunk(mesh, point, shape.trunk_radius.at(size_seed), height * shape.trunk_share, trunk_color, variant_seed * 3.0);
    let mut green = pick(&LEAF_GREENS, size_seed * 0.7 + variant_seed * 0.3);
    match species {
        // darker and bluer
        Species::Spruce | Species::Pine => green = [green[0] / 2 + 15, green[1] - 10, green[2] / 2 + 20],
        Species::Birch => green = [green[0] + 30, green[1] + 34, green[2] + 6],
        Species::Broadleaf if size_seed > COPPER_BEECH_SEED => green = COPPER_BEECH_COLOR,
        _ => {}
    }
    let crown_radius = shape.crown_radius.at(size_seed);
    let turn = size_seed * 2.0;
    let crown_first = mesh.vertices.len();
    match species {
        Species::Spruce => {
            // two tiers: the upper cone stands out of the lower one
            let lower_tip = height * SPRUCE_LOWER_TIP_SHARE;
            cone(mesh, point, crown_radius, height * shape.crown_bottom_share, height * shape.crown_ring_share, lower_tip, green, turn);
            let upper_ring = height * SPRUCE_UPPER_RING_SHARE;
            cone(mesh, point, crown_radius * SPRUCE_UPPER_RADIUS, height * SPRUCE_UPPER_BOTTOM_SHARE, upper_ring, height, green, turn + 0.5);
        }
        Species::Pine => cone(mesh, point, crown_radius, height * shape.crown_bottom_share, height * shape.crown_ring_share, height, green, turn),
        _ => rounded_crown(mesh, point, crown_radius, height * shape.crown_bottom_share, height * shape.crown_ring_share, height, green, turn),
    }
    mesh.mark_leaves(crown_first, species.crown(), variant_seed * 7.13 + size_seed * 3.71);
}

/// Fruit trees: short, with round crowns that blossom in spring (their crown seeds are those the
/// shader gives blossom, see `foliage_color`).
const FRUIT_TREE_HEIGHT: Spread = Spread::new(3.6, 1.8);
const FRUIT_TREE_TRUNK_RADIUS: f32 = 0.12;
const FRUIT_TREE_TRUNK_SHARE: f32 = 0.4;
const FRUIT_TREE_CROWN_RADIUS: Spread = Spread::new(1.6, 0.8);
const FRUIT_TREE_RING_SHARE: f32 = 0.55;
const FRUIT_TREE_BOTTOM_SHARE: f32 = 0.3;
const BLOSSOM_SEEDS: Spread = Spread::new(0.87, 0.12);

/// A fruit tree at `point` (an orchard's, a garden's); `seed` (0..1) sizes it and turns it.
pub fn fruit_tree(mesh: &mut MeshBuilder, point: Vec2, seed: f32) {
    let height = FRUIT_TREE_HEIGHT.at(seed);
    trunk(mesh, point, FRUIT_TREE_TRUNK_RADIUS, height * FRUIT_TREE_TRUNK_SHARE, TRUNK_COLOR, seed * 5.0);
    let crown_first = mesh.vertices.len();
    let green = pick(&LEAF_GREENS, seed);
    rounded_crown(mesh, point, FRUIT_TREE_CROWN_RADIUS.at(seed), height * FRUIT_TREE_BOTTOM_SHARE, height * FRUIT_TREE_RING_SHARE, height, green, seed * 4.0);
    mesh.mark_leaves(crown_first, Crown::Broadleaf, BLOSSOM_SEEDS.at(geometry::hash01(point.x, point.y, 11)));
}

/// A trunk: a triangular prism `height` tall, turned by `turn` (radians).
fn trunk(mesh: &mut MeshBuilder, point: Vec2, radius: f32, height: f32, color: [u8; 3], turn: f32) {
    /// A side of a triangle is this many times as long as the radius of the circle round it.
    const SIDE_PER_RADIUS: f32 = 1.732;
    let first = mesh.next_index();
    for side in 0..3 {
        let angle = side as f32 / 3.0 * TAU + turn;
        let offset = Vec2::new(angle.cos(), angle.sin()) * radius;
        let color = shade(color, Vec3::new(offset.x, 0.0, offset.y));
        // (the third side runs back over the pattern of the other two)
        let along = side as f32 * radius * SIDE_PER_RADIUS;
        mesh.vertex(to_3d(point + offset, 0.0), color, true, Surface::Bark.uv(along, 0.0));
        mesh.vertex(to_3d(point + offset, height), color, true, Surface::Bark.uv(along, height));
    }
    prism_sides(mesh, first);
}

/// A ring of `CROWN_SIDES` vertices around `point` at height `y`, turned by `turn` (radians),
/// shaded as if facing out and up by `upwards`. Returns the first one's index.
fn crown_ring(mesh: &mut MeshBuilder, point: Vec2, radius: f32, y: f32, color: [u8; 3], turn: f32, upwards: f32) -> u32 {
    let first = mesh.next_index();
    for side in 0..CROWN_SIDES {
        let angle = side as f32 / CROWN_SIDES as f32 * TAU + turn;
        let outwards = Vec2::new(angle.cos(), angle.sin());
        mesh.vertex(to_3d(point + outwards * radius, y), shade(color, Vec3::new(outwards.x, upwards, outwards.y)), true, PLAIN_UV);
    }
    first
}

/// Triangles from each edge of the ring at `ring` to the vertex `apex`.
fn ring_fan(mesh: &mut MeshBuilder, ring: u32, apex: u32) {
    for side in 0..CROWN_SIDES as u32 {
        mesh.indices.extend_from_slice(&[ring + side, ring + (side + 1) % CROWN_SIDES as u32, apex]);
    }
}

/// Bottom shading of a crown's underside: mostly away from the light.
const UNDERSIDE_UPWARDS: f32 = -0.1;

/// A double cone: a ring of `radius` at `ring_y`, to a top at `top_y` and a bottom at `bottom_y`.
fn cone(mesh: &mut MeshBuilder, point: Vec2, radius: f32, bottom_y: f32, ring_y: f32, top_y: f32, color: [u8; 3], turn: f32) {
    let ring = crown_ring(mesh, point, radius, ring_y, color, turn, 0.3);
    let top = mesh.vertex(to_3d(point, top_y), shade(color, Vec3::Y), true, PLAIN_UV);
    let bottom = mesh.vertex(to_3d(point, bottom_y), shade(color, Vec3::Y * UNDERSIDE_UPWARDS), true, PLAIN_UV);
    ring_fan(mesh, ring, top);
    ring_fan(mesh, ring, bottom);
}

/// A rounded crown: a widest ring of `radius` at `ring_y`, a narrower one turned half a side
/// above it, a top at `top_y` and a bottom at `bottom_y`.
fn rounded_crown(mesh: &mut MeshBuilder, point: Vec2, radius: f32, bottom_y: f32, ring_y: f32, top_y: f32, color: [u8; 3], turn: f32) {
    let half_side = 0.5 / CROWN_SIDES as f32 * TAU;
    let widest = crown_ring(mesh, point, radius, ring_y, color, turn, 0.2);
    let upper = crown_ring(mesh, point, radius * UPPER_RING_RADIUS, ring_y + (top_y - ring_y) * UPPER_RING_RISE, color, turn + half_side, 0.8);
    let top = mesh.vertex(to_3d(point, top_y), shade(color, Vec3::Y), true, PLAIN_UV);
    let bottom = mesh.vertex(to_3d(point, bottom_y), shade(color, Vec3::Y * UNDERSIDE_UPWARDS), true, PLAIN_UV);
    for side in 0..CROWN_SIDES as u32 {
        let next = (side + 1) % CROWN_SIDES as u32;
        // the upper ring's vertex `side` lies between the widest ring's `side` and `next`
        mesh.indices.extend_from_slice(&[widest + side, widest + next, upper + side, upper + side, widest + next, upper + next]);
    }
    ring_fan(mesh, upper, top);
    ring_fan(mesh, widest, bottom);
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn woodlands_mix_their_species() {
        let count = |woodland: Woodland, species: Species| (0..1000).filter(|seed| woodland.species(*seed as f32 / 1000.0) == species).count();
        assert!(count(Woodland::Coniferous, Species::Pine) + count(Woodland::Coniferous, Species::Spruce) > 800);
        assert!(count(Woodland::Deciduous, Species::Broadleaf) > 700);
        // a mixed wood keeps the shares of birches, poplars and broadleaf trees it always had
        assert_eq!(Woodland::Mixed.species(0.45) as u8, Species::Birch as u8);
        assert_eq!(Woodland::Mixed.species(0.55) as u8, Species::Poplar as u8);
        assert_eq!(Woodland::Mixed.species(0.61) as u8, Species::Broadleaf as u8);
    }

    #[test]
    fn crowns_are_marked_as_leaves() {
        let mut mesh = MeshBuilder::new();
        for seed in [0.1, 0.3, 0.45, 0.55, 0.9] {
            woodland_tree(&mut mesh, Vec2::ZERO, Woodland::Mixed, seed, 0.5);
        }
        fruit_tree(&mut mesh, Vec2::new(5.0, 5.0), 0.5);
        let leaves = mesh.vertices.iter().filter(|vertex| vertex.color[3] == crate::render::MATERIAL_LEAF).count();
        // every vertex is a trunk's (6 a tree) or a crown's
        assert_eq!(leaves, mesh.vertices.len() - 6 * 6);
        assert!(mesh.indices.iter().all(|&index| (index as usize) < mesh.vertices.len()));
    }
}
