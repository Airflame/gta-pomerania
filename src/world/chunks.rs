//! The world's meshes, collected per square chunk of the map (each chunk is drawn, or culled,
//! as one mesh), and the regions the chunks are grouped in: the world is built and loaded a
//! region at a time (see `streaming`).

use crate::parallel;
use crate::render::{Light, MeshBuilder, Placement};
use crate::terrain::height;
use macroquad::math::Vec2;
use std::collections::HashMap;

/// Side of a chunk, m.
pub(super) const CHUNK_SIZE: f32 = 256.0;
/// A region is this many chunks across. Its side (1280 m) is also a whole number of terrain
/// cells (20 m), of the detailed ground's patches (320 m) and of the coarse ground's blocks
/// (1280 m), so that all of them start and end on its edges.
const CHUNKS_PER_REGION: i32 = 5;
/// Side of a region, m.
pub const REGION_SIZE: f32 = CHUNK_SIZE * CHUNKS_PER_REGION as f32;

/// Chunk column and row.
pub(super) type ChunkKey = (i32, i32);
/// Region column and row (region (0, 0) starts at the world's origin).
pub type RegionKey = (i32, i32);

/// The region a point is in.
pub fn region_at(point: Vec2) -> RegionKey {
    ((point.x / REGION_SIZE).floor() as i32, (point.y / REGION_SIZE).floor() as i32)
}

/// The north-west and south-east corners of a region.
pub fn region_bounds(key: RegionKey) -> (Vec2, Vec2) {
    let low = Vec2::new(key.0 as f32, key.1 as f32) * REGION_SIZE;
    (low, low + Vec2::splat(REGION_SIZE))
}

fn region_of_chunk(key: ChunkKey) -> RegionKey {
    (key.0.div_euclid(CHUNKS_PER_REGION), key.1.div_euclid(CHUNKS_PER_REGION))
}

/// Which chunks a build keeps: all of them, those of one region (a region loaded as the player
/// comes near), or none (the global pass at startup, which wants only what the builders add
/// besides meshes: walls, map, interiors, ...).
#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub enum Keep {
    #[default]
    All,
    Region(RegionKey),
    Nothing,
}

impl Keep {
    fn covers(self, key: ChunkKey) -> bool {
        match self {
            Keep::All => true,
            Keep::Region(region) => region_of_chunk(key) == region,
            Keep::Nothing => false,
        }
    }
}

/// Mesh builders per world chunk, for opaque geometry, for the additive glow pass (lights
/// drawn over everything, and lights indoors that walls hide) and for the water pass (lakes and
/// rivers, blended over their beds). The meshes carry the lights that light the scene near the
/// camera (see `render::lights`). Only the chunks `keep` covers are kept: the others are built
/// into a scratch mesh that is thrown away.
#[derive(Default)]
pub struct Chunks {
    pub(super) opaque: HashMap<ChunkKey, MeshBuilder>,
    pub(super) glow: HashMap<ChunkKey, MeshBuilder>,
    pub(super) occluded_glow: HashMap<ChunkKey, MeshBuilder>,
    pub(super) water: HashMap<ChunkKey, MeshBuilder>,
    keep: Keep,
    /// where the chunks not kept are built
    scratch: MeshBuilder,
}

/// The four kinds of chunk mesh.
#[derive(Clone, Copy)]
enum Layer {
    Opaque,
    Glow,
    OccludedGlow,
    Water,
}

impl Chunks {
    /// The scratch mesh is emptied when it is handed out with more vertices than this (not every
    /// time: a builder may hold on to a vertex index between two calls for the same object).
    const SCRATCH_VERTICES: usize = 1 << 16;

    pub fn new(keep: Keep) -> Chunks {
        Chunks { keep, ..Chunks::default() }
    }

    pub(super) fn key(point: Vec2) -> ChunkKey {
        ((point.x / CHUNK_SIZE).floor() as i32, (point.y / CHUNK_SIZE).floor() as i32)
    }

    /// Are meshes of any chunk kept? (Without, a build can skip what adds nothing but meshes.)
    pub fn keeps_meshes(&self) -> bool {
        self.keep != Keep::Nothing
    }

    /// Is the chunk of `point` kept?
    pub fn keeps(&self, point: Vec2) -> bool {
        self.keep.covers(Self::key(point))
    }

