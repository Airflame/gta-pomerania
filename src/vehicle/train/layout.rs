//! The inside of each kind of car in plan: its doors, seats, tables, screens and the driver's cab.
//! The models are built from it, and the player walks about in it.
//!
//! In the car's own frame, as its model: x along the car (towards the cab, if it has one), z to
//! the right seen that way; m, from the middle of the car. Points in plan are (x, z), and headings
//! run from +x towards +z.

use super::consist::{CarKind, COUPLING_GAP};
use macroquad::math::Vec2;
use std::f32::consts::{FRAC_PI_2, PI};

/// A seat for one: where the middle of its cushion is and which way it faces.
#[derive(Clone, Copy, Debug)]
pub struct Seat {
    pub position: Vec2,
    pub facing: f32,
}

/// A rectangle in plan.
#[derive(Clone, Copy, Debug)]
pub struct Block {
    pub min: Vec2,
    pub max: Vec2,
}

impl Block {
    /// The block between `from` and `to` along the car, and `inner` and `outer` from its middle on
    /// one `side` (-1 or 1).
    fn on_side(side: f32, (from, to): (f32, f32), (inner, outer): (f32, f32)) -> Block {
        let (first, second) = (side * inner, side * outer);
        Block { min: Vec2::new(from, first.min(second)), max: Vec2::new(to, first.max(second)) }
    }

    fn contains(&self, point: Vec2, margin: f32) -> bool {
        point.x > self.min.x - margin && point.x < self.max.x + margin && point.y > self.min.y - margin && point.y < self.max.y + margin
    }
}

/// The driver's cab: the wall behind it, and the driver's seat.
#[derive(Clone, Copy, Debug)]
pub struct Cab {
    pub wall: f32,
    pub seat: Vec2,
}

pub struct Layout {
    /// the floor's height above the rails
    pub floor: f32,
    /// the room for passengers reaches from here to here along the car, and this far either side
    pub from: f32,
    pub to: f32,
    pub half_width: f32,
    /// the middles of the doorways along the car, the same on both sides
    pub doors: Vec<f32>,
    /// whether a passage leads on into the next car behind (-x) and ahead (+x)
    pub passages: [bool; 2],
    pub seats: Vec<Seat>,
    pub tables: Vec<Block>,
    /// glass screens beside the doorways
    pub screens: Vec<Block>,
    pub cab: Option<Cab>,
    /// the seats as they stand in the way
    seat_blocks: Vec<Block>,
}

/// The floor of the cars, above the rails: standard and narrow gauge, m.
pub const FLOOR: f32 = 1.05;
pub const NARROW_FLOOR: f32 = 1.0;
/// Half the width inside: standard and narrow gauge, m.
const HALF_WIDTH: f32 = 1.33;
const NARROW_HALF_WIDTH: f32 = 1.1;
/// The end walls are this thick, m; a passage through them is this wide either side of the middle.
pub const END_WALL: f32 = 0.12;
pub const PASSAGE_HALF_WIDTH: f32 = 0.5;
/// Half the width of a doorway, and from its middle to the end of the room kept free by it, m.
pub const DOOR_HALF_WIDTH: f32 = 0.7;
const VESTIBULE_HALF_LENGTH: f32 = 0.95;
/// The cab's length behind the start of the nose, m.
const CAB_LENGTH: f32 = 1.5;
/// The driver sits this far ahead of the cab's wall, m.
const DRIVER_AHEAD: f32 = 0.75;

/// Seats: this wide, in pairs from the walls; from the back of the backrest to the front of the
/// cushion, and from the back to the cushion's middle, m.
pub const SEAT_WIDTH: f32 = 0.47;
pub const SEAT_DEPTH: f32 = 0.62;
const SEAT_MIDDLE: f32 = 0.38;
/// The length of a bay (two rows facing each other), and from row to row where they face the same
/// way, m.
const BAY_LENGTH: f32 = 1.95;
const ROW_PITCH: f32 = 0.95;
/// Where the rows that face the two ways meet, this much more room is left, for the tables, m.
const MEETING_ROOM: f32 = 0.55;
/// The tables: half their length along the car, and how far they reach from the wall, m.
const TABLE_HALF_LENGTH: f32 = 0.17;
const LONG_TABLE_HALF_LENGTH: f32 = 0.27;
const TABLE_WIDTH: f32 = 0.6;
/// The screens by the doors: how thick, and how near the middle of the car they reach, m.
const SCREEN_THICKNESS: f32 = 0.05;
const SCREEN_INNER: f32 = 0.5;
/// The benches along the sides of the narrow-gauge carriage: their depth, and the room for one
/// person on them, m.
pub const BENCH_DEPTH: f32 = 0.45;
const BENCH_PITCH: f32 = 0.6;

