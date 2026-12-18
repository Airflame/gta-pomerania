//! The resort's streets: gold double-globe lamps, palms with LED-wrapped trunks, billboards and
//! gold welcome arches on the roads into town.

use super::parts::{hash_at, led_strip, potted_palm, sign_text};
use super::{in_resort, AQUA, GOLD, GOLD_LIGHT, MARBLE, PINK, SIGN_COLORS, STEEL};
use crate::render::{to_3d, Light, MeshBuilder, MATERIAL_ADDITIVE, MATERIAL_GLOW, MATERIAL_POOL};
use crate::terrain::height;
use crate::scenery::shapes::{oriented_box, oriented_box_walls};
use crate::world::{palm, palm_trunk, perp, pick, point_at, polyline_length, scale_color, Chunks};
use macroquad::math::{Vec2, Vec3};

const GLOBE_LIGHT: [u8; 3] = [255, 236, 196];
const LAMP_GLOW: [u8; 3] = [130, 100, 60];
const ROAD_LIGHT: [u8; 3] = [110, 66, 62];

/// The lamp: a gold pole on a base, a crossbar this far each side of it carrying two globes,
/// and a spire on top.
const LAMP_POLE_HEIGHT: f32 = 5.8;
const LAMP_SIDES: usize = 8;
const LAMP_BASE_RADIUS: f32 = 0.28;
const LAMP_BASE_TOP_RADIUS: f32 = 0.22;
const LAMP_BASE_HEIGHT: f32 = 0.7;
const LAMP_POLE_RADIUS: f32 = 0.1;
const LAMP_POLE_TOP_RADIUS: f32 = 0.08;
const LAMP_ARM_REACH: f32 = 0.9;
const LAMP_ARM_BELOW_TOP: f32 = 0.1;
const LAMP_ARM_HALF_WIDTH: f32 = 0.05;
const GLOBE_ABOVE_TOP: f32 = 0.3;
const GLOBE_RADIUS: f32 = 0.3;
const SPIRE_RADIUS: f32 = 0.12;
const SPIRE_HEIGHT: f32 = 0.8;
/// The glow round the globes, and the gold-pink pool of light on the road: a share of the road's
/// half-width out from its centre, reaching across a share of it (plus a margin, at most a maximum).
const LAMP_GLOW_ABOVE_TOP: f32 = 0.25;
const LAMP_GLOW_HALF_WIDTH: f32 = 2.0;
const LAMP_GLOW_HALF_HEIGHT: f32 = 1.6;
const POOL_OUT_SHARE: f32 = 0.35;
const POOL_LIFT: f32 = 0.07;
const POOL_HALF_LENGTH: f32 = 8.0;
const POOL_WIDTH_SHARE: f32 = 0.95;
const POOL_WIDTH_MARGIN: f32 = 0.8;
const POOL_MAX_HALF_WIDTH: f32 = 7.0;
/// The light of the globe on the road's side: this bright (times its colour), reaching this far
/// (m), in a cone of this half angle (radians).
const LIGHT_BRIGHTNESS: f32 = 4.0;
const LIGHT_RANGE: f32 = 24.0;
const LIGHT_CONE: f32 = 1.2;

