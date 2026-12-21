//! The way a pedestrian takes over the walkways: along one side of an edge, round the corner (or
//! across the street) onto the next, and back again where it ends or a wall stands in the way.

use crate::game::spawn_area::Place;
use crate::world::{perp, Network, Walkway, World};
use macroquad::prelude::*;
use macroquad::rand::gen_range;

/// Two ways meet at a corner if they turn by more than this (the sine of the angle); else one
/// goes straight on into the other.
const CORNER_SINE: f32 = 0.2;
/// A corner lies at most this many times as far from the node as the two ways' sides together
/// (ways meeting at a sharp angle would have it far away).
const CORNER_REACH: f32 = 1.3;
/// How likely a way is taken at a junction: by how busy it is, this much at least (people per
/// metre), and this many times as much for going straight on as for turning right back.
const LEAST_CROWD: f32 = 0.002;
const STRAIGHT_ON_FACTOR: f32 = 4.0;
/// So many ways out of a junction are looked at for one not walled off.
const CHOICES_TRIED: usize = 4;
/// Pedestrians head for a point this far ahead on their way, m.
const LOOK_AHEAD: f32 = 2.5;
/// The end of an edge is reached within this distance, m.
const ARRIVAL_DISTANCE: f32 = 0.4;

/// The way along one edge and on to the next.
#[derive(Clone, Debug)]
pub struct Route {
    /// the node the edge leaves, and which of its edges it is
    from: u32,
    edge: u32,
    /// the side of the centre line walked on, as seen on the way (1 right, -1 left), and where
    /// between the walkway's inner and outer limits (0..1)
    side: f32,
    share: f32,
    /// the line walked along the edge, and the edge's direction
    start: Vec2,
    goal: Vec2,
    direction: Vec2,
    /// which edge of the next node is taken, and the side walked on there
    next: (u32, f32),
}

/// How far right of the centre line someone walks on `side`, at `share` of the walkway's breadth, m.
fn offset(walkway: &Walkway, side: f32, share: f32) -> f32 {
    side * (walkway.inner + (walkway.outer - walkway.inner) * share)
}

/// Where the line `offset_in` right of a way arriving at `node` along `arriving` meets the line
/// `offset_out` right of a way `leaving` it (unit directions).
fn corner(node: Vec2, arriving: Vec2, offset_in: f32, leaving: Vec2, offset_out: f32) -> Vec2 {
    let (right_in, right_out) = (perp(arriving), perp(leaving));
    let sine = arriving.perp_dot(leaving);
    if sine.abs() < CORNER_SINE {
        return node + (right_in * offset_in + right_out * offset_out) * 0.5;
    }
    // the point whose projections on the two normals are the two offsets
    let meeting = Vec2::new(offset_in * right_out.y - offset_out * right_in.y, offset_out * right_in.x - offset_in * right_out.x) / sine;
    node + meeting.clamp_length_max(Vec2::new(offset_in, offset_out).length() * CORNER_REACH)
}

/// The edge out of node `at` that leads to node `to`.
fn edge_back(network: &Network<Walkway>, at: u32, to: u32) -> Option<u32> {
    network.nodes[at as usize].edges.iter().position(|edge| edge.to == to).map(|index| index as u32)
}

impl Route {
    /// The way from `place` on, on `side` at `share` of the walkway's breadth (see the fields);
    /// and the point where it starts. None if a wall stands there.
    pub fn begin(world: &World, place: Place, side: f32, share: f32) -> Option<(Route, Vec2)> {
        let network = &world.walkways;
        let (from, to) = network.ends((place.from, place.edge));
        let direction = (to - from).normalize_or_zero();
        let walkway = &network.nodes[place.from as usize].edges[place.edge as usize];
        let middle = from + direction * place.distance;
        let start = middle + perp(direction) * offset(walkway, side, share);
        // (a house between the street and its pavement: the pavement runs through it)
        if world.raycast(middle, start) < 1.0 {
            return None;
        }
        Route::along(world, place.from, place.edge, side, share, start).map(|route| (route, start))
    }

