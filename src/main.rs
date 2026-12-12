//! GTA Pomerania
//! built from real OpenStreetMap data.

// The mesh primitives take a shape's dimensions as plain numbers (centre, axes, half sizes,
// heights, colours), which reads better at the hundreds of call sites than parameter structs.
#![allow(clippy::too_many_arguments)]

mod aircraft;
mod buildings;
mod campus;
mod car;
mod daynight;
mod elevation;
mod geom;
mod hud;
mod landmarks;
mod menu;
mod mielno;
mod osm;
mod par;
mod park;
mod props;
mod render;
mod season;
mod settings;
mod terrain;
mod text_cache;
mod vehicle;
mod weather;
mod world;

use macroquad::prelude::*;
use render::{GpuMesh, Renderer, Surface};
use season::{Calendar, Season};
use settings::Settings;
use weather::Weather;
use aircraft::{FlyEvent, FlyInput, HoverInput};
use car::Input;
use menu::Fleet;
use vehicle::{forward, lerp_angle, Kind, Vehicle, KINDS};
use world::World;

/// Arrow keys or WASD held down.
#[derive(Clone, Copy)]
struct Arrows {
    left: bool,
    right: bool,
    up: bool,
    down: bool,
}

impl Arrows {
    fn read() -> Arrows {
        Arrows {
            left: is_key_down(KeyCode::A) || is_key_down(KeyCode::Left),
            right: is_key_down(KeyCode::D) || is_key_down(KeyCode::Right),
            up: is_key_down(KeyCode::W) || is_key_down(KeyCode::Up),
            down: is_key_down(KeyCode::S) || is_key_down(KeyCode::Down),
        }
    }
}

const LANDMARKS: [(&str, f64, f64); 10] = [
    ("Rynek Staromiejski", 54.19086, 16.18165),
    ("Dworzec PKP Koszalin", 54.19068, 16.16972),
    ("Amfiteatr im. I. J. Paderewskiego", 54.19362, 16.18816),
    ("Politechnika Koszalińska, Śniadeckich", 54.20362, 16.19743),
    ("Góra Chełmska", 54.20390, 16.22700),
    ("Bałtycki Teatr Dramatyczny", 54.18642, 16.18502),
    ("Osiedle Unii Europejskiej", 54.21946, 16.17378),
    ("Katedra", 54.18961, 16.18016),
    ("Jamno", 54.24527, 16.16695),
    ("Mielno, Jezioro Jamno", 54.25608, 16.05206),
];

const TRAFFIC_TARGET: usize = 42;
const SPAWN_MIN: f32 = 140.0;
const SPAWN_MAX: f32 = 380.0;
const DESPAWN: f32 = 520.0;

fn window_conf() -> Conf {
    Conf {
        window_title: "GTA Pomerania".to_owned(),
        window_width: 1600,
        window_height: 900,
        sample_count: 4,
        platform: miniquad::conf::Platform {
            // Vsync: present once per display refresh.
            swap_interval: Some(1),
            ..Default::default()
        },
        ..Default::default()
    }
}

struct Foot {
    pos: Vec2,
    y: f32,
    heading: f32,
    phase: f32,
}

#[derive(Clone, Copy, PartialEq)]
enum CamMode {
    Chase,
    Far,
    Hood,
    Top,
}

struct Cam {
    yaw: f32,
    orbit: f32,
    pitch: f32,
    mode: CamMode,
    eye: Vec3,
    zoom: f32,
    /// where the followed vehicle was last frame (the eye moves with planes before smoothing)
    base: Vec3,
}

struct Args {
    screenshot: Option<String>,
    frames: u32,
    at: Option<usize>,
    map: bool,
    /// start with the pause menu open (`--menu`, or `--menu settings` on its settings page,
    /// `--menu cars` / `--menu aircraft` for a spawn menu)
    menu: Option<&'static str>,
    map_zoom: f32,
    cam: Option<CamMode>,
    yaw: Option<f32>,
    throttle: f32,
    steer: f32,
    zoom: f32,
    pitch: Option<f32>,
    /// start at the road nearest to this latitude, longitude
    pos: Option<(f64, f64)>,
    /// fixed camera for screenshots: eye and target as latitude, longitude, height
    eye: Option<(f64, f64, f32)>,
    look: Option<(f64, f64, f32)>,
    /// time of day in hours
    time: Option<f32>,
    /// start in an aircraft flying at this height
    fly: Option<f32>,
    /// which aircraft (`--craft plane|jet|saucer`)
    craft: Option<Kind>,
    /// a saucer's tractor beam stays on (for screenshots)
    beam: bool,
    /// the weather and the season for this run (`Some(None)`: changing by itself), instead of
    /// the settings'; and the date to start on (month, day)
    weather: Option<Option<weather::Kind>>,
    season: Option<Option<Season>>,
    date: Option<(u32, u32)>,
}

fn parse_point(s: &str) -> Option<(f64, f64, f32)> {
    let mut it = s.split(',').map(|p| p.trim());
    Some((it.next()?.parse().ok()?, it.next()?.parse().ok()?, it.next().and_then(|h| h.parse().ok()).unwrap_or(1.5)))
}

/// "19.5" or "19:30" -> hours
fn parse_time(s: &str) -> Option<f32> {
    match s.split_once(':') {
        Some((h, m)) => Some(h.trim().parse::<f32>().ok()? + m.trim().parse::<f32>().ok()? / 60.0),
        None => s.trim().parse().ok(),
    }
}

/// "auto" -> Some(None), a name -> Some(Some(..)), anything else -> None
fn parse_choice<T>(s: Option<&str>, parse: impl Fn(&str) -> Option<T>) -> Option<Option<T>> {
    let s = s?;
    if s.eq_ignore_ascii_case("auto") { Some(None) } else { parse(s).map(Some) }
}

fn parse_args() -> Args {
    let mut a = Args {
        screenshot: None, frames: 90, at: None, map: false, menu: None, map_zoom: 1.0, cam: None, yaw: None, throttle: 0.0, steer: 0.0, zoom: 1.0, pitch: None,
        pos: None, eye: None, look: None, time: None, fly: None, craft: None, beam: false, weather: None, season: None, date: None,
    };
    let v: Vec<String> = std::env::args().collect();
    let mut i = 1;
    while i < v.len() {
        let next = v.get(i + 1).cloned();
        match v[i].as_str() {
            "--screenshot" => { a.screenshot = next; i += 1; }
            "--frames" => { a.frames = next.and_then(|s| s.parse().ok()).unwrap_or(90); i += 1; }
            // same numbering as the keys: 1-9, then 0 for the tenth place
            "--at" => { a.at = next.and_then(|s| s.parse::<usize>().ok()).map(|n| if n == 0 { 9 } else { n - 1 }); i += 1; }
            "--yaw" => { a.yaw = next.and_then(|s| s.parse::<f32>().ok()).map(|d| d.to_radians()); i += 1; }
            "--map" => a.map = true,
            "--menu" => {
                a.menu = Some(match next.as_deref() {
                    Some("settings") => "settings",
                    Some("cars") => "cars",
                    Some("aircraft") => "aircraft",
                    _ => "main",
                });
                if a.menu != Some("main") {
                    i += 1;
                }
            }
            "--map-zoom" => { a.map_zoom = next.and_then(|s| s.parse().ok()).unwrap_or(1.0); i += 1; }
            "--throttle" => { a.throttle = next.and_then(|s| s.parse().ok()).unwrap_or(1.0); i += 1; }
            "--steer" => { a.steer = next.and_then(|s| s.parse().ok()).unwrap_or(0.0); i += 1; }
            "--pos" => {
                a.pos = next.as_ref().and_then(|s| {
                    let (la, lo) = s.split_once(',')?;
                    Some((la.trim().parse().ok()?, lo.trim().parse().ok()?))
                });
                i += 1;
            }
            "--eye" => { a.eye = next.as_deref().and_then(parse_point); i += 1; }
            "--look" => { a.look = next.as_deref().and_then(parse_point); i += 1; }
            "--time" => { a.time = next.and_then(|s| parse_time(&s)); i += 1; }
            "--fly" => { a.fly = next.and_then(|s| s.parse().ok()); i += 1; }
            "--craft" => {
                a.craft = match next.as_deref() { Some("jet") => Some(Kind::Jet), Some("saucer") => Some(Kind::Saucer), _ => Some(Kind::Plane) };
                i += 1;
            }
            "--beam" => a.beam = true,
            "--weather" => { a.weather = parse_choice(next.as_deref(), weather::Kind::parse); i += 1; }
            "--season" => { a.season = parse_choice(next.as_deref(), Season::parse); i += 1; }
            "--date" => {
                // "12-24": month and day
                a.date = next.as_deref().and_then(|s| {
                    let (m, d) = s.split_once(['-', '.', '/'])?;
                    Some((m.trim().parse().ok()?, d.trim().parse().ok()?))
                });
                i += 1;
            }
            "--zoom" => { a.zoom = next.and_then(|s| s.parse().ok()).unwrap_or(1.0); i += 1; }
            "--pitch" => { a.pitch = next.and_then(|s| s.parse::<f32>().ok()).map(|d| d.to_radians()); i += 1; }
            "--cam" => {
                a.cam = match next.as_deref() { Some("far") => Some(CamMode::Far), Some("hood") => Some(CamMode::Hood), Some("top") => Some(CamMode::Top), _ => Some(CamMode::Chase) };
                i += 1;
            }
            _ => {}
        }
        i += 1;
    }
    a
}

