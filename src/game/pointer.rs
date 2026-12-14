//! The mouse pointer: caught while playing (hidden and held in the window, so that moving the
//! mouse turns the player on foot, or the camera round a vehicle, and looks up and down), and let
//! go for the map, the pause menu and while another window has the focus.

use macroquad::input::utils::{register_input_subscriber, repeat_all_miniquad_input};
use macroquad::miniquad::EventHandler;
use macroquad::prelude::*;

/// Follows whether the game's window has the focus (it is told it is minimized when another
/// window is activated, and restored when it is activated again).
struct Focus {
    has_focus: bool,
}

impl EventHandler for Focus {
    fn update(&mut self) {}

    fn draw(&mut self) {}

    fn window_minimized_event(&mut self) {
        self.has_focus = false;
    }

    fn window_restored_event(&mut self) {
        self.has_focus = true;
    }
}

pub(super) struct Pointer {
    /// the pointer is hidden and held in the window now
    pub caught: bool,
    /// it may be caught at all (not when taking a screenshot)
    enabled: bool,
    focus: Focus,
    /// the window events come to this subscriber
    subscriber: usize,
}

impl Pointer {
    pub fn new(enabled: bool) -> Pointer {
        Pointer { caught: false, enabled, focus: Focus { has_focus: true }, subscriber: register_input_subscriber() }
    }

    /// Catches the pointer when `wanted` and the window has the focus, and lets it go otherwise.
    /// Call it every frame. Returns true when it changed: the pointer's position then jumps.
    pub fn update(&mut self, wanted: bool) -> bool {
        repeat_all_miniquad_input(&mut self.focus, self.subscriber);
        let catch = wanted && self.enabled && self.focus.has_focus;
        if catch == self.caught {
            return false;
        }
        self.caught = catch;
        set_cursor_grab(catch);
        show_mouse(!catch);
        true
    }
}
