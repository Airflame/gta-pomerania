//! Heights of roads, railways and waterways over the terrain, and the structures that carry
//! them: bridge decks with parapets and piers, embankments on the ramps, and tunnel boxes.
//!
//! Every line follows the ground (`terrain::height`) plus an offset at each of its nodes.
//! Offsets come from the crossings OpenStreetMap marks with `bridge` and `tunnel` (and `layer`):
//! where a bridge passes over another line, or something passes over a tunnel, the upper line
//! must clear the lower one (a road, a railway, a river). The required lift spreads along the
//! network from node to node, shrinking with distance at a grade that suits the line (railways
//! climb gently, footpaths steeply), so the approaches become ramps. Tunnels themselves stay at
//! ground level: what crosses over them is raised, as with the railway embankments of Koszalin.
//! Bridge decks run straight between their nodes instead of following the ground, so a
//! viaduct spans a valley.

use crate::geom::{self, Grid};
use crate::osm::MapData;
use crate::render::{shade, MeshBuilder, MAT_GLOW};
use crate::terrain::height;
use crate::world::{hidden_tunnel, perp, rail_style, road_style, waterway_half_width, Chunks, RoadKind};
use macroquad::math::{Vec2, Vec3};
use std::collections::{HashMap, HashSet};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum LineKind {
    Road(RoadKind),
    Steps,
    Rail,
    /// waterway with its half width
    Water(f32),
}

pub struct Line {
    pub way: usize,
    pub kind: LineKind,
    /// half width of the carriageway, track bed or stream
    pub hw: f32,
    pub level: i32,
    pub bridge: bool,
    pub tunnel: bool,
}

impl Line {
    /// Rate at which a lift fades along the line (m per m).
    fn grade(&self) -> f32 {
        match self.kind {
            LineKind::Rail => 0.02,
            LineKind::Steps => 0.5,
            LineKind::Water(_) => 0.0,
            LineKind::Road(k) => match k {
                RoadKind::Major => 0.05,
                RoadKind::Minor | RoadKind::Living => 0.07,
                RoadKind::Service | RoadKind::Track | RoadKind::Pedestrian => 0.08,
                RoadKind::Cycle => 0.06,
                RoadKind::Foot => 0.1,
            },
        }
    }

    /// Height a line passing over this one needs above it (clear headroom plus the deck).
    fn clearance(&self) -> f32 {
        match self.kind {
            LineKind::Rail => 7.0,
            LineKind::Steps => 3.8,
            LineKind::Water(hw) => {
                if hw >= 5.0 {
                    2.6
                } else if hw >= 2.5 {
                    2.0
                } else if hw >= 1.2 {
                    1.5
                } else {
                    1.0
                }
            }
            LineKind::Road(k) => match k {
                RoadKind::Major => 6.0,
                RoadKind::Minor | RoadKind::Living | RoadKind::Service => 5.5,
                RoadKind::Track => 4.8,
                RoadKind::Pedestrian | RoadKind::Foot | RoadKind::Cycle => 3.8,
            },
        }
    }
}

/// Elevation along a polyline: an offset above the ground at every point; bridge segments run
/// straight between the points' elevations.
#[derive(Clone)]
pub struct Profile {
    pub off: Vec<f32>,
    pub elev: Vec<f32>,
    /// per segment: a bridge deck (straight, not following the ground)
    pub straight: Vec<bool>,
}

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

impl Profile {
    /// On the ground everywhere.
    pub fn flat(pts: &[Vec2]) -> Profile {
        Profile { off: vec![0.0; pts.len()], elev: pts.iter().map(|p| height(*p)).collect(), straight: vec![false; pts.len().saturating_sub(1)] }
    }

    /// Elevation of the centre line at `t` along segment `i`, and how much points beside it
    /// follow the ground (1: draped over the ground, 0: a level cross-section, as on a bridge).
    pub fn centre(&self, pts: &[Vec2], i: usize, t: f32) -> (f32, f32) {
        if self.straight[i] {
            return (lerp(self.elev[i], self.elev[i + 1], t), 0.0);
        }
        let o = lerp(self.off[i], self.off[i + 1], t);
        (height(pts[i].lerp(pts[i + 1], t)) + o, (1.0 - o).clamp(0.0, 1.0))
    }

