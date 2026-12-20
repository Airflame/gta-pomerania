//! Low-level rendering on top of raw miniquad: static GPU buffers for the city,
//! a single shader with baked lighting, time-of-day colour grading (see `daynight`), sky-coloured fog,
//! procedural lit windows and shop neon, reflective wet asphalt, the ground under the water wet and
//! lit by caustics,
//! plus an additive pass for light pools, halos, headlight beams and underglow.
//! The key light (the sun by day, the moon by night) casts shadows from cascaded shadow maps
//! near the camera and from maps kept from frame to frame further off (`shadows`); the lamps, neon, signs, lit windows, headlights and other lights in sight (up to
//! 16384, out to the fog's end or the light distance of the settings) light the scene per pixel,
//! in colour, and cast shadows of their own (`lights`). Their data goes to the
//! shader in a float texture (`light_data`), and each tile of the screen lists the lights that
//! reach into it (`light_tiles`), so a pixel goes through only those about as far off as itself.
//! The weather and the seasons (see `weather` and `season`) add a cloud layer and lightning to the
//! sky, snow, puddles, rain ripples, lake ice and the colours of the year to the scene, and a pass
//! of falling rain and snow around the camera. Lakes, rivers and the sea are drawn in a pass of
//! their own (`water`), blended over their beds, the sea moved by its waves.

mod light_data;
mod light_tiles;
mod lights;
mod mesh;
mod precipitation;
mod shaders;
mod shadows;
mod uniforms;
mod water;

pub use lights::{Light, ALL_ROUND_DISTANCE, ANY_DISTANCE, LAMP_FALLOFF, MAX_LIGHT_MAPS_PER_FRAME, MOVING_SHADOW_DISTANCE};
pub use mesh::*;
pub use precipitation::{Precipitation, MAX_PRECIPITATION_PARTICLES};
pub use shadows::{ChangedArea, Mover, SUN_CASCADE_COUNT, SUN_SHADOW_DISTANCE};
pub use shaders::{HOLOGRAM_FRAGMENT, SPRITE_FRAGMENT, SPRITE_VERTEX};
pub use uniforms::*;

use macroquad::miniquad::*;
use macroquad::prelude::{get_internal_gl, Mat4, Vec3};
use std::cell::Cell;

/// Direction of the sun disc before the time of day is first set (just above the horizon, at the
/// azimuth of `BAKED_LIGHT_DIRECTION`).
const DUSK_SUN_DIRECTION: Vec3 = Vec3::new(-0.90, 0.075, -0.39);
/// The fog before the view first sets it.
const DEFAULT_FOG_COLOR: [f32; 3] = [1.0, 0.40, 0.42];
const DEFAULT_FOG_START: f32 = 220.0;
const DEFAULT_FOG_END: f32 = 1100.0;

/// The 2D map is drawn from a camera far above it, with the fog out of reach.
const MAP_CAMERA: [f32; 4] = [0.0, 1e6, 0.0, 2e9];
const MAP_FOG: [f32; 4] = [0.0, 0.0, 0.0, 1e9];
/// The map's sun stands straight overhead.
const MAP_SUN: [f32; 4] = [0.0, 1.0, 0.0, 0.0];

pub struct GpuMesh {
    pub bindings: Bindings,
    pub index_count: i32,
    pub min: Vec3,
    pub max: Vec3,
}

/// What the weather may do to the surfaces drawn (see `Renderer::set_surface`).
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum SurfaceKind {
    /// the city and the land: snow lies on it, rain wets it, pools and fountains freeze
    World,
    /// vehicles and people: they stay clean and dry
    Vehicle,
}

