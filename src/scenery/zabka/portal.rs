//! "Żabi Skok", the frog's leap: the portal opposite the door of every store that takes the player
//! to any of the others. A ring of neon on the back wall round a pool of light that turns (see
//! `swirl`; the game draws it), a pad on the floor before it, and a post with a screen.

use super::emblem::emblem;
use super::fitter::Fitter;
use super::plan::{Plan, PAD_FROM_WALL, PORTAL_HALF_WIDTH};
use super::{Color, GREEN, NEON_GREEN};
use crate::render::{Light, MeshBuilder, MATERIAL_ADDITIVE, MATERIAL_ADDITIVE_INDOOR, MATERIAL_GLOW, MATERIAL_PLAIN, PLAIN_UV};
use crate::scenery::shapes::{flat_disc, from_angle, glow_beam};
use macroquad::math::{Vec2, Vec3};
use std::f32::consts::{PI, TAU};

/// The panel the ring is on: its colour, height, how far it stands off the wall, and the gaps at
/// its sides, m.
const PANEL: Color = [14, 26, 22];
const PANEL_TOP: f32 = 2.95;
const PANEL_DEPTH: f32 = 0.12;
const PANEL_GAP: f32 = 0.04;
/// The ring: the height of its middle, its radius and how far its middle stands off the wall, m; it
/// is made of this many straight pieces of neon, this thick (half).
pub(super) const RING_HEIGHT: f32 = 1.3;
pub(super) const RING_FROM_WALL: f32 = 0.2;
const RING_RADIUS: f32 = 1.05;
const RING_PIECES: usize = 36;
const RING_HALF_THICKNESS: f32 = 0.045;
/// Thinner rings inside it: their radii as shares of its, and their thickness (half), m.
const INNER_RINGS: [(f32, f32); 2] = [(0.82, 0.015), (0.58, 0.012)];
const INNER_GREEN: Color = [30, 150, 70];
/// The disc behind the swirl, this far behind the ring (m): its middle and its rim; and the haze of
/// light over it, reaching this many times the ring's radius.
const DISC_BEHIND: f32 = 0.06;
const DISC_MIDDLE: Color = [4, 40, 26];
const DISC_RIM: Color = [2, 16, 14];
const HAZE: Color = [17, 60, 30];
const HAZE_REACH: f32 = 1.5;
/// The pad: its radius and height, m, in how many sides; its lit rim, and a second ring at this
/// share of its radius.
const PAD_RADIUS: f32 = 0.85;
const PAD_HEIGHT: f32 = 0.03;
const PAD_SIDES: u32 = 32;
const PAD_RIM: f32 = 0.05;
const PAD_INNER_RING: f32 = 0.6;
const PAD_COLOR: Color = [28, 38, 36];
/// The discs of the pad lie this far over each other, m.
const PAD_LAYER: f32 = 0.004;
/// The words over the ring: their height over the floor and their letters', m.
const WORDS: &str = "ŻABI SKOK";
const WORDS_HEIGHT: (f32, f32) = (2.66, 0.26);
/// The post with the screen: where it stands beside the pad (towards the counter, and from the
/// wall), its height, and the screen's half size, m.
const POST: Vec2 = Vec2::new(1.05, 1.5);
const POST_HEIGHT: f32 = 1.05;
const SCREEN_HALF_SIZE: Vec2 = Vec2::new(0.2, 0.15);
/// The portal's light on the room: how far out of the ring and over its middle it shines from (m;
/// from over the head of whoever stands on the pad, so that their shadow falls on the floor), down this much per
/// metre out, its brightness, range (m) and cone (radians).
const LIGHT_OUT: f32 = 0.5;
const LIGHT_RISE: f32 = 1.0;
const LIGHT_DIP: f32 = 0.4;
const LIGHT_BRIGHTNESS: f32 = 2.2;
const LIGHT_RANGE: f32 = 7.0;
const LIGHT_CONE: f32 = 1.35;

