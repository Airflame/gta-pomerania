//! The compass at the top of the screen while playing: the half of the horizon ahead laid out as a
//! strip, with the points of the compass, and on it the marker set on the map with how far it is.

use super::hud::Hud;
use super::map::{draw_pin, MARKER_COLOR};
use super::neon::{arrow, CYAN, LAVENDER, PINK};
use super::METRES_PER_KM;
use crate::geometry::angle_between;
use macroquad::prelude::*;
use std::f32::consts::{FRAC_PI_2, PI};

/// The strip reaches this far to either side of straight ahead, rad.
const HALF_SPAN: f32 = FRAC_PI_2;
/// Its width as a share of the screen's (within limits, pixels), its top and its bottom.
const WIDTH_SHARE: f32 = 0.26;
const MIN_WIDTH: f32 = 220.0;
const MAX_WIDTH: f32 = 500.0;
const TOP: f32 = 8.0;
const BOTTOM: f32 = 36.0;
const BACKGROUND: Color = Color::new(0.05, 0.02, 0.10, 0.5);
/// It fades out over this share of its half width at either end; the letters do so in this many
/// steps (each strength is a picture of its own in the text cache).
const FADE_SHARE: f32 = 0.25;
const FADE_STEPS: f32 = 6.0;
/// The points of the compass: the letters and their headings, eighths of a turn from the east
/// towards the south. The first four are the main ones.
const POINTS: [(&str, f32); 8] = [("N", -2.0), ("E", 0.0), ("S", 2.0), ("W", 4.0), ("NE", -1.0), ("SE", 1.0), ("SW", 3.0), ("NW", -3.0)];
const MAIN_POINTS: usize = 4;
const EIGHTH_OF_TURN: f32 = PI / 4.0;
/// Their letters: the baseline, and the sizes of the main and the other ones.
const LETTERS_BASELINE: f32 = 27.0;
const MAIN_SIZE: f32 = 18.0;
const OTHER_SIZE: f32 = 13.0;
/// A tick at the bottom of the strip every so many radians, this long and thick, pixels.
const TICK_COUNT: usize = 24;
const TICK_LENGTH: f32 = 5.0;
const TICK_WIDTH: f32 = 1.5;
/// The notch at the top that marks straight ahead: half its width and its depth, pixels.
const NOTCH_HALF_WIDTH: f32 = 5.0;
const NOTCH_DEPTH: f32 = 5.0;
/// The marker's pin (its height), and in its place, when the marker is not ahead, an arrowhead at
/// the end of the strip on the side to turn to (its size); pixels.
const PIN_SIZE: f32 = 22.0;
const ARROW_SIZE: f32 = 9.0;
/// Letters this near the marker (pixels) make way for it.
const MARKER_CLEARANCE: f32 = 22.0;
/// How far the marker is, under it: the baseline and the size.
const DISTANCE_BASELINE: f32 = 52.0;
const DISTANCE_SIZE: f32 = 16.0;
/// Distances are rounded to this, from the second distance on to the third; m.
const NEAR_STEP: f32 = 1.0;
const FAR_FROM: f32 = 100.0;
const FAR_STEP: f32 = 10.0;

/// Which way the marker is from the player (a heading) and how far, m.
#[derive(Clone, Copy)]
pub struct MarkerBearing {
    pub heading: f32,
    pub distance: f32,
}

/// Where a heading is on the strip when looking along `ahead`: -1 at its left end, 0 straight
/// ahead, 1 at its right end, beyond them behind the player.
fn place_on_strip(heading: f32, ahead: f32) -> f32 {
    angle_between(ahead, heading) / HALF_SPAN
}

/// How strongly something at `place` on the strip is drawn: 1, falling to 0 at its ends.
fn strength(place: f32) -> f32 {
    ((1.0 - place.abs()) / FADE_SHARE).clamp(0.0, 1.0)
}

/// "85 m", "340 m" or "4.6 km".
fn distance_text(distance: f32) -> String {
    let step = if distance < FAR_FROM { NEAR_STEP } else { FAR_STEP };
    let rounded = (distance / step).round() * step;
    if rounded < METRES_PER_KM { format!("{rounded:.0} m") } else { format!("{:.1} km", distance / METRES_PER_KM) }
}

