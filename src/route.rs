//! Routes, build step 4: the way along the road from a point of the city to a
//! site's yard, its length in cells, and the GPS line that shows it.
//!
//! Each site has a distance field over the road, made once with the city
//! ([`City::field`]): how many steps, to the four sides, each road cell is from
//! the site's yard. A route walks down it from the cell a truck is on, and keeps
//! going the way it goes while that is as short as any other, so it turns only
//! where it must. A truck off the road, in a park, a lot or a yard, first finds
//! the road through the open cells round it, at most [`ENTRY_REACH`] steps.
//!
//! The length of the road route from one site to another is the `L` of the
//! reward formula in `docs/design.md`: [`City::route_length`].

use std::collections::VecDeque;

use engine::FIELD_COLOR;
use engine::prelude::*;

use crate::city::{CELL, City, SiteId};
use crate::look::Look;

/// The most steps a truck off the road looks for it, through cells where
/// nothing solid stands.
pub const ENTRY_REACH: u32 = 6;

/// The GPS line on the road: its width, and its alpha over the road.
pub const LINE_WIDTH: f32 = 10.0;
pub const LINE_ALPHA: u8 = 150;

/// The four sides, in the order the engine's distance field visits them: up,
/// left, right, down.
const SIDES: [(i64, i64); 4] = [(0, -1), (-1, 0), (1, 0), (0, 1)];

/// The way from a cell of the city to a site's yard.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Route {
    pub target: SiteId,
    /// Every cell of the way, each beside the one before: the first is the
    /// cell it starts on, the last a cell of the target's yard.
    pub cells: Vec<Cell>,
    /// How many of the first steps are off the road, to reach it.
    pub lead: u32,
}

impl Route {
    /// Its length in cells: the steps from its first cell to the yard.
    pub fn length(&self) -> u32 {
        self.cells.len() as u32 - 1
    }

    /// The GPS line from `from`, on the route's first cell: the middle of each
    /// cell where the route turns, then the middle of its last cell.
    pub fn line(&self, from: Vec2) -> Vec<Vec2> {
        let mut points = vec![from];
        for at in 1..self.cells.len().saturating_sub(1) {
            let (before, here, after) = (self.cells[at - 1], self.cells[at], self.cells[at + 1]);
            if side(before, here) != side(here, after) {
                points.push(middle(here));
            }
        }
        if let Some(&last) = self.cells.last() {
            points.push(middle(last));
        }
        points
    }
}

/// The middle of a cell in the world.
pub fn middle(cell: Cell) -> Vec2 {
    vec2((cell.col as f32 + 0.5) * CELL, (cell.row as f32 + 0.5) * CELL)
}

/// The side of `from` that `to`, a cell beside it, is on.
fn side(from: Cell, to: Cell) -> (i64, i64) {
    (i64::from(to.col) - i64::from(from.col), i64::from(to.row) - i64::from(from.row))
}

/// The side nearest the way `facing` points, of the four.
fn side_facing(facing: Vec2) -> (i64, i64) {
    if facing.x.abs() >= facing.y.abs() {
        (if facing.x >= 0.0 { 1 } else { -1 }, 0)
    } else {
        (0, if facing.y >= 0.0 { 1 } else { -1 })
    }
}

