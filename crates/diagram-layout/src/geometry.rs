//! Points, boxes and curves.

use std::ops::{Add, Sub};

/// A position, an offset or a direction.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

impl Point {
    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }

    pub(crate) fn scaled(self, factor: f64) -> Self {
        Self::new(self.x * factor, self.y * factor)
    }

    pub(crate) fn length(self) -> f64 {
        self.x.hypot(self.y)
    }

    pub(crate) fn dot(self, other: Self) -> f64 {
        self.x * other.x + self.y * other.y
    }

    pub(crate) fn towards(self, other: Self, share: f64) -> Self {
        self + (other - self).scaled(share)
    }

    /// The vector with length 1; `None` when it has no direction.
    pub(crate) fn unit(self) -> Option<Self> {
        let length = self.length();
        (length > 1e-9).then(|| self.scaled(1.0 / length))
    }
}

impl Add for Point {
    type Output = Self;

    fn add(self, other: Self) -> Self {
        Self::new(self.x + other.x, self.y + other.y)
    }
}

impl Sub for Point {
    type Output = Self;

    fn sub(self, other: Self) -> Self {
        Self::new(self.x - other.x, self.y - other.y)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Size {
    pub width: f64,
    pub height: f64,
}

impl Size {
    pub const fn new(width: f64, height: f64) -> Self {
        Self { width, height }
    }
}

/// A box given by its top left corner.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

/// A cubic Bézier curve.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cubic {
    pub from: Point,
    pub control_1: Point,
    pub control_2: Point,
    pub to: Point,
}

impl Rect {
    pub(crate) fn from_corners(a: Point, b: Point) -> Self {
        let corner = Point::new(a.x.min(b.x), a.y.min(b.y));
        Self {
            x: corner.x,
            y: corner.y,
            width: (a.x - b.x).abs(),
            height: (a.y - b.y).abs(),
        }
    }

    pub(crate) fn around(centre: Point, half: Point) -> Self {
        Self::from_corners(centre - half, centre + half)
    }

    pub(crate) fn right(&self) -> f64 {
        self.x + self.width
    }

    pub(crate) fn bottom(&self) -> f64 {
        self.y + self.height
    }

    pub(crate) fn centre(&self) -> Point {
        Point::new(self.x + self.width / 2.0, self.y + self.height / 2.0)
    }

    pub(crate) fn contains(&self, point: Point) -> bool {
        (self.x..=self.right()).contains(&point.x) && (self.y..=self.bottom()).contains(&point.y)
    }

    pub(crate) fn union(self, other: Self) -> Self {
        Self::from_corners(
            Point::new(self.x.min(other.x), self.y.min(other.y)),
            Point::new(
                self.right().max(other.right()),
                self.bottom().max(other.bottom()),
            ),
        )
    }

    /// The area shared with `other`, 0 when they are apart.
    pub(crate) fn overlap(&self, other: &Self) -> f64 {
        let width = self.right().min(other.right()) - self.x.max(other.x);
        let height = self.bottom().min(other.bottom()) - self.y.max(other.y);
        width.max(0.0) * height.max(0.0)
    }
}

impl Cubic {
    /// A straight curve.
    pub fn line(from: Point, to: Point) -> Self {
        Self {
            from,
            control_1: from.towards(to, 1.0 / 3.0),
            control_2: from.towards(to, 2.0 / 3.0),
            to,
        }
    }

    /// The point at `t`, from 0 at the start to 1 at the end.
    pub fn at(&self, t: f64) -> Point {
        self.split(t).0.to
    }

    /// The parts before and after `t`.
    pub fn split(&self, t: f64) -> (Self, Self) {
        let a = self.from.towards(self.control_1, t);
        let middle = self.control_1.towards(self.control_2, t);
        let d = self.control_2.towards(self.to, t);
        let b = a.towards(middle, t);
        let c = middle.towards(d, t);
        let point = b.towards(c, t);
        (
            Self {
                from: self.from,
                control_1: a,
                control_2: b,
                to: point,
            },
            Self {
                from: point,
                control_1: c,
                control_2: d,
                to: self.to,
            },
        )
    }

    pub(crate) fn reversed(&self) -> Self {
        Self {
            from: self.to,
            control_1: self.control_2,
            control_2: self.control_1,
            to: self.from,
        }
    }

    /// The smallest box around the curve.
    pub(crate) fn bounds(&self) -> Rect {
        let xs = [self.from.x, self.control_1.x, self.control_2.x, self.to.x];
        let ys = [self.from.y, self.control_1.y, self.control_2.y, self.to.y];
        turning_points(xs)
            .into_iter()
            .chain(turning_points(ys))
            .filter(|t| (0.0..=1.0).contains(t))
            .map(|t| self.at(t))
            .fold(Rect::from_corners(self.from, self.to), |bounds, point| {
                bounds.union(Rect::from_corners(point, point))
            })
    }
}

/// Where the derivative of one coordinate of a cubic is zero; not a number where it is not.
fn turning_points([p0, p1, p2, p3]: [f64; 4]) -> [f64; 2] {
    let a = p3 - 3.0 * p2 + 3.0 * p1 - p0;
    let b = 2.0 * (p2 - 2.0 * p1 + p0);
    let c = p1 - p0;
    if a.abs() < 1e-12 {
        return [-c / b, f64::NAN];
    }
    let root = (b * b - 4.0 * a * c).sqrt();
    [(-b + root) / (2.0 * a), (-b - root) / (2.0 * a)]
}
