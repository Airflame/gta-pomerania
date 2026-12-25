use super::*;

/// The furthest the vertices of `mesh` reach along each axis, both ways.
fn extent(mesh: &MeshBuilder) -> (Vec3, Vec3) {
    let points = mesh.vertices.iter().map(|vertex| Vec3::from(vertex.position));
    points.fold((Vec3::INFINITY, Vec3::NEG_INFINITY), |(min, max), point| (min.min(point), max.max(point)))
}

#[test]
fn cars_keep_to_their_size() {
    for kind in CarKind::ALL {
        let meshes = build_car(kind);
        let spec = kind.spec();
        let (min, max) = extent(&meshes.body);
        // (the bellows and the roofs reach a little over)
        let overhang = 0.45;
        assert!(max.x < spec.length * 0.5 + overhang && min.x > -spec.length * 0.5 - overhang, "{kind:?}: {min} {max}");
        assert!(max.x > spec.length * 0.5 - 0.3, "{kind:?} reaches its front: {max}");
        assert!(max.z < spec.width * 0.5 + 0.2 && min.z > -spec.width * 0.5 - 0.2, "{kind:?}: {min} {max}");
    }
}

#[test]
fn what_is_inside_stays_inside() {
    for kind in CarKind::ALL {
        let meshes = build_car(kind);
        if meshes.interior.vertices.is_empty() {
            continue;
        }
        let (min, max) = extent(&meshes.interior);
        let half_width = kind.spec().width * 0.5;
        assert!(min.z > -half_width && max.z < half_width && min.y > 0.9 && max.y < kind.spec().height, "{kind:?}: {min} {max}");
    }
}
