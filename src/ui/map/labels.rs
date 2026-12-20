//! What the names on the map share: light text with a dark outline, written straight or glyph by
//! glyph along a curve, and the screen segments the names already placed take up, which the
//! next ones keep clear of.

use crate::geometry::closest_point_on_segment;
use macroquad::prelude::*;

/// Names keep clear of each other by this share of their sizes added, measured at this many
/// points along them.
const CLEARANCE_SHARE: f32 = 0.55;
const CLEARANCE_SAMPLES: usize = 8;
/// The baseline is moved this share of the size off the line a name is centred on, so the
/// letters sit on it.
pub(super) const BASELINE_SHIFT: f32 = 0.33;

/// Screen segments that names keep clear of, each with the size of the text along it (or the
/// room to keep round it), in pixels.
#[derive(Clone, Default)]
pub(super) struct Occupied {
    segments: Vec<(Vec2, Vec2, f32)>,
}

impl Occupied {
    pub(super) fn reserve(&mut self, start: Vec2, end: Vec2, size: f32) {
        self.segments.push((start, end, size));
    }

    /// Reserves a box of text (a caption): the line along its middle.
    pub(super) fn reserve_box(&mut self, text: Rect) {
        let middle = text.y + text.h * 0.5;
        self.reserve(vec2(text.x, middle), vec2(text.x + text.w, middle), text.h);
    }

    /// Whether text of `size` along `start`-`end` comes too near what is already there.
    pub(super) fn collides(&self, start: Vec2, end: Vec2, size: f32) -> bool {
        self.segments.iter().any(|(other_start, other_end, other_size)| {
            (0..=CLEARANCE_SAMPLES).any(|sample| {
                let point = start.lerp(end, sample as f32 / CLEARANCE_SAMPLES as f32);
                closest_point_on_segment(point, *other_start, *other_end).0.distance(point) < (size + other_size) * CLEARANCE_SHARE
            })
        })
    }

    /// Whether text of `size` along the path through `points` comes too near what is already
    /// there.
    pub(super) fn path_collides(&self, points: &[Vec2], size: f32) -> bool {
        path_segments(points).any(|(start, end)| self.collides(start, end, size))
    }

    /// Reserves the path through `points` for text of `size`.
    pub(super) fn reserve_path(&mut self, points: &[Vec2], size: f32) {
        for (start, end) in path_segments(points) {
            self.reserve(start, end, size);
        }
    }
}

/// The segments of a path (a path of one point is a segment of no length).
fn path_segments(points: &[Vec2]) -> impl Iterator<Item = (Vec2, Vec2)> + '_ {
    let single = (points.len() == 1).then(|| (points[0], points[0]));
    points.windows(2).map(|pair| (pair[0], pair[1])).chain(single)
}

/// A piece of text placed on the map: a whole name, or one glyph of a name written along a curve.
pub(super) struct MapText {
    pub text: String,
    /// start of the baseline (screen)
    pub start: Vec2,
    /// radians, clockwise on screen
    pub rotation: f32,
    pub size: f32,
    pub color: Color,
    pub font: Option<Font>,
}

impl MapText {
    /// A name written along the straight line from `centre` in screen direction `direction` (a
    /// unit vector), centred on it; `width` is its width in pixels.
    pub(super) fn straight(text: String, centre: Vec2, direction: Vec2, width: f32, size: f32, color: Color, font: Option<Font>) -> MapText {
        let across = vec2(-direction.y, direction.x);
        let start = centre - direction * (width * 0.5) + across * (size * BASELINE_SHIFT);
        MapText { text, start, rotation: direction.y.atan2(direction.x), size, color, font }
    }

    fn params(&self, color: Color) -> TextParams<'_> {
        TextParams { font: self.font.as_ref(), font_size: self.size as u16, rotation: self.rotation, color, ..Default::default() }
    }
}

/// Draws the texts light with a dark outline (copies shifted all round them): first all the
/// outlines, then all the letters, so that the outline of a glyph never covers its neighbour.
pub(super) fn draw_texts(texts: &[MapText]) {
    const OUTLINE: Color = Color::from_rgba(10, 4, 24, 235);
    const OUTLINE_OFFSETS: [Vec2; 8] = [
        Vec2::new(-1.2, 0.0),
        Vec2::new(1.2, 0.0),
        Vec2::new(0.0, -1.2),
        Vec2::new(0.0, 1.2),
        Vec2::new(-0.9, -0.9),
        Vec2::new(0.9, 0.9),
        Vec2::new(-0.9, 0.9),
        Vec2::new(0.9, -0.9),
    ];
    for text in texts {
        for offset in OUTLINE_OFFSETS {
            draw_text_ex(&text.text, text.start.x + offset.x, text.start.y + offset.y, text.params(OUTLINE));
        }
    }
    for text in texts {
        draw_text_ex(&text.text, text.start.x, text.start.y, text.params(text.color));
    }
}

