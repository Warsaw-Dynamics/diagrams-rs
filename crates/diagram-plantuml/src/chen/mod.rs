//! Entity-relationship diagrams in Chen's notation.
//! Follows PlantUML MIT cheneer.* and svek.image.EntityImageChen*. Copyright 2009-2024 Arnaud Roques.
mod build;
pub(super) mod lexer;
mod marks;
mod places;
pub(super) mod syntax;

use super::{
    graphs::enclose_text,
    kit::{
        Input,
        draw::{Sketch, Words, area, draw_box, draw_ellipse, draw_polygon, look_of, stroke_of},
        report::{Report, list_statements},
    },
    klimt::as_java_does,
    parser,
    sketch::{Element, Point, Rect, Shape},
    style::{Query, Style},
};
use crate::{
    RenderError,
    scene::{self, Path, Style as Look},
};
use build::{Builder, Diagram, Link, Mark, Node, Role};
use places::{Course, find_places};
use std::sync::Arc;
use syntax::{Kind, Weight};

/// Around the text of an entity.
const MARGIN: f64 = 10.;
/// Above the text of an attribute.
const ATTRIBUTE_MARGIN: f64 = 6.;
const CIRCLE: f64 = 25.;
/// Between the two outlines of weak entities and attributes with several values.
const DOUBLE: f64 = 3.;

pub(super) fn draw(
    input: &Input<'_>,
    sketch: &mut Sketch<'_, '_>,
) -> Result<Vec<String>, RenderError> {
    let mut builder = Builder::new();
    let mut report = Report::default();
    for statement in list_statements(&input.body) {
        sketch.context.budget.checkpoint()?;
        if statement.text.trim().is_empty() {
            continue;
        }
        let parsed = parser::chen::parse(statement.text);
        match parsed.and_then(|parsed| builder.apply(parsed)) {
            Ok(()) => report.understand(),
            Err(reason) => report.leave_out(statement, reason),
        }
    }
    let messages = report.finish(input.body.document)?;
    draw_diagram(sketch, &builder.finish())?;
    Ok(messages)
}

fn draw_diagram(sketch: &mut Sketch<'_, '_>, diagram: &Diagram) -> Result<(), RenderError> {
    let figures = diagram
        .nodes
        .iter()
        .map(|node| Figure::measure(sketch, node));
    let figures = figures.collect::<Result<Vec<_>, _>>()?;
    let arrow = with_usual_font(sketch.skin.find(&["chenEerDiagram", "arrow"]));
    let labels = diagram.links.iter().map(|link| match &link.mark {
        Mark::Cardinality(text) => sketch.words(text, &arrow).map(Some),
        _ => Ok(None),
    });
    let labels = labels.collect::<Result<Vec<_>, _>>()?;
    let places = find_places((diagram, &figures, &labels), sketch.context.budget)?;
    for (index, (node, figure)) in diagram.nodes.iter().zip(&figures).enumerate() {
        let element = Element {
            name: node.name.clone(),
            owner: node.owner.map(name_node).unwrap_or_default(),
            shapes: figure.draw(node, places.nodes[index]),
            ..Element::new(name_node(index), figure.kind_name())
        };
        sketch.add_element(element)?;
    }
    for (index, (link, label)) in diagram.links.iter().zip(&labels).enumerate() {
        let color = link.color.as_deref().map(name_line_color);
        let style = sketch.repaint(&arrow, color.as_deref());
        let element = Element {
            owner: name_node(link.ends.0),
            target: name_node(link.ends.1),
            shapes: draw_link(link, (label.as_ref(), &style), &places.routes[index]),
            ..Element::new(format!("l{index}"), name_role(link.role))
        };
        sketch.add_element(element)?;
    }
    Ok(())
}

fn name_node(index: usize) -> String {
    format!("c{index}")
}

const fn name_role(role: Role) -> &'static str {
    match role {
        Role::Ownership => "chen-ownership",
        Role::Association => "chen-association",
        Role::Subclass => "chen-subclass",
    }
}

fn name_line_color(color: &str) -> String {
    format!("#line:{}", color.trim_start_matches('#'))
}

/// A node with its size and its look.
struct Figure {
    kind: Kind,
    words: Words,
    style: Style,
    size: (f64, f64),
}

impl Figure {
    fn measure(sketch: &mut Sketch<'_, '_>, node: &Node) -> Result<Self, RenderError> {
        let name = match node.kind {
            Kind::Entity => "chenEntity",
            Kind::Relationship => "chenRelationship",
            Kind::Attribute => "chenAttribute",
            Kind::Circle => "circle",
        };
        let find = |names: &[&str]| {
            let query = Query::new(names).with_stereotypes(&node.stereotypes);
            sketch.skin.style(&query)
        };
        let style = find(&["chenEerDiagram", name]);
        let title = with_usual_font(find(&["chenEerDiagram", name, "title"]));
        let paint = node.color.as_deref().map(|color| match node.kind {
            Kind::Attribute => name_line_color(color),
            _ => color.to_owned(),
        });
        let style = sketch.repaint(&style, paint.as_deref());
        let is_key = node.kind == Kind::Attribute && has_stereotype(node, "key");
        let words = match is_key {
            true => sketch.words(&underline(&node.display), &title)?,
            false => sketch.words(&node.display, &title)?,
        };
        Ok(Self {
            kind: node.kind,
            size: measure_outline(node.kind, &words),
            words,
            style: if has_stereotype(node, "derived") {
                Style {
                    line_style: Arc::from([10., 10.]),
                    ..style
                }
            } else {
                style
            },
        })
    }

