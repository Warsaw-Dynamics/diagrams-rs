//! The ranked graph with a vertex in every rank an edge passes, so that all segments join neighbouring ranks.

use crate::LayoutError;
use crate::attach::{Heading, SelfLoop, Surroundings, find_gate, is_loop, opposite};
use crate::geometry::Point;
use crate::graph::Side;
use crate::problem::{Insets, Link, Problem};
use crate::reader::check_count;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum VertexKind {
    Body,
    /// An edge on its way.
    Bend,
    /// An edge's label; the edge passes at the vertex's position.
    Label,
    /// Keeps a frame's place in a rank without members.
    Filler,
}

#[derive(Clone, Debug)]
pub(crate) struct Vertex {
    pub(crate) kind: VertexKind,
    pub(crate) rank: usize,
    pub(crate) frame: Option<usize>,
    /// Room needed on each side of the position.
    pub(crate) extent: Insets,
}

/// A piece of an edge between neighbouring ranks.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Segment {
    pub(crate) upper: usize,
    pub(crate) lower: usize,
    /// Where the piece meets its vertices, relative to their positions.
    pub(crate) upper_offset: f64,
    pub(crate) lower_offset: f64,
    /// 0 for pieces that are not drawn.
    pub(crate) weight: i64,
}

/// An edge's vertices from the higher rank to the lower.
#[derive(Clone, Debug)]
pub(crate) struct Chain {
    pub(crate) link: usize,
    pub(crate) heading: Heading,
    pub(crate) vertices: Vec<usize>,
}

pub(crate) struct Layers {
    /// The problem's nodes come first, with the same indices.
    pub(crate) vertices: Vec<Vertex>,
    pub(crate) segments: Vec<Segment>,
    pub(crate) chains: Vec<Chain>,
    /// Edges within a rank.
    pub(crate) flats: Vec<usize>,
    pub(crate) loops: Vec<SelfLoop>,
    /// First and last rank of every frame.
    pub(crate) spans: Vec<(usize, usize)>,
    /// Least distance between the nodes of each rank and of the next.
    pub(crate) gaps: Vec<f64>,
    /// The same between everything that belongs to the two ranks, frames included.
    pub(crate) clearances: Vec<f64>,
    pub(crate) rank_count: usize,
}

/// Space around a label on an edge.
pub(crate) const LABEL_GAP: f64 = 5.0;
const LABEL_MARGIN: f64 = 3.0;
/// Part of the rank separation that stays free where an edge stops at a frame.
const CLIP_SHARE: f64 = 0.6;

impl Layers {
    pub(crate) fn new(problem: &Problem, ranks: &[usize]) -> Result<Self, LayoutError> {
        let plan = RankPlan::new(problem, ranks);
        let spans = find_spans(problem, &plan.ranks);
        let lengths = problem
            .links
            .iter()
            .map(|link| plan.ranks[link.tail.body].abs_diff(plan.ranks[link.head.body]));
        let bends = lengths.sum::<usize>()
            + spans
                .iter()
                .map(|(first, last)| last - first)
                .sum::<usize>();
        check_count("bends", bends, problem.spacing.max_bends)?;
        let heading = |link: &Link| {
            if plan.ranks[link.tail.body] < plan.ranks[link.head.body] {
                Heading::Down
            } else {
                Heading::Up
            }
        };
        let headings: Vec<Heading> = problem.links.iter().map(heading).collect();
        let is_flat = |link: &Link| plan.ranks[link.tail.body] == plan.ranks[link.head.body];
        let mut is_passed = vec![false; problem.bodies.len()];
        for link in problem
            .links
            .iter()
            .filter(|link| !is_loop(link) && is_flat(link))
        {
            is_passed[link.tail.body] = true;
            is_passed[link.head.body] = true;
        }
        let surroundings = Surroundings::new(problem, &headings, &is_passed);
        let mut builder = Builder {
            problem,
            plan: &plan,
            spans: &spans,
            vertices: Vec::new(),
            segments: Vec::new(),
        };
        builder.add_bodies(&surroundings.extents);
        let (level, sloped): (Vec<usize>, Vec<usize>) =
            (0..problem.links.len()).partition(|&index| is_flat(&problem.links[index]));
        let chains = sloped
            .iter()
            .map(|&index| builder.add_chain(index, headings[index]))
            .collect();
        builder.add_fillers();
        favour_lone_edges(&mut builder.segments, builder.vertices.len());
        Ok(Self {
            vertices: builder.vertices,
            segments: builder.segments,
            chains,
            flats: level
                .into_iter()
                .filter(|&index| !is_loop(&problem.links[index]))
                .collect(),
            loops: surroundings.loops,
            gaps: plan.gaps(problem),
            clearances: find_clearances(problem, (&plan.ranks, &spans)),
            rank_count: plan.is_label_rank.len(),
            spans,
        })
    }
}

