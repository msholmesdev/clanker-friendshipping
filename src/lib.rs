//! FriendShipping IO. So far it is build step 6 of `docs/design.md`, the
//! delivery loop: one truck drives through a city read from `assets/city.map`,
//! whose buildings stop it, a camera follows it, a minimap shows the whole
//! city, and a GPS line shows the way along the road to a site. The pickups
//! make goods; the truck takes a load from one and is paid at a drop-off that
//! takes it, and the GPS turns to the next site of the loop by itself. Cars
//! drive round the truck on the right-hand side of the road, each to places of
//! its own, and give way to it.
//!
//! Up is the throttle, Down the brake and then reverse, Left and Right steer,
//! `a` is the handbrake, `b` turns the auto-steer on and off, `start` picks
//! the GPS's target, the digit keys 1 to 4 pick the palette, 5 changes the
//! vehicle, the small truck or the semi, and 6 the cab's color.
//!
//! - [`palette`]: the four palettes, which `tuning.toml` holds.
//! - [`look`]: how a block, a building, a tree, a car, a truck and a semi are
//!   drawn in each style.
//! - [`truck`]: how a truck drives, its one step from an `Input`, its rig, and
//!   its skid marks.
//! - [`collide`]: a turned box against a solid rectangle.
//! - [`city`]: the city from its map: blocks, buildings, parks, sites, roads
//!   and their lines, what is solid, each site's distance field, and the
//!   minimap.
//! - [`route`]: the way along the road to a site, its length, and the GPS line.
//! - [`driver`]: the auto-steer, which turns a route into the buttons a player
//!   presses.
//! - [`goods`]: the loads the pickups make, loading, unloading and the pay.
//! - [`traffic`]: the cars that drive round the city, in their lanes.
//! - [`online`]: the world on a SpacetimeDB server, as a client shows it:
//!   the other trucks, the server's loads and money, and asks to load.
//! - [`street`]: the street screen of step 1, the reference for the look.

pub mod city;
pub mod collide;
pub mod driver;
pub mod goods;
pub mod look;
pub mod online;
pub mod palette;
pub mod route;
pub mod street;
pub mod traffic;
pub mod truck;

use std::f32::consts::PI;

use engine::prelude::*;
use serde::{Deserialize, Serialize};

use city::{City, MINIMAP, MINIMAP_ROOM, SiteId, SiteKind, site_color};
use look::{Look, SemiColors, Style};
use online::{Online, OnlineTuning};
use driver::{Driver, DriverTuning};
use goods::{Goods, GoodsKind, Handled, LoadTuning};
use palette::{Family, PaletteName, Palettes};
use route::Route;
use traffic::{Traffic, TrafficTuning};
use truck::{MAX_SKIDS, Rig, Skids, Truck, TruckTuning, Vehicle};

/// The canvas, the size of the window, as flat vector art wants (A105).
pub const CANVAS_SIZE: (u32, u32) = (1280, 720);

/// The largest frame a window draws (A108): on a screen of 1920×1080 every
/// length is drawn at 1.5 times its size, so an edge is as sharp there as on
/// the canvas. `tests/draw_time.rs` has what a frame of that size takes.
pub const WINDOW_DRAW_MAX: (u32, u32) = (1920, 1080);

/// The HUD: the margin round its labels, and the scale of its text. The speed
/// is at scale 4, which is sharp at every size a window draws.
pub const HUD_MARGIN: f32 = 20.0;
pub const HUD_SCALE: u32 = 2;
pub const SPEED_SCALE: u32 = 4;

/// The player's truck's id in the draw list.
pub const PLAYER: u32 = 0;

/// How far past a truck's box a step looks for solids: more than a step's
/// move and a push out of a wall.
const NEAR: f32 = city::CELL;

/// The numbers a person tunes while watching.
///
/// `tuning.toml` is the only place the values live. It is embedded here as the
/// default, `play` watches it on disk, and `sim` replaces or overrides it per run.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Tuning {
    /// The style, the palette, the vehicle and its cab the game starts with.
    pub style: Style,
    pub palette: PaletteName,
    pub vehicle: Vehicle,
    pub cab: Family,
    /// The goods and route colors, the same in every palette.
    pub goods: [Color; 6],
    /// The lights at the back of a truck that brakes.
    pub brake_light: Color,
    /// Skid marks on the ground.
    pub skid: Color,
    /// How each rig drives: the small truck, the semi, and the semi's tractor
    /// alone.
    pub truck: TruckTuning,
    pub semi: TruckTuning,
    pub bobtail: TruckTuning,
    pub semi_colors: SemiColors,
    pub driver: DriverTuning,
    pub loads: LoadTuning,
    pub traffic: TrafficTuning,
    pub online: OnlineTuning,
    pub camera: CameraTuning,
    pub palettes: Palettes,
}

