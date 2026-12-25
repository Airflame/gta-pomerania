//! Road, railway and waterway classification from OSM tags, and road segment lookups.

use super::railway::underpass::UNDERPASS_TAG;
use super::style::parse_number;
use crate::geometry::{self, Grid};
use crate::osm::Tags;
use crate::render::GroundCover;
use macroquad::math::Vec2;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum RoadKind {
    Major,
    Minor,
    Living,
    Service,
    Track,
    Pedestrian,
    Foot,
    Cycle,
}

impl RoadKind {
    /// Roads the AI traffic drives on.
    pub fn drivable_ai(self) -> bool {
        matches!(self, RoadKind::Major | RoadKind::Minor | RoadKind::Living)
    }

    /// Roads cars can drive on (streets and service roads).
    pub fn drivable(self) -> bool {
        matches!(self, RoadKind::Major | RoadKind::Minor | RoadKind::Living | RoadKind::Service)
    }

    /// Streets, which buildings face (not service roads or footpaths).
    pub fn street(self) -> bool {
        matches!(self, RoadKind::Major | RoadKind::Minor | RoadKind::Living | RoadKind::Pedestrian)
    }

    /// Anything wider than a footpath, cycleway or track.
    pub fn wide(self) -> bool {
        !matches!(self, RoadKind::Foot | RoadKind::Cycle | RoadKind::Track)
    }
}

/// A straight piece of a road's centre line.
#[derive(Clone, Copy)]
pub struct RoadSegment {
    pub start: Vec2,
    pub end: Vec2,
    pub kind: RoadKind,
    /// the street's name (an index into the world's names)
    pub name: Option<u32>,
}

/// How a road is drawn.
#[derive(Clone, Copy)]
pub struct RoadStyle {
    pub half_width: f32,
    pub color: [u8; 3],
    /// height of the surface above the ground, m
    pub lift: f32,
    pub kind: RoadKind,
    /// what it is paved with
    pub cover: GroundCover,
}

const ASPHALT: [u8; 3] = [50, 48, 60];
/// Major roads tagged with their lane count are this wide per lane, plus the edges (m)...
const LANE_WIDTH: f32 = 3.3;
const LANE_EDGES_WIDTH: f32 = 1.0;
/// ...but not much narrower than their class's usual width.
const MIN_LANE_TAGGED_SHARE: f32 = 0.7;

/// The style of a road; None for other ways (and for plazas, which are areas).
///
/// Every class has a height of its own, so that where roads meet the higher class lies on top
/// rather than z-fighting: major 0.40 (markings 0.44), minor 0.35 (markings 0.39, under major
/// asphalt), living 0.34, kerb 0.33, service 0.32, pavement 0.31, plazas (`area_style`)
/// 0.30-0.31 over the pedestrian ways across them at 0.29, track 0.28, cycle 0.26, foot 0.24;
/// and up to 8 mm more by what they are paved with (`cover_lift`).
pub fn road_style(tags: &Tags) -> Option<RoadStyle> {
    let highway = tags.get("highway")?.as_str();
    if matches!(tags.get("area").map(|value| value.as_str()), Some("yes")) {
        return None;
    }
    let lanes = tags.get("lanes").and_then(|lanes| parse_number(lanes));
    let (width, color, lift, kind) = match highway {
        "motorway" | "trunk" => (14.0, ASPHALT, 0.40, RoadKind::Major),
        "primary" => (11.0, ASPHALT, 0.40, RoadKind::Major),
        "secondary" => (9.5, ASPHALT, 0.40, RoadKind::Major),
        "tertiary" => (8.0, ASPHALT, 0.40, RoadKind::Major),
        "motorway_link" | "trunk_link" | "primary_link" | "secondary_link" | "tertiary_link" => (6.0, ASPHALT, 0.40, RoadKind::Major),
        "residential" | "unclassified" | "road" => (6.5, [58, 56, 68], 0.35, RoadKind::Minor),
        "living_street" => (5.0, [96, 84, 102], 0.34, RoadKind::Living),
        "service" => (4.2, [70, 66, 80], 0.32, RoadKind::Service),
        "track" => (3.2, [138, 112, 96], 0.28, RoadKind::Track),
        "pedestrian" => (6.0, [178, 150, 170], 0.29, RoadKind::Pedestrian),
        "footway" | "path" | "steps" | "bridleway" | "corridor" => (2.2, [184, 160, 168], 0.24, RoadKind::Foot),
        "cycleway" => (2.4, [176, 70, 126], 0.26, RoadKind::Cycle),
        _ => return None,
    };
    let width = match (kind, lanes) {
        (RoadKind::Major, Some(lanes)) => (lanes * LANE_WIDTH + LANE_EDGES_WIDTH).max(width * MIN_LANE_TAGGED_SHARE),
        _ => width,
    };
    let cover = surface_cover(tags).unwrap_or(match (kind, highway) {
        (RoadKind::Track, _) | (_, "path" | "bridleway") => GroundCover::Earth,
        (RoadKind::Pedestrian, _) => GroundCover::Setts,
        (RoadKind::Foot, _) => GroundCover::Slabs,
        _ => GroundCover::Asphalt,
    });
    Some(RoadStyle { half_width: width * 0.5, color: paved_color(kind, cover).unwrap_or(color), lift: lift + cover_lift(cover), kind, cover })
}

