//! 2D geometry helpers working in the world x/z plane (stored as Vec2 {x, y=z}).

use crate::hashing::QuickMap;
use macroquad::math::Vec2;

/// Area of a polygon, positive when counter-clockwise in x/y. Taken about its first point:
/// with world coordinates in the thousands the textbook sum would lose whole square metres.
pub fn signed_area(polygon: &[Vec2]) -> f32 {
    let Some(&origin) = polygon.first() else { return 0.0 };
    polygon.windows(2).map(|edge| (edge[0] - origin).perp_dot(edge[1] - origin)).sum::<f32>() * 0.5
}

/// Points closer than this (squared, m²) are the same point.
const SAME_POINT_SQUARED: f32 = 1e-6;

/// Removes a duplicated closing point (OSM rings repeat the first node).
pub fn open_ring(polygon: &[Vec2]) -> Vec<Vec2> {
    let mut points = polygon.to_vec();
    if points.len() > 1 && points[0].distance_squared(*points.last().unwrap()) < SAME_POINT_SQUARED {
        points.pop();
    }
    points
}

pub fn point_in_polygon(point: Vec2, polygon: &[Vec2]) -> bool {
    let mut inside = false;
    let count = polygon.len();
    let mut previous = count - 1;
    for current in 0..count {
        let start = polygon[current];
        let end = polygon[previous];
        // does a ray from the point in +x cross this edge?
        if (start.y > point.y) != (end.y > point.y) && point.x < (end.x - start.x) * (point.y - start.y) / (end.y - start.y) + start.x {
            inside = !inside;
        }
        previous = current;
    }
    inside
}

/// A polygon prepared for many `point_in_polygon` tests: its edges sorted into bands of y, so
/// that a test looks only at the edges of the band of its point (same answers, much faster for
/// polygons of thousands of corners).
pub struct IndexedPolygon<'a> {
    polygon: &'a [Vec2],
    low_y: f32,
    high_y: f32,
    band_height: f32,
    /// per band, the edges (the index of the corner they end at) that reach into it
    bands: Vec<Vec<u32>>,
}

impl<'a> IndexedPolygon<'a> {
    /// About this many corners per band.
    const CORNERS_PER_BAND: usize = 8;

