//! Routes, build step 4: the distance field of each site over the road, the
//! way it gives from any point, its length on a small map counted by hand and
//! between every pickup and drop-off of the city, the GPS line, and the target
//! the `start` button picks.

mod common;

use std::collections::BTreeSet;

use engine::prelude::*;
use friendshipping::city::{CELL, City, SiteId, Use};
use friendshipping::route::{ENTRY_REACH, Route, middle};
use friendshipping::truck::Truck;
use friendshipping::{Event, Tuning, World};

/// Ten cells by seven: streets round three blocks a row, DF 1's yard on top of
/// its warehouse at the top left, RF 1's at the bottom right.
///
/// ```text
///      0123456789
///   0  S.........
///   1  .pp.aa.aa.
///   2  .WW.aa.aa.
///   3  ..........
///   4  .bb.cc.rr.
///   5  .bb.cc.WW.
///   6  ..........
/// ```
fn small() -> City {
    let rows = [
        "S.........",
        ".pp.aa.aa.",
        ".WW.aa.aa.",
        "..........",
        ".bb.cc.rr.",
        ".bb.cc.WW.",
        "..........",
    ];
    common::city(&rows.map(String::from))
}

const DF1: SiteId = SiteId::pickup(1);
const RF1: SiteId = SiteId::dropoff(1);

fn cells(list: &[(u32, u32)]) -> Vec<Cell> {
    list.iter().map(|&(col, row)| Cell::new(col, row)).collect()
}

fn at(col: u32, row: u32) -> Vec2 {
    middle(Cell::new(col, row))
}

/// That each cell of a route is beside the one before, that it ends in the
/// target's yard, and that the cells after its lead go along the road, each
/// one step nearer.
fn assert_walks(city: &City, route: &Route) {
    let field = city.field(route.target).expect("the target's field");
    for pair in route.cells.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        let apart = a.col.abs_diff(b.col) + a.row.abs_diff(b.row);
        assert_eq!(apart, 1, "{a} to {b} in {:?}", route.cells);
    }
    let last = route.cells[route.cells.len() - 1];
    assert_eq!(field.distance(last), Some(0), "it ends in the yard");
    let road = &route.cells[route.lead as usize..];
    for pair in road.windows(2) {
        let (a, b) = (field.distance(pair[0]), field.distance(pair[1]));
        assert_eq!(b.map(|b| b + 1), a, "{} to {}", pair[0], pair[1]);
    }
    for &cell in &road[..road.len() - 1] {
        assert_eq!(city.use_at(cell.col, cell.row), Some(Use::Road), "{cell}");
    }
}

#[test]
fn the_field_counts_the_steps_along_the_road_to_the_yard() {
    let city = small();
    let field = city.field(RF1).expect("RF 1 has a field");
    let distance = |col, row| field.distance(Cell::new(col, row));
    // The yard is the goal, and the road beside it one step away.
    assert_eq!(distance(7, 4), Some(0));
    assert_eq!(distance(8, 4), Some(0));
    for (col, row) in [(7, 3), (8, 3), (6, 4), (9, 4)] {
        assert_eq!(distance(col, row), Some(1), "{col},{row}");
    }
    // Along the street above it, west, and round the corner.
    let row_3: Vec<Option<u32>> = (0..10).map(|col| distance(col, 3)).collect();
    let expected = [8, 7, 6, 5, 4, 3, 2, 1, 1, 2].map(Some);
    assert_eq!(row_3, expected);
    assert_eq!(distance(0, 0), Some(11), "the start, round either way");
    assert_eq!(distance(3, 1), Some(7));
    assert_eq!(distance(6, 0), Some(5));
    // Nothing off the road has a distance: not a building, a warehouse, or
    // another site's yard.
    for (col, row) in [(4, 1), (7, 5), (1, 1), (2, 2)] {
        assert_eq!(distance(col, row), None, "{col},{row}");
    }
}

