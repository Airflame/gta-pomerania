//! Models of the aircraft (in local space: +x forward, y up, z right, wheels at y = 0) and the
//! meshes drawn with them: shadows, the propeller, the jet's afterburner, the tractor beam.

use super::beam::{BEAM_RADIUS, BEAM_RANGE, BEAM_TOP, BELLY};
use super::AIRCRAFT;
use crate::render::{shade, GpuMesh, Light, MeshBuilder, Renderer, MATERIAL_ADDITIVE_TINT, MATERIAL_GLOW, MATERIAL_PLAIN, MATERIAL_POOL_TINT, MATERIAL_TINT};
use crate::vehicle::{Vehicle, VehicleKind, GLASS, MODEL_LIFT, PAINTABLE, TRIM, TYRE};
use crate::world::World;
use macroquad::math::{Mat4, Quat, Vec2, Vec3};
use std::f32::consts::{PI, TAU};

/// Colour of the shadows of aircraft on the ground.
const SHADOW: [u8; 3] = [22, 18, 34];
/// Navigation lights: red on the left wing tip, green on the right, white on the tail; and the
/// halos around them.
pub(super) const PORT_LIGHT: [u8; 3] = [255, 40, 60];
pub(super) const STARBOARD_LIGHT: [u8; 3] = [60, 255, 120];
pub(super) const TAIL_LIGHT: [u8; 3] = [255, 255, 255];
const PORT_HALO: [u8; 3] = [150, 12, 30];
const STARBOARD_HALO: [u8; 3] = [16, 150, 60];
const TAIL_HALO: [u8; 3] = [110, 110, 110];
const NAVIGATION_HALO_SIZE: f32 = 0.6;
/// Struts and landing-gear legs.
const STRUT: [u8; 3] = [196, 196, 204];

/// Body of an aircraft (painted with the per-draw tint).
pub fn build_model(kind: VehicleKind, renderer: &Renderer) -> GpuMesh {
    match kind {
        VehicleKind::Jet => build_jet(renderer),
        VehicleKind::Saucer => build_saucer(renderer),
        _ => build_plane(renderer),
    }
}

/// Lights of an aircraft for the additive pass (tinted, so they stay on by day, dimmer).
pub fn build_glow(kind: VehicleKind, renderer: &Renderer) -> GpuMesh {
    match kind {
        VehicleKind::Jet => build_jet_glow(renderer),
        VehicleKind::Saucer => build_saucer_glow(renderer),
        _ => build_plane_glow(renderer),
    }
}

/// Flat silhouette of an aircraft, drawn on the ground below it as a shadow.
fn build_shadow(kind: VehicleKind, renderer: &Renderer) -> GpuMesh {
    let mut mesh = MeshBuilder::new();
    match kind {
        VehicleKind::Jet => jet_shadow(&mut mesh),
        VehicleKind::Saucer => saucer_shadow(&mut mesh),
        _ => plane_shadow(&mut mesh),
    }
    renderer.upload(&mesh).unwrap()
}

impl Vehicle {
    /// Transform of the body and its lights: a saucer spins about its axis.
    pub fn body_transform(&self) -> Mat4 {
        match &self.flight {
            Some(flight) if self.kind == VehicleKind::Saucer => self.transform() * Mat4::from_rotation_y(flight.spin),
            _ => self.transform(),
        }
    }
}

/// Shadows are drawn under aircraft flying between these heights, this far above the ground.
const SHADOW_MIN_ALTITUDE: f32 = 0.3;
const SHADOW_MAX_ALTITUDE: f32 = 150.0;
const SHADOW_LIFT: f32 = 0.6;
/// Brightness of the afterburner at idle, and how it grows with the throttle squared; it
/// flickers by this share at this rate (rad/s).
const AFTERBURNER_IDLE: f32 = 0.12;
const AFTERBURNER_GAIN: f32 = 1.5;
const AFTERBURNER_FLICKER: f32 = 0.08;
const AFTERBURNER_FLICKER_RATE: f32 = 37.0;
/// The tractor beam ends this far above the ground and is not drawn shorter than this. Its
/// brightness at full strength flickers by this much at this rate (rad/s).
const BEAM_GROUND_CLEARANCE: f32 = 0.15;
const MIN_BEAM_LENGTH: f32 = 0.5;
const BEAM_BRIGHTNESS: f32 = 1.6;
const BEAM_FLICKER: f32 = 0.15;
const BEAM_FLICKER_RATE: f32 = 23.0;
/// Rings rising in the beam, each taking 1 / this many seconds to climb it.
const BEAM_RINGS: usize = 4;
const BEAM_RING_RATE: f32 = 0.45;
/// The pool of light where the beam meets the ground: its colour, and how far it reaches past
/// the beam (m).
const BEAM_POOL: [u8; 3] = [70, 210, 150];
const BEAM_POOL_REACH: f32 = 0.8;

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
    pub fn new(renderer: &Renderer) -> Meshes {
        Meshes {
            shadows: AIRCRAFT.iter().map(|kind| build_shadow(*kind, renderer)).collect(),
            propeller: build_propeller(renderer),
            afterburner: build_afterburner(renderer),
            beam: build_beam(renderer),
            beam_ring: build_beam_ring(renderer),
        }
    }

    /// Opaque pass: the turning propeller of a plane.
    pub fn draw_parts(&self, renderer: &Renderer, vehicle: &Vehicle) {
        if let (VehicleKind::Plane, Some(flight)) = (vehicle.kind, &vehicle.flight) {
            let transform = vehicle.transform() * Mat4::from_translation(PROP_HUB) * Mat4::from_rotation_x(flight.spin);
            renderer.draw(&self.propeller, transform, [1.0; 3]);
        }
    }

    /// Opaque pass: the shadow straight below a flying aircraft, squashed by the pitch and the bank
    /// (only while the sun or the moon casts no shadows of its own).
    pub fn draw_shadow(&self, renderer: &Renderer, world: &World, vehicle: &Vehicle) {
        if renderer.casts_sun_shadows() {
            return;
        }
        let Some(flight) = vehicle.flight.as_ref().filter(|flight| flight.altitude > SHADOW_MIN_ALTITUDE && flight.altitude < SHADOW_MAX_ALTITUDE) else { return };
        let Some(kind_index) = AIRCRAFT.iter().position(|kind| *kind == vehicle.kind) else { return };
        let ground = world.surface_height(vehicle.position, vehicle.y);
        let transform = Mat4::from_scale_rotation_translation(
            Vec3::new(flight.pitch.cos(), 1.0, flight.roll.cos()),
            Quat::from_rotation_y(-vehicle.heading),
            Vec3::new(vehicle.position.x, ground + SHADOW_LIFT, vehicle.position.y),
        );
        renderer.draw(&self.shadows[kind_index], transform, [1.0; 3]);
    }

    /// Additive pass: the flames of a jet's afterburner, growing with the throttle.
    pub fn draw_lights(&self, renderer: &Renderer, vehicle: &Vehicle) {
        if let (VehicleKind::Jet, Some(flight)) = (vehicle.kind, &vehicle.flight)
            && vehicle.is_player
        {
            let throttle = flight.throttle;
            let flicker = 1.0 + AFTERBURNER_FLICKER * (renderer.time * AFTERBURNER_FLICKER_RATE).sin();
            renderer.draw(&self.afterburner, vehicle.transform(), [(AFTERBURNER_IDLE + AFTERBURNER_GAIN * throttle * throttle) * flicker; 3]);
        }
    }

    /// Additive pass: a saucer's tractor beam, a cone of light down to the ground with rings
    /// rising in it.
    pub fn draw_beam(&self, renderer: &Renderer, world: &World, vehicle: &Vehicle) {
        let Some(BeamSpan { top, length, brightness }) = beam_span(world, vehicle, renderer.time) else { return };
        let Some(flight) = &vehicle.flight else { return };
        let spin = Quat::from_rotation_y(flight.spin);
        let on_axis = |y: f32| Vec3::new(vehicle.position.x, y, vehicle.position.y);
        renderer.draw(&self.beam, Mat4::from_scale_rotation_translation(Vec3::new(1.0, length, 1.0), spin, on_axis(top)), [brightness; 3]);
        for ring in 0..BEAM_RINGS {
            // how far up the beam the ring is, 0..1
            let rise = (renderer.time * BEAM_RING_RATE + ring as f32 / BEAM_RINGS as f32).fract();
            let radius = BEAM_RADIUS + (BEAM_TOP - BEAM_RADIUS) * rise;
            let transform = Mat4::from_scale_rotation_translation(Vec3::new(radius, 1.0, radius), spin, on_axis(top - length * (1.0 - rise)));
            renderer.draw(&self.beam_ring, transform, [brightness * (rise * PI).sin(); 3]);
        }
    }
}

