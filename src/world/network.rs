//! A network of nodes joined by one-way links, with lookups by place: the roads the traffic
//! drives on (`road_graph`) and the ways people walk on (`walkways`).

use super::elevation::Elevation;
use crate::geometry::Grid;
use crate::osm::Way;
use macroquad::math::Vec2;
use std::collections::HashMap;

/// What joins a node to the next one.
pub trait Link {
    /// the index of the node it leads to
    fn to(&self) -> u32;
}

pub struct Node<L> {
    pub position: Vec2,
    /// elevation of the way's surface (without the lift of its layer over the ground)
    pub y: f32,
    pub edges: Vec<L>,
}

/// The nodes (with their outgoing edges), a grid of the nodes with edges, the directed edges
/// (from, index in the node's edges) and a grid of their midpoints.
pub struct Network<L> {
    pub nodes: Vec<Node<L>>,
    pub node_grid: Grid,
    pub directed_edges: Vec<(u32, u32)>,
    pub directed_edge_grid: Grid,
}

const NODE_GRID_CELL: f32 = 60.0;
const EDGE_GRID_CELL: f32 = 100.0;

impl<L: Link> Network<L> {
    /// Indexes the nodes and their directed edges in the lookup grids.
    pub(super) fn from_nodes(nodes: Vec<Node<L>>) -> Network<L> {
        let mut node_grid = Grid::new(NODE_GRID_CELL);
        let mut directed_edges = Vec::new();
        let mut directed_edge_grid = Grid::new(EDGE_GRID_CELL);
        for (index, node) in nodes.iter().enumerate() {
            if !node.edges.is_empty() {
                node_grid.insert_box(node.position, node.position, index as u32);
            }
            for (edge_index, edge) in node.edges.iter().enumerate() {
                let middle = (node.position + nodes[edge.to() as usize].position) * 0.5;
                directed_edge_grid.insert_box(middle, middle, directed_edges.len() as u32);
                directed_edges.push((index as u32, edge_index as u32));
            }
        }
        Network { nodes, node_grid, directed_edges, directed_edge_grid }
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

    /// Where a directed edge starts and ends.
    pub fn ends(&self, (from, edge): (u32, u32)) -> (Vec2, Vec2) {
        let node = &self.nodes[from as usize];
        (node.position, self.nodes[node.edges[edge as usize].to() as usize].position)
    }
}

/// Builds a network out of OSM ways, which meet where they share a node.
pub(super) struct NetworkBuilder<'a, L> {
    elevation: &'a Elevation,
    node_of_id: HashMap<u64, u32>,
    nodes: Vec<Node<L>>,
}

impl<'a, L: Link> NetworkBuilder<'a, L> {
    pub(super) fn new(elevation: &'a Elevation) -> NetworkBuilder<'a, L> {
        NetworkBuilder { elevation, node_of_id: HashMap::new(), nodes: Vec::new() }
    }

    /// The network's nodes along `way`, adding those it does not have yet.
    pub(super) fn nodes_of(&mut self, way: &Way) -> Vec<u32> {
        let nodes = &mut self.nodes;
        way.nodes
            .iter()
            .zip(&way.points)
            .map(|(id, point)| {
                *self.node_of_id.entry(*id).or_insert_with(|| {
                    nodes.push(Node { position: *point, y: self.elevation.node_height(*id, *point), edges: Vec::new() });
                    (nodes.len() - 1) as u32
                })
            })
            .collect()
    }

    /// Adds an edge out of node `from`.
    pub(super) fn link(&mut self, from: u32, edge: L) {
        self.nodes[from as usize].edges.push(edge);
    }

    pub(super) fn finish(self) -> Network<L> {
        Network::from_nodes(self.nodes)
    }
}
