//! The game: the player (on foot or in a vehicle), the traffic, the camera, the time of day and
//! the weather, the radio, and drawing it all.
//!
//! - `controls`: the keys and the mouse, the clock, the settings and tuning the radio
//! - `on_foot`: the player on foot (walking, wading, swimming), getting in and out of vehicles
//! - `doors`: going in and out of the locations (the malls and the stores) through their doors
//! - `zabka`: the Żabka stores: the assistant, and the portal with the map of the stores
//! - `person`: how a person looks and moves, and their jointed model
//! - `pointer`: catching the mouse pointer for looking around
//! - `vehicles`: the physics of the player's and the parked vehicles, collisions between them,
//!   the tractor beam, spawning
//! - `traffic`: AI traffic around the player
//! - `pedestrians`: the people walking around the player
//! - `spawn_area`: where on the roads and walkways traffic and pedestrians appear
//! - `trains`: the trains and the level crossings; boarding, riding and driving a train
//! - `starting_place`: where the game starts
//! - `camera`: the chase, far, hood and top cameras (kept above the ground and the waves)
//! - `scene`: drawing the 3D world
//! - `lights`: the lamps and the vehicles' lights near the camera
//! - `shadows`: drawing the shadow maps
//! - `overlay`: drawing the HUD, the full-screen map and the help

mod camera;
mod controls;
mod doors;
mod lights;
mod on_foot;
mod overlay;
mod pedestrians;
mod person;
mod pointer;
mod scene;
mod shadows;
mod spawn_area;
mod starting_place;
mod traffic;
mod trains;
mod vehicles;
mod zabka;

#[cfg(test)]
pub use scene::OVERLAY_NEAR_PLANE;

pub use camera::CameraMode;
pub use scene::HIGH_VIEW_DISTANCE;

use crate::cli::{Args, StartMenu};
use crate::environment::daynight;
use crate::environment::season::{Calendar, Season};
use crate::environment::weather::{Weather, WeatherKind};
use crate::osm;
use crate::radio::Radio;
use crate::render::{GpuMesh, Renderer};
use crate::settings::Settings;
use crate::terrain;
use crate::ui::hud::Hud;
use crate::ui::menu::{self, Fleet, Menu};
use crate::vehicle::aircraft;
use crate::vehicle::car::{GLOW_COLORS, PAINT};
use crate::vehicle::{self, forward, Vehicle, VehicleKind};
use crate::water::Waves;
use crate::world::locations::{Door, LoadedLocation};
use crate::world::{Interior, Surroundings, World};
use camera::Camera;
use macroquad::prelude::*;
use on_foot::OnFoot;
use pedestrians::Pedestrians;
use person::PersonModel;
use pointer::Pointer;
use traffic::Traffic;
use trains::{Passenger, TrainSystem};

/// Things further apart in height than this are on different levels (a bridge and the road
/// under it), m.
const SAME_LEVEL: f32 = 2.5;
/// Inside a building the storey and the ceiling over the player are looked up this far above
/// their feet, m.
const INDOOR_PROBE: f32 = 1.0;
/// How long a message stays on the screen, s.
const MESSAGE_TIME: f32 = 3.0;
/// The longest time step: slower frames slow the game down rather than make the physics jump, s.
const MAX_TIME_STEP: f32 = 1.0 / 20.0;
/// The frame rate shown is smoothed: each frame it keeps this share of the last value and takes
/// this share of the new one. It starts at this.
const FPS_KEPT: f32 = 0.95;
const FPS_TAKEN: f32 = 0.05;
const INITIAL_FPS: f32 = 60.0;
/// The camera's speed (which the rain streaks past) is smoothed, taking this share of the new
/// value each frame, and capped, m/s.
const CAMERA_VELOCITY_SMOOTHING: f32 = 0.3;
const MAX_CAMERA_SPEED: f32 = 120.0;
/// The player's first car: hot pink with a cyan underglow.
const PLAYER_PAINT: [f32; 3] = PAINT[0];
const PLAYER_GLOW: [f32; 3] = GLOW_COLORS[1];
/// An aircraft started in the air flies at this share above its stall speed, at this throttle.
const AIRBORNE_START_SPEED: f32 = 1.5;
const AIRBORNE_START_THROTTLE: f32 = 0.6;

/// The location the player is in, and the door they came in by (which places it on the map).
#[derive(Clone, Copy, Debug)]
struct Inside {
    location: usize,
    door: usize,
}

/// Inputs from the command line held all the time, for demos and screenshots.
struct DemoInput {
    throttle: f32,
    steering: f32,
    /// a saucer's tractor beam stays on
    beam: bool,
}

