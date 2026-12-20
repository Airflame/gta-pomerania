//! People seen from further away: each look in each step of the walk is one mesh, the parts of
//! the jointed model put together in that pose and coloured, so that a person is a single draw.
//! The face and the other details too small to see are left out.

use super::model::{Section, BELT, BELT_SECTION, FOREARM, HAIR, HEAD, PELVIS, SHIN, SHOE, SOLE_BOTTOM, THIGH, TORSO, UPPER_ARM};
use super::{Gait, Look, Pose, STRIDES};
use crate::render::{GpuMesh, MeshBuilder, Renderer};
use crate::vehicle::PAINTABLE;
use macroquad::prelude::*;
use std::f32::consts::TAU;

/// The sections are hexagons here.
const SECTION_SIDES: usize = 6;
/// The walk is cut into this many steps.
const WALK_STEPS: usize = 16;
/// Below this share of the limbs' swing (see `Gait::motion`) a person is drawn standing.
const STANDING_MOTION: f32 = 0.4;
/// The shoe, around the same joint as the shin.
const SHOE_SECTION: Section = ([0.05, SOLE_BOTTOM, 0.0], [0.125, 0.055], [0.03, SOLE_BOTTOM + 0.1, 0.0], [0.08, 0.045]);

/// The paintable white tinted by `tint` (shares 0..1).
fn painted(tint: [f32; 3]) -> [u8; 3] {
    [0, 1, 2].map(|channel| (PAINTABLE[channel] as f32 * tint[channel]) as u8)
}

/// A person looking like `look` in `pose`.
fn figure(pose: &Pose, look: &Look) -> MeshBuilder {
    let mut mesh = MeshBuilder::new();
    let mut add = |transform: Mat4, sections: &[Section], color: [u8; 3]| {
        for (bottom, bottom_radii, top, top_radii) in sections {
            mesh.posed_prism(transform, Vec3::from(*bottom), Vec2::from(*bottom_radii), Vec3::from(*top), Vec2::from(*top_radii), SECTION_SIDES, color, false);
        }
    };
    let (shirt, trousers, skin) = (painted(look.shirt), painted(look.trousers), painted(look.skin));
    add(pose.pelvis, &PELVIS, trousers);
    add(pose.pelvis, &[BELT_SECTION], BELT);
    add(pose.torso, &TORSO, shirt);
    add(pose.head, &HEAD, skin);
    add(pose.head, &HAIR, painted(look.hair));
    for side in 0..2 {
        add(pose.thighs[side], &THIGH, trousers);
        add(pose.shins[side], &SHIN, trousers);
        add(pose.shins[side], &[SHOE_SECTION], SHOE);
        add(pose.upper_arms[side], &UPPER_ARM, shirt);
        add(pose.forearms[side], &FOREARM, skin);
    }
    mesh
}

/// Which step of the walk is nearest to `phase` (rad).
fn walk_step(phase: f32) -> usize {
    (phase / TAU * WALK_STEPS as f32).round() as usize % WALK_STEPS
}

/// The meshes of one look.
struct Figure {
    standing: GpuMesh,
    walking: Vec<GpuMesh>,
}

/// The meshes of people of some looks.
pub struct CrowdModel {
    figures: Vec<Figure>,
}

impl CrowdModel {
    pub fn new(renderer: &Renderer, looks: &[Look]) -> CrowdModel {
        let upload = |gait: &Gait, look: &Look| renderer.upload(&figure(&Pose::new(Mat4::IDENTITY, gait, 0.0), look)).unwrap();
        let walking = |step: usize| Gait { phase: step as f32 / WALK_STEPS as f32 * TAU, pace: STRIDES[0].speed, motion: 1.0, ..Gait::new() };
        let figures = looks.iter().map(|look| Figure { standing: upload(&Gait::new(), look), walking: (0..WALK_STEPS).map(|step| upload(&walking(step), look)).collect() });
        CrowdModel { figures: figures.collect() }
    }

    /// Draws a person of look number `look` standing on `root` (see `Pose::new`) at the moment of
    /// the `gait` (in the opaque pass).
    pub fn draw(&self, renderer: &Renderer, root: Mat4, gait: &Gait, look: usize) {
        let figure = &self.figures[look];
        let mesh = if gait.motion < STANDING_MOTION { &figure.standing } else { &figure.walking[walk_step(gait.phase)] };
        renderer.draw(mesh, root, [1.0; 3]);
    }
}

#[cfg(test)]
mod tests {
    use super::super::PLAYER_LOOK;
    use super::*;

    #[test]
    fn a_figure_stands_on_the_ground_as_tall_as_a_person() {
        let mesh = figure(&Pose::new(Mat4::IDENTITY, &Gait::new(), 0.0), &PLAYER_LOOK);
        assert!(mesh.min.y.abs() < 0.01 && (1.7..1.9).contains(&mesh.max.y), "{} {}", mesh.min, mesh.max);
    }

    #[test]
    fn the_steps_go_round_the_walk() {
        assert_eq!(walk_step(0.0), 0);
        assert_eq!(walk_step(TAU * 0.5), WALK_STEPS / 2);
        assert_eq!(walk_step(TAU * 0.999), 0);
    }
}
