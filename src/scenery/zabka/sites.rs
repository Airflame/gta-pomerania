//! Finding the stores on the map. A store is either a node with its name, somewhere in (or just
//! outside) the building it is in, or a whole building. Its front goes on the stretch of wall
//! near the node that faces a way to walk to it from, with nothing standing before it. A few
//! stores the map data does not have yet are listed here by hand, as a point in their building.

use super::front::Front;
use super::{Store, Stores, DOOR_HALF_WIDTH};
use crate::geometry::{self, hash01};
use crate::osm::{self, tag, MapData, Tags};
use crate::scenery::buildings::{normalise, out_normal};
use crate::world::{Place, PlaceKind, Site};
use macroquad::math::Vec2;

/// The names the stores go by on the map, in lower case (as misspelt there too; keep in sync with
/// `pbf2json`).
const NAMES: [&str; 3] = ["żabka", "žabka", "zabka"];
/// Stores missing from the map data: a point inside their building (latitude and longitude,
/// degrees), and their street and number.
const UNMAPPED: [(f64, f64, &str, &str); 1] = [
    // Polanów; a plain house in the map data (way 661928679)
    (54.121977, 16.691413, "Partyzancka", "12"),
];
/// A node belongs to a building at most this far away, m; buildings it is not inside of count as
/// this much further off.
const BUILDING_REACH: f32 = 14.0;
const OUTSIDE_PENALTY: f32 = 15.0;
/// Corners that stand at most this far off a straight wall do not divide it, m.
const STRAIGHT_TOLERANCE: f32 = 0.15;
/// Fronts are between these long, where the wall has room, this far from its ends; they are tried
/// this far apart along it, m.
const FRONT_WIDTHS: (f32, f32) = (6.4, 9.0);
const MIN_FRONT_WIDTH: f32 = 3.2;
const END_MARGIN: f32 = 0.15;
const TRIED_EVERY: f32 = 0.75;
/// Ground is free before a front where no building stands this far out of it, m: at the door, and
/// at its ends.
const FREE_BEFORE_DOOR: [f32; 4] = [0.8, 1.6, 2.4, 3.6];
const FREE_BEFORE_ENDS: [f32; 2] = [0.8, 2.0];
/// What speaks against a front, in metres further from the node: something standing before the
/// door (too much for any front) or an end of it, every metre to the nearest way (up to so
/// far, m), a way that is not a street, and every metre narrower than the narrowest.
const DOOR_BLOCKED: f32 = 200.0;
const END_BLOCKED: f32 = 15.0;
const WAY_WEIGHT: f32 = 0.5;
const WAY_REACH: f32 = 40.0;
const NO_STREET: f32 = 4.0;
const NARROW_WEIGHT: f32 = 2.0;
/// In a building that is all a store, the front keeps to the middle of its wall with this
/// weight.
const MIDDLE_WEIGHT: f32 = 0.3;
/// Stores whose doors are nearer to each other than this are one, m.
const SAME_STORE: f32 = 12.0;
/// The street a store without an address is named after is looked for this far out of its door, m.
const STREET_PROBE: f32 = 6.0;
/// Where the door is along the front (shares of it).
const DOOR_SHARES: [f32; 3] = [0.5, 0.3, 0.7];
/// Between the door and the ends of the front stays this much at least, m.
const BESIDE_DOOR: f32 = 0.45;

/// Is this one of the stores (or the building of one)?
fn is_store(tags: &Tags) -> bool {
    let name = tag(tags, "name").to_lowercase();
    tags.contains_key("shop") && NAMES.iter().any(|known| name.starts_with(known))
}

/// A place a front could go, and how much speaks against it (see `DOOR_BLOCKED`).
struct Candidate {
    front: Front,
    cost: f32,
    building: Vec2,
}

