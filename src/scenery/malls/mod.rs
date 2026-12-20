//! The shopping malls Forum Koszalin (Paderewskiego 1, 2008) and Galeria Emka (Jana Pawła II 20,
//! 2002, extended 2023), outside and in. The outside stands in the world; the inside is a
//! location of its own (see `world::locations`), built when it is loaded, which the entrances lead
//! into. Its coordinates are the world's, so it lines up with the outside behind its doors.
//!
//! Each mall is drawn as a plan (`plan`) on its real OSM footprint: two storeys laid out on a grid
//! of 4 m cells, with the anchors and shops where the tenant lists and the footprint suggest
//! them, entrances where OSM footpaths meet the walls, a void over the galleries with escalators,
//! skylights, and Forum's roof parking over its single-storey east wing (Kaufland). The interiors
//! have a mallsoft look: pastel checkered floors, neon coves and balustrades, palms, fountains,
//! classical busts and floating orb lamps, in their own soft light (see `MATERIAL_INDOOR`).
//!
//! - `plan`: what a plan says (the grid's characters, units, escalators, entrances, decor, signs)
//! - `forum`, `emka`: the two plans
//! - `layout`: a plan placed on its footprint (the cells, the ground floor's height, clipping)
//! - `shell`: the outer walls and the roofs with their skylights, outside and inside
//! - `entrances`: the doorways, outside (doors, canopies, signs, steps and bollards) and inside
//! - `deck`: the car park on Forum's low roof
//! - `rooms`: floors, ceilings with their lights, and the walls inside
//! - `fronts`: the units' fronts with their doors and signs, the balustrades round the voids
//! - `fittings`: what furnishes the units (racks, shelving, screens, counters, tables)
//! - `decor`: the escalators, the orb lamps over the voids, and where the dressing stands
//! - `dressing`: the dressing's models (palms, fountains, busts, benches, planters, islands)
//! - `tests`

mod deck;
mod decor;
mod dressing;
mod emka;
mod entrances;
mod fittings;
mod forum;
mod fronts;
mod layout;
mod plan;
mod rooms;
mod shell;
#[cfg(test)]
mod tests;

use crate::geometry;
use crate::osm::{tag, Area, MapData};
use crate::render::MeshBuilder;
use crate::scenery::buildings::normalise;
use crate::world::indoor::{Interior, Ramp, Storey};
use crate::world::locations::{Door, LocationBuilder};
use crate::world::{Barrier, Chunks, Keep, Location, Map2D};
use layout::{Cell, Layout};
use macroquad::math::Vec2;
use plan::Plan;
use std::sync::Arc;

/// The side of a cell of the plans, m.
const CELL: f32 = 4.0;
/// Floor to floor, and from a floor to its ceiling, m.
const STOREY_HEIGHT: f32 = 6.0;
const CEILING_HEIGHT: f32 = 5.2;
/// The roof over the upper storey, and the parapet round the roofs, m above the ground floor.
const ROOF: f32 = 12.5;
const PARAPET: f32 = 1.0;
/// Walls inside stop what is from this far below their storey's floor up to its ceiling, m.
const BARRIER_BELOW: f32 = 0.6;

/// The floor of a storey, above the ground floor.
fn floor_of(storey: usize) -> f32 {
    storey as f32 * STOREY_HEIGHT
}

/// The ceiling of a storey, above the ground floor.
fn ceiling_of(storey: usize) -> f32 {
    floor_of(storey) + CEILING_HEIGHT
}

/// The extension of Galeria Emka is the largest retail building with a corner this near the
/// main building, m, of at least this area, m².
const EXTENSION_REACH: f32 = 6.0;
const MIN_EXTENSION_AREA: f32 = 3000.0;

/// The footprints of the malls in the map data (as they are in it, to recognise them by).
#[derive(Default)]
pub struct Sites {
    forum: Option<Vec<Vec2>>,
    emka: Option<Vec<Vec2>>,
    emka_extension: Option<Vec<Vec2>>,
}

impl Sites {
    /// The footprints each mall stands on, for the ground under them to be graded flat.
    pub fn pads(&self) -> Vec<Vec<Vec<Vec2>>> {
        let forum = self.forum.iter().cloned().collect();
        let emka = [&self.emka, &self.emka_extension].into_iter().flatten().cloned().collect();
        vec![forum, emka]
    }

