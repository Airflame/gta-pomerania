//! What faces the mall: the fronts of the units (glass with a door and a neon sign over it, wide
//! openings for the large stores, counters for the food kiosks) and the balustrades round the
//! voids, with their neon handrails and the edge of the floor under them. Heights are above the
//! ground floor.

use super::decor::landings;
use super::layout::Layout;
use super::plan::{Color, UnitKind};
use super::rooms::{pastel, upright, WALL_HALF_THICKNESS};
use super::{ceiling_of, floor_of, Collisions, BARRIER_BELOW};
use crate::render::{to_3d, MeshBuilder, MATERIAL_ADDITIVE};
use crate::scenery::buildings::out_normal;
use crate::scenery::lettering::sign_band;
use crate::scenery::shapes::{glow_beam, neon_beam, oriented_box};
use macroquad::math::{Vec2, Vec3};

/// A piece of a unit's front, from `start` to `end` with the mall (or a void) on its outward side.
pub(super) struct FrontPiece {
    pub storey: usize,
    pub unit: usize,
    pub start: Vec2,
    pub end: Vec2,
    pub facing_void: bool,
}

/// The glass of a front reaches this high; the fascia over it is the unit's colour this share
/// of the way to white inside.
const FRONT_TOP: f32 = 3.4;
const FASCIA_INSIDE_PALENESS: f32 = 0.6;
/// A shop's door is this wide (half), leaving at least this much glass either side of it, m; the
/// large stores open wide, with pillars this wide at the ends.
const DOOR_HALF_WIDTH: f32 = 1.3;
const DOOR_JAMB: f32 = 0.24;
const PILLAR_WIDTH: f32 = 0.8;
/// Glass fronts: mullions at most this far apart, this thick (half); a kick plate this high, a
/// head rail this deep, m.
const MULLION_SPACING: f32 = 2.4;
const MULLION_HALF_WIDTH: f32 = 0.05;
const KICK_HEIGHT: f32 = 0.25;
const RAIL_HEIGHT: f32 = 0.12;
const FRAME_COLOR: Color = [226, 226, 236];
/// The sheen of the glass at its foot (it fades out upwards).
const GLASS_SHEEN: Color = [30, 26, 40];
/// The neon round a doorway: this far inside the opening, this thick (half), m.
const DOOR_NEON_INSET: f32 = 0.12;
const DOOR_NEON_HALF_WIDTH: f32 = 0.035;
/// Signs: the band behind the letters, and the letters' height for shops and for the large
/// stores, m.
const SIGN_BAND: Color = [46, 34, 70];
const SHOP_LETTERS: f32 = 0.55;
const ANCHOR_LETTERS: f32 = 1.0;
/// The counter of a food kiosk: this high, this deep, m.
const COUNTER_HEIGHT: f32 = 1.1;
const COUNTER_DEPTH: f32 = 0.7;
const COUNTER_COLOR: Color = [250, 214, 230];

/// The balustrades: this high, glass in a frame with a base rail this high, posts this thick at
/// their ends (half), m.
const BALUSTRADE_HEIGHT: f32 = 1.1;
const BASE_RAIL_HEIGHT: f32 = 0.12;
const POST_HALF_WIDTH: f32 = 0.04;
const HANDRAIL_HALF_WIDTH: f32 = 0.045;
/// The edge of the floor under a balustrade hangs this far below the ceiling of the storey
/// under it, standing this far out into the void, m.
const DOWNSTAND: f32 = 0.45;
const FASCIA_OFFSET: f32 = 0.03;
const COVE_HALF_WIDTH: f32 = 0.04;
/// Pieces run on in one front while their directions agree to this cosine.
const SAME_DIRECTION: f32 = 0.999;
/// Pieces this close to an escalator's top end make way for it, m.
const LANDING_REACH: f32 = 0.6;

/// Segments of `0..length` left after cutting out `cuts` (start, end).
pub(super) fn subtract(length: f32, cuts: &[(f32, f32)]) -> Vec<(f32, f32)> {
    let mut kept = vec![(0.0, length)];
    for &(cut_start, cut_end) in cuts {
        kept = kept
            .into_iter()
            .flat_map(|(start, end)| {
                if cut_end <= start || cut_start >= end {
                    vec![(start, end)]
                } else {
                    [(start, cut_start), (cut_end, end)].into_iter().filter(|(piece_start, piece_end)| piece_end - piece_start > 1e-3).collect()
                }
            })
            .collect();
    }
    kept
}

