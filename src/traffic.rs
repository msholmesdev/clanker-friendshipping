//! Traffic: cars that drive themselves round the city, each to a road cell
//! picked at random and then on to the next, on the right-hand side of the
//! road. They are not the bots of step 8, which drive trucks for pay; they are
//! the city's own, there to be driven round.
//!
//! A trip is the cells of the road from where a car is to where it goes, found
//! by A* with a cost for each turn, so it keeps to a street rather than
//! zigzag, and with no turning back but at a dead end. The cells become a line
//! through the middle of the right-hand lane: in a street a quarter of its
//! width right of its middle, in an avenue the middle of its right-hand cell.
//! Its corners are rounded into bends, and a car moves along that line, so it
//! never leaves its lane and never meets a building.
//!
//! A car keeps to `cruise`, slows for each bend, and slows and stops for
//! whatever is on its way ahead: other cars, and the truck, where it is and
//! where it will be in the next second when it crosses the car's way. It stops
//! farther short of the truck than of a car, so the truck has room to drive
//! round it. A car that is itself in the truck's way, and does not face it,
//! drives on out of it instead, and the auto-steer waits for it, so the two
//! never wait for each other. Where cars wait for each other in a ring, at a
//! crossing, one goes first: the lowest id of those that wait only for where
//! the next car will be, not for where it stands; and where each has the
//! next car itself on its way, they all go as far as they can. A car never
//! moves into the truck, nor into a car ahead of it, so they never pile up
//! on each other; the truck bumps off a car as off a wall.
//!
//! Cars live near the truck, within `reach` cells: one that falls farther
//! behind, out of view, is gone, and a new one comes on a road out of view, so
//! there are `count` round the truck wherever it drives.

use std::cmp::Reverse;
use std::collections::BinaryHeap;
use std::f32::consts::PI;

use engine::prelude::*;
use serde::{Deserialize, Serialize};

use crate::city::{CELL, City};
use crate::collide::{TurnedBox, way_out_of_box};
use crate::look::grow;
use crate::palette::Family;

/// Half a car's length and half its width: a car is 28 × 14.
pub const CAR_HALF: Vec2 = vec2(14.0, 7.0);

/// The most radius of a bend at a corner, in pixels.
pub const BEND: f32 = 26.0;

/// How much of its way a car has planned ahead before it plans its next trip.
const PLANNED: f32 = 6.0 * CELL;

/// Room either side of a car's way, past its half width, that must be clear.
const ROOM: f32 = 2.0;

/// How far a car may come into one ahead of it, a touch: its corners swing
/// out round a bend, and two cars that touch never hold each other for good.
const TOUCH: f32 = 1.0;

/// How much farther short of the truck than `gap` a car stops, so the truck
/// has room to drive round it.
const TRUCK_ROOM: f32 = 30.0;

/// The seconds ahead a car looks for where the truck will be, when the truck
/// crosses its way.
const TRUCK_SOON: [f32; 3] = [0.3, 0.6, 0.9];

/// The truck, among the indexes of the cars, in who waits for whom.
const TRUCK_NODE: usize = usize::MAX;

/// How many cells round a trip's two ends A* searches.
const SEARCH_ROOM: i64 = 6;

/// The cost of a cell, of a turn, and of turning back at a dead end, in A*.
const STEP_COST: u32 = 2;
const TURN_COST: u32 = 3;
const BACK_COST: u32 = 8;

/// How many destinations a car tries before it gives up on a trip, and how
/// many places a step tries for a new car.
const TRIP_TRIES: u32 = 8;
const SPAWN_TRIES: u32 = 3;

/// The colors of the cars, the families of the buildings.
const FAMILIES: [Family; 4] = [Family::Terracotta, Family::Sand, Family::Teal, Family::Lilac];

/// The four ways along the grid: east, south, west, north.
const DIRS: [Dir; 4] = [(1, 0), (0, 1), (-1, 0), (0, -1)];

/// A way along the grid, a column and a row step, one of [`DIRS`].
pub type Dir = (i64, i64);

/// A cell as a signed column and row, so a step off the map is a cell too.
pub type Spot = (i64, i64);

/// How the cars drive, the `[traffic]` table of `tuning.toml`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TrafficTuning {
    /// How many cars drive round the truck, and how many cells from it they
    /// live.
    pub count: u32,
    pub reach: u32,
    /// Pixels a second on a straight road.
    pub cruise: f32,
    /// Pixels a second squared speeding up, and braking.
    pub accel: f32,
    pub brake: f32,
    /// Pixels a second squared across the way round a bend, which sets how
    /// slow a car takes a corner.
    pub lateral: f32,
    /// Pixels a car keeps between its nose and what is ahead.
    pub gap: f32,
    /// The fewest and most cells, as the crow flies, a trip goes.
    pub trip_min: u32,
    pub trip_max: u32,
}

/// A car.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Car {
    pub id: u32,
    /// Its middle, its heading in radians, clockwise from facing +x, and its
    /// speed along its way.
    pub pos: Vec2,
    pub heading: f32,
    pub speed: f32,
    pub family: Family,
    /// Its way ahead, a line along its lane with the corners rounded, and how
    /// far along it the car is.
    pub path: Vec<Vec2>,
    pub done: f32,
    /// The cell its path ends in, the way it goes there, and how many trips
    /// it has planned.
    pub dest: Spot,
    pub dir: Dir,
    pub trips: u32,
    /// Whether the nearest thing on its way that it slows for is the truck.
    pub for_truck: bool,
}

