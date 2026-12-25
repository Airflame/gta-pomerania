use super::*;
use crate::game::OVERLAY_NEAR_PLANE;
use crate::vehicle::tests::{empty_world, parked, FRAME};
use crate::vehicle::Vehicle;
use crate::world::{Edge, World};
use macroquad::math::{Vec2, Vec3};
use std::f32::consts::PI;

const FULL_THROTTLE: DriveInput = DriveInput { throttle: 1.0, brake: 0.0, steering: 0.0, handbrake: false };
const COASTING: DriveInput = DriveInput { throttle: 0.0, brake: 0.0, steering: 0.0, handbrake: false };
const FULL_BRAKE: DriveInput = DriveInput { throttle: 0.0, brake: 1.0, steering: 0.0, handbrake: false };
/// Dry road.
const DRY: f32 = 1.0;

/// Drives `vehicle` with `input` for `seconds`; returns the largest impact speed.
fn drive_for(vehicle: &mut Vehicle, input: &DriveInput, seconds: f32, world: &World, traction: f32) -> f32 {
    let mut impact = 0.0f32;
    for _ in 0..(seconds / FRAME).round() as usize {
        impact = impact.max(vehicle.drive(input, FRAME, world, traction));
    }
    impact
}

/// Distance a car going `speed` covers until it stands still, braking with `traction`.
fn braking_distance(speed: f32, traction: f32) -> f32 {
    let world = empty_world();
    let mut car = parked(VehicleKind::Sedan, Vec2::ZERO, 0.0);
    car.velocity = Vec2::new(speed, 0.0);
    while car.speed() > 0.0 {
        car.drive(&FULL_BRAKE, FRAME, &world, traction);
    }
    car.position.x
}

#[test]
fn full_throttle_reaches_but_never_passes_top_speed() {
    let world = empty_world();
    for kind in CARS {
        let mut car = parked(kind, Vec2::ZERO, 0.0);
        let mut previous_speed = 0.0;
        for _ in 0..(90.0 / FRAME) as usize {
            car.drive(&FULL_THROTTLE, FRAME, &world, DRY);
            // (at top speed it hovers: a frame's pull past it, then drag below it)
            if previous_speed < kind.spec().max_speed * 0.99 {
                assert!(car.speed() >= previous_speed, "{kind:?} slowed down at full throttle");
            }
            // (the engine stops pulling once at top speed, so it may pass it by one frame's pull)
            assert!(car.speed() <= kind.spec().max_speed + kind.spec().acceleration * FRAME, "{kind:?} went {} m/s", car.speed());
            previous_speed = car.speed();
        }
        assert!(car.speed() > kind.spec().max_speed * 0.95, "{kind:?} only reached {} m/s", car.speed());
        // straight ahead, on the ground
        assert_eq!((car.heading, car.position.y, car.y), (0.0, 0.0, 0.0), "{kind:?}");
    }
}

#[test]
fn faster_cars_pull_away_from_slower_ones() {
    let world = empty_world();
    let speed_after = |kind: VehicleKind| {
        let mut car = parked(kind, Vec2::ZERO, 0.0);
        drive_for(&mut car, &FULL_THROTTLE, 5.0, &world, DRY);
        car.speed()
    };
    assert!(speed_after(VehicleKind::Sedan) > speed_after(VehicleKind::Hatchback));
    assert!(speed_after(VehicleKind::Hatchback) > speed_after(VehicleKind::Van));
    assert!(speed_after(VehicleKind::Van) > speed_after(VehicleKind::Bus));
}

#[test]
fn a_coasting_car_rolls_to_a_standstill_and_stays_there() {
    let world = empty_world();
    let mut car = parked(VehicleKind::Estate, Vec2::ZERO, 0.0);
    car.velocity = Vec2::new(15.0, 0.0);
    drive_for(&mut car, &COASTING, 120.0, &world, DRY);
    assert_eq!(car.speed(), 0.0);
    let resting = car.position;
    drive_for(&mut car, &COASTING, 10.0, &world, DRY);
    assert_eq!(car.position, resting, "a parked car crept");
}

