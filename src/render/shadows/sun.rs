//! The key light's shadow cascades near the camera (`far` holds the shadows beyond them): the
//! view, from the camera out to `SUN_SHADOW_DISTANCE`, is cut
//! into slices, and each slice is covered by a square of the sun atlas seen straight down the key
//! light (the sun by day, the moon by night). A slice's square is as wide as the sphere round it,
//! so it keeps its size as the camera turns, and its centre steps a whole texel at a time, so the
//! shadows' edges stay put as the camera moves.

use macroquad::prelude::{DVec3, Mat4, Vec2, Vec3, Vec4};

/// The texels of a cascade stay in place in the world by lining up with the nearest point of a grid
/// this coarse, m. The grid turns round that point with the light through the day: round one far
/// off it would shift by whole texels from frame to frame, and the shadows' edges would shimmer.
const ANCHOR_SPACING: f32 = 256.0;

/// The number of cascades; the atlas holds them in a 2 x 2 grid.
pub const CASCADE_COUNT: usize = 4;
/// Cascades along a side of the atlas.
pub const CASCADES_ACROSS: usize = 2;
/// Where each cascade's slice of the view ends, m from the camera along the view.
const CASCADE_ENDS: [f32; CASCADE_COUNT] = [14.0, 45.0, 140.0, 420.0];
/// Casters up to this far beyond a cascade's sphere, towards the light, still cast into it (m):
/// a tall building or a hill outside the view.
const CASTER_REACH: f32 = 350.0;
/// A light this close to straight up or down takes the x axis instead of the y axis for its
/// square's up (the y of its unit direction).
const VERTICAL_LIGHT: f32 = 0.999;

/// One cascade, in the light space of `SunShadows::view` (relative to the camera).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cascade {
    /// the middle of its square across the light, m
    pub centre: Vec2,
    /// half the side of its square, m
    pub radius: f32,
    /// the depth range along the light it holds, m
    pub near: f32,
    pub far: f32,
    /// the side of one texel, m
    pub texel: f32,
}

/// The key light's cascades for one frame.
#[derive(Clone, Copy, Debug)]
pub struct SunShadows {
    /// camera-relative world to light space: x and y across the light, z along it (away from it)
    pub view: Mat4,
    pub cascades: [Cascade; CASCADE_COUNT],
}

impl Cascade {
    /// The square round the sphere of `sphere_radius` (m) at `offset` from the camera at `eye`, in
    /// the light space of `axes` (across the light, up, along it), `tile_size` texels across.
    pub(super) fn round(eye: Vec3, axes: (Vec3, Vec3, Vec3), offset: Vec3, sphere_radius: f32, tile_size: f32) -> Cascade {
        let (across, up, along) = axes;
        // a texel to spare on each side, for the snapping
        let texel = sphere_radius * 2.0 / (tile_size - 2.0);
        let radius = sphere_radius + texel;
        // snapped in light space round the anchor, then made relative to the camera
        let anchor = (eye / ANCHOR_SPACING).round() * ANCHOR_SPACING;
        let eye_precise = (eye - anchor).as_dvec3();
        let centre_world = eye_precise + offset.as_dvec3();
        let snap = |axis: DVec3| {
            let texel = texel as f64;
            ((centre_world.dot(axis) / texel).round() * texel - eye_precise.dot(axis)) as f32
        };
        let centre = Vec2::new(snap(across.as_dvec3()), snap(up.as_dvec3()));
        let depth = offset.dot(along);
        Cascade { centre, radius, near: depth - radius - CASTER_REACH, far: depth + radius, texel }
    }

    /// Camera-relative world to the cascade's clip space (drawn into its own square of the atlas,
    /// with the viewport on it), `view` being the light space it lies in.
    pub(super) fn clip(&self, view: Mat4) -> Mat4 {
        let scale = 1.0 / self.radius;
        let depth_scale = 2.0 / (self.far - self.near);
        let to_clip = Mat4::from_cols(
            Vec4::new(scale, 0.0, 0.0, 0.0),
            Vec4::new(0.0, scale, 0.0, 0.0),
            Vec4::new(0.0, 0.0, depth_scale, 0.0),
            Vec4::new(-self.centre.x * scale, -self.centre.y * scale, -self.near * depth_scale - 1.0, 1.0),
        );
        to_clip * view
    }
}

/// Camera-relative world to the light space of `axes` (see `Cascade::round`).
pub(super) fn light_view(axes: (Vec3, Vec3, Vec3)) -> Mat4 {
    let (across, up, along) = axes;
    Mat4::from_cols(across.extend(0.0), up.extend(0.0), along.extend(0.0), Vec4::W).transpose()
}

/// The axes of light space for light from `towards_light`: across it, up and along it (away from
/// the light).
pub(super) fn light_axes(towards_light: Vec3) -> (Vec3, Vec3, Vec3) {
    let along = -towards_light.normalize();
    let reference = if along.y.abs() > VERTICAL_LIGHT { Vec3::X } else { Vec3::Y };
    let across = along.cross(reference).normalize();
    let up = across.cross(along);
    (across, up, along)
}

