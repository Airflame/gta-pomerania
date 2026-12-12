//! St Gertrude's chapel (1383), and a generic Gothic church for the other churches.

use super::parts::{buttress_step, clock, cross, gable, turned};
use super::{GOLD, ROOF_TILE};
use crate::geometry;
use crate::render::{to_3d, Facade, MeshBuilder};
use crate::scenery::buildings::{facade_walls, no_shops};
use crate::scenery::shapes::{oriented_box, Frame, STANDARD_FLOOR_HEIGHT};
use macroquad::math::{Vec2, Vec3};
use std::f32::consts::{FRAC_PI_4, SQRT_2, TAU};

const CHAPEL_BRICK: [u8; 3] = [150, 64, 46];
const CHAPEL_WALL_HEIGHT: f32 = 8.5;
/// Two-step buttresses at the eight corners.
const CHAPEL_LOWER_BUTTRESS_HALF_DEPTH: f32 = 0.55;
const CHAPEL_UPPER_BUTTRESS_HALF_DEPTH: f32 = 0.3;
const CHAPEL_BUTTRESS_HALF_WIDTH: f32 = 0.38;
const CHAPEL_LOWER_BUTTRESS_TOP: f32 = 5.2;
const CHAPEL_UPPER_BUTTRESS_TOP: f32 = 7.4;
/// A low roof from past the walls up to the octagonal drum (its radius a share of the chapel's),
/// then the pointed helm, as high as a multiple of the chapel's radius.
const CHAPEL_ROOF_OVERHANG: f32 = 0.35;
const CHAPEL_DRUM_RADIUS_SHARE: f32 = 0.55;
const CHAPEL_EAVES_DROP: f32 = 0.1;
const CHAPEL_DRUM_BOTTOM: f32 = 2.2;
const CHAPEL_DRUM_TOP: f32 = 4.6;
const CHAPEL_HELM_OVERHANG: f32 = 0.3;
const CHAPEL_HELM_HEIGHT_SHARE: f32 = 2.6;
const CHAPEL_HELM_COLOR: [u8; 3] = [92, 50, 46];
const CHAPEL_CROSS_SINK: f32 = 0.3;
const CHAPEL_CROSS_HEIGHT: f32 = 2.2;

/// The mean distance of a ring's vertices from `centre`.
fn mean_radius(ring: &[Vec2], centre: Vec2) -> f32 {
    ring.iter().map(|point| point.distance(centre)).sum::<f32>() / ring.len() as f32
}

/// St Gertrude's chapel: octagonal, with stepped corner buttresses, an octagonal drum and an
/// eight-sided pointed helm with a spire.
pub(super) fn gertrude_chapel(mesh: &mut MeshBuilder, outer: &[Vec2]) {
    let centre = geometry::centroid(outer);
    let radius = mean_radius(outer, centre);
    let height = CHAPEL_WALL_HEIGHT;
    facade_walls(mesh, outer, 0.0, height, CHAPEL_BRICK, Facade::Gothic, true, STANDARD_FLOOR_HEIGHT, &no_shops);
    // eight stepped buttresses at the corners
    let rotation = (outer[0] - centre).y.atan2((outer[0] - centre).x);
    for corner in 0..8 {
        let angle = rotation + corner as f32 / 8.0 * TAU;
        let out = Vec2::new(angle.cos(), angle.sin());
        let wall_point = centre + out * radius;
        buttress_step(mesh, wall_point, out, CHAPEL_LOWER_BUTTRESS_HALF_DEPTH, CHAPEL_BUTTRESS_HALF_WIDTH, 0.0, CHAPEL_LOWER_BUTTRESS_TOP, CHAPEL_BRICK);
        buttress_step(mesh, wall_point, out, CHAPEL_UPPER_BUTTRESS_HALF_DEPTH, CHAPEL_BUTTRESS_HALF_WIDTH, CHAPEL_LOWER_BUTTRESS_TOP, CHAPEL_UPPER_BUTTRESS_TOP, CHAPEL_BRICK);
    }
    // low roof to an octagonal drum, then an eight-sided pointed helm with a spire
    let drum_radius = radius * CHAPEL_DRUM_RADIUS_SHARE;
    let (drum_bottom, drum_top) = (height + CHAPEL_DRUM_BOTTOM, height + CHAPEL_DRUM_TOP);
    let helm_top = height + CHAPEL_DRUM_TOP + radius * CHAPEL_HELM_HEIGHT_SHARE;
    mesh.frustum(centre, radius + CHAPEL_ROOF_OVERHANG, drum_radius, height - CHAPEL_EAVES_DROP, drum_bottom, 8, rotation, ROOF_TILE, None);
    mesh.frustum(centre, drum_radius, drum_radius, drum_bottom, drum_top, 8, rotation, CHAPEL_BRICK, Some(Facade::Brick.uv_offset(false)));
    mesh.frustum(centre, drum_radius + CHAPEL_HELM_OVERHANG, 0.0, drum_top, helm_top, 8, rotation, CHAPEL_HELM_COLOR, None);
    cross(mesh, to_3d(centre, helm_top - CHAPEL_CROSS_SINK), CHAPEL_CROSS_HEIGHT, Vec3::X, GOLD);
}

