//! The stores on their map: hexagons, the links between neighbours (and between groups of them),
//! the beam from the store the player is in to the one picked, and their addresses where there is
//! room.

use super::{StoreMap, LEAP_TIME};
use crate::scenery::zabka::Store;
use crate::ui::hud::Hud;
use crate::ui::map::borders::clip;
use crate::ui::map::labels::Occupied;
use crate::ui::map::View;
use macroquad::prelude::*;
use std::f32::consts::TAU;

pub(super) const GREEN: Color = Color::new(0.38, 1.0, 0.45, 1.0);
pub(super) const PALE: Color = Color::new(0.78, 1.0, 0.86, 1.0);
pub(super) const AMBER: Color = Color::new(1.0, 0.82, 0.28, 1.0);
const NODE_FILL: Color = Color::new(0.02, 0.16, 0.1, 0.92);
/// Every store is linked to this many of its nearest.
const LINKED: usize = 2;
const LINK_COLOR: Color = Color::new(0.2, 0.9, 0.6, 0.22);
/// The hexagons' radius (pixels) at the first and the second of these scales (pixels per metre);
/// those pointed at, picked and left from are this much bigger.
const NODE_RADII: (f32, f32) = (3.6, 9.0);
const NODE_SCALES: (f32, f32) = (0.012, 0.12);
const BIG_NODE: f32 = 1.45;
/// The glow round a node: how many times as big, and its strength.
const GLOWS: [(f32, f32); 2] = [(2.2, 0.10), (1.5, 0.16)];
/// Rings spread from the store picked and the one left from: so many at once, at this rate (1/s),
/// this far (pixels).
const RINGS: usize = 2;
const RING_RATE: f32 = 0.7;
const RING_REACH: f32 = 34.0;
/// The beam to the store picked: it bulges to the side by this share of its length, is drawn in
/// this many pieces, and this many pulses run along it at this rate (1/s), each this many pixels
/// big.
const BULGE: f32 = 0.16;
const BEAM_PIECES: usize = 40;
const PULSES: usize = 5;
const PULSE_RATE: f32 = 0.35;
const PULSE_SIZE: f32 = 3.2;
/// The addresses: from this scale on, this big, and their colour; the one pointed at and the one
/// picked are bigger and always there.
const NAMES_SCALE: f32 = 0.085;
const NAME_SIZE: f32 = 15.0;
const NAME_COLOR: Color = Color::new(0.62, 0.95, 0.78, 1.0);
const POINTED_NAME_SIZE: f32 = 19.0;

/// The pairs of stores that are linked: each with its `LINKED` nearest, and then, where that
/// leaves groups of stores apart, the shortest links that join them all into one network (a
/// minimum spanning tree over the groups).
pub(super) fn links(stores: &[Store]) -> Vec<(usize, usize)> {
    let distance = |(from, to): (usize, usize)| stores[from].position.distance(stores[to].position);
    let mut links = Vec::new();
    for (index, store) in stores.iter().enumerate() {
        let mut others: Vec<usize> = (0..stores.len()).filter(|other| *other != index).collect();
        others.sort_by(|other_a, other_b| stores[*other_a].position.distance(store.position).total_cmp(&stores[*other_b].position.distance(store.position)));
        links.extend(others.into_iter().take(LINKED).map(|other| (index.min(other), index.max(other))));
    }
    let mut groups = Groups::new(stores.len());
    for &(from, to) in &links {
        groups.join(from, to);
    }
    let mut pairs: Vec<(usize, usize)> = (0..stores.len()).flat_map(|from| (from + 1..stores.len()).map(move |to| (from, to))).collect();
    pairs.sort_by(|pair_a, pair_b| distance(*pair_a).total_cmp(&distance(*pair_b)));
    for (from, to) in pairs {
        if groups.join(from, to) {
            links.push((from, to));
        }
    }
    links.sort_unstable();
    links.dedup();
    links
}

/// Which stores are joined by links already: each store points towards another of its group,
/// and the one that points to itself stands for the group (a disjoint-set forest).
struct Groups {
    parent: Vec<usize>,
}

impl Groups {
    fn new(count: usize) -> Groups {
        Groups { parent: (0..count).collect() }
    }

    /// The store that stands for the group of `store`.
    fn head(&mut self, store: usize) -> usize {
        let mut head = store;
        while self.parent[head] != head {
            head = self.parent[head];
        }
        // every store on the way now points straight at it
        let mut on_the_way = store;
        while self.parent[on_the_way] != head {
            let next = self.parent[on_the_way];
            self.parent[on_the_way] = head;
            on_the_way = next;
        }
        head
    }

    /// Joins the groups of two stores; false if they were one already.
    fn join(&mut self, store_a: usize, store_b: usize) -> bool {
        let (head_a, head_b) = (self.head(store_a), self.head(store_b));
        self.parent[head_a] = head_b;
        head_a != head_b
    }
}

