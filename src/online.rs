//! Online play on a SpacetimeDB server, as the `World` sees it: plain data and
//! no network. The server, `server/`, holds the shared world, the trucks of
//! every player and bot, the docks and their loads, the money and the shared
//! bank, and drives the trucks of players who are away. A client drives its
//! own truck here at 60 steps a second, as offline, and the `online` crate
//! sends its pose to the server and asks it to load and unload; what the
//! server holds comes back into the `World` through the functions below.
//!
//! This is not lockstep (A97's shape 2): no client steps another's truck.
//! Each other truck is a [`Remote`], drawn where its last pose puts it, led
//! on by its velocity and eased toward it, so a pose ten times a second looks
//! smooth. Trucks do not bump each other.
//!
//! The loads, the cargo and the money are the server's: online, a truck in a
//! yard does not load itself, it puts an [`Ask`] in the outbox, and the load
//! is on it once the server says so, through [`World::apply_shared`].

use engine::prelude::*;
use serde::{Deserialize, Serialize};

use crate::city::{self, SiteId, SiteKind};
use crate::goods::{self, Load, Paid};
use crate::look::{Look, grow};
use crate::palette::Family;
use crate::traffic::Traffic;
use crate::truck::{Rig, Skids, Truck, Vehicle};
use crate::{Event, World, label, label_height, label_width};

/// How online play goes, the `[online]` table of `tuning.toml`. The server
/// reads the same file, built into it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OnlineTuning {
    /// The trucks on the server. Bots drive them until a player takes one,
    /// and once more while the player is away. No player joins past this.
    pub trucks: u32,
    /// The money a player starts with.
    pub start_money: u32,
    /// How fast a bot drives, in pixels a second, and the radius of its bends.
    pub bot_speed: f32,
    pub bot_bend: f32,
    /// A bot's delivery pays this share of a player's, `m_driver`.
    pub bot_pay: f32,
    /// Seconds between the server's ticks, which move the bots and restock.
    pub tick: f32,
    /// Seconds between the poses a client sends.
    pub send_every: f32,
    /// A pose may be this many times as far from the last as the truck's top
    /// speed goes in the time between, and `jump` pixels more.
    pub slack: f32,
    pub jump: f32,
    /// Pixels past a yard's edge a pose still counts as in it, for a pose
    /// that left as the ask came.
    pub yard_slack: f32,
    /// How fast another truck shown on screen catches up with its pose, as a
    /// share of the way a second, and the most seconds it is led on by its
    /// velocity past its last pose.
    pub smooth: f32,
    pub lead: f32,
    /// Seconds before an ask the server has not answered is asked again.
    pub ask_again: f32,
}

/// A truck's place, heading and velocity, as the server keeps it.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Pose {
    pub pos: Vec2,
    pub heading: f32,
    pub velocity: Vec2,
}

impl Pose {
    pub fn of(truck: &Truck) -> Pose {
        Pose {
            pos: truck.pos,
            heading: truck.heading,
            velocity: truck.velocity,
        }
    }
}

/// Another truck on the server, a player's or a bot's.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Remote {
    pub id: u32,
    pub name: String,
    pub cab: Family,
    /// What it is: a semi is drawn with its trailer while it has a load.
    pub vehicle: Vehicle,
    /// Whether a bot drives it now.
    pub bot: bool,
    pub cargo: Option<Load>,
    /// Its last pose from the server, and the seconds since it came.
    pub pose: Pose,
    pub age: f32,
    /// Where it is drawn: led on from its pose and eased toward that.
    pub shown: Pose,
}

impl Remote {
    /// The box it is drawn as: a semi with its trailer while it has a load,
    /// and the bobtail while it has none.
    pub fn rig(&self) -> Rig {
        Rig::of(self.vehicle, self.cargo.is_some())
    }
}

/// What a client asks the server to do with its truck in a yard.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Ask {
    PickUp { site: SiteId },
    Deliver { site: SiteId },
}

/// What the server holds that this client shows, in one piece: the docks,
/// this client's truck's cargo and money, and the whole server's.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Shared {
    /// Each pickup's load, and the steps until its next while it has none.
    pub docks: Vec<(SiteId, Option<Load>, u32)>,
    pub cargo: Option<Load>,
    pub money: u32,
    pub pickups: u32,
    pub deliveries: u32,
    /// The last delivery's drop-off and pay.
    pub last_paid: Option<(SiteId, u32)>,
    pub bank: u64,
    /// Players on the server now, this one among them.
    pub players: u32,
}