    /// Elevation at `p`, a point beside the centre line at `t` along segment `i`.
    pub fn at(&self, pts: &[Vec2], i: usize, t: f32, p: Vec2) -> f32 {
        let (e, dw) = self.centre(pts, i, t);
        if dw == 0.0 {
            return e;
        }
        e + dw * (height(p) - height(pts[i].lerp(pts[i + 1], t)))
    }

    /// If segment `i` follows the ground (no deck, never lifted), its offsets at both ends:
    /// there the elevation at any point `p` is `height(p)` plus the offset lerped along it.
    pub fn ground_off(&self, i: usize) -> Option<(f32, f32)> {
        (!self.straight[i] && self.off[i] <= 0.0 && self.off[i + 1] <= 0.0).then(|| (self.off[i], self.off[i + 1]))
    }

    /// Is any part lifted off the ground?
    pub fn raised(&self) -> bool {
        self.off.iter().any(|o| *o > 0.05) || self.straight.iter().any(|s| *s)
    }
}

/// A stretch of a raised line, for finding what stands on it.
struct RaisedSeg {
    line: u32,
    a: Vec2,
    b: Vec2,
    /// elevations at the ends (a deck) or offsets above the ground (a ramp)
    ya: f32,
    yb: f32,
    straight: bool,
}

/// A place where one line passes over another.
pub struct Crossing {
    pub upper: usize,
    pub lower: usize,
    /// the lower line's segment there
    pub seg: (Vec2, Vec2),
    upper_seg: usize,
    upper_t: f32,
    lower_seg: usize,
    lower_t: f32,
}

pub struct Elevation {
    pub lines: Vec<Line>,
    line_of_way: HashMap<usize, usize>,
    pub profiles: Vec<Profile>,
    pub crossings: Vec<Crossing>,
    /// crossings per line, where it is the upper / lower one
    by_upper: Vec<Vec<usize>>,
    by_lower: Vec<Vec<usize>>,
    /// elevation of raised OSM nodes (the highest line through them)
    node_elev: HashMap<u64, f32>,
    /// the raised stretches of all lines, for `on_other`
    raised: Vec<RaisedSeg>,
    raised_grid: Grid,
}

impl Elevation {
    pub fn line_of(&self, way: usize) -> Option<usize> {
        self.line_of_way.get(&way).copied()
    }

    /// Elevation of an OSM node of the road network at `p`.
    pub fn node_elev(&self, id: u64, p: Vec2) -> f32 {
        self.node_elev.get(&id).copied().unwrap_or_else(|| height(p))
    }

    /// Margin beside the lower line's corridor that a crossing keeps free (deck, not embankment).
    const SPAN_MARGIN: f32 = 3.0;

    /// Does `p`, at height `y`, lie on the carriageway of another raised line at about that
    /// height? Parapets and guard rails are left out there: where pavements mapped as their own
    /// bridges run beside a road bridge, and where ramps meet at a junction, the railing of one
    /// would otherwise stand across the other.
    fn on_other(&self, line: usize, p: Vec2, y: f32) -> bool {
        let mut hit = false;
        self.raised_grid.query(p - Vec2::splat(Self::REACH), p + Vec2::splat(Self::REACH), |k| {
            let s = &self.raised[k as usize];
            if hit || s.line as usize == line {
                return;
            }
            let (q, t) = geom::closest_point_on_segment(p, s.a, s.b);
            if q.distance(p) > self.lines[s.line as usize].hw + 0.3 {
                return;
            }
            let e = if s.straight { lerp(s.ya, s.yb, t) } else { height(q) + lerp(s.ya, s.yb, t) };
            hit = (e - y).abs() < 1.5;
        });
        hit
    }

    /// Widest carriageway half width looked for by `on_other`.
    const REACH: f32 = 14.0;

