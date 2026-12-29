//! Network simplex (Gansner, Koutsofios, North, Vo 1993, section 2): integer ranks that keep every arc at least as
//! long as asked and make the weighted sum of arc lengths least.

use std::collections::BTreeSet;
use std::ops::Range;

use crate::LayoutError;
use crate::sets::Sets;
use crate::watch::Watch;

/// Asks for `rank[to] - rank[from] >= length`.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Arc {
    pub(crate) from: usize,
    pub(crate) to: usize,
    pub(crate) length: i64,
    pub(crate) weight: i64,
}

/// Vertices `0..count` and arcs without cycles.
pub(crate) struct Network {
    pub(crate) count: usize,
    pub(crate) arcs: Vec<Arc>,
}

/// What to do with parts that can move without changing the sum.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Slack {
    Keep,
    /// Moves them to the middle of their range, unless the range is shorter than this.
    Centre(i64),
}

/// Work limits that keep a huge network from running for minutes; the result is valid but less compact beyond them.
const MAX_PIVOTS: usize = 60_000;
const MAX_SCANNED_ARCS: usize = 400_000_000;
/// How many arcs worth leaving are compared before one is taken.
const CANDIDATES: usize = 40;

/// Solves `network`, improving on `start`, which must keep every arc's length.
pub(crate) fn solve(
    network: &Network,
    (start, slack): (Vec<i64>, Slack),
    watch: Watch,
) -> Result<Vec<i64>, LayoutError> {
    if network.count == 0 {
        return Ok(start);
    }
    let mut tree = Tree::new(network, start);
    while let Some(leaving) = tree.find_leaving() {
        tree.pivot(leaving);
        if tree.pivots.is_multiple_of(32) {
            watch.check()?;
        }
        if tree.pivots >= MAX_PIVOTS || tree.scanned >= MAX_SCANNED_ARCS {
            break;
        }
    }
    if let Slack::Centre(least) = slack {
        tree.centre_loose_parts(least, watch)?;
    }
    Ok(tree.ranks)
}

/// The least ranks from 0 that keep every arc's length.
pub(crate) fn longest_paths(network: &Network) -> Vec<i64> {
    let incident = Incident::new(network);
    let mut waiting: Vec<usize> = incident.ins.iter().map(Vec::len).collect();
    let mut ready: Vec<usize> = (0..network.count)
        .filter(|&vertex| waiting[vertex] == 0)
        .collect();
    let mut ranks = vec![0; network.count];
    while let Some(vertex) = ready.pop() {
        for &arc in &incident.outs[vertex] {
            let arc = network.arcs[arc];
            ranks[arc.to] = ranks[arc.to].max(ranks[vertex] + arc.length);
            waiting[arc.to] -= 1;
            if waiting[arc.to] == 0 {
                ready.push(arc.to);
            }
        }
    }
    ranks
}

struct Incident {
    outs: Vec<Vec<usize>>,
    ins: Vec<Vec<usize>>,
}

impl Incident {
    fn new(network: &Network) -> Self {
        let mut outs = vec![Vec::new(); network.count];
        let mut ins = vec![Vec::new(); network.count];
        for (index, arc) in network.arcs.iter().enumerate() {
            outs[arc.from].push(index);
            ins[arc.to].push(index);
        }
        Self { outs, ins }
    }
}

const NONE: usize = usize::MAX;

/// A spanning tree of tight arcs with its flow: the flow of a tree arc is the paper's cut value.
struct Tree {
    arcs: Vec<Arc>,
    incident: Incident,
    ranks: Vec<i64>,
    /// Tree arcs at each vertex.
    links: Vec<Vec<usize>>,
    /// The tree arc towards the root.
    parent_arc: Vec<usize>,
    /// Vertices in preorder; a subtree is a range of it.
    order: Vec<usize>,
    place: Vec<usize>,
    size: Vec<usize>,
    flow: Vec<i64>,
    /// All tree arcs, and where the search for a leaving one goes on.
    members: Vec<usize>,
    cursor: usize,
    pivots: usize,
    scanned: usize,
}

impl Tree {
    fn new(network: &Network, start: Vec<i64>) -> Self {
        let spanning = Spanning::grow(network, start);
        let count = network.count;
        let mut links = vec![Vec::new(); count];
        for &member in &spanning.members {
            links[spanning.arcs[member].from].push(member);
            links[spanning.arcs[member].to].push(member);
        }
        let mut tree = Self {
            incident: Incident::new(&Network {
                count,
                arcs: spanning.arcs.clone(),
            }),
            flow: vec![0; spanning.arcs.len()],
            arcs: spanning.arcs,
            ranks: spanning.ranks,
            links,
            parent_arc: vec![NONE; count],
            order: vec![0; count],
            place: vec![0; count],
            size: vec![1; count],
            members: spanning.members,
            cursor: 0,
            pivots: 0,
            scanned: 0,
        };
        tree.number_subtree(0, 0);
        tree.compute_flow();
        tree
    }

