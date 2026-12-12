//! Geometry builders: world chunks and the meshes of linear features, lamps and trees.

use crate::elevation::Profile;
use crate::geom;
use crate::render::{shade, v3, Crown, MeshBuilder, Place as MeshPlace, MAT_ADD};
use crate::terrain::{self, height, GROUND_UV};
use crate::{mielno, par};
use macroquad::math::{Vec2, Vec3};
use std::collections::HashMap;
use super::style::{pick, scale};

pub(super) const CHUNK: f32 = 256.0;

/// Mesh builders per world chunk, for opaque geometry and for the additive glow pass.
#[derive(Default)]
pub struct Chunks {
    pub(super) map: HashMap<(i32, i32), MeshBuilder>,
    pub(super) glow: HashMap<(i32, i32), MeshBuilder>,
}

impl Chunks {
    fn key(p: Vec2) -> (i32, i32) {
        ((p.x / CHUNK).floor() as i32, (p.y / CHUNK).floor() as i32)
    }
    /// Joins chunks built separately, each chunk's meshes in the order of `parts` (on all cores).
    /// Also returns the pieces, to be freed later (see `par::drop_later`).
    pub(super) fn concat(parts: Vec<Chunks>) -> (Chunks, Vec<MeshBuilder>) {
        let mut pieces = Vec::new();
        let mut join = |parts: Vec<HashMap<(i32, i32), MeshBuilder>>| {
            let mut by_key: HashMap<(i32, i32), Vec<MeshBuilder>> = HashMap::new();
            for part in parts {
                for (k, mb) in part {
                    by_key.entry(k).or_default().push(mb);
                }
            }
            let groups: Vec<_> = by_key.into_iter().collect();
            let joined = par::map(&groups, |(_, list)| {
                let mut mb = MeshBuilder::with_capacity(list.iter().map(|m| m.v.len()).sum(), list.iter().map(|m| m.i.len()).sum());
                list.iter().for_each(|m| mb.extend(m));
                mb
            });
            let keys = groups.iter().map(|g| g.0).collect::<Vec<_>>();
            pieces.extend(groups.into_iter().flat_map(|g| g.1));
            keys.into_iter().zip(joined).collect::<HashMap<_, _>>()
        };
        let (map, glow): (Vec<_>, Vec<_>) = parts.into_iter().map(|c| (c.map, c.glow)).unzip();
        let joined = Chunks { map: join(map), glow: join(glow) };
        (joined, pieces)
    }
    fn get(&mut self, p: Vec2, place: MeshPlace) -> &mut MeshBuilder {
        let mb = self.map.entry(Self::key(p)).or_default();
        mb.place = place;
        mb
    }
    /// Mesh for an object standing on the ground at `p` (heights relative to the ground).
    pub fn at(&mut self, p: Vec2) -> &mut MeshBuilder {
        self.get(p, MeshPlace::Stand(height(p)))
    }
    /// Mesh for an object lifted to height `y` (on a bridge or a ramp).
    pub fn at_y(&mut self, p: Vec2, y: f32) -> &mut MeshBuilder {
        self.get(p, MeshPlace::Lift(y))
    }
    /// Mesh for geometry with absolute heights.
    pub fn raw(&mut self, p: Vec2) -> &mut MeshBuilder {
        self.get(p, MeshPlace::Local)
    }
    /// Mesh for ground layers draped over the terrain.
    pub fn drape(&mut self, p: Vec2) -> &mut MeshBuilder {
        self.get(p, MeshPlace::Drape)
    }
    pub fn glow_at(&mut self, p: Vec2) -> &mut MeshBuilder {
        let mb = self.glow.entry(Self::key(p)).or_default();
        mb.place = MeshPlace::Stand(height(p));
        mb
    }
    pub fn glow_at_y(&mut self, p: Vec2, y: f32) -> &mut MeshBuilder {
        let mb = self.glow.entry(Self::key(p)).or_default();
        mb.place = MeshPlace::Lift(y);
        mb
    }
}

