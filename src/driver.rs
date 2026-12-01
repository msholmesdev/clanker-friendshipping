//! Auto-steer, build step 5: a driver that turns a route into an `Input`, the
//! same buttons a player presses, so a truck it drives moves by
//! [`crate::truck::drive`] as any other. The auto-steer drives the player's
//! truck with it now, and the bots of step 8 will.
//!
//! It follows the middles of the route's cells. It steers toward a point on
//! them a little ahead, farther the faster it goes, and keeps to a speed from
//! which it can brake to `corner` before each turn and to a stop at the yard.
//! Where the way lies behind it, or it is stuck against something, it backs up
//! with the wheel turned the other way, and then drives on: a three-point turn
//! in a street, as many points as it takes.

use engine::prelude::*;
use serde::{Deserialize, Serialize};

use crate::city::CELL;
use crate::route::{Route, middle};
use crate::truck::{STILL, Truck, TruckTuning};

/// How the auto-steer drives, the `[driver]` table of `tuning.toml`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DriverTuning {
    /// Pixels per second on a straight road.
    pub cruise: f32,
    /// Pixels per second through a turn.
    pub corner: f32,
    /// The share of the truck's brake it plans to slow with, so it has some to
    /// spare.
    pub braking: f32,
    /// Pixels ahead along the route it steers toward when it stands still,
    /// and seconds of its speed more.
    pub look_ahead: f32,
    pub look_ahead_time: f32,
    /// How far off the way it may face, as the sine of the angle, before it
    /// steers.
    pub slack: f32,
    /// Slower than this many pixels a second for `stuck_time` seconds while it
    /// means to move, it counts as stuck.
    pub stuck_speed: f32,
    pub stuck_time: f32,
    /// The most seconds it backs up for at a time.
    pub back_up: f32,
}

/// The auto-steer's own state between steps: what it is doing, and for how
/// long it has not moved.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Driver {
    /// Steps left of backing up; 0 drives forward.
    pub backing: u32,
    /// Steps in a row it has been slower than `stuck_speed` while it meant to
    /// move.
    pub stuck: u32,
}

/// How near the end of its route the truck stops, in pixels.
pub const ARRIVED: f32 = 12.0;

/// What a driver wants of a truck this step: a speed along the way it faces,
/// and which way to steer, -1 left, 0 straight, 1 right.
struct Want {
    speed: f32,
    steer: i32,
}

impl Driver {
    /// This step's input for `truck` to follow `route`, or to stop where there
    /// is none.
    pub fn input(&mut self, truck: &Truck, route: Option<&Route>, tuning: &DriverTuning, truck_tuning: &TruckTuning) -> Input {
        let Some(route) = route else {
            *self = Driver::default();
            return to_speed(truck, 0.0, 0);
        };
        let mut path: Vec<Vec2> = route.cells.iter().map(|&cell| middle(cell)).collect();
        // On the yard's cell already: on to its middle, inside the yard.
        if path.len() == 1 {
            path.insert(0, truck.pos);
        }
        let speed = truck.along();
        let ahead = tuning.look_ahead + tuning.look_ahead_time * speed.max(0.0);
        let done = along_path(&path, truck.pos);
        let left = length(&path) - done;
        if left < ARRIVED {
            *self = Driver::default();
            return to_speed(truck, 0.0, 0);
        }
        let aim = point_along(&path, done + ahead);
        let way = (aim - truck.pos).normalized();
        let forward = truck.forward();
        let (sin, cos) = (forward.x * way.y - forward.y * way.x, forward.dot(way));
        let toward = if sin > tuning.slack {
            1
        } else if sin < -tuning.slack {
            -1
        } else {
            0
        };
        let stuck_steps = (tuning.stuck_time / DT) as u32;

        if self.backing > 0 {
            self.backing -= 1;
            self.stuck = if speed > -tuning.stuck_speed { self.stuck + 1 } else { 0 };
            // Backing up, the nose swings the other way from the wheel.
            let steer = if sin >= 0.0 { -1 } else { 1 };
            if cos > 0.8 || self.stuck > stuck_steps {
                *self = Driver::default();
            } else {
                return to_speed(truck, -truck_tuning.max_reverse, steer);
            }
        }

        let want = if cos < 0.0 {
            // The way is behind: stop, then back up round.
            Want { speed: 0.0, steer: toward }
        } else if cos < 0.7 {
            Want {
                speed: tuning.corner * 0.6,
                steer: toward,
            }
        } else {
            let braking = truck_tuning.brake * tuning.braking;
            let mut most = tuning.cruise.min((2.0 * braking * left).sqrt());
            for (to_turn, _) in turns(&path, done).take_while(|&(to_turn, _)| to_turn < 6.0 * CELL) {
                most = most.min((tuning.corner * tuning.corner + 2.0 * braking * to_turn).sqrt());
            }
            Want { speed: most, steer: toward }
        };
        if want.speed < tuning.stuck_speed && cos < 0.0 && speed.abs() < tuning.stuck_speed {
            self.back(tuning);
            return to_speed(truck, 0.0, want.steer);
        }
        self.stuck = if want.speed >= tuning.stuck_speed && speed < tuning.stuck_speed { self.stuck + 1 } else { 0 };
        if self.stuck > stuck_steps {
            self.back(tuning);
        }
        to_speed(truck, want.speed, want.steer)
    }

