//! The passenger services, after the real ones (2026), and their routes: one each way along the
//! tracks, with the stations stopped at. A service runs between two termini: a station on the
//! map, where its trains turn back, or the point where its line leaves the map (its trains leave
//! there, and come back later the other way).

use super::graph::{Gauge, Step, TrackGraph};
use super::path::TrackPath;
use super::stations::Station;
use crate::osm::{self, MapData};
use crate::vehicle::train::Consist;
use crate::world::elevation::Elevation;
use macroquad::math::Vec2;
use std::collections::HashSet;

/// Where a service starts or ends.
#[derive(Clone, Copy, Debug)]
pub enum Terminus {
    /// a station on the map, where the trains turn back
    Station(&'static str),
    /// the track leaves the map near this point, towards this town
    OffMap { towards: &'static str, latitude: f64, longitude: f64 },
}

/// A passenger service.
#[derive(Clone, Copy, Debug)]
pub struct ServiceSpec {
    pub operator: &'static str,
    /// the railway line's number (empty for the narrow gauge)
    pub line: &'static str,
    pub from: Terminus,
    /// stations it passes on the way, in order (to pick the line where there is a choice)
    pub via: &'static [&'static str],
    pub to: Terminus,
    pub consist: Consist,
    /// the stations it stops at (None: every one on the way)
    pub stops: Option<&'static [&'static str]>,
    /// how many trains run it
    pub trains: usize,
}

/// The off-map ends of the lines (where their tracks leave the map).
const TOWARDS_SLUPSK: Terminus = Terminus::OffMap { towards: "Słupsk", latitude: 54.42861, longitude: 16.90842 };
const TOWARDS_SZCZECIN_BY_202: Terminus = Terminus::OffMap { towards: "Szczecin Główny", latitude: 53.81545, longitude: 15.83196 };
const TOWARDS_SZCZECIN_BY_402: Terminus = Terminus::OffMap { towards: "Szczecin Główny", latitude: 54.08749, longitude: 15.33416 };
const TOWARDS_SZCZECINEK: Terminus = Terminus::OffMap { towards: "Szczecinek", latitude: 53.85265, longitude: 16.36962 };

/// The services: Polregio's regional trains on lines 202 (Słupsk – Sławno – Koszalin – Białogard
/// – Szczecin), 402 (Koszalin – Kołobrzeg, and on from Kołobrzeg through Trzebiatów to Szczecin),
/// 427 (Koszalin – Mielno, reopened in 2024), 404 (Kołobrzeg – Białogard – Szczecinek) and 418
/// (Darłowo – Sławno, running on to Słupsk), PKP Intercity's fast trains on line 202 and to
/// Kołobrzeg over line 404, and the Koszalin narrow-gauge railway's tourist train to Rosnowo.
pub const SERVICES: [ServiceSpec; 9] = [
    ServiceSpec {
        operator: "Polregio",
        line: "202",
        from: TOWARDS_SLUPSK,
        via: &["Sławno", "Koszalin", "Białogard"],
        to: TOWARDS_SZCZECIN_BY_202,
        consist: Consist::Electric(3),
        stops: None,
        trains: 6,
    },
    ServiceSpec {
        operator: "PKP Intercity",
        line: "202",
        from: TOWARDS_SLUPSK,
        via: &["Sławno", "Koszalin", "Białogard"],
        to: TOWARDS_SZCZECIN_BY_202,
        consist: Consist::Intercity,
        stops: Some(&["Sławno", "Koszalin", "Białogard"]),
        trains: 2,
    },
    ServiceSpec {
        operator: "Polregio",
        line: "402",
        from: Terminus::Station("Koszalin"),
        via: &["Mścice", "Będzino"],
        to: Terminus::Station("Kołobrzeg"),
        consist: Consist::Electric(2),
        stops: None,
        trains: 3,
    },
    ServiceSpec {
        operator: "Polregio",
        line: "402",
        from: Terminus::Station("Kołobrzeg"),
        via: &["Karcino"],
        to: TOWARDS_SZCZECIN_BY_402,
        consist: Consist::Electric(2),
        stops: None,
        trains: 2,
    },
    ServiceSpec {
        operator: "Polregio",
        line: "427",
        from: Terminus::Station("Koszalin"),
        via: &["Mścice"],
        to: Terminus::Station("Mielno"),
        consist: Consist::Electric(2),
        stops: None,
        trains: 2,
    },
    ServiceSpec {
        operator: "Polregio",
        line: "404",
        from: Terminus::Station("Kołobrzeg"),
        via: &["Dygowo", "Karlino", "Białogard"],
        to: TOWARDS_SZCZECINEK,
        consist: Consist::Diesel,
        stops: None,
        trains: 2,
    },
    ServiceSpec {
        operator: "PKP Intercity",
        line: "404",
        from: Terminus::Station("Kołobrzeg"),
        via: &["Dygowo", "Karlino", "Białogard"],
        to: TOWARDS_SZCZECINEK,
        consist: Consist::Intercity,
        stops: Some(&["Kołobrzeg", "Białogard"]),
        trains: 1,
    },
    ServiceSpec {
        operator: "Polregio",
        line: "418",
        from: Terminus::Station("Darłowo"),
        via: &["Sławno"],
        to: TOWARDS_SLUPSK,
        consist: Consist::Diesel,
        stops: None,
        trains: 1,
    },
    ServiceSpec {
        operator: "Koszalińska Kolej Wąskotorowa",
        line: "",
        from: Terminus::Station("Koszalin Wąskotorowy"),
        via: &[],
        to: Terminus::Station("Rosnowo Wąskotorowe"),
        consist: Consist::NarrowGauge,
        stops: None,
        trains: 1,
    },
];

