//! Models of the railway cars (in local space: +x forward, y up, z right, y = 0 at the top of the
//! rails), the light of their windows at night, and the lamps of a cab end (head lamps when it
//! leads, tail lamps when it trails), drawn only at the ends of a train.

use super::consist::{CarKind, CarSpec};
use crate::render::{to_3d, GpuMesh, MeshBuilder, Renderer, MATERIAL_ADDITIVE, MATERIAL_POOL};
use macroquad::math::{Vec2, Vec3};

/// The paint of a car: the body, the band along its bottom, the roof and the cab's front.
#[derive(Clone, Copy)]
struct Paint {
    body: [u8; 3],
    band: [u8; 3],
    roof: [u8; 3],
    front: [u8; 3],
}

/// Polregio's livery (white and grey with red), PKP Intercity's (grey, white and dark blue) and
/// the narrow-gauge railway's (a red locomotive, green carriages).
const POLREGIO: Paint = Paint { body: [226, 226, 230], band: [196, 34, 44], roof: [120, 122, 130], front: [204, 36, 46] };
const POLREGIO_DIESEL: Paint = Paint { body: [236, 214, 64], band: [196, 34, 44], roof: [110, 110, 118], front: [204, 36, 46] };
const INTERCITY_LOCOMOTIVE: Paint = Paint { body: [40, 52, 96], band: [196, 200, 210], roof: [90, 92, 100], front: [216, 50, 50] };
const INTERCITY_CARRIAGE: Paint = Paint { body: [210, 212, 218], band: [34, 48, 100], roof: [110, 112, 120], front: [210, 212, 218] };
const NARROW_LOCOMOTIVE: Paint = Paint { body: [178, 40, 36], band: [230, 210, 150], roof: [60, 60, 66], front: [230, 190, 40] };
const NARROW_CARRIAGE: Paint = Paint { body: [46, 104, 70], band: [230, 210, 150], roof: [90, 70, 60], front: [46, 104, 70] };

const GLASS: [u8; 3] = [34, 44, 60];
const RUNNING_GEAR: [u8; 3] = [42, 40, 44];
const WHEEL: [u8; 3] = [70, 66, 66];
const PANTOGRAPH: [u8; 3] = [60, 60, 66];
const WOOD: [u8; 3] = [130, 90, 60];

const HEAD_LAMP: [u8; 3] = [255, 250, 230];
const TAIL_LAMP: [u8; 3] = [255, 24, 40];
/// The light of the windows at night, the colour of the halo round a head lamp and a tail lamp.
const WINDOW_LIGHT: [u8; 3] = [110, 96, 66];
const HEAD_LAMP_GLOW: [u8; 3] = [120, 116, 96];
const TAIL_LAMP_GLOW: [u8; 3] = [110, 10, 20];

/// Heights above the rails, m: the wheels' size, the top of the bogie frames, the underframe,
/// the windows.
const WHEEL_DIAMETER: f32 = 0.9;
const BOGIE_TOP: f32 = 0.95;
const FLOOR_BOTTOM: f32 = 1.0;
const FLOOR_TOP: f32 = 1.25;
const WINDOW_BOTTOM: f32 = 2.0;
const WINDOW_TOP: f32 = 2.9;
/// The wheels stand this far either side of the middle (half the gauge): standard, narrow, m.
const STANDARD_WHEEL_SPREAD: f32 = 0.72;
const NARROW_WHEEL_SPREAD: f32 = 0.5;

/// The lamps at the +x end of a car with a cab: the lamps themselves (self-lit, drawn with the
/// bodies) and their halos (additive).
pub struct Lamps {
    pub lamps: GpuMesh,
    pub halos: GpuMesh,
}

/// Bodies, window light and lamps of every kind of car (in the order of `CarKind::ALL`).
pub struct TrainModels {
    pub bodies: Vec<GpuMesh>,
    /// window light (additive, lit at night)
    pub windows: Vec<Option<GpuMesh>>,
    /// lit as the leading end and as the trailing end (cars with a cab only)
    pub head_lamps: Vec<Option<Lamps>>,
    pub tail_lamps: Vec<Option<Lamps>>,
}

