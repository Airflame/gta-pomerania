//! Models of the cars (in local space: +x forward, y up, z right, wheels at y = 0) and their
//! lights: headlight beams, tail-light glow on the road and underglow.

use super::parts::{hull, lamps, number_plates, painted_beam, seams, wheel, wheel_arch, wing_mirrors, Section, LAMP_INSET};
use super::{BUS_ROOF, VAN_ROOF};
use crate::render::{GpuMesh, MeshBuilder, Renderer, MATERIAL_ADDITIVE, MATERIAL_POOL, MATERIAL_POOL_TINT};
use crate::vehicle::{VehicleKind, GLASS, PAINTABLE, TRIM};
use macroquad::math::Vec3;

pub(super) const BUS_DESTINATION_SIGN: [u8; 3] = [255, 150, 60];

/// How far the foot of the windscreen lies behind the front of the vehicle, m (the bus has its
/// windscreen at the very front).
fn bonnet_length(kind: VehicleKind) -> f32 {
    match kind {
        VehicleKind::Bus => 0.0,
        VehicleKind::Van => 0.45,
        VehicleKind::Hatchback => 1.0,
        _ => 1.1,
    }
}

impl VehicleKind {
    /// Eye of the hood camera in model space: just before the windscreen, over the bonnet if there
    /// is one.
    pub fn hood_eye(self) -> Vec3 {
        /// So far before the foot of the windscreen (the bus's is upright), the near plane does not
        /// cut into the body even when looking to the side.
        const BEFORE_SCREEN: f32 = 0.1;
        const BEFORE_BUS_SCREEN: f32 = 0.35;
        let screen_foot = self.spec().length * 0.5 - bonnet_length(self);
        match self {
            VehicleKind::Bus => Vec3::new(screen_foot + BEFORE_BUS_SCREEN, 2.0, 0.0),
            VehicleKind::Van => Vec3::new(screen_foot + BEFORE_SCREEN, 1.7, 0.0),
            _ => Vec3::new(screen_foot + BEFORE_SCREEN, 1.35, 0.0),
        }
    }
}

/// Body of a car (painted with the per-draw tint).
pub fn build_model(kind: VehicleKind, renderer: &Renderer) -> GpuMesh {
    renderer.upload(&model_mesh(kind)).unwrap()
}

/// The mesh of `build_model`.
pub(super) fn model_mesh(kind: VehicleKind) -> MeshBuilder {
    let spec = kind.spec();
    let (half_length, half_width) = (spec.length * 0.5, spec.width * 0.5);
    let mut mesh = MeshBuilder::new();
    match kind {
        VehicleKind::Bus => bus_body(&mut mesh, half_length, half_width),
        VehicleKind::Van => van_body(&mut mesh, half_length, half_width),
        _ => car_body(&mut mesh, kind, half_length, half_width),
    }
    lamps(&mut mesh, half_length, half_width, if kind == VehicleKind::Bus { 0.7 } else { 0.72 });
    number_plates(&mut mesh, half_length);
    // wheels on the axles, this far in from the sides
    const WHEEL_INSET: f32 = 0.12;
    let wheel_radius = if kind == VehicleKind::Bus { 0.5 } else { 0.33 };
    let half_wheelbase = spec.wheelbase * 0.5;
    for axle in [-half_wheelbase, half_wheelbase] {
        for side in [-1.0f32, 1.0] {
            wheel_arch(&mut mesh, axle, wheel_radius, half_width, side);
            wheel(&mut mesh, Vec3::new(axle, wheel_radius, side * (half_width - WHEEL_INSET)), wheel_radius, side);
        }
    }
    mesh
}

