//! Closed shapes: their outlines, colours and shadows.
use super::{
    Page,
    grid::{Cell, Kind, Mark},
    net::{Links, link_of},
};
use crate::{
    RenderError,
    kit::draw::Sketch,
    scene::{self as display, Color, Path, Segment, Stroke, Style},
    sketch::{Point, Rect, Shape},
};
use std::collections::HashMap;

/// Half the space between shapes with a common side.
const SEPARATION: f64 = 1.5;
const SHADOW: f64 = 3.;
const SHADOW_COLOR: Color = Color {
    red: 0,
    green: 0,
    blue: 0,
    alpha: 80,
};
/// How far the handles of a quarter of a circle reach.
const ARC: f64 = 0.5523;

/// A closed line of cells.
pub(super) struct Closed {
    cells: Vec<usize>,
    pub fill: Color,
    kind: Option<Kind>,
    corners: Vec<Corner>,
    area: f64,
}

#[derive(Clone, Copy)]
struct Corner {
    at: Point,
    radius: f64,
}

/// The closed shapes, the largest first, so that the smaller ones are drawn over them.
pub(super) fn find(page: &Page<'_>, bridges: &Links) -> Vec<Closed> {
    let loops = page.net.find_loops(bridges);
    let mut uses: HashMap<(usize, usize), usize> = HashMap::new();
    for link in loops.iter().flat_map(|cells| links_of(cells)) {
        *uses.entry(link).or_default() += 1;
    }
    let is_shared = |link: (usize, usize)| uses.get(&link).is_some_and(|count| *count > 1);
    let mut shapes: Vec<_> = loops
        .into_iter()
        .map(|cells| Closed::new(page, cells, is_shared))
        .collect();
    shapes.sort_by(|one, other| other.area.total_cmp(&one.area));
    for (cell, mark) in &page.grid.marks {
        let at = page.middle(*cell);
        if let Some(shape) = shapes.iter_mut().rev().find(|shape| shape.contains(at)) {
            match mark {
                Mark::Fill(color) => shape.fill = *color,
                Mark::Kind(kind) => shape.kind = Some(*kind),
            }
        }
    }
    shapes
}

fn links_of(cells: &[usize]) -> impl Iterator<Item = (usize, usize)> + '_ {
    let next = cells.iter().cycle().skip(1);
    cells.iter().zip(next).map(|(&from, &to)| link_of(from, to))
}

impl Closed {
    fn new(page: &Page<'_>, cells: Vec<usize>, is_shared: impl Fn((usize, usize)) -> bool) -> Self {
        let sides = list_sides(page, &cells, is_shared);
        let before = sides.iter().cycle().skip(sides.len().saturating_sub(1));
        let corners: Vec<_> = sides
            .iter()
            .zip(before)
            .map(|(side, before)| join(page, before, side))
            .collect();
        let points: Vec<_> = corners.iter().map(|corner| corner.at).collect();
        Self {
            area: area_of(&points),
            fill: Color::WHITE,
            kind: None,
            corners,
            cells,
        }
    }

    pub fn contains(&self, point: Point) -> bool {
        let points = self.corners.iter().map(|corner| corner.at);
        let next = points.clone().cycle().skip(1);
        let crossings = points.zip(next).filter(|(from, to)| {
            let is_beside = (from.y > point.y) != (to.y > point.y);
            is_beside && from.x > point.x
        });
        crossings.count() % 2 == 1
    }

    fn bounds(&self) -> Rect {
        let points = self.corners.iter().map(|corner| corner.at);
        points
            .map(|at| Rect {
                x: at.x,
                y: at.y,
                width: 0.,
                height: 0.,
            })
            .reduce(Rect::union)
            .unwrap_or(Rect {
                x: 0.,
                y: 0.,
                width: 0.,
                height: 0.,
            })
    }

    fn outline(&self, page: &Page<'_>) -> Vec<Segment> {
        match self.kind {
            Some(kind) => trace_kind(kind, self.bounds(), page.cell_height()),
            None => trace(&self.corners, End::Joined),
        }
    }
}

/// A straight side: where it starts, how far it is moved inwards, and which way it goes.
struct Side {
    start: usize,
    from: Point,
    step: (f64, f64),
    inset: f64,
}