/// How the view follows the truck, the `[camera]` table of `tuning.toml`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CameraTuning {
    /// Seconds of the truck's velocity the view looks ahead by, so more of the
    /// way it goes is on screen.
    pub look_ahead: f32,
    /// How fast the view catches up, as a share of the way per second.
    pub follow: f32,
}

impl Tuning {
    /// How `rig` drives.
    pub fn driving(&self, rig: Rig) -> &TruckTuning {
        match rig {
            Rig::Truck => &self.truck,
            Rig::Semi => &self.semi,
            Rig::Bobtail => &self.bobtail,
        }
    }

    /// The top speed of the fastest rig, which the server holds every pose to.
    pub fn top_speed(&self) -> f32 {
        [Rig::Truck, Rig::Semi, Rig::Bobtail].map(|rig| self.driving(rig).max_speed).into_iter().fold(0.0, f32::max)
    }
}

impl Default for Tuning {
    /// The embedded `tuning.toml`. Panics if that file is not a complete tuning,
    /// which any test that makes a world would catch.
    fn default() -> Self {
        match parse_tuning(include_str!("../tuning.toml")) {
            Ok(tuning) => tuning,
            Err(error) => panic!("tuning.toml: {error}"),
        }
    }
}

/// A fact the game emits during a step.
///
/// As JSON: `{"type":"bumped","speed":180.5}`.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Event {
    /// The truck hit a building, a pond or the city's edge at this many pixels a
    /// second.
    Bumped { speed: f32 },
    PaletteChanged { palette: PaletteName },
    /// The player drives this vehicle now.
    VehicleChanged { vehicle: Vehicle },
    /// The player's cab is in this family's color now.
    CabChanged { cab: Family },
    /// The GPS shows the way to this site now, or to none.
    TargetChanged { target: Option<SiteId> },
    /// The auto-steer took the wheel, or gave it back.
    AutoSteer { on: bool },
    /// A pickup has a new load ready.
    GoodsReady { site: SiteId, load: u32, kind: GoodsKind },
    /// The truck took a load at a pickup.
    PickedUp { site: SiteId, load: u32, kind: GoodsKind, to: Option<SiteId> },
    /// The truck delivered a load at a drop-off and was paid.
    Delivered { site: SiteId, load: u32, pay: u32, money: u32 },
}

/// What stands up from the ground, in the order it is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Standing {
    Building(usize),
    Tree(usize),
    Car(usize),
    Truck,
    /// Another truck of online play, by its place among the others.
    Remote(usize),
}

/// The whole state of the game.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct World {
    pub rng: Rng,
    pub tuning: Tuning,
    /// The city, which a state holds as its map.
    pub city: City,
    /// The style and the palette on screen.
    pub style: Style,
    pub palette: PaletteName,
    pub truck: Truck,
    /// The color of the player's cab.
    pub cab: Family,
    pub skids: Skids,
    /// The loads at the pickups and on the truck, and the money.
    pub goods: Goods,
    /// The cars round the truck.
    pub traffic: Traffic,
    /// The site the GPS shows the way to, if any: `start` picks the next.
    pub target: Option<SiteId>,
    /// The auto-steer, while it drives the truck to the target: `b` turns it
    /// on and off, and any driving button off.
    pub autosteer: Option<Driver>,
    /// The top-left of the view, in the city.
    pub camera: Vec2,
    /// Pixels the truck has driven, and the bumps it has had.
    pub distance: f32,
    pub bumps: u32,
    /// The player's input of the last step, for `newly_pressed`.
    pub prev_input: Input,
    /// What the truck drove by in the last step, the player's input or the
    /// auto-steer's, for the brake lights.
    pub drove: Input,
    /// The world on a server, while this one plays online; offline, none,
    /// and left out of the state.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub online: Option<Online>,
}

impl World {
    /// A world in a city other than the game's, its truck parked at the city's
    /// start facing east, the GPS on its first pickup: for a test on a map of
    /// its own.
    pub fn in_city(seed: u64, tuning: Tuning, city: City) -> World {
        let mut rng = Rng::new(seed);
        let goods = Goods::new(&city, &mut rng, &tuning.loads);
        let mut world = World {
            target: city.site_ids().first().copied(),
            goods,
            traffic: Traffic::new(seed),
            autosteer: None,
            drove: Input::NONE,
            rng,
            style: tuning.style,
            palette: tuning.palette,
            truck: Truck::parked_as(Rig::of(tuning.vehicle, false), city.start, 0.0),
            cab: tuning.cab,
            city,
            skids: Skids::default(),
            camera: Vec2::ZERO,
            distance: 0.0,
            bumps: 0,
            prev_input: Input::NONE,
            online: None,
            tuning,
        };
        world.camera = world.camera_target();
        let view = world.view();
        world.traffic.fill(&world.city, world.truck.pos, view, &world.tuning.traffic, true);
        world
    }

