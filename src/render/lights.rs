//! Lights besides the sun and the moon: street lamps, floodlights, uplights, shop and mall
//! lights, neon trims and tubes, signs, LED strips, fountains, beacons, tunnel lamps, headlights,
//! tail lights, underglow, train windows and aircraft lamps. The world's lights come with the
//! meshes of their chunks (`MeshBuilder::light`). Each frame every light that reaches into the
//! view, out to the fog's end, lights the scene shader's pixels itself, in its colour, casting
//! shadows from a square of the light atlas (see `shadows`; a map is drawn again only when
//! something near the light moved or the world around it changed). Only where more than
//! `MAX_LIGHTS` are in sight do the furthest leave it to the pools of light drawn on the ground
//! (`MATERIAL_POOL`) to stand in for them: the two cross over at the distance the chosen lights
//! cover. Small lights (`Light::nearby`) have no pools and light the scene only nearer, where
//! they show.

use super::shadows::{ChangedArea, Mover};
use super::{framebuffer_size, Renderer};
use macroquad::prelude::get_internal_gl;
use macroquad::prelude::Vec3;

/// The most lights lighting the scene at once: as many as the light atlas has squares (keep in
/// sync with `MAX_LIGHTS` in `lights.glsl`).
pub const MAX_LIGHTS: usize = 7168;
/// The `reach` of a light that lights the scene at any distance it is seen from.
pub const ANY_DISTANCE: f32 = f32::INFINITY;
/// At most this many lights new to the view have their shadow maps drawn in a frame, the nearest
/// first (the others wait, unlit, for the next frames: they are far off, and come in a few frames
/// later); a light whose map is out of date keeps the old one meanwhile.
pub const MAX_LIGHT_MAPS_PER_FRAME: usize = 96;
/// The lights this near the camera are chosen whether they are in view or not, m: as the camera
/// turns, their order (and with it the size of their shadow maps) stays the same, and none comes
/// into view still waiting for its map.
pub const ALL_ROUND_DISTANCE: f32 = 420.0;
/// The lights fade out, and their pools in, over this distance before the reach of the chosen
/// lights, m.
const CROSSOVER: f32 = 25.0;
/// A small light (see `Light::nearby`) lights the scene itself up to this many times its range
/// from the camera, fading out over this share of that distance.
const NEARBY_RANGES: f32 = 7.0;
const NEARBY_FADE: f32 = 0.3;
/// The reach of the chosen lights is never less than this, m (when more lights than fit stand
/// nearer still, the furthest of them are dropped rather than the crossover drawn in so far).
const MIN_COVER: f32 = 30.0;
/// How steeply a lamp's light falls off with the distance (see `Light::falloff`).
pub const LAMP_FALLOFF: f32 = 4.0;

/// A light shining from a point, in a cone.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Light {
    /// where it shines from (world)
    pub position: Vec3,
    /// its colour times its brightness (linear: 1 lights a white face like the sun at noon,
    /// before the falloff)
    pub color: [f32; 3],
    /// how far it reaches, m (its brightness falls off with the distance as a share of this)
    pub range: f32,
    /// the middle of its cone (a unit vector)
    pub direction: Vec3,
    /// half the angle of its cone, radians (it fades out towards the edge)
    pub cone: f32,
    /// how steeply it falls off: as 1 / (1 + (falloff * distance / range)^2)
    pub falloff: f32,
    /// the vehicle it belongs to (an index into the game's vehicles), which casts no shadow
    /// from it
    pub owner: Option<usize>,
    /// it lights a location's inside (the malls): it is always on, whatever the time of day
    pub indoor: bool,
    /// it lights the scene itself only while the camera is nearer than this, m: `ANY_DISTANCE`,
    /// or less for a small light (see `nearby`), whose own glow is all that shows further off
    pub reach: f32,
}

/// A light the scene shader is given this frame.
#[derive(Clone, Copy, Debug)]
pub(super) struct ChosenLight {
    pub light: Light,
    /// how much of it shows (1 inside the crossover, falling to 0 at its end)
    pub weight: f32,
    /// the square of the light atlas with its shadow map
    pub square: usize,
}

/// What the scene shader gets of the lights with every draw (see `lights.glsl`; the lights
/// themselves it gets once a frame, see `light_data`).
#[repr(C)]
#[derive(Clone, Copy)]
pub(super) struct SceneLights {
    /// x: how many, y: 1 / the light atlas's side in texels, z, w: where the pools fade in (m)
    pub lights: [f32; 4],
    /// the screen's tiles (see `LightTiles::tiling`)
    pub light_tiling: [f32; 4],
}

