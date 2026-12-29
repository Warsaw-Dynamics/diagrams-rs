//! Finished drawings that can be moved into other drawings.
//! Based on PlantUML MIT SvekResult, TextBlockExporter. Copyright 2009-2024 Arnaud Roques.
use super::{extent::measure_extent, svek::plan::Size};
use crate::{
    RenderError,
    budget::Budget,
    display::resolve_shape,
    scene::{Point, Rect, Shape},
    sketch,
};

/// Where PlantUML puts the upper left corner of what it draws.
const CORNER: f64 = 6.;
/// The width and height of the space around a drawing, both sides together.
const SPACE: f64 = 15.;

/// A diagram where PlantUML has it.
pub(crate) struct Settled {
    pub scene: sketch::Scene,
    /// The upper left corner of the drawing as the layout had it.
    pub corner: Point,
    /// What PlantUML counts as drawn, where the layout had it.
    pub drawn: Rect,
}

impl Settled {
    /// Moves the corner of the drawing to the origin.
    pub const TO_ORIGIN: Point = Point::new(-CORNER, -CORNER);
}

/// Moves a finished diagram to where PlantUML has it and gives it the size PlantUML counts.
pub(crate) fn settle_scene(scene: sketch::Scene) -> Settled {
    let shapes = scene.elements.iter().flat_map(|element| &element.shapes);
    let shapes: Vec<_> = shapes.cloned().flat_map(resolve_shape).collect();
    let Some(extent) = measure_extent(&shapes) else {
        return Settled {
            scene,
            corner: Point::new(0., 0.),
            drawn: Rect::new(Point::new(0., 0.), 0., 0.),
        };
    };
    let offset = Point::new(CORNER - extent.x, CORNER - extent.y);
    let mut elements = scene.elements;
    for shape in elements.iter_mut().flat_map(|element| &mut element.shapes) {
        shape.translate(offset);
    }
    let (width, height) = (extent.width + SPACE, extent.height + SPACE);
    let scene = sketch::Scene {
        elements,
        min_x: 0.,
        min_y: 0.,
        width,
        height,
        ..scene
    };
    Settled {
        scene,
        corner: Point::new(extent.x, extent.y),
        drawn: extent,
    }
}

/// The shapes of one element or link.
#[derive(Clone, Debug)]
pub(super) struct Drawing {
    pub id: String,
    pub kind: &'static str,
    pub name: String,
    pub owner: String,
    pub target: String,
    pub hyperlink: Option<String>,
    pub tooltip: Option<String>,
    pub shapes: Vec<Shape>,
    /// What PlantUML counts as drawn, where that is not all shapes.
    pub counted: Option<Rect>,
}

impl Drawing {
    /// Keeps the place of the drawing free without showing it.
    pub fn unseen(self) -> Self {
        let counted = self.extent();
        Self {
            shapes: Vec::new(),
            counted,
            ..self
        }
    }

    fn extent(&self) -> Option<Rect> {
        self.counted.or_else(|| measure_extent(&self.shapes))
    }

    fn is_unseen(&self) -> bool {
        self.shapes.is_empty() && self.counted.is_some()
    }

    pub fn into_element(self) -> sketch::Element {
        let mut element = sketch::Element::new(self.id, self.kind);
        element.name = self.name;
        element.owner = self.owner;
        element.target = self.target;
        element.link = self.hyperlink;
        element.tooltip = self.tooltip;
        let shapes = self.shapes.into_iter().filter(is_painted);
        element.shapes = shapes.map(sketch::Shape::Drawn).collect();
        element
    }

    fn moved(self, offset: Point) -> Self {
        Self {
            shapes: self
                .shapes
                .iter()
                .map(|shape| shape.translated(offset))
                .collect(),
            ..self
        }
    }
}

fn is_painted(shape: &Shape) -> bool {
    match shape {
        Shape::Path(path) => path.style.fill.is_some() || path.style.stroke.is_some(),
        Shape::Rect(rect) => rect.style.fill.is_some() || rect.style.stroke.is_some(),
        _ => true,
    }
}

#[derive(Clone, Debug, Default)]
pub(super) struct Picture {
    pub width: f64,
    pub height: f64,
    /// The upper left corner of the drawings as the layout had them.
    pub corner: Point,
    /// Around the drawings, where that is not only the space that PlantUML keeps around several elements.
    pub margin: Option<f64>,
    /// In the order they are painted.
    pub drawings: Vec<Drawing>,
}

impl Picture {
    /// An element that is alone in its diagram, drawn at the origin.
    pub fn of_single(drawings: Vec<Drawing>, size: Size) -> Self {
        const SPACE: f64 = 7.;
        let moved = drawings
            .into_iter()
            .map(|drawing| drawing.moved(Point::new(SPACE, SPACE)));
        Self {
            width: size.width + 2. * SPACE,
            height: size.height + 2. * SPACE,
            corner: Point::new(CORNER, CORNER),
            margin: Some(SPACE),
            drawings: moved.collect(),
        }
    }

    /// The drawings with the space that PlantUML keeps around them.
    pub fn frame(drawings: Vec<Drawing>) -> Self {
        let Some(extent) = drawings
            .iter()
            .filter_map(Drawing::extent)
            .reduce(Rect::union)
        else {
            return Self::default();
        };
        let offset = Point::new(CORNER - extent.x, CORNER - extent.y);
        Self {
            width: extent.width + SPACE,
            height: extent.height + SPACE,
            corner: Point::new(extent.x, extent.y),
            margin: None,
            drawings: drawings
                .into_iter()
                .map(|drawing| drawing.moved(offset))
                .collect(),
        }
    }

    /// The drawings of the whole diagram as elements of a scene of the same size.
    pub fn into_scene(self, budget: &mut Budget) -> Result<Settled, RenderError> {
        let Self {
            width,
            height,
            corner,
            margin,
            ..
        } = self;
        let drawn = match margin {
            // The whole room is an element of its own.
            Some(_) => Rect::new(Point::new(0., 0.), width, height),
            None => Rect::new(corner, width - SPACE, height - SPACE),
        };
        let mut scene = sketch::Scene::new();
        for drawing in self
            .drawings
            .into_iter()
            .filter(|drawing| !drawing.is_unseen())
        {
            scene.push(drawing.into_element(), budget)?;
        }
        let scene = sketch::Scene {
            min_x: 0.,
            min_y: 0.,
            width,
            height,
            ..scene
        };
        Ok(Settled {
            scene,
            corner,
            drawn,
        })
    }

    pub fn at(self, x: f64, y: f64) -> impl Iterator<Item = Drawing> {
        let offset = Point::new(x, y);
        self.drawings
            .into_iter()
            .map(move |drawing| drawing.moved(offset))
    }
}
