//! FriendShipping IO. So far it is build step 2 of `docs/design.md`, driving:
//! one truck on an open lot with a few blocks of buildings that stop it, and a
//! camera that follows it.
//!
//! Up is the throttle, Down the brake and then reverse, Left and Right steer,
//! `a` is the handbrake and `b` changes the palette.
//!
//! - [`palette`]: the four palettes, which `tuning.toml` holds.
//! - [`look`]: how a block, a building, a tree, a car and a truck are drawn in
//!   each style.
//! - [`truck`]: how a truck drives, its one step from an `Input`, and its skid
//!   marks.
//! - [`collide`]: a turned box against a solid rectangle.
//! - [`lot`]: the lot of step 2, what on it is solid, and the order it is drawn in.
//! - [`street`]: the street screen of step 1, the reference for the look.

pub mod collide;
pub mod look;
pub mod lot;
pub mod palette;
pub mod street;
pub mod truck;

use std::f32::consts::PI;

use engine::prelude::*;
use serde::{Deserialize, Serialize};

use look::{Look, Style};
use palette::{Family, PaletteName, Palettes};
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
    /// The truck hit a building or the lot's edge at this many pixels a second.
    Bumped { speed: f32 },
    PaletteChanged { palette: PaletteName },
}

/// The whole state of the game.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct World {
    pub rng: Rng,
    pub tuning: Tuning,
    /// The style and the palette on screen.
    pub style: Style,
    pub palette: PaletteName,
    pub truck: Truck,
    pub skids: Skids,
    /// The top-left of the view, in the lot's world.
    pub camera: Vec2,
    /// Pixels the truck has driven, and the bumps it has had.
    pub distance: f32,
    pub bumps: u32,
    /// The input of the last step, for `newly_pressed` and the brake lights.
    pub prev_input: Input,
}

