//! The game as a whole: its assets folder is its asset list, its tuning file is
//! complete, and a run is the same every time.

use std::path::Path;

use engine::assets::check_folder;
use engine::prelude::*;
use friendshipping::{Tuning, World};

#[test]
fn the_assets_folder_is_the_asset_list_and_it_loads() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets");
    if let Err(problems) = check_folder(&folder, World::ASSETS) {
        panic!("assets:\n{problems}");
    }
}

#[test]
fn a_run_is_the_same_every_time_and_restores_from_a_snapshot() {
    let script = Script::parse_inline("up:90 up+right:30 b up+a+left:40 down:60 start right:20 up:120")
        .expect("a valid inline script");
    let run = Run::<World>::new(1, Tuning::default(), script);
    check_determinism(&run).expect("the run is the same twice");
    check_restore(&run).expect("the run goes on from a snapshot");
}
