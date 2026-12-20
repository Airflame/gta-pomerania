//! The graph of drivable roads the AI traffic follows.

use super::elevation::Elevation;
use super::network::{Link, Network, NetworkBuilder};
use super::roads::{road_style, RoadKind};
use crate::osm::MapData;

pub struct Edge {
    pub to: u32,
    /// the speed driven along it, m/s
    pub speed: f32,
    /// lateral offset of the driving lane from the centreline (to the right)
    pub lane: f32,
}

impl Link for Edge {
    fn to(&self) -> u32 {
        self.to
    }
}

pub type RoadGraph = Network<Edge>;

/// Speeds on the kinds of road (m/s): about 50, 30 and 18 km/h.
const MAJOR_ROAD_SPEED: f32 = 14.0;
const MINOR_ROAD_SPEED: f32 = 8.5;
const SLOW_ROAD_SPEED: f32 = 5.0;
/// On two-way roads the lane lies half of the half width right of the centre line, at most this far.
const MAX_LANE_OFFSET: f32 = 2.0;

/// Which ways a road may be driven: (forwards, backwards).
fn driving_directions(tags: &crate::osm::Tags) -> (bool, bool) {
    let roundabout = tags.get("junction").is_some_and(|junction| junction == "roundabout");
    match tags.get("oneway").map(|value| value.as_str()) {
        Some("yes" | "true" | "1") => (true, false),
        Some("-1") => (false, true),
        _ if roundabout => (true, false),
        _ => (true, true),
    }
}

impl RoadGraph {
    pub(super) fn build(data: &MapData, elevation: &Elevation) -> RoadGraph {
        let mut builder = NetworkBuilder::new(elevation);
        for way in &data.ways {
            let Some(style) = road_style(&way.tags) else { continue };
            if !style.kind.drivable_ai() || way.nodes.len() != way.points.len() {
                continue;
            }
            let (forwards, backwards) = driving_directions(&way.tags);
            let speed = match style.kind {
                RoadKind::Major => MAJOR_ROAD_SPEED,
                RoadKind::Minor => MINOR_ROAD_SPEED,
                _ => SLOW_ROAD_SPEED,
            };
            let lane = if forwards && backwards { (style.half_width * 0.5).min(MAX_LANE_OFFSET) } else { 0.0 };
            let way_nodes = builder.nodes_of(way);
            for pair in way_nodes.windows(2) {
                let (start, end) = (pair[0], pair[1]);
                if start == end {
                    continue;
                }
                if forwards {
                    builder.link(start, Edge { to: end, speed, lane });
                }
                if backwards {
                    builder.link(end, Edge { to: start, speed, lane });
                }
            }
        }
        builder.finish()
    }
}
