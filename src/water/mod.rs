//! Water: the lakes, ponds and rivers, and the Baltic. Where still water lies and how deep it is
//! comes from the terrain (`terrain::water_depth`, `terrain::bed`); this module holds its surface:
//! the levels it is drawn at, the sea's rolling waves, and what is in the water at a point.
//!
//! - `waves`: the sea's Gerstner waves, raised by the wind and breaking in the shallows

pub mod waves;

pub use waves::Waves;

use crate::terrain;
use macroquad::math::Vec2;

/// The sea's surface lies this high, m (a hair under the land, which is kept at least 0.3 m up,
/// see `terrain`).
pub const SEA_LEVEL: f32 = 0.19;
/// Lakes and rivers are drawn this far above the height of their (levelled) ground, m (see
/// `area_style`).
pub const LAKE_SURFACE_LIFT: f32 = 0.20;

/// Still water at a point: a lake, a pond or the sea.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StillWater {
    /// the height of its surface (in the sea, raised or lowered by the waves), m
    pub surface: f32,
    /// the height of the ground under it, m
    pub bed: f32,
    pub sea: bool,
}

/// The still water at `point`, with the sea's surface moved by the `waves` at `time` (s); None on
/// land, where the bed rises above the water (on the beach, above the waves running up it), and
/// on rivers, which have no depth.
pub fn at(point: Vec2, waves: &Waves, time: f32) -> Option<StillWater> {
    let level = terrain::water_level(point)?;
    let bed = terrain::bed(point);
    let sea = terrain::in_sea(point);
    let surface = if sea { SEA_LEVEL + waves.height_at(point, time, level - bed) } else { level + LAKE_SURFACE_LIFT };
    (surface > bed).then_some(StillWater { surface, bed, sea })
}

/// The surface of still water at `point` as drawn, without the sea's waves, where the bed lies
/// under it; None on land, and on the banks.
pub fn still_surface(point: Vec2) -> Option<f32> {
    let level = terrain::water_level(point)?;
    let surface = if terrain::in_sea(point) { SEA_LEVEL } else { level + LAKE_SURFACE_LIFT };
    (terrain::bed(point) < surface).then_some(surface)
}

/// The bed at `point` where it lies under still water (see `still_surface`); None on land, and
/// on the banks, where the ground is `terrain::height`.
pub fn bed_under(point: Vec2) -> Option<f32> {
    still_surface(point).map(|_| terrain::bed(point))
}
