//! The street screen: the owner's street mockup as data, an avenue crossing two
//! streets, a park with a pond, two lots, 21 buildings, 27 trees, 15 cars and 6
//! trucks, in a world of 1280 by 800 pixels. It is the scene of build step 1,
//! which settles the look; step 3 takes its place with a city read from a map.
//!
//! Positions are the mockup's own. A heading is in quarter turns, clockwise on
//! screen: 0 faces right, 1 down, 2 left, -1 up.

use std::f32::consts::FRAC_PI_2;

use engine::prelude::*;

use crate::look::{Building, Look, Roof};
use crate::palette::Family::{self, Lilac, Sand, Teal, Terracotta};

/// The world of the street screen. The canvas shows 720 of its 800 rows.
pub const WORLD: Rect = Rect::new(0.0, 0.0, 1280.0, 800.0);

/// The ground of each block between the streets. Its sidewalk reaches
/// [`crate::look::SIDEWALK`] past it.
pub const BLOCKS: [Rect; 6] = [
    Rect::new(-26.0, -26.0, 552.0, 128.0),
    Rect::new(-26.0, 186.0, 552.0, 144.0),
    Rect::new(618.0, -26.0, 688.0, 356.0),
    Rect::new(-26.0, 470.0, 552.0, 356.0),
    Rect::new(618.0, 470.0, 378.0, 356.0),
    Rect::new(1088.0, 470.0, 218.0, 356.0),
];

/// The park: its grass, its pond, and the corners of the path through it.
pub const PARK: Rect = Rect::new(618.0, -26.0, 450.0, 356.0);
pub const POND: Rect = Rect::new(730.0, 150.0, 220.0, 108.0);
pub const PARK_PATH: [Vec2; 4] = [
    vec2(618.0, 292.0),
    vec2(692.0, 292.0),
    vec2(692.0, 104.0),
    vec2(1068.0, 104.0),
];

/// The two lots.
pub const LOTS: [Rect; 2] = [
    Rect::new(266.0, 484.0, 248.0, 150.0),
    Rect::new(632.0, 484.0, 350.0, 210.0),
];

/// The avenue's center line: where each stretch starts, and its length.
pub const CENTER_LINES: [(Vec2, f32); 3] = [
    (vec2(0.0, 400.0), 520.0),
    (vec2(624.0, 400.0), 366.0),
    (vec2(1094.0, 400.0), 186.0),
];

/// A run of marks alike: the first, how far to the next, and how many.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Marks {
    pub first: Rect,
    pub step: Vec2,
    pub count: u32,
}

const fn marks(x: f32, y: f32, w: f32, h: f32, dx: f32, dy: f32, count: u32) -> Marks {
    Marks {
        first: Rect::new(x, y, w, h),
        step: vec2(dx, dy),
        count,
    }
}

/// The lane dashes of the avenue and the streets, then the four crosswalks
/// where the avenue meets the first street.
pub const ROAD_MARKS: [Marks; 15] = [
    // The avenue, either side of its center line.
    marks(0.0, 370.5, 24.0, 3.0, 48.0, 0.0, 11),
    marks(624.0, 370.5, 24.0, 3.0, 48.0, 0.0, 8),
    marks(1094.0, 370.5, 24.0, 3.0, 48.0, 0.0, 4),
    marks(0.0, 426.5, 24.0, 3.0, 48.0, 0.0, 11),
    marks(624.0, 426.5, 24.0, 3.0, 48.0, 0.0, 8),
    marks(1094.0, 426.5, 24.0, 3.0, 48.0, 0.0, 4),
    // The first street, north to south.
    marks(570.5, 0.0, 3.0, 24.0, 0.0, 48.0, 2),
    marks(570.5, 188.0, 3.0, 24.0, 0.0, 48.0, 3),
    marks(570.5, 474.0, 3.0, 24.0, 0.0, 48.0, 7),
    // The second street, south of the avenue.
    marks(1040.5, 474.0, 3.0, 24.0, 0.0, 48.0, 7),
    // The side street in the north-west.
    marks(0.0, 142.5, 24.0, 3.0, 48.0, 0.0, 11),
    // Crosswalks: west, east, north and south of the crossing.
    marks(518.0, 352.0, 18.0, 8.0, 0.0, 16.0, 6),
    marks(608.0, 352.0, 18.0, 8.0, 0.0, 16.0, 6),
    marks(548.0, 320.0, 8.0, 18.0, 16.0, 0.0, 4),
    marks(548.0, 462.0, 8.0, 18.0, 16.0, 0.0, 4),
];

/// The lines between parking spaces, at the north and south edge of each lot.
pub const LOT_MARKS: [Marks; 4] = [
    marks(280.0, 490.0, 2.0, 30.0, 32.0, 0.0, 8),
    marks(280.0, 598.0, 2.0, 30.0, 32.0, 0.0, 8),
    marks(646.0, 490.0, 2.0, 38.0, 32.0, 0.0, 11),
    marks(646.0, 650.0, 2.0, 38.0, 32.0, 0.0, 11),
];

