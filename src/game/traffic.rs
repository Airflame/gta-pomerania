//! AI traffic around the player: cars appear on the roads out of sight, drive (stopping for
//! what is in front of them) and are taken away again far behind.

use super::{Game, SAME_LEVEL};
use crate::vehicle::aircraft::AIRBORNE;
use crate::vehicle::car::{self, TrafficState};
use crate::vehicle::{self, forward, Vehicle};
use macroquad::prelude::*;
use macroquad::rand::gen_range;

/// How many AI cars drive around the player.
const TRAFFIC_TARGET: usize = 42;
/// New cars appear between these distances from the player (out of sight), and disappear
/// beyond this one, m.
const SPAWN_MIN_DISTANCE: f32 = 140.0;
const SPAWN_MAX_DISTANCE: f32 = 380.0;
const DESPAWN_DISTANCE: f32 = 520.0;
/// With fewer than this share of the target (at the start, after a teleport), this many cars
/// appear each frame, from this near.
const REFILL_SHARE: usize = 3;
const REFILL_COUNT: usize = 8;
const REFILL_MIN_DISTANCE: f32 = 25.0;
/// Parked vehicles are taken away this far from the player, or after standing this long (s).
const PARKED_DESPAWN_DISTANCE: f32 = 700.0;
const MAX_PARKED_TIME: f32 = 600.0;
/// A new car needs this much room around it, m, and starts at this share of the road's speed.
const SPAWN_CLEARANCE: f32 = 14.0;
const START_SPEED_SHARE: f32 = 0.6;
/// A car looks this far ahead (plus half its length, plus this many seconds of its speed), and
/// this far to the sides, for what blocks it, from just in front of its middle.
const LOOK_AHEAD: f32 = 6.0;
const LOOK_AHEAD_TIME: f32 = 1.1;
const LOOK_SIDEWAYS: f32 = 2.3;
const LOOK_FROM: f32 = 0.5;
/// Oncoming traffic (heading against it more than this, as a cosine) this far to the side is
/// already passing, and does not block.
const ONCOMING_COSINE: f32 = -0.5;
const PASSING_SIDEWAYS: f32 = 1.6;

impl Game {
    /// AI traffic: each car follows its route and stops for what is in front of it.
    pub(super) fn drive_traffic(&mut self, dt: f32) {
        let others: Vec<(Vec2, Vec2, bool, f32)> = self.vehicles.iter().map(|vehicle| (vehicle.position, forward(vehicle.heading), vehicle.altitude() < AIRBORNE, vehicle.y)).collect();
        // (not the player inside a location)
        let person = self.on_foot.as_ref().filter(|_| self.inside.is_none()).map(|person| (person.position, person.y));
        // trains, and the level crossings closed for them
        let obstacles = self.train_obstacles();
        // slower in the rain, the snow and the fog
        let caution = self.weather.caution();
        for index in 0..self.vehicles.len() {
            if self.vehicles[index].traffic.is_none() {
                continue;
            }
            let vehicle = &self.vehicles[index];
            let ahead = forward(vehicle.heading);
            let right = Vec2::new(-ahead.y, ahead.x);
            let speed = vehicle.traffic.as_ref().map(|traffic| traffic.speed).unwrap_or(0.0);
            let look = LOOK_AHEAD + vehicle.kind.spec().length * 0.5 + speed * LOOK_AHEAD_TIME;
            let mut blocked = false;
            let mut check = |position: Vec2, y: f32, other_ahead: Option<Vec2>| {
                // (not what is on a bridge above or a road below)
                if (y - vehicle.y).abs() > SAME_LEVEL {
                    return;
                }
                let offset = position - vehicle.position;
                let along = offset.dot(ahead);
                let sideways = offset.dot(right).abs();
                if along > LOOK_FROM && along < look && sideways < LOOK_SIDEWAYS {
                    // ignore oncoming traffic that is already beside us
                    if let Some(other_ahead) = other_ahead
                        && other_ahead.dot(ahead) < ONCOMING_COSINE
                        && sideways > PASSING_SIDEWAYS
                    {
                        return;
                    }
                    blocked = true;
                }
            };
            for (other, (position, other_ahead, on_ground, y)) in others.iter().enumerate() {
                if other != index && *on_ground {
                    check(*position, *y, Some(*other_ahead));
                }
            }
            if let Some((position, y)) = person {
                check(position, y, None);
            }
            for (position, y) in &obstacles {
                check(*position, *y, None);
            }
            self.vehicles[index].follow_traffic(dt, &self.world, blocked, caution);
        }
    }

    /// Removes vehicles far from the player and spawns traffic around them.
    pub(super) fn manage_traffic(&mut self) {
        let (player, _) = self.player_pose();
        self.vehicles.retain(|vehicle| {
            if vehicle.is_player {
                return true;
            }
            let distance = vehicle.position.distance(player);
            if vehicle.traffic.is_some() { distance < DESPAWN_DISTANCE } else { distance < PARKED_DESPAWN_DISTANCE && vehicle.parked_time < MAX_PARKED_TIME }
        });
        let traffic_count = self.vehicles.iter().filter(|vehicle| vehicle.traffic.is_some()).count();
        if traffic_count < TRAFFIC_TARGET {
            let refill = traffic_count < TRAFFIC_TARGET / REFILL_SHARE;
            for _ in 0..if refill { REFILL_COUNT } else { 1 } {
                self.spawn_traffic(player, if refill { REFILL_MIN_DISTANCE } else { SPAWN_MIN_DISTANCE });
            }
        }
    }

    /// A car on a random road from `min_distance` to `SPAWN_MAX_DISTANCE` from `around`, in its
    /// lane, unless something is in the way there.
    fn spawn_traffic(&mut self, around: Vec2, min_distance: f32) {
        let graph = &self.world.road_graph;
        let mut candidates = Vec::new();
        graph.directed_edge_grid.query(around - Vec2::splat(SPAWN_MAX_DISTANCE), around + Vec2::splat(SPAWN_MAX_DISTANCE), |index| {
            let (from, edge) = graph.directed_edges[index as usize];
            let distance = graph.nodes[from as usize].position.distance(around);
            if distance > min_distance && distance < SPAWN_MAX_DISTANCE {
                candidates.push((from, edge));
            }
        });
        if candidates.is_empty() {
            return;
        }
        let (from, edge_index) = candidates[gen_range(0, candidates.len())];
        let start = graph.nodes[from as usize].position;
        let edge = &graph.nodes[from as usize].edges[edge_index as usize];
        let end = graph.nodes[edge.to as usize].position;
        let direction = (end - start).normalize_or_zero();
        let position = start + Vec2::new(-direction.y, direction.x) * edge.lane;
        if self.vehicles.iter().any(|vehicle| vehicle.position.distance(position) < SPAWN_CLEARANCE) {
            return;
        }
        let kind = car::random_kind();
        let speed = edge.speed * START_SPEED_SHARE;
        let y = self.world.surface_height(position, graph.nodes[from as usize].y);
        let mut new_car = Vehicle::new(kind, position, y, direction.y.atan2(direction.x), vehicle::random_color(kind), car::random_glow());
        new_car.traffic = Some(TrafficState { from_node: from, edge: edge_index, next: None, distance: 0.0, speed, stuck_time: 0.0 });
        self.vehicles.push(new_car);
    }
}