pub struct Game {
    world: World,
    hud: Hud,
    renderer: Renderer,
    /// body and additive light (beams, tail glow, underglow) per kind of vehicle, in the order of
    /// `VehicleKind::ALL`
    models: Vec<GpuMesh>,
    glow_models: Vec<GpuMesh>,
    person_model: PersonModel,
    /// shadows, propeller, afterburner and tractor beam of the aircraft
    aircraft: aircraft::Meshes,
    vehicles: Vec<Vehicle>,
    traffic: Traffic,
    pedestrians: Pedestrians,
    /// the player, when not in a vehicle
    on_foot: Option<OnFoot>,
    /// the trains and the level crossings
    trains: TrainSystem,
    /// the train the player rides (when neither on foot nor in a vehicle)
    riding: Option<usize>,
    /// the player aboard it
    passenger: Passenger,
    camera: Camera,
    show_map: bool,
    /// the full-screen map shows the railway instead of the region
    railway_map: bool,
    map_zoom: f32,
    /// how far the full-screen map is moved from the player, m
    map_pan: Vec2,
    show_help: bool,
    /// the message on the screen and how long it stays, s
    message: Option<(String, f32)>,
    last_mouse: Vec2,
    /// the mouse pointer, caught on foot
    pointer: Pointer,
    fps: f32,
    /// time of day in hours (0..24)
    time_of_day: f32,
    /// the date (the seasons) and the weather
    calendar: Calendar,
    weather: Weather,
    /// the sea's waves, raised by the weather's wind
    waves: Waves,
    /// the season and weather settings last applied (they change in the menu, and with L and K)
    applied_settings: (Option<Season>, Option<WeatherKind>),
    /// how fast the camera moves (the rain streaks past it), and where it was last frame
    camera_velocity: Vec3,
    last_eye: Option<Vec3>,
    /// time of day stands still (P)
    time_paused: bool,
    /// the player is in the Mielno resort (for the welcome message)
    in_resort: bool,
    /// the location the player is in, on foot (None: out in the world)
    inside: Option<Inside>,
    stores: zabka::Stores,
    demo: DemoInput,
    /// every frame waits until all the regions in sight are loaded (for screenshots)
    complete_world: bool,
    settings: Settings,
    /// the pause menu (Esc); the game stands still while it is open
    menu: Menu,
    /// heard in any vehicle while the game goes on
    radio: Radio,
}

impl Game {
    /// The game in the built `world`, at the time, date and weather of `args` (or of the
    /// settings), with nobody in it yet (see `start`); the radio tuned as it was last time.
    pub fn new(world: World, hud: Hud, renderer: Renderer, mut radio: Radio, args: &Args) -> Game {
        let models = VehicleKind::ALL.iter().map(|kind| vehicle::build_model(*kind, &renderer)).collect();
        let glow_models = VehicleKind::ALL.iter().map(|kind| vehicle::build_glow(*kind, &renderer)).collect();
        let person_model = PersonModel::new(&renderer);
        let aircraft = aircraft::Meshes::new(&renderer);
        let stores = zabka::Stores::new(&renderer);
        let pedestrians = Pedestrians::new(&renderer);
        let trains = TrainSystem::new(&world.railway, &renderer);

        // the year starts today (or on --date) and runs, unless a season is held; the game starts
        // a little before sunset. The weather is random, except in screenshots.
        let settings = Settings::load();
        let held_season = args.season.unwrap_or(settings.season);
        let held_weather = args.weather.unwrap_or(settings.weather);
        let mut calendar = Calendar::new(held_season);
        if let (Some((month, day)), None) = (args.date, held_season) {
            calendar.set_date(month, day);
        }
        let time_of_day = args.time.unwrap_or_else(|| daynight::start_hour(calendar.declination())).rem_euclid(daynight::HOURS_PER_DAY);
        let seed = if args.screenshot.is_some() {
            1
        } else {
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |since| since.as_nanos() as u64)
        };
        let weather = Weather::new(held_weather, &calendar, time_of_day, seed);
        let waves = Waves::for_wind(weather.wind.length());
        radio.tune(&settings.radio_station, settings.radio_off);

