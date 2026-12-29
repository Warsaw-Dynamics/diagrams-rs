//! Turns the picture of a graph into a scene.

use super::build::{Named, Names};
use super::color::read_color;
use super::context::Context;
use super::font::read_font;
use super::images::ImageAlign;
use super::radial::Radial;
use crate::RenderError;
use crate::scene::{
    Brush, Color, Element, Font, GradientStop, Image, LinearGradient, Path, Point, Rect, Scene,
    Segment, Shape, Stroke, Style, TextFit, TextMetrics, TextRun, Turn,
};
use graphviz_layout::{
    Anchor, Boxf, DrawText, Figure, Ink, Line, Page, Paint, Picture, Pointf, Subject,
};
use std::collections::HashSet;

/// Rough size of a shape in memory, without its points.
const SHAPE_BYTES: usize = 200;
const POINT_BYTES: usize = 24;

pub(super) fn paint(
    picture: Picture,
    names: &Names,
    context: &Context,
) -> Result<Scene, RenderError> {
    let page = picture.page;
    let mut scene = Scene {
        bounds: Rect::new(
            Point::default(),
            f64::from(page.width),
            f64::from(page.height),
        ),
        background: None,
        elements: Vec::new(),
    };
    let mut ids = HashSet::new();
    for (index, painted) in picture.painted.into_iter().enumerate() {
        context.checkpoint()?;
        let brush = Painter {
            page: &page,
            scheme: &painted.colorscheme,
            context,
        };
        let mut figures = painted.figures;
        if index == 0 {
            scene.background = brush.take_background(&mut figures);
        }
        let elements = brush.paint(describe(painted.subject, names), figures);
        let elements = elements.into_iter().map(|element| Element {
            id: make_unique(element.id, &mut ids),
            ..element
        });
        scene.elements.extend(elements);
    }
    Ok(scene)
}

/// Objects are drawn once for each layer.
fn make_unique(id: String, known: &mut HashSet<String>) -> String {
    let others = (2..).map(|count| format!("{id}-{count}"));
    let mut candidates = std::iter::once(id.clone()).chain(others);
    let free = candidates
        .find(|id| !known.contains(id))
        .unwrap_or_default();
    known.insert(free.clone());
    free
}

/// The element of an object, still without shapes.
fn describe(subject: Subject, names: &Names) -> Element {
    let node_id = |node| {
        names
            .nodes
            .get(node)
            .map(|node| format!("node-{}", node.index))
    };
    let named = |kind: &str, named: Option<&Named>| Element {
        id: format!("{kind}-{}", named.map_or(0, |named| named.index)),
        kind: format!("graph-{kind}"),
        name: named.map(|named| named.name.clone()).unwrap_or_default(),
        ..Element::default()
    };
    match subject {
        Subject::Graph => Element {
            id: "title".into(),
            kind: "graph-title".into(),
            name: names.graph.clone(),
            ..Element::default()
        },
        Subject::Cluster(id) => named("cluster", names.clusters.get(&id)),
        Subject::Node(id) => named("node", names.nodes.get(&id)),
        Subject::Edge(id) => {
            let Some(edge) = names.edges.get(&id) else {
                return named("edge", None);
            };
            let name = |node| names.nodes.get(node).map_or("", |node| &node.name);
            let mark = if names.is_directed { "->" } else { "--" };
            Element {
                id: format!("edge-{}", edge.index),
                kind: "graph-edge".into(),
                name: format!("{}{mark}{}", name(&edge.tail), name(&edge.head)),
                owner: node_id(&edge.tail).unwrap_or_default(),
                target: node_id(&edge.head).unwrap_or_default(),
                ..Element::default()
            }
        }
    }
}

struct Painter<'a> {
    page: &'a Page,
    scheme: &'a str,
    context: &'a Context,
}

