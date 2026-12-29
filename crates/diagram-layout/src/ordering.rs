//! Orders the vertices of every rank to reduce crossings: sweeps of weighted medians and exchanges of neighbours
//! (Gansner et al. 1993, section 3). The members of a frame stay side by side, and frames beside each other keep one
//! order in all ranks, so every frame can be a rectangle.

use std::collections::HashMap;
use std::ops::Range;

use crate::LayoutError;
use crate::attach::Heading;
use crate::graph::EdgeOrder;
use crate::layers::{Layers, VertexKind};
use crate::problem::Problem;
use crate::ranking::break_cycles;
use crate::simplex::Arc;
use crate::watch::Watch;

const SWEEPS: usize = 24;
/// Sweeps without progress before the search ends.
const PATIENCE: usize = 5;
const EXCHANGE_ROUNDS: usize = 6;
/// Swaps of whole frames tried at the end.
const FRAME_SWAPS: usize = 200;
/// Distance between neighbours in the scale that also tells the ports of one node apart.
const PLACE_SCALE: i64 = 1024;

/// The vertices of every rank from left to right.
#[derive(Clone, Debug)]
pub(crate) struct Order {
    pub(crate) ranks: Vec<Vec<usize>>,
    /// Position of each vertex in its rank.
    pub(crate) place: Vec<usize>,
    /// Order of the frames that share a parent.
    siblings: Vec<usize>,
}

pub(crate) fn order_ranks(
    problem: &Problem,
    layers: &Layers,
    watch: Watch,
) -> Result<Order, LayoutError> {
    let sorter = Sorter::new(problem, layers);
    let forward = sorter.improve(sorter.first_order(Side::Above), watch)?;
    let backward = sorter.improve(sorter.first_order(Side::Below), watch)?;
    let (_, best) = if backward.0 < forward.0 {
        backward
    } else {
        forward
    };
    let swapped = sorter.swap_frames(best, watch)?;
    Ok(sorter.follow_input(swapped))
}

/// The neighbouring rank that is looked at.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Side {
    Above,
    Below,
}

#[derive(Clone, Copy, Debug)]
struct Neighbour {
    vertex: usize,
    /// Port position within the node, less than half of `PLACE_SCALE`.
    shift: i64,
    own_shift: i64,
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
enum Item {
    Vertex(usize),
    Frame(usize),
}

/// Neighbouring vertices that move together at one nesting depth.
#[derive(Clone, Debug)]
struct Run {
    item: Item,
    range: Range<usize>,
}

/// A vertex with the sorted positions of its neighbours above and below.
type Seat = (usize, [Places; 2]);

/// Sorted positions. Most vertices are passing edges with one neighbour on each side, which need no allocation.
#[derive(Clone, Debug)]
enum Places {
    One([i64; 1]),
    Many(Vec<i64>),
}

impl Places {
    fn of(neighbours: &[Neighbour], place: &[usize]) -> Self {
        let position = |neighbour: &Neighbour| scaled(place[neighbour.vertex], neighbour.shift);
        if let [only] = neighbours {
            return Self::One([position(only)]);
        }
        let mut places: Vec<i64> = neighbours.iter().map(position).collect();
        places.sort_unstable();
        Self::Many(places)
    }

    fn as_slice(&self) -> &[i64] {
        match self {
            Self::One(place) => place,
            Self::Many(places) => places,
        }
    }
}

struct Sorter<'a> {
    layers: &'a Layers,
    above: Vec<Vec<Neighbour>>,
    below: Vec<Vec<Neighbour>>,
    /// Vertices joined within a rank, with the weight of the edge.
    beside: Vec<Vec<(usize, i64)>>,
    /// The frames around each vertex from the outside in.
    paths: Vec<Vec<usize>>,
    parents: Vec<Option<usize>>,
    /// Per rank, pairs whose first must stay left of the second.
    fixed: Vec<Vec<(usize, usize)>>,
    /// The same by vertex: what must stay right of it.
    followers: Vec<Vec<usize>>,
}

