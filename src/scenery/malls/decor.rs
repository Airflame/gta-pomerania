//! The escalators (with the ramps that carry people up and down them), the orb lamps hanging in
//! the voids, and where the dressing (`dressing`) stands. Heights are above the ground floor.

use super::dressing::{self, BENCH_HALF_DEPTH, BENCH_HALF_LENGTH, BUST_PLINTH_HALF_SIZE, ISLAND_RADIUS, LONG_PLANTER_HALF_LENGTH, LONG_PLANTER_HALF_WIDTH, PLANTER_RADIUS};
use super::layout::{Cell, Layout};
use super::plan::{Color, DecorKind};
use super::{floor_of, Collisions, BARRIER_BELOW, ROOF, STOREY_HEIGHT};
use crate::geometry::hash01;
use crate::render::{shade, to_3d, Light, MeshBuilder, MATERIAL_ADDITIVE};
use crate::scenery::shapes::neon_beam;
use crate::world::indoor::Ramp;
use crate::world::perp;
use macroquad::math::{Vec2, Vec3};

/// An escalator: how far it runs to climb a storey, the half width of its treads and of the
/// whole (with its balustrades), and how fast it carries people, m and m/s.
pub(super) const ESCALATOR_RUN: f32 = 10.4;
const TREAD_HALF_WIDTH: f32 = 0.55;
const ESCALATOR_HALF_WIDTH: f32 = 0.8;
const CONVEYOR_SPEED: f32 = 0.6;
/// The truss under the treads is this deep; the balustrades this high, m.
const TRUSS_DEPTH: f32 = 1.0;
const ESCALATOR_RAIL_HEIGHT: f32 = 1.0;
/// People walk under an escalator as far as its truss is this high over the floor, m.
const ESCALATOR_HEADROOM: f32 = 2.1;
/// Lines across the treads this far apart, this thick (half), this far above them, m.
const TREAD_LINE_SPACING: f32 = 0.4;
const TREAD_LINE_HALF_WIDTH: f32 = 0.03;
const TREAD_LINE_LIFT: f32 = 0.01;
const TREAD_COLOR: Color = [62, 62, 74];
const TREAD_LINE_COLOR: Color = [150, 150, 164];
const TRUSS_COLOR: Color = [232, 228, 240];
const HANDRAIL_COLOR: Color = [30, 30, 36];
const HANDRAIL_HALF_WIDTH: f32 = 0.05;
/// The neon along the foot of an escalator's balustrades: this high, this thick (half), m.
const SKIRT_NEON_HEIGHT: f32 = 0.12;
const SKIRT_NEON_HALF_WIDTH: f32 = 0.03;
/// The glass of the escalator's balustrades in the additive pass.
const GLASS_SHEEN: Color = [26, 22, 36];

/// Orb lamps hang over every this many cells of a void, from this high up to halfway to the roof
/// (by a hash), on a cable this thick (half), m; the orbs are this big (radius, m), with this
/// many sides, in these colours.
const ORB_EVERY: usize = 3;
const ORB_HEIGHT: f32 = 8.4;
const ORB_RADIUS: f32 = 0.45;
const ORB_SIDES: usize = 10;
const CABLE_HALF_WIDTH: f32 = 0.012;
const CABLE_COLOR: Color = [60, 60, 70];
const ORB_COLORS: [Color; 3] = [[255, 180, 220], [170, 255, 230], [210, 190, 255]];
/// The halo round an orb, as wide as this many times the orb, at this share of its colour.
const ORB_HALO_SCALE: f32 = 3.5;
const ORB_HALO_DIVISOR: u8 = 4;
/// An orb's light, shining down on the floor under it from just below it: its colour times this
/// bright, reaching this far below it (m), in a cone of this half angle (radians).
const ORB_LIGHT_BRIGHTNESS: f32 = 1.6;
const ORB_LIGHT_REACH: f32 = 12.0;
const ORB_LIGHT_CONE: f32 = 1.3;

/// Where each escalator starts and ends, which way it climbs, and its conveyor's speed.
struct Flight {
    foot: Vec2,
    direction: Vec2,
    conveyor: f32,
}

fn flights(layout: &Layout) -> Vec<Flight> {
    let frame = layout.grid.frame;
    layout
        .plan
        .escalators
        .iter()
        .map(|escalator| {
            let (along, across) = escalator.climbs.direction();
            Flight { foot: layout.point(escalator.foot.0, escalator.foot.1), direction: frame.axis * along + frame.across * across, conveyor: if escalator.up { CONVEYOR_SPEED } else { -CONVEYOR_SPEED } }
        })
        .collect()
}

/// The tops of the escalators, where the balustrades open for them: the middle of the top end
/// and the half width to leave open.
pub(super) fn landings(layout: &Layout) -> Vec<(Vec2, f32)> {
    flights(layout).into_iter().map(|flight| (flight.foot + flight.direction * ESCALATOR_RUN, ESCALATOR_HALF_WIDTH)).collect()
}

/// Hash salts: a palm's turn, an orb's height.
const PALM_SALT: u32 = 5;
const ORB_SALT: u32 = 61;
const ISLAND_SALT: u32 = 9;

