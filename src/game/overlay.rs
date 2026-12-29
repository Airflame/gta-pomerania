//! Drawing over the scene: the HUD while playing (compass, minimap, logo, clock, weather, location,
//! speedometer, radio station, messages, help), or the full-screen map or railway map; and the menu
//! over any of them.

use super::{Game, INDOOR_PROBE};
use crate::environment::daynight;
use crate::scenery::mielno;
use crate::ui::map::Pose;
use crate::ui::neon::{self, neon_rect, CYAN, LAVENDER, PINK, SUNSET};
use crate::vehicle::VehicleKind;
use macroquad::prelude::*;

/// Dots on the maps: traffic, parked vehicles, and the Żabka stores.
const TRAFFIC_DOT: Color = Color::from_rgba(250, 250, 250, 255);
const PARKED_DOT: Color = Color::from_rgba(90, 255, 170, 255);
const STORE_DOT: Color = Color::from_rgba(120, 255, 60, 255);
/// The minimap: in the bottom-left corner, this far from the edges, sized as this share of the
/// screen's height (within limits), showing this many metres from the player to its edges.
const MINIMAP_MARGIN: f32 = 24.0;
const MINIMAP_SIZE_SHARE: f32 = 0.27;
const MIN_MINIMAP_SIZE: f32 = 160.0;
const MAX_MINIMAP_SIZE: f32 = 300.0;
const MINIMAP_RANGE: f32 = 260.0;
/// The logo and the frame rate under it, top left.
const LOGO_POSITION: Vec2 = Vec2::new(22.0, 92.0);
const FPS_POSITION: Vec2 = Vec2::new(26.0, 124.0);
const FPS_SIZE: f32 = 16.0;
/// The right column: this far from the right edge; the key hints, the clock, the date and
/// weather line and "paused" under each other (baselines, sizes).
const RIGHT_MARGIN: f32 = 22.0;
const KEYS_HINT: (f32, f32) = (34.0, 18.0);
const CLOCK: (f32, f32) = (76.0, 34.0);
const DATE_LINE: (f32, f32) = (102.0, 18.0);
const PAUSED: (f32, f32) = (124.0, 16.0);
/// The location and the speedometer are right-aligned this far from the right edge, upwards
/// from this far above the bottom.
const BOTTOM_RIGHT_MARGIN: f32 = 26.0;
const BOTTOM_RIGHT_BASELINE: f32 = 28.0;
/// The district (size) and above it the street (size), with the spacing above each.
const DISTRICT_SIZE: f32 = 22.0;
const DISTRICT_SPACING: f32 = 36.0;
const STREET_SIZE: f32 = 34.0;
const STREET_SPACING: f32 = 46.0;
/// The speedometer: the number ending this far left of the unit, the unit; the vehicle's name
/// above them, the flight line above that and the warning above it (heights above the
/// baseline, sizes).
pub(super) const SPEED_SIZE: f32 = 68.0;
pub(super) const SPEED_RIGHT: f32 = 70.0;
pub(super) const UNIT_LEFT: f32 = 58.0;
pub(super) const UNIT_SIZE: f32 = 24.0;
pub(super) const VEHICLE_NAME: (f32, f32) = (68.0, 18.0);
pub(super) const FLIGHT_LINE: (f32, f32) = (96.0, 22.0);
pub(super) const WARNING: (f32, f32) = (128.0, 26.0);
pub(super) const ON_FOOT_HINT_SIZE: f32 = 20.0;
/// Warnings blink at this rate (1/s), on for this share of the time.
pub(super) const BLINK_RATE: f64 = 3.0;
pub(super) const BLINK_ON: f64 = 0.6;
/// A stall is warned of below this share above the stall speed.
const STALL_WARNING: f32 = 1.1;
/// m/s -> km/h
pub(super) const KMH_PER_MS: f32 = 3.6;
/// The radio station tuned to, at the top in the middle: its name (baseline, size) and the song
/// under it (baseline, size); below the compass.
const RADIO_STATION: (f32, f32) = (92.0, 36.0);
const RADIO_SONG: (f32, f32) = (120.0, 20.0);
/// Messages: this share of the screen's height down, but below the song of the radio (pixels), at
/// this size; they fade in their last second.
const MESSAGE_HEIGHT_SHARE: f32 = 0.18;
const MIN_MESSAGE_BASELINE: f32 = 162.0;
const MESSAGE_SIZE: f32 = 28.0;
/// The map data attribution right of the minimap.
const ATTRIBUTION: &str = "© OpenStreetMap contributors";
const ATTRIBUTION_GAP: f32 = 14.0;
const ATTRIBUTION_ABOVE_BOTTOM: f32 = 26.0;
const ATTRIBUTION_SIZE: f32 = 14.0;
const ATTRIBUTION_COLOR: Color = Color::from_rgba(220, 200, 240, 170);

