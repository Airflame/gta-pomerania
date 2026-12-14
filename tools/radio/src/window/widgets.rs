//! The window's look, in the game's neon palette, and its small controls: text, buttons, check
//! boxes, colour swatches and the slider. Each control draws itself and says whether it was
//! clicked; the `Ui` holds this frame's mouse and the fonts.

use crate::library::Station;
use crate::ui::fonts::{ascii, Fonts};
use crate::ui::neon::{glow_text, neon_rect, LAVENDER, PINK};
use macroquad::prelude::*;

/// The window's night-purple background, the panels on it and their rows.
pub const BACKGROUND: Color = Color::new(0.055, 0.025, 0.10, 1.0);
pub const PANEL: Color = Color::new(0.11, 0.045, 0.18, 1.0);
pub const ROW: Color = Color::new(0.14, 0.06, 0.22, 1.0);
pub const ROW_HOVER: Color = Color::new(0.21, 0.10, 0.32, 1.0);
/// A text box's inside.
pub const FIELD: Color = Color::new(0.06, 0.02, 0.11, 1.0);
/// Text, quieter text (labels, hints), and problems.
pub const TEXT: Color = Color::new(0.94, 0.91, 1.0, 1.0);
pub const DIM: Color = Color::new(0.60, 0.53, 0.76, 1.0);
pub const ERROR: Color = Color::new(1.0, 0.45, 0.45, 1.0);

/// Text sizes, px: headings, ordinary text, labels and hints.
pub const HEADING_SIZE: f32 = 26.0;
pub const TEXT_SIZE: f32 = 19.0;
pub const SMALL_SIZE: f32 = 15.0;
/// Text sits this far in from the left of its box, px.
pub const PADDING: f32 = 10.0;
/// The baseline of text in a box is this share of the text size below the box's middle.
const BASELINE_SHARE: f32 = 0.35;
/// A turn of the mouse wheel scrolls a list by this many rows.
const WHEEL_ROWS: i32 = 3;
/// What ends text cut short to fit.
const ELLIPSIS: &str = "…";

/// The fonts and this frame's mouse.
pub struct Ui {
    pub fonts: Fonts,
    pub mouse: Vec2,
    /// the left button went down, went up, is down (this frame)
    pub pressed: bool,
    pub released: bool,
    pub down: bool,
    /// rows to scroll this frame (positive: down the list)
    pub wheel: i32,
    /// seconds since the window opened
    pub time: f64,
}

impl Ui {
    pub fn new() -> Ui {
        Ui { fonts: Fonts::load(), mouse: Vec2::ZERO, pressed: false, released: false, down: false, wheel: 0, time: 0.0 }
    }

    /// Takes this frame's mouse.
    pub fn begin_frame(&mut self) {
        self.mouse = mouse_position().into();
        self.pressed = is_mouse_button_pressed(MouseButton::Left);
        self.released = is_mouse_button_released(MouseButton::Left);
        self.down = is_mouse_button_down(MouseButton::Left);
        let wheel = mouse_wheel().1;
        self.wheel = if wheel > 0.0 { -WHEEL_ROWS } else if wheel < 0.0 { WHEEL_ROWS } else { 0 };
        self.time = get_time();
    }

    pub fn hovered(&self, rect: Rect) -> bool {
        rect.contains(self.mouse)
    }

    pub fn clicked(&self, rect: Rect) -> bool {
        self.pressed && self.hovered(rect)
    }

    /// The text as the font can show it (Polish letters need a loaded font).
    fn displayable(&self, text: &str) -> String {
        if self.fonts.font.is_some() { text.to_string() } else { ascii(text) }
    }

    pub fn text(&self, text: &str, x: f32, baseline: f32, size: f32, color: Color) {
        let params = TextParams { font: self.fonts.font.as_ref(), font_size: size as u16, color, ..Default::default() };
        draw_text_ex(self.displayable(text), x, baseline, params);
    }

    /// Text centred in `rect` along both axes.
    pub fn text_centred(&self, text: &str, rect: Rect, size: f32, color: Color) {
        let width = self.measure(text, size);
        self.text(text, rect.x + (rect.w - width) * 0.5, middle_baseline(rect, size), size, color);
    }