impl Car {
    /// Its box.
    pub fn body(&self) -> TurnedBox {
        TurnedBox {
            middle: self.pos,
            half: CAR_HALF,
            heading: self.heading,
        }
    }

    /// The upright rectangle round it, which is what stops the truck.
    pub fn bounds(&self) -> Rect {
        self.body().bounds()
    }

    /// The way it faces.
    pub fn forward(&self) -> Vec2 {
        Vec2::from_angle(self.heading)
    }

    /// How far it has left of its way.
    pub fn left(&self) -> f32 {
        length(&self.path) - self.done
    }
}

/// What may be on a car's way.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Owner {
    Truck,
    Car(u32),
}

/// A round part of something on the road: its middle, its radius, and whose;
/// and, for where something will soon be rather than where it is, the way it
/// goes, so a car behind it going the same way does not stop for it.
#[derive(Clone, Copy, Debug)]
struct Blob {
    at: Vec2,
    radius: f32,
    owner: Owner,
    soon: Option<Vec2>,
}

/// The cars, and where new ones come from.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Traffic {
    pub cars: Vec<Car>,
    pub rng: Rng,
    pub ids: Ids,
    /// The car the auto-steer slowed for last step, if any: the truck waits
    /// for it.
    pub truck_waits_for: Option<u32>,
}

impl Traffic {
    /// No cars yet: [`Traffic::fill`] brings them.
    pub fn new(seed: u64) -> Traffic {
        Traffic {
            cars: Vec::new(),
            rng: Rng::new(seed ^ 0x7a2f_f1c0_c4a5_5e11),
            ids: Ids::new(),
            truck_waits_for: None,
        }
    }

    /// Brings the cars up to `count` round `center`: at the start of a world
    /// anywhere but near the truck, `first`; later only out of `view`, so no
    /// car appears where the player looks.
    pub fn fill(&mut self, city: &City, center: Vec2, view: Rect, tuning: &TrafficTuning, first: bool) {
        let tries = if first { tuning.count * 30 } else { SPAWN_TRIES };
        for _ in 0..tries {
            if self.cars.len() >= tuning.count as usize {
                return;
            }
            self.spawn(city, center, view, tuning, first);
        }
    }

    /// Tries once to put a car on a road cell near `center`.
    fn spawn(&mut self, city: &City, center: Vec2, view: Rect, tuning: &TrafficTuning, first: bool) {
        let reach = tuning.reach.max(1) as i32;
        let (col, row) = ((center.x / CELL).floor() as i64, (center.y / CELL).floor() as i64);
        let cell = (
            col + i64::from(self.rng.range_i32(-reach, reach + 1)),
            row + i64::from(self.rng.range_i32(-reach, reach + 1)),
        );
        let middle = vec2((cell.0 as f32 + 0.5) * CELL, (cell.1 as f32 + 0.5) * CELL);
        if !city.is_road(cell.0, cell.1) || (middle - center).length() > reach as f32 * CELL {
            return;
        }
        let dirs: Vec<Dir> = DIRS.into_iter().filter(|&dir| city.is_road(cell.0 + dir.0, cell.1 + dir.1)).collect();
        if dirs.is_empty() {
            return;
        }
        let dir = dirs[self.rng.index(dirs.len())];
        let at = on(dir, lane(city, cell, dir), along_middle(cell, dir));
        let near_truck = (at - center).length() < 5.0 * CELL;
        let seen = grow(view, CELL).contains(at);
        if near_truck || (seen && !first) || self.cars.iter().any(|car| (car.pos - at).length() < 2.0 * CELL) {
            return;
        }
        let family = FAMILIES[self.rng.index(FAMILIES.len())];
        let id = self.ids.next_id();
        let mut car = Car {
            id,
            pos: at,
            heading: vec2(dir.0 as f32, dir.1 as f32).angle(),
            speed: 0.0,
            family,
            path: vec![at],
            done: 0.0,
            dest: cell,
            dir,
            trips: 0,
            for_truck: false,
        };
        if plan_next(&mut self.rng, city, &mut car, tuning, None) {
            car.speed = tuning.cruise * 0.5;
            self.cars.push(car);
        }
    }

    /// Puts a car on `cell`, going `dir`, with its first trip to `to`, and
    /// gives its id; None if there is no road from one to the other. For a
    /// test, or a scene.
    pub fn add(&mut self, city: &City, cell: Spot, dir: Dir, to: Spot, tuning: &TrafficTuning) -> Option<u32> {
        let at = on(dir, lane(city, cell, dir), along_middle(cell, dir));
        let mut car = Car {
            id: self.ids.count(),
            pos: at,
            heading: vec2(dir.0 as f32, dir.1 as f32).angle(),
            speed: 0.0,
            family: FAMILIES[self.cars.len() % FAMILIES.len()],
            path: vec![at],
            done: 0.0,
            dest: cell,
            dir,
            trips: 0,
            for_truck: false,
        };
        if !plan_next(&mut self.rng, city, &mut car, tuning, Some(to)) {
            return None;
        }
        let id = self.ids.next_id();
        self.cars.push(car);
        Some(id)
    }