    /// The way from `start` along an edge, with a way on from its end chosen. None if walls stand
    /// in the way to all of those tried.
    fn along(world: &World, from: u32, edge: u32, side: f32, share: f32, start: Vec2) -> Option<Route> {
        let network = &world.walkways;
        let walkway = &network.nodes[from as usize].edges[edge as usize];
        let (edge_start, node) = network.ends((from, edge));
        let direction = (node - edge_start).normalize_or_zero();
        // the edge and side taken next, how likely, and the corner there
        let mut options = Vec::new();
        for (index, way) in network.nodes[walkway.to as usize].edges.iter().enumerate() {
            let leaving = (network.nodes[way.to as usize].position - node).normalize_or_zero();
            let back = way.to == from;
            // (turning back on the same pavement, it is on the other side as seen)
            let next_side = if back { -side } else { side };
            let weight = if back { 0.0 } else { (way.crowd + LEAST_CROWD) * (1.0 + (STRAIGHT_ON_FACTOR - 1.0) * (direction.dot(leaving) + 1.0) * 0.5) };
            options.push(((index as u32, next_side), weight, corner(node, direction, offset(walkway, side, share), leaving, offset(way, next_side, share))));
        }
        for _ in 0..CHOICES_TRIED {
            let total: f32 = options.iter().map(|(_, weight, _)| weight).sum();
            let mut draw = gen_range(0.0, total);
            let chosen = options.iter().position(|(_, weight, _)| {
                draw -= weight;
                draw < 0.0
            });
            // (with only the way back left, that)
            let index = chosen.or_else(|| options.len().checked_sub(1))?;
            let (next, _, goal) = options.swap_remove(index);
            if world.raycast(start, goal) >= 1.0 {
                return Some(Route { from, edge, side, share, start, goal, direction, next });
            }
        }
        None
    }

    /// The walkway followed now.
    pub fn walkway<'a>(&self, world: &'a World) -> &'a Walkway {
        &world.walkways.nodes[self.from as usize].edges[self.edge as usize]
    }

    /// Has someone at `position` come to the end of the edge?
    pub fn arrived(&self, position: Vec2) -> bool {
        let left = self.goal - position;
        left.length() < ARRIVAL_DISTANCE || left.dot(self.direction) <= 0.0
    }

    /// Where someone at `position` walks towards: a little ahead on the line, so that they come
    /// back to it from beside it.
    pub fn target(&self, position: Vec2) -> Vec2 {
        let line = self.goal - self.start;
        let length = line.length().max(1e-3);
        let along = (position - self.start).dot(line) / length;
        self.start + line * ((along + LOOK_AHEAD).clamp(0.0, length) / length)
    }

    /// The way on from the end of the edge, which someone at `position` has reached; None if it is
    /// walled off.
    pub fn go_on(&self, world: &World, position: Vec2) -> Option<Route> {
        let (edge, side) = self.next;
        Route::along(world, self.walkway(world).to, edge, side, self.share, position)
    }

    /// The way back along the edge from `position`.
    pub fn turn_back(&self, world: &World, position: Vec2) -> Option<Route> {
        let to = self.walkway(world).to;
        let edge = edge_back(&world.walkways, to, self.from)?;
        Route::along(world, to, edge, -self.side, self.share, position)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn corners_lie_where_the_pavements_meet() {
        let node = Vec2::new(10.0, 20.0);
        // east, then south (a right turn, y being south): the inside corner is south-west
        let inside = corner(node, Vec2::X, 4.0, Vec2::Y, 3.0);
        assert!(inside.distance(node + Vec2::new(-3.0, 4.0)) < 1e-4, "{inside}");
        // on the left side: the outside corner, north-east
        let outside = corner(node, Vec2::X, -4.0, Vec2::Y, -3.0);
        assert!(outside.distance(node + Vec2::new(3.0, -4.0)) < 1e-4, "{outside}");
        // straight on, and back on the same pavement
        assert!(corner(node, Vec2::X, 4.0, Vec2::X, 4.0).distance(node + Vec2::new(0.0, 4.0)) < 1e-4);
        assert!(corner(node, Vec2::X, 4.0, -Vec2::X, -4.0).distance(node + Vec2::new(0.0, 4.0)) < 1e-4);
        // a sharp angle does not put it far away
        let sharp = corner(node, Vec2::X, 4.0, Vec2::from_angle(2.9), -4.0);
        assert!(sharp.distance(node) < 8.0, "{sharp}");
    }
}
