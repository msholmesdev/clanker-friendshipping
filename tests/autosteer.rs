//! Auto-steer, build step 5: the driver that turns the GPS's route into the
//! buttons a player presses. It drives from every pickup to every drop-off with
//! no input from a player, each within a bound of time; it backs round when the
//! way is behind it; it hands the wheel back when the player drives; and it
//! stops where there is no route.

mod common;

use engine::prelude::*;
use friendshipping::city::{CELL, City, SiteId, SiteKind};
use friendshipping::truck::{Rig, Truck};
use friendshipping::{Event, Tuning, World};

/// What a drive came to.
struct Drive {
    steps: u32,
    arrived: bool,
    bumps: u32,
}

/// Drives `world` with the auto-steer on and the player's hands off for at
/// most `most` steps, checking it after each, until the truck is in the yard
/// of the GPS's target.
fn auto_drive(world: &mut World, most: u32) -> Drive {
    world.autosteer = Some(Default::default());
    let target = world.target;
    for step in 1..=most {
        world.step(&Input::NONE, &mut Vec::new());
        if let Err(error) = world.check_invariants() {
            panic!("after step {step}: {error}");
        }
        if world.in_yard().map(|site| site.id()) == target {
            return Drive {
                steps: step,
                arrived: true,
                bumps: world.bumps,
            };
        }
    }
    Drive {
        steps: most,
        arrived: false,
        bumps: world.bumps,
    }
}

/// The most steps a drive of `cells` cells of road may take: at least 200
/// pixels a second on the way, and 10 seconds to turn round and get going.
fn bound(cells: u32) -> u32 {
    ((cells as f32 * CELL / 200.0 + 10.0) * 60.0) as u32
}

#[test]
fn the_auto_steer_drives_from_every_pickup_to_every_drop_off() {
    drive_every_route(Rig::Truck);
}

#[test]
fn the_auto_steer_drives_a_loaded_semi_from_every_pickup_to_every_drop_off() {
    drive_every_route(Rig::Semi);
}

#[test]
fn the_auto_steer_drives_a_bobtail_from_every_pickup_to_every_drop_off() {
    drive_every_route(Rig::Bobtail);
}

/// Drives a truck of `rig` from the middle of every pickup's yard to every
/// drop-off, a semi with a load on and a bobtail without, and fails on any it
/// does not reach in time.
fn drive_every_route(rig: Rig) {
    let city = City::load();
    let ids = city.site_ids();
    let mut report = Vec::new();
    let mut failed = Vec::new();
    for &from in ids.iter().filter(|id| id.kind == SiteKind::Pickup) {
        for &to in ids.iter().filter(|id| id.kind == SiteKind::Dropoff) {
            let cells = city.route_length(from, to).expect("a route");
            let mut world = World::new(1, Tuning::default());
            // Parked in the middle of the yard, facing east whichever way out
            // the yard opens, as a truck that has just loaded might.
            let yard = city.site(from).expect("a site").yard;
            world.truck = Truck::parked_as(rig, yard.center(), 0.0);
            world.camera = world.camera_target();
            world.target = Some(to);
            // No traffic, so the bound is the driver's alone: `tests/traffic.rs`
            // drives among cars.
            world.tuning.traffic.count = 0;
            world.traffic.cars.clear();
            // Nothing waits at the docks, so the truck takes no load and the
            // GPS stays on `to`.
            for dock in &mut world.goods.docks {
                if rig == Rig::Semi && world.goods.cargo.is_none() {
                    world.goods.cargo = dock.load;
                }
                dock.load = None;
                dock.restock = u32::MAX;
            }
            let drive = auto_drive(&mut world, bound(cells));
            report.push(format!(
                "{} to {}: {cells} cells, {:.1} s, {} bumps{}",
                from.label(),
                to.label(),
                drive.steps as f32 / 60.0,
                drive.bumps,
                if drive.arrived { "" } else { ", NOT THERE" },
            ));
            if !drive.arrived {
                failed.push(format!("{} to {} at {:?}", from.label(), to.label(), world.truck.pos));
            }
        }
    }
    println!("{}", report.join("\n"));
    assert!(failed.is_empty(), "{failed:?}");
}

/// The hand-made town of `tests/routes.rs`: streets one cell wide round blocks
/// of buildings, DF 1's yard at the top left and RF 1's at the bottom right.
fn town() -> World {
    let rows = [
        "S.........",
        ".pp.aa.aa.",
        ".WW.aa.aa.",
        "..........",
        ".bb.cc.rr.",
        ".bb.cc.WW.",
        "..........",
    ];
    let mut world = World::in_city(1, Tuning::default(), common::city(&rows.map(String::from)));
    world.target = Some(SiteId::dropoff(1));
    world
}

fn middle_of(col: u32, row: u32) -> Vec2 {
    vec2((col as f32 + 0.5) * CELL, (row as f32 + 0.5) * CELL)
}

