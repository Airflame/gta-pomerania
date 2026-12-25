//! Roofs: flat roofs with rooftop clutter (machine rooms, aerial masts), and gabled or hipped
//! roofs with a chimney.

use super::details::EAVES_BELOW_TOP;
use super::style::{BuildingStyle, RoofShape, BRICK};
use super::Footprint;
use crate::geometry;
use crate::render::{shade, to_3d, Facade, Light, MeshBuilder, Surface, MATERIAL_ADDITIVE};
use crate::scenery::shapes::upward_normal;
use crate::world::{perp, pick, scale_color};
use macroquad::math::{Vec2, Vec3};

/// Flat roofs larger than this (m²) carry up to three boxes (machine rooms, AC units) within
/// this share of the bounding box, the first in the walls' colour (darkened), the others grey.
const MIN_CLUTTER_AREA: f32 = 250.0;
const CLUTTER_SPREAD: f32 = 0.55;
const CLUTTER_SIZE: (f32, f32) = (1.2, 3.0);
const CLUTTER_HEIGHT: (f32, f32) = (1.2, 2.2);
const CLUTTER_SHADE: f32 = 0.8;
const CLUTTER_COLOR: [u8; 3] = [150, 146, 160];
/// Boxes on a roof are sunk this far into it: a bottom face in its plane would z-fight with it.
const ROOF_SINK: f32 = 0.05;
/// Buildings at least this tall have an aerial mast with a red aviation light.
const MIN_MAST_BUILDING_HEIGHT: f32 = 22.0;
/// The mast reaches this far above the roof, and up to the next more.
const MAST_MIN_HEIGHT: f32 = 6.0;
const MAST_EXTRA_HEIGHT: f32 = 6.0;
const MAST_HALF_WIDTH: f32 = 0.08;
const MAST_COLOR: [u8; 3] = [120, 116, 130];
const AVIATION_LIGHT_HALF_SIZE: f32 = 0.25;
const AVIATION_LIGHT_HEIGHT: f32 = 0.4;
const AVIATION_LIGHT_COLOR: [u8; 3] = [255, 30, 40];
const AVIATION_HALO_RADIUS: f32 = 1.6;
const AVIATION_HALO_COLOR: [u8; 3] = [120, 8, 14];

/// Pitched roofs overhang the walls by this much, and rise by a share of the half width (at
/// most a maximum; steeper on churches).
const ROOF_OVERHANG: f32 = 0.35;
const ROOF_RISE_SHARE: f32 = 0.8;
const MAX_ROOF_RISE: f32 = 6.0;
const CHURCH_ROOF_STEEPNESS: f32 = 1.6;
/// The gable walls stop this far under the ridge.
const GABLE_BELOW_RIDGE: f32 = 0.2;
/// A chimney on most pitched roofs (those whose second seed is over this): its half width, its
/// foot (a share of the rise up the roof, sunk this far) and its top above the ridge.
const CHIMNEY_SEED: f32 = 0.25;
const CHIMNEY_HALF_WIDTH: f32 = 0.35;
const CHIMNEY_FOOT_SHARE: f32 = 0.55;
const CHIMNEY_SINK: f32 = 1.0;
const CHIMNEY_ABOVE_RIDGE: f32 = 0.9;
/// The chimney stands this share of the half width off the ridge.
const CHIMNEY_OFF_RIDGE: f32 = 0.35;

/// `base` plus up to `range` more, by `seed` (0..1).
fn spread((base, range): (f32, f32), seed: f32) -> f32 {
    base + seed * range
}

/// Flat roof with rooftop clutter, or a gable or hipped roof with a chimney.
pub(super) fn roof(mesh: &mut MeshBuilder, glow: &mut MeshBuilder, footprint: &Footprint, style: &BuildingStyle) {
    match style.roof_shape {
        RoofShape::Flat => flat_roof(mesh, glow, footprint, style),
        RoofShape::Gabled => pitched_roof(mesh, footprint, style, true),
        RoofShape::Hipped => pitched_roof(mesh, footprint, style, false),
    }
}

