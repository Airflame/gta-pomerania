//! The skyline raster: heights of the solid scenery, for aircraft.

use crate::geom;
use crate::render::MeshBuilder;
use crate::terrain::height;
use crate::par;
use macroquad::math::{Vec2, Vec3};
use std::sync::atomic::{AtomicU8, Ordering};

/// Coarse height raster of the solid scenery (buildings, landmarks, structures with collision
/// walls): the top of the tallest geometry in each cell above the ground, in whole metres.
/// Aircraft that dip below it crash.
pub struct Skyline {
    origin: Vec2,
    w: usize,
    h: usize,
    top: Vec<u8>,
    /// tallest geometry of any kind (trees and lamps too) per block of COARSE x COARSE cells
    coarse: Vec<u8>,
    cw: usize,
}

impl Skyline {
    const CELL: f32 = 5.0;
    /// geometry lower than this (roads, kerbs, low fences) is ignored
    const MIN_TOP: f32 = 1.5;
    /// cells per coarse block (8 x 5 m = 40 m)
    const COARSE: usize = 8;

    pub(super) fn new(min: Vec2, max: Vec2) -> Self {
        if min.x > max.x {
            return Skyline { origin: Vec2::ZERO, w: 0, h: 0, top: Vec::new(), coarse: Vec::new(), cw: 0 };
        }
        let origin = min - Vec2::splat(300.0);
        let size = max + Vec2::splat(300.0) - origin;
        let (w, h) = ((size.x / Self::CELL).ceil() as usize + 1, (size.y / Self::CELL).ceil() as usize + 1);
        let (cw, ch) = (w.div_ceil(Self::COARSE), h.div_ceil(Self::COARSE));
        Skyline { origin, w, h, top: vec![0; w * h], coarse: vec![0; cw * ch], cw }
    }

    fn cell(&self, p: Vec2) -> Option<usize> {
        let c = (p - self.origin) / Self::CELL;
        if c.x < 0.0 || c.y < 0.0 {
            return None;
        }
        let (x, z) = (c.x as usize, c.y as usize);
        (x < self.w && z < self.h).then_some(z * self.w + x)
    }

    /// Rasterises the triangles of the meshes (on all cores), then sums up the coarse blocks.
    pub(super) fn add_meshes(&mut self, meshes: &[&MeshBuilder]) {
        let top: Vec<AtomicU8> = std::mem::take(&mut self.top).into_iter().map(AtomicU8::new).collect();
        let this = &*self;
        par::map(meshes, |mb| this.rasterise(mb, &top));
        self.top = top.into_iter().map(AtomicU8::into_inner).collect();
        for (i, y) in self.top.iter().enumerate() {
            let c = (i / self.w) / Self::COARSE * self.cw + (i % self.w) / Self::COARSE;
            self.coarse[c] = self.coarse[c].max(*y);
        }
    }

