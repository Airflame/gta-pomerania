//! Where the game starts: at one of the landmarks, or at any point on the roads.

use super::Game;
use crate::osm;
use crate::world::Edge;
use macroquad::prelude::*;

/// The landmarks to start at (`--at`): latitude, longitude.
const LANDMARKS: [(f64, f64); 10] = [
    (54.19086, 16.18165), // Rynek Staromiejski
    (54.19068, 16.16972), // Dworzec PKP Koszalin
    (54.19362, 16.18816), // Amfiteatr im. I. J. Paderewskiego
    (54.20362, 16.19743), // Politechnika Koszalińska, Śniadeckich
    (54.20390, 16.22700), // Góra Chełmska
    (54.18642, 16.18502), // Bałtycki Teatr Dramatyczny
    (54.21946, 16.17378), // Osiedle Unii Europejskiej
    (54.18961, 16.18016), // Katedra
    (54.24527, 16.16695), // Jamno
    (54.25608, 16.05206), // Mielno, Jezioro Jamno
];

/// Vehicles this near the starting place are taken away, m.
const CLEARED_RADIUS: f32 = 15.0;

impl Game {
    /// Puts the player's vehicle at the landmark `index` (the last one if there are fewer).
    pub(super) fn start_at_landmark(&mut self, index: usize) {
        let (latitude, longitude) = LANDMARKS[index.min(LANDMARKS.len() - 1)];
        self.start_near(osm::project(latitude, longitude));
    }

    /// Puts the player's vehicle at the road node nearest to `point`, in the lane of the road that
    /// heads most towards it (so it is in view).
    pub(super) fn start_near(&mut self, point: Vec2) {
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
        self.vehicles.retain(|vehicle| vehicle.is_player || vehicle.position.distance(node_position) > CLEARED_RADIUS);
        if let Some(index) = self.player_index() {
            let vehicle = &mut self.vehicles[index];
            vehicle.position = position;
            vehicle.y = y;
            vehicle.heading = heading;
        }
        self.camera.yaw = heading;
    }
}