    pub fn new(polygon: &'a [Vec2]) -> IndexedPolygon<'a> {
        let (low, high) = bounds(polygon);
        let band_count = (polygon.len() / Self::CORNERS_PER_BAND).max(1);
        let band_height = ((high.y - low.y) / band_count as f32).max(1e-3);
        let mut bands = vec![Vec::new(); band_count];
        let band_of = |y: f32| (((y - low.y) / band_height) as usize).min(band_count - 1);
        let count = polygon.len();
        for current in 0..count {
            let previous = if current == 0 { count - 1 } else { current - 1 };
            let (start_y, end_y) = (polygon[current].y, polygon[previous].y);
            for edges in &mut bands[band_of(start_y.min(end_y))..=band_of(start_y.max(end_y))] {
                edges.push(current as u32);
            }
        }
        IndexedPolygon { polygon, low_y: low.y, high_y: high.y, band_height, bands }
    }

    /// The same as `point_in_polygon(point, polygon)`.
    pub fn contains(&self, point: Vec2) -> bool {
        if self.polygon.is_empty() || point.y < self.low_y || point.y > self.high_y {
            return false;
        }
        let band = (((point.y - self.low_y) / self.band_height) as usize).min(self.bands.len() - 1);
        let count = self.polygon.len();
        let mut inside = false;
        for &current in &self.bands[band] {
            let current = current as usize;
            let start = self.polygon[current];
            let end = self.polygon[if current == 0 { count - 1 } else { current - 1 }];
            // the test of `point_in_polygon`
            if (start.y > point.y) != (end.y > point.y) && point.x < (end.x - start.x) * (point.y - start.y) / (end.y - start.y) + start.x {
                inside = !inside;
            }
        }
        inside
    }
}

/// Bounding box (min, max) of points (inverted, MAX..MIN, if there are none).
pub fn bounds_of(points: impl IntoIterator<Item = Vec2>) -> (Vec2, Vec2) {
    points.into_iter().fold((Vec2::splat(f32::MAX), Vec2::splat(f32::MIN)), |(low, high), point| (low.min(point), high.max(point)))
}

/// Bounding box (min, max) of a polygon or polyline.
pub fn bounds(polygon: &[Vec2]) -> (Vec2, Vec2) {
    bounds_of(polygon.iter().copied())
}

/// The polyline shifted sideways by `offset` (to the right of its direction, x/z), each point
/// along the normal of the segment that starts there (the last one along the last segment's).
pub fn offset_polyline(points: &[Vec2], offset: f32) -> Vec<Vec2> {
    let count = points.len();
    (0..count)
        .map(|index| {
            let direction = if index + 1 < count { points[index + 1] - points[index] } else { points[index] - points[index - 1] };
            let direction = direction.normalize_or_zero();
            points[index] + Vec2::new(-direction.y, direction.x) * offset
        })
        .collect()
}

/// The mean of the points.
pub fn centroid(polygon: &[Vec2]) -> Vec2 {
    let mut sum = Vec2::ZERO;
    for point in polygon {
        sum += *point;
    }
    sum / polygon.len().max(1) as f32
}

/// The point of the segment `start`-`end` closest to `point`, and how far along the segment it is
/// (0..1).
pub fn closest_point_on_segment(point: Vec2, start: Vec2, end: Vec2) -> (Vec2, f32) {
    let segment = end - start;
    let length_squared = segment.length_squared();
    let along = if length_squared > 1e-9 { ((point - start).dot(segment) / length_squared).clamp(0.0, 1.0) } else { 0.0 };
    (start + segment * along, along)
}

/// A ring with the corners dropped that stand at most `tolerance` off the line between their
/// neighbours (none, if that would leave too few).
pub fn straighten(ring: Vec<Vec2>, tolerance: f32) -> Vec<Vec2> {
    let mut ring = ring;
    loop {
        let count = ring.len();
        if count <= 4 {
            return ring;
        }
        let bend = |index: usize| {
            let (previous, corner, next) = (ring[(index + count - 1) % count], ring[index], ring[(index + 1) % count]);
            closest_point_on_segment(corner, previous, next).0.distance(corner)
        };
        let Some((flattest, offset)) = (0..count).map(|index| (index, bend(index))).min_by(|(_, offset_a), (_, offset_b)| offset_a.total_cmp(offset_b)) else { return ring };
        if offset > tolerance {
            return ring;
        }
        ring.remove(flattest);
    }
}

/// Where segments `first_start`-`first_end` and `second_start`-`second_end` cross: the fractions
/// along each.
pub fn segment_intersection(first_start: Vec2, first_end: Vec2, second_start: Vec2, second_end: Vec2) -> Option<(f32, f32)> {
    let (first, second) = (first_end - first_start, second_end - second_start);
    let denominator = first.perp_dot(second);
    if denominator.abs() < 1e-9 {
        return None;
    }
    let first_fraction = (second_start - first_start).perp_dot(second) / denominator;
    let second_fraction = (second_start - first_start).perp_dot(first) / denominator;
    ((0.0..=1.0).contains(&first_fraction) && (0.0..=1.0).contains(&second_fraction)).then_some((first_fraction, second_fraction))
}

/// Triangulates a polygon with holes; returns triangles as point triples.
pub fn triangulate(outer: &[Vec2], holes: &[Vec<Vec2>]) -> Vec<[Vec2; 3]> {
    let mut coordinates: Vec<f64> = Vec::new();
    let mut points: Vec<Vec2> = Vec::new();
    let mut hole_starts = Vec::new();
    for point in outer {
        coordinates.push(point.x as f64);
        coordinates.push(point.y as f64);
        points.push(*point);
    }
    for hole in holes {
        hole_starts.push(points.len());
        for point in hole {
            coordinates.push(point.x as f64);
            coordinates.push(point.y as f64);
            points.push(*point);
        }
    }
    const DIMENSIONS: usize = 2;
    match earcutr::earcut(&coordinates, &hole_starts, DIMENSIONS) {
        Ok(indices) => indices.chunks(3).filter(|corners| corners.len() == 3).map(|corners| [points[corners[0]], points[corners[1]], points[corners[2]]]).collect(),
        Err(_) => Vec::new(),
    }
}

/// A polygon with holes, triangulated for scattering points uniformly over it (long, thin
/// shapes such as beaches would almost always be missed by sampling their bounding box).
pub struct AreaSampler {
    triangles: Vec<[Vec2; 3]>,
    areas: Vec<f32>,
    /// The polygon's area.
    pub total: f32,
}

impl AreaSampler {
    pub fn new(outer: &[Vec2], holes: &[Vec<Vec2>]) -> AreaSampler {
        let triangles = triangulate(outer, holes);
        let areas: Vec<f32> = triangles.iter().map(|triangle| ((triangle[1] - triangle[0]).perp_dot(triangle[2] - triangle[0]) * 0.5).abs()).collect();
        let total = areas.iter().sum();
        AreaSampler { triangles, areas, total }
    }

