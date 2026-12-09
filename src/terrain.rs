//! The lie of the land: a height grid built from the elevation tiles in `assets/koszalin_dem.bin`
//! (see `tools/dem`), lakes levelled, the sea at zero, and the ground mesh drawn from it.
//!
//! Everything is built on top of `height`: ground layers (land use, roads, water) are draped over
//! it vertex by vertex, objects stand on it (see `render::Place`), and road and rail elevations
//! (`elevation`) are offsets above it. Without the file the world is flat at height 0.
//!
//! The grid is triangulated (each cell split along its main diagonal) and `height` interpolates
//! on those triangles. Ground layers are cut along the same triangles (`conform`), so they lie
//! exactly on the ground mesh, a constant step above it.

use crate::{geom, par};
use crate::osm::{self, MapData};
use crate::render::{shade, GpuMesh, MeshBuilder, Renderer, MAT_TINT};
use macroquad::math::{Vec2, Vec3};
use std::sync::OnceLock;

/// Grid spacing (m); the source data is about 22 m.
const CELL: f32 = 20.0;
/// The ground mesh lies this far below `height`, so that the draped layers above it never dip
/// into it between their vertices.
pub const GROUND_SINK: f32 = 0.35;
/// Ground colour where no land use covers it.
const GROUND: [u8; 3] = [96, 128, 92];
/// uv marker of draped ground layers (the shader adds tone variation to them, see `render`).
pub const GROUND_UV: [f32; 2] = [0.0, -1.25];
/// Land is kept at least this high (a hair above the sea, which is drawn at 0.19 m).
const LAND_MIN: f32 = 0.3;

pub struct Terrain {
    origin: Vec2,
    w: usize,
    h: usize,
    hts: Vec<f32>,
    /// highest point per block of `BLOCK` x `BLOCK` cells
    block_max: Vec<f32>,
    bw: usize,
}

const BLOCK: usize = 8;

static TERRAIN: OnceLock<Terrain> = OnceLock::new();

/// Ground height at `p` (world x, z), metres above sea level.
pub fn height(p: Vec2) -> f32 {
    TERRAIN.get().map(|t| t.at(p)).unwrap_or(0.0)
}

/// Highest ground within about `r` of `p`.
pub fn highest_near(p: Vec2, r: f32) -> f32 {
    let Some(t) = TERRAIN.get() else { return 0.0 };
    let block = CELL * BLOCK as f32;
    let bh = t.block_max.len() / t.bw.max(1);
    let (c0, c1) = (((p - r - t.origin) / block).floor(), ((p + r - t.origin) / block).floor());
    let mut top = f32::MIN;
    for z in (c0.y.max(0.0) as usize)..=(c1.y.max(0.0) as usize).min(bh.saturating_sub(1)) {
        for x in (c0.x.max(0.0) as usize)..=(c1.x.max(0.0) as usize).min(t.bw.saturating_sub(1)) {
            top = top.max(t.block_max[z * t.bw + x]);
        }
    }
    if top == f32::MIN { t.at(p) } else { top }
}

impl Terrain {
    fn at(&self, p: Vec2) -> f32 {
        let c = (p - self.origin) / CELL;
        let cx = c.x.clamp(0.0, (self.w - 1) as f32 - 1e-3);
        let cz = c.y.clamp(0.0, (self.h - 1) as f32 - 1e-3);
        let (i, j) = (cx as usize, cz as usize);
        let (fx, fz) = (cx - i as f32, cz - j as f32);
        let k = j * self.w + i;
        let (h00, h10, h01, h11) = (self.hts[k], self.hts[k + 1], self.hts[k + self.w], self.hts[k + self.w + 1]);
        // triangles (00, 10, 11) and (00, 11, 01)
        if fx >= fz {
            h00 + (h10 - h00) * fx + (h11 - h10) * fz
        } else {
            h00 + (h11 - h01) * fx + (h01 - h00) * fz
        }
    }

    fn vertex(&self, i: usize, j: usize) -> Vec2 {
        self.origin + Vec2::new(i as f32, j as f32) * CELL
    }
}