#[test]
fn braking_stops_sooner_than_coasting() {
    let world = empty_world();
    let mut coasting = parked(VehicleKind::Sedan, Vec2::ZERO, 0.0);
    coasting.velocity = Vec2::new(20.0, 0.0);
    drive_for(&mut coasting, &COASTING, 3.0, &world, DRY);
    let braked = braking_distance(20.0, DRY);
    assert!(braked < coasting.position.x, "braking took {braked} m, coasting 3 s went only {} m", coasting.position.x);
    // 20 m/s at 15 m/s² is about 13 m
    assert!(braked > 10.0 && braked < 20.0, "braking from 20 m/s took {braked} m");
}

#[test]
fn slippery_roads_brake_and_pull_less() {
    let world = empty_world();
    let icy = 0.3;
    assert!(braking_distance(20.0, icy) > braking_distance(20.0, DRY) * 1.3);
    let speed_after = |traction: f32| {
        let mut car = parked(VehicleKind::Sedan, Vec2::ZERO, 0.0);
        drive_for(&mut car, &FULL_THROTTLE, 3.0, &world, traction);
        car.speed()
    };
    assert!(speed_after(icy) < speed_after(DRY));
}

#[test]
fn holding_the_brake_at_a_standstill_reverses_slowly() {
    let world = empty_world();
    for kind in CARS {
        let mut car = parked(kind, Vec2::ZERO, 0.0);
        drive_for(&mut car, &FULL_BRAKE, 20.0, &world, DRY);
        let reverse_speed = -car.speed();
        assert!(reverse_speed > 1.0, "{kind:?} does not reverse");
        assert!(reverse_speed < kind.spec().max_speed * 0.5, "{kind:?} reverses at {reverse_speed} m/s");
        assert!(car.position.x < 0.0, "{kind:?} went the wrong way");
        // the throttle brakes a reversing car before it drives off forwards
        drive_for(&mut car, &FULL_THROTTLE, 0.5, &world, DRY);
        assert!(car.speed() > -reverse_speed, "{kind:?}");
    }
}

#[test]
fn steering_right_turns_right_and_only_when_moving() {
    let world = empty_world();
    let right = DriveInput { steering: 1.0, ..FULL_THROTTLE };
    let mut standing = parked(VehicleKind::Sedan, Vec2::ZERO, 0.0);
    standing.drive(&DriveInput { throttle: 0.0, ..right }, FRAME, &world, DRY);
    assert_eq!(standing.heading, 0.0, "a car turned on the spot");
    assert!(standing.steering > 0.0, "the wheels turn even standing");

    let mut car = parked(VehicleKind::Sedan, Vec2::ZERO, 0.0);
    car.velocity = Vec2::new(10.0, 0.0);
    drive_for(&mut car, &right, 1.0, &world, DRY);
    // right of east is south, +y
    assert!(car.heading > 0.1 && car.position.y > 0.0, "heading {} at {}", car.heading, car.position);
    let mut left = parked(VehicleKind::Sedan, Vec2::ZERO, 0.0);
    left.velocity = Vec2::new(10.0, 0.0);
    drive_for(&mut left, &DriveInput { steering: -1.0, ..FULL_THROTTLE }, 1.0, &world, DRY);
    assert!((left.heading + car.heading).abs() < 1e-4, "left and right turns differ: {} vs {}", left.heading, car.heading);
}

#[test]
fn the_handbrake_slows_the_car_and_tightens_the_turn() {
    let world = empty_world();
    let turning = DriveInput { steering: 1.0, ..COASTING };
    let mut rolling = parked(VehicleKind::Hatchback, Vec2::ZERO, 0.0);
    let mut handbraked = parked(VehicleKind::Hatchback, Vec2::ZERO, 0.0);
    rolling.velocity = Vec2::new(15.0, 0.0);
    handbraked.velocity = rolling.velocity;
    drive_for(&mut rolling, &turning, 0.5, &world, DRY);
    drive_for(&mut handbraked, &DriveInput { handbrake: true, ..turning }, 0.5, &world, DRY);
    assert!(handbraked.velocity.length() < rolling.velocity.length() - 1.0);
    assert!(handbraked.heading > rolling.heading, "handbrake {} vs rolling {}", handbraked.heading, rolling.heading);
}