/// Street lamps along a road: pole, arm, neon head, a halo and a pool of light on the asphalt.
pub(super) fn street_lamps(ch: &mut Chunks, pts: &[Vec2], prof: &Profile, hw: f32, y: f32, spacing: f32, both_sides: bool) {
    let total: f32 = pts.windows(2).map(|w| w[0].distance(w[1])).sum();
    if total < spacing * 0.6 {
        return;
    }
    // Mielno: gold double-globe lamps, closer together
    let lux = mielno::in_resort(pts[pts.len() / 2]);
    let spacing = if lux { spacing * 0.7 } else { spacing };
    let h = geom::hash01(pts[0].x, pts[0].y, 21);
    let col = if h < 0.42 { [255, 168, 80] } else if h < 0.66 { [255, 60, 170] } else if h < 0.86 { [60, 215, 255] } else { [180, 90, 255] };
    let pole_col = [44, 38, 58];
    let mut s = spacing * 0.5;
    let mut k = 0;
    while s < total - 3.0 {
        let (p, d, i, t) = point_at_i(pts, s);
        let side = if both_sides && k % 2 == 1 { -1.0 } else { 1.0 };
        let n = perp(d) * side;
        let base = p + n * (hw + 0.7);
        let head = p + n * (hw - 1.1);
        let ph = 7.2;
        if lux {
            mielno::lamp(ch, base, head, p, d, n, hw, y);
            s += spacing;
            k += 1;
            continue;
        }
        let yb = prof.at(pts, i, t, base) + y - 0.1;
        {
            let mb = ch.at_y(base, yb);
            mb.cuboid(v3(base, 0.0) - Vec3::new(0.11, 0.0, 0.11), v3(base, ph) + Vec3::new(0.11, 0.0, 0.11), pole_col, true);
            let (lo, hi) = (base.min(head), base.max(head));
            mb.cuboid(Vec3::new(lo.x - 0.07, ph - 0.12, lo.y - 0.07), Vec3::new(hi.x + 0.07, ph, hi.y + 0.07), pole_col, true);
            mb.glow_box(v3(head, ph - 0.28) - Vec3::new(0.35, 0.0, 0.35), v3(head, ph - 0.08) + Vec3::new(0.35, 0.0, 0.35), col);
        }
        let g = ch.glow_at_y(head, yb);
        let hp = v3(head, ph - 0.25);
        let hc = scale(col, 0.55);
        g.glow_fan(hp, Vec3::X * 1.5, Vec3::Y * 1.5, hc, MAT_ADD);
        g.glow_fan(hp, Vec3::Z * 1.5, Vec3::Y * 1.5, hc, MAT_ADD);
        // the pool of light, tilted with the road
        let pool = p + n * (hw * 0.35);
        let yp = prof.at(pts, i, t, pool);
        let (wa, wc) = (9.0, (hw * 0.95 + 0.8).min(7.0));
        let rise = |q: Vec2, s2: f32| {
            let (_, _, i2, t2) = point_at_i(pts, s2.clamp(0.0, total));
            prof.at(pts, i2, t2, q) - yp
        };
        let along = Vec3::new(d.x * wa, (rise(pool + d * wa, s + wa) - rise(pool - d * wa, s - wa)) * 0.5, d.y * wa);
        let across = Vec3::new(n.x * wc, (prof.at(pts, i, t, pool + n * wc) - prof.at(pts, i, t, pool - n * wc)) * 0.5, n.y * wc);
        let g = ch.glow_at_y(pool, yp);
        g.glow_fan(v3(pool, y + 0.07), along, across, scale(col, 0.42), MAT_ADD);
        s += spacing;
        k += 1;
    }
}