/// The elevation tiles as stored by `tools/dem`: Web Mercator pixels at one zoom.
struct Dem {
    zoom: u32,
    x0: f64,
    y0: f64,
    w: usize,
    h: usize,
    hts: Vec<f32>,
}

impl Dem {
    fn read(path: &str) -> Result<Dem, String> {
        let b = std::fs::read(path).map_err(|e| format!("{path}: {e}"))?;
        if b.len() < 28 || &b[0..4] != b"KDEM" {
            return Err(format!("{path}: not an elevation file"));
        }
        let u = |k: usize| u32::from_le_bytes([b[4 + k * 4], b[5 + k * 4], b[6 + k * 4], b[7 + k * 4]]);
        let (zoom, x0, y0, w, h) = (u(1), u(2), u(3), u(4) as usize, u(5) as usize);
        if b.len() < 28 + w * h * 2 {
            return Err(format!("{path}: truncated"));
        }
        let hts = b[28..28 + w * h * 2].as_chunks::<2>().0.iter().map(|c| i16::from_le_bytes([c[0], c[1]]) as f32 * 0.1).collect();
        Ok(Dem { zoom, x0: x0 as f64, y0: y0 as f64, w, h, hts })
    }

    fn pixel(&self, lat: f64, lon: f64) -> (f64, f64) {
        let n = 256.0 * (1u64 << self.zoom) as f64;
        let r = lat.to_radians();
        let x = (lon + 180.0) / 360.0 * n;
        let y = (1.0 - (r.tan() + 1.0 / r.cos()).ln() / std::f64::consts::PI) / 2.0 * n;
        // sample (i, j) is the centre of pixel (x0 + i, y0 + j)
        (x - self.x0 - 0.5, y - self.y0 - 0.5)
    }

    fn sample(&self, lat: f64, lon: f64) -> f32 {
        let (x, y) = self.pixel(lat, lon);
        let x = x.clamp(0.0, (self.w - 1) as f64 - 1e-6);
        let y = y.clamp(0.0, (self.h - 1) as f64 - 1e-6);
        let (i, j) = (x as usize, y as usize);
        let (fx, fy) = ((x - i as f64) as f32, (y - j as f64) as f32);
        let k = j * self.w + i;
        let top = self.hts[k] + (self.hts[k + 1] - self.hts[k]) * fx;
        let bot = self.hts[k + self.w] + (self.hts[k + self.w + 1] - self.hts[k + self.w]) * fx;
        top + (bot - top) * fy
    }

    /// World-space corners (min, max) of the covered area.
    fn extent(&self) -> (Vec2, Vec2) {
        let n = 256.0 * (1u64 << self.zoom) as f64;
        let lon = |x: f64| x / n * 360.0 - 180.0;
        let lat = |y: f64| (std::f64::consts::PI * (1.0 - 2.0 * y / n)).sinh().atan().to_degrees();
        let a = osm::project(lat(self.y0), lon(self.x0));
        let b = osm::project(lat(self.y0 + self.h as f64), lon(self.x0 + self.w as f64));
        (a.min(b), a.max(b))
    }
}

fn is_water(tags: &osm::Tags) -> bool {
    let g = |k: &str| tags.get(k).map(|s| s.as_str());
    g("natural") == Some("water") || matches!(g("landuse"), Some("reservoir" | "basin")) || g("waterway") == Some("riverbank")
}

