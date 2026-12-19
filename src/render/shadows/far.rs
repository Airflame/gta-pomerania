//! The key light's shadows beyond its cascades (see `sun`), out to where the lamps light the scene:
//! maps of the world all round the camera, each reaching further than the last, in an atlas of
//! their own. They hold whatever way the camera turns, with room to spare for where it moves, so
//! each is kept from frame to frame and drawn again only when the camera has left its middle, the
//! light has turned or the world has changed, one a frame. Only the buildings, the trees and the
//! like are drawn into them: of things this far off, the vehicles' shadows hardly show.

use super::squares::ChangedArea;
use super::sun::{light_axes, light_view, Cascade};
use macroquad::prelude::{Mat4, Vec2, Vec3};

/// The number of far maps; their atlas holds them in a 2 x 2 grid.
pub const FAR_MAP_COUNT: usize = 4;
/// Far maps along a side of the atlas.
pub const FAR_MAPS_ACROSS: usize = 2;
/// How far from the camera each map reaches, m: a texel of it is about as wide as a pixel of the
/// screen shows there. The last one reaches as far as the view ever does.
const REACHES: [f32; FAR_MAP_COUNT] = [900.0, 1900.0, 3600.0, 6000.0];
/// A map covers this share of its reach more than it needs to: how far the camera may move before
/// it is drawn again.
const ROOM_SHARE: f32 = 0.05;
/// A map is drawn again once the light has turned so far that the shadow of something this high
/// (m) moves by this share of a texel (falling at 45 degrees).
const TYPICAL_HEIGHT: f32 = 40.0;
const SHIFT_SHARE: f32 = 0.25;
/// The row of a map that is not there, for `uniforms`: every point lies outside it.
const NOWHERE: [f32; 4] = [0.0, 0.0, 0.0, 2.0];

/// A map as it was drawn last.
#[derive(Clone, Copy, Debug)]
struct Held {
    /// where the camera was
    eye: Vec3,
    towards_light: Vec3,
    /// relative to `eye` (see `SunShadows::view`)
    view: Mat4,
    square: Cascade,
    /// the world has changed within its reach since
    stale: bool,
}

/// The far maps, as they were drawn last (None: not yet).
pub struct FarShadows {
    held: [Option<Held>; FAR_MAP_COUNT],
    /// how many of them are in use: those needed to see as far as the last `update` asked for
    used: usize,
    /// the one drawn again last
    last_drawn: usize,
}

/// How many maps it takes to see shadows up to `distance` (m), the cascades reaching
/// `cascades_end`.
fn maps_to_reach(distance: f32, cascades_end: f32) -> usize {
    if distance <= cascades_end {
        return 0;
    }
    REACHES.iter().position(|reach| *reach >= distance).map_or(FAR_MAP_COUNT, |index| index + 1)
}

impl Held {
    /// Whether the map has to be drawn again for a camera at `eye` and light from
    /// `towards_light` (a unit vector).
    fn outdated(&self, index: usize, eye: Vec3, towards_light: Vec3) -> bool {
        let turn = self.towards_light.distance(towards_light);
        self.stale || self.eye.distance(eye) > REACHES[index] * ROOM_SHARE || turn * TYPICAL_HEIGHT > self.square.texel * SHIFT_SHARE
    }
}

impl FarShadows {
    pub fn new() -> FarShadows {
        FarShadows { held: [None; FAR_MAP_COUNT], used: 0, last_drawn: 0 }
    }

    /// The world has changed in the `areas`: the maps that reach there are out of date.
    pub fn change(&mut self, areas: &[ChangedArea]) {
        for (held, reach) in self.held.iter_mut().zip(REACHES) {
            let Some(held) = held else { continue };
            let plan = Vec2::new(held.eye.x, held.eye.z);
            held.stale |= areas.iter().any(|(low, high)| (*low - plan).max(plan - *high).max(Vec2::ZERO).length() < reach);
        }
    }

    /// Gets the maps ready to see shadows up to `distance` (m), past the cascades ending at
    /// `cascades_end`, from a camera at `eye` lit from `towards_light`, in squares of `tile_size`
    /// texels. Returns the maps to draw this frame (see `clip`): those not drawn before, or drawn
    /// too far away to be of use, and of the outdated ones the next in turn (all of them with
    /// `complete`).
    pub fn update(&mut self, eye: Vec3, towards_light: Vec3, distance: f32, cascades_end: f32, tile_size: f32, complete: bool) -> Vec<usize> {
        let towards_light = towards_light.normalize();
        self.used = maps_to_reach(distance, cascades_end);
        let outdated = |index: &usize| self.held[*index].is_some_and(|held| held.outdated(*index, eye, towards_light));
        let next = (1..=FAR_MAP_COUNT).map(|step| (self.last_drawn + step) % FAR_MAP_COUNT).filter(|index| *index < self.used).find(outdated);
        let useless = |index: &usize| self.held[*index].is_none_or(|held| held.eye.distance(eye) > REACHES[*index]);
        let to_draw: Vec<usize> = (0..self.used).filter(|index| useless(index) || Some(*index) == next || complete && outdated(index)).collect();
        if let Some(next) = next {
            self.last_drawn = next;
        }
        let axes = light_axes(towards_light);
        for index in &to_draw {
            let square = Cascade::round(eye, axes, Vec3::ZERO, REACHES[*index] * (1.0 + ROOM_SHARE), tile_size);
            self.held[*index] = Some(Held { eye, towards_light, view: light_view(axes), square, stale: false });
        }
        to_draw
    }

