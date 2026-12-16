//! The railway: the track network, the stations and their platforms, the level crossings and the
//! passenger services with their routes, worked out at startup from the map (the trains that run
//! them are `vehicle::train`, the stations' scenery `scenery::stations`).
//!
//! - `graph`: the tracks in use as a graph, and routes over it
//! - `path`: a route's path along the tracks: positions, rail heights and speed limits
//! - `stations`: stations, halts, the platforms' outlines and the station buildings put up where
//!   none is mapped
//! - `platform`: a platform, and the height of its top along it
//! - `underpass`: station underpasses, and the stairs mapped onto platforms
//! - `ramps`: walkways from platforms down to the ground (ramps made up where none is mapped)
//! - `barriers`: what keeps people and vehicles out of platforms and walkways
//! - `services`: the passenger services and their routes
//! - `crossings`: level crossings with the roads
//! - `testing`: a small hand-made line for tests
//! - `tests`

mod barriers;
mod crossings;
mod graph;
mod path;
mod platform;
mod ramps;
mod services;
mod stations;
pub mod underpass;
#[cfg(test)]
pub mod testing;
#[cfg(test)]
mod tests;

pub use crossings::LevelCrossing;
pub use path::TrackPath;
pub use ramps::Ramp;
pub use services::{Route, ServiceSpec, SERVICES};
#[cfg(test)]
pub use services::Terminus;
pub use platform::{Platform, PLATFORM_EDGE_CLEARANCE};
pub use stations::{Station, StationBuilding, StationKind, STATION_BUILDING_HALF_LENGTH, STATION_BUILDING_HALF_WIDTH};
pub use underpass::PassageWall;

use super::areas::Site;
use super::structures::Barrier;
use graph::TrackGraph;
use path::RAIL_TOP;
use super::elevation::{Elevation, Profile};
use crate::geometry::{self, Grid};
use crate::osm::MapData;
use macroquad::math::Vec2;
use std::collections::HashMap;

/// People stand this far below the top of a platform or ramp: they are drawn that far above
/// what they stand on (the layers drawn over the ground lift them by about as much, see
/// `on_foot::OUTDOOR_SOLE_LIFT`), m.
pub const STANDING_DEPTH: f32 = 0.3;

/// The height of the rails anywhere on the tracks: each edge's way is drawn with its elevation
/// profile (see `lines::railway_feature`).
pub(super) struct RailHeights<'a> {
    graph: &'a TrackGraph,
    data: &'a MapData,
    elevation: &'a Elevation,
}

impl RailHeights<'_> {
    /// The height of the rails of `edge` at `point` (a point on it).
    pub(super) fn at(&self, edge: u32, point: Vec2) -> f32 {
        let edge = &self.graph.edges[edge as usize];
        let way = &self.data.ways[edge.way as usize];
        let segment = edge.segment as usize;
        let (start, end) = (way.points[segment], way.points[segment + 1]);
        let (_, fraction) = geometry::closest_point_on_segment(point, start, end);
        let line_height = match self.elevation.line_of(edge.way as usize) {
            Some(line) => self.elevation.profiles[line].height_at(&way.points, segment, fraction, point),
            None => Profile::flat(&way.points).height_at(&way.points, segment, fraction, point),
        };
        line_height + RAIL_TOP
    }
}

/// What the stations' scenery is built from (a copy goes to the worker that builds the regions).
#[derive(Clone, Default)]
pub struct RailwayScenery {
    pub stations: Vec<Station>,
    pub platforms: Vec<Platform>,
    pub buildings: Vec<StationBuilding>,
    /// the walkways down from the platforms: mapped stairs and made-up ramps
    pub ramps: Vec<Ramp>,
    pub passage_walls: Vec<PassageWall>,
    pub crossings: Vec<LevelCrossing>,
}

/// A service and its two routes (out and back, indices into `Railway::routes`).
#[derive(Clone, Copy, Debug)]
pub struct Service {
    pub spec: &'static ServiceSpec,
    pub routes: [usize; 2],
}

pub struct Railway {
    pub scenery: RailwayScenery,
    /// the services the routes are of (`Route::service` indexes them)
    specs: &'static [ServiceSpec],
    pub services: Vec<Service>,
    pub routes: Vec<Route>,
    platform_grid: Grid,
}

impl Default for Railway {
    /// No railway (for tests).
    fn default() -> Railway {
        Railway {
            scenery: RailwayScenery::default(),
            specs: &[],
            services: Vec::new(),
            routes: Vec::new(),
            platform_grid: stations::platform_grid(&[]),
        }
    }
}

