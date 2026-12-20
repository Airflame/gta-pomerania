//! A store's room: the tiled floor, the walls with their band of colour, the ceiling with its
//! strips of light, and the front seen from inside: frosted windows with the backs of their
//! posters, and the door.

use super::fitter::Fitter;
use super::plan::{Plan, CEILING};
use super::{Color, Store, DOOR_HALF_WIDTH, DOOR_TOP, GRAPHITE, GREEN, WHITE};
use crate::geometry::hash01;
use crate::render::{shade, Light};
use macroquad::math::{Vec2, Vec3};

/// The floor's tiles, m.
const TILE: f32 = 0.8;
/// The band round the walls, between these heights, and the skirting's height; both stand this
/// far off the wall, m.
const BAND: (f32, f32) = (2.53, 2.88);
const SKIRTING: f32 = 0.1;
const PROUD: f32 = 0.012;
/// The windows between their plinth and their top, this far in from the ends of their wall; the
/// bars between panes about this wide (half the bars' width), m.
const WINDOW: (f32, f32) = (0.4, 2.44);
const WINDOW_INSET: f32 = 0.15;
const PANE_WIDTH: f32 = 1.5;
const BAR_HALF_WIDTH: f32 = 0.035;
const FROSTED: Color = [206, 220, 218];
/// The backs of the posters on the windows: this share of their pane's width, between these
/// heights (m), on this share of the panes at least this wide (m).
const POSTER_BACK: Color = [232, 232, 226];
const POSTER_WIDTH: f32 = 0.7;
const POSTER: (f32, f32) = (0.95, 1.95);
const POSTER_SHARE: f32 = 0.6;
const MIN_POSTER_PANE: f32 = 0.8;
/// The stripe across the door, between these heights, m.
const DOOR_STRIPE: (f32, f32) = (1.05, 1.2);
/// The way out is written over the door at this height, in letters this high, m.
const EXIT_SIGN: (f32, f32) = (2.7, 0.15);
/// The strips of light under the ceiling: half their width, their length, how far they hang down,
/// and how far apart they are across and along the room, m.
const LAMP_HALF_WIDTH: f32 = 0.06;
const LAMP_LENGTH: f32 = 1.5;
const LAMP_DROP: f32 = 0.08;
const LAMP_SPACING: Vec2 = Vec2::new(2.3, 2.6);
const LAMP_COLOR: Color = [255, 252, 240];
/// Their light: from this far under them (m), this bright, reaching this far (m) in a cone of
/// this half angle (radians).
const LAMP_LIGHT_BELOW: f32 = 0.06;
const LAMP_BRIGHTNESS: f32 = 1.1;
const LAMP_RANGE: f32 = 8.0;
const LAMP_CONE: f32 = 1.3;

/// Builds the room and the walls round it.
pub(super) fn build(store: &Store, plan: &Plan, fitter: &mut Fitter) {
    floor(plan, fitter);
    walls(plan, fitter);
    front(store, plan, fitter);
    door(fitter);
    ceiling(plan, fitter);
}

/// The tiles, in the two colours of the store's look.
fn floor(plan: &Plan, fitter: &mut Fitter) {
    let columns = ((plan.near + plan.far) / TILE).ceil() as usize;
    let rows = (plan.depth / TILE).ceil() as usize;
    let corner = |column: usize, row: usize| Vec2::new((-plan.near + column as f32 * TILE).min(plan.far), (row as f32 * TILE).min(plan.depth));
    for row in 0..rows {
        for column in 0..columns {
            fitter.level(corner(column, row), corner(column + 1, row + 1), 0.0, shade(plan.look.floor[(row + column) % 2], Vec3::Y));
        }
    }
}

/// The side walls and the back wall, with their band and skirting; they are solid, and so is the
/// front.
fn walls(plan: &Plan, fitter: &mut Fitter) {
    let look = plan.look;
    let (near, far, depth) = (-plan.near, plan.far, plan.depth);
    let corners = [Vec2::new(near, 0.0), Vec2::new(near, depth), Vec2::new(far, depth), Vec2::new(far, 0.0)];
    for (index, inwards) in [Vec2::X, Vec2::NEG_Y, Vec2::NEG_X].into_iter().enumerate() {
        let (start, end) = (corners[index], corners[index + 1]);
        let off = inwards * PROUD;
        fitter.upright(start, end, (0.0, CEILING), inwards, look.wall);
        fitter.upright(start + off, end + off, BAND, inwards, look.band);
        fitter.upright(start + off, end + off, (0.0, SKIRTING), inwards, GRAPHITE);
    }
    for index in 0..4 {
        fitter.wall(corners[index], corners[(index + 1) % 4], CEILING);
    }
}