fn find_map_file() -> Option<String> {
    let mut c = vec!["assets/koszalin.json".to_string()];
    if let Ok(exe) = std::env::current_exe()
        && let Some(d) = exe.parent()
    {
        c.push(d.join("assets/koszalin.json").to_string_lossy().into_owned());
        c.push(d.join("../../assets/koszalin.json").to_string_lossy().into_owned());
    }
    c.into_iter().find(|p| std::path::Path::new(p).exists())
}

/// Loading screen: a collage of redrawn photos of Koszalin and the coast (built by `tools/loading_art`),
/// the logo in the bottom-left corner and the status text in the bottom-right one.
struct LoadingScreen {
    art: Texture2D,
    fonts: hud::Fonts,
}

impl LoadingScreen {
    fn new() -> LoadingScreen {
        let art = Texture2D::from_file_with_format(include_bytes!("../assets/loading.png"), Some(ImageFormat::Png));
        art.set_filter(FilterMode::Linear);
        LoadingScreen { art, fonts: hud::Fonts::load() }
    }

    async fn show(&self, lines: &[&str]) {
        let (sw, sh) = (screen_width(), screen_height());
        clear_background(BLACK);
        // cover the window, cropping the art evenly on the sides that do not fit
        let (aw, ah) = (self.art.width(), self.art.height());
        let s = (sw / aw).max(sh / ah);
        let size = vec2(aw * s, ah * s);
        draw_texture_ex(&self.art, (sw - size.x) * 0.5, (sh - size.y) * 0.5, WHITE, DrawTextureParams { dest_size: Some(size), ..Default::default() });
        // dark band along the bottom behind the logo and the text
        let shade = |a: f32| Color::new(0.06, 0.01, 0.11, a);
        let top = sh * 0.6;
        let vertices = vec![
            Vertex::new(0.0, top, 0.0, 0.0, 0.0, shade(0.0)),
            Vertex::new(sw, top, 0.0, 0.0, 0.0, shade(0.0)),
            Vertex::new(sw, sh, 0.0, 0.0, 0.0, shade(0.88)),
            Vertex::new(0.0, sh, 0.0, 0.0, 0.0, shade(0.88)),
        ];
        draw_mesh(&Mesh { vertices, indices: vec![0, 1, 2, 0, 2, 3], texture: None });

        let k = sh / 900.0;
        let font = self.fonts.font.as_ref();
        hud::logo(font, self.fonts.title_font.as_ref(), 44.0 * k, sh - 54.0 * k, 2.0 * k);
        let mut y = sh - 58.0 * k;
        for (i, l) in lines.iter().enumerate().rev() {
            let l = if font.is_some() { l.to_string() } else { hud::ascii(l) };
            let size = if i == 0 { 30.0 * k } else { 22.0 * k };
            let w = measure_text(&l, font, size as u16, 1.0).width;
            hud::glow_text(&l, sw - w - 48.0 * k, y, size, if i == 0 { hud::CYAN } else { hud::LAVENDER }, font);
            y -= size * 1.5;
        }
        next_frame().await;
    }
}

struct Game {
    world: World,
    hud: hud::Hud,
    renderer: Renderer,
    models: Vec<GpuMesh>,
    /// additive light per vehicle kind (beams, tail glow, underglow)
    glow_models: Vec<GpuMesh>,
    person: GpuMesh,
    /// shadows, propeller, afterburner and tractor beam of the aircraft
    aircraft: aircraft::Meshes,
    vehicles: Vec<Vehicle>,
    foot: Option<Foot>,
    cam: Cam,
    show_map: bool,
    map_zoom: f32,
    map_pan: Vec2,
    show_help: bool,
    msg: Option<(String, f32)>,
    last_mouse: Vec2,
    fps: f32,
    /// time of day in hours (0..24)
    clock: f32,
    /// the date (the seasons) and the weather
    calendar: Calendar,
    weather: Weather,
    /// the season and weather settings last applied (they change in the menu, and with L and K)
    applied: (Option<Season>, Option<weather::Kind>),
    /// how fast the camera moves (the rain streaks past it), and where it was last frame
    cam_vel: Vec3,
    last_eye: Option<Vec3>,
    /// time of day stands still (P)
    time_paused: bool,
    /// the player is in the Mielno resort (for the welcome message)
    in_resort: bool,
    /// test/demo inputs from the command line
    auto: (f32, f32),
    auto_beam: bool,
    settings: Settings,
    /// the pause menu (Esc); the game stands still while it is open
    menu: menu::Menu,
}

impl Game {
    fn player_idx(&self) -> Option<usize> {
        self.vehicles.iter().position(|v| v.is_player)
    }

    /// Height of the player's feet or wheels.
    fn player_y(&self) -> f32 {
        if let Some(f) = &self.foot {
            return f.y;
        }
        self.player_idx().map(|i| self.vehicles[i].y).unwrap_or(0.0)
    }

    fn player_pos(&self) -> (Vec2, f32) {
        if let Some(f) = &self.foot {
            return (f.pos, f.heading);
        }
        match self.player_idx() {
            Some(i) => (self.vehicles[i].pos, self.vehicles[i].heading),
            None => (Vec2::ZERO, 0.0),
        }
    }

    fn message(&mut self, s: impl Into<String>) {
        self.msg = Some((s.into(), 3.0));
    }

    fn teleport(&mut self, k: usize) {
        let (name, lat, lon) = LANDMARKS[k];
        self.teleport_to(name, osm::project(lat, lon));
    }

    /// Moves the player to the road node nearest to `p`.
    fn teleport_to(&mut self, name: &str, p: Vec2) {
        let Some(n) = self.world.nearest_node(p) else { return };
        let node = &self.world.nodes[n as usize];
        let pos = node.pos;
        // drive off along the road that heads most towards the landmark, so it is in view
        let to_target = (p - pos).normalize_or_zero();
        let edge = node.edges.iter().max_by(|a, b| {
            let score = |e: &&world::Edge| (self.world.nodes[e.to as usize].pos - pos).normalize_or_zero().dot(to_target);
            score(a).total_cmp(&score(b))
        });
        let heading = edge.map(|e| {
            let d = self.world.nodes[e.to as usize].pos - pos;
            d.y.atan2(d.x)
        }).unwrap_or(0.0);
        let lane = edge.map(|e| e.lane).unwrap_or(0.0);
        let right = Vec2::new(-heading.sin(), heading.cos());
        let y = self.world.ground_y(pos + right * lane, node.y);
        // clear traffic near the destination
        self.vehicles.retain(|v| v.is_player || v.pos.distance(pos) > 15.0);
        if let Some(f) = self.foot.as_mut() {
            f.pos = pos + right * lane;
            f.y = y;
            f.heading = heading;
        } else if let Some(i) = self.player_idx() {
            let v = &mut self.vehicles[i];
            v.pos = pos + right * lane;
            v.y = y;
            v.vy = 0.0;
            v.heading = heading;
            v.vel = Vec2::ZERO;
            v.steer = 0.0;
            if let Some(fl) = v.flight.as_mut() {
                fl.ground();
            }
        }
        self.cam.yaw = heading;
        self.message(format!("Teleport: {name}"));
    }

