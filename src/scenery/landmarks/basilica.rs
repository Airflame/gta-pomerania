//! The co-cathedral basilica of the Assumption in Kołobrzeg (from 1300, widened to five naves in
//! the 15th century, rebuilt after 1945).
//!
//! The frame's axis runs from the west front to the apse; the parts are placed on it as the
//! outline on the map has them (along from the middle, across to the south).

use super::masonry::{band, bay, brick_box, hipped_roof, Apse, Arch, Face};
use super::parts::{buttress_step, cross, gable, turned, EAVES_DROP, ROOF_OVERHANG};
use super::GOLD;
use crate::render::{shade, to_3d, MeshBuilder, Surface};
use crate::scenery::shapes::{from_angle, upward_normal, Frame};
use macroquad::math::Vec3;
use std::f32::consts::TAU;

const BRICK: [u8; 3] = [228, 129, 91];
const NICHE: [u8; 3] = [232, 220, 198];
const GLASS: [u8; 3] = [46, 50, 66];
const DOOR: [u8; 3] = [58, 84, 74];
const COPPER: [u8; 3] = [104, 158, 138];
const FLOODLIGHT: [u8; 3] = [66, 44, 24];

/// The west block, two towers joined into one: 33 m wide, 13 m deep, 42 m to the top of its walls.
const WEST_ALONG: (f32, f32) = (-35.5, -22.5);
const WEST_ACROSS: (f32, f32) = (-15.0, 17.0);
const WEST_HEIGHT: f32 = 42.0;
/// The string course that parts the lower half, with the tall windows, from the tiers of niches.
const WEST_LOWER_TOP: f32 = 21.0;
const COURSE_HEIGHT: f32 = 0.4;
const COURSE_OUT: f32 = 0.14;
/// The front's lower half in three columns (shares of its half width): the storey of the portal,
/// then the tall windows.
const PORTAL_STOREY: f32 = 8.6;
const FRONT_COLUMNS: [(f32, f32); 3] = [(-1.0, -0.34), (-0.34, 0.34), (0.34, 1.0)];
/// The portal's orders, each set back in the one before: the opening, and how deep.
const PORTAL_ORDERS: [(Arch, f32); 3] = [(Arch::new(2.9, 0.0, 3.6, 4.1), 0.35), (Arch::new(2.45, 0.0, 3.6, 3.5), 0.35), (Arch::new(2.0, 0.0, 3.6, 2.9), 0.5)];
const LOW_WINDOW: Arch = Arch::new(0.95, 1.8, 4.2, 1.4);
const TALL_WINDOW: Arch = Arch::new(1.15, 9.6, 17.0, 2.0);
const WINDOW_DEPTH: f32 = 0.55;
/// The three tiers of niches over the course, from the bottom, a letter a bay: `n` a pair of
/// white niches, `w` a pair of windows, `.` bare wall.
const FRONT_TIERS: [&str; 3] = ["nwn.w.ww.", "nwn.w.nwn", "nwnwnnwwn"];
const SIDE_TIERS: [&str; 3] = ["n.n", "nwn", "nwn"];
/// One niche of a tier (its sill over the tier's foot), and its distance from the bay's middle.
const TIER_NICHE: Arch = Arch::new(0.62, 1.5, 4.5, 1.0);
const TIER_NICHE_OFFSET: f32 = 0.78;
const TIER_NICHE_DEPTH: f32 = 0.3;

/// The roof of the west block, and the helm over its middle: the spire's (height, radius)
/// profile, to the cross 74 m up.
const WEST_ROOF_RISE: f32 = 8.0;
const WEST_HALF_RIDGE: f32 = 9.5;
const HELM_SIDES: usize = 8;
const HELM: [(f32, f32); 6] = [(44.0, 4.6), (50.5, 3.3), (51.0, 2.6), (57.0, 2.6), (57.4, 3.2), (71.0, 0.1)];
const HELM_CROSS_HEIGHT: f32 = 3.0;
/// The dark openings of the helm's lantern.
const LANTERN_OPENING: Arch = Arch::new(0.55, 51.8, 55.2, 0.9);
const LANTERN_OPENING_OUT: f32 = 0.06;
/// The inradius of the lantern's octagon as a share of its radius.
const OCTAGON_INRADIUS: f32 = 0.924;
const LANTERN_RADIUS: f32 = 2.6;

/// The naves: three under the great roof, an aisle more on each side under a lean-to.
const NAVES_ALONG: (f32, f32) = (-22.5, 12.8);
const NAVES_ACROSS: (f32, f32) = (-12.0, 12.6);
const NAVES_HEIGHT: f32 = 17.0;
const NAVES_ROOF_RISE: f32 = 14.0;
const AISLES_ACROSS: (f32, f32) = (-21.0, 21.7);
const AISLES_HEIGHT: f32 = 11.5;
const AISLES_ROOF_TOP: f32 = 16.2;
const AISLE_BAYS: usize = 6;
/// The buttresses between the aisles' windows: a lower and an upper step (half depth, bottom, top).
const BUTTRESS_STEPS: [(f32, f32, f32); 2] = [(0.75, 0.0, 6.5), (0.45, 6.5, 10.2)];
const BUTTRESS_HALF_WIDTH: f32 = 0.6;