impl Layers {
    /// Reach of the nodes of every rank above and below its centre.
    pub(crate) fn measure_ranks(&self) -> (Vec<f64>, Vec<f64>) {
        let mut up = vec![0.0_f64; self.rank_count];
        let mut down = up.clone();
        for vertex in &self.vertices {
            up[vertex.rank] = up[vertex.rank].max(vertex.extent.top);
            down[vertex.rank] = down[vertex.rank].max(vertex.extent.bottom);
        }
        (up, down)
    }
}

/// Final ranks, with extra ones for the labels on edges.
struct RankPlan {
    ranks: Vec<usize>,
    is_label_rank: Vec<bool>,
}

impl RankPlan {
    fn new(problem: &Problem, ranks: &[usize]) -> Self {
        let count = ranks.iter().max().map_or(0, |last| last + 1);
        let spans = find_spans(problem, ranks);
        let mut has_label = vec![false; count];
        for link in problem.links.iter().filter(|link| link.label.is_some()) {
            let (first, last) = label_window(link, (ranks, &spans));
            if first != last {
                has_label[(first + last - 1) / 2] = true;
            }
        }
        let mut place = Vec::with_capacity(count);
        let mut is_label_rank = Vec::new();
        for has_label in has_label {
            place.push(is_label_rank.len());
            is_label_rank.push(false);
            is_label_rank.extend(has_label.then_some(true));
        }
        Self {
            ranks: ranks.iter().map(|&rank| place[rank]).collect(),
            is_label_rank,
        }
    }

    /// The label rank nearest to the middle between two ranks.
    fn label_rank(&self, (first, last): (usize, usize)) -> usize {
        let inner = (first + 1..last).filter(|&rank| self.is_label_rank[rank]);
        inner
            .min_by_key(|&rank| (2 * rank).abs_diff(first + last))
            .unwrap_or(first + 1)
    }

    fn gaps(&self, problem: &Problem) -> Vec<f64> {
        let mut above = vec![0.0_f64; self.is_label_rank.len()];
        let mut below = above.clone();
        for link in &problem.links {
            let (tail, head) = (self.ranks[link.tail.body], self.ranks[link.head.body]);
            for (label, own, other) in
                [(link.tail.label, tail, head), (link.head.label, head, tail)]
            {
                let room = label.map_or(0.0, |size| size.y + LABEL_GAP);
                let side = if own < other { &mut below } else { &mut above };
                side[own] = side[own].max(if own == other { 0.0 } else { room });
            }
        }
        let gap = |rank: usize| {
            let is_split = self.is_label_rank[rank] || self.is_label_rank[rank + 1];
            let plain = if is_split {
                problem.spacing.rank / 2.0
            } else {
                problem.spacing.rank
            };
            plain.max(below[rank] + above[rank + 1])
        };
        (0..self.is_label_rank.len().saturating_sub(1))
            .map(gap)
            .collect()
    }
}

/// The ranks between which the label of an edge belongs: those of its ends or, where it stops at a frame, those of the
/// frame's border.
fn label_window(link: &Link, (ranks, spans): (&[usize], &[(usize, usize)])) -> (usize, usize) {
    let is_down = ranks[link.tail.body] < ranks[link.head.body];
    let (upper, lower) = if is_down {
        (&link.tail, &link.head)
    } else {
        (&link.head, &link.tail)
    };
    let (first, last) = (ranks[upper.body], ranks[lower.body]);
    let below = upper.clip.map_or(first, |frame| spans[frame].1);
    let above = lower.clip.map_or(last, |frame| spans[frame].0);
    if below < above {
        (below, above)
    } else {
        (first, last)
    }
}

