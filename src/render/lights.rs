//! Lights besides the sun and the moon: street lamps, floodlights, uplights, shop and mall
//! lights, neon trims and tubes, signs, LED strips, fountains, beacons, tunnel lamps, headlights,
//! tail lights, underglow, train windows and aircraft lamps. The world's lights come with the
//! meshes of their chunks (`MeshBuilder::light`). Each frame every light that reaches into the
//! view, out to the fog's end or the player's light distance (`Renderer::light_distance`),
//! whichever is nearer, lights the scene shader's pixels itself, in its colour. Near the camera
//! the pools of light drawn on the ground (`MATERIAL_POOL`) leave it to them: they fade in only
//! where the lights end. Small lights (`Light::nearby`) have no pools and light the scene only
//! nearer, where they show.
//!
//! A light casts shadows from a square of the light atlas (see `shadows`; a map is drawn again
//! only when something near the light moved or the world around it changed), however far off it
//! is. Only so many maps are drawn in a frame, so a light far off shines without one until its
//! turn comes: the lights come into sight at once, however fast the camera flies. The vehicles'
//! own lights, which need a new map every frame, cast shadows only nearer (`MOVING_SHADOW_RANGES`),
//! to leave the others their turns.

use super::shadows::{tan_half_view, ChangedArea, Mover};
use super::{framebuffer_size, Renderer};
use crate::hashing::QuickMap;
use macroquad::prelude::get_internal_gl;
use macroquad::prelude::Vec3;

/// The most lights lighting the scene at once (keep in sync with `MAX_LIGHTS` in `lights.glsl`):
/// twice what the whole of Koszalin shows from the air.
pub const MAX_LIGHTS: usize = 16384;
/// The most of them casting shadows: as many as the light atlas has squares.
pub const MAX_SHADOWED_LIGHTS: usize = 7168;
/// A vehicle's light casts shadows up to this many times its range from the camera, where what it
/// lights covers a few dozen pixels.
const MOVING_SHADOW_RANGES: f32 = 40.0;
/// ...and no further off than this, m; nor do vehicles cast shadows from the lamps further off. Each
/// one moving has maps drawn anew every frame, and the traffic reaches much further than its
/// shadows can be made out.
pub const MOVING_SHADOW_DISTANCE: f32 = 450.0;
/// Up to this many times its range from the camera a light with no shadow map yet waits for it
/// unlit (shining through the walls would show); further off it shines without it meanwhile.
const WAITING_RANGES: f32 = 10.0;
/// The `reach` of a light that lights the scene at any distance it is seen from.
pub const ANY_DISTANCE: f32 = f32::INFINITY;
/// At most this many shadow maps are drawn in a frame, the nearest lights' first (the others wait
/// for the next frames, see `WAITING_RANGES`); a light whose map is out of date keeps the old one
/// meanwhile.
pub const MAX_LIGHT_MAPS_PER_FRAME: usize = 96;
/// The lights this near the camera are chosen whether they are in view or not, m: as the camera
/// turns, their order (and with it the size of their shadow maps) stays the same, and none comes
/// into view still waiting for its map.
pub const ALL_ROUND_DISTANCE: f32 = 420.0;
/// The lights fade out, and their pools in, over this distance past the fog's end, m; and where
/// they end in plain sight, at the player's light distance, over this share of it.
const CROSSOVER: f32 = 25.0;
const DISTANCE_FADE: f32 = 0.2;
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
    /// the square of the light atlas with its shadow map, if it has one
    pub square: Option<usize>,
    pub cone: ConeShape,
}

/// What half the angle of a light's cone comes to.
#[derive(Clone, Copy, Debug)]
pub(super) struct ConeShape {
    pub cosine: f32,
    pub tangent: f32,
    /// see `tan_half_view`
    pub tan_half_view: f32,
}

impl ConeShape {
    fn of(light: &Light) -> ConeShape {
        ConeShape { cosine: light.cone.cos(), tangent: light.cone.tan(), tan_half_view: tan_half_view(light) }
    }
}

