//! The names of the lakes and rivers on the full-screen map, in the water font: a lake's name
//! along the lake once it fits inside it, a river's name along its bends beside it, repeated
//! along long rivers.

use super::labels::{along_path, MapText, Occupied};
use super::{View, MIN_ROAD_PIXELS};
use crate::ui::hud::{Face, Hud};
use crate::world::{LakeName, RiverName, World};
use macroquad::prelude::*;

/// Water is named in light blue, as maps traditionally do.
const WATER_NAME_COLOR: Color = Color::from_rgba(165, 222, 255, 255);
/// A lake's name is this share of the square root of its area high (in pixels), within these
/// sizes.
const LAKE_SIZE_SHARE: f32 = 0.1;
const MIN_LAKE_NAME_SIZE: f32 = 12.0;
const MAX_LAKE_NAME_SIZE: f32 = 24.0;
/// A lake's name keeps this share of its size clear of the shore all along its middle (which
/// keeps its ends clear of the shore too).
const LAKE_HALF_HEIGHT: f32 = 0.45;
/// The size of the names of rivers and of streams, pixels.
const RIVER_NAME_SIZE: f32 = 14.0;
const STREAM_NAME_SIZE: f32 = 12.0;
/// Streams are named from this many screen pixels per metre (rivers at any scale).
const STREAM_SCALE: f32 = 0.08;
/// A river's name is repeated every this many pixels along it; where it does not fit, it is
/// tried this share of that spacing further on and back.
const RIVER_NAME_SPACING: f32 = 500.0;
const RIVER_NAME_SHIFTS: [f32; 5] = [0.0, 0.15, -0.15, 0.3, -0.3];
/// The baseline of a river's name is this many pixels clear of the river's line (which is at
/// least `MIN_ROAD_PIXELS` wide).
const RIVER_NAME_GAP: f32 = 3.0;
/// At most this many river names are shown at once.
const MAX_RIVER_NAMES: usize = 150;

impl Hud {
    /// The names of the lakes in the view, the largest first, each clear of what is `occupied`
    /// and then reserved there; the boxes round them are added to `boxes`.
    pub(super) fn lake_names(&self, world: &World, view: &View, occupied: &mut Occupied, boxes: &mut Vec<Rect>) -> Vec<MapText> {
        world.water_names.lakes.iter().filter_map(|lake| self.lake_name(lake, view, occupied, boxes)).collect()
    }

    /// The names of the rivers in the view, the rivers before the streams, each clear of what is
    /// `occupied` and then reserved there.
    pub(super) fn river_names(&self, world: &World, view: &View, occupied: &mut Occupied) -> Vec<MapText> {
        let mut names = Vec::new();
        let mut river_names = 0;
        for river in &world.water_names.rivers {
            if river_names >= MAX_RIVER_NAMES {
                break;
            }
            if !river.major && view.pixels_per_metre < STREAM_SCALE {
                continue;
            }
            let (low, high) = view.world_bounds();
            if river.high.x < low.x || river.high.y < low.y || river.low.x > high.x || river.low.y > high.y {
                continue;
            }
            for glyphs in self.river_name(river, view, occupied) {
                names.extend(glyphs);
                river_names += 1;
            }
        }
        names
    }

    /// The name of a lake, if it fits in the lake in the view, clear of other names.
    fn lake_name(&self, lake: &LakeName, view: &View, occupied: &mut Occupied, boxes: &mut Vec<Rect>) -> Option<MapText> {
        let pixels_per_metre = view.pixels_per_metre;
        if lake.stretches.iter().all(|stretch| stretch.length * pixels_per_metre < MIN_LAKE_NAME_SIZE) {
            return None; // no name would fit
        }
        let size = (lake.area.sqrt() * pixels_per_metre * LAKE_SIZE_SHARE).clamp(MIN_LAKE_NAME_SIZE, MAX_LAKE_NAME_SIZE).round();
        let width = self.measure_in(Face::Water, &lake.name, size);
        let name_length = width / pixels_per_metre;
        let half_height = size * LAKE_HALF_HEIGHT / pixels_per_metre;
        let (stretch, middle) = lake.stretches.iter().find_map(|stretch| Some((stretch, stretch.fit(name_length, half_height)?)))?;
        let (centre, axis) = (view.to_screen(stretch.start + stretch.axis * middle), stretch.axis);
        if !view.shows(centre, 0.0) {
            return None;
        }
        let (start, end) = (centre - axis * (width * 0.5), centre + axis * (width * 0.5));
        if occupied.collides(start, end, size) {
            return None;
        }
        occupied.reserve(start, end, size);
        let across = vec2(-axis.y, axis.x) * (size * 0.5);
        let corners = [start - across, start + across, end - across, end + across];
        let (low, high) = corners.iter().fold((corners[0], corners[0]), |(low, high), corner| (low.min(*corner), high.max(*corner)));
        boxes.push(Rect::new(low.x, low.y, high.x - low.x, high.y - low.y));
        Some(MapText::straight(self.displayable_in(Face::Water, &lake.name), centre, axis, width, size, WATER_NAME_COLOR, self.font_of(Face::Water).cloned()))
    }

    /// The glyphs of each time a river's name is written along it in the view.
    fn river_name(&self, river: &RiverName, view: &View, occupied: &mut Occupied) -> Vec<Vec<MapText>> {
        let pixels_per_metre = view.pixels_per_metre;
        let size = if river.major { RIVER_NAME_SIZE } else { STREAM_NAME_SIZE };
        let font = self.font_of(Face::Water);
        let glyphs: Vec<(String, f32)> = self
            .displayable_in(Face::Water, &river.name)
            .chars()
            .map(|letter| {
                let letter = letter.to_string();
                let advance = measure_text(&letter, font, size as u16, 1.0).width;
                (letter, advance)
            })
            .collect();
        let half_name = glyphs.iter().map(|(_, advance)| advance).sum::<f32>() * 0.5 / pixels_per_metre;
        let raise = (river.half_width * pixels_per_metre).max(MIN_ROAD_PIXELS * 0.5) + RIVER_NAME_GAP;
        let spacing = RIVER_NAME_SPACING / pixels_per_metre;
        let length = river.length();
        let count = ((length / spacing).floor() as usize).max(1);
        let mut names = Vec::new();
        for index in 0..count {
            let middle = length * (index as f32 + 0.5) / count as f32;
            for shift in RIVER_NAME_SHIFTS {
                let along = middle + shift * spacing;
                if along - half_name < 0.0 || along + half_name > length || !view.shows(view.to_screen(river.point_at(along)), 0.0) {
                    continue;
                }
                // read left to right: walk the river against its flow where it flows west
                let ahead = view.to_screen(river.point_at(along + half_name)) - view.to_screen(river.point_at(along - half_name));
                let way = if ahead.x < 0.0 { -1.0 } else { 1.0 };
                let point_at = |offset: f32| view.to_screen(river.point_at(along + way * offset / pixels_per_metre));
                let Some(placed) = along_path(&glyphs, &point_at, raise, size, WATER_NAME_COLOR, font) else { continue };
                if placed.middles.iter().any(|middle| !view.shows(*middle, 0.0)) || occupied.path_collides(&placed.middles, size) {
                    continue;
                }
                occupied.reserve_path(&placed.middles, size);
                names.push(placed.glyphs);
                break;
            }
        }
        names
    }
}
