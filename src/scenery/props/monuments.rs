//! Fountains, memorials and lattice telecom masts.

use super::{METAL, STONE};
use crate::render::{to_3d, Light, MeshBuilder, MATERIAL_ADDITIVE, MATERIAL_POOL, MATERIAL_WATER, PLAIN_UV};
use crate::world::divide_color;
use macroquad::math::{Vec2, Vec3};
use std::f32::consts::{FRAC_PI_2, FRAC_PI_4, TAU};

const BASIN_RADIUS: f32 = 3.2;
const BASIN_RIM_HEIGHT: f32 = 0.6;
const BASIN_RIM_THICKNESS: f32 = 0.3;
const BASIN_SIDES: u32 = 12;
const BASIN_WATER_LEVEL: f32 = 0.5;
const BASIN_WATER_COLOR: [u8; 3] = [72, 112, 150];
/// The central column the jets rise from.
const COLUMN_BOTTOM_RADIUS: f32 = 0.4;
const COLUMN_TOP_RADIUS: f32 = 0.3;
const COLUMN_TOP: f32 = 1.6;
const COLUMN_SIDES: usize = 8;
/// Three lit jets, turned this far (radians) from one another, centred at this height.
const JET_COLORS: [[u8; 3]; 3] = [[60, 200, 255], [255, 80, 200], [60, 200, 255]];
const JET_TURN: f32 = 2.1;
const JET_HEIGHT: f32 = 2.6;
const JET_HALF_WIDTH: f32 = 0.9;
const JET_HALF_HEIGHT: f32 = 2.2;
const JET_DIVISOR: u8 = 2;
/// The water's glow, just above it.
const WATER_GLOW_HEIGHT: f32 = 0.56;
const WATER_GLOW_COLOR: [u8; 3] = [20, 60, 90];

/// A round fountain with a stone basin and lit jets.
pub(super) fn fountain(mesh: &mut MeshBuilder, glow: &mut MeshBuilder, point: Vec2) {
    let water_radius = BASIN_RADIUS - BASIN_RIM_THICKNESS;
    mesh.frustum(point, BASIN_RADIUS, BASIN_RADIUS, 0.0, BASIN_RIM_HEIGHT, BASIN_SIDES as usize, 0.0, STONE, None);
    mesh.frustum(point, water_radius, water_radius, 0.0, BASIN_RIM_HEIGHT, BASIN_SIDES as usize, 0.0, STONE, None);
    // water surface
    let centre = mesh.vertex_with_material(to_3d(point, BASIN_WATER_LEVEL), BASIN_WATER_COLOR, MATERIAL_WATER, PLAIN_UV);
    for side in 0..BASIN_SIDES {
        let angle = side as f32 / BASIN_SIDES as f32 * TAU;
        mesh.vertex_with_material(to_3d(point + Vec2::new(angle.cos(), angle.sin()) * water_radius, BASIN_WATER_LEVEL), BASIN_WATER_COLOR, MATERIAL_WATER, PLAIN_UV);
    }
    for side in 0..BASIN_SIDES {
        mesh.indices.extend_from_slice(&[centre, centre + 1 + side, centre + 1 + (side + 1) % BASIN_SIDES]);
    }
    mesh.frustum(point, COLUMN_BOTTOM_RADIUS, COLUMN_TOP_RADIUS, BASIN_WATER_LEVEL, COLUMN_TOP, COLUMN_SIDES, 0.0, STONE, None);
    for (index, color) in JET_COLORS.iter().enumerate() {
        let angle = index as f32 * JET_TURN;
        let sideways = Vec3::new(angle.cos(), 0.0, angle.sin()) * JET_HALF_WIDTH;
        glow.glow_fan(to_3d(point, JET_HEIGHT), sideways, Vec3::Y * JET_HALF_HEIGHT, divide_color(*color, JET_DIVISOR), MATERIAL_ADDITIVE);
    }
    glow.glow_fan(to_3d(point, WATER_GLOW_HEIGHT), Vec3::X * water_radius, Vec3::Z * water_radius, WATER_GLOW_COLOR, MATERIAL_ADDITIVE);
    /// The lit water's light, shining up from halfway out: its colour times this bright,
    /// reaching this far (m) in a cone of this half angle (radians).
    const WATER_LIGHT_BRIGHTNESS: f32 = 2.0;
    const WATER_LIGHT_RANGE: f32 = 8.0;
    const WATER_LIGHT_CONE: f32 = 1.2;
    let lit_water = to_3d(point + Vec2::X * (water_radius * 0.5), WATER_GLOW_HEIGHT);
    glow.light(Light::aimed(lit_water, Vec3::Y, WATER_GLOW_COLOR, WATER_LIGHT_BRIGHTNESS, WATER_LIGHT_RANGE, WATER_LIGHT_CONE));
}

