//! The last look at a scene before a host paints it.

use super::{Brush, Element, Path, Point, Rect, Scene, Segment, Shape, Style, TextRun};
use crate::RenderError;

/// Painters work with `f32`, which cannot tell pixels apart beyond this.
const FARTHEST: f64 = 10_000_000.;
const LARGEST_FONT: f64 = 10_000.;

impl Scene {
    /// Refuses a scene with a number that a painter cannot use: none at all, a negative size or one out of all bounds.
    /// Hidden because only the language crates, which make scenes from sources, have to ask.
    #[doc(hidden)]
    pub fn checked(self) -> Result<Self, RenderError> {
        if !is_sound_rect(self.bounds) {
            let message = format!("the diagram has impossible bounds: {:?}", self.bounds);
            return Err(RenderError::Backend(message));
        }
        match self.elements.iter().find(|element| !is_sound(element)) {
            Some(element) => Err(RenderError::Backend(format!(
                "the {} {:?} has an impossible size or place",
                element.kind,
                element.name.chars().take(100).collect::<String>()
            ))),
            None => Ok(self),
        }
    }
}

fn is_sound(element: &Element) -> bool {
    element.shapes.iter().all(|shape| match shape {
        Shape::Rect(rect) => {
            is_sound_rect(rect.bounds) && is_length(rect.radius) && is_sound_style(&rect.style)
        }
        Shape::Ellipse { bounds, style } => is_sound_rect(*bounds) && is_sound_style(style),
        Shape::Path(path) => is_sound_path(path) && is_sound_style(&path.style),
        Shape::Text(run) => is_sound_text(run),
        Shape::Image(image) => is_sound_rect(image.bounds),
    })
}

fn is_sound_rect(rect: Rect) -> bool {
    is_sound_point(Point::new(rect.x, rect.y)) && is_length(rect.width) && is_length(rect.height)
}

fn is_sound_path(path: &Path) -> bool {
    path.segments.iter().all(|segment| match *segment {
        Segment::MoveTo(to) | Segment::LineTo(to) => is_sound_point(to),
        Segment::CubicTo {
            control1,
            control2,
            to,
        } => [control1, control2, to].into_iter().all(is_sound_point),
        Segment::Close => true,
    })
}

fn is_sound_text(run: &TextRun) -> bool {
    let metrics = run.metrics;
    let lengths = [metrics.advance, metrics.ascent, metrics.descent];
    is_sound_point(run.origin)
        && (0. ..=LARGEST_FONT).contains(&run.font.size)
        && lengths.into_iter().all(is_length)
}

fn is_sound_style(style: &Style) -> bool {
    let is_even = |brush: &Brush| match brush {
        Brush::Solid(_) => true,
        Brush::Linear(gradient) => {
            is_sound_point(gradient.start)
                && is_sound_point(gradient.end)
                && gradient.stops.iter().all(|stop| is_length(stop.offset))
        }
    };
    style.fill.iter().all(is_even)
        && style.stroke.iter().all(|stroke| {
            is_even(&stroke.brush)
                && is_length(stroke.width)
                && stroke.dash.iter().copied().all(is_length)
        })
}

fn is_sound_point(point: Point) -> bool {
    let is_near = |place: f64| (-FARTHEST..=FARTHEST).contains(&place);
    is_near(point.x) && is_near(point.y)
}

fn is_length(length: f64) -> bool {
    (0. ..=FARTHEST).contains(&length)
}

#[cfg(test)]
mod tests {
    use super::super::{Color, RectShape, Stroke};
    use super::*;

    fn scene(bounds: Rect, stroke: Stroke) -> Scene {
        let rect = RectShape {
            bounds,
            radius: 0.,
            style: Style::stroked(stroke),
        };
        Scene {
            bounds: Rect::new(Point::default(), 10., 10.),
            background: None,
            elements: vec![Element {
                kind: "node".into(),
                name: "a".into(),
                shapes: vec![Shape::Rect(rect)],
                ..Element::default()
            }],
        }
    }

    #[test]
    fn should_refuse_numbers_that_cannot_be_painted() {
        // given
        let line = |width| Stroke::solid(Color::BLACK, width);
        let rect = |x, width| Rect::new(Point::new(x, 0.), width, 1.);
        let scenes = [
            scene(rect(f64::NAN, 1.), line(1.)),
            scene(rect(0., f64::INFINITY), line(1.)),
            scene(rect(0., -1.), line(1.)),
            scene(rect(1e300, 1.), line(1.)),
            scene(rect(0., 1.), line(f64::NAN)),
            scene(rect(0., 1.), line(1.).with_dash([f64::NAN])),
        ];
        // when
        let errors = scenes.map(|scene| scene.checked().unwrap_err().to_string());
        // then
        assert!(
            errors.iter().all(|error| error.contains("node \"a\"")),
            "{errors:?}"
        );
        assert!(scene(rect(-5., 1.), line(1.)).checked().is_ok());
    }
}
