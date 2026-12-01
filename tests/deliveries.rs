//! The delivery loop, build step 6: the pickups make goods of type A or B
//! with a rarity roll, a truck stopped in a pickup's yard takes the load, one
//! stopped at a drop-off that takes it delivers it and is paid, the GPS turns
//! to the next site, and the auto-steer runs the loop with no player. The
//! route to the first delivery in `scripts/routes/` is replayed here.

mod common;

use std::collections::BTreeSet;

use engine::prelude::*;
use friendshipping::city::{City, SiteId, SiteKind};
use friendshipping::goods::{self, GoodsKind, Load};
use friendshipping::truck::Truck;
use friendshipping::{Event, Tuning, World};

/// Ten cells by seven: DF 1's yard on top of its warehouse at the top left,
/// RF 1's at the top right and RF 2's at the bottom right.
///
/// ```text
///      0123456789
///   0  S.........
///   1  .pp.aa.rr.
///   2  .WW.aa.WW.
///   3  ..........
///   4  .bb.cc.rr.
///   5  .bb.cc.WW.
///   6  ..........
/// ```
fn town() -> City {
    let rows = [
        "S.........",
        ".pp.aa.rr.",
        ".WW.aa.WW.",
        "..........",
        ".bb.cc.rr.",
        ".bb.cc.WW.",
        "..........",
    ];
    common::city(&rows.map(String::from))
}

const DF1: SiteId = SiteId::pickup(1);
const RF1: SiteId = SiteId::dropoff(1);
const RF2: SiteId = SiteId::dropoff(2);

/// The tuning these tests count with, whatever `tuning.toml` says.
fn tuning() -> Tuning {
    let mut tuning = Tuning::default();
    let loads = &mut tuning.loads;
    loads.restock = 20.0;
    loads.b_chance = 0.35;
    loads.rarity = 0.15;
    loads.base = 2.0;
    loads.pay_a = 1.0;
    loads.pay_b = 3.0;
    loads.load_speed = 40.0;
    tuning
}

fn in_town() -> World {
    World::in_city(1, tuning(), town())
}

/// The truck parked, still, in the middle of a site's yard, facing east.
fn park(world: &mut World, site: SiteId) {
    let yard = world.city.site(site).expect("the site").yard;
    world.truck = Truck::parked(yard.center(), 0.0);
    world.camera = world.camera_target();
}

/// One step with the player's hands off, checked; its events.
fn step(world: &mut World) -> Vec<Event> {
    let mut events = Vec::new();
    world.step(&Input::NONE, &mut events);
    if let Err(error) = world.check_invariants() {
        panic!("{error}");
    }
    events
}

/// A load of a type, made at DF 1 with a rarity of 0.1.
fn load(world: &mut World, to: Option<SiteId>) -> Load {
    Load {
        id: world.goods.ids.next_id(),
        kind: if to.is_some() { GoodsKind::B } else { GoodsKind::A },
        from: DF1,
        to,
        rarity: 0.1,
        made: 0,
    }
}

fn texts(world: &World) -> Vec<String> {
    let mut list = DrawList::new();
    world.draw(&mut list);
    (list.tagged("hud"))
        .filter_map(|command| match &command.op {
            Op::Text { text, .. } => Some(text.clone()),
            _ => None,
        })
        .collect()
}

