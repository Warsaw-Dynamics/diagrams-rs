//! The hand that redraws one shape, with the random numbers of the original.
//! Translated from PlantUML MIT klimt/drawing/hand/*. Copyright 2009-2024 Arnaud Roques. Original author: Adrian Vogt.
use super::curve::{Curve, measure};
use crate::{
    RenderError,
    budget::Budget,
    scene::{Path, Point, Rect, RectShape, Segment, Shape},
};
use std::f64::consts::{FRAC_PI_2, PI, TAU};

/// How far lines may stray: the sides of rectangles and polygons, lines and curves, and the lines of a path.
const SIDE: f64 = 1.5;
const LINE: f64 = 2.;
const PATH_LINE: f64 = 4.;

/// What the lines of an open path were in the original.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Lines {
    /// One line, or a path if there are several.
    Joined,
    /// Each a shape of its own.
    Separate,
    /// A path even if there is only one, with half circles in one piece.
    Path,
}

impl Lines {
    pub(super) fn of_kind(kind: &str) -> Self {
        match kind {
            "activity-flow" => Self::Separate,
            "nwdiag-link" | "packet-tick" => Self::Path,
            _ => Self::Joined,
        }
    }
}

/// Java's `Random` with the seed of `UGraphicHandwritten`.
pub(super) struct Random {
    state: u64,
}

impl Random {
    const SEED: u64 = 424_242;
    const FACTOR: u64 = 0x5_deec_e66d;
    const MASK: u64 = (1 << 48) - 1;

    pub(super) fn new() -> Self {
        Self {
            state: (Self::SEED ^ Self::FACTOR) & Self::MASK,
        }
    }

    fn next_bits(&mut self, count: u32) -> u64 {
        self.state = self.state.wrapping_mul(Self::FACTOR).wrapping_add(0xb) & Self::MASK;
        self.state >> (48 - count)
    }

    /// From 0 to 1, like `nextDouble`.
    fn next(&mut self) -> f64 {
        let high = self.next_bits(26) << 27;
        (high + self.next_bits(27)) as f64 / (1_u64 << 53) as f64
    }
}

pub(super) struct Hand<'b> {
    pub random: Random,
    pub budget: &'b mut Budget,
    pub lines: Lines,
}

