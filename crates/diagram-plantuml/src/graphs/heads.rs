//! Arrowheads and the symbols halfway a link.
//! Geometry follows PlantUML MIT svek.extremity. Copyright 2009-2024 Arnaud Roques.
use super::{
    block::{circle, closed, curve, go, open, path, rect, to},
    syntax::{Head, Middle, Side},
};
use crate::scene::{Color, Point, Shape, Stroke, Style};

/// Colours of a link's ends.
#[derive(Clone, Debug)]
pub(super) struct Ink {
    pub color: Color,
    pub width: f64,
    /// Behind hollow heads.
    pub paper: Color,
}

impl Ink {
    /// For heads whose line does not depend on that of their link.
    fn heavy(&self) -> Self {
        Self {
            width: 1.5,
            ..*self
        }
    }

    fn stroke(&self) -> Style {
        Style::stroked(Stroke::solid(self.color, self.width))
    }

    fn solid(&self) -> Style {
        Style::filled(self.color).with_stroke(Stroke::solid(self.color, self.width))
    }

    fn hollow(&self) -> Style {
        Style::filled(self.paper).with_stroke(Stroke::solid(self.color, self.width))
    }
}

/// Where a link ends, as far as its head needs to know.
#[derive(Clone, Copy, Debug)]
pub(super) struct End {
    pub tip: Point,
    /// Unit vector towards the element.
    pub direction: Point,
    /// The side of the element that the link touches.
    pub side: Option<Side>,
}

impl End {
    fn towards(tip: Point, direction: Point) -> Self {
        Self {
            tip,
            direction: straighten(direction),
            side: None,
        }
    }

    /// A point given relative to a tip at the origin that points right.
    fn at(&self, (x, y): (f64, f64)) -> (f64, f64) {
        let Point { x: dx, y: dy } = self.direction;
        (self.tip.x + x * dx - y * dy, self.tip.y + x * dy + y * dx)
    }

    fn all<const N: usize>(&self, points: [(f64, f64); N]) -> [(f64, f64); N] {
        points.map(|point| self.at(point))
    }

    fn circle(&self, x: f64, radius: f64, style: Style) -> Shape {
        let (x, y) = self.at((x, 0.));
        circle(Point::new(x, y), radius, style)
    }

    /// A line across the link.
    fn bar(&self, x: f64, half: f64, style: Style) -> Shape {
        self.line([(x, -half), (x, half)], style)
    }

    fn line(&self, ends: [(f64, f64); 2], style: Style) -> Shape {
        open(&self.all(ends), style)
    }

    /// An arc around the tip that opens towards the element, `half` degrees to both sides.
    fn arc(&self, radius: f64, half: f64, style: Style) -> Shape {
        let (sin, cos) = half.to_radians().sin_cos();
        // Two curves, each over `half` degrees.
        let pull = 4. / 3. * (half.to_radians() / 4.).tan();
        let start = (-cos - pull * sin, -sin + pull * cos);
        let points = [
            (-cos, -sin),
            start,
            (-1., -pull),
            (-1., 0.),
            (-1., pull),
            (start.0, -start.1),
            (-cos, sin),
        ];
        let points = self.all(points.map(|(x, y)| (x * radius, y * radius)));
        let [from, a, b, middle, c, d, to] = points;
        path(
            vec![go(from.0, from.1), curve(a, b, middle), curve(c, d, to)],
            style,
        )
    }
}

/// Takes a direction that is next to upright or level for exactly that.
fn straighten(direction: Point) -> Point {
    const NEAR: f64 = 0.05;
    let angle = direction.y.atan2(direction.x).to_degrees();
    let right = (angle / 90.).round() * 90.;
    if (angle - right).abs() >= NEAR {
        return direction;
    }
    Point::new(
        right.to_radians().cos().round(),
        right.to_radians().sin().round(),
    )
}

/// How much of the line a head covers.
pub(super) fn length(head: Head) -> f64 {
    match head {
        Head::None => 0.,
        Head::Arrow | Head::Square => 5.,
        Head::Extends | Head::Redefines | Head::DefinedBy | Head::CircleCrowfoot => 18.,
        Head::Composition | Head::Aggregation | Head::Circle | Head::FilledCircle => 12.,
        Head::Plus => 16.,
        Head::CircleLine => 15.,
        Head::Socket | Head::CircleConnect => 10.,
        _ => 8.,
    }
}

pub(super) fn draw(head: Head, end: &End, ink: &Ink) -> Vec<Shape> {
    let end = &End {
        direction: straighten(end.direction),
        ..*end
    };
    match head {
        Head::None => Vec::new(),
        Head::Arrow => vec![draw_arrow(end, 0., ink)],
        Head::ArrowCircle => vec![
            draw_arrow(end, -5., ink),
            end.circle(0., 5., ink.heavy().hollow()),
        ],
        Head::Triangle => vec![closed(
            &end.all([(0., 0.), (-8., -3.), (-8., 3.)]),
            ink.solid(),
        )],
        Head::Extends => vec![closed(
            &end.all([(0., 0.), (-18., -6.), (-18., 6.)]),
            ink.stroke(),
        )],
        Head::Redefines | Head::DefinedBy => draw_extends(head, end, ink),
        Head::Composition => vec![closed(&end.all(DIAMOND), ink.solid())],
        Head::Aggregation => vec![closed(&end.all(DIAMOND), ink.stroke())],
        Head::Circle => vec![end.circle(-6., 6., ink.heavy().hollow())],
        Head::FilledCircle => vec![end.circle(-6., 6., ink.heavy().solid())],
        Head::Lollipop => vec![end.circle(-4., 4., ink.hollow())],
        Head::CircleCross => draw_crossed_circle(end, ink),
        Head::NotNavigable => vec![draw_cross(end, ink)],
        Head::CircleConnect => vec![
            end.circle(0., 6., ink.heavy().hollow()),
            end.arc(10., 45., ink.heavy().hollow()),
        ],
        Head::Socket => vec![end.arc(9., 70., ink.heavy().stroke())],
        Head::Square => {
            let corner = (end.tip.x - 5., end.tip.y - 5.);
            vec![rect(corner.0, corner.1, (10., 10.), ink.heavy().hollow())]
        }
        Head::Plus => vec![
            end.circle(-8., 8., ink.hollow()),
            end.bar(-8., 8., ink.stroke()),
            end.line([(-16., 0.), (0., 0.)], ink.stroke()),
        ],
        Head::HalfUp => draw_half(end, -4., ink),
        Head::HalfDown => draw_half(end, 4., ink),
        Head::Crowfoot => draw_toes(end, 8., ink),
        Head::CircleCrowfoot | Head::LineCrowfoot | Head::CircleLine | Head::DoubleLine => {
            draw_cardinality(head, end, ink)
        }
    }
}