/// How opaque a lot's lines are, of 255.
pub const LOT_MARK_ALPHA: u8 = 178;

/// The drop-off marker on the second lot.
pub const DROPOFF: Vec2 = vec2(870.0, 598.0);
pub const DROPOFF_LABEL: &str = "DROP-OFF - LOT 3";

const fn building(
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    height: f32,
    family: Family,
    roof: Roof,
) -> Building {
    Building {
        rect: Rect::new(x, y, w, h),
        height,
        family,
        roof,
    }
}

/// The buildings, a row at a time from the north-west. Their ids are their
/// places here.
pub const BUILDINGS: [Building; 21] = [
    building(12.0, 14.0, 120.0, 76.0, 8.0, Sand, Roof::Unit),
    building(144.0, 30.0, 92.0, 60.0, 5.0, Terracotta, Roof::Unit),
    building(248.0, 6.0, 130.0, 84.0, 12.0, Teal, Roof::Inset),
    building(390.0, 26.0, 124.0, 64.0, 7.0, Terracotta, Roof::Unit),
    building(12.0, 200.0, 128.0, 118.0, 10.0, Terracotta, Roof::Unit),
    building(152.0, 214.0, 96.0, 104.0, 7.0, Lilac, Roof::Unit),
    building(260.0, 198.0, 120.0, 120.0, 13.0, Teal, Roof::Inset),
    building(392.0, 220.0, 122.0, 98.0, 6.0, Sand, Roof::Unit),
    building(640.0, 26.0, 56.0, 46.0, 5.0, Lilac, Roof::Plain),
    building(1092.0, 20.0, 110.0, 70.0, 8.0, Terracotta, Roof::Unit),
    building(1092.0, 140.0, 180.0, 176.0, 19.0, Teal, Roof::Inset),
    building(12.0, 484.0, 130.0, 120.0, 14.0, Teal, Roof::Inset),
    building(154.0, 484.0, 100.0, 96.0, 8.0, Terracotta, Roof::Unit),
    building(12.0, 616.0, 150.0, 172.0, 10.0, Sand, Roof::Unit),
    building(174.0, 640.0, 110.0, 148.0, 17.0, Lilac, Roof::Inset),
    building(296.0, 656.0, 218.0, 132.0, 7.0, Terracotta, Roof::Unit),
    building(632.0, 708.0, 160.0, 92.0, 6.0, Terracotta, Roof::Unit),
    building(804.0, 708.0, 178.0, 92.0, 7.0, Teal, Roof::Unit),
    building(1102.0, 484.0, 170.0, 120.0, 12.0, Sand, Roof::Inset),
    building(1102.0, 616.0, 80.0, 172.0, 8.0, Terracotta, Roof::Unit),
    building(1194.0, 616.0, 86.0, 172.0, 20.0, Lilac, Roof::Inset),
];

/// The trees: the foot of each, and its radius. The park's, then the streets'.
pub const TREES: [(Vec2, f32); 27] = [
    (vec2(650.0, 170.0), 14.0),
    (vec2(668.0, 188.0), 11.0),
    (vec2(660.0, 250.0), 15.0),
    (vec2(750.0, 60.0), 14.0),
    (vec2(772.0, 76.0), 10.0),
    (vec2(850.0, 52.0), 15.0),
    (vec2(1000.0, 190.0), 16.0),
    (vec2(1022.0, 208.0), 12.0),
    (vec2(1040.0, 268.0), 14.0),
    (vec2(1030.0, 56.0), 13.0),
    (vec2(990.0, 300.0), 12.0),
    (vec2(760.0, 300.0), 12.0),
    (vec2(900.0, 298.0), 13.0),
    (vec2(918.0, 286.0), 9.0),
    (vec2(60.0, 337.0), 8.0),
    (vec2(180.0, 337.0), 8.0),
    (vec2(300.0, 337.0), 8.0),
    (vec2(420.0, 337.0), 8.0),
    (vec2(1120.0, 337.0), 8.0),
    (vec2(1220.0, 337.0), 8.0),
    (vec2(60.0, 463.0), 8.0),
    (vec2(180.0, 463.0), 8.0),
    (vec2(700.0, 463.0), 8.0),
    (vec2(820.0, 463.0), 8.0),
    (vec2(940.0, 463.0), 8.0),
    (vec2(1140.0, 463.0), 8.0),
    (vec2(1240.0, 463.0), 8.0),
];

/// A car: where its middle is, its heading in quarter turns, and its family.
pub type Car = (Vec2, i8, Family);

