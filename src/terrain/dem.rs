//! The elevation file written by `tools/dem`: Web Mercator tiles of heights at one zoom, and
//! sampling it at a place.

use crate::osm;
use macroquad::math::Vec2;

/// The elevation file as stored by `tools/dem`: `KDEM`, then u32 version, zoom, first pixel x
/// and y, width and height, then the heights as i16 decimetres, row by row (little endian).
const DEM_MAGIC: &[u8; 4] = b"KDEM";
const DEM_HEADER_BYTES: usize = 28;
const DEM_HEIGHT_UNIT: f32 = 0.1;
/// Web Mercator tiles are this many pixels across.
const TILE_PIXELS: f64 = 256.0;

/// The elevation tiles as stored by `tools/dem`: Web Mercator pixels at one zoom.
pub(super) struct Dem {
    zoom: u32,
    first_pixel_x: f64,
    first_pixel_y: f64,
    columns: usize,
    rows: usize,
    heights: Vec<f32>,
}

impl Dem {
    pub(super) fn read(path: &str) -> Result<Dem, String> {
        let bytes = std::fs::read(path).map_err(|error| format!("{path}: {error}"))?;
        if bytes.len() < DEM_HEADER_BYTES || &bytes[0..4] != DEM_MAGIC {
            return Err(format!("{path}: not an elevation file"));
        }
        // the header's u32 fields after the magic: 0 version, 1 zoom, 2 x, 3 y, 4 width, 5 height
        let field = |index: usize| {
            let start = DEM_MAGIC.len() + index * 4;
            u32::from_le_bytes([bytes[start], bytes[start + 1], bytes[start + 2], bytes[start + 3]])
        };
        let (zoom, first_pixel_x, first_pixel_y, columns, rows) = (field(1), field(2), field(3), field(4) as usize, field(5) as usize);
        let data_end = DEM_HEADER_BYTES + columns * rows * 2;
        if bytes.len() < data_end {
            return Err(format!("{path}: truncated"));
        }
        let heights = bytes[DEM_HEADER_BYTES..data_end].as_chunks::<2>().0.iter().map(|pair| i16::from_le_bytes(*pair) as f32 * DEM_HEIGHT_UNIT).collect();
        Ok(Dem { zoom, first_pixel_x: first_pixel_x as f64, first_pixel_y: first_pixel_y as f64, columns, rows, heights })
    }

    /// The size of the Web Mercator world in pixels at the file's zoom.
    fn world_pixels(&self) -> f64 {
        TILE_PIXELS * (1u64 << self.zoom) as f64
    }

    /// Position of a place in the grid of samples (fractional column and row).
    fn sample_position(&self, latitude: f64, longitude: f64) -> (f64, f64) {
        let world_pixels = self.world_pixels();
        let latitude_radians = latitude.to_radians();
        let x = (longitude + 180.0) / 360.0 * world_pixels;
        let y = (1.0 - (latitude_radians.tan() + 1.0 / latitude_radians.cos()).ln() / std::f64::consts::PI) / 2.0 * world_pixels;
        // sample (column, row) is the centre of pixel (first_pixel_x + column, first_pixel_y + row)
        (x - self.first_pixel_x - 0.5, y - self.first_pixel_y - 0.5)
    }

    /// The height at a place, interpolated between the samples.
    pub(super) fn sample(&self, latitude: f64, longitude: f64) -> f32 {
        let (x, y) = self.sample_position(latitude, longitude);
        let x = x.clamp(0.0, (self.columns - 1) as f64 - 1e-6);
        let y = y.clamp(0.0, (self.rows - 1) as f64 - 1e-6);
        let (column, row) = (x as usize, y as usize);
        let (across, down) = ((x - column as f64) as f32, (y - row as f64) as f32);
        let index = row * self.columns + column;
        let top = self.heights[index] + (self.heights[index + 1] - self.heights[index]) * across;
        let bottom = self.heights[index + self.columns] + (self.heights[index + self.columns + 1] - self.heights[index + self.columns]) * across;
        top + (bottom - top) * down
    }

    /// World-space corners (min, max) of the covered area.
    pub(super) fn extent(&self) -> (Vec2, Vec2) {
        let world_pixels = self.world_pixels();
        let longitude = |x: f64| x / world_pixels * 360.0 - 180.0;
        let latitude = |y: f64| (std::f64::consts::PI * (1.0 - 2.0 * y / world_pixels)).sinh().atan().to_degrees();
        let first_corner = osm::project(latitude(self.first_pixel_y), longitude(self.first_pixel_x));
        let last_corner = osm::project(latitude(self.first_pixel_y + self.rows as f64), longitude(self.first_pixel_x + self.columns as f64));
        (first_corner.min(last_corner), first_corner.max(last_corner))
    }
}
