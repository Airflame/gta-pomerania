//! Tests of running trains on the hand-made line of `world::railway::testing`.

use super::dispatch::{Claim, Dispatch, Plan};
use super::running::{Rider, TrainState};
use super::layout::car_boundary;
use super::{CarKind, CarPose, Trains};
use crate::osm;
use crate::world::railway::testing::{line_with_loop, shuttle};
use crate::world::railway::{Railway, Step, Terminus};
use macroquad::math::{Vec2, Vec3};
use std::collections::HashSet;
use std::f32::consts::{PI, TAU};

/// Seconds simulated per step.
const STEP: f32 = 0.5;

/// The edges of the track graph under train `index` now.
fn edges_under(trains: &Trains, railway: &Railway, index: usize) -> HashSet<u32> {
    let train = &trains.trains[index];
    let path = &railway.routes[train.route].path;
    (0..path.steps.len()).filter(|segment| path.distances[segment + 1] > train.rear() && path.distances[*segment] < train.front).map(|segment| path.steps[segment].edge).collect()
}

/// Edges run over from their starts.
fn steps(edges: &[u32]) -> Vec<Step> {
    edges.iter().map(|&edge| Step { edge, forward: true }).collect()
}

/// The line over `edges`, up to a place where trains pass.
fn claim(edges: &[u32]) -> Claim {
    Claim { taken: steps(edges), ..Claim::default() }
}

#[test]
fn an_edge_belongs_to_one_train_at_a_time() {
    let mut dispatch = Dispatch::default();
    assert!(dispatch.try_reserve(0, claim(&[1, 2, 3]), Plan::default(), 0.0, true));
    assert!(!dispatch.try_reserve(1, claim(&[3, 4]), Plan::default(), 0.0, true), "edge 3 is taken");
    assert_eq!(dispatch.owner(4), None, "a refused reservation takes nothing");
    assert!(dispatch.try_reserve(0, claim(&[3, 4]), Plan::default(), 0.0, true), "a train may take its own edges again");
    dispatch.release(1, 2);
    assert_eq!(dispatch.owner(2), Some(0), "only the owner gives an edge back");
    dispatch.release_all(0);
    assert!(dispatch.try_reserve(1, claim(&[1, 2, 3, 4]), Plan::default(), 0.0, true));
}

#[test]
fn trains_follow_each_other_but_never_meet_on_a_single_track() {
    let mut dispatch = Dispatch::default();
    // train 0 is on the last of three edges, going forward
    assert!(dispatch.try_reserve(0, claim(&[3]), Plan::default(), 0.0, true));
    let backward = Step { edge: 3, forward: false };
    assert!(!dispatch.try_reserve(1, Claim { taken: steps(&[1]), beyond: vec![Step { edge: 2, forward: true }, backward], place: Vec::new() }, Plan::default(), 0.0, true), "train 0 comes the other way");
    assert!(dispatch.try_reserve(1, Claim { taken: steps(&[1]), beyond: steps(&[2, 3]), place: steps(&[4]) }, Plan::default(), 0.0, true), "train 0 goes the same way");
}

#[test]
fn a_train_may_not_close_a_ring_of_waiting_trains() {
    let plan = |resting: u32, wanted: u32| Plan { resting: steps(&[resting]), next: claim(&[wanted]) };
    let mut dispatch = Dispatch::default();
    assert!(dispatch.try_reserve(0, claim(&[1]), plan(1, 2), 0.0, true));
    assert!(dispatch.try_reserve(1, claim(&[2]), plan(2, 3), 0.0, true));
    assert!(!dispatch.try_reserve(2, claim(&[3]), plan(3, 1), 0.0, true), "0 waits for 1, 1 for 2 and 2 for 0");
    assert_eq!(dispatch.owner(3), None);
    assert!(dispatch.try_reserve(2, claim(&[3]), plan(3, 4), 0.0, true));
}

