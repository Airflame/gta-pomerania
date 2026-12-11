//! The jet and the flying saucer: their models, lights and shadows, and the saucer's tractor
//! beam, which lifts cars off the road into its hold.

use crate::render::{shade, GpuMesh, MeshBuilder, Renderer, MAT_ADD_TINT, MAT_GLOW, MAT_PLAIN, MAT_TINT};
use crate::vehicle::{Cargo, Kind, Vehicle, GLASS, SHADOW, TRIM, TYRE};
use macroquad::math::{Vec2, Vec3};
use std::f32::consts::TAU;

/// Height of a saucer's beam emitter above its `y`, m.
pub const BELLY: f32 = 1.2;
/// radius of the tractor beam at the emitter, m
pub const BEAM_TOP: f32 = 1.5;
/// radius of the tractor beam at the ground (and how far from its axis it catches cars), m
pub const BEAM_RADIUS: f32 = 5.0;
/// how far down the beam reaches, m
pub const BEAM_RANGE: f32 = 90.0;
/// a saucer has to be this high to drop a car out of its hold, m
const DROP_ALT: f32 = 6.0;

/// Triangle with its face shading baked; `out` is any direction on its outer side.
fn tri_s(mb: &mut MeshBuilder, a: Vec3, b: Vec3, c: Vec3, col: [u8; 3], mat: u8, out: Vec3) {
    let n = (b - a).cross(c - a).normalize_or_zero();
    let n = if n.dot(out) < 0.0 { -n } else { n };
    mb.tri_m(a, b, c, shade(col, n), mat);
}

/// Quad (corners in order around it) with its face shading baked.
fn quad_s(mb: &mut MeshBuilder, p: [Vec3; 4], col: [u8; 3], mat: u8, out: Vec3) {
    let n = (p[1] - p[0]).cross(p[2] - p[0]).normalize_or_zero();
    let n = if n.dot(out) < 0.0 { -n } else { n };
    let c = shade(col, n);
    mb.quad_m(p, [c; 4], mat);
}

/// Surface of revolution about the y axis through the (radius, height) points of `profile`,
/// shaded outwards from `centre` (the middle of the body it belongs to).
fn lathe(mb: &mut MeshBuilder, profile: &[(f32, f32)], n: usize, col: [u8; 3], mat: u8, centre: f32) {
    let pt = |k: usize, (r, y): (f32, f32)| {
        let a = k as f32 / n as f32 * TAU;
        Vec3::new(a.cos() * r, y, a.sin() * r)
    };
    for w in profile.windows(2) {
        for k in 0..n {
            let q = [pt(k, w[0]), pt(k + 1, w[0]), pt(k + 1, w[1]), pt(k, w[1])];
            let mid = (q[0] + q[1] + q[2] + q[3]) * 0.25;
            let out = mid - Vec3::new(0.0, centre, 0.0);
            if q[2].distance_squared(q[3]) < 1e-8 {
                tri_s(mb, q[0], q[1], q[2], col, mat, out);
            } else if q[0].distance_squared(q[1]) < 1e-8 {
                tri_s(mb, q[0], q[2], q[3], col, mat, out);
            } else {
                quad_s(mb, q, col, mat, out);
            }
        }
    }
}

/// Box spanning `a`..`b` on z for the side `side` (-1 left, +1 right) of the centre line.
fn side_box(mb: &mut MeshBuilder, x: (f32, f32), y: (f32, f32), z: (f32, f32), side: f32, col: [u8; 3], tint: bool) {
    let (z0, z1) = (side * z.0, side * z.1);
    mb.cuboid(Vec3::new(x.0, y.0, z0.min(z1)), Vec3::new(x.1, y.1, z0.max(z1)), col, tint);
}

// ---------------------------------------------------------------------------------------------
// Jet

