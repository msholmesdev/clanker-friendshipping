//! The SpacetimeDB module of FriendShipping IO's online play: the shared world
//! as tables, on one server that is always on. It is not lockstep (A97's
//! shape 2): it is shape 1, the state on the server, whose reducers check each
//! player's intent against the game's own rules.
//!
//! - A `truck` is one of `[online] trucks`, made by `init`. A player who
//!   `join`s takes one that no player has and keeps it: a bot drives it while
//!   they are away, and earns for them at `bot_pay` of a player's pay.
//! - A truck's `pose` is where it is. A player's client drives its truck
//!   itself and sends its pose through `drive`, which refuses one farther from
//!   the last than the truck could have gone. The `tick` moves the bots.
//! - The world rests while nobody is online: the `tick` stops itself when it
//!   finds no player online, and a player's `join` starts it again, with each
//!   bot where it was. A database is billed for what it writes, so a tick
//!   writes only the poses of the bots on their way: a bot's way is written
//!   once, when it sets off, and where it is along it is worked out from when
//!   that was. A truck's `distance` is added to at the end of each leg of a
//!   bot's, and a player's from `driven`, at each site and when they go.
//! - A `dock` at each pickup holds the load waiting there. `pick_up` and
//!   `deliver` load and unload a truck that stands slow in the yard, and pay
//!   by the game's `goods::pay`; a load taken restocks after `restock`.
//! - The `bank` is the shared bank, which `contribute` pays into.
//! - A truck's `vehicle` is what the others draw it as, the small truck or
//!   the semi: a player's client sets it with `set_vehicle`, and a truck no
//!   player has is a bot's, by its id.
//!
//! A player is admitted only when signed in (the engine's A125): one
//! SpacetimeAuth sign-in for every game of the engine and its hub, so a
//! player's Identity here is the one they have in the hub and every other
//! game. `client_connected` refuses a connection whose token is not
//! SpacetimeAuth's for the clanker client, or of an issuer and audience the
//! database's owner has trusted with `trust`, such as the engine's test issuer
//! on a local server. The owner, who published the database and whom `init`
//! records, is admitted with the CLI's own login, so `spacetime sql` and
//! `spacetime call` work. This is the rule of the engine's own modules.
//!
//! The rules are plain functions on `&ReducerContext` that take the time in
//! microseconds, so the tests run natively at any time they choose:
//! `cargo test` in this folder.

use std::cell::OnceCell;

use engine::prelude::*;
use friendshipping::Tuning;
use friendshipping::city::{City, SiteId, SiteKind};
use friendshipping::goods::{self, GoodsKind, Load};
use friendshipping::traffic;
use spacetimedb::{Identity, ReducerContext, ScheduleAt, SpacetimeType, Table, TimeDuration, Timestamp, log, reducer, table};

/// SpacetimeAuth's issuer, one for every project of it, as the engine's
/// `net::ISSUER`.
pub const ISSUER: &str = "https://auth.spacetimedb.com/oidc";

/// The clanker project's clients, the `aud` of a player's token, as the
/// engine's `net::CLIENT_ID`. SpacetimeAuth has one issuer for every project,
/// so the audience is what ties a token to the engine's players. A test checks
/// these against the engine's source.
pub const CLIENTS: &[&str] = &["client_0357RM5IWUVSW75AnmJSFB"];

/// The city and the tuning, worked out once for each instance of the module:
/// both are built into it, so every instance has the same.
pub struct Rules {
    pub city: City,
    pub tuning: Tuning,
}

thread_local! {
    static RULES: OnceCell<&'static Rules> = const { OnceCell::new() };
}

pub fn rules() -> &'static Rules {
    RULES.with(|cell| {
        *cell.get_or_init(|| {
            Box::leak(Box::new(Rules {
                city: City::load(),
                tuning: Tuning::default(),
            }))
        })
    })
}

/// The longest name a player may have, and the letters it may have: the
/// game's font draws capitals.
pub const NAME_MOST: usize = 12;

/// Microseconds in a second.
const MICROS: f32 = 1_000_000.0;

/// A site: a pickup, `DF n`, or a drop-off, `RF n`.
#[derive(SpacetimeType, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Site {
    pub dropoff: bool,
    pub number: u32,
}

impl Site {
    pub fn id(self) -> SiteId {
        if self.dropoff { SiteId::dropoff(self.number) } else { SiteId::pickup(self.number) }
    }

    pub fn of(id: SiteId) -> Site {
        Site {
            dropoff: id.kind == SiteKind::Dropoff,
            number: id.number,
        }
    }
}

/// A load of goods, as the game's `goods::Load`: type B when `b`, for the
/// drop-off `to` only.
#[derive(SpacetimeType, Clone, Copy, Debug, PartialEq)]
pub struct Cargo {
    pub id: u32,
    pub b: bool,
    /// The pickup it was made at, and the one drop-off of a type B load.
    pub from: u32,
    pub to: Option<u32>,
    pub rarity: f32,
}

