//! Converts OpenStreetMap data into renderable chunks, collision data,
//! a drivable road graph and lookup structures (street names, districts). `testing` builds a
//! small world without the GPU for unit tests.

mod areas;
mod chunks;
pub mod elevation;
pub mod indoor;
mod lines;
mod map2d;
mod places;
mod polyline;
mod queries;
mod ribbons;
mod road_graph;
mod roads;
mod skyline;
mod street_lamps;
mod structures;
mod style;
#[cfg(test)]
mod testing;
mod vegetation;

use crate::geometry::{self, Grid};
use crate::osm::MapData;
use crate::parallel;
use crate::render::{to_3d, GpuMesh, MeshBuilder, Renderer, MATERIAL_WATER};
use crate::water::SEA_LEVEL;
use crate::scenery::{landmarks, mielno, props};
use crate::terrain;
use areas::Site;
use lines::{Density, LinesContext, LinesPart, StreetNames};
use macroquad::math::Vec2;
use map2d::build_labels;
use style::{map_area_color, WATER_COLOR};

pub use chunks::Chunks;
pub use indoor::Interior;
pub use lines::{Surface, SurfaceSegment};
pub use map2d::{join_chains, Map2D, MapLine, StreetLabel};
pub use places::Place;
pub use polyline::{perp, point_at, polyline_length};
pub use road_graph::{Edge, RoadGraph};
pub use roads::{road_style, RoadKind, RoadSegment, RoadStyle, Roads};
pub use skyline::Skyline;
pub use structures::Barrier;
pub use style::{divide_color, parse_color, parse_number, pick, scale_color, NEON_COLORS};
pub use vegetation::{palm, palm_trunk};

pub struct World {
    pub chunks: Vec<GpuMesh>,
    /// lakes, ponds and rivers, drawn in the water pass
    pub water: Vec<GpuMesh>,
    /// the Baltic Sea north of the coastline, flat (drawn only without the elevation file: else
    /// the water pass draws the sea round the camera, with its waves)
    pub sea: Option<GpuMesh>,
    /// additive light geometry (lamp pools, halos), drawn after the opaque chunks
    pub glow: Vec<GpuMesh>,
    /// additive lights that nearer geometry hides (the malls' lights), drawn with them
    pub occluded_glow: Vec<GpuMesh>,
    /// the terrain, in chunks
    pub ground: Vec<GpuMesh>,
    walls: Vec<(Vec2, Vec2)>,
    wall_grid: Grid,
    /// parapets and guard rails on bridges and ramps (they only stop what is at their height)
    barriers: Vec<Barrier>,
    barrier_grid: Grid,
    /// buildings that can be walked into (the shopping malls)
    pub interiors: Vec<Interior>,
    /// raised roads and railways (bridges, ramps): what vehicles can drive on above the ground
    surfaces: Vec<Surface>,
    surface_segments: Vec<SurfaceSegment>,
    surface_grid: Grid,
    road_segments: Vec<RoadSegment>,
    road_segment_grid: Grid,
    pub street_names: Vec<String>,
    pub road_graph: RoadGraph,
    pub places: Vec<Place>,
    /// street labels sorted by priority (major roads and long stretches first)
    pub labels: Vec<StreetLabel>,
    pub map2d: Map2D,
    /// heights of the static scenery, for aircraft
    pub skyline: Skyline,
    /// the corners of the built-up area (the bounds of the buildings)
    pub bounds_min: Vec2,
    pub bounds_max: Vec2,
    pub stats: String,
}

/// The full terrain grid reaches this far beyond the buildings, the coarse ground the next further.
const DETAILED_GROUND_MARGIN: f32 = 1500.0;
const COARSE_GROUND_REACH: f32 = 6000.0;
const ROAD_SEGMENT_GRID_CELL: f32 = 40.0;
const WALL_GRID_CELL: f32 = 24.0;
const BARRIER_GRID_CELL: f32 = 24.0;
const SURFACE_GRID_CELL: f32 = 30.0;
/// Raised surfaces are found this far beyond their sides.
const SURFACE_GRID_MARGIN: f32 = 1.0;
/// Mielno's palms stand clear of buildings and of roads by this much.
const RESORT_PALM_ROAD_CLEARANCE: f32 = 2.6;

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

