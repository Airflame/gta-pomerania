//! The Gothic town gates that can still be driven or walked through: Brama Koszalińska (1453) and
//! Brama Słupska (1458) in Sławno, and Brama Połczyńska (14th century) in Białogard.
//!
//! A gate's frame has its axis along the way through it.

use super::masonry::{band, bay, hipped_roof, walls_with_passages, Arch, Face};
use crate::render::{to_3d, MeshBuilder};
use crate::scenery::shapes::{oriented_box, Frame};
use macroquad::math::{Vec2, Vec3};

const ROOF: [u8; 3] = [170, 84, 56];
const GLASS: [u8; 3] = [44, 48, 62];
const FLOODLIGHT: [u8; 3] = [64, 44, 22];
/// The passages' walls reach this far past the gate's faces (so that they cut them), m.
const PASSAGE_REACH: f32 = 0.5;
/// The cornice under the eaves: its height and how far it stands out.
const CORNICE_HEIGHT: f32 = 0.35;
const CORNICE_OUT: f32 = 0.16;

/// Collision walls of a gate with a passage of `half_width` along its axis.
fn gate_walls(walls: &mut Vec<(Vec2, Vec2)>, frame: &Frame, half_width: f32) {
    let (length, width) = (frame.half_length, frame.half_width);
    let ring = [(-length, -width), (length, -width), (length, width), (-length, width)].map(|(along, across)| frame.point(along, across));
    let passage = frame.part((-length - PASSAGE_REACH, length + PASSAGE_REACH), (-half_width, half_width));
    walls_with_passages(walls, &[&ring], &[passage]);
}

/// The ground storey of a gate: an arched passage right through, and plain flanks.
fn passage_storey(mesh: &mut MeshBuilder, frame: &Frame, arch: &Arch, top: f32, brick: [u8; 3]) {
    let whole = (-frame.half_width, frame.half_width);
    // the front bay's reveals are the passage's walls and vault
    Face::front(frame).arched_bay(mesh, whole, (0.0, top), 0.0, arch, 2.0 * frame.half_length, brick, None);
    Face::back(frame).arched_bay(mesh, whole, (0.0, top), 0.0, arch, 0.0, brick, None);
}

const SLAWNO_BRICK: [u8; 3] = [195, 110, 86];
const SLAWNO_NICHE: [u8; 3] = [169, 93, 77];
const SLAWNO_PLASTER: [u8; 3] = [214, 198, 176];
const SLAWNO_EAVES: f32 = 19.5;
const SLAWNO_GROUND_STOREY: f32 = 6.0;
const SLAWNO_PASSAGE: Arch = Arch::new(2.2, 0.0, 2.1, 2.7);
/// Two blind arches on each flank of the ground storey.
const SLAWNO_FLANK_ARCH: Arch = Arch::new(1.7, 0.0, 2.4, 2.1);
const SLAWNO_FLANK_ARCH_DEPTH: f32 = 0.3;
/// The tall blind niches over the four upper storeys: their half width as a share of a bay, their
/// feet, the springing and the rise of their arches, and their depth. Each is parted by a mullion
/// up to a plastered roundel under the arch.
const SLAWNO_NICHE_SHARE: f32 = 0.33;
const SLAWNO_NICHE_SILL: f32 = 6.5;
const SLAWNO_NICHE_SPRING: f32 = 17.7;
const SLAWNO_NICHE_RISE: f32 = 0.8;
const SLAWNO_NICHE_DEPTH: f32 = 0.28;
const SLAWNO_MULLION_HALF_WIDTH: f32 = 0.09;
const SLAWNO_MULLION_OUT: f32 = 0.16;
const SLAWNO_ROUNDEL: Arch = Arch::new(0.36, 17.25, 17.6, 0.55);
const SLAWNO_ROUNDEL_OUT: f32 = 0.06;
/// The small windows in the two middle niches, one on each side of the mullion: where the four
/// rows start, their height, and how far from the niche's middle they reach.
const SLAWNO_WINDOW_ROWS: [f32; 4] = [7.5, 10.3, 13.1, 15.6];
const SLAWNO_WINDOW_HEIGHT: f32 = 1.1;
const SLAWNO_WINDOW_SPAN: (f32, f32) = (0.12, 0.42);
const SLAWNO_WINDOW_OUT: f32 = 0.05;
const SLAWNO_ROOF_RISE: f32 = 6.2;
const SLAWNO_HALF_RIDGE: f32 = 0.5;
/// The chimneys of Brama Słupska: this far from the middle across the gate, this thick, between
/// these heights.
const CHIMNEY_ACROSS: f32 = 2.1;
const CHIMNEY_HALF_SIDE: f32 = 0.45;
const CHIMNEY_HEIGHTS: (f32, f32) = (22.0, 25.4);

