//! Small world detail built from OSM points and lines: the Baltic Sea (from the coastline),
//! traffic lights, bus shelters, benches, fountains, memorials, city walls and hedges,
//! piers and groynes, lattice masts, boats on large lakes and beach umbrellas. Fountain basins,
//! floating fountains, park lanterns, gazebos, artworks, busts and swans come from `park`.

mod linear;
mod monuments;
mod street;
mod water;

pub(crate) use street::bus_shelter;

use crate::geometry;
use crate::osm::{tag, Area, MapData};
use crate::render::MeshBuilder;
use crate::scenery::park::{self, Park, Parks};
use crate::scenery::{campus, mielno};
use crate::world::{join_chains, parse_number, perp, polyline_length, Chunks, RoadKind, Roads};
use macroquad::math::Vec2;

const WOOD: [u8; 3] = [150, 110, 82];
const METAL: [u8; 3] = [70, 68, 82];
const STONE: [u8; 3] = [178, 172, 180];

/// About how far the kerb is from the middle of a road of this kind, m.
fn road_half_width(kind: RoadKind) -> f32 {
    match kind {
        RoadKind::Major => 5.5,
        RoadKind::Minor => 3.3,
        _ => 2.6,
    }
}

/// The coast is the longest chain of coastline ways, if at least this long, m.
const MIN_COASTLINE_LENGTH: f32 = 2000.0;
/// The sea reaches this far north of the coast's northernmost point, and this far past its ends, m.
const SEA_NORTH_REACH: f32 = 12000.0;
const SEA_END_REACH: f32 = 9000.0;

/// Triangles of the sea north of the coastline (the coast here runs roughly west-east).
pub fn sea(data: &MapData) -> Vec<[Vec2; 3]> {
    let parts: Vec<Vec<Vec2>> = data.ways.iter().filter(|way| tag(&way.tags, "natural") == "coastline").map(|way| way.points.clone()).collect();
    if parts.is_empty() {
        return Vec::new();
    }
    let mut chains = join_chains(parts);
    chains.sort_by(|first, second| polyline_length(second).partial_cmp(&polyline_length(first)).unwrap());
    let mut coast = chains.swap_remove(0);
    if polyline_length(&coast) < MIN_COASTLINE_LENGTH {
        return Vec::new();
    }
    if coast[0].x > coast.last().unwrap().x {
        coast.reverse();
    }
    let (west_end, east_end) = (coast[0], *coast.last().unwrap());
    let north = coast.iter().map(|point| point.y).fold(f32::MAX, f32::min) - SEA_NORTH_REACH;
    let mut polygon = coast;
    polygon.push(Vec2::new(east_end.x + SEA_END_REACH, east_end.y));
    polygon.push(Vec2::new(east_end.x + SEA_END_REACH, north));
    polygon.push(Vec2::new(west_end.x - SEA_END_REACH, north));
    polygon.push(Vec2::new(west_end.x - SEA_END_REACH, west_end.y));
    geometry::triangulate(&polygon, &[])
}

/// Traffic lights stand by the nearest drivable road within this distance (m), this far
/// beyond its kerb; bus shelters likewise.
const TRAFFIC_SIGNAL_REACH: f32 = 12.0;
const TRAFFIC_LIGHT_KERB_MARGIN: f32 = 0.8;
const BUS_STOP_REACH: f32 = 15.0;
const BUS_SHELTER_KERB_MARGIN: f32 = 2.4;
/// Bodies of water smaller than this may be ponds with floating fountains (m²); lakes larger
/// than the next carry boats.
const MAX_POND_AREA: f32 = 2.0e5;
const MIN_BOATING_LAKE_AREA: f32 = 1.0e6;
/// The radio and TV tower on Góra Chełmska has no height tag; it is this high, m.
const CHELMSKA_TOWER_HEIGHT: f32 = 87.0;
/// Towers at least this high count as telecom towers even untagged; untagged masts are mostly
/// mobile-phone masts of the next height; masts from the third up are marked red and white.
const MIN_TELECOM_TOWER_HEIGHT: f32 = 30.0;
const UNTAGGED_MAST_HEIGHT: f32 = 30.0;
const MIN_MARKED_MAST_HEIGHT: f32 = 60.0;
/// Piers without a width tag are this wide, m.
const DEFAULT_PIER_WIDTH: f32 = 3.0;