impl Cargo {
    pub fn load(self) -> Load {
        Load {
            id: self.id,
            kind: if self.b { GoodsKind::B } else { GoodsKind::A },
            from: SiteId::pickup(self.from),
            to: self.to.map(SiteId::dropoff),
            rarity: self.rarity,
            made: 0,
        }
    }
}

/// What a truck is, as the game's `truck::Vehicle`: the small truck, or the
/// semi, which the others draw with its trailer while it has a load.
#[derive(SpacetimeType, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Vehicle {
    Truck,
    Semi,
}

impl Vehicle {
    pub fn game(self) -> friendshipping::truck::Vehicle {
        match self {
            Vehicle::Truck => friendshipping::truck::Vehicle::Truck,
            Vehicle::Semi => friendshipping::truck::Vehicle::Semi,
        }
    }

    pub fn of(vehicle: friendshipping::truck::Vehicle) -> Vehicle {
        match vehicle {
            friendshipping::truck::Vehicle::Truck => Vehicle::Truck,
            friendshipping::truck::Vehicle::Semi => Vehicle::Semi,
        }
    }
}

/// What the bot of truck `id` drives while no player has it: every other
/// truck is a semi.
pub fn bot_vehicle(id: u32) -> Vehicle {
    if id % 2 == 1 { Vehicle::Semi } else { Vehicle::Truck }
}

/// A player: who they are, their name, and their truck.
#[table(accessor = player, public)]
#[derive(Clone, Debug, PartialEq)]
pub struct Player {
    #[primary_key]
    pub identity: Identity,
    pub name: String,
    pub truck: u32,
    pub online: bool,
}

/// A truck: whose, who drives it now, its load and what it has earned.
#[table(accessor = truck, public)]
#[derive(Clone, Debug, PartialEq)]
pub struct Truck {
    #[primary_key]
    pub id: u32,
    /// The player whose truck it is, or none for a bot's.
    pub owner: Option<Identity>,
    pub name: String,
    /// Whether a bot drives it now.
    pub bot: bool,
    pub cargo: Option<Cargo>,
    pub money: u32,
    /// For the boards: all it has earned, its loads, its pixels driven and
    /// what it gave the bank.
    pub earned: u64,
    pub pickups: u32,
    pub deliveries: u32,
    pub distance: f64,
    pub contributed: u64,
    /// The last delivery's drop-off and pay.
    pub last_paid: Option<Site>,
    pub last_pay: u32,
    /// What it is drawn as. Last and with a default, so adding it to a
    /// database that had none was an automatic migration: its trucks were
    /// small trucks, and its bots took their own at their next site.
    #[default(Vehicle::Truck)]
    pub vehicle: Vehicle,
}

/// Where a truck is, and when it was there.
#[table(accessor = pose, public)]
#[derive(Clone, Debug, PartialEq)]
pub struct Pose {
    #[primary_key]
    pub truck: u32,
    pub x: f32,
    pub y: f32,
    pub heading: f32,
    pub vx: f32,
    pub vy: f32,
    pub at: Timestamp,
}

impl Pose {
    pub fn pos(&self) -> Vec2 {
        vec2(self.x, self.y)
    }

    pub fn speed(&self) -> f32 {
        vec2(self.vx, self.vy).length()
    }
}

/// A pickup's dock: the load waiting there, or when the next is ready.
#[table(accessor = dock, public)]
#[derive(Clone, Debug, PartialEq)]
pub struct Dock {
    #[primary_key]
    pub pickup: u32,
    pub load: Option<Cargo>,
    pub ready_at: Timestamp,
}

/// The shared bank, one row.
#[table(accessor = bank, public)]
#[derive(Clone, Debug, PartialEq)]
pub struct Bank {
    #[primary_key]
    pub id: u32,
    pub total: u64,
}

/// A point of a bot's way.
#[derive(SpacetimeType, Clone, Copy, Debug, PartialEq)]
pub struct Point {
    pub x: f32,
    pub y: f32,
}

/// A bot's way to its target, and when it set off along it. Private: the
/// clients see only its truck's pose. It is written when the bot sets off,
/// not as it drives: where it is now is [`bot_along`].
#[table(accessor = bot)]
#[derive(Clone, Debug, PartialEq)]
pub struct Bot {
    #[primary_key]
    pub truck: u32,
    pub target: Option<Site>,
    pub path: Vec<Point>,
    /// Pixels along `path` it was at `set_off`.
    pub along: f32,
    /// No longer used: a bot's wait at a pickup is the time since it got
    /// there. Kept so that the table migrates by itself.
    pub waited: f32,
    /// When it was `along` its way. A row from before has the epoch, and
    /// takes the time of the last tick at its first.
    #[default(Timestamp::UNIX_EPOCH)]
    pub set_off: Timestamp,
}

/// Pixels a player's truck has driven that its `truck` row has not taken
/// yet: a pose sent ten times a second writes this small row, and the truck's
/// `distance` takes it at each site and when the player goes. Private.
#[table(accessor = driven)]
#[derive(Clone, Debug, PartialEq)]
pub struct Driven {
    #[primary_key]
    pub truck: u32,
    pub pixels: f64,
}