    /// Text in `rect`, from its left edge (after the padding), cut short to fit.
    pub fn text_in(&self, text: &str, rect: Rect, size: f32, color: Color) {
        let fitted = self.fit(text, rect.w - 2.0 * PADDING, size);
        self.text(&fitted, rect.x + PADDING, middle_baseline(rect, size), size, color);
    }

    /// Neon text, as on the game's HUD.
    pub fn glow(&self, text: &str, x: f32, baseline: f32, size: f32, color: Color) {
        glow_text(&self.displayable(text), x, baseline, size, color, self.fonts.font.as_ref());
    }

    /// The game's logo, "GTA" over a script "Pomerania", from the start of the baseline of
    /// "Pomerania"; scale 1 is the game's HUD size.
    pub fn logo(&self, x: f32, baseline: f32, scale: f32) {
        crate::ui::neon::logo(self.fonts.font.as_ref(), self.fonts.title_font.as_ref(), x, baseline, scale);
    }

    /// The width of text in the logo's script font (the ordinary font without it).
    pub fn measure_title(&self, text: &str, size: f32) -> f32 {
        match &self.fonts.title_font {
            Some(font) => measure_text(text, Some(font), size as u16, 1.0).width,
            None => self.measure(text, size),
        }
    }

    pub fn measure(&self, text: &str, size: f32) -> f32 {
        measure_text(self.displayable(text), self.fonts.font.as_ref(), size as u16, 1.0).width
    }

    /// The text, cut short with an ellipsis where it is wider than `width`.
    pub fn fit(&self, text: &str, width: f32, size: f32) -> String {
        if self.measure(text, size) <= width {
            return text.to_string();
        }
        let characters: Vec<char> = text.chars().collect();
        // the longest start that fits with the ellipsis, by halving
        let (mut fits, mut too_long) = (0, characters.len());
        while too_long - fits > 1 {
            let middle = (fits + too_long) / 2;
            let candidate: String = characters[..middle].iter().collect::<String>() + ELLIPSIS;
            if self.measure(&candidate, size) <= width { fits = middle } else { too_long = middle }
        }
        characters[..fits].iter().collect::<String>().trim_end().to_string() + ELLIPSIS
    }
}

/// The baseline that centres text of this size in `rect` from top to bottom.
pub fn middle_baseline(rect: Rect, size: f32) -> f32 {
    rect.y + rect.h * 0.5 + size * BASELINE_SHARE
}

/// The colour a station's name has on the HUD (neon pink when its colour cannot be read).
pub fn station_color(station: &Station) -> Color {
    hex_color(&station.color)
}

/// The colour written "#rrggbb" (neon pink when it is not one).
pub fn hex_color(text: &str) -> Color {
    crate::library::parse_color(text).map_or(PINK, |[red, green, blue]| Color::from_rgba(red, green, blue, 255))
}

/// The colour faded to this alpha.
pub fn faded(color: Color, alpha: f32) -> Color {
    Color { a: color.a * alpha, ..color }
}

pub fn fill(rect: Rect, color: Color) {
    draw_rectangle(rect.x, rect.y, rect.w, rect.h, color);
}

pub fn outline(rect: Rect, thickness: f32, color: Color) {
    draw_rectangle_lines(rect.x, rect.y, rect.w, rect.h, thickness, color);
}

/// A panel: a dark box with a faint neon edge in `color`.
pub fn panel(rect: Rect, color: Color) {
    /// How bright the edge is.
    const EDGE_ALPHA: f32 = 0.35;
    fill(rect, PANEL);
    outline(rect, 1.0, faded(color, EDGE_ALPHA));
}

/// The game's neon tube around `rect`.
pub fn neon_outline(rect: Rect, color: Color) {
    neon_rect(rect.x, rect.y, rect.w, rect.h, color);
}

