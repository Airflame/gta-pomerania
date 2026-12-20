use super::*;
use crate::world::indoor::Interior;
use std::collections::HashSet;

/// A person is a circle this wide, its collisions tested this high above the feet, m.
const PERSON_RADIUS: f32 = 0.35;
const CHEST_HEIGHT: f32 = 0.5;
/// The floor is searched in steps of this, m.
const STEP: f32 = 0.2;

/// Stores all over, with fronts of all the sizes there are, the door at either end or between.
fn stores() -> Vec<Store> {
    let fronts = [(1.4, 1.4), (1.4, 3.2), (3.2, 1.4), (4.5, 4.5), (2.1, 4.9), (6.3, 2.7), (2.7, 6.3), (3.5, 3.5)];
    (0..120)
        .map(|index| {
            let position = Vec2::new(index as f32 * 173.0 - 9000.0, index as f32 * 67.3);
            let along = Vec2::from_angle(index as f32 * 0.7);
            let (before, after) = fronts[index % fronts.len()];
            let mut store = Store::for_tests("Koszalin", position);
            store.front = Front { along, out: -along.perp(), before, after, ..store.front };
            store
        })
        .collect()
}

/// The places (in steps from `start`) a person can walk to from there.
fn reached(interior: &Interior, start: Vec2) -> HashSet<(i32, i32)> {
    let place = |(column, row): (i32, i32)| start + Vec2::new(column as f32, row as f32) * STEP;
    let mut seen = HashSet::from([(0, 0)]);
    let mut open = vec![(0, 0)];
    while let Some(from) = open.pop() {
        for (across, down) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
            let to = (from.0 + across, from.1 + down);
            let end = interior.walk(place(from), place(to), PERSON_RADIUS, CHEST_HEIGHT);
            if !seen.contains(&to) && end.distance(place(to)) < STEP * 0.1 {
                seen.insert(to);
                open.push(to);
            }
        }
    }
    seen
}

#[test]
fn every_store_can_be_walked_from_the_door_to_the_portal() {
    for store in stores() {
        let (_, interior) = store.build();
        let start = store.front.door - store.front.out * 0.6;
        let places = reached(&interior, start);
        let near = |point: Vec2, reach: f32| places.iter().any(|(column, row)| (start + Vec2::new(*column as f32, *row as f32) * STEP).distance(point) < reach);
        assert!(near(store.portal().position, STEP), "the pad of {store:?} is reached");
        assert!(!near(store.assistant().position, 0.5), "nobody gets behind the counter of {store:?}");
        let outline = Plan::new(&store).outline();
        let outside = places.iter().filter(|(column, row)| !crate::geometry::point_in_polygon(start + Vec2::new(*column as f32, *row as f32) * STEP, &outline)).count();
        assert_eq!(outside, 0, "nobody gets through the walls of {store:?}");
        assert!(places.len() as f32 * STEP * STEP > 12.0, "there is room to walk in {store:?}");
    }
}

#[test]
fn a_front_is_on_every_piece_of_its_wall() {
    // (from 4 m before the door to 3 m after it, along x)
    let front = Store::for_tests("Koszalin", Vec2::ZERO).front;
    let on = |start: (f32, f32), end: (f32, f32)| front.is_on(start.into(), end.into());
    assert!(on((-10.0, 0.0), (10.0, 0.0)));
    assert!(on((2.0, 0.1), (10.0, 0.0)) && on((-10.0, 0.0), (-3.0, 0.0)), "the pieces its ends are on");
    assert!(!on((3.5, 0.0), (10.0, 0.0)), "not the next one");
    assert!(!on((2.0, 0.0), (2.0, 8.0)), "nor the wall round the corner");
}

#[test]
fn the_portal_faces_the_door() {
    for store in stores() {
        let portal = store.portal();
        let towards_door = store.front.door - portal.position;
        assert!(Vec2::from_angle(portal.heading).dot(towards_door.normalize()) > 0.99);
        let ring = store.portal_ring();
        assert!(ring.z_axis.truncate().dot(crate::render::to_3d(towards_door.normalize(), 0.0)) > 0.99, "the ring too");
    }
}

#[test]
fn stores_differ() {
    let plans: Vec<Plan> = stores().iter().map(Plan::new).collect();
    let kinds = |key: &dyn Fn(&Plan) -> String| plans.iter().map(key).collect::<HashSet<_>>().len();
    assert_eq!(kinds(&|plan| format!("{:?}", plan.look.counter)), 4, "every look is used");
    assert!(kinds(&|plan| format!("{:?}", plan.corner.map(|(_, corner)| corner))) >= 4, "and most of what stands by the window");
    assert!(kinds(&|plan| plan.racks.len().to_string()) >= 4, "with different numbers of shelves");
    assert!(kinds(&|plan| format!("{:.1}", plan.depth)) > 20, "in rooms of different sizes");
}

#[test]
fn a_store_is_the_same_whenever_it_is_built() {
    let store = &stores()[7];
    assert_eq!(Plan::new(store).racks, Plan::new(store).racks);
}
