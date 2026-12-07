//! 2D overlay: map texture (prerendered once), minimap, full-screen map and HUD text.

use crate::render::{GpuMesh, MeshBuilder, Renderer, MAT_GLOW};
use crate::world::{RoadKind, World};
use macroquad::prelude::*;

pub struct Hud {
    pub map_tex: Texture2D,
    /// must stay alive: dropping the render target deletes its texture
    _map_rt: RenderTarget,
    pub map_min: Vec2,
    pub map_size: f32,
    pub font: Option<Font>,
    /// script font for the logo
    pub title_font: Option<Font>,
    /// crisp vector version of the map, drawn in order when zoomed in
    vec_layers: Vec<GpuMesh>,
    /// building outlines (only drawn at high zoom)
    vec_outlines: Option<GpuMesh>,
}

const MAP_RES: u32 = 4096;
const MAP_BG: [u8; 3] = [16, 12, 32];
const MAP_CASING: [u8; 3] = [34, 14, 52];

pub const PINK: Color = Color::new(1.0, 0.22, 0.68, 1.0);
pub const CYAN: Color = Color::new(0.2, 0.92, 1.0, 1.0);
pub const LAVENDER: Color = Color::new(0.80, 0.70, 1.0, 1.0);
pub const SUNSET: Color = Color::new(1.0, 0.62, 0.25, 1.0);

/// Text with a neon glow: a soft coloured halo around a near-white core.
pub fn glow_text(s: &str, x: f32, y: f32, size: f32, col: Color, font: Option<&Font>) {
    let params = TextParams { font, font_size: size as u16, color: Color::new(0.04, 0.0, 0.10, 0.55 * col.a), ..Default::default() };
    draw_text_ex(s, x + 2.0, y + 2.5, params.clone());
    let r = (size * 0.07).clamp(1.5, 4.0);
    for (rad, a) in [(r * 1.6, 0.10), (r, 0.20)] {
        for k in 0..8 {
            let ang = k as f32 / 8.0 * std::f32::consts::TAU;
            let c = Color::new(col.r, col.g, col.b, a * col.a);
            draw_text_ex(s, x + ang.cos() * rad, y + ang.sin() * rad, TextParams { color: c, ..params.clone() });
        }
    }
    let core = Color::new(col.r * 0.45 + 0.55, col.g * 0.45 + 0.55, col.b * 0.45 + 0.55, col.a);
    draw_text_ex(s, x, y, TextParams { color: core, ..params });
}

/// Rectangle outline drawn as a glowing neon tube.
pub fn neon_rect(x: f32, y: f32, w: f32, h: f32, col: Color) {
    for (t, a) in [(9.0, 0.08), (5.0, 0.18), (2.5, 0.5)] {
        draw_rectangle_lines(x - t * 0.5, y - t * 0.5, w + t, h + t, t, Color::new(col.r, col.g, col.b, a));
    }
    draw_rectangle_lines(x - 0.75, y - 0.75, w + 1.5, h + 1.5, 1.5, Color::new(col.r * 0.4 + 0.6, col.g * 0.4 + 0.6, col.b * 0.4 + 0.6, 1.0));
}

/// Darkened, purple-tinted screen corners.
pub fn vignette() {
    let (w, h) = (screen_width(), screen_height());
    let edge = |x: f32, y: f32, a: f32| Vertex::new(x, y, 0.0, 0.0, 0.0, Color::new(0.10, 0.0, 0.18, a));
    let vertices = vec![
        edge(w * 0.5, h * 0.5, 0.0),
        edge(0.0, 0.0, 0.62),
        edge(w * 0.5, 0.0, 0.22),
        edge(w, 0.0, 0.62),
        edge(w, h * 0.5, 0.22),
        edge(w, h, 0.62),
        edge(w * 0.5, h, 0.22),
        edge(0.0, h, 0.62),
        edge(0.0, h * 0.5, 0.22),
    ];
    let mut indices = Vec::new();
    for k in 0..8u16 {
        indices.extend_from_slice(&[0, 1 + k, 1 + (k + 1) % 8]);
    }
    draw_mesh(&Mesh { vertices, indices, texture: None });
}

