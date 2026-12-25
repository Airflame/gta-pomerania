//! Tests of the railway on the hand-made line of `testing`.

use super::path::RAIL_TOP;
use super::platform::PLATFORM_HEIGHT;
use super::testing::{line_with_loop, shuttle, CROSSING_X, LOOP_EAST, LOOP_OFFSET, LOOP_WEST};
use super::{barriers, Railway, Ramp, PLATFORM_EDGE_CLEARANCE, STANDING_DEPTH};
use macroquad::math::Vec2;

fn stop_names(railway: &Railway, route: usize) -> Vec<&str> {
    railway.routes[route].stops.iter().map(|stop| railway.scenery.stations[stop.station as usize].name.as_str()).collect()
}

/// The service runs both ways, calling at every station in order, and the way back takes the
/// loop at Beta, where the two directions can pass.
#[test]
fn routes_call_everywhere_and_pass_at_the_loop() {
    let railway = line_with_loop(vec![shuttle(2)]);
    assert_eq!(railway.routes.len(), 2);
    assert_eq!(stop_names(&railway, 0), ["Alfa", "Beta", "Gamma"]);
    assert_eq!(stop_names(&railway, 1), ["Gamma", "Beta", "Alfa"]);
    assert_eq!(railway.return_route(0), 1);
    assert!(railway.scenery.stations.iter().all(|station| station.served));

    let on_loop = |route: usize| railway.routes[route].path.points.iter().any(|point| point.y < -LOOP_OFFSET * 0.5);
    assert!(!on_loop(0), "the way out keeps to the main track");
    assert!(on_loop(1), "the way back takes the loop");
    for route in 0..2 {
        let passing: Vec<bool> = railway.routes[route].stops.iter().map(|stop| stop.passing).collect();
        assert_eq!(passing, [false, true, false], "route {route}: only Beta has a second track");
    }
    // each way waits short of where its track joins the single line beyond the loop, where the
    // tracks (which part over 60 m) are far enough apart
    let hold_points = |route: usize| -> Vec<f32> {
        let path = &railway.routes[route].path;
        railway.routes[route].holds.iter().filter(|hold| hold.passing).map(|hold| path.at(hold.distance).point.x).collect()
    };
    let (out, back) = (hold_points(0), hold_points(1));
    assert!(out.iter().any(|x| (x - (LOOP_EAST - 55.0)).abs() < 1.0), "{out:?}");
    assert!(back.iter().any(|x| (x - (LOOP_WEST + 55.0)).abs() < 1.0), "{back:?}");
    // and the last hold is the end of the path
    let route = &railway.routes[0];
    assert!((route.holds.last().unwrap().distance - (route.path.length() - super::END_MARGIN)).abs() < 1e-3);
}

/// A route through a station terminus reaches past it, and the way back starts where the way out
/// ends (the same tracks the other way round), so a train can turn back on the spot.
#[test]
fn the_way_back_starts_where_the_way_out_ends() {
    let railway = line_with_loop(vec![shuttle(1)]);
    let (out, back) = (&railway.routes[0].path, &railway.routes[1].path);
    let (out_end, back_start) = (*out.points.last().unwrap(), back.points[0]);
    assert!(out_end.distance(back_start) < 1e-3, "{out_end} {back_start}");
    assert!(out_end.x > 3700.0 + 100.0, "the way out runs on past Gamma: {out_end}");
    // a point near the end of the way out lies as far from the start of the way back
    let distance = 120.0;
    let on_out = out.at(out.length() - distance).point;
    let on_back = back.at(distance).point;
    assert!(on_out.distance(on_back) < 1e-2, "{on_out} {on_back}");
}

