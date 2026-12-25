//! What the shader draws on a face, told by the uv of its vertices: the covers of the ground, the
//! surfaces of roofs and trunks, the facades of buildings and the leaves of tree crowns.

use std::f32::consts::PI;

/// uv of geometry without a facade pattern.
pub const PLAIN_UV: [f32; 2] = [0.0, -1.0];

/// What covers a ground layer: the shader draws a pattern of its own on each (see `nature.glsl` and
/// `paving.glsl`, keep the codes in sync with `COVER_*` there).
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
    /// cracked and patched, with the stones of its aggregate
    Asphalt = 10,
    /// hexagonal concrete slabs (trylinka)
    Slabs = 11,
    /// small granite stones in courses
    Setts = 12,
    /// large concrete road plates
    ConcretePlates = 13,
    Gravel = 14,
    /// trodden, with grass coming through
    Earth = 15,
    /// granite kerbstones
    Kerb = 16,
    /// the grass between houses, worn down to the earth in places
    Yard = 17,
    /// a cast iron manhole cover
    Manhole = 18,
    /// paint on asphalt, worn
    RoadPaint = 19,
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
        (step + 0.5) / PATTERN_DIRECTIONS * PI
    }

    /// The uv of a ground layer with this cover. `direction` (from `direction`) turns its pattern
    /// (crop rows, mowing stripes, plots) and makes each area a little different; `value`
    /// (0..1) is the cover's own, varying over the layer: on sand, how far the water is (see
    /// `planting::SHORE_REACH`).
    pub fn uv(self, direction: f32, value: f32) -> [f32; 2] {
        [direction, GROUND_COVER_UV_START - self as i32 as f32 - GROUND_COVER_VALUE_MARGIN - GROUND_COVER_VALUE_SPAN * value.clamp(0.0, 1.0)]
    }
}

/// What a roof or a trunk is made of: the shader draws a pattern on it (see `surface_color` in
/// `facades.glsl`, keep the codes in sync with `SURFACE_*` there).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Surface {
    /// roof tiles in courses
    Tiles = 1,
    /// roofing felt in strips
    Felt = 2,
    /// sheet metal with standing seams
    SheetMetal = 3,
    /// of a tree (white: a birch's)
    Bark = 4,
}

/// Surfaces are coded in uv.y, a stretch this long each (m), its middle being the origin (keep in
/// sync with `facades.glsl`). Facades are far lower than the first.
const SURFACE_V_STRIDE: f32 = 1000.0;

impl Surface {
    /// What a pitched roof of this colour is made of: green copper sheets, or else tiles.
    pub fn of_roof(color: [u8; 3]) -> Surface {
        if color[1] > color[0].max(color[2]) { Surface::SheetMetal } else { Surface::Tiles }
    }

    /// The uv of a point `along` and `up` the surface (m; within half a stride of its origin).
    pub fn uv(self, along: f32, up: f32) -> [f32; 2] {
        [along, (self as i32 as f32 + 0.5) * SURFACE_V_STRIDE + up]
    }
}

/// Facade styles: the facade uv.x is `style * FACADE_STYLE_STRIDE + distance along the facade`.
/// Adding `FACADE_SHOP_STYLES` to the style marks a street-facing facade with shop-front neon.
pub const FACADE_STYLE_STRIDE: f32 = 1024.0;
pub const FACADE_SHOP_STYLES: f32 = 10.0;
/// From this far along a style's stretch of uv.x on, its walls have no windows (keep in sync with
/// `facades.glsl`). No wall may be longer.
const FACADE_BLIND_START: f32 = 512.0;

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
