//! The borders of the powiats and gminas, drawn over the map as dashed neon lines whose dashes
//! keep their size on screen at any zoom, in colours no road of the map has: the powiats' bolder,
//! in orange, the gminas' finer, in pale amber.

use super::View;
use crate::geometry::bounds;
use crate::ui::neon::SUNSET;
use crate::world::World;
use macroquad::prelude::*;

/// A stretch of border and the box round it.
pub(super) struct BorderLine {
    /// of a powiat, else of a gmina only
    powiat: bool,
    points: Vec<Vec2>,
    low: Vec2,
    high: Vec2,
}

/// How a kind of border is drawn, in pixels: a soft glow under dashes of this length with gaps
/// of this length between them.
struct BorderStyle {
    color: Color,
    width: f32,
    glow_width: f32,
    glow_alpha: f32,
    dash: f32,
    gap: f32,
}

/// The borders of the powiats and of the gminas.
const POWIAT_BORDER: BorderStyle = BorderStyle { color: SUNSET, width: 2.4, glow_width: 8.0, glow_alpha: 0.18, dash: 12.0, gap: 6.0 };
const GMINA_BORDER: BorderStyle = BorderStyle { color: Color::new(1.0, 0.87, 0.62, 1.0), width: 1.4, glow_width: 5.0, glow_alpha: 0.12, dash: 5.0, gap: 4.0 };
/// The admin level of a powiat (OSM; a gmina's is 7).
const POWIAT_LEVEL: u8 = 6;
/// Points of a border closer on screen than this to the last one drawn are skipped, pixels.
const MIN_STEP_PIXELS: f32 = 2.0;
/// The dashes' alpha (the glow has its own).
const DASH_ALPHA: f32 = 0.95;

/// The borders of the world, the gminas' first, so that the powiats' are drawn over them.
pub(super) fn border_lines(world: &World) -> Vec<BorderLine> {
    let mut lines: Vec<BorderLine> = world
        .map2d
        .borders
        .iter()
        .map(|border| {
            let (low, high) = bounds(&border.points);
            BorderLine { powiat: border.level <= POWIAT_LEVEL, points: border.points.clone(), low, high }
        })
        .collect();
    lines.sort_by_key(|line| line.powiat);
    lines
}

/// Draws the borders that cross the view, clipped to it.
pub(super) fn draw_borders(borders: &[BorderLine], view: &View) {
    let (low, high) = view.world_bounds();
    for border in borders {
        if border.high.x < low.x || border.high.y < low.y || border.low.x > high.x || border.low.y > high.y {
            continue;
        }
        let style = if border.powiat { &POWIAT_BORDER } else { &GMINA_BORDER };
        let path = screen_path(&border.points, view);
        let glow = Color { a: style.glow_alpha, ..style.color };
        for pair in path.windows(2) {
            if let Some((start, end)) = clip(pair[0], pair[1], view.area) {
                draw_line(start.x, start.y, end.x, end.y, style.glow_width, glow);
            }
        }
        let dash_color = Color { a: DASH_ALPHA, ..style.color };
        for (start, end) in dashes(&path, style.dash, style.gap) {
            if let Some((start, end)) = clip(start, end, view.area) {
                draw_line(start.x, start.y, end.x, end.y, style.width, dash_color);
            }
        }
    }
}

/// A line of the world on screen, without the points that would add less than
/// `MIN_STEP_PIXELS` (the last point is always kept).
pub(super) fn screen_path(points: &[Vec2], view: &View) -> Vec<Vec2> {
    let mut path: Vec<Vec2> = Vec::new();
    for (index, point) in points.iter().enumerate() {
        let point = view.to_screen(*point);
        let last = index + 1 == points.len();
        if path.last().is_none_or(|previous| last || previous.distance(point) >= MIN_STEP_PIXELS) {
            path.push(point);
        }
    }
    path
}