/// Wing outline on one side (+z): root front, root back, tip back, tip front.
const JET_WING: [(f32, f32); 4] = [(1.2, 0.75), (-4.4, 0.75), (-4.9, 4.7), (-3.7, 4.7)];
/// Tailplane outline on one side, as the wing.
const JET_TAILPLANE: [(f32, f32); 4] = [(-4.0, 0.75), (-5.9, 0.75), (-6.1, 2.7), (-5.2, 2.7)];
/// Exhaust nozzles: centres across, height of their axis.
const JET_NOZZLES: [f32; 2] = [-0.42, 0.42];
const JET_NOZZLE_Y: f32 = 1.4;
const JET_NOZZLE_X: f32 = -6.0;

/// Twin-engined delta-wing jet, wheels at y = 0, nose along +x.
pub fn build_jet(r: &Renderer) -> GpuMesh {
    let mut mb = MeshBuilder::new();
    let paint = [235, 235, 235];
    let pale = [208, 210, 218];
    let strut = [196, 196, 204];
    // fuselage, the spine behind the canopy and the pointed nose
    mb.cuboid(Vec3::new(-5.4, 0.95, -0.75), Vec3::new(3.4, 1.95, 0.75), paint, true);
    mb.cuboid(Vec3::new(-4.9, 1.95, -0.35), Vec3::new(1.0, 2.2, 0.35), paint, true);
    let tip = Vec3::new(6.4, 1.3, 0.0);
    let ring = [Vec3::new(3.4, 0.95, -0.75), Vec3::new(3.4, 0.95, 0.75), Vec3::new(3.4, 1.95, 0.75), Vec3::new(3.4, 1.95, -0.75)];
    for k in 0..4 {
        let (a, b) = (ring[k], ring[(k + 1) % 4]);
        tri_s(&mut mb, a, b, tip, paint, MAT_TINT, (a + b) * 0.5 - Vec3::new(3.4, 1.45, 0.0));
    }
    // bubble canopy with a sloped windscreen
    mb.cuboid(Vec3::new(1.0, 1.95, -0.42), Vec3::new(2.6, 2.45, 0.42), GLASS, false);
    let (zl, zr) = (-0.42, 0.42);
    quad_s(&mut mb, [Vec3::new(2.6, 2.45, zl), Vec3::new(2.6, 2.45, zr), Vec3::new(3.6, 1.95, zr), Vec3::new(3.6, 1.95, zl)], GLASS, MAT_PLAIN, Vec3::new(1.0, 2.0, 0.0));
    for z in [zl, zr] {
        tri_s(&mut mb, Vec3::new(2.6, 1.95, z), Vec3::new(2.6, 2.45, z), Vec3::new(3.6, 1.95, z), GLASS, MAT_PLAIN, Vec3::Z * z);
    }
    for side in [-1.0f32, 1.0] {
        // air intakes along the sides, dark inside
        side_box(&mut mb, (-1.8, 1.6), (0.95, 1.75), (0.75, 1.2), side, paint, true);
        side_box(&mut mb, (1.6, 1.62), (1.0, 1.7), (0.78, 1.17), side, [12, 12, 16], false);
        // delta wing: top, bottom and edges of a thin slab
        let w = JET_WING.map(|(x, z)| (x, z * side));
        let top = w.map(|(x, z)| Vec3::new(x, 1.42, z));
        let bot = w.map(|(x, z)| Vec3::new(x, 1.3, z));
        quad_s(&mut mb, top, paint, MAT_TINT, Vec3::Y);
        quad_s(&mut mb, bot, paint, MAT_TINT, -Vec3::Y);
        for k in 1..4 {
            let j = (k + 1) % 4;
            let mid = (top[k] + top[j]) * 0.5;
            quad_s(&mut mb, [top[k], top[j], bot[j], bot[k]], pale, MAT_PLAIN, mid - Vec3::new(-1.6, 1.36, 0.0));
        }
        // tailplane
        let t = JET_TAILPLANE.map(|(x, z)| Vec3::new(x, 1.48, z * side));
        quad_s(&mut mb, t, pale, MAT_PLAIN, Vec3::Y);
        // twin fins, canted outwards
        let (z0, z1) = (side * 0.45, side * 1.15);
        quad_s(&mut mb, [Vec3::new(-2.9, 1.95, z0), Vec3::new(-5.4, 1.95, z0), Vec3::new(-5.7, 3.9, z1), Vec3::new(-4.7, 3.9, z1)], paint, MAT_TINT, Vec3::new(0.0, 0.3, side));
        // neon stripe above the intake
        let s0 = mb.v.len();
        side_box(&mut mb, (-4.8, 3.2), (1.8, 1.88), (0.75, 0.77), side, [0, 0, 0], false);
        for v in &mut mb.v[s0..] {
            v.col = [60, 230, 255, MAT_GLOW];
        }
    }
    // exhaust nozzles, glowing hot inside
    for z in JET_NOZZLES {
        mb.cuboid(Vec3::new(JET_NOZZLE_X, JET_NOZZLE_Y - 0.36, z - 0.36), Vec3::new(-5.4, JET_NOZZLE_Y + 0.36, z + 0.36), TRIM, false);
        mb.glow_box(Vec3::new(JET_NOZZLE_X - 0.02, JET_NOZZLE_Y - 0.25, z - 0.25), Vec3::new(JET_NOZZLE_X + 0.02, JET_NOZZLE_Y + 0.25, z + 0.25), [255, 110, 70]);
    }
    // landing gear
    mb.cuboid(Vec3::new(3.75, 0.0, -0.09), Vec3::new(4.25, 0.5, 0.09), TYRE, false);
    mb.beam(Vec3::new(4.0, 0.25, 0.0), Vec3::new(3.9, 0.96, 0.0), 0.05, strut);
    for side in [-1.0f32, 1.0] {
        let z = side * 1.1;
        mb.cuboid(Vec3::new(-1.3, 0.0, z - 0.12), Vec3::new(-0.7, 0.6, z + 0.12), TYRE, false);
        mb.beam(Vec3::new(-1.0, 0.3, z), Vec3::new(-1.0, 0.96, side * 0.85), 0.06, strut);
    }
    // navigation lights: red on the left wing tip, green on the right, white on the tail
    mb.glow_box(Vec3::new(-4.45, 1.28, -4.8), Vec3::new(-4.05, 1.44, -4.68), [255, 40, 60]);
    mb.glow_box(Vec3::new(-4.45, 1.28, 4.68), Vec3::new(-4.05, 1.44, 4.8), [60, 255, 120]);
    mb.glow_box(Vec3::new(-5.0, 2.12, -0.08), Vec3::new(-4.88, 2.3, 0.08), [255, 255, 255]);
    r.upload(&mb).unwrap()
}

