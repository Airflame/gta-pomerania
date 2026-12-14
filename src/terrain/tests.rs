//! Unit tests of the terrain.

use super::*;

/// Pieces cut from a triangle cover it exactly, also far from the origin (Jamno lies 13 km
/// out, where a careless area test dropped metre-sized pieces and left holes in the ground).
#[test]
fn conform_covers_the_triangle_far_out() {
    let (columns, rows) = (16, 16);
    let heights = (0..columns * rows).map(|index| ((index * 7919) % 13) as f32 * 0.5).collect();
    let terrain = Terrain { origin: Vec2::new(1300.0, -13300.0), columns, rows, heights, depths: Vec::new(), sea: Vec::new(), block_highest: Vec::new(), block_columns: 0 };
    let area = |polygon: &[Vec2]| (1..polygon.len() - 1).map(|corner| (polygon[corner] - polygon[0]).perp_dot(polygon[corner + 1] - polygon[0]) as f64).sum::<f64>().abs() * 0.5;
    for case in 0..200 {
        let corner = Vec2::new(1340.0 + (case % 20) as f32 * 3.7, -13250.0 + (case / 20) as f32 * 4.1);
        let size = 1.0 + (case % 7) as f32 * 2.3;
        let triangle = [corner, corner + Vec2::new(size, 0.3 * size), corner + Vec2::new(0.2 * size, 0.9 * size)];
        let mut covered = 0.0;
        terrain.conform(triangle, &mut |piece: &[Vec2]| covered += area(&piece.iter().map(|point| *point - corner).collect::<Vec<_>>()), 0);
        let expected = area(&triangle.map(|point| point - corner));
        assert!((covered - expected).abs() < 1e-3 * expected.max(1.0), "triangle {case}: pieces {covered} m², triangle {expected} m²");
    }
}