impl<'a> Sorter<'a> {
    fn new(problem: &Problem, layers: &'a Layers) -> Self {
        let count = layers.vertices.len();
        let mut above = vec![Vec::new(); count];
        let mut below = vec![Vec::new(); count];
        for segment in &layers.segments {
            let (upper, lower) = (segment.upper, segment.lower);
            let upper_shift = shift_of(layers, (upper, segment.upper_offset));
            let lower_shift = shift_of(layers, (lower, segment.lower_offset));
            below[upper].push(Neighbour {
                vertex: lower,
                shift: lower_shift,
                own_shift: upper_shift,
            });
            above[lower].push(Neighbour {
                vertex: upper,
                shift: upper_shift,
                own_shift: lower_shift,
            });
        }
        let mut beside = vec![Vec::new(); count];
        for &flat in &layers.flats {
            let link = &problem.links[flat];
            let weight = link.weight.clamp(1, 100);
            beside[link.tail.body].push((link.head.body, weight));
            beside[link.head.body].push((link.tail.body, weight));
        }
        let path = |vertex: &crate::layers::Vertex| {
            let mut frames: Vec<usize> = problem.lineage(vertex.frame).collect();
            frames.reverse();
            frames
        };
        let fixed = find_fixed_pairs(problem, layers);
        let mut followers = vec![Vec::new(); count];
        fixed
            .iter()
            .flatten()
            .for_each(|&(left, right)| followers[left].push(right));
        Self {
            layers,
            above,
            below,
            beside,
            paths: layers.vertices.iter().map(path).collect(),
            parents: problem.frames.iter().map(|frame| frame.parent).collect(),
            fixed,
            followers,
        }
    }

    fn item(&self, vertex: usize, depth: usize) -> Item {
        self.paths[vertex]
            .get(depth)
            .map_or(Item::Vertex(vertex), |&frame| Item::Frame(frame))
    }

    fn neighbours(&self, side: Side) -> &[Vec<Neighbour>] {
        match side {
            Side::Above => &self.above,
            Side::Below => &self.below,
        }
    }

    /// The order of a depth-first walk, which draws trees without crossings and keeps the order of the input.
    fn first_order(&self, first: Side) -> Order {
        let (starts, onward) = match first {
            Side::Above => (&self.above, [&self.above, &self.below]),
            Side::Below => (&self.below, [&self.below, &self.above]),
        };
        let count = self.layers.vertices.len();
        let (ends, others): (Vec<usize>, Vec<usize>) =
            (0..count).partition(|&vertex| starts[vertex].is_empty());
        let mut visit = vec![usize::MAX; count];
        let mut next = 0;
        for root in ends.into_iter().chain(others) {
            let mut stack = vec![root];
            while let Some(vertex) = stack.pop() {
                if visit[vertex] != usize::MAX {
                    continue;
                }
                visit[vertex] = next;
                next += 1;
                let ahead = onward.iter().flat_map(|lists| lists[vertex].iter().rev());
                stack.extend(ahead.map(|neighbour| neighbour.vertex));
            }
        }
        self.order_by_visit(&visit)
    }

    fn order_by_visit(&self, visit: &[usize]) -> Order {
        let mut ranks = vec![Vec::new(); self.layers.rank_count];
        let mut vertices: Vec<usize> = (0..visit.len()).collect();
        vertices.sort_by_key(|&vertex| visit[vertex]);
        vertices
            .iter()
            .for_each(|&vertex| ranks[self.layers.vertices[vertex].rank].push(vertex));
        let mut wish = vec![f64::INFINITY; self.parents.len()];
        for &vertex in &vertices {
            for &frame in &self.paths[vertex] {
                wish[frame] = wish[frame].min(visit[vertex] as f64);
            }
        }
        let mut order = Order {
            place: vec![0; visit.len()],
            siblings: self.rank_frames(&wish),
            ranks,
        };
        self.gather_all(&mut order);
        order
    }

    /// Places the frames of each parent by `wish`, as far as fixed pairs allow.
    fn rank_frames(&self, wish: &[f64]) -> Vec<usize> {
        let mut frames: Vec<usize> = (0..wish.len()).collect();
        frames.sort_by(|&a, &b| wish[a].total_cmp(&wish[b]).then(a.cmp(&b)));
        let mut place = vec![0; wish.len()];
        frames
            .iter()
            .enumerate()
            .for_each(|(index, &frame)| place[frame] = index);
        let pairs = self.fixed.iter().flatten().filter_map(|&(left, right)| {
            match self.split_pair(left, right) {
                Some((Item::Frame(a), Item::Frame(b))) => Some((place[a], place[b])),
                _ => None,
            }
        });
        let repaired = respect(wish.len(), &[], &pairs.collect::<Vec<_>>());
        let mut siblings = vec![0; wish.len()];
        repaired
            .iter()
            .enumerate()
            .for_each(|(index, &old)| siblings[frames[old]] = index);
        siblings
    }

