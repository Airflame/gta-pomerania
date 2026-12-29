//! GTA Pomerania: an open-world driving game in Koszalin and Mielno, built from real
//! OpenStreetMap data. `main` loads the map, builds the world, finds the radio's stations and
//! runs the `game`.

// The mesh primitives take a shape's dimensions as plain numbers (centre, axes, half sizes,
// heights, colours), which reads better at the hundreds of call sites than parameter structs.
#![allow(clippy::too_many_arguments)]

mod cli;
mod environment;
mod game;
mod geometry;
mod hashing;
mod osm;
mod parallel;
mod radio;
mod render;
mod saves;
mod scenery;
mod settings;
mod terrain;
mod ui;
mod vehicle;
mod water;
mod world;

use game::Game;
use macroquad::prelude::*;
use radio::Radio;
use render::Renderer;
use scenery::{malls, props};
use ui::hud::Hud;
use ui::loading_screen::LoadingScreen;

/// The map data, looked for in the working directory and next to the executable (or two levels
/// up from it, for `cargo run`: see `find_data_file`).
const MAP_FILE: &str = "assets/koszalin.json";
/// From the executable in `target/release` to the project's folder.
const PROJECT_FROM_TARGET: &str = "../..";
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

/// Where the data file at `relative` is, if anywhere: in the working directory, beside the
/// executable or two levels up from it.
fn find_data_file(relative: &str) -> Option<String> {
    let mut candidates = vec![relative.to_string()];
    if let Ok(executable) = std::env::current_exe()
        && let Some(folder) = executable.parent()
    {
        candidates.push(folder.join(relative).to_string_lossy().into_owned());
        candidates.push(folder.join(PROJECT_FROM_TARGET).join(relative).to_string_lossy().into_owned());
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

    let Some(path) = find_data_file(MAP_FILE) else {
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
    let world = world::build(data, &sea, &renderer);
    println!("Loaded in {:.2}s, built in {:.2}s: {}", load_time, started.elapsed().as_secs_f32() - load_time, world.stats);
    let hud = Hud::new(&world, &renderer, loading.fonts.clone());
    // the player's own radio stations (see tools/radio); screenshots are silent
    let library = find_data_file(&format!("{}/{}", radio::library::LIBRARY_FOLDER, radio::library::LIBRARY_FILE));
    let library_folder = library.as_ref().and_then(|file| std::path::Path::new(file).parent());
    let radio = Radio::new(library_folder, args.screenshot.is_none());

    let mut game = Game::new(world, hud, renderer, radio, &args);
    if args.skips_title() {
        game.start(&args);
    } else if !game.choose_game(loading, &args).await {
        return;
    }
    game.run(&args).await;
}
