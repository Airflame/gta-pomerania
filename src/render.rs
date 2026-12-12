//! Low-level rendering on top of raw miniquad: static GPU buffers for the city,
//! a single shader with baked lighting, time-of-day colour grading (see `daynight`), sky-coloured fog,
//! procedural lit windows and shop neon, reflective wet asphalt and water,
//! plus an additive pass for light pools, halos, headlight beams and underglow.
//! The weather and the seasons (see `weather` and `season`) add a cloud layer and lightning to the
//! sky, snow, puddles, rain ripples, lake ice and the colours of the year to the scene, and a pass
//! of falling rain and snow around the camera.

use macroquad::miniquad::*;
use macroquad::prelude::{get_internal_gl, Mat4, Vec2, Vec3};
use std::cell::Cell;

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Vtx {
    pub pos: [f32; 3],
    /// rgb + material code in alpha (see `MAT_*`)
    pub col: [u8; 4],
    /// uv.x = distance along facade, uv.y = height above ground; uv.y < 0 => no windows;
    /// uv.y <= -1.25: ground layer (-2: crop rows, -3: mowing stripes at angle uv.x)
    pub uv: [f32; 2],
}

/// Light direction used for baked shading. The scene shader divides this back out and
/// relights faces by the time of day (keep in sync with `baked_l` in `FRAGMENT_MAIN`).
pub const SUN: Vec3 = Vec3::new(-0.78, 0.52, -0.34);
/// Direction of the sun disc in the sky (just above the horizon, same azimuth).
pub const SUN_SKY: Vec3 = Vec3::new(-0.90, 0.075, -0.39);

/// Facade styles: the facade uv.x is `style * FACADE_STRIDE + distance along the facade`.
/// Adding `FACADE_SHOP` marks a street-facing facade with shop-front neon.
pub const FACADE_STRIDE: f32 = 4000.0;
pub const FACADE_SHOP: f32 = 10.0;
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Facade {
    House = 0,
    Tenement = 1,
    Prefab = 2,
    Glass = 3,
    Industrial = 4,
    Gothic = 5,
    Brick = 6,
    Storefront = 7,
    Timber = 8,
    Modernist = 9,
}

impl Facade {
    /// Window cell width (must match the shader).
    pub fn cell(self) -> f32 {
        match self {
            Facade::House => 3.6,
            Facade::Tenement | Facade::Timber => 2.8,
            Facade::Prefab | Facade::Brick => 3.0,
            Facade::Glass => 1.6,
            Facade::Industrial => 6.0,
            Facade::Gothic => 4.2,
            Facade::Storefront => 3.3,
            Facade::Modernist => 1.8,
        }
    }
    pub fn offset(self, shop: bool) -> f32 {
        (self as i32 as f32 + if shop { FACADE_SHOP } else { 0.0 }) * FACADE_STRIDE
    }
}

// Material codes, stored in the vertex colour alpha.
/// plain, lit by the baked light and graded
pub const MAT_PLAIN: u8 = 0;
/// as plain, but multiplied by the per-draw tint (car paint)
pub const MAT_TINT: u8 = 255;
/// self-lit neon: not graded, barely fogged
pub const MAT_GLOW: u8 = 128;
/// wet asphalt: reflects the sky at grazing angles
pub const MAT_WET: u8 = 64;
/// water: rippled sky reflection
pub const MAT_WATER: u8 = 32;
/// additive light (drawn in the glow pass only)
pub const MAT_ADD: u8 = 96;
/// additive light multiplied by the per-draw tint
pub const MAT_ADD_TINT: u8 = 192;
/// tree crowns: plain, but coloured by the season (uv.x: the crown's kind and seed, see `leaf_uv`)
pub const MAT_LEAF: u8 = 160;

/// Kinds of tree crown, for the colours of the seasons.
#[derive(Clone, Copy)]
pub enum Crown {
    /// turns gold, orange, red or rust in autumn and is bare in winter; some blossom in spring
    Broadleaf = 0,
    /// birches and poplars: turn gold
    Birch = 1,
    /// evergreen
    Conifer = 2,
    Palm = 3,
}

/// uv of a tree crown's vertices: its kind and a random number of its own (0..1), which spreads
/// out when each tree turns and drops its leaves and picks its autumn colour.
pub fn leaf_uv(kind: Crown, seed: f32) -> [f32; 2] {
    [kind as i32 as f32 + seed.rem_euclid(1.0).min(0.999), -1.0]
}

/// What the weather may do to the surfaces drawn (see `Renderer::set_surface`).
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Surface {
    /// the city and the land: snow lies on it, rain wets it, lakes and rivers freeze
    World,
    /// the Baltic: it does not freeze
    Sea,
    /// vehicles and people: they stay clean and dry
    Vehicle,
}

/// Most raindrops (or snowflakes) drawn at once.
pub const PRECIP_MAX: usize = 14000;

/// Rain or snow falling in a box around the camera (see `Renderer::draw_precip`).
pub struct Precip {
    /// how many of the particles to draw (up to `PRECIP_MAX`)
    pub count: usize,
    /// flakes (round, fluttering) rather than drops (streaks)
    pub snow: bool,
    /// the box, m
    pub size: Vec3,
    /// where the particles are in the box (they fall and the camera moves), fractions of it
    pub shift: [f32; 3],
    /// seconds, for the flutter of the flakes
    pub time: f32,
    /// how far a drop moves relative to the camera while the frame is exposed (the streak), m
    pub streak: Vec3,
    /// rgb and opacity
    pub colour: [f32; 4],
}

pub fn shade(col: [u8; 3], normal: Vec3) -> [u8; 3] {
    let n = normal.normalize_or_zero();
    let diffuse = n.dot(SUN.normalize()).max(0.0);
    let s = 0.52 + 0.55 * diffuse;
    [
        (col[0] as f32 * s).min(255.0) as u8,
        (col[1] as f32 * s).min(255.0) as u8,
        (col[2] as f32 * s).min(255.0) as u8,
    ]
}

/// How vertices added to a mesh are put on the terrain (heights given relative to the ground).
#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub enum Place {
    /// as given (vehicle models, the map, geometry with absolute heights)
    #[default]
    Local,
    /// draped over the terrain vertex by vertex (ground layers)
    Drape,
    /// an object standing on the ground at height `base`: it is lifted rigidly, but its lowest
    /// metres stretch down (or up) to meet the ground under each vertex, so walls on a slope
    /// neither float nor hang in the air
    Stand(f32),
    /// lifted rigidly by this much (things on bridges and ramps)
    Lift(f32),
}

/// Height of the band at the foot of standing objects that follows the ground.
const STAND_BLEND: f32 = 4.0;

impl Place {
    pub fn apply(self, p: Vec3) -> Vec3 {
        let y = match self {
            Place::Local => return p,
            Place::Drape => p.y + crate::terrain::height(Vec2::new(p.x, p.z)),
            Place::Stand(base) => {
                let g = crate::terrain::height(Vec2::new(p.x, p.z));
                let w = (1.0 - p.y / STAND_BLEND).clamp(0.0, 1.0);
                p.y + base + (g - base).clamp(-0.8 * STAND_BLEND, 0.8 * STAND_BLEND) * w
            }
            Place::Lift(base) => p.y + base,
        };
        Vec3::new(p.x, y, p.z)
    }
}

pub struct MeshBuilder {
    pub v: Vec<Vtx>,
    pub i: Vec<u32>,
    pub min: Vec3,
    pub max: Vec3,
    /// placement of vertices added from now on
    pub place: Place,
}

impl Default for MeshBuilder {
    /// An empty mesh with an empty (inverted) bounding box, so the first vertex sets it.
    fn default() -> Self {
        Self::new()
    }
}

impl MeshBuilder {
    pub fn new() -> Self {
        MeshBuilder { v: Vec::new(), i: Vec::new(), min: Vec3::splat(f32::MAX), max: Vec3::splat(f32::MIN), place: Place::Local }
    }

    pub fn vert(&mut self, p: Vec3, col: [u8; 3], tint: bool, uv: [f32; 2]) -> u32 {
        self.vert_m(p, col, if tint { MAT_TINT } else { MAT_PLAIN }, uv)
    }

    /// Vertex with an explicit material code.
    pub fn vert_m(&mut self, p: Vec3, col: [u8; 3], mat: u8, uv: [f32; 2]) -> u32 {
        let p = self.place.apply(p);
        self.min = self.min.min(p);
        self.max = self.max.max(p);
        self.v.push(Vtx { pos: p.to_array(), col: [col[0], col[1], col[2], mat], uv });
        (self.v.len() - 1) as u32
    }

    /// Triangle with a material code.
    pub fn tri_m(&mut self, a: Vec3, b: Vec3, c: Vec3, col: [u8; 3], mat: u8) {
        let i0 = self.vert_m(a, col, mat, [0.0, -1.0]);
        let i1 = self.vert_m(b, col, mat, [0.0, -1.0]);
        let i2 = self.vert_m(c, col, mat, [0.0, -1.0]);
        self.i.extend_from_slice(&[i0, i1, i2]);
    }

    /// Quad with per-corner colours and a material code.
    pub fn quad_m(&mut self, p: [Vec3; 4], cols: [[u8; 3]; 4], mat: u8) {
        let base = self.v.len() as u32;
        for k in 0..4 {
            self.vert_m(p[k], cols[k], mat, [0.0, -1.0]);
        }
        self.i.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
    }

    /// Radial light: a fan from a bright centre to a dark rim (for the additive pass).
    /// `ax`/`ay` span the ellipse plane.
    pub fn glow_fan(&mut self, c: Vec3, ax: Vec3, ay: Vec3, col: [u8; 3], mat: u8) {
        let n = 12u32;
        let base = self.vert_m(c, col, mat, [0.0, -1.0]);
        for k in 0..n {
            let a = k as f32 / n as f32 * std::f32::consts::TAU;
            self.vert_m(c + ax * a.cos() + ay * a.sin(), [0, 0, 0], mat, [0.0, -1.0]);
        }
        for k in 0..n {
            self.i.extend_from_slice(&[base, base + 1 + k, base + 1 + (k + 1) % n]);
        }
    }

    pub fn with_capacity(vertices: usize, indices: usize) -> Self {
        MeshBuilder { v: Vec::with_capacity(vertices), i: Vec::with_capacity(indices), ..Self::new() }
    }

    /// Makes the vertices from `from` on a tree crown of this kind (see `leaf_uv`).
    pub fn mark_leaves(&mut self, from: usize, kind: Crown, seed: f32) {
        let uv = leaf_uv(kind, seed);
        for v in &mut self.v[from..] {
            v.col[3] = MAT_LEAF;
            v.uv = uv;
        }
    }

    /// Appends another mesh as it is (already placed).
    pub fn extend(&mut self, o: &MeshBuilder) {
        let base = self.v.len() as u32;
        self.v.extend_from_slice(&o.v);
        self.i.extend(o.i.iter().map(|i| i + base));
        self.min = self.min.min(o.min);
        self.max = self.max.max(o.max);
    }

