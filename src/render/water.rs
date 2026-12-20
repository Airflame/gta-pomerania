//! The water pass: lakes, rivers and the sea, blended over their beds after the opaque scene
//! (`water.vert`, `water.frag`). It reads the water map (how deep the water is and where the sea
//! is, see `terrain::WaterMap`) and the sea's waves. The sea is a mesh of rings round the camera,
//! finer near it, that moves with the camera and that `water.vert` lifts into waves; the water
//! map cuts it off at the coast.

use super::uniforms::{self, WaterUniforms};
use super::SCENE_IMAGES;
use super::{shader_with_optional_derivatives, shaders, GpuMesh, MeshVertex, Renderer};
use crate::terrain::{self, WaterMap, GROUND_SINK, WATER_MAP_DEPTH_RANGE};
use crate::water::{Waves, LAKE_SURFACE_LIFT, SEA_LEVEL};
use macroquad::miniquad::*;
use macroquad::prelude::{get_internal_gl, Mat4, Vec3};
use std::f32::consts::TAU;

/// What a draw of the water pass is (`water_kind.x` in the shaders).
#[derive(Clone, Copy, PartialEq, Debug)]
enum WaterKind {
    /// lakes, ponds and rivers: they ripple and freeze
    Lake = 0,
    /// the sea round the camera, with its waves, cut off at the coast by the water map
    Sea = 1,
    /// the sea as flat triangles (without the elevation file there is no water map)
    FlatSea = 2,
}

// The sea's mesh: rings of this many vertices, the first this far from the centre (m), each this
// many times further out than the last, out to this far (m, past the furthest fog).
const SEA_MESH_SEGMENTS: usize = 256;
const SEA_MESH_FIRST_RING: f32 = 0.4;
const SEA_MESH_GROWTH: f32 = 1.025;
const SEA_MESH_REACH: f32 = 14000.0;

pub(super) struct WaterPass {
    pipeline: Pipeline,
    map: TextureId,
    /// see `WaterUniforms::water_map_transform`
    map_transform: [f32; 4],
    /// whether the map is the terrain's (else it is an empty stand-in)
    has_map: bool,
    sea: Bindings,
    sea_index_count: i32,
}

impl WaterPass {
    /// The pipeline (blended over the scene with premultiplied alpha), the terrain's water map and
    /// the sea's mesh.
    pub(super) fn new(context: &mut dyn RenderingBackend, attributes: &[VertexAttribute]) -> WaterPass {
        let images = [&[c"water_map"][..], &SCENE_IMAGES].concat();
        let shader = shader_with_optional_derivatives(context, "water", &shaders::water_vertex(), shaders::water_fragment, uniforms::water_layout, &images);
        let params = PipelineParams {
            cull_face: CullFace::Nothing,
            depth_test: Comparison::LessOrEqual,
            depth_write: true,
            color_blend: Some(BlendState::new(Equation::Add, BlendFactor::One, BlendFactor::OneMinusValue(BlendValue::SourceAlpha))),
            ..Default::default()
        };
        let pipeline = context.new_pipeline(&[BufferLayout::default()], attributes, shader, params);
        let map = terrain::water_map();
        let has_map = map.is_some();
        // without the terrain: one texel, no depth and no sea
        let map = map.unwrap_or(WaterMap { origin: Default::default(), cell_size: 1.0, columns: 1, rows: 1, texels: vec![0, 0, 0, u8::MAX] });
        let size = |cells: usize| map.cell_size * cells as f32;
        let corner = map.origin - map.cell_size * 0.5;
        let map_transform = [corner.x, corner.y, 1.0 / size(map.columns), 1.0 / size(map.rows)];
        let params = TextureParams { width: map.columns as u32, height: map.rows as u32, ..Default::default() };
        let map = context.new_texture_from_data_and_format(&map.texels, params);
        let (vertices, indices) = sea_mesh();
        let sea_index_count = indices.len() as i32;
        let vertex_buffer = context.new_buffer(BufferType::VertexBuffer, BufferUsage::Immutable, BufferSource::slice(&vertices));
        let index_buffer = context.new_buffer(BufferType::IndexBuffer, BufferUsage::Immutable, BufferSource::slice(&indices));
        let sea = Bindings { vertex_buffers: vec![vertex_buffer], index_buffer, images: vec![map] };
        WaterPass { pipeline, map, map_transform, has_map, sea, sea_index_count }
    }
}

