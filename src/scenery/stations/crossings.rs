//! Level crossings: a post on the right of the road before the tracks, each way, with the cross
//! sign (the white and red St Andrew's cross), the housing of the warning lights and the foot of
//! the half barrier. The barrier's arm and the lights themselves move and flash, and are drawn
//! by the game (`game::trains`), which places them with `posts`.

use crate::render::{to_3d, MeshBuilder};
use crate::world::railway::LevelCrossing;
use crate::world::{perp, Chunks};
use macroquad::math::{Vec2, Vec3};

/// A post: where it stands, the unit direction traffic comes towards it in, and the unit
/// direction its barrier closes over the road in.
#[derive(Clone, Copy, Debug)]
pub struct CrossingPost {
    pub foot: Vec2,
    pub facing: Vec2,
    pub arm_direction: Vec2,
    /// the barrier's length (the road's right-hand half), m
    pub arm_length: f32,
}

/// The posts stand this far from the middle of the track (measured square to it), and this far
/// off the side of the road, m.
const POST_SETBACK: f32 = 5.0;
const POST_KERB_GAP: f32 = 0.8;
/// The setback grows for roads crossing at a slant, up to the sine of this angle.
const MIN_CROSSING_SINE: f32 = 0.4;
/// The barrier reaches this far short of the middle of the road, m.
const ARM_SHORTFALL: f32 = 0.3;

/// The two posts of a crossing, one for each way along the road.
pub fn posts(crossing: &LevelCrossing) -> [CrossingPost; 2] {
    let sine = crossing.road_direction.perp_dot(crossing.rail_direction).abs().max(MIN_CROSSING_SINE);
    let setback = POST_SETBACK / sine;
    [1.0, -1.0].map(|side: f32| {
        // traffic from this side drives towards the tracks
        let travel = -crossing.road_direction * side;
        let right = perp(travel);
        let foot = crossing.position - travel * setback + right * (crossing.road_half_width + POST_KERB_GAP);
        CrossingPost { foot, facing: -travel, arm_direction: -right, arm_length: crossing.road_half_width + POST_KERB_GAP - ARM_SHORTFALL }
    })
}

/// The barrier's pivot and the lights' height above the ground at the post, m.
pub const ARM_PIVOT_HEIGHT: f32 = 1.0;
pub const LIGHT_HEIGHT: f32 = 2.6;
/// The two warning lights stand this far apart either side of the post, m.
pub const LIGHT_SPREAD: f32 = 0.3;
const POST_HALF_WIDTH: f32 = 0.06;
const POST_HEIGHT: f32 = 3.7;
const POST_COLOR: [u8; 3] = [230, 230, 236];
/// The cross sign: its middle's height, its arms' half length and half width, m.
const CROSS_HEIGHT: f32 = 3.35;
const CROSS_HALF_LENGTH: f32 = 0.6;
const CROSS_HALF_WIDTH: f32 = 0.1;
const CROSS_WHITE: [u8; 3] = [240, 240, 244];
const CROSS_RED: [u8; 3] = [210, 30, 40];
/// The cross stands this far in front of the post; its red border is this much wider, m.
const CROSS_OFFSET: f32 = 0.08;
const CROSS_BORDER: f32 = 0.03;
/// The lights' housing: half its width, height and depth, m.
const HOUSING_HALF_SIZE: Vec3 = Vec3::new(0.48, 0.2, 0.1);
const HOUSING_COLOR: [u8; 3] = [24, 24, 28];
/// The barrier's machine at the foot of the post: half its size, m.
const MACHINE_HALF_SIZE: Vec3 = Vec3::new(0.25, 0.6, 0.25);
const MACHINE_COLOR: [u8; 3] = [200, 200, 206];

/// Builds the posts of a crossing. Returns the number built.
pub(super) fn build(chunks: &mut Chunks, crossing: &LevelCrossing) -> usize {
    if !chunks.keeps(crossing.position) {
        return 0;
    }
    let posts = posts(crossing);
    for post in &posts {
        let mut mesh = MeshBuilder::new();
        let foot = post.foot;
        mesh.beam(to_3d(foot, 0.0), to_3d(foot, POST_HEIGHT), POST_HALF_WIDTH, POST_COLOR);
        let machine = to_3d(foot - post.arm_direction * MACHINE_HALF_SIZE.x, MACHINE_HALF_SIZE.y);
        mesh.cuboid(machine - MACHINE_HALF_SIZE, machine + MACHINE_HALF_SIZE, MACHINE_COLOR, true);
        // the housing of the lights, square to the road
        let across = perp(post.facing);
        let housing_centre = foot + post.facing * (HOUSING_HALF_SIZE.z + POST_HALF_WIDTH);
        crate::scenery::shapes::oriented_box(
            &mut mesh,
            housing_centre,
            across,
            HOUSING_HALF_SIZE.x,
            HOUSING_HALF_SIZE.z,
            LIGHT_HEIGHT - HOUSING_HALF_SIZE.y,
            LIGHT_HEIGHT + HOUSING_HALF_SIZE.y,
            HOUSING_COLOR,
            None,
        );
        // the cross: two red bars with white ones in front
        let centre = to_3d(foot + post.facing * CROSS_OFFSET, CROSS_HEIGHT);
        let across_3d = Vec3::new(across.x, 0.0, across.y);
        let facing_3d = Vec3::new(post.facing.x, 0.0, post.facing.y);
        for (diagonal, other) in [(across_3d + Vec3::Y, across_3d - Vec3::Y), (across_3d - Vec3::Y, across_3d + Vec3::Y)] {
            let (diagonal, other) = (diagonal.normalize(), other.normalize());
            for (color, half_length, half_width, forward) in
                [(CROSS_RED, CROSS_HALF_LENGTH + CROSS_BORDER, CROSS_HALF_WIDTH + CROSS_BORDER, 0.0), (CROSS_WHITE, CROSS_HALF_LENGTH, CROSS_HALF_WIDTH, CROSS_BORDER)]
            {
                let middle = centre + facing_3d * forward;
                let (long, wide) = (diagonal * half_length, other * half_width);
                mesh.quad([middle - long - wide, middle + long - wide, middle + long + wide, middle - long + wide], color);
            }
        }
        chunks.on_ground(foot).append(&mesh);
    }
    posts.len()
}