/// The world on the server, as a client in it sees it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Online {
    /// This client's truck on the server, and its name.
    pub me: u32,
    pub name: String,
    /// The other trucks, by id.
    pub others: Vec<Remote>,
    pub bank: u64,
    pub players: u32,
    /// Asks for the client to send, oldest first.
    pub outbox: Vec<Ask>,
    /// The last ask sent and the step it was, so it is not sent again until
    /// the server answers or `ask_again` passes.
    pub asked: Option<(Ask, u32)>,
    /// What the client says over the screen: the connection lost, a refusal.
    pub notice: Option<String>,
}

/// Tags of what online play draws: another truck is `truck` from this id on.
pub const REMOTE_IDS: u32 = 1000;

impl World {
    /// Makes this world the client of truck `me` on a server, its truck at
    /// `pose`: the auto-steer off, the view and the cars where it is.
    pub fn go_online(&mut self, me: u32, name: &str, pose: Pose) {
        self.online = Some(Online {
            me,
            name: name.to_string(),
            others: Vec::new(),
            bank: 0,
            players: 1,
            outbox: Vec::new(),
            asked: None,
            notice: None,
        });
        self.goods.money = 0;
        self.goods.cargo = None;
        self.place_truck(pose);
    }

    /// Puts the truck at `pose`, at once: the view and the cars go with it.
    pub fn place_truck(&mut self, pose: Pose) {
        let rig = Rig::of(self.truck.rig.vehicle(), self.goods.cargo.is_some());
        self.truck = Truck::parked_as(rig, pose.pos, pose.heading);
        self.truck.velocity = pose.velocity;
        self.autosteer = None;
        self.skids = Skids::default();
        self.camera = self.camera_target();
        self.camera = self.clamp_camera(self.camera);
        self.traffic = Traffic::new(u64::from(self.rng.u32()));
        let view = self.view();
        self.traffic.fill(&self.city, self.truck.pos, view, &self.tuning.traffic, true);
    }

    /// Another truck, new or changed, but for its pose.
    pub fn set_remote(&mut self, id: u32, name: &str, cab: Family, vehicle: Vehicle, bot: bool, cargo: Option<Load>) {
        let Some(online) = &mut self.online else { return };
        if id == online.me {
            return;
        }
        match online.others.iter_mut().find(|remote| remote.id == id) {
            Some(remote) => {
                remote.name = name.to_string();
                remote.cab = cab;
                remote.vehicle = vehicle;
                remote.bot = bot;
                remote.cargo = cargo;
            }
            None => {
                let pose = Pose {
                    pos: Vec2::ZERO,
                    heading: 0.0,
                    velocity: Vec2::ZERO,
                };
                online.others.push(Remote {
                    id,
                    name: name.to_string(),
                    cab,
                    vehicle,
                    bot,
                    cargo,
                    pose,
                    age: f32::INFINITY,
                    shown: pose,
                });
                online.others.sort_by_key(|remote| remote.id);
            }
        }
    }

    /// Another truck's new pose. Its first is where it is drawn at once.
    pub fn set_pose(&mut self, id: u32, pose: Pose) {
        let Some(online) = &mut self.online else { return };
        let Some(remote) = online.others.iter_mut().find(|remote| remote.id == id) else {
            return;
        };
        if remote.age.is_infinite() {
            remote.shown = pose;
        }
        remote.pose = pose;
        remote.age = 0.0;
    }

    /// A truck gone from the server.
    pub fn drop_remote(&mut self, id: u32) {
        if let Some(online) = &mut self.online {
            online.others.retain(|remote| remote.id != id);
        }
    }