/// How the player takes up room: a circle of this radius, m.
const PASSENGER_RADIUS: f32 = 0.2;
/// They move in steps no longer than this, m.
const WALK_STEP: f32 = 0.05;
/// Beyond a doorway there is room to step out this far, m.
const DOORSTEP: f32 = 0.6;
/// A seat can be taken from this near; one looked at counts as nearer than one behind by up to
/// this much, m.
const SEAT_REACH: f32 = 1.3;
const SEAT_LOOK_BONUS: f32 = 0.6;
/// The cab's door is reached from this near, m.
const CAB_REACH: f32 = 1.1;

/// How the seats of a car are laid out.
#[derive(Clone, Copy)]
enum Seating {
    /// bays of two rows facing each other over small tables
    Bays,
    /// rows facing the middle of the car, where they meet over long tables
    Rows,
}

impl Layout {
    pub fn of(kind: CarKind) -> Layout {
        let half_length = kind.spec().length * 0.5;
        match kind {
            CarKind::ElectricCab | CarKind::DieselCab => passenger_car(half_length, Some(REGIONAL_NOSE), &[-5.6, 3.4], Seating::Bays),
            CarKind::ElectricMiddle => passenger_car(half_length, None, &[-4.6, 4.6], Seating::Bays),
            CarKind::ExpressCab => passenger_car(half_length, Some(EXPRESS_NOSE), &[-10.6], Seating::Rows),
            CarKind::ExpressMiddle => passenger_car(half_length, None, &[-10.2, 10.2], Seating::Rows),
            CarKind::NarrowCarriage => open_carriage(half_length),
            CarKind::NarrowLocomotive => locomotive(half_length),
        }
    }

    /// Can someone stand at `point`, the doorways on the left and on the right being open or not?
    fn is_free(&self, point: Vec2, open: [bool; 2]) -> bool {
        let across = point.y.abs();
        let in_room = point.x > self.from + PASSENGER_RADIUS && point.x < self.to - PASSENGER_RADIUS && across < self.half_width - PASSENGER_RADIUS;
        let beyond = if point.x < 0.0 { 0 } else { 1 };
        let in_passage = self.passages[beyond] && across < PASSAGE_HALF_WIDTH - PASSENGER_RADIUS;
        let side = if point.y < 0.0 { 0 } else { 1 };
        let in_doorway = open[side] && across < self.half_width + DOORSTEP && self.doors.iter().any(|door| (point.x - door).abs() < DOOR_HALF_WIDTH - PASSENGER_RADIUS);
        let blocked = self.seat_blocks.iter().chain(&self.tables).chain(&self.screens).any(|block| block.contains(point, PASSENGER_RADIUS));
        (in_room || in_passage || in_doorway) && !blocked
    }

    /// Where someone walking from `from` to `to` gets to, sliding along what is in the way. They
    /// may step out of the doorways on the left and on the right if these are `open`, and into
    /// the passages to the next cars.
    pub fn walk(&self, from: Vec2, to: Vec2, open: [bool; 2]) -> Vec2 {
        let steps = (from.distance(to) / WALK_STEP).ceil().max(1.0);
        let step = (to - from) / steps;
        let mut position = from;
        for _ in 0..steps as usize {
            for part in [Vec2::new(step.x, 0.0), Vec2::new(0.0, step.y)] {
                if self.is_free(position + part, open) {
                    position += part;
                }
            }
        }
        position
    }