impl Hand<'_> {
    pub(super) fn trace(&mut self, shape: &Shape) -> Result<Shape, RenderError> {
        Ok(match shape {
            Shape::Rect(rect) => {
                Shape::Path(Path::polygon(&self.trace_rect(rect)?, rect.style.clone()))
            }
            Shape::Ellipse { bounds, style } => {
                Shape::Path(Path::polygon(&self.trace_ellipse(*bounds)?, style.clone()))
            }
            Shape::Path(path) => Shape::Path(self.trace_path(path)?),
            Shape::Text(_) | Shape::Image(_) => shape.clone(),
        })
    }

    /// `HandJiggle.lineTo`: adds the points of a line from `from` to `to` that strays by up to `variation`.
    fn trace_line(
        &mut self,
        points: &mut Vec<Point>,
        line: (Point, Point),
        variation: f64,
    ) -> Result<(), RenderError> {
        const STEP: f64 = 10.;
        const FEWEST: f64 = 5.;
        let (from, to) = line;
        let (dx, dy) = (to.x - from.x, to.y - from.y);
        let distance = (dx * dx + dy * dy).sqrt();
        if distance < 0.001 {
            return Ok(());
        }
        let steps = (distance / STEP + 0.5).floor();
        let (steps, variation) = if steps < FEWEST {
            (FEWEST, variation / 3.)
        } else {
            (steps, variation)
        };
        self.budget.charge(steps as usize)?;
        for step in 0..steps as usize {
            let step = step as f64;
            let offset = (self.random.next() - 0.5) * variation;
            points.push(Point {
                x: dx / steps * step + from.x - offset * (dy.abs() / distance),
                y: dy / steps * step + from.y - offset * (dx.abs() / distance),
            });
        }
        points.push(to);
        Ok(())
    }

    /// `HandJiggle.curveTo`: lines between points of the curve.
    fn trace_curve(&mut self, points: &mut Vec<Point>, curve: Curve) -> Result<(), RenderError> {
        let mut open = vec![curve];
        while let Some(curve) = open.pop() {
            self.budget.charge(1)?;
            if curve.find_flatness() > 0.1 && measure(curve.from, curve.to) > 20. {
                let (left, right) = curve.split();
                open.extend([right, left]);
                continue;
            }
            self.trace_line(points, (curve.from, curve.to), LINE)?;
        }
        Ok(())
    }

    /// `URectangleHand`
    fn trace_rect(&mut self, rect: &RectShape) -> Result<Vec<Point>, RenderError> {
        self.trace_lines(&list_corners(rect), SIDE)
    }

    /// Lines from each point to the next.
    fn trace_lines(
        &mut self,
        corners: &[Point],
        variation: f64,
    ) -> Result<Vec<Point>, RenderError> {
        let mut points: Vec<_> = corners.first().copied().into_iter().collect();
        let mut from = corners.first().copied().unwrap_or_default();
        for &to in corners.iter().skip(1) {
            let count = points.len();
            self.trace_line(&mut points, (from, to), variation)?;
            // Too short a line leaves the pen where it is.
            if points.len() > count {
                from = to;
            }
        }
        Ok(points)
    }

    /// `UEllipseHand`
    fn trace_ellipse(&mut self, bounds: Rect) -> Result<Vec<Point>, RenderError> {
        self.budget.charge(40)?;
        Ok(if bounds.width == bounds.height {
            self.trace_circle(bounds)
        } else {
            self.trace_oval(bounds)
        })
    }

    fn trace_circle(&mut self, bounds: Rect) -> Vec<Point> {
        let mut points = Vec::new();
        let mut angle: f64 = 0.;
        while angle < TAU {
            angle += (10. + self.random.next() * 10.) * PI / 180.;
            let reach = 1. + (self.random.next() - 0.5) / 8.;
            points.push(find_point(
                bounds,
                (angle.cos() * reach / 2., angle.sin() * reach / 2.),
            ));
        }
        points
    }

    fn trace_oval(&mut self, bounds: Rect) -> Vec<Point> {
        let mut points = Vec::new();
        let mut angle: f64 = 0.;
        while angle < TAU {
            angle += PI / 20.;
            let aside = (self.random.next() - 0.5) / 50.;
            points.push(find_point(
                bounds,
                (angle.cos() / 2. + aside, angle.sin() / 2. + aside),
            ));
        }
        points
    }

    /// `UPolygonHand`, `ULineHand` and `UPathHand`: ours are all paths. One that goes back to its start by itself before
    /// it closes was a path in the original, the others that close are polygons.
    fn trace_path(&mut self, path: &Path) -> Result<Path, RenderError> {
        if let Some(mut corners) =
            read_corners(&path.segments).filter(|corners| corners.first() != corners.last())
        {
            corners.extend(corners.first().copied());
            return Ok(Path::polygon(
                &self.trace_lines(&corners, SIDE)?,
                path.style.clone(),
            ));
        }
        if self.lines == Lines::Joined && is_open_arc(&path.segments) {
            return Ok(path.clone());
        }
        let is_single = matches!(path.segments[..], [Segment::MoveTo(_), Segment::LineTo(_)]);
        let is_line = self.lines == Lines::Separate || (is_single && self.lines == Lines::Joined);
        let mut segments = Vec::new();
        for (index, (from, to)) in list_ends(&path.segments).into_iter().enumerate() {
            if is_line {
                self.random = Random::new();
            }
            let rest = &path.segments[index..];
            segments.extend(self.trace_segment(
                rest,
                (from, to),
                if is_line { LINE } else { PATH_LINE },
            )?);
        }
        Ok(Path {
            segments,
            style: path.style.clone(),
        })
    }

    /// The first of the segments `rest`, which goes from `from` to `to`.
    fn trace_segment(
        &mut self,
        rest: &[Segment],
        (from, to): (Point, Point),
        variation: f64,
    ) -> Result<Vec<Segment>, RenderError> {
        let mut points = Vec::new();
        match rest {
            [
                Segment::CubicTo {
                    control1, control2, ..
                },
                after @ ..,
            ] => {
                let curve = Curve {
                    from,
                    control1: *control1,
                    control2: *control2,
                    to,
                };
                let goes_on = matches!(after, [Segment::CubicTo { .. }, ..]);
                match curve.is_arc() {
                    true if goes_on && self.lines == Lines::Path => {}
                    true => points.push(to),
                    false => self.trace_curve(&mut points, curve)?,
                }
            }
            [Segment::LineTo(_) | Segment::Close, ..] => {
                self.trace_line(&mut points, (from, to), variation)?
            }
            [Segment::MoveTo(_), ..] | [] => {}
        }
        // Where a path starts and closes stays as it is.
        let kept = rest
            .first()
            .filter(|segment| matches!(segment, Segment::MoveTo(_) | Segment::Close));
        Ok(points
            .into_iter()
            .map(Segment::LineTo)
            .chain(kept.copied())
            .collect())
    }
}