/// Full-screen sunset backdrop with a striped retro sun (loading screens).
pub fn sunset_backdrop() {
    let (w, h) = (screen_width(), screen_height());
    let band = |y0: f32, y1: f32, c0: Color, c1: Color| {
        let vertices = vec![
            Vertex::new(0.0, y0, 0.0, 0.0, 0.0, c0),
            Vertex::new(w, y0, 0.0, 0.0, 0.0, c0),
            Vertex::new(w, y1, 0.0, 0.0, 0.0, c1),
            Vertex::new(0.0, y1, 0.0, 0.0, 0.0, c1),
        ];
        draw_mesh(&Mesh { vertices, indices: vec![0, 1, 2, 0, 2, 3], texture: None });
    };
    let horizon = h * 0.68;
    band(0.0, h * 0.35, Color::new(0.07, 0.04, 0.20, 1.0), Color::new(0.42, 0.10, 0.46, 1.0));
    band(h * 0.35, horizon, Color::new(0.42, 0.10, 0.46, 1.0), Color::new(1.0, 0.40, 0.42, 1.0));
    band(horizon, h, Color::new(0.12, 0.03, 0.22, 1.0), Color::new(0.03, 0.01, 0.07, 1.0));
    // sun: gradient made of horizontal slices, with cut-outs towards the bottom
    let (cx, r) = (w * 0.5, h * 0.2);
    let cy = horizon - r * 0.35;
    let steps = 120;
    for i in 0..steps {
        let t = i as f32 / steps as f32;
        let yy = cy - r + t * 2.0 * r;
        if yy > horizon {
            break;
        }
        let dy = (yy - cy) / r;
        let half = (1.0 - dy * dy).max(0.0).sqrt() * r;
        if dy > 0.0 && ((dy * 7.0).fract() < dy * 0.55) {
            continue;
        }
        let c = Color::new(1.0, 0.88 - 0.6 * t, 0.35 + 0.2 * t, 1.0);
        draw_rectangle(cx - half, yy, half * 2.0, 2.0 * r / steps as f32 + 0.5, c);
    }
    // perspective grid on the ground
    let gc = Color::new(1.0, 0.2, 0.7, 0.55);
    for k in -14..=14 {
        let x0 = cx + k as f32 * w * 0.035;
        let x1 = cx + k as f32 * w * 0.16;
        draw_line(x0, horizon, x1, h, 1.5, gc);
    }
    for k in 1..10 {
        let t = (k as f32 / 10.0).powf(2.2);
        let y = horizon + (h - horizon) * t;
        draw_line(0.0, y, w, y, 1.5, gc);
    }
    draw_line(0.0, horizon, w, horizon, 2.5, Color::new(1.0, 0.6, 0.8, 0.9));
}
/// Above this many screen pixels per metre the vector map is used instead of the texture.
const VECTOR_SCALE: f32 = 0.42;
/// Building outlines appear above this scale.
const OUTLINE_SCALE: f32 = 0.9;

/// Line segment as a quad with square caps (caps overlap at joints and hide gaps).
fn line_quad(mb: &mut MeshBuilder, a: Vec2, b: Vec2, w: f32, col: [u8; 3]) {
    let d = (b - a).normalize_or_zero();
    if d == Vec2::ZERO {
        return;
    }
    let n = vec2(-d.y, d.x) * (w * 0.5);
    let e = d * (w * 0.5);
    mb.flat_quad(a - e - n, b + e - n, b + e + n, a - e + n, 0.0, col);
}

