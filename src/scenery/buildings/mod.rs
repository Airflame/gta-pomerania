//! Procedural buildings from OSM footprints: facade style selection (houses, tenements,
//! prefab blocks, glass offices, brick, half-timbered, ...), walls with procedural windows,
//! roofs, and detail geometry (balconies, parapets, cornices, awnings, rooftop clutter,
//! chimneys and neon trims).

mod details;
mod roof;
mod style;

use crate::geometry::{self, OrientedRect};
use crate::osm::Tags;
use crate::render::{shade, to_3d, Facade, Light, MeshBuilder};
use crate::scenery::zabka::Front;
use crate::scenery::{campus, mielno};
use crate::world::{Chunks, Map2D, RoadKind, Roads};
use macroquad::math::{Vec2, Vec3};

pub use style::{building_style, BuildingStyle, RoofShape};
pub(crate) use details::PARAPET_HEIGHT;

/// Footprints smaller than this are left out, m².
const MIN_FOOTPRINT_AREA: f32 = 4.0;

/// Footprint after normalisation: CCW outer ring and CW holes, and the area, or None if
/// degenerate.
pub fn normalise(outer: &[Vec2], holes: &[Vec<Vec2>]) -> Option<(Vec<Vec2>, Vec<Vec<Vec2>>, f32)> {
    let mut outer = geometry::open_ring(outer);
    if outer.len() < 3 {
        return None;
    }
    if geometry::signed_area(&outer) < 0.0 {
        outer.reverse();
    }
    let holes: Vec<Vec<Vec2>> = holes
        .iter()
        .map(|hole| {
            let mut hole = geometry::open_ring(hole);
            if geometry::signed_area(&hole) > 0.0 {
                hole.reverse();
            }
            hole
        })
        .filter(|hole| hole.len() >= 3)
        .collect();
    let area = geometry::signed_area(&outer) - holes.iter().map(|hole| -geometry::signed_area(hole)).sum::<f32>();
    if area < MIN_FOOTPRINT_AREA {
        return None;
    }
    Some((outer, holes, area))
}

/// Outward unit normal of edge `start`-`end` of a CCW ring.
pub fn out_normal(start: Vec2, end: Vec2) -> Vec2 {
    let direction = (end - start).normalize_or_zero();
    Vec2::new(direction.y, -direction.x)
}

/// For `facade_walls`: no facade gets shop neon.
pub fn no_shops(_start: Vec2, _end: Vec2) -> bool {
    false
}

/// The shader's window pattern has one floor per this many units of v.
pub(crate) const PATTERN_FLOOR_HEIGHT: f32 = 3.0;
/// Walls shorter than this get no windows, m.
pub(crate) const MIN_WINDOWED_WALL: f32 = 2.5;
/// The window pattern starts this many cells in (so that u stays clear of the style's start).
pub(crate) const PATTERN_START_CELLS: f32 = 4.0;
/// v of walls without windows (see `render::PLAIN_UV`).
const PLAIN_V: f32 = -1.0;

/// The lit windows' light on the street before a wall: a light at least every this far along it
/// (m), at this share of the lowest floor's height, this far out from the wall (m), aimed out and
/// this much down per metre out, in this colour times this bright, reaching this far (m) in a
/// cone of this half angle (radians).
const WINDOW_LIGHT_SPACING: f32 = 10.0;
const WINDOW_LIGHT_HEIGHT_SHARE: f32 = 0.6;
const WINDOW_LIGHT_OUT: f32 = 0.4;
const WINDOW_LIGHT_DIP: f32 = 0.8;
const WINDOW_LIGHT_COLOR: [u8; 3] = [255, 205, 150];
const WINDOW_LIGHT_BRIGHTNESS: f32 = 0.5;
const WINDOW_LIGHT_RANGE: f32 = 6.0;
const WINDOW_LIGHT_CONE: f32 = 1.2;

