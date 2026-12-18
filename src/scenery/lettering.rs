//! Glowing pixel-font lettering for signs on walls.

use crate::render::{to_3d, Light, MeshBuilder, MATERIAL_ADDITIVE, MATERIAL_GLOW};
use crate::scenery::buildings::out_normal;
use crate::scenery::shapes::oriented_box;
use crate::world::divide_color;
use macroquad::math::{Vec2, Vec3};

/// Pixel font for the signs: 5 rows, 3 columns (4 for N, 5 for M, W and a few symbols).
/// Polish letters use their base glyph plus the accent from `accent`.
pub fn glyph(character: char) -> [&'static str; 5] {
    match character {
        'P' => ["111", "101", "111", "100", "100"],
        'O' | 'Ó' | '0' => ["111", "101", "101", "101", "111"],
        'L' => ["100", "100", "100", "100", "111"],
        'Ł' => ["100", "100", "110", "100", "111"],
        'I' => ["111", "010", "010", "010", "111"],
        'T' => ["111", "010", "010", "010", "010"],
        'E' | 'Ę' => ["111", "100", "110", "100", "111"],
        'C' | 'Ć' => ["111", "100", "100", "100", "111"],
        'H' => ["101", "101", "111", "101", "101"],
        'N' | 'Ń' => ["1001", "1101", "1011", "1001", "1001"],
        'K' => ["101", "110", "100", "110", "101"],
        'A' | 'Ą' => ["010", "101", "111", "101", "101"],
        'S' | 'Ś' | '5' => ["111", "100", "111", "001", "111"],
        'Z' | 'Ż' | 'Ź' => ["111", "001", "010", "100", "111"],
        'R' => ["110", "101", "110", "101", "101"],
        'U' => ["101", "101", "101", "101", "111"],
        'J' => ["001", "001", "001", "101", "111"],
        'B' => ["110", "101", "110", "101", "110"],
        'D' => ["110", "101", "101", "101", "110"],
        'F' => ["111", "100", "110", "100", "100"],
        'G' => ["111", "100", "101", "101", "111"],
        'M' => ["10001", "11011", "10101", "10001", "10001"],
        'Q' => ["111", "101", "101", "110", "011"],
        'V' => ["101", "101", "101", "101", "010"],
        'W' => ["10001", "10001", "10101", "10101", "01010"],
        'X' => ["101", "101", "010", "101", "101"],
        'Y' => ["101", "101", "010", "010", "010"],
        '1' => ["010", "110", "010", "010", "111"],
        '2' => ["111", "001", "111", "100", "111"],
        '3' => ["111", "001", "011", "001", "111"],
        '4' => ["101", "101", "111", "001", "001"],
        '6' => ["111", "100", "111", "101", "111"],
        '7' => ["111", "001", "001", "010", "010"],
        '8' => ["111", "101", "111", "101", "111"],
        '9' => ["111", "101", "111", "001", "111"],
        '*' => ["10101", "01110", "11111", "01110", "10101"],
        '♥' => ["01010", "11111", "11111", "01110", "00100"],
        '!' => ["1", "1", "1", "0", "1"],
        '.' => ["0", "0", "0", "0", "1"],
        '-' => ["000", "000", "111", "000", "000"],
        '&' => ["010", "101", "010", "101", "011"],
        _ => ["000", "000", "000", "000", "000"],
    }
}

/// Glyphs are this many pixels high.
pub const GLYPH_ROWS: f32 = 5.0;

/// Extra pixel (column, row; row -1 is above the letter, 5 below it) for Polish letters.
fn accent(character: char) -> Option<(usize, i32)> {
    match character {
        'Ń' => Some((2, -1)),
        'Ó' | 'Ś' | 'Ć' | 'Ź' => Some((2, -1)),
        'Ż' => Some((1, -1)),
        'Ą' | 'Ę' => Some((2, 5)),
        _ => None,
    }
}

/// A character's width in pixels, with the gap after it.
pub fn advance(character: char) -> f32 {
    glyph(character)[0].len() as f32 + 1.0
}

/// The width of a text in pixels.
pub fn text_columns(text: &str) -> f32 {
    text.chars().map(advance).sum::<f32>() - 1.0
}

/// The text takes at most this share of the wall's length.
const MAX_TEXT_SHARE: f32 = 0.86;

/// The pixel size for letters `letter_height` high, reduced to fit a wall `length` long.
fn pixel_size(columns: f32, letter_height: f32, length: f32) -> f32 {
    (letter_height / GLYPH_ROWS).min(length * MAX_TEXT_SHARE / columns)
}

/// Letters stand this far off the wall; each pixel fills this share of its cell.
const LETTER_OFFSET: f32 = 0.12;
const PIXEL_FILL: f32 = 0.86;
/// The halo: the colour divided by this, this far off the wall, a share of the text wide and
/// this many pixels high.
const HALO_DIVISOR: u8 = 5;
const HALO_OFFSET: f32 = 0.3;
const HALO_WIDTH_SHARE: f32 = 0.6;
const HALO_HEIGHT_PIXELS: f32 = 6.0;
/// The letters' light on the wall round them and before them: from this many letter heights out
/// in front of them, aimed back and down by this much down per metre back, this bright, reaching
/// this many times the text's width plus this far (m), in a cone of this half angle (radians).
const SIGN_LIGHT_OUT: f32 = 1.0;
const SIGN_LIGHT_DIP: f32 = 0.5;
const SIGN_LIGHT_BRIGHTNESS: f32 = 2.0;
const SIGN_LIGHT_WIDTHS: f32 = 0.8;
const SIGN_LIGHT_RANGE: f32 = 6.0;
const SIGN_LIGHT_CONE: f32 = 1.25;

