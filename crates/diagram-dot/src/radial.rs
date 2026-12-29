//! Radial gradients, drawn as rings since scenes have only linear ones.

use crate::scene::{Color, Path, Point, Rect, Segment, Shape, Style};

const RINGS: usize = 24;
/// Radius of the outermost ring where the filled box has sides of 1; it reaches the corners.
const REACH: f64 = 0.75;
const RING_CORNERS: usize = 48;
const CURVE_STEPS: usize = 12;

/// A gradient from the first colour at a focus to the second one far outside.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Radial {
    pub(super) colors: [Color; 2],
    /// As parts of the filled box, from its upper left corner.
    pub(super) focus: Point,
}

impl Radial {
    /// Fills the area with the outline `segments`, which lies in `bounds`.
    pub(super) fn paint(&self, segments: &[Segment], bounds: Rect) -> Vec<Shape> {
        let area = flatten(segments);
        let ring = |index: usize| {
            let place = 1. - index as f64 / RINGS as f64;
            let part = clip(&area, &self.ring(bounds, place));
            let color = blend(self.colors, place);
            (part.len() > 2).then(|| Shape::Path(Path::polygon(&part, Style::filled(color))))
        };
        (0..RINGS).filter_map(ring).collect()
    }

    /// The corners of the ring that has the colour at `place` between the two.
    fn ring(&self, bounds: Rect, place: f64) -> Vec<Point> {
        let middle = |focus: f64| focus + (0.5 - focus) * place;
        let (x, y) = (middle(self.focus.x), middle(self.focus.y));
        let corner = |index: usize| {
            let turn = std::f64::consts::TAU * index as f64 / RING_CORNERS as f64;
            Point::new(
                bounds.x + bounds.width * (x + turn.cos() * place * REACH),
                bounds.y + bounds.height * (y + turn.sin() * place * REACH),
            )
        };
        (0..RING_CORNERS).map(corner).collect()
    }
}

fn blend([from, to]: [Color; 2], share: f64) -> Color {
    let mix = |from: u8, to: u8| {
        (f64::from(from) + (f64::from(to) - f64::from(from)) * share).round() as u8
    };
    Color {
        red: mix(from.red, to.red),
        green: mix(from.green, to.green),
        blue: mix(from.blue, to.blue),
        alpha: mix(from.alpha, to.alpha),
    }
}

/// The corners of an outline with straight steps in place of curves.
fn flatten(segments: &[Segment]) -> Vec<Point> {
    let mut corners: Vec<Point> = Vec::new();
    for segment in segments {
        match *segment {
            Segment::MoveTo(to) | Segment::LineTo(to) => corners.push(to),
            Segment::CubicTo {
                control1,
                control2,
                to,
            } => {
                let from = corners.last().copied().unwrap_or(to);
                let curve = [from, control1, control2, to];
                let at = |step: usize| point_on(curve, step as f64 / CURVE_STEPS as f64);
                corners.extend((1..=CURVE_STEPS).map(at));
            }
            Segment::Close => {}
        }
    }
    corners
}

fn point_on([from, control1, control2, to]: [Point; 4], t: f64) -> Point {
    let back = 1. - t;
    let shares = [
        back.powi(3),
        3. * back * back * t,
        3. * back * t * t,
        t.powi(3),
    ];
    let mix = |values: [f64; 4]| {
        values
            .iter()
            .zip(shares)
            .map(|(value, share)| value * share)
            .sum()
    };
    Point::new(
        mix([from.x, control1.x, control2.x, to.x]),
        mix([from.y, control1.y, control2.y, to.y]),
    )
}

/// The part of `area` inside the convex polygon `frame`, whose corners go clockwise on the screen.
fn clip(area: &[Point], frame: &[Point]) -> Vec<Point> {
    let sides = frame.iter().zip(frame.iter().cycle().skip(1));
    sides.fold(area.to_vec(), |left, (&from, &to)| {
        cut_beyond(&left, (from, to))
    })
}

/// Drops what lies left of the line; the method of Sutherland and Hodgman for one side.
fn cut_beyond(corners: &[Point], (from, to): (Point, Point)) -> Vec<Point> {
    let depth = |at: Point| (to.x - from.x) * (at.y - from.y) - (to.y - from.y) * (at.x - from.x);
    let mut kept = Vec::with_capacity(corners.len() + 1);
    for (&start, &end) in corners.iter().zip(corners.iter().cycle().skip(1)) {
        let (at_start, at_end) = (depth(start), depth(end));
        if at_start >= 0. {
            kept.push(start);
        }
        if (at_start >= 0.) != (at_end >= 0.) {
            let share = at_start / (at_start - at_end);
            kept.push(Point::new(
                start.x + (end.x - start.x) * share,
                start.y + (end.y - start.y) * share,
            ));
        }
    }
    kept
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_keep_rings_inside_the_outline() {
        // given
        let bounds = Rect::new(Point::new(0., 0.), 40., 20.);
        let radial = Radial {
            colors: [Color::WHITE, Color::BLACK],
            focus: Point::new(0.85, 0.15),
        };
        let corners = [(0., 0.), (40., 0.), (40., 20.), (0., 20.)].map(|(x, y)| Point::new(x, y));
        let outline = Path::polygon(&corners, Style::default());
        // when
        let rings = radial.paint(&outline.segments, bounds);
        // then
        let areas: Vec<Rect> = rings.iter().filter_map(Shape::bounds).collect();
        assert_eq!(areas[0], bounds);
        assert!(
            areas.iter().all(|area| area.union(bounds) == bounds),
            "{areas:?}"
        );
        let last = areas[areas.len() - 1];
        assert!(last.x > 30. && last.bottom() < 6., "{last:?}");
    }
}
