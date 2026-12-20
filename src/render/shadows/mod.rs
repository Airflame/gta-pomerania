//! Shadows: the shadow pass draws the opaque scene into depth maps as the lights see it
//! (`shadow.vert`), and the scene shader looks there to tell how much light reaches each point
//! (`shadows.glsl`). While a shadow map is being drawn, `Renderer::draw` draws into it, so the
//! same code draws the scene and its shadows.
//!
//! - `sun`: the key light's cascades near the camera (the sun by day, the moon by night)
//! - `far`: its shadows beyond them, in maps kept from frame to frame
//! - `spot`: the other lights' shadow maps, each down its light's cone
//! - `squares`: which square of the light atlas holds which light's map, kept from frame to frame

mod far;
mod spot;
mod squares;
mod sun;

pub use sun::{CASCADE_COUNT as SUN_CASCADE_COUNT, SUN_SHADOW_DISTANCE};
pub use squares::{ChangedArea, Mover};
pub(super) use spot::tan_half_view;
pub(super) use sun::SunShadows;
use far::{FarShadows, FAR_MAPS_ACROSS, FAR_MAP_COUNT};
use squares::LightSquares;
use sun::{CASCADES_ACROSS, CASCADE_COUNT};

use super::culling::Frustum;
use super::draw_uniforms::{DrawUniforms, PerDraw};
use super::{shaders, Renderer};
use spot::{light_clip, square, LIGHT_ATLAS_SIZE};
use macroquad::miniquad::*;
use macroquad::prelude::{get_internal_gl, Mat4, Vec3};

/// The sun atlas is this many texels across; it holds the cascades in a grid.
const SUN_ATLAS_SIZE: u32 = 4096;
/// The atlas of the key light's far maps is this many texels across; it holds them in a grid.
const FAR_ATLAS_SIZE: u32 = 4096;
/// The key light's shadows fade out over this last share of the distance they are seen from.
const SUN_FADE_SHARE: f32 = 0.2;
/// Self-lit geometry this near a light (m) is its own fixture (the lamp head, the neon tube, the
/// sign it shines from), and casts no shadow from it; further off it casts like anything else.
const FIXTURE_REACH: f32 = 1.5;
/// The depth offset of the casters (`glPolygonOffset`: by their slope, and in steps of the depth
/// buffer), against shadow acne on lit faces.
const CASTER_SLOPE_OFFSET: f32 = 1.5;
const CASTER_DEPTH_OFFSET: f32 = 4.0;

/// The shadow pass's pipeline and the depth maps it draws into.
pub(super) struct ShadowMaps {
    pipeline: Pipeline,
    /// for the far maps: without the casters' depth offset, which over texels metres wide would
    /// take the shadows of whole houses (the shader keeps the acne off instead)
    far_pipeline: Pipeline,
    /// what the shadow shader was given with the last draw
    draw_uniforms: DrawUniforms,
    sun_atlas: TextureId,
    sun_pass: RenderPass,
    far_atlas: TextureId,
    far_pass: RenderPass,
    /// what the far atlas holds
    pub(super) far: FarShadows,
    light_atlas: TextureId,
    light_pass: RenderPass,
    /// what the light atlas's squares hold
    pub(super) light_squares: LightSquares,
}

/// What the shadow pass is drawing (see `Renderer::draw`).
#[derive(Clone, Copy)]
pub(super) struct Casting {
    /// camera-relative world to the light's clip space
    pub clip: Mat4,
    /// whether the ground layers cast shadows too (only the ground under them does)
    pub ground: bool,
    /// xyz: the light's position relative to the camera, w: how near it self-lit geometry casts
    /// no shadow (its own fixture; 0 for the sun and the moon), m
    pub fixture: [f32; 4],
    /// how far from the camera casters are drawn, m (see `Renderer::is_visible`)
    pub sight: f32,
}