    /// Is `p` over (or beside, within `margin` plus `SPAN_MARGIN`) the corridor of a line that
    /// `line` passes over?
    fn over_lower(&self, line: usize, p: Vec2, margin: f32) -> bool {
        self.by_upper[line].iter().any(|&c| {
            let c = &self.crossings[c];
            let (q, _) = geom::closest_point_on_segment(p, c.seg.0, c.seg.1);
            q.distance(p) < self.lines[c.lower].hw + Self::SPAN_MARGIN + margin
        })
    }
}

/// Which lines take part, how they are tagged and what kinds they are.
fn classify(data: &MapData) -> Vec<Line> {
    let mut lines = Vec::new();
    for (wi, w) in data.ways.iter().enumerate() {
        let t = &w.tags;
        let g = |k: &str| t.get(k).map(|s| s.as_str());
        let bridge = g("bridge").is_some_and(|b| b != "no");
        let (kind, hw, tunnel) = if let Some((hw, _, _, kind)) = road_style(t) {
            if hidden_tunnel(t, kind) {
                continue;
            }
            let k = if g("highway") == Some("steps") { LineKind::Steps } else { LineKind::Road(kind) };
            (k, hw, g("tunnel") == Some("yes"))
        } else if t.contains_key("railway") {
            if rail_style(t).is_none() {
                continue;
            }
            (LineKind::Rail, 1.9, false)
        } else if let Some(hw) = waterway_half_width(t) {
            (LineKind::Water(hw), hw, false)
        } else {
            continue;
        };
        let level = g("layer").and_then(|l| l.trim().parse::<i32>().ok()).unwrap_or(if bridge {
            1
        } else if tunnel {
            -1
        } else {
            0
        });
        lines.push(Line { way: wi, kind, hw, level, bridge, tunnel });
    }
    lines
}

fn intersect(p1: Vec2, p2: Vec2, p3: Vec2, p4: Vec2) -> Option<(f32, f32)> {
    let (r, s) = (p2 - p1, p4 - p3);
    let den = r.perp_dot(s);
    if den.abs() < 1e-9 {
        return None;
    }
    let t = (p3 - p1).perp_dot(s) / den;
    let u = (p3 - p1).perp_dot(r) / den;
    ((0.0..=1.0).contains(&t) && (0.0..=1.0).contains(&u)).then_some((t, u))
}