/// Loads the elevation file next to the map and sets up `height`. The sea (`sea` triangles)
/// is put at 0 and every lake gets a level surface.
pub fn init(path: &str, data: &MapData, sea: &[[Vec2; 3]]) -> Result<(), String> {
    let dem = Dem::read(path)?;
    let (lo, hi) = dem.extent();
    let origin = (lo / CELL).floor() * CELL;
    let (w, h) = (((hi.x - origin.x) / CELL).ceil() as usize + 1, ((hi.y - origin.y) / CELL).ceil() as usize + 1);
    let rows = par::map_ranges(h, |rows| {
        rows.flat_map(|j| (0..w).map(move |i| origin + Vec2::new(i as f32, j as f32) * CELL))
            .map(|p| {
                let (lat, lon) = osm::unproject(p);
                dem.sample(lat, lon)
            })
            .collect::<Vec<f32>>()
    });
    let mut hts = rows.concat();
    // soften the survey's noise (the radar data catches some roofs and treetops)
    for _ in 0..2 {
        blur(&mut hts, w, h);
    }
    let mut t = Terrain { origin, w, h, hts, block_max: Vec::new(), bw: 0 };

    // the sea at 0, land a little above it
    let mut sea_mask = vec![false; w * h];
    for tri in sea {
        raster_triangle(&t, tri, |k| sea_mask[k] = true);
    }
    for (k, v) in t.hts.iter_mut().enumerate() {
        *v = if sea_mask[k] { 0.0 } else { v.max(LAND_MIN) };
    }

    // lakes and ponds: level at a low point of the shore (rivers keep their slope)
    for a in data.areas.iter().filter(|a| is_water(&a.tags)) {
        let flowing = matches!(a.tags.get("water").map(|s| s.as_str()), Some("river" | "stream" | "canal" | "ditch" | "drain" | "stream_pool"))
            || a.tags.contains_key("waterway");
        if flowing {
            continue;
        }
        let outer = geom::open_ring(&a.outer);
        if outer.len() < 3 {
            continue;
        }
        let mut shore: Vec<f32> = Vec::new();
        for k in 0..outer.len() {
            let (p, q) = (outer[k], outer[(k + 1) % outer.len()]);
            let n = (p.distance(q) / CELL).ceil().max(1.0) as usize;
            for s in 0..n {
                shore.push(t.at(p.lerp(q, s as f32 / n as f32)));
            }
        }
        shore.sort_by(|a, b| a.total_cmp(b));
        let level = shore[shore.len() / 5];
        let holes: Vec<Vec<Vec2>> = a.holes.iter().map(|h| geom::open_ring(h)).collect();
        let (blo, bhi) = geom::bounds(&outer);
        let (i0, j0) = (((blo.x - origin.x) / CELL).ceil().max(0.0) as usize, ((blo.y - origin.y) / CELL).ceil().max(0.0) as usize);
        let (i1, j1) = (((bhi.x - origin.x) / CELL).floor().min((w - 1) as f32), ((bhi.y - origin.y) / CELL).floor().min((h - 1) as f32));
        if i1 < 0.0 || j1 < 0.0 {
            continue;
        }
        for j in j0..=j1 as usize {
            for i in i0..=i1 as usize {
                let p = t.vertex(i, j);
                if geom::point_in_polygon(p, &outer) && !holes.iter().any(|hl| hl.len() >= 3 && geom::point_in_polygon(p, hl)) {
                    t.hts[j * w + i] = level;
                }
            }
        }
    }

    let bw = w.div_ceil(BLOCK);
    let bh = h.div_ceil(BLOCK);
    let mut block_max = vec![f32::MIN; bw * bh];
    for j in 0..h {
        for i in 0..w {
            let b = &mut block_max[(j / BLOCK) * bw + i / BLOCK];
            *b = b.max(t.hts[j * w + i]);
        }
    }
    t.block_max = block_max;
    t.bw = bw;
    let (min, max) = t.hts.iter().fold((f32::MAX, f32::MIN), |(a, b), v| (a.min(*v), b.max(*v)));
    println!("terrain {w} x {h} cells of {CELL} m, {min:.0}..{max:.0} m");
    TERRAIN.set(t).map_err(|_| "terrain already loaded".to_string())
}

/// Cuts a triangle into convex pieces over each of which the ground is a single plane, and hands
/// them to `emit` (corners in the same winding). A layer draped over these pieces, each corner at
/// `height` plus a constant, lies exactly on the ground: flat pieces spanning several cells would
/// bridge its folds, floating above the valleys and sinking into the ridges.
pub fn conform(tri: [Vec2; 3], emit: &mut dyn FnMut(&[Vec2])) {
    match TERRAIN.get() {
        Some(t) => t.conform(tri, emit, 0),
        None => emit(&tri),
    }
}

