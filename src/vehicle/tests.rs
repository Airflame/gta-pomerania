use super::aircraft::AIRCRAFT;
use super::car::CARS;
use super::*;

/// One frame at 60 fps, s.
pub(super) const FRAME: f32 = 1.0 / 60.0;

/// A world with nothing in it: flat ground at height 0, no walls and no roads.
pub(super) fn empty_world() -> World {
    World::for_tests(Vec::new(), Vec::new())
}

/// A vehicle of `kind` standing at `position`, facing `heading`.
pub(super) fn parked(kind: VehicleKind, position: Vec2, heading: f32) -> Vehicle {
    Vehicle::new(kind, position, 0.0, heading, [1.0; 3], [0.0; 3])
}

#[test]
fn every_kind_is_a_car_or_an_aircraft() {
    for (index, kind) in VehicleKind::ALL.into_iter().enumerate() {
        assert_eq!(kind.index(), index);
        assert_eq!(kind.flies(), AIRCRAFT.contains(&kind), "{kind:?}");
        assert_ne!(CARS.contains(&kind), AIRCRAFT.contains(&kind), "{kind:?} must be exactly one of a car or an aircraft");
    }
}

#[test]
fn specs_are_plausible() {
    for kind in VehicleKind::ALL {
        let spec = kind.spec();
        assert!(spec.length >= spec.width, "{kind:?} is wider than long");
        assert!(spec.wheelbase > 0.0 && spec.wheelbase < spec.length, "{kind:?} wheelbase {}", spec.wheelbase);
        assert!(spec.max_speed > 0.0 && spec.acceleration > 0.0 && kind.mass() > 0.0, "{kind:?}");
        assert!(!spec.name.is_empty());
    }
}

#[test]
fn only_aircraft_get_a_flight_state_and_navigation_lights() {
    for kind in VehicleKind::ALL {
        let vehicle = Vehicle::new(kind, Vec2::ZERO, 0.0, 0.0, [0.5; 3], [0.0; 3]);
        assert_eq!(vehicle.flight.is_some(), kind.flies(), "{kind:?}");
        assert_eq!(vehicle.glow, if kind.flies() { [1.0; 3] } else { [0.0; 3] }, "{kind:?}");
        assert_eq!(vehicle.altitude(), 0.0);
        assert_eq!(vehicle.speed(), 0.0);
    }
}

#[test]
fn collision_circles_cover_the_length_of_the_body() {
    for kind in VehicleKind::ALL {
        let vehicle = parked(kind, Vec2::new(10.0, -5.0), 0.7);
        let spec = kind.spec();
        let [front, middle, back] = vehicle.collision_circles();
        assert_eq!(middle, vehicle.position);
        // the front and back circles reach the bumpers exactly
        let reach = front.distance(back) + 2.0 * vehicle.collision_radius();
        assert!((reach - spec.length).abs() < 1e-3, "{kind:?}: circles reach {reach} m of {} m", spec.length);
        assert!((front - middle).normalize().dot(forward(vehicle.heading)) > 0.999 || front == middle, "{kind:?}: the front circle is not in front");
    }
}

#[test]
fn speed_is_signed_along_the_heading() {
    let mut vehicle = parked(VehicleKind::Sedan, Vec2::ZERO, 0.0);
    vehicle.velocity = Vec2::new(5.0, 0.0);
    assert_eq!(vehicle.speed(), 5.0);
    vehicle.velocity = Vec2::new(-3.0, 0.0);
    assert_eq!(vehicle.speed(), -3.0);
    // sliding sideways is not speed along the heading
    vehicle.velocity = Vec2::new(0.0, 4.0);
    assert_eq!(vehicle.speed(), 0.0);
}

#[test]
fn a_dropped_vehicle_falls_and_lands_on_the_ground() {
    let world = empty_world();
    let mut vehicle = Vehicle::new(VehicleKind::Van, Vec2::ZERO, 20.0, 0.0, [1.0; 3], [0.0; 3]);
    let mut time = 0.0;
    while vehicle.y > 0.0 && time < 10.0 {
        let previous_y = vehicle.y;
        vehicle.follow_ground(&world, FRAME);
        assert!(vehicle.y <= previous_y, "it rose while falling");
        time += FRAME;
    }
    assert_eq!(vehicle.y, 0.0);
    assert_eq!(vehicle.vertical_speed, 0.0);
    // free fall from 20 m takes sqrt(2 h / g), about 2 s
    let free_fall = (2.0 * 20.0 / GRAVITY).sqrt();
    assert!((time - free_fall).abs() < 0.1, "fell for {time} s, free fall takes {free_fall} s");
    // standing on flat ground it stays level
    for _ in 0..60 {
        vehicle.follow_ground(&world, FRAME);
    }
    assert_eq!((vehicle.y, vehicle.tilt.pitch, vehicle.tilt.roll), (0.0, 0.0, 0.0));
}