    fn toggle_vehicle(&mut self) {
        if let Some(f) = self.foot.take() {
            // enter nearest vehicle
            let best = self
                .vehicles
                .iter()
                .enumerate()
                .filter(|(_, v)| v.alt() < aircraft::AIRBORNE && (v.y - f.y).abs() < 2.5)
                .map(|(i, v)| (i, v.pos.distance(f.pos) - v.kind.spec().length * 0.5))
                .filter(|(_, d)| *d < 3.5)
                .min_by(|a, b| a.1.partial_cmp(&b.1).unwrap());
            match best {
                Some((i, _)) => {
                    let v = &mut self.vehicles[i];
                    let stolen = v.ai.is_some();
                    v.ai = None;
                    v.is_player = true;
                    v.steer = 0.0;
                    let name = v.kind.spec().name;
                    self.cam.yaw = v.heading;
                    self.message(if stolen { format!("You took a {name}") } else { format!("Entered: {name}") });
                }
                None => {
                    self.foot = Some(f);
                    self.message("No vehicle nearby");
                }
            }
        } else if let Some(i) = self.player_idx() {
            let v = &mut self.vehicles[i];
            if v.alt() > 0.5 {
                self.message("Land first to get out!");
                return;
            }
            if v.speed().abs() > 6.0 {
                self.message("Slow down to get out!");
                return;
            }
            if let Some(fl) = v.flight.as_mut() {
                fl.throttle = 0.0;
                fl.beam = 0.0;
            }
            v.is_player = false;
            v.parked_time = 0.0;
            let fwd = forward(v.heading);
            let right = Vec2::new(-fwd.y, fwd.x);
            let mut pos = v.pos - right * (v.kind.spec().width * 0.5 + 0.7);
            let y = v.y;
            self.world.collide_circle(&mut pos, 0.35, y + 0.5);
            let y = self.world.ground_y(pos, y);
            self.foot = Some(Foot { pos, y, heading: v.heading, phase: 0.0 });
        }
    }

    fn update(&mut self, dt: f32) {
        self.handle_toggles();
        self.advance_clock(dt);
        self.greet_resort();
        self.handle_spawn_keys();
        self.handle_mouse(dt);
        let arrows = Arrows::read();
        self.walk(arrows, dt);
        self.move_vehicles(arrows, dt);
        self.tractor_beam(dt);
        self.drive_traffic(dt);
        self.collide_vehicles();
        self.manage_traffic();
        if let Some((_, t)) = self.msg.as_mut() {
            *t -= dt;
            if *t <= 0.0 {
                self.msg = None;
            }
        }
    }

    /// Map, help, camera mode, getting in and out, teleports.
    fn handle_toggles(&mut self) {
        if is_key_pressed(KeyCode::M) {
            self.show_map = !self.show_map;
            self.map_pan = Vec2::ZERO;
        }
        if is_key_pressed(KeyCode::H) || is_key_pressed(KeyCode::F1) {
            self.show_help = !self.show_help;
        }
        if is_key_pressed(KeyCode::V) || is_key_pressed(KeyCode::C) {
            self.cam.mode = match self.cam.mode {
                CamMode::Chase => CamMode::Far,
                CamMode::Far => CamMode::Hood,
                CamMode::Hood => CamMode::Top,
                CamMode::Top => CamMode::Chase,
            };
        }
        if is_key_pressed(KeyCode::F) || is_key_pressed(KeyCode::Enter) {
            self.toggle_vehicle();
        }
        if is_key_pressed(KeyCode::K) {
            self.settings.step_weather(1, true);
            self.settings.save();
            self.message(match self.settings.weather {
                Some(k) => format!("Weather: {} (K: next)", k.name().to_lowercase()),
                None => "The weather changes by itself (K: next)".to_string(),
            });
        }
        if is_key_pressed(KeyCode::L) {
            self.settings.step_season(1, true);
            self.settings.save();
            self.message(match self.settings.season {
                Some(s) => format!("Season: {} (L: next)", s.name().to_lowercase()),
                None => format!("The year runs on: {}, {} (L: next)", self.calendar.season().name().to_lowercase(), self.calendar.date_text()),
            });
        }
        let keys = [KeyCode::Key1, KeyCode::Key2, KeyCode::Key3, KeyCode::Key4, KeyCode::Key5, KeyCode::Key6, KeyCode::Key7, KeyCode::Key8, KeyCode::Key9, KeyCode::Key0];
        for (k, key) in keys.iter().enumerate() {
            if is_key_pressed(*key) {
                self.teleport(k);
            }
        }
    }

    /// Time of day (P: pause, hold T: fast-forward, also while paused).
    fn advance_clock(&mut self, dt: f32) {
        if is_key_pressed(KeyCode::P) {
            self.time_paused = !self.time_paused;
            self.message(if self.time_paused { "Time paused (P to resume)" } else { "Time resumed" });
        }
        let rate = daynight::MINUTES_PER_SECOND
            * if is_key_down(KeyCode::T) { daynight::FAST_FORWARD } else if self.time_paused { 0.0 } else { 1.0 };
        let minutes = dt * rate;
        self.clock = (self.clock + minutes / 60.0).rem_euclid(24.0);
        // the seasons and the weather go with the clock (lightning and falling rain with real time)
        self.calendar.advance(minutes / 60.0);
        self.weather.update(minutes, dt, &self.calendar, self.clock);
    }

    /// Applies season and weather settings changed in the menu or with L and K.
    fn apply_settings(&mut self) {
        let (season, weather) = (self.settings.season, self.settings.weather);
        if season != self.applied.0 {
            self.calendar.hold(season);
            // a jump to another season brings its ground with it (snow, frozen lakes)
            if season.is_some() {
                self.weather.settle_ground(&self.calendar, self.clock);
            }
        }
        if weather != self.applied.1 {
            self.weather.hold(weather);
        }
        self.applied = (season, weather);
    }

    /// A message when the player arrives in the resort.
    fn greet_resort(&mut self) {
        let resort = mielno::zone(self.player_pos().0);
        if resort > 0.6 && !self.in_resort {
            self.in_resort = true;
            self.message("Witamy w Mielnie! Między dwoma wodami");
        } else if resort < 0.3 {
            self.in_resort = false;
        }
    }

    /// R: back to the road, N: the car menu, J: the aircraft menu.
    fn handle_spawn_keys(&mut self) {
        if is_key_pressed(KeyCode::R)
            && let Some(i) = self.player_idx()
            && self.reset_to_road(i)
        {
            self.message("Vehicle reset to the nearest road");
        }
        if is_key_pressed(KeyCode::N) {
            self.menu.open_spawn(Fleet::Cars);
        }
        if is_key_pressed(KeyCode::J) {
            self.menu.open_spawn(Fleet::Aircraft);
        }
    }

    /// Parks the vehicle picked in a spawn menu in front of the player.
    fn spawn_picked(&mut self, kind: Kind) {
        self.spawn_in_front(kind, 6.0 + kind.spec().length * 0.6);
        let hint = if kind.flies() { "F to get in, H for controls" } else { "F to get in" };
        self.message(format!("A {} appeared in front of you ({hint})", kind.spec().name.to_lowercase()));
    }

    /// The tractor beam of the player's saucer: hold E to lift cars into the hold, Q drops one.
    fn tractor_beam(&mut self, dt: f32) {
        let Some(i) = self.player_idx().filter(|&i| self.foot.is_none() && self.vehicles[i].kind == Kind::Saucer) else { return };
        let on = is_key_down(KeyCode::E) || self.auto_beam;
        let taken = aircraft::tractor_beam(&mut self.vehicles, i, on, dt);
        let hold = self.player_idx().and_then(|i| self.vehicles[i].flight.as_ref()).map_or(0, |f| f.hold.len());
        if let Some(name) = taken.last() {
            self.message(format!("Beamed up a {}! ({hold} in the hold, Q to drop)", name.to_lowercase()));
        }
        if is_key_pressed(KeyCode::Q)
            && let Some(i) = self.player_idx()
        {
            match aircraft::drop_cargo(&mut self.vehicles, i) {
                Ok(name) => self.message(format!("Dropped a {}", name.to_lowercase())),
                Err(why) => self.message(why),
            }
        }
    }

