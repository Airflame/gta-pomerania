//! Building the areas (land use, water, buildings) and the trees on them, in parallel parts
//! that are joined in order.

use super::chunks::Chunks;
use super::indoor::Interior;
use super::map2d::Map2D;
use super::ribbons::conformed;
use super::roads::{RoadKind, Roads};
use super::style::{area_style, AreaStyle, PARKING_COLOR, WATER_COLOR};
use super::vegetation::{palm, tree};
use crate::geometry::{self, Grid};
use crate::osm::{Area, MapData};
use crate::parallel;
use crate::render::{CROP_ROWS_UV, MATERIAL_TINT, MATERIAL_WATER, MATERIAL_WET, MOWING_STRIPES_UV};
use crate::scenery::{buildings, campus, landmarks, malls, mielno, park};
use crate::terrain::GROUND_UV;
use macroquad::math::Vec2;

/// What the areas (land use, water, buildings) in a range add to the world.
#[derive(Default)]
pub(super) struct AreasPart {
    pub(super) chunks: Chunks,
    pub(super) walls: Vec<(Vec2, Vec2)>,
    /// building footprints and outlines for the 2D map
    pub(super) map: Map2D,
    /// land use for the 2D map: (layer height, triangle, colour)
    pub(super) ground: Vec<(f32, [Vec2; 3], [u8; 3])>,
    /// buildings that can be walked into
    pub(super) interiors: Vec<Interior>,
    pub(super) building_count: usize,
    pub(super) tree_count: usize,
}

impl AreasPart {
    /// Appends the next part (in area order), apart from its chunks.
    fn append(&mut self, part: AreasPart) {
        self.walls.extend(part.walls);
        self.map.triangles.extend(part.map.triangles);
        self.map.lines.extend(part.map.lines);
        self.map.outlines.extend(part.map.outlines);
        self.ground.extend(part.ground);
        self.interiors.extend(part.interiors);
        self.building_count += part.building_count;
        self.tree_count += part.tree_count;
    }
}

/// The road network and the building footprints, for placing things clear of them.
pub struct Site<'a> {
    pub roads: Roads<'a>,
    pub footprints: Vec<&'a [Vec2]>,
    footprint_grid: Grid,
    /// ponds, lakes and rivers drawn as areas (with their islands)
    water: Vec<&'a Area>,
    water_grid: Grid,
}

impl<'a> Site<'a> {
    const FOOTPRINT_GRID_CELL: f32 = 40.0;
    const WATER_GRID_CELL: f32 = 128.0;

    pub(super) fn new(data: &'a MapData, roads: Roads<'a>) -> Site<'a> {
        let footprints: Vec<&[Vec2]> = data.areas.iter().filter(|area| area.tags.contains_key("building")).map(|area| area.outer.as_slice()).collect();
        let mut footprint_grid = Grid::new(Self::FOOTPRINT_GRID_CELL);
        for (index, footprint) in footprints.iter().enumerate() {
            let (low, high) = geometry::bounds(footprint);
            footprint_grid.insert_box(low, high, index as u32);
        }
        let water: Vec<&Area> = data.areas.iter().filter(|area| area_style(&area.tags).is_some_and(|style| style.color == WATER_COLOR)).collect();
        let mut water_grid = Grid::new(Self::WATER_GRID_CELL);
        for (index, area) in water.iter().enumerate() {
            let (low, high) = geometry::bounds(&area.outer);
            water_grid.insert_box(low, high, index as u32);
        }
        Site { roads, footprints, footprint_grid, water, water_grid }
    }

    /// Is `point` on water (and not on an island)?
    pub fn in_water(&self, point: Vec2) -> bool {
        let mut found = false;
        self.water_grid.query(point, point, |index| found = found || in_area(point, self.water[index as usize]));
        found
    }

    /// Is `point` inside a building other than the one with footprint `own`?
    pub fn in_other_building(&self, point: Vec2, own: &[Vec2]) -> bool {
        let mut found = false;
        self.footprint_grid.query(point, point, |index| {
            let footprint = self.footprints[index as usize];
            found = found || (!std::ptr::eq(footprint, own) && geometry::point_in_polygon(point, footprint));
        });
        found
    }

    pub fn in_building(&self, point: Vec2) -> bool {
        let mut found = false;
        self.footprint_grid.query(point, point, |index| found = found || geometry::point_in_polygon(point, self.footprints[index as usize]));
        found
    }

    /// Is a road (not a footpath, cycleway or track) within `radius` of `point`?
    pub fn near_road(&self, point: Vec2, radius: f32) -> bool {
        self.roads.any_near(point, radius, RoadKind::wide)
    }
}

