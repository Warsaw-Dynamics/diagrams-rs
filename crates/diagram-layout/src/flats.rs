//! Edges between nodes of one rank: straight between neighbours, otherwise an arc above or below the rank.

use std::collections::BTreeMap;

use crate::geometry::Point;
use crate::graph::Side;
use crate::layers::{Layers, VertexKind};
use crate::ordering::Order;
use crate::problem::{Anchor, Link, Problem};

/// Distance between a rank's nodes and the first arc, and between arcs.
const ARC_STEP: f64 = 10.0;
const LABEL_GAP: f64 = 3.0;
/// Space at both ends of a label between two neighbours.
const LABEL_MARGIN: f64 = 12.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum FlatShape {
    /// Straight, or bent by this much at its middle to stay apart from parallel edges.
    Direct {
        bend: f64,
    },
    Above,
    Below,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Flat {
    pub(crate) link: usize,
    pub(crate) rank: usize,
    pub(crate) shape: FlatShape,
    /// Left and right node.
    pub(crate) ends: (usize, usize),
}

impl Flat {
    fn is_direct(&self) -> bool {
        matches!(self.shape, FlatShape::Direct { .. })
    }
}

pub(crate) fn shape_flats(problem: &Problem, layers: &Layers, order: &Order) -> Vec<Flat> {
    let mut flats: Vec<Flat> = Vec::new();
    for &link in &layers.flats {
        let (tail, head) = (problem.links[link].tail.body, problem.links[link].head.body);
        let ends = if order.place[tail] < order.place[head] {
            (tail, head)
        } else {
            (head, tail)
        };
        let rank = layers.vertices[tail].rank;
        let between = &order.ranks[rank][order.place[ends.0] + 1..order.place[ends.1]];
        let is_clear = between.iter().all(|&vertex| {
            matches!(
                layers.vertices[vertex].kind,
                VertexKind::Bend | VertexKind::Filler
            )
        });
        let shape = choose_shape(
            (&problem.links[link], ends),
            is_clear.then_some(FlatShape::Direct { bend: 0.0 }),
        );
        flats.push(Flat {
            link,
            rank,
            shape,
            ends,
        });
    }
    spread_parallels(problem, flats)
}

fn choose_shape(
    (link, (left, _)): (&Link, (usize, usize)),
    direct: Option<FlatShape>,
) -> FlatShape {
    let faces = |anchor: Anchor, inner: Side| anchor.side().is_none_or(|side| side == inner);
    let is_forward = link.tail.body == left;
    let (tail_inner, head_inner) = if is_forward {
        (Side::East, Side::West)
    } else {
        (Side::West, Side::East)
    };
    if let Some(shape) = direct
        && faces(link.tail.anchor, tail_inner)
        && faces(link.head.anchor, head_inner)
    {
        return shape;
    }
    let sides = [link.tail.anchor.side(), link.head.anchor.side()];
    if sides.contains(&Some(Side::South)) && !sides.contains(&Some(Side::North)) {
        return FlatShape::Below;
    }
    FlatShape::Above
}

fn spread_parallels(problem: &Problem, flats: Vec<Flat>) -> Vec<Flat> {
    let height = |flat: &Flat| {
        let label = problem.links[flat.link].label;
        label.map_or(ARC_STEP, |label| label.y + 2.0 * LABEL_GAP)
    };
    let mut totals: BTreeMap<(usize, usize), f64> = BTreeMap::new();
    for flat in flats.iter().filter(|flat| flat.is_direct()) {
        *totals.entry(flat.ends).or_default() += height(flat);
    }
    let mut reached: BTreeMap<(usize, usize), f64> = BTreeMap::new();
    let mut place = |flat: Flat| {
        if !flat.is_direct() {
            return flat;
        }
        let total = totals[&flat.ends];
        let bottom = reached.entry(flat.ends).or_default();
        *bottom += height(&flat);
        // a lone edge runs through the middle whatever the height of its label
        let bend = if total == height(&flat) {
            0.0
        } else {
            *bottom - total / 2.0
        };
        Flat {
            shape: FlatShape::Direct { bend },
            ..flat
        }
    };
    flats.into_iter().map(&mut place).collect()
}

/// Least distance between the borders of the two nodes of a straight edge.
pub(crate) fn direct_room(problem: &Problem, flat: &Flat) -> Option<f64> {
    let label = problem.links[flat.link].label?;
    flat.is_direct().then_some(label.x + 2.0 * LABEL_MARGIN)
}

/// Heights of the lines of all flat edges and the room they take beside each rank.
pub(crate) struct Tracks {
    /// Per flat edge, the distance of its line from the rank's centre; the sign follows the y axis.
    pub(crate) lines: Vec<f64>,
    pub(crate) labels: Vec<Option<Point>>,
    /// Reach of the lines and labels above and below each rank's centre.
    pub(crate) above: Vec<f64>,
    pub(crate) below: Vec<f64>,
    /// The flat edges at every node.
    at_body: Vec<Vec<usize>>,
}

impl Tracks {
    /// Stacks arcs whose spans overlap.
    pub(crate) fn new(problem: &Problem, layers: &Layers, (flats, xs): (&[Flat], &[f64])) -> Self {
        let (up, down) = layers.measure_ranks();
        let mut tracks = Self {
            lines: vec![0.0; flats.len()],
            labels: vec![None; flats.len()],
            above: up,
            below: down,
            at_body: vec![Vec::new(); problem.bodies.len()],
        };
        for (index, flat) in flats.iter().enumerate() {
            tracks.at_body[flat.ends.0].push(index);
            tracks.at_body[flat.ends.1].push(index);
        }
        let mut order: Vec<usize> = (0..flats.len()).collect();
        let width = |index: usize| xs[flats[index].ends.1] - xs[flats[index].ends.0];
        order.sort_by(|&a, &b| {
            // neighbours first: their labels are part of what the arcs have to clear
            flats[b]
                .is_direct()
                .cmp(&flats[a].is_direct())
                .then(width(a).total_cmp(&width(b)))
                .then(a.cmp(&b))
        });
        let mut taken: Vec<Taken> = Vec::new();
        for index in order {
            let flat = &flats[index];
            let label = problem.links[flat.link].label;
            let extent = |vertex: usize| layers.vertices[vertex].extent;
            let (left, right) = flat.ends;
            let middle = f64::midpoint(
                xs[left] + extent(left).right,
                xs[right] - extent(right).left,
            );
            let line = match flat.shape {
                FlatShape::Direct { bend } => bend,
                FlatShape::Above | FlatShape::Below => {
                    let half = label.map_or(0.0, |size| size.x / 2.0);
                    let span = (
                        xs[flat.ends.0].min(middle - half),
                        xs[flat.ends.1].max(middle + half),
                    );
                    tracks.stack(
                        (flat, span),
                        label.map_or(0.0, |size| size.y + LABEL_GAP),
                        &mut taken,
                    )
                }
            };
            tracks.lines[index] = line;
            tracks.labels[index] =
                label.map(|size| Point::new(middle, line - LABEL_GAP - size.y / 2.0));
            let top = line - label.map_or(0.0, |size| size.y + LABEL_GAP);
            tracks.above[flat.rank] = tracks.above[flat.rank].max(-top);
            tracks.below[flat.rank] = tracks.below[flat.rank].max(line);
        }
        tracks
    }

    /// How far from the middle of a node an arc starts, as a share of its half width: arcs on one side fan out, with
    /// the shortest one outside.
    pub(crate) fn lean(&self, flats: &[Flat], (index, body): (usize, usize)) -> f64 {
        let own = &flats[index];
        let is_alike = |other: &&usize| {
            let other = &flats[**other];
            other.shape == own.shape && (other.ends.0 == body) == (own.ends.0 == body)
        };
        let is_lower = |other: &&usize| {
            let (one, two) = (self.lines[**other].abs(), self.lines[index].abs());
            one.total_cmp(&two).then(other.cmp(&&index)).is_lt()
        };
        let alike: Vec<&usize> = self.at_body[body].iter().filter(is_alike).collect();
        let lower = alike.iter().filter(|other| is_lower(other)).count();
        0.75 - 0.6 * (lower as f64 + 0.5) / alike.len() as f64
    }

    /// Finds the line of an arc beyond all arcs it overlaps.
    fn stack(&self, (flat, span): (&Flat, (f64, f64)), label: f64, taken: &mut Vec<Taken>) -> f64 {
        let beside = taken.iter().filter(|other| {
            other.rank == flat.rank
                && other.shape == flat.shape
                && other.span.0 <= span.1
                && span.0 <= other.span.1
        });
        let is_above = flat.shape == FlatShape::Above;
        // the label lies above the line, so it is part of the way up and of the room below another arc
        let (base, label_first) = if is_above {
            (self.nodes_above(flat.rank, taken), 0.0)
        } else {
            (self.nodes_below(flat.rank, taken), label)
        };
        let reached = beside.map(|other| other.reach).fold(base, f64::max);
        let distance = reached + ARC_STEP + label_first;
        let reach = if is_above { distance + label } else { distance };
        taken.push(Taken {
            rank: flat.rank,
            shape: flat.shape,
            span,
            reach,
            base,
        });
        if is_above { -distance } else { distance }
    }

    fn nodes_above(&self, rank: usize, taken: &[Taken]) -> f64 {
        base_of(taken, (rank, FlatShape::Above)).unwrap_or(self.above[rank])
    }

    fn nodes_below(&self, rank: usize, taken: &[Taken]) -> f64 {
        base_of(taken, (rank, FlatShape::Below)).unwrap_or(self.below[rank])
    }
}

/// An arc that has its place.
struct Taken {
    rank: usize,
    shape: FlatShape,
    span: (f64, f64),
    reach: f64,
    /// Reach of the rank before the first arc.
    base: f64,
}

fn base_of(taken: &[Taken], (rank, shape): (usize, FlatShape)) -> Option<f64> {
    taken
        .iter()
        .find(|arc| arc.rank == rank && arc.shape == shape)
        .map(|arc| arc.base)
}