/// Works out the elevations of all roads, railways and waterways.
pub fn solve(data: &MapData) -> Elevation {
    let lines = classify(data);
    let line_of_way: HashMap<usize, usize> = lines.iter().enumerate().map(|(i, l)| (l.way, i)).collect();

    // ---- the network: OSM nodes shared by roads and railways
    let mut node_of: HashMap<u64, usize> = HashMap::new();
    let mut pos: Vec<Vec2> = Vec::new();
    let mut adj: Vec<Vec<(usize, f32)>> = Vec::new();
    let mut ids_of_line: Vec<Vec<usize>> = Vec::with_capacity(lines.len());
    for l in &lines {
        let w = &data.ways[l.way];
        let aligned = w.nodes.len() == w.pts.len();
        let mut ids = Vec::with_capacity(w.pts.len());
        for (k, p) in w.pts.iter().enumerate() {
            let id = if aligned { w.nodes[k] } else { 0 };
            let shared = id != 0 && !matches!(l.kind, LineKind::Water(_));
            let n = if shared {
                *node_of.entry(id).or_insert_with(|| {
                    pos.push(*p);
                    adj.push(Vec::new());
                    pos.len() - 1
                })
            } else {
                pos.push(*p);
                adj.push(Vec::new());
                pos.len() - 1
            };
            ids.push(n);
        }
        if !matches!(l.kind, LineKind::Water(_)) {
            for k in 0..ids.len().saturating_sub(1) {
                let (a, b) = (ids[k], ids[k + 1]);
                let decay = l.grade() * pos[a].distance(pos[b]);
                adj[a].push((b, decay));
                adj[b].push((a, decay));
            }
        }
        ids_of_line.push(ids);
    }

    // ---- crossings between bridges, tunnels and what they pass over or under
    let mut grid = Grid::new(40.0);
    let mut segs: Vec<(u32, u32)> = Vec::new();
    for (li, l) in lines.iter().enumerate() {
        let pts = &data.ways[l.way].pts;
        for k in 0..pts.len() - 1 {
            grid.insert_segment(pts[k], pts[k + 1], segs.len() as u32);
            segs.push((li as u32, k as u32));
        }
    }
    let mut crossings = Vec::new();
    let mut seen: HashSet<(usize, usize, usize, usize)> = HashSet::new();
    for (la, a) in lines.iter().enumerate() {
        if !a.bridge && !a.tunnel {
            continue;
        }
        let pa = &data.ways[a.way].pts;
        for i in 0..pa.len() - 1 {
            let (p1, p2) = (pa[i], pa[i + 1]);
            grid.query(p1.min(p2), p1.max(p2), |s| {
                let (lb, j) = segs[s as usize];
                let (lb, j) = (lb as usize, j as usize);
                if lb == la {
                    return;
                }
                let b = &lines[lb];
                let (upper, lower, us, ls) = if a.level > b.level { (la, lb, i, j) } else if b.level > a.level { (lb, la, j, i) } else { return };
                let (u, d) = (&lines[upper], &lines[lower]);
                if !(u.bridge || d.tunnel) || matches!(u.kind, LineKind::Water(_)) {
                    return;
                }
                if !seen.insert((upper, us, lower, ls)) {
                    return;
                }
                let pu = &data.ways[u.way].pts;
                let pd = &data.ways[d.way].pts;
                // lines that meet at a node are joined, not crossing
                let (iu, id) = (&ids_of_line[upper], &ids_of_line[lower]);
                if [iu[us], iu[us + 1]].iter().any(|n| *n == id[ls] || *n == id[ls + 1]) {
                    return;
                }
                if let Some((tu, td)) = intersect(pu[us], pu[us + 1], pd[ls], pd[ls + 1]) {
                    crossings.push(Crossing {
                        upper,
                        lower,
                        seg: (pd[ls], pd[ls + 1]),
                        upper_seg: us,
                        upper_t: tu,
                        lower_seg: ls,
                        lower_t: td,
                    });
                }
            });
        }
    }

    // ---- lift: requirements at nodes, spread over the network, until every crossing clears
    let n = pos.len();
    let ground: Vec<f32> = pos.iter().map(|p| height(*p)).collect();
    let mut req = vec![0f32; n];
    let mut off = vec![0f32; n];
    // What passes under something stays down there: a ramp spreading along the network (say,
    // from a slip road's bridge back to the motorway it crosses) must not lift it.
    let mut cap = vec![f32::MAX; n];
    for c in &crossings {
        let ids = &ids_of_line[c.lower];
        if !lines[c.lower].bridge {
            cap[ids[c.lower_seg]] = 0.0;
            cap[ids[c.lower_seg + 1]] = 0.0;
        }
    }
    let elev_at = |off: &[f32], li: usize, seg: usize, t: f32| -> f32 {
        let l = &lines[li];
        let ids = &ids_of_line[li];
        let (a, b) = (ids[seg], ids[seg + 1]);
        if matches!(l.kind, LineKind::Water(_)) {
            return height(pos[a].lerp(pos[b], t));
        }
        if l.bridge {
            lerp(ground[a] + off[a], ground[b] + off[b], t)
        } else {
            height(pos[a].lerp(pos[b], t)) + lerp(off[a], off[b], t)
        }
    };
    for _round in 0..6 {
        // spread
        off.copy_from_slice(&req);
        let mut stack: Vec<usize> = (0..n).filter(|k| off[*k] > 0.0).collect();
        while let Some(k) = stack.pop() {
            for &(m, decay) in &adj[k] {
                let c = (off[k] - decay).min(cap[m]);
                if c > off[m] + 0.01 {
                    off[m] = c;
                    stack.push(m);
                }
            }
        }
        let mut changed = false;
        let raise = |req: &mut [f32], li: usize, seg: usize, need: f32| {
            let ids = &ids_of_line[li];
            for k in [ids[seg], ids[seg + 1]] {
                req[k] = req[k].max(off[k] + need);
            }
        };
        for c in &crossings {
            let need = elev_at(&off, c.lower, c.lower_seg, c.lower_t) + lines[c.lower].clearance() - elev_at(&off, c.upper, c.upper_seg, c.upper_t);
            if need > 0.05 {
                raise(&mut req, c.upper, c.upper_seg, need);
                changed = true;
            }
        }
        // bridge decks stay above the ground they span
        for (li, l) in lines.iter().enumerate() {
            if !l.bridge {
                continue;
            }
            let ids = &ids_of_line[li];
            for k in 0..ids.len() - 1 {
                let (a, b) = (pos[ids[k]], pos[ids[k + 1]]);
                let len = a.distance(b);
                let steps = (len / 5.0).floor() as usize;
                let mut need = 0f32;
                for s in 1..steps {
                    let t = s as f32 / steps as f32;
                    if (t * len) < 3.0 || ((1.0 - t) * len) < 3.0 {
                        continue;
                    }
                    need = need.max(height(a.lerp(b, t)) + 0.6 - elev_at(&off, li, k, t));
                }
                if need > 0.05 {
                    raise(&mut req, li, k, need);
                    changed = true;
                }
            }
        }
        if !changed {
            break;
        }
    }

    // ---- profiles
    let mut profiles = Vec::with_capacity(lines.len());
    for (li, l) in lines.iter().enumerate() {
        let pts = &data.ways[l.way].pts;
        let ids = &ids_of_line[li];
        let water = matches!(l.kind, LineKind::Water(_));
        let mut o: Vec<f32> = ids.iter().map(|k| if water { 0.0 } else { off[*k] }).collect();
        let mut e: Vec<f32> = pts.iter().zip(&o).map(|(p, o)| height(*p) + o).collect();
        if l.bridge && pts.len() > 2 {
            // a deck spans the whole bridge: no sagging into the valley at inner nodes
            let total: f32 = pts.windows(2).map(|w| w[0].distance(w[1])).sum();
            let (e0, e1) = (e[0], *e.last().unwrap());
            let mut s = 0.0;
            for k in 0..pts.len() {
                if k > 0 {
                    s += pts[k].distance(pts[k - 1]);
                }
                let lin = lerp(e0, e1, s / total.max(1e-3));
                if lin > e[k] {
                    e[k] = lin;
                    o[k] = lin - height(pts[k]);
                }
            }
        }
        profiles.push(Profile { off: o, elev: e, straight: vec![l.bridge; pts.len().saturating_sub(1)] });
    }

    let mut by_upper = vec![Vec::new(); lines.len()];
    let mut by_lower = vec![Vec::new(); lines.len()];
    for (k, c) in crossings.iter().enumerate() {
        by_upper[c.upper].push(k);
        by_lower[c.lower].push(k);
    }
    let mut node_elev: HashMap<u64, f32> = HashMap::new();
    for (l, prof) in lines.iter().zip(&profiles) {
        let w = &data.ways[l.way];
        if w.nodes.len() != w.pts.len() || matches!(l.kind, LineKind::Water(_)) {
            continue;
        }
        for (k, id) in w.nodes.iter().enumerate() {
            if prof.off[k] > 0.05 {
                let e = node_elev.entry(*id).or_insert(f32::MIN);
                *e = e.max(prof.elev[k]);
            }
        }
    }
    let mut raised = Vec::new();
    let mut raised_grid = Grid::new(32.0);
    for (li, (l, prof)) in lines.iter().zip(&profiles).enumerate() {
        if matches!(l.kind, LineKind::Water(_)) || !prof.raised() {
            continue;
        }
        let pts = &data.ways[l.way].pts;
        for k in 0..pts.len() - 1 {
            let straight = prof.straight[k];
            if !straight && prof.off[k] <= 0.05 && prof.off[k + 1] <= 0.05 {
                continue;
            }
            let (ya, yb) = if straight { (prof.elev[k], prof.elev[k + 1]) } else { (prof.off[k], prof.off[k + 1]) };
            raised_grid.insert_segment(pts[k], pts[k + 1], raised.len() as u32);
            raised.push(RaisedSeg { line: li as u32, a: pts[k], b: pts[k + 1], ya, yb, straight });
        }
    }
    let count = profiles.iter().filter(|p| p.raised()).count();
    println!("elevation: {} lines, {} crossings, {} raised", lines.len(), crossings.len(), count);
    Elevation { lines, line_of_way, profiles, crossings, by_upper, by_lower, node_elev, raised, raised_grid }
}