/// Builds the escalators, the orb lamps and the dressing.
pub(super) fn build(layout: &Layout, mesh: &mut MeshBuilder, glow: &mut MeshBuilder, collisions: &mut Collisions) {
    for flight in flights(layout) {
        escalator(layout, mesh, glow, collisions, &flight);
    }
    orbs(layout, mesh, glow);
    for decor in layout.plan.decor {
        let point = layout.point(decor.at.0, decor.at.1);
        let floor = floor_of(decor.storey);
        let axis = layout.grid.frame.axis;
        let mut piece = MeshBuilder::new();
        let mut piece_glow = MeshBuilder::new();
        match decor.kind {
            DecorKind::Palm => dressing::palm(&mut piece, point, axis, hash01(point.x, point.y, PALM_SALT)),
            DecorKind::Fountain(radius) => dressing::fountain(&mut piece, &mut piece_glow, point, radius, layout.plan.look.neon),
            DecorKind::Bust => dressing::bust(&mut piece, &mut piece_glow, point, axis, layout.plan.look.trim),
            DecorKind::Bench { across } => dressing::bench(&mut piece, point, if across { perp(axis) } else { axis }),
            DecorKind::Planter { across } => dressing::planter(&mut piece, point, if across { perp(axis) } else { axis }),
            DecorKind::Island => dressing::island(&mut piece, point, axis, hash01(point.x, point.y, ISLAND_SALT)),
        }
        let reach = footprint(decor.kind);
        let corners = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)].map(|(along, side)| {
            let (half_length, half_width) = reach;
            let direction = match decor.kind {
                DecorKind::Bench { across: true } | DecorKind::Planter { across: true } => perp(axis),
                _ => axis,
            };
            point + direction * (along * half_length) + perp(direction) * (side * half_width)
        });
        collisions.block(corners, decor.storey);
        lift(&mut piece, floor);
        lift(&mut piece_glow, floor);
        mesh.extend(&piece);
        glow.extend(&piece_glow);
    }
}

/// Moves a piece up to a storey's floor.
pub(super) fn lift(piece: &mut MeshBuilder, floor: f32) {
    for vertex in &mut piece.vertices {
        vertex.position[1] += floor;
    }
    piece.min.y += floor;
    piece.max.y += floor;
}

/// What a piece of decor keeps people from: half its length and width, m.
fn footprint(kind: DecorKind) -> (f32, f32) {
    match kind {
        DecorKind::Palm => (PLANTER_RADIUS, PLANTER_RADIUS),
        DecorKind::Fountain(radius) => (radius, radius),
        DecorKind::Bust => (BUST_PLINTH_HALF_SIZE, BUST_PLINTH_HALF_SIZE),
        DecorKind::Bench { .. } => (BENCH_HALF_LENGTH, BENCH_HALF_DEPTH),
        DecorKind::Planter { .. } => (LONG_PLANTER_HALF_LENGTH, LONG_PLANTER_HALF_WIDTH),
        DecorKind::Island => (ISLAND_RADIUS, ISLAND_RADIUS),
    }
}

