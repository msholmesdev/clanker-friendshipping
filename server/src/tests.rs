//! The module's rules on SpacetimeDB's test datastore, at times of the
//! tests' own.

use spacetimedb::test_utils::{TestAuth, TestContext};
use spacetimedb::{ConnectionId, Identity};

use super::*;

/// The time the tests start at, in microseconds.
const T0: i64 = 1_000_000_000;

/// `seconds` after the start, in microseconds.
fn at(seconds: f32) -> i64 {
    T0 + (seconds * MICROS) as i64
}

fn who(name: &str) -> Identity {
    Identity::from_claims("test", name)
}

/// A reducer call by the client named `name`.
fn call<T>(test: &TestContext, name: &str, body: impl FnOnce(&ReducerContext) -> Result<T, String>) -> Result<T, String> {
    let payload = format!(r#"{{"iss":"test","sub":"{name}"}}"#);
    let auth = TestAuth::from_jwt_payload(payload, ConnectionId::from_u128(1)).unwrap();
    test.with_reducer_tx(auth, body)
}

fn started() -> TestContext {
    let test = TestContext::new().unwrap();
    call(&test, "server", |ctx| {
        start(ctx, T0);
        Ok(())
    })
    .unwrap();
    test
}

fn truck(test: &TestContext, id: u32) -> Truck {
    test.db.truck().id().find(id).unwrap()
}

fn pose(test: &TestContext, id: u32) -> Pose {
    test.db.pose().truck().find(id).unwrap()
}

/// Puts truck `id` at `pos`, standing, at `now`, as a pose the server took.
fn place(test: &TestContext, id: u32, pos: Vec2, now: i64) {
    call(test, "server", |ctx| {
        set_pose(ctx, id, pos, 0.0, Vec2::ZERO, now);
        Ok(())
    })
    .unwrap();
}

fn yard(site: SiteId) -> Vec2 {
    rules().city.site(site).unwrap().yard.center()
}

#[test]
fn the_world_starts_with_a_bot_in_each_truck_and_a_load_at_each_dock() {
    let test = started();
    let tuning = &rules().tuning;
    assert_eq!(test.db.truck().count(), u64::from(tuning.online.trucks));
    assert!(test.db.truck().iter().all(|truck| truck.bot && truck.owner.is_none()));
    assert_eq!(test.db.pose().count(), u64::from(tuning.online.trucks));
    assert_eq!(test.db.dock().count(), goods::pickups(&rules().city).len() as u64);
    assert!(test.db.dock().iter().all(|dock| dock.load.is_some()));
    let ids: Vec<u32> = test.db.dock().iter().filter_map(|dock| dock.load.map(|load| load.id)).collect();
    let mut unique = ids.clone();
    unique.sort_unstable();
    unique.dedup();
    assert_eq!(unique.len(), ids.len(), "each load has an id of its own: {ids:?}");
    assert_eq!(test.db.bank().id().find(0).unwrap().total, 0);
}

#[test]
fn a_player_takes_a_free_truck_and_keeps_it() {
    let test = started();
    let ada = call(&test, "ada", |ctx| join_as(ctx, who("ada"), "ada")).unwrap();
    let bo = call(&test, "bo", |ctx| join_as(ctx, who("bo"), " Bo 2 ")).unwrap();
    assert_eq!((ada, bo), (0, 1));
    let first = truck(&test, 0);
    assert_eq!((first.name.as_str(), first.bot, first.owner), ("ADA", false, Some(who("ada"))));
    assert_eq!(first.money, rules().tuning.online.start_money);
    assert_eq!(truck(&test, 1).name, "BO 2");

    // Ada goes: a bot drives her truck, and it is still hers when she comes back.
    call(&test, "ada", |ctx| {
        leave(ctx, who("ada"));
        Ok(())
    })
    .unwrap();
    assert!(truck(&test, 0).bot);
    assert!(!test.db.player().identity().find(who("ada")).unwrap().online);
    let again = call(&test, "ada", |ctx| join_as(ctx, who("ada"), "ADA")).unwrap();
    assert_eq!(again, 0);
    assert!(!truck(&test, 0).bot);
    assert_eq!(truck(&test, 0).money, rules().tuning.online.start_money, "coming back does not pay again");
}

#[test]
fn a_bad_name_and_a_full_server_are_refused() {
    let test = started();
    for name in ["", "   ", "ABCDEFGHIJKLM", "A_B", "É"] {
        let refused = call(&test, "ada", |ctx| join_as(ctx, who("ada"), name)).unwrap_err();
        assert!(refused.contains("a name is"), "{name}: {refused}");
    }
    for n in 0..rules().tuning.online.trucks {
        let name = format!("p{n}");
        call(&test, &name, |ctx| join_as(ctx, who(&name), &name)).unwrap();
    }
    let full = call(&test, "late", |ctx| join_as(ctx, who("late"), "LATE")).unwrap_err();
    assert!(full.starts_with("the server is full"), "{full}");
}

#[test]
fn a_pose_the_truck_could_reach_is_taken_and_a_jump_is_not() {
    let test = started();
    let id = call(&test, "ada", |ctx| join_as(ctx, who("ada"), "ADA")).unwrap();
    let from = pose(&test, id).pos();
    let tuning = &rules().tuning;
    // A second at top speed, along x.
    let near = from + vec2(tuning.truck.max_speed, 0.0);
    call(&test, "ada", |ctx| drive_at(ctx, who("ada"), at(1.0), near, 0.0, vec2(100.0, 0.0))).unwrap();
    assert_eq!(pose(&test, id).pos(), near);
    assert!(truck(&test, id).distance > 0.0);
    // Ten cells in a tenth of a second.
    let far = near + vec2(640.0, 0.0);
    let refused = call(&test, "ada", |ctx| drive_at(ctx, who("ada"), at(1.1), far, 0.0, Vec2::ZERO)).unwrap_err();
    assert!(refused.contains("past"), "{refused}");
    assert_eq!(pose(&test, id).pos(), near, "a refused pose leaves the last");
    let outside = call(&test, "ada", |ctx| drive_at(ctx, who("ada"), at(9.0), vec2(-50.0, 10.0), 0.0, Vec2::ZERO)).unwrap_err();
    assert!(outside.contains("outside the city"), "{outside}");
    let nobody = call(&test, "cy", |ctx| drive_at(ctx, who("cy"), at(2.0), near, 0.0, Vec2::ZERO)).unwrap_err();
    assert_eq!(nobody, "join first");
}

#[test]
fn a_truck_loads_in_the_yard_and_is_paid_at_a_drop_off_that_takes_its_load() {
    let test = started();
    let id = call(&test, "ada", |ctx| join_as(ctx, who("ada"), "ADA")).unwrap();
    let df1 = SiteId::pickup(1);
    let ready = test.db.dock().pickup().find(1).unwrap().load.unwrap();

    // Away from the yard it cannot load.
    place(&test, id, yard(SiteId::pickup(2)), at(1.0));
    let away = call(&test, "ada", |ctx| pick_up_at(ctx, truck_of(ctx, who("ada"))?, df1, at(1.0), false)).unwrap_err();
    assert!(away.contains("not in the yard"), "{away}");

    place(&test, id, yard(df1), at(2.0));
    call(&test, "ada", |ctx| pick_up_at(ctx, truck_of(ctx, who("ada"))?, df1, at(2.0), false)).unwrap();
    assert_eq!(truck(&test, id).cargo, Some(ready));
    let dock = test.db.dock().pickup().find(1).unwrap();
    assert_eq!(dock.load, None);
    let restock = rules().tuning.loads.restock;
    assert_eq!(dock.ready_at.to_micros_since_unix_epoch(), at(2.0 + restock));
    let full = call(&test, "ada", |ctx| pick_up_at(ctx, truck_of(ctx, who("ada"))?, SiteId::pickup(2), at(2.0), false)).unwrap_err();
    assert_eq!(full, "the truck is full");

    // A type B load at another drop-off is refused; where it goes, it pays the game's pay.
    let load = ready.load();
    let dropoffs = goods::dropoffs(&rules().city);
    if let Some(to) = load.to {
        let wrong = *dropoffs.iter().find(|&&site| site != to).unwrap();
        place(&test, id, yard(wrong), at(30.0));
        let refused = call(&test, "ada", |ctx| deliver_at(ctx, truck_of(ctx, who("ada"))?, wrong, false)).unwrap_err();
        assert!(refused.contains("does not take"), "{refused}");
    }
    let to = load.to.unwrap_or(dropoffs[0]);
    place(&test, id, yard(to), at(60.0));
    let pay = call(&test, "ada", |ctx| deliver_at(ctx, truck_of(ctx, who("ada"))?, to, false)).unwrap();
    assert_eq!(Some(pay), goods::pay(&rules().city, &load, to, &rules().tuning.loads));
    let done = truck(&test, id);
    assert_eq!(done.cargo, None);
    assert_eq!(done.money, rules().tuning.online.start_money + pay);
    assert_eq!((done.earned, done.deliveries, done.pickups), (u64::from(pay), 1, 1));
    assert_eq!((done.last_paid, done.last_pay), (Some(Site::of(to)), pay));
}

#[test]
fn a_dock_restocks_when_its_time_comes() {
    let test = started();
    let id = call(&test, "ada", |ctx| join_as(ctx, who("ada"), "ADA")).unwrap();
    place(&test, id, yard(SiteId::pickup(1)), at(1.0));
    call(&test, "ada", |ctx| pick_up_at(ctx, truck_of(ctx, who("ada"))?, SiteId::pickup(1), at(1.0), false)).unwrap();
    let restock = rules().tuning.loads.restock;
    let tick = |seconds: f32| {
        call(&test, "server", |ctx| {
            step(ctx, at(seconds));
            Ok(())
        })
        .unwrap();
    };
    tick(restock);
    assert_eq!(test.db.dock().pickup().find(1).unwrap().load, None);
    tick(restock + 1.5);
    let load = test.db.dock().pickup().find(1).unwrap().load.unwrap();
    assert_eq!(load.from, 1);
    assert!(load.id >= goods::pickups(&rules().city).len() as u32, "a new load has a new id");
}

#[test]
fn money_given_goes_to_the_bank() {
    let test = started();
    call(&test, "ada", |ctx| join_as(ctx, who("ada"), "ADA")).unwrap();
    call(&test, "ada", |ctx| {
        let mut truck = truck_of(ctx, who("ada"))?;
        truck.money = 100;
        ctx.db.truck().id().update(truck);
        Ok(())
    })
    .unwrap();
    call(&test, "ada", |ctx| contribute(ctx, 40)).unwrap();
    assert_eq!(truck(&test, 0).money, 60);
    assert_eq!(truck(&test, 0).contributed, 40);
    assert_eq!(test.db.bank().id().find(0).unwrap().total, 40);
    let refused = call(&test, "ada", |ctx| contribute(ctx, 61)).unwrap_err();
    assert!(refused.contains("cannot give"), "{refused}");
}

/// Five minutes of the server's ticks, with every truck a bot's: each stays
/// in the city and on its way, and the bots load and deliver.
#[test]
fn bots_drive_the_loop_on_their_own() {
    let test = started();
    let Rules { city, tuning } = rules();
    let every = tuning.online.tick;
    let ticks = (300.0 / every) as u32;
    // A bot moves at its speed along its way, or is towed to a site when
    // it is lost off the road.
    let per_tick = tuning.online.bot_speed * every * 1.01 + 0.5;
    let (mut moves, mut tows) = (0u32, 0u32);
    let poses = || {
        let mut all: Vec<Pose> = test.db.pose().iter().collect();
        all.sort_by_key(|pose| pose.truck);
        all.into_iter().map(|pose| pose.pos()).collect::<Vec<Vec2>>()
    };
    let mut last = poses();
    for n in 1..=ticks {
        call(&test, "server", |ctx| {
            step(ctx, at(n as f32 * every));
            Ok(())
        })
        .unwrap();
        let now = poses();
        for (before, after) in last.iter().zip(&now) {
            assert!(city.world.contains(*after), "a bot left the city: {after:?}");
            let moved = (*after - *before).length();
            moves += u32::from(moved > 0.0);
            tows += u32::from(moved > per_tick);
        }
        last = now;
    }
    let deliveries: u32 = test.db.truck().iter().map(|truck| truck.deliveries).sum();
    let pickups: u32 = test.db.truck().iter().map(|truck| truck.pickups).sum();
    let earned: u64 = test.db.truck().iter().map(|truck| truck.earned).sum();
    println!("{pickups} loads, {deliveries} delivered, ${earned}, {moves} moves, {tows} tows");
    assert!(pickups >= tuning.online.trucks, "{pickups} loads taken by {} bots in five minutes", tuning.online.trucks);
    assert!(deliveries >= tuning.online.trucks / 2, "{deliveries} delivered in five minutes");
    assert!(earned > 0);
    assert!(tows <= 2, "{tows} bots towed in five minutes");
    assert!(moves > ticks * tuning.online.trucks / 2, "the bots moved in only {moves} of their ticks");
}

#[test]
fn a_bot_pays_its_share_of_a_player_pay() {
    let test = started();
    let id = 0;
    let df1 = SiteId::pickup(1);
    let load = test.db.dock().pickup().find(1).unwrap().load.unwrap().load();
    call(&test, "server", |ctx| pick_up_at(ctx, ctx.db.truck().id().find(id).unwrap(), df1, at(1.0), true)).unwrap();
    let to = load.to.unwrap_or(goods::dropoffs(&rules().city)[0]);
    let pay = call(&test, "server", |ctx| deliver_at(ctx, ctx.db.truck().id().find(id).unwrap(), to, true)).unwrap();
    let full = goods::pay(&rules().city, &load, to, &rules().tuning.loads).unwrap();
    assert_eq!(pay, (full as f32 * rules().tuning.online.bot_pay).round() as u32);
}

