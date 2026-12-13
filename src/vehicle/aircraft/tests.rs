use super::*;
use crate::vehicle::tests::{empty_world, parked, FRAME};
use crate::vehicle::Vehicle;
use crate::world::World;
use macroquad::math::Vec2;

const IDLE: FlightInput = FlightInput { throttle: 0.0, pitch: 0.0, roll: 0.0, brake: false };
const FULL_THROTTLE: FlightInput = FlightInput { throttle: 1.0, ..IDLE };
const HOVER: HoverInput = HoverInput { forward: 0.0, turn: 0.0, lift: 0.0 };

/// An aircraft of `kind` flying level and east at `altitude` above flat ground, at `speed`.
fn flying(kind: VehicleKind, altitude: f32, speed: f32) -> Vehicle {
    let mut aircraft = parked(kind, Vec2::ZERO, 0.0);
    aircraft.y = altitude;
    let flight = aircraft.flight.as_mut().unwrap();
    flight.altitude = altitude;
    flight.speed = speed;
    aircraft.velocity = Vec2::new(speed, 0.0);
    aircraft
}

/// Flies `aircraft` with `input` for up to `seconds`; returns every event that happened.
fn fly_for(aircraft: &mut Vehicle, input: &FlightInput, seconds: f32, world: &World) -> Vec<FlightEvent> {
    (0..(seconds / FRAME).round() as usize).map(|_| aircraft.fly(input, FRAME, world)).filter(|event| *event != FlightEvent::None).collect()
}

/// Flies `aircraft` with `input` until something happens (at most `seconds`).
fn fly_until_event(aircraft: &mut Vehicle, input: &FlightInput, seconds: f32, world: &World) -> FlightEvent {
    for _ in 0..(seconds / FRAME).round() as usize {
        let event = aircraft.fly(input, FRAME, world);
        if event != FlightEvent::None {
            return event;
        }
    }
    FlightEvent::None
}

fn hover_for(saucer: &mut Vehicle, input: &HoverInput, seconds: f32, world: &World) -> Vec<FlightEvent> {
    (0..(seconds / FRAME).round() as usize).map(|_| saucer.hover(input, FRAME, world)).filter(|event| *event != FlightEvent::None).collect()
}

fn flight(aircraft: &Vehicle) -> &Flight {
    aircraft.flight.as_ref().unwrap()
}

#[test]
fn winged_aircraft_level_off_at_their_top_speed() {
    // the specs' max_speed is where thrust and drag meet
    let world = empty_world();
    for kind in [VehicleKind::Plane, VehicleKind::Jet] {
        let mut aircraft = flying(kind, 400.0, kind.aero().stall_speed * 1.5);
        aircraft.flight.as_mut().unwrap().throttle = 1.0;
        let events = fly_for(&mut aircraft, &FULL_THROTTLE, 180.0, &world);
        assert!(events.is_empty(), "{kind:?}: {events:?}");
        let speed = flight(&aircraft).speed;
        let top_speed = kind.spec().max_speed;
        assert!((speed - top_speed).abs() < top_speed * 0.02, "{kind:?} levelled off at {speed} m/s, its spec says {top_speed}");
        // level flight holds its height
        assert!((aircraft.y - 400.0).abs() < 1.0, "{kind:?} drifted to {} m", aircraft.y);
    }
}

#[test]
fn a_plane_taxis_without_lifting_off_until_the_stick_is_pulled() {
    let world = empty_world();
    let mut plane = parked(VehicleKind::Plane, Vec2::ZERO, 0.0);
    plane.is_player = true;
    let events = fly_for(&mut plane, &FULL_THROTTLE, 20.0, &world);
    assert!(events.is_empty(), "{events:?}");
    assert_eq!((plane.y, flight(&plane).altitude, flight(&plane).pitch), (0.0, 0.0, 0.0));
    assert!(flight(&plane).speed > VehicleKind::Plane.aero().rotation_speed, "only {} m/s down the runway", flight(&plane).speed);
    // the player's propeller turns
    assert!(flight(&plane).spin != 0.0);

    // now pull up: it takes off and climbs away
    let pull_up = FlightInput { pitch: 1.0, ..FULL_THROTTLE };
    let events = fly_for(&mut plane, &pull_up, 3.0, &world);
    assert_eq!(events.first(), Some(&FlightEvent::TakeOff), "{events:?}");
    let climb = FlightInput { pitch: 0.2, ..FULL_THROTTLE };
    let events = fly_for(&mut plane, &climb, 20.0, &world);
    assert!(!events.contains(&FlightEvent::Crash) && !events.contains(&FlightEvent::HardLanding), "{events:?}");
    assert!(flight(&plane).altitude > 50.0, "only {} m up", flight(&plane).altitude);
}