/// Halos around the jet's navigation lights.
pub fn build_jet_glow(r: &Renderer) -> GpuMesh {
    let mut mb = MeshBuilder::new();
    for (c, col) in [
        (Vec3::new(-4.25, 1.36, -4.95), [150, 12, 30]),
        (Vec3::new(-4.25, 1.36, 4.95), [16, 150, 60]),
        (Vec3::new(-5.0, 2.22, 0.0), [110, 110, 110]),
    ] {
        halo(&mut mb, c, 0.6, col);
    }
    r.upload(&mb).unwrap()
}

/// Flames out of the jet's nozzles, drawn tinted by the throttle.
pub fn build_afterburner(r: &Renderer) -> GpuMesh {
    let mut mb = MeshBuilder::new();
    for z in JET_NOZZLES {
        let c = Vec3::new(JET_NOZZLE_X - 0.05, JET_NOZZLE_Y, z);
        mb.glow_fan(c, Vec3::Z * 0.5, Vec3::Y * 0.5, [255, 170, 120], MAT_ADD_TINT);
        let flame = c - Vec3::X * 1.5;
        mb.glow_fan(flame, Vec3::X * 1.6, Vec3::Y * 0.34, [255, 90, 190], MAT_ADD_TINT);
        mb.glow_fan(flame, Vec3::X * 1.6, Vec3::Z * 0.34, [255, 90, 190], MAT_ADD_TINT);
        let core = c - Vec3::X * 0.7;
        mb.glow_fan(core, Vec3::X * 0.75, Vec3::Y * 0.16, [255, 235, 210], MAT_ADD_TINT);
        mb.glow_fan(core, Vec3::X * 0.75, Vec3::Z * 0.16, [255, 235, 210], MAT_ADD_TINT);
    }
    r.upload(&mb).unwrap()
}

