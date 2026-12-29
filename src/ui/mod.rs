//! The 2D user interface.
//!
//! - `hud`: HUD text (through the `text_cache`) and the maps it shows (`map`)
//! - `neon`: the neon look: palette, glowing text and tubes, logo, vignette, arrows
//! - `fonts`: loading the fonts, ASCII fallback
//! - `icon`: the window icon, drawn in code
//! - `menu`: the title, pause and spawn menus
//! - `loading_screen`: what is shown while the world is built

pub mod fonts;
pub mod hud;
pub mod icon;
pub mod loading_screen;
pub mod map;
pub mod menu;
pub mod neon;
pub mod text_cache;
