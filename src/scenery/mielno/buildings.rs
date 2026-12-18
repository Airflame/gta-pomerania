//! The resort's look for generic buildings: which look a building gets (`restyle`), and the
//! extra geometry for it (`dress`): kiosks with loud signs, candy-coloured holiday cabins and
//! building sites with a tower crane. Apartment blocks are in `apartments`.

use super::giants::{beer_mug, flamingo, ice_cream};
use super::parts::{front_edge, hash_at, led_strip, longest_edge, sign_text};
use super::{apartments, BULBS, GOLD, LOUD, PINK, AQUA, STALL_WORDS, STEEL};
use crate::geometry;
use crate::osm::{tag, Tags};
use crate::render::{to_3d, Facade, Light, MeshBuilder, MATERIAL_ADDITIVE};
use crate::scenery::buildings::{out_normal, BuildingStyle, RoofShape};
use crate::scenery::shapes::{oriented_box, Frame};
use crate::world::{perp, pick};
use macroquad::math::{Vec2, Vec3};

/// Facades of the luxury apartment blocks: pearl, champagne, blush, ice mint, silver, cream.
const LUX: [[u8; 3]; 6] = [[246, 242, 236], [240, 226, 200], [250, 222, 222], [222, 240, 238], [236, 236, 244], [252, 236, 210]];
/// Gold-tinted frames for the glass towers.
const LUX_GLASS: [[u8; 3]; 3] = [[214, 180, 110], [196, 170, 130], [230, 206, 160]];
const LUX_ROOF: [u8; 3] = [196, 190, 182];
/// Holiday bungalows.
const CANDY: [[u8; 3]; 8] = [[255, 168, 204], [140, 228, 228], [255, 228, 130], [206, 170, 252], [166, 240, 186], [255, 186, 140], [255, 255, 255], [255, 140, 170]];
const CABIN_ROOF: [[u8; 3]; 5] = [[40, 160, 176], [196, 44, 64], [214, 60, 140], [236, 236, 240], [48, 60, 124]];
const KIOSK_ROOF: [u8; 3] = [236, 236, 240];
const BARE_CONCRETE_WALL: [u8; 3] = [178, 174, 170];
const BARE_CONCRETE_ROOF: [u8; 3] = [150, 146, 142];

/// How a building in the resort is dressed.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Look {
    /// hotels and apartment blocks: marble, gold and glass
    Lux,
    /// shops, kiosks and food stands
    Kiosk,
    /// holiday bungalows and houses
    Cabin,
    /// new apartment blocks going up: bare concrete, a sales banner and a tower crane
    Construction,
    Plain,
}

/// Buildings of at least this many levels are apartment blocks (or building sites for them);
/// shops of at most this many are kiosks, and small `building=yes` this low and small are cabins.
const MIN_LUX_LEVELS: f32 = 3.0;
const MAX_KIOSK_LEVELS: f32 = 2.0;
const MAX_CABIN_AREA: f32 = 160.0;
/// Blocks of at least this many levels are glass towers, this share of them.
const MIN_GLASS_TOWER_LEVELS: f32 = 5.0;
const GLASS_TOWER_SHARE: f32 = 0.55;

