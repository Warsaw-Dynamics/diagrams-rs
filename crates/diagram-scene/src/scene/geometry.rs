use super::{
    Image, Path, Point, Rect, RectShape, Scene, Segment, Shape, TextFit, TextMetrics, TextRun, Turn,
};

impl Point {
    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }

    pub fn translated(self, offset: Self) -> Self {
        Self::new(self.x + offset.x, self.y + offset.y)
    }
}

impl Rect {
    pub const fn new(origin: Point, width: f64, height: f64) -> Self {
        Self {
            x: origin.x,
            y: origin.y,
            width,
            height,
        }
    }

    pub fn translated(self, offset: Point) -> Self {
        Self {
            x: self.x + offset.x,
            y: self.y + offset.y,
            ..self
        }
    }

    pub fn right(self) -> f64 {
        self.x + self.width
    }

    pub fn bottom(self) -> f64 {
        self.y + self.height
    }

    pub fn contains(self, point: Point) -> bool {
        (self.x..=self.right()).contains(&point.x) && (self.y..=self.bottom()).contains(&point.y)
    }

    /// The smallest rectangle that holds both.
    pub fn union(self, other: Self) -> Self {
        let x = self.x.min(other.x);
        let y = self.y.min(other.y);
        Self {
            x,
            y,
            width: self.right().max(other.right()) - x,
            height: self.bottom().max(other.bottom()) - y,
        }
    }
}

impl Scene {
    /// The bounds of all shapes, without margins; `None` when there are none.
    pub fn content_bounds(&self) -> Option<Rect> {
        self.elements
            .iter()
            .flat_map(|element| &element.shapes)
            .filter_map(Shape::bounds)
            .reduce(Rect::union)
    }
}

impl Shape {
    /// The geometry's bounds, not counting stroke width; `None` for an empty path.
    pub fn bounds(&self) -> Option<Rect> {
        match self {
            Self::Rect(rect) => Some(rect.bounds),
            Self::Ellipse { bounds, .. } => Some(*bounds),
            Self::Path(path) => path.bounds(),
            Self::Text(run) => Some(run.bounds()),
            Self::Image(image) => Some(image.bounds),
        }
    }

    /// The same shape moved by `offset`.
    pub fn translated(&self, offset: Point) -> Self {
        match self.clone() {
            Self::Rect(rect) => Self::Rect(RectShape {
                bounds: rect.bounds.translated(offset),
                ..rect
            }),
            Self::Ellipse { bounds, style } => Self::Ellipse {
                bounds: bounds.translated(offset),
                style,
            },
            Self::Path(path) => Self::Path(path.translated(offset)),
            Self::Text(run) => Self::Text(TextRun {
                origin: run.origin.translated(offset),
                ..run
            }),
            Self::Image(image) => Self::Image(Image {
                bounds: image.bounds.translated(offset),
                ..image
            }),
        }
    }
}

impl TextRun {
    /// The reserved box.
    pub fn bounds(&self) -> Rect {
        let TextMetrics {
            advance,
            ascent,
            descent,
        } = self.metrics;
        let Point { x, y } = self.origin;
        let height = ascent + descent;
        let (corner, width, height) = match self.turn {
            Turn::None => (Point::new(x, y - ascent), advance, height),
            Turn::Up => (Point::new(x - ascent, y - advance), height, advance),
            Turn::Down => (Point::new(x - descent, y), height, advance),
        };
        Rect::new(corner, width, height)
    }

    /// The run as wide as a font of the painter makes it, where `fit` puts it.
    pub fn with_advance(self, advance: f64) -> Self {
        let spare = self.metrics.advance - advance;
        let lead = match self.fit {
            TextFit::Stretched | TextFit::Start => 0.,
            TextFit::Middle => spare / 2.,
            TextFit::End => spare,
        };
        Self {
            origin: self.along(lead),
            metrics: TextMetrics {
                advance,
                ..self.metrics
            },
            ..self
        }
    }

    /// The point of the baseline at this distance from its start.
    pub fn along(&self, distance: f64) -> Point {
        let Point { x, y } = self.origin;
        match self.turn {
            Turn::None => Point::new(x + distance, y),
            Turn::Up => Point::new(x, y - distance),
            Turn::Down => Point::new(x, y + distance),
        }
    }
}

impl Path {
    fn translated(self, offset: Point) -> Self {
        Self {
            segments: self
                .segments
                .iter()
                .map(|segment| segment.translated(offset))
                .collect(),
            ..self
        }
    }

