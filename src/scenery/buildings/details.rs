//! The details on a building's walls: parapets, cornices, balconies, awnings and neon trims.

use super::style::{BuildingStyle, TENEMENT};
use super::{out_normal, Footprint};
use crate::geometry;
use crate::render::{shade, to_3d, Facade, Light, MeshBuilder, MATERIAL_ADDITIVE, MATERIAL_GLOW};
use crate::scenery::mielno;
use crate::scenery::zabka::Front;
use crate::world::{pick, scale_color, NEON_COLORS};
use macroquad::math::{Vec2, Vec3};

/// Flat roofs of buildings larger than this (m²) have a parapet this high, a little darker than
/// the walls.
pub(super) const MIN_PARAPET_AREA: f32 = 60.0;
pub(crate) const PARAPET_HEIGHT: f32 = 0.8;
const PARAPET_SHADE: f32 = 0.86;

/// The horizontal facing of a wall with outward normal `normal`.
fn facing(normal: Vec2) -> Vec3 {
    Vec3::new(normal.x, 0.0, normal.y)
}

/// Do these facades get a parapet (or an edge on top of the walls in its place)?
fn has_parapet(footprint: &Footprint, style: &BuildingStyle) -> bool {
    !style.roof_shape.is_pitched() && !matches!(style.facade, Facade::House | Facade::Timber | Facade::Gothic) && footprint.area > MIN_PARAPET_AREA
}

/// Parapet around flat roofs (double-sided quad, plain).
pub(super) fn parapet(mesh: &mut MeshBuilder, footprint: &Footprint, style: &BuildingStyle) {
    if !has_parapet(footprint, style) {
        return;
    }
    let height = style.height;
    let color = scale_color(style.wall, PARAPET_SHADE);
    for (_, start, end) in footprint.free_edges() {
        let normal = out_normal(start, end);
        mesh.quad([to_3d(start, height), to_3d(end, height), to_3d(end, height + PARAPET_HEIGHT), to_3d(start, height + PARAPET_HEIGHT)], shade(color, facing(normal)));
    }
}

/// Pitched roofs start this far below the top of the walls.
pub(super) const EAVES_BELOW_TOP: f32 = 0.15;
/// The cornice sticks out this far (and past the corners), and is this tall.
const CORNICE_DEPTH: f32 = 0.3;
const CORNICE_HEIGHT: f32 = 0.5;
/// Cornices are lighter than the walls, brick ones a lot.
const CORNICE_SHADE: f32 = 1.12;
const BRICK_CORNICE_SHADE: f32 = 1.3;

/// Cornice on tenements and brick buildings.
pub(super) fn cornice(mesh: &mut MeshBuilder, footprint: &Footprint, style: &BuildingStyle) {
    if !(matches!(style.facade, Facade::Tenement | Facade::Brick) && style.levels >= 2.0) {
        return;
    }
    let color = scale_color(style.wall, if style.facade == Facade::Brick { BRICK_CORNICE_SHADE } else { CORNICE_SHADE });
    let top = if style.roof_shape.is_pitched() { style.height - EAVES_BELOW_TOP } else { style.height };
    let bottom = top - CORNICE_HEIGHT;
    for (_, start, end) in footprint.free_edges() {
        let normal = out_normal(start, end);
        let direction = (end - start).normalize_or_zero();
        let (outer_start, outer_end) = (start + normal * CORNICE_DEPTH - direction * CORNICE_DEPTH, end + normal * CORNICE_DEPTH + direction * CORNICE_DEPTH);
        mesh.quad([to_3d(outer_start, bottom), to_3d(outer_end, bottom), to_3d(outer_end, top), to_3d(outer_start, top)], shade(color, facing(normal)));
        mesh.quad([to_3d(start, top), to_3d(end, top), to_3d(outer_end, top), to_3d(outer_start, top)], shade(color, Vec3::Y));
        mesh.quad([to_3d(start, bottom), to_3d(end, bottom), to_3d(outer_end, bottom), to_3d(outer_start, bottom)], shade(color, -Vec3::Y));
    }
}