/// Two trains run the single-track line the opposite ways for hours: they pass each other at the
/// loop, never stand on the same track, keep to the speed limits and call at every stop.
#[test]
fn trains_pass_at_the_loop_and_never_share_a_track() {
    let railway = line_with_loop(vec![shuttle(2)]);
    let mut trains = Trains::new(&railway);
    assert_eq!(trains.trains.len(), 2);
    let mut turns = [0; 2];
    let mut calls: Vec<Vec<(usize, usize)>> = vec![Vec::new(); 2];
    let mut previous: Vec<(usize, TrainState)> = trains.trains.iter().map(|train| (train.route, train.state)).collect();
    let hours = 3.0;
    for _ in 0..(hours * 3600.0 / STEP) as usize {
        trains.update(&railway, STEP);
        let visible: Vec<usize> = (0..2).filter(|index| trains.trains[*index].visible()).collect();
        if visible.len() == 2 {
            let (first, second) = (edges_under(&trains, &railway, 0), edges_under(&trains, &railway, 1));
            assert!(first.is_disjoint(&second), "the trains meet on {:?}", first.intersection(&second).collect::<Vec<_>>());
        }
        for (index, train) in trains.trains.iter().enumerate() {
            let route = &railway.routes[train.route];
            let limit = route.path.limit_between(train.rear(), train.front);
            assert!(train.speed <= limit + 1e-3 || !train.visible(), "train {index} speeds: {} m/s, limit {limit} at {}", train.speed, train.front);
            let (last_route, last_state) = previous[index];
            if train.route != last_route {
                turns[index] += 1;
            }
            if matches!(train.state, TrainState::Dwelling { .. }) && !matches!(last_state, TrainState::Dwelling { .. }) {
                calls[index].push((train.route, train.next_stop - 1));
            }
            previous[index] = (train.route, train.state);
        }
    }
    for index in 0..2 {
        assert!(turns[index] >= 4, "train {index} turned back only {} times in {hours} h", turns[index]);
        // it calls at every station, both ways at Beta (at a terminus it calls on arriving, then
        // sets off back from there)
        let names: Vec<(usize, &str)> = calls[index].iter().map(|&(route, stop)| (route, railway.scenery.stations[railway.routes[route].stops[stop].station as usize].name.as_str())).collect();
        for expected in [(0, "Beta"), (0, "Gamma"), (1, "Beta"), (1, "Alfa")] {
            assert!(names.contains(&expected), "train {index} called at {names:?}");
        }
    }
}

/// A train whose line leaves the map runs off it and comes back the other way later; with the
/// player aboard, it stays at the last stop on the map instead.
#[test]
fn a_passenger_keeps_the_train_on_the_map() {
    let (latitude, longitude) = osm::unproject(Vec2::new(4000.0, 0.0));
    let mut spec = shuttle(1);
    spec.to = Terminus::OffMap { towards: "Delta", latitude, longitude };
    spec.via = &[];
    let railway = line_with_loop(vec![spec]);
    assert!(railway.routes[0].ends_off_map && railway.routes[1].starts_off_map);

    let run = |rider: bool| {
        let mut trains = Trains::new(&railway);
        // wait for the train to be on its way out
        while trains.trains[0].route != 0 || !trains.trains[0].visible() {
            trains.update(&railway, STEP);
        }
        if rider {
            trains.trains[0].rider = Some(Rider { car: 0, driving: false });
        }
        let (mut left_the_map, mut furthest_move, mut calls_on_way_back) = (false, 0.0f32, 0);
        let middle = |trains: &Trains| trains.poses(&railway, 0).iter().map(|pose| pose.position).sum::<Vec2>() / trains.trains[0].cars.len() as f32;
        for _ in 0..(1800.0 / STEP) as usize {
            let before = middle(&trains);
            trains.update(&railway, STEP);
            let train = &trains.trains[0];
            left_the_map |= !train.visible();
            furthest_move = furthest_move.max(middle(&trains).distance(before));
            calls_on_way_back += (train.route == 1 && matches!(train.state, TrainState::Dwelling { .. })) as usize;
        }
        (left_the_map, furthest_move, calls_on_way_back)
    };
    let (left, ..) = run(false);
    assert!(left, "without a passenger the train runs off the map");
    let (left, furthest_move, calls_on_way_back) = run(true);
    assert!(!left, "with a passenger it stays in sight");
    // (at 200 km/h it moves less than this in a step)
    assert!(furthest_move < 56.0 * STEP + 1.0, "it moves smoothly, also turning back at the edge: {furthest_move} m in a step");
    assert!(calls_on_way_back > 0, "it calls at the stations on its way back");
}

