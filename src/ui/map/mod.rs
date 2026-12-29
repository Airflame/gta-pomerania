//! The map of the region: drawn once into a texture for the zoomed-out views and kept as meshes
//! for crisp zoomed-in ones, in square tiles of which only those on screen are drawn. The HUD
//! shows it as the minimap and as the full-screen map, with the borders of the powiats and gminas
//! and the names of places, lakes, rivers and streets over it. The railway has a full-screen map
//! of its own, and so have the Żabka stores.
//!
//! - `views`: the minimap and the full-screen map
//! - `railway`: the railway map: the lines, the stations and the trains
//! - `network`: the map of the Żabka stores to leap to
//! - `marker`: the marker the player sets on the full-screen maps
//! - `borders`: the dashed borders of the powiats and gminas
//! - `places`: the names of the city, the towns, the villages and the districts
//! - `water`: the names of the lakes and rivers
//! - `streets`: the street names
//! - `labels`: what the names share: outlined text, straight or along a curve, and keeping
//!   names clear of each other

mod borders;
mod labels;
mod marker;
mod network;
mod places;
mod railway;
mod streets;
mod views;
mod water;

use crate::render::{to_3d, GpuMesh, MeshBuilder, Renderer, MATERIAL_GLOW};
use crate::world::{MapLine, World};
use borders::{border_lines, BorderLine};
use macroquad::prelude::*;
use network::Hologram;
pub use marker::{draw_pin, MARKER_COLOR};
pub use network::{Outcome, StoreMap, FLASH};
pub use railway::TrainMarker;
use std::collections::HashMap;

/// Size of the map texture, pixels.
const TEXTURE_SIZE: u32 = 4096;
const BACKGROUND: [u8; 3] = [16, 12, 32];
const ROAD_CASING: [u8; 3] = [34, 14, 52];
const BUILDING_OUTLINE: [u8; 3] = [140, 90, 190];
/// The map covers the world and this margin around it, m.
const MAP_MARGIN: f32 = 400.0;
/// The background of the vector map reaches this far past the map, m.
const BACKGROUND_REACH: f32 = 5000.0;
/// On the vector map road casings are this much wider than the roads, and building outlines
/// this wide, m.
const CASING_WIDTH: f32 = 1.6;
const OUTLINE_WIDTH: f32 = 0.45;
/// On the texture roads are at least this many texture pixels wide, and their casings this many
/// wider.
const MIN_ROAD_PIXELS: f32 = 1.6;
const CASING_PIXELS: f32 = 1.4;
/// The vector map is used instead of the texture once the texture would be magnified this many
/// times.
const VECTOR_MAGNIFICATION: f32 = 1.5;
/// Below this many screen pixels per metre the lines of the vector map are widened to stay about
/// `MIN_ROAD_PIXELS` wide, less so the nearer the scale is to this one.
const FULL_WIDTH_SCALE: f32 = 0.42;
/// Building outlines appear above this scale.
const OUTLINE_SCALE: f32 = 0.9;
/// The vector map is cut into square tiles this big (m). A tile holds everything that comes this
/// close to it (m): more than the lines are ever widened by.
const TILE_SIZE: f32 = 2000.0;
const TILE_MARGIN: f32 = 100.0;
/// At zoom 1 the full-screen map fills this share of the shorter side of the screen.
const FULL_MAP_FIT: f32 = 0.95;

type TileKey = (i32, i32);

/// A square of the vector map, drawn clipped to its square. It holds whatever reaches into the
/// square, so that it draws its square the way the whole map would.
struct VectorTile {
    /// the corners of its square, m
    low: Vec2,
    high: Vec2,
    /// in drawing order: areas and buildings, building outlines (zoomed in), road casings, road
    /// fills
    areas: Option<GpuMesh>,
    outlines: Option<GpuMesh>,
    casings: Option<GpuMesh>,
    fills: Option<GpuMesh>,
}

/// The meshes of a tile as they are built.
#[derive(Default)]
struct TileMeshes {
    areas: MeshBuilder,
    outlines: MeshBuilder,
    casings: MeshBuilder,
    fills: MeshBuilder,
}

/// Where a vehicle is and which way it faces (radians, see `arrow`).
#[derive(Clone, Copy)]
pub struct Pose {
    pub position: Vec2,
    pub heading: f32,
}