/// A gold double-globe street lamp at `foot`, its crossbar towards `head`, with a gold-pink pool
/// of light on the road (centre `road`, direction `direction`, `outwards` towards the lamp's side,
/// half-width `half_width`, its surface at `road_height`).
#[allow(clippy::too_many_arguments)]
pub fn lamp(chunks: &mut Chunks, foot: Vec2, head: Vec2, road: Vec2, direction: Vec2, outwards: Vec2, half_width: f32, road_height: f32) {
    let pole_top = LAMP_POLE_HEIGHT;
    {
        let mesh = chunks.on_ground(foot);
        mesh.frustum(foot, LAMP_BASE_RADIUS, LAMP_BASE_TOP_RADIUS, 0.0, LAMP_BASE_HEIGHT, LAMP_SIDES, 0.0, GOLD, None);
        mesh.frustum(foot, LAMP_POLE_RADIUS, LAMP_POLE_TOP_RADIUS, LAMP_BASE_HEIGHT, pole_top, LAMP_SIDES, 0.0, GOLD, None);
        let arm = (head - foot).normalize_or_zero();
        let (near, far) = (foot + arm * LAMP_ARM_REACH, foot - arm * LAMP_ARM_REACH);
        mesh.beam(to_3d(near, pole_top - LAMP_ARM_BELOW_TOP), to_3d(far, pole_top - LAMP_ARM_BELOW_TOP), LAMP_ARM_HALF_WIDTH, GOLD);
        for globe_point in [near, far] {
            globe(mesh, globe_point, pole_top + GLOBE_ABOVE_TOP, GLOBE_RADIUS, GLOBE_LIGHT);
        }
        mesh.frustum(foot, SPIRE_RADIUS, 0.0, pole_top, pole_top + SPIRE_HEIGHT, 6, 0.0, GOLD, None);
    }
    let road_side_globe = foot + (head - foot).normalize_or_zero() * LAMP_ARM_REACH;
    chunks.light(Light::downward(to_3d(road_side_globe, height(foot) + pole_top + GLOBE_ABOVE_TOP), GLOBE_LIGHT, LIGHT_BRIGHTNESS, LIGHT_RANGE, LIGHT_CONE));
    let glow = chunks.glow_on_ground(foot);
    for axis in [Vec3::X, Vec3::Z] {
        glow.glow_fan(to_3d(foot, pole_top + LAMP_GLOW_ABOVE_TOP), axis * LAMP_GLOW_HALF_WIDTH, Vec3::Y * LAMP_GLOW_HALF_HEIGHT, LAMP_GLOW, MATERIAL_ADDITIVE);
    }
    let pool = road + outwards * (half_width * POOL_OUT_SHARE);
    glow.glow_fan(
        to_3d(pool, road_height + POOL_LIFT),
        Vec3::new(direction.x, 0.0, direction.y) * POOL_HALF_LENGTH,
        Vec3::new(outwards.x, 0.0, outwards.y) * (half_width * POOL_WIDTH_SHARE + POOL_WIDTH_MARGIN).min(POOL_MAX_HALF_WIDTH),
        ROAD_LIGHT,
        MATERIAL_POOL,
    );
}

/// A self-lit round lamp globe of `radius` centred at height `y`: a bowl, a dome and a finial.
fn globe(mesh: &mut MeshBuilder, point: Vec2, y: f32, radius: f32, color: [u8; 3]) {
    const SIDES: usize = 8;
    /// The globe narrows to this share of its radius at the bottom and top, this far (as a share
    /// of the radius) below and above its middle; its finial reaches higher.
    const NECK_SHARE: f32 = 0.45;
    const HALF_HEIGHT_SHARE: f32 = 0.7;
    const FINIAL_SHARE: f32 = 0.95;
    let first_vertex = mesh.vertices.len();
    mesh.frustum(point, radius * NECK_SHARE, radius, y - radius * HALF_HEIGHT_SHARE, y, SIDES, 0.0, color, None);
    mesh.frustum(point, radius, radius * NECK_SHARE, y, y + radius * HALF_HEIGHT_SHARE, SIDES, 0.0, color, None);
    mesh.frustum(point, radius * NECK_SHARE, 0.0, y + radius * HALF_HEIGHT_SHARE, y + radius * FINIAL_SHARE, SIDES, 0.0, color, None);
    mesh.mark_self_lit(first_vertex, color);
}