#[test]
fn grip_kills_a_sideways_slide() {
    let world = empty_world();
    let mut car = parked(VehicleKind::Sedan, Vec2::ZERO, 0.0);
    car.velocity = Vec2::new(10.0, 8.0);
    drive_for(&mut car, &COASTING, 1.0, &world, DRY);
    assert!(car.velocity.y.abs() < 0.01, "still sliding at {} m/s", car.velocity.y);
    // without grip it slides on
    let mut sliding = parked(VehicleKind::Sedan, Vec2::ZERO, 0.0);
    sliding.velocity = Vec2::new(10.0, 8.0);
    drive_for(&mut sliding, &COASTING, 1.0, &world, 0.0);
    assert!(sliding.velocity.y > 7.0, "{}", sliding.velocity.y);
}

#[test]
fn a_car_cannot_drive_through_a_wall() {
    let wall_x = 60.0;
    let world = World::for_tests(vec![(Vec2::new(wall_x, -30.0), Vec2::new(wall_x, 30.0))], Vec::new());
    for kind in CARS {
        let mut car = parked(kind, Vec2::ZERO, 0.0);
        let mut impact = 0.0f32;
        for _ in 0..(20.0 / FRAME) as usize {
            impact = impact.max(car.drive(&FULL_THROTTLE, FRAME, &world, DRY));
            let [front, _, _] = car.collision_circles();
            assert!(front.x + car.collision_radius() <= wall_x + 0.01, "{kind:?}'s front is at {} past the wall", front.x);
        }
        assert!(impact > 5.0, "{kind:?} hit the wall at only {impact} m/s");
    }
}

#[test]
fn the_traffic_mix_is_mostly_small_cars() {
    const DRAWS: usize = 20_000;
    let mut counts = [0usize; 8];
    for _ in 0..DRAWS {
        counts[random_kind().index()] += 1;
    }
    let share = |kind: VehicleKind| counts[kind.index()] as f32 / DRAWS as f32;
    assert!((share(VehicleKind::Hatchback) - 0.34).abs() < 0.03, "hatchbacks {}", share(VehicleKind::Hatchback));
    assert!((share(VehicleKind::Bus) - 0.04).abs() < 0.015, "buses {}", share(VehicleKind::Bus));
    for kind in crate::vehicle::aircraft::AIRCRAFT {
        assert_eq!(share(kind), 0.0, "{kind:?} in traffic");
    }
}

#[test]
fn underglow_is_off_or_a_neon_colour() {
    let mut lit = 0;
    for _ in 0..2000 {
        let glow = random_glow();
        if glow != [0.0; 3] {
            assert!(GLOW_COLORS.contains(&glow));
            lit += 1;
        }
    }
    assert!(lit > 500 && lit < 900, "{lit} of 2000 cars have an underglow");
}

// ---- traffic AI

/// Road speed and lane offset of the test roads (m/s, m).
const ROAD_SPEED: f32 = 10.0;
const LANE: f32 = 2.0;

fn edge_to(to: u32) -> Edge {
    Edge { to, speed: ROAD_SPEED, lane: LANE }
}

/// A two-way road through `points`, node by node.
fn two_way_road(points: &[Vec2]) -> Vec<(Vec2, Vec<Edge>)> {
    let last = points.len() as u32 - 1;
    points
        .iter()
        .enumerate()
        .map(|(index, point)| {
            let index = index as u32;
            let edges = [index.checked_sub(1), (index < last).then_some(index + 1)].into_iter().flatten().map(edge_to).collect();
            (*point, edges)
        })
        .collect()
}

/// A traffic car of `kind` leaving node `from` along its edge `edge`, `distance` along it.
fn traffic_car(world: &World, kind: VehicleKind, from: u32, edge: u32, distance: f32, speed: f32) -> Vehicle {
    let node = &world.road_graph.nodes[from as usize];
    let to = world.road_graph.nodes[node.edges[edge as usize].to as usize].position;
    let direction = (to - node.position).normalize();
    let position = node.position + direction * distance + Vec2::new(-direction.y, direction.x) * LANE;
    let mut car = parked(kind, position, direction.y.atan2(direction.x));
    car.traffic = Some(TrafficState { from_node: from, edge, next: None, distance, speed, stuck_time: 0.0 });
    car
}

/// Runs the traffic AI of `car` for `seconds`.
fn follow_for(car: &mut Vehicle, world: &World, seconds: f32, blocked: bool, caution: f32) {
    for _ in 0..(seconds / FRAME).round() as usize {
        car.follow_traffic(FRAME, world, blocked, caution, true);
    }
}