/// The long chancel with its polygonal end.
const CHANCEL: Apse = Apse {
    corners: &[(12.8, -6.3), (29.5, -6.2), (33.5, -3.3), (34.2, 1.5), (31.5, 5.5), (27.0, 6.8), (12.8, 6.9)],
    height: 17.0,
    ridge_end: (28.0, 0.3, 27.0),
};
/// The chancel's buttresses: along on both sides, and round the end (along, across) with the way
/// they stick out.
const CHANCEL_BUTTRESSES_ALONG: [f32; 3] = [16.6, 22.2, 26.4];
const CHANCEL_SIDES: (f32, f32) = (-6.3, 6.85);
const APSE_BUTTRESSES: [((f32, f32), (f32, f32)); 4] = [((29.9, -6.0), (0.45, -0.9)), ((33.6, -3.2), (0.9, -0.4)), ((34.1, 1.8), (0.95, 0.3)), ((31.6, 5.4), (0.7, 0.7))];
const CHANCEL_BUTTRESS_STEPS: [(f32, f32, f32); 2] = [(0.75, 0.0, 10.0), (0.45, 10.0, 15.0)];

pub(super) fn basilica(mesh: &mut MeshBuilder, glow: &mut MeshBuilder, frame: &Frame) {
    let west = frame.part(WEST_ALONG, WEST_ACROSS);
    west_block(mesh, &west);
    Face::front(&west).floodlight(glow, WEST_HEIGHT, FLOODLIGHT);
    naves(mesh, frame);
    CHANCEL.build(mesh, frame, BRICK, COPPER);
    for (half_depth, bottom, top) in CHANCEL_BUTTRESS_STEPS {
        for along in CHANCEL_BUTTRESSES_ALONG {
            for (across, out) in [(CHANCEL_SIDES.0, -frame.across), (CHANCEL_SIDES.1, frame.across)] {
                buttress_step(mesh, frame.point(along, across), out, half_depth, BUTTRESS_HALF_WIDTH, bottom, top, BRICK);
            }
        }
        for ((along, across), (out_along, out_across)) in APSE_BUTTRESSES {
            let out = (frame.axis * out_along + frame.across * out_across).normalize_or_zero();
            buttress_step(mesh, frame.point(along, across), out, half_depth, BUTTRESS_HALF_WIDTH, bottom, top, BRICK);
        }
    }
}

/// The west block: the portal and tall windows below, tiers of white niches above, a hipped roof
/// and the helm.
fn west_block(mesh: &mut MeshBuilder, west: &Frame) {
    let front = Face::front(west);
    for (column, (from, to)) in FRONT_COLUMNS.into_iter().enumerate() {
        let span = (from * front.half_width, to * front.half_width);
        let middle = (span.0 + span.1) * 0.5;
        if column == 1 {
            portal(mesh, &front, span);
        } else {
            front.arched_bay(mesh, span, (0.0, PORTAL_STOREY), middle, &LOW_WINDOW, WINDOW_DEPTH, BRICK, Some(GLASS));
        }
        front.arched_bay(mesh, span, (PORTAL_STOREY, WEST_LOWER_TOP), middle, &TALL_WINDOW, WINDOW_DEPTH, BRICK, Some(GLASS));
    }
    for side in Face::sides(west) {
        side.arched_bay(mesh, (-side.half_width, side.half_width), (0.0, WEST_LOWER_TOP), 0.0, &TALL_WINDOW, WINDOW_DEPTH, BRICK, Some(GLASS));
        tiers(mesh, &side, &SIDE_TIERS);
    }
    tiers(mesh, &front, &FRONT_TIERS);
    let back = Face::back(west);
    back.wall(mesh, (-back.half_width, back.half_width), (0.0, WEST_HEIGHT), 0.0, BRICK);
    for top in [WEST_LOWER_TOP, WEST_HEIGHT] {
        band(mesh, west, top - COURSE_HEIGHT, top, COURSE_OUT, BRICK);
    }

    hipped_roof(mesh, &west.crosswise(), WEST_HEIGHT, WEST_ROOF_RISE, WEST_HALF_RIDGE, COPPER);
    turned(mesh, west.centre, &HELM, HELM_SIDES, west.rotation(), COPPER);
    for side in 0..HELM_SIDES {
        let angle = west.rotation() + (side as f32 + 0.5) / HELM_SIDES as f32 * TAU;
        let face = Face::looking(west.centre, from_angle(angle), LANTERN_RADIUS * OCTAGON_INRADIUS, LANTERN_OPENING.half_width);
        face.arched_plate(mesh, 0.0, &LANTERN_OPENING, LANTERN_OPENING_OUT, GLASS);
    }
    let (helm_top, _) = HELM[HELM.len() - 1];
    cross(mesh, to_3d(west.centre, helm_top), HELM_CROSS_HEIGHT, to_3d(west.across, 0.0), GOLD);
}