const VIOLET: [u8; 3] = [190, 110, 255];
/// LED bands round the trunk at these shares of its height, alternating two colours; an uplight
/// under the crown.
const LED_BAND_SHARES: [f32; 5] = [0.12, 0.27, 0.42, 0.57, 0.72];
const LED_BAND_HALF_WIDTH: f32 = 0.3;
const LED_BAND_HALF_HEIGHT: f32 = 0.05;
const UPLIGHT_BELOW_TOP: f32 = 0.4;
const UPLIGHT_RADIUS: f32 = 3.5;
const UPLIGHT_BRIGHTNESS: f32 = 0.18;
/// The uplight itself: on the ground this far east of the trunk, this high (m), aimed at the
/// glow under the crown, in its colour times this bright, reaching this far past the crown (m) in
/// a cone of this half angle (radians).
const UPLIGHT_OUT: f32 = 1.2;
const UPLIGHT_HEIGHT: f32 = 0.15;
const UPLIGHT_LIGHT_BRIGHTNESS: f32 = 22.0;
const UPLIGHT_PAST_CROWN: f32 = 4.0;
const UPLIGHT_CONE: f32 = 0.4;
/// The uplight falls off this gently (see `Light::falloff`): it is aimed at the crown, far up.
const UPLIGHT_FALLOFF: f32 = 1.5;

/// A palm with LED bands wrapped round the trunk and a coloured uplight.
fn led_palm(chunks: &mut Chunks, point: Vec2) {
    let (variant_seed, size_seed) = (hash_at(point, 3), hash_at(point, 4));
    palm(chunks.on_ground(point), point, variant_seed, size_seed);
    let trunk = palm_trunk(point, variant_seed, size_seed);
    let colors = if hash_at(point, 90) < 0.5 { (PINK, AQUA) } else { (GOLD_LIGHT, VIOLET) };
    let mesh = chunks.on_ground(point);
    let half_band = Vec3::new(LED_BAND_HALF_WIDTH, LED_BAND_HALF_HEIGHT, LED_BAND_HALF_WIDTH);
    for (index, share) in LED_BAND_SHARES.iter().enumerate() {
        let centre = trunk(*share);
        let color = if index % 2 == 0 { colors.0 } else { colors.1 };
        mesh.glow_box(centre - half_band, centre + half_band, color);
    }
    let top = trunk(1.0);
    chunks.glow_on_ground(point).glow_fan(
        top - Vec3::Y * UPLIGHT_BELOW_TOP,
        Vec3::X * UPLIGHT_RADIUS,
        Vec3::Z * UPLIGHT_RADIUS,
        scale_color(colors.0, UPLIGHT_BRIGHTNESS),
        MATERIAL_POOL,
    );
    let lamp = to_3d(point + Vec2::X * UPLIGHT_OUT, UPLIGHT_HEIGHT);
    let crown = top - Vec3::Y * UPLIGHT_BELOW_TOP;
    let range = lamp.distance(crown) + UPLIGHT_PAST_CROWN;
    let uplight = Light::aimed(lamp, crown - lamp, colors.0, UPLIGHT_LIGHT_BRIGHTNESS, range, UPLIGHT_CONE);
    chunks.glow_on_ground(point).light(Light { falloff: UPLIGHT_FALLOFF, ..uplight });
}

/// Palms stand in pairs every few metres, from a little way in to a little before the end, this
/// far beyond the road's edges.
const PALM_SPACING: f32 = 17.0;
const FIRST_PALM: f32 = 7.0;
const LAST_PALM_MARGIN: f32 = 4.0;
const PALM_SETBACK: f32 = 3.2;

/// Palms in rows along both sides of a road (of `half_width`) in the resort. `blocked` rejects
/// spots in buildings or on other roads. Returns how many there are.
pub fn road_palms(chunks: &mut Chunks, points: &[Vec2], half_width: f32, blocked: &dyn Fn(Vec2) -> bool) -> usize {
    let mut placed = 0;
    let mut distance = FIRST_PALM;
    let total = polyline_length(points);
    while distance < total - LAST_PALM_MARGIN {
        let (point, direction) = point_at(points, distance);
        for side in [-1.0f32, 1.0] {
            let spot = point + perp(direction) * (side * (half_width + PALM_SETBACK));
            if in_resort(spot) && !blocked(spot) {
                led_palm(chunks, spot);
                placed += 1;
            }
        }
        distance += PALM_SPACING;
    }
    placed
}

