//! The neon-sunset look: a photo redrawn with painterly patches (two Kuwahara filters),
//! posterized colours shifted towards teal, turquoise and magenta, a sunset sky, ink outlines
//! and halftone shadows.

use image::{Rgb, RgbImage};
use std::collections::VecDeque;

/// A colour, each channel 0..1 (or hue in degrees, saturation, value).
type Color = [f32; 3];

/// Sunset gradient map for the shading of everything that is not sky.
const SHADE: [(f32, u32); 6] = [(0.0, 0x14052a), (0.25, 0x4a1466), (0.5, 0xb8327a), (0.7, 0xff6f5a), (0.86, 0xffbe6e), (1.0, 0xfff4d6)];
/// Sky from the top of the panel to the horizon.
const SKY: [(f32, u32); 5] = [(0.0, 0x2a0d57), (0.3, 0x6b1f86), (0.6, 0xe0457f), (0.85, 0xff8a5c), (1.0, 0xffc773)];

/// Painting: a coarse Kuwahara filter, then a fine one; the sky's edge blurred this much (pixels).
const COARSE_PAINT_RADIUS: usize = 4;
const FINE_PAINT_RADIUS: usize = 2;
const SKY_EDGE_BLUR: usize = 2;
/// Brightness is posterized to this many bands, the steps between them soft from this to this
/// fraction of a band.
const POSTER_LEVELS: f32 = 5.0;
const BAND_STEP_START: f32 = 0.35;
const BAND_STEP_END: f32 = 0.65;
/// Hues (degrees): foliage (between these) drifts towards teal, most in the middle of the range,
/// by up to this much; water and glass (from the end of the foliage up to this) are pulled
/// towards turquoise, keeping this share of their difference, and made more saturated; reds
/// within this of 0° are shifted towards magenta by this much.
const FOLIAGE_HUES: (f32, f32) = (65.0, 170.0);
const FOLIAGE_MIDDLE: f32 = 117.0;
const FOLIAGE_HALF_RANGE: f32 = 52.0;
const FOLIAGE_TEAL_SHIFT: f32 = 28.0;
const WATER_HUE_END: f32 = 250.0;
const TURQUOISE: f32 = 186.0;
const WATER_HUE_KEPT: f32 = 0.35;
const WATER_SATURATION_GAIN: f32 = 1.3;
const WATER_SATURATION_LIFT: f32 = 0.1;
const RED_HUE_RADIUS: f32 = 30.0;
const MAGENTA_SHIFT: f32 = 10.0;
/// Everything more saturated, and brightness from the bands (gain and lift of both).
const SATURATION_GAIN: f32 = 1.5;
const SATURATION_LIFT: f32 = 0.06;
const VALUE_GAIN: f32 = 1.1;
const VALUE_LIFT: f32 = 0.07;
/// Grey things take this share of the sunset map, colourful things less (by this per unit of
/// saturation).
const SUNSET_MAP_SHARE: f32 = 0.45;
const SUNSET_MAP_SATURATION_FALLOFF: f32 = 0.25;
/// Shadows turn purple by up to this much.
const SHADOW_PURPLE: u32 = 0x2a0a4a;
const SHADOW_STRENGTH: f32 = 0.28;
/// The sky's gradient bends with this power towards the horizon; bright, grey parts of it (clouds,
/// within this brightness range, less with saturation) turn this pink by up to this much.
const SKY_GRADIENT_CURVE: f32 = 0.85;
const CLOUD_START: f32 = 0.62;
const CLOUD_END: f32 = 0.92;
const CLOUD_SATURATION_FALLOFF: f32 = 2.0;
const CLOUD_PINK: u32 = 0xffd6e4;
const CLOUD_STRENGTH: f32 = 0.75;
/// Halftone dots on a 45° screen (this is cos 45°, as rounded here) of this period (pixels),
/// below this brightness, growing to this radius (in periods) in the darkest shadows.
// The rounded value, not `FRAC_1_SQRT_2`: the exact one would change the picture in `assets/loading.png`.
#[allow(clippy::approx_constant)]
const SCREEN_ROTATION: f32 = 0.7071;
const HALFTONE_PERIOD: f32 = 7.0;
const HALFTONE_BRIGHTNESS: f32 = 0.5;
const HALFTONE_MAX_RADIUS: f32 = 0.42;
const HALFTONE_INK: u32 = 0x12031c;
const HALFTONE_STRENGTH: f32 = 0.45;
/// Ink outlines where the brightness changes (Sobel gradient) from this much to this much.
const INK: u32 = 0x16051f;
const INK_EDGE_START: f32 = 0.16;
const INK_EDGE_END: f32 = 0.42;
const INK_STRENGTH: f32 = 0.85;
/// Each panel darkens towards its corners by this much.
const VIGNETTE_STRENGTH: f32 = 0.45;

