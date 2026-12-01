//! How the truck drives: it speeds up, stops, turns and slides, and solids stop
//! its whole box, which never ends inside one. Every test sets the truck's
//! tuning itself, so retuning `tuning.toml` does not break it, and drives on an
//! open lot of its own with one building and no traffic, so a new city does
//! not either.

use std::f32::consts::{FRAC_PI_2, PI};

mod common;

use engine::prelude::*;
use friendshipping::truck::{HALF, MAX_SKIDS, Truck, TruckTuning};
use friendshipping::{Event, Tuning, World};

/// Where the truck starts on the open lot, and its one building's footprint.
const START: Vec2 = vec2(1184.0, 800.0);
const BUILDING: Rect = Rect::new(1494.0, 918.0, 148.0, 148.0);

/// The truck's tuning these tests were written for.
fn truck_tuning() -> TruckTuning {
    TruckTuning {
        accel: 170.0,
        brake: 420.0,
        reverse_accel: 140.0,
        max_speed: 340.0,
        max_reverse: 110.0,
        turn_rate: 2.2,
        turn_speed: 120.0,
        pivot: 16.0,
        grip: 6.0,
        drag: 0.25,
        roll: 24.0,
        handbrake_grip: 1.2,
        handbrake: 120.0,
        bounce: 0.25,
        scrape: 3.0,
        bump_speed: 50.0,
        skid_speed: 45.0,
    }
}

/// A world on the open lot with the truck parked at `pos`, facing `heading`.
fn parked_at(pos: Vec2, heading: f32, truck: TruckTuning) -> World {
    let mut tuning = Tuning {
        truck,
        ..Tuning::default()
    };
    tuning.traffic.count = 0;
    let mut world = World::in_city(1, tuning, common::open_lot());
    world.truck = Truck::parked(pos, heading);
    world.camera = world.camera_target();
    world
}

/// Steps a world through a script, checking it after every step as `sim`
/// does, and calls `each` with it. Returns the events.
fn drive_each(world: &mut World, script: &str, mut each: impl FnMut(&World)) -> Vec<Event> {
    let script = Script::parse_inline(script).expect("a valid inline script");
    let mut events = Vec::new();
    for frame in 0..script.len() {
        world.step(&script.input_at(frame), &mut events);
        if let Err(error) = world.check_invariants() {
            panic!("after step {}: {error}", frame + 1);
        }
        each(world);
    }
    events
}

fn drive(world: &mut World, script: &str) -> Vec<Event> {
    drive_each(world, script, |_| {})
}

/// The fastest the truck slid during a script.
fn most_slide(world: &mut World, script: &str) -> f32 {
    let mut most: f32 = 0.0;
    drive_each(world, script, |world| most = most.max(world.truck.slide()));
    most
}

#[test]
fn the_throttle_speeds_the_truck_up_to_its_most_and_no_further() {
    let mut world = parked_at(START, 0.0, truck_tuning());
    let mut last = 0.0;
    for second in 1..=4 {
        drive(&mut world, "up:60");
        let speed = world.truck.along();
        assert!(speed > last, "{speed} after {second} s, {last} a second before");
        last = speed;
    }
    // From rest to 340 takes about 3.5 s against drag and the road.
    drive(&mut world, "up:30");
    let speed = world.truck.speed();
    assert!((339.0..=340.0).contains(&speed), "{speed}");
    assert!(world.truck.pos.x > START.x + 1000.0, "{:?}", world.truck.pos);
    assert_eq!(world.truck.heading, 0.0);
}

#[test]
fn a_truck_that_coasts_slows_and_stops() {
    let mut world = parked_at(START, 0.0, truck_tuning());
    drive(&mut world, "up:120");
    let rolled_from = world.truck.pos.x;
    let mut stopped_at = None;
    let mut step = 0;
    drive_each(&mut world, "wait:600", |world| {
        step += 1;
        if world.truck.velocity == Vec2::ZERO {
            stopped_at.get_or_insert(step);
        } else {
            assert!(stopped_at.is_none(), "it rolled again at step {step}");
        }
    });
    // From about 230 pixels a second, the road stops it in about 5 s.
    let stopped_at = stopped_at.expect("the truck stops");
    assert!((240..=360).contains(&stopped_at), "stopped after {stopped_at} steps");
    assert!(world.truck.pos.x > rolled_from + 300.0, "{:?}", world.truck.pos);
}

