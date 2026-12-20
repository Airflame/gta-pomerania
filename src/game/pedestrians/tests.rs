use super::*;
use crate::game::spawn_area::Place;
use crate::vehicle::{Vehicle, VehicleKind};
use crate::world::{Walkway, World};

/// A frame of the game, s.
const FRAME: f32 = 1.0 / 60.0;
/// The pavements of the test streets lie this far from their centre lines, m.
const INNER: f32 = 4.0;
const OUTER: f32 = 5.0;

fn way_to(to: u32) -> Walkway {
    Walkway { to, inner: INNER, outer: OUTER, lift: 0.3, crowd: 0.02 }
}

/// A street 100 m long to the east with another at its end, 100 m to the south, among `walls`.
fn streets(walls: Vec<(Vec2, Vec2)>) -> World {
    let ways = vec![(Vec2::ZERO, vec![way_to(1)]), (Vec2::new(100.0, 0.0), vec![way_to(0), way_to(2)]), (Vec2::new(100.0, 100.0), vec![way_to(1)])];
    World::for_tests(walls, Vec::new()).with_walkways(ways)
}

/// A car going `speed` to the east, its middle at `position`.
fn car(position: Vec2, speed: f32) -> Hazard {
    let mut vehicle = Vehicle::new(VehicleKind::Sedan, position, 0.0, 0.0, [1.0; 3], [0.0; 3]);
    vehicle.velocity = Vec2::new(speed, 0.0);
    Hazard::of(&vehicle).unwrap()
}

/// How far `point` is from the centre line of the nearer street.
fn from_centre(point: Vec2) -> f32 {
    let streets = [(Vec2::ZERO, Vec2::new(100.0, 0.0)), (Vec2::new(100.0, 0.0), Vec2::new(100.0, 100.0))];
    streets.map(|(start, end)| crate::geometry::closest_point_on_segment(point, start, end).0.distance(point)).into_iter().fold(f32::MAX, f32::min)
}

#[test]
fn people_keep_to_the_pavements_round_the_corner_and_back() {
    let world = streets(Vec::new());
    for _ in 0..20 {
        let mut person = Pedestrian::at(&world, Place { from: 0, edge: 0, distance: 10.0 }).unwrap();
        let mut furthest_south = 0.0f32;
        for _ in 0..(400.0 / FRAME) as usize {
            person.update(FRAME, &world, Danger::None);
            let distance = from_centre(person.position);
            // (the outside corner of the turn is further from both streets)
            assert!((INNER - 0.5..=OUTER * 1.5).contains(&distance), "{} is {distance} m from the street", person.position);
            furthest_south = furthest_south.max(person.position.y);
        }
        assert!(!person.lost && furthest_south > 95.0, "only came to {furthest_south}");
    }
}

#[test]
fn a_wall_across_the_pavement_turns_people_back() {
    let world = streets(vec![(Vec2::new(50.0, -20.0), Vec2::new(50.0, 20.0))]);
    // (nobody starts on an edge walled off)
    assert!(Pedestrian::at(&world, Place { from: 0, edge: 0, distance: 10.0 }).is_none());
    let mut person = Pedestrian::at(&world, Place { from: 1, edge: 1, distance: 50.0 }).unwrap();
    for _ in 0..(300.0 / FRAME) as usize {
        person.update(FRAME, &world, Danger::None);
        assert!(person.position.x > 50.0, "went through the wall");
    }
}

#[test]
fn people_wait_at_the_kerb_and_jump_out_of_the_way() {
    let north = Vec2::new(0.0, -1.0);
    let hazards = [car(Vec2::ZERO, 12.0)];
    // at the kerb, the car still 15 m away
    assert_eq!(danger(&hazards, Vec2::new(15.0, 2.5), 0.0, north), Danger::Wait);
    // walking along the road, or behind the car, or on a bridge over it
    assert_eq!(danger(&hazards, Vec2::new(15.0, 2.5), 0.0, Vec2::X), Danger::None);
    assert_eq!(danger(&hazards, Vec2::new(-15.0, 2.5), 0.0, north), Danger::None);
    assert_eq!(danger(&hazards, Vec2::new(15.0, 2.5), 6.0, north), Danger::None);
    // in front of it: off to the nearer side
    assert_eq!(danger(&hazards, Vec2::new(10.0, 0.5), 0.0, north), Danger::Dodge(Vec2::Y));
    assert_eq!(danger(&hazards, Vec2::new(10.0, -0.5), 0.0, north), Danger::Dodge(-Vec2::Y));
    // a car that has stopped lets them cross
    assert_eq!(danger(&[car(Vec2::ZERO, 0.0)], Vec2::new(5.0, 2.5), 0.0, north), Danger::None);
}

#[test]
fn a_fast_car_knocks_people_down_and_they_get_up() {
    let touching = Vec2::new(2.4, 0.1);
    let (push, knocked) = contact(&[car(Vec2::ZERO, 15.0)], touching, 0.0);
    assert!(push.x > 0.0);
    assert_eq!(knocked, Some(Vec2::new(15.0, 0.0)));
    // brushed by its side they are only pushed, as by a slow one in front
    let (push, knocked) = contact(&[car(Vec2::ZERO, 15.0)], Vec2::new(0.0, 1.1), 0.0);
    assert!(push.y > 0.0 && knocked.is_none());
    let (push, knocked) = contact(&[car(Vec2::ZERO, 1.5)], touching, 0.0);
    assert!(push.x > 0.0 && knocked.is_none());

    let world = streets(Vec::new());
    let mut person = Pedestrian::at(&world, Place { from: 0, edge: 0, distance: 10.0 }).unwrap();
    let start = person.position;
    let head = |person: &Pedestrian| person.root().transform_point3(Vec3::Y * 1.7).y;
    let standing = head(&person);
    person.knock_down(Vec2::new(15.0, 0.0));
    for _ in 0..60 {
        person.update(FRAME, &world, Danger::None);
    }
    assert!(person.is_down() && person.position.x > start.x + 2.0);
    assert!(head(&person) < 0.6, "the head is still {} m up", head(&person));
    for _ in 0..600 {
        person.update(FRAME, &world, Danger::None);
    }
    assert!(!person.is_down() && (head(&person) - standing).abs() < 0.05);
}

#[test]
fn fewer_people_are_out_at_night_and_in_the_rain() {
    assert!(share_out(13.0, 0.0) > share_out(21.5, 0.0) && share_out(21.5, 0.0) > share_out(3.0, 0.0));
    assert!(share_out(13.0, 1.0) < share_out(13.0, 0.0) * 0.5);
    // without a jump at midnight
    assert!((share_out(0.0, 0.0) - share_out(23.999, 0.0)).abs() < 0.01);
}