    /// The `index`th random point: a triangle picked by area, then a uniform point in it, from
    /// hashes of `index` and `seed` with the salts `salt` (the triangle), `salt + 1` and `salt + 3`
    /// (the point in it). The polygon must not be empty.
    pub fn point(&self, index: usize, seed: Vec2, salt: u32) -> Vec2 {
        let mut remaining = hash01(index as f32, seed.x, salt) * self.total;
        let mut triangle_index = 0;
        while triangle_index + 1 < self.triangles.len() && remaining > self.areas[triangle_index] {
            remaining -= self.areas[triangle_index];
            triangle_index += 1;
        }
        let triangle = self.triangles[triangle_index];
        let (mut u, mut v) = (hash01(seed.y, index as f32, salt + 1), hash01(index as f32, seed.y, salt + 3));
        if u + v > 1.0 {
            (u, v) = (1.0 - u, 1.0 - v);
        }
        triangle[0] + (triangle[1] - triangle[0]) * u + (triangle[2] - triangle[0]) * v
    }
}

/// A rectangle at any angle.
#[derive(Clone, Copy, Debug)]
pub struct OrientedRect {
    pub center: Vec2,
    /// unit vector along the longer side
    pub long_axis: Vec2,
    /// half the longer side
    pub half_length: f32,
    /// half the shorter side
    pub half_width: f32,
}

/// The smallest rectangle around a polygon (it has a side along one of the polygon's edges).
pub fn min_area_rectangle(polygon: &[Vec2]) -> OrientedRect {
    let mut best = OrientedRect { center: Vec2::ZERO, long_axis: Vec2::X, half_length: 0.0, half_width: 0.0 };
    let mut best_area = f32::MAX;
    let count = polygon.len();
    for index in 0..count {
        let edge = polygon[(index + 1) % count] - polygon[index];
        if edge.length_squared() < SAME_POINT_SQUARED {
            continue;
        }
        let along = edge.normalize();
        let across = Vec2::new(-along.y, along.x);
        let (along_min, along_max) = extent(polygon, along);
        let (across_min, across_max) = extent(polygon, across);
        let area = (along_max - along_min) * (across_max - across_min);
        if area < best_area {
            best_area = area;
            let center = along * ((along_min + along_max) * 0.5) + across * ((across_min + across_max) * 0.5);
            let (half_along, half_across) = ((along_max - along_min) * 0.5, (across_max - across_min) * 0.5);
            best = if half_along >= half_across {
                OrientedRect { center, long_axis: along, half_length: half_along, half_width: half_across }
            } else {
                OrientedRect { center, long_axis: across, half_length: half_across, half_width: half_along }
            };
        }
    }
    best
}

/// 0 below `edge0`, 1 above `edge1` and a smooth S-curve in between.
pub fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    let progress = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    progress * progress * (3.0 - 2.0 * progress)
}

/// Smallest and largest projection of the points onto `axis`.
pub fn extent<'a>(points: impl IntoIterator<Item = &'a Vec2>, axis: Vec2) -> (f32, f32) {
    points.into_iter().fold((f32::MAX, f32::MIN), |(low, high), point| (low.min(point.dot(axis)), high.max(point.dot(axis))))
}

