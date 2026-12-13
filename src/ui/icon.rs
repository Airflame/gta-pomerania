//! The window icon, drawn in code in the neon palette: a striped sun setting over the Baltic
//! behind a cyan horizon, with the Koszalin town hall outlined in neon in front of it, on a
//! rounded night-purple tile.

use super::neon::{CYAN, PINK, SUNSET};
use macroquad::miniquad::conf::Icon;
use macroquad::prelude::*;

/// Each icon pixel averages this many samples along each axis, to smooth the edges.
const SAMPLES_PER_AXIS: usize = 4;
/// The corner radius of the tile, as a share of the icon's size.
const CORNER_RADIUS: f32 = 0.2;
/// The tile's night sky at the top, the sea at the bottom.
const SKY_COLOR: Color = Color::new(0.22, 0.05, 0.32, 1.0);
const SEA_COLOR: Color = Color::new(0.03, 0.02, 0.10, 1.0);
/// The sky fades from its colour at the top towards the sea's, by this share at the horizon.
const SKY_FADE: f32 = 0.5;
/// The sun's centre (shares of the icon's size, y down) and radius.
const SUN_CENTRE: Vec2 = Vec2::new(0.5, 0.56);
const SUN_RADIUS: f32 = 0.32;
/// The horizon (share of the icon's size from the top) and the half thickness of its line.
const HORIZON: f32 = 0.76;
const HORIZON_HALF_THICKNESS: f32 = 0.03;
/// The dark stripes across the sun start this far below its centre (share of the icon's size),
/// repeat with this period and grow from nothing to this share of it at the horizon.
const STRIPES_START: f32 = -0.02;
const STRIPE_PERIOD: f32 = 0.075;
const MAX_STRIPE_SHARE: f32 = 0.6;
/// The sun's reflection on the sea: lines this far apart, this thick (shares of the icon's
/// size), narrowing with depth from this half width at the horizon, at this opacity.
const REFLECTION_SPACING: f32 = 0.07;
const REFLECTION_HALF_THICKNESS: f32 = 0.015;
const REFLECTION_HALF_WIDTH: f32 = 0.22;
const REFLECTION_ALPHA: f32 = 0.7;
/// The town hall's front, as boxes (centre, half size; shares of the icon's size, y down)
/// standing on the horizon line, exaggerated from the model in `scenery::landmarks::civic` so it
/// reads at 16 pixels.
const TOWN_HALL_BOXES: [(Vec2, Vec2); 6] = [
    // the modernist block
    (Vec2::new(0.5, 0.675), Vec2::new(0.25, 0.055)),
    // the staircase bay, rising above the roof
    (Vec2::new(0.5, 0.605), Vec2::new(0.065, 0.125)),
    // the posts and the flat roof of the open pavilion on the bay
    (Vec2::new(0.45, 0.455), Vec2::new(0.008, 0.025)),
    (Vec2::new(0.55, 0.455), Vec2::new(0.008, 0.025)),
    (Vec2::new(0.5, 0.4225), Vec2::new(0.075, 0.0075)),
    // the flagpole
    (Vec2::new(0.5, 0.3625), Vec2::new(0.006, 0.0525)),
];
/// The flag, hanging from the top of the pole.
const FLAG_BOX: (Vec2, Vec2) = (Vec2::new(0.535, 0.3275), Vec2::new(0.035, 0.0175));
/// The clock on the bay: its centre and radius.
const CLOCK_CENTRE: Vec2 = Vec2::new(0.5, 0.53);
const CLOCK_RADIUS: f32 = 0.035;
/// The neon outline's half thickness: this share of the icon's size, but at least this many
/// pixels, so it stays visible in the smallest icon.
const OUTLINE_HALF_THICKNESS: f32 = 0.011;
const MIN_OUTLINE_HALF_PIXELS: f32 = 0.5;
/// Inside the outline the town hall is this dark.
const TOWN_HALL_FILL: Color = Color::new(0.05, 0.02, 0.14, 1.0);
/// The lit windows of the block, in two rows (heights, shares of the icon's size from the top)
/// on either side of the bay: this far apart along the facade, this large (half size), no
/// nearer the block's ends than this.
const WINDOW_ROWS: [f32; 2] = [0.655, 0.695];
const WINDOW_SPACING: f32 = 0.04;
const WINDOW_HALF_SIZE: Vec2 = Vec2::new(0.011, 0.008);
const WINDOW_END_MARGIN: f32 = 0.03;

