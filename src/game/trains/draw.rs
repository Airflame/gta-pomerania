//! Drawing the trains near the player (bodies and lamps with the scene, window light and halos in
//! the additive pass) and the level crossings' barriers and flashing lights.

use super::TrainSystem;
use crate::render::{GpuMesh, MeshBuilder, Renderer, MATERIAL_ADDITIVE};
use crate::scenery::stations::{crossing_posts, ARM_PIVOT_HEIGHT, LIGHT_HEIGHT, LIGHT_SPREAD};
use crate::terrain;
use crate::world::World;
use macroquad::prelude::*;

/// The barrier's arm: this thick (half), in stripes of red and white.
const ARM_HALF_THICKNESS: f32 = 0.05;
const ARM_STRIPES: usize = 7;
const ARM_RED: [u8; 3] = [220, 30, 40];
const ARM_WHITE: [u8; 3] = [240, 240, 244];
/// A warning light: half its size, its colour and its halo's radius and colour.
const LAMP_HALF_SIZE: f32 = 0.09;
const LAMP_RED: [u8; 3] = [255, 30, 30];
const LAMP_HALO_RADIUS: f32 = 1.2;
const LAMP_HALO: [u8; 3] = [150, 10, 10];
/// The lights stand this far in front of the post, m; they take turns this often, 1/s.
const LAMP_FORWARD: f32 = 0.22;
const FLASH_RATE: f64 = 1.0;
/// The arm stands this far in front of the post and pivots this far from its middle, m.
const ARM_FORWARD: f32 = 0.35;

/// The moving parts of a level crossing, in unit sizes: the arm (1 m long along +x from its
/// pivot), a warning light and its halo (at the origin, facing +x).
pub struct CrossingParts {
    arm: GpuMesh,
    lamp: GpuMesh,
    halo: GpuMesh,
}

impl CrossingParts {
    pub fn new(renderer: &Renderer) -> CrossingParts {
        let mut arm = MeshBuilder::new();
        for stripe in 0..ARM_STRIPES {
            let (from, to) = (stripe as f32 / ARM_STRIPES as f32, (stripe + 1) as f32 / ARM_STRIPES as f32);
            let color = if stripe % 2 == 0 { ARM_RED } else { ARM_WHITE };
            arm.cuboid(Vec3::new(from, -ARM_HALF_THICKNESS, -ARM_HALF_THICKNESS), Vec3::new(to, ARM_HALF_THICKNESS, ARM_HALF_THICKNESS), color, false);
        }
        let mut lamp = MeshBuilder::new();
        lamp.glow_box(Vec3::splat(-LAMP_HALF_SIZE), Vec3::splat(LAMP_HALF_SIZE), LAMP_RED);
        let mut halo = MeshBuilder::new();
        halo.glow_fan(Vec3::X * LAMP_HALF_SIZE, Vec3::Z * LAMP_HALO_RADIUS, Vec3::Y * LAMP_HALO_RADIUS, LAMP_HALO, MATERIAL_ADDITIVE);
        CrossingParts { arm: renderer.upload(&arm).unwrap(), lamp: renderer.upload(&lamp).unwrap(), halo: renderer.upload(&halo).unwrap() }
    }
}

/// The rotation turning +x to `direction` (in plan) and +z to its right.
fn facing(direction: Vec2) -> Quat {
    Quat::from_rotation_y(-direction.y.atan2(direction.x))
}

impl TrainSystem {
    /// The trains' bodies and lamps, and the crossings' barriers and lit lights, in the opaque
    /// pass (within `range` of `camera`).
    pub fn draw_opaque(&self, renderer: &Renderer, world: &World, camera: Vec2, range: f32) {
        for (_, poses) in &self.poses {
            let last = poses.len() - 1;
            for (car, pose) in poses.iter().enumerate() {
                if pose.position.distance(camera) > range {
                    continue;
                }
                let kind = pose.kind.index();
                renderer.draw(&self.models.bodies[kind], pose.transform(), [1.0; 3]);
                if car == 0
                    && let Some(lamps) = &self.models.head_lamps[kind]
                {
                    renderer.draw(&lamps.lamps, pose.end_transform(true), [1.0; 3]);
                }
                if car == last
                    && let Some(lamps) = &self.models.tail_lamps[kind]
                {
                    renderer.draw(&lamps.lamps, pose.end_transform(false), [1.0; 3]);
                }
            }
        }
        self.draw_crossings(renderer, world, camera, range, false);
    }

    /// The trains' window light and lamp halos, and the crossings' light, in the additive pass.
    pub fn draw_glow(&self, renderer: &Renderer, world: &World, camera: Vec2, range: f32) {
        for (_, poses) in &self.poses {
            let last = poses.len() - 1;
            for (car, pose) in poses.iter().enumerate() {
                if pose.position.distance(camera) > range {
                    continue;
                }
                let kind = pose.kind.index();
                if let Some(windows) = &self.models.windows[kind] {
                    renderer.draw(windows, pose.transform(), [1.0; 3]);
                }
                if car == 0
                    && let Some(lamps) = &self.models.head_lamps[kind]
                {
                    renderer.draw(&lamps.halos, pose.end_transform(true), [1.0; 3]);
                }
                if car == last
                    && let Some(lamps) = &self.models.tail_lamps[kind]
                {
                    renderer.draw(&lamps.halos, pose.end_transform(false), [1.0; 3]);
                }
            }
        }
        self.draw_crossings(renderer, world, camera, range, true);
    }

    /// The barriers (opaque pass) and the flashing lights (both passes) of the crossings in
    /// range.
    fn draw_crossings(&self, renderer: &Renderer, world: &World, camera: Vec2, range: f32, glow: bool) {
        let flash_left = (get_time() * FLASH_RATE).fract() < 0.5;
        for (index, crossing) in world.railway.scenery.crossings.iter().enumerate() {
            if crossing.position.distance(camera) > range {
                continue;
            }
            let flashing = self.flashing(index);
            if glow && !flashing {
                continue;
            }
            for post in crossing_posts(crossing) {
                let ground = terrain::height(post.foot);
                let across = Vec2::new(-post.facing.y, post.facing.x);
                if flashing {
                    let side = if flash_left { -LIGHT_SPREAD } else { LIGHT_SPREAD };
                    let lamp = post.foot + post.facing * LAMP_FORWARD + across * side;
                    let transform = Mat4::from_rotation_translation(facing(post.facing), Vec3::new(lamp.x, ground + LIGHT_HEIGHT, lamp.y));
                    renderer.draw(if glow { &self.crossing_parts.halo } else { &self.crossing_parts.lamp }, transform, [1.0; 3]);
                }
                if glow {
                    continue;
                }
                // the arm: raised straight up, lowered across the road
                let down = self.barriers[index];
                let raise = (1.0 - down) * std::f32::consts::FRAC_PI_2;
                let pivot = post.foot + post.facing * ARM_FORWARD;
                let rotation = facing(post.arm_direction) * Quat::from_rotation_z(raise);
                let transform = Mat4::from_scale_rotation_translation(Vec3::new(post.arm_length, 1.0, 1.0), rotation, Vec3::new(pivot.x, ground + ARM_PIVOT_HEIGHT, pivot.y));
                renderer.draw(&self.crossing_parts.arm, transform, [1.0; 3]);
            }
        }
    }
}
