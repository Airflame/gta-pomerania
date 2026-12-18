//! The Kwiatkowskiego 6E campus: the slab A, wing B (with its low part) and the annex E.

use super::parts::*;
use crate::render::{shade, to_3d, Facade, Light, MeshBuilder, MATERIAL_PLAIN, MATERIAL_POOL};
use crate::scenery::buildings::out_normal;
use crate::scenery::lettering::sign_band;
use crate::scenery::shapes::{oriented_box, Frame};
use macroquad::math::{Vec2, Vec3};

const SLAB_STOREY: f32 = 3.3;
const SLAB_FLOORS: f32 = 7.0;
const SLAB_GROUND_FLOOR: [u8; 3] = [214, 196, 152];
const SLAB_PARAPET_HEIGHT: f32 = 0.7;
/// The stacked glazed bay on the east facade, a share of its length from the south end.
const BAY_FROM_SOUTH_SHARE: f32 = 0.3;
const BAY_OUT: f32 = 0.4;
const BAY_HALF_WIDTH: f32 = 3.4;
const BAY_HALF_DEPTH: f32 = 0.5;
const BAY_COLOR: [u8; 3] = [238, 240, 244];
/// The name along the top of the east facade.
const SIGN_BELOW_ROOF: f32 = 1.3;
const SIGN_LETTER_HEIGHT: f32 = 1.3;
/// White pilaster strips on the south gable, at these shares of its width.
const PILASTERS: [f32; 2] = [0.25, 0.75];
const PILASTER_OUT: f32 = 0.15;
const PILASTER_HALF_WIDTH: f32 = 0.35;
const PILASTER_HALF_DEPTH: f32 = 0.15;
const PILASTER_ABOVE_ROOF: f32 = 0.4;
const PILASTER_COLOR: [u8; 3] = [246, 246, 242];
/// The white lift and stair tower at the north end, this far from it.
const TOWER_FROM_END: f32 = 4.0;
const TOWER_HALF_LENGTH: f32 = 4.0;
const TOWER_WIDTH_SHARE: f32 = 0.7;
const TOWER_HEIGHT: f32 = 3.2;
const TOWER_COLOR: [u8; 3] = [240, 240, 236];

/// A: the 7-storey beige slab with a stacked glazed bay, the name in letters, white pilasters on
/// the gable, and a lift tower with antennas.
pub(super) fn slab(mesh: &mut MeshBuilder, glow: &mut MeshBuilder, outer: &[Vec2]) {
    let storey = SLAB_STOREY;
    let height = SLAB_FLOORS * storey;
    walls(mesh, outer, 0.0, storey, SLAB_GROUND_FLOOR, Facade::Prefab, storey);
    walls(mesh, outer, storey, height, BEIGE, Facade::Prefab, storey);
    roof(mesh, outer, &[], height, ROOF_GREY);
    parapet(mesh, outer, height, SLAB_PARAPET_HEIGHT, BEIGE);
    // the long east facade: a stacked glazed bay near its south end and the name along the top
    let (start, end) = facing_edge(outer, Vec2::new(1.0, 0.0));
    let along = (end - start).normalize_or_zero();
    let normal = out_normal(start, end);
    let length = start.distance(end);
    let south_end = if start.y > end.y { start } else { end };
    let toward_north = if start.y > end.y { along } else { -along };
    let bay = south_end + toward_north * (length * BAY_FROM_SOUTH_SHARE) + normal * BAY_OUT;
    oriented_box(mesh, bay, along, BAY_HALF_WIDTH, BAY_HALF_DEPTH, storey, height - storey, BAY_COLOR, Some(Facade::Glass));
    sign_band(mesh, glow, start, end, height - SIGN_BELOW_ROOF, SIGN_LETTER_HEIGHT, NAME, SIGN_GOLD, BEIGE);
    // white pilaster strips on the south gable
    let (gable_start, gable_end) = facing_edge(outer, Vec2::new(0.0, 1.0));
    let gable_along = (gable_end - gable_start).normalize_or_zero();
    let gable_normal = out_normal(gable_start, gable_end);
    for share in PILASTERS {
        let pilaster = gable_start + (gable_end - gable_start) * share + gable_normal * PILASTER_OUT;
        oriented_box(mesh, pilaster, gable_along, PILASTER_HALF_WIDTH, PILASTER_HALF_DEPTH, storey, height + PILASTER_ABOVE_ROOF, PILASTER_COLOR, None);
    }
    // white lift and stair tower with antennas at the north end
    let frame = Frame::of(outer);
    let north = if frame.point(frame.half_length, 0.0).y < frame.point(-frame.half_length, 0.0).y { 1.0 } else { -1.0 };
    let tower = frame.point(north * (frame.half_length - TOWER_FROM_END), 0.0);
    oriented_box(mesh, tower, frame.axis, TOWER_HALF_LENGTH, frame.half_width * TOWER_WIDTH_SHARE, height, height + TOWER_HEIGHT, TOWER_COLOR, None);
    antennas(mesh, glow, tower, frame.across, height + TOWER_HEIGHT);
}