/// Restyles a generic building inside the resort zone. Explicit `building:colour` and
/// `roof:colour` tags are kept.
pub fn restyle(style: &mut BuildingStyle, tags: &Tags, area: f32, seed: f32, second_seed: f32) -> Look {
    let building = tag(tags, "building");
    let tourism = tag(tags, "tourism");
    let wall_tagged = tags.contains_key("building:colour");
    let roof_tagged = tags.contains_key("roof:colour");
    let shop = matches!(building, "retail" | "kiosk" | "commercial" | "supermarket" | "food_court") || tags.contains_key("shop");
    let look = if building == "construction" && style.levels >= MIN_LUX_LEVELS {
        Look::Construction
    } else if matches!(
        building,
        "church" | "chapel" | "public" | "school" | "kindergarten" | "train_station" | "garage" | "garages" | "shed" | "service" | "storage_tank" | "roof" | "construction" | "farm_auxiliary"
    ) {
        Look::Plain
    } else if building == "hotel" || matches!(tourism, "hotel" | "guest_house" | "apartment" | "hostel") || style.levels >= MIN_LUX_LEVELS {
        Look::Lux
    } else if shop && style.levels <= MAX_KIOSK_LEVELS {
        Look::Kiosk
    } else if style.house || matches!(building, "bungalow" | "cabin" | "chalet" | "static_caravan") || (building == "yes" && area < MAX_CABIN_AREA && style.levels <= MAX_KIOSK_LEVELS) {
        Look::Cabin
    } else {
        Look::Plain
    };
    match look {
        Look::Lux => {
            style.facade = if style.levels >= MIN_GLASS_TOWER_LEVELS && second_seed < GLASS_TOWER_SHARE { Facade::Glass } else { Facade::Modernist };
            if !wall_tagged {
                style.wall = if style.facade == Facade::Glass { pick(&LUX_GLASS, seed) } else { pick(&LUX, seed) };
            }
            if !tags.contains_key("roof:shape") {
                style.roof_shape = RoofShape::Flat;
            }
            if !roof_tagged {
                style.roof = LUX_ROOF;
            }
        }
        Look::Kiosk => {
            style.facade = Facade::Storefront;
            if !wall_tagged {
                style.wall = pick(&LOUD, seed);
            }
            if !roof_tagged {
                style.roof = KIOSK_ROOF;
            }
        }
        Look::Cabin => {
            if style.facade != Facade::Timber {
                style.facade = Facade::House;
            }
            if !wall_tagged {
                style.wall = pick(&CANDY, seed);
            }
            if !roof_tagged {
                style.roof = pick(&CABIN_ROOF, second_seed);
            }
        }
        Look::Construction => {
            style.facade = Facade::Prefab;
            style.wall = BARE_CONCRETE_WALL;
            style.roof_shape = RoofShape::Flat;
            style.roof = BARE_CONCRETE_ROOF;
        }
        Look::Plain => {}
    }
    look
}

/// Extra geometry for a restyled building: `outer` is the CCW footprint, `height` the wall height.
#[allow(clippy::too_many_arguments)]
pub fn dress(
    mesh: &mut MeshBuilder,
    glow: &mut MeshBuilder,
    outer: &[Vec2],
    look: Look,
    style: &BuildingStyle,
    height: f32,
    floor_height: f32,
    area: f32,
    street: &dyn Fn(Vec2, Vec2) -> bool,
) {
    match look {
        Look::Lux => apartments::apartment_block(mesh, glow, outer, style, height, floor_height, area, street),
        Look::Kiosk => kiosk(mesh, glow, outer, height, street),
        Look::Cabin => cabin(mesh, glow, outer, style, height),
        Look::Construction => building_site(mesh, glow, outer, height, floor_height, area, street),
        Look::Plain => {}
    }
}

/// Edges shorter than this get no lights.
const MIN_LIT_EDGE: f32 = 0.8;

/// The kiosk's sign box over a front at least this long: a share of the front (at most a
/// maximum) each side of its middle, this deep and tall, with a word on a light or yellow face.
const MIN_SIGN_FRONT: f32 = 2.5;
const SIGN_LENGTH_SHARE: f32 = 0.48;
const SIGN_MAX_HALF_LENGTH: f32 = 6.0;
const SIGN_FORWARD: f32 = 0.2;
const SIGN_HALF_DEPTH: f32 = 0.25;
const SIGN_HEIGHT: f32 = 1.6;
const SIGN_FACE_FORWARD: f32 = 0.47;
const SIGN_TEXT_SHARE: f32 = 0.95;
const SIGN_TEXT_HEIGHT: f32 = 0.8;
const SIGN_LETTER_HEIGHT: f32 = 1.1;
const SIGN_LETTERS: [[u8; 3]; 2] = [[255, 255, 240], [255, 236, 90]];
const SIGN_EDGE_BOTTOM: f32 = 0.02;
const SIGN_EDGE_TOP: f32 = 0.14;
/// String lights round the roof, just under its edge.
const ROOF_LIGHTS_OFFSET: f32 = 0.08;
const ROOF_LIGHTS_BOTTOM: f32 = 0.2;
const ROOF_LIGHTS_TOP: f32 = 0.08;
/// This share of kiosks gets a giant on the roof: an ice cream (the first part of it) or a beer mug.
const GIANT_SHARE: f32 = 0.4;
const ICE_CREAM_SHARE: f32 = 0.22;

