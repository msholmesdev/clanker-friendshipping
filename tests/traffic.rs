//! Traffic: the city's cars. They keep to the right-hand lane of a street and
//! of an avenue, plan trips that turn only where they must, stop short of the
//! truck and of the car ahead, go on when the way clears, never drive into
//! the truck, and the truck bumps off them. In the city, over minutes, every
//! car stays on the road and gets where it goes, round the truck across a
//! crossing they never pile onto each other, and the auto-steer drives
//! through them.

use std::collections::BTreeMap;

mod common;

use engine::prelude::*;
use friendshipping::city::{CELL, City, SiteId};
use friendshipping::collide::way_out_of_box;
use friendshipping::traffic::{self, CAR_HALF, Dir, Spot};
use friendshipping::truck::{HALF, Truck};
use friendshipping::{Event, Tuning, World};

const EAST: Dir = (1, 0);
const SOUTH: Dir = (0, 1);
const WEST: Dir = (-1, 0);
const NORTH: Dir = (0, -1);

/// A grid of 24 × 12 cells: streets a cell wide along rows 0 and 11 and down
/// columns 0, 6, 12, 18 and 23, an avenue two cells wide along rows 5 and 6,
/// and blocks of buildings between. No traffic of its own: a test adds cars.
fn grid() -> World {
    let rows: Vec<String> = (0..12)
        .map(|row| {
            (0..24)
                .map(|col| match (col, row) {
                    (0, 0) => 'S',
                    (_, 0 | 5 | 6 | 11) | (0 | 6 | 12 | 18 | 23, _) => '.',
                    _ => 'a',
                })
                .collect()
        })
        .collect();
    let mut tuning = Tuning::default();
    tuning.traffic.count = 0;
    let mut world = World::in_city(1, tuning, common::city(&rows));
    // The truck out of the way, in the bottom-right corner, facing north.
    world.truck = Truck::parked(middle_of((23, 11)), -std::f32::consts::FRAC_PI_2);
    world.camera = world.camera_target();
    world
}

fn middle_of(cell: Spot) -> Vec2 {
    vec2((cell.0 as f32 + 0.5) * CELL, (cell.1 as f32 + 0.5) * CELL)
}

fn add(world: &mut World, cell: Spot, dir: Dir, to: Spot) -> u32 {
    let tuning = world.tuning.traffic.clone();
    world.traffic.add(&world.city, cell, dir, to, &tuning).expect("a road from one to the other")
}

fn car(world: &World, id: u32) -> &traffic::Car {
    world.traffic.cars.iter().find(|car| car.id == id).expect("the car")
}

/// Steps `world` with no input, checking it after each step, and gives the
/// events.
fn run(world: &mut World, steps: u32) -> Vec<Event> {
    let mut events = Vec::new();
    for step in 1..=steps {
        world.step(&Input::NONE, &mut events);
        if let Err(error) = world.check_invariants() {
            panic!("after step {step}: {error}");
        }
    }
    events
}

#[test]
fn a_car_keeps_to_the_right_hand_lane_of_a_street_and_an_avenue() {
    let mut world = grid();
    // Rows and columns are 64 pixels: a street's lanes are 16 pixels either
    // side of its middle, an avenue's the middles of its two cells.
    let cases = [
        ((2, 0), EAST, (10, 0), 'y', 48.0),
        ((21, 0), WEST, (13, 0), 'y', 16.0),
        ((2, 6), EAST, (10, 6), 'y', 6.5 * CELL),
        ((21, 5), WEST, (13, 5), 'y', 5.5 * CELL),
        ((6, 1), SOUTH, (6, 9), 'x', 6.0 * CELL + 16.0),
        ((12, 10), NORTH, (12, 2), 'x', 12.0 * CELL + 48.0),
    ];
    let ids: Vec<u32> = cases.iter().map(|&(from, dir, to, _, _)| add(&mut world, from, dir, to)).collect();
    for _ in 0..150 {
        run(&mut world, 1);
        for (&id, &(_, dir, to, axis, lane)) in ids.iter().zip(&cases) {
            let car = car(&world, id);
            // Until it nears the end of its first trip, where it may turn.
            let to_go = if dir.1 == 0 { (middle_of(to).x - car.pos.x) * dir.0 as f32 } else { (middle_of(to).y - car.pos.y) * dir.1 as f32 };
            if to_go < CELL {
                continue;
            }
            let at = if axis == 'y' { car.pos.y } else { car.pos.x };
            assert!((at - lane).abs() < 0.01, "car {id} going {dir:?} is at {at}, its lane {lane}");
        }
    }
    assert!(ids.iter().all(|&id| car(&world, id).speed > 100.0), "they all drive");
}