/// Billboard slogans: a title and a line under it.
const BILLBOARDS: [(&str, &str); 12] = [
    ("APARTAMENTY", "Z WIDOKIEM NA MORZE"),
    ("DISCO", "CO NOC DO RANA"),
    ("MIELNO ♥", "MIĘDZY DWOMA WODAMI"),
    ("LUNAPARK", "OTWARTE 24H"),
    ("KASYNO", "VIP ROOM"),
    ("SPA & WELLNESS", "PREMIUM"),
    ("GOFRY", "NAJLEPSZE NAD MORZEM"),
    ("HOTEL *****", "ALL INCLUSIVE"),
    ("KARAOKE", "KAŻDEJ NOCY"),
    ("AQUAPARK", "ZJEŻDŻALNIE"),
    ("SMAŻALNIA", "ŚWIEŻA RYBA"),
    ("PENTHOUSE", "NA SPRZEDAŻ"),
];
const BILLBOARD_BACKGROUNDS: [[u8; 3]; 4] = [[110, 14, 80], [18, 30, 110], [24, 20, 34], [120, 60, 10]];
const BILLBOARD_FRAME: [u8; 3] = [40, 40, 48];
const SUBTITLE: [u8; 3] = [255, 255, 255];
/// Billboards stand about every 150 m on alternating sides, from a way in to a way before the
/// end, this far from the road's centre, where there is room of their size.
const BILLBOARD_SPACING: f32 = 150.0;
const FIRST_BILLBOARD: f32 = 60.0;
const LAST_BILLBOARD_MARGIN: f32 = 20.0;
const BILLBOARD_SETBACK: f32 = 12.0;
const BILLBOARD_HALF_LENGTH: f32 = 4.6;
const BILLBOARD_ROOM_HALF_WIDTH: f32 = 1.0;

