//! The 2D map: its primitives and the street name labels.

use super::{polyline::{point_at, polyline_length}, roads::RoadKind};
use crate::osm::Border;
use macroquad::math::Vec2;
use std::collections::HashMap;

/// A candidate street-name label for the 2D map.
pub struct StreetLabel {
    pub name: u32,
    pub position: Vec2,
    /// direction of the street at the label (radians, world x/z)
    pub angle: f32,
    /// length (m) of the roughly straight stretch the label sits on
    pub straight_length: f32,
    pub kind: RoadKind,
}

/// A line of the 2D map (a road, railway or waterway segment), `width` metres wide.
#[derive(Clone, Copy)]
pub struct MapLine {
    pub start: Vec2,
    pub end: Vec2,
    pub width: f32,
    pub color: [u8; 3],
}

/// Primitives for the 2D map texture.
#[derive(Default)]
pub struct Map2D {
    /// filled triangles and their colours
    pub triangles: Vec<([Vec2; 3], [u8; 3])>,
    pub lines: Vec<MapLine>,
    /// building footprint edges (drawn on the detailed vector map)
    pub outlines: Vec<(Vec2, Vec2)>,
    /// the borders of the powiats and gminas
    pub borders: Vec<Border>,
}

/// Lower = more important. None = never labelled.
pub fn label_rank(kind: RoadKind) -> Option<u8> {
    match kind {
        RoadKind::Major => Some(0),
        RoadKind::Minor | RoadKind::Living | RoadKind::Pedestrian => Some(1),
        RoadKind::Service => Some(2),
        RoadKind::Track | RoadKind::Foot | RoadKind::Cycle => Some(3),
    }
}

/// Joins polylines that share endpoints into longer chains.
pub fn join_chains(mut parts: Vec<Vec<Vec2>>) -> Vec<Vec<Vec2>> {
    /// Ends closer than this (squared, m²) are joined.
    const JOIN_DISTANCE_SQUARED: f32 = 0.25;
    let touch = |first: Vec2, second: Vec2| first.distance_squared(second) < JOIN_DISTANCE_SQUARED;
    let mut chains = Vec::new();
    while let Some(mut chain) = parts.pop() {
        loop {
            let (head, tail) = (chain[0], *chain.last().unwrap());
            let next_part = parts.iter().position(|part| {
                let (part_head, part_tail) = (part[0], *part.last().unwrap());
                touch(part_head, tail) || touch(part_tail, tail) || touch(part_head, head) || touch(part_tail, head)
            });
            let Some(index) = next_part else { break };
            let mut part = parts.swap_remove(index);
            if touch(part[0], tail) {
                chain.extend_from_slice(&part[1..]);
            } else if touch(*part.last().unwrap(), tail) {
                part.reverse();
                chain.extend_from_slice(&part[1..]);
            } else if touch(*part.last().unwrap(), head) {
                part.extend_from_slice(&chain[1..]);
                chain = part;
            } else {
                part.reverse();
                part.extend_from_slice(&chain[1..]);
                chain = part;
            }
        }
        chains.push(chain);
    }
    chains
}

/// A street label is not placed over a straight stretch longer than this, m.
const MAX_STRAIGHT_LENGTH: f32 = 600.0;
/// A street still counts as straight while it turns by less than this (cosine of the angle).
const STRAIGHT_COSINE: f32 = 0.96;
/// Streets shorter than this are not labelled, m.
const MIN_LABELLED_LENGTH: f32 = 25.0;
/// One label candidate per this many metres of street (so part of a long street on screen
/// still gets a label).
const LABEL_SPACING: f32 = 150.0;
/// The straight stretch is measured in steps of this many metres.
const STRAIGHT_STEP: f32 = 5.0;

/// Length of the roughly straight stretch from distance `start` along `points` in `direction`
/// (one way; `step` < 0 walks backwards), `total` being the polyline's length.
pub(super) fn straight_length(points: &[Vec2], total: f32, start: f32, direction: Vec2, step: f32) -> f32 {
    let mut length = 0.0;
    let mut distance = start;
    loop {
        let next_distance = distance + step;
        if next_distance < 0.0 || next_distance > total || length >= MAX_STRAIGHT_LENGTH {
            return length;
        }
        let (_, next_direction) = point_at(points, next_distance.clamp(0.0, total - 0.01));
        if next_direction.dot(direction).abs() < STRAIGHT_COSINE {
            return length;
        }
        length += step.abs();
        distance = next_distance;
    }
}

/// Label candidates for the named streets (`named`: name, kind and the pieces of the street),
/// the most important first.
pub(super) fn build_labels(named: HashMap<u32, (RoadKind, Vec<Vec<Vec2>>)>) -> Vec<StreetLabel> {
    let mut labels = Vec::new();
    for (name, (kind, lines)) in named {
        for chain in join_chains(lines) {
            let total = polyline_length(&chain);
            if total < MIN_LABELLED_LENGTH {
                continue;
            }
            let count = ((total / LABEL_SPACING).floor() as usize).max(1);
            for index in 0..count {
                let distance = total * (index as f32 + 0.5) / count as f32;
                let (point, direction) = point_at(&chain, distance);
                let forward = straight_length(&chain, total, distance, direction, STRAIGHT_STEP);
                let backward = straight_length(&chain, total, distance, direction, -STRAIGHT_STEP);
                // (centred on the straight stretch)
                let position = point + direction * ((forward - backward) * 0.5);
                labels.push(StreetLabel { name, position, angle: direction.y.atan2(direction.x), straight_length: forward + backward, kind });
            }
        }
    }
    // (ties broken by name and position, so the order does not depend on hash map iteration)
    labels.sort_by(|first, second| {
        label_rank(first.kind)
            .cmp(&label_rank(second.kind))
            .then(second.straight_length.total_cmp(&first.straight_length))
            .then(first.name.cmp(&second.name))
            .then(first.position.x.total_cmp(&second.position.x))
            .then(first.position.y.total_cmp(&second.position.y))
    });
    labels
}