/// A dashed outline, for the places music can be dropped.
pub fn dashed(rect: Rect, color: Color) {
    /// The dashes and the gaps between them, px.
    const DASH: f32 = 10.0;
    const GAP: f32 = 7.0;
    const THICKNESS: f32 = 1.5;
    let mut along = 0.0;
    while along < rect.w {
        let end = (along + DASH).min(rect.w);
        draw_line(rect.x + along, rect.y, rect.x + end, rect.y, THICKNESS, color);
        draw_line(rect.x + along, rect.bottom(), rect.x + end, rect.bottom(), THICKNESS, color);
        along += DASH + GAP;
    }
    let mut down = 0.0;
    while down < rect.h {
        let end = (down + DASH).min(rect.h);
        draw_line(rect.x, rect.y + down, rect.x, rect.y + end, THICKNESS, color);
        draw_line(rect.right(), rect.y + down, rect.right(), rect.y + end, THICKNESS, color);
        down += DASH + GAP;
    }
}

/// A button with a label in `color`, lit up under the mouse. Returns whether it was clicked.
pub fn button(ui: &Ui, rect: Rect, label: &str, color: Color) -> bool {
    let hovered = ui.hovered(rect);
    fill(rect, if hovered { ROW_HOVER } else { ROW });
    if hovered {
        neon_outline(rect, color);
    } else {
        outline(rect, 1.0, faded(color, 0.6));
    }
    ui.text_centred(label, rect, TEXT_SIZE, if hovered { TEXT } else { color });
    ui.clicked(rect)
}

/// A check box with its label to the right. Returns whether it was clicked.
pub fn check_box(ui: &Ui, rect: Rect, label: &str, on: bool) -> bool {
    /// The box's side and the gap after it, px.
    const SIDE: f32 = 18.0;
    const GAP: f32 = 10.0;
    let hovered = ui.hovered(rect);
    let square = Rect::new(rect.x, rect.y + (rect.h - SIDE) * 0.5, SIDE, SIDE);
    fill(square, FIELD);
    outline(square, 1.5, if hovered { TEXT } else { LAVENDER });
    if on {
        /// The tick fills the box but for this margin, px.
        const TICK_MARGIN: f32 = 4.0;
        fill(Rect::new(square.x + TICK_MARGIN, square.y + TICK_MARGIN, SIDE - 2.0 * TICK_MARGIN, SIDE - 2.0 * TICK_MARGIN), crate::ui::neon::CYAN);
    }
    ui.text(label, square.right() + GAP, middle_baseline(rect, TEXT_SIZE), TEXT_SIZE, if hovered { TEXT } else { LAVENDER });
    ui.clicked(rect)
}

/// A colour swatch, ringed when it is the station's colour. Returns whether it was clicked.
pub fn swatch(ui: &Ui, rect: Rect, color: Color, chosen: bool) -> bool {
    /// The ring around the chosen swatch is this far outside it, px.
    const RING_GAP: f32 = 3.0;
    fill(rect, color);
    if chosen {
        outline(Rect::new(rect.x - RING_GAP, rect.y - RING_GAP, rect.w + 2.0 * RING_GAP, rect.h + 2.0 * RING_GAP), 2.0, TEXT);
    } else if ui.hovered(rect) {
        outline(rect, 2.0, TEXT);
    }
    ui.clicked(rect)
}

/// A slider at `share` (0..1) along its track, in `color`, as in the game's settings menu.
/// Returns whether it was pressed (the caller then follows the mouse while the button is down).
pub fn slider(ui: &Ui, rect: Rect, share: f32, color: Color) -> bool {
    /// The track's thickness and the knob's radius, px.
    const TRACK: f32 = 4.0;
    const KNOB: f32 = 8.0;
    let middle = rect.y + rect.h * 0.5;
    let knob_x = rect.x + rect.w * share.clamp(0.0, 1.0);
    draw_line(rect.x, middle, rect.right(), middle, TRACK, faded(DIM, 0.5));
    draw_line(rect.x, middle, knob_x, middle, TRACK, color);
    draw_circle(knob_x, middle, KNOB, if ui.hovered(rect) { TEXT } else { color });
    ui.clicked(rect)
}
