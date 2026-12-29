//! How large PlantUML takes a drawing to be when it puts it into another one.
//! Follows PlantUML MIT klimt.drawing.LimitFinder. Copyright 2009-2024 Arnaud Roques.
use crate::scene::{Path, Point, Rect, Segment, Shape, TextRun};

/// Kept free beside polygons.
const POLYGON_MARGIN: f64 = 10.;

pub(super) fn measure_extent<'s>(shapes: impl IntoIterator<Item = &'s Shape>) -> Option<Rect> {
    shapes
        .into_iter()
        .filter_map(measure_shape)
        .reduce(Rect::union)
}

fn measure_shape(shape: &Shape) -> Option<Rect> {
    match shape {
        Shape::Rect(rect) => Some(rect.bounds.translated(Point::new(-1., -1.))),
        Shape::Ellipse { bounds, .. } => Some(shrink(*bounds)),
        Shape::Image(image) => Some(shrink(image.bounds)),
        Shape::Text(run) => Some(measure_text(run)),
        Shape::Path(path) => measure_path(path),
    }
}

fn shrink(bounds: Rect) -> Rect {
    Rect {
        width: bounds.width - 1.,
        height: bounds.height - 1.,
        ..bounds
    }
}

/// PlantUML takes the baseline to be 1.5 above the lower edge.
fn measure_text(run: &TextRun) -> Rect {
    let height = run.metrics.ascent + run.metrics.descent;
    let corner = Point::new(run.origin.x, run.origin.y + 1.5 - height);
    Rect::new(corner, run.metrics.advance, height)
}

/// Control points count, too.
fn measure_path(path: &Path) -> Option<Rect> {
    let points = path.segments.iter().flat_map(|segment| match *segment {
        Segment::MoveTo(to) | Segment::LineTo(to) => vec![to],
        Segment::CubicTo {
            control1,
            control2,
            to,
        } => vec![control1, control2, to],
        Segment::Close => Vec::new(),
    });
    let bounds = points
        .map(|point| Rect::new(point, 0., 0.))
        .reduce(Rect::union)?;
    if is_polygon(path) {
        return Some(Rect {
            x: bounds.x - POLYGON_MARGIN,
            width: bounds.width + 2. * POLYGON_MARGIN,
            ..bounds
        });
    }
    Some(bounds)
}

/// Whether PlantUML draws it as a polygon: straight sides, and the last one is left to be closed.
fn is_polygon(path: &Path) -> bool {
    let is_straight = path
        .segments
        .iter()
        .all(|segment| !matches!(segment, Segment::CubicTo { .. }));
    let is_open = path.segments.first().and_then(Segment::end)
        != path.segments.iter().rev().find_map(Segment::end);
    is_straight && is_open && path.segments.last() == Some(&Segment::Close)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        graphs::block::{closed, line, rect},
        scene::Style,
    };

    #[test]
    fn should_measure_boxes_and_lines_as_plantuml_does() {
        // given
        let shapes = [
            rect(0., 0., (50., 40.), Style::default()),
            line((0., 20.), (50., 20.), Style::default()),
        ];
        // when
        let extent = measure_extent(&shapes);
        // then
        assert_eq!(extent, Some(Rect::new(Point::new(-1., -1.), 51., 40.)));
    }

    #[test]
    fn should_keep_space_beside_polygons() {
        // given
        let triangle = closed(&[(0., 0.), (10., 0.), (5., 8.)], Style::default());
        // when
        let extent = measure_extent([&triangle]);
        // then
        assert_eq!(extent, Some(Rect::new(Point::new(-10., 0.), 30., 8.)));
    }
}
