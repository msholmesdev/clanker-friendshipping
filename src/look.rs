//! How each thing of the city is drawn, in the two styles of the owner's canvas.
//!
//! Flat is rounded rectangles alone: a roof with a strip of its face tone below
//! it, rounded sidewalks, round trees. Top-down is three tones with drawn side
//! faces, light from the north-east: a lit roof moved up and right by the
//! building's height, a south face, a deep west face, and shadows on the ground.
//!
//! Everything is drawn from code with the palette's colors, so both styles and
//! all four palettes draw the same data.

use engine::prelude::*;
use serde::{Deserialize, Serialize};

use crate::palette::{Family, Palette};
use crate::truck::Rig;

/// Which of the two styles is on screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Style {
    Flat,
    TopDown,
}

impl Style {
    pub fn other(self) -> Style {
        match self {
            Style::Flat => Style::TopDown,
            Style::TopDown => Style::Flat,
        }
    }

    /// The name the HUD shows.
    pub fn label(self) -> &'static str {
        match self {
            Style::Flat => "FLAT",
            Style::TopDown => "TOP-DOWN",
        }
    }
}

/// What is on a building's roof.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Roof {
    Plain,
    /// A small unit near its north-west corner.
    Unit,
    /// A second, smaller roof inside the first.
    Inset,
}

/// A building: its footprint on the ground, which is what stops a truck, its
/// height in pixels of face, its family of tones and its roof.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Building {
    pub rect: Rect,
    pub height: f32,
    pub family: Family,
    pub roof: Roof,
}

/// How far a roof sits from its footprint in the top-down style, for each pixel
/// of the building's height: right, and up.
pub const LIFT: Vec2 = vec2(1.0, -1.7);

/// How far the sidewalk reaches past a block's ground, and the curb past that
/// in the top-down style.
pub const SIDEWALK: f32 = 14.0;
pub const CURB: f32 = 2.0;

/// A truck is 60 by 22 pixels and a car 26 by 14, as in the mockups. Each is
/// drawn about its middle, facing +x at a heading of 0.
pub const TRUCK_LENGTH: f32 = 60.0;
pub const TRUCK_WIDTH: f32 = 22.0;

/// The semi of the owner's sprite sheet is 112 by 28 with its trailer, and its
/// tractor alone, the bobtail, 43 by 24: from the plate the trailer sits on to
/// the nose, as wide as the cab. Mirrors and tires stand out past either box.
pub const SEMI_LENGTH: f32 = 112.0;
pub const SEMI_WIDTH: f32 = 28.0;
pub const BOBTAIL_LENGTH: f32 = 43.0;
pub const BOBTAIL_WIDTH: f32 = 24.0;

/// How far the bobtail's middle is ahead of the semi's: the sheet draws the
/// semi about its middle, and the tractor's parts are where it puts them.
const BOBTAIL_AHEAD: f32 = SEMI_LENGTH / 2.0 - BOBTAIL_LENGTH / 2.0;

/// The trailer a semi's load is in, by the pickup it came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Freight {
    /// A box trailer, a band of the goods color along its roof.
    Box,
    /// A container, the whole box in the goods color.
    Container,
    /// Stacks of lumber on a flatbed, strapped in the goods color.
    Lumber,
    /// A flatbed under a tarp of the goods color.
    Tarp,
    /// A tank, banded in the goods color.
    Tanker,
}

impl Freight {
    pub const ALL: [Freight; 5] = [Freight::Box, Freight::Container, Freight::Lumber, Freight::Tarp, Freight::Tanker];
}

/// The colors of a semi that are the same in every palette, the
/// `[semi_colors]` table of `tuning.toml`. The translucent ones are
/// `#rrggbbaa`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SemiColors {
    /// Tires, mirrors, steps, and the frame under a container and a tank.
    pub tire: Color,
    /// The red lights at the back of a trailer.
    pub tail_light: Color,
    /// The marker lights over the windshield.
    pub marker: Color,
    /// The ribs of a box and a container, and the fold of a tarp.
    pub seam: Color,
    /// A container's corner castings.
    pub corner: Color,
    /// The ties over a tarp.
    pub tie: Color,
}