/// Where a saucer's tractor beam shines: from the emitter at `top`, `length` down, this bright.
struct BeamSpan {
    top: f32,
    length: f32,
    brightness: f32,
}

/// The span of `vehicle`'s tractor beam at `time` (s), if it is a saucer with its beam on.
fn beam_span(world: &World, vehicle: &Vehicle, time: f32) -> Option<BeamSpan> {
    let flight = vehicle.flight.as_ref().filter(|flight| flight.beam > 0.0 && flight.altitude > 0.0)?;
    let top = vehicle.y + BELLY;
    let ground = world.surface_height(vehicle.position, vehicle.y) + BEAM_GROUND_CLEARANCE;
    let length = (top - ground).min(BEAM_RANGE);
    if length < MIN_BEAM_LENGTH {
        return None;
    }
    let brightness = flight.beam * (BEAM_BRIGHTNESS + BEAM_FLICKER * (time * BEAM_FLICKER_RATE).sin());
    Some(BeamSpan { top, length, brightness })
}

/// The light a saucer's tractor beam throws on the scene near the camera (see `render::lights`),
/// at `time` (s): green, down the beam, its edge where the beam's pool ends.
pub fn beam_light(world: &World, vehicle: &Vehicle, time: f32) -> Option<Light> {
    /// The light is this bright (times the pool's colour and the beam's brightness), and reaches
    /// this share of the beam's length past the ground.
    const BEAM_LIGHT_BRIGHTNESS: f32 = 2.5;
    const BEAM_LIGHT_REACH: f32 = 1.3;
    let BeamSpan { top, length, brightness } = beam_span(world, vehicle, time)?;
    let cone = ((BEAM_RADIUS + BEAM_POOL_REACH) / length).atan();
    let position = Vec3::new(vehicle.position.x, top, vehicle.position.y);
    Some(Light::downward(position, BEAM_POOL, brightness * BEAM_LIGHT_BRIGHTNESS, length * BEAM_LIGHT_REACH, cone))
}

/// Triangle with its face shading baked; `outward` is any direction on its outer side.
fn shaded_triangle(mesh: &mut MeshBuilder, corners: [Vec3; 3], color: [u8; 3], material: u8, outward: Vec3) {
    let [corner_a, corner_b, corner_c] = corners;
    let normal = (corner_b - corner_a).cross(corner_c - corner_a).normalize_or_zero();
    let normal = if normal.dot(outward) < 0.0 { -normal } else { normal };
    mesh.triangle_with_material(corner_a, corner_b, corner_c, shade(color, normal), material);
}

/// Quad (corners in order around it) with its face shading baked.
fn shaded_quad(mesh: &mut MeshBuilder, corners: [Vec3; 4], color: [u8; 3], material: u8, outward: Vec3) {
    let normal = (corners[1] - corners[0]).cross(corners[2] - corners[0]).normalize_or_zero();
    let normal = if normal.dot(outward) < 0.0 { -normal } else { normal };
    let shaded = shade(color, normal);
    mesh.quad_with_corner_colors(corners, [shaded; 4], material);
}

/// The point at `radius` and height `y` on the `step`th of `sides` spokes around the y axis.
fn around_axis(step: usize, sides: usize, radius: f32, y: f32) -> Vec3 {
    let angle = step as f32 / sides as f32 * TAU;
    Vec3::new(angle.cos() * radius, y, angle.sin() * radius)
}

/// Surface of revolution about the y axis through the (radius, height) points of `profile`,
/// shaded outwards from the height `centre_y` (the middle of the body it belongs to).
fn lathe(mesh: &mut MeshBuilder, profile: &[(f32, f32)], sides: usize, color: [u8; 3], material: u8, centre_y: f32) {
    /// Profile points closer than this (squared) are one point on the axis.
    const ON_AXIS: f32 = 1e-8;
    for segment in profile.windows(2) {
        let [(radius_a, y_a), (radius_b, y_b)] = [segment[0], segment[1]];
        for step in 0..sides {
            let corners = [
                around_axis(step, sides, radius_a, y_a),
                around_axis(step + 1, sides, radius_a, y_a),
                around_axis(step + 1, sides, radius_b, y_b),
                around_axis(step, sides, radius_b, y_b),
            ];
            let middle = (corners[0] + corners[1] + corners[2] + corners[3]) * 0.25;
            let outward = middle - Vec3::new(0.0, centre_y, 0.0);
            if corners[2].distance_squared(corners[3]) < ON_AXIS {
                shaded_triangle(mesh, [corners[0], corners[1], corners[2]], color, material, outward);
            } else if corners[0].distance_squared(corners[1]) < ON_AXIS {
                shaded_triangle(mesh, [corners[0], corners[2], corners[3]], color, material, outward);
            } else {
                shaded_quad(mesh, corners, color, material, outward);
            }
        }
    }
}

