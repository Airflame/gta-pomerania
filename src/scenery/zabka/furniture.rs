//! The counter with its till, roller grill and coffee machine, and the bottles and the menu behind
//! it. The sizes inside the functions are those of the models' parts, in metres.

use super::emblem::emblem;
use super::fitter::Fitter;
use super::plan::{Patch, Plan, CEILING, COUNTER_FROM_WALL};
use super::{Color, Store, GRAPHITE, GREEN, NEON_GREEN, WHITE};
use crate::geometry::hash01;
use crate::render::{shade, Light};
use crate::world::pick;
use macroquad::math::{Vec2, Vec3};

pub(super) const STEEL: Color = [176, 180, 184];
pub(super) const SCREEN: Color = [120, 214, 236];
/// The counter: its depth, its height and the worktop's thickness, m; nobody gets over it, as
/// far up as this over it.
const COUNTER_DEPTH: f32 = 0.65;
const COUNTER_HEIGHT: f32 = 0.95;
const WORKTOP: f32 = 0.04;
const OVER_COUNTER: f32 = 0.3;
/// The grill, the till and the coffee machine stand at these shares of the counter's length.
const GRILL_SHARE: f32 = 0.2;
const TILL_SHARE: f32 = 0.5;
const COFFEE_SHARE: f32 = 0.84;
const SAUSAGE: Color = [172, 78, 46];
const SWEETS: [Color; 5] = [[206, 40, 50], [240, 190, 40], [60, 120, 200], [120, 70, 160], [60, 160, 90]];
/// The cupboard behind the counter: its depth and height; over it shelves of bottles at these
/// heights, and the menu's lit boards between these, about this wide, m.
const CUPBOARD: (f32, f32) = (0.45, 0.95);
const BOTTLE_SHELVES: [f32; 3] = [0.95, 1.32, 1.69];
const MENU: (f32, f32) = (2.12, 2.78);
const BOARD_WIDTH: f32 = 1.15;
const MENU_WORDS: [&str; 5] = ["HOT DOG", "KAWA", "PANINI", "ZAPIEKANKA", "HERBATA"];
const MENU_COLORS: [Color; 4] = [[14, 96, 52], [150, 52, 36], [196, 130, 22], [40, 46, 48]];
const BOTTLE_COLORS: [Color; 6] = [[226, 232, 230], [120, 66, 24], [36, 84, 48], [196, 150, 60], [150, 34, 44], [60, 96, 150]];
/// Bottles are this big (half their width, height), their neck starting at this share of it, and
/// stand this far apart, m, so many of a kind side by side.
const BOTTLE: (f32, f32) = (0.035, 0.28);
const NECK_SHARE: f32 = 0.66;
const BOTTLE_SPACING: f32 = 0.11;
const BOTTLES_OF_A_KIND: usize = 3;
/// The warm lamp over the counter: how far under the ceiling (m), its colour, brightness, range
/// (m) and cone (radians).
const LAMP_DROP: f32 = 0.3;
const LAMP_COLOR: Color = [255, 214, 160];
const LAMP_BRIGHTNESS: f32 = 0.9;
const LAMP_RANGE: f32 = 6.0;
const LAMP_CONE: f32 = 1.1;

/// Builds the counter and what is behind it.
pub(super) fn build(store: &Store, plan: &Plan, fitter: &mut Fitter) {
    counter(store, plan, fitter);
    behind_counter(store, plan, fitter);
}