    /// Appends another mesh (placed by this mesh's `place`).
    pub fn append(&mut self, o: &MeshBuilder) {
        if o.i.is_empty() {
            return;
        }
        let base = self.v.len() as u32;
        if self.place == Place::Local {
            self.v.extend_from_slice(&o.v);
            self.min = self.min.min(o.min);
            self.max = self.max.max(o.max);
        } else {
            for v in &o.v {
                let p = self.place.apply(Vec3::from(v.pos));
                self.min = self.min.min(p);
                self.max = self.max.max(p);
                self.v.push(Vtx { pos: p.to_array(), ..*v });
            }
        }
        self.i.extend(o.i.iter().map(|i| i + base));
    }

    /// Regular n-sided frustum around a vertical axis (prism if r0 == r1, pyramid if r1 == 0),
    /// lit per face. `rot` rotates the polygon. `uv` = Some(style offset) puts the facade
    /// pattern on the sides (window rows of 3 per metre-floor), None = plain.
    pub fn frustum(&mut self, c: Vec2, r0: f32, r1: f32, y0: f32, y1: f32, n: usize, rot: f32, col: [u8; 3], uv: Option<f32>) {
        let pt = |k: usize, r: f32, y: f32| {
            let a = rot + k as f32 / n as f32 * std::f32::consts::TAU;
            Vec3::new(c.x + a.cos() * r, y, c.y + a.sin() * r)
        };
        let side = 2.0 * r0 * (std::f32::consts::PI / n as f32).sin();
        for k in 0..n {
            let (a0, a1, b1, b0) = (pt(k, r0, y0), pt(k + 1, r0, y0), pt(k + 1, r1, y1), pt(k, r1, y1));
            let nrm = (a1 - a0).cross(b0 - a0).normalize_or_zero();
            let nrm = if nrm.dot(Vec3::new(a0.x - c.x, 0.0, a0.z - c.y)) < 0.0 { -nrm } else { nrm };
            let colk = shade(col, nrm);
            match uv {
                Some(off) => {
                    let u0 = off + 13.2 + k as f32 * side;
                    let v1 = (y1 - y0).max(0.0);
                    self.quad_uv([a0, a1, b1, b0], colk, true, [[u0, 0.0], [u0 + side, 0.0], [u0 + side, v1], [u0, v1]]);
                }
                None if r1 <= 1e-4 => {
                    let (i0, i1, i2) = (self.vert(a0, colk, true, [0.0, -1.0]), self.vert(a1, colk, true, [0.0, -1.0]), self.vert(b0, colk, true, [0.0, -1.0]));
                    self.i.extend_from_slice(&[i0, i1, i2]);
                }
                None => self.quad([a0, a1, b1, b0], colk),
            }
        }
    }

    /// Thin square beam between two points (lattice members, posts, braces).
    pub fn beam(&mut self, a: Vec3, b: Vec3, r: f32, col: [u8; 3]) {
        let d = (b - a).normalize_or_zero();
        if d == Vec3::ZERO {
            return;
        }
        let up = if d.y.abs() > 0.9 { Vec3::X } else { Vec3::Y };
        let s1 = d.cross(up).normalize() * r;
        let s2 = d.cross(s1).normalize() * r;
        let corners = [s1 + s2, s1 - s2, -s1 - s2, -s1 + s2];
        for k in 0..4 {
            let (p, q) = (corners[k], corners[(k + 1) % 4]);
            let nrm = (p + q).normalize_or_zero();
            self.quad([a + p, a + q, b + q, b + p], shade(col, nrm));
        }
    }

    /// Axis-aligned self-lit box (no baked shading).
    pub fn glow_box(&mut self, min: Vec3, max: Vec3, col: [u8; 3]) {
        let s = self.v.len();
        self.cuboid(min, max, col, false);
        for v in &mut self.v[s..] {
            v.col = [col[0], col[1], col[2], MAT_GLOW];
        }
    }

    pub fn tri(&mut self, a: Vec3, b: Vec3, c: Vec3, col: [u8; 3]) {
        let i0 = self.vert(a, col, true, [0.0, -1.0]);
        let i1 = self.vert(b, col, true, [0.0, -1.0]);
        let i2 = self.vert(c, col, true, [0.0, -1.0]);
        self.i.extend_from_slice(&[i0, i1, i2]);
    }

    /// Quad a-b-c-d (in order around the perimeter).
    pub fn quad_uv(&mut self, p: [Vec3; 4], col: [u8; 3], tint: bool, uv: [[f32; 2]; 4]) {
        let base = self.v.len() as u32;
        for k in 0..4 {
            self.vert(p[k], col, tint, uv[k]);
        }
        self.i.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
    }

    pub fn quad(&mut self, p: [Vec3; 4], col: [u8; 3]) {
        self.quad_uv(p, col, true, [[0.0, -1.0]; 4]);
    }

    /// Flat horizontal quad strip from a 2D quad at height y.
    pub fn flat_quad(&mut self, a: Vec2, b: Vec2, c: Vec2, d: Vec2, y: f32, col: [u8; 3]) {
        self.quad([v3(a, y), v3(b, y), v3(c, y), v3(d, y)], col);
    }

    /// Axis-aligned box in local space, with lighting baked by face normal.
    pub fn cuboid(&mut self, min: Vec3, max: Vec3, col: [u8; 3], tint: bool) {
        let (a, b) = (min, max);
        let faces: [([Vec3; 4], Vec3); 6] = [
            ([Vec3::new(a.x, b.y, a.z), Vec3::new(b.x, b.y, a.z), Vec3::new(b.x, b.y, b.z), Vec3::new(a.x, b.y, b.z)], Vec3::Y),
            ([Vec3::new(a.x, a.y, a.z), Vec3::new(b.x, a.y, a.z), Vec3::new(b.x, a.y, b.z), Vec3::new(a.x, a.y, b.z)], -Vec3::Y),
            ([Vec3::new(b.x, a.y, a.z), Vec3::new(b.x, b.y, a.z), Vec3::new(b.x, b.y, b.z), Vec3::new(b.x, a.y, b.z)], Vec3::X),
            ([Vec3::new(a.x, a.y, a.z), Vec3::new(a.x, b.y, a.z), Vec3::new(a.x, b.y, b.z), Vec3::new(a.x, a.y, b.z)], -Vec3::X),
            ([Vec3::new(a.x, a.y, b.z), Vec3::new(b.x, a.y, b.z), Vec3::new(b.x, b.y, b.z), Vec3::new(a.x, b.y, b.z)], Vec3::Z),
            ([Vec3::new(a.x, a.y, a.z), Vec3::new(b.x, a.y, a.z), Vec3::new(b.x, b.y, a.z), Vec3::new(a.x, b.y, a.z)], -Vec3::Z),
        ];
        for (p, n) in faces {
            self.quad_uv(p, shade(col, n), tint, [[0.0, -1.0]; 4]);
        }
    }
}

fn framebuffer_size() -> (i32, i32) {
    let s = macroquad::prelude::screen_dpi_scale();
    ((macroquad::prelude::screen_width() * s) as i32, (macroquad::prelude::screen_height() * s) as i32)
}

pub fn v3(p: Vec2, y: f32) -> Vec3 {
    Vec3::new(p.x, y, p.y)
}

pub struct GpuMesh {
    pub bindings: Bindings,
    pub count: i32,
    pub min: Vec3,
    pub max: Vec3,
}

/// Time-of-day environment shared by the sky and the scene shaders (see `daynight`).
/// Field order must match `ENV_UNIFORMS`.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Env {
    pub sky_hor: [f32; 4],
    pub sky_low: [f32; 4],
    pub sky_mid: [f32; 4],
    pub sky_zen: [f32; 4],
    /// rgb: horizon glow around the sun, w: sun halo strength
    pub sky_glow: [f32; 4],
    /// rgb: grade tint of dark surfaces, w: saturation
    pub grade_lo: [f32; 4],
    /// rgb: grade tint of bright surfaces
    pub grade_hi: [f32; 4],
    /// x: city lights (lamps, windows), y: stars, z: daylight, w: moon visibility
    pub env: [f32; 4],
    /// xyz: moon direction, w: night
    pub moon: [f32; 4],
    /// xyz: key light for face shading (sun by day, moon by night), w: its strength
    pub light: [f32; 4],
    /// x: cloud cover, y: how wet the ground is, z: snow lying, w: fog (see `weather`)
    pub weather: [f32; 4],
    /// x: rain (ripples on water), y: lightning flash, z: lake ice
    pub storm: [f32; 4],
    /// tree crowns: x: autumn colours, y: leaves fallen, z: blossom, w: fresh spring green (see `season`)
    pub foliage: [f32; 4],
    /// grass: the hue (luminance about 1) it turns towards, and how far (w)
    pub grass: [f32; 4],
    /// farmland: the colour it turns to, and how far (w)
    pub field: [f32; 4],
}

const ENV_UNIFORMS: [&str; 15] = [
    "sky_hor", "sky_low", "sky_mid", "sky_zen", "sky_glow", "grade_lo", "grade_hi", "env", "moon", "light", "weather", "storm", "foliage", "grass", "field",
];

#[repr(C)]
struct Uniforms {
    mvp: Mat4,
    model: Mat4,
    cam: [f32; 4],
    fog: [f32; 4],
    tint: [f32; 4],
    sun: [f32; 4],
    view: [f32; 4],
    /// xyz: the point that `mvp` takes as the origin (the camera, see `Renderer::set_camera`)
    origin: [f32; 4],
    env: Env,
}

#[repr(C)]
struct SkyUniforms {
    inv_vp: Mat4,
    cam: [f32; 4],
    sun: [f32; 4],
    view: [f32; 4],
    clouds: [f32; 4],
    bolt: [f32; 4],
    env: Env,
}

#[repr(C)]
struct PrecipUniforms {
    mvp: Mat4,
    pbox: [f32; 4],
    pshift: [f32; 4],
    streak: [f32; 4],
    colour: [f32; 4],
}

fn with_env(mut u: Vec<UniformDesc>) -> Vec<UniformDesc> {
    u.extend(ENV_UNIFORMS.iter().map(|n| UniformDesc::new(n, UniformType::Float4)));
    u
}

