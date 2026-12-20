//! The network of ways people walk on: footpaths, pedestrian streets, living streets, service
//! roads and the pavements beside the streets in town. A pavement is no line of its own on the
//! map, so a way has a band on either side of its centre line that is walked on.

use super::elevation::Elevation;
use super::lines::{has_pavement, Density, PAVEMENT_LIFT, PAVEMENT_WIDTH};
use super::network::{Link, Network, NetworkBuilder};
use super::railway::underpass::UNDERPASS_TAG;
use super::roads::{hidden_tunnel, road_style, RoadKind, RoadStyle};
use crate::osm::{MapData, Tags};
use crate::scenery::mielno;
use macroquad::math::Vec2;

/// A stretch of a way that can be walked, in one direction (the other is a `Walkway` too).
#[derive(Clone, Copy, Debug)]
pub struct Walkway {
    pub to: u32,
    /// people walk between these distances from the centre line, on either side of it, m
    pub inner: f32,
    pub outer: f32,
    /// height of its surface above the ground, m
    pub lift: f32,
    /// how many people walk along it at the busiest time, per metre (both directions together)
    pub crowd: f32,
}

impl Link for Walkway {
    fn to(&self) -> u32 {
        self.to
    }
}

pub type Walkways = Network<Walkway>;

/// People keep this far inside the edges of what they walk on, m...
const EDGE_MARGIN: f32 = 0.35;
/// ...and of pavements this far from the kerb, clear of the street lamps.
const KERB_MARGIN: f32 = 1.15;

// How many people walk along a way at the busiest time, per metre: in town, then in the country.
const PEDESTRIAN_STREET_CROWD: (f32, f32) = (0.09, 0.03);
const FOOTPATH_CROWD: (f32, f32) = (0.02, 0.0015);
const LIVING_STREET_CROWD: (f32, f32) = (0.012, 0.003);
const SERVICE_ROAD_CROWD: (f32, f32) = (0.004, 0.0);
const TRACK_CROWD: (f32, f32) = (0.002, 0.0004);
const MAJOR_PAVEMENT_CROWD: f32 = 0.032;
const MINOR_PAVEMENT_CROWD: f32 = 0.016;
/// Mielno, the resort, is this many times as busy.
const RESORT_CROWD: f32 = 2.5;

/// Is the way inside something, where the world outdoors has nothing to walk on?
fn covered(tags: &Tags, kind: RoadKind) -> bool {
    hidden_tunnel(tags, kind)
        || ["tunnel", "indoor", UNDERPASS_TAG].iter().any(|key| tags.get(*key).is_some_and(|value| value != "no"))
        || tags.get("highway").is_some_and(|highway| highway == "corridor")
}

/// How a way of this style is walked (leading nowhere yet), in town or not; None if it is not.
fn walkway(style: RoadStyle, urban: bool) -> Option<Walkway> {
    let RoadStyle { half_width, lift, kind, .. } = style;
    let in_place = |(town, country): (f32, f32)| if urban { town } else { country };
    let crowd = match kind {
        RoadKind::Major if urban => MAJOR_PAVEMENT_CROWD,
        RoadKind::Minor if urban => MINOR_PAVEMENT_CROWD,
        // (no pavements in the country, and the cycleways are for the bicycles)
        RoadKind::Major | RoadKind::Minor | RoadKind::Cycle => return None,
        RoadKind::Pedestrian => in_place(PEDESTRIAN_STREET_CROWD),
        RoadKind::Foot => in_place(FOOTPATH_CROWD),
        RoadKind::Living => in_place(LIVING_STREET_CROWD),
        RoadKind::Service => in_place(SERVICE_ROAD_CROWD),
        RoadKind::Track => in_place(TRACK_CROWD),
    };
    let (inner, outer, lift) = match kind {
        RoadKind::Major | RoadKind::Minor => (half_width + KERB_MARGIN, half_width + PAVEMENT_WIDTH - EDGE_MARGIN, PAVEMENT_LIFT),
        // cars drive in the middle
        RoadKind::Living | RoadKind::Service => (half_width * 0.5, half_width - EDGE_MARGIN, lift),
        _ => (0.0, half_width - EDGE_MARGIN, lift),
    };
    Some(Walkway { to: 0, inner, outer, lift, crowd })
}

impl Walkways {
    /// The walkways of the whole map, but for those inside buildings.
    pub(super) fn build(data: &MapData, elevation: &Elevation, density: &Density, in_building: impl Fn(Vec2) -> bool) -> Walkways {
        let mut builder = NetworkBuilder::new(elevation);
        for way in &data.ways {
            let Some(style) = road_style(&way.tags) else { continue };
            if covered(&way.tags, style.kind) || way.nodes.len() != way.points.len() || way.points.len() < 2 {
                continue;
            }
            // (judged as a whole, as the pavements are drawn)
            let middle = way.points[way.points.len() / 2];
            let urban = if matches!(style.kind, RoadKind::Major | RoadKind::Minor) { has_pavement(style.kind, density, middle) } else { density.urban(middle) };
            let Some(mut walkway) = walkway(style, urban) else { continue };
            if mielno::in_resort(middle) {
                walkway.crowd *= RESORT_CROWD;
            }
            let way_nodes = builder.nodes_of(way);
            for (pair, points) in way_nodes.windows(2).zip(way.points.windows(2)) {
                let (start, end) = (pair[0], pair[1]);
                if start == end || in_building((points[0] + points[1]) * 0.5) {
                    continue;
                }
                builder.link(start, Walkway { to: end, ..walkway });
                builder.link(end, Walkway { to: start, ..walkway });
            }
        }
        builder.finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tags(pairs: &[(&str, &str)]) -> Tags {
        pairs.iter().map(|(key, value)| (key.to_string(), value.to_string())).collect()
    }

    #[test]
    fn people_walk_beside_the_streets_in_town_and_along_the_paths() {
        let walked = |highway: &str, urban: bool| {
            let style = road_style(&tags(&[("highway", highway)])).unwrap();
            walkway(style, urban).map(|walkway| (walkway, style))
        };
        let (pavement, street) = walked("residential", true).unwrap();
        assert!(pavement.inner > street.half_width && pavement.outer < street.half_width + PAVEMENT_WIDTH);
        assert!(walked("residential", false).is_none() && walked("primary", false).is_none());
        for highway in ["footway", "pedestrian", "living_street", "service", "track", "primary"] {
            let (walkway, _) = walked(highway, true).unwrap();
            assert!(walkway.inner < walkway.outer, "{highway}");
        }
        // a pedestrian street is busier than a path, and a path in town than one in the woods
        let crowd = |highway: &str, urban: bool| walked(highway, urban).unwrap().0.crowd;
        assert!(crowd("pedestrian", true) > crowd("footway", true) && crowd("footway", true) > crowd("footway", false));
    }

    #[test]
    fn nobody_walks_inside() {
        assert!(covered(&tags(&[("highway", "footway"), ("tunnel", "building_passage")]), RoadKind::Foot));
        assert!(covered(&tags(&[("highway", "corridor")]), RoadKind::Foot));
        assert!(covered(&tags(&[("highway", "footway"), ("indoor", "yes")]), RoadKind::Foot));
        assert!(!covered(&tags(&[("highway", "footway"), ("tunnel", "no")]), RoadKind::Foot));
    }
}