/// Platforms are made up beside the track at each stop, clear of every track, with their tops
/// the platform height above the rails.
#[test]
fn platforms_stand_clear_of_the_tracks_at_their_height() {
    let railway = line_with_loop(vec![shuttle(1)]);
    let platforms = &railway.scenery.platforms;
    // one at Alfa and Gamma, one beside each track at Beta
    assert_eq!(platforms.len(), 4, "{:?}", platforms.iter().map(|platform| platform.station).collect::<Vec<_>>());
    let track_distance = |point: Vec2| {
        let main = point.y.abs();
        let on_loop = if point.x > LOOP_WEST + 60.0 && point.x < LOOP_EAST - 60.0 { (point.y + LOOP_OFFSET).abs() } else { f32::INFINITY };
        main.min(on_loop)
    };
    for platform in platforms {
        for corner in &platform.outline {
            assert!(track_distance(*corner) > PLATFORM_EDGE_CLEARANCE - 0.01, "{corner} too near a track");
        }
        let middle = crate::geometry::centroid(&platform.outline);
        assert!((railway.platform_top(middle).unwrap() - (RAIL_TOP + PLATFORM_HEIGHT)).abs() < 1e-3);
    }
    assert!(railway.platform_top(Vec2::new(1200.0, 5.0)).is_none());
    // the station nearest to a point on Beta's platform is Beta
    let beta = railway.scenery.stations.iter().position(|station| station.name == "Beta").unwrap() as u32;
    let on_beta = platforms.iter().find(|platform| platform.station == Some(beta)).unwrap();
    assert_eq!(railway.station_near(crate::geometry::centroid(&on_beta.outline), 10.0), Some(beta));
}

/// The road crossing the line on the level is a level crossing on both routes.
#[test]
fn level_crossings_are_found_on_the_routes() {
    let railway = line_with_loop(vec![shuttle(1)]);
    let crossings = &railway.scenery.crossings;
    assert_eq!(crossings.len(), 1);
    let crossing = &crossings[0];
    assert!(crossing.position.distance(Vec2::new(CROSSING_X, 0.0)) < 1e-3);
    assert!(crossing.rail_direction.x.abs() > 0.99 && crossing.road_direction.y.abs() > 0.99);
    for route in &railway.routes {
        assert_eq!(route.crossings.len(), 1);
        let (_, distance) = route.crossings[0];
        assert!(route.path.at(distance).point.distance(crossing.position) < 1e-2);
    }
}

/// A ramp's surface slopes evenly from its top down to its foot, and only its sides higher than a
/// step above the ground (flat, at 0 here) get barriers.
#[test]
fn ramps_slope_down_to_the_ground() {
    let (top_height, foot_height, length) = (3.3, STANDING_DEPTH, 24.0);
    let ramp = Ramp { top: Vec2::ZERO, foot: Vec2::new(length, 0.0), half_width: 1.5, top_height, foot_height, stairs: false, sunken: false, landing: 0.0 };
    assert_eq!(ramp.surface_at(Vec2::new(-0.1, 0.0)), None, "beyond its top");
    assert_eq!(ramp.surface_at(Vec2::new(12.0, 1.6)), None, "beside it");
    let halfway = ramp.surface_at(Vec2::new(12.0, 1.0)).unwrap();
    assert!((halfway - (top_height + foot_height) * 0.5).abs() < 1e-4, "{halfway}");

    let barriers = barriers::barriers(&[], std::slice::from_ref(&ramp), &[]);
    // in 2 m pieces, both sides, while a person stands over 1.2 m up (the first 14.4 m)
    assert_eq!(barriers.len(), 2 * 7, "{:?}", barriers.iter().map(|barrier| barrier.end.x).collect::<Vec<_>>());
    for barrier in &barriers {
        let standing = ramp.surface_at(Vec2::new(barrier.end.x.min(length), 0.0)).unwrap() - STANDING_DEPTH;
        assert!(barrier.top < standing && barrier.bottom < 0.0, "a person on the ramp passes over, one on the ground does not");
    }
}

#[test]
fn a_landing_carries_the_top_level_onto_the_platform() {
    let (top_height, landing) = (3.3, 1.0);
    let ramp = Ramp { top: Vec2::ZERO, foot: Vec2::new(24.0, 0.0), half_width: 1.5, top_height, foot_height: STANDING_DEPTH, stairs: true, sunken: false, landing };
    assert_eq!(ramp.surface_at(Vec2::new(-0.6, 1.0)), Some(top_height));
    assert_eq!(ramp.surface_at(Vec2::new(-landing - 0.1, 0.0)), None, "beyond the landing");
    assert!(ramp.surface_at(Vec2::new(0.1, 0.0)).unwrap() < top_height, "the flight begins at its top");
}
