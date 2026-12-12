//! The GLSL sources of the shaders (in `shaders/`) and how their fragment shaders are put together.

/// The time-of-day uniforms and the sky colour, shared by the scene and the sky.
const SKY_COMMON: &str = include_str!("shaders/sky_common.glsl");
pub const SCENE_VERTEX: &str = include_str!("shaders/scene.vert");
const SCENE_FRAGMENT: &str = include_str!("shaders/scene.frag");
pub const SKY_VERTEX: &str = include_str!("shaders/sky.vert");
const SKY_FRAGMENT: &str = include_str!("shaders/sky.frag");
pub const PRECIPITATION_VERTEX: &str = include_str!("shaders/precipitation.vert");
pub const PRECIPITATION_FRAGMENT: &str = include_str!("shaders/precipitation.frag");
/// Macroquad's own shader for sprites and text: the texture times the vertex colour.
pub const SPRITE_VERTEX: &str = include_str!("shaders/sprite.vert");
pub const SPRITE_FRAGMENT: &str = include_str!("shaders/sprite.frag");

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
    fragment(SCENE_FRAGMENT, derivatives)
}

/// The sky's fragment shader. Derivatives keep the stars a constant size on screen; without them a
/// fixed size is assumed.
pub fn sky_fragment(derivatives: bool) -> String {
    fragment(SKY_FRAGMENT, derivatives)
}
