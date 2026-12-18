//! What furnishes the units, one piece to a cell away from their fronts: clothes rails and display
//! tables in the shops, rows of shelving in the supermarket, tables of glowing screens in the
//! electronics store, a ticket and snack counter in the cinema lobby, tables and stools in the
//! food court, and grills and menu boards in the kiosks. Heights are above the ground floor.

use super::decor::lift;
use super::layout::{Cell, Layout};
use super::plan::{Color, UnitKind};
use super::{floor_of, Collisions};
use crate::geometry::hash01;
use crate::render::{to_3d, Light, MeshBuilder, MATERIAL_POOL};
use crate::scenery::shapes::{from_angle, neon_beam, oriented_box};
use crate::world::{perp, NEON_COLORS};
use macroquad::math::{Vec2, Vec3};
use std::f32::consts::FRAC_PI_2;

/// Hash salt of the fittings' seeds (one more on the upper floor).
const SEED_SALT: u32 = 17;
/// What a shop's cell holds, by its seed: a rail below this, a table below this, else a mannequin.
const RAIL_SHARE: f32 = 0.45;
const TABLE_SHARE: f32 = 0.85;
/// Clothes rails: half as long as this, this high, on posts this thick and with a bar this thick
/// (half), with this many garments hanging this far under the bar and in from its ends, m.
const RAIL_HALF_LENGTH: f32 = 1.0;
const RAIL_HEIGHT: f32 = 1.5;
const RAIL_POST_HALF_WIDTH: f32 = 0.025;
const RAIL_BAR_HALF_WIDTH: f32 = 0.02;
const RAIL_COLOR: Color = [210, 210, 220];
const GARMENTS: usize = 7;
const GARMENT_HALF_WIDTH: f32 = 0.05;
const GARMENT_HALF_DEPTH: f32 = 0.24;
const GARMENT_LENGTH: f32 = 0.9;
const GARMENT_DROP: f32 = 0.05;
const GARMENT_INSET: f32 = 0.1;
/// Display tables: half their size, their height, m; three stacks of folded clothes this far
/// apart (share of the half length), this big (half) and high, m.
const TABLE_HALF_LENGTH: f32 = 0.8;
const TABLE_HALF_WIDTH: f32 = 0.5;
const TABLE_HEIGHT: f32 = 0.8;
const TABLE_COLOR: Color = [248, 240, 236];
const STACKS: usize = 3;
const STACK_SPACING_SHARE: f32 = 0.6;
const STACK_HALF_LENGTH: f32 = 0.2;
const STACK_HALF_WIDTH: f32 = 0.25;
const STACK_HEIGHT: f32 = 0.18;
/// Clothes in these colours.
const CLOTHES: [Color; 6] = [[250, 196, 214], [180, 226, 214], [204, 190, 240], [252, 236, 190], [120, 140, 180], [240, 240, 244]];
/// Shelving: half as long and deep as this, this high, m, with this many shelves of goods this
/// high, the lowest this far up and the rest spread over all but this much of the height; the
/// goods stand this far in from the ends and this far out in front, m.
const SHELF_HALF_LENGTH: f32 = 1.8;
const SHELF_HALF_DEPTH: f32 = 0.45;
const SHELF_HEIGHT: f32 = 1.9;
const SHELF_COLOR: Color = [236, 236, 240];
const SHELF_ROWS: usize = 4;
const GOODS_HEIGHT: f32 = 0.28;
const LOWEST_SHELF: f32 = 0.15;
const SHELF_TOP_MARGIN: f32 = 0.2;
const GOODS_INSET: f32 = 0.05;
const GOODS_OVERHANG: f32 = 0.03;
const GOODS: [Color; 5] = [[230, 90, 90], [250, 200, 80], [90, 170, 230], [120, 200, 120], [240, 150, 200]];
/// Rows of cells: every this many, one is an aisle without shelving.
const ROWS_PER_AISLE: usize = 2;
/// Screens on the electronics tables (this much longer than a display table): this many, this
/// far apart (share of the table's half length), half as wide as this, this high, on stands this
/// tall and thick (half), m.
const SCREEN_TABLE_SCALE: f32 = 1.3;
const SCREENS: usize = 2;
const SCREEN_SPACING_SHARE: f32 = 1.2;
const SCREEN_HALF_WIDTH: f32 = 0.42;
const SCREEN_HEIGHT: f32 = 0.5;
const SCREEN_STAND: f32 = 0.1;
const SCREEN_STAND_HALF_WIDTH: f32 = 0.03;
const SCREEN_COLORS: [Color; 3] = [[255, 120, 200], [110, 220, 255], [180, 140, 255]];
const DARK_TABLE: Color = [40, 40, 52];
/// The light a screen throws: this share of its colour, this far, m.
const SCREEN_GLOW_DIVISOR: u8 = 5;
const SCREEN_GLOW_REACH: f32 = 0.9;
/// A screen's or a menu board's light, shining out from its face: from this far in front of it
/// (m), in its hue times this bright, reaching this far (m) in a cone of this half angle
/// (radians).
const SCREEN_LIGHT_OUT: f32 = 0.1;
const SCREEN_LIGHT_BRIGHTNESS: f32 = 0.8;
const SCREEN_LIGHT_RANGE: f32 = 4.0;
const SCREEN_LIGHT_CONE: f32 = 1.2;
/// Counters (the cinema's, the kiosks' grills): half as long and deep as this, this high, m.
const COUNTER_HALF_LENGTH: f32 = 1.7;
const COUNTER_HALF_DEPTH: f32 = 0.4;
const COUNTER_HEIGHT: f32 = 1.05;
const CINEMA_COUNTER: Color = [120, 40, 90];
const KIOSK_GRILL: Color = [150, 150, 160];
/// The cinema lobby has a counter in cells whose seed is below this (the rest is room to queue).
const CINEMA_COUNTER_SHARE: f32 = 0.5;
/// The neon along the counter's front: this far out from it and down from its top, this thick
/// (half), m.
const COUNTER_NEON_GAP: f32 = 0.02;
const COUNTER_NEON_DROP: f32 = 0.1;
const COUNTER_NEON_HALF_WIDTH: f32 = 0.03;
/// A kiosk's grill is this share of a counter's length.
const GRILL_SHARE: f32 = 0.6;
/// Menu boards over the kiosks' counters: this high, this big, m; their light reaches this many
/// times their half length along them and this far out, m.
const MENU_BOTTOM: f32 = 2.2;
const MENU_HEIGHT: f32 = 0.8;
const MENU_GLOW_SCALE: f32 = 1.4;
const MENU_GLOW_REACH: f32 = 1.2;
/// Food court tables: round, this big (radius), this high, with a top this thick on a leg this
/// thick (radius), in this many sides; with four stools this far out, m.
const ROUND_TABLE_RADIUS: f32 = 0.45;
const ROUND_TABLE_HEIGHT: f32 = 0.75;
const ROUND_TABLE_TOP: f32 = 0.04;
const ROUND_TABLE_LEG_RADIUS: f32 = 0.08;
const ROUND_TABLE_LEG_SIDES: usize = 6;
const ROUND_TABLE_SIDES: usize = 14;
const STOOLS_PER_TABLE: usize = 4;
const STOOL_RADIUS: f32 = 0.2;
const STOOL_HEIGHT: f32 = 0.45;
const STOOL_DISTANCE: f32 = 0.85;
const FOOD_TABLE: Color = [250, 250, 250];
const STOOLS: [Color; 3] = [[255, 170, 200], [150, 230, 210], [200, 180, 250]];
/// A mannequin on a round base this big (radius) and high: its height, its body's radius, m;
/// in this many sides.
const MANNEQUIN_HEIGHT: f32 = 1.75;
const MANNEQUIN_RADIUS: f32 = 0.17;
const MANNEQUIN_BASE_RADIUS: f32 = 0.3;
const MANNEQUIN_BASE_HEIGHT: f32 = 0.05;
const MANNEQUIN_SIDES: usize = 8;
const MANNEQUIN_COLOR: Color = [244, 240, 236];
/// Round things (the mannequins' bases, the stools) have this many sides.
const ROUND_SIDES: usize = 10;
/// Seeds pick colours from their lists by this many (tens or hundreds of the seed).
const COLOR_PICK: f32 = 10.0;
const FINE_COLOR_PICK: f32 = 100.0;

