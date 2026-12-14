//! What grows on each kind of land: trees on a jittered grid (in the mix of their woodland, palms
//! in parks), undergrowth and bushes in clumps, reeds in the marshes, dune grass on the dry sand,
//! fruit trees in rows, hay bales on some of the fields; the trees mapped on their own, and those
//! along tree rows.
//!
//! Plants stand on lattices anchored to the world, so that neighbouring areas line up, and only
//! the lattice points inside an area's triangles are visited (long, thin areas such as beaches
//! cost no more than their area).

use super::plants::{bush, grass_clump, hay_bale, DUNE_GRASS, REEDS};
use super::trees::{fruit_tree, palm, woodland_tree, Woodland};
use super::Spread;
use crate::geometry;
use crate::osm::{Area, MapData, Tags};
use crate::scenery::{landmarks, mielno, park};
use crate::terrain;
use crate::world::areas::Site;
use crate::world::chunks::Chunks;
use crate::world::polyline::{point_at, polyline_length};
use macroquad::math::Vec2;
use std::collections::HashMap;
use std::f32::consts::{FRAC_PI_2, TAU};

/// Sand turns wet towards the water: its ground cover's value is the distance to the water as a
/// share of this (m, see `GroundCover::uv`).
pub const SHORE_REACH: f32 = 40.0;
/// `shore_distance` looks for the water in this many directions, this far (m) at a time; water
/// at least this deep (m, interpolated over the terrain grid) counts.
const SHORE_DIRECTIONS: usize = 8;
const SHORE_STEP: f32 = 2.5;
const SHORE_DEPTH: f32 = 0.15;

/// How far (m) the nearest still water (the sea, a lake) is from `point`, up to `reach`.
fn shore_distance(point: Vec2, reach: f32) -> f32 {
    if terrain::water_depth(point) > SHORE_DEPTH {
        return 0.0;
    }
    let mut distance = SHORE_STEP;
    while distance <= reach {
        for direction in 0..SHORE_DIRECTIONS {
            let angle = direction as f32 / SHORE_DIRECTIONS as f32 * TAU;
            if terrain::water_depth(point + Vec2::new(angle.cos(), angle.sin()) * distance) > SHORE_DEPTH {
                return distance;
            }
        }
        distance += SHORE_STEP;
    }
    reach
}

/// The value of the sand cover at `point`: how far the water is, as a share of `SHORE_REACH`.
pub fn shore_value(point: Vec2) -> f32 {
    shore_distance(point, SHORE_REACH) / SHORE_REACH
}

/// A lattice of plants: points `spacing` m apart along and across `heading` (radians), each
/// moved at random by up to `jitter` (share 0..1) of the spacing.
#[derive(Clone, Copy)]
struct Lattice {
    spacing: Vec2,
    heading: f32,
    jitter: f32,
}

impl Lattice {
    const fn square(spacing: f32, jitter: f32) -> Lattice {
        Lattice { spacing: Vec2::new(spacing, spacing), heading: 0.0, jitter }
    }
}

/// The x extent of the part of `triangle` between heights `band_low` and `band_high`.
fn band_extent(triangle: &[Vec2; 3], band_low: f32, band_high: f32) -> Option<(f32, f32)> {
    let mut extent: Option<(f32, f32)> = None;
    let mut include = |x: f32| extent = Some(extent.map_or((x, x), |(low, high)| (low.min(x), high.max(x))));
    for index in 0..3 {
        let (start, end) = (triangle[index], triangle[(index + 1) % 3]);
        if start.y.max(end.y) < band_low || start.y.min(end.y) > band_high {
            continue;
        }
        if (end.y - start.y).abs() < 1e-6 {
            include(start.x);
            include(end.x);
            continue;
        }
        // the edge's part inside the band
        for y in [band_low.max(start.y.min(end.y)), band_high.min(start.y.max(end.y))] {
            include(start.x + (end.x - start.x) * (y - start.y) / (end.y - start.y));
        }
    }
    extent
}

fn in_triangle(point: Vec2, triangle: &[Vec2; 3]) -> bool {
    let sides = [0, 1, 2].map(|index| (triangle[(index + 1) % 3] - triangle[index]).perp_dot(point - triangle[index]));
    sides.iter().all(|side| *side >= 0.0) || sides.iter().all(|side| *side <= 0.0)
}