/// Sky detection: pixels bluer than red by this much, of these hues and brighter than this;
/// deep blue sky (polarised, or late in the day), with saturation above this too; and clouds,
/// pale and bright.
const BLUE_SKY_MARGIN: f32 = 0.04;
const BLUE_SKY_HUES: (f32, f32) = (180.0, 260.0);
const BLUE_SKY_LUMINANCE: f32 = 0.3;
const DEEP_SKY_MARGIN: f32 = 0.15;
const DEEP_SKY_HUES: (f32, f32) = (190.0, 250.0);
const DEEP_SKY_SATURATION: f32 = 0.5;
const DEEP_SKY_LUMINANCE: f32 = 0.1;
const CLOUD_MAX_SATURATION: f32 = 0.16;
const CLOUD_MIN_LUMINANCE: f32 = 0.62;
/// The sky grows from sky-coloured pixels in this many rows at the top, into neighbours that
/// differ by less than this (summed over the channels), down to three quarters of the picture.
const SKY_SEED_ROWS: usize = 6;
const SKY_CONTINUITY: f32 = 0.09;
const SKY_MAX_DEPTH_QUARTERS: usize = 3;
/// HSV hues come in six sectors of this many degrees.
const DEGREES_PER_SECTOR: f32 = 60.0;

/// 0 below `edge0`, 1 above `edge1` and a smooth S-curve in between.
pub fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    let progress = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    progress * progress * (3.0 - 2.0 * progress)
}

/// Rec. 601 luma.
fn luminance(color: Color) -> f32 {
    0.299 * color[0] + 0.587 * color[1] + 0.114 * color[2]
}

fn mix(from: Color, to: Color, amount: f32) -> Color {
    [from[0] + (to[0] - from[0]) * amount, from[1] + (to[1] - from[1]) * amount, from[2] + (to[2] - from[2]) * amount]
}

fn from_hex(rgb: u32) -> Color {
    [((rgb >> 16) & 255) as f32 / 255.0, ((rgb >> 8) & 255) as f32 / 255.0, (rgb & 255) as f32 / 255.0]
}

/// The colour at `position` (0..1) of a gradient of (position, colour) stops.
fn gradient(stops: &[(f32, u32)], position: f32) -> Color {
    let position = position.clamp(0.0, 1.0);
    for pair in stops.windows(2) {
        let ((start, start_color), (end, end_color)) = (pair[0], pair[1]);
        if position <= end {
            return mix(from_hex(start_color), from_hex(end_color), (position - start) / (end - start));
        }
    }
    from_hex(stops[stops.len() - 1].1)
}

fn rgb_to_hsv(color: Color) -> Color {
    let max = color[0].max(color[1]).max(color[2]);
    let min = color[0].min(color[1]).min(color[2]);
    let chroma = max - min;
    let hue = if chroma < 1e-6 {
        0.0
    } else if max == color[0] {
        DEGREES_PER_SECTOR * ((color[1] - color[2]) / chroma).rem_euclid(6.0)
    } else if max == color[1] {
        DEGREES_PER_SECTOR * ((color[2] - color[0]) / chroma + 2.0)
    } else {
        DEGREES_PER_SECTOR * ((color[0] - color[1]) / chroma + 4.0)
    };
    [hue, if max > 0.0 { chroma / max } else { 0.0 }, max]
}

fn hsv_to_rgb(color: Color) -> Color {
    let (hue, saturation, value) = (color[0].rem_euclid(360.0), color[1].clamp(0.0, 1.0), color[2].clamp(0.0, 1.0));
    let chroma = value * saturation;
    let second = chroma * (1.0 - ((hue / DEGREES_PER_SECTOR).rem_euclid(2.0) - 1.0).abs());
    let (red, green, blue) = match (hue / DEGREES_PER_SECTOR) as u32 {
        0 => (chroma, second, 0.0),
        1 => (second, chroma, 0.0),
        2 => (0.0, chroma, second),
        3 => (0.0, second, chroma),
        4 => (second, 0.0, chroma),
        _ => (chroma, 0.0, second),
    };
    let lightness = value - chroma;
    [red + lightness, green + lightness, blue + lightness]
}