    fn back(&mut self, tuning: &DriverTuning) {
        *self = Driver {
            backing: (tuning.back_up / DT) as u32,
            stuck: 0,
        };
    }
}

/// The buttons that bring a truck toward `want` pixels a second along the way
/// it faces, negative in reverse, and steer it.
fn to_speed(truck: &Truck, want: f32, steer: i32) -> Input {
    let along = truck.along();
    let (up, down) = if want > 0.0 {
        (along < want - 8.0, along > want + 12.0)
    } else if want < 0.0 {
        (along < -STILL && along < want - 12.0, along > want + 8.0)
    } else {
        // Brake to a stop and no further: past it, the brake reverses.
        (along < -4.0, along > 4.0)
    };
    Input {
        up,
        down,
        left: steer < 0,
        right: steer > 0,
        ..Input::NONE
    }
}

/// How far along `path` the point of it nearest `point` is, among its first
/// few legs: the route starts on the truck's cell, so it is near the start.
fn along_path(path: &[Vec2], point: Vec2) -> f32 {
    let mut best = (f32::MAX, 0.0);
    let mut before = 0.0;
    for leg in path.windows(2).take(4) {
        let (a, b) = (leg[0], leg[1]);
        let long = (b - a).length();
        let t = ((point - a).dot(b - a) / (long * long)).clamp(0.0, 1.0);
        let off = (a + (b - a) * t - point).length();
        if off < best.0 {
            best = (off, before + t * long);
        }
        before += long;
    }
    best.1
}

/// The length of `path` from its start.
fn length(path: &[Vec2]) -> f32 {
    path.windows(2).map(|leg| (leg[1] - leg[0]).length()).sum()
}

/// The point `at` pixels along `path`, or its end.
fn point_along(path: &[Vec2], at: f32) -> Vec2 {
    let mut left = at;
    for leg in path.windows(2) {
        let long = (leg[1] - leg[0]).length();
        if left <= long {
            return leg[0] + (leg[1] - leg[0]) * (left / long);
        }
        left -= long;
    }
    path[path.len() - 1]
}

/// Each turn of `path` past `done` pixels along it: how far ahead it is, and
/// its point.
fn turns(path: &[Vec2], done: f32) -> impl Iterator<Item = (f32, Vec2)> + '_ {
    let mut at = 0.0;
    (1..path.len().saturating_sub(1)).filter_map(move |corner| {
        at += (path[corner] - path[corner - 1]).length();
        let (into, out) = (path[corner] - path[corner - 1], path[corner + 1] - path[corner]);
        let turned = into.normalized().dot(out.normalized()) < 0.9;
        (turned && at > done).then_some((at - done, path[corner]))
    })
}
