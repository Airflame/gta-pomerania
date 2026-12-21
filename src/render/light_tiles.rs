//! Which of the chosen lights may light which part of the screen. The screen is cut into tiles,
//! and each tile lists the lights whose reach shows in it, nearest first: each pixel then goes
//! through the lights of its tile (and of those, the ones about as far from the camera as itself,
//! see `light_data`) rather than through all of them. The lists are as long as they need to be:
//! down a mall's gallery a tile sees hundreds of lights one behind another, and leaving any out
//! would darken the walls at its end, in squares that move with the camera.
//!
//! They lie packed in one texture: first where each tile's list starts, then the lists one after
//! the other, two bytes per light (see `lights.glsl`).

use super::lights::{Light, MAX_LIGHTS};
use macroquad::miniquad::{FilterMode, RenderingBackend, TextureFormat, TextureId, TextureParams, TextureWrap};
use macroquad::prelude::{Mat4, Vec3, Vec4};

/// A tile is this many pixels square (the shader gets it as a uniform).
const TILE_PIXELS: usize = 32;
/// The texture is this many texels wide (keep in sync with `LIST_TEXTURE_WIDTH` in `lights.glsl`).
const TEXTURE_WIDTH: usize = 1024;
const BYTES_PER_TEXEL: usize = 4;
const BYTES_PER_ROW: usize = TEXTURE_WIDTH * BYTES_PER_TEXEL;
/// Lights to a texel of the lists (keep in sync with `lights.glsl`).
const LIGHTS_PER_TEXEL: usize = 2;
const BYTES_PER_LIGHT: usize = BYTES_PER_TEXEL / LIGHTS_PER_TEXEL;
/// At most this many lights in all the lists together; past that the furthest lights are left out.
const MAX_LISTED: usize = 4 << 20;
const _: () = assert!(MAX_LIGHTS <= u16::MAX as usize, "a light's number fits two bytes");
/// The part of a light's bounds behind this plane, this far in front of the camera (m), is cut
/// off (it does not show).
const NEAR_CAMERA: f32 = 0.05;
/// A cone wider than this (half its angle, radians) is bounded by its sphere alone.
const WIDEST_BOUNDED_CONE: f32 = 1.5;

/// The tiles' texture and what is written into it.
pub(super) struct LightTiles {
    texture: TextureId,
    /// the rows the texture has room for
    texture_rows: usize,
    /// the tiles across the screen, and the first row of the texture that holds lists
    columns: usize,
    lists_row: usize,
    texels: Vec<u8>,
}

/// The lists of the tiles one after the other: tile `index` lists the lights
/// `listed[starts[index]..starts[index + 1]]`.
struct Lists {
    starts: Vec<u32>,
    listed: Vec<u16>,
}

/// The tiles a light shows in: the first and last column, the first and last row.
type Covered = (usize, usize, usize, usize);

/// Lists the lights in the tiles they show in (`covered`: per light, None when it is off the
/// screen), in their order, on a screen of `columns` by `rows` tiles.
fn list(covered: &[Option<Covered>], columns: usize, rows: usize) -> Lists {
    // how many lights each tile lists, counted one tile on, so that adding them up gives the starts
    let mut starts = vec![0u32; columns * rows + 1];
    let mut total = 0;
    let mut fitting = 0;
    for tiles in covered {
        if let Some((first_column, last_column, first_row, last_row)) = *tiles {
            total += (last_column - first_column + 1) * (last_row - first_row + 1);
            if total > MAX_LISTED {
                break;
            }
            for row in first_row..=last_row {
                starts[row * columns + first_column + 1..=row * columns + last_column + 1].iter_mut().for_each(|count| *count += 1);
            }
        }
        fitting += 1;
    }
    for tile in 1..starts.len() {
        starts[tile] += starts[tile - 1];
    }
    let mut listed = vec![0u16; starts[columns * rows] as usize];
    let mut next = starts.clone();
    for (index, tiles) in covered[..fitting].iter().enumerate() {
        let Some((first_column, last_column, first_row, last_row)) = *tiles else { continue };
        for row in first_row..=last_row {
            for slot in &mut next[row * columns + first_column..=row * columns + last_column] {
                listed[*slot as usize] = index as u16;
                *slot += 1;
            }
        }
    }
    Lists { starts, listed }
}

/// The corners of a box round the part of `light` that it lights (a cone cut off at its range,
/// half its angle having the tangent `cone_tangent`), relative to `camera`.
fn bounds(light: &Light, cone_tangent: f32, camera: Vec3) -> (Vec3, Vec3) {
    let apex = light.position - camera;
    let sphere = (apex - light.range, apex + light.range);
    if light.cone >= WIDEST_BOUNDED_CONE {
        return sphere;
    }
    // the cone lies within the hull of its apex and the disc across its end
    let middle = apex + light.direction * light.range;
    let radius = light.range * cone_tangent;
    let across = (Vec3::ONE - light.direction * light.direction).max(Vec3::ZERO).to_array().map(f32::sqrt);
    let across = Vec3::from(across) * radius;
    let low = apex.min(middle - across).max(sphere.0);
    let high = apex.max(middle + across).min(sphere.1);
    (low, high)
}