    /// A step: the cars far behind the truck and out of view go, new ones
    /// come out of view, and each car drives a step along its way, slowing
    /// for bends and for what is ahead, but never into `truck`, which moves
    /// at `velocity`. `way` is points of the way the truck will go next, ahead
    /// of its nose: a car on it, that does not face the truck, drives on out
    /// of it rather than stop for the truck, which waits for it.
    pub fn step(&mut self, city: &City, truck: &TurnedBox, velocity: Vec2, way: &[Vec2], view: Rect, tuning: &TrafficTuning) {
        let far = (tuning.reach as f32 + 4.0) * CELL;
        let seen = grow(view, CELL);
        self.cars.retain(|car| (car.pos - truck.middle).length() < far || seen.contains(car.pos));
        self.fill(city, truck.middle, view, tuning, false);

        let blobs = self.blobs(truck, velocity);
        // What is on each car's way, the nearest first, from where all stand
        // at the start of the step.
        let hits: Vec<Vec<(f32, Owner)>> = (self.cars.iter())
            .map(|car| hits_ahead(car, &blobs, look_for(car, tuning)))
            .collect();
        let index_of = |id: u32| self.cars.iter().position(|car| car.id == id);
        let (truck_forward, _) = truck.axes();
        // What each car would stop for: all it meets, but the truck where the
        // car is in the truck's way and drives on out of it.
        let stops: Vec<Vec<(f32, Owner)>> = (self.cars.iter().zip(&hits))
            .map(|(car, hits)| {
                let goes_on = in_way(car, way, truck.half.y) && car.forward().dot(truck_forward) > -0.5;
                hits.iter().filter(|&&(_, owner)| owner != Owner::Truck || !goes_on).copied().collect()
            })
            .collect();
        // Who each waits for first: a car, by its index, the truck, or none.
        // The truck waits for the car the auto-steer last slowed for.
        let truck_next = self.truck_waits_for.and_then(index_of);
        let next_of = |node: usize| -> Option<usize> {
            if node == TRUCK_NODE {
                return truck_next;
            }
            match stops[node].first() {
                Some(&(_, Owner::Car(id))) => index_of(id),
                Some((_, Owner::Truck)) => Some(TRUCK_NODE),
                None => None,
            }
        };
        let mut clear = Vec::with_capacity(self.cars.len());
        for (at, car) in self.cars.iter().enumerate() {
            // Follow who waits for whom. Back round to this car is a ring
            // that would wait for good: in one through the truck the car that
            // waits for the truck goes, and in one of cars alone the lowest id.
            let mut chain = vec![at];
            let mut next = next_of(at);
            while let Some(other) = next.filter(|other| !chain.contains(other)) {
                chain.push(other);
                next = next_of(other);
            }
            let ring = next == Some(at);
            // Of a ring of cars alone, the one that goes first, if one does.
            // Where every car of it has the next one's body on its way, each
            // goes through it as far as it can without moving into it.
            let goes = (ring && !chain.contains(&TRUCK_NODE)).then(|| self.goes_first(&chain, &blobs, tuning));
            let through = goes == Some(None);
            let skip = match chain.get(1) {
                Some(&TRUCK_NODE) if ring => Some(Owner::Truck),
                Some(&other) if through || goes == Some(Some(at)) => Some(Owner::Car(self.cars[other].id)),
                _ => None,
            };
            // The car it goes before it still stops for where that car is,
            // but not where it will be.
            let mut first: Option<(f32, Owner)> = None;
            for &(distance, owner) in &stops[at] {
                let distance = match owner {
                    _ if skip != Some(owner) => distance,
                    Owner::Car(_) if !through => match body_ahead(car, &blobs, owner, look_for(car, tuning)) {
                        Some(distance) => distance,
                        None => continue,
                    },
                    _ => continue,
                };
                if first.is_none_or(|(nearest, _)| distance < nearest) {
                    first = Some((distance, owner));
                }
            }
            clear.push(first);
        }
        for (at, clear) in clear.into_iter().enumerate() {
            let room = match clear {
                Some((distance, Owner::Truck)) => Some(distance - TRUCK_ROOM),
                Some((distance, Owner::Car(_))) => Some(distance),
                None => None,
            };
            // The cars near enough to touch it, where they stand now: the
            // ones before it in the list have moved this step already.
            let pos = self.cars[at].pos;
            let near: Vec<(u32, TurnedBox)> = (self.cars.iter().enumerate())
                .filter(|&(other, car)| other != at && (car.pos - pos).length() < 3.0 * CAR_HALF.x)
                .map(|(_, car)| (car.id, car.body()))
                .collect();
            let car = &mut self.cars[at];
            let held = drive(car, room, truck, &near, tuning);
            car.for_truck = held == Some(Owner::Truck) || matches!(clear, Some((_, Owner::Truck)));
            if car.left() < PLANNED {
                plan_next(&mut self.rng, city, car, tuning, None);
            }
        }
    }

    /// Which car of `ring`, cars by their indexes that each wait for the next
    /// and the last for the first, goes first: the lowest id of those whose
    /// way the next car only will be on, not where it stands now; none when
    /// every one has the next car's body on its way.
    fn goes_first(&self, ring: &[usize], blobs: &[Blob], tuning: &TrafficTuning) -> Option<usize> {
        let free: Vec<bool> = (0..ring.len())
            .map(|k| {
                let (car, next) = (&self.cars[ring[k]], &self.cars[ring[(k + 1) % ring.len()]]);
                body_ahead(car, blobs, Owner::Car(next.id), look_for(car, tuning)).is_none()
            })
            .collect();
        (0..ring.len()).filter(|&k| free[k]).map(|k| ring[k]).min_by_key(|&at| self.cars[at].id)
    }

