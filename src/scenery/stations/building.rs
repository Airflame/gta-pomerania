//! The station building put up where a station has none mapped: two storeys of red brick under
//! a flat roof, with the station's name over the platform side and a lit entrance.

use crate::render::{to_3d, Facade, Light, MeshBuilder, MATERIAL_POOL};
use crate::scenery::lettering::sign_band;
use crate::scenery::shapes::{oriented_box, oriented_box_walls};
use crate::world::railway::{Station, StationBuilding, STATION_BUILDING_HALF_LENGTH, STATION_BUILDING_HALF_WIDTH};
use crate::world::Chunks;
use macroquad::math::{Vec2, Vec3};

const WALL_COLOR: [u8; 3] = [150, 78, 62];
const ROOF_COLOR: [u8; 3] = [70, 66, 74];
/// The walls' height and the roof slab over them (its overhang and thickness), m.
const WALL_HEIGHT: f32 = 7.5;
const ROOF_OVERHANG: f32 = 0.4;
const ROOF_THICKNESS: f32 = 0.35;
/// The name: its middle this far under the roof, letters this tall, m.
const NAME_BELOW_ROOF: f32 = 1.3;
const NAME_LETTER_HEIGHT: f32 = 0.9;
const NAME_COLOR: [u8; 3] = [255, 255, 255];
const NAME_BAND: [u8; 3] = [24, 60, 150];
/// The entrance on the platform side: half its width, its height, the lamp over it, m.
const DOOR_HALF_WIDTH: f32 = 1.0;
const DOOR_HEIGHT: f32 = 2.6;
const DOOR_LIGHT: [u8; 3] = [255, 214, 150];
const DOOR_GLOW: [u8; 3] = [120, 90, 50];
/// The light out of the door onto the platform side: aimed down by this much (per unit out), in
/// its hue times this bright, reaching this far (m) in a cone of this half angle (radians).
const DOOR_LIGHT_DIP: f32 = 0.5;
const DOOR_LIGHT_BRIGHTNESS: f32 = 1.5;
const DOOR_LIGHT_RANGE: f32 = 8.0;
const DOOR_LIGHT_CONE: f32 = 1.1;
const DOOR_GLOW_RADIUS: f32 = 2.5;
/// The door's face stands this far off the wall, m.
const DOOR_OFFSET: f32 = 0.05;

/// Builds a station building and adds its walls.
pub(super) fn build(chunks: &mut Chunks, building: &StationBuilding, station: &Station, walls: &mut Vec<(Vec2, Vec2)>) {
    let StationBuilding { centre, axis, towards_platform, .. } = *building;
    oriented_box_walls(walls, centre, axis, STATION_BUILDING_HALF_LENGTH, STATION_BUILDING_HALF_WIDTH);
    if !chunks.keeps(centre) {
        return;
    }
    let (mut mesh, mut glow) = (MeshBuilder::new(), MeshBuilder::new());
    oriented_box(&mut mesh, centre, axis, STATION_BUILDING_HALF_LENGTH, STATION_BUILDING_HALF_WIDTH, 0.0, WALL_HEIGHT, WALL_COLOR, Some(Facade::Tenement));
    oriented_box(
        &mut mesh,
        centre,
        axis,
        STATION_BUILDING_HALF_LENGTH + ROOF_OVERHANG,
        STATION_BUILDING_HALF_WIDTH + ROOF_OVERHANG,
        WALL_HEIGHT,
        WALL_HEIGHT + ROOF_THICKNESS,
        ROOF_COLOR,
        None,
    );
    // the platform side: its corners, in the order that puts the name on the outside
    let face = centre + towards_platform * STATION_BUILDING_HALF_WIDTH;
    let along = if Vec2::new(-towards_platform.y, towards_platform.x).dot(axis) > 0.0 { -axis } else { axis };
    let (start, end) = (face - along * STATION_BUILDING_HALF_LENGTH, face + along * STATION_BUILDING_HALF_LENGTH);
    sign_band(&mut mesh, &mut glow, start, end, WALL_HEIGHT - NAME_BELOW_ROOF, NAME_LETTER_HEIGHT, &station.name.to_uppercase(), NAME_COLOR, NAME_BAND);
    // the lit entrance
    let door = face + towards_platform * DOOR_OFFSET;
    let half_width = along * DOOR_HALF_WIDTH;
    let first = mesh.vertices.len();
    mesh.quad([to_3d(door - half_width, 0.0), to_3d(door + half_width, 0.0), to_3d(door + half_width, DOOR_HEIGHT), to_3d(door - half_width, DOOR_HEIGHT)], DOOR_LIGHT);
    mesh.mark_self_lit(first, DOOR_LIGHT);
    let out = Vec3::new(towards_platform.x, 0.0, towards_platform.y);
    glow.glow_fan(to_3d(door, DOOR_HEIGHT * 0.5) + out * DOOR_OFFSET, Vec3::new(along.x, 0.0, along.y) * DOOR_GLOW_RADIUS, Vec3::Y * DOOR_GLOW_RADIUS, DOOR_GLOW, MATERIAL_POOL);
    let aim = Vec3::new(towards_platform.x, -DOOR_LIGHT_DIP, towards_platform.y);
    glow.light(Light::aimed(to_3d(door, DOOR_HEIGHT) + out * DOOR_OFFSET, aim, DOOR_GLOW, DOOR_LIGHT_BRIGHTNESS, DOOR_LIGHT_RANGE, DOOR_LIGHT_CONE));
    chunks.on_ground(centre).append(&mesh);
    chunks.glow_on_ground(centre).append(&glow);
}
