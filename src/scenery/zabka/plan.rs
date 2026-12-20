//! How a store is laid out inside. The plan is made in the room's own frame: `x` along the front
//! from the door, growing towards the side the counter is on (so half of the stores are the
//! mirror images of the others), and `y` from the front into the store. The way from the door
//! to the portal on the back wall is kept clear.

use super::portal::{RING_FROM_WALL, RING_HEIGHT};
use super::{Color, Spot, Store, DOOR_HALF_WIDTH};
use crate::render::to_3d;
use crate::world::indoor::{CellGrid, Frame, Interior, Storey};
use crate::world::Barrier;
use macroquad::math::{Mat4, Vec2, Vec4};

/// The room is this much wider than the front at least and at most, m, within these limits; it is
/// this deep.
const WIDER: (f32, f32) = (0.2, 2.4);
const WIDTHS: (f32, f32) = (7.6, 11.4);
const DEPTHS: (f32, f32) = (9.4, 14.0);
/// The room reaches this far from the door at least, on the side without the counter and on the
/// side with it, m.
const MIN_NEAR: f32 = 1.9;
const MIN_FAR: f32 = 4.5;
/// The ceiling's height, m, and the roof's over it.
pub(super) const CEILING: f32 = 3.1;
const ROOF_OVER_CEILING: f32 = 0.4;
/// The counter: how far its front stands from the wall behind it, where it starts from the
/// front and how long it is, m.
pub(super) const COUNTER_FROM_WALL: f32 = 2.5;
const COUNTER_START: f32 = 0.6;
const COUNTER_LENGTHS: (f32, f32) = (3.4, 4.8);
/// The shop assistant stands this far from the wall behind the counter, this share of the
/// counter's length along it.
const ASSISTANT_FROM_WALL: f32 = 1.2;
const ASSISTANT_SHARE: f32 = 0.42;
/// Either side of the portal the back wall is kept free this far, m; the middle of its pad is
/// this far from the wall.
pub(super) const PORTAL_HALF_WIDTH: f32 = 1.3;
pub(super) const PAD_FROM_WALL: f32 = 1.45;
/// The way from the door to the portal is this wide (half), m.
const WAY_HALF_WIDTH: f32 = 1.1;
/// Aisles between shelves are this wide, m.
const AISLE: f32 = 1.15;
/// Fridges and shelves: how deep and how high they are, m.
pub(super) const FRIDGE_DEPTH: f32 = 0.75;
const FRIDGE_TOP: f32 = 2.35;
const WALL_RACK_DEPTH: f32 = 0.5;
const WALL_RACK_TOP: f32 = 2.1;
const GONDOLA_DEPTH: f32 = 0.9;
const GONDOLA_TOPS: (f32, f32) = (1.35, 1.65);
/// Shelves shorter than this are left out, m.
const MIN_RACK: f32 = 1.0;
/// The corner by the window, on the side without the counter: from the front, how deep it is, and
/// how wide it must be for something to stand there, m.
const CORNER_DEPTH: f32 = 0.75;
const CORNER_MARGIN: f32 = 0.12;
const MIN_CORNER: f32 = 1.1;
/// The share of stores whose shelves run across the room rather than into it.
const CROSSWISE_SHARE: f32 = 0.4;

/// A rectangle of the plan (see the module's frame).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Patch {
    pub low: Vec2,
    pub high: Vec2,
}

impl Patch {
    fn new(x: (f32, f32), y: (f32, f32)) -> Patch {
        Patch { low: Vec2::new(x.0, y.0), high: Vec2::new(x.1, y.1) }
    }

    pub fn size(&self) -> Vec2 {
        self.high - self.low
    }
}

/// What a rack holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Goods {
    /// behind the fridges' glass doors
    Drinks,
    /// sandwiches, dairy and ready meals, in open chillers
    Chilled,
    Bread,
    Snacks,
    Sweets,
    Household,
}

/// The kinds that stand on the shelves in the middle.
const SHELVED: [Goods; 4] = [Goods::Snacks, Goods::Sweets, Goods::Household, Goods::Snacks];

/// Shelves along the line from `start` to `end` (their back), open towards `out` (unit).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Rack {
    pub start: Vec2,
    pub end: Vec2,
    pub out: Vec2,
    pub depth: f32,
    pub top: f32,
    pub goods: Goods,
    /// a random number of its own (0..1)
    pub seed: f32,
}

/// What stands in the corner by the window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Corner {
    /// a bar with stools to eat at
    Seats,
    IceCream,
    Newspapers,
    ParcelLockers,
}

/// The colours of a store.
pub(super) struct Look {
    pub wall: Color,
    /// the band round the walls over the shelves
    pub band: Color,
    /// the two colours of the floor's tiles
    pub floor: [Color; 2],
    pub ceiling: Color,
    pub counter: Color,
    pub worktop: Color,
    /// the racks' frames
    pub frame: Color,
}

