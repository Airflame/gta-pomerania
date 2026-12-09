//! 2D geometry helpers working in the world x/z plane (stored as Vec2 {x, y=z}).

use macroquad::math::Vec2;

/// Area of a polygon, positive when counter-clockwise in x/y. Taken about its first point:
/// with world coordinates in the thousands the textbook sum would lose whole square metres.
pub fn signed_area(poly: &[Vec2]) -> f32 {
    let Some(&o) = poly.first() else { return 0.0 };
    poly.windows(2).map(|w| (w[0] - o).perp_dot(w[1] - o)).sum::<f32>() * 0.5
}

/// Removes a duplicated closing point (OSM rings repeat the first node).
pub fn open_ring(poly: &[Vec2]) -> Vec<Vec2> {
    let mut v = poly.to_vec();
    if v.len() > 1 && v[0].distance_squared(*v.last().unwrap()) < 1e-6 {
        v.pop();
    }
    v
}

pub fn point_in_polygon(p: Vec2, poly: &[Vec2]) -> bool {
    let mut inside = false;
    let n = poly.len();
    let mut j = n - 1;
    for i in 0..n {
        let a = poly[i];
        let b = poly[j];
        if (a.y > p.y) != (b.y > p.y) && p.x < (b.x - a.x) * (p.y - a.y) / (b.y - a.y) + a.x {
            inside = !inside;
        }
        j = i;
    }
    inside
}

/// Bounding box (min, max) of points (inverted, MAX..MIN, if there are none).
pub fn bounds_of(points: impl IntoIterator<Item = Vec2>) -> (Vec2, Vec2) {
    points.into_iter().fold((Vec2::splat(f32::MAX), Vec2::splat(f32::MIN)), |(lo, hi), p| (lo.min(p), hi.max(p)))
}

/// Bounding box (min, max) of a polygon or polyline.
pub fn bounds(poly: &[Vec2]) -> (Vec2, Vec2) {
    bounds_of(poly.iter().copied())
}

/// The polyline shifted sideways by `d` (to the right of its direction, x/z), each point along
/// the normal of the segment that starts there (the last one along the last segment's).
pub fn offset_polyline(pts: &[Vec2], d: f32) -> Vec<Vec2> {
    let n = pts.len();
    (0..n)
        .map(|i| {
            let dir = if i + 1 < n { pts[i + 1] - pts[i] } else { pts[i] - pts[i - 1] };
            let dir = dir.normalize_or_zero();
            pts[i] + Vec2::new(-dir.y, dir.x) * d
        })
        .collect()
}

pub fn centroid(poly: &[Vec2]) -> Vec2 {
    let mut s = Vec2::ZERO;
    for p in poly {
        s += *p;
    }
    s / poly.len().max(1) as f32
}

pub fn closest_point_on_segment(p: Vec2, a: Vec2, b: Vec2) -> (Vec2, f32) {
    let ab = b - a;
    let len2 = ab.length_squared();
    let t = if len2 > 1e-9 { ((p - a).dot(ab) / len2).clamp(0.0, 1.0) } else { 0.0 };
    (a + ab * t, t)
}

/// Triangulates a polygon with holes; returns triangles as point triples.
pub fn triangulate(outer: &[Vec2], holes: &[Vec<Vec2>]) -> Vec<[Vec2; 3]> {
    let mut coords: Vec<f64> = Vec::new();
    let mut pts: Vec<Vec2> = Vec::new();
    let mut hole_idx = Vec::new();
    for p in outer {
        coords.push(p.x as f64);
        coords.push(p.y as f64);
        pts.push(*p);
    }
    for h in holes {
        hole_idx.push(pts.len());
        for p in h {
            coords.push(p.x as f64);
            coords.push(p.y as f64);
            pts.push(*p);
        }
    }
    match earcutr::earcut(&coords, &hole_idx, 2) {
        Ok(idx) => idx.chunks(3).filter(|c| c.len() == 3).map(|c| [pts[c[0]], pts[c[1]], pts[c[2]]]).collect(),
        Err(_) => Vec::new(),
    }
}