/// A palm tree with a leaning, slightly curved trunk and drooping fronds.
pub fn palm(mb: &mut MeshBuilder, p: Vec2, h01: f32, h02: f32) {
    let height = 7.5 + h02 * 6.0;
    let la = h01 * std::f32::consts::TAU;
    let lean = Vec2::new(la.cos(), la.sin()) * (0.6 + h02 * 1.6);
    let trunk_col = [150, 116, 86];
    let segs = 6;
    let pt = |t: f32| v3(p + lean * (t * t), height * t);
    for i in 0..segs {
        let (t0, t1) = (i as f32 / segs as f32, (i + 1) as f32 / segs as f32);
        let (c0, c1) = (pt(t0), pt(t1));
        let (r0, r1) = (0.26 - 0.1 * t0, 0.26 - 0.1 * t1);
        let base = mb.v.len() as u32;
        for k in 0..3 {
            let a = k as f32 / 3.0 * std::f32::consts::TAU + h01;
            let o = Vec3::new(a.cos(), 0.0, a.sin());
            let col = shade(if i % 2 == 0 { trunk_col } else { [128, 98, 74] }, o);
            mb.vert(c0 + o * r0, col, true, [0.0, -1.0]);
            mb.vert(c1 + o * r1, col, true, [0.0, -1.0]);
        }
        for k in 0..3u32 {
            let (a0, a1, b0, b1) = (base + k * 2, base + k * 2 + 1, base + ((k + 1) % 3) * 2, base + ((k + 1) % 3) * 2 + 1);
            mb.i.extend_from_slice(&[a0, b0, b1, a0, b1, a1]);
        }
    }
    let top = pt(1.0);
    let greens: [[u8; 3]; 3] = [[64, 150, 82], [50, 132, 90], [82, 160, 74]];
    let crown = mb.v.len();
    let fronds = 8;
    for f in 0..fronds {
        let a = f as f32 / fronds as f32 * std::f32::consts::TAU + h02 * 5.0;
        let dir = Vec3::new(a.cos(), 0.0, a.sin());
        let side = Vec3::new(-a.sin(), 0.0, a.cos());
        let len = 3.4 + geom::hash01(p.x + f as f32, p.y, 9) * 1.4;
        let mid = top + dir * (len * 0.5) + Vec3::Y * 0.55;
        let tip = top + dir * len - Vec3::Y * (1.3 + h01);
        let w = 0.75;
        let col = greens[f % 3];
        let up = shade(col, Vec3::Y + dir * 0.3);
        let i0 = mb.vert(top, up, true, [0.0, -1.0]);
        let i1 = mb.vert(mid + side * w, up, true, [0.0, -1.0]);
        let i2 = mb.vert(mid - side * w, shade(col, Vec3::Y * 0.4 + side), true, [0.0, -1.0]);
        let i3 = mb.vert(tip, shade(col, dir), true, [0.0, -1.0]);
        mb.i.extend_from_slice(&[i0, i1, i2, i1, i3, i2]);
    }
    mb.mark_leaves(crown, Crown::Palm, h01 * 3.1 + h02);
    // coconuts
    let nut = [96, 70, 48];
    mb.cuboid(top - Vec3::new(0.32, 0.55, 0.32), top + Vec3::new(0.32, -0.05, 0.32), nut, true);
}

pub fn perp(d: Vec2) -> Vec2 {
    Vec2::new(-d.y, d.x)
}

/// Round cap at `c`; `y` gives the height at a point.
pub(super) fn disc(mb: &mut MeshBuilder, c: Vec2, r: f32, y: impl Fn(Vec2) -> f32, col: [u8; 3], mat: u8) {
    let n = 10;
    let base = mb.vert_m(v3(c, y(c)), col, mat, GROUND_UV);
    for k in 0..n {
        let a = k as f32 / n as f32 * std::f32::consts::TAU;
        let p = c + Vec2::new(a.cos(), a.sin()) * r;
        mb.vert_m(v3(p, y(p)), col, mat, GROUND_UV);
    }
    for k in 0..n as u32 {
        mb.i.extend_from_slice(&[base, base + 1 + k, base + 1 + (k + 1) % n as u32]);
    }
}

/// A triangle of a ground layer cut along the terrain's triangles (see `terrain::conform`), each
/// corner at `yf`, so that it lies exactly on the ground.
pub(super) fn conformed(mb: &mut MeshBuilder, tri: [Vec2; 3], yf: &dyn Fn(Vec2) -> f32, col: [u8; 3], mat: u8, uv: [f32; 2]) {
    // the pieces share their corners (keyed to the millimetre)
    thread_local! {
        static SEEN: std::cell::RefCell<HashMap<(i32, i32), u32>> = std::cell::RefCell::new(HashMap::new());
    }
    SEEN.with_borrow_mut(|seen| {
        seen.clear();
        let mut idx = Vec::with_capacity(8);
        terrain::conform(tri, &mut |poly: &[Vec2]| {
            idx.clear();
            for p in poly {
                let key = ((p.x * 1000.0).round() as i32, (p.y * 1000.0).round() as i32);
                let i = *seen.entry(key).or_insert_with(|| mb.vert_m(v3(*p, yf(*p)), col, mat, uv));
                if idx.last() != Some(&i) && idx.first() != Some(&i) {
                    idx.push(i);
                }
            }
            for k in 1..idx.len().saturating_sub(1) {
                mb.i.extend_from_slice(&[idx[0], idx[k], idx[k + 1]]);
            }
        });
    });
}

