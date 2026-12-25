//! Drawing the trains near the player (bodies and lamps with the scene, window light and halos in
//! the additive pass) and the level crossings' barriers and flashing lights; and the light the
//! head lamps and the crossings' lights throw on the scene near the camera.

use super::{CarsAround, TrainSystem};
use crate::render::{CITY_LIGHTS, GpuMesh, Light, MeshBuilder, Mover, Renderer, ANY_DISTANCE, LAMP_FALLOFF, MATERIAL_ADDITIVE};
use crate::scenery::stations::{crossing_posts, CrossingPost, ARM_PIVOT_HEIGHT, LIGHT_HEIGHT, LIGHT_SPREAD};
use crate::terrain;
use crate::vehicle::train::{CarPose, Lamps};
use crate::world::World;
use macroquad::prelude::*;

/// The barrier's arm: this thick (half), in stripes of red and white.
const ARM_HALF_THICKNESS: f32 = 0.05;
const ARM_STRIPES: usize = 7;
const ARM_RED: [u8; 3] = [220, 30, 40];
const ARM_WHITE: [u8; 3] = [240, 240, 244];
/// A warning light: half its size, its colour and its halo's radius and colour.
const LAMP_HALF_SIZE: f32 = 0.09;
const LAMP_RED: [u8; 3] = [255, 30, 30];
const LAMP_HALO_RADIUS: f32 = 1.2;
const LAMP_HALO: [u8; 3] = [150, 10, 10];
/// The lights stand this far in front of the post, m; they take turns this often, 1/s.
const LAMP_FORWARD: f32 = 0.22;
const FLASH_RATE: f64 = 1.0;
/// The arm stands this far in front of the post and pivots this far from its middle, m.
const ARM_FORWARD: f32 = 0.35;
/// The light a crossing's lit lamp throws: from this far in front of it (m), aimed this far down
/// (radians), its colour times this bright, reaching this far (m) in a cone of this half angle
/// (radians).
const LAMP_LIGHT_AHEAD: f32 = 0.15;
const LAMP_LIGHT_DIP: f32 = 0.35;
const LAMP_LIGHT_BRIGHTNESS: f32 = 6.0;
const LAMP_LIGHT_RANGE: f32 = 14.0;
const LAMP_LIGHT_CONE: f32 = 0.9;
/// The head lamps' light on the track ahead: from this far ahead of the cab and this high (m),
/// aimed this far down (radians), this colour times this bright, reaching this far (m) in a cone
/// of this half angle (radians).
const HEAD_LIGHT_AHEAD: f32 = 0.3;
const HEAD_LIGHT_HEIGHT: f32 = 1.9;
const HEAD_LIGHT_DIP: f32 = 0.06;
const HEAD_LIGHT_COLOR: [f32; 3] = [1.0, 0.97, 0.88];
const HEAD_LIGHT_BRIGHTNESS: f32 = 14.0;
const HEAD_LIGHT_RANGE: f32 = 50.0;
const HEAD_LIGHT_CONE: f32 = 0.42;
/// The light from a car's lit windows, on either side: from this share of the car's height, this
/// far out from its side (m), aimed out and this much down per metre out, this colour times this
/// bright, reaching this many times the car's length (at least this far, m) in a cone of this
/// half angle (radians).
const WINDOW_LIGHT_HEIGHT_SHARE: f32 = 0.6;
const WINDOW_LIGHT_OUT: f32 = 0.4;
const WINDOW_LIGHT_DIP: f32 = 0.6;
const WINDOW_LIGHT_COLOR: [u8; 3] = [255, 220, 150];
const WINDOW_LIGHT_BRIGHTNESS: f32 = 1.2;
const WINDOW_LIGHT_LENGTHS: f32 = 0.5;
const WINDOW_LIGHT_MIN_RANGE: f32 = 8.0;
const WINDOW_LIGHT_CONE: f32 = 1.3;

/// The inside of a car shows within this distance of the camera, m; by day its lamplit colours
/// are this bright seen from outside.
const INTERIOR_SIGHT: f32 = 130.0;
const DAY_INTERIOR: f32 = 0.6;
/// The door leaves slide this far, m.
const LEAF_TRAVEL: f32 = 0.66;
/// A car reaches this far beyond its length, when judging whether it is in view, m.
const CAR_MARGIN: f32 = 2.0;

/// Is the car near enough to the camera to see into it?
fn seen_into(renderer: &Renderer, pose: &CarPose) -> bool {
    pose.position.distance(Vec2::new(renderer.camera_position.x, renderer.camera_position.z)) < INTERIOR_SIGHT
}