/// Visits the points of `lattice` inside `triangles` (jittered with hashes salted by `salt`).
/// With a `window` (a box in the world), only the lattice points that can fall in it are
/// looked at (and some around it): the points are the same, wherever the search stops.
fn lattice_points(triangles: &[[Vec2; 3]], lattice: Lattice, salt: u32, window: Option<(Vec2, Vec2)>, mut visit: impl FnMut(Vec2)) {
    let along = Vec2::from_angle(lattice.heading);
    let across = along.perp();
    let spacing = lattice.spacing;
    let reach = spacing * (lattice.jitter * 0.5);
    // in the lattice's frame: x along its heading, y across
    let to_local = |corner: Vec2| Vec2::new(corner.dot(along), corner.dot(across));
    let local_window = window.map(|(low, high)| geometry::bounds_of([low, Vec2::new(high.x, low.y), high, Vec2::new(low.x, high.y)].map(to_local)));
    for triangle in triangles {
        let local = triangle.map(to_local);
        let (mut low, mut high) = geometry::bounds_of(local);
        if let Some((window_low, window_high)) = local_window {
            (low, high) = (low.max(window_low), high.min(window_high));
            if low.cmpgt(high).any() {
                continue;
            }
        }
        let (first_row, last_row) = (((low.y - reach.y) / spacing.y).ceil() as i64, ((high.y + reach.y) / spacing.y).floor() as i64);
        for row in first_row..=last_row {
            let row_y = row as f32 * spacing.y;
            let Some((low_x, high_x)) = band_extent(&local, row_y - reach.y, row_y + reach.y) else { continue };
            let (low_x, high_x) = if local_window.is_some() { (low_x.max(low.x), high_x.min(high.x)) } else { (low_x, high_x) };
            for column in ((low_x - reach.x) / spacing.x).ceil() as i64..=((high_x + reach.x) / spacing.x).floor() as i64 {
                let anchor = Vec2::new(column as f32 * spacing.x, row_y);
                let jitter = Vec2::new(geometry::hash01(anchor.x, anchor.y, salt) - 0.5, geometry::hash01(anchor.x, anchor.y, salt + 1) - 0.5);
                let point = anchor + jitter * spacing * lattice.jitter;
                if in_triangle(point, &local) {
                    visit(along * point.x + across * point.y);
                }
            }
        }
    }
}

/// Smooth noise (0..1, mostly near 0.5) with features about `size` m apart: where plants grow
/// in clumps.
fn patches(point: Vec2, size: f32, salt: u32) -> f32 {
    let scaled = point / size;
    let cell = scaled.floor();
    let offset = scaled - cell;
    let smooth = offset * offset * (Vec2::splat(3.0) - 2.0 * offset);
    let corner = |dx: f32, dy: f32| geometry::hash01(cell.x + dx, cell.y + dy, salt);
    let (top, bottom) = (corner(0.0, 0.0) + (corner(1.0, 0.0) - corner(0.0, 0.0)) * smooth.x, corner(0.0, 1.0) + (corner(1.0, 1.0) - corner(0.0, 1.0)) * smooth.x);
    top + (bottom - top) * smooth.y
}

#[derive(Clone, Copy)]
enum Plant {
    /// bushes: their radius, and the share of evergreens (junipers, yews, thujas)
    Bush { radius: Spread, evergreen: f32 },
    Reeds,
    DuneGrass,
    FruitTree,
    /// a tree on its own, of this woodland
    Tree(Woodland),
}

/// Plants of one kind scattered over an area on a lattice: kept where the patch noise (in patches
/// `patch` m across) is above `above`, so that they grow in clumps; with `patch` 0, kept at
/// random, a share `1 - above` of them.
#[derive(Clone, Copy)]
struct Scatter {
    plant: Plant,
    lattice: Lattice,
    patch: f32,
    above: f32,
}

const fn scatter(plant: Plant, spacing: f32, patch: f32, above: f32) -> Scatter {
    Scatter { plant, lattice: Lattice::square(spacing, LATTICE_JITTER), patch, above }
}

/// Plants are jittered by this share of their lattice's spacing.
const LATTICE_JITTER: f32 = 0.85;
const SMALL_BUSHES: Spread = Spread::new(0.7, 0.8);
const BUSHES: Spread = Spread::new(1.0, 1.2);
/// Bushes are this share of their radius tall, and more.
const BUSH_HEIGHT: Spread = Spread::new(1.1, 0.7);

