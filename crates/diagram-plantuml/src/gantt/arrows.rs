//! Arrows between tasks. Translated from PlantUML MIT gantt.GanttArrow, gantt.GArrows and
//! gantt.GanttConstraint.
//! Copyright 2009-2024 Arnaud Roques.
use super::{
    model::Dependency,
    rows::{Row, Rows},
    syntax::Edge,
};
use crate::{
    RenderError,
    kit::{
        draw::{Sketch, draw_line, draw_polygon, stroke_of},
        line::restyle,
    },
    scene::Style as Look,
    sketch::{Element, Point, Shape},
    style::Style,
};

const HEAD: f64 = 4.;

/// How far arrows go beyond the ends they turn around.
const TURN: f64 = 8.;
/// How far an arrow leaves a task that ends where the next one starts.
const HOOK: f64 = 6.;

pub(super) fn draw(sketch: &mut Sketch<'_, '_>, rows: &Rows<'_>) -> Result<(), RenderError> {
    for (dependency, line) in rows
        .chart
        .dependencies
        .iter()
        .zip(&rows.chart.dependency_lines)
    {
        if is_hidden(rows, dependency) {
            continue;
        }
        let ends = (rows.find(dependency.from.0), rows.find(dependency.to.0));
        let (Some(from), Some(to)) = ends else {
            continue;
        };
        let base = sketch.skin.as_of(*line).find(&["ganttDiagram", "arrow"]);
        let style = restyle(&base, dependency.color, dependency.line);
        let points = route(rows, (from, dependency.from.1), (to, dependency.to.1));
        let code = |row: &Row<'_>| row.task.map_or_else(String::new, |task| task.code.clone());
        sketch.add_element(Element {
            owner: code(from),
            target: code(to),
            shapes: draw_arrow(&points, dependency.to.1, &style),
            ..Element::new("", "gantt-dependency")
        })?;
    }
    Ok(())
}

/// Whether one of its ends lies outside the printed period.
fn is_hidden(rows: &Rows<'_>, dependency: &Dependency) -> bool {
    let (Some(_), Some((from, to))) = (rows.chart.print, rows.chart.moments(dependency)) else {
        return false;
    };
    let printed = rows.line.first.start()..rows.line.last.plus(1).start();
    !printed.contains(&from) || !printed.contains(&to)
}

fn draw_arrow(points: &[Point], side: Edge, style: &Style) -> Vec<Shape> {
    let (Some(stroke), Some((tip, before))) = (stroke_of(style), points.split_last()) else {
        return Vec::new();
    };
    let back = match side {
        Edge::Start => -HEAD,
        Edge::End => HEAD,
    };
    let neck = Point::new(tip.x + back * 0.75, tip.y);
    let line: Vec<_> = before.iter().copied().chain([neck]).collect();
    let head = [
        Point::new(tip.x + back, tip.y - HEAD),
        *tip,
        Point::new(tip.x + back, tip.y + HEAD),
    ];
    let solid = crate::scene::Stroke::solid(style.line_color, 1.);
    let look = Look::filled(style.line_color).with_stroke(solid);
    vec![draw_line(&line, stroke), draw_polygon(&head, look)]
}

/// The corners of the arrow, which ends at the last one.
fn route(
    rows: &Rows<'_>,
    (from, start): (&Row<'_>, Edge),
    (to, end): (&Row<'_>, Edge),
) -> Vec<Point> {
    let inwards = match start {
        Edge::Start => from.inset(),
        Edge::End => -from.inset(),
    };
    let out = rows.side_x(from, start) + inwards;
    let [top, middle, bottom] = from.levels();
    let (x2, [_, y2, _]) = (rows.side_x(to, end), to.levels());
    let (x1, y1) = match from.shares_row_with(to) || start == end {
        true => (out, middle),
        false if y2 < bottom => (rows.corner_x(from, start), top),
        false => (rows.corner_x(from, start), bottom),
    };
    let is_tight = start == Edge::End && !from.shares_row_with(to) && x2 <= x1 + HOOK;
    let corners = match (start, end) {
        (Edge::Start, Edge::Start) => turn((x1, y1), out.min(x2) - TURN, (x2, y2)),
        (Edge::End, Edge::End) => turn((x1, y1), out.max(x2) + TURN, (x2, y2)),
        _ if is_tight => vec![
            (out, middle),
            (out + HOOK, middle),
            (out + HOOK, to.y),
            (x2 - TURN, to.y),
            (x2 - TURN, y2),
            (x2, y2),
        ],
        _ => vec![(x1, y1), (x1, y2), (x2, y2)],
    };
    corners.into_iter().map(|(x, y)| Point::new(x, y)).collect()
}

/// Goes around both ends at `x`.
fn turn(from: (f64, f64), x: f64, to: (f64, f64)) -> Vec<(f64, f64)> {
    vec![from, (x, from.1), (x, to.1), to]
}