/// The sphere round the slice `near`..`far` of a view whose corners lie `spread` (the tangent of
/// the angle between the view's axis and a corner) off the axis: its centre's distance along the
/// axis, and its radius.
fn slice_sphere(near: f32, far: f32, spread: f32) -> (f32, f32) {
    let spread_squared = spread * spread;
    let centre = ((far + near) * (1.0 + spread_squared) * 0.5).min(far);
    let radius = ((far - centre) * (far - centre) + far * far * spread_squared).sqrt();
    (centre, radius)
}

impl SunShadows {
    /// The cascades for a camera at `eye` looking along `forward` (a unit vector) with a vertical
    /// field of view `field_of_view` (radians) and the width:height `aspect`, lit from
    /// `towards_light` (a unit vector), each in a square of `tile_size` texels.
    pub fn new(eye: Vec3, forward: Vec3, field_of_view: f32, aspect: f32, towards_light: Vec3, tile_size: f32) -> SunShadows {
        let axes = light_axes(towards_light);
        let view = light_view(axes);
        let half_height = (field_of_view * 0.5).tan();
        let spread = half_height * (1.0 + aspect * aspect).sqrt();
        let mut slice_start = 0.0;
        let cascades = CASCADE_ENDS.map(|slice_end| {
            let (centre_distance, sphere_radius) = slice_sphere(slice_start, slice_end, spread);
            slice_start = slice_end;
            Cascade::round(eye, axes, forward * centre_distance, sphere_radius, tile_size)
        });
        SunShadows { view, cascades }
    }

    /// Camera-relative world to the clip space of cascade `index` (see `Cascade::clip`).
    pub fn clip(&self, index: usize) -> Mat4 {
        self.cascades[index].clip(self.view)
    }

    /// The cascades for the scene shader: (x, y of the square's centre, 1 / its half side, a
    /// texel's side) and (the near depth, 1 / the depth range).
    pub fn uniforms(&self) -> ([[f32; 4]; CASCADE_COUNT], [[f32; 4]; CASCADE_COUNT]) {
        let squares = self.cascades.map(|cascade| [cascade.centre.x, cascade.centre.y, 1.0 / cascade.radius, cascade.texel]);
        let depths = self.cascades.map(|cascade| [cascade.near, 1.0 / (cascade.far - cascade.near), 0.0, 0.0]);
        (squares, depths)
    }
}

/// The cascades hold the shadows up to this far from the camera, m.
pub const SUN_SHADOW_DISTANCE: f32 = CASCADE_ENDS[CASCADE_COUNT - 1];

#[cfg(test)]
mod tests {
    use super::*;

    const TILE: f32 = 2048.0;

    fn shadows(eye: Vec3, forward: Vec3) -> SunShadows {
        SunShadows::new(eye, forward, 62f32.to_radians(), 16.0 / 9.0, Vec3::new(-0.6, 0.7, -0.3).normalize(), TILE)
    }

    #[test]
    fn every_slice_lies_inside_its_cascade() {
        let eye = Vec3::new(31250.0, 80.0, 18300.0);
        let forward = Vec3::new(0.3, -0.2, 0.9).normalize();
        let shadows = shadows(eye, forward);
        let right = forward.cross(Vec3::Y).normalize();
        let up = right.cross(forward);
        let (aspect, half_height) = (16.0 / 9.0, (31f32).to_radians().tan());
        let mut start = 0.0;
        for (index, end) in CASCADE_ENDS.into_iter().enumerate() {
            let clip = shadows.clip(index);
            for distance in [start, end] {
                for (sign_x, sign_y) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
                    let corner = forward * distance + right * (sign_x * half_height * aspect * distance) + up * (sign_y * half_height * distance);
                    let point = clip * corner.extend(1.0);
                    assert!(point.x.abs() <= 1.0 && point.y.abs() <= 1.0, "cascade {index}: {point:?}");
                    assert!(point.z > -1.0 && point.z < 1.0, "cascade {index} depth: {point:?}");
                }
            }
            start = end;
        }
    }

    #[test]
    fn squares_step_by_whole_texels() {
        let forward = Vec3::new(0.0, -0.3, 1.0).normalize();
        let first = shadows(Vec3::new(5000.0, 40.0, 7000.0), forward);
        let moved = shadows(Vec3::new(5000.37, 40.0, 7000.11), forward);
        for (before, after) in first.cascades.iter().zip(&moved.cascades) {
            // the camera moved by `shift` in light space; the square's world position moved by
            // a whole number of texels
            let shift = Vec2::new(first.view.row(0).truncate().dot(Vec3::new(0.37, 0.0, 0.11)), first.view.row(1).truncate().dot(Vec3::new(0.37, 0.0, 0.11)));
            let texels = (after.centre + shift - before.centre) / before.texel;
            assert!((texels - texels.round()).abs().max_element() < 0.05, "{texels:?}");
        }
    }
}