/// Undergrowth in the woods.
const WOOD: &[Scatter] = &[scatter(Plant::Bush { radius: BUSHES, evergreen: 0.2 }, 18.0, 30.0, 0.48)];
const SCRUB: &[Scatter] = &[scatter(Plant::Bush { radius: BUSHES, evergreen: 0.1 }, 7.5, 14.0, 0.42)];
/// Hedges of bushes and a tree here and there in the meadows.
const GRASSLAND: &[Scatter] = &[scatter(Plant::Bush { radius: BUSHES, evergreen: 0.1 }, 26.0, 60.0, 0.58), scatter(Plant::Tree(Woodland::Deciduous), 70.0, 0.0, 0.65)];
/// Junipers on the heath.
const HEATH: &[Scatter] = &[scatter(Plant::Bush { radius: SMALL_BUSHES, evergreen: 0.7 }, 9.0, 20.0, 0.5)];
/// Reed beds and a few willows in the marshes.
const MARSH: &[Scatter] = &[scatter(Plant::Reeds, 6.5, 18.0, 0.45), scatter(Plant::Bush { radius: BUSHES, evergreen: 0.0 }, 30.0, 50.0, 0.6)];
/// Alders and birches over sedge in the swamps.
const SWAMP: &[Scatter] = &[scatter(Plant::Tree(Woodland::Deciduous), 15.0, 0.0, 0.35), scatter(Plant::Reeds, 9.0, 15.0, 0.5)];
/// Stunted pines and birches over heather in the bogs.
const BOG: &[Scatter] = &[scatter(Plant::Tree(Woodland::Coniferous), 18.0, 0.0, 0.5), scatter(Plant::Bush { radius: SMALL_BUSHES, evergreen: 0.6 }, 10.0, 20.0, 0.45)];
/// Marram on the dunes (only in the belt between `DUNES_FROM` and `DUNES_TO` from the water).
const BEACH: &[Scatter] = &[scatter(Plant::DuneGrass, 3.2, 9.0, 0.5)];
const PARK: &[Scatter] = &[scatter(Plant::Bush { radius: BUSHES, evergreen: 0.3 }, 12.0, 20.0, 0.5)];
/// Thujas and yews between the graves.
const CEMETERY: &[Scatter] = &[scatter(Plant::Bush { radius: SMALL_BUSHES, evergreen: 0.8 }, 7.0, 0.0, 0.75)];
const ALLOTMENTS: &[Scatter] = &[scatter(Plant::FruitTree, 9.0, 0.0, 0.55), scatter(Plant::Bush { radius: SMALL_BUSHES, evergreen: 0.3 }, 8.0, 0.0, 0.7)];

/// Dune grass grows this far (m) from the water and no further: on the dunes at the back of the
/// beach, not where people lie.
const DUNES_FROM: f32 = 42.0;
const DUNES_TO: f32 = 90.0;
/// The distance to the water is looked up once per square this big (m) on the dunes.
const DUNE_CELL: f32 = 8.0;
/// Reeds stand in water up to this deep (m).
const REED_WATER_DEPTH: f32 = 1.0;
/// Orchard trees stand in rows this far apart, this far apart along the row (m; the rows follow
/// the mowing stripes), moved by this share of that.
const ORCHARD_ROW_SPACING: f32 = 6.0;
const ORCHARD_TREE_SPACING: f32 = 4.5;
const ORCHARD_JITTER: f32 = 0.08;
/// This share of the fields have hay bales lying on them, along the crop rows, on a lattice of
/// this spacing (m: along the rows, across them), this many of its points (share).
const BALE_FIELD_SHARE: f32 = 0.12;
const BALE_SPACING: Vec2 = Vec2::new(22.0, 14.0);
const BALE_JITTER: f32 = 0.7;
const BALES_ON_LATTICE: f32 = 0.45;
/// Bales lie turned from the rows by up to this much (radians).
const BALE_TURN: f32 = 0.35;