/// Walls of a ring from height `bottom` to `top`, with the facade pattern, and the light of their
/// lit windows. `shop_of` decides per edge whether the facade gets shop neon.
#[allow(clippy::too_many_arguments)]
pub fn facade_walls(mesh: &mut MeshBuilder, ring: &[Vec2], bottom: f32, top: f32, wall: [u8; 3], facade: Facade, windows: bool, floor_height: f32, shop_of: &dyn Fn(Vec2, Vec2) -> bool) {
    let count = ring.len();
    let window_scale = PATTERN_FLOOR_HEIGHT / floor_height;
    let cell = facade.window_cell_width();
    for index in 0..count {
        let (start, end) = (ring[index], ring[(index + 1) % count]);
        let length = start.distance(end);
        if length < 1e-3 {
            continue;
        }
        let normal = out_normal(start, end);
        let color = shade(wall, Vec3::new(normal.x, 0.0, normal.y));
        let has_windows = windows && length > MIN_WINDOWED_WALL;
        // windows centred on the wall
        let first_u = (length % cell) * 0.5 + cell * PATTERN_START_CELLS + facade.uv_offset(has_windows && shop_of(start, end));
        let (start_u, end_u) = if has_windows { (first_u, first_u + length) } else { (0.0, 0.0) };
        let top_v = if has_windows { (top - bottom) * window_scale } else { PLAIN_V };
        let bottom_v = if has_windows { 0.0 } else { PLAIN_V };
        mesh.quad_with_uv(
            [to_3d(start, bottom), to_3d(end, bottom), to_3d(end, top), to_3d(start, top)],
            color,
            true,
            [[start_u, bottom_v], [end_u, bottom_v], [end_u, top_v], [start_u, top_v]],
        );
        if has_windows {
            let height = bottom + (top - bottom).min(floor_height) * WINDOW_LIGHT_HEIGHT_SHARE;
            let aim = Vec3::new(normal.x, -WINDOW_LIGHT_DIP, normal.y);
            let lights = (length / WINDOW_LIGHT_SPACING).ceil() as usize;
            for light in 0..lights {
                let point = start.lerp(end, (light as f32 + 0.5) / lights as f32) + normal * WINDOW_LIGHT_OUT;
                mesh.light(Light::aimed(to_3d(point, height), aim, WINDOW_LIGHT_COLOR, WINDOW_LIGHT_BRIGHTNESS, WINDOW_LIGHT_RANGE, WINDOW_LIGHT_CONE).nearby());
            }
        }
    }
}

/// A footprint made ready for building on, and what is derived from it.
struct Footprint {
    outer: Vec<Vec2>,
    /// per edge of `outer`: a party wall, against another building
    party: Vec<bool>,
    /// whether the ends of the bounding box's long axis (-axis, +axis) are against another building
    shared_ends: [bool; 2],
    area: f32,
    triangles: Vec<[Vec2; 3]>,
    centre: Vec2,
    /// minimum-area bounding box
    bounding: OrientedRect,
    /// per-building random numbers (0..1)
    seed: f32,
    second_seed: f32,
}

impl Footprint {
    /// The edges of the outer ring that are not party walls: (index, start, end).
    fn free_edges(&self) -> impl Iterator<Item = (usize, Vec2, Vec2)> + '_ {
        let count = self.outer.len();
        (0..count).filter(|&index| !self.party[index]).map(move |index| (index, self.outer[index], self.outer[(index + 1) % count]))
    }
}

/// A wing inside another building is this much higher, so that two roofs of one height do not z-fight.
const WING_ROOF_STEP: f32 = 0.06;
/// Colours of buildings on the 2D map (the resort's are gold).
const MAP_COLOR: [u8; 3] = [70, 48, 100];
const RESORT_MAP_COLOR: [u8; 3] = [128, 92, 44];
/// Floors are this high at least and at most, m.
const MIN_FLOOR_HEIGHT: f32 = 2.6;
const MAX_FLOOR_HEIGHT: f32 = 4.5;
/// Roofs on posts: the roof's thickness, the posts' half width and colour.
const CANOPY_THICKNESS: f32 = 0.3;
const CANOPY_POST_HALF_WIDTH: f32 = 0.15;
const CANOPY_POST_COLOR: [u8; 3] = [90, 84, 100];
/// A facade faces a street if a street passes within this distance of a point this far out from
/// its middle, and is long enough for a shop front.
const STREET_REACH: f32 = 13.0;
const STREET_PROBE_DISTANCE: f32 = 2.0;
const MIN_SHOP_FRONT_LENGTH: f32 = 5.0;
/// Shop fronts on buildings with at least this many levels.
const MIN_SHOP_LEVELS: f32 = 2.0;
/// Party walls are found by probing this far outside the middle of walls at least this long
/// (squared, m²).
const PARTY_WALL_PROBE: f32 = 0.3;
const MIN_PARTY_WALL_LENGTH_SQUARED: f32 = 0.25;

