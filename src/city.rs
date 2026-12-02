//! The city of build step 3, read from `assets/city.map`, which
//! `scripts/make_city.py` writes: a grid of streets and avenues, blocks of
//! buildings, parks, parking lots, and the yards of 6 pickups (DF) and 6
//! drop-offs (RF). Each cell is [`CELL`] pixels a side.
//!
//! The map holds what each cell is; this module works out the rest from it once,
//! when the city is made: each block, building, park, lot and yard as a
//! rectangle, the trees, the straight runs of road and their painted lines, and
//! what stops a truck, and the distance field of each site, from which
//! [`crate::route`] finds the way there. In the state, a city is its map alone,
//! and it is made again from it when a state is read back.

use std::fmt;
use std::sync::Arc;

use engine::prelude::*;
use serde::{Deserialize, Serialize};

use crate::look::{Building, CURB, LIFT, Look, Roof, SIDEWALK, Style, grow};
use crate::palette::Family;
use crate::street::LOT_MARK_ALPHA;

/// The side of a cell, in world pixels: a street is one cell wide, an avenue two.
pub const CELL: f32 = 64.0;

/// The kind of the road's cells, the only kind a route goes along.
pub const ROAD: &str = "road";

/// The name of the map in `assets/city.map`.
pub const MAP: &str = "city";

/// How far inside a block's cells its ground starts: its sidewalk and curb.
pub const KERB: f32 = SIDEWALK + CURB;

/// The room round a building, inside its cells and inside its block's ground,
/// so two buildings side by side stand apart and a truck can tell them apart.
pub const BUILDING_ROOM: f32 = 6.0;

/// How far a pond sits inside its cells.
const POND_ROOM: f32 = 12.0;

/// How far a lot or a yard sits inside its cells and its block's ground.
const LOT_ROOM: f32 = 4.0;

/// How thick the walls outside the city are: thicker than a step's move.
const WALL: f32 = 1000.0;

/// How far a tree may stand from the middle of its cell, either way, and the
/// least and most radius of its crown.
const TREE_JITTER: f32 = 14.0;
const TREE_RADIUS: (f32, f32) = (13.0, 18.0);

/// The least and most height of a building's face, in pixels.
const HEIGHT: (f32, f32) = (6.0, 16.0);
const WAREHOUSE_HEIGHT: f32 = 12.0;

/// Painted lines: a lane dash and the gap after it, how far the lines stop
/// short of a crossing, and the bars of a crosswalk.
const DASH: f32 = 24.0;
const DASH_EVERY: f32 = 48.0;
const LANE_INSET: f32 = 32.0;
const CROSSWALK_FROM: f32 = 6.0;
const CROSSWALK_LENGTH: f32 = 18.0;
const CROSSWALK_BAR: f32 = 8.0;
const CROSSWALK_EVERY: f32 = 16.0;

/// The lines between parking spaces: one every this many pixels, this wide.
const BAY_EVERY: f32 = 32.0;
const BAY_LINE: f32 = 2.0;

/// The minimap: its side in pixels, and the room round it inside its frame.
pub const MINIMAP: f32 = 200.0;
pub const MINIMAP_ROOM: f32 = 8.0;

/// What a cell of the map is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Use {
    Road,
    Ground,
    Park,
    /// Park with a tree on it.
    Tree,
    Water,
    Lot,
    Building(Family),
    Warehouse,
    Pickup,
    Dropoff,
}

impl Use {
    fn of(kind: &str) -> Option<Use> {
        Some(match kind {
            "road" => Use::Road,
            "ground" => Use::Ground,
            "park" => Use::Park,
            "tree" => Use::Tree,
            "water" => Use::Water,
            "lot" => Use::Lot,
            "terracotta" => Use::Building(Family::Terracotta),
            "sand" => Use::Building(Family::Sand),
            "teal" => Use::Building(Family::Teal),
            "lilac" => Use::Building(Family::Lilac),
            "warehouse" => Use::Warehouse,
            "pickup" => Use::Pickup,
            "dropoff" => Use::Dropoff,
            _ => return None,
        })
    }
}

/// A rectangle of cells: its top-left column and row, and its size in cells.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cells {
    pub col: u32,
    pub row: u32,
    pub w: u32,
    pub h: u32,
}

impl Cells {
    /// Where it is in the world.
    pub fn rect(self) -> Rect {
        Rect::new(
            self.col as f32 * CELL,
            self.row as f32 * CELL,
            self.w as f32 * CELL,
            self.h as f32 * CELL,
        )
    }

    fn cols(self) -> std::ops::Range<u32> {
        self.col..self.col + self.w
    }

    fn rows(self) -> std::ops::Range<u32> {
        self.row..self.row + self.h
    }
}

