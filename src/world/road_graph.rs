//! The graph of drivable roads the AI traffic follows.

use super::elevation::Elevation;
use super::roads::{road_style, RoadKind};
use crate::geometry::Grid;
use crate::osm::MapData;
use macroquad::math::Vec2;
use std::collections::HashMap;

pub struct Edge {
    pub to: u32,
    /// the speed driven along it, m/s
    pub speed: f32,
    /// lateral offset of the driving lane from the centreline (to the right)
    pub lane: f32,
}

pub struct Node {
    pub position: Vec2,
    /// elevation of the road surface
    pub y: f32,
    pub edges: Vec<Edge>,
}

/// The nodes (with their outgoing edges), a grid of the nodes with edges, the directed edges
/// (from, index in the node's edges) and a grid of their midpoints.
pub struct RoadGraph {
    pub nodes: Vec<Node>,
    pub node_grid: Grid,
    pub directed_edges: Vec<(u32, u32)>,
    pub directed_edge_grid: Grid,
}

/// Speeds on the kinds of road (m/s): about 50, 30 and 18 km/h.
const MAJOR_ROAD_SPEED: f32 = 14.0;
const MINOR_ROAD_SPEED: f32 = 8.5;
const SLOW_ROAD_SPEED: f32 = 5.0;
/// On two-way roads the lane lies half of the half width right of the centre line, at most this far.
const MAX_LANE_OFFSET: f32 = 2.0;
const NODE_GRID_CELL: f32 = 60.0;
const EDGE_GRID_CELL: f32 = 100.0;

/// Which ways a road may be driven: (forwards, backwards).
fn driving_directions(tags: &crate::osm::Tags) -> (bool, bool) {
    let roundabout = tags.get("junction").is_some_and(|junction| junction == "roundabout");
    match tags.get("oneway").map(|value| value.as_str()) {
        Some("yes" | "true" | "1") => (true, false),
        Some("-1") => (false, true),
        _ if roundabout => (true, false),
        _ => (true, true),
    }
}

impl RoadGraph {
    pub(super) fn build(data: &MapData, elevation: &Elevation) -> RoadGraph {
        let mut node_of_id: HashMap<u64, u32> = HashMap::new();
        let mut nodes: Vec<Node> = Vec::new();
        for way in &data.ways {
            let Some(style) = road_style(&way.tags) else { continue };
            if !style.kind.drivable_ai() || way.nodes.len() != way.points.len() {
                continue;
            }
            let (forwards, backwards) = driving_directions(&way.tags);
            let speed = match style.kind {
                RoadKind::Major => MAJOR_ROAD_SPEED,
                RoadKind::Minor => MINOR_ROAD_SPEED,
                _ => SLOW_ROAD_SPEED,
            };
            let lane = if forwards && backwards { (style.half_width * 0.5).min(MAX_LANE_OFFSET) } else { 0.0 };
            let way_nodes: Vec<u32> = way
                .nodes
                .iter()
                .zip(&way.points)
                .map(|(id, point)| {
                    *node_of_id.entry(*id).or_insert_with(|| {
                        nodes.push(Node { position: *point, y: elevation.node_height(*id, *point), edges: Vec::new() });
                        (nodes.len() - 1) as u32
                    })
                })
                .collect();
            for pair in way_nodes.windows(2) {
                let (start, end) = (pair[0], pair[1]);
                if start == end {
                    continue;
                }
                if forwards {
                    nodes[start as usize].edges.push(Edge { to: end, speed, lane });
                }
                if backwards {
                    nodes[end as usize].edges.push(Edge { to: start, speed, lane });
                }
            }
        }
        RoadGraph::from_nodes(nodes)
    }

    /// Indexes the nodes and their directed edges in the lookup grids.
    pub(super) fn from_nodes(nodes: Vec<Node>) -> RoadGraph {
        let mut node_grid = Grid::new(NODE_GRID_CELL);
        let mut directed_edges = Vec::new();
        let mut directed_edge_grid = Grid::new(EDGE_GRID_CELL);
        for (index, node) in nodes.iter().enumerate() {
            if !node.edges.is_empty() {
                node_grid.insert_box(node.position, node.position, index as u32);
            }
            for (edge_index, edge) in node.edges.iter().enumerate() {
                let middle = (node.position + nodes[edge.to as usize].position) * 0.5;
                directed_edge_grid.insert_box(middle, middle, directed_edges.len() as u32);
                directed_edges.push((index as u32, edge_index as u32));
            }
        }
        RoadGraph { nodes, node_grid, directed_edges, directed_edge_grid }
    }

    /// The node with edges nearest to `point`.
    pub fn nearest_node(&self, point: Vec2) -> Option<u32> {
        const FIRST_RADIUS: f32 = 60.0;
        const MAX_RADIUS: f32 = 5000.0;
        let mut radius = FIRST_RADIUS;
        while radius < MAX_RADIUS {
            let mut best: Option<(f32, u32)> = None;
            self.node_grid.query(point - Vec2::splat(radius), point + Vec2::splat(radius), |index| {
                let distance = self.nodes[index as usize].position.distance(point);
                if distance < radius && best.is_none_or(|(best_distance, _)| distance < best_distance) {
                    best = Some((distance, index));
                }
            });
            if let Some((_, index)) = best {
                return Some(index);
            }
            radius *= 2.0;
        }
        None
    }
}