/// What the server counts, one row: the loads made, the draws of its random
/// numbers, and its last tick.
#[table(accessor = counter)]
#[derive(Clone, Debug, PartialEq)]
pub struct Counter {
    #[primary_key]
    pub id: u32,
    pub loads: u32,
    pub seed: u64,
    pub draws: u64,
    pub last_tick: Timestamp,
}

/// The timer of the tick.
#[table(accessor = tick_timer, scheduled(tick))]
pub struct TickTimer {
    #[primary_key]
    #[auto_inc]
    pub scheduled_id: u64,
    pub scheduled_at: ScheduleAt,
}

/// The database's owner: whoever published it first, as `init` saw them.
#[table(accessor = owner)]
#[derive(Clone, Debug, PartialEq)]
pub struct Owner {
    #[primary_key]
    pub id: u8,
    pub identity: Identity,
}

/// An issuer and audience the owner trusts beside SpacetimeAuth's, such as
/// the engine's test issuer on a local server. Private.
#[table(accessor = trusted)]
#[derive(Clone, Debug, PartialEq)]
pub struct Trusted {
    #[primary_key]
    #[auto_inc]
    pub id: u64,
    pub issuer: String,
    pub audience: String,
}

#[reducer(init)]
pub fn init(ctx: &ReducerContext) {
    record_owner(ctx);
    let now = ctx.timestamp.to_micros_since_unix_epoch();
    start(ctx, now);
    // Nobody is online yet: the first `join` starts the tick.
}

/// Seats the caller in their truck, under `name`: the one they had, or one
/// no player has yet.
#[reducer]
pub fn join(ctx: &ReducerContext, name: String) -> Result<(), String> {
    join_as(ctx, ctx.sender(), &name).map(|_| ())
}

/// Admits a signed-in player, or refuses with why, which the module's log
/// keeps: the client is told nothing over its WebSocket.
#[reducer(client_connected)]
pub fn client_connected(ctx: &ReducerContext) -> Result<(), String> {
    let admitted = admit(ctx);
    if let Err(why) = &admitted {
        log::info!("refused {}: {why}", ctx.sender());
    }
    admitted
}

#[reducer(client_disconnected)]
pub fn client_disconnected(ctx: &ReducerContext) {
    leave(ctx, ctx.sender());
}

/// Trusts tokens of `issuer` for `audience` too, as the engine's test issuer
/// on a local server. Only the owner may.
#[reducer]
pub fn trust(ctx: &ReducerContext, issuer: String, audience: String) -> Result<(), String> {
    trust_issuer(ctx, issuer, audience)
}

/// The caller's truck is at this pose now.
#[reducer]
pub fn drive(ctx: &ReducerContext, x: f32, y: f32, heading: f32, vx: f32, vy: f32) -> Result<(), String> {
    let now = ctx.timestamp.to_micros_since_unix_epoch();
    drive_at(ctx, ctx.sender(), now, vec2(x, y), heading, vec2(vx, vy))
}

/// The caller's truck is a `vehicle` now, as the others draw it.
#[reducer]
pub fn set_vehicle(ctx: &ReducerContext, vehicle: Vehicle) -> Result<(), String> {
    set_vehicle_of(ctx, ctx.sender(), vehicle)
}

/// Loads the caller's truck at the pickup `DF number`.
#[reducer]
pub fn pick_up(ctx: &ReducerContext, number: u32) -> Result<(), String> {
    let now = ctx.timestamp.to_micros_since_unix_epoch();
    let truck = truck_of(ctx, ctx.sender())?;
    pick_up_at(ctx, truck, SiteId::pickup(number), now, false)
}

/// Unloads the caller's truck at the drop-off `RF number`, for pay.
#[reducer]
pub fn deliver(ctx: &ReducerContext, number: u32) -> Result<(), String> {
    let truck = truck_of(ctx, ctx.sender())?;
    deliver_at(ctx, truck, SiteId::dropoff(number), false).map(|_| ())
}

/// Pays `amount` of the caller's money into the shared bank.
#[reducer]
pub fn contribute(ctx: &ReducerContext, amount: u32) -> Result<(), String> {
    let mut truck = truck_of(ctx, ctx.sender())?;
    if amount == 0 || amount > truck.money {
        return Err(format!("cannot give ${amount} of ${}", truck.money));
    }
    truck.money -= amount;
    truck.contributed += u64::from(amount);
    ctx.db.truck().id().update(truck);
    let mut bank = ctx.db.bank().id().find(0).ok_or("there is no bank")?;
    bank.total += u64::from(amount);
    ctx.db.bank().id().update(bank);
    Ok(())
}

/// The tick: restocks the docks and moves the bots, or stops while nobody is
/// online.
#[reducer]
pub fn tick(ctx: &ReducerContext, _timer: TickTimer) -> Result<(), String> {
    if ctx.sender() != ctx.database_identity() {
        return Err("only the server ticks".to_string());
    }
    let now = ctx.timestamp.to_micros_since_unix_epoch();
    tick_at(ctx, now);
    Ok(())
}

