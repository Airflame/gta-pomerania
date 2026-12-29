//! How the game starts: the time, the date and the weather of a new game, the player's first vehicle,
//! and where it stands: at one of the landmarks, or at any point on the roads.

use super::on_foot::OnFoot;
use super::Game;
use crate::cli::{Args, StartMenu};
use crate::environment::daynight;
use crate::environment::season::{Calendar, Season};
use crate::environment::weather::{Weather, WeatherKind};
use crate::osm;
use crate::terrain;
use crate::ui::menu::{Fleet, SlotUse};
use crate::vehicle::car::{GLOW_COLORS, PAINT};
use crate::vehicle::{forward, Vehicle, VehicleKind};
use crate::water::Waves;
use crate::world::Edge;
use macroquad::prelude::*;

/// The landmarks to start at (`--at`): latitude, longitude.
const LANDMARKS: [(f64, f64); 10] = [
    (54.19086, 16.18165), // Rynek Staromiejski
    (54.19068, 16.16972), // Dworzec PKP Koszalin
    (54.19362, 16.18816), // Amfiteatr im. I. J. Paderewskiego
    (54.20362, 16.19743), // Politechnika Koszalińska, Śniadeckich
    (54.20390, 16.22700), // Góra Chełmska
    (54.18642, 16.18502), // Bałtycki Teatr Dramatyczny
    (54.21946, 16.17378), // Osiedle Unii Europejskiej
    (54.18961, 16.18016), // Katedra
    (54.24527, 16.16695), // Jamno
    (54.25608, 16.05206), // Mielno, Jezioro Jamno
];

/// Vehicles this near the starting place are taken away, m.
const CLEARED_RADIUS: f32 = 15.0;
/// The player's first car: hot pink with a cyan underglow.
const PLAYER_PAINT: [f32; 3] = PAINT[0];
const PLAYER_GLOW: [f32; 3] = GLOW_COLORS[1];
/// An aircraft started in the air flies at this share above its stall speed, at this throttle.
const AIRBORNE_START_SPEED: f32 = 1.5;
const AIRBORNE_START_THROTTLE: f32 = 0.6;

/// The time, the date and the weather a new game starts with.
pub(super) struct StartingConditions {
    pub time_of_day: f32,
    pub calendar: Calendar,
    pub weather: Weather,
}

impl StartingConditions {
    /// With this season and weather held (`None`: they change by themselves), at the time and
    /// date of `args`: unless given, today (the year runs on from it) and a little before sunset.
    /// The weather is random, except in screenshots.
    pub fn new(held_season: Option<Season>, held_weather: Option<WeatherKind>, args: &Args) -> StartingConditions {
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
        StartingConditions { time_of_day, calendar, weather }
    }
}

impl Game {
    /// Starts with this time, date and weather instead of those of `new`.
    pub(super) fn begin_conditions(&mut self, conditions: StartingConditions) {
        self.waves = Waves::for_wind(conditions.weather.wind.length());
        (self.time_of_day, self.calendar, self.weather) = (conditions.time_of_day, conditions.calendar, conditions.weather);
    }

    /// Starts the game: a new one, or the saved one of `--load`; and opens a menu if asked to.
    pub fn start(&mut self, args: &Args) {
        let loaded = args.load.is_some_and(|slot| self.load_game(slot).inspect_err(|error| eprintln!("Could not load the game: {error}")).is_ok());
        if !loaded {
            self.start_new(args);
        }
        match args.menu {
            Some(StartMenu::Main) => self.menu.open_pause(),
            Some(StartMenu::Settings) => self.menu.open_settings(),
            Some(StartMenu::Save) => self.menu.open_slots(SlotUse::Save, &self.saves),
            Some(StartMenu::Load) => self.menu.open_slots(SlotUse::Load, &self.saves),
            Some(StartMenu::Cars) => self.menu.open_spawn(Fleet::Cars),
            Some(StartMenu::Aircraft) => self.menu.open_spawn(Fleet::Aircraft),
            Some(StartMenu::Title) | None => {}
        }
    }

    /// Puts the player in their first vehicle (an aircraft with `--fly` or `--craft`) at the
    /// starting place, and places the camera.
    fn start_new(&mut self, args: &Args) {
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
        self.place_camera();
    }

    /// Puts the player's vehicle at the landmark `index` (the last one if there are fewer).
    fn start_at_landmark(&mut self, index: usize) {
        let (latitude, longitude) = LANDMARKS[index.min(LANDMARKS.len() - 1)];
        self.start_near(osm::project(latitude, longitude));
    }

    /// Puts the player's vehicle at the road node nearest to `point`, in the lane of the road that
    /// heads most towards it (so it is in view).
    fn start_near(&mut self, point: Vec2) {
        let Some(node_index) = self.world.nearest_node(point) else { return };
        let nodes = &self.world.road_graph.nodes;
        let node = &nodes[node_index as usize];
        let node_position = node.position;
        let towards_point = (point - node_position).normalize_or_zero();
        let along = |edge: &Edge| nodes[edge.to as usize].position - node_position;
        let edge = node.edges.iter().max_by(|edge_a, edge_b| {
            let score = |edge: &Edge| along(edge).normalize_or_zero().dot(towards_point);
            score(edge_a).total_cmp(&score(edge_b))
        });
        let heading = edge
            .map(|edge| {
                let direction = along(edge);
                direction.y.atan2(direction.x)
            })
            .unwrap_or(0.0);
        let lane = edge.map(|edge| edge.lane).unwrap_or(0.0);
        let right = Vec2::new(-heading.sin(), heading.cos());
        let position = node_position + right * lane;
        let y = self.world.surface_height(position, node.y);
        self.vehicles.retain(|vehicle| vehicle.is_player || vehicle.position.distance(node_position) > CLEARED_RADIUS);
        if let Some(index) = self.player_index() {
            let vehicle = &mut self.vehicles[index];
            vehicle.position = position;
            vehicle.y = y;
            vehicle.heading = heading;
        }
        self.camera.yaw = heading;
    }
}
