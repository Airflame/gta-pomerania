//! The passenger services, after the real ones (2026), and their routes: one each way along the
//! tracks, with the stations stopped at. A service runs between two termini: a station on the
//! map, where its trains turn back, or the point where its line leaves the map (its trains leave
//! there, and come back later the other way).

use super::graph::{Gauge, Step, TrackGraph};
use super::path::TrackPath;
use super::platform::{Platform, PLATFORM_EDGE_CLEARANCE};
use super::stations::Station;
use crate::osm::{self, MapData};
use crate::vehicle::train::Consist;
use crate::geometry::closest_point_on_segment;
use crate::world::elevation::Elevation;
use crate::world::perp;
use macroquad::math::Vec2;
use std::collections::{HashMap, HashSet};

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
        trains: 7,
    },
    ServiceSpec {
        operator: "PKP Intercity",
        line: "202",
        from: TOWARDS_SLUPSK,
        via: &["Sławno", "Koszalin", "Białogard"],
        to: TOWARDS_SZCZECIN_BY_202,
        consist: Consist::Intercity,
        stops: Some(&["Sławno", "Koszalin", "Białogard"]),
        trains: 3,
    },
    ServiceSpec {
        operator: "Polregio",
        line: "402",
        from: Terminus::Station("Koszalin"),
        via: &["Mścice", "Będzino"],
        to: Terminus::Station("Kołobrzeg"),
        consist: Consist::Electric(2),
        stops: None,
        trains: 5,
    },
    ServiceSpec {
        operator: "Polregio",
        line: "402",
        from: Terminus::Station("Kołobrzeg"),
        via: &["Karcino"],
        to: TOWARDS_SZCZECIN_BY_402,
        consist: Consist::Electric(2),
        stops: None,
        trains: 5,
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
        trains: 6,
    },
    ServiceSpec {
        operator: "PKP Intercity",
        line: "404",
        from: Terminus::Station("Kołobrzeg"),
        via: &["Dygowo", "Karlino", "Białogard"],
        to: TOWARDS_SZCZECINEK,
        consist: Consist::Intercity,
        stops: Some(&["Kołobrzeg", "Białogard"]),
        trains: 2,
    },
    ServiceSpec {
        operator: "Polregio",
        line: "418",
        from: Terminus::Station("Darłowo"),
        via: &["Sławno"],
        to: TOWARDS_SLUPSK,
        consist: Consist::Diesel,
        stops: None,
        trains: 3,
    },
    ServiceSpec {
        operator: "Koszalińska Kolej Wąskotorowa",
        line: "",
        from: Terminus::Station("Koszalin Wąskotorowy"),
        via: &[],
        to: Terminus::Station("Rosnowo Wąskotorowe"),
        consist: Consist::NarrowGauge,
        stops: None,
        trains: 2,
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
    /// where a train's front may wait for the line ahead, in order; the last at the path's end
    pub holds: Vec<Hold>,
}

/// A place along a route where a train may wait for the line ahead.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Hold {
    /// of the train's front along the path, m
    pub distance: f32,
    /// the train stands clear of trains coming the other way there; elsewhere it may only wait
    /// for one ahead of it going the same way
    pub passing: bool,
}

/// A route reaches this far past the end of a train standing at a station terminus, m.
const TERMINUS_LEAD_MARGIN: f32 = 40.0;
/// The track beside a platform is looked for this far round where its middle should be, m. At a
/// terminus with no platform mapped, the tracks this near the station's node will do, m.
const PLATFORM_TRACK_TOLERANCE: f32 = 2.5;
const BARE_TERMINUS_REACH: f32 = 25.0;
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

/// How many trains use each edge of the track graph, by the routes planned so far.
pub(super) type TrackUse = HashMap<u32, usize>;

/// The track a service starts from or ends at.
#[derive(Clone, Copy, Debug)]
struct TerminusTrack {
    edge: u32,
    /// where the middle of a train stands (on the edge), or the line leaves the map
    point: Vec2,
    /// the trains turn back here (the route reaches on past them)
    turns_back: bool,
}

