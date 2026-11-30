//! The game. It is empty so far: the world clears the canvas.
//!
//! Its tuning is `tuning.toml`, its asset files go in `assets/`, and its tests are
//! in `tests/`. `cargo sim` runs it headless; `cargo play` opens its window.

use engine::prelude::*;
use serde::{Deserialize, Serialize};

/// The numbers a person tunes while watching.
///
/// `tuning.toml` is the only place the values live. It is embedded here as the
/// default, `play` watches it on disk, and `sim` replaces or overrides it per run.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Tuning {
    pub bg_color: Color,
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

/// A fact the game emits during a step. None yet.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Event {}

/// The whole state of the game.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct World {
    pub rng: Rng,
    pub tuning: Tuning,
}

impl Game for World {
    const NAME: &'static str = "friendshipping";
    const TITLE: &'static str = "FriendShipping IO";

    /// Every file in `assets/`, by its path from that folder,
    /// embedded with `include_bytes!`. A test fails on a file there that this list
    /// leaves out. None yet.
    const ASSETS: &'static [AssetFile<'static>] = &[];

    type Tuning = Tuning;
    type Event = Event;
    type Frame = DrawList;

    fn new(seed: u64, tuning: Tuning) -> Self {
        World {
            rng: Rng::new(seed),
            tuning,
        }
    }

    fn step(&mut self, _input: &Input, _events: &mut Vec<Event>) {}

    fn draw(&self, d: &mut DrawList) {
        d.clear(self.tuning.bg_color);
    }

    fn set_tuning(&mut self, tuning: Tuning) {
        self.tuning = tuning;
    }

    fn check_invariants(&self) -> Result<(), String> {
        Ok(())
    }
}