/// What the shadow shader gets per draw (`shadow.vert`).
#[repr(C)]
pub(super) struct ShadowUniforms {
    pub model: Mat4,
    pub light_clip: Mat4,
    /// xyz: the camera, which `light_clip` takes as the origin
    pub origin: [f32; 4],
    /// x: 1 when the ground layers cast too
    pub options: [f32; 4],
    /// see `Casting::fixture`
    pub fixture: [f32; 4],
}

fn shadow_layout() -> UniformBlockLayout {
    UniformBlockLayout {
        uniforms: vec![
            UniformDesc::new("model", UniformType::Mat4),
            UniformDesc::new("light_clip", UniformType::Mat4),
            UniformDesc::new("origin", UniformType::Float4),
            UniformDesc::new("options", UniformType::Float4),
            UniformDesc::new("fixture", UniformType::Float4),
        ],
    }
}

/// What the scene shader gets of the shadows (see `shadows.glsl`).
#[repr(C)]
#[derive(Clone, Copy)]
pub(super) struct SceneShadows {
    pub sun_shadow_view: Mat4,
    /// x: strength, y: 1 / the atlas's side in texels, z, w: where they fade out (m)
    pub sun_shadow: [f32; 4],
    pub sun_cascades: [[f32; 4]; CASCADE_COUNT],
    pub sun_cascade_depths: [[f32; 4]; CASCADE_COUNT],
    /// see `FarShadows::uniforms`
    pub far_shadows: [[f32; 4]; FAR_MAP_COUNT * 3],
}

impl SceneShadows {
    /// No shadows (the map, or before the first shadow pass).
    pub fn none() -> SceneShadows {
        SceneShadows {
            sun_shadow_view: Mat4::IDENTITY,
            sun_shadow: [0.0; 4],
            sun_cascades: [[0.0; 4]; CASCADE_COUNT],
            sun_cascade_depths: [[0.0; 4]; CASCADE_COUNT],
            far_shadows: [[0.0; 4]; FAR_MAP_COUNT * 3],
        }
    }
}

/// The names and types of `SceneShadows`' fields, in order, for the scene's uniform layout.
pub(super) fn scene_shadow_uniforms() -> Vec<UniformDesc> {
    vec![
        UniformDesc::new("sun_shadow_view", UniformType::Mat4),
        UniformDesc::new("sun_shadow", UniformType::Float4),
        UniformDesc::new("sun_cascades", UniformType::Float4).array(CASCADE_COUNT),
        UniformDesc::new("sun_cascade_depths", UniformType::Float4).array(CASCADE_COUNT),
        UniformDesc::new("far_shadows", UniformType::Float4).array(FAR_MAP_COUNT * 3),
    ]
}

/// The names and types of `SceneLights`' fields, in order, for the scene's uniform layout.
pub(super) fn scene_light_uniforms() -> Vec<UniformDesc> {
    vec![
        UniformDesc::new("lights", UniformType::Float4),
        UniformDesc::new("light_tiling", UniformType::Float4),
    ]
}


/// A depth texture to draw shadows into, `size` texels square, and its render pass.
fn depth_target(context: &mut dyn RenderingBackend, size: u32) -> (TextureId, RenderPass) {
    let params = TextureParams {
        format: TextureFormat::Depth32,
        wrap: TextureWrap::Clamp,
        min_filter: FilterMode::Nearest,
        mag_filter: FilterMode::Nearest,
        width: size,
        height: size,
        ..Default::default()
    };
    let texture = context.new_render_texture(params);
    let pass = context.new_render_pass_mrt(&[], None, Some(texture));
    (texture, pass)
}

