//! A person: how they look (the colours of their clothes, skin and hair), how they move (the
//! gait, blending a walk, a jog and a sprint by speed, and swimming), and the jointed model drawn
//! from it. The player on foot is one, the assistants in the stores and the pedestrians are others.
//!
//! - `pose`: the skeleton, and where each part of the body is for a moment of the gait
//! - `swimming`: the joints of a swimmer, treading water or swimming the crawl
//! - `model`: the meshes of the parts, and drawing them in a pose
//! - `crowd`: whole walking people in one mesh each, for those further away

mod crowd;
mod model;
mod pose;
mod swimming;
#[cfg(test)]
mod tests;

pub use crowd::CrowdModel;
pub use model::PersonModel;
pub use pose::{Pose, HIP_HEIGHT};

use macroquad::prelude::*;
use std::f32::consts::{FRAC_PI_2, PI, TAU};

/// The colours of a person, as tints of the parts' white (shares 0..1, red, green, blue).
#[derive(Clone, Copy)]
pub struct Look {
    pub shirt: [f32; 3],
    pub trousers: [f32; 3],
    pub skin: [f32; 3],
    pub hair: [f32; 3],
}

/// The player: a hot pink shirt, jeans, brown hair.
pub const PLAYER_LOOK: Look = Look { shirt: [1.0, 0.35, 0.62], trousers: [0.2, 0.27, 0.45], skin: [0.96, 0.79, 0.68], hair: [0.26, 0.17, 0.13] };

/// How a person moves at one speed. Between the speeds of `STRIDES` the values blend.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Stride {
    /// the speed this stride is made for, m/s
    pub speed: f32,
    /// the distance one cycle (two steps) covers, m
    pub cycle_length: f32,
    /// the legs swing this far forward and back, rad; the knees bend this much all the time,
    /// and up to this much more as the leg comes forward
    pub leg_swing: f32,
    pub knee_bend: f32,
    pub knee_swing: f32,
    /// the arms swing this far forward and back, rad; the elbows bend this much, and this much
    /// more and less as the arm swings forward and back
    pub arm_swing: f32,
    pub elbow_bend: f32,
    pub elbow_swing: f32,
    /// the torso leans forward this far, rad, and turns with the swing of the arms this far
    pub lean: f32,
    pub twist: f32,
}

impl Stride {
    /// The stride `share` (0..1) of the way from `self` to `other`.
    fn blend(self, other: Stride, share: f32) -> Stride {
        let mix = |from: f32, to: f32| from + (to - from) * share;
        Stride {
            speed: mix(self.speed, other.speed),
            cycle_length: mix(self.cycle_length, other.cycle_length),
            leg_swing: mix(self.leg_swing, other.leg_swing),
            knee_bend: mix(self.knee_bend, other.knee_bend),
            knee_swing: mix(self.knee_swing, other.knee_swing),
            arm_swing: mix(self.arm_swing, other.arm_swing),
            elbow_bend: mix(self.elbow_bend, other.elbow_bend),
            elbow_swing: mix(self.elbow_swing, other.elbow_swing),
            lean: mix(self.lean, other.lean),
            twist: mix(self.twist, other.twist),
        }
    }

    /// The stride at this speed (m/s): a blend of the two `STRIDES` around it, and the slowest
    /// or the fastest beyond them.
    fn at(speed: f32) -> Stride {
        let upper = STRIDES.iter().position(|stride| stride.speed >= speed).unwrap_or(STRIDES.len() - 1).max(1);
        let (slower, faster) = (STRIDES[upper - 1], STRIDES[upper]);
        slower.blend(faster, ((speed - slower.speed) / (faster.speed - slower.speed)).clamp(0.0, 1.0))
    }
}

/// Standing still: the arms hang with the elbows a little bent.
const STANDING: Stride = Stride { speed: 0.0, cycle_length: 1.0, leg_swing: 0.0, knee_bend: 0.0, knee_swing: 0.0, arm_swing: 0.0, elbow_bend: 0.12, elbow_swing: 0.0, lean: 0.0, twist: 0.0 };
/// A walk, a jog (the player's pace) and a sprint, slowest first.
const STRIDES: [Stride; 3] = [
    Stride { speed: 1.4, cycle_length: 1.5, leg_swing: 0.42, knee_bend: 0.05, knee_swing: 0.6, arm_swing: 0.35, elbow_bend: 0.2, elbow_swing: 0.15, lean: 0.03, twist: 0.06 },
    Stride { speed: 4.2, cycle_length: 2.6, leg_swing: 0.58, knee_bend: 0.2, knee_swing: 1.0, arm_swing: 0.55, elbow_bend: 1.25, elbow_swing: 0.25, lean: 0.1, twist: 0.12 },
    Stride { speed: 8.0, cycle_length: 3.8, leg_swing: 0.8, knee_bend: 0.3, knee_swing: 1.75, arm_swing: 0.9, elbow_bend: 1.45, elbow_swing: 0.35, lean: 0.22, twist: 0.15 },
];

