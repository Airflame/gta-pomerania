//! Road, railway and waterway classification from OSM tags, and road segment lookups.

use crate::geom::{self, Grid};
use crate::osm::Tags;
use macroquad::math::Vec2;
use super::style::parse_num;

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

pub struct RoadSeg {
    pub a: Vec2,
    pub b: Vec2,
    pub kind: RoadKind,
    pub name: Option<u32>,
}

/// (half width, colour, y, kind)
///
/// Every class has a height of its own, so that where roads meet the higher class lies on top
/// rather than z-fighting: major 0.40 (markings 0.44), minor 0.35 (markings 0.39, under major
/// asphalt), living 0.34, kerb 0.33, service 0.32, pavement 0.31, plazas (`area_style`)
/// 0.30-0.31 over the pedestrian ways across them at 0.29, track 0.28, cycle 0.26, foot 0.24.
pub fn road_style(tags: &Tags) -> Option<(f32, [u8; 3], f32, RoadKind)> {
    let hw = tags.get("highway")?.as_str();
    if matches!(tags.get("area").map(|s| s.as_str()), Some("yes")) {
        return None;
    }
    let lanes = tags.get("lanes").and_then(|l| parse_num(l));
    let asphalt = [50, 48, 60];
    let (w, col, y, kind) = match hw {
        "motorway" | "trunk" => (14.0, asphalt, 0.40, RoadKind::Major),
        "primary" => (11.0, asphalt, 0.40, RoadKind::Major),
        "secondary" => (9.5, asphalt, 0.40, RoadKind::Major),
        "tertiary" => (8.0, asphalt, 0.40, RoadKind::Major),
        "motorway_link" | "trunk_link" | "primary_link" | "secondary_link" | "tertiary_link" => (6.0, asphalt, 0.40, RoadKind::Major),
        "residential" | "unclassified" | "road" => (6.5, [58, 56, 68], 0.35, RoadKind::Minor),
        "living_street" => (5.0, [96, 84, 102], 0.34, RoadKind::Living),
        "service" => (4.2, [70, 66, 80], 0.32, RoadKind::Service),
        "track" => (3.2, [138, 112, 96], 0.28, RoadKind::Track),
        "pedestrian" => (6.0, [178, 150, 170], 0.29, RoadKind::Pedestrian),
        "footway" | "path" | "steps" | "bridleway" | "corridor" => (2.2, [184, 160, 168], 0.24, RoadKind::Foot),
        "cycleway" => (2.4, [176, 70, 126], 0.26, RoadKind::Cycle),
        _ => return None,
    };
    let w = match (kind, lanes) {
        (RoadKind::Major, Some(l)) => (l * 3.3 + 1.0).max(w * 0.7),
        _ => w,
    };
    Some((w * 0.5, col, y, kind))
}

/// Railways that are drawn: (gauge, whether it has rails); None in tunnels.
pub fn rail_style(tags: &Tags) -> Option<(f32, bool)> {
    let style = match tags.get("railway")?.as_str() {
        "rail" | "light_rail" => (1.435, true),
        "narrow_gauge" => (1.0, true),
        "disused" | "abandoned" => (1.435, false),
        _ => return None,
    };
    (!tags.contains_key("tunnel")).then_some(style)
}

/// Half width of a drawn waterway; None in tunnels and culverts.
pub fn waterway_half_width(tags: &Tags) -> Option<f32> {
    let hw = match tags.get("waterway")?.as_str() {
        "river" => 6.0,
        "canal" => 3.0,
        "stream" => 1.6,
        "ditch" | "drain" => 0.8,
        _ => return None,
    };
    (!tags.contains_key("tunnel") && !tags.contains_key("culvert")).then_some(hw)
}

/// Is this a road in a tunnel that is left out of the world (only streets are drawn in tunnels)?
pub fn hidden_tunnel(tags: &Tags, kind: RoadKind) -> bool {
    matches!(tags.get("tunnel").map(|s| s.as_str()), Some("yes" | "building_passage")) && kind != RoadKind::Major && kind != RoadKind::Minor
}

/// Is the road one-way (or a roundabout)?
pub(super) fn oneway(t: &Tags) -> bool {
    matches!(t.get("oneway").map(|s| s.as_str()), Some("yes" | "-1" | "true" | "1")) || t.get("junction").is_some_and(|j| j == "roundabout")
}

/// The road segments and a grid of them, for finding the roads near a point.
#[derive(Clone, Copy)]
pub struct Roads<'a> {
    pub segs: &'a [RoadSeg],
    pub grid: &'a Grid,
}