impl ShadowMaps {
    pub(super) fn new(context: &mut dyn RenderingBackend, attributes: &[VertexAttribute]) -> ShadowMaps {
        let shader = context
            .new_shader(
                ShaderSource::Glsl { vertex: shaders::SHADOW_VERTEX, fragment: shaders::SHADOW_FRAGMENT },
                ShaderMeta { images: vec![], uniforms: shadow_layout() },
            )
            .unwrap_or_else(|error| panic!("shadow shader error: {error:?}"));
        let params = PipelineParams {
            cull_face: CullFace::Nothing,
            depth_test: Comparison::LessOrEqual,
            depth_write: true,
            depth_write_offset: Some((CASTER_SLOPE_OFFSET, CASTER_DEPTH_OFFSET)),
            color_write: (false, false, false, false),
            ..Default::default()
        };
        let pipeline = context.new_pipeline(&[BufferLayout::default()], attributes, shader, params);
        let far_pipeline = context.new_pipeline(&[BufferLayout::default()], attributes, shader, PipelineParams { depth_write_offset: None, ..params });
        context.apply_pipeline(&pipeline);
        let draw_uniforms = DrawUniforms::of_applied_pipeline();
        let (sun_atlas, sun_pass) = depth_target(context, SUN_ATLAS_SIZE);
        let (far_atlas, far_pass) = depth_target(context, FAR_ATLAS_SIZE);
        let (light_atlas, light_pass) = depth_target(context, LIGHT_ATLAS_SIZE);
        ShadowMaps {
            pipeline,
            far_pipeline,
            draw_uniforms,
            sun_atlas,
            sun_pass,
            far_atlas,
            far_pass,
            far: FarShadows::new(),
            light_atlas,
            light_pass,
            light_squares: LightSquares::new(),
        }
    }

    /// The shadow maps: the sun's, its far ones, the lights'.
    pub(super) fn images(&self) -> [TextureId; 3] {
        [self.sun_atlas, self.far_atlas, self.light_atlas]
    }
}

/// Starts a pass into a depth target, cleared with `clear` (else kept as it is), with no colour to
/// write.
fn begin_depth_pass(context: &mut dyn RenderingBackend, pass: RenderPass, clear: bool) {
    let action = if clear { PassAction::Clear { color: None, depth: Some(1.0), stencil: None } } else { PassAction::Nothing };
    context.begin_pass(Some(pass), action);
    // a framebuffer with no colour attachment must not draw to one (else it is incomplete)
    let none = gl::GL_NONE;
    // SAFETY: plain GL state changes on the thread that owns the context, with the pass's
    // framebuffer bound
    unsafe {
        gl::glDrawBuffers(1, &none);
        gl::glReadBuffer(gl::GL_NONE);
    }
}

impl Renderer {
    /// Starts the key light's shadow maps for a camera at `eye` looking at `target` (vertical
    /// field of view `field_of_view`, radians, and width:height `aspect`), its shadows seen up to
    /// `distance` (m) from the camera. Returns false, with the shadows off for the frame, when the
    /// key light casts none; else draw the casters of each cascade (`begin_cascade`), then
    /// `end_shadows`, then the far maps (`begin_far_shadows`).
    pub fn begin_sun_shadows(&mut self, eye: Vec3, target: Vec3, field_of_view: f32, aspect: f32, distance: f32) -> bool {
        let strength = self.environment.shadows[0];
        self.scene_shadows = SceneShadows::none();
        self.sun_shadows = None;
        if strength <= 0.0 {
            return false;
        }
        let key_light = Vec3::from_slice(&self.environment.key_light[..3]);
        let tile_size = (SUN_ATLAS_SIZE / CASCADES_ACROSS as u32) as f32;
        let forward = (target - eye).normalize_or(Vec3::NEG_Z);
        let shadows = SunShadows::new(eye, forward, field_of_view, aspect, key_light, tile_size);
        let (sun_cascades, sun_cascade_depths) = shadows.uniforms();
        let fade_end = distance.max(SUN_SHADOW_DISTANCE);
        let fade_start = fade_end * (1.0 - SUN_FADE_SHARE);
        self.scene_shadows = SceneShadows {
            sun_shadow_view: shadows.view,
            sun_shadow: [strength, 1.0 / SUN_ATLAS_SIZE as f32, fade_start, fade_end],
            sun_cascades,
            sun_cascade_depths,
            ..SceneShadows::none()
        };
        self.sun_shadows = Some(shadows);
        self.camera_position = eye;
        let mut gl = unsafe { get_internal_gl() };
        gl.flush();
        let context = gl.quad_context;
        begin_depth_pass(context, self.shadows.sun_pass, true);
        context.apply_pipeline(&self.shadows.pipeline);
        true
    }