/// The store nearest to the point `at` of the screen, within `reach` pixels.
pub(super) fn at(stores: &[Store], view: &View, at: Vec2, reach: f32) -> Option<usize> {
    let distance = |store: &Store| view.to_screen(store.position).distance(at);
    (0..stores.len()).filter(|index| distance(&stores[*index]) < reach).min_by(|index_a, index_b| distance(&stores[*index_a]).total_cmp(&distance(&stores[*index_b])))
}

/// The radius of the stores' hexagons at a scale (pixels per metre).
fn node_radius(pixels_per_metre: f32) -> f32 {
    let (low, high) = NODE_SCALES;
    // (evenly from zoom step to zoom step)
    let share = ((pixels_per_metre / low).ln() / (high / low).ln()).clamp(0.0, 1.0);
    NODE_RADII.0 + (NODE_RADII.1 - NODE_RADII.0) * share
}

fn faded(color: Color, alpha: f32) -> Color {
    Color { a: color.a * alpha, ..color }
}

/// A hexagon standing on its corner, glowing.
fn node(at: Vec2, radius: f32, color: Color) {
    /// Degrees: macroquad's polygons start with a corner to the right.
    const ON_CORNER: f32 = 90.0;
    for (scale, strength) in GLOWS {
        draw_poly(at.x, at.y, 6, radius * scale, ON_CORNER, faded(color, strength));
    }
    draw_poly(at.x, at.y, 6, radius, ON_CORNER, NODE_FILL);
    draw_poly_lines(at.x, at.y, 6, radius, ON_CORNER, (radius * 0.28).max(1.2), color);
    draw_poly(at.x, at.y, 6, radius * 0.36, ON_CORNER, color);
}

/// The rings spreading from a node.
fn rings(at: Vec2, radius: f32, color: Color) {
    for ring in 0..RINGS {
        let share = (get_time() as f32 * RING_RATE + ring as f32 / RINGS as f32).fract();
        draw_poly_lines(at.x, at.y, 6, radius + share * RING_REACH, 90.0, 1.5, faded(color, (1.0 - share) * 0.7));
    }
}

/// A point of the beam from `start` to `end`, `share` of the way along it.
fn beam_point(start: Vec2, end: Vec2, share: f32) -> Vec2 {
    let side = (end - start).perp() * BULGE * if end.x > start.x { -1.0 } else { 1.0 };
    let bulge = 4.0 * share * (1.0 - share);
    start.lerp(end, share) + side * bulge
}

impl StoreMap {
    /// Draws the network in the `view`.
    pub(super) fn draw_network(&self, hud: &mut Hud, stores: &[Store], view: &View) {
        let on_screen: Vec<Vec2> = stores.iter().map(|store| view.to_screen(store.position)).collect();
        for (from, to) in &self.links {
            if let Some((start, end)) = clip(on_screen[*from], on_screen[*to], view.area) {
                draw_line(start.x, start.y, end.x, end.y, 1.2, LINK_COLOR);
            }
        }
        if let Some(picked) = self.picked {
            self.draw_beam(on_screen[self.from], on_screen[picked]);
        }
        let radius = node_radius(view.pixels_per_metre);
        let special = [Some(self.from), self.pointed, self.picked];
        for (store, at) in on_screen.iter().enumerate() {
            if view.shows(*at, radius * BIG_NODE) && !special.contains(&Some(store)) {
                node(*at, radius, GREEN);
            }
        }
        if let Some(pointed) = self.pointed {
            node(on_screen[pointed], radius * BIG_NODE, PALE);
        }
        if let Some(picked) = self.picked {
            rings(on_screen[picked], radius, GREEN);
            node(on_screen[picked], radius * BIG_NODE, PALE);
        }
        rings(on_screen[self.from], radius, AMBER);
        node(on_screen[self.from], radius * BIG_NODE, AMBER);
        self.draw_names(hud, stores, view, radius);
    }

    /// The beam to the store picked, with its pulses; when leaping, one bright pulse.
    fn draw_beam(&self, start: Vec2, end: Vec2) {
        let points: Vec<Vec2> = (0..=BEAM_PIECES).map(|piece| beam_point(start, end, piece as f32 / BEAM_PIECES as f32)).collect();
        for (thickness, alpha) in [(9.0, 0.08), (4.5, 0.2), (1.6, 0.9)] {
            for pair in points.windows(2) {
                draw_line(pair[0].x, pair[0].y, pair[1].x, pair[1].y, thickness, faded(GREEN, alpha));
            }
        }
        for pulse in 0..PULSES {
            let share = (get_time() as f32 * PULSE_RATE + pulse as f32 / PULSES as f32).fract();
            let at = beam_point(start, end, share);
            draw_circle(at.x, at.y, PULSE_SIZE * 2.2, faded(GREEN, 0.25));
            draw_circle(at.x, at.y, PULSE_SIZE, WHITE);
        }
        if let Some(elapsed) = self.leaping {
            // (a trail of discs, the leader the biggest)
            for step in 0..14 {
                let share = (elapsed / LEAP_TIME * 1.3 - step as f32 * 0.018).clamp(0.0, 1.0);
                let at = beam_point(start, end, share);
                draw_circle(at.x, at.y, 15.0 - step as f32, faded(if step == 0 { WHITE } else { PALE }, 0.5 / (1.0 + step as f32 * 0.3)));
            }
        }
    }