fn build_vector_map(world: &World, r: &Renderer, map_min: Vec2, size: f32) -> (Vec<GpuMesh>, Option<GpuMesh>) {
    let mut layers = Vec::new();
    let mut bg = MeshBuilder::new();
    let (a, b) = (map_min - Vec2::splat(5000.0), map_min + Vec2::splat(size + 5000.0));
    bg.flat_quad(a, vec2(b.x, a.y), b, vec2(a.x, b.y), 0.0, MAP_BG);
    layers.push(bg);
    // areas (already in layer order) and buildings
    let mut areas = MeshBuilder::new();
    for (t, c) in &world.map2d.tris {
        areas.tri(Vec3::new(t[0].x, 0.0, t[0].y), Vec3::new(t[1].x, 0.0, t[1].y), Vec3::new(t[2].x, 0.0, t[2].y), *c);
    }
    layers.push(areas);
    let mut lines: Vec<&(Vec2, Vec2, f32, [u8; 3])> = world.map2d.lines.iter().collect();
    lines.sort_by(|a, b| a.2.partial_cmp(&b.2).unwrap());
    let mut casing = MeshBuilder::new();
    let mut fill = MeshBuilder::new();
    for (a, b, w, c) in lines {
        line_quad(&mut casing, *a, *b, w + 1.6, MAP_CASING);
        line_quad(&mut fill, *a, *b, *w, *c);
    }
    layers.push(casing);
    layers.push(fill);
    let mut outl = MeshBuilder::new();
    for (a, b) in &world.map2d.outlines {
        line_quad(&mut outl, *a, *b, 0.45, [140, 90, 190]);
    }
    // the map is drawn self-lit (no grading, no fog)
    for m in layers.iter_mut().chain(std::iter::once(&mut outl)) {
        for v in &mut m.v {
            v.col[3] = MAT_GLOW;
        }
    }
    let gpu: Vec<GpuMesh> = layers.iter().filter_map(|m| r.upload(m)).collect();
    // outlines go between the areas/buildings layer and the roads
    (gpu, r.upload(&outl))
}

/// Clip-space matrix for a top-down map: world (x, z) centred at `c`, `k` px per metre,
/// into a viewport `vw` x `vh` logical pixels (north up).
fn map_mvp(c: Vec2, k: f32, vw: f32, vh: f32) -> Mat4 {
    let (sx, sz) = (2.0 * k / vw, 2.0 * k / vh);
    Mat4::from_cols(
        vec4(sx, 0.0, 0.0, 0.0),
        vec4(0.0, 0.0, 0.0, 0.0),
        vec4(0.0, -sz, 0.0, 0.0),
        vec4(-c.x * sx, c.y * sz, 0.0, 1.0),
    )
}

fn rgb(c: [u8; 3]) -> Color {
    Color::from_rgba(c[0], c[1], c[2], 255)
}

impl Hud {
    pub fn new(world: &World, renderer: &Renderer) -> Hud {
        let size = (world.max - world.min).max_element() + 400.0;
        let center = (world.min + world.max) * 0.5;
        let map_min = center - Vec2::splat(size * 0.5);
        let rt = render_target(MAP_RES, MAP_RES);
        rt.texture.set_filter(FilterMode::Linear);
        set_camera(&Camera2D {
            target: center,
            zoom: vec2(2.0 / size, 2.0 / size),
            render_target: Some(rt.clone()),
            ..Default::default()
        });
        clear_background(rgb(MAP_BG));
        for (t, c) in &world.map2d.tris {
            draw_triangle(t[0], t[1], t[2], rgb(*c));
        }
        // draw minor roads first, major last
        let mut lines: Vec<&(Vec2, Vec2, f32, [u8; 3])> = world.map2d.lines.iter().collect();
        lines.sort_by(|a, b| a.2.partial_cmp(&b.2).unwrap());
        let px = size / MAP_RES as f32;
        for (a, b, w, _) in lines {
            // dark outline then fill
            let w = w.max(px * 1.6);
            draw_line(a.x, a.y, b.x, b.y, w + px * 1.4, rgb(MAP_CASING));
        }
        let mut lines: Vec<&(Vec2, Vec2, f32, [u8; 3])> = world.map2d.lines.iter().collect();
        lines.sort_by(|a, b| a.2.partial_cmp(&b.2).unwrap());
        for (a, b, w, c) in lines {
            let w = w.max(px * 1.6);
            draw_line(a.x, a.y, b.x, b.y, w, rgb(*c));
            draw_circle(a.x, a.y, w * 0.5, rgb(*c));
        }
        set_default_camera();
        // execute the queued map draw calls now (a later clear_background would discard them)
        unsafe { get_internal_gl().flush() };

        let font = load_font(&FONTS);
        let title_font = load_font(&TITLE_FONTS);
        let (vec_layers, vec_outlines) = build_vector_map(world, renderer, map_min, size);
        Hud { map_tex: rt.texture.clone(), _map_rt: rt, map_min, map_size: size, font, title_font, vec_layers, vec_outlines }
    }