impl Stores {
    /// Finds the stores: first the buildings that are one, then the nodes, then those in
    /// `UNMAPPED`. `names` are the names of the streets (see `Roads::street_at`).
    pub fn find(data: &MapData, site: &Site, places: &[Place], names: &[String]) -> Stores {
        let mut stores = Stores::default();
        for area in data.areas.iter().filter(|area| area.tags.contains_key("building") && is_store(&area.tags)) {
            stores.add(best_front(site, &[&area.outer], None), &area.tags, site, places, names);
        }
        for node in data.points.iter().filter(|node| is_store(&node.tags)) {
            stores.add(front_near(site, node.position), &node.tags, site, places, names);
        }
        for (latitude, longitude, street, number) in UNMAPPED {
            let tags = Tags::from([("addr:street".to_string(), street.to_string()), ("addr:housenumber".to_string(), number.to_string())]);
            stores.add(front_near(site, osm::project(latitude, longitude)), &tags, site, places, names);
        }
        stores
    }

    /// Adds a store with its front at `candidate`, unless there is no place for it or it is there
    /// already.
    fn add(&mut self, candidate: Option<Candidate>, tags: &Tags, site: &Site, places: &[Place], names: &[String]) {
        let Some(Candidate { front, building, .. }) = candidate else { return };
        if self.list.iter().any(|store| store.position.distance(front.door) < SAME_STORE) {
            return;
        }
        let street = match (tag(tags, "addr:street"), tag(tags, "addr:housenumber")) {
            ("", _) => site.roads.street_at(front.door + front.out * STREET_PROBE).map(|name| names[name as usize].clone()),
            (street, "") => Some(street.to_string()),
            (street, number) => Some(format!("{street} {number}")),
        };
        let town = town_at(places, front.door).to_string();
        let address = street.unwrap_or_else(|| town.clone());
        self.list.push(Store { address, town, position: front.door, building, front });
    }
}

/// The town or village a point is in or nearest to, relative to their sizes.
fn town_at(places: &[Place], point: Vec2) -> &str {
    let share = |place: &Place| place.position.distance(point) / place.radius;
    places
        .iter()
        .filter(|place| matches!(place.kind, PlaceKind::City | PlaceKind::Town | PlaceKind::Village))
        .min_by(|place_a, place_b| share(place_a).total_cmp(&share(place_b)))
        .map_or("", |place| place.name.as_str())
}

/// The best front for a store with its node at `node`, on the buildings around it.
fn front_near(site: &Site, node: Vec2) -> Option<Candidate> {
    let reach = Vec2::splat(BUILDING_REACH);
    best_front(site, &site.footprints_near(node - reach, node + reach), Some(node))
}

/// The best front on the walls of `buildings` (their outlines in the map data) for a store with
/// its node at `node` (None: all of the building is the store), if there is any.
fn best_front(site: &Site, buildings: &[&[Vec2]], node: Option<Vec2>) -> Option<Candidate> {
    let mut best: Option<Candidate> = None;
    for outer in buildings {
        let Some((ring, _, _)) = normalise(outer, &[]) else { continue };
        let inside = node.is_none_or(|node| geometry::point_in_polygon(node, &ring));
        let ring = geometry::straighten(ring, STRAIGHT_TOLERANCE);
        for index in 0..ring.len() {
            let (start, end) = (ring[index], ring[(index + 1) % ring.len()]);
            let length = start.distance(end);
            if length < MIN_FRONT_WIDTH + 2.0 * END_MARGIN {
                continue;
            }
            let along = (end - start) / length;
            let seed = hash01(start.x, end.y, 71);
            let wanted = FRONT_WIDTHS.0 + (FRONT_WIDTHS.1 - FRONT_WIDTHS.0) * seed;
            let width = wanted.min(length - 2.0 * END_MARGIN);
            let room = length - 2.0 * END_MARGIN - width;
            let tries = (room / TRIED_EVERY).ceil() as usize + 1;
            for attempt in 0..tries {
                let from = END_MARGIN + if tries > 1 { room * attempt as f32 / (tries - 1) as f32 } else { 0.0 };
                let middle = start + along * (from + width * 0.5);
                let mut cost = cost_before(site, middle, along, out_normal(start, end), width) + (FRONT_WIDTHS.0 - width).max(0.0) * NARROW_WEIGHT;
                cost += match node {
                    Some(node) => middle.distance(node) + if inside { 0.0 } else { OUTSIDE_PENALTY },
                    None => (from - END_MARGIN - room * 0.5).abs() * MIDDLE_WEIGHT,
                };
                let building = outer.first().copied().unwrap_or_default();
                if cost < DOOR_BLOCKED && best.as_ref().is_none_or(|best| cost < best.cost) {
                    let before = (width * door_share(width, hash01(middle.x, middle.y, 72))).clamp(DOOR_HALF_WIDTH + BESIDE_DOOR, width - DOOR_HALF_WIDTH - BESIDE_DOOR);
                    let door = start + along * (from + before);
                    best = Some(Candidate { front: Front::new(door, along, out_normal(start, end), before, width - before), cost, building });
                }
            }
        }
    }
    best
}

