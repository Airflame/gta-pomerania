//! Vehicles: low-poly models, arcade driving and flying physics and AI traffic on the road graph.

use crate::aircraft;
use crate::render::{GpuMesh, MeshBuilder, Renderer, MAT_ADD, MAT_ADD_TINT};
use crate::world::World;
use macroquad::math::{Mat4, Quat, Vec2, Vec3};
use macroquad::rand::gen_range;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Hatchback,
    Sedan,
    Estate,
    Van,
    Bus,
    Plane,
    Jet,
    Saucer,
}

pub const KINDS: [Kind; 8] = [Kind::Hatchback, Kind::Sedan, Kind::Estate, Kind::Van, Kind::Bus, Kind::Plane, Kind::Jet, Kind::Saucer];

/// What flies, in the order of the spawn menu.
pub const AIRCRAFT: [Kind; 3] = [Kind::Plane, Kind::Jet, Kind::Saucer];

pub struct Spec {
    pub length: f32,
    pub width: f32,
    pub max_speed: f32,
    pub accel: f32,
    pub wheelbase: f32,
    pub name: &'static str,
}

impl Kind {
    pub fn spec(self) -> Spec {
        match self {
            Kind::Hatchback => Spec { length: 4.0, width: 1.75, max_speed: 48.0, accel: 7.5, wheelbase: 2.5, name: "Hatchback" },
            Kind::Sedan => Spec { length: 4.7, width: 1.82, max_speed: 58.0, accel: 9.0, wheelbase: 2.8, name: "Sedan" },
            Kind::Estate => Spec { length: 4.8, width: 1.82, max_speed: 54.0, accel: 8.0, wheelbase: 2.8, name: "Estate" },
            Kind::Van => Spec { length: 5.4, width: 2.0, max_speed: 40.0, accel: 5.5, wheelbase: 3.3, name: "Van" },
            Kind::Bus => Spec { length: 12.0, width: 2.55, max_speed: 26.0, accel: 3.0, wheelbase: 6.0, name: "City bus" },
            // width is the fuselage (for collisions on the ground); the wings span 10.4 m
            Kind::Plane => Spec { length: 8.0, width: 1.4, max_speed: 75.0, accel: 9.5, wheelbase: 3.0, name: "Prop plane" },
            // the wings span 9.4 m; max_speed is where thrust and drag meet (see `Aero::drag`)
            Kind::Jet => Spec { length: 12.8, width: 1.6, max_speed: 190.0, accel: 18.0, wheelbase: 5.0, name: "Jet" },
            Kind::Saucer => Spec { length: 9.2, width: 9.2, max_speed: SAUCER_SPEED, accel: 14.0, wheelbase: 4.0, name: "Flying saucer" },
        }
    }

    /// Flight characteristics of the winged aircraft.
    pub fn aero(self) -> Aero {
        match self {
            Kind::Jet => Aero { stall: 48.0, rotate: 44.0, drag: 0.0005, bank: 1.3, turn: 3.2, pitch_rate: 1.25, nose: 6.5 },
            _ => Aero { stall: 22.0, rotate: 20.0, drag: 0.0017, bank: 1.05, turn: 1.5, pitch_rate: 1.0, nose: 3.3 },
        }
    }

    /// Anything that flies (has a `Flight` state).
    pub fn flies(self) -> bool {
        matches!(self, Kind::Plane | Kind::Jet | Kind::Saucer)
    }

    /// Eye of the cockpit camera in model space.
    pub fn cockpit(self) -> Vec3 {
        match self {
            Kind::Jet => Vec3::new(2.0, 2.6, 0.0),
            Kind::Saucer => Vec3::new(2.3, 2.75, 0.0),
            _ => Vec3::new(2.1, 2.75, 0.0),
        }
    }

    /// Roof height of the model above its wheels (roughly), m.
    pub fn height(self) -> f32 {
        match self {
            Kind::Bus => 3.05,
            Kind::Van => 2.35,
            _ => 1.5,
        }
    }
    pub fn index(self) -> usize {
        KINDS.iter().position(|k| *k == self).unwrap()
    }
}

/// Flight characteristics of a winged aircraft.
pub struct Aero {
    /// below this airspeed the wings stop carrying the plane, m/s
    pub stall: f32,
    /// airspeed at which the nose can be lifted for take-off, m/s
    pub rotate: f32,
    /// drag per airspeed squared (thrust = drag at the top speed)
    pub drag: f32,
    /// greatest bank angle, rad
    pub bank: f32,
    /// how much tighter than a real coordinated turn it turns
    pub turn: f32,
    /// pitch rate at full stick, rad/s
    pub pitch_rate: f32,
    /// from the centre to the nose (what flies into things first), m
    pub nose: f32,
}

