//! What grows in the world, in low poly, with leaves and grass the shader colours by the season.
//!
//! - `trees`: the species and their mix in each woodland, trees, fruit trees and palms.
//! - `plants`: bushes, clumps of reeds and dune grass, and hay bales on the fields.
//! - `planting`: what is scattered over each kind of land, and the trees along tree rows.

mod planting;
mod plants;
mod trees;

pub use planting::{plant_area, shore_value, single_trees, tree_rows};
pub use trees::{palm, palm_trunk};

use crate::render::MeshBuilder;

/// A size that varies from plant to plant: `base` plus up to `range` more.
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

/// The sides of a triangular prism whose vertices come in (bottom, top) pairs from `first`.
fn prism_sides(mesh: &mut MeshBuilder, first: u32) {
    for side in 0..3u32 {
        let next = (side + 1) % 3;
        let (bottom, top, next_bottom, next_top) = (first + side * 2, first + side * 2 + 1, first + next * 2, first + next * 2 + 1);
        mesh.indices.extend_from_slice(&[bottom, next_bottom, next_top, bottom, next_top, top]);
    }
}
