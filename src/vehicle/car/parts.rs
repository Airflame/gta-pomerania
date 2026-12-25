//! What the bodies of the cars share: hulls that taper, wheels in their arches, lamps, number
//! plates, mirrors and the seams of the doors (in the local space of `models`).

use crate::render::{shade, MeshBuilder, PLAIN_UV};
use crate::vehicle::{PAINTABLE, TRIM, TYRE};
use macroquad::math::Vec3;
use std::f32::consts::{PI, TAU};

/// A level cut through a body: from `back` to `front` and `half_width` to each side, at height `y`.
#[derive(Clone, Copy)]
pub(super) struct Section {
    back: f32,
    front: f32,
    half_width: f32,
    y: f32,
}

impl Section {
    pub(super) const fn new(back: f32, front: f32, half_width: f32, y: f32) -> Section {
        Section { back, front, half_width, y }
    }

    fn corners(self) -> [Vec3; 4] {
        let Section { back, front, half_width, y } = self;
        [Vec3::new(back, y, -half_width), Vec3::new(front, y, -half_width), Vec3::new(front, y, half_width), Vec3::new(back, y, half_width)]
    }
}

/// The body between two sections, closed at both.
pub(super) fn hull(mesh: &mut MeshBuilder, bottom: Section, top: Section, color: [u8; 3], tinted: bool) {
    let (lower, upper) = (bottom.corners(), top.corners());
    let plain = [PLAIN_UV; 4];
    for index in 0..4 {
        let next = (index + 1) % 4;
        let corners = [lower[index], lower[next], upper[next], upper[index]];
        let normal = (corners[3] - corners[0]).cross(corners[1] - corners[0]);
        mesh.quad_with_uv(corners, shade(color, normal), tinted, plain);
    }
    mesh.quad_with_uv(lower, shade(color, Vec3::NEG_Y), tinted, plain);
    mesh.quad_with_uv(upper, shade(color, Vec3::Y), tinted, plain);
}

/// A pillar between two panes, in the car's paint.
pub(super) fn painted_beam(mesh: &mut MeshBuilder, foot: Vec3, top: Vec3, half_width: f32) {
    mesh.beam(foot, top, half_width, PAINTABLE);
}

/// Dark seams up both sides of a body at each `x`, from one (height, half width) to another.
pub(super) fn seams(mesh: &mut MeshBuilder, places: &[f32], from: (f32, f32), to: (f32, f32)) {
    const HALF_WIDTH: f32 = 0.007;
    /// So far proud of the paint, so as not to z-fight with it.
    const PROUD: f32 = 0.004;
    for &x in places {
        for side in [-1.0f32, 1.0] {
            let corner = |along: f32, (y, half_width): (f32, f32)| Vec3::new(x + along, y, side * (half_width + PROUD));
            let corners = [corner(-HALF_WIDTH, from), corner(HALF_WIDTH, from), corner(HALF_WIDTH, to), corner(-HALF_WIDTH, to)];
            mesh.quad_with_uv(corners, shade(TRIM, Vec3::Z * side), false, [PLAIN_UV; 4]);
        }
    }
}

/// Sides of a wheel.
const WHEEL_SIDES: usize = 16;
const RIM_COLOR: [u8; 3] = [186, 188, 198];
const HUB_COLOR: [u8; 3] = [104, 106, 116];

/// A disc or a part of one, facing `side` (±1) along z: `sides` slices of it from angle `start`
/// (radians) over `sweep`.
fn sideways_disc(mesh: &mut MeshBuilder, centre: Vec3, radius: f32, sides: usize, start: f32, sweep: f32, side: f32, color: [u8; 3]) {
    let color = shade(color, Vec3::Z * side);
    let hub = mesh.vertex(centre, color, false, PLAIN_UV);
    for step in 0..=sides {
        let angle = start + sweep * step as f32 / sides as f32;
        mesh.vertex(centre + Vec3::new(angle.cos(), angle.sin(), 0.0) * radius, color, false, PLAIN_UV);
    }
    for step in 0..sides as u32 {
        mesh.indices.extend_from_slice(&[hub, hub + 1 + step, hub + 2 + step]);
    }
}

