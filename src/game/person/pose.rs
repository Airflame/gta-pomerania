//! The skeleton of a person and its pose: where each part of the body is at a moment of the
//! gait. The legs and arms swing, the knees and elbows bend, the hips turn to the way of
//! walking and the torso partly with them, the body sinks so that the lower foot stays on the
//! ground, and the head faces ahead, tilted the way the person looks.
//!
//! In the model's frame x is forward, y up and z to the right; the soles are at y = 0.

use super::Gait;
use macroquad::prelude::*;
use std::f32::consts::PI;

// The skeleton, m: heights above the soles when standing straight.
/// The hip joints: this high, this far either side of the middle.
pub(super) const HIP_HEIGHT: f32 = 0.92;
pub(super) const HIP_HALF_SPAN: f32 = 0.09;
/// The waist, where the torso leans and turns.
pub(super) const WAIST_HEIGHT: f32 = 0.98;
/// The shoulder joints, this high above the waist and this far either side of the middle; the
/// base of the neck, where the head turns and nods, this high above the waist.
pub(super) const SHOULDER_ABOVE_WAIST: f32 = 0.46;
pub(super) const SHOULDER_HALF_SPAN: f32 = 0.205;
pub(super) const NECK_ABOVE_WAIST: f32 = 0.5;
/// Hip to knee, knee to ankle, the ankle above the sole, shoulder to elbow.
pub(super) const THIGH_LENGTH: f32 = 0.42;
pub(super) const SHIN_LENGTH: f32 = 0.4;
pub(super) const ANKLE_HEIGHT: f32 = 0.1;
pub(super) const UPPER_ARM_LENGTH: f32 = 0.28;

/// The left side of the body (-z) first, then the right (+z).
pub(super) const SIDES: [f32; 2] = [-1.0, 1.0];
/// A knee bends most this far (rad) into the cycle of its leg before the leg is straight down
/// on its way forward (just after the foot leaves the ground).
const KNEE_PEAK_PHASE: f32 = -0.6;
/// The torso turns this share of the way the hips do.
const TORSO_FOLLOW: f32 = 0.45;
/// The hips turn with the legs by this share of the torso's twist.
const HIP_TWIST_SHARE: f32 = 0.5;
/// The arms hang this far out from the body, rad.
const ARM_SPREAD: f32 = 0.08;
/// Standing, the chest rises and falls this much with each breath, m, and the arms sway this
/// far, rad.
const BREATH_DEPTH: f32 = 0.006;
const BREATH_SWAY: f32 = 0.02;
/// The head nods with this share of the look up or down, up to this far, rad.
const HEAD_FOLLOW: f32 = 0.6;
const MAX_HEAD_PITCH: f32 = 0.5;

/// Where each part of the body is: model transforms with the origin at the part's joint.
/// The pairs are left, then right.
pub struct Pose {
    pub pelvis: Mat4,
    pub torso: Mat4,
    /// the head and the hair on it
    pub head: Mat4,
    pub upper_arms: [Mat4; 2],
    pub forearms: [Mat4; 2],
    pub thighs: [Mat4; 2],
    pub shins: [Mat4; 2],
}

/// How far up the sole of a foot is from standing, with the thigh swung forward by `thigh` and the knee
/// bent by `knee` (rad).
pub(super) fn foot_lift(thigh: f32, knee: f32) -> f32 {
    THIGH_LENGTH * (1.0 - thigh.cos()) + (SHIN_LENGTH + ANKLE_HEIGHT) * (1.0 - (thigh - knee).cos())
}

impl Pose {
    /// The pose of a person standing on `root` (the point between the soles, turned the way
    /// they face) in this moment of the `gait`, looking `look_pitch` down (rad; negative: up).
    pub fn new(root: Mat4, gait: &Gait, look_pitch: f32) -> Pose {
        let stride = gait.stride();
        let swing = gait.phase.sin();
        // the left leg swings forward as the phase reaches a quarter turn, the right half a
        // cycle later; each knee bends most just after its foot has left the ground
        let leg_phases = [gait.phase, gait.phase + PI];
        let thighs = SIDES.map(|side| -side * stride.leg_swing * swing);
        let knees = leg_phases.map(|phase| stride.knee_bend + stride.knee_swing * (phase - KNEE_PEAK_PHASE).cos().max(0.0));
        // the body sinks so that the lower foot is on the ground
        let sink = foot_lift(thighs[0], knees[0]).min(foot_lift(thighs[1], knees[1]));
        let breath = gait.breath_angle().sin() * (1.0 - gait.motion);
        let body = root * Mat4::from_translation(Vec3::new(0.0, -sink, 0.0));

        let hip_turn = gait.hip_turn + stride.twist * HIP_TWIST_SHARE * swing;
        let pelvis = body * Mat4::from_translation(Vec3::new(0.0, HIP_HEIGHT, 0.0)) * Mat4::from_rotation_y(-hip_turn);
        let thigh_transforms = [0, 1].map(|side| pelvis * Mat4::from_translation(Vec3::new(0.0, 0.0, SIDES[side] * HIP_HALF_SPAN)) * Mat4::from_rotation_z(thighs[side]));
        let shins = [0, 1].map(|side| thigh_transforms[side] * Mat4::from_translation(Vec3::new(0.0, -THIGH_LENGTH, 0.0)) * Mat4::from_rotation_z(-knees[side]));

        // the shoulders turn against the hips, with the arms
        let torso_turn = gait.hip_turn * TORSO_FOLLOW - stride.twist * swing;
        let torso = body * Mat4::from_translation(Vec3::new(0.0, WAIST_HEIGHT + breath * BREATH_DEPTH, 0.0)) * Mat4::from_rotation_y(-torso_turn) * Mat4::from_rotation_z(-stride.lean);
        // the head undoes the torso's lean and turn, and nods with the look
        let nod = (look_pitch * HEAD_FOLLOW).clamp(-MAX_HEAD_PITCH, MAX_HEAD_PITCH);
        let head = torso * Mat4::from_translation(Vec3::new(0.0, NECK_ABOVE_WAIST, 0.0)) * Mat4::from_rotation_z(stride.lean) * Mat4::from_rotation_y(torso_turn) * Mat4::from_rotation_z(-nod);
        // each arm swings with the opposite leg; the elbow bends more as it comes forward
        let arm_swings = SIDES.map(|side| side * stride.arm_swing * swing + BREATH_SWAY * breath);
        let upper_arms = [0, 1].map(|side| {
            let shoulder = Vec3::new(0.0, SHOULDER_ABOVE_WAIST, SIDES[side] * SHOULDER_HALF_SPAN);
            torso * Mat4::from_translation(shoulder) * Mat4::from_rotation_x(-SIDES[side] * ARM_SPREAD) * Mat4::from_rotation_z(arm_swings[side])
        });
        let forearms = [0, 1].map(|side| {
            let elbow = stride.elbow_bend + stride.elbow_swing * SIDES[side] * swing;
            upper_arms[side] * Mat4::from_translation(Vec3::new(0.0, -UPPER_ARM_LENGTH, 0.0)) * Mat4::from_rotation_z(elbow)
        });
        Pose { pelvis, torso, head, upper_arms, forearms, thighs: thigh_transforms, shins }
    }
}
