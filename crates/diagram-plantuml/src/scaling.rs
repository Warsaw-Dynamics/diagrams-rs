//! The `scale` command. Forms follow PlantUML MIT CommandScale and its siblings.
//! Copyright 2009-2024 Arnaud Roques.
use crate::scene::{
    Font, Image, Path, Point, Rect, RectShape, Scene, Segment, Shape, Stroke, Style, TextMetrics,
    TextRun,
};

/// How large the finished diagram should be.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) enum Scale {
    #[default]
    Natural,
    Factor(f64),
    /// Width and height to fill, whichever is reached first.
    Fit(Option<f64>, Option<f64>),
    /// Like `Fit`, but never enlarges.
    AtMost(Option<f64>, Option<f64>),
}

/// PlantUML enlarges at most four times; the least keeps the picture visible.
const FACTORS: std::ops::RangeInclusive<f64> = 0.02..=4.;

impl Scale {
    /// Reads `1.5`, `2/3`, `800 width`, `600 height`, `800x600` or `800*600`, all but the
    /// first two also after `max`.
    pub fn parse(text: &str) -> Option<Self> {
        let lower = text.trim().to_ascii_lowercase();
        if let Some(limit) = lower.strip_prefix("max") {
            return match Self::parse(limit)? {
                Self::Fit(width, height) => Some(Self::AtMost(width, height)),
                _ => None,
            };
        }
        if let Some(width) = lower.strip_suffix("width") {
            return Some(Self::Fit(Some(read_number(width)?), None));
        }
        if let Some(height) = lower.strip_suffix("height") {
            return Some(Self::Fit(None, Some(read_number(height)?)));
        }
        if let Some((width, height)) = lower.split_once(['x', '*']) {
            return Some(Self::Fit(
                Some(read_number(width)?),
                Some(read_number(height)?),
            ));
        }
        match lower.split_once('/') {
            Some((left, right)) => Some(Self::Factor(read_number(left)? / read_number(right)?)),
            None => read_number(&lower).map(Self::Factor),
        }
    }

    /// How many times larger than `width` and `height` the picture becomes.
    pub fn factor(self, (width_now, height_now): (f64, f64)) -> f64 {
        let fit = |width: Option<f64>, height: Option<f64>| {
            let across = width.map_or(f64::INFINITY, |width| width / width_now.max(1.));
            let down = height.map_or(f64::INFINITY, |height| height / height_now.max(1.));
            across.min(down)
        };
        let factor = match self {
            Self::Natural => 1.,
            Self::Factor(factor) => factor,
            Self::Fit(width, height) => fit(width, height),
            Self::AtMost(width, height) => fit(width, height).min(1.),
        };
        factor.clamp(*FACTORS.start(), *FACTORS.end())
    }
}

fn read_number(text: &str) -> Option<f64> {
    let number = text.trim().parse::<f64>().ok()?;
    (number.is_finite() && number > 0.).then_some(number)
}

pub(super) fn apply(factor: f64, scene: Scene) -> Scene {
    if factor == 1. {
        return scene;
    }
    Scene {
        bounds: scale_rect(scene.bounds, factor),
        elements: scene
            .elements
            .into_iter()
            .map(|mut element| {
                let shapes = std::mem::take(&mut element.shapes);
                element.shapes = shapes
                    .into_iter()
                    .map(|shape| scale_shape(shape, factor))
                    .collect();
                element
            })
            .collect(),
        ..scene
    }
}

fn scale_point(point: Point, factor: f64) -> Point {
    Point::new(point.x * factor, point.y * factor)
}

fn scale_rect(rect: Rect, factor: f64) -> Rect {
    Rect {
        x: rect.x * factor,
        y: rect.y * factor,
        width: rect.width * factor,
        height: rect.height * factor,
    }
}

fn scale_style(style: Style, factor: f64) -> Style {
    Style {
        stroke: style.stroke.map(|stroke| Stroke {
            width: stroke.width * factor,
            dash: stroke.dash.iter().map(|length| length * factor).collect(),
            ..stroke
        }),
        ..style
    }
}

fn scale_shape(shape: Shape, factor: f64) -> Shape {
    match shape {
        Shape::Rect(rect) => Shape::Rect(RectShape {
            bounds: scale_rect(rect.bounds, factor),
            radius: rect.radius * factor,
            style: scale_style(rect.style, factor),
        }),
        Shape::Ellipse { bounds, style } => Shape::Ellipse {
            bounds: scale_rect(bounds, factor),
            style: scale_style(style, factor),
        },
        Shape::Path(path) => Shape::Path(Path {
            segments: path
                .segments
                .into_iter()
                .map(|segment| scale_segment(segment, factor))
                .collect(),
            style: scale_style(path.style, factor),
        }),
        Shape::Text(run) => Shape::Text(TextRun {
            origin: scale_point(run.origin, factor),
            font: Font {
                size: run.font.size * factor,
                ..run.font
            },
            metrics: TextMetrics {
                advance: run.metrics.advance * factor,
                ascent: run.metrics.ascent * factor,
                descent: run.metrics.descent * factor,
            },
            ..run
        }),
        Shape::Image(image) => Shape::Image(Image {
            bounds: scale_rect(image.bounds, factor),
            ..image
        }),
    }
}

fn scale_segment(segment: Segment, factor: f64) -> Segment {
    match segment {
        Segment::MoveTo(to) => Segment::MoveTo(scale_point(to, factor)),
        Segment::LineTo(to) => Segment::LineTo(scale_point(to, factor)),
        Segment::CubicTo {
            control1,
            control2,
            to,
        } => Segment::CubicTo {
            control1: scale_point(control1, factor),
            control2: scale_point(control2, factor),
            to: scale_point(to, factor),
        },
        Segment::Close => Segment::Close,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_read_every_form_and_find_the_factor() {
        let size = (200., 100.);
        for (text, expected) in [
            ("1.5", Some(1.5)),
            ("2/4", Some(0.5)),
            ("400 width", Some(2.)),
            ("50 height", Some(0.5)),
            ("400x100", Some(1.)),
            ("max 400*400", Some(1.)),
            ("max 100 width", Some(0.5)),
            ("0", None),
            ("huge", None),
            ("max 3", None),
        ] {
            // given
            let text = text.to_owned();
            // when
            let factor = Scale::parse(&text).map(|scale| scale.factor(size));
            // then
            assert_eq!(factor, expected, "{text}");
        }
    }
}