pub const GLASS: [u8; 3] = [42, 52, 64];
pub const TYRE: [u8; 3] = [28, 28, 30];
pub const TRIM: [u8; 3] = [40, 40, 44];

/// Builds a vehicle model in local space: +x forward, y up, z right.
pub fn build_model(kind: Kind, r: &Renderer) -> GpuMesh {
    match kind {
        Kind::Plane => return build_plane(r),
        Kind::Jet => return aircraft::build_jet(r),
        Kind::Saucer => return aircraft::build_saucer(r),
        _ => {}
    }
    let s = kind.spec();
    let (l, w) = (s.length, s.width);
    let (hl, hw) = (l * 0.5, w * 0.5);
    let mut mb = MeshBuilder::new();
    let white = [235, 235, 235];
    let wheel_r = if kind == Kind::Bus { 0.5 } else { 0.33 };
    match kind {
        Kind::Bus => {
            mb.cuboid(Vec3::new(-hl, 0.35, -hw), Vec3::new(hl, 1.3, hw), white, true);
            mb.cuboid(Vec3::new(-hl + 0.1, 1.3, -hw + 0.02), Vec3::new(hl - 0.05, 2.45, hw - 0.02), GLASS, false);
            mb.cuboid(Vec3::new(-hl, 2.45, -hw), Vec3::new(hl, 3.05, hw), white, true);
            // pillars between windows
            let mut x = -hl + 1.2;
            while x < hl - 0.8 {
                mb.cuboid(Vec3::new(x, 1.3, -hw), Vec3::new(x + 0.15, 2.45, hw), white, true);
                x += 1.6;
            }
            mb.glow_box(Vec3::new(hl - 0.2, 2.5, -hw + 0.3), Vec3::new(hl + 0.03, 2.9, hw - 0.3), [255, 150, 60]);
        }
        Kind::Van => {
            mb.cuboid(Vec3::new(-hl, 0.35, -hw), Vec3::new(hl - 1.0, 2.35, hw), white, true);
            mb.cuboid(Vec3::new(hl - 1.0, 0.35, -hw), Vec3::new(hl, 1.15, hw), white, true);
            // sloped windscreen approximated with a glass block + roof lip
            mb.cuboid(Vec3::new(hl - 1.0, 1.15, -hw + 0.05), Vec3::new(hl - 0.35, 2.2, hw - 0.05), GLASS, false);
            mb.cuboid(Vec3::new(hl - 1.6, 1.3, -hw - 0.01), Vec3::new(hl - 1.0, 1.95, hw + 0.01), GLASS, false);
        }
        _ => {
            let (cab_back, cab_front, cab_top) = match kind {
                Kind::Hatchback => (-hl + 0.25, hl - 1.35, 1.48),
                Kind::Sedan => (-hl + 1.0, hl - 1.45, 1.45),
                _ => (-hl + 0.2, hl - 1.45, 1.5),
            };
            mb.cuboid(Vec3::new(-hl, 0.32, -hw), Vec3::new(hl, 0.95, hw), white, true);
            mb.cuboid(Vec3::new(cab_back, 0.95, -hw + 0.12), Vec3::new(cab_front, cab_top - 0.06, hw - 0.12), GLASS, false);
            mb.cuboid(Vec3::new(cab_back + 0.05, cab_top - 0.08, -hw + 0.14), Vec3::new(cab_front - 0.05, cab_top, hw - 0.14), white, true);
            // bumpers
            mb.cuboid(Vec3::new(hl - 0.05, 0.3, -hw + 0.05), Vec3::new(hl + 0.05, 0.5, hw - 0.05), TRIM, false);
            mb.cuboid(Vec3::new(-hl - 0.05, 0.3, -hw + 0.05), Vec3::new(-hl + 0.05, 0.5, hw - 0.05), TRIM, false);
        }
    }
    // lights
    let ly = if kind == Kind::Bus { 0.7 } else { 0.72 };
    for side in [-1.0f32, 1.0] {
        let z0 = side * (hw - 0.35);
        mb.glow_box(Vec3::new(hl - 0.02, ly, z0 - 0.18), Vec3::new(hl + 0.05, ly + 0.14, z0 + 0.18), [255, 248, 220]);
        mb.glow_box(Vec3::new(-hl - 0.05, ly, z0 - 0.2), Vec3::new(-hl + 0.02, ly + 0.14, z0 + 0.2), [255, 30, 70]);
    }
    // wheels
    let wx = s.wheelbase * 0.5;
    for x in [-wx, wx] {
        for side in [-1.0f32, 1.0] {
            let z = side * (hw - 0.12);
            mb.cuboid(Vec3::new(x - wheel_r, 0.0, z - 0.13), Vec3::new(x + wheel_r, wheel_r * 2.0, z + 0.13), TYRE, false);
        }
    }
    r.upload(&mb).unwrap()
}