/// The tiles (first and last column and row) that the box from `low` to `high` (camera-relative)
/// covers on a screen of `columns` by `rows` tiles seen through `view_projection`; None when it
/// lies off the screen.
fn tiles_covered(low: Vec3, high: Vec3, view_projection: Mat4, columns: usize, rows: usize, pixels: (f32, f32)) -> Option<Covered> {
    let first = view_projection * low.extend(1.0);
    let size = high - low;
    let edges = [view_projection.x_axis * size.x, view_projection.y_axis * size.y, view_projection.z_axis * size.z];
    let corners: [Vec4; 8] = std::array::from_fn(|corner| (0..3).filter(|axis| corner >> axis & 1 == 1).fold(first, |clip, axis| clip + edges[axis]));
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
        LightTiles { texture: new_texture(context, 1), texture_rows: 1, columns: 1, lists_row: 0, texels: Vec::new() }
    }

    pub fn texture(&self) -> TextureId {
        self.texture
    }

    /// The uniform `light_tiling` of `lights.glsl`: x: the pixels across a tile, y: the tiles
    /// across the screen, z: the first row of the texture that holds lists, w: 1 / its rows.
    pub fn tiling(&self) -> [f32; 4] {
        [TILE_PIXELS as f32, self.columns as f32, self.lists_row as f32, 1.0 / self.texture_rows as f32]
    }

    /// Lists `lights` (in the order the shader gets them, each with the tangent of half its cone's
    /// angle) in the tiles of a screen `pixels` wide
    /// and high, seen through `view_projection` from `camera` (camera-relative world to clip
    /// space), and uploads the lists.
    pub fn update<'a>(&mut self, context: &mut dyn RenderingBackend, lights: impl Iterator<Item = (&'a Light, f32)>, camera: Vec3, view_projection: Mat4, pixels: (i32, i32)) {
        let (columns, rows) = ((pixels.0.max(1) as usize).div_ceil(TILE_PIXELS), (pixels.1.max(1) as usize).div_ceil(TILE_PIXELS));
        let size = (pixels.0 as f32, pixels.1 as f32);
        let covered: Vec<Option<Covered>> = lights
            .map(|(light, cone_tangent)| {
                let (low, high) = bounds(light, cone_tangent, camera);
                tiles_covered(low, high, view_projection, columns, rows, size)
            })
            .collect();
        let Lists { starts, listed } = list(&covered, columns, rows);
        self.columns = columns;
        self.lists_row = starts.len().div_ceil(TEXTURE_WIDTH);
        let used_rows = self.lists_row + listed.len().div_ceil(TEXTURE_WIDTH * LIGHTS_PER_TEXEL);
        if used_rows > self.texture_rows {
            context.delete_texture(self.texture);
            self.texture_rows = used_rows.next_power_of_two();
            self.texture = new_texture(context, self.texture_rows);
        }
        self.texels.resize(used_rows * BYTES_PER_ROW, 0);
        let (heads, lists) = self.texels.split_at_mut(self.lists_row * BYTES_PER_ROW);
        for (texel, start) in heads.as_chunks_mut::<BYTES_PER_TEXEL>().0.iter_mut().zip(&starts) {
            *texel = start.to_be_bytes();
        }
        for (bytes, index) in lists.as_chunks_mut::<BYTES_PER_LIGHT>().0.iter_mut().zip(&listed) {
            *bytes = index.to_be_bytes();
        }
        context.texture_update_part(self.texture, 0, 0, TEXTURE_WIDTH as i32, used_rows as i32, &self.texels);
    }
}

/// An empty texture for the tiles, with `rows` rows of texels.
fn new_texture(context: &mut dyn RenderingBackend, rows: usize) -> TextureId {
    let params = TextureParams {
        format: TextureFormat::RGBA8,
        wrap: TextureWrap::Clamp,
        min_filter: FilterMode::Nearest,
        mag_filter: FilterMode::Nearest,
        width: TEXTURE_WIDTH as u32,
        height: rows as u32,
        ..Default::default()
    };
    context.new_texture_from_data_and_format(&vec![0; rows * BYTES_PER_ROW], params)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::ANY_DISTANCE;

    #[test]
    fn a_cone_is_bounded_tighter_than_its_sphere() {
        let lamp = Light { position: Vec3::new(10.0, 8.0, 0.0), color: [1.0; 3], range: 10.0, direction: Vec3::NEG_Y, cone: 0.5, falloff: 4.0, owner: None, indoor: false, reach: ANY_DISTANCE };
        let (low, high) = bounds(&lamp, lamp.cone.tan(), Vec3::ZERO);
        let spread = 10.0 * 0.5f32.tan();
        assert!((low - Vec3::new(10.0 - spread, -2.0, -spread)).abs().max_element() < 1e-4, "{low:?}");
        assert!((high - Vec3::new(10.0 + spread, 8.0, spread)).abs().max_element() < 1e-4, "{high:?}");
    }

    #[test]
    fn every_tile_lists_all_its_lights_nearest_first() {
        // 3 x 2 tiles; more lights over the whole screen than any fixed list would hold, one off
        // the screen, and one in the last tile
        const EVERYWHERE: usize = 700;
        let mut covered = vec![Some((0, 2, 0, 1)); EVERYWHERE];
        covered.push(None);
        covered.push(Some((2, 2, 1, 1)));
        let Lists { starts, listed } = list(&covered, 3, 2);
        let tile = |index: usize| &listed[starts[index] as usize..starts[index + 1] as usize];
        let everywhere: Vec<u16> = (0..EVERYWHERE as u16).collect();
        for index in 0..5 {
            assert_eq!(tile(index), everywhere, "tile {index}");
        }
        assert_eq!(tile(5).len(), EVERYWHERE + 1);
        assert_eq!(tile(5).last(), Some(&(EVERYWHERE as u16 + 1)));
    }
}
