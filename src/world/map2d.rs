//! The 2D map: its primitives and the street name labels.

use macroquad::math::Vec2;
use std::collections::HashMap;
use super::{mesh::point_at, roads::RoadKind};

/// A candidate street-name label for the 2D map.
pub struct StreetLabel {
    pub name: u32,
    pub pos: Vec2,
    /// direction of the street at the label (radians, world x/z)
    pub angle: f32,
    /// length (m) of the roughly straight stretch the label sits on
    pub run: f32,
    pub kind: RoadKind,
}

/// A line of the 2D map (a road, railway or waterway segment), `width` metres wide.
#[derive(Clone, Copy)]
pub struct MapLine {
    pub a: Vec2,
    pub b: Vec2,
    pub width: f32,
    pub col: [u8; 3],
}

/// Primitives for the 2D map texture.
#[derive(Default)]
pub struct Map2D {
    pub tris: Vec<([Vec2; 3], [u8; 3])>,
    pub lines: Vec<MapLine>,
    /// building footprint edges (drawn on the detailed vector map)
    pub outlines: Vec<(Vec2, Vec2)>,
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
    let close = |a: Vec2, b: Vec2| a.distance_squared(b) < 0.25;
    let mut out = Vec::new();
    while let Some(mut cur) = parts.pop() {
        loop {
            let (head, tail) = (cur[0], *cur.last().unwrap());
            let found = parts.iter().position(|p| {
                close(p[0], tail) || close(*p.last().unwrap(), tail) || close(p[0], head) || close(*p.last().unwrap(), head)
            });
            let Some(i) = found else { break };
            let mut p = parts.swap_remove(i);
            if close(p[0], tail) {
                cur.extend_from_slice(&p[1..]);
            } else if close(*p.last().unwrap(), tail) {
                p.reverse();
                cur.extend_from_slice(&p[1..]);
            } else if close(*p.last().unwrap(), head) {
                p.extend_from_slice(&cur[1..]);
                cur = p;
            } else {
                p.reverse();
                p.extend_from_slice(&cur[1..]);
                cur = p;
            }
        }
        out.push(cur);
    }
    out
}

/// Length of the roughly straight stretch around arc position `s` in direction `d` (one way).
pub(super) fn straight_run(pts: &[Vec2], total: f32, s: f32, d: Vec2, step: f32) -> f32 {
    let mut run = 0.0;
    let mut t = s;
    loop {
        let nt = t + step;
        if nt < 0.0 || nt > total || run >= 600.0 {
            return run;
        }
        let (_, dir) = point_at(pts, nt.clamp(0.0, total - 0.01));
        if dir.dot(d).abs() < 0.96 {
            return run;
        }
        run += step.abs();
        t = nt;
    }
}

pub(super) fn build_labels(named: HashMap<u32, (RoadKind, Vec<Vec<Vec2>>)>) -> Vec<StreetLabel> {
    let mut labels = Vec::new();
    for (name, (kind, lines)) in named {
        for chain in join_chains(lines) {
            let total: f32 = chain.windows(2).map(|w| w[0].distance(w[1])).sum();
            if total < 25.0 {
                continue;
            }
            // one candidate per ~150 m (so part of a long street on screen still gets a label)
            let count = ((total / 150.0).floor() as usize).max(1);
            for k in 0..count {
                let s = total * (k as f32 + 0.5) / count as f32;
                let (p, d) = point_at(&chain, s);
                let fwd = straight_run(&chain, total, s, d, 5.0);
                let back = straight_run(&chain, total, s, d, -5.0);
                let pos = p + d * ((fwd - back) * 0.5);
                labels.push(StreetLabel { name, pos, angle: d.y.atan2(d.x), run: fwd + back, kind });
            }
        }
    }
    // (ties broken by name and position, so the order does not depend on hash map iteration)
    labels.sort_by(|a, b| {
        label_rank(a.kind)
            .cmp(&label_rank(b.kind))
            .then(b.run.total_cmp(&a.run))
            .then(a.name.cmp(&b.name))
            .then(a.pos.x.total_cmp(&b.pos.x))
            .then(a.pos.y.total_cmp(&b.pos.y))
    });
    labels
}