pub struct Renderer {
    pipeline: Pipeline,
    /// same shader, no depth test: for flat 2D map layers drawn in order
    flat_pipeline: Pipeline,
    /// same shader, additive blending, no depth write: light pools, halos, beams
    glow_pipeline: Pipeline,
    sky_pipeline: Pipeline,
    sky_quad: Bindings,
    /// falling rain and snow: alpha-blended particles in a box around the camera
    precip_pipeline: Pipeline,
    precip_quads: Bindings,
    /// world to clip space: for culling and the sky (see `set_camera`)
    pub view_proj: Mat4,
    /// camera-relative positions to clip space, for drawing
    view_proj_rel: Mat4,
    pub time: f32,
    pub cam_pos: Vec3,
    /// ground height under the camera (the haze horizon dips with the height above it)
    pub cam_ground: f32,
    pub fog_color: [f32; 3],
    pub fog_start: f32,
    pub fog_end: f32,
    /// direction towards the sun
    pub sun_dir: Vec3,
    /// time-of-day environment for the 3D view
    pub env: Env,
    /// fixed environment for the 2D map
    flat_env: Env,
    /// the sky's cloud layer (drift x, z, darkness) and lightning (azimuth, seed, bolt, flash);
    /// see `Weather::sky`
    pub sky_clouds: [f32; 4],
    pub sky_bolt: [f32; 4],
    /// what the weather may do to the surfaces drawn next
    surface: Cell<Surface>,
}

/// Sky colour for a view direction; shared by the sky pass and the fog.
/// Also declares the time-of-day uniforms (`Env`).
const SKY_FN: &str = r#"
uniform highp vec4 sky_hor;
uniform highp vec4 sky_low;
uniform highp vec4 sky_mid;
uniform highp vec4 sky_zen;
uniform highp vec4 sky_glow;
uniform highp vec4 grade_lo;
uniform highp vec4 grade_hi;
uniform highp vec4 env;
uniform highp vec4 moon;
uniform highp vec4 light;
uniform highp vec4 weather;
uniform highp vec4 storm;
uniform highp vec4 foliage;
uniform highp vec4 grass;
uniform highp vec4 field;

vec3 sky_col(vec3 d, vec3 sun) {
    float h = d.y;
    vec3 c = mix(sky_hor.rgb, sky_low.rgb, smoothstep(0.0, 0.07, h));
    c = mix(c, sky_mid.rgb, smoothstep(0.05, 0.22, h));
    c = mix(c, sky_zen.rgb, smoothstep(0.18, 0.75, h));
    // warm glow around the sun, hugging the horizon
    vec2 dh = normalize(d.xz + vec2(1e-5));
    vec2 sh = normalize(sun.xz + vec2(1e-5));
    float az = max(dot(dh, sh), 0.0);
    float s = max(dot(d, sun), 0.0);
    c += sky_glow.rgb * pow(az, 6.0) * (1.0 - smoothstep(0.0, 0.35, h));
    c += mix(vec3(1.0, 0.55, 0.30), vec3(1.0, 0.92, 0.80), env.z) * pow(s, 40.0) * sky_glow.w;
    return c;
}

/// From up high the ground melts into the haze at the fog distance, below eye level: the sky's
/// horizon is lowered by this much (sine of the angle) to meet it. Negligible at street level.
float horizon_dip(float cam_y, float fog_end) {
    return min(max(cam_y, 0.0) / max(fog_end, 1.0), 0.9);
}

/// Sky colour in direction d with the lowered horizon; below it, the haze. Also the colour of
/// fully fogged geometry, so the far scene melts into the sky behind it.
vec3 haze_col(vec3 d, float dip, vec3 sun) {
    return sky_col(vec3(d.x, max(d.y + dip, 0.02), d.z), sun);
}
"#;

const VERTEX: &str = r#"#version 100
attribute vec3 in_pos;
attribute vec4 in_col;
attribute vec2 in_uv;
uniform mat4 mvp;
uniform mat4 model;
uniform vec4 origin;
uniform vec4 cam;
uniform vec4 fog;
uniform vec4 tint;
uniform vec4 sun;
varying lowp vec3 v_col;
varying highp vec2 v_uv;
varying highp vec3 v_world;
varying highp float v_mat;
varying highp vec3 v_rel;
void main() {
    vec4 wp = model * vec4(in_pos, 1.0);
    v_rel = wp.xyz - cam.xyz;
    // relative to the camera before the projection: world coordinates run to 13 km, where f32
    // steps are ~1 mm, and the projection would turn that rounding into centimetres of depth
    // jitter (the ground layers flicker far from the origin)
    gl_Position = mvp * vec4(wp.xyz - origin.xyz, 1.0);
    vec3 c = in_col.rgb / 255.0;
    float m = in_col.a;
    float tinted = (m > 250.0 || abs(m - 192.0) < 8.0) ? 1.0 : 0.0;
    v_col = mix(c, c * tint.rgb, tinted);
    v_mat = m;
    v_uv = in_uv;
    v_world = wp.xyz;
}
"#;

const FRAGMENT_MAIN: &str = r#"
varying lowp vec3 v_col;
varying highp vec2 v_uv;
varying highp vec3 v_world;
varying highp float v_mat;
varying highp vec3 v_rel;
uniform highp mat4 model;
uniform highp vec4 fog;
uniform highp vec4 cam;
uniform highp vec4 sun;
uniform highp vec4 view;

float hash(vec2 p) {
    return fract(sin(dot(p, vec2(12.9898, 78.233))) * 43758.5453);
}

float ndist_ground(float d) {
    return 1.0 - smoothstep(40.0, 160.0, d);
}

/// Stripes: 1 where fract(x) >= d, else 0, averaged over the w periods a pixel spans, so that
/// they blur into their mean instead of shimmering when a pixel covers much of a stripe. (w is
/// held above 0.02: x runs to thousands of periods, where fract keeps ~0.001 of a period.)
float stripes(float x, float d, float w) {
    w = max(w, 0.02);
    vec2 a = vec2(x - 0.5 * w, x + 0.5 * w);
    vec2 f = fract(a);
    return ((floor(a.y) - floor(a.x)) * (1.0 - d) + max(f.y - d, 0.0) - max(f.x - d, 0.0)) / w;
}

vec3 neon(float k) {
    if (k < 0.25) return vec3(1.0, 0.18, 0.62);   // hot pink
    if (k < 0.50) return vec3(0.15, 0.92, 1.0);   // cyan
    if (k < 0.70) return vec3(0.66, 0.30, 1.0);   // violet
    if (k < 0.85) return vec3(1.0, 0.55, 0.12);   // sunset orange
    return vec3(0.35, 1.0, 0.55);                 // mint
}

/// Smooth value noise, about 0..1, with features about one unit apart.
float vnoise(vec2 p) {
    vec2 i = floor(p);
    vec2 f = fract(p);
    f = f * f * (3.0 - 2.0 * f);
    return mix(mix(hash(i), hash(i + vec2(1.0, 0.0)), f.x), mix(hash(i + vec2(0.0, 1.0)), hash(i + vec2(1.0, 1.0)), f.x), f.y);
}

/// `vnoise`, fading to its mean once a pixel (`fp` wide, in the same units) covers much of a
/// feature, so that it does not shimmer from afar.
float vnoise_aa(vec2 p, float fp) {
    return mix(0.5, vnoise(p), 1.0 - smoothstep(0.35, 0.9, fp));
}

/// The time-of-day colour grade (dusk: purple shadows, warm pink light), a little extra saturation.
vec3 grade(vec3 c) {
    float l = dot(c, vec3(0.299, 0.587, 0.114));
    c *= mix(grade_lo.rgb, grade_hi.rgb, smoothstep(0.12, 0.85, l));
    float l2 = dot(c, vec3(0.299, 0.587, 0.114));
    return max(mix(vec3(l2), c, grade_lo.w), 0.0);
}

/// A tree crown in the colours of the season. `kind`: 0 broadleaf, 1 birch or poplar, 2 conifer,
/// 3 palm; `seed`: 0..1, the tree's own.
vec3 foliage_col(vec3 c, float kind, float seed) {
    float l = dot(c, vec3(0.299, 0.587, 0.114));
    if (kind > 1.5) {
        // evergreens darken and dull a little in winter
        return mix(c, vec3(l) * vec3(0.9, 1.04, 0.95), 0.3 * foliage.y) * (1.0 - 0.1 * foliage.y);
    }
    // each tree keeps a calendar of its own: some turn and drop their leaves before others
    float turn = clamp((foliage.x - seed * 0.45) / 0.55, 0.0, 1.0);
    float bare = clamp((foliage.y - seed * 0.3) / 0.7, 0.0, 1.0);
    // late spring: fresh lime green
    c = mix(c, c * vec3(1.0, 1.22, 0.78) + vec3(0.02, 0.04, 0.0), foliage.w * 0.8);
    // fruit trees in blossom, pink or white
    if (kind < 0.5 && seed > 0.86) {
        vec3 b = fract(seed * 37.0) < 0.6 ? vec3(1.0, 0.62, 0.82) : vec3(1.0, 0.95, 0.97);
        c = mix(c, b * (l * 2.4 + 0.1), foliage.z);
    }
    // autumn: gold, orange, red or rust (birches and poplars go gold)
    float k = fract(seed * 13.7);
    vec3 a = kind > 0.5 ? vec3(1.0, 0.80, 0.25)
           : (k < 0.35 ? vec3(1.0, 0.70, 0.16) : (k < 0.65 ? vec3(1.0, 0.44, 0.12) : (k < 0.87 ? vec3(0.92, 0.20, 0.14) : vec3(0.72, 0.42, 0.22))));
    c = mix(c, a * (l * 1.9 + 0.04), turn);
    // bare branches: a grey-violet haze of twigs
    return mix(c, vec3(0.50, 0.42, 0.46) * (l * 1.4 + 0.08), bare);
}

/// Rings of raindrops spreading on water: how far they tilt its reflection (xz).
vec2 ripples(vec2 p, float t) {
    vec2 g = vec2(0.0);
    for (int k = 0; k < 2; k++) {
        float fk = float(k);
        vec2 s = p / 0.85 + fk * vec2(0.37, 0.71);
        vec2 cell = floor(s);
        vec2 dv = fract(s) - 0.5 - (vec2(hash(cell + 3.7), hash(cell + 9.1)) - 0.5) * 0.5;
        float tt = fract(t * 0.85 + hash(cell + fk * 19.0));
        float rr = length(dv);
        float ring = 1.0 - smoothstep(0.0, 0.07, abs(rr - tt * 0.42));
        g += dv / max(rr, 1e-3) * ring * (1.0 - tt);
    }
    return g * 0.18;
}