    /// Draws the vector map into a screen rectangle.
    fn draw_vector(&self, r: &Renderer, x: f32, y: f32, w: f32, h: f32, centre: Vec2, px_per_m: f32) {
        let mvp = map_mvp(centre, px_per_m, w, h);
        r.begin_flat(x, y, w, h);
        for (i, l) in self.vec_layers.iter().enumerate() {
            r.draw_flat(l, mvp);
            if i == 1 && px_per_m >= OUTLINE_SCALE {
                if let Some(o) = &self.vec_outlines {
                    r.draw_flat(o, mvp);
                }
            }
        }
        r.end_flat();
    }

    /// world -> map texture pixel
    fn to_tex(&self, p: Vec2) -> Vec2 {
        (p - self.map_min) / self.map_size * MAP_RES as f32
    }

    pub fn text(&self, s: &str, x: f32, y: f32, size: f32, color: Color) {
        let s = if self.font.is_some() { s.to_string() } else { ascii(s) };
        let params = TextParams { font: self.font.as_ref(), font_size: size as u16, color: Color::new(0.0, 0.0, 0.0, color.a * 0.85), ..Default::default() };
        draw_text_ex(&s, x + 2.0, y + 2.0, params.clone());
        draw_text_ex(&s, x, y, TextParams { color, ..params });
    }

    /// Neon-glow HUD text.
    pub fn neon(&self, s: &str, x: f32, y: f32, size: f32, color: Color) {
        let s = if self.font.is_some() { s.to_string() } else { ascii(s) };
        glow_text(&s, x, y, size, color, self.font.as_ref());
    }

    /// Neon text in the script logo font (falls back to the HUD font).
    pub fn neon_title(&self, s: &str, x: f32, y: f32, size: f32, color: Color) {
        match &self.title_font {
            Some(f) => glow_text(s, x, y, size, color, Some(f)),
            None => self.neon(s, x, y, size, color),
        }
    }

    pub fn measure_title(&self, s: &str, size: f32) -> f32 {
        match &self.title_font {
            Some(f) => measure_text(s, Some(f), size as u16, 1.0).width,
            None => self.measure(s, size),
        }
    }

    pub fn measure(&self, s: &str, size: f32) -> f32 {
        let s = if self.font.is_some() { s.to_string() } else { ascii(s) };
        measure_text(&s, self.font.as_ref(), size as u16, 1.0).width
    }

    pub fn minimap(&self, r: &Renderer, x: f32, y: f32, size: f32, center: Vec2, heading: f32, metres: f32, others: &[(Vec2, Color)]) {
        draw_rectangle(x - 4.0, y - 4.0, size + 8.0, size + 8.0, Color::from_rgba(12, 6, 26, 230));
        let scale = size / (metres * 2.0);
        if scale >= VECTOR_SCALE {
            self.draw_vector(r, x, y, size, size, center, scale);
        } else {
            let c = self.to_tex(center);
            let rr = metres / self.map_size * MAP_RES as f32;
            draw_texture_ex(
                &self.map_tex,
                x,
                y,
                WHITE,
                DrawTextureParams { dest_size: Some(vec2(size, size)), source: Some(Rect::new(c.x - rr, c.y - rr, rr * 2.0, rr * 2.0)), ..Default::default() },
            );
        }
        for (p, col) in others {
            let d = (*p - center) * scale;
            if d.x.abs() < size * 0.5 - 3.0 && d.y.abs() < size * 0.5 - 3.0 {
                draw_circle(x + size * 0.5 + d.x, y + size * 0.5 + d.y, 3.0, *col);
            }
        }
        arrow(vec2(x + size * 0.5, y + size * 0.5), heading, 9.0, Color::from_rgba(255, 226, 80, 255));
        neon_rect(x - 4.0, y - 4.0, size + 8.0, size + 8.0, PINK);
        self.neon("N", x + size * 0.5 - 5.0, y + 18.0, 18.0, CYAN);
    }