    /// Relative to the camera at the last `update` to the clip space of map `index`, just asked
    /// for by it.
    pub fn clip(&self, index: usize) -> Mat4 {
        self.held[index].map_or(Mat4::IDENTITY, |held| held.square.clip(held.view))
    }

    /// The maps for the scene shader, the camera being at `eye`: per map three rows that take a
    /// point relative to the camera to where it lies in the map, across it (-1..1, twice) and
    /// along the light (0..1).
    pub fn uniforms(&self, eye: Vec3) -> [[f32; 4]; FAR_MAP_COUNT * 3] {
        let mut rows = [NOWHERE; FAR_MAP_COUNT * 3];
        for (index, held) in self.held.iter().enumerate().take(self.used) {
            let Some(Held { eye: drawn_from, view, square, .. }) = held else { continue };
            let moved = eye - *drawn_from;
            let row = |axis: usize, start: f32, scale: f32| {
                let axis = view.row(axis).truncate();
                (axis * scale).extend((axis.dot(moved) - start) * scale).to_array()
            };
            rows[index * 3] = row(0, square.centre.x, 1.0 / square.radius);
            rows[index * 3 + 1] = row(1, square.centre.y, 1.0 / square.radius);
            rows[index * 3 + 2] = row(2, square.near, 1.0 / (square.far - square.near));
        }
        rows
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use macroquad::prelude::Vec4;

    const TILE: f32 = 2048.0;
    const CASCADES_END: f32 = 420.0;
    const EYE: Vec3 = Vec3::new(31250.0, 280.0, 18300.0);

    fn light() -> Vec3 {
        Vec3::new(-0.6, 0.7, -0.3).normalize()
    }

    #[test]
    fn as_many_maps_as_the_distance_needs() {
        assert_eq!([300.0, 500.0, 1100.0, 3600.0, 6000.0, 9000.0].map(|distance| maps_to_reach(distance, CASCADES_END)), [0, 1, 2, 3, 4, 4]);
    }

    #[test]
    fn maps_are_kept_until_outdated() {
        let mut shadows = FarShadows::new();
        let mut update = |shadows: &mut FarShadows, moved: f32, light: Vec3| shadows.update(EYE + Vec3::X * moved, light, 6000.0, CASCADES_END, TILE, false);
        assert_eq!(update(&mut shadows, 0.0, light()), vec![0, 1, 2, 3]);
        assert!(update(&mut shadows, 10.0, light()).is_empty());
        // past the room of the first map only
        assert_eq!(update(&mut shadows, 60.0, light()), vec![0]);
        assert!(update(&mut shadows, 60.0, light()).is_empty());
        // a region loaded 1.5 km off: the maps that reach it, one a frame
        let corner = Vec2::new(EYE.x + 1560.0, EYE.z);
        shadows.change(&[(corner, corner + Vec2::splat(1000.0))]);
        let drawn: Vec<usize> = (0..4).flat_map(|_| update(&mut shadows, 60.0, light())).collect();
        assert_eq!(drawn, vec![1, 2, 3]);
        // the light turned by 3 degrees: all of them
        let turned = (light() + Vec3::X * 0.06).normalize();
        let drawn: Vec<usize> = (0..5).flat_map(|_| update(&mut shadows, 60.0, turned)).collect();
        assert_eq!(drawn, vec![0, 1, 2, 3]);
        // another town: all at once
        assert_eq!(update(&mut shadows, 20_000.0, turned), vec![0, 1, 2, 3]);
    }

    /// The rows for the shader, the camera having moved on, must match the matrix the map was
    /// drawn with; and the map must hold all within its reach.
    #[test]
    fn the_shader_finds_what_the_shadow_pass_drew() {
        let mut shadows = FarShadows::new();
        shadows.update(EYE, light(), 6000.0, CASCADES_END, TILE, false);
        let camera = EYE + Vec3::new(25.0, -10.0, 30.0);
        let rows = shadows.uniforms(camera);
        for (index, reach) in REACHES.into_iter().enumerate() {
            for direction in [Vec3::X, Vec3::NEG_X, Vec3::Z, Vec3::NEG_Z, Vec3::new(0.6, -0.5, 0.62).normalize()] {
                let point = camera + direction * reach;
                let drawn = shadows.clip(index) * (point - EYE).extend(1.0);
                let relative: Vec4 = (point - camera).extend(1.0);
                let found = [0, 1, 2].map(|axis| Vec4::from_array(rows[index * 3 + axis]).dot(relative));
                assert!((found[0] - drawn.x).abs() < 1e-4 && (found[1] - drawn.y).abs() < 1e-4 && (found[2] * 2.0 - 1.0 - drawn.z).abs() < 1e-4, "{found:?} {drawn:?}");
                assert!(found[0].abs() < 1.0 && found[1].abs() < 1.0 && (0.0..1.0).contains(&found[2]), "map {index}: {found:?}");
            }
        }
    }
}
