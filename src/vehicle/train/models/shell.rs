//! The shell of a standard-gauge car: its profile swept along it, drawn in to a nose at a cab,
//! with openings for the windows, the doorways, the windscreen and the passages to the next cars.
//! Each cell of the sweep is a panel (painted outside, lined inside) or part of an opening (with
//! reveals round it and glass in it).

use super::{face, CarMeshes, GLASS, WINDOW_LIGHT};
use crate::render::{MATERIAL_ADDITIVE, MATERIAL_GLASS};
use crate::vehicle::train::layout::{Layout, DOOR_HALF_WIDTH, END_WALL, EXPRESS_NOSE, FLOOR, PASSAGE_HALF_WIDTH, REGIONAL_NOSE};
use macroquad::math::Vec3;

type Color = [u8; 3];

/// The points of the profile from the bottom of the skirt up one side to the middle of the roof:
/// how far from the middle of the car, and how high above the rails, m. Outside, and the lining
/// inside (whose first is not drawn).
const POINTS: usize = 10;
const OUTSIDE: [(f32, f32); POINTS] = [(1.36, 0.62), (1.45, FLOOR), (1.45, 1.4), (1.45, 1.95), (1.43, 2.95), (1.42, 3.12), (1.36, 3.4), (1.12, 3.78), (0.62, 3.98), (0.0, 4.04)];
const INSIDE: [(f32, f32); POINTS] = [(1.35, FLOOR), (1.35, FLOOR), (1.36, 1.4), (1.36, 1.95), (1.34, 2.95), (1.33, 3.12), (1.2, 3.27), (0.95, 3.36), (0.5, 3.4), (0.0, 3.4)];
/// The rows of cells between them, by their lower points.
const SKIRT: usize = 0;
const STRIPE: usize = 1;
const WINDOWS: usize = 3;
const LINTEL: usize = 4;
const CORNICE: usize = 5;
/// The rows a doorway takes up.
const DOORWAY: std::ops::RangeInclusive<usize> = STRIPE..=LINTEL;
/// The rows of the windscreen across the front of the nose.
const WINDSCREEN: std::ops::RangeInclusive<usize> = WINDOWS..=CORNICE;

/// The nose is this many cells long; its last ones, from this share of its length on, have the
/// sides of the windscreen in them.
const NOSE_CELLS: usize = 8;
const WINDSCREEN_FROM: f32 = 0.6;
/// The front bulges out in this many facets.
const FRONT_FACETS: usize = 6;
/// The nose draws in as a quarter of an ellipse up to this share of its length.
const ELLIPSE_SHARE: f32 = 0.97;
/// Over the nose, the roof comes down towards the cornice by this share.
const NOSE_ROOF_DROP: f32 = 0.55;
/// The lining is this much shorter than the nose, m.
const NOSE_LINING: f32 = 0.12;

/// Windows: this long at most, with pillars between them this wide, and this far from doorways
/// and ends, m.
const WINDOW_LENGTH: f32 = 1.75;
const PILLAR: f32 = 0.2;
const WINDOW_MARGIN: f32 = 0.3;
/// The driver's side window is this long, right behind the nose, m.
const CAB_WINDOW: f32 = 0.7;
/// A door leaf's window keeps this far from its edges, m; the leaves stand this far out of the
/// side.
const LEAF_FRAME: f32 = 0.14;
const LEAF_PROUD: f32 = 0.025;
/// The glass lies this share of the way in from the outside to the lining.
const GLASS_DEPTH: f32 = 0.25;
/// The bellows round a passage: half its width and its top (m), and how far they reach beyond the
/// car's end (over the middle of the coupling).
const PASSAGE_TOP: f32 = OUTSIDE[LINTEL + 1].1;
const BELLOWS_MARGIN: f32 = 0.14;
const BELLOWS_REACH: f32 = 0.43;

const REVEAL: Color = [46, 48, 54];
const BELLOWS: Color = [40, 40, 46];
const PASSAGE_LINING: Color = [96, 98, 106];
const PASSAGE_FLOOR: Color = [72, 74, 82];