/// The moving parts of a level crossing, in unit sizes: the arm (1 m long along +x from its
/// pivot), a warning light and its halo (at the origin, facing +x).
pub struct CrossingParts {
    arm: GpuMesh,
    lamp: GpuMesh,
    halo: GpuMesh,
}

impl CrossingParts {
    pub fn new(renderer: &Renderer) -> CrossingParts {
        let mut arm = MeshBuilder::new();
        for stripe in 0..ARM_STRIPES {
            let (from, to) = (stripe as f32 / ARM_STRIPES as f32, (stripe + 1) as f32 / ARM_STRIPES as f32);
            let color = if stripe % 2 == 0 { ARM_RED } else { ARM_WHITE };
            arm.cuboid(Vec3::new(from, -ARM_HALF_THICKNESS, -ARM_HALF_THICKNESS), Vec3::new(to, ARM_HALF_THICKNESS, ARM_HALF_THICKNESS), color, false);
        }
        let mut lamp = MeshBuilder::new();
        lamp.glow_box(Vec3::splat(-LAMP_HALF_SIZE), Vec3::splat(LAMP_HALF_SIZE), LAMP_RED);
        let mut halo = MeshBuilder::new();
        halo.glow_fan(Vec3::X * LAMP_HALF_SIZE, Vec3::Z * LAMP_HALO_RADIUS, Vec3::Y * LAMP_HALO_RADIUS, LAMP_HALO, MATERIAL_ADDITIVE);
        CrossingParts { arm: renderer.upload(&arm).unwrap(), lamp: renderer.upload(&lamp).unwrap(), halo: renderer.upload(&halo).unwrap() }
    }
}

/// The rotation turning +x to `direction` (in plan) and +z to its right.
fn facing(direction: Vec2) -> Quat {
    Quat::from_rotation_y(-direction.y.atan2(direction.x))
}

impl TrainSystem {
    /// The trains' cars and lamps (all but those `around` the camera), and the crossings' barriers
    /// and lit lights, in the opaque pass (within `range` of `camera`).
    pub fn draw_opaque(&self, renderer: &Renderer, world: &World, camera: Vec2, range: f32, around: Option<&CarsAround>) {
        // by day the inside looks dim from outside
        let city_lights = renderer.environment.light_levels[CITY_LIGHTS];
        let dimmed = [DAY_INTERIOR + (1.0 - DAY_INTERIOR) * city_lights; 3];
        for (index, car, pose) in self.cars_in_view(renderer, camera, range, around) {
            // (from inside a train, its other cars are as bright as the one the camera is in)
            let same_train = around.is_some_and(|around| around.train == index);
            self.draw_car(renderer, index, car, pose, if same_train { [1.0; 3] } else { dimmed });
            for (lamps, transform) in self.lamps_of(index, car, pose) {
                renderer.draw(&lamps.lamps, transform, [1.0; 3]);
            }
        }
        self.draw_crossings(renderer, world, camera, range, false);
    }

    /// The cars `around` the camera, inside and out.
    pub fn draw_cars_around(&self, renderer: &Renderer, around: &CarsAround) {
        let Some(poses) = self.poses_of(around.train) else { return };
        for &car in &around.cars {
            self.draw_car(renderer, around.train, car, &poses[car], [1.0; 3]);
        }
    }

    /// A car: with its inside and its doors near the camera, with its openings closed by dark
    /// panes from afar. Its inside is as bright as `interior`.
    fn draw_car(&self, renderer: &Renderer, index: usize, car: usize, pose: &CarPose, interior: [f32; 3]) {
        let model = &self.models.cars[pose.kind.index()];
        let transform = pose.transform();
        renderer.draw(&model.body, transform, [1.0; 3]);
        if !seen_into(renderer, pose) {
            if let Some(panes) = &model.panes {
                renderer.draw(panes, transform, [1.0; 3]);
            }
            return;
        }
        if let Some(mesh) = &model.interior {
            renderer.draw(mesh, transform, interior);
        }
        for (leaves, open) in model.leaves.iter().zip(self.trains.trains[index].door_openness(car)) {
            // the back leaves slide back, the front ones forward
            for (leaf, way) in leaves.iter().zip([-1.0, 1.0]) {
                if let Some(leaf) = leaf {
                    renderer.draw(leaf, transform * Mat4::from_translation(Vec3::X * (way * open * LEAF_TRAVEL)), interior);
                }
            }
        }
    }