/// Height `y` above the ground beside segment `a`-`b` whose offsets are `off`, lerped along it.
pub(super) fn on_ground(a: Vec2, b: Vec2, off: (f32, f32), y: f32) -> impl Fn(Vec2) -> f32 {
    let d = b - a;
    let l2 = d.length_squared().max(1e-6);
    move |p: Vec2| {
        let t = ((p - a).dot(d) / l2).clamp(0.0, 1.0);
        height(p) + off.0 + (off.1 - off.0) * t + y
    }
}

/// Quad of a ground layer, heights absolute.
pub(super) fn ground_quad(mb: &mut MeshBuilder, p: [Vec3; 4], col: [u8; 3], mat: u8) {
    let base = mb.v.len() as u32;
    for q in p {
        mb.vert_m(q, col, mat, GROUND_UV);
    }
    mb.i.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
}

/// Builds a ribbon along a polyline `y` above its elevation profile, distributing segments into
/// chunks. Long segments are cut into short pieces so the ribbon follows the ground.
pub(super) fn ribbon(ch: &mut Chunks, pts: &[Vec2], prof: &Profile, hw: f32, y: f32, col: [u8; 3], caps: bool, mat: u8) {
    let n = pts.len();
    if n < 2 {
        return;
    }
    let dirs: Vec<Vec2> = (0..n - 1).map(|i| (pts[i + 1] - pts[i]).normalize_or_zero()).collect();
    let mut offs = Vec::with_capacity(n);
    let mut sharp = vec![false; n];
    for i in 0..n {
        let o = if i == 0 {
            perp(dirs[0]) * hw
        } else if i == n - 1 {
            perp(dirs[n - 2]) * hw
        } else {
            let na = perp(dirs[i - 1]);
            let nb = perp(dirs[i]);
            let m = (na + nb).normalize_or_zero();
            let c = m.dot(na);
            if c < 0.7 {
                sharp[i] = true;
            }
            if m == Vec2::ZERO { na * hw } else { m * (hw / c.max(0.5)) }
        };
        offs.push(o);
    }
    for i in 0..n - 1 {
        let (a, b) = (pts[i], pts[i + 1]);
        if a.distance_squared(b) < 1e-6 {
            continue;
        }
        let mb = ch.raw((a + b) * 0.5);
        let (la, lb, ra, rb) = (a - offs[i], b - offs[i + 1], a + offs[i], b + offs[i + 1]);
        if let Some(off) = prof.ground_off(i) {
            let yf = on_ground(a, b, off, y);
            conformed(mb, [la, lb, rb], &yf, col, mat, GROUND_UV);
            conformed(mb, [la, rb, ra], &yf, col, mat, GROUND_UV);
            continue;
        }
        let m = (a.distance(b) / 6.0).ceil().max(1.0) as usize;
        let edge = |t: f32| {
            let (l, r) = (la.lerp(lb, t), ra.lerp(rb, t));
            (v3(l, prof.at(pts, i, t, l) + y), v3(r, prof.at(pts, i, t, r) + y))
        };
        let mut prev = edge(0.0);
        for k in 1..=m {
            let next = edge(k as f32 / m as f32);
            ground_quad(mb, [prev.0, next.0, next.1, prev.1], col, mat);
            prev = next;
        }
    }
    if caps {
        for i in 0..n {
            if i == 0 || i == n - 1 || sharp[i] {
                let (s, t) = if i + 1 < n { (i, 0.0) } else { (i - 1, 1.0) };
                if pts[s].distance_squared(pts[s + 1]) < 1e-6 {
                    continue;
                }
                let mb = ch.raw(pts[i]);
                match prof.ground_off(s) {
                    Some(off) => {
                        let yf = on_ground(pts[s], pts[s + 1], off, y);
                        let ring: Vec<Vec2> = (0..10).map(|k| pts[i] + Vec2::from_angle(k as f32 / 10.0 * std::f32::consts::TAU) * hw).collect();
                        for k in 0..10 {
                            conformed(mb, [pts[i], ring[k], ring[(k + 1) % 10]], &yf, col, mat, GROUND_UV);
                        }
                    }
                    None => disc(mb, pts[i], hw, |p| prof.at(pts, s, t, p) + y, col, mat),
                }
            }
        }
    }
}

