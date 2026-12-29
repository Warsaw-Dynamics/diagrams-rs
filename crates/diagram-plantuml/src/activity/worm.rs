//! The points of an arrow, and how two arrows that meet become one.
//! Translated from PlantUML MIT activitydiagram3/ftile/Worm, WormMutation. Copyright 2009-2024 Arnaud Roques.
use crate::scene::Point;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Direction {
    Right,
    Left,
    Down,
    Up,
}

use Direction::{Down, Left, Right, Up};

impl Direction {
    /// `None` between points at the same place; a slanted line counts as the longer of its two ways.
    pub fn between(from: Point, to: Point) -> Option<Self> {
        const NOTHING: f64 = 1e-6;
        let (dx, dy) = (to.x - from.x, to.y - from.y);
        if dx.abs() < NOTHING && dy.abs() < NOTHING {
            return None;
        }
        Some(match (dx.abs() > dy.abs(), dx > 0., dy > 0.) {
            (true, true, _) => Right,
            (true, false, _) => Left,
            (false, _, true) => Down,
            (false, _, false) => Up,
        })
    }

    fn inverse(self) -> Self {
        match self {
            Right => Left,
            Left => Right,
            Down => Up,
            Up => Down,
        }
    }
}

/// Which arrows may become one: the larger of two counts.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Merge {
    Full,
    Limited,
    Never,
}

pub(super) fn is_same(one: Point, other: Point) -> bool {
    (one.x - other.x).hypot(one.y - other.y) < 0.001
}

pub(super) fn list_directions(points: &[Point]) -> Vec<Direction> {
    points
        .windows(2)
        .filter_map(|ends| Direction::between(ends[0], ends[1]))
        .collect()
}

/// The points without repetitions of the one before.
pub(super) fn join_points(points: impl IntoIterator<Item = Point>) -> Vec<Point> {
    let mut joined: Vec<Point> = Vec::new();
    for point in points {
        if joined.last() != Some(&point) {
            joined.push(point);
        }
    }
    joined
}

/// Takes detours out until none is left; each step removes a point.
pub(super) fn straighten(mut points: Vec<Point>, merge: Merge) -> Vec<Point> {
    while drop_needless(&mut points)
        || cut_loops(&mut points)
        || cut_last_detour(&mut points)
        || drop_reversal(&mut points)
        || cut_first_detour(&mut points)
        || (merge == Merge::Full && cut_stairs(&mut points))
    {}
    points
}

fn direction_at(points: &[Point], index: usize) -> Option<Direction> {
    Direction::between(*points.get(index)?, *points.get(index + 1)?)
}

fn has_pattern(points: &[Point], at: usize, pattern: [Direction; 4]) -> bool {
    pattern
        .iter()
        .enumerate()
        .all(|(index, way)| direction_at(points, at + index) == Some(*way))
}

fn drop_needless(points: &mut Vec<Point>) -> bool {
    let ways = points.len().saturating_sub(1);
    if let Some(index) = (0..ways).find(|index| direction_at(points, *index).is_none()) {
        points.remove(index);
        return true;
    }
    let turns = ways.saturating_sub(1);
    let same =
        (0..turns).find(|index| direction_at(points, *index) == direction_at(points, index + 1));
    if let Some(index) = same {
        points.remove(index + 1);
    }
    same.is_some()
}

/// Which corner takes the place of three.
#[derive(Clone, Copy)]
enum Corner {
    DownFirst,
    AcrossFirst,
}

fn cut(points: &mut Vec<Point>, at: usize, corner: Corner) {
    let (first, last) = (points[at + 1], points[at + 3]);
    let point = match corner {
        Corner::DownFirst => Point::new(first.x, last.y),
        Corner::AcrossFirst => Point::new(last.x, first.y),
    };
    points.splice(at + 1..=at + 3, [point]);
}

fn cut_any(
    points: &mut Vec<Point>,
    (patterns, corner): ([[Direction; 4]; 2], Corner),
    rest: usize,
) -> bool {
    let places = points.len().saturating_sub(rest);
    let found = (0..places).find(|at| {
        patterns
            .iter()
            .any(|pattern| has_pattern(points, *at, *pattern))
    });
    if let Some(at) = found {
        cut(points, at, corner);
    }
    found.is_some()
}

fn cut_loops(points: &mut Vec<Point>) -> bool {
    cut_any(
        points,
        (
            [[Down, Left, Down, Right], [Down, Right, Down, Left]],
            Corner::DownFirst,
        ),
        5,
    ) || cut_any(
        points,
        (
            [[Right, Down, Right, Up], [Left, Down, Left, Up]],
            Corner::AcrossFirst,
        ),
        5,
    ) || cut_any(
        points,
        (
            [[Down, Right, Down, Right], [Down, Left, Down, Left]],
            Corner::DownFirst,
        ),
        4,
    )
}

fn cut_stairs(points: &mut Vec<Point>) -> bool {
    cut_any(
        points,
        (
            [[Left, Down, Left, Down], [Right, Down, Right, Down]],
            Corner::AcrossFirst,
        ),
        4,
    )
}

fn cut_last_detour(points: &mut Vec<Point>) -> bool {
    let Some(at) = points.len().checked_sub(5) else {
        return false;
    };
    let (turn, end) = (points[at + 1].x, points[at + 4].x);
    let is_detour = has_pattern(points, at, [Down, Left, Down, Right]) && end > turn
        || has_pattern(points, at, [Down, Right, Down, Left]) && end + 4. < turn;
    if is_detour {
        cut(points, at, Corner::DownFirst);
    }
    is_detour
}

