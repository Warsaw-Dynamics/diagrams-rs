//! Horizontal and vertical routes: edges go down in lanes of their own and change lanes on tracks between the ranks.

use crate::attach::{Gate, Heading, find_gate, opposite};
use crate::columns::Columns;
use crate::geometry::Point;
use crate::layers::{Chain, Layers};
use crate::problem::{Anchor, Problem};

/// Distance between lines that run side by side.
const TRACK_STEP: f64 = 8.0;
/// Part of a node's side that edges attach to.
const USABLE_SIDE: f64 = 0.8;

pub(crate) struct Wiring {
    /// Per chain, the lane at each of its vertices.
    pub(crate) lanes: Vec<Vec<f64>>,
    /// Per chain and step, the track of the change of lanes; `None` where it goes straight on.
    pub(crate) tracks: Vec<Vec<Option<usize>>>,
    /// Number of tracks between each two ranks.
    pub(crate) track_counts: Vec<usize>,
}

/// The gates at the upper and lower end of a chain.
pub(crate) fn chain_gates(problem: &Problem, chain: &Chain) -> (Gate, Gate) {
    let link = &problem.links[chain.link];
    let (upper, lower) = match chain.heading {
        Heading::Down => (&link.tail, &link.head),
        Heading::Up => (&link.head, &link.tail),
    };
    let gate = |end: &crate::problem::End, heading| {
        find_gate(&problem.bodies[end.body], (end.anchor, heading))
    };
    (
        gate(upper, Heading::Down),
        gate(lower, opposite(Heading::Down)),
    )
}

impl Wiring {
    pub(crate) fn new(problem: &Problem, layers: &Layers, columns: &Columns) -> Self {
        let inner = |chain: &Chain| {
            chain
                .vertices
                .iter()
                .map(|&vertex| columns.xs[vertex])
                .collect()
        };
        let mut lanes: Vec<Vec<f64>> = layers.chains.iter().map(inner).collect();
        for heading in [Heading::Down, Heading::Up] {
            spread_ends((problem, layers, columns), heading, &mut lanes);
        }
        let mut tracks: Vec<Vec<Option<usize>>> = lanes
            .iter()
            .map(|lanes| vec![None; lanes.len() - 1])
            .collect();
        let mut changes: Vec<Vec<Change>> = vec![Vec::new(); layers.rank_count.saturating_sub(1)];
        for (index, chain) in layers.chains.iter().enumerate() {
            for (step, pair) in lanes[index].windows(2).enumerate() {
                if (pair[0] - pair[1]).abs() > 0.5 {
                    let gap = layers.vertices[chain.vertices[step]].rank;
                    changes[gap].push(Change {
                        chain: index,
                        step,
                        from: pair[0],
                        to: pair[1],
                    });
                }
            }
        }
        let mut track_counts = Vec::with_capacity(changes.len());
        for changes in &changes {
            let assigned = assign_tracks(changes);
            for (change, &track) in changes.iter().zip(&assigned) {
                tracks[change.chain][change.step] = Some(track);
            }
            track_counts.push(assigned.iter().max().map_or(0, |last| last + 1));
        }
        Self {
            lanes,
            tracks,
            track_counts,
        }
    }

    /// Least heights between the ranks that hold all tracks.
    pub(crate) fn room(&self) -> Vec<f64> {
        let height = |&count: &usize| {
            if count == 0 {
                0.0
            } else {
                (count + 1) as f64 * TRACK_STEP
            }
        };
        self.track_counts.iter().map(height).collect()
    }
}

