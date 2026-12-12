//! The neon look of the interface: the palette, glowing text, neon tubes, the vignette, the logo
//! and the arrows that mark the player on the maps.

use macroquad::prelude::*;
use std::f32::consts::TAU;

pub const PINK: Color = Color::new(1.0, 0.22, 0.68, 1.0);
pub const CYAN: Color = Color::new(0.2, 0.92, 1.0, 1.0);
pub const LAVENDER: Color = Color::new(0.80, 0.70, 1.0, 1.0);
pub const SUNSET: Color = Color::new(1.0, 0.62, 0.25, 1.0);
/// The arrow marking the player on the maps.
pub const PLAYER_ARROW: Color = Color::from_rgba(255, 226, 80, 255);

/// Drop shadow under glowing text: colour (its alpha is multiplied by the text's) and offset.
const GLOW_SHADOW: Color = Color::new(0.04, 0.0, 0.10, 0.55);
const GLOW_SHADOW_OFFSET: Vec2 = Vec2::new(2.0, 2.5);
/// The halo: two rings of copies of the text around it, at a radius that grows with the text
/// size (within limits); the outer ring is further out and fainter.
const HALO_COPIES: usize = 8;
const HALO_RADIUS_SHARE: f32 = 0.07;
const MIN_HALO_RADIUS: f32 = 1.5;
const MAX_HALO_RADIUS: f32 = 4.0;
const OUTER_HALO_SCALE: f32 = 1.6;
const OUTER_HALO_ALPHA: f32 = 0.10;
const INNER_HALO_ALPHA: f32 = 0.20;
/// The bright core of glowing text: this share of its colour plus this much white.
const CORE_COLOR_SHARE: f32 = 0.45;
const CORE_WHITE: f32 = 0.55;
/// Glyphs may overhang their advance by this share of the text size (as in the script font).
pub const GLYPH_OVERHANG_SHARE: f32 = 0.3;
/// Room around the halo for the shadow, in pixels.
const GLOW_BOUNDS_MARGIN: f32 = 3.0;

/// The colour mixed towards white: `color_share` of it plus `white` (with alpha `alpha`).
fn whitened(color: Color, color_share: f32, white: f32, alpha: f32) -> Color {
    Color::new(color.r * color_share + white, color.g * color_share + white, color.b * color_share + white, alpha)
}

/// Radius of the inner ring of the halo around text of this size.
fn halo_radius(size: f32) -> f32 {
    (size * HALO_RADIUS_SHARE).clamp(MIN_HALO_RADIUS, MAX_HALO_RADIUS)
}

/// Text with a neon glow: a soft coloured halo around a near-white core.
pub fn glow_text(text: &str, x: f32, y: f32, size: f32, color: Color, font: Option<&Font>) {
    let shadow = Color { a: GLOW_SHADOW.a * color.a, ..GLOW_SHADOW };
    let params = TextParams { font, font_size: size as u16, color: shadow, ..Default::default() };
    draw_text_ex(text, x + GLOW_SHADOW_OFFSET.x, y + GLOW_SHADOW_OFFSET.y, params.clone());
    let radius = halo_radius(size);
    for (ring_radius, alpha) in [(radius * OUTER_HALO_SCALE, OUTER_HALO_ALPHA), (radius, INNER_HALO_ALPHA)] {
        for copy in 0..HALO_COPIES {
            let angle = copy as f32 / HALO_COPIES as f32 * TAU;
            let halo = Color::new(color.r, color.g, color.b, alpha * color.a);
            draw_text_ex(text, x + angle.cos() * ring_radius, y + angle.sin() * ring_radius, TextParams { color: halo, ..params.clone() });
        }
    }
    let core = whitened(color, CORE_COLOR_SHARE, CORE_WHITE, color.a);
    draw_text_ex(text, x, y, TextParams { color: core, ..params });
}

/// Area around the text origin that `glow_text` draws into (with room for glyphs that
/// overhang their advance).
pub fn glow_bounds(text: &str, size: f32, font: Option<&Font>) -> Rect {
    let dimensions = measure_text(text, font, size as u16, 1.0);
    let halo = halo_radius(size) * OUTER_HALO_SCALE + GLOW_BOUNDS_MARGIN;
    let overhang = size * GLYPH_OVERHANG_SHARE;
    Rect::new(-halo - overhang, -dimensions.offset_y - halo, dimensions.width + 2.0 * (halo + overhang), dimensions.height + 2.0 * halo)
}

/// A colour as hashable bits.
pub fn color_bits(color: Color) -> [u32; 4] {
    [color.r, color.g, color.b, color.a].map(f32::to_bits)
}