    const fn kind_name(&self) -> &'static str {
        match self.kind {
            Kind::Entity => "chen-entity",
            Kind::Relationship => "chen-relationship",
            Kind::Attribute => "chen-attribute",
            Kind::Circle => "chen-circle",
        }
    }

    fn draw(&self, node: &Node, centre: Point) -> Vec<Shape> {
        let bounds = |inset: (f64, f64)| {
            let (width, height) = (self.size.0 - 2. * inset.0, self.size.1 - 2. * inset.1);
            area(centre.x - width / 2., centre.y - height / 2., width, height)
        };
        let inset = match self.kind {
            Kind::Entity if has_stereotype(node, "weak") => Some((DOUBLE, DOUBLE)),
            Kind::Relationship if has_stereotype(node, "identifying") => Some((10., 5.)),
            Kind::Attribute if has_stereotype(node, "multi") => Some((DOUBLE, DOUBLE)),
            _ => None,
        };
        [Some((0., 0.)), inset]
            .into_iter()
            .flatten()
            .map(|inset| self.draw_outline(bounds(inset)))
            .chain([self.place_words(bounds((0., 0.)))])
            .collect()
    }

    /// PlantUML puts the text of an attribute at a fixed distance from the top.
    fn place_words(&self, bounds: Rect) -> Shape {
        if self.kind == Kind::Attribute {
            let left = bounds.x + (bounds.width - self.words.width) / 2.;
            return self.words.at(Point::new(left, bounds.y + ATTRIBUTE_MARGIN));
        }
        self.words.centered(bounds)
    }

    fn draw_outline(&self, bounds: Rect) -> Shape {
        let look = look_of(&self.style);
        match self.kind {
            Kind::Entity => draw_box(bounds, 0., look),
            Kind::Relationship => {
                let middle =
                    Point::new(bounds.x + bounds.width / 2., bounds.y + bounds.height / 2.);
                let corners = diamond((bounds.width, bounds.height));
                draw_polygon(
                    &corners.map(|(x, y)| Point::new(middle.x + x, middle.y + y)),
                    look,
                )
            }
            Kind::Attribute | Kind::Circle => draw_ellipse(bounds, look),
        }
    }
}

fn with_usual_font(style: Style) -> Style {
    Style {
        font: as_java_does(&style.font),
        ..style
    }
}

fn measure_outline(kind: Kind, words: &Words) -> (f64, f64) {
    let (width, height) = (words.width, words.height);
    match kind {
        Kind::Entity => (width + 2. * MARGIN, height + 2. * MARGIN),
        Kind::Relationship => {
            let width = width + 2. * height + 2. * MARGIN / 2. * 5_f64.sqrt();
            (width, width / 2.)
        }
        Kind::Attribute => enclose_text(&words.block()).0,
        Kind::Circle => (CIRCLE, CIRCLE),
    }
}

/// The corners from the left one on, around the middle.
fn diamond((width, height): (f64, f64)) -> [(f64, f64); 4] {
    let (x, y) = (width / 2., height / 2.);
    [(-x, 0.), (0., -y), (x, 0.), (0., y)]
}

fn has_stereotype(node: &Node, name: &str) -> bool {
    node.stereotypes.iter().any(|stereotype| stereotype == name)
}

fn underline(text: &str) -> String {
    let lines = text.split("\\n").map(|line| format!("__{line}__"));
    lines.collect::<Vec<_>>().join("\\n")
}

fn draw_link(
    link: &Link,
    (label, style): (Option<&Words>, &Style),
    (course, corner): &(Course, Option<Point>),
) -> Vec<Shape> {
    let thickness = match link.weight {
        Weight::Plain => style.line_thickness,
        Weight::Bold => 2.,
    };
    let style = Style {
        line_thickness: thickness,
        ..style.clone()
    };
    let line = stroke_of(&style).map(|stroke| {
        Shape::Drawn(scene::Shape::Path(Path {
            segments: course.segments(),
            style: Look::stroked(stroke),
        }))
    });
    let (middle, direction) = course.middle();
    let mark = match link.mark {
        Mark::Superset => Some(Point::new(-direction.x, -direction.y)),
        Mark::Subset => Some(direction),
        _ => None,
    };
    let mark = mark.map(|open| marks::draw_subset(middle, open, style.line_color));
    let label = label.zip(*corner).map(|(words, corner)| words.at(corner));
    line.into_iter().chain(mark).chain(label).collect()
}
