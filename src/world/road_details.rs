//! Small things on the carriageway: zebra crossings where the map has a footway crossing a road,
//! and manhole covers in the streets of the towns.

use super::chunks::Chunks;
use super::elevation::Profile;
use super::lines::{junction_cuts, LinesContext};
use super::polyline::{perp, polyline_length, position_at, PolylinePosition};
use super::ribbons::{disc, painted_stripe, Stripe};
use crate::geometry;
use crate::osm::{tag, MapData};
use crate::render::{GroundCover, MATERIAL_TINT};
use macroquad::math::Vec2;
use std::collections::HashSet;

/// The nodes of the ways mapped as marked crossings of a road (some of them are nodes of the road).
pub(super) fn crossing_nodes(data: &MapData) -> HashSet<u64> {
    data.ways
        .iter()
        .filter(|way| {
            let crosses = ["footway", "cycleway", "path"].iter().any(|key| tag(&way.tags, key) == "crossing");
            crosses && tag(&way.tags, "crossing") != "unmarked" && tag(&way.tags, "crossing:markings") != "no"
        })
        .flat_map(|way| way.nodes.iter().copied())
        .filter(|&node| node != 0)
        .collect()
}

/// A zebra crossing: its stripes are this long (along the road), this wide and as far apart, and
/// end this far from the kerb (all m).
const ZEBRA_LENGTH: f32 = 4.0;
const ZEBRA_STRIPE: f32 = 0.5;
const ZEBRA_KERB_GAP: f32 = 0.3;
const ZEBRA_COLOR: [u8; 3] = [226, 222, 230];
/// Crossings nearer than this to each other (on a crossroads mapped in detail) or to the road's
/// ends are left out, m.
const ZEBRA_MIN_SPACING: f32 = 6.0;

/// Draws the zebra crossings of road `way_index`, `lift` above its profile, and returns where they
/// are: from, to along the middle of the road.
pub(super) fn zebra_crossings(chunks: &mut Chunks, context: &LinesContext, way_index: usize, profile: &Profile, half_width: f32, lift: f32) -> Vec<(Vec2, Vec2)> {
    let way = &context.data.ways[way_index];
    let points = &way.points;
    let total = polyline_length(points);
    let mut crossings = Vec::new();
    let mut distance = 0.0;
    let mut last = 0.0;
    for (index, node) in way.nodes.iter().enumerate().take(points.len()) {
        if index > 0 {
            distance += points[index - 1].distance(points[index]);
        }
        if !context.crossings.contains(node) || distance - last < ZEBRA_MIN_SPACING || total - distance < ZEBRA_LENGTH * 0.5 {
            continue;
        }
        last = distance;
        let (start, end) = (distance - ZEBRA_LENGTH * 0.5, distance + ZEBRA_LENGTH * 0.5);
        crossings.push((position_at(points, start).point, position_at(points, end).point));
        if !chunks.keeps(points[index]) {
            continue;
        }
        let mesh = chunks.absolute(points[index]);
        // as many stripes as fit, about the middle of the road
        let count = ((half_width - ZEBRA_KERB_GAP) / ZEBRA_STRIPE).floor().max(1.0) as i32;
        for stripe in 0..count {
            let offset = (2 * stripe - (count - 1)) as f32 * ZEBRA_STRIPE;
            let paint = Stripe { offset, half_width: ZEBRA_STRIPE * 0.5, lift, color: ZEBRA_COLOR, material: MATERIAL_TINT, uv: GroundCover::RoadPaint.uv(0.0, 0.0) };
            painted_stripe(mesh, points, profile, &paint, start, end);
        }
    }
    crossings
}

/// Manhole covers: one about every this far along a street (m), somewhere in the middle part of
/// each stretch, this share of the half width off its middle; this big and dark.
const MANHOLE_SPACING: f32 = 42.0;
const MANHOLE_WANDER: f32 = 0.6;
const MANHOLE_OFF_MIDDLE: f32 = 0.45;
const MANHOLE_RADIUS: f32 = 0.33;
const MANHOLE_COLOR: [u8; 3] = [74, 70, 78];

/// Manhole covers in road `way_index`, `lift` above its profile, but none at its junctions.
pub(super) fn manholes(chunks: &mut Chunks, context: &LinesContext, way_index: usize, profile: &Profile, half_width: f32, lift: f32) {
    if !chunks.keeps_meshes() {
        return;
    }
    let points = &context.data.ways[way_index].points;
    let count = (polyline_length(points) / MANHOLE_SPACING) as usize;
    if count == 0 {
        return;
    }
    let cuts = junction_cuts(context.data, context.junctions, way_index, 0);
    for index in 0..count {
        let (place_seed, side_seed) = (geometry::hash01(points[0].x, points[0].y, 50 + index as u32), geometry::hash01(points[0].y, points[0].x, 50 + index as u32));
        let distance = (index as f32 + 0.5 + (place_seed - 0.5) * MANHOLE_WANDER) * MANHOLE_SPACING;
        let PolylinePosition { point, direction, segment, fraction } = position_at(points, distance);
        let side = if side_seed < 0.5 { -1.0 } else { 1.0 };
        let centre = point + perp(direction) * (side * half_width * MANHOLE_OFF_MIDDLE);
        // (on a bridge there is nothing under the road)
        if profile.ground_offsets(segment).is_none() || !chunks.keeps(centre) || cuts.hits(centre) {
            continue;
        }
        disc(chunks.absolute(centre), centre, MANHOLE_RADIUS, |rim| profile.height_at(points, segment, fraction, rim) + lift, MANHOLE_COLOR, MATERIAL_TINT, GroundCover::Manhole.uv(0.0, 0.0));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::osm::Way;

    #[test]
    fn unmarked_crossings_have_no_zebra() {
        let way = |nodes: &[u64], tags: &[(&str, &str)]| Way {
            nodes: nodes.to_vec(),
            points: vec![Vec2::ZERO; nodes.len()],
            tags: tags.iter().map(|(key, value)| (key.to_string(), value.to_string())).collect(),
        };
        let data = MapData {
            ways: vec![
                way(&[1, 2, 0], &[("highway", "footway"), ("footway", "crossing")]),
                way(&[3, 4], &[("highway", "footway"), ("footway", "crossing"), ("crossing", "unmarked")]),
                way(&[5, 6], &[("highway", "footway"), ("footway", "sidewalk")]),
            ],
            points: Vec::new(),
            areas: Vec::new(),
            borders: Vec::new(),
        };
        assert_eq!(crossing_nodes(&data), HashSet::from([1, 2]));
    }
}