/// Least free height between every two ranks for edges that stop at frames.
fn find_clearances(problem: &Problem, (ranks, spans): (&[usize], &[(usize, usize)])) -> Vec<f64> {
    let mut clearances = vec![0.0; ranks.iter().max().copied().unwrap_or(0)];
    for link in &problem.links {
        for (own, other) in [(&link.tail, &link.head), (&link.head, &link.tail)] {
            let Some(frame) = own.clip else { continue };
            let (first, last) = spans[frame];
            let is_above = last < ranks[other.body];
            let gap = if is_above {
                Some(last)
            } else {
                first.checked_sub(1)
            };
            if let Some(clearance) = gap.and_then(|gap| clearances.get_mut(gap)) {
                *clearance = problem.spacing.rank * CLIP_SHARE;
            }
        }
    }
    clearances
}

fn find_spans(problem: &Problem, ranks: &[usize]) -> Vec<(usize, usize)> {
    let mut spans = vec![(usize::MAX, 0); problem.frames.len()];
    for (body, &rank) in problem.bodies.iter().zip(ranks) {
        for frame in problem.lineage(body.frame) {
            let (first, last) = spans[frame];
            spans[frame] = (first.min(rank), last.max(rank));
        }
    }
    spans
}

struct Builder<'a> {
    problem: &'a Problem,
    plan: &'a RankPlan,
    spans: &'a [(usize, usize)],
    vertices: Vec<Vertex>,
    segments: Vec<Segment>,
}

impl Builder<'_> {
    fn add(&mut self, vertex: Vertex) -> usize {
        self.vertices.push(vertex);
        self.vertices.len() - 1
    }

    fn add_bodies(&mut self, extents: &[Insets]) {
        for (index, body) in self.problem.bodies.iter().enumerate() {
            self.add(Vertex {
                kind: VertexKind::Body,
                rank: self.plan.ranks[index],
                frame: body.frame,
                extent: extents[index],
            });
        }
    }

    fn add_chain(&mut self, index: usize, heading: Heading) -> Chain {
        let link = &self.problem.links[index];
        let (upper, lower) = match heading {
            Heading::Down => (&link.tail, &link.head),
            Heading::Up => (&link.head, &link.tail),
        };
        let first = self.plan.ranks[upper.body];
        let last = self.plan.ranks[lower.body];
        let window = label_window(link, (&self.plan.ranks, self.spans));
        let label = link.label.map(|size| (self.plan.label_rank(window), size));
        let frames = Passage::new(self, (upper.body, lower.body));
        let mut vertices = vec![upper.body];
        for rank in first + 1..last {
            let size = label
                .filter(|&(label_rank, _)| label_rank == rank)
                .map(|(_, size)| size);
            let frame = frames.at(rank);
            vertices.push(self.add(self.passing_vertex(size, (rank, frame))));
        }
        vertices.push(lower.body);
        let gate = |end: &crate::problem::End, heading| {
            find_gate(&self.problem.bodies[end.body], (end.anchor, heading))
        };
        let offsets = (
            gate(upper, Heading::Down).at.x,
            gate(lower, opposite(Heading::Down)).at.x,
        );
        self.join(&vertices, (offsets, link.weight));
        Chain {
            link: index,
            heading,
            vertices,
        }
    }

    fn passing_vertex(
        &self,
        label: Option<Point>,
        (rank, frame): (usize, Option<usize>),
    ) -> Vertex {
        let Some(size) = label else {
            let half = (self.problem.spacing.node / 4.0).min(3.0);
            let extent = Insets {
                left: half,
                right: half,
                top: 0.0,
                bottom: 0.0,
            };
            return Vertex {
                kind: VertexKind::Bend,
                rank,
                frame,
                extent,
            };
        };
        let half = size.y / 2.0;
        let wide = size.x + LABEL_GAP + LABEL_MARGIN;
        let (left, right) = match self.problem.spacing.label_side {
            Side::West => (wide, LABEL_MARGIN),
            _ => (LABEL_MARGIN, wide),
        };
        Vertex {
            kind: VertexKind::Label,
            rank,
            frame,
            extent: Insets {
                left,
                right,
                top: half,
                bottom: half,
            },
        }
    }

    fn join(&mut self, vertices: &[usize], ((first, last), weight): ((f64, f64), i64)) {
        let count = vertices.len() - 1;
        for (step, pair) in vertices.windows(2).enumerate() {
            // long edges should be straighter than short ones
            let inner_ends = usize::from(step > 0) + usize::from(step + 1 < count);
            self.segments.push(Segment {
                upper: pair[0],
                lower: pair[1],
                upper_offset: if step == 0 { first } else { 0.0 },
                lower_offset: if step + 1 == count { last } else { 0.0 },
                weight: weight * [1, 2, 8][inner_ends],
            });
        }
    }

    /// Gives every frame a member and a segment in all its ranks, so that crossing a frame costs like crossing an
    /// edge.
    fn add_fillers(&mut self) {
        let mut spines: Vec<Vec<Option<usize>>> = self
            .spans
            .iter()
            .map(|(first, last)| vec![None; last - first + 1])
            .collect();
        for (index, vertex) in self.vertices.iter().enumerate() {
            for frame in self.problem.lineage(vertex.frame) {
                spines[frame][vertex.rank - self.spans[frame].0].get_or_insert(index);
            }
        }
        for (frame, spine) in spines.iter().enumerate() {
            let mut above = None;
            for (step, member) in spine.iter().enumerate() {
                let rank = self.spans[frame].0 + step;
                let extent = Insets::default();
                let filler = Vertex {
                    kind: VertexKind::Filler,
                    rank,
                    frame: Some(frame),
                    extent,
                };
                let member = member.unwrap_or_else(|| self.add(filler));
                self.segments
                    .extend(above.map(|above| hidden_segment(above, member)));
                above = Some(member);
            }
        }
    }
}