/// The asphalt of other roads at a road's junctions, where its markings stop: stretches of
/// those roads near the junctions, as bands `r` either side of a segment. A band ends square at
/// the junction node (`a`) and round elsewhere, so a side road cuts the near edge line of a
/// through road but not the far one.
#[derive(Default)]
pub(super) struct Cuts(Vec<Cut>);

struct Cut {
    a: Vec2,
    b: Vec2,
    r: f32,
}

impl Cuts {
    /// Markings stop this far short of another road's edge.
    const MARGIN: f32 = 0.3;

    /// Adds segment `a`-`b` of another road of half width `hw`, `a` being the junction node.
    pub(super) fn add(&mut self, a: Vec2, b: Vec2, hw: f32) {
        if a.distance_squared(b) > 1e-6 {
            self.0.push(Cut { a, b, r: hw + Self::MARGIN });
        }
    }

    pub(super) fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Is `p` on another road?
    pub(super) fn hits(&self, p: Vec2) -> bool {
        self.0.iter().any(|c| {
            let d = c.b - c.a;
            let t = (p - c.a).dot(d) / d.length_squared();
            t >= 0.0 && geom::closest_point_on_segment(p, c.a, c.b).0.distance_squared(p) < c.r * c.r
        })
    }

    /// Could any point within `reach` of `p` be on another road?
    fn near(&self, p: Vec2, reach: f32) -> bool {
        self.0.iter().any(|c| geom::closest_point_on_segment(p, c.a, c.b).0.distance(p) < c.r + reach)
    }

    /// The stretches of `s0`..`s1` (arc lengths, `at` giving the point there) that are not on
    /// another road, to a few millimetres.
    pub(super) fn free(&self, s0: f32, s1: f32, at: impl Fn(f32) -> Vec2, out: &mut Vec<(f32, f32)>) {
        out.clear();
        if self.is_empty() || !self.near(at((s0 + s1) * 0.5), (s1 - s0) * 0.5 + 0.1) {
            out.push((s0, s1));
            return;
        }
        // the band edge between a free and a cut sample
        let edge = |mut free: f32, mut cut: f32| {
            for _ in 0..8 {
                let m = (free + cut) * 0.5;
                if self.hits(at(m)) { cut = m } else { free = m }
            }
            free
        };
        let n = ((s1 - s0) / 0.25).ceil().max(1.0) as usize;
        let s_at = |k: usize| s0 + (s1 - s0) * k as f32 / n as f32;
        let mut start = (!self.hits(at(s0))).then_some(s0);
        let mut prev = s0;
        for k in 1..=n {
            let s = s_at(k);
            match (start, self.hits(at(s))) {
                (Some(a), true) => {
                    out.push((a, edge(prev, s)));
                    start = None;
                }
                (None, false) => start = Some(edge(s, prev)),
                _ => {}
            }
            prev = s;
        }
        if let Some(a) = start {
            out.push((a, s1));
        }
        // slivers left at a band's edge are not worth a quad
        out.retain(|(a, b)| b - a > 0.2);
    }
}

