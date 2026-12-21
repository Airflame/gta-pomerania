//! Building meshes on the CPU: the vertex format, the material codes, baked face shading and the
//! `MeshBuilder` with its shape primitives.

use super::lights::Light;
use crate::terrain;
use macroquad::prelude::{Mat4, Vec2, Vec3};
use std::f32::consts::{PI, TAU};

#[repr(C)]
#[derive(Clone, Copy)]
pub struct MeshVertex {
    pub position: [f32; 3],
    /// rgb + material code in alpha (see `MATERIAL_*`)
    pub color: [u8; 4],
    /// On facades uv.x is the distance along the facade and uv.y the height above the ground;
    /// uv.y < 0 means no windows, uv.y <= -1.25 a ground layer (see `GroundCover::uv`)
    pub uv: [f32; 2],
}

/// uv of geometry without a facade pattern.
pub const PLAIN_UV: [f32; 2] = [0.0, -1.0];

/// What covers a ground layer: the shader draws a pattern of its own on each (see `nature.glsl`,
/// keep the codes in sync with `COVER_*` there).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum GroundCover {
    /// a crop of its own per field, in rows
    Farmland = 0,
    /// mowing stripes
    Lawn = 1,
    /// tall grass in tussocks, dry patches and drifts of wildflowers
    Meadow = 2,
    /// moss, leaf litter and ferns
    ForestFloor = 3,
    /// rippled sand, wet near the water
    Sand = 4,
    /// sedge and reeds with pools of open water
    Wetland = 5,
    /// heather, purple in late summer
    Heath = 6,
    /// bushes and rough grass
    Scrub = 7,
    /// garden plots: vegetable beds, lawns and paths
    Allotments = 8,
    /// flowers
    Flowerbed = 9,
}

/// Ground covers are coded in uv.y from here down, one unit each...
const GROUND_COVER_UV_START: f32 = -2.0;
/// ...a cover's own value (0..1, see `GroundCover::uv`) in this span of the unit, this far in
/// from its ends, so that it never spills into the next cover's code.
const GROUND_COVER_VALUE_MARGIN: f32 = 0.1;
const GROUND_COVER_VALUE_SPAN: f32 = 0.8;

/// Ground patterns run in one of this many directions over 0..π, each the middle of its step, so
/// that the shader can tell the step's number exactly (keep in sync with `nature.glsl`).
const PATTERN_DIRECTIONS: f32 = 256.0;

impl GroundCover {
    /// The direction (radians, 0..π) of the pattern of an area with random `share` (0..1).
    pub fn direction(share: f32) -> f32 {
        let step = (share * PATTERN_DIRECTIONS).floor().clamp(0.0, PATTERN_DIRECTIONS - 1.0);
        (step + 0.5) / PATTERN_DIRECTIONS * std::f32::consts::PI
    }

    /// The uv of a ground layer with this cover. `direction` (from `direction`) turns its pattern
    /// (crop rows, mowing stripes, plots) and makes each area a little different; `value`
    /// (0..1) is the cover's own, varying over the layer: on sand, how far the water is (see
    /// `planting::SHORE_REACH`).
    pub fn uv(self, direction: f32, value: f32) -> [f32; 2] {
        [direction, GROUND_COVER_UV_START - self as i32 as f32 - GROUND_COVER_VALUE_MARGIN - GROUND_COVER_VALUE_SPAN * value.clamp(0.0, 1.0)]
    }
}

/// Light direction used for baked shading. The scene shader divides this back out and relights
/// faces by the time of day (keep in sync with `BAKED_LIGHT` in `scene.frag`).
pub const BAKED_LIGHT_DIRECTION: Vec3 = Vec3::new(-0.78, 0.52, -0.34);
/// Brightness of a face turned away from the baked light (keep in sync with `scene.frag`).
pub const BAKED_AMBIENT: f32 = 0.52;
/// Extra brightness of a face turned fully towards the baked light (keep in sync with `scene.frag`).
pub const BAKED_DIFFUSE: f32 = 0.55;