fn flat_roof(mesh: &mut MeshBuilder, glow: &mut MeshBuilder, footprint: &Footprint, style: &BuildingStyle) {
    let &Footprint { ref outer, ref triangles, area, centre, bounding, seed, second_seed, .. } = footprint;
    let height = style.height;
    let across = perp(bounding.long_axis);
    let roof_color = shade(style.roof, Vec3::Y);
    // the strips of felt run across the building
    let felt_uv = |point: Vec2| Surface::Felt.uv((point - bounding.center).dot(bounding.long_axis), (point - bounding.center).dot(across));
    for triangle in triangles {
        let first = mesh.next_index();
        for &corner in triangle {
            mesh.vertex(to_3d(corner, height), roof_color, true, felt_uv(corner));
        }
        mesh.indices.extend_from_slice(&[first, first + 1, first + 2]);
    }
    // rooftop clutter: machine rooms, AC units, aerials
    if area <= MIN_CLUTTER_AREA || matches!(style.facade, Facade::House | Facade::Timber | Facade::Gothic) {
        return;
    }
    let box_count = 1 + (seed * 3.0) as i32;
    for index in 0..box_count {
        let along = geometry::hash01(centre.x, centre.y, 20 + index as u32) * 2.0 - 1.0;
        let sideways = geometry::hash01(centre.x, centre.y, 30 + index as u32) * 2.0 - 1.0;
        let point = bounding.center + bounding.long_axis * (along * bounding.half_length * CLUTTER_SPREAD) + across * (sideways * bounding.half_width * CLUTTER_SPREAD);
        if !geometry::point_in_polygon(point, outer) {
            continue;
        }
        let size = spread(CLUTTER_SIZE, geometry::hash01(point.x, point.y, 21));
        let box_height = spread(CLUTTER_HEIGHT, geometry::hash01(point.x, point.y, 22));
        let color = if index == 0 { scale_color(style.wall, CLUTTER_SHADE) } else { CLUTTER_COLOR };
        let half_size = Vec3::new(size * 0.5, 0.0, size * 0.4);
        mesh.cuboid(to_3d(point, height - ROOF_SINK) - half_size, to_3d(point, height + box_height) + half_size, color, true);
    }
    if height >= MIN_MAST_BUILDING_HEIGHT {
        // aerial mast with a red aviation light
        let point = bounding.center + bounding.long_axis * (bounding.half_length * 0.3);
        let top = height + MAST_MIN_HEIGHT + second_seed * MAST_EXTRA_HEIGHT;
        let mast_half_size = Vec3::new(MAST_HALF_WIDTH, 0.0, MAST_HALF_WIDTH);
        mesh.cuboid(to_3d(point, height - ROOF_SINK) - mast_half_size, to_3d(point, top) + mast_half_size, MAST_COLOR, true);
        let light_half_size = Vec3::new(AVIATION_LIGHT_HALF_SIZE, 0.0, AVIATION_LIGHT_HALF_SIZE);
        mesh.glow_box(to_3d(point, top) - light_half_size, to_3d(point, top + AVIATION_LIGHT_HEIGHT) + light_half_size, AVIATION_LIGHT_COLOR);
        let halo_centre = to_3d(point, top + AVIATION_LIGHT_HEIGHT * 0.5);
        glow.glow_fan(halo_centre, Vec3::X * AVIATION_HALO_RADIUS, Vec3::Y * AVIATION_HALO_RADIUS, AVIATION_HALO_COLOR, MATERIAL_ADDITIVE);
        glow.glow_fan(halo_centre, Vec3::Z * AVIATION_HALO_RADIUS, Vec3::Y * AVIATION_HALO_RADIUS, AVIATION_HALO_COLOR, MATERIAL_ADDITIVE);
        glow.light(Light::beacon(to_3d(point, top + AVIATION_LIGHT_HEIGHT * 2.0), AVIATION_LIGHT_COLOR));
    }
}