    /// Someone at `point` moved back inside if they stand in a doorway that is not `open`.
    pub fn out_of_doorway(&self, point: Vec2, open: [bool; 2]) -> Vec2 {
        let side = if point.y < 0.0 { 0 } else { 1 };
        let inside = self.half_width - PASSENGER_RADIUS - 1e-3;
        if open[side] { point } else { Vec2::new(point.x, point.y.clamp(-inside, inside)) }
    }

    /// The seat within reach of someone at `point` that they look at, or the nearest.
    pub fn seat_near(&self, point: Vec2, heading: f32) -> Option<usize> {
        let look = Vec2::from_angle(heading);
        let score = |seat: &Seat| {
            let offset = seat.position - point;
            offset.length() - SEAT_LOOK_BONUS * offset.normalize_or_zero().dot(look)
        };
        self.seats
            .iter()
            .enumerate()
            .filter(|(_, seat)| seat.position.distance(point) < SEAT_REACH)
            .min_by(|(_, seat_a), (_, seat_b)| score(seat_a).total_cmp(&score(seat_b)))
            .map(|(index, _)| index)
    }

    /// Where someone gets up from seat `index` to: the aisle beside it.
    pub fn beside_seat(&self, index: usize) -> Vec2 {
        Vec2::new(self.seats[index].position.x, 0.0)
    }

    /// Does someone at `point` stand by the door of the cab?
    pub fn by_cab(&self, point: Vec2) -> bool {
        self.cab.is_some_and(|cab| point.x > cab.wall - CAB_REACH)
    }

    /// The place inside the doorway nearest to `along` on `side` (-1 or 1), for boarding.
    pub fn inside_door(&self, along: f32, side: f32) -> Vec2 {
        let door = self.doors.iter().copied().min_by(|door_a, door_b| (door_a - along).abs().total_cmp(&(door_b - along).abs())).unwrap_or(0.0);
        Vec2::new(door, side * (self.half_width - PASSENGER_RADIUS * 2.0))
    }
}

/// The lengths of the noses of the regional units and of the high-speed trainsets, m.
pub const REGIONAL_NOSE: f32 = 2.2;
pub const EXPRESS_NOSE: f32 = 5.2;

/// A car with doors at `doors`, seats between them, and a cab behind its nose (of this length) or
/// a passage at its front.
fn passenger_car(half_length: f32, nose: Option<f32>, doors: &[f32], seating: Seating) -> Layout {
    let cab = nose.map(|nose| {
        let wall = half_length - nose - CAB_LENGTH;
        Cab { wall, seat: Vec2::new(wall + DRIVER_AHEAD, 0.0) }
    });
    let mut layout = Layout {
        floor: FLOOR,
        from: -half_length + END_WALL,
        to: cab.map_or(half_length - END_WALL, |cab| cab.wall),
        half_width: HALF_WIDTH,
        doors: doors.to_vec(),
        passages: [true, cab.is_none()],
        seats: Vec::new(),
        tables: Vec::new(),
        screens: Vec::new(),
        cab,
        seat_blocks: Vec::new(),
    };
    let mut start = layout.from;
    for door in doors.iter().copied().chain([f32::INFINITY]) {
        let end = (door - VESTIBULE_HALF_LENGTH).min(layout.to);
        if end - start > SEAT_DEPTH {
            // (screens where the seats meet a vestibule)
            for (edge, by_door) in [(start, start > layout.from), (end, door.is_finite())] {
                for side in [-1.0, 1.0].into_iter().filter(|_| by_door) {
                    layout.screens.push(Block::on_side(side, (edge - SCREEN_THICKNESS * 0.5, edge + SCREEN_THICKNESS * 0.5), (SCREEN_INNER, HALF_WIDTH)));
                }
            }
            layout.add_seats(start + SCREEN_THICKNESS, end - SCREEN_THICKNESS, seating);
        }
        start = door + VESTIBULE_HALF_LENGTH;
    }
    layout
}

