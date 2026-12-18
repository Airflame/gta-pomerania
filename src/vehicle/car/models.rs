//! Models of the cars (in local space: +x forward, y up, z right, wheels at y = 0) and their
//! lights: headlight beams, tail-light glow on the road and underglow.

use super::{BUS_ROOF, VAN_ROOF};
use crate::render::{GpuMesh, MeshBuilder, Renderer, MATERIAL_ADDITIVE, MATERIAL_POOL, MATERIAL_POOL_TINT};
use crate::vehicle::{VehicleKind, GLASS, PAINTABLE, TRIM, TYRE};
use macroquad::math::Vec3;

pub(super) const BUS_DESTINATION_SIGN: [u8; 3] = [255, 150, 60];
const HEADLIGHT: [u8; 3] = [255, 248, 220];
const TAIL_LIGHT: [u8; 3] = [255, 30, 70];

/// Body of a car (painted with the per-draw tint).
pub fn build_model(kind: VehicleKind, renderer: &Renderer) -> GpuMesh {
    let spec = kind.spec();
    let (half_length, half_width) = (spec.length * 0.5, spec.width * 0.5);
    let mut mesh = MeshBuilder::new();
    match kind {
        VehicleKind::Bus => bus_body(&mut mesh, half_length, half_width),
        VehicleKind::Van => van_body(&mut mesh, half_length, half_width),
        _ => car_body(&mut mesh, kind, half_length, half_width),
    }
    // head and tail lights, this far in from the sides
    const LIGHT_INSET: f32 = 0.35;
    const LIGHT_HEIGHT: f32 = 0.14;
    const LIGHT_DEPTH: f32 = 0.05;
    let lights_bottom = if kind == VehicleKind::Bus { 0.7 } else { 0.72 };
    for side in [-1.0f32, 1.0] {
        let centre = side * (half_width - LIGHT_INSET);
        mesh.glow_box(
            Vec3::new(half_length - 0.02, lights_bottom, centre - 0.18),
            Vec3::new(half_length + LIGHT_DEPTH, lights_bottom + LIGHT_HEIGHT, centre + 0.18),
            HEADLIGHT,
        );
        mesh.glow_box(
            Vec3::new(-half_length - LIGHT_DEPTH, lights_bottom, centre - 0.2),
            Vec3::new(-half_length + 0.02, lights_bottom + LIGHT_HEIGHT, centre + 0.2),
            TAIL_LIGHT,
        );
    }
    // wheels on the axles, this far in from the sides
    const WHEEL_INSET: f32 = 0.12;
    const WHEEL_HALF_WIDTH: f32 = 0.13;
    let wheel_radius = if kind == VehicleKind::Bus { 0.5 } else { 0.33 };
    let half_wheelbase = spec.wheelbase * 0.5;
    for axle in [-half_wheelbase, half_wheelbase] {
        for side in [-1.0f32, 1.0] {
            let centre = side * (half_width - WHEEL_INSET);
            mesh.cuboid(
                Vec3::new(axle - wheel_radius, 0.0, centre - WHEEL_HALF_WIDTH),
                Vec3::new(axle + wheel_radius, wheel_radius * 2.0, centre + WHEEL_HALF_WIDTH),
                TYRE,
                false,
            );
        }
    }
    renderer.upload(&mesh).unwrap()
}

/// The city bus: a skirt, a band of windows with pillars between them, the roof and a lit
/// destination sign over the windscreen.
fn bus_body(mesh: &mut MeshBuilder, half_length: f32, half_width: f32) {
    const SKIRT_BOTTOM: f32 = 0.35;
    const WINDOWS_BOTTOM: f32 = 1.3;
    const WINDOWS_TOP: f32 = 2.45;
    const PILLAR_START: f32 = 1.2;
    const PILLAR_END_MARGIN: f32 = 0.8;
    const PILLAR_WIDTH: f32 = 0.15;
    const PILLAR_SPACING: f32 = 1.6;
    mesh.cuboid(Vec3::new(-half_length, SKIRT_BOTTOM, -half_width), Vec3::new(half_length, WINDOWS_BOTTOM, half_width), PAINTABLE, true);
    mesh.cuboid(Vec3::new(-half_length + 0.1, WINDOWS_BOTTOM, -half_width + 0.02), Vec3::new(half_length - 0.05, WINDOWS_TOP, half_width - 0.02), GLASS, false);
    mesh.cuboid(Vec3::new(-half_length, WINDOWS_TOP, -half_width), Vec3::new(half_length, BUS_ROOF, half_width), PAINTABLE, true);
    // pillars between windows
    let mut x = -half_length + PILLAR_START;
    while x < half_length - PILLAR_END_MARGIN {
        mesh.cuboid(Vec3::new(x, WINDOWS_BOTTOM, -half_width), Vec3::new(x + PILLAR_WIDTH, WINDOWS_TOP, half_width), PAINTABLE, true);
        x += PILLAR_SPACING;
    }
    mesh.glow_box(Vec3::new(half_length - 0.2, 2.5, -half_width + 0.3), Vec3::new(half_length + 0.03, 2.9, half_width - 0.3), BUS_DESTINATION_SIGN);
}