/// How far the ground may bend under a piece left whole (m).
const PLANAR_TOL: f32 = 0.02;

impl Terrain {
    fn conform(&self, tri: [Vec2; 3], emit: &mut dyn FnMut(&[Vec2]), depth: u32) {
        if self.planar_under(&tri) {
            emit(&tri);
            return;
        }
        let (lo, hi) = (tri[0].min(tri[1]).min(tri[2]), tri[0].max(tri[1]).max(tri[2]));
        if depth < 16 && (hi - lo).max_element() > 6.0 * CELL {
            // large: halve along the longest edge, so the flat parts can stay whole
            let k = (0..3).max_by(|&a, &b| {
                let la = tri[a].distance_squared(tri[(a + 1) % 3]);
                let lb = tri[b].distance_squared(tri[(b + 1) % 3]);
                la.total_cmp(&lb)
            });
            let k = k.unwrap_or(0);
            let (a, b, c) = (tri[k], tri[(k + 1) % 3], tri[(k + 2) % 3]);
            let m = (a + b) * 0.5;
            self.conform([a, m, c], emit, depth + 1);
            self.conform([m, b, c], emit, depth + 1);
            return;
        }
        // cut along the grid lines and the cells' diagonals (x - z = const in cell units)
        let fams: [fn(Vec2) -> f32; 3] = [|q| q.x, |q| q.y, |q| q.x - q.y];
        let mut polys = vec![tri.iter().map(|p| (*p - self.origin) / CELL).collect::<Vec<_>>()];
        for f in fams {
            let mut next = Vec::with_capacity(polys.len() * 2);
            for poly in polys {
                slice(poly, f, &mut next);
            }
            polys = next;
        }
        let mut world = Vec::with_capacity(8);
        for poly in polys {
            // twice the area (m²), taken about a corner: with world coordinates in the
            // thousands the products would lose whole square metres and drop real pieces
            let o = poly[0];
            let area: f32 = poly.windows(2).skip(1).map(|w| (w[0] - o).perp_dot(w[1] - o)).sum::<f32>() * CELL * CELL;
            if area.abs() > 1e-4 {
                world.clear();
                world.extend(poly.iter().map(|q| *q * CELL + self.origin));
                emit(&world);
            }
        }
    }

    /// Is the ground under (and around) the triangle one plane through its corners?
    fn planar_under(&self, tri: &[Vec2; 3]) -> bool {
        let h = tri.map(|p| self.at(p));
        let (e1, e2) = (tri[1] - tri[0], tri[2] - tri[0]);
        let det = e1.perp_dot(e2);
        if det.abs() < 1e-6 {
            return true; // degenerate: nothing to show
        }
        // gradient g with g.e1 = dh1 and g.e2 = dh2
        let (d1, d2) = (h[1] - h[0], h[2] - h[0]);
        let g = Vec2::new(d1 * e2.y - d2 * e1.y, e1.x * d2 - e2.x * d1) / det;
        let (lo, hi) = (tri[0].min(tri[1]).min(tri[2]), tri[0].max(tri[1]).max(tri[2]));
        let (c0, c1) = (((lo - self.origin) / CELL).floor(), ((hi - self.origin) / CELL).ceil());
        let (i0, j0) = (c0.x.max(0.0) as usize, c0.y.max(0.0) as usize);
        let (i1, j1) = ((c1.x.max(0.0) as usize).min(self.w - 1), (c1.y.max(0.0) as usize).min(self.h - 1));
        if (i1 + 1 - i0.min(i1 + 1)) * (j1 + 1 - j0.min(j1 + 1)) > 4096 {
            return false;
        }
        for j in j0..=j1 {
            for i in i0..=i1 {
                let p = self.vertex(i, j);
                if (self.hts[j * self.w + i] - (h[0] + g.dot(p - tri[0]))).abs() > PLANAR_TOL {
                    return false;
                }
            }
        }
        true
    }
}

