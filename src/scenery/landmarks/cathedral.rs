//! The Cathedral of the Immaculate Conception (1300-1333): a three-nave brick-Gothic basilica
//! with a polygonal chancel and a 56 m west tower.

use super::parts::{buttress_step, clock, cross, gable, turned, EAVES_DROP, ROOF_OVERHANG};
use super::{GOLD, HELM, ROOF_TILE};
use crate::geometry;
use crate::render::{shade, to_3d, Facade, Light, MeshBuilder, Surface, MATERIAL_POOL};
use crate::scenery::buildings::{facade_walls, no_shops};
use crate::scenery::shapes::{oriented_box, upward_normal, Frame, STANDARD_FLOOR_HEIGHT};
use macroquad::math::{Vec2, Vec3};
use std::f32::consts::{FRAC_PI_4, SQRT_2, TAU};

const BRICK: [u8; 3] = [158, 68, 50];

/// The tower's side is this share of the church's width, within limits, m.
const TOWER_WIDTH_SHARE: f32 = 0.6;
const TOWER_MIN_SIDE: f32 = 8.0;
const TOWER_MAX_SIDE: f32 = 12.0;
/// The chancel takes this share of the length east of the tower; the central nave this share of
/// the half width.
const CHANCEL_SHARE: f32 = 0.32;
const NAVE_WIDTH_SHARE: f32 = 0.42;
/// The apse begins this share of the nave's half width before the east end (about cos 45°: its
/// sides are diagonal).
const APSE_DEPTH_SHARE: f32 = 0.707;
const APSE_CORNER_DEGREES: [f32; 4] = [-90.0, -45.0, 45.0, 90.0];
const AISLE_HEIGHT: f32 = 12.0;
const NAVE_HEIGHT: f32 = 21.0;
/// The aisles' lean-to roofs rise this much up to the clerestory.
const AISLE_ROOF_EAVES_DROP: f32 = 0.1;
const AISLE_ROOF_RISE: f32 = 3.0;
/// The nave roof rises by this many times the nave's half width; its ridge reaches a little
/// past the apse's start.
const NAVE_ROOF_PITCH: f32 = 1.9;
const APSE_RIDGE_EXTENSION: f32 = 0.1;
/// Buttresses along the aisles from this far east of the tower, this far apart, in two steps.
const AISLE_BUTTRESS_START: f32 = 3.0;
const AISLE_BUTTRESS_END_MARGIN: f32 = 1.0;
const AISLE_BUTTRESS_SPACING: f32 = 5.4;
const LOWER_BUTTRESS_HALF_LENGTH: f32 = 0.45;
const LOWER_BUTTRESS_HALF_DEPTH: f32 = 0.6;
const LOWER_BUTTRESS_TOP: f32 = 8.5;
const UPPER_BUTTRESS_HALF_LENGTH: f32 = 0.4;
const UPPER_BUTTRESS_HALF_DEPTH: f32 = 0.35;
const UPPER_BUTTRESS_TOP: f32 = 11.0;
/// Buttresses around the apse.
const APSE_LOWER_BUTTRESS_HALF_DEPTH: f32 = 0.7;
const APSE_UPPER_BUTTRESS_HALF_DEPTH: f32 = 0.4;
const APSE_BUTTRESS_HALF_WIDTH: f32 = 0.45;
const APSE_UPPER_BUTTRESS_HALF_WIDTH: f32 = 0.4;
const APSE_LOWER_BUTTRESS_TOP: f32 = 15.0;
const APSE_UPPER_BUTTRESS_TOP: f32 = 18.5;
/// The hexagonal stair turret on the north side, by the tower.
const STAIR_TURRET_EAST_OF_TOWER: f32 = 2.2;
const STAIR_TURRET_OUT: f32 = 1.3;
const STAIR_TURRET_RADIUS: f32 = 1.5;
const STAIR_TURRET_ROOF_RADIUS: f32 = 1.7;
const STAIR_TURRET_ABOVE_NAVE: f32 = 3.0;
const STAIR_TURRET_ROOF_TOP_ABOVE_NAVE: f32 = 6.5;
/// The ridge turret (sygnaturka): its body around the ridge and its helm.
const RIDGE_TURRET_RADIUS: f32 = 0.9;
const RIDGE_TURRET_HELM_RADIUS: f32 = 1.0;
const RIDGE_TURRET_BELOW_RIDGE: f32 = 1.5;
const RIDGE_TURRET_ABOVE_RIDGE: f32 = 2.2;
const RIDGE_TURRET_HELM_TOP: f32 = 6.5;
const RIDGE_TURRET_COLOR: [u8; 3] = [70, 64, 70];
/// The west tower: four storeys of this height to the tent roof, with bands between them.
const TOWER_HEIGHT: f32 = 36.0;
const STOREY_HEIGHT: f32 = 9.0;
const STOREYS: i32 = 4;
const BAND_PROJECTION: f32 = 0.12;
const BAND_BELOW: f32 = 0.25;
const BAND_ABOVE: f32 = 0.1;
const BAND_COLOR: [u8; 3] = [190, 150, 120];
/// The tent roof up to the gallery, from past the corners to this share of the side.
const TENT_ROOF_OVERHANG: f32 = 0.3;
const TENT_ROOF_TOP_SHARE: f32 = 0.3;
const GALLERY_FLOOR: f32 = 42.0;
/// The hexagonal gallery (radius a share of the tower's side), its floor slab and railing.
const GALLERY_RADIUS_SHARE: f32 = 0.33;
const GALLERY_SLAB_TOP: f32 = 42.3;
const GALLERY_SLAB_COLOR: [u8; 3] = [150, 140, 130];
const GALLERY_POST_TOP: f32 = 43.4;
const GALLERY_POST_HALF_WIDTH: f32 = 0.06;
const GALLERY_RAIL_RADIUS_SHARE: f32 = 0.335;
const GALLERY_RAIL_BOTTOM: f32 = 43.3;
const GALLERY_RAIL_TOP: f32 = 43.45;
const RAILING_COLOR: [u8; 3] = [60, 56, 60];
/// The lantern (radius a share of the tower's side), with glowing openings, below the helm.
const LANTERN_RADIUS_SHARE: f32 = 0.2;
const LANTERN_TOP: f32 = 46.5;
const LANTERN_COLOR: [u8; 3] = [80, 84, 80];
const HELM_SIDES: usize = 12;
const HELM_TOP: f32 = 51.8;
const TOWER_CROSS_HEIGHT: f32 = 4.2;
/// Clock faces (1754) on all four sides at this height, this large.
const CLOCK_HEIGHT: f32 = 31.0;
const CLOCK_RADIUS: f32 = 1.4;
/// A warm floodlight on the west front and the tower.
const FLOODLIGHT_OUT: f32 = 0.2;
const FLOODLIGHT_HEIGHT: f32 = 14.0;
const FLOODLIGHT_HALF_WIDTH: f32 = 9.0;
const FLOODLIGHT_HALF_HEIGHT: f32 = 16.0;
const FLOODLIGHT_COLOR: [u8; 3] = [60, 34, 20];
/// The floodlights' light on the west front: in their hue times this bright.
const FLOODLIGHT_BRIGHTNESS: f32 = 2.5;