    /// The round parts of the truck and of each car, which ways are checked
    /// against: the truck as five along its length, and where it will be in
    /// the next second; a car as two, and one ahead of it where it will soon be.
    fn blobs(&self, truck: &TurnedBox, velocity: Vec2) -> Vec<Blob> {
        let mut blobs = Vec::with_capacity(self.cars.len() * 3 + 8);
        let (forward, _) = truck.axes();
        let reach = truck.half.x - truck.half.y;
        for along in [-reach, -reach / 2.0, 0.0, reach / 2.0, reach] {
            blobs.push(Blob {
                at: truck.middle + forward * along,
                radius: truck.half.y + 1.0,
                owner: Owner::Truck,
                soon: None,
            });
        }
        if velocity.length() > 20.0 {
            for seconds in TRUCK_SOON {
                blobs.push(Blob {
                    at: truck.middle + velocity * seconds,
                    radius: truck.half.y + 1.0,
                    owner: Owner::Truck,
                    soon: Some(velocity.normalized()),
                });
            }
        }
        for car in &self.cars {
            let forward = car.forward();
            let owner = Owner::Car(car.id);
            let radius = CAR_HALF.y + 0.5;
            for along in [-CAR_HALF.x + CAR_HALF.y, CAR_HALF.x - CAR_HALF.y] {
                blobs.push(Blob {
                    at: car.pos + forward * along,
                    radius,
                    owner,
                    soon: None,
                });
            }
            blobs.push(Blob {
                at: car.pos + forward * (CAR_HALF.x + car.speed * 0.4),
                radius,
                owner,
                soon: Some(forward),
            });
        }
        blobs
    }

    /// The boxes of the cars that touch `rect`: what stops the truck.
    pub fn boxes_near(&self, rect: Rect) -> Vec<TurnedBox> {
        (self.cars.iter()).filter(|car| car.bounds().overlaps(rect)).map(Car::body).collect()
    }

    /// How far along `path`, from the point of it nearest `from`, past `front`
    /// pixels, the way is clear of cars, within `width` of it either side,
    /// looking `look` pixels on, and the car there; infinite and none when it
    /// is clear: for the auto-steer.
    pub fn clear_along(&self, path: &[Vec2], from: Vec2, front: f32, width: f32, look: f32) -> (f32, Option<u32>) {
        if path.len() < 2 {
            return (f32::INFINITY, None);
        }
        let done = along_path(path, from);
        let blobs: Vec<Blob> = (self.cars.iter())
            .filter(|car| (car.pos - from).length() < front + look + CELL)
            .flat_map(|car| {
                [-1.0, 1.0].map(|end| Blob {
                    at: car.pos + car.forward() * (end * (CAR_HALF.x - CAR_HALF.y)),
                    radius: CAR_HALF.y,
                    owner: Owner::Car(car.id),
                    soon: None,
                })
            })
            .collect();
        match first_hit(path, done + front, look, width, &blobs) {
            Some((distance, Owner::Car(id))) => (distance, Some(id)),
            _ => (f32::INFINITY, None),
        }
    }

    /// What must hold of the cars, or what is wrong.
    pub fn check(&self, city: &City, truck: &TurnedBox) -> Result<(), String> {
        let mut ids: Vec<u32> = Vec::with_capacity(self.cars.len());
        for car in &self.cars {
            let id = car.id;
            if !(car.pos.x.is_finite() && car.pos.y.is_finite() && car.heading.is_finite() && car.speed.is_finite()) {
                return Err(format!("car {id} is at {:?} facing {} at {}", car.pos, car.heading, car.speed));
            }
            if car.speed < 0.0 {
                return Err(format!("car {id} goes {} pixels a second", car.speed));
            }
            let cell = ((car.pos.x / CELL).floor() as i64, (car.pos.y / CELL).floor() as i64);
            if !city.is_road(cell.0, cell.1) {
                return Err(format!("car {id} at {:?} is off the road, on cell {cell:?}", car.pos));
            }
            if car.path.is_empty() || !(0.0..=length(&car.path) + 0.01).contains(&car.done) {
                return Err(format!("car {id} is {} along a way of {}", car.done, length(&car.path)));
            }
            if way_out_of_box(truck, &car.body()).is_some() {
                return Err(format!("car {id} at {:?} is inside the truck at {:?}", car.pos, truck.middle));
            }
            if id >= self.ids.count() {
                return Err(format!("car {id} has an id not given out yet, {} were", self.ids.count()));
            }
            ids.push(id);
        }
        ids.sort_unstable();
        if ids.windows(2).any(|pair| pair[0] == pair[1]) {
            return Err(format!("two cars share an id: {ids:?}"));
        }
        // A car's rear may swing into one that follows close round a bend,
        // but never so far that one is on the other.
        for (at, car) in self.cars.iter().enumerate() {
            for other in &self.cars[at + 1..] {
                if (other.pos - car.pos).length() < 2.0 * CAR_HALF.x {
                    let into = depth(&car.body(), &other.body());
                    if into > CAR_HALF.y {
                        return Err(format!("car {} is {into} pixels into car {}", car.id, other.id));
                    }
                }
            }
        }
        Ok(())
    }
}