    /// The style and the palette on screen, as the draw functions take them.
    pub fn look(&self) -> Look<'_> {
        Look {
            style: self.style,
            palette: self.tuning.palettes.get(self.palette),
            goods: &self.tuning.goods,
            semi: &self.tuning.semi_colors,
        }
    }

    /// The farthest the view's top-left may go, so it never shows past the city.
    pub fn camera_reach(&self) -> Vec2 {
        let (width, height) = Self::CANVAS_SIZE;
        let world = self.city.world;
        vec2((world.w - width as f32).max(0.0), (world.h - height as f32).max(0.0))
    }

    /// Where the view wants to be: the truck in the middle, a little ahead of
    /// it, and never past the city's edge.
    pub fn camera_target(&self) -> Vec2 {
        let (width, height) = Self::CANVAS_SIZE;
        let half = vec2(width as f32 / 2.0, height as f32 / 2.0);
        let ahead = self.truck.pos + self.truck.velocity * self.tuning.camera.look_ahead;
        self.clamp_camera(ahead - half)
    }

    /// A view's top-left held inside the city.
    fn clamp_camera(&self, at: Vec2) -> Vec2 {
        let reach = self.camera_reach();
        vec2(at.x.clamp(0.0, reach.x), at.y.clamp(0.0, reach.y))
    }

    /// What the canvas shows of the city.
    pub fn view(&self) -> Rect {
        let (width, height) = Self::CANVAS_SIZE;
        Rect::new(self.camera.x, self.camera.y, width as f32, height as f32)
    }

    /// The solids a step of the truck may meet.
    pub fn solids_near_truck(&self) -> Vec<Rect> {
        self.city.solids_near(look::grow(self.truck.body().bounds(), NEAR))
    }

    /// The cars a step of the truck may meet, which stop it as solids do.
    pub fn cars_near_truck(&self) -> Vec<collide::TurnedBox> {
        self.traffic.boxes_near(look::grow(self.truck.body().bounds(), NEAR))
    }

    /// The GPS's next target after `target`: the pickups, the drop-offs, then
    /// none, and round again.
    pub fn next_target(&self, target: Option<SiteId>) -> Option<SiteId> {
        let ids = self.city.site_ids();
        match target.and_then(|target| ids.iter().position(|&id| id == target)) {
            Some(at) => ids.get(at + 1).copied(),
            None => ids.first().copied(),
        }
    }

    /// The way from the truck to the GPS's target, if it has one and the
    /// truck is on the road or near it.
    pub fn route(&self) -> Option<Route> {
        let target = self.target?;
        self.city.route(self.truck.pos, self.truck.forward(), target)
    }

    /// What the auto-steer drives by: the route as a line along the
    /// right-hand lanes.
    pub fn lane_line(&self, route: Option<&Route>) -> Option<Vec<Vec2>> {
        route.map(|route| traffic::route_line(&self.city, &route.cells))
    }

    /// How far the auto-steer looks ahead for cars: as far as it takes to
    /// stop from its cruise, and a cell more.
    fn look_ahead(&self) -> f32 {
        let tuning = &self.tuning;
        let brake = tuning.driving(self.truck.rig).brake;
        tuning.driver.cruise.powi(2) / (2.0 * brake * tuning.driver.braking) + city::CELL
    }

    /// How far ahead of the truck's nose `line`, and the way straight ahead of
    /// it, are clear of cars, and the car there: straight ahead for as far as
    /// it takes to stop, for when it turns round off the line.
    pub fn clear_ahead(&self, line: &[Vec2]) -> (f32, Option<u32>) {
        let truck = &self.truck;
        let (front, width) = (truck.half().x, truck.half().y + 2.0);
        let on_line = self.traffic.clear_along(line, truck.pos, front, width, self.look_ahead());
        let speed = truck.along().max(0.0);
        let brake = self.tuning.driving(truck.rig).brake;
        let stop = speed * speed / (2.0 * brake * self.tuning.driver.braking) + self.tuning.driver.follow_gap + 16.0;
        let ray = [truck.pos, truck.pos + truck.forward() * (front + stop)];
        let straight = self.traffic.clear_along(&ray, truck.pos, front, width, stop);
        if straight.0 < on_line.0 { straight } else { on_line }
    }

    /// Points of the way the truck will go next, ahead of its nose: along the
    /// auto-steer's `line` while it drives, and a second of the truck's
    /// velocity. Cars on it drive on out of it.
    pub fn truck_way(&self, line: Option<&[Vec2]>) -> Vec<Vec2> {
        let truck = &self.truck;
        let mut way = match line {
            Some(line) => {
                let done = traffic::along_path(line, truck.pos);
                traffic::points_along(line, done + truck.half().x, self.look_ahead())
            }
            None => Vec::new(),
        };
        if truck.speed() > 20.0 {
            let nose = truck.pos + truck.velocity.normalized() * truck.half().x;
            way.extend(traffic::points_along(&[nose, nose + truck.velocity], 0.0, truck.speed()));
        }
        way
    }

    /// The site whose yard the truck's middle is in, if any.
    pub fn in_yard(&self) -> Option<&city::Site> {
        self.city.sites.iter().find(|site| site.yard.contains(self.truck.pos))
    }

    /// Loads or unloads the truck in the yard it stands in, and turns the GPS
    /// to the next site of the loop: from a pickup to the load's drop-off,
    /// or the nearest that takes it; from a drop-off to the nearest pickup
    /// with a load waiting, or the nearest of all.
    fn handle_goods(&mut self, events: &mut Vec<Event>) {
        for load in self.goods.restock(&self.city, &mut self.rng, &self.tuning.loads) {
            events.push(Event::GoodsReady {
                site: load.from,
                load: load.id,
                kind: load.kind,
            });
        }
        let Some(site) = self.in_yard().map(city::Site::id) else {
            return;
        };
        if site.kind == SiteKind::Pickup && !self.trailer_fits() {
            return;
        }
        let handled = self.goods.handle(&self.city, site, self.truck.speed(), &self.tuning.loads);
        let next = match handled {
            None => return,
            Some(Handled::PickedUp(load)) => {
                self.fit_rig();
                events.push(Event::PickedUp {
                    site,
                    load: load.id,
                    kind: load.kind,
                    to: load.to,
                });
                self.next_after_pickup(site, &load)
            }
            Some(Handled::Delivered { load, at, pay }) => {
                self.fit_rig();
                events.push(Event::Delivered {
                    site: at,
                    load: load.id,
                    pay,
                    money: self.goods.money,
                });
                self.next_after_delivery(at)
            }
        };
        if next.is_some() && next != self.target {
            self.target = next;
            events.push(Event::TargetChanged { target: next });
        }
    }

    /// Whether `truck` has room where it is: no solid or car in its box.
    pub fn has_room(&self, truck: &Truck) -> bool {
        let near = look::grow(truck.body().bounds(), NEAR);
        !truck.inside_any_of(&self.city.solids_near(near), &self.traffic.boxes_near(near))
    }

    /// Whether a semi's trailer has room behind its tractor, for a load: a
    /// rig other than the bobtail always has.
    pub fn trailer_fits(&self) -> bool {
        self.truck.rig != Rig::Bobtail || self.has_room(&self.truck.rigged(Rig::Semi))
    }

    /// Puts the truck in the rig its vehicle is with its load or without: a
    /// semi takes a trailer on behind its tractor with a load, and leaves it
    /// with the load.
    pub fn fit_rig(&mut self) {
        let rig = Rig::of(self.truck.rig.vehicle(), self.goods.cargo.is_some());
        if rig != self.truck.rig {
            self.truck = self.truck.rigged(rig);
            self.skids.on = false;
        }
    }

    /// Changes the player's vehicle, if the truck is slower than it loads at
    /// and the new one has room where it stands, its nose where the old one's
    /// was. Says whether it changed.
    pub fn switch_vehicle(&mut self, vehicle: Vehicle) -> bool {
        if vehicle == self.truck.rig.vehicle() || self.truck.speed() >= self.tuning.loads.load_speed {
            return false;
        }
        let truck = self.truck.rigged(Rig::of(vehicle, self.goods.cargo.is_some()));
        if !self.has_room(&truck) {
            return false;
        }
        self.truck = Truck {
            velocity: Vec2::ZERO,
            ..truck
        };
        self.skids.on = false;
        true
    }

    /// Where the GPS goes after `load` is taken at `site`: its drop-off, or
    /// the nearest that takes it.
    pub fn next_after_pickup(&self, site: SiteId, load: &goods::Load) -> Option<SiteId> {
        load.to.or_else(|| goods::nearest(&self.city, site, &goods::dropoffs(&self.city)))
    }

    /// Where the GPS goes after a delivery at `at`: the nearest pickup with
    /// a load waiting, or the nearest of all.
    pub fn next_after_delivery(&self, at: SiteId) -> Option<SiteId> {
        let waiting: Vec<SiteId> = (self.goods.docks.iter())
            .filter(|dock| dock.load.is_some())
            .map(|dock| dock.site)
            .collect();
        goods::nearest(&self.city, at, &waiting).or_else(|| goods::nearest(&self.city, at, &goods::pickups(&self.city)))
    }

    /// What the title says of the yard the truck is in: what it can do there,
    /// or why it cannot.
    pub fn yard_note(&self, site: &city::Site) -> String {
        let goods = &self.goods;
        let slow = self.truck.speed() < self.tuning.loads.load_speed;
        let label = site.label();
        match (site.kind, goods.cargo) {
            (SiteKind::Pickup, Some(_)) => format!("{label} - TRUCK FULL"),
            (SiteKind::Pickup, None) => match goods.dock(site.id()) {
                Some(dock) if dock.load.is_some() && !self.trailer_fits() => format!("{label} - NO ROOM FOR THE TRAILER"),
                Some(dock) if dock.load.is_some() && !slow => format!("{label} - STOP TO LOAD"),
                Some(dock) if dock.load.is_none() => {
                    let seconds = dock.restock.div_ceil(goods::steps(1.0));
                    format!("{label} - NEXT LOAD IN {seconds} S")
                }
                _ => label,
            },
            (SiteKind::Dropoff, None) => match goods.paid {
                Some(paid) if paid.site == site.id() => format!("{label} - PAID ${}", paid.pay),
                _ => format!("{label} - TRUCK EMPTY"),
            },
            (SiteKind::Dropoff, Some(load)) => match load.to {
                Some(to) if to != site.id() => format!("{label} - THIS LOAD IS FOR {}", to.label()),
                _ => format!("{label} - STOP TO DELIVER"),
            },
        }
    }

    /// Whether the truck's brake lights are on: it brakes, or the handbrake is held.
    pub fn braking(&self) -> bool {
        let input = &self.drove;
        let along = self.truck.along();
        input.a || (input.down && along > truck::STILL) || (input.up && along < -truck::STILL)
    }

    /// The buildings, the trees and the truck in view, from the back to the
    /// front: by the line where each meets the ground, north first, and east
    /// first in a row. In the top-down style a roof and a crown lean up and to
    /// the right, over what is north and east of them.
    pub fn standing_order(&self) -> Vec<Standing> {
        let (buildings, trees) = self.city.standing_in(self.view());
        let truck_foot = (self.truck.body().corners().into_iter())
            .map(|corner| corner.y)
            .fold(f32::MIN, f32::max);
        let mut order: Vec<(f32, f32, Standing)> = Vec::new();
        for id in buildings {
            let rect = self.city.buildings[id].rect;
            order.push((rect.bottom(), rect.x, Standing::Building(id)));
        }
        for id in trees {
            let pos = self.city.trees[id].0;
            order.push((pos.y, pos.x, Standing::Tree(id)));
        }
        let seen = look::grow(self.view(), city::CELL);
        for (at, car) in self.traffic.cars.iter().enumerate() {
            if seen.contains(car.pos) {
                let foot = (car.body().corners().into_iter()).map(|corner| corner.y).fold(f32::MIN, f32::max);
                order.push((foot, car.pos.x, Standing::Car(at)));
            }
        }
        for (at, remote) in self.online.iter().flat_map(|online| online.others.iter()).enumerate() {
            if seen.contains(remote.shown.pos) {
                let body = collide::TurnedBox {
                    middle: remote.shown.pos,
                    half: remote.rig().half(),
                    heading: remote.shown.heading,
                };
                let foot = (body.corners().into_iter()).map(|corner| corner.y).fold(f32::MIN, f32::max);
                order.push((foot, remote.shown.pos.x, Standing::Remote(at)));
            }
        }
        order.push((truck_foot, self.truck.pos.x, Standing::Truck));
        order.sort_by(|a, b| a.0.total_cmp(&b.0).then(b.1.total_cmp(&a.1)));
        order.into_iter().map(|(_, _, standing)| standing).collect()
    }

    fn draw_city(&self, d: &mut DrawList, route: Option<&(Route, Vec<Vec2>)>) {
        let look = self.look();
        let p = look.palette;
        d.clear(p.road);
        d.camera(self.camera);
        self.city.draw_ground(d, &look, self.view());
        for line in self.skids.lines() {
            if line.len() >= 2 {
                d.stroke(&line, 3.0, self.tuning.skid).tag("skid", 0);
            }
        }
        goods::draw(d, &look, &self.city, &self.goods, self.view());
        if let Some((route, line)) = route {
            look.route(d, line, site_color(&look, route.target.kind));
        }
        for standing in self.standing_order() {
            match standing {
                Standing::Building(id) => {
                    look.building(d, &self.city.buildings[id], id as u32);
                }
                Standing::Tree(id) => {
                    let (pos, radius) = self.city.trees[id];
                    look.tree(d, pos, radius, id as u32);
                }
                Standing::Car(at) => {
                    let car = &self.traffic.cars[at];
                    look.car(d, car.pos, car.heading, car.family, car.id);
                }
                Standing::Remote(at) => self.draw_remote(d, &look, at),
                Standing::Truck => {
                    let truck = &self.truck;
                    let load = self.goods.cargo.map(|load| (goods::freight(&load), goods::load_color(&look, &load)));
                    look.rig(d, truck.rig, truck.pos, truck.heading, self.cab, load, PLAYER);
                    if self.braking() {
                        self.draw_brake_lights(d);
                    }
                }
            }
        }
        self.draw_names(d, &look);
        // The target's distance field, the solids near the truck and its box,
        // in the debug layer, for `--overlay`.
        if let Some(field) = self.target.and_then(|target| self.city.field(target)) {
            route::draw_field(d, &self.city, field, self.view());
        }
        for solid in self.solids_near_truck() {
            d.debug().rect_outline(solid, Color::LIME);
        }
        let corners = self.truck.body().corners();
        for at in 0..corners.len() {
            let next = corners[(at + 1) % corners.len()];
            d.debug().line(corners[at], next, Color::LIME);
        }
        d.camera(Vec2::ZERO);
    }

    fn draw_brake_lights(&self, d: &mut DrawList) {
        let truck = &self.truck;
        let (forward, side) = (truck.forward(), truck.forward().perpendicular());
        let half = truck.half();
        let back = truck.pos - forward * (half.x - 1.5);
        for out in [-1.0, 1.0] {
            let at = back + side * (out * (half.y - 3.0));
            d.ellipse(at, 2.5, 2.5, self.tuning.brake_light)
                .tag("brake_light", PLAYER);
        }
    }

    /// Where the minimap's frame is: the top-right corner of the canvas.
    pub fn minimap_frame() -> Rect {
        let side = MINIMAP + MINIMAP_ROOM * 2.0;
        Rect::new(Self::CANVAS_SIZE.0 as f32 - HUD_MARGIN - side, HUD_MARGIN, side, side)
    }

    /// The HUD: where the game is and the GPS at the top, the minimap at the
    /// top right, the speed and the keys at the bottom.
    fn draw_hud(&self, d: &mut DrawList, route: Option<&(Route, Vec<Vec2>)>) {
        let look = self.look();
        let palette = look.palette;
        let (ink, paper) = (palette.ink, palette.ink_text);
        let height = Self::CANVAS_SIZE.1 as f32;
        let title = match self.in_yard() {
            Some(site) => self.yard_note(site),
            None => format!("CITY - {}", palette.name),
        };
        label(d, vec2(HUD_MARGIN, HUD_MARGIN), &title, HUD_SCALE, ink, paper, 0);
        if let Some(target) = self.target {
            let who = if self.autosteer.is_some() { "AUTO" } else { "GPS" };
            let gps = match route {
                Some((route, _)) => format!("{who} {} - {} CELLS", target.label(), route.length()),
                None => format!("{who} {} - NO ROAD NEAR", target.label()),
            };
            let at = vec2(HUD_MARGIN, HUD_MARGIN + label_height(HUD_SCALE) + 8.0);
            label(d, at, &gps, HUD_SCALE, ink, paper, 6);
        }
        self.draw_load_label(d, &look);
        let money = format!("${}", self.goods.money);
        let money_at = vec2(Self::minimap_frame().x - HUD_MARGIN - label_width(&money, SPEED_SCALE), HUD_MARGIN);
        label(d, money_at, &money, SPEED_SCALE, ink, paper, 10);
        if let Some(paid) = self.goods.paid.filter(|paid| self.goods.tick - paid.tick < goods::steps(PAID_SHOWN)) {
            let gain = format!("+${}", paid.pay);
            let at = vec2(
                Self::minimap_frame().x - HUD_MARGIN - label_width(&gain, HUD_SCALE),
                HUD_MARGIN + label_height(SPEED_SCALE) + 8.0,
            );
            label(d, at, &gain, HUD_SCALE, ink, paper, 12);
        }
        let speed = format!("{:3.0}", self.truck.speed());
        let bottom = height - HUD_MARGIN - label_height(SPEED_SCALE);
        label(d, vec2(HUD_MARGIN, bottom), &speed, SPEED_SCALE, ink, paper, 2);
        let keys = "ARROWS Z HANDBRAKE X AUTO ENTER GPS 1-4 PALETTE 5 TRUCK 6 CAB";
        let keys_at = vec2(
            HUD_MARGIN * 1.5 + label_width(&speed, SPEED_SCALE),
            height - HUD_MARGIN - label_height(HUD_SCALE),
        );
        label(d, keys_at, keys, HUD_SCALE, ink, paper, 4);
        let on_map = route.map(|(route, line)| (route.target, line.as_slice()));
        self.city.draw_minimap(d, &look, Self::minimap_frame(), self.view(), self.truck.pos, on_map);
        self.draw_online_hud(d, &look);
    }
}