pub struct Renderer {
    scene_pipeline: Pipeline,
    /// the map's shader, no depth test: for flat 2D map layers drawn in order
    flat_pipeline: Pipeline,
    /// same shader, additive blending, no depth write: light pools, halos, beams (miniquad turns
    /// the depth test off along with depth writes, so these show through what stands before them)
    glow_pipeline: Pipeline,
    /// additive blending behind the depth test: lights indoors, which walls must hide (see
    /// `begin_occluded_glow`)
    occluded_glow_pipeline: Pipeline,
    sky_pipeline: Pipeline,
    fullscreen_quad: Bindings,
    /// falling rain and snow: alpha-blended particles in a box around the camera
    precipitation_pipeline: Pipeline,
    precipitation_particles: Bindings,
    /// lakes, rivers and the sea, blended over the scene
    water: water::WaterPass,
    /// world to clip space: for culling and the sky (see `set_camera`; a shadow map's while one is
    /// drawn), and the camera's, to go back to after the shadow maps
    pub view_projection: Mat4,
    camera_view_projection: Mat4,
    /// camera-relative positions to clip space, for drawing
    camera_relative_view_projection: Mat4,
    pub time: f32,
    pub camera_position: Vec3,
    /// ground height under the camera (the haze horizon dips with the height above it)
    pub ground_under_camera: f32,
    pub fog_color: [f32; 3],
    pub fog_start: f32,
    pub fog_end: f32,
    /// the lights besides the sun and the moon light the scene, and shadows show, up to this far
    /// from the camera, m
    pub light_distance: f32,
    /// direction towards the sun
    pub sun_direction: Vec3,
    /// time-of-day environment for the 3D view
    pub environment: Environment,
    /// fixed environment for the 2D map
    map_environment: Environment,
    /// the sky's cloud layer (drift x, z, darkness) and lightning (azimuth, seed, bolt, flash);
    /// see `Weather::sky`
    pub clouds: [f32; 4],
    pub lightning: [f32; 4],
    /// what the weather may do to the surfaces drawn next
    surface: Cell<SurfaceKind>,
    /// the shadow pass and its depth maps
    shadows: shadows::ShadowMaps,
    /// the key light's cascades this frame, if it casts shadows
    sun_shadows: Option<shadows::SunShadows>,
    /// what the scene shader gets of the shadows this frame
    scene_shadows: shadows::SceneShadows,
    /// while a shadow map is drawn: what `draw` draws into it
    casting: Cell<Option<shadows::Casting>>,
    /// the lights lighting the scene this frame
    chosen_lights: Vec<lights::ChosenLight>,
    /// what the scene shader gets of them with every draw
    scene_lights: lights::SceneLights,
    /// and the lights themselves, once a frame
    light_data: light_data::LightData,
    /// which of them may light which part of the screen
    light_tiles: light_tiles::LightTiles,
}

/// The textures the scene shader samples, in the order of `Renderer::scene_images`.
const SCENE_IMAGES: [&str; 5] = ["sun_shadow_map", "far_shadow_map", "light_shadow_map", "light_tiles", "light_data"];

/// The size of the window in physical pixels.
fn framebuffer_size() -> (i32, i32) {
    let scale = macroquad::prelude::screen_dpi_scale();
    ((macroquad::prelude::screen_width() * scale) as i32, (macroquad::prelude::screen_height() * scale) as i32)
}

/// Builds a shader from a vertex shader and a fragment shader built by `fragment`: with
/// derivatives if the GPU has them, else without.
fn shader_with_optional_derivatives(
    context: &mut dyn RenderingBackend,
    name: &str,
    vertex: &str,
    fragment: fn(bool) -> String,
    layout: fn() -> UniformBlockLayout,
    images: &[&str],
) -> ShaderId {
    let meta = || ShaderMeta { images: images.iter().map(|image| image.to_string()).collect(), uniforms: layout() };
    context
        .new_shader(ShaderSource::Glsl { vertex, fragment: &fragment(true) }, meta())
        .or_else(|error| {
            eprintln!("{name} shader without derivatives: {error:?}");
            context.new_shader(ShaderSource::Glsl { vertex, fragment: &fragment(false) }, meta())
        })
        .unwrap_or_else(|error| panic!("{name} shader error: {error:?}"))
}

/// Uploads a quad list that never changes.
fn immutable_bindings<V>(context: &mut dyn RenderingBackend, vertices: &[V], indices: &[impl Copy]) -> Bindings {
    let vertex_buffer = context.new_buffer(BufferType::VertexBuffer, BufferUsage::Immutable, BufferSource::slice(vertices));
    let index_buffer = context.new_buffer(BufferType::IndexBuffer, BufferUsage::Immutable, BufferSource::slice(indices));
    Bindings { vertex_buffers: vec![vertex_buffer], index_buffer, images: vec![] }
}