/// Whether the path is nothing but one arc, which was part of an ellipse in the original and stays as it is.
fn is_open_arc(segments: &[Segment]) -> bool {
    let [Segment::MoveTo(from), arcs @ ..] = segments else {
        return false;
    };
    let mut from = *from;
    let is_arc = |segment: &Segment| match *segment {
        Segment::CubicTo {
            control1,
            control2,
            to,
        } => {
            let curve = Curve {
                from: std::mem::replace(&mut from, to),
                control1,
                control2,
                to,
            };
            curve.is_arc()
        }
        _ => false,
    };
    !arcs.is_empty() && arcs.iter().all(is_arc)
}

/// Where every segment starts and ends.
pub(super) fn list_ends(segments: &[Segment]) -> Vec<(Point, Point)> {
    let (mut start, mut from) = (Point::default(), Point::default());
    let ends = segments.iter().map(|segment| {
        let to = match *segment {
            Segment::MoveTo(to) | Segment::LineTo(to) | Segment::CubicTo { to, .. } => to,
            Segment::Close => start,
        };
        if matches!(segment, Segment::MoveTo(_)) {
            start = to;
        }
        (std::mem::replace(&mut from, to), to)
    });
    ends.collect()
}

/// The corners of a rectangle; a round one has its middle and both ends.
fn list_corners(rect: &RectShape) -> Vec<Point> {
    let Rect {
        x,
        y,
        width,
        height,
    } = rect.bounds;
    let (rx, ry) = (rect.radius.min(width / 2.), rect.radius.min(height / 2.));
    let at = |dx: f64, dy: f64| Point {
        x: x + dx,
        y: y + dy,
    };
    if rx == 0. && ry == 0. {
        return vec![
            at(0., 0.),
            at(width, 0.),
            at(width, height),
            at(0., height),
            at(0., 0.),
        ];
    }
    let around =
        |(dx, dy): (f64, f64), angle: f64| at(dx + angle.cos() * rx, dy + angle.sin() * ry);
    let centres = [
        (width - rx, ry),
        (width - rx, height - ry),
        (rx, height - ry),
        (rx, ry),
    ];
    let sides = [
        at(width - rx, 0.),
        at(width, height - ry),
        at(rx, height),
        at(0., ry),
    ];
    let turns = centres
        .into_iter()
        .zip(sides)
        .enumerate()
        .flat_map(|(index, (centre, side))| {
            let start = (index as f64 - 1.) * FRAC_PI_2;
            [
                side,
                around(centre, start + FRAC_PI_2 / 2.),
                around(centre, start + FRAC_PI_2),
            ]
        });
    [at(rx, 0.)].into_iter().chain(turns).collect()
}

/// The point `x` widths and `y` heights from the middle.
fn find_point(bounds: Rect, (x, y): (f64, f64)) -> Point {
    Point {
        x: bounds.x + bounds.width / 2. + x * bounds.width,
        y: bounds.y + bounds.height / 2. + y * bounds.height,
    }
}