pub struct Map {
    texture: Texture2D,
    /// must stay alive: dropping the render target deletes its texture
    _render_target: RenderTarget,
    /// corner and size of the square the map covers, m
    min: Vec2,
    pub size: f32,
    /// crisp vector version of the map, drawn when zoomed in: the background, then the tiles
    background: Option<GpuMesh>,
    tiles: Vec<VectorTile>,
    /// the borders of the powiats and gminas, drawn over the map
    borders: Vec<BorderLine>,
    hologram: Hologram,
}

/// A view of the map: the part of the screen it fills, the world point at its centre and its
/// scale.
#[derive(Clone, Copy)]
struct View {
    area: Rect,
    centre: Vec2,
    pixels_per_metre: f32,
}

impl View {
    fn to_screen(self, point: Vec2) -> Vec2 {
        (point - self.centre) * self.pixels_per_metre + self.area.center()
    }

    /// The world point at a point of the screen.
    fn to_world(self, on_screen: Vec2) -> Vec2 {
        (on_screen - self.area.center()) / self.pixels_per_metre + self.centre
    }

    /// The corners of the world box the view shows.
    fn world_bounds(self) -> (Vec2, Vec2) {
        let half = self.area.size() * (0.5 / self.pixels_per_metre);
        (self.centre - half, self.centre + half)
    }

    /// Whether the screen point lies in the view or within `margin` pixels of it.
    fn shows(self, point: Vec2, margin: f32) -> bool {
        let area = self.area;
        point.x >= area.x - margin && point.y >= area.y - margin && point.x <= area.x + area.w + margin && point.y <= area.y + area.h + margin
    }
}

impl Map {
    pub fn new(world: &World, renderer: &Renderer) -> Map {
        let size = (world.bounds_max - world.bounds_min).max_element() + MAP_MARGIN;
        let centre = (world.bounds_min + world.bounds_max) * 0.5;
        let min = centre - Vec2::splat(size * 0.5);
        // the vector map is put together on another thread while this one draws the raster map
        std::thread::scope(|scope| {
            let vector = scope.spawn(|| vector_map(world, min, size));
            let (texture, render_target) = raster_map(world, centre, size);
            let (background, tiles) = vector.join().expect("building the vector map failed");
            let tiles = tiles
                .into_iter()
                .map(|(key, meshes)| {
                    let low = vec2(key.0 as f32, key.1 as f32) * TILE_SIZE;
                    VectorTile {
                        low,
                        high: low + Vec2::splat(TILE_SIZE),
                        areas: renderer.upload(&meshes.areas),
                        outlines: renderer.upload(&meshes.outlines),
                        casings: renderer.upload(&meshes.casings),
                        fills: renderer.upload(&meshes.fills),
                    }
                })
                .collect();
            Map { texture, _render_target: render_target, min, size, background: renderer.upload(&background), tiles, borders: border_lines(world), hologram: Hologram::new() }
        })
    }

    /// Draws the map into a full-screen view: the vector map, or from further up the texture.
    fn draw_base(&self, renderer: &Renderer, view: &View) {
        if self.uses_vector(view.pixels_per_metre) {
            self.draw_vector(renderer, view);
            return;
        }
        let corner = view.to_screen(self.min);
        let size = self.size * view.pixels_per_metre;
        draw_texture_ex(&self.texture, corner.x, corner.y, WHITE, DrawTextureParams { dest_size: Some(vec2(size, size)), ..Default::default() });
    }

    /// Draws the vector map into the view.
    fn draw_vector(&self, renderer: &Renderer, view: &View) {
        let View { area, centre, pixels_per_metre } = *view;
        let transform = map_transform(centre, pixels_per_metre, area.w, area.h);
        let widen = line_widening(pixels_per_metre);
        renderer.begin_flat(area.x, area.y, area.w, area.h);
        if let Some(background) = &self.background {
            renderer.draw_flat(background, transform, widen);
        }
        let (area_low, area_high) = (area.point(), area.point() + area.size());
        for tile in &self.tiles {
            let (low, high) = (view.to_screen(tile.low).max(area_low), view.to_screen(tile.high).min(area_high));
            if low.x >= high.x || low.y >= high.y {
                continue; // off screen
            }
            renderer.clip_flat(low.x, low.y, high.x, high.y);
            let outlines = if pixels_per_metre >= OUTLINE_SCALE { &tile.outlines } else { &None };
            for mesh in [&tile.areas, outlines, &tile.casings, &tile.fills].into_iter().flatten() {
                renderer.draw_flat(mesh, transform, widen);
            }
        }
        renderer.end_flat();
    }

