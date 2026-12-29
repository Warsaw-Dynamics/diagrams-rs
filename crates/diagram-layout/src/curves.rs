//! Shortest paths through free space and smooth curves along them (Dobkin, Gansner, Koutsofios, North 1997).

use crate::drawing::{Path, RouteEnd};
use crate::geometry::{Cubic, Point, Rect};
use crate::graph::Outline;

/// A box of free space. The boxes of a corridor follow each other downwards and share their borders.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Cell {
    pub(crate) top: f64,
    pub(crate) bottom: f64,
    pub(crate) left: f64,
    pub(crate) right: f64,
}

const TOLERANCE: f64 = 0.5;
const SAMPLES: usize = 20;

fn is_free(cells: &[Cell], point: Point) -> bool {
    let first = cells.partition_point(|cell| cell.bottom < point.y - TOLERANCE);
    cells[first..]
        .iter()
        .take_while(|cell| cell.top <= point.y + TOLERANCE)
        .any(|cell| (cell.left - TOLERANCE..=cell.right + TOLERANCE).contains(&point.x))
}

pub(crate) fn is_curve_free(cells: &[Cell], curve: &Cubic) -> bool {
    let legs = [
        curve.control_1 - curve.from,
        curve.control_2 - curve.control_1,
        curve.to - curve.control_2,
    ];
    let length: f64 = legs.iter().map(|leg| leg.length()).sum();
    // close enough together not to step over a flat node
    let count = (length / 4.0).clamp(SAMPLES as f64, 5000.0) as usize;
    (0..=count).all(|step| is_free(cells, curve.at(step as f64 / count as f64)))
}

/// The shortest way down from `start` to `end` through all cells.
pub(crate) fn find_shortest_path((start, end): (Point, Point), cells: &[Cell]) -> Vec<Point> {
    let doors = cells.windows(2).map(|pair| {
        let (left, right) = (
            pair[0].left.max(pair[1].left),
            pair[0].right.min(pair[1].right),
        );
        (
            Point::new(left, pair[0].bottom),
            Point::new(right, pair[0].bottom),
        )
    });
    let doors: Vec<(Point, Point)> = doors.chain([(end, end)]).collect();
    let mut path = vec![start];
    let mut next = 0;
    while let Some((corner, door)) = find_corner((path[path.len() - 1], next), &doors) {
        path.push(corner);
        next = door + 1;
    }
    path.push(end);
    path
}

/// The first door post a straight line from `from` has to bend around, and its door.
fn find_corner((from, next): (Point, usize), doors: &[(Point, Point)]) -> Option<(Point, usize)> {
    let mut leftmost: Option<(f64, usize)> = None;
    let mut rightmost: Option<(f64, usize)> = None;
    for (index, (left, right)) in doors.iter().enumerate().skip(next) {
        let drop = left.y - from.y;
        if drop < 1e-6 {
            continue;
        }
        let (low, high) = ((left.x - from.x) / drop, (right.x - from.x) / drop);
        if let Some((_, door)) = rightmost.filter(|(slope, _)| low > slope + 1e-9) {
            return Some((doors[door].1, door));
        }
        if let Some((_, door)) = leftmost.filter(|(slope, _)| high < slope - 1e-9) {
            return Some((doors[door].0, door));
        }
        if leftmost.is_none_or(|(slope, _)| low >= slope) {
            leftmost = Some((low, index));
        }
        if rightmost.is_none_or(|(slope, _)| high <= slope) {
            rightmost = Some((high, index));
        }
    }
    None
}

/// Directions a curve must have at its ends; `None` lets it follow the path.
pub(crate) type Tangents = (Option<Point>, Option<Point>);