// ---------------------------------------------------------------- structures

const CONCRETE: [u8; 3] = [168, 160, 172];
const CONCRETE_DARK: [u8; 3] = [118, 110, 128];
const EMBANKMENT: [u8; 3] = [92, 124, 78];

/// A low wall that stops vehicles between two heights (bridge parapets, guard rails).
pub struct Barrier {
    pub a: Vec2,
    pub b: Vec2,
    pub lo: f32,
    pub hi: f32,
}

/// Wall quad between two points, each from `y0` to `y1`, shaded for its facing.
fn wall(mb: &mut MeshBuilder, a: Vec2, b: Vec2, ya: (f32, f32), yb: (f32, f32), col: [u8; 3], facing: Vec2) {
    let c = shade(col, Vec3::new(facing.x, 0.0, facing.y));
    mb.quad([Vec3::new(a.x, ya.0, a.y), Vec3::new(b.x, yb.0, b.y), Vec3::new(b.x, yb.1, b.y), Vec3::new(a.x, ya.1, a.y)], c);
}

/// Box standing on the ground, oriented along `d`.
fn pier(mb: &mut MeshBuilder, c: Vec2, d: Vec2, along: f32, across: f32, y0: f32, y1: f32) {
    let n = perp(d);
    let corners = [c - d * along - n * across, c + d * along - n * across, c + d * along + n * across, c - d * along + n * across];
    for k in 0..4 {
        let (a, b) = (corners[k], corners[(k + 1) % 4]);
        let out = perp(b - a).normalize_or_zero() * -1.0;
        wall(mb, a, b, (y0, y1), (y0, y1), CONCRETE_DARK, out);
    }
}