    /// Whether the map is drawn from the meshes at this scale (screen pixels per metre), else
    /// from the texture.
    fn uses_vector(&self, pixels_per_metre: f32) -> bool {
        pixels_per_metre >= TEXTURE_SIZE as f32 / self.size * VECTOR_MAGNIFICATION
    }

    /// Screen pixels per metre of the full-screen map at `zoom` (1: the city fits the screen).
    pub fn full_map_scale(&self, zoom: f32) -> f32 {
        screen_height().min(screen_width()) * FULL_MAP_FIT / self.size * zoom
    }

    /// World position -> map texture pixel.
    fn to_texture(&self, point: Vec2) -> Vec2 {
        (point - self.min) / self.size * TEXTURE_SIZE as f32
    }
}

/// How far (m) the lines of the vector map are widened on each side at this scale (screen pixels
/// per metre).
fn line_widening(pixels_per_metre: f32) -> f32 {
    MIN_ROAD_PIXELS / pixels_per_metre * 0.5 * (1.0 - pixels_per_metre / FULL_WIDTH_SCALE).max(0.0)
}

/// Line segment as a quad with square caps (caps overlap at joints and hide gaps). When the map
/// widens its lines (see map.vert), this one grows `widening` times as much.
fn line_quad(mesh: &mut MeshBuilder, start: Vec2, end: Vec2, width: f32, color: [u8; 3], widening: f32) {
    let direction = (end - start).normalize_or_zero();
    if direction == Vec2::ZERO {
        return;
    }
    let normal = vec2(-direction.y, direction.x);
    let (side, cap) = (normal * (width * 0.5), direction * (width * 0.5));
    let corners = [start - cap - side, end + cap - side, end + cap + side, start - cap + side];
    let outwards = [-direction - normal, direction - normal, direction + normal, -direction + normal];
    mesh.quad_with_uv(corners.map(|corner| to_3d(corner, 0.0)), color, true, outwards.map(|outwards| (outwards * widening).to_array()));
}

/// The keys of the tiles the box from `low` to `high` reaches into.
fn tiles_touching(low: Vec2, high: Vec2) -> impl Iterator<Item = TileKey> {
    let (first, last) = ((low / TILE_SIZE).floor(), (high / TILE_SIZE).floor());
    (first.y as i32..=last.y as i32).flat_map(move |row| (first.x as i32..=last.x as i32).map(move |column| (column, row)))
}

/// The vector map: its background and its tiles, sorted by key.
fn vector_map(world: &World, map_min: Vec2, size: f32) -> (MeshBuilder, Vec<(TileKey, TileMeshes)>) {
    /// Road casings grow this many times as much as the roads when the lines are widened, the
    /// way they are drawn on the texture.
    const CASING_WIDENING: f32 = (MIN_ROAD_PIXELS + CASING_PIXELS) / MIN_ROAD_PIXELS;
    let mut background = MeshBuilder::new();
    let (low, high) = (map_min - Vec2::splat(BACKGROUND_REACH), map_min + Vec2::splat(size + BACKGROUND_REACH));
    background.flat_quad(low, vec2(high.x, low.y), high, vec2(low.x, high.y), 0.0, BACKGROUND);
    let mut tiles: HashMap<TileKey, TileMeshes> = HashMap::new();
    // areas (already in layer order) and buildings
    for (triangle, color) in &world.map2d.triangles {
        let corner = |index: usize| Vec3::new(triangle[index].x, 0.0, triangle[index].y);
        let (low, high) = (triangle[0].min(triangle[1]).min(triangle[2]), triangle[0].max(triangle[1]).max(triangle[2]));
        for key in tiles_touching(low, high) {
            tiles.entry(key).or_default().areas.triangle(corner(0), corner(1), corner(2), *color);
        }
    }
    let reach = |start: Vec2, end: Vec2, width: f32| {
        let margin = Vec2::splat(width * 0.5 + TILE_MARGIN);
        (start.min(end) - margin, start.max(end) + margin)
    };
    for line in lines_by_width(world) {
        let (low, high) = reach(line.start, line.end, line.width + CASING_WIDTH);
        for key in tiles_touching(low, high) {
            let tile = tiles.entry(key).or_default();
            line_quad(&mut tile.casings, line.start, line.end, line.width + CASING_WIDTH, ROAD_CASING, CASING_WIDENING);
            line_quad(&mut tile.fills, line.start, line.end, line.width, line.color, 1.0);
        }
    }
    for (start, end) in &world.map2d.outlines {
        let (low, high) = reach(*start, *end, OUTLINE_WIDTH);
        for key in tiles_touching(low, high) {
            line_quad(&mut tiles.entry(key).or_default().outlines, *start, *end, OUTLINE_WIDTH, BUILDING_OUTLINE, 0.0);
        }
    }
    let mut tiles: Vec<(TileKey, TileMeshes)> = tiles.into_iter().collect();
    tiles.sort_unstable_by_key(|(key, _)| *key);
    // the map is drawn self-lit (no grading, no fog); only the lines move when widened
    let meshes = tiles.iter_mut().flat_map(|(_, tile)| [&mut tile.areas, &mut tile.outlines, &mut tile.casings, &mut tile.fills]);
    for mesh in meshes.chain(std::iter::once(&mut background)) {
        for vertex in &mut mesh.vertices {
            vertex.color[3] = MATERIAL_GLOW;
        }
    }
    for mesh in tiles.iter_mut().map(|(_, tile)| &mut tile.areas).chain(std::iter::once(&mut background)) {
        for vertex in &mut mesh.vertices {
            vertex.uv = [0.0; 2];
        }
    }
    (background, tiles)
}