const PLINTH_HALF_WIDTH: f32 = 1.0;
const PLINTH_HEIGHT: f32 = 0.5;
/// Plaques and memorial stones: a slab this wide, thick and high.
const SLAB_HALF_WIDTH: f32 = 0.6;
const SLAB_HALF_THICKNESS: f32 = 0.25;
const SLAB_TOP: f32 = 1.6;
const SLAB_COLOR: [u8; 3] = [150, 146, 156];
/// Obelisks: a four-sided shaft up to the pyramidion, which reaches the top.
const OBELISK_BOTTOM_RADIUS: f32 = 0.7;
const OBELISK_SHAFT_TOP_RADIUS: f32 = 0.45;
const OBELISK_SHAFT_TOP: f32 = 6.5;
const OBELISK_TOP: f32 = 7.3;
/// Statues: a pedestal, a bronze body and head.
const PEDESTAL_HALF_WIDTH: f32 = 0.6;
const PEDESTAL_TOP: f32 = 2.6;
const BRONZE: [u8; 3] = [90, 110, 96];
const STATUE_BODY_BOTTOM_RADIUS: f32 = 0.35;
const STATUE_BODY_TOP_RADIUS: f32 = 0.3;
const STATUE_SHOULDERS: f32 = 4.2;
const STATUE_HEAD_RADIUS: f32 = 0.2;
const STATUE_TOP: f32 = 4.6;
const STATUE_SIDES: usize = 6;
/// The floodlit glow around it.
const MEMORIAL_GLOW_HEIGHT: f32 = 3.0;
const MEMORIAL_GLOW_HALF_WIDTH: f32 = 2.0;
const MEMORIAL_GLOW_HALF_HEIGHT: f32 = 3.5;
const MEMORIAL_GLOW_COLOR: [u8; 3] = [40, 30, 60];