    pub fn full_map(&self, r: &Renderer, world: &World, player: Vec2, heading: f32, zoom: f32, pan: Vec2, others: &[(Vec2, Color)]) {
        draw_rectangle(0.0, 0.0, screen_width(), screen_height(), Color::from_rgba(8, 4, 20, 235));
        let base = screen_height().min(screen_width()) * 0.95;
        let px_per_m = base / self.map_size * zoom;
        let centre_world = player + pan;
        let to_screen = |p: Vec2| (p - centre_world) * px_per_m + vec2(screen_width(), screen_height()) * 0.5;
        let tl = to_screen(self.map_min);
        let sz = self.map_size * px_per_m;
        if px_per_m >= VECTOR_SCALE {
            self.draw_vector(r, 0.0, 0.0, screen_width(), screen_height(), centre_world, px_per_m);
        } else {
            draw_texture_ex(&self.map_tex, tl.x, tl.y, WHITE, DrawTextureParams { dest_size: Some(vec2(sz, sz)), ..Default::default() });
        }
        // district names and the player arrow are drawn on top; keep street names clear of them
        let districts: Vec<(&str, Vec2, f32)> = world
            .places
            .iter()
            .filter(|pl| pl.radius >= 1000.0 || zoom > 2.5)
            .map(|pl| (pl.name.as_str(), to_screen(pl.pos), self.measure(&pl.name, 18.0)))
            .collect();
        let mut reserved: Vec<(Vec2, Vec2, f32)> = districts
            .iter()
            .map(|(_, s, w)| (*s + vec2(-w * 0.5, -6.0), *s + vec2(w * 0.5, -6.0), 22.0))
            .collect();
        let ps = to_screen(player);
        reserved.push((ps, ps, 28.0));
        self.street_labels(world, px_per_m, &to_screen, reserved);
        for (name, s, w) in &districts {
            self.neon(name, s.x - w * 0.5, s.y, 18.0, CYAN);
        }
        for (p, col) in others {
            let s = to_screen(*p);
            draw_circle(s.x, s.y, 3.0, *col);
        }
        arrow(to_screen(player), heading, 12.0, Color::from_rgba(255, 226, 80, 255));
        self.neon_title("Koszalin", 22.0, 58.0, 44.0, PINK);
        let w = self.measure_title("Koszalin", 44.0);
        self.neon("MAP  -  mouse wheel: zoom,  drag: pan,  M: close", 40.0 + w, 50.0, 20.0, CYAN);
        self.text("Map data: © OpenStreetMap contributors (ODbL)", 20.0, screen_height() - 16.0, 16.0, Color::from_rgba(200, 180, 230, 255));
    }

    /// Street names along the streets; shown progressively as the map is zoomed in.
    fn street_labels(&self, world: &World, px_per_m: f32, to_screen: &dyn Fn(Vec2) -> Vec2, reserved: Vec<(Vec2, Vec2, f32)>) {
        let (sw, sh) = (screen_width(), screen_height());
        // px per metre at which each road class starts being labelled
        let min_scale = |k: RoadKind| match k {
            RoadKind::Major => 0.0,
            RoadKind::Minor | RoadKind::Living | RoadKind::Pedestrian => 0.18,
            RoadKind::Service => 0.6,
            _ => 1.3,
        };
        let reserved_count = reserved.len();
        let mut placed = reserved;
        let mut shown: Vec<(u32, Vec2)> = Vec::new();
        for l in &world.labels {
            if px_per_m < min_scale(l.kind) {
                continue;
            }
            let c = to_screen(l.pos);
            if c.x < -100.0 || c.y < -100.0 || c.x > sw + 100.0 || c.y > sh + 100.0 {
                continue;
            }
            let size = if l.kind == RoadKind::Major { 15.0 } else { 13.0 };
            // the same street labelled nearby already?
            if shown.iter().any(|(n, p)| *n == l.name && p.distance(c) < 320.0) {
                continue;
            }
            let name = &world.names[l.name as usize];
            let w = self.measure(name, size);
            if l.run * px_per_m < w * 0.95 {
                continue; // does not fit along the street at this zoom
            }
            let mut dir = vec2(l.angle.cos(), l.angle.sin());
            if dir.x < 0.0 || (dir.x == 0.0 && dir.y < 0.0) {
                dir = -dir; // keep text readable (never upside down)
            }
            let (p0, p1) = (c - dir * (w * 0.5 + 3.0), c + dir * (w * 0.5 + 3.0));
            let collides = placed.iter().any(|(a, b, h)| {
                (0..=8).any(|k| {
                    let q = p0.lerp(p1, k as f32 / 8.0);
                    crate::geom::closest_point_on_segment(q, *a, *b).0.distance(q) < (size + h) * 0.55
                })
            });
            if collides {
                continue;
            }
            placed.push((p0, p1, size));
            shown.push((l.name, c));

            let perp = vec2(-dir.y, dir.x);
            let start = c - dir * (w * 0.5) + perp * (size * 0.33);
            let rotation = dir.y.atan2(dir.x);
            let text = if self.font.is_some() { name.clone() } else { ascii(name) };
            let params = TextParams { font: self.font.as_ref(), font_size: size as u16, rotation, color: Color::from_rgba(10, 4, 24, 235), ..Default::default() };
            for o in [vec2(-1.2, 0.0), vec2(1.2, 0.0), vec2(0.0, -1.2), vec2(0.0, 1.2), vec2(-0.9, -0.9), vec2(0.9, 0.9), vec2(-0.9, 0.9), vec2(0.9, -0.9)] {
                draw_text_ex(&text, start.x + o.x, start.y + o.y, params.clone());
            }
            let col = if l.kind == RoadKind::Major { Color::from_rgba(255, 200, 235, 255) } else { Color::from_rgba(225, 240, 255, 255) };
            draw_text_ex(&text, start.x, start.y, TextParams { color: col, ..params });
            if placed.len() - reserved_count >= 500 {
                break;
            }
        }
    }
}