/// Box over the `x` and `y` ranges, and the `z` range on the side `side` (-1 left, +1 right) of
/// the centre line.
fn side_box(mesh: &mut MeshBuilder, x: (f32, f32), y: (f32, f32), z: (f32, f32), side: f32, color: [u8; 3], tinted: bool) {
    let (z_inner, z_outer) = (side * z.0, side * z.1);
    mesh.cuboid(Vec3::new(x.0, y.0, z_inner.min(z_outer)), Vec3::new(x.1, y.1, z_inner.max(z_outer)), color, tinted);
}

/// Halo of a light: three crossed fans.
fn halo(mesh: &mut MeshBuilder, centre: Vec3, size: f32, color: [u8; 3]) {
    mesh.glow_fan(centre, Vec3::X * size, Vec3::Y * size, color, MATERIAL_ADDITIVE_TINT);
    mesh.glow_fan(centre, Vec3::Z * size, Vec3::Y * size, color, MATERIAL_ADDITIVE_TINT);
    mesh.glow_fan(centre, Vec3::X * size, Vec3::Z * size, color, MATERIAL_ADDITIVE_TINT);
}

/// Halos around the three navigation lights.
fn navigation_halos(mesh: &mut MeshBuilder, port: Vec3, starboard: Vec3, tail: Vec3) {
    for (centre, color) in [(port, PORT_HALO), (starboard, STARBOARD_HALO), (tail, TAIL_HALO)] {
        halo(mesh, centre, NAVIGATION_HALO_SIZE, color);
    }
}

// ---------------------------------------------------------------------------------------------
// Prop plane

/// Propeller hub in plane space.
const PROP_HUB: Vec3 = Vec3::new(3.55, 1.45, 0.0);
/// The high wing: chord (back, front), underside, top and half span.
const PLANE_WING_BACK: f32 = -0.45;
const PLANE_WING_FRONT: f32 = 1.15;
const PLANE_WING_BOTTOM: f32 = 2.6;
const PLANE_WING_TOP: f32 = 2.78;
const PLANE_HALF_SPAN: f32 = 5.2;
/// The tailplane: chord and half span.
const PLANE_TAILPLANE_BACK: f32 = -4.6;
const PLANE_TAILPLANE_FRONT: f32 = -3.5;
const PLANE_TAILPLANE_HALF_SPAN: f32 = 1.9;
/// The fuselage from the tail to the spinner, and its greatest half width (for the shadow).
const PLANE_TAIL: f32 = -4.5;
const PLANE_SPINNER_TIP: f32 = 3.4;
const PLANE_SHADOW_HALF_WIDTH: f32 = 0.6;

/// High-wing light aircraft, wheels at y = 0, nose along +x. The propeller is a separate mesh
/// (see `build_propeller`, mounted at `PROP_HUB`).
fn build_plane(renderer: &Renderer) -> GpuMesh {
    const WING_PAINT: [u8; 3] = [238, 236, 232];
    const STRUT_HALF_WIDTH: f32 = 0.05;
    /// Painted wing tips, from this far out (standing a little proud of the wing).
    const WING_TIP_START: f32 = 4.5;
    /// Main wheels this far out from the centre line.
    const MAIN_WHEEL_OFFSET: f32 = 1.25;
    const LANDING_LIGHT: [u8; 3] = [255, 248, 220];

    let mut mesh = MeshBuilder::new();
    // fuselage: cabin, tail cone in two steps, engine cowling
    for (min, max) in [
        (Vec3::new(-1.6, 0.8, -0.62), Vec3::new(2.3, 2.15, 0.62)),
        (Vec3::new(-3.2, 1.15, -0.45), Vec3::new(-1.6, 2.1, 0.45)),
        (Vec3::new(PLANE_TAIL, 1.45, -0.28), Vec3::new(-3.2, 2.05, 0.28)),
        (Vec3::new(2.3, 0.95, -0.52), Vec3::new(3.3, 1.95, 0.52)),
    ] {
        mesh.cuboid(min, max, PAINTABLE, true);
    }
    // spinner
    mesh.cuboid(Vec3::new(3.3, 1.3, -0.16), Vec3::new(PROP_HUB.x, 1.6, 0.16), TRIM, false);
    // windscreen under the wing and a band of side windows
    mesh.cuboid(Vec3::new(-0.4, 2.15, -0.5), Vec3::new(1.7, PLANE_WING_BOTTOM, 0.5), GLASS, false);
    mesh.cuboid(Vec3::new(-0.7, 1.55, -0.64), Vec3::new(1.65, 2.05, 0.64), GLASS, false);
    // high wing with painted tips, struts down to the fuselage
    mesh.cuboid(
        Vec3::new(PLANE_WING_BACK, PLANE_WING_BOTTOM, -PLANE_HALF_SPAN),
        Vec3::new(PLANE_WING_FRONT, PLANE_WING_TOP, PLANE_HALF_SPAN),
        WING_PAINT,
        false,
    );
    for side in [-1.0f32, 1.0] {
        mesh.cuboid(Vec3::new(-0.47, 2.58, side * WING_TIP_START - 0.02), Vec3::new(1.17, 2.8, side * 5.22), PAINTABLE, true);
        mesh.beam(Vec3::new(0.4, 0.95, side * 0.6), Vec3::new(0.55, PLANE_WING_BOTTOM, side * 2.7), STRUT_HALF_WIDTH, STRUT);
    }
    // tail: stabiliser and fin
    mesh.cuboid(
        Vec3::new(PLANE_TAILPLANE_BACK, 1.75, -PLANE_TAILPLANE_HALF_SPAN),
        Vec3::new(PLANE_TAILPLANE_FRONT, 1.86, PLANE_TAILPLANE_HALF_SPAN),
        WING_PAINT,
        false,
    );
    mesh.cuboid(Vec3::new(-4.65, 2.05, -0.06), Vec3::new(-3.6, 3.3, 0.06), PAINTABLE, true);
    mesh.cuboid(Vec3::new(-3.6, 2.05, -0.06), Vec3::new(-3.1, 2.5, 0.06), PAINTABLE, true);
    // landing gear: nose wheel and the main wheels on sprung legs
    mesh.cuboid(Vec3::new(2.55, 0.0, -0.08), Vec3::new(2.95, 0.4, 0.08), TYRE, false);
    mesh.beam(Vec3::new(2.75, 0.2, 0.0), Vec3::new(2.7, 0.96, 0.0), STRUT_HALF_WIDTH, STRUT);
    for side in [-1.0f32, 1.0] {
        let z = side * MAIN_WHEEL_OFFSET;
        mesh.cuboid(Vec3::new(-0.55, 0.0, z - 0.1), Vec3::new(-0.05, 0.5, z + 0.1), TYRE, false);
        mesh.beam(Vec3::new(-0.3, 0.25, z), Vec3::new(-0.15, 0.85, side * 0.55), STRUT_HALF_WIDTH, STRUT);
    }
    // navigation lights at the wing tips and on the fin; landing light in the left wing
    mesh.glow_box(Vec3::new(0.2, PLANE_WING_BOTTOM, -5.32), Vec3::new(0.5, PLANE_WING_TOP, -PLANE_HALF_SPAN), PORT_LIGHT);
    mesh.glow_box(Vec3::new(0.2, PLANE_WING_BOTTOM, PLANE_HALF_SPAN), Vec3::new(0.5, PLANE_WING_TOP, 5.32), STARBOARD_LIGHT);
    mesh.glow_box(Vec3::new(-4.72, 3.18, -0.08), Vec3::new(-4.6, 3.32, 0.08), TAIL_LIGHT);
    mesh.glow_box(Vec3::new(PLANE_WING_FRONT, 2.63, -2.3), Vec3::new(1.19, 2.75, -1.8), LANDING_LIGHT);
    renderer.upload(&mesh).unwrap()
}

