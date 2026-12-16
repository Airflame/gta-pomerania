//! A train running its service: away off the map, running along its route (braking in time for
//! speed limits, its next stop and the end of the line it holds) or standing at a stop, and
//! turning back at a terminus. The player can ride along or drive it.

use super::consist::{Car, Performance};
use super::dispatch::Dispatch;
use crate::world::railway::{Railway, Route, StationKind, END_MARGIN};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum TrainState {
    /// off the map (or not yet started): it appears at the start of its route this many seconds
    /// from now, once the line ahead is free
    Away { left: f32 },
    Running,
    /// at a stop, leaving this many seconds from now
    Dwelling { left: f32 },
}

/// The player on board: in which car, and whether driving.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Rider {
    pub car: usize,
    pub driving: bool,
}

pub struct Train {
    /// the route it runs now (`Railway::routes`)
    pub route: usize,
    /// front to back
    pub cars: Vec<Car>,
    /// from the front of the first car to the back of the last, m
    pub length: f32,
    performance: Performance,
    /// the distance of its front along its route's path, m
    pub front: f32,
    /// m/s
    pub speed: f32,
    pub state: TrainState,
    /// the stop it calls at next (an index into the route's stops; their count when none is left)
    pub next_stop: usize,
    /// the line belongs to it up to this distance along the path
    authority: f32,
    /// the segments of the path behind it already given back
    released: usize,
    /// how long it has been held up for the line ahead, s
    waiting: f32,
    pub rider: Option<Rider>,
    /// the player's controls when driving: -1 (full brake) to 1 (full power)
    pub throttle: f32,
}

/// How long trains stand at halts and stations, at a terminus before turning back, and how long
/// they are away off the map before coming back, s.
const HALT_DWELL: f32 = 20.0;
const STATION_DWELL: f32 = 40.0;
const TERMINUS_DWELL: f32 = 90.0;
pub const OFF_MAP_TIME: f32 = 300.0;
/// A train asks for the line ahead this far before it would have to start braking for its end, m.
const AUTHORITY_LOOKAHEAD: f32 = 400.0;
/// A train kept waiting this long for the line is let go anyway (so no tangle lasts for ever), s.
const MAX_WAIT: f32 = 180.0;
/// A train away off the map tries again this often when the line is taken, s.
const APPEAR_RETRY: f32 = 10.0;
/// A train comes to rest at a stop when its front is this near the stopping point, m; it creeps
/// up to it at no less than this speed, m/s.
const STOP_TOLERANCE: f32 = 0.3;
const CREEP_SPEED: f32 = 0.5;
/// Below this a train counts as standing, m/s.
const STANDING_SPEED: f32 = 0.05;
/// A train brakes up to this many times its service braking to get back under its allowed speed.
const EMERGENCY_BRAKING: f32 = 2.0;
/// A driven train with no power slows down at this rate, m/s².
const COASTING_DECELERATION: f32 = 0.05;
/// A train the player stops with its front this near a stop's stopping point has called there, m.
const DRIVEN_STOP_WINDOW: f32 = 40.0;
/// A train going back the other way skips the stops within this distance of its front (the one
/// it stands at), m.
const TURN_BACK_SLACK: f32 = 15.0;

impl Train {
    pub fn new(route: usize, cars: Vec<Car>, length: f32, performance: Performance, delay: f32) -> Train {
        Train {
            route,
            cars,
            length,
            performance,
            front: 0.0,
            speed: 0.0,
            state: TrainState::Away { left: delay },
            next_stop: 0,
            authority: 0.0,
            released: 0,
            waiting: 0.0,
            rider: None,
            throttle: 0.0,
        }
    }

    pub fn visible(&self) -> bool {
        !matches!(self.state, TrainState::Away { .. })
    }

    pub fn standing(&self) -> bool {
        self.visible() && self.speed < STANDING_SPEED
    }

    pub fn rear(&self) -> f32 {
        self.front - self.length
    }