const LOOKS: [Look; 4] = [
    // white and green
    Look { wall: [226, 230, 222], band: [0, 134, 62], floor: [[198, 200, 198], [188, 191, 189]], ceiling: [240, 240, 236], counter: [232, 234, 228], worktop: [92, 96, 94], frame: [206, 208, 204] },
    // graphite
    Look { wall: [116, 122, 122], band: [48, 54, 54], floor: [[150, 152, 154], [140, 142, 145]], ceiling: [78, 82, 84], counter: [60, 66, 66], worktop: [176, 140, 98], frame: [66, 70, 72] },
    // oak
    Look { wall: [222, 212, 190], band: [176, 134, 88], floor: [[196, 186, 168], [186, 176, 158]], ceiling: [232, 226, 214], counter: [184, 142, 96], worktop: [54, 58, 56], frame: [84, 80, 74] },
    // an older one: cream, with a checkered floor
    Look { wall: [236, 230, 206], band: [42, 150, 74], floor: [[222, 218, 204], [158, 186, 160]], ceiling: [238, 236, 226], counter: [42, 150, 74], worktop: [222, 222, 214], frame: [224, 222, 212] },
];

/// A store's plan.
pub(super) struct Plan {
    /// the middle of the doorway, `axis` towards the counter's side, `across` into the store
    pub frame: Frame,
    /// how far the room reaches from the door: away from the counter, towards it, and in, m
    pub near: f32,
    pub far: f32,
    pub depth: f32,
    /// how far the shop front reaches from the door, on the same two sides, m
    pub front_near: f32,
    pub front_far: f32,
    /// the counter and the room behind it
    pub counter: Patch,
    pub racks: Vec<Rack>,
    pub corner: Option<(Patch, Corner)>,
    pub look: &'static Look,
}

/// `share` (0..1) of the way through a range.
fn between(range: (f32, f32), share: f32) -> f32 {
    range.0 + (range.1 - range.0) * share
}

impl Plan {
    pub fn new(store: &Store) -> Plan {
        let front = &store.front;
        // the counter goes where the front has more room beside the door
        let towards_after = if (front.after - front.before).abs() < 0.5 { store.chance(40) < 0.5 } else { front.after > front.before };
        let (front_near, front_far) = if towards_after { (front.before, front.after) } else { (front.after, front.before) };
        let width = (front_near + front_far + between(WIDER, store.chance(41))).clamp(WIDTHS.0, WIDTHS.1).max(front_near + front_far);
        let spare = width - front_near - front_far;
        let near = (front_near + spare * store.chance(42)).max(MIN_NEAR);
        let far = (width - near).max(MIN_FAR).max(front_far);
        let depth = between(DEPTHS, store.chance(43));
        let frame = Frame { centre: front.threshold_inside().centre, axis: if towards_after { front.along } else { -front.along }, across: -front.out };
        let counter_end = COUNTER_START + between(COUNTER_LENGTHS, store.chance(44));
        let counter = Patch::new((far - COUNTER_FROM_WALL, far), (COUNTER_START, counter_end));
        let corner = Patch::new((-near + CORNER_MARGIN, -WAY_HALF_WIDTH), (CORNER_MARGIN, CORNER_DEPTH));
        let corner = (corner.size().x >= MIN_CORNER).then(|| (corner, crate::world::pick(&[Corner::Seats, Corner::IceCream, Corner::Newspapers, Corner::ParcelLockers], store.chance(45))));
        let mut plan = Plan { frame, near, far, depth, front_near, front_far, counter, racks: Vec::new(), corner, look: &LOOKS[(store.chance(46) * LOOKS.len() as f32) as usize % LOOKS.len()] };
        plan.line_walls(store);
        let gondola_top = between(GONDOLA_TOPS, store.chance(47));
        let back = depth - FRIDGE_DEPTH - AISLE;
        let crosswise = store.chance(48) < CROSSWISE_SHARE;
        // on either side of the way to the portal
        plan.fill(Patch::new((WAY_HALF_WIDTH, far - WALL_RACK_DEPTH - AISLE), (counter_end + AISLE, back)), crosswise, gondola_top, store);
        plan.fill(Patch::new((-near + WALL_RACK_DEPTH + AISLE, -WAY_HALF_WIDTH), (CORNER_DEPTH + AISLE, back)), crosswise, gondola_top, store);
        plan
    }