/// Additive light around a vehicle: headlight beams, tail-light glow on the road and
/// underglow (the underglow is multiplied by the per-draw tint, black = off).
pub fn build_glow(kind: Kind, r: &Renderer) -> GpuMesh {
    match kind {
        Kind::Plane => return build_plane_glow(r),
        Kind::Jet => return aircraft::build_jet_glow(r),
        Kind::Saucer => return aircraft::build_saucer_glow(r),
        _ => {}
    }
    let s = kind.spec();
    let (hl, hw) = (s.length * 0.5, s.width * 0.5);
    let mut mb = MeshBuilder::new();
    let y = 0.07;
    // headlight beams
    let reach = 16.0;
    // two quads per beam: bright along the middle, fading to the sides and the far end
    let (warm, dim, k) = ([96, 84, 64], [26, 22, 18], [0, 0, 0]);
    let (near_w, far_w) = (hw - 0.2, hw + 3.5);
    mb.quad_m([Vec3::new(hl, y, -near_w), Vec3::new(hl, y, 0.0), Vec3::new(hl + reach, y, 0.0), Vec3::new(hl + reach, y, -far_w)], [dim, warm, k, k], MAT_ADD);
    mb.quad_m([Vec3::new(hl, y, 0.0), Vec3::new(hl, y, near_w), Vec3::new(hl + reach, y, far_w), Vec3::new(hl + reach, y, 0.0)], [warm, dim, k, k], MAT_ADD);
    for side in [-1.0f32, 1.0] {
        let z = side * (hw - 0.35);
        mb.glow_fan(Vec3::new(hl + 0.1, 0.79, z), Vec3::Z * 0.35, Vec3::Y * 0.25, [90, 84, 70], MAT_ADD);
        mb.glow_fan(Vec3::new(-hl - 0.08, 0.79, z), Vec3::Z * 0.32, Vec3::Y * 0.22, [90, 6, 22], MAT_ADD);
    }
    mb.glow_fan(Vec3::new(-hl - 0.6, y, 0.0), Vec3::X * 2.0, Vec3::Z * (hw + 0.4), [90, 8, 24], MAT_ADD);
    // underglow
    mb.glow_fan(Vec3::new(0.0, y, 0.0), Vec3::X * (hl + 1.4), Vec3::Z * (hw + 1.3), [200, 200, 200], MAT_ADD_TINT);
    r.upload(&mb).unwrap()
}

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
pub const PROP_HUB: Vec3 = Vec3::new(3.55, 1.45, 0.0);

/// Two-bladed propeller around the origin, turning about the x axis.
pub fn build_propeller(r: &Renderer) -> GpuMesh {
    let mut mb = MeshBuilder::new();
    mb.cuboid(Vec3::new(-0.03, -0.95, -0.09), Vec3::new(0.03, 0.95, 0.09), [34, 32, 38], false);
    mb.cuboid(Vec3::new(-0.035, 0.8, -0.095), Vec3::new(0.035, 0.95, 0.095), [250, 210, 60], false);
    mb.cuboid(Vec3::new(-0.035, -0.95, -0.095), Vec3::new(0.035, -0.8, 0.095), [250, 210, 60], false);
    r.upload(&mb).unwrap()
}

/// Colour of the shadows of aircraft on the ground.
pub const SHADOW: [u8; 3] = [22, 18, 34];

/// Flat silhouette of an aircraft, drawn on the ground below it as a shadow (None for cars).
pub fn build_shadow(kind: Kind, r: &Renderer) -> Option<GpuMesh> {
    let mut mb = MeshBuilder::new();
    match kind {
        Kind::Plane => {
            for (x0, x1, hw) in [(-4.5, 3.4, 0.6), (-0.45, 1.15, 5.2), (-4.6, -3.5, 1.9)] {
                mb.flat_quad(Vec2::new(x0, -hw), Vec2::new(x1, -hw), Vec2::new(x1, hw), Vec2::new(x0, hw), 0.0, SHADOW);
            }
        }
        Kind::Jet => aircraft::jet_shadow(&mut mb),
        Kind::Saucer => aircraft::saucer_shadow(&mut mb),
        _ => return None,
    }
    r.upload(&mb)
}