/// What a road or a car park is paved with, from its `surface` tag; None without one that tells.
pub fn surface_cover(tags: &Tags) -> Option<GroundCover> {
    Some(match tags.get("surface")?.as_str() {
        "asphalt" | "chipseal" => GroundCover::Asphalt,
        "paving_stones" | "bricks" | "grass_paver" | "concrete:slabs" | "concrete:blocks" | "granite_slabs" | "granite slabs" => GroundCover::Slabs,
        "sett" | "sett:plates" | "cobblestone" | "cobblestone:flattened" | "unhewn_cobblestone" | "stone" => GroundCover::Setts,
        "concrete" | "concrete:plates" | "concrete:lanes" => GroundCover::ConcretePlates,
        "gravel" | "fine_gravel" | "compacted" | "unpaved" | "pebblestone" => GroundCover::Gravel,
        "ground" | "dirt" | "earth" | "mud" | "grass" | "sand" | "wood" | "woodchips" => GroundCover::Earth,
        _ => return None,
    })
}

/// The colour of a road paved with something else than is usual for its kind; None: the kind's.
fn paved_color(kind: RoadKind, cover: GroundCover) -> Option<[u8; 3]> {
    match (kind, cover) {
        // (tracks have the colour of earth, cycleways are red whatever they are paved with)
        (RoadKind::Cycle, _) | (RoadKind::Track, GroundCover::Earth) => None,
        (_, GroundCover::Earth) => Some([138, 112, 96]),
        (_, GroundCover::Gravel) => Some([158, 144, 136]),
        (RoadKind::Pedestrian | RoadKind::Foot, GroundCover::Asphalt) => Some([112, 104, 120]),
        (RoadKind::Pedestrian | RoadKind::Foot, _) => None,
        (_, GroundCover::Asphalt) => (kind == RoadKind::Track).then_some([84, 80, 92]),
        (_, GroundCover::Slabs) => Some([112, 102, 116]),
        (_, GroundCover::Setts) => Some([104, 96, 108]),
        (_, GroundCover::ConcretePlates) => Some([132, 126, 134]),
        _ => None,
    }
}

/// Roads of one kind paved with different things lie this much apart (m), so that they do not
/// z-fight where they meet; all of them stay under the next kind (see `road_style`).
const COVER_LIFT_STEP: f32 = 0.0015;

fn cover_lift(cover: GroundCover) -> f32 {
    let step = match cover {
        GroundCover::Earth => 1.0,
        GroundCover::Gravel => 2.0,
        GroundCover::ConcretePlates => 3.0,
        GroundCover::Slabs => 4.0,
        GroundCover::Setts => 5.0,
        _ => 0.0,
    };
    step * COVER_LIFT_STEP
}

/// Is a road with this cover without a hard surface (and so without markings or a wet shine)?
pub fn unpaved(cover: GroundCover) -> bool {
    matches!(cover, GroundCover::Gravel | GroundCover::Earth)
}

/// How a railway is drawn.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct RailStyle {
    /// distance between the rails, m
    pub gauge: f32,
    /// false on disused lines: only the overgrown track bed is left
    pub has_rails: bool,
}

const STANDARD_GAUGE: f32 = 1.435;
const NARROW_GAUGE: f32 = 1.0;

impl RailStyle {
    /// Narrower than the standard gauge (the Koszalin narrow-gauge line).
    pub fn narrow(self) -> bool {
        self.gauge < STANDARD_GAUGE
    }
}

