use super::pose::{foot_lift, ANKLE_HEIGHT, HIP_HALF_SPAN, HIP_HEIGHT, SHIN_LENGTH, THIGH_LENGTH};
use super::*;

/// A frame of the game, s.
const FRAME: f32 = 1.0 / 60.0;

/// The soles of the feet (under the ankles), left then right.
fn soles(pose: &Pose) -> [Vec3; 2] {
    pose.shins.map(|shin| shin.transform_point3(Vec3::new(0.0, -SHIN_LENGTH - ANKLE_HEIGHT, 0.0)))
}

/// A gait after walking at `velocity` (body frame, m/s) for `seconds`.
fn walked(velocity: Vec2, seconds: f32) -> Gait {
    let mut gait = Gait::new();
    for _ in 0..(seconds / FRAME) as usize {
        gait.advance(velocity, FRAME);
    }
    gait
}

/// The change of an angle from `before` to `after`, the short way round, rad.
fn turned(before: f32, after: f32) -> f32 {
    (after - before + PI).rem_euclid(TAU) - PI
}

#[test]
fn the_legs_reach_from_the_hips_to_the_ground() {
    assert!((THIGH_LENGTH + SHIN_LENGTH + ANKLE_HEIGHT - HIP_HEIGHT).abs() < 1e-6);
    assert_eq!(foot_lift(0.0, 0.0), 0.0);
}

#[test]
fn strides_blend_by_speed() {
    for stride in STRIDES {
        assert_eq!(Stride::at(stride.speed), stride);
    }
    assert_eq!(Stride::at(0.0), STRIDES[0]);
    assert_eq!(Stride::at(100.0), STRIDES[STRIDES.len() - 1]);
    let (jog, sprint) = (STRIDES[1], STRIDES[2]);
    let between = Stride::at((jog.speed + sprint.speed) * 0.5);
    assert!((between.leg_swing - (jog.leg_swing + sprint.leg_swing) * 0.5).abs() < 1e-5);
    // faster strides are longer and swing further
    for pair in STRIDES.windows(2) {
        assert!(pair[1].cycle_length > pair[0].cycle_length && pair[1].leg_swing > pair[0].leg_swing);
    }
}

#[test]
fn standing_on_both_feet() {
    let pose = Pose::new(Mat4::IDENTITY, &Gait::new(), 0.0);
    for (sole, side) in soles(&pose).into_iter().zip([-1.0, 1.0]) {
        assert!(sole.distance(Vec3::new(0.0, 0.0, side * HIP_HALF_SPAN)) < 1e-5, "{sole}");
    }
}

#[test]
fn the_lower_foot_stays_on_the_ground_through_the_stride() {
    for velocity in [Vec2::new(1.4, 0.0), Vec2::new(4.2, 0.0), Vec2::new(8.0, 0.0), Vec2::new(0.0, 4.2)] {
        let mut gait = walked(velocity, 2.0);
        for step in 0..64 {
            gait.phase = step as f32 / 64.0 * TAU;
            let [left, right] = soles(&Pose::new(Mat4::IDENTITY, &gait, 0.0));
            assert!(left.y.min(right.y).abs() < 1e-4, "{velocity} {step}: {left} {right}");
        }
    }
}

#[test]
fn the_left_leg_leads_at_a_quarter_turn() {
    let mut gait = walked(Vec2::new(4.2, 0.0), 2.0);
    gait.phase = FRAC_PI_2;
    let [left, right] = soles(&Pose::new(Mat4::IDENTITY, &gait, 0.0));
    assert!(left.x > right.x + 0.3, "{left} {right}");
}

#[test]
fn the_stride_follows_the_distance_walked() {
    let speed = 4.2;
    let mut gait = walked(Vec2::new(speed, 0.0), 3.0);
    let before = gait.phase;
    gait.advance(Vec2::new(speed, 0.0), FRAME);
    let expected = speed * FRAME / Stride::at(speed).cycle_length * TAU;
    assert!((turned(before, gait.phase) - expected).abs() < 1e-3, "{} {expected}", turned(before, gait.phase));
}

#[test]
fn walking_backwards_runs_the_stride_in_reverse() {
    let mut gait = walked(Vec2::new(-2.5, 0.0), 2.0);
    assert!(gait.hip_turn.abs() < 1e-3);
    let before = gait.phase;
    gait.advance(Vec2::new(-2.5, 0.0), FRAME);
    assert!(turned(before, gait.phase) < 0.0);
    // back and to the right: the hips turn to face forward and left
    let gait = walked(Vec2::new(-1.0, 1.0), 2.0);
    assert!((gait.hip_turn + FRAC_PI_2 * 0.5).abs() < 1e-3, "{}", gait.hip_turn);
}

#[test]
fn stepping_sideways_turns_the_hips_but_not_the_head() {
    let mut gait = walked(Vec2::new(0.0, 4.2), 2.0);
    assert!((gait.hip_turn - FRAC_PI_2).abs() < 1e-3, "{}", gait.hip_turn);
    for phase in [0.0, 1.0, 2.5, 4.0] {
        gait.phase = phase;
        let pose = Pose::new(Mat4::IDENTITY, &gait, 0.0);
        // the hips face right, the head straight ahead
        assert!(pose.pelvis.transform_vector3(Vec3::X).z > 0.9);
        assert!(pose.head.transform_vector3(Vec3::X).distance(Vec3::X) < 1e-4);
    }
}

#[test]
fn the_head_nods_with_the_look_within_limits() {
    let gait = Gait::new();
    let forward_of = |look_pitch: f32| Pose::new(Mat4::IDENTITY, &gait, look_pitch).head.transform_vector3(Vec3::X);
    assert!(forward_of(0.5).y < -0.2);
    assert!(forward_of(-0.5).y > 0.2);
    assert!((forward_of(5.0).y - forward_of(10.0).y).abs() < 1e-6);
}

#[test]
fn stopping_eases_the_limbs_back() {
    let mut gait = walked(Vec2::new(8.0, 0.0), 2.0);
    for _ in 0..120 {
        gait.advance(Vec2::ZERO, FRAME);
    }
    assert!(gait.motion < 1e-3 && gait.hip_turn.abs() < 1e-3);
    let [left, right] = soles(&Pose::new(Mat4::IDENTITY, &gait, 0.0));
    assert!((left.x - right.x).abs() < 0.01 && left.y.abs() < 1e-3 && right.y.abs() < 1e-3, "{left} {right}");
}

#[test]
fn the_pose_follows_the_root() {
    let gait = walked(Vec2::new(4.2, 0.0), 1.0);
    let root = Mat4::from_rotation_translation(Quat::from_rotation_y(-1.0), Vec3::new(10.0, 2.0, -5.0));
    let (placed, local) = (Pose::new(root, &gait, 0.0), Pose::new(Mat4::IDENTITY, &gait, 0.0));
    for (placed_sole, local_sole) in soles(&placed).into_iter().zip(soles(&local)) {
        assert!(placed_sole.distance(root.transform_point3(local_sole)) < 1e-4);
    }
}
