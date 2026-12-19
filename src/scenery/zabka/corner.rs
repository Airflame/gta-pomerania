//! What stands in a store's corner by the window: a bar to eat at, a chest of ice cream, a stand
//! of newspapers or a bank of parcel lockers. The sizes inside the functions are those of the
//! models' parts, in metres.

use super::fitter::Fitter;
use super::furniture::{SCREEN, STEEL};
use super::plan::{Corner, Patch, Plan};
use super::{Color, Store, GRAPHITE, GREEN, WHITE};
use crate::geometry::hash01;
use crate::render::{shade, MATERIAL_TINT};
use crate::scenery::shapes::flat_disc;
use crate::world::pick;
use macroquad::math::{Vec2, Vec3};

const ICE_CREAMS: [Color; 5] = [[206, 70, 130], [240, 200, 60], [110, 60, 34], [90, 170, 210], [240, 240, 232]];
const PAPERS: [Color; 6] = [[236, 234, 224], [210, 50, 50], [240, 200, 70], [70, 130, 190], [230, 140, 180], [90, 160, 100]];
const LOCKER_FRAME: Color = [232, 190, 40];
const LOCKER_DOOR: Color = [206, 208, 206];

/// Builds what is in the corner, if the store has one.
pub(super) fn build(store: &Store, plan: &Plan, fitter: &mut Fitter) {
    let Some((patch, corner)) = plan.corner else { return };
    match corner {
        Corner::Seats => seats(plan, patch, fitter),
        Corner::IceCream => ice_cream(patch, fitter),
        Corner::Newspapers => newspapers(store, patch, fitter),
        Corner::ParcelLockers => parcel_lockers(patch, fitter),
    }
}

/// A bar along the window, with stools.
fn seats(plan: &Plan, patch: Patch, fitter: &mut Fitter) {
    let Patch { low, high } = patch;
    let top = 1.02;
    fitter.block(low, Vec2::new(high.x, low.y + 0.36), (top, top + 0.04), plan.look.worktop);
    fitter.level(low, Vec2::new(high.x, low.y + 0.36), top, shade(plan.look.worktop, Vec3::NEG_Y));
    for side in [low.x, high.x - 0.04] {
        fitter.block(Vec2::new(side, low.y), Vec2::new(side + 0.04, low.y + 0.3), (0.0, top), GRAPHITE);
    }
    let stools = (patch.size().x / 0.62).floor().max(1.0);
    for index in 0..stools as usize {
        let middle = Vec2::new(low.x + patch.size().x * (index as f32 + 0.5) / stools, high.y - 0.17);
        let foot = fitter.point(middle);
        fitter.mesh.frustum(foot, 0.17, 0.15, 0.0, 0.03, 12, 0.0, GRAPHITE, None);
        fitter.block(middle - 0.02, middle + 0.02, (0.03, 0.7), STEEL);
        fitter.mesh.frustum(foot, 0.14, 0.17, 0.68, 0.74, 12, 0.0, GREEN, None);
        flat_disc(&mut fitter.mesh, foot, 0.17, 0.74, 12, GREEN, MATERIAL_TINT);
    }
    fitter.solid(low, high, top);
}

/// A chest of ice cream under glass.
fn ice_cream(patch: Patch, fitter: &mut Fitter) {
    let (low, high) = (patch.low, Vec2::new(patch.high.x.min(patch.low.x + 1.7), patch.high.y));
    let length = high.x - low.x;
    fitter.block(low, high, (0.0, 0.82), WHITE);
    fitter.block(low - 0.01, high + 0.01, (0.82, 0.88), GRAPHITE);
    fitter.level(low + 0.06, high - 0.06, 0.884, [170, 206, 220]);
    let columns = ((length - 0.16) / 0.16) as usize;
    for row in 0..3 {
        for column in 0..columns {
            let corner = low + Vec2::new(0.08 + column as f32 * 0.16, 0.09 + row as f32 * 0.19);
            fitter.level(corner, corner + Vec2::new(0.13, 0.15), 0.89, ICE_CREAMS[(column + row * 2) % ICE_CREAMS.len()]);
        }
    }
    fitter.letters(Vec2::new(low.x + length * 0.5, high.y), Vec2::Y, length, (0.48, 0.22), "LODY", [40, 120, 200]);
    fitter.solid(low, high, 0.9);
}

/// A stand of newspapers against the window.
fn newspapers(store: &Store, patch: Patch, fitter: &mut Fitter) {
    let (low, high) = (patch.low, Vec2::new(patch.high.x.min(patch.low.x + 1.5), patch.low.y + 0.45));
    fitter.block(low, high, (0.0, 0.3), GRAPHITE);
    let columns = ((high.x - low.x) / 0.26).floor().max(1.0) as usize;
    let width = (high.x - low.x) / columns as f32;
    for row in 0..4 {
        // each row of papers stands over and behind the one before
        let (out, y) = (high.y - row as f32 * 0.09, 0.3 + row as f32 * 0.3);
        fitter.block(low, Vec2::new(high.x, out - 0.03), (y, y + 0.3), [92, 96, 98]);
        for column in 0..columns {
            let seed = hash01(store.position.x + column as f32, store.position.y + row as f32, 99);
            let paper = pick(&PAPERS, seed);
            let from = low.x + width * column as f32 + 0.02;
            let to = from + width - 0.04;
            fitter.upright(Vec2::new(from, out - 0.02), Vec2::new(to, out - 0.02), (y + 0.02, y + 0.27), Vec2::Y, paper);
            fitter.upright(Vec2::new(from, out - 0.016), Vec2::new(to, out - 0.016), (y + 0.2, y + 0.25), Vec2::Y, paper.map(|channel| channel / 3));
        }
    }
    fitter.solid(low, high, 1.5);
}

/// A bank of parcel lockers, with a screen in the middle.
fn parcel_lockers(patch: Patch, fitter: &mut Fitter) {
    let (low, high) = (patch.low, Vec2::new(patch.high.x, patch.low.y + 0.5));
    let top = 1.95;
    fitter.block(low, high, (0.0, top), LOCKER_FRAME);
    let columns = (patch.size().x / 0.45).floor().max(2.0) as usize;
    let width = patch.size().x / columns as f32;
    let face = high.y + 0.005;
    for column in 0..columns {
        let (from, to) = (low.x + width * column as f32 + 0.015, low.x + width * (column + 1) as f32 - 0.015);
        if column == columns / 2 {
            fitter.upright(Vec2::new(from, face), Vec2::new(to, face), (0.06, top - 0.06), Vec2::Y, GRAPHITE);
            fitter.lit_upright(Vec2::new(from + 0.05, face + 0.004), Vec2::new(to - 0.05, face + 0.004), (1.25, 1.65), SCREEN);
            continue;
        }
        for row in 0..7 {
            let y = 0.06 + row as f32 * 0.265;
            fitter.upright(Vec2::new(from, face), Vec2::new(to, face), (y, y + 0.245), Vec2::Y, LOCKER_DOOR);
        }
    }
    fitter.solid(low, high, top);
}
