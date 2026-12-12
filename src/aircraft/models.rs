//! Models of the aircraft (in local space: +x forward, y up, z right, wheels at y = 0) and the
//! meshes drawn with them: shadows, the propeller, the jet's afterburner, the tractor beam.

use super::beam::{BEAM_RADIUS, BEAM_RANGE, BEAM_TOP, BELLY};
use super::AIRCRAFT;
use crate::render::{shade, GpuMesh, MeshBuilder, Renderer, MAT_ADD_TINT, MAT_GLOW, MAT_PLAIN, MAT_TINT};
use crate::vehicle::{Kind, Vehicle, GLASS, TRIM, TYRE};
use crate::world::World;
use macroquad::math::{Mat4, Quat, Vec2, Vec3};
use std::f32::consts::TAU;

/// Colour of the shadows of aircraft on the ground.
const SHADOW: [u8; 3] = [22, 18, 34];

/// Body of an aircraft (painted with the per-draw tint).
pub fn build_model(kind: Kind, r: &Renderer) -> GpuMesh {
    match kind {
        Kind::Jet => build_jet(r),
        Kind::Saucer => build_saucer(r),
        _ => build_plane(r),
    }
}

/// Lights of an aircraft for the additive pass (tinted, so they stay on by day, dimmer).
pub fn build_glow(kind: Kind, r: &Renderer) -> GpuMesh {
    match kind {
        Kind::Jet => build_jet_glow(r),
        Kind::Saucer => build_saucer_glow(r),
        _ => build_plane_glow(r),
    }
}

/// Flat silhouette of an aircraft, drawn on the ground below it as a shadow.
fn build_shadow(kind: Kind, r: &Renderer) -> GpuMesh {
    let mut mb = MeshBuilder::new();
    match kind {
        Kind::Jet => jet_shadow(&mut mb),
        Kind::Saucer => saucer_shadow(&mut mb),
        _ => plane_shadow(&mut mb),
    }
    r.upload(&mb).unwrap()
}

impl Vehicle {
    /// Transform of the body and its lights: a saucer spins about its axis.
    pub fn body_transform(&self) -> Mat4 {
        match &self.flight {
            Some(f) if self.kind == Kind::Saucer => self.transform() * Mat4::from_rotation_y(f.prop),
            _ => self.transform(),
        }
    }
}

/// What is drawn with the aircraft besides their bodies and lights.
pub struct Meshes {
    /// per kind of `AIRCRAFT`
    shadows: Vec<GpuMesh>,
    propeller: GpuMesh,
    afterburner: GpuMesh,
    beam: GpuMesh,
    beam_ring: GpuMesh,
}

impl Meshes {
    pub fn new(r: &Renderer) -> Meshes {
        Meshes {
            shadows: AIRCRAFT.iter().map(|k| build_shadow(*k, r)).collect(),
            propeller: build_propeller(r),
            afterburner: build_afterburner(r),
            beam: build_beam(r),
            beam_ring: build_beam_ring(r),
        }
    }

    /// Opaque pass: the turning propeller of a plane.
    pub fn draw_parts(&self, r: &Renderer, v: &Vehicle) {
        if let (Kind::Plane, Some(f)) = (v.kind, &v.flight) {
            r.draw(&self.propeller, v.transform() * Mat4::from_translation(PROP_HUB) * Mat4::from_rotation_x(f.prop), [1.0; 3]);
        }
    }

    /// Opaque pass: the shadow straight below a flying aircraft, squashed by the pitch and the bank.
    pub fn draw_shadow(&self, r: &Renderer, world: &World, v: &Vehicle) {
        let Some(f) = v.flight.as_ref().filter(|f| f.alt > 0.3 && f.alt < 150.0) else { return };
        let Some(k) = AIRCRAFT.iter().position(|k| *k == v.kind) else { return };
        let g = world.ground_y(v.pos, v.y);
        let m = Mat4::from_scale_rotation_translation(Vec3::new(f.pitch.cos(), 1.0, f.roll.cos()), Quat::from_rotation_y(-v.heading), Vec3::new(v.pos.x, g + 0.6, v.pos.y));
        r.draw(&self.shadows[k], m, [1.0; 3]);
    }

    /// Additive pass: the flames of a jet's afterburner, growing with the throttle.
    pub fn draw_lights(&self, r: &Renderer, v: &Vehicle) {
        if let (Kind::Jet, Some(f)) = (v.kind, &v.flight)
            && v.is_player
        {
            let t = f.throttle;
            let flicker = 1.0 + 0.08 * (r.time * 37.0).sin();
            r.draw(&self.afterburner, v.transform(), [(0.12 + 1.5 * t * t) * flicker; 3]);
        }
    }