/// The stepped west portal: orders of arches one behind the other, and the door in the last.
fn portal(mesh: &mut MeshBuilder, front: &Face, span: (f32, f32)) {
    let mut span = span;
    let mut face = *front;
    for (order, (arch, depth)) in PORTAL_ORDERS.iter().enumerate() {
        let filling = (order + 1 == PORTAL_ORDERS.len()).then_some(DOOR);
        // an order behind another only needs to fill that one's opening
        let top = if order == 0 { PORTAL_STOREY } else { PORTAL_ORDERS[order - 1].0.spring + PORTAL_ORDERS[order - 1].0.rise };
        face.arched_bay(mesh, span, (0.0, top), 0.0, arch, *depth, BRICK, filling);
        span = (-arch.half_width, arch.half_width);
        face.middle -= face.out * *depth;
    }
}

/// The tiers of paired niches and windows over the string course of the west block.
fn tiers(mesh: &mut MeshBuilder, face: &Face, rows: &[&str; 3]) {
    let tier_height = (WEST_HEIGHT - WEST_LOWER_TOP) / rows.len() as f32;
    for (tier, row) in rows.iter().enumerate() {
        let bottom = WEST_LOWER_TOP + tier as f32 * tier_height;
        let heights = (bottom, bottom + tier_height);
        for (index, kind) in row.bytes().enumerate() {
            let (left, right) = bay(-face.half_width, face.half_width, row.len(), index);
            let middle = (left + right) * 0.5;
            let filling = match kind {
                b'n' => NICHE,
                b'w' => GLASS,
                _ => {
                    face.wall(mesh, (left, right), heights, 0.0, BRICK);
                    continue;
                }
            };
            for (half, offset) in [((left, middle), -TIER_NICHE_OFFSET), ((middle, right), TIER_NICHE_OFFSET)] {
                face.arched_bay(mesh, half, heights, middle + offset, &TIER_NICHE.lifted(bottom), TIER_NICHE_DEPTH, BRICK, Some(filling));
            }
        }
    }
}

/// The naves under their great gable roof, and the outer aisles with their windows, buttresses and
/// lean-to roofs.
fn naves(mesh: &mut MeshBuilder, frame: &Frame) {
    let aisles = frame.part(NAVES_ALONG, AISLES_ACROSS);
    for face in Face::sides(&aisles) {
        let span = (-face.half_width, face.half_width);
        face.lancets(mesh, span, (0.0, AISLES_HEIGHT), AISLE_BAYS, BRICK);
        for pier in 0..=AISLE_BAYS {
            // (the outermost stand a little in from the corners)
            let right = (bay(span.0, span.1, AISLE_BAYS, pier).0).clamp(span.0 + BUTTRESS_HALF_WIDTH, span.1 - BUTTRESS_HALF_WIDTH);
            for (half_depth, bottom, top) in BUTTRESS_STEPS {
                buttress_step(mesh, face.middle + face.right * right, face.out, half_depth, BUTTRESS_HALF_WIDTH, bottom, top, BRICK);
            }
        }
    }
    for face in [Face::front(&aisles), Face::back(&aisles)] {
        face.wall(mesh, (-face.half_width, face.half_width), (0.0, AISLES_HEIGHT), 0.0, BRICK);
    }
    for (outer, inner) in [(AISLES_ACROSS.0, NAVES_ACROSS.0), (AISLES_ACROSS.1, NAVES_ACROSS.1)] {
        let overhang = ROOF_OVERHANG * outer.signum();
        let corner = |along: f32, across: f32, y: f32| to_3d(frame.point(along, across), y);
        let (start, end) = NAVES_ALONG;
        let slope = [corner(start, outer + overhang, AISLES_HEIGHT - EAVES_DROP), corner(end, outer + overhang, AISLES_HEIGHT - EAVES_DROP), corner(end, inner, AISLES_ROOF_TOP), corner(start, inner, AISLES_ROOF_TOP)];
        mesh.surface_polygon(&slope, shade(COPPER, upward_normal(slope[0], slope[1], slope[2])), Surface::SheetMetal);
        for (along, sign) in [(start, -1.0f32), (end, 1.0)] {
            let normal = to_3d(frame.axis * sign, 0.0);
            mesh.triangle(corner(along, outer, AISLES_HEIGHT), corner(along, inner, AISLES_HEIGHT), corner(along, inner, AISLES_ROOF_TOP), shade(BRICK, Vec3::new(normal.x, 0.0, normal.z)));
        }
    }
    let naves = frame.part(NAVES_ALONG, NAVES_ACROSS);
    brick_box(mesh, &naves, AISLES_HEIGHT, NAVES_HEIGHT, BRICK);
    gable(mesh, &naves, -naves.half_length, naves.half_length, naves.half_width, NAVES_HEIGHT, NAVES_ROOF_RISE, COPPER, BRICK, (true, true));
}