void main() {
    vec3 sund = sun.xyz;
    vec3 V = v_world - cam.xyz;
    float dist = length(V);
    vec3 vd = V / max(dist, 1e-4);
    float m = v_mat;
    bool glow = abs(m - 128.0) < 8.0;
    bool add = abs(m - 96.0) < 8.0 || abs(m - 192.0) < 8.0;
    bool leaf = abs(m - 160.0) < 8.0;
    bool road = abs(m - 64.0) < 8.0;
    bool water = abs(m - 32.0) < 8.0;
    float fogk = clamp((dist - fog.w) / (cam.w - fog.w), 0.0, 1.0);
    vec3 fogc = haze_col(vd, horizon_dip(cam.y - view.x, cam.w), sund);

    float lights = env.x;
    float day = env.z;
    if (add) {
        // lamps and headlights switch off by day; underglow (tinted) stays, dimmer
        float on = abs(m - 192.0) < 8.0 ? mix(0.35, 1.0, lights) : lights;
        // fade light pools out early: at grazing angles far away they turn into streaks
        gl_FragColor = vec4(v_col * on * (1.0 - smoothstep(90.0, 380.0, dist)), 1.0);
        return;
    }

    vec3 c = v_col;
    vec2 q = v_world.xz;
#ifdef DYN_SHADE
    // face normal (world space) from screen-space derivatives, and how much ground a pixel covers
    vec3 n = normalize(cross(dFdx(v_rel), dFdy(v_rel)));
    if (dot(n, v_rel) > 0.0) n = -n;
    float fp = length(fwidth(q));
#else
    // without derivatives only the ground layers are known to face up
    vec3 n = v_uv.y < -1.1 ? vec3(0.0, 1.0, 0.0) : vec3(0.0);
    float fp = dist * 0.0025 / max(abs(vd.y), 0.05);
#endif
    // the baked face shading of the mesh colour and the time of day's relight of it
    float baked = 1.0;
    float relit = 1.0;
#ifdef DYN_SHADE
    if (!glow) {
        // Relight by the time of day. Mesh colours carry face shading baked for a fixed light
        // (`SUN` in render.rs, in model space); the baked factor is divided out and the current
        // key light applied. Horizontal surfaces keep their brightness (the grade handles overall
        // exposure).
        vec3 nl = vec3(dot(model[0].xyz, n), dot(model[1].xyz, n), dot(model[2].xyz, n));
        vec3 baked_l = vec3(-0.7822, 0.5215, -0.3410);
        baked = 0.52 + 0.55 * max(dot(nl, baked_l), 0.0);
        float dif = 0.55 * light.w;
        float now = (0.52 + dif * max(dot(n, light.xyz), 0.0)) / (0.52 + dif * max(light.y, 0.0)) * (0.52 + 0.55 * baked_l.y);
        relit = clamp(now / baked, 0.4, 1.8);
    }
#endif

    // the seasons: tree crowns, grass and fields change colour through the year
    bool ground = v_uv.y < -1.1 && !glow && !road && !water;
    if (leaf) {
        c = foliage_col(c, floor(v_uv.x), fract(v_uv.x));
    } else if (ground) {
        float l = dot(c, vec3(0.299, 0.587, 0.114));
        if (v_uv.y < -1.5 && v_uv.y > -2.5) {
            // farmland (lit like the summer crop); each field (its rows' direction, uv.x) a little different
            c = mix(c, field.rgb * (0.9 + 0.2 * fract(v_uv.x * 7.31)) * (l / 0.65), field.w);
        } else {
            c = mix(c, vec3(l) * grass.rgb, smoothstep(0.01, 0.07, c.g - max(c.r, c.b)) * grass.w);
        }
    }

    // ground layers: large-scale tone variation, crop rows and mowing stripes. Patterns fade to
    // their average once a pixel covers a good part of a period (they would shimmer from afar).
    if (ground) {
        float nz = mix(0.5, hash(floor(q / 23.0)), 1.0 - smoothstep(4.0, 11.0, fp)) * 0.5
                 + mix(0.5, hash(floor(q / 61.0) + 7.0), 1.0 - smoothstep(10.0, 30.0, fp)) * 0.5;
        c *= 0.9 + 0.2 * nz;
        if (v_uv.y < -1.5) {
            vec2 dir = vec2(cos(v_uv.x), sin(v_uv.x));
            float s = dot(q, dir);
#ifdef DYN_SHADE
            float fs = fwidth(s);
#else
            float fs = fp;
#endif
            if (v_uv.y < -2.5) c *= mix(0.965, 0.93 + 0.07 * stripes(s / 6.0, 0.5, fs / 6.0), 1.0 - smoothstep(1.0, 3.0, fp)); // mowing
            else c *= mix(1.0, 0.86 + 0.14 * stripes(s / 1.6, 0.45, fs / 1.6), ndist_ground(dist) * (1.0 - smoothstep(0.3, 0.8, fp))); // crop rows
        }
    }

    // snow lies on what faces up (crowns catch it on their slopes): in patches while it is thin,
    // cleared from the streets to grey slush at the sides; not on vehicles (view.z)
    bool outdoors = view.z < 0.5;
    float snowk = 0.0;
    if (weather.z > 0.0 && outdoors && !glow && !water) {
        float face = leaf ? smoothstep(0.1, 0.5, n.y) : smoothstep(0.55, 0.85, n.y);
        if (face > 0.0) {
            float nz = vnoise_aa(q / 7.0, fp / 7.0) * 0.65 + vnoise_aa(q / 1.9 + 31.0, fp / 1.9) * 0.35;
            float cover = weather.z * (road ? 0.55 : 1.0);
            snowk = face * smoothstep(nz - 0.1, nz + 0.1, cover * 1.2 - 0.1);
            vec3 sn = road ? vec3(0.62, 0.62, 0.68) : vec3(0.93, 0.95, 1.0);
            c = mix(c, sn * baked * (0.96 + 0.08 * nz), snowk);
        }
    }
    // rain darkens what it wets (the streets reflect instead, below)
    if (weather.y > 0.0 && outdoors && !glow && !water && !road) {
        c *= 1.0 - 0.25 * weather.y * smoothstep(0.5, 0.9, n.y) * (1.0 - snowk);
    }

    if (!glow) {
        c = grade(c * relit);
    }
    // share of windows with the lights on
    float wl = mix(0.15, 1.0, lights);

    if (v_uv.y >= 0.0) {
        // facade: uv.x = style * 4000 + distance along the facade, uv.y = height (3 units per floor)
        float st = floor(v_uv.x / 4000.0);
        float u = v_uv.x - st * 4000.0;
        bool shop = st > 9.5;
        if (shop) st -= 10.0;
        float v = v_uv.y;
        float bseed = hash(floor(v_world.xz / 37.0));
        // window cell width and window rectangle (fractions of the cell)
        float cw = 3.3; vec4 win = vec4(0.27, 0.73, 0.30, 0.78);
        float cellh = 3.0;
        if (st < 0.5)      { cw = 3.6; win = vec4(0.30, 0.70, 0.32, 0.74); }           // house
        else if (st < 1.5) { cw = 2.8; win = vec4(0.31, 0.69, 0.20, 0.80); }           // tenement
        else if (st < 2.5) { cw = 3.0; win = vec4(0.15, 0.85, 0.34, 0.76); }           // prefab block
        else if (st < 3.5) { cw = 1.6; win = vec4(0.05, 0.95, 0.10, 0.94); }           // glass office
        else if (st < 4.5) { cw = 6.0; win = vec4(0.06, 0.94, 0.62, 0.86); }           // industrial
        else if (st < 5.5) { cw = 4.2; win = vec4(0.37, 0.63, 0.12, 0.86); cellh = 9.0; } // gothic
        else if (st < 6.5) { cw = 3.0; win = vec4(0.30, 0.70, 0.28, 0.76); }           // brick
        else if (st < 7.5) { cw = 3.3; win = vec4(0.04, 0.96, 0.08, 0.80); }           // storefront
        else if (st < 8.5) { cw = 2.8; win = vec4(0.33, 0.67, 0.32, 0.70); }           // half-timbered
        else               { cw = 1.8; win = vec4(0.04, 0.96, 0.30, 0.80); }           // modernist ribbon
        float fx = fract(u / cw);
        float fy = fract(v / cellh);
        vec2 cell = vec2(floor(u / cw), floor(v / cellh));
        float floor_i = floor(v / 3.0);
        float ffy = fract(v / 3.0);
        bool inwin = fx > win.x && fx < win.y && fy > win.z && fy < win.w;
        float ndist = 1.0 - smoothstep(25.0, 70.0, dist);

        // wall texture per style
        if (st > 4.5 && st < 6.5) {
            // brick: courses with offset joints and per-brick tone
            float bv = v / 0.09;
            float bu = u / 0.26 + 0.5 * mod(floor(bv), 2.0);
            float tone = 0.88 + 0.24 * hash(vec2(floor(bu), floor(bv)));
            bool mortar = fract(bu) < 0.07 || fract(bv) < 0.14;
            c *= mix(1.0, mortar ? 1.3 : tone, ndist);
        } else if (st > 3.5 && st < 4.5) {
            c *= 0.9 + 0.1 * step(0.5, fract(u / 0.45));                     // corrugated metal
        } else if (st > 1.5 && st < 2.5) {
            if (fract(u / 6.0) < 0.01 || ffy < 0.02) c *= 0.8;                // panel joints
            if (ffy < 0.3) c *= 1.06;                                          // spandrel band
        } else if (st > 0.5 && st < 1.5) {
            if (ffy > 0.93) c *= 0.78;                                         // string course
            if (floor_i < 0.5 && ffy < 0.06) c *= 0.7;                         // plinth
        } else if (st > 7.5 && st < 8.5) {
            // timber frame on white plaster
            float bx = fract(u / 1.4);
            float bay = floor(u / 1.4);
            bool beam = bx < 0.07 || ffy < 0.05 || ffy > 0.95 || abs(ffy - 0.5) < 0.025;
            if (mod(bay, 3.0) < 0.5 && abs(bx - ffy) < 0.05) beam = true;
            if (beam && !inwin) c = vec3(0.20, 0.12, 0.10);
        } else if (st > 6.5 && st < 7.5) {
            if (floor_i > 0.5 && fract(v / 1.5) < 0.1) c *= 0.82;              // horizontal cladding
        } else if (st > 8.5) {
            if (ffy < 0.3 || ffy > 0.8) c *= 1.04;
            if (fx < 0.04 || fx > 0.96) c *= 0.75;                             // mullions
        }

        // which cells have windows
        if (st > 3.5 && st < 4.5 && floor_i > 0.5) inwin = false;              // industrial: one high band
        if (st > 6.5 && st < 7.5 && floor_i > 0.5) inwin = false;              // storefront: ground floor only
        if (st > 4.5 && st < 5.5) {
            // lancet: narrow pointed top
            float top = win.w - 0.14;
            if (fy > top) {
                float k = (win.w - fy) / 0.14;
                float hwid = (win.y - win.x) * 0.5 * k;
                inwin = abs(fx - 0.5) < hwid;
            }
        }

        if (inwin) {
            float f = hash(cell + bseed * 17.0);
            float g = hash(cell.yx * 1.7 + 3.1 + bseed);
            if (st > 2.5 && st < 3.5) {
                // office glass: whole floors lit or dark, reflective
                float fl = hash(vec2(floor_i, bseed * 7.0));
                vec3 r = vec3(vd.x, abs(vd.y) + 0.05, vd.z);
                c = vec3(0.04, 0.07, 0.16) + sky_col(normalize(r), sund) * 0.42;
                if (fl > 1.0 - 0.55 * wl && f > 0.15) { c = mix(vec3(0.75, 0.88, 1.0), vec3(1.0, 0.8, 0.95), g) * (0.55 + 0.3 * f); glow = true; }
                if (fx < 0.07 || fx > 0.93) c *= 0.4;
            } else if (st > 4.5 && st < 5.5) {
                // stained glass
                float t = hash(floor(vec2(u / 0.35, v / 0.35)));
                vec3 sg = t < 0.3 ? vec3(0.25, 0.35, 1.0) : (t < 0.55 ? vec3(1.0, 0.25, 0.3) : (t < 0.8 ? vec3(1.0, 0.75, 0.3) : vec3(0.4, 0.9, 0.6)));
                c = sg * mix(0.32, 0.55, lights);
                if (fract(u / 0.35) < 0.08 || fract(v / 0.35) < 0.08) c *= 0.3;
                glow = true;
            } else if (st > 6.5 && st < 7.5) {
                c = mix(vec3(1.0, 0.85, 0.6), vec3(1.0, 0.6, 0.85), g) * (0.7 + 0.3 * f);  // shop window
                if (fx < 0.06 || fx > 0.94) c *= 0.35;
                glow = true;
            } else if (f > 1.0 - (st < 0.5 ? 0.4 : 0.5) * wl) {
                // lit window: mostly warm, some neon-coloured
                vec3 w = g < 0.55 ? vec3(1.0, 0.74, 0.42) : (g < 0.72 ? vec3(1.0, 0.36, 0.78) : (g < 0.88 ? vec3(0.35, 0.90, 1.0) : vec3(0.72, 0.50, 1.0)));
                c = w * (0.65 + 0.45 * f);
                if (st > 8.5 && fract(u / 0.9) < 0.08) c *= 0.5;                 // ribbon mullions
                glow = true;
            } else {
                // dark glass reflecting the sky
                vec3 r = vec3(vd.x, abs(vd.y) + 0.05, vd.z);
                c = vec3(0.05, 0.04, 0.12) + sky_col(normalize(r), sund) * mix(0.22, 0.42, day) * (0.6 + f);
            }
        } else if (st < 2.5 && fy > win.z - 0.04 && fy < win.z && fx > win.x - 0.02 && fx < win.y + 0.02) {
            c = c * 0.7;                                                           // sills
        } else if (st > 5.5 && st < 6.5 && fy > win.w && fy < win.w + 0.05 && fx > win.x - 0.03 && fx < win.y + 0.03) {
            c = vec3(0.85, 0.82, 0.78) * 0.7;                                      // light lintels on brick
        }

        // shop-front neon signs above the ground floor (street-facing facades only)
        float fs = fract(u / 9.9);
        if (shop && floor_i < 0.5 && ffy > 0.80 && ffy < 0.93 && fs > 0.12 && fs < 0.88) {
            float seg = floor(u / 9.9);
            float k = hash(vec2(seg, bseed * 31.0));
            if (k > 0.45) {
                c = neon(hash(vec2(seg * 1.3, bseed)));
                glow = true;
            }
        }
    }

    if (road || water) {
        float t = sun.w;
        vec3 r = vec3(vd.x, -vd.y, vd.z);
        if (water) {
            r.x += 0.025 * sin(v_world.z * 0.9 + t * 1.7) + 0.015 * sin(v_world.x * 1.7 - t * 2.3);
            r.z += 0.025 * sin(v_world.x * 0.8 + t * 1.3);
        }
        // puddles on wet streets
        float puddle = 0.0;
        if (road && weather.y > 0.3) {
            float pn = vnoise_aa(q / 3.5, fp / 3.5) * 0.7 + vnoise_aa(q / 1.1 + 5.0, fp / 1.1) * 0.3;
            puddle = smoothstep(0.64, 0.70, pn) * smoothstep(0.3, 0.8, weather.y) * (1.0 - snowk);
        }
        // raindrops ring the water and the puddles
        if (storm.x > 0.01 && dist < 45.0) {
            r.xz += ripples(q, t) * storm.x * (1.0 - smoothstep(20.0, 45.0, dist)) * (water ? 1.0 : puddle);
        }
        r.y = max(r.y, 0.005);
        float ndv = clamp(-vd.y, 0.0, 1.0);
        float fres = 0.04 + 0.96 * pow(1.0 - ndv, 5.0);
        vec3 refl = sky_col(normalize(r), sund);
        if (water) {
            c = mix(mix(vec3(0.03, 0.06, 0.16), vec3(0.04, 0.32, 0.44), day), refl, 0.25 + 0.7 * fres);
            // lakes and rivers freeze over in a hard frost (the sea does not, view.y), and snow lies on the ice
            if (storm.z > 0.0 && view.y < 0.5) {
                float nz = vnoise_aa(q / 23.0, fp / 23.0) * 0.6 + vnoise_aa(q / 5.0 + 17.0, fp / 5.0) * 0.4;
                float ice = smoothstep(nz - 0.06, nz + 0.06, storm.z * 1.15 - 0.08);
                float on = smoothstep(nz - 0.15, nz + 0.15, weather.z * 1.2 - 0.1);
                vec3 icec = grade(mix(vec3(0.55, 0.68, 0.80), vec3(0.84, 0.87, 0.95), on) * 0.81) + refl * 0.12 * (1.0 - on);
                c = mix(c, icec, ice);
            }
        } else {
            // dry streets keep some of the neon wet look, wet ones mirror the sky (not under snow)
            c = mix(c, refl * 0.85, fres * mix(0.75, 0.45, day) * mix(0.6, 1.0, weather.y) * (1.0 - snowk));
            c = mix(c, refl * 0.8, puddle * (0.3 + 0.5 * fres));
        }
    }

    gl_FragColor = vec4(mix(c, fogc, glow ? fogk * 0.85 : fogk), 1.0);
}
"#;