/// Halos around the navigation lights (tinted, so they stay on by day, dimmer).
fn build_plane_glow(r: &Renderer) -> GpuMesh {
    let mut mb = MeshBuilder::new();
    for (c, col) in [
        (Vec3::new(0.35, 2.69, -5.4), [150, 12, 30]),
        (Vec3::new(0.35, 2.69, 5.4), [16, 150, 60]),
        (Vec3::new(-4.7, 3.25, 0.0), [110, 110, 110]),
    ] {
        let s = 0.6;
        mb.glow_fan(c, Vec3::X * s, Vec3::Y * s, col, MAT_ADD_TINT);
        mb.glow_fan(c, Vec3::Z * s, Vec3::Y * s, col, MAT_ADD_TINT);
        mb.glow_fan(c, Vec3::X * s, Vec3::Z * s, col, MAT_ADD_TINT);
    }
    r.upload(&mb).unwrap()
}

/// On-foot character model.
pub fn build_person(r: &Renderer) -> GpuMesh {
    let mut mb = MeshBuilder::new();
    mb.cuboid(Vec3::new(-0.12, 0.0, -0.22), Vec3::new(0.12, 0.9, -0.03), [40, 48, 70], false);
    mb.cuboid(Vec3::new(-0.12, 0.0, 0.03), Vec3::new(0.12, 0.9, 0.22), [40, 48, 70], false);
    mb.cuboid(Vec3::new(-0.15, 0.9, -0.25), Vec3::new(0.15, 1.5, 0.25), [235, 235, 235], true);
    mb.cuboid(Vec3::new(-0.11, 1.52, -0.11), Vec3::new(0.11, 1.78, 0.11), [226, 186, 160], false);
    mb.cuboid(Vec3::new(-0.12, 1.74, -0.12), Vec3::new(0.12, 1.82, 0.12), [60, 40, 30], false);
    r.upload(&mb).unwrap()
}

pub struct Ai {
    pub from: u32,
    pub edge: u32,
    pub next: Option<(u32, u32)>,
    pub s: f32,
    pub speed: f32,
    pub stuck: f32,
}

pub struct Vehicle {
    pub kind: Kind,
    pub pos: Vec2,
    /// height of the wheels (the ground, a bridge, or in the air)
    pub y: f32,
    /// vertical speed while falling, m/s
    pub vy: f32,
    /// lean following the ground: nose up, right side down (rad)
    pub tilt: (f32, f32),
    pub heading: f32,
    pub vel: Vec2,
    pub steer: f32,
    pub color: [f32; 3],
    /// underglow colour (black = none)
    pub glow: [f32; 3],
    pub ai: Option<Ai>,
    pub is_player: bool,
    pub parked_time: f32,
    /// flight state (aircraft only)
    pub flight: Option<Flight>,
    /// held in a tractor beam this frame (no physics of its own)
    pub lifted: bool,
}

/// A vehicle beamed up into a flying saucer.
#[derive(Clone, Copy)]
pub struct Cargo {
    pub kind: Kind,
    pub color: [f32; 3],
    pub glow: [f32; 3],
}

/// Flight state of an aircraft.
#[derive(Default)]
pub struct Flight {
    /// height of the wheels above the ground (or road) below, m
    pub alt: f32,
    /// nose up, rad
    pub pitch: f32,
    /// right wing down, rad
    pub roll: f32,
    /// airspeed along the nose, m/s
    pub speed: f32,
    /// throttle setting 0..1
    pub throttle: f32,
    /// extra sink rate when flying below the stall speed, m/s
    pub sink: f32,
    /// propeller angle (the spin of a saucer), rad
    pub prop: f32,
    /// tractor beam strength 0..1 (saucers)
    pub beam: f32,
    /// what a saucer has beamed up
    pub hold: Vec<Cargo>,
}

impl Flight {
    /// Parks the aircraft on the ground, engine idle (a saucer keeps its hold).
    pub fn ground(&mut self) {
        *self = Flight { prop: self.prop, hold: std::mem::take(&mut self.hold), ..Default::default() };
    }
}

/// Controls of a flying saucer.
pub struct HoverInput {
    /// forward (+1) / back (-1)
    pub forward: f32,
    /// turn right (+1) / left (-1)
    pub turn: f32,
    /// up (+1) / down (-1)
    pub lift: f32,
}