/// What lies flat on a block's ground.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AreaKind {
    Park,
    Pond,
    Lot,
    Yard(SiteKind),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Area {
    pub kind: AreaKind,
    pub rect: Rect,
}

/// A pickup, where goods appear, or a drop-off, where they go.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SiteKind {
    Pickup,
    Dropoff,
}

/// A site by its kind and number, as the state names it.
///
/// As JSON: `{"kind":"dropoff","number":3}`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SiteId {
    pub kind: SiteKind,
    pub number: u32,
}

impl SiteId {
    pub const fn pickup(number: u32) -> SiteId {
        SiteId {
            kind: SiteKind::Pickup,
            number,
        }
    }

    pub const fn dropoff(number: u32) -> SiteId {
        SiteId {
            kind: SiteKind::Dropoff,
            number,
        }
    }

    /// What its marker says: `DF 1`, `RF 3`.
    pub fn label(self) -> String {
        let kind = match self.kind {
            SiteKind::Pickup => "DF",
            SiteKind::Dropoff => "RF",
        };
        format!("{kind} {}", self.number)
    }
}

/// A pickup or a drop-off: its yard, where a truck stops to load or unload,
/// numbered from 1 for each kind, north first.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Site {
    pub kind: SiteKind,
    pub number: u32,
    pub yard: Rect,
    /// The yard's cells, the goals of its distance field.
    pub cells: Cells,
}

impl Site {
    pub fn id(&self) -> SiteId {
        SiteId {
            kind: self.kind,
            number: self.number,
        }
    }

    /// What its marker says: `DF 1`, `RF 3`.
    pub fn label(&self) -> String {
        self.id().label()
    }
}

/// The distance field of each site, in the order of the sites: how many steps
/// along the road each cell is from the site's yard. Made once with the city
/// and shared by its copies, since the map does not change while the game runs.
#[derive(Clone, PartialEq)]
pub struct Fields(Arc<[DistanceField]>);

impl fmt::Debug for Fields {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Fields({} sites)", self.0.len())
    }
}

/// A straight run of road, one or two cells wide: east and west when it runs
/// `across`, north and south when not.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Band {
    pub cells: Cells,
    pub across: bool,
}

/// A line painted on the road or a lot.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Mark {
    /// A dash between lanes.
    Lane(Rect),
    /// The line down the middle of an avenue: the band it lies in.
    Center(Rect),
    /// A bar of a crosswalk.
    Crosswalk(Rect),
    /// A line between parking spaces.
    Bay(Rect),
}

impl Mark {
    pub fn rect(self) -> Rect {
        match self {
            Mark::Lane(rect) | Mark::Center(rect) | Mark::Crosswalk(rect) | Mark::Bay(rect) => rect,
        }
    }
}

/// The city: its map, and everything worked out from it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "Map", into = "Map")]
pub struct City {
    map: Map,
    /// Its size in cells, and in the world.
    pub cols: u32,
    pub rows: u32,
    pub world: Rect,
    /// Each block's cells, from the middle of the street round it.
    pub blocks: Vec<Cells>,
    pub areas: Vec<Area>,
    /// The buildings and the warehouses, each solid on its footprint.
    pub buildings: Vec<Building>,
    /// Where each tree's foot is, and its crown's radius.
    pub trees: Vec<(Vec2, f32)>,
    pub sites: Vec<Site>,
    pub roads: Vec<Band>,
    pub marks: Vec<Mark>,
    /// Every rectangle that stops a truck: the footprints, the ponds and the
    /// walls round the city.
    pub solids: Vec<Rect>,
    /// The solid on each cell, row by row, as an index into `solids`.
    solid_at: Vec<Option<u32>>,
    /// Whether each cell is road, row by row.
    road_at: Vec<bool>,
    /// The distance field of each site, by its index in `sites`.
    fields: Fields,
    /// Where the player's truck starts: the middle of the map's `start` cell.
    pub start: Vec2,
}

impl From<City> for Map {
    fn from(city: City) -> Map {
        city.map
    }
}

impl TryFrom<Map> for City {
    type Error = String;

    fn try_from(map: Map) -> Result<City, String> {
        City::new(map)
    }
}

impl City {
    /// The city of the game's assets. Panics if the map is not one a city can be
    /// made from, with what is wrong, which any test that makes a world catches.
    pub fn load() -> City {
        match City::new(Map::load::<crate::World>(MAP)) {
            Ok(city) => city,
            Err(error) => panic!("assets/city.map: {error}"),
        }
    }