#[test]
fn a_trip_turns_only_where_it_must_and_never_turns_back() {
    let world = grid();
    // From the top street to the bottom one: along the top, down one column,
    // along the bottom: two turns, and as short as the grid allows.
    let cells = traffic::search(&world.city, (1, 0), EAST, (20, 11)).expect("a trip");
    assert_eq!(cells.len() as i64 - 1, 19 + 11, "{cells:?}");
    let ways: Vec<(i64, i64)> = cells.windows(2).map(|pair| (pair[1].0 - pair[0].0, pair[1].1 - pair[0].1)).collect();
    let turns = ways.windows(2).filter(|pair| pair[0] != pair[1]).count();
    assert_eq!(turns, 2, "{ways:?}");
    assert!(ways.windows(2).all(|pair| pair[0] != (-pair[1].0, -pair[1].1)), "it never turns back");
    // It ends where a car can drive straight on.
    let (last, way) = (cells[cells.len() - 1], ways[ways.len() - 1]);
    assert!(world.city.is_road(last.0 + way.0, last.1 + way.1));
    // A cell off the road is no trip.
    assert!(traffic::search(&world.city, (1, 0), EAST, (2, 2)).is_none());
}

#[test]
fn a_car_stops_short_of_the_truck_in_its_lane_and_goes_on_when_it_leaves() {
    let mut world = grid();
    // The truck parked in the eastbound lane of the top street.
    world.truck = Truck::parked(vec2(8.5 * CELL, 48.0), 0.0);
    let id = add(&mut world, (2, 0), EAST, (16, 0));
    let events = run(&mut world, 300);
    let stopped = car(&world, id);
    assert!(stopped.speed < 1.0, "it stops: {}", stopped.speed);
    let gap = (world.truck.pos.x - HALF.x) - (stopped.pos.x + CAR_HALF.x);
    let tuning = &world.tuning.traffic;
    assert!((tuning.gap..tuning.gap + 60.0).contains(&gap), "{gap} pixels short of the truck");
    assert!(!events.iter().any(|event| matches!(event, Event::Bumped { .. })));
    // The truck goes: the car drives on past where it stood.
    world.truck = Truck::parked(middle_of((23, 11)), 0.0);
    run(&mut world, 240);
    assert!(car(&world, id).pos.x > 9.0 * CELL, "{:?}", car(&world, id).pos);
}

#[test]
fn a_car_follows_the_car_ahead_and_stops_behind_it() {
    let mut world = grid();
    world.truck = Truck::parked(vec2(10.5 * CELL, 48.0), 0.0);
    let front = add(&mut world, (4, 0), EAST, (16, 0));
    let back = add(&mut world, (1, 0), EAST, (16, 0));
    let mut least = f32::MAX;
    for _ in 0..400 {
        run(&mut world, 1);
        least = least.min(car(&world, front).pos.x - car(&world, back).pos.x);
    }
    assert!(car(&world, back).speed < 1.0 && car(&world, front).speed < 1.0);
    let gap = world.tuning.traffic.gap;
    assert!(least >= CAR_HALF.x * 2.0 + gap - 2.0, "{least} pixels from middle to middle");
}