#[test]
fn walking_into_the_next_car_goes_on_where_it_was_left() {
    let pose = |along: f32, reversed: bool| CarPose { kind: CarKind::ElectricCab, position: Vec2::new(along, 0.0), y: 0.0, heading: 0.0, pitch: 0.0, reversed };
    let boundary = car_boundary(CarKind::ElectricCab);
    // from the back of the leading car into one that stands the other way round, and back
    let (front, back) = (pose(boundary, false), pose(-boundary, true));
    let leaving = Vec2::new(-boundary - 0.01, 0.2);
    let (position, heading) = front.step_into(&back, leaving, PI);
    let world = |car: &CarPose, place: Vec2| car.transform().transform_point3(Vec3::new(place.x, 0.0, place.y));
    assert!(world(&front, leaving).distance(world(&back, position)) < 0.05, "{position}");
    assert!((heading + back.model_heading() - PI).rem_euclid(TAU).min(TAU - (heading + back.model_heading() - PI).rem_euclid(TAU)) < 1e-4, "still walking back: {heading}");
    let (position, heading) = back.step_into(&front, position, heading);
    assert!(position.distance(leaving) < 0.05 && (heading - PI).abs() < 1e-4, "and back: {position} {heading}");
}

#[test]
fn doors_open_at_the_stops_and_are_shut_on_the_way() {
    let railway = line_with_loop(vec![shuttle(1)]);
    let mut trains = Trains::new(&railway);
    let mut opened = 0;
    for _ in 0..(1800.0 / STEP) as usize {
        trains.update(&railway, STEP);
        let train = &trains.trains[0];
        let open = train.open_doors(0).contains(&true);
        assert!(!open || matches!(train.state, TrainState::Dwelling { .. }) && train.speed == 0.0, "open doors while {:?}", train.state);
        opened += open as usize;
    }
    assert!(opened > 0, "they open");
}

/// Trains saved and loaded again run on as if nothing had happened.
#[test]
fn saved_trains_run_on_as_before() {
    let railway = line_with_loop(vec![shuttle(2)]);
    let mut trains = Trains::new(&railway);
    trains.trains[1].rider = Some(Rider { car: 1, driving: false });
    // (at moments all over their way: running, at stops and waiting for each other)
    for moment in 0..20 {
        for _ in 0..(97.0 / STEP) as usize {
            trains.update(&railway, STEP);
        }
        let text = serde_json::to_string(&trains).unwrap();
        let mut loaded: Trains = serde_json::from_str(&text).unwrap();
        assert_eq!(loaded, trains, "at moment {moment}");
        let mut going_on = trains.clone();
        for _ in 0..(300.0 / STEP) as usize {
            loaded.update(&railway, STEP);
            going_on.update(&railway, STEP);
        }
        assert_eq!(loaded, going_on, "after moment {moment}");
    }
}

#[test]
fn the_fingerprint_tells_railways_apart() {
    let line = || line_with_loop(vec![shuttle(1)]);
    assert_eq!(line().fingerprint(), line().fingerprint());
    let mut longer = shuttle(1);
    longer.to = Terminus::OffMap { towards: "Delta", latitude: osm::unproject(Vec2::new(4000.0, 0.0)).0, longitude: osm::unproject(Vec2::new(4000.0, 0.0)).1 };
    longer.via = &[];
    assert_ne!(line_with_loop(vec![longer]).fingerprint(), line().fingerprint());
}
