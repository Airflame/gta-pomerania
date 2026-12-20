//! A store's front, outside: a box standing a little off the wall of its building, with the lit
//! shop windows and their posters, the sliding door, the green fascia with the name, the sign
//! sticking out over the pavement, and the landing before the door. Heights are above the
//! store's floor.

use super::emblem::emblem;
use super::{Color, Store, DOOR_HALF_WIDTH, DOOR_TOP, GRAPHITE, GREEN, NEON_GREEN, WHITE};
use crate::geometry::hash01;
use crate::render::{shade, to_3d, Light, MeshBuilder, MATERIAL_GLOW, MATERIAL_POOL};
use crate::scenery::landing::Landing;
use crate::scenery::lettering::lettering;
use crate::scenery::shapes::{neon_beam, oriented_box, oriented_box_walls};
use crate::terrain;
use crate::world::indoor::Ramp;
use crate::world::locations::Threshold;
use crate::world::{pick, Chunks, OUTDOOR_SOLE_LIFT};
use macroquad::math::{Vec2, Vec3};

/// The front reaches this far out of the wall, and this far into it, m.
const DEPTH: f32 = 0.35;
const INTO_WALL: f32 = 0.25;
/// The panes stand this far out of the wall, m.
const PANE_DEPTH: f32 = 0.22;
/// The floor is this far above the highest ground before the front, m: level with the pavement
/// drawn over it (see `road_style`), with the ground sampled this far apart up to this far out.
const FLOOR_ABOVE_GROUND: f32 = 0.38;
const GROUND_SAMPLE_SPACING: f32 = 1.0;
const GROUND_SAMPLED_OUT: f32 = 2.0;
/// The front and the landing reach this far under the lowest ground along them, m.
const SINK: f32 = 0.5;
/// The windows stand on a plinth this high; over them the fascia runs between these heights, and
/// sticks out this much further than the rest, m.
const PLINTH_TOP: f32 = 0.4;
const FASCIA: (f32, f32) = (2.62, 3.5);
const FASCIA_OVERHANG: f32 = 0.12;
/// The faces of the signs are lit: their colour at the foot of the fascia (green at its top), and
/// how far they stand off what they are on, m.
const FASCIA_LOW: Color = [0, 104, 48];
const LIT_FACE_OUT: f32 = 0.006;
/// Pillars at the ends and beside the door, and the bars between panes (half their width); panes
/// are about this wide, m.
const PILLAR_WIDTH: f32 = 0.16;
const BAR_HALF_WIDTH: f32 = 0.035;
const PANE_WIDTH: f32 = 1.5;
/// The letters of the name, m high.
const LETTER_HEIGHT: f32 = 0.5;
/// The emblem before the name: half its size, and the room it takes from the name's, m.
const EMBLEM_HALF_SIZE: f32 = 0.27;
const EMBLEM_ROOM: f32 = 1.1;
/// The windows, lit by the store behind them: at their foot and at their top.
const PANE_LOW: Color = [150, 168, 140];
const PANE_HIGH: Color = [255, 248, 222];
/// The doors: the glass, and the stripe across it between these heights, m.
const DOOR_LOW: Color = [176, 190, 168];
const DOOR_STRIPE: (f32, f32) = (1.05, 1.2);
/// Posters fill this share of a pane's width, between these heights (m); on this share of the
/// panes.
const POSTER_WIDTH: f32 = 0.72;
const POSTER: (f32, f32) = (0.95, 1.95);
const POSTER_SHARE: f32 = 0.6;
const POSTER_COLORS: [Color; 5] = [[0, 120, 58], [238, 176, 22], [206, 52, 44], [38, 94, 168], [242, 240, 228]];
const POSTER_WORDS: [&str; 8] = ["HOT DOG", "KAWA", "PROMOCJA", "2 ZA 1", "OD 6 DO 23", "PANINI", "LODY", "PACZKI"];
const POSTER_LETTER_HEIGHT: f32 = 0.16;
/// Posters and stripes stand this far before their pane, m.
const POSTER_LIFT: f32 = 0.015;
/// The sign over the pavement: from and to this far out of the wall, between these heights,
/// half its thickness, m.
const BLADE: (f32, f32) = (0.55, 1.35);
const BLADE_HEIGHTS: (f32, f32) = (2.7, 3.5);
const BLADE_HALF_THICKNESS: f32 = 0.07;
/// The landing before the door: how far it reaches beyond the doorway either side and out, m.
const LANDING_OVERHANG: f32 = 0.35;
const LANDING_DEPTH: f32 = 1.2;
const LANDING_COLOR: Color = [150, 150, 152];
/// The doormat: how far out it lies from and to, m, and how far above the landing.
const DOORMAT: (f32, f32) = (0.06, 0.55);
const DOORMAT_LIFT: f32 = 0.012;
/// The litter bin by the end of the front: half its size and its height, how far out it stands,
/// and the room there must be between it and the door, m.
const BIN_HALF_SIZE: f32 = 0.17;
const BIN_HEIGHT: f32 = 0.95;
const BIN_OUT: f32 = 0.65;
const BIN_CLEARANCE: f32 = 2.1;
/// The light of the windows on the pavement: how far out of them it shines from and how high,
/// m, down this much per metre out, its brightness, range (m) and cone (radians).
const WINDOW_LIGHT: Color = [255, 240, 205];
const WINDOW_LIGHT_OUT: f32 = 0.3;
const WINDOW_LIGHT_HEIGHT: f32 = 2.3;
const WINDOW_LIGHT_DIP: f32 = 0.9;
const WINDOW_LIGHT_BRIGHTNESS: f32 = 1.3;
const WINDOW_LIGHT_RANGE: f32 = 9.0;
const WINDOW_LIGHT_CONE: f32 = 1.3;
/// Its pool on the ground further off: how far out its middle is, how far it reaches out (m),
/// and its colour.
const POOL_OUT: f32 = 1.6;
const POOL_REACH: f32 = 2.2;
const POOL_LIFT: f32 = 0.05;
const POOL_COLOR: Color = [52, 58, 40];

