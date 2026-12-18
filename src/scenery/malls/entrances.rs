//! A mall's entrances, each a door between the world and the mall's inside (its location).
//! Outside: the door frames and the closed glass doors lit from within, the canopy and its light,
//! the name over it, the landing and steps down to the ground, and the bollards. Inside: the same
//! frames, the frosted doors, and the reveal round them. Heights are above the ground floor.

use super::layout::Layout;
use super::plan::{Color, EntranceKind};
use super::Collisions;
use crate::geometry::hash01;
use crate::render::{shade, to_3d, Light, MeshBuilder, MATERIAL_ADDITIVE, MATERIAL_POOL};
use crate::scenery::lettering::lettering;
use crate::scenery::shapes::{glow_beam, neon_beam, oriented_box, oriented_box_walls};
use crate::terrain;
use crate::world::indoor::Ramp;
use crate::world::locations::Threshold;
use crate::world::NEON_COLORS;
use macroquad::math::{Vec2, Vec3};

/// Outer walls (and the landings' sides) reach this far into the ground.
pub(super) const WALL_SINK: f32 = 0.3;
/// The lining of the outer walls inside stands this far in from them, m.
pub(super) const LINING_INSET: f32 = 0.25;
/// The top of the doorways, m.
pub(super) const DOOR_TOP: f32 = 3.4;
/// Door frames: posts this thick, this far apart at most, m.
const FRAME_HALF_WIDTH: f32 = 0.08;
const DOOR_LEAF_WIDTH: f32 = 2.0;
const TRANSOM_HEIGHT: f32 = 0.25;
const FRAME_COLOR: Color = [70, 74, 86];
/// The glass of the doors in the additive pass, outside.
const GLASS_SHEEN: Color = [26, 40, 52];
/// The doors outside: frosted glass this far behind the frames' middle, m, glowing with the light
/// of the mall behind it.
const DOOR_GLASS_SETBACK: f32 = 0.05;
const DOOR_GLOW: Color = [168, 128, 160];
/// The doors inside: frosted glass.
const FROSTED_GLASS: Color = [226, 234, 246];

/// An entrance of each kind: the width of its doorway, the depth and height of its canopy, m,
/// and the height of its letters, m.
pub(super) fn entrance_size(kind: EntranceKind) -> (f32, f32, f32, f32) {
    match kind {
        EntranceKind::Main => (7.0, 4.5, 4.4, 2.2),
        EntranceKind::Side => (4.4, 2.6, 4.0, 0.7),
        EntranceKind::Unit => (4.0, 2.0, 4.0, 0.9),
    }
}
/// Canopies are this thick, reach this far beyond the doorway either side, m.
const CANOPY_THICKNESS: f32 = 0.45;
const CANOPY_OVERHANG: f32 = 1.5;
/// The light under a canopy: its strip, and the pool on the ground (radius, m).
const CANOPY_LIGHT: Color = [255, 236, 214];
const CANOPY_POOL: Color = [70, 60, 66];
const CANOPY_POOL_RADIUS: f32 = 4.0;
/// The light strip under a canopy stands this far in from its edge, this thick (half), this far
/// under it; the canopy's edge has a neon line as thick, m.
const CANOPY_STRIP_INSET: f32 = 0.4;
const CANOPY_STRIP_HALF_WIDTH: f32 = 0.06;
const CANOPY_STRIP_DROP: f32 = 0.03;
/// The pool of light reaches this share of the canopy's depth either side of its middle, this
/// far above the ground, m.
const CANOPY_POOL_DEPTH_SHARE: f32 = 0.6;
const CANOPY_POOL_LIFT: f32 = 0.05;
/// The canopy's light: from this far under its strip (m), its colour times this bright,
/// reaching this far (m) in a cone of this half angle (radians).
const CANOPY_LIGHT_BELOW: f32 = 0.1;
const CANOPY_LIGHT_BRIGHTNESS: f32 = 3.0;
const CANOPY_LIGHT_RANGE: f32 = 12.0;
const CANOPY_LIGHT_CONE: f32 = 1.25;
/// Signs over the side and unit entrances span this share of the main entrance's.
const SMALL_SIGN_SHARE: f32 = 0.4;
/// The letters over an entrance stand this far above its canopy, m, along at most this much wall.
const SIGN_ABOVE_CANOPY: f32 = 1.6;
pub(super) const SIGN_SPAN: f32 = 26.0;
/// The word for "entrance" over side entrances.
pub(super) const ENTRANCE_WORD: &str = "WEJŚCIE";