#[test]
fn in_a_narrow_street_with_the_way_behind_it_the_auto_steer_backs_round() {
    let mut world = town();
    // Facing west on the top street, a cell from the turn south it wants,
    // which is east: the street is a cell wide, so it must back and fill.
    world.truck = Truck::parked(middle_of(5, 0), std::f32::consts::PI);
    world.autosteer = Some(Default::default());
    let mut backed = false;
    let mut arrived = None;
    for step in 1..=60 * 30 {
        world.step(&Input::NONE, &mut Vec::new());
        if let Err(error) = world.check_invariants() {
            panic!("after step {step}: {error}");
        }
        backed |= world.truck.along() < -10.0;
        if world.in_yard().map(|site| site.id()) == world.target {
            arrived = Some(step);
            break;
        }
    }
    let steps = arrived.unwrap_or_else(|| panic!("not there: at {:?}", world.truck.pos));
    assert!(backed, "it never backed up");
    assert!(steps < 60 * 20, "{steps} steps");
}

#[test]
fn facing_the_way_it_drives_to_the_yard_and_stops_there() {
    let mut world = town();
    let drive = auto_drive(&mut world, 60 * 15);
    assert!(drive.arrived, "at {:?}", world.truck.pos);
    assert_eq!(drive.bumps, 0);
    // It brakes to a stop in the yard, and stays.
    for _ in 0..120 {
        world.step(&Input::NONE, &mut Vec::new());
    }
    assert!(world.truck.speed() < 1.0, "{}", world.truck.speed());
    assert_eq!(world.in_yard().map(|site| site.id()), world.target);
    assert!(world.autosteer.is_some(), "it keeps the wheel");
}

#[test]
fn b_turns_the_auto_steer_on_and_off_and_any_driving_key_takes_the_wheel() {
    let mut world = World::new(1, Tuning::default());
    let mut events = Vec::new();
    let press = |world: &mut World, input: Input, events: &mut Vec<Event>| {
        world.step(&input, events);
    };
    press(&mut world, Input { b: true, ..Input::NONE }, &mut events);
    assert!(world.autosteer.is_some());
    for _ in 0..240 {
        press(&mut world, Input::NONE, &mut events);
    }
    assert!(world.truck.speed() > 30.0, "it drives: {}", world.truck.speed());
    assert!(world.distance > 100.0, "{}", world.distance);
    // Up takes the wheel back, and holding it does not give it again.
    press(&mut world, Input { up: true, ..Input::NONE }, &mut events);
    assert!(world.autosteer.is_none());
    press(&mut world, Input { up: true, ..Input::NONE }, &mut events);
    assert!(world.autosteer.is_none());
    // B on, B off; and each of the driving keys takes it.
    press(&mut world, Input { b: true, ..Input::NONE }, &mut events);
    assert!(world.autosteer.is_some());
    press(&mut world, Input::NONE, &mut events);
    press(&mut world, Input { b: true, ..Input::NONE }, &mut events);
    assert!(world.autosteer.is_none());
    for key in [
        Input { down: true, ..Input::NONE },
        Input { left: true, ..Input::NONE },
        Input { right: true, ..Input::NONE },
        Input { a: true, ..Input::NONE },
    ] {
        press(&mut world, Input::NONE, &mut events);
        press(&mut world, Input { b: true, ..Input::NONE }, &mut events);
        press(&mut world, Input::NONE, &mut events);
        assert!(world.autosteer.is_some());
        press(&mut world, key, &mut events);
        assert!(world.autosteer.is_none(), "{key:?}");
    }
    let switches: Vec<bool> = (events.iter())
        .filter_map(|event| match event {
            Event::AutoSteer { on } => Some(*on),
            _ => None,
        })
        .collect();
    assert_eq!(switches, [true, false].repeat(6));
}

#[test]
fn with_no_target_the_auto_steer_brakes_to_a_stop_and_holds_it() {
    let mut world = World::new(1, Tuning::default());
    // Up to 150 pixels a second, however the truck is tuned.
    for _ in 0..600 {
        if world.truck.along() > 150.0 {
            break;
        }
        world.step(&Input { up: true, ..Input::NONE }, &mut Vec::new());
    }
    assert!(world.truck.along() > 150.0);
    world.target = None;
    world.step(&Input { b: true, ..Input::NONE }, &mut Vec::new());
    assert!(world.braking(), "the brake lights show the auto-steer's brake");
    for _ in 0..120 {
        world.step(&Input::NONE, &mut Vec::new());
        assert!(world.truck.along() > -1.0, "it does not reverse");
    }
    assert!(world.truck.speed() < 1.0, "{}", world.truck.speed());
}

#[test]
fn a_run_with_the_auto_steer_is_the_same_every_time() {
    let script = Script::parse_inline("b wait:600 start b wait:300 up:30").expect("a valid inline script");
    let run = Run::<World>::new(1, Tuning::default(), script);
    if let Err(error) = check_determinism(&run) {
        panic!("{error:?}");
    }
}
