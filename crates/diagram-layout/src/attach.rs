//! How routes leave and enter nodes: the way from a port to where the run between the ranks starts, and self loops.

use crate::axes::normal;
use crate::curves::Shape;
use crate::geometry::Point;
use crate::graph::Side;
use crate::problem::{Anchor, Body, End, Insets, Link, Problem};

/// Length of the straight piece out of a side that faces away from the other end.
const STUB: f64 = 10.0;
/// Distance between nested self loops.
const LOOP_STEP: f64 = 12.0;
const FIRST_LOOP: f64 = 18.0;
const LABEL_GAP: f64 = 4.0;
/// Between a label and the edge below it.
const LABEL_RISE: f64 = 2.0;
/// How far the sides of a loop that starts and ends in one port are from its middle.
const LOOP_WIDTH: f64 = 7.0;

/// Whether the other end of an edge lies in a lower or in a higher rank.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Heading {
    Down,
    Up,
}

/// Where the run between the ranks starts. All points are offsets from the node's centre.
#[derive(Clone, Debug)]
pub(crate) struct Gate {
    pub(crate) at: Point,
    /// The way from the port to `at`; empty when the run starts right at the port or the aim.
    pub(crate) lead: Vec<Point>,
    /// The way the run sets off; `None` leaves it to the run.
    pub(crate) direction: Option<Point>,
}

pub(crate) fn find_gate(body: &Body, (anchor, heading): (Anchor, Heading)) -> Gate {
    let free = |at: Point| Gate {
        at,
        lead: Vec::new(),
        direction: None,
    };
    let (at, side) = match (anchor, heading) {
        (Anchor::Aim(at), _) => return free(at),
        (Anchor::Level(at), Heading::Down) => return free(leave(body, (at, body.half.y))),
        (Anchor::Level(at), Heading::Up) => return free(leave(body, (at, -body.half.y))),
        (Anchor::Exact { at, side }, _) => (at, side),
    };
    let forward = match heading {
        Heading::Down => Side::South,
        Heading::Up => Side::North,
    };
    if side == forward {
        return Gate {
            at,
            lead: Vec::new(),
            direction: Some(normal(side)),
        };
    }
    let out = normal(side);
    if matches!(side, Side::East | Side::West) {
        return Gate {
            at: at + out.scaled(STUB),
            lead: vec![at],
            direction: Some(out),
        };
    }
    let turn = at + out.scaled(STUB);
    let aside = (body.half.x + STUB).copysign(at.x);
    let lead = vec![at, turn, Point::new(aside, turn.y)];
    Gate {
        at: Point::new(aside, 0.0),
        lead,
        direction: Some(normal(forward)),
    }
}

/// Where the way straight up or down from `at` to the height `end` leaves the outline.
fn leave(body: &Body, (at, end): (Point, f64)) -> Point {
    let shape = Shape {
        centre: Point::default(),
        half: body.half,
        outline: &body.outline,
    };
    if shape.contains(Point::new(at.x, end)) {
        return Point::new(at.x, end);
    }
    let (inside, _) = (0..40).fold((at.y, end), |(inside, outside), _| {
        let middle = f64::midpoint(inside, outside);
        match shape.contains(Point::new(at.x, middle)) {
            true => (middle, outside),
            false => (inside, middle),
        }
    });
    Point::new(at.x, inside)
}

/// A self loop: it leaves one side, runs around the node at a distance and enters another side.
#[derive(Clone, Debug)]
pub(crate) struct SelfLoop {
    pub(crate) link: usize,
    /// From the tail's end to the head's, as offsets from the centre.
    pub(crate) corners: Vec<Point>,
    /// Centre of the label.
    pub(crate) label: Option<Point>,
}

pub(crate) fn is_loop(link: &Link) -> bool {
    link.tail.body == link.head.body
}

/// Self loops and the room every node needs around its centre for them and for its ports.
pub(crate) struct Surroundings {
    pub(crate) loops: Vec<SelfLoop>,
    pub(crate) extents: Vec<Insets>,
}

impl Surroundings {
    /// `is_passed` tells of each node whether a straight edge may leave the middle of its side.
    pub(crate) fn new(problem: &Problem, headings: &[Heading], is_passed: &[bool]) -> Self {
        let mut extents: Vec<Insets> = problem.bodies.iter().map(|body| even(body.half)).collect();
        for (link, &heading) in problem.links.iter().zip(headings) {
            if is_loop(link) {
                continue;
            }
            let ends = [(&link.tail, heading), (&link.head, opposite(heading))];
            for (end, heading) in ends {
                let gate = find_gate(&problem.bodies[end.body], (end.anchor, heading));
                let reach = gate
                    .lead
                    .iter()
                    .chain(gate.direction.is_some().then_some(&gate.at));
                extents[end.body] =
                    reach.fold(extents[end.body], |extent, &point| extent.around(point));
            }
        }
        let mut loops = Vec::new();
        for (index, link) in problem
            .links
            .iter()
            .enumerate()
            .filter(|(_, link)| is_loop(link))
        {
            let node = link.tail.body;
            let place = match is_passed[node] {
                true => LabelPlace::Above,
                false => LabelPlace::Beside,
            };
            let (drawn, extent) =
                wrap((&problem.bodies[node], place), (index, link), extents[node]);
            extents[node] = extent;
            loops.push(drawn);
        }
        Self { loops, extents }
    }
}

