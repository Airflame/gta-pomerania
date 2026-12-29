//! The two views of the map: the minimap round the player, with the borders, and the full-screen
//! map, with the borders and the names of the places, lakes, rivers and streets; and what the
//! full-screen map shares with the other ones: the view, the title line and the attribution.

use super::borders::draw_borders;
use super::labels::{draw_texts, Occupied};
use super::places::PlaceNames;
use super::{Pose, View, TEXTURE_SIZE};
use crate::render::Renderer;
use crate::ui::hud::Hud;
use crate::ui::neon::{arrow, neon_rect, CYAN, PINK, PLAYER_ARROW};
use crate::ui::text_cache::key;
use crate::world::World;
use macroquad::prelude::*;

/// The minimap: a frame this wide around it, its background; the other vehicles as dots (kept
/// this far inside its edges), the player's arrow and the north mark.
const MINIMAP_FRAME: f32 = 4.0;
const MINIMAP_BACKGROUND: Color = Color::from_rgba(12, 6, 26, 230);
const DOT_RADIUS: f32 = 3.0;
const DOT_MARGIN: f32 = 3.0;
const MINIMAP_ARROW_SIZE: f32 = 9.0;
const NORTH_MARK_OFFSET: Vec2 = Vec2::new(-5.0, 18.0);
const NORTH_MARK_SIZE: f32 = 18.0;

/// The full-screen maps: the background of the main one, and the player's arrow.
const FULL_MAP_BACKGROUND: Color = Color::from_rgba(8, 4, 20, 235);
pub(super) const FULL_MAP_ARROW_SIZE: f32 = 12.0;
/// The Żabka stores and the other vehicles are on it from this many screen pixels per metre
/// (Koszalin about fills the screen): zoomed out further, their dots would cover the towns.
const STORES_SCALE: f32 = 0.12;
/// Names keep this far (pixels) around the player's arrow.
const PLAYER_CLEARANCE: f32 = 28.0;
/// The title, the help line after it (this far past its end) and the map data attribution.
const TITLE: &str = "Pomerania";
const TITLE_POSITION: Vec2 = Vec2::new(22.0, 58.0);
const TITLE_SIZE: f32 = 44.0;
const HELP: &str = "MAP  -  mouse wheel: zoom,  drag: pan,  right click: marker,  R: railway map,  M: close";
const HELP_GAP: f32 = 40.0;
const HELP_Y: f32 = 50.0;
const HELP_SIZE: f32 = 20.0;
pub(super) const ATTRIBUTION: &str = "Map data: © OpenStreetMap contributors (ODbL)";
const ATTRIBUTION_X: f32 = 20.0;
const ATTRIBUTION_ABOVE_BOTTOM: f32 = 16.0;
pub(super) const ATTRIBUTION_SIZE: f32 = 16.0;
const ATTRIBUTION_COLOR: Color = Color::from_rgba(200, 180, 230, 255);

impl Hud {
    /// The map around the player in a square at (`x`, `y`), `metres` from the centre to the edges,
    /// with the other vehicles as dots and the marker if it is in there.
    pub fn minimap(&mut self, renderer: &Renderer, (x, y, size): (f32, f32, f32), player: Pose, metres: f32, others: &[(Vec2, Color)], marker: Option<Vec2>) {
        let Pose { position: centre, heading } = player;
        let framed = size + 2.0 * MINIMAP_FRAME;
        draw_rectangle(x - MINIMAP_FRAME, y - MINIMAP_FRAME, framed, framed, MINIMAP_BACKGROUND);
        let scale = size / (metres * 2.0);
        let view = View { area: Rect::new(x, y, size, size), centre, pixels_per_metre: scale };
        if self.map.uses_vector(scale) {
            self.map.draw_vector(renderer, &view);
        } else {
            let texture_centre = self.map.to_texture(centre);
            let texture_radius = metres / self.map.size * TEXTURE_SIZE as f32;
            let source = Rect::new(texture_centre.x - texture_radius, texture_centre.y - texture_radius, texture_radius * 2.0, texture_radius * 2.0);
            draw_texture_ex(&self.map.texture, x, y, WHITE, DrawTextureParams { dest_size: Some(vec2(size, size)), source: Some(source), ..Default::default() });
        }
        draw_borders(&self.map.borders, &view);
        let half = size * 0.5;
        for (position, color) in others {
            let offset = (*position - centre) * scale;
            if offset.x.abs() < half - DOT_MARGIN && offset.y.abs() < half - DOT_MARGIN {
                draw_circle(x + half + offset.x, y + half + offset.y, DOT_RADIUS, *color);
            }
        }
        view.draw_minimap_marker(marker);
        arrow(vec2(x + half, y + half), heading, MINIMAP_ARROW_SIZE, PLAYER_ARROW);
        neon_rect(x - MINIMAP_FRAME, y - MINIMAP_FRAME, framed, framed, PINK);
        self.neon("N", x + half + NORTH_MARK_OFFSET.x, y + NORTH_MARK_OFFSET.y, NORTH_MARK_SIZE, CYAN);
    }

