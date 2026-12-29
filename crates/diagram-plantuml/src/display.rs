//! Turns the PlantUML layout's shapes into the public display list, resolving colours and text runs.
//! Based on PlantUML MIT StringBounder, FontStyle, CommandCreoleBuilder and others. Copyright 2009-2024 Arnaud Roques.
use super::{
    budget::Budget,
    creole::Rule,
    sketch::{Dash, Element, INK, Paint, Point, Scene, Shape},
    text::{Label, MeasuredLine, MeasuredRun, RuleLine},
};
use crate::{
    RenderError,
    scene::{
        self as display, Brush, Color, Path, Rect, RectShape, Stroke, Style, TextFit, TextRun, Turn,
    },
};

const OUTLINE_WIDTH: f64 = 1.5;

pub(super) fn resolve(scene: Scene, budget: &mut Budget) -> Result<display::Scene, RenderError> {
    let origin = Point::new(scene.min_x, scene.min_y);
    let elements = scene
        .elements
        .into_iter()
        .map(|element| resolve_element(element, budget))
        .collect::<Result<_, _>>()?;
    Ok(display::Scene {
        bounds: Rect::new(origin, scene.width - origin.x, scene.height - origin.y),
        background: Some(Color::from(scene.background).into()),
        elements,
    })
}

fn resolve_element(element: Element, budget: &mut Budget) -> Result<display::Element, RenderError> {
    budget.charge(element.shapes.iter().map(Shape::weight).sum::<usize>() + 1)?;
    Ok(display::Element {
        id: element.id,
        kind: element.kind.into(),
        name: element.name,
        owner: element.owner,
        target: element.target,
        link: element.link,
        tooltip: element.tooltip,
        shapes: element.shapes.into_iter().flat_map(resolve_shape).collect(),
    })
}

pub(super) fn resolve_shape(shape: Shape) -> Vec<display::Shape> {
    let ink = Color::from_rgb(INK);
    vec![match shape {
        Shape::Rect(bounds, radius, fill) => display::Shape::Rect(RectShape {
            bounds,
            radius,
            style: outlined(fill),
        }),
        Shape::Ellipse(bounds, fill) => display::Shape::Ellipse {
            bounds,
            style: outlined(fill),
        },
        Shape::Line(points, dash) => polyline(&points, line_stroke(ink, dash)),
        Shape::Polygon(points, fill) => {
            display::Shape::Path(Path::polygon(&points, outlined(fill)))
        }
        Shape::Text(origin, label) => return resolve_label(origin, &label),
        Shape::Drawn(shape) => shape,
    }]
}

fn polyline(points: &[Point], stroke: Stroke) -> display::Shape {
    display::Shape::Path(Path::polyline(points, Style::stroked(stroke)))
}

/// `fill` inside the default outline.
pub(super) fn outlined(fill: Paint) -> Style {
    Style {
        fill: fill.brush(),
        stroke: Some(line_stroke(Color::from_rgb(INK), Dash::Solid)),
    }
}

fn line_stroke(brush: impl Into<Brush>, dash: Dash) -> Stroke {
    match dash {
        Dash::Solid => Stroke::solid(brush, OUTLINE_WIDTH),
        Dash::Dashed => Stroke::solid(brush, OUTLINE_WIDTH).with_dash([6., 4.]),
    }
}

pub(super) fn resolve_label(origin: Point, label: &Label) -> Vec<display::Shape> {
    let mut shapes = Vec::new();
    let mut top = origin.y;
    for line in label.lines.iter() {
        if let Some(rule) = &line.rule {
            shapes.extend(draw_rule(rule, line, Point::new(origin.x, top)));
        }
        let mut x = origin.x + line.x;
        let base = top + find_baseline(line);
        for measured in &line.runs {
            shapes.extend(draw_run(measured, Point::new(x, base + measured.shift)));
            x += measured.metrics.advance;
        }
        top += line.height;
    }
    shapes
}

/// Shows every shape of a label that stands at `origin` with the distance it still has to be moved. Nothing is copied:
/// a picture in a label can have many shapes.
pub(super) fn visit_label(
    origin: Point,
    label: &Label,
    visit: &mut dyn FnMut(&display::Shape, Point),
) {
    const NOWHERE: Point = Point { x: 0., y: 0. };
    let mut top = origin.y;
    for line in label.lines.iter() {
        let rules = line
            .rule
            .iter()
            .flat_map(|rule| draw_rule(rule, line, Point::new(origin.x, top)));
        rules.for_each(|shape| visit(&shape, NOWHERE));
        let mut x = origin.x + line.x;
        let base = top + find_baseline(line);
        for measured in &line.runs {
            let baseline = Point::new(x, base + measured.shift);
            match &measured.art {
                Some(art) => {
                    let corner = Point::new(baseline.x, baseline.y - measured.metrics.ascent);
                    art.iter().for_each(|shape| visit(shape, corner));
                }
                None => draw_run(measured, baseline)
                    .iter()
                    .for_each(|shape| visit(shape, NOWHERE)),
            }
            x += measured.metrics.advance;
        }
        top += line.height;
    }
}