/// Two-bladed propeller around the origin, turning about the x axis, with painted tips.
fn build_propeller(renderer: &Renderer) -> GpuMesh {
    const BLADE: [u8; 3] = [34, 32, 38];
    const BLADE_TIPS: [u8; 3] = [250, 210, 60];
    /// Blade length from the hub and where the painted tips start; half chord and thickness of
    /// the blades, and of the tips (a little proud of them).
    const RADIUS: f32 = 0.95;
    const TIP_START: f32 = 0.8;
    const HALF_CHORD: f32 = 0.09;
    const HALF_THICKNESS: f32 = 0.03;
    const TIP_HALF_CHORD: f32 = 0.095;
    const TIP_HALF_THICKNESS: f32 = 0.035;

    let mut mesh = MeshBuilder::new();
    mesh.cuboid(Vec3::new(-HALF_THICKNESS, -RADIUS, -HALF_CHORD), Vec3::new(HALF_THICKNESS, RADIUS, HALF_CHORD), BLADE, false);
    mesh.cuboid(Vec3::new(-TIP_HALF_THICKNESS, TIP_START, -TIP_HALF_CHORD), Vec3::new(TIP_HALF_THICKNESS, RADIUS, TIP_HALF_CHORD), BLADE_TIPS, false);
    mesh.cuboid(Vec3::new(-TIP_HALF_THICKNESS, -RADIUS, -TIP_HALF_CHORD), Vec3::new(TIP_HALF_THICKNESS, -TIP_START, TIP_HALF_CHORD), BLADE_TIPS, false);
    renderer.upload(&mesh).unwrap()
}

/// Halos around the plane's navigation lights.
fn build_plane_glow(renderer: &Renderer) -> GpuMesh {
    let mut mesh = MeshBuilder::new();
    navigation_halos(&mut mesh, Vec3::new(0.35, 2.69, -5.4), Vec3::new(0.35, 2.69, 5.4), Vec3::new(-4.7, 3.25, 0.0));
    renderer.upload(&mesh).unwrap()
}

/// The fuselage, the wing and the tailplane, flat.
fn plane_shadow(mesh: &mut MeshBuilder) {
    for (back, front, half_width) in [
        (PLANE_TAIL, PLANE_SPINNER_TIP, PLANE_SHADOW_HALF_WIDTH),
        (PLANE_WING_BACK, PLANE_WING_FRONT, PLANE_HALF_SPAN),
        (PLANE_TAILPLANE_BACK, PLANE_TAILPLANE_FRONT, PLANE_TAILPLANE_HALF_SPAN),
    ] {
        mesh.flat_quad(Vec2::new(back, -half_width), Vec2::new(front, -half_width), Vec2::new(front, half_width), Vec2::new(back, half_width), 0.0, SHADOW);
    }
}

// ---------------------------------------------------------------------------------------------
// Jet

/// The box of the fuselage: back, front (where the nose cone starts), bottom, top, middle
/// height and half width.
const JET_FUSELAGE_BACK: f32 = -5.4;
const JET_FUSELAGE_FRONT: f32 = 3.4;
const JET_FUSELAGE_BOTTOM: f32 = 0.95;
const JET_FUSELAGE_TOP: f32 = 1.95;
const JET_FUSELAGE_MIDDLE: f32 = 1.45;
const JET_FUSELAGE_HALF_WIDTH: f32 = 0.75;
/// Tip of the pointed nose.
const JET_NOSE_TIP: Vec3 = Vec3::new(6.4, 1.3, 0.0);
/// Wing outline on one side (+z): root front, root back, tip back, tip front.
const JET_WING: [(f32, f32); 4] = [(1.2, 0.75), (-4.4, 0.75), (-4.9, 4.7), (-3.7, 4.7)];
/// Tailplane outline on one side, as the wing.
const JET_TAILPLANE: [(f32, f32); 4] = [(-4.0, 0.75), (-5.9, 0.75), (-6.1, 2.7), (-5.2, 2.7)];
/// Exhaust nozzles: centres across, height of their axis, and where they end.
const JET_NOZZLES: [f32; 2] = [-0.42, 0.42];
const JET_NOZZLE_Y: f32 = 1.4;
const JET_NOZZLE_X: f32 = -6.0;