const SKY_VERTEX: &str = r#"#version 100
attribute vec3 in_pos;
attribute vec4 in_col;
attribute vec2 in_uv;
varying highp vec2 v_ndc;
void main() {
    gl_Position = vec4(in_pos.xy, 0.0, 1.0);
    v_ndc = in_pos.xy;
}
"#;

const SKY_FRAGMENT: &str = r#"
varying highp vec2 v_ndc;
uniform highp mat4 inv_vp;
uniform highp vec4 cam;
uniform highp vec4 sun;
uniform highp vec4 view;
uniform highp vec4 clouds;
uniform highp vec4 bolt;

float hash(vec2 p) {
    return fract(sin(dot(p, vec2(12.9898, 78.233))) * 43758.5453);
}

float noise2(vec2 p) {
    vec2 i = floor(p);
    vec2 f = fract(p);
    f = f * f * (3.0 - 2.0 * f);
    return mix(mix(hash(i), hash(i + vec2(1.0, 0.0)), f.x), mix(hash(i + vec2(0.0, 1.0)), hash(i + vec2(1.0, 1.0)), f.x), f.y);
}

/// Fractal noise for the clouds, about 0..1.
float fbm(vec2 p) {
    float s = 0.0;
    float a = 0.5;
    for (int k = 0; k < 5; k++) {
        s += a * noise2(p);
        p = p * 2.07 + vec2(13.1, 7.7);
        a *= 0.5;
    }
    return s / 0.96875;
}

float hash3(vec3 p) {
    return fract(sin(dot(p, vec3(127.1, 311.7, 74.7))) * 43758.5453);
}

float noise3(vec3 p) {
    vec3 i = floor(p);
    vec3 f = fract(p);
    f = f * f * (3.0 - 2.0 * f);
    return mix(mix(mix(hash3(i), hash3(i + vec3(1.0, 0.0, 0.0)), f.x),
                   mix(hash3(i + vec3(0.0, 1.0, 0.0)), hash3(i + vec3(1.0, 1.0, 0.0)), f.x), f.y),
               mix(mix(hash3(i + vec3(0.0, 0.0, 1.0)), hash3(i + vec3(1.0, 0.0, 1.0)), f.x),
                   mix(hash3(i + vec3(0.0, 1.0, 1.0)), hash3(i + vec3(1.0, 1.0, 1.0)), f.x), f.y), f.z);
}

/// Star colour from a random number: mostly white and blue-white, some warm, a few pink.
vec3 star_tint(float r) {
    if (r < 0.35) return vec3(0.74, 0.84, 1.0);
    if (r < 0.75) return vec3(1.0, 0.97, 0.94);
    if (r < 0.92) return vec3(1.0, 0.80, 0.60);
    return vec3(1.0, 0.66, 0.88);
}

/// One layer of stars on the celestial sphere (direction q). The sphere is split into a cube-sphere
/// grid with n cells across each half face; a cell holds a star with probability `density`, placed
/// away from the cell edges. `pix` is the angular size of a pixel, so stars keep their size on screen.
/// `glint` adds a halo and four-point spikes to the brightest stars.
vec3 star_layer(vec3 q, float n, float density, float seed, float pix, float bmin, float bmax,
                float size, float glint, float t, float tw_amp) {
    vec3 a = abs(q);
    vec3 U;
    vec3 V;
    vec3 W;
    vec2 uv;
    if (a.x >= a.y && a.x >= a.z) {
        W = vec3(sign(q.x), 0.0, 0.0); U = vec3(0.0, 1.0, 0.0); V = vec3(0.0, 0.0, 1.0); uv = q.yz / a.x;
    } else if (a.y >= a.z) {
        W = vec3(0.0, sign(q.y), 0.0); U = vec3(1.0, 0.0, 0.0); V = vec3(0.0, 0.0, 1.0); uv = q.xz / a.y;
    } else {
        W = vec3(0.0, 0.0, sign(q.z)); U = vec3(1.0, 0.0, 0.0); V = vec3(0.0, 1.0, 0.0); uv = q.xy / a.z;
    }
    vec2 id = floor(uv * n);
    vec2 cs = id + vec2(dot(W, vec3(1.0, 3.0, 9.0)) * 97.0 + seed);
    if (hash(cs) > density) return vec3(0.0);
    float r1 = hash(cs + 13.7);
    float r2 = hash(cs + 29.1);
    float r3 = hash(cs + 47.3);
    vec2 cuv = (id + 0.25 + 0.5 * vec2(r1, r2)) / n;
    vec3 sc = normalize(cuv.x * U + cuv.y * V + W);
    vec3 o = q - sc;
    float ang = length(o);
    float b = mix(bmin, bmax, r3 * r3 * r3);
    float sig = pix * size * (0.8 + 0.5 * r3);
    float l = exp(-ang * ang / (sig * sig));
    if (glint > 0.0) {
        float k = glint * r3;
        l += k * 0.22 * exp(-ang / (pix * 3.5));
        float ox = abs(dot(o, U)) / pix;
        float oy = abs(dot(o, V)) / pix;
        l += k * 0.5 * (exp(-ox * 1.6 - oy * 0.22) + exp(-oy * 1.6 - ox * 0.22));
    }
    float tw = 1.0 + tw_amp * sin(t * (2.0 + 3.0 * r1) + r2 * 60.0);
    return star_tint(hash(cs + 71.9)) * b * l * tw;
}

