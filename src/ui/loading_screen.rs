//! The loading screen: a collage of redrawn photos of Koszalin and the coast (built by
//! `tools/loading_art`), the logo in the bottom-left corner and the status text in the
//! bottom-right one. The title menu is drawn over it too.

use super::fonts::{ascii, Fonts};
use super::neon::{glow_text, logo, CYAN, LAVENDER};
use macroquad::prelude::*;

/// The layout is made for a screen this tall, and scaled with it.
const DESIGN_HEIGHT: f32 = 900.0;
/// A dark band along the bottom behind the logo and the text, from this share of the screen's
/// height down, darkening to this alpha.
const BAND_TOP_SHARE: f32 = 0.6;
const BAND_COLOR: (f32, f32, f32) = (0.06, 0.01, 0.11);
const BAND_ALPHA: f32 = 0.88;
/// The start of the logo's baseline, from the bottom-left corner, and its scale.
const LOGO_INSET: f32 = 44.0;
const LOGO_ABOVE_BOTTOM: f32 = 54.0;
const LOGO_SCALE: f32 = 2.0;
/// The status lines: the size of the first one and of the others; the last one's baseline above
/// the bottom; the inset from the right; the line spacing as a share of the size.
const FIRST_LINE_SIZE: f32 = 30.0;
const LINE_SIZE: f32 = 22.0;
const TEXT_ABOVE_BOTTOM: f32 = 58.0;
const TEXT_INSET: f32 = 48.0;
const LINE_SPACING: f32 = 1.5;

pub struct LoadingScreen {
    art: Texture2D,
    /// loaded first, for the loading screen; the HUD shares them
    pub fonts: Fonts,
}

impl LoadingScreen {
    pub fn new() -> LoadingScreen {
        let art = Texture2D::from_file_with_format(include_bytes!("../../assets/loading.png"), Some(ImageFormat::Png));
        art.set_filter(FilterMode::Linear);
        LoadingScreen { art, fonts: Fonts::load() }
    }

    /// Shows the screen with these status `lines` (the first one larger) for a frame.
    pub async fn show(&self, lines: &[&str]) {
        self.draw(lines);
        next_frame().await;
    }

    /// Draws the screen with these status `lines` (the first one larger), without presenting it.
    pub fn draw(&self, lines: &[&str]) {
        let (screen_w, screen_h) = (screen_width(), screen_height());
        clear_background(BLACK);
        // cover the window, cropping the art evenly on the sides that do not fit
        let (art_w, art_h) = (self.art.width(), self.art.height());
        let cover = (screen_w / art_w).max(screen_h / art_h);
        let size = vec2(art_w * cover, art_h * cover);
        draw_texture_ex(&self.art, (screen_w - size.x) * 0.5, (screen_h - size.y) * 0.5, WHITE, DrawTextureParams { dest_size: Some(size), ..Default::default() });
        // dark band along the bottom behind the logo and the text
        let band = |alpha: f32| Color::new(BAND_COLOR.0, BAND_COLOR.1, BAND_COLOR.2, alpha);
        let top = screen_h * BAND_TOP_SHARE;
        let vertices = vec![
            Vertex::new(0.0, top, 0.0, 0.0, 0.0, band(0.0)),
            Vertex::new(screen_w, top, 0.0, 0.0, 0.0, band(0.0)),
            Vertex::new(screen_w, screen_h, 0.0, 0.0, 0.0, band(BAND_ALPHA)),
            Vertex::new(0.0, screen_h, 0.0, 0.0, 0.0, band(BAND_ALPHA)),
        ];
        draw_mesh(&Mesh { vertices, indices: vec![0, 1, 2, 0, 2, 3], texture: None });

        let scale = screen_h / DESIGN_HEIGHT;
        let font = self.fonts.font.as_ref();
        logo(font, self.fonts.title_font.as_ref(), LOGO_INSET * scale, screen_h - LOGO_ABOVE_BOTTOM * scale, LOGO_SCALE * scale);
        let mut baseline = screen_h - TEXT_ABOVE_BOTTOM * scale;
        for (index, line) in lines.iter().enumerate().rev() {
            let line = if font.is_some() { line.to_string() } else { ascii(line) };
            let size = if index == 0 { FIRST_LINE_SIZE * scale } else { LINE_SIZE * scale };
            let width = measure_text(&line, font, size as u16, 1.0).width;
            glow_text(&line, screen_w - width - TEXT_INSET * scale, baseline, size, if index == 0 { CYAN } else { LAVENDER }, font);
            baseline -= size * LINE_SPACING;
        }
    }
}
