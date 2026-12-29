//! The railway map: only the lines trains run on, each in a colour of its own, with the stations,
//! the trains on their way and a legend of the lines, over a plain background. The lines that
//! share a track are drawn side by side.

use super::borders::{clip, screen_path};
use super::labels::Occupied;
use super::views::FULL_MAP_ARROW_SIZE;
use super::{rgb, Pose, View, BACKGROUND};
use crate::ui::hud::Hud;
use crate::ui::neon::{arrow, LAVENDER, PLAYER_ARROW};
use crate::ui::text_cache::key;
use crate::world::railway::{Railway, ServiceSpec, StationKind};
use crate::world::World;
use macroquad::prelude::*;
use std::cmp::Reverse;

const HELP: &str = "RAILWAY MAP  -  mouse wheel: zoom,  drag: pan,  right click: marker,  R: main map,  M: close";

/// How a railway line is drawn: its number (empty for the narrow gauge), its colour and how many
/// lanes it is moved to the right of its track, seen along the way out, to lie beside the lines
/// it shares the track with.
struct LineStyle {
    line: &'static str,
    color: Color,
    lane: f32,
}

const LINE_STYLES: [LineStyle; 6] = [
    LineStyle { line: "202", color: Color::from_rgba(70, 160, 255, 255), lane: 0.0 },
    LineStyle { line: "402", color: Color::from_rgba(80, 225, 130, 255), lane: 0.5 },
    LineStyle { line: "427", color: Color::from_rgba(255, 140, 50, 255), lane: -0.5 },
    LineStyle { line: "404", color: Color::from_rgba(255, 80, 165, 255), lane: 0.0 },
    LineStyle { line: "418", color: Color::from_rgba(255, 215, 60, 255), lane: 0.5 },
    LineStyle { line: "", color: Color::from_rgba(185, 145, 255, 255), lane: 0.0 },
];
/// For a line that has no style of its own.
const OTHER_LINE: LineStyle = LineStyle { line: "", color: LAVENDER, lane: 0.0 };

/// The lines, in pixels: their width, the distance between lanes, and the soft glow under them.
const LINE_WIDTH: f32 = 3.5;
const LANE_SPACING: f32 = 4.5;
const GLOW_WIDTH: f32 = 11.0;
const GLOW_ALPHA: f32 = 0.16;
/// Segments are drawn when they come this near the screen, pixels.
const LINE_MARGIN: f32 = 10.0;

/// The stations: discs of these radii (a station's, a halt's) with an edge this wide, pixels.
const STATION_RADIUS: f32 = 5.5;
const HALT_RADIUS: f32 = 3.5;
const MARKER_EDGE_WIDTH: f32 = 2.0;
const MARKER_FILL: Color = Color::from_rgba(245, 247, 255, 255);
const MARKER_EDGE: Color = Color::from_rgba(16, 12, 32, 255);
/// Their names.
const STATION_NAME_SIZE: f32 = 18.0;
const HALT_NAME_SIZE: f32 = 15.0;
const STATION_NAME_COLOR: Color = Color::from_rgba(175, 215, 255, 255);

/// The trains: arrowheads along their way in their line's colour, mixed with this share of white
/// to stand out from it, and what they are and where they go.
const TRAIN_SIZE: f32 = 9.0;
const TRAIN_WHITE: f32 = 0.45;
const TRAIN_NAME_SIZE: f32 = 13.0;

/// Names lie this far (pixels) from the edge of their marker: beside it (far enough for
/// `Occupied` to count them clear of it), and above or below it.
const GAP_BESIDE: f32 = 8.0;
const GAP_OVER: f32 = 5.0;
/// Names keep this far (pixels) around the player's arrow: less than on the main map, or the
/// station the player is at would go without its name.
const PLAYER_CLEARANCE: f32 = 16.0;
/// The middle of a name is this share of its size above its baseline.
const NAME_MIDDLE: f32 = 0.35;

/// The legend under the title: its corner, the room inside its edges, the distance between its
/// lines, the length of the samples of the lines, and where the text begins after them.
const LEGEND_CORNER: Vec2 = Vec2::new(22.0, 78.0);
const LEGEND_PADDING: f32 = 12.0;
const LEGEND_SPACING: f32 = 24.0;
const LEGEND_SAMPLE: f32 = 26.0;
const LEGEND_TEXT_LEFT: f32 = 36.0;
const LEGEND_TEXT_SIZE: f32 = 17.0;
const LEGEND_TEXT_COLOR: Color = Color::from_rgba(230, 222, 250, 255);
const LEGEND_BACKGROUND: Color = Color::from_rgba(28, 18, 52, 225);