/// The counter and what stands on it, with the gap to the front wall closed off.
fn counter(store: &Store, plan: &Plan, fitter: &mut Fitter) {
    let look = plan.look;
    let Patch { low, high } = plan.counter;
    let (back, top) = (low.x + COUNTER_DEPTH, COUNTER_HEIGHT + WORKTOP);
    fitter.block(Vec2::new(low.x + 0.04, low.y), Vec2::new(back, high.y), (0.0, COUNTER_HEIGHT), look.counter);
    fitter.block(Vec2::new(low.x, low.y - 0.03), Vec2::new(back + 0.03, high.y + 0.03), (COUNTER_HEIGHT, top), look.worktop);
    fitter.level(low, Vec2::new(low.x + 0.04, high.y), COUNTER_HEIGHT, look.worktop);
    // the returns to the walls at its ends
    fitter.block(Vec2::new(back, high.y - 0.06), high, (0.0, top), look.counter);
    fitter.block(Vec2::new(low.x + 0.04, 0.0), Vec2::new(low.x + 0.1, low.y), (0.0, top), look.counter);
    // a tube of neon along its foot, and the emblem
    fitter.lit_block(Vec2::new(low.x + 0.025, low.y + 0.05), Vec2::new(low.x + 0.04, high.y - 0.05), (0.12, 0.15), NEON_GREEN);
    let length = plan.counter.size().y;
    let face = fitter.at(Vec2::new(low.x + 0.03, low.y + length * 0.5), 0.55);
    let right = fitter.viewers_right(Vec2::NEG_X);
    emblem(&mut fitter.mesh, face, right, 0.2, if look.counter == GREEN { WHITE } else { GREEN }, look.counter);
    fitter.solid(Vec2::new(low.x, 0.0), high, top + OVER_COUNTER);

    let middle_x = low.x + COUNTER_DEPTH * 0.5;
    grill(fitter, Vec2::new(middle_x, low.y + length * GRILL_SHARE), top);
    till(fitter, Vec2::new(middle_x, low.y + length * TILL_SHARE), top);
    coffee_machine(fitter, Vec2::new(middle_x + 0.06, low.y + length * COFFEE_SHARE), top);
    // little boxes of sweets by the till
    for index in 0..4 {
        let along = low.y + length * (TILL_SHARE + 0.1) + index as f32 * 0.13;
        fitter.block(Vec2::new(low.x + 0.05, along), Vec2::new(low.x + 0.2, along + 0.11), (top, top + 0.09), pick(&SWEETS, store.chance(90 + index)));
    }
}

/// The hot dog grill: sausages on steel rollers under a lit hood.
fn grill(fitter: &mut Fitter, middle: Vec2, top: f32) {
    let half = Vec2::new(0.22, 0.32);
    fitter.block(middle - half, middle + half, (top, top + 0.16), STEEL);
    for index in 0..6 {
        let across = -0.17 + index as f32 * 0.068;
        for (along, sausage) in [(-0.14, true), (0.14, index % 3 != 1)] {
            let foot = middle + Vec2::new(across, along);
            let (start, end) = (fitter.at(foot - Vec2::Y * 0.12, top + 0.185), fitter.at(foot + Vec2::Y * 0.12, top + 0.185));
            fitter.mesh.beam(start, end, 0.017, if sausage { SAUSAGE } else { STEEL });
        }
    }
    for corner in [Vec2::new(-1.0, -1.0), Vec2::new(1.0, -1.0), Vec2::new(1.0, 1.0), Vec2::new(-1.0, 1.0)] {
        let foot = middle + half * corner * 0.96;
        fitter.block(foot - 0.008, foot + 0.008, (top + 0.16, top + 0.42), STEEL);
    }
    fitter.lit_block(middle - half, middle + half, (top + 0.42, top + 0.44), [255, 214, 150]);
}

/// The till's two screens and the card reader.
fn till(fitter: &mut Fitter, middle: Vec2, top: f32) {
    fitter.block(middle - Vec2::new(0.1, 0.14), middle + Vec2::new(0.1, 0.14), (top, top + 0.06), GRAPHITE);
    fitter.block(middle - 0.025, middle + 0.025, (top + 0.06, top + 0.2), GRAPHITE);
    fitter.block(middle - Vec2::new(0.02, 0.19), middle + Vec2::new(0.02, 0.19), (top + 0.16, top + 0.44), GRAPHITE);
    for side in [-0.022, 0.022] {
        let face = middle + Vec2::X * side;
        fitter.lit_upright(face - Vec2::Y * 0.17, face + Vec2::Y * 0.17, (top + 0.18, top + 0.42), SCREEN);
    }
    let reader = middle + Vec2::new(-0.2, 0.28);
    fitter.block(reader - Vec2::new(0.06, 0.04), reader + Vec2::new(0.06, 0.04), (top, top + 0.07), GRAPHITE);
    fitter.lit_block(reader - Vec2::new(0.04, 0.03), reader + Vec2::new(0.01, 0.03), (top + 0.07, top + 0.074), NEON_GREEN);
}

