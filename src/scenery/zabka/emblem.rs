//! The stores' emblem: the face of a frog, self-lit.

use super::Color;
use crate::render::{MeshBuilder, MATERIAL_GLOW, PLAIN_UV};
use macroquad::math::{Vec2, Vec3};
use std::f32::consts::TAU;

/// The discs the face is made of, back to front: the middle and the half sizes as shares of the
/// emblem's half size, and whether it has the colour of the face (else of what is behind it).
const DISCS: [(Vec2, Vec2, bool); 9] = [
    // the eyes standing up over the head, and the head
    (Vec2::new(-0.52, 0.52), Vec2::new(0.4, 0.4), true),
    (Vec2::new(0.52, 0.52), Vec2::new(0.4, 0.4), true),
    (Vec2::new(0.0, -0.12), Vec2::new(1.0, 0.72), true),
    // the pupils
    (Vec2::new(-0.52, 0.54), Vec2::new(0.2, 0.2), false),
    (Vec2::new(0.52, 0.54), Vec2::new(0.2, 0.2), false),
    // the smile: a disc with most of it covered again
    (Vec2::new(0.0, -0.2), Vec2::new(0.68, 0.42), false),
    (Vec2::new(0.0, -0.08), Vec2::new(0.74, 0.42), true),
    // the nostrils
    (Vec2::new(-0.14, 0.12), Vec2::new(0.05, 0.05), false),
    (Vec2::new(0.14, 0.12), Vec2::new(0.05, 0.05), false),
];
/// Each disc stands this far (as a share of the half size) before the one behind it, in this many
/// segments.
const LAYER_STEP: f32 = 0.012;
const SEGMENTS: u32 = 20;

/// The emblem `half_size` (m) big round `centre`, on a face on which `right` (horizontal, unit)
/// points to the right for who looks at it; in `color`, its features in the colour `behind`.
pub fn emblem(mesh: &mut MeshBuilder, centre: Vec3, right: Vec3, half_size: f32, color: Color, behind: Color) {
    let towards_viewer = right.cross(Vec3::Y);
    for (layer, (middle, radii, of_face)) in DISCS.iter().enumerate() {
        let hub = centre + (right * middle.x + Vec3::Y * middle.y + towards_viewer * (layer as f32 * LAYER_STEP)) * half_size;
        let color = if *of_face { color } else { behind };
        let first = mesh.vertex_with_material(hub, color, MATERIAL_GLOW, PLAIN_UV);
        for segment in 0..SEGMENTS {
            let angle = segment as f32 / SEGMENTS as f32 * TAU;
            let rim = right * (angle.cos() * radii.x) + Vec3::Y * (angle.sin() * radii.y);
            mesh.vertex_with_material(hub + rim * half_size, color, MATERIAL_GLOW, PLAIN_UV);
        }
        for segment in 0..SEGMENTS {
            mesh.indices.extend_from_slice(&[first, first + 1 + segment, first + 1 + (segment + 1) % SEGMENTS]);
        }
    }
}
