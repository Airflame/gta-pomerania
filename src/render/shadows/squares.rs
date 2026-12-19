//! Which square of the light atlas holds which light's shadow map, kept from frame to frame. A
//! light that stays chosen keeps its square, and its map is drawn again only when something that
//! moves comes within its reach (or has just left it), or when the world round it changes (a
//! region loaded or freed). A light that moves itself (a headlight, a train's lamp) is a new light
//! every frame, so its map is drawn every frame. Only so many maps are drawn in a frame, the
//! nearest lights' first.

use super::spot::tier;
use crate::render::lights::{Light, MAX_SHADOWED_LIGHTS};
use macroquad::prelude::{Vec2, Vec3};
use std::collections::HashMap;

/// Something that moves and casts shadows (a vehicle, a train's car, the player on foot): a
/// sphere round it (world, m).
#[derive(Clone, Copy, Debug)]
pub struct Mover {
    pub centre: Vec3,
    pub radius: f32,
}

/// A part of the world that has changed since the last frame (a region loaded or freed): its
/// corners in plan (world, m).
pub type ChangedArea = (Vec2, Vec2);

/// What a square of the atlas holds.
#[derive(Clone, Copy)]
struct Held {
    light: Light,
    /// the map is out of date, or may be: something that moves was within the light's reach
    /// when it was drawn (and may have left), or has come within it since, or the world round it
    /// has changed
    stale: bool,
}

/// What tells a light's view apart (see `same_view`): its position, direction, range and cone,
/// bit for bit, and its owner.
type ViewKey = ([u32; 8], Option<usize>);

/// The key of the view of `light`: two lights see the same when their keys are equal.
fn view_key(light: &Light) -> ViewKey {
    let [x, y, z] = light.position.to_array().map(f32::to_bits);
    let [along_x, along_y, along_z] = light.direction.to_array().map(f32::to_bits);
    ([x, y, z, along_x, along_y, along_z, light.range.to_bits(), light.cone.to_bits()], light.owner)
}

/// The squares of the light atlas, what each holds, and which square holds the map of each view.
pub(in crate::render) struct LightSquares {
    held: Vec<Option<Held>>,
    by_view: HashMap<ViewKey, usize>,
}

/// Does `mover` reach into the sphere `light` lights?
fn reaches(mover: &Mover, light: &Light) -> bool {
    mover.centre.distance(light.position) < mover.radius + light.range
}

/// Does the changed `area` reach into the sphere `light` lights?
fn changes(area: &ChangedArea, light: &Light) -> bool {
    let plan = Vec2::new(light.position.x, light.position.z);
    let (low, high) = *area;
    (low - plan).max(plan - high).max(Vec2::ZERO).length() < light.range
}

impl LightSquares {
    pub fn new() -> LightSquares {
        LightSquares { held: vec![None; MAX_SHADOWED_LIGHTS], by_view: HashMap::new() }
    }

    /// Puts `light` into `square` (its map drawn this frame, or about to be).
    fn hold(&mut self, square: usize, light: &Light, stale: bool) {
        if let Some(old) = self.held[square] {
            let key = view_key(&old.light);
            if self.by_view.get(&key) == Some(&square) {
                self.by_view.remove(&key);
            }
        }
        self.held[square] = Some(Held { light: *light, stale });
        self.by_view.insert(view_key(light), square);
    }

