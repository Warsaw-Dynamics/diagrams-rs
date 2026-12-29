//! Assigns nodes to ranks: cycles are broken, rank groups merged, and network simplex keeps edges short.

use crate::LayoutError;
use crate::graph::{RankKind, Ranking};
use crate::problem::{Group, Problem};
use crate::sets::Sets;
use crate::simplex::{Arc, Network, Slack, longest_paths, solve};
use crate::watch::Watch;

/// Pull of a frame's first and last rank on each other.
const FRAME_WEIGHT: i64 = 1;

/// The rank of every node, from 0.
pub(crate) fn assign_ranks(problem: &Problem, watch: Watch) -> Result<Vec<usize>, LayoutError> {
    let merged = Merged::new(problem.bodies.len(), &problem.groups);
    let network = Network {
        count: problem.bodies.len() + 2 * problem.frames.len(),
        arcs: [
            merged.link_arcs(problem),
            merged.level_arcs(),
            merged.frame_arcs(problem),
        ]
        .concat(),
    };
    merged.solve(&network, longest_paths(&network), watch)
}

/// A wish for `rank[to] - rank[from] >= length` between pieces that hold several nodes.
#[derive(Clone, Copy, Debug)]
pub(crate) struct PieceLink {
    /// The least distance if the link points down.
    pub(crate) arc: Arc,
    /// The least distance from `to` to `from` if it has to point up.
    pub(crate) turned_length: i64,
}

/// The rank of every piece, from 0. Lengths may be negative, so links can form a circle and still all point down.
pub(crate) fn rank_pieces(
    count: usize,
    (groups, links): (&[Group], &[PieceLink]),
    watch: Watch,
) -> Result<Vec<usize>, LayoutError> {
    let merged = Merged::new(count, groups);
    let mut feasible = Feasible::new(count);
    merged.level_arcs().into_iter().for_each(|arc| {
        feasible.add(arc);
    });
    for (index, link) in links.iter().enumerate() {
        if index.is_multiple_of(64) {
            watch.check()?;
        }
        let down = Arc {
            from: merged.leader[link.arc.from],
            to: merged.leader[link.arc.to],
            ..link.arc
        };
        let up = Arc {
            length: link.turned_length,
            ..turn(down)
        };
        if down.from != down.to && !feasible.add(down) {
            feasible.add(up);
        }
    }
    let network = Network {
        count,
        arcs: feasible.arcs,
    };
    merged.solve(&network, feasible.ranks, watch)
}

/// Arcs that can all be kept at once, with ranks that do so.
struct Feasible {
    arcs: Vec<Arc>,
    outs: Vec<Vec<usize>>,
    ranks: Vec<i64>,
}

impl Feasible {
    fn new(count: usize) -> Self {
        Self {
            arcs: Vec::new(),
            outs: vec![Vec::new(); count],
            ranks: vec![0; count],
        }
    }

    /// Adds an arc and moves what is too close; leaves everything as it is and returns false where that would
    /// push the arc's own start.
    fn add(&mut self, arc: Arc) -> bool {
        let mut moved: Vec<(usize, i64)> = Vec::new();
        let mut waiting = vec![(arc.to, self.ranks[arc.from] + arc.length)];
        while let Some((vertex, least)) = waiting.pop() {
            if self.ranks[vertex] >= least {
                continue;
            }
            if vertex == arc.from {
                moved
                    .iter()
                    .rev()
                    .for_each(|&(vertex, rank)| self.ranks[vertex] = rank);
                return false;
            }
            moved.push((vertex, self.ranks[vertex]));
            self.ranks[vertex] = least;
            let outs = self.outs[vertex].iter().map(|&index| self.arcs[index]);
            waiting.extend(outs.map(|next| (next.to, least + next.length)));
        }
        self.outs[arc.from].push(self.arcs.len());
        self.arcs.push(arc);
        true
    }
}

/// Forced position of a rank group, from the first rank to the last.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
enum Level {
    Source,
    Min,
    Free,
    Max,
    Sink,
}

