//! The HUD: text in the HUD and logo fonts (drawn through the `TextCache`) and the map it
//! shows (see `map`).

use super::fonts::{ascii, Fonts};
use super::map::Map;
use super::neon::{color_bits, glow_bounds, glow_text, CYAN, GLYPH_OVERHANG_SHARE, LOGO_GTA_OFFSET, LOGO_GTA_SIZE, LOGO_TITLE_SIZE, PINK};
use super::text_cache::{key, TextCache};
use crate::render::Renderer;
use crate::world::World;
use macroquad::prelude::*;

/// Drop shadow under plain text: its offset and its alpha (times the text's).
const TEXT_SHADOW_OFFSET: f32 = 2.0;
const TEXT_SHADOW_ALPHA: f32 = 0.85;
/// Room around plain text for its shadow and descenders, in pixels.
const TEXT_SHADOW_MARGIN: f32 = 2.0;
const TEXT_DESCENT_MARGIN: f32 = 6.0;

pub struct Hud {
    pub map: Map,
    pub font: Option<Font>,
    /// script font for the logo
    pub title_font: Option<Font>,
    /// HUD strings drawn as single textures (see `text_cache`)
    pub(super) cache: TextCache,
}

impl Hud {
    pub fn new(world: &World, renderer: &Renderer, fonts: Fonts) -> Hud {
        let map = Map::new(world, renderer);
        let Fonts { font, title_font } = fonts;
        Hud { map, font, title_font, cache: TextCache::new() }
    }

    /// Must be called once per frame (drops cached strings that are no longer shown).
    pub fn end_frame(&mut self) {
        self.cache.end_frame();
    }

    /// Plain HUD text with a drop shadow.
    pub fn text(&mut self, text: &str, x: f32, y: f32, size: f32, color: Color) {
        let text = self.displayable(text);
        let font = self.font.as_ref();
        let dimensions = measure_text(&text, font, size as u16, 1.0);
        let bounds = Rect::new(
            -size * GLYPH_OVERHANG_SHARE,
            -dimensions.offset_y - TEXT_SHADOW_MARGIN,
            dimensions.width + size * (2.0 * GLYPH_OVERHANG_SHARE) + TEXT_SHADOW_MARGIN,
            dimensions.height + TEXT_DESCENT_MARGIN,
        );
        self.cache.draw(key(("text", &text, size.to_bits(), color_bits(color))), x, y, bounds, |x, y| {
            let params = TextParams { font, font_size: size as u16, color: Color::new(0.0, 0.0, 0.0, color.a * TEXT_SHADOW_ALPHA), ..Default::default() };
            draw_text_ex(&text, x + TEXT_SHADOW_OFFSET, y + TEXT_SHADOW_OFFSET, params.clone());
            draw_text_ex(&text, x, y, TextParams { color, ..params });
        });
    }

    /// Neon-glow HUD text.
    pub fn neon(&mut self, text: &str, x: f32, y: f32, size: f32, color: Color) {
        let text = self.displayable(text);
        self.glow(&text, x, y, size, color, false);
    }

    /// Neon text ending at `right`.
    pub fn neon_right(&mut self, text: &str, right: f32, y: f32, size: f32, color: Color) {
        let width = self.measure(text, size);
        self.neon(text, right - width, y, size, color);
    }

    /// The game logo; `(x, y)` is the start of the baseline of "Pomerania" (scale 1: the HUD size).
    pub fn logo(&mut self, x: f32, y: f32, scale: f32) {
        self.glow("GTA", x + LOGO_GTA_OFFSET.x * scale, y + LOGO_GTA_OFFSET.y * scale, LOGO_GTA_SIZE * scale, CYAN, false);
        self.glow("Pomerania", x, y, LOGO_TITLE_SIZE * scale, PINK, true);
    }

    /// Neon text in the script logo font (falls back to the HUD font).
    pub fn neon_title(&mut self, text: &str, x: f32, y: f32, size: f32, color: Color) {
        let text = if self.title_font.is_some() { text.to_string() } else { self.displayable(text) };
        self.glow(&text, x, y, size, color, true);
    }

    /// `glow_text` through the cache, in the HUD or (`title`) the logo font.
    fn glow(&mut self, text: &str, x: f32, y: f32, size: f32, color: Color, title: bool) {
        let font = if title { self.title_font.as_ref().or(self.font.as_ref()) } else { self.font.as_ref() };
        let bounds = glow_bounds(text, size, font);
        self.cache.draw(key(("glow", text, size.to_bits(), color_bits(color), title)), x, y, bounds, |x, y| glow_text(text, x, y, size, color, font));
    }

    /// The text as the HUD font can show it (Polish letters need a loaded font).
    pub(super) fn displayable(&self, text: &str) -> String {
        if self.font.is_some() { text.to_string() } else { ascii(text) }
    }

    /// Width of text in the HUD font.
    pub fn measure(&self, text: &str, size: f32) -> f32 {
        measure_text(self.displayable(text), self.font.as_ref(), size as u16, 1.0).width
    }

    /// Width of text in the logo font.
    pub fn measure_title(&self, text: &str, size: f32) -> f32 {
        match &self.title_font {
            Some(font) => measure_text(text, Some(font), size as u16, 1.0).width,
            None => self.measure(text, size),
        }
    }
}
