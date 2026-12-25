//! The skeleton of a person and its pose: where each part of the body is at a moment of the
//! gait. The legs and arms swing, the knees and elbows bend, the hips turn to the way of
//! walking and the torso partly with them, the body sinks so that the lower foot stays on the
//! ground, and the head faces ahead, tilted the way the person looks. In the water the joints
//! blend to a swimmer's (see `swimming`), and the body leans forward about the hips to lie in the
//! water.
//!
//! In the model's frame x is forward, y up and z to the right; the soles are at y = 0.

use super::Gait;
use macroquad::prelude::*;
use std::f32::consts::PI;

// The skeleton, m: heights above the soles when standing straight.
/// The hip joints: this high, this far either side of the middle.
pub const HIP_HEIGHT: f32 = 0.92;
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
pub(super) const ARM_SPREAD: f32 = 0.08;
/// Standing, the chest rises and falls this much with each breath, m, and the arms sway this
/// far, rad.
const BREATH_DEPTH: f32 = 0.006;
const BREATH_SWAY: f32 = 0.02;
/// The head nods with this share of the look up or down, up to this far, rad.
const HEAD_FOLLOW: f32 = 0.6;
const MAX_HEAD_PITCH: f32 = 0.5;

/// The angles of the joints (rad) and the shifts of the body (m) in one moment, before they are
/// put together into the transforms of the parts. The pairs are left, then right.
#[derive(Clone, Copy)]
pub(super) struct Joints {
    /// the body sinks this far (so that the lower foot is on the ground)
    pub sink: f32,
    /// the chest rises this far with a breath
    pub chest_rise: f32,
    /// the hips and the torso turn this far to the right (about the body's long axis)
    pub hip_turn: f32,
    pub torso_turn: f32,
    /// the torso leans forward this far; the head nods down this far
    pub lean: f32,
    pub nod: f32,
    /// the thighs swing forward this far; the knees bend this far
    pub thighs: [f32; 2],
    pub knees: [f32; 2],
    /// the arms are raised out to the side this far, swung forward this far, and the elbows bent
    /// this far
    pub arm_spread: f32,
    pub arm_swings: [f32; 2],
    pub elbows: [f32; 2],
}

impl Joints {
    /// A person walking (or standing) in this moment of the `gait`, looking `look_pitch` down.
    fn walking(gait: &Gait, look_pitch: f32) -> Joints {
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
        let hip_turn = gait.hip_turn + stride.twist * HIP_TWIST_SHARE * swing;
        // the shoulders turn against the hips, with the arms
        let torso_turn = gait.hip_turn * TORSO_FOLLOW - stride.twist * swing;
        // each arm swings with the opposite leg; the elbow bends more as it comes forward
        let arm_swings = SIDES.map(|side| side * stride.arm_swing * swing + BREATH_SWAY * breath);
        let elbows = SIDES.map(|side| stride.elbow_bend + stride.elbow_swing * side * swing);
        Joints {
            sink,
            chest_rise: breath * BREATH_DEPTH,
            hip_turn,
            torso_turn,
            lean: stride.lean,
            nod: head_nod(look_pitch),
            thighs,
            knees,
            arm_spread: ARM_SPREAD,
            arm_swings,
            elbows,
        }
    }

    /// A person sitting, their thighs level and their hands in their lap.
    fn sitting() -> Joints {
        /// from the hips standing to the hips on a seat, m
        const SEATED_SINK: f32 = 0.38;
        Joints {
            sink: SEATED_SINK,
            chest_rise: 0.0,
            hip_turn: 0.0,
            torso_turn: 0.0,
            lean: -0.08,
            nod: 0.0,
            thighs: [1.5; 2],
            knees: [1.45; 2],
            arm_spread: ARM_SPREAD,
            arm_swings: [0.45; 2],
            elbows: [0.75; 2],
        }
    }

