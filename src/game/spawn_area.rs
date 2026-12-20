//! Where traffic and pedestrians appear: the edges of a network around the player, each as likely
//! as its length and how busy it is make it.

use crate::world::{Link, Network};
use macroquad::prelude::*;
use macroquad::rand::gen_range;

/// The edges are gathered again when the player has moved this far, m.
const REFRESH_DISTANCE: f32 = 50.0;
/// Moving more than this share of the radius at once is a jump (a teleport).
const JUMP_SHARE: f32 = 0.25;

/// A place on a network.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    /// the node it lies after, and which of its edges it lies on
    pub from: u32,
    pub edge: u32,
    /// how far along the edge, m
    pub distance: f32,
}

#[derive(Default)]
pub struct SpawnArea {
    /// where and how far round the edges were gathered (None: not yet)
    gathered: Option<(Vec2, f32)>,
    edges: Vec<(u32, u32)>,
    /// for each edge, the sum of the weights up to and including its own
    sums: Vec<f32>,
}

impl SpawnArea {
    /// Keeps the area round `centre`, with the edges whose middles are within `radius`, each
    /// weighing `density` of it per metre. Returns whether the area is new or has jumped, with
    /// nobody in it yet.
    pub fn update<L: Link>(&mut self, network: &Network<L>, centre: Vec2, radius: f32, density: impl Fn(&L) -> f32) -> bool {
        let mut jumped = true;
        if let Some((last_centre, last_radius)) = self.gathered {
            let moved = last_centre.distance(centre);
            if moved < REFRESH_DISTANCE && last_radius == radius {
                return false;
            }
            jumped = moved > radius * JUMP_SHARE;
        }
        self.gathered = Some((centre, radius));
        self.edges.clear();
        self.sums.clear();
        let mut sum = 0.0;
        network.directed_edge_grid.query(centre - Vec2::splat(radius), centre + Vec2::splat(radius), |index| {
            let (from, edge) = network.directed_edges[index as usize];
            let (start, end) = network.ends((from, edge));
            let weight = start.distance(end) * density(&network.nodes[from as usize].edges[edge as usize]);
            if weight > 0.0 && ((start + end) * 0.5).distance(centre) < radius {
                sum += weight;
                self.edges.push((from, edge));
                self.sums.push(sum);
            }
        });
        jumped
    }

    /// The weight of all the edges.
    pub fn total(&self) -> f32 {
        self.sums.last().copied().unwrap_or(0.0)
    }

    /// A random place on the edges, if there are any.
    pub fn pick<L: Link>(&self, network: &Network<L>) -> Option<Place> {
        if self.edges.is_empty() {
            return None;
        }
        let draw = gen_range(0.0, self.total());
        let index = self.sums.partition_point(|sum| *sum <= draw).min(self.edges.len() - 1);
        let (from, edge) = self.edges[index];
        let (start, end) = network.ends((from, edge));
        Some(Place { from, edge, distance: gen_range(0.0, start.distance(end)) })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::{Edge, World};

    /// A short road of 10 m and a long one of 90 m, each one-way.
    fn roads() -> World {
        let edge = |to| vec![Edge { to, speed: 10.0, lane: 0.0 }];
        let nodes = vec![(Vec2::ZERO, edge(1)), (Vec2::new(10.0, 0.0), edge(2)), (Vec2::new(100.0, 0.0), Vec::new())];
        World::for_tests(Vec::new(), nodes)
    }

    #[test]
    fn longer_edges_are_picked_more_often() {
        let world = roads();
        let mut area = SpawnArea::default();
        assert!(area.pick(&world.road_graph).is_none());
        assert!(area.update(&world.road_graph, Vec2::ZERO, 500.0, |_| 2.0));
        assert_eq!(area.total(), 200.0);
        let mut on_long_road = 0;
        for _ in 0..1000 {
            let place = area.pick(&world.road_graph).unwrap();
            let length = if place.from == 1 { 90.0 } else { 10.0 };
            assert!((0.0..=length).contains(&place.distance));
            on_long_road += (place.from == 1) as i32;
        }
        assert!((850..950).contains(&on_long_road), "{on_long_road}");
    }

    #[test]
    fn the_area_follows_the_player_and_tells_a_jump() {
        let world = roads();
        let mut area = SpawnArea::default();
        let mut update = |x: f32| area.update(&world.road_graph, Vec2::new(x, 0.0), 1000.0, |_| 1.0);
        assert!(update(0.0));
        assert!(!update(10.0) && !update(100.0));
        assert!(update(900.0));
        // out of reach of every road
        update(5000.0);
        assert_eq!(area.total(), 0.0);
        assert!(area.pick(&world.road_graph).is_none());
    }
}
