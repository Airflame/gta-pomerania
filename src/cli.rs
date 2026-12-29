//! Command-line options, for screenshots, tests and demos: where to start and in what, the
//! camera, the time of day, the season and the weather.

use crate::environment::daynight;
use crate::environment::season::Season;
use crate::environment::weather::WeatherKind;
use crate::game::CameraMode;
use crate::vehicle::VehicleKind;

/// Frames rendered before a screenshot is taken.
const DEFAULT_SCREENSHOT_FRAMES: u32 = 90;
/// Height above the ground of an `--eye` or `--look` point without one, m.
const DEFAULT_POINT_HEIGHT: f32 = 1.5;

/// The menu to start with open (the title menu: before the game).
#[derive(Clone, Copy, PartialEq)]
pub enum StartMenu {
    Title,
    Main,
    Settings,
    Save,
    Load,
    Cars,
    Aircraft,
}

pub struct Args {
    /// save a screenshot here after `frames` frames, then quit
    pub screenshot: Option<String>,
    pub frames: u32,
    /// take the screenshot of the loading screen instead, before the map is loaded
    pub loading: bool,
    /// start at this landmark (`--at`, numbered 1-9, then 0 for the tenth)
    pub landmark: Option<usize>,
    /// start with the full-screen map open (`--map`, or `--map railway` for the railway map); and
    /// the map's zoom (`--map-zoom`, 1: the whole map fits the screen; none: the game's default)
    pub map: bool,
    pub railway_map: bool,
    /// start with the map of the Żabka stores open (`--map zabka`, with `--walk` into a store)
    pub store_map: bool,
    pub map_zoom: Option<f32>,
    /// the marker set on the map at this latitude, longitude
    pub marker: Option<(f64, f64)>,
    /// start with a menu open (`--menu`, or `--menu settings` / `save` / `load` on that page of
    /// it, `--menu cars` / `aircraft` for a spawn menu, `--menu title` for the title menu)
    pub menu: Option<StartMenu>,
    /// start with the saved game of this slot (`--load`, numbered from 1; here from 0)
    pub load: Option<usize>,
    pub camera: Option<CameraMode>,
    /// heading of the player and the camera, and the camera's pitch, rad (given in degrees)
    pub yaw: Option<f32>,
    pub pitch: Option<f32>,
    /// camera distance, as a share of the usual
    pub zoom: f32,
    /// throttle and steering held all the time (for demos)
    pub throttle: f32,
    pub steering: f32,
    /// start at the road nearest to this latitude, longitude
    pub position: Option<(f64, f64)>,
    /// start on foot at this latitude, longitude, on the floor reached from this height above
    /// the ground (inside a mall: about 7 for its upper storey)
    pub walk: Option<(f64, f64, f32)>,
    /// fixed camera for screenshots: eye and target as latitude, longitude, height above the ground
    pub eye: Option<(f64, f64, f32)>,
    pub look: Option<(f64, f64, f32)>,
    /// time of day in hours
    pub time: Option<f32>,
    /// start in an aircraft flying at this height
    pub fly: Option<f32>,
    /// which aircraft (`--craft plane|jet|saucer`)
    pub craft: Option<VehicleKind>,
    /// a saucer's tractor beam stays on (for screenshots)
    pub beam: bool,
    /// the weather and the season for this run (`Some(None)`: changing by itself), instead of
    /// the settings'; and the date to start on (month, day)
    pub weather: Option<Option<WeatherKind>>,
    pub season: Option<Option<Season>>,
    pub date: Option<(u32, u32)>,
    /// start aboard a train (`--train N`: the Nth on the map, counting from 0)
    pub train: Option<usize>,
    /// in this car of it, on this seat, or at its controls
    pub car: Option<usize>,
    pub seat: Option<usize>,
    pub drive: bool,
}

impl Args {
    /// Whether the game starts straight away, without the title menu: for a screenshot, or when
    /// the options say where, in what or with which menu open to start.
    pub fn skips_title(&self) -> bool {
        let placed = self.landmark.is_some() || self.position.is_some() || self.walk.is_some() || self.train.is_some() || self.fly.is_some() || self.craft.is_some();
        let looking = self.eye.is_some() || self.map || self.store_map || self.menu.is_some();
        self.menu != Some(StartMenu::Title) && (self.screenshot.is_some() || self.load.is_some() || placed || looking)
    }
}

/// "lat, lon" or "lat, lon, height" -> the point (the height defaults to `default_height`).
fn parse_point(text: &str, default_height: f32) -> Option<(f64, f64, f32)> {
    let mut parts = text.split(',').map(|part| part.trim());
    let latitude = parts.next()?.parse().ok()?;
    let longitude = parts.next()?.parse().ok()?;
    Some((latitude, longitude, parts.next().and_then(|height| height.parse().ok()).unwrap_or(default_height)))
}

/// "19.5" or "19:30" -> hours
fn parse_time(text: &str) -> Option<f32> {
    match text.split_once(':') {
        Some((hours, minutes)) => Some(hours.trim().parse::<f32>().ok()? + minutes.trim().parse::<f32>().ok()? / daynight::MINUTES_PER_HOUR),
        None => text.trim().parse().ok(),
    }
}

/// "auto" -> Some(None), a name -> Some(Some(..)), anything else -> None
fn parse_choice<T>(text: Option<&str>, parse: impl Fn(&str) -> Option<T>) -> Option<Option<T>> {
    let text = text?;
    if text.eq_ignore_ascii_case("auto") { Some(None) } else { parse(text).map(Some) }
}