void main() {
    vec4 p = inv_vp * vec4(v_ndc, 1.0, 1.0);
    vec3 d = normalize(p.xyz / p.w - cam.xyz);
    vec3 sund = normalize(sun.xyz);
    float t = sun.w;
    // elevation above the lowered horizon (see horizon_dip; cam.w is the fog distance)
    float dip = horizon_dip(cam.y - view.x, cam.w);
    float hy = d.y + dip;
    vec3 c = haze_col(d, dip, sund);
    float day = env.z;
    float night = moon.w;
    // angular size of a pixel
#ifdef DYN_SHADE
    float pix = max(max(length(dFdx(d)), length(dFdy(d))), 1e-4);
#else
    float pix = 0.0012;
#endif

    // Stars and the Milky Way. They sit on a celestial sphere that turns about the pole with the
    // sun's hour angle, so the night sky wheels around Polaris as the hours pass.
    if (hy > 0.0 && env.y > 0.0) {
        float lat = 0.9458; // 54.19 N
        vec3 pole = vec3(0.0, sin(lat), -cos(lat));
        vec3 e1 = normalize(sund - dot(sund, pole) * pole);
        vec3 e2 = cross(pole, e1);
        vec3 q = vec3(dot(d, e1), dot(d, e2), dot(d, pole));

        // fainter towards the horizon (thicker air) and against the brighter city glow
        float lum = dot(c, vec3(0.30, 0.55, 0.15));
        float vis = env.y * smoothstep(0.0, 0.08, hy) * mix(0.45, 1.0, smoothstep(0.02, 0.4, hy))
                  * (1.0 - smoothstep(0.06, 0.40, lum));
        float tw_amp = mix(0.55, 0.15, smoothstep(0.0, 0.5, hy));

        // the Milky Way: a soft, mottled violet band with a dark rift, richer in faint stars
        vec3 gal_n = normalize(vec3(0.87, 0.20, 0.454));
        float gx = dot(q, gal_n);
        float band = exp(-gx * gx / 0.03) + 0.35 * exp(-gx * gx / 0.14);
        float mw = 0.0;
        if (band > 0.02) {
            float nz = noise3(q * 3.0) * 0.55 + noise3(q * 7.0) * 0.30 + noise3(q * 17.0) * 0.15;
            float rift = smoothstep(0.45, 0.75, noise3(q * 5.0 + 11.0)) * exp(-gx * gx / 0.006);
            mw = band * smoothstep(0.25, 0.85, nz) * (1.0 - 0.7 * rift);
            c += vec3(0.42, 0.34, 0.78) * mw * 0.17 * vis;
        }

        vec3 st = star_layer(q, 90.0, 0.30 + 0.45 * mw, 0.0, pix, 0.10, 0.45, 0.85, 0.0, t, tw_amp)
                + star_layer(q, 32.0, 0.28, 101.0, pix, 0.35, 1.00, 1.00, 0.0, t, tw_amp)
                + star_layer(q, 9.0, 0.30, 233.0, pix, 0.80, 1.40, 1.15, 1.0, t, tw_amp);
        // Polaris, almost still above the north
        float pa = length(d - pole);
        st += vec3(1.0, 0.95, 0.88) * (exp(-pa * pa / (pix * pix * 1.6)) + 0.18 * exp(-pa / (pix * 3.5)));
        c += st * vis;
    }

    // long cloud streaks above the horizon: pink/orange at dusk, white by day, dark violet at night
    if (hy > 0.0) {
        float band = sin(hy * 140.0 + sin(atan(d.z, d.x) * 7.0 + t * 0.02) * 2.2);
        float cl = smoothstep(0.55, 1.0, band) * smoothstep(0.02, 0.06, hy) * (1.0 - smoothstep(0.08, 0.20, hy));
        vec2 dh = normalize(d.xz + vec2(1e-5));
        float az = max(dot(dh, normalize(sund.xz + vec2(1e-5))), 0.0);
        vec3 shade_c = mix(vec3(0.55, 0.12, 0.45), vec3(0.98, 0.88, 0.96), day);
        vec3 lit_c = mix(vec3(1.0, 0.62, 0.40), vec3(1.0, 0.98, 0.95), day);
        vec3 cc = mix(mix(shade_c, lit_c, pow(az, 3.0)), vec3(0.30, 0.07, 0.30), night);
        c = mix(c, cc, cl * mix(0.55, 0.7, day) * (1.0 - weather.x) * (1.0 - weather.w));
    }

    // big retro sun with horizontal cut-outs in its lower half (on the horizon only);
    // by day a smaller, paler disc
    float sd = acos(clamp(dot(d, sund), -1.0, 1.0));
    float rad = mix(0.11, 0.065, day);
    if (sd < rad) {
        float y = (d.y - sund.y) / rad;   // -1 bottom .. 1 top
        vec3 sc = mix(vec3(1.0, 0.25, 0.55), vec3(1.0, 0.88, 0.35), clamp(y * 0.5 + 0.6, 0.0, 1.0));
        sc = mix(sc, vec3(1.0, 0.97, 0.86), day);
        float cut = 1.0;
        float stripes = 1.0 - smoothstep(0.12, 0.35, sund.y);
        if (y < 0.15 && stripes > 0.0) {
            float k = (0.15 - y) / 1.15;
            float stripe = fract(y * 7.0);
            cut = step(k * 0.55 * stripes, stripe);
        }
        float edge = smoothstep(rad, rad - 0.004, sd);
        c = mix(c, sc, edge * cut);
    }
    c += mix(vec3(1.0, 0.35, 0.45), vec3(1.0, 0.85, 0.70), day) * exp(-sd * 9.0) * 0.35 * (1.0 - night);

    // full moon opposite the sun: a pale lavender-cyan disc with a soft halo
    if (env.w > 0.0) {
        vec3 md = normalize(moon.xyz);
        float msd = acos(clamp(dot(d, md), -1.0, 1.0));
        float mrad = 0.05;
        if (msd < mrad) {
            vec3 rt = normalize(cross(md, vec3(0.0, 1.0, 0.0)));
            vec3 up = cross(rt, md);
            vec2 q = vec2(dot(d, rt), dot(d, up)) / mrad;
            vec3 mc = mix(vec3(0.62, 0.84, 1.0), vec3(1.0, 0.80, 0.96), clamp(q.y * 0.5 + 0.5, 0.0, 1.0));
            float cr = smoothstep(0.30, 0.22, length(q - vec2(-0.30, 0.25)))
                     + smoothstep(0.20, 0.13, length(q - vec2(0.35, -0.20)))
                     + smoothstep(0.16, 0.10, length(q - vec2(-0.05, -0.48)))
                     + smoothstep(0.12, 0.07, length(q - vec2(0.42, 0.40)));
            mc *= 1.0 - 0.2 * clamp(cr, 0.0, 1.0);
            float edge = smoothstep(mrad, mrad - 0.003, msd);
            c = mix(c, mc, edge * env.w);
        }
        c += vec3(0.55, 0.45, 1.0) * exp(-msd * 12.0) * 0.28 * env.w;
    }

    // a lightning flash brightens what is left of the open sky
    c += vec3(0.25, 0.25, 0.40) * bolt.w * 0.5;

    // A layer of cloud 1500 m up, drifting with the wind: scattered in fair weather, a blanket
    // when it rains (see `weather`). It passes over the sun, the moon and the stars.
    float cover = weather.x * (1.0 - 0.85 * weather.w);
    if (hy > 0.0 && cover > 0.004) {
        // along the view ray to the cloud base (meeting the lowered horizon, like the haze)
        float tc = max(1500.0 - cam.y, 200.0) / max(hy, 0.003);
        float f = fbm((cam.xz + d.xz * tc + clouds.xy) / 2400.0);
        // far off the pattern is too fine to show: it evens out into a sheet
        f = mix(f, 0.5, smoothstep(6000.0, 30000.0, tc) * 0.7);
        float th = 1.0 - cover;
        float dens = max(smoothstep(th - 0.10, th + 0.16, f), smoothstep(0.85, 1.0, cover));
        float thick = clamp((f - th) * 2.2 + cover * 0.4, 0.0, 1.0);
        vec2 dh = normalize(d.xz + vec2(1e-5));
        float az = max(dot(dh, normalize(sund.xz + vec2(1e-5))), 0.0);
        // white by day, pink and gold at dusk, lit from below by the city at night; rain clouds
        // are dark underneath
        vec3 lit = mix(mix(sky_hor.rgb * 1.05 + 0.08, vec3(0.97, 0.96, 1.0), day), sky_hor.rgb * 0.85, night);
        lit += sky_glow.rgb * pow(az, 4.0) * (1.0 - night);
        vec3 cc = mix(lit, lit * mix(0.80, 0.42, clouds.z) * vec3(0.94, 0.93, 1.05), thick);
        // the sun behind thin cloud lights up its edges
        cc += mix(vec3(1.0, 0.62, 0.42), vec3(1.0, 0.96, 0.88), day) * pow(max(dot(d, sund), 0.0), 10.0) * (1.0 - thick) * (1.0 - night) * 0.9;
        // lightning lights the clouds from within
        cc += vec3(0.70, 0.70, 0.95) * bolt.w * (0.35 + 0.65 * thick);
        // towards the horizon the clouds thin into the haze
        c = mix(c, cc, dens * exp(-tc / 40000.0) * smoothstep(0.0, 0.03, hy));
    }

    // a lightning bolt from the cloud base down to the horizon, with a fork
    if (bolt.z > 0.0 && hy > 0.0 && hy < 0.3) {
        float da = mod(atan(d.z, d.x) - bolt.x + 3.14159, 6.28318) - 3.14159;
        if (abs(da) < 0.25) {
            float e = hy / 0.3;
            float off = (noise2(vec2(e * 7.0, bolt.y)) - 0.5) * 0.07 + (noise2(vec2(e * 29.0, bolt.y + 5.0)) - 0.5) * 0.02;
            float w = abs(da - off);
            float fork = 0.4 + 0.3 * fract(bolt.y * 0.37);
            float w2 = e < fork ? abs(da - off - (fork - e) * (fract(bolt.y) > 0.5 ? 0.3 : -0.3) - (noise2(vec2(e * 23.0, bolt.y + 9.0)) - 0.5) * 0.02) : 1.0;
            float core = exp(-w / (pix * 1.3)) + 0.6 * exp(-w2 / pix);
            float halo = exp(-min(w, w2) / 0.015);
            c += vec3(0.85, 0.82, 1.0) * (core * 1.4 + halo * 0.35) * bolt.z * smoothstep(0.0, 0.1, 1.0 - e);
        }
    }

    // below the horizon: city haze
    if (hy < 0.0) {
        c = haze_col(d, dip, sund);
    }
    gl_FragColor = vec4(c, 1.0);
}
"#;