// The rules, on any time.

/// The world at its start: the docks, each with a load, the bank, and the
/// trucks, each a bot's, parked in the yards in turn.
pub fn start(ctx: &ReducerContext, now: i64) {
    let Rules { city, tuning } = rules();
    ctx.db.counter().insert(Counter {
        id: 0,
        loads: 0,
        seed: now as u64,
        draws: 0,
        last_tick: Timestamp::from_micros_since_unix_epoch(now),
    });
    ctx.db.bank().insert(Bank { id: 0, total: 0 });
    for site in goods::pickups(city) {
        let load = make_load(ctx, site);
        ctx.db.dock().insert(Dock {
            pickup: site.number,
            load: Some(load),
            ready_at: Timestamp::from_micros_since_unix_epoch(now),
        });
    }
    for id in 0..tuning.online.trucks {
        let site = &city.sites[id as usize % city.sites.len()];
        let at = site.yard.center() + vec2(0.0, ((id / city.sites.len() as u32) as f32) * 24.0 - 12.0);
        ctx.db.truck().insert(Truck {
            id,
            owner: None,
            name: format!("TRUCK {}", id + 1),
            bot: true,
            cargo: None,
            money: 0,
            earned: 0,
            pickups: 0,
            deliveries: 0,
            distance: 0.0,
            contributed: 0,
            last_paid: None,
            last_pay: 0,
            vehicle: bot_vehicle(id),
        });
        set_pose(ctx, id, at, 0.0, Vec2::ZERO, now);
        ctx.db.bot().insert(Bot {
            truck: id,
            target: None,
            path: Vec::new(),
            along: 0.0,
            waited: 0.0,
            set_off: Timestamp::from_micros_since_unix_epoch(now),
        });
    }
}

/// Whether any player is online.
pub fn anyone_online(ctx: &ReducerContext) -> bool {
    ctx.db.player().iter().any(|player| player.online)
}

/// Whether the tick is going.
pub fn ticking(ctx: &ReducerContext) -> bool {
    ctx.db.tick_timer().count() > 0
}

/// Starts the tick, every `[online] tick` seconds, unless it is going.
pub fn start_ticking(ctx: &ReducerContext) {
    if ticking(ctx) {
        return;
    }
    let every = TimeDuration::from_micros((rules().tuning.online.tick * MICROS) as i64);
    ctx.db.tick_timer().insert(TickTimer {
        scheduled_id: 0,
        scheduled_at: every.into(),
    });
}

/// [`tick`] at `now`: a step of the world while a player is online, and
/// else the tick stops, until a player joins. The world as it was, with the
/// counter's last tick, is where the next step goes on from.
pub fn tick_at(ctx: &ReducerContext, now: i64) {
    if anyone_online(ctx) {
        step(ctx, now);
        return;
    }
    let timers: Vec<u64> = ctx.db.tick_timer().iter().map(|timer| timer.scheduled_id).collect();
    for id in timers {
        ctx.db.tick_timer().scheduled_id().delete(id);
    }
    log::info!("nobody is online: the tick stops");
}

/// [`init`]: the sender is the owner.
pub fn record_owner(ctx: &ReducerContext) {
    if ctx.db.owner().id().find(0).is_none() {
        ctx.db.owner().insert(Owner {
            id: 0,
            identity: ctx.sender(),
        });
    }
}

/// [`client_connected`]'s rule: the owner, or a token of a trusted issuer
/// whose audience names a trusted client.
pub fn admit(ctx: &ReducerContext) -> Result<(), String> {
    let owner = ctx.db.owner().id().find(0);
    if owner.as_ref().is_some_and(|owner| owner.identity == ctx.sender()) {
        return Ok(());
    }
    let Some(jwt) = ctx.sender_auth().jwt() else {
        return Err("no token: a player signs in first".to_string());
    };
    let (issuer, audience) = (jwt.issuer(), jwt.audience());
    let trusted: Vec<(String, String)> = (CLIENTS.iter())
        .map(|client| (ISSUER.to_string(), client.to_string()))
        .chain(ctx.db.trusted().iter().map(|row| (row.issuer, row.audience)))
        .collect();
    let mut known_issuer = false;
    for (by, client) in trusted {
        if by == issuer {
            known_issuer = true;
            if audience.contains(&client) {
                return Ok(());
            }
        }
    }
    if known_issuer {
        Err(format!("a token of {issuer} for {audience:?}, which is not the engine's client"))
    } else {
        Err(format!("a token of {issuer}, which this database does not trust"))
    }
}

/// [`trust`].
pub fn trust_issuer(ctx: &ReducerContext, issuer: String, audience: String) -> Result<(), String> {
    let owner = ctx.db.owner().id().find(0);
    if owner.is_none_or(|owner| owner.identity != ctx.sender()) {
        return Err("only the database's owner trusts an issuer".to_string());
    }
    if issuer.is_empty() || audience.is_empty() {
        return Err("an issuer and an audience are both named".to_string());
    }
    let had = (ctx.db.trusted().iter()).any(|row| row.issuer == issuer && row.audience == audience);
    if !had {
        log::info!("trusts {issuer} for {audience}");
        ctx.db.trusted().insert(Trusted { id: 0, issuer, audience });
    }
    Ok(())
}