/// Facade styles: the facade uv.x is `style * FACADE_STYLE_STRIDE + distance along the facade`.
/// Adding `FACADE_SHOP_STYLES` to the style marks a street-facing facade with shop-front neon.
pub const FACADE_STYLE_STRIDE: f32 = 4000.0;
pub const FACADE_SHOP_STYLES: f32 = 10.0;
/// From this far along a style's stretch of uv.x on, its walls have no windows (keep in sync with
/// `scene.frag`).
const FACADE_BLIND_START: f32 = 2000.0;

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
    /// Width of a window cell (must match the shader).
    pub fn window_cell_width(self) -> f32 {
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

    /// The uv.x offset that selects this style (with shop-front neon if `shop`).
    pub fn uv_offset(self, shop: bool) -> f32 {
        (self as i32 as f32 + if shop { FACADE_SHOP_STYLES } else { 0.0 }) * FACADE_STYLE_STRIDE
    }

    /// The uv.x offset that selects this style's wall without its windows.
    pub fn blind_uv_offset(self) -> f32 {
        self.uv_offset(false) + FACADE_BLIND_START
    }
}

// Material codes, stored in the vertex colour alpha.
/// plain, lit by the baked light and graded
pub const MATERIAL_PLAIN: u8 = 0;
/// as plain, but multiplied by the per-draw tint (car paint)
pub const MATERIAL_TINT: u8 = 255;
/// self-lit neon: not graded, barely fogged
pub const MATERIAL_GLOW: u8 = 128;
/// wet asphalt: reflects the sky at grazing angles
pub const MATERIAL_WET: u8 = 64;
/// water: rippled sky reflection
pub const MATERIAL_WATER: u8 = 32;
/// additive light (drawn in the glow pass only)
pub const MATERIAL_ADDITIVE: u8 = 96;
/// additive light multiplied by the per-draw tint
pub const MATERIAL_ADDITIVE_TINT: u8 = 192;
/// a pool of additive light that a light (see `render::lights`) throws: near the camera, where
/// the light itself lights the scene, it fades out
pub const MATERIAL_POOL: u8 = 112;
/// as `MATERIAL_POOL`, multiplied by the per-draw tint
pub const MATERIAL_POOL_TINT: u8 = 176;
/// tree crowns: plain, but coloured by the season (uv.x: the crown's kind and seed, see `leaf_uv`)
pub const MATERIAL_LEAF: u8 = 160;
/// indoors: lit by its own lamps, not by the sun, the time of day or the weather, in a pastel haze
pub const MATERIAL_INDOOR: u8 = 224;
/// additive light indoors: on day and night
pub const MATERIAL_ADDITIVE_INDOOR: u8 = 208;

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
    /// reeds and tall grass: green in summer, straw in autumn and winter, like the meadows
    Grass = 4,
}

/// Largest fraction a seed may have in `leaf_uv`, so that it stays below the next kind.
const MAX_SEED_FRACTION: f32 = 0.999;

/// uv of a tree crown's vertices: its kind and a random number of its own (0..1), which spreads
/// out when each tree turns and drops its leaves and picks its autumn colour.
pub fn leaf_uv(kind: Crown, seed: f32) -> [f32; 2] {
    [kind as i32 as f32 + seed.rem_euclid(1.0).min(MAX_SEED_FRACTION), -1.0]
}

/// A colour with the face shading of the baked light for a face with this normal.
pub fn shade(color: [u8; 3], normal: Vec3) -> [u8; 3] {
    let unit_normal = normal.normalize_or_zero();
    let diffuse = unit_normal.dot(BAKED_LIGHT_DIRECTION.normalize()).max(0.0);
    let brightness = BAKED_AMBIENT + BAKED_DIFFUSE * diffuse;
    color.map(|channel| (channel as f32 * brightness).min(255.0) as u8)
}

/// A point of the ground plane lifted to height `y`.
pub fn to_3d(point: Vec2, y: f32) -> Vec3 {
    Vec3::new(point.x, y, point.y)
}

/// How vertices added to a mesh are put on the terrain (heights given relative to the ground).
#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub enum Placement {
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
const STAND_BLEND_HEIGHT: f32 = 4.0;
/// How far the foot of a standing object stretches to meet the ground at most.
const STAND_MAX_STRETCH: f32 = 0.8 * STAND_BLEND_HEIGHT;

