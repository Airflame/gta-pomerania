//! Caching of text that is expensive to draw. Neon HUD text is drawn as many stacked copies (a
//! shadow, a soft halo of sixteen offset copies and a bright core) and macroquad lays out every
//! copy glyph by glyph, which costs about 0.1 ms per string. `TextCache` draws each string once
//! into a texture and then puts that texture on the screen as a single quad.
//!
//! The copies are accumulated in the texture with premultiplied alpha and the texture is
//! composited with the "over" operator, which gives the same picture as drawing the copies
//! straight onto the screen (up to 8-bit rounding). A string is cached together with its
//! sub-pixel offset, so it lands on exactly the same pixels; strings that have not been drawn
//! for a while are dropped and their textures reused.

use macroquad::miniquad::{BlendFactor, BlendState, BlendValue, Equation, PipelineParams};
use macroquad::prelude::*;
use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};

/// Frames a cached string survives without being drawn (numbers that change every frame are
/// thrown away quickly, and their textures reused).
const MAX_IDLE_FRAMES: u64 = 2;
/// Spare textures kept for reuse (creating one takes milliseconds, reusing it microseconds).
const MAX_SPARE: usize = 32;
/// Texture sizes are rounded up to this many pixels, so they fit more strings when reused.
const SIZE_STEP: u32 = 32;
/// Spare textures made up front, so the first frames do not stall: (count, width, height).
const PREPARED: [(usize, u32, u32); 3] = [(8, 160, 64), (8, 384, 96), (4, 640, 128)];

/// Macroquad's own shader for sprites and text: texture times vertex colour.
const VERTEX: &str = r#"#version 100
attribute vec3 position;
attribute vec2 texcoord;
attribute vec4 color0;
varying lowp vec2 uv;
varying lowp vec4 color;
uniform mat4 Model;
uniform mat4 Projection;
void main() {
    gl_Position = Projection * Model * vec4(position, 1);
    color = color0 / 255.0;
    uv = texcoord;
}
"#;

const FRAGMENT: &str = r#"#version 100
varying lowp vec4 color;
varying lowp vec2 uv;
uniform sampler2D Texture;
void main() {
    gl_FragColor = color * texture2D(Texture, uv);
}
"#;

fn material(color: BlendState, alpha: BlendState) -> Material {
    let params = MaterialParams {
        pipeline_params: PipelineParams { color_blend: Some(color), alpha_blend: Some(alpha), ..Default::default() },
        ..Default::default()
    };
    load_material(ShaderSource::Glsl { vertex: VERTEX, fragment: FRAGMENT }, params).unwrap_or_else(|e| panic!("text cache shader: {e:?}"))
}

/// A transparent texture to draw into. (It is cleared right away, which makes the driver set it
/// up now rather than at its first use.)
fn new_target(w: u32, h: u32) -> RenderTarget {
    let target = render_target(w, h);
    target.texture.set_filter(FilterMode::Nearest);
    set_camera(&Camera2D { render_target: Some(target.clone()), ..Default::default() });
    clear_background(Color::new(0.0, 0.0, 0.0, 0.0));
    set_default_camera();
    target
}

/// Size of the screen in physical pixels.
fn screen_pixels() -> (f32, f32) {
    let dpi = screen_dpi_scale();
    ((screen_width() * dpi).round(), (screen_height() * dpi).round())
}

/// Hash of anything that identifies what a cached picture shows.
pub fn key(what: impl Hash) -> u64 {
    let mut h = DefaultHasher::new();
    what.hash(&mut h);
    h.finish()
}

struct Entry {
    target: RenderTarget,
    /// size of the picture in the texture (physical pixels)
    size: (u32, u32),
    /// top-left corner of the picture relative to the pixel the text origin falls in
    offset: (i32, i32),
    last_used: u64,
}

pub struct TextCache {
    /// draws ordinary (straight alpha) sprites into a texture as premultiplied colour
    accumulate: Material,
    /// puts a premultiplied texture over the screen
    composite: Material,
    entries: HashMap<u64, Entry>,
    spare: Vec<RenderTarget>,
    frame: u64,
    /// a full-screen layer and what it shows
    layer: Option<(RenderTarget, u64)>,
}

impl TextCache {
    pub fn new() -> TextCache {
        let over = |src| BlendState::new(Equation::Add, src, BlendFactor::OneMinusValue(BlendValue::SourceAlpha));
        TextCache {
            accumulate: material(over(BlendFactor::Value(BlendValue::SourceAlpha)), over(BlendFactor::One)),
            composite: material(over(BlendFactor::One), over(BlendFactor::One)),
            entries: HashMap::new(),
            spare: PREPARED.iter().flat_map(|&(n, w, h)| (0..n).map(move |_| new_target(w, h))).collect(),
            frame: 0,
            layer: None,
        }
    }

    /// Call once per frame: forgets the strings that are no longer drawn.
    pub fn end_frame(&mut self) {
        self.frame += 1;
        let frame = self.frame;
        let spare = &mut self.spare;
        self.entries.retain(|_, e| {
            let keep = frame - e.last_used <= MAX_IDLE_FRAMES;
            if !keep && spare.len() < MAX_SPARE {
                spare.push(e.target.clone());
            }
            keep
        });
    }