/// One of the two gates of Sławno: a tower nearly square in plan, five storeys high, its upper four
/// behind tall blind niches, under a tiled pyramid roof.
pub(super) fn slawno_gate(mesh: &mut MeshBuilder, glow: &mut MeshBuilder, walls: &mut Vec<(Vec2, Vec2)>, frame: &Frame, niches: usize, chimneys: bool) {
    gate_walls(walls, frame, SLAWNO_PASSAGE.half_width);
    passage_storey(mesh, frame, &SLAWNO_PASSAGE, SLAWNO_GROUND_STOREY, SLAWNO_BRICK);
    for flank in Face::sides(frame) {
        flank.arcade(mesh, (-flank.half_width, flank.half_width), (0.0, SLAWNO_GROUND_STOREY), 2, &SLAWNO_FLANK_ARCH, SLAWNO_FLANK_ARCH_DEPTH, SLAWNO_BRICK, SLAWNO_NICHE);
    }
    for face in Face::all(frame) {
        let span = (-face.half_width, face.half_width);
        let half_bay = face.half_width / niches as f32;
        let arch = Arch::new(half_bay * 2.0 * SLAWNO_NICHE_SHARE, SLAWNO_NICHE_SILL, SLAWNO_NICHE_SPRING, SLAWNO_NICHE_RISE);
        face.arcade(mesh, span, (SLAWNO_GROUND_STOREY, SLAWNO_EAVES), niches, &arch, SLAWNO_NICHE_DEPTH, SLAWNO_BRICK, SLAWNO_NICHE);
        let recessed = Face { middle: face.middle - face.out * SLAWNO_NICHE_DEPTH, ..face };
        for niche in 0..niches {
            let (left, right) = bay(span.0, span.1, niches, niche);
            let middle = (left + right) * 0.5;
            recessed.plate(mesh, (middle - SLAWNO_MULLION_HALF_WIDTH, middle + SLAWNO_MULLION_HALF_WIDTH), (SLAWNO_NICHE_SILL, SLAWNO_ROUNDEL.sill), SLAWNO_MULLION_OUT, SLAWNO_BRICK);
            recessed.arched_plate(mesh, middle, &SLAWNO_ROUNDEL, SLAWNO_ROUNDEL_OUT, SLAWNO_PLASTER);
            if niche + 1 != niches / 2 && niche != niches / 2 {
                continue;
            }
            let (near, far) = SLAWNO_WINDOW_SPAN;
            for bottom in SLAWNO_WINDOW_ROWS {
                for pane in [(middle - far, middle - near), (middle + near, middle + far)] {
                    recessed.plate(mesh, pane, (bottom, bottom + SLAWNO_WINDOW_HEIGHT), SLAWNO_WINDOW_OUT, GLASS);
                }
            }
        }
    }
    band(mesh, frame, SLAWNO_EAVES - CORNICE_HEIGHT, SLAWNO_EAVES, CORNICE_OUT, SLAWNO_BRICK);
    hipped_roof(mesh, frame, SLAWNO_EAVES, SLAWNO_ROOF_RISE, SLAWNO_HALF_RIDGE, ROOF);
    if chimneys {
        for side in [-CHIMNEY_ACROSS, CHIMNEY_ACROSS] {
            oriented_box(mesh, frame.point(0.0, side), frame.axis, CHIMNEY_HALF_SIDE, CHIMNEY_HALF_SIDE, CHIMNEY_HEIGHTS.0, CHIMNEY_HEIGHTS.1, SLAWNO_BRICK, None);
        }
    }
    for face in [Face::front(frame), Face::back(frame)] {
        face.floodlight(glow, SLAWNO_EAVES, FLOODLIGHT);
    }
}