const CHURCH_BRICK: [u8; 3] = [154, 68, 50];
const CHURCH_PLASTER: [u8; 3] = [236, 226, 210];
const ORTHODOX_ROOF: [u8; 3] = [70, 110, 100];
/// The walls are this share of a tagged height (which includes the roof), else this high,
/// within limits.
const WALL_HEIGHT_SHARE: f32 = 0.55;
const DEFAULT_WALL_HEIGHT: f32 = 10.0;
const MIN_WALL_HEIGHT: f32 = 5.0;
const MAX_WALL_HEIGHT: f32 = 16.0;
/// The roof rises by this many times the half width.
const ROOF_PITCH: f32 = 1.6;
/// Orthodox churches: a dome (radius a share of the half width) on a drum this high, rising from
/// this many half widths above the walls.
const DOME_RADIUS_SHARE: f32 = 0.45;
const DRUM_BASE_SHARE: f32 = 1.2;
const DRUM_HEIGHT: f32 = 3.0;
const DOME_SIDES: usize = 12;
const DOME_CROSS_HEIGHT: f32 = 2.0;
/// Churches without a tower have a ridge turret around the ridge.
const RIDGE_TURRET_RADIUS: f32 = 0.6;
const RIDGE_TURRET_HELM_RADIUS: f32 = 0.7;
const RIDGE_TURRET_BELOW_RIDGE: f32 = 1.0;
const RIDGE_TURRET_ABOVE_RIDGE: f32 = 1.4;
const RIDGE_TURRET_HELM_TOP: f32 = 4.0;
/// The west tower: its side a share of the church's width, within limits, set in a little from
/// the west end; its height a multiple of the walls', at least a minimum.
const TOWER_WIDTH_SHARE: f32 = 0.62;
const TOWER_MIN_SIDE: f32 = 4.0;
const TOWER_MAX_SIDE: f32 = 8.5;
const TOWER_SET_IN: f32 = 0.3;
const TOWER_HEIGHT_FACTOR: f32 = 2.3;
const TOWER_MIN_HEIGHT: f32 = 18.0;
/// The spire overhangs the tower's corners by this much and is this many times its side high.
const SPIRE_OVERHANG: f32 = 0.2;
const SPIRE_HEIGHT_FACTOR: f32 = 2.4;
const SPIRE_CROSS_SINK: f32 = 0.2;
const SPIRE_CROSS_HEIGHT: f32 = 2.0;
/// On orthodox churches an onion dome (radius a share of the side) crowns the tower instead.
const TOWER_DOME_RADIUS_SHARE: f32 = 0.4;
const TOWER_DOME_CROSS_HEIGHT: f32 = 1.8;
/// The tower clock, this far below the top, this large.
const CLOCK_OUT: f32 = 0.3;
const CLOCK_BELOW_TOP: f32 = 3.0;
const CLOCK_RADIUS: f32 = 0.9;