/// The corners of an outline of straight lines that closes or returns to its start.
fn read_corners(segments: &[Segment]) -> Option<Vec<Point>> {
    let (Segment::MoveTo(first), sides) = segments.split_first()? else {
        return None;
    };
    let sides = match sides {
        [sides @ .., Segment::Close] => sides,
        [.., Segment::LineTo(last)] if last == first => sides,
        _ => return None,
    };
    let side = |segment: &Segment| match segment {
        Segment::LineTo(to) => Some(*to),
        _ => None,
    };
    [Some(*first)]
        .into_iter()
        .chain(sides.iter().map(side))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{RenderOptions, scene::Style};

    fn trace(shape: &Shape) -> Vec<Point> {
        let mut budget = Budget::new(&RenderOptions::default());
        let mut hand = Hand {
            random: Random::new(),
            budget: &mut budget,
            lines: Lines::Joined,
        };
        let Shape::Path(path) = hand.trace(shape).unwrap() else {
            panic!("not a path");
        };
        path.segments
            .iter()
            .filter_map(|segment| match segment {
                Segment::MoveTo(to) | Segment::LineTo(to) => Some(*to),
                _ => None,
            })
            .collect()
    }

    fn assert_near(points: &[Point], expected: &[(f64, f64)]) {
        for (point, (x, y)) in points.iter().zip(expected) {
            assert!(
                (point.x - x).abs() < 6e-4 && (point.y - y).abs() < 6e-4,
                "{point:?} is not at {x}, {y}"
            );
        }
        assert!(points.len() >= expected.len());
    }

    #[test]
    fn should_draw_the_random_numbers_of_java() {
        // given
        let mut random = Random::new();
        // when
        let numbers = [random.next(), random.next(), random.next(), random.next()];
        // then
        let expected = [
            0.35987869081344237,
            0.7762135801574173,
            0.37114236308483994,
            0.23354702172509034,
        ];
        assert_eq!(numbers, expected);
    }

    #[test]
    fn should_trace_a_line_like_the_original() {
        // given
        let line = Path::polyline(
            &[Point::new(21.473, 44.068), Point::new(21.473, 93.774)],
            Style::default(),
        );
        // when
        let points = trace(&Shape::Path(line));
        // then
        let expected = [
            (21.473, 44.068),
            (21.753, 44.068),
            (20.921, 54.009),
            (21.731, 63.95),
            (22.006, 73.892),
        ];
        assert_near(&points, &expected);
        assert_eq!(points.last(), Some(&Point::new(21.473, 93.774)));
    }

    #[test]
    fn should_trace_a_rectangle_like_the_original() {
        // given
        let bounds = Rect::new(Point::new(17.973, 44.068), 8., 49.706);
        let rect = RectShape {
            bounds,
            radius: 0.,
            style: Style::default(),
        };
        // when
        let points = trace(&Shape::Rect(rect));
        // then
        let expected = [
            (17.973, 44.068),
            (17.973, 44.138),
            (19.573, 43.93),
            (21.173, 44.132),
            (22.773, 44.201),
        ];
        assert_near(&points, &expected);
    }

    #[test]
    fn should_stray_further_along_a_path_than_along_a_polygon() {
        // given
        let corners = [
            Point::new(0., 0.),
            Point::new(100., 0.),
            Point::new(100., 100.),
        ];
        let returning = [&corners[..], &corners[..1]].concat();
        // when
        let [polygon, path] = [&corners[..], &returning]
            .map(|points| trace(&Shape::Path(Path::polygon(points, Style::default()))));
        // then
        assert_eq!(polygon.len(), path.len());
        assert!((path[1].y / polygon[1].y - PATH_LINE / SIDE).abs() < 1e-9);
    }

    #[test]
    fn should_leave_points_that_are_the_same() {
        // given
        let dot = Path::polyline(&[Point::new(5., 5.), Point::new(5., 5.)], Style::default());
        // when
        let points = trace(&Shape::Path(dot));
        // then
        assert_eq!(points, [Point::new(5., 5.)]);
    }
}