/// The background of the strip, clear at its ends.
fn draw_background(centre: f32, half_width: f32) {
    let columns = [(-1.0, 0.0), (FADE_SHARE - 1.0, 1.0), (1.0 - FADE_SHARE, 1.0), (1.0, 0.0)];
    let vertices = columns
        .iter()
        .flat_map(|&(place, share)| [TOP, BOTTOM].map(|y| Vertex::new(centre + place * half_width, y, 0.0, 0.0, 0.0, Color { a: BACKGROUND.a * share, ..BACKGROUND })))
        .collect();
    let indices = (0..columns.len() as u16 - 1).flat_map(|column| [0, 1, 2, 2, 1, 3].map(|corner| column * 2 + corner)).collect();
    draw_mesh(&Mesh { vertices, indices, texture: None });
}

impl Hud {
    /// The compass for a view along the heading `ahead`, with the marker if one is set.
    pub fn compass(&mut self, ahead: f32, marker: Option<MarkerBearing>) {
        let centre = (screen_width() * 0.5).round();
        let half_width = (screen_width() * WIDTH_SHARE).clamp(MIN_WIDTH, MAX_WIDTH) * 0.5;
        // (on whole pixels, so that the letters are not laid out anew for every small turn)
        let on_screen = |place: f32| (centre + place * half_width).round();
        draw_background(centre, half_width);
        for tick in 0..TICK_COUNT {
            let place = place_on_strip(tick as f32 / TICK_COUNT as f32 * 2.0 * PI, ahead);
            let x = on_screen(place);
            draw_line(x, BOTTOM - TICK_LENGTH, x, BOTTOM, TICK_WIDTH, Color { a: strength(place), ..LAVENDER });
        }
        let marker = marker.map(|marker| (place_on_strip(marker.heading, ahead), marker.distance));
        // (an arrowhead stays wholly on the strip)
        let furthest = 1.0 - ARROW_SIZE / half_width;
        let marker_x = marker.map(|(place, _)| on_screen(place.clamp(-furthest, furthest)));
        for (index, (letters, eighths)) in POINTS.into_iter().enumerate() {
            let place = place_on_strip(eighths * EIGHTH_OF_TURN, ahead);
            let strength = (strength(place) * FADE_STEPS).round() / FADE_STEPS;
            let x = on_screen(place);
            if strength == 0.0 || marker_x.is_some_and(|marker_x| (marker_x - x).abs() < MARKER_CLEARANCE) {
                continue;
            }
            let (size, color) = match index {
                0 => (MAIN_SIZE, PINK),
                1..MAIN_POINTS => (MAIN_SIZE, CYAN),
                _ => (OTHER_SIZE, LAVENDER),
            };
            self.neon_centred(letters, x, LETTERS_BASELINE, size, Color { a: strength, ..color });
        }
        draw_triangle(vec2(centre - NOTCH_HALF_WIDTH, TOP), vec2(centre + NOTCH_HALF_WIDTH, TOP), vec2(centre, TOP + NOTCH_DEPTH), WHITE);
        if let (Some((place, distance)), Some(x)) = (marker, marker_x) {
            if place.abs() <= furthest {
                draw_pin(vec2(x, BOTTOM), PIN_SIZE);
            } else {
                arrow(vec2(x, (TOP + BOTTOM) * 0.5), if place < 0.0 { PI } else { 0.0 }, ARROW_SIZE, MARKER_COLOR);
            }
            self.neon_centred(&distance_text(distance), x, DISTANCE_BASELINE, DISTANCE_SIZE, MARKER_COLOR);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_east_is_right_of_the_north_and_the_west_left() {
        let heading = |letters: &str| POINTS.iter().find(|(point, _)| *point == letters).expect("a point of the compass").1 * EIGHTH_OF_TURN;
        let north = heading("N");
        // (north is up on the map, where y points south)
        assert!(Vec2::from_angle(north).abs_diff_eq(vec2(0.0, -1.0), 1e-6));
        for (letters, place) in [("N", 0.0), ("NE", 0.5), ("E", 1.0), ("NW", -0.5), ("W", -1.0)] {
            assert!((place_on_strip(heading(letters), north) - place).abs() < 1e-5, "{letters}");
        }
        // looking south, across the turn from half a circle to minus half a circle
        assert!((place_on_strip(heading("SW"), heading("S")) - 0.5).abs() < 1e-5);
        assert!((place_on_strip(heading("SE"), heading("S")) + 0.5).abs() < 1e-5);
        assert!(place_on_strip(heading("N"), heading("S")).abs() > 1.0);
    }

    #[test]
    fn distances_are_rounded_and_turn_to_kilometres() {
        for (distance, text) in [(0.3, "0 m"), (84.6, "85 m"), (343.0, "340 m"), (994.0, "990 m"), (997.0, "1.0 km"), (4640.0, "4.6 km")] {
            assert_eq!(distance_text(distance), text);
        }
    }
}