    /// Additive pass: a saucer's tractor beam, a cone of light down to the ground with rings
    /// rising in it.
    pub fn draw_beam(&self, r: &Renderer, world: &World, v: &Vehicle) {
        let Some(f) = v.flight.as_ref().filter(|f| f.beam > 0.0 && f.alt > 0.0) else { return };
        let top = v.y + BELLY;
        let ground = world.ground_y(v.pos, v.y) + 0.15;
        let h = (top - ground).min(BEAM_RANGE);
        if h < 0.5 {
            return;
        }
        let k = f.beam * (1.6 + 0.15 * (r.time * 23.0).sin());
        let spin = Quat::from_rotation_y(f.prop);
        let at = |y: f32| Vec3::new(v.pos.x, y, v.pos.y);
        r.draw(&self.beam, Mat4::from_scale_rotation_translation(Vec3::new(1.0, h, 1.0), spin, at(top)), [k; 3]);
        for n in 0..4 {
            let u = (r.time * 0.45 + n as f32 * 0.25).fract();
            let rad = BEAM_RADIUS + (BEAM_TOP - BEAM_RADIUS) * u;
            let m = Mat4::from_scale_rotation_translation(Vec3::new(rad, 1.0, rad), spin, at(top - h * (1.0 - u)));
            r.draw(&self.beam_ring, m, [k * (u * std::f32::consts::PI).sin(); 3]);
        }
    }
}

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

/// Halo of a light: three crossed fans.
fn halo(mb: &mut MeshBuilder, c: Vec3, s: f32, col: [u8; 3]) {
    mb.glow_fan(c, Vec3::X * s, Vec3::Y * s, col, MAT_ADD_TINT);
    mb.glow_fan(c, Vec3::Z * s, Vec3::Y * s, col, MAT_ADD_TINT);
    mb.glow_fan(c, Vec3::X * s, Vec3::Z * s, col, MAT_ADD_TINT);
}

// ---------------------------------------------------------------------------------------------
// Prop plane

/// High-wing light aircraft, wheels at y = 0, nose along +x. The propeller is a separate mesh
/// (see `build_propeller`, mounted at `PROP_HUB`).
fn build_plane(r: &Renderer) -> GpuMesh {
    let mut mb = MeshBuilder::new();
    let paint = [235, 235, 235];
    let pale = [238, 236, 232];
    let strut = [196, 196, 204];
    // fuselage: cabin, tail cone in two steps, engine cowling, spinner
    mb.cuboid(Vec3::new(-1.6, 0.8, -0.62), Vec3::new(2.3, 2.15, 0.62), paint, true);
    mb.cuboid(Vec3::new(-3.2, 1.15, -0.45), Vec3::new(-1.6, 2.1, 0.45), paint, true);
    mb.cuboid(Vec3::new(-4.5, 1.45, -0.28), Vec3::new(-3.2, 2.05, 0.28), paint, true);
    mb.cuboid(Vec3::new(2.3, 0.95, -0.52), Vec3::new(3.3, 1.95, 0.52), paint, true);
    mb.cuboid(Vec3::new(3.3, 1.3, -0.16), Vec3::new(PROP_HUB.x, 1.6, 0.16), TRIM, false);
    // windscreen under the wing and a band of side windows
    mb.cuboid(Vec3::new(-0.4, 2.15, -0.5), Vec3::new(1.7, 2.6, 0.5), GLASS, false);
    mb.cuboid(Vec3::new(-0.7, 1.55, -0.64), Vec3::new(1.65, 2.05, 0.64), GLASS, false);
    // high wing with painted tips, struts down to the fuselage
    mb.cuboid(Vec3::new(-0.45, 2.6, -5.2), Vec3::new(1.15, 2.78, 5.2), pale, false);
    for side in [-1.0f32, 1.0] {
        mb.cuboid(Vec3::new(-0.47, 2.58, side * 4.5 - 0.02), Vec3::new(1.17, 2.8, side * 5.22), paint, true);
        mb.beam(Vec3::new(0.4, 0.95, side * 0.6), Vec3::new(0.55, 2.6, side * 2.7), 0.05, strut);
    }
    // tail: stabiliser and fin
    mb.cuboid(Vec3::new(-4.6, 1.75, -1.9), Vec3::new(-3.5, 1.86, 1.9), pale, false);
    mb.cuboid(Vec3::new(-4.65, 2.05, -0.06), Vec3::new(-3.6, 3.3, 0.06), paint, true);
    mb.cuboid(Vec3::new(-3.6, 2.05, -0.06), Vec3::new(-3.1, 2.5, 0.06), paint, true);
    // landing gear: nose wheel and the main wheels on sprung legs
    mb.cuboid(Vec3::new(2.55, 0.0, -0.08), Vec3::new(2.95, 0.4, 0.08), TYRE, false);
    mb.beam(Vec3::new(2.75, 0.2, 0.0), Vec3::new(2.7, 0.96, 0.0), 0.05, strut);
    for side in [-1.0f32, 1.0] {
        let z = side * 1.25;
        mb.cuboid(Vec3::new(-0.55, 0.0, z - 0.1), Vec3::new(-0.05, 0.5, z + 0.1), TYRE, false);
        mb.beam(Vec3::new(-0.3, 0.25, z), Vec3::new(-0.15, 0.85, side * 0.55), 0.05, strut);
    }
    // navigation lights: red on the left wing tip, green on the right, white on the tail;
    // landing light in the left wing
    mb.glow_box(Vec3::new(0.2, 2.6, -5.32), Vec3::new(0.5, 2.78, -5.2), [255, 40, 60]);
    mb.glow_box(Vec3::new(0.2, 2.6, 5.2), Vec3::new(0.5, 2.78, 5.32), [60, 255, 120]);
    mb.glow_box(Vec3::new(-4.72, 3.18, -0.08), Vec3::new(-4.6, 3.32, 0.08), [255, 255, 255]);
    mb.glow_box(Vec3::new(1.15, 2.63, -2.3), Vec3::new(1.19, 2.75, -1.8), [255, 248, 220]);
    r.upload(&mb).unwrap()
}