    fn other_end(&self, arc: usize, vertex: usize) -> usize {
        let arc = &self.arcs[arc];
        if arc.from == vertex { arc.to } else { arc.from }
    }

    /// Rebuilds preorder, sizes and parents below `root`, whose range starts at `first`.
    fn number_subtree(&mut self, root: usize, first: usize) {
        let mut stack = vec![root];
        let mut next = first;
        while let Some(vertex) = stack.pop() {
            self.order[next] = vertex;
            self.place[vertex] = next;
            self.size[vertex] = 1;
            next += 1;
            for index in 0..self.links[vertex].len() {
                let arc = self.links[vertex][index];
                if arc != self.parent_arc[vertex] {
                    let child = self.other_end(arc, vertex);
                    self.parent_arc[child] = arc;
                    stack.push(child);
                }
            }
        }
        for place in (first + 1..next).rev() {
            let vertex = self.order[place];
            let parent = self.other_end(self.parent_arc[vertex], vertex);
            self.size[parent] += self.size[vertex];
        }
    }

    fn compute_flow(&mut self) {
        let mut surplus = vec![0; self.ranks.len()];
        for arc in &self.arcs {
            surplus[arc.from] += arc.weight;
            surplus[arc.to] -= arc.weight;
        }
        for place in (1..self.order.len()).rev() {
            let vertex = self.order[place];
            let arc = self.parent_arc[vertex];
            let parent = self.other_end(arc, vertex);
            let is_upward = self.arcs[arc].from == vertex;
            self.flow[arc] = if is_upward {
                surplus[vertex]
            } else {
                -surplus[vertex]
            };
            surplus[parent] += surplus[vertex];
        }
    }

    /// Position in `members` of a tree arc with negative flow.
    fn find_leaving(&mut self) -> Option<usize> {
        let count = self.members.len();
        let mut best = None;
        let mut found = 0;
        for step in 0..count {
            let position = (self.cursor + step) % count;
            let flow = self.flow[self.members[position]];
            if flow >= 0 {
                continue;
            }
            found += 1;
            if best.is_none_or(|(least, _)| flow < least) {
                best = Some((flow, position));
            }
            if found == CANDIDATES {
                self.cursor = position + 1;
                break;
            }
        }
        best.map(|(_, position)| position)
    }

    fn subtree(&self, vertex: usize) -> Range<usize> {
        self.place[vertex]..self.place[vertex] + self.size[vertex]
    }

    /// Replaces the tree arc at `position` by the tightest arc that crosses the same cut the other way.
    fn pivot(&mut self, position: usize) {
        let leaving = self.members[position];
        let arc = self.arcs[leaving];
        let is_upward = self.parent_arc[arc.from] == leaving;
        let child = if is_upward { arc.from } else { arc.to };
        let part = self.subtree(child);
        self.pivots += 1;
        let crossing = if is_upward {
            Crossing::Into
        } else {
            Crossing::OutOf
        };
        let Some((slack, entering)) = self.find_tightest(&part, crossing) else {
            // nothing holds the cut: the network is unbounded there, which weights of 0 or more rule out
            self.flow[leaving] = 0;
            return;
        };
        self.shift(&part, if is_upward { -slack } else { slack });
        self.push_flow(entering, -self.flow[leaving]);
        self.exchange(position, entering);
    }

    /// The arc with the least slack among those crossing the border of `part` in one direction.
    fn find_tightest(&mut self, part: &Range<usize>, crossing: Crossing) -> Option<(i64, usize)> {
        let is_small = part.len() * 2 <= self.order.len();
        let (before, after) = (0..part.start, part.end..self.order.len());
        let scan = if is_small {
            part.clone().chain(0..0)
        } else {
            before.chain(after)
        };
        // seen from the far side, an arc into the part goes out
        let lists = match (crossing, is_small) {
            (Crossing::Into, true) | (Crossing::OutOf, false) => &self.incident.ins,
            (Crossing::OutOf, true) | (Crossing::Into, false) => &self.incident.outs,
        };
        let mut best: Option<(i64, usize)> = None;
        for place in scan {
            let list = &lists[self.order[place]];
            self.scanned += list.len();
            for &index in list {
                let arc = &self.arcs[index];
                if part.contains(&self.place[arc.from]) == part.contains(&self.place[arc.to]) {
                    continue;
                }
                let slack = self.ranks[arc.to] - self.ranks[arc.from] - arc.length;
                if best.is_none_or(|(least, _)| slack < least) {
                    best = Some((slack, index));
                }
            }
        }
        best
    }