/// A shop or kiosk: a big sign box over its front, string lights round its roof and the odd
/// giant ice cream or beer mug on top.
fn kiosk(mesh: &mut MeshBuilder, glow: &mut MeshBuilder, outer: &[Vec2], height: f32, street: &dyn Fn(Vec2, Vec2) -> bool) {
    let centre = geometry::centroid(outer);
    let (start, end, normal) = front_edge(outer, street);
    let length = start.distance(end);
    if length >= MIN_SIGN_FRONT {
        // a big sign box on the roof edge over the front
        let direction = (end - start) / length;
        let middle = (start + end) * 0.5;
        let half_length = (length * SIGN_LENGTH_SHARE).min(SIGN_MAX_HALF_LENGTH);
        let word = pick(&STALL_WORDS, hash_at(centre, 80));
        let box_color = pick(&LOUD, hash_at(centre, 81));
        oriented_box(mesh, middle + normal * SIGN_FORWARD, direction, half_length, SIGN_HALF_DEPTH, height, height + SIGN_HEIGHT, box_color, None);
        let letters = if hash_at(centre, 82) < 0.5 { SIGN_LETTERS[0] } else { SIGN_LETTERS[1] };
        sign_text(mesh, glow, middle + normal * SIGN_FACE_FORWARD, normal, half_length * SIGN_TEXT_SHARE, height + SIGN_TEXT_HEIGHT, SIGN_LETTER_HEIGHT, word, letters);
        led_strip(mesh, middle - direction * half_length, middle + direction * half_length, normal, SIGN_FACE_FORWARD, height + SIGN_EDGE_BOTTOM, height + SIGN_EDGE_TOP, PINK, AQUA);
    }
    // string lights around the roof
    let count = outer.len();
    for index in 0..count {
        let (from, to) = (outer[index], outer[(index + 1) % count]);
        if from.distance(to) > MIN_LIT_EDGE {
            led_strip(mesh, from, to, out_normal(from, to), ROOF_LIGHTS_OFFSET, height - ROOF_LIGHTS_BOTTOM, height - ROOF_LIGHTS_TOP, BULBS[index % 5], BULBS[(index + 2) % 5]);
        }
    }
    // the odd giant ice cream or beer mug on the roof
    let giant = hash_at(centre, 83);
    if giant < GIANT_SHARE && geometry::point_in_polygon(centre, outer) {
        if giant < ICE_CREAM_SHARE {
            ice_cream(mesh, glow, centre, height, 1.0);
        } else {
            beer_mug(mesh, centre, height, 1.0);
        }
    }
}

/// This share of cabins has fairy lights along the eaves, starting at a random bulb colour,
/// hung this far below the top of a pitched or a flat roof's walls, this tall.
const FAIRY_LIGHTS_SHARE: f32 = 0.7;
const FAIRY_LIGHTS_BELOW_PITCHED: f32 = 0.34;
const FAIRY_LIGHTS_BELOW_FLAT: f32 = 0.15;
const FAIRY_LIGHTS_HEIGHT: f32 = 0.09;
const FAIRY_LIGHTS_OFFSET: f32 = 0.07;
const FAIRY_GLOW_RADIUS: f32 = 7.0;
const FAIRY_GLOW: [u8; 3] = [18, 12, 10];
/// This share of cabins has a flamingo on the lawn, this far out from its longest wall.
const FLAMINGO_SHARE: f32 = 0.25;
const FLAMINGO_OFFSET: f32 = 1.8;

