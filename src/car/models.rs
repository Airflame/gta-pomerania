//! Models of the cars (in local space: +x forward, y up, z right, wheels at y = 0) and their
//! lights: headlight beams, tail-light glow on the road and underglow.

use crate::render::{GpuMesh, MeshBuilder, Renderer, MAT_ADD, MAT_ADD_TINT};
use crate::vehicle::{Kind, GLASS, TRIM, TYRE};
use macroquad::math::Vec3;

/// Body of a car (painted with the per-draw tint).
pub fn build_model(kind: Kind, r: &Renderer) -> GpuMesh {
    let s = kind.spec();
    let (l, w) = (s.length, s.width);
    let (hl, hw) = (l * 0.5, w * 0.5);
    let mut mb = MeshBuilder::new();
    let white = [235, 235, 235];
    let wheel_r = if kind == Kind::Bus { 0.5 } else { 0.33 };
    match kind {
        Kind::Bus => {
            mb.cuboid(Vec3::new(-hl, 0.35, -hw), Vec3::new(hl, 1.3, hw), white, true);
            mb.cuboid(Vec3::new(-hl + 0.1, 1.3, -hw + 0.02), Vec3::new(hl - 0.05, 2.45, hw - 0.02), GLASS, false);
            mb.cuboid(Vec3::new(-hl, 2.45, -hw), Vec3::new(hl, 3.05, hw), white, true);
            // pillars between windows
            let mut x = -hl + 1.2;
            while x < hl - 0.8 {
                mb.cuboid(Vec3::new(x, 1.3, -hw), Vec3::new(x + 0.15, 2.45, hw), white, true);
                x += 1.6;
            }
            mb.glow_box(Vec3::new(hl - 0.2, 2.5, -hw + 0.3), Vec3::new(hl + 0.03, 2.9, hw - 0.3), [255, 150, 60]);
        }
        Kind::Van => {
            mb.cuboid(Vec3::new(-hl, 0.35, -hw), Vec3::new(hl - 1.0, 2.35, hw), white, true);
            mb.cuboid(Vec3::new(hl - 1.0, 0.35, -hw), Vec3::new(hl, 1.15, hw), white, true);
            // sloped windscreen approximated with a glass block + roof lip
            mb.cuboid(Vec3::new(hl - 1.0, 1.15, -hw + 0.05), Vec3::new(hl - 0.35, 2.2, hw - 0.05), GLASS, false);
            mb.cuboid(Vec3::new(hl - 1.6, 1.3, -hw - 0.01), Vec3::new(hl - 1.0, 1.95, hw + 0.01), GLASS, false);
        }
        _ => {
            let (cab_back, cab_front, cab_top) = match kind {
                Kind::Hatchback => (-hl + 0.25, hl - 1.35, 1.48),
                Kind::Sedan => (-hl + 1.0, hl - 1.45, 1.45),
                _ => (-hl + 0.2, hl - 1.45, 1.5),
            };
            mb.cuboid(Vec3::new(-hl, 0.32, -hw), Vec3::new(hl, 0.95, hw), white, true);
            mb.cuboid(Vec3::new(cab_back, 0.95, -hw + 0.12), Vec3::new(cab_front, cab_top - 0.06, hw - 0.12), GLASS, false);
            mb.cuboid(Vec3::new(cab_back + 0.05, cab_top - 0.08, -hw + 0.14), Vec3::new(cab_front - 0.05, cab_top, hw - 0.14), white, true);
            // bumpers
            mb.cuboid(Vec3::new(hl - 0.05, 0.3, -hw + 0.05), Vec3::new(hl + 0.05, 0.5, hw - 0.05), TRIM, false);
            mb.cuboid(Vec3::new(-hl - 0.05, 0.3, -hw + 0.05), Vec3::new(-hl + 0.05, 0.5, hw - 0.05), TRIM, false);
        }
    }
    // lights
    let ly = if kind == Kind::Bus { 0.7 } else { 0.72 };
    for side in [-1.0f32, 1.0] {
        let z0 = side * (hw - 0.35);
        mb.glow_box(Vec3::new(hl - 0.02, ly, z0 - 0.18), Vec3::new(hl + 0.05, ly + 0.14, z0 + 0.18), [255, 248, 220]);
        mb.glow_box(Vec3::new(-hl - 0.05, ly, z0 - 0.2), Vec3::new(-hl + 0.02, ly + 0.14, z0 + 0.2), [255, 30, 70]);
    }
    // wheels
    let wx = s.wheelbase * 0.5;
    for x in [-wx, wx] {
        for side in [-1.0f32, 1.0] {
            let z = side * (hw - 0.12);
            mb.cuboid(Vec3::new(x - wheel_r, 0.0, z - 0.13), Vec3::new(x + wheel_r, wheel_r * 2.0, z + 0.13), TYRE, false);
        }
    }
    r.upload(&mb).unwrap()
}

/// Additive light around a vehicle: headlight beams, tail-light glow on the road and
/// underglow (the underglow is multiplied by the per-draw tint, black = off).
pub fn build_glow(kind: Kind, r: &Renderer) -> GpuMesh {
    let s = kind.spec();
    let (hl, hw) = (s.length * 0.5, s.width * 0.5);
    let mut mb = MeshBuilder::new();
    let y = 0.07;
    // headlight beams
    let reach = 16.0;
    // two quads per beam: bright along the middle, fading to the sides and the far end
    let (warm, dim, k) = ([96, 84, 64], [26, 22, 18], [0, 0, 0]);
    let (near_w, far_w) = (hw - 0.2, hw + 3.5);
    mb.quad_m([Vec3::new(hl, y, -near_w), Vec3::new(hl, y, 0.0), Vec3::new(hl + reach, y, 0.0), Vec3::new(hl + reach, y, -far_w)], [dim, warm, k, k], MAT_ADD);
    mb.quad_m([Vec3::new(hl, y, 0.0), Vec3::new(hl, y, near_w), Vec3::new(hl + reach, y, far_w), Vec3::new(hl + reach, y, 0.0)], [warm, dim, k, k], MAT_ADD);
    for side in [-1.0f32, 1.0] {
        let z = side * (hw - 0.35);
        mb.glow_fan(Vec3::new(hl + 0.1, 0.79, z), Vec3::Z * 0.35, Vec3::Y * 0.25, [90, 84, 70], MAT_ADD);
        mb.glow_fan(Vec3::new(-hl - 0.08, 0.79, z), Vec3::Z * 0.32, Vec3::Y * 0.22, [90, 6, 22], MAT_ADD);
    }
    mb.glow_fan(Vec3::new(-hl - 0.6, y, 0.0), Vec3::X * 2.0, Vec3::Z * (hw + 0.4), [90, 8, 24], MAT_ADD);
    // underglow
    mb.glow_fan(Vec3::new(0.0, y, 0.0), Vec3::X * (hl + 1.4), Vec3::Z * (hw + 1.3), [200, 200, 200], MAT_ADD_TINT);
    r.upload(&mb).unwrap()
}
