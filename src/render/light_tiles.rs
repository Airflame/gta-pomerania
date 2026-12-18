//! Which of the chosen lights may light which part of the screen. The screen is cut into tiles,
//! and each tile lists the lights whose reach shows in it, nearest first, in a small texture (two
//! bytes per light, two lights to a texel, a square block of texels per tile; see `lights.glsl`):
//! each pixel then goes through the lights of its tile rather than through all of them. A tile
//! with more lights than its list holds keeps the nearest.

use super::lights::{Light, MAX_LIGHTS};
use macroquad::miniquad::{FilterMode, RenderingBackend, TextureFormat, TextureId, TextureParams, TextureWrap};
use macroquad::prelude::{Mat4, Vec3, Vec4};

/// A tile is this many pixels square (keep in sync with `lights.glsl`, which gets it as a
/// uniform).
const TILE_PIXELS: usize = 32;
/// A tile's list takes a block of this many texels square, two lights to a texel (keep in sync
/// with `TILE_BLOCK` in `lights.glsl`).
const TILE_BLOCK: usize = 8;
const LIGHTS_PER_TEXEL: usize = 2;
const TILE_LIGHTS: usize = TILE_BLOCK * TILE_BLOCK * LIGHTS_PER_TEXEL;
/// The number that ends a tile's list, its bytes both 255 (keep in sync with `lights.glsl`).
const END_OF_LIST: u16 = u16::MAX;
const _: () = assert!(MAX_LIGHTS < END_OF_LIST as usize, "every light needs a number of its own");
/// The part of a light's bounds behind this plane, this far in front of the camera (m), is cut
/// off (it does not show).
const NEAR_CAMERA: f32 = 0.05;
/// A cone wider than this (half its angle, radians) is bounded by its sphere alone.
const WIDEST_BOUNDED_CONE: f32 = 1.5;

/// The tiles' texture and what is written into it.
pub(super) struct LightTiles {
    texture: TextureId,
    columns: usize,
    rows: usize,
    texels: Vec<u8>,
}

/// The corners of a box round the part of `light` that it lights (a cone cut off at its range),
/// relative to `camera`.
fn bounds(light: &Light, camera: Vec3) -> (Vec3, Vec3) {
    let apex = light.position - camera;
    let sphere = (apex - light.range, apex + light.range);
    if light.cone >= WIDEST_BOUNDED_CONE {
        return sphere;
    }
    // the cone lies within the hull of its apex and the disc across its end
    let middle = apex + light.direction * light.range;
    let radius = light.range * light.cone.tan();
    let across = (Vec3::ONE - light.direction * light.direction).max(Vec3::ZERO).powf(0.5) * radius;
    let low = apex.min(middle - across).max(sphere.0);
    let high = apex.max(middle + across).min(sphere.1);
    (low, high)
}

/// The tiles (first and last column and row) that the box from `low` to `high` (camera-relative)
/// covers on a screen of `columns` by `rows` tiles seen through `view_projection`; None when it
/// lies off the screen.
fn tiles_covered(low: Vec3, high: Vec3, view_projection: Mat4, columns: usize, rows: usize, pixels: (f32, f32)) -> Option<(usize, usize, usize, usize)> {
    let corners: [Vec4; 8] = std::array::from_fn(|corner| {
        let point = Vec3::new(if corner & 1 == 0 { low.x } else { high.x }, if corner & 2 == 0 { low.y } else { high.y }, if corner & 4 == 0 { low.z } else { high.z });
        view_projection * point.extend(1.0)
    });
    let mut device_low = [f32::MAX; 2];
    let mut device_high = [f32::MIN; 2];
    let mut add = |clip: Vec4| {
        for axis in 0..2 {
            let device = clip[axis] / clip.w;
            device_low[axis] = device_low[axis].min(device);
            device_high[axis] = device_high[axis].max(device);
        }
    };
    // the corners in front of the camera, and where the edges cross the plane just in front of it
    let mut any = false;
    for (corner, clip) in corners.iter().enumerate() {
        if clip.w >= NEAR_CAMERA {
            add(*clip);
            any = true;
        }
        for axis_bit in [1, 2, 4] {
            let other = corners[corner ^ axis_bit];
            if corner & axis_bit == 0 && (clip.w >= NEAR_CAMERA) != (other.w >= NEAR_CAMERA) {
                add(clip.lerp(other, (NEAR_CAMERA - clip.w) / (other.w - clip.w)));
            }
        }
    }
    if !any {
        return None;
    }
    if device_low[0] > 1.0 || device_low[1] > 1.0 || device_high[0] < -1.0 || device_high[1] < -1.0 {
        return None;
    }
    let tile = |device: f32, size: f32, count: usize| (((device.clamp(-1.0, 1.0) * 0.5 + 0.5) * size / TILE_PIXELS as f32) as usize).min(count - 1);
    Some((tile(device_low[0], pixels.0, columns), tile(device_high[0], pixels.0, columns), tile(device_low[1], pixels.1, rows), tile(device_high[1], pixels.1, rows)))
}

