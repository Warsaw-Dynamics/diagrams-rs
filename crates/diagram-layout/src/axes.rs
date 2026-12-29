//! The layout always runs from top to bottom; this maps the other directions onto it.

use crate::geometry::Point;
use crate::graph::{Direction, Side};

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Axes(pub(crate) Direction);

impl Axes {
    /// From the drawing's axes to the layout's.
    pub(crate) fn inward(self, point: Point) -> Point {
        match self.0 {
            Direction::TopToBottom => point,
            Direction::BottomToTop => Point::new(point.x, -point.y),
            Direction::LeftToRight => Point::new(point.y, point.x),
            Direction::RightToLeft => Point::new(point.y, -point.x),
        }
    }

    /// From the layout's axes to the drawing's.
    pub(crate) fn outward(self, point: Point) -> Point {
        match self.0 {
            Direction::TopToBottom => point,
            Direction::BottomToTop => Point::new(point.x, -point.y),
            Direction::LeftToRight => Point::new(point.y, point.x),
            Direction::RightToLeft => Point::new(-point.y, point.x),
        }
    }

    pub(crate) fn inward_side(self, side: Side) -> Side {
        side_facing(self.inward(normal(side)))
    }

    /// Whether ranks run along the drawing's horizontal axis.
    pub(crate) fn is_horizontal(self) -> bool {
        matches!(self.0, Direction::LeftToRight | Direction::RightToLeft)
    }
}

/// The unit vector out of a side.
pub(crate) fn normal(side: Side) -> Point {
    match side {
        Side::North => Point::new(0.0, -1.0),
        Side::East => Point::new(1.0, 0.0),
        Side::South => Point::new(0.0, 1.0),
        Side::West => Point::new(-1.0, 0.0),
    }
}

fn side_facing(direction: Point) -> Side {
    if direction.x.abs() > direction.y.abs() {
        return if direction.x > 0.0 {
            Side::East
        } else {
            Side::West
        };
    }
    if direction.y > 0.0 {
        Side::South
    } else {
        Side::North
    }
}