fn traffic_speed(car: &Vehicle) -> f32 {
    car.traffic.as_ref().unwrap().speed
}

/// A long straight road east along the x axis.
fn straight_road() -> World {
    World::for_tests(Vec::new(), two_way_road(&[Vec2::ZERO, Vec2::new(1000.0, 0.0), Vec2::new(2000.0, 0.0)]))
}

#[test]
fn traffic_keeps_to_the_right_lane_at_the_road_speed() {
    let world = straight_road();
    let mut car = traffic_car(&world, VehicleKind::Sedan, 0, 0, 0.0, 0.0);
    follow_for(&mut car, &world, 10.0, false, 1.0);
    assert!((traffic_speed(&car) - ROAD_SPEED).abs() < 1e-3, "speed {}", traffic_speed(&car));
    // heading east, the right lane is south of the centre line (+y)
    assert!((car.position.y - LANE).abs() < 0.05, "lane offset {}", car.position.y);
    assert!(car.heading.abs() < 0.01, "heading {}", car.heading);
    assert!((car.speed() - ROAD_SPEED).abs() < 0.2, "velocity {}", car.velocity);
    assert!(car.position.x > 50.0);
}

#[test]
fn bad_weather_and_heavy_vehicles_drive_slower() {
    let world = straight_road();
    let cruise = |kind: VehicleKind, caution: f32| {
        let mut car = traffic_car(&world, kind, 0, 0, 0.0, 0.0);
        follow_for(&mut car, &world, 15.0, false, caution);
        traffic_speed(&car)
    };
    let sedan = cruise(VehicleKind::Sedan, 1.0);
    assert!((cruise(VehicleKind::Sedan, 0.5) - sedan * 0.5).abs() < 1e-3);
    assert!(cruise(VehicleKind::Van, 1.0) < sedan);
    assert!(cruise(VehicleKind::Bus, 1.0) < cruise(VehicleKind::Van, 1.0));
}

#[test]
fn blocked_traffic_stops_then_pushes_on() {
    let world = straight_road();
    let mut car = traffic_car(&world, VehicleKind::Hatchback, 0, 0, 0.0, ROAD_SPEED);
    follow_for(&mut car, &world, 3.0, true, 1.0);
    assert_eq!(traffic_speed(&car), 0.0, "it did not stop for what blocks it");
    let stopped_at = car.position;
    follow_for(&mut car, &world, 1.0, true, 1.0);
    assert!(car.position.distance(stopped_at) < 0.01, "it crept on while blocked");
    // held up long enough, it pushes on
    follow_for(&mut car, &world, 5.0, true, 1.0);
    assert!(traffic_speed(&car) > 0.0, "it waits forever");
    // and once clear, its wait is forgotten
    follow_for(&mut car, &world, FRAME, false, 1.0);
    assert_eq!(car.traffic.as_ref().unwrap().stuck_time, 0.0);
}

#[test]
fn traffic_stops_at_a_one_way_dead_end() {
    let world = World::for_tests(Vec::new(), vec![(Vec2::ZERO, vec![edge_to(1)]), (Vec2::new(60.0, 0.0), Vec::new())]);
    let mut car = traffic_car(&world, VehicleKind::Sedan, 0, 0, 0.0, ROAD_SPEED);
    follow_for(&mut car, &world, 30.0, false, 1.0);
    let traffic = car.traffic.as_ref().unwrap();
    assert_eq!((traffic.from_node, traffic.speed), (0, 0.0));
    assert!(car.position.distance(Vec2::new(60.0, LANE)) < 0.1, "stopped at {}", car.position);
}

