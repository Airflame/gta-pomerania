//! The title menu at the start: a new game, a saved one, or the settings, over the picture of the
//! loading screen.

use super::starting_place::StartingConditions;
use super::{save_screenshot, Game};
use crate::cli::Args;
use crate::ui::loading_screen::LoadingScreen;
use crate::ui::menu::Action;
use macroquad::prelude::*;

/// Shown while the surroundings of the player are loaded.
const LOADING_GAME: &str = "Loading...";

impl Game {
    /// Shows the title menu over the picture of `loading` until the player starts a new game or
    /// loads one. Returns whether they did (otherwise they quit, or the screenshot of `args` is
    /// taken).
    pub async fn choose_game(&mut self, loading: LoadingScreen, args: &Args) -> bool {
        self.menu.open_title();
        let mut frame = 0u32;
        loop {
            match self.menu.update(&mut self.settings, &self.saves) {
                Action::Quit => return false,
                Action::NewGame => {
                    loading.show(&[LOADING_GAME]).await;
                    self.menu.finish(None);
                    self.start_afresh(args);
                    return true;
                }
                Action::Load(slot) => {
                    // (it also ends the frame: the key that chose it is not for the game)
                    loading.show(&[LOADING_GAME]).await;
                    if self.load_from_menu(slot) {
                        return true;
                    }
                }
                _ => {}
            }
            loading.draw(&[]);
            self.menu.draw(&mut self.hud, &self.settings);
            self.hud.end_frame();
            frame += 1;
            if let Some(path) = &args.screenshot
                && frame == args.frames
            {
                save_screenshot(path);
                return false;
            }
            next_frame().await;
        }
    }

    /// Starts a new game, with the season and the weather as they were set in the title menu.
    fn start_afresh(&mut self, args: &Args) {
        let held = (self.settings.season, self.settings.weather);
        if held != self.applied_settings {
            self.begin_conditions(StartingConditions::new(held.0, held.1, args));
            self.applied_settings = held;
        }
        self.start(args);
    }
}