    /// Works out a city from a map, or says what about the map is wrong.
    pub fn new(map: Map) -> Result<City, String> {
        let (cols, rows) = (map.width(), map.height());
        let mut uses = Vec::with_capacity((cols * rows) as usize);
        for row in 0..rows {
            for col in 0..cols {
                let kind = map.kind(Cell::new(col, row)).unwrap_or("");
                let Some(cell) = Use::of(kind) else {
                    return Err(format!("cell {col},{row} is `{kind}`, which a city has no use for"));
                };
                uses.push(cell);
            }
        }
        let at = |col: u32, row: u32| uses[(row * cols + col) as usize];
        let world = Rect::new(0.0, 0.0, cols as f32 * CELL, rows as f32 * CELL);

        // Blocks: everything between the roads, each a rectangle.
        let block_regions = regions(cols, rows, |col, row| (at(col, row) != Use::Road).then_some(0));
        let mut block_of = vec![usize::MAX; uses.len()];
        let mut blocks = Vec::new();
        for region in &block_regions {
            if !region.is_rectangle() {
                return Err(format!("the block at {} is not a rectangle", region.corner()));
            }
            for row in region.cells.rows() {
                for col in region.cells.cols() {
                    block_of[(row * cols + col) as usize] = blocks.len();
                }
            }
            blocks.push(region.cells);
        }
        let ground_of = |cells: Cells| {
            let block = blocks[block_of[(cells.row * cols + cells.col) as usize]];
            grow(block.rect(), -KERB)
        };

        // What lies on the blocks, each kind of thing in its own regions.
        let group = |cell: Use| -> Option<u8> {
            Some(match cell {
                Use::Road | Use::Ground => return None,
                Use::Park | Use::Tree => 0,
                Use::Water => 1,
                Use::Lot => 2,
                Use::Pickup => 3,
                Use::Dropoff => 4,
                Use::Warehouse => 5,
                Use::Building(family) => 6 + family as u8,
            })
        };
        let things = regions(cols, rows, |col, row| group(at(col, row)));
        let mut areas = Vec::new();
        let mut buildings = Vec::new();
        let mut sites: Vec<Site> = Vec::new();
        let mut solids = Vec::new();
        let mut solid_at = vec![None; uses.len()];
        let mut ponds = Vec::new();
        for region in &things {
            let cells = region.cells;
            let first = at(cells.col, cells.row);
            let first = if first == Use::Tree { Use::Park } else { first };
            if first != Use::Park && !region.is_rectangle() {
                return Err(format!("the {first:?} at {} is not a rectangle", region.corner()));
            }
            let ground = ground_of(cells);
            let mut solid = |rect: Rect, solids: &mut Vec<Rect>| {
                for row in cells.rows() {
                    for col in cells.cols() {
                        solid_at[(row * cols + col) as usize] = Some(solids.len() as u32);
                    }
                }
                solids.push(rect);
            };
            match first {
                Use::Park => areas.push(Area {
                    kind: AreaKind::Park,
                    rect: clip(cells.rect(), ground),
                }),
                Use::Water => {
                    let pond = clip(grow(cells.rect(), -POND_ROOM), grow(ground, -LOT_ROOM));
                    ponds.push(pond);
                    solid(pond, &mut solids);
                }
                Use::Lot | Use::Pickup | Use::Dropoff => {
                    let rect = clip(grow(cells.rect(), -LOT_ROOM), grow(ground, -LOT_ROOM));
                    let kind = match first {
                        Use::Lot => AreaKind::Lot,
                        Use::Pickup => AreaKind::Yard(SiteKind::Pickup),
                        _ => AreaKind::Yard(SiteKind::Dropoff),
                    };
                    areas.push(Area { kind, rect });
                    if let AreaKind::Yard(kind) = kind {
                        let number = sites.iter().filter(|site| site.kind == kind).count() as u32 + 1;
                        sites.push(Site {
                            kind,
                            number,
                            yard: rect,
                            cells,
                        });
                    }
                }
                Use::Warehouse | Use::Building(_) => {
                    let rect = clip(grow(cells.rect(), -BUILDING_ROOM), grow(ground, -BUILDING_ROOM));
                    let hash = mix(cells.col, cells.row);
                    let building = if let Use::Building(family) = first {
                        let span = HEIGHT.1 - HEIGHT.0;
                        Building {
                            rect,
                            height: HEIGHT.0 + (hash % 1000) as f32 / 999.0 * span,
                            family,
                            roof: match (hash / 1000) % 3 {
                                0 => Roof::Plain,
                                1 => Roof::Unit,
                                _ => Roof::Inset,
                            },
                        }
                    } else {
                        // A warehouse takes the family that goes with its yard.
                        let beside = |kind: Use| touches(cells, cols, rows, |col, row| at(col, row) == kind);
                        let family = if beside(Use::Dropoff) {
                            Family::Teal
                        } else if beside(Use::Pickup) {
                            Family::Terracotta
                        } else {
                            Family::Sand
                        };
                        Building {
                            rect,
                            height: WAREHOUSE_HEIGHT,
                            family,
                            roof: Roof::Inset,
                        }
                    };
                    buildings.push(building);
                    solid(rect, &mut solids);
                }
                _ => unreachable!("only parks may be other than rectangles"),
            }
        }
        if !ponds.is_empty() {
            areas.extend(ponds.into_iter().map(|rect| Area {
                kind: AreaKind::Pond,
                rect,
            }));
        }
        solids.extend(walls(world));

        let mut trees = Vec::new();
        for row in 0..rows {
            for col in 0..cols {
                if at(col, row) == Use::Tree {
                    let hash = mix(col, row);
                    let jitter = |of: u32| (of % 1000) as f32 / 999.0 * 2.0 - 1.0;
                    let middle = Cells { col, row, w: 1, h: 1 }.rect().center();
                    let pos = middle + vec2(jitter(hash), jitter(hash / 1000)) * TREE_JITTER;
                    let radius = TREE_RADIUS.0 + (hash / 1_000_000 % 100) as f32 / 99.0 * (TREE_RADIUS.1 - TREE_RADIUS.0);
                    trees.push((pos, radius));
                }
            }
        }

        let roads = bands(cols, rows, |col, row| at(col, row) == Use::Road);
        let mut marks = road_marks(&roads);
        for area in &areas {
            if area.kind == AreaKind::Lot {
                marks.extend(bays(area.rect));
            }
        }

        let Some(start) = map.spawns_of("start").next() else {
            return Err("has no `start` spawn".to_string());
        };
        if at(start.col, start.row) != Use::Road {
            return Err(format!("its start, at {start}, is not on the road"));
        }
        let start = Cells {
            col: start.col,
            row: start.row,
            w: 1,
            h: 1,
        }
        .rect()
        .center();

        let fields = (sites.iter())
            .map(|site| {
                let goals: Vec<Cell> = (site.cells.rows())
                    .flat_map(|row| site.cells.cols().map(move |col| Cell::new(col, row)))
                    .collect();
                map.distance_field(&goals, &[ROAD], Neighbors::Four)
            })
            .collect();

        Ok(City {
            map,
            cols,
            rows,
            world,
            blocks,
            areas,
            buildings,
            trees,
            sites,
            roads,
            marks,
            solids,
            solid_at,
            road_at: uses.iter().map(|&cell| cell == Use::Road).collect(),
            fields: Fields(fields),
            start,
        })
    }