impl Level {
    fn of(kind: RankKind) -> Self {
        match kind {
            RankKind::Same => Self::Free,
            RankKind::Min => Self::Min,
            RankKind::Max => Self::Max,
            RankKind::Source => Self::Source,
            RankKind::Sink => Self::Sink,
        }
    }

    /// Least distance to nodes of the next levels.
    fn gap_to(self, next: Self) -> i64 {
        i64::from(self == Self::Source || next == Self::Sink)
    }
}

/// Nodes with those that must share a rank merged into one leader.
struct Merged {
    leader: Vec<usize>,
    level: Vec<Level>,
}

impl Merged {
    fn new(count: usize, all: &[Group]) -> Self {
        let mut sets = Sets::new(count);
        for kind in [
            RankKind::Min,
            RankKind::Max,
            RankKind::Source,
            RankKind::Sink,
        ] {
            let groups = all.iter().filter(|group| group.kind == kind);
            sets.join_all(groups.flat_map(|group| group.bodies.iter().copied()));
        }
        all.iter()
            .for_each(|group| sets.join_all(group.bodies.iter().copied()));
        let leader: Vec<usize> = (0..count).map(|body| sets.find(body)).collect();
        let mut level = vec![Level::Free; leader.len()];
        for group in all.iter().filter(|group| group.kind != RankKind::Same) {
            for &body in &group.bodies {
                level[leader[body]] = Level::of(group.kind);
            }
        }
        Self { leader, level }
    }

    /// The ranks of all nodes in the best solution that can be reached from `start`.
    fn solve(
        &self,
        network: &Network,
        start: Vec<i64>,
        watch: Watch,
    ) -> Result<Vec<usize>, LayoutError> {
        let solved = solve(network, (start, Slack::Keep), watch)?;
        let spread = spread_loose_nodes(network, (solved, self.leader.len()));
        let ranks: Vec<i64> = self.leader.iter().map(|&leader| spread[leader]).collect();
        let first = ranks.iter().min().copied().unwrap_or(0);
        let from_first = ranks
            .iter()
            .map(|&rank| usize::try_from(rank - first).unwrap_or(0));
        Ok(from_first.collect())
    }

    fn link_arcs(&self, problem: &Problem) -> Vec<Arc> {
        let constrained = problem
            .links
            .iter()
            .filter(|link| link.ranking == Ranking::Constrained);
        let arcs = constrained
            .map(|link| Arc {
                from: self.leader[link.tail.body],
                to: self.leader[link.head.body],
                length: link.min_length,
                weight: link.weight,
            })
            .filter(|arc| arc.from != arc.to)
            .map(|arc| {
                if self.level[arc.from] > self.level[arc.to] {
                    turn(arc)
                } else {
                    arc
                }
            })
            .collect();
        break_cycles(self.leader.len(), arcs)
    }

    fn level_arcs(&self) -> Vec<Arc> {
        let leaders = || (0..self.leader.len()).filter(|&body| self.leader[body] == body);
        let forced = leaders().filter(|&body| self.level[body] != Level::Free);
        forced
            .flat_map(|one| leaders().filter_map(move |other| self.level_arc(one, other)))
            .collect()
    }

    fn level_arc(&self, one: usize, other: usize) -> Option<Arc> {
        let (from, to) = if self.level[one] < self.level[other] {
            (one, other)
        } else {
            (other, one)
        };
        let (above, below) = (self.level[from], self.level[to]);
        (above != below).then(|| Arc {
            from,
            to,
            length: above.gap_to(below),
            weight: 0,
        })
    }

    /// Every frame gets a vertex above and one below its contents.
    fn frame_arcs(&self, problem: &Problem) -> Vec<Arc> {
        let first = problem.bodies.len();
        let ends = |frame: usize| (first + 2 * frame, first + 2 * frame + 1);
        let enclose = |frame: usize, (top, bottom): (usize, usize)| {
            let (above, below) = ends(frame);
            [
                Arc {
                    from: above,
                    to: top,
                    length: 0,
                    weight: 0,
                },
                Arc {
                    from: bottom,
                    to: below,
                    length: 0,
                    weight: 0,
                },
            ]
        };
        let of_bodies = problem
            .bodies
            .iter()
            .enumerate()
            .filter_map(|(index, body)| {
                body.frame
                    .map(|frame| enclose(frame, (self.leader[index], self.leader[index])))
            });
        let of_frames = problem
            .frames
            .iter()
            .enumerate()
            .filter_map(|(index, frame)| frame.parent.map(|parent| enclose(parent, ends(index))));
        let heights = (0..problem.frames.len()).map(|frame| {
            let (from, to) = ends(frame);
            Arc {
                from,
                to,
                length: 0,
                weight: FRAME_WEIGHT,
            }
        });
        of_bodies
            .chain(of_frames)
            .flatten()
            .chain(heights)
            .collect()
    }
}