/// A memorial of the OSM `memorial` kind: a plaque or stone, else an obelisk or a statue on a
/// pedestal as `variant` (0..1) picks.
pub(super) fn memorial(mesh: &mut MeshBuilder, glow: &mut MeshBuilder, point: Vec2, variant: f32, kind: &str) {
    let plinth_half_size = Vec3::new(PLINTH_HALF_WIDTH, 0.0, PLINTH_HALF_WIDTH);
    mesh.cuboid(to_3d(point, 0.0) - plinth_half_size, to_3d(point, PLINTH_HEIGHT) + plinth_half_size, STONE, true);
    match kind {
        "plaque" | "stone" | "stolperstein" => {
            let slab_half_size = Vec3::new(SLAB_HALF_WIDTH, 0.0, SLAB_HALF_THICKNESS);
            mesh.cuboid(to_3d(point, PLINTH_HEIGHT) - slab_half_size, to_3d(point, SLAB_TOP) + slab_half_size, SLAB_COLOR, true);
        }
        _ if variant < 0.5 => {
            mesh.frustum(point, OBELISK_BOTTOM_RADIUS, OBELISK_SHAFT_TOP_RADIUS, PLINTH_HEIGHT, OBELISK_SHAFT_TOP, 4, FRAC_PI_4, STONE, None);
            mesh.frustum(point, OBELISK_SHAFT_TOP_RADIUS, 0.0, OBELISK_SHAFT_TOP, OBELISK_TOP, 4, FRAC_PI_4, STONE, None);
        }
        _ => {
            let pedestal_half_size = Vec3::new(PEDESTAL_HALF_WIDTH, 0.0, PEDESTAL_HALF_WIDTH);
            mesh.cuboid(to_3d(point, PLINTH_HEIGHT) - pedestal_half_size, to_3d(point, PEDESTAL_TOP) + pedestal_half_size, STONE, true);
            mesh.frustum(point, STATUE_BODY_BOTTOM_RADIUS, STATUE_BODY_TOP_RADIUS, PEDESTAL_TOP, STATUE_SHOULDERS, STATUE_SIDES, 0.0, BRONZE, None);
            mesh.frustum(point, STATUE_HEAD_RADIUS, STATUE_HEAD_RADIUS, STATUE_SHOULDERS, STATUE_TOP, STATUE_SIDES, 0.0, BRONZE, None);
        }
    }
    /// The floodlight on the memorial (from the south): in its hue times this bright.
    const MEMORIAL_LIGHT_BRIGHTNESS: f32 = 2.0;
    for axis in [Vec3::X, Vec3::Z] {
        glow.glow_fan(to_3d(point, MEMORIAL_GLOW_HEIGHT), axis * MEMORIAL_GLOW_HALF_WIDTH, Vec3::Y * MEMORIAL_GLOW_HALF_HEIGHT, MEMORIAL_GLOW_COLOR, MATERIAL_POOL);
    }
    let lit = to_3d(point, MEMORIAL_GLOW_HEIGHT);
    glow.light(Light::floodlight(lit, Vec3::Z, MEMORIAL_GLOW_HALF_WIDTH, MEMORIAL_GLOW_HALF_HEIGHT, 0.0, MEMORIAL_GLOW_COLOR, MEMORIAL_LIGHT_BRIGHTNESS));
}

/// The lattice's half width at the foot is this share of the mast's height, within limits; at
/// the top it is this share of that.
const LATTICE_BASE_SHARE: f32 = 0.055;
const LATTICE_MIN_BASE: f32 = 1.5;
const LATTICE_MAX_BASE: f32 = 6.0;
const LATTICE_TOP_TAPER: f32 = 0.3;
/// The lattice is built of sections this high, up to about this share of the height; an
/// antenna mast takes the rest.
const LATTICE_SECTION_HEIGHT: f32 = 6.0;
const LATTICE_HEIGHT_SHARE: f32 = 0.9;
/// Half widths of the legs, the horizontal braces and the diagonal braces.
const LEG_HALF_WIDTH: f32 = 0.14;
const BRACE_HALF_WIDTH: f32 = 0.06;
const DIAGONAL_HALF_WIDTH: f32 = 0.04;
/// Plain masts are grey; marked ones have red and white bands two sections high.
const PLAIN_MAST_COLOR: [u8; 3] = [150, 150, 160];
const MARKING_RED: [u8; 3] = [220, 40, 50];
const MARKING_WHITE: [u8; 3] = [236, 236, 240];
const SECTIONS_PER_BAND: i32 = 2;
/// The antenna platform on top of the lattice, overhanging it.
const PLATFORM_OVERHANG: f32 = 1.2;
const PLATFORM_THICKNESS: f32 = 0.4;
const ANTENNA_BOTTOM_RADIUS: f32 = 0.35;
const ANTENNA_TOP_RADIUS: f32 = 0.25;
const ANTENNA_SIDES: usize = 8;
/// Aviation lights at these shares of the height on marked masts (1 meaning just under the
/// top), at the top only on plain ones; on the antenna they stand this far out.
const MARKED_LIGHT_LEVELS: [f32; 3] = [0.35, 0.68, 1.0];
const PLAIN_LIGHT_LEVELS: [f32; 1] = [1.0];
const TOP_LIGHT_BELOW_TOP: f32 = 0.2;
const ANTENNA_LIGHT_RADIUS: f32 = 0.4;
const AVIATION_LIGHT_HALF_SIZE: f32 = 0.25;
const AVIATION_LIGHT_COLOR: [u8; 3] = [255, 30, 40];
/// Their halo reaches this far beyond the lattice, and this far up and down.
const AVIATION_HALO_REACH: f32 = 3.0;
const AVIATION_HALO_COLOR: [u8; 3] = [110, 8, 16];