/// A holiday cabin: fairy lights along the eaves and a pink flamingo on the lawn.
fn cabin(mesh: &mut MeshBuilder, glow: &mut MeshBuilder, outer: &[Vec2], style: &BuildingStyle, height: f32) {
    let centre = geometry::centroid(outer);
    let count = outer.len();
    // fairy lights along the eaves on most of them
    if hash_at(centre, 84) < FAIRY_LIGHTS_SHARE {
        let first_color = (hash_at(centre, 85) * BULBS.len() as f32) as usize;
        let y = if style.roof_shape.is_pitched() { height - FAIRY_LIGHTS_BELOW_PITCHED } else { height - FAIRY_LIGHTS_BELOW_FLAT };
        for index in 0..count {
            let (from, to) = (outer[index], outer[(index + 1) % count]);
            if from.distance(to) > MIN_LIT_EDGE {
                led_strip(
                    mesh,
                    from,
                    to,
                    out_normal(from, to),
                    FAIRY_LIGHTS_OFFSET,
                    y - FAIRY_LIGHTS_HEIGHT,
                    y,
                    BULBS[(index + first_color) % 5],
                    BULBS[(index + first_color + 1) % 5],
                );
            }
        }
        glow.glow_fan(to_3d(centre, y), Vec3::X * FAIRY_GLOW_RADIUS, Vec3::Z * FAIRY_GLOW_RADIUS, FAIRY_GLOW, MATERIAL_ADDITIVE);
    }
    // a pink flamingo on the lawn
    if hash_at(centre, 86) < FLAMINGO_SHARE {
        let (from, to, _) = longest_edge(outer, |_, _| true, (outer[0], outer[1 % count], 0.0));
        let normal = out_normal(from, to);
        flamingo(mesh, (from + to) * 0.5 + normal * FLAMINGO_OFFSET, (to - from).normalize_or_zero(), 1.0, 0.0);
    }
}

const CONCRETE: [u8; 3] = [190, 186, 180];
const REBAR: [u8; 3] = [120, 70, 50];
const BANNER: [u8; 3] = [246, 244, 238];
const BANNER_TITLE: [u8; 3] = [20, 30, 80];
const BANNER_SUBTITLE: [u8; 3] = [200, 30, 60];

/// The unfinished top floor: bare columns about this far apart, set this far in from the walls,
/// with rebar sticking out of them.
const COLUMN_SPACING: f32 = 4.0;
const COLUMN_INSET: f32 = 0.3;
const COLUMN_HALF_WIDTH: f32 = 0.22;
const REBAR_LENGTH: f32 = 0.9;
const REBAR_HALF_WIDTH: f32 = 0.03;
/// The sales banner across a front at least this long, on buildings at least this tall: a share
/// of the front (at most a maximum) each side of its middle, from a share of the height up to
/// this much higher (keeping clear of the top), with a gold strip along the bottom.
const MIN_BANNER_FRONT: f32 = 8.0;
const MIN_BANNER_BUILDING_HEIGHT: f32 = 7.0;
const BANNER_OFFSET: f32 = 0.12;
const BANNER_LENGTH_SHARE: f32 = 0.45;
const BANNER_MAX_HALF_LENGTH: f32 = 14.0;
const BANNER_BOTTOM_SHARE: f32 = 0.45;
const BANNER_HEIGHT: f32 = 5.0;
const BANNER_CLEAR_OF_TOP: f32 = 0.5;
const BANNER_STRIP_HEIGHT: f32 = 0.5;
const BANNER_TEXT_OFFSET: f32 = 0.02;
/// The title: its width as a share of the banner's, its height below the top and letter height
/// as shares of the banner's height (at most a maximum); then the same for the subtitle.
const TITLE_WIDTH_SHARE: f32 = 0.92;
const TITLE_BELOW_TOP_SHARE: f32 = 0.36;
const TITLE_HEIGHT_SHARE: f32 = 0.4;
const TITLE_MAX_HEIGHT: f32 = 2.2;
const SUBTITLE_WIDTH_SHARE: f32 = 0.6;
const SUBTITLE_ABOVE_BOTTOM_SHARE: f32 = 0.3;
const SUBTITLE_HEIGHT_SHARE: f32 = 0.2;
const SUBTITLE_MAX_HEIGHT: f32 = 1.0;
/// Sites of at least this area get a tower crane this much taller than the building, its jib
/// a share of the footprint's length within limits.
const MIN_CRANE_SITE_AREA: f32 = 250.0;
const CRANE_ABOVE_BUILDING: f32 = 22.0;
const JIB_LENGTH_SHARE: f32 = 1.4;
const JIB_MIN_LENGTH: f32 = 18.0;
const JIB_MAX_LENGTH: f32 = 34.0;

