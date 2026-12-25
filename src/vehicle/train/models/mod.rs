//! Models of the railway cars (in local space: +x forward, y up, z right, y = 0 at the top of the
//! rails), and the lamps of a cab end (head lamps when it leads, tail lamps when it trails), drawn
//! only at the ends of a train.
//!
//! A car is seen through its windows near the camera; from afar its windows are dark panes, lit at
//! night, and nothing inside is drawn.
//!
//! - `shell`: the body of the standard-gauge cars: sides, nose, doors and glass
//! - `interior`: the seats and everything else inside them
//! - `gear`: the bogies, the underframe and what stands on the roof
//! - `narrow`: the narrow-gauge train
//! - `tests`

mod gear;
mod interior;
mod narrow;
mod shell;
#[cfg(test)]
mod tests;

use super::consist::CarKind;
use super::layout::Layout;
use crate::render::{shade, to_3d, GpuMesh, MeshBuilder, Renderer, MATERIAL_ADDITIVE, MATERIAL_PLAIN, MATERIAL_POOL};
use interior::Upholstery;
use macroquad::math::{Vec2, Vec3};
use shell::{Livery, Nose, EXPRESS_NOSE_SHAPE, REGIONAL_NOSE_SHAPE};

/// Polregio's liveries (white and red; yellow and red for the diesels) and PKP Intercity's
/// (silver and dark blue).
const POLREGIO: Livery = Livery {
    skirt: [64, 66, 74],
    stripe: [200, 34, 46],
    side: [234, 235, 238],
    window_band: [44, 48, 58],
    cornice: [200, 34, 46],
    roof: [128, 131, 140],
    doors: [244, 196, 46],
    nose: [204, 32, 46],
    lining: [186, 192, 204],
};
const POLREGIO_DIESEL: Livery = Livery {
    skirt: [64, 66, 74],
    stripe: [196, 34, 44],
    side: [240, 200, 56],
    window_band: [44, 48, 58],
    cornice: [240, 200, 56],
    roof: [120, 122, 130],
    doors: [196, 34, 44],
    nose: [240, 200, 56],
    lining: [190, 200, 186],
};
const INTERCITY: Livery = Livery {
    skirt: [70, 74, 86],
    stripe: [30, 62, 150],
    side: [226, 230, 236],
    window_band: [30, 42, 92],
    cornice: [226, 230, 236],
    roof: [176, 180, 190],
    doors: [30, 62, 150],
    nose: [226, 230, 236],
    lining: [176, 180, 196],
};
const REGIONAL_SEATS: Upholstery = Upholstery { cover: [48, 76, 150], headrest: [200, 40, 52] };
const DIESEL_SEATS: Upholstery = Upholstery { cover: [56, 120, 96], headrest: [240, 200, 56] };
const INTERCITY_SEATS: Upholstery = Upholstery { cover: [52, 58, 92], headrest: [228, 116, 44] };

const GLASS: [u8; 3] = [34, 44, 60];
/// The light of the windows at night.
const WINDOW_LIGHT: [u8; 3] = [110, 96, 66];

const HEAD_LAMP: [u8; 3] = [255, 250, 230];
const TAIL_LAMP: [u8; 3] = [255, 24, 40];
/// The halo round a head lamp and a tail lamp.
const HEAD_LAMP_GLOW: [u8; 3] = [120, 116, 96];
const TAIL_LAMP_GLOW: [u8; 3] = [110, 10, 20];

/// The lamps at the +x end of a car with a cab: the lamps themselves (self-lit, drawn with the
/// bodies) and their halos (additive).
pub struct Lamps {
    pub lamps: GpuMesh,
    pub halos: GpuMesh,
}

/// The parts of a car while they are built.
#[derive(Default)]
struct CarMeshes {
    body: MeshBuilder,
    /// everything inside, lit by the car's own light
    interior: MeshBuilder,
    /// what the panes reflect (additive)
    glass: MeshBuilder,
    /// from afar: the windows and the doorways as closed panes, and their light at night (additive)
    panes: MeshBuilder,
    window_light: MeshBuilder,
    /// by side (left, right), then by the way they slide (back, forward): the door leaves, shut,
    /// their outsides and their insides
    leaves: [[(MeshBuilder, MeshBuilder); 2]; 2],
}

/// The model of a kind of car (see `CarMeshes`).
pub struct CarModel {
    pub body: GpuMesh,
    pub interior: Option<GpuMesh>,
    pub glass: Option<GpuMesh>,
    pub panes: Option<GpuMesh>,
    pub window_light: Option<GpuMesh>,
    pub leaves: [[Option<GpuMesh>; 2]; 2],
}

/// The models of every kind of car, and their lamps lit as the leading end and as the trailing end
/// (cars with a cab only), all in the order of `CarKind::ALL`.
pub struct TrainModels {
    pub cars: Vec<CarModel>,
    pub head_lamps: Vec<Option<Lamps>>,
    pub tail_lamps: Vec<Option<Lamps>>,
}

