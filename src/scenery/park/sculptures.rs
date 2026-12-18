//! Sculptures: the park's mermaid, organ pipes and statues, carved stones, and busts.

use super::GRANITE;
use crate::osm::{tag, Tags};
use crate::render::{shade, to_3d, Light, MeshBuilder, MATERIAL_POOL};
use crate::scenery::shapes::{from_angle, oriented_box};
use crate::world::perp;
use macroquad::math::{Vec2, Vec3};
use std::f32::consts::{PI, TAU};

const STATUE_STONE: [u8; 3] = [204, 198, 188];
const BRONZE: [u8; 3] = [88, 108, 94];
const STEEL: [u8; 3] = [168, 172, 182];
const CAST_CONCRETE: [u8; 3] = [224, 220, 210];
const ROCK: [u8; 3] = [150, 146, 150];
const PIPE_MOUTH: [u8; 3] = [40, 42, 50];

/// A sculpture's floodlight: two crossed glows this wide, centred at a share of its height and
/// reaching a share of its height up and down.
const FLOODLIGHT_HALF_WIDTH: f32 = 1.8;
const FLOODLIGHT_CENTRE_SHARE: f32 = 0.6;
const FLOODLIGHT_REACH_SHARE: f32 = 0.7;
const FLOODLIGHT: [u8; 3] = [44, 36, 56];
/// The floodlight itself (south of the sculpture): in its hue times this bright.
const FLOODLIGHT_BRIGHTNESS: f32 = 2.0;

/// The floodlight of a sculpture of `height` at `point`.
fn floodlight(glow: &mut MeshBuilder, point: Vec2, height: f32) {
    for axis in [Vec3::X, Vec3::Z] {
        glow.glow_fan(
            to_3d(point, height * FLOODLIGHT_CENTRE_SHARE),
            axis * FLOODLIGHT_HALF_WIDTH,
            Vec3::Y * (height * FLOODLIGHT_REACH_SHARE),
            FLOODLIGHT,
            MATERIAL_POOL,
        );
    }
    let lit = to_3d(point, height * FLOODLIGHT_CENTRE_SHARE);
    glow.light(Light::floodlight(lit, Vec3::Z, FLOODLIGHT_HALF_WIDTH, height * FLOODLIGHT_REACH_SHARE, 0.0, FLOODLIGHT, FLOODLIGHT_BRIGHTNESS));
}

/// Heights lit by the floodlights of the mermaid, the organ and a carved stone, and how far
/// above its pedestal a statue's is lit.
const MERMAID_HEIGHT: f32 = 3.0;
const ORGAN_HEIGHT: f32 = 5.5;
const CARVED_STONE_HEIGHT: f32 = 2.5;
const STATUE_LIT_ABOVE_PEDESTAL: f32 = 2.0;
/// A statue's pedestal, its half-length (longer by a step for every extra figure), and the
/// spacing of the figures on it.
const PEDESTAL_HEIGHT: f32 = 1.1;
const PEDESTAL_HALF_LENGTH: f32 = 0.5;
const PEDESTAL_STEP_PER_FIGURE: f32 = 0.45;
const PEDESTAL_HALF_WIDTH: f32 = 0.5;
const FIGURE_SPACING: f32 = 0.9;
const STATUE_SCALE: f32 = 1.1;
/// The Muse's lyre, held in front of her and a little to the side.
const LYRE_FORWARD: f32 = 0.32;
const LYRE_SIDEWAYS: f32 = 0.12;
const LYRE_ABOVE_PEDESTAL: f32 = 0.95;