impl Renderer {
    pub fn new() -> Renderer {
        let gl = unsafe { get_internal_gl() };
        let context = gl.quad_context;
        let attributes = [
            VertexAttribute::new("in_position", VertexFormat::Float3),
            VertexAttribute::new("in_color", VertexFormat::Byte4),
            VertexAttribute::new("in_uv", VertexFormat::Float2),
        ];
        let scene_shader = shader_with_optional_derivatives(context, "scene", shaders::SCENE_VERTEX, shaders::scene_fragment, uniforms::scene_layout, &SCENE_IMAGES);
        let map_shader = shader_with_optional_derivatives(context, "map", shaders::MAP_VERTEX, shaders::scene_fragment, uniforms::scene_layout, &SCENE_IMAGES);
        let sky_shader = shader_with_optional_derivatives(context, "sky", shaders::SKY_VERTEX, shaders::sky_fragment, uniforms::sky_layout, &[]);
        let precipitation_shader = context
            .new_shader(
                ShaderSource::Glsl { vertex: shaders::PRECIPITATION_VERTEX, fragment: shaders::PRECIPITATION_FRAGMENT },
                ShaderMeta { images: vec![], uniforms: uniforms::precipitation_layout() },
            )
            .unwrap_or_else(|error| panic!("precipitation shader error: {error:?}"));

        let no_culling = PipelineParams { cull_face: CullFace::Nothing, ..Default::default() };
        let depth_tested = PipelineParams { depth_test: Comparison::LessOrEqual, depth_write: true, ..no_culling };
        let no_depth = PipelineParams { depth_test: Comparison::Always, depth_write: false, ..no_culling };
        let additive = Some(BlendState::new(Equation::Add, BlendFactor::One, BlendFactor::One));
        let premultiplied_alpha = Some(BlendState::new(Equation::Add, BlendFactor::One, BlendFactor::OneMinusValue(BlendValue::SourceAlpha)));
        let mut pipeline = |shader: ShaderId, params: PipelineParams| context.new_pipeline(&[BufferLayout::default()], &attributes, shader, params);
        let scene_pipeline = pipeline(scene_shader, depth_tested);
        let flat_pipeline = pipeline(map_shader, no_depth);
        let glow_pipeline = pipeline(scene_shader, PipelineParams { depth_write: false, color_blend: additive, ..depth_tested });
        // depth writes on, for miniquad to keep the depth test: `begin_occluded_glow` masks them
        let occluded_glow_pipeline = pipeline(scene_shader, PipelineParams { color_blend: additive, ..depth_tested });
        let sky_pipeline = pipeline(sky_shader, no_depth);
        let precipitation_pipeline = pipeline(precipitation_shader, PipelineParams { depth_write: false, color_blend: premultiplied_alpha, ..depth_tested });

        let fullscreen_corners: [MeshVertex; 4] = [[-1.0, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, 1.0]]
            .map(|corner| MeshVertex { position: [corner[0], corner[1], 0.0], color: [0; 4], uv: [0.0; 2] });
        let fullscreen_quad = immutable_bindings(context, &fullscreen_corners, &[0u16, 1, 2, 0, 2, 3]);
        let (particle_vertices, particle_indices) = precipitation::particle_quads();
        let precipitation_particles = immutable_bindings(context, &particle_vertices, &particle_indices);
        let water = water::WaterPass::new(context, &attributes);
        let shadows = shadows::ShadowMaps::new(context, &attributes);
        let light_tiles = light_tiles::LightTiles::new(context);
        let light_data = light_data::LightData::new();
        Renderer {
            scene_pipeline,
            flat_pipeline,
            glow_pipeline,
            occluded_glow_pipeline,
            sky_pipeline,
            fullscreen_quad,
            precipitation_pipeline,
            precipitation_particles,
            water,
            view_projection: Mat4::IDENTITY,
            camera_view_projection: Mat4::IDENTITY,
            camera_relative_view_projection: Mat4::IDENTITY,
            time: 0.0,
            camera_position: Vec3::ZERO,
            ground_under_camera: 0.0,
            fog_color: DEFAULT_FOG_COLOR,
            fog_start: DEFAULT_FOG_START,
            fog_end: DEFAULT_FOG_END,
            light_distance: f32::INFINITY,
            sun_direction: DUSK_SUN_DIRECTION,
            environment: crate::environment::daynight::dusk_environment(),
            map_environment: crate::environment::daynight::dusk_environment(),
            clouds: [0.0; 4],
            lightning: [0.0; 4],
            surface: Cell::new(SurfaceKind::World),
            shadows,
            sun_shadows: None,
            scene_shadows: shadows::SceneShadows::none(),
            casting: Cell::new(None),
            chosen_lights: Vec::new(),
            scene_lights: lights::SceneLights::none(),
            light_data,
            light_tiles,
        }
    }