/// Builds the fittings of every unit.
pub(super) fn build(layout: &Layout, mesh: &mut MeshBuilder, glow: &mut MeshBuilder, collisions: &mut Collisions) {
    let grid = layout.grid;
    for storey in 0..2 {
        for row in 0..grid.rows {
            for column in 0..grid.columns {
                let Cell::Unit(index) = layout.cell(storey, column as i64, row as i64) else { continue };
                let unit = &layout.plan.units[index];
                let corners = layout.corners(column, row);
                let middle = (corners[0] + corners[2]) * 0.5;
                if !layout.contains(middle) {
                    continue;
                }
                // cells by the front stay clear, except in the food court and the kiosks
                let neighbours = [(-1i64, 0i64), (1, 0), (0, -1), (0, 1)].map(|(step_column, step_row)| layout.cell(storey, column as i64 + step_column, row as i64 + step_row));
                let by_front = neighbours.iter().any(|cell| cell.is_public(layout.plan) || *cell == Cell::Void);
                let seed = hash01(column as f32, row as f32, SEED_SALT + storey as u32);
                let axis = layout.grid.frame.axis;
                let floor = floor_of(storey);
                let mut piece = MeshBuilder::new();
                let mut piece_glow = MeshBuilder::new();
                let reach = match unit.kind {
                    UnitKind::FoodCourt => food_table(&mut piece, middle, seed),
                    UnitKind::Kiosk => kiosk(&mut piece, &mut piece_glow, middle, axis, seed),
                    _ if by_front => None,
                    UnitKind::Shop | UnitKind::Anchor => clothes(&mut piece, middle, axis, seed),
                    UnitKind::Supermarket if row % (ROWS_PER_AISLE + 1) != 0 => shelving(&mut piece, middle, axis, seed),
                    UnitKind::Supermarket => None,
                    UnitKind::Electronics => screens(&mut piece, &mut piece_glow, middle, axis, seed),
                    UnitKind::Cinema => cinema(&mut piece, middle, axis, seed),
                };
                if let Some((half_length, half_width, direction)) = reach {
                    let corners = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)].map(|(along, side)| middle + direction * (along * half_length) + perp(direction) * (side * half_width));
                    collisions.block(corners, storey);
                }
                lift(&mut piece, floor);
                lift(&mut piece_glow, floor);
                mesh.extend(&piece);
                glow.extend(&piece_glow);
            }
        }
    }
}

