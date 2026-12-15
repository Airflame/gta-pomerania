//! The names of places on the full-screen map, in neon: the city, the towns, the villages and,
//! once the map is zoomed in far enough to tell them apart, the districts of the city and the
//! towns, in a font of their own. Zoomed out, the city is named instead of its districts.

use super::labels::Occupied;
use super::View;
use crate::ui::hud::{Face, Hud};
use crate::ui::neon::{CYAN, LAVENDER};
use crate::world::{Place, PlaceKind, World};
use macroquad::prelude::*;

/// Places are named once they reach this many pixels from their centre, the biggest first, each
/// only clear of the names already there (by this many pixels).
const MIN_PLACE_RADIUS_PIXELS: f32 = 15.0;
const PLACE_NAME_PADDING: f32 = 4.0;
/// The districts are named from this many screen pixels per metre (the city about 450 pixels
/// across); the city up to this many (about 1200 pixels across: it fills the screen).
const DISTRICT_SCALE: f32 = 0.045;
const CITY_NAME_MAX_SCALE: f32 = 0.12;
/// Other names keep clear of a place name along its middle, this share of its size above the
/// baseline, by this share of its size.
const NAME_RAISE_SHARE: f32 = 0.33;
const NAME_CLEARANCE_SHARE: f32 = 1.2;
/// Hamlets are named fainter: this share of the colour's alpha.
const HAMLET_ALPHA: f32 = 0.75;

/// The place names laid out so far, and the boxes on screen that the next ones keep out of.
#[derive(Default)]
pub(super) struct PlaceNames {
    pub names: Vec<PlaceName>,
    pub boxes: Vec<Rect>,
}

/// A place name to draw: its text, the start of its baseline (screen) and how it looks.
pub(super) struct PlaceName {
    pub text: String,
    pub start: Vec2,
    pub width: f32,
    pub size: f32,
    pub color: Color,
    pub face: Face,
}

impl PlaceName {
    /// The segment along its middle and the room to keep round it, for `Occupied`.
    pub(super) fn reserved(&self) -> (Vec2, Vec2, f32) {
        let raise = vec2(0.0, -self.size * NAME_RAISE_SHARE);
        (self.start + raise, self.start + vec2(self.width, 0.0) + raise, self.size * NAME_CLEARANCE_SHARE)
    }
}

/// The size, colour and font of the name of a place of this kind.
fn style(kind: PlaceKind) -> (f32, Color, Face) {
    match kind {
        PlaceKind::City => (30.0, CYAN, Face::Hud),
        PlaceKind::Town => (22.0, CYAN, Face::Hud),
        PlaceKind::Village => (17.0, CYAN, Face::Hud),
        PlaceKind::Hamlet => (14.0, Color { a: CYAN.a * HAMLET_ALPHA, ..CYAN }, Face::Hud),
        PlaceKind::District => (16.0, LAVENDER, Face::District),
    }
}

/// Whether a place is named at this scale (screen pixels per metre).
fn named_at(place: &Place, pixels_per_metre: f32) -> bool {
    let big_enough = place.radius * pixels_per_metre >= MIN_PLACE_RADIUS_PIXELS;
    match place.kind {
        PlaceKind::City => big_enough && pixels_per_metre < CITY_NAME_MAX_SCALE,
        PlaceKind::District => big_enough && pixels_per_metre >= DISTRICT_SCALE,
        _ => big_enough,
    }
}

/// Whether a place is the city or a town (named before the lakes; the other places after them).
pub(super) fn is_settlement(kind: PlaceKind) -> bool {
    matches!(kind, PlaceKind::City | PlaceKind::Town)
}

impl Hud {
    /// Lays out the names of the places in the view that are (`settlements`) or are not the city
    /// and towns, the biggest places first, each clear of the boxes in `layout`; what they take
    /// up is added to it and reserved in `occupied`.
    pub(super) fn place_names(&self, world: &World, view: &View, settlements: bool, layout: &mut PlaceNames, occupied: &mut Occupied) {
        let mut places: Vec<&Place> = world.places.iter().filter(|place| is_settlement(place.kind) == settlements && named_at(place, view.pixels_per_metre)).collect();
        places.sort_by(|first, second| second.radius.total_cmp(&first.radius));
        for place in places {
            let at = view.to_screen(place.position);
            if !view.shows(at, 0.0) {
                continue;
            }
            let (size, color, face) = style(place.kind);
            let width = self.measure_in(face, &place.name, size);
            let name_box = Rect::new(at.x - width * 0.5, at.y - size, width, size);
            let padded = Rect::new(name_box.x - PLACE_NAME_PADDING, name_box.y - PLACE_NAME_PADDING, name_box.w + 2.0 * PLACE_NAME_PADDING, name_box.h + 2.0 * PLACE_NAME_PADDING);
            if layout.boxes.iter().any(|other| other.overlaps(&padded)) {
                continue;
            }
            layout.boxes.push(name_box);
            let name = PlaceName { text: place.name.clone(), start: vec2(at.x - width * 0.5, at.y), width, size, color, face };
            let (start, end, room) = name.reserved();
            occupied.reserve(start, end, room);
            layout.names.push(name);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_city_gives_way_to_its_districts() {
        let place = |kind: PlaceKind, radius: f32| Place { position: Vec2::ZERO, name: String::new(), radius, kind, in_koszalin: true };
        let (city, district, village) = (place(PlaceKind::City, 5000.0), place(PlaceKind::District, 1300.0), place(PlaceKind::Village, 1200.0));
        let zoomed_out = 0.015;
        assert!(named_at(&city, zoomed_out) && named_at(&village, zoomed_out));
        assert!(!named_at(&district, zoomed_out), "zoomed out, the city is named rather than its districts");
        assert!(named_at(&city, DISTRICT_SCALE) && named_at(&district, DISTRICT_SCALE), "both, in between");
        assert!(!named_at(&city, CITY_NAME_MAX_SCALE) && named_at(&district, CITY_NAME_MAX_SCALE), "only the districts, zoomed in");
    }
}
