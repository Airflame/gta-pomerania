//! A train running its service: away off the map, running along its route (braking in time for
//! speed limits, its next stop and the end of the line it holds) or standing at a stop, and
//! turning back at a terminus. At a stop its doors open towards the platform, and shut before it
//! leaves. The player can ride along or drive it.

use super::consist::{Car, Performance};
use super::dispatch::{Claim, Dispatch, Plan};
use crate::world::perp;
use crate::world::railway::{Railway, Route, StationKind, Step, END_MARGIN};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub enum TrainState {
    /// off the map (or not yet started): it appears at the start of its route this many seconds
    /// from now, once the line ahead is free
    Away { left: f32 },
    Running,
    /// at a stop, leaving this many seconds from now at the earliest
    Dwelling { left: f32 },
}

/// The player on board: in which car, and whether driving.
#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub struct Rider {
    pub car: usize,
    pub driving: bool,
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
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
    /// how far its doors are open (0 shut, 1 open), and those of which sides open at this stop
    /// (left and right, seen the way it goes)
    pub doors: f32,
    door_sides: [bool; 2],
    pub rider: Option<Rider>,
    /// the player's controls when driving: -1 (full brake) to 1 (full power)
    pub throttle: f32,
}

/// How long trains stand at halts and stations, at a terminus before turning back, and how long
/// they are away off the map before coming back, s.
const HALT_DWELL: f32 = 18.0;
const STATION_DWELL: f32 = 25.0;
const TERMINUS_DWELL: f32 = 45.0;
pub const OFF_MAP_TIME: f32 = 60.0;
/// With the player aboard it stands at the edge at least this long, s.
const EDGE_TIME: f32 = 8.0;
/// A train asks for the line ahead this far before it would have to start braking for its end, m.
const AUTHORITY_LOOKAHEAD: f32 = 400.0;
/// A train kept waiting this long for the line is let go anyway (so no tangle lasts for ever), s.
/// Waiting for one to come the whole way along a single track takes up to about 15 minutes.
const MAX_WAIT: f32 = 1800.0;
/// The doors take this long to open or shut; a train starts to shut them this long before it is to
/// leave, once the line ahead is free, s. People can pass while they are open this far.
const DOOR_TIME: f32 = 1.6;
const SHUTTING_TIME: f32 = 2.5;
const PASSABLE_DOORS: f32 = 0.7;
/// The platform at a stop is looked for this far beside the middle of the track, m.
const PLATFORM_PROBES: [f32; 3] = [2.0, 2.6, 3.4];
/// A train at a stop asks for the line ahead this long before it leaves, s.
const ROUTE_SETTING_TIME: f32 = 5.0;
/// A train held up asks for the line again this often, s.
const ASK_INTERVAL: f32 = 1.0;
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
            doors: 0.0,
            door_sides: [false; 2],
            rider: None,
            throttle: 0.0,
        }
    }

    /// Is it on the map? (Where the player is, it is seen also at its edge.)
    pub fn visible(&self) -> bool {
        !matches!(self.state, TrainState::Away { .. }) || self.rider.is_some()
    }

    pub fn standing(&self) -> bool {
        self.visible() && self.speed < STANDING_SPEED
    }

    pub fn rear(&self) -> f32 {
        self.front - self.length
    }

    /// Is it standing, on the line or at a stop, held up by a train on the line ahead?
    pub fn held_up(&self) -> bool {
        self.standing() && self.waiting > 0.0
    }

    /// Can people pass through the doors on the left and on the right of the car numbered `car`,
    /// as seen along its own front?
    pub fn open_doors(&self, car: usize) -> [bool; 2] {
        self.door_openness(car).map(|open| open > PASSABLE_DOORS)
    }

    /// How far the doors on the left and on the right of the car numbered `car` are open (0..1),
    /// as seen along its own front.
    pub fn door_openness(&self, car: usize) -> [f32; 2] {
        let [left, right] = self.door_sides.map(|side| if side { self.doors } else { 0.0 });
        if self.cars[car].reversed { [right, left] } else { [left, right] }
    }

    /// The car the driver sits in: the leading one, or on a train with a cab at one end only, the
    /// one with that.
    pub fn cab_car(&self) -> usize {
        self.cars.iter().position(|car| car.kind.has_cab()).unwrap_or(0)
    }

    /// Is the player driving it?
    pub fn driven(&self) -> bool {
        self.rider.is_some_and(|rider| rider.driving)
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

    /// How far its front may go: the end of the line it holds, or with the player aboard, the edge
    /// of the map.
    fn limit_of_travel(&self, route: &Route) -> f32 {
        if self.rider.is_some() { self.authority.min(route.path.length() - END_MARGIN) } else { self.authority }
    }

    /// The steps of the path between distances `from` and `to`.
    fn steps_between(route: &Route, from: f32, to: f32) -> Vec<Step> {
        let path = &route.path;
        let first = path.distances.partition_point(|start| *start <= from).saturating_sub(1);
        let last = path.distances.partition_point(|start| *start < to).saturating_sub(1).min(path.steps.len() - 1);
        path.steps[first..=last.max(first)].to_vec()
    }

    /// The line from `from` on to the first hold after `after` on route `route_index`, that hold,
    /// and the next one where trains pass.
    fn claim(&self, railway: &Railway, route_index: usize, from: f32, after: f32) -> Option<(Claim, f32, f32)> {
        let route = &railway.routes[route_index];
        let first = route.holds.iter().position(|hold| hold.distance > after + STOP_TOLERANCE)?;
        let hold = route.holds[first];
        let passing = route.holds[first..].iter().find(|next| next.passing).map_or(route.path.length(), |next| next.distance);
        let beyond = if hold.passing { Vec::new() } else { Self::steps_between(route, hold.distance, passing) };
        let place = self.standing_at(railway, route_index, passing).0;
        Some((Claim { taken: Self::steps_between(route, from, hold.distance), beyond, place }, hold.distance, passing))
    }

    /// What it stands on at `hold`, a hold of route `route_index` where trains pass (nothing if the
    /// line leaves the map there), and from which route and distance it goes on: at the end of the
    /// route it has turned back.
    fn standing_at(&self, railway: &Railway, route_index: usize, hold: f32) -> (Vec<Step>, usize, f32) {
        let route = &railway.routes[route_index];
        if route.holds.last().is_some_and(|last| hold < last.distance - STOP_TOLERANCE) {
            return (Self::steps_between(route, hold - self.length, hold), route_index, hold);
        }
        if route.ends_off_map || route.stops.is_empty() {
            return (Vec::new(), route_index, route.path.length());
        }
        let back_index = railway.return_route(route_index);
        let back = &railway.routes[back_index];
        let new_front = back.path.length() - (self.stopping_point(route, route.stops.len() - 1) - self.length);
        (Self::steps_between(back, new_front - self.length, new_front), back_index, new_front)
    }

    /// What it does from `hold` on, a hold of route `route_index` where trains pass.
    fn plan_from(&self, railway: &Railway, route_index: usize, hold: f32) -> Plan {
        let (resting, next_route, front) = self.standing_at(railway, route_index, hold);
        let next = self.claim(railway, next_route, front, front).map(|(claim, ..)| claim).unwrap_or_default();
        Plan { resting, next }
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
                self.extend_authority(index, railway, dispatch, dt);
                let route = &railway.routes[self.route];
                let at_end = self.next_stop >= route.stops.len();
                let turns_back = at_end && !route.ends_off_map;
                let ready = turns_back || if self.driven() { self.throttle > 0.0 } else { self.waiting <= 0.0 };
                let left = (left - dt).max(if ready { 0.0 } else { SHUTTING_TIME });
                self.state = TrainState::Dwelling { left };
                let shutting = ready && left < SHUTTING_TIME;
                self.doors = (self.doors + if shutting { -dt } else { dt } / DOOR_TIME).clamp(0.0, 1.0);
                if left <= 0.0 && self.doors <= 0.0 {
                    if turns_back {
                        self.turn_back(index, railway, dispatch);
                    } else {
                        self.state = TrainState::Running;
                    }
                }
            }
            TrainState::Running => {
                self.doors = 0.0;
                self.extend_authority(index, railway, dispatch, dt);
                self.drive(railway, dt);
            }
        }
        self.release_behind(index, railway, dispatch);
        let route = &railway.routes[self.route];
        if route.ends_off_map && self.front >= route.path.length() - END_MARGIN - STOP_TOLERANCE {
            // off the edge of the map: back later the other way. With the player aboard it stands
            // there meanwhile, out of the other trains' way as if it were off the map.
            dispatch.release_all(index);
            self.route = railway.return_route(self.route);
            self.state = TrainState::Away { left: if self.rider.is_some() { EDGE_TIME } else { OFF_MAP_TIME } };
            if self.rider.is_some() {
                self.lead_with_last_car();
                self.front = self.length + END_MARGIN;
                self.speed = 0.0;
                self.next_stop = 0;
            }
        }
    }

    /// Comes onto the map at the start of its route (or, if the route starts at a station, stands
    /// at its first stop), once the line ahead is free.
    fn appear(&mut self, index: usize, railway: &Railway, dispatch: &mut Dispatch) {
        let route = &railway.routes[self.route];
        let at_station = !route.starts_off_map && !route.stops.is_empty();
        let front = if at_station { self.stopping_point(route, 0) } else { self.length + END_MARGIN };
        let Some((claim, first_hold, passing)) = self.claim(railway, self.route, front - self.length, front) else { return };
        if !dispatch.try_reserve(index, claim, self.plan_from(railway, self.route, passing), 0.0, true) {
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
            self.door_sides = Self::platform_sides(railway, route, route.stops[0].distance);
        } else {
            self.next_stop = 0;
            self.speed = if self.rider.is_some() { 0.0 } else { self.allowed_speed(route, false, 0.0) };
            self.state = TrainState::Running;
        }
    }

    /// Takes the line up to the next hold when the train is near the end of what it holds.
    fn extend_authority(&mut self, index: usize, railway: &Railway, dispatch: &mut Dispatch, dt: f32) {
        let route = &railway.routes[self.route];
        if self.authority >= route.path.length() - END_MARGIN {
            return;
        }
        // (while it has yet to call at a stop, or stands at one for a while, others may use the line)
        let stops_first = self.next_stop < route.stops.len() && self.stopping_point(route, self.next_stop) <= self.authority && !self.driven();
        let stays = matches!(self.state, TrainState::Dwelling { left } if left > ROUTE_SETTING_TIME);
        if stops_first || stays {
            return;
        }
        let braking_distance = self.speed * self.speed / (2.0 * self.performance.braking);
        if self.front + braking_distance + AUTHORITY_LOOKAHEAD < self.authority {
            return;
        }
        // (standing, it counts the time it waits, and asks again every so often)
        let standing = self.speed < STANDING_SPEED;
        let waited_before = self.waiting;
        if standing {
            self.waiting += dt;
            if waited_before > 0.0 && (waited_before / ASK_INTERVAL).floor() == (self.waiting / ASK_INTERVAL).floor() {
                return;
            }
        }
        let Some((claim, next_hold, passing)) = self.claim(railway, self.route, self.authority, self.authority) else { return };
        let plan = self.plan_from(railway, self.route, passing);
        let passable = route.holds.iter().any(|hold| hold.passing && (hold.distance - self.authority).abs() < STOP_TOLERANCE);
        if dispatch.try_reserve(index, claim.clone(), plan.clone(), self.waiting, passable) {
            self.authority = next_hold;
            self.waiting = 0.0;
            return;
        }
        if standing && self.waiting > MAX_WAIT {
            dispatch.reserve(index, &claim.taken, plan);
            self.authority = next_hold;
            self.waiting = 0.0;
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
        let driven = self.driven();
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
        self.door_sides = Self::platform_sides(railway, route, route.stops[self.next_stop].distance);
        self.next_stop += 1;
        let last = self.next_stop >= route.stops.len();
        let dwell = match (self.driven(), last && !route.ends_off_map, station.kind) {
            // the player leaves when they like, but turning back takes a while
            (true, false, _) => 0.0,
            (true, true, _) => HALT_DWELL,
            (false, true, _) => TERMINUS_DWELL,
            (false, false, StationKind::Station) => STATION_DWELL,
            (false, false, StationKind::Halt) => HALT_DWELL,
        };
        self.state = TrainState::Dwelling { left: dwell };
    }

    /// On which sides of the track (left, right) there is a platform at `distance` along `route`:
    /// on the right if none is found.
    fn platform_sides(railway: &Railway, route: &Route, distance: f32) -> [bool; 2] {
        let place = route.path.at(distance);
        let right = perp(place.direction);
        let sides = [-1.0, 1.0].map(|side| PLATFORM_PROBES.iter().any(|across| railway.platform_top(place.point + right * (side * across)).is_some()));
        if sides == [false; 2] { [false, true] } else { sides }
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

    /// At the end of its route: sets off back on the service's other route, its last car now
    /// leading.
    fn turn_back(&mut self, index: usize, railway: &Railway, dispatch: &mut Dispatch) {
        // the new front is where the back was: the routes share these tracks the other way round
        let rear = self.rear();
        self.route = railway.return_route(self.route);
        let route = &railway.routes[self.route];
        let new_front = route.path.length() - rear;
        dispatch.release_all(index);
        let standing_on = Self::steps_between(route, new_front - self.length, new_front);
        let next = self.claim(railway, self.route, new_front, new_front).map(|(claim, ..)| claim).unwrap_or_default();
        dispatch.reserve(index, &standing_on, Plan { resting: standing_on.clone(), next });
        self.front = new_front;
        self.authority = new_front;
        self.released = route.path.distances.partition_point(|start| *start <= new_front - self.length).saturating_sub(1);
        self.next_stop = route.stops.iter().enumerate().position(|(stop, _)| self.stopping_point(route, stop) > new_front + TURN_BACK_SLACK).unwrap_or(route.stops.len());
        self.lead_with_last_car();
        self.speed = 0.0;
        self.waiting = 0.0;
        self.state = TrainState::Running;
    }

    /// Sets it going the other way where it stands: its last car now leads.
    fn lead_with_last_car(&mut self) {
        self.cars.reverse();
        for car in &mut self.cars {
            car.reversed = !car.reversed;
        }
        let cab_car = self.cab_car();
        if let Some(rider) = &mut self.rider {
            // (the driver walks to the cab at the other end)
            rider.car = if rider.driving { cab_car } else { self.cars.len() - 1 - rider.car };
        }
    }
}