fn to_byte(channel: f32) -> u8 {
    (channel.clamp(0.0, 1.0) * 255.0).round() as u8
}

fn within(value: f32, (low, high): (f32, f32)) -> bool {
    value > low && value < high
}

/// Kuwahara filter: every pixel takes the mean of the least varied of its four neighbouring quadrants.
/// Flattens texture into painted patches while keeping the edges sharp.
fn kuwahara(image: &[Color], width: usize, height: usize, radius: usize) -> Vec<Color> {
    // summed-area tables of the colour and of the squared luminance
    let table_width = width + 1;
    let mut sums = vec![[0f64; 4]; table_width * (height + 1)];
    for y in 0..height {
        let mut row = [0f64; 4];
        for x in 0..width {
            let color = image[y * width + x];
            let luma = luminance(color) as f64;
            row[0] += color[0] as f64;
            row[1] += color[1] as f64;
            row[2] += color[2] as f64;
            row[3] += luma * luma;
            let above = sums[y * table_width + x + 1];
            sums[(y + 1) * table_width + x + 1] = [above[0] + row[0], above[1] + row[1], above[2] + row[2], above[3] + row[3]];
        }
    }
    let region_sum = |left: usize, top: usize, right: usize, bottom: usize| -> [f64; 4] {
        let (top_left, top_right) = (sums[top * table_width + left], sums[top * table_width + right]);
        let (bottom_left, bottom_right) = (sums[bottom * table_width + left], sums[bottom * table_width + right]);
        std::array::from_fn(|channel| bottom_right[channel] - top_right[channel] - bottom_left[channel] + top_left[channel])
    };
    let mut painted = vec![[0f32; 3]; width * height];
    for y in 0..height {
        for x in 0..width {
            let (left, right) = (x.saturating_sub(radius), (x + radius + 1).min(width));
            let (top, bottom) = (y.saturating_sub(radius), (y + radius + 1).min(height));
            let mut best = (f64::MAX, [0f32; 3]);
            for (quadrant_left, quadrant_right, quadrant_top, quadrant_bottom) in [(left, x + 1, top, y + 1), (x, right, top, y + 1), (left, x + 1, y, bottom), (x, right, y, bottom)] {
                let count = ((quadrant_right - quadrant_left) * (quadrant_bottom - quadrant_top)) as f64;
                let sum = region_sum(quadrant_left, quadrant_top, quadrant_right, quadrant_bottom);
                let mean = [sum[0] / count, sum[1] / count, sum[2] / count];
                // (Rec. 601, as in `luminance`)
                let mean_luminance = 0.299 * mean[0] + 0.587 * mean[1] + 0.114 * mean[2];
                let variance = sum[3] / count - mean_luminance * mean_luminance;
                if variance < best.0 {
                    best = (variance, [mean[0] as f32, mean[1] as f32, mean[2] as f32]);
                }
            }
            painted[y * width + x] = best.1;
        }
    }
    painted
}

/// Whether a colour may be sky: blue, deep blue or a cloud.
fn sky_colored(color: Color) -> bool {
    let luma = luminance(color);
    let hsv = rgb_to_hsv(color);
    let blue = color[2] > color[0] + BLUE_SKY_MARGIN && within(hsv[0], BLUE_SKY_HUES) && luma > BLUE_SKY_LUMINANCE;
    let deep = color[2] > color[0] + DEEP_SKY_MARGIN && within(hsv[0], DEEP_SKY_HUES) && hsv[1] > DEEP_SKY_SATURATION && luma > DEEP_SKY_LUMINANCE;
    let cloud = hsv[1] < CLOUD_MAX_SATURATION && luma > CLOUD_MIN_LUMINANCE;
    blue || deep || cloud
}