    /// Whether the sun or the moon casts shadows this frame.
    pub fn casts_sun_shadows(&self) -> bool {
        self.sun_shadows.is_some()
    }

    /// Draws into cascade `index` from now on: `draw` draws shadow casters, and `is_visible`
    /// culls against the cascade.
    pub fn begin_cascade(&mut self, index: usize) {
        let Some(shadows) = self.sun_shadows else { return };
        let tile_size = (SUN_ATLAS_SIZE / CASCADES_ACROSS as u32) as i32;
        let (column, row) = ((index % CASCADES_ACROSS) as i32, (index / CASCADES_ACROSS) as i32);
        let gl = unsafe { get_internal_gl() };
        gl.quad_context.apply_viewport(column * tile_size, row * tile_size, tile_size, tile_size);
        gl.quad_context.apply_scissor_rect(column * tile_size, row * tile_size, tile_size, tile_size);
        let clip = shadows.clip(index);
        self.frustum = Frustum::new(clip * Mat4::from_translation(-self.camera_position));
        self.cast(Casting { clip, ground: false, fixture: [0.0; 4], sight: self.fog_end });
    }

    /// Starts the key light's far shadow maps (after its cascades, if it casts shadows), seen up to
    /// `distance` (m) from the camera, `changed` being what has changed in the world since the
    /// last frame. Returns the maps to be drawn this frame (with `complete` all those out of date):
    /// draw the casters of each (`begin_far_map`), then `end_shadows`. With none, nothing is to be
    /// drawn (and `end_shadows` is not needed).
    pub fn begin_far_shadows(&mut self, distance: f32, changed: &[ChangedArea], complete: bool) -> Vec<usize> {
        self.shadows.far.change(changed);
        if self.sun_shadows.is_none() {
            return Vec::new();
        }
        let key_light = Vec3::from_slice(&self.environment.key_light[..3]);
        let tile_size = (FAR_ATLAS_SIZE / FAR_MAPS_ACROSS as u32) as f32;
        let to_draw = self.shadows.far.update(self.camera_position, key_light, distance, SUN_SHADOW_DISTANCE, tile_size, complete);
        self.scene_shadows.far_shadows = self.shadows.far.uniforms(self.camera_position);
        if !to_draw.is_empty() {
            let gl = unsafe { get_internal_gl() };
            begin_depth_pass(gl.quad_context, self.shadows.far_pass, false);
            gl.quad_context.apply_pipeline(&self.shadows.far_pipeline);
        }
        to_draw
    }

    /// Draws into the far map `index` from now on (cleared): `draw` draws shadow casters, and
    /// `is_visible` culls against the map.
    pub fn begin_far_map(&mut self, index: usize) {
        let tile_size = (FAR_ATLAS_SIZE / FAR_MAPS_ACROSS as u32) as i32;
        let (x, y) = ((index % FAR_MAPS_ACROSS) as i32 * tile_size, (index / FAR_MAPS_ACROSS) as i32 * tile_size);
        let gl = unsafe { get_internal_gl() };
        gl.quad_context.apply_viewport(x, y, tile_size, tile_size);
        // (the scissor keeps the clearing to the map's square)
        gl.quad_context.apply_scissor_rect(x, y, tile_size, tile_size);
        gl.quad_context.clear(None, Some(1.0), None);
        let clip = self.shadows.far.clip(index);
        self.frustum = Frustum::new(clip * Mat4::from_translation(-self.camera_position));
        // (it outlasts the frame, and the fog may have drawn back by the next)
        self.cast(Casting { clip, ground: false, fixture: [0.0; 4], sight: f32::INFINITY });
    }

    /// `draw` draws casters as `casting` says from now on.
    fn cast(&self, casting: Casting) {
        self.casting.set(Some(casting));
        self.shadows.draw_uniforms.forget();
    }

