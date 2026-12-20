//! Turning the map drawn on the screen into a hologram (see `hologram.frag`).

use crate::render::{HOLOGRAM_FRAGMENT, SPRITE_VERTEX};
use crate::ui::map::View;
use macroquad::prelude::*;

/// The cells of the grid are this wide on the ground at one of the scales it has, m, and between
/// this and twice this wide on the screen, pixels.
const GRID_CELL: f32 = 100.0;
const MIN_CELL_PIXELS: f32 = 46.0;
/// The grid repeats after this many cells' widths down (its rows are half of it apart).
const GRID_ROWS: f32 = 1.732_050_8;
/// The minor streets show from the first of these scales (pixels per metre) and are all there at
/// the second.
const DETAIL_SCALES: (f32, f32) = (0.015, 0.12);
/// The animations start again after this many seconds (keeping the time precise in the shader):
/// in this time the radar turns a hundred times.
const TIME_WRAP: f64 = 698.131_700_8;

/// The shader, and the copy of the screen it draws from.
pub(in crate::ui::map) struct Hologram {
    material: Material,
    screen: Option<Texture2D>,
}

impl Hologram {
    pub fn new() -> Hologram {
        let uniforms = vec![
            UniformDesc::new("screen", UniformType::Float2),
            UniformDesc::new("radar", UniformType::Float2),
            UniformDesc::new("grid", UniformType::Float3),
            UniformDesc::new("time", UniformType::Float1),
            UniformDesc::new("detail", UniformType::Float1),
        ];
        let material = load_material(ShaderSource::Glsl { vertex: SPRITE_VERTEX, fragment: HOLOGRAM_FRAGMENT }, MaterialParams { uniforms, ..Default::default() })
            .unwrap_or_else(|error| panic!("hologram shader: {error:?}"));
        Hologram { material, screen: None }
    }

    /// Draws what is on the screen, the map of `view`, as a hologram, with the radar round `centre`
    /// (on the ground).
    pub fn draw(&mut self, view: &View, centre: Vec2) {
        let screen = view.area.size();
        let pixels = (screen * screen_dpi_scale()).round();
        if self.screen.as_ref().is_none_or(|copy| copy.size() != pixels) {
            let copy = Texture2D::from_image(&Image::gen_image_color(pixels.x as u16, pixels.y as u16, BLACK));
            copy.set_filter(FilterMode::Linear);
            self.screen = Some(copy);
        }
        let Some(copy) = &self.screen else { return };
        // (the map drawn so far is still queued)
        unsafe { get_internal_gl().flush() };
        copy.grab_screen();
        self.material.set_uniform("screen", screen);
        self.material.set_uniform("radar", view.to_screen(centre));
        self.material.set_uniform("grid", grid(view));
        self.material.set_uniform("time", (get_time() % TIME_WRAP) as f32);
        let (first, whole) = DETAIL_SCALES;
        self.material.set_uniform("detail", ((view.pixels_per_metre - first) / (whole - first)).clamp(0.0, 1.0));
        gl_use_material(&self.material);
        draw_texture_ex(copy, 0.0, 0.0, WHITE, DrawTextureParams { dest_size: Some(screen), ..Default::default() });
        gl_use_default_material();
    }
}

/// The grid of hexagons in a view: a corner of it on the screen near the top left, and the width of
/// its cells, pixels.
fn grid(view: &View) -> Vec3 {
    // (half as wide again and again as one zooms in)
    let cell = GRID_CELL * view.pixels_per_metre;
    let width = cell * 2f32.powf((MIN_CELL_PIXELS / cell).log2().ceil());
    let origin = view.to_screen(Vec2::ZERO);
    vec3(origin.x.rem_euclid(width), origin.y.rem_euclid(width * GRID_ROWS), width)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_grid_keeps_to_the_ground_and_its_size() {
        let mut view = View { area: Rect::new(0.0, 0.0, 1920.0, 1080.0), centre: vec2(1200.0, -800.0), pixels_per_metre: 0.02 };
        while view.pixels_per_metre < 4.0 {
            let Vec3 { x, y, z: width } = grid(&view);
            assert!((MIN_CELL_PIXELS * 0.999..=MIN_CELL_PIXELS * 2.001).contains(&width), "{width} at {}", view.pixels_per_metre);
            assert!((0.0..=width).contains(&x) && (0.0..=width * GRID_ROWS).contains(&y));
            view.pixels_per_metre *= 1.3;
        }
    }
}