/// The help: headings and lines of the controls.
const HELP_HEADINGS: [&str; 5] = ["CONTROLS", "ON FOOT", "TRAINS", "FLYING", "FLYING SAUCER"];
const HELP: [&str; 36] = [
    "CONTROLS",
    "W / S, arrows   accelerate / brake, reverse",
    "A / D           steer",
    "Space           handbrake",
    "F / Enter       get in / out of a car (take any car)",
    "V / C           camera mode     mouse: look around",
    "Mouse wheel     camera distance",
    ", / .           radio: station back / on (your own music, see docs/radio.md)",
    "ON FOOT",
    "W / S, A / D    walk forward / back, step left / right",
    "Mouse           turn and look   (hold middle button: look around)",
    "Shift           sprint (in deep water: swim faster)",
    "E               in a Żabka, at the portal: leap to another Żabka",
    "M               map of Pomerania (R on it: railway map and back)",
    "Right click     on the map: set or remove the marker on the compass",
    "Esc             pause menu (save, load, settings, quit)",
    "N               spawn a car: hatchback, sedan, estate, van or city bus",
    "J               spawn an aircraft: prop plane, jet or flying saucer",
    "R               reset car to the nearest road",
    "T (hold) / P    fast-forward / pause the time of day (and the year)",
    "K / L           change the weather / the season (also in Settings)",
    "TRAINS",
    "F               board a train at the platform (or walk in) / get off",
    "W / S, A / D    walk through the cars   (Shift: hurry)",
    "E               take a seat / get up; at the driver's cab: drive / hand back",
    "V / C           from inside to the views from outside, and back",
    "W / S           driving: power / brake (stop at the platforms yourself)",
    "FLYING",
    "W / S           throttle up / down (S also brakes on the ground)",
    "A / D           bank and turn (steer on the ground)",
    "Space / Down    pull up (take off above 72 km/h, the jet 160 km/h)",
    "Shift / Up      push the nose down",
    "FLYING SAUCER",
    "W / S, A / D    forward / back, turn",
    "Space / Shift   up / down",
    "E (hold)        tractor beam: beams up the cars below      Q  drop one",
];
/// The help box: its width and background; the lines are spaced to fit the screen (keeping
/// this much room and this many lines' spacing spare) up to a spacing, inset this far, the
/// first baseline this far down; headings and lines at their sizes.
const HELP_WIDTH: f32 = 680.0;
const HELP_BACKGROUND: Color = Color::from_rgba(18, 6, 36, 225);
const HELP_SCREEN_MARGIN: f32 = 60.0;
const HELP_SPARE_LINES: f32 = 1.2;
const HELP_MAX_SPACING: f32 = 26.0;
const HELP_PADDING: f32 = 30.0;
const HELP_INSET: f32 = 24.0;
const HELP_FIRST_BASELINE: f32 = 36.0;
const HELP_HEADING_SIZE: f32 = 21.0;
const HELP_LINE_SIZE: f32 = 19.0;
const HELP_TEXT: Color = Color::from_rgba(245, 235, 255, 255);

impl Game {
    /// Everything drawn over the scene, which is seen along the heading `view_heading`.
    pub(super) fn draw_overlay(&mut self, view_heading: f32) {
        let (position, heading) = self.player_pose();
        let player = Pose { position, heading };
        // (the minimap is always close enough for them)
        let close_enough = !self.show_map || self.hud.full_map_shows_stores_and_vehicles(self.map_zoom);
        let (vehicles, stores) = if close_enough { (self.vehicles.as_slice(), self.world.stores.as_slice()) } else { (&[][..], &[][..]) };
        let mut others: Vec<(Vec2, Color)> = vehicles
            .iter()
            .filter(|vehicle| !vehicle.is_player)
            .map(|vehicle| (vehicle.position, if vehicle.traffic.is_some() { TRAFFIC_DOT } else { PARKED_DOT }))
            .chain(stores.iter().map(|store| (store.position, STORE_DOT)))
            .collect();

        if self.draw_store_map() {
            // (it covers the whole screen)
        } else if self.show_map && self.railway_map {
            let trains = self.train_markers();
            self.hud.railway_map(&self.world, player, (self.map_zoom, self.map_pan), &trains, self.marker);
        } else if self.show_map {
            self.hud.full_map(&self.renderer, &self.world, player, (self.map_zoom, self.map_pan), &others, self.marker);
        } else {
            others.extend(self.train_dots());
            self.draw_play_hud(player, view_heading, &others);
        }
        self.menu.draw(&mut self.hud, &self.settings);
        self.hud.end_frame();
    }