/// Where a store's front stands: round its door, on a wall.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Front {
    /// the middle of the doorway, on the wall
    pub door: Vec2,
    /// along the wall, and out of it (units; `out` is `out_normal` of a wall running `along`)
    pub along: Vec2,
    pub out: Vec2,
    /// how far the front reaches from the middle of the door, back and on along the wall, m
    pub before: f32,
    pub after: f32,
    /// the height of the store's floor, m (absolute)
    pub floor: f32,
}

/// The parts of a front being built: points and boxes given along the wall from the door and out
/// of the wall.
struct Builder<'a> {
    front: &'a Front,
    mesh: MeshBuilder,
    glow: MeshBuilder,
}

impl Front {
    pub fn new(door: Vec2, along: Vec2, out: Vec2, before: f32, after: f32) -> Front {
        let mut front = Front { door, along, out, before, after, floor: 0.0 };
        front.floor = front.ground_along(f32::max) + FLOOR_ABOVE_GROUND;
        front
    }

    /// The point `along` the wall from the door and `out` of the wall, m.
    fn point(&self, along: f32, out: f32) -> Vec2 {
        self.door + self.along * along + self.out * out
    }

    /// The highest or the lowest (`choose`) ground before the front, m.
    fn ground_along(&self, choose: fn(f32, f32) -> f32) -> f32 {
        let columns = ((self.before + self.after) / GROUND_SAMPLE_SPACING).ceil() as usize;
        let rows = (GROUND_SAMPLED_OUT / GROUND_SAMPLE_SPACING) as usize;
        let heights = (0..=columns).flat_map(|column| (0..=rows).map(move |row| (column, row))).map(|(column, row)| {
            let along = -self.before + (self.before + self.after) * column as f32 / columns as f32;
            terrain::height(self.point(along, row as f32 * GROUND_SAMPLE_SPACING))
        });
        heights.reduce(choose).unwrap_or(0.0)
    }

    /// The ground's surface as drawn (pavements and all), above the floor, m.
    fn pavement(&self, point: Vec2) -> f32 {
        terrain::height(point) + OUTDOOR_SOLE_LIFT - self.floor
    }

    /// The doorway from outside and from inside: in one place, as the inside stands behind the
    /// front in the coordinates of the world (outside people are drawn above the height they
    /// walk at, see `OUTDOOR_SOLE_LIFT`).
    pub fn threshold_outside(&self) -> Threshold {
        Threshold { floor: self.floor - OUTDOOR_SOLE_LIFT, ..self.threshold_inside() }
    }

    pub fn threshold_inside(&self) -> Threshold {
        Threshold { centre: self.point(0.0, DEPTH), out: self.out, half_width: DOOR_HALF_WIDTH, floor: self.floor }
    }

    /// Does the front (and what may not hang before it) cover `point` by the wall it is on,
    /// `margin` m past its ends too?
    pub fn covers(&self, point: Vec2, margin: f32) -> bool {
        /// Points this near the wall's line are by the wall, m.
        const BY_WALL: f32 = 2.0;
        let offset = point - self.door;
        let along = offset.dot(self.along);
        offset.dot(self.out).abs() < BY_WALL && along > -self.before - margin && along < self.after + margin
    }