/// The game's window icon at the three sizes the window system asks for.
pub fn window_icon() -> Icon {
    let mut icon = Icon { small: [0; 16 * 16 * 4], medium: [0; 32 * 32 * 4], big: [0; 64 * 64 * 4] };
    render(&mut icon.small, 16);
    render(&mut icon.medium, 32);
    render(&mut icon.big, 64);
    icon
}

/// Fills `pixels` (row-major RGBA, `size` by `size`) with the icon.
fn render(pixels: &mut [u8], size: usize) {
    let outline_half_thickness = OUTLINE_HALF_THICKNESS.max(MIN_OUTLINE_HALF_PIXELS / size as f32);
    for row in 0..size {
        for column in 0..size {
            let mut sum = Vec4::ZERO;
            for sample_row in 0..SAMPLES_PER_AXIS {
                for sample_column in 0..SAMPLES_PER_AXIS {
                    let x = (column as f32 + (sample_column as f32 + 0.5) / SAMPLES_PER_AXIS as f32) / size as f32;
                    let y = (row as f32 + (sample_row as f32 + 0.5) / SAMPLES_PER_AXIS as f32) / size as f32;
                    let color = sample(x, y, outline_half_thickness);
                    // premultiplied, so transparent samples don't darken the edges
                    sum += vec4(color.r * color.a, color.g * color.a, color.b * color.a, color.a);
                }
            }
            let average = sum / (SAMPLES_PER_AXIS * SAMPLES_PER_AXIS) as f32;
            let alpha = average.w;
            let straight = if alpha > 0.0 { average.truncate() / alpha } else { Vec3::ZERO };
            let offset = (row * size + column) * 4;
            for (channel, value) in [straight.x, straight.y, straight.z, alpha].into_iter().enumerate() {
                pixels[offset + channel] = (value.clamp(0.0, 1.0) * 255.0).round() as u8;
            }
        }
    }
}

/// The icon's colour at `(x, y)`, both shares of its size from the top-left corner, with the
/// town hall's outline this thick on each side of its edge.
fn sample(x: f32, y: f32, outline_half_thickness: f32) -> Color {
    if !inside_rounded_tile(x, y) {
        return Color::new(0.0, 0.0, 0.0, 0.0);
    }
    if y < HORIZON - HORIZON_HALF_THICKNESS {
        return town_hall(vec2(x, y), outline_half_thickness).unwrap_or_else(|| sky(x, y));
    }
    if y <= HORIZON + HORIZON_HALF_THICKNESS {
        return CYAN;
    }
    sea(x, y)
}

fn inside_rounded_tile(x: f32, y: f32) -> bool {
    let corner_x = x.clamp(CORNER_RADIUS, 1.0 - CORNER_RADIUS);
    let corner_y = y.clamp(CORNER_RADIUS, 1.0 - CORNER_RADIUS);
    vec2(x - corner_x, y - corner_y).length() <= CORNER_RADIUS
}

/// Above the horizon: the sun, cut by stripes that widen towards the horizon, on the night sky.
fn sky(x: f32, y: f32) -> Color {
    let below_centre = y - SUN_CENTRE.y;
    if vec2(x - SUN_CENTRE.x, below_centre).length() <= SUN_RADIUS {
        let in_stripe_band = below_centre > STRIPES_START;
        let stripe_share = (below_centre - STRIPES_START) / (HORIZON - SUN_CENTRE.y - STRIPES_START) * MAX_STRIPE_SHARE;
        let phase = ((below_centre - STRIPES_START) / STRIPE_PERIOD).fract();
        if !(in_stripe_band && phase < stripe_share) {
            // top of the sun to the horizon: sunset orange to pink
            let fraction = ((y - (SUN_CENTRE.y - SUN_RADIUS)) / (HORIZON - (SUN_CENTRE.y - SUN_RADIUS))).clamp(0.0, 1.0);
            return mix(SUNSET, PINK, fraction);
        }
    }
    mix(SKY_COLOR, SEA_COLOR, y / HORIZON * SKY_FADE)
}

