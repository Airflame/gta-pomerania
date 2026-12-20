//! Loading the world a region at a time around the camera. The map is too large to hold all of
//! its meshes at once, so a worker thread builds the regions the camera comes near, nearest
//! first, and the main thread uploads them and frees those left far behind. What is not loaded
//! shows as the coarse ground, which is built for the whole map at startup.
//!
//! - `source`: what the regions are built from, and building one
//! - `lights`: a region's lights, grouped by chunk

mod lights;
mod source;

pub use lights::LightGroup;
pub(super) use source::RegionSource;

use super::chunks::{region_at, region_bounds, Chunks, RegionKey, REGION_SIZE};
use super::skyline::{Skyline, SkylinePatch};
use crate::render::{ChangedArea, GpuMesh, MeshBuilder, MeshGroup, Renderer};
use macroquad::math::Vec2;
use std::collections::{HashMap, VecDeque};
use std::sync::mpsc::{channel, Receiver};
use std::sync::{Arc, Condvar, Mutex};

/// A region is loaded when it comes within the fog's end plus this, m (what stands at its edge
/// may reach a little into the next one)...
const LOAD_MARGIN: f32 = 300.0;
/// ...and freed again when it is further than that plus this, m (so that driving to and fro
/// along a region's edge does not load and free it over and over).
const UNLOAD_MARGIN: f32 = REGION_SIZE;
/// The regions within this distance of the camera must be loaded before a frame is drawn: the
/// game waits for them (at the start, after a teleport, or when the worker falls behind), m.
const REQUIRED_DISTANCE: f32 = 400.0;
/// At most this many vertices are uploaded per frame (to keep frames smooth), unless the game
/// waits for the regions anyway.
const UPLOAD_VERTICES_PER_FRAME: usize = 1_500_000;

/// The meshes of a region's chunks (or a location's) on the GPU, and their lights.
pub struct LoadedMeshes {
    pub opaque: MeshGroup,
    pub glow: MeshGroup,
    pub occluded_glow: MeshGroup,
    pub water: MeshGroup,
    /// the lamps that light the scene near the camera
    pub lights: Vec<LightGroup>,
}

impl LoadedMeshes {
    /// Uploads the meshes of `chunks`.
    pub(in crate::world) fn upload(renderer: &Renderer, chunks: &Chunks) -> LoadedMeshes {
        let upload_all = |meshes: &HashMap<_, MeshBuilder>| MeshGroup::new(meshes.values().filter_map(|mesh| renderer.upload(mesh)).collect());
        LoadedMeshes {
            opaque: upload_all(&chunks.opaque),
            glow: upload_all(&chunks.glow),
            occluded_glow: upload_all(&chunks.occluded_glow),
            water: upload_all(&chunks.water),
            lights: lights::light_groups(chunks),
        }
    }

    /// Frees the meshes on the GPU.
    pub(in crate::world) fn free(self, renderer: &Renderer) {
        for group in [self.opaque, self.glow, self.occluded_glow, self.water] {
            free_group(renderer, group);
        }
    }
}

fn free_group(renderer: &Renderer, group: MeshGroup) {
    for mesh in group.meshes {
        renderer.free(mesh);
    }
}

/// A region's meshes on the GPU.
struct LoadedRegion {
    meshes: LoadedMeshes,
    /// the full grid of the terrain (empty off the grid, where the coarse ground stays)
    ground: MeshGroup,
}

/// What stands in a region may reach this far past its edge (a builder puts an object into the
/// chunk of a point near the feature it comes from), m.
const CHANGE_MARGIN: f32 = 50.0;

/// The area a region's meshes cover (see `ChangedArea`).
fn region_area(key: RegionKey) -> ChangedArea {
    let (low, high) = region_bounds(key);
    (low - CHANGE_MARGIN, high + CHANGE_MARGIN)
}

/// A region built by the worker, its meshes still on the CPU.
pub(super) struct BuiltRegion {
    key: RegionKey,
    chunks: Chunks,
    ground: Vec<MeshBuilder>,
    skyline: SkylinePatch,
}

impl BuiltRegion {
    fn vertex_count(&self) -> usize {
        let chunks = &self.chunks;
        let chunk_meshes = chunks.opaque.values().chain(chunks.glow.values()).chain(chunks.occluded_glow.values()).chain(chunks.water.values());
        chunk_meshes.chain(&self.ground).map(|mesh| mesh.vertices.len()).sum()
    }
}

/// The work for the worker: the regions wanted, nearest first, and the one it is building.
#[derive(Default)]
struct Requests {
    wanted: VecDeque<RegionKey>,
    building: Option<RegionKey>,
    /// the world is gone: the worker stops
    closed: bool,
}

#[derive(Default)]
struct Queue {
    requests: Mutex<Requests>,
    changed: Condvar,
}

