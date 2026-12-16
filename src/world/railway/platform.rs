//! A platform: its outline (with holes where stairs go down through it, and openings in its sides
//! where an underpass runs under it), the tracks beside it and the height of its top along its
//! length. The height follows the tracks on both sides of an island platform at once, smoothed,
//! so that it makes one even surface even where the two tracks are not level with each other.

use super::graph::{Gauge, TrackGraph};
use super::RailHeights;
use crate::geometry::{self, segment_intersection};
use crate::world::perp;
use macroquad::math::Vec2;

/// The top of a platform stands this far above the rails (the Polish standard height for regional
/// trains), m.
pub const PLATFORM_HEIGHT: f32 = 0.55;
/// The platform's edge stays this far from the middle of the track (the train's half width and a
/// gap), m.
pub const PLATFORM_EDGE_CLEARANCE: f32 = 1.7;
/// The rails are sampled this far apart along the platform, m, on the tracks up to this far
/// beyond its edges, m.
const LEVEL_STEP: f32 = 5.0;
const TRACK_REACH: f32 = 6.0;
/// The heights are averaged over this many samples either way.
const LEVEL_SMOOTHING: usize = 3;
/// An opening for a line crossing a side at a slant is as wide as for one crossing at this sine
/// of the angle at the flattest (so that a nearly parallel line does not open the whole side).
const MIN_CROSSING_SINE: f32 = 0.2;

#[derive(Clone, Debug)]
pub struct Platform {
    /// counter-clockwise, without the first point repeated
    pub outline: Vec<Vec2>,
    /// where stairwells go down through it
    pub holes: Vec<Vec<Vec2>>,
    /// where its length starts, and the unit direction along it
    origin: Vec2,
    pub axis: Vec2,
    /// its length along `axis`, m
    pub length: f32,
    /// the height of the rails beside it every `LEVEL_STEP` along `axis` from `origin`
    levels: Vec<f32>,
    /// the stretches of track beside it
    pub rails: Vec<(Vec2, Vec2)>,
    /// unit direction from the platform's middle towards the nearest track beside it
    pub towards_track: Vec2,
    pub station: Option<u32>,
    /// gaps in its sides where an underpass runs under it: the outline's edge (from corner
    /// `index` to the next) and the stretch of it, as fractions of its length
    pub openings: Vec<(usize, f32, f32)>,
}

impl Platform {
    /// A platform with this outline, beside the tracks of `gauge` (None if none runs beside it).
    pub(super) fn new(graph: &TrackGraph, heights: &RailHeights, outline: Vec<Vec2>, gauge: Gauge, station: Option<u32>) -> Option<Platform> {
        let (origin, axis, length) = axis_of(&outline);
        let across = perp(axis);
        let samples = (length / LEVEL_STEP).ceil() as usize + 1;
        let mut edges_beside = Vec::new();
        let sampled: Vec<Option<f32>> = (0..samples)
            .map(|sample| {
                let along = (sample as f32 * LEVEL_STEP).min(length);
                let (low, high) = cross_section(&outline, origin, axis, along)?;
                let middle = origin + axis * along + across * ((low + high) * 0.5);
                let reach = (high - low) * 0.5 + TRACK_REACH;
                // the nearest track on either side: (distance, height of the rails, edge)
                let mut nearest: [Option<(f32, f32, u32)>; 2] = [None, None];
                graph.edges_near(middle, reach, |edge| {
                    if graph.nodes[graph.edges[edge as usize].start as usize].gauge != gauge {
                        return;
                    }
                    let (start, end) = graph.ends(edge);
                    let (closest, _) = geometry::closest_point_on_segment(middle, start, end);
                    let distance = closest.distance(middle);
                    let side = usize::from((closest - middle).dot(across) > 0.0);
                    if distance < reach && nearest[side].is_none_or(|(best, _, _)| distance < best) {
                        nearest[side] = Some((distance, heights.at(edge, closest), edge));
                    }
                });
                let found: Vec<(f32, f32, u32)> = nearest.into_iter().flatten().collect();
                edges_beside.extend(found.iter().map(|(_, _, edge)| *edge));
                (!found.is_empty()).then(|| found.iter().map(|(_, height, _)| *height).sum::<f32>() / found.len() as f32)
            })
            .collect();
        let levels = smoothed(&filled(&sampled)?);
        edges_beside.sort_unstable();
        edges_beside.dedup();
        let rails: Vec<(Vec2, Vec2)> = edges_beside.into_iter().map(|edge| graph.ends(edge)).collect();
        let centre = geometry::centroid(&outline);
        let nearest_rail = rails
            .iter()
            .map(|(start, end)| geometry::closest_point_on_segment(centre, *start, *end).0)
            .min_by(|point_a, point_b| point_a.distance(centre).total_cmp(&point_b.distance(centre)))?;
        let towards_track = (nearest_rail - centre).normalize_or_zero();
        Some(Platform { outline, holes: Vec::new(), origin, axis, length, levels, rails, towards_track, station, openings: Vec::new() })
    }