/// The coffee machine, with a stack of cups beside it.
fn coffee_machine(fitter: &mut Fitter, middle: Vec2, top: f32) {
    let half = Vec2::new(0.22, 0.2);
    fitter.block(middle - half, middle + half, (top, top + 0.66), GRAPHITE);
    let face = middle - Vec2::X * (half.x + 0.004);
    fitter.lit_upright(face - Vec2::Y * 0.15, face + Vec2::Y * 0.15, (top + 0.4, top + 0.6), [255, 196, 120]);
    fitter.upright(face - Vec2::Y * 0.13, face + Vec2::Y * 0.13, (top + 0.04, top + 0.32), Vec2::NEG_X, [20, 20, 22]);
    fitter.block(face - Vec2::new(0.05, 0.03), face + Vec2::new(0.0, 0.03), (top + 0.28, top + 0.34), STEEL);
    let cups = fitter.point(middle + Vec2::new(-0.06, -0.32));
    fitter.mesh.frustum(cups, 0.035, 0.045, top, top + 0.34, 10, 0.0, GREEN, None);
}

/// The cupboard behind the counter, the bottles over it, and the menu.
fn behind_counter(store: &Store, plan: &Plan, fitter: &mut Fitter) {
    let look = plan.look;
    let (wall, start, end) = (plan.far, plan.counter.low.y - 0.3, plan.counter.high.y - 0.1);
    fitter.block(Vec2::new(wall - CUPBOARD.0, start), Vec2::new(wall, end), (0.0, CUPBOARD.1), look.counter);
    fitter.upright(Vec2::new(wall - 0.02, start), Vec2::new(wall - 0.02, end), (CUPBOARD.1, MENU.0), Vec2::NEG_X, GRAPHITE);
    for (shelf, y) in BOTTLE_SHELVES.into_iter().enumerate() {
        if shelf > 0 {
            fitter.block(Vec2::new(wall - 0.2, start), Vec2::new(wall - 0.02, end), (y - 0.025, y), look.worktop);
            fitter.level(Vec2::new(wall - 0.2, start), Vec2::new(wall - 0.02, end), y - 0.025, shade(look.worktop, Vec3::NEG_Y));
        }
        let count = ((end - start) / BOTTLE_SPACING) as usize;
        for index in 0..count {
            let kind = (index / BOTTLES_OF_A_KIND) as f32;
            let seed = hash01(store.position.x + kind * 7.0, store.position.y + shelf as f32, 95);
            let height = BOTTLE.1 * (0.8 + 0.25 * seed);
            let middle = Vec2::new(wall - 0.11, start + (index as f32 + 0.5) * BOTTLE_SPACING);
            let color = pick(&BOTTLE_COLORS, (seed * 5.7).fract());
            fitter.block(middle - BOTTLE.0, middle + BOTTLE.0, (y, y + height * NECK_SHARE), color);
            fitter.block(middle - BOTTLE.0 * 0.4, middle + BOTTLE.0 * 0.4, (y + height * NECK_SHARE, y + height), color);
        }
    }
    menu(store, (wall, start, end), fitter);
    let lamp = fitter.at(Vec2::new(wall - COUNTER_FROM_WALL + COUNTER_DEPTH, (start + end) * 0.5), CEILING - LAMP_DROP);
    fitter.mesh.light(Light::downward(lamp, LAMP_COLOR, LAMP_BRIGHTNESS, LAMP_RANGE, LAMP_CONE));
}

/// The menu's lit boards on the wall at `wall`, from `start` to `end` along it.
fn menu(store: &Store, (wall, start, end): (f32, f32, f32), fitter: &mut Fitter) {
    let boards = ((end - start) / BOARD_WIDTH).floor().max(1.0) as usize;
    let width = (end - start) / boards as f32;
    let (first_color, first_word) = ((store.chance(96) * MENU_COLORS.len() as f32) as usize, (store.chance(97) * MENU_WORDS.len() as f32) as usize);
    for index in 0..boards {
        let middle = Vec2::new(wall - 0.1, start + width * (index as f32 + 0.5));
        let color = MENU_COLORS[(index + first_color) % MENU_COLORS.len()];
        let half = Vec2::new(0.04, width * 0.5 - 0.03);
        fitter.lit_block(middle - half, middle + half, MENU, color);
        let front = middle - Vec2::X * half.x;
        fitter.letters(front, Vec2::NEG_X, width, (MENU.1 - 0.2, 0.16), MENU_WORDS[(index + first_word) % MENU_WORDS.len()], WHITE);
        // the lines of the list under it
        for line in 0..3 {
            let y = MENU.0 + 0.08 + line as f32 * 0.09;
            let reach = half.y * (0.55 + 0.35 * hash01(index as f32, line as f32, 98));
            let off = front - Vec2::X * 0.006;
            fitter.lit_upright(off - Vec2::Y * reach, off + Vec2::Y * reach, (y, y + 0.03), color.map(|channel| channel.saturating_add(90)));
        }
    }
}
