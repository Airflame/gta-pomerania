//! AI traffic: cars follow the road graph, keep to the right and slow down for turns and for
//! what is in front of them.

use crate::vehicle::{lerp_angle, Kind, Vehicle};
use crate::world::World;
use macroquad::math::Vec2;
use macroquad::rand::gen_range;

/// Where a traffic car is on the road graph.
pub struct Ai {
    pub from: u32,
    pub edge: u32,
    pub next: Option<(u32, u32)>,
    pub s: f32,
    pub speed: f32,
    pub stuck: f32,
}

/// A kind of car for traffic, in a realistic mix.
pub fn random_kind() -> Kind {
    let r = gen_range(0.0f32, 1.0);
    if r < 0.34 {
        Kind::Hatchback
    } else if r < 0.62 {
        Kind::Sedan
    } else if r < 0.84 {
        Kind::Estate
    } else if r < 0.96 {
        Kind::Van
    } else {
        Kind::Bus
    }
}

impl Vehicle {
    /// AI step: follow the road graph, keep to the right, brake for vehicles ahead; `caution` is
    /// the share of the usual speed the weather allows.
    pub fn ai_step(&mut self, dt: f32, world: &World, blocked: bool, caution: f32) {
        let speed_factor = self.kind_speed_factor() * caution;
        let Some(ai) = self.ai.as_mut() else { return };
        let node = &world.nodes[ai.from as usize];
        let Some(edge) = node.edges.get(ai.edge as usize) else { return };
        let a = node.pos;
        let b = world.nodes[edge.to as usize].pos;
        let len = a.distance(b).max(0.01);

        if ai.next.is_none() {
            ai.next = choose_next(world, ai.from, edge.to);
        }
        // turn sharpness ahead
        let mut target = edge.speed * speed_factor;
        if let Some((nf, ne)) = ai.next {
            let n2 = &world.nodes[nf as usize];
            let c = world.nodes[n2.edges[ne as usize].to as usize].pos;
            let d1 = (b - a).normalize_or_zero();
            let d2 = (c - b).normalize_or_zero();
            let turn = d1.dot(d2);
            if turn < 0.85 && len - ai.s < 18.0 {
                target = target.min(4.0 + 6.0 * turn.max(0.0));
            }
        }
        if blocked {
            ai.stuck += dt;
            if ai.stuck < 6.0 {
                target = 0.0;
            }
        } else {
            ai.stuck = 0.0;
        }
        let acc = if target > ai.speed { 3.0 } else { 7.0 };
        ai.speed += (target - ai.speed).clamp(-acc * dt, acc * dt);
        ai.s += ai.speed * dt;

        let mut lane = edge.lane;
        let (mut a, mut b, mut len) = (a, b, len);
        while ai.s >= len {
            ai.s -= len;
            match ai.next.take() {
                Some((nf, ne)) => {
                    ai.from = nf;
                    ai.edge = ne;
                }
                None => {
                    // dead end: turn around if possible
                    let to = world.nodes[ai.from as usize].edges[ai.edge as usize].to;
                    let n = &world.nodes[to as usize];
                    if n.edges.is_empty() {
                        ai.s = len;
                        ai.speed = 0.0;
                        break;
                    }
                    ai.from = to;
                    ai.edge = gen_range(0, n.edges.len()) as u32;
                }
            }
            let n = &world.nodes[ai.from as usize];
            let e = &n.edges[ai.edge as usize];
            a = n.pos;
            b = world.nodes[e.to as usize].pos;
            len = a.distance(b).max(0.01);
            lane = e.lane;
            ai.next = choose_next(world, ai.from, e.to);
        }
        let d = (b - a) / len;
        let right = Vec2::new(-d.y, d.x);
        let target_pos = a + d * ai.s.min(len) + right * lane;
        // smooth follow of the lane point (rounds corners nicely)
        let k = 1.0 - (-7.0 * dt).exp();
        let new_pos = self.pos + (target_pos - self.pos) * k;
        let mv = new_pos - self.pos;
        if mv.length_squared() > 1e-6 {
            let h = mv.y.atan2(mv.x);
            self.heading = lerp_angle(self.heading, h, (10.0 * dt).min(1.0));
        }
        self.vel = mv / dt.max(1e-4);
        self.pos = new_pos;
        self.follow_ground(world, dt);
    }

    fn kind_speed_factor(&self) -> f32 {
        match self.kind {
            Kind::Bus => 0.75,
            Kind::Van => 0.9,
            _ => 1.0,
        }
    }
}

fn choose_next(world: &World, from: u32, at: u32) -> Option<(u32, u32)> {
    let n = &world.nodes[at as usize];
    let dir = (n.pos - world.nodes[from as usize].pos).normalize_or_zero();
    let mut opts: Vec<(u32, f32)> = Vec::new();
    for (k, e) in n.edges.iter().enumerate() {
        if e.to == from && n.edges.len() > 1 {
            continue;
        }
        let d2 = (world.nodes[e.to as usize].pos - n.pos).normalize_or_zero();
        let straight = dir.dot(d2);
        let w = 0.4 + (straight + 1.0) * 1.2 + e.speed * 0.08;
        opts.push((k as u32, w));
    }
    if opts.is_empty() {
        return None;
    }
    let total: f32 = opts.iter().map(|o| o.1).sum();
    let mut r = gen_range(0.0, total);
    for (k, w) in &opts {
        if r < *w {
            return Some((at, *k));
        }
        r -= w;
    }
    Some((at, opts[0].0))
}