/// Builds all areas on all cores. Returns what they add to the world apart from the meshes,
/// and the meshes of each part (in area order).
pub(super) fn area_features(data: &MapData, site: &Site, hints: &landmarks::Hints) -> (AreasPart, Vec<Chunks>) {
    let lifts = layer_lifts(data);
    let mut areas = AreasPart::default();
    let mut meshes = Vec::new();
    for mut part in parallel::map_ranges(data.areas.len(), |range| {
        let mut part = AreasPart::default();
        range.for_each(|index| area_feature(&mut part, &data.areas[index], lifts[index], site, hints));
        part
    }) {
        meshes.push(std::mem::take(&mut part.chunks));
        areas.append(part);
    }
    (areas, meshes)
}

/// Is `point` inside the area (and not in one of its holes)?
fn in_area(point: Vec2, area: &Area) -> bool {
    geometry::point_in_polygon(point, &area.outer) && !area.holes.iter().any(|hole| geometry::point_in_polygon(point, hole))
}

/// Do two areas overlap? (corners and edge midpoints of each tested against the other; areas
/// that only share a border may count as overlapping, which costs nothing)
fn overlap(first: &Area, second: &Area) -> bool {
    let probe = |area: &Area, other: &Area| area.outer.windows(2).any(|edge| in_area(edge[0], other) || in_area((edge[0] + edge[1]) * 0.5, other));
    probe(first, second) || probe(second, first)
}

/// Sub-layers of ground layers of one class are this far apart (m), at most this many of them.
const SUB_LAYER_STEP: f32 = 0.002;
const MAX_SUB_LAYERS: u32 = 4;
const LAYER_GRID_CELL: f32 = 256.0;

/// Extra height (under 1 cm) for each ground layer. The land-use classes share heights
/// (`area_style`), and two layers at one height z-fight where they overlap (a church's
/// `religious` plot inside `residential`, `farmland` over `residential`, `wetland` on `grassland`).
/// So the smaller area goes on top: one sub-layer above the highest larger area of the same
/// height that it overlaps. Sub-layers are 2 mm apart, at most four of them, so that every layer
/// keeps 2 mm from its neighbours and from the next class 1 cm up: the depth buffer tells 2 mm
/// apart to the fog's end, not the fractions of a millimetre that halving steps came down to
/// (reed beds in a swamp in a marsh by Lubiatowo lake, 0.6 mm under the forest, flickered).
/// Deeper stacks are rare (two areas in the whole map) and share the top sub-layer.
fn layer_lifts(data: &MapData) -> Vec<f32> {
    struct Layer {
        area: usize,
        lift: f32,
        size: f32,
        low: Vec2,
        high: Vec2,
    }
    let mut layers: Vec<Layer> = data
        .areas
        .iter()
        .enumerate()
        .filter(|(_, area)| area.outer.len() >= 4 && !area.tags.contains_key("building"))
        .filter_map(|(index, area)| {
            let lift = area_style(&area.tags)?.lift;
            let (low, high) = geometry::bounds(&area.outer);
            Some(Layer { area: index, lift, size: geometry::signed_area(&area.outer).abs(), low, high })
        })
        .collect();
    // by height, then largest first (index for ties: the result must not depend on the run)
    layers.sort_by(|first, second| first.lift.total_cmp(&second.lift).then(second.size.total_cmp(&first.size)).then(first.area.cmp(&second.area)));
    let mut sub_layer = vec![0u32; data.areas.len()];
    let mut start = 0;
    while start < layers.len() {
        let end = start + layers[start..].iter().position(|layer| layer.lift != layers[start].lift).unwrap_or(layers.len() - start);
        // each height on its own: the larger areas already placed are in the grid
        let mut grid = Grid::new(LAYER_GRID_CELL);
        for (index, layer) in layers[start..end].iter().enumerate() {
            let mut highest_below = None;
            grid.query(layer.low, layer.high, |placed| {
                let other = &layers[start + placed as usize];
                let other_sub_layer = sub_layer[other.area];
                let boxes_overlap = other.low.cmple(layer.high).all() && layer.low.cmple(other.high).all();
                if highest_below.is_none_or(|highest| other_sub_layer > highest) && boxes_overlap && overlap(&data.areas[layer.area], &data.areas[other.area]) {
                    highest_below = Some(other_sub_layer);
                }
            });
            sub_layer[layer.area] = highest_below.map_or(0, |highest| highest + 1);
            grid.insert_box(layer.low, layer.high, index as u32);
        }
        start = end;
    }
    sub_layer.iter().map(|&level| SUB_LAYER_STEP * level.min(MAX_SUB_LAYERS) as f32).collect()
}

