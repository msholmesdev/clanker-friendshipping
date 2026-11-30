//! The game as a friend plays it: its window with the build's tuning and assets,
//! reading and writing no file. `cargo ship` builds it for this machine and for
//! the browser.

// A release build opens no console window on Windows.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::process::ExitCode;

fn main() -> ExitCode {
    play::player::<friendshipping::World>()
}
