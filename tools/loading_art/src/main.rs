//! Builds the loading screen background, `assets/loading.png`: a collage of photos of Koszalin and the coast
//! from Wikimedia Commons, redrawn in the neon-sunset look of the game (painterly smoothing, posterized
//! colours, sunset skies, ink outlines and halftone shadows), with slanted comic-book panels.
//!
//! Run from anywhere: `cargo run --release --manifest-path tools/loading_art/Cargo.toml`.
//! The photos are downloaded once with `curl` into `target/loading-photos`. The credits for the photos
//! (all CC BY-SA, so the collage is CC BY-SA 4.0 as well) are written to `assets/loading-credits.md`.
//!
//! - `photos`: which photos, downloading and cropping them, their credits
//! - `style`: the neon-sunset filter

mod photos;
mod style;

use image::{Rgb, RgbImage};
use photos::PHOTOS;
use std::path::PathBuf;
use style::smoothstep;

const WIDTH: u32 = 1920;
const HEIGHT: u32 = 1080;
/// Half the width of the dark gutter between panels, and the width of the cream rule inside it,
/// both with edges this soft (anti-aliasing), pixels.
const GUTTER: f32 = 6.0;
const RULE: f32 = 2.5;
const EDGE_SOFTNESS: f32 = 0.5;
const GUTTER_COLOR: [u8; 3] = [10, 4, 16];
const RULE_COLOR: [u8; 3] = [255, 236, 214];
/// The outer edges of the panels lie this far outside the picture, so that no gutter shows there.
const OVERHANG: f32 = 60.0;
/// The slanted divider between the upper and the lower panels: its height at the left and the
/// right edge.
const DIVIDER_LEFT: f32 = 600.0;
const DIVIDER_RIGHT: f32 = 505.0;
/// The borders between the panels: the upper ones run from (x, 0) to (x, `BORDER_MIDDLE`), the
/// lower ones from there to (x, `HEIGHT`) (all reach on to the divider and the edges).
const BORDER_MIDDLE: f32 = 560.0;
const UPPER_BORDERS: [(f32, f32); 3] = [(505.0, 462.0), (1015.0, 1062.0), (1445.0, 1398.0)];
const LOWER_BORDERS: [(f32, f32); 3] = [(590.0, 545.0), (1085.0, 1128.0), (1502.0, 1462.0)];
/// Panels per row.
const COLUMNS: usize = 4;

type Point = (f32, f32);
/// The infinite line through two points.
type Line = (Point, Point);

fn main() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let cache = root.join("target/loading-photos");
    std::fs::create_dir_all(&cache).expect("create the photo cache");

    let mut canvas = RgbImage::from_pixel(WIDTH, HEIGHT, Rgb(GUTTER_COLOR));
    // how deep inside its panel each pixel is, so that where panels overlap the deeper one wins
    let mut depth = vec![f32::NEG_INFINITY; (WIDTH * HEIGHT) as usize];
    for (sides, photo) in panels().iter().zip(&PHOTOS) {
        let corners: Vec<Point> = (0..4).map(|index| intersect(sides[(index + 3) % 4], sides[index])).collect();
        let (mut min_x, mut min_y, mut max_x, mut max_y) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
        for corner in &corners {
            min_x = min_x.min(corner.0);
            min_y = min_y.min(corner.1);
            max_x = max_x.max(corner.0);
            max_y = max_y.max(corner.1);
        }
        let (left, top) = (min_x.max(0.0) as u32, min_y.max(0.0) as u32);
        let (right, bottom) = ((max_x.ceil() as u32).min(WIDTH), (max_y.ceil() as u32).min(HEIGHT));
        let (panel_width, panel_height) = (right - left, bottom - top);

        let source = photos::load(&cache, photo.file);
        let picture = style::stylize(&photos::fit(&source, panel_width, panel_height, photo.focus, photo.zoom));
        println!("{:<28} {}x{}", photo.caption, panel_width, panel_height);

        let centroid = corners.iter().fold((0.0, 0.0), |sum, corner| (sum.0 + corner.0 * 0.25, sum.1 + corner.1 * 0.25));
        let edges: Vec<(Point, f32)> = sides.iter().map(|side| inward_edge(*side, centroid)).collect();
        for y in top..bottom {
            for x in left..right {
                let point = (x as f32 + 0.5, y as f32 + 0.5);
                let inside = edges.iter().map(|(normal, offset)| normal.0 * point.0 + normal.1 * point.1 - offset).fold(f32::MAX, f32::min);
                let index = (y * WIDTH + x) as usize;
                if inside <= depth[index] {
                    continue;
                }
                depth[index] = inside;
                let photo_pixel = picture.get_pixel(x - left, y - top).0;
                // dark gutter, then a thin cream rule, then the picture (anti-aliased transitions)
                let rule_amount = smoothstep(GUTTER - EDGE_SOFTNESS, GUTTER + EDGE_SOFTNESS, inside);
                let picture_amount = smoothstep(GUTTER + RULE - EDGE_SOFTNESS, GUTTER + RULE + EDGE_SOFTNESS, inside);
                let mut color = [0u8; 3];
                for channel in 0..3 {
                    let (gutter, rule) = (GUTTER_COLOR[channel] as f32, RULE_COLOR[channel] as f32);
                    let frame = gutter + (rule - gutter) * rule_amount;
                    color[channel] = (frame + (photo_pixel[channel] as f32 - frame) * picture_amount).round() as u8;
                }
                canvas.put_pixel(x, y, Rgb(color));
            }
        }
    }

    let output = root.join("assets/loading.png");
    canvas.save(&output).expect("write assets/loading.png");
    println!("wrote {}", output.display());
    photos::write_credits(&root.join("assets/loading-credits.md"));
}