/// The cars parked on the lots, drawn before the buildings.
pub const PARKED_CARS: [Car; 11] = [
    (vec2(296.0, 505.0), -1, Terracotta),
    (vec2(360.0, 505.0), -1, Teal),
    (vec2(424.0, 505.0), -1, Lilac),
    (vec2(328.0, 613.0), 1, Sand),
    (vec2(456.0, 613.0), 1, Teal),
    (vec2(662.0, 509.0), -1, Lilac),
    (vec2(726.0, 509.0), -1, Terracotta),
    (vec2(790.0, 509.0), -1, Sand),
    (vec2(918.0, 509.0), -1, Teal),
    (vec2(694.0, 669.0), 1, Terracotta),
    (vec2(886.0, 669.0), 1, Lilac),
];

/// The cars on the streets, drawn last. Their ids go on from the parked cars'.
pub const STREET_CARS: [Car; 4] = [
    (vec2(160.0, 358.0), 2, Teal),
    (vec2(910.0, 442.0), 0, Lilac),
    (vec2(588.0, 710.0), -1, Terracotta),
    (vec2(300.0, 130.0), 2, Sand),
];

/// What a truck's stripe shows: a load for the drop-off, or one of the goods
/// colors by its place in the tuning's list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stripe {
    Dropoff,
    Goods(usize),
}

/// A truck: where its middle is, its heading in quarter turns, its cab's family
/// and its stripe.
pub type Truck = (Vec2, i8, Family, Stripe);

/// The trucks. The first is the player's: its heading is the state's, and the
/// arrows turn it.
pub const TRUCKS: [Truck; 6] = [
    (vec2(300.0, 414.0), 0, Terracotta, Stripe::Dropoff),
    (vec2(840.0, 386.0), 2, Teal, Stripe::Goods(1)),
    (vec2(556.0, 236.0), 1, Lilac, Stripe::Goods(4)),
    (vec2(1058.0, 640.0), -1, Sand, Stripe::Goods(3)),
    (vec2(1190.0, 442.0), 0, Terracotta, Stripe::Goods(5)),
    (vec2(740.0, 598.0), 0, Teal, Stripe::Dropoff),
];

/// The id of the player's truck.
pub const PLAYER_TRUCK: u32 = 0;

/// A heading in quarter turns as radians.
pub fn quarter_turns(turns: i8) -> f32 {
    f32::from(turns) * FRAC_PI_2
}

/// The order the buildings are drawn in: north to south by their south edge,
/// and east to west among those in one row. In the top-down style a roof leans
/// up and to the right, over what is north and east of it, so those come first.
pub fn building_order() -> Vec<usize> {
    let mut order: Vec<usize> = (0..BUILDINGS.len()).collect();
    order.sort_by(|&a, &b| {
        let (a, b) = (BUILDINGS[a].rect, BUILDINGS[b].rect);
        a.bottom()
            .total_cmp(&b.bottom())
            .then(b.x.total_cmp(&a.x))
    });
    order
}

/// Draws the street in a look, with the player's truck at `heading` radians.
/// The camera is the caller's.
pub fn draw(d: &mut DrawList, look: &Look, heading: f32) {
    for ground in BLOCKS {
        look.block(d, ground);
    }
    look.park(d, PARK, POND, &PARK_PATH);
    for (from, length) in CENTER_LINES {
        look.center_line(d, from, length);
    }
    for run in ROAD_MARKS {
        draw_marks(d, look, run, 255);
    }
    for lot in LOTS {
        look.lot(d, lot);
    }
    for run in LOT_MARKS {
        draw_marks(d, look, run, LOT_MARK_ALPHA);
    }
    look.dropoff(d, DROPOFF, DROPOFF_LABEL);
    for (id, (pos, turns, family)) in PARKED_CARS.into_iter().enumerate() {
        look.car(d, pos, quarter_turns(turns), family, id as u32);
    }
    for id in building_order() {
        look.building(d, &BUILDINGS[id], id as u32);
    }
    for (id, (pos, radius)) in TREES.into_iter().enumerate() {
        look.tree(d, pos, radius, id as u32);
    }
    for (id, (pos, turns, cab, stripe)) in TRUCKS.into_iter().enumerate() {
        let id = id as u32;
        let heading = if id == PLAYER_TRUCK {
            heading
        } else {
            quarter_turns(turns)
        };
        let stripe = match stripe {
            Stripe::Dropoff => look.palette.dropoff,
            Stripe::Goods(at) => look.goods[at],
        };
        look.truck(d, pos, heading, cab, Some(stripe), id);
    }
    for (at, (pos, turns, family)) in STREET_CARS.into_iter().enumerate() {
        let id = (PARKED_CARS.len() + at) as u32;
        look.car(d, pos, quarter_turns(turns), family, id);
    }
}

fn draw_marks(d: &mut DrawList, look: &Look, run: Marks, alpha: u8) {
    for at in 0..run.count {
        let by = run.step * at as f32;
        look.marking(d, crate::look::shift(run.first, by), alpha);
    }
}
