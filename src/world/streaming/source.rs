//! What the regions are built from (the map data and what the global pass worked out from it)
//! and building one region: the same builders as the whole world once was built with, given the
//! features near the region and keeping only the region's chunks (see `Keep`), so that a region
//! comes out the same whichever regions around it are loaded.

use super::BuiltRegion;
use crate::geometry::Grid;
use crate::osm::MapData;
use crate::scenery::{landmarks, mielno, props, stations};
use crate::terrain;
use crate::world::areas::{self, Site};
use crate::world::chunks::{region_bounds, Chunks, Keep, RegionKey};
use crate::world::elevation::Elevation;
use crate::world::lines::{self, Density, LinesContext};
use crate::world::railway::RailwayScenery;
use crate::world::roads::{road_style, RoadKind, RoadSegment, Roads};
use crate::world::skyline::SkylinePatch;
use crate::world::{segment_grid, vegetation, ROAD_SEGMENT_GRID_CELL, WALL_GRID_CELL};
use macroquad::math::Vec2;
use std::collections::{HashMap, HashSet};

/// Features within this distance of a region are built with it (what a feature puts in a chunk
/// stands within its bounds, or close to them), m.
const FEATURE_MARGIN: f32 = 200.0;
/// Cells of the index of the features by their bounds, m.
const FEATURE_GRID_CELL: f32 = 256.0;
/// Mielno's palms stand clear of buildings and of roads by this much.
const RESORT_PALM_ROAD_CLEARANCE: f32 = 2.6;

/// The map data and what the global pass worked out from it, all a region's build needs.
pub(in crate::world) struct RegionSource {
    pub(in crate::world) data: MapData,
    pub(in crate::world) elevation: Elevation,
    pub(in crate::world) density: Density,
    pub(in crate::world) hints: landmarks::Hints,
    /// the roads meeting at each junction (see `lines::road_junctions`)
    pub(in crate::world) junctions: HashMap<u64, Vec<u32>>,
    /// the nodes where footways cross roads (see `road_details::crossing_nodes`)
    pub(in crate::world) crossings: HashSet<u64>,
    /// street name of each way
    pub(in crate::world) way_names: Vec<Option<u32>>,
    /// the ground layers' sub-layer lifts (see `areas::layer_lifts`)
    pub(in crate::world) lifts: Vec<f32>,
    pub(in crate::world) road_segments: Vec<RoadSegment>,
    /// the collision walls, which the skyline keeps
    pub(in crate::world) walls: Vec<(Vec2, Vec2)>,
    /// the stations' platforms, buildings and level crossings
    pub(in crate::world) railway: RailwayScenery,
}

/// The ways, areas and points of the map indexed by their bounds.
struct FeatureIndex {
    ways: Grid,
    areas: Grid,
    points: Grid,
}

impl FeatureIndex {
    fn new(data: &MapData) -> FeatureIndex {
        let (mut ways, mut areas, mut points) = (Grid::new(FEATURE_GRID_CELL), Grid::new(FEATURE_GRID_CELL), Grid::new(FEATURE_GRID_CELL));
        for (index, way) in data.ways.iter().enumerate() {
            let (low, high) = crate::geometry::bounds(&way.points);
            ways.insert_box(low, high, index as u32);
        }
        for (index, area) in data.areas.iter().enumerate() {
            let (low, high) = crate::geometry::bounds(&area.outer);
            areas.insert_box(low, high, index as u32);
        }
        for (index, point) in data.points.iter().enumerate() {
            points.insert_box(point.position, point.position, index as u32);
        }
        FeatureIndex { ways, areas, points }
    }
}

/// The ids in `grid` within the box `low`..`high`, each once, in ascending order.
fn ids_within(grid: &Grid, low: Vec2, high: Vec2) -> Vec<u32> {
    let mut ids = Vec::new();
    grid.query(low, high, |id| ids.push(id));
    ids.sort_unstable();
    ids.dedup();
    ids
}

