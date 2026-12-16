//! The railway's scenery: the platforms of the stations and halts and the ways up onto them, the
//! station buildings put up where none is mapped, and the level crossings' posts. Built in the
//! global pass (the buildings' walls) and in each region (the meshes), from
//! `world::railway::RailwayScenery`.
//!
//! - `platforms`: slabs, safety lines, lamps, shelters and name boards
//! - `ramps`: the walkways down from platforms: ramps, stairs and stairwells
//! - `underpass`: the walls of the passages under platforms
//! - `building`: the made-up station buildings
//! - `crossings`: the posts, signs and barrier machines of level crossings

mod building;
mod crossings;
mod platforms;
mod ramps;
mod underpass;

pub use crossings::{posts as crossing_posts, CrossingPost, ARM_PIVOT_HEIGHT, LIGHT_HEIGHT, LIGHT_SPREAD};

use crate::geometry;
use crate::world::railway::RailwayScenery;
use crate::world::Chunks;
use macroquad::math::Vec2;

/// The colours of platforms and station buildings on the 2D map.
const MAP_PLATFORM_COLOR: [u8; 3] = [92, 90, 112];
const MAP_BUILDING_COLOR: [u8; 3] = [120, 60, 80];

/// Builds the platforms, station buildings and level crossings, and adds the buildings' walls.
/// Returns the number of pieces built.
pub fn build(chunks: &mut Chunks, scenery: &RailwayScenery, walls: &mut Vec<(Vec2, Vec2)>) -> usize {
    let mut count = 0;
    if chunks.keeps_meshes() {
        for platform in &scenery.platforms {
            count += platforms::build(chunks, platform, &scenery.stations);
        }
        for ramp in &scenery.ramps {
            count += ramps::build(chunks, ramp);
        }
        for wall in &scenery.passage_walls {
            count += underpass::build(chunks, wall, &scenery.platforms);
        }
        for crossing in &scenery.crossings {
            count += crossings::build(chunks, crossing);
        }
    }
    for station_building in &scenery.buildings {
        building::build(chunks, station_building, &scenery.stations[station_building.station as usize], walls);
        count += 1;
    }
    count
}

/// The platforms, their ramps and the station buildings on the 2D map.
pub fn map_triangles(scenery: &RailwayScenery) -> Vec<([Vec2; 3], [u8; 3])> {
    let platforms = scenery.platforms.iter().flat_map(|platform| geometry::triangulate(&platform.outline, &platform.holes).into_iter().map(|triangle| (triangle, MAP_PLATFORM_COLOR)));
    let ramps = scenery.ramps.iter().flat_map(|ramp| {
        let [top_left, top_right, foot_right, foot_left] = ramp.corners();
        [([top_left, top_right, foot_right], MAP_PLATFORM_COLOR), ([top_left, foot_right, foot_left], MAP_PLATFORM_COLOR)]
    });
    let buildings = scenery.buildings.iter().flat_map(|building| {
        let across = Vec2::new(-building.axis.y, building.axis.x);
        let corner = |along: f32, side: f32| {
            building.centre + building.axis * (along * crate::world::railway::STATION_BUILDING_HALF_LENGTH) + across * (side * crate::world::railway::STATION_BUILDING_HALF_WIDTH)
        };
        let (first, second, third, fourth) = (corner(-1.0, -1.0), corner(1.0, -1.0), corner(1.0, 1.0), corner(-1.0, 1.0));
        [([first, second, third], MAP_BUILDING_COLOR), ([first, third, fourth], MAP_BUILDING_COLOR)]
    });
    platforms.chain(ramps).chain(buildings).collect()
}