/// An artwork outside the resort: the mermaid, the organ pipes, a statue on a pedestal (two for
/// "Muzykanci", a lyre for the Muse) or an abstract carved stone. `turn` (0..1) is the share of a
/// full turn it faces.
pub fn artwork(mesh: &mut MeshBuilder, glow: &mut MeshBuilder, point: Vec2, tags: &Tags, turn: f32) {
    let name = tag(tags, "name").to_lowercase();
    let color = match tag(tags, "material") {
        "bronze" | "copper" => BRONZE,
        "steel" | "metal" | "iron" => STEEL,
        "plastic" | "concrete" => CAST_CONCRETE,
        _ => STATUE_STONE,
    };
    let facing = from_angle(turn * TAU);
    if name.contains("syren") {
        mermaid(mesh, point, facing, color);
        floodlight(glow, point, MERMAID_HEIGHT);
    } else if name.contains("organy") {
        organ(mesh, point, facing, color);
        floodlight(glow, point, ORGAN_HEIGHT);
    } else if tag(tags, "artwork_type") == "statue" || name.contains("muza") {
        let figures = if name.contains("muzykanci") { 2 } else { 1 };
        let pedestal = PEDESTAL_HEIGHT;
        let extra_figures = (figures - 1) as f32;
        oriented_box(mesh, point, facing, PEDESTAL_HALF_LENGTH + PEDESTAL_STEP_PER_FIGURE * extra_figures, PEDESTAL_HALF_WIDTH, 0.0, pedestal, GRANITE, None);
        for index in 0..figures {
            let offset = (index as f32 - extra_figures * 0.5) * FIGURE_SPACING;
            figure(mesh, point + perp(facing) * offset, facing, pedestal, STATUE_SCALE, color);
        }
        if name.contains("erato") {
            lyre(mesh, point + facing * LYRE_FORWARD + perp(facing) * LYRE_SIDEWAYS, facing, pedestal + LYRE_ABOVE_PEDESTAL, color);
        }
        floodlight(glow, point, pedestal + STATUE_LIT_ABOVE_PEDESTAL);
    } else {
        carved_stone(mesh, point, turn, color);
        floodlight(glow, point, CARVED_STONE_HEIGHT);
    }
}

/// A standing figure in a long robe facing `facing`, on a base at `base`, `scale` times life size.
fn figure(mesh: &mut MeshBuilder, point: Vec2, facing: Vec2, base: f32, scale: f32, color: [u8; 3]) {
    let side = perp(facing);
    // robe, chest, neck, head and hair, as (bottom radius, top radius, bottom, top, sides) in life size
    let parts: [(f32, f32, f32, f32, usize); 5] =
        [(0.3, 0.2, 0.0, 0.95, 8), (0.2, 0.26, 0.95, 1.42, 8), (0.07, 0.07, 1.42, 1.5, 6), (0.11, 0.13, 1.5, 1.66, 7), (0.13, 0.0, 1.66, 1.8, 7)];
    for (bottom_radius, top_radius, bottom, top, sides) in parts {
        mesh.frustum(point, bottom_radius * scale, top_radius * scale, base + bottom * scale, base + top * scale, sides, 0.0, color, None);
    }
    // arms, from the shoulders down to the hands held in front
    for hand_side in [-1.0f32, 1.0] {
        let shoulder = point + side * (hand_side * 0.27 * scale);
        let hand = point + side * (hand_side * 0.24 * scale) + facing * (0.22 * scale);
        mesh.beam(to_3d(shoulder, base + 1.36 * scale), to_3d(hand, base + 0.98 * scale), 0.055 * scale, color);
    }
}

/// A lyre at `point` facing `facing`, standing on `y`: two arms and a crossbar.
fn lyre(mesh: &mut MeshBuilder, point: Vec2, facing: Vec2, y: f32, color: [u8; 3]) {
    const HEIGHT: f32 = 0.42;
    const ARM_SPREAD: f32 = 0.16;
    const ARM_HALF_WIDTH: f32 = 0.025;
    const BAR_HALF_LENGTH: f32 = 0.18;
    const BAR_HALF_WIDTH: f32 = 0.02;
    let across = perp(facing);
    for side in [-1.0f32, 1.0] {
        mesh.beam(to_3d(point, y), to_3d(point + across * (side * ARM_SPREAD), y + HEIGHT), ARM_HALF_WIDTH, color);
    }
    mesh.beam(to_3d(point - across * BAR_HALF_LENGTH, y + HEIGHT), to_3d(point + across * BAR_HALF_LENGTH, y + HEIGHT), BAR_HALF_WIDTH, color);
}