    /// Moves a part relative to the rest by moving the smaller of the two.
    fn shift(&mut self, part: &Range<usize>, distance: i64) {
        if distance == 0 {
            return;
        }
        if part.len() * 2 <= self.order.len() {
            self.order[part.clone()]
                .iter()
                .for_each(|&vertex| self.ranks[vertex] += distance);
            return;
        }
        let rest = self.order[..part.start]
            .iter()
            .chain(&self.order[part.end..]);
        rest.for_each(|&vertex| self.ranks[vertex] -= distance);
    }

    fn is_ancestor(&self, ancestor: usize, vertex: usize) -> bool {
        self.subtree(ancestor).contains(&self.place[vertex])
    }

    /// Sends `amount` through `entering` and back through the tree.
    fn push_flow(&mut self, entering: usize, amount: i64) {
        let Arc { from, to, .. } = self.arcs[entering];
        self.flow[entering] = amount;
        self.push_up(to, from, amount);
        self.push_up(from, to, -amount);
    }

    /// Adds `amount` in the direction of the root, from `start` up to the first ancestor of `end`.
    fn push_up(&mut self, start: usize, end: usize, amount: i64) {
        let mut vertex = start;
        while !self.is_ancestor(vertex, end) {
            let arc = self.parent_arc[vertex];
            let is_upward = self.arcs[arc].from == vertex;
            self.flow[arc] += if is_upward { amount } else { -amount };
            vertex = self.other_end(arc, vertex);
        }
    }

    fn exchange(&mut self, position: usize, entering: usize) {
        let leaving = std::mem::replace(&mut self.members[position], entering);
        let Arc { from, to, .. } = self.arcs[entering];
        let mut top = from;
        while !self.is_ancestor(top, to) {
            top = self.other_end(self.parent_arc[top], top);
        }
        for vertex in [self.arcs[leaving].from, self.arcs[leaving].to] {
            self.links[vertex].retain(|&arc| arc != leaving);
        }
        self.links[from].push(entering);
        self.links[to].push(entering);
        self.flow[leaving] = 0;
        self.number_subtree(top, self.place[top]);
    }

    fn centre_loose_parts(&mut self, least: i64, watch: Watch) -> Result<(), LayoutError> {
        let places = 1..self.order.len();
        for place in places.clone().rev().chain(places) {
            let vertex = self.order[place];
            if self.flow[self.parent_arc[vertex]] != 0 || self.scanned >= 2 * MAX_SCANNED_ARCS {
                continue;
            }
            let part = self.subtree(vertex);
            let back = self.find_tightest(&part, Crossing::Into);
            let ahead = self.find_tightest(&part, Crossing::OutOf);
            if let (Some((back, _)), Some((ahead, _))) = (back, ahead)
                && back + ahead >= least
            {
                self.shift(&part, (ahead - back) / 2);
            }
            if place.is_multiple_of(256) {
                watch.check()?;
            }
        }
        Ok(())
    }
}

#[derive(Clone, Copy)]
enum Crossing {
    Into,
    OutOf,
}

/// Grows a spanning tree of tight arcs: the smallest part moves to its nearest neighbour until one is left.
struct Spanning {
    arcs: Vec<Arc>,
    ranks: Vec<i64>,
    members: Vec<usize>,
}

impl Spanning {
    fn grow(network: &Network, start: Vec<i64>) -> Self {
        let mut spanning = Self {
            arcs: network.arcs.clone(),
            ranks: start,
            members: Vec::new(),
        };
        let mut sets = Sets::new(network.count);
        for index in 0..network.arcs.len() {
            if spanning.slack(index) == 0 {
                spanning.join(&mut sets, index);
            }
        }
        spanning.merge_parts(network, sets);
        spanning
    }

    fn slack(&self, index: usize) -> i64 {
        let arc = &self.arcs[index];
        self.ranks[arc.to] - self.ranks[arc.from] - arc.length
    }

    fn join(&mut self, sets: &mut Sets, index: usize) {
        if sets.join(self.arcs[index].from, self.arcs[index].to) {
            self.members.push(index);
        }
    }

