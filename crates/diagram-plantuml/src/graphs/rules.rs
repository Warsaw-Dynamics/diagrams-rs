//! Lines through an element from one side to the other, whose ends are known only once the element has its outline.
//! Follows PlantUML MIT klimt.shape.UHorizontalLine and klimt.drawing.UGraphicStencil.
//! Copyright 2009-2024 Arnaud Roques.
use super::{
    block::{Block, curve, go, line, path, rect},
    look::{paint, trace},
    members::Divider,
};
use crate::{
    scene::{Point, Segment, Shape},
    style::sheet::Style,
};

/// Between the ends of a line and the outline.
const GAP: f64 = 1.;
/// Of a box seen at an angle.
const DEPTH: f64 = 10.;

/// What the lines end at.
#[derive(Clone, Copy, Debug)]
pub(super) enum Outline {
    /// Left and right sides that depend on the height.
    Sides(f64, f64),
    /// The front of a box of this width, and its right side seen at an angle.
    Box(f64),
    /// A cylinder of this width.
    Cylinder(f64),
    /// An ellipse of this width and height.
    Ellipse(f64, f64),
}

/// A line with an optional title on it.
#[derive(Clone, Debug)]
pub(super) struct Rule {
    pub y: f64,
    pub divider: Divider,
    pub title: Block,
    pub style: Style,
}

impl Rule {
    /// The line and its title, as far as the outline reaches.
    pub fn draw(self, outline: Outline) -> Vec<Shape> {
        match outline {
            Outline::Sides(left, right) => self.draw_between(|_| (left, right)),
            Outline::Ellipse(width, height) => {
                self.draw_between(|y| cross_ellipse((width, height), y))
            }
            Outline::Box(width) => {
                let front = width - DEPTH;
                let shapes = self.draw_strokes(|y, style| {
                    vec![
                        line((0., y), (front, y), trace(style)),
                        line((front, y), (width, y - DEPTH), trace(style)),
                    ]
                });
                self.with_boxed_title(shapes, front)
            }
            Outline::Cylinder(width) => {
                let shapes = self
                    .draw_strokes(|y, style| vec![path(round_cylinder(width, y), trace(style))]);
                self.with_boxed_title(shapes, width)
            }
        }
    }

    /// The title in the middle of the line, on a box that hides the line.
    fn with_boxed_title(self, mut shapes: Vec<Shape>, width: f64) -> Vec<Shape> {
        if self.title.is_empty() {
            return shapes;
        }
        let size = (self.title.width, self.title.height);
        let (left, top) = ((width - size.0) / 2., self.y - size.1 / 2. - 0.5);
        shapes.push(rect(
            left,
            top,
            size,
            paint(&Style {
                line_thickness: 1.,
                ..self.style
            }),
        ));
        shapes.extend(self.title.at(left, top));
        shapes
    }

    fn draw_between(self, sides: impl Fn(f64) -> (f64, f64)) -> Vec<Shape> {
        let find_ends = |y: f64| {
            let (left, right) = sides(y);
            (left + GAP, right - GAP)
        };
        let (left, right) = find_ends(self.y);
        let middle = (left + right) / 2.;
        let half = self.title.width.min(right - left).max(0.) / 2.;
        let mut shapes = self.draw_strokes(|y, style| {
            let (left, right) = find_ends(y);
            let spans = match self.title.is_empty() {
                true => vec![(left, right)],
                false => vec![(left, middle - half), (middle + half, right)],
            };
            spans
                .into_iter()
                .map(|(from, to)| line((from, y), (to, y), trace(style)))
                .collect()
        });
        let top = self.y - self.title.height / 2. - 0.5;
        shapes.extend(self.title.at(middle - half, top));
        shapes
    }

    /// Every stroke of the line, drawn by `across`.
    fn draw_strokes(&self, across: impl Fn(f64, &Style) -> Vec<Shape>) -> Vec<Shape> {
        let full = Style {
            line_thickness: 1.,
            ..self.style.clone()
        };
        match self.divider {
            Divider::Absent => Vec::new(),
            Divider::Edge | Divider::Thin => across(self.y, &self.style),
            Divider::Solid => across(self.y, &full),
            Divider::Double => [across(self.y, &full), across(self.y + 2., &full)].concat(),
            Divider::Dotted => across(
                self.y,
                &Style {
                    line_style: [1., 2.].into(),
                    ..full
                },
            ),
        }
    }

    /// The line moved down or up; its ends move with the outline.
    pub fn translated(self, offset: Point) -> Self {
        Self {
            y: self.y + offset.y,
            ..self
        }
    }
}

/// The sides of an ellipse at this height.
fn cross_ellipse((width, height): (f64, f64), y: f64) -> (f64, f64) {
    let rise = (2. * y / height - 1.).clamp(-1., 1.);
    let half = width / 2. * (1. - rise * rise).sqrt();
    (width / 2. - half, width / 2. + half)
}

/// The front half of a horizontal cut through a cylinder.
fn round_cylinder(width: f64, y: f64) -> Vec<Segment> {
    const SAG: f64 = 5.;
    let (middle, top, low) = (width / 2., y - SAG, y + SAG);
    vec![
        go(0., top),
        curve((0., low), (middle, low), (middle, low)),
        curve((middle, low), (width, low), (width, top)),
    ]
}
