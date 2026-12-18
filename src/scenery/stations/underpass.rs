//! The passages of station underpasses under the platforms: a wall along each side, from the
//! ground up to the platform (whose top is their ceiling), with a strip of light along it.

use super::platforms::{LINTEL_DEPTH, SIDE_FOOTING};
use crate::render::{shade, to_3d, Light, MATERIAL_GLOW};
use crate::scenery::buildings::out_normal;
use crate::terrain;
use crate::world::railway::{PassageWall, Platform};
use crate::world::{Chunks, TUNNEL_LIGHT_COLOR};
use macroquad::math::Vec3;

const WALL_COLOR: [u8; 3] = [126, 118, 138];
/// The strip of light along each wall: just under the lintel, this tall, this far off the
/// wall, m.
const LIGHT_HEIGHT: f32 = 0.12;
const LIGHT_INSET: f32 = 0.05;
/// The strip's light: a lamp at least every this far along it (m), this far out from it (m),
/// aimed down and this much across the passage per metre down, this bright, reaching this far (m)
/// in a cone of this half angle (radians).
const LAMP_SPACING: f32 = 6.0;
const LAMP_OUT: f32 = 0.2;
const LAMP_LEAN: f32 = 0.5;
const LAMP_BRIGHTNESS: f32 = 1.6;
const LAMP_RANGE: f32 = 6.0;
const LAMP_CONE: f32 = 1.2;

/// Builds a wall of a passage under a platform. Returns the number of pieces built.
pub(super) fn build(chunks: &mut Chunks, wall: &PassageWall, platforms: &[Platform]) -> usize {
    let middle = (wall.start + wall.end) * 0.5;
    if !chunks.keeps(middle) {
        return 0;
    }
    let platform = &platforms[wall.platform as usize];
    let (start_top, end_top) = (platform.top_at(wall.start), platform.top_at(wall.end));
    let mesh = chunks.absolute(middle);
    let normal = out_normal(wall.start, wall.end);
    let facing = if normal.dot(wall.inwards) > 0.0 { normal } else { -normal };
    let bottom = |point| terrain::height(point) - SIDE_FOOTING;
    mesh.quad(
        [to_3d(wall.start, bottom(wall.start)), to_3d(wall.end, bottom(wall.end)), to_3d(wall.end, end_top), to_3d(wall.start, start_top)],
        shade(WALL_COLOR, Vec3::new(facing.x, 0.0, facing.y)),
    );
    let (light_start, light_end) = (wall.start + wall.inwards * LIGHT_INSET, wall.end + wall.inwards * LIGHT_INSET);
    let (start_light, end_light) = (start_top - LINTEL_DEPTH, end_top - LINTEL_DEPTH);
    mesh.quad_with_corner_colors(
        [
            to_3d(light_start, start_light - LIGHT_HEIGHT),
            to_3d(light_end, end_light - LIGHT_HEIGHT),
            to_3d(light_end, end_light),
            to_3d(light_start, start_light),
        ],
        [TUNNEL_LIGHT_COLOR; 4],
        MATERIAL_GLOW,
    );
    let lamps = (wall.start.distance(wall.end) / LAMP_SPACING).ceil().max(1.0) as usize;
    let aim = Vec3::new(wall.inwards.x * LAMP_LEAN, -1.0, wall.inwards.y * LAMP_LEAN);
    for lamp in 0..lamps {
        let share = (lamp as f32 + 0.5) / lamps as f32;
        let point = light_start.lerp(light_end, share) + wall.inwards * LAMP_OUT;
        let height = start_light + (end_light - start_light) * share - LIGHT_HEIGHT;
        mesh.light(Light::aimed(to_3d(point, height), aim, TUNNEL_LIGHT_COLOR, LAMP_BRIGHTNESS, LAMP_RANGE, LAMP_CONE).nearby());
    }
    1
}
