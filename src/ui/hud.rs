//! The HUD: text in its fonts (drawn through the `TextCache`) and the map it shows (see `map`).

use super::fonts::{ascii, Fonts, MapFonts};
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

/// The fonts of the HUD.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Face {
    /// the HUD font
    Hud,
    /// the script font of the logo
    Title,
    /// the districts of the towns on the map
    District,
    /// the lakes and rivers on the map
    Water,
}

pub struct Hud {
    pub map: Map,
    pub font: Option<Font>,
    /// script font for the logo
    pub title_font: Option<Font>,
    pub map_fonts: MapFonts,
    /// HUD strings drawn as single textures (see `text_cache`)
    pub(super) cache: TextCache,
}

impl Hud {
    pub fn new(world: &World, renderer: &Renderer, fonts: Fonts) -> Hud {
        let map = Map::new(world, renderer);
        let Fonts { font, title_font } = fonts;
        Hud { map, font, title_font, map_fonts: MapFonts::load(), cache: TextCache::new() }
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
        self.neon_in(Face::Hud, text, x, y, size, color);
    }

    /// Neon-glow text in a font of the HUD.
    pub fn neon_in(&mut self, face: Face, text: &str, x: f32, y: f32, size: f32, color: Color) {
        let text = self.displayable_in(face, text);
        self.glow(&text, x, y, size, color, face);
    }

    /// Neon text ending at `right`.
    pub fn neon_right(&mut self, text: &str, right: f32, y: f32, size: f32, color: Color) {
        let width = self.measure(text, size);
        self.neon(text, right - width, y, size, color);
    }

    /// Neon text with its middle at `centre`, starting on a whole pixel.
    pub fn neon_centred(&mut self, text: &str, centre: f32, y: f32, size: f32, color: Color) {
        let width = self.measure(text, size);
        self.neon(text, (centre - width * 0.5).round(), y, size, color);
    }

    /// The game logo; `(x, y)` is the start of the baseline of "Pomerania" (scale 1: the HUD size).
    pub fn logo(&mut self, x: f32, y: f32, scale: f32) {
        self.glow("GTA", x + LOGO_GTA_OFFSET.x * scale, y + LOGO_GTA_OFFSET.y * scale, LOGO_GTA_SIZE * scale, CYAN, Face::Hud);
        self.glow("Pomerania", x, y, LOGO_TITLE_SIZE * scale, PINK, Face::Title);
    }

    /// Neon text in the script logo font (falls back to the HUD font).
    pub fn neon_title(&mut self, text: &str, x: f32, y: f32, size: f32, color: Color) {
        self.neon_in(Face::Title, text, x, y, size, color);
    }

    /// `glow_text` through the cache, in the font of `face`.
    fn glow(&mut self, text: &str, x: f32, y: f32, size: f32, color: Color, face: Face) {
        // (a cheap clone: the font's data is shared)
        let font = self.font_of(face).cloned();
        let font = font.as_ref();
        let bounds = glow_bounds(text, size, font);
        self.cache.draw(key(("glow", text, size.to_bits(), color_bits(color), face)), x, y, bounds, |x, y| glow_text(text, x, y, size, color, font));
    }

    /// The font of `face`: the HUD font stands in for any other that did not load (None: the
    /// built-in ASCII font).
    pub fn font_of(&self, face: Face) -> Option<&Font> {
        let own = match face {
            Face::Hud => None,
            Face::Title => self.title_font.as_ref(),
            Face::District => self.map_fonts.district.as_ref(),
            Face::Water => self.map_fonts.water.as_ref(),
        };
        own.or(self.font.as_ref())
    }

    /// The text as the HUD font can show it (Polish letters need a loaded font).
    pub(super) fn displayable(&self, text: &str) -> String {
        self.displayable_in(Face::Hud, text)
    }

    /// The text as the font of `face` can show it.
    pub(super) fn displayable_in(&self, face: Face, text: &str) -> String {
        if self.font_of(face).is_some() { text.to_string() } else { ascii(text) }
    }

    /// Width of text in the HUD font.
    pub fn measure(&self, text: &str, size: f32) -> f32 {
        self.measure_in(Face::Hud, text, size)
    }

    /// Width of text in the font of `face`.
    pub fn measure_in(&self, face: Face, text: &str, size: f32) -> f32 {
        measure_text(self.displayable_in(face, text), self.font_of(face), size as u16, 1.0).width
    }

    /// Width of text in the logo font.
    pub fn measure_title(&self, text: &str, size: f32) -> f32 {
        self.measure_in(Face::Title, text, size)
    }
}