/// Rectangle outline drawn as a glowing neon tube: wide faint glows (thickness, alpha) around a
/// thin bright core.
pub fn neon_rect(x: f32, y: f32, width: f32, height: f32, color: Color) {
    const GLOWS: [(f32, f32); 3] = [(9.0, 0.08), (5.0, 0.18), (2.5, 0.5)];
    const CORE_THICKNESS: f32 = 1.5;
    const CORE_COLOR_SHARE: f32 = 0.4;
    const CORE_WHITE: f32 = 0.6;
    for (thickness, alpha) in GLOWS {
        draw_rectangle_lines(x - thickness * 0.5, y - thickness * 0.5, width + thickness, height + thickness, thickness, Color::new(color.r, color.g, color.b, alpha));
    }
    let core_inset = CORE_THICKNESS * 0.5;
    draw_rectangle_lines(x - core_inset, y - core_inset, width + CORE_THICKNESS, height + CORE_THICKNESS, CORE_THICKNESS, whitened(color, CORE_COLOR_SHARE, CORE_WHITE, 1.0));
}

/// Darkened, purple-tinted screen corners: a fan from the clear centre to the edges, darkest in
/// the corners.
pub fn vignette() {
    const TINT: (f32, f32, f32) = (0.10, 0.0, 0.18);
    const CORNER_ALPHA: f32 = 0.62;
    const EDGE_ALPHA: f32 = 0.22;
    let (width, height) = (screen_width(), screen_height());
    let vertex = |x: f32, y: f32, alpha: f32| Vertex::new(x, y, 0.0, 0.0, 0.0, Color::new(TINT.0, TINT.1, TINT.2, alpha));
    let vertices = vec![
        vertex(width * 0.5, height * 0.5, 0.0),
        vertex(0.0, 0.0, CORNER_ALPHA),
        vertex(width * 0.5, 0.0, EDGE_ALPHA),
        vertex(width, 0.0, CORNER_ALPHA),
        vertex(width, height * 0.5, EDGE_ALPHA),
        vertex(width, height, CORNER_ALPHA),
        vertex(width * 0.5, height, EDGE_ALPHA),
        vertex(0.0, height, CORNER_ALPHA),
        vertex(0.0, height * 0.5, EDGE_ALPHA),
    ];
    let rim = vertices.len() as u16 - 1;
    let mut indices = Vec::new();
    for index in 0..rim {
        indices.extend_from_slice(&[0, 1 + index, 1 + (index + 1) % rim]);
    }
    draw_mesh(&Mesh { vertices, indices, texture: None });
}

/// The logo: "GTA" this far from the start of the baseline of "Pomerania" (at scale 1), and the
/// sizes of the two.
pub const LOGO_GTA_OFFSET: Vec2 = Vec2::new(4.0, -52.0);
pub const LOGO_GTA_SIZE: f32 = 26.0;
pub const LOGO_TITLE_SIZE: f32 = 54.0;

/// "GTA" in the HUD font over a neon script "Pomerania", as in the top-left corner of the HUD.
/// `(x, y)` is the start of the baseline of "Pomerania"; scale 1 is the HUD size.
pub fn logo(font: Option<&Font>, title_font: Option<&Font>, x: f32, y: f32, scale: f32) {
    glow_text("GTA", x + LOGO_GTA_OFFSET.x * scale, y + LOGO_GTA_OFFSET.y * scale, LOGO_GTA_SIZE * scale, CYAN, font);
    glow_text("Pomerania", x, y, LOGO_TITLE_SIZE * scale, PINK, title_font.or(font));
}

/// An arrowhead of `size` pointing along `heading` (radians, screen axes), notched at the back.
pub fn arrow(centre: Vec2, heading: f32, size: f32, color: Color) {
    /// The back corners are this share of the size behind the centre and to the sides; the
    /// notch between them this share behind it.
    const BACK: f32 = 0.7;
    const NOTCH: f32 = 0.3;
    const OUTLINE_THICKNESS: f32 = 1.5;
    let ahead = vec2(heading.cos(), heading.sin());
    let side = vec2(-ahead.y, ahead.x);
    let tip = centre + ahead * size;
    let back_corner = centre - ahead * size * BACK + side * size * BACK;
    let other_back_corner = centre - ahead * size * BACK - side * size * BACK;
    let notch = centre - ahead * size * NOTCH;
    draw_triangle(tip, back_corner, notch, color);
    draw_triangle(tip, notch, other_back_corner, color);
    draw_triangle_lines(tip, back_corner, other_back_corner, OUTLINE_THICKNESS, BLACK);
}