/// What a fitting keeps people from: half its length and width along a direction.
type Reach = Option<(f32, f32, Vec2)>;

/// A clothes rail, a display table or a mannequin.
fn clothes(mesh: &mut MeshBuilder, point: Vec2, axis: Vec2, seed: f32) -> Reach {
    let color = |salt: usize| CLOTHES[((seed * FINE_COLOR_PICK) as usize + salt) % CLOTHES.len()];
    if seed < RAIL_SHARE {
        // a rail on two posts, with garments hanging from it
        for end in [-1.0f32, 1.0] {
            let post = point + axis * (end * RAIL_HALF_LENGTH);
            mesh.beam(to_3d(post, 0.0), to_3d(post, RAIL_HEIGHT), RAIL_POST_HALF_WIDTH, RAIL_COLOR);
        }
        mesh.beam(to_3d(point - axis * RAIL_HALF_LENGTH, RAIL_HEIGHT), to_3d(point + axis * RAIL_HALF_LENGTH, RAIL_HEIGHT), RAIL_BAR_HALF_WIDTH, RAIL_COLOR);
        for garment in 0..GARMENTS {
            let along = (garment as f32 + 0.5) / GARMENTS as f32 * 2.0 - 1.0;
            let centre = point + axis * (along * (RAIL_HALF_LENGTH - GARMENT_INSET));
            let top = RAIL_HEIGHT - GARMENT_DROP;
            oriented_box(mesh, centre, axis, GARMENT_HALF_WIDTH, GARMENT_HALF_DEPTH, top - GARMENT_LENGTH, top, CLOTHES[(garment + (seed * COLOR_PICK) as usize) % CLOTHES.len()], None);
        }
        Some((RAIL_HALF_LENGTH, GARMENT_HALF_DEPTH, axis))
    } else if seed < TABLE_SHARE {
        // a table with stacks of folded clothes
        oriented_box(mesh, point, axis, TABLE_HALF_LENGTH, TABLE_HALF_WIDTH, 0.0, TABLE_HEIGHT, TABLE_COLOR, None);
        for stack in 0..STACKS {
            let along = (stack as f32 - 1.0) * TABLE_HALF_LENGTH * STACK_SPACING_SHARE;
            oriented_box(mesh, point + axis * along, axis, STACK_HALF_LENGTH, STACK_HALF_WIDTH, TABLE_HEIGHT, TABLE_HEIGHT + STACK_HEIGHT, color(stack), None);
        }
        Some((TABLE_HALF_LENGTH, TABLE_HALF_WIDTH, axis))
    } else {
        mannequin(mesh, point, [color(0), color(1)]);
        Some((MANNEQUIN_BASE_RADIUS, MANNEQUIN_BASE_RADIUS, axis))
    }
}

