//! Small moves after the layout: boxes of qualifiers off each other, right-angled lines through their labels.
//! Follows PlantUML MIT LineOfSegments, Kal and DotStringFactory. Copyright 2009-2024 Arnaud Roques.
use super::route::Course;
use crate::scene::{Point, Rect};

/// How far each of these spans moves so that none overlaps another and their mean stays.
pub(super) fn spread(spans: &[(f64, f64)]) -> Vec<f64> {
    let mut order: Vec<usize> = (0..spans.len()).collect();
    let middle = |index: usize| (spans[index].0 + spans[index].1) / 2.;
    order.sort_by(|a, b| middle(*a).total_cmp(&middle(*b)));
    let half = |index: usize| (spans[index].1 - spans[index].0) / 2.;
    let mut moves = vec![0.; spans.len()];
    let mut pushed = 0.;
    for pair in order.windows(2) {
        let (left, right) = (pair[0], pair[1]);
        let left_middle = middle(left) + pushed;
        let distance = middle(right) + pushed - left_middle;
        pushed += (half(left) + half(right) - distance).max(0.);
        moves[right] = pushed;
    }
    let mean = moves.iter().sum::<f64>() / moves.len().max(1) as f64;
    moves.into_iter().map(|distance| distance - mean).collect()
}

/// Leads the lines before and after a label through its middle, if they miss each other there.
pub(super) fn align([before, after]: [&Course; 2], label: Rect) -> Option<[Course; 2]> {
    const ALIGNED: f64 = 5.;
    const FARTHEST: f64 = 30.;
    let (meeting, leaving) = (before.end(), after.start());
    let is_aligned = (meeting.x - leaving.x).abs() < ALIGNED;
    if is_aligned || (meeting.y - leaving.y).abs() > FARTHEST {
        return None;
    }
    let middle = label.x + label.width / 2.;
    Some([
        bend(
            (before.start(), Point::new(middle, meeting.y)),
            (meeting.x, meeting.y - BEND),
        )
        .unwrap_or_else(|| before.clone()),
        bend(
            (Point::new(middle, leaving.y), after.end()),
            (leaving.x, leaving.y + BEND),
        )
        .unwrap_or_else(|| after.clone()),
    ])
}

/// From a label to the bend of its line.
const BEND: f64 = 20.;

/// Down, across at `level` and down again; nothing if that is where the line went, with `missed` as its end
/// at the label.
fn bend((start, end): (Point, Point), (missed, level): (f64, f64)) -> Option<Course> {
    let is_straight = (start.x - end.x).abs() < 1.;
    if is_straight && ((missed - start.x).abs() < 1. || (missed - end.x).abs() < 1.) {
        return None;
    }
    let corners = [
        start,
        Point::new(start.x, level),
        Point::new(end.x, level),
        end,
    ];
    let pieces = corners
        .windows(2)
        .flat_map(|pair| [pair[0], pair[1], pair[1]]);
    Course::through(&[corners[0]].into_iter().chain(pieces).collect::<Vec<_>>())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_push_overlapping_spans_apart_around_their_mean() {
        // given
        let spans = [(20., 40.), (0., 30.), (100., 110.)];
        // when
        let moves = spread(&spans);
        // then
        assert_eq!(moves, [10. - 20. / 3., -20. / 3., 10. - 20. / 3.]);
    }

    #[test]
    fn should_lead_lines_through_the_middle_of_a_label() {
        // given
        let line = |points: [(f64, f64); 4]| {
            Course::through(&points.map(|(x, y)| Point::new(x, y))).unwrap()
        };
        let before = line([(10., 0.), (10., 0.), (10., 100.), (10., 100.)]);
        let after = line([(40., 120.), (40., 120.), (40., 200.), (40., 200.)]);
        // when
        let [before, after] =
            align([&before, &after], Rect::new(Point::new(0., 100.), 60., 20.)).unwrap();
        // then
        assert_eq!(
            (before.start(), before.end()),
            (Point::new(10., 0.), Point::new(30., 100.))
        );
        assert_eq!(
            (after.start(), after.end()),
            (Point::new(30., 120.), Point::new(40., 200.))
        );
    }
}
