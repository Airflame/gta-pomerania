//! Drawing the pedestrians: near the camera with the jointed model, further off in one mesh each.

use super::looks::LOOKS;
use super::{Pedestrian, Pedestrians};
use crate::game::person::Pose;
use crate::game::Game;
use crate::render::Mover;
use macroquad::prelude::*;

/// Within this distance of the camera people have moving joints and faces, m.
const JOINTED_DISTANCE: f32 = 40.0;
/// People further from the camera than this are too small to see, m.
const SIGHT: f32 = 400.0;
/// They cast shadows in the sun up to this far from the camera, and in the light of the lamps
/// up to the second distance (each one walking has the shadow maps round them drawn again), m.
const SUN_SHADOW_DISTANCE: f32 = 150.0;
const LAMP_SHADOW_DISTANCE: f32 = 60.0;
/// A person reaches this far from where they stand, lying down too, and this high, m.
const REACH: f32 = 1.9;
const HEIGHT: f32 = 2.3;

impl Pedestrians {
    /// Those who cast shadows in the light of the lamps near a camera at `eye`, by their places in
    /// the list.
    pub(in crate::game) fn casting_lamp_shadows(&self, eye: Vec3) -> impl Iterator<Item = usize> {
        (0..self.list.len()).filter(move |index| middle(&self.list[*index]).distance(eye) < LAMP_SHADOW_DISTANCE)
    }
}

impl Game {
    /// Draws everyone in sight (in the opaque pass).
    pub(in crate::game) fn draw_pedestrians(&self) {
        self.draw_people_within(&self.pedestrians.list, SIGHT);
    }

    /// Draws those who cast shadows in the sun, into its shadow map.
    pub(in crate::game) fn draw_pedestrian_sun_shadows(&self) {
        self.draw_people_within(&self.pedestrians.list, SUN_SHADOW_DISTANCE);
    }

    /// Draws those of `people` (see `casting_lamp_shadows`) who cast shadows from a lamp at `plan`
    /// reaching `range` (m), into its shadow map.
    pub(in crate::game) fn draw_pedestrian_lamp_shadows(&self, people: &[usize], plan: Vec2, range: f32) {
        let in_reach = people.iter().map(|index| &self.pedestrians.list[*index]).filter(|person| person.position.distance(plan) < range + REACH);
        self.draw_people_within(in_reach, LAMP_SHADOW_DISTANCE);
    }

    /// Those whose shadows move in the light of the lamps near the camera.
    pub(in crate::game) fn pedestrian_movers(&self) -> impl Iterator<Item = Mover> {
        let near = self.pedestrians.casting_lamp_shadows(self.renderer.camera_position).map(|index| &self.pedestrians.list[index]);
        let moving = near.filter(|person| person.is_moving());
        moving.map(|person| Mover { centre: middle(person), radius: REACH })
    }

    /// Draws those of `people` within `distance` of the camera and in view (of the camera, or of
    /// the shadow map being drawn).
    fn draw_people_within<'a>(&self, people: impl IntoIterator<Item = &'a Pedestrian>, distance: f32) {
        let renderer = &self.renderer;
        for person in people {
            let from_camera = middle(person).distance(renderer.camera_position);
            let foot = Vec3::new(person.position.x, person.y, person.position.y);
            if from_camera > distance || !renderer.is_visible(foot - Vec3::new(REACH, 0.0, REACH), foot + Vec3::new(REACH, HEIGHT, REACH)) {
                continue;
            }
            if from_camera < JOINTED_DISTANCE {
                self.person_model.draw(renderer, &Pose::new(person.root(), &person.gait, 0.0), &LOOKS[person.look]);
            } else {
                self.pedestrians.crowd.draw(renderer, person.root(), &person.gait, person.look);
            }
        }
    }
}

/// The middle of a standing person.
fn middle(person: &Pedestrian) -> Vec3 {
    Vec3::new(person.position.x, person.y + HEIGHT * 0.5, person.position.y)
}