/// Builds the portal.
pub(super) fn build(plan: &Plan, fitter: &mut Fitter) {
    let wall = plan.depth;
    let half = PORTAL_HALF_WIDTH - PANEL_GAP;
    fitter.block(Vec2::new(-half, wall - PANEL_DEPTH), Vec2::new(half, wall), (0.0, PANEL_TOP), PANEL);
    for side in [-half, half] {
        fitter.lit_block(Vec2::new(side - 0.02, wall - PANEL_DEPTH - 0.03), Vec2::new(side + 0.02, wall - PANEL_DEPTH), (0.05, PANEL_TOP - 0.05), GREEN);
    }
    ring(plan, fitter);
    fitter.letters(Vec2::new(0.0, wall - PANEL_DEPTH), Vec2::NEG_Y, 2.0 * half, WORDS_HEIGHT, WORDS, NEON_GREEN);
    pad(plan, fitter);
    post(plan, fitter);
    fitter.solid(Vec2::new(-half, wall - RING_FROM_WALL), Vec2::new(half, wall), PANEL_TOP);
}

/// The rings of neon, the disc and the haze of light in them, and their light on the room.
fn ring(plan: &Plan, fitter: &mut Fitter) {
    let middle = fitter.at(Vec2::new(0.0, plan.depth - RING_FROM_WALL), RING_HEIGHT);
    let (right, outwards) = (fitter.direction_3d(Vec2::X), fitter.direction_3d(Vec2::NEG_Y));
    let rim = |piece: usize, radius: f32| {
        let direction = from_angle(piece as f32 / RING_PIECES as f32 * TAU);
        middle + (right * direction.x + Vec3::Y * direction.y) * radius
    };
    let inner = INNER_RINGS.map(|(share, thickness)| (RING_RADIUS * share, thickness, INNER_GREEN));
    for (radius, thickness, color) in [(RING_RADIUS, RING_HALF_THICKNESS, NEON_GREEN)].into_iter().chain(inner) {
        for piece in 0..RING_PIECES {
            glow_beam(&mut fitter.mesh, rim(piece, radius), rim(piece + 1, radius), thickness, color);
        }
    }
    let behind = outwards * DISC_BEHIND;
    let hub = fitter.mesh.vertex_with_material(middle - behind, DISC_MIDDLE, MATERIAL_GLOW, PLAIN_UV);
    for piece in 0..RING_PIECES {
        fitter.mesh.vertex_with_material(rim(piece, RING_RADIUS) - behind, DISC_RIM, MATERIAL_GLOW, PLAIN_UV);
    }
    for piece in 0..RING_PIECES as u32 {
        fitter.mesh.indices.extend_from_slice(&[hub, hub + 1 + piece, hub + 1 + (piece + 1) % RING_PIECES as u32]);
    }
    let reach = RING_RADIUS * HAZE_REACH;
    fitter.glow.glow_fan(middle, right * reach, Vec3::Y * reach, HAZE, MATERIAL_ADDITIVE);
    fitter.mesh.light(Light::aimed(middle + outwards * LIGHT_OUT + Vec3::Y * LIGHT_RISE, outwards + Vec3::NEG_Y * LIGHT_DIP, NEON_GREEN, LIGHT_BRIGHTNESS, LIGHT_RANGE, LIGHT_CONE));
}

/// The round pad on the floor with its lit rings, and arrows on it towards the ring.
fn pad(plan: &Plan, fitter: &mut Fitter) {
    let middle = fitter.point(Vec2::new(0.0, plan.depth - PAD_FROM_WALL));
    fitter.mesh.frustum(middle, PAD_RADIUS, PAD_RADIUS, 0.0, PAD_HEIGHT, PAD_SIDES as usize, 0.0, PAD_COLOR, None);
    let inner = PAD_RADIUS * PAD_INNER_RING;
    let discs = [(PAD_RADIUS, NEON_GREEN, MATERIAL_GLOW), (PAD_RADIUS - PAD_RIM, PAD_COLOR, MATERIAL_PLAIN), (inner, GREEN, MATERIAL_GLOW), (inner - PAD_RIM * 0.5, PAD_COLOR, MATERIAL_PLAIN)];
    for (layer, (radius, color, material)) in discs.into_iter().enumerate() {
        flat_disc(&mut fitter.mesh, middle, radius, PAD_HEIGHT + layer as f32 * PAD_LAYER, PAD_SIDES, color, material);
    }
    let (across, ahead) = (fitter.direction_3d(Vec2::X), fitter.direction_3d(Vec2::Y));
    let middle = fitter.at(Vec2::new(0.0, plan.depth - PAD_FROM_WALL), PAD_HEIGHT + discs.len() as f32 * PAD_LAYER);
    for step in 0..3 {
        let tip = middle + ahead * (step as f32 * 0.14 - 0.02);
        for side in [-0.16, 0.16] {
            glow_beam(&mut fitter.mesh, tip + across * side - ahead * 0.12, tip, 0.01, NEON_GREEN);
        }
    }
}

