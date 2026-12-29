//! AI traffic: cars follow the road graph, keep to the right and slow down for turns and for
//! what is in front of them.

use crate::geometry::lerp_angle;
use crate::vehicle::{Vehicle, VehicleKind};
use crate::world::World;
use macroquad::math::Vec2;
use macroquad::rand::gen_range;

/// Where a traffic car is on the road graph.
#[derive(Clone)]
pub struct TrafficState {
    /// the node the car came from, and which of its edges it follows
    pub from_node: u32,
    pub edge: u32,
    /// the node and edge it takes next, once chosen
    pub next: Option<(u32, u32)>,
    /// how far along the edge it is, m
    pub distance: f32,
    pub speed: f32,
    /// how long it has been held up, s
    pub stuck_time: f32,
}

/// The mix of traffic: each kind up to its cumulative share, buses for the rest.
const TRAFFIC_MIX: [(f32, VehicleKind); 4] = [(0.34, VehicleKind::Hatchback), (0.62, VehicleKind::Sedan), (0.84, VehicleKind::Estate), (0.96, VehicleKind::Van)];

/// A kind of car for traffic, in a realistic mix.
pub fn random_kind() -> VehicleKind {
    let draw = gen_range(0.0f32, 1.0);
    TRAFFIC_MIX.iter().find(|(limit, _)| draw < *limit).map_or(VehicleKind::Bus, |(_, kind)| *kind)
}

/// Turns sharper than this (as the cosine between the edges) are taken slowly, from this far
/// before them: at this speed, plus this much more for gentler turns, m/s.
const SHARP_TURN_COSINE: f32 = 0.85;
const TURN_BRAKING_DISTANCE: f32 = 18.0;
const TURN_MIN_SPEED: f32 = 4.0;
const TURN_SPEED_GAIN: f32 = 6.0;
/// A car held up for this long pushes on, s.
const MAX_WAIT: f32 = 6.0;
/// How fast traffic speeds up and slows down, m/s².
const TRAFFIC_ACCELERATION: f32 = 3.0;
const TRAFFIC_DECELERATION: f32 = 7.0;
/// How fast a car closes in on its point on the lane, and turns to its direction of travel (1/s).
const LANE_FOLLOW_RATE: f32 = 7.0;
const HEADING_FOLLOW_RATE: f32 = 10.0;
/// Buses and vans drive slower than the speed of the road.
const BUS_SPEED_FACTOR: f32 = 0.75;
const VAN_SPEED_FACTOR: f32 = 0.9;

