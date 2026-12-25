//! Passing loops added to the map: a second track beside the single one for a train to wait on
//! while another passes. The real lines have too few for the trains the game runs.

use crate::geometry::{closest_point_on_segment, offset_polyline, smoothstep};
use crate::osm::{self, tag, MapData, Way};
use crate::world::polyline::polyline_length;
use macroquad::math::Vec2;

/// Where the loops are: the latitude and longitude of a point beside the middle of each, on the
/// side of the main track it lies. (Picked where the line is clear of roads, water and buildings.)
const LOOPS: [(f64, f64); 23] = [
    // line 202, from Słupsk to Szczecin
    (54.41321, 16.83771),
    (54.39373, 16.73735),
    (54.35445, 16.60442),
    (54.32537, 16.42587),
    (54.28113, 16.33845),
    (54.22289, 16.21232),
    (54.16920, 16.16276),
    (53.90342, 15.98918),
    (53.83960, 15.89437),
    // line 402, from Koszalin through Kołobrzeg to Trzebiatów
    (54.18947, 16.12982),
    (54.21024, 15.97415),
    (54.20620, 15.87481),
    (54.18566, 15.62723),
    (54.15559, 15.52938),
    (54.13509, 15.46398),
    (54.11630, 15.41204),
    // line 427, short of Mielno
    (54.22603, 16.07310),
    // line 404, from Kołobrzeg to Szczecinek
    (54.16555, 15.62282),
    (54.02955, 15.92373),
    (53.95780, 16.07285),
    (53.92980, 16.16908),
    (53.90271, 16.27973),
    // line 418, from Darłowo
    (54.38417, 16.54509),
];
/// A loop's length from switch to switch, and the length its track takes at each end to get from
/// the main track to this far beside it, m.
const LOOP_LENGTH: f32 = 850.0;
const TURNOUT_LENGTH: f32 = 160.0;
const LOOP_OFFSET: f32 = 4.5;
/// The turnouts are drawn in pieces this long, m.
const TURNOUT_STEP: f32 = 16.0;
/// The main track is looked for this far round the point given for the loop, m.
const MAIN_TRACK_REACH: f32 = 30.0;
/// The ids of the nodes made up for the loops start here, far above those of the map.
const FIRST_NODE_ID: u64 = 1 << 60;

/// Adds the loops that are on the map to its ways.
pub fn add(data: &mut MapData) {
    let mut next_node = FIRST_NODE_ID;
    for (latitude, longitude) in LOOPS {
        add_loop(data, osm::project(latitude, longitude), &mut next_node);
    }
}

/// The distance along `points` of the point of it nearest to `target`, and how far that is.
fn distance_along(points: &[Vec2], target: Vec2) -> (f32, f32) {
    let mut walked = 0.0;
    let mut nearest = (0.0, f32::INFINITY);
    for ends in points.windows(2) {
        let (closest, _) = closest_point_on_segment(target, ends[0], ends[1]);
        let off = closest.distance(target);
        if off < nearest.1 {
            nearest = (walked + ends[0].distance(closest), off);
        }
        walked += ends[0].distance(ends[1]);
    }
    nearest
}

/// Puts a node into `way` at `distance` along it, unless one is there. Returns its index.
fn split_at(way: &mut Way, distance: f32, next_node: &mut u64) -> usize {
    /// a node this near will do, m
    const NEAR: f32 = 0.5;
    let mut walked = 0.0;
    for index in 0..way.points.len() - 1 {
        let (start, end) = (way.points[index], way.points[index + 1]);
        let length = start.distance(end);
        if distance <= walked + NEAR {
            return index;
        }
        if distance < walked + length - NEAR {
            way.points.insert(index + 1, start + (end - start) * ((distance - walked) / length));
            way.nodes.insert(index + 1, *next_node);
            *next_node += 1;
            return index + 1;
        }
        walked += length;
    }
    way.points.len() - 1
}

