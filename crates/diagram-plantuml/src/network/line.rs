//! A link that jumps over the networks in its way.
//! Translated from PlantUML MIT nwdiag/VerticalLine. Copyright 2009-2024 Arnaud Roques.
use crate::{scene::Segment, sketch::Point};

/// How far before a network the jump begins, and how far behind it the line goes on.
const BEFORE: f64 = 3.;
const BEHIND: f64 = 9.;
const RADIUS: f64 = 6.;

/// The line at `x` between two heights; `crossed` holds the networks from top to bottom.
pub(super) fn trace(x: f64, (from, to): (f64, f64), crossed: &[f64]) -> Vec<Segment> {
    let (top, bottom) = (from.min(to), from.max(to));
    let mut segments = vec![Segment::MoveTo(Point::new(x, top))];
    for step in crossed.iter().copied().filter(|step| *step >= top) {
        if step >= bottom {
            let end = if step == bottom {
                bottom
            } else {
                bottom.min(step - BEFORE)
            };
            segments.push(Segment::LineTo(Point::new(x, end)));
            return segments;
        }
        segments.push(Segment::LineTo(Point::new(x, step - BEFORE)));
        segments.extend(jump(Point::new(x, step - BEFORE + RADIUS)));
        if step + BEHIND >= bottom {
            return segments;
        }
    }
    segments.push(Segment::LineTo(Point::new(x, bottom)));
    segments
}

/// From the top of a circle over its right side to its bottom.
fn jump(centre: Point) -> [Segment; 2] {
    let reach = 0.5523 * RADIUS;
    let right = centre.x + RADIUS;
    let (top, bottom) = (centre.y - RADIUS, centre.y + RADIUS);
    [
        Segment::CubicTo {
            control1: Point::new(centre.x + reach, top),
            control2: Point::new(right, centre.y - reach),
            to: Point::new(right, centre.y),
        },
        Segment::CubicTo {
            control1: Point::new(right, centre.y + reach),
            control2: Point::new(centre.x + reach, bottom),
            to: Point::new(centre.x, bottom),
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn list_stops(segments: &[Segment]) -> Vec<f64> {
        let stops = segments.iter().filter_map(|segment| match segment {
            Segment::MoveTo(point) | Segment::LineTo(point) => Some(point.y),
            _ => None,
        });
        stops.collect()
    }

    #[test]
    fn should_jump_only_over_networks_between_its_ends() {
        // given
        let crossed = [0., 50., 100., 150.];
        // when
        let line = trace(7., (100., 5.), &crossed);
        // then
        assert_eq!(list_stops(&line), [5., 47., 100.]);
        assert_eq!(line.len(), 5);
    }

    #[test]
    fn should_stop_before_a_network_just_behind_its_end() {
        // when
        let line = trace(0., (0., 10.), &[12.]);
        // then
        assert_eq!(list_stops(&line), [0., 9.]);
    }
}
