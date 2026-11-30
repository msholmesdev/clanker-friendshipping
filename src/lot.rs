//! The lot of build step 2: open asphalt to drive on, two and a half screens
//! wide, with six blocks of buildings that stop a truck, three grass islands
//! with trees, and painted lines that show how fast the ground goes by.
//! Buildings are solid and nothing else is. Step 3 takes its place with a city
//! read from a map.

use engine::prelude::*;

use crate::look::{Building, CURB, Look, Roof, grow};
use crate::palette::Family::{Lilac, Sand, Teal, Terracotta};
use crate::street::LOT_MARK_ALPHA;
use crate::truck::Truck;

/// The lot, in world pixels.
pub const WORLD: Rect = Rect::new(0.0, 0.0, 2560.0, 1600.0);

/// The sidewalk round the lot's edge, inside it, which a truck may drive on up
/// to the wall.
pub const EDGE: f32 = 24.0;

/// How thick the walls outside the lot are: thicker than a step's move.
const WALL: f32 = 1000.0;

/// What stops a truck at the lot's edge: four walls just outside it.
pub const WALLS: [Rect; 4] = [
    Rect::new(-WALL, -WALL, WORLD.w + WALL * 2.0, WALL),
    Rect::new(-WALL, WORLD.h, WORLD.w + WALL * 2.0, WALL),
    Rect::new(-WALL, 0.0, WALL, WORLD.h),
    Rect::new(WORLD.w, 0.0, WALL, WORLD.h),
];

/// Where the player's truck starts, facing right, in the open.
pub const START: Vec2 = vec2(1180.0, 820.0);

const fn building(x: f32, y: f32, w: f32, h: f32, height: f32, family: crate::palette::Family, roof: Roof) -> Building {
    Building {
        rect: Rect::new(x, y, w, h),
        height,
        family,
        roof,
    }
}

/// The buildings, each solid on its footprint. B6 stands alone in the middle,
/// to drive round.
pub const BUILDINGS: [Building; 9] = [
    building(360.0, 300.0, 200.0, 130.0, 12.0, Teal, Roof::Inset),
    building(600.0, 320.0, 120.0, 110.0, 8.0, Terracotta, Roof::Unit),
    building(1180.0, 220.0, 260.0, 150.0, 14.0, Lilac, Roof::Inset),
    building(1900.0, 300.0, 160.0, 220.0, 10.0, Sand, Roof::Unit),
    building(2140.0, 300.0, 140.0, 120.0, 6.0, Terracotta, Roof::Plain),
    building(560.0, 1000.0, 240.0, 160.0, 10.0, Sand, Roof::Inset),
    building(1500.0, 900.0, 140.0, 140.0, 12.0, Terracotta, Roof::Unit),
    building(840.0, 1040.0, 110.0, 120.0, 7.0, Teal, Roof::Unit),
    building(1960.0, 1060.0, 280.0, 180.0, 9.0, Lilac, Roof::Inset),
];

/// The ground of each block, under its buildings. Its sidewalk reaches
/// [`SIDEWALK`] past it, and is driven on.
pub const BLOCKS: [Rect; 6] = [
    Rect::new(342.0, 282.0, 396.0, 166.0),
    Rect::new(1162.0, 202.0, 296.0, 186.0),
    Rect::new(1882.0, 282.0, 416.0, 256.0),
    Rect::new(542.0, 982.0, 426.0, 196.0),
    Rect::new(1482.0, 882.0, 176.0, 176.0),
    Rect::new(1942.0, 1042.0, 316.0, 216.0),
];

/// Grass, driven on.
pub const ISLANDS: [Rect; 3] = [
    Rect::new(1000.0, 600.0, 300.0, 140.0),
    Rect::new(160.0, 960.0, 220.0, 320.0),
    Rect::new(2180.0, 600.0, 240.0, 150.0),
];

/// The trees on the islands: where each foot is, and its crown's radius.
pub const TREES: [(Vec2, f32); 12] = [
    (vec2(1040.0, 650.0), 14.0),
    (vec2(1100.0, 705.0), 12.0),
    (vec2(1180.0, 640.0), 16.0),
    (vec2(1250.0, 695.0), 13.0),
    (vec2(210.0, 1010.0), 16.0),
    (vec2(300.0, 1060.0), 13.0),
    (vec2(230.0, 1140.0), 15.0),
    (vec2(320.0, 1200.0), 12.0),
    (vec2(260.0, 1250.0), 14.0),
    (vec2(2230.0, 650.0), 15.0),
    (vec2(2320.0, 705.0), 13.0),
    (vec2(2380.0, 640.0), 12.0),
];