pub(crate) fn opposite(heading: Heading) -> Heading {
    match heading {
        Heading::Down => Heading::Up,
        Heading::Up => Heading::Down,
    }
}

fn even(half: Point) -> Insets {
    Insets {
        left: half.x,
        right: half.x,
        top: half.y,
        bottom: half.y,
    }
}

impl Insets {
    /// Grown to hold `point`.
    fn around(self, point: Point) -> Self {
        Self {
            left: self.left.max(-point.x),
            right: self.right.max(point.x),
            top: self.top.max(-point.y),
            bottom: self.bottom.max(point.y),
        }
    }

    /// The coordinate of a side.
    fn edge(self, side: Side) -> f64 {
        match side {
            Side::North => -self.top,
            Side::East => self.right,
            Side::South => self.bottom,
            Side::West => -self.left,
        }
    }
}

/// Where the label of a loop at the right or left side lies.
#[derive(Clone, Copy, Debug, PartialEq)]
enum LabelPlace {
    Beside,
    /// Beside, but above an edge that leaves the middle of the side.
    Above,
}

/// Draws one loop outside `extent` and returns the extent grown by it.
fn wrap(
    (body, place): (&Body, LabelPlace),
    (index, link): (usize, &Link),
    extent: Insets,
) -> (SelfLoop, Insets) {
    let (from, to) = (
        loop_end(body, &link.tail, -1.0),
        loop_end(body, &link.head, 1.0),
    );
    let step = |side: Side| {
        let is_first = (extent.edge(side).abs() - even(body.half).edge(side).abs()).abs() < 1e-9;
        extent.edge(side) + if is_first { FIRST_LOOP } else { LOOP_STEP } * sign(side)
    };
    let sides = sides_between(from.1, to.1);
    let mut corners = vec![from.0, onto(from.0, from.1, step(from.1))];
    corners.extend(sides.windows(2).map(|pair| {
        onto(
            onto(Point::default(), pair[0], step(pair[0])),
            pair[1],
            step(pair[1]),
        )
    }));
    corners.extend([onto(to.0, to.1, step(to.1)), to.0]);
    if from.1 == to.1 && (from.0 - to.0).length() < 0.1 {
        corners = open_loop(from, step(from.1));
    }
    let widened = corners
        .iter()
        .fold(extent, |extent, &corner| extent.around(corner));
    // the label sits outside the middle side
    let side = sides[sides.len() / 2];
    let label = link.label.map(|size| {
        let half = size.scaled(0.5);
        let reach = normal(side);
        let away = (reach.x * half.x + reach.y * half.y).abs() + LABEL_GAP;
        let is_raised = place == LabelPlace::Above && reach.y == 0.0;
        let level = if is_raised { -half.y - LABEL_RISE } else { 0.0 };
        (
            onto(Point::new(0.0, level), side, step(side) + away * sign(side)),
            half,
        )
    });
    let grown = label.map_or(widened, |(at, half)| {
        widened.around(at - half).around(at + half)
    });
    (
        SelfLoop {
            link: index,
            corners,
            label: label.map(|(at, _)| at),
        },
        grown,
    )
}

/// A drop that starts and ends in one port and reaches out to a coordinate along the side's normal.
fn open_loop((port, side): (Point, Side), reach: f64) -> Vec<Point> {
    let out = normal(side);
    let aside = Point::new(-out.y, out.x).scaled(LOOP_WIDTH);
    let near = port + (onto(port, side, reach) - port).scaled(0.5);
    let far = onto(port, side, reach);
    vec![
        port,
        near - aside,
        far - aside.scaled(0.5),
        far + aside.scaled(0.5),
        near + aside,
        port,
    ]
}

/// Where a loop meets the node: at its port, or on the right side, a bit above or below the middle.
fn loop_end(body: &Body, end: &End, shift: f64) -> (Point, Side) {
    match end.anchor {
        Anchor::Exact { at, side } => (at, side),
        Anchor::Aim(aim) | Anchor::Level(aim) => {
            // stays off the tips of outlines that end in one
            let reach = body.half.y * 0.8;
            let y = (aim.y + shift * (body.half.y * 0.5).min(12.0)).clamp(-reach, reach);
            (Point::new(body.half.x, y), Side::East)
        }
    }
}

fn sign(side: Side) -> f64 {
    let out = normal(side);
    out.x + out.y
}

/// `point` moved to a coordinate along the side's normal.
fn onto(point: Point, side: Side, coordinate: f64) -> Point {
    match side {
        Side::North | Side::South => Point::new(point.x, coordinate),
        Side::East | Side::West => Point::new(coordinate, point.y),
    }
}

/// The sides a loop passes, both ends included, the shorter way round.
fn sides_between(from: Side, to: Side) -> Vec<Side> {
    const CLOCKWISE: [Side; 4] = [Side::North, Side::East, Side::South, Side::West];
    let place = |side: Side| {
        CLOCKWISE
            .iter()
            .position(|&other| other == side)
            .unwrap_or(0)
    };
    let (start, turns) = (place(from), (place(to) + 4 - place(from)) % 4);
    if turns == 3 {
        return vec![from, to];
    }
    (0..=turns)
        .map(|turn| CLOCKWISE[(start + turn) % 4])
        .collect()
}