/// A name as the game draws it: the name the player chose in the hub, which
/// may be up to 24 characters of any letters, made capitals, with what the
/// game's font cannot draw left out, cut to [`NAME_MOST`]. A friend code,
/// `K7QM-3XPA`, stays as it is. Err when nothing is left.
pub fn clean_name(given: &str) -> Result<String, String> {
    let kept: String = (given.chars())
        .map(|c| c.to_ascii_uppercase())
        .filter(|c| c.is_ascii_alphanumeric() || *c == ' ' || *c == '-')
        .collect();
    let words: Vec<&str> = kept.split_whitespace().collect();
    let cut: String = words.join(" ").chars().take(NAME_MOST).collect();
    let name = cut.trim_end().to_string();
    if name.chars().any(|c| c.is_ascii_alphanumeric()) {
        Ok(name)
    } else {
        Err(format!("a name has letters or digits, and `{given}` has none the game draws"))
    }
}

/// Seats `who` in their truck under `name`, the one they had or the first no
/// player has, and gives its id.
pub fn join_as(ctx: &ReducerContext, who: Identity, name: &str) -> Result<u32, String> {
    let name = clean_name(name)?;
    let id = match ctx.db.player().identity().find(who) {
        Some(mut player) => {
            player.online = true;
            player.name = name.clone();
            let id = player.truck;
            ctx.db.player().identity().update(player);
            id
        }
        None => {
            let free = (ctx.db.truck().iter())
                .filter(|truck| truck.owner.is_none())
                .map(|truck| truck.id)
                .min()
                .ok_or_else(|| format!("the server is full: all {} trucks have players", ctx.db.truck().count()))?;
            ctx.db.player().insert(Player {
                identity: who,
                name: name.clone(),
                truck: free,
                online: true,
            });
            let mut truck = ctx.db.truck().id().find(free).ok_or("the truck went")?;
            truck.owner = Some(who);
            truck.money = rules().tuning.online.start_money;
            ctx.db.truck().id().update(truck);
            free
        }
    };
    let mut truck = ctx.db.truck().id().find(id).ok_or("the truck went")?;
    truck.name = name;
    if truck.bot {
        // The player takes the wheel where the bot's last pose left it: the
        // bot's leg so far is driven, and its way is done with.
        if let Some(mut bot) = ctx.db.bot().truck().find(id) {
            if let Some(pose) = ctx.db.pose().truck().find(id) {
                truck.distance += f64::from(leg_driven(&bot, pose.at.to_micros_since_unix_epoch()));
            }
            bot.target = None;
            bot.path.clear();
            bot.along = 0.0;
            ctx.db.bot().truck().update(bot);
        }
    }
    truck.bot = false;
    ctx.db.truck().id().update(truck);
    start_ticking(ctx);
    Ok(id)
}

/// [`set_vehicle`]: `who`'s truck is a `vehicle` now. Its bot, while they
/// are away, drives it as it is.
pub fn set_vehicle_of(ctx: &ReducerContext, who: Identity, vehicle: Vehicle) -> Result<(), String> {
    let mut truck = truck_of(ctx, who)?;
    if truck.vehicle != vehicle {
        truck.vehicle = vehicle;
        ctx.db.truck().id().update(truck);
    }
    Ok(())
}

/// `who` has gone: a bot drives their truck from where it is.
pub fn leave(ctx: &ReducerContext, who: Identity) {
    let Some(mut player) = ctx.db.player().identity().find(who) else { return };
    player.online = false;
    let id = player.truck;
    ctx.db.player().identity().update(player);
    if let Some(mut truck) = ctx.db.truck().id().find(id) {
        truck.bot = true;
        truck.distance += take_driven(ctx, id);
        ctx.db.truck().id().update(truck);
    }
    if let Some(mut bot) = ctx.db.bot().truck().find(id)
        && !bot.path.is_empty()
    {
        bot.target = None;
        bot.path.clear();
        bot.along = 0.0;
        ctx.db.bot().truck().update(bot);
    }
}

/// The pixels truck `id` has driven that its row has not taken, which are
/// taken now.
pub fn take_driven(ctx: &ReducerContext, id: u32) -> f64 {
    match ctx.db.driven().truck().find(id) {
        Some(driven) => {
            ctx.db.driven().truck().delete(id);
            driven.pixels
        }
        None => 0.0,
    }
}

/// The truck `who` drives now.
pub fn truck_of(ctx: &ReducerContext, who: Identity) -> Result<Truck, String> {
    let player = ctx.db.player().identity().find(who).ok_or("join first")?;
    let truck = ctx.db.truck().id().find(player.truck).ok_or("your truck is gone")?;
    if truck.bot {
        return Err("a bot drives your truck: join again".to_string());
    }
    Ok(truck)
}

