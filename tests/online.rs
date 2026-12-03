//! Online play as the `World` sees it, with no server: the other trucks led
//! on and eased toward their poses and drawn, a truck in a yard asking the
//! server to load where offline it loads itself, and what the server holds
//! taken into the world, turning the GPS as offline. `server/` tests the
//! server's rules, and `cargo online-check` the two together.

mod common;

use engine::prelude::*;
use friendshipping::city::{City, SiteId};
use friendshipping::goods::{self, GoodsKind, Load};
use friendshipping::online::{Ask, Pose, REMOTE_IDS, Shared};
use friendshipping::palette::Family;
use friendshipping::truck::{self, Rig, Truck, Vehicle};
use friendshipping::{Event, Standing, Tuning, World};

/// Ten cells by seven: DF 1's yard at the top left, RF 1's at the top right
/// and RF 2's at the bottom right, as in `tests/deliveries.rs`.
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

fn world() -> World {
    let mut tuning = Tuning::default();
    tuning.traffic.count = 0;
    World::in_city(1, tuning, town())
}

fn online() -> World {
    let mut world = world();
    let start = world.city.start;
    world.go_online(7, "ADA", still(start));
    world
}

fn still(pos: Vec2) -> Pose {
    Pose {
        pos,
        heading: 0.0,
        velocity: Vec2::ZERO,
    }
}

fn yard(world: &World, site: SiteId) -> Vec2 {
    world.city.site(site).expect("the site").yard.center()
}

fn park(world: &mut World, site: SiteId) {
    world.truck = Truck::parked(yard(world, site), 0.0);
}

fn step(world: &mut World) -> Vec<Event> {
    let mut events = Vec::new();
    world.step(&Input::NONE, &mut events);
    world.check_invariants().expect("the world holds");
    events
}

fn load(id: u32, to: Option<SiteId>) -> Load {
    Load {
        id,
        kind: if to.is_some() { GoodsKind::B } else { GoodsKind::A },
        from: DF1,
        to,
        rarity: 0.1,
        made: 0,
    }
}

/// What the server holds, as `world` has it now.
fn shared(world: &World) -> Shared {
    let goods = &world.goods;
    Shared {
        docks: goods.docks.iter().map(|dock| (dock.site, dock.load, dock.restock)).collect(),
        cargo: goods.cargo,
        money: goods.money,
        pickups: goods.pickups,
        deliveries: goods.deliveries,
        last_paid: None,
        bank: 0,
        players: 1,
    }
}