/// A quarter circle from +x to +y in four points, for a rounded corner.
const ARC: [(f32, f32); 4] = [(1.0, 0.0), (0.866_025_4, 0.5), (0.5, 0.866_025_4), (0.0, 1.0)];

/// The points round a circle that [`Look::ring`] strokes.
const RING_POINTS: usize = 32;

/// `rect` grown by `by` pixels on every side, or shrunk by a negative one.
pub fn grow(rect: Rect, by: f32) -> Rect {
    Rect::new(
        rect.x - by,
        rect.y - by,
        rect.w + by * 2.0,
        rect.h + by * 2.0,
    )
}

/// `rect` moved by `by`.
pub fn shift(rect: Rect, by: Vec2) -> Rect {
    Rect::new(rect.x + by.x, rect.y + by.y, rect.w, rect.h)
}

/// The outline of a rectangle with rounded corners that has turned: `rect` is in
/// the pixels of a vehicle, from its middle, +x forward, and the vehicle is at
/// `pos`, turned by `heading` radians, clockwise on screen. `d.round_rect` draws
/// only a rectangle that has not turned.
pub fn round_box(pos: Vec2, heading: f32, rect: Rect, radius: f32) -> Vec<Vec2> {
    let forward = Vec2::from_angle(heading);
    let side = forward.perpendicular();
    let r = radius.min(rect.w / 2.0).min(rect.h / 2.0).max(0.0);
    // The middle of each corner's arc, clockwise on screen from the bottom right.
    let corners = [
        (rect.right() - r, rect.bottom() - r),
        (rect.x + r, rect.bottom() - r),
        (rect.x + r, rect.y + r),
        (rect.right() - r, rect.y + r),
    ];
    let mut points = Vec::with_capacity(corners.len() * ARC.len());
    for (quarter, (cx, cy)) in corners.into_iter().enumerate() {
        for (c, s) in ARC {
            // The arc, turned a quarter for each corner.
            let (ax, ay) = match quarter {
                0 => (c, s),
                1 => (-s, c),
                2 => (-c, -s),
                _ => (s, -c),
            };
            points.push(pos + forward * (cx + ax * r) + side * (cy + ay * r));
        }
    }
    points
}

/// The corners of a rectangle that has turned, as [`round_box`] takes it, for
/// a part too small for its rounded corners to show.
pub fn turned_box(pos: Vec2, heading: f32, rect: Rect) -> [Vec2; 4] {
    let forward = Vec2::from_angle(heading);
    let side = forward.perpendicular();
    let at = |x: f32, y: f32| pos + forward * x + side * y;
    [
        at(rect.right(), rect.bottom()),
        at(rect.x, rect.bottom()),
        at(rect.x, rect.y),
        at(rect.right(), rect.y),
    ]
}

/// A style and a palette: everything a draw function needs to know.
#[derive(Clone, Copy, Debug)]
pub struct Look<'a> {
    pub style: Style,
    pub palette: &'a Palette,
    /// The goods and route colors, the same in every palette.
    pub goods: &'a [Color; 6],
    /// A semi's colors that no palette changes.
    pub semi: &'a SemiColors,
}

