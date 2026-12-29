use super::{
    budget::{Budget, bound, invalid},
    klimt::Limits,
    style::setting::Edges,
    text::Label,
};
use crate::{
    RenderError,
    scene::{self as display, Brush},
};

pub(super) use crate::scene::{Point, Rect};

#[derive(Clone, Copy, Debug)]
pub(super) enum Paint {
    Paper,
    Node,
    Container,
    Ink,
}
impl Paint {
    pub fn brush(self) -> Option<Brush> {
        let rgb = match self {
            Self::Paper => 0xffffff,
            Self::Node => 0xeef2ff,
            Self::Container => 0xf8fafc,
            Self::Ink => INK,
        };
        Some(display::Color::from_rgb(rgb).into())
    }
}

/// The default colour of outlines and markers.
pub(super) const INK: u32 = 0x334155;

#[derive(Clone, Debug)]
pub(super) enum Shape {
    Rect(Rect, f64, Paint),
    Ellipse(Rect, Paint),
    Line(Vec<Point>, Dash),
    Polygon(Vec<Point>, Paint),
    Text(Point, Label),
    /// A shape with its own curves, colours, gradients or image, passed on as it is.
    Drawn(display::Shape),
}

#[derive(Clone, Copy, Debug)]
pub(super) enum Dash {
    Solid,
    Dashed,
}

#[derive(Debug)]
pub(super) struct Element {
    pub id: String,
    pub kind: &'static str,
    pub name: String,
    pub owner: String,
    pub target: String,
    pub link: Option<String>,
    pub tooltip: Option<String>,
    pub shapes: Vec<Shape>,
}
impl Element {
    /// The bytes of its names, which many elements may repeat.
    fn count_text(&self) -> usize {
        let names = [&self.id, &self.name, &self.owner, &self.target];
        let extras = [&self.link, &self.tooltip].into_iter().flatten();
        names.into_iter().chain(extras).map(String::len).sum()
    }

    pub fn new(id: impl Into<String>, kind: &'static str) -> Self {
        Self {
            id: id.into(),
            kind,
            name: String::new(),
            owner: String::new(),
            target: String::new(),
            link: None,
            tooltip: None,
            shapes: Vec::new(),
        }
    }
}

/// The size a finished layout claims for itself: PlantUML's `TextBlock.calculateDimension`.
///
/// Such a layout draws from (0, 0); what lies outside is painted, but the page does not grow for it on the left.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Frame {
    pub width: f64,
    pub height: f64,
    /// Around the page, unless the document's style has its own.
    pub margin: Edges,
}
impl Frame {
    pub fn new(width: f64, height: f64, margin: f64) -> Self {
        Self {
            width,
            height,
            margin: Edges {
                top: margin,
                right: margin,
                bottom: margin,
                left: margin,
            },
        }
    }
}

pub(super) struct Scene {
    pub background: super::style::Color,
    /// Without it the page fits what is drawn.
    pub frame: Option<Frame>,
    /// Room that counts for the bounds without a shape in it: PlantUML's `UEmpty`.
    pub space: Limits,
    /// Shown in a banner above the diagram, one line each.
    pub warnings: Vec<String>,
    pub elements: Vec<Element>,
    pub min_x: f64,
    pub min_y: f64,
    pub width: f64,
    pub height: f64,
}
impl Scene {
    pub fn new() -> Self {
        Self {
            background: super::style::Color(0xffffff),
            frame: None,
            space: Limits::NONE,
            warnings: Vec::new(),
            elements: Vec::new(),
            min_x: 0.,
            min_y: 0.,
            width: 1.,
            height: 1.,
        }
    }
    pub fn reserve(&mut self, area: Rect) {
        self.space = self
            .space
            .with_point(area.x, area.y)
            .with_point(area.right(), area.bottom());
    }
    pub fn push(&mut self, element: Element, budget: &mut Budget) -> Result<(), RenderError> {
        budget.charge(element.shapes.len() + 1)?;
        budget.charge(element.count_text())?;
        bound(
            "scene elements",
            self.elements.len() + 1,
            budget.limits.model_items.saturating_mul(32),
        )?;
        for shape in &element.shapes {
            if let Shape::Drawn(display::Shape::Path(path)) = shape {
                bound(
                    "path segments",
                    path.segments.len(),
                    budget.limits.model_items,
                )?;
                budget.charge(path.segments.len())?;
            }
            match shape {
                Shape::Rect(rect, radius, _)
                    if rect.width < 0.
                        || rect.height < 0.
                        || !radius.is_finite()
                        || *radius < 0. =>
                {
                    return Err(invalid(1, "invalid rectangle dimensions or radius"));
                }
                Shape::Ellipse(rect, _) if rect.width < 0. || rect.height < 0. => {
                    return Err(invalid(1, "negative ellipse dimensions"));
                }
                _ => {}
            }
            for point in shape_bounds(shape) {
                if !point.x.is_finite()
                    || !point.y.is_finite()
                    || point.x.abs() > 1_000_000.
                    || point.y.abs() > 1_000_000.
                {
                    return Err(invalid(1, "nonfinite or excessive scene geometry"));
                }
                self.width = self.width.max(point.x + 24.);
                self.height = self.height.max(point.y + 24.);
                self.min_x = self.min_x.min(point.x - 24.);
                self.min_y = self.min_y.min(point.y - 24.);
            }
        }
        self.elements.push(element);
        Ok(())
    }
}