/// Whether `car` is on `way`, points of the truck's way ahead, `half` its
/// half width.
fn in_way(car: &Car, way: &[Vec2], half: f32) -> bool {
    let forward = car.forward() * (CAR_HALF.x - CAR_HALF.y);
    let reach = half + CAR_HALF.y + ROOM;
    (way.iter()).any(|&point| (point - (car.pos + forward)).length() < reach || (point - (car.pos - forward)).length() < reach)
}

/// Points every 8 pixels along `path`, from `from` pixels along it for
/// `look` more, or to its end.
pub fn points_along(path: &[Vec2], from: f32, look: f32) -> Vec<Vec2> {
    let end = length(path).min(from + look);
    let mut points = Vec::new();
    let mut at = from;
    while at <= end {
        points.push(point_along(path, at));
        at += 8.0;
    }
    points
}

/// How far ahead of its nose a car looks: as far as it takes to stop, and more.
fn look_for(car: &Car, tuning: &TrafficTuning) -> f32 {
    car.speed * car.speed / (2.0 * tuning.brake) + tuning.gap + CELL
}

/// What is on `car`'s way ahead: the nearest point of each owner, by its
/// distance from the car's nose.
fn hits_ahead(car: &Car, blobs: &[Blob], look: f32) -> Vec<(f32, Owner)> {
    let forward = car.forward();
    let near: Vec<Blob> = (blobs.iter())
        .filter(|blob| blob.owner != Owner::Car(car.id) && (blob.at - car.pos).length() < CAR_HALF.x + look + 2.0 * CELL)
        .filter(|blob| blob.soon.is_none_or(|going| going.dot(forward) < 0.7))
        .copied()
        .collect();
    let mut found: Vec<(f32, Owner)> = Vec::new();
    let mut from = car.done + CAR_HALF.x;
    let mut left = look;
    // Each pass finds the nearest hit; the owners found drop out of the next.
    let mut blobs = near;
    while let Some((distance, owner)) = first_hit(&car.path, from, left, CAR_HALF.y + ROOM, &blobs) {
        found.push((from - car.done - CAR_HALF.x + distance, owner));
        blobs.retain(|blob| blob.owner != owner);
        let moved = distance;
        from += moved;
        left -= moved;
    }
    found
}

/// How far ahead of `car`'s nose the body of `owner` is on its way, where it
/// stands rather than where it will soon be, if it is.
fn body_ahead(car: &Car, blobs: &[Blob], owner: Owner, look: f32) -> Option<f32> {
    let body: Vec<Blob> = (blobs.iter()).filter(|blob| blob.owner == owner && blob.soon.is_none()).copied().collect();
    first_hit(&car.path, car.done + CAR_HALF.x, look, CAR_HALF.y + ROOM, &body).map(|(distance, _)| distance)
}

/// The first of `blobs` within `width` of `path` from `from` pixels along it
/// for `look` pixels: how far past `from` it is, and whose. Samples the way
/// every 6 pixels.
fn first_hit(path: &[Vec2], from: f32, look: f32, width: f32, blobs: &[Blob]) -> Option<(f32, Owner)> {
    if blobs.is_empty() || look <= 0.0 {
        return None;
    }
    let mut at = 0.0;
    while at <= look {
        let point = point_along(path, from + at);
        if let Some(blob) = blobs.iter().find(|blob| (blob.at - point).length() < width + blob.radius) {
            return Some((at, blob.owner));
        }
        if from + at > length(path) {
            return None;
        }
        at += 6.0;
    }
    None
}

/// Drives a car a step: toward `cruise`, slower for the bends ahead, and
/// stopped `gap` short of what is `clear` pixels ahead of its nose. It holds
/// still rather than move into the truck, or farther into one of the cars
/// `near` it that is ahead of its middle, and then says which held it. A car
/// behind is not ahead of it: its rear, which swings out round a bend, may
/// touch one that follows too close, which keeps clear of it in turn.
fn drive(car: &mut Car, clear: Option<f32>, truck: &TurnedBox, near: &[(u32, TurnedBox)], tuning: &TrafficTuning) -> Option<Owner> {
    let mut most = tuning.cruise.min(bends_ahead(car, tuning));
    if let Some(clear) = clear {
        most = most.min((2.0 * tuning.brake * (clear - tuning.gap).max(0.0)).sqrt());
    }
    car.speed = if car.speed < most {
        (car.speed + tuning.accel * DT).min(most)
    } else {
        // Hard, if it must: something came onto its way.
        (car.speed - tuning.brake * 2.0 * DT).max(most)
    };
    let before = (car.pos, car.heading, car.done);
    let body = car.body();
    let forward = car.forward();
    let depths: Vec<Option<f32>> = (near.iter())
        .map(|(_, other)| ((other.middle - car.pos).dot(forward) > 0.0).then(|| depth(&body, other)))
        .collect();
    car.done = (car.done + car.speed * DT).min(length(&car.path));
    car.pos = point_along(&car.path, car.done);
    let toward = point_along(&car.path, car.done + 4.0) - point_along(&car.path, (car.done - 4.0).max(0.0));
    if toward.length() > 0.5 {
        car.heading = toward.angle();
    }
    let body = car.body();
    let held = if way_out_of_box(truck, &body).is_some() {
        Some(Owner::Truck)
    } else {
        (near.iter().zip(&depths))
            .find(|&((_, other), &was)| was.is_some_and(|was| depth(&body, other) > was.max(TOUCH) + 0.01))
            .map(|(&(id, _), _)| Owner::Car(id))
    };
    if held.is_some() {
        (car.pos, car.heading, car.done) = before;
        car.speed = 0.0;
    }
    trim(car);
    held
}

