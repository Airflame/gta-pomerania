//! The chosen lights' data for the scene and water shaders: a float texture with four texels per
//! light, `LIGHTS_PER_ROW` lights to a row (see `lights.glsl`), uploaded once a frame. As uniforms
//! it would be set again with every draw, and too many lights would not fit.
//!
//! The rows after the lights hold the bins: the distance from the camera is cut into bins, and
//! each tells which lights reach into it (the first and the last of them, the lights being in the
//! order of their distance). Of the lights its tile lists (see `light_tiles`) a pixel needs only
//! those its bin spans, however many stand before and behind it.

use super::lights::MAX_LIGHTS;
use macroquad::miniquad::{gl, RawId, TextureId};

/// The texels per light, and the lights to a row of the texture (keep in sync with `lights.glsl`).
pub const FIELDS: usize = 4;
const LIGHTS_PER_ROW: usize = 64;
const ROWS: usize = MAX_LIGHTS / LIGHTS_PER_ROW;
const _: () = assert!(MAX_LIGHTS.is_multiple_of(LIGHTS_PER_ROW), "the lights fill whole rows");
const ROW_TEXELS: usize = FIELDS * LIGHTS_PER_ROW;
/// The bins: how many, and how long each is, m (the last goes on without end); keep in sync with
/// `lights.glsl`.
const BINS: usize = 2048;
const BIN_LENGTH: f32 = 2.0;
const BIN_ROWS: usize = BINS / ROW_TEXELS;
const _: () = assert!(BINS.is_multiple_of(ROW_TEXELS), "the bins fill whole rows");
/// A light counts as reaching this much further than it does (for the rounding in the shader), m.
const BIN_MARGIN: f32 = 0.1;
/// The bin no light reaches into: its first light comes after its last.
const EMPTY_BIN: [f32; 4] = [MAX_LIGHTS as f32, -1.0, 0.0, 0.0];
/// `glGetIntegerv`'s names for the texture unit in use and its 2D texture (not in miniquad's
/// bindings).
const GL_ACTIVE_TEXTURE: gl::GLenum = 0x84E0;
const GL_TEXTURE_BINDING_2D: gl::GLenum = 0x8069;

/// The lights' texture, and its texels on the CPU. Per light, as `lights.glsl` reads them:
/// 0: xyz: where it is relative to the camera, w: its range (m);
/// 1: rgb: its colour times its brightness and weight, w: the side of its square of the light
/// atlas (a share of the atlas's side);
/// 2: xyz: the middle of its cone, w: the cosine of half the cone's angle;
/// 3: x: the square of its falloff, y: the tangent of half the angle its shadow map sees, zw: the
/// corner of its square of the light atlas (shares of the atlas's side).
/// And per bin: x: the first light that reaches into it, y: the last.
pub(super) struct LightData {
    texture: gl::GLuint,
    lights: Vec<[[f32; 4]; FIELDS]>,
    bins: Vec<[f32; 4]>,
}

/// The bins of lights given as their distance from the camera and their range (m), in order.
fn bins(reaches: impl Iterator<Item = (f32, f32)>) -> Vec<[f32; 4]> {
    let mut bins = vec![EMPTY_BIN; BINS];
    // (a negative distance casts to bin 0, one past the bins to the last)
    let bin = |distance: f32| ((distance / BIN_LENGTH) as usize).min(BINS - 1);
    for (index, (distance, range)) in reaches.enumerate() {
        let reach = range + BIN_MARGIN;
        for [first, last, ..] in &mut bins[bin(distance - reach)..=bin(distance + reach)] {
            *first = first.min(index as f32);
            *last = index as f32;
        }
    }
    bins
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
        let (lights, bins) = (vec![[[0.0; 4]; FIELDS]; MAX_LIGHTS], vec![EMPTY_BIN; BINS]);
        // SAFETY: a new texture name, on the thread that owns the context
        unsafe { gl::glGenTextures(1, &mut texture) };
        with_texture_bound(texture, || {
            // SAFETY: the texture is bound, and filled in by `upload` before it is read
            unsafe {
                for (name, value) in [(gl::GL_TEXTURE_MIN_FILTER, gl::GL_NEAREST), (gl::GL_TEXTURE_MAG_FILTER, gl::GL_NEAREST), (gl::GL_TEXTURE_WRAP_S, gl::GL_CLAMP_TO_EDGE), (gl::GL_TEXTURE_WRAP_T, gl::GL_CLAMP_TO_EDGE)] {
                    gl::glTexParameteri(gl::GL_TEXTURE_2D, name, value as gl::GLint);
                }
                gl::glTexImage2D(gl::GL_TEXTURE_2D, 0, gl::GL_RGBA32F as gl::GLint, ROW_TEXELS as gl::GLsizei, (ROWS + BIN_ROWS) as gl::GLsizei, 0, gl::GL_RGBA, gl::GL_FLOAT, std::ptr::null());
            }
        });
        LightData { texture, lights, bins }
    }

    pub fn texture(&self) -> TextureId {
        TextureId::from_raw_id(RawId::OpenGl(self.texture))
    }

    /// The texels of light `index`, to fill in (see `LightData`).
    pub fn row(&mut self, index: usize) -> &mut [[f32; 4]; FIELDS] {
        &mut self.lights[index]
    }

    /// Sorts the lights into the bins, given as their distance from the camera and their range (m),
    /// in their order.
    pub fn set_reaches(&mut self, reaches: impl Iterator<Item = (f32, f32)>) {
        self.bins = bins(reaches);
    }

    /// Uploads the rows of the texture that hold the first `count` lights, and the bins.
    pub fn upload(&self, count: usize) {
        let rows = count.min(MAX_LIGHTS).div_ceil(LIGHTS_PER_ROW);
        if rows == 0 {
            return;
        }
        with_texture_bound(self.texture, || {
            // SAFETY: the texture is bound; `rows` rows of it are in `lights`, `BIN_ROWS` in `bins`
            unsafe {
                gl::glTexSubImage2D(gl::GL_TEXTURE_2D, 0, 0, 0, ROW_TEXELS as gl::GLsizei, rows as gl::GLsizei, gl::GL_RGBA, gl::GL_FLOAT, self.lights.as_ptr() as *const _);
                gl::glTexSubImage2D(gl::GL_TEXTURE_2D, 0, 0, ROWS as gl::GLint, ROW_TEXELS as gl::GLsizei, BIN_ROWS as gl::GLsizei, gl::GL_RGBA, gl::GL_FLOAT, self.bins.as_ptr() as *const _);
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_bin_spans_the_lights_that_reach_into_it() {
        // at 1 m (round the camera), 50 m, 52 m, and past the last bin
        let bins = bins([(1.0, 10.0), (50.0, 10.0), (52.0, 3.0), (9000.0, 10.0)].into_iter());
        let at = |distance: f32| (bins[(distance / BIN_LENGTH) as usize][0], bins[(distance / BIN_LENGTH) as usize][1]);
        assert_eq!(at(0.0), (0.0, 0.0));
        assert_eq!(at(45.0), (1.0, 1.0));
        assert_eq!(at(51.0), (1.0, 2.0));
        assert!(at(30.0).0 > at(30.0).1, "no light reaches there");
        assert_eq!(bins[BINS - 1][..2], [3.0, 3.0]);
    }
}
