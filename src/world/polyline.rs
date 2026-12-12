//! Walking along polylines (roads, rails, rivers): points and directions at a distance.

use macroquad::math::Vec2;

/// `direction` turned a quarter to the left (in world x/z: from east towards south).
pub fn perp(direction: Vec2) -> Vec2 {
    Vec2::new(-direction.y, direction.x)
}

/// Point and unit direction at distance `distance` along `points`.
pub fn point_at(points: &[Vec2], distance: f32) -> (Vec2, Vec2) {
    let PolylinePosition { point, direction, .. } = position_at(points, distance);
    (point, direction)
}

/// A position along a polyline.
#[derive(Clone, Copy)]
pub struct PolylinePosition {
    pub point: Vec2,
    /// unit direction of the segment
    pub direction: Vec2,
    /// index of the segment
    pub segment: usize,
    /// how far along the segment (0..1)
    pub fraction: f32,
}

/// The position at distance `distance` along `points` (clamped to the ends).
pub fn position_at(points: &[Vec2], distance: f32) -> PolylinePosition {
    let mut start = 0.0;
    for (segment, pair) in points.windows(2).enumerate() {
        let length = pair[0].distance(pair[1]);
        if start + length >= distance && length > 0.0 {
            let direction = (pair[1] - pair[0]) / length;
            let fraction = ((distance - start) / length).clamp(0.0, 1.0);
            return PolylinePosition { point: pair[0] + direction * (distance - start).max(0.0), direction, segment, fraction };
        }
        start += length;
    }
    let count = points.len();
    PolylinePosition { point: points[count - 1], direction: (points[count - 1] - points[count - 2]).normalize_or_zero(), segment: count - 2, fraction: 1.0 }
}

/// The length of a polyline.
pub fn polyline_length(points: &[Vec2]) -> f32 {
    points.windows(2).map(|pair| pair[0].distance(pair[1])).sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn points_along_a_polyline() {
        let points = [Vec2::ZERO, Vec2::new(10.0, 0.0), Vec2::new(10.0, 10.0)];
        assert_eq!(point_at(&points, 5.0), (Vec2::new(5.0, 0.0), Vec2::X));
        assert_eq!(point_at(&points, 15.0), (Vec2::new(10.0, 5.0), Vec2::Y));
        let past_the_end = position_at(&points, 25.0);
        assert_eq!((past_the_end.point, past_the_end.segment, past_the_end.fraction), (Vec2::new(10.0, 10.0), 1, 1.0));
        assert_eq!(polyline_length(&points), 20.0);
        assert_eq!(perp(Vec2::X), Vec2::Y);
    }
}