/// `who`'s truck is at `pos` at `now`, if it could have got there from its
/// last pose; else the pose stays as it was.
pub fn drive_at(ctx: &ReducerContext, who: Identity, now: i64, pos: Vec2, heading: f32, velocity: Vec2) -> Result<(), String> {
    let Rules { city, tuning } = rules();
    let truck = truck_of(ctx, who)?;
    let finite = [pos.x, pos.y, heading, velocity.x, velocity.y].iter().all(|n| n.is_finite());
    if !finite || !city.world.contains(pos) {
        return Err(format!("a pose outside the city: {pos:?}"));
    }
    if velocity.length() > tuning.top_speed() * 1.01 {
        return Err(format!("a truck at {} pixels a second", velocity.length()));
    }
    let last = ctx.db.pose().truck().find(truck.id).ok_or("the truck has no pose")?;
    let seconds = ((now - last.at.to_micros_since_unix_epoch()) as f32 / MICROS).max(0.0);
    let moved = (pos - last.pos()).length();
    let most = tuning.top_speed() * seconds * tuning.online.slack + tuning.online.jump;
    if moved > most {
        return Err(format!("the truck moved {moved:.0} pixels in {seconds:.2} s, past {most:.0}"));
    }
    // Into the small `driven` row, not the truck's, which is written far less.
    let driven = Driven {
        truck: truck.id,
        pixels: f64::from(moved),
    };
    match ctx.db.driven().truck().find(truck.id) {
        _ if moved == 0.0 => {}
        Some(mut had) => {
            had.pixels += driven.pixels;
            ctx.db.driven().truck().update(had);
        }
        None => {
            ctx.db.driven().insert(driven);
        }
    }
    set_pose(ctx, truck.id, pos, heading, velocity, now);
    Ok(())
}

fn set_pose(ctx: &ReducerContext, truck: u32, pos: Vec2, heading: f32, velocity: Vec2, now: i64) {
    let pose = Pose {
        truck,
        x: pos.x,
        y: pos.y,
        heading,
        vx: velocity.x,
        vy: velocity.y,
        at: Timestamp::from_micros_since_unix_epoch(now),
    };
    match ctx.db.pose().truck().find(truck) {
        Some(_) => {
            ctx.db.pose().truck().update(pose);
        }
        None => {
            ctx.db.pose().insert(pose);
        }
    }
}

/// Whether `truck`'s pose is in the yard of `site` and slow enough to load.
fn stands_in(ctx: &ReducerContext, truck: u32, site: SiteId) -> Result<(), String> {
    let Rules { city, tuning } = rules();
    let yard = city.site(site).ok_or_else(|| format!("the city has no {}", site.label()))?.yard;
    let pose = ctx.db.pose().truck().find(truck).ok_or("the truck has no pose")?;
    let slack = tuning.online.yard_slack;
    let near = Rect::new(yard.x - slack, yard.y - slack, yard.w + slack * 2.0, yard.h + slack * 2.0);
    if !near.contains(pose.pos()) {
        return Err(format!("the truck is not in the yard of {}", site.label()));
    }
    if pose.speed() >= tuning.loads.load_speed * 1.5 {
        return Err(format!("the truck goes too fast to load, {:.0} pixels a second", pose.speed()));
    }
    Ok(())
}

/// Loads `truck` with the load at `site`, a pickup, and restocks it later.
pub fn pick_up_at(ctx: &ReducerContext, mut truck: Truck, site: SiteId, now: i64, bot: bool) -> Result<(), String> {
    if site.kind != SiteKind::Pickup {
        return Err(format!("{} is no pickup", site.label()));
    }
    if truck.cargo.is_some() {
        return Err("the truck is full".to_string());
    }
    if !bot {
        stands_in(ctx, truck.id, site)?;
    }
    let mut dock = ctx.db.dock().pickup().find(site.number).ok_or("no dock there")?;
    let load = dock.load.take().ok_or_else(|| format!("{} has no load now", site.label()))?;
    let restock = rules().tuning.loads.restock;
    dock.ready_at = Timestamp::from_micros_since_unix_epoch(now + (restock * MICROS) as i64);
    ctx.db.dock().pickup().update(dock);
    truck.cargo = Some(load);
    truck.pickups += 1;
    truck.distance += take_driven(ctx, truck.id);
    ctx.db.truck().id().update(truck);
    Ok(())
}