/// Joins pieces of the same unit and storey that continue one another into runs.
pub(super) fn runs(mut pieces: Vec<FrontPiece>) -> Vec<FrontPiece> {
    let mut joined: Vec<FrontPiece> = Vec::new();
    while let Some(mut run) = pieces.pop() {
        loop {
            let direction = (run.end - run.start).normalize_or_zero();
            let continues = |piece: &FrontPiece| piece.storey == run.storey && piece.unit == run.unit && piece.facing_void == run.facing_void && (piece.end - piece.start).normalize_or_zero().dot(direction) > SAME_DIRECTION;
            if let Some(next) = pieces.iter().position(|piece| continues(piece) && piece.start.distance(run.end) < 1e-3) {
                run.end = pieces.swap_remove(next).end;
            } else if let Some(previous) = pieces.iter().position(|piece| continues(piece) && piece.end.distance(run.start) < 1e-3) {
                run.start = pieces.swap_remove(previous).start;
            } else {
                break;
            }
        }
        joined.push(run);
    }
    joined
}

/// Builds the fronts: each unit's longest run onto the mall gets its door and sign.
pub(super) fn build(layout: &Layout, mesh: &mut MeshBuilder, glow: &mut MeshBuilder, collisions: &mut Collisions, pieces: Vec<FrontPiece>) {
    let mut runs = runs(pieces);
    runs.sort_by(|first, second| (first.storey, first.unit).cmp(&(second.storey, second.unit)).then(second.start.distance(second.end).total_cmp(&first.start.distance(first.end))));
    let mut previous: Option<(usize, usize)> = None;
    for run in &runs {
        let main = !run.facing_void && previous != Some((run.storey, run.unit));
        if main {
            previous = Some((run.storey, run.unit));
        }
        front(layout, mesh, glow, collisions, run, main);
    }
}

/// One run of a unit's front; the main one has the door and the sign.
fn front(layout: &Layout, mesh: &mut MeshBuilder, glow: &mut MeshBuilder, collisions: &mut Collisions, run: &FrontPiece, main: bool) {
    let unit = &layout.plan.units[run.unit];
    let (start, end) = (run.start, run.end);
    let length = start.distance(end);
    let direction = (end - start) / length;
    let normal = out_normal(start, end);
    let (floor, ceiling) = (floor_of(run.storey), ceiling_of(run.storey));
    let at = |along: f32| start + direction * along;
    // the fascia over the glass
    let offset = normal * WALL_HALF_THICKNESS;
    upright(mesh, start + offset, end + offset, floor + FRONT_TOP, ceiling, layout.plan.look.wall, normal);
    upright(mesh, start - offset, end - offset, floor + FRONT_TOP, ceiling, pastel(unit.color, FASCIA_INSIDE_PALENESS), -normal);
    if unit.kind == UnitKind::Kiosk {
        oriented_box(mesh, at(length * 0.5) - normal * (COUNTER_DEPTH * 0.5), direction, length * 0.5, COUNTER_DEPTH * 0.5, floor, floor + COUNTER_HEIGHT, COUNTER_COLOR, None);
        collisions.storey_wall(start, end, run.storey);
    } else {
        let opening = if !main {
            None
        } else if unit.kind.wide_open() && length > 2.0 * PILLAR_WIDTH + 2.0 * DOOR_HALF_WIDTH {
            Some((PILLAR_WIDTH, length - PILLAR_WIDTH))
        } else {
            let half = DOOR_HALF_WIDTH.min(length * 0.5 - DOOR_JAMB);
            Some((length * 0.5 - half, length * 0.5 + half))
        };
        let glass = subtract(length, opening.as_slice());
        for &(glass_start, glass_end) in &glass {
            let middle = at((glass_start + glass_end) * 0.5);
            let half = (glass_end - glass_start) * 0.5;
            oriented_box(mesh, middle, direction, half, MULLION_HALF_WIDTH, floor, floor + KICK_HEIGHT, FRAME_COLOR, None);
            let panes = ((glass_end - glass_start) / MULLION_SPACING).ceil().max(1.0) as usize;
            for mullion in 0..=panes {
                let point = at(glass_start + (glass_end - glass_start) * mullion as f32 / panes as f32);
                mesh.beam(to_3d(point, floor), to_3d(point, floor + FRONT_TOP), MULLION_HALF_WIDTH, FRAME_COLOR);
            }
            let sheen = [to_3d(at(glass_start), floor), to_3d(at(glass_end), floor), to_3d(at(glass_end), floor + FRONT_TOP), to_3d(at(glass_start), floor + FRONT_TOP)];
            glow.quad_with_corner_colors(sheen, [GLASS_SHEEN, GLASS_SHEEN, [0; 3], [0; 3]], MATERIAL_ADDITIVE);
            collisions.storey_wall(at(glass_start), at(glass_end), run.storey);
        }
        oriented_box(mesh, at(length * 0.5), direction, length * 0.5, MULLION_HALF_WIDTH, floor + FRONT_TOP - RAIL_HEIGHT, floor + FRONT_TOP, FRAME_COLOR, None);
        if let Some((open_start, open_end)) = opening {
            // a neon outline round the doorway
            let lift = normal * DOOR_NEON_INSET;
            let corner = |along: f32, y: f32| to_3d(at(along) + lift, y);
            let top = floor + FRONT_TOP - RAIL_HEIGHT - DOOR_NEON_INSET;
            glow_beam(mesh, corner(open_start, floor), corner(open_start, top), DOOR_NEON_HALF_WIDTH, unit.color);
            neon_beam(mesh, corner(open_start, top), corner(open_end, top), DOOR_NEON_HALF_WIDTH, unit.color, true);
            glow_beam(mesh, corner(open_end, top), corner(open_end, floor), DOOR_NEON_HALF_WIDTH, unit.color);
        }
    }
    if main {
        let letters = if unit.kind.wide_open() { ANCHOR_LETTERS } else { SHOP_LETTERS };
        let y = (floor + FRONT_TOP + ceiling) * 0.5;
        sign_band(mesh, glow, start, end, y, letters, unit.name, unit.color, SIGN_BAND);
    }
}