/// Dashed line along a road, `offset` to its side and `y` above it; not drawn on other roads (`cuts`).
pub(super) fn dashed(ch: &mut Chunks, pts: &[Vec2], prof: &Profile, offset: f32, y: f32, dash: f32, gap: f32, col: [u8; 3], mat: u8, cuts: &Cuts) {
    let total: f32 = pts.windows(2).map(|w| w[0].distance(w[1])).sum();
    if total < 14.0 {
        return;
    }
    // a point of the line, `offset` to the side, at arc length s
    let at = |s: f32, side: f32| {
        let (p, d, i, t) = point_at_i(pts, s);
        let q = p + perp(d) * (offset + side);
        v3(q, prof.at(pts, i, t, q) + y)
    };
    let mid = |s: f32| {
        let (p, d) = point_at(pts, s);
        p + perp(d) * offset
    };
    let mut runs = Vec::new();
    let mut s = 4.0;
    while s + dash < total - 4.0 {
        // long dashes in pieces, so they follow the road
        let m = (dash / 5.0).ceil().max(1.0) as usize;
        let mb = ch.raw(point_at(pts, s).0);
        for k in 0..m {
            let (s0, s1) = (s + dash * k as f32 / m as f32, s + dash * (k + 1) as f32 / m as f32);
            cuts.free(s0, s1, mid, &mut runs);
            for &(s0, s1) in &runs {
                let (q0, q1) = (at(s0, -0.08), at(s1, -0.08));
                let (i0, i1) = (point_at_i(pts, s0).2, point_at_i(pts, s1).2);
                match (prof.ground_off(i0), prof.ground_off(i1)) {
                    (Some(_), Some(_)) => {
                        // offsets of a ground-following stretch are all but zero: take the dash's own
                        let o = (q0.y - height(Vec2::new(q0.x, q0.z)) + q1.y - height(Vec2::new(q1.x, q1.z))) * 0.5;
                        let yf = |p: Vec2| height(p) + o;
                        let (r0, r1) = (at(s0, 0.08), at(s1, 0.08));
                        let f = |q: Vec3| Vec2::new(q.x, q.z);
                        conformed(mb, [f(q0), f(q1), f(r1)], &yf, col, mat, GROUND_UV);
                        conformed(mb, [f(q0), f(r1), f(r0)], &yf, col, mat, GROUND_UV);
                    }
                    _ => ground_quad(mb, [q0, q1, at(s1, 0.08), at(s0, 0.08)], col, mat),
                }
            }
        }
        s += dash + gap;
    }
}

pub fn point_at(pts: &[Vec2], s: f32) -> (Vec2, Vec2) {
    let (p, d, _, _) = point_at_i(pts, s);
    (p, d)
}

/// Point and direction at arc length `s`, with the segment index and the fraction along it.
pub fn point_at_i(pts: &[Vec2], s: f32) -> (Vec2, Vec2, usize, f32) {
    let mut acc = 0.0;
    for (i, w) in pts.windows(2).enumerate() {
        let l = w[0].distance(w[1]);
        if acc + l >= s && l > 0.0 {
            let d = (w[1] - w[0]) / l;
            let f = ((s - acc) / l).clamp(0.0, 1.0);
            return (w[0] + d * (s - acc).max(0.0), d, i, f);
        }
        acc += l;
    }
    let n = pts.len();
    (pts[n - 1], (pts[n - 1] - pts[n - 2]).normalize_or_zero(), n - 2, 1.0)
}

