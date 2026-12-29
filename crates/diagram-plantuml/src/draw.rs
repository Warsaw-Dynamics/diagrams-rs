//! Shapes with explicit colours, for layouts that follow the style sheet themselves.
use super::style::{Style, is_transparent};
use crate::scene::{self as display, Brush, Color, Stroke};

/// The fill and outline of a shape.
pub(super) type Paint = display::Style;

pub(super) fn paint(style: &Style) -> Paint {
    Paint {
        fill: visible(style.background.clone()),
        stroke: stroke(style),
    }
}

pub(super) fn stroke(style: &Style) -> Option<Stroke> {
    let line =
        Stroke::solid(style.line_color, style.line_thickness).with_dash(style.line_style.to_vec());
    let shown = style.line_thickness > 0. && !is_transparent(style.line_color);
    shown.then_some(line)
}

pub(super) fn visible(brush: Brush) -> Option<Brush> {
    match brush {
        Brush::Solid(color) if is_transparent(color) => None,
        brush => Some(brush),
    }
}

pub(super) fn filled(paint: Paint, fill: Option<Brush>) -> Paint {
    match fill {
        Some(fill) => Paint {
            fill: visible(fill),
            ..paint
        },
        None => paint,
    }
}

pub(super) fn solid(color: Color) -> Paint {
    Paint::filled(color)
}
