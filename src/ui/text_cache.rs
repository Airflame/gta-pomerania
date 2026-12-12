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

use crate::render::{SPRITE_FRAGMENT, SPRITE_VERTEX};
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
/// A spare texture is reused for a picture of up to this many times fewer pixels.
const MAX_SPARE_OVERSIZE: u32 = 8;
/// Spare textures made up front, so the first frames do not stall: (count, width, height).
const PREPARED: [(usize, u32, u32); 3] = [(8, 160, 64), (8, 384, 96), (4, 640, 128)];
/// Sub-pixel offsets are told apart in steps of 1 / this of a pixel.
const SUBPIXEL_STEPS: f32 = 64.0;
/// Margin around a picture for the texture filtering, in pixels.
const FILTER_MARGIN: i32 = 2;
const TRANSPARENT: Color = Color::new(0.0, 0.0, 0.0, 0.0);

/// A material drawing with macroquad's sprite shader and these blend states.
fn material(color: BlendState, alpha: BlendState) -> Material {
    let params = MaterialParams {
        pipeline_params: PipelineParams { color_blend: Some(color), alpha_blend: Some(alpha), ..Default::default() },
        ..Default::default()
    };
    load_material(ShaderSource::Glsl { vertex: SPRITE_VERTEX, fragment: SPRITE_FRAGMENT }, params).unwrap_or_else(|error| panic!("text cache shader: {error:?}"))
}

/// A transparent texture to draw into. (It is cleared right away, which makes the driver set it
/// up now rather than at its first use.)
fn new_target(width: u32, height: u32) -> RenderTarget {
    let target = render_target(width, height);
    target.texture.set_filter(FilterMode::Nearest);
    set_camera(&Camera2D { render_target: Some(target.clone()), ..Default::default() });
    clear_background(TRANSPARENT);
    set_default_camera();
    target
}

/// Size of the screen in physical pixels.
fn screen_pixels() -> (f32, f32) {
    let dpi = screen_dpi_scale();
    ((screen_width() * dpi).round(), (screen_height() * dpi).round())
}

/// Size of a texture in pixels.
fn texture_size(target: &RenderTarget) -> (f32, f32) {
    (target.texture.width(), target.texture.height())
}

