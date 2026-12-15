//! The street names of the full-screen map: along the streets, shown progressively as the map is
//! zoomed in.

use super::labels::{MapText, Occupied};
use super::View;
use crate::ui::hud::Hud;
use crate::world::{RoadKind, World};
use macroquad::prelude::*;

/// Names further off the screen than this are skipped, pixels.
const OFFSCREEN_MARGIN: f32 = 100.0;
/// The size (pixels) and colour of the names of major streets and of the others.
const MAJOR_NAME_SIZE: f32 = 15.0;
const MINOR_NAME_SIZE: f32 = 13.0;
const MAJOR_COLOR: Color = Color::from_rgba(255, 200, 235, 255);
const MINOR_COLOR: Color = Color::from_rgba(225, 240, 255, 255);
/// A street is named again only this far (pixels) from where it already is.
const SAME_NAME_SPACING: f32 = 320.0;
/// A name has to fit along this share of its straight stretch of street.
const FIT_SHARE: f32 = 0.95;
/// Names keep this many pixels clear of each other at their ends.
const END_PADDING: f32 = 3.0;
/// At most this many street names are shown at once.
const MAX_NAMES: usize = 500;

/// Screen pixels per metre from which the streets of a kind are named.
fn min_label_scale(kind: RoadKind) -> f32 {
    match kind {
        RoadKind::Major => 0.0,
        RoadKind::Minor | RoadKind::Living | RoadKind::Pedestrian => 0.18,
        RoadKind::Service => 0.6,
        _ => 1.3,
    }
}

impl Hud {
    /// Street names along the streets in the view, kept clear of each other and of what is
    /// `occupied`.
    pub(super) fn street_names(&self, world: &World, view: &View, mut occupied: Occupied) -> Vec<MapText> {
        let pixels_per_metre = view.pixels_per_metre;
        let mut shown: Vec<(u32, Vec2)> = Vec::new();
        let mut names = Vec::new();
        for label in &world.labels {
            if pixels_per_metre < min_label_scale(label.kind) {
                continue;
            }
            let centre = view.to_screen(label.position);
            if !view.shows(centre, OFFSCREEN_MARGIN) {
                continue;
            }
            let size = if label.kind == RoadKind::Major { MAJOR_NAME_SIZE } else { MINOR_NAME_SIZE };
            // the same street labelled nearby already?
            if shown.iter().any(|(name, at)| *name == label.name && at.distance(centre) < SAME_NAME_SPACING) {
                continue;
            }
            let name = &world.street_names[label.name as usize];
            let width = self.measure(name, size);
            if label.straight_length * pixels_per_metre < width * FIT_SHARE {
                continue; // does not fit along the street at this zoom
            }
            let mut direction = vec2(label.angle.cos(), label.angle.sin());
            if direction.x < 0.0 || (direction.x == 0.0 && direction.y < 0.0) {
                direction = -direction; // keep text readable (never upside down)
            }
            let (start, end) = (centre - direction * (width * 0.5 + END_PADDING), centre + direction * (width * 0.5 + END_PADDING));
            if occupied.collides(start, end, size) {
                continue;
            }
            occupied.reserve(start, end, size);
            shown.push((label.name, centre));
            let color = if label.kind == RoadKind::Major { MAJOR_COLOR } else { MINOR_COLOR };
            names.push(MapText::straight(self.displayable(name), centre, direction, width, size, color, self.font.clone()));
            if names.len() >= MAX_NAMES {
                break;
            }
        }
        names
    }
}