/// Cuts a convex polygon along every integer level of `f` it spans.
fn slice(poly: Vec<Vec2>, f: fn(Vec2) -> f32, out: &mut Vec<Vec<Vec2>>) {
    let (mut lo, mut hi) = (f32::MAX, f32::MIN);
    for q in &poly {
        lo = lo.min(f(*q));
        hi = hi.max(f(*q));
    }
    let (k0, k1) = (lo.floor() as i64 + 1, hi.ceil() as i64 - 1);
    let mut rest = poly;
    for k in k0..=k1 {
        let k = k as f32;
        let (mut below, mut above) = (Vec::with_capacity(rest.len() + 1), Vec::with_capacity(rest.len() + 1));
        for e in 0..rest.len() {
            let (a, b) = (rest[e], rest[(e + 1) % rest.len()]);
            let (da, db) = (f(a) - k, f(b) - k);
            if da <= 0.0 {
                below.push(a);
            }
            if da >= 0.0 {
                above.push(a);
            }
            if (da < 0.0 && db > 0.0) || (da > 0.0 && db < 0.0) {
                let x = a.lerp(b, da / (da - db));
                below.push(x);
                above.push(x);
            }
        }
        if below.len() >= 3 {
            out.push(below);
        }
        rest = above;
        if rest.len() < 3 {
            return;
        }
    }
    out.push(rest);
}

/// One pass of a 3 x 3 binomial filter.
fn blur(v: &mut [f32], w: usize, h: usize) {
    let mut tmp = v.to_vec();
    for j in 0..h {
        for i in 0..w {
            let l = v[j * w + i.saturating_sub(1)];
            let r = v[j * w + (i + 1).min(w - 1)];
            tmp[j * w + i] = (l + 2.0 * v[j * w + i] + r) * 0.25;
        }
    }
    for j in 0..h {
        for i in 0..w {
            let u = tmp[j.saturating_sub(1) * w + i];
            let d = tmp[(j + 1).min(h - 1) * w + i];
            v[j * w + i] = (u + 2.0 * tmp[j * w + i] + d) * 0.25;
        }
    }
}

/// Calls `f` with the index of every grid vertex inside the triangle.
fn raster_triangle(t: &Terrain, tri: &[Vec2; 3], mut f: impl FnMut(usize)) {
    let lo = tri[0].min(tri[1]).min(tri[2]);
    let hi = tri[0].max(tri[1]).max(tri[2]);
    let area2 = (tri[1] - tri[0]).perp_dot(tri[2] - tri[0]);
    if area2.abs() < 1e-6 {
        return;
    }
    let (i0, j0) = (((lo.x - t.origin.x) / CELL).ceil().max(0.0) as usize, ((lo.y - t.origin.y) / CELL).ceil().max(0.0) as usize);
    let (i1, j1) = (((hi.x - t.origin.x) / CELL).floor().min((t.w - 1) as f32), ((hi.y - t.origin.y) / CELL).floor().min((t.h - 1) as f32));
    if i1 < 0.0 || j1 < 0.0 {
        return;
    }
    for j in j0..=j1 as usize {
        for i in i0..=i1 as usize {
            let q = t.vertex(i, j);
            let d = [0, 1, 2].map(|k| (tri[(k + 1) % 3] - tri[k]).perp_dot(q - tri[k]) * area2.signum());
            if d.iter().all(|d| *d >= 0.0) {
                f(j * t.w + i);
            }
        }
    }
}

// ---------------------------------------------------------------- ground mesh