/// A generic church: Gothic walls under a gable roof, onion domes on orthodox ones, and a west
/// tower (with a spire or a dome) or else a ridge turret.
#[allow(clippy::too_many_arguments)]
pub(super) fn church(mesh: &mut MeshBuilder, glow: &mut MeshBuilder, outer: &[Vec2], tagged_height: Option<f32>, orthodox: bool, brick: bool, tower: bool) {
    let frame = Frame::of(outer);
    let (half_length, half_width) = (frame.half_length, frame.half_width);
    let across = Vec3::new(frame.across.x, 0.0, frame.across.y);
    let wall = if brick { CHURCH_BRICK } else { CHURCH_PLASTER };
    let height = tagged_height.map(|tagged| tagged * WALL_HEIGHT_SHARE).unwrap_or(DEFAULT_WALL_HEIGHT).clamp(MIN_WALL_HEIGHT, MAX_WALL_HEIGHT);
    facade_walls(mesh, outer, 0.0, height, wall, Facade::Gothic, true, STANDARD_FLOOR_HEIGHT, &no_shops);
    let roof = if orthodox { ORTHODOX_ROOF } else { ROOF_TILE };
    gable(mesh, &frame, -half_length, half_length, half_width, height, half_width * ROOF_PITCH, roof, wall, (true, true));
    if orthodox {
        // onion domes on drums: one large over the centre, one on the tower if any
        let centre = frame.centre;
        let radius = half_width * DOME_RADIUS_SHARE;
        let drum_bottom = height + half_width * DRUM_BASE_SHARE;
        mesh.frustum(centre, radius, radius, drum_bottom, drum_bottom + DRUM_HEIGHT, 8, 0.0, wall, Some(Facade::House.uv_offset(false)));
        let y = height + half_width * DRUM_BASE_SHARE + DRUM_HEIGHT;
        // the dome's profile: (height, radius)
        let dome = [(y, radius), (y + 1.0, radius * 1.3), (y + 2.2, radius * 1.3), (y + 3.2, radius * 0.7), (y + 4.0, radius * 0.15), (y + 4.3, 0.06)];
        turned(mesh, centre, &dome, DOME_SIDES, 0.0, GOLD);
        cross(mesh, to_3d(centre, y + 4.3), DOME_CROSS_HEIGHT, across, GOLD);
    }
    if !tower {
        let ridge = height + half_width * ROOF_PITCH;
        let diagonal = frame.rotation() + FRAC_PI_4;
        let turret_top = ridge + RIDGE_TURRET_ABOVE_RIDGE;
        mesh.frustum(frame.centre, RIDGE_TURRET_RADIUS, RIDGE_TURRET_RADIUS, ridge - RIDGE_TURRET_BELOW_RIDGE, turret_top, 4, diagonal, wall, None);
        mesh.frustum(frame.centre, RIDGE_TURRET_HELM_RADIUS, 0.0, turret_top, ridge + RIDGE_TURRET_HELM_TOP, 4, diagonal, roof, None);
        return;
    }
    // west tower with a pointed spire
    let side = (half_width * 2.0 * TOWER_WIDTH_SHARE).clamp(TOWER_MIN_SIDE, TOWER_MAX_SIDE);
    let tower_centre = frame.point(-half_length + side * 0.5 - TOWER_SET_IN, 0.0);
    let tower_top = (height * TOWER_HEIGHT_FACTOR).max(TOWER_MIN_HEIGHT);
    oriented_box(mesh, tower_centre, frame.axis, side * 0.5, side * 0.5, 0.0, tower_top, wall, Some(Facade::Gothic));
    let diagonal = frame.rotation() + FRAC_PI_4;
    let spire_radius = side * 0.5 * SQRT_2 + SPIRE_OVERHANG;
    if orthodox {
        let y = tower_top;
        let radius = side * TOWER_DOME_RADIUS_SHARE;
        // the dome's profile: (height, radius)
        let dome = [(y, radius), (y + 0.8, radius * 1.3), (y + 1.8, radius * 1.3), (y + 2.8, radius * 0.6), (y + 3.6, radius * 0.12), (y + 3.9, 0.05)];
        turned(mesh, tower_centre, &dome, DOME_SIDES, 0.0, GOLD);
        cross(mesh, to_3d(tower_centre, y + 3.9), TOWER_DOME_CROSS_HEIGHT, across, GOLD);
    } else {
        let spire = side * SPIRE_HEIGHT_FACTOR;
        mesh.frustum(tower_centre, spire_radius, 0.0, tower_top, tower_top + spire, 4, diagonal, roof, None);
        cross(mesh, to_3d(tower_centre, tower_top + spire - SPIRE_CROSS_SINK), SPIRE_CROSS_HEIGHT, across, GOLD);
    }
    clock(mesh, glow, to_3d(frame.point(-half_length - CLOCK_OUT, 0.0), tower_top - CLOCK_BELOW_TOP), Vec3::new(-frame.axis.x, 0.0, -frame.axis.y), CLOCK_RADIUS);
}