#[test]
fn every_pickup_starts_with_a_load_and_about_a_third_are_type_b() {
    let tuning = tuning();
    let (mut loads, mut b) = (0, 0);
    for seed in 0..200 {
        let world = World::new(seed, tuning.clone());
        let goods = &world.goods;
        assert_eq!(goods.docks.len(), 6);
        assert_eq!((goods.cargo, goods.money, goods.pickups, goods.deliveries), (None, 0, 0, 0));
        let ids: BTreeSet<u32> = goods.docks.iter().filter_map(|dock| dock.load.map(|load| load.id)).collect();
        assert_eq!(ids.len(), 6, "a load at each, each its own id");
        for dock in &goods.docks {
            let load = dock.load.expect("a load");
            assert_eq!(load.from, dock.site);
            assert!((0.0..0.15).contains(&load.rarity), "{}", load.rarity);
            match load.kind {
                GoodsKind::A => assert_eq!(load.to, None),
                GoodsKind::B => {
                    assert_eq!(load.to.expect("its drop-off").kind, SiteKind::Dropoff);
                    b += 1;
                }
            }
            loads += 1;
        }
    }
    let share = b as f32 / loads as f32;
    assert!((0.30..0.40).contains(&share), "{b} of {loads} are type B");
}

#[test]
fn a_truck_stopped_in_a_pickup_s_yard_takes_its_load_and_the_gps_turns_to_a_drop_off() {
    let mut world = in_town();
    world.goods.docks[0].load = Some(load(&mut world, None));
    let waiting = world.goods.docks[0].load.expect("a load");
    park(&mut world, DF1);
    let events = step(&mut world);
    let nearest = goods::nearest(&world.city, DF1, &[RF1, RF2]).expect("a drop-off");
    assert_eq!(nearest, RF1, "RF 1 is the nearer by road");
    assert_eq!(
        events,
        [
            Event::PickedUp { site: DF1, load: waiting.id, kind: GoodsKind::A, to: None },
            Event::TargetChanged { target: Some(RF1) },
        ]
    );
    assert_eq!(world.goods.cargo, Some(waiting));
    assert_eq!(world.goods.docks[0].load, None);
    assert_eq!(world.goods.pickups, 1);
    assert_eq!(world.target, Some(RF1));

    // A type B load turns the GPS to its own drop-off, though RF 1 is nearer.
    let mut world = in_town();
    let bound = load(&mut world, Some(RF2));
    world.goods.docks[0].load = Some(bound);
    park(&mut world, DF1);
    step(&mut world);
    assert_eq!((world.goods.cargo, world.target), (Some(bound), Some(RF2)));
}

#[test]
fn a_pickup_has_a_new_load_restock_seconds_after_its_last_is_taken() {
    let mut world = in_town();
    park(&mut world, DF1);
    step(&mut world);
    assert!(world.goods.cargo.is_some());
    assert_eq!(texts(&world)[0], "DF 1 - TRUCK FULL");
    for at in 1..1200 {
        let events = step(&mut world);
        assert!(events.is_empty(), "step {at}: {events:?}");
        if at == 600 {
            let held = world.goods.cargo.take();
            assert_eq!(texts(&world)[0], "DF 1 - NEXT LOAD IN 10 S");
            world.goods.cargo = held;
        }
    }
    let events = step(&mut world);
    let made = world.goods.docks[0].load.expect("a new load");
    assert_eq!(events, [Event::GoodsReady { site: DF1, load: made.id, kind: made.kind }]);
    assert_eq!(made.made, 1201, "made on the step it was ready");
}

#[test]
fn a_truck_that_drives_through_a_yard_or_is_full_takes_nothing() {
    let mut world = in_town();
    park(&mut world, DF1);
    world.truck.velocity = vec2(120.0, 0.0);
    assert!(step(&mut world).is_empty(), "too fast to load");
    assert_eq!(world.goods.cargo, None);
    assert_eq!(texts(&world)[0], "DF 1 - STOP TO LOAD");

    let mut world = in_town();
    let full = load(&mut world, Some(RF2));
    world.goods.cargo = Some(full);
    park(&mut world, DF1);
    assert!(step(&mut world).is_empty(), "the trailer is full");
    assert_eq!(world.goods.cargo, Some(full));
    assert!(world.goods.docks[0].load.is_some());
}

