//! Building the areas (land use, water, buildings) and what grows on them (see `vegetation`), in
//! parallel parts that are joined in order.

use super::chunks::{Chunks, Keep};
use super::indoor::Ramp;
use super::locations::Location;
use super::map2d::Map2D;
use super::ribbons::conformed_in_chunks;
use super::roads::{unpaved, RoadKind, Roads};
use super::style::{area_style, ground_cover, AreaStyle, PARKING_COLOR, WATER_COLOR};
use super::vegetation::{plant_area, shore_value};
use crate::geometry::{self, Grid, IndexedPolygon};
use crate::osm::{Area, MapData};
use crate::parallel;
use crate::render::{GroundCover, MATERIAL_TINT, MATERIAL_WATER, MATERIAL_WET};
use crate::scenery::{buildings, campus, landmarks, malls, park};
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
    /// the insides of buildings, and the landings and steps outside their doors
    pub(super) locations: Vec<Location>,
    pub(super) doorsteps: Vec<Ramp>,
    pub(super) building_count: usize,
    pub(super) tree_count: usize,
    /// bushes, clumps of reeds and grass, hay bales
    pub(super) plant_count: usize,
}

impl AreasPart {
    /// Appends the next part (in area order), apart from its chunks.
    fn append(&mut self, part: AreasPart) {
        self.walls.extend(part.walls);
        self.map.triangles.extend(part.map.triangles);
        self.map.lines.extend(part.map.lines);
        self.map.outlines.extend(part.map.outlines);
        self.ground.extend(part.ground);
        self.locations.extend(part.locations);
        self.doorsteps.extend(part.doorsteps);
        self.building_count += part.building_count;
        self.tree_count += part.tree_count;
        self.plant_count += part.plant_count;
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

    /// The footprints of the buildings that reach into the box `low`..`high`.
    pub fn footprints_near(&self, low: Vec2, high: Vec2) -> Vec<&'a [Vec2]> {
        let mut indices = Vec::new();
        self.footprint_grid.query(low, high, |index| indices.push(index));
        indices.sort_unstable();
        indices.dedup();
        indices.into_iter().map(|index| self.footprints[index as usize]).collect()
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

/// Builds the areas `indices` (in ascending order) on all cores, keeping the chunks `keep`
/// covers; `lifts` are the ground layers' sub-layer lifts (see `layer_lifts`). Returns what they
/// add to the world apart from the meshes, and the meshes of each part (in area order).
pub(super) fn area_features(data: &MapData, indices: &[u32], lifts: &[f32], site: &Site, hints: &landmarks::Hints, keep: Keep) -> (AreasPart, Vec<Chunks>) {
    let mut areas = AreasPart::default();
    let mut meshes = Vec::new();
    for mut part in parallel::map_ranges(indices.len(), |range| {
        let mut part = AreasPart { chunks: Chunks::new(keep), ..AreasPart::default() };
        range.for_each(|index| {
            let area = indices[index] as usize;
            area_feature(&mut part, &data.areas[area], lifts[area], site, hints)
        });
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

/// An area prepared for many `in_area` tests (see `IndexedPolygon`).
struct IndexedArea<'a> {
    outer: IndexedPolygon<'a>,
    holes: Vec<IndexedPolygon<'a>>,
}

impl<'a> IndexedArea<'a> {
    fn new(area: &'a Area) -> IndexedArea<'a> {
        IndexedArea { outer: IndexedPolygon::new(&area.outer), holes: area.holes.iter().map(|hole| IndexedPolygon::new(hole)).collect() }
    }

    /// The same as `in_area`.
    fn contains(&self, point: Vec2) -> bool {
        self.outer.contains(point) && !self.holes.iter().any(|hole| hole.contains(point))
    }
}

/// Do two areas overlap? (corners and edge midpoints of each tested against the other; areas
/// that only share a border may count as overlapping, which costs nothing)
fn overlap(first: &Area, second: &Area, first_indexed: &IndexedArea, second_indexed: &IndexedArea) -> bool {
    let probe = |area: &Area, other: &IndexedArea| area.outer.windows(2).any(|edge| other.contains(edge[0]) || other.contains((edge[0] + edge[1]) * 0.5));
    probe(first, second_indexed) || probe(second, first_indexed)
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
pub(super) fn layer_lifts(data: &MapData) -> Vec<f32> {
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
    let indexed: Vec<IndexedArea> = parallel::map(&layers, |layer| IndexedArea::new(&data.areas[layer.area]));
    let mut sub_layer = vec![0u32; data.areas.len()];
    let mut start = 0;
    while start < layers.len() {
        let end = start + layers[start..].iter().position(|layer| layer.lift != layers[start].lift).unwrap_or(layers.len() - start);
        // each height on its own: the larger areas already placed are in the grid
        let mut grid = Grid::new(LAYER_GRID_CELL);
        for (index, layer) in layers[start..end].iter().enumerate() {
            // each larger area once (a large one is in many cells of the grid); the highest
            // overlapping one counts, whatever the order
            let mut candidates = Vec::new();
            grid.query(layer.low, layer.high, |placed| candidates.push(placed));
            candidates.sort_unstable();
            candidates.dedup();
            let mut highest_below = None;
            for placed in candidates {
                let other_index = start + placed as usize;
                let other = &layers[other_index];
                let other_sub_layer = sub_layer[other.area];
                let boxes_overlap = other.low.cmple(layer.high).all() && layer.low.cmple(other.high).all();
                if highest_below.is_none_or(|highest| other_sub_layer > highest)
                    && boxes_overlap
                    && overlap(&data.areas[layer.area], &data.areas[other.area], &indexed[start + index], &indexed[other_index])
                {
                    highest_below = Some(other_sub_layer);
                }
            }
            sub_layer[layer.area] = highest_below.map_or(0, |highest| highest + 1);
            grid.insert_box(layer.low, layer.high, index as u32);
        }
        start = end;
    }
    sub_layer.iter().map(|&level| SUB_LAYER_STEP * level.min(MAX_SUB_LAYERS) as f32).collect()
}

/// Area `area`: a building, or a ground layer (land use, water) in its ground cover with what
/// grows on it, `sub_layer_lift` above its class's height (see `layer_lifts`).
fn area_feature(part: &mut AreasPart, area: &Area, sub_layer_lift: f32, site: &Site, hints: &landmarks::Hints) {
    let chunks = &mut part.chunks;
    if area.tags.contains_key("building") {
        part.building_count += 1;
        let built_as_landmark = malls::try_build(chunks, area, &mut part.walls, &mut part.map, &mut part.locations, &mut part.doorsteps, &hints.malls)
            || park::try_build(chunks, area, &mut part.walls, &mut part.map)
            || campus::try_build(chunks, area, &mut part.walls, &mut part.map)
            || landmarks::try_build(chunks, area, &mut part.walls, &mut part.map, hints);
        if !built_as_landmark {
            buildings::add_building(chunks, site.roads, &area.outer, &area.holes, &area.tags, &|point| site.in_other_building(point, &area.outer), &hints.stores.fronts_on(&area.outer), &mut part.walls, &mut part.map);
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
    // the direction of the area's pattern (crop rows, mowing stripes, plots), which also tells
    // areas apart
    let direction = GroundCover::direction(geometry::hash01(centre.x, centre.y, 17));
    // the ground layer and what grows on it, where chunks are kept (the global pass only wants
    // the map's triangles)
    if chunks.keeps_meshes() {
        let near: Vec<[Vec2; 3]> = triangles
            .iter()
            .filter(|triangle| {
                let (low, high) = geometry::bounds(triangle.as_slice());
                chunks.keeps_any(low, high)
            })
            .copied()
            .collect();
        // lakes and rivers go to the water pass
        let water = color == WATER_COLOR;
        let cover = ground_cover(&area.tags);
        let material = if color == WATER_COLOR {
            MATERIAL_WATER
        } else if color == PARKING_COLOR && !cover.is_some_and(unpaved) {
            MATERIAL_WET
        } else {
            MATERIAL_TINT
        };
        let uv_at = |point: Vec2| match cover {
            Some(GroundCover::Sand) => GroundCover::Sand.uv(direction, shore_value(point)),
            Some(cover) => cover.uv(direction, 0.0),
            None => [direction, GROUND_UV[1]],
        };
        // `draped` adds the ground height to every corner
        for triangle in &near {
            conformed_in_chunks(chunks, water, *triangle, &|_| lift, color, material, &uv_at);
        }
        let growth = plant_area(chunks, area, &near, tree_spacing, direction, site, hints);
        part.tree_count += growth.trees;
        part.plant_count += growth.plants;
    }
    part.ground.extend(triangles.into_iter().map(|triangle| (lift, triangle, color)));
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
            borders: Vec::new(),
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