/// How far one car's box is into another's: none apart.
fn depth(body: &TurnedBox, other: &TurnedBox) -> f32 {
    way_out_of_box(body, other).map_or(0.0, |out| out.length())
}

/// The most speed from which a car can slow for every bend ahead, and stop at
/// the end of its way.
fn bends_ahead(car: &Car, tuning: &TrafficTuning) -> f32 {
    let path = &car.path;
    let look = tuning.cruise * tuning.cruise / (2.0 * tuning.brake) + CELL;
    let mut most = f32::INFINITY;
    let mut at = -car.done;
    for k in 1..path.len() {
        at += (path[k] - path[k - 1]).length();
        if at > look {
            break;
        }
        if k + 1 == path.len() {
            most = most.min((2.0 * tuning.brake * at.max(0.0)).sqrt());
            break;
        }
        if at < 0.0 {
            continue;
        }
        let (into, out) = (path[k] - path[k - 1], path[k + 1] - path[k]);
        let angle = turn_angle(into, out);
        if angle > 0.02 {
            let radius = (into.length() + out.length()) / 2.0 / angle;
            let round = (tuning.lateral * radius).sqrt();
            most = most.min((round * round + 2.0 * tuning.brake * at).sqrt());
        }
    }
    most
}

/// Drops the legs of a car's way it has left behind.
fn trim(car: &mut Car) {
    while car.path.len() > 2 {
        let first = (car.path[1] - car.path[0]).length();
        if car.done < first + 8.0 {
            break;
        }
        car.done -= first;
        car.path.remove(0);
    }
}

/// Plans a car's next trip, from the end of its way on to `to`, or to a road
/// cell picked at random, and adds it to the way. False, and the way stays as
/// it was, when no trip is found.
fn plan_next(rng: &mut Rng, city: &City, car: &mut Car, tuning: &TrafficTuning, to: Option<Spot>) -> bool {
    let (from, dir) = (car.dest, car.dir);
    let start = (from.0 + dir.0, from.1 + dir.1);
    if !city.is_road(start.0, start.1) {
        return false;
    }
    let end = car.path[car.path.len() - 1];
    for _ in 0..TRIP_TRIES {
        let dest = match to {
            Some(to) => to,
            None => {
                let most = tuning.trip_max.max(tuning.trip_min + 1) as i32;
                let pick = (
                    from.0 + i64::from(rng.range_i32(-most, most + 1)),
                    from.1 + i64::from(rng.range_i32(-most, most + 1)),
                );
                let apart = (pick.0 - from.0).abs() + (pick.1 - from.1).abs();
                if apart < i64::from(tuning.trip_min) || !city.is_road(pick.0, pick.1) {
                    continue;
                }
                pick
            }
        };
        let Some(mut cells) = search(city, start, dir, dest) else {
            if to.is_some() {
                return false;
            }
            continue;
        };
        cells.insert(0, from);
        let points = lane_points(city, end, dir, &cells);
        let last = cells[cells.len() - 1];
        let before = cells[cells.len() - 2];
        car.dest = last;
        car.dir = (last.0 - before.0, last.1 - before.1);
        car.trips += 1;
        append(&mut car.path, &points);
        return true;
    }
    false
}

/// Adds `more`, which starts where `path` ends, to `path`, and rounds the
/// corner where they meet. What is behind the last leg of `path` stays as it
/// was, so a car's place along it does not move.
pub fn append(path: &mut Vec<Vec2>, more: &[Vec2]) {
    if path.len() < 2 {
        let start = path.pop().unwrap_or(more[0]);
        let mut local = vec![start];
        local.extend_from_slice(&more[1..]);
        path.extend(rounded(&local, BEND));
        return;
    }
    let end = path.pop().unwrap_or(more[0]);
    let before = path.pop().unwrap_or(end);
    let mut local = vec![before, end];
    local.extend_from_slice(&more[1..]);
    path.extend(rounded(&local, BEND));
}