    /// Whether the ground layers drawn from now on cast shadows (the ground itself does; the
    /// layers draped over it do not).
    pub fn set_ground_casts(&self, ground: bool) {
        if let Some(casting) = self.casting.get() {
            self.cast(Casting { ground, ..casting });
        }
    }

    /// Fills in the chosen lights for the scene shader, and with `draw` starts the pass that draws
    /// their shadow maps (see `begin_lights`).
    pub(super) fn begin_light_shadows(&mut self, draw: bool) {
        let camera = self.camera_position;
        self.scene_lights.lights[0] = self.chosen_lights.len() as f32;
        self.scene_lights.lights[1] = 1.0 / LIGHT_ATLAS_SIZE as f32;
        for (index, chosen) in self.chosen_lights.iter().enumerate() {
            let light = &chosen.light;
            let [red, green, blue] = light.color.map(|channel| channel * chosen.weight);
            // (no square: a side of 0)
            let (x, y, size) = chosen.square.map_or((0, 0, 0), square);
            let atlas = LIGHT_ATLAS_SIZE as f32;
            *self.light_data.row(index) = [
                (light.position - camera).extend(light.range).to_array(),
                [red, green, blue, size as f32 / atlas],
                light.direction.extend(chosen.cone.cosine).to_array(),
                [light.falloff * light.falloff, chosen.cone.tan_half_view, x as f32 / atlas, y as f32 / atlas],
            ];
        }
        self.light_data.set_reaches(self.chosen_lights.iter().map(|chosen| (chosen.light.position.distance(camera), chosen.light.range)));
        let mut gl = unsafe { get_internal_gl() };
        gl.flush();
        self.light_data.upload(self.chosen_lights.len());
        if !draw {
            return;
        }
        let context = gl.quad_context;
        begin_depth_pass(context, self.shadows.light_pass, false);
        context.apply_pipeline(&self.shadows.pipeline);
    }

    /// Draws into the shadow map of the chosen light `index` from now on (cleared): `draw` draws
    /// shadow casters, and `is_visible` culls against the light's view.
    pub fn begin_light(&mut self, index: usize) {
        let Some(chosen) = self.chosen_lights.get(index) else { return };
        let Some(held) = chosen.square else { return };
        let (x, y, size) = square(held);
        let (x, y, size) = (x as i32, y as i32, size as i32);
        let gl = unsafe { get_internal_gl() };
        gl.quad_context.apply_viewport(x, y, size, size);
        // (the scissor keeps the clearing to the square)
        gl.quad_context.apply_scissor_rect(x, y, size, size);
        gl.quad_context.clear(None, Some(1.0), None);
        let clip = light_clip(&chosen.light, self.camera_position);
        self.frustum = Frustum::new(clip * Mat4::from_translation(-self.camera_position));
        let fixture = (chosen.light.position - self.camera_position).extend(FIXTURE_REACH).to_array();
        self.cast(Casting { clip, ground: false, fixture, sight: self.fog_end });
    }

    /// Ends the shadow pass: `is_visible` culls against the camera's view again.
    pub fn end_shadows(&mut self) {
        self.casting.set(None);
        self.frustum = Frustum::new(self.camera_view_projection);
        let gl = unsafe { get_internal_gl() };
        gl.quad_context.end_render_pass();
    }

    /// Draws the mesh with the buffers `bindings` (moved by `model`) into the shadow map being drawn.
    pub(super) fn draw_caster(&self, casting: Casting, bindings: &Bindings, index_count: i32, model: Mat4) {
        let gl = unsafe { get_internal_gl() };
        let context = gl.quad_context;
        context.apply_bindings(bindings);
        let per_draw = PerDraw { model, tint: [0.0; 4], surface: [0.0; 4] };
        self.shadows.draw_uniforms.set(per_draw, || {
            let uniforms = ShadowUniforms { model, light_clip: casting.clip, origin: self.camera_position.extend(0.0).to_array(), options: [casting.ground as i32 as f32, 0.0, 0.0, 0.0], fixture: casting.fixture };
            context.apply_uniforms(UniformsSource::table(&uniforms));
        });
        context.draw(0, index_count, 1);
    }
}