/// A stop's platform is looked for this far along the path either side of the station's node, m.
const PLATFORM_SEARCH_ALONG: f32 = 400.0;
/// A train stops with its front at least this far short of the end of its path (a buffer stop),
/// and its back at least this far past the path's start, m.
pub const END_MARGIN: f32 = 5.0;
/// A train waiting for the line ahead keeps its front this far short of where its track joins
/// the other (clear of the switch), m.
const HOLD_MARGIN: f32 = 40.0;

impl Railway {
    /// Works out the railway of `SERVICES` from the map (see `build_with`).
    pub fn build(data: &MapData, elevation: &Elevation, site: &Site) -> Railway {
        Railway::build_with(data, elevation, site, &SERVICES)
    }

    /// Works out the railway from the map: the tracks, the stations, the routes of `specs` and
    /// the platforms they stop at (made up where none is mapped), the station buildings that
    /// are missing (where `site` has room for them) and the level crossings.
    pub(super) fn build_with(data: &MapData, elevation: &Elevation, site: &Site, specs: &'static [ServiceSpec]) -> Railway {
        let graph = TrackGraph::build(data);
        let heights = RailHeights { graph: &graph, data, elevation };
        let mut stations = stations::find_stations(data, &graph);
        let mut platforms = stations::mapped_platforms(data, &graph, &heights, &stations);
        let mut services = Vec::new();
        let mut routes = Vec::new();
        for (index, spec) in specs.iter().enumerate() {
            let Some([outbound, back]) = services::service_routes(&graph, data, elevation, &stations, spec, index) else {
                eprintln!("Railway: the route of {} to {} is not on the map", spec.name(), spec.to.name());
                continue;
            };
            services.push(Service { spec, routes: [routes.len(), routes.len() + 1] });
            routes.push(outbound);
            routes.push(back);
        }
        for route in &mut routes {
            place_stops(&graph, &heights, route, &stations, &mut platforms);
            for stop in &route.stops {
                stations[stop.station as usize].served = true;
            }
        }
        mark_passing_stops(&mut routes, specs);
        let crossings = crossings::find(data, &graph);
        let crossing_at: HashMap<u32, u32> = crossings.iter().enumerate().map(|(index, crossing)| (crossing.node, index as u32)).collect();
        for route in &mut routes {
            route.crossings = route.path.nodes.iter().zip(&route.path.distances).filter_map(|(node, distance)| Some((*crossing_at.get(node)?, *distance))).collect();
        }
        let buildings = stations::station_buildings(data, &graph, site, &stations, &platforms);
        let underpasses = underpass::build(data, &mut platforms);
        let platform_grid = stations::platform_grid(&platforms);
        let mut ramps = underpasses.stairs;
        ramps.extend(ramps::ramps(&platforms, &underpasses.platforms_with_stairs, &graph, site, &buildings));
        let passage_walls = underpasses.walls;
        Railway { scenery: RailwayScenery { stations, platforms, buildings, ramps, passage_walls, crossings }, specs, services, routes, platform_grid }
    }

    /// The height of the top of the platform at `point`, if one is there.
    pub fn platform_top(&self, point: Vec2) -> Option<f32> {
        let mut top = None;
        self.platform_grid.query(point, point, |index| {
            let platform = &self.scenery.platforms[index as usize];
            if top.is_none() && platform.contains(point) {
                top = Some(platform.top_at(point));
            }
        });
        top
    }

    /// Barriers along the sides of the platforms and walkways that stand higher than a step above
    /// the ground, around stairwells and along the passages under platforms, so that what walks or
    /// drives there does not go into them.
    pub fn barriers(&self) -> Vec<Barrier> {
        barriers::barriers(&self.scenery.platforms, &self.scenery.ramps, &self.scenery.passage_walls)
    }

    /// The height a person stands at on a platform or a ramp up to one at `point`, if one is
    /// there (the higher, where a ramp meets its platform).
    pub fn standing_height(&self, point: Vec2) -> Option<f32> {
        let ramps = self.scenery.ramps.iter().filter_map(|ramp| ramp.surface_at(point));
        let surface = self.platform_top(point).into_iter().chain(ramps).reduce(f32::max)?;
        Some(surface - STANDING_DEPTH)
    }