fn pitched_roof(mesh: &mut MeshBuilder, footprint: &Footprint, style: &BuildingStyle, gabled: bool) {
    let &Footprint { ref triangles, bounding, seed, second_seed, shared_ends, .. } = footprint;
    let height = style.height;
    let (centre, axis, half_length, half_width) = (bounding.center, bounding.long_axis, bounding.half_length, bounding.half_width);
    let across = perp(axis);
    // no overhang at an end against the next house: semi-detached and terraced houses of
    // one height have roofs in one plane, which would z-fight where they overlapped
    let end_overhang = shared_ends.map(|shared| if shared { 0.0 } else { ROOF_OVERHANG });
    let overhang_at = |end: f32| if end < 0.0 { end_overhang[0] } else { end_overhang[1] };
    let rise = (half_width * ROOF_RISE_SHARE).min(MAX_ROOF_RISE) * if style.facade == Facade::Gothic { CHURCH_ROOF_STEEPNESS } else { 1.0 };
    let ridge_height = height + rise;
    // a corner of the eaves (`end` and `side` being -1 or 1)
    let eaves_corner = |end: f32, side: f32| centre + axis * (end * (half_length + overhang_at(end))) + across * (side * (half_width + ROOF_OVERHANG));
    let (ridge_start, ridge_end) = if gabled {
        (to_3d(centre - axis * (half_length + end_overhang[0]), ridge_height), to_3d(centre + axis * (half_length + end_overhang[1]), ridge_height))
    } else {
        let ridge_half_length = (half_length - half_width).max(0.0);
        (to_3d(centre - axis * ridge_half_length, ridge_height), to_3d(centre + axis * ridge_half_length, ridge_height))
    };
    // a face of the roof, its first edge along the eaves
    let roof_face = |mesh: &mut MeshBuilder, corners: &[Vec3]| {
        mesh.surface_polygon(corners, shade(style.roof, upward_normal(corners[0], corners[1], corners[corners.len() - 1])), Surface::Tiles);
    };
    let eaves = height - EAVES_BELOW_TOP;
    roof_face(mesh, &[to_3d(eaves_corner(-1.0, 1.0), eaves), to_3d(eaves_corner(1.0, 1.0), eaves), ridge_end, ridge_start]);
    roof_face(mesh, &[to_3d(eaves_corner(-1.0, -1.0), eaves), to_3d(eaves_corner(1.0, -1.0), eaves), ridge_end, ridge_start]);
    if gabled {
        for end in [-1.0f32, 1.0] {
            let gable_centre = centre + axis * (end * half_length);
            let (left, right) = (gable_centre + across * half_width, gable_centre - across * half_width);
            let peak = to_3d(gable_centre, ridge_height - GABLE_BELOW_RIDGE);
            let outwards = axis * end;
            // (the wall's pattern goes on up the gable)
            let (first, color) = (mesh.next_index(), shade(style.wall, Vec3::new(outwards.x, 0.0, outwards.y)));
            for (corner, along) in [(to_3d(left, height), 0.0), (to_3d(right, height), half_width * 2.0), (peak, half_width)] {
                mesh.vertex(corner, color, true, [style.facade.blind_uv_offset() + along, corner.y]);
            }
            mesh.indices.extend_from_slice(&[first, first + 1, first + 2]);
        }
    } else {
        roof_face(mesh, &[to_3d(eaves_corner(-1.0, -1.0), eaves), to_3d(eaves_corner(-1.0, 1.0), eaves), ridge_start]);
        roof_face(mesh, &[to_3d(eaves_corner(1.0, -1.0), eaves), to_3d(eaves_corner(1.0, 1.0), eaves), ridge_end]);
    }
    // the ceiling under the roof
    let ceiling_color = shade(style.roof, -Vec3::Y);
    let ceiling = height - ROOF_SINK;
    for triangle in triangles {
        mesh.triangle(to_3d(triangle[0], ceiling), to_3d(triangle[1], ceiling), to_3d(triangle[2], ceiling), ceiling_color);
    }
    if matches!(style.facade, Facade::House | Facade::Brick | Facade::Timber | Facade::Tenement) && second_seed > CHIMNEY_SEED {
        let side = if second_seed > 0.6 { 1.0 } else { -1.0 };
        let point: Vec2 = centre + axis * ((seed - 0.5) * half_length) + across * (half_width * CHIMNEY_OFF_RIDGE * side);
        let foot = height + rise * CHIMNEY_FOOT_SHARE;
        let half_size = Vec3::new(CHIMNEY_HALF_WIDTH, 0.0, CHIMNEY_HALF_WIDTH);
        mesh.cuboid(to_3d(point, foot - CHIMNEY_SINK) - half_size, to_3d(point, ridge_height + CHIMNEY_ABOVE_RIDGE) + half_size, pick(&BRICK, second_seed), true);
    }
}
