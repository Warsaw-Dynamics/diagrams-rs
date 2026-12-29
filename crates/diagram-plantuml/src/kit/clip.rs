//! Ends curves where the older dot in PlantUML does, whose answers are up to half a point off.
//! Follows PlantUML MIT jsondiagram.JsonCurve and pictures of PlantUML.
use crate::sketch::Point;

/// Which of the two points around a cut the curve ends at.
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Ending {
    Before,
    After,
}

/// The curves up to the first point where `is_kept` ends, seen from the last one.
pub(crate) fn cut_row(
    points: Vec<Point>,
    is_kept: impl Fn(Point) -> bool,
    ending: Ending,
) -> Option<Vec<Point>> {
    let mut points = points;
    while points.len() > 4 && !is_kept(points[points.len() - 4]) {
        points.truncate(points.len() - 3);
    }
    let start = points.len().checked_sub(4)?;
    let last = [
        points[start],
        points[start + 1],
        points[start + 2],
        points[start + 3],
    ];
    points.truncate(start);
    points.extend(cut_curve(last, is_kept, ending));
    Some(points)
}

/// The curve up to about where `is_kept` ends, found by halving until a step is no longer than half a point.
fn cut_curve(curve: [Point; 4], is_kept: impl Fn(Point) -> bool, ending: Ending) -> [Point; 4] {
    const CLOSE: f64 = 0.5;
    let (mut kept, mut lost) = (0., 1.);
    let mut best = None;
    let mut before = curve[3];
    loop {
        let middle = f64::midpoint(kept, lost);
        let part = split_curve(curve, middle);
        let end = part[3];
        let found = if is_kept(end) {
            Ending::Before
        } else {
            Ending::After
        };
        if found == ending {
            best = Some(part);
        }
        match found {
            Ending::Before => kept = middle,
            Ending::After => lost = middle,
        }
        let is_close = (end.x - before.x).abs() <= CLOSE && (end.y - before.y).abs() <= CLOSE;
        if is_close || (lost - kept).abs() < f64::EPSILON {
            return best.unwrap_or(part);
        }
        before = end;
    }
}

/// The curve from its start to `share` of its way.
fn split_curve([a, b, c, d]: [Point; 4], share: f64) -> [Point; 4] {
    let mix = |from: Point, to: Point| {
        Point::new(
            (1. - share) * from.x + share * to.x,
            (1. - share) * from.y + share * to.y,
        )
    };
    let (ab, bc, cd) = (mix(a, b), mix(b, c), mix(c, d));
    let (abc, bcd) = (mix(ab, bc), mix(bc, cd));
    [a, ab, abc, mix(abc, bcd)]
}
