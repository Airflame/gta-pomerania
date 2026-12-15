//! Named places: Koszalin, the towns and villages around it, and the districts of the city and
//! the towns.

use crate::osm::MapData;
use crate::scenery::mielno;
use macroquad::math::Vec2;

/// What a place is, which decides how the map names it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PlaceKind {
    /// Koszalin
    City,
    Town,
    Village,
    /// hamlets, localities and single farms
    Hamlet,
    /// a part of a city or a town: a suburb, quarter or neighbourhood, or a housing estate
    District,
}

pub struct Place {
    pub position: Vec2,
    pub name: String,
    /// how far the place reaches, m
    pub radius: f32,
    pub kind: PlaceKind,
    /// a district of Koszalin (shown as "name, Koszalin") rather than a separate town or village
    pub in_koszalin: bool,
}

/// How far the city reaches from its centre, m. (Only the map uses it: the city is left out of
/// `place_at`, which names the district instead.)
const CITY_RADIUS: f32 = 5000.0;
/// Polish for a housing estate: places named so are districts of their town, whatever kind
/// OSM gives them (Karlino's estates are tagged as hamlets).
const ESTATE_PREFIX: &str = "Osiedle ";

/// The kind of place an OSM `place` value and its name make, and how far it reaches (m); None
/// for kinds that are not shown.
fn place_kind(kind: &str, name: &str) -> Option<(PlaceKind, f32)> {
    let (place_kind, radius) = match kind {
        "city" => (PlaceKind::City, CITY_RADIUS),
        "town" => (PlaceKind::Town, 2200.0),
        "suburb" | "quarter" => (PlaceKind::District, 1300.0),
        "neighbourhood" => (PlaceKind::District, 700.0),
        "village" => (PlaceKind::Village, 1200.0),
        "hamlet" | "locality" | "isolated_dwelling" => (PlaceKind::Hamlet, 500.0),
        _ => return None,
    };
    let estate = name.starts_with(ESTATE_PREFIX) && place_kind != PlaceKind::City && place_kind != PlaceKind::Town;
    Some((if estate { PlaceKind::District } else { place_kind }, radius))
}

pub(super) fn find_places(data: &MapData) -> Vec<Place> {
    let mut places = Vec::new();
    for feature in &data.points {
        let (Some(kind), Some(name)) = (feature.tags.get("place"), feature.tags.get("name")) else { continue };
        let Some((place_kind, radius)) = place_kind(kind, name) else { continue };
        let district = matches!(kind.as_str(), "suburb" | "quarter" | "neighbourhood");
        let in_city = feature.tags.get("is_in:city").is_some_and(|city| city == "Koszalin");
        // (Unieście and the osiedla of Mielno are parts of Mielno, not of Koszalin)
        let in_koszalin = (district || in_city) && !mielno::in_resort(feature.position);
        places.push(Place { position: feature.position, name: name.clone(), radius, kind: place_kind, in_koszalin });
    }
    places
}

/// The place `point` lies in, nearest relative to the places' sizes: (name, whether it is part
/// of Koszalin). The city itself is left out: inside it this names the district.
pub(super) fn place_at(places: &[Place], point: Vec2) -> Option<(&str, bool)> {
    places
        .iter()
        .filter(|place| place.kind != PlaceKind::City && place.position.distance(point) < place.radius)
        .min_by(|first, second| (first.position.distance(point) / first.radius).partial_cmp(&(second.position.distance(point) / second.radius)).unwrap())
        .map(|place| (place.name.as_str(), place.in_koszalin))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kinds_of_places() {
        assert_eq!(place_kind("city", "Koszalin"), Some((PlaceKind::City, CITY_RADIUS)));
        assert_eq!(place_kind("suburb", "Rokosowo"), Some((PlaceKind::District, 1300.0)));
        assert_eq!(place_kind("hamlet", "Osiedle Kolejowe"), Some((PlaceKind::District, 500.0)), "a housing estate is a district");
        assert_eq!(place_kind("hamlet", "Rosnowo-Osiedle"), Some((PlaceKind::Hamlet, 500.0)));
        assert_eq!(place_kind("village", "Mścice"), Some((PlaceKind::Village, 1200.0)));
        assert_eq!(place_kind("islet", "Wyspa"), None);
    }

    #[test]
    fn the_city_is_not_a_district() {
        let place = |name: &str, kind: PlaceKind, x: f32, radius: f32| Place { position: Vec2::new(x, 0.0), name: name.into(), radius, kind, in_koszalin: true };
        let places = [place("Koszalin", PlaceKind::City, 0.0, CITY_RADIUS), place("Rokosowo", PlaceKind::District, 3000.0, 1300.0)];
        assert_eq!(place_at(&places, Vec2::new(2500.0, 0.0)), Some(("Rokosowo", true)));
        assert_eq!(place_at(&places, Vec2::ZERO), None, "only the districts name where one is");
    }
}
