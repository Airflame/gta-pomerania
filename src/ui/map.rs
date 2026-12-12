//! The map of the city: drawn once into a texture for the zoomed-out views and kept as meshes for
//! crisp zoomed-in ones. The HUD shows it as the minimap and as the full-screen map with district
//! and street names.

use super::hud::Hud;
use super::neon::{arrow, neon_rect, CYAN, PINK, PLAYER_ARROW};
use super::text_cache::key;
use crate::geometry::closest_point_on_segment;
use crate::render::{GpuMesh, MeshBuilder, Renderer, MATERIAL_GLOW};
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
/// Above this many screen pixels per metre the vector map is used instead of the texture.
const VECTOR_SCALE: f32 = 0.42;
/// Building outlines appear above this scale.
const OUTLINE_SCALE: f32 = 0.9;
/// The building outlines are drawn after this vector layer (the areas and buildings).
const OUTLINES_AFTER_LAYER: usize = 1;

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
    /// crisp vector version of the map, drawn in order when zoomed in
    vector_layers: Vec<GpuMesh>,
    /// building outlines (only drawn at high zoom)
    building_outlines: Option<GpuMesh>,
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
            let (layers, outlines) = vector.join().expect("building the vector map failed");
            Map {
                texture,
                _render_target: render_target,
                min,
                size,
                vector_layers: layers.iter().filter_map(|layer| renderer.upload(layer)).collect(),
                building_outlines: renderer.upload(&outlines),
            }
        })
    }

    /// Draws the vector map into a screen rectangle.
    fn draw_vector(&self, renderer: &Renderer, area: Rect, centre: Vec2, pixels_per_metre: f32) {
        let transform = map_transform(centre, pixels_per_metre, area.w, area.h);
        renderer.begin_flat(area.x, area.y, area.w, area.h);
        for (index, layer) in self.vector_layers.iter().enumerate() {
            renderer.draw_flat(layer, transform);
            if index == OUTLINES_AFTER_LAYER
                && pixels_per_metre >= OUTLINE_SCALE
                && let Some(outlines) = &self.building_outlines
            {
                renderer.draw_flat(outlines, transform);
            }
        }
        renderer.end_flat();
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

/// Line segment as a quad with square caps (caps overlap at joints and hide gaps).
fn line_quad(mesh: &mut MeshBuilder, start: Vec2, end: Vec2, width: f32, color: [u8; 3]) {
    let direction = (end - start).normalize_or_zero();
    if direction == Vec2::ZERO {
        return;
    }
    let side = vec2(-direction.y, direction.x) * (width * 0.5);
    let cap = direction * (width * 0.5);
    mesh.flat_quad(start - cap - side, end + cap - side, end + cap + side, start - cap + side, 0.0, color);
}

/// The layers of the vector map (background, areas and buildings, road casings, road fills)
/// and the building outlines, which go between the areas and the roads.
fn vector_map(world: &World, map_min: Vec2, size: f32) -> (Vec<MeshBuilder>, MeshBuilder) {
    let mut layers = Vec::new();
    let mut background = MeshBuilder::new();
    let (low, high) = (map_min - Vec2::splat(BACKGROUND_REACH), map_min + Vec2::splat(size + BACKGROUND_REACH));
    background.flat_quad(low, vec2(high.x, low.y), high, vec2(low.x, high.y), 0.0, BACKGROUND);
    layers.push(background);
    // areas (already in layer order) and buildings
    let mut areas = MeshBuilder::new();
    for (triangle, color) in &world.map2d.triangles {
        let corner = |index: usize| Vec3::new(triangle[index].x, 0.0, triangle[index].y);
        areas.triangle(corner(0), corner(1), corner(2), *color);
    }
    layers.push(areas);
    let mut casings = MeshBuilder::new();
    let mut fills = MeshBuilder::new();
    for line in lines_by_width(world) {
        line_quad(&mut casings, line.start, line.end, line.width + CASING_WIDTH, ROAD_CASING);
        line_quad(&mut fills, line.start, line.end, line.width, line.color);
    }
    layers.push(casings);
    layers.push(fills);
    let mut outlines = MeshBuilder::new();
    for (start, end) in &world.map2d.outlines {
        line_quad(&mut outlines, *start, *end, OUTLINE_WIDTH, BUILDING_OUTLINE);
    }
    // the map is drawn self-lit (no grading, no fog)
    for mesh in layers.iter_mut().chain(std::iter::once(&mut outlines)) {
        for vertex in &mut mesh.vertices {
            vertex.color[3] = MATERIAL_GLOW;
        }
    }
    (layers, outlines)
}

/// The whole map drawn into a texture, `size` metres around `centre` (for the minimap and the
/// zoomed-out map). Returns the texture and its render target.
fn raster_map(world: &World, centre: Vec2, size: f32) -> (Texture2D, RenderTarget) {
    let render_target = render_target(TEXTURE_SIZE, TEXTURE_SIZE);
    render_target.texture.set_filter(FilterMode::Linear);
    set_camera(&Camera2D { target: centre, zoom: vec2(2.0 / size, 2.0 / size), render_target: Some(render_target.clone()), ..Default::default() });
    clear_background(rgb(BACKGROUND));
    for (triangle, color) in &world.map2d.triangles {
        draw_triangle(triangle[0], triangle[1], triangle[2], rgb(*color));
    }
    // minor roads first, major last; dark outlines, then the fill
    let lines = lines_by_width(world);
    let pixel = size / TEXTURE_SIZE as f32;
    for line in &lines {
        let width = line.width.max(pixel * MIN_ROAD_PIXELS);
        draw_line(line.start.x, line.start.y, line.end.x, line.end.y, width + pixel * CASING_PIXELS, rgb(ROAD_CASING));
    }
    for line in &lines {
        let width = line.width.max(pixel * MIN_ROAD_PIXELS);
        draw_line(line.start.x, line.start.y, line.end.x, line.end.y, width, rgb(line.color));
        draw_circle(line.start.x, line.start.y, width * 0.5, rgb(line.color));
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
/// Districts are named when this big (m), or all of them zoomed in more than this.
const BIG_DISTRICT_RADIUS: f32 = 1000.0;
const ALL_DISTRICTS_ZOOM: f32 = 2.5;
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
        if scale >= VECTOR_SCALE {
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
        if pixels_per_metre >= VECTOR_SCALE {
            self.map.draw_vector(renderer, Rect::new(0.0, 0.0, screen_w, screen_h), centre, pixels_per_metre);
        } else {
            let corner = to_screen(self.map.min);
            let size = self.map.size * pixels_per_metre;
            draw_texture_ex(&self.map.texture, corner.x, corner.y, WHITE, DrawTextureParams { dest_size: Some(vec2(size, size)), ..Default::default() });
        }
        // district names and the player arrow are drawn on top; keep street names clear of them
        let districts: Vec<(&str, Vec2, f32)> = world
            .places
            .iter()
            .filter(|place| place.radius >= BIG_DISTRICT_RADIUS || zoom > ALL_DISTRICTS_ZOOM)
            .map(|place| (place.name.as_str(), to_screen(place.position), self.measure(&place.name, DISTRICT_NAME_SIZE)))
            .collect();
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