/// Where along a front `width` long the door is, for a random `seed` (0..1).
fn door_share(width: f32, seed: f32) -> f32 {
    if width < FRONT_WIDTHS.0 { DOOR_SHARES[1 + (seed * 2.0) as usize % 2] } else { crate::world::pick(&DOOR_SHARES, seed) }
}

/// What stands before a front `width` long round `middle`, running `along` a wall facing `out`
/// speaks against it (see `DOOR_BLOCKED`).
fn cost_before(site: &Site, middle: Vec2, along: Vec2, out: Vec2, width: f32) -> f32 {
    let taken = |point: Vec2| site.in_building(point) || site.in_water(point);
    let mut cost = 0.0;
    if FREE_BEFORE_DOOR.iter().any(|distance| taken(middle + out * *distance)) {
        cost += DOOR_BLOCKED;
    }
    for side in [-0.5, 0.5] {
        if FREE_BEFORE_ENDS.iter().any(|distance| taken(middle + along * (side * width) + out * *distance)) {
            cost += END_BLOCKED;
        }
    }
    // (the ways are looked for from out before the front, so that those behind the building count
    // as further off)
    let probe = middle + out * STREET_PROBE;
    let way = site.roads.nearest(probe, WAY_REACH, |_| true).map_or(WAY_REACH, |(closest, ..)| closest.distance(probe));
    let street = site.roads.any_near(probe, WAY_REACH * 0.5, |kind| kind.street());
    cost + way * WAY_WEIGHT + if street { 0.0 } else { NO_STREET }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stores_are_known_by_their_names() {
        let tags = |pairs: &[(&str, &str)]| pairs.iter().map(|(key, value)| (key.to_string(), value.to_string())).collect::<Tags>();
        assert!(is_store(&tags(&[("shop", "convenience"), ("name", "Żabka")])));
        assert!(is_store(&tags(&[("shop", "convenience"), ("name", "Zabka Cafe")])));
        assert!(!is_store(&tags(&[("shop", "convenience"), ("name", "Groszek")])));
        assert!(!is_store(&tags(&[("place", "hamlet"), ("name", "Żabka")])), "a place of that name sells nothing");
    }

    #[test]
    fn towns_reach_by_their_size() {
        let place = |name: &str, kind: PlaceKind, x: f32, radius: f32| Place { position: Vec2::new(x, 0.0), name: name.into(), radius, kind, in_koszalin: false };
        let places = [place("Koszalin", PlaceKind::City, 0.0, 5000.0), place("Rokosowo", PlaceKind::District, 3000.0, 1300.0), place("Sianów", PlaceKind::Town, 9000.0, 2200.0)];
        assert_eq!(town_at(&places, Vec2::new(3000.0, 0.0)), "Koszalin", "not the district");
        assert_eq!(town_at(&places, Vec2::new(8000.0, 0.0)), "Sianów");
    }
}
