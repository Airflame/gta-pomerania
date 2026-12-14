//! GTA Pomerania: an open-world driving game in Koszalin and Mielno, built from real
//! OpenStreetMap data. `main` loads the map, builds the world and runs the `game`.

// The mesh primitives take a shape's dimensions as plain numbers (centre, axes, half sizes,
// heights, colours), which reads better at the hundreds of call sites than parameter structs.
#![allow(clippy::too_many_arguments)]

mod cli;
mod environment;
mod game;
mod geometry;
mod osm;
mod parallel;
mod render;
mod scenery;
mod settings;
mod terrain;
mod ui;
mod vehicle;
mod water;
mod world;

use game::Game;
use macroquad::prelude::*;
use render::Renderer;
use scenery::{malls, props};
use ui::hud::Hud;
use ui::loading_screen::LoadingScreen;

/// The map data, looked for in the working directory and next to the executable (or two levels
/// up from it, for `cargo run`).
const MAP_FILE: &str = "assets/koszalin.json";
const MAP_FILE_FROM_TARGET: &str = "../../assets/koszalin.json";
/// The elevation data, next to the map data.
const ELEVATION_FILE: &str = "koszalin_dem.bin";

fn window_conf() -> Conf {
    Conf {
        window_title: "GTA Pomerania".to_owned(),
        window_width: 1600,
        window_height: 900,
        sample_count: 4,
        icon: Some(ui::icon::window_icon()),
        platform: miniquad::conf::Platform {
            // Vsync: present once per display refresh.
            swap_interval: Some(1),
            ..Default::default()
        },
        ..Default::default()
    }
}

/// Where the map data is, if anywhere.
fn find_map_file() -> Option<String> {
    let mut candidates = vec![MAP_FILE.to_string()];
    if let Ok(executable) = std::env::current_exe()
        && let Some(folder) = executable.parent()
    {
        candidates.push(folder.join(MAP_FILE).to_string_lossy().into_owned());
        candidates.push(folder.join(MAP_FILE_FROM_TARGET).to_string_lossy().into_owned());
    }
    candidates.into_iter().find(|path| std::path::Path::new(path).exists())
}

#[macroquad::main(window_conf)]
async fn main() {
    let args = cli::parse_args();
    let loading = LoadingScreen::new();
    const FIRST_STATUS: &str = "Loading AI slop...";
    if args.loading
        && let Some(path) = &args.screenshot
    {
        loading.draw(&[FIRST_STATUS]);
        game::save_screenshot(path);
        return;
    }
    // twice, so the first frame really reaches the screen before the blocking load
    loading.show(&[FIRST_STATUS]).await;
    loading.show(&[FIRST_STATUS]).await;

    let Some(path) = find_map_file() else {
        loop {
            loading
                .show(&["Map data not found: assets/koszalin.json", "Run scripts/fetch_map.ps1 (Windows) or scripts/fetch_map.sh to download it."])
                .await;
        }
    };
    let started = std::time::Instant::now();
    let data = match osm::load(&path) {
        Ok(data) => data,
        Err(error) => loop {
            loading.show(&["Failed to load map data:", &error, "Press Esc to quit."]).await;
            if is_key_pressed(KeyCode::Escape) {
                return;
            }
        },
    };
    // the lie of the land (flat without the elevation file)
    let elevation = std::path::Path::new(&path).with_file_name(ELEVATION_FILE);
    let sea = props::sea(&data);
    let pads = malls::Sites::find(&data).pads();
    if let Err(error) = terrain::init(&elevation.to_string_lossy(), &data, &sea, &pads) {
        eprintln!("No elevation data ({error}): the terrain is flat. Run tools/dem to build it.");
    }
    let load_time = started.elapsed().as_secs_f32();
    let renderer = Renderer::new();
    let world = world::build(&data, &sea, &renderer);
    drop(data);
    println!("Loaded in {:.2}s, built in {:.2}s: {}", load_time, started.elapsed().as_secs_f32() - load_time, world.stats);
    let hud = Hud::new(&world, &renderer, loading.fonts);

    let mut game = Game::new(world, hud, renderer, &args);
    game.start(&args);
    game.run(&args).await;
}