#[test]
fn the_route_from_the_start_turns_only_where_it_must() {
    let city = small();
    let route = city.route(city.start, vec2(1.0, 0.0), RF1).expect("a route");
    assert_eq!(route.length(), 11);
    assert_eq!(route.lead, 0);
    assert_walks(&city, &route);
    // East along the top to the street at column 6, then south to the yard:
    // two turns, where the engine's own `step_from`, up and left first, would
    // jog east along row 3.
    let expected: Vec<(u32, u32)> = (0..=6)
        .map(|col| (col, 0))
        .chain((1..=4).map(|row| (6, row)))
        .chain([(7, 4)])
        .collect();
    assert_eq!(route.cells, cells(&expected));
    let line = route.line(city.start);
    assert_eq!(line, vec![city.start, at(6, 0), at(6, 4), at(7, 4)]);
}

#[test]
fn where_two_ways_are_as_short_the_route_starts_the_way_the_truck_faces() {
    let city = small();
    // From the start both ways round are 11: east along the top, or south
    // down the left.
    let south = city.route(city.start, vec2(0.0, 1.0), RF1).expect("a route");
    assert_eq!(south.length(), 11);
    assert_walks(&city, &south);
    assert_eq!(&south.cells[..4], cells(&[(0, 0), (0, 1), (0, 2), (0, 3)]).as_slice());
    let east = city.route(city.start, vec2(1.0, 0.2), RF1).expect("a route");
    assert_eq!(east.cells[1], Cell::new(1, 0));
}

#[test]
fn a_route_from_a_yard_or_the_sidewalk_finds_the_road_through_open_cells() {
    let city = small();
    // From DF 1's yard at 1,1: not down through its warehouse to row 3, which
    // is 2 steps and 7 more, but out to the street at column 3, by the yard's
    // other cell: 2 steps and 7 more.
    let route = city.route(at(1, 1), vec2(1.0, 0.0), RF1).expect("a route");
    assert_eq!(route.lead, 2);
    assert_eq!(&route.cells[..3], cells(&[(1, 1), (2, 1), (3, 1)]).as_slice());
    assert_eq!(route.length(), 9);
    assert_walks(&city, &route);
    // A point on a building's cell, on the sidewalk round its footprint.
    let sidewalk = vec2(4.0 * CELL + 10.0, 1.0 * CELL + 10.0);
    let route = city.route(sidewalk, vec2(1.0, 0.0), RF1).expect("a route");
    assert_eq!(route.cells[0], Cell::new(4, 1));
    assert_eq!(route.lead, 1);
    assert_walks(&city, &route);
    // Inside the target's own yard, the route is its one cell.
    let there = city.route(at(8, 4), vec2(1.0, 0.0), RF1).expect("a route");
    assert_eq!((there.cells.clone(), there.length()), (cells(&[(8, 4)]), 0));
    assert_eq!(there.line(at(8, 4)), vec![at(8, 4), at(8, 4)]);
}

#[test]
fn the_length_from_a_site_to_another_is_counted_from_its_yard_s_nearest_cell() {
    let city = small();
    // Out of DF 1's yard at 2,1 to 3,1, 7 along the road, and into RF 1's.
    assert_eq!(city.route_length(DF1, RF1), Some(8));
    // Back: out of RF 1's yard to 7,3 or 6,4, then to DF 1's yard, whose
    // nearest road cells are 3,1, 0,1, 1,0 and 2,0.
    assert_eq!(city.route_length(RF1, DF1), Some(8));
    assert_eq!(city.route_length(DF1, DF1), Some(0));
    assert_eq!(city.route_length(DF1, SiteId::dropoff(2)), None);
    assert_eq!(city.field(SiteId::pickup(2)), None);
}

