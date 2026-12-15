//! The names of the lakes and rivers for the 2D map: for a lake, the stretches of open water its
//! name can be written along and how much room there is round them along the way; for a river,
//! its course, joined from the ways that carry its name.

use super::map2d::join_chains;
use super::roads::waterway_half_width;
use crate::geometry::{self, closest_point_on_segment, min_area_rectangle, open_ring, IndexedPolygon};
use crate::osm::{tag, MapData};
use macroquad::math::Vec2;
use std::collections::HashMap;

/// A lake's room for its name is measured at the middles of this many equal parts of its
/// stretch.
const CLEARANCE_SAMPLES: usize = 24;

/// A named lake, pond or reservoir.
pub struct LakeName {
    pub name: String,
    /// the stretches its name can be written along, in order of preference: east-west, then
    /// along the lake if it is long
    pub stretches: Vec<Stretch>,
    /// the lake's area, m² (the larger lakes are named first)
    pub area: f32,
}

/// A stretch of open water a lake's name can be written along: on the line through the point
/// furthest from the shore, from shore to shore.
pub struct Stretch {
    pub start: Vec2,
    /// unit direction, never pointing west, so that the name reads left to right
    pub axis: Vec2,
    /// m
    pub length: f32,
    /// the distance to the shore at the middles of `CLEARANCE_SAMPLES` equal parts of the
    /// stretch, from its start, m
    clearance: [f32; CLEARANCE_SAMPLES],
}

impl Stretch {
    /// The stretch through `point` along `axis`, from shore to shore; None if the line does not
    /// cross the shore both ways.
    fn through(point: Vec2, axis: Vec2, shore: &[&[Vec2]]) -> Option<Stretch> {
        let (behind, ahead) = shore_crossings(point, axis, shore)?;
        let start = point + axis * behind;
        let length = ahead - behind;
        let clearance = std::array::from_fn(|index| distance_to_shore(start + axis * ((index as f32 + 0.5) / CLEARANCE_SAMPLES as f32 * length), shore));
        Some(Stretch { start, axis, length, clearance })
    }

    /// Where along the stretch (m from its start) the middle of a name `name_length` m long goes,
    /// keeping `half_height` m from the shore above and below it all along: where the shore is
    /// furthest from it, and of such places the nearest to the middle of the stretch. None if it
    /// fits nowhere.
    pub fn fit(&self, name_length: f32, half_height: f32) -> Option<f32> {
        let part = self.length / CLEARANCE_SAMPLES as f32;
        let mut best: Option<(f32, f32)> = None;
        for index in 0..CLEARANCE_SAMPLES {
            let middle = (index as f32 + 0.5) * part;
            let (from, to) = (middle - name_length * 0.5, middle + name_length * 0.5);
            if from < 0.0 || to > self.length {
                continue;
            }
            // the parts the name reaches into
            let (first, last) = ((from / part) as usize, ((to / part) as usize).min(CLEARANCE_SAMPLES - 1));
            let room = self.clearance[first..=last].iter().copied().fold(f32::MAX, f32::min);
            if room < half_height {
                continue;
            }
            let better = best.is_none_or(|(best_middle, best_room)| {
                room > best_room || (room == best_room && (middle - self.length * 0.5).abs() < (best_middle - self.length * 0.5).abs())
            });
            if better {
                best = Some((middle, room));
            }
        }
        best.map(|(middle, _)| middle)
    }
}

/// A named river, stream or canal: one stretch of it that the data joins up.
pub struct RiverName {
    pub name: String,
    pub points: Vec<Vec2>,
    /// the distance along the course to each point, m
    pub distances: Vec<f32>,
    /// the corners of the box round it
    pub low: Vec2,
    pub high: Vec2,
    /// a river rather than a stream (named sooner and in larger letters)
    pub major: bool,
    /// half the width of its widest part, m
    pub half_width: f32,
}

impl RiverName {
    /// Its length, m.
    pub fn length(&self) -> f32 {
        *self.distances.last().unwrap_or(&0.0)
    }

    /// The point at `distance` along it (clamped to its ends).
    pub fn point_at(&self, distance: f32) -> Vec2 {
        let distance = distance.clamp(0.0, self.length());
        let segment = self.distances.partition_point(|&along| along <= distance).clamp(1, self.points.len() - 1) - 1;
        let length = self.distances[segment + 1] - self.distances[segment];
        let fraction = if length > 0.0 { (distance - self.distances[segment]) / length } else { 0.0 };
        self.points[segment].lerp(self.points[segment + 1], fraction)
    }
}