pub struct FlyInput {
    /// throttle up (+1) / down (-1)
    pub throttle: f32,
    /// pull up (+1) / push the nose down (-1)
    pub pitch: f32,
    /// bank right (+1) / left (-1); nose-wheel steering on the ground
    pub roll: f32,
    /// wheel brakes
    pub brake: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FlyEvent {
    None,
    TakeOff,
    Landed,
    /// touched down too fast, too steep or banked: stopped on the spot
    HardLanding,
    /// ran into a wall on the ground at speed: stopped on the spot
    HitWall,
    /// flew into a building, a tree or a structure
    Crash,
}

const G: f32 = 9.81;
const CEILING: f32 = 900.0;
/// top speed of a flying saucer, m/s
pub const SAUCER_SPEED: f32 = 60.0;
/// above this height the plane is clear of cars, people and walls (but not of the skyline)
pub const AIRBORNE: f32 = 2.0;

pub fn forward(h: f32) -> Vec2 {
    Vec2::new(h.cos(), h.sin())
}

pub const CAR_COLORS: [[f32; 3]; 12] = [
    [1.00, 0.36, 0.66], // hot pink
    [0.20, 0.80, 0.82], // teal
    [0.95, 0.95, 0.93], // white
    [0.52, 0.76, 0.98], // baby blue
    [0.98, 0.55, 0.25], // sunset orange
    [0.58, 0.34, 0.88], // purple
    [0.10, 0.10, 0.14], // black
    [0.94, 0.86, 0.36], // lemon
    [0.86, 0.12, 0.24], // red
    [0.56, 0.92, 0.72], // mint
    [0.78, 0.79, 0.84], // silver
    [0.22, 0.32, 0.70], // royal blue
];

/// Neon underglow colours.
pub const GLOW_COLORS: [[f32; 3]; 5] = [[1.0, 0.15, 0.65], [0.1, 0.9, 1.0], [0.65, 0.25, 1.0], [0.3, 1.0, 0.5], [1.0, 0.5, 0.1]];

/// Random underglow for traffic: most cars have none (black).
pub fn random_glow() -> [f32; 3] {
    if gen_range(0.0f32, 1.0) < 0.35 { GLOW_COLORS[gen_range(0, GLOW_COLORS.len())] } else { [0.0; 3] }
}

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

pub fn random_color(kind: Kind) -> [f32; 3] {
    if kind == Kind::Bus {
        return [0.95, 0.80, 0.18];
    }
    if kind == Kind::Saucer {
        return [0.80, 0.82, 0.88];
    }
    CAR_COLORS[gen_range(0, CAR_COLORS.len())]
}

pub struct Input {
    pub throttle: f32,
    pub brake: f32,
    pub steer: f32,
    pub handbrake: bool,
}

impl Vehicle {
    /// A parked vehicle, not driven by anyone, standing at height `y`.
    pub fn new(kind: Kind, pos: Vec2, y: f32, heading: f32, color: [f32; 3], glow: [f32; 3]) -> Vehicle {
        let plane = kind.flies();
        Vehicle {
            kind,
            pos,
            y,
            vy: 0.0,
            tilt: (0.0, 0.0),
            heading,
            vel: Vec2::ZERO,
            steer: 0.0,
            color,
            // planes use the tint for their (always-on) navigation lights
            glow: if plane { [1.0; 3] } else { glow },
            ai: None,
            is_player: false,
            parked_time: 0.0,
            flight: plane.then(Flight::default),
            lifted: false,
        }
    }

    /// Height above the road (0 for anything but a flying plane).
    pub fn alt(&self) -> f32 {
        self.flight.as_ref().map(|f| f.alt).unwrap_or(0.0)
    }

    /// Model transform: position, heading and the lean on the ground or, for planes in the
    /// air, pitch and roll.
    pub fn transform(&self) -> Mat4 {
        let yaw = Quat::from_rotation_y(-self.heading);
        let (pitch, roll) = match &self.flight {
            Some(f) if f.alt > 0.0 => (f.pitch, f.roll),
            Some(f) => (self.tilt.0 + f.pitch, self.tilt.1 + f.roll),
            None => self.tilt,
        };
        Mat4::from_rotation_translation(yaw * Quat::from_rotation_z(pitch) * Quat::from_rotation_x(roll), Vec3::new(self.pos.x, self.y + 0.36, self.pos.y))
    }

    /// Transform of the body and its lights: a saucer spins about its axis.
    pub fn body_transform(&self) -> Mat4 {
        match &self.flight {
            Some(f) if self.kind == Kind::Saucer => self.transform() * Mat4::from_rotation_y(f.prop),
            _ => self.transform(),
        }
    }

