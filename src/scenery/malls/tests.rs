use super::fronts::FrontPiece;
use super::layout::{Cell, Layout};
use super::plan::Plan;
use super::*;
use macroquad::math::Vec2;

const PLANS: [&Plan; 2] = [&forum::PLAN, &emka::PLAN];

/// People's collisions are tested this high above their feet, m.
const CHEST_HEIGHT: f32 = 0.5;

/// The character of a plan's grid at a point of its frame (u, v) on a storey.
fn character_at(plan: &Plan, storey: usize, u: f32, v: f32) -> char {
    let column = ((u - plan.origin.0) / CELL).floor() as usize;
    let row = ((v - plan.origin.1) / CELL).floor() as usize;
    plan.storeys[storey].get(row).and_then(|line| line.chars().nth(column)).unwrap_or(' ')
}

/// A rectangle covering the whole of a plan's grid, as a stand-in footprint (centred on the
/// frame's origin, so that its frame is the plan's, with the world's axes).
fn whole_grid(plan: &Plan) -> Vec<Vec2> {
    let columns = plan.storeys[0][0].chars().count() as f32;
    let rows = plan.storeys[0].len() as f32;
    let (u, v) = plan.origin;
    let half_length = u.abs().max((u + columns * CELL).abs());
    let half_width = v.abs().max((v + rows * CELL).abs());
    vec![Vec2::new(-half_length, -half_width), Vec2::new(half_length, -half_width), Vec2::new(half_length, half_width), Vec2::new(-half_length, half_width)]
}

#[test]
fn grids_are_rectangular_and_name_their_units() {
    for plan in PLANS {
        let width = plan.storeys[0][0].chars().count();
        for storey in plan.storeys {
            assert_eq!(storey.len(), plan.storeys[0].len(), "{}: both storeys have as many rows", plan.name);
            for line in storey {
                assert_eq!(line.chars().count(), width, "{}: every row is as wide", plan.name);
                for character in line.chars().filter(|character| !" .*o#".contains(*character)) {
                    assert!(plan.unit_index(character).is_some(), "{}: unit {character:?} is named", plan.name);
                }
            }
        }
        for (index, unit) in plan.units.iter().enumerate() {
            assert_eq!(plan.unit_index(unit.id), Some(index), "{}: unit {:?} is listed once", plan.name, unit.id);
        }
    }
}

/// Escalators start on the mall's floor under a void and end at the void's edge, where the upper
/// floor goes on.
#[test]
fn escalators_rise_through_voids_onto_the_upper_floor() {
    for plan in PLANS {
        for escalator in plan.escalators {
            let (along, across) = escalator.climbs.direction();
            let (u, v) = escalator.foot;
            let at = |distance: f32, storey: usize| character_at(plan, storey, u + along * distance, v + across * distance);
            assert_eq!(at(0.1, 0), '.', "{}: the foot at {:?} is on the mall's floor", plan.name, escalator.foot);
            assert_eq!(at(0.1, 1), 'o', "{}: the foot at {:?} is under a void", plan.name, escalator.foot);
            assert_eq!(at(decor::ESCALATOR_RUN - 0.1, 1), 'o', "{}: the escalator at {:?} runs through the void", plan.name, escalator.foot);
            assert!(matches!(at(decor::ESCALATOR_RUN + 0.1, 1), '.' | '*'), "{}: the escalator at {:?} arrives on the floor", plan.name, escalator.foot);
        }
    }
}

#[test]
fn cells_are_clipped_to_the_footprint() {
    let footprint = vec![Vec2::new(-170.0, -100.0), Vec2::new(170.0, -100.0), Vec2::new(170.0, 2.0), Vec2::new(-170.0, 2.0)];
    let layout = Layout::new(&forum::PLAN, vec![footprint]);
    // the frame of a lone rectangle is centred on it, so its edge runs at v = 51 in the frame
    let edge = layout.grid.frame.local(Vec2::new(0.0, 2.0)).y;
    let (column, row) = layout.grid.cell_at(layout.point(0.0, edge - 1.0)).unwrap();
    let area: f32 = layout.clip_cell(column, row).iter().map(|piece| geometry::signed_area(piece)).sum();
    let inside = edge - (forum::PLAN.origin.1 + row as f32 * CELL);
    assert!((area - inside * CELL).abs() < 1e-2, "the cell keeps the part inside: {area} m², not {}", inside * CELL);
    let pieces = layout.clip_segment(layout.point(0.0, edge - 10.0), layout.point(0.0, edge + 10.0));
    assert_eq!(pieces.len(), 1);
    assert!((pieces[0].0.distance(pieces[0].1) - 10.0).abs() < 1e-2, "half the segment is inside");
}