#[test]
fn wheel_brakes_stop_a_taxiing_plane() {
    let world = empty_world();
    let mut plane = parked(VehicleKind::Plane, Vec2::ZERO, 0.0);
    plane.flight.as_mut().unwrap().speed = 15.0;
    let braking = FlightInput { brake: true, ..IDLE };
    fly_for(&mut plane, &braking, 4.0, &world);
    assert_eq!(flight(&plane).speed, 0.0);
    assert!(plane.position.x < 20.0, "braking took {} m", plane.position.x);
}

#[test]
fn nose_wheel_steering_turns_only_when_rolling() {
    let world = empty_world();
    let right = FlightInput { roll: 1.0, ..IDLE };
    let mut standing = parked(VehicleKind::Plane, Vec2::ZERO, 0.0);
    fly_for(&mut standing, &right, 1.0, &world);
    assert_eq!(standing.heading, 0.0);
    let mut rolling = parked(VehicleKind::Plane, Vec2::ZERO, 0.0);
    rolling.flight.as_mut().unwrap().speed = 8.0;
    fly_for(&mut rolling, &right, 1.0, &world);
    assert!(rolling.heading > 0.1, "heading {}", rolling.heading);
    assert_eq!(flight(&rolling).roll, 0.0, "the wings should stay level on the ground");
}

#[test]
fn banking_turns_the_plane() {
    let world = empty_world();
    let mut plane = flying(VehicleKind::Plane, 300.0, 50.0);
    plane.flight.as_mut().unwrap().throttle = 1.0;
    let bank_right = FlightInput { roll: 1.0, ..IDLE };
    fly_for(&mut plane, &bank_right, 2.0, &world);
    assert!(flight(&plane).roll > 0.5 && plane.heading > 0.3, "roll {} heading {}", flight(&plane).roll, plane.heading);
    // let go of the stick and the wings level out
    fly_for(&mut plane, &IDLE, 3.0, &world);
    assert!(flight(&plane).roll.abs() < 1e-3, "roll {}", flight(&plane).roll);
}

#[test]
fn a_stalled_plane_drops_its_nose_and_sinks() {
    let world = empty_world();
    let stall_speed = VehicleKind::Plane.aero().stall_speed;
    let mut plane = flying(VehicleKind::Plane, 300.0, stall_speed * 0.5);
    fly_for(&mut plane, &IDLE, 2.0, &world);
    assert!(flight(&plane).pitch < -0.1, "pitch {}", flight(&plane).pitch);
    assert!(flight(&plane).sink_rate > 0.0);
    assert!(plane.y < 300.0 - 5.0, "still at {} m", plane.y);
}

#[test]
fn a_gentle_descent_lands_softly() {
    let world = empty_world();
    let mut plane = flying(VehicleKind::Plane, 5.0, 30.0);
    plane.flight.as_mut().unwrap().pitch = -0.05;
    let event = fly_until_event(&mut plane, &IDLE, 10.0, &world);
    assert_eq!(event, FlightEvent::Landed);
    assert_eq!((plane.y, flight(&plane).altitude), (0.0, 0.0));
    assert!(flight(&plane).speed > 20.0, "a soft landing keeps the speed");
}

#[test]
fn a_steep_or_banked_touchdown_is_a_hard_landing() {
    let world = empty_world();
    let steep = {
        let mut plane = flying(VehicleKind::Plane, 10.0, 40.0);
        plane.flight.as_mut().unwrap().pitch = -0.5;
        plane
    };
    let banked = {
        let mut plane = flying(VehicleKind::Plane, 3.0, 35.0);
        let flight = plane.flight.as_mut().unwrap();
        flight.pitch = -0.1;
        flight.roll = 0.8;
        plane
    };
    for (name, mut plane) in [("steep", steep), ("banked", banked)] {
        // hold the bank it has
        let hold_bank = FlightInput { roll: flight(&plane).roll / VehicleKind::Plane.aero().max_bank, ..IDLE };
        let event = fly_until_event(&mut plane, &hold_bank, 10.0, &world);
        assert_eq!(event, FlightEvent::HardLanding, "{name}");
        assert_eq!((flight(&plane).speed, plane.velocity), (0.0, Vec2::ZERO), "{name}: a hard landing stops the plane");
    }
}

#[test]
fn nothing_flies_above_the_ceiling() {
    let world = empty_world();
    let mut plane = flying(VehicleKind::Jet, CEILING - 20.0, 150.0);
    plane.flight.as_mut().unwrap().throttle = 1.0;
    plane.flight.as_mut().unwrap().pitch = 0.6;
    fly_for(&mut plane, &FlightInput { pitch: 1.0, ..FULL_THROTTLE }, 10.0, &world);
    assert_eq!(flight(&plane).altitude, CEILING);

    let mut saucer = parked(VehicleKind::Saucer, Vec2::ZERO, 0.0);
    saucer.is_player = true;
    hover_for(&mut saucer, &HoverInput { lift: 1.0, ..HOVER }, 90.0, &world);
    assert_eq!(flight(&saucer).altitude, CEILING);
}