    /// Whether the cell at `col`, `row` is road; false off the map.
    pub fn is_road(&self, col: i64, row: i64) -> bool {
        (0..i64::from(self.cols)).contains(&col)
            && (0..i64::from(self.rows)).contains(&row)
            && self.road_at[(row * i64::from(self.cols) + col) as usize]
    }

    pub fn map(&self) -> &Map {
        &self.map
    }

    /// The index in `sites` of the site `id` names, if the city has it.
    pub fn site_index(&self, id: SiteId) -> Option<usize> {
        self.sites.iter().position(|site| site.id() == id)
    }

    pub fn site(&self, id: SiteId) -> Option<&Site> {
        self.site_index(id).map(|index| &self.sites[index])
    }

    /// Every site's id, the pickups first, each kind by its number.
    pub fn site_ids(&self) -> Vec<SiteId> {
        let mut ids: Vec<SiteId> = self.sites.iter().map(Site::id).collect();
        ids.sort_unstable();
        ids
    }

    /// The distance field of a site's yard over the road, four ways.
    pub fn field(&self, id: SiteId) -> Option<&DistanceField> {
        self.site_index(id).map(|index| &self.fields.0[index])
    }

    /// Whether a cell is on the map and nothing solid stands on it.
    pub fn is_open(&self, cell: Cell) -> bool {
        cell.col < self.cols && cell.row < self.rows && self.solid_at[(cell.row * self.cols + cell.col) as usize].is_none()
    }

    /// What a cell is, or `None` off the map.
    pub fn use_at(&self, col: u32, row: u32) -> Option<Use> {
        (col < self.cols && row < self.rows)
            .then(|| self.map.kind(Cell::new(col, row)).and_then(Use::of))
            .flatten()
    }

    /// The cell a point of the world is on, if it is on the map.
    pub fn cell_at(&self, point: Vec2) -> Option<(u32, u32)> {
        if point.x < 0.0 || point.y < 0.0 {
            return None;
        }
        let (col, row) = ((point.x / CELL) as u32, (point.y / CELL) as u32);
        (col < self.cols && row < self.rows).then_some((col, row))
    }

