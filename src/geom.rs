//! 2D geometry helpers working in the world x/z plane (stored as Vec2 {x, y=z}).

use macroquad::math::Vec2;

pub fn signed_area(poly: &[Vec2]) -> f32 {
    let n = poly.len();
    let mut a = 0.0;
    for i in 0..n {
        let p = poly[i];
        let q = poly[(i + 1) % n];
        a += p.x * q.y - q.x * p.y;
    }
    a * 0.5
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