const DIAMOND: [(f64, f64); 4] = [(0., 0.), (-6., -4.), (-12., 0.), (-6., 4.)];

fn draw_arrow(end: &End, tip: f64, ink: &Ink) -> Shape {
    let corners = [(0., 0.), (-9., -4.), (-5., 0.), (-9., 4.)];
    closed(&end.all(corners.map(|(x, y)| (tip + x, y))), ink.solid())
}

fn draw_half(end: &End, side: f64, ink: &Ink) -> Vec<Shape> {
    let lines = [(-9., side), (-8., 0.)];
    lines
        .map(|other| end.line([(0., 0.), other], ink.stroke()))
        .into()
}

fn draw_extends(head: Head, end: &End, ink: &Ink) -> Vec<Shape> {
    let triangle = closed(&end.all([(0., 0.), (-19., 7.), (-19., -7.)]), ink.hollow());
    if head == Head::Redefines {
        return vec![
            triangle,
            end.bar(-22.8, -7., Ink { width: 2., ..*ink }.stroke()),
        ];
    }
    let dot = |y: f64| {
        let (x, y) = end.at((-24.7, y));
        circle(Point::new(x, y), 2., ink.solid())
    };
    vec![triangle, dot(-5.), dot(5.)]
}

/// The three toes of a crow's foot; those of a wide one stay on the side of the element.
fn draw_toes(end: &End, half: f64, ink: &Ink) -> Vec<Shape> {
    let base = end.at((-8., 0.));
    let on_side = |(x, y): (f64, f64)| match end.side {
        Some(Side::Left | Side::Right) => (end.tip.x, y),
        Some(Side::Top | Side::Bottom) => (x, end.tip.y),
        None => (x, y),
    };
    let toes = [
        on_side(end.at((0., -half))),
        on_side(end.at((0., half))),
        end.at((0., 0.)),
    ];
    toes.map(|toe| open(&[base, toe], ink.stroke())).into()
}

fn draw_cardinality(head: Head, end: &End, ink: &Ink) -> Vec<Shape> {
    let bar = |x, half| end.bar(x, half, ink.stroke());
    let toes = || draw_toes(&End { side: None, ..*end }, 6., ink).into_iter();
    let shaft = |x| end.line([(x, 0.), (0., 0.)], ink.stroke());
    match head {
        Head::CircleCrowfoot => toes().chain([end.circle(-14., 4., ink.stroke())]).collect(),
        Head::LineCrowfoot => toes().chain([bar(-10., 4.)]).collect(),
        Head::CircleLine => {
            let radius = 3. + ink.width;
            let centre = -7. - radius;
            vec![
                shaft(centre),
                end.circle(centre, radius, ink.stroke()),
                bar(-4., radius),
            ]
        }
        _ => vec![bar(-4., 4.), bar(-7., 4.), shaft(-8.)],
    }
}

/// The cross in the circle does not turn with the link.
fn draw_crossed_circle(end: &End, ink: &Ink) -> Vec<Shape> {
    const RADIUS: f64 = 7.;
    let reach = RADIUS * std::f64::consts::FRAC_1_SQRT_2;
    let Point { x, y } = end.tip;
    vec![
        circle(end.tip, RADIUS, ink.heavy().hollow()),
        open(
            &[(x + reach, y + reach), (x - reach, y - reach)],
            ink.stroke(),
        ),
        open(
            &[(x + reach, y - reach), (x - reach, y + reach)],
            ink.stroke(),
        ),
    ]
}

fn draw_cross(end: &End, ink: &Ink) -> Shape {
    let [a, b, c, d] = end.all([(-5., -4.), (-13., 4.), (-5., 4.), (-13., -4.)]);
    path(
        vec![go(a.0, a.1), to(b.0, b.1), go(c.0, c.1), to(d.0, d.1)],
        ink.stroke(),
    )
}

/// A ball, sockets or both around the middle of a link.
pub(super) fn draw_middle(
    middle: Middle,
    (point, direction): (Point, Point),
    ink: &Ink,
) -> Vec<Shape> {
    const REACH: f64 = 10.;
    let back = End::towards(point, direction);
    let front = End::towards(point, Point::new(-direction.x, -direction.y));
    let ink = &ink.heavy();
    let ball = back.circle(0., 6., ink.hollow());
    let arc = |end: End| end.arc(REACH, 45., ink.stroke());
    match middle {
        Middle::Circle => vec![ball],
        Middle::SocketBefore => vec![arc(back), ball],
        Middle::SocketAfter => vec![arc(front), ball],
        Middle::Socket => vec![
            circle(point, REACH, Style::inked(ink.paper)),
            arc(front),
            arc(back),
            ball,
        ],
    }
}
