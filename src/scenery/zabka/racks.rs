//! The racks: shelves and glass-doored fridges, filled with goods. The goods stand in facings, a
//! few packs of one product side by side, as in a real store; what they look like comes from
//! hashes.

use super::fitter::Fitter;
use super::goods::{range, Range};
use super::plan::{Goods, Plan, Rack};
use super::{Color, GRAPHITE, GREEN, WHITE};
use crate::geometry::hash01;
use crate::render::MATERIAL_ADDITIVE;
use crate::world::pick;
use macroquad::math::Vec2;

/// The frame: how thick its back, sides and shelves are, and the plinth's height, m; open
/// shelves get shallower by this share from one to the next over it.
const BOARD: f32 = 0.03;
const PLINTH: f32 = 0.14;
const SHALLOWER: f32 = 0.07;
/// The strip with the prices along the front of a shelf: its height and how far it stands before
/// it, m, its colours, and the length of the stretches of which this share is on offer.
const PRICE_STRIP: f32 = 0.05;
const PRICE_STRIP_OUT: f32 = 0.004;
const PRICE_COLOR: Color = [236, 238, 232];
const OFFER_COLOR: Color = [250, 206, 40];
const OFFER_SHARE: f32 = 0.3;
const PRICE_STRETCH: f32 = 0.9;
/// Goods stand this far back from the front of their shelf, and up to this much further, and this
/// far apart, m; a facing is this many packs wide; this share of the facings is sold out.
const SETBACK: f32 = 0.02;
const MAX_SETBACK: f32 = 0.1;
const PACK_GAP: f32 = 0.012;
const FACING: (f32, f32) = (2.0, 6.0);
const SOLD_OUT_SHARE: f32 = 0.05;
/// Packs fill at most this share of the room over their shelf; they are this many times as deep
/// as wide, and at least this deep, m.
const MAX_FILL: f32 = 0.86;
const PACK_DEPTH: f32 = 1.6;
const MIN_PACK_DEPTH: f32 = 0.08;
/// Drinks higher than this (m) come in bottles: their body is this share of their height, their neck
/// this share of their width.
const MIN_BOTTLE: f32 = 0.2;
const BOTTLE_BODY: f32 = 0.7;
const BOTTLE_NECK: f32 = 0.4;
/// The label on a pack: this share of its width, between these shares of its height; paler on
/// packs whose channels add up to less than this, else darker.
const LABEL_WIDTH: f32 = 0.7;
const LABEL_HEIGHTS: (f32, f32) = (0.3, 0.62);
const LABEL_OUT: f32 = 0.002;
const BRIGHT_PACK: u32 = 420;
/// The fridges' doors are about this wide, their bars this thick (half) and deep, m, the handles
/// between these heights; the shelves end this far behind the glass, which has this sheen.
const FRIDGE_DOOR: f32 = 0.72;
const FRIDGE_BAR: f32 = 0.018;
const FRIDGE_BAR_DEPTH: f32 = 0.04;
const HANDLE: (f32, f32) = (0.9, 1.4);
const HANDLE_COLOR: Color = [190, 194, 196];
const BEHIND_GLASS: f32 = 0.08;
const GLASS_SHEEN: Color = [10, 16, 18];
/// The lit sign along the top of the fridges, the chillers and the bread shelves: its height and
/// its letters', m, how deep it is over open shelves (a share of theirs), and the light under it.
const HEADER: f32 = 0.24;
const HEADER_LETTERS: f32 = 0.12;
const OPEN_HEADER_DEPTH: f32 = 0.8;
const COLD_LIGHT: Color = [236, 250, 255];

/// A rack's own frame: along its back line and out from it.
struct Place<'a> {
    rack: &'a Rack,
    along: Vec2,
    length: f32,
}

impl Place<'_> {
    fn point(&self, along: f32, out: f32) -> Vec2 {
        self.rack.start + self.along * along + self.rack.out * out
    }
}