/// A mannequin on a round base, in a skirt or trousers and a top of these colours.
fn mannequin(mesh: &mut MeshBuilder, point: Vec2, [lower, upper]: [Color; 2]) {
    mesh.frustum(point, MANNEQUIN_BASE_RADIUS, MANNEQUIN_BASE_RADIUS, 0.0, MANNEQUIN_BASE_HEIGHT, ROUND_SIDES, 0.0, MANNEQUIN_COLOR, None);
    // legs, body, head (rows: radius at foot and top as shares of the body's, foot and top as
    // shares of the height, colour)
    let rows = [(0.7, 1.0, 0.0, 0.55, lower), (1.0, 0.6, 0.55, 0.85, upper), (0.59, 0.65, 0.87, 1.0, MANNEQUIN_COLOR)];
    for (index, (bottom_share, top_share, bottom, top, color)) in rows.into_iter().enumerate() {
        // the legs stand on the base
        let bottom_y = if index == 0 { MANNEQUIN_BASE_HEIGHT } else { MANNEQUIN_HEIGHT * bottom };
        mesh.frustum(point, MANNEQUIN_RADIUS * bottom_share, MANNEQUIN_RADIUS * top_share, bottom_y, MANNEQUIN_HEIGHT * top, MANNEQUIN_SIDES, 0.0, color, None);
    }
}

/// Shelving full of goods.
fn shelving(mesh: &mut MeshBuilder, point: Vec2, axis: Vec2, seed: f32) -> Reach {
    oriented_box(mesh, point, axis, SHELF_HALF_LENGTH, SHELF_HALF_DEPTH, 0.0, SHELF_HEIGHT, SHELF_COLOR, None);
    for shelf in 0..SHELF_ROWS {
        let bottom = LOWEST_SHELF + shelf as f32 * (SHELF_HEIGHT - SHELF_TOP_MARGIN) / SHELF_ROWS as f32;
        let color = GOODS[(shelf + (seed * COLOR_PICK) as usize) % GOODS.len()];
        oriented_box(mesh, point, axis, SHELF_HALF_LENGTH - GOODS_INSET, SHELF_HALF_DEPTH + GOODS_OVERHANG, bottom, bottom + GOODS_HEIGHT, color, None);
    }
    Some((SHELF_HALF_LENGTH, SHELF_HALF_DEPTH, axis))
}

/// A dark table with glowing screens on it.
fn screens(mesh: &mut MeshBuilder, glow: &mut MeshBuilder, point: Vec2, axis: Vec2, seed: f32) -> Reach {
    let half_length = TABLE_HALF_LENGTH * SCREEN_TABLE_SCALE;
    oriented_box(mesh, point, axis, half_length, TABLE_HALF_WIDTH, 0.0, TABLE_HEIGHT, DARK_TABLE, None);
    let side = perp(axis);
    for screen in 0..SCREENS {
        let along = (screen as f32 - 0.5) * TABLE_HALF_LENGTH * SCREEN_SPACING_SHARE;
        let centre = point + axis * along;
        let color = SCREEN_COLORS[(screen + (seed * COLOR_PICK) as usize) % SCREEN_COLORS.len()];
        let bottom = TABLE_HEIGHT + SCREEN_STAND;
        let corner = |offset: f32, y: f32| to_3d(centre + axis * offset, y);
        let first = mesh.vertices.len();
        mesh.quad([corner(-SCREEN_HALF_WIDTH, bottom), corner(SCREEN_HALF_WIDTH, bottom), corner(SCREEN_HALF_WIDTH, bottom + SCREEN_HEIGHT), corner(-SCREEN_HALF_WIDTH, bottom + SCREEN_HEIGHT)], color);
        mesh.mark_self_lit(first, color);
        mesh.beam(to_3d(centre, TABLE_HEIGHT), to_3d(centre, bottom), SCREEN_STAND_HALF_WIDTH, DARK_TABLE);
        let dim = color.map(|channel| channel / SCREEN_GLOW_DIVISOR);
        glow.glow_fan(to_3d(centre, bottom + SCREEN_HEIGHT * 0.5), Vec3::new(axis.x, 0.0, axis.y) * SCREEN_GLOW_REACH, Vec3::new(side.x, 0.0, side.y) * SCREEN_GLOW_REACH, dim, MATERIAL_POOL);
        let face = Vec3::new(side.x, 0.0, side.y);
        glow.light(Light::aimed(to_3d(centre, bottom + SCREEN_HEIGHT * 0.5) + face * SCREEN_LIGHT_OUT, face, color, SCREEN_LIGHT_BRIGHTNESS, SCREEN_LIGHT_RANGE, SCREEN_LIGHT_CONE).inside());
    }
    Some((half_length, TABLE_HALF_WIDTH, axis))
}