/// The sea's mesh round the camera (at the origin): a centre, then rings further and further
/// apart.
fn sea_mesh() -> (Vec<MeshVertex>, Vec<u32>) {
    let vertex = |x: f32, z: f32| MeshVertex { position: [x, 0.0, z], color: [0; 4], uv: [0.0; 2] };
    let mut vertices = vec![vertex(0.0, 0.0)];
    let mut indices = Vec::new();
    let segments = SEA_MESH_SEGMENTS as u32;
    let mut radius = SEA_MESH_FIRST_RING;
    let mut ring = 0;
    while radius < SEA_MESH_REACH * SEA_MESH_GROWTH {
        let first = vertices.len() as u32;
        vertices.extend((0..SEA_MESH_SEGMENTS).map(|segment| {
            let angle = segment as f32 / SEA_MESH_SEGMENTS as f32 * TAU;
            vertex(angle.cos() * radius, angle.sin() * radius)
        }));
        for segment in 0..segments {
            let next = (segment + 1) % segments;
            if ring == 0 {
                indices.extend_from_slice(&[0, first + segment, first + next]);
            } else {
                let previous = first - segments;
                indices.extend_from_slice(&[previous + segment, first + segment, first + next, previous + segment, first + next, previous + next]);
            }
        }
        ring += 1;
        radius *= SEA_MESH_GROWTH;
    }
    (vertices, indices)
}

/// The sea mesh's vertices lie this far apart per metre from its centre: the larger of the
/// spacing between its rings and round them.
fn sea_mesh_spacing() -> f32 {
    (SEA_MESH_GROWTH - 1.0).max(TAU / SEA_MESH_SEGMENTS as f32)
}

impl Renderer {
    /// Starts the water pass (after the opaque geometry, before the lights).
    pub fn begin_water(&self) {
        let gl = unsafe { get_internal_gl() };
        gl.quad_context.apply_pipeline(&self.water.pipeline);
    }

    /// Draws the sea round the camera, with its `waves` at the renderer's time; without the
    /// water map, the flat sea `fallback` instead.
    pub fn draw_sea(&self, waves: &Waves, fallback: Option<&GpuMesh>) {
        let offset = SEA_LEVEL + GROUND_SINK;
        if self.water.has_map {
            let model = Mat4::from_translation(Vec3::new(self.camera_position.x, SEA_LEVEL, self.camera_position.z));
            self.draw_water(&self.water.sea, self.water.sea_index_count, model, WaterKind::Sea, offset, waves);
        } else if let Some(mesh) = fallback {
            self.draw_water(&mesh.bindings, mesh.index_count, Mat4::IDENTITY, WaterKind::FlatSea, offset, waves);
        }
    }

    /// Draws lakes, ponds and rivers (`mesh`, at their heights), rippled by the wind that raises
    /// the sea's `waves`.
    pub fn draw_lakes(&self, mesh: &GpuMesh, waves: &Waves) {
        self.draw_water(&mesh.bindings, mesh.index_count, Mat4::IDENTITY, WaterKind::Lake, LAKE_SURFACE_LIFT + GROUND_SINK, waves);
    }

    /// `bed_offset`: how far below the still surface the bed is drawn where the map has it at the
    /// surface, m.
    /// The vertices and indices of `bindings` are drawn with the water map, the shadow maps and the lights.
    fn draw_water(&self, bindings: &Bindings, index_count: i32, model: Mat4, kind: WaterKind, bed_offset: f32, waves: &Waves) {
        let gl = unsafe { get_internal_gl() };
        let context = gl.quad_context;
        let [sun_atlas, far_atlas, light_atlas, light_tiles, light_data] = self.scene_images();
        context.apply_bindings_from_slice(&bindings.vertex_buffers, bindings.index_buffer, &[self.water.map, sun_atlas, far_atlas, light_atlas, light_tiles, light_data]);
        let water_uniforms = WaterUniforms {
            mvp: self.camera_relative_view_projection,
            model,
            camera: self.camera_position.extend(self.fog_end).to_array(),
            fog: [self.fog_color[0], self.fog_color[1], self.fog_color[2], self.fog_start],
            sun: self.sun_uniform(),
            origin: self.camera_position.extend(0.0).to_array(),
            camera_ground: [self.ground_under_camera, 0.0, 0.0, 0.0],
            water_kind: [kind as i32 as f32, WATER_MAP_DEPTH_RANGE, sea_mesh_spacing(), bed_offset],
            water_map_transform: self.water.map_transform,
            sea_state: waves.sea_state(self.time),
            waves: waves.uniforms(),
            shadows: self.scene_shadows,
            lights: self.scene_lights,
            environment: self.environment,
        };
        context.apply_uniforms(UniformsSource::table(&water_uniforms));
        context.draw(0, index_count, 1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sea_mesh_reaches_past_the_fog() {
        let (vertices, indices) = sea_mesh();
        let furthest = vertices.iter().map(|vertex| (vertex.position[0].powi(2) + vertex.position[2].powi(2)).sqrt()).fold(0.0, f32::max);
        assert!(furthest >= SEA_MESH_REACH);
        assert!(indices.iter().all(|index| (*index as usize) < vertices.len()));
        assert_eq!(indices.len() % 3, 0);
        // fine near the camera
        assert!(sea_mesh_spacing() * 10.0 < 0.3);
    }
}