/// Trees on areas stand on a lattice jittered by this share of their spacing...
const TREE_JITTER: f32 = 0.8;
/// ...clear of roads by this much; bushes, reeds and grass by these.
const TREE_ROAD_CLEARANCE: f32 = 7.0;
const BUSH_ROAD_CLEARANCE: f32 = 3.5;
const GRASS_ROAD_CLEARANCE: f32 = 2.0;
/// Shares of palms among the trees in parks (Mielno's and elsewhere, unless a park says otherwise).
const RESORT_PALM_SHARE: f32 = 0.85;
const PARK_PALM_SHARE: f32 = 0.45;

/// The plants scattered over an area with these tags, besides its trees.
fn scatters(tags: &Tags) -> &'static [Scatter] {
    let tag = |key: &str| tags.get(key).map(|value| value.as_str());
    if let Some(leisure) = tag("leisure") {
        return if matches!(leisure, "park" | "garden") { PARK } else { &[] };
    }
    match (tag("natural"), tag("landuse")) {
        (Some("wood"), _) | (None, Some("forest")) => WOOD,
        (Some("scrub"), _) => SCRUB,
        (Some("grassland" | "fell"), _) | (None, Some("meadow" | "greenfield")) => GRASSLAND,
        (Some("heath"), _) => HEATH,
        (Some("wetland"), _) => match tag("wetland") {
            Some("swamp") => SWAMP,
            Some("bog") => BOG,
            Some("wet_meadow") => GRASSLAND,
            _ => MARSH,
        },
        (Some("sand" | "beach"), _) => BEACH,
        (None, Some("cemetery")) => CEMETERY,
        (None, Some("allotments")) => ALLOTMENTS,
        _ => &[],
    }
}

/// The seeds that shape a tree at `point` (see `trees::woodland_tree`).
fn tree_seeds(point: Vec2) -> (f32, f32) {
    (geometry::hash01(point.x, point.y, 3), geometry::hash01(point.x, point.y, 4))
}

/// What grows on an area.
pub struct Growth {
    pub trees: usize,
    /// bushes, clumps of grass, hay bales
    pub plants: usize,
}