impl Placement {
    pub fn apply(self, point: Vec3) -> Vec3 {
        let y = match self {
            Placement::Local => return point,
            Placement::Drape => point.y + terrain::height(Vec2::new(point.x, point.z)),
            Placement::Stand(base) => {
                let ground = terrain::height(Vec2::new(point.x, point.z));
                let follow_ground = (1.0 - point.y / STAND_BLEND_HEIGHT).clamp(0.0, 1.0);
                point.y + base + (ground - base).clamp(-STAND_MAX_STRETCH, STAND_MAX_STRETCH) * follow_ground
            }
            Placement::Lift(base) => point.y + base,
        };
        Vec3::new(point.x, y, point.z)
    }
}

/// Corners of a light's fan (see `MeshBuilder::glow_fan`).
const GLOW_FAN_SEGMENTS: u32 = 12;
/// Offset of the facade pattern on the sides of a frustum (where its window columns start).
const FRUSTUM_FACADE_SHIFT: f32 = 13.2;
/// A frustum whose top radius is below this comes to a point.
const POINTED_RADIUS: f32 = 1e-4;
/// Beams steeper than this (the y of their unit direction) are squared up to the x axis.
const STEEP_BEAM: f32 = 0.9;

pub struct MeshBuilder {
    pub vertices: Vec<MeshVertex>,
    pub indices: Vec<u32>,
    pub min: Vec3,
    pub max: Vec3,
    /// placement of vertices added from now on
    pub placement: Placement,
    /// the lights that come with the mesh (lamps whose glow it draws), placed like its vertices
    pub lights: Vec<Light>,
}

impl Default for MeshBuilder {
    /// An empty mesh with an empty (inverted) bounding box, so the first vertex sets it.
    fn default() -> Self {
        Self::new()
    }
}

impl MeshBuilder {
    pub fn new() -> Self {
        MeshBuilder {
            vertices: Vec::new(),
            indices: Vec::new(),
            min: Vec3::splat(f32::MAX),
            max: Vec3::splat(f32::MIN),
            placement: Placement::Local,
            lights: Vec::new(),
        }
    }

    pub fn with_capacity(vertices: usize, indices: usize) -> Self {
        MeshBuilder { vertices: Vec::with_capacity(vertices), indices: Vec::with_capacity(indices), ..Self::new() }
    }

    /// Empties the mesh, keeping its buffers and its placement.
    pub fn clear(&mut self) {
        self.vertices.clear();
        self.indices.clear();
        self.min = Vec3::splat(f32::MAX);
        self.max = Vec3::splat(f32::MIN);
        self.lights.clear();
    }

    /// Adds a light that lights the scene near the camera, its position placed like a vertex
    /// (see `render::lights`).
    pub fn light(&mut self, light: Light) {
        self.lights.push(Light { position: self.placement.apply(light.position), ..light });
    }

    /// The index the next vertex added will get.
    pub fn next_index(&self) -> u32 {
        self.vertices.len() as u32
    }

    pub fn vertex(&mut self, position: Vec3, color: [u8; 3], tinted: bool, uv: [f32; 2]) -> u32 {
        self.vertex_with_material(position, color, if tinted { MATERIAL_TINT } else { MATERIAL_PLAIN }, uv)
    }

    /// `material` is one of the `MATERIAL_*` codes; it is stored in the colour's alpha.
    pub fn vertex_with_material(&mut self, position: Vec3, color: [u8; 3], material: u8, uv: [f32; 2]) -> u32 {
        let position = self.placement.apply(position);
        self.min = self.min.min(position);
        self.max = self.max.max(position);
        self.vertices.push(MeshVertex { position: position.to_array(), color: [color[0], color[1], color[2], material], uv });
        (self.vertices.len() - 1) as u32
    }

    /// An untextured triangle; `material` as in `vertex_with_material`.
    pub fn triangle_with_material(&mut self, corner_a: Vec3, corner_b: Vec3, corner_c: Vec3, color: [u8; 3], material: u8) {
        let first = self.vertex_with_material(corner_a, color, material, PLAIN_UV);
        let second = self.vertex_with_material(corner_b, color, material, PLAIN_UV);
        let third = self.vertex_with_material(corner_c, color, material, PLAIN_UV);
        self.indices.extend_from_slice(&[first, second, third]);
    }