/// Smooth curves near `path` that stay inside `cells`.
pub(crate) fn smooth_path(path: &[Point], tangents: Tangents, cells: &[Cell]) -> Vec<Cubic> {
    let mut points = path.to_vec();
    points.dedup_by(|a, b| (*a - *b).length() < 1e-6);
    let [first, .., last] = points[..] else {
        return vec![Cubic::line(path[0], path[path.len() - 1])];
    };
    let ahead = tangents
        .0
        .or_else(|| (points[1] - first).unit())
        .unwrap_or_default();
    let behind = tangents
        .1
        .or_else(|| (last - points[points.len() - 2]).unit())
        .unwrap_or_default();
    let mut curves = Vec::new();
    fit_curves(&points, (ahead, behind), (cells, &mut curves));
    curves
}

fn fit_curves(
    points: &[Point],
    directions: (Point, Point),
    (cells, curves): (&[Cell], &mut Vec<Cubic>),
) {
    let (first, last) = (points[0], points[points.len() - 1]);
    let (ahead, behind) = fit_handles(points, directions);
    for scale in [1.0, 0.75, 0.5, 0.3, 0.15] {
        let curve = Cubic {
            from: first,
            control_1: first + directions.0.scaled(ahead * scale),
            control_2: last - directions.1.scaled(behind * scale),
            to: last,
        };
        if is_curve_free(cells, &curve) {
            curves.push(curve);
            return;
        }
    }
    if points.len() == 2 {
        curves.push(Cubic::line(first, last));
        return;
    }
    let split = find_farthest(points);
    let direction = (points[split + 1] - points[split - 1])
        .unit()
        .unwrap_or(directions.0);
    fit_curves(
        &points[..=split],
        (directions.0, direction),
        (cells, curves),
    );
    fit_curves(&points[split..], (direction, directions.1), (cells, curves));
}

/// The inner point farthest from the line between the ends.
fn find_farthest(points: &[Point]) -> usize {
    let (first, last) = (points[0], points[points.len() - 1]);
    let along = (last - first).unit().unwrap_or(Point::new(0.0, 1.0));
    let distance = |index: usize| {
        let offset = points[index] - first;
        (offset.x * along.y - offset.y * along.x).abs()
    };
    (1..points.len() - 1)
        .max_by(|&a, &b| distance(a).total_cmp(&distance(b)))
        .unwrap_or(1)
}

/// Lengths of the two handles whose curve lies closest to the path, by least squares (Schneider 1990).
fn fit_handles(points: &[Point], (ahead, behind): (Point, Point)) -> (f64, f64) {
    let (first, last) = (points[0], points[points.len() - 1]);
    let span = (last - first).length();
    let plain = (span / 3.0, span / 3.0);
    if points.len() == 2 {
        return plain;
    }
    let total: f64 = points
        .windows(2)
        .map(|pair| (pair[1] - pair[0]).length())
        .sum();
    let (mut c00, mut c01, mut c11, mut x0, mut x1) = (0.0, 0.0, 0.0, 0.0, 0.0);
    let mut walked = 0.0;
    for pair in points.windows(2) {
        let length = (pair[1] - pair[0]).length();
        for step in 1..=4 {
            let share = f64::from(step) / 4.0;
            let t = (walked + length * share) / total;
            let s = 1.0 - t;
            let (b0, b1, b2, b3) = (s * s * s, 3.0 * s * s * t, 3.0 * s * t * t, t * t * t);
            let (a0, a1) = (ahead.scaled(b1), behind.scaled(-b2));
            let rest =
                pair[0].towards(pair[1], share) - first.scaled(b0 + b1) - last.scaled(b2 + b3);
            c00 += a0.dot(a0);
            c01 += a0.dot(a1);
            c11 += a1.dot(a1);
            x0 += a0.dot(rest);
            x1 += a1.dot(rest);
        }
        walked += length;
    }
    let determinant = c00 * c11 - c01 * c01;
    if determinant.abs() < 1e-9 {
        return plain;
    }
    let handles = (
        (x0 * c11 - x1 * c01) / determinant,
        (c00 * x1 - c01 * x0) / determinant,
    );
    let is_sound = |handle: f64| (span * 0.05..=span * 1.2).contains(&handle);
    if is_sound(handles.0) && is_sound(handles.1) {
        handles
    } else {
        plain
    }
}