impl TrainModels {
    pub fn new(renderer: &Renderer) -> TrainModels {
        let mut models = TrainModels { bodies: Vec::new(), windows: Vec::new(), head_lamps: Vec::new(), tail_lamps: Vec::new() };
        for kind in CarKind::ALL {
            let (mut body, mut windows) = (MeshBuilder::new(), MeshBuilder::new());
            build_car(&mut body, &mut windows, kind);
            models.bodies.push(renderer.upload(&body).unwrap());
            models.windows.push(renderer.upload(&windows));
            let lamps = |color: [u8; 3], glow: [u8; 3], top: bool| {
                kind.has_cab().then(|| {
                    let (mut mesh, mut halos) = (MeshBuilder::new(), MeshBuilder::new());
                    lamps(&mut mesh, &mut halos, kind, color, glow, top);
                    Lamps { lamps: renderer.upload(&mesh).unwrap(), halos: renderer.upload(&halos).unwrap() }
                })
            };
            models.head_lamps.push(lamps(HEAD_LAMP, HEAD_LAMP_GLOW, true));
            models.tail_lamps.push(lamps(TAIL_LAMP, TAIL_LAMP_GLOW, false));
        }
        models
    }
}

/// An axis-aligned box from `min` to `max` (x along the car, y up, z across).
fn block(mesh: &mut MeshBuilder, min: Vec3, max: Vec3, color: [u8; 3]) {
    mesh.cuboid(min, max, color, false);
}

/// The running gear: two bogies with their wheels and the underframe between them.
fn running_gear(mesh: &mut MeshBuilder, spec: CarSpec, wheel_spread: f32) {
    const BOGIE_HALF_LENGTH: f32 = 1.4;
    const AXLE_OFFSET: f32 = 0.9;
    const WHEEL_HALF_WIDTH: f32 = 0.07;
    for bogie in [-spec.bogie_offset, spec.bogie_offset] {
        block(mesh, Vec3::new(bogie - BOGIE_HALF_LENGTH, WHEEL_DIAMETER * 0.3, -wheel_spread - 0.15), Vec3::new(bogie + BOGIE_HALF_LENGTH, BOGIE_TOP, wheel_spread + 0.15), RUNNING_GEAR);
        for axle in [bogie - AXLE_OFFSET, bogie + AXLE_OFFSET] {
            for side in [-wheel_spread, wheel_spread] {
                let radius = WHEEL_DIAMETER * 0.5;
                block(mesh, Vec3::new(axle - radius, 0.0, side - WHEEL_HALF_WIDTH), Vec3::new(axle + radius, WHEEL_DIAMETER, side + WHEEL_HALF_WIDTH), WHEEL);
            }
        }
    }
    let half_length = spec.length * 0.5 - 0.4;
    let half_width = spec.width * 0.5 - 0.2;
    block(mesh, Vec3::new(-half_length, FLOOR_BOTTOM, -half_width), Vec3::new(half_length, FLOOR_TOP, half_width), RUNNING_GEAR);
}