fn drop_reversal(points: &mut Vec<Point>) -> bool {
    let turns = points.len().saturating_sub(2);
    let found = (0..turns).find(|index| {
        let back = direction_at(points, index + 1).map(Direction::inverse);
        direction_at(points, *index) == back
    });
    if let Some(index) = found {
        points.remove(index + 1);
    }
    found.is_some()
}

fn cut_first_detour(points: &mut Vec<Point>) -> bool {
    let is_detour = points.len() > 4
        && has_pattern(points, 0, [Right, Down, Left, Down])
        && points[3].x > points[0].x;
    if is_detour {
        let corner = Point::new(points[3].x, points[0].y);
        points.splice(1..=2, [corner]);
    }
    is_detour
}

/// How each point of an arrow moves to get the next of several beside each other.
pub(super) struct Shift {
    steps: Vec<Point>,
}

impl Shift {
    pub fn new(points: &[Point], delta: f64) -> Self {
        let ways = list_directions(points);
        let mut steps: Vec<Point> = Vec::new();
        if let [way] = ways[..] {
            let step = match way {
                Down | Up => Point::new(delta, 0.),
                Left | Right => Point::new(0., delta),
            };
            steps = vec![step, step];
        }
        for pair in ways.windows(2) {
            let corner = shift_corner((pair[0], pair[1]), delta);
            if steps.is_empty() {
                steps.extend(corner);
                continue;
            }
            steps.pop();
            let turned = steps
                .last()
                .is_some_and(|last| last.x != corner[0].x && last.y != corner[0].y);
            let sign = if turned { -1. } else { 1. };
            steps.extend(
                corner[1..]
                    .iter()
                    .map(|step| Point::new(step.x * sign, step.y * sign)),
            );
        }
        Self { steps }
    }

    pub fn is_leftward(&self) -> bool {
        self.steps.first().is_some_and(|step| step.x < 0.)
    }

    /// How far the text beside `count` arrows moves.
    pub fn find_text_offset(&self, count: usize) -> f64 {
        let widest = self
            .steps
            .iter()
            .map(|step| step.x)
            .fold(
                0.,
                |widest: f64, x| {
                    if x.abs() > widest.abs() { x } else { widest }
                },
            );
        widest * (count as f64 - 1.)
    }

    pub fn apply(&self, points: &[Point]) -> Vec<Point> {
        let steps = self
            .steps
            .iter()
            .copied()
            .chain(std::iter::repeat(Point::new(0., 0.)));
        join_points(
            points
                .iter()
                .zip(steps)
                .map(|(point, step)| point.translated(step)),
        )
    }

    /// The first of `count` arrows whose middle is `points`.
    pub fn start(&self, points: &[Point], count: usize) -> Vec<Point> {
        let back = -(count as f64 - 1.) / 2.;
        let scaled = |step: &Point| Point::new(step.x * back, step.y * back);
        let mut moved = points.to_vec();
        if let Some(first) = self.steps.first() {
            move_first(&mut moved, scaled(first));
        }
        if let (true, Some(last)) = (self.steps.len() > 2, self.steps.last()) {
            moved.reverse();
            move_first(&mut moved, scaled(last));
            moved.reverse();
        }
        moved
    }
}

fn shift_corner(ways: (Direction, Direction), delta: f64) -> [Point; 3] {
    let steps = match ways {
        (Right, Down) => [(0., -1.), (1., -1.), (1., 0.)],
        (Right, Up) => [(0., 1.), (1., 1.), (1., 0.)],
        (Left, Down) => [(0., -1.), (-1., -1.), (-1., 0.)],
        (Down, Left) => [(1., 0.), (1., 1.), (0., 1.)],
        (Down, Right) => [(-1., 0.), (-1., 1.), (0., 1.)],
        (Up, Left) => [(1., 0.), (1., -1.), (0., -1.)],
        (Up, Right) => [(-1., 0.), (-1., -1.), (0., -1.)],
        (Down | Up, Down | Up) => [(1., 0.); 3],
        (Left | Right, _) => [(0., 1.); 3],
    };
    steps.map(|(x, y)| Point::new(x * delta, y * delta))
}

/// The second point follows as far as the line between them stays straight.
fn move_first(points: &mut [Point], by: Point) {
    let [first, second, ..] = points else {
        return;
    };
    if by.x != 0. && first.x == second.x {
        second.x += by.x;
    }
    if by.y != 0. && first.y == second.y {
        second.y += by.y;
    }
    *first = first.translated(by);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn points(places: &[(f64, f64)]) -> Vec<Point> {
        places.iter().map(|(x, y)| Point::new(*x, *y)).collect()
    }

    #[test]
    fn should_take_stairs_out_only_of_fully_merged_arrows() {
        // given
        let stairs = points(&[(0., 0.), (10., 0.), (10., 10.), (20., 10.), (20., 20.)]);
        // when
        let full = straighten(stairs.clone(), Merge::Full);
        let limited = straighten(stairs.clone(), Merge::Limited);
        // then
        assert_eq!(full, points(&[(0., 0.), (20., 0.), (20., 20.)]));
        assert_eq!(limited, stairs);
    }

    #[test]
    fn should_move_corners_of_neighbours_outwards() {
        // given
        let corner = points(&[(0., 0.), (10., 0.), (10., 10.)]);
        // when
        let shift = Shift::new(&corner, 2.);
        // then
        assert_eq!(
            shift.apply(&corner),
            points(&[(0., -2.), (12., -2.), (12., 10.)])
        );
        assert!(!shift.is_leftward());
    }
}