    pub fn find(data: &MapData) -> Sites {
        let is_building = |area: &&Area| area.tags.contains_key("building");
        let forum = data.areas.iter().filter(is_building).find(|area| tag(&area.tags, "name") == "Forum Koszalin").map(|area| area.outer.clone());
        let emka = data
            .areas
            .iter()
            .filter(is_building)
            .find(|area| tag(&area.tags, "building") == "retail" && tag(&area.tags, "addr:street").contains("Jana Pawła II") && tag(&area.tags, "addr:housenumber") == "20")
            .map(|area| area.outer.clone());
        let emka_extension = emka.as_ref().and_then(|main| {
            let near_main = |point: &Vec2| (0..main.len()).any(|index| geometry::closest_point_on_segment(*point, main[index], main[(index + 1) % main.len()]).0.distance(*point) < EXTENSION_REACH);
            data.areas
                .iter()
                .filter(is_building)
                .filter(|area| tag(&area.tags, "building") == "retail" && area.outer != *main)
                .filter(|area| geometry::signed_area(&area.outer).abs() >= MIN_EXTENSION_AREA && area.outer.iter().any(near_main))
                .max_by(|first, second| geometry::signed_area(&first.outer).abs().total_cmp(&geometry::signed_area(&second.outer).abs()))
                .map(|area| area.outer.clone())
        });
        Sites { forum, emka, emka_extension }
    }
}

/// Builds a mall's outside if `area` is one (Galeria Emka's extension is built with the main
/// building), and adds its inside to the `locations`, with the landings and steps up to its doors
/// to the `doorsteps`. Returns false for other buildings.
pub fn try_build(chunks: &mut Chunks, area: &Area, walls: &mut Vec<(Vec2, Vec2)>, map: &mut Map2D, locations: &mut Vec<Location>, doorsteps: &mut Vec<Ramp>, sites: &Sites) -> bool {
    let is = |site: &Option<Vec<Vec2>>| site.as_ref().is_some_and(|outer| *outer == area.outer);
    let ring = |outer: &[Vec2]| normalise(outer, &[]).map(|(outer, _, _)| outer);
    let (plan, polygons): (&Plan, Vec<Vec<Vec2>>) = if is(&sites.forum) {
        (&forum::PLAN, ring(&area.outer).into_iter().collect())
    } else if is(&sites.emka) {
        (&emka::PLAN, std::iter::once(&area.outer).chain(sites.emka_extension.as_ref()).filter_map(|outer| ring(outer)).collect())
    } else {
        return is(&sites.emka_extension);
    };
    if polygons.is_empty() {
        return false;
    }
    let inside = MallInside { plan, polygons: polygons.clone() };
    let layout = Layout::new(plan, polygons);
    let doors = build_outside(chunks, walls, map, doorsteps, &layout);
    locations.push(Location { name: plan.name.to_string(), greeting: Some(plan.greeting.to_string()), footprint: layout.polygons.clone(), doors, builder: Arc::new(inside) });
    true
}

/// What a mall adds to the collisions inside it: walls between two heights and ramps, kept in
/// heights above the ground floor until the interior is made.
#[derive(Default)]
pub(super) struct Collisions {
    barriers: Vec<Barrier>,
    ramps: Vec<Ramp>,
}

impl Collisions {
    /// A wall from `bottom` to `top` (above the ground floor).
    fn barrier(&mut self, start: Vec2, end: Vec2, bottom: f32, top: f32) {
        self.barriers.push(Barrier { start, end, bottom, top });
    }

    /// A wall across a whole storey.
    fn storey_wall(&mut self, start: Vec2, end: Vec2, storey: usize) {
        self.barrier(start, end, floor_of(storey) - BARRIER_BELOW, ceiling_of(storey));
    }

    /// The four walls round a box (a planter, a column), on a storey.
    fn block(&mut self, corners: [Vec2; 4], storey: usize) {
        for index in 0..4 {
            self.storey_wall(corners[index], corners[(index + 1) % 4], storey);
        }
    }
}

/// Malls on the 2D map.
const MAP_COLOR: [u8; 3] = [120, 64, 128];