/// Bridge decks, embankments and parapets along a raised line. `deck_hw` is the half width
/// of what it carries (road and pavements), `top` the height of its surface above the profile.
#[allow(clippy::too_many_arguments)]
pub fn structures(ch: &mut Chunks, elev: &Elevation, line: usize, pts: &[Vec2], deck_hw: f32, top: f32, trim: Option<[u8; 3]>, barriers: &mut Vec<Barrier>) {
    let prof = &elev.profiles[line];
    if !prof.raised() {
        return;
    }
    let deck_hw = deck_hw + 0.4;
    let mut since_pier = 10.0;
    let mut prev: Option<bool> = None;
    for i in 0..pts.len() - 1 {
        let (a, b) = (pts[i], pts[i + 1]);
        let len = a.distance(b);
        if len < 1e-3 {
            continue;
        }
        let d = (b - a) / len;
        let n = perp(d);
        let m = (len / 4.0).ceil().max(1.0) as usize;
        for k in 0..m {
            let (t0, t1) = (k as f32 / m as f32, (k + 1) as f32 / m as f32);
            let (c0, c1) = (a.lerp(b, t0), a.lerp(b, t1));
            let (e0, _) = prof.centre(pts, i, t0);
            let (e1, _) = prof.centre(pts, i, t1);
            let mid = (c0 + c1) * 0.5;
            let o = (e0 + e1) * 0.5 - height(mid);
            let deck = prof.straight[i] || (o > 0.3 && elev.over_lower(line, mid, 0.0));
            let mb = ch.raw(mid);
            if deck {
                let (y0, y1) = (e0 + top, e1 + top);
                for s in [-1.0f32, 1.0] {
                    let (p0, p1) = (c0 + n * s * deck_hw, c1 + n * s * deck_hw);
                    if railing_blocked(elev, line, [p0, p1], (y0, y1)) {
                        // another deck carries on beside this one: just the slab edge
                        wall(mb, p0, p1, (e0 - 0.9, y0 - 0.04), (e1 - 0.9, y1 - 0.04), CONCRETE, n * s);
                        continue;
                    }
                    // slab edge and parapet
                    wall(mb, p0, p1, (e0 - 0.9, y0 + 1.0), (e1 - 0.9, y1 + 1.0), CONCRETE, n * s);
                    let (q0, q1) = (p0 - n * s * 0.3, p1 - n * s * 0.3);
                    wall(mb, q0, q1, (y0 - 0.05, y0 + 1.0), (y1 - 0.05, y1 + 1.0), CONCRETE, -n * s);
                    mb.quad([Vec3::new(q0.x, y0 + 1.0, q0.y), Vec3::new(q1.x, y1 + 1.0, q1.y), Vec3::new(p1.x, y1 + 1.0, p1.y), Vec3::new(p0.x, y0 + 1.0, p0.y)], shade(CONCRETE, Vec3::Y));
                    if let Some(col) = trim {
                        let (r0, r1) = (p0 - n * s * 0.12, p1 - n * s * 0.12);
                        let (u0, u1) = (p0 - n * s * 0.18, p1 - n * s * 0.18);
                        mb.quad_m(
                            [Vec3::new(u0.x, y0 + 1.02, u0.y), Vec3::new(u1.x, y1 + 1.02, u1.y), Vec3::new(r1.x, y1 + 1.02, r1.y), Vec3::new(r0.x, y0 + 1.02, r0.y)],
                            [col; 4],
                            MAT_GLOW,
                        );
                    }
                    barriers.push(Barrier { a: q0, b: q1, lo: e0.min(e1) - 0.6, hi: e0.max(e1) + 1.4 });
                }
                // deck top under the road (beyond its edges) and the soffit
                let (l0, l1, r0, r1) = (c0 - n * deck_hw, c1 - n * deck_hw, c1 + n * deck_hw, c0 + n * deck_hw);
                mb.quad([Vec3::new(l0.x, y0 - 0.04, l0.y), Vec3::new(l1.x, y1 - 0.04, l1.y), Vec3::new(r0.x, y1 - 0.04, r0.y), Vec3::new(r1.x, y0 - 0.04, r1.y)], shade(CONCRETE_DARK, Vec3::Y));
                mb.quad([Vec3::new(l0.x, e0 - 0.9, l0.y), Vec3::new(l1.x, e1 - 0.9, l1.y), Vec3::new(r0.x, e1 - 0.9, r0.y), Vec3::new(r1.x, e0 - 0.9, r1.y)], shade(CONCRETE_DARK, -Vec3::Y));
                // piers where the deck is high enough, not standing in what passes below
                since_pier += len / m as f32;
                let ground = height(mid);
                if since_pier > 22.0 && o > 2.6 && !elev.over_lower(line, mid, -1.5) {
                    since_pier = 0.0;
                    pier(mb, mid, d, 0.7, deck_hw * 0.7, ground - 0.5, (e0 + e1) * 0.5 - 0.85);
                }
            } else if o > 0.25 && !elev.over_lower(line, mid, 1.6 * o) {
                // embankment: grassy slopes down to the ground
                for s in [-1.0f32, 1.0] {
                    let (p0, p1) = (c0 + n * s * deck_hw, c1 + n * s * deck_hw);
                    let (o0, o1) = ((e0 - height(c0)).max(0.0), (e1 - height(c1)).max(0.0));
                    let (q0, q1) = (p0 + n * s * (1.6 * o0 + 0.3), p1 + n * s * (1.6 * o1 + 0.3));
                    let nrm = Vec3::new(n.x * s, 1.6, n.y * s);
                    mb.quad(
                        [Vec3::new(p0.x, e0 + top - 0.06, p0.y), Vec3::new(p1.x, e1 + top - 0.06, p1.y), Vec3::new(q1.x, height(q1) - 0.4, q1.y), Vec3::new(q0.x, height(q0) - 0.4, q0.y)],
                        shade(EMBANKMENT, nrm),
                    );
                    if o > 1.5 && !railing_blocked(elev, line, [p0, p1], (e0 + top, e1 + top)) {
                        // guard rail
                        let (g0, g1) = (p0 - n * s * 0.2, p1 - n * s * 0.2);
                        wall(mb, g0, g1, (e0 + top + 0.45, e0 + top + 0.8), (e1 + top + 0.45, e1 + top + 0.8), [196, 196, 206], n * s);
                        barriers.push(Barrier { a: g0, b: g1, lo: e0.min(e1) - 0.6, hi: e0.max(e1) + 1.4 });
                    }
                }
            }
            // abutment where a deck meets an embankment
            let here = deck;
            if prev.is_some_and(|was| was != here) {
                let o0 = e0 - height(c0);
                if o0 > 0.25 {
                    abutment(mb, c0, n, deck_hw, e0 + top, o0);
                }
            }
            prev = Some(here);
        }
    }
}