const BIALOGARD_BRICK: [u8; 3] = [214, 115, 84];
const BIALOGARD_NICHE: [u8; 3] = [181, 96, 74];
const BIALOGARD_EAVES: f32 = 10.3;
const BIALOGARD_GROUND_STOREY: f32 = 5.9;
const BIALOGARD_PASSAGE: Arch = Arch::new(2.3, 0.0, 2.2, 2.8);
/// The town side's three niches: (from, to across the face, half width). The middle one holds two
/// windows, the others one.
const TOWN_NICHES: [(f32, f32, f32); 3] = [(-4.02, -1.6, 0.75), (-1.6, 1.6, 1.15), (1.6, 4.02, 0.75)];
const TOWN_NICHE_SILL: f32 = 6.5;
const TOWN_NICHE_SPRING: f32 = 8.1;
const TOWN_NICHE_RISE: f32 = 1.45;
const BIALOGARD_NICHE_DEPTH: f32 = 0.3;
const TOWN_WINDOW: Arch = Arch::new(0.38, 6.8, 8.0, 0.5);
/// The middle niche's windows stand this far from its middle.
const TOWN_WINDOW_OFFSET: f32 = 0.52;
const WINDOW_OUT: f32 = 0.05;
/// The moulded pilasters between the niches: their half width and how far they stand out.
const PILASTER_HALF_WIDTH: f32 = 0.16;
const PILASTER_OUT: f32 = 0.14;
/// The outer side's row of slender niches, and the loopholes in the two beside the middle one.
const OUTER_NICHES: usize = 7;
const OUTER_NICHE: Arch = Arch::new(0.4, 6.4, 8.8, 0.65);
const LOOPHOLE_HALF_WIDTH: f32 = 0.08;
const LOOPHOLE_HEIGHTS: (f32, f32) = (7.3, 8.3);
/// The frieze of crossed bricks over the passage: between these heights, its zigzag this wide,
/// standing out this far on bars this thick.
const FRIEZE: (f32, f32) = (5.3, 5.75);
const FRIEZE_PITCH: f32 = 0.45;
const FRIEZE_OUT: f32 = 0.05;
const FRIEZE_HALF_WIDTH: f32 = 0.05;
const FRIEZE_COLOR: [u8; 3] = [112, 60, 50];
/// The small door beside the passage on the town side.
const SIDE_DOOR: Arch = Arch::new(0.5, 0.0, 1.7, 0.4);
const SIDE_DOOR_ACROSS: f32 = 3.3;
const SIDE_DOOR_COLOR: [u8; 3] = [104, 44, 38];
const BIALOGARD_ROOF_RISE: f32 = 3.5;
const BIALOGARD_HALF_RIDGE: f32 = 1.8;
/// The weather vanes on the ends of the ridge: the mast, and the vane's length.
const VANE_HEIGHT: f32 = 1.5;
const VANE_HALF_WIDTH: f32 = 0.035;
const VANE_LENGTH: f32 = 0.5;
const VANE_COLOR: [u8; 3] = [70, 66, 66];

/// A zigzag of bricks along the whole of a face.
fn frieze(mesh: &mut MeshBuilder, face: &Face) {
    let pieces = (2.0 * face.half_width / FRIEZE_PITCH) as usize;
    for piece in 0..pieces {
        let (left, right) = bay(-face.half_width, face.half_width, pieces, piece);
        let (from, to) = if piece % 2 == 0 { FRIEZE } else { (FRIEZE.1, FRIEZE.0) };
        mesh.beam(face.point(left, FRIEZE_OUT, from), face.point(right, FRIEZE_OUT, to), FRIEZE_HALF_WIDTH, FRIEZE_COLOR);
    }
}