/// A closed body: the band, the window strip with pillars, the upper sides and the roof, with a
/// cab (windscreen and front paint) at the +x end if `cab`, and the light of the windows for
/// passengers if `passengers`.
fn closed_body(mesh: &mut MeshBuilder, windows: &mut MeshBuilder, spec: CarSpec, paint: Paint, cab: bool, passengers: bool) {
    const PILLAR_SPACING: f32 = 2.4;
    const PILLAR_HALF_LENGTH: f32 = 0.18;
    const ROOF_INSET: f32 = 0.3;
    const ROOF_RISE: f32 = 0.3;
    const CAB_LENGTH: f32 = 2.2;
    const GLASS_PROUD: f32 = 0.02;
    const LIGHT_PROUD: f32 = 0.04;
    let (half_length, half_width) = (spec.length * 0.5, spec.width * 0.5);
    let eaves = spec.height - ROOF_RISE;
    // the band, the glass and the body above
    block(mesh, Vec3::new(-half_length, FLOOR_TOP, -half_width), Vec3::new(half_length, WINDOW_BOTTOM, half_width), paint.band);
    block(mesh, Vec3::new(-half_length, WINDOW_BOTTOM, -half_width + GLASS_PROUD), Vec3::new(half_length, WINDOW_TOP, half_width - GLASS_PROUD), GLASS);
    block(mesh, Vec3::new(-half_length, WINDOW_TOP, -half_width), Vec3::new(half_length, eaves, half_width), paint.body);
    // pillars between the windows (and solid ends)
    let pillars = (spec.length / PILLAR_SPACING).floor() as i32;
    for pillar in 0..=pillars {
        let x = -half_length + spec.length * pillar as f32 / pillars as f32;
        let (from, to) = ((x - PILLAR_HALF_LENGTH).max(-half_length), (x + PILLAR_HALF_LENGTH).min(half_length));
        block(mesh, Vec3::new(from, WINDOW_BOTTOM, -half_width), Vec3::new(to, WINDOW_TOP, half_width), paint.body);
    }
    // the roof: a narrower top with sloping sides
    block(mesh, Vec3::new(-half_length, eaves, -half_width + ROOF_INSET), Vec3::new(half_length, spec.height, half_width - ROOF_INSET), paint.roof);
    for side in [-1.0, 1.0] {
        let (outer, inner) = (side * half_width, side * (half_width - ROOF_INSET));
        mesh.quad(
            [Vec3::new(-half_length, eaves, outer), Vec3::new(half_length, eaves, outer), Vec3::new(half_length, spec.height, inner), Vec3::new(-half_length, spec.height, inner)],
            paint.roof,
        );
    }
    if cab {
        // the front's paint, the windscreen over it and the cab's side windows
        block(mesh, Vec3::new(half_length - CAB_LENGTH, FLOOR_TOP, -half_width - GLASS_PROUD), Vec3::new(half_length + GLASS_PROUD, WINDOW_BOTTOM, half_width + GLASS_PROUD), paint.front);
        block(mesh, Vec3::new(half_length - 0.1, WINDOW_BOTTOM, -half_width + 0.15), Vec3::new(half_length + GLASS_PROUD * 2.0, WINDOW_TOP + 0.3, half_width - 0.15), GLASS);
        block(mesh, Vec3::new(half_length - CAB_LENGTH, WINDOW_TOP, -half_width - GLASS_PROUD), Vec3::new(half_length + GLASS_PROUD, eaves, half_width + GLASS_PROUD), paint.front);
    }
    if passengers {
        let from = if cab { half_length - CAB_LENGTH } else { half_length - 0.5 };
        for side in [-1.0, 1.0] {
            let z = side * (half_width + LIGHT_PROUD);
            windows.quad_with_corner_colors(
                [Vec3::new(-half_length + 0.5, WINDOW_BOTTOM, z), Vec3::new(from, WINDOW_BOTTOM, z), Vec3::new(from, WINDOW_TOP, z), Vec3::new(-half_length + 0.5, WINDOW_TOP, z)],
                [WINDOW_LIGHT; 4],
                MATERIAL_ADDITIVE,
            );
        }
    }
}

/// A pantograph on the roof, its foot `x` along the car.
fn pantograph(mesh: &mut MeshBuilder, spec: CarSpec, x: f32) {
    const FOOT_HALF_LENGTH: f32 = 0.9;
    const RISE: f32 = 1.1;
    const HEAD_HALF_WIDTH: f32 = 0.8;
    const BAR: f32 = 0.03;
    let roof = spec.height;
    block(mesh, Vec3::new(x - FOOT_HALF_LENGTH, roof, -0.5), Vec3::new(x + FOOT_HALF_LENGTH, roof + 0.12, 0.5), PANTOGRAPH);
    let knee = Vec3::new(x + FOOT_HALF_LENGTH * 0.8, roof + RISE * 0.55, 0.0);
    let head = Vec3::new(x, roof + RISE, 0.0);
    for side in [-0.35, 0.35] {
        let offset = Vec3::new(0.0, 0.0, side);
        mesh.beam(Vec3::new(x - FOOT_HALF_LENGTH * 0.7, roof + 0.12, 0.0) + offset, knee + offset, BAR, PANTOGRAPH);
        mesh.beam(knee + offset, head + offset, BAR, PANTOGRAPH);
    }
    block(mesh, head - Vec3::new(0.1, BAR, HEAD_HALF_WIDTH), head + Vec3::new(0.1, BAR, HEAD_HALF_WIDTH), PANTOGRAPH);
}