/// The panels: a slanted divider across the picture, four panels above it and four below, left
/// to right; each given by its four sides in order around it.
fn panels() -> Vec<[Line; 4]> {
    let (width, height) = (WIDTH as f32, HEIGHT as f32);
    let top: Line = ((0.0, -OVERHANG), (1.0, -OVERHANG));
    let bottom: Line = ((0.0, height + OVERHANG), (1.0, height + OVERHANG));
    let left: Line = ((-OVERHANG, 0.0), (-OVERHANG, 1.0));
    let right: Line = ((width + OVERHANG, 0.0), (width + OVERHANG, 1.0));
    let divider: Line = ((0.0, DIVIDER_LEFT), (width, DIVIDER_RIGHT));
    let upper = UPPER_BORDERS.map(|(top_x, bottom_x)| -> Line { ((top_x, 0.0), (bottom_x, BORDER_MIDDLE)) });
    let lower = LOWER_BORDERS.map(|(top_x, bottom_x)| -> Line { ((top_x, BORDER_MIDDLE), (bottom_x, height)) });
    // the sides between the columns, from the left edge to the right one
    let upper_sides = [left, upper[0], upper[1], upper[2], right];
    let lower_sides = [left, lower[0], lower[1], lower[2], right];
    let mut panels = Vec::new();
    for column in 0..COLUMNS {
        panels.push([top, upper_sides[column + 1], divider, upper_sides[column]]);
    }
    for column in 0..COLUMNS {
        panels.push([divider, lower_sides[column + 1], bottom, lower_sides[column]]);
    }
    panels
}

/// Where two lines cross.
fn intersect(first: Line, second: Line) -> Point {
    let (start, direction) = (first.0, (first.1 .0 - first.0 .0, first.1 .1 - first.0 .1));
    let (other_start, other_direction) = (second.0, (second.1 .0 - second.0 .0, second.1 .1 - second.0 .1));
    let denominator = direction.0 * other_direction.1 - direction.1 * other_direction.0;
    let along = ((other_start.0 - start.0) * other_direction.1 - (other_start.1 - start.1) * other_direction.0) / denominator;
    (start.0 + direction.0 * along, start.1 + direction.1 * along)
}

/// Unit normal of the line pointing towards `inside`, and the offset: normal·point - offset is
/// the signed distance.
fn inward_edge(line: Line, inside: Point) -> (Point, f32) {
    let direction = (line.1 .0 - line.0 .0, line.1 .1 - line.0 .1);
    let length = (direction.0 * direction.0 + direction.1 * direction.1).sqrt();
    let mut normal = (-direction.1 / length, direction.0 / length);
    let mut offset = normal.0 * line.0 .0 + normal.1 * line.0 .1;
    if normal.0 * inside.0 + normal.1 * inside.1 - offset < 0.0 {
        normal = (-normal.0, -normal.1);
        offset = -offset;
    }
    (normal, offset)
}