    /// Compass, minimap, logo, clock, location, speed, messages and help: the HUD while playing.
    fn draw_play_hud(&mut self, player: Pose, view_heading: f32, others: &[(Vec2, Color)]) {
        let (screen_w, screen_h) = (screen_width(), screen_height());
        let minimap_size = (screen_h * MINIMAP_SIZE_SHARE).clamp(MIN_MINIMAP_SIZE, MAX_MINIMAP_SIZE);
        self.hud.minimap(&self.renderer, (MINIMAP_MARGIN, screen_h - minimap_size - MINIMAP_MARGIN, minimap_size), player, MINIMAP_RANGE, others, self.marker);

        neon::vignette();

        self.draw_compass(view_heading);
        self.hud.logo(LOGO_POSITION.x, LOGO_POSITION.y, 1.0);
        self.hud.neon(&format!("{:.0} FPS", self.fps), FPS_POSITION.x, FPS_POSITION.y, FPS_SIZE, LAVENDER);
        let right = screen_w - RIGHT_MARGIN;
        self.hud.neon_right("H: help   M: map   Esc: menu", right, KEYS_HINT.0, KEYS_HINT.1, CYAN);
        let clock = daynight::clock_text(self.time_of_day);
        self.hud.neon_right(&clock, right, CLOCK.0, CLOCK.1, if self.time_paused { LAVENDER } else { PINK });
        // the date, the temperature and the weather under the clock (no "-0")
        let temperature = self.weather.temperature.round();
        let temperature = if temperature == 0.0 { 0.0 } else { temperature };
        let line = format!("{}   {temperature:.0}°C   {}", self.calendar.date_text(), self.weather.label());
        self.hud.neon_right(&line, right, DATE_LINE.0, DATE_LINE.1, CYAN);
        if self.time_paused {
            self.hud.neon_right("paused", right, PAUSED.0, PAUSED.1, LAVENDER);
        }
        let baseline = self.draw_location(player.position, screen_w - BOTTOM_RIGHT_MARGIN, screen_h - BOTTOM_RIGHT_BASELINE);
        self.draw_speed(screen_w - BOTTOM_RIGHT_MARGIN, baseline);
        self.draw_radio(screen_w * 0.5);

        if let Some((message, time_left)) = &self.message {
            let alpha = time_left.min(1.0);
            let width = self.hud.measure(message, MESSAGE_SIZE);
            self.hud.neon(message, (screen_w - width) * 0.5, (screen_h * MESSAGE_HEIGHT_SHARE).max(MIN_MESSAGE_BASELINE), MESSAGE_SIZE, Color { a: alpha, ..SUNSET });
        }
        self.draw_portal_hud();
        if self.show_help {
            self.draw_help();
        }
        let attribution_x = MINIMAP_MARGIN + minimap_size + ATTRIBUTION_GAP;
        self.hud.text(ATTRIBUTION, attribution_x, screen_h - ATTRIBUTION_ABOVE_BOTTOM, ATTRIBUTION_SIZE, ATTRIBUTION_COLOR);
    }

    /// What the place of the player, at `point` in the world, is called: the district and the
    /// street (empty if none is near); in a location its name and the floor, in a store its
    /// address.
    pub(super) fn place_names(&self, point: Vec2) -> (String, String) {
        if let Some((_, store)) = self.store() {
            return (format!("Żabka, {}", store.town), store.address.clone());
        }
        if let (Some(inside), Some(interior), Some(person)) = (self.inside, self.interior(), &self.on_foot) {
            let name = self.world.locations.list[inside.location].name.clone();
            let storey = interior.storey_at(person.position, self.player_height() + INDOOR_PROBE).unwrap_or(0);
            return (name, if storey == 0 { "parter".to_string() } else { format!("piętro {storey}") });
        }
        let street = self.world.street_at(point).unwrap_or("").to_string();
        let district = match self.world.district_at(point) {
            Some((district, true)) => format!("{district}, Koszalin"),
            Some((district, false)) => district.to_string(),
            None => "Koszalin".to_string(),
        };
        (district, street)
    }