/// Hash of anything that identifies what a cached picture shows.
pub fn key(what: impl Hash) -> u64 {
    let mut hasher = DefaultHasher::new();
    what.hash(&mut hasher);
    hasher.finish()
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
        let over = |source| BlendState::new(Equation::Add, source, BlendFactor::OneMinusValue(BlendValue::SourceAlpha));
        TextCache {
            accumulate: material(over(BlendFactor::Value(BlendValue::SourceAlpha)), over(BlendFactor::One)),
            composite: material(over(BlendFactor::One), over(BlendFactor::One)),
            entries: HashMap::new(),
            spare: PREPARED.iter().flat_map(|&(count, width, height)| (0..count).map(move |_| new_target(width, height))).collect(),
            frame: 0,
            layer: None,
        }
    }

    /// Call once per frame: forgets the strings that are no longer drawn.
    pub fn end_frame(&mut self) {
        self.frame += 1;
        let frame = self.frame;
        let spare = &mut self.spare;
        self.entries.retain(|_, entry| {
            let keep = frame - entry.last_used <= MAX_IDLE_FRAMES;
            if !keep && spare.len() < MAX_SPARE {
                spare.push(entry.target.clone());
            }
            keep
        });
    }

    /// Draws the picture `what` whose origin is at `(x, y)` (logical pixels). On a cache miss
    /// `render(x, y)` draws it with ordinary macroquad calls; `bounds` (relative to the origin)
    /// must enclose everything it draws.
    pub fn draw(&mut self, what: u64, x: f32, y: f32, bounds: Rect, render: impl FnOnce(f32, f32)) {
        let dpi = screen_dpi_scale();
        let (pixel_x, pixel_y) = (x * dpi, y * dpi);
        let subpixel = (pixel_x - pixel_x.floor(), pixel_y - pixel_y.floor());
        // the same text at another sub-pixel offset is another picture
        let id = key((what, (subpixel.0 * SUBPIXEL_STEPS) as u8, (subpixel.1 * SUBPIXEL_STEPS) as u8));
        if !self.entries.contains_key(&id) {
            let entry = self.render(dpi, subpixel, bounds, render);
            self.entries.insert(id, entry);
        }
        let entry = self.entries.get_mut(&id).expect("just inserted");
        entry.last_used = self.frame;
        let (width, height) = (entry.size.0 as f32, entry.size.1 as f32);
        gl_use_material(&self.composite);
        draw_texture_ex(
            &entry.target.texture,
            (pixel_x.floor() + entry.offset.0 as f32) / dpi,
            (pixel_y.floor() + entry.offset.1 as f32) / dpi,
            WHITE,
            DrawTextureParams { dest_size: Some(vec2(width / dpi, height / dpi)), source: Some(Rect::new(0.0, 0.0, width, height)), ..Default::default() },
        );
        gl_use_default_material();
    }

    /// Draws a picture into a texture: `subpixel` is where the origin falls in its pixel.
    fn render(&mut self, dpi: f32, subpixel: (f32, f32), bounds: Rect, render: impl FnOnce(f32, f32)) -> Entry {
        // pixels covered, relative to the pixel the origin falls in, with a margin for filtering
        let left = (bounds.x * dpi + subpixel.0).floor() as i32 - FILTER_MARGIN;
        let top = (bounds.y * dpi + subpixel.1).floor() as i32 - FILTER_MARGIN;
        let right = ((bounds.x + bounds.w) * dpi + subpixel.0).ceil() as i32 + FILTER_MARGIN;
        let bottom = ((bounds.y + bounds.h) * dpi + subpixel.1).ceil() as i32 + FILTER_MARGIN;
        let size = ((right - left).max(1) as u32, (bottom - top).max(1) as u32);
        let target = self.target(size);
        let (texture_width, texture_height) = texture_size(&target);
        set_camera(&Camera2D {
            target: vec2(texture_width / dpi * 0.5, texture_height / dpi * 0.5),
            zoom: vec2(2.0 * dpi / texture_width, 2.0 * dpi / texture_height),
            render_target: Some(target.clone()),
            ..Default::default()
        });
        clear_background(TRANSPARENT);
        gl_use_material(&self.accumulate);
        render((subpixel.0 - left as f32) / dpi, (subpixel.1 - top as f32) / dpi);
        gl_use_default_material();
        set_default_camera();
        Entry { target, size, offset: (left, top), last_used: self.frame }
    }

    /// Does the full-screen layer show `what` (at the current screen size)?
    pub fn layer_is(&self, what: u64) -> bool {
        self.layer.as_ref().is_some_and(|(target, shown)| *shown == what && texture_size(target) == screen_pixels())
    }

    /// Draws a full-screen layer that shows `what`; `render` draws it (in screen coordinates)
    /// when it has changed.
    pub fn draw_layer(&mut self, what: u64, render: impl FnOnce()) {
        let (screen_w, screen_h) = (screen_width(), screen_height());
        if !self.layer_is(what) {
            let (width, height) = screen_pixels();
            let target = match self.layer.take() {
                Some((target, _)) if texture_size(&target) == (width, height) => target,
                _ => new_target(width as u32, height as u32),
            };
            set_camera(&Camera2D {
                target: vec2(screen_w * 0.5, screen_h * 0.5),
                zoom: vec2(2.0 / screen_w, 2.0 / screen_h),
                render_target: Some(target.clone()),
                ..Default::default()
            });
            clear_background(TRANSPARENT);
            gl_use_material(&self.accumulate);
            render();
            gl_use_default_material();
            set_default_camera();
            self.layer = Some((target, what));
        }
        let Some((target, _)) = &self.layer else { return };
        gl_use_material(&self.composite);
        draw_texture_ex(&target.texture, 0.0, 0.0, WHITE, DrawTextureParams { dest_size: Some(vec2(screen_w, screen_h)), ..Default::default() });
        gl_use_default_material();
    }

    /// A texture of at least `size` pixels: a spare one if it is not much too large.
    fn target(&mut self, size: (u32, u32)) -> RenderTarget {
        let fits = |target: &RenderTarget| {
            let (width, height) = (target.texture.width() as u32, target.texture.height() as u32);
            width >= size.0 && height >= size.1 && width * height <= MAX_SPARE_OVERSIZE * size.0.max(SIZE_STEP) * size.1.max(SIZE_STEP)
        };
        if let Some(index) = self.spare.iter().position(fits) {
            return self.spare.swap_remove(index);
        }
        let round_up = |pixels: u32| pixels.div_ceil(SIZE_STEP) * SIZE_STEP;
        new_target(round_up(size.0), round_up(size.1))
    }
}
