//! `cargo sim`: the engine's headless simulator for this game.

use std::process::ExitCode;

fn main() -> ExitCode {
    sim::main::<friendshipping::World>()
}
