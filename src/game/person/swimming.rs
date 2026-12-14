//! The joints of a swimmer. Still, they tread water upright: the arms out to the sides sculling
//! back and forth and the legs pedalling. On the move they swim the crawl, lying in the water (see
//! `Gait::body_pitch`): the arms turn over in turn, reaching ahead and pulling under the body, the
//! body rolls with them, the legs flutter and the head is lifted to look ahead.

use super::pose::{head_nod, Joints, ARM_SPREAD, SIDES};
use super::Gait;
use std::f32::consts::{FRAC_PI_2, PI};

// Treading water (rad): the arms out to the sides this far, sculling forward and back this far
// with the elbows bent this much; the thighs forward this far, pedalling this far, the knees
// bent this much and this much more and less.
const TREADING_ARM_SPREAD: f32 = 1.1;
const TREADING_SCULL: f32 = 0.35;
const TREADING_ELBOW_BEND: f32 = 0.5;
const TREADING_THIGH: f32 = 0.55;
const TREADING_PEDAL: f32 = 0.2;
const TREADING_KNEE_BEND: f32 = 1.1;
const TREADING_KNEE_PEDAL: f32 = 0.35;

// The crawl (rad): the elbows bent this much all the time and up to this much more as the arm
// comes back over the water; the body and the hips (this share of it) roll this far with the
// strokes; the legs kick this many times in a cycle, swinging this far with the knees bent up to
// this much; the head is lifted this far to look ahead.
const CRAWL_ELBOW_BEND: f32 = 0.25;
const CRAWL_RECOVERY_BEND: f32 = 1.2;
const CRAWL_ROLL: f32 = 0.55;
const CRAWL_HIP_ROLL_SHARE: f32 = 0.4;
const KICKS_PER_CYCLE: f32 = 3.0;
const KICK_SWING: f32 = 0.22;
const KICK_KNEE_BEND: f32 = 0.35;
const CRAWL_HEAD_LIFT: f32 = 0.7;

impl Joints {
    /// A swimmer in this moment of the `gait`: treading water when still, the crawl on the move
    /// (blended by `gait.motion`), looking `look_pitch` down.
    pub(super) fn swimming(gait: &Gait, look_pitch: f32) -> Joints {
        let stroke = gait.stroke;
        let treading = Joints {
            sink: 0.0,
            chest_rise: 0.0,
            hip_turn: 0.0,
            torso_turn: 0.0,
            lean: 0.0,
            nod: head_nod(look_pitch),
            thighs: SIDES.map(|side| TREADING_THIGH + TREADING_PEDAL * (stroke + side * FRAC_PI_2).sin()),
            knees: SIDES.map(|side| TREADING_KNEE_BEND + TREADING_KNEE_PEDAL * (stroke + side * FRAC_PI_2).cos()),
            arm_spread: TREADING_ARM_SPREAD,
            arm_swings: SIDES.map(|side| TREADING_SCULL * (stroke + side * FRAC_PI_2).sin()),
            elbows: [TREADING_ELBOW_BEND; 2],
        };
        // each arm turns over from reaching ahead (an arm angle of half a turn, along the body's
        // long axis, which lies forward) down under the body, back along the side and over the
        // water; the right half a cycle after the left
        let arm_angles = SIDES.map(|side| PI + (side + 1.0) * FRAC_PI_2 - stroke);
        let roll = CRAWL_ROLL * stroke.sin();
        let kick = stroke * KICKS_PER_CYCLE;
        let crawl = Joints {
            sink: 0.0,
            chest_rise: 0.0,
            hip_turn: roll * CRAWL_HIP_ROLL_SHARE,
            torso_turn: roll,
            lean: 0.0,
            nod: -CRAWL_HEAD_LIFT,
            thighs: SIDES.map(|side| side * KICK_SWING * kick.sin()),
            knees: SIDES.map(|side| KICK_KNEE_BEND * (side * kick.cos()).max(0.0)),
            arm_spread: ARM_SPREAD,
            arm_swings: arm_angles,
            elbows: arm_angles.map(|angle| CRAWL_ELBOW_BEND + CRAWL_RECOVERY_BEND * (-angle.sin()).max(0.0)),
        };
        treading.blend(crawl, gait.motion)
    }
}
