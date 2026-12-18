//! The Racławicka 15-17 campus, in cream with dark roofs and orange copings, as in the
//! university's illustration.

use super::parts::*;
use crate::render::{to_3d, Facade, Light, MeshBuilder, MATERIAL_ADDITIVE, MATERIAL_POOL};
use crate::scenery::buildings::out_normal;
use crate::scenery::shapes::{oriented_box, Frame};
use macroquad::math::{Vec2, Vec3};

const WALL: [u8; 3] = [230, 218, 190];
const ROOF: [u8; 3] = [78, 84, 112];
const COPING: [u8; 3] = [206, 116, 52];
const COPING_HEIGHT: f32 = 0.45;
const FIN_GREEN: [u8; 3] = [70, 168, 96];
const COLONNADE_WHITE: [u8; 3] = [240, 236, 226];

/// Storeys (number and height) as drawn in the university's campus illustration.
fn storeys(name: &str) -> (f32, f32) {
    match name {
        "A" | "B" | "C" => (3.0, 3.5),
        "H" => (4.0, 3.5),
        "A1" => (2.0, 4.0),
        "D" => (4.0, 3.4),
        "E" => (2.0, 4.2),
        "M" => (3.0, 3.6),
        "W" => (3.0, 4.4),
        _ => (2.0, 3.5),
    }
}

/// A1's colonnade: columns this far out from the wall, this far apart, from this far after the
/// wall's start to this far before its end; under a flat canopy this deep.
const COLUMN_OUT: f32 = 2.4;
const COLUMN_SPACING: f32 = 3.2;
const COLUMN_START: f32 = 2.0;
const COLUMN_END_MARGIN: f32 = 1.5;
const COLUMN_RADIUS: f32 = 0.3;
const COLUMN_HEIGHT: f32 = 4.0;
const COLUMN_SIDES: usize = 8;
const COLONNADE_HALF_DEPTH: f32 = 1.5;
const COLONNADE_CANOPY_TOP: f32 = 4.4;
const COLONNADE_LIGHT_HEIGHT: f32 = 0.3;
const COLONNADE_LIGHT_DEPTH: f32 = 2.5;
const COLONNADE_LIGHT_COLOR: [u8; 3] = [60, 50, 34];
/// The lamp under the colonnade's canopy: this far under it (m), in the pool's hue times this
/// bright, reaching this far (m) in a cone of this half angle (radians).
const COLONNADE_LAMP_BELOW: f32 = 0.2;
const COLONNADE_LAMP_BRIGHTNESS: f32 = 2.5;
const COLONNADE_LAMP_RANGE: f32 = 10.0;
const COLONNADE_LAMP_CONE: f32 = 1.3;
/// D's external stair gallery: this far out, this deep, a share of the wall long (at most a
/// maximum), a landing per floor with a handrail.
const GALLERY_OUT: f32 = 1.6;
const GALLERY_HALF_DEPTH: f32 = 1.4;
const GALLERY_LENGTH_SHARE: f32 = 0.4;
const GALLERY_MAX_HALF_LENGTH: f32 = 7.0;
const GALLERY_POST_HALF_WIDTH: f32 = 0.1;
const LANDING_THICKNESS: f32 = 0.2;
const LANDING_COLOR: [u8; 3] = [170, 172, 182];
const HANDRAIL_HEIGHT: f32 = 1.0;
const HANDRAIL_HALF_WIDTH: f32 = 0.04;
/// E's roof lantern: along the middle, ending this far from the ends (at least this long), a
/// share of the width wide, this high; it glows from above.
const LANTERN_END_MARGIN: f32 = 4.0;
const LANTERN_MIN_HALF_LENGTH: f32 = 2.0;
const LANTERN_WIDTH_SHARE: f32 = 0.28;
const LANTERN_HEIGHT: f32 = 2.2;
const LANTERN_COLOR: [u8; 3] = [200, 206, 216];
const LANTERN_GLOW_HEIGHT: f32 = 2.6;
const LANTERN_GLOW_WIDTH_SHARE: f32 = 0.5;
const LANTERN_GLOW_COLOR: [u8; 3] = [28, 34, 44];
/// The lantern's light through its glass onto the roof, from either long side: this far out from
/// it (m), at this share of its height, aimed out and this much down per metre out, this colour
/// times this bright, reaching this far past half its width (m) in a cone of this half angle
/// (radians).
const LANTERN_LIGHT_OUT: f32 = 0.4;
const LANTERN_LIGHT_HEIGHT_SHARE: f32 = 0.7;
const LANTERN_LIGHT_DIP: f32 = 0.7;
const LANTERN_LIGHT_COLOR: [u8; 3] = [200, 220, 255];
const LANTERN_LIGHT_BRIGHTNESS: f32 = 1.5;
const LANTERN_LIGHT_RANGE: f32 = 10.0;
const LANTERN_LIGHT_CONE: f32 = 1.2;
/// M's and W's green fins, this far apart from this far in, this far out, rising above the roof.
const FIN_START: f32 = 1.0;
const FIN_END_MARGIN: f32 = 0.5;
const FIN_SPACING: f32 = 2.2;
const FIN_OUT: f32 = 0.2;
const FIN_HALF_WIDTH: f32 = 0.25;
const FIN_HALF_DEPTH: f32 = 0.2;
const FIN_ABOVE_ROOF: f32 = 0.3;