impl World {
    /// The style and the palette on screen, as the draw functions take them.
    pub fn look(&self) -> Look<'_> {
        Look {
            style: self.style,
            palette: self.tuning.palettes.get(self.palette),
            goods: &self.tuning.goods,
        }
    }

    /// The farthest the view's top-left may go, so it never shows past the lot.
    pub fn camera_reach() -> Vec2 {
        let (width, height) = Self::CANVAS_SIZE;
        vec2(lot::WORLD.w - width as f32, lot::WORLD.h - height as f32)
    }

    /// Where the view wants to be: the truck in the middle, a little ahead of
    /// it, and never past the lot's edge.
    pub fn camera_target(&self) -> Vec2 {
        let (width, height) = Self::CANVAS_SIZE;
        let half = vec2(width as f32 / 2.0, height as f32 / 2.0);
        let ahead = self.truck.pos + self.truck.velocity * self.tuning.camera.look_ahead;
        clamp_camera(ahead - half)
    }

    /// Whether the truck's brake lights are on: it brakes, or the handbrake is held.
    pub fn braking(&self) -> bool {
        let input = &self.prev_input;
        let along = self.truck.along();
        input.a || (input.down && along > truck::STILL) || (input.up && along < -truck::STILL)
    }

    fn draw_lot(&self, d: &mut DrawList) {
        let look = self.look();
        let p = look.palette;
        d.camera(self.camera);
        lot::draw_ground(d, &look);
        for line in self.skids.lines() {
            if line.len() >= 2 {
                d.stroke(&line, 3.0, self.tuning.skid).tag("skid", 0);
            }
        }
        for standing in lot::standing_order(&self.truck) {
            match standing {
                lot::Standing::Building(id) => {
                    look.building(d, &lot::BUILDINGS[id], id as u32);
                }
                lot::Standing::Tree(id) => {
                    let (pos, radius) = lot::TREES[id];
                    look.tree(d, pos, radius, id as u32);
                }
                lot::Standing::Truck => {
                    let truck = &self.truck;
                    look.truck(d, truck.pos, truck.heading, PLAYER_CAB, p.dropoff, PLAYER);
                    if self.braking() {
                        self.draw_brake_lights(d);
                    }
                }
            }
        }
        // The solids and the truck's box, in the debug layer, for `--overlay`.
        for solid in lot::solids() {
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

    /// The HUD: where the game is at the top, the speed and the keys at the bottom.
    fn draw_hud(&self, d: &mut DrawList) {
        let palette = self.tuning.palettes.get(self.palette);
        let (ink, paper) = (palette.ink, palette.ink_text);
        let height = Self::CANVAS_SIZE.1 as f32;
        let title = format!("LOT - {}", palette.name);
        label(d, vec2(HUD_MARGIN, HUD_MARGIN), &title, HUD_SCALE, ink, paper, 0);
        let speed = format!("{:3.0}", self.truck.speed());
        let bottom = height - HUD_MARGIN - label_height(SPEED_SCALE);
        label(d, vec2(HUD_MARGIN, bottom), &speed, SPEED_SCALE, ink, paper, 2);
        let keys = "ARROWS DRIVE  Z HANDBRAKE  X PALETTE";
        let keys_at = vec2(
            HUD_MARGIN * 1.5 + label_width(&speed, SPEED_SCALE),
            height - HUD_MARGIN - label_height(HUD_SCALE),
        );
        label(d, keys_at, keys, HUD_SCALE, ink, paper, 4);
    }
}

/// A view's top-left held inside the lot.
fn clamp_camera(at: Vec2) -> Vec2 {
    let reach = World::camera_reach();
    vec2(at.x.clamp(0.0, reach.x), at.y.clamp(0.0, reach.y))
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
    /// The window fills a screen that is not a whole multiple of the canvas
    /// (A107), and draws the frame at its own size up to [`WINDOW_DRAW_MAX`].
    const FILL_WINDOW: bool = true;
    const WINDOW_DRAW_MAX: (u32, u32) = WINDOW_DRAW_MAX;

    /// Every file in `assets/`, by its path from that folder,
    /// embedded with `include_bytes!`. A test fails on a file there that this list
    /// leaves out. None yet: the lot is drawn from code.
    const ASSETS: &'static [AssetFile<'static>] = &[];

    type Tuning = Tuning;
    type Event = Event;
    type Frame = DrawList;

    fn new(seed: u64, tuning: Tuning) -> Self {
        let mut world = World {
            rng: Rng::new(seed),
            style: tuning.style,
            palette: tuning.palette,
            truck: Truck::parked(lot::START, 0.0),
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

    fn step(&mut self, input: &Input, events: &mut Vec<Event>) {
        let pressed = input.newly_pressed(&self.prev_input);
        if pressed.b {
            self.palette = self.palette.next();
            events.push(Event::PaletteChanged {
                palette: self.palette,
            });
        }
        let tuning = &self.tuning.truck;
        let from = self.truck.pos;
        let hit = truck::drive(&mut self.truck, input, tuning, &lot::solids());
        if let Some(speed) = hit.filter(|&speed| speed >= tuning.bump_speed) {
            self.bumps += 1;
            events.push(Event::Bumped { speed });
        }
        self.skids.mark(&self.truck, input.a, tuning);
        self.distance += (self.truck.pos - from).length();
        let follow = (self.tuning.camera.follow * DT).min(1.0);
        self.camera = clamp_camera(self.camera + (self.camera_target() - self.camera) * follow);
        self.prev_input = *input;
    }

    fn draw(&self, d: &mut DrawList) {
        self.draw_lot(d);
        self.draw_hud(d);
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
        let solids = lot::solids();
        if let Some(solid) = (solids.iter()).find(|&&solid| collide::way_out(&truck.body(), solid).is_some()) {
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
        let reach = Self::camera_reach();
        let camera = self.camera;
        if !(0.0..=reach.x).contains(&camera.x) || !(0.0..=reach.y).contains(&camera.y) {
            return Err(format!(
                "the camera is at ({}, {}), outside (0, 0) to ({}, {})",
                camera.x, camera.y, reach.x, reach.y
            ));
        }
        if self.skids.marks.len() > MAX_SKIDS {
            return Err(format!("{} skid marks, past the most, {MAX_SKIDS}", self.skids.marks.len()));
        }
        Ok(())
    }

    /// Top speed, a slide, a bump, and the dock in the lot's far corner.
    fn goals(&self, goals: &mut Goals) {
        let truck = &self.truck;
        goals.reach("top_speed", truck.speed() > self.tuning.truck.max_speed * 0.95);
        goals.reach("slide", truck.slide() > self.tuning.truck.skid_speed);
        goals.reach("bump", self.bumps > 0);
        goals.reach("dock", (truck.pos - lot::DOCK).length() < 40.0);
    }
}
