//! Locations: places drawn and walked in apart from the world, reached through doors (the insides
//! of the shopping malls and of the Żabka stores). The world holds only a building's outside, with
//! its doors closed; inside a location only the location is drawn and walked in, in coordinates of
//! its own, so an inside need not fit the building it is entered from. A location is built (its meshes and the
//! interior walked in) on a thread of its own when the player comes near one of its doors, and
//! freed again when they have gone.
//!
//! - `door`: the doors, and going through one

mod door;

pub use door::{Door, Passage, Threshold};

use super::chunks::Chunks;
use super::indoor::Interior;
use super::streaming::{LightGroup, LoadedMeshes};
use crate::geometry;
use crate::render::{ChangedArea, MeshGroup, Renderer};
use macroquad::math::Vec2;
use std::collections::HashMap;
use std::sync::mpsc::{channel, Receiver};
use std::sync::{Arc, Mutex};

/// A location starts loading when the player comes this near one of its doors, m, and is freed
/// when they are further than this from all of them (and not inside), m.
const LOAD_DISTANCE: f32 = 80.0;
const FREE_DISTANCE: f32 = 160.0;

/// What builds a location when it is loaded (on a thread of its own).
pub trait LocationBuilder: Send + Sync {
    /// The location's meshes (all of its chunks kept) and the interior walked in.
    fn build(&self) -> (Chunks, Interior);
}

/// A place reached through doors.
pub struct Location {
    pub name: String,
    /// the message shown on the way in, if any
    pub greeting: Option<String>,
    /// the outline of the building it is the inside of, in the world: one or more polygons
    pub footprint: Vec<Vec<Vec2>>,
    pub doors: Vec<Door>,
    pub builder: Arc<dyn LocationBuilder>,
}

impl Location {
    /// The distance from `point` in the world to the nearest of the doors.
    fn distance(&self, point: Vec2) -> f32 {
        self.doors.iter().map(|door| door.distance(point)).fold(f32::INFINITY, f32::min)
    }

    /// Is `point` in the world inside the building's outline?
    fn covers(&self, point: Vec2) -> bool {
        self.footprint.iter().any(|polygon| geometry::point_in_polygon(point, polygon))
    }

    /// The door nearest to `point` in the world.
    pub fn nearest_door(&self, point: Vec2) -> usize {
        (0..self.doors.len()).min_by(|&index_a, &index_b| self.doors[index_a].distance(point).total_cmp(&self.doors[index_b].distance(point))).unwrap_or(0)
    }
}

/// A location's meshes on the GPU, and its interior.
pub struct LoadedLocation {
    meshes: LoadedMeshes,
    pub interior: Interior,
}

impl LoadedLocation {
    pub fn opaque(&self) -> &MeshGroup {
        &self.meshes.opaque
    }

    pub fn glow(&self) -> &MeshGroup {
        &self.meshes.glow
    }

    /// Additive lights that nearer geometry hides (see `Chunks::occluded_glow_lifted`).
    pub fn occluded_glow(&self) -> &MeshGroup {
        &self.meshes.occluded_glow
    }

    pub fn lights(&self) -> &[LightGroup] {
        &self.meshes.lights
    }

    /// The area its meshes cover (in its own coordinates; see `ChangedArea`).
    fn area(&self) -> ChangedArea {
        let corners = self.meshes.opaque.meshes.iter().flat_map(|mesh| [Vec2::new(mesh.min.x, mesh.min.z), Vec2::new(mesh.max.x, mesh.max.z)]);
        corners.fold((Vec2::splat(f32::INFINITY), Vec2::splat(f32::NEG_INFINITY)), |(low, high), corner| (low.min(corner), high.max(corner)))
    }
}

/// A location built, its meshes still on the CPU.
type BuiltLocation = (Chunks, Interior);

/// The locations, those loaded and those being built.
#[derive(Default)]
pub struct Locations {
    pub list: Vec<Location>,
    loaded: HashMap<usize, LoadedLocation>,
    /// the locations being built (in a mutex only so that the world can be shared with threads
    /// that read it)
    building: Mutex<HashMap<usize, Receiver<BuiltLocation>>>,
    /// the areas of the locations loaded or freed since `take_changes`
    changes: Vec<ChangedArea>,
}

impl Locations {
    pub fn new(list: Vec<Location>) -> Locations {
        Locations { list, ..Locations::default() }
    }

    /// Starts building the locations with a door near `point` in the world, uploads those built
    /// and frees those left far behind, but location `inside` (the one the player is in).
    pub fn update(&mut self, renderer: &Renderer, point: Vec2, inside: Option<usize>) {
        for index in 0..self.list.len() {
            let distance = self.list[index].distance(point);
            let wanted = inside == Some(index) || distance < LOAD_DISTANCE;
            if wanted {
                self.start_building(index);
            } else if distance > FREE_DISTANCE
                && let Some(location) = self.loaded.remove(&index)
            {
                self.changes.push(location.area());
                location.meshes.free(renderer);
            }
        }
        let arrived: Vec<(usize, BuiltLocation)> = {
            let building = self.building.get_mut().expect("the location builders panicked");
            let ready: Vec<(usize, BuiltLocation)> = building.iter().filter_map(|(index, results)| results.try_recv().ok().map(|built| (*index, built))).collect();
            for (index, _) in &ready {
                building.remove(index);
            }
            ready
        };
        for (index, built) in arrived {
            self.upload(renderer, index, built);
        }
    }

    /// Location `index`, loaded now (waiting until it is built).
    pub fn load(&mut self, renderer: &Renderer, index: usize) -> &LoadedLocation {
        if !self.loaded.contains_key(&index) {
            self.start_building(index);
            let results = self.building.get_mut().expect("the location builders panicked").remove(&index);
            let built = results.and_then(|results| results.recv().ok()).unwrap_or_else(|| self.list[index].builder.build());
            self.upload(renderer, index, built);
        }
        &self.loaded[&index]
    }

    /// Location `index`, if it is loaded.
    pub fn loaded(&self, index: usize) -> Option<&LoadedLocation> {
        self.loaded.get(&index)
    }

    /// The location whose building's outline `point` in the world lies in.
    pub fn at(&self, point: Vec2) -> Option<usize> {
        self.list.iter().position(|location| location.covers(point))
    }

    /// The areas (in the coordinates of the locations) of the locations loaded or freed since the
    /// last call (the lights' shadow maps there are out of date).
    pub fn take_changes(&mut self) -> Vec<ChangedArea> {
        std::mem::take(&mut self.changes)
    }

    /// Builds location `index` on a thread of its own, unless it is loaded or being built.
    fn start_building(&mut self, index: usize) {
        let building = self.building.get_mut().expect("the location builders panicked");
        if self.loaded.contains_key(&index) || building.contains_key(&index) {
            return;
        }
        let (sender, results) = channel();
        let builder = self.list[index].builder.clone();
        let started = std::thread::Builder::new().name(format!("location {index}")).spawn(move || {
            // (the world may be gone already)
            let _ = sender.send(builder.build());
        });
        if started.is_ok() {
            building.insert(index, results);
        }
    }

    fn upload(&mut self, renderer: &Renderer, index: usize, (chunks, interior): BuiltLocation) {
        let location = LoadedLocation { meshes: LoadedMeshes::upload(renderer, &chunks), interior };
        self.changes.push(location.area());
        self.loaded.insert(index, location);
        // the CPU copies are no longer needed
        crate::parallel::drop_later(chunks);
    }
}