impl Light {
    /// A light at `position` shining straight down in a cone of half angle `cone` (radians), its
    /// colour `color` times `brightness`, reaching `range` (m).
    pub fn downward(position: Vec3, color: [u8; 3], brightness: f32, range: f32, cone: f32) -> Light {
        let color = color.map(|channel| channel as f32 / u8::MAX as f32 * brightness);
        Light { position, color, range, direction: Vec3::NEG_Y, cone, falloff: LAMP_FALLOFF, owner: None, indoor: false, reach: ANY_DISTANCE }
    }

    /// A light at `position` shining along `direction` in a cone of half angle `cone` (radians),
    /// in the hue of `color` (its brightest channel made 1) times `brightness`, reaching `range`
    /// (m).
    pub fn aimed(position: Vec3, direction: Vec3, color: [u8; 3], brightness: f32, range: f32, cone: f32) -> Light {
        let color = hue(color).map(|channel| channel * brightness);
        Light { position, color, range, direction: direction.normalize_or(Vec3::NEG_Y), cone, falloff: LAMP_FALLOFF, owner: None, indoor: false, reach: ANY_DISTANCE }
    }

    /// A small warning light (on a mast, a crane, a boat's mast) at `position`, its glow on what
    /// stands under it, in the hue of `color`.
    pub fn beacon(position: Vec3, color: [u8; 3]) -> Light {
        Light::aimed(position, Vec3::NEG_Y, color, BEACON_BRIGHTNESS, BEACON_RANGE, BEACON_CONE).nearby()
    }

    /// The same light as a small one, with no pool of light to stand in for it further off: it
    /// lights the scene itself only near the camera (see `reach`), leaving the lights further
    /// away the room among the chosen lights.
    pub fn nearby(self) -> Light {
        Light { reach: self.range * NEARBY_RANGES, ..self }
    }

    /// The same light, lighting a location's inside (see `indoor`).
    pub fn inside(self) -> Light {
        Light { indoor: true, ..self }
    }

    /// A floodlight on the ground at height `foot`, out in front of a face, lighting a patch of it
    /// `half_width` by `half_height` (m) round `target`; `out` points from the face towards the
    /// light (horizontal). In the hue of `color` times `brightness`.
    pub fn floodlight(target: Vec3, out: Vec3, half_width: f32, half_height: f32, foot: f32, color: [u8; 3], brightness: f32) -> Light {
        let reach = half_width.max(half_height);
        let position = Vec3::new(target.x, foot + FLOODLIGHT_ABOVE_FOOT, target.z) + out.normalize_or(Vec3::X) * (reach * FLOODLIGHT_SETBACK + FLOODLIGHT_MIN_SETBACK);
        let to_target = target - position;
        let distance = to_target.length();
        let cone = (reach.atan2(distance) * FLOODLIGHT_CONE_SPREAD).min(FLOODLIGHT_MAX_CONE);
        let range = distance + reach * FLOODLIGHT_REACH_BEYOND;
        Light { falloff: FLOODLIGHT_FALLOFF, ..Light::aimed(position, to_target, color, brightness, range, cone) }
    }
}

/// A floodlight stands this high over its foot (m), this share of the patch it lights (its
/// larger half side) out from the face, plus this far (m); its cone spreads this many times
/// past the patch's edge, to at most this half angle (radians); it reaches past the patch's
/// middle by this many times the larger half side, and falls off this gently (see
/// `Light::falloff`).
const FLOODLIGHT_ABOVE_FOOT: f32 = 0.5;
const FLOODLIGHT_SETBACK: f32 = 0.6;
const FLOODLIGHT_MIN_SETBACK: f32 = 1.5;
const FLOODLIGHT_CONE_SPREAD: f32 = 1.15;
const FLOODLIGHT_MAX_CONE: f32 = 1.3;
const FLOODLIGHT_REACH_BEYOND: f32 = 1.5;
const FLOODLIGHT_FALLOFF: f32 = 1.5;

/// A beacon (see `Light::beacon`) is this bright, reaches this far (m) and shines down in a cone
/// of this half angle (radians).
const BEACON_BRIGHTNESS: f32 = 1.5;
const BEACON_RANGE: f32 = 12.0;
const BEACON_CONE: f32 = 1.35;