/// Propeller hub in plane space.
const PROP_HUB: Vec3 = Vec3::new(3.55, 1.45, 0.0);

/// Two-bladed propeller around the origin, turning about the x axis.
fn build_propeller(r: &Renderer) -> GpuMesh {
    let mut mb = MeshBuilder::new();
    mb.cuboid(Vec3::new(-0.03, -0.95, -0.09), Vec3::new(0.03, 0.95, 0.09), [34, 32, 38], false);
    mb.cuboid(Vec3::new(-0.035, 0.8, -0.095), Vec3::new(0.035, 0.95, 0.095), [250, 210, 60], false);
    mb.cuboid(Vec3::new(-0.035, -0.95, -0.095), Vec3::new(0.035, -0.8, 0.095), [250, 210, 60], false);
    r.upload(&mb).unwrap()
}

/// Halos around the navigation lights (tinted, so they stay on by day, dimmer).
fn build_plane_glow(r: &Renderer) -> GpuMesh {
    let mut mb = MeshBuilder::new();
    for (c, col) in [
        (Vec3::new(0.35, 2.69, -5.4), [150, 12, 30]),
        (Vec3::new(0.35, 2.69, 5.4), [16, 150, 60]),
        (Vec3::new(-4.7, 3.25, 0.0), [110, 110, 110]),
    ] {
        halo(&mut mb, c, 0.6, col);
    }
    r.upload(&mb).unwrap()
}

fn plane_shadow(mb: &mut MeshBuilder) {
    for (x0, x1, hw) in [(-4.5, 3.4, 0.6), (-0.45, 1.15, 5.2), (-4.6, -3.5, 1.9)] {
        mb.flat_quad(Vec2::new(x0, -hw), Vec2::new(x1, -hw), Vec2::new(x1, hw), Vec2::new(x0, hw), 0.0, SHADOW);
    }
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
fn build_jet(r: &Renderer) -> GpuMesh {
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
fn build_jet_glow(r: &Renderer) -> GpuMesh {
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
fn build_afterburner(r: &Renderer) -> GpuMesh {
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

fn jet_shadow(mb: &mut MeshBuilder) {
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
fn build_saucer(r: &Renderer) -> GpuMesh {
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
fn build_saucer_glow(r: &Renderer) -> GpuMesh {
    let mut mb = MeshBuilder::new();
    for k in 0..RIM_LIGHTS {
        let (c, col) = rim_light(k);
        halo(&mut mb, c, 0.75, col.map(|v| (v as f32 * 0.6) as u8));
    }
    mb.glow_fan(Vec3::new(0.0, BELLY - 0.42, 0.0), Vec3::X * 2.4, Vec3::Z * 2.4, [40, 120, 80], MAT_ADD_TINT);
    r.upload(&mb).unwrap()
}

fn saucer_shadow(mb: &mut MeshBuilder) {
    let n = 20;
    for k in 0..n {
        let (a0, a1) = (k as f32 / n as f32 * TAU, (k + 1) as f32 / n as f32 * TAU);
        mb.tri(Vec3::ZERO, Vec3::new(a0.cos(), 0.0, a0.sin()) * 4.6, Vec3::new(a1.cos(), 0.0, a1.sin()) * 4.6, SHADOW);
    }
}

// ---------------------------------------------------------------------------------------------
// Tractor beam

/// The tractor beam: a cone of light from the emitter (y = 0, radius `BEAM_TOP`) down to y = -1
/// (radius `BEAM_RADIUS`), with a pool of light where it meets the ground. Drawn scaled to the
/// height of the saucer above the ground.
fn build_beam(r: &Renderer) -> GpuMesh {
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
fn build_beam_ring(r: &Renderer) -> GpuMesh {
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