    /// The solids that may touch `rect`: those on the cells it covers, and the
    /// walls round the city.
    pub fn solids_near(&self, rect: Rect) -> Vec<Rect> {
        let span = |from: f32, to: f32, most: u32| {
            let first = (from / CELL).floor().max(0.0) as u32;
            let last = ((to / CELL).floor().max(0.0) as u32).min(most.saturating_sub(1));
            first..=last
        };
        let mut near: Vec<u32> = Vec::new();
        for row in span(rect.y, rect.bottom(), self.rows) {
            for col in span(rect.x, rect.right(), self.cols) {
                if let Some(solid) = self.solid_at[(row * self.cols + col) as usize] {
                    near.push(solid);
                }
            }
        }
        near.sort_unstable();
        near.dedup();
        let walls = self.solids.len() - 4..self.solids.len();
        near.into_iter()
            .map(|solid| solid as usize)
            .chain(walls)
            .map(|solid| self.solids[solid])
            .collect()
    }

    /// The ground of a block: inside its sidewalk.
    pub fn ground(block: Cells) -> Rect {
        grow(block.rect(), -KERB)
    }

    /// Everything flat in `view`: the blocks, what lies on them and the lines,
    /// then each site's marker. The road is the clear under them.
    pub fn draw_ground(&self, d: &mut DrawList, look: &Look, view: Rect) {
        for &block in &self.blocks {
            if block.rect().overlaps(view) {
                look.block(d, City::ground(block));
            }
        }
        for area in self.areas.iter().filter(|area| area.rect.overlaps(view)) {
            match area.kind {
                AreaKind::Park => look.grass(d, area.rect),
                AreaKind::Pond => look.pond(d, area.rect),
                AreaKind::Lot => look.lot(d, area.rect),
                AreaKind::Yard(kind) => {
                    look.lot(d, area.rect);
                    look.yard_edge(d, area.rect, site_color(look, kind));
                }
            }
        }
        for mark in self.marks.iter().filter(|mark| mark.rect().overlaps(view)) {
            match *mark {
                Mark::Lane(rect) | Mark::Crosswalk(rect) => look.marking(d, rect, 255),
                Mark::Center(rect) => look.center_band(d, rect),
                Mark::Bay(rect) => look.marking(d, rect, LOT_MARK_ALPHA),
            }
        }
        for site in &self.sites {
            if grow(site.yard, 60.0).overlaps(view) {
                look.marker(d, site.yard.center(), &site.label(), site_color(look, site.kind));
            }
        }
    }

    /// The buildings and trees that may show in `view`, by index, for the order
    /// things that stand up are drawn in. A roof leans up and to the right.
    pub fn standing_in(&self, view: Rect) -> (Vec<usize>, Vec<usize>) {
        let lean = -LIFT.y * HEIGHT.1 + 12.0;
        let reach = Rect::new(view.x - lean, view.y - 12.0, view.w + lean + 12.0, view.h + lean + 12.0);
        let buildings = (0..self.buildings.len())
            .filter(|&id| self.buildings[id].rect.overlaps(reach))
            .collect();
        let trees = (0..self.trees.len())
            .filter(|&id| reach.contains(self.trees[id].0))
            .collect();
        (buildings, trees)
    }

    /// Where the point `point` of the city is on the minimap in `frame`.
    pub fn minimap_at(&self, frame: Rect, point: Vec2) -> Vec2 {
        let scale = MINIMAP / (self.cols.max(self.rows) as f32 * CELL);
        grow(frame, -MINIMAP_ROOM).pos() + point * scale
    }

    /// The whole city small, in `frame`'s top-right: the roads, the parks and
    /// ponds, the sites, the view, the route to the target and the truck. The
    /// target's dot is larger, in a ring. Every part is tagged `minimap`.
    pub fn draw_minimap(&self, d: &mut DrawList, look: &Look, frame: Rect, view: Rect, truck: Vec2, route: Option<(SiteId, &[Vec2])>) {
        let p = look.palette;
        let scale = MINIMAP / (self.cols.max(self.rows) as f32 * CELL);
        let inner = grow(frame, -MINIMAP_ROOM);
        let at = |point: Vec2| self.minimap_at(frame, point);
        let small = |rect: Rect| Rect::new(inner.x + rect.x * scale, inner.y + rect.y * scale, rect.w * scale, rect.h * scale);
        d.round_rect(frame, MINIMAP_ROOM * 1.5, p.ink).tag("minimap", 0);
        d.rect(small(self.world), p.sidewalk).tag("minimap", 1);
        for band in &self.roads {
            d.rect(small(band.cells.rect()), p.road).tag("minimap", 2);
        }
        for area in &self.areas {
            let color = match area.kind {
                AreaKind::Park => p.grass,
                AreaKind::Pond => p.water,
                AreaKind::Lot | AreaKind::Yard(_) => continue,
            };
            d.rect(small(area.rect), color).tag("minimap", 3);
        }
        let view = small(view);
        let edge = 1.0;
        for side in [
            Rect::new(view.x, view.y, view.w, edge),
            Rect::new(view.x, view.bottom() - edge, view.w, edge),
            Rect::new(view.x, view.y, edge, view.h),
            Rect::new(view.right() - edge, view.y, edge, view.h),
        ] {
            d.rect(side, p.ink).tag("minimap", 4);
        }
        if let Some((target, points)) = route {
            let small: Vec<Vec2> = points.iter().map(|&point| at(point)).collect();
            d.stroke(&small, 2.5, site_color(look, target.kind)).tag("minimap", 7);
        }
        for site in &self.sites {
            let color = site_color(look, site.kind);
            let center = at(site.yard.center());
            if route.is_some_and(|(target, _)| target == site.id()) {
                d.ellipse(center, 8.0, 8.0, p.ink).tag("minimap", 8);
                d.ellipse(center, 6.0, 6.0, color).tag("minimap", 8);
            } else {
                d.ellipse(center, 4.0, 4.0, color).tag("minimap", 5);
            }
        }
        d.ellipse(at(truck), 4.0, 4.0, p.ink).tag("minimap", 6);
        d.ellipse(at(truck), 2.5, 2.5, p.trailer).tag("minimap", 6);
    }
}