#[derive(Default)]
pub struct WaterNames {
    /// the largest first
    pub lakes: Vec<LakeName>,
    /// rivers before streams, the longest first
    pub rivers: Vec<RiverName>,
}

/// `water=*` kinds whose names are not shown: man-made basins and the water of rivers (rivers
/// are named along their lines).
const UNNAMED_WATER: [&str; 6] = ["wastewater", "basin", "river", "canal", "stream", "ditch"];
/// A lake is written along its long axis when that is this many times its width; else across.
const ELONGATED: f32 = 1.6;
/// The most inland point is searched for on a grid of this many points a side over the lake,
/// then on finer grids round the best point so far, this many times.
const INLAND_GRID: usize = 16;
const INLAND_REFINEMENTS: usize = 3;
/// Streams and rivers shorter than this are not named, m.
const MIN_RIVER_LENGTH: f32 = 400.0;

/// The named lakes and rivers of the data.
pub fn find(data: &MapData) -> WaterNames {
    let mut lakes: Vec<LakeName> = data
        .areas
        .iter()
        .filter(|area| tag(&area.tags, "natural") == "water" && !UNNAMED_WATER.contains(&tag(&area.tags, "water")))
        .filter_map(|area| lake_name(area.tags.get("name")?, &area.outer, &area.holes))
        .collect();
    lakes.sort_by(|first, second| second.area.total_cmp(&first.area).then(first.name.cmp(&second.name)));

    let mut courses: HashMap<&str, Course> = HashMap::new();
    for way in &data.ways {
        let (Some(name), kind) = (way.tags.get("name"), tag(&way.tags, "waterway")) else { continue };
        let Some(half_width) = waterway_half_width(&way.tags).filter(|_| matches!(kind, "river" | "canal" | "stream")) else { continue };
        let course = courses.entry(name).or_default();
        course.major |= kind == "river";
        course.half_width = course.half_width.max(half_width);
        course.parts.push(way.points.clone());
    }
    let mut courses: Vec<(&str, Course)> = courses.into_iter().collect();
    courses.sort_unstable_by_key(|(name, _)| *name);
    let mut rivers: Vec<RiverName> = courses
        .into_iter()
        .flat_map(|(name, Course { major, half_width, parts })| join_chains(parts).into_iter().map(move |points| river_name(name, points, major, half_width)))
        .filter(|river| river.length() >= MIN_RIVER_LENGTH)
        .collect();
    rivers.sort_by(|first, second| second.major.cmp(&first.major).then(second.length().total_cmp(&first.length())).then(first.name.cmp(&second.name)));
    WaterNames { lakes, rivers }
}

/// The ways of the waterways of one name.
#[derive(Default)]
struct Course {
    /// whether any of them is a river
    major: bool,
    /// half the width of the widest, m
    half_width: f32,
    parts: Vec<Vec<Vec2>>,
}

fn river_name(name: &str, points: Vec<Vec2>, major: bool, half_width: f32) -> RiverName {
    let mut distances = Vec::with_capacity(points.len());
    let mut along = 0.0;
    for (index, point) in points.iter().enumerate() {
        if index > 0 {
            along += points[index - 1].distance(*point);
        }
        distances.push(along);
    }
    let (low, high) = geometry::bounds(&points);
    RiverName { name: name.to_string(), points, distances, low, high, major, half_width }
}