/// The path with its corners rounded.
pub(crate) fn round_corners(path: &[Point], radius: f64) -> Vec<Cubic> {
    /// Share of the way to the corner that makes a cubic look like an arc.
    const ARC: f64 = 0.55;
    let mut curves = Vec::new();
    let mut from = path[0];
    for corner in path.windows(3) {
        let (before, after) = (corner[0] - corner[1], corner[2] - corner[1]);
        let reach = radius.min(before.length() / 2.0).min(after.length() / 2.0);
        let cut = |way: Point| corner[1] + way.unit().unwrap_or_default().scaled(reach);
        let (start, end) = (cut(before), cut(after));
        push_line(&mut curves, from, start);
        curves.push(Cubic {
            from: start,
            control_1: start.towards(corner[1], ARC),
            control_2: end.towards(corner[1], ARC),
            to: end,
        });
        from = end;
    }
    push_line(&mut curves, from, path[path.len() - 1]);
    curves
}

fn push_line(curves: &mut Vec<Cubic>, from: Point, to: Point) {
    if (to - from).length() > 1e-6 || curves.is_empty() {
        curves.push(Cubic::line(from, to));
    }
}

pub(crate) fn join_lines(path: &[Point]) -> Vec<Cubic> {
    let mut curves = Vec::new();
    path.windows(2)
        .for_each(|pair| push_line(&mut curves, pair[0], pair[1]));
    curves
}

pub(crate) fn reverse(curves: Vec<Cubic>) -> Vec<Cubic> {
    curves.iter().rev().map(Cubic::reversed).collect()
}

/// Something routes are cut at.
pub(crate) struct Shape<'a> {
    pub(crate) centre: Point,
    pub(crate) half: Point,
    pub(crate) outline: &'a Outline,
}

impl Shape<'_> {
    pub(crate) fn contains(&self, point: Point) -> bool {
        let offset = point - self.centre;
        match self.outline {
            Outline::Rectangle => offset.x.abs() <= self.half.x && offset.y.abs() <= self.half.y,
            Outline::Ellipse => {
                (offset.x / self.half.x).powi(2) + (offset.y / self.half.y).powi(2) <= 1.0
            }
            Outline::Polygon(corners) => {
                let sides = corners.iter().zip(corners.iter().cycle().skip(1));
                sides
                    .filter(|(a, b)| is_left_of_side(offset, (**a, **b)))
                    .count()
                    % 2
                    == 1
            }
        }
    }

    fn bounds(&self) -> Rect {
        Rect::around(self.centre, self.half)
    }
}

fn is_left_of_side(point: Point, (a, b): (Point, Point)) -> bool {
    (a.y > point.y) != (b.y > point.y)
        && point.x < (b.x - a.x) * (point.y - a.y) / (b.y - a.y) + a.x
}

/// Cuts off the start of a route up to where it leaves `shape` for good. A route that never leaves stays whole.
pub(crate) fn trim_start(curves: Vec<Cubic>, shape: &Shape) -> Vec<Cubic> {
    let bounds = shape.bounds();
    let is_inside = |point: Point| shape.contains(point);
    let exit = find_exit(&curves, (&|point| bounds.contains(point), &is_inside));
    // an outline that misses the way out altogether is replaced by its box
    let exit = exit.or_else(|| find_exit(&curves, (&|_| true, &|point| bounds.contains(point))));
    let Some((index, t)) = exit else {
        return curves;
    };
    let rest = curves[index].split(t).1;
    std::iter::once(rest)
        .chain(curves[index + 1..].iter().copied())
        .collect()
}

/// A test for points.
type Test<'a> = &'a dyn Fn(Point) -> bool;