/// The mermaid on a rock: the tail curls over the rock, the body rises from it.
fn mermaid(mesh: &mut MeshBuilder, point: Vec2, facing: Vec2, color: [u8; 3]) {
    mesh.frustum(point, 1.1, 0.7, 0.0, 0.8, 7, 0.4, ROCK, None);
    mesh.frustum(point + facing * 0.2, 0.7, 0.35, 0.8, 1.15, 6, 1.1, ROCK, None);
    let side = perp(facing);
    // tail: from the waist down over the side of the rock to a fin, thinning as it goes
    let tail = [
        to_3d(point, 1.25),
        to_3d(point + side * 0.45 - facing * 0.2, 1.05),
        to_3d(point + side * 0.85 + facing * 0.1, 0.85),
        to_3d(point + side * 1.05 + facing * 0.5, 0.95),
    ];
    for (index, piece) in tail.windows(2).enumerate() {
        mesh.beam(piece[0], piece[1], 0.2 - 0.05 * index as f32, color);
    }
    let tip = tail[3];
    let (up, out) = (Vec3::Y * 0.35, Vec3::new(facing.x, 0.0, facing.y) * 0.3);
    mesh.triangle(tip, tip + up + out, tip + out * 1.6 - up * 0.2, shade(color, Vec3::new(side.x, 0.3, side.y)));
    mesh.triangle(tip, tip - up * 0.5 + out, tip + out * 1.6 - up * 0.2, shade(color, Vec3::new(side.x, -0.3, side.y)));
    // body, neck, head, hair and raised arms
    mesh.frustum(point, 0.2, 0.24, 1.2, 1.7, 8, 0.0, color, None);
    mesh.frustum(point, 0.06, 0.06, 1.7, 1.78, 6, 0.0, color, None);
    mesh.frustum(point, 0.11, 0.13, 1.78, 1.94, 7, 0.0, color, None);
    mesh.frustum(point, 0.13, 0.04, 1.94, 2.1, 7, 0.0, color, None);
    for hand_side in [-1.0f32, 1.0] {
        mesh.beam(to_3d(point + side * (hand_side * 0.22), 1.64), to_3d(point + side * (hand_side * 0.34) + facing * 0.12, 2.15), 0.05, color);
    }
}

/// Steel organ pipes of different heights in a shallow arc on a granite plinth.
fn organ(mesh: &mut MeshBuilder, point: Vec2, facing: Vec2, color: [u8; 3]) {
    const PLINTH_HALF_LENGTH: f32 = 1.6;
    const PLINTH_HALF_WIDTH: f32 = 0.5;
    const PLINTH_TOP: f32 = 0.35;
    const PIPES: i32 = 9;
    const PIPE_SPACING: f32 = 0.34;
    const PIPE_RADIUS: f32 = 0.13;
    const PIPE_SIDES: usize = 8;
    /// Pipes are this tall at the ends, up to this much taller in the middle, give or take a step.
    const PIPE_MIN_HEIGHT: f32 = 2.2;
    const PIPE_EXTRA_HEIGHT: f32 = 3.4;
    const PIPE_HEIGHT_CURVE: f32 = 1.5;
    const PIPE_HEIGHT_STEP: f32 = 0.4;
    /// How far the arc bows back, per square metre off the middle.
    const ARC_BOW: f32 = 0.12;
    const MOUTH_FORWARD: f32 = 0.11;
    const MOUTH_RADIUS: f32 = 0.04;
    const MOUTH_BOTTOM: f32 = 0.9;
    const MOUTH_TOP: f32 = 1.05;
    const MOUTH_SIDES: usize = 4;

    let side = perp(facing);
    oriented_box(mesh, point, side, PLINTH_HALF_LENGTH, PLINTH_HALF_WIDTH, 0.0, PLINTH_TOP, GRANITE, None);
    for pipe in 0..PIPES {
        let x = (pipe as f32 - (PIPES - 1) as f32 * 0.5) * PIPE_SPACING;
        // a fixed pseudo-random step down, level or up for each pipe
        let step = (pipe * 7 % 3) as f32 - 1.0;
        let height = PIPE_MIN_HEIGHT + PIPE_EXTRA_HEIGHT * (1.0 - (x / PLINTH_HALF_LENGTH).abs().powf(PIPE_HEIGHT_CURVE)) + PIPE_HEIGHT_STEP * step;
        let centre = point + side * x - facing * (x * x * ARC_BOW);
        mesh.frustum(centre, PIPE_RADIUS, PIPE_RADIUS, PLINTH_TOP, height, PIPE_SIDES, 0.0, color, None);
        // the mouth of the pipe
        mesh.frustum(centre + facing * MOUTH_FORWARD, MOUTH_RADIUS, MOUTH_RADIUS, MOUTH_BOTTOM, MOUTH_TOP, MOUTH_SIDES, 0.0, PIPE_MOUTH, None);
    }
}