/// The shapes of the cones met so far, by the bits of `Light::cone`: thousands of lights share a
/// few, and working them out for each every frame takes its time.
pub(super) type ConeShapes = QuickMap<u32, ConeShape>;
/// More of them than this are forgotten and begun again (a beam that widens or narrows has a new
/// one every frame).
const MAX_CONE_SHAPES: usize = 1024;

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

/// Where the lights fade out (from, to: distances from the camera, m), seeing as far as `fog_end`
/// with the lights shown up to `light_distance`.
fn crossover(fog_end: f32, light_distance: f32) -> (f32, f32) {
    (fog_end.min(light_distance * (1.0 - DISTANCE_FADE)), (fog_end + CROSSOVER).min(light_distance))
}

/// From `candidates`, the lights that show to the camera of `renderer` at `camera` (see
/// `Renderer::light_shows`), the nearest first, at most `MAX_LIGHTS`; and where they fade out
/// (see `crossover`).
fn choose(renderer: &Renderer, cones: &mut ConeShapes, camera: Vec3, candidates: &[Light]) -> (Vec<ChosenLight>, (f32, f32)) {
    // (sorted as whole numbers, which keep the order of distances: the distance, then the place
    // among the candidates)
    let in_order = |(index, light): (usize, &Light)| (light.position.distance(camera).to_bits() as u64) << u32::BITS | index as u64;
    let mut in_reach: Vec<u64> = candidates.iter().enumerate().filter(|(_, light)| renderer.light_shows(light)).map(in_order).collect();
    in_reach.sort_unstable();
    let in_reach: Vec<(f32, &Light)> = in_reach.into_iter().map(|key| (f32::from_bits((key >> u32::BITS) as u32), &candidates[key as u32 as usize])).collect();
    let (mut fade_start, mut fade_end) = crossover(renderer.fog_end, renderer.light_distance);
    if let Some((distance, _)) = in_reach.get(MAX_LIGHTS) {
        fade_end = fade_end.min(distance.max(MIN_COVER));
        fade_start = fade_start.min(fade_end - CROSSOVER);
    }
    let chosen = in_reach
        .iter()
        .take(MAX_LIGHTS)
        .map(|(distance, light)| {
            // (a small light fades out by its own reach too, sooner)
            let shown = |start: f32, end: f32| 1.0 - crate::geometry::smoothstep(start, end, *distance);
            let own = if light.reach.is_finite() { shown(light.reach - CROSSOVER.min(light.reach * NEARBY_FADE), light.reach) } else { 1.0 };
            let cone = *cones.entry(light.cone.to_bits()).or_insert_with(|| ConeShape::of(light));
            ChosenLight { light: **light, weight: shown(fade_start, fade_end) * own, square: None, cone }
        })
        .filter(|chosen| chosen.weight > 0.0)
        .collect();
    (chosen, (fade_start, fade_end))
}

impl Renderer {
    /// How far from the camera lights are looked for, m: as far as the fog or the player's light
    /// distance lets them show.
    pub fn light_sight(&self) -> f32 {
        self.fog_end.min(self.light_distance)
    }

    /// Whether `light` may light what the camera sees: it reaches into the view, short of the
    /// fog's end and the light distance, or stands within `ALL_ROUND_DISTANCE`.
    pub fn light_shows(&self, light: &Light) -> bool {
        let distance = light.position.distance(self.camera_position);
        distance < light.reach
            && distance < self.light_sight() + light.range
            && (distance < ALL_ROUND_DISTANCE || self.is_visible(light.position - light.range, light.position + light.range))
    }

    /// Whether lights within `radius` (m) of `centre`, with all they light, may show (see
    /// `light_shows`).
    pub fn lights_show_around(&self, centre: Vec3, radius: f32) -> bool {
        let distance = centre.distance(self.camera_position) - radius;
        distance < self.light_sight() && (distance < ALL_ROUND_DISTANCE || self.is_visible(centre - radius, centre + radius))
    }

