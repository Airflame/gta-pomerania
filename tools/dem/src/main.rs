//! Builds the elevation grid the game drapes the city over (`assets/koszalin_dem.bin`) from the
//! public Terrarium elevation tiles (Mapzen / AWS Open Data "Terrain Tiles", no key needed).
//!
//!     dem [--query scripts/query.overpassql] [--margin 3000] [--out assets/koszalin_dem.bin] [--preview dem.png]
//!
//! The area is the `[bbox:s,w,n,e]` of the query file plus a margin in metres on every side (the
//! game's ground reaches a few kilometres beyond the city). Tiles of zoom 13 (about 11 m per pixel
//! here) are downloaded once with `curl` into `target/dem-tiles` and averaged 2 x 2, giving a grid of
//! about 22 m, which is still finer than the 25-30 m of the underlying survey data.
//!
//! Output, little endian: `KDEM`, u32 version (1), u32 zoom, u32 x0, u32 y0, u32 width, u32 height,
//! then width x height i16 heights in decimetres, row by row from the north. Sample (i, j) is the
//! centre of Web Mercator pixel (x0 + i, y0 + j) at that zoom (256 pixels per tile).

use std::f64::consts::PI;
use std::io::Write;
use std::path::{Path, PathBuf};

const TILE_ZOOM: u32 = 13;
const TILE_SIZE: u32 = 256;
const TILE_URL: &str = "https://s3.amazonaws.com/elevation-tiles-prod/terrarium";
const TILE_CACHE: &str = "target/dem-tiles";
const USER_AGENT: &str = "gta-pomerania-dem/0.1";
const DEFAULT_QUERY: &str = "scripts/query.overpassql";
const DEFAULT_OUTPUT: &str = "assets/koszalin_dem.bin";
/// Margin around the area of the query, m.
const DEFAULT_MARGIN: f64 = 3000.0;
/// Metres per degree of latitude, and of longitude at the equator.
const METRES_PER_DEGREE_LATITUDE: f64 = 111_220.0;
const METRES_PER_DEGREE_LONGITUDE: f64 = 111_320.0;
/// Terrarium tiles store a height as red * 256 + green + blue / 256 - 32768 (m).
const TERRARIUM_OFFSET: f32 = 32768.0;
/// The file: its magic, format version; heights stored in tenths of a metre, within these limits.
const MAGIC: &[u8] = b"KDEM";
const FORMAT_VERSION: u32 = 1;
const UNITS_PER_METRE: f32 = 10.0;
const HEIGHT_LIMIT: f32 = 32000.0;
/// The preview's hill shading: its middle tone, the slope's weight and the height's.
const PREVIEW_MIDDLE: f32 = 0.5;
const PREVIEW_SLOPE_WEIGHT: f32 = 0.08;
const PREVIEW_SHADE_SHARE: f32 = 0.6;
const PREVIEW_HEIGHT_SHARE: f32 = 0.5;

/// Global Web Mercator pixel coordinates at `zoom`.
fn to_pixel(latitude: f64, longitude: f64, zoom: u32) -> (f64, f64) {
    let world_size = TILE_SIZE as f64 * (1u64 << zoom) as f64;
    let x = (longitude + 180.0) / 360.0 * world_size;
    let latitude = latitude.to_radians();
    let y = (1.0 - (latitude.tan() + 1.0 / latitude.cos()).ln() / PI) / 2.0 * world_size;
    (x, y)
}

/// The `[bbox:south,west,north,east]` of the Overpass query file.
fn read_bbox(query: &Path) -> [f64; 4] {
    const BBOX_START: &str = "[bbox:";
    let text = std::fs::read_to_string(query).unwrap_or_else(|error| panic!("{}: {error}", query.display()));
    let start = text.find(BBOX_START).expect("no [bbox:s,w,n,e] in the query file") + BBOX_START.len();
    let end = start + text[start..].find(']').expect("unterminated [bbox:");
    let numbers: Vec<f64> = text[start..end].split(',').map(|number| number.trim().parse().expect("bbox number")).collect();
    assert_eq!(numbers.len(), 4, "bbox needs s,w,n,e");
    [numbers[0], numbers[1], numbers[2], numbers[3]]
}

/// The elevation tile (`x`, `y`) at `TILE_ZOOM`, downloaded into `cache` the first time.
fn tile(cache: &Path, x: u32, y: u32) -> image::RgbImage {
    let path = cache.join(format!("{TILE_ZOOM}_{x}_{y}.png"));
    if !path.exists() {
        let url = format!("{TILE_URL}/{TILE_ZOOM}/{x}/{y}.png");
        println!("downloading {url}");
        let partial = path.with_extension("part");
        let status = std::process::Command::new("curl")
            .args(["-sSfL", "--retry", "3", "-A", USER_AGENT, "-o"])
            .arg(&partial)
            .arg(&url)
            .status()
            .expect("run curl");
        assert!(status.success(), "download failed: {url}");
        std::fs::rename(&partial, &path).expect("move the download into place");
    }
    image::open(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display())).to_rgb8()
}