/// Where the glyphs of a name written along a curved path go.
pub(super) struct CurvedText {
    pub glyphs: Vec<MapText>,
    /// the middles of the glyphs, in order (screen), to keep other names clear of
    pub middles: Vec<Vec2>,
}

/// Lays out a name glyph by glyph along a path, centred on it, its baseline `raise` pixels above
/// it. `glyphs` are the name's characters and their advances (pixels); `point_at(offset)` is the
/// screen point `offset` pixels along the path from the middle of the name (negative: before
/// it), in reading order. None where the path bends too sharply for the name to be read.
pub(super) fn along_path(glyphs: &[(String, f32)], point_at: &dyn Fn(f32) -> Vec2, raise: f32, size: f32, color: Color, font: Option<&Font>) -> Option<CurvedText> {
    /// The direction may change by at most this much from one glyph to the next, and between
    /// any glyph and the whole name, radians.
    const MAX_GLYPH_TURN: f32 = 0.3;
    const MAX_BEND: f32 = 0.7;
    /// The direction at a glyph is taken over this share of its advance on either side.
    const TANGENT_REACH: f32 = 0.75;
    /// The middle of a glyph is this share of the size above its baseline.
    const MIDDLE_HEIGHT: f32 = 0.35;
    let total: f32 = glyphs.iter().map(|(_, advance)| advance).sum();
    let chord = point_at(total * 0.5) - point_at(-total * 0.5);
    let chord_angle = chord.y.atan2(chord.x);
    let mut along = -total * 0.5;
    let mut placed = CurvedText { glyphs: Vec::with_capacity(glyphs.len()), middles: Vec::with_capacity(glyphs.len()) };
    let mut previous_angle: Option<f32> = None;
    for (text, advance) in glyphs {
        let middle = along + advance * 0.5;
        let reach = advance.max(1.0) * TANGENT_REACH;
        let tangent = (point_at(middle + reach) - point_at(middle - reach)).normalize_or_zero();
        if tangent == Vec2::ZERO {
            return None;
        }
        let angle = tangent.y.atan2(tangent.x);
        let turn = |from: f32| (angle - from + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
        if turn(chord_angle).abs() > MAX_BEND || previous_angle.is_some_and(|previous| turn(previous).abs() > MAX_GLYPH_TURN) {
            return None;
        }
        previous_angle = Some(angle);
        let up = vec2(tangent.y, -tangent.x);
        let baseline = point_at(middle) + up * raise;
        placed.glyphs.push(MapText { text: text.clone(), start: baseline - tangent * (advance * 0.5), rotation: angle, size, color, font: font.cloned() });
        placed.middles.push(baseline + up * (size * MIDDLE_HEIGHT));
        along += advance;
    }
    Some(placed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_keep_clear_of_each_other() {
        let mut occupied = Occupied::default();
        occupied.reserve(vec2(0.0, 0.0), vec2(100.0, 0.0), 14.0);
        assert!(occupied.collides(vec2(50.0, 10.0), vec2(150.0, 10.0), 14.0), "overlapping");
        assert!(!occupied.collides(vec2(0.0, 40.0), vec2(100.0, 40.0), 14.0), "a line below");
        assert!(occupied.path_collides(&[vec2(200.0, 0.0), vec2(150.0, 0.0), vec2(105.0, 0.0)], 14.0), "the end of a path");
    }

    /// The characters of `text` with a fixed advance.
    fn glyphs(text: &str, advance: f32) -> Vec<(String, f32)> {
        text.chars().map(|letter| (letter.to_string(), advance)).collect()
    }

    #[test]
    fn a_name_follows_a_gentle_curve() {
        // a wide arc of radius 400 px round (0, 400), from its top towards the right
        let arc = |offset: f32| {
            let angle = offset / 400.0;
            vec2(angle.sin() * 400.0, 400.0 - angle.cos() * 400.0)
        };
        let placed = along_path(&glyphs("Radew", 10.0), &arc, 3.0, 14.0, WHITE, None).expect("gentle enough");
        assert_eq!(placed.glyphs.len(), 5);
        let middle = &placed.glyphs[2];
        assert!(middle.rotation.abs() < 1e-3, "level at the top of the arc: {}", middle.rotation);
        assert!((middle.start - vec2(-5.0, -3.0)).length() < 0.1, "half a glyph back, raised: {:?}", middle.start);
        assert!(placed.glyphs[4].rotation > placed.glyphs[0].rotation, "turning with the arc");
        assert!(placed.middles.iter().all(|middle| middle.y < 0.0), "the glyphs are above the path");
    }

    #[test]
    fn a_name_does_not_go_round_a_sharp_bend() {
        // straight east, then straight south
        let corner = |offset: f32| if offset < 0.0 { vec2(offset, 0.0) } else { vec2(0.0, offset) };
        assert!(along_path(&glyphs("Unieść", 10.0), &corner, 3.0, 14.0, WHITE, None).is_none());
    }
}
