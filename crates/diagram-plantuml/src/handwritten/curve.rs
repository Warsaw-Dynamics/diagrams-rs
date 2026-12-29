//! Curves that are drawn by hand as lines between some of their points.
//! Translated from PlantUML MIT klimt/geom/XCubicCurve2D. Copyright 2009-2024 Arnaud Roques.
use crate::scene::Point;

pub(super) fn measure(one: Point, other: Point) -> f64 {
    f64::hypot(other.x - one.x, other.y - one.y)
}

#[derive(Clone, Copy)]
pub(super) struct Curve {
    pub from: Point,
    pub control1: Point,
    pub control2: Point,
    pub to: Point,
}

impl Curve {
    /// Whether both controls are at the corner that it rounds, as in the outlines of graphs.
    fn is_corner(&self) -> bool {
        const TAB_END: f64 = 1.;
        let corners = [
            Point {
                x: self.from.x,
                y: self.to.y,
            },
            Point {
                x: self.to.x,
                y: self.from.y,
            },
        ];
        let is_there = |corner: Point| measure(self.control1, corner) <= TAB_END;
        let is_bent = self.from.x != self.to.x && self.from.y != self.to.y;
        is_bent && self.control1 == self.control2 && corners.into_iter().any(is_there)
    }

    /// Whether it is a piece of a circle. The original draws only the ends of those.
    pub(super) fn is_arc(&self) -> bool {
        const LEAST_TURN: f64 = 0.1;
        if self.is_corner() {
            return true;
        }
        let (first, last) = (
            measure(self.from, self.control1),
            measure(self.control2, self.to),
        );
        let chord = measure(self.from, self.to);
        let across = Point {
            x: (self.to.x - self.from.x) / chord,
            y: (self.to.y - self.from.y) / chord,
        };
        let along =
            |from: Point, to: Point| (to.x - from.x) * across.x + (to.y - from.y) * across.y;
        let half_turn = (along(self.from, self.control1) / first)
            .clamp(-1., 1.)
            .acos();
        let radius = chord / (2. * half_turn.sin());
        let reach = 4. / 3. * (half_turn / 2.).tan() * radius;
        let is_even = (first - last).abs() < 0.01 * reach
            && (along(self.from, self.control1) - along(self.control2, self.to)).abs()
                < 0.01 * reach;
        half_turn > LEAST_TURN && is_even && (first - reach).abs() < 0.01 * reach
    }

    /// How far the control points are from the line between the ends.
    pub(super) fn find_flatness(&self) -> f64 {
        let distance = |point: Point| {
            let (dx, dy) = (self.to.x - self.from.x, self.to.y - self.from.y);
            let length = dx * dx + dy * dy;
            let along = ((point.x - self.from.x) * dx + (point.y - self.from.y) * dy) / length;
            let along = if length > 0. { along.clamp(0., 1.) } else { 0. };
            measure(
                point,
                Point {
                    x: self.from.x + along * dx,
                    y: self.from.y + along * dy,
                },
            )
        };
        distance(self.control1).max(distance(self.control2))
    }

    /// Both halves.
    pub(super) fn split(&self) -> (Self, Self) {
        let middle = |one: Point, other: Point| Point {
            x: (one.x + other.x) / 2.,
            y: (one.y + other.y) / 2.,
        };
        let centre = middle(self.control1, self.control2);
        let (first, last) = (
            middle(self.from, self.control1),
            middle(self.control2, self.to),
        );
        let (before, after) = (middle(first, centre), middle(centre, last));
        let half = middle(before, after);
        let left = Self {
            from: self.from,
            control1: first,
            control2: before,
            to: half,
        };
        (
            left,
            Self {
                from: half,
                control1: after,
                control2: last,
                to: self.to,
            },
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn curve(ends: [(f64, f64); 4]) -> Curve {
        let [from, control1, control2, to] = ends.map(|(x, y)| Point::new(x, y));
        Curve {
            from,
            control1,
            control2,
            to,
        }
    }

    #[test]
    fn should_know_pieces_of_circles() {
        // given
        let quarter = curve([(0., 10.), (0., 4.477), (4.477, 0.), (10., 0.)]);
        let corner = curve([(0., 10.), (0., 0.), (0., 0.), (10., 0.)]);
        let bow = curve([(0., 0.), (10., 0.), (10., 20.), (0., 30.)]);
        let level = curve([(0., 0.), (15., 0.), (15., 0.), (30., 0.)]);
        // when
        let arcs = [quarter, corner, bow, level].map(|curve| curve.is_arc());
        // then
        assert_eq!(arcs, [true, true, false, false]);
    }

    #[test]
    fn should_split_in_the_middle() {
        // given
        let bow = curve([(0., 0.), (0., 40.), (40., 40.), (40., 0.)]);
        // when
        let (left, right) = bow.split();
        // then
        assert_eq!(
            (left.to, right.from),
            (Point::new(20., 30.), Point::new(20., 30.))
        );
        assert_eq!(bow.find_flatness(), 40.);
    }
}