/// Unloads `truck` at `site`, a drop-off that takes its load, and pays it:
/// the game's pay, times `bot_pay` for a bot. Gives the pay.
pub fn deliver_at(ctx: &ReducerContext, mut truck: Truck, site: SiteId, bot: bool) -> Result<u32, String> {
    let Rules { city, tuning } = rules();
    let cargo = truck.cargo.ok_or("the truck is empty")?;
    if !bot {
        stands_in(ctx, truck.id, site)?;
    }
    let load = cargo.load();
    let pay = goods::pay(city, &load, site, &tuning.loads).ok_or_else(|| format!("{} does not take {}", site.label(), load.label()))?;
    let pay = if bot { (pay as f32 * tuning.online.bot_pay).round() as u32 } else { pay };
    truck.cargo = None;
    truck.money = truck.money.saturating_add(pay);
    truck.earned += u64::from(pay);
    truck.deliveries += 1;
    truck.last_paid = Some(Site::of(site));
    truck.last_pay = pay;
    truck.distance += take_driven(ctx, truck.id);
    ctx.db.truck().id().update(truck);
    Ok(pay)
}

/// A random-number source that the server keeps going: each call draws from
/// the next seed.
fn rng(ctx: &ReducerContext) -> Rng {
    let mut counter = ctx.db.counter().id().find(0).expect("the counter is made at init");
    counter.draws += 1;
    let seed = counter.seed.wrapping_add(counter.draws.wrapping_mul(0x9e37_79b9_7f4a_7c15));
    ctx.db.counter().id().update(counter);
    Rng::new(seed)
}

/// A new load at the pickup `site`, its type, drop-off and rarity rolled as
/// the game rolls them.
pub fn make_load(ctx: &ReducerContext, site: SiteId) -> Cargo {
    let Rules { city, tuning } = rules();
    let mut rng = rng(ctx);
    let dropoffs = goods::dropoffs(city);
    let b = !dropoffs.is_empty() && rng.chance(tuning.loads.b_chance);
    let to = b.then(|| dropoffs[rng.index(dropoffs.len())].number);
    let rarity = rng.f32() * tuning.loads.rarity.max(0.0);
    let mut counter = ctx.db.counter().id().find(0).expect("the counter is made at init");
    let id = counter.loads;
    counter.loads += 1;
    ctx.db.counter().id().update(counter);
    Cargo {
        id,
        b,
        from: site.number,
        to,
        rarity,
    }
}

/// The most of a gap between ticks the bots drive on through, in
/// microseconds: past it, as when the tick stopped while nobody was online,
/// the time lost is as if it had not passed.
const MOST_GAP: i64 = 500_000;

/// A tick at `now`: the docks whose time has come get a load, and each bot
/// drives on.
pub fn step(ctx: &ReducerContext, now: i64) {
    let mut counter = ctx.db.counter().id().find(0).expect("the counter is made at init");
    let last = counter.last_tick.to_micros_since_unix_epoch();
    counter.last_tick = Timestamp::from_micros_since_unix_epoch(now);
    ctx.db.counter().id().update(counter);
    let lost = (now - last - MOST_GAP).max(0);
    let bots: Vec<Bot> = ctx.db.bot().iter().collect();
    for mut bot in bots {
        if bot.set_off == Timestamp::UNIX_EPOCH {
            // A row from before `set_off`: it was `along` at the last tick.
            bot.set_off = Timestamp::from_micros_since_unix_epoch(last);
            ctx.db.bot().truck().update(bot);
        } else if lost > 0 && !bot.path.is_empty() {
            bot.set_off = Timestamp::from_micros_since_unix_epoch(bot.set_off.to_micros_since_unix_epoch() + lost);
            ctx.db.bot().truck().update(bot);
        }
    }
    let docks: Vec<Dock> = ctx.db.dock().iter().collect();
    for mut dock in docks {
        if dock.load.is_none() && dock.ready_at.to_micros_since_unix_epoch() <= now {
            dock.load = Some(make_load(ctx, SiteId::pickup(dock.pickup)));
            ctx.db.dock().pickup().update(dock);
        }
    }
    let bots: Vec<u32> = ctx.db.truck().iter().filter(|truck| truck.bot).map(|truck| truck.id).collect();
    for id in bots {
        drive_bot(ctx, id, now);
    }
}

/// A bot's way as points.
fn bot_path(bot: &Bot) -> Vec<Vec2> {
    bot.path.iter().map(|point| vec2(point.x, point.y)).collect()
}

/// The pixels a bot is along its way at `at`, in microseconds, as it drives
/// on at `bot_speed` from `set_off`: past the way's end once it is there.
pub fn bot_along(bot: &Bot, at: i64) -> f32 {
    let seconds = (at - bot.set_off.to_micros_since_unix_epoch()) as f32 / MICROS;
    bot.along + rules().tuning.online.bot_speed * seconds
}

/// When a bot gets to the end of its way, in microseconds.
fn bot_arrives(bot: &Bot, length: f32) -> i64 {
    let speed = rules().tuning.online.bot_speed.max(f32::EPSILON);
    bot.set_off.to_micros_since_unix_epoch() + ((length - bot.along).max(0.0) / speed * MICROS) as i64
}

/// The pixels a bot has driven of its way by `at`, since it set off.
pub fn leg_driven(bot: &Bot, at: i64) -> f32 {
    let path = bot_path(bot);
    if path.len() < 2 {
        return 0.0;
    }
    let length = traffic::length(&path);
    bot_along(bot, at).clamp(bot.along, length.max(bot.along)) - bot.along
}