/// Each plan builds on a stand-in footprint: outside, with its doors closed in the walls and
/// leading onto the ground floor inside; and inside, an interior that can be walked: up an
/// escalator, and along the upper floor.
#[test]
fn plans_build_into_walkable_interiors() {
    for plan in PLANS {
        let layout = Layout::new(plan, vec![whole_grid(plan)]);
        let (mut chunks, mut walls, mut map, mut doorsteps) = (Chunks::default(), Vec::new(), Map2D::default(), Vec::new());
        let doors = build_outside(&mut chunks, &mut walls, &mut map, &mut doorsteps, &layout);
        assert!(!walls.is_empty() && !map.triangles.is_empty());
        assert_eq!(doors.len(), plan.entrances.len(), "{}: a door at each entrance", plan.name);
        assert_eq!(doorsteps.len(), 2 * doors.len(), "{}: a landing and steps at each door", plan.name);
        let mut inside = Chunks::new(Keep::All);
        let interior = build_inside(&mut inside, &layout);

        let base = layout.base;
        for door in &doors {
            let threshold = door.outside;
            let closed = |point: Vec2| walls.iter().any(|(start, end)| geometry::closest_point_on_segment(point, *start, *end).0.distance(point) < 1e-3);
            assert!(closed(threshold.centre), "{}: the door at {} is closed", plan.name, threshold.centre);
            let against = threshold.centre + threshold.out * 0.4;
            let passage = door.enter(against, base, 0.0, 0.35, -threshold.out).expect("walking into the door goes in");
            // (the stand-in footprint reaches past the grid on some sides)
            if layout.cell_at(0, passage.position) != Cell::Outside {
                assert_eq!(interior.floor_height(passage.position, base), Some(base), "{}: inside the door at {}", plan.name, threshold.centre);
            }
        }
        let escalator = &plan.escalators[0];
        let (along, across) = escalator.climbs.direction();
        let point = |distance: f32| layout.point(escalator.foot.0 + along * distance, escalator.foot.1 + across * distance);
        assert_eq!(interior.floor_height(point(-1.0), base), Some(base), "{}: the ground floor before the escalator", plan.name);
        let halfway = interior.floor_height(point(decor::ESCALATOR_RUN * 0.5), base + STOREY_HEIGHT * 0.5).unwrap();
        assert!((halfway - (base + STOREY_HEIGHT * 0.5)).abs() < 1e-3, "{}: halfway up the escalator, {halfway}", plan.name);
        let conveyor = interior.conveyor(point(decor::ESCALATOR_RUN * 0.5), halfway);
        assert!(conveyor.length() > 0.0, "{}: the escalator carries people", plan.name);
        // the ride up is clear, and there is no walking in under the low end
        let chest = |distance: f32| base + STOREY_HEIGHT * (distance / decor::ESCALATOR_RUN).clamp(0.0, 1.0) + CHEST_HEIGHT;
        for step in 0..=decor::ESCALATOR_RUN as usize {
            let distance = step as f32;
            assert_eq!(interior.raycast(point(distance - 1.0), point(distance), chest(distance)), 1.0, "{}: the escalator is clear {distance} m up", plan.name);
        }
        assert!(interior.raycast(point(decor::ESCALATOR_RUN), point(0.5), base + CHEST_HEIGHT) < 1.0, "{}: the escalator is closed from below", plan.name);
        let top = base + floor_of(1);
        assert_eq!(interior.floor_height(point(decor::ESCALATOR_RUN + 1.0), top), Some(top), "{}: the upper floor after it", plan.name);
        assert_eq!(interior.storey_at(point(decor::ESCALATOR_RUN + 1.0), top), Some(1));
        assert_eq!(interior.ceiling_above(point(-1.0), base + 1.0), Some(base + ROOF), "{}: open to the roof over the void", plan.name);
    }
}