    /// Sets the time of day for the 3D view, on a day with the solar declination `declination`
    /// (degrees, see `season`).
    pub fn set_time_of_day(&mut self, hours: f32, declination: f32) {
        let (sun_direction, environment) = crate::environment::daynight::sky(hours, declination);
        self.sun_direction = sun_direction;
        let [red, green, blue, _] = environment.sky_horizon;
        self.fog_color = [red, green, blue];
        self.environment = environment;
    }

    pub fn upload(&self, mesh: &MeshBuilder) -> Option<GpuMesh> {
        if mesh.indices.is_empty() {
            return None;
        }
        let gl = unsafe { get_internal_gl() };
        Some(GpuMesh {
            bindings: immutable_bindings(gl.quad_context, &mesh.vertices, &mesh.indices),
            index_count: mesh.indices.len() as i32,
            min: mesh.min,
            max: mesh.max,
        })
    }

    /// Frees the buffers of a mesh that is no longer drawn.
    pub fn free(&self, mesh: GpuMesh) {
        let gl = unsafe { get_internal_gl() };
        for buffer in mesh.bindings.vertex_buffers {
            gl.quad_context.delete_buffer(buffer);
        }
        gl.quad_context.delete_buffer(mesh.bindings.index_buffer);
    }

    /// Camera at `eye` looking at `target`, with a perspective projection of vertical field of
    /// view `fov` (radians) between the `near` and `far` planes.
    pub fn set_camera(&mut self, eye: Vec3, target: Vec3, up: Vec3, fov: f32, aspect: f32, near: f32, far: f32) {
        let projection = Mat4::perspective_rh_gl(fov, aspect, near, far);
        self.view_projection = projection * Mat4::look_at_rh(eye, target, up);
        self.camera_view_projection = self.view_projection;
        // built around the camera itself, not as view_projection * translation(eye): that product
        // would cancel the large translations in f32 and keep the rounding
        self.camera_relative_view_projection = projection * Mat4::look_at_rh(Vec3::ZERO, target - eye, up);
        self.camera_position = eye;
    }

    /// Is `point` in the camera's field of view (however far off, and whatever stands before it)?
    pub fn in_view(&self, point: Vec3) -> bool {
        /// This much past the edges of the screen counts too (a share of half its size).
        const MARGIN: f32 = 0.15;
        let clip = self.camera_view_projection * point.extend(1.0);
        clip.w > 0.0 && clip.x.abs().max(clip.y.abs()) < clip.w * (1.0 + MARGIN)
    }

    /// Returns true if the box is (at least partly) within the fog distance and the view frustum
    /// (while a shadow map is drawn: the map's).
    pub fn is_visible(&self, min: Vec3, max: Vec3) -> bool {
        let camera = self.camera_position;
        let horizontal_gap = Vec3::new((min.x - camera.x).max(0.0).max(camera.x - max.x), 0.0, (min.z - camera.z).max(0.0).max(camera.z - max.z));
        if horizontal_gap.length() > self.casting.get().map_or(self.fog_end, |casting| casting.sight) {
            return false;
        }
        // outside the frustum if all 8 corners are outside one of its planes
        let mut all_outside = [true; 6];
        for corner_index in 0..8 {
            let corner = Vec3::new(
                if corner_index & 1 == 0 { min.x } else { max.x },
                if corner_index & 2 == 0 { min.y } else { max.y },
                if corner_index & 4 == 0 { min.z } else { max.z },
            );
            let clip = self.view_projection * corner.extend(1.0);
            let plane_distances = [clip.x + clip.w, clip.w - clip.x, clip.y + clip.w, clip.w - clip.y, clip.z + clip.w, clip.w - clip.z];
            for (outside, distance) in all_outside.iter_mut().zip(plane_distances) {
                if distance >= 0.0 {
                    *outside = false;
                }
            }
        }
        !all_outside.iter().any(|outside| *outside)
    }