/// Plants what grows on `area`, whose triangles are `triangles`: trees on a lattice
/// `tree_spacing` m apart (0: none; palms among them in parks), and the plants of its kind of
/// land. `direction` (radians) is the area's pattern's (see `GroundCover::uv`): orchards are
/// planted along its mowing stripes and bales lie along its crop rows.
pub fn plant_area(chunks: &mut Chunks, area: &Area, triangles: &[[Vec2; 3]], tree_spacing: f32, direction: f32, site: &Site, hints: &landmarks::Hints) -> Growth {
    let tag = |key: &str| area.tags.get(key).map(|value| value.as_str());
    let mut growth = Growth { trees: 0, plants: 0 };
    let window = chunks.window();
    let clear = |point: Vec2, road_clearance: f32| !site.near_road(point, road_clearance) && !site.in_building(point) && !site.in_water(point);
    if tree_spacing > 0.0 {
        let woodland = Woodland::of(&area.tags);
        let parkish = matches!(tag("leisure"), Some("park" | "garden"));
        lattice_points(triangles, Lattice::square(tree_spacing, TREE_JITTER), 7, window, |point| {
            if !clear(point, TREE_ROAD_CLEARANCE) {
                return;
            }
            let palm_share = if mielno::in_resort(point) { RESORT_PALM_SHARE } else { hints.park.palm_share(point, PARK_PALM_SHARE) };
            let (variant_seed, size_seed) = tree_seeds(point);
            if parkish && geometry::hash01(point.x, point.y, 9) < palm_share {
                palm(chunks.on_ground(point), point, variant_seed, size_seed);
            } else {
                woodland_tree(chunks.on_ground(point), point, woodland, variant_seed, size_seed);
            }
            growth.trees += 1;
        });
    }
    if matches!(tag("landuse"), Some("orchard" | "vineyard" | "plant_nursery")) {
        let rows = Lattice { spacing: Vec2::new(ORCHARD_TREE_SPACING, ORCHARD_ROW_SPACING), heading: direction + FRAC_PI_2, jitter: ORCHARD_JITTER };
        lattice_points(triangles, rows, 13, window, |point| {
            if clear(point, BUSH_ROAD_CLEARANCE) {
                fruit_tree(chunks.on_ground(point), point, geometry::hash01(point.x, point.y, 14));
                growth.trees += 1;
            }
        });
    }
    if tag("landuse") == Some("farmland") && geometry::hash01(direction, 0.0, 15) < BALE_FIELD_SHARE {
        let bales = Lattice { spacing: BALE_SPACING, heading: direction + FRAC_PI_2, jitter: BALE_JITTER };
        lattice_points(triangles, bales, 16, window, |point| {
            let seed = geometry::hash01(point.x, point.y, 18);
            if seed < BALES_ON_LATTICE && clear(point, BUSH_ROAD_CLEARANCE) {
                let heading = direction + (geometry::hash01(point.x, point.y, 19) - 0.5) * 2.0 * BALE_TURN;
                hay_bale(chunks.on_ground(point), point, heading, seed / BALES_ON_LATTICE);
                growth.plants += 1;
            }
        });
    }
    // the distance to the water, per square of the dunes
    let mut shore_cache: HashMap<(i32, i32), f32> = HashMap::new();
    for (index, scatter) in scatters(&area.tags).iter().enumerate() {
        let salt = 20 + 4 * index as u32;
        lattice_points(triangles, scatter.lattice, salt, window, |point| {
            let kept = if scatter.patch > 0.0 { patches(point, scatter.patch, salt + 2) > scatter.above } else { geometry::hash01(point.x, point.y, salt + 2) >= scatter.above };
            if !kept {
                return;
            }
            let seed = geometry::hash01(point.x, point.y, salt + 3);
            match scatter.plant {
                Plant::Bush { radius, evergreen } => {
                    if clear(point, BUSH_ROAD_CLEARANCE) {
                        let radius = radius.at(seed);
                        let height = radius * BUSH_HEIGHT.at(geometry::hash01(point.x, point.y, salt + 4));
                        bush(chunks.on_ground(point), point, radius, height, seed, geometry::hash01(point.y, point.x, salt + 5) < evergreen);
                        growth.plants += 1;
                    }
                }
                Plant::Reeds => {
                    // reeds stand in the shallows too
                    if !site.near_road(point, GRASS_ROAD_CLEARANCE) && !site.in_building(point) && terrain::water_depth(point) < REED_WATER_DEPTH {
                        grass_clump(chunks.on_ground(point), point, &REEDS, seed);
                        growth.plants += 1;
                    }
                }
                Plant::DuneGrass => {
                    let cell = ((point.x / DUNE_CELL).floor() as i32, (point.y / DUNE_CELL).floor() as i32);
                    let centre = (Vec2::new(cell.0 as f32, cell.1 as f32) + 0.5) * DUNE_CELL;
                    let shore = *shore_cache.entry(cell).or_insert_with(|| shore_distance(centre, DUNES_TO));
                    if (DUNES_FROM..DUNES_TO).contains(&shore) && clear(point, GRASS_ROAD_CLEARANCE) {
                        grass_clump(chunks.on_ground(point), point, &DUNE_GRASS, seed);
                        growth.plants += 1;
                    }
                }
                Plant::FruitTree => {
                    if clear(point, BUSH_ROAD_CLEARANCE) {
                        fruit_tree(chunks.on_ground(point), point, seed);
                        growth.trees += 1;
                    }
                }
                Plant::Tree(woodland) => {
                    if clear(point, TREE_ROAD_CLEARANCE) {
                        let (variant_seed, size_seed) = tree_seeds(point);
                        woodland_tree(chunks.on_ground(point), point, woodland, variant_seed, size_seed);
                        growth.trees += 1;
                    }
                }
            }
        });
    }
    growth
}

/// Single trees (OSM nodes) stand this far from roads at least.
const SINGLE_TREE_ROAD_CLEARANCE: f32 = 3.5;
/// The share of palms among single trees, unless a park says otherwise.
const SINGLE_TREE_PALM_SHARE: f32 = 0.7;