/// The city bus: a skirt, a band of windows with pillars between them, two double doors on the
/// kerb side, the air conditioning on the roof and a lit destination sign over the windscreen.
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
    // the deep windscreen
    mesh.cuboid(Vec3::new(half_length - 0.1, 1.05, -half_width + 0.12), Vec3::new(half_length + 0.015, WINDOWS_TOP, half_width - 0.12), GLASS, false);
    // double doors: panes in dark frames
    for (from, to) in [(half_length - 1.75, half_length - 0.45), (-1.2, 0.3)] {
        let middle = (from + to) * 0.5;
        mesh.cuboid(Vec3::new(from, 0.42, half_width - 0.05), Vec3::new(to, WINDOWS_TOP, half_width + 0.012), TRIM, false);
        for (pane_from, pane_to) in [(from + 0.06, middle - 0.03), (middle + 0.03, to - 0.06)] {
            mesh.cuboid(Vec3::new(pane_from, 0.55, half_width - 0.05), Vec3::new(pane_to, WINDOWS_TOP - 0.08, half_width + 0.02), GLASS, false);
        }
    }
    // a rubbing strip along the skirt, the bumpers and the engine's grille
    mesh.cuboid(Vec3::new(-half_length + 0.05, 0.92, -half_width - 0.012), Vec3::new(half_length - 0.05, 0.98, half_width + 0.012), TRIM, false);
    mesh.cuboid(Vec3::new(-half_length - 0.04, 0.32, -half_width + 0.04), Vec3::new(half_length + 0.04, 0.55, half_width - 0.04), TRIM, false);
    mesh.cuboid(Vec3::new(-half_length - 0.015, 0.95, -0.8), Vec3::new(-half_length, 1.25, 0.8), TRIM, false);
    // air conditioning and roof hatches
    hull(mesh, Section::new(-2.6, 0.4, 0.85, BUS_ROOF - 0.02), Section::new(-2.4, 0.2, 0.7, BUS_ROOF + 0.24), PAINTABLE, true);
    for x in [-4.4, 2.6] {
        mesh.cuboid(Vec3::new(x - 0.4, BUS_ROOF - 0.02, -0.4), Vec3::new(x + 0.4, BUS_ROOF + 0.07, 0.4), TRIM, false);
    }
    // mirrors hang from arms before the windscreen's corners
    for side in [-1.0f32, 1.0] {
        let (inner, outer) = (side * (half_width - 0.05), side * (half_width + 0.22));
        mesh.beam(Vec3::new(half_length - 0.05, 2.5, inner), Vec3::new(half_length + 0.22, 2.42, outer), 0.02, TRIM);
        mesh.cuboid(Vec3::new(half_length + 0.17, 1.95, outer - 0.11), Vec3::new(half_length + 0.27, 2.42, outer + 0.11), TRIM, false);
    }
    mesh.glow_box(Vec3::new(half_length - 0.2, 2.5, -half_width + 0.3), Vec3::new(half_length + 0.03, 2.9, half_width - 0.3), BUS_DESTINATION_SIGN);
}