impl Painter<'_> {
    /// The background, if an even colour fills the whole page.
    fn take_background(&self, figures: &mut Vec<Figure>) -> Option<Brush> {
        let place = figures
            .iter()
            .position(|figure| !matches!(figure, Figure::BeginAnchor(_)))?;
        let Figure::Polygon(_, paint) = &figures[place] else {
            return None;
        };
        let Some(Ink::Solid(color)) = &paint.fill else {
            return None;
        };
        let color = self.color(color);
        figures.remove(place);
        (color.alpha > 0).then_some(Brush::Solid(color))
    }

    /// The element itself, and one more wherever a part has a link or tooltip of its own.
    fn paint(&self, element: Element, figures: Vec<Figure>) -> Vec<Element> {
        let mut parts: Vec<Element> = Vec::new();
        let mut anchors: Vec<Anchor> = Vec::new();
        for figure in figures {
            match figure {
                Figure::BeginAnchor(anchor) => anchors.push(anchor),
                Figure::EndAnchor => {
                    anchors.pop();
                }
                figure => {
                    let link = anchors.iter().rev().find_map(|anchor| anchor.url.as_ref());
                    let tooltip = anchors
                        .iter()
                        .rev()
                        .find_map(|anchor| anchor.tooltip.as_ref());
                    let is_same = |part: &&mut Element| {
                        part.link.as_ref() == link && part.tooltip.as_ref() == tooltip
                    };
                    let shapes = self.draw(figure);
                    if let Some(part) = parts.last_mut().filter(is_same) {
                        part.shapes.extend(shapes);
                        continue;
                    }
                    let count = parts.len();
                    let is_first = count == 0;
                    parts.push(Element {
                        id: if is_first {
                            element.id.clone()
                        } else {
                            format!("{}-part-{count}", element.id)
                        },
                        owner: if is_first {
                            element.owner.clone()
                        } else {
                            element.id.clone()
                        },
                        link: link.cloned(),
                        tooltip: tooltip.cloned(),
                        shapes,
                        ..element.clone()
                    });
                }
            }
        }
        parts.retain(|part| !part.shapes.is_empty());
        parts
    }

    fn draw(&self, figure: Figure) -> Vec<Shape> {
        match figure {
            Figure::Polygon(points, paint) => {
                let closed = self.line_segments(&points).chain([Segment::Close]);
                self.fill(closed.collect(), &paint)
            }
            Figure::Polyline(points, paint) => {
                self.fill(self.line_segments(&points).collect(), &paint)
            }
            Figure::Curves(points, paint) => self.fill(self.curve_segments(&points), &paint),
            Figure::Ellipse {
                center,
                radii,
                paint,
            } => self.ellipse((center, radii), &paint),
            Figure::Text { text, color } => self.text(&text, &color).into_iter().collect(),
            Figure::Image { name, area } => self.image(&name, area).into_iter().collect(),
            Figure::BeginAnchor(_) | Figure::EndAnchor => Vec::new(),
        }
    }

    /// Images stay upright on a turned page.
    fn image(&self, name: &str, area: Boxf) -> Option<Shape> {
        let image = self.context.images.find(name)?;
        let [start, end] = [area.ll, area.ur].map(|corner| Rect::new(self.place(corner), 0., 0.));
        let align = match self.page.is_landscape {
            true => ImageAlign::Middle,
            false => ImageAlign::Corner,
        };
        Some(Shape::Image(Image {
            bounds: image.fit(start.union(end), align),
            format: image.format,
            bytes: image.bytes,
        }))
    }

    fn place(&self, point: Pointf) -> Point {
        let point = self.page.place(point);
        Point::new(point.x, point.y)
    }

    fn color(&self, text: &str) -> Color {
        read_color(text, self.scheme, &self.context.notes)
    }

    fn line_segments(&self, points: &[Pointf]) -> impl Iterator<Item = Segment> {
        self.context.spend(SHAPE_BYTES + points.len() * POINT_BYTES);
        points
            .iter()
            .enumerate()
            .map(|(index, &point)| match index {
                0 => Segment::MoveTo(self.place(point)),
                _ => Segment::LineTo(self.place(point)),
            })
    }

    fn curve_segments(&self, points: &[Pointf]) -> Vec<Segment> {
        self.context.spend(SHAPE_BYTES + points.len() * POINT_BYTES);
        let start = points
            .first()
            .map(|&start| Segment::MoveTo(self.place(start)));
        let curves = points.get(1..).unwrap_or_default().as_chunks::<3>().0;
        let curves = curves.iter().map(|curve| {
            let [control1, control2, to] = curve.map(|point| self.place(point));
            Segment::CubicTo {
                control1,
                control2,
                to,
            }
        });
        start.into_iter().chain(curves).collect()
    }

    fn ellipse(&self, (center, radii): (Pointf, Pointf), paint: &Paint) -> Vec<Shape> {
        self.context.spend(SHAPE_BYTES);
        let center = self.place(center);
        let radii = match self.page.is_landscape {
            true => Pointf::new(radii.y, radii.x),
            false => radii,
        };
        let (x, y) = (
            radii.x.abs() * self.page.scale,
            radii.y.abs() * self.page.scale,
        );
        let bounds = Rect::new(Point::new(center.x - x, center.y - y), 2. * x, 2. * y);
        let stroke = self.stroke(&paint.line);
        if let Some(Ink::Radial { colors, focus }) = &paint.fill {
            let mut shapes = self
                .radial(colors, *focus)
                .paint(&round_outline(bounds), bounds);
            let style = Style { fill: None, stroke };
            shapes.push(Shape::Ellipse { bounds, style });
            return shapes;
        }
        let fill = paint.fill.as_ref().and_then(|ink| self.brush(ink, bounds));
        let style = Style { fill, stroke };
        vec![Shape::Ellipse { bounds, style }]
    }

    fn fill(&self, segments: Vec<Segment>, paint: &Paint) -> Vec<Shape> {
        let stroke = self.stroke(&paint.line);
        let path = |fill: Option<Brush>, segments: Vec<Segment>| {
            let style = Style {
                fill,
                stroke: stroke.clone(),
            };
            Shape::Path(Path { segments, style })
        };
        let bounds = corner_bounds(&segments);
        match &paint.fill {
            None => vec![path(None, segments)],
            Some(Ink::Radial { colors, focus }) => {
                let mut shapes = self.radial(colors, *focus).paint(&segments, bounds);
                shapes.push(path(None, segments));
                shapes
            }
            Some(ink) => vec![path(self.brush(ink, bounds), segments)],
        }
    }

    fn radial(&self, colors: &[String; 2], focus: Pointf) -> Radial {
        Radial {
            colors: colors.each_ref().map(|color| self.color(color)),
            focus: match self.page.is_landscape {
                true => Point::new(focus.y, 1. - focus.x),
                false => Point::new(focus.x, focus.y),
            },
        }
    }

    /// An even colour or a linear gradient in a shape with these bounds.
    fn brush(&self, ink: &Ink, bounds: Rect) -> Option<Brush> {
        match ink {
            Ink::Solid(color) => Some(self.color(color))
                .filter(|color| color.alpha > 0)
                .map(Brush::Solid),
            Ink::Linear {
                colors,
                offsets,
                ends,
            } => {
                let share = |place: f64, start: f64, length: f64| match length > 0. {
                    true => (place - start) / length,
                    false => 0.5,
                };
                let [start, end] = ends.map(|end| self.place(end)).map(|end| {
                    Point::new(
                        share(end.x, bounds.x, bounds.width),
                        share(end.y, bounds.y, bounds.height),
                    )
                });
                let stop = |index: usize| GradientStop {
                    offset: offsets[index].clamp(0., 1.),
                    color: self.color(&colors[index]),
                };
                let stops = vec![stop(0), stop(1)];
                Some(Brush::Linear(LinearGradient { start, end, stops }))
            }
            Ink::Radial { .. } => None,
        }
    }

    fn stroke(&self, line: &Line) -> Option<Stroke> {
        let color = self.color(&line.color);
        let scale = self.page.scale;
        (line.width > 0. && color.alpha > 0).then(|| Stroke {
            brush: Brush::Solid(color),
            width: line.width * scale,
            dash: line
                .dash
                .pattern()
                .iter()
                .map(|length| length * scale)
                .collect(),
        })
    }

    fn text(&self, text: &DrawText, color: &str) -> Option<Shape> {
        /// How far raised and lowered text moves, as a part of the font size.
        const RAISED: f64 = 1. / 3.;
        const LOWERED: f64 = -0.2;
        let color = Some(self.color(color)).filter(|color| color.alpha > 0)?;
        let plain = read_font(&text.font);
        let scale = self.page.scale;
        let font = Font {
            size: plain.size * scale,
            ..plain
        };
        let shift = match (text.font.is_superscript(), text.font.is_subscript()) {
            (true, _) => RAISED * text.font.size,
            (false, true) => LOWERED * text.font.size,
            _ => 0.,
        };
        let left = match text.just {
            b'l' => text.p.x,
            b'r' => text.p.x - text.width,
            _ => text.p.x - text.width / 2.,
        };
        let fit = match text.just {
            b'l' => TextFit::Start,
            b'r' => TextFit::End,
            _ => TextFit::Middle,
        };
        if text.font.is_overlined() {
            self.context.notes.add("lines over text were left out");
        }
        self.context.spend(SHAPE_BYTES + text.text.len());
        let metrics = self.context.measure(&font, &text.text);
        Some(Shape::Text(TextRun {
            text: text.text.clone(),
            origin: self.place(Pointf::new(
                left,
                text.p.y + text.yoffset_centerline + shift,
            )),
            font,
            color,
            underline: text.font.is_underlined(),
            strike: text.font.is_struck_through(),
            metrics: TextMetrics {
                advance: text.width * scale,
                ..metrics
            },
            fit,
            turn: match self.page.is_landscape {
                true => Turn::Up,
                false => Turn::None,
            },
        }))
    }
}