/// Glowing letters centred on the wall edge `start`-`end` (on its outward side), centred at
/// height `y`. The letter height is reduced to fit the edge.
#[allow(clippy::too_many_arguments)]
pub fn lettering(mesh: &mut MeshBuilder, glow: &mut MeshBuilder, start: Vec2, end: Vec2, y: f32, letter_height: f32, text: &str, color: [u8; 3]) {
    let length = start.distance(end);
    let columns = text_columns(text);
    let pixel = pixel_size(columns, letter_height, length);
    // seen from outside, text runs from `end` towards `start`
    let reading = (start - end) / length.max(1e-3);
    let normal = out_normal(start, end);
    let middle = (start + end) * 0.5 + normal * LETTER_OFFSET;
    let text_start = middle - reading * (columns * pixel * 0.5);
    let reading_3d = Vec3::new(reading.x, 0.0, reading.y);
    let top = y + pixel * 2.5;
    let half_size = pixel * PIXEL_FILL * 0.5;
    let mut column = 0.0;
    for character in text.chars() {
        let mut pixels: Vec<(usize, i32)> = Vec::new();
        for (row_index, row) in glyph(character).iter().enumerate() {
            for (column_index, bit) in row.chars().enumerate() {
                if bit == '1' {
                    pixels.push((column_index, row_index as i32));
                }
            }
        }
        if let Some(accent_pixel) = accent(character) {
            pixels.push(accent_pixel);
        }
        let character_column = column;
        column += advance(character);
        for (pixel_column, pixel_row) in pixels {
            let point = text_start + reading * ((character_column + pixel_column as f32 + 0.5) * pixel);
            let centre = to_3d(point, top - (pixel_row as f32 + 0.5) * pixel);
            let (across, up) = (reading_3d * half_size, Vec3::Y * half_size);
            mesh.quad_with_corner_colors([centre - across - up, centre + across - up, centre + across + up, centre - across + up], [color; 4], MATERIAL_GLOW);
        }
    }
    let height = pixel * GLYPH_ROWS;
    let width = columns * pixel;
    let lamp = to_3d(middle + normal * (height * SIGN_LIGHT_OUT), y);
    let aim = Vec3::new(-normal.x, -SIGN_LIGHT_DIP, -normal.y);
    glow.light(Light::aimed(lamp, aim, color, SIGN_LIGHT_BRIGHTNESS, width * SIGN_LIGHT_WIDTHS + SIGN_LIGHT_RANGE, SIGN_LIGHT_CONE).nearby());
    glow.glow_fan(
        to_3d(middle + normal * HALO_OFFSET, y),
        reading_3d * (columns * pixel * HALO_WIDTH_SHARE),
        Vec3::Y * (pixel * HALO_HEIGHT_PIXELS),
        divide_color(color, HALO_DIVISOR),
        MATERIAL_ADDITIVE,
    );
}

/// The band stands this far off the wall (its centre), this thick, reaching this many pixels
/// beyond the text and up to this far short of the wall's ends; it is this many pixels high
/// either side of the text's middle. The letters stand this far off the wall.
const BAND_OFFSET: f32 = 0.17;
const BAND_HALF_THICKNESS: f32 = 0.15;
const BAND_MARGIN_PIXELS: f32 = 2.0;
const BAND_END_MARGIN: f32 = 0.2;
const BAND_HALF_HEIGHT_PIXELS: f32 = 4.0;
const BAND_LETTER_OFFSET: f32 = 0.24;

/// Letters on a plain band standing off the wall, so they do not mix with the windows.
#[allow(clippy::too_many_arguments)]
pub fn sign_band(mesh: &mut MeshBuilder, glow: &mut MeshBuilder, start: Vec2, end: Vec2, y: f32, letter_height: f32, text: &str, color: [u8; 3], band: [u8; 3]) {
    let length = start.distance(end);
    let direction = (end - start) / length.max(1e-3);
    let normal = out_normal(start, end);
    // the same letter size as lettering() picks
    let columns = text_columns(text);
    let pixel = pixel_size(columns, letter_height, length);
    let half_width = (columns * pixel * 0.5 + pixel * BAND_MARGIN_PIXELS).min(length * 0.5 - BAND_END_MARGIN);
    let half_height = pixel * BAND_HALF_HEIGHT_PIXELS;
    oriented_box(mesh, (start + end) * 0.5 + normal * BAND_OFFSET, direction, half_width, BAND_HALF_THICKNESS, y - half_height, y + half_height, band, None);
    lettering(mesh, glow, start + normal * BAND_LETTER_OFFSET, end + normal * BAND_LETTER_OFFSET, y, letter_height, text, color);
}

/// A free-standing board centred on `centre` along unit `direction`, `half_length` long either
/// way, with the same letters on both faces (a station's name board).
#[allow(clippy::too_many_arguments)]
pub fn two_sided_sign(mesh: &mut MeshBuilder, glow: &mut MeshBuilder, centre: Vec2, direction: Vec2, half_length: f32, y: f32, letter_height: f32, text: &str, color: [u8; 3], band: [u8; 3]) {
    let (start, end) = (centre - direction * half_length, centre + direction * half_length);
    let columns = text_columns(text);
    let pixel = pixel_size(columns, letter_height, half_length * 2.0);
    let half_height = pixel * BAND_HALF_HEIGHT_PIXELS;
    oriented_box(mesh, centre, direction, half_length, BAND_HALF_THICKNESS, y - half_height, y + half_height, band, None);
    // the letters stand off each face as far as on a band off a wall
    let face_offset = BAND_LETTER_OFFSET - BAND_OFFSET;
    for (from, to) in [(start, end), (end, start)] {
        let normal = out_normal(from, to);
        lettering(mesh, glow, from + normal * face_offset, to + normal * face_offset, y, letter_height, text, color);
    }
}
