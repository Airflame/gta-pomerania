//! Tests of running trains on the hand-made line of `world::railway::testing`.

use super::dispatch::Dispatch;
use super::running::{Rider, TrainState};
use super::Trains;
use crate::osm;
use crate::world::railway::testing::{line_with_loop, shuttle};
use crate::world::railway::{Railway, Terminus};
use macroquad::math::Vec2;
use std::collections::HashSet;

/// Seconds simulated per step.
const STEP: f32 = 0.5;

/// The edges of the track graph under train `index` now.
fn edges_under(trains: &Trains, railway: &Railway, index: usize) -> HashSet<u32> {
    let train = &trains.trains[index];
    let path = &railway.routes[train.route].path;
    (0..path.steps.len()).filter(|segment| path.distances[segment + 1] > train.rear() && path.distances[*segment] < train.front).map(|segment| path.steps[segment].edge).collect()
}

#[test]
fn an_edge_belongs_to_one_train_at_a_time() {
    let mut dispatch = Dispatch::default();
    assert!(dispatch.try_reserve(0, &[1, 2, 3]));
    assert!(!dispatch.try_reserve(1, &[3, 4]), "edge 3 is taken");
    assert_eq!(dispatch.owner(4), None, "a refused reservation takes nothing");
    assert!(dispatch.try_reserve(0, &[3, 4]), "a train may take its own edges again");
    dispatch.release(1, 2);
    assert_eq!(dispatch.owner(2), Some(0), "only the owner gives an edge back");
    dispatch.release_all(0);
    assert!(dispatch.try_reserve(1, &[1, 2, 3, 4]));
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
        let mut left_the_map = false;
        for _ in 0..(1800.0 / STEP) as usize {
            trains.update(&railway, STEP);
            left_the_map |= !trains.trains[0].visible();
        }
        (left_the_map, trains)
    };
    let (left, _) = run(false);
    assert!(left, "without a passenger the train runs off the map");
    let (left, trains) = run(true);
    assert!(!left, "with a passenger it stays");
    let train = &trains.trains[0];
    let route = &railway.routes[train.route];
    let last = route.stops.len() - 1;
    assert!(train.standing() && (train.front - train.stopping_point(route, last)).abs() < 1.0, "it waits at Gamma: {} {:?}", train.front, train.state);
}