/// The ground: the full grid (20 m) over `detail_lo..detail_hi` in chunks, and coarser cells
/// (160 m) around it reaching `reach` metres further, where heights continue from the grid's edge.
pub fn ground_meshes(renderer: &Renderer, detail_lo: Vec2, detail_hi: Vec2, reach: f32) -> Vec<GpuMesh> {
    const CHUNK: usize = 16;
    const COARSE: usize = 8;
    let (origin, gw, gh) = match TERRAIN.get() {
        Some(t) => (t.origin, t.w, t.h),
        None => (Vec2::ZERO, 0, 0),
    };
    // detailed region in whole chunks, inside the grid
    let snap = CELL * CHUNK as f32;
    let (dlo, dhi) = (((detail_lo - origin) / snap).floor() * snap + origin, ((detail_hi - origin) / snap).ceil() * snap + origin);
    let gmax = origin + Vec2::new((gw.max(1) - 1) as f32, (gh.max(1) - 1) as f32) * CELL;
    let (dlo, dhi) = if gw > 0 { (dlo.max(origin), dhi.min(gmax)) } else { (Vec2::ZERO, Vec2::ZERO) };
    // the meshes are built on all cores and uploaded in order
    let mut meshes = Vec::new();
    let mut detail_cells = Vec2::ZERO;
    if dhi.x > dlo.x && dhi.y > dlo.y {
        detail_cells = ((dhi - dlo) / CELL).round();
        let (nx, nz) = (detail_cells.x as usize, detail_cells.y as usize);
        let corners: Vec<(usize, usize)> = (0..nz).step_by(CHUNK).flat_map(|cz| (0..nx).step_by(CHUNK).map(move |cx| (cx, cz))).collect();
        meshes.extend(par::map(&corners, |&(cx, cz)| {
            let mut mb = MeshBuilder::new();
            let (sx, sz) = ((nx - cx).min(CHUNK), (nz - cz).min(CHUNK));
            let p0 = dlo + Vec2::new(cx as f32, cz as f32) * CELL;
            // skirts on the edges of the detailed region (towards the coarse cells)
            let skirts = [cz == 0, cx + sx == nx, cz + sz == nz, cx == 0];
            patch(&mut mb, p0, sx, sz, CELL, skirts);
            mb
        }));
    }
    // coarse surroundings, in blocks of COARSE x COARSE cells
    let step = CELL * COARSE as f32;
    let span = step * COARSE as f32;
    let (lo, hi) = if gw > 0 { (origin - Vec2::splat(reach), gmax + Vec2::splat(reach)) } else { (detail_lo - Vec2::splat(reach), detail_hi + Vec2::splat(reach)) };
    // align the coarse lattice with the detailed region's corner
    let base = dlo + ((lo - dlo) / span).floor() * span;
    let inside = |p: Vec2| detail_cells != Vec2::ZERO && p.x >= dlo.x - 0.5 && p.y >= dlo.y - 0.5 && p.x <= dhi.x + 0.5 && p.y <= dhi.y + 0.5;
    let mut blocks = Vec::new();
    let mut bz = base.y;
    while bz < hi.y {
        let mut bx = base.x;
        while bx < hi.x {
            blocks.push(Vec2::new(bx, bz));
            bx += span;
        }
        bz += span;
    }
    meshes.extend(par::map(&blocks, |b| {
        let mut mb = MeshBuilder::new();
        for k in 0..COARSE * COARSE {
            let p0 = *b + Vec2::new((k % COARSE) as f32, (k / COARSE) as f32) * step;
            let c = p0 + Vec2::splat(step * 0.5);
            if inside(c) {
                continue;
            }
            // skirts where the cell meets the detailed region
            let n = [c - Vec2::new(0.0, step), c + Vec2::new(step, 0.0), c + Vec2::new(0.0, step), c - Vec2::new(step, 0.0)];
            patch(&mut mb, p0, 1, 1, step, n.map(inside));
        }
        mb
    }));
    meshes.iter().filter_map(|mb| renderer.upload(mb)).collect()
}

