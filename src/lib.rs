//! FriendShipping IO. So far it is build step 4 of `docs/design.md`, routes:
//! one truck drives through a city read from `assets/city.map`, whose
//! buildings stop it, a camera follows it, a minimap shows the whole city, and
//! a GPS line shows the way along the road to the site the player picks.
//!
//! Up is the throttle, Down the brake and then reverse, Left and Right steer,
//! `a` is the handbrake, `b` turns the auto-steer on and off, `start` picks
//! the GPS's target, and the digit keys 1 to 4 pick the palette.
//!
//! - [`palette`]: the four palettes, which `tuning.toml` holds.
//! - [`look`]: how a block, a building, a tree, a car and a truck are drawn in
//!   each style.
//! - [`truck`]: how a truck drives, its one step from an `Input`, and its skid
//!   marks.
//! - [`collide`]: a turned box against a solid rectangle.
//! - [`city`]: the city from its map: blocks, buildings, parks, sites, roads
//!   and their lines, what is solid, each site's distance field, and the
//!   minimap.
//! - [`route`]: the way along the road to a site, its length, and the GPS line.
//! - [`street`]: the street screen of step 1, the reference for the look.

pub mod city;
pub mod collide;
pub mod driver;
pub mod look;
pub mod palette;
pub mod route;
pub mod street;
pub mod truck;

use std::f32::consts::PI;

use engine::prelude::*;
use serde::{Deserialize, Serialize};

use city::{City, MINIMAP, MINIMAP_ROOM, SiteId, SiteKind, site_color};
use look::{Look, Style};
use driver::{Driver, DriverTuning};
use palette::{Family, PaletteName, Palettes};
use route::Route;
use truck::{MAX_SKIDS, Skids, Truck, TruckTuning};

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

/// The player's truck: its cab's family, and its id in the draw list.
pub const PLAYER_CAB: Family = Family::Terracotta;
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
    /// The style and the palette the game starts with.
    pub style: Style,
    pub palette: PaletteName,
    /// The goods and route colors, the same in every palette.
    pub goods: [Color; 6],
    /// The lights at the back of a truck that brakes.
    pub brake_light: Color,
    /// Skid marks on the ground.
    pub skid: Color,
    pub truck: TruckTuning,
    pub driver: DriverTuning,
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
    /// The GPS shows the way to this site now, or to none.
    TargetChanged { target: Option<SiteId> },
    /// The auto-steer took the wheel, or gave it back.
    AutoSteer { on: bool },
}

/// What stands up from the ground, in the order it is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Standing {
    Building(usize),
    Tree(usize),
    Truck,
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
    pub skids: Skids,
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
}

impl World {
    /// A world in a city other than the game's, its truck parked at the city's
    /// start facing east, the GPS on its first pickup: for a test on a map of
    /// its own.
    pub fn in_city(seed: u64, tuning: Tuning, city: City) -> World {
        let mut world = World {
            target: city.site_ids().first().copied(),
            autosteer: None,
            drove: Input::NONE,
            rng: Rng::new(seed),
            style: tuning.style,
            palette: tuning.palette,
            truck: Truck::parked(city.start, 0.0),
            city,
            skids: Skids::default(),
            camera: Vec2::ZERO,
            distance: 0.0,
            bumps: 0,
            prev_input: Input::NONE,
            tuning,
        };
        world.camera = world.camera_target();
        world
    }

    /// The style and the palette on screen, as the draw functions take them.
    pub fn look(&self) -> Look<'_> {
        Look {
            style: self.style,
            palette: self.tuning.palettes.get(self.palette),
            goods: &self.tuning.goods,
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

    /// The site whose yard the truck's middle is in, if any.
    pub fn in_yard(&self) -> Option<&city::Site> {
        self.city.sites.iter().find(|site| site.yard.contains(self.truck.pos))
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
                Standing::Truck => {
                    let truck = &self.truck;
                    look.truck(d, truck.pos, truck.heading, PLAYER_CAB, p.dropoff, PLAYER);
                    if self.braking() {
                        self.draw_brake_lights(d);
                    }
                }
            }
        }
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
        let back = truck.pos - forward * (truck::HALF.x - 1.5);
        for out in [-1.0, 1.0] {
            let at = back + side * (out * (truck::HALF.y - 3.0));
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
            Some(site) => format!("{} - {}", site.label(), palette.name),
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
        let speed = format!("{:3.0}", self.truck.speed());
        let bottom = height - HUD_MARGIN - label_height(SPEED_SCALE);
        label(d, vec2(HUD_MARGIN, bottom), &speed, SPEED_SCALE, ink, paper, 2);
        let keys = "ARROWS DRIVE  Z HANDBRAKE  X AUTO  ENTER GPS  1-4 PALETTE";
        let keys_at = vec2(
            HUD_MARGIN * 1.5 + label_width(&speed, SPEED_SCALE),
            height - HUD_MARGIN - label_height(HUD_SCALE),
        );
        label(d, keys_at, keys, HUD_SCALE, ink, paper, 4);
        let on_map = route.map(|(route, line)| (route.target, line.as_slice()));
        self.city.draw_minimap(d, &look, Self::minimap_frame(), self.view(), self.truck.pos, on_map);
    }
}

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
        let drove = match self.autosteer {
            Some(mut driver) => {
                let route = self.route();
                let input = driver.input(&self.truck, route.as_ref(), &self.tuning.driver, &self.tuning.truck);
                self.autosteer = Some(driver);
                input
            }
            None => *input,
        };
        let solids = self.solids_near_truck();
        let tuning = &self.tuning.truck;
        let from = self.truck.pos;
        let hit = truck::drive(&mut self.truck, &drove, tuning, &solids);
        if let Some(speed) = hit.filter(|&speed| speed >= tuning.bump_speed) {
            self.bumps += 1;
            events.push(Event::Bumped { speed });
        }
        self.skids.mark(&self.truck, drove.a, tuning);
        self.distance += (self.truck.pos - from).length();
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
    /// an edit to a color does not change the palette on screen.
    fn set_tuning(&mut self, tuning: Tuning) {
        if tuning.style != self.tuning.style {
            self.style = tuning.style;
        }
        if tuning.palette != self.tuning.palette {
            self.palette = tuning.palette;
        }
        self.tuning = tuning;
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
        let most = self.tuning.truck.max_speed;
        if truck.speed() > most * 1.001 {
            return Err(format!(
                "the truck goes {} pixels a second, past the most, {most}",
                truck.speed()
            ));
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
        if self.skids.marks.len() > MAX_SKIDS {
            return Err(format!("{} skid marks, past the most, {MAX_SKIDS}", self.skids.marks.len()));
        }
        Ok(())
    }

    /// Top speed, a slide, a bump, a pickup's yard, a drop-off's, and the
    /// GPS's target's.
    fn goals(&self, goals: &mut Goals) {
        let truck = &self.truck;
        goals.reach("top_speed", truck.speed() > self.tuning.truck.max_speed * 0.95);
        goals.reach("slide", truck.slide() > self.tuning.truck.skid_speed);
        goals.reach("bump", self.bumps > 0);
        let yard = self.in_yard().map(|site| site.kind);
        goals.reach("pickup_yard", yard == Some(SiteKind::Pickup));
        goals.reach("dropoff_yard", yard == Some(SiteKind::Dropoff));
        let target = self.in_yard().map(city::Site::id);
        goals.reach("target_yard", target.is_some() && target == self.target);
    }
}