    pub fn triangle(&mut self, corner_a: Vec3, corner_b: Vec3, corner_c: Vec3, color: [u8; 3]) {
        let first = self.vertex(corner_a, color, true, PLAIN_UV);
        let second = self.vertex(corner_b, color, true, PLAIN_UV);
        let third = self.vertex(corner_c, color, true, PLAIN_UV);
        self.indices.extend_from_slice(&[first, second, third]);
    }

    /// The two triangles of a quad whose four vertices were just added, from `first` on.
    fn quad_indices(&mut self, first: u32) {
        self.indices.extend_from_slice(&[first, first + 1, first + 2, first, first + 2, first + 3]);
    }

    pub fn quad_with_corner_colors(&mut self, corners: [Vec3; 4], colors: [[u8; 3]; 4], material: u8) {
        let first = self.next_index();
        for (corner, color) in corners.into_iter().zip(colors) {
            self.vertex_with_material(corner, color, material, PLAIN_UV);
        }
        self.quad_indices(first);
    }

    /// Quad with its corners in order around its perimeter.
    pub fn quad_with_uv(&mut self, corners: [Vec3; 4], color: [u8; 3], tinted: bool, uvs: [[f32; 2]; 4]) {
        let first = self.next_index();
        for (corner, uv) in corners.into_iter().zip(uvs) {
            self.vertex(corner, color, tinted, uv);
        }
        self.quad_indices(first);
    }

    pub fn quad(&mut self, corners: [Vec3; 4], color: [u8; 3]) {
        self.quad_with_uv(corners, color, true, [PLAIN_UV; 4]);
    }

    /// Flat horizontal quad from a 2D quad at height `y`.
    pub fn flat_quad(&mut self, corner_a: Vec2, corner_b: Vec2, corner_c: Vec2, corner_d: Vec2, y: f32, color: [u8; 3]) {
        self.quad([to_3d(corner_a, y), to_3d(corner_b, y), to_3d(corner_c, y), to_3d(corner_d, y)], color);
    }

    /// Radial light: a fan from a bright centre to a dark rim (for the additive pass).
    /// `axis_x` and `axis_y` are the semi-axes of the ellipse.
    pub fn glow_fan(&mut self, centre: Vec3, axis_x: Vec3, axis_y: Vec3, color: [u8; 3], material: u8) {
        let hub = self.vertex_with_material(centre, color, material, PLAIN_UV);
        for segment in 0..GLOW_FAN_SEGMENTS {
            let angle = segment as f32 / GLOW_FAN_SEGMENTS as f32 * TAU;
            self.vertex_with_material(centre + axis_x * angle.cos() + axis_y * angle.sin(), [0, 0, 0], material, PLAIN_UV);
        }
        for segment in 0..GLOW_FAN_SEGMENTS {
            self.indices.extend_from_slice(&[hub, hub + 1 + segment, hub + 1 + (segment + 1) % GLOW_FAN_SEGMENTS]);
        }
    }

    /// Makes the vertices from `first` on self-lit in `color`.
    pub fn mark_self_lit(&mut self, first: usize, color: [u8; 3]) {
        for vertex in &mut self.vertices[first..] {
            vertex.color = [color[0], color[1], color[2], MATERIAL_GLOW];
        }
    }

    /// Moves the vertices from `first` on indoors: self-lit ones stay as they are, additive light
    /// stays on all day, everything else is lit by the indoor lamps.
    pub fn mark_indoor(&mut self, first: usize) {
        for vertex in &mut self.vertices[first..] {
            vertex.color[3] = match vertex.color[3] {
                MATERIAL_GLOW => MATERIAL_GLOW,
                MATERIAL_ADDITIVE | MATERIAL_ADDITIVE_TINT | MATERIAL_ADDITIVE_INDOOR => MATERIAL_ADDITIVE_INDOOR,
                _ => MATERIAL_INDOOR,
            };
        }
    }