    /// The items that stand for two vertices where their paths part.
    fn split_pair(&self, left: usize, right: usize) -> Option<(Item, Item)> {
        let depth = self.paths[left]
            .iter()
            .zip(&self.paths[right])
            .take_while(|(a, b)| a == b)
            .count();
        let (a, b) = (self.item(left, depth), self.item(right, depth));
        (a != b).then_some((a, b))
    }

    /// Restores contiguous frames in the order of `siblings`.
    fn gather_all(&self, order: &mut Order) {
        for rank in 0..order.ranks.len() {
            let gathered = self.gather(&order.ranks[rank], (0, &order.siblings));
            let arranged = self.repair(&gathered, (0, rank), &order.siblings);
            set_rank(order, rank, arranged);
        }
    }

    fn gather(&self, members: &[usize], (depth, siblings): (usize, &[usize])) -> Vec<usize> {
        if members
            .iter()
            .all(|&vertex| self.paths[vertex].len() <= depth)
        {
            return members.to_vec();
        }
        let mut groups: Vec<(Item, Vec<usize>)> = Vec::new();
        let mut group_of = vec![usize::MAX; self.parents.len()];
        for &vertex in members {
            let item = self.item(vertex, depth);
            let known = if let Item::Frame(frame) = item {
                group_of[frame]
            } else {
                usize::MAX
            };
            if let Some((_, group)) = groups.get_mut(known) {
                group.push(vertex);
                continue;
            }
            if let Item::Frame(frame) = item {
                group_of[frame] = groups.len();
            }
            groups.push((item, vec![vertex]));
        }
        let mut frames: Vec<usize> = groups
            .iter()
            .filter_map(|(item, _)| frame_of(*item))
            .collect();
        frames.sort_by_key(|&frame| siblings[frame]);
        let mut in_order = frames.into_iter();
        let mut gathered = Vec::with_capacity(members.len());
        for (item, group) in &groups {
            match item {
                Item::Vertex(_) => gathered.extend(group),
                Item::Frame(_) => {
                    let frame = in_order.next().map_or(0, |frame| group_of[frame]);
                    gathered.extend(self.gather(&groups[frame].1, (depth + 1, siblings)));
                }
            }
        }
        gathered
    }

    fn runs(&self, members: &[usize], depth: usize) -> Vec<Run> {
        let mut runs: Vec<Run> = Vec::new();
        for (index, &vertex) in members.iter().enumerate() {
            let item = self.item(vertex, depth);
            match runs.last_mut().filter(|run| run.item == item) {
                Some(run) => run.range.end = index + 1,
                None => runs.push(Run {
                    item,
                    range: index..index + 1,
                }),
            }
        }
        runs
    }

    /// Sweeps down and up until crossings stop falling; returns the best order seen and its cost.
    fn improve(&self, start: Order, watch: Watch) -> Result<(u64, Order), LayoutError> {
        let mut order = start;
        let mut best = (self.cost(&order), order.clone());
        let mut idle = 0;
        for sweep in 0..SWEEPS {
            if idle == PATIENCE || best.0 == 0 {
                break;
            }
            let side = if sweep % 2 == 0 {
                Side::Above
            } else {
                Side::Below
            };
            self.sweep(&mut order, side, watch)?;
            if sweep % 4 == 3 {
                self.reorder_frames(&mut order);
            }
            let cost = self.cost(&order);
            idle += 1;
            if cost < best.0 {
                best = (cost, order.clone());
                idle = 0;
            }
        }
        Ok(best)
    }

    fn sweep(&self, order: &mut Order, side: Side, watch: Watch) -> Result<(), LayoutError> {
        let count = order.ranks.len();
        for step in 0..count {
            let rank = if side == Side::Above {
                step
            } else {
                count - 1 - step
            };
            let medians = self.medians(order, (rank, side));
            let arranged = self.arrange(&order.ranks[rank], (0, rank), (&medians, &order.siblings));
            set_rank(order, rank, arranged);
            watch.check()?;
        }
        // a rank is worth another look only after it or a neighbour has changed
        let mut is_stale = vec![true; count];
        for _ in 0..EXCHANGE_ROUNDS {
            for rank in 0..count {
                if std::mem::take(&mut is_stale[rank]) && self.exchange_neighbours(order, rank) > 0
                {
                    is_stale[rank.saturating_sub(1)..(rank + 2).min(count)].fill(true);
                }
            }
            watch.check()?;
        }
        Ok(())
    }

