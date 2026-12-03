//! The module's rules on SpacetimeDB's test datastore, at times of the
//! tests' own.

use spacetimedb::test_utils::{TestAuth, TestContext};
use spacetimedb::{ConnectionId, Identity};

use super::*;

/// A reducer call with the claims `payload`, a JWT's as a server validated it.
fn call_with<T>(test: &TestContext, payload: &str, body: impl FnOnce(&ReducerContext) -> Result<T, String>) -> Result<T, String> {
    let auth = TestAuth::from_jwt_payload(payload, ConnectionId::from_u128(2)).unwrap();
    test.with_reducer_tx(auth, body)
}

/// The CLI's own login, which publishes the database and owns it.
const OWNER: &str = r#"{"iss":"https://auth.spacetimedb.com","sub":"the-owner"}"#;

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
    call_with(&test, OWNER, |ctx| {
        record_owner(ctx);
        Ok(())
    })
    .unwrap();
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

fn bot(test: &TestContext, id: u32) -> Bot {
    test.db.bot().truck().find(id).unwrap()
}

/// The pixels truck `id` has driven that its row has not taken.
fn driven(test: &TestContext, id: u32) -> f64 {
    test.db.driven().truck().find(id).map_or(0.0, |row| row.pixels)
}

/// A step of the world at `seconds`.
fn step_at(test: &TestContext, seconds: f32) {
    call(test, "server", |ctx| {
        step(ctx, at(seconds));
        Ok(())
    })
    .unwrap();
}

/// The server's tick at `seconds`, which stops while nobody is online.
fn tick_at_time(test: &TestContext, seconds: f32) {
    call(test, "server", |ctx| {
        tick_at(ctx, at(seconds));
        Ok(())
    })
    .unwrap();
}

fn leave_as(test: &TestContext, name: &str) {
    call(test, name, |ctx| {
        leave(ctx, who(name));
        Ok(())
    })
    .unwrap();
}