    /// Makes the vertices from `first` on a tree crown of this kind (see `leaf_uv`).
    pub fn mark_leaves(&mut self, first: usize, kind: Crown, seed: f32) {
        let uv = leaf_uv(kind, seed);
        for vertex in &mut self.vertices[first..] {
            vertex.color[3] = MATERIAL_LEAF;
            vertex.uv = uv;
        }
    }

    /// Appends another mesh as it is (already placed).
    pub fn extend(&mut self, other: &MeshBuilder) {
        let first = self.next_index();
        self.vertices.extend_from_slice(&other.vertices);
        self.indices.extend(other.indices.iter().map(|index| index + first));
        self.min = self.min.min(other.min);
        self.max = self.max.max(other.max);
        self.lights.extend_from_slice(&other.lights);
    }

    /// Appends another mesh (placed by this mesh's `placement`).
    pub fn append(&mut self, other: &MeshBuilder) {
        for light in &other.lights {
            self.light(*light);
        }
        if other.indices.is_empty() {
            return;
        }
        let first = self.next_index();
        if self.placement == Placement::Local {
            self.vertices.extend_from_slice(&other.vertices);
            self.min = self.min.min(other.min);
            self.max = self.max.max(other.max);
        } else {
            for vertex in &other.vertices {
                let position = self.placement.apply(Vec3::from(vertex.position));
                self.min = self.min.min(position);
                self.max = self.max.max(position);
                self.vertices.push(MeshVertex { position: position.to_array(), ..*vertex });
            }
        }
        self.indices.extend(other.indices.iter().map(|index| index + first));
    }

    /// Regular `sides`-sided frustum around a vertical axis (a prism if the radii are equal, a
    /// pyramid if the top radius is 0), lit per face. `rotation` turns the polygon. `facade` =
    /// Some(style offset) puts the facade pattern on the sides (window rows of 3 per metre-floor),
    /// None leaves them plain.
    pub fn frustum(&mut self, centre: Vec2, bottom_radius: f32, top_radius: f32, bottom_y: f32, top_y: f32, sides: usize, rotation: f32, color: [u8; 3], facade: Option<f32>) {
        let corner = |index: usize, radius: f32, y: f32| {
            let angle = rotation + index as f32 / sides as f32 * TAU;
            Vec3::new(centre.x + angle.cos() * radius, y, centre.y + angle.sin() * radius)
        };
        let side_width = 2.0 * bottom_radius * (PI / sides as f32).sin();
        for side in 0..sides {
            let (bottom_start, bottom_end) = (corner(side, bottom_radius, bottom_y), corner(side + 1, bottom_radius, bottom_y));
            let (top_end, top_start) = (corner(side + 1, top_radius, top_y), corner(side, top_radius, top_y));
            let normal = (bottom_end - bottom_start).cross(top_start - bottom_start).normalize_or_zero();
            let outwards = Vec3::new(bottom_start.x - centre.x, 0.0, bottom_start.z - centre.y);
            let normal = if normal.dot(outwards) < 0.0 { -normal } else { normal };
            let side_color = shade(color, normal);
            match facade {
                Some(style_offset) => {
                    let u_start = style_offset + FRUSTUM_FACADE_SHIFT + side as f32 * side_width;
                    let height = (top_y - bottom_y).max(0.0);
                    let uvs = [[u_start, 0.0], [u_start + side_width, 0.0], [u_start + side_width, height], [u_start, height]];
                    self.quad_with_uv([bottom_start, bottom_end, top_end, top_start], side_color, true, uvs);
                }
                None if top_radius <= POINTED_RADIUS => {
                    let first = self.vertex(bottom_start, side_color, true, PLAIN_UV);
                    let second = self.vertex(bottom_end, side_color, true, PLAIN_UV);
                    let apex = self.vertex(top_start, side_color, true, PLAIN_UV);
                    self.indices.extend_from_slice(&[first, second, apex]);
                }
                None => self.quad([bottom_start, bottom_end, top_end, top_start], side_color),
            }
        }
    }

