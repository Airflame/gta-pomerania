//! What is in view: the six planes of a view (the camera's, or a shadow map's), and meshes that
//! lie together in a group, so that the groups out of view are passed over whole. Thousands of
//! meshes are loaded, and each is asked about in every pass of the frame (the cascades, the far
//! and the near part of the scene, the glow), so the test has to be cheap.

use super::{GpuMesh, Renderer};
use macroquad::prelude::{Mat4, Vec3, Vec4};

/// The planes that bound a view (xyz: pointing inwards, w: the offset; a point is inside where its
/// product is not negative), each as its components above 0 and those below: a box's corner
/// furthest inside takes its `max` along the former and its `min` along the latter.
#[derive(Clone, Copy)]
pub(super) struct Frustum {
    planes: [(Vec4, Vec4); 6],
}

impl Frustum {
    /// The bounds of the view that `view_projection` takes to clip space.
    pub fn new(view_projection: Mat4) -> Frustum {
        let [across, up, depth, w] = [0, 1, 2, 3].map(|row| view_projection.row(row));
        let planes = [across + w, w - across, up + w, w - up, depth + w, w - depth];
        Frustum { planes: planes.map(|plane| (plane.max(Vec4::ZERO), plane.min(Vec4::ZERO))) }
    }

    /// Whether the box is not wholly behind one of the planes.
    pub fn touches(&self, min: Vec3, max: Vec3) -> bool {
        let (min, max) = (min.extend(1.0), max.extend(1.0));
        self.planes.iter().all(|(above, below)| above.dot(max) + below.dot(min) >= 0.0)
    }
}

/// Meshes that lie together (of a region, or a location), and the box round them all.
pub struct MeshGroup {
    pub meshes: Vec<GpuMesh>,
    min: Vec3,
    max: Vec3,
}

impl MeshGroup {
    pub fn new(meshes: Vec<GpuMesh>) -> MeshGroup {
        let min = meshes.iter().map(|mesh| mesh.min).fold(Vec3::INFINITY, Vec3::min);
        let max = meshes.iter().map(|mesh| mesh.max).fold(Vec3::NEG_INFINITY, Vec3::max);
        MeshGroup { meshes, min, max }
    }
}

/// The distance in plan from `point` to the box `min`..`max`, m.
fn gap_in_plan(point: Vec3, min: Vec3, max: Vec3) -> f32 {
    let gap = (min - point).max(point - max).max(Vec3::ZERO);
    (gap.x * gap.x + gap.z * gap.z).sqrt()
}

impl Renderer {
    /// Is `point` in the camera's field of view (however far off, and whatever stands before it)?
    pub fn in_view(&self, point: Vec3) -> bool {
        /// This much past the edges of the screen counts too (a share of half its size).
        const MARGIN: f32 = 0.15;
        let clip = self.camera_view_projection * point.extend(1.0);
        clip.w > 0.0 && clip.x.abs().max(clip.y.abs()) < clip.w * (1.0 + MARGIN)
    }

    /// Returns true if the box is (at least partly) within the fog distance and the view frustum
    /// (while a shadow map is drawn: the map's).
    pub fn is_visible(&self, min: Vec3, max: Vec3) -> bool {
        let sight = self.casting.get().map_or(self.fog_end, |casting| casting.sight);
        gap_in_plan(self.camera_position, min, max) <= sight && self.frustum.touches(min, max)
    }

    /// The meshes of `groups` that are visible (see `is_visible`).
    pub fn visible<'a>(&self, groups: impl IntoIterator<Item = &'a MeshGroup>) -> impl Iterator<Item = &'a GpuMesh> {
        let groups = groups.into_iter().filter(|group| self.is_visible(group.min, group.max));
        groups.flat_map(|group| &group.meshes).filter(|mesh| self.is_visible(mesh.min, mesh.max))
    }

    /// The meshes of `groups` that are visible, the nearest to the camera first: what they hide is
    /// then not shaded in vain.
    pub fn visible_nearest_first<'a>(&self, groups: impl IntoIterator<Item = &'a MeshGroup>) -> Vec<&'a GpuMesh> {
        let distance = |mesh: &GpuMesh| gap_in_plan(self.camera_position, mesh.min, mesh.max);
        let mut meshes: Vec<(f32, &GpuMesh)> = self.visible(groups).map(|mesh| (distance(mesh), mesh)).collect();
        meshes.sort_by(|(distance_a, _), (distance_b, _)| distance_a.total_cmp(distance_b));
        meshes.into_iter().map(|(_, mesh)| mesh).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// As the test was done corner by corner: outside if all 8 corners are outside one plane.
    fn corners_touch(view_projection: Mat4, min: Vec3, max: Vec3) -> bool {
        let corners = (0..8).map(|corner| Vec3::new(if corner & 1 == 0 { min.x } else { max.x }, if corner & 2 == 0 { min.y } else { max.y }, if corner & 4 == 0 { min.z } else { max.z }));
        let clips: Vec<Vec4> = corners.map(|corner| view_projection * corner.extend(1.0)).collect();
        let distances = |clip: &Vec4| [clip.x + clip.w, clip.w - clip.x, clip.y + clip.w, clip.w - clip.y, clip.z + clip.w, clip.w - clip.z];
        (0..6).all(|plane| clips.iter().any(|clip| distances(clip)[plane] >= 0.0))
    }

    #[test]
    fn a_box_touches_the_view_if_its_corners_do() {
        let eye = Vec3::new(120.0, 30.0, -80.0);
        let view_projection = Mat4::perspective_rh_gl(1.1, 1.6, 0.8, 900.0) * Mat4::look_at_rh(eye, eye + Vec3::new(0.7, -0.2, 0.4), Vec3::Y);
        let frustum = Frustum::new(view_projection);
        let mut seen = 0;
        for row in -20..20 {
            for column in -20..20 {
                for level in -2..3 {
                    let min = eye + Vec3::new(column as f32 * 51.3, level as f32 * 47.1, row as f32 * 49.7);
                    let max = min + Vec3::new(40.0, 25.0, 60.0);
                    assert_eq!(frustum.touches(min, max), corners_touch(view_projection, min, max), "{min} {max}");
                    seen += frustum.touches(min, max) as i32;
                }
            }
        }
        assert!((100..2000).contains(&seen), "some in view, some not: {seen}");
    }

    #[test]
    fn a_group_with_no_meshes_is_nowhere() {
        let group = MeshGroup::new(Vec::new());
        assert!(!Frustum::new(Mat4::IDENTITY).touches(group.min, group.max));
        assert!(gap_in_plan(Vec3::ZERO, group.min, group.max).is_infinite());
    }
}