    /// Picks the lights of the frame from `candidates` (for the camera set last) and starts their
    /// shadow maps, `movers` being what moves and casts shadows near them, and `changed` what has
    /// changed in the world since the last frame; drawing at most `budget` maps (all of them with
    /// None). Returns the chosen lights whose maps must be drawn (the others keep theirs): draw the
    /// casters of each (`begin_light`), then `end_shadows`. With none, nothing is to be drawn (and
    /// `end_shadows` is not needed).
    pub fn begin_lights(&mut self, candidates: &[Light], movers: &[Mover], changed: &[ChangedArea], budget: Option<usize>) -> Vec<usize> {
        let camera = self.camera_position;
        let mut cones = std::mem::take(&mut self.cone_shapes);
        if cones.len() > MAX_CONE_SHAPES {
            cones.clear();
        }
        let (chosen, (fade_start, fade_end)) = choose(self, &mut cones, camera, candidates);
        self.cone_shapes = cones;
        let within = |light: &Light, ranges: f32| light.position.distance(camera) < light.range * ranges;
        let casts_shadows = |light: &Light| light.owner.is_none() || (within(light, MOVING_SHADOW_RANGES) && light.position.distance(camera) < MOVING_SHADOW_DISTANCE);
        let shadowed: Vec<&Light> = chosen.iter().map(|chosen| &chosen.light).filter(|light| casts_shadows(light)).take(MAX_SHADOWED_LIGHTS).collect();
        let (squares, to_draw) = self.shadows.light_squares.assign(&shadowed, movers, changed, budget.unwrap_or(usize::MAX));
        // the lights to light the scene with: all but those near by that wait for their maps
        let mut shown_index = vec![usize::MAX; shadowed.len()];
        let mut shown = Vec::with_capacity(chosen.len());
        let mut ranked_squares = squares.into_iter().enumerate();
        for chosen in &chosen {
            // (the lights casting shadows come in the same order)
            let ranked = if casts_shadows(&chosen.light) { ranked_squares.next() } else { None };
            let square = ranked.and_then(|(_, square)| square);
            if square.is_none() && within(&chosen.light, WAITING_RANGES) {
                continue;
            }
            if let Some((rank, _)) = ranked {
                shown_index[rank] = shown.len();
            }
            shown.push(ChosenLight { square, ..*chosen });
        }
        let to_draw: Vec<usize> = to_draw.into_iter().map(|rank| shown_index[rank]).collect();
        {
            let mut gl = unsafe { get_internal_gl() };
            gl.flush();
            self.light_tiles.update(gl.quad_context, shown.iter().map(|chosen| (&chosen.light, chosen.cone.tangent)), camera, self.camera_relative_view_projection, framebuffer_size());
        }
        self.chosen_lights = shown;
        self.scene_lights = SceneLights::none();
        self.scene_lights.lights[2] = fade_start;
        self.scene_lights.lights[3] = fade_end;
        self.scene_lights.light_tiling = self.light_tiles.tiling();
        self.begin_light_shadows(!to_draw.is_empty());
        to_draw
    }

    /// The chosen light `index` (whose map is being drawn).
    pub fn chosen_light(&self, index: usize) -> Option<&Light> {
        self.chosen_lights.get(index).map(|chosen| &chosen.light)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lights_fade_out_in_the_fog_or_at_the_light_distance() {
        // seeing less far than the lights reach: they last to the fog's end
        assert_eq!(crossover(1100.0, 6000.0), (1100.0, 1100.0 + CROSSOVER));
        // further: they fade out over the last part of their distance
        assert_eq!(crossover(6000.0, 1000.0), (800.0, 1000.0));
        // and the way from one to the other, as the camera climbs, has no jump
        let (mut last_start, mut last_end) = crossover(700.0, 1000.0);
        for metres in 701..1100 {
            let (start, end) = crossover(metres as f32, 1000.0);
            assert!(start < end && start - last_start <= 1.0 && end - last_end <= 1.0);
            (last_start, last_end) = (start, end);
        }
    }
}