impl Layout {
    /// Seats and tables between `start` and `end` along the car.
    fn add_seats(&mut self, start: f32, end: f32, seating: Seating) {
        let length = end - start;
        match seating {
            Seating::Bays => {
                let bays = (length / BAY_LENGTH).floor();
                let spare = length - bays * BAY_LENGTH;
                for bay in 0..bays as usize {
                    let from = start + bay as f32 * BAY_LENGTH;
                    self.add_row(from, true);
                    self.add_row(from + BAY_LENGTH, false);
                    self.add_tables(from + BAY_LENGTH * 0.5, TABLE_HALF_LENGTH);
                }
                // (one row more against the end, if there is room for it and its legs)
                if spare > ROW_PITCH {
                    self.add_row(end, false);
                }
            }
            Seating::Rows => {
                let rows = ((length - MEETING_ROOM) / ROW_PITCH).floor() as usize;
                let forward = rows.div_ceil(2);
                for row in 0..forward {
                    self.add_row(start + row as f32 * ROW_PITCH, true);
                }
                for row in 0..rows - forward {
                    self.add_row(end - row as f32 * ROW_PITCH, false);
                }
                let last_forward = start + (forward as f32 - 1.0) * ROW_PITCH + SEAT_DEPTH;
                let last_backward = end - ((rows - forward) as f32 - 1.0) * ROW_PITCH - SEAT_DEPTH;
                self.add_tables((last_forward + last_backward) * 0.5, LONG_TABLE_HALF_LENGTH);
            }
        }
    }

    /// A row of two and two seats with their backs at `back`, facing +x (`ahead`) or -x.
    fn add_row(&mut self, back: f32, ahead: bool) {
        let way = if ahead { 1.0 } else { -1.0 };
        let front = back + way * SEAT_DEPTH;
        for side in [-1.0, 1.0] {
            for place in 0..2 {
                let across = HALF_WIDTH - SEAT_WIDTH * (place as f32 + 0.5);
                self.seats.push(Seat { position: Vec2::new(back + way * SEAT_MIDDLE, side * across), facing: if ahead { 0.0 } else { PI } });
            }
            self.seat_blocks.push(Block::on_side(side, (back.min(front), back.max(front)), (HALF_WIDTH - SEAT_WIDTH * 2.0, HALF_WIDTH)));
        }
    }

    /// A table at either wall.
    fn add_tables(&mut self, middle: f32, half_length: f32) {
        for side in [-1.0, 1.0] {
            self.tables.push(Block::on_side(side, (middle - half_length, middle + half_length), (HALF_WIDTH - TABLE_WIDTH, HALF_WIDTH)));
        }
    }
}

/// The narrow-gauge summer carriage: open doorways near its ends, benches along its sides between
/// them.
fn open_carriage(half_length: f32) -> Layout {
    /// the doorways' middles from the ends, m
    const DOOR_FROM_END: f32 = 0.95;
    let door = half_length - DOOR_FROM_END;
    let bench = door - DOOR_HALF_WIDTH - 0.1;
    let places = (bench * 2.0 / BENCH_PITCH).floor() as usize;
    let mut seats = Vec::new();
    for side in [-1.0f32, 1.0] {
        for place in 0..places {
            let along = (place as f32 + 0.5 - places as f32 * 0.5) * BENCH_PITCH;
            seats.push(Seat { position: Vec2::new(along, side * (NARROW_HALF_WIDTH - BENCH_DEPTH * 0.5)), facing: -side * FRAC_PI_2 });
        }
    }
    Layout {
        floor: NARROW_FLOOR,
        from: -half_length + END_WALL,
        to: half_length - END_WALL,
        half_width: NARROW_HALF_WIDTH,
        doors: vec![-door, door],
        passages: [false; 2],
        seats,
        tables: Vec::new(),
        screens: Vec::new(),
        cab: None,
        seat_blocks: [-1.0, 1.0].map(|side| Block::on_side(side, (-bench, bench), (NARROW_HALF_WIDTH - BENCH_DEPTH, NARROW_HALF_WIDTH))).to_vec(),
    }
}

/// The length of the narrow-gauge locomotive's cab, at its back, m.
pub const LOCOMOTIVE_CAB_LENGTH: f32 = 3.2;