fn shape_bounds(shape: &Shape) -> Vec<Point> {
    match shape {
        Shape::Rect(r, _, _) | Shape::Ellipse(r, _) => vec![
            Point::new(r.x, r.y),
            Point::new(r.x + r.width, r.y + r.height),
        ],
        Shape::Line(points, _) | Shape::Polygon(points, _) => points.clone(),
        Shape::Text(p, label) => vec![*p, Point::new(p.x + label.width, p.y + label.height)],
        Shape::Drawn(shape) => shape.bounds().map_or_else(Vec::new, |r| {
            vec![Point::new(r.x, r.y), Point::new(r.right(), r.bottom())]
        }),
    }
}

impl Shape {
    /// How many points moving or painting the shape touches.
    pub fn weight(&self) -> usize {
        match self {
            Self::Line(points, _) | Self::Polygon(points, _) => points.len() + 1,
            Self::Drawn(display::Shape::Path(path)) => path.segments.len() + 1,
            Self::Text(_, label) => label.weight(),
            _ => 1,
        }
    }

    pub fn translate(&mut self, offset: Point) {
        match self {
            Self::Rect(rect, _, _) | Self::Ellipse(rect, _) => *rect = rect.translated(offset),
            Self::Text(point, _) => *point = point.translated(offset),
            Self::Line(points, _) | Self::Polygon(points, _) => {
                for point in points {
                    *point = point.translated(offset);
                }
            }
            Self::Drawn(shape) => *shape = shape.translated(offset),
        }
    }
}

pub(super) fn text_at(rect: Rect, label: Label) -> Shape {
    Shape::Text(
        Point::new(
            rect.x + (rect.width - label.width) / 2.,
            rect.y + (rect.height - label.height) / 2.,
        ),
        label,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::RenderOptions;

    #[test]
    fn should_reject_nonfinite_or_negative_shape_geometry_before_retention() {
        // given
        for (width, x) in [(f64::NAN, 0.), (20., f64::INFINITY), (-1., 0.)] {
            let mut budget = Budget::new(&RenderOptions::default());
            let mut scene = Scene::new();
            let mut element = Element::new("bad", "test");
            element.shapes.push(Shape::Rect(
                Rect {
                    x,
                    y: 0.,
                    width,
                    height: 20.,
                },
                0.,
                Paint::Paper,
            ));
            // when
            let result = scene.push(element, &mut budget);
            // then
            assert!(result.is_err(), "accepted width={width}, x={x}");
            assert!(scene.elements.is_empty());
        }
        // given
        let mut budget = Budget::new(&RenderOptions::default());
        let mut scene = Scene::new();
        let mut element = Element::new("bad-line", "test");
        element
            .shapes
            .push(Shape::Line(vec![Point::new(f64::NAN, 1.)], Dash::Dashed));
        // when
        let result = scene.push(element, &mut budget);
        // then
        assert!(result.is_err());
        assert!(scene.elements.is_empty());
    }
}
