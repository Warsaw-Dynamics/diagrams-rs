//! The outlines of actions and groups.
//! Translated from PlantUML MIT activitydiagram3/ftile/BoxStyle, decoration/symbol/USymbolFrame, USymbolFolder, USymbolCard, USymbolRectangle. Copyright 2009-2024 Arnaud Roques.
use super::{
    canvas::{Grip, Mark, Picture},
    model::{Outline, Symbol},
};
use crate::{
    klimt::Paint,
    scene::{Point, Rect, Segment},
    style::Alignment,
    text::Label,
};

const TIP: f64 = 10.;

/// What sticks out on the right.
pub(super) fn find_shield(shape: Outline) -> f64 {
    match shape {
        Outline::Input
        | Outline::Output
        | Outline::ObjectSignal
        | Outline::Trigger
        | Outline::SendSignal
        | Outline::AcceptEvent
        | Outline::TimeEvent => TIP,
        _ => 0.,
    }
}

/// The surface of an action with this size, its tip left out.
pub(super) fn draw_outline(
    shape: Outline,
    (width, height): (f64, f64),
    (paint, corner): (Paint, f64),
) -> Vec<Mark> {
    let bounds = Rect {
        x: 0.,
        y: 0.,
        width,
        height,
    };
    if let Some(corners) = list_corners(shape, (width, height)) {
        return vec![draw_polygon(&corners, paint)];
    }
    match shape {
        Outline::Procedure => {
            let stroke = paint.stroke.clone();
            let line =
                |x: f64| Mark::line(Point::new(x, 0.), Point::new(x, height), stroke.clone());
            vec![Mark::rect(bounds, 0., paint), line(5.), line(width - 5.)]
        }
        Outline::Continuous => vec![draw_brackets((width, height), paint)],
        Outline::Task | Outline::Object => vec![Mark::rect(bounds, 0., paint)],
        _ => vec![Mark::rect(bounds, corner, paint)],
    }
}

fn list_corners(shape: Outline, (width, height): (f64, f64)) -> Option<Vec<(f64, f64)>> {
    let middle = height / 2.;
    Some(match shape {
        Outline::Input | Outline::Trigger => {
            vec![
                (0., 0.),
                (width + TIP, 0.),
                (width, middle),
                (width + TIP, height),
                (0., height),
            ]
        }
        Outline::Output | Outline::SendSignal => {
            vec![
                (0., 0.),
                (width, 0.),
                (width + TIP, middle),
                (width, height),
                (0., height),
            ]
        }
        Outline::Load => vec![(0., 0.), (width - TIP, 0.), (width, height), (TIP, height)],
        Outline::Save => vec![(TIP, 0.), (width, 0.), (width - TIP, height), (0., height)],
        Outline::ObjectSignal => {
            vec![
                (-TIP, 0.),
                (width, 0.),
                (width + TIP, middle),
                (width, height),
                (-TIP, height),
                (0., middle),
            ]
        }
        Outline::AcceptEvent => vec![
            (-TIP, 0.),
            (width, 0.),
            (width, height),
            (-TIP, height),
            (0., middle),
        ],
        Outline::TimeEvent => {
            let (center, third) = (width / 2., height / 3.);
            vec![
                (center - third, third),
                (center + third, third),
                (center - third, height),
                (center + third, height),
            ]
        }
        _ => return None,
    })
}

pub(super) fn draw_polygon(corners: &[(f64, f64)], paint: Paint) -> Mark {
    let points: Vec<Point> = corners.iter().map(|(x, y)| Point::new(*x, *y)).collect();
    Mark::polygon(Point::default(), &points, paint)
}

fn draw_brackets((width, height): (f64, f64), paint: Paint) -> Mark {
    let side = |(from, tip): (f64, f64)| {
        [
            Segment::MoveTo(Point::new(from, 0.)),
            Segment::LineTo(Point::new(tip, height / 2.)),
            Segment::LineTo(Point::new(from, height)),
        ]
    };
    let segments = [(5., 0.), (width - 5., width)].map(side).concat();
    Mark::path(Point::default(), segments, paint)
}

/// The surface of a group and its title.
pub(super) struct Header<'h> {
    pub symbol: Symbol,
    pub title: &'h Label,
    pub side: Alignment,
    pub paint: Paint,
    /// A diameter.
    pub corner: f64,
}