/// Brama Połczyńska (the High Gate) in Białogard: two storeys over a wide pointed passage, with
/// large windowed niches towards the town (the start of the axis) and slender blind ones with
/// loopholes on the outer side, under a hipped roof with two weather vanes.
pub(super) fn bialogard_gate(mesh: &mut MeshBuilder, glow: &mut MeshBuilder, walls: &mut Vec<(Vec2, Vec2)>, frame: &Frame) {
    gate_walls(walls, frame, BIALOGARD_PASSAGE.half_width);
    passage_storey(mesh, frame, &BIALOGARD_PASSAGE, BIALOGARD_GROUND_STOREY, BIALOGARD_BRICK);
    let upper = (BIALOGARD_GROUND_STOREY, BIALOGARD_EAVES);
    for flank in Face::sides(frame) {
        flank.wall(mesh, (-flank.half_width, flank.half_width), (0.0, BIALOGARD_EAVES), 0.0, BIALOGARD_BRICK);
    }

    let town = Face::front(frame);
    let recessed = Face { middle: town.middle - town.out * BIALOGARD_NICHE_DEPTH, ..town };
    // the niches are laid out on a face of this half width
    let scale = town.half_width / TOWN_NICHES[2].1;
    for (left, right, half_width) in TOWN_NICHES {
        let middle = (left + right) * 0.5 * scale;
        let arch = Arch::new(half_width, TOWN_NICHE_SILL, TOWN_NICHE_SPRING, TOWN_NICHE_RISE);
        town.arched_bay(mesh, (left * scale, right * scale), upper, middle, &arch, BIALOGARD_NICHE_DEPTH, BIALOGARD_BRICK, Some(BIALOGARD_NICHE));
        let windows: &[f32] = if half_width > 1.0 { &[-TOWN_WINDOW_OFFSET, TOWN_WINDOW_OFFSET] } else { &[0.0] };
        for offset in windows {
            recessed.arched_plate(mesh, middle + offset, &TOWN_WINDOW, WINDOW_OUT, GLASS);
        }
        for edge in [left * scale, right * scale] {
            town.plate(mesh, (edge - PILASTER_HALF_WIDTH, edge + PILASTER_HALF_WIDTH), upper, PILASTER_OUT, BIALOGARD_BRICK);
        }
    }
    town.arched_plate(mesh, SIDE_DOOR_ACROSS, &SIDE_DOOR, WINDOW_OUT, SIDE_DOOR_COLOR);

    let outer = Face::back(frame);
    outer.arcade(mesh, (-outer.half_width, outer.half_width), upper, OUTER_NICHES, &OUTER_NICHE, BIALOGARD_NICHE_DEPTH, BIALOGARD_BRICK, BIALOGARD_NICHE);
    let recessed = Face { middle: outer.middle - outer.out * BIALOGARD_NICHE_DEPTH, ..outer };
    for niche in [OUTER_NICHES / 2 - 1, OUTER_NICHES / 2 + 1] {
        let (left, right) = bay(-outer.half_width, outer.half_width, OUTER_NICHES, niche);
        let middle = (left + right) * 0.5;
        recessed.plate(mesh, (middle - LOOPHOLE_HALF_WIDTH, middle + LOOPHOLE_HALF_WIDTH), LOOPHOLE_HEIGHTS, WINDOW_OUT, GLASS);
    }

    for face in [town, outer] {
        frieze(mesh, &face);
        face.floodlight(glow, BIALOGARD_EAVES, FLOODLIGHT);
    }
    band(mesh, frame, BIALOGARD_EAVES - CORNICE_HEIGHT, BIALOGARD_EAVES, CORNICE_OUT, BIALOGARD_BRICK);
    // the ridge runs across the way through
    let crosswise = frame.crosswise();
    hipped_roof(mesh, &crosswise, BIALOGARD_EAVES, BIALOGARD_ROOF_RISE, BIALOGARD_HALF_RIDGE, ROOF);
    for end in [-BIALOGARD_HALF_RIDGE, BIALOGARD_HALF_RIDGE] {
        let foot = to_3d(crosswise.point(end, 0.0), BIALOGARD_EAVES + BIALOGARD_ROOF_RISE);
        let top = foot + Vec3::Y * VANE_HEIGHT;
        mesh.beam(foot, top, VANE_HALF_WIDTH, VANE_COLOR);
        mesh.beam(top, top + to_3d(crosswise.axis * VANE_LENGTH, 0.0), VANE_HALF_WIDTH, VANE_COLOR);
    }
}