/// The regions loaded around the camera, the coarse ground everywhere, and the worker that
/// builds the regions.
pub struct Streaming {
    loaded: HashMap<RegionKey, LoadedRegion>,
    /// the coarse ground of each region (drawn where the region's full grid is not loaded)
    coarse: Vec<(RegionKey, MeshGroup)>,
    /// which of `coarse` are drawn: those in sight whose full grid is not loaded
    coarse_shown: Vec<usize>,
    queue: Arc<Queue>,
    /// None without a worker (a world for tests); in a mutex only so that the world can be
    /// shared with threads that read it
    results: Option<Mutex<Receiver<BuiltRegion>>>,
    /// regions built, waiting to be uploaded
    arrived: VecDeque<BuiltRegion>,
    /// the areas of the regions loaded or freed since `take_changes`
    changes: Vec<ChangedArea>,
}

/// The distance from `point` to region `key` (0 inside it).
fn distance_to(key: RegionKey, point: Vec2) -> f32 {
    let (low, high) = region_bounds(key);
    (low - point).max(point - high).max(Vec2::ZERO).length()
}

impl Streaming {
    /// Starts the worker building regions from `source`; `coarse` is the coarse ground per region.
    pub(super) fn start(source: RegionSource, coarse: Vec<(RegionKey, GpuMesh)>) -> Streaming {
        let queue = Arc::new(Queue::default());
        let (sender, results) = channel();
        let worker_queue = queue.clone();
        std::thread::Builder::new()
            .name("regions".to_string())
            .spawn(move || {
                let next = || {
                    let mut requests = worker_queue.requests.lock().expect("the main thread panicked");
                    loop {
                        if requests.closed {
                            return None;
                        }
                        if let Some(key) = requests.wanted.pop_front() {
                            requests.building = Some(key);
                            return Some(key);
                        }
                        requests = worker_queue.changed.wait(requests).expect("the main thread panicked");
                    }
                };
                // handed over and marked done in one step, so that the main thread never sees
                // the region neither building nor arrived
                let done = |region: BuiltRegion| {
                    let mut requests = worker_queue.requests.lock().expect("the main thread panicked");
                    requests.building = None;
                    // (the world may be gone already)
                    let _ = sender.send(region);
                };
                source.serve(next, done);
            })
            .expect("start the worker that builds the regions");
        let coarse = coarse.into_iter().map(|(key, mesh)| (key, MeshGroup::new(vec![mesh]))).collect();
        Streaming { loaded: HashMap::new(), coarse, coarse_shown: Vec::new(), queue, results: Some(Mutex::new(results)), arrived: VecDeque::new(), changes: Vec::new() }
    }

    /// No regions and no worker (a world for tests).
    #[cfg(test)]
    pub(super) fn idle() -> Streaming {
        Streaming { loaded: HashMap::new(), coarse: Vec::new(), coarse_shown: Vec::new(), queue: Arc::default(), results: None, arrived: VecDeque::new(), changes: Vec::new() }
    }

    /// Loads the regions within `radius` of `camera` (plus `LOAD_MARGIN`) and frees those far
    /// beyond, adding the skylines of new regions to `skyline`. Waits until the regions near the
    /// camera are loaded, or with `complete` all of them (for screenshots).
    pub(super) fn update(&mut self, renderer: &Renderer, skyline: &mut Skyline, camera: Vec2, radius: f32, complete: bool) {
        let Some(mut results_lock) = self.results.take() else { return };
        let results = results_lock.get_mut().expect("the receiver is used on the main thread only");
        let load_distance = radius + LOAD_MARGIN;
        let unload_distance = load_distance + UNLOAD_MARGIN;

        // free the regions left far behind
        let far: Vec<RegionKey> = self.loaded.keys().filter(|key| distance_to(**key, camera) > unload_distance).copied().collect();
        for key in far {
            if let Some(region) = self.loaded.remove(&key) {
                self.changes.push(region_area(key));
                region.meshes.free(renderer);
                free_group(renderer, region.ground);
            }
        }

        // the regions wanted, nearest first
        let reach = (load_distance / REGION_SIZE).ceil() as i32 + 1;
        let centre = region_at(camera);
        let mut wanted: Vec<(f32, RegionKey)> = (-reach..=reach)
            .flat_map(|row| (-reach..=reach).map(move |column| (centre.0 + column, centre.1 + row)))
            .map(|key| (distance_to(key, camera), key))
            .filter(|(distance, _)| *distance <= load_distance)
            .collect();
        wanted.sort_by(|(distance_a, key_a), (distance_b, key_b)| distance_a.total_cmp(distance_b).then(key_a.cmp(key_b)));
        let required_distance = if complete { load_distance } else { REQUIRED_DISTANCE };
        let required: Vec<RegionKey> = wanted.iter().filter(|(distance, _)| *distance <= required_distance).map(|(_, key)| *key).collect();

        {
            let mut requests = self.queue.requests.lock().expect("the worker panicked");
            self.arrived.extend(results.try_iter());
            let building = requests.building;
            let arrived = &self.arrived;
            let loaded = &self.loaded;
            requests.wanted = wanted
                .iter()
                .map(|(_, key)| *key)
                .filter(|key| Some(*key) != building && !loaded.contains_key(key) && !arrived.iter().any(|region| region.key == *key))
                .collect();
        }
        self.queue.changed.notify_one();

        // upload what has arrived (nearest first), all of it while waiting for required regions
        let mut budget = UPLOAD_VERTICES_PER_FRAME;
        loop {
            let missing = required.iter().any(|key| !self.loaded.contains_key(key));
            if self.arrived.is_empty() {
                if !missing {
                    break;
                }
                match results.recv() {
                    Ok(region) => self.arrived.push_back(region),
                    Err(_) => break,
                }
                continue;
            }
            if !missing && budget == 0 {
                break;
            }
            let nearest = (0..self.arrived.len()).min_by(|&index_a, &index_b| distance_to(self.arrived[index_a].key, camera).total_cmp(&distance_to(self.arrived[index_b].key, camera)));
            let Some(region) = nearest.and_then(|index| self.arrived.remove(index)) else { break };
            budget = budget.saturating_sub(region.vertex_count());
            self.upload(renderer, skyline, region, camera, unload_distance);
        }
        self.results = Some(results_lock);

        let loaded = &self.loaded;
        let shown = |(key, _): &(RegionKey, MeshGroup)| distance_to(*key, camera) <= load_distance && loaded.get(key).is_none_or(|region| region.ground.meshes.is_empty());
        self.coarse_shown.clear();
        self.coarse_shown.extend((0..self.coarse.len()).filter(|index| shown(&self.coarse[*index])));
    }