    /// Starts the frame: draws the sky and applies the scene pipeline.
    pub fn begin(&self) {
        let mut gl = unsafe { get_internal_gl() };
        gl.flush();
        let context = gl.quad_context;
        context.begin_default_pass(PassAction::Nothing);
        let (width, height) = framebuffer_size();
        context.apply_viewport(0, 0, width, height);
        context.apply_scissor_rect(0, 0, width, height);
        context.apply_pipeline(&self.sky_pipeline);
        context.apply_bindings(&self.fullscreen_quad);
        let sky_uniforms = uniforms::SkyUniforms {
            inverse_view_projection: self.view_projection.inverse(),
            camera: self.camera_position.extend(self.fog_end).to_array(),
            sun: self.sun_uniform(),
            camera_ground: [self.ground_under_camera, 0.0, 0.0, 0.0],
            clouds: self.clouds,
            lightning: self.lightning,
            environment: self.environment,
        };
        context.apply_uniforms(UniformsSource::table(&sky_uniforms));
        context.draw(0, 6, 1);
        context.apply_pipeline(&self.scene_pipeline);
    }

    /// The textures for the scene shader's bindings (see `SCENE_IMAGES`).
    fn scene_images(&self) -> [TextureId; 5] {
        let [sun_atlas, far_atlas, light_atlas] = self.shadows.images();
        [sun_atlas, far_atlas, light_atlas, self.light_tiles.texture(), self.light_data.texture()]
    }

    fn sun_uniform(&self) -> [f32; 4] {
        self.sun_direction.normalize().extend(self.time).to_array()
    }

    /// Starts a second pass over the finished frame with a cleared depth buffer, for geometry
    /// close to the camera drawn with its own depth range (call after `end`).
    pub fn begin_overlay(&self) {
        let mut gl = unsafe { get_internal_gl() };
        gl.flush();
        let context = gl.quad_context;
        context.begin_default_pass(PassAction::Clear { color: None, depth: Some(1.0), stencil: None });
        let (width, height) = framebuffer_size();
        context.apply_viewport(0, 0, width, height);
        context.apply_scissor_rect(0, 0, width, height);
        context.apply_pipeline(&self.scene_pipeline);
    }

    /// Switches to the additive light pass (call after all opaque geometry).
    pub fn begin_glow(&self) {
        let gl = unsafe { get_internal_gl() };
        gl.quad_context.apply_pipeline(&self.glow_pipeline);
    }

    /// Switches to additive lights hidden behind nearer geometry, which they leave out of the
    /// depth buffer. End with `end_occluded_glow`.
    pub fn begin_occluded_glow(&self) {
        let gl = unsafe { get_internal_gl() };
        gl.quad_context.apply_pipeline(&self.occluded_glow_pipeline);
        // SAFETY: a plain GL state change on the thread that owns the context
        unsafe { gl::glDepthMask(gl::GL_FALSE as gl::GLboolean) };
    }

    /// Back to the additive light pass, with depth writes on again (miniquad never sets the
    /// mask, and clearing the depth buffer needs it).
    pub fn end_occluded_glow(&self) {
        // SAFETY: as in `begin_occluded_glow`
        unsafe { gl::glDepthMask(gl::GL_TRUE as gl::GLboolean) };
        self.begin_glow();
    }

    /// Starts drawing flat (2D map) geometry into a screen rectangle (top-left origin, logical pixels).
    pub fn begin_flat(&self, left: f32, top: f32, width: f32, height: f32) {
        let mut gl = unsafe { get_internal_gl() };
        gl.flush();
        let context = gl.quad_context;
        context.begin_default_pass(PassAction::Nothing);
        let (_, framebuffer_height) = framebuffer_size();
        let scale = macroquad::prelude::screen_dpi_scale();
        let (viewport_left, viewport_width, viewport_height) = ((left * scale) as i32, (width * scale) as i32, (height * scale) as i32);
        // the viewport counts from the bottom
        let viewport_bottom = framebuffer_height - ((top * scale) as i32 + viewport_height);
        context.apply_viewport(viewport_left, viewport_bottom, viewport_width, viewport_height);
        context.apply_scissor_rect(viewport_left, viewport_bottom, viewport_width, viewport_height);
        context.apply_pipeline(&self.flat_pipeline);
    }

    /// Limits the flat drawing to a screen rectangle (top-left origin, logical pixels), rounded
    /// out to whole pixels.
    pub fn clip_flat(&self, left: f32, top: f32, right: f32, bottom: f32) {
        let gl = unsafe { get_internal_gl() };
        let (_, framebuffer_height) = framebuffer_size();
        let scale = macroquad::prelude::screen_dpi_scale();
        let (pixel_left, pixel_top) = ((left * scale).floor() as i32, (top * scale).floor() as i32);
        let (pixel_right, pixel_bottom) = ((right * scale).ceil() as i32, (bottom * scale).ceil() as i32);
        // the scissor rectangle counts from the bottom
        gl.quad_context.apply_scissor_rect(pixel_left, framebuffer_height - pixel_bottom, pixel_right - pixel_left, pixel_bottom - pixel_top);
    }