    /// The addresses: those of the stores picked, pointed at and left from, then as many of the
    /// others as there is room for.
    fn draw_names(&self, hud: &mut Hud, stores: &[Store], view: &View, radius: f32) {
        let mut occupied = Occupied::default();
        for area in super::panels::areas(self.towns.len(), self.picked.is_some()) {
            // (rows of text as high as a name fill the panel)
            for row in 0..(area.h / NAME_SIZE).ceil() as usize {
                occupied.reserve_box(Rect::new(area.x, area.y + row as f32 * NAME_SIZE, area.w, NAME_SIZE));
            }
        }
        let panels = occupied.clone();
        for store in stores {
            let at = view.to_screen(store.position);
            occupied.reserve(at, at, radius);
        }
        // (from further up the towns are named, not the stores)
        let close = view.pixels_per_metre >= NAMES_SCALE;
        let special = [(self.picked, PALE), (self.pointed, PALE), (close.then_some(self.from), AMBER)];
        let mut named = Vec::new();
        for (store, color) in special.into_iter().filter_map(|(store, color)| Some((store?, color))) {
            if !named.contains(&store) {
                named.push(store);
                let at = view.to_screen(stores[store].position);
                // (over other stores, rather than not at all)
                let style = (POINTED_NAME_SIZE, color);
                let name = hud.place_name(&stores[store].address, at, radius * BIG_NODE, style, view, &mut occupied);
                if let Some(name) = name.or_else(|| hud.place_name(&stores[store].address, at, radius * BIG_NODE, style, view, &mut panels.clone())) {
                    hud.neon(&name.text, name.start.x, name.start.y, name.size, name.color);
                }
            }
        }
        if !close {
            return self.draw_town_names(hud, view, &mut occupied);
        }
        for (_, store) in stores.iter().enumerate().filter(|(index, _)| !named.contains(index)) {
            let at = view.to_screen(store.position);
            if view.shows(at, 0.0)
                && let Some(name) = hud.place_name(&store.address, at, radius, (NAME_SIZE, NAME_COLOR), view, &mut occupied)
            {
                hud.text(&name.text, name.start.x, name.start.y, name.size, name.color);
            }
        }
    }

    /// From further up, the names of the towns over their stores.
    fn draw_town_names(&self, hud: &mut Hud, view: &View, occupied: &mut Occupied) {
        for town in &self.towns {
            let (low, high) = (view.to_screen(town.low), view.to_screen(town.high));
            let at = (low + high) * 0.5;
            let reach = (high - low).max_element() * 0.5;
            if view.shows(at, 0.0)
                && let Some(name) = hud.place_name(&town.name, at, reach, (POINTED_NAME_SIZE, GREEN), view, occupied)
            {
                hud.neon(&name.text, name.start.x, name.start.y, name.size, name.color);
            }
        }
    }
}

/// The corners of a circle of `count` ticks of `length` round `centre`, turned by `turn` (radians):
/// the frame round the store in the panel.
pub(super) fn dial(centre: Vec2, radius: f32, (count, length): (usize, f32), turn: f32, color: Color) {
    for tick in 0..count {
        let direction = Vec2::from_angle(turn + tick as f32 / count as f32 * TAU);
        let (start, end) = (centre + direction * radius, centre + direction * (radius + length));
        draw_line(start.x, start.y, end.x, end.y, 2.0, color);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn neighbours_are_linked_once() {
        let stores: Vec<Store> = [0.0, 100.0, 250.0, 900.0].map(|x| Store::for_tests("Koszalin", vec2(x, 0.0))).into();
        assert_eq!(links(&stores), [(0, 1), (0, 2), (1, 2), (1, 3), (2, 3)]);
    }

    #[test]
    fn groups_apart_are_joined_by_their_shortest_link() {
        // two towns of three stores, the second with one more beyond it
        let places = [(0.0, 0.0), (100.0, 0.0), (50.0, 80.0), (5000.0, 0.0), (5100.0, 0.0), (5050.0, 80.0), (9000.0, 0.0)];
        let stores: Vec<Store> = places.map(|(x, y)| Store::for_tests("Koszalin", vec2(x, y))).into();
        let nearest = [(0, 1), (0, 2), (1, 2), (3, 4), (3, 5), (4, 5), (4, 6), (5, 6)];
        let mut expected = nearest.to_vec();
        expected.push((1, 3));
        expected.sort_unstable();
        assert_eq!(links(&stores), expected, "the towns joined once, by their nearest stores");
    }

    #[test]
    fn the_beam_runs_from_store_to_store() {
        let (start, end) = (vec2(10.0, 20.0), vec2(300.0, 90.0));
        assert_eq!(beam_point(start, end, 0.0), start);
        assert_eq!(beam_point(start, end, 1.0), end);
        assert!(beam_point(start, end, 0.5).y < 55.0, "it bulges upwards");
        assert!(beam_point(end, start, 0.5).y < 55.0, "either way");
    }
}
