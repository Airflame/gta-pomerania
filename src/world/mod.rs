//! Converts OpenStreetMap data into renderable chunks, collision data,
//! a drivable road graph and lookup structures (street names, districts, the names of lakes and
//! rivers). `build` is the global
//! pass at startup, which works out everything but the meshes; the meshes are built a region at
//! a time as the camera comes near (`streaming`); the insides of buildings are `locations` of their
//! own, loaded as the player comes near their doors. `testing` builds a small world without the
//! GPU for unit tests. `railway` works out the tracks, stations and train services.

mod areas;
mod chunks;
pub mod elevation;
pub mod indoor;
mod lines;
pub mod locations;
mod map2d;
mod network;
mod places;
mod polyline;
mod queries;
pub mod railway;
mod ribbons;
mod road_details;
mod road_graph;
mod roads;
mod skyline;
mod street_lamps;
mod streaming;
mod structures;
mod style;
mod surroundings;
#[cfg(test)]
mod testing;
mod vegetation;
mod walkways;
mod water_names;

use crate::geometry::{self, Grid};
use crate::osm::MapData;
use crate::parallel;
use crate::render::{to_3d, GpuMesh, MeshBuilder, Renderer, MATERIAL_WATER};
use crate::water::SEA_LEVEL;
use crate::scenery::{landmarks, mielno, props, stations, zabka};
use crate::terrain;
use chunks::{region_at, region_bounds, RegionKey};
use lines::{Density, LinesContext, LinesPart, StreetNames};
use macroquad::math::Vec2;
use map2d::build_labels;
use railway::Railway;
use streaming::{RegionSource, Streaming};
use style::{map_area_color, WATER_COLOR};

pub use areas::Site;
pub use chunks::{Chunks, Keep};
pub use indoor::Interior;
pub use locations::{Location, Locations};
pub use lines::{Surface, SurfaceSegment, TUNNEL_LIGHT_COLOR};
pub use map2d::{join_chains, Map2D, MapLine, StreetLabel};
pub use network::{Link, Network};
pub use places::{Place, PlaceKind};
pub use polyline::{perp, point_at, polyline_length};
pub use queries::ray_fraction;
pub use road_graph::{Edge, RoadGraph};
pub use roads::{road_style, RoadKind, RoadSegment, RoadStyle, Roads};
pub use skyline::Skyline;
pub use streaming::LightGroup;
pub use structures::Barrier;
pub use style::{divide_color, parse_color, parse_number, pick, scale_color, NEON_COLORS};
pub use surroundings::Surroundings;
pub use vegetation::{palm, palm_trunk};
pub use walkways::{Walkway, Walkways};
pub use water_names::{LakeName, RiverName, WaterNames};

pub struct World {
    /// the meshes, loaded a region at a time around the camera
    pub streaming: Streaming,
    /// the Baltic Sea north of the coastline, flat (drawn only without the elevation file: else
    /// the water pass draws the sea round the camera, with its waves)
    pub sea: Option<GpuMesh>,
    walls: Vec<(Vec2, Vec2)>,
    wall_grid: Grid,
    /// parapets and guard rails on bridges and ramps (they only stop what is at their height)
    barriers: Vec<Barrier>,
    barrier_grid: Grid,
    /// the insides of buildings, reached through their doors (the shopping malls)
    pub locations: Locations,
    /// the Żabka stores; their insides are the locations from this index on, in the same order
    pub stores: Vec<zabka::Store>,
    pub first_store_location: usize,
    /// the landings and steps outside the doors of the locations
    doorsteps: Vec<indoor::Ramp>,
    doorstep_grid: Grid,
    /// raised roads and railways (bridges, ramps): what vehicles can drive on above the ground
    surfaces: Vec<Surface>,
    surface_segments: Vec<SurfaceSegment>,
    surface_grid: Grid,
    road_segments: Vec<RoadSegment>,
    road_segment_grid: Grid,
    pub street_names: Vec<String>,
    pub road_graph: RoadGraph,
    /// the ways people walk on
    pub walkways: Walkways,
    /// the tracks, stations and train services
    pub railway: Railway,
    pub places: Vec<Place>,
    /// street labels sorted by priority (major roads and long stretches first)
    pub labels: Vec<StreetLabel>,
    pub water_names: WaterNames,
    pub map2d: Map2D,
    /// heights of the static scenery, for aircraft (filled in as regions are built)
    pub skyline: Skyline,
    /// the corners of the built-up area (the bounds of the buildings)
    pub bounds_min: Vec2,
    pub bounds_max: Vec2,
    pub stats: String,
}

/// The coarse ground reaches this far beyond the terrain grid (or the buildings, without one), m.
const COARSE_GROUND_REACH: f32 = 6000.0;
const ROAD_SEGMENT_GRID_CELL: f32 = 40.0;
const WALL_GRID_CELL: f32 = 24.0;
const BARRIER_GRID_CELL: f32 = 24.0;
const SURFACE_GRID_CELL: f32 = 30.0;
const DOORSTEP_GRID_CELL: f32 = 30.0;
/// Raised surfaces are found this far beyond their sides.
const SURFACE_GRID_MARGIN: f32 = 1.0;