/// Railways that are drawn; None in tunnels.
pub fn rail_style(tags: &Tags) -> Option<RailStyle> {
    let (gauge, has_rails) = match tags.get("railway")?.as_str() {
        "rail" | "light_rail" => (STANDARD_GAUGE, true),
        "narrow_gauge" => (NARROW_GAUGE, true),
        "disused" | "abandoned" => (STANDARD_GAUGE, false),
        _ => return None,
    };
    (!tags.contains_key("tunnel")).then_some(RailStyle { gauge, has_rails })
}

/// Half width of a drawn waterway; None in tunnels and culverts.
pub fn waterway_half_width(tags: &Tags) -> Option<f32> {
    let half_width = match tags.get("waterway")?.as_str() {
        "river" => 6.0,
        "canal" => 3.0,
        "stream" => 1.6,
        "ditch" | "drain" => 0.8,
        _ => return None,
    };
    (!tags.contains_key("tunnel") && !tags.contains_key("culvert")).then_some(half_width)
}

/// Is this a road in a tunnel that is left out of the world (only streets and station underpasses,
/// see `railway::underpass`, are drawn in tunnels)?
pub fn hidden_tunnel(tags: &Tags, kind: RoadKind) -> bool {
    matches!(tags.get("tunnel").map(|value| value.as_str()), Some("yes" | "building_passage"))
        && kind != RoadKind::Major
        && kind != RoadKind::Minor
        && !tags.contains_key(UNDERPASS_TAG)
}

/// Is the road one-way (or a roundabout)?
pub(super) fn oneway(tags: &Tags) -> bool {
    matches!(tags.get("oneway").map(|value| value.as_str()), Some("yes" | "-1" | "true" | "1")) || tags.get("junction").is_some_and(|junction| junction == "roundabout")
}

/// The road segments and a grid of them, for finding the roads near a point.
#[derive(Clone, Copy)]
pub struct Roads<'a> {
    pub segments: &'a [RoadSegment],
    pub grid: &'a Grid,
}

/// Streets are named within this distance; other roads and paths count as this much further.
const STREET_NAME_REACH: f32 = 30.0;
const SIDE_ROAD_NAME_PENALTY: f32 = 8.0;
/// `facing` ignores roads closer than this (a point on the road has no side to face), m.
const MIN_FACING_DISTANCE: f32 = 0.3;