/// `UHorizontalLine.drawTitleInternal` lifts a title over the middle of its rule.
fn find_baseline(line: &MeasuredLine) -> f64 {
    const LIFT: f64 = 0.5;
    line.rule.map_or(line.baseline, |_| line.baseline - LIFT)
}

pub(super) fn draw_rule(
    rule: &RuleLine,
    line: &MeasuredLine,
    origin: Point,
) -> Vec<display::Shape> {
    let (left, right) = (origin.x + rule.x, origin.x + rule.x + rule.width);
    let middle = origin.y + line.height / 2.;
    let gap = match line.width {
        0. => None,
        width => Some((origin.x + line.x, origin.x + line.x + width)),
    };
    let spans = match gap {
        Some((start, end)) => vec![(left, start), (end, right)],
        None => vec![(left, right)],
    };
    let heights: &[f64] = match rule.kind {
        Rule::Double => &[0., 2.],
        _ => &[0.],
    };
    let stroke = match rule.kind {
        Rule::Dotted => Stroke::solid(Color::from(rule.color), 1.).with_dash([1., 2.]),
        _ => Stroke::solid(Color::from(rule.color), 1.),
    };
    let spans = spans.into_iter().filter(|(start, end)| start < end);
    spans
        .flat_map(|(start, end)| heights.iter().map(move |y| (start, end, middle + y)))
        .map(|(start, end, y)| {
            polyline(&[Point::new(start, y), Point::new(end, y)], stroke.clone())
        })
        .collect()
}

fn draw_run(measured: &MeasuredRun, baseline: Point) -> Vec<display::Shape> {
    let style = &measured.run.style;
    let metrics = measured.metrics;
    let top = Point::new(baseline.x, baseline.y - metrics.ascent);
    let mut shapes = Vec::new();
    if let Some(color) = style.highlight {
        shapes.push(display::Shape::Rect(RectShape {
            bounds: Rect::new(top, metrics.advance, metrics.ascent + metrics.descent),
            radius: 0.,
            style: Style::filled(Color::from(color)),
        }));
    }
    if let Some(art) = &measured.art {
        shapes.extend(art.iter().map(|shape| shape.translated(top)));
        return shapes;
    }
    let origin = baseline;
    shapes.push(text_run(measured, origin));
    shapes.extend(draw_marks(measured, origin));
    shapes
}

/// Lines that a plain text run cannot have: waves, and lines in a colour of their own.
fn draw_marks(measured: &MeasuredRun, origin: Point) -> Vec<display::Shape> {
    let style = &measured.run.style;
    let stroke = Stroke::solid(
        Color::from(style.line_color.unwrap_or(style.font.color)),
        1.,
    );
    let end = origin.x + measured.metrics.advance;
    let size = f64::from(style.font.size);
    let thin = Stroke {
        width: size / 28.,
        ..stroke.clone()
    };
    let straight = |y: f64| polyline(&[Point::new(origin.x, y), Point::new(end, y)], thin.clone());
    let mut shapes = Vec::new();
    if style.wave {
        let points = (0..=(measured.metrics.advance / 2.) as usize).map(|index| {
            let y = origin.y + 2. + (index % 2) as f64 * 2.;
            Point::new(origin.x + index as f64 * 2., y)
        });
        let points: Vec<_> = points.collect();
        shapes.push(polyline(&points, stroke.clone()));
    }
    if style.line_color.is_some() && style.underline {
        shapes.push(straight(origin.y + size / 14.));
    }
    if style.line_color.is_some() && style.strike {
        shapes.push(straight(origin.y - size / 4.));
    }
    shapes
}

fn text_run(measured: &MeasuredRun, origin: Point) -> display::Shape {
    let style = &measured.run.style;
    let is_plain = style.line_color.is_none();
    display::Shape::Text(TextRun {
        text: measured.run.text.clone(),
        origin,
        font: style.font.resolve(),
        color: style.font.color.into(),
        underline: style.underline && is_plain,
        strike: style.strike && is_plain,
        metrics: measured.metrics,
        fit: TextFit::Stretched,
        turn: Turn::None,
    })
}