/// Every truck's pose, by id.
fn poses(test: &TestContext) -> Vec<Vec2> {
    let mut all: Vec<Pose> = test.db.pose().iter().collect();
    all.sort_by_key(|pose| pose.truck);
    all.into_iter().map(|pose| pose.pos()).collect()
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
fn a_player_sets_what_their_truck_is_and_keeps_it_while_away() {
    let test = started();
    let ada = call(&test, "ada", |ctx| join_as(ctx, who("ada"), "ADA")).unwrap();
    assert_eq!(truck(&test, ada).vehicle, Vehicle::Truck, "her truck is as its bot had it");
    call(&test, "ada", |ctx| set_vehicle_of(ctx, who("ada"), Vehicle::Semi)).unwrap();
    assert_eq!(truck(&test, ada).vehicle, Vehicle::Semi);
    assert_eq!(Vehicle::of(truck(&test, ada).vehicle.game()), Vehicle::Semi);
    let refused = call(&test, "bo", |ctx| set_vehicle_of(ctx, who("bo"), Vehicle::Semi));
    assert!(refused.is_err(), "Bo has not joined, so he has no truck to set");

    // Ada goes: her bot drives her semi as it is, at every site.
    call(&test, "ada", |ctx| {
        leave(ctx, who("ada"));
        Ok(())
    })
    .unwrap();
    let every = rules().tuning.online.tick;
    for n in 1..=(30.0 / every) as u32 {
        call(&test, "server", |ctx| {
            step(ctx, at(n as f32 * every));
            Ok(())
        })
        .unwrap();
    }
    assert_eq!(truck(&test, ada).vehicle, Vehicle::Semi);
    let refused = call(&test, "ada", |ctx| set_vehicle_of(ctx, who("ada"), Vehicle::Truck));
    assert!(refused.is_err(), "a truck a bot drives is not set");
}

#[test]
fn a_bot_drives_its_own_vehicle_and_an_old_world_takes_them() {
    let test = started();
    let trucks = rules().tuning.online.trucks;
    for id in 0..trucks {
        assert_eq!(truck(&test, id).vehicle, bot_vehicle(id));
    }
    assert!((0..trucks).any(|id| bot_vehicle(id) == Vehicle::Semi), "some bots drive semis");
    assert!((0..trucks).any(|id| bot_vehicle(id) == Vehicle::Truck), "and some small trucks");

    // A world made before vehicles has small trucks only, as the migration
    // left them: each bot takes its own at its next site, its first tick.
    for id in 0..trucks {
        let mut row = truck(&test, id);
        row.vehicle = Vehicle::Truck;
        test.db.truck().id().update(row);
    }
    call(&test, "server", |ctx| {
        step(ctx, at(rules().tuning.online.tick));
        Ok(())
    })
    .unwrap();
    for id in 0..trucks {
        assert_eq!(truck(&test, id).vehicle, bot_vehicle(id), "truck {id}");
    }
}

#[test]
fn a_hub_name_is_drawn_in_capitals_and_a_name_with_nothing_to_draw_is_refused() {
    let cases = [
        ("ada", "ADA"),
        ("  Bo  Peep ", "BO PEEP"),
        ("Zoë_Lane", "ZOLANE"),
        ("Rumpelstiltskin the Third", "RUMPELSTILTS"),
        ("K7QM-3XPA", "K7QM-3XPA"),
        ("Long name   that ends", "LONG NAME TH"),
        ("Twelve chars x", "TWELVE CHARS"),
    ];
    for (given, drawn) in cases {
        assert_eq!(clean_name(given).as_deref(), Ok(drawn), "{given}");
    }
    let test = started();
    for name in ["", "   ", "---", "ÉÉ", "🚚"] {
        let refused = call(&test, "ada", |ctx| join_as(ctx, who("ada"), name)).unwrap_err();
        assert!(refused.contains("a name has letters or digits"), "{name}: {refused}");
    }
}

#[test]
fn a_full_server_is_refused() {
    let test = started();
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
    assert_eq!(driven(&test, id), f64::from(tuning.truck.max_speed), "the distance waits in the small row");
    assert_eq!(truck(&test, id).distance, 0.0, "and the truck's row is not written for it");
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
    // What a tick writes besides the poses: a bot's row only when it sets
    // off, and a truck's only at a site.
    let (mut bot_writes, mut truck_writes) = (0u32, 0u32);
    let mut moved_by = vec![0.0f64; tuning.online.trucks as usize];
    let rows = || {
        let mut bots: Vec<Bot> = test.db.bot().iter().collect();
        bots.sort_by_key(|bot| bot.truck);
        let mut trucks: Vec<Truck> = test.db.truck().iter().collect();
        trucks.sort_by_key(|truck| truck.id);
        (bots, trucks)
    };
    let mut last = poses(&test);
    let mut last_rows = rows();
    for n in 1..=ticks {
        step_at(&test, n as f32 * every);
        let now = poses(&test);
        for (k, (before, after)) in last.iter().zip(&now).enumerate() {
            assert!(city.world.contains(*after), "a bot left the city: {after:?}");
            let moved = (*after - *before).length();
            moves += u32::from(moved > 0.0);
            tows += u32::from(moved > per_tick);
            if moved <= per_tick {
                moved_by[k] += f64::from(moved);
            }
        }
        let now_rows = rows();
        bot_writes += (last_rows.0.iter().zip(&now_rows.0)).filter(|(a, b)| a != b).count() as u32;
        truck_writes += (last_rows.1.iter().zip(&now_rows.1)).filter(|(a, b)| a != b).count() as u32;
        last = now;
        last_rows = now_rows;
    }
    let deliveries: u32 = test.db.truck().iter().map(|truck| truck.deliveries).sum();
    let pickups: u32 = test.db.truck().iter().map(|truck| truck.pickups).sum();
    let earned: u64 = test.db.truck().iter().map(|truck| truck.earned).sum();
    println!("{pickups} loads, {deliveries} delivered, ${earned}, {moves} moves, {tows} tows, {bot_writes} bot rows and {truck_writes} truck rows written");
    assert!(pickups >= tuning.online.trucks, "{pickups} loads taken by {} bots in five minutes", tuning.online.trucks);
    assert!(deliveries >= tuning.online.trucks / 2, "{deliveries} delivered in five minutes");
    assert!(earned > 0);
    assert!(tows <= 2, "{tows} bots towed in five minutes");
    assert!(moves > ticks * tuning.online.trucks / 2, "the bots moved in only {moves} of their ticks");
    // A bot's row and its truck's are written about once a leg, not a tick.
    let legs = pickups + deliveries;
    assert!(bot_writes <= legs * 2 + tuning.online.trucks * 2, "{bot_writes} bot rows written in {legs} legs");
    assert!(truck_writes <= legs * 3 + tuning.online.trucks * 2, "{truck_writes} truck rows written in {legs} legs");
    assert!(bot_writes * 20 < moves, "{bot_writes} bot rows written in {moves} moves");
    // Each leg's length is added to its truck's distance when it ends: what
    // the bots drove, less the legs still on their way.
    let distance: f64 = test.db.truck().iter().map(|truck| truck.distance).sum();
    let drove: f64 = moved_by.iter().sum();
    assert!(distance <= drove * 1.001 + 1.0, "{distance:.0} px counted of {drove:.0} driven");
    assert!(distance >= drove * 0.6, "{distance:.0} px counted of {drove:.0} driven");
}

/// The tick goes only while a player is online: the first to join starts
/// it, and when the last has gone it stops itself, writing nothing.
#[test]
fn the_tick_stops_while_nobody_is_online_and_a_join_starts_it() {
    let test = started();
    let timers = || test.db.tick_timer().count();
    assert_eq!(timers(), 0, "nobody is online at the start");
    call(&test, "ada", |ctx| join_as(ctx, who("ada"), "ADA")).unwrap();
    assert_eq!(timers(), 1, "Ada's join starts the tick");
    call(&test, "bo", |ctx| join_as(ctx, who("bo"), "BO")).unwrap();
    assert_eq!(timers(), 1, "once");

    tick_at_time(&test, 1.0);
    let counter = || test.db.counter().id().find(0).unwrap().last_tick.to_micros_since_unix_epoch();
    assert_eq!(counter(), at(1.0), "the world steps while they play");
    leave_as(&test, "ada");
    tick_at_time(&test, 1.1);
    assert_eq!(counter(), at(1.1), "Bo is still online");
    assert_eq!(timers(), 1);

    leave_as(&test, "bo");
    let before = poses(&test);
    tick_at_time(&test, 1.2);
    assert_eq!(timers(), 0, "nobody is online: the tick stops");
    assert_eq!(counter(), at(1.1), "and wrote nothing");
    assert_eq!(poses(&test), before, "nor moved a bot");

    call(&test, "ada", |ctx| join_as(ctx, who("ada"), "ADA")).unwrap();
    assert_eq!(timers(), 1, "Ada is back: it goes again");
}

/// While the world rests, its bots stand where they were, and after it they
/// drive on from there, as if no time had passed.
#[test]
fn a_bot_drives_on_from_where_it_was_after_the_world_rests() {
    let test = started();
    let Rules { tuning, .. } = rules();
    let every = tuning.online.tick;
    let mut seconds = 0.0;
    for _ in 0..(20.0 / every) as u32 {
        seconds += every;
        step_at(&test, seconds);
    }
    let before = poses(&test);
    // An hour with no tick, and then one.
    seconds += 3600.0;
    step_at(&test, seconds);
    let most = tuning.online.bot_speed * MOST_GAP as f32 / MICROS * 1.01 + 0.5;
    for (id, (a, b)) in before.iter().zip(&poses(&test)).enumerate() {
        let moved = (*b - *a).length();
        assert!(moved <= most, "truck {id} moved {moved:.0} px after the rest, past {most:.0}");
    }
    // And the next ticks go on as ever.
    let before = poses(&test);
    seconds += every;
    step_at(&test, seconds);
    let per_tick = tuning.online.bot_speed * every * 1.01 + 0.5;
    let moved = before.iter().zip(&poses(&test)).filter(|(a, b)| (**b - **a).length() > 0.0).count();
    assert!(moved > 0, "the bots drive on");
    for (a, b) in before.iter().zip(&poses(&test)) {
        assert!((*b - *a).length() <= per_tick, "{a:?} to {b:?}");
    }
}

/// A bot's row from before `set_off`, with the epoch, takes the last tick as
/// when it was `along` its way: it drives on from there with no jump.
#[test]
fn a_bot_row_from_before_drives_on_from_where_it_was() {
    let test = started();
    let Rules { tuning, .. } = rules();
    let every = tuning.online.tick;
    let mut seconds = 0.0;
    for _ in 0..(5.0 / every) as u32 {
        seconds += every;
        step_at(&test, seconds);
    }
    let id = (0..tuning.online.trucks).find(|&id| bot(&test, id).path.len() >= 2 && pose(&test, id).speed() > 0.0).expect("a bot on its way");
    // As the module before `set_off` left it: where it was at the last tick.
    let mut old = bot(&test, id);
    old.along = bot_along(&old, at(seconds));
    old.set_off = Timestamp::UNIX_EPOCH;
    test.db.bot().truck().update(old.clone());
    let was = pose(&test, id).pos();
    step_at(&test, seconds + every);
    let moved = (pose(&test, id).pos() - was).length();
    let per_tick = tuning.online.bot_speed * every;
    assert!((moved - per_tick).abs() < 1.0, "it moved {moved:.1} px in a tick, not {per_tick:.1}");
    assert_eq!(bot(&test, id).set_off.to_micros_since_unix_epoch(), at(seconds));
}

/// A player's pixels driven wait in their small row, and their truck's
/// distance takes them at a site and when they go. A player who takes the
/// wheel from a bot keeps what the bot drove of its leg.
#[test]
fn a_trucks_distance_is_taken_at_a_site_and_when_its_player_goes() {
    let test = started();
    let tuning = &rules().tuning;
    // A bot drives truck 0 a while before Ada takes it.
    let every = tuning.online.tick;
    for n in 1..=(3.0 / every) as u32 {
        step_at(&test, n as f32 * every);
    }
    let start = rules().city.sites[0].yard.center() - vec2(0.0, 12.0);
    let bot_drove = (pose(&test, 0).pos() - start).length();
    assert!(bot_drove > 0.0, "the bot drove off");
    let id = call(&test, "ada", |ctx| join_as(ctx, who("ada"), "ADA")).unwrap();
    assert_eq!(id, 0);
    let counted = truck(&test, id).distance;
    assert!(counted >= f64::from(bot_drove) - 1.0, "{counted:.0} px counted of the bot's {bot_drove:.0}");
    assert!(bot(&test, id).path.is_empty(), "its way is done with");

    // Ada drives to DF 1 in two hops and loads there.
    let df1 = yard(SiteId::pickup(1));
    let from = pose(&test, id).pos();
    let hops = ((df1 - from).length() / (tuning.truck.max_speed * 0.5)).ceil().max(1.0) as u32;
    for hop in 1..=hops {
        let pos = from + (df1 - from) * (hop as f32 / hops as f32);
        call(&test, "ada", |ctx| drive_at(ctx, who("ada"), at(10.0 + hop as f32), pos, 0.0, Vec2::ZERO)).unwrap();
    }
    let ada_drove = f64::from((df1 - from).length());
    assert!((driven(&test, id) - ada_drove).abs() < 1.0);
    assert_eq!(truck(&test, id).distance, counted, "not yet");
    // Whatever the bots did in those seconds, her truck is empty and DF 1 has a load.
    let mut empty = truck(&test, id);
    empty.cargo = None;
    test.db.truck().id().update(empty);
    let mut dock = test.db.dock().pickup().find(1).unwrap();
    if dock.load.is_none() {
        dock.load = Some(Cargo { id: 999, b: false, from: 1, to: None, rarity: 0.0 });
        test.db.dock().pickup().update(dock);
    }
    call(&test, "ada", |ctx| pick_up_at(ctx, truck_of(ctx, who("ada"))?, SiteId::pickup(1), at(100.0), false)).unwrap();
    assert!((truck(&test, id).distance - counted - ada_drove).abs() < 1.0, "taken at the site");
    assert_eq!(driven(&test, id), 0.0);

    // A little more, and she goes.
    let on = df1 + vec2(10.0, 0.0);
    call(&test, "ada", |ctx| drive_at(ctx, who("ada"), at(101.0), on, 0.0, Vec2::ZERO)).unwrap();
    leave_as(&test, "ada");
    assert!((truck(&test, id).distance - counted - ada_drove - 10.0).abs() < 1.0, "taken when she goes");
    assert_eq!(driven(&test, id), 0.0);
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


/// A player of the engine's one sign-in is admitted: SpacetimeAuth's token
/// for the clanker client. A token of SpacetimeAuth for another app, of an
/// issuer nobody trusts, or none at all, is refused; the owner is admitted
/// with the CLI's login, and only the owner trusts another issuer.
#[test]
fn only_a_signed_in_player_or_the_owner_is_admitted() {
    let test = started();
    let player = format!(r#"{{"iss":"{ISSUER}","sub":"ada","aud":["{}"]}}"#, CLIENTS[0]);
    call_with(&test, &player, admit).unwrap();
    call_with(&test, OWNER, admit).unwrap();

    let other_app = format!(r#"{{"iss":"{ISSUER}","sub":"ada","aud":["someone-else"]}}"#);
    let refused = call_with(&test, &other_app, admit).unwrap_err();
    assert!(refused.contains("not the engine's client"), "{refused}");
    let test_issuer = r#"{"iss":"http://127.0.0.1:8765","sub":"bo","aud":["clanker-test"]}"#;
    let refused = call_with(&test, test_issuer, admit).unwrap_err();
    assert!(refused.contains("does not trust"), "{refused}");
    let none = test.with_reducer_tx(TestAuth::internal(), admit).unwrap_err();
    assert!(none.contains("no token"), "{none}");

    // Only the owner trusts the test issuer, and then its players come in.
    let trust_it = |ctx: &ReducerContext| trust_issuer(ctx, "http://127.0.0.1:8765".into(), "clanker-test".into());
    let refused = call_with(&test, &player, trust_it).unwrap_err();
    assert!(refused.contains("only the database's owner"), "{refused}");
    call_with(&test, OWNER, trust_it).unwrap();
    call_with(&test, OWNER, trust_it).unwrap();
    assert_eq!(test.db.trusted().count(), 1, "trusted once");
    call_with(&test, test_issuer, admit).unwrap();
}

/// The issuer and client this module admits are the ones the engine signs
/// players in with: its `net` crate's, read from its source beside this game.
#[test]
fn the_issuer_and_client_are_the_engines() {
    let source = std::fs::read_to_string("../../clanker-engine/crates/net/src/token.rs").expect("the engine beside the game");
    let constant = |name: &str| -> String {
        let line = source.lines().find(|line| line.starts_with(&format!("pub const {name}: &str = "))).expect(name);
        line.split('"').nth(1).expect("a string").to_string()
    };
    assert_eq!(constant("ISSUER"), ISSUER);
    assert_eq!(CLIENTS, [constant("CLIENT_ID").as_str()]);
}