    /// Draws flat geometry with an explicit clip-space matrix, no fog, its lines (see map.vert)
    /// `widen` metres wider on each side.
    pub fn draw_flat(&self, mesh: &GpuMesh, mvp: Mat4, widen: f32) {
        let gl = unsafe { get_internal_gl() };
        let context = gl.quad_context;
        context.apply_bindings_from_slice(&mesh.bindings.vertex_buffers, mesh.bindings.index_buffer, &self.scene_images());
        let scene_uniforms = uniforms::SceneUniforms {
            mvp,
            model: Mat4::IDENTITY,
            camera: MAP_CAMERA,
            fog: MAP_FOG,
            tint: [1.0; 4],
            sun: MAP_SUN,
            surface: [0.0; 4],
            origin: [0.0, 0.0, 0.0, widen],
            shadows: shadows::SceneShadows::none(),
            lights: lights::SceneLights::none(),
            environment: self.map_environment,
        };
        context.apply_uniforms(UniformsSource::table(&scene_uniforms));
        context.draw(0, mesh.index_count, 1);
    }

    pub fn end_flat(&self) {
        let gl = unsafe { get_internal_gl() };
        let context = gl.quad_context;
        let (width, height) = framebuffer_size();
        context.apply_viewport(0, 0, width, height);
        context.apply_scissor_rect(0, 0, width, height);
        context.end_render_pass();
    }

    /// What the weather does to the surfaces drawn from now on.
    pub fn set_surface(&self, surface: SurfaceKind) {
        self.surface.set(surface);
    }

    pub fn draw(&self, mesh: &GpuMesh, model: Mat4, tint: [f32; 3]) {
        if let Some(casting) = self.casting.get() {
            self.draw_caster(casting, &mesh.bindings, mesh.index_count, model);
            return;
        }
        let gl = unsafe { get_internal_gl() };
        let context = gl.quad_context;
        context.apply_bindings_from_slice(&mesh.bindings.vertex_buffers, mesh.bindings.index_buffer, &self.scene_images());
        let surface = self.surface.get();
        let flag = |kind: SurfaceKind| (surface == kind) as i32 as f32;
        let scene_uniforms = uniforms::SceneUniforms {
            mvp: self.camera_relative_view_projection,
            model,
            camera: self.camera_position.extend(self.fog_end).to_array(),
            fog: [self.fog_color[0], self.fog_color[1], self.fog_color[2], self.fog_start],
            tint: [tint[0], tint[1], tint[2], 1.0],
            sun: self.sun_uniform(),
            surface: [self.ground_under_camera, 0.0, flag(SurfaceKind::Vehicle), 0.0],
            origin: self.camera_position.extend(0.0).to_array(),
            shadows: self.scene_shadows,
            lights: self.scene_lights,
            environment: self.environment,
        };
        context.apply_uniforms(UniformsSource::table(&scene_uniforms));
        context.draw(0, mesh.index_count, 1);
    }

    /// Draws falling rain or snow around the camera (after the opaque scene: it is blended over it
    /// and hidden behind what is nearer). Leaves the precipitation pipeline applied.
    pub fn draw_precipitation(&self, precipitation: &Precipitation) {
        let count = precipitation.count.min(MAX_PRECIPITATION_PARTICLES);
        if count == 0 {
            return;
        }
        let gl = unsafe { get_internal_gl() };
        let context = gl.quad_context;
        context.apply_pipeline(&self.precipitation_pipeline);
        context.apply_bindings(&self.precipitation_particles);
        let [shift_x, shift_y, shift_z] = precipitation.shift;
        let precipitation_uniforms = uniforms::PrecipitationUniforms {
            mvp: self.camera_relative_view_projection,
            particle_box: precipitation.box_size.extend(precipitation.snow as i32 as f32).to_array(),
            particle_shift: [shift_x, shift_y, shift_z, precipitation.time],
            streak: precipitation.streak.extend(0.0).to_array(),
            color: precipitation.color,
        };
        context.apply_uniforms(UniformsSource::table(&precipitation_uniforms));
        context.draw(0, count as i32 * 6, 1);
    }

    pub fn end(&self) {
        let gl = unsafe { get_internal_gl() };
        gl.quad_context.end_render_pass();
    }
}
