//! `cargo play`: the engine's window for this game. It watches `tuning.toml` and the
//! files in `assets/`, and writes its sessions, autosave and dumps in `out/live`.

use std::process::ExitCode;

fn main() -> ExitCode {
    play::main_with::<friendshipping::World>(play::Defaults {
        tuning: "tuning.toml",
        assets: Some("assets"),
        out: "out/live",
    })
}