impl World {
    /// The third label at the top left: the load on the truck, its color in a
    /// dot beside it, and what it pays at the GPS's target, if that takes it.
    fn draw_load_label(&self, d: &mut DrawList, look: &Look) {
        let palette = look.palette;
        let at = vec2(HUD_MARGIN, HUD_MARGIN + (label_height(HUD_SCALE) + 8.0) * 2.0);
        let Some(load) = self.goods.cargo else {
            label(d, at, "EMPTY - LOAD AT A DF", HUD_SCALE, palette.ink, palette.ink_text, 8);
            return;
        };
        let pays = (self.target).and_then(|target| goods::pay(&self.city, &load, target, &self.tuning.loads));
        let text = match pays {
            Some(pay) => format!("LOAD {} - ${pay}", load.label()),
            None => format!("LOAD {}", load.label()),
        };
        label(d, at, &text, HUD_SCALE, palette.ink, palette.ink_text, 8);
        let height = label_height(HUD_SCALE);
        let dot = vec2(at.x + label_width(&text, HUD_SCALE) + 4.0 + height / 2.0, at.y + height / 2.0);
        d.ellipse(dot, height / 2.0, height / 2.0, palette.ink).tag("hud", 14);
        d.ellipse(dot, height / 2.0 - 4.0, height / 2.0 - 4.0, goods::load_color(look, &load))
            .tag("hud", 14);
    }
}