/// Trees on areas stand on a grid jittered by this share of their spacing...
const TREE_JITTER: f32 = 0.8;
/// ...clear of roads by this much.
const TREE_ROAD_CLEARANCE: f32 = 7.0;
/// Shares of palms among the trees in parks (Mielno's and elsewhere, unless a park says otherwise).
const RESORT_PALM_SHARE: f32 = 0.85;
const PARK_PALM_SHARE: f32 = 0.45;

/// The ground pattern of an area (crop rows on farmland, mowing stripes on lawns, plain ground
/// otherwise), as the second uv coordinate the shader reads.
fn ground_pattern(area: &Area) -> f32 {
    let tag = |key: &str| area.tags.get(key).map(|value| value.as_str());
    if tag("landuse") == Some("farmland") {
        CROP_ROWS_UV
    } else if matches!(tag("leisure"), Some("park" | "garden" | "pitch")) || matches!(tag("landuse"), Some("grass" | "meadow" | "village_green" | "recreation_ground")) {
        MOWING_STRIPES_UV
    } else {
        GROUND_UV[1]
    }
}

/// Area `area`: a building, or a ground layer (land use, water) with trees scattered over it,
/// `sub_layer_lift` above its class's height (see `layer_lifts`).
fn area_feature(part: &mut AreasPart, area: &Area, sub_layer_lift: f32, site: &Site, hints: &landmarks::Hints) {
    let chunks = &mut part.chunks;
    if area.tags.contains_key("building") {
        part.building_count += 1;
        let built_as_landmark = malls::try_build(chunks, area, &mut part.walls, &mut part.map, &mut part.interiors, &hints.malls)
            || park::try_build(chunks, area, &mut part.walls, &mut part.map)
            || campus::try_build(chunks, area, &mut part.walls, &mut part.map)
            || landmarks::try_build(chunks, area, &mut part.walls, &mut part.map, hints);
        if !built_as_landmark {
            buildings::add_building(chunks, site.roads, &area.outer, &area.holes, &area.tags, &|point| site.in_other_building(point, &area.outer), &mut part.walls, &mut part.map);
        }
        return;
    }
    let Some(AreaStyle { color, lift, tree_spacing }) = area_style(&area.tags) else { return };
    let lift = lift + sub_layer_lift;
    let outer = geometry::open_ring(&area.outer);
    if outer.len() < 3 {
        return;
    }
    let holes: Vec<Vec<Vec2>> = area.holes.iter().map(|hole| geometry::open_ring(hole)).filter(|hole| hole.len() >= 3).collect();
    let triangles = geometry::triangulate(&outer, &holes);
    let centre = geometry::centroid(&outer);
    {
        // lakes and rivers go to the water pass
        let mesh = if color == WATER_COLOR { chunks.water_draped(centre) } else { chunks.draped(centre) };
        let material = if color == WATER_COLOR {
            MATERIAL_WATER
        } else if color == PARKING_COLOR {
            MATERIAL_WET
        } else {
            MATERIAL_TINT
        };
        // the pattern's direction differs per area
        let uv = [geometry::hash01(centre.x, centre.y, 17) * std::f32::consts::PI, ground_pattern(area)];
        // `draped` adds the ground height to every corner
        for triangle in &triangles {
            conformed(mesh, *triangle, &|_| lift, color, material, uv);
        }
    }
    part.ground.extend(triangles.into_iter().map(|triangle| (lift, triangle, color)));
    if tree_spacing <= 0.0 {
        return;
    }
    // trees on a jittered grid (palms in parks)
    let parkish = matches!(area.tags.get("leisure").map(|value| value.as_str()), Some("park" | "garden"));
    let (low, high) = geometry::bounds(&outer);
    let mut row_z = low.y;
    while row_z < high.y {
        let mut column_x = low.x;
        while column_x < high.x {
            let jitter = Vec2::new(geometry::hash01(column_x, row_z, 7) - 0.5, geometry::hash01(column_x, row_z, 8) - 0.5);
            let point = Vec2::new(column_x + jitter.x * tree_spacing * TREE_JITTER, row_z + jitter.y * tree_spacing * TREE_JITTER);
            column_x += tree_spacing;
            if !geometry::point_in_polygon(point, &outer) || holes.iter().any(|hole| geometry::point_in_polygon(point, hole)) {
                continue;
            }
            if site.near_road(point, TREE_ROAD_CLEARANCE) || site.in_building(point) || site.in_water(point) {
                continue;
            }
            let palm_share = if mielno::in_resort(point) { RESORT_PALM_SHARE } else { hints.park.palm_share(point, PARK_PALM_SHARE) };
            let (variant_seed, size_seed) = tree_seeds(point);
            if parkish && geometry::hash01(point.x, point.y, 9) < palm_share {
                palm(chunks.on_ground(point), point, variant_seed, size_seed);
            } else {
                tree(chunks.on_ground(point), point, variant_seed, size_seed);
            }
            part.tree_count += 1;
        }
        row_z += tree_spacing;
    }
}