/// The shape of the nose.
#[derive(Clone, Copy)]
pub struct Nose {
    pub length: f32,
    /// how far each point of the profile stays behind the tip, m
    pub setback: [f32; POINTS],
    /// the share of the width gone at the front, and how far the front bulges out, m
    pub narrowing: f32,
    pub bulge: f32,
}

pub const REGIONAL_NOSE_SHAPE: Nose = Nose {
    length: REGIONAL_NOSE,
    setback: [0.45, 0.32, 0.3, 0.42, 1.02, 1.12, 1.32, 1.6, 1.8, 1.88],
    narrowing: 0.24,
    bulge: 0.3,
};
pub const EXPRESS_NOSE_SHAPE: Nose = Nose {
    length: EXPRESS_NOSE,
    setback: [0.75, 0.5, 0.5, 1.15, 3.0, 3.2, 3.55, 3.95, 4.2, 4.3],
    narrowing: 0.45,
    bulge: 0.5,
};

impl Nose {
    /// A point on the front of the nose of a car whose tip is at `tip` along it, this high above
    /// the rails and this share of the way from the middle to the side (-1..1).
    pub fn front_point(&self, tip: f32, height: f32, across: f32) -> Vec3 {
        let upper = (1..POINTS - 1).find(|index| OUTSIDE[*index].1 >= height).unwrap_or(POINTS - 1);
        let (low, high) = (OUTSIDE[upper - 1], OUTSIDE[upper]);
        let share = (height - low.1) / (high.1 - low.1);
        let setback = self.setback[upper - 1].lerp(self.setback[upper], share);
        let half_width = low.0.lerp(high.0, share) * (1.0 - self.narrowing);
        Vec3::new(tip - setback + self.bulge * (1.0 - across * across), height, across * half_width)
    }
}

/// The colours of a car: its paint from the skirt up, its doors and its nose, and the lining.
#[derive(Clone, Copy)]
pub struct Livery {
    pub skirt: Color,
    pub stripe: Color,
    pub side: Color,
    /// between the windows
    pub window_band: Color,
    pub cornice: Color,
    pub roof: Color,
    pub doors: Color,
    pub nose: Color,
    /// the lining below the windows
    pub lining: Color,
}

/// The lining from the windows up, and the ceiling.
const WALL_LINING: Color = [224, 222, 218];
const CEILING: Color = [240, 240, 238];

/// Where along the car a section of the profile is: on its straight part, or this share of the way
/// along the nose.
#[derive(Clone, Copy, PartialEq)]
enum Station {
    Body(f32),
    Nose(f32),
}

/// What a cell of the side is.
#[derive(Clone, Copy, PartialEq)]
enum Cell {
    Panel,
    Window,
    Doorway,
}

struct Shell<'a> {
    half_length: f32,
    nose: Option<Nose>,
    livery: Livery,
    layout: &'a Layout,
    stations: Vec<Station>,
    /// the windows from here to here along the car
    windows: Vec<(f32, f32)>,
}

/// Builds the shell of a car `half_length` long either way.
pub fn build(meshes: &mut CarMeshes, half_length: f32, nose: Option<Nose>, livery: Livery, layout: &Layout) {
    let shell = Shell::new(half_length, nose, livery, layout);
    shell.sides(meshes);
    match nose {
        Some(nose) => shell.front(meshes, nose),
        None => shell.end_wall(meshes, 1.0),
    }
    shell.end_wall(meshes, -1.0);
    shell.floor(meshes);
    for side in 0..2 {
        for half in 0..2 {
            shell.leaves(meshes, side, half);
        }
    }
}