/// Builds the mall's outside: the shell with its walls and the ramps up to its doors, and the
/// mall on the map. Returns its doors.
fn build_outside(chunks: &mut Chunks, walls: &mut Vec<(Vec2, Vec2)>, map: &mut Map2D, doorsteps: &mut Vec<Ramp>, layout: &Layout) -> Vec<Door> {
    let mut outside = MeshBuilder::new();
    let mut outside_glow = MeshBuilder::new();
    let mut ramps = Vec::new();
    let doorways = shell::build_outside(layout, &mut outside, &mut outside_glow, walls, &mut ramps);
    let centre = layout.grid.frame.centre;
    chunks.lifted(centre, layout.base).append(&outside);
    chunks.occluded_glow_lifted(centre, layout.base).append(&outside_glow);
    doorsteps.extend(ramps.into_iter().map(|ramp| lifted(ramp, layout.base)));
    for polygon in &layout.polygons {
        for triangle in geometry::triangulate(polygon, &[]) {
            map.triangles.push((triangle, MAP_COLOR));
        }
        for index in 0..polygon.len() {
            map.outlines.push((polygon[index], polygon[(index + 1) % polygon.len()]));
        }
    }
    doorways.iter().map(|doorway| Door { outside: doorway.threshold(layout.base), inside: doorway.threshold(layout.base) }).collect()
}

/// A ramp with heights above the ground floor at `base`, with absolute heights.
fn lifted(ramp: Ramp, base: f32) -> Ramp {
    Ramp { start_height: ramp.start_height + base, end_height: ramp.end_height + base, ..ramp }
}

/// What builds a mall's inside (its location) when it is loaded: the plan, and the footprint it
/// is laid out on.
struct MallInside {
    plan: &'static Plan,
    polygons: Vec<Vec<Vec2>>,
}

impl LocationBuilder for MallInside {
    fn build(&self) -> (Chunks, Interior) {
        let layout = Layout::new(self.plan, self.polygons.clone());
        let mut chunks = Chunks::new(Keep::All);
        let interior = build_inside(&mut chunks, &layout);
        (chunks, interior)
    }
}

/// Builds the mall's inside: the shell seen from inside, the rooms, their fittings and the decor,
/// lit by the mall's lamps; and its interior.
fn build_inside(chunks: &mut Chunks, layout: &Layout) -> Interior {
    let mut inside = MeshBuilder::new();
    let mut inside_glow = MeshBuilder::new();
    let mut collisions = Collisions::default();
    shell::build_inside(layout, &mut inside, &mut collisions);
    rooms::build(layout, &mut inside, &mut inside_glow, &mut collisions);
    fittings::build(layout, &mut inside, &mut inside_glow, &mut collisions);
    decor::build(layout, &mut inside, &mut inside_glow, &mut collisions);
    inside.mark_indoor(0);
    inside_glow.mark_indoor(0);
    let centre = layout.grid.frame.centre;
    chunks.lifted(centre, layout.base).append(&inside);
    chunks.occluded_glow_lifted(centre, layout.base).append(&inside_glow);
    interior(layout, collisions)
}

/// The mall's interior for the world: its storeys, roofs, ramps and walls in absolute heights.
fn interior(layout: &Layout, collisions: Collisions) -> Interior {
    let base = layout.base;
    let grid = layout.grid;
    let cells = || (0..grid.rows).flat_map(move |row| (0..grid.columns).map(move |column| (column, row)));
    let storeys = (0..2)
        .map(|storey| {
            let cell = |column: usize, row: usize| layout.cell(storey, column as i64, row as i64);
            let has_floor = cells().map(|(column, row)| if storey == 0 { cell(column, row) != Cell::Outside } else { cell(column, row).has_floor() || cell(column, row) == Cell::Closed }).collect();
            let ceiling = cells()
                .map(|(column, row)| {
                    let open = if storey == 0 { layout.cell(1, column as i64, row as i64) == Cell::Void } else { layout.skylight(column, row) || !matches!(cell(column, row), Cell::Public { .. } | Cell::Unit(_) | Cell::Closed) };
                    if open { f32::NAN } else { base + ceiling_of(storey) }
                })
                .collect();
            Storey { floor: base + floor_of(storey), has_floor, ceiling }
        })
        .collect();
    let roof = cells().map(|(column, row)| base + layout.roof_height(column, row)).collect();
    let ramps = collisions.ramps.into_iter().map(|ramp| lifted(ramp, base)).collect();
    let barriers = collisions.barriers.into_iter().map(|barrier| Barrier { bottom: barrier.bottom + base, top: barrier.top + base, ..barrier }).collect();
    Interior::new(layout.polygons.clone(), grid, storeys, roof, ramps, barriers)
}