/// The color of a site's kind: the palette's pickup or drop-off.
pub fn site_color(look: &Look, kind: SiteKind) -> Color {
    match kind {
        SiteKind::Pickup => look.palette.pickup,
        SiteKind::Dropoff => look.palette.dropoff,
    }
}

/// The part of `rect` inside `within`, which may be empty.
pub fn clip(rect: Rect, within: Rect) -> Rect {
    let (x, y) = (rect.x.max(within.x), rect.y.max(within.y));
    let (right, bottom) = (rect.right().min(within.right()), rect.bottom().min(within.bottom()));
    Rect::new(x, y, (right - x).max(0.0), (bottom - y).max(0.0))
}

/// What stops a truck at the city's edge: four walls just outside it.
pub fn walls(world: Rect) -> [Rect; 4] {
    [
        Rect::new(-WALL, -WALL, world.w + WALL * 2.0, WALL),
        Rect::new(-WALL, world.h, world.w + WALL * 2.0, WALL),
        Rect::new(-WALL, 0.0, WALL, world.h),
        Rect::new(world.w, 0.0, WALL, world.h),
    ]
}

/// A number from a cell, the same every time, for what the map leaves to
/// chance: a building's height and roof, where a tree stands.
fn mix(col: u32, row: u32) -> u32 {
    let mut hash = col.wrapping_mul(0x9E37_79B1) ^ row.wrapping_mul(0x85EB_CA77);
    hash ^= hash >> 15;
    hash = hash.wrapping_mul(0x2C1B_3C6D);
    hash ^= hash >> 12;
    hash = hash.wrapping_mul(0x297A_2D39);
    hash ^ (hash >> 15)
}

/// A region of the map: cells of one group joined side by side.
struct Region {
    /// The rectangle round it.
    cells: Cells,
    /// How many cells it has.
    count: u32,
}

impl Region {
    fn is_rectangle(&self) -> bool {
        self.count == self.cells.w * self.cells.h
    }

    fn corner(&self) -> String {
        format!("{},{}", self.cells.col, self.cells.row)
    }
}

/// The regions of the cells `group` puts in a group, each of cells of one group
/// joined side by side, in the order of their first cells, row by row.
fn regions(cols: u32, rows: u32, group: impl Fn(u32, u32) -> Option<u8>) -> Vec<Region> {
    let mut seen = vec![false; (cols * rows) as usize];
    let mut found = Vec::new();
    let mut stack = Vec::new();
    for row in 0..rows {
        for col in 0..cols {
            let index = (row * cols + col) as usize;
            let Some(kind) = group(col, row) else { continue };
            if seen[index] {
                continue;
            }
            seen[index] = true;
            stack.push((col, row));
            let (mut low, mut high) = ((col, row), (col, row));
            let mut count = 0;
            while let Some((c, r)) = stack.pop() {
                count += 1;
                low = (low.0.min(c), low.1.min(r));
                high = (high.0.max(c), high.1.max(r));
                let next = [
                    (c.wrapping_sub(1), r),
                    (c + 1, r),
                    (c, r.wrapping_sub(1)),
                    (c, r + 1),
                ];
                for (nc, nr) in next {
                    if nc < cols && nr < rows {
                        let at = (nr * cols + nc) as usize;
                        if !seen[at] && group(nc, nr) == Some(kind) {
                            seen[at] = true;
                            stack.push((nc, nr));
                        }
                    }
                }
            }
            found.push(Region {
                cells: Cells {
                    col: low.0,
                    row: low.1,
                    w: high.0 - low.0 + 1,
                    h: high.1 - low.1 + 1,
                },
                count,
            });
        }
    }
    found
}

