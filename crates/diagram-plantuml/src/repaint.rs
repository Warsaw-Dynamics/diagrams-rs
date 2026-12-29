//! Applies the document's style rules to a finished board, business process or flow diagram.
//!
//! Layouts paint with the engine's default colours; those are the ones replaced here. A colour the
//! author gave to a single element differs from the defaults and stays.
//! Based on PlantUML MIT FromSkinparamToStyle and others. Copyright 2009-2024 Arnaud Roques.
use super::{
    sketch::Paint,
    style::{self, Query, Sheet, sheet::Overrides},
};
use crate::scene::{Brush, Color, Element, RectShape, Scene, Shape, Stroke, Style, TextRun};
use std::sync::Arc;

/// What the painting starts from.
pub(super) struct Palette {
    pub sheet: Arc<Sheet>,
    /// The colour of text without a colour of its own.
    pub text: Color,
    /// The canvas, where the document chose one.
    pub background: Option<Brush>,
}

/// These layouts have no style names of their own, so only the rules for `root` apply.
pub(super) fn apply(palette: &Palette, scene: Scene) -> Scene {
    if palette.sheet.is_empty() {
        return scene;
    }
    let look = palette.sheet.overrides(&Query::new(&[]));
    let elements = scene
        .elements
        .into_iter()
        .map(|element| repaint(element, &look, palette));
    Scene {
        elements: elements.collect(),
        ..scene
    }
}

fn repaint(element: Element, look: &Overrides, palette: &Palette) -> Element {
    // Chrome has its own fonts and boxes.
    if element.id.starts_with("document-") {
        return element;
    }
    let shapes = element
        .shapes
        .into_iter()
        .map(|shape| repaint_shape(shape, look, palette));
    Element {
        shapes: shapes.collect(),
        ..element
    }
}

fn repaint_text(run: TextRun, color: Option<Color>, palette: &Palette) -> TextRun {
    let color = color.filter(|_| run.color == palette.text);
    TextRun {
        color: color.unwrap_or(run.color),
        ..run
    }
}

fn repaint_shape(shape: Shape, look: &Overrides, palette: &Palette) -> Shape {
    match shape {
        Shape::Rect(rect) => {
            // The plate behind a label keeps its corners.
            let is_plate = rect.style.fill == Paint::Paper.brush();
            let round = look.round_corner.filter(|_| !is_plate);
            let radius = round.map_or(rect.radius, |size| size / 2.);
            let largest = rect.bounds.width.min(rect.bounds.height) / 2.;
            Shape::Rect(RectShape {
                radius: radius.min(largest),
                style: repaint_style(rect.style, look, palette),
                ..rect
            })
        }
        Shape::Ellipse { bounds, style } => Shape::Ellipse {
            bounds,
            style: repaint_style(style, look, palette),
        },
        Shape::Path(mut path) => {
            path.style = repaint_style(path.style, look, palette);
            Shape::Path(path)
        }
        Shape::Text(run) => Shape::Text(repaint_text(run, look.font_color, palette)),
        image @ Shape::Image(_) => image,
    }
}

fn repaint_style(style: Style, look: &Overrides, palette: &Palette) -> Style {
    let is = |brush: &Brush, paint: Paint| paint.brush().as_ref() == Some(brush);
    let fill = style.fill.and_then(|fill| {
        let chosen = if is(&fill, Paint::Node) || is(&fill, Paint::Container) {
            look.background.clone()
        } else if is(&fill, Paint::Ink) {
            look.head_color.or(look.line_color).map(Brush::from)
        } else if is(&fill, Paint::Paper) {
            palette.background.clone()
        } else {
            None
        };
        Some(chosen.unwrap_or(fill)).filter(is_visible)
    });
    let stroke = style.stroke.and_then(|stroke| {
        let is_default = is(&stroke.brush, Paint::Ink);
        repaint_stroke(stroke, look, is_default)
    });
    Style { fill, stroke }
}

fn repaint_stroke(stroke: Stroke, look: &Overrides, is_default: bool) -> Option<Stroke> {
    let brush = match look.line_color {
        Some(color) if is_default => color.into(),
        _ => stroke.brush,
    };
    let dash = match &look.line_style {
        Some(lengths) if stroke.dash.is_empty() => lengths.to_vec(),
        _ => stroke.dash,
    };
    let width = look.line_thickness.unwrap_or(stroke.width);
    let stroke = Stroke { brush, width, dash };
    (is_visible(&stroke.brush) && stroke.width > 0.).then_some(stroke)
}

fn is_visible(brush: &Brush) -> bool {
    match brush {
        Brush::Solid(color) => !style::is_transparent(*color),
        Brush::Linear(_) => true,
    }
}