    /// Fridges along the back wall on both sides of the portal, chillers and shelves along the side walls.
    fn line_walls(&mut self, store: &Store) {
        let (near, far, depth) = (self.near, self.far, self.depth);
        let back = depth - FRIDGE_DEPTH;
        let mut add = |start: Vec2, end: Vec2, out: Vec2, rack_depth: f32, top: f32, goods: Goods| {
            if start.distance(end) >= MIN_RACK * 0.6 {
                let seed = store.chance(50 + self.racks.len() as u32);
                self.racks.push(Rack { start, end, out, depth: rack_depth, top, goods, seed });
            }
        };
        add(Vec2::new(PORTAL_HALF_WIDTH, depth), Vec2::new(far, depth), Vec2::NEG_Y, FRIDGE_DEPTH, FRIDGE_TOP, Goods::Drinks);
        add(Vec2::new(-near, depth), Vec2::new(-PORTAL_HALF_WIDTH, depth), Vec2::NEG_Y, FRIDGE_DEPTH, FRIDGE_TOP, Goods::Drinks);
        // the side away from the counter: chilled food, then bread or snacks
        let first = if self.corner.is_some() { CORNER_DEPTH + AISLE * 0.5 } else { CORNER_DEPTH };
        let chilled = between((0.4, 0.75), store.chance(49));
        let change = first + (back - first) * chilled;
        add(Vec2::new(-near, first), Vec2::new(-near, change), Vec2::X, WALL_RACK_DEPTH, WALL_RACK_TOP, Goods::Chilled);
        add(Vec2::new(-near, change), Vec2::new(-near, back), Vec2::X, WALL_RACK_DEPTH, WALL_RACK_TOP, if store.chance(39) < 0.5 { Goods::Bread } else { Goods::Snacks });
        add(Vec2::new(far, self.counter.high.y), Vec2::new(far, back), Vec2::NEG_X, WALL_RACK_DEPTH, WALL_RACK_TOP, if store.chance(38) < 0.5 { Goods::Household } else { Goods::Sweets });
    }

    /// Fills `patch` with two-sided shelves, as many as fit with aisles between them.
    fn fill(&mut self, patch: Patch, crosswise: bool, top: f32, store: &Store) {
        // (worked out as if they ran into the room, then turned)
        let turn = |point: Vec2| if crosswise { Vec2::new(point.y, point.x) } else { point };
        let (low, high) = (turn(patch.low), turn(patch.high));
        let size = high - low;
        if size.x < GONDOLA_DEPTH || size.y < MIN_RACK {
            return;
        }
        let count = ((size.x + AISLE) / (GONDOLA_DEPTH + AISLE)).floor().max(1.0) as usize;
        let pitch = size.x / count as f32;
        for index in 0..count {
            let middle = low.x + pitch * (index as f32 + 0.5);
            for side in [-1.0, 1.0] {
                let seed = store.chance(60 + self.racks.len() as u32);
                self.racks.push(Rack {
                    start: turn(Vec2::new(middle, low.y)),
                    end: turn(Vec2::new(middle, high.y)),
                    out: turn(Vec2::new(side, 0.0)),
                    depth: GONDOLA_DEPTH * 0.5,
                    top,
                    goods: crate::world::pick(&SHELVED, seed),
                    seed,
                });
            }
        }
    }

    /// The room's corners, in the coordinates of the world.
    pub fn outline(&self) -> Vec<Vec2> {
        [(-self.near, 0.0), (self.far, 0.0), (self.far, self.depth), (-self.near, self.depth)].iter().map(|(x, y)| self.frame.point(*x, *y)).collect()
    }

    /// The middle of the portal's pad, facing the door.
    pub fn portal(&self) -> Spot {
        let out = -self.frame.across;
        Spot { position: self.frame.point(0.0, self.depth - PAD_FROM_WALL), heading: out.y.atan2(out.x) }
    }

    /// Puts something in the plane of x and y into the portal's ring, in a store with its floor at
    /// `floor`.
    pub fn portal_ring(&self, floor: f32) -> Mat4 {
        let middle = to_3d(self.frame.point(0.0, self.depth - RING_FROM_WALL), floor + RING_HEIGHT);
        Mat4::from_cols(to_3d(self.frame.axis, 0.0).extend(0.0), Vec4::Y, to_3d(-self.frame.across, 0.0).extend(0.0), middle.extend(1.0))
    }

    /// The shop assistant's place behind the counter, facing the customers.
    pub fn assistant(&self) -> Spot {
        let towards = -self.frame.axis;
        let along = self.counter.low.y + self.counter.size().y * ASSISTANT_SHARE;
        Spot { position: self.frame.point(self.far - ASSISTANT_FROM_WALL, along), heading: towards.y.atan2(towards.x) }
    }

    /// The store's interior for the world, its floor at `floor`, with `barriers` whose heights are
    /// above the floor: a single storey of one cell.
    pub fn interior(&self, floor: f32, barriers: Vec<Barrier>) -> Interior {
        let grid = CellGrid { frame: self.frame, origin: Vec2::new(-self.near, 0.0), cell: self.depth.max(self.near + self.far), columns: 1, rows: 1 };
        let storey = Storey { floor, has_floor: vec![true], ceiling: vec![floor + CEILING] };
        let barriers = barriers.into_iter().map(|barrier| Barrier { bottom: barrier.bottom + floor, top: barrier.top + floor, ..barrier }).collect();
        Interior::new(vec![self.outline()], grid, vec![storey], vec![floor + CEILING + ROOF_OVER_CEILING], Vec::new(), barriers)
    }
}

// (the way past the door is at least as wide as the door)
const _: () = assert!(WAY_HALF_WIDTH > DOOR_HALF_WIDTH);