/// A grid of `nx` x `nz` cells of size `step` from `p0`, split like the height grid, with
/// optional skirts hanging from the edges (north, east, south, west) to hide cracks against
/// neighbours of another resolution.
fn patch(mb: &mut MeshBuilder, p0: Vec2, nx: usize, nz: usize, step: f32, skirts: [bool; 4]) {
    let pt = |i: usize, j: usize| p0 + Vec2::new(i as f32, j as f32) * step;
    let y = |p: Vec2| height(p) - GROUND_SINK;
    let normal = |p: Vec2| {
        let e = step.min(CELL);
        let dx = height(p + Vec2::new(e, 0.0)) - height(p - Vec2::new(e, 0.0));
        let dz = height(p + Vec2::new(0.0, e)) - height(p - Vec2::new(0.0, e));
        Vec3::new(-dx, 2.0 * e, -dz)
    };
    let base = mb.v.len() as u32;
    for j in 0..=nz {
        for i in 0..=nx {
            let p = pt(i, j);
            mb.vert_m(Vec3::new(p.x, y(p), p.y), shade(GROUND, normal(p)), MAT_TINT, GROUND_UV);
        }
    }
    let idx = |i: usize, j: usize| base + (j * (nx + 1) + i) as u32;
    for j in 0..nz {
        for i in 0..nx {
            let (a, b, c, d) = (idx(i, j), idx(i + 1, j), idx(i + 1, j + 1), idx(i, j + 1));
            mb.i.extend_from_slice(&[a, b, c, a, c, d]);
        }
    }
    let drop = 6.0;
    let edges: [Vec<(usize, usize)>; 4] = [
        (0..=nx).map(|i| (i, 0)).collect(),
        (0..=nz).map(|j| (nx, j)).collect(),
        (0..=nx).map(|i| (i, nz)).collect(),
        (0..=nz).map(|j| (0, j)).collect(),
    ];
    for (e, on) in edges.iter().zip(skirts) {
        if !on {
            continue;
        }
        for w in e.windows(2) {
            let (p, q) = (pt(w[0].0, w[0].1), pt(w[1].0, w[1].1));
            let c = shade(GROUND, Vec3::Y);
            let (yp, yq) = (y(p), y(q));
            let k = mb.v.len() as u32;
            mb.vert_m(Vec3::new(p.x, yp, p.y), c, MAT_TINT, GROUND_UV);
            mb.vert_m(Vec3::new(q.x, yq, q.y), c, MAT_TINT, GROUND_UV);
            mb.vert_m(Vec3::new(q.x, yq - drop, q.y), c, MAT_TINT, GROUND_UV);
            mb.vert_m(Vec3::new(p.x, yp - drop, p.y), c, MAT_TINT, GROUND_UV);
            mb.i.extend_from_slice(&[k, k + 1, k + 2, k, k + 2, k + 3]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Pieces cut from a triangle cover it exactly, also far from the origin (Jamno lies 13 km
    /// out, where a careless area test dropped metre-sized pieces and left holes in the ground).
    #[test]
    fn conform_covers_the_triangle_far_out() {
        let (w, h) = (16, 16);
        let hts = (0..w * h).map(|k| ((k * 7919) % 13) as f32 * 0.5).collect();
        let t = Terrain { origin: Vec2::new(1300.0, -13300.0), w, h, hts, block_max: Vec::new(), bw: 0 };
        let area = |p: &[Vec2]| (1..p.len() - 1).map(|k| (p[k] - p[0]).perp_dot(p[k + 1] - p[0]) as f64).sum::<f64>().abs() * 0.5;
        for k in 0..200 {
            let a = Vec2::new(1340.0 + (k % 20) as f32 * 3.7, -13250.0 + (k / 20) as f32 * 4.1);
            let s = 1.0 + (k % 7) as f32 * 2.3;
            let tri = [a, a + Vec2::new(s, 0.3 * s), a + Vec2::new(0.2 * s, 0.9 * s)];
            let mut sum = 0.0;
            t.conform(tri, &mut |q: &[Vec2]| sum += area(&q.iter().map(|p| *p - a).collect::<Vec<_>>()), 0);
            let want = area(&tri.map(|p| p - a));
            assert!((sum - want).abs() < 1e-3 * want.max(1.0), "triangle {k}: pieces {sum} m², triangle {want} m²");
        }
    }
}