impl LightTiles {
    pub fn new(context: &mut dyn RenderingBackend) -> LightTiles {
        let texels = vec![u8::MAX; TILE_BLOCK * TILE_BLOCK * 4];
        LightTiles { texture: new_texture(context, 1, 1, &texels), columns: 1, rows: 1, texels }
    }

    pub fn texture(&self) -> TextureId {
        self.texture
    }

    /// The uniform `light_tiling` of `lights.glsl`: x: the pixels across a tile, y: the texels
    /// across a tile's block, zw: 1 / the texture's width and height in texels.
    pub fn tiling(&self) -> [f32; 4] {
        [TILE_PIXELS as f32, TILE_BLOCK as f32, 1.0 / (self.columns * TILE_BLOCK) as f32, 1.0 / (self.rows * TILE_BLOCK) as f32]
    }

    /// Lists `lights` (in the order the shader gets them) in the tiles of a screen `pixels` wide
    /// and high, seen through `view_projection` from `camera` (camera-relative world to clip
    /// space), and uploads the lists.
    pub fn update(&mut self, context: &mut dyn RenderingBackend, lights: &[Light], camera: Vec3, view_projection: Mat4, pixels: (i32, i32)) {
        let (columns, rows) = ((pixels.0.max(1) as usize).div_ceil(TILE_PIXELS), (pixels.1.max(1) as usize).div_ceil(TILE_PIXELS));
        if (columns, rows) != (self.columns, self.rows) {
            context.delete_texture(self.texture);
            self.texels = vec![u8::MAX; columns * rows * TILE_BLOCK * TILE_BLOCK * 4];
            self.texture = new_texture(context, columns, rows, &self.texels);
            (self.columns, self.rows) = (columns, rows);
        }
        self.texels.fill(u8::MAX);
        let mut counts = vec![0usize; columns * rows];
        let size = (pixels.0 as f32, pixels.1 as f32);
        let texture_width = columns * TILE_BLOCK;
        for (index, light) in lights.iter().enumerate() {
            let (low, high) = bounds(light, camera);
            let Some((first_column, last_column, first_row, last_row)) = tiles_covered(low, high, view_projection, columns, rows, size) else { continue };
            let [high_byte, low_byte] = (index as u16).to_be_bytes();
            for row in first_row..=last_row {
                for column in first_column..=last_column {
                    let tile = row * columns + column;
                    let slot = counts[tile];
                    if slot == TILE_LIGHTS {
                        continue;
                    }
                    counts[tile] += 1;
                    let texel = slot / LIGHTS_PER_TEXEL;
                    let (texel_x, texel_y) = (column * TILE_BLOCK + texel % TILE_BLOCK, row * TILE_BLOCK + texel / TILE_BLOCK);
                    let byte = (texel_y * texture_width + texel_x) * 4 + slot % LIGHTS_PER_TEXEL * 2;
                    self.texels[byte] = high_byte;
                    self.texels[byte + 1] = low_byte;
                }
            }
        }
        context.texture_update(self.texture, &self.texels);
    }
}

/// The tiles' texture, `columns` tiles by `rows`, holding `texels` (all bytes 255: every list
/// ends at once).
fn new_texture(context: &mut dyn RenderingBackend, columns: usize, rows: usize, texels: &[u8]) -> TextureId {
    let params = TextureParams {
        format: TextureFormat::RGBA8,
        wrap: TextureWrap::Clamp,
        min_filter: FilterMode::Nearest,
        mag_filter: FilterMode::Nearest,
        width: (columns * TILE_BLOCK) as u32,
        height: (rows * TILE_BLOCK) as u32,
        ..Default::default()
    };
    context.new_texture_from_data_and_format(texels, params)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::ANY_DISTANCE;

    #[test]
    fn a_cone_is_bounded_tighter_than_its_sphere() {
        let lamp = Light { position: Vec3::new(10.0, 8.0, 0.0), color: [1.0; 3], range: 10.0, direction: Vec3::NEG_Y, cone: 0.5, falloff: 4.0, owner: None, indoor: false, reach: ANY_DISTANCE };
        let (low, high) = bounds(&lamp, Vec3::ZERO);
        let spread = 10.0 * 0.5f32.tan();
        assert!((low - Vec3::new(10.0 - spread, -2.0, -spread)).abs().max_element() < 1e-4, "{low:?}");
        assert!((high - Vec3::new(10.0 + spread, 8.0, spread)).abs().max_element() < 1e-4, "{high:?}");
    }
}
