//! Teleports: to the landmarks on the number keys (1-9, 0), or to any point on the roads.

use super::on_foot::OnFoot;
use super::Game;
use crate::osm;
use crate::world::Edge;
use macroquad::prelude::*;

/// The landmarks on the number keys: name, latitude, longitude.
pub const LANDMARKS: [(&str, f64, f64); 10] = [
    ("Rynek Staromiejski", 54.19086, 16.18165),
    ("Dworzec PKP Koszalin", 54.19068, 16.16972),
    ("Amfiteatr im. I. J. Paderewskiego", 54.19362, 16.18816),
    ("Politechnika Koszalińska, Śniadeckich", 54.20362, 16.19743),
    ("Góra Chełmska", 54.20390, 16.22700),
    ("Bałtycki Teatr Dramatyczny", 54.18642, 16.18502),
    ("Osiedle Unii Europejskiej", 54.21946, 16.17378),
    ("Katedra", 54.18961, 16.18016),
    ("Jamno", 54.24527, 16.16695),
    ("Mielno, Jezioro Jamno", 54.25608, 16.05206),
];

/// Traffic this near the destination is taken away, m.
const CLEARED_RADIUS: f32 = 15.0;

impl Game {
    /// Moves the player to the landmark `index`.
    pub(super) fn teleport(&mut self, index: usize) {
        let (name, latitude, longitude) = LANDMARKS[index];
        self.teleport_to(name, osm::project(latitude, longitude));
    }

    /// Moves the player to the road node nearest to `point`, in the lane of the road that heads
    /// most towards it (so it is in view).
    pub(super) fn teleport_to(&mut self, name: &str, point: Vec2) {
        let Some(node_index) = self.world.nearest_node(point) else { return };
        let nodes = &self.world.road_graph.nodes;
        let node = &nodes[node_index as usize];
        let node_position = node.position;
        let towards_point = (point - node_position).normalize_or_zero();
        let along = |edge: &Edge| nodes[edge.to as usize].position - node_position;
        let edge = node.edges.iter().max_by(|edge_a, edge_b| {
            let score = |edge: &Edge| along(edge).normalize_or_zero().dot(towards_point);
            score(edge_a).total_cmp(&score(edge_b))
        });
        let heading = edge
            .map(|edge| {
                let direction = along(edge);
                direction.y.atan2(direction.x)
            })
            .unwrap_or(0.0);
        let lane = edge.map(|edge| edge.lane).unwrap_or(0.0);
        let right = Vec2::new(-heading.sin(), heading.cos());
        let position = node_position + right * lane;
        let y = self.world.surface_height(position, node.y);
        // (out of any location, onto the road)
        self.inside = None;
        // clear traffic near the destination
        self.vehicles.retain(|vehicle| vehicle.is_player || vehicle.position.distance(node_position) > CLEARED_RADIUS);
        // off a train, on foot
        if let Some(index) = self.riding.take() {
            self.trains.trains.trains[index].rider = None;
            self.on_foot = Some(OnFoot::new(position, y, heading));
        }
        if let Some(person) = self.on_foot.as_mut() {
            person.position = position;
            person.y = y;
            person.heading = heading;
        } else if let Some(index) = self.player_index() {
            let vehicle = &mut self.vehicles[index];
            vehicle.position = position;
            vehicle.y = y;
            vehicle.vertical_speed = 0.0;
            vehicle.heading = heading;
            vehicle.velocity = Vec2::ZERO;
            vehicle.steering = 0.0;
            if let Some(flight) = vehicle.flight.as_mut() {
                flight.ground();
            }
        }
        self.camera.yaw = heading;
        self.show_message(format!("Teleport: {name}"));
    }
}