/// A building site: an unfinished top floor of bare columns, a sales banner and a tower crane.
#[allow(clippy::too_many_arguments)]
fn building_site(mesh: &mut MeshBuilder, glow: &mut MeshBuilder, outer: &[Vec2], height: f32, floor_height: f32, area: f32, street: &dyn Fn(Vec2, Vec2) -> bool) {
    let centre = geometry::centroid(outer);
    let count = outer.len();
    for index in 0..count {
        let (start, end) = (outer[index], outer[(index + 1) % count]);
        let length = start.distance(end);
        let columns = (length / COLUMN_SPACING).ceil().max(1.0) as i32;
        let inward = -out_normal(start, end) * COLUMN_INSET;
        for column in 0..columns {
            let point = start + (end - start) * (column as f32 / columns as f32) + inward;
            oriented_box(mesh, point, (end - start) / length.max(1e-3), COLUMN_HALF_WIDTH, COLUMN_HALF_WIDTH, height, height + floor_height, CONCRETE, None);
            // rebar sticking out of the columns
            mesh.beam(to_3d(point, height + floor_height), to_3d(point, height + floor_height + REBAR_LENGTH), REBAR_HALF_WIDTH, REBAR);
        }
    }
    // the sales banner across the front
    let (start, end, normal) = front_edge(outer, street);
    let length = start.distance(end);
    if length >= MIN_BANNER_FRONT && height >= MIN_BANNER_BUILDING_HEIGHT {
        let direction = (end - start) / length;
        let middle = (start + end) * 0.5 + normal * BANNER_OFFSET;
        let half_length = (length * BANNER_LENGTH_SHARE).min(BANNER_MAX_HALF_LENGTH);
        let (bottom, top) = (height * BANNER_BOTTOM_SHARE, (height * BANNER_BOTTOM_SHARE + BANNER_HEIGHT).min(height - BANNER_CLEAR_OF_TOP));
        let (left, right) = (middle - direction * half_length, middle + direction * half_length);
        mesh.quad_with_corner_colors([to_3d(left, bottom), to_3d(right, bottom), to_3d(right, top), to_3d(left, top)], [BANNER; 4], 0);
        mesh.quad_with_corner_colors(
            [
                to_3d(middle - direction * half_length + normal * 0.01, bottom),
                to_3d(middle + direction * half_length + normal * 0.01, bottom),
                to_3d(middle + direction * half_length + normal * 0.01, bottom + BANNER_STRIP_HEIGHT),
                to_3d(middle - direction * half_length + normal * 0.01, bottom + BANNER_STRIP_HEIGHT),
            ],
            [GOLD; 4],
            0,
        );
        let banner_height = top - bottom;
        let text_centre = middle + normal * BANNER_TEXT_OFFSET;
        sign_text(
            mesh,
            glow,
            text_centre,
            normal,
            half_length * TITLE_WIDTH_SHARE,
            top - banner_height * TITLE_BELOW_TOP_SHARE,
            (banner_height * TITLE_HEIGHT_SHARE).min(TITLE_MAX_HEIGHT),
            "APARTAMENTY PREMIUM",
            BANNER_TITLE,
        );
        sign_text(
            mesh,
            glow,
            text_centre,
            normal,
            half_length * SUBTITLE_WIDTH_SHARE,
            bottom + banner_height * SUBTITLE_ABOVE_BOTTOM_SHARE,
            (banner_height * SUBTITLE_HEIGHT_SHARE).min(SUBTITLE_MAX_HEIGHT),
            "SPRZEDAŻ 24H",
            BANNER_SUBTITLE,
        );
    }
    // a tower crane standing in the building's core
    if area >= MIN_CRANE_SITE_AREA && geometry::point_in_polygon(centre, outer) {
        let frame = Frame::of(outer);
        tower_crane(mesh, glow, centre, frame.axis, height + CRANE_ABOVE_BUILDING, (frame.half_length * JIB_LENGTH_SHARE).clamp(JIB_MIN_LENGTH, JIB_MAX_LENGTH));
    }
}

const CRANE_YELLOW: [u8; 3] = [250, 200, 30];
const CAB: [u8; 3] = [240, 240, 236];
const COUNTERWEIGHT: [u8; 3] = [130, 130, 136];
const TROLLEY: [u8; 3] = [60, 60, 66];
const CABLE: [u8; 3] = [40, 40, 44];
const PALLET: [u8; 3] = [170, 120, 90];
const WARNING_LIGHT: [u8; 3] = [255, 30, 40];
const WARNING_GLOW: [u8; 3] = [110, 8, 14];