/// A train for the railway map.
pub struct TrainMarker {
    pub pose: Pose,
    /// index into `Railway::routes`
    pub route: usize,
}

/// A name placed on the map: its text and the start of its baseline (screen).
pub(super) struct PlacedName {
    pub text: String,
    pub start: Vec2,
    pub size: f32,
    pub color: Color,
}

/// A line of the legend.
struct LegendEntry {
    text: String,
    color: Color,
}

fn line_style(line: &str) -> &'static LineStyle {
    LINE_STYLES.iter().find(|style| style.line == line).unwrap_or(&OTHER_LINE)
}

impl Hud {
    /// The full-screen railway map, at the zoom and pan of `full_map`.
    pub fn railway_map(&mut self, world: &World, player: Pose, (zoom, pan): (f32, Vec2), trains: &[TrainMarker], marker: Option<Vec2>) {
        let railway = &world.railway;
        let view = self.full_screen_view(player.position + pan, zoom);
        let area = view.area;
        draw_rectangle(area.x, area.y, area.w, area.h, rgb(BACKGROUND));
        // the lines are drawn again only when the view changes
        let layer = key((
            "railway",
            view.pixels_per_metre.to_bits(),
            view.centre.x.to_bits(),
            view.centre.y.to_bits(),
            area.w.to_bits(),
            area.h.to_bits(),
        ));
        self.cache.draw_layer(layer, || draw_lines(railway, &view));

        let legend = legend_entries(railway);
        let legend_box = self.legend_box(&legend);
        let mut occupied = Occupied::default();
        for caption in self.captions(HELP) {
            occupied.reserve_box(caption);
        }
        for row in 0..legend.len() {
            occupied.reserve_box(Rect::new(legend_box.x, legend_box.y + LEGEND_PADDING + row as f32 * LEGEND_SPACING, legend_box.w, LEGEND_SPACING));
        }
        let player_on_screen = view.to_screen(player.position);
        occupied.reserve(player_on_screen, player_on_screen, PLAYER_CLEARANCE);
        view.reserve_marker(marker, &mut occupied);
        let mut names = self.draw_stations(railway, &view, &mut occupied);
        names.extend(self.draw_trains(railway, &view, trains, &mut occupied));
        for name in &names {
            self.neon(&name.text, name.start.x, name.start.y, name.size, name.color);
        }
        view.draw_marker(marker);
        arrow(player_on_screen, player.heading, FULL_MAP_ARROW_SIZE, PLAYER_ARROW);
        self.draw_legend(&legend, legend_box);
        self.draw_captions(HELP);
    }

    /// Draws the markers of the stations trains call at and returns their names, those of the
    /// stations with the most routes placed first.
    fn draw_stations(&self, railway: &Railway, view: &View, occupied: &mut Occupied) -> Vec<PlacedName> {
        let mut markers = Vec::new();
        for (index, station) in railway.scenery.stations.iter().enumerate().filter(|(_, station)| station.served) {
            let at = view.to_screen(station.position);
            if !view.shows(at, STATION_RADIUS) {
                continue;
            }
            let (radius, size) = match station.kind {
                StationKind::Station => (STATION_RADIUS, STATION_NAME_SIZE),
                StationKind::Halt => (HALT_RADIUS, HALT_NAME_SIZE),
            };
            draw_circle(at.x, at.y, radius + MARKER_EDGE_WIDTH, MARKER_EDGE);
            draw_circle(at.x, at.y, radius, MARKER_FILL);
            occupied.reserve(at, at, radius);
            let route_count = railway.routes.iter().filter(|route| route.stops.iter().any(|stop| stop.station as usize == index)).count();
            markers.push((route_count, station, at, radius, size));
        }
        markers.sort_by_key(|(route_count, ..)| Reverse(*route_count));
        markers.into_iter().filter_map(|(_, station, at, radius, size)| self.place_name(&station.name, at, radius, (size, STATION_NAME_COLOR), view, occupied)).collect()
    }

    /// Draws the markers of the trains and returns their names, where there is room for them.
    fn draw_trains(&self, railway: &Railway, view: &View, trains: &[TrainMarker], occupied: &mut Occupied) -> Vec<PlacedName> {
        let mut names = Vec::new();
        for train in trains {
            let at = view.to_screen(train.pose.position);
            if !view.shows(at, TRAIN_SIZE) {
                continue;
            }
            let spec = railway.spec_of(train.route);
            let line_color = line_style(spec.line).color;
            let whitened = line_color.to_vec().lerp(Vec4::ONE, TRAIN_WHITE);
            arrow(at, train.pose.heading, TRAIN_SIZE, Color::from_vec(whitened));
            let title = format!("{} to {}", spec.name(), railway.routes[train.route].destination);
            names.extend(self.place_name(&title, at, TRAIN_SIZE, (TRAIN_NAME_SIZE, line_color), view, occupied));
        }
        names
    }

