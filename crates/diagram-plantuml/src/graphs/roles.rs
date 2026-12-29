//! Where the role at the end of a link goes when a text stands there already.
//! Follows PlantUML MIT RoleLabels. Copyright 2009-2024 Arnaud Roques.
use super::{route::Course, svek::plan::Size};
use crate::scene::{Point, Rect};

/// Between the role and the line.
const GAP: f64 = 2.;
/// A point of the line this far from its end shows the direction there.
const FAR: f64 = 15.;
const SEARCH_STEP: f64 = 2.;
const SEARCH_RANGE: f64 = 30.;

/// The line near the end the role belongs to.
struct Scene<'a> {
    role: Size,
    text: Rect,
    start: Point,
    /// Unit vector along the line.
    direction: Point,
    samples: &'a [Point],
    /// Areas to keep free.
    taken: Vec<Rect>,
}

/// The upper left corner of a role across the line from `text`, both at the start of `course`; elsewhere if one of
/// the elements `around` is there.
pub(super) fn find_place(role: Size, text: Rect, (course, around): (&Course, &[Rect])) -> Point {
    let start = course.start();
    let samples = course.sample();
    let towards = find_far_point(start, course.end(), &samples);
    let (x, y) = (towards.x - start.x, towards.y - start.y);
    if x.abs() + y.abs() < 0.001 {
        return Point::new(text.x, text.bottom());
    }
    let length = x.hypot(y);
    let scene = Scene {
        role,
        text,
        start,
        direction: Point::new(x / length, y / length),
        samples: &samples,
        taken: around.iter().copied().chain([text]).collect(),
    };
    let mirrored = scene.mirror();
    if scene.is_free(mirrored) {
        return mirrored;
    }
    scene.search().unwrap_or(mirrored)
}

fn find_far_point(start: Point, end: Point, samples: &[Point]) -> Point {
    let far = samples
        .iter()
        .map(|point| ((point.x - start.x).hypot(point.y - start.y), *point));
    let far = far.filter(|(distance, _)| *distance >= FAR);
    far.min_by(|a, b| a.0.total_cmp(&b.0))
        .map_or(end, |(_, point)| point)
}

impl Scene<'_> {
    /// The other side of the line, at the same height, or at the same place along a flat line.
    fn mirror(&self) -> Point {
        let text = self.text;
        let is_steep = self.direction.y.abs() >= self.direction.x.abs();
        if is_steep {
            let is_before = text.x + text.width / 2. < self.start.x;
            let beside = self
                .samples
                .iter()
                .filter(|point| is_within(point.y, text.y, self.role.height));
            let x = beside_line(
                self.start.x,
                beside.map(|point| point.x),
                (is_before, self.role.width),
            );
            return Point::new(x, text.y);
        }
        let is_before = text.y + text.height / 2. < self.start.y;
        let beside = self
            .samples
            .iter()
            .filter(|point| is_within(point.x, text.x, self.role.width));
        let y = beside_line(
            self.start.y,
            beside.map(|point| point.y),
            (is_before, self.role.height),
        );
        Point::new(text.x, y)
    }

    fn area_at(&self, corner: Point) -> Rect {
        Rect::new(corner, self.role.width, self.role.height)
    }

    fn is_free(&self, corner: Point) -> bool {
        let area = self.area_at(corner);
        let meets = |other: &Rect| {
            area.x < other.right()
                && area.right() > other.x
                && area.y < other.bottom()
                && area.bottom() > other.y
        };
        !self.taken.iter().any(meets)
    }

    fn is_off_line(&self, corner: Point) -> bool {
        let is_near = |point: &Point| {
            is_within(point.x, corner.x, self.role.width)
                && is_within(point.y, corner.y, self.role.height)
        };
        !self.samples.iter().any(is_near)
    }

    /// The free place closest to the mirror image of the text.
    fn search(&self) -> Option<Point> {
        let steps = |start: f64, size: f64| {
            let first = start - size - SEARCH_RANGE;
            let count = ((size + 2. * SEARCH_RANGE) / SEARCH_STEP).min(1000.) as usize;
            (0..=count).map(move |step| first + step as f64 * SEARCH_STEP)
        };
        let ideal = self.reflect_text();
        let corners = steps(self.start.x, self.role.width)
            .flat_map(|x| steps(self.start.y, self.role.height).map(move |y| Point::new(x, y)));
        let mut best: Option<(f64, Point)> = None;
        for corner in corners {
            let cost = self.cost(corner, ideal);
            let is_better = best.is_none_or(|(least, _)| cost < least);
            if is_better && self.is_free(corner) && self.is_off_line(corner) {
                best = Some((cost, corner));
            }
        }
        best.map(|(_, corner)| corner)
    }

    fn reflect_text(&self) -> Point {
        let (text, start, along) = (self.text, self.start, self.direction);
        let (x, y) = (text.x + text.width / 2., text.y + text.height / 2.);
        let reach = (x - start.x) * along.x + (y - start.y) * along.y;
        Point::new(
            2. * (start.x + along.x * reach) - x,
            2. * (start.y + along.y * reach) - y,
        )
    }

    /// Ways across the line count twice.
    fn cost(&self, corner: Point, ideal: Point) -> f64 {
        let x = corner.x + self.role.width / 2. - ideal.x;
        let y = corner.y + self.role.height / 2. - ideal.y;
        let along = self.direction;
        (x * along.x + y * along.y).abs() + 2. * (y * along.x - x * along.y).abs()
    }
}

fn is_within(value: f64, start: f64, size: f64) -> bool {
    (start - GAP..=start + size + GAP).contains(&value)
}

/// Off the line and all of its points on the way; after it, when the text is before it.
fn beside_line(line: f64, points: impl Iterator<Item = f64>, (is_after, size): (bool, f64)) -> f64 {
    if is_after {
        return points.fold(line, f64::max) + GAP;
    }
    points.fold(line, f64::min) - size - GAP
}