pub(super) fn cathedral(mesh: &mut MeshBuilder, glow: &mut MeshBuilder, outer: &[Vec2]) {
    let frame = Frame::of(outer);
    let (half_length, half_width) = (frame.half_length, frame.half_width);
    let tower_side = (half_width * 2.0 * TOWER_WIDTH_SHARE).clamp(TOWER_MIN_SIDE, TOWER_MAX_SIDE);
    let tower_x = -half_length + tower_side * 0.5;
    let nave_start = -half_length + tower_side; // the tower's east face
    let east_of_tower = 2.0 * half_length - tower_side;
    let chancel_length = east_of_tower * CHANCEL_SHARE;
    let chancel_start = half_length - chancel_length;
    let nave_half_width = half_width * NAVE_WIDTH_SHARE;
    let apse_start = half_length - nave_half_width * APSE_DEPTH_SHARE;
    let gothic = Some(Facade::Gothic);

    // aisles (full width) and clerestory of the central nave
    let nave_middle = frame.point((nave_start + chancel_start) * 0.5, 0.0);
    let nave_half_length = (chancel_start - nave_start) * 0.5;
    oriented_box(mesh, nave_middle, frame.axis, nave_half_length, half_width, 0.0, AISLE_HEIGHT, BRICK, gothic);
    oriented_box(mesh, nave_middle, frame.axis, nave_half_length, nave_half_width, AISLE_HEIGHT, NAVE_HEIGHT, BRICK, gothic);
    // lean-to roofs of the aisles
    for sign in [-1.0f32, 1.0] {
        let (eaves, top) = (AISLE_HEIGHT - AISLE_ROOF_EAVES_DROP, AISLE_HEIGHT + AISLE_ROOF_RISE);
        let corners = [
            to_3d(frame.point(nave_start, sign * (half_width + ROOF_OVERHANG)), eaves),
            to_3d(frame.point(chancel_start, sign * (half_width + ROOF_OVERHANG)), eaves),
            to_3d(frame.point(chancel_start, sign * nave_half_width), top),
            to_3d(frame.point(nave_start, sign * nave_half_width), top),
        ];
        mesh.surface_polygon(&corners, shade(ROOF_TILE, upward_normal(corners[0], corners[1], corners[3])), Surface::Tiles);
    }
    // chancel with a three-sided apse
    let apse: Vec<Vec2> = APSE_CORNER_DEGREES
        .iter()
        .map(|degrees| {
            let angle = degrees.to_radians();
            frame.point(apse_start + angle.cos() * nave_half_width, angle.sin() * nave_half_width)
        })
        .collect();
    let mut ring = vec![frame.point(chancel_start, -nave_half_width)];
    ring.extend(apse.iter().copied());
    ring.push(frame.point(chancel_start, nave_half_width));
    if geometry::signed_area(&ring) < 0.0 {
        ring.reverse();
    }
    facade_walls(mesh, &ring, 0.0, NAVE_HEIGHT, BRICK, Facade::Gothic, true, STANDARD_FLOOR_HEIGHT, &no_shops);
    // nave and chancel roof, hipped over the apse
    let rise = nave_half_width * NAVE_ROOF_PITCH;
    gable(mesh, &frame, nave_start, apse_start, nave_half_width, NAVE_HEIGHT, rise, ROOF_TILE, BRICK, (true, false));
    let apse_centre = frame.point(apse_start, 0.0);
    let ridge_end = to_3d(frame.point(apse_start + APSE_RIDGE_EXTENSION, 0.0), NAVE_HEIGHT + rise);
    let apse_eaves = |corner: Vec2| to_3d(corner + (corner - apse_centre).normalize_or_zero() * ROOF_OVERHANG, NAVE_HEIGHT - EAVES_DROP);
    for pair in apse.windows(2) {
        let (start, end) = (apse_eaves(pair[0]), apse_eaves(pair[1]));
        mesh.surface_polygon(&[start, end, ridge_end], shade(ROOF_TILE, upward_normal(start, end, ridge_end)), Surface::Tiles);
    }
    // stepped buttresses along the aisles and around the chancel
    let mut x = nave_start + AISLE_BUTTRESS_START;
    while x < chancel_start - AISLE_BUTTRESS_END_MARGIN {
        for sign in [-1.0f32, 1.0] {
            let lower = frame.point(x, sign * (half_width + LOWER_BUTTRESS_HALF_DEPTH));
            oriented_box(mesh, lower, frame.axis, LOWER_BUTTRESS_HALF_LENGTH, LOWER_BUTTRESS_HALF_DEPTH, 0.0, LOWER_BUTTRESS_TOP, BRICK, None);
            let upper = frame.point(x, sign * (half_width + UPPER_BUTTRESS_HALF_DEPTH));
            oriented_box(mesh, upper, frame.axis, UPPER_BUTTRESS_HALF_LENGTH, UPPER_BUTTRESS_HALF_DEPTH, LOWER_BUTTRESS_TOP, UPPER_BUTTRESS_TOP, BRICK, None);
        }
        x += AISLE_BUTTRESS_SPACING;
    }
    for &corner in &apse {
        let out = (corner - apse_centre).normalize_or_zero();
        buttress_step(mesh, corner, out, APSE_LOWER_BUTTRESS_HALF_DEPTH, APSE_BUTTRESS_HALF_WIDTH, 0.0, APSE_LOWER_BUTTRESS_TOP, BRICK);
        buttress_step(mesh, corner, out, APSE_UPPER_BUTTRESS_HALF_DEPTH, APSE_UPPER_BUTTRESS_HALF_WIDTH, APSE_LOWER_BUTTRESS_TOP, APSE_UPPER_BUTTRESS_TOP, BRICK);
    }
    // hexagonal stair turret on the north side
    let stair_turret = frame.point(nave_start + STAIR_TURRET_EAST_OF_TOWER, -(half_width + STAIR_TURRET_OUT));
    let stair_turret_top = NAVE_HEIGHT + STAIR_TURRET_ABOVE_NAVE;
    mesh.frustum(stair_turret, STAIR_TURRET_RADIUS, STAIR_TURRET_RADIUS, 0.0, stair_turret_top, 6, 0.0, BRICK, Some(Facade::Brick.uv_offset(false)));
    mesh.frustum(stair_turret, STAIR_TURRET_ROOF_RADIUS, 0.0, stair_turret_top, NAVE_HEIGHT + STAIR_TURRET_ROOF_TOP_ABOVE_NAVE, 6, 0.0, ROOF_TILE, None);
    // ridge turret (sygnaturka)
    let ridge_turret = frame.point((nave_start + apse_start) * 0.5, 0.0);
    let ridge = NAVE_HEIGHT + rise;
    let diagonal = frame.rotation() + FRAC_PI_4;
    let ridge_turret_top = ridge + RIDGE_TURRET_ABOVE_RIDGE;
    mesh.frustum(ridge_turret, RIDGE_TURRET_RADIUS, RIDGE_TURRET_RADIUS, ridge - RIDGE_TURRET_BELOW_RIDGE, ridge_turret_top, 4, diagonal, RIDGE_TURRET_COLOR, None);
    mesh.frustum(ridge_turret, RIDGE_TURRET_HELM_RADIUS, 0.0, ridge_turret_top, ridge + RIDGE_TURRET_HELM_TOP, 4, diagonal, HELM, None);

    west_tower(mesh, glow, &frame, tower_x, tower_side);
    // warm floodlights on the west front and tower
    let lit = to_3d(frame.point(-half_length - FLOODLIGHT_OUT, 0.0), FLOODLIGHT_HEIGHT);
    glow.glow_fan(lit, Vec3::new(frame.across.x, 0.0, frame.across.y) * FLOODLIGHT_HALF_WIDTH, Vec3::Y * FLOODLIGHT_HALF_HEIGHT, FLOODLIGHT_COLOR, MATERIAL_POOL);
    let west = -Vec3::new(frame.axis.x, 0.0, frame.axis.y);
    glow.light(Light::floodlight(lit, west, FLOODLIGHT_HALF_WIDTH, FLOODLIGHT_HALF_HEIGHT, 0.0, FLOODLIGHT_COLOR, FLOODLIGHT_BRIGHTNESS));
}