pub(super) fn tree(mb: &mut MeshBuilder, p: Vec2, h01: f32, h02: f32) {
    // species: conifer, birch (white trunk), poplar (tall and narrow), broadleaf
    let conifer = h01 < 0.4;
    let birch = !conifer && h01 < 0.52;
    let poplar = !conifer && !birch && h01 < 0.6;
    let height = if poplar { 14.0 + h02 * 8.0 } else if birch { 8.0 + h02 * 6.0 } else { 7.0 + h02 * 9.0 };
    let trunk_col = if birch { [226, 222, 216] } else { [96, 74, 56] };
    let tr = if birch { 0.16 + h02 * 0.06 } else { 0.22 + h02 * 0.12 };
    // trunk: triangular prism
    let tb = mb.v.len() as u32;
    for k in 0..3 {
        let a = k as f32 / 3.0 * std::f32::consts::TAU + h01 * 3.0;
        let o = Vec2::new(a.cos(), a.sin()) * tr;
        let c = shade(trunk_col, Vec3::new(o.x, 0.0, o.y));
        mb.vert(v3(p + o, 0.0), c, true, [0.0, -1.0]);
        mb.vert(v3(p + o, height * 0.45), c, true, [0.0, -1.0]);
    }
    for k in 0..3u32 {
        let (a0, a1, b0, b1) = (tb + k * 2, tb + k * 2 + 1, tb + ((k + 1) % 3) * 2, tb + ((k + 1) % 3) * 2 + 1);
        mb.i.extend_from_slice(&[a0, b0, b1, a0, b1, a1]);
    }
    let greens: [[u8; 3]; 5] = [[58, 100, 48], [72, 112, 52], [50, 88, 46], [84, 120, 58], [64, 104, 60]];
    let mut g = pick(&greens, h02 * 0.7 + h01 * 0.3);
    if conifer {
        g = [g[0] / 2 + 15, g[1] - 10, g[2] / 2 + 20];
    } else if birch {
        g = [g[0] + 30, g[1] + 34, g[2] + 6];
    } else if h02 > 0.94 {
        g = [150, 92, 60]; // a copper beech here and there
    }
    let n = 6;
    let r = if conifer { 2.0 + h02 * 1.4 } else if poplar { 1.6 + h02 * 0.6 } else if birch { 1.8 + h02 * 1.2 } else { 2.6 + h02 * 2.4 };
    let ring_y = if conifer { height * 0.25 } else if poplar { height * 0.45 } else { height * 0.55 };
    let base = mb.v.len() as u32;
    for k in 0..n {
        let a = k as f32 / n as f32 * std::f32::consts::TAU + h02 * 2.0;
        let o = Vec2::new(a.cos(), a.sin());
        mb.vert(v3(p + o * r, ring_y), shade(g, Vec3::new(o.x, 0.3, o.y)), true, [0.0, -1.0]);
    }
    let top = mb.vert(v3(p, height), shade(g, Vec3::Y), true, [0.0, -1.0]);
    let bot_y = if conifer { height * 0.22 } else if poplar { height * 0.18 } else { height * 0.35 };
    let bot = mb.vert(v3(p, bot_y), shade(g, -Vec3::Y * 0.3 + Vec3::Y * 0.2), true, [0.0, -1.0]);
    for k in 0..n as u32 {
        let (a, b) = (base + k, base + (k + 1) % n as u32);
        mb.i.extend_from_slice(&[a, b, top, a, b, bot]);
    }
    let kind = if conifer { Crown::Conifer } else if birch || poplar { Crown::Birch } else { Crown::Broadleaf };
    mb.mark_leaves(base as usize, kind, h01 * 7.13 + h02 * 3.71);
}

#[cfg(test)]
mod tests {
    use super::*;
    use macroquad::math::Vec3;

    #[test]
    fn concat_keeps_the_order_of_the_parts() {
        let part = |y: f32| {
            let mut ch = Chunks::default();
            let mb = ch.raw(Vec2::new(10.0, 10.0));
            mb.tri(Vec3::new(0.0, y, 0.0), Vec3::new(1.0, y, 0.0), Vec3::new(0.0, y, 1.0), [1, 2, 3]);
            ch
        };
        let (joined, pieces) = Chunks::concat(vec![part(1.0), part(2.0), Chunks::default(), part(3.0)]);
        assert_eq!(pieces.len(), 3);
        assert_eq!(joined.map.len(), 1);
        let mb = joined.map.values().next().unwrap();
        assert_eq!(mb.i, vec![0, 1, 2, 3, 4, 5, 6, 7, 8]);
        let ys: Vec<f32> = mb.v.iter().step_by(3).map(|v| v.pos[1]).collect();
        assert_eq!(ys, vec![1.0, 2.0, 3.0]);
    }

    #[test]
    fn points_along_a_polyline() {
        let pts = [Vec2::ZERO, Vec2::new(10.0, 0.0), Vec2::new(10.0, 10.0)];
        assert_eq!(point_at(&pts, 5.0), (Vec2::new(5.0, 0.0), Vec2::X));
        assert_eq!(point_at(&pts, 15.0), (Vec2::new(10.0, 5.0), Vec2::Y));
        assert_eq!(perp(Vec2::X), Vec2::Y);
    }
}