/// A yellow tower crane `top` tall: a lattice mast, a jib `jib` long along `direction` with a
/// trolley and hook, a counter-jib with its weights, a cab and a red light on top.
fn tower_crane(mesh: &mut MeshBuilder, glow: &mut MeshBuilder, base: Vec2, direction: Vec2, top: f32, jib: f32) {
    /// The mast: its half-width, the height of each lattice bay, and its members.
    const MAST_HALF_WIDTH: f32 = 0.9;
    const BAY_HEIGHT: f32 = 2.0;
    const CHORD_HALF_WIDTH: f32 = 0.09;
    const BRACE_HALF_WIDTH: f32 = 0.04;
    /// The cab to the side of the mast's top.
    const CAB_OFFSET: f32 = 1.3;
    const CAB_HALF_LENGTH: f32 = 1.0;
    const CAB_HALF_WIDTH: f32 = 0.7;
    const CAB_HEIGHT: f32 = 2.2;
    /// The jib and the counter-jib (a share of the jib's length) as two chords apart, braced
    /// from the mast's peak; ties run from the peak to their tips.
    const COUNTER_JIB_SHARE: f32 = 0.3;
    const JIB_CHORD_OFFSET: f32 = 0.6;
    const JIB_CHORD_HALF_WIDTH: f32 = 0.07;
    const BRACE_PEAK: f32 = 1.6;
    const BRACE_FOOT: f32 = 0.2;
    const BRACE_HALF_WIDTH_JIB: f32 = 0.06;
    const PEAK: f32 = 4.0;
    const PEAK_HALF_WIDTH: f32 = 0.1;
    const TIE_HALF_WIDTH: f32 = 0.03;
    /// The jib's lattice: a pair of diagonals every few metres, up to its top chord.
    const LATTICE_SPACING: f32 = 3.0;
    const LATTICE_REACH: f32 = 1.5;
    const LATTICE_HEIGHT: f32 = 0.9;
    const LATTICE_HALF_WIDTH: f32 = 0.03;
    /// The counterweights near the end of the counter-jib.
    const WEIGHTS_IN: f32 = 1.2;
    const WEIGHTS_HALF_LENGTH: f32 = 1.2;
    const WEIGHTS_HALF_WIDTH: f32 = 0.9;
    const WEIGHTS_HEIGHT: f32 = 1.6;
    /// The trolley a share of the way out along the jib, its cable down to a pallet of blocks at
    /// a share of the height.
    const TROLLEY_SHARE: f32 = 0.6;
    const TROLLEY_HALF_LENGTH: f32 = 0.5;
    const TROLLEY_HALF_WIDTH: f32 = 0.7;
    const TROLLEY_HEIGHT: f32 = 0.5;
    const CABLE_HALF_WIDTH: f32 = 0.025;
    const LOAD_HEIGHT_SHARE: f32 = 0.55;
    const PALLET_HALF_LENGTH: f32 = 0.7;
    const PALLET_HALF_WIDTH: f32 = 0.6;
    const PALLET_HEIGHT: f32 = 1.0;
    /// Red warning lights on the peak and the jib's tip.
    const PEAK_LIGHT_HALF_SIZE: f32 = 0.18;
    const TIP_LIGHT_HALF_SIZE: f32 = 0.15;
    const WARNING_GLOW_RADIUS: f32 = 1.6;

    let side = perp(direction);
    let corner = |index: i32| {
        base + direction * (if index == 0 || index == 3 { -MAST_HALF_WIDTH } else { MAST_HALF_WIDTH }) + side * (if index < 2 { -MAST_HALF_WIDTH } else { MAST_HALF_WIDTH })
    };
    for index in 0..4 {
        mesh.beam(to_3d(corner(index), 0.0), to_3d(corner(index), top), CHORD_HALF_WIDTH, CRANE_YELLOW);
    }
    let mut y = 0.0;
    while y < top - 0.1 {
        for index in 0..4 {
            let (from, to) = (corner(index), corner((index + 1) % 4));
            mesh.beam(to_3d(from, y), to_3d(to, y + BAY_HEIGHT), BRACE_HALF_WIDTH, CRANE_YELLOW);
        }
        y += BAY_HEIGHT;
    }
    // cab, jib and counter-jib
    oriented_box(mesh, base + side * CAB_OFFSET, direction, CAB_HALF_LENGTH, CAB_HALF_WIDTH, top - CAB_HEIGHT, top, CAB, None);
    let (counter_jib_end, jib_end) = (base - direction * (jib * COUNTER_JIB_SHARE), base + direction * jib);
    for offset in [-JIB_CHORD_OFFSET, JIB_CHORD_OFFSET] {
        mesh.beam(to_3d(counter_jib_end + side * offset, top), to_3d(jib_end + side * offset, top), JIB_CHORD_HALF_WIDTH, CRANE_YELLOW);
    }
    mesh.beam(to_3d(base, top + BRACE_PEAK), to_3d(jib_end, top + BRACE_FOOT), BRACE_HALF_WIDTH_JIB, CRANE_YELLOW);
    mesh.beam(to_3d(base, top + BRACE_PEAK), to_3d(counter_jib_end, top + BRACE_FOOT), BRACE_HALF_WIDTH_JIB, CRANE_YELLOW);
    let peak = to_3d(base, top + PEAK);
    mesh.beam(to_3d(base, top), peak, PEAK_HALF_WIDTH, CRANE_YELLOW);
    mesh.beam(peak, to_3d(jib_end, top), TIE_HALF_WIDTH, STEEL);
    mesh.beam(peak, to_3d(counter_jib_end, top), TIE_HALF_WIDTH, STEEL);
    let mut along = 0.0;
    while along < jib {
        let point = base + direction * along;
        mesh.beam(to_3d(point - side * JIB_CHORD_OFFSET, top), to_3d(point + direction * LATTICE_REACH, top + LATTICE_HEIGHT), LATTICE_HALF_WIDTH, CRANE_YELLOW);
        mesh.beam(to_3d(point + side * JIB_CHORD_OFFSET, top), to_3d(point + direction * LATTICE_REACH, top + LATTICE_HEIGHT), LATTICE_HALF_WIDTH, CRANE_YELLOW);
        along += LATTICE_SPACING;
    }
    oriented_box(mesh, counter_jib_end + direction * WEIGHTS_IN, direction, WEIGHTS_HALF_LENGTH, WEIGHTS_HALF_WIDTH, top - WEIGHTS_HEIGHT, top, COUNTERWEIGHT, None);
    // trolley, cable and a pallet of blocks
    let trolley = base + direction * (jib * TROLLEY_SHARE);
    oriented_box(mesh, trolley, direction, TROLLEY_HALF_LENGTH, TROLLEY_HALF_WIDTH, top - TROLLEY_HEIGHT, top, TROLLEY, None);
    mesh.beam(to_3d(trolley, top - TROLLEY_HEIGHT), to_3d(trolley, top * LOAD_HEIGHT_SHARE), CABLE_HALF_WIDTH, CABLE);
    oriented_box(mesh, trolley, direction, PALLET_HALF_LENGTH, PALLET_HALF_WIDTH, top * LOAD_HEIGHT_SHARE - PALLET_HEIGHT, top * LOAD_HEIGHT_SHARE, PALLET, None);
    mesh.glow_box(peak - Vec3::splat(PEAK_LIGHT_HALF_SIZE), peak + Vec3::splat(PEAK_LIGHT_HALF_SIZE), WARNING_LIGHT);
    mesh.glow_box(to_3d(jib_end, top) - Vec3::splat(TIP_LIGHT_HALF_SIZE), to_3d(jib_end, top) + Vec3::splat(TIP_LIGHT_HALF_SIZE), WARNING_LIGHT);
    glow.glow_fan(peak, Vec3::X * WARNING_GLOW_RADIUS, Vec3::Y * WARNING_GLOW_RADIUS, WARNING_GLOW, MATERIAL_ADDITIVE);
    glow.light(Light::beacon(peak + Vec3::Y * (PEAK_LIGHT_HALF_SIZE * 2.0), WARNING_LIGHT));
}
