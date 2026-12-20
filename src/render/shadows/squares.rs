//! Which square of the light atlas holds which light's shadow map, kept from frame to frame. A
//! light that stays chosen keeps its square, and its map is drawn again only when something that
//! moves comes within its reach (or has just left it), or when the world round it changes (a
//! region loaded or freed). A light that moves itself (a headlight, a train's lamp) is a new light
//! every frame, so its map is drawn every frame. Only so many maps are drawn in a frame, the
//! nearest lights' first.

use super::spot::{tier, tier_squares};
use crate::hashing::QuickMap;
use crate::render::lights::{Light, MAX_SHADOWED_LIGHTS};
use macroquad::prelude::{Vec2, Vec3};
use std::ops::Range;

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

/// What tells a light's view apart: its position, direction, range and cone,
/// bit for bit, and its owner.
type ViewKey = ([u32; 8], Option<usize>);

/// The key of the view of `light`: two lights see the same when their keys are equal.
fn view_key(light: &Light) -> ViewKey {
    let [x, y, z] = light.position.to_array().map(f32::to_bits);
    let [along_x, along_y, along_z] = light.direction.to_array().map(f32::to_bits);
    ([x, y, z, along_x, along_y, along_z, light.range.to_bits(), light.cone.to_bits()], light.owner)
}

/// The sphere a light lights.
#[derive(Clone, Copy)]
struct Reach {
    centre: Vec3,
    /// m
    range: f32,
}

impl Reach {
    fn of(light: &Light) -> Reach {
        Reach { centre: light.position, range: light.range }
    }

    /// Does `mover` reach into it?
    fn meets(&self, mover: &Mover) -> bool {
        mover.centre.distance(self.centre) < mover.radius + self.range
    }

    /// Does the changed `area` reach into it?
    fn overlaps(&self, area: &ChangedArea) -> bool {
        let plan = Vec2::new(self.centre.x, self.centre.z);
        let (low, high) = *area;
        (low - plan).max(plan - high).max(Vec2::ZERO).length() < self.range
    }
}

/// The movers, looked up by the lights they may reach: thousands of lights are asked about every
/// frame, and nothing moves near most of them.
struct MoversByPlace<'a> {
    movers: &'a [Mover],
    /// per cell in plan, the movers that a light in it may reach
    cells: QuickMap<(i32, i32), Vec<u32>>,
}

/// The side of a cell of `MoversByPlace`, m.
const MOVER_CELL: f32 = 32.0;

impl<'a> MoversByPlace<'a> {
    /// `movers`, for lights that reach `range` (m) at most.
    fn new(movers: &'a [Mover], range: f32) -> MoversByPlace<'a> {
        let mut cells: QuickMap<(i32, i32), Vec<u32>> = QuickMap::default();
        for (index, mover) in movers.iter().enumerate() {
            let reach = Vec3::splat(mover.radius + range);
            let (low, high) = (Self::cell(mover.centre - reach), Self::cell(mover.centre + reach));
            for column in low.0..=high.0 {
                for row in low.1..=high.1 {
                    cells.entry((column, row)).or_default().push(index as u32);
                }
            }
        }
        MoversByPlace { movers, cells }
    }

    fn cell(point: Vec3) -> (i32, i32) {
        ((point.x / MOVER_CELL).floor() as i32, (point.z / MOVER_CELL).floor() as i32)
    }

    /// Does any of them reach into what a light lights?
    fn any_meets(&self, reach: &Reach) -> bool {
        !self.movers.is_empty() && self.cells.get(&Self::cell(reach.centre)).is_some_and(|near| near.iter().any(|index| reach.meets(&self.movers[*index as usize])))
    }
}

/// What a square of the atlas holds.
#[derive(Clone, Copy)]
struct Held {
    view: ViewKey,
    reach: Reach,
    /// the map is out of date, or may be: something that moves was within the light's reach
    /// when it was drawn (and may have left), or has come within it since, or the world round it
    /// has changed
    stale: bool,
    /// something moves within the light's reach this frame
    moving_near: bool,
}

/// The squares of the light atlas, what each holds, and which square holds the map of each view.
pub(in crate::render) struct LightSquares {
    held: Vec<Option<Held>>,
    by_view: QuickMap<ViewKey, usize>,
    /// the longest range of the lights held so far, m
    longest_range: f32,
}

/// The squares not taken yet of one size, in the order they are given away: the empty ones
/// first (the others hold the maps of lights out of sight, kept for when they come back).
struct FreeSquares {
    squares: Range<usize>,
    /// how far the empty ones have been looked through, and then the others
    next_empty: usize,
    next_held: usize,
}

impl FreeSquares {
    fn of(squares: Range<usize>) -> FreeSquares {
        FreeSquares { next_empty: squares.start, next_held: squares.start, squares }
    }

