//! Joins nodes that already have their places: straight edges, loops, and frames around the clusters.

use std::collections::BTreeMap;

use crate::LayoutError;
use crate::attach::{Heading, SelfLoop, Surroundings, is_loop};
use crate::curves::{Shape, reverse, round_corners, trim_start};
use crate::drawing::Path;
use crate::geometry::{Cubic, Point, Rect};
use crate::problem::{End, Link, Problem};
use crate::routes::{Drawn, fit_loop};
use crate::solve::{Placement, label_ends};
use crate::titles::place_plainly;
use crate::watch::Watch;

/// Distance between the middles of edges that join the same nodes.
const PARALLEL_STEP: f64 = 20.0;

pub(crate) fn join(
    problem: &Problem,
    centres: Vec<Point>,
    watch: Watch,
) -> Result<Placement, LayoutError> {
    let frames = enclose(problem, &centres);
    let joiner = Joiner {
        problem,
        centres: &centres,
        frames: &frames,
    };
    let bulges = find_bulges(problem);
    let headings = vec![Heading::Down; problem.links.len()];
    let loops = Surroundings::new(problem, &headings, &vec![false; problem.bodies.len()]).loops;
    let mut drawn: Vec<(usize, Drawn)> = Vec::with_capacity(problem.links.len());
    for (index, link) in problem.links.iter().enumerate() {
        if index.is_multiple_of(64) {
            watch.check()?;
        }
        if !is_loop(link) {
            drawn.push((index, joiner.draw_line(link, bulges[index])));
        }
    }
    drawn.extend(
        loops
            .iter()
            .map(|wrapped| (wrapped.link, joiner.draw_loop(wrapped))),
    );
    drawn.sort_by_key(|&(link, _)| link);
    let drawn = drawn.into_iter().map(|(_, drawn)| drawn).collect();
    let titles = place_plainly(problem, &frames);
    let edges = label_ends(problem, (&centres, &titles), drawn);
    Ok(Placement {
        centres,
        frames,
        titles,
        edges,
    })
}

struct Joiner<'a> {
    problem: &'a Problem,
    centres: &'a [Point],
    frames: &'a [Rect],
}

impl Joiner<'_> {
    fn shape(&self, body: usize) -> Shape<'_> {
        let own = &self.problem.bodies[body];
        Shape {
            centre: self.centres[body],
            half: own.half,
            outline: &own.outline,
        }
    }

    fn draw_line(&self, link: &Link, bulge: f64) -> Drawn {
        let place = |end: &End| self.centres[end.body] + end.anchor.offset();
        let line = Cubic::line(place(&link.tail), place(&link.head));
        let along = (line.to - line.from).unit().unwrap_or_default();
        // the same side for both directions of a pair
        let way = if link.tail.body < link.head.body {
            1.0
        } else {
            -1.0
        };
        let shift = Point::new(-along.y, along.x).scaled(bulge * way * 4.0 / 3.0);
        let bent = Cubic {
            control_1: line.control_1 + shift,
            control_2: line.control_2 + shift,
            ..line
        };
        let cut = self.trim(vec![bent], &link.tail);
        Drawn {
            path: Path::Curve(reverse(self.trim(reverse(cut), &link.head))),
            label: None,
        }
    }

    fn trim(&self, curves: Vec<Cubic>, end: &End) -> Vec<Cubic> {
        if let Some(frame) = end.clip.map(|frame| self.frames[frame]) {
            let shape = Shape {
                centre: frame.centre(),
                half: Point::new(frame.width / 2.0, frame.height / 2.0),
                outline: &crate::graph::Outline::Rectangle,
            };
            return trim_start(curves, &shape);
        }
        if end.anchor.side().is_some() {
            return curves;
        }
        trim_start(curves, &self.shape(end.body))
    }

    fn draw_loop(&self, wrapped: &SelfLoop) -> Drawn {
        let link = &self.problem.links[wrapped.link];
        let shape = self.shape(link.tail.body);
        let corners: Vec<Point> = wrapped
            .corners
            .iter()
            .map(|&at| shape.centre + at)
            .collect();
        Drawn {
            path: Path::Curve(fit_loop(
                round_corners(&corners, f64::INFINITY),
                (&shape, link),
            )),
            label: wrapped.label.map(|at| shape.centre + at),
        }
    }
}

/// Sideways offsets that keep edges between the same two nodes apart.
fn find_bulges(problem: &Problem) -> Vec<f64> {
    let mut groups: BTreeMap<(usize, usize), Vec<usize>> = BTreeMap::new();
    for (index, link) in problem.links.iter().enumerate() {
        let (tail, head) = (link.tail.body, link.head.body);
        groups
            .entry((tail.min(head), tail.max(head)))
            .or_default()
            .push(index);
    }
    let mut bulges = vec![0.0; problem.links.len()];
    for group in groups.values() {
        let middle = (group.len() - 1) as f64 / 2.0;
        for (place, &index) in group.iter().enumerate() {
            bulges[index] = (place as f64 - middle) * PARALLEL_STEP;
        }
    }
    bulges
}

/// The frames around the placed nodes, with room for margins and labels.
fn enclose(problem: &Problem, centres: &[Point]) -> Vec<Rect> {
    let depth = |frame: usize| problem.lineage(Some(frame)).count();
    let mut inside: Vec<Option<Rect>> = vec![None; problem.frames.len()];
    let grow = |known: &mut Option<Rect>, held: Rect| {
        *known = Some(known.map_or(held, |known| known.union(held)));
    };
    for (body, &centre) in problem.bodies.iter().zip(centres) {
        if let Some(frame) = body.frame {
            grow(&mut inside[frame], Rect::around(centre, body.half));
        }
    }
    let mut order: Vec<usize> = (0..problem.frames.len()).collect();
    order.sort_by_key(|&frame| std::cmp::Reverse(depth(frame)));
    let mut frames = vec![Rect::default(); problem.frames.len()];
    for index in order {
        let frame = &problem.frames[index];
        let held = inside[index].unwrap_or_default();
        let missing =
            (frame.least.x - held.width - frame.inset.left - frame.inset.right).max(0.0) / 2.0;
        frames[index] = Rect::from_corners(
            Point::new(
                held.x - frame.inset.left - missing,
                held.y - frame.inset.top,
            ),
            Point::new(
                held.right() + frame.inset.right + missing,
                held.bottom() + frame.inset.bottom,
            ),
        );
        if let Some(parent) = frame.parent {
            grow(&mut inside[parent], frames[index]);
        }
    }
    frames
}
