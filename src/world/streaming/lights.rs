//! A loaded region's lights (see `render::lights`), grouped by the chunk they stand in, so that
//! the groups out of sight are passed over whole. A chunk's small lights (`Light::nearby`), which
//! light the scene only near the camera, are a group of their own.

use super::super::chunks::{ChunkKey, Chunks};
use crate::render::Light;
use macroquad::math::Vec3;
use std::collections::HashMap;

/// Lights of one chunk, and the box round all they light (world, m).
pub struct LightGroup {
    pub min: Vec3,
    pub max: Vec3,
    /// the furthest from which any of them lights the scene (see `Light::reach`), m
    pub reach: f32,
    pub lights: Vec<Light>,
}

impl LightGroup {
    /// The distance from `point` to the group's box, m.
    pub fn distance(&self, point: Vec3) -> f32 {
        (self.min - point).max(point - self.max).max(Vec3::ZERO).length()
    }
}

/// The lights of the meshes of `chunks`, grouped.
pub(super) fn light_groups(chunks: &Chunks) -> Vec<LightGroup> {
    let mut grouped: HashMap<(ChunkKey, bool), Vec<Light>> = HashMap::new();
    for (key, mesh) in chunks.opaque.iter().chain(&chunks.glow).chain(&chunks.occluded_glow).chain(&chunks.water) {
        for light in &mesh.lights {
            grouped.entry((*key, light.reach.is_finite())).or_default().push(*light);
        }
    }
    grouped
        .into_values()
        .map(|lights| {
            let min = lights.iter().map(|light| light.position - light.range).fold(Vec3::INFINITY, Vec3::min);
            let max = lights.iter().map(|light| light.position + light.range).fold(Vec3::NEG_INFINITY, Vec3::max);
            let reach = lights.iter().map(|light| light.reach).fold(0.0, f32::max);
            LightGroup { min, max, reach, lights }
        })
        .collect()
}