/// Seconds the HUD shows what the last delivery paid.
pub const PAID_SHOWN: f32 = 4.0;

/// The size of a HUD label round text of a scale: a pill, the text inside it
/// with half a glyph of room above and below and a whole one either side.
fn label_height(scale: u32) -> f32 {
    16.0 * scale as f32 + 2.0
}

fn label_width(text: &str, scale: u32) -> f32 {
    (text.len() as f32 + 2.0) * 8.0 * scale as f32
}

/// A HUD label, tagged `hud:id` for its pill and `hud:id+1` for its text.
fn label(d: &mut DrawList, pos: Vec2, text: &str, scale: u32, ink: Color, paper: Color, id: u32) {
    let height = label_height(scale);
    let pill = Rect::new(pos.x, pos.y, label_width(text, scale), height);
    d.round_rect(pill, height / 2.0, ink).tag("hud", id);
    let glyph = 8.0 * scale as f32;
    let at = pos + vec2(glyph, (height - glyph) / 2.0 + scale as f32 / 2.0);
    d.text_scaled(at, text, scale, paper).tag("hud", id + 1);
}

impl Game for World {
    const NAME: &'static str = "friendshipping";
    const TITLE: &'static str = "FriendShipping IO";

    const CANVAS_SIZE: (u32, u32) = CANVAS_SIZE;
    /// The digit keys pick the palette, so `b` is free for the auto-steer.
    const KEYS: bool = true;
    /// The window fills a screen that is not a whole multiple of the canvas
    /// (A107), and draws the frame at its own size up to [`WINDOW_DRAW_MAX`].
    const FILL_WINDOW: bool = true;
    const WINDOW_DRAW_MAX: (u32, u32) = WINDOW_DRAW_MAX;