/// A bot's drive to `now`: along its way, which writes only its pose, and
/// at its end, the load or the delivery, and the way to the next site.
pub fn drive_bot(ctx: &ReducerContext, id: u32, now: i64) {
    let Rules { city, tuning } = rules();
    let (Some(mut bot), Some(pose)) = (ctx.db.bot().truck().find(id), ctx.db.pose().truck().find(id)) else {
        return;
    };
    let path = bot_path(&bot);
    let length = traffic::length(&path);
    let arrives = bot_arrives(&bot, length);
    // On its way until a pose at or past its end is written.
    if path.len() >= 2 && pose.at.to_micros_since_unix_epoch() < arrives {
        let along = bot_along(&bot, now).min(length);
        let pos = traffic::point_along(&path, along);
        let ahead = traffic::point_along(&path, along + 8.0);
        let way = ahead - pos;
        let heading = if way.length() > 0.01 { way.angle() } else { pose.heading };
        let velocity = if along < length { Vec2::from_angle(heading) * tuning.online.bot_speed } else { Vec2::ZERO };
        set_pose(ctx, id, pos, heading, velocity, now);
        return;
    }
    // At the end of its way, or with none: do the job of the site it is at,
    // and set off for the next.
    let Some(truck) = ctx.db.truck().id().find(id) else { return };
    if let Some(target) = bot.target.map(Site::id) {
        let done = match (target.kind, truck.cargo) {
            (SiteKind::Pickup, None) => pick_up_at(ctx, truck.clone(), target, now, true).is_ok(),
            (SiteKind::Dropoff, Some(_)) => deliver_at(ctx, truck.clone(), target, true).is_ok(),
            _ => true,
        };
        if !done && target.kind == SiteKind::Pickup {
            // No load yet: wait for it, a while, from when it got there.
            let waited = (now - arrives) as f32 / MICROS;
            if waited < tuning.loads.restock * 0.5 {
                return;
            }
        }
    }
    let mut truck = ctx.db.truck().id().find(id).unwrap_or(truck);
    let mut changed = false;
    let driven = leg_driven(&bot, arrives);
    if driven > 0.0 {
        truck.distance += f64::from(driven);
        changed = true;
    }
    if truck.owner.is_none() && truck.vehicle != bot_vehicle(id) {
        // A truck of a world made before vehicles takes its bot's.
        truck.vehicle = bot_vehicle(id);
        changed = true;
    }
    if changed {
        ctx.db.truck().id().update(truck.clone());
    }
    let next = next_site(ctx, &truck, pose.pos(), pose.heading);
    bot.target = Some(Site::of(next));
    bot.waited = 0.0;
    bot.along = 0.0;
    bot.set_off = Timestamp::from_micros_since_unix_epoch(now);
    let facing = Vec2::from_angle(pose.heading);
    match city.route(pose.pos(), facing, next) {
        Some(route) => {
            let line = traffic::route_line(city, &route.cells);
            let mut way = vec![pose.pos()];
            way.extend(traffic::rounded(&line, tuning.online.bot_bend));
            bot.path = way.iter().map(|point| Point { x: point.x, y: point.y }).collect();
        }
        None => {
            // Lost off the road: it is towed to the site.
            let yard = city.site(next).map_or(city.start, |site| site.yard.center());
            set_pose(ctx, id, yard, pose.heading, Vec2::ZERO, now);
            bot.path.clear();
        }
    }
    ctx.db.bot().truck().update(bot);
}

/// Where a bot goes next: with a load, its drop-off, or the nearest that
/// takes it; empty, one of the four nearest pickups with a load waiting, at
/// random, or of the four nearest of all when none has one.
pub fn next_site(ctx: &ReducerContext, truck: &Truck, from: Vec2, heading: f32) -> SiteId {
    let Rules { city, .. } = rules();
    let facing = Vec2::from_angle(heading);
    let by_way = |sites: Vec<SiteId>| -> Vec<SiteId> {
        let mut lengths: Vec<(usize, SiteId)> = (sites.into_iter())
            .filter_map(|site| city.route(from, facing, site).map(|route| (route.cells.len(), site)))
            .collect();
        lengths.sort_by_key(|&(cells, site)| (cells, site.number));
        lengths.into_iter().map(|(_, site)| site).collect()
    };
    if let Some(cargo) = truck.cargo {
        let load = cargo.load();
        if let Some(to) = load.to {
            return to;
        }
        if let Some(&nearest) = by_way(goods::dropoffs(city)).first() {
            return nearest;
        }
    }
    let waiting: Vec<SiteId> = (ctx.db.dock().iter())
        .filter(|dock| dock.load.is_some())
        .map(|dock| SiteId::pickup(dock.pickup))
        .collect();
    let mut near = by_way(waiting);
    if near.is_empty() {
        near = by_way(goods::pickups(city));
    }
    near.truncate(4);
    if near.is_empty() {
        return SiteId::pickup(1);
    }
    near[rng(ctx).index(near.len())]
}

#[cfg(test)]
mod tests;
