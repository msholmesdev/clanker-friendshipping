//! `cargo ship`: the player in release, zipped for this machine and for the
//! browser in `out/ship`.

use std::process::ExitCode;

fn main() -> ExitCode {
    ship::main::<friendshipping::World>()
}