/// The tracks at station `index` where trains can turn back: those beside the middles of its
/// platforms (or, with none mapped, those by its node).
fn platform_tracks(graph: &TrackGraph, stations: &[Station], platforms: &[Platform], index: usize) -> Vec<(u32, Vec2)> {
    let station = &stations[index];
    let mut tracks: Vec<(u32, Vec2)> = Vec::new();
    for platform in platforms.iter().filter(|platform| platform.station == Some(index as u32)) {
        let Some((middle, half_width)) = platform.cross_section(platform.length * 0.5) else { continue };
        for side in [-1.0, 1.0] {
            let beside = middle + perp(platform.axis) * (side * (half_width + PLATFORM_EDGE_CLEARANCE));
            tracks.extend(graph.nearest_track(beside, PLATFORM_TRACK_TOLERANCE, station.gauge).map(|(point, edge)| (edge, point)));
        }
    }
    if tracks.is_empty() {
        graph.edges_near(station.position, BARE_TERMINUS_REACH, |edge| {
            let (start, end) = graph.ends(edge);
            let (point, _) = closest_point_on_segment(station.position, start, end);
            let its_gauge = graph.nodes[graph.edges[edge as usize].start as usize].gauge;
            if its_gauge == station.gauge && point.distance(station.position) < BARE_TERMINUS_REACH {
                tracks.push((edge, point));
            }
        });
    }
    tracks.sort_by_key(|(edge, _)| *edge);
    tracks.dedup_by_key(|(edge, _)| *edge);
    tracks
}

/// The track a terminus stands for: at a station, the one beside a platform that the fewest
/// trains use so far (so that those of different services do not wait for each other's), the
/// nearest to the station's node among them.
fn terminus_track(graph: &TrackGraph, terminus: &Terminus, stations: &[Station], platforms: &[Platform], gauge: Gauge, used: &TrackUse) -> Option<TerminusTrack> {
    match *terminus {
        Terminus::Station(name) => {
            let index = station_named(stations, name, gauge)?;
            let trains_on = |edge: u32| used.get(&edge).copied().unwrap_or(0);
            let distance = |point: Vec2| point.distance(stations[index].position);
            let (edge, point) = platform_tracks(graph, stations, platforms, index)
                .into_iter()
                .min_by(|(edge_a, point_a), (edge_b, point_b)| trains_on(*edge_a).cmp(&trains_on(*edge_b)).then(distance(*point_a).total_cmp(&distance(*point_b))))?;
            Some(TerminusTrack { edge, point, turns_back: true })
        }
        Terminus::OffMap { latitude, longitude, .. } => {
            let point = osm::project(latitude, longitude);
            let node = graph.nearest_node(point, gauge)?;
            let edge = *graph.nodes[node as usize].edges.first()?;
            Some(TerminusTrack { edge, point: graph.nodes[node as usize].position, turns_back: false })
        }
    }
}

/// The steps of `steps` the other way round, in reverse order.
fn reversed(steps: &[Step]) -> Vec<Step> {
    steps.iter().rev().map(|step| Step { edge: step.edge, forward: !step.forward }).collect()
}

/// The steps from the end of `first` along the stations `spec` passes to `last`'s track, and on
/// over it.
fn steps_between(graph: &TrackGraph, spec: &ServiceSpec, stations: &[Station], first: Step, last: &TerminusTrack) -> Option<Vec<Step>> {
    let gauge = spec.gauge();
    let node_after = |step: Step| if step.forward { graph.edges[step.edge as usize].end } else { graph.edges[step.edge as usize].start };
    let mut steps = vec![first];
    for name in spec.via {
        let station = stations[station_named(stations, name, gauge)?].position;
        let from = *steps.last()?;
        let near_station = |candidate: u32| graph.nodes[candidate as usize].position.distance(station) < VIA_REACH;
        steps.extend(graph.route(node_after(from), Some(graph.direction(from)), near_station, &HashSet::new())?);
    }
    let track = &graph.edges[last.edge as usize];
    let from = *steps.last()?;
    if !steps.iter().any(|step| step.edge == last.edge) {
        steps.extend(graph.route(node_after(from), Some(graph.direction(from)), |node| node == track.start || node == track.end, &HashSet::new())?);
        if steps.last()?.edge != last.edge {
            let onto = Step { edge: last.edge, forward: node_after(*steps.last()?) == track.start };
            if graph.direction(onto).dot(graph.direction(*steps.last()?)) <= 0.0 {
                return None;
            }
            steps.push(onto);
        }
    }
    Some(steps)
}