/// "a<separator>b" -> the two numbers.
fn parse_pair<A: std::str::FromStr, B: std::str::FromStr>(text: &str, separators: &[char]) -> Option<(A, B)> {
    let (first, second) = text.split_once(separators)?;
    Some((first.trim().parse().ok()?, second.trim().parse().ok()?))
}

pub fn parse_args() -> Args {
    let mut args = Args {
        screenshot: None,
        frames: DEFAULT_SCREENSHOT_FRAMES,
        loading: false,
        landmark: None,
        map: false,
        railway_map: false,
        store_map: false,
        map_zoom: None,
        marker: None,
        menu: None,
        load: None,
        camera: None,
        yaw: None,
        pitch: None,
        zoom: 1.0,
        throttle: 0.0,
        steering: 0.0,
        position: None,
        walk: None,
        eye: None,
        look: None,
        time: None,
        fly: None,
        craft: None,
        beam: false,
        weather: None,
        season: None,
        date: None,
        train: None,
        car: None,
        seat: None,
        drive: false,
    };
    let words: Vec<String> = std::env::args().collect();
    let mut index = 1;
    while index < words.len() {
        let next = words.get(index + 1).cloned();
        let number = |default: f32| next.as_deref().and_then(|text| text.parse().ok()).unwrap_or(default);
        let degrees = || next.as_deref().and_then(|text| text.parse::<f32>().ok()).map(|degrees| degrees.to_radians());
        // whether the word after the option was its value
        let mut took_value = true;
        match words[index].as_str() {
            "--screenshot" => args.screenshot = next.clone(),
            "--frames" => args.frames = next.as_deref().and_then(|text| text.parse().ok()).unwrap_or(DEFAULT_SCREENSHOT_FRAMES),
            // (numbered 1-9, then 0 for the tenth place)
            "--at" => args.landmark = next.as_deref().and_then(|text| text.parse::<usize>().ok()).map(|key| if key == 0 { 9 } else { key - 1 }),
            "--yaw" => args.yaw = degrees(),
            "--train" => args.train = next.as_deref().and_then(|text| text.parse().ok()),
            "--car" => args.car = next.as_deref().and_then(|text| text.parse().ok()),
            "--seat" => args.seat = next.as_deref().and_then(|text| text.parse().ok()),
            "--drive" => {
                args.drive = true;
                took_value = false;
            }
            "--pitch" => args.pitch = degrees(),
            "--loading" => {
                args.loading = true;
                took_value = false;
            }
            "--map" => {
                args.railway_map = next.as_deref() == Some("railway");
                args.store_map = next.as_deref() == Some("zabka");
                args.map = !args.store_map;
                took_value = args.railway_map || args.store_map;
            }
            "--menu" => {
                let page = match next.as_deref() {
                    Some("title") => Some(StartMenu::Title),
                    Some("settings") => Some(StartMenu::Settings),
                    Some("save") => Some(StartMenu::Save),
                    Some("load") => Some(StartMenu::Load),
                    Some("cars") => Some(StartMenu::Cars),
                    Some("aircraft") => Some(StartMenu::Aircraft),
                    _ => None,
                };
                took_value = page.is_some();
                args.menu = Some(page.unwrap_or(StartMenu::Main));
            }
            "--load" => args.load = next.as_deref().and_then(|text| text.parse::<usize>().ok()).and_then(|number| number.checked_sub(1)),
            "--map-zoom" => args.map_zoom = Some(number(1.0)),
            "--marker" => args.marker = next.as_deref().and_then(|text| parse_pair(text, &[','])),
            "--throttle" => args.throttle = number(1.0),
            "--steer" => args.steering = number(0.0),
            "--zoom" => args.zoom = number(1.0),
            "--pos" => args.position = next.as_deref().and_then(|text| parse_pair(text, &[','])),
            "--walk" => args.walk = next.as_deref().and_then(|text| parse_point(text, 0.0)),
            "--eye" => args.eye = next.as_deref().and_then(|text| parse_point(text, DEFAULT_POINT_HEIGHT)),
            "--look" => args.look = next.as_deref().and_then(|text| parse_point(text, DEFAULT_POINT_HEIGHT)),
            "--time" => args.time = next.as_deref().and_then(parse_time),
            "--fly" => args.fly = next.as_deref().and_then(|text| text.parse().ok()),
            "--craft" => {
                args.craft = Some(match next.as_deref() {
                    Some("jet") => VehicleKind::Jet,
                    Some("saucer") => VehicleKind::Saucer,
                    _ => VehicleKind::Plane,
                })
            }
            "--beam" => {
                args.beam = true;
                took_value = false;
            }
            "--weather" => args.weather = parse_choice(next.as_deref(), WeatherKind::parse),
            "--season" => args.season = parse_choice(next.as_deref(), Season::parse),
            // "12-24": month and day
            "--date" => args.date = next.as_deref().and_then(|text| parse_pair(text, &['-', '.', '/'])),
            "--cam" => {
                args.camera = Some(match next.as_deref() {
                    Some("far") => CameraMode::Far,
                    Some("hood") => CameraMode::Hood,
                    Some("top") => CameraMode::Top,
                    _ => CameraMode::Chase,
                })
            }
            _ => took_value = false,
        }
        index += if took_value { 2 } else { 1 };
    }
    args
}
