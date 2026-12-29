//! Lines between elements: cutting them for arrowheads, finding their middle.
//! Follows PlantUML MIT DotPath and BezierUtils. Copyright 2009-2024 Arnaud Roques.
use super::block::{curve, go};
use crate::scene::{Point, Rect, Segment};

/// The course of a link in pieces that follow each other.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Course(Vec<[Point; 4]>);

impl Course {
    /// The curve through a start and three points for each piece after it.
    pub fn through(points: &[Point]) -> Option<Self> {
        let (start, rest) = points.split_first()?;
        let (pieces, []) = rest.as_chunks::<3>() else {
            return None;
        };
        let ends = pieces.iter().map(|[_, _, end]| *end);
        let starts = [*start].into_iter().chain(ends);
        let pieces = starts
            .zip(pieces)
            .map(|(start, [a, b, end])| [start, *a, *b, *end]);
        let pieces: Vec<_> = pieces.collect();
        (!pieces.is_empty()).then_some(Self(pieces))
    }

    /// Whether it is one curve.
    pub fn is_single(&self) -> bool {
        self.0.len() == 1
    }

    pub fn start(&self) -> Point {
        self.0.first().map_or(Point::default(), |piece| piece[0])
    }

    pub fn end(&self) -> Point {
        self.0.last().map_or(Point::default(), |piece| piece[3])
    }

    /// Unit vector along the course at its end.
    pub fn end_direction(&self) -> Point {
        self.0.last().map_or(Point::new(0., 1.), direction_at_end)
    }

    pub fn reversed(&self) -> Self {
        Self(
            self.0
                .iter()
                .rev()
                .map(|[a, b, c, d]| [*d, *c, *b, *a])
                .collect(),
        )
    }

    pub fn moved(&self, by: Point) -> Self {
        Self(
            self.0
                .iter()
                .map(|piece| piece.map(|point| add(point, by)))
                .collect(),
        )
    }

    /// Moves the end with its control point.
    pub fn with_end_moved(&self, by: Point) -> Self {
        let mut pieces = self.0.clone();
        if let Some([_, _, control, end]) = pieces.last_mut() {
            (*control, *end) = (add(*control, by), add(*end, by));
        }
        Self(pieces)
    }

    /// Moves the start with its control point; a first piece that is shorter than the way goes first.
    pub fn with_start_moved(&self, by: Point) -> Self {
        let mut pieces = self.0.clone();
        let mut by = by;
        if let [first, second, ..] = pieces.as_slice()
            && by.x.hypot(by.y) >= distance(first[0], first[3])
        {
            by = minus(by, minus(second[0], first[0]));
            pieces.remove(0);
        }
        if let Some([start, control, _, _]) = pieces.first_mut() {
            (*start, *control) = (add(*start, by), add(*control, by));
        }
        Self(pieces)
    }

    /// Room for a head of this length at the end.
    pub fn shortened(&self, length: f64) -> Self {
        let direction = self.end_direction();
        self.with_end_moved(Point::new(-direction.x * length, -direction.y * length))
    }

    /// Cuts off what lies inside the groups around its start and its end.
    pub fn clipped(&self, tail: Option<Rect>, head: Option<Rect>) -> Self {
        let left = match tail {
            Some(area) => self.reversed().ending_at(area).reversed(),
            None => self.clone(),
        };
        head.map_or(left.clone(), |area| left.ending_at(area))
    }

    /// The course up to where it goes into `area`; all of it, if it never does or starts there.
    fn ending_at(&self, area: Rect) -> Self {
        const HALVINGS: usize = 8;
        if !holds(area, self.end()) {
            return self.clone();
        }
        let Some(at) = self.0.iter().position(|piece| holds(area, piece[3])) else {
            return self.clone();
        };
        if holds(area, self.0[at][0]) {
            return self.clone();
        }
        let mut pieces = self.0[..at].to_vec();
        let mut current = self.0[at];
        for _ in 0..HALVINGS {
            let (first, second) = split(current, 0.5);
            if holds(area, first[3]) {
                current = first;
            } else {
                pieces.push(first);
                current = second;
            }
        }
        if pieces.is_empty() {
            self.clone()
        } else {
            Self(pieces)
        }
    }