#[test]
fn the_truck_bumps_off_a_car_and_never_ends_inside_one() {
    let mut world = grid();
    // A car that stands still in the eastbound lane, and the truck driving
    // into it from behind.
    world.tuning.traffic.cruise = 0.0;
    let id = add(&mut world, (8, 0), EAST, (16, 0));
    let standing = car(&world, id).pos;
    world.truck = Truck::parked(vec2(2.5 * CELL, 48.0), 0.0);
    let mut events = Vec::new();
    for step in 1..=360 {
        world.step(&Input { up: true, ..Input::NONE }, &mut events);
        if let Err(error) = world.check_invariants() {
            panic!("after step {step}: {error}");
        }
    }
    assert!(events.iter().any(|event| matches!(event, Event::Bumped { .. })), "it bumped");
    assert_eq!(car(&world, id).pos, standing, "the car was not pushed");
    assert!(world.truck.pos.x + HALF.x <= standing.x - CAR_HALF.x + 0.5, "the truck at {:?}", world.truck.pos);
}

#[test]
fn a_city_of_cars_fills_the_streets_round_the_truck_but_not_beside_it() {
    let world = World::new(1, Tuning::default());
    let count = world.tuning.traffic.count as usize;
    assert_eq!(world.traffic.cars.len(), count);
    world.check_invariants().expect("a world in range");
    for car in &world.traffic.cars {
        assert!((car.pos - world.truck.pos).length() >= 5.0 * CELL, "car {} at {:?}", car.id, car.pos);
        assert!((car.pos - world.truck.pos).length() <= (world.tuning.traffic.reach as f32 + 1.5) * CELL);
    }
    let mut tuning = Tuning::default();
    tuning.traffic.count = 0;
    assert!(World::new(1, tuning).traffic.cars.is_empty());
}

/// Whether every point of `car`'s way is on a road cell.
fn on_road(city: &City, car: &traffic::Car) -> Option<Vec2> {
    (car.path.iter())
        .find(|point| !city.is_road((point.x / CELL).floor() as i64, (point.y / CELL).floor() as i64))
        .copied()
}

#[test]
fn over_three_minutes_the_cars_keep_to_the_road_and_get_where_they_go() {
    // The auto-steer runs the delivery loop, so the cars come and go round a
    // truck that drives through the city.
    let mut world = World::new(1, Tuning::default());
    world.autosteer = Some(Default::default());
    let steps = 60 * 180;
    let mut first_seen: BTreeMap<u32, u32> = BTreeMap::new();
    let mut last_seen: BTreeMap<u32, u32> = BTreeMap::new();
    let mut trips: BTreeMap<u32, u32> = BTreeMap::new();
    let mut still: BTreeMap<u32, u32> = BTreeMap::new();
    let (mut moving, mut car_steps, mut longest_wait) = (0u32, 0u32, 0u32);
    let mut car_bumps = 0;
    for step in 1..=steps {
        let mut events = Vec::new();
        world.step(&Input::NONE, &mut events);
        if let Err(error) = world.check_invariants() {
            panic!("after step {step}: {error}");
        }
        let truck = world.truck.pos;
        car_bumps += (events.iter())
            .filter(|event| matches!(event, Event::Bumped { .. }))
            .filter(|_| world.traffic.cars.iter().any(|car| (car.pos - truck).length() < HALF.x + CAR_HALF.x + 4.0))
            .count();
        for car in &world.traffic.cars {
            first_seen.entry(car.id).or_insert(step);
            last_seen.insert(car.id, step);
            trips.insert(car.id, car.trips);
            car_steps += 1;
            if car.speed > 5.0 {
                moving += 1;
            }
            let wait = still.entry(car.id).or_insert(0);
            *wait = if car.speed < 1.0 && !car.for_truck { *wait + 1 } else { 0 };
            longest_wait = longest_wait.max(*wait);
            if step % 30 == 0
                && let Some(point) = on_road(&world.city, car)
            {
                panic!("step {step}: car {} has a way off the road at {point:?}", car.id);
            }
        }
    }
    let count = world.tuning.traffic.count as usize;
    assert!(world.traffic.cars.len() >= count * 9 / 10, "{} cars", world.traffic.cars.len());
    // Every car that drove for 30 seconds came near the end of its first
    // trip, and planned the next.
    let long_lived: Vec<u32> = (first_seen.iter())
        .filter(|&(id, &from)| last_seen[id] - from > 60 * 30)
        .map(|(&id, _)| id)
        .collect();
    assert!(!long_lived.is_empty());
    for id in &long_lived {
        assert!(trips[id] >= 2, "car {id} planned {} trips", trips[id]);
    }
    let share = moving as f32 / car_steps as f32;
    println!(
        "{} cars came, {} drove 30 s, {:.0}% of the time moving, the longest wait {:.1} s, {car_bumps} bumps into cars",
        first_seen.len(),
        long_lived.len(),
        share * 100.0,
        longest_wait as f32 / 60.0
    );
    assert!(share > 0.7, "the cars move {:.0}% of the time", share * 100.0);
    assert!(longest_wait < 60 * 10, "a car stood {} s for other cars", longest_wait as f32 / 60.0);
    assert!(car_bumps <= 2, "the truck bumped into cars {car_bumps} times");
}