/// The dashes along a path: `dash` long, `gap` apart, the pattern running on round its corners.
fn dashes(path: &[Vec2], dash: f32, gap: f32) -> Vec<(Vec2, Vec2)> {
    let period = dash + gap;
    let mut dashes = Vec::new();
    // how far into the pattern the start of the current segment is
    let mut phase = 0.0;
    for pair in path.windows(2) {
        let (start, end) = (pair[0], pair[1]);
        let length = start.distance(end);
        if length <= 0.0 {
            continue;
        }
        let direction = (end - start) / length;
        // the dash that runs on from the last segment, then the dashes that start on this one
        let mut dash_start = -phase;
        while dash_start < length {
            let (from, to) = (dash_start.max(0.0), (dash_start + dash).min(length));
            if to > from {
                dashes.push((start + direction * from, start + direction * to));
            }
            dash_start += period;
        }
        phase = (phase + length) % period;
    }
    dashes
}

/// The part of the segment inside `area` (Liang–Barsky), if any.
pub(super) fn clip(start: Vec2, end: Vec2, area: Rect) -> Option<(Vec2, Vec2)> {
    let delta = end - start;
    let (mut enter, mut leave) = (0.0f32, 1.0f32);
    // each side: how far the segment moves towards outside it, and how far inside it starts
    let sides = [(-delta.x, start.x - area.x), (delta.x, area.x + area.w - start.x), (-delta.y, start.y - area.y), (delta.y, area.y + area.h - start.y)];
    for (towards_outside, inside) in sides {
        if towards_outside == 0.0 {
            if inside < 0.0 {
                return None;
            }
            continue;
        }
        let crossing = inside / towards_outside;
        if towards_outside < 0.0 {
            enter = enter.max(crossing);
        } else {
            leave = leave.min(crossing);
        }
    }
    (enter < leave).then(|| (start + delta * enter, start + delta * leave))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dashes_run_on_round_corners() {
        let path = [vec2(0.0, 0.0), vec2(7.0, 0.0), vec2(7.0, 20.0)];
        let dashes = dashes(&path, 5.0, 5.0);
        let expected = [
            (vec2(0.0, 0.0), vec2(5.0, 0.0)),
            // the second dash starts at 10 along the path: 3 down the second segment
            (vec2(7.0, 3.0), vec2(7.0, 8.0)),
            (vec2(7.0, 13.0), vec2(7.0, 18.0)),
        ];
        assert_eq!(dashes.len(), expected.len(), "{dashes:?}");
        for ((start, end), (expected_start, expected_end)) in dashes.iter().zip(expected) {
            assert!(start.abs_diff_eq(expected_start, 1e-4) && end.abs_diff_eq(expected_end, 1e-4), "{dashes:?}");
        }
        // a dash cut by a corner goes on after it
        let cut = super::dashes(&[vec2(0.0, 0.0), vec2(3.0, 0.0), vec2(3.0, 10.0)], 5.0, 5.0);
        assert!(cut[1].0.abs_diff_eq(vec2(3.0, 0.0), 1e-4) && cut[1].1.abs_diff_eq(vec2(3.0, 2.0), 1e-4), "{cut:?}");
    }

    #[test]
    fn segments_are_clipped_to_the_view() {
        let area = Rect::new(0.0, 0.0, 100.0, 50.0);
        assert_eq!(clip(vec2(-50.0, 25.0), vec2(50.0, 25.0), area), Some((vec2(0.0, 25.0), vec2(50.0, 25.0))));
        assert_eq!(clip(vec2(10.0, 10.0), vec2(20.0, 20.0), area), Some((vec2(10.0, 10.0), vec2(20.0, 20.0))));
        assert_eq!(clip(vec2(-10.0, -10.0), vec2(-1.0, 60.0), area), None);
        assert_eq!(clip(vec2(50.0, -10.0), vec2(50.0, 60.0), area), Some((vec2(50.0, 0.0), vec2(50.0, 50.0))));
    }
}