/// Twin-engined delta-wing jet, wheels at y = 0, nose along +x.
fn build_jet(renderer: &Renderer) -> GpuMesh {
    const PALE: [u8; 3] = [208, 210, 218];
    const INTAKE_DARK: [u8; 3] = [12, 12, 16];
    const NEON: [u8; 3] = [60, 230, 255];
    const NOZZLE_HEAT: [u8; 3] = [255, 110, 70];
    /// The spine behind the canopy: back, front, top and half width.
    const SPINE_BACK: f32 = -4.9;
    const SPINE_FRONT: f32 = 1.0;
    const SPINE_TOP: f32 = 2.2;
    const SPINE_HALF_WIDTH: f32 = 0.35;
    /// The bubble canopy: back, front (where the windscreen slopes down to its foot on the
    /// nose), height and half width.
    const CANOPY_BACK: f32 = 1.0;
    const CANOPY_FRONT: f32 = 2.6;
    const WINDSCREEN_FOOT: f32 = 3.6;
    const CANOPY_TOP: f32 = 2.45;
    const CANOPY_HALF_WIDTH: f32 = 0.42;
    /// The wing is a thin slab between these heights; its edges are shaded outwards from its
    /// middle.
    const WING_TOP: f32 = 1.42;
    const WING_BOTTOM: f32 = 1.3;
    const WING_MIDDLE: Vec3 = Vec3::new(-1.6, 1.36, 0.0);
    const TAILPLANE_Y: f32 = 1.48;
    /// One of the twin fins, canted outwards (corners as the wing, z out from the centre line).
    const FIN: [(f32, f32, f32); 4] = [(-2.9, 1.95, 0.45), (-5.4, 1.95, 0.45), (-5.7, 3.9, 1.15), (-4.7, 3.9, 1.15)];
    const FIN_CANT: f32 = 0.3;
    /// Nozzles and the glow inside them, as half sizes.
    const NOZZLE_RADIUS: f32 = 0.36;
    const NOZZLE_GLOW_RADIUS: f32 = 0.25;
    /// Nose wheel and the main wheels on their legs, this far out from the centre line.
    const MAIN_WHEEL_OFFSET: f32 = 1.1;

    let mut mesh = MeshBuilder::new();
    // fuselage, the spine behind the canopy and the pointed nose
    mesh.cuboid(
        Vec3::new(JET_FUSELAGE_BACK, JET_FUSELAGE_BOTTOM, -JET_FUSELAGE_HALF_WIDTH),
        Vec3::new(JET_FUSELAGE_FRONT, JET_FUSELAGE_TOP, JET_FUSELAGE_HALF_WIDTH),
        PAINTABLE,
        true,
    );
    mesh.cuboid(Vec3::new(SPINE_BACK, JET_FUSELAGE_TOP, -SPINE_HALF_WIDTH), Vec3::new(SPINE_FRONT, SPINE_TOP, SPINE_HALF_WIDTH), PAINTABLE, true);
    let nose_root = [
        Vec3::new(JET_FUSELAGE_FRONT, JET_FUSELAGE_BOTTOM, -JET_FUSELAGE_HALF_WIDTH),
        Vec3::new(JET_FUSELAGE_FRONT, JET_FUSELAGE_BOTTOM, JET_FUSELAGE_HALF_WIDTH),
        Vec3::new(JET_FUSELAGE_FRONT, JET_FUSELAGE_TOP, JET_FUSELAGE_HALF_WIDTH),
        Vec3::new(JET_FUSELAGE_FRONT, JET_FUSELAGE_TOP, -JET_FUSELAGE_HALF_WIDTH),
    ];
    for edge in 0..nose_root.len() {
        let (start, end) = (nose_root[edge], nose_root[(edge + 1) % nose_root.len()]);
        let outward = (start + end) * 0.5 - Vec3::new(JET_FUSELAGE_FRONT, JET_FUSELAGE_MIDDLE, 0.0);
        shaded_triangle(&mut mesh, [start, end, JET_NOSE_TIP], PAINTABLE, MATERIAL_TINT, outward);
    }
    // bubble canopy with a sloped windscreen
    mesh.cuboid(Vec3::new(CANOPY_BACK, JET_FUSELAGE_TOP, -CANOPY_HALF_WIDTH), Vec3::new(CANOPY_FRONT, CANOPY_TOP, CANOPY_HALF_WIDTH), GLASS, false);
    let (left, right) = (-CANOPY_HALF_WIDTH, CANOPY_HALF_WIDTH);
    shaded_quad(
        &mut mesh,
        [
            Vec3::new(CANOPY_FRONT, CANOPY_TOP, left),
            Vec3::new(CANOPY_FRONT, CANOPY_TOP, right),
            Vec3::new(WINDSCREEN_FOOT, JET_FUSELAGE_TOP, right),
            Vec3::new(WINDSCREEN_FOOT, JET_FUSELAGE_TOP, left),
        ],
        GLASS,
        MATERIAL_PLAIN,
        Vec3::new(1.0, 2.0, 0.0),
    );
    for z in [left, right] {
        let corners = [Vec3::new(CANOPY_FRONT, JET_FUSELAGE_TOP, z), Vec3::new(CANOPY_FRONT, CANOPY_TOP, z), Vec3::new(WINDSCREEN_FOOT, JET_FUSELAGE_TOP, z)];
        shaded_triangle(&mut mesh, corners, GLASS, MATERIAL_PLAIN, Vec3::Z * z);
    }
    for side in [-1.0f32, 1.0] {
        // air intakes along the sides, dark inside
        side_box(&mut mesh, (-1.8, 1.6), (JET_FUSELAGE_BOTTOM, 1.75), (JET_FUSELAGE_HALF_WIDTH, 1.2), side, PAINTABLE, true);
        side_box(&mut mesh, (1.6, 1.62), (1.0, 1.7), (0.78, 1.17), side, INTAKE_DARK, false);
        // delta wing: top, bottom and the edges of a thin slab (not the root, against the fuselage)
        let outline = JET_WING.map(|(x, z)| (x, z * side));
        let top = outline.map(|(x, z)| Vec3::new(x, WING_TOP, z));
        let bottom = outline.map(|(x, z)| Vec3::new(x, WING_BOTTOM, z));
        shaded_quad(&mut mesh, top, PAINTABLE, MATERIAL_TINT, Vec3::Y);
        shaded_quad(&mut mesh, bottom, PAINTABLE, MATERIAL_TINT, -Vec3::Y);
        for corner in 1..outline.len() {
            let next = (corner + 1) % outline.len();
            let middle = (top[corner] + top[next]) * 0.5;
            shaded_quad(&mut mesh, [top[corner], top[next], bottom[next], bottom[corner]], PALE, MATERIAL_PLAIN, middle - WING_MIDDLE);
        }
        // tailplane
        let tailplane = JET_TAILPLANE.map(|(x, z)| Vec3::new(x, TAILPLANE_Y, z * side));
        shaded_quad(&mut mesh, tailplane, PALE, MATERIAL_PLAIN, Vec3::Y);
        // twin fins, canted outwards
        let fin = FIN.map(|(x, y, z)| Vec3::new(x, y, side * z));
        shaded_quad(&mut mesh, fin, PAINTABLE, MATERIAL_TINT, Vec3::new(0.0, FIN_CANT, side));
        // neon stripe above the intake
        let first_vertex = mesh.vertices.len();
        side_box(&mut mesh, (-4.8, 3.2), (1.8, 1.88), (JET_FUSELAGE_HALF_WIDTH, 0.77), side, NEON, false);
        mesh.mark_self_lit(first_vertex, NEON);
    }
    // exhaust nozzles, glowing hot inside
    for z in JET_NOZZLES {
        mesh.cuboid(
            Vec3::new(JET_NOZZLE_X, JET_NOZZLE_Y - NOZZLE_RADIUS, z - NOZZLE_RADIUS),
            Vec3::new(JET_FUSELAGE_BACK, JET_NOZZLE_Y + NOZZLE_RADIUS, z + NOZZLE_RADIUS),
            TRIM,
            false,
        );
        mesh.glow_box(
            Vec3::new(JET_NOZZLE_X - 0.02, JET_NOZZLE_Y - NOZZLE_GLOW_RADIUS, z - NOZZLE_GLOW_RADIUS),
            Vec3::new(JET_NOZZLE_X + 0.02, JET_NOZZLE_Y + NOZZLE_GLOW_RADIUS, z + NOZZLE_GLOW_RADIUS),
            NOZZLE_HEAT,
        );
    }
    // landing gear
    mesh.cuboid(Vec3::new(3.75, 0.0, -0.09), Vec3::new(4.25, 0.5, 0.09), TYRE, false);
    mesh.beam(Vec3::new(4.0, 0.25, 0.0), Vec3::new(3.9, 0.96, 0.0), 0.05, STRUT);
    for side in [-1.0f32, 1.0] {
        let z = side * MAIN_WHEEL_OFFSET;
        mesh.cuboid(Vec3::new(-1.3, 0.0, z - 0.12), Vec3::new(-0.7, 0.6, z + 0.12), TYRE, false);
        mesh.beam(Vec3::new(-1.0, 0.3, z), Vec3::new(-1.0, 0.96, side * 0.85), 0.06, STRUT);
    }
    // navigation lights at the wing tips and on the spine
    mesh.glow_box(Vec3::new(-4.45, 1.28, -4.8), Vec3::new(-4.05, 1.44, -4.68), PORT_LIGHT);
    mesh.glow_box(Vec3::new(-4.45, 1.28, 4.68), Vec3::new(-4.05, 1.44, 4.8), STARBOARD_LIGHT);
    mesh.glow_box(Vec3::new(-5.0, 2.12, -0.08), Vec3::new(-4.88, 2.3, 0.08), TAIL_LIGHT);
    renderer.upload(&mesh).unwrap()
}