    /// A level platform with this outline, its rails at `rails` and no track beside it.
    #[cfg(test)]
    pub(super) fn level(outline: Vec<Vec2>, rails: f32) -> Platform {
        let (origin, axis, length) = axis_of(&outline);
        Platform { outline, holes: Vec::new(), origin, axis, length, levels: vec![rails], rails: Vec::new(), towards_track: Vec2::ZERO, station: None, openings: Vec::new() }
    }

    /// How far along the platform `point` lies, m (0 at its start).
    pub fn along(&self, point: Vec2) -> f32 {
        (point - self.origin).dot(self.axis)
    }

    /// The middle of the platform's cross-section `along` its length, and the cross-section's
    /// half width, m; None beyond its ends.
    pub fn cross_section(&self, along: f32) -> Option<(Vec2, f32)> {
        let (low, high) = cross_section(&self.outline, self.origin, self.axis, along)?;
        Some((self.origin + self.axis * along + perp(self.axis) * ((low + high) * 0.5), (high - low) * 0.5))
    }

    /// The height of the rails beside `point`.
    pub fn rails_at(&self, point: Vec2) -> f32 {
        let position = (self.along(point) / LEVEL_STEP).clamp(0.0, (self.levels.len() - 1) as f32);
        let index = (position as usize).min(self.levels.len().saturating_sub(2));
        let next = (index + 1).min(self.levels.len() - 1);
        let fraction = position - index as f32;
        self.levels[index] + (self.levels[next] - self.levels[index]) * fraction
    }

    /// The height of the platform's top at `point`.
    pub fn top_at(&self, point: Vec2) -> f32 {
        self.rails_at(point) + PLATFORM_HEIGHT
    }

    /// Is `point` on the platform (not over a stairwell)?
    pub fn contains(&self, point: Vec2) -> bool {
        self.within_outline(point) && !self.holes.iter().any(|hole| geometry::point_in_polygon(point, hole))
    }

    /// Is `point` inside the platform's outline (stairwells included)?
    pub fn within_outline(&self, point: Vec2) -> bool {
        geometry::point_in_polygon(point, &self.outline)
    }

    /// Does a track run within `reach` of `point`?
    pub fn beside_track(&self, point: Vec2, reach: f32) -> bool {
        self.rails.iter().any(|(start, end)| geometry::closest_point_on_segment(point, *start, *end).0.distance(point) < reach)
    }

    /// The stretches of edge `index` of the outline left open by `openings`, as fractions of its
    /// length, in order: the whole edge where it has none.
    pub fn closed_stretches(&self, index: usize) -> Vec<(f32, f32)> {
        let mut gaps: Vec<(f32, f32)> = self.openings.iter().filter(|(edge, _, _)| *edge == index).map(|(_, from, to)| (*from, *to)).collect();
        gaps.sort_by(|(from_a, _), (from_b, _)| from_a.total_cmp(from_b));
        let mut stretches = Vec::new();
        let mut start = 0.0f32;
        for (from, to) in gaps {
            if from > start {
                stretches.push((start, from));
            }
            start = start.max(to);
        }
        if start < 1.0 {
            stretches.push((start, 1.0));
        }
        stretches
    }

    /// Opens the sides of the platform where the line `points` (half width `half_width`) runs
    /// under them.
    pub(super) fn open_for(&mut self, points: &[Vec2], half_width: f32) {
        let count = self.outline.len();
        for index in 0..count {
            let (start, end) = (self.outline[index], self.outline[(index + 1) % count]);
            let edge_length = start.distance(end);
            if edge_length < 1e-3 {
                continue;
            }
            for pair in points.windows(2) {
                let Some((fraction, _)) = segment_intersection(start, end, pair[0], pair[1]) else { continue };
                // the gap along the edge is wider the more slanting the crossing
                let sine = ((end - start) / edge_length).perp_dot((pair[1] - pair[0]).normalize_or_zero()).abs().max(MIN_CROSSING_SINE);
                let half_gap = half_width / sine / edge_length;
                self.openings.push((index, (fraction - half_gap).max(0.0), (fraction + half_gap).min(1.0)));
            }
        }
    }
}