    /// Takes what the server holds for this client's truck and the whole
    /// server. A load newly on the truck turns the GPS to where it goes, and a
    /// delivery newly paid to the nearest pickup with a load, as offline.
    /// Gives the events of what changed.
    pub fn apply_shared(&mut self, shared: &Shared) -> Vec<Event> {
        let mut events = Vec::new();
        let Some(online) = &mut self.online else { return events };
        online.bank = shared.bank;
        online.players = shared.players;
        let goods = &mut self.goods;
        for &(site, load, restock) in &shared.docks {
            if let Some(dock) = goods.docks.iter_mut().find(|dock| dock.site == site) {
                if let Some(load) = load.filter(|load| dock.load.is_none_or(|had| had.id != load.id)) {
                    events.push(Event::GoodsReady {
                        site,
                        load: load.id,
                        kind: load.kind,
                    });
                }
                dock.load = load;
                dock.restock = restock;
            }
        }
        let (had, delivered) = (goods.cargo, shared.deliveries > goods.deliveries);
        goods.cargo = shared.cargo;
        goods.money = shared.money;
        goods.pickups = shared.pickups;
        goods.deliveries = shared.deliveries;
        let mut next = None;
        if let Some(load) = shared.cargo.filter(|load| had.is_none_or(|had| had.id != load.id)) {
            online.asked = None;
            events.push(Event::PickedUp {
                site: load.from,
                load: load.id,
                kind: load.kind,
                to: load.to,
            });
            next = self.next_after_pickup(load.from, &load);
        }
        if let (true, Some((site, pay)), Some(load)) = (delivered, shared.last_paid, had) {
            if let Some(online) = &mut self.online {
                online.asked = None;
            }
            self.goods.paid = Some(Paid {
                site,
                pay,
                tick: self.goods.tick,
            });
            events.push(Event::Delivered {
                site,
                load: load.id,
                pay,
                money: shared.money,
            });
            next = next.or_else(|| self.next_after_delivery(site));
        }
        self.fit_rig();
        if next.is_some() && next != self.target {
            self.target = next;
            events.push(Event::TargetChanged { target: next });
        }
        events
    }

    /// The asks to send now, which leave the outbox.
    pub fn take_asks(&mut self) -> Vec<Ask> {
        self.online.as_mut().map(|online| std::mem::take(&mut online.outbox)).unwrap_or_default()
    }

    /// Says `notice` over the screen, or nothing.
    pub fn set_notice(&mut self, notice: Option<String>) {
        if let Some(online) = &mut self.online {
            online.notice = notice;
        }
    }

    /// A step of online play, in place of the offline goods: the docks count
    /// down for the title, a truck slow in a yard where it can load or unload
    /// asks the server to, and the other trucks are led on and eased.
    pub(crate) fn step_online(&mut self) {
        let goods = &mut self.goods;
        goods.tick += 1;
        for dock in goods.docks.iter_mut().filter(|dock| dock.load.is_none()) {
            dock.restock = dock.restock.saturating_sub(1);
        }
        let ask = self.ask_here();
        let tick = self.goods.tick;
        let tuning = &self.tuning.online;
        let Some(online) = &mut self.online else { return };
        if let Some(ask) = ask {
            let again = goods::steps(tuning.ask_again);
            let fresh = online.asked.is_none_or(|(asked, at)| asked != ask || tick - at >= again);
            if fresh {
                online.outbox.push(ask);
                online.asked = Some((ask, tick));
            }
        }
        let follow = (tuning.smooth * DT).min(1.0);
        for remote in &mut online.others {
            remote.age += DT;
            let lead = remote.age.min(tuning.lead);
            let aim = remote.pose.pos + remote.pose.velocity * lead;
            let shown = &mut remote.shown;
            if (aim - shown.pos).length() > city::CELL * 4.0 {
                shown.pos = aim;
                shown.heading = remote.pose.heading;
            } else {
                shown.pos += (aim - shown.pos) * follow;
                shown.heading = turn_toward(shown.heading, remote.pose.heading, follow);
            }
            shown.velocity = remote.pose.velocity;
        }
    }

    /// What the truck can ask of the yard it is in, slow enough: a pickup's
    /// load when it is empty, or a drop-off that takes its load.
    pub fn ask_here(&self) -> Option<Ask> {
        let site = self.in_yard()?.id();
        if self.truck.speed() >= self.tuning.loads.load_speed {
            return None;
        }
        match (site.kind, self.goods.cargo) {
            (SiteKind::Pickup, None) => {
                let waiting = self.goods.dock(site).is_some_and(|dock| dock.load.is_some()) && self.trailer_fits();
                waiting.then_some(Ask::PickUp { site })
            }
            (SiteKind::Dropoff, Some(load)) => load.goes_to(site).then_some(Ask::Deliver { site }),
            _ => None,
        }
    }