/// An escalator: treads on a truss between glass balustrades with black handrails and neon along
/// their feet; a ramp that carries people, and walls along its sides and under its low end.
fn escalator(layout: &Layout, mesh: &mut MeshBuilder, glow: &mut MeshBuilder, collisions: &mut Collisions, flight: &Flight) {
    let (foot, direction) = (flight.foot, flight.direction);
    let side = perp(direction);
    let top = foot + direction * ESCALATOR_RUN;
    let point = |along: f32, across: f32| {
        let y = STOREY_HEIGHT * (along / ESCALATOR_RUN);
        to_3d(foot + direction * along + side * across, y)
    };
    // the treads and the lines across them
    mesh.quad([point(0.0, -TREAD_HALF_WIDTH), point(ESCALATOR_RUN, -TREAD_HALF_WIDTH), point(ESCALATOR_RUN, TREAD_HALF_WIDTH), point(0.0, TREAD_HALF_WIDTH)], shade(TREAD_COLOR, Vec3::Y));
    let lines = (ESCALATOR_RUN / TREAD_LINE_SPACING) as usize;
    for line in 1..lines {
        let along = line as f32 * TREAD_LINE_SPACING;
        let lift = Vec3::Y * TREAD_LINE_LIFT;
        mesh.quad(
            [point(along - TREAD_LINE_HALF_WIDTH, -TREAD_HALF_WIDTH) + lift, point(along + TREAD_LINE_HALF_WIDTH, -TREAD_HALF_WIDTH) + lift, point(along + TREAD_LINE_HALF_WIDTH, TREAD_HALF_WIDTH) + lift, point(along - TREAD_LINE_HALF_WIDTH, TREAD_HALF_WIDTH) + lift],
            shade(TREAD_LINE_COLOR, Vec3::Y),
        );
    }
    // the truss: its sides and underside
    let below = Vec3::Y * -TRUSS_DEPTH;
    for across in [-ESCALATOR_HALF_WIDTH, ESCALATOR_HALF_WIDTH] {
        let facing = side * across.signum();
        mesh.quad([point(0.0, across) + below, point(ESCALATOR_RUN, across) + below, point(ESCALATOR_RUN, across), point(0.0, across)], shade(TRUSS_COLOR, Vec3::new(facing.x, 0.0, facing.y)));
    }
    mesh.quad([point(0.0, -ESCALATOR_HALF_WIDTH) + below, point(ESCALATOR_RUN, -ESCALATOR_HALF_WIDTH) + below, point(ESCALATOR_RUN, ESCALATOR_HALF_WIDTH) + below, point(0.0, ESCALATOR_HALF_WIDTH) + below], shade(TRUSS_COLOR, -Vec3::Y));
    // the decks either side of the treads, the glass, the handrails and the neon
    for across in [-1.0f32, 1.0] {
        let (inner, outer) = (across * TREAD_HALF_WIDTH, across * ESCALATOR_HALF_WIDTH);
        mesh.quad([point(0.0, inner), point(ESCALATOR_RUN, inner), point(ESCALATOR_RUN, outer), point(0.0, outer)], shade(TRUSS_COLOR, Vec3::Y));
        let rail = (inner + outer) * 0.5;
        let up = Vec3::Y * ESCALATOR_RAIL_HEIGHT;
        glow.quad_with_corner_colors([point(0.0, rail), point(ESCALATOR_RUN, rail), point(ESCALATOR_RUN, rail) + up, point(0.0, rail) + up], [GLASS_SHEEN, GLASS_SHEEN, [0; 3], [0; 3]], MATERIAL_ADDITIVE);
        mesh.beam(point(0.0, rail) + up, point(ESCALATOR_RUN, rail) + up, HANDRAIL_HALF_WIDTH, HANDRAIL_COLOR);
        let neon = Vec3::Y * SKIRT_NEON_HEIGHT;
        neon_beam(mesh, point(0.0, inner) + neon, point(ESCALATOR_RUN, inner) + neon, SKIRT_NEON_HALF_WIDTH, layout.plan.look.neon, true);
        // the walls along its sides
        let (side_start, side_end) = (foot + side * outer, top + side * outer);
        collisions.barrier(side_start, side_end, -BARRIER_BELOW, STOREY_HEIGHT + ESCALATOR_RAIL_HEIGHT);
    }
    // and across it underneath, where it comes down too low (those riding it pass over this)
    let low = foot + direction * (ESCALATOR_RUN * (ESCALATOR_HEADROOM + TRUSS_DEPTH) / STOREY_HEIGHT);
    collisions.barrier(low - side * ESCALATOR_HALF_WIDTH, low + side * ESCALATOR_HALF_WIDTH, -BARRIER_BELOW, ESCALATOR_HEADROOM);
    collisions.ramps.push(Ramp {
        centre: (foot + top) * 0.5,
        axis: direction,
        half_length: ESCALATOR_RUN * 0.5,
        half_width: TREAD_HALF_WIDTH,
        start_height: 0.0,
        end_height: STOREY_HEIGHT,
        conveyor: flight.conveyor,
    });
}

/// Orb lamps hanging from the roof over the voids.
fn orbs(layout: &Layout, mesh: &mut MeshBuilder, glow: &mut MeshBuilder) {
    let grid = layout.grid;
    let mut count = 0;
    for row in 0..grid.rows {
        for column in 0..grid.columns {
            if layout.cell(1, column as i64, row as i64) != Cell::Void || (column + row) % ORB_EVERY != 0 {
                continue;
            }
            let corners = layout.corners(column, row);
            let middle = (corners[0] + corners[2]) * 0.5;
            if !layout.contains(middle) {
                continue;
            }
            let color = ORB_COLORS[count % ORB_COLORS.len()];
            count += 1;
            let height = ORB_HEIGHT + hash01(middle.x, middle.y, ORB_SALT) * (ROOF - ORB_HEIGHT - 2.0 * ORB_RADIUS) * 0.5;
            mesh.beam(to_3d(middle, height + ORB_RADIUS), to_3d(middle, ROOF), CABLE_HALF_WIDTH, CABLE_COLOR);
            let first = mesh.vertices.len();
            mesh.frustum(middle, ORB_RADIUS, 0.0, height, height + ORB_RADIUS, ORB_SIDES, 0.0, color, None);
            mesh.frustum(middle, ORB_RADIUS, 0.0, height, height - ORB_RADIUS, ORB_SIDES, 0.0, color, None);
            mesh.mark_self_lit(first, color);
            let halo = ORB_RADIUS * ORB_HALO_SCALE;
            let dim = color.map(|channel| channel / ORB_HALO_DIVISOR);
            glow.glow_fan(to_3d(middle, height), Vec3::X * halo, Vec3::Y * halo, dim, MATERIAL_ADDITIVE);
            glow.glow_fan(to_3d(middle, height), Vec3::Z * halo, Vec3::Y * halo, dim, MATERIAL_ADDITIVE);
            glow.light(Light::downward(to_3d(middle, height - ORB_RADIUS * 1.5), color, ORB_LIGHT_BRIGHTNESS, height + ORB_LIGHT_REACH, ORB_LIGHT_CONE).inside());
        }
    }
}