pub fn arrow(c: Vec2, heading: f32, s: f32, col: Color) {
    let f = vec2(heading.cos(), heading.sin());
    let r = vec2(-f.y, f.x);
    let tip = c + f * s;
    let l = c - f * s * 0.7 + r * s * 0.7;
    let rr = c - f * s * 0.7 - r * s * 0.7;
    draw_triangle(tip, l, c - f * s * 0.3, col);
    draw_triangle(tip, c - f * s * 0.3, rr, col);
    draw_triangle_lines(tip, l, rr, 1.5, BLACK);
}

const TITLE_FONTS: [&str; 5] = [
    "assets/title.ttf",
    "C:/Windows/Fonts/segoescb.ttf",
    "C:/Windows/Fonts/segoesc.ttf",
    "/usr/share/fonts/truetype/dejavu/DejaVuSerif-BoldItalic.ttf",
    "/System/Library/Fonts/Supplemental/Brush Script.ttf",
];

const FONTS: [&str; 12] = [
    "assets/font.ttf",
    "C:/Windows/Fonts/bahnschrift.ttf",
    "C:/Windows/Fonts/segoeuib.ttf",
    "C:/Windows/Fonts/segoeui.ttf",
    "C:/Windows/Fonts/arialbd.ttf",
    "C:/Windows/Fonts/arial.ttf",
    "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf",
    "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
    "/usr/share/fonts/TTF/DejaVuSans.ttf",
    "/usr/share/fonts/dejavu-sans-fonts/DejaVuSans.ttf",
    "/System/Library/Fonts/Supplemental/Arial.ttf",
    "/Library/Fonts/Arial.ttf",
];

fn load_font(candidates: &[&str]) -> Option<Font> {
    for c in candidates {
        if let Ok(bytes) = std::fs::read(c) {
            if let Ok(f) = load_ttf_font_from_bytes(&bytes) {
                return Some(f);
            }
        }
    }
    None
}

/// Fallback transliteration of Polish diacritics for the built-in ASCII font.
pub fn ascii(s: &str) -> String {
    s.chars()
        .map(|c| match c {
            'ą' => 'a', 'ć' => 'c', 'ę' => 'e', 'ł' => 'l', 'ń' => 'n', 'ó' => 'o', 'ś' => 's', 'ź' | 'ż' => 'z',
            'Ą' => 'A', 'Ć' => 'C', 'Ę' => 'E', 'Ł' => 'L', 'Ń' => 'N', 'Ó' => 'O', 'Ś' => 'S', 'Ź' | 'Ż' => 'Z',
            '©' => 'c',
            c if c.is_ascii() => c,
            _ => '?',
        })
        .collect()
}