#[test]
fn traffic_turns_around_at_the_end_of_a_two_way_road() {
    let world = World::for_tests(Vec::new(), two_way_road(&[Vec2::ZERO, Vec2::new(60.0, 0.0)]));
    let mut car = traffic_car(&world, VehicleKind::Sedan, 0, 0, 0.0, ROAD_SPEED);
    let mut slowest_near_the_end = f32::MAX;
    for _ in 0..(10.0 / FRAME) as usize {
        car.follow_traffic(FRAME, &world, false, 1.0, true);
        if car.traffic.as_ref().unwrap().from_node == 0 && car.position.x > 50.0 {
            slowest_near_the_end = slowest_near_the_end.min(traffic_speed(&car));
        }
    }
    assert!(slowest_near_the_end < ROAD_SPEED * 0.6, "it took the U-turn at {slowest_near_the_end} m/s");
    assert_eq!(car.traffic.as_ref().unwrap().from_node, 1, "it did not turn around");
    // now heading west, in the lane on the other side
    assert!((car.heading.abs() - PI).abs() < 0.05, "heading {}", car.heading);
    assert!((car.position.y + LANE).abs() < 0.1, "lane offset {}", car.position.y);
}

#[test]
fn at_a_junction_traffic_never_turns_back_and_mostly_goes_straight_on() {
    // west 0 - junction 1 - east 2, and a side road south 3
    let junction = Vec2::new(100.0, 0.0);
    let mut roads = two_way_road(&[Vec2::ZERO, junction, Vec2::new(200.0, 0.0)]);
    roads[1].1.push(edge_to(3));
    roads.push((Vec2::new(100.0, 100.0), vec![edge_to(1)]));
    let world = World::for_tests(Vec::new(), roads);
    let mut chosen = [0usize; 4];
    for _ in 0..400 {
        let mut car = traffic_car(&world, VehicleKind::Sedan, 0, 0, 95.0, ROAD_SPEED);
        while car.traffic.as_ref().unwrap().from_node == 0 {
            car.follow_traffic(FRAME, &world, false, 1.0, true);
        }
        let traffic = car.traffic.as_ref().unwrap();
        assert_eq!(traffic.from_node, 1);
        chosen[world.road_graph.nodes[1].edges[traffic.edge as usize].to as usize] += 1;
    }
    assert_eq!(chosen[0], 0, "a car turned back at a junction");
    assert!(chosen[3] > 0, "nobody takes the side road");
    assert!(chosen[2] > chosen[3], "straight on {} times, the side road {} times", chosen[2], chosen[3]);
}

/// How far along a ray from `origin` (in units of `direction`) it meets a triangle.
fn ray_hit(origin: Vec3, direction: Vec3, [first, second, third]: [Vec3; 3]) -> Option<f32> {
    let (side, other_side) = (second - first, third - first);
    let across = direction.cross(other_side);
    let determinant = side.dot(across);
    if determinant.abs() < 1e-7 {
        return None;
    }
    let from_first = origin - first;
    let u = from_first.dot(across) / determinant;
    let turned = from_first.cross(side);
    let v = direction.dot(turned) / determinant;
    let distance = other_side.dot(turned) / determinant;
    (u >= 0.0 && v >= 0.0 && u + v <= 1.0 && distance > 0.0).then_some(distance)
}

/// Whichever way it is turned, the hood camera's near plane must not
/// cut into the body, or one would see inside.
#[test]
fn hood_camera_never_looks_into_the_body() {
    /// Half the view's height and width at a distance of 1 (62 degrees high, 16:9).
    const HALF_VIEW: (f32, f32) = (0.6, 1.07);
    const TURNS: usize = 24;
    const STEPS: i32 = 8;
    for kind in CARS {
        let mesh = models::model_mesh(kind);
        let corner = |index: u32| Vec3::from(mesh.vertices[index as usize].position);
        for turn in 0..TURNS {
            let yaw = turn as f32 / TURNS as f32 * 2.0 * PI;
            let (ahead, right) = (Vec3::new(yaw.cos(), 0.0, yaw.sin()), Vec3::new(-yaw.sin(), 0.0, yaw.cos()));
            for row in -STEPS..=STEPS {
                for column in -STEPS..=STEPS {
                    let up = Vec3::Y * (HALF_VIEW.0 * row as f32 / STEPS as f32);
                    let direction = ahead + up + right * (HALF_VIEW.1 * column as f32 / STEPS as f32);
                    let nearest = mesh.indices.chunks(3).filter_map(|triangle| ray_hit(kind.hood_eye(), direction, [corner(triangle[0]), corner(triangle[1]), corner(triangle[2])])).fold(f32::MAX, f32::min);
                    assert!(nearest > OVERLAY_NEAR_PLANE, "{kind:?} is cut {nearest} m from the eye, turned {} degrees", yaw.to_degrees());
                }
            }
        }
    }
}
