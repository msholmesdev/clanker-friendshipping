//! The client of online play: a connection to the SpacetimeDB module of
//! `server/`, and what it puts into a `World` and takes out of it. It is the
//! only place that names the SDK: the game sees only the plain data of
//! `friendshipping::online`.
//!
//! A [`Client`] connects, subscribes to every public table, joins under a
//! name, and is given its truck. From then on, a call of [`Client::sync`]
//! each display frame reads the server's rows into the world, and
//! [`Client::send`] sends the truck's pose every `send_every` seconds and
//! the world's asks to load and unload, and the vehicle the player drives
//! whenever the server's row of their truck says another, as on joining and
//! after key 5 changes it (`Event::VehicleChanged`). Nothing waits:
//! `frame_tick` reads what the server sent since the last call.
//!
//! The client is not part of the game's deterministic state, so it reads the
//! clock; the game's lints that forbid that are lifted in this crate alone.

#![allow(clippy::disallowed_types, clippy::disallowed_methods)]

#[allow(clippy::all, clippy::pedantic, unused)]
#[rustfmt::skip]
pub mod bindings;

use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant, SystemTime};

use engine::prelude::*;
use friendshipping::city::SiteId;
use friendshipping::goods::{GoodsKind, Load};
use friendshipping::online::{Ask, Pose, Shared, cab_of};
use friendshipping::truck::Vehicle;
use friendshipping::{Event, World};
use spacetimedb_sdk::{DbContext, Identity, Table};

use bindings::{
    BankTableAccess, DbConnection, DockTableAccess, PlayerTableAccess, PoseTableAccess, TruckTableAccess, deliver, drive, join,
    pick_up, set_vehicle,
};

/// The server and database `cargo online` plays on unless told otherwise:
/// a SpacetimeDB on this machine, as `spacetime start` runs it.
pub const LOCAL: &str = "http://127.0.0.1:3000";
pub const DATABASE: &str = "friendshipping";

/// The hosted world, always on, that `cargo online --maincloud` plays on.
pub const MAINCLOUD: &str = "https://maincloud.spacetimedb.com";
pub const HOSTED_DATABASE: &str = "clanker-friendshipping";

/// How long connecting and joining wait for the server.
const PATIENCE: Duration = Duration::from_secs(10);

/// How long a refusal stays over the screen.
const NOTICE_FOR: Duration = Duration::from_secs(3);

/// What the connection's callbacks hand to the client.
#[derive(Default)]
struct Inbox {
    identity: Option<Identity>,
    applied: bool,
    joined: Option<Result<(), String>>,
    refusals: Vec<String>,
    lost: Option<String>,
}

fn lock(inbox: &Arc<Mutex<Inbox>>) -> MutexGuard<'_, Inbox> {
    inbox.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// A client in its truck on the server.
pub struct Client {
    conn: DbConnection,
    inbox: Arc<Mutex<Inbox>>,
    pub identity: Identity,
    /// Its truck's id, and its name.
    pub me: u32,
    pub name: String,
    /// The time of the last pose read of each other truck, so each pose is
    /// handed to the world once.
    seen: Vec<(u32, i64)>,
    last_sent: Option<(Instant, Pose)>,
    /// The vehicle last sent and when, so it is not sent again each frame
    /// while the server's answer is on its way.
    vehicle_sent: Option<(Instant, Vehicle)>,
    notice: Option<(String, Instant)>,
    send_every: Duration,
}