/// Pixels of the sky: bright and bluish or pale grey, connected to the top of the picture.
fn sky_mask(image: &[Color], width: usize, height: usize) -> Vec<bool> {
    let mut mask = vec![false; width * height];
    let mut queue = VecDeque::new();
    // seed from a few rows: the very edge of a photo is often lighter or darker than the sky below it
    for index in 0..width * SKY_SEED_ROWS.min(height) {
        if sky_colored(image[index]) {
            mask[index] = true;
            queue.push_back(index);
        }
    }
    let max_y = height * SKY_MAX_DEPTH_QUARTERS / 4;
    while let Some(index) = queue.pop_front() {
        let (x, y) = (index % width, index / width);
        let color = image[index];
        let mut visit = |neighbour: usize| {
            let other = image[neighbour];
            let difference = (color[0] - other[0]).abs() + (color[1] - other[1]).abs() + (color[2] - other[2]).abs();
            if !mask[neighbour] && difference < SKY_CONTINUITY && sky_colored(other) {
                mask[neighbour] = true;
                queue.push_back(neighbour);
            }
        };
        if x > 0 {
            visit(index - 1);
        }
        if x + 1 < width {
            visit(index + 1);
        }
        if y > 0 {
            visit(index - width);
        }
        if y + 1 < max_y {
            visit(index + width);
        }
    }
    mask
}

/// Mean over a (2 x `radius` + 1)² box around every value (of fewer at the edges).
fn box_blur(values: &[f32], width: usize, height: usize, radius: usize) -> Vec<f32> {
    let mut rows = vec![0.0; width * height];
    let mut blurred = vec![0.0; width * height];
    for y in 0..height {
        for x in 0..width {
            let (left, right) = (x.saturating_sub(radius), (x + radius + 1).min(width));
            rows[y * width + x] = values[y * width + left..y * width + right].iter().sum::<f32>() / (right - left) as f32;
        }
    }
    for y in 0..height {
        for x in 0..width {
            let (top, bottom) = (y.saturating_sub(radius), (y + radius + 1).min(height));
            blurred[y * width + x] = (top..bottom).map(|row| rows[row * width + x]).sum::<f32>() / (bottom - top) as f32;
        }
    }
    blurred
}

/// The hue and saturation of a colour, moved to the neon palette.
fn neon_hue(mut hsv: Color) -> Color {
    // foliage drifts to teal, water and glass to turquoise, reds to magenta, everything more saturated
    if within(hsv[0], FOLIAGE_HUES) {
        hsv[0] += FOLIAGE_TEAL_SHIFT * (1.0 - ((hsv[0] - FOLIAGE_MIDDLE) / FOLIAGE_HALF_RANGE).abs()).max(0.0);
    } else if hsv[0] >= FOLIAGE_HUES.1 && hsv[0] < WATER_HUE_END {
        hsv[0] = TURQUOISE + (hsv[0] - TURQUOISE) * WATER_HUE_KEPT;
        hsv[1] = hsv[1] * WATER_SATURATION_GAIN + WATER_SATURATION_LIFT;
    } else if hsv[0] < RED_HUE_RADIUS || hsv[0] > 360.0 - RED_HUE_RADIUS {
        hsv[0] -= MAGENTA_SHIFT;
    }
    hsv[1] = (hsv[1] * SATURATION_GAIN + SATURATION_LIFT).min(1.0);
    hsv
}