/// Slower than this (m/s), a person stands.
const MOVING_SPEED: f32 = 0.1;
/// Walking this far (rad) past straight sideways counts as walking backwards: the hips turn the
/// other way and the stride runs in reverse.
const BACKWARDS_MARGIN: f32 = 0.1;
/// How fast (1/s) the swing of the limbs eases in and out, the pace follows the speed and the
/// hips turn to the way of walking.
const MOTION_RATE: f32 = 7.0;
const PACE_RATE: f32 = 5.0;
const HIP_TURN_RATE: f32 = 10.0;
/// One breath when standing takes this long, s.
const BREATH_PERIOD: f32 = 4.0;
/// One cycle of the crawl (a stroke of each arm) carries a swimmer this far, m; treading water,
/// the limbs scull through a cycle this long, s.
const STROKE_LENGTH: f32 = 2.2;
const TREADING_PERIOD: f32 = 1.8;
/// How fast (1/s) the body changes between walking and swimming.
const SWIM_RATE: f32 = 4.0;
/// Swimming the crawl, the body lies this far forward from upright, rad (the legs a little
/// lower than the head).
const CRAWL_PITCH: f32 = 1.4;

/// The walking cycle of a person, advanced each frame by how they move.
#[derive(Clone)]
pub struct Gait {
    /// where in the cycle the legs are, rad (the left leg is furthest forward at a quarter turn)
    pub phase: f32,
    /// the speed the stride is made for, following the walking speed, m/s
    pub pace: f32,
    /// how much the limbs swing: 0 standing, 1 on the move
    pub motion: f32,
    /// how far the hips are turned towards the way of walking, rad (+ to the right)
    pub hip_turn: f32,
    /// where in a breath they are, s
    pub breath: f32,
    /// how far the body has changed from walking to swimming: 0 walking, 1 swimming
    pub swim: f32,
    /// where in the cycle of the strokes (or of treading water) the limbs are, rad (the left arm
    /// reaches furthest ahead at 0)
    pub stroke: f32,
}

impl Gait {
    pub fn new() -> Gait {
        Gait { phase: 0.0, pace: STRIDES[0].speed, motion: 0.0, hip_turn: 0.0, breath: 0.0, swim: 0.0, stroke: 0.0 }
    }

    /// One step `dt` seconds long, walking at `velocity`: in the body's own frame, x forward and
    /// y to the right, m/s.
    pub fn advance(&mut self, velocity: Vec2, dt: f32) {
        let speed = velocity.length();
        let moving = speed > MOVING_SPEED;
        // the hips turn to the way of walking; backwards, they turn to the opposite way and the
        // stride runs in reverse
        let (hip_turn, direction) = if moving {
            let angle = velocity.y.atan2(velocity.x);
            if angle.abs() > FRAC_PI_2 + BACKWARDS_MARGIN { (angle - PI.copysign(angle), -1.0) } else { (angle, 1.0) }
        } else {
            (0.0, 1.0)
        };
        self.hip_turn += (hip_turn - self.hip_turn) * (HIP_TURN_RATE * dt).min(1.0);
        if moving {
            self.pace += (speed - self.pace) * (PACE_RATE * dt).min(1.0);
        }
        self.motion += ((moving as i32 as f32) - self.motion) * (MOTION_RATE * dt).min(1.0);
        self.phase = (self.phase + direction * speed * dt / Stride::at(self.pace).cycle_length * TAU).rem_euclid(TAU);
        self.breath = (self.breath + dt).rem_euclid(BREATH_PERIOD);
        // the strokes keep time with the distance swum, treading water with the clock
        let strokes_per_second = speed / STROKE_LENGTH + (1.0 - self.motion) / TREADING_PERIOD;
        self.stroke = (self.stroke + strokes_per_second * dt * TAU).rem_euclid(TAU);
    }

    /// Eases the body towards swimming (or back to walking) over `dt` seconds.
    pub fn ease_swimming(&mut self, swimming: bool, dt: f32) {
        self.swim += ((swimming as i32 as f32) - self.swim) * (SWIM_RATE * dt).min(1.0);
    }

    /// How far the body leans forward from upright about the hips, rad: lying in the water when
    /// swimming the crawl, upright when walking or treading water.
    pub fn body_pitch(&self) -> f32 {
        self.swim * self.motion * CRAWL_PITCH
    }

    /// The stride now: the one of the pace, eased from standing by the motion.
    fn stride(&self) -> Stride {
        STANDING.blend(Stride::at(self.pace), self.motion)
    }

    /// Where in a breath they are, rad.
    fn breath_angle(&self) -> f32 {
        self.breath / BREATH_PERIOD * TAU
    }
}
