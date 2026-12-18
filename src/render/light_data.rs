//! The chosen lights' data for the scene and water shaders: a float texture with four texels per
//! light, `LIGHTS_PER_ROW` lights to a row (see `lights.glsl`), uploaded once a frame. As uniforms
//! it would be set again with every draw, and too many lights would not fit.

use super::lights::MAX_LIGHTS;
use macroquad::miniquad::{gl, RawId, TextureId};

/// The texels per light, and the lights to a row of the texture (keep in sync with `lights.glsl`).
pub const FIELDS: usize = 4;
const LIGHTS_PER_ROW: usize = 64;
const ROWS: usize = MAX_LIGHTS / LIGHTS_PER_ROW;
const _: () = assert!(MAX_LIGHTS.is_multiple_of(LIGHTS_PER_ROW), "the lights fill whole rows");
/// `glGetIntegerv`'s names for the texture unit in use and its 2D texture (not in miniquad's
/// bindings).
const GL_ACTIVE_TEXTURE: gl::GLenum = 0x84E0;
const GL_TEXTURE_BINDING_2D: gl::GLenum = 0x8069;

/// The lights' texture, and its texels on the CPU: per light, as `lights.glsl` reads them:
/// 0: xyz: where it is relative to the camera, w: its range (m);
/// 1: rgb: its colour times its brightness and weight, w: the side of its square of the light
/// atlas (a share of the atlas's side);
/// 2: xyz: the middle of its cone, w: the cosine of half the cone's angle;
/// 3: x: the square of its falloff, y: the tangent of half the angle its shadow map sees, zw: the
/// corner of its square of the light atlas (shares of the atlas's side).
pub(super) struct LightData {
    texture: gl::GLuint,
    lights: Vec<[[f32; 4]; FIELDS]>,
}

/// Runs `action` with a texture bound, and binds back what was bound before (miniquad keeps
/// track of the bindings itself, and would not bind its own again).
fn with_texture_bound(texture: gl::GLuint, action: impl FnOnce()) {
    let mut unit: gl::GLint = 0;
    let mut bound: gl::GLint = 0;
    // SAFETY: plain GL state queries and changes on the thread that owns the context
    unsafe {
        gl::glGetIntegerv(GL_ACTIVE_TEXTURE, &mut unit);
        gl::glGetIntegerv(GL_TEXTURE_BINDING_2D, &mut bound);
        gl::glBindTexture(gl::GL_TEXTURE_2D, texture);
    }
    action();
    // SAFETY: as above
    unsafe {
        gl::glActiveTexture(unit as gl::GLenum);
        gl::glBindTexture(gl::GL_TEXTURE_2D, bound as gl::GLuint);
    }
}

impl LightData {
    pub fn new() -> LightData {
        let mut texture: gl::GLuint = 0;
        let lights = vec![[[0.0; 4]; FIELDS]; MAX_LIGHTS];
        // SAFETY: a new texture name, on the thread that owns the context
        unsafe { gl::glGenTextures(1, &mut texture) };
        with_texture_bound(texture, || {
            // SAFETY: the texture is bound; `lights` holds FIELDS × MAX_LIGHTS RGBA float texels
            unsafe {
                for (name, value) in [(gl::GL_TEXTURE_MIN_FILTER, gl::GL_NEAREST), (gl::GL_TEXTURE_MAG_FILTER, gl::GL_NEAREST), (gl::GL_TEXTURE_WRAP_S, gl::GL_CLAMP_TO_EDGE), (gl::GL_TEXTURE_WRAP_T, gl::GL_CLAMP_TO_EDGE)] {
                    gl::glTexParameteri(gl::GL_TEXTURE_2D, name, value as gl::GLint);
                }
                gl::glTexImage2D(gl::GL_TEXTURE_2D, 0, gl::GL_RGBA32F as gl::GLint, (FIELDS * LIGHTS_PER_ROW) as gl::GLsizei, ROWS as gl::GLsizei, 0, gl::GL_RGBA, gl::GL_FLOAT, lights.as_ptr() as *const _);
            }
        });
        LightData { texture, lights }
    }

    pub fn texture(&self) -> TextureId {
        TextureId::from_raw_id(RawId::OpenGl(self.texture))
    }

    /// The texels of light `index`, to fill in (see `LightData`).
    pub fn row(&mut self, index: usize) -> &mut [[f32; 4]; FIELDS] {
        &mut self.lights[index]
    }

    /// Uploads the rows of the texture that hold the first `count` lights.
    pub fn upload(&self, count: usize) {
        let rows = count.min(MAX_LIGHTS).div_ceil(LIGHTS_PER_ROW);
        if rows == 0 {
            return;
        }
        with_texture_bound(self.texture, || {
            // SAFETY: the texture is bound and `rows` rows of it are in `lights`
            unsafe { gl::glTexSubImage2D(gl::GL_TEXTURE_2D, 0, 0, 0, (FIELDS * LIGHTS_PER_ROW) as gl::GLsizei, rows as gl::GLsizei, gl::GL_RGBA, gl::GL_FLOAT, self.lights.as_ptr() as *const _) };
        });
    }
}