#[test]
fn the_auto_steer_drives_through_traffic_to_each_drop_off() {
    let city = City::load();
    let mut report = Vec::new();
    let mut late = Vec::new();
    let mut car_bumps = 0;
    for number in 1..=6 {
        let (from, to) = (SiteId::pickup(number), SiteId::dropoff(number % 6 + 1));
        let cells = city.route_length(from, to).expect("a route");
        let mut world = World::new(u64::from(number), Tuning::default());
        world.truck = Truck::parked(city.site(from).expect("a site").yard.center(), 0.0);
        world.camera = world.camera_target();
        world.target = Some(to);
        for dock in &mut world.goods.docks {
            dock.load = None;
            dock.restock = u32::MAX;
        }
        world.autosteer = Some(Default::default());
        // The step-5 bound, at 200 pixels a second, half as long again for
        // the traffic.
        let most = ((cells as f32 * CELL / 200.0 + 10.0) * 1.5 * 60.0) as u32;
        let mut arrived = None;
        for step in 1..=most {
            let mut events = Vec::new();
            world.step(&Input::NONE, &mut events);
            if let Err(error) = world.check_invariants() {
                panic!("{} to {}, after step {step}: {error}", from.label(), to.label());
            }
            let truck = world.truck.pos;
            car_bumps += (events.iter())
                .filter(|event| matches!(event, Event::Bumped { .. }))
                .filter(|_| world.traffic.cars.iter().any(|car| (car.pos - truck).length() < HALF.x + CAR_HALF.x + 4.0))
                .count();
            if world.in_yard().map(|site| site.id()) == Some(to) {
                arrived = Some(step);
                break;
            }
        }
        report.push(format!("{} to {}: {cells} cells, {:?} s", from.label(), to.label(), arrived.map(|step| step as f32 / 60.0)));
        if arrived.is_none() {
            late.push(format!("{} to {} at {:?}", from.label(), to.label(), world.truck.pos));
        }
    }
    println!("{}\n{car_bumps} bumps into cars", report.join("\n"));
    assert!(late.is_empty(), "{late:?}");
    assert!(car_bumps <= 1, "{car_bumps} bumps into cars");
}

#[test]
fn a_run_with_traffic_is_the_same_every_time_and_goes_on_from_a_snapshot() {
    let script = Script::parse_inline("b wait:900 up:60 right:30 up:120").expect("a valid inline script");
    let run = Run::<World>::new(3, Tuning::default(), script);
    check_determinism(&run).expect("the run is the same twice");
    check_restore(&run).expect("the run goes on from a snapshot");
}

