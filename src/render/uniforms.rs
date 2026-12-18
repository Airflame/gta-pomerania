//! The uniforms of the shaders: the time-of-day `Environment` shared by the sky and the scene, and
//! the block each pipeline gets per draw. The fields of each block are in the order of its layout.

use super::lights::SceneLights;
use super::shadows::{scene_light_uniforms, scene_shadow_uniforms, SceneShadows};
use crate::water::waves::WAVE_COUNT;
use macroquad::miniquad::{UniformBlockLayout, UniformDesc, UniformType};
use macroquad::prelude::Mat4;

/// Time-of-day environment shared by the sky and the scene shaders (see `daynight`, `weather` and
/// `season`). The field order must match `ENVIRONMENT_UNIFORMS` (declared in `sky_common.glsl`).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Environment {
    pub sky_horizon: [f32; 4],
    pub sky_low: [f32; 4],
    pub sky_middle: [f32; 4],
    pub sky_zenith: [f32; 4],
    /// rgb: horizon glow around the sun, w: strength of the sun's halo
    pub sun_glow: [f32; 4],
    /// rgb: grade tint of dark surfaces, w: saturation
    pub grade_shadows: [f32; 4],
    /// rgb: grade tint of bright surfaces
    pub grade_highlights: [f32; 4],
    /// x: city lights (lamps, windows), y: stars, z: daylight, w: moon visibility
    pub light_levels: [f32; 4],
    /// xyz: moon direction, w: night
    pub moon: [f32; 4],
    /// xyz: key light for face shading (sun by day, moon by night), w: its strength
    pub key_light: [f32; 4],
    /// x: cloud cover, y: how wet the ground is, z: snow lying, w: fog (see `weather`)
    pub weather: [f32; 4],
    /// x: rain (ripples on water), y: lightning flash, z: lake ice
    pub storm: [f32; 4],
    /// tree crowns: x: autumn colours, y: leaves fallen, z: blossom, w: fresh spring green (see `season`)
    pub foliage: [f32; 4],
    /// grass: the hue (luminance about 1) it turns towards, and how far (w)
    pub grass: [f32; 4],
    /// farmland: the colour it turns to, and how far (w)
    pub farmland: [f32; 4],
    /// fields of rapeseed: the colour they turn to, and how far (w)
    pub rapeseed: [f32; 4],
    /// fields of maize: the colour they turn to, and how far (w)
    pub maize: [f32; 4],
    /// x: wildflowers in the meadows, y: heather in bloom (shares of their peak, see `season`)
    pub wildflowers: [f32; 4],
    /// x: how strongly the key light casts shadows (0..1, see `daynight`)
    pub shadows: [f32; 4],
}

// Components of the `Environment` vectors that hold several values.
/// `light_levels`: city lights (lamps, windows)
pub const CITY_LIGHTS: usize = 0;
/// `light_levels`: stars
pub const STARS: usize = 1;
/// `light_levels`: daylight
pub const DAYLIGHT: usize = 2;
/// `light_levels`: moon visibility
pub const MOON_VISIBILITY: usize = 3;
/// `sun_glow`: strength of the sun's halo
pub const SUN_HALO: usize = 3;
/// `grade_shadows`: saturation
pub const SATURATION: usize = 3;
/// `moon`: how much it is night
pub const NIGHT: usize = 3;
/// `key_light`: its strength
pub const KEY_LIGHT_STRENGTH: usize = 3;

const ENVIRONMENT_UNIFORMS: [&str; 19] = [
    "sky_horizon",
    "sky_low",
    "sky_middle",
    "sky_zenith",
    "sun_glow",
    "grade_shadows",
    "grade_highlights",
    "light_levels",
    "moon",
    "key_light",
    "weather",
    "storm",
    "foliage",
    "grass",
    "farmland",
    "rapeseed",
    "maize",
    "wildflowers",
    "shadows",
];

/// What the scene shader gets per draw (`scene.vert`, `scene.frag`).
#[repr(C)]
pub(super) struct SceneUniforms {
    /// camera-relative positions to clip space
    pub mvp: Mat4,
    pub model: Mat4,
    /// xyz: camera position, w: where the fog ends
    pub camera: [f32; 4],
    /// rgb: fog colour, w: where the fog starts
    pub fog: [f32; 4],
    pub tint: [f32; 4],
    /// xyz: direction towards the sun, w: seconds (for animations)
    pub sun: [f32; 4],
    /// x: ground height under the camera, z: 1 for vehicles (see `SurfaceKind`)
    pub surface: [f32; 4],
    /// xyz: the point that `mvp` takes as the origin (the camera, see `Renderer::set_camera`)
    pub origin: [f32; 4],
    pub shadows: SceneShadows,
    pub lights: SceneLights,
    pub environment: Environment,
}

