//! The meshes of a person's parts and drawing them in a pose. Each part is built around its own
//! joint (see `pose`) out of tapered octagonal sections, tinted white so that one draw colours it
//! with the clothes, the skin or the hair of a `Look`; small details (eyes, belt, shoes) keep a
//! colour of their own. The left and right limbs share a mesh, being symmetric.

use super::pose::{ANKLE_HEIGHT, SHIN_LENGTH, THIGH_LENGTH, UPPER_ARM_LENGTH};
use super::{Look, Pose};
use crate::render::{GpuMesh, MeshBuilder, Renderer};
use crate::vehicle::PAINTABLE;
use macroquad::prelude::*;

/// The sections are octagons.
const SECTION_SIDES: usize = 8;

/// A tapered section of a part: the centre and the x and z radii of its bottom, then of its top
/// (m, around the part's joint).
pub(super) type Section = ([f32; 3], [f32; 2], [f32; 3], [f32; 2]);
/// A box of a part: two opposite corners (m, around the part's joint).
type Block = ([f32; 3], [f32; 3]);

pub(super) const BELT: [u8; 3] = [40, 32, 30];
const BUCKLE: [u8; 3] = [190, 180, 150];
const EYES: [u8; 3] = [30, 26, 36];
const MOUTH: [u8; 3] = [150, 80, 80];
const SOLE: [u8; 3] = [45, 42, 50];
pub(super) const SHOE: [u8; 3] = [228, 228, 235];
const SHOE_STRIPE: [u8; 3] = [255, 70, 160];

/// The pelvis, around the middle of the hips: the trousers' seat, then the belt (over the hem of
/// the shirt) and its buckle.
pub(super) const PELVIS: [Section; 1] = [([0.0, -0.09, 0.0], [0.1, 0.155], [0.0, 0.065, 0.0], [0.1, 0.146])];
pub(super) const BELT_SECTION: Section = ([0.0, 0.035, 0.0], [0.104, 0.15], [0.0, 0.065, 0.0], [0.104, 0.15]);
const BUCKLE_BLOCK: Block = ([0.1, 0.04, -0.018], [0.11, 0.06, 0.018]);

/// The torso, from the waist: the belly, the chest, the slope of the shoulders to the neck.
pub(super) const TORSO: [Section; 3] = [
    ([0.0, 0.0, 0.0], [0.1, 0.145], [0.0, 0.2, 0.0], [0.11, 0.16]),
    ([0.0, 0.2, 0.0], [0.11, 0.16], [0.0, 0.4, 0.0], [0.12, 0.175]),
    ([0.0, 0.4, 0.0], [0.12, 0.175], [0.0, 0.5, 0.0], [0.085, 0.13]),
];

/// The head, from the base of the neck: the neck, the jaw, the cranium and the crown; then the
/// nose and the ears.
pub(super) const HEAD: [Section; 4] = [
    ([0.01, -0.05, 0.0], [0.05, 0.05], [0.015, 0.1, 0.0], [0.048, 0.048]),
    ([0.015, 0.06, 0.0], [0.075, 0.06], [0.02, 0.13, 0.0], [0.1, 0.08]),
    ([0.02, 0.13, 0.0], [0.1, 0.08], [0.015, 0.24, 0.0], [0.105, 0.085]),
    ([0.015, 0.24, 0.0], [0.105, 0.085], [0.005, 0.31, 0.0], [0.065, 0.055]),
];
const HEAD_BLOCKS: [Block; 3] = [
    ([0.105, 0.14, -0.013], [0.132, 0.18, 0.013]),
    ([-0.005, 0.14, -0.095], [0.03, 0.2, -0.08]),
    ([-0.005, 0.14, 0.08], [0.03, 0.2, 0.095]),
];
/// The eyes and the mouth.
const EYE_BLOCKS: [Block; 2] = [([0.108, 0.175, -0.045], [0.118, 0.192, -0.022]), ([0.108, 0.175, 0.022], [0.118, 0.192, 0.045])];
const MOUTH_BLOCK: Block = ([0.1, 0.105, -0.022], [0.109, 0.113, 0.022]);

/// The hair, around the same joint as the head: over the top, down the back; and the eyebrows.
pub(super) const HAIR: [Section; 2] = [
    ([0.015, 0.215, 0.0], [0.112, 0.092], [0.008, 0.325, 0.0], [0.07, 0.06]),
    ([-0.03, 0.1, 0.0], [0.085, 0.084], [-0.02, 0.23, 0.0], [0.1, 0.093]),
];
const EYEBROWS: [Block; 2] = [([0.11, 0.198, -0.05], [0.12, 0.207, -0.02]), ([0.11, 0.198, 0.02], [0.12, 0.207, 0.05])];

/// The upper arm, in its sleeve, from the shoulder: the sleeve down to the elbow, the round of
/// the shoulder.
pub(super) const UPPER_ARM: [Section; 2] = [
    ([0.0, -UPPER_ARM_LENGTH, 0.0], [0.046, 0.048], [0.0, 0.0, 0.0], [0.062, 0.066]),
    ([0.0, 0.0, 0.0], [0.062, 0.066], [0.0, 0.065, 0.0], [0.035, 0.04]),
];

/// The forearm, from the elbow, and the hand (flat, its palm to the side): the wrist, the
/// fingers.
pub(super) const FOREARM: [Section; 3] = [
    ([0.0, -0.24, 0.0], [0.033, 0.034], [0.0, 0.03, 0.0], [0.044, 0.045]),
    ([0.0, -0.31, 0.0], [0.038, 0.02], [0.0, -0.23, 0.0], [0.034, 0.024]),
    ([0.005, -0.35, 0.0], [0.024, 0.014], [0.0, -0.31, 0.0], [0.038, 0.02]),
];