/// A wheel of `radius` about `centre` on the `side` (±1) of a car: the tyre, and on its outer face
/// the rim and the hub cap (round, as wheels are not turned when the car moves).
pub(super) fn wheel(mesh: &mut MeshBuilder, centre: Vec3, radius: f32, side: f32) {
    const HALF_WIDTH: f32 = 0.13;
    /// The rim, a dark ring in it and the hub cap: their share of the wheel's radius and their
    /// colour, each this far in front of the last.
    const FACE: [(f32, [u8; 3]); 4] = [(0.66, RIM_COLOR), (0.52, HUB_COLOR), (0.44, RIM_COLOR), (0.16, HUB_COLOR)];
    const FACE_STEP: f32 = 0.004;
    let rim_point = |step: usize, z: f32| {
        let angle = step as f32 / WHEEL_SIDES as f32 * TAU;
        centre + Vec3::new(angle.cos() * radius, angle.sin() * radius, z)
    };
    for step in 0..WHEEL_SIDES {
        let corners = [rim_point(step, -HALF_WIDTH), rim_point(step + 1, -HALF_WIDTH), rim_point(step + 1, HALF_WIDTH), rim_point(step, HALF_WIDTH)];
        let outwards = (corners[0] + corners[1]) * 0.5 - centre;
        mesh.quad_with_uv(corners, shade(TYRE, Vec3::new(outwards.x, outwards.y, 0.0)), false, [PLAIN_UV; 4]);
    }
    let outer_face = centre + Vec3::Z * (side * HALF_WIDTH);
    sideways_disc(mesh, outer_face, radius, WHEEL_SIDES, 0.0, TAU, side, TYRE);
    for (index, (share, color)) in FACE.into_iter().enumerate() {
        let face = outer_face + Vec3::Z * (side * FACE_STEP * (index + 1) as f32);
        sideways_disc(mesh, face, radius * share, WHEEL_SIDES, 0.0, TAU, side, color);
    }
}

/// The dark arch over a wheel of `wheel_radius` at `axle` on the `side` (±1) of a body.
pub(super) fn wheel_arch(mesh: &mut MeshBuilder, axle: f32, wheel_radius: f32, half_width: f32, side: f32) {
    /// The arch leaves this much room round the wheel (share of its radius), and is this far proud
    /// of the body.
    const ROOM: f32 = 1.22;
    const PROUD: f32 = 0.005;
    const SIDES: usize = 10;
    /// It reaches this far (radians) under the height of the axle.
    const UNDER: f32 = 0.2;
    let centre = Vec3::new(axle, wheel_radius, side * (half_width + PROUD));
    sideways_disc(mesh, centre, wheel_radius * ROOM, SIDES, -UNDER, PI + 2.0 * UNDER, side, TYRE);
}

const HEADLIGHT: [u8; 3] = [255, 248, 220];
const TAIL_LIGHT: [u8; 3] = [255, 30, 70];
const INDICATOR: [u8; 3] = [226, 132, 40];
/// The lamps are this far in from the sides.
pub(super) const LAMP_INSET: f32 = 0.35;