/// The van: a tall box with the cab's bonnet in front and a windscreen and side windows.
fn van_body(mesh: &mut MeshBuilder, half_length: f32, half_width: f32) {
    const BODY_BOTTOM: f32 = 0.35;
    const BONNET_LENGTH: f32 = 1.0;
    const BONNET_TOP: f32 = 1.15;
    mesh.cuboid(Vec3::new(-half_length, BODY_BOTTOM, -half_width), Vec3::new(half_length - BONNET_LENGTH, VAN_ROOF, half_width), PAINTABLE, true);
    mesh.cuboid(Vec3::new(half_length - BONNET_LENGTH, BODY_BOTTOM, -half_width), Vec3::new(half_length, BONNET_TOP, half_width), PAINTABLE, true);
    // sloped windscreen approximated with a glass block + roof lip
    mesh.cuboid(Vec3::new(half_length - BONNET_LENGTH, BONNET_TOP, -half_width + 0.05), Vec3::new(half_length - 0.35, 2.2, half_width - 0.05), GLASS, false);
    mesh.cuboid(Vec3::new(half_length - 1.6, 1.3, -half_width - 0.01), Vec3::new(half_length - BONNET_LENGTH, 1.95, half_width + 0.01), GLASS, false);
}

/// The hatchback, the sedan and the estate: a body, the glasshouse of the cabin (its back, front
/// and top differ between them), the roof and bumpers.
fn car_body(mesh: &mut MeshBuilder, kind: VehicleKind, half_length: f32, half_width: f32) {
    const BODY_BOTTOM: f32 = 0.32;
    const BELT_LINE: f32 = 0.95;
    const GLASS_INSET: f32 = 0.12;
    const ROOF_THICKNESS: f32 = 0.08;
    const ROOF_INSET: f32 = 0.05;
    const BUMPER_BOTTOM: f32 = 0.3;
    const BUMPER_TOP: f32 = 0.5;
    const BUMPER_HALF_DEPTH: f32 = 0.05;
    let (cabin_back, cabin_front, cabin_top) = match kind {
        VehicleKind::Hatchback => (-half_length + 0.25, half_length - 1.35, 1.48),
        VehicleKind::Sedan => (-half_length + 1.0, half_length - 1.45, 1.45),
        _ => (-half_length + 0.2, half_length - 1.45, 1.5),
    };
    mesh.cuboid(Vec3::new(-half_length, BODY_BOTTOM, -half_width), Vec3::new(half_length, BELT_LINE, half_width), PAINTABLE, true);
    mesh.cuboid(
        Vec3::new(cabin_back, BELT_LINE, -half_width + GLASS_INSET),
        Vec3::new(cabin_front, cabin_top - 0.06, half_width - GLASS_INSET),
        GLASS,
        false,
    );
    mesh.cuboid(
        Vec3::new(cabin_back + ROOF_INSET, cabin_top - ROOF_THICKNESS, -half_width + 0.14),
        Vec3::new(cabin_front - ROOF_INSET, cabin_top, half_width - 0.14),
        PAINTABLE,
        true,
    );
    // bumpers
    for end in [half_length, -half_length] {
        mesh.cuboid(
            Vec3::new(end - BUMPER_HALF_DEPTH, BUMPER_BOTTOM, -half_width + 0.05),
            Vec3::new(end + BUMPER_HALF_DEPTH, BUMPER_TOP, half_width - 0.05),
            TRIM,
            false,
        );
    }
}

