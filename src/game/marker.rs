//! The marker the player puts on the map, and the compass that shows the way to it.

use super::Game;
use crate::ui::compass::MarkerBearing;
use macroquad::prelude::*;

impl Game {
    /// A right click on the full-screen map or the railway map: sets the marker there, or removes
    /// it when the click is on its pin.
    pub(super) fn click_marker(&mut self, click: Vec2) {
        let (player, _) = self.player_pose();
        self.marker = self.hud.marker_after_click(player, (self.map_zoom, self.map_pan), self.marker, click);
    }

    /// The heading in the world of a view from `eye` to `target` (a location has headings of its
    /// own, turned by the door the player came in by).
    pub(super) fn view_heading(&self, eye: Vec3, target: Vec3) -> f32 {
        let ahead = target - eye;
        let heading = ahead.z.atan2(ahead.x);
        self.entry_door().map_or(heading, |door| door.heading_in_world(heading))
    }

    /// Draws the compass for a view along `view_heading`, with the marker as seen by the player.
    pub(super) fn draw_compass(&mut self, view_heading: f32) {
        let (player, _) = self.player_pose();
        let marker = self.marker.map(|marker| {
            let way = marker - player;
            MarkerBearing { heading: way.y.atan2(way.x), distance: way.length() }
        });
        self.hud.compass(view_heading, marker);
    }
}
