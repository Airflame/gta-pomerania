//! A world built without the GPU or map data, for unit tests of the game logic: flat ground at
//! height 0 (no elevation model is loaded in tests), building walls given as segments and a road
//! graph made by hand.

use super::railway::Railway;
use super::network::Node;
use super::road_graph::{Edge, RoadGraph};
use super::streaming::Streaming;
use super::{segment_grid, Map2D, Skyline, Walkway, Walkways, WaterNames, World, BARRIER_GRID_CELL, DOORSTEP_GRID_CELL, SURFACE_GRID_CELL, WALL_GRID_CELL, ROAD_SEGMENT_GRID_CELL};
use crate::geometry::Grid;
use macroquad::math::Vec2;

impl World {
    /// A world with only `walls` and a road graph of `roads`: each node's position and the edges
    /// leaving it.
    pub fn for_tests(walls: Vec<(Vec2, Vec2)>, roads: Vec<(Vec2, Vec<Edge>)>) -> World {
        let wall_grid = segment_grid(WALL_GRID_CELL, &walls, |wall| *wall);
        let nodes = roads.into_iter().map(|(position, edges)| Node { position, y: 0.0, edges }).collect();
        World {
            streaming: Streaming::idle(),
            sea: None,
            walls,
            wall_grid,
            barriers: Vec::new(),
            barrier_grid: Grid::new(BARRIER_GRID_CELL),
            locations: Default::default(),
            stores: Vec::new(),
            first_store_location: 0,
            doorsteps: Vec::new(),
            doorstep_grid: Grid::new(DOORSTEP_GRID_CELL),
            surfaces: Vec::new(),
            surface_segments: Vec::new(),
            surface_grid: Grid::new(SURFACE_GRID_CELL),
            road_segments: Vec::new(),
            road_segment_grid: Grid::new(ROAD_SEGMENT_GRID_CELL),
            street_names: Vec::new(),
            road_graph: RoadGraph::from_nodes(nodes),
            walkways: Walkways::from_nodes(Vec::new()),
            railway: Railway::default(),
            places: Vec::new(),
            labels: Vec::new(),
            water_names: WaterNames::default(),
            map2d: Map2D::default(),
            // an empty raster: nothing stands taller than the ground
            skyline: Skyline::default(),
            bounds_min: Vec2::ZERO,
            bounds_max: Vec2::ZERO,
            stats: String::new(),
        }
    }

    /// The same world with people's ways in it: each node's position and the walkways leaving it.
    pub fn with_walkways(self, ways: Vec<(Vec2, Vec<Walkway>)>) -> World {
        let nodes = ways.into_iter().map(|(position, edges)| Node { position, y: 0.0, edges }).collect();
        World { walkways: Walkways::from_nodes(nodes), ..self }
    }
}