const WING_STOREY: f32 = 3.4;
const WING_FLOORS: f32 = 4.0;
const WING_GLASS: [u8; 3] = [84, 100, 132];
const WING_PARAPET_HEIGHT: f32 = 0.5;
const WING_PARAPET_COLOR: [u8; 3] = [200, 202, 210];
/// The orange panel on the west end stands this far off the wall.
const END_PANEL_OUT: f32 = 0.12;

/// B: the wing with a patterned glass facade and an orange end panel.
pub(super) fn wing(mesh: &mut MeshBuilder, outer: &[Vec2]) {
    let storey = WING_STOREY;
    let height = WING_FLOORS * storey;
    walls(mesh, outer, 0.0, storey, LIGHT_BEIGE, Facade::Modernist, storey);
    walls(mesh, outer, storey, height, WING_GLASS, Facade::Glass, storey);
    roof(mesh, outer, &[], height, ROOF_GREY);
    parapet(mesh, outer, height, WING_PARAPET_HEIGHT, WING_PARAPET_COLOR);
    // orange panel on the west end
    let (start, end) = facing_edge(outer, Vec2::new(-1.0, 0.0));
    let normal = out_normal(start, end);
    let (panel_start, panel_end) = (start + normal * END_PANEL_OUT, end + normal * END_PANEL_OUT);
    mesh.quad(
        [to_3d(panel_start, storey), to_3d(panel_end, storey), to_3d(panel_end, height), to_3d(panel_start, height)],
        shade(ORANGE, Vec3::new(normal.x, 0.0, normal.y)),
    );
}

/// The low part of wing B: one tall storey.
const LOW_WING_HEIGHT: f32 = 4.0;

pub(super) fn low_wing(mesh: &mut MeshBuilder, outer: &[Vec2], holes: &[Vec<Vec2>]) {
    block(mesh, outer, holes, 0.0, LOW_WING_HEIGHT, LIGHT_BEIGE, Facade::Modernist, LOW_WING_HEIGHT, ROOF_GREY);
}

const ANNEX_STOREY: f32 = 3.6;
const ANNEX_FLOORS: f32 = 2.0;
const ANNEX_WALL: [u8; 3] = [238, 222, 150];
const ANNEX_PARAPET_HEIGHT: f32 = 0.6;
/// The orange band along the top floor: this far off the wall, from this far to this far below
/// the roof.
const BAND_OUT: f32 = 0.06;
const BAND_BOTTOM_BELOW_ROOF: f32 = 0.9;
const BAND_TOP_BELOW_ROOF: f32 = 0.1;
/// The entrance portico, this far along the south side from its west end: a square frame of
/// pillars this far out and apart, with a lintel.
const PORTICO_FROM_WEST: f32 = 5.0;
const PORTICO_OUT: f32 = 3.6;
const PORTICO_PILLARS: [f32; 2] = [-3.2, 3.2];
const PORTICO_PILLAR_HALF_WIDTH: f32 = 0.45;
const PORTICO_HEIGHT: f32 = 7.4;
const PORTICO_LINTEL_HALF_LENGTH: f32 = 3.65;
const PORTICO_LINTEL_BOTTOM: f32 = 6.6;
const PORTICO_COLOR: [u8; 3] = [240, 232, 200];
/// The sloping blue glass canopy: from this height at the wall, this long, reaching this far out
/// and dropping this much; with mullions this far apart.
const CANOPY_HEIGHT: f32 = 6.4;
const CANOPY_HALF_LENGTH: f32 = 5.0;
const CANOPY_DEPTH: f32 = 6.0;
const CANOPY_DROP: f32 = 1.0;
const CANOPY_BLUE: [u8; 3] = [70, 130, 200];
const MULLIONS: i32 = 4;
const MULLION_SPACING: f32 = 1.2;
const MULLION_HALF_WIDTH: f32 = 0.05;
const MULLION_COLOR: [u8; 3] = [60, 100, 170];
/// Three steps, these deep, each this high, this far out from the wall.
const STEP_DEPTHS: [f32; 3] = [3.4, 2.6, 1.8];
const STEP_HEIGHT: f32 = 0.16;
const STEP_HALF_LENGTH: f32 = 3.0;
const STEP_WALL_GAP: f32 = 0.2;
const STEP_COLOR: [u8; 3] = [150, 84, 70];
/// The light under the canopy.
const ENTRANCE_LIGHT_OUT: f32 = 3.0;
const ENTRANCE_LIGHT_HEIGHT: f32 = 0.3;
const ENTRANCE_LIGHT_HALF_WIDTH: f32 = 4.0;
const ENTRANCE_LIGHT_DEPTH: f32 = 3.5;
const ENTRANCE_LIGHT_COLOR: [u8; 3] = [70, 80, 110];
/// The lamp under the lintel lighting the steps: this far below the lintel (m), in the pool's
/// hue times this bright, reaching this far (m) in a cone of this half angle (radians).
const ENTRANCE_LAMP_BELOW_LINTEL: f32 = 0.3;
const ENTRANCE_LAMP_BRIGHTNESS: f32 = 2.5;
const ENTRANCE_LAMP_RANGE: f32 = 14.0;
const ENTRANCE_LAMP_CONE: f32 = 1.1;