impl Client {
    /// Connects to `database` on the server at `uri`, signed in with `token`,
    /// the player's ID token, joins under `name`, and waits for its truck.
    /// The token is who the player is: the same sign-in is the same truck,
    /// on any machine.
    pub fn connect(uri: &str, database: &str, token: &str, name: &str) -> Result<Client, String> {
        let inbox = Arc::new(Mutex::new(Inbox::default()));
        let (on_connect, on_error, on_lost) = (inbox.clone(), inbox.clone(), inbox.clone());
        let conn = DbConnection::builder()
            .with_uri(uri)
            .with_database_name(database)
            .with_token(Some(token))
            .on_connect(move |_, identity, _| lock(&on_connect).identity = Some(identity))
            .on_connect_error(move |_, error| lock(&on_error).lost = Some(format!("cannot connect: {error}")))
            .on_disconnect(move |_, error| {
                let why = error.map_or("the server closed the connection".to_string(), |error| error.to_string());
                lock(&on_lost).lost = Some(why);
            })
            .build()
            .map_err(|error| format!("cannot connect to {uri}: {error}"))?;
        // A module that refuses a token closes the connection before it says
        // who the client is, and the client is told nothing more (A125).
        let identity = wait(&conn, &inbox, "connecting", |inbox| inbox.identity).map_err(|why| {
            format!(
                "{database} on {uri} did not admit this sign-in ({why}).                  It admits a player signed in with the engine's account, or the test issuer once its owner trusts it;                  `spacetime logs {database}` says why"
            )
        })?;
        let applied = inbox.clone();
        conn.subscription_builder()
            .on_applied(move |_| lock(&applied).applied = true)
            .subscribe([
                "SELECT * FROM player",
                "SELECT * FROM truck",
                "SELECT * FROM pose",
                "SELECT * FROM dock",
                "SELECT * FROM bank",
            ]);
        wait(&conn, &inbox, "the world", |inbox| inbox.applied.then_some(()))?;
        let answered = inbox.clone();
        conn.reducers
            .join_then(name.to_string(), move |_, result| {
                lock(&answered).joined = Some(result.unwrap_or_else(|error| Err(format!("{error:?}"))));
            })
            .map_err(|error| format!("cannot join: {error}"))?;
        wait(&conn, &inbox, "joining", |inbox| inbox.joined.clone())??;
        let player = wait(&conn, &inbox, "a truck", |_| conn.db.player().identity().find(&identity))?;
        let send_every = Duration::from_secs_f32(friendshipping::Tuning::default().online.send_every);
        Ok(Client {
            conn,
            inbox,
            identity,
            me: player.truck,
            name: player.name,
            seen: Vec::new(),
            last_sent: None,
            vehicle_sent: None,
            notice: None,
            send_every,
        })
    }

    /// The pose the server holds of this client's truck.
    pub fn my_pose(&self) -> Option<Pose> {
        self.conn.db.pose().truck().find(&self.me).map(|row| pose(&row))
    }

    /// The vehicle the server holds of this client's truck.
    pub fn my_vehicle(&self) -> Option<Vehicle> {
        self.conn.db.truck().id().find(&self.me).map(|truck| vehicle(&truck.vehicle))
    }

    /// Why the connection is gone, if it is.
    pub fn lost(&self) -> Option<String> {
        lock(&self.inbox).lost.clone()
    }

    /// Makes `world` the client of this truck, where the server has it.
    pub fn put_online(&self, world: &mut World) {
        let at = self.my_pose().unwrap_or(Pose {
            pos: world.city.start,
            heading: 0.0,
            velocity: Vec2::ZERO,
        });
        world.go_online(self.me, &self.name, at);
    }

    /// Reads what the server sent since the last call into `world`: the
    /// other trucks and their new poses, the docks, this truck's load and
    /// money, the bank, and a notice. Gives the events of what changed.
    pub fn sync(&mut self, world: &mut World) -> Vec<Event> {
        if let Err(error) = self.conn.frame_tick() {
            lock(&self.inbox).lost.get_or_insert(format!("the connection failed: {error}"));
        }
        let db = &self.conn.db;
        let trucks: Vec<bindings::Truck> = db.truck().iter().collect();
        if let Some(online) = &world.online {
            let gone: Vec<u32> = (online.others.iter())
                .map(|remote| remote.id)
                .filter(|id| !trucks.iter().any(|truck| truck.id == *id))
                .collect();
            for id in gone {
                world.drop_remote(id);
            }
        }
        for truck in trucks.iter().filter(|truck| truck.id != self.me) {
            let cargo = truck.cargo.as_ref().map(load);
            world.set_remote(truck.id, &truck.name, cab_of(truck.id), vehicle(&truck.vehicle), truck.bot, cargo);
            let Some(row) = db.pose().truck().find(&truck.id) else { continue };
            let at = row.at.to_micros_since_unix_epoch();
            match self.seen.iter_mut().find(|(id, _)| *id == truck.id) {
                Some((_, seen)) if *seen == at => continue,
                Some((_, seen)) => *seen = at,
                None => self.seen.push((truck.id, at)),
            }
            world.set_pose(truck.id, pose(&row));
        }
        let now = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .map_or(0, |since| since.as_micros() as i64);
        let docks = (db.dock().iter())
            .map(|dock| {
                let left = (dock.ready_at.to_micros_since_unix_epoch() - now).max(0) as f32 / 1_000_000.0;
                (SiteId::pickup(dock.pickup), dock.load.as_ref().map(load), (left / DT).ceil() as u32)
            })
            .collect();
        let mine = trucks.iter().find(|truck| truck.id == self.me);
        let shared = Shared {
            docks,
            cargo: mine.and_then(|truck| truck.cargo.as_ref().map(load)),
            money: mine.map_or(0, |truck| truck.money),
            pickups: mine.map_or(0, |truck| truck.pickups),
            deliveries: mine.map_or(0, |truck| truck.deliveries),
            last_paid: mine.and_then(|truck| truck.last_paid.as_ref().map(|site| (site_id(site), truck.last_pay))),
            bank: db.bank().iter().next().map_or(0, |bank| bank.total),
            players: db.player().iter().filter(|player| player.online).count() as u32,
        };
        let events = world.apply_shared(&shared);
        let refusal = lock(&self.inbox).refusals.pop();
        if let Some(refusal) = refusal {
            self.notice = Some((refusal.to_ascii_uppercase(), Instant::now()));
        }
        let notice = match self.lost() {
            Some(lost) => Some(format!("OFFLINE - {}", lost.to_ascii_uppercase())),
            None => self.notice.as_ref().filter(|(_, at)| at.elapsed() < NOTICE_FOR).map(|(text, _)| text.clone()),
        };
        world.set_notice(notice);
        events
    }