/// The turn from one angle to another the short way round, radians: -PI..PI.
pub fn angle_between(from: f32, to: f32) -> f32 {
    (to - from + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI
}

/// The angle `fraction` of the way from `from` to `to` (radians), turning the short way round.
pub fn lerp_angle(from: f32, to: f32, fraction: f32) -> f32 {
    let mut difference = (to - from) % std::f32::consts::TAU;
    if difference > std::f32::consts::PI {
        difference -= std::f32::consts::TAU;
    }
    if difference < -std::f32::consts::PI {
        difference += std::f32::consts::TAU;
    }
    from + difference * fraction
}

/// Cheap deterministic hash of a point and a seed -> [0, 1).
pub fn hash01(x: f32, y: f32, seed: u32) -> f32 {
    // (a 32-bit integer mix, "lowbias32")
    let mut hash = (x * 73.13).to_bits() ^ (y * 19.71).to_bits().rotate_left(13) ^ seed.wrapping_mul(0x9E37_79B9);
    hash ^= hash >> 16;
    hash = hash.wrapping_mul(0x7feb_352d);
    hash ^= hash >> 15;
    hash = hash.wrapping_mul(0x846c_a68b);
    hash ^= hash >> 16;
    // the low 24 bits as a fraction
    (hash & 0xFF_FFFF) as f32 / 16_777_216.0
}

/// Spatial hash of items with bounding boxes.
pub struct Grid {
    pub cell_size: f32,
    cells: QuickMap<(i32, i32), Vec<u32>>,
}

impl Grid {
    pub fn new(cell_size: f32) -> Self {
        Grid { cell_size, cells: Default::default() }
    }

    pub fn cell_of(&self, point: Vec2) -> (i32, i32) {
        ((point.x / self.cell_size).floor() as i32, (point.y / self.cell_size).floor() as i32)
    }

    pub fn insert_box(&mut self, min: Vec2, max: Vec2, id: u32) {
        let (first, last) = (self.cell_of(min), self.cell_of(max));
        for x in first.0..=last.0 {
            for y in first.1..=last.1 {
                self.cells.entry((x, y)).or_default().push(id);
            }
        }
    }

    pub fn insert_segment(&mut self, start: Vec2, end: Vec2, id: u32) {
        self.insert_box(start.min(end), start.max(end), id);
    }

    /// Calls `visit` for every id in cells overlapping the box (ids may repeat).
    pub fn query(&self, min: Vec2, max: Vec2, mut visit: impl FnMut(u32)) {
        let (first, last) = (self.cell_of(min), self.cell_of(max));
        for x in first.0..=last.0 {
            for y in first.1..=last.1 {
                if let Some(ids) = self.cells.get(&(x, y)) {
                    for &id in ids {
                        visit(id);
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn square() -> Vec<Vec2> {
        vec![Vec2::new(0.0, 0.0), Vec2::new(10.0, 0.0), Vec2::new(10.0, 10.0), Vec2::new(0.0, 10.0)]
    }

    #[test]
    fn area_and_rings() {
        assert_eq!(signed_area(&square()), 100.0);
        let mut closed = square();
        closed.push(closed[0]);
        assert_eq!(open_ring(&closed), square());
        assert_eq!(centroid(&square()), Vec2::splat(5.0));
        // far from the origin (the Jamno spit is ~13 km out): still exact, not rounded away
        let far: Vec<Vec2> = [(0.0, 0.0), (1.5, 0.0), (1.5, 1.0), (0.0, 1.0)].iter().map(|&(x, y)| Vec2::new(1371.3 + x, -13218.7 + y)).collect();
        assert!((signed_area(&far) - 1.5).abs() < 1e-3, "{}", signed_area(&far));
        assert!((signed_area(&far.iter().rev().copied().collect::<Vec<_>>()) + 1.5).abs() < 1e-3);
    }

    #[test]
    fn indexed_polygons_agree() {
        // a wiggly ring of 400 corners, sampled on a lattice over and around it
        let ring: Vec<Vec2> = (0..400)
            .map(|index| {
                let angle = index as f32 / 400.0 * std::f32::consts::TAU;
                Vec2::new(angle.cos(), angle.sin()) * (100.0 + 30.0 * (angle * 7.0).sin())
            })
            .collect();
        let indexed = IndexedPolygon::new(&ring);
        for row in -70..=70 {
            for column in -70..=70 {
                let point = Vec2::new(column as f32 * 2.03, row as f32 * 2.03);
                assert_eq!(indexed.contains(point), point_in_polygon(point, &ring), "{point}");
            }
        }
        assert!(!IndexedPolygon::new(&[]).contains(Vec2::ZERO));
    }

    #[test]
    fn point_in_polygon_inside_and_out() {
        assert!(point_in_polygon(Vec2::new(5.0, 5.0), &square()));
        assert!(!point_in_polygon(Vec2::new(15.0, 5.0), &square()));
        assert!(!point_in_polygon(Vec2::new(5.0, -0.1), &square()));
    }

    #[test]
    fn bounds_and_extent() {
        assert_eq!(bounds(&square()), (Vec2::ZERO, Vec2::splat(10.0)));
        let (low, high) = bounds(&[]);
        assert!(low.x > high.x, "no points: an empty (inverted) box");
        assert_eq!(extent(&square(), Vec2::X), (0.0, 10.0));
        let (low, high) = extent(&square(), Vec2::new(1.0, 1.0).normalize());
        assert!(low.abs() < 1e-5 && (high - 200f32.sqrt()).abs() < 1e-4);
    }

    #[test]
    fn smallest_rectangle() {
        let long = [Vec2::new(0.0, 0.0), Vec2::new(0.0, 8.0), Vec2::new(2.0, 8.0), Vec2::new(2.0, 0.0)];
        let rect = min_area_rectangle(&long);
        assert_eq!((rect.center, rect.half_length, rect.half_width), (Vec2::new(1.0, 4.0), 4.0, 1.0));
        assert_eq!(rect.long_axis.dot(Vec2::Y).abs(), 1.0);
    }

    #[test]
    fn closest_point() {
        let (closest, along) = closest_point_on_segment(Vec2::new(5.0, 3.0), Vec2::ZERO, Vec2::new(10.0, 0.0));
        assert_eq!((closest, along), (Vec2::new(5.0, 0.0), 0.5));
        let (closest, along) = closest_point_on_segment(Vec2::new(-5.0, 3.0), Vec2::ZERO, Vec2::new(10.0, 0.0));
        assert_eq!((closest, along), (Vec2::ZERO, 0.0));
    }

    #[test]
    fn offset_to_the_right() {
        // heading east (+x) with z (stored in y) pointing south: right is +z
        let points = [Vec2::ZERO, Vec2::new(10.0, 0.0), Vec2::new(20.0, 0.0)];
        assert_eq!(offset_polyline(&points, 2.0), vec![Vec2::new(0.0, 2.0), Vec2::new(10.0, 2.0), Vec2::new(20.0, 2.0)]);
    }

    #[test]
    fn triangulation_covers_the_area() {
        let hole = vec![Vec2::new(4.0, 4.0), Vec2::new(6.0, 4.0), Vec2::new(6.0, 6.0), Vec2::new(4.0, 6.0)];
        let triangles = triangulate(&square(), &[hole]);
        let area: f32 = triangles.iter().map(|triangle| signed_area(triangle).abs()).sum();
        assert!((area - 96.0).abs() < 1e-3);
    }

    #[test]
    fn smoothstep_and_hash() {
        assert_eq!(smoothstep(1.0, 3.0, 0.0), 0.0);
        assert_eq!(smoothstep(1.0, 3.0, 2.0), 0.5);
        assert_eq!(smoothstep(1.0, 3.0, 9.0), 1.0);
        for step in 0..100 {
            let hash = hash01(step as f32 * 1.7, step as f32 * -3.1, 5);
            assert!((0.0..1.0).contains(&hash));
            assert_eq!(hash, hash01(step as f32 * 1.7, step as f32 * -3.1, 5));
        }
    }

    #[test]
    fn grid_finds_what_overlaps() {
        let mut grid = Grid::new(10.0);
        grid.insert_segment(Vec2::new(0.0, 0.0), Vec2::new(25.0, 0.0), 1);
        grid.insert_box(Vec2::new(50.0, 50.0), Vec2::new(55.0, 55.0), 2);
        let found = |low: Vec2, high: Vec2| {
            let mut ids = Vec::new();
            grid.query(low, high, |id| ids.push(id));
            ids.sort();
            ids.dedup();
            ids
        };
        assert_eq!(found(Vec2::new(21.0, -1.0), Vec2::new(22.0, 1.0)), vec![1]);
        assert_eq!(found(Vec2::new(51.0, 51.0), Vec2::new(52.0, 52.0)), vec![2]);
        assert!(found(Vec2::new(30.0, 30.0), Vec2::new(31.0, 31.0)).is_empty());
    }
}