impl Look<'_> {
    /// A block between streets: its sidewalk, and the ground inside it.
    pub fn block(&self, d: &mut DrawList, ground: Rect) {
        let p = self.palette;
        match self.style {
            Style::Flat => {
                d.round_rect(grow(ground, SIDEWALK), 22.0, p.sidewalk);
                d.round_rect(ground, 10.0, p.ground);
            }
            Style::TopDown => {
                d.rect(grow(ground, SIDEWALK + CURB), p.curb);
                d.rect(grow(ground, SIDEWALK), p.sidewalk);
                d.rect(ground, p.ground);
            }
        }
    }

    /// A park: grass, a pond, and a path through it.
    pub fn park(&self, d: &mut DrawList, grass: Rect, pond: Rect, path: &[Vec2]) {
        let p = self.palette;
        match self.style {
            Style::Flat => {
                d.round_rect(grass, 10.0, p.grass);
                d.round_rect(pond, pond.h / 2.0, p.water);
                d.stroke(path, 12.0, p.sidewalk);
            }
            Style::TopDown => {
                d.rect(grass, p.grass);
                let rim = grow(pond, 6.0);
                d.round_rect(rim, rim.h / 2.0, p.sidewalk);
                d.round_rect(pond, pond.h / 2.0, p.water);
                d.stroke(path, 14.0, p.sidewalk);
            }
        }
    }

    /// A lot of asphalt, for parking and for loading.
    pub fn lot(&self, d: &mut DrawList, rect: Rect) {
        let radius = match self.style {
            Style::Flat => 10.0,
            Style::TopDown => 6.0,
        };
        d.round_rect(rect, radius, self.palette.lot);
    }

    /// A line of a road or a lot, with whole pixels for edges.
    pub fn marking(&self, d: &mut DrawList, rect: Rect, alpha: u8) {
        d.rect(rect, self.palette.lane.with_alpha(alpha));
    }

    /// The line down the middle of an avenue, from `from` to the right for
    /// `length`: one line in the flat style, two in the top-down one.
    pub fn center_line(&self, d: &mut DrawList, from: Vec2, length: f32) {
        let lane = self.palette.lane;
        match self.style {
            Style::Flat => {
                d.rect(Rect::new(from.x, from.y - 2.0, length, 4.0), lane);
            }
            Style::TopDown => {
                d.rect(Rect::new(from.x, from.y - 3.0, length, 2.0), lane);
                d.rect(Rect::new(from.x, from.y + 1.0, length, 2.0), lane);
            }
        }
    }

    /// A circle's outline.
    pub fn ring(&self, d: &mut DrawList, center: Vec2, radius: f32, width: f32, color: Color) {
        let points: Vec<Vec2> = (0..RING_POINTS)
            .map(|at| {
                let angle = at as f32 * std::f32::consts::TAU / RING_POINTS as f32;
                center + Vec2::from_angle(angle) * radius
            })
            .collect();
        d.stroke(&points, width, color).closed().tag("marker", 0);
    }

    /// The drop-off marker on a lot, and its label above it.
    pub fn dropoff(&self, d: &mut DrawList, pos: Vec2, label: &str) {
        self.marker(d, pos, label, self.palette.dropoff);
    }

    /// A marker on the ground in a color, a ring round a dot, and its label
    /// above it.
    pub fn marker(&self, d: &mut DrawList, pos: Vec2, label: &str, color: Color) {
        let p = self.palette;
        d.ellipse(pos, 28.0, 28.0, color.with_alpha(51)).tag("marker", 0);
        self.ring(d, pos, 28.0, 3.0, color);
        d.ellipse(pos, 6.0, 6.0, color).tag("marker", 0);
        // The label: a pill of ink, the text in the middle of it.
        let width = label.len() as f32 * 8.0 + 32.0;
        let pill = Rect::new(pos.x - width / 2.0, pos.y - 59.0, width, 26.0);
        d.round_rect(pill, 13.0, p.ink).tag("marker", 0);
        d.text(vec2(pill.x + 16.0, pill.y + 9.0), label, p.ink_text)
            .tag("marker", 0);
    }

    /// A building, every part of it tagged `building:id`.
    pub fn building(&self, d: &mut DrawList, building: &Building, id: u32) {
        let tones = self.palette.tones(building.family);
        let Rect { x, y, w, h } = building.rect;
        match self.style {
            Style::Flat => {
                // The footprint in the face tone, and the roof over all of it but
                // a strip at the bottom, which reads as the south face.
                let roof = Rect::new(x, y, w, h - building.height);
                d.round_rect(building.rect, 8.0, tones.face)
                    .tag("building", id);
                d.round_rect(roof, 8.0, tones.roof).tag("building", id);
                match building.roof {
                    Roof::Plain => {}
                    Roof::Unit => {
                        d.round_rect(roof_unit(roof), 4.0, tones.face)
                            .tag("building", id);
                    }
                    Roof::Inset => {
                        let inner = grow(roof, -12.0);
                        let top = Rect::new(inner.x, inner.y, inner.w, inner.h - 5.0);
                        d.round_rect(inner, 6.0, tones.face).tag("building", id);
                        d.round_rect(top, 6.0, tones.roof).tag("building", id);
                    }
                }
            }
            Style::TopDown => {
                let lift = LIFT * building.height;
                let (bottom, right) = (y + h, x + w);
                let shadow = shift(building.rect, vec2(-0.7 * lift.x, 0.3 * lift.x));
                // A translucent `d.rect` is filled a pixel at a time, and a
                // `round_rect` a row at a time: 21 shadows take 0.8 ms less so.
                d.round_rect(shadow, 0.0, self.palette.shadow)
                    .tag("building", id);
                // The whole silhouette in the face tone, then the west face and
                // the roof over it, so no two parts only share an edge.
                let silhouette = [
                    vec2(x, y),
                    vec2(x, bottom),
                    vec2(right, bottom),
                    vec2(right, bottom) + lift,
                    vec2(right, y) + lift,
                    vec2(x, y) + lift,
                ];
                d.polygon(&silhouette, tones.face).tag("building", id);
                let west = [
                    vec2(x, y),
                    vec2(x, bottom),
                    vec2(x, bottom) + lift,
                    vec2(x, y) + lift,
                ];
                d.polygon(&west, tones.deep).tag("building", id);
                if building.height >= 8.0 {
                    self.windows(d, building, id);
                }
                let roof = shift(building.rect, lift);
                d.rect(roof, tones.face).tag("building", id);
                d.rect(grow(roof, -3.0), tones.roof).tag("building", id);
                match building.roof {
                    Roof::Plain => {}
                    Roof::Unit => {
                        d.rect(roof_unit(roof), tones.face).tag("building", id);
                    }
                    Roof::Inset => {
                        d.rect(grow(roof, -12.0), tones.face).tag("building", id);
                        d.rect(grow(roof, -15.0), tones.roof).tag("building", id);
                    }
                }
            }
        }
    }

    /// A row of windows on a building's south face, each leaning as the face does.
    fn windows(&self, d: &mut DrawList, building: &Building, id: u32) {
        const EVERY: f32 = 22.0;
        const WIDTH: f32 = 11.0;
        let lift = LIFT * building.height;
        let Rect { x, y, w, h } = building.rect;
        let count = ((w - 12.0) / EVERY).floor().max(0.0) as u32;
        // The middle of the face's height, from 30% to 75% of the way up.
        let (low, high) = (lift * 0.3, lift * 0.75);
        for at in 0..count {
            let foot = vec2(x + 10.0 + at as f32 * EVERY, y + h);
            let window = [
                foot + low,
                foot + vec2(WIDTH, 0.0) + low,
                foot + vec2(WIDTH, 0.0) + high,
                foot + high,
            ];
            d.polygon(&window, self.palette.window).tag("building", id);
        }
    }

    /// A tree, with its foot on `pos`.
    pub fn tree(&self, d: &mut DrawList, pos: Vec2, radius: f32, id: u32) {
        let p = self.palette;
        match self.style {
            Style::Flat => {
                d.ellipse(pos, radius, radius, p.tree).tag("tree", id);
            }
            Style::TopDown => {
                let r = radius;
                let crown = pos + vec2(0.46, -0.79) * r;
                d.ellipse(pos + vec2(-0.4, 0.15) * r, 1.05 * r, 0.7 * r, p.shadow)
                    .tag("tree", id);
                d.stroke(&[pos, crown], 0.28 * r, p.terracotta.deep)
                    .tag("tree", id);
                d.ellipse(crown, r, r, p.tree).tag("tree", id);
                d.ellipse(crown + vec2(0.24, -0.24) * r, 0.6 * r, 0.6 * r, p.tree_light)
                    .tag("tree", id);
            }
        }
    }

    /// A car, its middle on `pos`.
    pub fn car(&self, d: &mut DrawList, pos: Vec2, heading: f32, family: Family, id: u32) {
        let tones = self.palette.tones(family);
        let mut part = |at: Vec2, rect: Rect, radius: f32, color: Color| {
            d.polygon(&round_box(at, heading, rect, radius), color)
                .tag("car", id);
        };
        match self.style {
            Style::Flat => {
                part(pos, Rect::new(-13.0, -7.0, 26.0, 14.0), 5.0, tones.roof);
                part(pos, Rect::new(-4.0, -5.0, 10.0, 10.0), 3.0, tones.face);
            }
            Style::TopDown => {
                let body = Rect::new(-14.0, -7.0, 28.0, 14.0);
                part(pos + vec2(-3.0, 4.0), body, 4.0, self.palette.shadow);
                part(pos, body, 4.0, tones.roof);
                part(pos, Rect::new(-7.0, -5.0, 14.0, 10.0), 2.0, tones.face);
                part(pos, Rect::new(6.0, -4.5, 3.0, 9.0), 1.0, self.palette.ink);
            }
        }
    }

    /// A truck, its middle on `pos`: a trailer with a stripe in the color of its
    /// load, if it has one, and a cab.
    pub fn truck(
        &self,
        d: &mut DrawList,
        pos: Vec2,
        heading: f32,
        cab: Family,
        stripe: Option<Color>,
        id: u32,
    ) {
        let p = self.palette;
        let cab = p.tones(cab).roof;
        let mut part = |at: Vec2, rect: Rect, radius: f32, color: Color| {
            d.polygon(&round_box(at, heading, rect, radius), color)
                .tag("truck", id);
        };
        match self.style {
            Style::Flat => {
                part(pos, Rect::new(-30.0, -11.0, 42.0, 22.0), 5.0, p.trailer);
                if let Some(stripe) = stripe {
                    part(pos, Rect::new(-24.0, -3.0, 28.0, 6.0), 3.0, stripe);
                }
                part(pos, Rect::new(15.0, -10.0, 15.0, 20.0), 5.0, cab);
            }
            Style::TopDown => {
                let whole = Rect::new(
                    -TRUCK_LENGTH / 2.0,
                    -TRUCK_WIDTH / 2.0,
                    TRUCK_LENGTH,
                    TRUCK_WIDTH,
                );
                part(pos + vec2(-4.0, 5.0), whole, 4.0, p.shadow);
                part(pos, Rect::new(-30.0, -11.0, 41.0, 22.0), 3.0, p.trailer);
                if let Some(stripe) = stripe {
                    part(pos, Rect::new(-25.0, -3.0, 29.0, 6.0), 2.0, stripe);
                }
                part(pos, Rect::new(13.0, -10.0, 17.0, 20.0), 4.0, cab);
                part(pos, Rect::new(23.5, -7.0, 3.5, 14.0), 1.0, p.ink);
            }
        }
    }
}