#[test]
fn front_pieces_join_into_runs() {
    let piece = |start: f32, end: f32| FrontPiece { storey: 0, unit: 3, start: Vec2::new(start, 0.0), end: Vec2::new(end, 0.0), facing_void: false };
    let runs = fronts::runs(vec![piece(4.0, 8.0), piece(0.0, 4.0), piece(12.0, 16.0)]);
    let mut lengths: Vec<f32> = runs.iter().map(|run| run.start.distance(run.end)).collect();
    lengths.sort_by(f32::total_cmp);
    assert_eq!(lengths, [4.0, 8.0]);
    assert_eq!(fronts::subtract(10.0, &[(2.0, 3.0), (9.0, 12.0)]), [(0.0, 2.0), (3.0, 9.0)]);
}

#[test]
fn cells_outside_the_footprint_are_outside() {
    let layout = Layout::new(&emka::PLAN, vec![whole_grid(&emka::PLAN)]);
    assert_eq!(layout.cell(0, -1, 0), Cell::Outside);
    assert_eq!(layout.cell(1, 0, layout.grid.rows as i64), Cell::Outside);
}

/// A rectangle from `low` to `high`, CCW.
fn rectangle(low: Vec2, high: Vec2) -> Vec<Vec2> {
    vec![low, Vec2::new(high.x, low.y), high, Vec2::new(low.x, high.y)]
}

/// The outer walls stop people all the way round, on every floor there is: over the doorways and
/// right up to the link between two parts of the building, which itself stays open.
#[test]
fn outer_walls_hold_on_both_storeys() {
    // stand-in footprints whose walls cut through the plans' floors (the link ends partway along a
    // piece of the second one's wall)
    let forum_footprint = vec![rectangle(Vec2::new(-150.0, -60.0), Vec2::new(150.0, 60.0))];
    let emka_footprint = vec![rectangle(Vec2::new(-54.0, -41.0), Vec2::new(54.0, 41.0)), rectangle(Vec2::new(58.0, -43.0), Vec2::new(150.0, 43.0))];
    for (plan, footprint) in [(&forum::PLAN, forum_footprint), (&emka::PLAN, emka_footprint)] {
        const SPACING: f32 = 0.25;
        let layout = Layout::new(plan, footprint);
        assert_eq!(layout.link_index.is_some(), plan.link.is_some());
        let interior = build_inside(&mut Chunks::new(Keep::All), &layout);
        let doorways = shell::build_outside(&layout, &mut MeshBuilder::new(), &mut MeshBuilder::new(), &mut Vec::new(), &mut Vec::new());
        let mut over_doorways = 0;
        for (polygon_index, polygon) in layout.polygons.iter().enumerate() {
            for edge in 0..polygon.len() {
                let (start, end) = (polygon[edge], polygon[(edge + 1) % polygon.len()]);
                let normal = crate::scenery::buildings::out_normal(start, end);
                let samples = (start.distance(end) / SPACING) as usize;
                for sample in 1..samples {
                    let point = start.lerp(end, sample as f32 / samples as f32);
                    let (inside, outside) = (point - normal, point + normal * 0.1);
                    if shell::is_joint(&layout, polygon_index, outside) || !interior.contains(inside) {
                        continue;
                    }
                    for storey in 0..2 {
                        if matches!(layout.cell_at(storey, inside), Cell::Outside | Cell::NoStorey | Cell::Void) {
                            continue;
                        }
                        let y = layout.base + floor_of(storey) + CHEST_HEIGHT;
                        assert!(interior.raycast(inside, outside, y) < 1.0, "{}: a way out through the wall at {:?} (storey {storey})", plan.name, layout.grid.frame.local(point));
                        over_doorways += (storey == 1 && doorways.iter().any(|doorway| doorway.centre.distance(point) < doorway.half_width)) as usize;
                    }
                }
            }
        }
        assert!(over_doorways > 0, "{}: there is a floor over some doorway", plan.name);
        if let Some((along, start, end)) = plan.link {
            let across = (start + end) * 0.5;
            let way = interior.raycast(layout.point(along - CELL, across), layout.point(along + CELL, across), layout.base + CHEST_HEIGHT);
            assert_eq!(way, 1.0, "{}: the link is open", plan.name);
        }
    }
}