    /// Keeps the wheels on what is below: the ground, a bridge or a ramp. Off an edge, the
    /// vehicle falls. Also leans it with the slope.
    pub fn follow_ground(&mut self, world: &World, dt: f32) {
        let g = world.ground_y(self.pos, self.y);
        let grounded = if self.y <= g + 0.3 && self.vy <= 0.5 {
            self.y = g;
            self.vy = 0.0;
            true
        } else {
            self.vy -= G * dt;
            self.y += self.vy * dt;
            if self.y <= g {
                self.y = g;
                self.vy = 0.0;
            }
            false
        };
        if grounded {
            let s = self.kind.spec();
            let f = forward(self.heading);
            let r = Vec2::new(-f.y, f.x);
            let (hl, hw) = (s.wheelbase * 0.5, s.width * 0.5);
            let at = |p: Vec2| world.ground_y(p, self.y);
            let pitch = ((at(self.pos + f * hl) - at(self.pos - f * hl)) / s.wheelbase).atan();
            let roll = ((at(self.pos - r * hw) - at(self.pos + r * hw)) / s.width).atan();
            let k = (12.0 * dt).min(1.0);
            self.tilt.0 += (pitch.clamp(-0.5, 0.5) - self.tilt.0) * k;
            self.tilt.1 += (roll.clamp(-0.5, 0.5) - self.tilt.1) * k;
        }
    }

    pub fn speed(&self) -> f32 {
        self.vel.dot(forward(self.heading))
    }

    pub fn circles(&self) -> [Vec2; 3] {
        let s = self.kind.spec();
        let f = forward(self.heading) * (s.length * 0.5 - s.width * 0.5);
        [self.pos + f, self.pos, self.pos - f]
    }

    pub fn radius(&self) -> f32 {
        self.kind.spec().width * 0.5
    }

    /// Arcade physics step for player-controlled (or coasting) vehicles.
    pub fn physics(&mut self, inp: &Input, dt: f32, world: &World) -> f32 {
        let s = self.kind.spec();
        let fwd = forward(self.heading);
        let right = Vec2::new(-fwd.y, fwd.x);
        let mut vf = self.vel.dot(fwd);
        let mut vr = self.vel.dot(right);

        // engine / brakes
        if inp.throttle > 0.0 {
            if vf < -0.5 {
                vf += 14.0 * dt; // braking from reverse
            } else {
                let k = (1.0 - vf / s.max_speed).max(0.0);
                vf += s.accel * inp.throttle * (0.35 + 0.65 * k) * dt * if vf < s.max_speed { 1.0 } else { 0.0 };
            }
        }
        if inp.brake > 0.0 {
            if vf > 0.5 {
                vf -= 15.0 * inp.brake * dt;
            } else {
                vf = (vf - s.accel * 0.6 * dt).max(-11.0);
            }
        }
        // rolling resistance + aero drag
        let drag = 0.35 + 0.0009 * vf * vf;
        if vf.abs() < drag * dt {
            if inp.throttle == 0.0 && inp.brake == 0.0 {
                vf = 0.0;
            }
        } else {
            vf -= vf.signum() * drag * dt;
        }
        if inp.handbrake {
            vf -= vf.signum() * (6.0 * dt).min(vf.abs());
        }

        // steering (less lock at speed)
        let max_steer = 0.62 / (1.0 + vf.abs() * 0.06);
        let target = inp.steer * max_steer;
        let rate = 3.0 * dt;
        self.steer += (target - self.steer).clamp(-rate, rate);
        let yaw = vf / s.wheelbase * self.steer.tan();
        let yaw = if inp.handbrake { yaw * 1.45 } else { yaw };
        self.heading += yaw * dt;

        // lateral grip
        let grip = if inp.handbrake { 1.4 } else { 9.0 };
        vr *= (-grip * dt).exp();

        let fwd2 = forward(self.heading);
        let right2 = Vec2::new(-fwd2.y, fwd2.x);
        // gravity along a slope (only when it is steep enough to matter)
        let slope = self.tilt.0.sin();
        if slope.abs() > 0.02 && (inp.throttle > 0.0 || inp.brake > 0.0 || vf.abs() > 1.0) {
            vf -= G * slope * 0.6 * dt;
        }
        self.vel = fwd2 * vf + right2 * vr;
        self.pos += self.vel * dt;
        let impact = self.collide_world(world);
        self.follow_ground(world, dt);
        impact
    }