/// Balconies on walls at least this long, on a share of the facades (those whose hash is over
/// this), at most this many per building.
const MIN_BALCONY_WALL: f32 = 9.0;
const BALCONY_FREE_FACADE_SHARE: f32 = 0.35;
const MAX_BALCONIES: usize = 240;
/// Share of modernist blocks with balconies.
const MODERNIST_BALCONY_SHARE: f32 = 0.35;

/// Balconies on prefab and some modernist blocks (none on the first floor over the `fronts` of
/// stores, whose signs they would hide).
pub(super) fn balconies(mesh: &mut MeshBuilder, footprint: &Footprint, style: &BuildingStyle, floor_height: f32, fronts: &[&Front]) {
    let balcony_style = style.facade == Facade::Prefab || (style.facade == Facade::Modernist && footprint.second_seed < MODERNIST_BALCONY_SHARE);
    if !(balcony_style && style.levels >= 3.0 && !style.house) {
        return;
    }
    let centre = footprint.centre;
    let accent = pick(&TENEMENT, geometry::hash01(centre.x, centre.y, 13));
    let cell = style.facade.window_cell_width();
    let mut count = 0;
    for (_, start, end) in footprint.free_edges() {
        let length = start.distance(end);
        if length < MIN_BALCONY_WALL || count > MAX_BALCONIES {
            continue;
        }
        // not every facade has balconies
        if geometry::hash01(start.x, start.y, 14) < BALCONY_FREE_FACADE_SHARE {
            continue;
        }
        let normal = out_normal(start, end);
        let direction = (end - start) / length;
        // in every other window column, from the first floor up
        let first_u = (length % cell) * 0.5;
        let mut column = 0;
        let mut distance = first_u + cell * 0.5;
        while distance < length - cell * 0.5 {
            if column % 2 == 1 {
                let point = start + direction * distance;
                let over_front = fronts.iter().any(|front| front.covers(point, BALCONY_HALF_WIDTH));
                for floor in if over_front { 2 } else { 1 }..style.levels as i32 {
                    balcony(mesh, point, direction, normal, floor as f32 * floor_height, accent);
                    count += 1;
                }
            }
            column += 1;
            distance += cell;
        }
    }
}

const BALCONY_HALF_WIDTH: f32 = 1.25;
const BALCONY_DEPTH: f32 = 1.1;
const BALCONY_SLAB_THICKNESS: f32 = 0.15;
const BALCONY_PARAPET_HEIGHT: f32 = 1.0;
const BALCONY_SLAB_COLOR: [u8; 3] = [170, 164, 176];

/// A balcony slab with a solid front parapet, projecting from a facade at `point` (along
/// `direction`, out along `normal`) at height `y`.
fn balcony(mesh: &mut MeshBuilder, point: Vec2, direction: Vec2, normal: Vec2, y: f32, accent: [u8; 3]) {
    let corners = |out: f32| [point - direction * BALCONY_HALF_WIDTH + normal * out, point + direction * BALCONY_HALF_WIDTH + normal * out];
    let [inner_start, inner_end] = corners(0.0);
    let [outer_start, outer_end] = corners(BALCONY_DEPTH);
    let (bottom, top) = (y - BALCONY_SLAB_THICKNESS, y + BALCONY_PARAPET_HEIGHT);
    // slab top and underside
    mesh.quad([to_3d(inner_start, y), to_3d(inner_end, y), to_3d(outer_end, y), to_3d(outer_start, y)], shade(BALCONY_SLAB_COLOR, Vec3::Y));
    mesh.quad([to_3d(inner_start, bottom), to_3d(inner_end, bottom), to_3d(outer_end, bottom), to_3d(outer_start, bottom)], shade(BALCONY_SLAB_COLOR, -Vec3::Y));
    // front parapet and sides
    let sideways = Vec3::new(direction.x, 0.0, direction.y);
    mesh.quad([to_3d(outer_start, bottom), to_3d(outer_end, bottom), to_3d(outer_end, top), to_3d(outer_start, top)], shade(accent, facing(normal)));
    mesh.quad([to_3d(inner_start, bottom), to_3d(outer_start, bottom), to_3d(outer_start, top), to_3d(inner_start, top)], shade(accent, -sideways));
    mesh.quad([to_3d(inner_end, bottom), to_3d(outer_end, bottom), to_3d(outer_end, top), to_3d(inner_end, top)], shade(accent, sideways));
}

