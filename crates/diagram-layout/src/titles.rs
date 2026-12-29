//! Finds places for the labels of frames where few edges run through them.

use crate::columns::Columns;
use crate::geometry::{Point, Rect};
use crate::graph::Side;
use crate::heights::Heights;
use crate::layers::{Chain, Layers};
use crate::orthogonal::chain_gates;
use crate::problem::{FrameLabel, LABEL_PADDING, Problem};

/// Space between a title and an edge beside it.
pub(crate) const TITLE_CLEARANCE: f64 = 4.0;
/// How far a title may move to get out of the way of one edge.
const CROSSING_COST: f64 = 80.0;

/// The titles where the labels ask for them, whatever runs there; empty for frames without one.
pub(crate) fn place_plainly(problem: &Problem, frames: &[Rect]) -> Vec<Rect> {
    let place =
        |(label, &frame): (Option<FrameLabel>, &Rect)| label.map(|label| label.place(frame));
    let labels = problem.frames.iter().map(|frame| frame.label);
    labels
        .zip(frames)
        .map(|pair| place(pair).unwrap_or_default())
        .collect()
}

/// The titles, moved along their side where that takes them out of the way of edges.
pub(crate) fn place_titles(
    problem: &Problem,
    (layers, columns, heights): (&Layers, &Columns, &Heights),
    frames: &[Rect],
) -> Vec<Rect> {
    let plain = place_plainly(problem, frames);
    let mut crossings: Vec<Vec<f64>> = vec![Vec::new(); frames.len()];
    for chain in &layers.chains {
        let route = trace(problem, chain, (layers, columns, heights));
        for (step, &vertex) in chain.vertices.iter().enumerate() {
            let rank = layers.vertices[vertex].rank;
            for frame in problem.lineage(layers.vertices[vertex].frame) {
                let leg = match problem.frames[frame].label.map(|label| label.side) {
                    Some(Side::North) if layers.spans[frame].0 == rank && step > 0 => step - 1,
                    Some(Side::South)
                        if layers.spans[frame].1 == rank && step + 1 < route.len() =>
                    {
                        step
                    }
                    _ => continue,
                };
                let at = cross(route[leg], route[leg + 1], plain[frame].centre().y);
                crossings[frame].push(at);
            }
        }
    }
    let titles = plain.into_iter().zip(frames).zip(crossings);
    titles
        .map(|((title, frame), crossings)| step_aside(title, frame, crossings))
        .collect()
}

/// The places a chain passes in its ranks.
fn trace(
    problem: &Problem,
    chain: &Chain,
    (layers, columns, heights): (&Layers, &Columns, &Heights),
) -> Vec<Point> {
    let (upper, lower) = chain_gates(problem, chain);
    let last = chain.vertices.len() - 1;
    let place = |(step, &vertex): (usize, &usize)| {
        let centre = Point::new(
            columns.xs[vertex],
            heights.bands[layers.vertices[vertex].rank].centre,
        );
        let shift = |is_end: bool, at: Point| if is_end { at } else { Point::default() };
        centre + shift(step == 0, upper.at) + shift(step == last, lower.at)
    };
    chain.vertices.iter().enumerate().map(place).collect()
}

/// Where the line between two points is at a height.
fn cross(from: Point, to: Point, y: f64) -> f64 {
    let share = (y - from.y) / (to.y - from.y).max(1e-6);
    from.towards(to, share.clamp(0.0, 1.0)).x
}

/// The title at the nearest place that few of the crossings go through.
fn step_aside(title: Rect, frame: &Rect, mut crossings: Vec<f64>) -> Rect {
    if crossings.is_empty() {
        return title;
    }
    crossings.sort_by(f64::total_cmp);
    let (first, last) = (
        frame.x + LABEL_PADDING,
        frame.right() - LABEL_PADDING - title.width,
    );
    let reach = title.width + TITLE_CLEARANCE;
    let count = |x: f64| {
        let before = crossings.partition_point(|&at| at <= x - TITLE_CLEARANCE);
        let through = crossings.partition_point(|&at| at < x + reach);
        through.saturating_sub(before)
    };
    let cost = |x: f64| count(x) as f64 * CROSSING_COST + (x - title.x).abs();
    let beside = crossings
        .iter()
        .flat_map(|&at| [at - reach, at + TITLE_CLEARANCE]);
    let places = beside
        .filter(|x| (first..=last).contains(x))
        .chain([title.x]);
    let x = places
        .min_by(|&a, &b| cost(a).total_cmp(&cost(b)))
        .unwrap_or(title.x);
    Rect { x, ..title }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_move_a_title_beside_the_edge_that_crosses_it() {
        // given
        let frame = Rect {
            x: 0.0,
            y: 0.0,
            width: 200.0,
            height: 50.0,
        };
        let title = Rect {
            x: 75.0,
            y: 4.0,
            width: 50.0,
            height: 14.0,
        };
        // when
        let moved = step_aside(title, &frame, vec![110.0]);
        // then
        assert_eq!(moved.right() + TITLE_CLEARANCE, 110.0);
    }

    #[test]
    fn should_keep_a_title_in_place_that_cannot_avoid_edges() {
        // given
        let frame = Rect {
            x: 0.0,
            y: 0.0,
            width: 60.0,
            height: 50.0,
        };
        let title = Rect {
            x: 5.0,
            y: 4.0,
            width: 50.0,
            height: 14.0,
        };
        // when
        let moved = step_aside(title, &frame, vec![30.0]);
        // then
        assert_eq!(moved, title);
    }
}