    /// The joints `share` (0..1) of the way from `self` to `other`.
    pub(super) fn blend(self, other: Joints, share: f32) -> Joints {
        let mix = |from: f32, to: f32| from + (to - from) * share;
        let mix_pair = |from: [f32; 2], to: [f32; 2]| [mix(from[0], to[0]), mix(from[1], to[1])];
        Joints {
            sink: mix(self.sink, other.sink),
            chest_rise: mix(self.chest_rise, other.chest_rise),
            hip_turn: mix(self.hip_turn, other.hip_turn),
            torso_turn: mix(self.torso_turn, other.torso_turn),
            lean: mix(self.lean, other.lean),
            nod: mix(self.nod, other.nod),
            thighs: mix_pair(self.thighs, other.thighs),
            knees: mix_pair(self.knees, other.knees),
            arm_spread: mix(self.arm_spread, other.arm_spread),
            arm_swings: mix_pair(self.arm_swings, other.arm_swings),
            elbows: mix_pair(self.elbows, other.elbows),
        }
    }
}

/// How far the head nods down to look `look_pitch` down, rad.
pub(super) fn head_nod(look_pitch: f32) -> f32 {
    (look_pitch * HEAD_FOLLOW).clamp(-MAX_HEAD_PITCH, MAX_HEAD_PITCH)
}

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
        let walking = Joints::walking(gait, look_pitch);
        let joints = if gait.swim > 0.0 { walking.blend(Joints::swimming(gait, look_pitch), gait.swim) } else { walking };
        // a swimmer lies in the water, the body turned forward about the hips
        Pose::of_joints(root, joints, gait.body_pitch())
    }

    /// The pose of a person sitting on a seat over `root` (on the floor, turned the way they face).
    pub fn sitting(root: Mat4) -> Pose {
        Pose::of_joints(root, Joints::sitting(), 0.0)
    }

    /// The pose with these `joints`, the body turned `body_pitch` forward about the hips.
    fn of_joints(root: Mat4, joints: Joints, body_pitch: f32) -> Pose {
        let body = root * Mat4::from_translation(Vec3::new(0.0, -joints.sink, 0.0));
        let body = if body_pitch != 0.0 {
            let hips = Vec3::new(0.0, HIP_HEIGHT, 0.0);
            body * Mat4::from_translation(hips) * Mat4::from_rotation_z(-body_pitch) * Mat4::from_translation(-hips)
        } else {
            body
        };

        let pelvis = body * Mat4::from_translation(Vec3::new(0.0, HIP_HEIGHT, 0.0)) * Mat4::from_rotation_y(-joints.hip_turn);
        let thigh_transforms = [0, 1].map(|side| pelvis * Mat4::from_translation(Vec3::new(0.0, 0.0, SIDES[side] * HIP_HALF_SPAN)) * Mat4::from_rotation_z(joints.thighs[side]));
        let shins = [0, 1].map(|side| thigh_transforms[side] * Mat4::from_translation(Vec3::new(0.0, -THIGH_LENGTH, 0.0)) * Mat4::from_rotation_z(-joints.knees[side]));

        let torso_turn = joints.torso_turn;
        let torso = body * Mat4::from_translation(Vec3::new(0.0, WAIST_HEIGHT + joints.chest_rise, 0.0)) * Mat4::from_rotation_y(-torso_turn) * Mat4::from_rotation_z(-joints.lean);
        // the head undoes the torso's lean and turn, and nods with the look
        let head = torso * Mat4::from_translation(Vec3::new(0.0, NECK_ABOVE_WAIST, 0.0)) * Mat4::from_rotation_z(joints.lean) * Mat4::from_rotation_y(torso_turn) * Mat4::from_rotation_z(-joints.nod);
        let upper_arms = [0, 1].map(|side| {
            let shoulder = Vec3::new(0.0, SHOULDER_ABOVE_WAIST, SIDES[side] * SHOULDER_HALF_SPAN);
            torso * Mat4::from_translation(shoulder) * Mat4::from_rotation_x(-SIDES[side] * joints.arm_spread) * Mat4::from_rotation_z(joints.arm_swings[side])
        });
        let forearms = [0, 1].map(|side| upper_arms[side] * Mat4::from_translation(Vec3::new(0.0, -UPPER_ARM_LENGTH, 0.0)) * Mat4::from_rotation_z(joints.elbows[side]));
        Pose { pelvis, torso, head, upper_arms, forearms, thighs: thigh_transforms, shins }
    }
}