#[test]
fn the_brake_stops_the_truck_sooner_than_coasting_and_then_it_reverses() {
    let mut world = parked_at(START, 0.0, truck_tuning());
    drive(&mut world, "up:120");
    let mut steps = 0;
    while world.truck.along() > 0.0 {
        drive(&mut world, "down");
        steps += 1;
        assert!(steps < 60, "still rolling forward after a second of braking");
    }
    // About 230 pixels a second, against 420 of brake and the road: half a second.
    assert!((20..=40).contains(&steps), "braked to a stop in {steps} steps");
    drive(&mut world, "down:180");
    let along = world.truck.along();
    assert!((-110.0..-100.0).contains(&along), "in reverse at {along}");
    drive(&mut world, "down:120");
    assert!(world.truck.along() >= -110.0, "past the most in reverse: {}", world.truck.along());
    assert!(world.truck.velocity.x < 0.0);
    assert_eq!(world.truck.heading, 0.0);
}

#[test]
fn up_brakes_a_truck_that_rolls_back() {
    let mut world = parked_at(START, 0.0, truck_tuning());
    drive(&mut world, "down:90");
    let back = world.truck.along();
    drive(&mut world, "up:5");
    // 420 of brake for 5 steps is 35 pixels a second; the throttle would give 14.
    assert!(world.truck.along() > back + 30.0, "{back} to {}", world.truck.along());
}

#[test]
fn the_steer_turns_a_rolling_truck_and_not_one_that_stands() {
    let mut world = parked_at(START, 0.0, truck_tuning());
    drive(&mut world, "right:60 left:60");
    assert_eq!(world.truck.heading, 0.0);
    assert_eq!(world.truck.pos, START);

    let mut right = parked_at(START, 0.0, truck_tuning());
    drive(&mut right, "up:60 up+right:30");
    assert!(right.truck.heading > 0.5, "{}", right.truck.heading);
    assert!(right.truck.pos.y > START.y + 10.0, "right is down the screen: {:?}", right.truck.pos);

    let mut left = parked_at(START, 0.0, truck_tuning());
    drive(&mut left, "up:60 up+left:30");
    assert!(left.truck.heading < -0.5, "{}", left.truck.heading);
    assert!(left.truck.pos.y < START.y - 10.0, "{:?}", left.truck.pos);
}

#[test]
fn in_reverse_the_steer_turns_the_truck_the_other_way() {
    let mut world = parked_at(START, 0.0, truck_tuning());
    drive(&mut world, "down:90 down+right:30");
    assert!(world.truck.heading < -0.2, "{}", world.truck.heading);
}

#[test]
fn the_truck_turns_about_its_rear_wheels() {
    // A step of turn moves the rear wheels' middle only by the step's roll.
    let mut world = parked_at(START, 0.0, truck_tuning());
    drive(&mut world, "up:60");
    let rear = |truck: &Truck| truck.pos - truck.forward() * truck_tuning().pivot;
    let (before, speed) = (rear(&world.truck), world.truck.speed());
    drive(&mut world, "up+right");
    let moved = (rear(&world.truck) - before).length();
    assert!(moved <= speed * DT * 1.05, "the pivot moved {moved}, at {speed} a second");
    // At no pivot the middle stays where its roll takes it, and the back swings.
    let kart = TruckTuning {
        pivot: 0.0,
        ..truck_tuning()
    };
    let mut world = parked_at(START, 0.0, kart);
    drive(&mut world, "up:60");
    let (middle, speed) = (world.truck.pos, world.truck.speed());
    drive(&mut world, "up+right");
    assert!((world.truck.pos - middle).length() <= speed * DT * 1.05);
}

#[test]
fn a_hard_turn_at_speed_slides_and_the_handbrake_slides_more() {
    let turn = "up:150 up+right:40";
    let slide = most_slide(&mut parked_at(START, 0.0, truck_tuning()), turn);
    let handbrake = most_slide(&mut parked_at(START, 0.0, truck_tuning()), "up:150 up+right+a:40");
    assert!(slide > truck_tuning().skid_speed, "slid at {slide}");
    assert!(handbrake > slide * 1.5, "the handbrake slid at {handbrake}, without at {slide}");
    // Lower grip slides more.
    let loose = TruckTuning {
        grip: 3.0,
        ..truck_tuning()
    };
    let loose = most_slide(&mut parked_at(START, 0.0, loose), turn);
    assert!(loose > slide * 1.3, "grip 3 slid at {loose}, grip 6 at {slide}");
}