    /// Mouse: camera orbit and zoom, or map pan and zoom.
    fn handle_mouse(&mut self, dt: f32) {
        let mouse = Vec2::from(mouse_position());
        let md = mouse - self.last_mouse;
        self.last_mouse = mouse;
        let wheel = mouse_wheel().1;
        if self.show_map {
            if wheel != 0.0 {
                self.map_zoom = (self.map_zoom * if wheel > 0.0 { 1.2 } else { 1.0 / 1.2 }).clamp(0.8, 48.0);
            }
            if is_mouse_button_down(MouseButton::Left) {
                let base = screen_height().min(screen_width()) * 0.95;
                let px_per_m = base / self.hud.map_size * self.map_zoom;
                self.map_pan -= md / px_per_m;
            }
        } else {
            if wheel != 0.0 {
                self.cam.zoom = (self.cam.zoom * if wheel > 0.0 { 0.88 } else { 1.0 / 0.88 }).clamp(0.4, 4.0);
            }
            if is_mouse_button_down(MouseButton::Right) || is_mouse_button_down(MouseButton::Left) {
                self.cam.orbit += md.x * 0.006;
                self.cam.pitch = (self.cam.pitch + md.y * 0.004).clamp(-0.25, 1.2);
            } else {
                self.cam.orbit = lerp_angle(self.cam.orbit, 0.0, (1.5 * dt).min(1.0));
            }
        }
    }

    /// The player on foot.
    fn walk(&mut self, arrows: Arrows, dt: f32) {
        let Arrows { left, right, up, down } = arrows;
        if let Some(f) = self.foot.as_mut() {
            let speed = if is_key_down(KeyCode::LeftShift) { 8.0 } else { 4.2 };
            let turn = (right as i32 - left as i32) as f32;
            f.heading += turn * 2.8 * dt;
            let mv = (up as i32 - down as i32) as f32;
            f.pos += forward(f.heading) * mv * speed * dt * if mv < 0.0 { 0.6 } else { 1.0 };
            if mv != 0.0 {
                f.phase += dt * speed * 2.2;
            }
            self.world.collide_circle(&mut f.pos, 0.35, f.y + 0.5);
            f.y = self.world.ground_y(f.pos, f.y);
            // push away from vehicles
            for v in self.vehicles.iter().filter(|v| v.alt() < aircraft::AIRBORNE && (v.y - f.y).abs() < 2.5) {
                for c in v.circles() {
                    let d = f.pos - c;
                    let r = v.radius() + 0.35;
                    if d.length_squared() < r * r && d.length_squared() > 1e-6 {
                        f.pos = c + d.normalize() * r;
                    }
                }
            }
        }
    }

    /// Physics of the player's vehicle and the free (parked) cars and planes.
    fn move_vehicles(&mut self, arrows: Arrows, dt: f32) {
        let Arrows { left, right, up, down } = arrows;
        let inp = Input {
            throttle: (up as i32 as f32).max(self.auto.0),
            brake: down as i32 as f32,
            steer: ((right as i32 - left as i32) as f32 + self.auto.1).clamp(-1.0, 1.0),
            handbrake: is_key_down(KeyCode::Space),
        };
        let idle = Input { throttle: 0.0, brake: 0.0, steer: 0.0, handbrake: false };
        // planes: W / S throttle, A / D bank, Space or Down pull up, Shift or Up push the nose down
        let key = |k| is_key_down(k) as i32 as f32;
        let fly = FlyInput {
            throttle: (key(KeyCode::W) - key(KeyCode::S) + self.auto.0).clamp(-1.0, 1.0),
            pitch: (key(KeyCode::Space).max(key(KeyCode::Down)) - key(KeyCode::LeftShift).max(key(KeyCode::RightShift)).max(key(KeyCode::Up))),
            roll: ((right as i32 - left as i32) as f32 + self.auto.1).clamp(-1.0, 1.0),
            brake: is_key_down(KeyCode::S),
        };
        let fly_idle = FlyInput { throttle: 0.0, pitch: 0.0, roll: 0.0, brake: true };
        // saucers: W / S or Up / Down forward / back, A / D turn, Space up, Shift down
        let hover = HoverInput {
            forward: ((up as i32 - down as i32) as f32 + self.auto.0).clamp(-1.0, 1.0),
            turn: inp.steer,
            lift: key(KeyCode::Space) - key(KeyCode::LeftShift).max(key(KeyCode::RightShift)),
        };
        let hover_idle = HoverInput { forward: 0.0, turn: 0.0, lift: 0.0 };

        // wet and snowy roads are slippery
        let traction = self.weather.traction();
        let mut event = FlyEvent::None;
        let mut crashed = None;
        for (k, v) in self.vehicles.iter_mut().enumerate().filter(|(_, v)| v.ai.is_none()) {
            if v.lifted {
                // held by a tractor beam (which lets go of it unless it is still caught)
                v.lifted = false;
                continue;
            }
            let steps = ((v.vel.length() * dt / 0.25).ceil() as usize).clamp(1, 10);
            if v.kind == Kind::Saucer {
                let i = if v.is_player { &hover } else { &hover_idle };
                for _ in 0..steps {
                    let e = v.hover(i, dt / steps as f32, &self.world);
                    if v.is_player && e != FlyEvent::None {
                        event = e;
                    }
                }
            } else if v.flight.is_some() {
                let i = if v.is_player { &fly } else { &fly_idle };
                for _ in 0..steps {
                    let e = v.fly(i, dt / steps as f32, &self.world);
                    if e == FlyEvent::Crash {
                        crashed = Some(k);
                    }
                    if v.is_player && e != FlyEvent::None {
                        event = e;
                    }
                    if e == FlyEvent::Crash {
                        break;
                    }
                }
            } else {
                let i = if v.is_player { &inp } else { &idle };
                for _ in 0..steps {
                    v.physics(i, dt / steps as f32, &self.world, traction);
                }
            }
            if !v.is_player {
                v.parked_time += dt;
            }
        }
        if let Some(k) = crashed {
            self.reset_to_road(k);
        }
        match event {
            FlyEvent::HardLanding => self.message("Hard landing!"),
            FlyEvent::HitWall => self.message("Crashed into a building!"),
            FlyEvent::Crash => self.message("Crash! The aircraft was towed to the nearest road"),
            _ => {}
        }
    }

    /// AI traffic: each car follows its route and stops for what is in front of it.
    fn drive_traffic(&mut self, dt: f32) {
        let snapshot: Vec<(Vec2, Vec2, bool, f32)> = self.vehicles.iter().map(|v| (v.pos, forward(v.heading), v.alt() < aircraft::AIRBORNE, v.y)).collect();
        let foot_pos = self.foot.as_ref().map(|f| (f.pos, f.y));
        // slower in the rain, the snow and the fog
        let caution = self.weather.caution();
        for i in 0..self.vehicles.len() {
            if self.vehicles[i].ai.is_none() {
                continue;
            }
            let v = &self.vehicles[i];
            let fwd = forward(v.heading);
            let right = Vec2::new(-fwd.y, fwd.x);
            let spd = v.ai.as_ref().map(|a| a.speed).unwrap_or(0.0);
            let look = 6.0 + v.kind.spec().length * 0.5 + spd * 1.1;
            let mut blocked = false;
            let vy = v.y;
            let mut check = |p: Vec2, y: f32, other_fwd: Option<Vec2>| {
                // (not what is on a bridge above or a road below)
                if (y - vy).abs() > 2.5 {
                    return;
                }
                let rel = p - v.pos;
                let along = rel.dot(fwd);
                let lat = rel.dot(right).abs();
                if along > 0.5 && along < look && lat < 2.3 {
                    // ignore oncoming traffic that is already beside us
                    if let Some(of) = other_fwd
                        && of.dot(fwd) < -0.5 && lat > 1.6
                    {
                        return;
                    }
                    blocked = true;
                }
            };
            for (j, (p, f, grounded, y)) in snapshot.iter().enumerate() {
                if j != i && *grounded {
                    check(*p, *y, Some(*f));
                }
            }
            if let Some((fp, fy)) = foot_pos {
                check(fp, fy, None);
            }
            self.vehicles[i].ai_step(dt, &self.world, blocked, caution);
        }
    }