/// The post with its sloping screen, the emblem on it.
fn post(plan: &Plan, fitter: &mut Fitter) {
    let foot = Vec2::new(POST.x, plan.depth - POST.y);
    fitter.block(foot - 0.14, foot + 0.14, (0.0, 0.04), PANEL);
    fitter.block(foot - 0.05, foot + 0.05, (0.04, POST_HEIGHT), PANEL);
    // the screen leans back, towards the ring
    let middle = fitter.at(foot, POST_HEIGHT + 0.1);
    let right = fitter.viewers_right(Vec2::NEG_Y);
    let up = (Vec3::Y * 0.75 + fitter.direction_3d(Vec2::Y) * 0.66).normalize();
    let out = right.cross(up);
    let plate = |lift: f32, half: Vec2| [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)].map(|(across, along)| middle + out * lift + right * (across * half.x) + up * (along * half.y));
    fitter.mesh.quad(plate(0.0, SCREEN_HALF_SIZE + 0.03), PANEL);
    fitter.mesh.quad_with_corner_colors(plate(0.01, SCREEN_HALF_SIZE), [[8, 60, 34], [8, 60, 34], [20, 120, 62], [20, 120, 62]], MATERIAL_GLOW);
    emblem(&mut fitter.mesh, middle + out * 0.02, right, 0.1, NEON_GREEN, GREEN);
    fitter.solid(foot - 0.14, foot + 0.14, POST_HEIGHT);
}

/// The arms of the swirl in the ring: how many, how far each winds round (radians), in how many
/// pieces, how wide it is halfway out as a share of the ring's radius, and how near the ring it
/// reaches (likewise).
const ARMS: usize = 5;
const ARM_TURN: f32 = 2.6;
const ARM_PIECES: usize = 18;
const ARM_HALF_WIDTH: f32 = 0.16;
const ARM_REACH: f32 = 0.96;
const ARM_COLOR: Color = [70, 200, 96];

/// The swirl of light in the portal's ring, to be turned by the game: spiral arms in the plane of x
/// and y, round the origin.
pub fn swirl() -> MeshBuilder {
    let mut mesh = MeshBuilder::new();
    for arm in 0..ARMS {
        let start = arm as f32 / ARMS as f32 * TAU;
        let mut last: Option<[u32; 3]> = None;
        for piece in 0..=ARM_PIECES {
            let share = piece as f32 / ARM_PIECES as f32;
            let direction = from_angle(start + share * ARM_TURN);
            let strength = (share * PI).sin();
            let (radius, half_width) = (RING_RADIUS * share * ARM_REACH, RING_RADIUS * ARM_HALF_WIDTH * strength);
            let mut add = |radius: f32, brightness: f32| {
                let point = direction * radius;
                mesh.vertex_with_material(Vec3::new(point.x, point.y, 0.0), ARM_COLOR.map(|channel| (channel as f32 * brightness) as u8), MATERIAL_ADDITIVE_INDOOR, PLAIN_UV)
            };
            let next = [add((radius - half_width).max(0.0), 0.0), add(radius, strength), add((radius + half_width).min(RING_RADIUS), 0.0)];
            if let Some(last) = last {
                for side in 0..2 {
                    mesh.indices.extend_from_slice(&[last[side], last[side + 1], next[side + 1], last[side], next[side + 1], next[side]]);
                }
            }
            last = Some(next);
        }
    }
    mesh
}