/// A height from the colour of a Terrarium pixel, m.
fn terrarium_height(pixel: &image::Rgb<u8>) -> f32 {
    pixel[0] as f32 * 256.0 + pixel[1] as f32 + pixel[2] as f32 / 256.0 - TERRARIUM_OFFSET
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let option = |name: &str| args.iter().position(|arg| arg == name).and_then(|index| args.get(index + 1)).cloned();
    let query = PathBuf::from(option("--query").unwrap_or_else(|| DEFAULT_QUERY.into()));
    let margin: f64 = option("--margin").map(|metres| metres.parse().expect("--margin metres")).unwrap_or(DEFAULT_MARGIN);
    let output = PathBuf::from(option("--out").unwrap_or_else(|| DEFAULT_OUTPUT.into()));
    let cache = PathBuf::from(TILE_CACHE);
    std::fs::create_dir_all(&cache).expect("create target/dem-tiles");

    let [south, west, north, east] = read_bbox(&query);
    let margin_latitude = margin / METRES_PER_DEGREE_LATITUDE;
    let margin_longitude = margin / (METRES_PER_DEGREE_LONGITUDE * ((south + north) * 0.5).to_radians().cos());
    let (south, west, north, east) = (south - margin_latitude, west - margin_longitude, north + margin_latitude, east + margin_longitude);
    println!("area {south:.4}..{north:.4} N, {west:.4}..{east:.4} E");

    // output grid: pixels of zoom TILE_ZOOM - 1, each the mean of 2 x 2 tile pixels
    let zoom = TILE_ZOOM - 1;
    let (left, top) = to_pixel(north, west, zoom);
    let (right, bottom) = to_pixel(south, east, zoom);
    let (left, top, right, bottom) = (left.floor() as u32, top.floor() as u32, right.ceil() as u32, bottom.ceil() as u32);
    let (grid_width, grid_height) = (right - left, bottom - top);
    println!("grid {grid_width} x {grid_height} at zoom {zoom}");

    // source pixels 2 * left .. 2 * right at TILE_ZOOM
    let (source_left, source_top, source_right, source_bottom) = (2 * left, 2 * top, 2 * right, 2 * bottom);
    let (source_width, source_height) = ((source_right - source_left) as usize, (source_bottom - source_top) as usize);
    let mut source = vec![0f32; source_width * source_height];
    for tile_y in source_top / TILE_SIZE..=(source_bottom - 1) / TILE_SIZE {
        for tile_x in source_left / TILE_SIZE..=(source_right - 1) / TILE_SIZE {
            let image = tile(&cache, tile_x, tile_y);
            for (pixel_x, pixel_y, pixel) in image.enumerate_pixels() {
                let (x, y) = (tile_x * TILE_SIZE + pixel_x, tile_y * TILE_SIZE + pixel_y);
                if x < source_left || y < source_top || x >= source_right || y >= source_bottom {
                    continue;
                }
                source[(y - source_top) as usize * source_width + (x - source_left) as usize] = terrarium_height(pixel);
            }
        }
    }
    let mut grid = vec![0i16; (grid_width * grid_height) as usize];
    let (mut lowest, mut highest) = (f32::MAX, f32::MIN);
    for row in 0..grid_height as usize {
        for column in 0..grid_width as usize {
            let source_at = |dx: usize, dy: usize| source[(2 * row + dy) * source_width + 2 * column + dx];
            let height = (source_at(0, 0) + source_at(1, 0) + source_at(0, 1) + source_at(1, 1)) * 0.25;
            lowest = lowest.min(height);
            highest = highest.max(height);
            grid[row * grid_width as usize + column] = (height * UNITS_PER_METRE).round().clamp(-HEIGHT_LIMIT, HEIGHT_LIMIT) as i16;
        }
    }
    println!("heights {lowest:.1} .. {highest:.1} m");

    let mut file = std::io::BufWriter::new(std::fs::File::create(&output).unwrap_or_else(|error| panic!("{}: {error}", output.display())));
    file.write_all(MAGIC).unwrap();
    for value in [FORMAT_VERSION, zoom, left, top, grid_width, grid_height] {
        file.write_all(&value.to_le_bytes()).unwrap();
    }
    for height in &grid {
        file.write_all(&height.to_le_bytes()).unwrap();
    }
    file.flush().unwrap();
    println!("wrote {}", output.display());

    // optional shaded relief, to check the data by eye
    if let Some(path) = option("--preview") {
        let mut image = image::GrayImage::new(grid_width, grid_height);
        let height_at = |column: i64, row: i64| {
            grid[(row.clamp(0, grid_height as i64 - 1) * grid_width as i64 + column.clamp(0, grid_width as i64 - 1)) as usize] as f32 * (1.0 / UNITS_PER_METRE)
        };
        for row in 0..grid_height as i64 {
            for column in 0..grid_width as i64 {
                let (slope_x, slope_y) = (height_at(column + 1, row) - height_at(column - 1, row), height_at(column, row + 1) - height_at(column, row - 1));
                let shade = PREVIEW_MIDDLE + (-slope_x + slope_y) * PREVIEW_SLOPE_WEIGHT;
                let tone = (height_at(column, row) - lowest) / (highest - lowest).max(1.0);
                let brightness = (shade * PREVIEW_SHADE_SHARE + tone * PREVIEW_HEIGHT_SHARE).clamp(0.0, 1.0);
                image.put_pixel(column as u32, row as u32, image::Luma([(brightness * 255.0) as u8]));
            }
        }
        image.save(&path).expect("save preview");
        println!("preview {path}");
    }
}