/// The cells of the road from `from`, which a car enters going `dir`, to
/// `to`, which it leaves on to a road cell straight ahead: A* with a cost for
/// each turn, never turning back but at a dead end, within a box round the
/// two. None where no road joins them in the box.
pub fn search(city: &City, from: Spot, dir: Dir, to: Spot) -> Option<Vec<Spot>> {
    if !city.is_road(from.0, from.1) || !city.is_road(to.0, to.1) {
        return None;
    }
    let low = (from.0.min(to.0) - SEARCH_ROOM, from.1.min(to.1) - SEARCH_ROOM);
    let high = (from.0.max(to.0) + SEARCH_ROOM, from.1.max(to.1) + SEARCH_ROOM);
    let wide = high.0 - low.0 + 1;
    let states = (wide * (high.1 - low.1 + 1) * 4) as usize;
    let inside = |spot: Spot| (low.0..=high.0).contains(&spot.0) && (low.1..=high.1).contains(&spot.1);
    let state = |spot: Spot, dir: Dir| -> usize {
        let way = DIRS.iter().position(|&d| d == dir).unwrap_or(0) as i64;
        (((spot.1 - low.1) * wide + (spot.0 - low.0)) * 4 + way) as usize
    };
    let unstate = |state: usize| -> (Spot, Dir) {
        let (cell, way) = (state as i64 / 4, state % 4);
        ((low.0 + cell % wide, low.1 + cell / wide), DIRS[way])
    };
    let guess = |spot: Spot| STEP_COST * ((spot.0 - to.0).unsigned_abs() + (spot.1 - to.1).unsigned_abs()) as u32;
    let mut cost = vec![u32::MAX; states];
    let mut parent = vec![usize::MAX; states];
    let mut open = BinaryHeap::new();
    let first = state(from, dir);
    cost[first] = 0;
    open.push(Reverse((guess(from), first)));
    while let Some(Reverse((guessed, here))) = open.pop() {
        let (spot, way) = unstate(here);
        let spent = cost[here];
        if guessed > spent + guess(spot) {
            continue;
        }
        if spot == to && city.is_road(spot.0 + way.0, spot.1 + way.1) {
            let mut cells = vec![spot];
            let mut at = here;
            while parent[at] != usize::MAX {
                at = parent[at];
                cells.push(unstate(at).0);
            }
            cells.reverse();
            return Some(cells);
        }
        let road = |d: Dir| {
            let next = (spot.0 + d.0, spot.1 + d.1);
            (inside(next) && city.is_road(next.0, next.1)).then_some(next)
        };
        let mut options: Vec<(Dir, u32)> = [(way, STEP_COST), (left_of(way), STEP_COST + TURN_COST), (right_of(way), STEP_COST + TURN_COST)]
            .into_iter()
            .filter(|&(d, _)| road(d).is_some())
            .collect();
        if options.is_empty() {
            let back = (-way.0, -way.1);
            if road(back).is_some() {
                options.push((back, STEP_COST + BACK_COST));
            }
        }
        for (d, step) in options {
            let Some(next) = road(d) else { continue };
            let to_state = state(next, d);
            let spent = spent + step;
            if spent < cost[to_state] {
                cost[to_state] = spent;
                parent[to_state] = here;
                open.push(Reverse((spent + guess(next), to_state)));
            }
        }
    }
    None
}

fn left_of(dir: Dir) -> Dir {
    (dir.1, -dir.0)
}

fn right_of(dir: Dir) -> Dir {
    (-dir.1, dir.0)
}

fn level(dir: Dir) -> bool {
    dir.1 == 0
}

/// Where across the road a car going `dir` through `cell` drives: the y of
/// its lane going east or west, the x going north or south. The right-hand
/// half of the run of road it is on, the band, in the middle of that half: a
/// quarter of a street's width right of its middle, the middle of an avenue's
/// right-hand cell.
pub fn lane(city: &City, cell: Spot, dir: Dir) -> f32 {
    let across = level(dir);
    let band = city.roads.iter().find(|band| {
        let c = band.cells;
        band.across == across
            && (i64::from(c.col)..i64::from(c.col + c.w)).contains(&cell.0)
            && (i64::from(c.row)..i64::from(c.row + c.h)).contains(&cell.1)
    });
    let (side, wide) = match (band, across) {
        (Some(band), true) => (i64::from(band.cells.row), band.cells.h),
        (Some(band), false) => (i64::from(band.cells.col), band.cells.w),
        (None, true) => (cell.1, 1),
        (None, false) => (cell.0, 1),
    };
    let middle = (side as f32 + wide as f32 / 2.0) * CELL;
    // The right hand of `dir`, on screen: (−y, x).
    let right = if across { dir.0 } else { -dir.1 } as f32;
    middle + right * wide as f32 * CELL / 4.0
}

/// The middle of `cell` along `dir`.
fn along_middle(cell: Spot, dir: Dir) -> f32 {
    let at = if level(dir) { cell.0 } else { cell.1 };
    (at as f32 + 0.5) * CELL
}

/// The point `along` the way `dir` goes, on the lane `across` it.
fn on(dir: Dir, across: f32, along: f32) -> Vec2 {
    if level(dir) { vec2(along, across) } else { vec2(across, along) }
}

/// A straight run of a way: which way it goes, its lane, and the index of its
/// last cell.
#[derive(Clone, Copy)]
struct Leg {
    dir: Dir,
    lane: f32,
    last: usize,
}

/// The line along the lanes of `cells`, from `start`, a point on the first
/// cell's lane going `dir`, with sharp corners: a corner where two lanes
/// cross, two points where a lane moves over a band, and two for a turn back.
pub fn lane_points(city: &City, start: Vec2, dir: Dir, cells: &[Spot]) -> Vec<Vec2> {
    let across = |point: Vec2, dir: Dir| if level(dir) { point.y } else { point.x };
    let mut legs = vec![Leg {
        dir,
        lane: across(start, dir),
        last: 0,
    }];
    for k in 0..cells.len().saturating_sub(1) {
        let d = (cells[k + 1].0 - cells[k].0, cells[k + 1].1 - cells[k].1);
        let lane = lane(city, cells[k + 1], d);
        match legs.last_mut() {
            Some(leg) if leg.dir == d && (leg.lane - lane).abs() < 0.5 => leg.last = k + 1,
            _ => legs.push(Leg { dir: d, lane, last: k + 1 }),
        }
    }
    let mut points = vec![start];
    for pair in legs.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        let turn = cells[a.last];
        if a.dir == b.dir {
            points.push(on(a.dir, a.lane, along_middle(turn, a.dir)));
            points.push(on(b.dir, b.lane, along_middle(cells[a.last + 1], b.dir)));
        } else if a.dir == (-b.dir.0, -b.dir.1) {
            let ahead = (if level(a.dir) { a.dir.0 } else { a.dir.1 }) as f32;
            let at = along_middle(turn, a.dir) + ahead * CELL / 4.0;
            points.push(on(a.dir, a.lane, at));
            points.push(on(b.dir, b.lane, at));
        } else if level(a.dir) {
            points.push(vec2(b.lane, a.lane));
        } else {
            points.push(vec2(a.lane, b.lane));
        }
    }
    if let (Some(last), Some(&cell)) = (legs.last(), cells.last()) {
        points.push(on(last.dir, last.lane, along_middle(cell, last.dir)));
    }
    points.dedup_by(|b, a| (*b - *a).length() < 0.5);
    points
}