/// Where the name of the lake with this shore (and islands) goes; None for a lake too small or
/// too odd to name.
fn lake_name(name: &str, outer: &[Vec2], holes: &[Vec<Vec2>]) -> Option<LakeName> {
    /// Lakes smaller than this are not named, m².
    const MIN_AREA: f32 = 2000.0;
    let area = geometry::signed_area(outer).abs() - holes.iter().map(|hole| geometry::signed_area(hole).abs()).sum::<f32>();
    if area < MIN_AREA || outer.len() < 4 {
        return None;
    }
    let shore: Vec<&[Vec2]> = std::iter::once(outer).chain(holes.iter().map(|hole| hole.as_slice())).collect();
    let rings: Vec<IndexedPolygon> = shore.iter().map(|ring| IndexedPolygon::new(ring)).collect();
    // in the outer ring and in none of the islands
    let in_water = |point: Vec2| rings[0].contains(point) && !rings[1..].iter().any(|island| island.contains(point));
    let inland = most_inland_point(outer, &in_water, &shore)?;

    /// A lake's long axis within this cosine of east-west is east-west.
    const EAST_WEST_COSINE: f32 = 0.99;
    let shape = min_area_rectangle(&open_ring(outer));
    let mut axes = vec![Vec2::X];
    if shape.half_length >= shape.half_width * ELONGATED && shape.long_axis.x.abs() < EAST_WEST_COSINE {
        let axis = shape.long_axis;
        axes.push(if axis.x < 0.0 || (axis.x == 0.0 && axis.y < 0.0) { -axis } else { axis });
    }
    let stretches: Vec<Stretch> = axes.into_iter().filter_map(|axis| Stretch::through(inland, axis, &shore)).collect();
    (!stretches.is_empty()).then(|| LakeName { name: name.to_string(), stretches, area })
}

/// The distance from `point` to the nearest edge of the rings, m.
fn distance_to_shore(point: Vec2, shore: &[&[Vec2]]) -> f32 {
    shore
        .iter()
        .flat_map(|ring| ring.windows(2))
        .map(|edge| closest_point_on_segment(point, edge[0], edge[1]).0.distance_squared(point))
        .fold(f32::MAX, f32::min)
        .sqrt()
}

/// The point in the water furthest from the shore, near enough: the best of a grid over the
/// lake, refined on finer grids round it. None if no point of the grid is in the water.
fn most_inland_point(outer: &[Vec2], in_water: &dyn Fn(Vec2) -> bool, shore: &[&[Vec2]]) -> Option<Vec2> {
    let (low, high) = geometry::bounds(outer);
    let mut step = (high - low) / INLAND_GRID as f32;
    let mut best: Option<(Vec2, f32)> = None;
    let search = |corner: Vec2, step: Vec2, best: &mut Option<(Vec2, f32)>| {
        for row in 0..=INLAND_GRID {
            for column in 0..=INLAND_GRID {
                let point = corner + Vec2::new(column as f32, row as f32) * step;
                if !in_water(point) {
                    continue;
                }
                let distance = distance_to_shore(point, shore);
                if best.is_none_or(|(_, best_distance)| distance > best_distance) {
                    *best = Some((point, distance));
                }
            }
        }
    };
    search(low, step, &mut best);
    for _ in 0..INLAND_REFINEMENTS {
        let (centre, _) = best?;
        // a grid two of the last steps wide round the best point
        step *= 2.0 / INLAND_GRID as f32;
        search(centre - step * (INLAND_GRID as f32 * 0.5), step, &mut best);
    }
    best.map(|(point, _)| point)
}