/// Rain and snow: each particle a quad at a random place in a box around the camera (`in_pos`,
/// 0..1), which the shift moves through the box as the particles fall and the camera moves, wrapping
/// at its sides. Raindrops are streaks along their motion relative to the camera, snowflakes
/// round flakes that flutter as they fall. Positions are relative to the camera.
const PRECIP_VERTEX: &str = r#"#version 100
attribute vec3 in_pos;
attribute vec4 in_col;
attribute vec2 in_uv;
uniform mat4 mvp;
uniform vec4 pbox;
uniform vec4 pshift;
uniform vec4 streak;
varying highp vec2 v_uv;
varying highp float v_a;
void main() {
    vec3 rnd = in_col.rgb / 255.0;
    vec3 p = (fract(in_pos + pshift.xyz) - 0.5) * pbox.xyz;
    bool snow = pbox.w > 0.5;
    float t = pshift.w;
    if (snow) {
        p.x += sin(t * (0.6 + rnd.x) + rnd.y * 6.283) * 0.45;
        p.z += sin(t * (0.5 + rnd.z) + rnd.x * 6.283 + 1.7) * 0.45;
    }
    float dist = length(p);
    vec3 vd = p / max(dist, 1e-3);
    vec3 pos;
    if (snow) {
        vec3 side = normalize(cross(vd, vec3(0.0, 1.0, 0.0)) + vec3(1e-4, 0.0, 0.0));
        vec3 up = cross(side, vd);
        float size = max(0.018 + 0.024 * rnd.z, dist * 0.0016);
        pos = p + (side * in_uv.x + up * (in_uv.y * 2.0 - 1.0)) * size;
    } else {
        vec3 s = streak.xyz * (0.75 + 0.5 * rnd.z);
        vec3 side = normalize(cross(vd, s) + vec3(1e-5, 0.0, 0.0));
        pos = p - s * in_uv.y + side * in_uv.x * max(0.004, dist * 0.0011);
    }
    gl_Position = mvp * vec4(pos, 1.0);
    // fade out where they wrap at the box's sides, and right in front of the lens
    vec3 e = abs(p) / (pbox.xyz * 0.5);
    v_a = (1.0 - smoothstep(0.55, 1.0, max(max(e.x, e.y), e.z))) * smoothstep(0.5, 2.0, dist) * (0.55 + 0.45 * rnd.x);
    v_uv = in_uv;
}
"#;

const PRECIP_FRAGMENT: &str = r#"#version 100
precision highp float;
varying highp vec2 v_uv;
varying highp float v_a;
uniform vec4 pbox;
uniform vec4 colour;
void main() {
    float a;
    if (pbox.w > 0.5) {
        a = 1.0 - smoothstep(0.3, 1.0, length(vec2(v_uv.x, v_uv.y * 2.0 - 1.0)));
    } else {
        a = (1.0 - abs(v_uv.x)) * (1.0 - 0.75 * v_uv.y);
    }
    a *= v_a * colour.a;
    gl_FragColor = vec4(colour.rgb * a, a);
}
"#;

/// The particles of `PRECIP_VERTEX`: random places in the unit box and random numbers, the same
/// every run.
fn precip_quads() -> (Vec<Vtx>, Vec<u32>) {
    let mut state = 0x9E37_79B9_7F4A_7C15u64;
    let mut rnd = move || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        (state >> 40) as f32 / (1u64 << 24) as f32
    };
    let mut v = Vec::with_capacity(PRECIP_MAX * 4);
    let mut i = Vec::with_capacity(PRECIP_MAX * 6);
    for k in 0..PRECIP_MAX as u32 {
        let pos = [rnd(), rnd(), rnd()];
        let col = [(rnd() * 255.0) as u8, (rnd() * 255.0) as u8, (rnd() * 255.0) as u8, 0];
        for uv in [[-1.0, 0.0], [1.0, 0.0], [1.0, 1.0], [-1.0, 1.0]] {
            v.push(Vtx { pos, col, uv });
        }
        let b = k * 4;
        i.extend_from_slice(&[b, b + 1, b + 2, b, b + 2, b + 3]);
    }
    (v, i)
}

fn fragment(body: &str) -> String {
    format!("#version 100\nprecision highp float;\n{SKY_FN}\n{body}")
}

/// Fragment shader with time-of-day face shading, which needs screen-space derivatives.
fn fragment_dyn(body: &str) -> String {
    format!("#version 100\n#extension GL_OES_standard_derivatives : enable\n#define DYN_SHADE 1\nprecision highp float;\n{SKY_FN}\n{body}")
}

impl Renderer {
    pub fn new() -> Renderer {
        let gl = unsafe { get_internal_gl() };
        let ctx = gl.quad_context;
        let meta = || ShaderMeta {
            images: vec![],
            uniforms: UniformBlockLayout {
                uniforms: with_env(vec![
                    UniformDesc::new("mvp", UniformType::Mat4),
                    UniformDesc::new("model", UniformType::Mat4),
                    UniformDesc::new("cam", UniformType::Float4),
                    UniformDesc::new("fog", UniformType::Float4),
                    UniformDesc::new("tint", UniformType::Float4),
                    UniformDesc::new("sun", UniformType::Float4),
                    UniformDesc::new("view", UniformType::Float4),
                    UniformDesc::new("origin", UniformType::Float4),
                ]),
            },
        };
        // face shading that follows the sun needs derivatives; fall back to the baked light without them
        let shader = ctx
            .new_shader(ShaderSource::Glsl { vertex: VERTEX, fragment: &fragment_dyn(FRAGMENT_MAIN) }, meta())
            .or_else(|e| {
                eprintln!("dynamic face shading unavailable, using baked lighting: {e:?}");
                ctx.new_shader(ShaderSource::Glsl { vertex: VERTEX, fragment: &fragment(FRAGMENT_MAIN) }, meta())
            })
            .unwrap_or_else(|e| panic!("shader error: {e:?}"));
        let attrs = [
            VertexAttribute::new("in_pos", VertexFormat::Float3),
            VertexAttribute::new("in_col", VertexFormat::Byte4),
            VertexAttribute::new("in_uv", VertexFormat::Float2),
        ];
        let pipeline = ctx.new_pipeline(
            &[BufferLayout::default()],
            &attrs,
            shader,
            PipelineParams {
                depth_test: Comparison::LessOrEqual,
                depth_write: true,
                cull_face: CullFace::Nothing,
                ..Default::default()
            },
        );
        let flat_pipeline = ctx.new_pipeline(
            &[BufferLayout::default()],
            &attrs,
            shader,
            PipelineParams { depth_test: Comparison::Always, depth_write: false, cull_face: CullFace::Nothing, ..Default::default() },
        );
        let glow_pipeline = ctx.new_pipeline(
            &[BufferLayout::default()],
            &attrs,
            shader,
            PipelineParams {
                depth_test: Comparison::LessOrEqual,
                depth_write: false,
                cull_face: CullFace::Nothing,
                color_blend: Some(BlendState::new(Equation::Add, BlendFactor::One, BlendFactor::One)),
                ..Default::default()
            },
        );
        let sky_meta = || ShaderMeta {
            images: vec![],
            uniforms: UniformBlockLayout {
                uniforms: with_env(vec![
                    UniformDesc::new("inv_vp", UniformType::Mat4),
                    UniformDesc::new("cam", UniformType::Float4),
                    UniformDesc::new("sun", UniformType::Float4),
                    UniformDesc::new("view", UniformType::Float4),
                    UniformDesc::new("clouds", UniformType::Float4),
                    UniformDesc::new("bolt", UniformType::Float4),
                ]),
            },
        };
        // derivatives keep the stars a constant size on screen; without them a fixed size is assumed
        let sky_shader = ctx
            .new_shader(ShaderSource::Glsl { vertex: SKY_VERTEX, fragment: &fragment_dyn(SKY_FRAGMENT) }, sky_meta())
            .or_else(|_| ctx.new_shader(ShaderSource::Glsl { vertex: SKY_VERTEX, fragment: &fragment(SKY_FRAGMENT) }, sky_meta()))
            .unwrap_or_else(|e| panic!("sky shader error: {e:?}"));
        let sky_pipeline = ctx.new_pipeline(
            &[BufferLayout::default()],
            &attrs,
            sky_shader,
            PipelineParams { depth_test: Comparison::Always, depth_write: false, cull_face: CullFace::Nothing, ..Default::default() },
        );
        let quad: [Vtx; 4] = [[-1.0, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, 1.0]]
            .map(|p| Vtx { pos: [p[0], p[1], 0.0], col: [0; 4], uv: [0.0; 2] });
        let vb = ctx.new_buffer(BufferType::VertexBuffer, BufferUsage::Immutable, BufferSource::slice(&quad));
        let ib = ctx.new_buffer(BufferType::IndexBuffer, BufferUsage::Immutable, BufferSource::slice(&[0u16, 1, 2, 0, 2, 3]));
        let sky_quad = Bindings { vertex_buffers: vec![vb], index_buffer: ib, images: vec![] };
        let precip_meta = ShaderMeta {
            images: vec![],
            uniforms: UniformBlockLayout {
                uniforms: ["pbox", "pshift", "streak", "colour"]
                    .iter()
                    .fold(vec![UniformDesc::new("mvp", UniformType::Mat4)], |mut u, n| {
                        u.push(UniformDesc::new(n, UniformType::Float4));
                        u
                    }),
            },
        };
        let precip_shader = ctx
            .new_shader(ShaderSource::Glsl { vertex: PRECIP_VERTEX, fragment: PRECIP_FRAGMENT }, precip_meta)
            .unwrap_or_else(|e| panic!("precipitation shader error: {e:?}"));
        let precip_pipeline = ctx.new_pipeline(
            &[BufferLayout::default()],
            &attrs,
            precip_shader,
            PipelineParams {
                depth_test: Comparison::LessOrEqual,
                depth_write: false,
                cull_face: CullFace::Nothing,
                // premultiplied alpha
                color_blend: Some(BlendState::new(Equation::Add, BlendFactor::One, BlendFactor::OneMinusValue(BlendValue::SourceAlpha))),
                ..Default::default()
            },
        );
        let (pv, pi) = precip_quads();
        let vb = ctx.new_buffer(BufferType::VertexBuffer, BufferUsage::Immutable, BufferSource::slice(&pv));
        let ib = ctx.new_buffer(BufferType::IndexBuffer, BufferUsage::Immutable, BufferSource::slice(&pi));
        let precip_quads = Bindings { vertex_buffers: vec![vb], index_buffer: ib, images: vec![] };
        Renderer {
            pipeline,
            flat_pipeline,
            glow_pipeline,
            sky_pipeline,
            sky_quad,
            precip_pipeline,
            precip_quads,
            view_proj: Mat4::IDENTITY,
            view_proj_rel: Mat4::IDENTITY,
            time: 0.0,
            cam_pos: Vec3::ZERO,
            cam_ground: 0.0,
            fog_color: [1.0, 0.40, 0.42],
            fog_start: 220.0,
            fog_end: 1100.0,
            sun_dir: SUN_SKY,
            env: crate::daynight::dusk_env(),
            flat_env: crate::daynight::dusk_env(),
            sky_clouds: [0.0; 4],
            sky_bolt: [0.0; 4],
            surface: Cell::new(Surface::World),
        }
    }