    /// Is the front, or part of it, on the wall from `start` to `end`? (A straight wall may be in
    /// several pieces on the map.)
    pub fn is_on(&self, start: Vec2, end: Vec2) -> bool {
        /// Both ends of such a wall are this near the front's line, m.
        const ON_LINE: f32 = 0.3;
        let (start, end) = (start - self.door, end - self.door);
        let (from, to) = (start.dot(self.along), end.dot(self.along));
        start.dot(self.out).abs() < ON_LINE && end.dot(self.out).abs() < ON_LINE && from.min(to) < self.after && from.max(to) > -self.before
    }

    /// The front's middle along the wall from the door, and half its length, m.
    fn extent(&self) -> (f32, f32) {
        ((self.after - self.before) * 0.5, (self.before + self.after) * 0.5)
    }

    /// Where the litter bin stands along the wall from the door, m, if there is room for one.
    fn bin(&self) -> Option<f32> {
        let end = self.after - BIN_HALF_SIZE * 2.0;
        (end > BIN_CLEARANCE).then_some(end)
    }

    fn landing(&self) -> Landing {
        Landing { centre: self.point(0.0, DEPTH), out: self.out, half_width: DOOR_HALF_WIDTH + LANDING_OVERHANG, depth: LANDING_DEPTH, sink: SINK, color: LANDING_COLOR }
    }

    /// Adds the collision walls round the front and the ramps of the landing.
    pub fn collide(&self, walls: &mut Vec<(Vec2, Vec2)>, doorsteps: &mut Vec<Ramp>) {
        let (middle, half_length) = self.extent();
        oriented_box_walls(walls, self.point(middle, 0.0), self.along, half_length, DEPTH);
        if let Some(bin) = self.bin() {
            oriented_box_walls(walls, self.point(bin, BIN_OUT), self.along, BIN_HALF_SIZE, BIN_HALF_SIZE);
        }
        let mut ramps = Vec::new();
        self.landing().build(&mut MeshBuilder::new(), &mut ramps, &|point| self.pavement(point));
        // (people are drawn above the height they walk at)
        let base = self.floor - OUTDOOR_SOLE_LIFT;
        doorsteps.extend(ramps.into_iter().map(|ramp| Ramp { start_height: ramp.start_height + base, end_height: ramp.end_height + base, ..ramp }));
    }

    /// Adds the front to the chunk it stands in.
    pub fn build(&self, store: &Store, chunks: &mut Chunks) {
        let mut builder = Builder { front: self, mesh: MeshBuilder::new(), glow: MeshBuilder::new() };
        builder.shell();
        builder.windows(store);
        builder.door();
        builder.signs(store);
        builder.pavement();
        chunks.lifted(self.door, self.floor).append(&builder.mesh);
        chunks.glow_lifted(self.door, self.floor).append(&builder.glow);
    }
}