/// Would a railing from `p[0]` to `p[1]` (at heights `y`) stand on another raised line?
fn railing_blocked(elev: &Elevation, line: usize, p: [Vec2; 2], y: (f32, f32)) -> bool {
    [(p[0], y.0), ((p[0] + p[1]) * 0.5, (y.0 + y.1) * 0.5), (p[1], y.1)].iter().any(|&(q, h)| elev.on_other(line, q, h))
}

fn abutment(mb: &mut MeshBuilder, c: Vec2, n: Vec2, hw: f32, y: f32, o: f32) {
    let w = hw + 1.6 * o + 0.3;
    let (l, r) = (c - n * hw, c + n * hw);
    let (lo, ro) = (c - n * w, c + n * w);
    let col = shade(CONCRETE, Vec3::new(n.y, 0.0, -n.x));
    mb.quad([Vec3::new(lo.x, height(lo) - 0.5, lo.y), Vec3::new(ro.x, height(ro) - 0.5, ro.y), Vec3::new(r.x, y, r.y), Vec3::new(l.x, y, l.y)], col);
}

/// The walls and roof of a tunnel under raised lines.
pub fn tunnel(ch: &mut Chunks, elev: &Elevation, line: usize, pts: &[Vec2], hw: f32, light: [u8; 3]) {
    let crossings = &elev.by_lower[line];
    if crossings.is_empty() {
        return;
    }
    let prof = &elev.profiles[line];
    // the roof is just under the lowest deck above
    let roof = crossings
        .iter()
        .map(|&c| {
            let c = &elev.crossings[c];
            let pu = &elev.profiles[c.upper];
            pu.elev[c.upper_seg] + (pu.elev[c.upper_seg + 1] - pu.elev[c.upper_seg]) * c.upper_t
        })
        .fold(f32::MAX, f32::min)
        - 1.05;
    let w = hw + 0.6;
    for i in 0..pts.len() - 1 {
        let (a, b) = (pts[i], pts[i + 1]);
        let len = a.distance(b);
        if len < 1e-3 {
            continue;
        }
        let n = perp((b - a) / len);
        let m = (len / 6.0).ceil().max(1.0) as usize;
        for k in 0..m {
            let (t0, t1) = (k as f32 / m as f32, (k + 1) as f32 / m as f32);
            let (c0, c1) = (a.lerp(b, t0), a.lerp(b, t1));
            let (e0, _) = prof.centre(pts, i, t0);
            let (e1, _) = prof.centre(pts, i, t1);
            if roof < e0.max(e1) + 3.0 {
                continue;
            }
            let mb = ch.raw((c0 + c1) * 0.5);
            for s in [-1.0f32, 1.0] {
                let (p0, p1) = (c0 + n * s * w, c1 + n * s * w);
                wall(mb, p0, p1, (e0 - 0.3, roof), (e1 - 0.3, roof), CONCRETE_DARK, -n * s);
                // a strip of light along each wall
                let (l0, l1) = (p0 - n * s * 0.05, p1 - n * s * 0.05);
                let y = roof - 0.6;
                mb.quad_m([Vec3::new(l0.x, y, l0.y), Vec3::new(l1.x, y, l1.y), Vec3::new(l1.x, y + 0.12, l1.y), Vec3::new(l0.x, y + 0.12, l0.y)], [light; 4], MAT_GLOW);
            }
            let (l0, l1, r1, r0) = (c0 - n * w, c1 - n * w, c1 + n * w, c0 + n * w);
            mb.quad([Vec3::new(l0.x, roof, l0.y), Vec3::new(l1.x, roof, l1.y), Vec3::new(r1.x, roof, r1.y), Vec3::new(r0.x, roof, r0.y)], shade(CONCRETE_DARK, -Vec3::Y));
        }
    }
}