/// Curve and parameter of the last way out of `is_inside`, looking only as far as `is_near` holds.
fn find_exit(curves: &[Cubic], (is_near, is_inside): (Test, Test)) -> Option<(usize, f64)> {
    let mut last_inside = None;
    let steps = (0..curves.len()).flat_map(|index| (0..SAMPLES).map(move |step| (index, step)));
    for (index, step) in steps {
        let point = curves[index].at(step as f64 / SAMPLES as f64);
        if !is_near(point) {
            break;
        }
        if is_inside(point) {
            last_inside = Some((index, step));
        }
    }
    let (index, step) = last_inside?;
    let (mut low, mut high) = (
        step as f64 / SAMPLES as f64,
        (step + 1) as f64 / SAMPLES as f64,
    );
    if is_inside(curves[index].at(high)) {
        // rounding lets the box and the outline disagree at the border
        if step + 1 < SAMPLES {
            return Some((index, high));
        }
        return (index + 1 < curves.len()).then_some((index + 1, 0.0));
    }
    for _ in 0..40 {
        let middle = f64::midpoint(low, high);
        if is_inside(curves[index].at(middle)) {
            low = middle;
        } else {
            high = middle;
        }
    }
    Some((index, low))
}

/// The end of a route, with its direction.
pub(crate) fn find_end(curves: &[Cubic]) -> RouteEnd {
    let last = curves[curves.len() - 1];
    let before = curves
        .iter()
        .rev()
        .flat_map(|curve| [curve.control_2, curve.control_1, curve.from]);
    let direction = before
        .map(|point| last.to - point)
        .find(|way| way.length() > 1e-3)
        .and_then(Point::unit);
    RouteEnd {
        point: last.to,
        direction: direction.unwrap_or(Point::new(0.0, 1.0)),
    }
}

/// Straight pieces as corners, without those in the middle of a line.
pub(crate) fn to_polyline(curves: &[Cubic]) -> Path {
    let mut corners = vec![curves[0].from];
    for (index, curve) in curves.iter().enumerate() {
        let is_corner = curves.get(index + 1).is_none_or(|next| {
            let (a, b) = (curve.to - curve.from, next.to - next.from);
            (a.x * b.y - a.y * b.x).abs() > 1e-6 * a.length() * b.length() || a.dot(b) < 0.0
        });
        if is_corner {
            corners.push(curve.to);
        }
    }
    Path::Polyline(corners)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cell(top: f64, bottom: f64, (left, right): (f64, f64)) -> Cell {
        Cell {
            top,
            bottom,
            left,
            right,
        }
    }

    #[test]
    fn should_bend_around_door_posts_only() {
        // given
        let cells = [
            cell(0.0, 10.0, (0.0, 10.0)),
            cell(10.0, 20.0, (8.0, 30.0)),
            cell(20.0, 30.0, (0.0, 30.0)),
        ];
        let ends = (Point::new(1.0, 0.0), Point::new(1.0, 30.0));
        // when
        let path = find_shortest_path(ends, &cells);
        // then
        assert_eq!(
            path,
            [ends.0, Point::new(8.0, 10.0), Point::new(8.0, 20.0), ends.1]
        );
    }

    #[test]
    fn should_keep_curves_inside_the_corridor() {
        // given
        let cells = [
            cell(0.0, 40.0, (0.0, 100.0)),
            cell(40.0, 60.0, (80.0, 90.0)),
            cell(60.0, 100.0, (0.0, 100.0)),
        ];
        let path = find_shortest_path((Point::new(5.0, 0.0), Point::new(5.0, 100.0)), &cells);
        // when
        let curves = smooth_path(&path, (None, None), &cells);
        // then
        assert!(curves.iter().all(|curve| is_curve_free(&cells, curve)));
        assert!(curves.windows(2).all(|pair| pair[0].to == pair[1].from));
    }

    #[test]
    fn should_cut_a_route_at_an_ellipse() {
        // given
        let shape = Shape {
            centre: Point::default(),
            half: Point::new(10.0, 5.0),
            outline: &Outline::Ellipse,
        };
        // when
        let cut = trim_start(
            vec![Cubic::line(Point::default(), Point::new(40.0, 0.0))],
            &shape,
        );
        // then
        assert!((cut[0].from.x - 10.0).abs() < 1e-6);
    }
}
