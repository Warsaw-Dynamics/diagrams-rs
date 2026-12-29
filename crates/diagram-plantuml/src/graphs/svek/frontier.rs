//! The border of a group that has points on it.
//! Follows PlantUML MIT FrontierCalculator. Copyright 2009-2024 Arnaud Roques.
use crate::scene::{Point, Rect};

/// How far the border keeps from a point near its corner.
const CORNER_ROOM: f64 = 18.;

pub(super) struct Frontier {
    /// The group as dot has it.
    pub area: Rect,
    /// Around its members.
    pub inside: Option<Rect>,
    /// The middles of the points on the border.
    pub points: Vec<Point>,
    /// Whether ranks go from left to right.
    pub is_across: bool,
    pub least_width: Option<f64>,
}

/// A range on one axis with both of its ends.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Span {
    start: f64,
    end: f64,
}

impl Span {
    fn has_end_at(self, value: f64) -> bool {
        value == self.start || value == self.end
    }

    /// Ends without a point go back to where dot has them.
    fn fit(self, points: &[f64], usual: Self) -> Self {
        Self {
            start: if points.contains(&self.start) {
                self.start
            } else {
                usual.start
            },
            end: if points.contains(&self.end) {
                self.end
            } else {
                usual.end
            },
        }
    }

    /// Makes room at the ends that have points of the other borders close by, given with whether they are in a
    /// corner that needs no room.
    fn widened(self, points: &[(f64, bool)]) -> Self {
        let is_near = |end: f64| {
            points
                .iter()
                .any(|(point, _)| (point - end).abs() < CORNER_ROOM)
        };
        let is_corner = |end: f64| {
            points
                .iter()
                .any(|(point, is_corner)| *is_corner && *point == end)
        };
        let room = |end: f64| {
            if is_near(end) && !is_corner(end) {
                CORNER_ROOM
            } else {
                0.
            }
        };
        Self {
            start: self.start - room(self.start),
            end: self.end + room(self.end),
        }
    }

    fn at_least(self, width: f64, first: f64) -> Self {
        let missing = width - (self.end - self.start);
        if missing <= 0. {
            return self;
        }
        let start = self.start - missing / 2.;
        let shift = (first - start).max(0.);
        Self {
            start: start + shift,
            end: self.end + missing / 2. + shift,
        }
    }
}

pub(super) fn fit_border(frontier: &Frontier) -> Rect {
    let area = frontier.area;
    let points = &frontier.points;
    let middle = Point::new((area.x + area.right()) / 2., (area.y + area.bottom()) / 2.);
    let core = Rect::new(Point::new(middle.x - 1., middle.y - 1.), 2., 2.);
    let core = frontier.inside.unwrap_or(core);
    let around = |start: f64, end: f64, values: &[f64]| Span {
        start: values.iter().copied().fold(start, f64::min),
        end: values.iter().copied().fold(end, f64::max),
    };
    let (xs, ys): (Vec<_>, Vec<_>) = points.iter().map(|point| (point.x, point.y)).unzip();
    let usual = (
        Span {
            start: area.x,
            end: area.right(),
        },
        Span {
            start: area.y,
            end: area.bottom(),
        },
    );
    let across = around(core.x, core.right(), &xs).fit(&xs, usual.0);
    let down = around(core.y, core.bottom(), &ys).fit(&ys, usual.1);
    // Of the points on the borders across an axis, where they are on it.
    let on_borders =
        |along: &[f64], other: &[f64], (span, is_free): (Span, bool)| -> Vec<(f64, bool)> {
            let pairs = along.iter().copied().zip(other.iter().copied());
            pairs
                .filter(|(_, other)| span.has_end_at(*other))
                .map(|(at, _)| (at, is_free))
                .collect()
        };
    let wide = across.widened(&on_borders(&xs, &ys, (down, frontier.is_across)));
    let high = down.widened(&on_borders(&ys, &xs, (across, !frontier.is_across)));
    let wide = frontier
        .least_width
        .map_or(wide, |width| wide.at_least(width, area.x));
    Rect::new(
        Point::new(wide.start, high.start),
        wide.end - wide.start,
        high.end - high.start,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_put_the_border_through_its_points() {
        // given
        let frontier = Frontier {
            area: Rect::new(Point::new(0., 0.), 200., 100.),
            inside: Some(Rect::new(Point::new(50., 30.), 100., 40.)),
            points: vec![Point::new(100., 12.), Point::new(100., 90.)],
            is_across: false,
            least_width: None,
        };
        // when
        let border = fit_border(&frontier);
        // then
        assert_eq!(border, Rect::new(Point::new(0., 12.), 200., 78.));
    }

    #[test]
    fn should_keep_the_corner_off_a_point() {
        // given
        let frontier = Frontier {
            area: Rect::new(Point::new(0., 0.), 200., 100.),
            inside: None,
            points: vec![Point::new(10., 12.)],
            is_across: false,
            least_width: Some(300.),
        };
        // when
        let border = fit_border(&frontier);
        // then
        assert_eq!((border.x, border.y, border.width), (0., 12., 300.));
    }
}