    /// Sends the truck's pose, if `send_every` has passed and it moved or a
    /// second has, the world's asks, and its vehicle if the server has
    /// another.
    pub fn send(&mut self, world: &mut World) {
        let now = Instant::now();
        let mine = world.truck.rig.vehicle();
        let held = self.conn.db.truck().id().find(&self.me).map(|truck| vehicle(&truck.vehicle));
        let waiting = self.vehicle_sent.is_some_and(|(at, sent)| sent == mine && now.duration_since(at) < Duration::from_secs(1));
        if held.is_some_and(|held| held != mine) && !waiting {
            let report = self.report();
            let _ = self.conn.reducers.set_vehicle_then(row_vehicle(mine), report);
            self.vehicle_sent = Some((now, mine));
        }
        let pose = Pose::of(&world.truck);
        let asks = world.take_asks();
        // An ask goes after a pose of now: the server checks the truck is in
        // the yard by the last pose it has.
        let due = !asks.is_empty() || self.last_sent.is_none_or(|(at, last)| {
            let since = now.duration_since(at);
            since >= self.send_every && (last != pose || since >= Duration::from_secs(1))
        });
        if due {
            let report = self.report();
            let (pos, velocity) = (pose.pos, pose.velocity);
            let _ = (self.conn.reducers).drive_then(pos.x, pos.y, pose.heading, velocity.x, velocity.y, report);
            self.last_sent = Some((now, pose));
        }
        for ask in asks {
            let report = self.report();
            let _ = match ask {
                Ask::PickUp { site } => self.conn.reducers.pick_up_then(site.number, report),
                Ask::Deliver { site } => self.conn.reducers.deliver_then(site.number, report),
            };
        }
    }

    /// A reducer's answer: a refusal is kept for the notice.
    fn report(
        &self,
    ) -> impl FnOnce(&bindings::ReducerEventContext, Result<Result<(), String>, spacetimedb_sdk::__codegen::InternalError>)
    + Send
    + 'static {
        let inbox = self.inbox.clone();
        move |_, result| {
            let refused = match result {
                Ok(Ok(())) => return,
                Ok(Err(refused)) => refused,
                Err(error) => format!("{error:?}"),
            };
            lock(&inbox).refusals.push(refused);
        }
    }

    /// The trucks on the server, for a check: id, name, whether a bot
    /// drives it, and its pose.
    pub fn trucks(&self) -> Vec<(u32, String, bool, Option<Pose>)> {
        let mut all: Vec<_> = (self.conn.db.truck().iter())
            .map(|truck| {
                let at = self.conn.db.pose().truck().find(&truck.id).map(|row| pose(&row));
                (truck.id, truck.name, truck.bot, at)
            })
            .collect();
        all.sort_by_key(|truck| truck.0);
        all
    }

    /// Reads what the server sent, without a world.
    pub fn tick(&self) {
        let _ = self.conn.frame_tick();
    }

    pub fn disconnect(&self) {
        let _ = self.conn.disconnect();
    }
}

