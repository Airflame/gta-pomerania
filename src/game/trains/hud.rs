//! The trains on the HUD: the panel when riding one (speed, the train and where it goes, the next
//! stop), the departures at a platform, and the trains on the minimap and the railway map.

use super::super::overlay::{BLINK_ON, BLINK_RATE, FLIGHT_LINE, KMH_PER_MS, ON_FOOT_HINT_SIZE, SPEED_RIGHT, SPEED_SIZE, UNIT_LEFT, UNIT_SIZE, VEHICLE_NAME, WARNING};
use super::Game;
use crate::ui::map::{Pose, TrainMarker};
use crate::ui::neon::{CYAN, LAVENDER, PINK, SUNSET};
use crate::vehicle::train::{Train, TrainState};
use crate::world::railway::{Railway, END_MARGIN};
use macroquad::prelude::*;

/// Trains on the minimap.
const TRAIN_DOT: Color = Color::from_rgba(255, 214, 60, 255);
/// The departures of a station are shown within this distance of its platforms, m: the next
/// this many trains, as lines this far apart (pixels) at this size.
const DEPARTURES_REACH: f32 = 40.0;
const DEPARTURE_COUNT: usize = 3;
const DEPARTURE_SPACING: f32 = 26.0;
const DEPARTURE_SIZE: f32 = 20.0;
const DEPARTURES_HEADING_SIZE: f32 = 24.0;
/// For the departures, trains are reckoned to run at this average speed, m/s, and to stand this
/// long at each stop on the way, s.
const ESTIMATE_SPEED: f32 = 28.0;
const ESTIMATE_DWELL: f32 = 25.0;
/// A train standing this near (m) a stop counts as at it.
const AT_STOP: f32 = 30.0;
/// Seconds in a minute.
const SECONDS_PER_MINUTE: f32 = 60.0;

/// Roughly when `train` reaches stop `stop` of its route, s from now (0: it stands there).
fn arrival_estimate(train: &Train, railway: &Railway, stop: usize) -> f32 {
    let route = &railway.routes[train.route];
    let point = train.stopping_point(route, stop);
    let stops_between = stop.saturating_sub(train.next_stop) as f32;
    match train.state {
        TrainState::Away { left } => left.max(0.0) + (point - train.length - END_MARGIN) / ESTIMATE_SPEED + stops_between * ESTIMATE_DWELL,
        TrainState::Dwelling { left } if stop + 1 == train.next_stop => -left,
        TrainState::Dwelling { left } => left + (point - train.front) / ESTIMATE_SPEED + stops_between * ESTIMATE_DWELL,
        TrainState::Running => (point - train.front).max(0.0) / ESTIMATE_SPEED + stops_between * ESTIMATE_DWELL,
    }
}

impl Game {
    /// The panel for the ridden train, right-aligned at `right` upwards from `baseline`: its
    /// speed, the service and where it goes, the next stop, and the controls.
    pub(in crate::game) fn draw_train_panel(&mut self, right: f32, baseline: f32) {
        let Some(index) = self.riding else { return };
        let railway = &self.world.railway;
        let train = &self.trains.trains.trains[index];
        let route = &railway.routes[train.route];
        let spec = railway.spec_of(train.route);
        let station_name = |stop: usize| railway.scenery.stations[route.stops[stop].station as usize].name.as_str();
        let status = match train.state {
            TrainState::Dwelling { left } if train.next_stop > 0 => {
                let at = station_name(train.next_stop - 1);
                if train.next_stop >= route.stops.len() && !route.ends_off_map {
                    format!("{at} - the last stop")
                } else if train.driven() {
                    format!("{at} - W: shut the doors and go")
                } else if train.held_up() {
                    format!("{at} - waiting for the line ahead")
                } else if left > 0.0 {
                    format!("{at} - departs in {left:.0} s")
                } else {
                    format!("{at} - departing")
                }
            }
            TrainState::Away { .. } => "The edge of the map - setting off back".to_string(),
            _ if train.held_up() => "Waiting for the line ahead".to_string(),
            _ if train.next_stop < route.stops.len() => {
                let distance = train.stopping_point(route, train.next_stop) - train.front;
                format!("Next: {}   {:.1} km", station_name(train.next_stop), distance.max(0.0) / 1000.0)
            }
            _ if route.ends_off_map => "Towards the edge of the map, to turn back there".to_string(),
            _ => format!("Arriving at {}", route.destination),
        };
        let driving = train.rider.is_some_and(|rider| rider.driving);
        let controls = if driving {
            let throttle = if train.throttle > 0.0 { format!("power {:.0}%", train.throttle * 100.0) } else if train.throttle < 0.0 { "brake".to_string() } else { "coast".to_string() };
            format!("DRIVING   limit {:.0} km/h   {throttle}", train.line_limit(route) * KMH_PER_MS)
        } else {
            format!("{}   F: get off when stopped   V: view", self.offer_text())
        };
        let (speed, title) = (train.speed, format!("{} to {}", spec.name(), route.destination));
        self.hud.neon_right(&format!("{:.0}", speed * KMH_PER_MS), right - SPEED_RIGHT, baseline, SPEED_SIZE, CYAN);
        self.hud.neon("km/h", right - UNIT_LEFT, baseline, UNIT_SIZE, PINK);
        self.hud.neon_right(&title, right, baseline - VEHICLE_NAME.0, VEHICLE_NAME.1, LAVENDER);
        self.hud.neon_right(&status, right, baseline - FLIGHT_LINE.0, FLIGHT_LINE.1, CYAN);
        let blink = (get_time() * BLINK_RATE).fract() < BLINK_ON;
        if !driving || blink || train.speed > 0.0 {
            self.hud.neon_right(&controls, right, baseline - WARNING.0, ON_FOOT_HINT_SIZE, if driving { PINK } else { LAVENDER });
        }
    }

