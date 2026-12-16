//! A small hand-made railway for tests: a single-track line 4 km long from west to east, with a
//! passing loop at the middle station and a road crossing it on the level.
//!
//! ```text
//!   Alfa (halt)            Beta (station)                 Gamma (halt)
//!   x 300                  x 2100                         x 3700
//!                     /=====loop (y -4.5)=====\
//! 0 ---- 500 ---- 1000 ---- 1700 ---- 2100 ---- 2500 ---- 3000 ---- 4000  main (y 0)
//!                                                          | road
//! ```

use super::{Railway, ServiceSpec, Terminus};
use crate::geometry::Grid;
use crate::osm::{MapData, PointFeature, Way};
use crate::vehicle::train::Consist;
use crate::world::areas::Site;
use crate::world::elevation;
use crate::world::roads::Roads;
use macroquad::math::Vec2;

/// The x of the loop's switches and of the level crossing, m; the loop runs this far north of the
/// main track.
pub const LOOP_WEST: f32 = 1700.0;
pub const LOOP_EAST: f32 = 2500.0;
pub const LOOP_OFFSET: f32 = 4.5;
pub const CROSSING_X: f32 = 3000.0;

/// Trains of two EMU cars from Alfa through Beta to Gamma and back.
pub fn shuttle(trains: usize) -> ServiceSpec {
    ServiceSpec {
        operator: "Test",
        line: "1",
        from: Terminus::Station("Alfa"),
        via: &["Beta"],
        to: Terminus::Station("Gamma"),
        consist: Consist::Electric(2),
        stops: None,
        trains,
    }
}

/// The test line, with these services.
pub fn line_with_loop(services: Vec<ServiceSpec>) -> Railway {
    let tags = |pairs: &[(&str, &str)]| pairs.iter().map(|(key, value)| (key.to_string(), value.to_string())).collect();
    let way = |nodes: &[u64], points: &[(f32, f32)], pairs: &[(&str, &str)]| Way { nodes: nodes.to_vec(), points: points.iter().map(|&point| Vec2::from(point)).collect(), tags: tags(pairs) };
    let station = |name: &str, kind: &str, x: f32| PointFeature { position: Vec2::new(x, 15.0), tags: tags(&[("railway", kind), ("name", name)]) };
    let data = MapData {
        ways: vec![
            way(
                &[1, 2, 3, 4, 5, 6, 7, 8],
                &[(0.0, 0.0), (500.0, 0.0), (1000.0, 0.0), (LOOP_WEST, 0.0), (2100.0, 0.0), (LOOP_EAST, 0.0), (CROSSING_X, 0.0), (4000.0, 0.0)],
                &[("railway", "rail"), ("usage", "main"), ("maxspeed", "100")],
            ),
            way(
                &[4, 20, 21, 22, 6],
                &[(LOOP_WEST, 0.0), (LOOP_WEST + 60.0, -LOOP_OFFSET), (2100.0, -LOOP_OFFSET), (LOOP_EAST - 60.0, -LOOP_OFFSET), (LOOP_EAST, 0.0)],
                &[("railway", "rail"), ("service", "siding")],
            ),
            way(&[30, 7, 31], &[(CROSSING_X, -60.0), (CROSSING_X, 0.0), (CROSSING_X, 60.0)], &[("highway", "residential")]),
        ],
        areas: Vec::new(),
        points: vec![station("Alfa", "halt", 300.0), station("Beta", "station", 2100.0), station("Gamma", "halt", 3700.0)],
        borders: Vec::new(),
    };
    let elevation = elevation::solve(&data);
    let grid = Grid::new(50.0);
    let site = Site::new(&data, Roads { segments: &[], grid: &grid });
    Railway::build_with(&data, &elevation, &site, Box::leak(services.into_boxed_slice()))
}
