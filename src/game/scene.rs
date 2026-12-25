//! Drawing the 3D world: the sky and the light of the time of day, the season and the weather,
//! the fog, the ground, the city and the vehicles, the water over them, their lights, and the rain
//! and snow. Inside a location only the location and the people in it are drawn, under the sky.

use super::person::PLAYER_LOOK;
use super::shadows::VEHICLE_REACH;
use super::trains::{CarsAround, INSIDE_NEAR_PLANE};
use super::{CameraMode, Game};
use crate::render::{MeshGroup, Renderer, SurfaceKind};
use crate::scenery::mielno;
use crate::terrain;
use crate::vehicle::Vehicle;
use macroquad::prelude::*;

/// Vertical field of view, degrees.
const FIELD_OF_VIEW: f32 = 62.0;
/// The fog starts at this share of the render distance; from this high above the ground the
/// view reaches further, the fog's start by this many metres per metre of height, its end by
/// this many (up to this distance at least).
const FOG_START_SHARE: f32 = 0.2;
const HIGH_VIEW_HEIGHT: f32 = 20.0;
const FOG_START_PER_HEIGHT: f32 = 1.5;
const FOG_END_PER_HEIGHT: f32 = 5.0;
pub const HIGH_VIEW_DISTANCE: f32 = 6000.0;
/// The near clip plane: half the free space below the camera (looking this far round it for the
/// highest ground and building, with this much to spare), up to this far, and never nearer
/// than this.
const NEAR_PLANE_SHARE: f32 = 0.5;
const FREE_SPACE_RADIUS: f32 = 600.0;
const FREE_SPACE_MARGIN: f32 = 4.0;
const MAX_FREE_SPACE: f32 = 600.0;
const MIN_NEAR_PLANE: f32 = 0.8;
/// The far plane: past the fog's end by this share (plus the camera's height), and at least this far.
const FAR_PLANE_SHARE: f32 = 1.3;
const MIN_FAR_PLANE: f32 = 3000.0;
/// The player's vehicle reaches this far around its middle (its length, or a plane's wingspan,
/// whichever is more, plus a margin), measured from this high above its wheels.
const WINGSPAN: f32 = 10.4;
const VEHICLE_REACH_MARGIN: f32 = 1.0;
const VEHICLE_MIDDLE_HEIGHT: f32 = 1.5;
/// The depth range of the player's vehicle drawn over the scene: from this near (the hood camera
/// relies on it, see `VehicleKind::hood_eye`) to past twice the scene's near plane by this much.
pub const OVERLAY_NEAR_PLANE: f32 = 0.2;
const OVERLAY_FAR_MARGIN: f32 = 100.0;
/// The depth range is split in two where the split is this many times the near plane at least,
/// and this share of the fog's end at most.
const MIN_SPLIT_SHARE: f32 = 8.0;
const MAX_SPLIT_SHARE: f32 = 0.7;
/// The opaque part of the far range starts this share before the split.
const SPLIT_OVERLAP: f32 = 0.97;
/// The rain and snow fall with the time of day wrapped round at this many seconds (keeping it
/// precise as an f32).
const PRECIPITATION_TIME_WRAP: f64 = 1000.0;

/// Additive light has faded out this far from the camera (see `shown` in `scene.frag`), m; the
/// vehicles' lights are drawn a little further, as they reach out from them.
const GLOW_SIGHT: f32 = 450.0;