/// A balustrade at the edge of an upper floor, the void on the outward side of `start`-`end`:
/// glass with a neon handrail, and the edge of the floor under it with a cove light.
pub(super) fn balustrade(layout: &Layout, mesh: &mut MeshBuilder, glow: &mut MeshBuilder, collisions: &mut Collisions, start: Vec2, end: Vec2) {
    let look = &layout.plan.look;
    let length = start.distance(end);
    let direction = (end - start) / length;
    let normal = out_normal(start, end);
    let floor = floor_of(1);
    let at = |along: f32| start + direction * along;
    // the edge of the floor, facing the void
    let fascia = normal * FASCIA_OFFSET;
    upright(mesh, start + fascia, end + fascia, ceiling_of(0) - DOWNSTAND, floor, look.wall, normal);
    let cove = Vec3::new(normal.x, 0.0, normal.y) * FASCIA_OFFSET * 2.0;
    neon_beam(mesh, to_3d(start, ceiling_of(0) - DOWNSTAND) + cove, to_3d(end, ceiling_of(0) - DOWNSTAND) + cove, COVE_HALF_WIDTH, look.trim, true);
    // the way onto the escalators stays open
    let cuts: Vec<(f32, f32)> = landings(layout)
        .into_iter()
        .filter(|(centre, _)| (*centre - start).perp_dot(direction).abs() < LANDING_REACH)
        .map(|(centre, half_width)| {
            let along = (centre - start).dot(direction);
            (along - half_width, along + half_width)
        })
        .collect();
    for (piece_start, piece_end) in subtract(length, &cuts) {
        let (from, to) = (at(piece_start), at(piece_end));
        let middle = at((piece_start + piece_end) * 0.5);
        oriented_box(mesh, middle, direction, (piece_end - piece_start) * 0.5, POST_HALF_WIDTH, floor, floor + BASE_RAIL_HEIGHT, FRAME_COLOR, None);
        for post in [from, to] {
            mesh.beam(to_3d(post, floor), to_3d(post, floor + BALUSTRADE_HEIGHT), POST_HALF_WIDTH, FRAME_COLOR);
        }
        neon_beam(mesh, to_3d(from, floor + BALUSTRADE_HEIGHT), to_3d(to, floor + BALUSTRADE_HEIGHT), HANDRAIL_HALF_WIDTH, look.neon, true);
        let sheen = [to_3d(from, floor), to_3d(to, floor), to_3d(to, floor + BALUSTRADE_HEIGHT), to_3d(from, floor + BALUSTRADE_HEIGHT)];
        glow.quad_with_corner_colors(sheen, [GLASS_SHEEN, GLASS_SHEEN, [0; 3], [0; 3]], MATERIAL_ADDITIVE);
        collisions.barrier(from, to, floor - BARRIER_BELOW, floor + BALUSTRADE_HEIGHT);
    }
}
