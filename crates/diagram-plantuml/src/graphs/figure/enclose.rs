//! The smallest circle around points.
//! Follows PlantUML MIT svek.image.SmallestEnclosingCircle and Circle. Copyright 2009-2024 Arnaud Roques.
use crate::scene::Point;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Circle {
    pub centre: Point,
    pub radius: f64,
}

impl Circle {
    fn around(points: &[Point]) -> Self {
        match *points {
            [] => Self::at(Point::new(0., 0.)),
            [point] => Self::at(point),
            [first, second] => {
                let centre = Point::new((first.x + second.x) / 2., (first.y + second.y) / 2.);
                Self {
                    centre,
                    radius: distance(first, centre),
                }
            }
            [first, second, third, ..] if third.y == second.y => {
                Self::through(second, first, third)
            }
            [first, second, third, ..] => Self::through(first, second, third),
        }
    }

    fn at(centre: Point) -> Self {
        Self { centre, radius: 0. }
    }

    fn through(a: Point, b: Point, c: Point) -> Self {
        let dividend = c.x * c.x * (a.y - b.y)
            + (a.x * a.x + (a.y - b.y) * (a.y - c.y)) * (b.y - c.y)
            + b.x * b.x * (-a.y + c.y);
        let divisor = 2. * (c.x * (a.y - b.y) + a.x * (b.y - c.y) + b.x * (-a.y + c.y));
        let x = dividend / divisor;
        let y = (b.y + c.y) / 2. - (c.x - b.x) / (c.y - b.y) * (x - (b.x + c.x) / 2.);
        let centre = Point::new(x, y);
        Self {
            centre,
            radius: distance(centre, a),
        }
    }

    fn holds(&self, point: Point) -> bool {
        distance(self.centre, point) <= self.radius
    }
}

fn distance(a: Point, b: Point) -> f64 {
    let (x, y) = (a.x - b.x, a.y - b.y);
    (x * x + y * y).sqrt()
}

pub(super) fn enclose(points: &[Point]) -> Circle {
    grow(points, &[])
}

/// The circle around `points` with up to three points known to be on it.
fn grow(points: &[Point], border: &[Point]) -> Circle {
    let mut circle = Circle::around(border);
    if border.len() == 3 {
        return circle;
    }
    for (index, &point) in points.iter().enumerate() {
        if !circle.holds(point) {
            circle = grow(&points[..index], &[border, &[point]].concat());
        }
    }
    circle
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_enclose_all_points_closely() {
        // given
        let points =
            [(0., 0.), (6., 0.), (0., 8.), (6., 8.), (3., 3.)].map(|(x, y)| Point::new(x, y));
        // when
        let circle = enclose(&points);
        // then
        assert_eq!(
            (circle.centre.x, circle.centre.y, circle.radius),
            (3., 4., 5.)
        );
    }
}
