//! AI traffic around the player: cars appear on the roads out of sight, drive (stopping for
//! what is in front of them) and are taken away again far behind.

use super::spawn_area::{Place, SpawnArea};
use super::{Game, SAME_LEVEL};
use crate::geometry::Grid;
use crate::render::to_3d;
use crate::vehicle::aircraft::AIRBORNE;
use crate::vehicle::car::{self, TrafficState};
use crate::vehicle::{self, forward, Vehicle};
use crate::world::perp;
use macroquad::prelude::*;

/// Traffic drives as far from the player as the render distance, but no further than this, m (a
/// car further off is hardly a pixel); cars past it by this share are taken away.
const MAX_TRAFFIC_REACH: f32 = 2200.0;
const DESPAWN_MARGIN: f32 = 0.1;
/// How many cars drive on a metre of lane, for each m/s driven along it (the fast roads are the
/// busy ones); and how many there are around the player at least and at most.
const TRAFFIC_DENSITY: f32 = 0.0003;
const MIN_TRAFFIC: f32 = 12.0;
const MAX_TRAFFIC: f32 = 700.0;
/// New cars appear out of the camera's view this far from the player at least, or beyond this
/// share of the reach, m; so many tries a frame.
const SPAWN_MIN_DISTANCE: f32 = 140.0;
const SPAWN_IN_VIEW_SHARE: f32 = 0.6;
const SPAWN_TRIES: usize = 4;
/// At the start and after a teleport the roads are filled at once, in view too: so many tries a
/// frame, from this near, m.
const FILL_TRIES: usize = 60;
const FILL_MIN_DISTANCE: f32 = 25.0;
/// Parked vehicles are taken away where the traffic is, but no nearer to the player than this, or
/// after standing this long (s).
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
/// People only block this far to the sides (those on the pavement do not).
const LOOK_SIDEWAYS_FOR_PEOPLE: f32 = 1.6;
/// Cars lean with the road within this distance of the player, m.
const LEANING_DISTANCE: f32 = 500.0;
/// What may block cars is looked up in a grid of cells this wide, m.
const OBSTACLE_CELL: f32 = 40.0;

/// The traffic around the player, but for the cars (which are among the game's vehicles).
#[derive(Default)]
pub struct Traffic {
    area: SpawnArea,
    /// the roads are still being filled after a start or a teleport
    filling: bool,
}

impl Traffic {
    /// The cars are gone: fills the roads again at once, as at the start.
    pub(super) fn refill(&mut self) {
        *self = Traffic { filling: true, ..Traffic::default() };
    }
}

/// What a car may have to stop for.
struct Obstacle {
    position: Vec2,
    y: f32,
    /// which way it heads (vehicles only)
    ahead: Option<Vec2>,
    /// how far to the side of a car's way it blocks it, m
    sideways: f32,
}