/// A Racławicka building by its OSM name.
pub(super) fn building(mesh: &mut MeshBuilder, glow: &mut MeshBuilder, outer: &[Vec2], holes: &[Vec<Vec2>], name: &str, levels: Option<f32>) {
    let (floors, storey) = storeys(name);
    let height = levels.unwrap_or(floors) * storey;
    let facade = if name == "W" { Facade::Industrial } else { Facade::Prefab };
    walls(mesh, outer, 0.0, height, WALL, facade, storey);
    for hole in holes {
        walls(mesh, hole, 0.0, height, WALL, facade, storey);
    }
    roof(mesh, outer, holes, height, ROOF);
    parapet(mesh, outer, height, COPING_HEIGHT, COPING);
    let frame = Frame::of(outer);
    match name {
        "A1" => {
            // the library entrance: a colonnade under a flat canopy along the long side
            let (start, end) = facing_edge(outer, Vec2::new(0.0, 1.0));
            let along = (end - start).normalize_or_zero();
            let normal = out_normal(start, end);
            let length = start.distance(end);
            let mut offset = COLUMN_START;
            while offset < length - COLUMN_END_MARGIN {
                let column = start + along * offset + normal * COLUMN_OUT;
                mesh.frustum(column, COLUMN_RADIUS, COLUMN_RADIUS, 0.0, COLUMN_HEIGHT, COLUMN_SIDES, 0.0, COLONNADE_WHITE, None);
                offset += COLUMN_SPACING;
            }
            let canopy = (start + end) * 0.5 + normal * COLONNADE_HALF_DEPTH;
            oriented_box(mesh, canopy, along, length * 0.5, COLONNADE_HALF_DEPTH, COLUMN_HEIGHT, COLONNADE_CANOPY_TOP, COLONNADE_WHITE, None);
            glow.glow_fan(
                to_3d(canopy, COLONNADE_LIGHT_HEIGHT),
                Vec3::new(along.x, 0.0, along.y) * (length * 0.5),
                Vec3::new(normal.x, 0.0, normal.y) * COLONNADE_LIGHT_DEPTH,
                COLONNADE_LIGHT_COLOR,
                MATERIAL_POOL,
            );
            let lamp = to_3d(canopy, COLUMN_HEIGHT - COLONNADE_LAMP_BELOW);
            glow.light(Light::aimed(lamp, Vec3::NEG_Y, COLONNADE_LIGHT_COLOR, COLONNADE_LAMP_BRIGHTNESS, COLONNADE_LAMP_RANGE, COLONNADE_LAMP_CONE));
        }
        "D" => {
            // external stair gallery at the north end
            let (start, end) = facing_edge(outer, Vec2::new(0.0, -1.0));
            let along = (end - start).normalize_or_zero();
            let normal = out_normal(start, end);
            let gallery = (start + end) * 0.5 + normal * GALLERY_OUT;
            let half_length = (start.distance(end) * GALLERY_LENGTH_SHARE).min(GALLERY_MAX_HALF_LENGTH);
            for sign_along in [-1.0f32, 1.0] {
                for sign_out in [-1.0f32, 1.0] {
                    let post = gallery + along * (half_length * sign_along) + normal * (GALLERY_HALF_DEPTH * sign_out);
                    mesh.beam(to_3d(post, 0.0), to_3d(post, height), GALLERY_POST_HALF_WIDTH, STEEL);
                }
            }
            let mut y = storey;
            while y < height + 0.1 {
                oriented_box(mesh, gallery, along, half_length, GALLERY_HALF_DEPTH, y - LANDING_THICKNESS, y, LANDING_COLOR, None);
                let rail_height = y + HANDRAIL_HEIGHT;
                let outer_edge = normal * GALLERY_HALF_DEPTH;
                mesh.beam(
                    to_3d(gallery + along * half_length + outer_edge, rail_height),
                    to_3d(gallery - along * half_length + outer_edge, rail_height),
                    HANDRAIL_HALF_WIDTH,
                    STEEL,
                );
                y += storey;
            }
        }
        "E" => {
            // a long roof lantern over the hall
            let half_length = (frame.half_length - LANTERN_END_MARGIN).max(LANTERN_MIN_HALF_LENGTH);
            let half_width = frame.half_width * LANTERN_WIDTH_SHARE;
            oriented_box(mesh, frame.centre, frame.axis, half_length, half_width, height, height + LANTERN_HEIGHT, LANTERN_COLOR, Some(Facade::Glass));
            for side in [-1.0f32, 1.0] {
                let out = frame.across * side;
                let lamp = to_3d(frame.centre + out * (half_width + LANTERN_LIGHT_OUT), height + LANTERN_HEIGHT * LANTERN_LIGHT_HEIGHT_SHARE);
                let aim = Vec3::new(out.x, -LANTERN_LIGHT_DIP, out.y);
                glow.light(Light::aimed(lamp, aim, LANTERN_LIGHT_COLOR, LANTERN_LIGHT_BRIGHTNESS, half_length + LANTERN_LIGHT_RANGE, LANTERN_LIGHT_CONE).nearby());
            }
            glow.glow_fan(
                to_3d(frame.centre, height + LANTERN_GLOW_HEIGHT),
                Vec3::new(frame.axis.x, 0.0, frame.axis.y) * (frame.half_length - LANTERN_END_MARGIN),
                Vec3::new(frame.across.x, 0.0, frame.across.y) * (frame.half_width * LANTERN_GLOW_WIDTH_SHARE),
                LANTERN_GLOW_COLOR,
                MATERIAL_ADDITIVE,
            );
        }
        "M" | "W" => {
            // green fins on the east facade
            let (start, end) = facing_edge(outer, Vec2::new(1.0, 0.3).normalize());
            let along = (end - start).normalize_or_zero();
            let normal = out_normal(start, end);
            let length = start.distance(end);
            let mut offset = FIN_START;
            while offset < length - FIN_END_MARGIN {
                oriented_box(mesh, start + along * offset + normal * FIN_OUT, along, FIN_HALF_WIDTH, FIN_HALF_DEPTH, 0.0, height + FIN_ABOVE_ROOF, FIN_GREEN, None);
                offset += FIN_SPACING;
            }
        }
        _ => {}
    }
}