#[test]
fn the_cars_in_view_are_drawn_and_no_others() {
    let mut world = World::new(1, Tuning::default());
    run(&mut world, 600);
    let mut list = DrawList::new();
    world.draw(&mut list);
    let drawn: std::collections::BTreeSet<u32> = list.tagged("car").filter_map(|command| command.tag.map(|tag| tag.id)).collect();
    let seen = friendshipping::look::grow(world.view(), CELL);
    let in_view: std::collections::BTreeSet<u32> = (world.traffic.cars.iter())
        .filter(|car| seen.contains(car.pos))
        .map(|car| car.id)
        .collect();
    assert_eq!(drawn, in_view);
    assert!(!drawn.is_empty(), "some cars are in view after ten seconds");
}

#[test]
fn a_car_off_the_road_or_inside_the_truck_fails_the_check() {
    let mut world = grid();
    let id = add(&mut world, (2, 0), EAST, (10, 0));
    world.check_invariants().expect("a car in its lane");
    let at = world.traffic.cars.iter().position(|car| car.id == id).expect("the car");
    world.traffic.cars[at].pos = middle_of((2, 2));
    let error = world.check_invariants().expect_err("a car on a block");
    assert!(error.contains("off the road"), "{error}");
    world.traffic.cars[at].pos = world.truck.pos;
    let error = world.check_invariants().expect_err("a car in the truck");
    assert!(error.contains("inside the truck"), "{error}");
}

/// How far the two cars that are farthest into each other are, and their ids.
fn deepest_overlap(world: &World) -> (f32, u32, u32) {
    let cars = &world.traffic.cars;
    let mut deepest = (0.0, 0, 0);
    for (at, car) in cars.iter().enumerate() {
        for other in &cars[at + 1..] {
            if let Some(out) = way_out_of_box(&car.body(), &other.body())
                && out.length() > deepest.0
            {
                deepest = (out.length(), car.id, other.id);
            }
        }
    }
    deepest
}

#[test]
fn round_the_truck_stopped_in_a_crossing_the_cars_wait_and_never_pile_onto_each_other() {
    // The first three crossings of the city near where the truck starts, each
    // with the truck standing across it at an angle for a minute: cars come
    // from every side, queue for it and cross in front of each other.
    let start = World::new(1, Tuning::default());
    let (col, row) = ((start.truck.pos.x / CELL) as i64, (start.truck.pos.y / CELL) as i64);
    let city = &start.city;
    let crossings: Vec<Spot> = (row - 12..row + 12)
        .flat_map(|r| (col - 12..col + 12).map(move |c| (c, r)))
        .filter(|&(c, r)| [(0, 0), (1, 0), (-1, 0), (0, 1), (0, -1)].iter().all(|&(dc, dr)| city.is_road(c + dc, r + dr)))
        .take(3)
        .collect();
    assert_eq!(crossings.len(), 3);
    for (seed, &crossing) in crossings.iter().enumerate() {
        let mut world = World::new(seed as u64 + 1, Tuning::default());
        world.truck = Truck::parked(middle_of(crossing), 0.6);
        world.camera = world.camera_target();
        let (mut deepest, mut waited) = ((0.0, 0, 0), 0);
        for step in 1..=60 * 60 {
            world.step(&Input::NONE, &mut Vec::new());
            if let Err(error) = world.check_invariants() {
                panic!("crossing {crossing:?}, after step {step}: {error}");
            }
            let now = deepest_overlap(&world);
            if now.0 > deepest.0 {
                deepest = now;
            }
            waited = waited.max(world.traffic.cars.iter().filter(|car| car.for_truck && car.speed < 1.0).count());
        }
        assert!(waited >= 2, "crossing {crossing:?}: {waited} cars waited for the truck at once");
        // A touch where a rear swings round a bend, never one car on another.
        assert!(deepest.0 < 3.5, "crossing {crossing:?}: car {} is {} pixels into car {}", deepest.1, deepest.0, deepest.2);
    }
}