#[test]
fn a_type_a_load_is_paid_by_its_road_length_at_any_drop_off() {
    let mut world = in_town();
    let carried = load(&mut world, None);
    world.goods.cargo = Some(carried);
    world.target = Some(RF2);
    park(&mut world, RF2);
    let cells = world.city.route_length(DF1, RF2).expect("a road");
    let pay = (2.0 * cells as f32 * 1.0 * 1.1_f32).round() as u32;
    let events = step(&mut world);
    assert_eq!(
        events,
        [
            Event::Delivered { site: RF2, load: carried.id, pay, money: pay },
            Event::TargetChanged { target: Some(DF1) },
        ],
        "{cells} cells"
    );
    assert_eq!((world.goods.cargo, world.goods.money, world.goods.deliveries), (None, pay, 1));
    let shown = texts(&world);
    assert_eq!(shown[0], format!("RF 2 - PAID ${pay}"));
    assert!(shown.contains(&format!("${pay}")) && shown.contains(&format!("+${pay}")), "{shown:?}");
    // The gain shows for four seconds.
    for _ in 0..240 {
        step(&mut world);
    }
    assert!(!texts(&world).contains(&format!("+${pay}")));
}

#[test]
fn a_type_b_load_is_delivered_only_at_its_own_drop_off() {
    let mut world = in_town();
    let carried = load(&mut world, Some(RF1));
    world.goods.cargo = Some(carried);
    park(&mut world, RF2);
    assert!(step(&mut world).is_empty(), "RF 2 does not take it");
    assert_eq!(world.goods.cargo, Some(carried));
    assert_eq!(texts(&world)[0], "RF 2 - THIS LOAD IS FOR RF 1");
    park(&mut world, RF1);
    let events = step(&mut world);
    let cells = world.city.route_length(DF1, RF1).expect("a road");
    let pay = (2.0 * cells as f32 * 3.0 * 1.1_f32).round() as u32;
    assert!(matches!(events[0], Event::Delivered { site: RF1, pay: paid, .. } if paid == pay), "{events:?}");
    assert_eq!(world.goods.money, pay);
}

#[test]
fn pay_is_base_times_length_times_the_type_times_one_and_the_rarity() {
    let mut world = in_town();
    let tuning = tuning().loads;
    let a = load(&mut world, None);
    let b = load(&mut world, Some(RF2));
    let cells = |to| world.city.route_length(DF1, to).expect("a road") as f32;
    let expect = |cells: f32, kind: f32| Some((2.0 * cells * kind * 1.1).round() as u32);
    assert_eq!(goods::pay(&world.city, &a, RF1, &tuning), expect(cells(RF1), 1.0));
    assert_eq!(goods::pay(&world.city, &a, RF2, &tuning), expect(cells(RF2), 1.0));
    assert_eq!(goods::pay(&world.city, &b, RF2, &tuning), expect(cells(RF2), 3.0));
    assert_eq!(goods::pay(&world.city, &b, RF1, &tuning), None, "not its drop-off");
    assert_eq!(goods::pay(&world.city, &a, DF1, &tuning), None, "not a drop-off");
}

