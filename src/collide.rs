//! What stops a truck: its whole box, turned, against the rectangles that are
//! solid. The engine's `map.move_body` moves a box that never turns, so a truck
//! is the game's own arithmetic: the four axes of separation between a turned
//! box and an upright rectangle, and the shortest way out along one of them.

use engine::prelude::*;

/// A box that has turned: its middle, half its length and half its width, and
/// its heading in radians, clockwise on screen from facing +x.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TurnedBox {
    pub middle: Vec2,
    pub half: Vec2,
    pub heading: f32,
}

impl TurnedBox {
    /// The way it faces and the way to its right, each of length 1.
    pub fn axes(&self) -> (Vec2, Vec2) {
        let forward = Vec2::from_angle(self.heading);
        (forward, forward.perpendicular())
    }

    /// Its four corners: front right, front left, back left, back right.
    pub fn corners(&self) -> [Vec2; 4] {
        let (forward, side) = self.axes();
        let (along, across) = (forward * self.half.x, side * self.half.y);
        let middle = self.middle;
        [
            middle + along + across,
            middle + along - across,
            middle - along - across,
            middle - along + across,
        ]
    }

    /// How far it reaches from its middle along an axis of length 1.
    pub fn reach(&self, axis: Vec2) -> f32 {
        let (forward, side) = self.axes();
        self.half.x * forward.dot(axis).abs() + self.half.y * side.dot(axis).abs()
    }

    /// The smallest upright rectangle round it.
    pub fn bounds(&self) -> Rect {
        let (x, y) = (self.reach(vec2(1.0, 0.0)), self.reach(vec2(0.0, 1.0)));
        Rect::new(self.middle.x - x, self.middle.y - y, x * 2.0, y * 2.0)
    }
}

/// The shortest move that takes `turned` out of `rect`, or None when they do
/// not overlap. Two convex shapes overlap when they overlap along every axis of
/// separation, here the rectangle's two and the box's two; the move is along
/// the axis they overlap least on, away from the rectangle's middle.
pub fn way_out(turned: &TurnedBox, rect: Rect) -> Option<Vec2> {
    let half = vec2(rect.w / 2.0, rect.h / 2.0);
    let apart = turned.middle - vec2(rect.x + half.x, rect.y + half.y);
    let (forward, side) = turned.axes();
    let mut best: Option<(f32, Vec2)> = None;
    for axis in [vec2(1.0, 0.0), vec2(0.0, 1.0), forward, side] {
        let rect_reach = half.x * axis.x.abs() + half.y * axis.y.abs();
        let gap = apart.dot(axis);
        let overlap = turned.reach(axis) + rect_reach - gap.abs();
        if overlap <= 0.0 {
            return None;
        }
        if best.is_none_or(|(least, _)| overlap < least) {
            let away = if gap < 0.0 { -axis } else { axis };
            best = Some((overlap, away));
        }
    }
    best.map(|(overlap, away)| away * overlap)
}

/// The shortest move that takes `turned` out of `other`, another turned box,
/// or None when they do not overlap: as [`way_out`], by the four axes of the
/// two boxes.
pub fn way_out_of_box(turned: &TurnedBox, other: &TurnedBox) -> Option<Vec2> {
    let apart = turned.middle - other.middle;
    let (forward, side) = turned.axes();
    let (other_forward, other_side) = other.axes();
    let mut best: Option<(f32, Vec2)> = None;
    for axis in [forward, side, other_forward, other_side] {
        let gap = apart.dot(axis);
        let overlap = turned.reach(axis) + other.reach(axis) - gap.abs();
        if overlap <= 0.0 {
            return None;
        }
        if best.is_none_or(|(least, _)| overlap < least) {
            let away = if gap < 0.0 { -axis } else { axis };
            best = Some((overlap, away));
        }
    }
    best.map(|(overlap, away)| away * overlap)
}