impl Game {
    /// AI traffic: each car follows its route and stops for what is in front of it.
    pub(super) fn drive_traffic(&mut self, dt: f32) {
        let mut obstacles = Vec::new();
        let vehicles = self.vehicles.iter().filter(|vehicle| vehicle.altitude() < AIRBORNE);
        obstacles.extend(vehicles.map(|vehicle| Obstacle { position: vehicle.position, y: vehicle.y, ahead: Some(forward(vehicle.heading)), sideways: LOOK_SIDEWAYS }));
        // (not the player inside a location)
        let player = self.on_foot.as_ref().filter(|_| self.inside.is_none()).map(|person| (person.position, person.y));
        let people = player.into_iter().chain(self.pedestrians.standing());
        obstacles.extend(people.map(|(position, y)| Obstacle { position, y, ahead: None, sideways: LOOK_SIDEWAYS_FOR_PEOPLE }));
        // trains, and the level crossings closed for them
        obstacles.extend(self.train_obstacles().into_iter().map(|(position, y)| Obstacle { position, y, ahead: None, sideways: LOOK_SIDEWAYS }));
        let mut grid = Grid::new(OBSTACLE_CELL);
        for (index, obstacle) in obstacles.iter().enumerate() {
            grid.insert_box(obstacle.position, obstacle.position, index as u32);
        }
        // slower in the rain, the snow and the fog
        let caution = self.weather.caution();
        let (around, _) = self.player_pose();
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
            let (near, far) = (vehicle.position, vehicle.position + ahead * look);
            let margin = Vec2::splat(LOOK_SIDEWAYS);
            grid.query(near.min(far) - margin, near.max(far) + margin, |obstacle| {
                let obstacle = &obstacles[obstacle as usize];
                // (not what is on a bridge above or a road below)
                if (obstacle.y - vehicle.y).abs() > SAME_LEVEL {
                    return;
                }
                let offset = obstacle.position - vehicle.position;
                let along = offset.dot(ahead);
                let sideways = offset.dot(right).abs();
                // (the car itself is not ahead of itself)
                if along > LOOK_FROM && along < look && sideways < obstacle.sideways {
                    // ignore oncoming traffic that is already beside us
                    let passing = obstacle.ahead.is_some_and(|other_ahead| other_ahead.dot(ahead) < ONCOMING_COSINE) && sideways > PASSING_SIDEWAYS;
                    blocked |= !passing;
                }
            });
            let near = vehicle.position.distance(around) < LEANING_DISTANCE;
            self.vehicles[index].follow_traffic(dt, &self.world, blocked, caution, near);
        }
    }

    /// Removes vehicles far from the player and spawns traffic around them.
    pub(super) fn manage_traffic(&mut self) {
        let (player, _) = self.player_pose();
        let reach = self.settings.render_distance.min(MAX_TRAFFIC_REACH);
        let despawn_distance = reach * (1.0 + DESPAWN_MARGIN);
        self.vehicles.retain(|vehicle| {
            if vehicle.is_player {
                return true;
            }
            let distance = vehicle.position.distance(player);
            if vehicle.traffic.is_some() { distance < despawn_distance } else { distance < despawn_distance.max(PARKED_DESPAWN_DISTANCE) && vehicle.parked_time < MAX_PARKED_TIME }
        });
        self.traffic.filling |= self.traffic.area.update(&self.world.road_graph, player, reach, |edge| edge.speed * TRAFFIC_DENSITY);
        let target = self.traffic.area.total().clamp(MIN_TRAFFIC, MAX_TRAFFIC) as usize;
        let mut count = self.vehicles.iter().filter(|vehicle| vehicle.traffic.is_some()).count();
        let filling = self.traffic.filling;
        for _ in 0..if filling { FILL_TRIES } else { SPAWN_TRIES } {
            if count >= target || self.traffic.area.total() == 0.0 {
                self.traffic.filling = false;
                break;
            }
            count += self.spawn_traffic(player, if filling { None } else { Some(reach * SPAWN_IN_VIEW_SHARE) }) as usize;
        }
    }

    /// A car at a random place on the roads around `around`, in its lane, unless something is in
    /// the way there or the player would see it appear: in view nearer than `hidden_beyond` (None:
    /// it may). Returns whether there is one.
    fn spawn_traffic(&mut self, around: Vec2, hidden_beyond: Option<f32>) -> bool {
        let graph = &self.world.road_graph;
        let Some(Place { from, edge: edge_index, distance: along }) = self.traffic.area.pick(graph) else { return false };
        let (start, end) = graph.ends((from, edge_index));
        let edge = &graph.nodes[from as usize].edges[edge_index as usize];
        let direction = (end - start).normalize_or_zero();
        let position = start + direction * along + perp(direction) * edge.lane;
        let height = |node: u32| graph.nodes[node as usize].y;
        let road_height = height(from) + (height(edge.to) - height(from)) * along / start.distance(end).max(1e-3);
        let distance = position.distance(around);
        let allowed = match hidden_beyond {
            None => distance > FILL_MIN_DISTANCE,
            Some(hidden) => distance > hidden || (distance > SPAWN_MIN_DISTANCE && !self.renderer.in_view(to_3d(position, road_height))),
        };
        if !allowed || self.vehicles.iter().any(|vehicle| vehicle.position.distance(position) < SPAWN_CLEARANCE) {
            return false;
        }
        let kind = car::random_kind();
        let speed = edge.speed * START_SPEED_SHARE;
        let y = self.world.surface_height(position, road_height);
        let mut new_car = Vehicle::new(kind, position, y, direction.y.atan2(direction.x), vehicle::random_color(kind), car::random_glow());
        new_car.traffic = Some(TrafficState { from_node: from, edge: edge_index, next: None, distance: along, speed, stuck_time: 0.0 });
        self.vehicles.push(new_car);
        true
    }
}