impl Game {
    /// Draws the scene from `eye` looking at `target`.
    pub(super) fn draw_world(&mut self, eye: Vec3, target: Vec3, up: Vec3) {
        let player = self.player_index().filter(|_| self.on_foot.is_none());
        let hood_vehicle = self.hood_vehicle();
        // the train cars the camera is inside of
        let around = self.cars_around_camera();
        let indoors = self.location().is_some();
        let renderer = &mut self.renderer;
        renderer.set_time_of_day(self.time_of_day, self.calendar.declination());
        // the colours of the season, then the weather's sky, light and ground
        self.calendar.apply(&mut renderer.environment);
        self.weather.apply(&mut renderer.environment);
        (renderer.clouds, renderer.lightning) = self.weather.sky();
        // Mielno has a mood of its own: golden, saturated, warmer sunsets
        mielno::mood(&mut renderer.environment, mielno::zone(Vec2::new(eye.x, eye.z)));
        let horizon = renderer.environment.sky_horizon;
        renderer.fog_color = [horizon[0], horizon[1], horizon[2]];
        // the render distance from the settings at street level, much further from up high;
        // fog, rain and snow close it in
        let eye_point = Vec2::new(eye.x, eye.z);
        renderer.ground_under_camera = terrain::height(eye_point);
        let height = (eye.y - renderer.ground_under_camera - HIGH_VIEW_HEIGHT).max(0.0);
        let distance = self.settings.render_distance;
        let visibility = self.weather.visibility();
        renderer.fog_start = (distance * FOG_START_SHARE + height * FOG_START_PER_HEIGHT) * visibility;
        renderer.fog_end = (distance + height * FOG_END_PER_HEIGHT).min(distance.max(HIGH_VIEW_DISTANCE)) * visibility;
        renderer.light_distance = self.settings.light_distance.unwrap_or(f32::INFINITY);
        // the regions in sight (a screenshot waits for all of them)
        let fog_end = renderer.fog_end;
        self.world.stream(&self.renderer, eye_point, fog_end, self.complete_world);
        let renderer = &mut self.renderer;

        // Near clip plane as far out as the free space below the camera allows. The ground is
        // made of layers a few centimetres apart, which a near plane at 0.8 m can only keep
        // apart for a few hundred metres (they flicker beyond); from up high that is all of it.
        // 0.5 keeps everything in the view frustum that is at least 2 x near away behind it.
        let free = if indoors { 0.0 } else { eye.y - terrain::highest_near(eye_point, FREE_SPACE_RADIUS) - self.world.skyline.tallest_near(eye_point, FREE_SPACE_RADIUS) - FREE_SPACE_MARGIN };
        let mut near = (NEAR_PLANE_SHARE * free.min(MAX_FREE_SPACE)).max(MIN_NEAR_PLANE);
        // The player's vehicle may be closer than that: then it gets a pass of its own.
        let mut overlay = None;
        if hood_vehicle.is_some() {
            overlay = hood_vehicle;
            near = MIN_NEAR_PLANE;
        } else if around.is_some() {
            near = MIN_NEAR_PLANE;
        } else if let Some(index) = player.filter(|_| near > MIN_NEAR_PLANE) {
            let vehicle = &self.vehicles[index];
            let distance = eye.distance(Vec3::new(vehicle.position.x, vehicle.y + VEHICLE_MIDDLE_HEIGHT, vehicle.position.y));
            let reach = vehicle.kind.spec().length.max(WINGSPAN) * 0.5 + VEHICLE_REACH_MARGIN;
            if distance + reach < near {
                overlay = Some(index);
            } else {
                near = near.min(distance - reach).max(MIN_NEAR_PLANE);
            }
        }
        let far = (renderer.fog_end * FAR_PLANE_SHARE + eye.y).max(MIN_FAR_PLANE);
        clear_background(Color::new(renderer.fog_color[0], renderer.fog_color[1], renderer.fog_color[2], 1.0));
        let aspect = screen_width() / screen_height().max(1.0);
        let field_of_view = FIELD_OF_VIEW.to_radians();
        let time = get_time();
        renderer.time = time as f32;
        // rain and snow falling around the camera (not indoors)
        let precipitation = if indoors { Vec::new() } else { self.weather.precipitation(eye, self.camera_velocity, &renderer.environment, (time % PRECIPITATION_TIME_WRAP) as f32) };

        // Depth in two parts, the far one drawn first and the near one over it on a cleared depth
        // buffer. One range from a near plane at 0.8 m leaves 24 bits of depth a step of
        // d² / (near * 2^24): 0.1 mm at 30 m, but 7 cm at 1 km, so layers of the ground a centimetre
        // apart flicker beyond a few hundred metres. Split where both parts are as fine at their
        // far end as each other (the near one at the split, the far one at the fog's end): with
        // 1100 m of fog that is ~100 m, and both steps under a millimetre.
        let fog_end = renderer.fog_end;
        let split = (near * fog_end * fog_end).cbrt();
        let ranges: &[(f32, f32)] = if split > near * MIN_SPLIT_SHARE && split < fog_end * MAX_SPLIT_SHARE { &[(split, far), (near, split)] } else { &[(near, far)] };
        // the shadow maps, and the lights near the camera (picked by what is in view)
        self.renderer.set_camera(eye, target, up, field_of_view, aspect, near, far);
        let mut changed = self.world.streaming.take_changes();
        changed.extend(self.world.locations.take_changes());
        self.draw_sun_shadows(eye, target, field_of_view, aspect, &changed);
        self.draw_light_shadows(&changed);
        for (index, &(range_near, range_far)) in ranges.iter().enumerate() {
            let last = index + 1 == ranges.len();
            // opaque geometry of the far part from a little before the split, so that no crack
            // opens between the parts; the additive lights exactly from it (else counted twice)
            let overlap = if last { 1.0 } else { SPLIT_OVERLAP };
            self.renderer.set_camera(eye, target, up, field_of_view, aspect, range_near * overlap, range_far);
            if index == 0 {
                self.renderer.begin();
            } else {
                self.renderer.begin_overlay();
            }
            self.draw_opaque(overlay, around.as_ref());
            if !indoors {
                self.draw_water();
            }
            if overlap != 1.0 {
                self.renderer.set_camera(eye, target, up, field_of_view, aspect, range_near, range_far);
            }
            self.renderer.begin_glow();
            // (from the bonnet, the headlight beams belong in the scene, whose walls hide them)
            self.draw_glow(overlay.filter(|_| hood_vehicle.is_none()), around.as_ref());
            // (the rain is all near: in the near part, over the lights)
            if last {
                for particles in &precipitation {
                    self.renderer.draw_precipitation(particles);
                }
            }
            self.renderer.end();
        }

        // the player's vehicle, nearer than the scene's near plane: over the finished scene
        // (nothing of the scene lies between it and the camera) with a depth range of its own
        if let Some(index) = overlay {
            self.renderer.set_camera(eye, target, up, field_of_view, aspect, OVERLAY_NEAR_PLANE, near * 2.0 + OVERLAY_FAR_MARGIN);
            let renderer = &self.renderer;
            let vehicle = &self.vehicles[index];
            renderer.begin_overlay();
            renderer.set_surface(SurfaceKind::Vehicle);
            self.draw_vehicle(vehicle);
            renderer.set_surface(SurfaceKind::World);
            if hood_vehicle.is_none() {
                renderer.begin_glow();
                self.draw_vehicle_glow(vehicle);
            }
            renderer.end();
        }
        // so are the train cars round the camera: what lies outside shows through their windows
        if let Some(around) = &around {
            self.renderer.set_camera(eye, target, up, field_of_view, aspect, INSIDE_NEAR_PLANE, near * 2.0 + OVERLAY_FAR_MARGIN);
            let renderer = &self.renderer;
            renderer.begin_overlay();
            renderer.set_surface(SurfaceKind::Vehicle);
            self.trains.draw_cars_around(renderer, around);
            renderer.set_surface(SurfaceKind::World);
            renderer.end();
        }
    }