    /// Is it standing, held up by a train on the line ahead?
    pub fn held_up(&self) -> bool {
        self.state == TrainState::Running && self.waiting > 0.0
    }

    /// The highest speed the line allows where it is now, m/s.
    pub fn line_limit(&self, route: &Route) -> f32 {
        route.path.limit_between(self.front, self.front).min(self.performance.max_speed)
    }

    /// Where the front comes to rest for stop `index` of `route`.
    pub fn stopping_point(&self, route: &Route, index: usize) -> f32 {
        let stop = &route.stops[index];
        (stop.distance + self.length * 0.5).clamp(self.length + END_MARGIN, route.path.length() - END_MARGIN)
    }

    /// How far its front may go: the end of the line it holds, or with the player aboard, the last
    /// stop before the line leaves the map.
    fn limit_of_travel(&self, route: &Route) -> f32 {
        match (self.rider, route.ends_off_map, route.stops.len()) {
            // (where it is, if it is already past that stop)
            (Some(_), true, count) if count > 0 => self.authority.min(self.stopping_point(route, count - 1).max(self.front)),
            _ => self.authority,
        }
    }

    /// The edges of the path's segments between distances `from` and `to`.
    fn edges_between(route: &Route, from: f32, to: f32) -> Vec<u32> {
        let path = &route.path;
        let first = path.distances.partition_point(|start| *start <= from).saturating_sub(1);
        let last = path.distances.partition_point(|start| *start < to).saturating_sub(1).min(path.steps.len() - 1);
        (first..=last.max(first)).map(|segment| path.steps[segment].edge).collect()
    }

    /// Moves the train on by `dt` seconds. `index` is its own index (its name in `dispatch`).
    pub fn update(&mut self, index: usize, railway: &Railway, dispatch: &mut Dispatch, dt: f32) {
        match self.state {
            TrainState::Away { left } => {
                let left = left - dt;
                self.state = TrainState::Away { left };
                if left <= 0.0 {
                    self.appear(index, railway, dispatch);
                }
                return;
            }
            TrainState::Dwelling { left } => {
                let left = (left - dt).max(0.0);
                self.state = TrainState::Dwelling { left };
                self.extend_authority(index, railway, dispatch, dt);
                let route = &railway.routes[self.route];
                let at_end = self.next_stop >= route.stops.len();
                if left <= 0.0 {
                    if at_end && !route.ends_off_map {
                        self.turn_back(index, railway, dispatch);
                    } else if !(at_end && self.rider.is_some()) {
                        // (with the player aboard, it stays at the last stop before the edge of the map)
                        self.state = TrainState::Running;
                    }
                }
            }
            TrainState::Running => {
                self.extend_authority(index, railway, dispatch, dt);
                self.drive(railway, dt);
            }
        }
        self.release_behind(index, railway, dispatch);
        let route = &railway.routes[self.route];
        if route.ends_off_map && self.front >= route.path.length() - END_MARGIN && self.rider.is_none() {
            // off the edge of the map: back later the other way
            dispatch.release_all(index);
            self.route = railway.return_route(self.route);
            self.state = TrainState::Away { left: OFF_MAP_TIME };
        }
    }

    /// Comes onto the map at the start of its route (or, if the route starts at a station, stands
    /// at its first stop), once the line ahead is free.
    fn appear(&mut self, index: usize, railway: &Railway, dispatch: &mut Dispatch) {
        let route = &railway.routes[self.route];
        let at_station = !route.starts_off_map && !route.stops.is_empty();
        let front = if at_station { self.stopping_point(route, 0) } else { self.length + END_MARGIN };
        let Some(&first_hold) = route.holds.iter().find(|hold| **hold > front) else { return };
        if !dispatch.try_reserve(index, &Self::edges_between(route, front - self.length, first_hold)) {
            self.state = TrainState::Away { left: APPEAR_RETRY };
            return;
        }
        self.front = front;
        self.authority = first_hold;
        self.released = 0;
        self.waiting = 0.0;
        if at_station {
            self.speed = 0.0;
            self.next_stop = 1;
            self.state = TrainState::Dwelling { left: TERMINUS_DWELL };
        } else {
            self.next_stop = 0;
            self.speed = self.allowed_speed(route, false, 0.0);
            self.state = TrainState::Running;
        }
    }