#[test]
fn a_vehicle_just_above_the_ground_snaps_onto_it() {
    let world = empty_world();
    let mut vehicle = Vehicle::new(VehicleKind::Sedan, Vec2::ZERO, GROUND_SNAP * 0.5, 0.0, [1.0; 3], [0.0; 3]);
    vehicle.follow_ground(&world, FRAME);
    assert_eq!(vehicle.y, 0.0);
}

#[test]
fn walls_push_vehicles_out_and_take_their_speed() {
    // a wall across the x axis at x = 10
    let world = World::for_tests(vec![(Vec2::new(10.0, -20.0), Vec2::new(10.0, 20.0))], Vec::new());
    // the front circle (1.125 m ahead, 0.875 m wide) sinks half a metre into the wall
    let mut vehicle = parked(VehicleKind::Hatchback, Vec2::new(8.5, 0.0), 0.0);
    vehicle.velocity = Vec2::new(12.0, 1.0);
    let impact = vehicle.collide_world(&world);
    assert!((impact - 12.0).abs() < 1e-3, "impact {impact}");
    for centre in vehicle.collision_circles() {
        assert!(centre.x + vehicle.collision_radius() <= 10.0 + 1e-3, "a circle at {centre} is still in the wall");
    }
    assert!(vehicle.velocity.x <= 0.0, "it still moves into the wall: {}", vehicle.velocity);
    assert!(vehicle.velocity.y > 0.0, "the speed along the wall should be kept");
    // a vehicle clear of the wall is left alone
    let mut clear = parked(VehicleKind::Hatchback, Vec2::new(0.0, 0.0), 0.0);
    clear.velocity = Vec2::new(12.0, 0.0);
    assert_eq!(clear.collide_world(&world), 0.0);
    assert_eq!((clear.position, clear.velocity), (Vec2::ZERO, Vec2::new(12.0, 0.0)));
}

#[test]
fn the_model_stands_on_the_wheels_facing_the_heading() {
    let vehicle = parked(VehicleKind::Bus, Vec2::new(3.0, 4.0), std::f32::consts::FRAC_PI_2);
    let transform = vehicle.transform();
    let origin = transform.transform_point3(Vec3::ZERO);
    assert!((origin - Vec3::new(3.0, MODEL_LIFT, 4.0)).length() < 1e-5, "{origin}");
    // the model's +x (its nose) points along the heading: here south, +z in 3D
    let nose = transform.transform_vector3(Vec3::X);
    assert!((nose - Vec3::Z).length() < 1e-5, "{nose}");
}

/// A saved vehicle is the same when loaded, but for what only traffic has.
#[test]
fn vehicles_are_saved_whole() {
    let mut saucer = parked(VehicleKind::Saucer, Vec2::new(12.5, -7.25), 1.1);
    saucer.is_player = true;
    saucer.velocity = Vec2::new(0.1, -3.7);
    saucer.y = 41.3;
    saucer.lifted = true;
    let flight = saucer.flight.as_mut().unwrap();
    (flight.altitude, flight.throttle) = (33.3, 0.4);
    flight.hold.push(aircraft::Cargo { kind: VehicleKind::Bus, color: [0.1, 0.2, 0.3], glow: [0.0; 3] });
    let loaded: Vehicle = serde_json::from_str(&serde_json::to_string(&saucer).unwrap()).unwrap();
    assert_eq!((loaded.kind, loaded.position, loaded.y, loaded.heading, loaded.velocity), (saucer.kind, saucer.position, saucer.y, saucer.heading, saucer.velocity));
    assert_eq!((loaded.flight, loaded.color, loaded.glow, loaded.is_player), (saucer.flight, saucer.color, saucer.glow, true));
    assert!(loaded.traffic.is_none() && !loaded.lifted);
}
