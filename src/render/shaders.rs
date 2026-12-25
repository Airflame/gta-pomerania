//! The GLSL sources of the shaders (in `shaders/`) and how their fragment shaders are put together.

/// The time-of-day uniforms and the sky colour, shared by the scene and the sky.
const SKY_COMMON: &str = include_str!("shaders/sky_common.glsl");
/// Noise, the colour grade, rain ripples and lake ice, shared by the scene and the water.
const SURFACE_COMMON: &str = include_str!("shaders/surface_common.glsl");
/// Noise, stripes and dots that the scene's surfaces are made of.
const PATTERNS: &str = include_str!("shaders/patterns.glsl");
/// Man-made ground: asphalt, slabs, setts, gravel and so on (the scene's).
const PAVING: &str = include_str!("shaders/paving.glsl");
/// Which pattern each ground layer gets (the scene's).
const GROUND: &str = include_str!("shaders/ground.glsl");
/// Walls with their windows, and roofs (the scene's).
const FACADES: &str = include_str!("shaders/facades.glsl");
/// Tree crowns and the ground covers in the colours of the season (the scene's).
const NATURE: &str = include_str!("shaders/nature.glsl");
/// Looking up the shadow maps (the scene's and the water's).
const SHADOWS: &str = include_str!("shaders/shadows.glsl");
/// The lamps and the headlights near the camera (the scene's and the water's).
const LIGHTS: &str = include_str!("shaders/lights.glsl");
/// The sea's waves, shared by the water's vertex and fragment shaders.
const WAVES: &str = include_str!("shaders/waves.glsl");
pub const SCENE_VERTEX: &str = include_str!("shaders/scene.vert");
const SCENE_FRAGMENT: &str = include_str!("shaders/scene.frag");
const WATER_VERTEX: &str = include_str!("shaders/water.vert");
const WATER_FRAGMENT: &str = include_str!("shaders/water.frag");
/// The 2D map's vertex shader (with the scene's fragment shader): it widens the map's lines.
pub const MAP_VERTEX: &str = include_str!("shaders/map.vert");
pub const SKY_VERTEX: &str = include_str!("shaders/sky.vert");
const SKY_FRAGMENT: &str = include_str!("shaders/sky.frag");
pub const PRECIPITATION_VERTEX: &str = include_str!("shaders/precipitation.vert");
pub const PRECIPITATION_FRAGMENT: &str = include_str!("shaders/precipitation.frag");
pub const SHADOW_VERTEX: &str = include_str!("shaders/shadow.vert");
pub const SHADOW_FRAGMENT: &str = include_str!("shaders/shadow.frag");
/// Macroquad's own shader for sprites and text: the texture times the vertex colour.
pub const SPRITE_VERTEX: &str = include_str!("shaders/sprite.vert");
pub const SPRITE_FRAGMENT: &str = include_str!("shaders/sprite.frag");
/// The map of the Żabka stores (with `SPRITE_VERTEX`): the map of the region as a hologram.
pub const HOLOGRAM_FRAGMENT: &str = include_str!("shaders/hologram.frag");

/// Turns on screen-space derivatives (`dFdx`, `fwidth`) and the code that needs them.
const DERIVATIVES_HEADER: &str = "#extension GL_OES_standard_derivatives : enable\n#define HAS_DERIVATIVES 1\n";

/// A fragment shader: the header, the shared sky code, then `body`. With `derivatives` the code
/// under `HAS_DERIVATIVES` is compiled in (it needs GL_OES_standard_derivatives).
fn fragment(body: &str, derivatives: bool) -> String {
    let derivatives_header = if derivatives { DERIVATIVES_HEADER } else { "" };
    format!("#version 100\n{derivatives_header}precision highp float;\n{SKY_COMMON}\n{body}")
}

/// The scene's fragment shader. Derivatives give it time-of-day face shading; without them it
/// keeps the baked light.
pub fn scene_fragment(derivatives: bool) -> String {
    fragment(&format!("{SURFACE_COMMON}\n{PATTERNS}\n{NATURE}\n{PAVING}\n{GROUND}\n{FACADES}\n{SHADOWS}\n{LIGHTS}\n{SCENE_FRAGMENT}"), derivatives)
}

/// The water's vertex shader.
pub fn water_vertex() -> String {
    format!("#version 100\n{WAVES}\n{WATER_VERTEX}")
}

/// The water's fragment shader. Derivatives tell it how much of the surface a pixel covers;
/// without them it is guessed from the distance and the angle.
pub fn water_fragment(derivatives: bool) -> String {
    fragment(&format!("{SURFACE_COMMON}\n{WAVES}\n{SHADOWS}\n{LIGHTS}\n{WATER_FRAGMENT}"), derivatives)
}

/// The sky's fragment shader. Derivatives keep the stars a constant size on screen; without them a
/// fixed size is assumed.
pub fn sky_fragment(derivatives: bool) -> String {
    fragment(SKY_FRAGMENT, derivatives)
}