/// The trees mapped on their own (natural monuments as old trees, palms in palm parks and in
/// Mielno). Returns how many there are.
pub fn single_trees(chunks: &mut Chunks, data: &MapData, site: &Site, hints: &landmarks::Hints) -> usize {
    let mut count = 0;
    for feature in &data.points {
        let point = feature.position;
        if feature.tags.get("natural").is_some_and(|natural| natural == "tree") && !site.near_road(point, SINGLE_TREE_ROAD_CLEARANCE) && !site.in_water(point) {
            let (variant_seed, size_seed) = tree_seeds(point);
            if feature.tags.get("denotation").is_some_and(|denotation| denotation == "natural_monument") {
                park::old_tree(chunks.on_ground(point), point, variant_seed);
            } else if geometry::hash01(point.x, point.y, 9) < hints.park.palm_share(point, SINGLE_TREE_PALM_SHARE) || mielno::in_resort(point) {
                palm(chunks.on_ground(point), point, variant_seed, size_seed);
            } else {
                woodland_tree(chunks.on_ground(point), point, Woodland::Mixed, variant_seed, size_seed);
            }
            count += 1;
        }
    }
    count
}

/// Trees along tree rows stand this far apart (m), moved along the row by up to this share of it.
const TREE_ROW_SPACING: f32 = 8.0;
const TREE_ROW_JITTER: f32 = 0.2;

/// The trees along OSM tree rows (avenues of limes and poplars along the country roads), of
/// broadleaf species unless tagged otherwise. Returns how many there are.
pub fn tree_rows(chunks: &mut Chunks, data: &MapData, site: &Site) -> usize {
    let mut count = 0;
    for way in data.ways.iter().filter(|way| way.tags.get("natural").is_some_and(|natural| natural == "tree_row")) {
        let woodland = match Woodland::of(&way.tags) {
            Woodland::Mixed => Woodland::Deciduous,
            woodland => woodland,
        };
        let length = polyline_length(&way.points);
        let mut distance = TREE_ROW_SPACING * 0.5;
        while distance < length {
            let (anchor, _) = point_at(&way.points, distance);
            let shift = (geometry::hash01(anchor.x, anchor.y, 23) - 0.5) * TREE_ROW_SPACING * TREE_ROW_JITTER;
            let (point, _) = point_at(&way.points, distance + shift);
            distance += TREE_ROW_SPACING;
            if site.near_road(point, SINGLE_TREE_ROAD_CLEARANCE) || site.in_building(point) || site.in_water(point) {
                continue;
            }
            let (variant_seed, size_seed) = tree_seeds(point);
            woodland_tree(chunks.on_ground(point), point, woodland, variant_seed, size_seed);
            count += 1;
        }
    }
    count
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lattice_points_fall_in_their_triangle_once() {
        // a square in two triangles, and a long thin sliver
        let square = [[Vec2::new(0.0, 0.0), Vec2::new(100.0, 0.0), Vec2::new(100.0, 100.0)], [Vec2::new(0.0, 0.0), Vec2::new(100.0, 100.0), Vec2::new(0.0, 100.0)]];
        let mut points = Vec::new();
        lattice_points(&square, Lattice::square(10.0, 0.8), 1, None, |point| points.push(point));
        assert!((90..=110).contains(&points.len()), "about one point per 100 m²: {}", points.len());
        assert!(points.iter().all(|point| point.x >= 0.0 && point.x <= 100.0 && point.y >= 0.0 && point.y <= 100.0));
        let sliver = [[Vec2::new(0.0, 0.0), Vec2::new(1000.0, 1000.0), Vec2::new(1000.0, 1004.0)]];
        let mut count = 0;
        lattice_points(&sliver, Lattice { spacing: Vec2::new(2.0, 2.0), heading: 0.3, jitter: 0.5 }, 1, None, |point| {
            assert!(in_triangle(point, &sliver[0]));
            count += 1;
        });
        // 2000 m² at 4 m² a point
        assert!((300..=700).contains(&count), "{count}");
    }

    #[test]
    fn woods_have_undergrowth_and_marshes_reeds() {
        let tags = |pairs: &[(&str, &str)]| pairs.iter().map(|(key, value)| (key.to_string(), value.to_string())).collect::<Tags>();
        assert!(matches!(scatters(&tags(&[("landuse", "forest")]))[0].plant, Plant::Bush { .. }));
        assert!(matches!(scatters(&tags(&[("natural", "wetland"), ("wetland", "reedbed")]))[0].plant, Plant::Reeds));
        assert!(matches!(scatters(&tags(&[("natural", "wetland"), ("wetland", "swamp")]))[0].plant, Plant::Tree(Woodland::Deciduous)));
        assert!(scatters(&tags(&[("landuse", "residential")])).is_empty());
    }
}