impl Vehicle {
    /// AI step: follow the road graph, keep to the right, brake for vehicles ahead (when
    /// `blocked`); `caution` is the share of the usual speed the weather allows. A car that is not
    /// `near` the player does not lean with the road: nobody sees it.
    pub fn follow_traffic(&mut self, dt: f32, world: &World, blocked: bool, caution: f32, near: bool) {
        let speed_factor = self.kind_speed_factor() * caution;
        let Some(traffic) = self.traffic.as_mut() else { return };
        let nodes = &world.road_graph.nodes;
        let node = &nodes[traffic.from_node as usize];
        let Some(edge) = node.edges.get(traffic.edge as usize) else { return };
        let start = node.position;
        let end = nodes[edge.to as usize].position;
        let length = start.distance(end).max(0.01);

        if traffic.next.is_none() {
            traffic.next = choose_next(world, traffic.from_node, edge.to);
        }
        // turn sharpness ahead
        let mut target = edge.speed * speed_factor;
        if let Some((next_node, next_edge)) = traffic.next {
            let after = nodes[nodes[next_node as usize].edges[next_edge as usize].to as usize].position;
            let turn = (end - start).normalize_or_zero().dot((after - end).normalize_or_zero());
            if turn < SHARP_TURN_COSINE && length - traffic.distance < TURN_BRAKING_DISTANCE {
                target = target.min(TURN_MIN_SPEED + TURN_SPEED_GAIN * turn.max(0.0));
            }
        }
        if blocked {
            traffic.stuck_time += dt;
            if traffic.stuck_time < MAX_WAIT {
                target = 0.0;
            }
        } else {
            traffic.stuck_time = 0.0;
        }
        let rate = if target > traffic.speed { TRAFFIC_ACCELERATION } else { TRAFFIC_DECELERATION };
        traffic.speed += (target - traffic.speed).clamp(-rate * dt, rate * dt);
        traffic.distance += traffic.speed * dt;

        let mut lane = edge.lane;
        let (mut start, mut end, mut length) = (start, end, length);
        while traffic.distance >= length {
            traffic.distance -= length;
            match traffic.next.take() {
                Some((next_node, next_edge)) => {
                    traffic.from_node = next_node;
                    traffic.edge = next_edge;
                }
                None => {
                    // dead end: turn around if possible
                    let to = nodes[traffic.from_node as usize].edges[traffic.edge as usize].to;
                    let dead_end = &nodes[to as usize];
                    if dead_end.edges.is_empty() {
                        traffic.distance = length;
                        traffic.speed = 0.0;
                        break;
                    }
                    traffic.from_node = to;
                    traffic.edge = gen_range(0, dead_end.edges.len()) as u32;
                }
            }
            let node = &nodes[traffic.from_node as usize];
            let edge = &node.edges[traffic.edge as usize];
            start = node.position;
            end = nodes[edge.to as usize].position;
            length = start.distance(end).max(0.01);
            lane = edge.lane;
            traffic.next = choose_next(world, traffic.from_node, edge.to);
        }
        let direction = (end - start) / length;
        let right = Vec2::new(-direction.y, direction.x);
        let lane_point = start + direction * traffic.distance.min(length) + right * lane;
        // smooth follow of the lane point (rounds corners nicely)
        let follow = 1.0 - (-LANE_FOLLOW_RATE * dt).exp();
        let new_position = self.position + (lane_point - self.position) * follow;
        let movement = new_position - self.position;
        if movement.length_squared() > 1e-6 {
            let heading = movement.y.atan2(movement.x);
            self.heading = lerp_angle(self.heading, heading, (HEADING_FOLLOW_RATE * dt).min(1.0));
        }
        self.velocity = movement / dt.max(1e-4);
        self.position = new_position;
        if near {
            self.follow_ground(world, dt);
        } else {
            self.settle_on_ground(world, dt);
        }
    }

    fn kind_speed_factor(&self) -> f32 {
        match self.kind {
            VehicleKind::Bus => BUS_SPEED_FACTOR,
            VehicleKind::Van => VAN_SPEED_FACTOR,
            _ => 1.0,
        }
    }
}

/// How likely a car is to take an edge out of a junction: a base weight, more for going
/// straight on, more for faster roads.
const BASE_WEIGHT: f32 = 0.4;
const STRAIGHT_ON_WEIGHT: f32 = 1.2;
const ROAD_SPEED_WEIGHT: f32 = 0.08;

/// The node and edge a car arriving at node `at` from node `from` takes next: a random edge,
/// weighted towards going straight on and onto faster roads, turning back only at dead ends.
fn choose_next(world: &World, from: u32, at: u32) -> Option<(u32, u32)> {
    let nodes = &world.road_graph.nodes;
    let junction = &nodes[at as usize];
    let arriving = (junction.position - nodes[from as usize].position).normalize_or_zero();
    let mut options: Vec<(u32, f32)> = Vec::new();
    for (index, edge) in junction.edges.iter().enumerate() {
        if edge.to == from && junction.edges.len() > 1 {
            continue;
        }
        let leaving = (nodes[edge.to as usize].position - junction.position).normalize_or_zero();
        let straight = arriving.dot(leaving);
        let weight = BASE_WEIGHT + (straight + 1.0) * STRAIGHT_ON_WEIGHT + edge.speed * ROAD_SPEED_WEIGHT;
        options.push((index as u32, weight));
    }
    if options.is_empty() {
        return None;
    }
    let total: f32 = options.iter().map(|(_, weight)| weight).sum();
    let mut draw = gen_range(0.0, total);
    for (edge, weight) in &options {
        if draw < *weight {
            return Some((at, *edge));
        }
        draw -= weight;
    }
    Some((at, options[0].0))
}