const AWNING_COLORS: [[u8; 3]; 5] = [[230, 70, 120], [40, 170, 190], [120, 80, 200], [240, 140, 60], [60, 170, 110]];
const AWNING_STRIPE_COLOR: [u8; 3] = [242, 238, 230];
/// Awnings over shop fronts this long, on a share of them.
const AWNING_FRONT_LENGTHS: std::ops::RangeInclusive<f32> = 4.0..=40.0;
const AWNING_SHARE: f32 = 0.4;
/// The awning runs from its top at the wall (a share of the floor height) out and down to its
/// front edge; stripes about this wide; a valance this deep hangs from the front.
const AWNING_TOP_SHARE: f32 = 0.86;
const AWNING_FRONT_SHARE: f32 = 0.7;
const AWNING_STRIPE_WIDTH: f32 = 0.9;
const AWNING_DEPTH: f32 = 1.4;
const AWNING_WALL_GAP: f32 = 0.05;
const AWNING_VALANCE: f32 = 0.25;
/// The awning's slope, for its shading: this much up per metre out.
const AWNING_SLOPE: f32 = 1.6;

/// Striped awnings over some shop fronts.
pub(super) fn awnings(mesh: &mut MeshBuilder, footprint: &Footprint, floor_height: f32, street_facing: &dyn Fn(Vec2, Vec2) -> bool) {
    for (_, start, end) in footprint.free_edges() {
        let length = start.distance(end);
        if !AWNING_FRONT_LENGTHS.contains(&length) || geometry::hash01(start.x, end.y, 15) > AWNING_SHARE || !street_facing(start, end) {
            continue;
        }
        let normal = out_normal(start, end);
        let direction = (end - start) / length;
        let color = pick(&AWNING_COLORS, geometry::hash01(end.x, start.y, 16));
        let (top, front) = (floor_height * AWNING_TOP_SHARE, floor_height * AWNING_FRONT_SHARE);
        let stripes = (length / AWNING_STRIPE_WIDTH).floor().max(1.0) as i32;
        let stripe_width = length / stripes as f32;
        let slope_normal = Vec3::new(normal.x, AWNING_SLOPE, normal.y);
        for stripe in 0..stripes {
            let (stripe_start, stripe_end) = (start + direction * (stripe as f32 * stripe_width), start + direction * ((stripe + 1) as f32 * stripe_width));
            let stripe_color = if stripe % 2 == 0 { color } else { AWNING_STRIPE_COLOR };
            mesh.quad(
                [
                    to_3d(stripe_start + normal * AWNING_WALL_GAP, top),
                    to_3d(stripe_end + normal * AWNING_WALL_GAP, top),
                    to_3d(stripe_end + normal * AWNING_DEPTH, front),
                    to_3d(stripe_start + normal * AWNING_DEPTH, front),
                ],
                shade(stripe_color, slope_normal),
            );
        }
        // valance
        let (front_start, front_end) = (start + normal * AWNING_DEPTH, end + normal * AWNING_DEPTH);
        mesh.quad(
            [to_3d(front_start, front), to_3d(front_end, front), to_3d(front_end, front - AWNING_VALANCE), to_3d(front_start, front - AWNING_VALANCE)],
            shade(color, facing(normal)),
        );
    }
}