    /// The point halfway and the direction there: where the course is closest to both of its ends.
    pub fn middle(&self) -> (Point, Point) {
        let (start, end) = (self.start(), self.end());
        let cost = |point: Point| distance(point, start).powi(2) + distance(point, end).powi(2);
        let halves = self.0.iter().map(|piece| split(*piece, 0.5));
        let spots = halves.flat_map(|(left, right)| {
            [
                (left[0], direction_at_start(&left)),
                (left[3], direction_at_end(&left)),
                (right[3], direction_at_end(&right)),
            ]
        });
        spots
            .reduce(|best, spot| {
                if cost(spot.0) < cost(best.0) {
                    spot
                } else {
                    best
                }
            })
            .unwrap_or((end, self.end_direction()))
    }

    /// Points along the course, close to each other.
    pub fn sample(&self) -> Vec<Point> {
        const FLAT: f64 = 0.5;
        const APART: f64 = 4.;
        const DEEPEST: usize = 12;
        let mut samples = Vec::new();
        let mut open: Vec<_> = self.0.iter().map(|piece| (*piece, 0)).collect();
        while let Some((piece, depth)) = open.pop() {
            let [start, a, b, end] = piece;
            let off = from_segment(a, (start, end)).max(from_segment(b, (start, end)));
            if depth < DEEPEST && (off * off > FLAT || distance(a, b) > APART) {
                let (left, right) = split(piece, 0.5);
                open.extend([(left, depth + 1), (right, depth + 1)]);
            } else {
                samples.extend([a, b]);
            }
        }
        samples
    }

    pub fn segments(&self) -> Vec<Segment> {
        let start = self.start();
        let pieces = self
            .0
            .iter()
            .map(|[_, b, c, d]| curve((b.x, b.y), (c.x, c.y), (d.x, d.y)));
        [go(start.x, start.y)].into_iter().chain(pieces).collect()
    }
}

fn distance(a: Point, b: Point) -> f64 {
    (a.x - b.x).hypot(a.y - b.y)
}

fn add(a: Point, b: Point) -> Point {
    Point::new(a.x + b.x, a.y + b.y)
}

fn minus(a: Point, b: Point) -> Point {
    Point::new(a.x - b.x, a.y - b.y)
}

fn direction(from: Point, to: Point) -> Point {
    let length = distance(from, to);
    if length > 0. {
        return Point::new((to.x - from.x) / length, (to.y - from.y) / length);
    }
    Point::new(1., 0.)
}

fn direction_at_start([start, control, _, end]: &[Point; 4]) -> Point {
    direction(*start, if start == control { *end } else { *control })
}

fn direction_at_end([start, _, control, end]: &[Point; 4]) -> Point {
    direction(if control == end { *start } else { *control }, *end)
}

/// Whether a point is inside or on the left or upper border.
fn holds(area: Rect, point: Point) -> bool {
    (area.x..area.right()).contains(&point.x) && (area.y..area.bottom()).contains(&point.y)
}

fn from_segment(point: Point, (start, end): (Point, Point)) -> f64 {
    let (along, to) = (minus(end, start), minus(point, start));
    let length = along.x * along.x + along.y * along.y;
    let share = if length > 0. {
        (along.x * to.x + along.y * to.y) / length
    } else {
        0.
    };
    let share = share.clamp(0., 1.);
    distance(
        point,
        Point::new(start.x + along.x * share, start.y + along.y * share),
    )
}

/// De Casteljau's subdivision.
fn split([a, b, c, d]: [Point; 4], share: f64) -> ([Point; 4], [Point; 4]) {
    let mix = |p: Point, q: Point| Point::new(p.x + (q.x - p.x) * share, p.y + (q.y - p.y) * share);
    let (ab, bc, cd) = (mix(a, b), mix(b, c), mix(c, d));
    let (abc, bcd) = (mix(ab, bc), mix(bc, cd));
    let middle = mix(abc, bcd);
    ([a, ab, abc, middle], [middle, bcd, cd, d])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_shorten_and_find_the_middle() {
        // given
        let heights = [0., 10. / 3., 20. / 3., 10., 50. / 3., 70. / 3., 30.];
        let course = Course::through(&heights.map(|y| Point::new(0., y))).unwrap();
        // when
        let shortened = course.shortened(22.);
        let (middle, direction) = course.middle();
        // then
        assert_eq!(shortened.end().y, 8.);
        assert_eq!(middle.y, 10.);
        assert_eq!((direction.x, direction.y), (0., 1.));
    }
}
