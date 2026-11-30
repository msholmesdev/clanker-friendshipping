//! The lot of step 2: where things stand on it, the view that follows the
//! truck, what is drawn and in what order, the palettes and the tuning.

use std::collections::BTreeSet;

use engine::prelude::*;
use engine::window_quarters;
use friendshipping::look::{Style, grow};
use friendshipping::lot::{self, BLOCKS, BUILDINGS, DOCK, EDGE, ISLANDS, START, Standing, TREES, WORLD};
use friendshipping::palette::PaletteName;
use friendshipping::truck::{HALF, Truck};
use friendshipping::{Event, PLAYER, Tuning, World};

fn start_in(style: Style, palette: PaletteName) -> Tuning {
    Tuning {
        style,
        palette,
        ..Tuning::default()
    }
}

/// The world after a script, and the events of the run with their frames.
fn after(tuning: Tuning, script: &str) -> (World, Vec<(u64, Event)>) {
    let script = Script::parse_inline(script).expect("a valid inline script");
    let run = Run::<World>::new(1, tuning, script);
    let mut runner = run.runner();
    runner.run_to(run.end());
    let events = runner
        .events()
        .iter()
        .map(|event| (event.frame, event.event.clone()))
        .collect();
    (runner.into_state(), events)
}

fn drawn(world: &World) -> DrawList {
    let mut list = DrawList::new();
    world.draw(&mut list);
    list
}

fn ids(list: &DrawList, kind: &str) -> BTreeSet<u32> {
    list.tagged(kind)
        .filter_map(|command| command.tag.map(|tag| tag.id))
        .collect()
}

#[test]
fn the_tuning_file_starts_in_the_style_the_owner_chose() {
    assert_eq!(Tuning::default().style, Style::TopDown);
}

#[test]
fn the_game_starts_as_the_tuning_says_with_the_truck_parked_in_view() {
    let world = World::new(1, start_in(Style::Flat, PaletteName::Twilight));
    assert_eq!(world.style, Style::Flat);
    assert_eq!(world.palette, PaletteName::Twilight);
    assert_eq!(world.truck, Truck::parked(START, 0.0));
    assert_eq!(world.camera, world.camera_target());
    assert_eq!(world.camera, START - vec2(640.0, 360.0));
}

#[test]
fn every_building_stands_on_a_block_inside_the_lot_and_apart_from_the_others() {
    let inner = grow(WORLD, -EDGE);
    for (id, building) in BUILDINGS.iter().enumerate() {
        let rect = building.rect;
        assert!(BLOCKS.iter().any(|block| block.contains_rect(rect)), "building {id} is on no block");
        assert!(inner.contains_rect(rect), "building {id} is outside the lot");
        for (other, b) in BUILDINGS.iter().enumerate().skip(id + 1) {
            assert!(!rect.overlaps(b.rect), "buildings {id} and {other} overlap");
        }
    }
}

#[test]
fn the_start_the_dock_the_islands_and_the_trees_are_clear_of_the_solids() {
    let solids = lot::solids();
    for heading in [0.0, 1.0, 2.0, -1.5] {
        assert!(!Truck::parked(START, heading).inside_any(&solids), "start at {heading}");
        assert!(!Truck::parked(DOCK, heading).inside_any(&solids), "dock at {heading}");
    }
    for island in ISLANDS {
        assert!(!solids.iter().any(|solid| solid.overlaps(island)), "{island:?}");
    }
    for (id, (pos, radius)) in TREES.iter().enumerate() {
        assert!(ISLANDS.iter().any(|island| island.contains_rect(Rect::centered(*pos, *radius, *radius))), "tree {id}");
    }
}

#[test]
fn each_style_draws_every_building_and_tree_once_and_the_truck() {
    for style in [Style::Flat, Style::TopDown] {
        let list = drawn(&World::new(1, start_in(style, PaletteName::DesertNoon)));
        let all = |count: usize| (0..count as u32).collect::<BTreeSet<u32>>();
        assert_eq!(ids(&list, "building"), all(BUILDINGS.len()), "{style:?}");
        assert_eq!(ids(&list, "tree"), all(TREES.len()), "{style:?}");
        assert_eq!(ids(&list, "truck"), BTreeSet::from([PLAYER]), "{style:?}");
        assert!(list.tagged("marker").count() >= 4, "{style:?} dock");
        assert!(list.tagged("hud").count() >= 6, "{style:?}");
        assert_eq!(list.tagged("skid").count(), 0, "{style:?}");
        assert_eq!(list.tagged("brake_light").count(), 0, "{style:?}");
    }
}

#[test]
fn skid_marks_and_brake_lights_are_drawn_when_the_truck_slides_and_brakes() {
    let tuning = start_in(Style::TopDown, PaletteName::DesertNoon);
    let (world, _) = after(tuning.clone(), "up:150 up+right+a:30");
    let list = drawn(&world);
    assert!(list.tagged("skid").count() >= 2, "a line for each rear wheel");
    assert_eq!(list.tagged("brake_light").count(), 2, "the handbrake is held");
    let (world, _) = after(tuning.clone(), "up:150 down:5");
    assert_eq!(drawn(&world).tagged("brake_light").count(), 2, "braking");
    let (world, _) = after(tuning, "up:150");
    assert_eq!(drawn(&world).tagged("brake_light").count(), 0, "driving");
}