    /// Sorted positions of the neighbours of each vertex of a rank.
    fn medians(&self, order: &Order, (rank, side): (usize, Side)) -> Vec<Places> {
        let lists = self.neighbours(side);
        order.ranks[rank]
            .iter()
            .map(|&vertex| Places::of(&lists[vertex], &order.place))
            .collect()
    }

    /// Sorts the runs of a range by the medians of their neighbours, then the inside of each frame.
    fn arrange(
        &self,
        members: &[usize],
        (depth, rank): (usize, usize),
        (places, siblings): (&[Places], &[usize]),
    ) -> Vec<usize> {
        let runs = self.runs(members, depth);
        let medians: Vec<Option<f64>> = runs
            .iter()
            .map(|run| median_of(&places[run.range.clone()]))
            .collect();
        let keys = level_frames(&runs, medians, siblings);
        let mut sorted = Vec::with_capacity(members.len());
        for run in sort_by_key_in_place(&keys) {
            let Run { item, range } = runs[run].clone();
            match item {
                Item::Vertex(vertex) => sorted.push(vertex),
                Item::Frame(_) => sorted.extend(self.arrange(
                    &members[range.clone()],
                    (depth + 1, rank),
                    (&places[range], siblings),
                )),
            }
        }
        self.repair_level(&sorted, (depth, rank), siblings)
    }

    /// Moves runs right until the fixed pairs of the rank hold, at every depth.
    fn repair(
        &self,
        members: &[usize],
        (depth, rank): (usize, usize),
        siblings: &[usize],
    ) -> Vec<usize> {
        if self.fixed[rank].is_empty() {
            return members.to_vec();
        }
        let level = self.repair_level(members, (depth, rank), siblings);
        let runs = self.runs(&level, depth);
        let inside = |run: &Run| match run.item {
            Item::Vertex(vertex) => vec![vertex],
            Item::Frame(_) => self.repair(&level[run.range.clone()], (depth + 1, rank), siblings),
        };
        runs.iter().flat_map(inside).collect()
    }

    fn repair_level(
        &self,
        members: &[usize],
        (depth, rank): (usize, usize),
        siblings: &[usize],
    ) -> Vec<usize> {
        if self.fixed[rank].is_empty() {
            return members.to_vec();
        }
        let runs = self.runs(members, depth);
        let numbered = runs.iter().enumerate();
        let run_of: HashMap<usize, usize> = numbered
            .flat_map(|(index, run)| {
                members[run.range.clone()]
                    .iter()
                    .map(move |&vertex| (vertex, index))
            })
            .collect();
        let mut frames: Vec<(usize, usize)> = runs
            .iter()
            .enumerate()
            .filter_map(|(index, run)| frame_of(run.item).map(|frame| (siblings[frame], index)))
            .collect();
        frames.sort_unstable();
        let firm: Vec<(usize, usize)> = frames
            .windows(2)
            .map(|pair| (pair[0].1, pair[1].1))
            .collect();
        let wanted = self.fixed[rank].iter().filter_map(|&(left, right)| {
            let (left, right) = (*run_of.get(&left)?, *run_of.get(&right)?);
            let is_settled =
                frame_of(runs[left].item).is_some() && frame_of(runs[right].item).is_some();
            (left != right && !is_settled).then_some((left, right))
        });
        let sorted = respect(runs.len(), &firm, &wanted.collect::<Vec<_>>());
        sorted
            .into_iter()
            .flat_map(|run| members[runs[run].range.clone()].iter().copied())
            .collect()
    }

    /// Swaps neighbours where that saves crossings, and returns the savings.
    fn exchange_neighbours(&self, order: &mut Order, rank: usize) -> u64 {
        let view = |vertex: &usize| {
            let above = Places::of(&self.above[*vertex], &order.place);
            let below = Places::of(&self.below[*vertex], &order.place);
            (*vertex, [above, below])
        };
        let mut row: Vec<Seat> = order.ranks[rank].iter().map(view).collect();
        let gain = self.exchange_level(&mut row, (0, rank), order);
        order.ranks[rank] = row.into_iter().map(|(vertex, _)| vertex).collect();
        gain
    }