    /// Vehicles push each other apart (AI cars are not pushed, unless hit hard).
    fn collide_vehicles(&mut self) {
        let n = self.vehicles.len();
        for i in 0..n {
            for j in (i + 1)..n {
                let (a_ai, b_ai) = (self.vehicles[i].ai.is_some(), self.vehicles[j].ai.is_some());
                if a_ai && b_ai {
                    continue;
                }
                if self.vehicles[i].alt() >= aircraft::AIRBORNE || self.vehicles[j].alt() >= aircraft::AIRBORNE {
                    continue;
                }
                if self.vehicles[i].pos.distance_squared(self.vehicles[j].pos) > 225.0 || (self.vehicles[i].y - self.vehicles[j].y).abs() > 2.5 {
                    continue;
                }
                let (ci, cj) = (self.vehicles[i].circles(), self.vehicles[j].circles());
                let r = self.vehicles[i].radius() + self.vehicles[j].radius();
                let mut push = Vec2::ZERO;
                for a in ci {
                    for b in cj {
                        let d = a - b;
                        let l = d.length();
                        if l < r && l > 1e-4 {
                            push += d / l * (r - l);
                        }
                    }
                }
                if push == Vec2::ZERO {
                    continue;
                }
                let nrm = push.normalize();
                let rel_v = self.vehicles[i].vel - self.vehicles[j].vel;
                let impact = -rel_v.dot(nrm);
                // a hard hit knocks AI cars out of traffic
                for k in [i, j] {
                    if self.vehicles[k].ai.is_some() && impact > 6.0 {
                        let v = &mut self.vehicles[k];
                        v.ai = None;
                        v.parked_time = 0.0;
                    }
                }
                let (mi, mj) = (
                    if self.vehicles[i].ai.is_some() { 0.0 } else { 1.0 / self.vehicles[i].kind.mass() },
                    if self.vehicles[j].ai.is_some() { 0.0 } else { 1.0 / self.vehicles[j].kind.mass() },
                );
                let tot = mi + mj;
                if tot == 0.0 {
                    continue;
                }
                let sep = push.length().min(1.0);
                self.vehicles[i].pos += nrm * sep * (mi / tot);
                self.vehicles[j].pos -= nrm * sep * (mj / tot);
                if impact > 0.0 {
                    let jimp = impact * 1.25 / tot;
                    self.vehicles[i].vel += nrm * jimp * mi;
                    self.vehicles[j].vel -= nrm * jimp * mj;
                }
            }
        }
    }

    /// Removes vehicles far from the player and spawns traffic around them.
    fn manage_traffic(&mut self) {
        let (pp, _) = self.player_pos();
        self.vehicles.retain(|v| {
            if v.is_player {
                return true;
            }
            let d = v.pos.distance(pp);
            if v.ai.is_some() { d < DESPAWN } else { d < 700.0 && v.parked_time < 600.0 }
        });
        let ai_count = self.vehicles.iter().filter(|v| v.ai.is_some()).count();
        if ai_count < TRAFFIC_TARGET {
            let initial = ai_count < TRAFFIC_TARGET / 3;
            for _ in 0..if initial { 8 } else { 1 } {
                self.spawn_traffic(pp, if initial { 25.0 } else { SPAWN_MIN });
            }
        }
    }

    /// Parks a new vehicle `dist` metres in front of the player.
    fn spawn_in_front(&mut self, kind: Kind, dist: f32) {
        let (p, h) = self.player_pos();
        let color = vehicle::random_color(kind);
        let pos = p + forward(h) * dist;
        let y = self.world.ground_y(pos, self.player_y());
        self.vehicles.push(Vehicle::new(kind, pos, y, h, color, car::random_glow()));
    }

    /// Puts vehicle `i` back on the nearest road node, stopped (and landed).
    fn reset_to_road(&mut self, i: usize) -> bool {
        let Some(n) = self.world.nearest_node(self.vehicles[i].pos) else { return false };
        let node = &self.world.nodes[n as usize];
        let v = &mut self.vehicles[i];
        v.pos = node.pos;
        v.y = node.y;
        v.vy = 0.0;
        v.vel = Vec2::ZERO;
        if let Some(e) = node.edges.first() {
            let d = self.world.nodes[e.to as usize].pos - node.pos;
            v.heading = d.y.atan2(d.x);
        }
        if let Some(f) = v.flight.as_mut() {
            f.ground();
        }
        true
    }

    fn spawn_traffic(&mut self, around: Vec2, min_d: f32) {
        let w = &self.world;
        let mut cands = Vec::new();
        w.dedge_grid.query(around - Vec2::splat(SPAWN_MAX), around + Vec2::splat(SPAWN_MAX), |i| {
            let (from, e) = w.dedges[i as usize];
            let a = w.nodes[from as usize].pos;
            let d = a.distance(around);
            if d > min_d && d < SPAWN_MAX {
                cands.push((from, e));
            }
        });
        if cands.is_empty() {
            return;
        }
        let (from, e) = cands[macroquad::rand::gen_range(0, cands.len())];
        let a = w.nodes[from as usize].pos;
        let edge = &w.nodes[from as usize].edges[e as usize];
        let b = w.nodes[edge.to as usize].pos;
        let d = (b - a).normalize_or_zero();
        let pos = a + Vec2::new(-d.y, d.x) * edge.lane;
        if self.vehicles.iter().any(|v| v.pos.distance(pos) < 14.0) {
            return;
        }
        let kind = car::random_kind();
        let speed = edge.speed * 0.6;
        let y = w.ground_y(pos, w.nodes[from as usize].y);
        let mut v = Vehicle::new(kind, pos, y, d.y.atan2(d.x), vehicle::random_color(kind), car::random_glow());
        v.ai = Some(car::Ai { from, edge: e, next: None, s: 0.0, speed, stuck: 0.0 });
        self.vehicles.push(v);
    }

    /// Returns the eye, the target and the up direction.
    fn update_camera(&mut self, dt: f32) -> (Vec3, Vec3, Vec3) {
        let (p, h, len, speed) = if let Some(f) = &self.foot {
            (f.pos, f.heading, 1.0, 0.0)
        } else if let Some(i) = self.player_idx() {
            let v = &self.vehicles[i];
            (v.pos, v.heading, v.kind.spec().length, v.speed())
        } else {
            (Vec2::ZERO, 0.0, 4.0, 0.0)
        };
        let py = self.player_y();
        // in an aircraft: its model transform, cockpit and pitch (a saucer's lean is not followed)
        let plane = self.foot.is_none().then(|| self.player_idx()).flatten().and_then(|i| {
            let v = &self.vehicles[i];
            let pitch = |f: &aircraft::Flight| if v.kind == Kind::Saucer { 0.0 } else { f.pitch };
            v.flight.as_ref().map(|f| (v.transform(), v.kind.cockpit(), pitch(f)))
        });
        let fpitch = plane.map(|(_, _, p)| p).unwrap_or(0.0);
        // follow heading (reverse: keep looking forward)
        let follow = if self.foot.is_some() { 5.0 } else if speed.abs() > 0.5 { 3.5 } else { 1.0 };
        self.cam.yaw = lerp_angle(self.cam.yaw, h, (follow * dt).min(1.0));
        let yaw = self.cam.yaw + self.cam.orbit;
        let f3 = Vec3::new(yaw.cos(), 0.0, yaw.sin());
        let base = Vec3::new(p.x, py, p.y);
        // a flying plane drags the eye along before smoothing (so it does not trail far behind)
        if plane.is_some() {
            self.cam.eye += base - self.cam.base;
        }
        self.cam.base = base;
        // chase cameras tilt with the plane's climb or dive
        let pp = fpitch * 0.85;
        let fd = Vec3::new(yaw.cos() * pp.cos(), pp.sin(), yaw.sin() * pp.cos());
        let z = self.cam.zoom;
        let mut up = Vec3::Y;
        let (eye, target) = match self.cam.mode {
            CamMode::Chase | CamMode::Far => {
                let (dist, height) = if self.foot.is_some() {
                    (4.5, 1.6)
                } else if self.cam.mode == CamMode::Chase {
                    (3.8 + len * 1.15, 1.9 + len * 0.18)
                } else {
                    (9.0 + len * 1.6, 4.5 + len * 0.3)
                };
                let dist = dist * z;
                let pitch = self.cam.pitch;
                let eye = base - fd * dist * pitch.cos() + Vec3::Y * (height + dist * pitch.sin().max(0.0) * 0.9);
                let tgt = base + Vec3::Y * (if self.foot.is_some() { 1.6 } else { 1.3 }) + fd * 2.0;
                (eye, tgt)
            }
            CamMode::Hood if plane.is_some() => {
                // cockpit: above the cowling, looking along the nose; the horizon rolls
                let (m, cockpit, _) = plane.unwrap();
                let eye = m.transform_point3(cockpit);
                let look = m.transform_vector3(Vec3::new(self.cam.orbit.cos(), -0.03, self.cam.orbit.sin()));
                up = m.transform_vector3(Vec3::Y);
                (eye, eye + look * 10.0)
            }
            CamMode::Hood => {
                let ff = Vec3::new(h.cos(), 0.0, h.sin());
                let eye = base + ff * (len * 0.1) + Vec3::Y * if self.foot.is_some() { 1.7 } else { 1.35 };
                (eye, eye + Vec3::new(yaw.cos(), -0.05, yaw.sin()) * 10.0)
            }
            CamMode::Top => {
                let eye = base + Vec3::Y * 140.0 * z - f3 * 40.0 * z;
                (eye, base)
            }
        };
        // smooth eye a little (not in hood mode)
        let eye = if self.cam.mode == CamMode::Hood { eye } else { self.cam.eye.lerp(eye, (12.0 * dt).min(1.0)) };
        // above the ground (and when following on foot or by car, not under the deck it is on)
        let floor = terrain::height(Vec2::new(eye.x, eye.z)).max(if plane.is_some() { f32::MIN } else { py - 0.5 }) + 0.6;
        let eye = if eye.y < floor { Vec3::new(eye.x, floor, eye.z) } else { eye };
        // keep the camera out of buildings
        // (the check is 2D, so skip it when the camera is high above most roofs)
        let eye = if matches!(self.cam.mode, CamMode::Chase | CamMode::Far) && eye.y - terrain::height(Vec2::new(eye.x, eye.z)) < 14.0 {
            let t2 = Vec2::new(target.x, target.z);
            let e2 = Vec2::new(eye.x, eye.z);
            let dir = e2 - t2;
            let len = dir.length();
            if len > 0.5 {
                let probe = t2 + dir / len * (len + 0.6);
                let f = self.world.raycast(t2, probe);
                if f < 1.0 {
                    let d = ((len + 0.6) * f - 0.6).max(0.3);
                    let p = t2 + dir / len * d;
                    Vec3::new(p.x, eye.y, p.y)
                } else {
                    eye
                }
            } else {
                eye
            }
        } else {
            eye
        };
        self.cam.eye = eye;
        (eye, target, up)
    }