/// The cinema lobby: a snack counter with a neon edge, or nothing (room to queue).
fn cinema(mesh: &mut MeshBuilder, point: Vec2, axis: Vec2, seed: f32) -> Reach {
    if seed > CINEMA_COUNTER_SHARE {
        return None;
    }
    oriented_box(mesh, point, axis, COUNTER_HALF_LENGTH, COUNTER_HALF_DEPTH, 0.0, COUNTER_HEIGHT, CINEMA_COUNTER, None);
    let edge = perp(axis) * (COUNTER_HALF_DEPTH + COUNTER_NEON_GAP);
    let neon_y = COUNTER_HEIGHT - COUNTER_NEON_DROP;
    neon_beam(mesh, to_3d(point - axis * COUNTER_HALF_LENGTH + edge, neon_y), to_3d(point + axis * COUNTER_HALF_LENGTH + edge, neon_y), COUNTER_NEON_HALF_WIDTH, NEON_COLORS[0], true);
    Some((COUNTER_HALF_LENGTH, COUNTER_HALF_DEPTH, axis))
}

/// A food court table with four stools.
fn food_table(mesh: &mut MeshBuilder, point: Vec2, seed: f32) -> Reach {
    mesh.frustum(point, ROUND_TABLE_LEG_RADIUS, ROUND_TABLE_LEG_RADIUS, 0.0, ROUND_TABLE_HEIGHT, ROUND_TABLE_LEG_SIDES, 0.0, FOOD_TABLE, None);
    mesh.frustum(point, ROUND_TABLE_RADIUS, ROUND_TABLE_RADIUS, ROUND_TABLE_HEIGHT - ROUND_TABLE_TOP, ROUND_TABLE_HEIGHT, ROUND_TABLE_SIDES, 0.0, FOOD_TABLE, None);
    let color = STOOLS[(seed * COLOR_PICK) as usize % STOOLS.len()];
    for stool in 0..STOOLS_PER_TABLE {
        let offset = from_angle(seed + stool as f32 * FRAC_PI_2) * STOOL_DISTANCE;
        mesh.frustum(point + offset, STOOL_RADIUS, STOOL_RADIUS, 0.0, STOOL_HEIGHT, ROUND_SIDES, 0.0, color, None);
    }
    Some((ROUND_TABLE_RADIUS, ROUND_TABLE_RADIUS, Vec2::X))
}

/// A kiosk's grill and the glowing menu board over it.
fn kiosk(mesh: &mut MeshBuilder, glow: &mut MeshBuilder, point: Vec2, axis: Vec2, seed: f32) -> Reach {
    let half = COUNTER_HALF_LENGTH * GRILL_SHARE;
    oriented_box(mesh, point, axis, half, COUNTER_HALF_DEPTH, 0.0, COUNTER_HEIGHT, KIOSK_GRILL, None);
    let color = NEON_COLORS[(seed * COLOR_PICK) as usize % NEON_COLORS.len()];
    let side = perp(axis);
    let first = mesh.vertices.len();
    let corner = |along: f32, y: f32| to_3d(point + axis * along, y);
    mesh.quad([corner(-half, MENU_BOTTOM), corner(half, MENU_BOTTOM), corner(half, MENU_BOTTOM + MENU_HEIGHT), corner(-half, MENU_BOTTOM + MENU_HEIGHT)], color);
    mesh.mark_self_lit(first, color);
    let dim = color.map(|channel| channel / SCREEN_GLOW_DIVISOR);
    glow.glow_fan(to_3d(point, MENU_BOTTOM + MENU_HEIGHT * 0.5), Vec3::new(axis.x, 0.0, axis.y) * (half * MENU_GLOW_SCALE), Vec3::new(side.x, 0.0, side.y) * MENU_GLOW_REACH, dim, MATERIAL_POOL);
    let face = Vec3::new(side.x, 0.0, side.y);
    glow.light(Light::aimed(to_3d(point, MENU_BOTTOM + MENU_HEIGHT * 0.5) + face * SCREEN_LIGHT_OUT, face, color, SCREEN_LIGHT_BRIGHTNESS, SCREEN_LIGHT_RANGE, SCREEN_LIGHT_CONE).inside());
    Some((half, COUNTER_HALF_DEPTH, axis))
}