#[test]
fn a_slide_leaves_skid_marks_and_grip_ends_it() {
    let mut world = parked_at(START, 0.0, truck_tuning());
    drive(&mut world, "up:150 up+right+a:30");
    let marks = world.skids.marks.len();
    assert!(marks > 10, "{marks} marks");
    let lines = world.skids.lines();
    let points: usize = lines.iter().map(Vec::len).sum();
    assert_eq!(points, marks * 2, "each mark is a point of each rear wheel's line");
    drive(&mut world, "wait:60");
    assert!(world.truck.slide() < 1.0, "still sliding at {}", world.truck.slide());
    // Once it no longer slides it leaves no more, and the marks stay where they are.
    let left = world.skids.clone();
    drive(&mut world, "wait:60");
    assert_eq!(world.skids.marks, left.marks);
    assert!(!world.skids.on);
}

#[test]
fn skid_marks_are_kept_to_their_most() {
    let mut world = parked_at(START, 0.0, truck_tuning());
    drive(&mut world, "up:90 up+right+a:900");
    let marks = world.skids.marks.len();
    assert!(marks > MAX_SKIDS / 2 && marks <= MAX_SKIDS, "{marks} marks");
}

#[test]
fn a_building_stops_the_truck_at_its_face_with_a_bump() {
    // The truck faces the building's west face from 90 pixels.
    let building = BUILDING;
    let at = vec2(building.x - 90.0 - HALF.x, building.y + 70.0);
    let mut world = parked_at(at, 0.0, truck_tuning());
    let events = drive(&mut world, "up:180");
    let front = world.truck.pos.x + HALF.x;
    assert!(front <= building.x && front > building.x - 12.0, "the front is at {front}");
    let Some(Event::Bumped { speed }) = events.first() else {
        panic!("no bump: {events:?}");
    };
    assert!(*speed > 120.0, "bumped at {speed}");
    assert!(world.bumps >= 1);
    assert_eq!(world.truck.heading, 0.0, "a square hit does not turn it");
}

#[test]
fn a_truck_driven_into_a_building_s_corner_at_an_angle_slides_off_and_is_never_inside() {
    // The helper checks after every step that the box is in no solid.
    let building = BUILDING;
    for heading in [0.3, 0.7, -0.4, FRAC_PI_2 - 0.2] {
        let toward = vec2(building.x, building.y) - Vec2::from_angle(heading) * 120.0;
        let mut world = parked_at(toward, heading, truck_tuning());
        drive(&mut world, "up:150 up+right:60 up+left:60 down:30 up+a+right:60");
    }
}

#[test]
fn steering_hard_against_a_wall_never_turns_the_truck_into_it() {
    let building = BUILDING;
    let at = vec2(building.x - HALF.x - 30.0, building.y + 70.0);
    let mut world = parked_at(at, 0.0, truck_tuning());
    drive(&mut world, "up:60 up+left:120 up+right:240 down+left:60 up+a+right:120");
}

#[test]
fn the_city_s_edge_stops_the_truck() {
    let mut world = parked_at(vec2(200.0, 400.0), PI, truck_tuning());
    drive(&mut world, "up:180");
    let front = world.truck.pos.x - HALF.x;
    assert!((0.0..1.0).contains(&front), "its front is at x {front}");
    assert!(world.truck.velocity.x.abs() < 30.0, "{:?}", world.truck.velocity);
}

#[test]
fn circling_for_a_minute_keeps_the_heading_between_minus_pi_and_pi() {
    let mut world = parked_at(START, 0.0, truck_tuning());
    let (mut wraps, mut last) = (0, 0.0);
    drive_each(&mut world, "up+right:3600", |world| {
        let heading = world.truck.heading;
        assert!((-PI..=PI).contains(&heading), "heading {heading}");
        if heading < last - PI {
            wraps += 1;
        }
        last = heading;
    });
    assert!(wraps >= 15, "{wraps} whole turns");
}

#[test]
fn a_minute_of_every_kind_of_driving_keeps_the_truck_out_of_every_solid() {
    // A drive round the lot that meets the building and the edge, checked each step.
    let mut world = parked_at(START, 0.0, truck_tuning());
    let script = "up:200 up+right:50 up:120 up+a+left:40 up:200 down:90 down+left:60 \
                  up+right:120 up:300 up+a+right:90 up:240 left+up:80 up:400 down+right:200 \
                  up+a:60 up+left:300 up:500";
    drive(&mut world, script);
    assert!(world.distance > 3000.0, "drove {}", world.distance);
    assert!(!world.truck.inside_any(&world.city.solids));
}

#[test]
fn the_open_lot_is_where_these_tests_think() {
    let world = parked_at(START, 0.0, truck_tuning());
    assert_eq!(world.city.start, START);
    let footprints: Vec<Rect> = world.city.buildings.iter().map(|building| building.rect).collect();
    assert_eq!(footprints, [BUILDING]);
}