#[test]
fn the_truck_is_drawn_behind_a_building_south_of_it_and_in_front_of_one_north() {
    let building = BUILDINGS[6].rect;
    let order = |pos: Vec2| {
        let order = lot::standing_order(&Truck::parked(pos, 0.0));
        let at = |standing| order.iter().position(|&s| s == standing).expect("drawn");
        (at(Standing::Truck), at(Standing::Building(6)))
    };
    let north = vec2(building.x + 70.0, building.y - HALF.y - 2.0);
    let (truck, behind) = order(north);
    assert!(truck < behind, "north of it, the truck is drawn first");
    let south = vec2(building.x + 70.0, building.bottom() + HALF.y + 2.0);
    let (truck, behind) = order(south);
    assert!(truck > behind, "south of it, the truck is drawn last");
}

#[test]
fn the_view_follows_the_truck_and_keeps_it_on_screen() {
    let script = "up:200 up+right:60 up:150 up+left:90 up:120 down:120 up+a+right:60 up:200";
    let parsed = Script::parse_inline(script).expect("a valid inline script");
    let mut world = World::new(1, Tuning::default());
    let start = world.camera;
    let (width, height) = World::CANVAS_SIZE;
    for frame in 0..parsed.len() {
        world.step(&parsed.input_at(frame), &mut Vec::new());
        world.check_invariants().expect("a world in range");
        // The whole truck is on screen, even where the view stops at the lot's
        // edge, give or take the view's easing toward it: under a pixel.
        let bounds = world.truck.body().bounds();
        let screen = grow(Rect::new(world.camera.x, world.camera.y, width as f32, height as f32), 2.0);
        assert!(screen.contains_rect(bounds), "step {}: the truck {bounds:?}, the screen {screen:?}", frame + 1);
    }
    assert!((world.camera - start).length() > 300.0, "the view moved {:?}", world.camera - start);
}

#[test]
fn the_view_stops_at_the_lot_s_edge() {
    let (world, _) = after(Tuning::default(), "up:420");
    // The truck drove into the east edge; the view shows the lot up to it.
    assert!(world.truck.pos.x > WORLD.right() - 60.0, "{:?}", world.truck.pos);
    let reach = World::camera_reach().x;
    assert!((reach - 0.01..=reach).contains(&world.camera.x), "{} of {reach}", world.camera.x);
}

#[test]
fn b_goes_round_the_four_palettes_and_each_colors_the_lot() {
    let tuning = start_in(Style::TopDown, PaletteName::DesertNoon);
    let order = [
        PaletteName::DesertNoon,
        PaletteName::SlateTide,
        PaletteName::Twilight,
        PaletteName::RoseDawn,
        PaletteName::DesertNoon,
    ];
    for (presses, name) in order.into_iter().enumerate() {
        let (world, events) = after(tuning.clone(), &"b wait ".repeat(presses));
        assert_eq!(world.palette, name, "after {presses} presses");
        assert_eq!(events.len(), presses);
        let palette = world.tuning.palettes.get(name);
        // (40, 200) on screen is the lot's asphalt, between a block and the bays.
        assert_eq!(render(&world, Overlay::Off).pixel(40, 200), palette.lot, "{name:?}");
    }
}

#[test]
fn a_new_tuning_changes_the_palette_only_when_its_start_changed() {
    let tuning = start_in(Style::TopDown, PaletteName::DesertNoon);
    let (mut world, _) = after(tuning.clone(), "b");
    assert_eq!(world.palette, PaletteName::SlateTide);

    // An edit to a color keeps what the button chose.
    let mut recolored = tuning.clone();
    recolored.palettes.slate_tide.lot = Color::hex(0x10_20_30);
    world.set_tuning(recolored.clone());
    assert_eq!(world.palette, PaletteName::SlateTide);
    assert_eq!(render(&world, Overlay::Off).pixel(40, 200), Color::hex(0x10_20_30));

    // An edit to a start is applied.
    world.set_tuning(Tuning {
        palette: PaletteName::RoseDawn,
        style: Style::Flat,
        ..recolored
    });
    assert_eq!(world.palette, PaletteName::RoseDawn);
    assert_eq!(world.style, Style::Flat);
}

#[test]
fn a_window_draws_every_frame_at_its_own_size() {
    const { assert!(World::FILL_WINDOW) };
    assert_eq!(World::WINDOW_DRAW_MAX, (1920, 1080));
    // 1.5 on a screen of 1920×1080, and no more on a larger one.
    let quarters = |window| window_quarters(World::CANVAS_SIZE, window, World::WINDOW_DRAW_MAX);
    assert_eq!(quarters((1920, 1080)), 6);
    assert_eq!(quarters((1600, 900)), 5);
    assert_eq!(quarters((2560, 1440)), 6);
    // One command that does not scale and the window shows the canvas enlarged,
    // with no error, so frames with skid marks and brake lights are checked.
    for style in [Style::Flat, Style::TopDown] {
        let tuning = start_in(style, PaletteName::SlateTide);
        let (world, _) = after(tuning, "up:150 up+right+a:30");
        let list = drawn(&world);
        let blocks = list.first_unscaled().map(|command| format!("{command:?}"));
        assert_eq!(blocks, None, "{style:?}");
        assert!(list.scaled(6).is_some(), "{style:?}");
    }
}

#[test]
fn every_style_and_palette_passes_the_per_step_checks() {
    for style in [Style::Flat, Style::TopDown] {
        for palette in [
            PaletteName::DesertNoon,
            PaletteName::SlateTide,
            PaletteName::Twilight,
            PaletteName::RoseDawn,
        ] {
            let script = Script::parse_inline("up:60 up+right:20 b up+a+left:20 down:30")
                .expect("a valid inline script");
            let run = Run::<World>::new(1, start_in(style, palette), script);
            if let Err(error) = check_determinism(&run) {
                panic!("{style:?} {palette:?}: {error:?}");
            }
        }
    }
}