    /// The whole screen map, `zoom` times the size that fits the city on screen, centred `pan`
    /// metres from the player.
    pub fn full_map(&mut self, renderer: &Renderer, world: &World, player: Pose, (zoom, pan): (f32, Vec2), others: &[(Vec2, Color)], marker: Option<Vec2>) {
        let Pose { position: player, heading } = player;
        let view = self.full_screen_view(player + pan, zoom);
        let View { area: Rect { w: screen_w, h: screen_h, .. }, centre, pixels_per_metre } = view;
        draw_rectangle(0.0, 0.0, screen_w, screen_h, FULL_MAP_BACKGROUND);
        self.map.draw_base(renderer, &view);
        // the city and the towns are named first, then the lakes, then the other places; these
        // names and the player's arrow are drawn on top, and the other names keep clear of them
        let mut occupied = Occupied::default();
        let mut places = PlaceNames::default();
        for caption in self.captions(HELP) {
            occupied.reserve_box(caption);
            places.boxes.push(caption);
        }
        self.place_names(world, &view, true, &mut places, &mut occupied);
        let lakes = self.lake_names(world, &view, &mut occupied, &mut places.boxes);
        self.place_names(world, &view, false, &mut places, &mut occupied);
        let player_on_screen = view.to_screen(player);
        occupied.reserve(player_on_screen, player_on_screen, PLAYER_CLEARANCE);
        view.reserve_marker(marker, &mut occupied);
        // the borders and the other names are laid out and drawn again only when the view changes
        let layer = key((
            pixels_per_metre.to_bits(),
            centre.x.to_bits(),
            centre.y.to_bits(),
            player_on_screen.x.to_bits(),
            player_on_screen.y.to_bits(),
            screen_w.to_bits(),
            screen_h.to_bits(),
            marker.map(|marker| (marker.x.to_bits(), marker.y.to_bits())),
        ));
        let names = if self.cache.layer_is(layer) {
            Vec::new()
        } else {
            let mut names = lakes;
            names.extend(self.river_names(world, &view, &mut occupied));
            names.extend(self.street_names(world, &view, occupied));
            names
        };
        let borders = &self.map.borders;
        self.cache.draw_layer(layer, || {
            draw_borders(borders, &view);
            draw_texts(&names);
        });
        for place in &places.names {
            self.neon_in(place.face, &place.text, place.start.x, place.start.y, place.size, place.color);
        }
        for (position, color) in others {
            let at = view.to_screen(*position);
            draw_circle(at.x, at.y, DOT_RADIUS, *color);
        }
        view.draw_marker(marker);
        arrow(player_on_screen, heading, FULL_MAP_ARROW_SIZE, PLAYER_ARROW);
        self.draw_captions(HELP);
    }

    /// Is the full-screen map at `zoom` close enough for the dots (see `STORES_SCALE`)?
    pub fn full_map_shows_stores_and_vehicles(&self, zoom: f32) -> bool {
        self.map.full_map_scale(zoom) >= STORES_SCALE
    }

    /// The view of a full-screen map centred on `centre`, `zoom` times the size that fits the
    /// region on screen.
    pub(super) fn full_screen_view(&self, centre: Vec2, zoom: f32) -> View {
        View { area: Rect::new(0.0, 0.0, screen_width(), screen_height()), centre, pixels_per_metre: self.map.full_map_scale(zoom) }
    }

    /// The title of a full-screen map with the `help` line after it, and the attribution.
    pub(super) fn draw_captions(&mut self, help: &str) {
        self.neon_title(TITLE, TITLE_POSITION.x, TITLE_POSITION.y, TITLE_SIZE, PINK);
        let title_width = self.measure_title(TITLE, TITLE_SIZE);
        self.neon(help, HELP_GAP + title_width, HELP_Y, HELP_SIZE, CYAN);
        self.text(ATTRIBUTION, ATTRIBUTION_X, screen_height() - ATTRIBUTION_ABOVE_BOTTOM, ATTRIBUTION_SIZE, ATTRIBUTION_COLOR);
    }

    /// The boxes on screen of a full-screen map's title line and its attribution (see
    /// `draw_captions`), which the names keep out of.
    pub(super) fn captions(&self, help: &str) -> [Rect; 2] {
        let help_end = HELP_GAP + self.measure_title(TITLE, TITLE_SIZE) + self.measure(help, HELP_SIZE);
        let title = Rect::new(TITLE_POSITION.x, TITLE_POSITION.y - TITLE_SIZE, help_end - TITLE_POSITION.x, TITLE_SIZE);
        let attribution_y = screen_height() - ATTRIBUTION_ABOVE_BOTTOM;
        let attribution = Rect::new(ATTRIBUTION_X, attribution_y - ATTRIBUTION_SIZE, self.measure(ATTRIBUTION, ATTRIBUTION_SIZE), ATTRIBUTION_SIZE);
        [title, attribution]
    }
}
