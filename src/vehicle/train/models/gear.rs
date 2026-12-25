//! What is under a car and on its roof: the bogies with their wheels, the underframe, the
//! pantograph, and the boxes of the air conditioning and the engine.

use super::super::consist::{CarKind, CarSpec};
use super::block;
use crate::render::MeshBuilder;
use macroquad::math::Vec3;

pub const RUNNING_GEAR: [u8; 3] = [42, 40, 44];
const WHEEL: [u8; 3] = [70, 66, 66];
const PANTOGRAPH: [u8; 3] = [60, 60, 66];
const ROOF_BOX: [u8; 3] = [150, 153, 162];
/// Heights above the rails, m: the wheels' size, the top of the bogie frames, the underframe.
const WHEEL_DIAMETER: f32 = 0.86;
const BOGIE_TOP: f32 = 0.88;
const UNDERFRAME: (f32, f32) = (0.8, 0.98);
/// The wheels stand this far either side of the middle (half the gauge): standard, narrow, m.
pub const STANDARD_WHEEL_SPREAD: f32 = 0.72;
pub const NARROW_WHEEL_SPREAD: f32 = 0.5;

/// The running gear: two bogies with their wheels and the underframe between them.
pub fn running_gear(mesh: &mut MeshBuilder, spec: CarSpec, wheel_spread: f32) {
    const BOGIE_HALF_LENGTH: f32 = 1.4;
    const AXLE_OFFSET: f32 = 0.9;
    const WHEEL_HALF_WIDTH: f32 = 0.07;
    for bogie in [-spec.bogie_offset, spec.bogie_offset] {
        block(mesh, Vec3::new(bogie - BOGIE_HALF_LENGTH, WHEEL_DIAMETER * 0.3, -wheel_spread - 0.15), Vec3::new(bogie + BOGIE_HALF_LENGTH, BOGIE_TOP, wheel_spread + 0.15), RUNNING_GEAR);
        for axle in [bogie - AXLE_OFFSET, bogie + AXLE_OFFSET] {
            for side in [-wheel_spread, wheel_spread] {
                let radius = WHEEL_DIAMETER * 0.5;
                block(mesh, Vec3::new(axle - radius, 0.0, side - WHEEL_HALF_WIDTH), Vec3::new(axle + radius, WHEEL_DIAMETER, side + WHEEL_HALF_WIDTH), WHEEL);
            }
        }
    }
    /// the underframe ends this far short of the car's ends, m
    const FRAME_INSET: f32 = 1.6;
    let half_length = spec.length * 0.5 - FRAME_INSET;
    let half_width = spec.width * 0.5 - 0.2;
    block(mesh, Vec3::new(-half_length, UNDERFRAME.0, -half_width), Vec3::new(half_length, UNDERFRAME.1, half_width), RUNNING_GEAR);
}

/// A pantograph on the roof, its foot `x` along the car.
fn pantograph(mesh: &mut MeshBuilder, spec: CarSpec, x: f32) {
    const FOOT_HALF_LENGTH: f32 = 0.9;
    const RISE: f32 = 1.1;
    const HEAD_HALF_WIDTH: f32 = 0.8;
    const BAR: f32 = 0.03;
    let roof = spec.height;
    block(mesh, Vec3::new(x - FOOT_HALF_LENGTH, roof, -0.5), Vec3::new(x + FOOT_HALF_LENGTH, roof + 0.12, 0.5), PANTOGRAPH);
    let knee = Vec3::new(x + FOOT_HALF_LENGTH * 0.8, roof + RISE * 0.55, 0.0);
    let head = Vec3::new(x, roof + RISE, 0.0);
    for side in [-0.35, 0.35] {
        let offset = Vec3::new(0.0, 0.0, side);
        mesh.beam(Vec3::new(x - FOOT_HALF_LENGTH * 0.7, roof + 0.12, 0.0) + offset, knee + offset, BAR, PANTOGRAPH);
        mesh.beam(knee + offset, head + offset, BAR, PANTOGRAPH);
    }
    block(mesh, head - Vec3::new(0.1, BAR, HEAD_HALF_WIDTH), head + Vec3::new(0.1, BAR, HEAD_HALF_WIDTH), PANTOGRAPH);
}

/// What stands on the roof of a kind of car.
pub fn roof(mesh: &mut MeshBuilder, kind: CarKind, spec: CarSpec) {
    // the air conditioning: boxes from here to here along the car, half as wide as this, this high
    const BOX_HALF_WIDTH: f32 = 0.75;
    const BOX_HEIGHT: f32 = 0.24;
    /// they are sunk into the roof, whose sides are lower than its middle, m
    const SUNK: f32 = 0.2;
    let units: &[(f32, f32)] = match kind {
        CarKind::ElectricCab => &[(-1.5, 1.5), (3.5, 5.5)],
        CarKind::ElectricMiddle | CarKind::ExpressMiddle => &[(-7.5, -5.0), (4.5, 7.0)],
        CarKind::DieselCab => &[(-7.5, -5.0), (-2.5, 0.5), (2.5, 5.0)],
        CarKind::ExpressCab => &[(-4.0, -1.0)],
        _ => &[],
    };
    for (from, to) in units {
        block(mesh, Vec3::new(*from, spec.height - SUNK, -BOX_HALF_WIDTH), Vec3::new(*to, spec.height + BOX_HEIGHT, BOX_HALF_WIDTH), ROOF_BOX);
    }
    match kind {
        CarKind::ElectricCab | CarKind::ExpressCab => {
            /// the pantograph's foot from the back of the car, m
            const FROM_BACK: f32 = 4.0;
            pantograph(mesh, spec, -spec.length * 0.5 + FROM_BACK);
        }
        // the engine's exhaust stack
        CarKind::DieselCab => block(mesh, Vec3::new(1.1, spec.height - SUNK, -0.3), Vec3::new(1.7, spec.height + 0.5, 0.3), RUNNING_GEAR),
        _ => {}
    }
}