/// The queued draw calls of the raster map are carried out every this many shapes (macroquad
/// keeps them all in memory until then: gigabytes for the whole map at once).
const RASTER_SHAPES_PER_FLUSH: usize = 20_000;

/// The whole map drawn into a texture, `size` metres around `centre` (for the minimap and the
/// zoomed-out map). Returns the texture and its render target.
fn raster_map(world: &World, centre: Vec2, size: f32) -> (Texture2D, RenderTarget) {
    let mut shapes = 0;
    let mut flush_now_and_then = || {
        shapes += 1;
        if shapes % RASTER_SHAPES_PER_FLUSH == 0 {
            unsafe { get_internal_gl().flush() };
        }
    };
    let render_target = render_target(TEXTURE_SIZE, TEXTURE_SIZE);
    render_target.texture.set_filter(FilterMode::Linear);
    set_camera(&Camera2D { target: centre, zoom: vec2(2.0 / size, 2.0 / size), render_target: Some(render_target.clone()), ..Default::default() });
    clear_background(rgb(BACKGROUND));
    for (triangle, color) in &world.map2d.triangles {
        draw_triangle(triangle[0], triangle[1], triangle[2], rgb(*color));
        flush_now_and_then();
    }
    // minor roads first, major last; dark outlines, then the fill
    let lines = lines_by_width(world);
    let pixel = size / TEXTURE_SIZE as f32;
    for line in &lines {
        let width = line.width.max(pixel * MIN_ROAD_PIXELS);
        draw_line(line.start.x, line.start.y, line.end.x, line.end.y, width + pixel * CASING_PIXELS, rgb(ROAD_CASING));
        flush_now_and_then();
    }
    for line in &lines {
        let width = line.width.max(pixel * MIN_ROAD_PIXELS);
        draw_line(line.start.x, line.start.y, line.end.x, line.end.y, width, rgb(line.color));
        draw_circle(line.start.x, line.start.y, width * 0.5, rgb(line.color));
        flush_now_and_then();
    }
    set_default_camera();
    // execute the queued map draw calls now (a later clear_background would discard them)
    unsafe { get_internal_gl().flush() };
    (render_target.texture.clone(), render_target)
}

/// Clip-space matrix for a top-down map: world (x, z) centred at `centre`, `pixels_per_metre`,
/// into a viewport of `width` x `height` logical pixels (north up).
fn map_transform(centre: Vec2, pixels_per_metre: f32, width: f32, height: f32) -> Mat4 {
    let (scale_x, scale_z) = (2.0 * pixels_per_metre / width, 2.0 * pixels_per_metre / height);
    Mat4::from_cols(
        vec4(scale_x, 0.0, 0.0, 0.0),
        vec4(0.0, 0.0, 0.0, 0.0),
        vec4(0.0, -scale_z, 0.0, 0.0),
        vec4(-centre.x * scale_x, centre.y * scale_z, 0.0, 1.0),
    )
}

/// The lines of the map, narrowest first (major roads are drawn over minor ones).
fn lines_by_width(world: &World) -> Vec<MapLine> {
    let mut lines = world.map2d.lines.clone();
    lines.sort_by(|line_a, line_b| line_a.width.total_cmp(&line_b.width));
    lines
}

fn rgb(color: [u8; 3]) -> Color {
    Color::from_rgba(color[0], color[1], color[2], 255)
}