impl City {
    /// The cells beside `cell` on the map, up, left, right, down.
    fn beside(&self, cell: Cell) -> impl Iterator<Item = Cell> + '_ {
        SIDES.iter().filter_map(move |&(dc, dr)| {
            let (col, row) = (i64::from(cell.col) + dc, i64::from(cell.row) + dr);
            let on = (0..i64::from(self.cols)).contains(&col) && (0..i64::from(self.rows)).contains(&row);
            on.then(|| Cell::new(col as u32, row as u32))
        })
    }

    /// The route from the point `from` to the yard of `to`, at first the way
    /// `facing` points where two ways are as short. None off the map, for a site
    /// the city lacks, or where no road is within [`ENTRY_REACH`] steps.
    pub fn route(&self, from: Vec2, facing: Vec2, to: SiteId) -> Option<Route> {
        let field = self.field(to)?;
        let (col, row) = self.cell_at(from)?;
        let mut cells = self.lead(Cell::new(col, row), field)?;
        let lead = cells.len() as u32 - 1;
        let mut going = match cells.len() {
            1 => side_facing(facing),
            n => side(cells[n - 2], cells[n - 1]),
        };
        let mut at = cells[cells.len() - 1];
        while let Some(distance) = field.distance(at).filter(|&distance| distance > 0) {
            // Of the cells beside it one step nearer, straight on if it is one,
            // or else the first.
            let nearer: Vec<Cell> = (self.beside(at))
                .filter(|&next| field.distance(next) == Some(distance - 1))
                .collect();
            let Some(&next) = (nearer.iter())
                .find(|&&next| side(at, next) == going)
                .or(nearer.first())
            else {
                break;
            };
            going = side(at, next);
            cells.push(next);
            at = next;
        }
        Some(Route {
            target: to,
            cells,
            lead,
        })
    }

    /// The cells from `start` to the road, or to a goal of `field`, through
    /// open cells: `start` alone if it has a distance; else, of the cells with
    /// one within [`ENTRY_REACH`] steps, the one with the least steps to it and
    /// from it, the first found where two tie. The way stops at the first cell
    /// with a distance, so it never crosses a lot from one street to another.
    fn lead(&self, start: Cell, field: &DistanceField) -> Option<Vec<Cell>> {
        if field.distance(start).is_some() {
            return Some(vec![start]);
        }
        let reach = i64::from(ENTRY_REACH);
        let side = 2 * reach + 1;
        let local = |cell: Cell| {
            let col = i64::from(cell.col) - i64::from(start.col) + reach;
            let row = i64::from(cell.row) - i64::from(start.row) + reach;
            (row * side + col) as usize
        };
        let mut steps = vec![u32::MAX; (side * side) as usize];
        let mut parent: Vec<Option<Cell>> = vec![None; steps.len()];
        let mut queue = VecDeque::from([start]);
        steps[local(start)] = 0;
        let mut best: Option<(u32, Cell)> = None;
        while let Some(cell) = queue.pop_front() {
            let taken = steps[local(cell)];
            if let Some(distance) = field.distance(cell) {
                let cost = taken + distance;
                if best.is_none_or(|(least, _)| cost < least) {
                    best = Some((cost, cell));
                }
                continue;
            }
            if taken == ENTRY_REACH {
                continue;
            }
            for next in self.beside(cell) {
                if self.is_open(next) && steps[local(next)] == u32::MAX {
                    steps[local(next)] = taken + 1;
                    parent[local(next)] = Some(cell);
                    queue.push_back(next);
                }
            }
        }
        let (_, entry) = best?;
        let mut way = vec![entry];
        while let Some(before) = parent[local(way[way.len() - 1])] {
            way.push(before);
        }
        way.reverse();
        Some(way)
    }

    /// The length in cells of the road route from the yard of `from` to the
    /// yard of `to`: the steps out of the yard to the road, along it, and into
    /// the other yard, from whichever cell of the first yard is nearest. None
    /// where either site is not in the city or no road joins them.
    pub fn route_length(&self, from: SiteId, to: SiteId) -> Option<u32> {
        let cells = self.site(from)?.cells;
        let field = self.field(to)?;
        if from == to {
            return Some(0);
        }
        let mut least = None;
        for row in cells.row..cells.row + cells.h {
            for col in cells.col..cells.col + cells.w {
                let Some(way) = self.lead(Cell::new(col, row), field) else { continue };
                let entry = way[way.len() - 1];
                let length = way.len() as u32 - 1 + field.distance(entry)?;
                least = Some(least.map_or(length, |least: u32| least.min(length)));
            }
        }
        least
    }
}

impl Look<'_> {
    /// The GPS line along `points`, in `color`, translucent over the road.
    pub fn route(&self, d: &mut DrawList, points: &[Vec2], color: Color) {
        d.stroke(points, LINE_WIDTH, color.with_alpha(LINE_ALPHA)).tag("route", 0);
    }
}

/// A distance field in the debug layer, for `--overlay`: in each cell in
/// `view` with a distance, an arrow from its middle toward the engine's
/// `step_from`, and the distance; each goal cell outlined. Each command is
/// tagged `field` with the cell's distance, as the engine's own drawing of a
/// field is, which draws every cell of the map: 40,000 for the city.
pub fn draw_field(d: &mut DrawList, city: &City, field: &DistanceField, view: Rect) {
    let span = |from: f32, length: f32, most: u32| {
        let first = (from / CELL).floor().max(0.0) as u32;
        let last = (((from + length) / CELL).floor().max(0.0) as u32).min(most.saturating_sub(1));
        first..=last
    };
    for row in span(view.y, view.h, city.rows) {
        for col in span(view.x, view.w, city.cols) {
            let cell = Cell::new(col, row);
            let Some(distance) = field.distance(cell) else { continue };
            let square = Rect::new(col as f32 * CELL, row as f32 * CELL, CELL, CELL);
            let mut debug = d.debug();
            if distance == 0 {
                debug.rect_outline(crate::look::grow(square, -3.0), FIELD_COLOR).tag("field", 0);
                continue;
            }
            if let Some(next) = field.step_from(cell) {
                let (dc, dr) = side(cell, next);
                let toward = vec2(dc as f32, dr as f32);
                let from = middle(cell);
                let tip = from + toward * 22.0;
                debug.line(from, tip, FIELD_COLOR).tag("field", distance);
                debug.rect(Rect::new(tip.x - 2.0, tip.y - 2.0, 4.0, 4.0), FIELD_COLOR).tag("field", distance);
            }
            debug.text(square.pos() + vec2(4.0, 4.0), distance.to_string(), FIELD_COLOR)
                .tag("field", distance);
        }
    }
}