fn list_sides(
    page: &Page<'_>,
    cells: &[usize],
    is_shared: impl Fn((usize, usize)) -> bool,
) -> Vec<Side> {
    let place = |at: usize| page.net.cells[at];
    let way = |from: Cell, to: Cell| {
        let sign =
            |from: usize, to: usize| (to as f64 - from as f64).signum() * f64::from(to != from);
        (sign(from.column, to.column), sign(from.row, to.row))
    };
    let count = cells.len();
    let ways: Vec<_> = (0..count)
        .map(|at| way(place(cells[at]), place(cells[(at + 1) % count])))
        .collect();
    let starts: Vec<_> = (0..count)
        .filter(|&at| ways[at] != ways[(at + count - 1) % count])
        .collect();
    let shared: Vec<_> = links_of(cells).map(is_shared).collect();
    let next = starts.iter().cycle().skip(1);
    starts
        .iter()
        .zip(next)
        .map(|(&start, &end)| {
            let length = (end + count - start) % count;
            let is_common = (0..length).any(|step| shared[(start + step) % count]);
            let moves = is_common && page.options.is_separated;
            Side {
                start: cells[start],
                from: page.middle(place(cells[start])),
                step: ways[start],
                inset: SEPARATION * page.options.scale * f64::from(moves),
            }
        })
        .collect()
}

/// The corner between two sides, each moved to its right, which is inwards.
fn join(page: &Page<'_>, before: &Side, side: &Side) -> Corner {
    let shift = |side: &Side| (-side.step.1 * side.inset, side.step.0 * side.inset);
    let (one, other) = (shift(before), shift(side));
    Corner {
        at: Point::new(side.from.x + one.0 + other.0, side.from.y + one.1 + other.1),
        radius: page.radius() * f64::from(page.is_round(side.start)),
    }
}