    /// Near a station's platforms on foot: the next trains calling there, right-aligned at `right`
    /// upwards from `baseline`. Returns whether it drew them.
    pub(in crate::game) fn draw_departures(&mut self, right: f32, baseline: f32) -> bool {
        let Some(person) = self.on_foot.as_ref().filter(|_| self.inside.is_none()) else { return false };
        let railway = &self.world.railway;
        let Some(station) = railway.station_near(person.position, DEPARTURES_REACH) else { return false };
        let mut departures: Vec<(f32, String, bool)> = Vec::new();
        for train in &self.trains.trains.trains {
            let route = &railway.routes[train.route];
            let first = match train.state {
                TrainState::Dwelling { .. } => train.next_stop.saturating_sub(1),
                _ => train.next_stop,
            };
            let Some(stop) = (first..route.stops.len()).find(|stop| route.stops[*stop].station == station) else { continue };
            let estimate = arrival_estimate(train, railway, stop);
            let standing = train.standing() && (train.stopping_point(route, stop) - train.front).abs() < AT_STOP;
            // a train that ends here sets off back the other way
            let destination = if stop + 1 == route.stops.len() && !route.ends_off_map { &railway.routes[railway.return_route(train.route)].destination } else { &route.destination };
            departures.push((estimate, format!("{} to {}", railway.spec_of(train.route).name(), destination), standing));
        }
        departures.sort_by(|(time_a, ..), (time_b, ..)| time_a.total_cmp(time_b));
        let name = railway.scenery.stations[station as usize].name.to_uppercase();
        let mut line = baseline;
        for (estimate, title, standing) in departures.iter().take(DEPARTURE_COUNT).rev() {
            let when = if *standing {
                "now - F: board".to_string()
            } else if *estimate < SECONDS_PER_MINUTE {
                "under 1 min".to_string()
            } else {
                format!("{:.0} min", estimate / SECONDS_PER_MINUTE)
            };
            self.hud.neon_right(&format!("{title}   {when}"), right, line, DEPARTURE_SIZE, if *standing { SUNSET } else { CYAN });
            line -= DEPARTURE_SPACING;
        }
        if departures.is_empty() {
            self.hud.neon_right("no trains", right, line, DEPARTURE_SIZE, LAVENDER);
            line -= DEPARTURE_SPACING;
        }
        self.hud.neon_right(&format!("{name} - departures"), right, line, DEPARTURES_HEADING_SIZE, PINK);
        true
    }

    /// The trains on the minimap: a dot per car of the trains near the player, one for the others.
    pub(in crate::game) fn train_dots(&self) -> Vec<(Vec2, Color)> {
        let railway = &self.world.railway;
        let mut dots = Vec::new();
        for (index, train) in self.trains.trains.trains.iter().enumerate() {
            if !train.visible() {
                continue;
            }
            match self.trains.poses_of(index) {
                Some(poses) => dots.extend(poses.iter().map(|pose| (pose.position, TRAIN_DOT))),
                None => dots.push((railway.routes[train.route].path.at(train.front - train.length * 0.5).point, TRAIN_DOT)),
            }
        }
        dots
    }

    /// The trains on the railway map, each at its middle.
    pub(in crate::game) fn train_markers(&self) -> Vec<TrainMarker> {
        let trains = self.trains.trains.trains.iter().filter(|train| train.visible());
        trains
            .map(|train| {
                let middle = self.world.railway.routes[train.route].path.at(train.front - train.length * 0.5);
                TrainMarker { pose: Pose { position: middle.point, heading: middle.direction.to_angle() }, route: train.route }
            })
            .collect()
    }
}