    fn exchange_level(
        &self,
        row: &mut [Seat],
        (depth, rank): (usize, usize),
        order: &mut Order,
    ) -> u64 {
        let members: Vec<usize> = row.iter().map(|(vertex, _)| *vertex).collect();
        let first = members
            .iter()
            .map(|&vertex| order.place[vertex])
            .min()
            .unwrap_or(0);
        let mut runs = self.runs(&members, depth);
        let mut gain = 0;
        for index in 1..runs.len() {
            let (left, right) = (runs[index - 1].clone(), runs[index].clone());
            if self.is_fixed((&left, &right), (row, first), &order.place) {
                continue;
            }
            let saved = saved_crossings(&row[left.range.clone()], &row[right.range.clone()])
                + self.saved_distance(
                    (&row[left.range.clone()], &row[right.range.clone()]),
                    &order.place,
                );
            if saved <= 0 {
                continue;
            }
            gain += saved.unsigned_abs();
            let split = left.range.start + right.range.len();
            row[left.range.start..right.range.end].rotate_left(left.range.len());
            runs[index - 1] = Run {
                item: right.item,
                range: left.range.start..split,
            };
            runs[index] = Run {
                item: left.item,
                range: split..right.range.end,
            };
            (left.range.start..right.range.end).for_each(|at| order.place[row[at].0] = first + at);
        }
        for run in runs
            .into_iter()
            .filter(|run| frame_of(run.item).is_some() && run.range.len() > 1)
        {
            gain += self.exchange_level(&mut row[run.range], (depth + 1, rank), order);
        }
        gain
    }

    /// Whether `right` must stay right of `left`. `first` is the position of the row's first vertex in its rank.
    fn is_fixed(
        &self,
        (left, right): (&Run, &Run),
        (row, first): (&[Seat], usize),
        place: &[usize],
    ) -> bool {
        if frame_of(left.item).is_some() && frame_of(right.item).is_some() {
            return true;
        }
        let followers = row[left.range.clone()]
            .iter()
            .flat_map(|(vertex, _)| &self.followers[*vertex]);
        let is_right = |follower: &usize| {
            place[*follower]
                .checked_sub(first)
                .is_some_and(|at| right.range.contains(&at))
        };
        followers.into_iter().any(is_right)
    }

    /// How much closer the edges within the rank get when two neighbouring runs swap.
    fn saved_distance(&self, (left, right): (&[Seat], &[Seat]), place: &[usize]) -> i64 {
        if self.layers.flats.is_empty() {
            return 0;
        }
        let (Some(start), Some(split), Some(end)) = (left.first(), right.first(), right.last())
        else {
            return 0;
        };
        let (start, split, end) = (place[start.0], place[split.0], place[end.0]);
        let pull = |run: &[Seat]| -> i64 {
            let far = run.iter().flat_map(|(vertex, _)| &self.beside[*vertex]);
            far.map(|&(other, weight)| (place[other], weight))
                .map(|(at, weight)| weight * (i64::from(at > end) - i64::from(at < start)))
                .sum()
        };
        let (left_size, right_size) = ((split - start) as i64, (end + 1 - split) as i64);
        pull(left) * right_size - pull(right) * left_size
    }

    /// Crossings between all ranks plus the vertices that edges within ranks pass over, by weight.
    fn cost(&self, order: &Order) -> u64 {
        let crossings: u64 = order
            .ranks
            .iter()
            .map(|rank| self.count_crossings(rank, &order.place))
            .sum();
        let distance = |vertex: usize| -> u64 {
            let far = self.beside[vertex].iter().map(|&(other, weight)| {
                let passed = order.place[vertex].abs_diff(order.place[other]) - 1;
                passed as u64 * weight.unsigned_abs()
            });
            far.sum()
        };
        crossings + (0..self.beside.len()).map(distance).sum::<u64>() / 2
    }

    /// Crossings between a rank and the next.
    fn count_crossings(&self, rank: &[usize], place: &[usize]) -> u64 {
        let mut ends: Vec<(i64, i64)> = Vec::new();
        for &vertex in rank {
            ends.extend(self.below[vertex].iter().map(|neighbour| {
                (
                    scaled(place[vertex], neighbour.own_shift),
                    scaled(place[neighbour.vertex], neighbour.shift),
                )
            }));
        }
        ends.sort_unstable();
        let mut lower: Vec<i64> = ends.into_iter().map(|(_, lower)| lower).collect();
        count_inversions(&mut lower)
    }