fn drawn(world: &World) -> DrawList {
    let mut list = DrawList::new();
    world.draw(&mut list);
    list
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
fn offline_the_state_has_no_online_part() {
    let world = world();
    assert!(world.online.is_none());
    let state = world.inspect();
    assert!(state.get("truck").is_some());
    assert!(state.get("online").is_none(), "an offline state, and its hash, are as they were");
}

#[test]
fn going_online_puts_the_truck_where_the_server_has_it() {
    let mut world = world();
    world.goods.money = 999;
    let at = yard(&world, RF2);
    world.go_online(3, "ADA", Pose {
        pos: at,
        heading: 0.5,
        velocity: vec2(10.0, 0.0),
    });
    assert_eq!((world.truck.pos, world.truck.heading, world.truck.velocity), (at, 0.5, vec2(10.0, 0.0)));
    assert_eq!(world.goods.money, 0, "the money is the server's");
    assert!(world.autosteer.is_none());
    let online = world.online.as_ref().unwrap();
    assert_eq!((online.me, online.name.as_str()), (3, "ADA"));
    world.check_invariants().unwrap();
}

#[test]
fn online_a_truck_in_a_yard_asks_the_server_and_does_not_load_itself() {
    let mut world = online();
    park(&mut world, DF1);
    assert_eq!(world.ask_here(), Some(Ask::PickUp { site: DF1 }));
    step(&mut world);
    assert_eq!(world.take_asks(), vec![Ask::PickUp { site: DF1 }]);
    assert_eq!(world.goods.cargo, None, "online, the server loads the truck");
    assert!(world.goods.dock(DF1).unwrap().load.is_some());

    // Not again until the server answers or `ask_again` passes.
    let again = (world.tuning.online.ask_again / DT).round() as u32;
    for _ in 1..again {
        step(&mut world);
    }
    assert_eq!(world.take_asks(), vec![]);
    step(&mut world);
    assert_eq!(world.take_asks(), vec![Ask::PickUp { site: DF1 }]);

    // Too fast, or empty-handed at a drop-off: no ask.
    world.truck.velocity = vec2(world.tuning.loads.load_speed + 1.0, 0.0);
    assert_eq!(world.ask_here(), None);
    park(&mut world, RF1);
    assert_eq!(world.ask_here(), None);
}

#[test]
fn offline_the_same_truck_loads_itself() {
    let mut world = world();
    park(&mut world, DF1);
    step(&mut world);
    assert!(world.goods.cargo.is_some());
}

#[test]
fn a_load_from_the_server_turns_the_gps_and_a_delivery_shows_its_pay() {
    let mut world = online();
    park(&mut world, DF1);
    let mut held = shared(&world);
    held.cargo = Some(load(40, Some(RF2)));
    held.docks[0].1 = None;
    held.docks[0].2 = 600;
    held.pickups = 1;
    let events = world.apply_shared(&held);
    assert!(events.contains(&Event::PickedUp {
        site: DF1,
        load: 40,
        kind: GoodsKind::B,
        to: Some(RF2),
    }));
    assert_eq!(world.target, Some(RF2), "the GPS turns to where the load goes");
    assert_eq!(world.goods.dock(DF1).unwrap().load, None);
    step(&mut world);
    assert_eq!(world.goods.dock(DF1).unwrap().restock, 599, "the dock counts down for the title");

    // The server pays: the HUD shows it and the GPS turns to a pickup.
    park(&mut world, RF2);
    held.cargo = None;
    held.money = 640;
    held.deliveries = 1;
    held.last_paid = Some((RF2, 140));
    held.docks[0].1 = Some(load(41, None));
    let events = world.apply_shared(&held);
    assert!(events.contains(&Event::Delivered {
        site: RF2,
        load: 40,
        pay: 140,
        money: 640,
    }));
    assert_eq!(world.goods.money, 640);
    assert_eq!(world.target, Some(DF1));
    assert!(texts(&world).iter().any(|text| text == "+$140"));
    assert!(texts(&world).iter().any(|text| text == "$640"));
}

#[test]
fn another_truck_is_eased_to_its_pose_and_led_on_by_its_velocity() {
    let mut world = online();
    let start = world.city.start + vec2(200.0, 0.0);
    world.set_remote(2, "BO", Family::Teal, Vehicle::Truck, false, None);
    world.set_pose(2, still(start));
    let shown = |world: &World| world.online.as_ref().unwrap().others[0].shown;
    assert_eq!(shown(&world).pos, start, "its first pose is where it is drawn");

    // It moves on 30 pixels at 300 a second: the drawn truck eases there,
    // led on by the velocity for at most `lead` seconds.
    let pose = Pose {
        pos: start + vec2(30.0, 0.0),
        heading: 0.0,
        velocity: vec2(300.0, 0.0),
    };
    world.set_pose(2, pose);
    let mut last = shown(&world).pos.x;
    for _ in 0..60 {
        step(&mut world);
        let x = shown(&world).pos.x;
        assert!(x >= last - 0.01, "it never goes back");
        last = x;
    }
    let most = pose.pos.x + 300.0 * world.tuning.online.lead;
    assert!((last - most).abs() < 2.0, "after a second it is at {last}, led on to {most}");

    // A pose far off is drawn there at once.
    let far = start + vec2(0.0, 64.0 * 6.0);
    world.set_pose(2, still(far));
    step(&mut world);
    assert_eq!(shown(&world).pos, far);
}

#[test]
fn other_trucks_in_view_are_drawn_with_their_names_and_on_the_minimap() {
    let mut world = online();
    let near = world.truck.pos + vec2(150.0, 0.0);
    world.set_remote(2, "BO", Family::Teal, Vehicle::Truck, false, Some(load(5, None)));
    world.set_pose(2, still(near));
    world.set_remote(3, "TRUCK 4", Family::Lilac, Vehicle::Truck, true, None);
    world.set_pose(3, still(near + vec2(5000.0, 5000.0)));
    // Its own truck from the server is not another.
    world.set_remote(7, "ADA", Family::Sand, Vehicle::Truck, false, None);
    assert_eq!(world.online.as_ref().unwrap().others.len(), 2);

    let mut list = DrawList::new();
    world.draw(&mut list);
    let trucks: Vec<u32> = (list.tagged("truck")).filter_map(|command| command.tag.map(|tag| tag.id)).collect();
    assert!(trucks.contains(&(REMOTE_IDS + 2)), "BO, in view, is drawn");
    assert!(!trucks.contains(&(REMOTE_IDS + 3)), "the bot out of view is not");
    let texts = texts(&world);
    assert!(texts.iter().any(|text| text == "BO"), "{texts:?}");
    assert!(texts.iter().any(|text| text.starts_with("ADA - 1 PLAYER - BANK $0")), "{texts:?}");
    let dots = (list.tagged("minimap")).filter(|command| command.tag.is_some_and(|tag| tag.id == 9)).count();
    assert_eq!(dots, 4, "two dots, each a ring and a middle");

    world.drop_remote(2);
    assert_eq!(world.online.as_ref().unwrap().others.len(), 1);
}

#[test]
fn a_remote_semi_is_drawn_with_its_trailer_when_loaded_and_as_a_bobtail_when_not() {
    let mut world = online();
    assert_eq!(world.truck.rig, Rig::Truck);
    // BO's semi points south, its middle just behind the player's foot by
    // the small truck's length: as a bobtail it stands behind the player,
    // and with its trailer it reaches past and stands in front.
    let foot = (world.truck.body().corners().into_iter()).map(|corner| corner.y).fold(f32::MIN, f32::max);
    let pose = Pose {
        pos: vec2(world.truck.pos.x + 150.0, foot - truck::HALF.x - 1.0),
        heading: std::f32::consts::FRAC_PI_2,
        velocity: Vec2::ZERO,
    };
    let parts = |world: &World| -> Vec<Color> {
        (drawn(world).tagged("truck"))
            .filter(|command| command.tag.is_some_and(|tag| tag.id == REMOTE_IDS + 2))
            .filter_map(|command| match &command.op {
                Op::Polygon { color, .. } => Some(*color),
                _ => None,
            })
            .collect()
    };
    let in_front = |world: &World| {
        let order = world.standing_order();
        let at = |standing| order.iter().position(|it| *it == standing).unwrap();
        at(Standing::Remote(0)) > at(Standing::Truck)
    };
    let remote = |world: &World| world.online.as_ref().unwrap().others[0].clone();
    let tires = world.tuning.semi_colors.tire;
    let trailer = world.look().palette.trailer;

    world.set_remote(2, "BO", Family::Teal, Vehicle::Semi, false, None);
    world.set_pose(2, pose);
    assert_eq!(remote(&world).rig(), Rig::Bobtail);
    let bobtail = parts(&world);
    assert!(!bobtail.is_empty(), "the bobtail is drawn");
    assert!(!bobtail.contains(&trailer), "with no trailer");
    assert!(!in_front(&world), "the bobtail is short: it stands behind the player");

    let carried = load(5, None);
    world.set_remote(2, "BO", Family::Teal, Vehicle::Semi, false, Some(carried));
    assert_eq!(remote(&world).rig(), Rig::Semi);
    let semi = parts(&world);
    assert!(semi.len() > bobtail.len() + 5, "{} parts, the bobtail {}", semi.len(), bobtail.len());
    let color = goods::load_color(&world.look(), &carried);
    assert!(semi.contains(&color), "its {:?} in the load's color", goods::freight(&carried));
    let tire_parts = semi.iter().filter(|c| **c == tires).count();
    assert!(tire_parts >= 6, "the tractor's axles, the trailer's three and its plate: {tire_parts}");
    assert!(in_front(&world), "its trailer reaches past the player's foot");

    // The small truck with the same load is the small truck, its stripe in
    // the load's color, and stands as the small truck.
    world.set_remote(2, "BO", Family::Teal, Vehicle::Truck, false, Some(carried));
    assert_eq!(remote(&world).rig(), Rig::Truck);
    let small = parts(&world);
    assert!(small.contains(&color));
    assert_eq!(small.iter().filter(|c| **c == tires).count(), 0, "no semi's tires on it");
    assert!(!in_front(&world));
}

#[test]
fn a_notice_is_drawn_over_the_screen() {
    let mut world = online();
    world.set_notice(Some("OFFLINE - THE SERVER CLOSED THE CONNECTION".to_string()));
    assert!(texts(&world).iter().any(|text| text.starts_with("OFFLINE")));
    world.set_notice(None);
    assert!(!texts(&world).iter().any(|text| text.starts_with("OFFLINE")));
}