/// Billboards on poles along a main road in the resort, where `clear` finds room. Returns how
/// many there are.
pub(super) fn billboards(chunks: &mut Chunks, points: &[Vec2], clear: &dyn Fn(Vec2, Vec2, f32, f32) -> bool) -> usize {
    /// Two poles this far each side of the middle, carrying the frame.
    const POLE_OFFSET: f32 = 2.4;
    const POLE_TOP: f32 = 6.6;
    const POLE_HALF_WIDTH: f32 = 0.16;
    const FRAME_HALF_DEPTH: f32 = 0.2;
    const FRAME_BOTTOM: f32 = 6.4;
    const FRAME_TOP: f32 = 10.6;
    /// The lit poster on its face, with LED strips along its top and bottom.
    const POSTER_OUT: f32 = 0.21;
    const POSTER_HALF_LENGTH: f32 = 4.45;
    const POSTER_BOTTOM: f32 = 6.55;
    const POSTER_TOP: f32 = 10.45;
    const STRIP_OFFSET: f32 = 0.01;
    const TOP_STRIP_BOTTOM: f32 = 10.3;
    const BOTTOM_STRIP_TOP: f32 = 6.7;
    const TEXT_OUT: f32 = 0.23;
    const TEXT_HALF_LENGTH: f32 = 4.2;
    const TITLE_HEIGHT: f32 = 9.1;
    const TITLE_LETTER_HEIGHT: f32 = 1.9;
    const SUBTITLE_HEIGHT: f32 = 7.4;
    const SUBTITLE_LETTER_HEIGHT: f32 = 0.8;
    /// The poster's glow on the ground in front of it.
    const GLOW_OUT: f32 = 2.0;
    const GLOW_HEIGHT: f32 = 8.5;
    const GLOW_HALF_WIDTH: f32 = 6.0;
    const GLOW_HALF_HEIGHT: f32 = 4.0;
    const GLOW_BRIGHTNESS: f32 = 0.5;

    let total = polyline_length(points);
    let mut distance = FIRST_BILLBOARD;
    let mut index = 0;
    let mut placed = 0;
    while distance < total - LAST_BILLBOARD_MARGIN {
        let (point, direction) = point_at(points, distance);
        distance += BILLBOARD_SPACING;
        index += 1;
        let side = if index % 2 == 0 { 1.0 } else { -1.0 };
        let outwards = perp(direction) * side;
        let centre = point + outwards * BILLBOARD_SETBACK;
        if !clear(centre, direction, BILLBOARD_HALF_LENGTH, BILLBOARD_ROOM_HALF_WIDTH) {
            continue;
        }
        let mut mesh = MeshBuilder::new();
        let mut glow = MeshBuilder::new();
        let (title, subtitle) = pick(&BILLBOARDS, hash_at(centre, 95));
        let facing = -outwards;
        for offset in [-POLE_OFFSET, POLE_OFFSET] {
            mesh.beam(to_3d(centre + direction * offset, 0.0), to_3d(centre + direction * offset, POLE_TOP), POLE_HALF_WIDTH, STEEL);
        }
        oriented_box(&mut mesh, centre, direction, BILLBOARD_HALF_LENGTH, FRAME_HALF_DEPTH, FRAME_BOTTOM, FRAME_TOP, BILLBOARD_FRAME, None);
        let background = pick(&BILLBOARD_BACKGROUNDS, hash_at(centre, 96));
        let face = centre + facing * POSTER_OUT;
        let (left, right) = (face - direction * POSTER_HALF_LENGTH, face + direction * POSTER_HALF_LENGTH);
        mesh.quad_with_corner_colors([to_3d(left, POSTER_BOTTOM), to_3d(right, POSTER_BOTTOM), to_3d(right, POSTER_TOP), to_3d(left, POSTER_TOP)], [background; 4], MATERIAL_GLOW);
        led_strip(&mut mesh, left, right, facing, STRIP_OFFSET, TOP_STRIP_BOTTOM, POSTER_TOP, GOLD_LIGHT, PINK);
        led_strip(&mut mesh, left, right, facing, STRIP_OFFSET, POSTER_BOTTOM, BOTTOM_STRIP_TOP, PINK, GOLD_LIGHT);
        let text_centre = centre + facing * TEXT_OUT;
        sign_text(&mut mesh, &mut glow, text_centre, facing, TEXT_HALF_LENGTH, TITLE_HEIGHT, TITLE_LETTER_HEIGHT, title, pick(&SIGN_COLORS, hash_at(centre, 97)));
        sign_text(&mut mesh, &mut glow, text_centre, facing, TEXT_HALF_LENGTH, SUBTITLE_HEIGHT, SUBTITLE_LETTER_HEIGHT, subtitle, SUBTITLE);
        glow.glow_fan(
            to_3d(centre + facing * GLOW_OUT, GLOW_HEIGHT),
            Vec3::new(direction.x, 0.0, direction.y) * GLOW_HALF_WIDTH,
            Vec3::Y * GLOW_HALF_HEIGHT,
            scale_color(background, GLOW_BRIGHTNESS),
            MATERIAL_ADDITIVE,
        );
        chunks.on_ground(centre).append(&mesh);
        chunks.glow_on_ground(centre).append(&glow);
        placed += 1;
    }
    placed
}

/// The welcome signs, chosen by the arch's `sign`.
const ARCH_SIGNS: [&str; 3] = ["WITAMY W MIELNIE", "MIĘDZY DWOMA WODAMI", "WITAMY W UNIEŚCIU"];
const ARCH_BEAM: [u8; 3] = [36, 30, 52];
const ARCH_GLOW: [u8; 3] = [80, 60, 20];
/// The floodlight on each pillar: in its hue times this bright.
const PILLAR_LIGHT_BRIGHTNESS: f32 = 2.0;