impl TrainModels {
    pub fn new(renderer: &Renderer) -> TrainModels {
        let mut models = TrainModels { cars: Vec::new(), head_lamps: Vec::new(), tail_lamps: Vec::new() };
        for kind in CarKind::ALL {
            let meshes = build_car(kind);
            models.cars.push(CarModel {
                body: renderer.upload(&meshes.body).unwrap(),
                interior: renderer.upload(&meshes.interior),
                glass: renderer.upload(&meshes.glass),
                panes: renderer.upload(&meshes.panes),
                window_light: renderer.upload(&meshes.window_light),
                leaves: meshes.leaves.map(|side| side.map(|(outside, _)| renderer.upload(&outside))),
            });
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

/// A flat face (its corners in order round it), shaded as seen from the side `towards` points to.
fn face(mesh: &mut MeshBuilder, corners: [Vec3; 4], color: [u8; 3], towards: Vec3) {
    let normal = (corners[2] - corners[0]).cross(corners[3] - corners[1]).normalize_or_zero();
    let normal = if normal.dot(towards) < 0.0 { -normal } else { normal };
    mesh.quad_with_corner_colors(corners, [shade(color, normal); 4], MATERIAL_PLAIN);
}

/// The nose of a kind of car, if it has one.
fn nose_of(kind: CarKind) -> Option<Nose> {
    match kind {
        CarKind::ElectricCab | CarKind::DieselCab => Some(REGIONAL_NOSE_SHAPE),
        CarKind::ExpressCab => Some(EXPRESS_NOSE_SHAPE),
        _ => None,
    }
}

/// Builds the model of a kind of car.
fn build_car(kind: CarKind) -> CarMeshes {
    let mut meshes = CarMeshes::default();
    let spec = kind.spec();
    let (livery, seats) = match kind {
        CarKind::NarrowLocomotive | CarKind::NarrowCarriage => {
            narrow::build(&mut meshes.body, kind, spec);
            return meshes;
        }
        CarKind::DieselCab => (POLREGIO_DIESEL, DIESEL_SEATS),
        CarKind::ElectricCab | CarKind::ElectricMiddle => (POLREGIO, REGIONAL_SEATS),
        CarKind::ExpressCab | CarKind::ExpressMiddle => (INTERCITY, INTERCITY_SEATS),
    };
    let layout = Layout::of(kind);
    shell::build(&mut meshes, spec.length * 0.5, nose_of(kind), livery, &layout);
    interior::furnish(&mut meshes.interior, &layout, seats);
    meshes.interior.mark_indoor(0);
    for (outside, inside) in meshes.leaves.iter_mut().flatten() {
        let first = outside.vertices.len();
        outside.extend(inside);
        outside.mark_indoor(first);
    }
    gear::running_gear(&mut meshes.body, spec, gear::STANDARD_WHEEL_SPREAD);
    gear::roof(&mut meshes.body, kind, spec);
    meshes
}

/// The lamps at the +x end of a car with a cab: two low ones (and, as head lamps, one under the
/// roof), self-lit, with halos.
fn lamps(mesh: &mut MeshBuilder, halos: &mut MeshBuilder, kind: CarKind, color: [u8; 3], glow: [u8; 3], top: bool) {
    const LAMP_HALF_SIZE: f32 = 0.11;
    const LOW_LAMP_HEIGHT: f32 = 1.55;
    const TOP_LAMP_HEIGHT: f32 = 3.52;
    /// on a nose: this share of the way from its middle to its side
    const LAMP_ACROSS: f32 = 0.72;
    const HALO_RADIUS: f32 = 0.9;
    let spec = kind.spec();
    let front = spec.length * 0.5;
    let mut positions = match nose_of(kind) {
        Some(nose) => {
            let at = |height: f32, across: f32| nose.front_point(front, height, across);
            vec![at(LOW_LAMP_HEIGHT, -LAMP_ACROSS), at(LOW_LAMP_HEIGHT, LAMP_ACROSS), at(TOP_LAMP_HEIGHT, 0.0)]
        }
        None => narrow::lamp_positions(spec).to_vec(),
    };
    if !top {
        positions.truncate(2);
    }
    for position in positions {
        let half = Vec3::new(0.03, LAMP_HALF_SIZE, LAMP_HALF_SIZE);
        mesh.glow_box(position - half, position + half, color);
        halos.glow_fan(position + Vec3::X * 0.06, Vec3::Z * HALO_RADIUS, Vec3::Y * HALO_RADIUS, glow, MATERIAL_ADDITIVE);
    }
    if top {
        // the light thrown on the track ahead
        const BEAM_LENGTH: f32 = 18.0;
        const BEAM_HALF_WIDTH: f32 = 2.2;
        let ahead = to_3d(Vec2::new(front + BEAM_LENGTH * 0.5, 0.0), 0.05);
        halos.glow_fan(ahead, Vec3::X * (BEAM_LENGTH * 0.5), Vec3::Z * BEAM_HALF_WIDTH, glow, MATERIAL_POOL);
    }
}