#[test]
fn the_crates_the_badges_the_stripe_and_the_hud_show_the_goods() {
    let mut world = in_town();
    let waiting = world.goods.docks[0].load.expect("a load");
    let drawn = |world: &World| {
        let mut list = DrawList::new();
        world.draw(&mut list);
        list
    };
    let list = drawn(&world);
    let crates: BTreeSet<u32> = list.tagged("load").filter_map(|command| command.tag.map(|tag| tag.id)).collect();
    assert_eq!(crates, BTreeSet::from([waiting.id]));
    let badges: BTreeSet<u32> = list.tagged("rf_badge").filter_map(|command| command.tag.map(|tag| tag.id)).collect();
    assert_eq!(badges, BTreeSet::from([1, 2]));
    let empty = list.tagged("truck").count();
    let shown = texts(&world);
    assert!(shown.contains(&"EMPTY - LOAD AT A DF".to_string()) && shown.contains(&"$0".to_string()), "{shown:?}");

    // On the truck: no crate at the dock, a stripe in the load's color, and
    // the load and its pay at the GPS's target in the HUD.
    let carried = load(&mut world, Some(RF2));
    world.goods.docks[0].load = None;
    world.goods.cargo = Some(carried);
    world.target = Some(RF2);
    let list = drawn(&world);
    assert_eq!(list.tagged("load").count(), 0);
    assert_eq!(list.tagged("truck").count(), empty + 1, "a stripe");
    let color = goods::load_color(&world.look(), &carried);
    assert_eq!(color, world.tuning.goods[1], "RF 2's color is the second of the goods");
    let striped = list.tagged("truck").any(|command| matches!(&command.op, Op::Polygon { color: c, .. } if *c == color));
    assert!(striped);
    let pay = goods::pay(&world.city, &carried, RF2, &world.tuning.loads).expect("pay");
    assert!(texts(&world).contains(&format!("LOAD B TO RF 2 - ${pay}")), "{:?}", texts(&world));
    // A type A load is cardboard.
    let plain = load(&mut world, None);
    assert_eq!(goods::load_color(&world.look(), &plain), world.look().palette.sand.face);
}

#[test]
fn the_auto_steer_runs_the_loop_with_no_player() {
    let mut world = World::new(1, Tuning::default());
    let mut events = Vec::new();
    world.step(&Input { b: true, ..Input::NONE }, &mut events);
    let mut paid = 0;
    let mut order = Vec::new();
    for at in 1..=6 * 60 * 60 {
        for event in step(&mut world) {
            match event {
                Event::PickedUp { site, .. } => order.push(format!("up at {}", site.label())),
                Event::Delivered { site, pay, money, .. } => {
                    paid += pay;
                    assert_eq!(money, paid);
                    order.push(format!("off at {}", site.label()));
                }
                _ => {}
            }
        }
        if world.goods.deliveries == 2 {
            println!("two deliveries in {:.0} s: {order:?}, ${paid}", at as f32 / 60.0);
            assert_eq!(order.len(), 4);
            assert!(order[0].starts_with("up") && order[1].starts_with("off"), "{order:?}");
            assert!(order[2].starts_with("up") && order[3].starts_with("off"), "{order:?}");
            assert_eq!(world.goods.money, paid);
            return;
        }
    }
    panic!("not two deliveries in six minutes: {order:?}, the truck at {:?}", world.truck.pos);
}

#[test]
fn a_load_out_of_place_fails_the_check() {
    let world = World::new(1, Tuning::default());
    let mut wrong = world.clone();
    if let Some(load) = &mut wrong.goods.docks[0].load {
        load.from = SiteId::pickup(2);
    }
    let error = wrong.check_invariants().expect_err("made elsewhere");
    assert!(error.contains("DF 1") && error.contains("DF 2"), "{error}");

    let mut wrong = world.clone();
    wrong.goods.cargo = wrong.goods.docks[0].load;
    let error = wrong.check_invariants().expect_err("in two places");
    assert!(error.contains("at a dock"), "{error}");

    let mut wrong = world.clone();
    if let Some(load) = &mut wrong.goods.docks[0].load {
        load.kind = GoodsKind::B;
        load.to = Some(SiteId::pickup(3));
    }
    let error = wrong.check_invariants().expect_err("B to a pickup");
    assert!(error.contains("type B"), "{error}");
}

#[test]
fn the_goods_are_the_same_every_run_and_go_on_from_a_snapshot() {
    let script = Script::parse_inline("b wait:3100").expect("a valid inline script");
    let run = Run::<World>::new(1, Tuning::default(), script);
    check_determinism(&run).expect("the run is the same twice");
    check_restore(&run).expect("the run goes on from a snapshot");
}

#[test]
fn the_kept_routes_reach_the_first_pickup_and_delivery() {
    match check_routes::<World>("scripts/routes") {
        Ok(count) => assert!(count >= 2, "{count} routes"),
        Err(failures) => panic!("{failures}"),
    }
}