impl Shell<'_> {
    fn new(half_length: f32, nose: Option<Nose>, livery: Livery, layout: &Layout) -> Shell<'_> {
        let body_end = half_length - nose.map_or(0.0, |nose| nose.length);
        // the windows: as many as fit between the doorways (and beside the driver)
        let passengers_to = layout.cab.map_or(half_length, |cab| cab.wall);
        let mut windows = Vec::new();
        let mut from = -half_length;
        for door in layout.doors.iter().copied().chain([f32::INFINITY]) {
            let to = (door - DOOR_HALF_WIDTH).min(passengers_to);
            let (first, last) = (from + WINDOW_MARGIN, to - WINDOW_MARGIN);
            let count = ((last - first + PILLAR) / (WINDOW_LENGTH + PILLAR)).ceil();
            if last - first > CAB_WINDOW {
                let pitch = (last - first + PILLAR) / count;
                windows.extend((0..count as usize).map(|window| (first + window as f32 * pitch, first + (window as f32 + 1.0) * pitch - PILLAR)));
            }
            from = door + DOOR_HALF_WIDTH;
        }
        if layout.cab.is_some() {
            windows.push((body_end - CAB_WINDOW - PILLAR, body_end - PILLAR));
        }
        let mut edges = vec![-half_length, body_end];
        edges.extend(windows.iter().flat_map(|(from, to)| [*from, *to]));
        edges.extend(layout.doors.iter().flat_map(|door| [door - DOOR_HALF_WIDTH, door + DOOR_HALF_WIDTH]));
        edges.sort_by(f32::total_cmp);
        edges.dedup();
        let mut stations: Vec<Station> = edges.into_iter().map(Station::Body).collect();
        if nose.is_some() {
            stations.extend((1..=NOSE_CELLS).map(|cell| Station::Nose(cell as f32 / NOSE_CELLS as f32)));
        }
        Shell { half_length, nose, livery, layout, stations, windows }
    }

    /// Point `index` of the profile at `station` on `side` (-1 or 1), outside or on the lining.
    fn point(&self, station: Station, index: usize, side: f32, inside: bool) -> Vec3 {
        let (across, height) = if inside { INSIDE[index] } else { OUTSIDE[index] };
        match (station, self.nose) {
            (Station::Nose(along), Some(nose)) => {
                let start = self.half_length - nose.length;
                let tip = self.half_length - nose.setback[index] - if inside { NOSE_LINING } else { 0.0 };
                let ellipse = |along: f32| 1.0 - (1.0 - (along * ELLIPSE_SHARE).powi(2)).sqrt();
                let width = 1.0 - nose.narrowing * ellipse(along) / ellipse(1.0);
                let cornice = OUTSIDE[CORNICE].1;
                let drop = (height - cornice).max(0.0) * NOSE_ROOF_DROP * along * along;
                Vec3::new(start + (tip - start) * along, height - drop, side * across * width)
            }
            (Station::Body(along) | Station::Nose(along), _) => Vec3::new(along, height, side * across),
        }
    }

    /// The corners of the cell between stations `column` and the next, in `row`.
    fn corners(&self, column: usize, row: usize, side: f32, inside: bool) -> [Vec3; 4] {
        let (from, to) = (self.stations[column], self.stations[column + 1]);
        [self.point(from, row, side, inside), self.point(to, row, side, inside), self.point(to, row + 1, side, inside), self.point(from, row + 1, side, inside)]
    }

    fn cell(&self, column: usize, row: usize) -> Cell {
        match (self.stations[column], self.stations[column + 1]) {
            (Station::Body(from), Station::Body(to)) => {
                let middle = (from + to) * 0.5;
                if DOORWAY.contains(&row) && self.layout.doors.iter().any(|door| (door - middle).abs() < DOOR_HALF_WIDTH) {
                    Cell::Doorway
                } else if row == WINDOWS && self.windows.iter().any(|(from, to)| middle > *from && middle < *to) {
                    Cell::Window
                } else {
                    Cell::Panel
                }
            }
            (Station::Nose(from), _) if from >= WINDSCREEN_FROM && WINDSCREEN.contains(&row) => Cell::Window,
            _ => Cell::Panel,
        }
    }

    /// The paint of row `row`, on the nose or not.
    fn paint(&self, row: usize, on_nose: bool) -> Color {
        let livery = &self.livery;
        match row {
            SKIRT => livery.skirt,
            _ if on_nose && row < CORNICE => livery.nose,
            STRIPE => livery.stripe,
            WINDOWS => livery.window_band,
            LINTEL => livery.side,
            CORNICE => livery.cornice,
            row if row > CORNICE => livery.roof,
            _ => livery.side,
        }
    }

    fn lining(&self, row: usize) -> Color {
        match row {
            STRIPE..WINDOWS => self.livery.lining,
            WINDOWS..=LINTEL => WALL_LINING,
            _ => CEILING,
        }
    }

    fn sides(&self, meshes: &mut CarMeshes) {
        let is_open = |column: i32, row: i32| column >= 0 && (column as usize) < self.stations.len() - 1 && row >= 0 && (row as usize) < POINTS - 1 && self.cell(column as usize, row as usize) != Cell::Panel;
        for side in [-1.0, 1.0] {
            for column in 0..self.stations.len() - 1 {
                let on_nose = matches!(self.stations[column + 1], Station::Nose(_));
                for row in 0..POINTS - 1 {
                    let (outside, inside) = (self.corners(column, row, side, false), self.corners(column, row, side, true));
                    let outwards = away_from_axis(&outside);
                    let cell = self.cell(column, row);
                    if cell == Cell::Panel {
                        face(&mut meshes.body, outside, self.paint(row, on_nose), outwards);
                        if row != SKIRT {
                            face(&mut meshes.interior, inside, self.lining(row), -outwards);
                        }
                        continue;
                    }
                    // the reveals towards the panels round the opening
                    let (column_index, row_index) = (column as i32, row as i32);
                    let middle = (outside.iter().sum::<Vec3>() + inside.iter().sum::<Vec3>()) / 8.0;
                    for (corner, neighbour) in [(0, (0, -1)), (1, (1, 0)), (2, (0, 1)), (3, (-1, 0))] {
                        if !is_open(column_index + neighbour.0, row_index + neighbour.1) && !self.is_front_edge(column, neighbour.0, row) {
                            let next = (corner + 1) % 4;
                            let reveal = [outside[corner], outside[next], inside[next], inside[corner]];
                            face(&mut meshes.body, reveal, REVEAL, middle - reveal.iter().sum::<Vec3>() * 0.25);
                        }
                    }
                    let pane = [0, 1, 2, 3].map(|corner| outside[corner].lerp(inside[corner], GLASS_DEPTH));
                    if cell == Cell::Window {
                        glaze(meshes, pane, outwards, true);
                    } else if row == WINDOWS {
                        // (seen from afar the doors are shut)
                        far_pane(meshes, pane, outwards, GLASS, true);
                    } else {
                        far_pane(meshes, pane, outwards, self.livery.doors, false);
                    }
                }
            }
        }
    }

    /// Does the cell at `column` meet the windscreen across the front, going on by `step`?
    fn is_front_edge(&self, column: usize, step: i32, row: usize) -> bool {
        self.nose.is_some() && step > 0 && column + 2 == self.stations.len() && WINDSCREEN.contains(&row)
    }

    /// The front of the nose, from side to side.
    fn front(&self, meshes: &mut CarMeshes, nose: Nose) {
        let tip = Station::Nose(1.0);
        let across = |index: usize, facet: usize, inside: bool| {
            let share = facet as f32 / FRONT_FACETS as f32 * 2.0 - 1.0;
            let edge = self.point(tip, index, 1.0, inside);
            Vec3::new(edge.x + nose.bulge * (1.0 - share * share), edge.y, edge.z * share)
        };
        for row in 0..POINTS - 1 {
            for facet in 0..FRONT_FACETS {
                let corners = |inside: bool| [across(row, facet, inside), across(row, facet + 1, inside), across(row + 1, facet + 1, inside), across(row + 1, facet, inside)];
                let (outside, inside) = (corners(false), corners(true));
                let ahead = Vec3::new(1.0, if row > CORNICE { 1.0 } else { 0.0 }, 0.0);
                if WINDSCREEN.contains(&row) {
                    glaze(meshes, outside, ahead, false);
                    // the frame along its bottom and its top
                    for (edge, up) in [((0, 1), WINDOWS), ((3, 2), CORNICE)] {
                        if row == up {
                            let reveal = [outside[edge.0], outside[edge.1], inside[edge.1], inside[edge.0]];
                            face(&mut meshes.body, reveal, REVEAL, if up == WINDOWS { Vec3::Y } else { -Vec3::Y });
                        }
                    }
                } else {
                    let paint = if row > CORNICE { self.livery.roof } else { self.paint(row, true) };
                    face(&mut meshes.body, outside, paint, ahead);
                    if row != SKIRT {
                        face(&mut meshes.interior, inside, REVEAL, -ahead);
                    }
                }
            }
        }
    }

    /// The wall at an end without a cab, `way` (-1 or 1) along the car, with the passage through it
    /// and the bellows round that.
    fn end_wall(&self, meshes: &mut CarMeshes, way: f32) {
        let outwards = Vec3::X * way;
        let end = way * self.half_length;
        for (inside, along, facing) in [(false, end, outwards), (true, end - way * END_WALL, -outwards)] {
            for row in 0..POINTS - 1 {
                if inside && row == SKIRT {
                    continue;
                }
                let (low, high) = if inside { (INSIDE[row], INSIDE[row + 1]) } else { (OUTSIDE[row], OUTSIDE[row + 1]) };
                let inner = if DOORWAY.contains(&row) { PASSAGE_HALF_WIDTH } else { 0.0 };
                let color = if inside { self.lining(row) } else { self.paint(row, false) };
                for side in [-1.0, 1.0] {
                    let point = |across: f32, height: f32| Vec3::new(along, height, side * across);
                    let corners = [point(inner, low.1), point(low.0, low.1), point(high.0, high.1), point(inner, high.1)];
                    face(if inside { &mut meshes.interior } else { &mut meshes.body }, corners, color, facing);
                }
            }
        }
        // the bellows: a tube from the wall inside to the middle of the coupling
        let (from, to) = (end - way * END_WALL, end + way * BELLOWS_REACH);
        let tube = |half_width: f32, bottom: f32, top: f32| {
            [
                ([Vec3::new(from, bottom, -half_width), Vec3::new(to, bottom, -half_width), Vec3::new(to, top, -half_width), Vec3::new(from, top, -half_width)], -Vec3::Z),
                ([Vec3::new(from, bottom, half_width), Vec3::new(to, bottom, half_width), Vec3::new(to, top, half_width), Vec3::new(from, top, half_width)], Vec3::Z),
                ([Vec3::new(from, top, -half_width), Vec3::new(to, top, -half_width), Vec3::new(to, top, half_width), Vec3::new(from, top, half_width)], Vec3::Y),
                ([Vec3::new(from, bottom, -half_width), Vec3::new(to, bottom, -half_width), Vec3::new(to, bottom, half_width), Vec3::new(from, bottom, half_width)], -Vec3::Y),
            ]
        };
        for (corners, outside) in tube(PASSAGE_HALF_WIDTH, FLOOR, PASSAGE_TOP) {
            let color = if outside == -Vec3::Y { PASSAGE_FLOOR } else { PASSAGE_LINING };
            face(&mut meshes.interior, corners, color, -outside);
        }
        for (corners, outside) in tube(PASSAGE_HALF_WIDTH + BELLOWS_MARGIN, FLOOR - BELLOWS_MARGIN, PASSAGE_TOP + BELLOWS_MARGIN) {
            face(&mut meshes.body, corners, BELLOWS, outside);
        }
    }

    /// The floor inside, up into the nose.
    fn floor(&self, meshes: &mut CarMeshes) {
        for column in 0..self.stations.len() - 1 {
            let (from, to) = (self.stations[column], self.stations[column + 1]);
            let corner = |station: Station, side: f32| self.point(station, STRIPE, side, true);
            face(&mut meshes.interior, [corner(from, -1.0), corner(to, -1.0), corner(to, 1.0), corner(from, 1.0)], FLOOR_COLOR, Vec3::Y);
        }
    }

    /// The leaves of the doors on one side that slide the same way: the back halves (`half` 0) or
    /// the front ones (1), as they stand when shut.
    fn leaves(&self, meshes: &mut CarMeshes, side: usize, half: usize) {
        let across = if side == 0 { -1.0 } else { 1.0 };
        for door in &self.layout.doors {
            let (from, to) = if half == 0 { (door - DOOR_HALF_WIDTH, *door) } else { (*door, door + DOOR_HALF_WIDTH) };
            let columns = [from, from + LEAF_FRAME, to - LEAF_FRAME, to];
            let point = |along: f32, index: usize, inside: bool| {
                let shape = if inside { INSIDE[index] } else { OUTSIDE[index] };
                // (thinner than the wall)
                let depth = if inside { OUTSIDE[index].0.lerp(shape.0, 0.5) } else { shape.0 + LEAF_PROUD };
                Vec3::new(along, OUTSIDE[index].1, across * depth)
            };
            let outwards = Vec3::Z * across;
            for row in DOORWAY {
                for column in 0..columns.len() - 1 {
                    if row == WINDOWS && column == 1 {
                        continue;
                    }
                    let corners = |inside: bool| {
                        let (from, to) = (columns[column], columns[column + 1]);
                        [point(from, row, inside), point(to, row, inside), point(to, row + 1, inside), point(from, row + 1, inside)]
                    };
                    face(&mut meshes.leaves[side][half].0, corners(false), self.livery.doors, outwards);
                    face(&mut meshes.leaves[side][half].1, corners(true), self.livery.doors, -outwards);
                }
                for (along, facing) in [(from, -Vec3::X), (to, Vec3::X)] {
                    let edge = [point(along, row, false), point(along, row, true), point(along, row + 1, true), point(along, row + 1, false)];
                    face(&mut meshes.leaves[side][half].0, edge, REVEAL, facing);
                }
            }
        }
    }
}