    /// Sets the time of day for the 3D view, on a day with the solar declination `declination`
    /// (degrees, see `season`).
    pub fn set_time_of_day(&mut self, hours: f32, declination: f32) {
        let (sun, env) = crate::daynight::sky(hours, declination);
        self.sun_dir = sun;
        self.fog_color = [env.sky_hor[0], env.sky_hor[1], env.sky_hor[2]];
        self.env = env;
    }

    pub fn upload(&self, mb: &MeshBuilder) -> Option<GpuMesh> {
        if mb.i.is_empty() {
            return None;
        }
        let gl = unsafe { get_internal_gl() };
        let ctx = gl.quad_context;
        let vb = ctx.new_buffer(BufferType::VertexBuffer, BufferUsage::Immutable, BufferSource::slice(&mb.v));
        let ib = ctx.new_buffer(BufferType::IndexBuffer, BufferUsage::Immutable, BufferSource::slice(&mb.i));
        Some(GpuMesh {
            bindings: Bindings { vertex_buffers: vec![vb], index_buffer: ib, images: vec![] },
            count: mb.i.len() as i32,
            min: mb.min,
            max: mb.max,
        })
    }

    /// Camera at `eye` looking at `target`, with a perspective projection of vertical field of
    /// view `fov` (radians) between the `near` and `far` planes.
    pub fn set_camera(&mut self, eye: Vec3, target: Vec3, up: Vec3, fov: f32, aspect: f32, near: f32, far: f32) {
        let proj = Mat4::perspective_rh_gl(fov, aspect, near, far);
        self.view_proj = proj * Mat4::look_at_rh(eye, target, up);
        // built around the camera itself, not as view_proj * translation(eye): that product
        // would cancel the large translations in f32 and keep the rounding
        self.view_proj_rel = proj * Mat4::look_at_rh(Vec3::ZERO, target - eye, up);
        self.cam_pos = eye;
    }

    /// Returns true if the AABB is (at least partly) within the view frustum.
    pub fn visible(&self, min: Vec3, max: Vec3) -> bool {
        // Distance cull
        let c = self.cam_pos;
        let d = Vec3::new(
            (min.x - c.x).max(0.0).max(c.x - max.x),
            0.0,
            (min.z - c.z).max(0.0).max(c.z - max.z),
        );
        if d.length() > self.fog_end {
            return false;
        }
        // Frustum cull: test all 8 corners against each clip plane.
        let mut out = [true; 6];
        for k in 0..8 {
            let p = Vec3::new(
                if k & 1 == 0 { min.x } else { max.x },
                if k & 2 == 0 { min.y } else { max.y },
                if k & 4 == 0 { min.z } else { max.z },
            );
            let q = self.view_proj * p.extend(1.0);
            let planes = [q.x + q.w, q.w - q.x, q.y + q.w, q.w - q.y, q.z + q.w, q.w - q.z];
            for (j, v) in planes.iter().enumerate() {
                if *v >= 0.0 {
                    out[j] = false;
                }
            }
        }
        !out.iter().any(|o| *o)
    }

    pub fn begin(&self) {
        let mut gl = unsafe { get_internal_gl() };
        gl.flush();
        let ctx = gl.quad_context;
        ctx.begin_default_pass(PassAction::Nothing);
        let (w, h) = framebuffer_size();
        ctx.apply_viewport(0, 0, w, h);
        ctx.apply_scissor_rect(0, 0, w, h);
        // sky
        ctx.apply_pipeline(&self.sky_pipeline);
        ctx.apply_bindings(&self.sky_quad);
        let su = SkyUniforms {
            inv_vp: self.view_proj.inverse(),
            cam: [self.cam_pos.x, self.cam_pos.y, self.cam_pos.z, self.fog_end],
            sun: self.sun_uniform(),
            view: [self.cam_ground, 0.0, 0.0, 0.0],
            clouds: self.sky_clouds,
            bolt: self.sky_bolt,
            env: self.env,
        };
        ctx.apply_uniforms(UniformsSource::table(&su));
        ctx.draw(0, 6, 1);
        ctx.apply_pipeline(&self.pipeline);
    }

    fn sun_uniform(&self) -> [f32; 4] {
        let s = self.sun_dir.normalize();
        [s.x, s.y, s.z, self.time]
    }

    /// Starts a second pass over the finished frame with a cleared depth buffer, for geometry
    /// close to the camera drawn with its own depth range (call after `end`).
    pub fn begin_overlay(&self) {
        let mut gl = unsafe { get_internal_gl() };
        gl.flush();
        let ctx = gl.quad_context;
        ctx.begin_default_pass(PassAction::Clear { color: None, depth: Some(1.0), stencil: None });
        let (w, h) = framebuffer_size();
        ctx.apply_viewport(0, 0, w, h);
        ctx.apply_scissor_rect(0, 0, w, h);
        ctx.apply_pipeline(&self.pipeline);
    }

    /// Switches to the additive light pass (call after all opaque geometry).
    pub fn begin_glow(&self) {
        let gl = unsafe { get_internal_gl() };
        gl.quad_context.apply_pipeline(&self.glow_pipeline);
    }

    /// Starts drawing flat (2D map) geometry into a screen rectangle (top-left origin, logical pixels).
    pub fn begin_flat(&self, x: f32, y: f32, w: f32, h: f32) {
        let mut gl = unsafe { get_internal_gl() };
        gl.flush();
        let ctx = gl.quad_context;
        ctx.begin_default_pass(PassAction::Nothing);
        let (_, fh) = framebuffer_size();
        let s = macroquad::prelude::screen_dpi_scale();
        let (vx, vw, vh) = ((x * s) as i32, (w * s) as i32, (h * s) as i32);
        let vy = fh - ((y * s) as i32 + vh);
        ctx.apply_viewport(vx, vy, vw, vh);
        ctx.apply_scissor_rect(vx, vy, vw, vh);
        ctx.apply_pipeline(&self.flat_pipeline);
    }

    /// Draws flat geometry with an explicit clip-space matrix, no fog.
    pub fn draw_flat(&self, mesh: &GpuMesh, mvp: Mat4) {
        let gl = unsafe { get_internal_gl() };
        let ctx = gl.quad_context;
        ctx.apply_bindings(&mesh.bindings);
        let u = Uniforms { mvp, model: Mat4::IDENTITY, cam: [0.0, 1e6, 0.0, 2e9], fog: [0.0, 0.0, 0.0, 1e9], tint: [1.0; 4], sun: [0.0, 1.0, 0.0, 0.0], view: [0.0; 4], origin: [0.0; 4], env: self.flat_env };
        ctx.apply_uniforms(UniformsSource::table(&u));
        ctx.draw(0, mesh.count, 1);
    }

    pub fn end_flat(&self) {
        let gl = unsafe { get_internal_gl() };
        let ctx = gl.quad_context;
        let (w, h) = framebuffer_size();
        ctx.apply_viewport(0, 0, w, h);
        ctx.apply_scissor_rect(0, 0, w, h);
        ctx.end_render_pass();
    }

    /// What the weather does to the surfaces drawn from now on.
    pub fn set_surface(&self, s: Surface) {
        self.surface.set(s);
    }

    pub fn draw(&self, mesh: &GpuMesh, model: Mat4, tint: [f32; 3]) {
        let gl = unsafe { get_internal_gl() };
        let ctx = gl.quad_context;
        ctx.apply_bindings(&mesh.bindings);
        let s = self.surface.get();
        let u = Uniforms {
            mvp: self.view_proj_rel,
            model,
            cam: [self.cam_pos.x, self.cam_pos.y, self.cam_pos.z, self.fog_end],
            fog: [self.fog_color[0], self.fog_color[1], self.fog_color[2], self.fog_start],
            tint: [tint[0], tint[1], tint[2], 1.0],
            sun: self.sun_uniform(),
            view: [self.cam_ground, (s == Surface::Sea) as i32 as f32, (s == Surface::Vehicle) as i32 as f32, 0.0],
            origin: [self.cam_pos.x, self.cam_pos.y, self.cam_pos.z, 0.0],
            env: self.env,
        };
        ctx.apply_uniforms(UniformsSource::table(&u));
        ctx.draw(0, mesh.count, 1);
    }

    /// Draws falling rain or snow around the camera (after the opaque scene: it is blended over it
    /// and hidden behind what is nearer). Leaves the precipitation pipeline applied.
    pub fn draw_precip(&self, p: &Precip) {
        let count = p.count.min(PRECIP_MAX);
        if count == 0 {
            return;
        }
        let gl = unsafe { get_internal_gl() };
        let ctx = gl.quad_context;
        ctx.apply_pipeline(&self.precip_pipeline);
        ctx.apply_bindings(&self.precip_quads);
        let u = PrecipUniforms {
            mvp: self.view_proj_rel,
            pbox: [p.size.x, p.size.y, p.size.z, p.snow as i32 as f32],
            pshift: [p.shift[0], p.shift[1], p.shift[2], p.time],
            streak: [p.streak.x, p.streak.y, p.streak.z, 0.0],
            colour: p.colour,
        };
        ctx.apply_uniforms(UniformsSource::table(&u));
        ctx.draw(0, count as i32 * 6, 1);
    }

    pub fn end(&self) {
        let gl = unsafe { get_internal_gl() };
        gl.quad_context.end_render_pass();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bounds_start_empty_and_grow() {
        for mut mb in [MeshBuilder::new(), MeshBuilder::default(), MeshBuilder::with_capacity(3, 3)] {
            mb.tri(Vec3::new(5.0, 1.0, 5.0), Vec3::new(6.0, 1.0, 5.0), Vec3::new(5.0, 2.0, 6.0), [9, 9, 9]);
            assert_eq!((mb.min, mb.max), (Vec3::new(5.0, 1.0, 5.0), Vec3::new(6.0, 2.0, 6.0)));
        }
    }

    #[test]
    fn extend_offsets_the_indices() {
        let mut a = MeshBuilder::new();
        a.tri(Vec3::ZERO, Vec3::X, Vec3::Z, [1, 1, 1]);
        let mut b = MeshBuilder::new();
        b.tri(Vec3::Y, Vec3::X + Vec3::Y, Vec3::Z + Vec3::Y, [2, 2, 2]);
        a.extend(&b);
        assert_eq!(a.i, vec![0, 1, 2, 3, 4, 5]);
        assert_eq!((a.min, a.max), (Vec3::ZERO, Vec3::ONE));
    }
}