    /// Every file in `assets/`, by its path from that folder, embedded with
    /// `include_bytes!`. A test fails on a file there that this list leaves out.
    /// The game draws the city from code; the palette is only the colors the
    /// map has on `cargo sim assets`'s sheet.
    const ASSETS: &'static [AssetFile<'static>] = &[
        AssetFile {
            name: "palette.txt",
            bytes: include_bytes!("../assets/palette.txt"),
        },
        AssetFile {
            name: "city.map",
            bytes: include_bytes!("../assets/city.map"),
        },
    ];

    type Tuning = Tuning;
    type Event = Event;
    type Frame = DrawList;

    fn new(seed: u64, tuning: Tuning) -> Self {
        World::in_city(seed, tuning, City::load())
    }

    fn step(&mut self, input: &Input, events: &mut Vec<Event>) {
        let pressed = input.newly_pressed(&self.prev_input);
        for (digit, palette) in (1..).zip(PaletteName::ALL) {
            if pressed.digit(digit) && palette != self.palette {
                self.palette = palette;
                events.push(Event::PaletteChanged { palette });
            }
        }
        if pressed.digit(5) && self.switch_vehicle(self.truck.rig.vehicle().other()) {
            events.push(Event::VehicleChanged {
                vehicle: self.truck.rig.vehicle(),
            });
        }
        if pressed.digit(6) {
            self.cab = self.cab.next();
            events.push(Event::CabChanged { cab: self.cab });
        }
        if pressed.start {
            self.target = self.next_target(self.target);
            events.push(Event::TargetChanged { target: self.target });
        }
        let takes_wheel = pressed.up || pressed.down || pressed.left || pressed.right || pressed.a;
        if pressed.b || (self.autosteer.is_some() && takes_wheel) {
            self.autosteer = if self.autosteer.is_some() { None } else { Some(Driver::default()) };
            events.push(Event::AutoSteer {
                on: self.autosteer.is_some(),
            });
        }
        let view = self.view();
        let line = self.autosteer.and_then(|_| self.lane_line(self.route().as_ref()));
        let way = self.truck_way(line.as_deref());
        self.traffic.step(&self.city, &self.truck.body(), self.truck.velocity, &way, view, &self.tuning.traffic);
        let drove = match self.autosteer {
            Some(mut driver) => {
                let (clear, car) = line.as_deref().map_or((f32::INFINITY, None), |line| self.clear_ahead(line));
                self.traffic.truck_waits_for = car;
                let input = driver.input(&self.truck, line.as_deref(), clear, &self.tuning.driver, self.tuning.driving(self.truck.rig));
                self.autosteer = Some(driver);
                input
            }
            None => {
                self.traffic.truck_waits_for = None;
                *input
            }
        };
        let solids = self.solids_near_truck();
        let cars = self.cars_near_truck();
        let tuning = self.tuning.driving(self.truck.rig);
        let from = self.truck.pos;
        let hit = truck::drive_among(&mut self.truck, &drove, tuning, &solids, &cars);
        if let Some(speed) = hit.filter(|&speed| speed >= tuning.bump_speed) {
            self.bumps += 1;
            events.push(Event::Bumped { speed });
        }
        self.skids.mark(&self.truck, drove.a, tuning);
        self.distance += (self.truck.pos - from).length();
        if self.online.is_some() {
            self.step_online();
        } else {
            self.handle_goods(events);
        }
        let follow = (self.tuning.camera.follow * DT).min(1.0);
        let target = self.camera_target();
        self.camera = self.clamp_camera(self.camera + (target - self.camera) * follow);
        self.prev_input = *input;
        self.drove = drove;
    }

    fn draw(&self, d: &mut DrawList) {
        let route = self.route().map(|route| {
            let line = route.line(self.truck.pos);
            (route, line)
        });
        self.draw_city(d, route.as_ref());
        self.draw_hud(d, route.as_ref());
    }

    /// A start the new tuning changes is applied at once, so an edit to `style`
    /// in `tuning.toml` shows; one it leaves alone keeps what the keys chose, so
    /// an edit to a color does not change the palette on screen. A new vehicle
    /// waits, as the key's does, for the truck to be slow and have room.
    fn set_tuning(&mut self, tuning: Tuning) {
        if tuning.style != self.tuning.style {
            self.style = tuning.style;
        }
        if tuning.palette != self.tuning.palette {
            self.palette = tuning.palette;
        }
        if tuning.cab != self.tuning.cab {
            self.cab = tuning.cab;
        }
        let vehicle = (tuning.vehicle != self.tuning.vehicle).then_some(tuning.vehicle);
        self.tuning = tuning;
        if let Some(vehicle) = vehicle {
            self.switch_vehicle(vehicle);
        }
    }

    fn check_invariants(&self) -> Result<(), String> {
        let truck = &self.truck;
        if !(truck.pos.x.is_finite() && truck.pos.y.is_finite()) {
            return Err(format!("the truck is at {:?}", truck.pos));
        }
        if !(truck.velocity.x.is_finite() && truck.velocity.y.is_finite()) {
            return Err(format!("the truck's velocity is {:?}", truck.velocity));
        }
        if !(-PI..=PI).contains(&truck.heading) {
            return Err(format!(
                "the truck faces {} radians, outside -pi to pi",
                truck.heading
            ));
        }
        let body = truck.body();
        if let Some(solid) = (self.solids_near_truck().into_iter()).find(|&solid| collide::way_out(&body, solid).is_some()) {
            return Err(format!(
                "the truck at ({}, {}) facing {} is inside the solid {solid:?}",
                truck.pos.x, truck.pos.y, truck.heading
            ));
        }
        let most = self.tuning.driving(truck.rig).max_speed;
        if truck.speed() > most * 1.001 {
            return Err(format!(
                "the truck goes {} pixels a second, past the most, {most}",
                truck.speed()
            ));
        }
        let rig = Rig::of(truck.rig.vehicle(), self.goods.cargo.is_some());
        if truck.rig != rig {
            return Err(format!("the truck is a {:?} where its load makes it a {rig:?}", truck.rig));
        }
        let reach = self.camera_reach();
        let camera = self.camera;
        if !(0.0..=reach.x).contains(&camera.x) || !(0.0..=reach.y).contains(&camera.y) {
            return Err(format!(
                "the camera is at ({}, {}), outside (0, 0) to ({}, {})",
                camera.x, camera.y, reach.x, reach.y
            ));
        }
        if let Some(target) = self.target
            && self.city.site(target).is_none()
        {
            return Err(format!("the GPS's target, {}, is not a site of the city", target.label()));
        }
        match &self.online {
            None => self.goods.check(&self.city)?,
            Some(online) => self.check_online(online)?,
        }
        self.traffic.check(&self.city, &truck.body())?;
        if self.skids.marks.len() > MAX_SKIDS {
            return Err(format!("{} skid marks, past the most, {MAX_SKIDS}", self.skids.marks.len()));
        }
        Ok(())
    }

    /// Top speed, a slide, a bump, a pickup's yard, a drop-off's, the GPS's
    /// target's, the first load taken and the first delivered.
    fn goals(&self, goals: &mut Goals) {
        let truck = &self.truck;
        let tuning = self.tuning.driving(truck.rig);
        goals.reach("top_speed", truck.speed() > tuning.max_speed * 0.95);
        goals.reach("slide", truck.slide() > tuning.skid_speed);
        goals.reach("bump", self.bumps > 0);
        let yard = self.in_yard().map(|site| site.kind);
        goals.reach("pickup_yard", yard == Some(SiteKind::Pickup));
        goals.reach("dropoff_yard", yard == Some(SiteKind::Dropoff));
        let target = self.in_yard().map(city::Site::id);
        goals.reach("target_yard", target.is_some() && target == self.target);
        goals.reach("first_pickup", self.goods.pickups > 0);
        goals.reach("first_delivery", self.goods.deliveries > 0);
    }
}