/// Outdoors people are drawn this far above the height they walk at (see
/// `World::surface_height`), m: on the layers drawn over the ground (pavements and plazas lie
/// 0.3 m up, see `road_style`).
pub const OUTDOOR_SOLE_LIFT: f32 = 0.3;

/// The street name of each way (None for ways that are not drawn roads).
fn way_names(data: &MapData, names: &mut StreetNames) -> Vec<Option<u32>> {
    data.ways
        .iter()
        .map(|way| {
            let style = road_style(&way.tags)?;
            if roads::hidden_tunnel(&way.tags, style.kind) {
                return None;
            }
            way.tags.get("name").map(|name| names.intern(name))
        })
        .collect()
}

/// Indexes the segment `ends` gives for each item under the item's position in `items`.
fn segment_grid<T>(cell_size: f32, items: &[T], ends: impl Fn(&T) -> (Vec2, Vec2)) -> Grid {
    let mut grid = Grid::new(cell_size);
    for (index, item) in items.iter().enumerate() {
        let (start, end) = ends(item);
        grid.insert_segment(start, end, index as u32);
    }
    grid
}

/// The coarse ground of every region over the terrain grid (or the buildings' bounds, without
/// one) and `COARSE_GROUND_REACH` beyond.
fn coarse_ground(renderer: &Renderer, bounds_min: Vec2, bounds_max: Vec2) -> Vec<(RegionKey, GpuMesh)> {
    let (low, high) = terrain::grid_bounds().unwrap_or((bounds_min, bounds_max));
    let (first, last) = (region_at(low - Vec2::splat(COARSE_GROUND_REACH)), region_at(high + Vec2::splat(COARSE_GROUND_REACH)));
    let keys: Vec<RegionKey> = (first.1..=last.1).flat_map(|row| (first.0..=last.0).map(move |column| (column, row))).collect();
    let meshes = parallel::map(&keys, |key| {
        let (low, high) = region_bounds(*key);
        terrain::coarse_ground(low, high)
    });
    keys.into_iter().zip(meshes).filter_map(|(key, mesh)| Some((key, renderer.upload(&mesh)?))).collect()
}