#[test]
fn no_route_where_the_road_is_too_far_or_walled_off() {
    // A park 15 cells wide: its middle is more than the reach from the road.
    let wide = 2 * ENTRY_REACH as usize + 3;
    let park = format!(".{}.", "\"".repeat(wide));
    let mut rows = vec![".".repeat(wide + 2); 1];
    rows[0].replace_range(0..1, "S");
    for _ in 0..wide {
        rows.push(park.clone());
    }
    rows.push(format!(".{}.", "p".repeat(wide)));
    rows.push(format!(".{}.", "W".repeat(wide)));
    rows.push(".".repeat(wide + 2));
    let city = common::city(&rows);
    let middle_of_park = at(1 + wide as u32 / 2, 1 + wide as u32 / 2);
    // From the park's middle the road and the yard are 8 steps away.
    assert_eq!(city.route(middle_of_park, vec2(1.0, 0.0), DF1).map(|route| route.lead), None);
    assert!(city.route(at(1, 1), vec2(1.0, 0.0), DF1).is_some(), "the park's corner is near the road");
    // A yard walled off from both streets, by a pond above and its warehouse
    // below, is reached from no road, only from inside it.
    let rows = ["S..", "~~~", "ppp", "WWW", "..."].map(String::from);
    let walled = common::city(&rows);
    assert_eq!(walled.route(walled.start, vec2(1.0, 0.0), DF1), None);
    assert_eq!(walled.route(at(1, 4), vec2(1.0, 0.0), DF1), None);
    assert_eq!(walled.route(at(1, 2), vec2(1.0, 0.0), DF1).map(|route| route.length()), Some(0));
}

#[test]
fn every_pickup_reaches_every_drop_off_along_the_road() {
    let city = City::load();
    let ids = city.site_ids();
    assert_eq!(ids.len(), 12);
    let (pickups, dropoffs): (Vec<SiteId>, Vec<SiteId>) = (ids.iter())
        .partition(|id| id.kind == friendshipping::city::SiteKind::Pickup);
    let mut lengths = Vec::new();
    for &from in &pickups {
        for &to in &dropoffs {
            let length = city.route_length(from, to).unwrap_or_else(|| panic!("{} to {}", from.label(), to.label()));
            let site = |id| city.site(id).expect("a site").yard.center();
            let apart = site(to) - site(from);
            // Along the road it is about the two sides of the triangle between
            // the yards' middles, which lie a few cells inside their blocks,
            // and not much longer.
            let least = ((apart.x.abs() + apart.y.abs()) / CELL) as u32;
            assert!(length + 12 >= least, "{} to {}: {length} cells, {least} apart", from.label(), to.label());
            assert!(length <= least * 3 / 2 + 10, "{} to {}: {length} cells, {least} apart", from.label(), to.label());
            assert_eq!(city.route_length(to, from).map(|back| back.abs_diff(length) <= 2), Some(true));
            lengths.push(length);
        }
    }
    // Far apart, as the city's test of its sites has them, and within the
    // city's corner to corner, 400 cells.
    assert!(lengths.iter().all(|&length| (30..400).contains(&length)), "{lengths:?}");
}

#[test]
fn from_anywhere_on_the_road_the_route_walks_down_the_field_to_the_target() {
    let city = City::load();
    let mut checked = 0;
    for id in city.site_ids() {
        let field = city.field(id).expect("a field");
        for row in (0..city.rows).step_by(7) {
            for col in (0..city.cols).step_by(5) {
                if city.use_at(col, row) != Some(Use::Road) {
                    continue;
                }
                let from = at(col, row);
                let route = city.route(from, vec2(0.0, -1.0), id).expect("every road cell reaches every site");
                assert_eq!(Some(route.length()), field.distance(Cell::new(col, row)));
                assert_walks(&city, &route);
                let line = route.line(from);
                assert!(line.len() <= route.cells.len() + 1);
                checked += 1;
            }
        }
    }
    assert!(checked > 4000, "{checked}");
}

