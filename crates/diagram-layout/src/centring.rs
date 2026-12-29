//! Moves nodes to the middle above their children, or below their parents. Network simplex measures the length of
//! edges, for which any place between the outer children is as good as the middle one.

use std::ops::RangeInclusive;

use crate::layers::{Layers, VertexKind};

/// Heavier edges are meant to be straight and hold their nodes in place.
const LARGEST_WEIGHT: i64 = 3;

/// How far a node moves at most to make an edge vertical.
pub(crate) const SNAP_DISTANCE: f64 = 24.0;

/// Positions on a grid, with the range each node can move in while everything else stays.
pub(crate) trait Grid {
    fn position(&self, vertex: usize) -> i64;
    fn range(&self, vertex: usize) -> RangeInclusive<i64>;
    fn place(&mut self, vertex: usize, position: i64);
    /// A distance in steps of the grid.
    fn steps(&self, distance: f64) -> i64;
}

/// An edge seen from one of its ends.
#[derive(Clone, Copy)]
struct Pull {
    other: usize,
    /// Position relative to the other end at which the edge is vertical.
    shift: i64,
    weight: i64,
    /// Whether the other end is a node rather than a passing edge.
    is_node: bool,
}

/// The edges of every vertex to one of the neighbouring ranks.
struct Side(Vec<Vec<Pull>>);

struct Pulls {
    above: Side,
    below: Side,
}

/// Centres the nodes that `is_free` allows to move.
pub(crate) fn centre_nodes(layers: &Layers, is_free: &dyn Fn(usize) -> bool, grid: &mut dyn Grid) {
    let pulls = find_pulls(layers, grid);
    let mut order: Vec<usize> = (0..layers.vertices.len())
        .filter(|&vertex| layers.vertices[vertex].kind == VertexKind::Body && is_free(vertex))
        .collect();
    order.sort_by_key(|&vertex| layers.vertices[vertex].rank);
    for &vertex in &order {
        if let Some(position) = pulls.find_alignment(vertex, grid) {
            grid.place(vertex, position);
        }
    }
    let before: Vec<i64> = (0..layers.vertices.len())
        .map(|vertex| grid.position(vertex))
        .collect();
    for &vertex in order.iter().rev() {
        if let Some(position) = pulls
            .below
            .find_place(vertex, &pulls.above, (&before, grid))
        {
            grid.place(vertex, position);
        }
    }
    for &vertex in &order {
        // what the way up has aligned with a child stays there
        let is_settled =
            |pull: &Pull| grid.position(vertex) == grid.position(pull.other) + pull.shift;
        if pulls.below.0[vertex].iter().any(is_settled) {
            continue;
        }
        if let Some(position) = pulls
            .above
            .find_place(vertex, &pulls.below, (&before, grid))
        {
            grid.place(vertex, position);
        }
    }
}

impl Pulls {
    /// A place close by that makes more edges to nodes vertical without making the edges longer in sum.
    fn find_alignment(&self, vertex: usize, grid: &dyn Grid) -> Option<i64> {
        let pulls = || self.above.0[vertex].iter().chain(&self.below.0[vertex]);
        let wish = |pull: &Pull| grid.position(pull.other) + pull.shift;
        let length =
            |pull: &Pull, at: i64| i128::from(pull.weight) * i128::from((at - wish(pull)).abs());
        let cost = |at: i64| pulls().map(|pull| length(pull, at)).sum::<i128>();
        let tilted = |at: i64| {
            pulls()
                .filter(|pull| pull.is_node && wish(pull) != at)
                .count()
        };
        let own = grid.position(vertex);
        let (range, reach) = (grid.range(vertex), grid.steps(SNAP_DISTANCE));
        let places = pulls()
            .map(wish)
            .filter(|at| range.contains(at) && (at - own).abs() <= reach);
        let best = places.min_by_key(|&at| (cost(at), tilted(at), at))?;
        ((cost(best), tilted(best)) < (cost(own), tilted(own))).then_some(best)
    }
}

fn find_pulls(layers: &Layers, grid: &dyn Grid) -> Pulls {
    let mut above = vec![Vec::new(); layers.vertices.len()];
    let mut below = above.clone();
    for segment in layers.segments.iter().filter(|segment| segment.weight > 0) {
        let shift = grid.steps(segment.lower_offset - segment.upper_offset);
        let pull = |other: usize, shift: i64| Pull {
            other,
            shift,
            weight: segment.weight,
            is_node: layers.vertices[other].kind == VertexKind::Body,
        };
        below[segment.upper].push(pull(segment.lower, shift));
        above[segment.lower].push(pull(segment.upper, -shift));
    }
    Pulls {
        above: Side(above),
        below: Side(below),
    }
}

impl Side {
    /// The middle of the neighbours on this side, for a vertex that nothing on the far side holds. A vertex with one
    /// neighbour follows it if the two were aligned.
    fn find_place(
        &self,
        vertex: usize,
        far: &Self,
        (before, grid): (&[i64], &dyn Grid),
    ) -> Option<i64> {
        let near = &self.0[vertex];
        let is_held = match near[..] {
            [] => true,
            [only] => far.0[vertex].len() > 1 || before[vertex] != before[only.other] + only.shift,
            _ => {
                !self.is_family(near, far)
                    || far.0[vertex]
                        .iter()
                        .any(|pull| pull.weight > LARGEST_WEIGHT)
            }
        };
        let range = grid.range(vertex);
        if is_held || far.0[vertex].len() > 1 || range.is_empty() {
            return None;
        }
        let wishes = near
            .iter()
            .map(|pull| grid.position(pull.other) + pull.shift);
        let (least, most) = (wishes.clone().min()?, wishes.max()?);
        Some(i64::midpoint(least, most).clamp(*range.start(), *range.end()))
    }

    /// Whether the neighbours are nodes that have no other edges towards the vertex's rank.
    fn is_family(&self, near: &[Pull], far: &Self) -> bool {
        near.iter()
            .all(|pull| pull.is_node && far.0[pull.other].len() == 1)
    }
}