impl ServiceSpec {
    pub fn gauge(&self) -> Gauge {
        if self.consist == Consist::NarrowGauge { Gauge::Narrow } else { Gauge::Standard }
    }

    /// The name shown for its trains, e.g. "Polregio 202".
    pub fn name(&self) -> String {
        if self.line.is_empty() { self.operator.to_string() } else { format!("{} {}", self.operator, self.line) }
    }
}

impl Terminus {
    /// The name of the place the terminus stands for.
    pub fn name(&self) -> &'static str {
        match *self {
            Terminus::Station(name) => name,
            Terminus::OffMap { towards, .. } => towards,
        }
    }
}

/// Where a train stops: at a station, with its middle this far along the route's path.
#[derive(Clone, Copy, Debug)]
pub struct Stop {
    pub station: u32,
    pub distance: f32,
    /// trains coming the other way can pass one waiting here (it stands on a track of its own)
    pub passing: bool,
}

/// One way of a service along the tracks.
#[derive(Clone, Debug)]
pub struct Route {
    pub service: usize,
    pub path: TrackPath,
    pub stops: Vec<Stop>,
    /// the path starts or ends where the line leaves the map (trains appear or leave there)
    pub starts_off_map: bool,
    pub ends_off_map: bool,
    /// where it goes (shown on the trains)
    pub destination: &'static str,
    /// the level crossings on the way and their distances along the path
    pub crossings: Vec<(u32, f32)>,
    /// where a train's front may wait for the line ahead, ascending: short of each place where
    /// its track joins one that trains run the other way over, and at the end of the path
    pub holds: Vec<f32>,
}

/// A route reaches this far past a station terminus (where the trains wait to turn back), m.
const TERMINUS_LEAD: f32 = 200.0;
/// A route passes a station it goes via at a node this near the station's, m.
const VIA_REACH: f32 = 150.0;
/// A station is on a route when its node lies within this distance of the path, m.
const STOP_REACH: f32 = 150.0;
/// The tracks a terminus keeps for the trains turning back there reach this far past the end of
/// the train, m.
const TERMINUS_AREA_MARGIN: f32 = 30.0;

/// The station of `gauge` named `name`.
pub(super) fn station_named(stations: &[Station], name: &str, gauge: Gauge) -> Option<usize> {
    stations.iter().position(|station| station.name == name && station.gauge == gauge)
}

/// The point a terminus stands for.
fn terminus_point(terminus: &Terminus, stations: &[Station], gauge: Gauge) -> Option<Vec2> {
    match *terminus {
        Terminus::Station(name) => Some(stations[station_named(stations, name, gauge)?].position),
        Terminus::OffMap { latitude, longitude, .. } => Some(osm::project(latitude, longitude)),
    }
}

/// The steps of `steps` the other way round, in reverse order.
fn reversed(steps: &[Step]) -> Vec<Step> {
    steps.iter().rev().map(|step| Step { edge: step.edge, forward: !step.forward }).collect()
}

/// The way out of a service: from its first terminus through the stations it passes to the last,
/// reaching `TERMINUS_LEAD` past the stations it turns back at. Returns the first node and the
/// steps.
fn outbound_steps(graph: &TrackGraph, spec: &ServiceSpec, stations: &[Station]) -> Option<(u32, Vec<Step>)> {
    let gauge = spec.gauge();
    let start_node = graph.nearest_node(terminus_point(&spec.from, stations, gauge)?, gauge)?;
    let end_node = graph.nearest_node(terminus_point(&spec.to, stations, gauge)?, gauge)?;
    let mut steps: Vec<Step> = Vec::new();
    let mut node = start_node;
    for name in spec.via {
        let station = stations[station_named(stations, name, gauge)?].position;
        let heading = steps.last().map(|step| graph.direction(*step));
        let near_station = |candidate: u32| graph.nodes[candidate as usize].position.distance(station) < VIA_REACH;
        steps.extend(graph.route(node, heading, near_station, &HashSet::new())?);
        node = graph.end_of(start_node, &steps);
    }
    let heading = steps.last().map(|step| graph.direction(*step));
    steps.extend(graph.route(node, heading, |candidate| candidate == end_node, &HashSet::new())?);
    let mut start = start_node;
    if let (Terminus::Station(_), Some(first)) = (&spec.from, steps.first()) {
        let lead = graph.straight_on(start, -graph.direction(*first), TERMINUS_LEAD);
        start = graph.end_of(start, &lead);
        let mut with_lead = reversed(&lead);
        with_lead.extend(steps);
        steps = with_lead;
    }
    if let (Terminus::Station(_), Some(last)) = (&spec.to, steps.last()) {
        let end = graph.end_of(start, &steps);
        steps.extend(graph.straight_on(end, graph.direction(*last), TERMINUS_LEAD));
    }
    Some((start, steps))
}