    /// Prism between two horizontal rings, each a regular `sides`-gon squashed onto an ellipse
    /// with these x and z radii, with both ends capped and lit per face (the limbs of a person).
    /// A face, not a corner, looks along +x. The rings may be offset from each other, so the
    /// prism can lean; a radius of 0 at one end makes a pyramid.
    pub fn tapered_prism(&mut self, bottom: Vec3, bottom_radii: Vec2, top: Vec3, top_radii: Vec2, sides: usize, color: [u8; 3], tinted: bool) {
        self.posed_prism(Mat4::IDENTITY, bottom, bottom_radii, top, top_radii, sides, color, tinted);
    }

    /// As `tapered_prism`, moved and turned by `pose` before its faces are lit.
    pub fn posed_prism(&mut self, pose: Mat4, bottom: Vec3, bottom_radii: Vec2, top: Vec3, top_radii: Vec2, sides: usize, color: [u8; 3], tinted: bool) {
        let ring = |centre: Vec3, radii: Vec2| -> Vec<Vec3> {
            (0..sides)
                .map(|corner| {
                    let angle = (corner as f32 + 0.5) / sides as f32 * TAU;
                    centre + Vec3::new(angle.cos() * radii.x, 0.0, angle.sin() * radii.y)
                })
                .collect()
        };
        let (bottom_ring, top_ring) = (ring(bottom, bottom_radii), ring(top, top_radii));
        let axis_middle = (bottom + top) * 0.5;
        for side in 0..sides {
            let next = (side + 1) % sides;
            let corners = [bottom_ring[side], bottom_ring[next], top_ring[next], top_ring[side]];
            // (a pyramid's side has two corners at its apex: take the normal from the base edge)
            let normal = (corners[1] - corners[0]).cross(corners[3] - corners[0]).try_normalize().or_else(|| (corners[1] - corners[0]).cross(corners[2] - corners[0]).try_normalize()).unwrap_or(Vec3::ZERO);
            let middle = (corners[0] + corners[1] + corners[2] + corners[3]) * 0.25;
            let outwards = Vec3::new(middle.x - axis_middle.x, 0.0, middle.z - axis_middle.z);
            let normal = if normal.dot(outwards) < 0.0 { -normal } else { normal };
            let corners = corners.map(|corner| pose.transform_point3(corner));
            self.quad_with_uv(corners, shade(color, pose.transform_vector3(normal)), tinted, [PLAIN_UV; 4]);
        }
        for (centre, cap, normal) in [(bottom, &bottom_ring, -Vec3::Y), (top, &top_ring, Vec3::Y)] {
            let cap_color = shade(color, pose.transform_vector3(normal));
            let hub = self.vertex(pose.transform_point3(centre), cap_color, tinted, PLAIN_UV);
            let first = self.next_index();
            for corner in cap.iter() {
                self.vertex(pose.transform_point3(*corner), cap_color, tinted, PLAIN_UV);
            }
            for side in 0..sides as u32 {
                self.indices.extend_from_slice(&[hub, first + side, first + (side + 1) % sides as u32]);
            }
        }
    }

    /// Thin square beam between two points (lattice members, posts, braces).
    pub fn beam(&mut self, start: Vec3, end: Vec3, half_width: f32, color: [u8; 3]) {
        let direction = (end - start).normalize_or_zero();
        if direction == Vec3::ZERO {
            return;
        }
        let up = if direction.y.abs() > STEEP_BEAM { Vec3::X } else { Vec3::Y };
        let side = direction.cross(up).normalize() * half_width;
        let other_side = direction.cross(side).normalize() * half_width;
        let corners = [side + other_side, side - other_side, -side - other_side, -side + other_side];
        for index in 0..4 {
            let (corner, next) = (corners[index], corners[(index + 1) % 4]);
            let normal = (corner + next).normalize_or_zero();
            self.quad([start + corner, start + next, end + next, end + corner], shade(color, normal));
        }
    }

    /// Axis-aligned self-lit box (no baked shading).
    pub fn glow_box(&mut self, min: Vec3, max: Vec3, color: [u8; 3]) {
        let first = self.vertices.len();
        self.cuboid(min, max, color, false);
        self.mark_self_lit(first, color);
    }