    /// Takes the line up to the next hold when the train is near the end of what it holds.
    fn extend_authority(&mut self, index: usize, railway: &Railway, dispatch: &mut Dispatch, dt: f32) {
        let route = &railway.routes[self.route];
        let Some(&next_hold) = route.holds.iter().find(|hold| **hold > self.authority + STOP_TOLERANCE) else { return };
        let braking_distance = self.speed * self.speed / (2.0 * self.performance.braking);
        if self.front + braking_distance + AUTHORITY_LOOKAHEAD < self.authority {
            return;
        }
        let edges = Self::edges_between(route, self.authority, next_hold);
        if dispatch.try_reserve(index, &edges) {
            self.authority = next_hold;
            self.waiting = 0.0;
            return;
        }
        if self.speed < STANDING_SPEED {
            self.waiting += dt;
            if self.waiting > MAX_WAIT {
                dispatch.reserve(index, &edges);
                self.authority = next_hold;
                self.waiting = 0.0;
            }
        }
    }

    /// The highest speed allowed now: the line's limits under the train, and braking in time for
    /// the limits ahead, the next stop (unless `driven`: the player stops where they like) and
    /// the end of the line it holds.
    /// `lookahead` is how far it goes before the speed is chosen again (it brakes that much
    /// early, m).
    fn allowed_speed(&self, route: &Route, driven: bool, lookahead: f32) -> f32 {
        let path = &route.path;
        let braking = self.performance.braking;
        let curve = |distance: f32, speed: f32| (speed * speed + 2.0 * braking * distance.max(0.0)).sqrt();
        // under the train
        let mut allowed = self.performance.max_speed.min(path.limit_between(self.rear(), self.front));
        // ahead, within braking distance from the top speed: each segment's limit from its start,
        // each curve's at its point
        let horizon = self.front + self.performance.max_speed * self.performance.max_speed / (2.0 * braking);
        let mut segment = path.distances.partition_point(|start| *start <= self.front);
        while segment < path.steps.len() && path.distances[segment] < horizon {
            let distance = path.distances[segment] - self.front - lookahead;
            allowed = allowed.min(curve(distance, path.limits[segment]).min(curve(distance, path.curve_limits[segment])));
            segment += 1;
        }
        let mut stopping_at = vec![self.limit_of_travel(route)];
        if !driven && self.next_stop < route.stops.len() {
            stopping_at.push(self.stopping_point(route, self.next_stop));
        }
        let off_map_end = route.ends_off_map && self.rider.is_none() && self.authority >= path.length() - STOP_TOLERANCE;
        for point in stopping_at {
            if off_map_end && point >= path.length() - STOP_TOLERANCE {
                // it runs on off the map
                continue;
            }
            let distance = point - self.front;
            let creep = if distance > STOP_TOLERANCE { CREEP_SPEED } else { 0.0 };
            allowed = allowed.min(curve(distance, 0.0).max(creep));
        }
        allowed
    }

