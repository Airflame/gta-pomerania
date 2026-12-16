//! What keeps people and vehicles out of the platforms and their walkways: barriers (walls that
//! stop what is between two heights) along the sides of platforms and ramps that stand higher
//! than a step above the ground, around stairwells and along the passages under platforms.

use super::platform::{Platform, PLATFORM_EDGE_CLEARANCE};
use super::ramps::Ramp;
use super::underpass::PassageWall;
use super::STANDING_DEPTH;
use crate::terrain::height;
use crate::world::queries::MAX_STEP_UP;
use crate::world::structures::Barrier;
use macroquad::math::Vec2;

/// Barriers reach from this far under the ground up to this far under where a person stands on
/// top (so that one on the walkway near its edge passes over), m.
const BELOW_GROUND: f32 = 1.0;
const BELOW_TOP: f32 = 0.5;
/// Around a stairwell, barriers reach this far above where a person stands on the platform, m.
const ABOVE_TOP: f32 = 2.0;
/// A platform's edges within this distance of the rails beside it face the track (where a
/// person on the track bed steps up onto it), m.
const TRACK_SIDE_REACH: f32 = PLATFORM_EDGE_CLEARANCE + 1.2;
/// A ramp's sides get barriers in pieces this long, m.
const PIECE_LENGTH: f32 = 2.0;

/// The barriers of the platforms, their walkways and the passages under them.
pub(super) fn barriers(platforms: &[Platform], ramps: &[Ramp], passage_walls: &[PassageWall]) -> Vec<Barrier> {
    let mut barriers = Vec::new();
    // along the ground from `start` to `end`, where a person stands at these heights on top
    let high_side = |barriers: &mut Vec<Barrier>, start: Vec2, end: Vec2, start_standing: f32, end_standing: f32| {
        let (ground_start, ground_end) = (height(start), height(end));
        let standing = start_standing.min(end_standing);
        if standing - ground_start.max(ground_end) > MAX_STEP_UP {
            barriers.push(Barrier { start, end, bottom: ground_start.min(ground_end) - BELOW_GROUND, top: standing - BELOW_TOP });
        }
    };
    for platform in platforms {
        let outline = &platform.outline;
        for index in 0..outline.len() {
            let (start, end) = (outline[index], outline[(index + 1) % outline.len()]);
            if platform.beside_track((start + end) * 0.5, TRACK_SIDE_REACH) {
                continue;
            }
            for (from, to) in platform.closed_stretches(index) {
                let (piece_start, piece_end) = (start.lerp(end, from), start.lerp(end, to));
                high_side(&mut barriers, piece_start, piece_end, platform.top_at(piece_start) - STANDING_DEPTH, platform.top_at(piece_end) - STANDING_DEPTH);
            }
        }
    }
    for ramp in ramps {
        let corners = ramp.corners();
        if ramp.sunken {
            // the walls of the stairwell, and the railing across its foot on the platform
            let [top_left, top_right, foot_right, foot_left] = corners;
            let standing = ramp.top_height - STANDING_DEPTH;
            for (start, end) in [(top_left, foot_left), (top_right, foot_right)] {
                barriers.push(Barrier { start, end, bottom: height(start).min(height(end)) - BELOW_GROUND, top: standing + ABOVE_TOP });
            }
            barriers.push(Barrier { start: foot_left, end: foot_right, bottom: standing - BELOW_TOP, top: standing + ABOVE_TOP });
            continue;
        }
        let length = ramp.length();
        let pieces = (length / PIECE_LENGTH).ceil().max(1.0) as usize;
        let direction = ramp.direction();
        let across = (corners[1] - corners[0]) * 0.5;
        let standing = |along: f32| ramp.top_height + (ramp.foot_height - ramp.top_height) * (along / length) - STANDING_DEPTH;
        for piece in 0..pieces {
            let (start, end) = (length * piece as f32 / pieces as f32, length * (piece + 1) as f32 / pieces as f32);
            for side in [-1.0, 1.0] {
                let (start_point, end_point) = (ramp.top + direction * start + across * side, ramp.top + direction * end + across * side);
                high_side(&mut barriers, start_point, end_point, standing(start), standing(end));
            }
        }
    }
    for wall in passage_walls {
        let platform = &platforms[wall.platform as usize];
        let standing = (platform.top_at(wall.start) - STANDING_DEPTH).min(platform.top_at(wall.end) - STANDING_DEPTH);
        barriers.push(Barrier { start: wall.start, end: wall.end, bottom: height(wall.start).min(height(wall.end)) - BELOW_GROUND, top: standing - BELOW_TOP });
    }
    barriers
}