    /// Axis-aligned box in local space, with lighting baked by face normal.
    pub fn cuboid(&mut self, min: Vec3, max: Vec3, color: [u8; 3], tinted: bool) {
        let (low, high) = (min, max);
        let faces: [([Vec3; 4], Vec3); 6] = [
            ([Vec3::new(low.x, high.y, low.z), Vec3::new(high.x, high.y, low.z), Vec3::new(high.x, high.y, high.z), Vec3::new(low.x, high.y, high.z)], Vec3::Y),
            ([Vec3::new(low.x, low.y, low.z), Vec3::new(high.x, low.y, low.z), Vec3::new(high.x, low.y, high.z), Vec3::new(low.x, low.y, high.z)], -Vec3::Y),
            ([Vec3::new(high.x, low.y, low.z), Vec3::new(high.x, high.y, low.z), Vec3::new(high.x, high.y, high.z), Vec3::new(high.x, low.y, high.z)], Vec3::X),
            ([Vec3::new(low.x, low.y, low.z), Vec3::new(low.x, high.y, low.z), Vec3::new(low.x, high.y, high.z), Vec3::new(low.x, low.y, high.z)], -Vec3::X),
            ([Vec3::new(low.x, low.y, high.z), Vec3::new(high.x, low.y, high.z), Vec3::new(high.x, high.y, high.z), Vec3::new(low.x, high.y, high.z)], Vec3::Z),
            ([Vec3::new(low.x, low.y, low.z), Vec3::new(high.x, low.y, low.z), Vec3::new(high.x, high.y, low.z), Vec3::new(low.x, high.y, low.z)], -Vec3::Z),
        ];
        for (corners, normal) in faces {
            self.quad_with_uv(corners, shade(color, normal), tinted, [PLAIN_UV; 4]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bounds_start_empty_and_grow() {
        for mut mesh in [MeshBuilder::new(), MeshBuilder::default(), MeshBuilder::with_capacity(3, 3)] {
            mesh.triangle(Vec3::new(5.0, 1.0, 5.0), Vec3::new(6.0, 1.0, 5.0), Vec3::new(5.0, 2.0, 6.0), [9, 9, 9]);
            assert_eq!((mesh.min, mesh.max), (Vec3::new(5.0, 1.0, 5.0), Vec3::new(6.0, 2.0, 6.0)));
        }
    }

    #[test]
    fn extend_offsets_the_indices() {
        let mut first = MeshBuilder::new();
        first.triangle(Vec3::ZERO, Vec3::X, Vec3::Z, [1, 1, 1]);
        let mut second = MeshBuilder::new();
        second.triangle(Vec3::Y, Vec3::X + Vec3::Y, Vec3::Z + Vec3::Y, [2, 2, 2]);
        first.extend(&second);
        assert_eq!(first.indices, vec![0, 1, 2, 3, 4, 5]);
        assert_eq!((first.min, first.max), (Vec3::ZERO, Vec3::ONE));
    }

    #[test]
    fn tapered_prism_is_capped_and_faces_forward() {
        const SIDES: usize = 8;
        let mut mesh = MeshBuilder::new();
        mesh.tapered_prism(Vec3::ZERO, Vec2::new(0.2, 0.1), Vec3::new(0.0, 1.0, 0.0), Vec2::new(0.1, 0.05), SIDES, [200, 200, 200], true);
        // a quad per side and a fan per end
        assert_eq!(mesh.vertices.len(), SIDES * 4 + 2 * (SIDES + 1));
        assert_eq!(mesh.indices.len(), SIDES * 6 + 2 * SIDES * 3);
        assert!(mesh.vertices.iter().all(|vertex| vertex.color[3] == MATERIAL_TINT));
        // a face, not a corner, looks along +x; the rings are squashed in z
        let front = 0.2 * (PI / SIDES as f32).cos();
        assert!((mesh.max.x - front).abs() < 1e-5 && (mesh.min.x + front).abs() < 1e-5, "{} {}", mesh.min, mesh.max);
        assert!(mesh.max.z < 0.1 + 1e-5 && mesh.max.y == 1.0 && mesh.min.y == 0.0);
        // a lit side facing the baked light is brighter than one facing away
        let brightness = |vertex: &MeshVertex| vertex.color[0];
        assert!(mesh.vertices.iter().map(brightness).max() > mesh.vertices.iter().map(brightness).min());
    }
}
