//! Where each car of a train is: its bogies follow the track, its body spans them.

use super::consist::{CarKind, COUPLING_GAP};
use super::layout::car_boundary;
use super::running::Train;
use crate::world::railway::TrackPath;
use macroquad::math::{Mat4, Quat, Vec2, Vec3};
use std::f32::consts::{PI, TAU};

#[derive(Clone, Copy, Debug)]
pub struct CarPose {
    pub kind: CarKind,
    /// its middle, in plan
    pub position: Vec2,
    /// the height of the rails under its middle
    pub y: f32,
    /// the way the train goes (radians, as headings everywhere)
    pub heading: f32,
    /// nose up the way the train goes, radians
    pub pitch: f32,
    /// the model is turned round (its +x end trails)
    pub reversed: bool,
}

impl CarPose {
    /// The transform with +x towards the way the train goes (`ahead`) or back (not `ahead`).
    fn facing(&self, ahead: bool) -> Mat4 {
        let (heading, pitch) = if ahead { (self.heading, self.pitch) } else { (self.heading + PI, -self.pitch) };
        Mat4::from_rotation_translation(Quat::from_rotation_y(-heading) * Quat::from_rotation_z(pitch), Vec3::new(self.position.x, self.y, self.position.y))
    }

    /// The model's transform.
    pub fn transform(&self) -> Mat4 {
        self.facing(!self.reversed)
    }

    /// The transform for lamps at its leading end (`leading`) or its trailing end.
    pub fn end_transform(&self, leading: bool) -> Mat4 {
        self.facing(leading)
    }

    /// The heading of its model's +x end.
    pub fn model_heading(&self) -> f32 {
        if self.reversed { self.heading + PI } else { self.heading }
    }

    /// `point` (in plan, in the world) in the model's frame.
    pub fn to_local(self, point: Vec2) -> Vec2 {
        Vec2::from_angle(-self.model_heading()).rotate(point - self.position)
    }

    /// Where someone at `position` facing `heading` in this car's frame, half way through the
    /// passage into the car `next`, is in that one's: just inside its half of the passage.
    pub fn step_into(&self, next: &CarPose, position: Vec2, heading: f32) -> (Vec2, f32) {
        let world = self.position + Vec2::from_angle(self.model_heading()).rotate(position);
        let arrived = next.to_local(world);
        // (exactly from boundary to boundary, and as far off the middle, whatever the curve)
        let along = car_boundary(next.kind) - 1e-3;
        let turn = self.model_heading() - next.model_heading();
        let across = if turn.cos() < 0.0 { -position.y } else { position.y };
        (Vec2::new(along * arrived.x.signum(), across), (heading + turn).rem_euclid(TAU))
    }

    /// The unit direction the train goes.
    pub fn forward(&self) -> Vec2 {
        Vec2::new(self.heading.cos(), self.heading.sin())
    }

    /// Is `point` inside the car's outline, grown by `margin`?
    pub fn contains(&self, point: Vec2, margin: f32) -> bool {
        let spec = self.kind.spec();
        let offset = point - self.position;
        let forward = self.forward();
        offset.dot(forward).abs() < spec.length * 0.5 + margin && offset.perp_dot(forward).abs() < spec.width * 0.5 + margin
    }

    /// The fraction along `from`-`to` where the segment first enters the car's outline, in plan
    /// (1.0 if it does not; a segment starting inside does not count).
    pub fn segment_hit(&self, from: Vec2, to: Vec2) -> f32 {
        let spec = self.kind.spec();
        let forward = self.forward();
        let right = Vec2::new(-forward.y, forward.x);
        let (start, end) = (from - self.position, to - self.position);
        // the slabs along and across the car
        let (mut enter, mut leave) = (0.0f32, 1.0f32);
        for (axis, half_size) in [(forward, spec.length * 0.5), (right, spec.width * 0.5)] {
            let (start_along, end_along) = (start.dot(axis), end.dot(axis));
            let step = end_along - start_along;
            if step.abs() < 1e-6 {
                if start_along.abs() > half_size {
                    return 1.0;
                }
                continue;
            }
            let (first, second) = ((-half_size - start_along) / step, (half_size - start_along) / step);
            enter = enter.max(first.min(second));
            leave = leave.min(first.max(second));
        }
        if enter > 0.0 && enter <= leave { enter } else { 1.0 }
    }

    /// Does the car's body reach from its rails up to `y` or higher, and down to it?
    pub fn spans_height(&self, y: f32) -> bool {
        y > self.y && y < self.y + self.kind.spec().height
    }
}

/// The poses of a train's cars, front to back.
pub fn car_poses(train: &Train, path: &TrackPath) -> Vec<CarPose> {
    let mut poses = Vec::with_capacity(train.cars.len());
    let mut nose = train.front;
    for car in &train.cars {
        let spec = car.kind.spec();
        let middle = nose - spec.length * 0.5;
        let (ahead, behind) = (middle + spec.bogie_offset, middle - spec.bogie_offset);
        let (ahead_point, behind_point) = (path.at(ahead).point, path.at(behind).point);
        let (ahead_height, behind_height) = (path.rail_height(ahead), path.rail_height(behind));
        let direction = ahead_point - behind_point;
        let span = direction.length().max(1e-3);
        poses.push(CarPose {
            kind: car.kind,
            position: (ahead_point + behind_point) * 0.5,
            y: (ahead_height + behind_height) * 0.5,
            heading: direction.y.atan2(direction.x),
            pitch: ((ahead_height - behind_height) / span).atan(),
            reversed: car.reversed,
        });
        nose -= spec.length + COUPLING_GAP;
    }
    poses
}
