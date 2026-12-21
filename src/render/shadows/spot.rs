//! The lights' shadow maps: each chosen light (see `lights`) sees what it shines on down its
//! cone, into a square of the light atlas. The nearest lights get the largest squares, at the
//! atlas's top; the further ones smaller and smaller ones, below (a light far off covers a few
//! pixels of the screen, and a small map draws its shadows as sharply as they show).

use crate::render::lights::{Light, MAX_SHADOWED_LIGHTS};
use macroquad::prelude::{Mat4, Vec3};
use std::ops::Range;

/// The light atlas's side, in texels.
pub const LIGHT_ATLAS_SIZE: u32 = 4096;
/// The squares, nearest lights first: so many squares, so many texels across. The last size
/// takes the rest of `MAX_SHADOWED_LIGHTS` (which fills the atlas with them).
const TIERS: [(usize, u32); 6] = [(16, 512), (48, 256), (192, 128), (768, 64), (2048, 32), (usize::MAX, 16)];
/// A light's shadow map starts this far from it, m: past the lamp it shines from (keep in sync
/// with `LIGHT_NEAR_PLANE` in `lights.glsl`).
const NEAR_PLANE: f32 = 0.08;
/// A shadow map sees this much past the edge of its light's cone (radians), and no wider than
/// this (half its angle, radians: a wider cone is lit without shadows at its rim). Keep in sync
/// with `lights.glsl`.
const CONE_MARGIN: f32 = 0.05;
const MAX_HALF_VIEW: f32 = 1.4;
/// A light shining this close to straight up or down (the y of its unit direction) takes the
/// x axis for its shadow map's up (keep in sync with `VERTICAL_LIGHT` in `lights.glsl`).
const VERTICAL_LIGHT: f32 = 0.99;

/// The size (an index into `TIERS`) of square `index` of the atlas, which is the size the light
/// ranked `index` gets.
pub(super) fn tier(index: usize) -> usize {
    let mut first: usize = 0;
    for (tier, (count, _)) in TIERS.iter().enumerate() {
        if index < first.saturating_add(*count) {
            return tier;
        }
        first += count;
    }
    TIERS.len() - 1
}

/// The squares of each size, in the order of `TIERS`.
pub(super) fn tier_squares() -> impl Iterator<Item = Range<usize>> {
    let mut first: usize = 0;
    TIERS.iter().map(move |(count, _)| {
        let end = first.saturating_add(*count).min(MAX_SHADOWED_LIGHTS);
        std::mem::replace(&mut first, end)..end
    })
}

/// Where square `index` lies in the atlas: its corner and its side, in texels.
pub fn square(index: usize) -> (u32, u32, u32) {
    let (mut first, mut top): (usize, u32) = (0, 0);
    for (count, size) in TIERS {
        let across = (LIGHT_ATLAS_SIZE / size) as usize;
        if index < first.saturating_add(count) {
            let (column, row) = ((index - first) % across, (index - first) / across);
            return (column as u32 * size, top + row as u32 * size, size);
        }
        top += count.div_ceil(across) as u32 * size;
        first += count;
    }
    unreachable!("the last tier takes the rest")
}

/// The tangent of half the angle `light`'s shadow map sees.
pub fn tan_half_view(light: &Light) -> f32 {
    (light.cone + CONE_MARGIN).min(MAX_HALF_VIEW).tan()
}