impl Roads<'_> {
    /// Calls `visit` with every segment that may pass within `radius` of `point`.
    fn query(&self, point: Vec2, radius: f32, mut visit: impl FnMut(&RoadSegment)) {
        self.grid.query(point - Vec2::splat(radius), point + Vec2::splat(radius), |index| visit(&self.segments[index as usize]));
    }

    /// Does a segment of a kind accepted by `accept` pass within `radius` of `point`?
    pub fn any_near(&self, point: Vec2, radius: f32, accept: impl Fn(RoadKind) -> bool) -> bool {
        let mut found = false;
        self.query(point, radius, |segment| {
            if found || !accept(segment.kind) {
                return;
            }
            let (closest, _) = geometry::closest_point_on_segment(point, segment.start, segment.end);
            found = closest.distance_squared(point) < radius * radius;
        });
        found
    }

    /// The nearest segment of a kind accepted by `accept` within `radius` of `point`: (closest
    /// point, unit direction, kind).
    pub fn nearest(&self, point: Vec2, radius: f32, accept: impl Fn(RoadKind) -> bool) -> Option<(Vec2, Vec2, RoadKind)> {
        let mut best: Option<(f32, Vec2, Vec2, RoadKind)> = None;
        self.query(point, radius, |segment| {
            if !accept(segment.kind) {
                return;
            }
            let (closest, _) = geometry::closest_point_on_segment(point, segment.start, segment.end);
            let distance = closest.distance(point);
            if distance < radius && best.is_none_or(|(best_distance, ..)| distance < best_distance) {
                best = Some((distance, closest, (segment.end - segment.start).normalize_or_zero(), segment.kind));
            }
        });
        best.map(|(_, closest, direction, kind)| (closest, direction, kind))
    }

    /// The name of the street at `point` (an index into the world's names).
    pub fn street_at(&self, point: Vec2) -> Option<u32> {
        let reach = STREET_NAME_REACH;
        let mut best: Option<(f32, u32)> = None;
        self.query(point, reach, |segment| {
            if let Some(name) = segment.name {
                let (closest, _) = geometry::closest_point_on_segment(point, segment.start, segment.end);
                let mut distance = closest.distance(point);
                if !segment.kind.street() {
                    distance += SIDE_ROAD_NAME_PENALTY;
                }
                if distance < reach && best.is_none_or(|(best_distance, _)| distance < best_distance) {
                    best = Some((distance, name));
                }
            }
        });
        best.map(|(_, name)| name)
    }

    /// The unit normal of the nearest road or path within `radius` of `point`, pointing towards
    /// `point`.
    pub fn facing(&self, point: Vec2, radius: f32) -> Option<Vec2> {
        let mut best: Option<(f32, Vec2)> = None;
        self.query(point, radius, |segment| {
            let (closest, _) = geometry::closest_point_on_segment(point, segment.start, segment.end);
            let distance = closest.distance(point);
            if distance > MIN_FACING_DISTANCE && best.is_none_or(|(best_distance, _)| distance < best_distance) {
                best = Some((distance, (closest - point) / distance));
            }
        });
        best.map(|(_, normal)| normal)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::osm::Tags;

    fn tags(pairs: &[(&str, &str)]) -> Tags {
        pairs.iter().map(|(key, value)| (key.to_string(), value.to_string())).collect()
    }

    #[test]
    fn classification() {
        assert_eq!(road_style(&tags(&[("highway", "primary")])).unwrap().kind, RoadKind::Major);
        assert!(road_style(&tags(&[("highway", "pedestrian"), ("area", "yes")])).is_none());
        assert!(hidden_tunnel(&tags(&[("tunnel", "yes")]), RoadKind::Foot));
        assert!(!hidden_tunnel(&tags(&[("tunnel", "yes")]), RoadKind::Major));
        assert_eq!(rail_style(&tags(&[("railway", "rail")])), Some(RailStyle { gauge: STANDARD_GAUGE, has_rails: true }));
        assert_eq!(rail_style(&tags(&[("railway", "rail"), ("tunnel", "yes")])), None);
        assert_eq!(waterway_half_width(&tags(&[("waterway", "river")])), Some(6.0));
        assert_eq!(waterway_half_width(&tags(&[("waterway", "stream"), ("culvert", "yes")])), None);
        assert!(oneway(&tags(&[("junction", "roundabout")])));
        assert!(!oneway(&tags(&[("oneway", "no")])));
    }

    #[test]
    fn lane_count_widens_major_roads() {
        let half_width = |pairs: &[(&str, &str)]| road_style(&tags(pairs)).unwrap().half_width;
        assert_eq!(half_width(&[("highway", "primary")]), 5.5);
        assert_eq!(half_width(&[("highway", "primary"), ("lanes", "4")]), (4.0 * LANE_WIDTH + LANE_EDGES_WIDTH) * 0.5);
        assert_eq!(half_width(&[("highway", "primary"), ("lanes", "1")]), 11.0 * MIN_LANE_TAGGED_SHARE * 0.5);
    }

    #[test]
    fn lookups() {
        let segment = |start: (f32, f32), end: (f32, f32), kind| RoadSegment { start: Vec2::from(start), end: Vec2::from(end), kind, name: None };
        let segments = [segment((0.0, 0.0), (100.0, 0.0), RoadKind::Foot), segment((0.0, 20.0), (100.0, 20.0), RoadKind::Major)];
        let mut grid = Grid::new(40.0);
        for (index, segment) in segments.iter().enumerate() {
            grid.insert_segment(segment.start, segment.end, index as u32);
        }
        let roads = Roads { segments: &segments, grid: &grid };
        let point = Vec2::new(50.0, 5.0);
        assert!(roads.any_near(point, 6.0, |_| true));
        assert!(!roads.any_near(point, 6.0, RoadKind::wide));
        assert!(roads.any_near(point, 16.0, RoadKind::wide));
        let (closest, direction, kind) = roads.nearest(point, 30.0, RoadKind::drivable).unwrap();
        assert_eq!((closest, direction, kind), (Vec2::new(50.0, 20.0), Vec2::X, RoadKind::Major));
        assert_eq!(roads.facing(point, 30.0), Some(Vec2::new(0.0, -1.0)));
        assert!(roads.nearest(point, 10.0, RoadKind::drivable).is_none());
    }
}