/// Whether a cell beside a rectangle of cells, on one of its four sides, is one
/// `is` picks.
fn touches(cells: Cells, cols: u32, rows: u32, is: impl Fn(u32, u32) -> bool) -> bool {
    let above = cells.row.checked_sub(1);
    let below = (cells.row + cells.h < rows).then_some(cells.row + cells.h);
    let left = cells.col.checked_sub(1);
    let right = (cells.col + cells.w < cols).then_some(cells.col + cells.w);
    cells.cols().any(|col| above.is_some_and(|row| is(col, row)) || below.is_some_and(|row| is(col, row)))
        || cells.rows().any(|row| left.is_some_and(|col| is(col, row)) || right.is_some_and(|col| is(col, row)))
}

/// The road as straight runs: every run of three cells or more along a row,
/// those of rows side by side with the same ends joined, and the same down the
/// columns. A road cell in neither is a band of its own.
fn bands(cols: u32, rows: u32, road: impl Fn(u32, u32) -> bool) -> Vec<Band> {
    // Runs along one line: (line, from, length).
    let runs = |lines: u32, along: u32, is: &dyn Fn(u32, u32) -> bool| {
        let mut runs: Vec<(u32, u32, u32)> = Vec::new();
        for line in 0..lines {
            let mut at = 0;
            while at < along {
                if !is(line, at) {
                    at += 1;
                    continue;
                }
                let from = at;
                while at < along && is(line, at) {
                    at += 1;
                }
                if at - from >= 3 {
                    runs.push((line, from, at - from));
                }
            }
        }
        // Runs with the same ends on lines side by side are one band.
        runs.sort_by_key(|&(line, from, length)| (from, length, line));
        let mut joined: Vec<(u32, u32, u32, u32)> = Vec::new();
        for (line, from, length) in runs {
            match joined.last_mut() {
                Some(last) if last.1 == from && last.2 == length && last.0 + last.3 == line => last.3 += 1,
                _ => joined.push((line, from, length, 1)),
            }
        }
        joined
    };
    let mut found = Vec::new();
    let mut covered = vec![false; (cols * rows) as usize];
    for (row, col, w, h) in runs(rows, cols, &|row, col| road(col, row)) {
        found.push(Band {
            cells: Cells { col, row, w, h },
            across: true,
        });
    }
    for (col, row, h, w) in runs(cols, rows, &|col, row| road(col, row)) {
        found.push(Band {
            cells: Cells { col, row, w, h },
            across: false,
        });
    }
    for band in &found {
        for row in band.cells.rows() {
            for col in band.cells.cols() {
                covered[(row * cols + col) as usize] = true;
            }
        }
    }
    for row in 0..rows {
        for col in 0..cols {
            if road(col, row) && !covered[(row * cols + col) as usize] {
                found.push(Band {
                    cells: Cells { col, row, w: 1, h: 1 },
                    across: true,
                });
            }
        }
    }
    found
}

