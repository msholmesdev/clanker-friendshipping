//! Cities made by hand for a test, with the keys of `assets/city.map`.

#![allow(dead_code)]

use engine::assets::Assets;
use engine::prelude::*;
use friendshipping::city::City;

/// The kinds of `assets/city.map`, with the same keys, drawn as nothing, and
/// `S` for the start on the road.
const KINDS: &str = "\
kind road
kind ground
kind park
kind tree
kind water solid
kind lot
kind terracotta solid
kind sand solid
kind teal solid
kind lilac solid
kind warehouse solid
kind pickup
kind dropoff
tile road .
tile ground .
tile park .
tile tree .
tile water .
tile lot .
tile terracotta .
tile sand .
tile teal .
tile lilac .
tile warehouse .
tile pickup .
tile dropoff .
";

const LEGEND: &str = "\
legend . = road
legend S = road + start
legend , = ground
legend \" = park
legend t = tree
legend ~ = water
legend = = lot
legend a = terracotta
legend b = sand
legend c = teal
legend d = lilac
legend W = warehouse
legend p = pickup
legend r = dropoff
";

/// A map of these rows, or what is wrong with it.
pub fn map(rows: &[String]) -> Map {
    let text = format!("{KINDS}\nmap test\ncell 2 2\n{LEGEND}{}\n", rows.join("\n"));
    let files = [AssetFile {
        name: "test.map",
        bytes: text.as_bytes(),
    }];
    match Assets::load(&files) {
        Ok(assets) => assets.map("test").expect("the map `test`").clone(),
        Err(errors) => panic!("the test map:\n{errors}"),
    }
}

/// A city of these rows.
pub fn city(rows: &[String]) -> City {
    match City::new(map(rows)) {
        Ok(city) => city,
        Err(error) => panic!("the test city: {error}"),
    }
}

/// An open lot of 40 by 25 cells, 2560 by 1600 pixels as the lot of step 2
/// was, all road, with one building of 3 by 3 cells at column 23, row 14, its
/// footprint (1494, 918) to (1642, 1066), and the start at the middle of cell
/// 18, 12: (1184, 800).
pub fn open_lot() -> City {
    let rows: Vec<String> = (0..25)
        .map(|row| {
            (0..40)
                .map(|col| match (col, row) {
                    (18, 12) => 'S',
                    (23..=25, 14..=16) => 'c',
                    _ => '.',
                })
                .collect()
        })
        .collect();
    city(&rows)
}
