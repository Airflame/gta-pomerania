//! Boats on large lakes and umbrellas on beaches.

use crate::geometry;
use crate::osm::Area;
use crate::render::{shade, to_3d, Light, MeshBuilder, MATERIAL_ADDITIVE, MATERIAL_POOL};
use crate::scenery::buildings::out_normal;
use crate::scenery::mielno;
use crate::world::{perp, Chunks};
use macroquad::math::{Vec2, Vec3};
use std::f32::consts::TAU;

const SQUARE_METRES_PER_SQUARE_KILOMETRE: f32 = 1.0e6;
/// Boats per km² of lake, at most this many; a position is tried this many times per boat.
const BOATS_PER_SQUARE_KILOMETRE: f32 = 2.5;
const MAX_BOATS: f32 = 60.0;
const ATTEMPTS_PER_BOAT: usize = 20;
/// Boats keep this far from the shore (from the outline's vertices), m.
const MIN_SHORE_DISTANCE: f32 = 60.0;
/// Share of sailboats (the rest are motorboats).
const SAILBOAT_SHARE: f32 = 0.65;

/// Sailboats and motorboats scattered on a large lake of `surface` (m²), with mast-top lights.
/// Returns the number of boats.
pub(super) fn boats(chunks: &mut Chunks, lake: &Area, surface: f32) -> usize {
    let (min, max) = geometry::bounds(&lake.outer);
    let wanted = ((surface / SQUARE_METRES_PER_SQUARE_KILOMETRE) * BOATS_PER_SQUARE_KILOMETRE).min(MAX_BOATS) as usize;
    let mut placed = 0;
    let mut attempts = 0;
    while placed < wanted && attempts < wanted * ATTEMPTS_PER_BOAT {
        attempts += 1;
        let (x_fraction, y_fraction) = (geometry::hash01(attempts as f32, min.x, 50), geometry::hash01(min.y, attempts as f32, 51));
        let point = Vec2::new(min.x + (max.x - min.x) * x_fraction, min.y + (max.y - min.y) * y_fraction);
        if !geometry::point_in_polygon(point, &lake.outer) || lake.holes.iter().any(|hole| geometry::point_in_polygon(point, hole)) {
            continue;
        }
        if lake.outer.iter().any(|shore| shore.distance_squared(point) < MIN_SHORE_DISTANCE * MIN_SHORE_DISTANCE) {
            continue;
        }
        let angle = geometry::hash01(point.x, point.y, 52) * TAU;
        let kind = if geometry::hash01(point.x, point.y, 53) < SAILBOAT_SHARE { BoatKind::Sailboat } else { BoatKind::Motorboat };
        let mut mesh = MeshBuilder::new();
        let mut glow = MeshBuilder::new();
        boat(&mut mesh, &mut glow, point, angle, kind, geometry::hash01(point.x, point.y, 54));
        chunks.on_ground(point).append(&mesh);
        chunks.glow_on_ground(point).append(&glow);
        placed += 1;
    }
    placed
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum BoatKind {
    Sailboat,
    Motorboat,
}

impl BoatKind {
    /// Length and half beam, m.
    fn size(self) -> (f32, f32) {
        match self {
            BoatKind::Sailboat => (8.0, 1.4),
            BoatKind::Motorboat => (6.0, 1.2),
        }
    }
}

const HULL_COLORS: [[u8; 3]; 3] = [[240, 240, 244], [40, 60, 110], [220, 60, 90]];
const DECK_COLOR: [u8; 3] = [200, 180, 150];
/// The hull from just above the water up to the deck.
const HULL_BOTTOM: f32 = 0.15;
const DECK_HEIGHT: f32 = 0.95;
/// The hull is widest this share of the length ahead of the middle.
const WIDEST_AHEAD: f32 = 0.1;
/// The mast stands this far ahead of the middle, up to this height.
const MAST_AHEAD: f32 = 0.6;
const MAST_TOP: f32 = 9.5;
const MAST_HALF_WIDTH: f32 = 0.06;
const MAST_COLOR: [u8; 3] = [220, 220, 226];
const SAIL_COLOR: [u8; 3] = [246, 244, 236];
/// The sails' shading normal tilts up this much.
const SAIL_TILT: f32 = 0.2;
/// The mainsail from this far above the deck to this far below the mast top, its clew this far
/// behind the middle; the jib from mast to bow.
const MAINSAIL_FOOT: f32 = 0.8;
const MAINSAIL_BELOW_TOP: f32 = 0.4;
const MAINSAIL_CLEW_BEHIND: f32 = 3.2;
const MAINSAIL_CLEW_HEIGHT: f32 = 0.9;
const JIB_FOOT: f32 = 1.0;
const JIB_BELOW_TOP: f32 = 1.0;
const JIB_TACK_HEIGHT: f32 = 0.3;
const MAST_LIGHT_HALF_SIZE: f32 = 0.12;
const MAST_LIGHT_COLOR: [u8; 3] = [255, 255, 230];
const MAST_HALO_RADIUS: f32 = 0.9;
const MAST_HALO_COLOR: [u8; 3] = [90, 90, 80];
/// Motorboats have a cabin this far behind the middle.
const CABIN_BEHIND: f32 = 0.5;
const CABIN_HALF_WIDTH: f32 = 0.7;
const CABIN_HEIGHT: f32 = 1.1;
const CABIN_COLOR: [u8; 3] = [230, 230, 236];
/// Navigation lights at the bow, port (left, towards -`side`) red and starboard green, and
/// their reflection on the water.
const NAVIGATION_LIGHT_OFFSET: f32 = 0.5;
const NAVIGATION_LIGHT_LIFT: f32 = 0.1;
const NAVIGATION_LIGHT_HALF_SIZE: f32 = 0.08;
const PORT_LIGHT_COLOR: [u8; 3] = [255, 40, 40];
const STARBOARD_LIGHT_COLOR: [u8; 3] = [40, 255, 90];
const REFLECTION_HEIGHT: f32 = 0.24;
const REFLECTION_HALF_LENGTH: f32 = 6.0;
const REFLECTION_HALF_WIDTH: f32 = 3.0;
const REFLECTION_COLOR: [u8; 3] = [30, 26, 40];

/// A boat at `point` heading at `angle` (radians); `variant` (0..1) picks the hull colour.
fn boat(mesh: &mut MeshBuilder, glow: &mut MeshBuilder, point: Vec2, angle: f32, kind: BoatKind, variant: f32) {
    let ahead = Vec2::new(angle.cos(), angle.sin());
    let side = perp(ahead);
    let (length, half_beam) = kind.size();
    let hull = HULL_COLORS[(variant * HULL_COLORS.len() as f32) as usize % HULL_COLORS.len()];
    let bow = point + ahead * (length * 0.5);
    let stern_left = point - ahead * (length * 0.5) - side * half_beam;
    let stern_right = point - ahead * (length * 0.5) + side * half_beam;
    let widest_left = point + ahead * (length * WIDEST_AHEAD) - side * half_beam;
    let widest_right = point + ahead * (length * WIDEST_AHEAD) + side * half_beam;
    // deck and hull sides
    let deck_color = shade(DECK_COLOR, Vec3::Y);
    mesh.quad([to_3d(stern_left, DECK_HEIGHT), to_3d(widest_left, DECK_HEIGHT), to_3d(bow, DECK_HEIGHT), to_3d(widest_right, DECK_HEIGHT)], deck_color);
    mesh.triangle(to_3d(stern_left, DECK_HEIGHT), to_3d(widest_right, DECK_HEIGHT), to_3d(stern_right, DECK_HEIGHT), deck_color);
    for (start, end) in [(stern_left, widest_left), (widest_left, bow), (bow, widest_right), (widest_right, stern_right), (stern_right, stern_left)] {
        let normal = out_normal(start, end);
        mesh.quad([to_3d(start, HULL_BOTTOM), to_3d(end, HULL_BOTTOM), to_3d(end, DECK_HEIGHT), to_3d(start, DECK_HEIGHT)], shade(hull, Vec3::new(-normal.x, 0.0, -normal.y)));
    }
    match kind {
        BoatKind::Sailboat => {
            let mast = point + ahead * MAST_AHEAD;
            mesh.beam(to_3d(mast, DECK_HEIGHT), to_3d(mast, MAST_TOP), MAST_HALF_WIDTH, MAST_COLOR);
            let sail_color = shade(SAIL_COLOR, Vec3::new(side.x, SAIL_TILT, side.y));
            mesh.triangle(
                to_3d(mast, DECK_HEIGHT + MAINSAIL_FOOT),
                to_3d(mast, MAST_TOP - MAINSAIL_BELOW_TOP),
                to_3d(point - ahead * MAINSAIL_CLEW_BEHIND, DECK_HEIGHT + MAINSAIL_CLEW_HEIGHT),
                sail_color,
            );
            mesh.triangle(to_3d(mast, DECK_HEIGHT + JIB_FOOT), to_3d(mast, MAST_TOP - JIB_BELOW_TOP), to_3d(bow, DECK_HEIGHT + JIB_TACK_HEIGHT), sail_color);
            mesh.glow_box(to_3d(mast, MAST_TOP) - Vec3::splat(MAST_LIGHT_HALF_SIZE), to_3d(mast, MAST_TOP) + Vec3::splat(MAST_LIGHT_HALF_SIZE), MAST_LIGHT_COLOR);
            glow.glow_fan(to_3d(mast, MAST_TOP), Vec3::X * MAST_HALO_RADIUS, Vec3::Y * MAST_HALO_RADIUS, MAST_HALO_COLOR, MATERIAL_ADDITIVE);
            glow.light(Light::beacon(to_3d(mast, MAST_TOP + MAST_LIGHT_HALF_SIZE * 2.0), MAST_LIGHT_COLOR));
        }
        BoatKind::Motorboat => {
            let cabin = point - ahead * CABIN_BEHIND;
            let cabin_half_size = Vec3::new(CABIN_HALF_WIDTH, 0.0, CABIN_HALF_WIDTH);
            mesh.cuboid(to_3d(cabin, DECK_HEIGHT) - cabin_half_size, to_3d(cabin, DECK_HEIGHT + CABIN_HEIGHT) + cabin_half_size, CABIN_COLOR, true);
        }
    }
    // navigation lights and their reflection on the water
    let light_height = DECK_HEIGHT + NAVIGATION_LIGHT_LIFT;
    let light_half_size = Vec3::splat(NAVIGATION_LIGHT_HALF_SIZE);
    let port = to_3d(bow - side * NAVIGATION_LIGHT_OFFSET, light_height);
    let starboard = to_3d(bow + side * NAVIGATION_LIGHT_OFFSET, light_height);
    mesh.glow_box(port - light_half_size, port + light_half_size, PORT_LIGHT_COLOR);
    mesh.glow_box(starboard - light_half_size, starboard + light_half_size, STARBOARD_LIGHT_COLOR);
    glow.glow_fan(
        to_3d(point, REFLECTION_HEIGHT),
        Vec3::new(ahead.x, 0.0, ahead.y) * REFLECTION_HALF_LENGTH,
        Vec3::new(side.x, 0.0, side.y) * REFLECTION_HALF_WIDTH,
        REFLECTION_COLOR,
        MATERIAL_POOL,
    );
    /// Each navigation light shines out to its side and down by this much (per unit out), in
    /// its colour times this bright, reaching this far (m) in a cone of this half angle
    /// (radians).
    const NAVIGATION_DIP: f32 = 0.5;
    const NAVIGATION_BRIGHTNESS: f32 = 1.5;
    const NAVIGATION_RANGE: f32 = 6.0;
    const NAVIGATION_CONE: f32 = 1.2;
    let (port_side, starboard_side) = (Vec3::new(-side.x, -NAVIGATION_DIP, -side.y), Vec3::new(side.x, -NAVIGATION_DIP, side.y));
    glow.light(Light::aimed(port, port_side, PORT_LIGHT_COLOR, NAVIGATION_BRIGHTNESS, NAVIGATION_RANGE, NAVIGATION_CONE));
    glow.light(Light::aimed(starboard, starboard_side, STARBOARD_LIGHT_COLOR, NAVIGATION_BRIGHTNESS, NAVIGATION_RANGE, NAVIGATION_CONE));
}

/// Beaches smaller than this get no umbrellas (m²); larger ones one per this many m², at most
/// this many.
const MIN_BEACH_AREA: f32 = 50.0;
const BEACH_AREA_PER_UMBRELLA: f32 = 900.0;
const MAX_UMBRELLAS: f32 = 600.0;
const UMBRELLA_COLORS: [[u8; 3]; 5] = [[255, 70, 160], [60, 210, 230], [255, 200, 70], [150, 90, 240], [255, 120, 60]];
const UMBRELLA_STRIPE_COLOR: [u8; 3] = [246, 244, 238];
const UMBRELLA_POLE_TOP: f32 = 2.3;
const UMBRELLA_POLE_HALF_WIDTH: f32 = 0.03;
const UMBRELLA_POLE_COLOR: [u8; 3] = [230, 230, 230];
/// The canopy: segments in alternating stripes, from the apex down to the rim.
const CANOPY_SEGMENTS: i32 = 8;
const CANOPY_APEX: f32 = 2.5;
const CANOPY_RIM: f32 = 2.0;
const CANOPY_RADIUS: f32 = 1.3;
/// A towel this far from the pole, this long and wide, just above the sand. Its angle (radians)
/// is the umbrella's variant times the first factor; its colour is picked with the second.
const TOWEL_DISTANCE: f32 = 1.6;
const TOWEL_HALF_LENGTH: f32 = 0.9;
const TOWEL_HALF_WIDTH: f32 = 0.45;
const TOWEL_HEIGHT: f32 = 0.1;
const TOWEL_ANGLE_FACTOR: f32 = 9.0;
const TOWEL_COLOR_FACTOR: f32 = 13.0;

/// Striped beach umbrellas with towels. Returns the number of umbrellas.
pub(super) fn umbrellas(chunks: &mut Chunks, beach: &Area) -> usize {
    let sampler = geometry::AreaSampler::new(&beach.outer, &beach.holes);
    if sampler.total < MIN_BEACH_AREA {
        return 0;
    }
    let wanted = (sampler.total / BEACH_AREA_PER_UMBRELLA).min(MAX_UMBRELLAS) as usize;
    let seed = beach.outer[0];
    let mut placed = 0;
    for index in 0..wanted {
        let point = sampler.point(index, seed, 60);
        if mielno::in_resort(point) {
            continue; // Mielno's beach gets parawany instead (mielno::beach)
        }
        let variant = geometry::hash01(point.x, point.y, 62);
        let color_count = UMBRELLA_COLORS.len();
        let color = UMBRELLA_COLORS[(variant * color_count as f32) as usize % color_count];
        let mesh = chunks.on_ground(point);
        mesh.beam(to_3d(point, 0.0), to_3d(point, UMBRELLA_POLE_TOP), UMBRELLA_POLE_HALF_WIDTH, UMBRELLA_POLE_COLOR);
        for segment in 0..CANOPY_SEGMENTS {
            let start_angle = segment as f32 / CANOPY_SEGMENTS as f32 * TAU;
            let end_angle = (segment + 1) as f32 / CANOPY_SEGMENTS as f32 * TAU;
            let stripe_color = if segment % 2 == 0 { color } else { UMBRELLA_STRIPE_COLOR };
            mesh.triangle(
                to_3d(point, CANOPY_APEX),
                to_3d(point + Vec2::new(start_angle.cos(), start_angle.sin()) * CANOPY_RADIUS, CANOPY_RIM),
                to_3d(point + Vec2::new(end_angle.cos(), end_angle.sin()) * CANOPY_RADIUS, CANOPY_RIM),
                shade(stripe_color, Vec3::Y),
            );
        }
        let towel_angle = variant * TOWEL_ANGLE_FACTOR;
        let along = Vec2::new(towel_angle.cos(), towel_angle.sin());
        let across = perp(along);
        let towel = point + along * TOWEL_DISTANCE;
        mesh.quad(
            [
                to_3d(towel - along * TOWEL_HALF_LENGTH - across * TOWEL_HALF_WIDTH, TOWEL_HEIGHT),
                to_3d(towel + along * TOWEL_HALF_LENGTH - across * TOWEL_HALF_WIDTH, TOWEL_HEIGHT),
                to_3d(towel + along * TOWEL_HALF_LENGTH + across * TOWEL_HALF_WIDTH, TOWEL_HEIGHT),
                to_3d(towel - along * TOWEL_HALF_LENGTH + across * TOWEL_HALF_WIDTH, TOWEL_HEIGHT),
            ],
            UMBRELLA_COLORS[(variant * TOWEL_COLOR_FACTOR) as usize % color_count],
        );
        placed += 1;
    }
    placed
}