    fn take(&mut self, held: &[Option<Held>], taken: &mut [bool]) -> Option<usize> {
        let end = self.squares.end;
        let find = |next: &mut usize, empty: bool| {
            let square = (*next..end).find(|square| !taken[*square] && held[*square].is_none() == empty);
            *next = square.map_or(end, |square| square + 1);
            square
        };
        let square = find(&mut self.next_empty, true).or_else(|| find(&mut self.next_held, false))?;
        taken[square] = true;
        Some(square)
    }
}

impl LightSquares {
    pub fn new() -> LightSquares {
        LightSquares { held: vec![None; MAX_SHADOWED_LIGHTS], by_view: QuickMap::default(), longest_range: 0.0 }
    }

    /// Puts the map of a light with the view `view`, lighting `reach`, into `square` (it is about
    /// to be drawn).
    fn hold(&mut self, square: usize, view: ViewKey, reach: Reach, moving_near: bool) {
        if let Some(old) = self.held[square]
            && self.by_view.get(&old.view) == Some(&square)
        {
            self.by_view.remove(&old.view);
        }
        // (what moves near it makes it out of date by the next frame)
        self.held[square] = Some(Held { view, reach, stale: moving_near, moving_near });
        self.by_view.insert(view, square);
        self.longest_range = self.longest_range.max(reach.range);
    }

    /// Marks the maps out of date that something moves near, or round which the world has changed.
    fn mark_stale(&mut self, movers: &MoversByPlace, changed: &[ChangedArea]) {
        for held in self.held.iter_mut().flatten() {
            held.moving_near = movers.any_meets(&held.reach);
            held.stale |= held.moving_near || changed.iter().any(|area| held.reach.overlaps(area));
        }
    }