/// Below the horizon: the sea, with pink lines of the sun's reflection that narrow with depth.
fn sea(x: f32, y: f32) -> Color {
    let depth = y - HORIZON;
    let line_phase = (depth / REFLECTION_SPACING).fract() * REFLECTION_SPACING;
    let half_width = REFLECTION_HALF_WIDTH * (1.0 - depth / (1.0 - HORIZON));
    let on_line = (line_phase - REFLECTION_SPACING * 0.5).abs() <= REFLECTION_HALF_THICKNESS;
    if on_line && (x - SUN_CENTRE.x).abs() <= half_width {
        return mix(SEA_COLOR, PINK, REFLECTION_ALPHA);
    }
    SEA_COLOR
}

/// The town hall's colour at `point`, if it is there: the neon outline along the edges of its
/// silhouette and around the clock, the dark fill inside.
fn town_hall(point: Vec2, outline_half_thickness: f32) -> Option<Color> {
    let silhouette = TOWN_HALL_BOXES
        .iter()
        .chain(std::iter::once(&FLAG_BOX))
        .map(|&(centre, half_size)| box_distance(point, centre, half_size))
        .fold(f32::MAX, f32::min);
    let clock_ring = (point.distance(CLOCK_CENTRE) - CLOCK_RADIUS).abs();
    if silhouette.abs() <= outline_half_thickness || (silhouette < 0.0 && clock_ring <= outline_half_thickness) {
        Some(CYAN)
    } else if silhouette < 0.0 {
        Some(if lit_window(point) { SUNSET } else { TOWN_HALL_FILL })
    } else {
        None
    }
}

/// Whether `point` is in one of the block's lit windows, which line up in columns out from the
/// bay to either end.
fn lit_window(point: Vec2) -> bool {
    let (block_centre, block_half_size) = TOWN_HALL_BOXES[0];
    let (_, bay_half_size) = TOWN_HALL_BOXES[1];
    let from_bay = (point.x - block_centre.x).abs() - bay_half_size.x;
    if from_bay < 0.0 || from_bay > block_half_size.x - bay_half_size.x - WINDOW_END_MARGIN {
        return false;
    }
    let along_column = (from_bay / WINDOW_SPACING).fract() * WINDOW_SPACING - WINDOW_SPACING * 0.5;
    along_column.abs() <= WINDOW_HALF_SIZE.x && WINDOW_ROWS.iter().any(|&row| (point.y - row).abs() <= WINDOW_HALF_SIZE.y)
}

/// Signed distance from `point` to the edge of a box: negative inside.
fn box_distance(point: Vec2, centre: Vec2, half_size: Vec2) -> f32 {
    let beyond = (point - centre).abs() - half_size;
    beyond.max(Vec2::ZERO).length() + beyond.x.max(beyond.y).min(0.0)
}

fn mix(from: Color, to: Color, fraction: f32) -> Color {
    Color::new(
        from.r + (to.r - from.r) * fraction,
        from.g + (to.g - from.g) * fraction,
        from.b + (to.b - from.b) * fraction,
        from.a + (to.a - from.a) * fraction,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn icon_is_opaque_inside_and_clear_in_the_corners() {
        let icon = window_icon();
        let alpha = |pixels: &[u8], size: usize, row: usize, column: usize| pixels[(row * size + column) * 4 + 3];
        assert_eq!(alpha(&icon.big, 64, 0, 0), 0);
        assert_eq!(alpha(&icon.big, 64, 32, 32), 255);
        assert_eq!(alpha(&icon.small, 16, 15, 15), 0);
    }
}
