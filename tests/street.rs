//! The street screen of step 1, the reference for the look: what it draws in
//! each style and palette. The game no longer shows it; `street::draw` does.

use std::collections::BTreeSet;
use std::f32::consts::PI;

use engine::prelude::*;
use friendshipping::look::{Look, Style, round_box};
use friendshipping::palette::PaletteName;
use friendshipping::street::{self, BUILDINGS, PARKED_CARS, STREET_CARS, TREES, TRUCKS};
use friendshipping::Tuning;

/// The street in a style, as the game drew it in step 1.
fn street_in(style: Style) -> DrawList {
    let tuning = Tuning::default();
    let look = Look {
        style,
        palette: tuning.palettes.get(PaletteName::DesertNoon),
        goods: &tuning.goods,
        semi: &tuning.semi_colors,
    };
    let mut list = DrawList::new();
    list.clear(look.palette.road);
    list.camera(vec2(0.0, 40.0));
    street::draw(&mut list, &look, 0.0);
    list
}

/// The ids of the commands tagged with a kind, each once.
fn ids(list: &DrawList, kind: &str) -> BTreeSet<u32> {
    list.tagged(kind)
        .filter_map(|command| command.tag.map(|tag| tag.id))
        .collect()
}

#[test]
fn each_style_draws_every_building_tree_car_and_truck_once() {
    for style in [Style::Flat, Style::TopDown] {
        let list = street_in(style);
        let all = |count: usize| (0..count as u32).collect::<BTreeSet<u32>>();
        assert_eq!(ids(&list, "building"), all(BUILDINGS.len()), "{style:?}");
        assert_eq!(ids(&list, "tree"), all(TREES.len()), "{style:?}");
        assert_eq!(
            ids(&list, "car"),
            all(PARKED_CARS.len() + STREET_CARS.len()),
            "{style:?}"
        );
        assert_eq!(ids(&list, "truck"), all(TRUCKS.len()), "{style:?}");
        assert!(list.tagged("marker").count() >= 4, "{style:?}");
    }
}

#[test]
fn the_top_down_style_takes_more_commands_than_the_flat_one() {
    let (flat, top) = (street_in(Style::Flat), street_in(Style::TopDown));
    assert!(
        top.len() > flat.len() + 100,
        "flat {} commands, top-down {}",
        flat.len(),
        top.len()
    );
}

#[test]
fn the_four_palettes_differ_in_every_ground_color() {
    let palettes = Tuning::default().palettes;
    let all = [
        &palettes.desert_noon,
        &palettes.slate_tide,
        &palettes.twilight,
        &palettes.rose_dawn,
    ];
    for (at, a) in all.iter().enumerate() {
        for b in &all[at + 1..] {
            assert_ne!(a.name, b.name);
            assert_ne!(a.ground, b.ground, "{} and {}", a.name, b.name);
            assert_ne!(a.road, b.road, "{} and {}", a.name, b.name);
        }
        // A shadow is translucent, or it would hide the ground under it.
        assert!(!a.shadow.is_opaque(), "{} shadow", a.name);
    }
}

#[test]
fn a_rounded_box_turns_about_the_vehicle_s_middle() {
    let rect = Rect::new(-30.0, -11.0, 60.0, 22.0);
    let pos = vec2(100.0, 200.0);
    let reach = |points: &[Vec2]| {
        let xs = points.iter().map(|point| point.x);
        let ys = points.iter().map(|point| point.y);
        (
            xs.clone().fold(f32::MAX, f32::min),
            xs.fold(f32::MIN, f32::max),
            ys.clone().fold(f32::MAX, f32::min),
            ys.fold(f32::MIN, f32::max),
        )
    };
    let near = |a: f32, b: f32| (a - b).abs() < 1e-3;
    // Facing right, it spans the rect; facing down, the rect on its side.
    let (left, right, top, bottom) = reach(&round_box(pos, 0.0, rect, 4.0));
    assert!(near(left, 70.0) && near(right, 130.0) && near(top, 189.0) && near(bottom, 211.0));
    let (left, right, top, bottom) = reach(&round_box(pos, PI / 2.0, rect, 4.0));
    assert!(near(left, 89.0) && near(right, 111.0) && near(top, 170.0) && near(bottom, 230.0));
    // A radius larger than the box is held to half its short side.
    let (_, _, top, bottom) = reach(&round_box(pos, 0.0, rect, 99.0));
    assert!(near(top, 189.0) && near(bottom, 211.0));
}

#[test]
fn buildings_are_drawn_from_north_to_south_and_from_east_to_west_in_a_row() {
    let order = street::building_order();
    assert_eq!(order.len(), BUILDINGS.len());
    for pair in order.windows(2) {
        let (first, second) = (BUILDINGS[pair[0]].rect, BUILDINGS[pair[1]].rect);
        assert!(
            first.bottom() < second.bottom()
                || (first.bottom() == second.bottom() && first.x > second.x),
            "building {} is drawn before {}",
            pair[0],
            pair[1]
        );
    }
}

#[test]
fn no_two_buildings_stand_on_the_same_ground() {
    for (at, a) in BUILDINGS.iter().enumerate() {
        for (other, b) in BUILDINGS.iter().enumerate().skip(at + 1) {
            assert!(
                !a.rect.overlaps(b.rect),
                "buildings {at} and {other} overlap"
            );
        }
    }
}

#[test]
fn a_window_draws_the_street_at_its_own_size_in_both_styles() {
    for style in [Style::Flat, Style::TopDown] {
        let list = street_in(style);
        let blocks = list.first_unscaled().map(|command| format!("{command:?}"));
        assert_eq!(blocks, None, "{style:?}");
    }
}