/// Camera-relative world (the camera at `camera`) to the clip space of `light`'s shadow map.
pub fn light_clip(light: &Light, camera: Vec3) -> Mat4 {
    let projection = Mat4::perspective_rh_gl(tan_half_view(light).atan() * 2.0, 1.0, NEAR_PLANE, light.range);
    let up = if light.direction.y.abs() > VERTICAL_LIGHT { Vec3::X } else { Vec3::Y };
    projection * Mat4::look_to_rh(light.position - camera, light.direction, up)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::lights::ANY_DISTANCE;

    fn lamp() -> Light {
        Light { position: Vec3::new(1200.0, 30.0, -800.0), color: [1.0; 3], range: 25.0, direction: Vec3::NEG_Y, cone: 1.2, falloff: 4.0, owner: None, indoor: false, reach: ANY_DISTANCE }
    }

    #[test]
    fn the_cone_lies_inside_the_map() {
        let light = lamp();
        let camera = Vec3::new(1190.0, 2.0, -790.0);
        let clip = light_clip(&light, camera);
        // a point on the cone's edge, halfway along it
        let edge = light.position + Vec3::new(light.cone.sin(), -light.cone.cos(), 0.0) * 12.0;
        let projected = clip * (edge - camera).extend(1.0);
        let device = projected.truncate() / projected.w;
        assert!(device.x.abs() < 1.0 && device.y.abs() < 1.0 && device.z.abs() < 1.0, "{device:?}");
        // straight below, near the far end
        let below = clip * (light.position + Vec3::NEG_Y * 24.0 - camera).extend(1.0);
        assert!((below.x / below.w).abs() < 1e-3 && (below.y / below.w).abs() < 1e-3);
    }

    /// `lights.glsl` projects into a light's map from its position, direction, range and
    /// `tan_half_view` alone: that must match `light_clip`.
    #[test]
    fn the_shader_projects_as_the_shadow_pass_draws() {
        let tilted = Light { direction: Vec3::new(0.3, -0.5, 0.8).normalize(), cone: 0.6, ..lamp() };
        for light in [lamp(), tilted] {
            let camera = Vec3::new(1180.0, 3.0, -770.0);
            let point = light.position + light.direction * 9.0 + Vec3::new(1.5, 0.7, -2.0);
            let projected = light_clip(&light, camera) * (point - camera).extend(1.0);
            let expected = projected.truncate() / projected.w;
            // as in `lights_reaching`
            let up = if light.direction.y.abs() > VERTICAL_LIGHT { Vec3::X } else { Vec3::Y };
            let side = light.direction.cross(up).normalize();
            let above = side.cross(light.direction);
            let offset = point - light.position;
            let ahead = offset.dot(light.direction);
            let spread = ahead * tan_half_view(&light);
            let (near, far) = (NEAR_PLANE, light.range);
            let depth = (far + near) / (far - near) - 2.0 * far * near / ((far - near) * ahead);
            let shader = Vec3::new(offset.dot(side) / spread, offset.dot(above) / spread, depth);
            assert!((shader - expected).abs().max_element() < 1e-4, "{shader:?} {expected:?}");
        }
    }

    #[test]
    fn every_square_is_among_those_of_its_size() {
        let sizes: Vec<usize> = tier_squares().enumerate().flat_map(|(size, squares)| squares.map(move |_| size)).collect();
        assert_eq!(sizes, (0..MAX_SHADOWED_LIGHTS).map(tier).collect::<Vec<_>>());
    }

    #[test]
    fn the_squares_tile_the_atlas() {
        let smallest = TIERS[TIERS.len() - 1].1;
        let mut covered = vec![false; (LIGHT_ATLAS_SIZE / smallest).pow(2) as usize];
        for index in 0..MAX_SHADOWED_LIGHTS {
            let (x, y, size) = square(index);
            assert!(x + size <= LIGHT_ATLAS_SIZE && y + size <= LIGHT_ATLAS_SIZE, "square {index}");
            assert_eq!(size, TIERS[tier(index)].1);
            for row in (y..y + size).step_by(smallest as usize) {
                for column in (x..x + size).step_by(smallest as usize) {
                    let cell = &mut covered[(row / smallest * (LIGHT_ATLAS_SIZE / smallest) + column / smallest) as usize];
                    assert!(!*cell, "square {index} overlaps");
                    *cell = true;
                }
            }
        }
    }
}