    /// The station whose node or platforms are nearest to `point`, within `reach`.
    pub fn station_near(&self, point: Vec2, reach: f32) -> Option<u32> {
        let scenery = &self.scenery;
        let from_platforms = scenery.platforms.iter().filter_map(|platform| {
            let station = platform.station?;
            let distance = if platform.contains(point) { 0.0 } else { platform.outline.iter().map(|corner| corner.distance(point)).fold(f32::INFINITY, f32::min) };
            Some((station, distance))
        });
        let from_nodes = scenery.stations.iter().enumerate().map(|(index, station)| (index as u32, station.position.distance(point)));
        from_platforms
            .chain(from_nodes)
            .filter(|(station, distance)| *distance < reach && scenery.stations[*station as usize].served)
            .min_by(|(_, distance_a), (_, distance_b)| distance_a.total_cmp(distance_b))
            .map(|(station, _)| station)
    }

    /// The service a route belongs to.
    pub fn spec_of(&self, route: usize) -> &'static ServiceSpec {
        &self.specs[self.routes[route].service]
    }

    /// The other route of the service of `route` (the way back).
    pub fn return_route(&self, route: usize) -> usize {
        let service = self.services.iter().find(|service| service.routes.contains(&route)).expect("every route belongs to a service");
        if service.routes[0] == route { service.routes[1] } else { service.routes[0] }
    }
}

/// Moves each stop of `route` to the middle of the platform beside its track, making up a
/// platform where there is none (shared with other routes on the same track).
fn place_stops(graph: &TrackGraph, heights: &RailHeights, route: &mut Route, stations: &[Station], platforms: &mut Vec<Platform>) {
    let path = &route.path;
    for stop in &mut route.stops {
        let (from, to) = ((stop.distance - PLATFORM_SEARCH_ALONG).max(0.0), (stop.distance + PLATFORM_SEARCH_ALONG).min(path.length()));
        let beside = platforms
            .iter()
            .filter(|platform| platform.station == Some(stop.station))
            .map(|platform| stations::beside_path(path, &platform.outline, from, to))
            .filter(|(nearest, _, _)| *nearest < stations::ADJACENT_REACH)
            .min_by(|(_, low_a, high_a), (_, low_b, high_b)| {
                let off = |low: f32, high: f32| ((low + high) * 0.5 - stop.distance).abs();
                off(*low_a, *high_a).total_cmp(&off(*low_b, *high_b))
            });
        match beside {
            Some((_, low, high)) => stop.distance = (low + high) * 0.5,
            None => {
                let station = &stations[stop.station as usize];
                if let Some(platform) = stations::generated_platform(graph, heights, path, stop.distance, stop.station, station.position) {
                    platforms.push(platform);
                }
            }
        }
    }
}

/// Marks the stops where a train waits on a track no route runs the other way over (a passing
/// loop or a double-track line): there a train coming the other way can pass it. Also finds each
/// route's holds: the ends of the stretches of such track long enough for a train to wait on.
fn mark_passing_stops(routes: &mut [Route], specs: &[ServiceSpec]) {
    // the ways each edge is travelled: (from its start, from its end)
    let mut travelled: HashMap<u32, (bool, bool)> = HashMap::new();
    for route in routes.iter() {
        for step in &route.path.steps {
            let ways = travelled.entry(step.edge).or_default();
            if step.forward {
                ways.0 = true;
            } else {
                ways.1 = true;
            }
        }
    }
    for route in routes.iter_mut() {
        let train_length = specs[route.service].consist.length();
        let path = &route.path;
        let own_track: Vec<bool> = path
            .steps
            .iter()
            .map(|step| {
                let (from_start, from_end) = travelled[&step.edge];
                if step.forward { !from_end } else { !from_start }
            })
            .collect();
        for stop in &mut route.stops {
            let (first, last) = (stop.distance - train_length * 0.5, stop.distance + train_length * 0.5);
            stop.passing = (0..path.steps.len()).filter(|segment| path.distances[segment + 1] > first && path.distances[*segment] < last).all(|segment| own_track[segment]);
        }
        let mut holds = Vec::new();
        let mut stretch_start = None;
        for (segment, &own) in own_track.iter().enumerate() {
            match (own, stretch_start) {
                (true, None) => stretch_start = Some(path.distances[segment]),
                (false, Some(start)) => {
                    let end = path.distances[segment];
                    if end - start >= train_length + HOLD_MARGIN + END_MARGIN {
                        holds.push(end - HOLD_MARGIN);
                    }
                    stretch_start = None;
                }
                _ => {}
            }
        }
        let end = if route.ends_off_map { path.length() } else { path.length() - END_MARGIN };
        holds.retain(|hold| *hold < end);
        holds.push(end);
        route.holds = holds;
    }
}