/// The box around all points, control points included, as SVG gradients of dot have it.
fn corner_bounds(segments: &[Segment]) -> Rect {
    let points = segments.iter().flat_map(|segment| match *segment {
        Segment::MoveTo(to) | Segment::LineTo(to) => vec![to],
        Segment::CubicTo {
            control1,
            control2,
            to,
        } => vec![control1, control2, to],
        Segment::Close => Vec::new(),
    });
    let boxes = points.map(|point| Rect::new(point, 0., 0.));
    boxes.reduce(Rect::union).unwrap_or_default()
}

/// An ellipse as four curves.
fn round_outline(bounds: Rect) -> Vec<Segment> {
    /// Length of the control lines for a quarter of a circle.
    const REACH: f64 = 0.552_284_749_830_793_4;
    let at = |x: f64, y: f64| {
        Point::new(
            bounds.x + bounds.width * (1. + x) / 2.,
            bounds.y + bounds.height * (1. + y) / 2.,
        )
    };
    let quarter = |(x, y): (f64, f64)| {
        let (next_x, next_y) = (-y, x);
        Segment::CubicTo {
            control1: at(x + next_x * REACH, y + next_y * REACH),
            control2: at(next_x + x * REACH, next_y + y * REACH),
            to: at(next_x, next_y),
        }
    };
    let quarters = [(1., 0.), (0., 1.), (-1., 0.), (0., -1.)].map(quarter);
    std::iter::once(Segment::MoveTo(at(1., 0.)))
        .chain(quarters)
        .collect()
}