    /// A place for `text` beside the marker of `radius` at `at`: right of it, left of it, above
    /// or below, whichever is the first on screen and clear of the other names, if any is.
    pub(super) fn place_name(&self, text: &str, at: Vec2, radius: f32, (size, color): (f32, Color), view: &View, occupied: &mut Occupied) -> Option<PlacedName> {
        let width = self.measure(text, size);
        let (beside, over) = (radius + GAP_BESIDE, radius + GAP_OVER + size * 0.5);
        // (the left ends of the middle line of the text)
        let lefts = [vec2(beside, 0.0), vec2(-beside - width, 0.0), vec2(-width * 0.5, -over), vec2(-width * 0.5, over)];
        lefts.into_iter().map(|offset| at + offset).find_map(|from| {
            let to = from + vec2(width, 0.0);
            if !view.shows(from, 0.0) || !view.shows(to, 0.0) || occupied.collides(from, to, size) {
                return None;
            }
            occupied.reserve(from, to, size);
            // (on whole pixels, so that the name of a moving train is not laid out every frame)
            let start = (from + vec2(0.0, size * NAME_MIDDLE)).round();
            Some(PlacedName { text: text.to_string(), start, size, color })
        })
    }

    /// The box on screen the legend fills.
    fn legend_box(&self, entries: &[LegendEntry]) -> Rect {
        let text_width = entries.iter().map(|entry| self.measure(&entry.text, LEGEND_TEXT_SIZE)).fold(0.0, f32::max);
        Rect::new(LEGEND_CORNER.x, LEGEND_CORNER.y, LEGEND_TEXT_LEFT + text_width + 2.0 * LEGEND_PADDING, entries.len() as f32 * LEGEND_SPACING + 2.0 * LEGEND_PADDING)
    }

    fn draw_legend(&mut self, entries: &[LegendEntry], legend_box: Rect) {
        draw_rectangle(legend_box.x, legend_box.y, legend_box.w, legend_box.h, LEGEND_BACKGROUND);
        let left = legend_box.x + LEGEND_PADDING;
        for (row, entry) in entries.iter().enumerate() {
            let middle = legend_box.y + LEGEND_PADDING + (row as f32 + 0.5) * LEGEND_SPACING;
            draw_line(left, middle, left + LEGEND_SAMPLE, middle, LINE_WIDTH, entry.color);
            self.text(&entry.text, left + LEGEND_TEXT_LEFT, middle + LEGEND_TEXT_SIZE * NAME_MIDDLE, LEGEND_TEXT_SIZE, LEGEND_TEXT_COLOR);
        }
    }
}

/// A railway line on the map.
struct Line {
    /// its services that run between termini of their own, by the index of the first service
    /// (`Railway::services`) that does; the other services run over the same stretch
    stretches: Vec<usize>,
    /// everyone who runs trains on it, each once
    operators: Vec<&'static str>,
}

/// The lines, in the order of their first services.
fn lines(railway: &Railway) -> Vec<(&'static str, Line)> {
    let mut lines: Vec<(&'static str, Line)> = Vec::new();
    for (index, service) in railway.services.iter().enumerate() {
        let spec = service.spec;
        let line = match lines.iter().position(|(number, _)| *number == spec.line) {
            Some(position) => &mut lines[position].1,
            None => {
                lines.push((spec.line, Line { stretches: Vec::new(), operators: Vec::new() }));
                &mut lines.last_mut().expect("a line was just added").1
            }
        };
        let termini = |spec: &ServiceSpec| (spec.from.name(), spec.to.name());
        if !line.stretches.iter().any(|stretch| termini(railway.services[*stretch].spec) == termini(spec)) {
            line.stretches.push(index);
        }
        if !line.operators.contains(&spec.operator) {
            line.operators.push(spec.operator);
        }
    }
    lines
}

/// The stations a service runs between and through, in order.
fn stations_of(spec: &ServiceSpec) -> Vec<&'static str> {
    let mut stations = vec![spec.from.name()];
    stations.extend(spec.via);
    stations.push(spec.to.name());
    stations
}

