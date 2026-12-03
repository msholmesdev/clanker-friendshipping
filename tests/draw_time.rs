//! How long a frame takes to draw: the city the game shows, and the step-1
//! street drawn 1 to 8 times over for a frame with more on it. It asserts
//! nothing and is ignored by `cargo test`, since a time depends on the machine.
//! Run it in a release build and read what it prints:
//!
//! `cargo test --release --test draw_time -- --ignored --nocapture`

// A measurement reads a clock, which game code never does.
#![allow(clippy::disallowed_types)]

use std::time::Instant;

use engine::assets::Assets;
use engine::prelude::*;
use engine::{scaled_size, window_quarters};
use friendshipping::look::{Look, Style};
use friendshipping::palette::PaletteName;
use friendshipping::street::{self, BUILDINGS, PARKED_CARS, STREET_CARS, TREES, TRUCKS};
use friendshipping::{Tuning, World};

/// How many times each frame is drawn; the time given is the middle one.
const RUNS: usize = 31;

/// The street's view: the middle 720 of its 800 rows.
const STREET_VIEW: Vec2 = vec2(0.0, 40.0);

/// The windows a frame is measured in, beside the canvas's own size.
const WINDOWS: [(u32, u32); 3] = [(1600, 900), (1920, 1080), (2560, 1440)];

/// The middle time of [`RUNS`] calls, in milliseconds.
fn median_ms(mut work: impl FnMut()) -> f64 {
    let mut times: Vec<f64> = (0..RUNS)
        .map(|_| {
            let began = Instant::now();
            work();
            began.elapsed().as_secs_f64() * 1000.0
        })
        .collect();
    times.sort_by(f64::total_cmp);
    times[RUNS / 2]
}

fn assets() -> &'static Assets {
    match Assets::of::<World>() {
        Ok(assets) => assets,
        Err(errors) => panic!("assets:\n{errors}"),
    }
}

/// The time to turn a list into pixels on the game's canvas.
fn raster_ms(list: &DrawList) -> f64 {
    raster_ms_at(list, World::CANVAS_SIZE)
}

/// The time to turn a list into pixels on a frame of `size`.
fn raster_ms_at(list: &DrawList, size: (u32, u32)) -> f64 {
    let assets = assets();
    median_ms(|| {
        let frame = rasterize_at(list, assets, size, Overlay::Off);
        std::hint::black_box(frame);
    })
}

/// The step-1 street in a style, drawn `load` times over.
fn street_frame(style: Style, load: u32) -> DrawList {
    let tuning = Tuning::default();
    let look = Look {
        style,
        palette: tuning.palettes.get(PaletteName::DesertNoon),
        goods: &tuning.goods,
        semi: &tuning.semi_colors,
    };
    let mut list = DrawList::new();
    list.clear(look.palette.road);
    list.camera(STREET_VIEW);
    for _ in 0..load {
        street::draw(&mut list, &look, 0.0);
    }
    list
}

/// The city in a style, as the game draws it after a slide with the handbrake,
/// so with skid marks and brake lights.
fn city_frame(style: Style) -> DrawList {
    let mut list = DrawList::new();
    city_world(style).draw(&mut list);
    list
}

fn city_world(style: Style) -> World {
    let tuning = Tuning {
        style,
        ..Tuning::default()
    };
    let script = Script::parse_inline("up:100 up+right+a:20").expect("a valid inline script");
    let mut world = World::new(1, tuning);
    for frame in 0..script.len() {
        world.step(&script.input_at(frame), &mut Vec::new());
    }
    world
}

/// Every frame measured: its name and its list.
fn frames() -> Vec<(String, DrawList)> {
    let mut frames = Vec::new();
    for style in [Style::Flat, Style::TopDown] {
        frames.push((format!("{} city", style.label()), city_frame(style)));
        for load in [1, 2, 4, 8] {
            let name = format!("{} street x{load}", style.label());
            frames.push((name, street_frame(style, load)));
        }
    }
    frames
}

#[test]
#[ignore = "a measurement: run it in release with --ignored --nocapture"]
fn the_time_to_draw_a_frame() {
    println!("the middle of {RUNS} frames, on a canvas of {:?}", World::CANVAS_SIZE);
    println!("{:<22} {:>9} {:>9}", "frame", "commands", "pixels ms");
    for (name, list) in frames() {
        println!("{:<22} {:>9} {:>9.2}", name, list.len(), raster_ms(&list));
    }
}