#[test]
fn start_picks_the_next_target_and_the_gps_shows_the_way() {
    let mut world = World::new(1, Tuning::default());
    assert_eq!(world.target, Some(SiteId::pickup(1)), "the GPS starts on DF 1");
    let route = world.route().expect("a route from the start");
    assert_eq!(route.cells[0], Cell::new((world.city.start.x / CELL) as u32, (world.city.start.y / CELL) as u32));
    // The order: DF 1 to 6, RF 1 to 6, none, and round again.
    let mut seen = vec![world.target];
    let mut events = Vec::new();
    for _ in 0..13 {
        world.step(&Input { start: true, ..Input::NONE }, &mut events);
        world.step(&Input::NONE, &mut events);
        seen.push(world.target);
    }
    let order: Vec<Option<SiteId>> = (1..=6)
        .map(SiteId::pickup)
        .chain((1..=6).map(SiteId::dropoff))
        .map(Some)
        .chain([None, Some(SiteId::pickup(1))])
        .collect();
    assert_eq!(seen, order);
    let changes: Vec<&Event> = events.iter().filter(|event| matches!(event, Event::TargetChanged { .. })).collect();
    assert_eq!(changes.len(), 13, "one a press, none while it is held");
    assert_eq!(changes[0], &Event::TargetChanged { target: Some(SiteId::pickup(2)) });
}

fn drawn(world: &World) -> DrawList {
    let mut list = DrawList::new();
    world.draw(&mut list);
    list
}

#[test]
fn the_gps_line_the_minimap_s_route_and_the_hud_follow_the_target() {
    let mut world = World::new(1, Tuning::default());
    let list = drawn(&world);
    assert_eq!(list.tagged("route").count(), 1, "the GPS line");
    let minimap: BTreeSet<u32> = list.tagged("minimap").filter_map(|command| command.tag.map(|tag| tag.id)).collect();
    assert!(minimap.contains(&7), "the route on the minimap");
    assert_eq!(list.tagged("minimap").filter(|command| command.tag.is_some_and(|tag| tag.id == 8)).count(), 2, "the target's dot in a ring");
    let hud = list.tagged("hud").count();
    // The field in the debug layer: arrows in view, and nothing on screen.
    assert!(list.tagged("field").count() > 50, "{}", list.tagged("field").count());
    assert!(list.tagged("field").all(|command| command.debug));
    // With no target, none of them.
    world.target = None;
    let list = drawn(&world);
    assert_eq!(list.tagged("route").count(), 0);
    assert_eq!(list.tagged("field").count(), 0);
    assert!(list.tagged("minimap").all(|command| command.tag.is_some_and(|tag| tag.id < 7)));
    assert_eq!(list.tagged("hud").count(), hud - 2, "no GPS label");
}

#[test]
fn the_gps_line_starts_at_the_truck_and_ends_in_the_target_s_yard() {
    let mut world = World::new(1, Tuning::default());
    world.target = Some(SiteId::dropoff(3));
    let route = world.route().expect("a route");
    let line = route.line(world.truck.pos);
    assert_eq!(line[0], world.truck.pos);
    let yard = world.city.site(SiteId::dropoff(3)).expect("RF 3").cells.rect();
    assert!(yard.contains(line[line.len() - 1]));
    // Every corner is the middle of a road cell, and each leg is straight.
    for pair in line[1..].windows(2) {
        let (a, b) = (pair[0], pair[1]);
        assert!(a.x == b.x || a.y == b.y, "{a:?} to {b:?}");
    }
}

#[test]
fn the_target_s_yard_is_a_goal_and_a_target_the_city_lacks_fails_the_check() {
    let city = City::load();
    let site = *city.site(SiteId::dropoff(2)).expect("RF 2");
    let mut world = World::new(1, Tuning::default());
    world.truck = Truck::parked(site.yard.center(), 0.0);
    let reached = |world: &World| {
        let mut goals = Goals::new();
        world.goals(&mut goals);
        goals.iter().any(|(name, reached)| name == "target_yard" && reached)
    };
    assert!(!reached(&world), "the target is DF 1");
    world.target = Some(SiteId::dropoff(2));
    assert!(reached(&world));
    world.target = Some(SiteId::dropoff(7));
    let error = world.check_invariants().expect_err("RF 7 is no site");
    assert!(error.contains("RF 7"), "{error}");
}