    fn draw_world(&mut self, eye: Vec3, target: Vec3, up: Vec3) {
        let player = self.player_idx().filter(|_| self.foot.is_none());
        let r = &mut self.renderer;
        r.set_time_of_day(self.clock, self.calendar.declination());
        // the colours of the season, then the weather's sky, light and ground
        self.calendar.apply(&mut r.env);
        self.weather.apply(&mut r.env);
        (r.sky_clouds, r.sky_bolt) = self.weather.sky();
        // Mielno has a mood of its own: golden, saturated, warmer sunsets
        mielno::mood(&mut r.env, mielno::zone(Vec2::new(eye.x, eye.z)));
        r.fog_color = [r.env.sky_hor[0], r.env.sky_hor[1], r.env.sky_hor[2]];
        // the render distance from the settings at street level, much further from up high;
        // fog, rain and snow close it in
        let e2 = Vec2::new(eye.x, eye.z);
        r.cam_ground = terrain::height(e2);
        let h = (eye.y - r.cam_ground - 20.0).max(0.0);
        let dist = self.settings.render_distance;
        let vis = self.weather.visibility();
        r.fog_start = (dist * 0.2 + h * 1.5) * vis;
        r.fog_end = (dist + h * 5.0).min(dist.max(6000.0)) * vis;

        // Near clip plane as far out as the free space below the camera allows. The ground is
        // made of layers a few centimetres apart, which a near plane at 0.8 m can only keep
        // apart for a few hundred metres (they flicker beyond); from up high that is all of it.
        // 0.5 keeps everything in the view frustum that is at least 2 x near away behind it.
        let free = eye.y - terrain::highest_near(e2, 600.0) - self.world.skyline.tallest_near(e2, 600.0) - 4.0;
        let mut near = (0.5 * free.min(600.0)).max(0.8);
        // The player's vehicle may be closer than that: then it gets a pass of its own.
        let mut overlay = None;
        if let Some(i) = player.filter(|_| near > 0.8) {
            let v = &self.vehicles[i];
            let d = eye.distance(Vec3::new(v.pos.x, v.y + 1.5, v.pos.y));
            let reach = v.kind.spec().length.max(10.4) * 0.5 + 1.0;
            if d + reach < near {
                overlay = Some(i);
            } else {
                near = near.min(d - reach).max(0.8);
            }
        }
        let far = (r.fog_end * 1.3 + eye.y).max(3000.0);
        clear_background(Color::new(r.fog_color[0], r.fog_color[1], r.fog_color[2], 1.0));
        let aspect = screen_width() / screen_height().max(1.0);
        let fov = 62f32.to_radians();
        r.time = get_time() as f32;
        // rain and snow falling around the camera
        let precip = self.weather.precip(eye, self.cam_vel, &r.env, (get_time() % 1000.0) as f32);

        // Depth in two parts, the far one drawn first and the near one over it on a cleared depth
        // buffer. One range from a near plane at 0.8 m leaves 24 bits of depth a step of
        // d² / (near * 2^24): 0.1 mm at 30 m, but 7 cm at 1 km, so layers of the ground a centimetre
        // apart flicker beyond a few hundred metres. Split where both parts are as fine at their
        // far end as each other (the near one at the split, the far one at the fog's end): with
        // 1100 m of fog that is ~100 m, and both steps under a millimetre.
        let fog_end = r.fog_end;
        let split = (near * fog_end * fog_end).cbrt();
        let parts: &[(f32, f32)] = if split > near * 8.0 && split < fog_end * 0.7 { &[(split, far), (near, split)] } else { &[(near, far)] };
        for (k, &(n, f)) in parts.iter().enumerate() {
            // opaque geometry of the far part from a little before the split, so that no crack
            // opens between the parts; the additive lights exactly from it (else counted twice)
            let overlap = if k + 1 < parts.len() { 0.97 } else { 1.0 };
            self.renderer.set_camera(eye, target, up, fov, aspect, n * overlap, f);
            if k == 0 {
                self.renderer.begin();
            } else {
                self.renderer.begin_overlay();
            }
            self.draw_opaque(overlay);
            if overlap != 1.0 {
                self.renderer.set_camera(eye, target, up, fov, aspect, n, f);
            }
            self.renderer.begin_glow();
            self.draw_glow(overlay);
            // (the rain is all near: in the near part, over the lights)
            if k + 1 == parts.len() {
                for p in &precip {
                    self.renderer.draw_precip(p);
                }
            }
            self.renderer.end();
        }

        // the player's vehicle, nearer than the scene's near plane: over the finished scene
        // (nothing of the scene lies between it and the camera) with a depth range of its own
        if let Some(i) = overlay {
            self.renderer.set_camera(eye, target, up, fov, aspect, 0.3, near * 2.0 + 100.0);
            let r = &self.renderer;
            let v = &self.vehicles[i];
            r.begin_overlay();
            r.set_surface(Surface::Vehicle);
            self.draw_vehicle(v);
            r.set_surface(Surface::World);
            r.begin_glow();
            self.draw_vehicle_glow(v);
            r.end();
        }
    }

    /// The opaque scene (all but vehicle `overlay`), for the renderer's camera.
    fn draw_opaque(&self, overlay: Option<usize>) {
        let r = &self.renderer;
        let e2 = Vec2::new(r.cam_pos.x, r.cam_pos.z);
        for g in &self.world.ground {
            if r.visible(g.min, g.max) {
                r.draw(g, Mat4::IDENTITY, [1.0; 3]);
            }
        }
        if let Some(sea) = &self.world.sea {
            r.set_surface(Surface::Sea);
            r.draw(sea, Mat4::IDENTITY, [1.0; 3]);
            r.set_surface(Surface::World);
        }
        for c in &self.world.chunks {
            if r.visible(c.min, c.max) {
                r.draw(c, Mat4::IDENTITY, [1.0; 3]);
            }
        }
        // vehicles, their shadows and the player stay clean of snow
        r.set_surface(Surface::Vehicle);
        for (k, v) in self.vehicles.iter().enumerate() {
            if v.pos.distance(e2) > r.fog_end {
                continue;
            }
            self.aircraft.draw_shadow(r, &self.world, v);
            if overlay != Some(k) {
                self.draw_vehicle(v);
            }
        }
        if let Some(f) = &self.foot {
            let bob = (f.phase).sin().abs() * 0.06;
            let m = Mat4::from_rotation_translation(Quat::from_rotation_y(-f.heading), Vec3::new(f.pos.x, f.y + 0.3 + bob, f.pos.y));
            r.draw(&self.person, m, [1.0, 0.35, 0.62]);
        }
        r.set_surface(Surface::World);
    }