    /// Arcade flight model for planes and jets: throttle, pitch and bank; turns follow the bank
    /// angle. Below the stall speed the plane sinks and drops its nose.
    pub fn fly(&mut self, inp: &FlyInput, dt: f32, world: &World) -> FlyEvent {
        let ground_here = world.ground_y(self.pos, self.y);
        let aero = self.kind.aero();
        let Some(f) = self.flight.as_mut() else { return FlyEvent::None };
        let on_ground = self.y <= ground_here + 0.02;
        f.throttle = (f.throttle + inp.throttle * 0.5 * dt).clamp(0.0, 1.0);
        let spin = if self.is_player && self.kind == Kind::Plane { 14.0 + 50.0 * f.throttle } else { 0.0 };
        f.prop = (f.prop + spin * dt) % std::f32::consts::TAU;

        // thrust, drag and gravity along the flight path
        let thrust = f.throttle * self.kind.spec().accel;
        let mut drag = aero.drag * f.speed * f.speed;
        if on_ground {
            drag += 0.4 + if inp.brake { 7.0 } else { 0.0 };
        }
        f.speed = (f.speed + (thrust - drag - G * f.pitch.sin()) * dt).max(0.0);

        let lift = (f.speed / aero.stall).powi(2);
        if on_ground {
            // nose-wheel steering, less at speed
            self.heading += inp.roll * 1.1 * dt * (f.speed / 3.0).min(1.0) / (1.0 + f.speed * 0.08);
            f.roll -= f.roll.clamp(-2.0 * dt, 2.0 * dt);
            // lift the nose for take-off once fast enough
            if inp.pitch > 0.0 && f.speed > aero.rotate {
                f.pitch += inp.pitch * 0.5 * dt;
            } else {
                f.pitch -= 0.8 * dt;
            }
            f.pitch = f.pitch.clamp(0.0, 0.25);
            f.sink = 0.0;
        } else {
            let authority = (f.speed / aero.stall).clamp(0.25, 1.0);
            f.pitch += inp.pitch * aero.pitch_rate * authority * dt;
            // bank towards the stick, level out when it is released
            let rate = 1.6 * aero.bank * authority.max(0.5) * dt;
            f.roll += (inp.roll * aero.bank - f.roll).clamp(-rate, rate);
            if lift < 1.0 {
                f.sink += G * (1.0 - lift) * dt;
                f.pitch -= (1.0 - lift) * 0.9 * dt;
            } else {
                f.sink *= (-2.5 * dt).exp();
            }
            f.pitch = f.pitch.clamp(-1.1, 1.1);
            // coordinated turn (a bit tighter than real) plus a touch of rudder
            self.heading += (aero.turn * G * f.roll.tan() / f.speed.max(15.0) + inp.roll * 0.12) * dt;
        }

        let climb = f.speed * f.pitch.sin() - f.sink;
        self.y += climb * dt;
        let fwd = forward(self.heading);
        self.vel = fwd * f.speed * f.pitch.cos();
        self.pos += self.vel * dt;
        let g = world.ground_y(self.pos, self.y);
        // taxiing down a slope keeps the wheels on the ground
        if on_ground && climb <= 0.05 && self.y - g < 1.0 {
            self.y = g;
        }
        f.alt = self.y - g;
        if f.alt >= CEILING {
            self.y = g + CEILING;
            f.alt = CEILING;
            f.pitch = f.pitch.min(0.0);
        }

        let mut ev = FlyEvent::None;
        if f.alt <= 0.0 {
            if !on_ground {
                let hard = climb < -7.0 || f.roll.abs() > 0.45 || f.pitch < -0.2;
                if hard {
                    f.ground();
                    self.vel = Vec2::ZERO;
                    ev = FlyEvent::HardLanding;
                } else {
                    ev = FlyEvent::Landed;
                }
            }
            f.alt = 0.0;
            self.y = g;
            self.vy = 0.0;
            f.sink = 0.0;
            f.pitch = f.pitch.max(0.0);
        } else if on_ground {
            ev = FlyEvent::TakeOff;
        }

        let low = f.alt < AIRBORNE;
        if f.alt <= 0.0 {
            self.lean_on_ground(world, 0.02);
        }
        if low {
            // low down: walls push back like for cars
            let impact = self.collide_world(world);
            let Some(f) = self.flight.as_mut() else { return ev };
            if impact > 12.0 {
                f.ground();
                self.vel = Vec2::ZERO;
                return FlyEvent::HitWall;
            }
            if impact > 0.0 {
                f.speed = self.vel.dot(fwd).max(0.0);
            }
        } else {
            // higher up: anything taller than the plane in the way is a crash, and so is
            // the ground rising in front of it
            let Some(f) = self.flight.as_ref() else { return ev };
            let nose = self.pos + fwd * aero.nose;
            if [self.pos, nose].iter().any(|p| self.y + 0.6 < world.ground_y(*p, self.y) + world.skyline.at(*p)) {
                return FlyEvent::Crash;
            }
            if f.alt < 3.0 && world.ground_y(self.pos + fwd * 8.0, self.y) > self.y + 1.0 {
                return FlyEvent::Crash;
            }
        }
        ev
    }