/// Lays a loop whose middle is beside `beside`, along the main track nearest to it, if one is
/// there and long enough.
fn add_loop(data: &mut MapData, beside: Vec2, next_node: &mut u64) {
    let is_main_track = |way: &Way| tag(&way.tags, "railway") == "rail" && !["service", "bridge", "tunnel"].iter().any(|key| way.tags.contains_key(*key));
    let nearest = data.ways.iter().enumerate().filter(|(_, way)| way.points.len() > 1 && is_main_track(way)).map(|(index, way)| (index, distance_along(&way.points, beside))).min_by(|(_, (_, off_a)), (_, (_, off_b))| off_a.total_cmp(off_b));
    let Some((index, (middle, off))) = nearest else { return };
    let way = &mut data.ways[index];
    let from = middle - LOOP_LENGTH * 0.5;
    if off > MAIN_TRACK_REACH || from < 0.0 || from + LOOP_LENGTH > polyline_length(&way.points) {
        return;
    }
    let first = split_at(way, from, next_node);
    // (nodes along the turnouts, for the loop's track to curve away)
    let steps = (TURNOUT_LENGTH / TURNOUT_STEP) as usize;
    for step in 1..=steps {
        split_at(way, from + step as f32 * TURNOUT_STEP, next_node);
        split_at(way, from + LOOP_LENGTH - step as f32 * TURNOUT_STEP, next_node);
    }
    let last = split_at(way, from + LOOP_LENGTH, next_node);
    let main = &way.points[first..=last];
    let side = {
        let along = main.iter().position(|point| point.distance(beside) < LOOP_LENGTH * 0.5).unwrap_or(0);
        let nearest_segment = (along..main.len() - 1).min_by(|&segment_a, &segment_b| {
            let off = |segment: usize| closest_point_on_segment(beside, main[segment], main[segment + 1]).0.distance(beside);
            off(segment_a).total_cmp(&off(segment_b))
        });
        let segment = nearest_segment.unwrap_or(0);
        (main[segment + 1] - main[segment]).perp_dot(beside - main[segment]).signum()
    };
    let aside = offset_polyline(main, side * LOOP_OFFSET);
    let mut walked = 0.0;
    let mut points = Vec::with_capacity(main.len());
    for (position, (&point, &beside_it)) in main.iter().zip(&aside).enumerate() {
        if position > 0 {
            walked += point.distance(main[position - 1]);
        }
        let away = smoothstep(0.0, TURNOUT_LENGTH, walked.min(LOOP_LENGTH - walked));
        points.push(point.lerp(beside_it, away));
    }
    let mut nodes = Vec::with_capacity(points.len());
    for position in 0..points.len() {
        // (the ends are the main track's nodes, where the switches are)
        if position == 0 || position + 1 == points.len() {
            nodes.push(way.nodes[first + position]);
        } else {
            nodes.push(*next_node);
            *next_node += 1;
        }
    }
    let tags = way.tags.clone();
    data.ways.push(Way { nodes, points, tags });
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A straight main track 2 km long to the east, and a loop on its south side.
    #[test]
    fn a_loop_leaves_the_main_track_and_joins_it_again() {
        let tags = [("railway".to_string(), "rail".to_string())].into_iter().collect();
        let mut data = MapData { ways: vec![Way { nodes: vec![1, 2, 3], points: vec![Vec2::ZERO, Vec2::new(900.0, 0.0), Vec2::new(2000.0, 0.0)], tags }], areas: Vec::new(), points: Vec::new(), borders: Vec::new() };
        let mut next_node = FIRST_NODE_ID;
        add_loop(&mut data, Vec2::new(1000.0, 10.0), &mut next_node);
        let [main, added] = &data.ways[..] else { panic!("{} ways", data.ways.len()) };
        assert_eq!(main.nodes.len(), main.points.len());
        assert!(main.points.windows(2).all(|ends| ends[0].x < ends[1].x), "the main track stays in order");
        for end in [0, added.nodes.len() - 1] {
            let shared = main.nodes.iter().position(|node| *node == added.nodes[end]).expect("the ends are switches");
            assert_eq!(main.points[shared], added.points[end]);
        }
        assert!((polyline_length(&added.points) - LOOP_LENGTH).abs() < 1.0);
        let (_, off) = distance_along(&added.points, Vec2::new(1000.0, LOOP_OFFSET));
        assert!(off < 0.01, "it runs south of the main track: {off}");
        // too near the end of the line
        add_loop(&mut data, Vec2::new(100.0, 10.0), &mut next_node);
        assert_eq!(data.ways.len(), 2);
    }
}