/// Halos around the jet's navigation lights.
fn build_jet_glow(renderer: &Renderer) -> GpuMesh {
    let mut mesh = MeshBuilder::new();
    navigation_halos(&mut mesh, Vec3::new(-4.25, 1.36, -4.95), Vec3::new(-4.25, 1.36, 4.95), Vec3::new(-5.0, 2.22, 0.0));
    renderer.upload(&mesh).unwrap()
}

/// Flames out of the jet's nozzles, drawn tinted by the throttle: a glow over the nozzle, a
/// long pink flame and a short white-hot core, each of two crossed fans.
fn build_afterburner(renderer: &Renderer) -> GpuMesh {
    const MOUTH: [u8; 3] = [255, 170, 120];
    const FLAME: [u8; 3] = [255, 90, 190];
    const CORE: [u8; 3] = [255, 235, 210];
    /// The glow over the nozzle sits this far behind it.
    const MOUTH_BEHIND: f32 = 0.05;
    const MOUTH_RADIUS: f32 = 0.5;
    /// Centres of the flame and the core behind the mouth, their half lengths and radii.
    const FLAME_BEHIND: f32 = 1.5;
    const FLAME_HALF_LENGTH: f32 = 1.6;
    const FLAME_RADIUS: f32 = 0.34;
    const CORE_BEHIND: f32 = 0.7;
    const CORE_HALF_LENGTH: f32 = 0.75;
    const CORE_RADIUS: f32 = 0.16;

    let mut mesh = MeshBuilder::new();
    for z in JET_NOZZLES {
        let mouth = Vec3::new(JET_NOZZLE_X - MOUTH_BEHIND, JET_NOZZLE_Y, z);
        mesh.glow_fan(mouth, Vec3::Z * MOUTH_RADIUS, Vec3::Y * MOUTH_RADIUS, MOUTH, MATERIAL_ADDITIVE_TINT);
        let flame = mouth - Vec3::X * FLAME_BEHIND;
        mesh.glow_fan(flame, Vec3::X * FLAME_HALF_LENGTH, Vec3::Y * FLAME_RADIUS, FLAME, MATERIAL_ADDITIVE_TINT);
        mesh.glow_fan(flame, Vec3::X * FLAME_HALF_LENGTH, Vec3::Z * FLAME_RADIUS, FLAME, MATERIAL_ADDITIVE_TINT);
        let core = mouth - Vec3::X * CORE_BEHIND;
        mesh.glow_fan(core, Vec3::X * CORE_HALF_LENGTH, Vec3::Y * CORE_RADIUS, CORE, MATERIAL_ADDITIVE_TINT);
        mesh.glow_fan(core, Vec3::X * CORE_HALF_LENGTH, Vec3::Z * CORE_RADIUS, CORE, MATERIAL_ADDITIVE_TINT);
    }
    renderer.upload(&mesh).unwrap()
}