/// The van: a tall box with a short bonnet, a raked windscreen, a cab with side windows, a sliding
/// door and double doors at the back.
fn van_body(mesh: &mut MeshBuilder, half_length: f32, half_width: f32) {
    const BODY_BOTTOM: f32 = 0.35;
    const BONNET_LENGTH: f32 = 1.0;
    const BONNET_TOP: f32 = 1.15;
    /// The windscreen's top lies this far behind its foot.
    const WINDSCREEN_RAKE: f32 = 0.65;
    let cab_back = half_length - 1.9;
    let screen_foot = half_length - bonnet_length(VehicleKind::Van);
    let screen_top = screen_foot - WINDSCREEN_RAKE;
    // the box, slightly narrower at the roof
    mesh.cuboid(Vec3::new(-half_length, BODY_BOTTOM, -half_width), Vec3::new(half_length - BONNET_LENGTH, BONNET_TOP, half_width), PAINTABLE, true);
    hull(mesh, Section::new(-half_length, cab_back, half_width, BONNET_TOP), Section::new(-half_length + 0.06, cab_back, half_width - 0.07, VAN_ROOF), PAINTABLE, true);
    // the bonnet
    mesh.cuboid(Vec3::new(half_length - BONNET_LENGTH, BODY_BOTTOM, -half_width), Vec3::new(half_length, 0.9, half_width), PAINTABLE, true);
    hull(mesh, Section::new(half_length - BONNET_LENGTH, half_length, half_width, 0.9), Section::new(half_length - BONNET_LENGTH, half_length - 0.3, half_width - 0.04, BONNET_TOP), PAINTABLE, true);
    // the cab's glass, its roof and its pillars
    let (glass_foot, glass_top) = (half_width - 0.03, half_width - 0.10);
    hull(mesh, Section::new(cab_back, screen_foot, glass_foot, BONNET_TOP), Section::new(cab_back, screen_top, glass_top, VAN_ROOF - 0.1), GLASS, false);
    hull(mesh, Section::new(cab_back, screen_top + 0.03, half_width - 0.07, VAN_ROOF - 0.12), Section::new(cab_back, screen_top - 0.1, half_width - 0.1, VAN_ROOF), PAINTABLE, true);
    for side in [-1.0f32, 1.0] {
        painted_beam(mesh, Vec3::new(screen_foot, BONNET_TOP, side * glass_foot), Vec3::new(screen_top, VAN_ROOF - 0.1, side * glass_top), 0.04);
        painted_beam(mesh, Vec3::new(cab_back + 0.05, BONNET_TOP, side * glass_foot), Vec3::new(cab_back + 0.05, VAN_ROOF - 0.1, side * glass_top), 0.05);
    }
    // the cab's doors, the sliding door and its rail
    seams(mesh, &[cab_back, half_length - BONNET_LENGTH + 0.12, cab_back - 1.25], (0.42, half_width), (BONNET_TOP, half_width));
    mesh.cuboid(Vec3::new(-half_length + 0.3, 1.22, -half_width - 0.012), Vec3::new(cab_back - 1.25, 1.26, half_width + 0.012), TRIM, false);
    // the doors at the back, with their windows
    let back = -half_length;
    mesh.cuboid(Vec3::new(back - 0.008, 0.5, -0.012), Vec3::new(back + 0.05, 2.1, 0.012), TRIM, false);
    for side in [-1.0f32, 1.0] {
        let middle = side * 0.42;
        mesh.cuboid(Vec3::new(back - 0.01, 1.35, middle - 0.3), Vec3::new(back + 0.08, 1.95, middle + 0.3), GLASS, false);
    }
    // grille and bumpers
    mesh.cuboid(Vec3::new(half_length - 0.02, 0.66, -0.5), Vec3::new(half_length + 0.012, 0.86, 0.5), TRIM, false);
    for end in [half_length, -half_length] {
        mesh.cuboid(Vec3::new(end - 0.06, 0.3, -half_width + 0.03), Vec3::new(end + 0.06, 0.58, half_width - 0.03), TRIM, false);
    }
    wing_mirrors(mesh, Vec3::new(screen_foot - 0.35, 1.25, half_width), 0.3);
}