/// Builds the model of a kind of car and the light of its windows.
fn build_car(mesh: &mut MeshBuilder, windows: &mut MeshBuilder, kind: CarKind) {
    let spec = kind.spec();
    let narrow = matches!(kind, CarKind::NarrowLocomotive | CarKind::NarrowCarriage);
    running_gear(mesh, spec, if narrow { NARROW_WHEEL_SPREAD } else { STANDARD_WHEEL_SPREAD });
    let half_length = spec.length * 0.5;
    match kind {
        CarKind::ElectricCab => {
            closed_body(mesh, windows, spec, POLREGIO, true, true);
            pantograph(mesh, spec, -half_length + 4.0);
        }
        CarKind::ElectricMiddle => closed_body(mesh, windows, spec, POLREGIO, false, true),
        CarKind::DieselCab => {
            closed_body(mesh, windows, spec, POLREGIO_DIESEL, true, true);
            // the engine's exhaust stack
            block(mesh, Vec3::new(-2.0, spec.height, -0.6), Vec3::new(0.0, spec.height + 0.5, 0.6), RUNNING_GEAR);
        }
        CarKind::Locomotive => {
            closed_body(mesh, windows, spec, INTERCITY_LOCOMOTIVE, true, false);
            // a cab at the back too
            let mut rear = MeshBuilder::new();
            closed_body(&mut rear, &mut MeshBuilder::new(), spec, INTERCITY_LOCOMOTIVE, true, false);
            for vertex in &mut rear.vertices {
                vertex.position[0] = -vertex.position[0];
                vertex.position[2] = -vertex.position[2];
            }
            mesh.append(&rear);
            pantograph(mesh, spec, 3.5);
            pantograph(mesh, spec, -3.5);
        }
        CarKind::Carriage => closed_body(mesh, windows, spec, INTERCITY_CARRIAGE, false, true),
        CarKind::NarrowLocomotive => narrow_locomotive(mesh, spec),
        CarKind::NarrowCarriage => narrow_carriage(mesh, windows, spec),
    }
}

/// The narrow-gauge diesel: a cab at the back and a lower bonnet in front of it.
fn narrow_locomotive(mesh: &mut MeshBuilder, spec: CarSpec) {
    const CAB_LENGTH: f32 = 3.2;
    const BONNET_HEIGHT: f32 = 2.5;
    const BONNET_HALF_WIDTH: f32 = 0.85;
    let paint = NARROW_LOCOMOTIVE;
    let (half_length, half_width) = (spec.length * 0.5, spec.width * 0.5);
    let cab_front = -half_length + CAB_LENGTH;
    block(mesh, Vec3::new(-half_length, FLOOR_TOP, -half_width), Vec3::new(cab_front, WINDOW_BOTTOM, half_width), paint.body);
    block(mesh, Vec3::new(-half_length + 0.02, WINDOW_BOTTOM, -half_width + 0.02), Vec3::new(cab_front - 0.02, WINDOW_TOP, half_width - 0.02), GLASS);
    for x in [-half_length, cab_front - 0.25] {
        block(mesh, Vec3::new(x, WINDOW_BOTTOM, -half_width), Vec3::new(x + 0.25, WINDOW_TOP, half_width), paint.body);
    }
    block(mesh, Vec3::new(-half_length, WINDOW_TOP, -half_width), Vec3::new(cab_front, spec.height - 0.2, half_width), paint.body);
    block(mesh, Vec3::new(-half_length - 0.1, spec.height - 0.2, -half_width - 0.1), Vec3::new(cab_front + 0.1, spec.height, half_width + 0.1), paint.roof);
    // the bonnet, with a cream band and yellow buffer beam
    block(mesh, Vec3::new(cab_front, FLOOR_TOP, -BONNET_HALF_WIDTH), Vec3::new(half_length, BONNET_HEIGHT, BONNET_HALF_WIDTH), paint.body);
    block(mesh, Vec3::new(cab_front, BONNET_HEIGHT - 0.3, -BONNET_HALF_WIDTH - 0.01), Vec3::new(half_length + 0.01, BONNET_HEIGHT - 0.15, BONNET_HALF_WIDTH + 0.01), paint.band);
    block(mesh, Vec3::new(half_length - 0.15, FLOOR_BOTTOM, -half_width), Vec3::new(half_length + 0.05, FLOOR_TOP + 0.2, half_width), paint.front);
    // the exhaust
    block(mesh, Vec3::new(half_length - 2.0, BONNET_HEIGHT, -0.12), Vec3::new(half_length - 1.75, BONNET_HEIGHT + 0.6, 0.12), RUNNING_GEAR);
}