/// Mielno's palms along its streets.
fn resort_road_palms(chunks: &mut Chunks, data: &MapData, site: &Site) {
    for way in &data.ways {
        let Some(style) = road_style(&way.tags) else { continue };
        let street = matches!(style.kind, RoadKind::Major | RoadKind::Minor) && !way.tags.contains_key("tunnel");
        if street && way.points.iter().any(|point| mielno::in_resort(*point)) {
            mielno::road_palms(chunks, &way.points, style.half_width, &|point| site.in_building(point) || site.near_road(point, RESORT_PALM_ROAD_CLEARANCE));
        }
    }
}

impl RegionSource {
    /// Builds regions as `next` hands out their keys, handing each to `done`, until `next`
    /// returns None.
    pub(super) fn serve(&self, mut next: impl FnMut() -> Option<RegionKey>, mut done: impl FnMut(BuiltRegion)) {
        let road_segment_grid = segment_grid(ROAD_SEGMENT_GRID_CELL, &self.road_segments, |segment| (segment.start, segment.end));
        let roads = Roads { segments: &self.road_segments, grid: &road_segment_grid };
        let site = Site::new(&self.data, roads);
        let wall_grid = segment_grid(WALL_GRID_CELL, &self.walls, |wall| *wall);
        let index = FeatureIndex::new(&self.data);
        while let Some(key) = next() {
            done(self.build(&site, &index, &wall_grid, key));
        }
    }

    /// Builds region `key`: its chunks, its detailed ground and its part of the skyline.
    fn build(&self, site: &Site, index: &FeatureIndex, wall_grid: &Grid, key: RegionKey) -> BuiltRegion {
        let keep = Keep::Region(key);
        let (low, high) = region_bounds(key);
        let (near_low, near_high) = (low - Vec2::splat(FEATURE_MARGIN), high + Vec2::splat(FEATURE_MARGIN));
        let ways = ids_within(&index.ways, near_low, near_high);
        let areas = ids_within(&index.areas, near_low, near_high);
        let points = ids_within(&index.points, near_low, near_high);

        // in the order the whole world was once built in, which is the order of the meshes in a chunk
        let context = LinesContext { data: &self.data, elevation: &self.elevation, density: &self.density, way_names: &self.way_names, junctions: &self.junctions, crossings: &self.crossings };
        let (_, mut meshes) = lines::linear_features(&context, &ways, keep);
        let (_, area_meshes) = areas::area_features(&self.data, &areas, &self.lifts, site, &self.hints, keep);
        meshes.extend(area_meshes);
        let (mut chunks, pieces) = Chunks::concat(meshes, keep);
        drop(pieces);
        let nearby = self.data.subset(&ways, &areas, &points);
        vegetation::single_trees(&mut chunks, &nearby, site, &self.hints);
        vegetation::tree_rows(&mut chunks, &nearby, site);
        // (the walls were all collected by the global pass)
        let mut walls = Vec::new();
        props::build(&mut chunks, &nearby, site.roads, &mut walls, &self.hints.park);
        resort_road_palms(&mut chunks, &nearby, site);
        stations::build(&mut chunks, &self.railway, &mut walls);
        self.hints.stores.build_fronts(&mut chunks);
        // the resort's beach follows the whole coastline: it is built from all the data
        if mielno::may_reach(low, high) {
            mielno::build(&mut chunks, &self.data, site.roads, &mut walls, &|point| site.in_building(point));
        }

        let ground = terrain::detailed_ground(low, high);
        let mut skyline = SkylinePatch::new(key);
        skyline.add_meshes(&chunks.opaque.values().collect::<Vec<_>>());
        let (patch_low, patch_high) = skyline.bounds();
        let walls: Vec<(Vec2, Vec2)> = ids_within(wall_grid, patch_low, patch_high).into_iter().map(|index| self.walls[index as usize]).collect();
        skyline.keep_solid(&walls, &site.footprints_near(patch_low, patch_high));
        BuiltRegion { key, chunks, ground, skyline }
    }
}