/// Pulls harder at edges that are the only one between their ends, so that chains of nodes become straight.
fn favour_lone_edges(segments: &mut [Segment], vertex_count: usize) {
    let mut below = vec![0; vertex_count];
    let mut above = vec![0; vertex_count];
    for segment in segments.iter().filter(|segment| segment.weight > 0) {
        below[segment.upper] += 1;
        above[segment.lower] += 1;
    }
    for segment in segments {
        if below[segment.upper] == 1 && above[segment.lower] == 1 {
            segment.weight *= 3;
        }
    }
}

fn hidden_segment(upper: usize, lower: usize) -> Segment {
    Segment {
        upper,
        lower,
        upper_offset: 0.0,
        lower_offset: 0.0,
        weight: 0,
    }
}

/// Which frames an edge stays in on its way: it leaves a frame through the bottom when the other end lies below the
/// frame, and through a side when it lies beside it.
struct Passage {
    common: Option<usize>,
    /// Frames of one end only, from the outside in, with their spans.
    leaving: Vec<(usize, (usize, usize))>,
    entering: Vec<(usize, (usize, usize))>,
}

impl Passage {
    fn new(builder: &Builder, (upper, lower): (usize, usize)) -> Self {
        let lineage = |body: usize| -> Vec<usize> {
            builder
                .problem
                .lineage(builder.problem.bodies[body].frame)
                .collect()
        };
        let (above, below) = (lineage(upper), lineage(lower));
        let (first, last) = (builder.plan.ranks[upper], builder.plan.ranks[lower]);
        let own =
            |frames: &[usize], others: &[usize], is_clear: &dyn Fn((usize, usize)) -> bool| {
                let outside_in = frames.iter().rev().filter(|frame| !others.contains(frame));
                let spanned = outside_in.map(|&frame| (frame, builder.spans[frame]));
                spanned
                    .take_while(|&(_, span)| is_clear(span))
                    .collect::<Vec<_>>()
            };
        Self {
            common: above.iter().copied().find(|frame| below.contains(frame)),
            leaving: own(&above, &below, &|(_, bottom)| bottom < last),
            entering: own(&below, &above, &|(top, _)| top > first),
        }
    }

    fn at(&self, rank: usize) -> Option<usize> {
        let innermost = |frames: &[(usize, (usize, usize))]| {
            let around = frames
                .iter()
                .filter(|(_, (top, bottom))| (top..=bottom).contains(&&rank));
            around.map(|&(frame, _)| frame).next_back()
        };
        match (innermost(&self.leaving), innermost(&self.entering)) {
            (Some(frame), None) | (None, Some(frame)) => Some(frame),
            _ => self.common,
        }
    }
}