/// The angle a way turns through from `into` to `out`, from 0 to π.
fn turn_angle(into: Vec2, out: Vec2) -> f32 {
    let (a, b) = (into.normalized(), out.normalized());
    trig::atan2((a.x * b.y - a.y * b.x).abs(), a.dot(b))
}

/// `points` with each corner rounded into a bend of radius up to `radius`,
/// as short straight pieces of a fifteenth of a half turn or less.
pub fn rounded(points: &[Vec2], radius: f32) -> Vec<Vec2> {
    let mut out = vec![points[0]];
    for k in 1..points.len().saturating_sub(1) {
        let (a, b, c) = (points[k - 1], points[k], points[k + 1]);
        let (into, onto) = (b - a, c - b);
        let (u, v) = (into.normalized(), onto.normalized());
        let cross = u.x * v.y - u.y * v.x;
        let dot = u.dot(v);
        // Straight on, or a turn back too sharp to round: a sharp corner.
        if cross.abs() < 1e-4 || dot < -0.99 {
            out.push(b);
            continue;
        }
        let tan_half = cross.abs() / (1.0 + dot);
        let tangent = (radius * tan_half).min(into.length().min(onto.length()) / 2.0);
        let bend = tangent / tan_half;
        let enter = b - u * tangent;
        let side = cross.signum();
        // The middle of the bend is on the inside of the turn.
        let center = enter + u.perpendicular() * (side * bend);
        let angle = trig::atan2(cross.abs(), dot);
        let pieces = (angle / (PI / 15.0)).ceil().max(1.0) as u32;
        let from = (enter - center).angle();
        for piece in 0..=pieces {
            let at = from + side * angle * piece as f32 / pieces as f32;
            out.push(center + Vec2::from_angle(at) * bend);
        }
    }
    out.push(points[points.len() - 1]);
    out.dedup_by(|b, a| (*b - *a).length() < 0.01);
    out
}

/// The road route of a GPS, `route`, as a line along its lanes: the middles
/// of the cells off the road, the lanes along the road, and the middles of
/// the yard's cells. The line the auto-steer follows, keeping right.
pub fn route_line(city: &City, cells: &[Cell]) -> Vec<Vec2> {
    let spots: Vec<Spot> = cells.iter().map(|cell| (i64::from(cell.col), i64::from(cell.row))).collect();
    let middle = |spot: &Spot| vec2((spot.0 as f32 + 0.5) * CELL, (spot.1 as f32 + 0.5) * CELL);
    let first_road = spots.iter().position(|spot| city.is_road(spot.0, spot.1)).unwrap_or(spots.len());
    let end_road = (first_road..spots.len()).find(|&k| !city.is_road(spots[k].0, spots[k].1)).unwrap_or(spots.len());
    let mut points: Vec<Vec2> = spots[..first_road].iter().map(middle).collect();
    let run = &spots[first_road..end_road];
    if run.len() >= 2 {
        let dir = (run[1].0 - run[0].0, run[1].1 - run[0].1);
        let start = on(dir, lane(city, run[0], dir), along_middle(run[0], dir));
        points.extend(lane_points(city, start, dir, run));
    } else {
        points.extend(run.iter().map(middle));
    }
    points.extend(spots[end_road..].iter().map(middle));
    points.dedup_by(|b, a| (*b - *a).length() < 0.5);
    points
}

/// The length of `path`.
pub fn length(path: &[Vec2]) -> f32 {
    path.windows(2).map(|leg| (leg[1] - leg[0]).length()).sum()
}

/// The point `at` pixels along `path`: its start before it, its end past it.
pub fn point_along(path: &[Vec2], at: f32) -> Vec2 {
    let mut left = at.max(0.0);
    for leg in path.windows(2) {
        let long = (leg[1] - leg[0]).length();
        if left <= long && long > 0.0 {
            return leg[0] + (leg[1] - leg[0]) * (left / long);
        }
        left -= long;
    }
    path[path.len() - 1]
}

/// How far along `path` the point of its first few legs nearest `point` is.
pub fn along_path(path: &[Vec2], point: Vec2) -> f32 {
    let mut best = (f32::MAX, 0.0);
    let mut before = 0.0;
    for leg in path.windows(2).take(6) {
        let (a, b) = (leg[0], leg[1]);
        let long = (b - a).length();
        if long <= 0.0 {
            continue;
        }
        let t = ((point - a).dot(b - a) / (long * long)).clamp(0.0, 1.0);
        let off = (a + (b - a) * t - point).length();
        if off < best.0 {
            best = (off, before + t * long);
        }
        before += long;
    }
    best.1
}
