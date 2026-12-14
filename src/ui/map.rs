//! The map of the city: drawn once into a texture for the zoomed-out views and kept as meshes for
//! crisp zoomed-in ones, in square tiles of which only those on screen are drawn. The HUD shows
//! it as the minimap and as the full-screen map with place and street names.

use super::hud::Hud;
use super::neon::{arrow, neon_rect, CYAN, PINK, PLAYER_ARROW};
use super::text_cache::key;
use crate::geometry::closest_point_on_segment;
use crate::render::{to_3d, GpuMesh, MeshBuilder, Renderer, MATERIAL_GLOW};
use std::collections::HashMap;
use crate::world::{MapLine, RoadKind, World};
use macroquad::prelude::*;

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
            Map { texture, _render_target: render_target, min, size, background: renderer.upload(&background), tiles }
        })
    }

    /// Draws the vector map into a screen rectangle.
    fn draw_vector(&self, renderer: &Renderer, area: Rect, centre: Vec2, pixels_per_metre: f32) {
        let transform = map_transform(centre, pixels_per_metre, area.w, area.h);
        let widen = line_widening(pixels_per_metre);
        renderer.begin_flat(area.x, area.y, area.w, area.h);
        if let Some(background) = &self.background {
            renderer.draw_flat(background, transform, widen);
        }
        let (area_low, area_high) = (area.point(), area.point() + area.size());
        let to_screen = |point: Vec2| (point - centre) * pixels_per_metre + area.center();
        for tile in &self.tiles {
            let (low, high) = (to_screen(tile.low).max(area_low), to_screen(tile.high).min(area_high));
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

/// The minimap: a frame this wide around it, its background; the other vehicles as dots (kept
/// this far inside its edges), the player's arrow and the north mark.
const MINIMAP_FRAME: f32 = 4.0;
const MINIMAP_BACKGROUND: Color = Color::from_rgba(12, 6, 26, 230);
const DOT_RADIUS: f32 = 3.0;
const DOT_MARGIN: f32 = 3.0;
const MINIMAP_ARROW_SIZE: f32 = 9.0;
const NORTH_MARK_OFFSET: Vec2 = Vec2::new(-5.0, 18.0);
const NORTH_MARK_SIZE: f32 = 18.0;

/// The full-screen map: its background; at zoom 1 the map fills this share of the shorter side
/// of the screen.
const FULL_MAP_BACKGROUND: Color = Color::from_rgba(8, 4, 20, 235);
const FULL_MAP_FIT: f32 = 0.95;
const FULL_MAP_ARROW_SIZE: f32 = 12.0;
/// Places (districts, towns and villages) are named once they reach this many pixels from their
/// centre, the biggest first, each only clear of the names already there (by this many pixels).
const MIN_PLACE_RADIUS_PIXELS: f32 = 15.0;
const PLACE_NAME_PADDING: f32 = 4.0;
const DISTRICT_NAME_SIZE: f32 = 18.0;
/// Street names keep clear of the district names (a band this tall, this far above their
/// baseline) and of the player's arrow (this far around it).
const DISTRICT_NAME_RAISE: f32 = 6.0;
const DISTRICT_NAME_CLEARANCE: f32 = 22.0;
const PLAYER_CLEARANCE: f32 = 28.0;
/// The title, the help line after it (this far past its end) and the map data attribution.
const TITLE: &str = "Koszalin";
const TITLE_POSITION: Vec2 = Vec2::new(22.0, 58.0);
const TITLE_SIZE: f32 = 44.0;
const HELP: &str = "MAP  -  mouse wheel: zoom,  drag: pan,  M: close";
const HELP_GAP: f32 = 40.0;
const HELP_Y: f32 = 50.0;
const HELP_SIZE: f32 = 20.0;
const ATTRIBUTION: &str = "Map data: © OpenStreetMap contributors (ODbL)";
const ATTRIBUTION_X: f32 = 20.0;
const ATTRIBUTION_ABOVE_BOTTOM: f32 = 16.0;
const ATTRIBUTION_SIZE: f32 = 16.0;
const ATTRIBUTION_COLOR: Color = Color::from_rgba(200, 180, 230, 255);

impl Hud {
    /// The map around the player in a square at (`x`, `y`), `metres` from the centre to the edges,
    /// with the other vehicles as dots.
    pub fn minimap(&mut self, renderer: &Renderer, (x, y, size): (f32, f32, f32), player: Pose, metres: f32, others: &[(Vec2, Color)]) {
        let Pose { position: centre, heading } = player;
        let framed = size + 2.0 * MINIMAP_FRAME;
        draw_rectangle(x - MINIMAP_FRAME, y - MINIMAP_FRAME, framed, framed, MINIMAP_BACKGROUND);
        let scale = size / (metres * 2.0);
        if self.map.uses_vector(scale) {
            self.map.draw_vector(renderer, Rect::new(x, y, size, size), centre, scale);
        } else {
            let texture_centre = self.map.to_texture(centre);
            let texture_radius = metres / self.map.size * TEXTURE_SIZE as f32;
            let source = Rect::new(texture_centre.x - texture_radius, texture_centre.y - texture_radius, texture_radius * 2.0, texture_radius * 2.0);
            draw_texture_ex(&self.map.texture, x, y, WHITE, DrawTextureParams { dest_size: Some(vec2(size, size)), source: Some(source), ..Default::default() });
        }
        let half = size * 0.5;
        for (position, color) in others {
            let offset = (*position - centre) * scale;
            if offset.x.abs() < half - DOT_MARGIN && offset.y.abs() < half - DOT_MARGIN {
                draw_circle(x + half + offset.x, y + half + offset.y, DOT_RADIUS, *color);
            }
        }
        arrow(vec2(x + half, y + half), heading, MINIMAP_ARROW_SIZE, PLAYER_ARROW);
        neon_rect(x - MINIMAP_FRAME, y - MINIMAP_FRAME, framed, framed, PINK);
        self.neon("N", x + half + NORTH_MARK_OFFSET.x, y + NORTH_MARK_OFFSET.y, NORTH_MARK_SIZE, CYAN);
    }

    /// The whole screen map, `zoom` times the size that fits the city on screen, centred `pan`
    /// metres from the player.
    pub fn full_map(&mut self, renderer: &Renderer, world: &World, player: Pose, (zoom, pan): (f32, Vec2), others: &[(Vec2, Color)]) {
        let Pose { position: player, heading } = player;
        let (screen_w, screen_h) = (screen_width(), screen_height());
        draw_rectangle(0.0, 0.0, screen_w, screen_h, FULL_MAP_BACKGROUND);
        let pixels_per_metre = self.map.full_map_scale(zoom);
        let centre = player + pan;
        let to_screen = |point: Vec2| (point - centre) * pixels_per_metre + vec2(screen_w, screen_h) * 0.5;
        if self.map.uses_vector(pixels_per_metre) {
            self.map.draw_vector(renderer, Rect::new(0.0, 0.0, screen_w, screen_h), centre, pixels_per_metre);
        } else {
            let corner = to_screen(self.map.min);
            let size = self.map.size * pixels_per_metre;
            draw_texture_ex(&self.map.texture, corner.x, corner.y, WHITE, DrawTextureParams { dest_size: Some(vec2(size, size)), ..Default::default() });
        }
        // place names and the player arrow are drawn on top; keep street names clear of them
        let mut places: Vec<_> = world.places.iter().filter(|place| place.radius * pixels_per_metre >= MIN_PLACE_RADIUS_PIXELS).collect();
        places.sort_by(|first, second| second.radius.total_cmp(&first.radius));
        let mut districts: Vec<(&str, Vec2, f32)> = Vec::new();
        let mut name_boxes: Vec<Rect> = Vec::new();
        for place in places {
            let at = to_screen(place.position);
            if at.x < 0.0 || at.y < 0.0 || at.x > screen_w || at.y > screen_h {
                continue;
            }
            let width = self.measure(&place.name, DISTRICT_NAME_SIZE);
            let name_box = Rect::new(at.x - width * 0.5, at.y - DISTRICT_NAME_SIZE, width, DISTRICT_NAME_SIZE);
            let padded = Rect::new(name_box.x - PLACE_NAME_PADDING, name_box.y - PLACE_NAME_PADDING, name_box.w + 2.0 * PLACE_NAME_PADDING, name_box.h + 2.0 * PLACE_NAME_PADDING);
            if name_boxes.iter().any(|other| other.overlaps(&padded)) {
                continue;
            }
            name_boxes.push(name_box);
            districts.push((place.name.as_str(), at, width));
        }
        let mut reserved: Vec<(Vec2, Vec2, f32)> = districts
            .iter()
            .map(|(_, at, width)| (*at + vec2(-width * 0.5, -DISTRICT_NAME_RAISE), *at + vec2(width * 0.5, -DISTRICT_NAME_RAISE), DISTRICT_NAME_CLEARANCE))
            .collect();
        let player_on_screen = to_screen(player);
        reserved.push((player_on_screen, player_on_screen, PLAYER_CLEARANCE));
        // the street names are laid out and drawn again only when the view changes
        let view = key((
            pixels_per_metre.to_bits(),
            centre.x.to_bits(),
            centre.y.to_bits(),
            player_on_screen.x.to_bits(),
            player_on_screen.y.to_bits(),
            screen_w.to_bits(),
            screen_h.to_bits(),
        ));
        let names = if self.cache.layer_is(view) { Vec::new() } else { self.place_street_names(world, pixels_per_metre, &to_screen, reserved) };
        let font = self.font.as_ref();
        self.cache.draw_layer(view, || names.iter().for_each(|name| name.draw(font)));
        for (name, at, width) in &districts {
            self.neon(name, at.x - width * 0.5, at.y, DISTRICT_NAME_SIZE, CYAN);
        }
        for (position, color) in others {
            let at = to_screen(*position);
            draw_circle(at.x, at.y, DOT_RADIUS, *color);
        }
        arrow(to_screen(player), heading, FULL_MAP_ARROW_SIZE, PLAYER_ARROW);
        self.neon_title(TITLE, TITLE_POSITION.x, TITLE_POSITION.y, TITLE_SIZE, PINK);
        let title_width = self.measure_title(TITLE, TITLE_SIZE);
        self.neon(HELP, HELP_GAP + title_width, HELP_Y, HELP_SIZE, CYAN);
        self.text(ATTRIBUTION, ATTRIBUTION_X, screen_height() - ATTRIBUTION_ABOVE_BOTTOM, ATTRIBUTION_SIZE, ATTRIBUTION_COLOR);
    }

    /// Street names along the streets, shown progressively as the map is zoomed in, kept clear
    /// of each other and of the `reserved` screen segments (with their half widths).
    fn place_street_names(&self, world: &World, pixels_per_metre: f32, to_screen: &dyn Fn(Vec2) -> Vec2, reserved: Vec<(Vec2, Vec2, f32)>) -> Vec<StreetName> {
        /// Names further off the screen than this are skipped, pixels.
        const OFFSCREEN_MARGIN: f32 = 100.0;
        const MAJOR_NAME_SIZE: f32 = 15.0;
        const MINOR_NAME_SIZE: f32 = 13.0;
        /// A street is named again only this far (pixels) from where it already is.
        const SAME_NAME_SPACING: f32 = 320.0;
        /// A name has to fit along this share of its straight stretch of street.
        const FIT_SHARE: f32 = 0.95;
        /// Names keep clear of each other: by this many pixels at their ends, and by this share
        /// of their sizes added, measured at this many points along them.
        const END_PADDING: f32 = 3.0;
        const CLEARANCE_SHARE: f32 = 0.55;
        const CLEARANCE_SAMPLES: usize = 8;
        /// The baseline is moved this share of the size off the street's centre line, so the
        /// letters sit on the street.
        const BASELINE_SHIFT: f32 = 0.33;
        const MAX_NAMES: usize = 500;

        let (screen_w, screen_h) = (screen_width(), screen_height());
        let reserved_count = reserved.len();
        let mut placed = reserved;
        let mut shown: Vec<(u32, Vec2)> = Vec::new();
        let mut names = Vec::new();
        for label in &world.labels {
            if pixels_per_metre < min_label_scale(label.kind) {
                continue;
            }
            let centre = to_screen(label.position);
            if centre.x < -OFFSCREEN_MARGIN || centre.y < -OFFSCREEN_MARGIN || centre.x > screen_w + OFFSCREEN_MARGIN || centre.y > screen_h + OFFSCREEN_MARGIN {
                continue;
            }
            let size = if label.kind == RoadKind::Major { MAJOR_NAME_SIZE } else { MINOR_NAME_SIZE };
            // the same street labelled nearby already?
            if shown.iter().any(|(name, at)| *name == label.name && at.distance(centre) < SAME_NAME_SPACING) {
                continue;
            }
            let name = &world.street_names[label.name as usize];
            let width = self.measure(name, size);
            if label.straight_length * pixels_per_metre < width * FIT_SHARE {
                continue; // does not fit along the street at this zoom
            }
            let mut direction = vec2(label.angle.cos(), label.angle.sin());
            if direction.x < 0.0 || (direction.x == 0.0 && direction.y < 0.0) {
                direction = -direction; // keep text readable (never upside down)
            }
            let (start, end) = (centre - direction * (width * 0.5 + END_PADDING), centre + direction * (width * 0.5 + END_PADDING));
            let collides = placed.iter().any(|(other_start, other_end, other_size)| {
                (0..=CLEARANCE_SAMPLES).any(|sample| {
                    let point = start.lerp(end, sample as f32 / CLEARANCE_SAMPLES as f32);
                    closest_point_on_segment(point, *other_start, *other_end).0.distance(point) < (size + other_size) * CLEARANCE_SHARE
                })
            });
            if collides {
                continue;
            }
            placed.push((start, end, size));
            shown.push((label.name, centre));

            let across = vec2(-direction.y, direction.x);
            names.push(StreetName {
                text: self.displayable(name),
                start: centre - direction * (width * 0.5) + across * (size * BASELINE_SHIFT),
                rotation: direction.y.atan2(direction.x),
                size,
                major: label.kind == RoadKind::Major,
            });
            if placed.len() - reserved_count >= MAX_NAMES {
                break;
            }
        }
        names
    }
}

/// Screen pixels per metre from which the streets of a kind are named.
fn min_label_scale(kind: RoadKind) -> f32 {
    match kind {
        RoadKind::Major => 0.0,
        RoadKind::Minor | RoadKind::Living | RoadKind::Pedestrian => 0.18,
        RoadKind::Service => 0.6,
        _ => 1.3,
    }
}

/// A street name placed on the full map.
struct StreetName {
    text: String,
    /// start of the baseline (screen)
    start: Vec2,
    rotation: f32,
    size: f32,
    major: bool,
}

impl StreetName {
    /// Light text with a dark outline (copies shifted all round it).
    fn draw(&self, font: Option<&Font>) {
        const OUTLINE: Color = Color::from_rgba(10, 4, 24, 235);
        const OUTLINE_OFFSETS: [Vec2; 8] = [
            Vec2::new(-1.2, 0.0),
            Vec2::new(1.2, 0.0),
            Vec2::new(0.0, -1.2),
            Vec2::new(0.0, 1.2),
            Vec2::new(-0.9, -0.9),
            Vec2::new(0.9, 0.9),
            Vec2::new(-0.9, 0.9),
            Vec2::new(0.9, -0.9),
        ];
        const MAJOR: Color = Color::from_rgba(255, 200, 235, 255);
        const MINOR: Color = Color::from_rgba(225, 240, 255, 255);
        let params = TextParams { font, font_size: self.size as u16, rotation: self.rotation, color: OUTLINE, ..Default::default() };
        let (x, y) = (self.start.x, self.start.y);
        for offset in OUTLINE_OFFSETS {
            draw_text_ex(&self.text, x + offset.x, y + offset.y, params.clone());
        }
        let color = if self.major { MAJOR } else { MINOR };
        draw_text_ex(&self.text, x, y, TextParams { color, ..params });
    }
}