pub fn jet_shadow(mb: &mut MeshBuilder) {
    mb.flat_quad(Vec2::new(-6.0, -0.75), Vec2::new(4.0, -0.75), Vec2::new(4.0, 0.75), Vec2::new(-6.0, 0.75), 0.0, SHADOW);
    mb.tri(Vec3::new(4.0, 0.0, -0.75), Vec3::new(6.4, 0.0, 0.0), Vec3::new(4.0, 0.0, 0.75), SHADOW);
    for side in [-1.0f32, 1.0] {
        for outline in [JET_WING, JET_TAILPLANE] {
            let p = outline.map(|(x, z)| Vec2::new(x, z * side));
            mb.flat_quad(p[0], p[1], p[2], p[3], 0.0, SHADOW);
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Flying saucer

/// Rim lights of the saucer: how many, radius, height.
const RIM_LIGHTS: usize = 12;
const RIM_R: f32 = 4.62;
const RIM_Y: f32 = 1.65;
const RIM_COLORS: [[u8; 3]; 3] = [[255, 60, 180], [60, 240, 255], [255, 230, 80]];

fn rim_light(k: usize) -> (Vec3, [u8; 3]) {
    let a = k as f32 / RIM_LIGHTS as f32 * TAU;
    (Vec3::new(a.cos() * RIM_R, RIM_Y, a.sin() * RIM_R), RIM_COLORS[k % RIM_COLORS.len()])
}

/// Classic flying saucer: a lens-shaped hull with a band of lights around the rim, a glass dome
/// on top and the beam emitter underneath; three landing legs, the pads at y = 0.
pub fn build_saucer(r: &Renderer) -> GpuMesh {
    let mut mb = MeshBuilder::new();
    let paint = [235, 235, 235];
    let n = 24;
    let mid = 1.65;
    let belly = BELLY - 0.36;
    lathe(&mut mb, &[(1.5, belly), (2.3, 0.95), (4.0, 1.32), (4.6, 1.56)], n, paint, MAT_TINT, mid);
    lathe(&mut mb, &[(4.6, 1.56), (4.6, 1.74)], n, [54, 52, 64], MAT_PLAIN, mid);
    lathe(&mut mb, &[(4.6, 1.74), (4.0, 1.98), (2.3, 2.36)], n, paint, MAT_TINT, mid);
    lathe(&mut mb, &[(2.3, 2.36), (2.05, 2.85), (1.5, 3.25), (0.7, 3.48), (0.0, 3.52)], n, [74, 128, 158], MAT_PLAIN, 2.4);
    // the emitter, glowing underneath
    lathe(&mut mb, &[(0.0, belly - 0.01), (1.5, belly - 0.01)], n, [120, 255, 190], MAT_GLOW, mid);
    // antenna with a light on top
    mb.beam(Vec3::new(0.0, 3.5, 0.0), Vec3::new(0.0, 4.05, 0.0), 0.03, [180, 180, 190]);
    mb.glow_box(Vec3::new(-0.07, 4.02, -0.07), Vec3::new(0.07, 4.16, 0.07), [255, 60, 180]);
    for k in 0..RIM_LIGHTS {
        let (c, col) = rim_light(k);
        mb.glow_box(c - Vec3::new(0.16, 0.07, 0.16), c + Vec3::new(0.16, 0.07, 0.16), col);
    }
    // landing legs
    for k in 0..3 {
        let a = (k as f32 / 3.0 + 0.25) * TAU;
        let d = Vec3::new(a.cos(), 0.0, a.sin());
        mb.beam(d * 2.6 + Vec3::Y * 1.1, d * 3.3 + Vec3::Y * 0.1, 0.07, [150, 150, 160]);
        let p = d * 3.3;
        mb.cuboid(p - Vec3::new(0.3, 0.0, 0.3), p + Vec3::new(0.3, 0.12, 0.3), TRIM, false);
    }
    r.upload(&mb).unwrap()
}

/// Halos around the rim lights and a soft glow around the emitter.
pub fn build_saucer_glow(r: &Renderer) -> GpuMesh {
    let mut mb = MeshBuilder::new();
    for k in 0..RIM_LIGHTS {
        let (c, col) = rim_light(k);
        halo(&mut mb, c, 0.75, col.map(|v| (v as f32 * 0.6) as u8));
    }
    mb.glow_fan(Vec3::new(0.0, BELLY - 0.42, 0.0), Vec3::X * 2.4, Vec3::Z * 2.4, [40, 120, 80], MAT_ADD_TINT);
    r.upload(&mb).unwrap()
}

pub fn saucer_shadow(mb: &mut MeshBuilder) {
    let n = 20;
    for k in 0..n {
        let (a0, a1) = (k as f32 / n as f32 * TAU, (k + 1) as f32 / n as f32 * TAU);
        mb.tri(Vec3::ZERO, Vec3::new(a0.cos(), 0.0, a0.sin()) * 4.6, Vec3::new(a1.cos(), 0.0, a1.sin()) * 4.6, SHADOW);
    }
}

/// The tractor beam: a cone of light from the emitter (y = 0, radius `BEAM_TOP`) down to y = -1
/// (radius `BEAM_RADIUS`), with a pool of light where it meets the ground. Drawn scaled to the
/// height of the saucer above the ground.
pub fn build_beam(r: &Renderer) -> GpuMesh {
    let mut mb = MeshBuilder::new();
    let n = 20;
    let pt = |k: usize, rad: f32, y: f32| {
        let a = k as f32 / n as f32 * TAU;
        Vec3::new(a.cos() * rad, y, a.sin() * rad)
    };
    for (r0, r1, top, bottom) in [(BEAM_TOP, BEAM_RADIUS, [50, 170, 120], [12, 50, 36]), (0.5, 1.7, [70, 220, 160], [8, 40, 28])] {
        for k in 0..n {
            mb.quad_m([pt(k, r0, 0.0), pt(k + 1, r0, 0.0), pt(k + 1, r1, -1.0), pt(k, r1, -1.0)], [top, top, bottom, bottom], MAT_ADD_TINT);
        }
    }
    mb.glow_fan(Vec3::new(0.0, -1.0, 0.0), Vec3::X * (BEAM_RADIUS + 0.8), Vec3::Z * (BEAM_RADIUS + 0.8), [70, 210, 150], MAT_ADD_TINT);
    r.upload(&mb).unwrap()
}

/// A thin ring of light of radius 1 at y = 0, travelling up the beam.
pub fn build_beam_ring(r: &Renderer) -> GpuMesh {
    let mut mb = MeshBuilder::new();
    let n = 24;
    let pt = |k: usize, rad: f32| {
        let a = k as f32 / n as f32 * TAU;
        Vec3::new(a.cos() * rad, 0.0, a.sin() * rad)
    };
    let (k0, lit) = ([0, 0, 0], [110, 255, 200]);
    for k in 0..n {
        mb.quad_m([pt(k, 0.86), pt(k + 1, 0.86), pt(k + 1, 0.95), pt(k, 0.95)], [k0, k0, lit, lit], MAT_ADD_TINT);
        mb.quad_m([pt(k, 0.95), pt(k + 1, 0.95), pt(k + 1, 1.0), pt(k, 1.0)], [lit, lit, k0, k0], MAT_ADD_TINT);
    }
    r.upload(&mb).unwrap()
}

/// Halo of a light: three crossed fans.
fn halo(mb: &mut MeshBuilder, c: Vec3, s: f32, col: [u8; 3]) {
    mb.glow_fan(c, Vec3::X * s, Vec3::Y * s, col, MAT_ADD_TINT);
    mb.glow_fan(c, Vec3::Z * s, Vec3::Y * s, col, MAT_ADD_TINT);
    mb.glow_fan(c, Vec3::X * s, Vec3::Z * s, col, MAT_ADD_TINT);
}

// ---------------------------------------------------------------------------------------------
// The tractor beam

/// Runs the tractor beam of saucer `s` (switched on while `on`): cars under it rise towards the
/// emitter, turning slowly, and go into the hold when they reach it. A car let go falls back.
/// Returns the names of the vehicles taken into the hold this frame.
pub fn tractor_beam(vehicles: &mut Vec<Vehicle>, s: usize, on: bool, dt: f32) -> Vec<&'static str> {
    let (axis, belly) = (vehicles[s].pos, vehicles[s].y + BELLY);
    let Some(f) = vehicles[s].flight.as_mut() else { return Vec::new() };
    let rate = 3.0 * dt;
    f.beam = (f.beam + if on { rate } else { -rate }).clamp(0.0, 1.0);
    if f.beam < 0.5 || f.alt <= 0.0 {
        return Vec::new();
    }
    let pull = 1.0 - (-1.5 * dt).exp();
    let mut taken = Vec::new();
    for (i, v) in vehicles.iter_mut().enumerate() {
        let depth = belly - v.y;
        if i == s || v.kind.flies() || depth < 0.0 || depth > BEAM_RANGE || v.pos.distance(axis) > BEAM_RADIUS {
            continue;
        }
        v.ai = None;
        v.parked_time = 0.0;
        v.lifted = true;
        let rise = match v.kind {
            Kind::Bus => 2.5,
            Kind::Van => 4.0,
            _ => 6.0,
        };
        v.y += rise * dt;
        v.vy = 0.0;
        v.vel = Vec2::ZERO;
        v.steer = 0.0;
        v.pos += (axis - v.pos) * pull;
        v.heading += 0.9 * dt;
        // tumbling a little on the way up
        let wobble = ((v.y * 0.9).sin() * 0.18, (v.y * 0.6).cos() * 0.18);
        v.tilt.0 += (wobble.0 - v.tilt.0) * pull;
        v.tilt.1 += (wobble.1 - v.tilt.1) * pull;
        if v.y + 0.36 + v.kind.height() >= belly {
            taken.push(i);
        }
    }
    if taken.is_empty() {
        return Vec::new();
    }
    let cargo: Vec<Cargo> = taken.iter().map(|&i| {
        let v = &vehicles[i];
        Cargo { kind: v.kind, color: v.color, glow: v.glow }
    }).collect();
    let mut i = 0;
    vehicles.retain(|_| {
        i += 1;
        !taken.contains(&(i - 1))
    });
    let s = s - taken.iter().filter(|&&i| i < s).count();
    if let Some(f) = vehicles[s].flight.as_mut() {
        f.hold.extend_from_slice(&cargo);
    }
    cargo.iter().map(|c| c.kind.spec().name).collect()
}

/// Lets the last vehicle in the hold of saucer `s` fall out of its belly. Returns its name, or
/// why nothing was dropped.
pub fn drop_cargo(vehicles: &mut Vec<Vehicle>, s: usize) -> Result<&'static str, &'static str> {
    let v = &mut vehicles[s];
    let (pos, y, heading) = (v.pos, v.y, v.heading);
    let Some(f) = v.flight.as_mut() else { return Err("Nothing to drop") };
    if f.hold.is_empty() {
        return Err("The hold is empty: hold E over a car to beam it up");
    }
    if f.alt < DROP_ALT {
        return Err("Too low to drop anything");
    }
    let c = f.hold.pop().unwrap();
    let top = y + BELLY - 0.36 - c.kind.height() - 0.4;
    vehicles.push(Vehicle::new(c.kind, pos, top, heading, c.color, c.glow));
    Ok(c.kind.spec().name)
}