    fn merge_parts(&mut self, network: &Network, mut sets: Sets) {
        let incident = Incident::new(network);
        let mut parts: Vec<Vec<usize>> = vec![Vec::new(); network.count];
        (0..network.count).for_each(|vertex| parts[sets.find(vertex)].push(vertex));
        let sized =
            |(root, part): (usize, &Vec<usize>)| (!part.is_empty()).then_some((part.len(), root));
        let mut queue: BTreeSet<(usize, usize)> =
            parts.iter().enumerate().filter_map(sized).collect();
        while queue.len() > 1 {
            let Some((_, root)) = queue.pop_first() else {
                return;
            };
            let part = std::mem::take(&mut parts[root]);
            let arc = self
                .reach_neighbour(&incident, (&part, root), &mut sets)
                .unwrap_or_else(|| {
                    let other = queue.first().map_or(root, |&(_, other)| other);
                    self.tie(root, other)
                });
            let ends = self.arcs[arc];
            let outer_end = if sets.find(ends.from) == root {
                ends.to
            } else {
                ends.from
            };
            let other = sets.find(outer_end);
            queue.remove(&(parts[other].len(), other));
            self.join(&mut sets, arc);
            let merged = [std::mem::take(&mut parts[other]), part].concat();
            let new_root = root.min(other);
            queue.insert((merged.len(), new_root));
            parts[new_root] = merged;
        }
    }

    /// Moves a part until its nearest arc to another part is tight, and returns that arc.
    fn reach_neighbour(
        &mut self,
        incident: &Incident,
        (part, root): (&[usize], usize),
        sets: &mut Sets,
    ) -> Option<usize> {
        let arcs = part
            .iter()
            .flat_map(|&vertex| incident.outs[vertex].iter().chain(&incident.ins[vertex]));
        let mut best: Option<(i64, usize)> = None;
        for &index in arcs {
            let arc = self.arcs[index];
            if sets.find(arc.from) == sets.find(arc.to) {
                continue;
            }
            let slack = self.slack(index);
            if best.is_none_or(|(least, _)| slack < least) {
                best = Some((slack, index));
            }
        }
        let (slack, index) = best?;
        let distance = if sets.find(self.arcs[index].from) == root {
            slack
        } else {
            -slack
        };
        part.iter()
            .for_each(|&vertex| self.ranks[vertex] += distance);
        Some(index)
    }

    /// Adds a weightless arc between parts that have none.
    fn tie(&mut self, from: usize, to: usize) -> usize {
        let length = self.ranks[to] - self.ranks[from];
        self.arcs.push(Arc {
            from,
            to,
            length,
            weight: 0,
        });
        self.arcs.len() - 1
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn arc(from: usize, to: usize, length: i64, weight: i64) -> Arc {
        Arc {
            from,
            to,
            length,
            weight,
        }
    }

    fn cost(network: &Network, ranks: &[i64]) -> i64 {
        network
            .arcs
            .iter()
            .map(|arc| arc.weight * (ranks[arc.to] - ranks[arc.from]))
            .sum()
    }

    fn is_feasible(network: &Network, ranks: &[i64]) -> bool {
        network
            .arcs
            .iter()
            .all(|arc| ranks[arc.to] - ranks[arc.from] >= arc.length)
    }

    /// Lets single vertices and tight groups move; good enough to catch a wrong optimum on tiny networks.
    fn least_cost_by_search(network: &Network, span: i64) -> i64 {
        let mut ranks = vec![0; network.count];
        let mut least = i64::MAX;
        loop {
            if is_feasible(network, &ranks) {
                least = least.min(cost(network, &ranks));
            }
            let Some(place) = ranks.iter().position(|&rank| rank < span) else {
                return least;
            };
            ranks[..place].fill(0);
            ranks[place] += 1;
        }
    }

    #[test]
    fn should_find_the_least_sum_on_small_networks() {
        // given
        let mut seed = 7_u64;
        let mut next = |bound: u64| {
            seed = seed
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            (seed >> 33) % bound
        };
        for _ in 0..200 {
            let arcs = (0..7)
                .filter_map(|_| {
                    let (a, b) = (next(5) as usize, next(5) as usize);
                    let (length, weight) = (next(2) as i64, next(4) as i64);
                    (a != b).then(|| arc(a.min(b), a.max(b), length, weight))
                })
                .collect();
            let network = Network { count: 5, arcs };
            // when
            let ranks = solve(
                &network,
                (longest_paths(&network), Slack::Keep),
                Watch(&|| false),
            )
            .unwrap();
            // then
            assert!(is_feasible(&network, &ranks));
            assert_eq!(cost(&network, &ranks), least_cost_by_search(&network, 4));
        }
    }

    #[test]
    fn should_centre_a_vertex_between_its_neighbours() {
        // given: 2 is pulled to both 0 and 1, which stay 10 apart
        let network = Network {
            count: 3,
            arcs: vec![arc(0, 1, 10, 1), arc(0, 2, 0, 1), arc(2, 1, 0, 1)],
        };
        // when
        let ranks = solve(
            &network,
            (longest_paths(&network), Slack::Centre(1)),
            Watch(&|| false),
        )
        .unwrap();
        // then
        assert_eq!((ranks[1] - ranks[0], ranks[2] - ranks[0]), (10, 5));
    }
}