impl Builder<'_> {
    /// A box from `along.0` to `along.1` along the wall and from `out.0` to `out.1` out of it.
    fn block(&mut self, along: (f32, f32), out: (f32, f32), heights: (f32, f32), color: Color) {
        let front = self.front;
        let centre = front.point((along.0 + along.1) * 0.5, (out.0 + out.1) * 0.5);
        oriented_box(&mut self.mesh, centre, front.along, (along.1 - along.0) * 0.5, (out.1 - out.0) * 0.5, heights.0, heights.1, color, None);
    }

    /// An upright pane `out` of the wall facing the street, self-lit, from `low` at its foot to
    /// `high` at its top.
    fn pane(&mut self, along: (f32, f32), out: f32, heights: (f32, f32), low: Color, high: Color) {
        let (start, end) = (self.front.point(along.0, out), self.front.point(along.1, out));
        let corners = [to_3d(start, heights.0), to_3d(end, heights.0), to_3d(end, heights.1), to_3d(start, heights.1)];
        self.mesh.quad_with_corner_colors(corners, [low, low, high, high], MATERIAL_GLOW);
    }

    /// The box behind it all down into the ground, the plinth, the pillars and the fascia.
    fn shell(&mut self) {
        let front = self.front;
        let (start, end) = (-front.before, front.after);
        let foot = front.ground_along(f32::min) - front.floor - SINK;
        self.block((start, end), (-INTO_WALL, PANE_DEPTH - 0.02), (foot, FASCIA.1), GRAPHITE);
        for (from, to) in [(start, -DOOR_HALF_WIDTH), (DOOR_HALF_WIDTH, end)] {
            self.block((from, to), (0.0, DEPTH), (foot, PLINTH_TOP), GRAPHITE);
            for side in [from, to - PILLAR_WIDTH] {
                self.block((side, side + PILLAR_WIDTH), (0.0, DEPTH), (PLINTH_TOP, FASCIA.0), GRAPHITE);
            }
        }
        self.block((-DOOR_HALF_WIDTH, DOOR_HALF_WIDTH), (0.0, DEPTH), (foot, 0.0), LANDING_COLOR);
        let reach = DEPTH + FASCIA_OVERHANG;
        self.block((start, end), (-INTO_WALL, reach), FASCIA, GREEN);
        self.mesh.flat_quad(front.point(start, 0.0), front.point(end, 0.0), front.point(end, reach), front.point(start, reach), FASCIA.0, shade(GREEN, Vec3::NEG_Y));
        // (its face is lit from within)
        self.pane((start, end), reach + LIT_FACE_OUT, FASCIA, FASCIA_LOW, GREEN);
        // a tube of neon along the foot of the fascia
        let y = FASCIA.0 + 0.04;
        neon_beam(&mut self.mesh, to_3d(front.point(start, reach), y), to_3d(front.point(end, reach), y), 0.025, NEON_GREEN, false);
    }

    /// The panes on either side of the door, with posters on some of them.
    fn windows(&mut self, store: &Store) {
        let front = self.front;
        for (from, to) in [(-front.before + PILLAR_WIDTH, -DOOR_HALF_WIDTH - PILLAR_WIDTH), (DOOR_HALF_WIDTH + PILLAR_WIDTH, front.after - PILLAR_WIDTH)] {
            let length = to - from;
            if length < BAR_HALF_WIDTH * 4.0 {
                continue;
            }
            self.pane((from, to), PANE_DEPTH, (PLINTH_TOP, FASCIA.0), PANE_LOW, PANE_HIGH);
            let panes = (length / PANE_WIDTH).round().max(1.0) as usize;
            let width = length / panes as f32;
            for index in 0..panes {
                let start = from + width * index as f32;
                if index > 0 {
                    self.block((start - BAR_HALF_WIDTH, start + BAR_HALF_WIDTH), (PANE_DEPTH, DEPTH - 0.04), (PLINTH_TOP, FASCIA.0), GRAPHITE);
                }
                let seed = hash01(store.position.x + start, store.position.y, 31);
                if seed < POSTER_SHARE && width > 0.8 {
                    self.poster((start + width * 0.5, width * POSTER_WIDTH), seed / POSTER_SHARE);
                }
            }
            // the light of the store on the pavement
            let lamp = to_3d(front.point((from + to) * 0.5, DEPTH + WINDOW_LIGHT_OUT), WINDOW_LIGHT_HEIGHT);
            let aim = Vec3::new(front.out.x, -WINDOW_LIGHT_DIP, front.out.y);
            self.glow.light(Light::aimed(lamp, aim, WINDOW_LIGHT, WINDOW_LIGHT_BRIGHTNESS, WINDOW_LIGHT_RANGE, WINDOW_LIGHT_CONE).nearby());
        }
    }

    /// A poster in a window, `width` wide round `middle`, picked by `seed` (0..1).
    fn poster(&mut self, (middle, width): (f32, f32), seed: f32) {
        let color = pick(&POSTER_COLORS, seed);
        let word = pick(&POSTER_WORDS, (seed * 7.3).fract());
        let span = (middle - width * 0.5, middle + width * 0.5);
        let out = PANE_DEPTH + POSTER_LIFT;
        self.pane(span, out, POSTER, crate::world::scale_color(color, 0.8), color);
        let ink = if color[0] > 200 && color[1] > 200 { GREEN } else { WHITE };
        let front = self.front;
        // (the letters stand off the wall they are on, so they are put on one behind the poster)
        let behind = out - 0.1;
        let mut silent = MeshBuilder::new();
        lettering(&mut self.mesh, &mut silent, front.point(span.0, behind), front.point(span.1, behind), (POSTER.0 + POSTER.1) * 0.5, POSTER_LETTER_HEIGHT, word, ink);
    }

    /// The closed sliding door.
    fn door(&mut self) {
        let (left, right) = (-DOOR_HALF_WIDTH, DOOR_HALF_WIDTH);
        self.pane((left, right), PANE_DEPTH, (0.0, DOOR_TOP), DOOR_LOW, PANE_HIGH);
        self.pane((left, right), PANE_DEPTH + POSTER_LIFT, DOOR_STRIPE, GREEN, GREEN);
        for bar in [left + BAR_HALF_WIDTH, 0.0, right - BAR_HALF_WIDTH] {
            self.block((bar - BAR_HALF_WIDTH, bar + BAR_HALF_WIDTH), (PANE_DEPTH, DEPTH - 0.06), (0.0, DOOR_TOP), GRAPHITE);
        }
        self.block((left, right), (0.0, DEPTH), (DOOR_TOP, FASCIA.0), GRAPHITE);
    }

    /// The emblem and the name on the fascia, and the sign over the pavement.
    fn signs(&mut self, store: &Store) {
        let front = self.front;
        let (start, end) = (-front.before, front.after);
        let face = DEPTH + FASCIA_OVERHANG;
        let y = (FASCIA.0 + FASCIA.1) * 0.5;
        // (seen from the street the name reads towards the start of the wall: it begins by its end)
        let name_begins = end - EMBLEM_ROOM;
        lettering(&mut self.mesh, &mut self.glow, front.point(start, face - 0.08), front.point(name_begins, face - 0.08), y, LETTER_HEIGHT, "ŻABKA", WHITE);
        let right = Vec3::new(-front.along.x, 0.0, -front.along.y);
        emblem(&mut self.mesh, to_3d(front.point(end - EMBLEM_ROOM * 0.6, face + 0.02), y), right, EMBLEM_HALF_SIZE, WHITE, GREEN);
        let blade = if store.chance(32) < 0.5 { start + BLADE_HALF_THICKNESS } else { end - BLADE_HALF_THICKNESS };
        self.block((blade - 0.02, blade + 0.02), (0.0, BLADE.0), (BLADE_HEIGHTS.1 - 0.2, BLADE_HEIGHTS.1 - 0.14), GRAPHITE);
        let first = self.mesh.vertices.len();
        self.block((blade - BLADE_HALF_THICKNESS, blade + BLADE_HALF_THICKNESS), BLADE, BLADE_HEIGHTS, GREEN);
        self.mesh.mark_self_lit(first, GREEN);
        let middle = to_3d(front.point(blade, (BLADE.0 + BLADE.1) * 0.5), (BLADE_HEIGHTS.0 + BLADE_HEIGHTS.1) * 0.5);
        let (along, out) = (Vec3::new(front.along.x, 0.0, front.along.y), Vec3::new(front.out.x, 0.0, front.out.y));
        for side in [-1.0, 1.0] {
            emblem(&mut self.mesh, middle + along * (side * (BLADE_HALF_THICKNESS + 0.01)), out * side, EMBLEM_HALF_SIZE * 1.15, WHITE, GREEN);
        }
        let (low, high) = (to_3d(front.point(blade, BLADE.1), BLADE_HEIGHTS.0), to_3d(front.point(blade, BLADE.1), BLADE_HEIGHTS.1));
        neon_beam(&mut self.mesh, low, high, 0.03, NEON_GREEN, false);
    }

    /// The landing with its doormat, the bin, and the pool of light before the front.
    fn pavement(&mut self) {
        let front = self.front;
        front.landing().build(&mut self.mesh, &mut Vec::new(), &|point| front.pavement(point));
        let mat = DOOR_HALF_WIDTH * 0.8;
        self.mesh.flat_quad(front.point(-mat, DEPTH + DOORMAT.0), front.point(mat, DEPTH + DOORMAT.0), front.point(mat, DEPTH + DOORMAT.1), front.point(-mat, DEPTH + DOORMAT.1), DOORMAT_LIFT, GRAPHITE);
        if let Some(bin) = front.bin() {
            let foot = front.pavement(front.point(bin, BIN_OUT));
            let (along, out) = ((bin - BIN_HALF_SIZE, bin + BIN_HALF_SIZE), (BIN_OUT - BIN_HALF_SIZE, BIN_OUT + BIN_HALF_SIZE));
            self.block(along, out, (foot - SINK, foot + BIN_HEIGHT), GRAPHITE);
            self.block((along.0 - 0.02, along.1 + 0.02), (out.0 - 0.02, out.1 + 0.02), (foot + BIN_HEIGHT - 0.25, foot + BIN_HEIGHT - 0.15), GREEN);
        }
        let (middle, half_length) = front.extent();
        let pool = front.point(middle, DEPTH + POOL_OUT);
        let lift = front.pavement(pool).max(0.0) + POOL_LIFT;
        let (along, out) = (Vec3::new(front.along.x, 0.0, front.along.y), Vec3::new(front.out.x, 0.0, front.out.y));
        self.glow.glow_fan(to_3d(pool, lift), along * half_length, out * POOL_REACH, POOL_COLOR, MATERIAL_POOL);
    }
}