const FLOOR_COLOR: Color = [92, 96, 108];

/// `f32::lerp` for the leaves' thickness.
trait Lerp {
    fn lerp(self, to: f32, share: f32) -> f32;
}

impl Lerp for f32 {
    fn lerp(self, to: f32, share: f32) -> f32 {
        self + (to - self) * share
    }
}

/// The way out from the car's long axis at the middle of a cell.
fn away_from_axis(corners: &[Vec3; 4]) -> Vec3 {
    /// the axis runs this high, m
    const AXIS_HEIGHT: f32 = 2.2;
    let middle = corners.iter().sum::<Vec3>() * 0.25;
    Vec3::new(0.0, middle.y - AXIS_HEIGHT, middle.z)
}

/// Glass in an opening: a sheen near the camera, a dark pane from afar (with the light of the car
/// in it at night, if `lit`).
fn glaze(meshes: &mut CarMeshes, corners: [Vec3; 4], outwards: Vec3, lit: bool) {
    meshes.glass.quad_with_corner_colors(corners, [[u8::MAX; 3]; 4], MATERIAL_GLASS);
    far_pane(meshes, corners, outwards, GLASS, lit);
}

/// A pane that closes an opening of a car seen from afar.
fn far_pane(meshes: &mut CarMeshes, corners: [Vec3; 4], outwards: Vec3, color: Color, lit: bool) {
    /// the light lies this far in front of the pane, m
    const LIGHT_PROUD: f32 = 0.04;
    face(&mut meshes.panes, corners, color, outwards);
    if lit {
        let proud = outwards.normalize_or_zero() * LIGHT_PROUD;
        meshes.window_light.quad_with_corner_colors(corners.map(|corner| corner + proud), [WINDOW_LIGHT; 4], MATERIAL_ADDITIVE);
    }
}