/// Builds a rack with its goods, and makes it solid.
pub(super) fn build(plan: &Plan, rack: &Rack, fitter: &mut Fitter) {
    let length = rack.start.distance(rack.end);
    let place = Place { rack, along: (rack.end - rack.start) / length, length };
    let fridge = rack.goods == Goods::Drinks;
    let range = range(rack.goods);
    let frame = if fridge { GRAPHITE } else { plan.look.frame };
    // the plinth, the back and the sides
    fitter.block(place.point(0.0, 0.0), place.point(length, rack.depth), (0.0, PLINTH), GRAPHITE);
    fitter.block(place.point(0.0, 0.0), place.point(length, BOARD), (PLINTH, rack.top), frame);
    for side in [0.0, length - BOARD] {
        fitter.block(place.point(side, 0.0), place.point(side + BOARD, rack.depth), (PLINTH, rack.top), frame);
    }
    let headed = matches!(rack.goods, Goods::Drinks | Goods::Chilled | Goods::Bread);
    let shelves_top = if headed { rack.top - HEADER } else { rack.top };
    let spacing = (shelves_top - PLINTH) / range.shelves as f32;
    for shelf in 0..range.shelves {
        let y = PLINTH + spacing * shelf as f32;
        let depth = if fridge { rack.depth - BEHIND_GLASS } else { rack.depth * (1.0 - SHALLOWER * shelf as f32) };
        if shelf > 0 {
            fitter.block(place.point(BOARD, 0.0), place.point(length - BOARD, depth), (y - BOARD, y), frame);
            fitter.level(place.point(BOARD, 0.0), place.point(length - BOARD, depth), y - BOARD, frame);
        }
        price_strip(&place, fitter, depth, y, shelf);
        stock(&place, &range, fitter, (depth, y, spacing - BOARD), shelf);
    }
    if headed {
        header(&place, fitter, shelves_top, range.word, fridge);
    }
    if fridge {
        doors(&place, fitter, shelves_top);
    }
    fitter.solid(place.point(0.0, 0.0), place.point(length, rack.depth), rack.top);
}

/// The strip with the prices under the goods, in stretches some of which are on offer.
fn price_strip(place: &Place, fitter: &mut Fitter, depth: f32, y: f32, shelf: usize) {
    let stretches = (place.length / PRICE_STRETCH).ceil() as usize;
    let length = (place.length - 2.0 * BOARD) / stretches as f32;
    for stretch in 0..stretches {
        let offer = hash01(place.rack.seed * 97.0 + stretch as f32, shelf as f32, 81) < OFFER_SHARE;
        let (from, to) = (BOARD + length * stretch as f32, BOARD + length * (stretch + 1) as f32);
        let out = depth + PRICE_STRIP_OUT;
        fitter.upright(place.point(from, out), place.point(to, out), (y - PRICE_STRIP, y), place.rack.out, if offer { OFFER_COLOR } else { PRICE_COLOR });
    }
}

/// The goods on a shelf `depth` deep at height `y`, with `room` over it.
fn stock(place: &Place, range: &Range, fitter: &mut Fitter, (depth, y, room): (f32, f32, f32), shelf: usize) {
    let end = place.length - BOARD;
    let between = |(low, high): (f32, f32), share: f32| low + (high - low) * share;
    let mut along = BOARD + PACK_GAP;
    let mut facing = 0;
    while along < end {
        // (a product's hashes: of the rack, the shelf and its number on it)
        let random = |salt: u32| hash01(place.rack.seed * 131.0 + shelf as f32 * 17.0, facing as f32 + place.length, salt);
        let width = between(range.widths, random(82));
        let height = between(range.heights, random(83)).min(room * MAX_FILL);
        let color = pick(range.colors, random(84));
        let packs = between(FACING, random(85)) as usize;
        let bottles = place.rack.goods == Goods::Drinks && height > MIN_BOTTLE;
        let sold_out = random(86) < SOLD_OUT_SHARE;
        let front = depth - SETBACK - MAX_SETBACK * random(87) * random(88);
        let back = if bottles { front - width } else { (front - (width * PACK_DEPTH).max(MIN_PACK_DEPTH)).max(BOARD) };
        for _ in 0..packs {
            if along + width > end {
                return;
            }
            if !sold_out {
                let body = if bottles { height * BOTTLE_BODY } else { height };
                fitter.block(place.point(along, back), place.point(along + width, front), (y, y + body), color);
                if bottles {
                    let (neck, middle) = (width * BOTTLE_NECK * 0.5, along + width * 0.5);
                    fitter.block(place.point(middle - neck, front - width * 0.5 - neck), place.point(middle + neck, front - width * 0.5 + neck), (y + body, y + height), color);
                }
                label(place, fitter, (along, width), front, (y, body), color);
            }
            along += width + PACK_GAP;
        }
        facing += 1;
    }
}

