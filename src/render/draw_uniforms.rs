//! What a shader gets anew with each draw. miniquad sets every uniform of a shader for every draw,
//! and the scene's has dozens, all but a few of which stay the same for a whole pass: with
//! thousands of draws a frame the graphics driver would do little else. So they are all set with
//! the first draw of a pass, and after that only those that differ from the last draw's.

use macroquad::miniquad::{gl, RawId, RenderingBackend, TextureId};
use macroquad::prelude::Mat4;
use std::cell::Cell;
use std::ffi::CStr;

/// `glGetIntegerv`'s name for the program in use (not in miniquad's bindings).
const GL_CURRENT_PROGRAM: gl::GLenum = 0x8B8D;
/// The texture units from here on are the scene shader's own: miniquad uses those below it, and
/// keeps track only of them.
const FIRST_TEXTURE_UNIT: usize = macroquad::miniquad::MAX_SHADERSTAGE_IMAGES;

/// The uniforms that change from draw to draw.
#[derive(Clone, Copy, PartialEq)]
pub(super) struct PerDraw {
    pub model: Mat4,
    pub tint: [f32; 4],
    pub surface: [f32; 4],
}

/// The places of a shader's `PerDraw` uniforms (-1 where it has no such uniform), and what they
/// were set to last.
pub(super) struct DrawUniforms {
    program: gl::GLuint,
    model: gl::GLint,
    tint: gl::GLint,
    surface: gl::GLint,
    /// None: the other uniforms may have changed since the last draw
    last: Cell<Option<PerDraw>>,
}

impl DrawUniforms {
    /// Those of the shader of the pipeline applied last.
    pub fn of_applied_pipeline() -> DrawUniforms {
        let mut program: gl::GLint = 0;
        // SAFETY: a plain GL state query on the thread that owns the context
        unsafe { gl::glGetIntegerv(GL_CURRENT_PROGRAM, &mut program) };
        let program = program as gl::GLuint;
        DrawUniforms { program, model: location(program, c"model"), tint: location(program, c"tint"), surface: location(program, c"surface"), last: Cell::new(None) }
    }

    /// Gives the shader the textures named `names`, in its own units from `FIRST_TEXTURE_UNIT` on
    /// (see `bind_textures`). Call with its pipeline applied.
    pub fn name_textures(&self, names: &[&CStr]) {
        for (index, name) in names.iter().enumerate() {
            // SAFETY: the program is in use, on the thread that owns the context
            unsafe { gl::glUniform1i(location(self.program, name), (FIRST_TEXTURE_UNIT + index) as gl::GLint) };
        }
    }

    /// The other uniforms are about to change: the next draw sets them all.
    pub fn forget(&self) {
        self.last.set(None);
    }

    /// Sets the uniforms for a draw: with `set_all` for the first one since `forget`, else those
    /// of `draw` that have changed.
    pub fn set(&self, draw: PerDraw, set_all: impl FnOnce()) {
        let Some(last) = self.last.replace(Some(draw)) else {
            set_all();
            return;
        };
        // SAFETY: the program is in use (its pipeline is applied before each pass, and `forget`
        // called with it), and each location is of a uniform of that type in it
        unsafe {
            if last.model != draw.model {
                gl::glUniformMatrix4fv(self.model, 1, gl::GL_FALSE as gl::GLboolean, draw.model.as_ref().as_ptr());
            }
            if last.tint != draw.tint && self.tint >= 0 {
                gl::glUniform4fv(self.tint, 1, draw.tint.as_ptr());
            }
            if last.surface != draw.surface && self.surface >= 0 {
                gl::glUniform4fv(self.surface, 1, draw.surface.as_ptr());
            }
        }
    }
}

/// Where the uniform `name` of `program` is (-1: nowhere).
fn location(program: gl::GLuint, name: &CStr) -> gl::GLint {
    // SAFETY: a plain GL query on the thread that owns the context
    unsafe { gl::glGetUniformLocation(program, name.as_ptr()) }
}

/// Binds `textures` to the units of the textures named with `DrawUniforms::name_textures`.
pub(super) fn bind_textures(context: &dyn RenderingBackend, textures: &[TextureId]) {
    // SAFETY: plain GL state changes on the thread that owns the context, in units that miniquad
    // does not use; the first unit is made the active one again, as miniquad leaves it
    unsafe {
        for (index, texture) in textures.iter().enumerate() {
            let RawId::OpenGl(name) = context.texture_raw_id(*texture);
            gl::glActiveTexture(gl::GL_TEXTURE0 + (FIRST_TEXTURE_UNIT + index) as gl::GLenum);
            gl::glBindTexture(gl::GL_TEXTURE_2D, name);
        }
        gl::glActiveTexture(gl::GL_TEXTURE0);
    }
}