    /// The opaque scene (all but vehicle `overlay` and the train cars `around` the camera), for the renderer's camera: the world, or
    /// the location the player is in.
    fn draw_opaque(&self, overlay: Option<usize>, around: Option<&CarsAround>) {
        let renderer = &self.renderer;
        let camera = Vec2::new(renderer.camera_position.x, renderer.camera_position.z);
        let location = self.location();
        if let Some(location) = location {
            draw_visible(renderer, [location.opaque()]);
        } else {
            // (the ground last: the roads and the fields draped over it hide most of it)
            for mesh in renderer.visible_nearest_first(self.world.streaming.opaque()).into_iter().chain(renderer.visible_nearest_first(self.world.streaming.ground())) {
                renderer.draw(mesh, Mat4::IDENTITY, [1.0; 3]);
            }
        }
        // vehicles, their shadows and the player stay clean of snow
        renderer.set_surface(SurfaceKind::Vehicle);
        if location.is_none() {
            for (index, vehicle) in self.vehicles.iter().enumerate() {
                if vehicle.position.distance(camera) > renderer.fog_end {
                    continue;
                }
                self.aircraft.draw_shadow(renderer, &self.world, vehicle);
                if overlay != Some(index) && vehicle_in_view(renderer, vehicle) {
                    self.draw_vehicle(vehicle);
                }
            }
            self.draw_pedestrians();
            self.trains.draw_opaque(renderer, &self.world, camera, renderer.fog_end, around);
            self.draw_passenger();
        }
        self.draw_assistant();
        // (not when looking through the player's eyes)
        if let Some(person) = self.on_foot.as_ref().filter(|_| self.camera.mode != CameraMode::Hood) {
            self.person_model.draw(renderer, &person.pose(self.camera.pitch), &PLAYER_LOOK);
        }
        renderer.set_surface(SurfaceKind::World);
    }

