//! The sign of a subclass on a line.
//! Follows PlantUML MIT svek.extremity. Copyright 2009-2024 Arnaud Roques.
use crate::{
    scene::{self, Color, Path, Segment, Stroke, Style},
    sketch::{Point, Shape},
};

const RADIUS: f64 = 6.;
const LENGTH: f64 = 10.;
/// How far the controls of a quarter circle are along its tangents.
const ROUND: f64 = 0.5523;

/// The sign of a subset around `middle`, open in the direction `open`.
pub(super) fn draw_subset(middle: Point, open: Point, color: Color) -> Shape {
    // Along the open side, then across it, in units of the radius.
    let at = |along: f64, across: f64| {
        Point::new(
            middle.x + RADIUS * (along * open.x - across * open.y),
            middle.y + RADIUS * (along * open.y + across * open.x),
        )
    };
    let arm = LENGTH / RADIUS;
    let quarter = |control1, control2, to| Segment::CubicTo {
        control1,
        control2,
        to,
    };
    Shape::Drawn(scene::Shape::Path(Path {
        segments: vec![
            Segment::MoveTo(at(arm, 1.)),
            Segment::LineTo(at(0., 1.)),
            // The arc is a curve of its own for PlantUML.
            Segment::MoveTo(at(0., 1.)),
            quarter(at(-ROUND, 1.), at(-1., ROUND), at(-1., 0.)),
            quarter(at(-1., -ROUND), at(-ROUND, -1.), at(0., -1.)),
            Segment::MoveTo(at(0., -1.)),
            Segment::LineTo(at(arm, -1.)),
        ],
        style: Style::stroked(Stroke::solid(color, 1.5)),
    }))
}
