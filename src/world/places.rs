//! Named places: districts of Koszalin, towns and villages around it.

use crate::osm::MapData;
use crate::scenery::mielno;
use macroquad::math::Vec2;

pub struct Place {
    pub position: Vec2,
    pub name: String,
    /// how far the place reaches, m
    pub radius: f32,
    /// a district of Koszalin (shown as "name, Koszalin") rather than a separate town or village
    pub in_koszalin: bool,
}

/// How far a kind of place reaches, m; None for kinds that are not shown.
fn place_radius(kind: &str) -> Option<f32> {
    Some(match kind {
        "town" => 2200.0,
        "suburb" | "quarter" => 1300.0,
        "neighbourhood" => 700.0,
        "village" => 1200.0,
        "hamlet" | "locality" | "isolated_dwelling" => 500.0,
        _ => return None,
    })
}

pub(super) fn find_places(data: &MapData) -> Vec<Place> {
    let mut places = Vec::new();
    for feature in &data.points {
        let (Some(kind), Some(name)) = (feature.tags.get("place"), feature.tags.get("name")) else { continue };
        let Some(radius) = place_radius(kind) else { continue };
        let district = matches!(kind.as_str(), "suburb" | "quarter" | "neighbourhood");
        let in_city = feature.tags.get("is_in:city").is_some_and(|city| city == "Koszalin");
        // (Unieście and the osiedla of Mielno are parts of Mielno, not of Koszalin)
        let in_koszalin = (district || in_city) && !mielno::in_resort(feature.position);
        places.push(Place { position: feature.position, name: name.clone(), radius, in_koszalin });
    }
    places
}

/// The place `point` lies in, nearest relative to the places' sizes: (name, whether it is part
/// of Koszalin).
pub(super) fn place_at(places: &[Place], point: Vec2) -> Option<(&str, bool)> {
    places
        .iter()
        .filter(|place| place.position.distance(point) < place.radius)
        .min_by(|first, second| (first.position.distance(point) / first.radius).partial_cmp(&(second.position.distance(point) / second.radius)).unwrap())
        .map(|place| (place.name.as_str(), place.in_koszalin))
}