    /// Additive lights: lamp pools and halos, headlights, underglow (all but vehicle `overlay`).
    fn draw_glow(&self, overlay: Option<usize>) {
        let r = &self.renderer;
        let e2 = Vec2::new(r.cam_pos.x, r.cam_pos.z);
        for c in &self.world.glow {
            if r.visible(c.min, c.max) {
                r.draw(c, Mat4::IDENTITY, [1.0; 3]);
            }
        }
        for (k, v) in self.vehicles.iter().enumerate() {
            if v.pos.distance(e2) > r.fog_end {
                continue;
            }
            // (a beam reaches down into the scene, so it is drawn with it even from the overlay)
            self.aircraft.draw_beam(r, &self.world, v);
            if overlay != Some(k) {
                self.draw_vehicle_glow(v);
            }
        }
    }

    /// Lights of a vehicle, in the additive pass: lamps, underglow, a jet's afterburner.
    fn draw_vehicle_glow(&self, v: &Vehicle) {
        let r = &self.renderer;
        r.draw(&self.glow_models[v.kind.index()], v.body_transform(), v.glow);
        self.aircraft.draw_lights(r, v);
    }

    /// Body (and propeller) of a vehicle, in the opaque pass.
    fn draw_vehicle(&self, v: &Vehicle) {
        let r = &self.renderer;
        r.draw(&self.models[v.kind.index()], v.body_transform(), v.color);
        self.aircraft.draw_parts(r, v);
    }

    fn draw_hud(&mut self) {
        let (pp, ph) = self.player_pos();
        let player = hud::Pose { pos: pp, heading: ph };
        let others: Vec<(Vec2, Color)> = self
            .vehicles
            .iter()
            .filter(|v| !v.is_player)
            .map(|v| (v.pos, if v.ai.is_some() { Color::from_rgba(250, 250, 250, 255) } else { Color::from_rgba(90, 255, 170, 255) }))
            .collect();

        if self.show_map {
            self.hud.full_map(&self.renderer, &self.world, player, (self.map_zoom, self.map_pan), &others);
        } else {
            self.draw_play_hud(player, &others);
        }
        self.menu.draw(&mut self.hud, &self.settings);
        self.hud.end_frame();
    }

    /// Minimap, logo, clock, location, speed, messages and help: the HUD while playing.
    fn draw_play_hud(&mut self, player: hud::Pose, others: &[(Vec2, Color)]) {
        let (sw, sh) = (screen_width(), screen_height());
        let pp = player.pos;
        // minimap bottom-left
        let ms = (sh * 0.27).clamp(160.0, 300.0);
        self.hud.minimap(&self.renderer, (24.0, sh - ms - 24.0, ms), player, 260.0, others);

        hud::vignette();

        self.hud.logo(22.0, 92.0, 1.0);
        self.hud.neon(&format!("{:.0} FPS", self.fps), 26.0, 124.0, 16.0, hud::LAVENDER);
        self.hud.neon_right("H: help   M: map   Esc: menu", sw - 22.0, 34.0, 18.0, hud::CYAN);
        let clock = daynight::clock_text(self.clock);
        self.hud.neon_right(&clock, sw - 22.0, 76.0, 34.0, if self.time_paused { hud::LAVENDER } else { hud::PINK });
        // the date, the temperature and the weather under the clock
        let t = self.weather.temperature.round();
        let t = if t == 0.0 { 0.0 } else { t };
        let line = format!("{}   {t:.0}°C   {}", self.calendar.date_text(), self.weather.label());
        self.hud.neon_right(&line, sw - 22.0, 102.0, 18.0, hud::CYAN);
        if self.time_paused {
            self.hud.neon_right("paused", sw - 22.0, 124.0, 16.0, hud::LAVENDER);
        }
        let y = self.draw_location(pp, sw - 26.0, sh - 28.0);
        self.draw_speed(sw - 26.0, y);

        if let Some((m, t)) = &self.msg {
            let a = t.min(1.0);
            let w = self.hud.measure(m, 28.0);
            self.hud.neon(m, (sw - w) * 0.5, sh * 0.18, 28.0, Color::new(hud::SUNSET.r, hud::SUNSET.g, hud::SUNSET.b, a));
        }
        if self.show_help {
            self.draw_help();
        }
        self.hud.text("© OpenStreetMap contributors", 24.0 + ms + 14.0, sh - 26.0, 14.0, Color::from_rgba(220, 200, 240, 170));
    }

    /// District and street, right-aligned to `right` upwards from `y`. Returns the y above them.
    fn draw_location(&mut self, p: Vec2, right: f32, y: f32) -> f32 {
        let street = self.world.street_at(p).unwrap_or("").to_string();
        let district = match self.world.district_at(p) {
            Some((d, true)) => format!("{d}, Koszalin"),
            Some((d, false)) => d.to_string(),
            None => "Koszalin".to_string(),
        };
        let district_col = if mielno::in_resort(p) { hud::SUNSET } else { hud::CYAN };
        self.hud.neon_right(&district, right, y, 22.0, district_col);
        let mut y = y - 36.0;
        if !street.is_empty() {
            self.hud.neon_right(&street, right, y, 34.0, hud::PINK);
            y -= 46.0;
        }
        y
    }

    /// Speedometer and vehicle name (with altitude and throttle when flying), right-aligned.
    fn draw_speed(&mut self, right: f32, y: f32) {
        let Some(i) = self.player_idx() else {
            self.hud.neon_right("on foot - press F near a car to get in", right, y, 20.0, hud::LAVENDER);
            return;
        };
        let v = &self.vehicles[i];
        // planes show the airspeed
        let speed = v.flight.as_ref().map_or(v.speed(), |f| f.speed);
        self.hud.neon_right(&format!("{:.0}", (speed * 3.6).abs()), right - 70.0, y, 68.0, hud::CYAN);
        self.hud.neon("km/h", right - 58.0, y, 24.0, hud::PINK);
        self.hud.neon_right(v.kind.spec().name, right, y - 68.0, 18.0, hud::LAVENDER);
        let blink = (get_time() * 3.0).fract() < 0.6;
        match &v.flight {
            Some(f) if v.kind == Kind::Saucer => {
                let (alt, hold, beam) = (f.alt, f.hold.len(), f.beam > 0.5);
                self.hud.neon_right(&format!("ALT {alt:.0} m   HOLD {hold}"), right, y - 96.0, 22.0, hud::CYAN);
                if beam && blink {
                    self.hud.neon_right("TRACTOR BEAM", right, y - 128.0, 26.0, hud::PINK);
                }
            }
            Some(f) => {
                let (alt, throttle, stalling) = (f.alt, f.throttle, f.alt > 0.0 && f.speed < v.kind.aero().stall * 1.1);
                self.hud.neon_right(&format!("ALT {alt:.0} m   THR {:.0}%", throttle * 100.0), right, y - 96.0, 22.0, hud::CYAN);
                if stalling && blink {
                    self.hud.neon_right("STALL", right, y - 128.0, 26.0, hud::PINK);
                }
            }
            None => {}
        }
    }