/// Minimum-area oriented bounding box. Returns (center, long axis unit, half_long, half_short).
pub fn min_area_obb(poly: &[Vec2]) -> (Vec2, Vec2, f32, f32) {
    let mut best = (Vec2::ZERO, Vec2::X, 0.0f32, 0.0f32);
    let mut best_area = f32::MAX;
    let n = poly.len();
    for i in 0..n {
        let e = poly[(i + 1) % n] - poly[i];
        if e.length_squared() < 1e-6 {
            continue;
        }
        let u = e.normalize();
        let v = Vec2::new(-u.y, u.x);
        let (mut umin, mut umax, mut vmin, mut vmax) = (f32::MAX, f32::MIN, f32::MAX, f32::MIN);
        for p in poly {
            let pu = p.dot(u);
            let pv = p.dot(v);
            umin = umin.min(pu);
            umax = umax.max(pu);
            vmin = vmin.min(pv);
            vmax = vmax.max(pv);
        }
        let area = (umax - umin) * (vmax - vmin);
        if area < best_area {
            best_area = area;
            let c = u * ((umin + umax) * 0.5) + v * ((vmin + vmax) * 0.5);
            let (hu, hv) = ((umax - umin) * 0.5, (vmax - vmin) * 0.5);
            best = if hu >= hv { (c, u, hu, hv) } else { (c, v, hv, hu) };
        }
    }
    best
}

/// 0 below `e0`, 1 above `e1` and a smooth S-curve in between.
pub fn smoothstep(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Smallest and largest projection of the points onto `axis`.
pub fn extent<'a>(pts: impl IntoIterator<Item = &'a Vec2>, axis: Vec2) -> (f32, f32) {
    pts.into_iter().fold((f32::MAX, f32::MIN), |(lo, hi), p| (lo.min(p.dot(axis)), hi.max(p.dot(axis))))
}

/// Cheap deterministic hash -> [0,1)
pub fn hash01(x: f32, y: f32, seed: u32) -> f32 {
    let mut h = (x * 73.13).to_bits() ^ (y * 19.71).to_bits().rotate_left(13) ^ seed.wrapping_mul(0x9E37_79B9);
    h ^= h >> 16;
    h = h.wrapping_mul(0x7feb_352d);
    h ^= h >> 15;
    h = h.wrapping_mul(0x846c_a68b);
    h ^= h >> 16;
    (h & 0xFF_FFFF) as f32 / 16_777_216.0
}

/// Spatial hash of items with bounding boxes.
pub struct Grid {
    pub cell: f32,
    pub cells: std::collections::HashMap<(i32, i32), Vec<u32>>,
}