/// What the sky shader gets (`sky.vert`, `sky.frag`).
#[repr(C)]
pub(super) struct SkyUniforms {
    pub inverse_view_projection: Mat4,
    /// xyz: camera position, w: where the fog ends
    pub camera: [f32; 4],
    /// xyz: direction towards the sun, w: seconds (for animations)
    pub sun: [f32; 4],
    /// x: ground height under the camera
    pub camera_ground: [f32; 4],
    /// xy: drift of the cloud layer, z: how dark the clouds are underneath
    pub clouds: [f32; 4],
    /// x: azimuth of the lightning bolt, y: its random seed, z: the bolt, w: the flash
    pub lightning: [f32; 4],
    pub environment: Environment,
}

/// What the water shader gets per draw (`water.vert`, `water.frag`, `waves.glsl`).
#[repr(C)]
pub(super) struct WaterUniforms {
    /// camera-relative positions to clip space
    pub mvp: Mat4,
    pub model: Mat4,
    /// xyz: camera position, w: where the fog ends
    pub camera: [f32; 4],
    /// rgb: fog colour, w: where the fog starts
    pub fog: [f32; 4],
    /// xyz: direction towards the sun, w: seconds (for animations)
    pub sun: [f32; 4],
    /// xyz: the point that `mvp` takes as the origin (the camera)
    pub origin: [f32; 4],
    /// x: ground height under the camera
    pub camera_ground: [f32; 4],
    /// x: what is drawn (`WaterKind`), y: the depth the water map's full red stands for (m),
    /// z: the sea mesh's vertex spacing per metre from the camera, w: how far below the still
    /// surface the bed is drawn where the map has it at the surface (m)
    pub water_kind: [f32; 4],
    /// the water map's texture coordinates are (plan - xy) * zw
    pub water_map_transform: [f32; 4],
    /// x: seconds, y: the waves' amplitude (m), z: 1 / the depth they break under (m), w: the
    /// swash as a depth (m)
    pub sea_state: [f32; 4],
    /// the waves (see `Waves::uniforms`)
    pub waves: [[f32; 4]; WAVE_COUNT * 2],
    pub shadows: SceneShadows,
    pub lights: SceneLights,
    pub environment: Environment,
}

/// What the precipitation shader gets (`precipitation.vert`, `precipitation.frag`).
#[repr(C)]
pub(super) struct PrecipitationUniforms {
    pub mvp: Mat4,
    /// xyz: size of the box, w: 1 for snow
    pub particle_box: [f32; 4],
    /// xyz: where the particles are in the box (fractions of it), w: seconds
    pub particle_shift: [f32; 4],
    /// xyz: how far a drop moves relative to the camera while the frame is exposed
    pub streak: [f32; 4],
    /// rgb and opacity
    pub color: [f32; 4],
}

/// A layout of a matrix and vectors (in that order) with the given names.
fn layout(matrices: &[&str], vectors: &[&str]) -> UniformBlockLayout {
    let matrices = matrices.iter().map(|name| UniformDesc::new(name, UniformType::Mat4));
    let vectors = vectors.iter().map(|name| UniformDesc::new(name, UniformType::Float4));
    UniformBlockLayout { uniforms: matrices.chain(vectors).collect() }
}

pub(super) fn scene_layout() -> UniformBlockLayout {
    let vectors = ["camera", "fog", "tint", "sun", "surface", "origin"];
    let mut layout = layout(&["mvp", "model"], &vectors);
    layout.uniforms.extend(scene_shadow_uniforms());
    layout.uniforms.extend(scene_light_uniforms());
    layout.uniforms.extend(ENVIRONMENT_UNIFORMS.iter().map(|name| UniformDesc::new(name, UniformType::Float4)));
    layout
}

pub(super) fn sky_layout() -> UniformBlockLayout {
    let vectors = ["camera", "sun", "camera_ground", "clouds", "lightning"];
    layout(&["inverse_view_projection"], &[&vectors[..], &ENVIRONMENT_UNIFORMS].concat())
}

pub(super) fn water_layout() -> UniformBlockLayout {
    let vectors = ["camera", "fog", "sun", "origin", "camera_ground", "water_kind", "water_map_transform", "sea_state"];
    let mut layout = layout(&["mvp", "model"], &vectors);
    layout.uniforms.push(UniformDesc::new("waves", UniformType::Float4).array(WAVE_COUNT * 2));
    layout.uniforms.extend(scene_shadow_uniforms());
    layout.uniforms.extend(scene_light_uniforms());
    layout.uniforms.extend(ENVIRONMENT_UNIFORMS.iter().map(|name| UniformDesc::new(name, UniformType::Float4)));
    layout
}

pub(super) fn precipitation_layout() -> UniformBlockLayout {
    layout(&["mvp"], &["particle_box", "particle_shift", "streak", "color"])
}