/// The steps straight on past `track`, travelled last by `step`, as far as a train of
/// `train_length` standing there needs.
fn lead_past(graph: &TrackGraph, track: &TerminusTrack, step: Step, train_length: f32) -> Vec<Step> {
    if !track.turns_back {
        return Vec::new();
    }
    let edge = &graph.edges[step.edge as usize];
    let far = if step.forward { edge.end } else { edge.start };
    let needed = train_length * 0.5 + TERMINUS_LEAD_MARGIN - graph.nodes[far as usize].position.distance(track.point);
    if needed > 0.0 { graph.straight_on(far, graph.direction(step), needed) } else { Vec::new() }
}

/// The way out of a service from the track `first` through the stations it passes to the track
/// `last`, reaching past the trains that turn back there. Returns the first node and the steps.
fn outbound_steps(graph: &TrackGraph, spec: &ServiceSpec, stations: &[Station], first: &TerminusTrack, last: &TerminusTrack) -> Option<(u32, Vec<Step>)> {
    let train_length = spec.consist.length();
    let length = |steps: &[Step]| steps.iter().map(|step| graph.edges[step.edge as usize].length).sum::<f32>();
    // (setting off whichever way along the first track is the shorter)
    let steps = [true, false]
        .into_iter()
        .filter_map(|forward| steps_between(graph, spec, stations, Step { edge: first.edge, forward }, last))
        .min_by(|steps_a, steps_b| length(steps_a).total_cmp(&length(steps_b)))?;
    let away = Step { edge: steps[0].edge, forward: !steps[0].forward };
    let mut with_leads = reversed(&lead_past(graph, first, away, train_length));
    let last_step = *steps.last()?;
    with_leads.extend(steps);
    with_leads.extend(lead_past(graph, last, last_step, train_length));
    let start = with_leads.first().map(|step| if step.forward { graph.edges[step.edge as usize].start } else { graph.edges[step.edge as usize].end })?;
    Some((start, with_leads))
}

/// The number of steps of `path` up to `distance` along it (rounded up to a whole step).
fn steps_until(path: &TrackPath, distance: f32) -> usize {
    path.distances.partition_point(|start| *start < distance).min(path.steps.len())
}

/// The way back: the reverse of the way out over the termini on the map (a train turning back
/// sets off on the track it came in on), and the cheapest route between them (on the right-hand
/// track).
fn return_steps(graph: &TrackGraph, start: u32, outbound: &TrackPath, train_length: f32, first: &TerminusTrack, last: &TerminusTrack) -> Option<(u32, Vec<Step>)> {
    let area = train_length * 0.5 + TERMINUS_AREA_MARGIN;
    let terminus_distance = |track: &TerminusTrack| track.turns_back.then(|| outbound.project(track.point, 0.0, outbound.length()).0);
    let head = match terminus_distance(first) {
        Some(distance) => steps_until(outbound, distance + area),
        None => 0,
    };
    let tail_from = match terminus_distance(last) {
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
/// map, over the terminus tracks the fewest trains use so far (`used`).
pub(super) fn service_routes(graph: &TrackGraph, data: &MapData, elevation: &Elevation, stations: &[Station], platforms: &[Platform], spec: &ServiceSpec, index: usize, used: &TrackUse) -> Option<[Route; 2]> {
    let train_length = spec.consist.length();
    let track = |terminus: &Terminus| terminus_track(graph, terminus, stations, platforms, spec.gauge(), used);
    let (first, last) = (track(&spec.from)?, track(&spec.to)?);
    let (start, steps) = outbound_steps(graph, spec, stations, &first, &last)?;
    let outbound = TrackPath::new(graph, data, elevation, start, steps);
    let (back_start, back_steps) = return_steps(graph, start, &outbound, train_length, &first, &last)?;
    let back = TrackPath::new(graph, data, elevation, back_start, back_steps);
    let route = |path: TrackPath, from: (&Terminus, &TerminusTrack), to: (&Terminus, &TerminusTrack)| Route {
        service: index,
        stops: stops_along(&path, spec, stations, from.0, to.0),
        path,
        starts_off_map: !from.1.turns_back,
        ends_off_map: !to.1.turns_back,
        destination: to.0.name(),
        crossings: Vec::new(),
        holds: Vec::new(),
    };
    Some([route(outbound, (&spec.from, &first), (&spec.to, &last)), route(back, (&spec.to, &last), (&spec.from, &first))])
}