/// The head and tail lights, from `bottom` up, in dark housings with the indicators at their
/// outer ends.
pub(super) fn lamps(mesh: &mut MeshBuilder, half_length: f32, half_width: f32, bottom: f32) {
    const HEIGHT: f32 = 0.14;
    const DEPTH: f32 = 0.05;
    const HALF_WIDTH: f32 = 0.18;
    const INDICATOR_WIDTH: f32 = 0.08;
    /// The housing round the lamps is this much bigger, and this deep.
    const HOUSING_RIM: f32 = 0.025;
    const HOUSING_DEPTH: f32 = 0.035;
    for side in [-1.0f32, 1.0] {
        let middle = side * (half_width - LAMP_INSET);
        let (first, second) = (middle + side * HALF_WIDTH, middle + side * (HALF_WIDTH + INDICATOR_WIDTH));
        let (housing_low, housing_high) = ((middle - side * HALF_WIDTH).min(second) - HOUSING_RIM, (middle - side * HALF_WIDTH).max(second) + HOUSING_RIM);
        for (end, lamp) in [(1.0f32, HEADLIGHT), (-1.0, TAIL_LIGHT)] {
            // from inside the body out to `depth` before it
            let reach = |depth: f32| if end > 0.0 { (half_length - 0.08, half_length + depth) } else { (-half_length - depth, -half_length + 0.08) };
            let (back, front) = reach(HOUSING_DEPTH);
            mesh.cuboid(Vec3::new(back, bottom - HOUSING_RIM, housing_low), Vec3::new(front, bottom + HEIGHT + HOUSING_RIM, housing_high), TRIM, false);
            let (back, front) = reach(DEPTH);
            mesh.glow_box(Vec3::new(back, bottom, middle - HALF_WIDTH), Vec3::new(front, bottom + HEIGHT, middle + HALF_WIDTH), lamp);
            mesh.cuboid(Vec3::new(back, bottom, first.min(second)), Vec3::new(front, bottom + HEIGHT, first.max(second)), INDICATOR, false);
        }
    }
}

/// Number plates on both bumpers: white, with the blue band of the EU at their left end.
pub(super) fn number_plates(mesh: &mut MeshBuilder, half_length: f32) {
    const HALF_WIDTH: f32 = 0.26;
    const BOTTOM: f32 = 0.36;
    const TOP: f32 = 0.47;
    const BAND_WIDTH: f32 = 0.045;
    /// The plates stand this far before the body (on the bumper).
    const OUT: f32 = 0.066;
    const PLATE: [u8; 3] = [232, 232, 226];
    const BAND: [u8; 3] = [40, 70, 170];
    for end in [-1.0f32, 1.0] {
        let face = end * (half_length + OUT);
        let (back, front) = (face.min(face - end * 0.08), face.max(face - end * 0.08));
        mesh.cuboid(Vec3::new(back, BOTTOM, -HALF_WIDTH), Vec3::new(front, TOP, HALF_WIDTH), PLATE, false);
        // (seen from before the plate, its left end is at `end` times the car's right)
        let (outer, inner) = (end * HALF_WIDTH, end * (HALF_WIDTH - BAND_WIDTH));
        mesh.cuboid(Vec3::new(back - 0.002, BOTTOM, outer.min(inner)), Vec3::new(front + 0.002, TOP, outer.max(inner)), BAND, false);
    }
}

/// Mirrors on both doors: `place` is the foot of the right one, on the body; each is `height` tall.
pub(super) fn wing_mirrors(mesh: &mut MeshBuilder, place: Vec3, height: f32) {
    const WIDTH: f32 = 0.17;
    const DEPTH: f32 = 0.1;
    const GLASS_COLOR: [u8; 3] = [120, 140, 165];
    for side in [-1.0f32, 1.0] {
        let (inner, outer) = (side * (place.z - 0.03), side * (place.z + WIDTH));
        let (low, high) = (inner.min(outer), inner.max(outer));
        mesh.cuboid(Vec3::new(place.x - DEPTH * 0.5, place.y, low), Vec3::new(place.x + DEPTH * 0.5, place.y + height, high), PAINTABLE, true);
        mesh.cuboid(Vec3::new(place.x - DEPTH * 0.5 - 0.005, place.y + 0.015, low + 0.03), Vec3::new(place.x, place.y + height - 0.015, high - 0.015), GLASS_COLOR, false);
    }
}