    /// Orders sibling frames by where their outside neighbours are.
    fn reorder_frames(&self, order: &mut Order) {
        if self.parents.len() < 2 {
            return;
        }
        let mut sums = vec![(0.0, 0.0); self.parents.len()];
        for segment in &self.layers.segments {
            for (own, other) in [
                (segment.upper, segment.lower),
                (segment.lower, segment.upper),
            ] {
                let rank = &order.ranks[self.layers.vertices[other].rank];
                let share = (order.place[other] as f64 + 0.5) / rank.len() as f64;
                let left: &[usize] = &self.paths[own];
                for frame in left
                    .iter()
                    .filter(|frame| !self.paths[other].contains(frame))
                {
                    sums[*frame].0 += share;
                    sums[*frame].1 += 1.0;
                }
            }
        }
        for vertex in 0..self.paths.len() {
            let rank = &order.ranks[self.layers.vertices[vertex].rank];
            let share = (order.place[vertex] as f64 + 0.5) / rank.len() as f64;
            for &frame in self.paths[vertex]
                .iter()
                .filter(|_| self.layers.vertices[vertex].kind == VertexKind::Body)
            {
                sums[frame].0 += share * 0.1;
                sums[frame].1 += 0.1;
            }
        }
        let wish: Vec<f64> = sums
            .iter()
            .map(|(sum, count)| if *count > 0.0 { sum / count } else { 0.5 })
            .collect();
        order.siblings = self.rank_frames(&wish);
        self.gather_all(order);
    }

    /// Mirrors the order where that costs nothing and brings the nodes closer to the order of the input.
    fn follow_input(&self, order: Order) -> Order {
        if self.fixed.iter().any(|pairs| !pairs.is_empty()) {
            return order;
        }
        let last = self.parents.len();
        let siblings = order.siblings.iter().map(|&place| last - place).collect();
        let mut mirrored = Order {
            ranks: order.ranks.clone(),
            place: order.place.clone(),
            siblings,
        };
        for (rank, members) in order.ranks.iter().enumerate() {
            set_rank(&mut mirrored, rank, members.iter().rev().copied().collect());
        }
        let is_closer =
            self.count_input_inversions(&mirrored) < self.count_input_inversions(&order);
        if is_closer && self.cost(&mirrored) <= self.cost(&order) {
            mirrored
        } else {
            order
        }
    }

    fn count_input_inversions(&self, order: &Order) -> u64 {
        let is_body = |vertex: &&usize| self.layers.vertices[**vertex].kind == VertexKind::Body;
        let inversions = |rank: &Vec<usize>| {
            let mut bodies: Vec<i64> = rank
                .iter()
                .filter(is_body)
                .map(|&vertex| vertex as i64)
                .collect();
            count_inversions(&mut bodies)
        };
        order.ranks.iter().map(inversions).sum()
    }

    /// Swaps neighbouring sibling frames as a whole while that saves crossings.
    fn swap_frames(&self, start: Order, watch: Watch) -> Result<Order, LayoutError> {
        let mut best = (self.cost(&start), start);
        let mut frames: Vec<usize> = (0..self.parents.len()).collect();
        frames.sort_by_key(|&frame| (self.parents[frame], best.1.siblings[frame]));
        for index in (1..frames.len()).take(FRAME_SWAPS) {
            let (left, right) = (frames[index - 1], frames[index]);
            if self.parents[left] != self.parents[right] || best.0 == 0 {
                continue;
            }
            let mut order = best.1.clone();
            order.siblings.swap(left, right);
            self.gather_all(&mut order);
            self.sweep(&mut order, Side::Above, watch)?;
            let cost = self.cost(&order);
            if cost < best.0 {
                best = (cost, order);
                frames.swap(index - 1, index);
            }
        }
        Ok(best.1)
    }
}

fn frame_of(item: Item) -> Option<usize> {
    match item {
        Item::Vertex(_) => None,
        Item::Frame(frame) => Some(frame),
    }
}

fn shift_of(layers: &Layers, (vertex, offset): (usize, f64)) -> i64 {
    let extent = layers.vertices[vertex].extent;
    let half = extent.left.max(extent.right).max(1.0);
    ((offset / half).clamp(-1.0, 1.0) * PLACE_SCALE as f64 * 0.4) as i64
}