/// The seeds that shape a tree at `point` (see `vegetation::tree`).
fn tree_seeds(point: Vec2) -> (f32, f32) {
    (geometry::hash01(point.x, point.y, 3), geometry::hash01(point.x, point.y, 4))
}

/// Single trees (OSM nodes) stand this far from roads at least.
const SINGLE_TREE_ROAD_CLEARANCE: f32 = 3.5;
/// The share of palms among single trees, unless a park says otherwise.
const SINGLE_TREE_PALM_SHARE: f32 = 0.7;

/// The trees mapped on their own (natural monuments as old trees, palms in palm parks and in
/// Mielno). Returns how many there are.
pub(super) fn single_trees(chunks: &mut Chunks, data: &MapData, site: &Site, hints: &landmarks::Hints) -> usize {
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
                tree(chunks.on_ground(point), point, variant_seed, size_seed);
            }
            count += 1;
        }
    }
    count
}

#[cfg(test)]
mod tests {
    use super::*;

    fn area(tag: (&str, &str), x: f32, z: f32, size: f32) -> Area {
        let outer = vec![Vec2::new(x, z), Vec2::new(x + size, z), Vec2::new(x + size, z + size), Vec2::new(x, z + size), Vec2::new(x, z)];
        Area { outer, holes: Vec::new(), tags: [(tag.0.to_string(), tag.1.to_string())].into() }
    }

    /// Overlapping layers of one height are stacked smallest on top, under the next class.
    #[test]
    fn same_height_layers_are_stacked() {
        let data = MapData {
            ways: Vec::new(),
            points: Vec::new(),
            areas: vec![
                area(("landuse", "religious"), 1400.0, -13200.0, 40.0),   // church plot in the estate
                area(("landuse", "residential"), 1300.0, -13300.0, 500.0), // the estate
                area(("landuse", "farmland"), 1700.0, -13000.0, 300.0),    // overlaps the estate's corner
                area(("landuse", "residential"), 3000.0, -13300.0, 100.0), // elsewhere
                area(("landuse", "commercial"), 1450.0, -13250.0, 50.0),   // a class of its own
                area(("building", "yes"), 1410.0, -13190.0, 10.0),
            ],
        };
        let lifts = layer_lifts(&data);
        assert_eq!(lifts[1], 0.0, "the largest stays at its class's height");
        assert_eq!((lifts[0], lifts[2]), (0.002, 0.002), "one sub-layer up, 2 mm: {lifts:?}");
        assert_eq!((lifts[3], lifts[4], lifts[5]), (0.0, 0.0, 0.0), "no overlap at the same height: {lifts:?}");
    }
}