    /// The box the kept chunks cover, if they are not all or nothing.
    pub fn window(&self) -> Option<(Vec2, Vec2)> {
        match self.keep {
            Keep::Region(region) => Some(region_bounds(region)),
            Keep::All | Keep::Nothing => None,
        }
    }

    /// Do the kept chunks reach into the box `low`..`high`?
    pub fn keeps_any(&self, low: Vec2, high: Vec2) -> bool {
        match self.keep {
            Keep::All => true,
            Keep::Region(region) => {
                let (region_low, region_high) = region_bounds(region);
                low.cmple(region_high).all() && high.cmpge(region_low).all()
            }
            Keep::Nothing => false,
        }
    }

    /// Joins chunks built separately, each chunk's meshes in the order of `parts` (on all cores),
    /// keeping what `keep` covers. Also returns the pieces, to be freed later (see
    /// `parallel::drop_later`).
    pub(super) fn concat(parts: Vec<Chunks>, keep: Keep) -> (Chunks, Vec<MeshBuilder>) {
        let mut pieces = Vec::new();
        let mut join = |parts: Vec<HashMap<ChunkKey, MeshBuilder>>| {
            let mut by_key: HashMap<ChunkKey, Vec<MeshBuilder>> = HashMap::new();
            for part in parts {
                for (key, mesh) in part {
                    by_key.entry(key).or_default().push(mesh);
                }
            }
            let groups: Vec<_> = by_key.into_iter().collect();
            let joined = parallel::map(&groups, |(_, meshes)| {
                let vertex_count = meshes.iter().map(|mesh| mesh.vertices.len()).sum();
                let index_count = meshes.iter().map(|mesh| mesh.indices.len()).sum();
                let mut joined = MeshBuilder::with_capacity(vertex_count, index_count);
                meshes.iter().for_each(|mesh| joined.extend(mesh));
                joined
            });
            let keys = groups.iter().map(|(key, _)| *key).collect::<Vec<_>>();
            pieces.extend(groups.into_iter().flat_map(|(_, meshes)| meshes));
            keys.into_iter().zip(joined).collect::<HashMap<_, _>>()
        };
        let (mut opaque, mut glow, mut occluded_glow, mut water) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
        for chunks in parts {
            opaque.push(chunks.opaque);
            glow.push(chunks.glow);
            occluded_glow.push(chunks.occluded_glow);
            water.push(chunks.water);
        }
        let joined = Chunks { opaque: join(opaque), glow: join(glow), occluded_glow: join(occluded_glow), water: join(water), keep, scratch: MeshBuilder::new() };
        (joined, pieces)
    }

    /// The mesh of `layer` for the chunk of `point`, its vertices placed by `placement`.
    fn mesh(&mut self, layer: Layer, point: Vec2, placement: Placement) -> &mut MeshBuilder {
        let key = Self::key(point);
        let mesh = if self.keep.covers(key) {
            let meshes = match layer {
                Layer::Opaque => &mut self.opaque,
                Layer::Glow => &mut self.glow,
                Layer::OccludedGlow => &mut self.occluded_glow,
                Layer::Water => &mut self.water,
            };
            meshes.entry(key).or_default()
        } else {
            if self.scratch.vertices.len() > Self::SCRATCH_VERTICES {
                self.scratch.clear();
            }
            &mut self.scratch
        };
        mesh.placement = placement;
        mesh
    }

    fn opaque_mesh(&mut self, point: Vec2, placement: Placement) -> &mut MeshBuilder {
        self.mesh(Layer::Opaque, point, placement)
    }

    fn glow_mesh(&mut self, point: Vec2, placement: Placement) -> &mut MeshBuilder {
        self.mesh(Layer::Glow, point, placement)
    }

    /// Mesh for an object standing on the ground at `point` (heights relative to the ground).
    pub fn on_ground(&mut self, point: Vec2) -> &mut MeshBuilder {
        self.opaque_mesh(point, Placement::Stand(height(point)))
    }

    /// Mesh for an object lifted to height `y` (on a bridge or a ramp).
    pub fn lifted(&mut self, point: Vec2, y: f32) -> &mut MeshBuilder {
        self.opaque_mesh(point, Placement::Lift(y))
    }