/// E: the 2-storey annex with an orange band and the entrance portico with a blue glass canopy.
pub(super) fn annex(mesh: &mut MeshBuilder, glow: &mut MeshBuilder, outer: &[Vec2]) {
    let storey = ANNEX_STOREY;
    let height = ANNEX_FLOORS * storey;
    walls(mesh, outer, 0.0, height, ANNEX_WALL, Facade::Modernist, storey);
    roof(mesh, outer, &[], height, ROOF_GREY);
    parapet(mesh, outer, height, ANNEX_PARAPET_HEIGHT, ANNEX_WALL);
    // orange band along the top floor
    let count = outer.len();
    for index in 0..count {
        let (start, end) = (outer[index], outer[(index + 1) % count]);
        let normal = out_normal(start, end);
        let (band_start, band_end) = (start + normal * BAND_OUT, end + normal * BAND_OUT);
        let (bottom, top) = (height - BAND_BOTTOM_BELOW_ROOF, height - BAND_TOP_BELOW_ROOF);
        mesh.quad([to_3d(band_start, bottom), to_3d(band_end, bottom), to_3d(band_end, top), to_3d(band_start, top)], shade(ORANGE, Vec3::new(normal.x, 0.0, normal.y)));
    }
    // entrance portico on the south side, at the end towards the slab: a square frame with a
    // sloping blue glass canopy and steps
    let (start, end) = facing_edge(outer, Vec2::new(0.0, 1.0));
    let direction = (end - start).normalize_or_zero();
    let normal = out_normal(start, end);
    let west = if start.x < end.x { start } else { end };
    let along = if start.x < end.x { direction } else { -direction };
    let portico = west + along * PORTICO_FROM_WEST;
    let normal_3d = Vec3::new(normal.x, 0.0, normal.y);
    for offset in PORTICO_PILLARS {
        let pillar = portico + along * offset + normal * PORTICO_OUT;
        oriented_box(mesh, pillar, along, PORTICO_PILLAR_HALF_WIDTH, PORTICO_PILLAR_HALF_WIDTH, 0.0, PORTICO_HEIGHT, PORTICO_COLOR, None);
    }
    oriented_box(mesh, portico + normal * PORTICO_OUT, along, PORTICO_LINTEL_HALF_LENGTH, PORTICO_PILLAR_HALF_WIDTH, PORTICO_LINTEL_BOTTOM, PORTICO_HEIGHT, PORTICO_COLOR, None);
    let along_3d = Vec3::new(along.x, 0.0, along.y);
    let canopy = to_3d(portico, CANOPY_HEIGHT);
    mesh.quad_with_corner_colors(
        [
            canopy - along_3d * CANOPY_HALF_LENGTH,
            canopy + along_3d * CANOPY_HALF_LENGTH,
            canopy + along_3d * CANOPY_HALF_LENGTH + normal_3d * CANOPY_DEPTH - Vec3::Y * CANOPY_DROP,
            canopy - along_3d * CANOPY_HALF_LENGTH + normal_3d * CANOPY_DEPTH - Vec3::Y * CANOPY_DROP,
        ],
        [CANOPY_BLUE; 4],
        MATERIAL_PLAIN,
    );
    for mullion in -MULLIONS..=MULLIONS {
        let foot = canopy + along_3d * (mullion as f32 * MULLION_SPACING);
        mesh.beam(foot, foot + normal_3d * CANOPY_DEPTH - Vec3::Y * CANOPY_DROP, MULLION_HALF_WIDTH, MULLION_COLOR);
    }
    for (step, depth) in STEP_DEPTHS.iter().enumerate() {
        oriented_box(
            mesh,
            portico + normal * (depth * 0.5 + STEP_WALL_GAP),
            along,
            STEP_HALF_LENGTH,
            depth * 0.5,
            step as f32 * STEP_HEIGHT,
            (step + 1) as f32 * STEP_HEIGHT,
            STEP_COLOR,
            None,
        );
    }
    glow.glow_fan(
        to_3d(portico + normal * ENTRANCE_LIGHT_OUT, ENTRANCE_LIGHT_HEIGHT),
        along_3d * ENTRANCE_LIGHT_HALF_WIDTH,
        normal_3d * ENTRANCE_LIGHT_DEPTH,
        ENTRANCE_LIGHT_COLOR,
        MATERIAL_POOL,
    );
    let lamp = to_3d(portico, PORTICO_LINTEL_BOTTOM - ENTRANCE_LAMP_BELOW_LINTEL);
    let aim = to_3d(portico + normal * ENTRANCE_LIGHT_OUT, ENTRANCE_LIGHT_HEIGHT) - lamp;
    glow.light(Light::aimed(lamp, aim, ENTRANCE_LIGHT_COLOR, ENTRANCE_LAMP_BRIGHTNESS, ENTRANCE_LAMP_RANGE, ENTRANCE_LAMP_CONE));
}