    /// The tight bounds of the outline; `None` when it has no points.
    pub fn bounds(&self) -> Option<Rect> {
        let mut current = Point::default();
        let mut bounds: Option<Rect> = None;
        for segment in &self.segments {
            let covered = match *segment {
                Segment::MoveTo(to) | Segment::LineTo(to) => at(to),
                Segment::CubicTo {
                    control1,
                    control2,
                    to,
                } => cubic_bounds([current, control1, control2, to]),
                Segment::Close => continue,
            };
            bounds = Some(bounds.map_or(covered, |known| known.union(covered)));
            current = segment.end().unwrap_or(current);
        }
        bounds
    }
}

impl Segment {
    fn translated(self, offset: Point) -> Self {
        match self {
            Self::MoveTo(to) => Self::MoveTo(to.translated(offset)),
            Self::LineTo(to) => Self::LineTo(to.translated(offset)),
            Self::CubicTo {
                control1,
                control2,
                to,
            } => Self::CubicTo {
                control1: control1.translated(offset),
                control2: control2.translated(offset),
                to: to.translated(offset),
            },
            Self::Close => Self::Close,
        }
    }

    /// Where the segment ends; `None` for `Close`.
    pub fn end(&self) -> Option<Point> {
        match *self {
            Self::MoveTo(to) | Self::LineTo(to) | Self::CubicTo { to, .. } => Some(to),
            Self::Close => None,
        }
    }
}

fn at(point: Point) -> Rect {
    Rect::new(point, 0., 0.)
}

fn cubic_bounds(points: [Point; 4]) -> Rect {
    let turns = [points.map(|p| p.x), points.map(|p| p.y)]
        .into_iter()
        .flat_map(cubic_turns);
    turns
        .map(|t| at(cubic_point(points, t)))
        .fold(at(points[0]).union(at(points[3])), Rect::union)
}

/// The parameters strictly inside the curve at which one coordinate stops growing or shrinking.
fn cubic_turns([p0, p1, p2, p3]: [f64; 4]) -> impl Iterator<Item = f64> {
    let a = p3 - 3. * p2 + 3. * p1 - p0;
    let b = 2. * (p2 - 2. * p1 + p0);
    let c = p1 - p0;
    let root = (b * b - 4. * a * c).max(0.).sqrt();
    // The numerically stable quadratic formula: the second root stays exact as `a` nears zero.
    let q = -0.5 * (b + root.copysign(b));
    [q / a, c / q].into_iter().filter(|t| *t > 0. && *t < 1.)
}

fn cubic_point(points: [Point; 4], t: f64) -> Point {
    let s = 1. - t;
    let weights = [s * s * s, 3. * s * s * t, 3. * s * t * t, t * t * t];
    points
        .iter()
        .zip(weights)
        .fold(Point::default(), |sum, (point, weight)| {
            Point::new(sum.x + point.x * weight, sum.y + point.y * weight)
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scene::Style;

    fn curve(control1: Point, control2: Point, to: Point) -> Path {
        Path {
            segments: vec![
                Segment::MoveTo(Point::default()),
                Segment::CubicTo {
                    control1,
                    control2,
                    to,
                },
            ],
            style: Style::default(),
        }
    }

    #[test]
    fn should_bound_a_curve_by_its_extremes_rather_than_its_control_points() {
        // given
        let path = curve(
            Point::new(0., 40.),
            Point::new(100., 40.),
            Point::new(100., 0.),
        );
        // when
        let bounds = path.bounds().unwrap();
        // then
        assert_eq!((bounds.x, bounds.width), (0., 100.));
        assert_eq!((bounds.y, bounds.height), (0., 30.));
    }

    #[test]
    fn should_bound_a_straight_curve_by_its_ends() {
        // given
        let path = curve(
            Point::new(10., 0.),
            Point::new(20., 0.),
            Point::new(30., 0.),
        );
        // when
        let bounds = path.bounds().unwrap();
        // then
        assert_eq!(bounds, Rect::new(Point::default(), 30., 0.));
    }

    #[test]
    fn should_have_no_bounds_without_points() {
        // given
        let path = Path {
            segments: vec![Segment::Close],
            style: Style::default(),
        };
        // when
        let bounds = path.bounds();
        // then
        assert_eq!(bounds, None);
    }
}