/// Mielno's palms along its streets. Returns how many there are.
fn resort_road_palms(chunks: &mut Chunks, data: &MapData, site: &Site) -> usize {
    let mut count = 0;
    for way in &data.ways {
        let Some(style) = road_style(&way.tags) else { continue };
        let street = matches!(style.kind, RoadKind::Major | RoadKind::Minor) && !way.tags.contains_key("tunnel");
        if street && way.points.iter().any(|point| mielno::in_resort(*point)) {
            count += mielno::road_palms(chunks, &way.points, style.half_width, &|point| site.in_building(point) || site.near_road(point, RESORT_PALM_ROAD_CLEARANCE));
        }
    }
    count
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

pub fn build(data: &MapData, sea_triangles: &[[Vec2; 3]], renderer: &Renderer) -> World {
    // bounds from buildings: long roads, rivers and the coastline run far outside the downloaded area
    let (bounds_min, bounds_max) = geometry::bounds_of(data.areas.iter().filter(|area| area.tags.contains_key("building")).flat_map(|area| area.outer.iter().copied()));
    let density = Density::of_buildings(data);
    let hints = landmarks::Hints::find(data);

    // ---- elevations of roads, railways and waterways (bridges, ramps)
    let elevation = elevation::solve(data);

    // ---- linear features: roads, rails, waterways
    let mut names = StreetNames::default();
    let way_names = way_names(data, &mut names);
    let junctions = lines::road_junctions(data);
    let context = LinesContext { data, elevation: &elevation, density: &density, way_names: &way_names, junctions: &junctions };
    let (lines, mut meshes) = lines::linear_features(&context);
    let LinesPart { chunks: _, barriers, surfaces, surface_segments, road_segments, map_lines, named, road_count } = lines;
    let labels = build_labels(named);
    let road_segment_grid = segment_grid(ROAD_SEGMENT_GRID_CELL, &road_segments, |segment| (segment.start, segment.end));

    // ---- areas (landuse/nature/water) and buildings
    let roads = Roads { segments: &road_segments, grid: &road_segment_grid };
    let site = Site::new(data, roads);
    let (areas, area_meshes) = areas::area_features(data, &site, &hints);
    meshes.extend(area_meshes);
    let (mut chunks, pieces) = Chunks::concat(meshes);
    let mut walls = areas.walls;
    let interiors = areas.interiors;
    let building_count = areas.building_count;
    let mut tree_count = areas.tree_count;
    let plant_count = areas.plant_count;
    // Map: the sea, areas by layer, then the buildings on top
    let mut ground = areas.ground;
    ground.sort_by(|first, second| first.0.total_cmp(&second.0));
    let map_area_triangles = sea_triangles
        .iter()
        .map(|triangle| (*triangle, map_area_color(WATER_COLOR)))
        .chain(ground.into_iter().map(|(_, triangle, color)| (triangle, map_area_color(color))));
    let map = Map2D { triangles: map_area_triangles.chain(areas.map.triangles).collect(), lines: map_lines, outlines: areas.map.outlines };

    tree_count += vegetation::single_trees(&mut chunks, data, &site, &hints);
    tree_count += vegetation::tree_rows(&mut chunks, data, &site);

    // street furniture, walls, piers, masts, boats, beach umbrellas
    let mut prop_count = props::build(&mut chunks, data, roads, &mut walls, &hints.park);

    // Mielno: palms along the streets, the deptak, the set pieces and the beach
    tree_count += resort_road_palms(&mut chunks, data, &site);
    prop_count += mielno::build(&mut chunks, data, roads, &mut walls, &|point| site.in_building(point));

    // the Baltic Sea north of the coastline
    let sea = {
        let mut mesh = MeshBuilder::new();
        for triangle in sea_triangles {
            mesh.triangle_with_material(to_3d(triangle[0], SEA_LEVEL), to_3d(triangle[1], SEA_LEVEL), to_3d(triangle[2], SEA_LEVEL), WATER_COLOR, MATERIAL_WATER);
        }
        renderer.upload(&mesh)
    };

    let wall_grid = segment_grid(WALL_GRID_CELL, &walls, |wall| *wall);
    let road_graph = RoadGraph::build(data, &elevation);
    let places = places::find_places(data);

    // ---- ground: the full terrain grid around the city, coarser beyond
    let ground = terrain::ground_meshes(renderer, bounds_min - Vec2::splat(DETAILED_GROUND_MARGIN), bounds_max + Vec2::splat(DETAILED_GROUND_MARGIN), COARSE_GROUND_REACH);

    let barrier_grid = segment_grid(BARRIER_GRID_CELL, &barriers, |barrier| (barrier.start, barrier.end));
    let mut surface_grid = Grid::new(SURFACE_GRID_CELL);
    for (index, segment) in surface_segments.iter().enumerate() {
        let points = &surfaces[segment.surface as usize].points;
        let (start, end) = (points[segment.segment as usize], points[segment.segment as usize + 1]);
        let margin = Vec2::splat(segment.half_width + SURFACE_GRID_MARGIN);
        surface_grid.insert_box(start.min(end) - margin, start.max(end) + margin, index as u32);
    }

    // ---- skyline raster for aircraft (from the opaque geometry, before it goes to the GPU)
    let mut skyline = Skyline::new(bounds_min, bounds_max);
    skyline.add_meshes(&chunks.opaque.values().collect::<Vec<_>>());
    // only solid structures count: trees and street furniture are flown through
    skyline.keep_solid(&walls, &site.footprints);

    // ---- upload chunks
    let vertex_count = chunks.opaque.values().chain(chunks.glow.values()).chain(chunks.occluded_glow.values()).chain(chunks.water.values()).map(|mesh| mesh.vertices.len()).sum::<usize>();
    let opaque_meshes: Vec<GpuMesh> = chunks.opaque.values().filter_map(|mesh| renderer.upload(mesh)).collect();
    let glow_meshes: Vec<GpuMesh> = chunks.glow.values().filter_map(|mesh| renderer.upload(mesh)).collect();
    let occluded_glow_meshes: Vec<GpuMesh> = chunks.occluded_glow.values().filter_map(|mesh| renderer.upload(mesh)).collect();
    let water_meshes: Vec<GpuMesh> = chunks.water.values().filter_map(|mesh| renderer.upload(mesh)).collect();
    // the CPU copies of the meshes are no longer needed
    parallel::drop_later((chunks, pieces));

    let stats = format!(
        "{} buildings, {} road ways, {} trees, {} plants, {} props, {} chunks, {:.1}M vertices, {} graph nodes, {} raised lines",
        building_count,
        road_count,
        tree_count,
        plant_count,
        prop_count,
        opaque_meshes.len(),
        vertex_count as f32 / 1e6,
        road_graph.nodes.len(),
        surfaces.len()
    );

    World {
        chunks: opaque_meshes,
        water: water_meshes,
        sea,
        glow: glow_meshes,
        occluded_glow: occluded_glow_meshes,
        ground,
        walls,
        wall_grid,
        barriers,
        barrier_grid,
        interiors,
        surfaces,
        surface_segments,
        surface_grid,
        road_segments,
        road_segment_grid,
        street_names: names.list,
        road_graph,
        places,
        labels,
        map2d: map,
        skyline,
        bounds_min,
        bounds_max,
        stats,
    }
}