    /// Runs along the route: under its own control, or the player's (still kept to the limits and
    /// the line it holds).
    fn drive(&mut self, railway: &Railway, dt: f32) {
        let route = &railway.routes[self.route];
        let driven = self.rider.is_some_and(|rider| rider.driving);
        let allowed = self.allowed_speed(route, driven, self.speed * dt);
        let Performance { acceleration, braking, .. } = self.performance;
        let wanted = if driven {
            if self.throttle > 0.0 {
                self.speed + acceleration * self.throttle * dt
            } else if self.throttle < 0.0 {
                self.speed + braking * self.throttle * dt
            } else {
                self.speed - COASTING_DECELERATION * dt
            }
        } else if self.speed < allowed {
            self.speed + acceleration * dt
        } else {
            allowed
        };
        let wanted = wanted.max(0.0);
        self.speed = if wanted > allowed { (self.speed - braking * EMERGENCY_BRAKING * dt).max(allowed) } else { wanted };
        let mut front = self.front + self.speed * dt;
        let limit = self.limit_of_travel(route);
        let runs_off_map = route.ends_off_map && self.rider.is_none() && limit >= route.path.length() - STOP_TOLERANCE;
        if !runs_off_map && front >= limit - STOP_TOLERANCE {
            front = front.min(limit);
            if limit - front <= STOP_TOLERANCE {
                self.speed = 0.0;
            }
        }
        // calling at the next stop
        if self.next_stop < route.stops.len() {
            let point = self.stopping_point(route, self.next_stop);
            if driven {
                if self.speed < STANDING_SPEED && (front - point).abs() < DRIVEN_STOP_WINDOW {
                    self.call_at_stop(railway, route);
                } else if front > point + DRIVEN_STOP_WINDOW {
                    self.next_stop += 1;
                }
            } else if front >= point - STOP_TOLERANCE {
                front = point;
                self.speed = 0.0;
                self.call_at_stop(railway, route);
            }
        }
        self.front = front;
    }

    /// Stands at the next stop for as long as its kind of stop asks.
    fn call_at_stop(&mut self, railway: &Railway, route: &Route) {
        let station = &railway.scenery.stations[route.stops[self.next_stop].station as usize];
        self.next_stop += 1;
        let last = self.next_stop >= route.stops.len();
        let driven = self.rider.is_some_and(|rider| rider.driving);
        let dwell = match (driven, last && !route.ends_off_map, station.kind) {
            // the player leaves when they like, but turning back takes a while
            (true, false, _) => 0.0,
            (true, true, _) => HALT_DWELL,
            (false, true, _) => TERMINUS_DWELL,
            (false, false, StationKind::Station) => STATION_DWELL,
            (false, false, StationKind::Halt) => HALT_DWELL,
        };
        self.state = TrainState::Dwelling { left: dwell };
    }

    /// Gives back the edges its back has passed.
    fn release_behind(&mut self, index: usize, railway: &Railway, dispatch: &mut Dispatch) {
        let path = &railway.routes[self.route].path;
        let rear = self.rear();
        while self.released < path.steps.len() && path.distances[self.released + 1] < rear {
            dispatch.release(index, path.steps[self.released].edge);
            self.released += 1;
        }
    }

    /// At the end of its route at a terminus: sets off back on the service's other route, its
    /// last car now leading.
    fn turn_back(&mut self, index: usize, railway: &Railway, dispatch: &mut Dispatch) {
        self.route = railway.return_route(self.route);
        let route = &railway.routes[self.route];
        // the new front is where the back was: the routes share these tracks the other way round
        let rear = self.rear();
        let new_front = route.path.length() - rear;
        dispatch.release_all(index);
        dispatch.reserve(index, &Self::edges_between(route, new_front - self.length, new_front));
        self.front = new_front;
        self.authority = new_front;
        self.released = route.path.distances.partition_point(|start| *start <= new_front - self.length).saturating_sub(1);
        self.next_stop = route.stops.iter().enumerate().position(|(stop, _)| self.stopping_point(route, stop) > new_front + TURN_BACK_SLACK).unwrap_or(route.stops.len());
        self.cars.reverse();
        for car in &mut self.cars {
            car.reversed = !car.reversed;
        }
        if let Some(rider) = &mut self.rider {
            rider.car = self.cars.len() - 1 - rider.car;
        }
        self.speed = 0.0;
        self.waiting = 0.0;
        self.state = TrainState::Running;
    }
}
