//! A world built without the GPU or map data, for unit tests of the game logic: flat ground at
//! height 0 (no elevation model is loaded in tests), building walls given as segments and a road
//! graph made by hand.

use super::road_graph::{Edge, Node, RoadGraph};
use super::{segment_grid, Map2D, Skyline, World, BARRIER_GRID_CELL, SURFACE_GRID_CELL, WALL_GRID_CELL, ROAD_SEGMENT_GRID_CELL};
use crate::geometry::Grid;
use macroquad::math::Vec2;

impl World {
    /// A world with only `walls` and a road graph of `roads`: each node's position and the edges
    /// leaving it.
    pub fn for_tests(walls: Vec<(Vec2, Vec2)>, roads: Vec<(Vec2, Vec<Edge>)>) -> World {
        let wall_grid = segment_grid(WALL_GRID_CELL, &walls, |wall| *wall);
        let nodes = roads.into_iter().map(|(position, edges)| Node { position, y: 0.0, edges }).collect();
        World {
            chunks: Vec::new(),
            water: Vec::new(),
            sea: None,
            glow: Vec::new(),
            occluded_glow: Vec::new(),
            ground: Vec::new(),
            walls,
            wall_grid,
            barriers: Vec::new(),
            barrier_grid: Grid::new(BARRIER_GRID_CELL),
            interiors: Vec::new(),
            surfaces: Vec::new(),
            surface_segments: Vec::new(),
            surface_grid: Grid::new(SURFACE_GRID_CELL),
            road_segments: Vec::new(),
            road_segment_grid: Grid::new(ROAD_SEGMENT_GRID_CELL),
            street_names: Vec::new(),
            road_graph: RoadGraph::from_nodes(nodes),
            places: Vec::new(),
            labels: Vec::new(),
            map2d: Map2D { triangles: Vec::new(), lines: Vec::new(), outlines: Vec::new() },
            // an empty raster: nothing stands taller than the ground
            skyline: Skyline::new(Vec2::ONE, Vec2::ZERO),
            bounds_min: Vec2::ZERO,
            bounds_max: Vec2::ZERO,
            stats: String::new(),
        }
    }
}