/// Redraws a photo: painterly patches, sunset sky, posterized neon colours, ink lines and halftone shadows.
pub fn stylize(photo: &RgbImage) -> RgbImage {
    let (width, height) = (photo.width() as usize, photo.height() as usize);
    let image: Vec<Color> = photo.pixels().map(|pixel| [pixel.0[0] as f32 / 255.0, pixel.0[1] as f32 / 255.0, pixel.0[2] as f32 / 255.0]).collect();
    let painted = kuwahara(&kuwahara(&image, width, height, COARSE_PAINT_RADIUS), width, height, FINE_PAINT_RADIUS);
    let sky = sky_mask(&painted, width, height);
    // the horizon of the sky gradient: the lowest sky pixel (or half the picture when there is no sky)
    let horizon = (0..width * height).filter(|&index| sky[index]).map(|index| index / width).max().unwrap_or(height / 2).max(height / 4) as f32;
    // soften the sky edge a little
    let sky_share = box_blur(&sky.iter().map(|&is_sky| if is_sky { 1.0 } else { 0.0 }).collect::<Vec<_>>(), width, height, SKY_EDGE_BLUR);

    // ink: Sobel edges of the painted luminance
    let luminances: Vec<f32> = painted.iter().map(|&color| luminance(color)).collect();
    let luminance_at = |x: isize, y: isize| luminances[(y.clamp(0, height as isize - 1) as usize) * width + x.clamp(0, width as isize - 1) as usize];

    let ink = from_hex(INK);
    let mut stylized = RgbImage::new(width as u32, height as u32);
    for y in 0..height {
        for x in 0..width {
            let index = y * width + x;
            let color = painted[index];
            let luma = luminances[index];

            // posterized value with soft steps between the bands
            let level = luma * POSTER_LEVELS;
            let band = (level.floor() + smoothstep(BAND_STEP_START, BAND_STEP_END, level.fract())) / POSTER_LEVELS;
            let mut hsv = neon_hue(rgb_to_hsv(color));
            hsv[2] = (band * VALUE_GAIN + VALUE_LIFT).min(1.0);
            let neon = hsv_to_rgb(hsv);
            let mapped = gradient(&SHADE, band);
            // grey things take the sunset map, colourful things keep most of their colour
            let mut pixel = mix(neon, mapped, SUNSET_MAP_SHARE - SUNSET_MAP_SATURATION_FALLOFF * hsv[1]);
            // purple shadows, warm light
            let shadow = (1.0 - luma).powi(2);
            pixel = mix(pixel, from_hex(SHADOW_PURPLE), shadow * SHADOW_STRENGTH);

            // sky: sunset gradient, clouds kept as pink highlights
            let sky_amount = sky_share[index];
            if sky_amount > 0.0 {
                let height_in_sky = (y as f32 / horizon).powf(SKY_GRADIENT_CURVE);
                let mut sky_color = gradient(&SKY, height_in_sky);
                let cloud = smoothstep(CLOUD_START, CLOUD_END, luma) * (1.0 - rgb_to_hsv(color)[1] * CLOUD_SATURATION_FALLOFF).max(0.0);
                sky_color = mix(sky_color, from_hex(CLOUD_PINK), cloud * CLOUD_STRENGTH);
                pixel = mix(pixel, sky_color, sky_amount);
            }

            // halftone dots in the shadows (45° screen)
            let (u, v) = ((x as f32 + y as f32) * SCREEN_ROTATION, (x as f32 - y as f32) * SCREEN_ROTATION);
            let (cell_u, cell_v) = ((u / HALFTONE_PERIOD).fract() - 0.5, (v / HALFTONE_PERIOD).fract() - 0.5);
            let dot_radius = ((HALFTONE_BRIGHTNESS - luma) / HALFTONE_BRIGHTNESS).clamp(0.0, 1.0) * HALFTONE_MAX_RADIUS * (1.0 - sky_amount);
            if (cell_u * cell_u + cell_v * cell_v).sqrt() < dot_radius {
                pixel = mix(pixel, from_hex(HALFTONE_INK), HALFTONE_STRENGTH);
            }

            // ink outlines
            let (column, row) = (x as isize, y as isize);
            let gradient_x = luminance_at(column + 1, row - 1) + 2.0 * luminance_at(column + 1, row) + luminance_at(column + 1, row + 1)
                - luminance_at(column - 1, row - 1)
                - 2.0 * luminance_at(column - 1, row)
                - luminance_at(column - 1, row + 1);
            let gradient_y = luminance_at(column - 1, row + 1) + 2.0 * luminance_at(column, row + 1) + luminance_at(column + 1, row + 1)
                - luminance_at(column - 1, row - 1)
                - 2.0 * luminance_at(column, row - 1)
                - luminance_at(column + 1, row - 1);
            let edge = smoothstep(INK_EDGE_START, INK_EDGE_END, (gradient_x * gradient_x + gradient_y * gradient_y).sqrt());
            pixel = mix(pixel, ink, edge * INK_STRENGTH);

            // gentle vignette inside each panel
            let (from_centre_x, from_centre_y) = (x as f32 / width as f32 - 0.5, y as f32 / height as f32 - 0.5);
            let vignette = 1.0 - (from_centre_x * from_centre_x + from_centre_y * from_centre_y) * VIGNETTE_STRENGTH;
            stylized.put_pixel(x as u32, y as u32, Rgb([to_byte(pixel[0] * vignette), to_byte(pixel[1] * vignette), to_byte(pixel[2] * vignette)]));
        }
    }
    stylized
}