/// The hue of `color`: scaled so its brightest channel is 1 (white if it is black).
fn hue(color: [u8; 3]) -> [f32; 3] {
    let brightest = color.into_iter().max().unwrap_or(0);
    if brightest == 0 {
        return [1.0; 3];
    }
    color.map(|channel| channel as f32 / brightest as f32)
}

impl SceneLights {
    /// No lights: the pools stand in everywhere.
    pub fn none() -> SceneLights {
        SceneLights { lights: [0.0, 0.0, -2.0, -1.0], light_tiling: [1.0; 4] }
    }
}

/// From `candidates`, the lights that reach into the view of `renderer` (short of the fog's end)
/// or stand within `ALL_ROUND_DISTANCE`, nearest to `camera` first, at most `MAX_LIGHTS`; and the
/// distance from the camera they cover.
fn choose(renderer: &Renderer, camera: Vec3, candidates: &[Light]) -> (Vec<ChosenLight>, f32) {
    let sight = renderer.fog_end;
    let mut in_reach: Vec<(f32, &Light)> = candidates
        .iter()
        .map(|light| (light.position.distance(camera), light))
        .filter(|(distance, light)| *distance < light.reach && *distance < sight + light.range)
        .filter(|(distance, light)| *distance < ALL_ROUND_DISTANCE || renderer.is_visible(light.position - light.range, light.position + light.range))
        .collect();
    in_reach.sort_by(|(distance_a, _), (distance_b, _)| distance_a.total_cmp(distance_b));
    let cover = in_reach.get(MAX_LIGHTS).map_or(sight + CROSSOVER, |(distance, _)| distance.clamp(MIN_COVER, sight + CROSSOVER));
    let chosen = in_reach
        .iter()
        .take(MAX_LIGHTS)
        .map(|(distance, light)| {
            // (a small light fades out by its own reach, sooner)
            let end = cover.min(light.reach);
            let weight = 1.0 - crate::geometry::smoothstep(end - CROSSOVER.min(end * NEARBY_FADE), end, *distance);
            ChosenLight { light: **light, weight, square: 0 }
        })
        .filter(|chosen| chosen.weight > 0.0)
        .collect();
    (chosen, cover)
}

impl Renderer {
    /// Picks the lights of the frame from `candidates` (for the camera set last) and starts their
    /// shadow maps, `movers` being what moves and casts shadows near them, and `changed` what has
    /// changed in the world since the last frame; drawing at most `budget` maps (all of them with
    /// None). Returns the chosen lights whose maps must be drawn (the others keep theirs): draw the
    /// casters of each (`begin_light`), then `end_shadows`. With none, nothing is to be drawn (and
    /// `end_shadows` is not needed).
    pub fn begin_lights(&mut self, candidates: &[Light], movers: &[Mover], changed: &[ChangedArea], budget: Option<usize>) -> Vec<usize> {
        let camera = self.camera_position;
        let (chosen, cover) = choose(self, camera, candidates);
        let lights: Vec<Light> = chosen.iter().map(|chosen| chosen.light).collect();
        let (squares, to_draw) = self.shadows.light_squares.assign(&lights, movers, changed, budget.unwrap_or(usize::MAX));
        // the lights with a shadow map to light the scene with (the others wait for theirs)
        let mut shown_index = vec![usize::MAX; chosen.len()];
        let mut shown = Vec::with_capacity(chosen.len());
        for ((rank, chosen), square) in chosen.into_iter().enumerate().zip(squares) {
            if let Some(square) = square {
                shown_index[rank] = shown.len();
                shown.push(ChosenLight { square, ..chosen });
            }
        }
        let to_draw: Vec<usize> = to_draw.into_iter().map(|rank| shown_index[rank]).collect();
        {
            let lights: Vec<Light> = shown.iter().map(|chosen| chosen.light).collect();
            let mut gl = unsafe { get_internal_gl() };
            gl.flush();
            self.light_tiles.update(gl.quad_context, &lights, camera, self.camera_relative_view_projection, framebuffer_size());
        }
        self.chosen_lights = shown;
        self.scene_lights = SceneLights::none();
        self.scene_lights.lights[2] = cover - CROSSOVER;
        self.scene_lights.lights[3] = cover;
        self.scene_lights.light_tiling = self.light_tiles.tiling();
        self.begin_light_shadows(!to_draw.is_empty());
        to_draw
    }

    /// The chosen light `index` (whose map is being drawn).
    pub fn chosen_light(&self, index: usize) -> Option<&Light> {
        self.chosen_lights.get(index).map(|chosen| &chosen.light)
    }
}