/// A building on footprint `outer` (with `holes`), styled from its tags. `beside` tells whether
/// a point lies in another building: walls shared with a neighbour (party walls) get no parapet,
/// cornice, balconies, awnings or trim, which would lie in the neighbour's walls and roof, and
/// pitched roofs end flush there instead of overhanging into the next roof. No awnings or low balconies hang before
/// the `fronts` of stores on it. Its walls go into
/// `walls` (for collisions) and its footprint onto the 2D map.
#[allow(clippy::too_many_arguments)]
pub fn add_building(chunks: &mut Chunks, roads: Roads, outer: &[Vec2], holes: &[Vec<Vec2>], tags: &Tags, beside: &dyn Fn(Vec2) -> bool, fronts: &[&Front], walls: &mut Vec<(Vec2, Vec2)>, map: &mut Map2D) {
    let Some((outer, holes, area)) = normalise(outer, holes) else { return };
    let centre = geometry::centroid(&outer);
    let bounding = geometry::min_area_rectangle(&outer);
    let rectness = if holes.is_empty() { area / (4.0 * bounding.half_length * bounding.half_width).max(1e-3) } else { 0.0 };
    let (seed, second_seed) = (geometry::hash01(centre.x, centre.y, 1), geometry::hash01(centre.x, centre.y, 2));
    let triangles = geometry::triangulate(&outer, &holes);
    let mut style = building_style(tags, area, rectness, seed, second_seed, centre);
    if let Some((facade, wall)) = campus::street_look(tags, seed) {
        style.facade = facade;
        style.wall = wall;
    }
    let look = if mielno::in_resort(centre) { mielno::restyle(&mut style, tags, area, seed, second_seed) } else { mielno::Look::Plain };
    if beside(centre) {
        // inside another building (a wing mapped over the main block)
        style.height += WING_ROOF_STEP;
    }
    let height = style.height;
    let map_color = if look == mielno::Look::Plain { MAP_COLOR } else { RESORT_MAP_COLOR };
    for triangle in &triangles {
        map.triangles.push((*triangle, map_color));
    }
    let floor_height = (height / style.levels).clamp(MIN_FLOOR_HEIGHT, MAX_FLOOR_HEIGHT);
    let mut glow = MeshBuilder::new();
    let mesh = chunks.on_ground(centre);

    if style.roof_only {
        let underside = height - CANOPY_THICKNESS;
        for triangle in &triangles {
            mesh.triangle(to_3d(triangle[0], height), to_3d(triangle[1], height), to_3d(triangle[2], height), shade(style.roof, Vec3::Y));
            mesh.triangle(to_3d(triangle[0], underside), to_3d(triangle[1], underside), to_3d(triangle[2], underside), shade(style.roof, -Vec3::Y));
        }
        // support posts at the corners
        let post_half_size = Vec3::new(CANOPY_POST_HALF_WIDTH, 0.0, CANOPY_POST_HALF_WIDTH);
        for corner in outer.iter().step_by(2) {
            mesh.cuboid(to_3d(*corner, 0.0) - post_half_size, to_3d(*corner, underside) + post_half_size, CANOPY_POST_COLOR, true);
        }
        return;
    }

    for ring in std::iter::once(&outer).chain(holes.iter()) {
        let count = ring.len();
        for index in 0..count {
            let (start, end) = (ring[index], ring[(index + 1) % count]);
            if start.distance_squared(end) < 1e-6 {
                continue;
            }
            map.outlines.push((start, end));
            if style.solid {
                walls.push((start, end));
            }
        }
    }

    // Shop-front neon only on street-facing facades of suitable styles.
    let shop_style = matches!(style.facade, Facade::Tenement | Facade::Prefab | Facade::Brick | Facade::Storefront | Facade::Modernist) && style.levels >= MIN_SHOP_LEVELS;
    let street_facing = |start: Vec2, end: Vec2| -> bool {
        let probe = (start + end) * 0.5 + out_normal(start, end) * STREET_PROBE_DISTANCE;
        start.distance(end) > MIN_SHOP_FRONT_LENGTH && roads.any_near(probe, STREET_REACH, RoadKind::street)
    };
    let shop_of = |start: Vec2, end: Vec2| shop_style && street_facing(start, end);
    facade_walls(mesh, &outer, 0.0, height, style.wall, style.facade, style.windows, floor_height, &shop_of);
    for hole in &holes {
        facade_walls(mesh, hole, 0.0, height, style.wall, style.facade, style.windows, floor_height, &no_shops);
    }
    // walls against another building, probed just outside their middle
    let party: Vec<bool> = (0..outer.len())
        .map(|index| {
            let (start, end) = (outer[index], outer[(index + 1) % outer.len()]);
            start.distance_squared(end) > MIN_PARTY_WALL_LENGTH_SQUARED && beside((start + end) * 0.5 + out_normal(start, end) * PARTY_WALL_PROBE)
        })
        .collect();
    let shared_ends = [-1.0f32, 1.0].map(|side| beside(bounding.center + bounding.long_axis * (side * (bounding.half_length + PARTY_WALL_PROBE))));
    let footprint = Footprint { outer, party, shared_ends, area, triangles, centre, bounding, seed, second_seed };
    details::parapet(mesh, &footprint, &style);
    details::cornice(mesh, &footprint, &style);
    details::balconies(mesh, &footprint, &style, floor_height, fronts);
    if shop_style {
        let free = |start: Vec2, end: Vec2| street_facing(start, end) && !fronts.iter().any(|front| front.is_on(start, end));
        details::awnings(mesh, &footprint, floor_height, &free);
    }
    roof::roof(mesh, &mut glow, &footprint, &style);
    details::neon_trim(mesh, &mut glow, &footprint, &style, look);
    mielno::dress(mesh, &mut glow, &footprint.outer, look, &style, height, floor_height, area, &street_facing);
    if !glow.indices.is_empty() {
        chunks.glow_on_ground(centre).append(&glow);
    }
}