    /// Draws the picture `what` whose origin is at `(x, y)` (logical pixels). On a cache miss
    /// `render(x, y)` draws it with ordinary macroquad calls; `bounds` (relative to the origin)
    /// must enclose everything it draws.
    pub fn draw(&mut self, what: u64, x: f32, y: f32, bounds: Rect, render: impl FnOnce(f32, f32)) {
        let dpi = screen_dpi_scale();
        let (px, py) = (x * dpi, y * dpi);
        let (fx, fy) = (px - px.floor(), py - py.floor());
        // the same text at another sub-pixel offset is another picture
        let id = key((what, (fx * 64.0) as u8, (fy * 64.0) as u8));
        if !self.entries.contains_key(&id) {
            let entry = self.render(dpi, (fx, fy), bounds, render);
            self.entries.insert(id, entry);
        }
        let e = self.entries.get_mut(&id).expect("just inserted");
        e.last_used = self.frame;
        let (w, h) = (e.size.0 as f32, e.size.1 as f32);
        gl_use_material(&self.composite);
        draw_texture_ex(
            &e.target.texture,
            (px.floor() + e.offset.0 as f32) / dpi,
            (py.floor() + e.offset.1 as f32) / dpi,
            WHITE,
            DrawTextureParams { dest_size: Some(vec2(w / dpi, h / dpi)), source: Some(Rect::new(0.0, 0.0, w, h)), ..Default::default() },
        );
        gl_use_default_material();
    }

    fn render(&mut self, dpi: f32, frac: (f32, f32), bounds: Rect, render: impl FnOnce(f32, f32)) -> Entry {
        // pixels covered, relative to the pixel the origin falls in, with a margin for filtering
        let x0 = (bounds.x * dpi + frac.0).floor() as i32 - 2;
        let y0 = (bounds.y * dpi + frac.1).floor() as i32 - 2;
        let x1 = ((bounds.x + bounds.w) * dpi + frac.0).ceil() as i32 + 2;
        let y1 = ((bounds.y + bounds.h) * dpi + frac.1).ceil() as i32 + 2;
        let size = ((x1 - x0).max(1) as u32, (y1 - y0).max(1) as u32);
        let target = self.target(size);
        let (tw, th) = (target.texture.width(), target.texture.height());
        set_camera(&Camera2D {
            target: vec2(tw / dpi * 0.5, th / dpi * 0.5),
            zoom: vec2(2.0 * dpi / tw, 2.0 * dpi / th),
            render_target: Some(target.clone()),
            ..Default::default()
        });
        clear_background(Color::new(0.0, 0.0, 0.0, 0.0));
        gl_use_material(&self.accumulate);
        render((frac.0 - x0 as f32) / dpi, (frac.1 - y0 as f32) / dpi);
        gl_use_default_material();
        set_default_camera();
        Entry { target, size, offset: (x0, y0), last_used: self.frame }
    }

    /// Does the full-screen layer show `what` (at the current screen size)?
    pub fn layer_is(&self, what: u64) -> bool {
        self.layer.as_ref().is_some_and(|(t, k)| *k == what && (t.texture.width(), t.texture.height()) == screen_pixels())
    }

    /// Draws a full-screen layer that shows `what`; `render` draws it (in screen coordinates)
    /// when it has changed.
    pub fn draw_layer(&mut self, what: u64, render: impl FnOnce()) {
        let (sw, sh) = (screen_width(), screen_height());
        if !self.layer_is(what) {
            let (w, h) = screen_pixels();
            let target = match self.layer.take() {
                Some((t, _)) if (t.texture.width(), t.texture.height()) == (w, h) => t,
                _ => new_target(w as u32, h as u32),
            };
            set_camera(&Camera2D { target: vec2(sw * 0.5, sh * 0.5), zoom: vec2(2.0 / sw, 2.0 / sh), render_target: Some(target.clone()), ..Default::default() });
            clear_background(Color::new(0.0, 0.0, 0.0, 0.0));
            gl_use_material(&self.accumulate);
            render();
            gl_use_default_material();
            set_default_camera();
            self.layer = Some((target, what));
        }
        let Some((target, _)) = &self.layer else { return };
        gl_use_material(&self.composite);
        draw_texture_ex(&target.texture, 0.0, 0.0, WHITE, DrawTextureParams { dest_size: Some(vec2(sw, sh)), ..Default::default() });
        gl_use_default_material();
    }

    /// A texture of at least `size` pixels: a spare one if it is not much too large.
    fn target(&mut self, size: (u32, u32)) -> RenderTarget {
        let fits = |t: &RenderTarget| {
            let (w, h) = (t.texture.width() as u32, t.texture.height() as u32);
            w >= size.0 && h >= size.1 && w * h <= 8 * size.0.max(SIZE_STEP) * size.1.max(SIZE_STEP)
        };
        if let Some(i) = self.spare.iter().position(fits) {
            return self.spare.swap_remove(i);
        }
        let round = |v: u32| v.div_ceil(SIZE_STEP) * SIZE_STEP;
        new_target(round(size.0), round(size.1))
    }
}