/// Trims on tall buildings (at least this high) whose hash is below the first share, on low
/// ones below the second; glass towers (at least this high) always, with vertical edges on a
/// share of them.
const TALL_TRIM_HEIGHT: f32 = 8.0;
const TALL_TRIM_SHARE: f32 = 0.55;
const LOW_TRIM_SHARE: f32 = 0.08;
const GLASS_TOWER_HEIGHT: f32 = 14.0;
const VERTICAL_TRIM_SHARE: f32 = 0.5;
/// The trim's band, below the parapet's top (or the eaves), and its offset off the wall.
const TRIM_BOTTOM_BELOW_TOP: f32 = 0.5;
const TRIM_TOP_BELOW_TOP: f32 = 0.22;
const PITCHED_TRIM_BOTTOM_BELOW_TOP: f32 = 0.42;
const PITCHED_TRIM_TOP_BELOW_TOP: f32 = 0.2;
const TRIM_OFFSET: f32 = 0.08;
/// Walls shorter than this get no trim.
const MIN_TRIM_WALL: f32 = 0.5;
/// The halo: its brightness, and how far it fades above and below the trim.
const TRIM_HALO_BRIGHTNESS: f32 = 0.3;
const TRIM_HALO_ABOVE: f32 = 0.45;
const TRIM_HALO_BELOW: f32 = 0.9;
/// Vertical trims on glass towers: their offset off the wall, their width, and their foot.
const VERTICAL_TRIM_OFFSET: f32 = 0.1;
const VERTICAL_TRIM_WIDTH: f32 = 0.25;
const VERTICAL_TRIM_FOOT: f32 = 0.5;
/// The trim's light on the wall under it and what stands before it: a light at least every this
/// far along a trim (m), this far out from the wall (m), aimed down and out by this much out per
/// metre down, this bright, reaching this far (m) in a cone of this half angle (radians).
const TRIM_LIGHT_SPACING: f32 = 12.0;
const TRIM_LIGHT_OUT: f32 = 0.5;
const TRIM_LIGHT_LEAN: f32 = 0.6;
const TRIM_LIGHT_BRIGHTNESS: f32 = 2.0;
const TRIM_LIGHT_RANGE: f32 = 9.0;
const TRIM_LIGHT_CONE: f32 = 1.2;