    /// The trains' window light, reflections and lamp halos (of all cars but those `around` the
    /// camera), and the crossings' light, in the additive pass.
    pub fn draw_glow(&self, renderer: &Renderer, world: &World, camera: Vec2, range: f32, around: Option<&CarsAround>) {
        renderer.begin_occluded_glow();
        for (_, _, pose) in self.cars_in_view(renderer, camera, range, around) {
            let model = &self.models.cars[pose.kind.index()];
            let mesh = if seen_into(renderer, pose) { &model.glass } else { &model.window_light };
            if let Some(mesh) = mesh {
                renderer.draw(mesh, pose.transform(), [1.0; 3]);
            }
        }
        renderer.end_occluded_glow();
        for (index, car, pose) in self.cars_in_view(renderer, camera, range, around) {
            for (lamps, transform) in self.lamps_of(index, car, pose) {
                renderer.draw(&lamps.halos, transform, [1.0; 3]);
            }
        }
        self.draw_crossings(renderer, world, camera, range, true);
    }

    /// The cars within `range` of `camera` in the view being drawn, but those `around` the camera:
    /// each with its train and its number in it.
    fn cars_in_view<'a>(&'a self, renderer: &'a Renderer, camera: Vec2, range: f32, around: Option<&'a CarsAround>) -> impl Iterator<Item = (usize, usize, &'a CarPose)> {
        let cars = self.poses.iter().flat_map(|(index, poses)| poses.iter().enumerate().map(move |(car, pose)| (*index, car, pose)));
        cars.filter(move |(index, car, pose)| {
            let reach = Vec3::splat(pose.kind.spec().length * 0.5 + CAR_MARGIN);
            let middle = Vec3::new(pose.position.x, pose.y, pose.position.y);
            let drawn_around = around.is_some_and(|around| around.train == *index && around.cars.contains(car));
            !drawn_around && pose.position.distance(camera) <= range && renderer.is_visible(middle - reach, middle + reach)
        })
    }

    /// The lamps at the ends of train `index` that are on its car `car`, and where they are.
    fn lamps_of(&self, index: usize, car: usize, pose: &CarPose) -> impl Iterator<Item = (&Lamps, Mat4)> {
        let kind = pose.kind.index();
        let last = self.trains.trains[index].cars.len() - 1;
        let head = self.models.head_lamps[kind].as_ref().filter(|_| car == 0).map(|lamps| (lamps, pose.end_transform(true)));
        let tail = self.models.tail_lamps[kind].as_ref().filter(|_| car == last).map(|lamps| (lamps, pose.end_transform(false)));
        head.into_iter().chain(tail)
    }

    /// What of the trains and the crossings moves within `range` of `camera` (the cars, and the
    /// barriers on their way up or down), added to `movers`.
    pub fn movers(&self, world: &World, camera: Vec2, range: f32, movers: &mut Vec<Mover>) {
        for (_, poses) in &self.poses {
            for pose in poses.iter().filter(|pose| pose.position.distance(camera) < range) {
                let spec = pose.kind.spec();
                let centre = Vec3::new(pose.position.x, pose.y + spec.height * 0.5, pose.position.y);
                movers.push(Mover { centre, radius: Vec2::new(spec.length, spec.height).length() * 0.5 });
            }
        }
        for (index, crossing) in world.railway.scenery.crossings.iter().enumerate() {
            let down = self.barriers[index];
            if down <= 0.0 || down >= 1.0 || crossing.position.distance(camera) > range {
                continue;
            }
            for post in crossing_posts(crossing) {
                let centre = Vec3::new(post.foot.x, terrain::height(post.foot) + ARM_PIVOT_HEIGHT, post.foot.y);
                movers.push(Mover { centre, radius: post.arm_length + ARM_FORWARD });
            }
        }
    }

    /// The light of the trains' head lamps and lit windows and of the crossings' lit lamps within
    /// `range` of `camera`, added to `lights`, the city's lights being on by `city_lights` (0..1).
    pub fn lights(&self, world: &World, camera: Vec2, range: f32, city_lights: f32, lights: &mut Vec<Light>) {
        if city_lights <= 0.0 {
            return;
        }
        for (_, poses) in &self.poses {
            let Some(pose) = poses.first().filter(|pose| pose.position.distance(camera) <= range && self.models.head_lamps[pose.kind.index()].is_some()) else { continue };
            let transform = pose.end_transform(true);
            let front = pose.kind.spec().length * 0.5 + HEAD_LIGHT_AHEAD;
            lights.push(Light {
                position: transform.transform_point3(Vec3::new(front, HEAD_LIGHT_HEIGHT, 0.0)),
                color: HEAD_LIGHT_COLOR.map(|channel| channel * HEAD_LIGHT_BRIGHTNESS * city_lights),
                range: HEAD_LIGHT_RANGE,
                direction: transform.transform_vector3(Vec3::new(HEAD_LIGHT_DIP.cos(), -HEAD_LIGHT_DIP.sin(), 0.0)),
                cone: HEAD_LIGHT_CONE,
                falloff: LAMP_FALLOFF,
                owner: None,
                indoor: false,
                reach: ANY_DISTANCE,
            });
        }
        for (_, poses) in &self.poses {
            for pose in poses.iter().filter(|pose| pose.position.distance(camera) <= range && self.models.cars[pose.kind.index()].window_light.is_some()) {
                let spec = pose.kind.spec();
                let transform = pose.transform();
                let range = (spec.length * WINDOW_LIGHT_LENGTHS).max(WINDOW_LIGHT_MIN_RANGE);
                for side in [-1.0f32, 1.0] {
                    let position = transform.transform_point3(Vec3::new(0.0, spec.height * WINDOW_LIGHT_HEIGHT_SHARE, side * (spec.width * 0.5 + WINDOW_LIGHT_OUT)));
                    let direction = transform.transform_vector3(Vec3::new(0.0, -WINDOW_LIGHT_DIP, side));
                    let lit = Light::aimed(position, direction, WINDOW_LIGHT_COLOR, WINDOW_LIGHT_BRIGHTNESS * city_lights, range, WINDOW_LIGHT_CONE);
                    lights.push(lit.nearby());
                }
            }
        }
        let flash_left = flashes_left();
        for (index, crossing) in world.railway.scenery.crossings.iter().enumerate() {
            if crossing.position.distance(camera) > range || !self.flashing(index) {
                continue;
            }
            for post in crossing_posts(crossing) {
                let lamp = lit_lamp(&post, flash_left) + post.facing * LAMP_LIGHT_AHEAD;
                let direction = Vec3::new(post.facing.x * LAMP_LIGHT_DIP.cos(), -LAMP_LIGHT_DIP.sin(), post.facing.y * LAMP_LIGHT_DIP.cos());
                let color = LAMP_RED.map(|channel| channel as f32 / u8::MAX as f32 * LAMP_LIGHT_BRIGHTNESS * city_lights);
                let position = Vec3::new(lamp.x, terrain::height(post.foot) + LIGHT_HEIGHT, lamp.y);
                lights.push(Light { position, color, range: LAMP_LIGHT_RANGE, direction, cone: LAMP_LIGHT_CONE, falloff: LAMP_FALLOFF, owner: None, indoor: false, reach: ANY_DISTANCE });
            }
        }
    }

    /// The barriers (opaque pass) and the flashing lights (both passes) of the crossings in
    /// range.
    fn draw_crossings(&self, renderer: &Renderer, world: &World, camera: Vec2, range: f32, glow: bool) {
        let flash_left = flashes_left();
        for (index, crossing) in world.railway.scenery.crossings.iter().enumerate() {
            if crossing.position.distance(camera) > range {
                continue;
            }
            let flashing = self.flashing(index);
            if glow && !flashing {
                continue;
            }
            for post in crossing_posts(crossing) {
                let ground = terrain::height(post.foot);
                if flashing {
                    let lamp = lit_lamp(&post, flash_left);
                    let transform = Mat4::from_rotation_translation(facing(post.facing), Vec3::new(lamp.x, ground + LIGHT_HEIGHT, lamp.y));
                    renderer.draw(if glow { &self.crossing_parts.halo } else { &self.crossing_parts.lamp }, transform, [1.0; 3]);
                }
                if glow {
                    continue;
                }
                // the arm: raised straight up, lowered across the road
                let down = self.barriers[index];
                let raise = (1.0 - down) * std::f32::consts::FRAC_PI_2;
                let pivot = post.foot + post.facing * ARM_FORWARD;
                let rotation = facing(post.arm_direction) * Quat::from_rotation_z(raise);
                let transform = Mat4::from_scale_rotation_translation(Vec3::new(post.arm_length, 1.0, 1.0), rotation, Vec3::new(pivot.x, ground + ARM_PIVOT_HEIGHT, pivot.y));
                renderer.draw(&self.crossing_parts.arm, transform, [1.0; 3]);
            }
        }
    }
}

/// Whether the crossings' left lamps are lit now (else the right ones: they take turns).
fn flashes_left() -> bool {
    (get_time() * FLASH_RATE).fract() < 0.5
}

/// Where the lit lamp of a crossing's `post` is (in plan), with the left lamps lit if
/// `flash_left`.
fn lit_lamp(post: &CrossingPost, flash_left: bool) -> Vec2 {
    let across = Vec2::new(-post.facing.y, post.facing.x);
    let side = if flash_left { -LIGHT_SPREAD } else { LIGHT_SPREAD };
    post.foot + post.facing * LAMP_FORWARD + across * side
}