#[test]
fn taxiing_into_a_wall_fast_stops_the_plane() {
    let world = World::for_tests(vec![(Vec2::new(40.0, -30.0), Vec2::new(40.0, 30.0))], Vec::new());
    let mut plane = parked(VehicleKind::Plane, Vec2::ZERO, 0.0);
    plane.flight.as_mut().unwrap().speed = 30.0;
    let event = fly_until_event(&mut plane, &IDLE, 5.0, &world);
    assert_eq!(event, FlightEvent::HitWall);
    assert_eq!(flight(&plane).speed, 0.0);
    assert!(plane.position.x < 40.0);
}

#[test]
fn the_saucer_takes_off_hovers_and_lands() {
    let world = empty_world();
    let mut saucer = parked(VehicleKind::Saucer, Vec2::ZERO, 0.0);
    saucer.is_player = true;
    // forward alone does not drag it along the ground
    hover_for(&mut saucer, &HoverInput { forward: 1.0, ..HOVER }, 1.0, &world);
    assert_eq!((saucer.position, saucer.y), (Vec2::ZERO, 0.0));

    let events = hover_for(&mut saucer, &HoverInput { lift: 1.0, ..HOVER }, 3.0, &world);
    assert_eq!(events, vec![FlightEvent::TakeOff]);
    let height = flight(&saucer).altitude;
    assert!(height > 20.0, "only {height} m up");
    // left alone it stays where it is
    hover_for(&mut saucer, &HOVER, 5.0, &world);
    assert!((flight(&saucer).altitude - height).abs() < 10.0 && saucer.vertical_speed.abs() < 0.1, "drifted to {}", flight(&saucer).altitude);

    let events = hover_for(&mut saucer, &HoverInput { lift: -1.0, ..HOVER }, 20.0, &world);
    assert_eq!(events, vec![FlightEvent::Landed]);
    assert_eq!((saucer.y, flight(&saucer).altitude), (0.0, 0.0));
}

#[test]
fn the_saucer_flies_at_its_top_speed_and_backs_up_slower() {
    let world = empty_world();
    let mut saucer = flying(VehicleKind::Saucer, 100.0, 0.0);
    saucer.velocity = Vec2::ZERO;
    hover_for(&mut saucer, &HoverInput { forward: 1.0, ..HOVER }, 15.0, &world);
    assert!((saucer.velocity.length() - SAUCER_SPEED).abs() < 0.1, "{} m/s", saucer.velocity.length());
    assert!(flight(&saucer).pitch < 0.0, "it should lean nose down going forward");
    hover_for(&mut saucer, &HoverInput { forward: -1.0, ..HOVER }, 15.0, &world);
    assert!(saucer.speed() < 0.0 && -saucer.speed() < SAUCER_SPEED * 0.5, "backing up at {} m/s", saucer.speed());
}


/// A step that ends between the ground and `ON_GROUND_TOLERANCE` above it would count as on the
/// ground from the next step on, so it has to report the touchdown itself.
#[test]
fn touching_down_within_the_ground_tolerance_still_lands() {
    let world = empty_world();
    // sinking 2.5 cm a frame, the first step ends 1.5 cm above the ground
    let mut plane = flying(VehicleKind::Plane, 0.04, 30.0);
    plane.flight.as_mut().unwrap().pitch = -0.05;
    assert_eq!(fly_until_event(&mut plane, &IDLE, 1.0, &world), FlightEvent::Landed);
}

#[test]
fn landings_are_reported_from_any_height() {
    // whatever height the last step before touchdown ends at
    let world = empty_world();
    for start in 0..50 {
        let height = 3.0 + start as f32 * 0.0013;
        let mut plane = flying(VehicleKind::Plane, height, 30.0);
        plane.flight.as_mut().unwrap().pitch = -0.05;
        assert_eq!(fly_until_event(&mut plane, &IDLE, 10.0, &world), FlightEvent::Landed, "from {height} m");
    }
}

#[test]
fn rolling_on_the_ground_reports_nothing() {
    let world = empty_world();
    let mut plane = parked(VehicleKind::Plane, Vec2::ZERO, 0.0);
    plane.flight.as_mut().unwrap().speed = 15.0;
    let events = fly_for(&mut plane, &IDLE, 10.0, &world);
    assert!(events.is_empty(), "{events:?}");
}