/// The landing outside a doorway is this deep at least, and the steps down from it rise this
/// much per metre at most; each step rises this much at most, m.
const LANDING_DEPTH: f32 = 2.5;
const STEPS_SLOPE: f32 = 0.5;
const STEP_RISE: f32 = 0.17;
/// The landing reaches this far beyond the doorway either side, m.
const LANDING_OVERHANG: f32 = 1.2;
const LANDING_COLOR: Color = [196, 188, 196];
/// Bollards keep cars from the doorway: this far beyond the landing, this big, with this much
/// space between them (a person passes, a car does not), m.
const BOLLARD_DISTANCE: f32 = 1.0;
const BOLLARD_HALF_SIZE: f32 = 0.14;
const BOLLARD_HEIGHT: f32 = 0.9;
const BOLLARD_SPACING: f32 = 1.25;
const BOLLARD_COLOR: Color = [92, 96, 110];
/// Each bollard has a neon band this far under its top, standing this far out of it, m.
const BOLLARD_BAND_DROP: f32 = 0.12;
const BOLLARD_BAND_OVERHANG: f32 = 0.01;
/// The band's light: from this far out in front of the bollard (m), aimed out and this much down
/// per metre out, this bright, reaching this far (m) in a cone of this half angle (radians).
const BOLLARD_LIGHT_OUT: f32 = 0.15;
const BOLLARD_LIGHT_DIP: f32 = 1.2;
const BOLLARD_LIGHT_BRIGHTNESS: f32 = 1.0;
const BOLLARD_LIGHT_RANGE: f32 = 3.5;
const BOLLARD_LIGHT_CONE: f32 = 1.1;

/// A doorway in an outer wall.
pub(super) struct Doorway {
    pub centre: Vec2,
    /// along the wall (CCW) and out of it
    pub along: Vec2,
    pub normal: Vec2,
    pub half_width: f32,
    pub kind: EntranceKind,
    /// the name over it (the unit's, for a unit's own entrance)
    pub name: &'static str,
    /// how far the wall it is in runs on either side of its middle, m
    pub room: f32,
}

impl Doorway {
    /// The door's threshold at the height `base` of the ground floor, the same in the world and
    /// in the mall's location (whose coordinates are the world's).
    pub fn threshold(&self, base: f32) -> Threshold {
        Threshold { centre: self.centre, out: self.normal, half_width: self.half_width, floor: base }
    }
}

/// The door frames: posts between the leaves, and a transom.
fn frames(mesh: &mut MeshBuilder, doorway: &Doorway) {
    let (along, centre, half_width) = (doorway.along, doorway.centre, doorway.half_width);
    let leaves = ((2.0 * half_width) / DOOR_LEAF_WIDTH).round().max(1.0) as usize;
    for post in 0..=leaves {
        let point = centre + along * (-half_width + 2.0 * half_width * post as f32 / leaves as f32);
        oriented_box(mesh, point, along, FRAME_HALF_WIDTH, FRAME_HALF_WIDTH, 0.0, DOOR_TOP, FRAME_COLOR, None);
    }
    oriented_box(mesh, centre, along, half_width, FRAME_HALF_WIDTH * 2.0, DOOR_TOP - TRANSOM_HEIGHT, DOOR_TOP, FRAME_COLOR, None);
}

/// The doors as a pane across the doorway, `setback` behind the frames' middle (towards the
/// inside), facing `facing`.
fn pane(mesh: &mut MeshBuilder, doorway: &Doorway, setback: f32, color: Color, facing: Vec2) {
    let middle = doorway.centre - doorway.normal * setback;
    let (start, end) = (middle - doorway.along * doorway.half_width, middle + doorway.along * doorway.half_width);
    mesh.quad([to_3d(start, 0.0), to_3d(end, 0.0), to_3d(end, DOOR_TOP), to_3d(start, DOOR_TOP)], shade(color, Vec3::new(facing.x, 0.0, facing.y)));
}