fn turn(arc: Arc) -> Arc {
    Arc {
        from: arc.to,
        to: arc.from,
        ..arc
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Visit {
    New,
    Open,
    Done,
}

/// Turns the arcs that close a cycle in a depth-first walk in input order.
pub(crate) fn break_cycles(count: usize, arcs: Vec<Arc>) -> Vec<Arc> {
    let mut outs = vec![Vec::new(); count];
    arcs.iter()
        .enumerate()
        .for_each(|(index, arc)| outs[arc.from].push(index));
    let mut visits = vec![Visit::New; count];
    let mut is_turned = vec![false; arcs.len()];
    for root in 0..count {
        if visits[root] != Visit::New {
            continue;
        }
        visits[root] = Visit::Open;
        let mut stack = vec![(root, 0)];
        while let Some((vertex, step)) = stack.pop() {
            let Some(&arc) = outs[vertex].get(step) else {
                visits[vertex] = Visit::Done;
                continue;
            };
            stack.push((vertex, step + 1));
            let next = arcs[arc].to;
            is_turned[arc] = visits[next] == Visit::Open;
            if visits[next] == Visit::New {
                visits[next] = Visit::Open;
                stack.push((next, 0));
            }
        }
    }
    let turned = |(arc, is_turned): (Arc, bool)| if is_turned { turn(arc) } else { arc };
    arcs.into_iter().zip(is_turned).map(turned).collect()
}

/// Moves nodes that several ranks suit equally well to the least crowded one.
fn spread_loose_nodes(network: &Network, (ranks, bodies): (Vec<i64>, usize)) -> Vec<i64> {
    let mut reach = vec![Reach::default(); network.count];
    for arc in &network.arcs {
        reach[arc.from].balance -= arc.weight;
        reach[arc.to].balance += arc.weight;
        reach[arc.from].outs.push(*arc);
        reach[arc.to].ins.push(*arc);
    }
    let first = ranks.iter().min().copied().unwrap_or(0);
    let last = ranks.iter().max().copied().unwrap_or(0);
    let place = |rank: i64| usize::try_from(rank - first).unwrap_or(0);
    let mut crowd = vec![0_usize; place(last) + 1];
    ranks[..bodies]
        .iter()
        .for_each(|&rank| crowd[place(rank)] += 1);
    let mut spread = ranks;
    for body in 0..bodies {
        let Some((low, high)) = reach[body].range(&spread) else {
            continue;
        };
        // negative lengths may allow ranks outside of the drawing
        let (low, high) = (low.max(first), high.min(last));
        let own = spread[body];
        crowd[place(own)] -= 1;
        let quietest = (low..=high).min_by_key(|&rank| (crowd[place(rank)], (rank - own).abs()));
        spread[body] = quietest.unwrap_or(own);
        crowd[place(spread[body])] += 1;
    }
    spread
}

#[derive(Clone, Default)]
struct Reach {
    balance: i64,
    ins: Vec<Arc>,
    outs: Vec<Arc>,
}

impl Reach {
    /// The ranks a node can take without lengthening its arcs in sum; `None` when it has no choice.
    fn range(&self, ranks: &[i64]) -> Option<(i64, i64)> {
        if self.balance != 0 {
            return None;
        }
        let low = self
            .ins
            .iter()
            .map(|arc| ranks[arc.from] + arc.length)
            .max()?;
        let high = self
            .outs
            .iter()
            .map(|arc| ranks[arc.to] - arc.length)
            .min()?;
        (low < high).then_some((low, high))
    }
}
