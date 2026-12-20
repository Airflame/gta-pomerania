//! How the pedestrians look: the colours of their clothes, skin and hair.

use crate::game::person::Look;

const FAIR: [f32; 3] = [0.98, 0.83, 0.74];
const LIGHT: [f32; 3] = [0.95, 0.77, 0.65];
const TANNED: [f32; 3] = [0.82, 0.62, 0.48];
const DARK: [f32; 3] = [0.45, 0.31, 0.24];

const BLOND: [f32; 3] = [0.86, 0.70, 0.42];
const BROWN: [f32; 3] = [0.33, 0.22, 0.15];
const BLACK: [f32; 3] = [0.10, 0.09, 0.10];
const GINGER: [f32; 3] = [0.70, 0.34, 0.16];
const GREY: [f32; 3] = [0.68, 0.68, 0.70];
const PINK: [f32; 3] = [1.0, 0.42, 0.72];

const JEANS: [f32; 3] = [0.22, 0.30, 0.48];
const FADED_JEANS: [f32; 3] = [0.45, 0.56, 0.72];
const CHARCOAL: [f32; 3] = [0.20, 0.20, 0.23];
const KHAKI: [f32; 3] = [0.66, 0.58, 0.42];
const WHITE: [f32; 3] = [0.96, 0.96, 0.94];

const fn look(shirt: [f32; 3], trousers: [f32; 3], skin: [f32; 3], hair: [f32; 3]) -> Look {
    Look { shirt, trousers, skin, hair }
}

/// Everyone's look is one of these.
pub const LOOKS: [Look; 16] = [
    look([0.20, 0.78, 0.80], JEANS, FAIR, BLOND),       // teal
    look(WHITE, FADED_JEANS, LIGHT, BROWN),             // white
    look([0.98, 0.56, 0.26], CHARCOAL, LIGHT, BLACK),   // orange
    look([0.60, 0.36, 0.88], JEANS, FAIR, PINK),        // purple
    look([0.16, 0.17, 0.22], CHARCOAL, FAIR, BLACK),    // all in black
    look([0.94, 0.86, 0.38], KHAKI, TANNED, BROWN),     // lemon
    look([0.86, 0.16, 0.26], JEANS, LIGHT, GREY),       // red
    look([0.56, 0.90, 0.72], WHITE, TANNED, BLACK),     // mint
    look([0.24, 0.34, 0.70], KHAKI, FAIR, GINGER),      // royal blue
    look([0.52, 0.76, 0.98], JEANS, LIGHT, GREY),       // baby blue
    look([0.46, 0.50, 0.30], KHAKI, LIGHT, BROWN),      // olive
    look([1.00, 0.62, 0.78], FADED_JEANS, FAIR, BLOND), // pink
    look([0.62, 0.62, 0.66], CHARCOAL, TANNED, BLACK),  // grey
    look([0.95, 0.40, 0.36], WHITE, DARK, BLACK),       // coral
    look([0.50, 0.30, 0.22], JEANS, FAIR, GREY),        // brown
    look(WHITE, CHARCOAL, DARK, BLACK),                 // black and white
];
