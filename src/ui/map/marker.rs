//! The marker the player puts on the map: its pin, and what a click on a full-screen map does to
//! it.

use super::labels::Occupied;
use super::View;
use crate::ui::hud::Hud;
use crate::ui::neon::SUNSET;
use macroquad::prelude::*;

pub const MARKER_COLOR: Color = SUNSET;
/// Height of the pin on the full-screen maps and on the minimap, pixels.
const FULL_MAP_PIN_SIZE: f32 = 32.0;
const MINIMAP_PIN_SIZE: f32 = 20.0;
/// The head of the pin and the hole in it: their radii as shares of its height.
const HEAD_SHARE: f32 = 0.33;
const HOLE_SHARE: f32 = 0.13;
/// The dark edge round the pin, which is also the colour of the hole; pixels.
const EDGE_WIDTH: f32 = 2.0;
const EDGE_COLOR: Color = Color::from_rgba(16, 6, 32, 255);
/// A click this far (pixels) outside the pin still counts as one on it.
const CLICK_MARGIN: f32 = 4.0;

/// Draws a pin `size` pixels high whose point is at `tip`.
pub fn draw_pin(tip: Vec2, size: f32) {
    let radius = size * HEAD_SHARE;
    let head = tip - vec2(0.0, size - radius);
    draw_drop(head, radius + EDGE_WIDTH, (tip.y - head.y) / radius, EDGE_COLOR);
    draw_drop(head, radius, (tip.y - head.y) / radius, MARKER_COLOR);
    draw_circle(head.x, head.y, size * HOLE_SHARE, EDGE_COLOR);
}

/// A disc drawn out to a point `length` radii below its centre: the sides touch the disc.
fn draw_drop(centre: Vec2, radius: f32, length: f32, color: Color) {
    let down = 1.0 / length;
    let sideways = (1.0 - down * down).sqrt();
    let touching = |side: f32| centre + vec2(side * sideways, down) * radius;
    draw_circle(centre.x, centre.y, radius, color);
    draw_triangle(touching(-1.0), touching(1.0), centre + vec2(0.0, length * radius), color);
}

/// Whether a click is on the pin of the full-screen maps whose point is at `tip`.
fn is_on_pin(tip: Vec2, click: Vec2) -> bool {
    let radius = FULL_MAP_PIN_SIZE * HEAD_SHARE;
    let from_tip = click - tip;
    from_tip.x.abs() <= radius + CLICK_MARGIN && from_tip.y <= CLICK_MARGIN && from_tip.y >= -FULL_MAP_PIN_SIZE - CLICK_MARGIN
}

impl View {
    /// Where the marker is after a click in this view: gone if the click is on its pin, else at
    /// the point clicked.
    fn marker_after_click(self, marker: Option<Vec2>, click: Vec2) -> Option<Vec2> {
        match marker {
            Some(marker) if is_on_pin(self.to_screen(marker), click) => None,
            _ => Some(self.to_world(click)),
        }
    }

    /// Keeps the names on a full-screen map off the pin of the marker.
    pub(super) fn reserve_marker(self, marker: Option<Vec2>, occupied: &mut Occupied) {
        if let Some(marker) = marker {
            let tip = self.to_screen(marker);
            occupied.reserve(tip, tip - vec2(0.0, FULL_MAP_PIN_SIZE), FULL_MAP_PIN_SIZE * HEAD_SHARE * 2.0);
        }
    }

    /// Draws the pin of the marker on a full-screen map.
    pub(super) fn draw_marker(self, marker: Option<Vec2>) {
        if let Some(marker) = marker {
            draw_pin(self.to_screen(marker), FULL_MAP_PIN_SIZE);
        }
    }

    /// Draws the pin of the marker on the minimap, if the whole pin is inside it.
    pub(super) fn draw_minimap_marker(self, marker: Option<Vec2>) {
        let Some(marker) = marker else { return };
        let tip = self.to_screen(marker);
        let half_width = vec2(MINIMAP_PIN_SIZE * HEAD_SHARE, 0.0);
        let top = tip - vec2(0.0, MINIMAP_PIN_SIZE);
        if [tip, top - half_width, top + half_width].iter().all(|point| self.shows(*point, 0.0)) {
            draw_pin(tip, MINIMAP_PIN_SIZE);
        }
    }
}

impl Hud {
    /// Where the marker is after a click at `click` on a full-screen map, which shows the player
    /// at `player` at this zoom and pan (see `full_map`).
    pub fn marker_after_click(&self, player: Vec2, (zoom, pan): (f32, Vec2), marker: Option<Vec2>, click: Vec2) -> Option<Vec2> {
        self.full_screen_view(player + pan, zoom).marker_after_click(marker, click)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const VIEW: View = View { area: Rect { x: 0.0, y: 0.0, w: 1600.0, h: 900.0 }, centre: Vec2::new(3000.0, -500.0), pixels_per_metre: 0.25 };

    #[test]
    fn a_click_sets_the_marker_where_it_points() {
        let marker = VIEW.marker_after_click(None, vec2(900.0, 400.0)).expect("the marker is set");
        assert!(marker.abs_diff_eq(vec2(3400.0, -700.0), 1e-2), "{marker}");
        assert!(VIEW.to_screen(marker).abs_diff_eq(vec2(900.0, 400.0), 1e-2));
    }

    #[test]
    fn a_click_on_the_pin_removes_the_marker_and_one_beside_it_moves_it() {
        let marker = Some(VIEW.centre);
        let tip = VIEW.area.center();
        for on_pin in [tip, tip - vec2(0.0, FULL_MAP_PIN_SIZE * 0.5), tip - vec2(5.0, FULL_MAP_PIN_SIZE - 2.0)] {
            assert_eq!(VIEW.marker_after_click(marker, on_pin), None, "{on_pin}");
        }
        for beside in [tip + vec2(0.0, 20.0), tip + vec2(40.0, -10.0), tip - vec2(0.0, 60.0)] {
            assert_eq!(VIEW.marker_after_click(marker, beside), Some(VIEW.to_world(beside)), "{beside}");
        }
    }
}