    /// Gives each of `lights` (the chosen lights, nearest first: the nearest get the largest
    /// squares, see `spot::tier`) a square of the atlas, drawing at most `budget` maps. Returns
    /// the square of each (None for a light whose map waits for a later frame), and which of the
    /// lights must have their maps drawn this frame, `movers` being what moves near them and
    /// `changed` what has changed in the world. A light whose map is out of date and waits keeps
    /// the old one meanwhile, as does one that has moved to a nearer or further rank.
    pub fn assign(&mut self, lights: &[&Light], movers: &[Mover], changed: &[ChangedArea], budget: usize) -> (Vec<Option<usize>>, Vec<usize>) {
        let movers = MoversByPlace::new(movers, lights.iter().map(|light| light.range).fold(self.longest_range, f32::max));
        self.mark_stale(&movers, changed);
        let mut taken = vec![false; MAX_SHADOWED_LIGHTS];
        // the square that holds each light's map already, and those of them the lights keep
        let holding: Vec<Option<usize>> = lights.iter().map(|light| self.by_view.get(&view_key(light)).copied()).collect();
        let mut squares: Vec<Option<usize>> = vec![None; lights.len()];
        for (rank, holding) in holding.iter().enumerate() {
            if let Some(square) = *holding
                && !taken[square]
                && tier(square) == tier(rank)
            {
                taken[square] = true;
                squares[rank] = Some(square);
            }
        }
        let mut free: Vec<FreeSquares> = tier_squares().map(FreeSquares::of).collect();
        let mut to_draw = Vec::new();
        for (rank, light) in lights.iter().enumerate() {
            let drawable = to_draw.len() < budget;
            if let Some(square) = squares[rank] {
                if drawable
                    && let Some(held) = &mut self.held[square]
                    && held.stale
                {
                    to_draw.push(rank);
                    held.stale = held.moving_near;
                }
            } else if drawable {
                let square = free[tier(rank)].take(&self.held, &mut taken);
                debug_assert!(square.is_some(), "a free square of each size for each light of that size");
                if let Some(square) = square {
                    squares[rank] = Some(square);
                    to_draw.push(rank);
                    let reach = Reach::of(light);
                    self.hold(square, view_key(light), reach, movers.any_meets(&reach));
                }
            } else if let Some(square) = holding[rank]
                && !taken[square]
                && self.held[square].is_some_and(|held| held.view == view_key(light))
            {
                // its map, of another size, meanwhile
                taken[square] = true;
                squares[rank] = Some(square);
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

    fn assign(squares: &mut LightSquares, lights: &[Light], movers: &[Mover], changed: &[ChangedArea], budget: usize) -> (Vec<Option<usize>>, Vec<usize>) {
        squares.assign(&lights.iter().collect::<Vec<_>>(), movers, changed, budget)
    }

    #[test]
    fn maps_are_drawn_again_only_when_needed() {
        let mut squares = LightSquares::new();
        let lights = [lamp(0.0), lamp(100.0)];
        let (first, drawn) = assign(&mut squares, &lights, &[], &[], usize::MAX);
        assert_eq!(drawn, vec![0, 1]);
        // nothing changed: kept, not drawn
        let (second, drawn) = assign(&mut squares, &lights, &[], &[], usize::MAX);
        assert_eq!((second.clone(), drawn), (first.clone(), vec![]));
        // a car by the first lamp: drawn while it is there and once after it has gone
        let car = Mover { centre: Vec3::new(5.0, 0.0, 0.0), radius: 3.0 };
        assert_eq!(assign(&mut squares, &lights, &[car], &[], usize::MAX).1, vec![0]);
        assert_eq!(assign(&mut squares, &lights, &[], &[], usize::MAX).1, vec![0]);
        assert_eq!(assign(&mut squares, &lights, &[], &[], usize::MAX).1, Vec::<usize>::new());
        // a region loaded by the second
        let area = (Vec2::new(110.0, -50.0), Vec2::new(200.0, 50.0));
        assert_eq!(assign(&mut squares, &lights, &[], &[area], usize::MAX).1, vec![1]);
        // the first lamp swapped for another: the second keeps its square
        let (third, drawn) = assign(&mut squares, &[lamp(50.0), lamp(100.0)], &[], &[], usize::MAX);
        assert_eq!((third[1], drawn), (first[1], vec![0]));
    }

    #[test]
    fn every_light_gets_its_own_square_of_its_size() {
        let mut squares = LightSquares::new();
        let lights: Vec<Light> = (0..MAX_SHADOWED_LIGHTS).map(|index| lamp(index as f32)).collect();
        assign(&mut squares, &lights, &[], &[], usize::MAX);
        // the same lights in the reverse order: the nearest move to large squares
        let reversed: Vec<Light> = lights.iter().rev().copied().collect();
        let (assigned, _) = assign(&mut squares, &reversed, &[], &[], usize::MAX);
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
        let (assigned, drawn) = assign(&mut squares, &lights, &[], &[], 3);
        assert_eq!(drawn, vec![0, 1, 2]);
        assert_eq!(assigned.iter().filter(|square| square.is_some()).count(), 3);
        let (_, drawn) = assign(&mut squares, &lights, &[], &[], 3);
        assert_eq!(drawn, vec![3, 4, 5]);
        // a car by the first lamp: its map waits behind none, the old one is kept meanwhile
        let car = Mover { centre: Vec3::new(5.0, 0.0, 0.0), radius: 3.0 };
        let (assigned, drawn) = assign(&mut squares, &lights, &[car], &[], 0);
        assert!(drawn.is_empty() && assigned[0].is_some() && assigned[9].is_none());
        assert_eq!(assign(&mut squares, &lights, &[], &[], 1).1, vec![0]);
    }
    #[test]
    fn a_mover_is_found_by_the_lights_it_reaches() {
        let movers: Vec<Mover> = (0..40).map(|index| Mover { centre: Vec3::new(index as f32 * 37.0, (index % 5) as f32 * 9.0, (index * index % 23) as f32 * 11.0), radius: 1.0 + (index % 4) as f32 * 3.0 }).collect();
        let by_place = MoversByPlace::new(&movers, 60.0);
        let mut met = 0;
        for index in 0..2000 {
            let reach = Reach { centre: Vec3::new((index % 50) as f32 * 33.0 - 80.0, 5.0, (index / 50) as f32 * 13.0 - 90.0), range: 6.0 + (index % 7) as f32 * 9.0 };
            assert_eq!(by_place.any_meets(&reach), movers.iter().any(|mover| reach.meets(mover)), "light {index}");
            met += by_place.any_meets(&reach) as i32;
        }
        assert!((100..1900).contains(&met), "some meet, some do not: {met}");
    }
}