    /// Whatever must never be true of online play, as one sentence.
    pub(crate) fn check_online(&self, online: &Online) -> Result<(), String> {
        for remote in &online.others {
            for pose in [remote.pose, remote.shown] {
                let finite = pose.pos.x.is_finite() && pose.pos.y.is_finite() && pose.heading.is_finite();
                if !finite {
                    return Err(format!("truck {} is shown at {:?}", remote.id, pose));
                }
            }
            if remote.id == online.me {
                return Err(format!("truck {}, this client's own, is among the others", remote.id));
            }
        }
        let docked: Vec<SiteId> = self.goods.docks.iter().map(|dock| dock.site).collect();
        if docked != goods::pickups(&self.city) {
            return Err("the docks are not the city's pickups".to_string());
        }
        Ok(())
    }

    /// The other trucks in view, as they are drawn, with their names over
    /// them.
    pub(crate) fn draw_remote(&self, d: &mut DrawList, look: &Look, at: usize) {
        let Some(remote) = self.online.as_ref().and_then(|online| online.others.get(at)) else {
            return;
        };
        let load = remote.cargo.map(|load| (goods::freight(&load), goods::load_color(look, &load)));
        look.rig(d, remote.rig(), remote.shown.pos, remote.shown.heading, remote.cab, load, REMOTE_IDS + remote.id);
    }

    pub(crate) fn draw_names(&self, d: &mut DrawList, look: &Look) {
        let Some(online) = &self.online else { return };
        let seen = grow(self.view(), city::CELL);
        let p = look.palette;
        for remote in online.others.iter().filter(|remote| seen.contains(remote.shown.pos)) {
            let name = if remote.bot { format!("{} (BOT)", remote.name) } else { remote.name.clone() };
            let width = label_width(&name, 1);
            let at = remote.shown.pos - vec2(width / 2.0, 44.0);
            label(d, at, &name, 1, p.ink, p.ink_text, REMOTE_IDS + remote.id * 2);
        }
    }

    /// The online part of the HUD: the bank and the players at the bottom
    /// right, the other trucks on the minimap, and a notice over the top.
    pub(crate) fn draw_online_hud(&self, d: &mut DrawList, look: &Look) {
        let Some(online) = &self.online else { return };
        let p = look.palette;
        let frame = World::minimap_frame();
        for remote in &online.others {
            let at = self.city.minimap_at(frame, remote.shown.pos);
            let color = if remote.bot { p.ink_text } else { p.tones(remote.cab).roof };
            d.ellipse(at, 3.5, 3.5, p.ink).tag("minimap", 9);
            d.ellipse(at, 2.0, 2.0, color).tag("minimap", 9);
        }
        let (width, height) = (World::CANVAS_SIZE.0 as f32, World::CANVAS_SIZE.1 as f32);
        let plural = if online.players == 1 { "" } else { "S" };
        let text = format!("{} - {} PLAYER{plural} - BANK ${}", online.name, online.players, online.bank);
        let at = vec2(
            width - crate::HUD_MARGIN - label_width(&text, crate::HUD_SCALE),
            height - crate::HUD_MARGIN - label_height(crate::HUD_SCALE) * 2.0 - 8.0,
        );
        label(d, at, &text, crate::HUD_SCALE, p.ink, p.ink_text, 30);
        if let Some(notice) = &online.notice {
            let at = vec2((width - label_width(notice, crate::HUD_SCALE)) / 2.0, height / 3.0);
            label(d, at, notice, crate::HUD_SCALE, p.ink, p.ink_text, 32);
        }
    }
}

/// `from` turned toward `to` by a share of the way, the short way round,
/// within -pi to pi.
pub fn turn_toward(from: f32, to: f32, share: f32) -> f32 {
    use std::f32::consts::{PI, TAU};
    let mut gap = (to - from) % TAU;
    if gap > PI {
        gap -= TAU;
    } else if gap < -PI {
        gap += TAU;
    }
    let mut heading = from + gap * share;
    if heading > PI {
        heading -= TAU;
    } else if heading < -PI {
        heading += TAU;
    }
    heading
}

/// A truck's cab family by its id on the server, so each looks its own and
/// keeps its look.
pub fn cab_of(id: u32) -> Family {
    [Family::Teal, Family::Lilac, Family::Sand, Family::Terracotta][id as usize % 4]
}