/// The number of steps of `path` up to `distance` along it (rounded up to a whole step).
fn steps_until(path: &TrackPath, distance: f32) -> usize {
    path.distances.partition_point(|start| *start < distance).min(path.steps.len())
}

/// The way back: the reverse of the way out over the termini on the map (a train turning back
/// sets off on the track it came in on), and the cheapest route between them (on the right-hand
/// track).
fn return_steps(graph: &TrackGraph, spec: &ServiceSpec, stations: &[Station], start: u32, outbound: &TrackPath, train_length: f32) -> Option<(u32, Vec<Step>)> {
    let gauge = spec.gauge();
    let area = train_length * 0.5 + TERMINUS_AREA_MARGIN;
    let terminus_distance = |terminus: &Terminus| -> Option<f32> {
        match terminus {
            Terminus::Station(name) => Some(outbound.project(stations[station_named(stations, name, gauge)?].position, 0.0, outbound.length()).0),
            Terminus::OffMap { .. } => None,
        }
    };
    let head = match terminus_distance(&spec.from) {
        Some(distance) => steps_until(outbound, distance + area),
        None => 0,
    };
    let tail_from = match terminus_distance(&spec.to) {
        Some(distance) => steps_until(outbound, distance - area).saturating_sub(1).max(head),
        None => outbound.steps.len(),
    };
    let node_after = |count: usize| graph.end_of(start, &outbound.steps[..count]);
    let (middle_start, middle_end) = (node_after(tail_from), node_after(head));
    let mut steps = reversed(&outbound.steps[tail_from..]);
    let heading = steps.last().map(|step| graph.direction(*step)).or_else(|| outbound.steps.get(tail_from.wrapping_sub(1)).map(|step| -graph.direction(*step)));
    let avoid: HashSet<u32> = outbound.steps.iter().map(|step| step.edge).collect();
    steps.extend(graph.route(middle_start, heading, |node| node == middle_end, &avoid)?);
    steps.extend(reversed(&outbound.steps[..head]));
    Some((graph.end_of(start, &outbound.steps), steps))
}

/// The stops along `path`: the stations of the service's gauge (those it stops at) whose nodes lie
/// near it, between its termini, at their nodes' distances for now (see `Railway::place_stops`).
fn stops_along(path: &TrackPath, spec: &ServiceSpec, stations: &[Station], first: &Terminus, last: &Terminus) -> Vec<Stop> {
    let gauge = spec.gauge();
    let length = path.length();
    let bound = |terminus: &Terminus, default: f32| match terminus {
        Terminus::Station(name) => station_named(stations, name, gauge).map_or(default, |index| path.project(stations[index].position, 0.0, length).0),
        Terminus::OffMap { .. } => default,
    };
    let (low, high) = (bound(first, 0.0), bound(last, length));
    let mut stops: Vec<Stop> = stations
        .iter()
        .enumerate()
        .filter(|(_, station)| station.gauge == gauge && spec.stops.is_none_or(|names| names.contains(&station.name.as_str())))
        .filter_map(|(index, station)| {
            let (distance, offset) = path.project(station.position, 0.0, length);
            (offset < STOP_REACH && distance >= low - 1.0 && distance <= high + 1.0).then_some(Stop { station: index as u32, distance, passing: false })
        })
        .collect();
    stops.sort_by(|stop_a, stop_b| stop_a.distance.total_cmp(&stop_b.distance));
    stops
}

/// The two routes of `spec`, the service numbered `index` (out and back), if its line is on the
/// map.
pub(super) fn service_routes(graph: &TrackGraph, data: &MapData, elevation: &Elevation, stations: &[Station], spec: &ServiceSpec, index: usize) -> Option<[Route; 2]> {
    let train_length = spec.consist.length();
    let (start, steps) = outbound_steps(graph, spec, stations)?;
    let outbound = TrackPath::new(graph, data, elevation, start, steps);
    let (back_start, back_steps) = return_steps(graph, spec, stations, start, &outbound, train_length)?;
    let back = TrackPath::new(graph, data, elevation, back_start, back_steps);
    let off_map = |terminus: &Terminus| matches!(terminus, Terminus::OffMap { .. });
    let route = |path: TrackPath, first: &Terminus, last: &Terminus| Route {
        service: index,
        stops: stops_along(&path, spec, stations, first, last),
        path,
        starts_off_map: off_map(first),
        ends_off_map: off_map(last),
        destination: last.name(),
        crossings: Vec::new(),
        holds: Vec::new(),
    };
    Some([route(outbound, &spec.from, &spec.to), route(back, &spec.to, &spec.from)])
}