        Game {
            world,
            hud,
            renderer,
            models,
            glow_models,
            person_model,
            aircraft,
            vehicles: Vec::new(),
            traffic: Traffic::default(),
            pedestrians,
            on_foot: None,
            trains,
            riding: None,
            passenger: Passenger::new(),
            camera: Camera::new(args.camera.unwrap_or(CameraMode::Chase), args.pitch, args.zoom),
            show_map: args.map,
            railway_map: args.railway_map,
            map_zoom: args.map_zoom.unwrap_or_else(controls::default_map_zoom),
            map_pan: Vec2::ZERO,
            show_help: false,
            message: None,
            last_mouse: Vec2::from(mouse_position()),
            // (a screenshot leaves the pointer alone)
            pointer: Pointer::new(args.screenshot.is_none()),
            fps: INITIAL_FPS,
            time_of_day,
            calendar,
            weather,
            waves,
            // (the command line's choices stand until the settings change)
            applied_settings: (settings.season, settings.weather),
            camera_velocity: Vec3::ZERO,
            last_eye: None,
            time_paused: false,
            in_resort: false,
            inside: None,
            stores,
            demo: DemoInput { throttle: args.throttle, steering: args.steering, beam: args.beam },
            complete_world: args.screenshot.is_some(),
            settings,
            menu: Menu::new(),
            radio,
        }
    }

    /// Puts the player in their first vehicle (an aircraft with `--fly` or `--craft`) at the
    /// starting place, opens a menu if asked to and places the camera.
    pub fn start(&mut self, args: &Args) {
        let kind = match (args.craft, args.fly) {
            (Some(kind), _) => kind,
            (None, Some(_)) => VehicleKind::Plane,
            _ => VehicleKind::Hatchback,
        };
        let mut player = Vehicle::new(kind, Vec2::ZERO, 0.0, 0.0, PLAYER_PAINT, PLAYER_GLOW);
        player.is_player = true;
        self.vehicles.push(player);
        self.start_at_landmark(args.landmark.unwrap_or(0));
        if let Some((latitude, longitude)) = args.position {
            self.start_near(osm::project(latitude, longitude));
        }
        if let Some((latitude, longitude, height)) = args.walk {
            // the player gets out where the vehicle was put, and is put on foot at the point
            let position = osm::project(latitude, longitude);
            if let Some(index) = self.player_index() {
                self.vehicles[index].is_player = false;
            }
            let (yaw, y) = (args.yaw.unwrap_or(0.0), terrain::height(position) + height);
            if !self.walk_in_at(position, y, yaw) {
                let y = self.world.surface_height(position, y);
                self.on_foot = Some(OnFoot::new(position, y, yaw));
            }
        }
        if let Some(yaw) = args.yaw {
            if let Some(index) = self.player_index() {
                self.vehicles[index].heading = yaw;
            }
            self.camera.yaw = yaw;
        }
        if let (Some(altitude), Some(index)) = (args.fly, self.player_index()) {
            let vehicle = &mut self.vehicles[index];
            if let Some(flight) = vehicle.flight.as_mut() {
                flight.altitude = altitude.max(0.0);
                vehicle.y += flight.altitude;
                if vehicle.kind != VehicleKind::Saucer {
                    flight.speed = if flight.altitude > 0.0 { vehicle.kind.aero().stall_speed * AIRBORNE_START_SPEED } else { 0.0 };
                    flight.throttle = AIRBORNE_START_THROTTLE;
                    vehicle.velocity = forward(vehicle.heading) * flight.speed;
                }
            }
        }
        if let Some(number) = args.train {
            self.ride_train(number, args);
        }
        self.show_message("Welcome to Koszalin! Press H for controls.");
        if args.store_map {
            self.show_store_map();
        }
        match args.menu {
            Some(StartMenu::Cars) => self.menu.open_spawn(Fleet::Cars),
            Some(StartMenu::Aircraft) => self.menu.open_spawn(Fleet::Aircraft),
            Some(page) => self.menu.open_at(page == StartMenu::Settings),
            None => {}
        }
        let (eye, _, _) = self.update_camera(1.0);
        self.camera.eye = eye;
    }

    /// The game loop, until the player quits (or the screenshot of `args` is taken).
    pub async fn run(&mut self, args: &Args) {
        let mut frame = 0u32;
        loop {
            let frame_time = get_frame_time();
            let dt = frame_time.min(MAX_TIME_STEP);
            self.fps = self.fps * FPS_KEPT + (1.0 / frame_time.max(1e-4)) * FPS_TAKEN;
            // the game stands still while the pause menu is open (and in the frame that closes it)
            let paused = self.menu.open;
            // (Esc closes the map of the stores rather than opening the menu)
            let action = if self.stores.map_is_open() { menu::Action::None } else { self.menu.update(&mut self.settings) };
            match action {
                menu::Action::Quit => break,
                // no camera jump from the mouse having moved over the menu
                menu::Action::Resume => self.last_mouse = Vec2::from(mouse_position()),
                menu::Action::Spawn(kind) => {
                    self.spawn_picked(kind);
                    self.last_mouse = Vec2::from(mouse_position());
                }
                menu::Action::None => {}
            }
            self.apply_settings();
            // the mouse looks around, unless the map or the menu needs the pointer (no camera
            // jump when it is caught or let go)
            if self.pointer.update(!self.show_map && !self.menu.open && !self.stores.map_is_open()) {
                self.last_mouse = Vec2::from(mouse_position());
            }
            let dt = if paused { 0.0 } else { dt };
            if !paused {
                self.update(dt);
            }
            // the radio plays in a vehicle while the game goes on (the slow first frames do not
            // take its banner off at once)
            let listening = !self.menu.open && (self.player_index().is_some() || self.riding.is_some());
            self.radio.update(listening, self.settings.radio_volume, frame_time.min(MAX_TIME_STEP));
            if let Some(message) = self.radio.take_message() {
                self.show_message(message);
            }
            let (eye, target, up) = self.update_camera(dt);
            let (eye, target, up) = match (args.eye, args.look) {
                (Some(eye), Some(look)) => {
                    // heights above the ground
                    let (eye_point, look_point) = (osm::project(eye.0, eye.1), osm::project(look.0, look.1));
                    (
                        Vec3::new(eye_point.x, eye.2 + terrain::height(eye_point), eye_point.y),
                        Vec3::new(look_point.x, look.2 + terrain::height(look_point), look_point.y),
                        Vec3::Y,
                    )
                }
                _ => (eye, target, up),
            };
            if let Some(last) = self.last_eye
                && dt > 0.0
            {
                self.camera_velocity = self.camera_velocity.lerp(((eye - last) / dt).clamp_length_max(MAX_CAMERA_SPEED), CAMERA_VELOCITY_SMOOTHING);
            }
            self.last_eye = Some(eye);
            self.draw_world(eye, target, up);
            self.draw_overlay();

            frame += 1;
            if let Some(path) = &args.screenshot
                && frame == args.frames
            {
                save_screenshot(path);
                break;
            }
            next_frame().await;
        }
    }

    /// One step of the game, `dt` seconds long.
    fn update(&mut self, dt: f32) {
        // the map of the stores takes the keys and the mouse while it is open
        let choosing_store = self.stores.map_is_open();
        self.update_stores(dt);
        if !choosing_store {
            self.handle_toggles();
        }
        self.advance_clock(dt);
        self.waves.update(self.weather.wind.length(), dt);
        self.greet_resort();
        if !choosing_store {
            self.handle_spawn_keys();
            self.handle_mouse(dt);
        }
        let arrows = if choosing_store { controls::Arrows::NONE } else { controls::Arrows::read() };
        self.walk(arrows, dt);
        self.use_doors();
        self.move_vehicles(arrows, dt);
        self.update_trains(arrows, dt);
        self.run_tractor_beam(dt);
        self.drive_traffic(dt);
        self.collide_vehicles();
        self.manage_traffic();
        self.update_pedestrians(dt);
        if let Some((_, time_left)) = self.message.as_mut() {
            *time_left -= dt;
            if *time_left <= 0.0 {
                self.message = None;
            }
        }
    }

    fn player_index(&self) -> Option<usize> {
        self.vehicles.iter().position(|vehicle| vehicle.is_player)
    }

    /// The location the player is in, if any (it is drawn instead of the world).
    fn location(&self) -> Option<&LoadedLocation> {
        self.inside.and_then(|inside| self.world.locations.loaded(inside.location))
    }

    /// The inside of the location the player is in, if any.
    fn interior(&self) -> Option<&Interior> {
        self.location().map(|location| &location.interior)
    }

    /// Where the player is: the location they are in, or the world.
    fn surroundings(&self) -> Surroundings<'_> {
        self.world.surroundings(self.inside.map(|inside| inside.location))
    }

    /// The door the player came in by, inside a location.
    fn entry_door(&self) -> Option<&Door> {
        self.inside.map(|inside| &self.world.locations.list[inside.location].doors[inside.door])
    }

    /// Height of the player's feet or wheels.
    fn player_height(&self) -> f32 {
        if let Some(person) = &self.on_foot {
            return person.y;
        }
        if let Some(car) = self.ridden_car() {
            return car.y;
        }
        self.player_index().map(|index| self.vehicles[index].y).unwrap_or(0.0)
    }

    /// Where the player is in the world, and which way they face (in a location: where it stands
    /// behind the door they came in by).
    fn player_pose(&self) -> (Vec2, f32) {
        if let Some(person) = &self.on_foot {
            return match self.entry_door() {
                Some(door) => (door.in_world(person.position), door.heading_in_world(person.heading)),
                None => (person.position, person.heading),
            };
        }
        if let Some(car) = self.ridden_car() {
            return (car.position, car.heading);
        }
        match self.player_index() {
            Some(index) => (self.vehicles[index].position, self.vehicles[index].heading),
            None => (Vec2::ZERO, 0.0),
        }
    }

    fn show_message(&mut self, text: impl Into<String>) {
        self.message = Some((text.into(), MESSAGE_TIME));
    }
}

/// Saves the screen as a PNG (opaque: the alpha the scene leaves behind is not wanted).
pub fn save_screenshot(path: &str) {
    let mut image = get_screen_data();
    for pixel in image.bytes.chunks_mut(4) {
        pixel[3] = 255;
    }
    image.export_png(path);
    println!("Screenshot saved to {path}");
}