/// The hatchback, the sedan and the estate: sides that curve in at the sills and the belt line, a
/// bonnet (and the sedan's boot), and a cabin with raked screens (its back, top and rear screen
/// differ between them) between painted pillars, under the roof.
fn car_body(mesh: &mut MeshBuilder, kind: VehicleKind, half_length: f32, half_width: f32) {
    const SILL: f32 = 0.24;
    /// The body is widest at this height.
    const SHOULDER: f32 = 0.6;
    const BELT_LINE: f32 = 0.93;
    const BONNET_TOP: f32 = 0.98;
    const BUMPER_BOTTOM: f32 = 0.28;
    const BUMPER_TOP: f32 = 0.52;
    const BUMPER_HALF_DEPTH: f32 = 0.05;
    /// The windscreen's top lies this far behind its foot.
    const WINDSCREEN_RAKE: f32 = 0.65;
    // the cabin's back and top, and how far its rear screen reaches back at its foot and
    // in at its top
    let (cabin_back, cabin_top, rear_foot, rear_top) = match kind {
        VehicleKind::Hatchback => (-half_length + 0.25, 1.48, 0.12, 0.22),
        VehicleKind::Sedan => (-half_length + 1.0, 1.45, 0.45, 0.15),
        _ => (-half_length + 0.2, 1.5, 0.08, 0.14),
    };
    let belt_half_width = half_width - 0.04;
    hull(mesh, Section::new(-half_length + 0.06, half_length - 0.06, half_width - 0.06, SILL), Section::new(-half_length, half_length, half_width, SHOULDER), PAINTABLE, true);
    hull(mesh, Section::new(-half_length, half_length, half_width, SHOULDER), Section::new(-half_length + 0.05, half_length - 0.06, belt_half_width, BELT_LINE), PAINTABLE, true);
    // the bonnet and the boot, domed a little
    let screen_foot = half_length - bonnet_length(kind);
    let screen_top = screen_foot - WINDSCREEN_RAKE;
    let (rear_screen_foot, rear_screen_top) = (cabin_back - rear_foot, cabin_back + rear_top);
    hull(mesh, Section::new(screen_foot - 0.1, half_length - 0.06, belt_half_width, BELT_LINE), Section::new(screen_foot - 0.1, half_length - 0.35, half_width - 0.2, BONNET_TOP), PAINTABLE, true);
    if kind == VehicleKind::Sedan {
        hull(mesh, Section::new(-half_length + 0.05, rear_screen_foot + 0.1, belt_half_width, BELT_LINE), Section::new(-half_length + 0.12, rear_screen_foot + 0.1, half_width - 0.2, BONNET_TOP + 0.02), PAINTABLE, true);
    }
    // the cabin
    let (glass_foot, glass_top, glass_top_y) = (half_width - 0.07, half_width - 0.22, cabin_top - 0.06);
    hull(mesh, Section::new(rear_screen_foot, screen_foot, glass_foot, BELT_LINE), Section::new(rear_screen_top, screen_top, glass_top, glass_top_y), GLASS, false);
    hull(mesh, Section::new(rear_screen_top - 0.03, screen_top + 0.03, glass_top + 0.03, glass_top_y - 0.01), Section::new(rear_screen_top + 0.1, screen_top - 0.12, glass_top - 0.07, cabin_top), PAINTABLE, true);
    let middle_pillar = (rear_screen_top + screen_top) * 0.5 + 0.05;
    for side in [-1.0f32, 1.0] {
        for (foot, top) in [(screen_foot, screen_top), (middle_pillar, middle_pillar), (rear_screen_foot, rear_screen_top)] {
            painted_beam(mesh, Vec3::new(foot, BELT_LINE, side * glass_foot), Vec3::new(top, glass_top_y, side * glass_top), 0.032);
        }
    }
    // the doors: their seams and handles
    let front_door = screen_foot - 0.18;
    let rear_door = middle_pillar - 0.85;
    for (from, to) in [((SILL + 0.1, half_width - 0.04), (SHOULDER, half_width)), ((SHOULDER, half_width), (BELT_LINE, belt_half_width))] {
        seams(mesh, &[front_door, middle_pillar, rear_door], from, to);
    }
    for handle in [middle_pillar + 0.18, rear_door + 0.18] {
        for side in [-1.0f32, 1.0] {
            let middle = side * (half_width - 0.01);
            mesh.cuboid(Vec3::new(handle - 0.09, 0.80, middle - 0.02), Vec3::new(handle + 0.09, 0.83, middle + 0.02), TRIM, false);
        }
    }
    wing_mirrors(mesh, Vec3::new(front_door - 0.05, 0.96, half_width - 0.04), 0.14);
    // bumpers, the grille and the exhaust
    for end in [half_length, -half_length] {
        mesh.cuboid(
            Vec3::new(end - BUMPER_HALF_DEPTH, BUMPER_BOTTOM, -half_width + 0.05),
            Vec3::new(end + BUMPER_HALF_DEPTH, BUMPER_TOP, half_width - 0.05),
            TRIM,
            false,
        );
    }
    mesh.cuboid(Vec3::new(half_length - 0.06, 0.64, -0.34), Vec3::new(half_length + 0.005, 0.80, 0.34), TRIM, false);
    mesh.cuboid(Vec3::new(-half_length - 0.08, 0.24, half_width - 0.5), Vec3::new(-half_length + 0.1, 0.3, half_width - 0.42), [120, 120, 126], false);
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
    /// Halos round the lamps.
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