/// Where the length of the outline starts, the unit direction along it, and its length, m: the
/// long axis of the smallest rectangle around it.
fn axis_of(outline: &[Vec2]) -> (Vec2, Vec2, f32) {
    let rectangle = geometry::min_area_rectangle(outline);
    let axis = rectangle.long_axis;
    (rectangle.center - axis * rectangle.half_length, axis, rectangle.half_length * 2.0)
}

/// Where the line across the outline `along` its length from `origin` (along `axis`) enters and
/// leaves it: the lowest and highest offsets across, m.
fn cross_section(outline: &[Vec2], origin: Vec2, axis: Vec2, along: f32) -> Option<(f32, f32)> {
    let across = perp(axis);
    let count = outline.len();
    let mut range: Option<(f32, f32)> = None;
    for index in 0..count {
        let (start, end) = (outline[index] - origin, outline[(index + 1) % count] - origin);
        let (start_along, end_along) = (start.dot(axis), end.dot(axis));
        if (start_along - along) * (end_along - along) > 0.0 || (end_along - start_along).abs() < 1e-6 {
            continue;
        }
        let fraction = (along - start_along) / (end_along - start_along);
        let offset = start.lerp(end, fraction).dot(across);
        range = Some(range.map_or((offset, offset), |(low, high)| (low.min(offset), high.max(offset))));
    }
    range
}

/// The samples with the gaps filled from the nearest sample before them (or, at the start, after
/// them); None if there is none.
fn filled(samples: &[Option<f32>]) -> Option<Vec<f32>> {
    let first = samples.iter().flatten().next().copied()?;
    let mut last = first;
    Some(
        samples
            .iter()
            .map(|sample| {
                last = sample.unwrap_or(last);
                last
            })
            .collect(),
    )
}

/// The levels averaged over `LEVEL_SMOOTHING` samples either way.
fn smoothed(levels: &[f32]) -> Vec<f32> {
    (0..levels.len())
        .map(|index| {
            let window = &levels[index.saturating_sub(LEVEL_SMOOTHING)..(index + LEVEL_SMOOTHING + 1).min(levels.len())];
            window.iter().sum::<f32>() / window.len() as f32
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A platform 100 m long and 8 m wide along x.
    fn rectangle() -> Vec<Vec2> {
        vec![Vec2::new(0.0, -4.0), Vec2::new(100.0, -4.0), Vec2::new(100.0, 4.0), Vec2::new(0.0, 4.0)]
    }

    #[test]
    fn levels_even_out_a_step_between_tracks() {
        // the nearest track changes from one to another 1.4 m higher, with gaps in the samples
        let sampled = [None, Some(10.0), Some(10.0), Some(10.0), None, Some(11.4), Some(11.4), Some(11.4), Some(11.4)];
        let levels = smoothed(&filled(&sampled).unwrap());
        assert_eq!(levels.len(), sampled.len());
        for pair in levels.windows(2) {
            assert!((pair[1] - pair[0]).abs() < 0.3, "{levels:?}");
        }
        assert!(levels.iter().all(|level| (10.0..=11.4).contains(level)), "{levels:?}");
        assert!(filled(&[None, None]).is_none());
    }

    #[test]
    fn the_cross_section_spans_the_platform() {
        let platform = Platform::level(rectangle(), 5.0);
        assert!((platform.length - 100.0).abs() < 1e-3);
        let (middle, half_width) = platform.cross_section(platform.along(Vec2::new(30.0, 0.0))).unwrap();
        assert!(middle.distance(Vec2::new(30.0, 0.0)) < 1e-3 && (half_width - 4.0).abs() < 1e-3);
        assert!(platform.cross_section(platform.length + 1.0).is_none());
        assert!((platform.top_at(Vec2::new(30.0, 0.0)) - (5.0 + PLATFORM_HEIGHT)).abs() < 1e-5);
    }

    #[test]
    fn an_underpass_opens_both_sides_it_crosses() {
        let mut platform = Platform::level(rectangle(), 5.0);
        let half_width = 2.0;
        platform.open_for(&[Vec2::new(50.0, 20.0), Vec2::new(50.0, -20.0)], half_width);
        assert_eq!(platform.openings.len(), 2);
        for (edge, ..) in platform.openings.clone() {
            let stretches = platform.closed_stretches(edge);
            assert_eq!(stretches.len(), 2, "{stretches:?}");
            let gap = (stretches[1].0 - stretches[0].1) * 100.0;
            assert!((gap - half_width * 2.0).abs() < 1e-3, "{gap}");
        }
        let untouched = (0..4).find(|edge| platform.openings.iter().all(|(opened, ..)| opened != edge)).unwrap();
        assert_eq!(platform.closed_stretches(untouched), vec![(0.0, 1.0)]);
    }
}