/// Builds the props into `chunks`, adds the walls that stop vehicles to `walls`, and returns
/// the number of props.
pub fn build(chunks: &mut Chunks, data: &MapData, roads: Roads, walls: &mut Vec<(Vec2, Vec2)>, the_park: &Park) -> usize {
    let mut count = 0;
    // fountains mapped as areas (a node inside one is the same fountain) and the ponds that
    // carry floating fountains
    let basins: Vec<&Area> = data.areas.iter().filter(|area| tag(&area.tags, "amenity") == "fountain").collect();
    let ponds: Vec<&Area> = data
        .areas
        .iter()
        .filter(|area| tag(&area.tags, "natural") == "water" && geometry::signed_area(&area.outer).abs() < MAX_POND_AREA)
        .collect();

    // ---- point features
    for point in &data.points {
        let tags = &point.tags;
        let position = point.position;
        let variant = geometry::hash01(position.x, position.y, 40);
        let mut mesh = MeshBuilder::new();
        let mut glow = MeshBuilder::new();
        match (tag(tags, "highway"), tag(tags, "amenity"), tag(tags, "historic"), tag(tags, "man_made")) {
            ("traffic_signals", _, _, _) => {
                let Some((road_point, direction, kind)) = roads.nearest(position, TRAFFIC_SIGNAL_REACH, RoadKind::drivable) else { continue };
                let side = perp(direction);
                let pole = road_point + side * (road_half_width(kind) + TRAFFIC_LIGHT_KERB_MARGIN);
                street::traffic_light(&mut mesh, &mut glow, pole, -side, direction, variant);
            }
            ("bus_stop", _, _, _) => {
                let Some((road_point, direction, kind)) = roads.nearest(position, BUS_STOP_REACH, RoadKind::drivable) else { continue };
                let side = perp(direction);
                let side_sign = if (position - road_point).dot(side) >= 0.0 { 1.0 } else { -1.0 };
                let shelter_position = road_point + side * side_sign * (road_half_width(kind) + BUS_SHELTER_KERB_MARGIN);
                street::bus_shelter(&mut mesh, &mut glow, shelter_position, direction, side * side_sign, variant);
            }
            (_, "bench", _, _) => street::bench(&mut mesh, position, variant * std::f32::consts::TAU),
            (_, "fountain", _, _) if basins.iter().any(|basin| geometry::point_in_polygon(position, &basin.outer)) => continue,
            (_, "fountain", _, _) if park::floating(tags, position, &ponds) => park::floating_fountain(&mut mesh, &mut glow, position),
            (_, "fountain", _, _) => monuments::fountain(&mut mesh, &mut glow, position),
            (_, "shelter", _, _) => {
                if !park::shelter(&mut mesh, position, tag(tags, "shelter_type"), variant) {
                    continue;
                }
            }
            // Władysław Hasior's "Płomienne ptaki" at the Politechnika (1982)
            (_, _, "memorial", _) if tag(tags, "artist_name").contains("Hasior") => campus::hasior_birds(&mut mesh, &mut glow, position),
            (_, _, "memorial" | "monument", _) if park::is_bust(tags) => park::bust(&mut mesh, &mut glow, position, variant),
            (_, _, "memorial" | "monument", _) => monuments::memorial(&mut mesh, &mut glow, position, variant, tag(tags, "memorial")),
            (_, _, _, "mast" | "tower") => {
                let mut height = tags.get("height").and_then(|value| parse_number(value)).unwrap_or(0.0);
                if tag(tags, "name").to_lowercase().contains("radiowo") {
                    height = height.max(CHELMSKA_TOWER_HEIGHT);
                }
                let tower_type = tag(tags, "tower:type");
                let telecom = matches!(tower_type, "communication" | "") && (height >= MIN_TELECOM_TOWER_HEIGHT || tag(tags, "man_made") == "mast" || tower_type == "communication");
                if !telecom {
                    continue;
                }
                let height = if height > 0.0 { height } else { UNTAGGED_MAST_HEIGHT };
                monuments::lattice_mast(&mut mesh, &mut glow, position, height, height >= MIN_MARKED_MAST_HEIGHT);
            }
            // artworks in the Mielno resort are its own (see mielno.rs)
            _ if tag(tags, "tourism") == "artwork" && !mielno::in_resort(position) => park::artwork(&mut mesh, &mut glow, position, tags, variant),
            _ => continue,
        }
        chunks.on_ground(position).append(&mesh);
        if !glow.indices.is_empty() {
            chunks.glow_on_ground(position).append(&glow);
        }
        count += 1;
    }

    // ---- linear features
    for way in &data.ways {
        let tags = &way.tags;
        let tagged_height = tags.get("height").and_then(|value| parse_number(value));
        match (tag(tags, "barrier"), tag(tags, "man_made")) {
            ("city_wall", _) => linear::wall_line(chunks, &way.points, tagged_height.unwrap_or(linear::CITY_WALL.height), &linear::CITY_WALL, walls),
            ("wall", _) => linear::wall_line(chunks, &way.points, tagged_height.unwrap_or(linear::GARDEN_WALL.height), &linear::GARDEN_WALL, walls),
            ("hedge", _) => linear::wall_line(chunks, &way.points, linear::HEDGE.height, &linear::HEDGE, walls),
            (_, "pier") => linear::pier(chunks, &way.points, tags.get("width").and_then(|value| parse_number(value)).unwrap_or(DEFAULT_PIER_WIDTH)),
            (_, "breakwater" | "groyne") => linear::groyne(chunks, &way.points),
            _ => continue,
        }
        count += 1;
    }

    // ---- lanterns along the lit paths of parks
    let parks = Parks::new(data);
    for way in &data.ways {
        if let Some(path_half_width) = park::lit_path(&way.tags)
            && way.points.len() >= 2
            && parks.contains(way.points[way.points.len() / 2])
        {
            count += park::path_lanterns(chunks, &way.points, path_half_width);
        }
    }

    // ---- fountain basins, swans on park ponds
    for basin in &basins {
        count += park::fountain_area(chunks, basin, the_park, walls);
    }
    for pond in &ponds {
        if parks.contains(pond.outer[0]) || parks.contains(geometry::centroid(&pond.outer)) {
            count += park::pond(chunks, pond);
        }
    }

    // ---- boats on large lakes, umbrellas on beaches
    for area in &data.areas {
        let natural = tag(&area.tags, "natural");
        if natural == "water" {
            let surface = geometry::signed_area(&area.outer).abs();
            if surface > MIN_BOATING_LAKE_AREA {
                count += water::boats(chunks, area, surface);
            }
        } else if natural == "beach" {
            count += water::umbrellas(chunks, area);
            count += mielno::beach(chunks, area);
        }
    }
    count
}
