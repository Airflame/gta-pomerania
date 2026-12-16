//! Level crossings: the nodes a railway in use shares with a road cars drive on.

use super::graph::TrackGraph;
use crate::osm::MapData;
use crate::world::roads::{hidden_tunnel, road_style};
use macroquad::math::Vec2;
use std::collections::HashMap;

#[derive(Clone, Copy, Debug)]
pub struct LevelCrossing {
    pub position: Vec2,
    /// the track graph's node there
    pub node: u32,
    /// unit directions of the track and of the road through it
    pub rail_direction: Vec2,
    pub road_direction: Vec2,
    /// the road's half width, m
    pub road_half_width: f32,
}

/// The unit direction of a polyline through its point `index`.
fn direction_through(points: &[Vec2], index: usize) -> Vec2 {
    let (before, after) = (points[index.saturating_sub(1)], points[(index + 1).min(points.len() - 1)]);
    (after - before).normalize_or_zero()
}

/// The level crossings of the tracks of `graph` with the roads cars drive on.
pub(super) fn find(data: &MapData, graph: &TrackGraph) -> Vec<LevelCrossing> {
    // the road through each node of a drivable road: (way, point index, half width)
    let mut roads: HashMap<u64, (usize, usize, f32)> = HashMap::new();
    for (way_index, way) in data.ways.iter().enumerate() {
        let Some(style) = road_style(&way.tags) else { continue };
        if !style.kind.drivable() || hidden_tunnel(&way.tags, style.kind) || way.tags.contains_key("bridge") || way.tags.contains_key("tunnel") {
            continue;
        }
        for (index, &node) in way.nodes.iter().enumerate() {
            if node != 0 {
                roads.entry(node).or_insert((way_index, index, style.half_width));
            }
        }
    }
    graph
        .nodes
        .iter()
        .enumerate()
        .filter_map(|(index, node)| {
            let &(way, point, half_width) = roads.get(&node.id)?;
            let (first, second) = (node.edges.first()?, node.edges.last()?);
            let ends = |edge: u32| {
                let edge = &graph.edges[edge as usize];
                graph.nodes[edge.other_end(index as u32) as usize].position
            };
            let rail_direction = (ends(*second) - ends(*first)).normalize_or_zero();
            let rail_direction = if rail_direction == Vec2::ZERO { (ends(*first) - node.position).normalize_or_zero() } else { rail_direction };
            Some(LevelCrossing {
                position: node.position,
                node: index as u32,
                rail_direction,
                road_direction: direction_through(&data.ways[way].points, point),
                road_half_width: half_width,
            })
        })
        .collect()
}