/// An upright part of the front from `span.0` to `span.1` along it, `off` the wall.
fn facing_in(fitter: &mut Fitter, span: (f32, f32), off: f32, heights: (f32, f32), color: Color) {
    fitter.upright(Vec2::new(span.0, off), Vec2::new(span.1, off), heights, Vec2::Y, color);
}

/// The wall the door is in, seen from inside, with its windows.
fn front(store: &Store, plan: &Plan, fitter: &mut Fitter) {
    let look = plan.look;
    facing_in(fitter, (-plan.near, plan.far), 0.0, (DOOR_TOP, CEILING), look.wall);
    facing_in(fitter, (-plan.near, plan.far), PROUD, BAND, look.band);
    for span in [(-plan.near, -DOOR_HALF_WIDTH), (DOOR_HALF_WIDTH, plan.far)] {
        facing_in(fitter, span, 0.0, (0.0, DOOR_TOP), look.wall);
        facing_in(fitter, span, PROUD, (0.0, SKIRTING), GRAPHITE);
    }
    for (from, to) in [(-plan.front_near, -DOOR_HALF_WIDTH), (DOOR_HALF_WIDTH, plan.front_far)] {
        let (from, to) = (from + WINDOW_INSET, to - WINDOW_INSET);
        let length = to - from;
        if length < BAR_HALF_WIDTH * 4.0 {
            continue;
        }
        facing_in(fitter, (from, to), PROUD, WINDOW, FROSTED);
        let panes = (length / PANE_WIDTH).round().max(1.0) as usize;
        let width = length / panes as f32;
        for index in 0..panes {
            let start = from + width * index as f32;
            if index > 0 {
                fitter.block(Vec2::new(start - BAR_HALF_WIDTH, 0.0), Vec2::new(start + BAR_HALF_WIDTH, 0.05), WINDOW, GRAPHITE);
            }
            if width > MIN_POSTER_PANE && hash01(store.position.x + start, store.position.y, 33) < POSTER_SHARE {
                let (middle, half) = (start + width * 0.5, width * POSTER_WIDTH * 0.5);
                facing_in(fitter, (middle - half, middle + half), PROUD * 2.0, POSTER, POSTER_BACK);
            }
        }
    }
}

/// The door seen from inside, and the sign over it.
fn door(fitter: &mut Fitter) {
    let (left, right) = (-DOOR_HALF_WIDTH, DOOR_HALF_WIDTH);
    facing_in(fitter, (left, right), 0.0, (0.0, DOOR_TOP), FROSTED);
    facing_in(fitter, (left, right), PROUD, DOOR_STRIPE, GREEN);
    for bar in [left + BAR_HALF_WIDTH, 0.0, right - BAR_HALF_WIDTH] {
        fitter.block(Vec2::new(bar - BAR_HALF_WIDTH, 0.0), Vec2::new(bar + BAR_HALF_WIDTH, 0.07), (0.0, DOOR_TOP), GRAPHITE);
    }
    fitter.block(Vec2::new(left, 0.0), Vec2::new(right, 0.1), (DOOR_TOP, DOOR_TOP + 0.06), GRAPHITE);
    fitter.letters(Vec2::new(0.0, PROUD), Vec2::Y, 2.0 * DOOR_HALF_WIDTH, EXIT_SIGN, "WYJŚCIE", WHITE);
}

/// The ceiling and its strips of light.
fn ceiling(plan: &Plan, fitter: &mut Fitter) {
    fitter.level(Vec2::new(-plan.near, 0.0), Vec2::new(plan.far, plan.depth), CEILING, plan.look.ceiling);
    let room = Vec2::new(plan.near + plan.far, plan.depth);
    let count = (room / LAMP_SPACING).round().max(Vec2::ONE);
    for row in 0..count.y as usize {
        for column in 0..count.x as usize {
            let middle = Vec2::new(-plan.near, 0.0) + room * (Vec2::new(column as f32, row as f32) + 0.5) / count;
            let half = Vec2::new(LAMP_HALF_WIDTH, LAMP_LENGTH * 0.5);
            fitter.lit_block(middle - half, middle + half, (CEILING - LAMP_DROP, CEILING), LAMP_COLOR);
            let lamp = fitter.at(middle, CEILING - LAMP_DROP - LAMP_LIGHT_BELOW);
            fitter.mesh.light(Light::downward(lamp, LAMP_COLOR, LAMP_BRIGHTNESS, LAMP_RANGE, LAMP_CONE));
        }
    }
}