impl Roads<'_> {
    /// Does a segment of a kind accepted by `kind` pass within `r` of `p`?
    pub fn any_near(&self, p: Vec2, r: f32, kind: impl Fn(RoadKind) -> bool) -> bool {
        let mut hit = false;
        self.grid.query(p - Vec2::splat(r), p + Vec2::splat(r), |i| {
            let s = &self.segs[i as usize];
            if hit || !kind(s.kind) {
                return;
            }
            let (q, _) = geom::closest_point_on_segment(p, s.a, s.b);
            hit = q.distance_squared(p) < r * r;
        });
        hit
    }

    /// The nearest segment of a kind accepted by `kind` within `r` of `p`: (closest point, unit
    /// direction, kind).
    pub fn nearest(&self, p: Vec2, r: f32, kind: impl Fn(RoadKind) -> bool) -> Option<(Vec2, Vec2, RoadKind)> {
        let mut best: Option<(f32, Vec2, Vec2, RoadKind)> = None;
        self.grid.query(p - Vec2::splat(r), p + Vec2::splat(r), |i| {
            let s = &self.segs[i as usize];
            if !kind(s.kind) {
                return;
            }
            let (q, _) = geom::closest_point_on_segment(p, s.a, s.b);
            let d = q.distance(p);
            if d < r && best.is_none_or(|b| d < b.0) {
                best = Some((d, q, (s.b - s.a).normalize_or_zero(), s.kind));
            }
        });
        best.map(|(_, q, d, k)| (q, d, k))
    }

    /// The unit normal of the nearest road or path within `r` of `p`, pointing towards `p`.
    pub fn facing(&self, p: Vec2, r: f32) -> Option<Vec2> {
        let mut best: Option<(f32, Vec2)> = None;
        self.grid.query(p - Vec2::splat(r), p + Vec2::splat(r), |i| {
            let s = &self.segs[i as usize];
            let (q, _) = geom::closest_point_on_segment(p, s.a, s.b);
            let d = q.distance(p);
            if d > 0.3 && best.is_none_or(|b| d < b.0) {
                best = Some((d, (q - p) / d));
            }
        });
        best.map(|b| b.1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::osm::Tags;

    fn tags(kv: &[(&str, &str)]) -> Tags {
        kv.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect()
    }

    #[test]
    fn classification() {
        let (_, _, _, kind) = road_style(&tags(&[("highway", "primary")])).unwrap();
        assert_eq!(kind, RoadKind::Major);
        assert!(road_style(&tags(&[("highway", "pedestrian"), ("area", "yes")])).is_none());
        assert!(hidden_tunnel(&tags(&[("tunnel", "yes")]), RoadKind::Foot));
        assert!(!hidden_tunnel(&tags(&[("tunnel", "yes")]), RoadKind::Major));
        assert_eq!(rail_style(&tags(&[("railway", "rail")])), Some((1.435, true)));
        assert_eq!(rail_style(&tags(&[("railway", "rail"), ("tunnel", "yes")])), None);
        assert_eq!(waterway_half_width(&tags(&[("waterway", "river")])), Some(6.0));
        assert_eq!(waterway_half_width(&tags(&[("waterway", "stream"), ("culvert", "yes")])), None);
        assert!(oneway(&tags(&[("junction", "roundabout")])));
        assert!(!oneway(&tags(&[("oneway", "no")])));
    }

    #[test]
    fn lookups() {
        let seg = |a: (f32, f32), b: (f32, f32), kind| RoadSeg { a: Vec2::from(a), b: Vec2::from(b), kind, name: None };
        let segs = [seg((0.0, 0.0), (100.0, 0.0), RoadKind::Foot), seg((0.0, 20.0), (100.0, 20.0), RoadKind::Major)];
        let mut grid = Grid::new(40.0);
        for (i, s) in segs.iter().enumerate() {
            grid.insert_segment(s.a, s.b, i as u32);
        }
        let roads = Roads { segs: &segs, grid: &grid };
        let p = Vec2::new(50.0, 5.0);
        assert!(roads.any_near(p, 6.0, |_| true));
        assert!(!roads.any_near(p, 6.0, RoadKind::wide));
        assert!(roads.any_near(p, 16.0, RoadKind::wide));
        let (q, dir, kind) = roads.nearest(p, 30.0, RoadKind::drivable).unwrap();
        assert_eq!((q, dir, kind), (Vec2::new(50.0, 20.0), Vec2::X, RoadKind::Major));
        assert_eq!(roads.facing(p, 30.0), Some(Vec2::new(0.0, -1.0)));
        assert!(roads.nearest(p, 10.0, RoadKind::drivable).is_none());
    }
}