#[test]
#[ignore = "a measurement: run it in release with --ignored --nocapture"]
fn the_time_to_step_the_city_and_make_its_list() {
    println!("the middle of {RUNS} frames: a step, and the draw list the city makes");
    for style in [Style::Flat, Style::TopDown] {
        let world = city_world(style);
        let input = Input {
            up: true,
            ..Input::NONE
        };
        let step_ms = median_ms(|| {
            let mut world = world.clone();
            world.step(&input, &mut Vec::new());
            std::hint::black_box(world);
        });
        let clone_ms = median_ms(|| {
            std::hint::black_box(world.clone());
        });
        let list_ms = median_ms(|| {
            let mut list = DrawList::new();
            world.draw(&mut list);
            std::hint::black_box(list);
        });
        println!(
            "{:<10} step {:.3} ms (with a clone of the world, {:.3} ms), list {:.3} ms",
            style.label(),
            step_ms,
            clone_ms,
            list_ms
        );
    }
}

#[test]
#[ignore = "a measurement: run it in release with --ignored --nocapture"]
fn the_time_to_draw_a_frame_at_a_window_s_size() {
    println!("the middle of {RUNS} frames, the list scaled to each window (A108)");
    println!(
        "{:<22} {:>11} {:>6} {:>9} {:>9}",
        "frame", "window", "scale", "scale ms", "pixels ms"
    );
    for (name, list) in frames() {
        for window in WINDOWS {
            let quarters = window_quarters(World::CANVAS_SIZE, window, World::WINDOW_DRAW_MAX);
            let size = scaled_size(World::CANVAS_SIZE, quarters);
            let scaled = list.scaled(quarters).expect("every command of the frame scales");
            let scale_ms = median_ms(|| {
                std::hint::black_box(list.scaled(quarters));
            });
            println!(
                "{:<22} {:>11} {:>6.2} {:>9.2} {:>9.2}",
                name,
                format!("{}x{}", window.0, window.1),
                quarters as f32 / 4.0,
                scale_ms,
                raster_ms_at(&scaled, size)
            );
        }
    }
}

#[test]
#[ignore = "a measurement: run it in release with --ignored --nocapture"]
fn the_time_each_part_of_the_street_takes() {
    let tuning = Tuning::default();
    let palette = tuning.palettes.get(PaletteName::DesertNoon);
    let mut clear = DrawList::new();
    clear.clear(palette.road);
    let clear_ms = raster_ms(&clear);
    // The same pixels as a clear, filled as a plain rect and as a vector shape.
    let (width, height) = World::CANVAS_SIZE;
    let canvas = Rect::new(0.0, 0.0, width as f32, height as f32);
    let mut vector = DrawList::new();
    vector.round_rect(canvas, 0.0, palette.road);
    let mut plain = DrawList::new();
    plain.rect(canvas, palette.road);
    println!(
        "the canvas filled: clear {clear_ms:.2} ms, d.rect {:.2} ms, d.round_rect {:.2} ms",
        raster_ms(&plain),
        raster_ms(&vector)
    );
    println!("each part below is its time over the clear's");
    println!("{:<10} {:<22} {:>9} {:>9}", "style", "part", "commands", "pixels ms");
    for style in [Style::Flat, Style::TopDown] {
        let look = Look {
            style,
            palette,
            goods: &tuning.goods,
            semi: &tuning.semi_colors,
        };
        let part = |name: &str, draw: &dyn Fn(&mut DrawList)| {
            let mut list = DrawList::new();
            list.clear(palette.road);
            list.camera(STREET_VIEW);
            draw(&mut list);
            println!(
                "{:<10} {:<22} {:>9} {:>9.2}",
                style.label(),
                name,
                list.len() - 2,
                raster_ms(&list) - clear_ms
            );
        };
        part("blocks and park", &|d| {
            for ground in street::BLOCKS {
                look.block(d, ground);
            }
            look.park(d, street::PARK, street::POND, &street::PARK_PATH);
            for lot in street::LOTS {
                look.lot(d, lot);
            }
        });
        part("21 buildings", &|d| {
            for id in street::building_order() {
                look.building(d, &BUILDINGS[id], id as u32);
            }
        });
        part("27 trees", &|d| {
            for (id, (pos, radius)) in TREES.into_iter().enumerate() {
                look.tree(d, pos, radius, id as u32);
            }
        });
        part("15 cars", &|d| {
            let cars = PARKED_CARS.into_iter().chain(STREET_CARS);
            for (id, (pos, turns, family)) in cars.enumerate() {
                look.car(d, pos, street::quarter_turns(turns), family, id as u32);
            }
        });
        part("6 trucks", &|d| {
            for (id, (pos, turns, cab, _)) in TRUCKS.into_iter().enumerate() {
                let heading = street::quarter_turns(turns);
                look.truck(d, pos, heading, cab, Some(palette.dropoff), id as u32);
            }
        });
        part("6 trucks, turned 0.5", &|d| {
            for (id, (pos, _, cab, _)) in TRUCKS.into_iter().enumerate() {
                look.truck(d, pos, 0.5, cab, Some(palette.dropoff), id as u32);
            }
        });
        part("the whole street", &|d| street::draw(d, &look, 0.0));
    }
}