impl Look<'_> {
    /// A truck of any rig, its middle on `pos`, its cab in `cab`'s tones, and
    /// its load's freight and color, if it has one: the small truck takes the
    /// color alone, as a stripe, and a bobtail has no load to show.
    #[allow(clippy::too_many_arguments)]
    pub fn rig(&self, d: &mut DrawList, rig: Rig, pos: Vec2, heading: f32, cab: Family, load: Option<(Freight, Color)>, id: u32) {
        match rig {
            Rig::Truck => self.truck(d, pos, heading, cab, load.map(|(_, color)| color), id),
            Rig::Semi => self.semi(d, pos, heading, cab, load, id),
            Rig::Bobtail => self.semi(d, pos, heading, cab, None, id),
        }
    }

    /// A semi, as the owner's sprite sheet draws it: with `load` its trailer
    /// of that freight, its middle on `pos`; without, the bobtail, the tractor
    /// alone, its own middle on `pos`. Pure top-down: the roofs, the tires
    /// under them, and in the top-down style a shadow on the ground.
    pub fn semi(&self, d: &mut DrawList, pos: Vec2, heading: f32, cab: Family, load: Option<(Freight, Color)>, id: u32) {
        let p = self.palette;
        let c = self.semi;
        let tones = p.tones(cab);
        // The sheet's numbers are from the semi's middle: the bobtail's is
        // ahead of that.
        let middle = match load {
            Some(_) => pos,
            None => pos - Vec2::from_angle(heading) * BOBTAIL_AHEAD,
        };
        if self.style == Style::TopDown {
            let (x, length, width) = match load {
                Some(_) => (-SEMI_LENGTH / 2.0, SEMI_LENGTH, SEMI_WIDTH),
                None => (SEMI_LENGTH / 2.0 - BOBTAIL_LENGTH, BOBTAIL_LENGTH, BOBTAIL_WIDTH),
            };
            // The shadow falls down and to the left, as the buildings' do.
            let whole = Rect::new(x, -width / 2.0, length, width);
            d.polygon(&round_box(middle + vec2(-4.0, 5.0), heading, whole, 4.0), p.shadow)
                .tag("truck", id);
        }
        let mut part = |x: f32, y: f32, w: f32, h: f32, radius: f32, color: Color| {
            let rect = Rect::new(x, y, w, h);
            if radius > 1.0 {
                d.polygon(&round_box(middle, heading, rect, radius), color).tag("truck", id);
            } else {
                d.polygon(&turned_box(middle, heading, rect), color).tag("truck", id);
            }
        };
        // The tractor's two axles and the plate the trailer sits on.
        part(15.5, -15.5, 4.5, 31.0, 1.0, c.tire);
        part(21.0, -15.5, 4.5, 31.0, 1.0, c.tire);
        if let Some((freight, color)) = load {
            for x in [-53.0, -47.5, -42.0] {
                part(x, -15.5, 4.5, 31.0, 1.0, c.tire);
            }
            part(13.0, -6.0, 22.0, 12.0, 1.0, c.tire);
            self.freight(&mut part, freight, color);
            if freight != Freight::Tanker {
                part(-56.0, -13.5, 1.4, 3.0, 0.3, c.tail_light);
                part(-56.0, 10.5, 1.4, 3.0, 0.3, c.tail_light);
            }
        } else {
            part(13.0, -6.0, 22.0, 12.0, 1.0, c.tire);
            part(17.0, -5.0, 10.0, 10.0, 2.0, p.lot);
        }
        // The sleeper, the cab and its marker lights, the windshield, the
        // hood, fenders, mirrors, steps and headlights.
        part(33.0, -12.0, 9.0, 24.0, 1.0, tones.face);
        part(42.0, -12.0, 8.0, 24.0, 1.0, tones.roof);
        for y in [-5.5, -0.9, 3.7] {
            part(48.4, y, 1.0, 1.8, 0.0, c.marker);
        }
        part(50.0, -10.5, 2.4, 21.0, 0.6, p.ink);
        part(52.4, -9.5, 3.6, 19.0, 1.0, tones.roof);
        part(51.0, -12.0, 5.0, 2.5, 0.6, tones.deep);
        part(51.0, 9.5, 5.0, 2.5, 0.6, tones.deep);
        part(40.5, -13.8, 2.4, 2.4, 0.4, c.tire);
        part(40.5, 11.4, 2.4, 2.4, 0.4, c.tire);
        part(49.0, -14.6, 1.4, 2.6, 0.3, c.tire);
        part(49.0, 12.0, 1.4, 2.6, 0.3, c.tire);
        part(55.3, -9.0, 0.9, 2.6, 0.3, p.window);
        part(55.3, 6.4, 0.9, 2.6, 0.3, p.window);
    }

    /// A semi's trailer of `freight`, its load in `color`, with `part`
    /// drawing a rectangle of the sheet: x, y, width, height, corner radius.
    fn freight(&self, part: &mut impl FnMut(f32, f32, f32, f32, f32, Color), freight: Freight, color: Color) {
        let p = self.palette;
        let c = self.semi;
        match freight {
            Freight::Box => {
                part(-56.0, -14.0, 86.0, 28.0, 1.5, p.trailer);
                part(-53.0, -5.0, 80.0, 10.0, 1.0, color);
                for rib in 0..14 {
                    part(-50.0 + 6.0 * rib as f32, -14.0, 1.0, 28.0, 0.0, c.seam);
                }
                part(-56.0, -14.0, 2.5, 28.0, 1.0, p.trailer_deep);
            }
            Freight::Container => {
                part(-56.0, -11.0, 86.0, 22.0, 1.0, c.tire);
                part(-55.0, -13.5, 82.0, 27.0, 1.0, color);
                for rib in 0..27 {
                    part(-53.0 + 3.0 * rib as f32, -13.5, 1.0, 27.0, 0.0, c.seam);
                }
                for (x, y) in [(-55.0, -13.5), (-55.0, 10.5), (24.0, -13.5), (24.0, 10.5)] {
                    part(x, y, 3.0, 3.0, 0.0, c.corner);
                }
            }
            Freight::Lumber => {
                part(-56.0, -14.0, 86.0, 28.0, 1.0, p.terracotta.deep);
                for stack in 0..4 {
                    let x = -54.0 + 20.0 * stack as f32;
                    part(x, -12.5, 18.0, 25.0, 0.8, p.sand.roof);
                    for plank in 0..8 {
                        part(x, -10.0 + 3.0 * plank as f32, 18.0, 0.8, 0.0, p.sand.face);
                    }
                    part(x + 7.5, -13.5, 3.0, 27.0, 0.5, color);
                }
            }
            Freight::Tarp => {
                part(-56.0, -14.0, 86.0, 28.0, 1.0, p.terracotta.deep);
                part(-55.0, -13.0, 84.0, 26.0, 2.0, color);
                part(-55.0, -0.6, 84.0, 1.2, 0.0, c.seam);
                for tie in 0..10 {
                    part(-49.0 + 8.0 * tie as f32, -13.0, 1.2, 26.0, 0.0, c.tie);
                }
            }
            Freight::Tanker => {
                part(-56.0, -10.0, 86.0, 20.0, 1.0, c.tire);
                part(-55.0, -13.0, 84.0, 26.0, 8.0, p.trailer_shade);
                part(-30.0, -13.0, 4.0, 26.0, 0.0, color);
                part(-6.0, -13.0, 4.0, 26.0, 0.0, color);
                part(-51.0, -2.0, 76.0, 4.0, 1.0, p.trailer_deep);
                // The hatches, round: a square with its corners rounded all the way.
                for x in [-42.0, -16.0, 12.0] {
                    part(x - 3.0, -3.0, 6.0, 6.0, 3.0, p.trailer_deep);
                }
            }
        }
    }
}

/// The small unit on a roof, near its north-west corner.
fn roof_unit(roof: Rect) -> Rect {
    Rect::new(
        roof.x + 14.0,
        roof.y + 12.0,
        (roof.w * 0.25).min(28.0),
        (roof.h * 0.25).min(18.0),
    )
}