    /// The controls, in a box in the middle of the screen.
    fn draw_help(&mut self) {
        const HEADINGS: [&str; 3] = ["CONTROLS", "FLYING", "FLYING SAUCER"];
        let lines = [
            "CONTROLS",
            "W / S, arrows   accelerate / brake, reverse",
            "A / D           steer",
            "Space           handbrake",
            "F / Enter       get in / out of a car (take any car)",
            "Shift           sprint (on foot)",
            "V / C           camera mode     mouse drag: look around",
            "Mouse wheel     camera distance",
            "M               map of Koszalin",
            "Esc             pause menu (settings, quit)",
            "N               spawn a car: hatchback, sedan, estate, van or city bus",
            "J               spawn an aircraft: prop plane, jet or flying saucer",
            "R               reset car to the nearest road",
            "T (hold) / P    fast-forward / pause the time of day (and the year)",
            "K / L           change the weather / the season (also in Settings)",
            "1-0             teleport: Rynek, Dworzec PKP, Amfiteatr, Politechnika,",
            "                Góra Chełmska, Teatr, Os. Unii Eur., Katedra, Jamno, Mielno",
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
        let (sw, sh) = (screen_width(), screen_height());
        let bw = 680.0;
        let step = ((sh - 60.0) / (lines.len() as f32 + 1.2)).min(26.0);
        let bh = lines.len() as f32 * step + 30.0;
        let (bx, by) = ((sw - bw) * 0.5, (sh - bh) * 0.5);
        draw_rectangle(bx, by, bw, bh, Color::from_rgba(18, 6, 36, 225));
        hud::neon_rect(bx, by, bw, bh, hud::PINK);
        for (i, l) in lines.iter().enumerate() {
            let y = by + 36.0 + i as f32 * step;
            if HEADINGS.contains(l) {
                self.hud.neon(l, bx + 24.0, y, 21.0, hud::CYAN);
            } else {
                self.hud.text(l, bx + 24.0, y, 19.0, Color::from_rgba(245, 235, 255, 255));
            }
        }
    }
}

#[macroquad::main(window_conf)]
async fn main() {
    let args = parse_args();
    let loading = LoadingScreen::new();
    // twice, so the first frame really reaches the screen before the blocking load
    loading.show(&["Loading Koszalin from OpenStreetMap data..."]).await;
    loading.show(&["Loading Koszalin from OpenStreetMap data..."]).await;

    let Some(path) = find_map_file() else {
        loop {
            loading.show(&[
                "Map data not found: assets/koszalin.json",
                "Run scripts/fetch_map.ps1 (Windows) or scripts/fetch_map.sh to download it.",
            ])
            .await;
        }
    };
    let t0 = std::time::Instant::now();
    let data = match osm::load(&path) {
        Ok(d) => d,
        Err(e) => {
            loop {
                loading.show(&["Failed to load map data:", &e, "Press Esc to quit."]).await;
                if is_key_pressed(KeyCode::Escape) {
                    return;
                }
            }
        }
    };
    // the lie of the land (flat without the elevation file)
    let dem = std::path::Path::new(&path).with_file_name("koszalin_dem.bin");
    let sea = props::sea(&data);
    if let Err(e) = terrain::init(&dem.to_string_lossy(), &data, &sea) {
        eprintln!("No elevation data ({e}): the terrain is flat. Run tools/dem to build it.");
    }
    let t_load = t0.elapsed().as_secs_f32();
    loading.show(&["Loading AI slop..."]).await;
    let renderer = Renderer::new();
    let world = world::build(&data, &sea, &renderer);
    drop(data);
    println!("Loaded in {:.2}s, built in {:.2}s: {}", t_load, t0.elapsed().as_secs_f32() - t_load, world.stats);
    let hud = hud::Hud::new(&world, &renderer, loading.fonts);
    let models = KINDS.iter().map(|k| vehicle::build_model(*k, &renderer)).collect();
    let glow_models = KINDS.iter().map(|k| vehicle::build_glow(*k, &renderer)).collect();
    let person = vehicle::build_person(&renderer);
    let aircraft = aircraft::Meshes::new(&renderer);

    // the year starts today (or on --date) and runs, unless a season is held; the game starts a
    // little before sunset. The weather is random, except in screenshots.
    let settings = Settings::load();
    let held_season = args.season.unwrap_or(settings.season);
    let held_weather = args.weather.unwrap_or(settings.weather);
    let mut calendar = Calendar::new(held_season);
    if let (Some((m, d)), None) = (args.date, held_season) {
        calendar.set_date(m, d);
    }
    let clock = args.time.unwrap_or_else(|| daynight::start_hour(calendar.declination())).rem_euclid(24.0);
    let seed = if args.screenshot.is_some() {
        1
    } else {
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |d| d.as_nanos() as u64)
    };
    let weather = Weather::new(held_weather, &calendar, clock, seed);

    let mut game = Game {
        world,
        hud,
        renderer,
        models,
        glow_models,
        person,
        aircraft,
        vehicles: Vec::new(),
        foot: None,
        cam: Cam { yaw: 0.0, orbit: 0.0, pitch: args.pitch.unwrap_or(0.12), mode: args.cam.unwrap_or(CamMode::Chase), eye: Vec3::ZERO, zoom: args.zoom, base: Vec3::ZERO },
        show_map: args.map,
        map_zoom: args.map_zoom,
        map_pan: Vec2::ZERO,
        show_help: false,
        msg: None,
        last_mouse: Vec2::from(mouse_position()),
        fps: 60.0,
        clock,
        calendar,
        weather,
        // (the command line's choices stand until the settings change)
        applied: (settings.season, settings.weather),
        cam_vel: Vec3::ZERO,
        last_eye: None,
        time_paused: false,
        in_resort: false,
        auto: (args.throttle, args.steer),
        auto_beam: args.beam,
        settings,
        menu: menu::Menu::new(),
    };
    let kind = match (args.craft, args.fly) {
        (Some(k), _) => k,
        (None, Some(_)) => Kind::Plane,
        _ => Kind::Hatchback,
    };
    let mut car = Vehicle::new(kind, Vec2::ZERO, 0.0, 0.0, [1.0, 0.36, 0.66], [0.1, 0.9, 1.0]);
    car.is_player = true;
    game.vehicles.push(car);
    game.teleport(args.at.unwrap_or(0).min(LANDMARKS.len() - 1));
    if let Some((lat, lon)) = args.pos {
        game.teleport_to("position", osm::project(lat, lon));
    }
    if let Some(y) = args.yaw {
        if let Some(i) = game.player_idx() {
            game.vehicles[i].heading = y;
        }
        game.cam.yaw = y;
    }
    if let (Some(alt), Some(i)) = (args.fly, game.player_idx()) {
        let v = &mut game.vehicles[i];
        if let Some(f) = v.flight.as_mut() {
            f.alt = alt.max(0.0);
            v.y += f.alt;
            if v.kind != Kind::Saucer {
                f.speed = if f.alt > 0.0 { v.kind.aero().stall * 1.5 } else { 0.0 };
                f.throttle = 0.6;
                v.vel = forward(v.heading) * f.speed;
            }
        }
    }
    game.message("Welcome to Koszalin! Press H for controls.");
    match args.menu {
        Some("cars") => game.menu.open_spawn(Fleet::Cars),
        Some("aircraft") => game.menu.open_spawn(Fleet::Aircraft),
        Some(page) => game.menu.open_at(page == "settings"),
        None => {}
    }
    let (eye, _, _) = game.update_camera(1.0);
    game.cam.eye = eye;

    let mut frame = 0u32;
    loop {
        let dt = get_frame_time().min(1.0 / 20.0);
        game.fps = game.fps * 0.95 + (1.0 / get_frame_time().max(1e-4)) * 0.05;
        // the game stands still while the pause menu is open (and in the frame that closes it)
        let paused = game.menu.open;
        match game.menu.update(&mut game.settings) {
            menu::Action::Quit => break,
            // no camera jump from the mouse having moved over the menu
            menu::Action::Resume => game.last_mouse = Vec2::from(mouse_position()),
            menu::Action::Spawn(kind) => {
                game.spawn_picked(kind);
                game.last_mouse = Vec2::from(mouse_position());
            }
            menu::Action::None => {}
        }
        game.apply_settings();
        let dt = if paused { 0.0 } else { dt };
        if !paused {
            game.update(dt);
        }
        let (eye, target, up) = game.update_camera(dt);
        let (eye, target, up) = match (args.eye, args.look) {
            (Some(e), Some(l)) => {
                // heights above the ground
                let (pe, pl) = (osm::project(e.0, e.1), osm::project(l.0, l.1));
                (Vec3::new(pe.x, e.2 + terrain::height(pe), pe.y), Vec3::new(pl.x, l.2 + terrain::height(pl), pl.y), Vec3::Y)
            }
            _ => (eye, target, up),
        };
        if let Some(last) = game.last_eye
            && dt > 0.0
        {
            game.cam_vel = game.cam_vel.lerp(((eye - last) / dt).clamp_length_max(120.0), 0.3);
        }
        game.last_eye = Some(eye);
        game.draw_world(eye, target, up);
        game.draw_hud();

        frame += 1;
        if let Some(path) = &args.screenshot
            && frame == args.frames
        {
            let img = get_screen_data();
            let mut flipped = img.clone();
            for px in flipped.bytes.chunks_mut(4) {
                px[3] = 255;
            }
            flipped.export_png(path);
            println!("Screenshot saved to {path}");
            break;
        }
        next_frame().await;
    }
}