    /// The names of the player's place (see `place_names`), right-aligned to `right` upwards from
    /// `baseline`. Returns the baseline above them.
    fn draw_location(&mut self, point: Vec2, right: f32, baseline: f32) -> f32 {
        let (district, street) = self.place_names(point);
        let district_color = if self.inside.is_none() && mielno::in_resort(point) { SUNSET } else { CYAN };
        self.hud.neon_right(&district, right, baseline, DISTRICT_SIZE, district_color);
        let mut baseline = baseline - DISTRICT_SPACING;
        if !street.is_empty() {
            self.hud.neon_right(&street, right, baseline, STREET_SIZE, PINK);
            baseline -= STREET_SPACING;
        }
        baseline
    }

    /// Speedometer and vehicle name (with altitude and throttle when flying), right-aligned.
    fn draw_speed(&mut self, right: f32, baseline: f32) {
        let Some(index) = self.player_index() else {
            if self.riding.is_some() {
                self.draw_train_panel(right, baseline);
            } else if !self.draw_departures(right, baseline) {
                let hint = if self.store().is_some() { "Żabi Skok: the portal at the back" } else { "on foot - press F near a car to get in" };
                self.hud.neon_right(hint, right, baseline, ON_FOOT_HINT_SIZE, LAVENDER);
            }
            return;
        };
        let vehicle = &self.vehicles[index];
        // aircraft show the airspeed
        let speed = vehicle.flight.as_ref().map_or(vehicle.speed(), |flight| flight.speed);
        self.hud.neon_right(&format!("{:.0}", (speed * KMH_PER_MS).abs()), right - SPEED_RIGHT, baseline, SPEED_SIZE, CYAN);
        self.hud.neon("km/h", right - UNIT_LEFT, baseline, UNIT_SIZE, PINK);
        self.hud.neon_right(vehicle.kind.spec().name, right, baseline - VEHICLE_NAME.0, VEHICLE_NAME.1, LAVENDER);
        let blink = (get_time() * BLINK_RATE).fract() < BLINK_ON;
        let (flight_line, warning) = match &vehicle.flight {
            Some(flight) if vehicle.kind == VehicleKind::Saucer => {
                let line = format!("ALT {:.0} m   HOLD {}", flight.altitude, flight.hold.len());
                (line, (flight.beam > 0.5).then_some("TRACTOR BEAM"))
            }
            Some(flight) => {
                let stalling = flight.altitude > 0.0 && flight.speed < vehicle.kind.aero().stall_speed * STALL_WARNING;
                let line = format!("ALT {:.0} m   THR {:.0}%", flight.altitude, flight.throttle * 100.0);
                (line, stalling.then_some("STALL"))
            }
            None => return,
        };
        self.hud.neon_right(&flight_line, right, baseline - FLIGHT_LINE.0, FLIGHT_LINE.1, CYAN);
        if let Some(warning) = warning
            && blink
        {
            self.hud.neon_right(warning, right, baseline - WARNING.0, WARNING.1, PINK);
        }
    }

    /// The radio station and its song, centred on `centre`, while they are shown.
    fn draw_radio(&mut self, centre: f32) {
        let Some(banner) = self.radio.banner() else { return };
        let [red, green, blue] = banner.color;
        let color = Color::from_rgba(red, green, blue, 255);
        let width = self.hud.measure(banner.station, RADIO_STATION.1);
        self.hud.neon(banner.station, centre - width * 0.5, RADIO_STATION.0, RADIO_STATION.1, Color { a: banner.alpha, ..color });
        if !banner.line.is_empty() {
            let width = self.hud.measure(&banner.line, RADIO_SONG.1);
            self.hud.neon(&banner.line, centre - width * 0.5, RADIO_SONG.0, RADIO_SONG.1, Color { a: banner.alpha, ..LAVENDER });
        }
    }

    /// The controls, in a box in the middle of the screen.
    fn draw_help(&mut self) {
        let (screen_w, screen_h) = (screen_width(), screen_height());
        let spacing = ((screen_h - HELP_SCREEN_MARGIN) / (HELP.len() as f32 + HELP_SPARE_LINES)).min(HELP_MAX_SPACING);
        let height = HELP.len() as f32 * spacing + HELP_PADDING;
        let (left, top) = ((screen_w - HELP_WIDTH) * 0.5, (screen_h - height) * 0.5);
        draw_rectangle(left, top, HELP_WIDTH, height, HELP_BACKGROUND);
        neon_rect(left, top, HELP_WIDTH, height, PINK);
        for (index, line) in HELP.iter().enumerate() {
            let baseline = top + HELP_FIRST_BASELINE + index as f32 * spacing;
            if HELP_HEADINGS.contains(line) {
                self.hud.neon(line, left + HELP_INSET, baseline, HELP_HEADING_SIZE, CYAN);
            } else {
                self.hud.text(line, left + HELP_INSET, baseline, HELP_LINE_SIZE, HELP_TEXT);
            }
        }
    }
}