fn area_of(points: &[Point]) -> f64 {
    let next = points.iter().cycle().skip(1);
    let sum: f64 = points
        .iter()
        .zip(next)
        .map(|(a, b)| a.x * b.y - b.x * a.y)
        .sum();
    sum / 2.
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum End {
    Open,
    Joined,
}

/// The line through points, with arcs where they have a radius.
pub(super) fn trace_open(points: &[(Point, f64)]) -> Vec<Segment> {
    let corners: Vec<_> = points
        .iter()
        .map(|&(at, radius)| Corner { at, radius })
        .collect();
    trace(&corners, End::Open)
}

fn trace(corners: &[Corner], end: End) -> Vec<Segment> {
    let count = corners.len();
    let mut segments = Vec::new();
    for (index, corner) in corners.iter().enumerate() {
        let is_end = end == End::Open && (index == 0 || index + 1 == count);
        let before = corners[(index + count - 1) % count].at;
        let after = corners[(index + 1) % count].at;
        let radius = match is_end {
            true => 0.,
            false => corner.radius,
        };
        let (from, to) = (
            towards(corner.at, before, radius),
            towards(corner.at, after, radius),
        );
        segments.push(match index {
            0 => Segment::MoveTo(from),
            _ => Segment::LineTo(from),
        });
        if radius > 0. {
            segments.push(Segment::CubicTo {
                control1: towards(from, corner.at, radius * ARC),
                control2: towards(to, corner.at, radius * ARC),
                to,
            });
        }
    }
    segments.extend((end == End::Joined).then_some(Segment::Close));
    segments
}

/// The point `distance` from `from`, at most half the way to `to`.
fn towards(from: Point, to: Point, distance: f64) -> Point {
    let length = (to.x - from.x).hypot(to.y - from.y);
    if length <= 0. {
        return from;
    }
    let share = (distance / length).min(0.5);
    Point::new(
        from.x + (to.x - from.x) * share,
        from.y + (to.y - from.y) * share,
    )
}

/// The outline of a shape with a mark such as `{d}`, in the space of its box.
fn trace_kind(kind: Kind, area: Rect, unit: f64) -> Vec<Segment> {
    let point = |x: f64, y: f64| Point::new(area.x + area.width * x, area.y + area.height * y);
    let slant = (unit / area.width.max(1.)).min(0.3);
    let wave = (unit * 0.5 / area.height.max(1.)).min(0.2);
    let polygon = |points: [Point; 4]| {
        let corners = points.map(|at| Corner { at, radius: 0. });
        trace(&corners, End::Joined)
    };
    match kind {
        Kind::InputOutput => polygon([
            point(slant, 0.),
            point(1., 0.),
            point(1. - slant, 1.),
            point(0., 1.),
        ]),
        Kind::Choice => polygon([
            point(0.5, 0.),
            point(1., 0.5),
            point(0.5, 1.),
            point(0., 0.5),
        ]),
        Kind::ManualOperation => polygon([
            point(0., 0.),
            point(1., 0.),
            point(1. - slant, 1.),
            point(slant, 1.),
        ]),
        Kind::Trapezoid => polygon([
            point(slant, 0.),
            point(1. - slant, 0.),
            point(1., 1.),
            point(0., 1.),
        ]),
        Kind::Document => vec![
            Segment::MoveTo(point(0., 0.)),
            Segment::LineTo(point(1., 0.)),
            Segment::LineTo(point(1., 1.)),
            Segment::CubicTo {
                control1: point(0.7, 1. - 2. * wave),
                control2: point(0.4, 1. + 2. * wave),
                to: point(0., 1.),
            },
            Segment::Close,
        ],
        Kind::Storage => vec![
            Segment::MoveTo(point(0., wave)),
            bend(point(0., wave), point(1., wave), -wave * area.height),
            Segment::LineTo(point(1., 1. - wave)),
            bend(
                point(1., 1. - wave),
                point(0., 1. - wave),
                wave * area.height,
            ),
            Segment::Close,
        ],
        Kind::Ellipse => trace(
            &[point(0., 0.), point(1., 0.), point(1., 1.), point(0., 1.)]
                .map(|at| Corner { at, radius: 0. }),
            End::Joined,
        ),
    }
}

/// Half an ellipse between two points at the same height, `depth` below them.
fn bend(from: Point, to: Point, depth: f64) -> Segment {
    let reach = depth * 4. / 3.;
    Segment::CubicTo {
        control1: Point::new(from.x, from.y + reach),
        control2: Point::new(to.x, to.y + reach),
        to,
    }
}

fn paint(shape: &Closed, page: &Page<'_>, style: Style) -> display::Shape {
    match shape.kind {
        Some(Kind::Ellipse) => display::Shape::Ellipse {
            bounds: shape.bounds(),
            style,
        },
        _ => display::Shape::Path(Path {
            segments: shape.outline(page),
            style,
        }),
    }
}

/// The front edge of the lid of a storage.
fn draw_lid(shape: &Closed, page: &Page<'_>, stroke: &Stroke) -> Option<Shape> {
    let outline = shape.outline(page);
    let (Some(Kind::Storage), Some(Segment::MoveTo(left))) = (shape.kind, outline.first()) else {
        return None;
    };
    let bounds = shape.bounds();
    let right = Point::new(bounds.right(), left.y);
    Some(Shape::Drawn(display::Shape::Path(Path {
        segments: vec![
            Segment::MoveTo(*left),
            bend(*left, right, left.y - bounds.y),
        ],
        style: Style::stroked(stroke.clone()),
    })))
}

pub(super) fn draw(
    sketch: &mut Sketch<'_, '_>,
    page: &Page<'_>,
    shapes: &[Closed],
) -> Result<(), RenderError> {
    let offset = SHADOW * page.options.scale;
    for shape in shapes.iter().filter(|_| page.options.has_shadows) {
        let shadow = paint(shape, page, Style::filled(SHADOW_COLOR));
        let shadow = shadow.translated(Point::new(offset, offset));
        sketch.add("ditaa-shadow", vec![Shape::Drawn(shadow)])?;
    }
    for shape in shapes {
        let stroke = page.stroke(&shape.cells);
        let lid = draw_lid(shape, page, &stroke);
        let body = paint(shape, page, Style::filled(shape.fill).with_stroke(stroke));
        let parts = [Shape::Drawn(body)].into_iter().chain(lid);
        sketch.add("ditaa-shape", parts.collect())?;
    }
    Ok(())
}