/// The player's name as the hub has it, on the hub of `server`: the name
/// they chose, or their friend code while they have none. None when the hub
/// has no row of them; Err when it was not reached.
pub fn hub_name(server: &str, token: &str) -> Result<Option<String>, String> {
    let me = net::hub_me(server, net::HUB_DATABASE, token)?;
    Ok(me.map(|me| if me.name.trim().is_empty() { me.code } else { me.name }))
}

/// The hub every game's players share (A125), as this game uses it: it says
/// to the player's friends that they are in this game, and on which database.
pub struct HubLink {
    hub: net::SpacetimeHub,
    presence: net::Presence,
    said: bool,
    /// Why the hub is not open, once it has failed or refused.
    pub trouble: Option<String>,
}

impl HubLink {
    /// Starts connecting to the hub on `server` with `token`, to say the
    /// player is in `database` of this game.
    pub fn open(server: &str, token: &str, database: &str) -> HubLink {
        HubLink {
            hub: net::SpacetimeHub::open(server, net::HUB_DATABASE, token),
            presence: net::Presence {
                game: <World as Game>::NAME.to_string(),
                database: database.to_string(),
                match_id: None,
                build: String::new(),
            },
            said: false,
            trouble: None,
        }
    }

    /// One display frame: reads the hub, and says where the player is once it
    /// is open. Gives how many of its calls the hub has taken since the last
    /// poll: the presence, then any name.
    pub fn poll(&mut self, elapsed: Duration) -> u32 {
        use net::Hub;
        self.hub.poll(elapsed);
        match self.hub.state() {
            net::HubState::Open(_) if !self.said => {
                self.hub.set_presence(&self.presence);
                self.said = true;
            }
            net::HubState::Failed(why) | net::HubState::Refused(why) => self.trouble = Some(why),
            _ => {}
        }
        let mut taken = 0;
        while let Some(answer) = self.hub.take_answer() {
            match answer {
                Ok(()) => taken += 1,
                Err(why) => self.trouble = Some(why),
            }
        }
        taken
    }

    /// The hub's view of the player while it is open: their name and code.
    pub fn me(&self) -> Option<net::HubMe> {
        use net::Hub;
        match self.hub.state() {
            net::HubState::Open(view) => Some(view.me),
            _ => None,
        }
    }

    /// Sets the player's name in the hub, for every game: for a check.
    pub fn set_name(&mut self, name: &str) {
        use net::Hub;
        self.hub.set_name(name);
    }

    /// Says the player is in no game, as they leave.
    pub fn leave(&mut self) {
        use net::Hub;
        self.hub.set_presence(&net::Presence::default());
        self.hub.poll(Duration::ZERO);
    }
}

/// Reads the connection until `ready` gives something, or [`PATIENCE`] runs
/// out or the connection is lost.
fn wait<T>(conn: &DbConnection, inbox: &Arc<Mutex<Inbox>>, what: &str, mut ready: impl FnMut(&Inbox) -> Option<T>) -> Result<T, String> {
    let start = Instant::now();
    loop {
        conn.frame_tick().map_err(|error| format!("the connection failed while {what}: {error}"))?;
        let inbox = lock(inbox);
        if let Some(found) = ready(&inbox) {
            return Ok(found);
        }
        if let Some(lost) = &inbox.lost {
            return Err(lost.clone());
        }
        drop(inbox);
        if start.elapsed() > PATIENCE {
            return Err(format!("the server did not answer in {} s while {what}", PATIENCE.as_secs()));
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn pose(row: &bindings::Pose) -> Pose {
    Pose {
        pos: vec2(row.x, row.y),
        heading: row.heading,
        velocity: vec2(row.vx, row.vy),
    }
}

fn vehicle(row: &bindings::Vehicle) -> Vehicle {
    match row {
        bindings::Vehicle::Truck => Vehicle::Truck,
        bindings::Vehicle::Semi => Vehicle::Semi,
    }
}

fn row_vehicle(vehicle: Vehicle) -> bindings::Vehicle {
    match vehicle {
        Vehicle::Truck => bindings::Vehicle::Truck,
        Vehicle::Semi => bindings::Vehicle::Semi,
    }
}

fn site_id(site: &bindings::Site) -> SiteId {
    if site.dropoff { SiteId::dropoff(site.number) } else { SiteId::pickup(site.number) }
}

fn load(cargo: &bindings::Cargo) -> Load {
    Load {
        id: cargo.id,
        kind: if cargo.b { GoodsKind::B } else { GoodsKind::A },
        from: SiteId::pickup(cargo.from),
        to: cargo.to.map(SiteId::dropoff),
        rarity: cargo.rarity,
        made: 0,
    }
}