/// Light on the road and around the lamps.
const ROAD_LIGHT_HEIGHT: f32 = 0.07;
const HEADLIGHT_REACH: f32 = 16.0;
const BEAM_CENTRE: [u8; 3] = [96, 84, 64];
const BEAM_EDGE: [u8; 3] = [26, 22, 18];
const DARK: [u8; 3] = [0, 0, 0];
const HEADLIGHT_HALO: [u8; 3] = [90, 84, 70];
const TAIL_LIGHT_HALO: [u8; 3] = [90, 6, 22];
const TAIL_LIGHT_POOL: [u8; 3] = [90, 8, 24];
const UNDERGLOW: [u8; 3] = [200, 200, 200];

/// Additive light around a vehicle: headlight beams, tail-light glow on the road and
/// underglow (the underglow is multiplied by the per-draw tint, black = off). Near the camera the
/// lights themselves (see `lights`) take over from the beams and the underglow.
pub fn build_glow(kind: VehicleKind, renderer: &Renderer) -> GpuMesh {
    /// The beams start just inside the car's width and spread this much past it at their end.
    const BEAM_START_INSET: f32 = 0.2;
    const BEAM_SPREAD: f32 = 3.5;
    /// Halos round the lamps, this far in from the sides.
    const LAMP_INSET: f32 = 0.35;
    const LAMP_HEIGHT: f32 = 0.79;
    /// Red light on the road behind the car.
    const TAIL_POOL_BEHIND: f32 = 0.6;
    const TAIL_POOL_LENGTH: f32 = 2.0;
    const TAIL_POOL_SPREAD: f32 = 0.4;
    /// The underglow reaches this far past the car's length and width.
    const UNDERGLOW_LENGTH_REACH: f32 = 1.4;
    const UNDERGLOW_WIDTH_REACH: f32 = 1.3;

    let spec = kind.spec();
    let (half_length, half_width) = (spec.length * 0.5, spec.width * 0.5);
    let mut mesh = MeshBuilder::new();
    let y = ROAD_LIGHT_HEIGHT;
    // headlight beams: two quads per beam, bright along the middle, fading to the sides and the far end
    let (near_width, far_width) = (half_width - BEAM_START_INSET, half_width + BEAM_SPREAD);
    let far = half_length + HEADLIGHT_REACH;
    mesh.quad_with_corner_colors(
        [Vec3::new(half_length, y, -near_width), Vec3::new(half_length, y, 0.0), Vec3::new(far, y, 0.0), Vec3::new(far, y, -far_width)],
        [BEAM_EDGE, BEAM_CENTRE, DARK, DARK],
        MATERIAL_POOL,
    );
    mesh.quad_with_corner_colors(
        [Vec3::new(half_length, y, 0.0), Vec3::new(half_length, y, near_width), Vec3::new(far, y, far_width), Vec3::new(far, y, 0.0)],
        [BEAM_CENTRE, BEAM_EDGE, DARK, DARK],
        MATERIAL_POOL,
    );
    for side in [-1.0f32, 1.0] {
        let z = side * (half_width - LAMP_INSET);
        mesh.glow_fan(Vec3::new(half_length + 0.1, LAMP_HEIGHT, z), Vec3::Z * 0.35, Vec3::Y * 0.25, HEADLIGHT_HALO, MATERIAL_ADDITIVE);
        mesh.glow_fan(Vec3::new(-half_length - 0.08, LAMP_HEIGHT, z), Vec3::Z * 0.32, Vec3::Y * 0.22, TAIL_LIGHT_HALO, MATERIAL_ADDITIVE);
    }
    mesh.glow_fan(Vec3::new(-half_length - TAIL_POOL_BEHIND, y, 0.0), Vec3::X * TAIL_POOL_LENGTH, Vec3::Z * (half_width + TAIL_POOL_SPREAD), TAIL_LIGHT_POOL, MATERIAL_POOL);
    // underglow
    mesh.glow_fan(
        Vec3::new(0.0, y, 0.0),
        Vec3::X * (half_length + UNDERGLOW_LENGTH_REACH),
        Vec3::Z * (half_width + UNDERGLOW_WIDTH_REACH),
        UNDERGLOW,
        MATERIAL_POOL_TINT,
    );
    renderer.upload(&mesh).unwrap()
}