/// Rows of parking bays: the top-left of the first line, and how many lines.
/// Each line is 3 by 64, one every 44 pixels.
pub const BAYS: [(Vec2, u32); 4] = [
    (vec2(600.0, 60.0), 14),
    (vec2(300.0, 560.0), 12),
    (vec2(1840.0, 880.0), 10),
    (vec2(1100.0, 1320.0), 12),
];

/// A dashed line across the lot and one down it: where each runs, from its
/// start to its end, along y and then x.
pub const ACROSS: (f32, f32, f32) = (800.0, 60.0, 2500.0);
pub const DOWN: (f32, f32, f32) = (1760.0, 60.0, 1540.0);

/// A dash and the gap after it.
const DASH: f32 = 30.0;
const DASH_EVERY: f32 = 60.0;

/// The drop-off marker, where step 6 will take a load.
pub const DOCK: Vec2 = vec2(2320.0, 1420.0);
pub const DOCK_LABEL: &str = "DOCK 1";

/// Every rectangle that stops a truck: the buildings' footprints and the walls.
pub fn solids() -> Vec<Rect> {
    BUILDINGS
        .iter()
        .map(|building| building.rect)
        .chain(WALLS)
        .collect()
}

/// The ground: the edge, the asphalt, its lines, the islands, the blocks and
/// the dock. Nothing on it stands up.
pub fn draw_ground(d: &mut DrawList, look: &Look) {
    let p = look.palette;
    d.clear(p.sidewalk);
    d.rect(grow(WORLD, -EDGE), p.curb);
    d.rect(grow(WORLD, -EDGE - CURB), p.lot);
    for (first, count) in BAYS {
        for at in 0..count {
            let x = first.x + at as f32 * 44.0;
            look.marking(d, Rect::new(x, first.y, 3.0, 64.0), LOT_MARK_ALPHA);
        }
    }
    let (y, from, to) = ACROSS;
    for x in dashes(from, to) {
        look.marking(d, Rect::new(x, y - 2.0, DASH, 4.0), LOT_MARK_ALPHA);
    }
    let (x, from, to) = DOWN;
    for y in dashes(from, to) {
        look.marking(d, Rect::new(x - 2.0, y, 4.0, DASH), LOT_MARK_ALPHA);
    }
    for island in ISLANDS {
        d.round_rect(island, 12.0, p.grass);
    }
    for ground in BLOCKS {
        look.block(d, ground);
    }
    look.dropoff(d, DOCK, DOCK_LABEL);
}

/// Where each dash of a line from `from` to `to` starts.
fn dashes(from: f32, to: f32) -> impl Iterator<Item = f32> {
    let count = ((to - from) / DASH_EVERY).floor() as u32;
    (0..count).map(move |at| from + at as f32 * DASH_EVERY)
}

/// What stands up from the ground, in the order it is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Standing {
    Building(usize),
    Tree(usize),
    Truck,
}

/// The buildings, the trees and the truck, from the back to the front: by the
/// line where each meets the ground, north first, and east first in a row. In
/// the top-down style a roof and a crown lean up and to the right, over what
/// is north and east of them.
pub fn standing_order(truck: &Truck) -> Vec<Standing> {
    let truck_foot = truck
        .body()
        .corners()
        .into_iter()
        .map(|corner| corner.y)
        .fold(f32::MIN, f32::max);
    let mut order: Vec<(f32, f32, Standing)> = Vec::new();
    for (id, building) in BUILDINGS.iter().enumerate() {
        let rect = building.rect;
        order.push((rect.bottom(), rect.x, Standing::Building(id)));
    }
    for (id, (pos, _)) in TREES.iter().enumerate() {
        order.push((pos.y, pos.x, Standing::Tree(id)));
    }
    order.push((truck_foot, truck.pos.x, Standing::Truck));
    order.sort_by(|a, b| a.0.total_cmp(&b.0).then(b.1.total_cmp(&a.1)));
    order.into_iter().map(|(_, _, standing)| standing).collect()
}