impl Header<'_> {
    pub fn draw(&self, picture: &mut Picture, (width, height): (f64, f64)) {
        let bounds = Rect {
            x: 0.,
            y: 0.,
            width,
            height,
        };
        let (title_width, title_height) = (self.title.width, self.title.height);
        let line = |from: Point, to: Point| Mark::line(from, to, self.paint.stroke.clone());
        match self.symbol {
            Symbol::Partition | Symbol::Group => {
                picture.push(
                    Mark::rect(bounds, self.corner, self.paint.clone()).gripped(Grip::Backdrop),
                );
                picture.push(self.draw_flap(width));
                self.write_on_flap(picture, width);
            }
            Symbol::Package => {
                self.draw_folder(picture, (width, height));
                picture.write(Point::new(4., 2.), self.title);
            }
            Symbol::Card => {
                picture.push(Mark::rect(bounds, self.corner, self.paint.clone()));
                let y = title_height + 4.;
                picture.push(line(Point::new(0., y), Point::new(width, y)));
                picture.write(Point::new((width - title_width) / 2., 2.), self.title);
            }
            Symbol::Rectangle => {
                picture.push(Mark::rect(bounds, self.corner, self.paint.clone()));
                let x = match self.side {
                    Alignment::Left => 3.,
                    Alignment::Center => (width - title_width) / 2.,
                    Alignment::Right => width - title_width - 3.,
                };
                picture.write(Point::new(x, 2.), self.title);
            }
        }
    }

    /// The line below and beside the title of a frame.
    fn draw_flap(&self, width: f64) -> Mark {
        let (right, bottom, cut) = match self.title.width == 0. {
            true => (width / 3., 12., 7.),
            false => (self.title.width + 10., self.title.height + 3., 10.),
        };
        let segments = vec![
            Segment::MoveTo(Point::new(right, 0.)),
            Segment::LineTo(Point::new(right, bottom - cut)),
            Segment::LineTo(Point::new(right - cut, bottom)),
            Segment::LineTo(Point::new(0., bottom)),
        ];
        let paint = Paint {
            fill: None,
            ..self.paint.clone()
        };
        Mark::path(Point::default(), segments, paint).gripped(Grip::Head)
    }

    /// Where there is room beside the title, it takes none from what is around it.
    fn write_on_flap(&self, picture: &mut Picture, width: f64) {
        let at = Point::new(3., 1.);
        if width - self.title.width < 25. {
            return picture.write(at, self.title);
        }
        for mark in Mark::list_text(at, self.title) {
            picture.push(Mark {
                anchor: at,
                grip: Grip::Ghost,
                ..mark
            });
        }
    }

    fn draw_folder(&self, picture: &mut Picture, (width, height): (f64, f64)) {
        const SLOPE: f64 = 7.;
        let (tab, top) = match self.title.width == 0. {
            true => ((width / 4.).max(30.), 10.),
            false => (self.title.width + 6., self.title.height + 6.),
        };
        let corner = self.corner / 2.;
        let corners = [
            (0., 0.),
            (tab, 0.),
            (tab + SLOPE, top),
            (width, top),
            (width, height),
            (0., height),
            (0., 0.),
        ];
        picture.push(match corner == 0. {
            true => draw_polygon(&corners, self.paint.clone()),
            false => Mark::path(
                Point::default(),
                round(&corners, corner),
                self.paint.clone(),
            ),
        });
        let ends = [0., tab + SLOPE].map(|x| Point::new(x, top));
        picture.push(Mark::line(ends[0], ends[1], self.paint.stroke.clone()));
    }
}

/// The seven corners of a folder, of which all but the foot of the tab are round.
fn round(corners: &[(f64, f64); 7], radius: f64) -> Vec<Segment> {
    const FOOT: usize = 2;
    let point = |index: usize| Point::new(corners[index % 6].0, corners[index % 6].1);
    let toward = |from: Point, to: Point| {
        let length = (to.x - from.x).hypot(to.y - from.y).max(f64::MIN_POSITIVE);
        Point::new(
            from.x + (to.x - from.x) / length * radius,
            from.y + (to.y - from.y) / length * radius,
        )
    };
    let mut segments = vec![Segment::MoveTo(toward(point(0), point(1)))];
    for index in 1..=6 {
        let corner = point(index);
        if index == FOOT {
            segments.push(Segment::LineTo(corner));
            continue;
        }
        // The tab ends straight below its corner.
        let next = if index == 1 {
            Point::new(corner.x, corner.y + 1.)
        } else {
            point(index + 1)
        };
        segments.push(Segment::LineTo(toward(corner, point(index - 1))));
        segments.push(turn(
            toward(corner, point(index - 1)),
            corner,
            toward(corner, next),
        ));
    }
    segments.push(Segment::Close);
    segments
}

/// A quarter of a circle.
fn turn(from: Point, corner: Point, to: Point) -> Segment {
    const ROUNDNESS: f64 = 0.552_284_75;
    let near = |end: Point| {
        Point::new(
            end.x + (corner.x - end.x) * ROUNDNESS,
            end.y + (corner.y - end.y) * ROUNDNESS,
        )
    };
    Segment::CubicTo {
        control1: near(from),
        control2: near(to),
        to,
    }
}