/// The west tower: four storeys to 36 m, a tent roof, a hexagonal gallery, a lantern and an
/// onion helm; 56 m in total.
fn west_tower(mesh: &mut MeshBuilder, glow: &mut MeshBuilder, frame: &Frame, tower_x: f32, side: f32) {
    let centre = frame.point(tower_x, 0.0);
    let half_side = side * 0.5;
    oriented_box(mesh, centre, frame.axis, half_side, half_side, 0.0, TOWER_HEIGHT, BRICK, Some(Facade::Gothic));
    for storey in 1..STOREYS {
        let y = storey as f32 * STOREY_HEIGHT;
        let band_half_side = half_side + BAND_PROJECTION;
        oriented_box(mesh, centre, frame.axis, band_half_side, band_half_side, y - BAND_BELOW, y + BAND_ABOVE, BAND_COLOR, None);
    }
    let diagonal = frame.rotation() + FRAC_PI_4;
    let corner_radius = side * 0.5 * SQRT_2;
    mesh.frustum(centre, corner_radius + TENT_ROOF_OVERHANG, side * TENT_ROOF_TOP_SHARE, TOWER_HEIGHT, GALLERY_FLOOR, 4, diagonal, ROOF_TILE, None);
    // hexagonal gallery with a railing
    let gallery_radius = side * GALLERY_RADIUS_SHARE;
    mesh.frustum(centre, gallery_radius, gallery_radius, GALLERY_FLOOR, GALLERY_SLAB_TOP, 6, 0.0, GALLERY_SLAB_COLOR, None);
    for post in 0..6 {
        let angle = post as f32 / 6.0 * TAU;
        let point = centre + Vec2::new(angle.cos(), angle.sin()) * side * GALLERY_RADIUS_SHARE;
        mesh.beam(to_3d(point, GALLERY_SLAB_TOP), to_3d(point, GALLERY_POST_TOP), GALLERY_POST_HALF_WIDTH, RAILING_COLOR);
    }
    let rail_radius = side * GALLERY_RAIL_RADIUS_SHARE;
    mesh.frustum(centre, rail_radius, rail_radius, GALLERY_RAIL_BOTTOM, GALLERY_RAIL_TOP, 6, 0.0, RAILING_COLOR, None);
    // lantern (glowing openings) and onion helm
    let radius = side * LANTERN_RADIUS_SHARE;
    mesh.frustum(centre, radius, radius, GALLERY_SLAB_TOP, LANTERN_TOP, 6, 0.0, LANTERN_COLOR, Some(Facade::Gothic.uv_offset(false)));
    // the helm's profile: (height, radius)
    let helm = [(LANTERN_TOP, radius), (47.2, radius * 1.35), (48.3, radius * 1.5), (49.3, radius * 1.2), (50.3, radius * 0.5), (51.3, radius * 0.15), (HELM_TOP, 0.08)];
    turned(mesh, centre, &helm, HELM_SIDES, 0.0, HELM);
    cross(mesh, to_3d(centre, HELM_TOP), TOWER_CROSS_HEIGHT, Vec3::new(frame.across.x, 0.0, frame.across.y), GOLD);
    // clock faces (1754) high on the tower, one per side
    for facing in [frame.axis, -frame.axis, frame.across, -frame.across] {
        let point = centre + facing * (side * 0.5);
        clock(mesh, glow, to_3d(point, CLOCK_HEIGHT), Vec3::new(facing.x, 0.0, facing.y), CLOCK_RADIUS);
    }
}