fn find_fixed_pairs(problem: &Problem, layers: &Layers) -> Vec<Vec<(usize, usize)>> {
    let flats = layers.flats.iter().map(|&flat| {
        let link = &problem.links[flat];
        (link.tail.body, link.head.body)
    });
    let ordered = (0..problem.bodies.len()).flat_map(|body| kept_order(problem, layers, body));
    let arcs = flats
        .chain(ordered)
        .map(|(from, to)| Arc {
            from,
            to,
            length: 0,
            weight: 0,
        })
        .collect();
    let mut fixed = vec![Vec::new(); layers.rank_count];
    for arc in break_cycles(layers.vertices.len(), arcs) {
        fixed[layers.vertices[arc.from].rank].push((arc.from, arc.to));
    }
    fixed
}

/// Neighbours of a node that must keep the order of its edges.
fn kept_order(problem: &Problem, layers: &Layers, body: usize) -> Vec<(usize, usize)> {
    let order = problem.bodies[body].order;
    if order == EdgeOrder::Free {
        return Vec::new();
    }
    let mut next: Vec<usize> = Vec::new();
    for chain in layers
        .chains
        .iter()
        .filter(|chain| chain.heading == Heading::Down)
    {
        let (first, last) = (0, chain.vertices.len() - 1);
        let (own, neighbour) = if order == EdgeOrder::Outgoing {
            (first, 1)
        } else {
            (last, last - 1)
        };
        if chain.vertices[own] == body && !next.contains(&chain.vertices[neighbour]) {
            next.push(chain.vertices[neighbour]);
        }
    }
    next.windows(2).map(|pair| (pair[0], pair[1])).collect()
}

fn set_rank(order: &mut Order, rank: usize, members: Vec<usize>) {
    members
        .iter()
        .enumerate()
        .for_each(|(place, &vertex)| order.place[vertex] = place);
    order.ranks[rank] = members;
}

fn scaled(place: usize, shift: i64) -> i64 {
    place as i64 * PLACE_SCALE + shift
}

/// The paper's weighted median; `None` without neighbours.
fn median_of(places: &[Places]) -> Option<f64> {
    let merged: Vec<i64>;
    let sorted = if let [only] = places {
        only.as_slice()
    } else {
        let mut all: Vec<i64> = places.iter().flat_map(Places::as_slice).copied().collect();
        all.sort_unstable();
        merged = all;
        &merged
    };
    let value = |index: usize| sorted[index] as f64;
    let middle = sorted.len() / 2;
    match sorted.len() {
        0 => None,
        2 => Some(f64::midpoint(value(0), value(1))),
        count if count % 2 == 1 => Some(value(middle)),
        count => {
            let left = value(middle - 1) - value(0);
            let right = value(count - 1) - value(middle);
            if left + right == 0.0 {
                return Some(f64::midpoint(value(middle - 1), value(middle)));
            }
            Some((value(middle - 1) * right + value(middle) * left) / (left + right))
        }
    }
}

/// Raises and lowers the medians of frames until they rise in the order of `siblings` (pooling of neighbours that
/// violate it), so that sorting by them keeps that order.
fn level_frames(runs: &[Run], medians: Vec<Option<f64>>, siblings: &[usize]) -> Vec<Option<f64>> {
    let mut frames: Vec<(usize, usize)> = runs
        .iter()
        .enumerate()
        .filter_map(|(index, run)| frame_of(run.item).map(|frame| (siblings[frame], index)))
        .collect();
    frames.sort_unstable();
    let Some(first) = frames.iter().find_map(|&(_, run)| medians[run]) else {
        return medians;
    };
    let mut pools: Vec<(f64, f64, Vec<usize>)> = Vec::new();
    for (_, run) in frames {
        let before = pools.last().map_or(first, |(value, _, _)| *value);
        let mut pool = (medians[run].unwrap_or(before), 1.0, vec![run]);
        while let Some((value, weight, members)) = pools.pop_if(|(value, _, _)| *value > pool.0) {
            let total = weight + pool.1;
            pool = (
                (value * weight + pool.0 * pool.1) / total,
                total,
                [members, pool.2].concat(),
            );
        }
        pools.push(pool);
    }
    let mut keys = medians;
    for (value, _, members) in pools {
        members.into_iter().for_each(|run| keys[run] = Some(value));
    }
    keys
}