/// A gold welcome arch over a road at `centre` along `direction`: two pillars with palms on top
/// and a sign across, `sign` choosing its text.
pub(super) fn arch(mesh: &mut MeshBuilder, glow: &mut MeshBuilder, walls: &mut Vec<(Vec2, Vec2)>, centre: Vec2, direction: Vec2, sign: u32) {
    /// The pillars stand this far each side of the road's centre: gold shafts on marble bases,
    /// with marble caps carrying potted palms.
    const SPAN: f32 = 8.2;
    const PILLAR_HALF_WIDTH: f32 = 0.7;
    const PILLAR_HEIGHT: f32 = 9.0;
    const BASE_HALF_WIDTH: f32 = 0.95;
    const BASE_HEIGHT: f32 = 0.8;
    const CAP_TOP: f32 = 9.4;
    const PALM_HEIGHT: f32 = 4.2;
    /// The palms on the two pillars lean differently: their seeds.
    const PALM_SEED: f32 = 0.3;
    const PALM_SEED_STEP: f32 = 0.2;
    const PILLAR_GLOW_HEIGHT: f32 = 4.5;
    const PILLAR_GLOW_HALF_WIDTH: f32 = 2.5;
    const PILLAR_GLOW_HALF_HEIGHT: f32 = 5.5;
    /// The sign beam across the road, with letters on both faces and LED edges.
    const BEAM_HALF_DEPTH: f32 = 0.4;
    const BEAM_BOTTOM: f32 = 6.4;
    const BEAM_TOP: f32 = 8.6;
    const TEXT_OUT: f32 = 0.41;
    const TEXT_END_MARGIN: f32 = 0.8;
    const TEXT_HEIGHT: f32 = 7.5;
    const LETTER_HEIGHT: f32 = 1.4;
    const STRIP_OFFSET: f32 = 0.42;
    const UPPER_STRIP_BOTTOM: f32 = 8.4;
    const UPPER_STRIP_TOP: f32 = 8.55;
    const LOWER_STRIP_BOTTOM: f32 = 6.45;
    const LOWER_STRIP_TOP: f32 = 6.6;

    let across = perp(direction);
    for side in [-1.0f32, 1.0] {
        let pillar = centre + across * (SPAN * side);
        oriented_box(mesh, pillar, direction, PILLAR_HALF_WIDTH, PILLAR_HALF_WIDTH, 0.0, PILLAR_HEIGHT, GOLD, None);
        oriented_box(mesh, pillar, direction, BASE_HALF_WIDTH, BASE_HALF_WIDTH, 0.0, BASE_HEIGHT, MARBLE, None);
        oriented_box(mesh, pillar, direction, BASE_HALF_WIDTH, BASE_HALF_WIDTH, PILLAR_HEIGHT, CAP_TOP, MARBLE, None);
        potted_palm(mesh, pillar, CAP_TOP, PALM_HEIGHT, PALM_SEED + side * PALM_SEED_STEP);
        oriented_box_walls(walls, pillar, direction, BASE_HALF_WIDTH, BASE_HALF_WIDTH);
        let lit = to_3d(pillar, PILLAR_GLOW_HEIGHT);
        glow.glow_fan(lit, Vec3::new(across.x, 0.0, across.y) * PILLAR_GLOW_HALF_WIDTH, Vec3::Y * PILLAR_GLOW_HALF_HEIGHT, ARCH_GLOW, MATERIAL_POOL);
        let out = Vec3::new(direction.x, 0.0, direction.y);
        glow.light(Light::floodlight(lit, out, PILLAR_GLOW_HALF_WIDTH, PILLAR_GLOW_HALF_HEIGHT, 0.0, ARCH_GLOW, PILLAR_LIGHT_BRIGHTNESS));
    }
    oriented_box(mesh, centre, across, SPAN, BEAM_HALF_DEPTH, BEAM_BOTTOM, BEAM_TOP, ARCH_BEAM, None);
    let (start, end) = (centre - across * SPAN, centre + across * SPAN);
    let text = ARCH_SIGNS[sign as usize % ARCH_SIGNS.len()];
    for facing in [direction, -direction] {
        sign_text(mesh, glow, centre + facing * TEXT_OUT, facing, SPAN - TEXT_END_MARGIN, TEXT_HEIGHT, LETTER_HEIGHT, text, GOLD_LIGHT);
        led_strip(mesh, start, end, facing, STRIP_OFFSET, UPPER_STRIP_BOTTOM, UPPER_STRIP_TOP, PINK, AQUA);
        led_strip(mesh, start, end, facing, STRIP_OFFSET, LOWER_STRIP_BOTTOM, LOWER_STRIP_TOP, AQUA, PINK);
    }
}