/// The global pass: everything but the meshes (collision, the road graph, the 2D map, the
/// labels, the locations and their doors), for the whole map. The builders run as they would for the
/// meshes, but keep none (see `Keep::Nothing`); then the worker that builds the regions' meshes
/// takes over the data.
pub fn build(mut data: MapData, sea_triangles: &[[Vec2; 3]], renderer: &Renderer) -> World {
    let keep = Keep::Nothing;
    // (only the map draws them)
    let borders = std::mem::take(&mut data.borders);
    // bounds from buildings: long roads, rivers and the coastline run far outside the downloaded area
    let (bounds_min, bounds_max) = geometry::bounds_of(data.areas.iter().filter(|area| area.tags.contains_key("building")).flat_map(|area| area.outer.iter().copied()));
    let density = Density::of_buildings(&data);

    // ---- elevations of roads, railways and waterways (bridges, ramps)
    // (before the elevation: station underpasses are built like the tunnels of roads)
    railway::underpass::mark(&mut data);
    railway::loops::add(&mut data);
    let elevation = elevation::solve(&data);

    // ---- linear features: roads, rails, waterways
    let mut names = StreetNames::default();
    let way_names = way_names(&data, &mut names);
    let junctions = lines::road_junctions(&data);
    let crossings = road_details::crossing_nodes(&data);
    let all_ways: Vec<u32> = (0..data.ways.len() as u32).collect();
    let context = LinesContext { data: &data, elevation: &elevation, density: &density, way_names: &way_names, junctions: &junctions, crossings: &crossings };
    let (lines, _) = lines::linear_features(&context, &all_ways, keep);
    let LinesPart { chunks: _, mut barriers, surfaces, surface_segments, road_segments, map_lines, named, road_count } = lines;
    let labels = build_labels(named);
    let road_segment_grid = segment_grid(ROAD_SEGMENT_GRID_CELL, &road_segments, |segment| (segment.start, segment.end));

    // ---- areas (landuse/nature/water) and buildings
    let roads = Roads { segments: &road_segments, grid: &road_segment_grid };
    let site = Site::new(&data, roads);
    let places = places::find_places(&data);
    let hints = landmarks::Hints::find(&data, zabka::Stores::find(&data, &site, &places, &names.list));
    let lifts = areas::layer_lifts(&data);
    let all_areas: Vec<u32> = (0..data.areas.len() as u32).collect();
    let (areas, _) = areas::area_features(&data, &all_areas, &lifts, &site, &hints, keep);
    let mut walls = areas.walls;
    let (mut locations, mut doorsteps) = (areas.locations, areas.doorsteps);
    let building_count = areas.building_count;
    // Map: the sea, areas by layer, then the buildings on top
    let mut ground = areas.ground;
    ground.sort_by(|first, second| first.0.total_cmp(&second.0));
    let map_area_triangles = sea_triangles
        .iter()
        .map(|triangle| (*triangle, map_area_color(WATER_COLOR)))
        .chain(ground.into_iter().map(|(_, triangle, color)| (triangle, map_area_color(color))));
    let mut map = Map2D { triangles: map_area_triangles.chain(areas.map.triangles).collect(), lines: map_lines, outlines: areas.map.outlines, borders };

    // the walls of street furniture, walls, piers, Mielno's set pieces and beach
    let mut chunks = Chunks::new(keep);
    let mut prop_count = props::build(&mut chunks, &data, roads, &mut walls, &hints.park);
    prop_count += mielno::build(&mut chunks, &data, roads, &mut walls, &|point| site.in_building(point));
    // the railway, and the walls of its stations
    let railway = Railway::build(&data, &elevation, &site);
    prop_count += stations::build(&mut chunks, &railway.scenery, &mut walls);
    map.triangles.extend(stations::map_triangles(&railway.scenery));
    let first_store_location = hints.stores.open(&mut walls, &mut doorsteps, &mut locations);
    let stores = hints.stores.list.clone();
    let walkways = Walkways::build(&data, &elevation, &density, |point| site.in_building(point));
    drop(site);

    // the Baltic Sea north of the coastline
    let sea = {
        let mut mesh = MeshBuilder::new();
        for triangle in sea_triangles {
            mesh.triangle_with_material(to_3d(triangle[0], SEA_LEVEL), to_3d(triangle[1], SEA_LEVEL), to_3d(triangle[2], SEA_LEVEL), WATER_COLOR, MATERIAL_WATER);
        }
        renderer.upload(&mesh)
    };

    let wall_grid = segment_grid(WALL_GRID_CELL, &walls, |wall| *wall);
    let road_graph = RoadGraph::build(&data, &elevation);
    let water_names = water_names::find(&data);
    let coarse = coarse_ground(renderer, bounds_min, bounds_max);

    barriers.extend(railway.barriers());
    let barrier_grid = segment_grid(BARRIER_GRID_CELL, &barriers, |barrier| (barrier.start, barrier.end));
    let mut surface_grid = Grid::new(SURFACE_GRID_CELL);
    for (index, segment) in surface_segments.iter().enumerate() {
        let points = &surfaces[segment.surface as usize].points;
        let (start, end) = (points[segment.segment as usize], points[segment.segment as usize + 1]);
        let margin = Vec2::splat(segment.half_width + SURFACE_GRID_MARGIN);
        surface_grid.insert_box(start.min(end) - margin, start.max(end) + margin, index as u32);
    }

    let mut doorstep_grid = Grid::new(DOORSTEP_GRID_CELL);
    for (index, doorstep) in doorsteps.iter().enumerate() {
        let (low, high) = doorstep.bounds();
        doorstep_grid.insert_box(low, high, index as u32);
    }

    let stats = format!(
        "{} buildings, {} road ways, {} props, {} graph nodes, {} walkway nodes, {} raised lines, {} ground blocks, {} stations ({} platform ramps), {} train routes, {} Żabka stores",
        building_count,
        road_count,
        prop_count,
        road_graph.nodes.len(),
        walkways.nodes.len(),
        surfaces.len(),
        coarse.len(),
        railway.scenery.stations.iter().filter(|station| station.served).count(),
        railway.scenery.ramps.len(),
        railway.routes.len(),
        stores.len()
    );

    let source = RegionSource {
        data,
        elevation,
        density,
        hints,
        junctions,
        crossings,
        way_names,
        lifts,
        road_segments: road_segments.clone(),
        walls: walls.clone(),
        railway: railway.scenery.clone(),
    };
    World {
        streaming: Streaming::start(source, coarse),
        sea,
        walls,
        wall_grid,
        barriers,
        barrier_grid,
        locations: Locations::new(locations),
        stores,
        first_store_location,
        doorsteps,
        doorstep_grid,
        surfaces,
        surface_segments,
        surface_grid,
        road_segments,
        road_segment_grid,
        street_names: names.list,
        road_graph,
        walkways,
        railway,
        places,
        labels,
        water_names,
        map2d: map,
        skyline: Skyline::default(),
        bounds_min,
        bounds_max,
        stats,
    }
}

impl World {
    /// Loads the meshes of the regions within `radius` of `camera` and frees those far beyond
    /// (see `Streaming::update`); with `complete` it waits for all of them.
    pub fn stream(&mut self, renderer: &Renderer, camera: Vec2, radius: f32, complete: bool) {
        self.streaming.update(renderer, &mut self.skyline, camera, radius, complete);
    }

    /// The store (an index into `stores`) that location `inside` is the inside of, if it is one.
    pub fn store_in(&self, inside: Option<usize>) -> Option<usize> {
        inside?.checked_sub(self.first_store_location).filter(|store| *store < self.stores.len())
    }

    /// Where something in location `inside` (None: out in the world) is: the location's interior,
    /// if it is loaded, else the world.
    pub fn surroundings(&self, inside: Option<usize>) -> Surroundings<'_> {
        match inside.and_then(|index| self.locations.loaded(index)) {
            Some(location) => Surroundings::Indoors(&location.interior),
            None => Surroundings::Outdoors(self),
        }
    }
}