    /// The player aboard a train, seen from outside through its windows.
    pub(super) fn draw_passenger(&self) {
        if let Some(pose) = self.passenger_pose() {
            self.person_model.draw(&self.renderer, &pose, &PLAYER_LOOK);
        }
    }

    /// Lakes, rivers and the sea, blended over their beds and what is in them. Leaves the water
    /// pipeline applied.
    fn draw_water(&self) {
        let renderer = &self.renderer;
        renderer.begin_water();
        renderer.draw_sea(&self.waves, self.world.sea.as_ref());
        for water in renderer.visible(self.world.streaming.water()) {
            renderer.draw_lakes(water, &self.waves);
        }
    }

    /// Additive lights: lamp pools and halos, the lights of the malls (hidden behind their walls),
    /// headlights, underglow (all but vehicle `overlay` and the train cars `around` the camera); inside a location, its own.
    fn draw_glow(&self, overlay: Option<usize>, around: Option<&CarsAround>) {
        let renderer = &self.renderer;
        let camera = Vec2::new(renderer.camera_position.x, renderer.camera_position.z);
        if let Some(location) = self.location() {
            draw_visible(renderer, [location.glow()]);
            renderer.begin_occluded_glow();
            draw_visible(renderer, [location.occluded_glow()]);
            self.draw_swirl();
            renderer.end_occluded_glow();
            return;
        }
        draw_visible(renderer, self.world.streaming.glow());
        renderer.begin_occluded_glow();
        draw_visible(renderer, self.world.streaming.occluded_glow());
        renderer.end_occluded_glow();
        self.trains.draw_glow(renderer, &self.world, camera, renderer.fog_end, around);
        for (index, vehicle) in self.vehicles.iter().enumerate() {
            if vehicle.position.distance(camera) > renderer.fog_end.min(GLOW_SIGHT) {
                continue;
            }
            // (a beam reaches down into the scene, so it is drawn with it even from the overlay)
            self.aircraft.draw_beam(renderer, &self.world, vehicle);
            if overlay != Some(index) {
                self.draw_vehicle_glow(vehicle);
            }
        }
    }

    /// Lights of a vehicle, in the additive pass: lamps, underglow, a jet's afterburner.
    fn draw_vehicle_glow(&self, vehicle: &Vehicle) {
        let renderer = &self.renderer;
        renderer.draw(&self.glow_models[vehicle.kind.index()], vehicle.body_transform(), vehicle.glow);
        self.aircraft.draw_lights(renderer, vehicle);
    }

    /// Body (and propeller) of a vehicle, in the opaque pass.
    pub(super) fn draw_vehicle(&self, vehicle: &Vehicle) {
        let renderer = &self.renderer;
        renderer.draw(&self.models[vehicle.kind.index()], vehicle.body_transform(), vehicle.color);
        self.aircraft.draw_parts(renderer, vehicle);
    }
}

/// Is the vehicle in view of the renderer's camera (or of the shadow map being drawn)?
pub(super) fn vehicle_in_view(renderer: &Renderer, vehicle: &Vehicle) -> bool {
    let low = Vec3::new(vehicle.position.x - VEHICLE_REACH, vehicle.y - VEHICLE_REACH, vehicle.position.y - VEHICLE_REACH);
    let high = Vec3::new(vehicle.position.x + VEHICLE_REACH, vehicle.y + VEHICLE_REACH, vehicle.position.y + VEHICLE_REACH);
    renderer.is_visible(low, high)
}

/// Draws the meshes in view of the renderer's camera (or of the shadow map being drawn).
pub(super) fn draw_visible<'a>(renderer: &Renderer, groups: impl IntoIterator<Item = &'a MeshGroup>) {
    for mesh in renderer.visible(groups) {
        renderer.draw(mesh, Mat4::IDENTITY, [1.0; 3]);
    }
}