/// Gives the edges at one side of every node lanes of their own, as close to straight as possible.
fn spread_ends(
    (problem, layers, columns): (&Problem, &Layers, &Columns),
    heading: Heading,
    lanes: &mut [Vec<f64>],
) {
    let mut at_body: Vec<Vec<usize>> = vec![Vec::new(); problem.bodies.len()];
    for (index, chain) in layers.chains.iter().enumerate() {
        let end = if heading == Heading::Down {
            0
        } else {
            chain.vertices.len() - 1
        };
        at_body[chain.vertices[end]].push(index);
    }
    for (body, chains) in at_body.iter().enumerate() {
        let mut wishes: Vec<(f64, usize)> = Vec::new();
        for &index in chains {
            let count = lanes[index].len();
            let (own, next) = if heading == Heading::Down {
                (0, 1)
            } else {
                (count - 1, count - 2)
            };
            let link = &problem.links[layers.chains[index].link];
            let is_tail = layers.chains[index].heading == heading;
            let end = if is_tail { &link.tail } else { &link.head };
            let gates = chain_gates(problem, &layers.chains[index]);
            let gate = if heading == Heading::Down {
                gates.0
            } else {
                gates.1
            };
            if end.anchor == Anchor::Aim(Point::default()) {
                wishes.push((lanes[index][next], index));
            } else {
                lanes[index][own] = columns.xs[body] + gate.at.x;
            }
        }
        let reach = problem.bodies[body].half.x * USABLE_SIDE;
        for (at, index) in spread(wishes, (columns.xs[body] - reach, columns.xs[body] + reach)) {
            let own = if heading == Heading::Down {
                0
            } else {
                lanes[index].len() - 1
            };
            lanes[index][own] = at;
        }
    }
}

/// Moves wishes into the range and apart, keeping their order.
fn spread(mut wishes: Vec<(f64, usize)>, (low, high): (f64, f64)) -> Vec<(f64, usize)> {
    wishes.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    let count = wishes.len();
    let step = TRACK_STEP.min((high - low) / count.max(2) as f64);
    let mut least = low;
    let mut placed: Vec<(f64, usize)> = Vec::with_capacity(count);
    for (wish, index) in wishes {
        let at = wish.clamp(least, high.max(least));
        placed.push((at, index));
        least = at + step;
    }
    let mut most = high;
    for (at, _) in placed.iter_mut().rev() {
        *at = at.min(most);
        most = *at - step;
    }
    placed
}

/// A change of lanes between two ranks.
#[derive(Clone, Copy, Debug)]
struct Change {
    chain: usize,
    step: usize,
    from: f64,
    to: f64,
}

impl Change {
    fn span(&self) -> (f64, f64) {
        (self.from.min(self.to), self.from.max(self.to))
    }

    fn overlaps(&self, other: &Self) -> bool {
        let (a, b) = (self.span(), other.span());
        a.0 <= b.1 + 1.0 && b.0 <= a.1 + 1.0
    }

    /// Whether this one must run above `other`: it comes down in the lane where the other goes on down.
    fn must_precede(&self, other: &Self) -> bool {
        (self.from - other.to).abs() < 1.0
    }
}

/// The track of every change, so that no two lines run on top of each other.
fn assign_tracks(changes: &[Change]) -> Vec<usize> {
    let mut order: Vec<usize> = (0..changes.len()).collect();
    // of two that go right, the right one runs above; that saves crossings
    let key = |index: usize| {
        let change = &changes[index];
        if change.from < change.to {
            -change.from
        } else {
            change.from
        }
    };
    order.sort_by(|&a, &b| key(a).total_cmp(&key(b)).then(a.cmp(&b)));
    let mut tracks: Vec<Option<usize>> = vec![None; changes.len()];
    while !order.is_empty() {
        let is_ready = |&index: &usize| {
            order
                .iter()
                .all(|&other| other == index || !changes[other].must_precede(&changes[index]))
        };
        let position = order.iter().position(is_ready).unwrap_or(0);
        let index = order.remove(position);
        let own = &changes[index];
        let placed = || {
            changes
                .iter()
                .zip(&tracks)
                .filter_map(|(change, track)| track.map(|track| (change, track)))
        };
        let first = placed()
            .filter(|(other, _)| other.must_precede(own))
            .map(|(_, track)| track + 1)
            .max();
        let is_taken =
            |track: usize| placed().any(|(other, taken)| taken == track && other.overlaps(own));
        let track = (first.unwrap_or(0)..).find(|&track| !is_taken(track));
        tracks[index] = track;
    }
    tracks.into_iter().map(|track| track.unwrap_or(0)).collect()
}