/// A lattice telecom tower or mast of `height`. Tall ones (`marked`) get red-white bands and red
/// aviation lights at three levels; ordinary mobile-phone masts are plain grey with one light on
/// top.
pub(super) fn lattice_mast(mesh: &mut MeshBuilder, glow: &mut MeshBuilder, centre: Vec2, height: f32, marked: bool) {
    let base = (height * LATTICE_BASE_SHARE).clamp(LATTICE_MIN_BASE, LATTICE_MAX_BASE);
    let top = base * LATTICE_TOP_TAPER;
    let sections = (height * LATTICE_HEIGHT_SHARE / LATTICE_SECTION_HEIGHT).ceil() as i32;
    let lattice_top = sections as f32 * LATTICE_SECTION_HEIGHT;
    let half_width_at = |y: f32| base + (top - base) * (y / lattice_top);
    let corner_angle = |corner: i32| FRAC_PI_4 + corner as f32 * FRAC_PI_2;
    let corner = |index: i32, y: f32| {
        let half_width = half_width_at(y);
        let angle = corner_angle(index);
        Vec3::new(centre.x + angle.cos() * half_width, y, centre.y + angle.sin() * half_width)
    };
    for section in 0..sections {
        let (bottom, section_top) = (section as f32 * LATTICE_SECTION_HEIGHT, (section + 1) as f32 * LATTICE_SECTION_HEIGHT);
        let color = if !marked {
            PLAIN_MAST_COLOR
        } else if (section / SECTIONS_PER_BAND) % 2 == 0 {
            MARKING_RED
        } else {
            MARKING_WHITE
        };
        for index in 0..4 {
            let (foot, head) = (corner(index, bottom), corner(index, section_top));
            let (next_foot, next_head) = (corner(index + 1, bottom), corner(index + 1, section_top));
            mesh.beam(foot, head, LEG_HALF_WIDTH, color);
            mesh.beam(head, next_head, BRACE_HALF_WIDTH, color);
            mesh.beam(foot, next_head, DIAGONAL_HALF_WIDTH, color);
            mesh.beam(next_foot, head, DIAGONAL_HALF_WIDTH, color);
        }
    }
    // antenna platform and mast on top
    let platform_radius = top + PLATFORM_OVERHANG;
    mesh.frustum(centre, platform_radius, platform_radius, lattice_top, lattice_top + PLATFORM_THICKNESS, ANTENNA_SIDES, 0.0, METAL, None);
    mesh.frustum(centre, ANTENNA_BOTTOM_RADIUS, ANTENNA_TOP_RADIUS, lattice_top + PLATFORM_THICKNESS, height, ANTENNA_SIDES, 0.0, MARKING_WHITE, None);
    let levels: &[f32] = if marked { &MARKED_LIGHT_LEVELS } else { &PLAIN_LIGHT_LEVELS };
    for y in levels.iter().map(|&level| if level >= 1.0 { height - TOP_LIGHT_BELOW_TOP } else { height * level }) {
        let radius = if y < lattice_top { half_width_at(y) } else { ANTENNA_LIGHT_RADIUS };
        for index in 0..4 {
            let angle = corner_angle(index);
            let light = to_3d(centre + Vec2::new(angle.cos(), angle.sin()) * radius, y);
            mesh.glow_box(light - Vec3::splat(AVIATION_LIGHT_HALF_SIZE), light + Vec3::splat(AVIATION_LIGHT_HALF_SIZE), AVIATION_LIGHT_COLOR);
            glow.light(Light::beacon(light + Vec3::Y * (AVIATION_LIGHT_HALF_SIZE * 2.0), AVIATION_LIGHT_COLOR));
        }
        for axis in [Vec3::X, Vec3::Z] {
            glow.glow_fan(to_3d(centre, y), axis * (radius + AVIATION_HALO_REACH), Vec3::Y * AVIATION_HALO_REACH, AVIATION_HALO_COLOR, MATERIAL_ADDITIVE);
        }
    }
}