/// A narrow-gauge summer carriage: open sides with posts, benches and a roof.
fn narrow_carriage(mesh: &mut MeshBuilder, windows: &mut MeshBuilder, spec: CarSpec) {
    const POST_SPACING: f32 = 1.75;
    const POST_HALF_SIZE: f32 = 0.06;
    const SIDE_WALL_TOP: f32 = 1.9;
    const BENCH_HALF_DEPTH: f32 = 0.25;
    const BENCH_TOP: f32 = 1.75;
    let paint = NARROW_CARRIAGE;
    let (half_length, half_width) = (spec.length * 0.5, spec.width * 0.5);
    let eaves = spec.height - 0.25;
    block(mesh, Vec3::new(-half_length, FLOOR_TOP, -half_width), Vec3::new(half_length, SIDE_WALL_TOP, half_width), paint.body);
    block(mesh, Vec3::new(-half_length, SIDE_WALL_TOP - 0.12, -half_width - 0.01), Vec3::new(half_length, SIDE_WALL_TOP, half_width + 0.01), paint.band);
    let posts = (spec.length / POST_SPACING).round() as i32;
    for post in 0..=posts {
        let x = -half_length + POST_HALF_SIZE + (spec.length - POST_HALF_SIZE * 2.0) * post as f32 / posts as f32;
        for side in [-1.0, 1.0] {
            let z = side * (half_width - POST_HALF_SIZE);
            block(mesh, Vec3::new(x - POST_HALF_SIZE, SIDE_WALL_TOP, z - POST_HALF_SIZE), Vec3::new(x + POST_HALF_SIZE, eaves, z + POST_HALF_SIZE), paint.body);
        }
        if post < posts {
            // a bench across the car between each pair of posts
            let middle = x + spec.length / posts as f32 * 0.5;
            block(mesh, Vec3::new(middle - BENCH_HALF_DEPTH, FLOOR_TOP, -half_width + 0.2), Vec3::new(middle + BENCH_HALF_DEPTH, BENCH_TOP, half_width - 0.2), WOOD);
        }
    }
    block(mesh, Vec3::new(-half_length - 0.15, eaves, -half_width - 0.15), Vec3::new(half_length + 0.15, spec.height, half_width + 0.15), paint.roof);
    // lamps under the roof, lit at night
    windows.glow_fan(Vec3::new(0.0, eaves - 0.3, 0.0), Vec3::X * half_length, Vec3::Z * half_width, WINDOW_LIGHT, MATERIAL_ADDITIVE);
}

/// The lamps at the +x end of a car with a cab: two low ones (and, as head lamps, one under the
/// roof), self-lit, with halos.
fn lamps(mesh: &mut MeshBuilder, halos: &mut MeshBuilder, kind: CarKind, color: [u8; 3], glow: [u8; 3], top: bool) {
    const LAMP_HALF_SIZE: f32 = 0.12;
    const LOW_LAMP_HEIGHT: f32 = 1.55;
    const LOW_LAMP_INSET: f32 = 0.45;
    const TOP_LAMP_BELOW_ROOF: f32 = 0.55;
    const HALO_RADIUS: f32 = 0.9;
    let spec = kind.spec();
    let front = spec.length * 0.5 + 0.03;
    let mut positions = vec![
        Vec3::new(front, LOW_LAMP_HEIGHT, -(spec.width * 0.5 - LOW_LAMP_INSET)),
        Vec3::new(front, LOW_LAMP_HEIGHT, spec.width * 0.5 - LOW_LAMP_INSET),
    ];
    if top {
        let roof = if kind == CarKind::NarrowLocomotive { 2.5 } else { spec.height };
        positions.push(Vec3::new(front, roof - TOP_LAMP_BELOW_ROOF, 0.0));
    }
    for position in positions {
        let half = Vec3::new(0.03, LAMP_HALF_SIZE, LAMP_HALF_SIZE);
        mesh.glow_box(position - half, position + half, color);
        halos.glow_fan(position + Vec3::X * 0.05, Vec3::Z * HALO_RADIUS, Vec3::Y * HALO_RADIUS, glow, MATERIAL_ADDITIVE);
    }
    if top {
        // the light thrown on the track ahead
        const BEAM_LENGTH: f32 = 18.0;
        const BEAM_HALF_WIDTH: f32 = 2.2;
        let ahead = to_3d(Vec2::new(front + BEAM_LENGTH * 0.5, 0.0), 0.05);
        halos.glow_fan(ahead, Vec3::X * (BEAM_LENGTH * 0.5), Vec3::Z * BEAM_HALF_WIDTH, glow, MATERIAL_POOL);
    }
}