/// Indices sorted by key; those without a key keep their place.
fn sort_by_key_in_place(keys: &[Option<f64>]) -> Vec<usize> {
    let mut movable: Vec<(f64, usize)> = keys
        .iter()
        .enumerate()
        .filter_map(|(index, key)| key.map(|key| (key, index)))
        .collect();
    movable.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    let mut sorted = movable.into_iter().map(|(_, index)| index);
    let place = |(index, key): (usize, &Option<f64>)| match key {
        Some(_) => sorted.next().unwrap_or(index),
        None => index,
    };
    keys.iter().enumerate().map(place).collect()
}

/// The order closest to `0..count` in which the first of every pair comes before the second. The `firm` pairs hold no
/// contradiction; `soft` ones that contradict others are ignored.
fn respect(count: usize, firm: &[(usize, usize)], soft: &[(usize, usize)]) -> Vec<usize> {
    let mut waiting = vec![(0_usize, 0_usize); count];
    firm.iter().for_each(|&(_, second)| waiting[second].0 += 1);
    soft.iter().for_each(|&(_, second)| waiting[second].1 += 1);
    let mut after = vec![(Vec::new(), Vec::new()); count];
    firm.iter()
        .for_each(|&(first, second)| after[first].0.push(second));
    soft.iter()
        .for_each(|&(first, second)| after[first].1.push(second));
    let mut left: Vec<usize> = (0..count).collect();
    let mut sorted = Vec::with_capacity(count);
    while !left.is_empty() {
        let is_free = |&index: &usize| waiting[index] == (0, 0);
        let is_loose = |&index: &usize| waiting[index].0 == 0;
        let position = left
            .iter()
            .position(is_free)
            .or_else(|| left.iter().position(is_loose))
            .unwrap_or(0);
        let index = left.remove(position);
        after[index]
            .0
            .iter()
            .for_each(|&next: &usize| waiting[next].0 -= 1);
        after[index]
            .1
            .iter()
            .for_each(|&next: &usize| waiting[next].1 -= 1);
        sorted.push(index);
    }
    sorted
}

/// Crossings saved when `right` moves before `left`; negative when that adds some.
fn saved_crossings(left: &[Seat], right: &[Seat]) -> i64 {
    let pairs = left.iter().flat_map(|a| right.iter().map(move |b| (a, b)));
    pairs
        .flat_map(|((_, a), (_, b))| {
            (0..2).map(move |side| compare_pairs(a[side].as_slice(), b[side].as_slice()))
        })
        .sum()
}

/// Pairs with `a > b` minus pairs with `a < b`; both lists are sorted.
fn compare_pairs(a: &[i64], b: &[i64]) -> i64 {
    let (mut below, mut up_to, mut sum) = (0, 0, 0);
    for value in a {
        while below < b.len() && b[below] < *value {
            below += 1;
        }
        while up_to < b.len() && b[up_to] <= *value {
            up_to += 1;
        }
        sum += below as i64 - (b.len() - up_to) as i64;
    }
    sum
}

/// Pairs out of order; sorts `values`.
fn count_inversions(values: &mut [i64]) -> u64 {
    if values.len() < 2 {
        return 0;
    }
    let (left, right) = values.split_at_mut(values.len() / 2);
    let inside = count_inversions(left) + count_inversions(right);
    let mut merged = Vec::with_capacity(left.len() + right.len());
    let (mut i, mut j, mut across) = (0, 0, 0);
    while i < left.len() && j < right.len() {
        if left[i] <= right[j] {
            merged.push(left[i]);
            i += 1;
        } else {
            merged.push(right[j]);
            j += 1;
            across += (left.len() - i) as u64;
        }
    }
    merged.extend_from_slice(&left[i..]);
    merged.extend_from_slice(&right[j..]);
    values.copy_from_slice(&merged);
    inside + across
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_count_inversions() {
        // given
        let mut values = [3, 1, 2, 2, 0];
        // when
        let count = count_inversions(&mut values);
        // then
        assert_eq!((count, values), (7, [0, 1, 2, 2, 3]));
    }

    #[test]
    fn should_keep_the_order_where_pairs_allow() {
        // given
        let contradicted = (0, 2);
        // when
        let order = respect(4, &[(2, 0)], &[(3, 1), contradicted]);
        // then
        assert_eq!(order, [3, 1, 2, 0]);
    }

    #[test]
    fn should_compare_all_pairs_of_sorted_lists() {
        // given
        let (a, b) = ([1, 4, 4], [0, 4, 9]);
        // when
        let difference = compare_pairs(&a, &b);
        // then: greater 1 + 1 + 1, smaller 2 + 1 + 1
        assert_eq!(difference, -1);
    }
}