    /// Mesh for geometry with absolute heights.
    pub fn absolute(&mut self, point: Vec2) -> &mut MeshBuilder {
        self.opaque_mesh(point, Placement::Local)
    }

    /// Mesh for ground layers draped over the terrain.
    pub fn draped(&mut self, point: Vec2) -> &mut MeshBuilder {
        self.opaque_mesh(point, Placement::Drape)
    }

    /// Mesh for lakes and ponds draped over the terrain (at the level of their water).
    pub fn water_draped(&mut self, point: Vec2) -> &mut MeshBuilder {
        self.water_mesh(point, Placement::Drape)
    }

    /// Mesh for rivers with absolute heights.
    pub fn water_absolute(&mut self, point: Vec2) -> &mut MeshBuilder {
        self.water_mesh(point, Placement::Local)
    }

    fn water_mesh(&mut self, point: Vec2, placement: Placement) -> &mut MeshBuilder {
        self.mesh(Layer::Water, point, placement)
    }

    /// Adds a light that lights the scene near the camera, at its world position (kept with the
    /// glow of the chunk it stands in).
    pub fn light(&mut self, light: Light) {
        self.glow_mesh(Vec2::new(light.position.x, light.position.z), Placement::Local).light(light);
    }

    /// Glow mesh for a light standing on the ground at `point`.
    pub fn glow_on_ground(&mut self, point: Vec2) -> &mut MeshBuilder {
        self.glow_mesh(point, Placement::Stand(height(point)))
    }

    /// Glow mesh for a light lifted to height `y`.
    pub fn glow_lifted(&mut self, point: Vec2, y: f32) -> &mut MeshBuilder {
        self.glow_mesh(point, Placement::Lift(y))
    }

    /// Glow mesh for lights lifted to height `y` that nearer geometry hides (lights indoors).
    pub fn occluded_glow_lifted(&mut self, point: Vec2, y: f32) -> &mut MeshBuilder {
        self.mesh(Layer::OccludedGlow, point, Placement::Lift(y))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use macroquad::math::Vec3;

    #[test]
    fn concat_keeps_the_order_of_the_parts() {
        let part = |y: f32| {
            let mut chunks = Chunks::default();
            let mesh = chunks.absolute(Vec2::new(10.0, 10.0));
            mesh.triangle(Vec3::new(0.0, y, 0.0), Vec3::new(1.0, y, 0.0), Vec3::new(0.0, y, 1.0), [1, 2, 3]);
            chunks
        };
        let (joined, pieces) = Chunks::concat(vec![part(1.0), part(2.0), Chunks::default(), part(3.0)], Keep::All);
        assert_eq!(pieces.len(), 3);
        assert_eq!(joined.opaque.len(), 1);
        let mesh = joined.opaque.values().next().unwrap();
        assert_eq!(mesh.indices, vec![0, 1, 2, 3, 4, 5, 6, 7, 8]);
        let heights: Vec<f32> = mesh.vertices.iter().step_by(3).map(|vertex| vertex.position[1]).collect();
        assert_eq!(heights, vec![1.0, 2.0, 3.0]);
    }
}

#[cfg(test)]
mod keep_tests {
    use super::*;
    use macroquad::math::Vec3;

    /// A region keeps its own chunks (also west and north of the origin) and nothing else.
    #[test]
    fn regions_keep_their_own_chunks() {
        let mut chunks = Chunks::new(Keep::Region((-1, 0)));
        for x in [-1300.0, -1000.0, -10.0, 10.0] {
            let mesh = chunks.absolute(Vec2::new(x, 600.0));
            mesh.triangle(Vec3::ZERO, Vec3::X, Vec3::Z, [1, 2, 3]);
        }
        assert_eq!(chunks.opaque.len(), 2, "{:?}", chunks.opaque.keys().collect::<Vec<_>>());
        assert!(chunks.keeps(Vec2::new(-1.0, 1279.0)) && !chunks.keeps(Vec2::new(-1.0, 1281.0)));
        assert_eq!(region_at(Vec2::new(-1.0, 1279.0)), (-1, 0));
        assert!(chunks.keeps_any(Vec2::new(-2000.0, -5.0), Vec2::new(-1200.0, 5.0)));
        assert!(!chunks.keeps_any(Vec2::new(1.0, 5.0), Vec2::new(10.0, 10.0)));
    }
}