/// An abstract carved stone: offset blocks, turned against each other (`turn`: 0..1 per artwork).
fn carved_stone(mesh: &mut MeshBuilder, point: Vec2, turn: f32, color: [u8; 3]) {
    const BASE_RADIUS: f32 = 0.7;
    const BASE_TOP_RADIUS: f32 = 0.6;
    const BASE_HEIGHT: f32 = 0.5;
    const BLOCKS: i32 = 3;
    /// Each block is smaller and lower than the one below by a step.
    const BLOCK_RADIUS: f32 = 0.55;
    const BLOCK_RADIUS_STEP: f32 = 0.1;
    const BLOCK_HEIGHT: f32 = 0.7;
    const BLOCK_HEIGHT_STEP: f32 = 0.12;
    const BLOCK_TOP_SHARE: f32 = 0.8;
    const BLOCK_OFFSET: f32 = 0.12;
    const BLOCK_SIDES: usize = 5;

    mesh.frustum(point, BASE_RADIUS, BASE_TOP_RADIUS, 0.0, BASE_HEIGHT, 6, turn, GRANITE, None);
    let mut y = BASE_HEIGHT;
    for block in 0..BLOCKS {
        let radius = BLOCK_RADIUS - BLOCK_RADIUS_STEP * block as f32;
        let height = BLOCK_HEIGHT - BLOCK_HEIGHT_STEP * block as f32;
        let centre = point + from_angle(turn * 9.0 + block as f32 * 2.0) * BLOCK_OFFSET;
        mesh.frustum(centre, radius, radius * BLOCK_TOP_SHARE, y, y + height, BLOCK_SIDES, turn * 3.0 + block as f32 * 0.7, color, None);
        y += height;
    }
}

/// A memorial that is a bust (OSM "popiersie" or memorial=bust).
pub fn is_bust(tags: &Tags) -> bool {
    tag(tags, "memorial") == "bust" || tag(tags, "name").to_lowercase().contains("popiersie")
}

/// How high a bust's floodlight reaches.
const BUST_HEIGHT: f32 = 2.6;

/// A bronze bust on a square stone pillar, turned by `turn` radians.
pub fn bust(mesh: &mut MeshBuilder, glow: &mut MeshBuilder, point: Vec2, turn: f32) {
    let color = BRONZE;
    // the pillar's four sides are turned square to the bust
    let square = PI * 0.25 + turn;
    mesh.frustum(point, 0.75, 0.75, 0.0, 0.25, 4, square, GRANITE, None);
    mesh.frustum(point, 0.36, 0.32, 0.25, 1.65, 4, square, GRANITE, None);
    mesh.frustum(point, 0.42, 0.42, 1.65, 1.75, 4, square, GRANITE, None);
    // shoulders, neck, head and hair
    mesh.frustum(point, 0.34, 0.22, 1.75, 2.12, 8, turn, color, None);
    mesh.frustum(point, 0.08, 0.08, 2.12, 2.2, 6, 0.0, color, None);
    mesh.frustum(point, 0.13, 0.14, 2.2, 2.4, 7, 0.0, color, None);
    mesh.frustum(point, 0.14, 0.05, 2.4, 2.55, 7, 0.0, color, None);
    floodlight(glow, point, BUST_HEIGHT);
}