/// An entrance seen from outside: the door frames and the closed doors, the canopy and its light,
/// the name over it, the landing and steps down to the ground (and the `ramps` that walk on them),
/// and the bollards.
pub(super) fn outside(layout: &Layout, outside: &mut MeshBuilder, outside_glow: &mut MeshBuilder, walls: &mut Vec<(Vec2, Vec2)>, ramps: &mut Vec<Ramp>, doorway: &Doorway) {
    let look = &layout.plan.look;
    let (_, canopy_depth, canopy_height, letter_height) = entrance_size(doorway.kind);
    let (along, normal, centre, half_width) = (doorway.along, doorway.normal, doorway.centre, doorway.half_width);
    let ground = |point: Vec2| terrain::height(point) - layout.base;
    frames(outside, doorway);
    // the doors, closed: frosted glass glowing with the mall behind it, a sheen fading up it
    let first = outside.vertices.len();
    pane(outside, doorway, DOOR_GLASS_SETBACK, DOOR_GLOW, normal);
    outside.mark_self_lit(first, DOOR_GLOW);
    outside_glow.quad_with_corner_colors(
        [to_3d(centre - along * half_width, 0.0), to_3d(centre + along * half_width, 0.0), to_3d(centre + along * half_width, DOOR_TOP), to_3d(centre - along * half_width, DOOR_TOP)],
        [GLASS_SHEEN, GLASS_SHEEN, [0, 0, 0], [0, 0, 0]],
        MATERIAL_ADDITIVE,
    );
    // the canopy, its light and the pool of light under it
    let canopy_half_width = half_width + CANOPY_OVERHANG;
    oriented_box(outside, centre + normal * (canopy_depth * 0.5), along, canopy_half_width, canopy_depth * 0.5, canopy_height, canopy_height + CANOPY_THICKNESS, look.band, None);
    let strip = centre + normal * (canopy_depth - CANOPY_STRIP_INSET);
    let strip_y = canopy_height - CANOPY_STRIP_DROP;
    glow_beam(outside, to_3d(strip - along * canopy_half_width, strip_y), to_3d(strip + along * canopy_half_width, strip_y), CANOPY_STRIP_HALF_WIDTH, CANOPY_LIGHT);
    let edge_glow = centre + normal * canopy_depth;
    neon_beam(outside, to_3d(edge_glow - along * canopy_half_width, canopy_height + CANOPY_THICKNESS * 0.5), to_3d(edge_glow + along * canopy_half_width, canopy_height + CANOPY_THICKNESS * 0.5), CANOPY_STRIP_HALF_WIDTH, look.trim, false);
    let pool = centre + normal * (canopy_depth * 0.5);
    outside_glow.glow_fan(to_3d(pool, ground(pool).max(0.0) + CANOPY_POOL_LIFT), Vec3::new(along.x, 0.0, along.y) * CANOPY_POOL_RADIUS, Vec3::new(normal.x, 0.0, normal.y) * (canopy_depth * CANOPY_POOL_DEPTH_SHARE), CANOPY_POOL, MATERIAL_POOL);
    outside_glow.light(Light::downward(to_3d(strip, strip_y - CANOPY_LIGHT_BELOW), CANOPY_LIGHT, CANOPY_LIGHT_BRIGHTNESS, CANOPY_LIGHT_RANGE, CANOPY_LIGHT_CONE));
    // the name over it
    let sign_y = canopy_height + CANOPY_THICKNESS + SIGN_ABOVE_CANOPY + letter_height * 0.5;
    let span = half_width.max(SIGN_SPAN * 0.5 * if doorway.kind == EntranceKind::Main { 1.0 } else { SMALL_SIGN_SHARE }).min(doorway.room);
    let color = match doorway.kind {
        EntranceKind::Main => look.trim,
        _ => NEON_COLORS[(hash01(centre.x, centre.y, 41) * NEON_COLORS.len() as f32) as usize % NEON_COLORS.len()],
    };
    lettering(outside, outside_glow, centre - along * span, centre + along * span, sign_y, letter_height, &doorway.name.to_uppercase(), color);
    // the landing and the steps down from it, and what walks on them
    let landing_half_width = half_width + LANDING_OVERHANG;
    let foot_ground = |depth: f32| ground(centre + normal * depth).min(ground(centre + normal * depth - along * landing_half_width)).min(ground(centre + normal * depth + along * landing_half_width));
    let drop = (-foot_ground(LANDING_DEPTH)).max(0.0);
    let flat = LANDING_DEPTH * 0.5;
    let depth = LANDING_DEPTH.max(flat + drop / STEPS_SLOPE);
    let steps = (drop / STEP_RISE).ceil().max(1.0) as usize;
    let low = foot_ground(depth).min(0.0) - WALL_SINK;
    oriented_box(outside, centre + normal * (flat * 0.5), along, landing_half_width, flat * 0.5, low, 0.0, LANDING_COLOR, None);
    for step in 0..steps {
        let (near, far) = (flat + (depth - flat) * step as f32 / steps as f32, flat + (depth - flat) * (step + 1) as f32 / steps as f32);
        let top = -drop * step as f32 / steps as f32;
        oriented_box(outside, centre + normal * ((near + far) * 0.5), along, landing_half_width, (far - near) * 0.5, low, top, LANDING_COLOR, None);
    }
    let ramp = |near: f32, far: f32, far_height: f32| Ramp { centre: centre + normal * ((near + far) * 0.5), axis: -normal, half_length: (far - near) * 0.5, half_width: landing_half_width, start_height: far_height, end_height: 0.0, conveyor: 0.0 };
    ramps.push(ramp(0.0, flat, 0.0));
    ramps.push(ramp(flat, depth, -drop));
    // bollards across the way in
    let row = centre + normal * (depth + BOLLARD_DISTANCE);
    let count = ((2.0 * landing_half_width) / BOLLARD_SPACING).ceil() as usize + 1;
    for index in 0..count {
        let point = row + along * (-landing_half_width + 2.0 * landing_half_width * index as f32 / (count - 1) as f32);
        let foot = ground(point);
        oriented_box(outside, point, along, BOLLARD_HALF_SIZE, BOLLARD_HALF_SIZE, foot - WALL_SINK, foot + BOLLARD_HEIGHT, BOLLARD_COLOR, None);
        let band = to_3d(point, foot + BOLLARD_HEIGHT - BOLLARD_BAND_DROP);
        let half = Vec3::new(along.x, 0.0, along.y) * BOLLARD_HALF_SIZE;
        glow_beam(outside, band - half, band + half, BOLLARD_HALF_SIZE + BOLLARD_BAND_OVERHANG, look.trim);
        // the band's light on the paving before the bollard
        let out = Vec3::new(normal.x, 0.0, normal.y);
        let lamp = band + out * (BOLLARD_HALF_SIZE + BOLLARD_LIGHT_OUT);
        outside.light(Light::aimed(lamp, out + Vec3::NEG_Y * BOLLARD_LIGHT_DIP, look.trim, BOLLARD_LIGHT_BRIGHTNESS, BOLLARD_LIGHT_RANGE, BOLLARD_LIGHT_CONE).nearby());
        oriented_box_walls(walls, point, along, BOLLARD_HALF_SIZE, BOLLARD_HALF_SIZE);
    }
}

/// An entrance seen from inside: the door frames, the closed doors, and the reveal between them
/// and the lining: a soffit and the jambs, walls to walk into.
pub(super) fn inside(layout: &Layout, inside: &mut MeshBuilder, collisions: &mut Collisions, doorway: &Doorway) {
    let look = &layout.plan.look;
    let (along, normal, centre, half_width) = (doorway.along, doorway.normal, doorway.centre, doorway.half_width);
    frames(inside, doorway);
    pane(inside, doorway, 0.0, FROSTED_GLASS, -normal);
    let inset = normal * LINING_INSET;
    let (left, right) = (centre - along * half_width, centre + along * half_width);
    inside.flat_quad(left, right, right - inset, left - inset, DOOR_TOP, look.ceiling);
    for (side, facing) in [(left, along), (right, -along)] {
        super::rooms::upright(inside, side, side - inset, 0.0, DOOR_TOP, look.wall, facing);
        collisions.storey_wall(side, side - inset, 0);
    }
    collisions.storey_wall(left, right, 0);
}