impl Grid {
    pub fn new(cell: f32) -> Self {
        Grid { cell, cells: Default::default() }
    }
    pub fn key(&self, p: Vec2) -> (i32, i32) {
        ((p.x / self.cell).floor() as i32, (p.y / self.cell).floor() as i32)
    }
    pub fn insert_aabb(&mut self, min: Vec2, max: Vec2, id: u32) {
        let a = self.key(min);
        let b = self.key(max);
        for x in a.0..=b.0 {
            for y in a.1..=b.1 {
                self.cells.entry((x, y)).or_default().push(id);
            }
        }
    }
    pub fn insert_segment(&mut self, a: Vec2, b: Vec2, id: u32) {
        self.insert_aabb(a.min(b), a.max(b), id);
    }
    /// Calls f for every id in cells overlapping the box (ids may repeat).
    pub fn query(&self, min: Vec2, max: Vec2, mut f: impl FnMut(u32)) {
        let a = self.key(min);
        let b = self.key(max);
        for x in a.0..=b.0 {
            for y in a.1..=b.1 {
                if let Some(v) = self.cells.get(&(x, y)) {
                    for &id in v {
                        f(id);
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
    fn point_in_polygon_inside_and_out() {
        assert!(point_in_polygon(Vec2::new(5.0, 5.0), &square()));
        assert!(!point_in_polygon(Vec2::new(15.0, 5.0), &square()));
        assert!(!point_in_polygon(Vec2::new(5.0, -0.1), &square()));
    }

    #[test]
    fn bounds_and_extent() {
        assert_eq!(bounds(&square()), (Vec2::ZERO, Vec2::splat(10.0)));
        let (lo, hi) = bounds(&[]);
        assert!(lo.x > hi.x, "no points: an empty (inverted) box");
        assert_eq!(extent(&square(), Vec2::X), (0.0, 10.0));
        let (lo, hi) = extent(&square(), Vec2::new(1.0, 1.0).normalize());
        assert!(lo.abs() < 1e-5 && (hi - 200f32.sqrt()).abs() < 1e-4);
    }

    #[test]
    fn closest_point() {
        let (q, t) = closest_point_on_segment(Vec2::new(5.0, 3.0), Vec2::ZERO, Vec2::new(10.0, 0.0));
        assert_eq!((q, t), (Vec2::new(5.0, 0.0), 0.5));
        let (q, t) = closest_point_on_segment(Vec2::new(-5.0, 3.0), Vec2::ZERO, Vec2::new(10.0, 0.0));
        assert_eq!((q, t), (Vec2::ZERO, 0.0));
    }

    #[test]
    fn offset_to_the_right() {
        // heading east (+x) with z (stored in y) pointing south: right is +z
        let pts = [Vec2::ZERO, Vec2::new(10.0, 0.0), Vec2::new(20.0, 0.0)];
        assert_eq!(offset_polyline(&pts, 2.0), vec![Vec2::new(0.0, 2.0), Vec2::new(10.0, 2.0), Vec2::new(20.0, 2.0)]);
    }

    #[test]
    fn triangulation_covers_the_area() {
        let hole = vec![Vec2::new(4.0, 4.0), Vec2::new(6.0, 4.0), Vec2::new(6.0, 6.0), Vec2::new(4.0, 6.0)];
        let tris = triangulate(&square(), &[hole]);
        let area: f32 = tris.iter().map(|t| signed_area(t).abs()).sum();
        assert!((area - 96.0).abs() < 1e-3);
    }

    #[test]
    fn smoothstep_and_hash() {
        assert_eq!(smoothstep(1.0, 3.0, 0.0), 0.0);
        assert_eq!(smoothstep(1.0, 3.0, 2.0), 0.5);
        assert_eq!(smoothstep(1.0, 3.0, 9.0), 1.0);
        for k in 0..100 {
            let h = hash01(k as f32 * 1.7, k as f32 * -3.1, 5);
            assert!((0.0..1.0).contains(&h));
            assert_eq!(h, hash01(k as f32 * 1.7, k as f32 * -3.1, 5));
        }
    }

    #[test]
    fn grid_finds_what_overlaps() {
        let mut g = Grid::new(10.0);
        g.insert_segment(Vec2::new(0.0, 0.0), Vec2::new(25.0, 0.0), 1);
        g.insert_aabb(Vec2::new(50.0, 50.0), Vec2::new(55.0, 55.0), 2);
        let found = |lo: Vec2, hi: Vec2| {
            let mut v = Vec::new();
            g.query(lo, hi, |id| v.push(id));
            v.sort();
            v.dedup();
            v
        };
        assert_eq!(found(Vec2::new(21.0, -1.0), Vec2::new(22.0, 1.0)), vec![1]);
        assert_eq!(found(Vec2::new(51.0, 51.0), Vec2::new(52.0, 52.0)), vec![2]);
        assert!(found(Vec2::new(30.0, 30.0), Vec2::new(31.0, 31.0)).is_empty());
    }
}