/// The lines, where they go and who runs them. A stretch that carries on from where the one
/// before it ends continues its list of stations; one that does not starts a list of its own.
fn legend_entries(railway: &Railway) -> Vec<LegendEntry> {
    lines(railway)
        .into_iter()
        .map(|(number, line)| {
            let mut routes: Vec<Vec<&'static str>> = Vec::new();
            for stretch in &line.stretches {
                let stations = stations_of(railway.services[*stretch].spec);
                match routes.last_mut() {
                    Some(route) if route.last() == stations.first() => route.extend(&stations[1..]),
                    _ => routes.push(stations),
                }
            }
            let routes: Vec<String> = routes.iter().map(|stations| stations.join(" - ")).collect();
            let label = if number.is_empty() { String::new() } else { format!("{number}   ") };
            LegendEntry { text: format!("{label}{}   ({})", routes.join(",  "), line.operators.join(", ")), color: line_style(number).color }
        })
        .collect()
}

/// Draws the lines that cross the view: first all the glows, then the lines over them. Each
/// stretch of a line is drawn along the way out of its first service (the way back runs on the
/// same track or beside it).
fn draw_lines(railway: &Railway, view: &View) {
    let mut paths: Vec<(Vec<Vec2>, &LineStyle)> = Vec::new();
    for (number, line) in lines(railway) {
        let style = line_style(number);
        for stretch in line.stretches {
            paths.push((screen_path(&railway.routes[railway.services[stretch].routes[0]].path.points, view), style));
        }
    }
    for (path, style) in &paths {
        draw_band(path, style.lane * LANE_SPACING, GLOW_WIDTH, Color { a: GLOW_ALPHA, ..style.color }, view);
    }
    for (path, style) in &paths {
        draw_band(path, style.lane * LANE_SPACING, LINE_WIDTH, style.color, view);
    }
}

/// Draws a band `width` wide along a path on screen, moved `offset` to the right of it, in
/// quads that share their corners at the bends, so that they neither leave gaps nor overlap.
fn draw_band(path: &[Vec2], offset: f32, width: f32, color: Color, view: &View) {
    let area = view.area;
    let reach = Rect::new(area.x - LINE_MARGIN, area.y - LINE_MARGIN, area.w + 2.0 * LINE_MARGIN, area.h + 2.0 * LINE_MARGIN);
    let sides = sides(path);
    for (ends, side) in path.windows(2).zip(sides.windows(2)) {
        if clip(ends[0], ends[1], reach).is_none() {
            continue;
        }
        let corner = |end: usize, across: f32| ends[end] + side[end] * across;
        let (left, right) = (offset - width * 0.5, offset + width * 0.5);
        draw_triangle(corner(0, left), corner(1, left), corner(1, right), color);
        draw_triangle(corner(0, left), corner(1, right), corner(0, right), color);
    }
}

/// At each point of a path on screen, the vector to the right of it that leads to the path
/// moved one pixel that way (mitred at the bends).
fn sides(path: &[Vec2]) -> Vec<Vec2> {
    /// Sharp bends are cut off: the vectors get no longer than 1 / this.
    const MIN_MITRE_COSINE: f32 = 0.5;
    let right_of = |start: Vec2, end: Vec2| (end - start).normalize_or_zero().perp();
    (0..path.len())
        .map(|index| {
            let before = if index > 0 { right_of(path[index - 1], path[index]) } else { Vec2::ZERO };
            let after = if index + 1 < path.len() { right_of(path[index], path[index + 1]) } else { Vec2::ZERO };
            let middle = (before + after).normalize_or_zero();
            middle / middle.dot(before).max(middle.dot(after)).max(MIN_MITRE_COSINE)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::railway::SERVICES;

    #[test]
    fn every_line_has_a_colour_of_its_own() {
        for spec in &SERVICES {
            assert_eq!(LINE_STYLES.iter().filter(|style| style.line == spec.line).count(), 1, "line {:?}", spec.line);
        }
    }

    #[test]
    fn a_moved_path_stays_parallel_round_a_corner() {
        // east, then south (down the screen): the right-hand side is the inside of the corner
        let path = [vec2(0.0, 0.0), vec2(10.0, 0.0), vec2(10.0, 10.0)];
        let moved: Vec<Vec2> = path.iter().zip(sides(&path)).map(|(point, side)| *point + side * 2.0).collect();
        let expected = [vec2(0.0, 2.0), vec2(8.0, 2.0), vec2(8.0, 10.0)];
        assert!(moved.iter().zip(expected).all(|(point, expected)| point.abs_diff_eq(expected, 1e-4)), "{moved:?}");
    }
}