/// The thigh, from the hip.
pub(super) const THIGH: [Section; 1] = [([0.0, -THIGH_LENGTH, 0.0], [0.06, 0.057], [0.0, 0.06, 0.0], [0.085, 0.08])];

/// The shin, from the knee, down into the shoe.
pub(super) const SHIN: [Section; 1] = [([0.0, -SHIN_LENGTH + 0.02, 0.0], [0.047, 0.045], [0.0, 0.02, 0.0], [0.06, 0.057])];
/// The shoe around the ankle: the sole, the upper and the toe cap, from the bottom of the sole
/// (`SOLE_BOTTOM`); and its stripes, one each side.
pub(super) const SOLE_BOTTOM: f32 = -SHIN_LENGTH - ANKLE_HEIGHT;
const SOLE_BLOCK: Block = ([-0.07, SOLE_BOTTOM, -0.052], [0.17, SOLE_BOTTOM + 0.025, 0.052]);
const SHOE_BLOCKS: [Block; 2] = [([-0.065, SOLE_BOTTOM + 0.025, -0.048], [0.11, SOLE_BOTTOM + 0.11, 0.048]), ([0.11, SOLE_BOTTOM + 0.025, -0.045], [0.165, SOLE_BOTTOM + 0.07, 0.045])];
const SHOE_STRIPES: [Block; 2] = [([0.0, SOLE_BOTTOM + 0.04, -0.05], [0.08, SOLE_BOTTOM + 0.06, -0.048]), ([0.0, SOLE_BOTTOM + 0.04, 0.048], [0.08, SOLE_BOTTOM + 0.06, 0.05])];

/// Adds tinted `sections`, then tinted `blocks`, then `details` in their own colours.
fn add_part(mesh: &mut MeshBuilder, sections: &[Section], blocks: &[Block], details: &[(Block, [u8; 3])]) {
    for (bottom, bottom_radii, top, top_radii) in sections {
        mesh.tapered_prism(Vec3::from(*bottom), Vec2::from(*bottom_radii), Vec3::from(*top), Vec2::from(*top_radii), SECTION_SIDES, PAINTABLE, true);
    }
    for (min, max) in blocks {
        mesh.cuboid(Vec3::from(*min), Vec3::from(*max), PAINTABLE, true);
    }
    for ((min, max), color) in details {
        mesh.cuboid(Vec3::from(*min), Vec3::from(*max), *color, false);
    }
}

/// One part's mesh, uploaded.
fn part(renderer: &Renderer, sections: &[Section], blocks: &[Block], details: &[(Block, [u8; 3])]) -> GpuMesh {
    let mut mesh = MeshBuilder::new();
    add_part(&mut mesh, sections, blocks, details);
    renderer.upload(&mesh).unwrap()
}

/// The meshes of the parts of a person, shared by everyone (a `Look` colours them).
pub struct PersonModel {
    pelvis: GpuMesh,
    torso: GpuMesh,
    head: GpuMesh,
    hair: GpuMesh,
    upper_arm: GpuMesh,
    forearm: GpuMesh,
    thigh: GpuMesh,
    shin: GpuMesh,
}

impl PersonModel {
    pub fn new(renderer: &Renderer) -> PersonModel {
        let pelvis = {
            let mut mesh = MeshBuilder::new();
            add_part(&mut mesh, &PELVIS, &[], &[(BUCKLE_BLOCK, BUCKLE)]);
            let (bottom, bottom_radii, top, top_radii) = BELT_SECTION;
            mesh.tapered_prism(Vec3::from(bottom), Vec2::from(bottom_radii), Vec3::from(top), Vec2::from(top_radii), SECTION_SIDES, BELT, false);
            renderer.upload(&mesh).unwrap()
        };
        let face = [(EYE_BLOCKS[0], EYES), (EYE_BLOCKS[1], EYES), (MOUTH_BLOCK, MOUTH)];
        let shoe = [(SOLE_BLOCK, SOLE), (SHOE_BLOCKS[0], SHOE), (SHOE_BLOCKS[1], SHOE), (SHOE_STRIPES[0], SHOE_STRIPE), (SHOE_STRIPES[1], SHOE_STRIPE)];
        PersonModel {
            pelvis,
            torso: part(renderer, &TORSO, &[], &[]),
            head: part(renderer, &HEAD, &HEAD_BLOCKS, &face),
            hair: part(renderer, &HAIR, &EYEBROWS, &[]),
            upper_arm: part(renderer, &UPPER_ARM, &[], &[]),
            forearm: part(renderer, &FOREARM, &[], &[]),
            thigh: part(renderer, &THIGH, &[], &[]),
            shin: part(renderer, &SHIN, &[], &shoe),
        }
    }

    /// Draws a person looking like `look` in `pose` (in the opaque pass).
    pub fn draw(&self, renderer: &Renderer, pose: &Pose, look: &Look) {
        renderer.draw(&self.pelvis, pose.pelvis, look.trousers);
        renderer.draw(&self.torso, pose.torso, look.shirt);
        renderer.draw(&self.head, pose.head, look.skin);
        renderer.draw(&self.hair, pose.head, look.hair);
        for side in 0..2 {
            renderer.draw(&self.thigh, pose.thighs[side], look.trousers);
            renderer.draw(&self.shin, pose.shins[side], look.trousers);
            renderer.draw(&self.upper_arm, pose.upper_arms[side], look.shirt);
            renderer.draw(&self.forearm, pose.forearms[side], look.skin);
        }
    }
}