    /// Uploads a region built by the worker (unless the camera has left it far behind already).
    fn upload(&mut self, renderer: &Renderer, skyline: &mut Skyline, region: BuiltRegion, camera: Vec2, unload_distance: f32) {
        // the skyline holds every region built, loaded or not
        skyline.add(&region.skyline);
        if distance_to(region.key, camera) > unload_distance || self.loaded.contains_key(&region.key) {
            crate::parallel::drop_later(region.chunks);
            return;
        }
        let meshes = LoadedMeshes::upload(renderer, &region.chunks);
        let loaded = LoadedRegion { meshes, ground: MeshGroup::new(region.ground.iter().filter_map(|mesh| renderer.upload(mesh)).collect()) };
        self.loaded.insert(region.key, loaded);
        self.changes.push(region_area(region.key));
        // the CPU copies are no longer needed
        crate::parallel::drop_later((region.chunks, region.ground));
    }

    /// The areas of the regions loaded or freed since the last call (the lights' shadow maps there
    /// are out of date).
    pub fn take_changes(&mut self) -> Vec<ChangedArea> {
        std::mem::take(&mut self.changes)
    }

    /// The ground: the full grid of the loaded regions, the coarse ground elsewhere.
    pub fn ground(&self) -> impl Iterator<Item = &MeshGroup> {
        let detailed = self.loaded.values().map(|region| &region.ground);
        detailed.chain(self.coarse_shown.iter().map(|index| &self.coarse[*index].1))
    }

    /// The lights of the loaded regions within `radius` of `point` (and some a little further),
    /// in groups.
    pub fn lights_near(&self, point: Vec2, radius: f32) -> impl Iterator<Item = &LightGroup> {
        self.loaded.iter().filter(move |(key, _)| distance_to(**key, point) <= radius).flat_map(|(_, region)| &region.meshes.lights)
    }

    /// The opaque chunks of the loaded regions.
    pub fn opaque(&self) -> impl Iterator<Item = &MeshGroup> {
        self.loaded.values().map(|region| &region.meshes.opaque)
    }

    /// The opaque chunks of the loaded regions within `radius` of `point` (in plan, m).
    pub fn opaque_near(&self, point: Vec2, radius: f32) -> impl Iterator<Item = &MeshGroup> {
        self.loaded.iter().filter(move |(key, _)| distance_to(**key, point) <= radius).map(|(_, region)| &region.meshes.opaque)
    }

    /// Lakes, ponds and rivers, drawn in the water pass.
    pub fn water(&self) -> impl Iterator<Item = &MeshGroup> {
        self.loaded.values().map(|region| &region.meshes.water)
    }

    /// Additive light geometry (lamp pools, halos), drawn after the opaque chunks.
    pub fn glow(&self) -> impl Iterator<Item = &MeshGroup> {
        self.loaded.values().map(|region| &region.meshes.glow)
    }

    /// Additive lights that nearer geometry hides (the malls' signs and canopies), drawn with them.
    pub fn occluded_glow(&self) -> impl Iterator<Item = &MeshGroup> {
        self.loaded.values().map(|region| &region.meshes.occluded_glow)
    }
}

impl Drop for Streaming {
    fn drop(&mut self) {
        if let Ok(mut requests) = self.queue.requests.lock() {
            requests.closed = true;
        }
        self.queue.changed.notify_all();
    }
}