/// How far (m) along `axis` from `point` the line through it leaves the water: behind it (a
/// negative distance) and ahead of it. None if it does not cross the shore both ways.
fn shore_crossings(point: Vec2, axis: Vec2, shore: &[&[Vec2]]) -> Option<(f32, f32)> {
    let (mut behind, mut ahead) = (f32::MIN, f32::MAX);
    for edge in shore.iter().flat_map(|ring| ring.windows(2)) {
        let (start, end) = (edge[0] - point, edge[1] - point);
        let edge_direction = end - start;
        let denominator = axis.perp_dot(edge_direction);
        if denominator.abs() < 1e-9 {
            continue; // parallel to the axis
        }
        // the line point + axis * along meets the edge at start + edge_direction * fraction
        let fraction = start.perp_dot(axis) / denominator;
        if !(0.0..=1.0).contains(&fraction) {
            continue;
        }
        let along = start.perp_dot(edge_direction) / denominator;
        if along < 0.0 {
            behind = behind.max(along);
        } else {
            ahead = ahead.min(along);
        }
    }
    (behind > f32::MIN && ahead < f32::MAX).then_some((behind, ahead))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A closed rectangle from `low` to `high`.
    fn rectangle(low: Vec2, high: Vec2) -> Vec<Vec2> {
        vec![low, Vec2::new(high.x, low.y), high, Vec2::new(low.x, high.y), low]
    }

    #[test]
    fn a_long_lake_is_named_along_its_length() {
        let lake = lake_name("Jamno", &rectangle(Vec2::new(0.0, 0.0), Vec2::new(1000.0, 200.0)), &[]).expect("named");
        assert_eq!(lake.stretches.len(), 1, "an east-west lake has one way to be named");
        let lake = &lake.stretches[0];
        assert!(lake.axis.abs_diff_eq(Vec2::X, 1e-4), "{:?}", lake.axis);
        assert!(lake.start.abs_diff_eq(Vec2::new(0.0, 100.0), 10.0), "along the middle, from the west shore: {:?}", lake.start);
        assert!((lake.length - 1000.0).abs() < 1.0, "{}", lake.length);
        // the middle of the lake is 100 m from either shore; the ends of the stretch are close
        // to the shore at the lake's ends
        assert!((lake.clearance[CLEARANCE_SAMPLES / 2] - 100.0).abs() < 10.0, "{:?}", lake.clearance);
        assert!(lake.clearance[0] < 50.0, "{:?}", lake.clearance);
        let middle = lake.fit(400.0, 50.0).expect("fits");
        assert!((middle - 500.0).abs() <= lake.length / CLEARANCE_SAMPLES as f32, "in the middle: {middle}");
        assert_eq!(lake.fit(400.0, 150.0), None, "too tall");
        assert_eq!(lake.fit(1100.0, 50.0), None, "too long");
        let tall = lake_name("Długie", &rectangle(Vec2::new(0.0, 0.0), Vec2::new(200.0, 1000.0)), &[]).expect("named");
        let axes: Vec<Vec2> = tall.stretches.iter().map(|stretch| stretch.axis).collect();
        assert!(axes.len() == 2 && axes[0] == Vec2::X && axes[1].abs_diff_eq(Vec2::Y, 1e-4), "across, else along it, top to bottom: {axes:?}");
        assert_eq!(tall.stretches[0].fit(300.0, 20.0), None, "too wide across");
        assert!(tall.stretches[1].fit(300.0, 20.0).is_some(), "fits along");
    }

    #[test]
    fn a_lake_with_an_island_is_named_beside_it() {
        let island = rectangle(Vec2::new(350.0, 350.0), Vec2::new(650.0, 650.0));
        let lake = lake_name("Wyspowe", &rectangle(Vec2::ZERO, Vec2::splat(1000.0)), &[island]).expect("named");
        let lake = &lake.stretches[0];
        assert!(lake.axis == Vec2::X);
        let position = lake.start + lake.axis * lake.fit(200.0, 50.0).expect("fits");
        let on_island = position.cmpgt(Vec2::splat(300.0)).all() && position.cmplt(Vec2::splat(700.0)).all();
        assert!(!on_island, "{position:?}");
        assert!(lake.clearance.iter().all(|&clearance| clearance <= 360.0), "{:?}", lake.clearance);
    }

    #[test]
    fn a_name_goes_where_the_lake_is_widest() {
        // a wide bay in the west and an arm in the east, along a line 80 m from the south shore
        // and 20 m from the arm's north shore
        let outer = vec![Vec2::new(0.0, 0.0), Vec2::new(400.0, 0.0), Vec2::new(400.0, 300.0), Vec2::new(1000.0, 300.0), Vec2::new(1000.0, 400.0), Vec2::new(0.0, 400.0), Vec2::new(0.0, 0.0)];
        let lake = Stretch::through(Vec2::new(200.0, 320.0), Vec2::X, &[outer.as_slice()]).expect("crosses the shore");
        assert_eq!((lake.start, lake.length), (Vec2::new(0.0, 320.0), 1000.0));
        let middle = lake.fit(200.0, 40.0).expect("fits");
        assert!(middle < 400.0, "in the bay, where there is most room: {middle}");
        assert_eq!(lake.fit(200.0, 90.0), None, "80 m to the south shore all along");
    }

    #[test]
    fn rivers_are_walked_along() {
        let river = river_name("Radew", vec![Vec2::ZERO, Vec2::new(30.0, 0.0), Vec2::new(30.0, 40.0)], true, 6.0);
        assert_eq!(river.length(), 70.0);
        assert_eq!(river.point_at(15.0), Vec2::new(15.0, 0.0));
        assert_eq!(river.point_at(50.0), Vec2::new(30.0, 20.0));
        assert_eq!(river.point_at(-5.0), Vec2::ZERO);
        assert_eq!(river.point_at(100.0), Vec2::new(30.0, 40.0));
    }
}