/// Neon trim along the top of the facade, with a soft additive halo.
pub(super) fn neon_trim(mesh: &mut MeshBuilder, glow: &mut MeshBuilder, footprint: &Footprint, style: &BuildingStyle, look: mielno::Look) {
    let (centre, height) = (footprint.centre, style.height);
    let trim_seed = geometry::hash01(centre.x, centre.y, 11);
    let tall = height >= TALL_TRIM_HEIGHT;
    let trims_suit = style.windows && !matches!(style.facade, Facade::Gothic | Facade::Timber) && look != mielno::Look::Lux;
    let glass_tower = style.facade == Facade::Glass && height > GLASS_TOWER_HEIGHT;
    if !(trims_suit && (glass_tower || (tall && trim_seed < TALL_TRIM_SHARE) || (!tall && trim_seed < LOW_TRIM_SHARE))) {
        return;
    }
    let color = NEON_COLORS[(geometry::hash01(centre.x, centre.y, 12) * NEON_COLORS.len() as f32) as usize % NEON_COLORS.len()];
    let top_of_walls = if !style.roof_shape.is_pitched() && footprint.area > MIN_PARAPET_AREA && !matches!(style.facade, Facade::House) { height + PARAPET_HEIGHT } else { height };
    let (bottom, top) = if style.roof_shape.is_pitched() {
        (height - PITCHED_TRIM_BOTTOM_BELOW_TOP, height - PITCHED_TRIM_TOP_BELOW_TOP)
    } else {
        (top_of_walls - TRIM_BOTTOM_BELOW_TOP, top_of_walls - TRIM_TOP_BELOW_TOP)
    };
    let halo_color = scale_color(color, TRIM_HALO_BRIGHTNESS);
    let halo_colors = [halo_color, halo_color, [0; 3], [0; 3]];
    for (_, start, end) in footprint.free_edges() {
        let length = start.distance(end);
        if length < MIN_TRIM_WALL {
            continue;
        }
        let outwards = out_normal(start, end) * TRIM_OFFSET;
        let along = (end - start) / length;
        let past_corner = along * TRIM_OFFSET;
        let (trim_start, trim_end) = (start + outwards - past_corner, end + outwards + past_corner);
        mesh.quad_with_corner_colors([to_3d(trim_start, bottom), to_3d(trim_end, bottom), to_3d(trim_end, top), to_3d(trim_start, top)], [color; 4], MATERIAL_GLOW);
        let normal = out_normal(start, end);
        let aim = Vec3::new(normal.x * TRIM_LIGHT_LEAN, -1.0, normal.y * TRIM_LIGHT_LEAN);
        let pieces = (length / TRIM_LIGHT_SPACING).ceil().max(1.0) as usize;
        for piece in 0..pieces {
            let along_trim = start + (end - start) * ((piece as f32 + 0.5) / pieces as f32);
            let position = to_3d(along_trim + normal * TRIM_LIGHT_OUT, (bottom + top) * 0.5);
            glow.light(Light::aimed(position, aim, color, TRIM_LIGHT_BRIGHTNESS, TRIM_LIGHT_RANGE, TRIM_LIGHT_CONE).nearby());
        }
        let (halo_start, halo_end) = (trim_start + outwards * 0.5, trim_end + outwards * 0.5);
        glow.quad_with_corner_colors(
            [to_3d(halo_start, top), to_3d(halo_end, top), to_3d(halo_end, top + TRIM_HALO_ABOVE), to_3d(halo_start, top + TRIM_HALO_ABOVE)],
            halo_colors,
            MATERIAL_ADDITIVE,
        );
        glow.quad_with_corner_colors(
            [to_3d(halo_start, bottom), to_3d(halo_end, bottom), to_3d(halo_end, bottom - TRIM_HALO_BELOW), to_3d(halo_start, bottom - TRIM_HALO_BELOW)],
            halo_colors,
            MATERIAL_ADDITIVE,
        );
        // vertical neon edges on glass towers
        if glass_tower && trim_seed < VERTICAL_TRIM_SHARE {
            let edge_start = start + out_normal(start, end) * VERTICAL_TRIM_OFFSET;
            let edge_end = edge_start + along * VERTICAL_TRIM_WIDTH;
            mesh.quad_with_corner_colors(
                [to_3d(edge_start, VERTICAL_TRIM_FOOT), to_3d(edge_end, VERTICAL_TRIM_FOOT), to_3d(edge_end, bottom), to_3d(edge_start, bottom)],
                [color; 4],
                MATERIAL_GLOW,
            );
            // its light along it, shining out from the corner
            let out = Vec3::new(normal.x - along.x, 0.0, normal.y - along.y);
            let pieces = ((bottom - VERTICAL_TRIM_FOOT) / TRIM_LIGHT_SPACING).ceil().max(1.0) as usize;
            for piece in 0..pieces {
                let height = VERTICAL_TRIM_FOOT + (bottom - VERTICAL_TRIM_FOOT) * ((piece as f32 + 0.5) / pieces as f32);
                let position = to_3d(edge_start + (normal - along) * TRIM_LIGHT_OUT, height);
                glow.light(Light::aimed(position, out, color, TRIM_LIGHT_BRIGHTNESS, TRIM_LIGHT_RANGE, TRIM_LIGHT_CONE).nearby());
            }
        }
    }
}
