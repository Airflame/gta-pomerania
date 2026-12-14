//! The world's meshes, collected per square chunk of the map (each chunk is drawn, or culled,
//! as one mesh).

use crate::parallel;
use crate::render::{MeshBuilder, Placement};
use crate::terrain::height;
use macroquad::math::Vec2;
use std::collections::HashMap;

/// Side of a chunk, m.
pub(super) const CHUNK_SIZE: f32 = 256.0;

/// Chunk column and row.
pub(super) type ChunkKey = (i32, i32);

/// Mesh builders per world chunk, for opaque geometry, for the additive glow pass (lights
/// drawn over everything, and lights indoors that walls hide) and for the water pass (lakes and
/// rivers, blended over their beds).
#[derive(Default)]
pub struct Chunks {
    pub(super) opaque: HashMap<ChunkKey, MeshBuilder>,
    pub(super) glow: HashMap<ChunkKey, MeshBuilder>,
    pub(super) occluded_glow: HashMap<ChunkKey, MeshBuilder>,
    pub(super) water: HashMap<ChunkKey, MeshBuilder>,
}

impl Chunks {
    fn key(point: Vec2) -> ChunkKey {
        ((point.x / CHUNK_SIZE).floor() as i32, (point.y / CHUNK_SIZE).floor() as i32)
    }

    /// Joins chunks built separately, each chunk's meshes in the order of `parts` (on all cores).
    /// Also returns the pieces, to be freed later (see `parallel::drop_later`).
    pub(super) fn concat(parts: Vec<Chunks>) -> (Chunks, Vec<MeshBuilder>) {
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
        let joined = Chunks { opaque: join(opaque), glow: join(glow), occluded_glow: join(occluded_glow), water: join(water) };
        (joined, pieces)
    }

    fn opaque_mesh(&mut self, point: Vec2, placement: Placement) -> &mut MeshBuilder {
        let mesh = self.opaque.entry(Self::key(point)).or_default();
        mesh.placement = placement;
        mesh
    }

    fn glow_mesh(&mut self, point: Vec2, placement: Placement) -> &mut MeshBuilder {
        let mesh = self.glow.entry(Self::key(point)).or_default();
        mesh.placement = placement;
        mesh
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
        let mesh = self.water.entry(Self::key(point)).or_default();
        mesh.placement = placement;
        mesh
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
        let mesh = self.occluded_glow.entry(Self::key(point)).or_default();
        mesh.placement = Placement::Lift(y);
        mesh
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
        let (joined, pieces) = Chunks::concat(vec![part(1.0), part(2.0), Chunks::default(), part(3.0)]);
        assert_eq!(pieces.len(), 3);
        assert_eq!(joined.opaque.len(), 1);
        let mesh = joined.opaque.values().next().unwrap();
        assert_eq!(mesh.indices, vec![0, 1, 2, 3, 4, 5, 6, 7, 8]);
        let heights: Vec<f32> = mesh.vertices.iter().step_by(3).map(|vertex| vertex.position[1]).collect();
        assert_eq!(heights, vec![1.0, 2.0, 3.0]);
    }
}