/// The lines on each band of road: lane dashes, an avenue's center line, and a
/// crosswalk at each end that meets a crossing road.
fn road_marks(roads: &[Band]) -> Vec<Mark> {
    let mut marks = Vec::new();
    for band in roads {
        let cells = band.cells;
        // In the band's own terms: `along` it from `start` for `length` cells,
        // `wide` cells across from `side`.
        let (start, length, side, wide) = if band.across {
            (cells.col, cells.w, cells.row, cells.h)
        } else {
            (cells.row, cells.h, cells.col, cells.w)
        };
        if wide > 2 || length < 3 {
            continue;
        }
        // Where crossing bands cut it, as ranges along it.
        let mut cuts: Vec<(u32, u32)> = roads
            .iter()
            .filter(|other| other.across != band.across)
            .filter_map(|other| {
                let o = other.cells;
                let (o_start, o_length, o_side, o_wide) = if band.across {
                    (o.col, o.w, o.row, o.h)
                } else {
                    (o.row, o.h, o.col, o.w)
                };
                // The other runs across this one: it spans all of its width,
                // and lies within its length.
                let spans = o_side <= side && side + wide <= o_side + o_wide;
                let within = o_start < start + length && start < o_start + o_length;
                (spans && within).then_some((o_start.max(start), (o_start + o_length).min(start + length)))
            })
            .collect();
        cuts.sort_unstable();
        // The stretches between the cuts, and whether each end meets a crossing.
        let mut stretches = Vec::new();
        let mut at = start;
        let mut after_cut = false;
        for (from, to) in cuts {
            if from > at {
                stretches.push((at, from, after_cut, true));
            }
            at = at.max(to);
            after_cut = true;
        }
        if at < start + length {
            stretches.push((at, start + length, after_cut, false));
        }
        let place = |along: f32, across: f32, long: f32, thick: f32| {
            if band.across {
                Rect::new(along, across, long, thick)
            } else {
                Rect::new(across, along, thick, long)
            }
        };
        let side_px = side as f32 * CELL;
        let wide_px = wide as f32 * CELL;
        for (from, to, cut_before, cut_after) in stretches {
            let (from, to) = (from as f32 * CELL, to as f32 * CELL);
            // Crosswalks: bars across the road, just short of each crossing.
            let mut crosswalk = |at: f32| {
                let mut bar = side_px + 4.0;
                while bar + CROSSWALK_BAR <= side_px + wide_px - 4.0 {
                    marks.push(Mark::Crosswalk(place(at, bar, CROSSWALK_LENGTH, CROSSWALK_BAR)));
                    bar += CROSSWALK_EVERY;
                }
            };
            if cut_before {
                crosswalk(from + CROSSWALK_FROM);
            }
            if cut_after {
                crosswalk(to - CROSSWALK_FROM - CROSSWALK_LENGTH);
            }
            let (first, last) = (from + LANE_INSET, to - LANE_INSET);
            if last - first < DASH {
                continue;
            }
            let lanes: &[f32] = if wide == 1 { &[0.5] } else { &[0.25, 0.75] };
            for &lane in lanes {
                let middle = side_px + wide_px * lane;
                let mut dash = first;
                while dash + DASH <= last {
                    marks.push(Mark::Lane(place(dash, middle - 1.5, DASH, 3.0)));
                    dash += DASH_EVERY;
                }
            }
            if wide == 2 {
                marks.push(Mark::Center(place(first, side_px + wide_px / 2.0 - 3.0, last - first, 6.0)));
            }
        }
    }
    marks
}

/// The lines between parking spaces along the long sides of a lot.
fn bays(lot: Rect) -> Vec<Mark> {
    let mut marks = Vec::new();
    let across = lot.w >= lot.h;
    let (start, length, side, wide) = if across {
        (lot.x, lot.w, lot.y, lot.h)
    } else {
        (lot.y, lot.h, lot.x, lot.w)
    };
    let deep = (wide * 0.3).min(38.0);
    let rows: &[f32] = if wide >= 100.0 {
        &[0.0, 1.0]
    } else {
        &[0.0]
    };
    for &row in rows {
        let at = side + 6.0 + row * (wide - deep - 12.0);
        let mut line = start + 14.0;
        while line + BAY_LINE <= start + length - 14.0 {
            let rect = if across {
                Rect::new(line, at, BAY_LINE, deep)
            } else {
                Rect::new(at, line, deep, BAY_LINE)
            };
            marks.push(Mark::Bay(rect));
            line += BAY_EVERY;
        }
    }
    marks
}

/// The style's look of a thing over the ground, for `Look`.
impl Look<'_> {
    /// A park's grass.
    pub fn grass(&self, d: &mut DrawList, rect: Rect) {
        match self.style {
            Style::Flat => {
                d.round_rect(rect, 10.0, self.palette.grass);
            }
            Style::TopDown => {
                d.rect(rect, self.palette.grass);
            }
        }
    }

    /// A pond, with a rim in the top-down style.
    pub fn pond(&self, d: &mut DrawList, rect: Rect) {
        let p = self.palette;
        let radius = (rect.h / 2.0).min(20.0);
        if self.style == Style::TopDown {
            d.round_rect(grow(rect, 5.0), radius + 5.0, p.sidewalk);
        }
        d.round_rect(rect, radius, p.water);
    }

    /// The edge of a site's yard, in the site's color.
    pub fn yard_edge(&self, d: &mut DrawList, rect: Rect, color: Color) {
        let r = grow(rect, -4.0);
        let corners = [r.pos(), vec2(r.right(), r.y), vec2(r.right(), r.bottom()), vec2(r.x, r.bottom())];
        d.stroke(&corners, 3.0, color).closed().tag("marker", 0);
    }

    /// An avenue's center line in the band `rect`, six pixels thick: one line in
    /// the flat style, two in the top-down one.
    pub fn center_band(&self, d: &mut DrawList, rect: Rect) {
        let lane = self.palette.lane;
        let across = rect.w >= rect.h;
        let part = |from: f32, thick: f32| {
            if across {
                Rect::new(rect.x, rect.y + from, rect.w, thick)
            } else {
                Rect::new(rect.x + from, rect.y, thick, rect.h)
            }
        };
        match self.style {
            Style::Flat => {
                d.rect(part(1.0, 4.0), lane);
            }
            Style::TopDown => {
                d.rect(part(0.0, 2.0), lane);
                d.rect(part(4.0, 2.0), lane);
            }
        }
    }
}