    /// Gives each of `lights` (the chosen lights, nearest first: the nearest get the largest
    /// squares, see `spot::tier`) a square of the atlas, drawing at most `budget` maps. Returns
    /// the square of each (None for a light whose map waits for a later frame), and which of the
    /// lights must have their maps drawn this frame, `movers` being what moves near them and
    /// `changed` what has changed in the world. A light whose map is out of date and waits keeps
    /// the old one meanwhile, as does one that has moved to a nearer or further rank.
    pub fn assign(&mut self, lights: &[Light], movers: &[Mover], changed: &[ChangedArea], budget: usize) -> (Vec<Option<usize>>, Vec<usize>) {
        if !movers.is_empty() || !changed.is_empty() {
            for held in self.held.iter_mut().flatten() {
                let light = &held.light;
                held.stale |= movers.iter().any(|mover| reaches(mover, light)) || changed.iter().any(|area| changes(area, light));
            }
        }
        let keys: Vec<ViewKey> = lights.iter().map(view_key).collect();
        let mut taken = vec![false; MAX_SHADOWED_LIGHTS];
        let mut squares: Vec<Option<usize>> = vec![None; lights.len()];
        // the lights that keep their squares
        for (rank, key) in keys.iter().enumerate() {
            if let Some(&square) = self.by_view.get(key)
                && !taken[square]
                && tier(square) == tier(rank)
            {
                taken[square] = true;
                squares[rank] = Some(square);
            }
        }
        // the free squares of each size, the empty ones first (the others hold the maps of
        // lights out of sight, kept for when they come back), to pop from the end
        let mut free: Vec<Vec<usize>> = vec![Vec::new(); tier(MAX_SHADOWED_LIGHTS - 1) + 1];
        for square in (0..MAX_SHADOWED_LIGHTS).filter(|square| !taken[*square]) {
            free[tier(square)].push(square);
        }
        for squares_of_size in &mut free {
            squares_of_size.sort_by_key(|square| (self.held[*square].is_none(), std::cmp::Reverse(*square)));
        }
        let mut to_draw = Vec::new();
        for (rank, light) in lights.iter().enumerate() {
            let moving_near = movers.iter().any(|mover| reaches(mover, light));
            let drawable = to_draw.len() < budget;
            if let Some(square) = squares[rank] {
                let stale = self.held[square].is_some_and(|held| held.stale);
                if stale && drawable {
                    to_draw.push(rank);
                    self.hold(square, light, moving_near);
                } else {
                    self.hold(square, light, stale || moving_near);
                }
                continue;
            }
            if drawable {
                let pool = &mut free[tier(rank)];
                while let Some(square) = pool.pop() {
                    if !taken[square] {
                        taken[square] = true;
                        squares[rank] = Some(square);
                        to_draw.push(rank);
                        self.hold(square, light, moving_near);
                        break;
                    }
                }
                debug_assert!(squares[rank].is_some(), "a free square of each size for each light of that size");
            } else if let Some(&square) = self.by_view.get(&keys[rank])
                && !taken[square]
            {
                // its map, of another size, meanwhile
                taken[square] = true;
                squares[rank] = Some(square);
                let stale = self.held[square].is_some_and(|held| held.stale);
                self.hold(square, light, stale || moving_near);
            }
        }
        (squares, to_draw)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::ANY_DISTANCE;

    fn lamp(x: f32) -> Light {
        Light { position: Vec3::new(x, 6.0, 0.0), color: [1.0; 3], range: 20.0, direction: Vec3::NEG_Y, cone: 1.0, falloff: 4.0, owner: None, indoor: false, reach: ANY_DISTANCE }
    }

    #[test]
    fn maps_are_drawn_again_only_when_needed() {
        let mut squares = LightSquares::new();
        let lights = [lamp(0.0), lamp(100.0)];
        let (first, drawn) = squares.assign(&lights, &[], &[], usize::MAX);
        assert_eq!(drawn, vec![0, 1]);
        // nothing changed: kept, not drawn
        let (second, drawn) = squares.assign(&lights, &[], &[], usize::MAX);
        assert_eq!((second.clone(), drawn), (first.clone(), vec![]));
        // a car by the first lamp: drawn while it is there and once after it has gone
        let car = Mover { centre: Vec3::new(5.0, 0.0, 0.0), radius: 3.0 };
        assert_eq!(squares.assign(&lights, &[car], &[], usize::MAX).1, vec![0]);
        assert_eq!(squares.assign(&lights, &[], &[], usize::MAX).1, vec![0]);
        assert_eq!(squares.assign(&lights, &[], &[], usize::MAX).1, Vec::<usize>::new());
        // a region loaded by the second
        let area = (Vec2::new(110.0, -50.0), Vec2::new(200.0, 50.0));
        assert_eq!(squares.assign(&lights, &[], &[area], usize::MAX).1, vec![1]);
        // the first lamp swapped for another: the second keeps its square
        let (third, drawn) = squares.assign(&[lamp(50.0), lamp(100.0)], &[], &[], usize::MAX);
        assert_eq!((third[1], drawn), (first[1], vec![0]));
    }

    #[test]
    fn every_light_gets_its_own_square_of_its_size() {
        let mut squares = LightSquares::new();
        let lights: Vec<Light> = (0..MAX_SHADOWED_LIGHTS).map(|index| lamp(index as f32)).collect();
        squares.assign(&lights, &[], &[], usize::MAX);
        // the same lights in the reverse order: the nearest move to large squares
        let reversed: Vec<Light> = lights.iter().rev().copied().collect();
        let (assigned, _) = squares.assign(&reversed, &[], &[], usize::MAX);
        let assigned: Vec<usize> = assigned.into_iter().map(|square| square.expect("every light gets a square")).collect();
        let mut seen = assigned.clone();
        seen.sort();
        seen.dedup();
        assert_eq!(seen.len(), MAX_SHADOWED_LIGHTS);
        assert!(assigned.iter().enumerate().all(|(rank, square)| tier(*square) == tier(rank)));
    }

    #[test]
    fn the_nearest_maps_are_drawn_first() {
        let mut squares = LightSquares::new();
        let lights: Vec<Light> = (0..10).map(|index| lamp(index as f32 * 50.0)).collect();
        // three maps a frame: the others wait, unlit
        let (assigned, drawn) = squares.assign(&lights, &[], &[], 3);
        assert_eq!(drawn, vec![0, 1, 2]);
        assert_eq!(assigned.iter().filter(|square| square.is_some()).count(), 3);
        let (_, drawn) = squares.assign(&lights, &[], &[], 3);
        assert_eq!(drawn, vec![3, 4, 5]);
        // a car by the first lamp: its map waits behind none, the old one is kept meanwhile
        let car = Mover { centre: Vec3::new(5.0, 0.0, 0.0), radius: 3.0 };
        let (assigned, drawn) = squares.assign(&lights, &[car], &[], 0);
        assert!(drawn.is_empty() && assigned[0].is_some() && assigned[9].is_none());
        assert_eq!(squares.assign(&lights, &[], &[], 1).1, vec![0]);
    }
}