    /// Rasterises the triangles of a mesh into `top`: edges as lines (walls are vertical, so
    /// they are lines in plan) and the cells whose centres lie inside (roofs).
    fn rasterise(&self, mb: &MeshBuilder, top: &[AtomicU8]) {
        let put = |i: usize, y: u8| {
            top[i].fetch_max(y, Ordering::Relaxed);
        };
        let step = Self::CELL * 0.5;
        for t in mb.i.as_chunks::<3>().0 {
            let v = [t[0], t[1], t[2]].map(|k| Vec3::from(mb.v[k as usize].pos));
            // heights above the ground
            let top = v.iter().map(|q| q.y - height(Vec2::new(q.x, q.z))).fold(f32::MIN, f32::max);
            if top < Self::MIN_TOP {
                continue;
            }
            let y = top.ceil().min(255.0) as u8;
            let p = v.map(|q| Vec2::new(q.x, q.z));
            for k in 0..3 {
                let (a, b) = (p[k], p[(k + 1) % 3]);
                let n = (a.distance(b) / step).ceil().max(1.0) as usize;
                for s in 0..=n {
                    if let Some(i) = self.cell(a.lerp(b, s as f32 / n as f32)) {
                        put(i, y);
                    }
                }
            }
            let (lo, hi) = geom::bounds(&p);
            let area2 = (p[1] - p[0]).perp_dot(p[2] - p[0]);
            if area2.abs() < 2.0 || (hi - lo).max_element() < Self::CELL {
                continue;
            }
            let (c0, c1) = ((lo - self.origin) / Self::CELL, (hi - self.origin) / Self::CELL);
            for z in (c0.y.floor().max(0.0) as usize)..=(c1.y.floor().max(0.0) as usize).min(self.h.saturating_sub(1)) {
                for x in (c0.x.floor().max(0.0) as usize)..=(c1.x.floor().max(0.0) as usize).min(self.w.saturating_sub(1)) {
                    let q = self.origin + (Vec2::new(x as f32, z as f32) + 0.5) * Self::CELL;
                    let d = [0, 1, 2].map(|k| (p[(k + 1) % 3] - p[k]).perp_dot(q - p[k]) * area2.signum());
                    if d.iter().all(|d| *d >= 0.0) {
                        put(z * self.w + x, y);
                    }
                }
            }
        }
    }

    /// Clears every cell that is not on a collision wall or inside a building footprint.
    pub(super) fn keep_solid(&mut self, walls: &[(Vec2, Vec2)], footprints: &[&[Vec2]]) {
        let mut solid = vec![false; self.top.len()];
        for (a, b) in walls {
            let n = (a.distance(*b) / (Self::CELL * 0.5)).ceil().max(1.0) as usize;
            for s in 0..=n {
                if let Some(i) = self.cell(a.lerp(*b, s as f32 / n as f32)) {
                    solid[i] = true;
                }
            }
        }
        for f in footprints {
            let (lo, hi) = geom::bounds(f);
            let (c0, c1) = (((lo - self.origin) / Self::CELL).max(Vec2::ZERO), ((hi - self.origin) / Self::CELL).max(Vec2::ZERO));
            for z in (c0.y as usize)..=(c1.y as usize).min(self.h.saturating_sub(1)) {
                for x in (c0.x as usize)..=(c1.x as usize).min(self.w.saturating_sub(1)) {
                    let q = self.origin + (Vec2::new(x as f32, z as f32) + 0.5) * Self::CELL;
                    if geom::point_in_polygon(q, f) {
                        solid[z * self.w + x] = true;
                    }
                }
            }
        }
        for (t, s) in self.top.iter_mut().zip(solid) {
            if !s {
                *t = 0;
            }
        }
    }

    /// Height above the ground of the tallest scenery of any kind (trees and lamps too) within
    /// about `r` of `p`. Outside the raster, tall trees are assumed.
    pub fn tallest_near(&self, p: Vec2, r: f32) -> f32 {
        const OUTSIDE: u8 = 30;
        if self.cw == 0 {
            return OUTSIDE as f32;
        }
        let block = Self::CELL * Self::COARSE as f32;
        let ch = self.coarse.len() / self.cw;
        let (c0, c1) = (((p - r - self.origin) / block).floor(), ((p + r - self.origin) / block).floor());
        let mut top = 0u8;
        for z in c0.y as i64..=c1.y as i64 {
            for x in c0.x as i64..=c1.x as i64 {
                top = top.max(if x < 0 || z < 0 || x >= self.cw as i64 || z >= ch as i64 {
                    OUTSIDE
                } else {
                    self.coarse[z as usize * self.cw + x as usize]
                });
            }
        }
        top as f32
    }

    /// Height of the solid scenery above the ground at `p` (0 outside the raster).
    pub fn at(&self, p: Vec2) -> f32 {
        self.cell(p).map(|i| self.top[i] as f32).unwrap_or(0.0)
    }
}