/// The label on the front of a pack `width` wide and `height` high.
fn label(place: &Place, fitter: &mut Fitter, (along, width): (f32, f32), front: f32, (y, height): (f32, f32), color: Color) {
    let bright = color.iter().map(|channel| *channel as u32).sum::<u32>() > BRIGHT_PACK;
    let ink = if bright { color.map(|channel| channel / 2) } else { color.map(|channel| channel / 3 + 168) };
    let inset = width * (1.0 - LABEL_WIDTH) * 0.5;
    let (start, end) = (place.point(along + inset, front + LABEL_OUT), place.point(along + width - inset, front + LABEL_OUT));
    fitter.upright(start, end, (y + height * LABEL_HEIGHTS.0, y + height * LABEL_HEIGHTS.1), place.rack.out, ink);
}

/// The lit sign along the top, from height `bottom`.
fn header(place: &Place, fitter: &mut Fitter, bottom: f32, word: &str, fridge: bool) {
    let (length, depth) = (place.length, if fridge { place.rack.depth } else { place.rack.depth * OPEN_HEADER_DEPTH });
    fitter.block(place.point(0.0, 0.0), place.point(length, depth), (bottom, bottom + HEADER), GREEN);
    fitter.level(place.point(0.0, 0.0), place.point(length, depth), bottom, GREEN);
    // the tube under its front
    fitter.lit_block(place.point(BOARD, depth - 0.1), place.point(length - BOARD, depth - 0.06), (bottom - 0.03, bottom), COLD_LIGHT);
    fitter.letters(place.point(length * 0.5, depth), place.rack.out, length, (bottom + HEADER * 0.5, HEADER_LETTERS), word, WHITE);
}

/// A fridge's glass doors, up to height `top`.
fn doors(place: &Place, fitter: &mut Fitter, top: f32) {
    let (length, depth) = (place.length, place.rack.depth);
    let count = (length / FRIDGE_DOOR).round().max(1.0) as usize;
    let width = length / count as f32;
    for index in 0..=count {
        let along = (width * index as f32).clamp(FRIDGE_BAR, length - FRIDGE_BAR);
        fitter.block(place.point(along - FRIDGE_BAR, depth - FRIDGE_BAR_DEPTH), place.point(along + FRIDGE_BAR, depth), (PLINTH, top), GRAPHITE);
        if index < count {
            // the handle, and the sheen of the glass
            let handle = along + width - 0.09;
            fitter.block(place.point(handle, depth), place.point(handle + 0.02, depth + 0.03), HANDLE, HANDLE_COLOR);
            let (start, end) = (place.point(along, depth - 0.01), place.point(along + width, depth - 0.01));
            let corners = [fitter.at(start, PLINTH), fitter.at(end, PLINTH), fitter.at(end, top), fitter.at(start, top)];
            fitter.glow.quad_with_corner_colors(corners, [[0; 3], GLASS_SHEEN, GLASS_SHEEN.map(|channel| channel * 2), GLASS_SHEEN], MATERIAL_ADDITIVE);
        }
    }
}