    /// Flying saucer: hovers where it is left, moves along its heading with a little drift,
    /// climbs and sinks straight up and down. It stops against buildings and settles on roofs.
    pub fn hover(&mut self, inp: &HoverInput, dt: f32, world: &World) -> FlyEvent {
        let player = self.is_player;
        let Some(f) = self.flight.as_mut() else { return FlyEvent::None };
        let was_down = f.alt <= 0.0;
        f.throttle = if player { 1.0 } else { 0.0 };
        f.prop = (f.prop + (if player { 1.3 } else { 0.0 }) * dt) % std::f32::consts::TAU;
        let speed = self.vel.length();
        self.heading += inp.turn * 1.8 / (1.0 + speed * 0.012) * dt;
        let fwd = forward(self.heading);
        let target = fwd * inp.forward * (if inp.forward < 0.0 { 0.4 } else { 1.0 }) * SAUCER_SPEED;
        self.vel += (target - self.vel) * (1.0 - (-1.3 * dt).exp());
        self.vy += (inp.lift * 16.0 - self.vy) * (1.0 - (-3.0 * dt).exp());
        if was_down && self.vy <= 0.0 {
            // standing on its legs
            self.vel = Vec2::ZERO;
            self.vy = 0.0;
        }
        // lean into the motion: nose down going forward, into the turn
        let k = 1.0 - (-4.0 * dt).exp();
        f.pitch += (-self.vel.dot(fwd) / SAUCER_SPEED * 0.16 - f.pitch) * k;
        f.roll += (inp.turn * (speed / SAUCER_SPEED).min(1.0) * 0.22 - f.roll) * k;
        f.speed = self.vel.length();

        let (old_pos, old_y) = (self.pos, self.y);
        self.pos += self.vel * dt;
        self.y += self.vy * dt;
        let g = world.ground_y(self.pos, self.y);
        if self.y - g >= AIRBORNE {
            let top_at = |p: Vec2| world.ground_y(p, old_y) + world.skyline.at(p);
            let top = top_at(self.pos);
            if self.y < top {
                if old_y >= top - 0.05 {
                    // came down onto a roof: rest on it
                    self.y = top;
                    self.vy = self.vy.max(0.0);
                } else if top > top_at(old_pos) + 0.5 {
                    // flew into the side of something taller
                    self.pos = old_pos;
                    self.vel = -self.vel * 0.2;
                }
            }
        }
        let g = world.ground_y(self.pos, self.y);
        let Some(f) = self.flight.as_mut() else { return FlyEvent::None };
        let mut ev = FlyEvent::None;
        if self.y <= g || (was_down && self.vy <= 0.0) {
            if !was_down {
                ev = FlyEvent::Landed;
            }
            self.y = g;
            self.vy = 0.0;
            f.alt = 0.0;
        } else {
            f.alt = self.y - g;
            if was_down {
                ev = FlyEvent::TakeOff;
            }
        }
        if f.alt >= CEILING {
            self.y = g + CEILING;
            f.alt = CEILING;
            self.vy = self.vy.min(0.0);
        }
        if f.alt < AIRBORNE {
            self.collide_world(world);
        }
        ev
    }

    /// Lean with the ground while standing or rolling on it.
    fn lean_on_ground(&mut self, world: &World, dt: f32) {
        let (y, vy) = (self.y, self.vy);
        self.follow_ground(world, dt.max(0.1));
        self.y = y;
        self.vy = vy;
    }

    /// Resolves collisions with buildings; returns impact speed.
    pub fn collide_world(&mut self, world: &World) -> f32 {
        let r = self.radius();
        let mut impact = 0.0;
        let circles = self.circles();
        for c in circles {
            let mut p = c;
            let n = world.collide_circle(&mut p, r, self.y + 0.5);
            if n != Vec2::ZERO {
                self.pos += p - c;
                let vn = self.vel.dot(n);
                if vn < 0.0 {
                    impact = f32::max(impact, -vn);
                    self.vel -= n * vn * 1.3;
                    self.vel *= 0.85;
                }
            }
        }
        impact
    }

    /// AI step: follow the road graph, keep to the right, brake for vehicles ahead.
    pub fn ai_step(&mut self, dt: f32, world: &World, blocked: bool) {
        let speed_factor = self.kind_speed_factor();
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

pub fn lerp_angle(a: f32, b: f32, t: f32) -> f32 {
    let mut d = (b - a) % std::f32::consts::TAU;
    if d > std::f32::consts::PI {
        d -= std::f32::consts::TAU;
    }
    if d < -std::f32::consts::PI {
        d += std::f32::consts::TAU;
    }
    a + d * t
}