/// The fuselage and its nose, the wings and the tailplanes, flat.
fn jet_shadow(mesh: &mut MeshBuilder) {
    /// The shadow of the nose cone starts here.
    const NOSE_ROOT: f32 = 4.0;
    let half_width = JET_FUSELAGE_HALF_WIDTH;
    mesh.flat_quad(
        Vec2::new(JET_NOZZLE_X, -half_width),
        Vec2::new(NOSE_ROOT, -half_width),
        Vec2::new(NOSE_ROOT, half_width),
        Vec2::new(JET_NOZZLE_X, half_width),
        0.0,
        SHADOW,
    );
    mesh.triangle(Vec3::new(NOSE_ROOT, 0.0, -half_width), Vec3::new(JET_NOSE_TIP.x, 0.0, 0.0), Vec3::new(NOSE_ROOT, 0.0, half_width), SHADOW);
    for side in [-1.0f32, 1.0] {
        for outline in [JET_WING, JET_TAILPLANE] {
            let corners = outline.map(|(x, z)| Vec2::new(x, z * side));
            mesh.flat_quad(corners[0], corners[1], corners[2], corners[3], 0.0, SHADOW);
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Flying saucer

/// Radius of the hull at its rim, and the band around the rim between these heights.
const SAUCER_RADIUS: f32 = 4.6;
const RIM_BOTTOM: f32 = 1.56;
const RIM_TOP: f32 = 1.74;
/// Lights around the rim: how many, radius, height and colours in turn.
pub(super) const RIM_LIGHTS: usize = 12;
const RIM_LIGHT_RADIUS: f32 = 4.62;
const RIM_LIGHT_HEIGHT: f32 = 1.65;
const RIM_COLORS: [[u8; 3]; 3] = [[255, 60, 180], [60, 240, 255], [255, 230, 80]];
/// The beam emitter (of radius `BEAM_TOP`) is set into the belly, at the model's height of the
/// saucer's `BELLY`.
const EMITTER_Y: f32 = BELLY - MODEL_LIFT;

/// Centre and colour of the rim light `index`.
pub(super) fn rim_light(index: usize) -> (Vec3, [u8; 3]) {
    (around_axis(index, RIM_LIGHTS, RIM_LIGHT_RADIUS, RIM_LIGHT_HEIGHT), RIM_COLORS[index % RIM_COLORS.len()])
}

/// Classic flying saucer: a lens-shaped hull with a band of lights around the rim, a glass dome
/// on top and the beam emitter underneath; three landing legs, the pads at y = 0.
fn build_saucer(renderer: &Renderer) -> GpuMesh {
    const SIDES: usize = 24;
    const RIM_BAND: [u8; 3] = [54, 52, 64];
    const DOME_GLASS: [u8; 3] = [74, 128, 158];
    const EMITTER: [u8; 3] = [120, 255, 190];
    const ANTENNA: [u8; 3] = [180, 180, 190];
    const ANTENNA_LIGHT: [u8; 3] = [255, 60, 180];
    const LEGS: [u8; 3] = [150, 150, 160];
    /// The hull is shaded outwards from its middle height, the dome from its own.
    const HULL_MIDDLE: f32 = 1.65;
    const DOME_MIDDLE: f32 = 2.4;
    /// Profiles (radius, height): the lower hull from the emitter out to the rim, the upper hull
    /// from the rim in to the dome, and the dome up to its top on the axis.
    const LOWER_HULL: [(f32, f32); 3] = [(2.3, 0.95), (4.0, 1.32), (SAUCER_RADIUS, RIM_BOTTOM)];
    const UPPER_HULL: [(f32, f32); 3] = [(SAUCER_RADIUS, RIM_TOP), (4.0, 1.98), (2.3, 2.36)];
    const DOME: [(f32, f32); 5] = [(2.3, 2.36), (2.05, 2.85), (1.5, 3.25), (0.7, 3.48), (0.0, 3.52)];
    /// The emitter is a disc just below the belly.
    const EMITTER_DROP: f32 = 0.01;
    /// The antenna on top of the dome, and the light at its tip (half size, bottom and top).
    const ANTENNA_BOTTOM: f32 = 3.5;
    const ANTENNA_TOP: f32 = 4.05;
    const ANTENNA_HALF_WIDTH: f32 = 0.03;
    const ANTENNA_LIGHT_HALF_SIZE: f32 = 0.07;
    const ANTENNA_LIGHT_BOTTOM: f32 = 4.02;
    const ANTENNA_LIGHT_TOP: f32 = 4.16;
    /// Half size of a rim light (round the rim and up).
    const RIM_LIGHT_HALF_WIDTH: f32 = 0.16;
    const RIM_LIGHT_HALF_HEIGHT: f32 = 0.07;
    /// Three landing legs a third of a turn apart, the first a quarter of a turn round: each
    /// from under the hull down and out to a pad.
    const LEG_COUNT: usize = 3;
    const FIRST_LEG_TURN: f32 = 0.25;
    const LEG_ROOT_RADIUS: f32 = 2.6;
    const LEG_ROOT_HEIGHT: f32 = 1.1;
    const LEG_FOOT_RADIUS: f32 = 3.3;
    const LEG_FOOT_HEIGHT: f32 = 0.1;
    const LEG_HALF_WIDTH: f32 = 0.07;
    const PAD_HALF_SIZE: f32 = 0.3;
    const PAD_THICKNESS: f32 = 0.12;

    let mut mesh = MeshBuilder::new();
    let lower_hull = [(BEAM_TOP, EMITTER_Y), LOWER_HULL[0], LOWER_HULL[1], LOWER_HULL[2]];
    lathe(&mut mesh, &lower_hull, SIDES, PAINTABLE, MATERIAL_TINT, HULL_MIDDLE);
    lathe(&mut mesh, &[(SAUCER_RADIUS, RIM_BOTTOM), (SAUCER_RADIUS, RIM_TOP)], SIDES, RIM_BAND, MATERIAL_PLAIN, HULL_MIDDLE);
    lathe(&mut mesh, &UPPER_HULL, SIDES, PAINTABLE, MATERIAL_TINT, HULL_MIDDLE);
    lathe(&mut mesh, &DOME, SIDES, DOME_GLASS, MATERIAL_PLAIN, DOME_MIDDLE);
    // the emitter, glowing underneath
    let emitter_y = EMITTER_Y - EMITTER_DROP;
    lathe(&mut mesh, &[(0.0, emitter_y), (BEAM_TOP, emitter_y)], SIDES, EMITTER, MATERIAL_GLOW, HULL_MIDDLE);
    // antenna with a light on top
    mesh.beam(Vec3::new(0.0, ANTENNA_BOTTOM, 0.0), Vec3::new(0.0, ANTENNA_TOP, 0.0), ANTENNA_HALF_WIDTH, ANTENNA);
    mesh.glow_box(
        Vec3::new(-ANTENNA_LIGHT_HALF_SIZE, ANTENNA_LIGHT_BOTTOM, -ANTENNA_LIGHT_HALF_SIZE),
        Vec3::new(ANTENNA_LIGHT_HALF_SIZE, ANTENNA_LIGHT_TOP, ANTENNA_LIGHT_HALF_SIZE),
        ANTENNA_LIGHT,
    );
    let rim_light_half_size = Vec3::new(RIM_LIGHT_HALF_WIDTH, RIM_LIGHT_HALF_HEIGHT, RIM_LIGHT_HALF_WIDTH);
    for index in 0..RIM_LIGHTS {
        let (centre, color) = rim_light(index);
        mesh.glow_box(centre - rim_light_half_size, centre + rim_light_half_size, color);
    }
    // landing legs
    for leg in 0..LEG_COUNT {
        let angle = (leg as f32 / LEG_COUNT as f32 + FIRST_LEG_TURN) * TAU;
        let outward = Vec3::new(angle.cos(), 0.0, angle.sin());
        mesh.beam(outward * LEG_ROOT_RADIUS + Vec3::Y * LEG_ROOT_HEIGHT, outward * LEG_FOOT_RADIUS + Vec3::Y * LEG_FOOT_HEIGHT, LEG_HALF_WIDTH, LEGS);
        let pad = outward * LEG_FOOT_RADIUS;
        mesh.cuboid(pad - Vec3::new(PAD_HALF_SIZE, 0.0, PAD_HALF_SIZE), pad + Vec3::new(PAD_HALF_SIZE, PAD_THICKNESS, PAD_HALF_SIZE), TRIM, false);
    }
    renderer.upload(&mesh).unwrap()
}

/// Halos around the rim lights and a soft glow around the emitter.
fn build_saucer_glow(renderer: &Renderer) -> GpuMesh {
    const RIM_HALO_SIZE: f32 = 0.75;
    /// The halos are this share of the brightness of their lights.
    const RIM_HALO_SHARE: f32 = 0.6;
    const EMITTER_GLOW: [u8; 3] = [40, 120, 80];
    const EMITTER_GLOW_RADIUS: f32 = 2.4;
    /// The emitter's glow hangs this far below the saucer's belly.
    const EMITTER_GLOW_DROP: f32 = 0.42;

    let mut mesh = MeshBuilder::new();
    for index in 0..RIM_LIGHTS {
        let (centre, color) = rim_light(index);
        halo(&mut mesh, centre, RIM_HALO_SIZE, color.map(|channel| (channel as f32 * RIM_HALO_SHARE) as u8));
    }
    mesh.glow_fan(
        Vec3::new(0.0, BELLY - EMITTER_GLOW_DROP, 0.0),
        Vec3::X * EMITTER_GLOW_RADIUS,
        Vec3::Z * EMITTER_GLOW_RADIUS,
        EMITTER_GLOW,
        MATERIAL_ADDITIVE_TINT,
    );
    renderer.upload(&mesh).unwrap()
}

/// A flat disc the size of the hull.
fn saucer_shadow(mesh: &mut MeshBuilder) {
    const SIDES: usize = 20;
    for side in 0..SIDES {
        let (start, end) = (side as f32 / SIDES as f32 * TAU, (side + 1) as f32 / SIDES as f32 * TAU);
        mesh.triangle(
            Vec3::ZERO,
            Vec3::new(start.cos(), 0.0, start.sin()) * SAUCER_RADIUS,
            Vec3::new(end.cos(), 0.0, end.sin()) * SAUCER_RADIUS,
            SHADOW,
        );
    }
}

// ---------------------------------------------------------------------------------------------
// Tractor beam

/// The tractor beam: a cone of light from the emitter (y = 0, radius `BEAM_TOP`) down to y = -1
/// (radius `BEAM_RADIUS`) around a brighter core, with a pool of light where it meets the
/// ground. Drawn scaled to the height of the saucer above the ground.
fn build_beam(renderer: &Renderer) -> GpuMesh {
    const SIDES: usize = 20;
    /// The core widens from this radius at the top to this one at the bottom.
    const CORE_TOP: f32 = 0.5;
    const CORE_BOTTOM: f32 = 1.7;
    /// (top radius, bottom radius, top colour, bottom colour) of the cone and the core.
    const CONES: [(f32, f32, [u8; 3], [u8; 3]); 2] = [(BEAM_TOP, BEAM_RADIUS, [50, 170, 120], [12, 50, 36]), (CORE_TOP, CORE_BOTTOM, [70, 220, 160], [8, 40, 28])];

    let mut mesh = MeshBuilder::new();
    for (top_radius, bottom_radius, top, bottom) in CONES {
        for side in 0..SIDES {
            mesh.quad_with_corner_colors(
                [
                    around_axis(side, SIDES, top_radius, 0.0),
                    around_axis(side + 1, SIDES, top_radius, 0.0),
                    around_axis(side + 1, SIDES, bottom_radius, -1.0),
                    around_axis(side, SIDES, bottom_radius, -1.0),
                ],
                [top, top, bottom, bottom],
                MATERIAL_ADDITIVE_TINT,
            );
        }
    }
    let pool_radius = BEAM_RADIUS + BEAM_POOL_REACH;
    mesh.glow_fan(Vec3::new(0.0, -1.0, 0.0), Vec3::X * pool_radius, Vec3::Z * pool_radius, BEAM_POOL, MATERIAL_POOL_TINT);
    renderer.upload(&mesh).unwrap()
}

/// A thin ring of light of radius 1 at y = 0, travelling up the beam: brightest at its crest,
/// fading to both edges.
fn build_beam_ring(renderer: &Renderer) -> GpuMesh {
    const SIDES: usize = 24;
    const INNER_RADIUS: f32 = 0.86;
    const CREST_RADIUS: f32 = 0.95;
    const DARK: [u8; 3] = [0, 0, 0];
    const LIT: [u8; 3] = [110, 255, 200];

    let mut mesh = MeshBuilder::new();
    let point = |side: usize, radius: f32| around_axis(side, SIDES, radius, 0.0);
    for side in 0..SIDES {
        mesh.quad_with_corner_colors(
            [point(side, INNER_RADIUS), point(side + 1, INNER_RADIUS), point(side + 1, CREST_RADIUS), point(side, CREST_RADIUS)],
            [DARK, DARK, LIT, LIT],
            MATERIAL_ADDITIVE_TINT,
        );
        mesh.quad_with_corner_colors([point(side, CREST_RADIUS), point(side + 1, CREST_RADIUS), point(side + 1, 1.0), point(side, 1.0)], [LIT, LIT, DARK, DARK], MATERIAL_ADDITIVE_TINT);
    }
    renderer.upload(&mesh).unwrap()
}