/// The narrow-gauge locomotive: only the driver's cab.
fn locomotive(half_length: f32) -> Layout {
    let (from, to) = (-half_length + END_WALL, -half_length + LOCOMOTIVE_CAB_LENGTH);
    Layout {
        floor: NARROW_FLOOR,
        from,
        to,
        half_width: NARROW_HALF_WIDTH,
        doors: Vec::new(),
        passages: [false; 2],
        seats: Vec::new(),
        tables: Vec::new(),
        screens: Vec::new(),
        cab: Some(Cab { wall: from, seat: Vec2::new((from + to) * 0.5, 0.5) }),
        seat_blocks: Vec::new(),
    }
}

/// How far along a car, from its middle, someone walking through the passage at its end has got
/// into the next car: half way over the coupling.
pub fn car_boundary(kind: CarKind) -> f32 {
    (kind.spec().length + COUPLING_GAP) * 0.5
}

#[cfg(test)]
mod tests {
    use super::*;

    const CLOSED: [bool; 2] = [false; 2];
    const PASSENGER_CARS: [CarKind; 5] = [CarKind::ElectricCab, CarKind::ElectricMiddle, CarKind::DieselCab, CarKind::ExpressCab, CarKind::ExpressMiddle];

    #[test]
    fn the_aisle_leads_from_end_to_end() {
        for kind in PASSENGER_CARS {
            let layout = Layout::of(kind);
            let boundary = car_boundary(kind);
            let reached = layout.walk(Vec2::new(layout.doors[0], 0.0), Vec2::new(-boundary - 0.1, 0.0), CLOSED);
            assert!(reached.x < -boundary, "{kind:?}: the passage at the back, {reached}");
            let ahead = layout.walk(reached.max(Vec2::new(-boundary, 0.0)), Vec2::new(boundary + 0.1, 0.0), CLOSED);
            match layout.cab {
                Some(cab) => assert!(ahead.x > cab.wall - 0.3 && ahead.x < cab.wall && layout.by_cab(ahead), "{kind:?}: up to the cab, {ahead}"),
                None => assert!(ahead.x > boundary, "{kind:?}: the passage at the front, {ahead}"),
            }
        }
    }

    #[test]
    fn walls_and_seats_stop_a_passenger_but_open_doors_do_not() {
        for kind in PASSENGER_CARS.into_iter().chain([CarKind::NarrowCarriage]) {
            let layout = Layout::of(kind);
            for &door in &layout.doors {
                for (side, open) in [(-1.0, [true, false]), (1.0, [false, true])] {
                    let out = Vec2::new(door, side * (layout.half_width + 0.5));
                    let inside = Vec2::new(door, 0.0);
                    assert!(layout.walk(inside, out, CLOSED).y.abs() < layout.half_width, "{kind:?}: closed doors");
                    assert!(layout.walk(inside, out, open).distance(out) < 0.1, "{kind:?}: open doors on side {side}");
                    assert!(layout.walk(inside, out, [open[1], open[0]]).y.abs() < layout.half_width, "{kind:?}: the doors opposite");
                }
            }
            for (index, seat) in layout.seats.iter().enumerate() {
                assert!(!layout.is_free(seat.position, CLOSED), "{kind:?}: a seat stands in the way");
                assert!(layout.is_free(layout.beside_seat(index), CLOSED), "{kind:?}: room to get up from seat {index}");
            }
        }
    }

    #[test]
    fn every_seat_can_be_taken() {
        for kind in PASSENGER_CARS.into_iter().chain([CarKind::NarrowCarriage]) {
            let layout = Layout::of(kind);
            assert!(layout.seats.len() >= 20, "{kind:?} has {} seats", layout.seats.len());
            for (index, seat) in layout.seats.iter().enumerate() {
                let from = layout.beside_seat(index);
                let heading = (seat.position - from).to_angle();
                let taken = layout.seat_near(from, heading).expect("a seat within reach");
                assert!((layout.seats[taken].position.y - seat.position.y).abs() < SEAT_WIDTH * 1.1 && layout.seats[taken].position.y * seat.position.y > 0.0, "{kind:?}: looking at seat {index} takes {taken}");
            }
        }
    }
}
